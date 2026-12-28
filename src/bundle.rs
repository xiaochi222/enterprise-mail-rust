//! Rust 版归档。只写入约定的普通文件，不解压路径、符号链接、设备或 SQL 脚本。
use super::*;
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use std::os::unix::fs::{PermissionsExt, chown};
use std::{
    collections::HashSet,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path as FilePath, PathBuf},
};
use tar::{Archive, Builder, Header};
use tempfile::{NamedTempFile, TempDir};

pub const DIR: &str = "/backups";
pub const FORMAT: &str = "rust-mail-pg-v1";
pub const MAX_ARCHIVE: u64 = 500 << 20;
const MAX_DB: u64 = 130 << 20;
const MAX_CONTENT: u64 = 1024 << 20;
const MAX_FILES: usize = 100_000;
const VOLUMES: [(&str, &str); 4] = [
    ("mail", "/app/mail-storage"),
    ("spool", "/var/spool/mail_audit"),
    ("audit", "/app/audit-storage"),
    ("uploads", "/app/uploads"),
];

pub fn valid_name(s: &str) -> bool {
    let Some(ts) = s.strip_prefix("backup_") else {
        return false;
    };
    ts.len() == 24
        && ts.bytes().enumerate().all(|(i, b)| match i {
            8 | 15 => b == b'_',
            0..=14 => b.is_ascii_digit(),
            _ => b.is_ascii_hexdigit(),
        })
}
pub fn path(name: &str, suffix: &str) -> Result<PathBuf> {
    if !valid_name(name) {
        return Err(bad("备份名无效"));
    }
    Ok(FilePath::new(DIR).join(format!("{name}.{suffix}")))
}
fn valid_path(s: &str) -> bool {
    if s.len() > 1800 || s.contains('\\') || s.chars().any(char::is_control) {
        return false;
    }
    let parts = s.split('/').collect::<Vec<_>>();
    if parts.len() > 32
        || parts
            .iter()
            .any(|&v| v.is_empty() || matches!(v, "." | "..") || v.len() > 255)
    {
        return false;
    }
    match parts.as_slice() {
        ["mail", domain, user, "Maildir", .., "new" | "cur", file] => {
            valid_domain(domain)
                && valid_email(&format!("{user}@{domain}"))
                && !file.starts_with('.')
        }
        ["spool", name] => name
            .strip_prefix("mail_")
            .and_then(|n| n.strip_suffix(".eml"))
            .is_some_and(|n| id(n).is_ok()),
        ["audit", .., file] => file.ends_with(".eml"),
        ["uploads", name] => settings::image_name(&format!("/uploads/{name}")).is_ok(),
        _ => false,
    }
}
pub struct Bundle {
    pub value: J,
    pub metadata: J,
    pub stage: TempDir,
    pub messages: Vec<String>,
}
fn size(bytes: u64) -> String {
    if bytes >= 1 << 20 {
        format!("{:.2} MiB", bytes as f64 / 1048576.)
    } else {
        format!("{:.1} KiB", bytes as f64 / 1024.)
    }
}
fn info(value: &J, db: u64, mail: u64, len: u64, count: usize) -> J {
    json!({"name":value["name"],"backup_time":value["backup_time"],"database_file":"database.json","mail_file":"mail/","size":len,"database_size":size(db),"file_size":size(mail),"total_size":size(len),"file_count":count,"format":FORMAT})
}
fn header(len: u64) -> Header {
    let mut h = Header::new_gnu();
    h.set_mode(0o600);
    h.set_size(len);
    h.set_cksum();
    h
}
type Writer<'a> = Builder<GzEncoder<&'a mut File>>;
fn add_folder(
    tar: &mut Writer<'_>,
    root: &FilePath,
    prefix: &str,
    total: &mut u64,
    count: &mut usize,
) -> Result<()> {
    if prefix.split('/').count() > 31 {
        return Err(conflict("邮箱目录层级超过限制"));
    }
    for item in fs::read_dir(root)? {
        let entry = item?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| bad("文件名不是 UTF-8"))?;
        let path = format!("{prefix}/{name}");
        let kind = entry.file_type()?;
        if kind.is_dir() {
            add_folder(tar, &entry.path(), &path, total, count)?;
        } else if kind.is_file() {
            if !valid_path(&path) {
                if prefix.starts_with("mail/")
                    && (prefix.ends_with("/new") || prefix.ends_with("/cur"))
                    && !name.starts_with('.')
                {
                    return Err(conflict("存在本版无法备份的邮件路径，已取消备份"));
                }
                continue;
            }
            let mut data = File::open(entry.path())?;
            let len = data.metadata()?.len();
            *total += len;
            *count += 1;
            if *total > MAX_CONTENT || *count > MAX_FILES {
                return Err(bad("文件数或解压总量超过本版限制"));
            }
            tar.append_data(&mut header(len), path, &mut data)?;
        }
    }
    Ok(())
}
pub fn create(value: J) -> Result<J> {
    fs::create_dir_all(DIR)?;
    let mut file = NamedTempFile::new_in(DIR)?;
    let data = serde_json::to_vec(&value).map_err(problem)?;
    let len = data.len() as u64;
    if len > MAX_DB {
        return Err(bad("数据库记录超过上限"));
    }
    let mut tar = Builder::new(GzEncoder::new(file.as_file_mut(), Compression::fast()));
    tar.append_data(&mut header(len), "database.json", data.as_slice())?;
    let mut count = 0;
    let mut total = len;
    for (prefix, root) in VOLUMES {
        add_folder(
            &mut tar,
            FilePath::new(root),
            prefix,
            &mut total,
            &mut count,
        )?;
    }
    tar.into_inner()?.finish()?;
    let size = file.as_file().metadata()?.len();
    let meta = info(&value, len, total - len, size, count);
    publish(file, &meta)?;
    Ok(meta)
}
pub fn publish(file: NamedTempFile, meta: &J) -> Result<()> {
    if file.as_file().metadata()?.len() > MAX_ARCHIVE {
        return Err(bad("压缩包超过 500 MiB"));
    }
    let name = required(meta, "name")?;
    let dest = path(name, "tar.gz")?;
    let index = path(name, "json")?;
    let mut temp = NamedTempFile::new_in(DIR)?;
    temp.write_all(meta.to_string().as_bytes())?;
    temp.as_file_mut().sync_all()?;
    file.as_file().sync_all()?;
    file.persist_noclobber(&dest)
        .map_err(|e| match e.error.kind() {
            io::ErrorKind::AlreadyExists => conflict("同名备份已存在"),
            _ => problem(e.error),
        })?;
    if let Err(e) = temp.persist_noclobber(index) {
        let _ = fs::remove_file(dest);
        return Err(problem(e.error));
    }
    Ok(())
}

