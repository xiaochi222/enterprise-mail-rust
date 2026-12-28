use super::*;
use axum::extract::{FromRequest, Multipart};
use snapshot::{CONFIG, LOGS, Mode};
use tokio::fs;
const UPLOADS: &str = "/app/uploads";
const EXTENSIONS: [&str; 4] = ["png", "jpg", "gif", "webp"];
pub async fn handle(
    app: &App,
    c: &mut Conn,
    m: &str,
    r: &[&str],
    user: &J,
    _q: &Params,
    j: &J,
) -> Reply {
    match (m,r){
 ("GET",["settings"])=>Ok(ok(one(c,"SELECT * FROM 系统设置 WHERE id=1",vec![]).await?)),
 ("PUT",["settings"])=>{
    if j.get("登录超时时间").is_some()&&!(1..=1440).contains(&positive(j,"登录超时时间")?){return Err(bad("超时应在 1 到 1440 分钟之间"))}
    for k in ["Logo地址","Roundcube_Logo"]{
       if let Some(url)=j[k].as_str().filter(|s|!s.is_empty()){check_logo(url).await?;}
    }
    update(c,"系统设置",1,j,"系统名称 Logo地址 Roundcube名称 Roundcube_Logo 登录超时时间").await?;done()
 }
 ("GET",["settings","backup"])=>Ok(ok(snapshot::export(c,&snapshot::names(false)).await?)),
 ("POST",["settings","restore"])=>snapshot::restore(app,c,j,Mode::Config).await,
 ("GET",["settings","backup-history"])=>Ok(ok(json!(rows(c,"SELECT id,备份名称,备份说明,备份类型,备份大小,CASE WHEN 备份大小>=1048576 THEN CONCAT(ROUND(备份大小/1048576.0,2),' MiB') ELSE CONCAT(ROUND(备份大小/1024.0,1),' KiB') END 备份大小_格式化,包含表,创建人,创建时间 FROM 配置备份历史 ORDER BY 创建时间 DESC,id DESC",vec![]).await?))),
 ("POST",["settings","backup-history"])=>{
    let name=required(j,"备份名称")?;
    let kind=j["备份类型"].as_str().unwrap_or("手动备份");
    let default=[CONFIG,LOGS].concat();
    let tables=if let Some(names)=j["包含表"].as_array().filter(|a|!a.is_empty()){
       let names:Vec<_>=names.iter().map(|v|v.as_str().unwrap_or("")).collect();
       if names.iter().any(|t|!snapshot::names(false).contains(t)){return Err(bad("备份表无效"))}
       names
    }else{default};
    let mut content=snapshot::export(c,&tables).await?;
    content["backup_name"]=json!(name);content["backup_type"]=json!(kind);content["description"]=json!(text(j,"备份说明"));
    let payload=content.to_string();
    let size=payload.len();
    let id=scalar(c,"INSERT INTO 配置备份历史(备份名称,备份说明,备份类型,备份内容,备份大小,包含表,创建人) VALUES(?,?,?,?,?,?,?) RETURNING id",vec![name.into(),val(&j["备份说明"]),kind.into(),payload.into(),size.into(),json!(tables).to_string().into(),val(&user["用户名"])]).await?;
    Ok(ok(json!({"id":id,"备份大小":size})))
 }
 ("GET",["settings","backup-history",n])=>Ok(ok(history(c,id(n)?).await?)),
 ("GET",["settings","backup-history",n,"download"])=>{
    let n=id(n)?;
    let mut res=response(history(c,n).await?["备份内容"].take());
    res.headers_mut().insert(header::CONTENT_DISPOSITION,HeaderValue::from_str(&format!("attachment; filename=\"backup_{n}.json\"")).map_err(problem)?);
    Ok(res)
 }
 ("POST",["settings","restore-from-history",n])=>{
    let saved=history(c,id(n)?).await?;
    snapshot::restore(app,c,&saved["备份内容"],Mode::History).await
 }
 ("DELETE",["settings","backup-history",n])=>remove(c,"配置备份历史",id(n)?).await,
 ("POST",["settings","sync-roundcube-logo"])=>{
    let settings=one(c,"SELECT \"Roundcube_Logo\" FROM 系统设置 WHERE id=1",vec![]).await?;
    check_logo(&text(&settings,"Roundcube_Logo")).await?;done()
 }
 ("DELETE",["settings","clear-all-data"])=>snapshot::clear(c,j).await,
 _=>Err(missing())
 }
}
async fn history(c: &mut Conn, n: u64) -> Result<J> {
    let mut row = one(c, "SELECT * FROM 配置备份历史 WHERE id=?", vec![n.into()]).await?;
    row["备份内容"] = serde_json::from_str(required(&row, "备份内容")?)
        .map_err(|_| conflict("历史备份内容无效"))?;
    Ok(row)
}
fn extension(b: &[u8]) -> Result<&'static str> {
    if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        Ok("png")
    } else if b.starts_with(b"\xff\xd8\xff") {
        Ok("jpg")
    } else if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") {
        Ok("gif")
    } else if b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WEBP") {
        Ok("webp")
    } else {
        Err(bad("仅支持 PNG、JPG、GIF 或 WebP 图片"))
    }
}
pub fn image_name(url: &str) -> Result<&str> {
    let name = url
        .strip_prefix("/uploads/")
        .ok_or_else(|| bad("请先上传本地图片"))?;
    let (id, ext) = name.rsplit_once('.').ok_or_else(|| bad("图片路径错误"))?;
    if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) || !EXTENSIONS.contains(&ext) {
        return Err(bad("图片格式或路径错误"));
    }
    Ok(name)
}
async fn check_logo(url: &str) -> Result<()> {
    if url.is_empty() {
        return Ok(());
    }
    let name = image_name(url)?;
    let bytes = fs::read(format!("{UPLOADS}/{name}"))
        .await
        .map_err(|_| bad("找不到已上传图片"))?;
    validate_image(name, &bytes)
}
pub fn validate_image(name: &str, bytes: &[u8]) -> Result<()> {
    if bytes.len() > 2 << 20 || name.rsplit_once('.').map(|(_, ext)| ext) != Some(extension(bytes)?)
    {
        return Err(bad("图片格式、大小或扩展名错误"));
    }
    Ok(())
}
pub async fn upload(app: &App, req: Request) -> Reply {
    let err = |_| bad("请上传有效的图片");
    let mut mp = Multipart::from_request(req, app)
        .await
        .map_err(|_| bad("请使用表单上传"))?;
    let mut field = mp
        .next_field()
        .await
        .map_err(err)?
        .ok_or_else(|| bad("请选择文件"))?;
    let mut bytes = vec![];
    while let Some(chunk) = field.chunk().await.map_err(err)? {
        if bytes.len() + chunk.len() > 2 << 20 {
            return Err(bad("图片大小不能超过 2 MiB"));
        }
        bytes.extend_from_slice(&chunk)
    }
    let ext = extension(&bytes)?;
    let name = format!("{:032x}.{ext}", rand::random::<u128>());
    fs::create_dir_all(UPLOADS).await?;
    fs::write(format!("{UPLOADS}/{name}"), bytes).await?;
    let url = format!("/uploads/{name}");
    Ok(ok(json!({"url":url})))
}
