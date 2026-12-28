use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use mailparse::{MailAddr, ParsedMail};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use tokio::{
    fs,
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::TcpStream,
    time::{Duration, timeout},
};

const MARK: &str = "!mail-system-base64!\n";
fn archive(raw: &[u8]) -> String {
    match std::str::from_utf8(raw) {
        Ok(s) if !s.starts_with(MARK) => s.to_string(),
        _ => format!("{MARK}{}", STANDARD.encode(raw)),
    }
}
fn unarchive(s: &str) -> Result<Vec<u8>> {
    match s.strip_prefix(MARK) {
        Some(encoded) => STANDARD
            .decode(encoded)
            .map_err(|_| conflict("邮件归档数据不完整")),
        None => Ok(s.as_bytes().to_vec()),
    }
}
fn record_id(row: &J) -> Result<u64> {
    row["邮件id"]
        .as_u64()
        .or_else(|| text(row, "邮件id").parse().ok())
        .filter(|n| *n > 0)
        .ok_or_else(|| conflict("没有有效的关联邮件编号"))
}
async fn original(
    c: &mut Conn,
    record: u64,
    path: &str,
    complete: bool,
) -> Result<(Vec<u8>, Option<String>)> {
    let spool = format!("/var/spool/mail_audit/mail_{record}.eml");
    if (path.is_empty() || path == spool)
        && fs::symlink_metadata(&spool)
            .await
            .is_ok_and(|m| m.is_file() && m.len() > 0)
    {
        return Ok((fs::read(&spool).await?, Some(spool)));
    }
    let j = one(
        c,
        "SELECT 邮件原始内容,邮件大小 FROM 邮件收发记录 WHERE id=?",
        vec![record.into()],
    )
    .await?;
    let bytes = unarchive(j["邮件原始内容"].as_str().unwrap_or_default())?;
    if bytes.is_empty() || complete && j["邮件大小"].as_u64() != Some(bytes.len() as u64) {
        return Err(conflict("缺少完整邮件原文"));
    }
    Ok((bytes, None))
}
fn files<'a, 'b>(mail: &'a ParsedMail<'b>, out: &mut Vec<(&'a ParsedMail<'b>, String)>) {
    let disp = mail.get_content_disposition();
    let name = disp
        .params
        .get("filename")
        .or_else(|| disp.params.get("filename*"))
        .or_else(|| mail.ctype.params.get("name"));
    if let Some(name) = name.filter(|s| !s.is_empty()) {
        out.push((mail, name.clone()));
    } else if matches!(disp.disposition, mailparse::DispositionType::Attachment) {
        out.push((mail, "attachment.bin".into()));
    } else {
        for p in &mail.subparts {
            files(p, out)
        }
    }
}
fn attachment(raw: &[u8], index: usize, recorded: &J, preview: bool) -> Reply {
    let mail = mailparse::parse_mail(raw).map_err(|_| conflict("邮件原文解析失败"))?;
    let mut parts = Vec::new();
    files(&mail, &mut parts);
    let expected = &recorded[index];
    let Some((part, filename)) = parts.get(index) else {
        return Err(if expected.is_null() {
            missing()
        } else {
            conflict("邮件原文不完整，无法还原附件")
        });
    };
    let bytes = part.get_body_raw().map_err(|_| conflict("附件编码有误"))?;
    if let Some(len) = expected
        .get("附件大小")
        .or_else(|| expected.get("size"))
        .and_then(|v| v.as_u64().or_else(|| v.as_str()?.parse().ok()))
        && len != bytes.len() as u64
    {
        return Err(conflict("附件长度和记录不一致"));
    }
    let name = expected["附件名称"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or(filename);
    let safe_name = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("file")
        .chars()
        .filter(|c| !c.is_control())
        .take(200)
        .collect::<String>();
    let ctype = part.ctype.mimetype.to_ascii_lowercase();
    let allowed = matches!(
        ctype.as_str(),
        "text/plain"
            | "text/csv"
            | "application/pdf"
            | "image/jpeg"
            | "image/png"
            | "image/gif"
            | "image/webp"
    );
    let disposition = if preview && allowed {
        "inline"
    } else {
        "attachment"
    };
    let media = match ctype.as_str() {
        "text/plain" => "text/plain; charset=utf-8",
        "text/csv" => "text/csv; charset=utf-8",
        v if allowed => v,
        _ => "application/octet-stream",
    };
    let mut res = Response::new(Body::from(bytes));
    let h = res.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(media).map_err(problem)?,
    );
    h.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&format!(
            "{disposition}; filename*=UTF-8''{}",
            utf8_percent_encode(&safe_name, NON_ALPHANUMERIC)
        ))
        .map_err(problem)?,
    );
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("sandbox; default-src 'none'"),
    );
    Ok(res)
}
pub async fn download(c: &mut Conn, pending: bool, n: u64, index: usize, preview: bool) -> Reply {
    let sql = if pending {
        "SELECT 邮件id,邮件原文路径,附件信息 附件列表 FROM 待审核邮件 WHERE id=?"
    } else {
        "SELECT id 邮件id,附件列表 FROM 邮件收发记录 WHERE id=?"
    };
    let row = one(c, sql, vec![n.into()]).await?;
    let (raw, _) = original(c, record_id(&row)?, &text(&row, "邮件原文路径"), false).await?;
    tokio::task::spawn_blocking(move || attachment(&raw, index, &row["附件列表"], preview))
        .await
        .map_err(problem)?
}