fn invalid() -> Error {
    bad("压缩包无效或缺少必要数据，请使用 Rust 版导出的 .tar.gz")
}
pub fn unpack(file: File, expected: Option<&str>) -> Result<Bundle> {
    let len = file.metadata()?.len();
    if len > MAX_ARCHIVE {
        return Err(bad("压缩包超过 500 MiB"));
    }
    let stage = tempfile::tempdir()?;
    let mut tar = Archive::new(GzDecoder::new(file).take(MAX_CONTENT + (110 << 20)));
    let mut seen = HashSet::new();
    let mut value = J::Null;
    let mut db = 0;
    let mut total = 0_u64;
    let mut messages = vec![];
    for item in tar.entries().map_err(|_| invalid())? {
        let mut entry = item.map_err(|_| invalid())?;
        let path = std::str::from_utf8(&entry.path_bytes())
            .map_err(|_| invalid())?
            .to_string();
        if !entry.header().entry_type().is_file()
            || !seen.insert(path.clone())
            || seen.len() > MAX_FILES + 1
        {
            return Err(invalid());
        }
        let bytes = entry.size();
        total = total
            .checked_add(bytes)
            .filter(|n| *n <= MAX_CONTENT)
            .ok_or_else(invalid)?;
        if path == "database.json" {
            if bytes > MAX_DB || bytes == 0 {
                return Err(invalid());
            }
            let mut raw = vec![];
            entry.read_to_end(&mut raw).map_err(|_| invalid())?;
            value = serde_json::from_slice(&raw).map_err(|_| invalid())?;
            let name = required(&value, "name")?;
            if !valid_name(name)
                || expected.is_some_and(|s| s != name)
                || value["format"] != FORMAT
                || (value["backup_version"] != env!("CARGO_PKG_VERSION")
                    && value["backup_version"] != "2.5.5")
                || !value["backup_time"].is_string()
            {
                return Err(invalid());
            }
            let engine = if value["backup_version"] == "2.5.5" {
                json!("postfix-dovecot")
            } else {
                value["mail_engine"].clone()
            };
            if engine != deployment()["mail_engine"] {
                return Err(bad(
                    "备份所属邮件服务与当前实例不同，请在原类型的实例上恢复",
                ));
            }
            db = bytes;
        } else {
            if !valid_path(&path) {
                return Err(invalid());
            }
            let tmp = stage.path().join(messages.len().to_string());
            let mut output = File::create(tmp)?;
            if io::copy(&mut entry, &mut output).map_err(|_| invalid())? != bytes {
                return Err(invalid());
            }
            if let Some(file) = path.strip_prefix("uploads/") {
                if bytes > 2 << 20 {
                    return Err(invalid());
                }
                drop(output);
                settings::validate_image(
                    file,
                    &fs::read(stage.path().join(messages.len().to_string()))?,
                )?;
            }
            messages.push(path);
        }
    }
    let mut remaining = tar.into_inner();
    io::copy(&mut remaining, &mut io::sink()).map_err(|_| invalid())?;
    if remaining.limit() == 0 || db == 0 {
        return Err(invalid());
    }
    let metadata = info(&value, db, total - db, len, messages.len());
    Ok(Bundle {
        value,
        metadata,
        stage,
        messages,
    })
}

