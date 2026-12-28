use super::*;
pub async fn handle(c: &mut Conn, m: &str, r: &[&str], user: &J, q: &Params, j: &J) -> Reply {
    match (m,r){
 ("GET",["clamav","status"|"stats"])=>scan_health().await,
 ("GET",["stats"])=>Ok(ok(one(c,"SELECT COUNT(*) 今日邮件总数,COUNT(*) FILTER (WHERE 邮件方向='发送') 今日发送,COUNT(*) FILTER (WHERE 邮件方向='接收') 今日接收,(SELECT COUNT(*) FROM 待审核邮件 WHERE 审核状态='待审核') 待审核邮件数,(SELECT COUNT(*) FROM 用户对象) 用户总数,(SELECT COUNT(*) FROM 用户对象 WHERE 状态=1) 活跃用户数,(SELECT COUNT(*) FROM 敏感词库 WHERE 状态=1) 启用敏感词数,(SELECT COUNT(*) FROM 邮件审核规则 WHERE 状态=1) 启用审核规则数 FROM 邮件收发记录 WHERE 发送时间>=CURRENT_DATE AND 发送时间< CURRENT_DATE+1",vec![]).await?)),
 ("GET",["stats","daily"])=>{
   let days=integer(q,"days",7,90)?;
   Ok(ok(json!(rows(c,"SELECT to_char(发送时间,'YYYY-MM-DD') 日期,COUNT(*) 邮件总数, COUNT(*) FILTER (WHERE 邮件方向='发送') 发送数,COUNT(*) FILTER (WHERE 邮件方向='接收') 接收数 FROM 邮件收发记录 WHERE 发送时间>=CURRENT_DATE-?::integer AND 发送时间<CURRENT_DATE+1 GROUP BY 日期 ORDER BY 日期",vec![(days-1).into()]).await?)))
 }

 ("GET",["audit-logs","options"])=>{
    let mut choices=json!({});
    for k in ["操作人","操作类型","风险级别"]{
       let data:Vec<String>=c.query(&format!("SELECT DISTINCT {k} FROM 邮件审计日志 WHERE {k} IS NOT NULL AND {k}<>'' ORDER BY {k}"),&[]).await?.into_iter().map(|r|r.get(0)).collect();
       choices[k]=json!(data);
    }
    Ok(ok(choices))
 }
 ("GET",["audit-logs"])=>{
    let mut f=Filter::new();
    f.by(q,"操作人 发件人 收件人 主题",true);f.by(q,"风险级别 操作类型",false);
    date_range(&mut f,q,"操作时间")?;
    Ok(response(f.list(c,q,"邮件审计日志","*","操作时间 DESC,id DESC").await?))
 }
 ("GET",["pending-emails"])=>{
    let mut f=Filter::new();
    f.by(q,"发件人 收件人",true);f.by(q,"风险级别 审核状态",false);
    if let Some(kw)=q.get("主题关键词").filter(|s|!s.is_empty()){f.add("主题 ILIKE ?",format!("%{kw}%"))}
    date_range(&mut f,q,"提交时间")?;
    Ok(response(f.list(c,q,"待审核邮件","*,审核人邮箱 审核人,附件信息 附件列表","提交时间 DESC,id DESC").await?))
 }
 ("GET",["pending-emails",n])=>Ok(ok(one(c,"SELECT *,审核人邮箱 审核人,附件信息 附件列表 FROM 待审核邮件 WHERE id=?",vec![id(n)?.into()]).await?)),
 ("POST",["pending-emails",n,"audit"])=>review::decide(c,id(n)?,user,j).await,
 ("GET",[kind @ ("pending-emails"|"mail-records"),n,"attachments",pos])=>{
    let index=pos.parse::<usize>().map_err(|_|bad("附件序号无效"))?;
    let preview=q.get("preview").is_some_and(|s|matches!(s.as_str(),"true"|"1"));
    review::download(c,*kind=="pending-emails",id(n)?,index,preview).await
 }
 ("GET",["mail-records"])=>{
    let mut f=Filter::new();
    f.by(q,"发件人 收件人 邮件主题",true);
    f.by(q,"邮件方向 发送状态 风险等级 是否已读 是否已审计 是否包含附件 传输协议 账号id",false);
    date_range(&mut f,q,"m.发送时间")?;
    Ok(response(f.list(c,q,"邮件收发记录 m LEFT JOIN 邮箱账号凭证 b ON m.账号id=b.id",
       "m.id,m.账号id,m.发件人,m.收件人,m.抄送人,m.密送人,m.邮件主题,m.邮件大小,m.附件数量,m.附件列表,m.邮件方向,m.传输协议,m.\"服务器IP\",m.\"客户端IP\",m.发送时间,m.发送状态,m.失败原因,m.是否包含附件,m.是否已读,m.是否已审计,m.审计人,m.审计时间,m.审计备注,m.敏感词匹配,m.风险等级,m.邮件内容摘要,m.备注,m.创建时间,m.更新时间,b.邮箱地址 关联邮箱","m.发送时间 DESC,m.id DESC").await?))
 }
 ("GET",["mail-records",n])=>Ok(ok(one(c,"SELECT m.*,b.邮箱地址 关联邮箱,b.部门,b.职位 FROM 邮件收发记录 m LEFT JOIN 邮箱账号凭证 b ON m.账号id=b.id WHERE m.id=?",vec![id(n)?.into()]).await?)),
 ("POST",["mail-records"])=>{
    for k in ["发件人","收件人","邮件主题"]{required(j,k)?;}
    let n=insert(c,"邮件收发记录",j,"账号id 发件人 收件人 抄送人 密送人 邮件主题 邮件大小 附件数量 附件列表 邮件方向 传输协议 服务器IP 客户端IP 发送时间 发送状态 失败原因 是否包含附件 是否已读 是否已审计 审计人 审计时间 审计备注 敏感词匹配 风险等级 邮件内容摘要 邮件正文 邮件正文类型 邮件头信息 备注").await?;
    Ok(ok(json!({"id":n})))
 }
 ("PUT",["mail-records",n])=>{update(c,"邮件收发记录",id(n)?,j,"发送状态 失败原因 是否已读 是否已审计 审计人 审计时间 审计备注 风险等级 备注").await?;done()}
 ("DELETE",["mail-records",n])=>{
    let n=id(n)?;
    if exists(c,"SELECT id FROM 待审核邮件 WHERE 邮件id=? AND 审核状态 IN ('待审核','待处理')",vec![n.to_string().into()]).await?{return Err(conflict("邮件待审核，不能删除"))}
    remove(c,"邮件收发记录",n).await
 }
 ("GET",["mail-records","stats",kind])=>stats(c,q,kind).await,
 _=>Err(missing())
 }
}

