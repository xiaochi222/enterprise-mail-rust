use super::*;
use std::collections::HashSet;

const DEPT_FIELDS: &str = "部门名称 部门代码 上级部门id 部门描述 负责人 排序 状态";
const DEPT_QUERY: &str = "SELECT d.*,p.部门名称 上级部门名称,(SELECT COUNT(*) FROM 用户对象 u WHERE u.部门id=d.id) 员工数量 FROM 部门 d LEFT JOIN 部门 p ON d.上级部门id=p.id";
const ACCOUNT_COLUMNS: &str = "a.id,a.用户id,a.邮箱地址,a.部门,a.职位,a.\"SMTP服务器\",a.\"SMTP端口\",a.\"SMTP加密方式\",a.\"POP3服务器\",a.\"POP3端口\",a.\"IMAP服务器\",a.\"IMAP端口\",a.账号状态,a.密码强度,a.最后登录时间,a.\"最后登录IP\",a.密码修改时间,a.密码过期天数,a.登录失败次数,a.是否启用,a.备注,a.创建时间,a.更新时间,u.用户名,CASE WHEN a.密码过期天数>0 AND (CURRENT_DATE-a.密码修改时间::date)>a.密码过期天数 THEN 1 ELSE 0 END 密码已过期,(CURRENT_DATE-a.密码修改时间::date) 密码使用天数";
const ACCOUNT_JOIN: &str = "邮箱账号凭证 a LEFT JOIN 用户对象 u ON a.用户id=u.id";
const ACCOUNT_EDIT: &str = "部门 职位 SMTP服务器 SMTP端口 SMTP加密方式 POP3服务器 POP3端口 IMAP服务器 IMAP端口 密码过期天数 账号状态 是否启用 备注";

