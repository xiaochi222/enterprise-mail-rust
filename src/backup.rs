use super::*;
use axum::{
    extract::{FromRequest, Multipart},
    response::{
        Sse,
        sse::{Event, KeepAlive},
    },
};
use std::convert::Infallible;
use tempfile::NamedTempFile;
use tokio::{fs, io::AsyncWriteExt, sync::mpsc};
use tokio_stream::wrappers::UnboundedReceiverStream;
use tokio_util::io::ReaderStream;

type Sender = mpsc::UnboundedSender<std::result::Result<Event, Infallible>>;
fn event(tx: &Sender, data: J) {
    let _ = tx.send(Ok(Event::default().data(data.to_string())));
}
fn progress(tx: &Sender, p: u8, s: &str) {
    event(tx, json!({"status":"progress","message":s,"progress":p}));
}
async fn create(app: &App, tx: &Sender) -> Result<J> {
    progress(tx, 5, "正在读取业务表和 Webmail 数据");
    let mut c = app.pool.get().await?;
    let mut data = snapshot::export(&mut c, &snapshot::names(true)).await?;
    let name = format!(
        "backup_{}_{:08x}",
        chrono::Local::now().format("%Y%m%d_%H%M%S"),
        rand::random::<u32>()
    );
    data["name"] = json!(name);
    data["format"] = json!(bundle::FORMAT);
    data["mail_engine"] = deployment()["mail_engine"].clone();
    let native = data["mail_engine"] == "stalwart";
    progress(
        tx,
        45,
        if native {
            "正在归档审核原件，Stalwart 邮件存储需单独备份"
        } else {
            "正在归档邮箱邮件和待审核原件"
        },
    );
    let meta = tokio::task::spawn_blocking(move || bundle::create(data))
        .await
        .map_err(problem)??;
    Ok(json!({"status":"complete","message":"备份完成","data":meta,"progress":100}))
}
async fn restore(app: &App, name: String, tx: &Sender) -> Result<J> {
    progress(tx, 5, "正在核验文件和备份版本");
    let file = fs::File::open(bundle::path(&name, "tar.gz")?)
        .await
        .map_err(|_| missing())?
        .into_std()
        .await;
    let bundle = tokio::task::spawn_blocking(move || bundle::unpack(file, Some(&name)))
        .await
        .map_err(problem)??;
    let mut c = app.pool.get().await?;
    progress(tx, 30, "正在核对表名、字段和管理员");
    let plan = snapshot::validate(&mut c, &bundle.value, snapshot::Mode::Full).await?;
    progress(tx, 55, "正在合并独立邮件，不覆盖已存在的邮件");
    let files = tokio::task::spawn_blocking(move || bundle::install(bundle.stage, bundle.messages))
        .await
        .map_err(problem)??;
    progress(tx, 80, "正在恢复数据并检查表间关联");
    snapshot::apply(&mut c, plan).await?;
    files.commit();
    app.sessions.write().await.clear();
    Ok(
        json!({"status":"complete","message":"恢复成功，请重新登录","requires_relogin":true,"progress":100}),
    )
}
async fn upload(app: &App, req: Request) -> Reply {
    let mut mp = Multipart::from_request(req, app)
        .await
        .map_err(|_| bad("请使用表单上传备份"))?;
    let mut upload = mp
        .next_field()
        .await
        .map_err(|_| bad("上传数据错误"))?
        .ok_or_else(|| bad("未收到文件"))?;
    if upload.name() != Some("file") || !upload.file_name().is_some_and(|s| s.ends_with(".tar.gz"))
    {
        return Err(bad("请选择 .tar.gz 文件"));
    }
    let file = NamedTempFile::new_in(bundle::DIR)?;
    let mut writer = fs::File::from_std(file.reopen()?);
    let mut len = 0u64;
    while let Some(chunk) = upload
        .chunk()
        .await
        .map_err(|_| bad("上传中断或文件过大"))?
    {
        len += chunk.len() as u64;
        if len > bundle::MAX_ARCHIVE {
            return Err(bad("压缩包超过 500 MiB"));
        }
        writer.write_all(&chunk).await?;
    }
    writer.flush().await?;
    drop(writer);
    let raw = file.reopen()?;
    let data = tokio::task::spawn_blocking(move || bundle::unpack(raw, None))
        .await
        .map_err(problem)??;
    let mut c = app.pool.get().await?;
    snapshot::validate(&mut c, &data.value, snapshot::Mode::Full).await?;
    bundle::publish(file, &data.metadata)?;
    Ok(response(
        json!({"message":"已导入，尚未恢复数据","data":data.metadata}),
    ))
}
async fn list() -> Reply {
    let mut items = vec![];
    let mut reader = fs::read_dir(bundle::DIR).await?;
    while let Some(entry) = reader.next_entry().await? {
        let filename = entry.file_name();
        let Some(name) = filename
            .to_str()
            .and_then(|s| s.strip_suffix(".json"))
            .filter(|n| bundle::valid_name(n))
        else {
            continue;
        };
        if !entry.file_type().await?.is_file()
            || !fs::try_exists(bundle::path(name, "tar.gz")?).await?
        {
            continue;
        }
        let data: J = serde_json::from_slice(&fs::read(entry.path()).await?).map_err(problem)?;
        if data["name"] == name {
            items.push(data)
        }
    }
    items.sort_by(|a, b| b["name"].as_str().cmp(&a["name"].as_str()));
    Ok(response(J::Array(items)))
}
async fn download(name: &str) -> Reply {
    let file = fs::File::open(bundle::path(name, "tar.gz")?)
        .await
        .map_err(|_| missing())?;
    let size = file.metadata().await?.len();
    let mut res = Response::new(Body::from_stream(ReaderStream::new(file)));
    res.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/gzip"),
    );
    res.headers_mut()
        .insert(header::CONTENT_LENGTH, HeaderValue::from(size));
    res.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&format!("attachment; filename=\"{name}.tar.gz\""))
            .map_err(problem)?,
    );
    Ok(res)
}
pub async fn handle(app: &App, m: &str, r: &[&str], req: Request) -> Reply {
    let busy = |_| conflict("正在备份或恢复，请稍后重试");
    if m == "GET" {
        let _guard = app.transfer.try_read().map_err(busy)?;
        auth::authorize(app, &auth::token(req.headers(), m), m, r).await?;
        return match r {
            ["backup", "list"] => list().await,
            ["backup", "download", name] => download(name).await,
            _ => Err(missing()),
        };
    }
    let guard = app.transfer.clone().try_write_owned().map_err(busy)?;
    auth::authorize(app, &auth::token(req.headers(), m), m, r).await?;
    match (m, r) {
        ("POST", ["backup", "upload"]) => upload(app, req).await,
        ("DELETE", ["backup", "delete", name]) => {
            fs::remove_file(bundle::path(name, "tar.gz")?)
                .await
                .map_err(|e| {
                    if e.kind() == std::io::ErrorKind::NotFound {
                        missing()
                    } else {
                        e.into()
                    }
                })?;
            fs::remove_file(bundle::path(name, "json")?).await?;
            Ok(response(json!({"message":"已删除备份"})))
        }
        ("POST", ["backup", "create-with-progress"] | ["backup", "restore-with-progress", _]) => {
            let (tx, rx) = mpsc::unbounded_channel();
            let name = r.get(2).map(|s| s.to_string());
            let app = app.clone();
            // 下载进度的连接中断时，也要完成当前事务或回滚，避免留下半份数据。
            tokio::spawn(async move {
                let result = match name {
                    Some(n) => restore(&app, n, &tx).await,
                    None => create(&app, &tx).await,
                };
                drop(guard);
                match result {
                    Ok(j) => event(&tx, j),
                    Err(e) => event(&tx, json!({"status":"error","message":e.1})),
                }
            });
            Ok(Sse::new(UnboundedReceiverStream::new(rx))
                .keep_alive(KeepAlive::default())
                .into_response())
        }
        _ => Err(missing()),
    }
}