fn date_range(f: &mut Filter, q: &Params, column: &str) -> Result<()> {
    for (name, suffix) in [
        ("开始日期", ">= ?"),
        ("结束日期", "< (?::date + 1)"),
        ("开始时间", ">= ?"),
        ("结束时间", "<= ?"),
    ] {
        if let Some(v) = q.get(name).filter(|v| !v.is_empty()) {
            if chrono::NaiveDate::parse_from_str(v, "%Y-%m-%d").is_err()
                && chrono::NaiveDateTime::parse_from_str(&v.replace('T', " "), "%Y-%m-%d %H:%M:%S")
                    .is_err()
            {
                return Err(bad("日期格式有误"));
            }
            f.add(&format!("{column} {suffix}"), v.as_str());
        }
    }
    Ok(())
}
const TOTALS: &str = "COUNT(*) 总数,COUNT(*) FILTER (WHERE 邮件方向='发送') 发送数,COUNT(*) FILTER (WHERE 邮件方向='接收') 接收数,COUNT(*) FILTER (WHERE 发送状态='成功') 成功数,COUNT(*) FILTER (WHERE 发送状态='失败') 失败数,COUNT(*) FILTER (WHERE 是否包含附件=1) 附件邮件数,ROUND(SUM(邮件大小)/1048576.0,2) \"总大小MB\"";
async fn stats(c: &mut Conn, q: &Params, kind: &str) -> Reply {
    let mut f = Filter::new();
    date_range(&mut f, q, "发送时间")?;
    match kind {
        "overview" => {
            let mut j=one(c,"SELECT COUNT(*) 总邮件数,COUNT(*) FILTER (WHERE DATE(发送时间)=CURRENT_DATE) 今日邮件数,COUNT(*) FILTER (WHERE DATE(发送时间)=CURRENT_DATE AND 邮件方向='发送') 今日发送数,COUNT(*) FILTER (WHERE DATE(发送时间)=CURRENT_DATE AND 邮件方向='接收') 今日接收数,COUNT(*) FILTER (WHERE DATE(发送时间)=CURRENT_DATE AND 发送状态='失败') 今日失败数,COUNT(*) FILTER (WHERE 是否包含附件=1) 包含附件邮件数 FROM 邮件收发记录",vec![]).await?;
            for key in ["邮件方向", "发送状态"] {
                j[format!("{key}分布")] = distribution(c, "邮件收发记录", key).await?
            }
            j["近7天趋势"]=json!(rows(c,"SELECT to_char(发送时间,'YYYY-MM-DD') 日期,COUNT(*) 数量 FROM 邮件收发记录 WHERE 发送时间>=CURRENT_DATE-6 AND 发送时间<CURRENT_DATE+1 GROUP BY 日期 ORDER BY 日期",vec![]).await?);
            j["邮件大小统计"]=one(c,"SELECT COALESCE(ROUND(SUM(邮件大小)/1048576.0,2),0) \"总大小MB\",COALESCE(ROUND(AVG(邮件大小)/1024,2),0) \"平均大小KB\" FROM 邮件收发记录",vec![]).await?;
            Ok(ok(j))
        }
        "by-account" => {
            let page = integer(q, "page", 1, 1_000_000)?;
            let size = integer(q, "page_size", 20, 100)?;
            let col = q.get("排序字段").map(String::as_str).unwrap_or("总数");
            if !matches!(col, "总数" | "发送数" | "接收数" | "失败数") {
                return Err(bad("无效排序字段"));
            }
            f.by(q, "邮箱地址 部门", true);
            let from = format!(
                "FROM 邮件收发记录 m JOIN 邮箱账号凭证 b ON m.账号id=b.id WHERE {}",
                f.condition()
            );
            let args = f.into_args();
            let total = scalar(
                c,
                &format!("SELECT COUNT(DISTINCT b.id) {from}"),
                args.clone(),
            )
            .await?;
            let list=rows(c,&format!("SELECT b.id 账号id,b.邮箱地址,b.部门,b.职位,{TOTALS},MAX(发送时间) 最后活动时间 {from} GROUP BY b.id ORDER BY {col} DESC,b.id LIMIT {size} OFFSET {}",(page-1)*size),args).await?;
            Ok(response(
                json!({"code":200,"data":list,"total":total,"page":page,"page_size":size}),
            ))
        }
        "by-date" => Ok(ok(
            json!({"统计数据":rows(c,&format!("SELECT to_char(发送时间,'YYYY-MM-DD') 日期,{TOTALS} FROM 邮件收发记录 WHERE {} GROUP BY 日期 ORDER BY 日期",f.condition()),f.into_args()).await?}),
        )),
        "top-senders" | "top-receivers" => {
            let limit = integer(q, "limit", 10, 100)?;
            let (name, direction, cols) = if kind == "top-senders" {
                (
                    "发件人",
                    "发送",
                    "发送数量,COUNT(*) FILTER (WHERE 发送状态='成功') 成功数量,COUNT(*) FILTER (WHERE 发送状态='失败') 失败数量",
                )
            } else {
                (
                    "收件人",
                    "接收",
                    "接收数量,COUNT(*) FILTER (WHERE 是否已读=1) 已读数量,COUNT(*) FILTER (WHERE 是否已读=0) 未读数量",
                )
            };
            f.add("邮件方向=?", direction);
            let sql = format!(
                "SELECT {name},COUNT(*) {cols},ROUND(SUM(邮件大小)/1048576.0,2) \"总大小MB\" FROM 邮件收发记录 WHERE {} GROUP BY {name} ORDER BY COUNT(*) DESC LIMIT {limit}",
                f.condition()
            );
            Ok(ok(json!({"排行榜":rows(c,&sql,f.into_args()).await?})))
        }
        _ => Err(missing()),
    }
}

