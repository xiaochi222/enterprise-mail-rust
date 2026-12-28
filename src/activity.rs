//! 在邮件容器内由 supervisord 启动。只提取认证结果、协议、邮箱及来源 IP。
//! 不读取 Dovecot debug 日志，不把原始日志或认证内容写入管理后台。
use super::*;
use std::{collections::HashSet, net::IpAddr, process::Stdio};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::Command,
};

#[derive(Debug, PartialEq, Eq)]
struct Login {
    email: String,
    ip: IpAddr,
    protocol: &'static str,
    success: bool,
}
fn mailbox(raw: &str) -> Option<String> {
    let mail = raw.trim().to_ascii_lowercase();
    valid_email(&mail).then_some(mail)
}
fn parse(line: &str, smtp: &mut HashSet<String>) -> Option<Login> {
    for (tag, protocol) in [(" imap-login: ", "IMAP"), (" pop3-login: ", "POP3")] {
        if let Some((_, data)) = line.split_once(tag) {
            let success = data.starts_with("Info: Login: user=<");
            if !(success || data.contains("auth failed") || data.contains("Authentication failure"))
            {
                return None;
            }
            let email = mailbox(data.split_once("user=<")?.1.split_once('>')?.0)?;
            let ip = data
                .split_once("rip=")?
                .1
                .split([',', ' '])
                .next()?
                .parse()
                .ok()?;
            return Some(Login {
                email,
                ip,
                protocol,
                success,
            });
        }
    }
    // Postfix 一条认证连接可连续提交多封邮件，只记录第一次确认的用户名。
    let (_, detail) = line.split_once("postfix/")?;
    let (service, body) = detail.split_once("]: ")?;
    if !service.contains("smtpd[") {
        return None;
    }
    if body.starts_with("connect from ") || body.starts_with("disconnect from ") {
        smtp.remove(service);
        return None;
    }
    let (_, client) = body.split_once(": client=")?;
    let ip = client.split_once('[')?.1.split_once(']')?.0.parse().ok()?;
    let email = mailbox(
        client
            .split_once("sasl_username=")?
            .1
            .split([',', ' '])
            .next()?,
    )?;
    if !smtp.insert(service.to_owned()) {
        return None;
    }
    Some(Login {
        email,
        ip,
        protocol: "SMTP",
        success: true,
    })
}

async fn record(pool: &Pool, entry: &Login) -> Result<()> {
    let mut c = pool.get().await?;
    begin(&mut c).await?;
    let out=async{
    let Some(a)=first(&mut c,"SELECT id FROM 邮箱账号凭证 WHERE 邮箱地址=? FOR UPDATE",vec![entry.email.as_str().into()]).await? else{return Ok(())};
    let id=positive(&a,"id")?;
    let ip=entry.ip.to_string();
    let (result,reason)=if entry.success{("成功",val(&J::Null))}else{("失败","邮箱认证失败".into())};
    run(&mut c,"INSERT INTO 邮箱登录日志(账号id,邮箱地址,\"登录IP\",登录协议,登录结果,失败原因) VALUES(?,?,?,?,?,?)",vec![id.into(),entry.email.as_str().into(),ip.as_str().into(),entry.protocol.into(),result.into(),reason]).await?;
    if entry.success{
       run(&mut c,"UPDATE 邮箱账号凭证 SET 最后登录时间=NOW(),\"最后登录IP\"=?,登录失败次数=0 WHERE id=?",vec![ip.into(),id.into()]).await?;
    }else{
       run(&mut c,"UPDATE 邮箱账号凭证 SET 登录失败次数=COALESCE(登录失败次数,0)+1 WHERE id=?",vec![id.into()]).await?;
    }
    Ok(())
 }.await;
    finish(&mut c, out).await
}
pub async fn collect(pool: &Pool) -> Result<()> {
    let mut child = Command::new("tail")
        .args([
            "-q",
            "-n",
            "0",
            "-F",
            "-s",
            "0.25",
            "/var/log/dovecot-info.log",
            "/var/log/mail.log",
        ])
        .kill_on_drop(true)
        .stdout(Stdio::piped())
        .spawn()?;
    let mut data = BufReader::new(child.stdout.take().ok_or_else(missing)?);
    let mut smtp = HashSet::new();
    let mut line = Vec::new();
    loop {
        line.clear();
        if data.read_until(b'\n', &mut line).await? == 0 {
            return Err(problem("日志跟踪进程已退出"));
        }
        if let Some(entry) = parse(&String::from_utf8_lossy(&line), &mut smtp)
            && let Err(err) = record(pool, &entry).await
        {
            eprintln!("写入邮箱登录日志失败 {}", err.0)
        }
    }
}