fn recipients(s: &str) -> Result<Vec<String>> {
    let parsed = mailparse::addrparse(s).map_err(|_| conflict("信封地址无法解析"))?;
    let mut out = vec![];
    for address in parsed.iter() {
        let addresses = match address {
            MailAddr::Single(a) => std::slice::from_ref(a),
            MailAddr::Group(g) => g.addrs.as_slice(),
        };
        for a in addresses {
            if !valid_email(&a.addr) {
                return Err(conflict("存在无效的信封地址，尚未投递"));
            }
            if !out.contains(&a.addr) {
                out.push(a.addr.clone())
            }
        }
    }
    if out.is_empty() {
        return Err(conflict("缺少收件人，尚未投递"));
    }
    Ok(out)
}
fn smtp_body(raw: &[u8]) -> Vec<u8> {
    let mut data = Vec::with_capacity(raw.len() + 128);
    for line in raw.split_inclusive(|b| *b == b'\n') {
        let line = line.strip_suffix(b"\n").unwrap_or(line);
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if line.starts_with(b".") {
            data.push(b'.')
        }
        data.extend_from_slice(line);
        data.extend_from_slice(b"\r\n");
    }
    data.extend_from_slice(b".\r\n");
    data
}
type Channel = BufReader<TcpStream>;
async fn reply(socket: &mut Channel) -> std::io::Result<u16> {
    let mut line = String::new();
    for _ in 0..100 {
        line.clear();
        if socket.read_line(&mut line).await? == 0 || line.len() > 2048 {
            return Err(std::io::Error::other("invalid SMTP reply"));
        }
        if line.as_bytes().get(3) != Some(&b'-') {
            return line
                .get(..3)
                .and_then(|v| v.parse().ok())
                .ok_or_else(|| std::io::Error::other("invalid SMTP code"));
        }
    }
    Err(std::io::Error::other("invalid SMTP response"))
}
async fn command(socket: &mut Channel, cmd: &str, expected: u16) -> std::io::Result<()> {
    socket.get_mut().write_all(cmd.as_bytes()).await?;
    let code = reply(socket).await?;
    if code == expected || expected == 250 && code == 251 {
        Ok(())
    } else {
        Err(std::io::Error::other(format!("SMTP reply {code}")))
    }
}
async fn send(sender: &str, to: &[String], raw: &[u8]) -> Result<()> {
    let failed = || {
        Error(
            StatusCode::BAD_GATEWAY,
            "邮件服务器未接受投递，可重试".into(),
        )
    };
    let mut socket = timeout(Duration::from_secs(20), async {
        let mut s = BufReader::new(TcpStream::connect(("mailserver", 10026)).await?);
        command(&mut s, "", 220).await?;
        command(&mut s, "EHLO mail-admin.local\r\n", 250).await?;
        command(&mut s, &format!("MAIL FROM:<{sender}>\r\n"), 250).await?;
        for dest in to {
            command(&mut s, &format!("RCPT TO:<{dest}>\r\n"), 250).await?
        }
        command(&mut s, "DATA\r\n", 354).await?;
        Ok::<_, std::io::Error>(s)
    })
    .await
    .map_err(|_| failed())?
    .map_err(|_| failed())?;
    // DATA 之后连接中断时，服务器有可能已接收。保留投递中标记，避免重试导致重复邮件。
    let result = timeout(Duration::from_secs(30), async {
        socket.get_mut().write_all(&smtp_body(raw)).await?;
        reply(&mut socket).await
    })
    .await;
    match result {
        Ok(Ok(200..=299)) => {
            let _ = socket.get_mut().write_all(b"QUIT\r\n").await;
            Ok(())
        }
        Ok(Ok(400..=599)) => Err(failed()),
        _ => Err(Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "未收到队列确认，请核对邮件队列后再处理".into(),
        )),
    }
}
pub async fn decide(c: &mut Conn, n: u64, user: &J, j: &J) -> Reply {
    let action = required(j, "操作")?;
    if !matches!(action, "放行" | "拒绝") {
        return Err(bad("请选择放行或拒绝"));
    }
    let note = text(j, "审核意见");
    if note.len() > 10000 {
        return Err(bad("审核意见过长"));
    }
    let release = action == "放行";
    let operator = required(user, "用户名")?;
    begin(c).await?;
    let reservation=async{
   let row=one(c,"SELECT * FROM 待审核邮件 WHERE id=? FOR UPDATE",vec![n.into()]).await?;
   if !matches!(row["审核状态"].as_str(),Some("待审核"|"待处理")){return Err(conflict("已审核，不能重复操作"))}
   let record=record_id(&row)?;
   if exists(c,"SELECT id FROM 邮件审计日志 WHERE 邮件id=? AND 操作类型='放行投递中' LIMIT 1",vec![record.to_string().into()]).await?{return Err(conflict("该邮件已在投递中，请核对队列"))}
   let old_note=text(&row,"审核意见");
   let warning=old_note.ends_with("处理建议: 检测到敏感词,建议审查")&&!old_note.contains("附件过滤:");
   let pending=if release&&!warning{
      let (raw,file)=original(c,record,&text(&row,"邮件原文路径"),true).await?;
      let from=text(&row,"发件人");
      let from=if from.is_empty()||from=="<>"{String::new()}else{recipients(&from)?.remove(0)};
      let to=recipients(required(&row,"收件人")?)?;
      Some((from,to,raw,file))
   }else{None};
   let (kind,status)=if pending.is_some(){("放行投递中","等待确认")}else if release{("邮件审核放行",action)}else{("邮件审核拒绝",action)};
   let log=scalar(c,"INSERT INTO 邮件审计日志 (邮件id,操作类型,操作人,发件人,收件人,主题,触发规则,处理结果,详细信息,风险级别) VALUES (?,?,?,?,?,?,LEFT(?,255),?,?,?) RETURNING id",vec![record.to_string().into(),kind.into(),operator.into(),val(&row["发件人"]),val(&row["收件人"]),val(&row["主题"]),val(&row["触发规则"]),status.into(),note.as_str().into(),val(&row["风险级别"])]).await?;
   Ok((record,pending,warning,log))
 }.await;
    let (record, pending, warning, log) = match reservation {
        Ok(data) => data,
        Err(e) => return finish(c, Err(e)).await,
    };
    if let Some((from, to, raw, _)) = pending.as_ref() {
        c.batch_execute("COMMIT").await?;
        if let Err(e) = send(from, to, raw).await {
            if e.0 == StatusCode::BAD_GATEWAY {
                run(
                    c,
                    "UPDATE 邮件审计日志 SET 操作类型='放行投递失败',处理结果='失败' WHERE id=?",
                    vec![log.into()],
                )
                .await?;
            }
            return Err(e);
        }
        begin(c).await?;
    }
    let result=async{
    if let Some((_,_,raw,_))=&pending{
       run(c,"UPDATE 邮件审计日志 SET 操作类型='邮件审核放行',处理结果='放行' WHERE id=?",vec![log.into()]).await?;
       run(c,"UPDATE 邮件收发记录 SET 邮件原始内容=?,邮件大小=? WHERE id=?",vec![archive(raw).into(),raw.len().into(),record.into()]).await?;
    }
    let state=if release{"已放行"}else{"已拒绝"};
    let status=if release||warning{"成功"}else{"失败"};
    let changed=run(c,"UPDATE 待审核邮件 SET 审核状态=?,审核人邮箱=?,审核时间=NOW(),审核意见=?,邮件原文路径=CASE WHEN ?::boolean THEN NULL ELSE 邮件原文路径 END WHERE id=? AND 审核状态 IN ('待审核','待处理')",vec![state.into(),operator.into(),note.into(),release.into(),n.into()]).await?;
    if changed!=1{return Err(conflict("审核状态已改变，请检查投递记录"))}
    run(c,"UPDATE 邮件收发记录 SET 发送状态=?,是否已审计=1,审计人=?,审计时间=NOW() WHERE id=?",vec![status.into(),operator.into(),record.into()]).await?;
    Ok(())
 }.await;
    finish(c, result).await?;
    if let Some((_, _, _, Some(file))) = pending {
        let _ = fs::remove_file(file).await;
    }
    Ok(msg(&format!("{action}成功"), J::Null))
}