fn rspamd_pong(response: &[u8]) -> bool {
    let Ok(text) = std::str::from_utf8(response) else {
        return false;
    };
    let Some((header, body)) = text.split_once("\r\n\r\n") else {
        return false;
    };
    let mut status = header.lines().next().unwrap_or("").split_ascii_whitespace();
    matches!(status.next(), Some("HTTP/1.0" | "HTTP/1.1"))
        && status.next() == Some("200")
        && body.trim().eq_ignore_ascii_case("pong")
}

async fn scan_health() -> Reply {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::time::{Duration, timeout};
    if env::var("MAIL_SCAN").as_deref() != Ok("1") {
        return Ok(ok(json!({
            "deployment": deployment(), "enabled": false, "running": false,
            "rspamd_running": null, "ready": false, "message": "本部署未启用垃圾邮件和病毒扫描"
        })));
    }
    let clamav = async {
        let mut socket = tokio::net::TcpStream::connect(("clamav", 3310)).await?;
        socket.write_all(b"zPING\0").await?;
        let mut answer = [0; 5];
        socket.read_exact(&mut answer).await?;
        Ok::<bool, std::io::Error>(&answer == b"PONG\0")
    };
    let rspamd = async {
        let mut socket = tokio::net::TcpStream::connect(("scan", 11333)).await?;
        socket
            .write_all(b"GET /ping HTTP/1.0\r\nHost: scan\r\nConnection: close\r\n\r\n")
            .await?;
        let mut response = Vec::new();
        socket.take(4096).read_to_end(&mut response).await?;
        Ok::<bool, std::io::Error>(response.len() < 4096 && rspamd_pong(&response))
    };
    // Keep the original ClamAV field and check both services within one deadline.
    let limit = Duration::from_secs(3);
    let (virus, spam) = tokio::join!(timeout(limit, clamav), timeout(limit, rspamd));
    let running = matches!(virus, Ok(Ok(true)));
    let rspamd_running = matches!(spam, Ok(Ok(true)));
    Ok(ok(json!({
        "deployment": deployment(), "enabled": true, "running": running,
        "rspamd_running": rspamd_running, "ready": running && rspamd_running,
        "message": if running { "ClamAV 在线" } else { "ClamAV 无响应，请检查服务" }
    })))
}
