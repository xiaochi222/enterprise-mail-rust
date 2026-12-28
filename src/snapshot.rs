//! 配置 JSON 与整库包共用白名单、精确字段校验和事务恢复。
//! 恢复过程只对已知表执行参数化语句，压缩包中的文本从不作为 SQL 执行。
use super::*;
use futures_util::TryStreamExt;
use std::collections::BTreeSet;

pub const CONFIG: &[&str] = &[
    "系统设置",
    "系统配置",
    "管理员",
    "部门",
    "企业域名",
    "用户对象",
    "用户组对象",
    "用户组部门",
    "用户组成员",
    "邮箱别名",
    "邮件分发组",
    "分发组成员",
    "邮箱账号凭证",
    "域名控制规则",
    "域名列表",
    "域外发送权限",
    "用户组隔离规则",
    "强制抄送规则",
    "邮箱账号黑白名单规则",
    "邮箱账号列表",
    "敏感词库",
    "附件规则",
    "邮件审核规则",
    "用户",
];
pub const LOGS: &[&str] = &["邮件审计日志", "告警记录"];
pub const RECORDS: &[&str] = &["邮件收发记录", "待审核邮件", "邮件归档"];
const OTHER: &[&str] = &[
    "别名",
    "域名",
    "统计数据",
    "邮箱密码历史",
    "邮箱登录日志",
    "配置备份历史",
    "附件归档",
];
// Webmail 登录会话和缓存仅清空，绝不从旧包恢复。
const WEB: &[&str] = &[
    "collected_addresses",
    "contactgroupmembers",
    "contactgroups",
    "contacts",
    "dictionary",
    "filestore",
    "identities",
    "responses",
    "searches",
    "system",
    "users",
];
const TEMP: &[&str] = &[
    "cache",
    "cache_index",
    "cache_messages",
    "cache_shared",
    "cache_thread",
    "session",
];
pub fn names(full: bool) -> Vec<&'static str> {
    let mut v = [CONFIG, LOGS, RECORDS].concat();
    if full {
        v.extend_from_slice(OTHER);
        v.extend_from_slice(WEB)
    }
    v
}
pub fn now() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}
pub async fn export(c: &mut Conn, tables: &[&str]) -> Result<J> {
    let allowed = names(true);
    if tables.is_empty() || tables.iter().any(|t| !allowed.contains(t)) {
        return Err(bad("不支持的备份表"));
    }
    c.batch_execute("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .await?;
    let out = async {
        let mut dump = json!({});
        let mut bytes=0usize;
        for &table in tables {
            // MVCC 更新可能改变物理行序。按业务主键导出，便于逐行核对恢复结果。
            let order = match table {
                "contactgroupmembers" => "contactgroup_id, contact_id",
                "dictionary" => "user_id, language",
                "system" => "name",
                _ => web_sequence(table).map(|(_, key)| key).unwrap_or("id"),
            };
            let sql=format!("SELECT to_jsonb(t) FROM \"{table}\" AS t ORDER BY {order}");
            let stream=c.query_raw(&sql, std::iter::empty::<&str>()).await?;
            tokio::pin!(stream);
            let mut data=Vec::new();
            while let Some(row)=stream.try_next().await? {
                let value:J=row.try_get(0)?;
                bytes+=serde_json::to_vec(&value).map_err(problem)?.len()+1;
                if bytes>128<<20{return Err(bad("数据库记录超过 128 MiB 单包上限，请使用数据库工具单独备份"))}
                data.push(value);
            }
            dump[table]=J::Array(data);
        }
        Ok(json!({"backup_time":now(),"backup_version":env!("CARGO_PKG_VERSION"),"database":"postgresql","tables":tables,"data":dump}))
    }.await;
    finish(c, out).await
}
pub fn unpack(j: &J) -> Result<&serde_json::Map<String, J>> {
    let j = if j["code"] == 200 { &j["data"] } else { j };
    let j = if j["data"].is_object() { &j["data"] } else { j };
    j.as_object()
        .filter(|m| !m.is_empty())
        .ok_or_else(|| bad("无效的配置备份"))
}

#[derive(PartialEq, Eq, Clone, Copy)]
pub enum Mode {
    Config,
    History,
    Full,
    Clear,
}

pub struct Plan<'a> {
    sets: Vec<(&'a str, &'a [J])>,
    skipped: Vec<&'a str>,
    full: bool,
}

