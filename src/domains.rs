use super::*;
use hickory_resolver::{
    TokioResolver,
    proto::rr::{RData, RecordType},
};
use sha2::{Digest, Sha256};
use tokio::{fs, process::Command};
const DOMAIN: &str = "域名类型 主机名 A记录 MX记录 SPF记录 DKIM记录 DMARC记录 是否启用 描述";
const GROUP: &str = "组名称 组类型 是否允许外部发送 需要审核 管理员邮箱 状态 描述";
pub async fn handle(c: &mut Conn, m: &str, r: &[&str], q: &Params, j: &mut J) -> Reply {
    if m == "GET" {
        return reads(c, r, q).await;
    }
    begin(c).await?;
    let result = writes(c, m, r, q, j).await;
    finish(c, result).await
}
async fn members(c: &mut Conn, g: u64) -> Result<Vec<J>> {
    rows(c,"SELECT id,成员邮箱,成员类型,加入时间 FROM 分发组成员 WHERE 分发组id=? ORDER BY 加入时间 DESC,id DESC",vec![g.into()]).await
}
fn stamp(items: &[J]) -> String {
    let mut all = items
        .iter()
        .map(|j| text(j, "成员邮箱"))
        .collect::<Vec<_>>();
    all.sort_unstable();
    hex::encode(Sha256::digest(json!(all).to_string()))
}
async fn reads(c: &mut Conn, r: &[&str], q: &Params) -> Reply {
    let mut f = Filter::new();
    match r {
        ["domains"] => {
            f.by(q, "是否启用 域名类型", false);
            f.by(q, "域名", true);
            Ok(response(
                f.list(c, q, "企业域名", "*", "创建时间 DESC,id DESC")
                    .await?,
            ))
        }
        ["domains", n, what @ ("dns-records" | "check-dns")] => {
            let d = one(c, "SELECT * FROM 企业域名 WHERE id=?", vec![id(n)?.into()]).await?;
            let spec = dns_config(&d);
            if *what == "dns-records" {
                Ok(ok(spec))
            } else if std::env::var("MAIL_OFFLINE").as_deref() == Ok("1") {
                Err(bad(
                    "离线局域网模式不查询公网 DNS，内部邮件无需发布公网记录",
                ))
            } else {
                check(&spec).await
            }
        }
        ["email-aliases"] => {
            f.by(q, "用户id 别名类型 状态", false);
            f.by(q, "别名邮箱", true);
            Ok(response(
                f.list(
                    c,
                    q,
                    "邮箱别名 a",
                    "a.*,(SELECT 邮箱地址 FROM 用户对象 u WHERE u.id=a.用户id) 主邮箱",
                    "a.id DESC",
                )
                .await?,
            ))
        }
        ["distribution-groups"] => {
            f.by(q, "组类型 状态", false);
            f.by(q, "组名称 组邮箱", true);
            Ok(response(
                f.list(
                    c,
                    q,
                    "邮件分发组 g",
                    "g.*,(SELECT COUNT(*) FROM 分发组成员 x WHERE x.分发组id=g.id) 成员数量",
                    "g.id DESC",
                )
                .await?,
            ))
        }
        ["distribution-groups", n, "members"] => {
            let g = id(n)?;
            one(c, "SELECT id FROM 邮件分发组 WHERE id=?", vec![g.into()]).await?;
            let list = members(c, g).await?;
            Ok(response(
                json!({"code":200,"data":list,"成员版本":stamp(&list)}),
            ))
        }
        _ => Err(missing()),
    }
}
fn base_address(addr: &str) -> String {
    let Some((left, domain)) = addr.split_once('@') else {
        return addr.into();
    };
    format!("{}@{domain}", left.split('+').next().unwrap_or_default())
}
async fn available(c: &mut Conn, addr: &str) -> Result<()> {
    if !valid_email(addr) || addr.contains('+') {
        return Err(bad("请使用不带 + 后缀的独立邮箱地址"));
    }
    let a = addr.split_once('@').unwrap().1;
    if !exists(
        c,
        "SELECT id FROM 企业域名 WHERE 域名=? AND 是否启用=1 FOR UPDATE",
        vec![a.into()],
    )
    .await?
    {
        return Err(bad("企业域名未启用"));
    }
    for (table, col) in [
        ("邮箱账号凭证", "邮箱地址"),
        ("邮件分发组", "组邮箱"),
        ("邮箱别名", "别名邮箱"),
    ] {
        if exists(
            c,
            &format!("SELECT id FROM {table} WHERE {col}=? FOR UPDATE"),
            vec![addr.into()],
        )
        .await?
        {
            return Err(conflict("该地址已被占用"));
        }
    }
    Ok(())
}
async fn add_members(c: &mut Conn, g: u64, self_addr: &str, list: &J, kind: &str) -> Result<()> {
    let values = list.as_array().ok_or_else(|| bad("请提供成员邮箱列表"))?;
    if values.is_empty() {
        return Err(bad("成员邮箱列表为空"));
    }
    if values.len() > 1000 {
        return Err(bad("分发组最多允许 1000 个成员"));
    }
    for x in values {
        let v = x.as_str().unwrap_or_default().trim().to_lowercase();
        if !valid_email(&v) || base_address(&v) == self_addr {
            return Err(bad("成员邮箱格式有误或与组地址相同"));
        }
        run(c,"INSERT INTO 分发组成员(分发组id,成员邮箱,成员类型) VALUES(?,?,?) ON CONFLICT (分发组id,成员邮箱) DO NOTHING",vec![g.into(),v.into(),kind.into()]).await?;
    }
    Ok(())
}
async fn valid_delivery(c: &mut Conn, g: u64, expected: Option<&str>) -> Result<()> {
    let group=one(c,"SELECT g.组邮箱,g.状态,d.是否启用 FROM 邮件分发组 g LEFT JOIN 企业域名 d ON split_part(g.组邮箱,'@',-1)=d.域名 WHERE g.id=? FOR UPDATE OF g",vec![g.into()]).await?;
    if group["状态"] != 1 || group["是否启用"] != 1 {
        return Err(conflict("请先启用域名和分发组"));
    }
    let list = members(c, g).await?;
    if expected.is_some_and(|s| s != stamp(&list)) {
        return Err(conflict("成员名单已变更，请重新核对后再启用"));
    }
    if list.is_empty() || list.len() > 1000 {
        return Err(conflict("组成员数量应为 1 至 1000"));
    }
    let base =
        "CONCAT(split_part(split_part(m.成员邮箱,'@',1),'+',1),'@',split_part(m.成员邮箱,'@',-1))";
    let sql=format!("SELECT m.id FROM 分发组成员 m LEFT JOIN 企业域名 d ON d.域名=split_part(m.成员邮箱,'@',-1)
   WHERE m.分发组id=? AND (EXISTS(SELECT 1 FROM 邮件分发组 g WHERE g.组邮箱={base}) OR d.id IS NULL OR d.是否启用<>1 OR (
     NOT EXISTS(SELECT 1 FROM 邮箱账号凭证 a WHERE a.邮箱地址 IN(m.成员邮箱,{base}) AND a.是否启用=1 AND a.账号状态='正常')
     AND NOT EXISTS(SELECT 1 FROM mail_aliases b WHERE b.address IN(m.成员邮箱,{base}) AND b.forward_enabled=1))) LIMIT 1");
    if exists(c, &sql, vec![g.into()]).await? {
        return Err(conflict(
            "组内仅允许已启用的本地邮箱及可转发的别名，不支持组嵌套或外部地址",
        ));
    }
    Ok(())
}
async fn writes(c: &mut Conn, m: &str, r: &[&str], q: &Params, j: &mut J) -> Reply {
    match (m, r) {
        ("POST", ["domains"]) => {
            let name = required(j, "域名")?.trim().to_lowercase();
            if !valid_domain(&name) {
                return Err(bad("请输入有效域名"));
            }
            j["域名"] = json!(name);
            if text(j, "主机名").is_empty() {
                j["主机名"] = json!(format!("mail.{name}"))
            }
            if !valid_domain(&text(j, "主机名")) {
                return Err(bad("邮件主机名格式错误"));
            }
            let auto = j["自动生成DNS"].as_bool().unwrap_or(true);
            let n = insert(c, "企业域名", j, &format!("域名 {DOMAIN}")).await?;
            if auto {
                regenerate(c, n, j, false).await
            } else {
                Ok(ok(json!({"id":n})))
            }
        }
        ("PUT", ["domains", s]) => {
            if !text(j, "主机名").is_empty() && !valid_domain(&text(j, "主机名")) {
                return Err(bad("邮件主机名格式错误"));
            }
            update(c, "企业域名", id(s)?, j, DOMAIN).await?;
            done()
        }
        ("DELETE", ["domains", s]) => {
            let d = one(
                c,
                "SELECT 域名 FROM 企业域名 WHERE id=? FOR UPDATE",
                vec![id(s)?.into()],
            )
            .await?;
            if exists(c,"SELECT id FROM 邮箱账号凭证 WHERE split_part(邮箱地址,'@',-1)=? UNION ALL SELECT id FROM 邮件分发组 WHERE split_part(组邮箱,'@',-1)=? LIMIT 1",vec![val(&d["域名"]),val(&d["域名"])]).await?{return Err(conflict("请先处理该域名下的邮箱和分发组"))}
            remove(c, "企业域名", id(s)?).await
        }
        ("POST", ["domains", s, "regenerate-dns"]) => {
            let n = id(s)?;
            let mut d = one(
                c,
                "SELECT * FROM 企业域名 WHERE id=? FOR UPDATE",
                vec![n.into()],
            )
            .await?;
            regenerate(
                c,
                n,
                &mut d,
                q.get("regenerate_dkim").is_some_and(|s| s == "true"),
            )
            .await
        }
        ("POST", ["email-aliases"]) => {
            available(c, required(j, "别名邮箱")?).await?;
            let n = insert(
                c,
                "邮箱别名",
                j,
                "用户id 别名邮箱 别名类型 转发到主邮箱 是否可发送 状态 描述",
            )
            .await?;
            Ok(ok(json!({"id":n})))
        }
        ("PUT", ["email-aliases", n]) => {
            update(
                c,
                "邮箱别名",
                id(n)?,
                j,
                "别名类型 转发到主邮箱 是否可发送 状态 描述",
            )
            .await?;
            done()
        }
        ("DELETE", ["email-aliases", n]) => remove(c, "邮箱别名", id(n)?).await,
        ("POST", ["distribution-groups"]) => {
            let addr = required(j, "组邮箱")?.trim().to_lowercase();
            required(j, "组名称")?;
            available(c, &addr).await?;
            j["组邮箱"] = json!(addr);
            let g = insert(c, "邮件分发组", j, &format!("组邮箱 {GROUP}")).await?;
            if j["成员列表"].as_array().is_some_and(|v| !v.is_empty()) {
                add_members(c, g, &addr, &j["成员列表"], "正式成员").await?
            }
            Ok(ok(json!({"id":g})))
        }
        (_, ["distribution-groups", s, ..]) => {
            let g = id(s)?;
            let row = one(
                c,
                "SELECT 组邮箱,投递启用 FROM 邮件分发组 WHERE id=? FOR UPDATE",
                vec![g.into()],
            )
            .await?;
            match (m, &r[2..]) {
                ("PUT", []) => {
                    for k in ["状态", "投递启用"] {
                        if let Some(v) = j.get(k) {
                            let bit = match v {
                                J::Bool(v) => i32::from(*v),
                                v if v == 0 => 0,
                                v if v == 1 => 1,
                                _ => return Err(bad("状态必须为 0 或 1")),
                            };
                            j[k] = json!(bit);
                        }
                    }
                    if j["状态"] == 0 {
                        j["投递启用"] = json!(0)
                    }
                    update(c, "邮件分发组", g, j, &format!("{GROUP} 投递启用")).await?;
                    if j["投递启用"] == 1 && (row["投递启用"] != 1 || q.contains_key("成员版本"))
                    {
                        let expected = q
                            .get("成员版本")
                            .ok_or_else(|| conflict("请重新核对成员名单"))?;
                        valid_delivery(c, g, Some(expected)).await?;
                    }
                }
                ("DELETE", []) => {
                    if row["投递启用"] == 1 {
                        return Err(conflict("请先停用投递"));
                    }
                    return remove(c, "邮件分发组", g).await;
                }
                ("POST", ["members"]) => {
                    let kind = j["成员类型"].as_str().unwrap_or("正式成员");
                    add_members(c, g, &text(&row, "组邮箱"), &j["成员邮箱列表"], kind).await?;
                    if row["投递启用"] == 1 {
                        valid_delivery(c, g, None).await?
                    }
                }
                ("DELETE", ["members", _]) | ("POST", ["members", "batch-remove"]) => {
                    let ns = if m == "DELETE" {
                        vec![id(r[3])?]
                    } else {
                        ids(j, "成员id列表")?
                    };
                    for n in ns {
                        run(
                            c,
                            "DELETE FROM 分发组成员 WHERE id=? AND 分发组id=?",
                            vec![n.into(), g.into()],
                        )
                        .await?;
                    }
                    run(c,"UPDATE 邮件分发组 SET 投递启用=0 WHERE id=? AND NOT EXISTS(SELECT 1 FROM 分发组成员 WHERE 分发组id=?)",vec![g.into(),g.into()]).await?;
                }
                _ => return Err(missing()),
            }
            done()
        }
        _ => Err(missing()),
    }
}

fn dns_config(d: &J) -> J {
    let domain = text(d, "域名");
    let hostname = text(d, "主机名");
    let host = if hostname == domain {
        "@"
    } else {
        hostname
            .strip_suffix(&format!(".{domain}"))
            .filter(|s| !s.is_empty())
            .unwrap_or("mail")
    };
    let raw = json!({"A记录":d["A记录"],"MX记录":d["MX记录"],"SPF记录":d["SPF记录"],"DKIM记录":d["DKIM记录"],"DMARC记录":d["DMARC记录"]});
    let mut records = vec![];
    for (t, host, k, desc) in [
        ("A", host, "A记录", "邮件服务器地址"),
        ("MX", "@", "MX记录", "邮件交换服务器"),
        ("TXT", "@", "SPF记录", "授权发件服务器"),
        ("TXT", "default._domainkey", "DKIM记录", "邮件签名公钥"),
        ("TXT", "_dmarc", "DMARC记录", "身份认证策略"),
    ] {
        let mut rec = json!({"记录类型":t,"主机记录":host,"记录值":raw[k],"说明":desc});
        if t == "MX" {
            rec["优先级"] = json!("10")
        }
        records.push(rec);
    }
    json!({"域名":d["域名"],"记录配置":records,"raw_records":raw})
}
async fn keypair(domain: &str, force: bool) -> Result<String> {
    if !valid_domain(domain) {
        return Err(bad("域名无效"));
    }
    let path = std::path::Path::new("/etc/opendkim/keys").join(domain);
    fs::create_dir_all(&path).await?;
    let key = path.join("default.private");
    let tmp = path.join("default.tmp");
    let create = force || !key.is_file();
    if create {
        let status = Command::new("openssl")
            .args(["genrsa", "-out"])
            .arg(&tmp)
            .arg("2048")
            .output()
            .await?;
        if !status.status.success() {
            return Err(bad("生成 DKIM 密钥失败"));
        }
    }
    let p = Command::new("openssl")
        .args(["rsa", "-in"])
        .arg(if create { &tmp } else { &key })
        .args(["-pubout", "-outform", "DER"])
        .output()
        .await?;
    if !p.status.success() {
        return Err(bad("读取 DKIM 公钥失败"));
    }
    use base64::{Engine, engine::general_purpose::STANDARD};
    let value = format!("v=DKIM1; k=rsa; p={}", STANDARD.encode(p.stdout));
    fs::write(
        path.join("default.txt"),
        format!("default._domainkey IN TXT \"{value}\""),
    )
    .await?;
    if create {
        // 复用邮件容器 opendkim 目录的属主，确保切换密钥后签名服务仍能读取。
        use std::os::unix::fs::{MetadataExt, PermissionsExt, chown};
        let owner = fs::metadata("/etc/opendkim/keys").await?;
        fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600)).await?;
        for p in [&path, &tmp, &path.join("default.txt")] {
            chown(p, Some(owner.uid()), Some(owner.gid()))?;
        }
        fs::rename(&tmp, &key).await?;
    }
    Ok(value)
}
async fn regenerate(c: &mut Conn, n: u64, d: &mut J, force: bool) -> Reply {
    let domain = text(d, "域名");
    let ip = if !text(d, "公网IP").is_empty() {
        text(d, "公网IP")
    } else {
        text(d, "A记录")
    };
    if !ip.is_empty() && ip.parse::<std::net::Ipv4Addr>().is_err() {
        return Err(bad("请输入有效 IPv4 地址"));
    }
    let host = if text(d, "主机名").is_empty() {
        format!("mail.{domain}")
    } else {
        text(d, "主机名")
    };
    let key = keypair(&domain, force).await?;
    let spf = if ip.is_empty() {
        "v=spf1 mx a ~all".into()
    } else {
        format!("v=spf1 mx a ip4:{ip} ~all")
    };
    let data = json!({"A记录":ip,"MX记录":host,"SPF记录":spf,"DMARC记录":"v=DMARC1; p=quarantine","DKIM记录":key});
    update(
        c,
        "企业域名",
        n,
        &data,
        "A记录 MX记录 SPF记录 DMARC记录 DKIM记录",
    )
    .await?;
    Ok(ok(json!({"id":n,"dns_records":data,"DKIM已生成":true})))
}
async fn check(spec: &J) -> Reply {
    let resolver = TokioResolver::builder_tokio().map_err(problem)?.build();
    let mut tasks = tokio::task::JoinSet::new();
    for rec in spec["记录配置"].as_array().unwrap() {
        let (t, h, domain) = (
            text(rec, "记录类型"),
            text(rec, "主机记录"),
            text(spec, "域名"),
        );
        let expected = text(rec, "记录值");
        let resolver = resolver.clone();
        tasks.spawn(async move {
            let name = if h == "@" {
                format!("{domain}.")
            } else {
                format!("{h}.{domain}.")
            };
            let key = format!("{t}_{h}");
            let kind = match t.as_str() {
                "A" => RecordType::A,
                "MX" => RecordType::MX,
                _ => RecordType::TXT,
            };
            let result = tokio::time::timeout(
                std::time::Duration::from_secs(5),
                resolver.lookup(name, kind),
            )
            .await;
            let mut first = J::Null;
            match result {
                Ok(Ok(answers)) => {
                    for record in answers.iter() {
                        let (s, priority) = match record {
                            RData::MX(mx) => (
                                mx.exchange().to_utf8().trim_end_matches('.').to_owned(),
                                mx.preference() == 10,
                            ),
                            RData::TXT(txt) => (
                                String::from_utf8_lossy(&txt.txt_data().concat()).into_owned(),
                                true,
                            ),
                            other => (other.to_string(), true),
                        };
                        if t == "TXT" && h == "@" && !s.starts_with("v=spf1") {
                            continue;
                        }
                        if first.is_null() {
                            first = json!(s)
                        }
                        if priority
                            && !expected.is_empty()
                            && s.trim().trim_end_matches('.')
                                == expected.trim().trim_end_matches('.')
                        {
                            return (key, json!(true), json!(s));
                        }
                    }
                }
                Ok(Err(err)) if err.is_no_records_found() => {}
                _ => return (key, J::Null, J::Null),
            }
            (key, json!(false), first)
        });
    }
    let mut states = json!({});
    let mut actual = json!({});
    while let Some(t) = tasks.join_next().await {
        let (k, status, v) = t.map_err(problem)?;
        states[&k] = status;
        actual[&k] = v
    }
    Ok(ok(json!({"status":states,"actual_values":actual})))
}

