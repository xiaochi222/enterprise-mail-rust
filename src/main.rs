use axum::{
    Json, Router,
    body::{Body, to_bytes},
    extract::{Path, Request, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{any, get},
};
use deadpool_postgres::{Manager, ManagerConfig, Object as Conn, Pool, RecyclingMethod};
use serde_json::{Value as J, json};
use std::{collections::HashMap, env, sync::Arc};
use tokio::sync::{RwLock, Semaphore};
use tokio_postgres::NoTls;
use tower_http::services::{ServeDir, ServeFile};

mod activity;
mod auth;
mod backup;
mod bundle;
mod db;
mod domains;
mod mail;
mod people;
mod policies;
mod review;
mod settings;
mod snapshot;
use db::*;

type Params = HashMap<String, String>;
type Result<T> = std::result::Result<T, Error>;
type Reply = Result<Response>;
#[derive(Debug)]
struct Error(StatusCode, String);
fn bad(s: impl Into<String>) -> Error {
    Error(StatusCode::BAD_REQUEST, s.into())
}
fn conflict(s: impl Into<String>) -> Error {
    Error(StatusCode::CONFLICT, s.into())
}
fn forbidden() -> Error {
    Error(StatusCode::FORBIDDEN, "没有执行此操作的权限".into())
}
fn unauth() -> Error {
    Error(StatusCode::UNAUTHORIZED, "登录已过期，请重新登录".into())
}
fn missing() -> Error {
    Error(StatusCode::NOT_FOUND, "访问的记录或接口不存在".into())
}
fn problem(e: impl std::fmt::Display) -> Error {
    eprintln!("operation error: {e}");
    Error(
        StatusCode::INTERNAL_SERVER_ERROR,
        "后台处理失败，请查看服务日志".into(),
    )
}
impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        problem(e)
    }
}
impl From<deadpool_postgres::PoolError> for Error {
    fn from(e: deadpool_postgres::PoolError) -> Self {
        problem(e)
    }
}
impl From<tokio_postgres::Error> for Error {
    fn from(e: tokio_postgres::Error) -> Self {
        if let Some(err) = e.as_db_error() {
            let code = err.code().code();
            return match code {
                "23505" => conflict("记录已经存在，请勿重复添加"),
                "23503" => conflict("存在关联记录，请核对后再操作"),
                "40001" | "40P01" | "55P03" => conflict("当前数据正在修改，请重试"),
                "23502" | "23514" | "22001" | "22003" | "22P02" | "22007" | "22008" => {
                    bad("字段为空、过长或格式不正确")
                }
                _ => {
                    eprintln!("PostgreSQL {code} at {:?}", err.position());
                    Error(StatusCode::INTERNAL_SERVER_ERROR, "数据库处理失败".into())
                }
            };
        }
        problem(e)
    }
}
impl IntoResponse for Error {
    fn into_response(self) -> Response {
        (
            self.0,
            Json(json!({"detail": self.1,"code":self.0.as_u16()})),
        )
            .into_response()
    }
}
fn response(j: J) -> Response {
    Json(j).into_response()
}
fn ok(data: J) -> Response {
    response(json!({"code":200,"data":data,"message":"操作成功"}))
}
fn msg(message: &str, data: J) -> Response {
    response(json!({"code":200,"data":data,"message":message}))
}
fn done() -> Reply {
    Ok(ok(J::Null))
}
fn required<'a>(j: &'a J, key: &str) -> Result<&'a str> {
    j[key]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| bad(format!("请填写{key}")))
}
fn id(s: &str) -> Result<u64> {
    s.parse::<u64>()
        .ok()
        .filter(|i| *i > 0)
        .ok_or_else(|| bad("无效的记录编号"))
}
fn text(j: &J, k: &str) -> String {
    j[k].as_str().unwrap_or("").to_owned()
}
fn secret(key: &str) -> String {
    std::fs::read_to_string(format!("/run/keys/{key}"))
        .unwrap_or_else(|_| panic!("missing credential file {key}"))
        .trim()
        .to_owned()
}

#[derive(Clone)]
struct App {
    pool: Pool,
    sessions: Arc<RwLock<HashMap<String, auth::Session>>>,
    transfer: Arc<RwLock<()>>,
    passwords: Arc<Semaphore>,
}
async fn health(State(app): State<App>) -> Reply {
    let conn = app.pool.get().await?;
    conn.simple_query("SELECT 1").await?;
    let mut info = deployment();
    info["database"] = json!("ok");
    info["status"] = json!("ok");
    Ok(response(info))
}
fn deployment() -> J {
    json!({
        "service":"mail-admin", "runtime":"rust", "version":env!("CARGO_PKG_VERSION"),
        "engine":"PostgreSQL",
        "mail_engine":env::var("MAIL_ENGINE").unwrap_or_else(|_| "postfix-dovecot".into()),
        "mode":if env::var("MAIL_PUBLIC").as_deref() == Ok("1") {"public"}
               else if env::var("MAIL_OFFLINE").as_deref() == Ok("1") {"lan"} else {"local"},
        "scan":env::var("MAIL_SCAN").as_deref() == Ok("1")
    })
}

async fn api(State(app): State<App>, Path(path): Path<String>, req: Request) -> Reply {
    let mut res = handle(app, &path, req).await?;
    res.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res.headers_mut()
        .insert("x-mail-runtime", HeaderValue::from_static("rust"));
    res.headers_mut().insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    Ok(res)
}

