use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use qrcode::QrCode;
use rand::RngCore;
use sha2::{Digest, Sha256};
use std::time::{Duration, Instant};
use subtle::ConstantTimeEq;
use totp_rs::{Algorithm, TOTP};

const ADMIN: &str = "超级管理员";
const ROLES: [&str; 4] = [ADMIN, "高级管理员", "普通管理员", "审计员"];
const ALL: [&str; 11] = [
    "用户管理",
    "用户组管理",
    "部门管理",
    "敏感词管理",
    "规则管理",
    "审计日志",
    "邮件归档",
    "邮件收发记录",
    "待审核邮件",
    "域名管理",
    "邮箱账号",
];
fn defaults(role: &str) -> &'static [&'static str] {
    match role {
        ADMIN => &["*"],
        "高级管理员" => &ALL,
        "审计员" => &ALL[5..9],
        "普通管理员" => &ALL[..3],
        _ => &[],
    }
}

#[derive(Clone)]
pub struct Session {
    pub profile: J,
    until: Instant,
    pairing: Option<String>,
}

pub fn token(h: &HeaderMap, m: &str) -> String {
    if let Some(bearer) = h
        .get(header::AUTHORIZATION)
        .and_then(|x| x.to_str().ok())
        .and_then(|x| x.strip_prefix("Bearer "))
    {
        return bearer.to_owned();
    }
    // 仅预览和下载等 GET 请求可用同源 Cookie。变更数据必须有 Bearer 令牌。
    if m == "GET"
        && let Some(value) = h
            .get(header::COOKIE)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| {
                s.split(';')
                    .find_map(|kv| kv.trim().strip_prefix("rust_mail_session="))
            })
    {
        return value.into();
    }
    String::new()
}
fn allows(user: &J, m: &str, r: &[&str]) -> bool {
    let role = user["角色"].as_str().unwrap_or("");
    if role == ADMIN {
        return true;
    }
    if matches!(
        r,
        ["auth", "me" | "check" | "logout" | "change-password"] | ["auth", "google-auth", _]
    ) {
        return true;
    }
    let get = m == "GET";
    if get
        && matches!(
            r,
            ["settings"] | ["stats"] | ["stats", "daily"] | ["clamav", "stats"]
        )
    {
        return true;
    }
    let can = |p: &str| {
        if let Some(list) = user["权限"].as_array().filter(|a| !a.is_empty()) {
            list.iter().any(|s| s == p)
        } else {
            defaults(role).contains(&p)
        }
    };
    if get && r.len() == 1 {
        let selector: &[&str] = match r[0] {
            "departments" => &["用户管理", "用户组管理", "邮箱账号"],
            "email-accounts" => &["用户管理", "用户组管理", "规则管理"],
            "domains" => &["邮箱账号", "规则管理"],
            "user-groups" => &["规则管理"],
            _ => &[],
        };
        if selector.iter().any(|p| can(p)) {
            return true;
        }
    }
    let Some(&resource) = r.first() else {
        return false;
    };
    can(match resource {
        "users" => "用户管理",
        "user-groups" => "用户组管理",
        "departments" => "部门管理",
        "domains" | "email-aliases" | "distribution-groups" => "域名管理",
        "email-accounts" | "email-login-logs" => "邮箱账号",
        "mail-records" => "邮件收发记录",
        "pending-emails" => "待审核邮件",
        "audit-logs" => "审计日志",
        "sensitive-words" | "attachment-rules" => "敏感词管理",
        "domain-rules"
        | "external-permissions"
        | "group-isolation-rules"
        | "cc-rules"
        | "mailbox-blackwhitelist-rules"
        | "audit-rules" => "规则管理",
        _ => return false,
    })
}
pub async fn authorize(app: &App, key: &str, m: &str, r: &[&str]) -> Result<J> {
    let sessions = app.sessions.read().await;
    let s = sessions
        .get(key)
        .filter(|s| s.until > Instant::now())
        .ok_or_else(unauth)?;
    if !allows(&s.profile, m, r) {
        return Err(forbidden());
    }
    Ok(s.profile.clone())
}
pub async fn revoke(app: &App, n: u64) {
    app.sessions
        .write()
        .await
        .retain(|_, s| s.profile["id"] != n);
}
pub async fn hash(app: &App, pass: &str) -> Result<String> {
    if pass.chars().count() < 6 || pass.len() > 72 {
        return Err(bad("密码至少 6 个字符，最多 72 字节"));
    }
    let p = pass.to_owned();
    let permit = app
        .passwords
        .clone()
        .acquire_owned()
        .await
        .map_err(problem)?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        bcrypt::hash(p, 12)
    })
    .await
    .map_err(problem)?
    .map_err(problem)
}
pub async fn verify(app: &App, pass: &str, encoded: &str) -> Result<bool> {
    if pass.len() > 1024 {
        return Ok(false);
    }
    if encoded.len() == 64 && !encoded.starts_with('$') {
        // 仅兼容历史管理员摘要。新设密码和成功登录后的旧摘要均用 bcrypt 存储。
        return Ok(bool::from(
            hex::encode(Sha256::digest(pass.as_bytes()))
                .as_bytes()
                .ct_eq(encoded.as_bytes()),
        ));
    }
    if pass.len() > 72 {
        return Ok(false);
    }
    let (p, s) = (pass.to_owned(), encoded.to_owned());
    let permit = app
        .passwords
        .clone()
        .acquire_owned()
        .await
        .map_err(problem)?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        bcrypt::verify(p, &s).unwrap_or(false)
    })
    .await
    .map_err(problem)
}
pub async fn bootstrap(app: &App) -> Result<()> {
    let mut c = app.pool.get().await?;
    if env::var("MAIL_ENGINE").as_deref() == Ok("stalwart") {
        if !exists(
            &mut c,
            "SELECT 1 FROM pg_namespace WHERE nspname='mailstore'",
            vec![],
        )
        .await?
        {
            return Err(conflict(
                "请使用 Stalwart 独立项目及数据库卷，禁止覆盖原邮件服务",
            ));
        }
        let domain = env::var("STALWART_DOMAIN")
            .unwrap_or_default()
            .to_lowercase();
        if !valid_domain(&domain) {
            return Err(bad("请提供有效的 STALWART_DOMAIN"));
        }
        if env::var("MAIL_PUBLIC").as_deref() != Ok("1") {
            run(
                &mut c,
                "INSERT INTO 企业域名(域名,主机名) VALUES(?,?) ON CONFLICT(域名) DO NOTHING",
                vec![domain.clone().into(), format!("mail.{domain}").into()],
            )
            .await?;
        } else if env::var("MAIL_DOMAIN").unwrap_or_default().to_lowercase() != domain {
            return Err(conflict("Stalwart 主域与公网域名不一致"));
        }
    } else if exists(
        &mut c,
        "SELECT 1 FROM pg_namespace WHERE nspname='mailstore'",
        vec![],
    )
    .await?
    {
        return Err(conflict("该数据卷属于 Stalwart，请使用对应的部署配置"));
    }
    if env::var("MAIL_PUBLIC").as_deref() == Ok("1") {
        // The signing service sees a read-only mount. Keep the keys private
        // while allowing the mail service UID to use pre-upgrade keys.
        use std::os::unix::fs::{PermissionsExt, chown};
        let root = std::path::Path::new("/etc/opendkim/keys");
        let uid = if env::var("MAIL_ENGINE").as_deref() == Ok("stalwart") {
            2000
        } else {
            5000
        };
        chown(root, Some(uid), Some(uid))?;
        std::fs::set_permissions(root, std::fs::Permissions::from_mode(0o700))?;
        for entry in std::fs::read_dir(root)? {
            let entry = entry?;
            if !entry.file_type()?.is_dir() || !valid_domain(&entry.file_name().to_string_lossy()) {
                continue;
            }
            chown(entry.path(), Some(uid), Some(uid))?;
            let key = entry.path().join("default.private");
            if std::fs::symlink_metadata(&key).is_ok_and(|m| m.is_file()) {
                std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o600))?;
                chown(key, Some(uid), Some(uid))?;
            }
        }
    }
    c.batch_execute(include_str!("../deploy/postgres/delivery.sql"))
        .await?;
    if !exists(&mut c, "SELECT id FROM 管理员 LIMIT 1", vec![]).await? {
        let encoded = hash(app, &secret("admin")).await?;
        begin(&mut c).await?;
        let created = async {
            run(
                &mut c,
                "INSERT INTO 管理员(用户名,密码,角色,状态) VALUES ('admin',?,'超级管理员',1)",
                vec![encoded.into()],
            )
            .await?;
            domains::public_first_run(app, &mut c).await
        }
        .await;
        finish(&mut c, created).await?;
    }
    Ok(())
}
fn otp(secret: &str, code: &str) -> bool {
    if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let Ok(key) = data_encoding::BASE32_NOPAD.decode(secret.as_bytes()) else {
        return false;
    };
    let Ok(totp) = TOTP::new(Algorithm::SHA1, 6, 1, 30, key) else {
        return false;
    };
    totp.check_current(code).unwrap_or(false)
}
fn random<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    rand::rngs::OsRng.fill_bytes(&mut b);
    b
}
fn cookie(res: &mut Response, token: &str, lifetime: usize) {
    let value = format!(
        "rust_mail_session={token}; HttpOnly; Path=/api; SameSite=Strict; Max-Age={lifetime}"
    );
    res.headers_mut()
        .insert(header::SET_COOKIE, HeaderValue::from_str(&value).unwrap());
}
async fn signin(app: &App, c: &mut Conn, j: &J, second: bool) -> Reply {
    let user = required(j, "用户名")?;
    let password = required(j, "密码")?;
    let mut profile = first(
        c,
        "SELECT id,用户名,密码,角色,权限,状态,ga_secret,ga_enabled FROM 管理员 WHERE 用户名=?",
        vec![user.into()],
    )
    .await?
    .ok_or_else(|| Error(StatusCode::UNAUTHORIZED, "用户名或密码错误".into()))?;
    let old = text(&profile, "密码");
    if !verify(app, password, &old).await? {
        return Err(Error(StatusCode::UNAUTHORIZED, "用户名或密码错误".into()));
    }
    if profile["状态"] != 1 {
        return Err(forbidden());
    }
    if profile["ga_enabled"] == 1 {
        if !second {
            return Ok(ok(json!({"need_google_auth":true,"用户名":user})));
        }
        if !otp(&text(&profile, "ga_secret"), &text(j, "验证码")) {
            return Err(bad("动态验证码无效"));
        }
    } else if second {
        return Err(bad("此账号未启用双因素验证"));
    }
    let uid = positive(&profile, "id")?;
    if old.len() == 64 {
        let upgraded = hash(app, password).await?;
        run(
            c,
            "UPDATE 管理员 SET 密码=? WHERE id=? AND 密码=?",
            vec![upgraded.into(), uid.into(), old.into()],
        )
        .await?;
    }
    run(
        c,
        "UPDATE 管理员 SET 最后登录时间=NOW() WHERE id=?",
        vec![uid.into()],
    )
    .await?;
    profile
        .as_object_mut()
        .unwrap()
        .retain(|k, _| matches!(k.as_str(), "id" | "用户名" | "角色" | "权限"));
    if !profile["权限"].is_array() {
        profile["权限"] = json!([])
    }
    let token = hex::encode(random::<32>());
    let mut map = app.sessions.write().await;
    map.retain(|_, s| s.until > Instant::now());
    map.insert(
        token.clone(),
        Session {
            profile: profile.clone(),
            until: Instant::now() + Duration::from_secs(28800),
            pairing: None,
        },
    );
    profile["token"] = json!(token);
    let mut res = msg("登录成功", profile);
    cookie(&mut res, &token, 28800);
    Ok(res)
}
fn validate_admin(j: &J) -> Result<()> {
    if let Some(role) = j.get("角色")
        && !ROLES.contains(&role.as_str().unwrap_or(""))
    {
        return Err(bad("无效管理员角色"));
    }
    if let Some(p) = j.get("权限")
        && !p
            .as_array()
            .is_some_and(|a| a.iter().all(|k| ALL.contains(&k.as_str().unwrap_or(""))))
    {
        return Err(bad("存在无效权限"));
    }
    Ok(())
}
pub async fn handle(
    app: &App,
    c: &mut Conn,
    m: &str,
    r: &[&str],
    user: &J,
    token: &str,
    j: &J,
) -> Reply {
    let uid = user["id"].as_u64().unwrap_or_default();
    match(m,r){
    ("POST",["auth","login"])=>signin(app,c,j,false).await,
    ("POST",["auth","login","google-auth"])=>signin(app,c,j,true).await,
    ("POST",["auth","logout"])=>{app.sessions.write().await.remove(token);let mut res=ok(J::Null);cookie(&mut res,"",0);Ok(res)}
    ("GET",["auth","me"|"check"])=>Ok(ok(user.clone())),
    ("POST",["auth","change-password"])=>{
      let old=required(j,"旧密码")?;let new=required(j,"新密码")?;
      let item=one(c,"SELECT 密码 FROM 管理员 WHERE id=?",vec![uid.into()]).await?;
      if !verify(app,old,&text(&item,"密码")).await?{return Err(bad("原密码错误"))}
      if new==old{return Err(bad("新密码不能与原密码相同"))}
      if run(c,"UPDATE 管理员 SET 密码=? WHERE id=? AND 密码=?",vec![hash(app,new).await?.into(),uid.into(),val(&item["密码"])]).await?!=1{return Err(conflict("账号已变动，请重新登录"))}
      revoke(app,uid).await;done()
    }
    ("GET",["auth","roles"])=>{
       let perms=ROLES.iter().map(|r|(r.to_string(),json!(defaults(r)))).collect::<serde_json::Map<_,_>>();
       Ok(ok(json!({"roles":ROLES,"permissions":perms,"all_permissions":ALL})))
    }
    ("GET",["auth","admins"])=>Ok(ok(json!(rows(c,"SELECT id,用户名,角色,权限,状态,最后登录时间,创建时间,更新时间,ga_enabled FROM 管理员 ORDER BY id DESC",vec![]).await?))),
    ("POST",["auth","admins"])=>{
       validate_admin(j)?;required(j,"用户名")?;required(j,"角色")?;
       let mut data=j.clone();data["密码"]=json!(hash(app,required(j,"密码")?).await?);
       let n=insert(c,"管理员",&data,"用户名 密码 角色 权限").await?;
       Ok(ok(json!({"id":n})))
    }
    ("PUT"|"DELETE",["auth","admins",key])=>{
       let n=id(key)?;if n==uid{return Err(bad("请在账户安全页面维护当前账号"))}
       if m=="DELETE"{let out=remove(c,"管理员",n).await?;revoke(app,n).await;return Ok(out)}
       validate_admin(j)?;
       let mut data=j.clone();
       if j.get("密码").is_some(){
          if !j["强制重置"].as_bool().unwrap_or(false){
            let account=one(c,"SELECT 密码 FROM 管理员 WHERE id=?",vec![uid.into()]).await?;
            if !verify(app,required(j,"当前密码")?,&text(&account,"密码")).await?{return Err(bad("当前密码错误"))}
          }
          data["密码"]=json!(hash(app,required(j,"密码")?).await?);
       }
       update(c,"管理员",n,&data,"角色 权限 密码 状态").await?;revoke(app,n).await;done()
    }
    ("GET",["auth","google-auth","status"])=>{
       let data=one(c,"SELECT ga_enabled FROM 管理员 WHERE id=?",vec![uid.into()]).await?;
       Ok(ok(json!({"enabled":data["ga_enabled"]==1})))
    }
    ("POST",["auth","google-auth","generate"])=>{
       if exists(c,"SELECT id FROM 管理员 WHERE id=? AND ga_enabled=1",vec![uid.into()]).await?{return Err(conflict("已开启双因素验证"))}
       let secret=data_encoding::BASE32_NOPAD.encode(&random::<20>());
       let name=percent_encoding::utf8_percent_encode(required(user,"用户名")?,percent_encoding::NON_ALPHANUMERIC);
       let uri=format!("otpauth://totp/EnterpriseMail:{name}?secret={secret}&issuer=EnterpriseMail");
       let svg=QrCode::new(uri).map_err(problem)?.render::<qrcode::render::svg::Color>().min_dimensions(240,240).build();
       app.sessions.write().await.get_mut(token).ok_or_else(unauth)?.pairing=Some(secret.clone());
       Ok(ok(json!({"secret":secret,"qrcode":format!("data:image/svg+xml;base64,{}",STANDARD.encode(svg))})))
    }
    ("POST",["auth","google-auth","bind"])=>{
       let secret=app.sessions.read().await.get(token).and_then(|s|s.pairing.clone()).ok_or_else(||bad("请重新生成二维码"))?;
       if !otp(&secret,required(j,"验证码")?){return Err(bad("动态验证码无效"))}
       if run(c,"UPDATE 管理员 SET ga_secret=?,ga_enabled=1 WHERE id=? AND COALESCE(ga_enabled,0)=0",vec![secret.into(),uid.into()]).await?==0{return Err(conflict("验证状态已经改变"))}
       app.sessions.write().await.retain(|k,v|v.profile["id"]!=uid||k==token);
       if let Some(s)=app.sessions.write().await.get_mut(token){s.pairing=None;}
       done()
    }
    ("POST",["auth","google-auth","disable"])=>{
       let data=one(c,"SELECT ga_secret FROM 管理员 WHERE id=? AND ga_enabled=1",vec![uid.into()]).await?;
       if !otp(&text(&data,"ga_secret"),required(j,"验证码")?){return Err(bad("动态验证码无效"))}
       run(c,"UPDATE 管理员 SET ga_secret=NULL,ga_enabled=0 WHERE id=?",vec![uid.into()]).await?;done()
    }
    _=>Err(missing()),
 }
}
