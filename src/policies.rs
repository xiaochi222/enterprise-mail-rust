use super::*;

struct Rule {
    table: &'static str,
    allowed: &'static str,
    title: &'static str,
}
fn definition(path: &str) -> Result<Rule> {
    let (table, allowed) = match path {
        "domain-rules" => (
            "域名控制规则",
            "规则名称 应用对象类型 应用对象id 控制模式 控制方向 状态",
        ),
        "external-permissions" => (
            "域外发送权限",
            "权限名称 应用对象类型 应用对象id 权限类型 优先级 状态",
        ),
        "group-isolation-rules" => (
            "用户组隔离规则",
            "规则名称 源用户组id 目标用户组id 隔离方向 状态",
        ),
        "cc-rules" => (
            "强制抄送规则",
            "规则名称 监管对象类型 监管对象id 监管邮箱 监管类型 是否显示抄送 状态",
        ),
        "mailbox-blackwhitelist-rules" => (
            "邮箱账号黑白名单规则",
            "规则名称 应用对象类型 应用对象id 控制模式 控制方向 状态",
        ),
        "sensitive-words" => (
            "敏感词库",
            "关键词 规则类型 分类 风险级别 处理动作 附件过滤条件 状态",
        ),
        "attachment-rules" => ("附件规则", "规则名称 规则类型 规则条件 处理动作 状态"),
        "audit-rules" => (
            "邮件审核规则",
            "规则名称 应用对象类型 应用对象id 审核人邮箱 审核超时小时 超时处理 状态",
        ),
        _ => return Err(missing()),
    };
    Ok(Rule {
        table,
        allowed,
        title: allowed.split_whitespace().next().unwrap(),
    })
}
pub async fn handle(c: &mut Conn, m: &str, r: &[&str], q: &Params, data: &J) -> Reply {
    let Some(&path) = r.first() else {
        return Err(missing());
    };
    let rule = definition(path)?;
    let t = rule.table;
    if m == "GET" && r.len() == 1 {
        let mut f = Filter::new();
        let columns = match t {
            "敏感词库" => {
                f.by(q, "规则类型 分类 风险级别", false);
                "r.*"
            }
            "邮箱账号黑白名单规则" => {
                f.by(q, "应用对象类型", false);
                "r.*,CASE r.应用对象类型 WHEN '域名' THEN (SELECT 域名 FROM 企业域名 d WHERE d.id=r.应用对象id) WHEN '邮箱账号' THEN (SELECT 邮箱地址 FROM 邮箱账号凭证 a WHERE a.id=r.应用对象id) ELSE '全部邮箱' END 应用对象名称"
            }
            "用户组隔离规则" => {
                "r.*,(SELECT 组名 FROM 用户组对象 g WHERE g.id=r.源用户组id) 源组名,(SELECT 组名 FROM 用户组对象 g WHERE g.id=r.目标用户组id) 目标组名"
            }
            _ => "r.*",
        };
        let order = if t == "域外发送权限" {
            "r.优先级 DESC,r.id DESC"
        } else {
            "r.id DESC"
        };
        let mut result = f.list(c, q, &format!("\"{t}\" r"), columns, order).await?;
        if matches!(t, "域名控制规则" | "邮箱账号黑白名单规则") {
            let list = result["data"].as_array_mut().unwrap();
            if !list.is_empty() {
                let is_domain = t == "域名控制规则";
                let (table, key, values) = if is_domain {
                    ("域名列表", "域名列表", "域名")
                } else {
                    ("邮箱账号列表", "邮箱账号列表", "邮箱地址,描述")
                };
                let sql = format!(
                    "SELECT 规则id,{values} FROM {table} WHERE 规则id IN ({}) ORDER BY id",
                    vec!["?"; list.len()].join(",")
                );
                let all = rows(c, &sql, list.iter().map(|v| val(&v["id"])).collect()).await?;
                for row in list {
                    let subset = all
                        .iter()
                        .filter(|x| x["规则id"] == row["id"])
                        .map(|x| {
                            if is_domain {
                                x["域名"].clone()
                            } else {
                                json!({"邮箱地址":x["邮箱地址"],"描述":x["描述"]})
                            }
                        })
                        .collect();
                    row[key] = J::Array(subset);
                }
            }
        }
        return Ok(response(result));
    }
    begin(c).await?;
    let result = write(c, &rule, m, r, data).await;
    finish(c, result).await
}
async fn write(c: &mut Conn, rule: &Rule, m: &str, r: &[&str], j: &J) -> Reply {
    let table = rule.table;
    if m == "DELETE" && r.len() == 2 {
        return remove(c, table, id(r[1])?).await;
    }
    let n = match (m, r.len()) {
        ("POST", 1) => {
            let name = required(j, rule.title)?;
            if table == "敏感词库"
                && exists(
                    c,
                    "SELECT id FROM 敏感词库 WHERE 关键词=? AND 规则类型=? FOR UPDATE",
                    vec![name.into(), val(&j["规则类型"])],
                )
                .await?
            {
                return Err(conflict("该规则已存在"));
            }
            insert(c, table, j, rule.allowed).await?
        }
        ("PUT", 2) => {
            let n = id(r[1])?;
            let allowed = if table == "敏感词库" {
                "分类 风险级别 处理动作 附件过滤条件 状态"
            } else {
                rule.allowed
            };
            one(
                c,
                &format!("SELECT id FROM {table} WHERE id=? FOR UPDATE"),
                vec![n.into()],
            )
            .await?;
            if !fields(j, allowed).is_empty() {
                update(c, table, n, j, allowed).await?
            }
            n
        }
        _ => return Err(missing()),
    };
    if table == "用户组隔离规则" {
        let pair = one(
            c,
            "SELECT 源用户组id a,目标用户组id b FROM 用户组隔离规则 WHERE id=?",
            vec![n.into()],
        )
        .await?;
        if pair["a"] == pair["b"] {
            return Err(bad("源组和目标组必须不同"));
        }
    }
    if matches!(
        table,
        "域名控制规则" | "域外发送权限" | "邮箱账号黑白名单规则" | "强制抄送规则" | "邮件审核规则"
    ) {
        let prefix = if table == "强制抄送规则" {
            "监管对象"
        } else {
            "应用对象"
        };
        let rule = one(
            c,
            &format!("SELECT *,{prefix}类型 kind,{prefix}id target FROM {table} WHERE id=?"),
            vec![n.into()],
        )
        .await?;
        let target = match text(&rule, "kind").as_str() {
            "用户" | "邮箱账号" => Some("邮箱账号凭证"),
            "用户组" => Some("用户组对象"),
            "域名" => Some("企业域名"),
            _ => None,
        };
        let enabled = rule["状态"].as_i64() == Some(1);
        if let Some(t) = target
            && enabled
            && !exists(
                c,
                &format!("SELECT id FROM {t} WHERE id=?"),
                vec![val(&rule["target"])],
            )
            .await?
        {
            return Err(bad("规则对象不存在，请重新选择"));
        }
        if table == "强制抄送规则" && enabled {
            for addr in text(&rule, "监管邮箱").split(',') {
                let dest = addr.trim().to_lowercase();
                if !valid_email(&dest)
                    || !exists(
                        c,
                        "SELECT address FROM active_mailboxes WHERE address=?",
                        vec![dest.into()],
                    )
                    .await?
                {
                    return Err(bad("强制抄送仅支持已启用的本地邮箱"));
                }
            }
        }
        if table == "邮件审核规则"
            && enabled
            && (!valid_email(&text(&rule, "审核人邮箱"))
                || !matches!(rule["审核超时小时"].as_i64(), Some(1..=8760)))
        {
            return Err(bad("请填写审核人邮箱和 1 至 8760 的审核超时小时数"));
        }
    }
    if table == "附件规则" {
        let row = one(
            c,
            "SELECT 规则类型,规则条件 FROM 附件规则 WHERE id=?",
            vec![n.into()],
        )
        .await?;
        let condition = text(&row, "规则条件");
        let valid = match text(&row, "规则类型").as_str() {
            "附件数量" | "文件大小" => condition.trim().parse::<u32>().is_ok_and(|v| v > 0),
            "文件类型" => condition.split(',').all(|e| {
                let ext = e.trim().trim_start_matches('.');
                !ext.is_empty() && ext.chars().all(|c| c.is_ascii_alphanumeric())
            }),
            "内容检测" => !condition.trim().is_empty(),
            _ => false,
        };
        if !valid {
            return Err(bad("请填写扩展名列表、正整数阈值或文本附件关键词"));
        }
    }
    if matches!(table, "域名控制规则" | "邮箱账号黑白名单规则") {
        let domains = table == "域名控制规则";
        let key = if domains {
            "域名列表"
        } else {
            "邮箱账号列表"
        };
        if m == "POST" || j.get(key).is_some() {
            let values = j[key]
                .as_array()
                .filter(|a| !a.is_empty())
                .ok_or_else(|| bad("规则列表不能为空"))?;
            run(
                c,
                &format!("DELETE FROM {key} WHERE 规则id=?"),
                vec![n.into()],
            )
            .await?;
            let mut seen = std::collections::HashSet::new();
            for v in values {
                let name = if domains {
                    v.as_str().unwrap_or_default()
                } else {
                    required(v, "邮箱地址")?
                }
                .trim()
                .to_lowercase();
                if !seen.insert(name.clone()) {
                    continue;
                }
                if domains {
                    if !valid_domain(name.strip_prefix("*.").unwrap_or(&name)) {
                        return Err(bad("域名格式有误"));
                    }
                    run(
                        c,
                        "INSERT INTO 域名列表 (规则id,域名) VALUES(?,?)",
                        vec![n.into(), name.into()],
                    )
                    .await?;
                } else {
                    if !valid_email(&name) {
                        return Err(bad("邮箱地址格式有误"));
                    }
                    run(
                        c,
                        "INSERT INTO 邮箱账号列表(规则id,邮箱地址,描述) VALUES(?,?,?)",
                        vec![n.into(), name.into(), val(&v["描述"])],
                    )
                    .await?;
                }
            }
        }
    }
    Ok(ok(json!({"id":n})))
}