pub async fn handle(
    app: &App,
    c: &mut Conn,
    m: &str,
    r: &[&str],
    actor: &J,
    q: &Params,
    data: &mut J,
) -> Reply {
    if m == "GET" {
        return reads(c, r, q).await;
    }
    begin(c).await?;
    let out = writes(app, c, m, r, actor, data).await;
    finish(c, out).await
}
async fn reads(c: &mut Conn, r: &[&str], q: &Params) -> Reply {
    let mut f = Filter::new();
    match r{
   ["departments"]|["departments","tree","structure"]=>{
      for(k,expr)in[("status","d.状态=?"),("parent_id","d.上级部门id=?")]{
        if let Some(v)=q.get(k).filter(|v|!v.is_empty()){f.add(expr,v.as_str())}
      }
      if let Some(key)=q.get("keyword"){f.add("CONCAT_WS(' ',d.部门名称,d.部门代码) ILIKE ?",format!("%{key}%"))}
      let sql=format!("{DEPT_QUERY} WHERE {} ORDER BY d.排序,d.id DESC",f.condition());
      let data=rows(c,&sql,f.into_args()).await?;
      if r.len()>1{
        fn tree(data:&[J],parent:&J,depth:usize)->Vec<J>{
          if depth>64{return vec![]}
          data.iter().filter(|x|&x["上级部门id"]==parent).map(|x|{
           let mut node=x.clone();node["children"]=json!(tree(data,&x["id"],depth+1));node
          }).collect()
        }
        return Ok(ok(json!(tree(&data,&J::Null,0))))
      }
      Ok(ok(json!(data)))
   }
   ["departments",n]=>Ok(ok(one(c,&format!("{DEPT_QUERY} WHERE d.id=?"),vec![id(n)?.into()]).await?)),
   ["users"]=>{
     f.by(q,"部门id 状态",false);
     if let Some(k)=q.get("keyword"){f.add("CONCAT_WS(' ',邮箱地址,用户名) ILIKE ?",format!("%{k}%"))}
     Ok(response(f.list(c,q,"用户对象","*","创建时间 DESC,id DESC").await?))
   }
   ["user-groups"]=>{
     f.by(q,"状态",false);
     if let Some(k)=q.get("keyword"){f.add("组名 ILIKE ?",format!("%{k}%"))}
     if let Some(d)=q.get("部门id").filter(|d|!d.is_empty()){f.add("EXISTS(SELECT 1 FROM 用户组部门 x WHERE x.用户组id=g.id AND x.部门id=?)",id(d)?)}
     let mut res=f.list(c,q,"用户组对象 g","g.*,(SELECT COUNT(*) FROM 用户组成员 gm WHERE gm.用户组id=g.id) 成员数量","g.创建时间 DESC,g.id DESC").await?;
     let groups=res["data"].as_array_mut().unwrap();
     if !groups.is_empty(){
       let sql=format!("SELECT x.用户组id,d.id,d.部门名称 FROM 用户组部门 x JOIN 部门 d ON x.部门id=d.id WHERE x.用户组id IN ({}) ORDER BY d.id",vec!["?";groups.len()].join(","));
       let depts=rows(c,&sql,groups.iter().map(|g|val(&g["id"])).collect()).await?;
       for g in groups{
          let d:Vec<_>=depts.iter().filter(|row|row["用户组id"]==g["id"]).collect();
          g["部门"]=json!(d.iter().map(|row|text(row,"部门名称")).collect::<Vec<_>>().join("、"));
          g["部门列表"]=json!(d);
       }
     }
     Ok(response(res))
   }
   ["user-groups",n,"members"]=>Ok(ok(json!(rows(c,"SELECT a.id,a.邮箱地址 用户邮箱,COALESCE(u.用户名,split_part(a.邮箱地址,'@',1)) 用户名,a.部门,a.职位,a.是否启用,gm.加入时间 FROM 用户组成员 gm JOIN 邮箱账号凭证 a ON gm.邮箱账号id=a.id LEFT JOIN 用户对象 u ON u.id=a.用户id WHERE gm.用户组id=? ORDER BY gm.加入时间 DESC,a.id DESC",vec![id(n)?.into()]).await?))),
   ["email-accounts"]=>{
     for k in ["用户id","是否启用","账号状态"]{if let Some(v)=q.get(k).filter(|x|!x.is_empty()){f.add(&format!("a.{k}=?"),v.as_str())}}
     if let Some(v)=q.get("邮箱地址").filter(|x|!x.is_empty()){f.add("a.邮箱地址 ILIKE ?",format!("%{v}%"))}
     Ok(response(f.list(c,q,ACCOUNT_JOIN,ACCOUNT_COLUMNS,"a.创建时间 DESC,a.id DESC").await?))
   }
   ["email-accounts","stats","overview"]=>{
     let mut data=one(c,"SELECT COUNT(*) 总账号数,COUNT(*) FILTER (WHERE 是否启用=1) 启用账号数,COUNT(*) FILTER (WHERE 密码过期天数>0 AND 密码过期天数-(CURRENT_DATE-密码修改时间::date) BETWEEN 0 AND 7) 密码即将过期,COUNT(*) FILTER (WHERE 密码过期天数>0 AND 密码过期天数<(CURRENT_DATE-密码修改时间::date)) 密码已过期,(SELECT COUNT(*) FROM 邮箱登录日志 WHERE 登录时间>=CURRENT_DATE) 今日登录次数,(SELECT COUNT(*) FROM 邮箱登录日志 WHERE 登录时间>=CURRENT_DATE AND 登录结果='失败') 今日登录失败 FROM 邮箱账号凭证",vec![]).await?;
     for name in ["账号状态","密码强度"]{data[format!("{name}分布")]=distribution(c,"邮箱账号凭证",name).await?}
     Ok(ok(data))
   }
   ["email-accounts",n]=>Ok(ok(one(c,&format!("SELECT {ACCOUNT_COLUMNS} FROM {ACCOUNT_JOIN} WHERE a.id=?"),vec![id(n)?.into()]).await?)),
   ["email-accounts",n,"password-history"]=>Ok(ok(json!(rows(c,"SELECT id,账号id,修改人,\"修改IP\",修改时间 FROM 邮箱密码历史 WHERE 账号id=? ORDER BY id DESC LIMIT 20",vec![id(n)?.into()]).await?))),
   ["email-login-logs"]|["email-accounts",_,"login-logs"]=>{
     if r.len()>1{f.add("账号id=?",id(r[1])?)}else{f.by(q,"账号id 登录结果 登录协议",false);f.by(q,"邮箱地址",true)}
     Ok(response(f.list(c,q,"邮箱登录日志","*","登录时间 DESC,id DESC").await?))
   }
   _=>Err(missing())
 }
}
fn strength(p: &str) -> &'static str {
    let score = [
        p.len() >= 8,
        p.len() >= 12,
        p.chars().any(|x| x.is_ascii_lowercase()),
        p.chars().any(|x| x.is_ascii_uppercase()),
        p.chars().any(|x| x.is_ascii_digit()),
        p.chars().any(|x| x.is_ascii_punctuation()),
    ]
    .into_iter()
    .filter(|x| *x)
    .count();
    match score {
        0..=2 => "弱",
        3..=4 => "中",
        _ => "强",
    }
}
async fn group_departments(c: &mut Conn, n: u64, j: &J) -> Result<()> {
    if j.get("部门id列表").is_none() {
        return Ok(());
    }
    let dept = ids(j, "部门id列表")?;
    run(c, "DELETE FROM 用户组部门 WHERE 用户组id=?", vec![n.into()]).await?;
    for d in dept {
        run(
            c,
            "INSERT INTO 用户组部门(用户组id,部门id) VALUES(?,?)",
            vec![n.into(), d.into()],
        )
        .await?;
    }
    Ok(())
}

