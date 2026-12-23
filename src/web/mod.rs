//! Same-origin browser transport for the existing desktop design engine.
mod frame;
use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Request, State},
    http::{HeaderMap, StatusCode, header},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use frame::Session;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    net::SocketAddr,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
type Shared = Arc<Mutex<Session>>;
type Result<T> = std::result::Result<T, StatusCode>;
struct Server {
    root: PathBuf,
    sessions: Mutex<HashMap<String, Shared>>,
    auth: Option<String>,
}
type StateRef = Arc<Server>;
const LIMIT: usize = 256 * 1024 * 1024;
const IDLE: Duration = Duration::from_secs(30 * 60);

impl Server {
    fn new(root: PathBuf, password: Option<String>) -> StateRef {
        let auth = password.map(|p| format!("Basic {}", STANDARD.encode(format!("shipcad:{p}"))));
        Arc::new(Self {
            root,
            sessions: Mutex::default(),
            auth,
        })
    }
    fn sweep(&self) {
        self.sessions
            .lock()
            .unwrap()
            .retain(|_, s| match s.try_lock() {
                Ok(session) => session.last.elapsed() < IDLE,
                Err(std::sync::TryLockError::WouldBlock) => true,
                _ => false,
            });
    }
    fn lookup(&self, headers: &HeaderMap) -> Result<Shared> {
        self.sessions
            .lock()
            .unwrap()
            .get(token(headers)?)
            .cloned()
            .ok_or(StatusCode::GONE)
    }
}

fn token(headers: &HeaderMap) -> Result<&str> {
    headers
        .get("x-shipcad")
        .and_then(|s| s.to_str().ok())
        .ok_or(StatusCode::FORBIDDEN)
}
fn random_id() -> String {
    let mut bytes = [0; 24];
    getrandom::fill(&mut bytes).expect("session randomness");
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
async fn guard(State(s): State<StateRef>, req: Request, next: Next) -> Response {
    if req.uri().path() != "/healthz" {
        let host = req
            .headers()
            .get(header::HOST)
            .and_then(|v| v.to_str().ok());
        if let Some(auth) = &s.auth {
            if req
                .headers()
                .get(header::AUTHORIZATION)
                .and_then(|h| h.to_str().ok())
                != Some(auth.as_str())
            {
                return (
                    StatusCode::UNAUTHORIZED,
                    [(
                        header::WWW_AUTHENTICATE,
                        "Basic realm=\"ShipCAD\", charset=\"UTF-8\"",
                    )],
                )
                    .into_response();
            }
        } else if !host
            .and_then(|v| v.parse::<axum::http::uri::Authority>().ok())
            .is_some_and(|authority| {
                let name = authority.host().trim_matches(['[', ']']);
                name.eq_ignore_ascii_case("localhost")
                    || name
                        .parse::<std::net::IpAddr>()
                        .is_ok_and(|ip| ip.is_loopback())
            })
        {
            return StatusCode::FORBIDDEN.into_response();
        }
        if req.method() == "POST" {
            if token(req.headers()).is_err() {
                return StatusCode::FORBIDDEN.into_response();
            }
            let origin = req
                .headers()
                .get(header::ORIGIN)
                .and_then(|v| v.to_str().ok());
            if origin.is_some_and(|v| {
                host.is_none_or(|h| v != format!("https://{h}") && v != format!("http://{h}"))
            }) {
                return StatusCode::FORBIDDEN.into_response();
            }
        }
    }
    let mut res = next.run(req).await;
    res.headers_mut()
        .insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    res.headers_mut().insert(
        header::CONTENT_SECURITY_POLICY,
        "default-src 'self'; frame-ancestors 'none'; object-src 'none'; base-uri 'none'"
            .parse()
            .unwrap(),
    );
    res.headers_mut()
        .insert(header::X_CONTENT_TYPE_OPTIONS, "nosniff".parse().unwrap());
    res
}

async fn start(State(s): State<StateRef>, headers: HeaderMap) -> Result<Json<Value>> {
    if s.sessions.lock().unwrap().len() >= 8 {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }
    let old = token(&headers)?;
    let owner = if old == "new" {
        random_id()
    } else if old.len() == 48 && old.bytes().all(|x| x.is_ascii_hexdigit()) {
        old.to_owned()
    } else {
        return Err(StatusCode::BAD_REQUEST);
    };
    let id = random_id();
    let dir = s.root.join(&owner);
    let session = tokio::task::spawn_blocking(move || {
        std::fs::create_dir_all(&dir)?;
        Ok::<_, std::io::Error>(Session::new(dir))
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .map_err(|_| StatusCode::INSUFFICIENT_STORAGE)?;
    let mut sessions = s.sessions.lock().unwrap();
    if sessions.len() >= 8 {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }
    sessions.insert(id.clone(), Arc::new(Mutex::new(session)));
    Ok(Json(json!({"session":id,"workspace":owner})))
}
async fn close(State(s): State<StateRef>, headers: HeaderMap) -> Result<StatusCode> {
    s.sessions.lock().unwrap().remove(token(&headers)?);
    Ok(StatusCode::NO_CONTENT)
}
async fn draw(
    State(s): State<StateRef>,
    headers: HeaderMap,
    Json(input): Json<Value>,
) -> Result<Response> {
    let session = s.lookup(&headers)?;
    let bytes = tokio::task::spawn_blocking(move || session.lock().unwrap().frame(input))
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok((
        [
            (header::CONTENT_TYPE, "application/octet-stream"),
            (header::CONTENT_ENCODING, "gzip"),
        ],
        bytes,
    )
        .into_response())
}
async fn upload(
    State(s): State<StateRef>,
    headers: HeaderMap,
    bytes: Bytes,
) -> Result<Json<Value>> {
    let session = s.lookup(&headers)?;
    let role = match headers.get("x-resource").map(|v| v.as_bytes()) {
        Some(b"Outfit") => crate::rvm::Role::Outfit,
        Some(b"Hull") => crate::rvm::Role::Hull,
        _ => return Err(StatusCode::BAD_REQUEST),
    };
    let name = headers
        .get("x-filename")
        .and_then(|h| STANDARD.decode(h).ok())
        .and_then(|v| String::from_utf8(v).ok())
        .filter(|v| {
            let lower = v.to_ascii_lowercase();
            v.len() < 512
                && !v.contains(['/', '\\'])
                && !v.chars().any(char::is_control)
                && (lower.ends_with(".rvm") || lower.ends_with(".rev"))
        })
        .ok_or(StatusCode::BAD_REQUEST)?;
    let status = tokio::task::spawn_blocking(move || {
        let mut session = session.lock().unwrap();
        session.last = Instant::now();
        session.app.view = 12;
        let status = session.app.rvm.web_upload(name, &bytes, role);
        session.app.msg = status.clone();
        status
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(json!({"status":status})))
}
async fn download(State(s): State<StateRef>, headers: HeaderMap) -> Result<Response> {
    let session = s.lookup(&headers)?;
    let data = session
        .lock()
        .unwrap()
        .app
        .rvm
        .take_download()
        .ok_or(StatusCode::NOT_FOUND)?;
    Ok((
        [
            (header::CONTENT_TYPE, "application/octet-stream"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=ShipCAD.rvm",
            ),
        ],
        data,
    )
        .into_response())
}
fn routes(server: StateRef) -> Router {
    Router::new()
        .route(
            "/",
            get(|| async { Html(include_str!("../../web/index.html")) }),
        )
        .route(
            "/app.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("../../web/app.js"),
                )
            }),
        )
        .route(
            "/style.css",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
                    include_str!("../../web/style.css"),
                )
            }),
        )
        .route("/healthz", get(|| async { "ok" }))
        .route("/api/start", post(start))
        .route("/api/frame", post(draw))
        .route("/api/rvm", post(upload).layer(DefaultBodyLimit::max(LIMIT)))
        .route("/api/rvm/export", post(download))
        .route("/api/close", post(close))
        .layer(middleware::from_fn_with_state(server.clone(), guard))
        .with_state(server)
}