// 合并时只新增缺失的文件。数据库事务失败会移除此次新增的文件，保留原有数据。
#[derive(Default)]
pub struct PendingFiles {
    added: Vec<PathBuf>,
    folders: Vec<PathBuf>,
    finished: bool,
}
impl Drop for PendingFiles {
    fn drop(&mut self) {
        if !self.finished {
            for p in self.added.iter().rev() {
                let _ = fs::remove_file(p);
            }
            for p in self.folders.iter().rev() {
                let _ = fs::remove_dir(p);
            }
        }
    }
}
impl PendingFiles {
    pub fn commit(mut self) {
        self.finished = true
    }
}
fn owner(path: &FilePath, dir: bool, public: bool) -> Result<()> {
    if !public {
        let uid = if std::env::var("MAIL_ENGINE").as_deref() == Ok("stalwart") {
            2000
        } else {
            5000
        };
        chown(path, Some(uid), Some(uid))?;
    }
    fs::set_permissions(
        path,
        fs::Permissions::from_mode(match (dir, public) {
            (true, true) => 0o755,
            (true, false) => 0o700,
            (false, true) => 0o644,
            (false, false) => 0o600,
        }),
    )?;
    Ok(())
}
fn same_message(folder: &FilePath, name: &str) -> Result<bool> {
    let Some(parent) = folder.parent() else {
        return Err(invalid());
    };
    let base = name.split(":2,").next();
    for sub in ["cur", "new"] {
        let p = parent.join(sub);
        if !p.try_exists()? {
            continue;
        }
        if !p.symlink_metadata()?.is_dir() {
            return Err(invalid());
        }
        for entry in fs::read_dir(p)? {
            let entry = entry?;
            if entry.file_type()?.is_file()
                && entry
                    .file_name()
                    .to_str()
                    .and_then(|s| s.split(":2,").next())
                    == base
            {
                return Ok(true);
            }
        }
    }
    Ok(false)
}
pub fn install(stage: TempDir, paths: Vec<String>) -> Result<PendingFiles> {
    let mut changes = PendingFiles::default();
    for (i, path) in paths.iter().enumerate() {
        let mut parts = path.split('/');
        let prefix = parts.next().ok_or_else(invalid)?;
        let root = VOLUMES
            .iter()
            .find(|(k, _)| *k == prefix)
            .ok_or_else(invalid)?
            .1;
        let name = parts.next_back().ok_or_else(invalid)?;
        let public = prefix == "uploads";
        let mut folder = PathBuf::from(root);
        for part in parts {
            folder.push(part);
            match fs::symlink_metadata(&folder) {
                Ok(m) if m.is_dir() => {}
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    fs::create_dir(&folder)?;
                    changes.folders.push(folder.clone());
                    owner(&folder, true, public)?;
                }
                _ => return Err(invalid()),
            }
        }
        let dest = folder.join(name);
        let source = stage.path().join(i.to_string());
        if dest.try_exists()? {
            if !fs::symlink_metadata(&dest)?.is_file() {
                return Err(invalid());
            }
            if prefix != "mail" && fs::read(&dest)? != fs::read(&source)? {
                return Err(conflict("已有同名文件内容不同，请检查后重试"));
            }
            continue;
        }
        if prefix == "mail" && same_message(&folder, name)? {
            continue;
        }
        let mut copy = NamedTempFile::new_in(&folder)?;
        io::copy(&mut File::open(source)?, copy.as_file_mut())?;
        owner(copy.path(), false, public)?;
        copy.persist_noclobber(&dest)
            .map_err(|e| problem(e.error))?;
        changes.added.push(dest)
    }
    Ok(changes)
}