// Only runs in the transaction that creates the first administrator. Restarting
// an initialized server can never reset a password or recreate a revoked grant.
pub async fn public_first_run(app: &App, c: &mut Conn) -> Result<()> {
    let domain = env::var("MAIL_DOMAIN").unwrap_or_default().to_lowercase();
    if env::var("MAIL_PUBLIC").as_deref() != Ok("1") || domain.is_empty() {
        return Ok(());
    }
    let host = env::var("MAIL_FQDN").unwrap_or_default().to_lowercase();
    let ip = env::var("MAIL_PUBLIC_IP").unwrap_or_default();
    if !valid_domain(&domain)
        || !valid_domain(&host)
        || !host.ends_with(&format!(".{domain}"))
        || ip.parse::<std::net::Ipv4Addr>().is_err()
    {
        return Err(bad("请检查公网邮箱域、邮件主机名和公网 IPv4"));
    }
    let mut spec = json!({"域名":domain, "主机名":host, "公网IP":ip});
    let n = insert(c, "企业域名", &spec, "域名 主机名").await?;
    let _ = regenerate(c, n, &mut spec, false).await?;
    let addr = env::var("MAIL_INITIAL_SENDER")
        .unwrap_or_default()
        .to_lowercase();
    if !addr.is_empty() {
        if !valid_email(&addr) || !addr.ends_with(&format!("@{domain}")) {
            return Err(bad("初始发件人必须是指定域的完整邮箱地址"));
        }
        let pass = auth::hash(app, &secret("first-mail")).await?;
        let mailbox = scalar(
            c,
            "INSERT INTO 邮箱账号凭证(邮箱地址,邮箱密码,密码强度)
            VALUES (?,?,'强') RETURNING id",
            vec![addr.into(), pass.into()],
        )
        .await?;
        run(
            c,
            "INSERT INTO 域外发送权限(权限名称,应用对象类型,应用对象id,权限类型,优先级)
            VALUES ('首次部署指定的发件邮箱','用户',?,'允许',0)",
            vec![mailbox.into()],
        )
        .await?;
    }
    Ok(())
}