async fn writes(app: &App, c: &mut Conn, m: &str, r: &[&str], actor: &J, j: &mut J) -> Reply {
    match (m, r) {
        ("POST", ["departments"]) | ("PUT", ["departments", _]) => {
            if m == "POST" || j.get("部门名称").is_some() {
                required(j, "部门名称")?;
            }
            let n = if m == "PUT" { id(r[1])? } else { 0 };
            if !j["上级部门id"].is_null() {
                positive(j, "上级部门id")?;
            }
            let mut ancestor = j["上级部门id"].as_u64();
            let mut visited = HashSet::new();
            while let Some(a) = ancestor {
                if a == n || !visited.insert(a) {
                    return Err(bad("上级部门不能是自身或下属部门"));
                }
                ancestor = one(
                    c,
                    "SELECT 上级部门id FROM 部门 WHERE id=? FOR UPDATE",
                    vec![a.into()],
                )
                .await?["上级部门id"]
                    .as_u64();
            }
            let key = if m == "POST" {
                insert(c, "部门", j, DEPT_FIELDS).await?
            } else {
                update(c, "部门", n, j, DEPT_FIELDS).await?;
                n
            };
            Ok(ok(json!({"id":key})))
        }
        ("DELETE", ["departments", s]) => {
            let n = id(s)?;
            if exists(c,"SELECT id FROM 用户对象 WHERE 部门id=? UNION ALL SELECT id FROM 部门 WHERE 上级部门id=? LIMIT 1",vec![n.into(),n.into()]).await?{return Err(conflict("该部门还有员工或下级部门"))}
            remove(c, "部门", n).await
        }
        ("POST", ["users"]) => {
            required(j, "用户名")?;
            let addr = required(j, "邮箱地址")?;
            if !valid_email(addr) {
                return Err(bad("邮箱地址无效"));
            }
            let a = first(
                c,
                "SELECT id,用户id FROM 邮箱账号凭证 WHERE 邮箱地址=? FOR UPDATE",
                vec![addr.into()],
            )
            .await?;
            if a.as_ref().is_some_and(|v| !v["用户id"].is_null()) {
                return Err(conflict("该邮箱已关联用户"));
            }
            let n = insert(c, "用户对象", j, "用户名 邮箱地址 部门id 职位 状态").await?;
            if let Some(a) = a {
                run(
                    c,
                    "UPDATE 邮箱账号凭证 SET 用户id=? WHERE id=?",
                    vec![n.into(), val(&a["id"])],
                )
                .await?;
                run(
                    c,
                    "UPDATE 用户组成员 SET 用户id=? WHERE 邮箱账号id=? AND 用户id IS NULL",
                    vec![n.into(), val(&a["id"])],
                )
                .await?;
            }
            Ok(ok(json!({"id":n})))
        }
        ("PUT", ["users", n]) => {
            update(c, "用户对象", id(n)?, j, "用户名 部门id 职位 状态").await?;
            done()
        }
        ("DELETE", ["users", s]) => {
            let n = id(s)?;
            run(
                c,
                "UPDATE 用户组成员 SET 用户id=NULL WHERE 用户id=?",
                vec![n.into()],
            )
            .await?;
            run(
                c,
                "UPDATE 邮箱账号凭证 SET 用户id=NULL WHERE 用户id=?",
                vec![n.into()],
            )
            .await?;
            remove(c, "用户对象", n).await
        }
        ("POST", ["user-groups"]) | ("PUT", ["user-groups", _]) => {
            let cols = "组名 描述 类型 状态";
            let group = if m == "POST" {
                required(j, "组名")?;
                insert(c, "用户组对象", j, cols).await?
            } else {
                let n = id(r[1])?;
                one(
                    c,
                    "SELECT id FROM 用户组对象 WHERE id=? FOR UPDATE",
                    vec![n.into()],
                )
                .await?;
                if !fields(j, cols).is_empty() {
                    update(c, "用户组对象", n, j, cols).await?
                }
                n
            };
            group_departments(c, group, j).await?;
            Ok(ok(json!({"id":group})))
        }
        ("DELETE", ["user-groups", n]) => remove(c, "用户组对象", id(n)?).await,
        ("POST" | "PUT", ["user-groups", n, "members"]) => {
            let g = id(n)?;
            one(
                c,
                "SELECT id FROM 用户组对象 WHERE id=? FOR UPDATE",
                vec![g.into()],
            )
            .await?;
            let account_ids = ids(j, "邮箱账号id列表")?;
            if m == "PUT" {
                run(c, "DELETE FROM 用户组成员 WHERE 用户组id=?", vec![g.into()]).await?;
            }
            let mut count = 0;
            for a in account_ids {
                let account = one(
                    c,
                    "SELECT 用户id FROM 邮箱账号凭证 WHERE id=? AND 是否启用=1 FOR UPDATE",
                    vec![a.into()],
                )
                .await?;
                if !exists(
                    c,
                    "SELECT id FROM 用户组成员 WHERE 用户组id=? AND 邮箱账号id=?",
                    vec![g.into(), a.into()],
                )
                .await?
                {
                    count += run(
                        c,
                        "INSERT INTO 用户组成员(用户组id,用户id,邮箱账号id) VALUES(?,?,?)",
                        vec![g.into(), val(&account["用户id"]), a.into()],
                    )
                    .await?;
                }
            }
            Ok(msg(&format!("已添加 {count} 个成员"), J::Null))
        }
        ("DELETE", ["user-groups", g, "members", _])
        | ("POST", ["user-groups", g, "members", "batch-remove"]) => {
            let items = if m == "DELETE" {
                vec![id(r[3])?]
            } else {
                ids(j, "邮箱账号id列表")?
            };
            for a in items {
                run(
                    c,
                    "DELETE FROM 用户组成员 WHERE 用户组id=? AND 邮箱账号id=?",
                    vec![id(g)?.into(), a.into()],
                )
                .await?;
            }
            done()
        }
        ("POST", ["email-accounts"]) => {
            let addr = required(j, "邮箱地址")?.trim().to_lowercase();
            if !valid_email(&addr) {
                return Err(bad("邮箱地址格式有误"));
            }
            let domain = addr.split_once('@').unwrap().1;
            if !exists(
                c,
                "SELECT id FROM 企业域名 WHERE 域名=? AND 是否启用=1 FOR UPDATE",
                vec![domain.into()],
            )
            .await?
            {
                return Err(bad("请先添加并启用企业域名"));
            }
            if exists(
                c,
                "SELECT id FROM 邮件分发组 WHERE 组邮箱=? FOR UPDATE",
                vec![addr.as_str().into()],
            )
            .await?
            {
                return Err(conflict("邮箱已用于分发组"));
            }
            if exists(
                c,
                "SELECT id FROM 邮箱别名 WHERE 别名邮箱=? FOR UPDATE",
                vec![addr.as_str().into()],
            )
            .await?
            {
                return Err(conflict("该邮箱已用于别名"));
            }
            let passwd = required(j, "邮箱密码")?.to_string();
            if passwd.chars().count() < 8 {
                return Err(bad("邮箱密码至少 8 位"));
            }
            let linked = first(
                c,
                "SELECT id FROM 用户对象 WHERE 邮箱地址=? FOR UPDATE",
                vec![addr.as_str().into()],
            )
            .await?;
            j["用户id"] = linked.map(|u| u["id"].clone()).unwrap_or(J::Null);
            j["邮箱地址"] = json!(addr);
            j["密码强度"] = json!(strength(&passwd));
            j["邮箱密码"] = json!(auth::hash(app, &passwd).await?);
            let n = insert(
                c,
                "邮箱账号凭证",
                j,
                &format!("{ACCOUNT_EDIT} 邮箱地址 用户id 密码强度 邮箱密码"),
            )
            .await?;
            Ok(ok(json!({"id":n})))
        }
        ("PUT", ["email-accounts", n]) => {
            update(c, "邮箱账号凭证", id(n)?, j, ACCOUNT_EDIT).await?;
            done()
        }
        ("DELETE", ["email-accounts", s]) => {
            let n = id(s)?;
            let a = one(
                c,
                "SELECT 邮箱地址 FROM 邮箱账号凭证 WHERE id=? FOR UPDATE",
                vec![n.into()],
            )
            .await?;
            if exists(
                c,
                "SELECT id FROM 分发组成员 WHERE 成员邮箱=?",
                vec![val(&a["邮箱地址"])],
            )
            .await?
            {
                return Err(conflict("请先将账号移出分发组"));
            }
            run(
                c,
                "DELETE FROM 用户组成员 WHERE 邮箱账号id=?",
                vec![n.into()],
            )
            .await?;
            remove(c, "邮箱账号凭证", n).await
        }
        (
            "POST",
            [
                "email-accounts",
                s,
                verb @ ("change-password" | "reset-password"),
            ],
        ) => {
            let n = id(s)?;
            let acc = one(
                c,
                "SELECT 邮箱密码 FROM 邮箱账号凭证 WHERE id=? FOR UPDATE",
                vec![n.into()],
            )
            .await?;
            let old = text(&acc, "邮箱密码");
            let next = if *verb == "change-password" {
                if !auth::verify(app, required(j, "旧密码")?, &old).await? {
                    return Err(bad("原邮箱密码错误"));
                }
                required(j, "新密码")?
            } else {
                if actor["角色"] != "超级管理员" {
                    return Err(forbidden());
                }
                required(j, "new_password")?
            };
            if next.chars().count() < 8 {
                return Err(bad("邮箱密码至少 8 位"));
            }
            if auth::verify(app, next, &old).await? {
                return Err(bad("新密码不能与原密码相同"));
            }
            for x in rows(
                c,
                "SELECT 旧密码 FROM 邮箱密码历史 WHERE 账号id=? ORDER BY id DESC LIMIT 5",
                vec![n.into()],
            )
            .await?
            {
                if auth::verify(app, next, &text(&x, "旧密码")).await? {
                    return Err(bad("请勿重复使用最近的密码"));
                }
            }
            let encoded = auth::hash(app, next).await?;
            run(
                c,
                "INSERT INTO 邮箱密码历史(账号id,旧密码,修改人) VALUES(?,?,?)",
                vec![n.into(), old.into(), val(&actor["用户名"])],
            )
            .await?;
            run(c,"UPDATE 邮箱账号凭证 SET 邮箱密码=?,密码强度=?,密码修改时间=NOW(),登录失败次数=0 WHERE id=?",vec![encoded.into(),strength(next).into(),n.into()]).await?;
            done()
        }
        ("POST", ["email-login-logs"]) => {
            insert(
                c,
                "邮箱登录日志",
                j,
                "账号id 邮箱地址 登录IP 登录地点 登录设备 登录协议 登录结果 失败原因",
            )
            .await?;
            done()
        }
        _ => Err(missing()),
    }
}