#[tokio::main]
pub async fn serve() -> std::io::Result<()> {
    let address = std::env::var("SHIPCAD_LISTEN").unwrap_or_else(|_| "127.0.0.1:8787".into());
    let addr: SocketAddr = address
        .parse()
        .map_err(|_| std::io::Error::other("SHIPCAD_LISTEN 주소 오류"))?;
    let password = std::env::var("SHIPCAD_WEB_PASSWORD")
        .ok()
        .filter(|p| !p.is_empty());
    if !addr.ip().is_loopback() && password.is_none() {
        return Err(std::io::Error::other(
            "외부 접속에는 SHIPCAD_WEB_PASSWORD 설정이 필요합니다.",
        ));
    }
    let root = std::env::var_os("SHIPCAD_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("web-data"));
    std::fs::create_dir_all(&root)?;
    let state = Server::new(root, password);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    let url = format!("http://{}/", listener.local_addr()?);
    println!("ShipCAD Web  {url}");
    if addr.ip().is_loopback() && std::env::args_os().any(|v| v == "--open-browser") {
        #[cfg(target_os = "macos")]
        let _ = std::process::Command::new("open").arg(&url).spawn();
        #[cfg(target_os = "windows")]
        let _ = std::process::Command::new("explorer").arg(&url).spawn();
        #[cfg(target_os = "linux")]
        let _ = std::process::Command::new("xdg-open").arg(&url).spawn();
    }
    let registry = state.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(60)).await;
            registry.sweep();
        }
    });
    axum::serve(listener, routes(state)).await
}

#[cfg(test)]
mod tests;