async fn handle(app: App, path: &str, req: Request) -> Reply {
    let (parts, body) = req.into_parts();
    let method = parts.method.clone();
    let m = method.as_str();
    let params: Params = url::form_urlencoded::parse(parts.uri.query().unwrap_or("").as_bytes())
        .into_owned()
        .collect();
    let route: Vec<_> = path.trim_end_matches('/').split('/').collect();
    let r = route.as_slice();
    let login = matches!(
        (m, r),
        ("POST", ["auth", "login"] | ["auth", "login", "google-auth"])
    );
    let token = auth::token(&parts.headers, m);
    if r.first() == Some(&"backup") {
        auth::authorize(&app, &token, m, r).await?;
        return backup::handle(&app, m, r, Request::from_parts(parts, body)).await;
    }
    // 恢复和清空必须独占，先获取锁再核验会话，避免旧会话跨恢复使用。
    let exclusive = matches!(
        (m, r),
        (
            "POST",
            ["settings", "restore"] | ["settings", "restore-from-history", _]
        ) | ("DELETE", ["settings", "clear-all-data"])
    );
    let busy = |_| conflict("有任务正在执行，请稍后重试");
    let _read = if exclusive {
        None
    } else {
        Some(app.transfer.try_read().map_err(busy)?)
    };
    let _write = if exclusive {
        Some(app.transfer.try_write().map_err(busy)?)
    } else {
        None
    };
    let actor = if login {
        J::Null
    } else {
        auth::authorize(&app, &token, m, r).await?
    };
    if matches!(r, ["settings", "upload-logo" | "upload-roundcube-logo"]) && m == "POST" {
        return settings::upload(&app, Request::from_parts(parts, body)).await;
    }
    let mut data = if matches!(m, "POST" | "PUT" | "DELETE") {
        let limit = if r == ["settings", "restore"] {
            128 << 20
        } else {
            8 << 20
        };
        let bytes = to_bytes(body, limit)
            .await
            .map_err(|_| bad("提交的内容过大"))?;
        if bytes.is_empty() {
            json!({})
        } else {
            serde_json::from_slice::<J>(&bytes).map_err(|_| bad("提交的数据格式错误"))?
        }
    } else {
        json!({})
    };
    if !data.is_object() {
        return Err(bad("请求应为 JSON 对象"));
    }
    let mut c = app.pool.get().await?;
    match r.first().copied().unwrap_or("") {
        "auth" => auth::handle(&app, &mut c, m, r, &actor, &token, &data).await,
        "settings" => settings::handle(&app, &mut c, m, r, &actor, &params, &data).await,
        "pending-emails" | "mail-records" | "audit-logs" | "stats" | "clamav" => {
            mail::handle(&mut c, m, r, &actor, &params, &data).await
        }
        "domains" | "email-aliases" | "distribution-groups" => {
            domains::handle(&mut c, m, r, &params, &mut data).await
        }
        "departments" | "users" | "user-groups" | "email-accounts" | "email-login-logs" => {
            people::handle(&app, &mut c, m, r, &actor, &params, &mut data).await
        }
        _ => policies::handle(&mut c, m, r, &params, &data).await,
    }
}

#[tokio::main]
async fn main() {
    let collector = env::args().nth(1).as_deref() == Some("--collect-logins");
    let mut cfg = tokio_postgres::Config::new();
    cfg.host(env::var("PGHOST").unwrap_or_else(|_| "postgres".into()))
        .port(
            env::var("PGPORT")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(5432),
        )
        .dbname(env::var("PGDATABASE").unwrap_or_else(|_| "mail".into()))
        .user(if collector { "mailhook" } else { "mail" })
        .password(secret(if collector { "hook" } else { "app" }))
        .connect_timeout(std::time::Duration::from_secs(10));
    let manager = Manager::from_config(
        cfg,
        NoTls,
        ManagerConfig {
            recycling_method: RecyclingMethod::Clean,
        },
    );
    let app = App {
        pool: Pool::builder(manager)
            .max_size(if collector { 2 } else { 16 })
            .build()
            .expect("pool"),
        sessions: Default::default(),
        transfer: Default::default(),
        passwords: Arc::new(Semaphore::new(4)),
    };
    if collector {
        if let Err(e) = activity::collect(&app.pool).await {
            eprintln!("登录事件采集退出 {}", e.0);
            std::process::exit(1);
        }
        return;
    }
    if let Err(e) = auth::bootstrap(&app).await {
        eprintln!("初始化失败 {}", e.1);
        std::process::exit(1)
    }
    tokio::spawn(review::expire(app.clone()));
    let router = Router::new()
        .route("/health", get(health))
        .route(
            "/api/{*path}",
            any(api).layer(axum::extract::DefaultBodyLimit::max(512 << 20)),
        )
        .nest_service("/uploads", ServeDir::new("/app/uploads"))
        .nest_service("/assets", ServeDir::new("dist/assets"))
        .fallback_service(ServeFile::new("dist/index.html"))
        .with_state(app);
    let socket = tokio::net::TcpListener::bind(("0.0.0.0", 8000))
        .await
        .expect("bind");
    println!("Mail admin {} · Rust · ready", env!("CARGO_PKG_VERSION"));
    axum::serve(socket, router)
        .with_graceful_shutdown(async {
            #[cfg(unix)]
            {
                let mut term =
                    tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                        .unwrap();
                tokio::select! {_ = term.recv()=>{}, _ = tokio::signal::ctrl_c()=>{}}
            }
            #[cfg(not(unix))]
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .expect("serve");
}