pub async fn validate<'a>(c: &mut Conn, payload: &'a J, mode: Mode) -> Result<Plan<'a>> {
    let data = unpack(payload)?;
    let full = mode == Mode::Full;
    let allowed = names(full || mode == Mode::Clear);
    if full && (data.len() != allowed.len() || allowed.iter().any(|t| !data.contains_key(*t))) {
        return Err(bad("整库备份缺表或版本不兼容"));
    }
    let mut sets = vec![];
    let mut skipped = vec![];
    for (table, rows) in data {
        let table = table.as_str();
        let rows = rows.as_array().ok_or_else(|| bad("备份表必须为数组"))?;
        if (matches!(table, "邮件记录" | "用户组" | "管理员操作日志") && rows.is_empty())
            || (mode == Mode::History && (LOGS.contains(&table) || RECORDS.contains(&table)))
        {
            skipped.push(table);
            continue;
        }
        if !allowed.contains(&table) {
            return Err(bad("备份中存在未知表"));
        }
        if table == "管理员"
            && !rows.iter().any(|r| {
                r["状态"] == 1
                    && r["角色"] == "超级管理员"
                    && r["密码"].as_str().is_some_and(|s| !s.is_empty())
            })
        {
            return Err(conflict("至少需要保留一名启用的超级管理员"));
        }
        if table == "系统设置" && !rows.iter().any(|r| r["id"] == 1) {
            return Err(conflict("系统设置缺少主记录"));
        }
        if table == "系统设置" {
            for row in rows {
                for key in ["Logo地址", "Roundcube_Logo"] {
                    if let Some(url) = row[key].as_str().filter(|v| !v.is_empty()) {
                        settings::image_name(url)?;
                    }
                }
            }
        }
        let fields:Vec<String>=c.query("SELECT column_name::text FROM information_schema.columns WHERE table_schema='public' AND table_name=$1 ORDER BY ordinal_position",&[&table]).await?.into_iter().map(|r|r.get(0)).collect();
        if fields.is_empty()
            || rows.iter().any(|r| {
                !r.as_object().is_some_and(|obj| {
                    let old_hold = table == "待审核邮件" && !obj.contains_key("到期动作");
                    obj.len() + usize::from(old_hold) == fields.len()
                        && fields
                            .iter()
                            .all(|k| obj.contains_key(k) || old_hold && k == "到期动作")
                })
            })
        {
            return Err(bad(format!("{table} 字段与当前版本不一致")));
        }
        sets.push((table, rows.as_slice()));
    }
    if sets.is_empty() {
        return Err(bad("没有可恢复的数据"));
    }
    Ok(Plan {
        sets,
        skipped,
        full,
    })
}
// Roundcube 的序列名并非 identity，顺序与其 PostgreSQL 建表脚本一致。
fn web_sequence(table: &str) -> Option<(&'static str, &'static str)> {
    Some(match table {
        "users" => ("users_seq", "user_id"),
        "identities" => ("identities_seq", "identity_id"),
        "responses" => ("responses_seq", "response_id"),
        "collected_addresses" => ("collected_addresses_seq", "address_id"),
        "contacts" => ("contacts_seq", "contact_id"),
        "contactgroups" => ("contactgroups_seq", "contactgroup_id"),
        "searches" => ("searches_seq", "search_id"),
        "filestore" => ("filestore_seq", "file_id"),
        _ => return None,
    })
}
async fn restart_sequence(c: &mut Conn, table: &str) -> Result<()> {
    let (command, key) = if let Some((seq, key)) = web_sequence(table) {
        (format!("ALTER SEQUENCE \"{seq}\""), key)
    } else if WEB.contains(&table) {
        return Ok(());
    } else {
        (format!("ALTER TABLE \"{table}\" ALTER COLUMN id"), "id")
    };
    let sql = format!("SELECT GREATEST(COALESCE(MAX(\"{key}\"),0)::bigint+1,1) FROM \"{table}\"");
    let next = scalar(c, &sql, vec![]).await?;
    // RESTART 随事务回滚，恢复失败时不会遗留错误的下一条记录编号。
    c.batch_execute(&format!("{command} RESTART WITH {next}"))
        .await?;
    Ok(())
}
pub async fn apply(c: &mut Conn, mut plan: Plan<'_>) -> Result<J> {
    begin(c).await?;
    let saved=async {
        c.batch_execute("SET LOCAL lock_timeout='10s'; SET CONSTRAINTS ALL DEFERRED").await?;
        let changed:BTreeSet<_>=plan.sets.iter().map(|(name,_)|*name).collect();
        if plan.full {
            for table in TEMP {
                c.batch_execute(&format!("DELETE FROM \"{table}\"")).await?;
            }
        }
        // Webmail 约束即时生效。先删除子记录，恢复时先写主记录。
        plan.sets.sort_by_key(|(t,_)|match *t{
            "users"=>0,
            "contactgroupmembers"=>2,
            _=>1
        });
        for (table,_) in plan.sets.iter().rev(){
            c.batch_execute(&format!("DELETE FROM \"{table}\"")).await?;
        }
        for (table,rows) in plan.sets {
            let sql=format!("INSERT INTO \"{table}\" SELECT * FROM jsonb_populate_recordset(NULL::\"{table}\", $1::jsonb)");
            for chunk in rows.chunks(256) {
                let data=J::Array(chunk.to_vec());
                c.execute(&sql,&[&data]).await?;
            }
        }
        // A restored hold must never send a second copy without an explicit review.
        if changed.contains("待审核邮件") {
            c.batch_execute("UPDATE 待审核邮件 SET 到期动作=NULL WHERE 到期动作 IS NOT NULL").await?;
        }
        c.batch_execute("SET CONSTRAINTS ALL IMMEDIATE").await?;
        for table in &changed {
            restart_sequence(c,table).await?;
        }
        Ok(json!({"restored":changed,"failed":[],"skipped":plan.skipped,"requires_relogin":true}))
    }.await;
    finish(c, saved).await
}
pub async fn restore(app: &App, c: &mut Conn, payload: &J, mode: Mode) -> Reply {
    let plan = validate(c, payload, mode).await?;
    let out = apply(c, plan).await?;
    app.sessions.write().await.clear();
    Ok(msg("恢复成功，请重新登录", out))
}
pub async fn clear(c: &mut Conn, j: &J) -> Reply {
    if j["确认"] != "删除全部数据" {
        return Err(bad("请输入完整的删除确认文字"));
    }
    let mut payload = json!({});
    for t in names(true) {
        if !matches!(
            t,
            "管理员" | "系统设置" | "系统配置" | "配置备份历史" | "system"
        ) {
            payload[t] = json!([])
        }
    }
    let mut plan = validate(c, &payload, Mode::Clear).await?;
    plan.full = true;
    apply(c, plan).await?;
    Ok(msg("业务表已清空，独立的邮件文件及备份仍保留", J::Null))
}
