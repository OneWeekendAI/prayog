//! Live preview: a small localhost-only HTTP server started by `open_preview`.
//! `GET /api/scene` returns the session scene, `GET /api/events` is an SSE stream that sends a `scene`
//! event (with a revision number) on connect and after every change to the session scene, and every other
//! path serves the built web app. Nothing here writes to stdout: stdout is the MCP channel.
use axum::{
    extract::State,
    http::{header, StatusCode, Uri},
    response::{
        sse::{Event, KeepAlive},
        Html, IntoResponse, Response, Sse,
    },
    routing::get,
    Router,
};
use futures_util::StreamExt as _;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::watch;
use tokio_stream::wrappers::WatchStream;

pub type SharedSession = Arc<Mutex<prayog_tools::Session>>;

/// A running preview server.
pub struct Preview {
    pub addr: SocketAddr,
    clients: Arc<AtomicUsize>,
}

impl Preview {
    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}/?live=1", self.addr.port())
    }
    pub fn clients(&self) -> usize {
        self.clients.load(Ordering::SeqCst)
    }
}

#[derive(Clone)]
struct AppState {
    session: SharedSession,
    rev: watch::Receiver<u64>,
    clients: Arc<AtomicUsize>,
    dist: PathBuf,
}

pub fn web_dist() -> PathBuf {
    match std::env::var("PRAYOG_WEB_DIST") {
        Ok(p) if !p.is_empty() => PathBuf::from(p),
        _ => {
            // Release archives ship the built web app next to the binary (web/ or ../share/prayog/web); a source checkout uses web/dist.
            if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf())) {
                for rel in ["web", "../share/prayog/web", "../web"] {
                    let c = dir.join(rel);
                    if c.join("index.html").is_file() {
                        return c;
                    }
                }
            }
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/dist")
        }
    }
}

/// Bind 127.0.0.1 (port from `PRAYOG_PREVIEW_PORT`, else any free one) and serve on the current tokio runtime.
pub fn start(session: SharedSession, rev: watch::Receiver<u64>) -> Result<Preview, String> {
    let port: u16 = match std::env::var("PRAYOG_PREVIEW_PORT") {
        Ok(p) if !p.trim().is_empty() => p.trim().parse().map_err(|_| format!("PRAYOG_PREVIEW_PORT `{p}` is not a port number"))?,
        _ => 0,
    };
    let std_listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, port)).map_err(|e| format!("cannot start the preview server on 127.0.0.1:{port}: {e}"))?;
    std_listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let addr = std_listener.local_addr().map_err(|e| e.to_string())?;
    let listener = tokio::net::TcpListener::from_std(std_listener).map_err(|e| e.to_string())?;
    let clients = Arc::new(AtomicUsize::new(0));
    let state = AppState { session, rev, clients: clients.clone(), dist: web_dist() };
    let app = Router::new().route("/api/scene", get(scene)).route("/api/events", get(events)).fallback(get(static_file)).with_state(state);
    tokio::spawn(async move {
        if let Err(e) = axum::serve(listener, app).await {
            eprintln!("preview server stopped: {e}");
        }
    });
    Ok(Preview { addr, clients })
}

async fn scene(State(st): State<AppState>) -> Response {
    let body = {
        let s = st.session.lock().unwrap_or_else(|p| p.into_inner());
        serde_json::to_string(s.scene())
    };
    match body {
        Ok(b) => ([(header::CONTENT_TYPE, "application/json"), (header::CACHE_CONTROL, "no-store")], b).into_response(),
        Err(e) => (StatusCode::NOT_FOUND, [(header::CONTENT_TYPE, "application/json")], serde_json::json!({"error": format!("no scene: {e}")}).to_string()).into_response(),
    }
}

/// Counts a connected client for as long as its stream lives.
struct ClientGuard(Arc<AtomicUsize>);
impl ClientGuard {
    fn new(c: &Arc<AtomicUsize>) -> Self {
        c.fetch_add(1, Ordering::SeqCst);
        ClientGuard(c.clone())
    }
}
impl Drop for ClientGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

async fn events(State(st): State<AppState>) -> impl IntoResponse {
    let guard = ClientGuard::new(&st.clients);
    let stream = WatchStream::new(st.rev.clone()).map(move |r| {
        let _keep = &guard;
        Ok::<Event, std::convert::Infallible>(Event::default().event("scene").data(serde_json::json!({"revision": r}).to_string()))
    });
    Sse::new(stream).keep_alive(KeepAlive::new().interval(Duration::from_secs(15)))
}

fn mime(p: &Path) -> &'static str {
    match p.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript",
        "css" => "text/css",
        "json" | "map" => "application/json",
        "wasm" => "application/wasm",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "ico" => "image/x-icon",
        _ => "application/octet-stream",
    }
}

const MISSING: &str = "<!doctype html><meta charset=utf-8><title>Prayog preview</title><body style=\"font-family:sans-serif;padding:2rem\"><h1>The web app is not built</h1><p>Release downloads and the .mcpb bundle include the web app. In a source checkout only (contributors): run <code>cd web &amp;&amp; npm run build</code>, then reload this page. With <code>cargo install</code>, set <code>PRAYOG_WEB_DIST</code> to a built <code>web/dist</code>.</p></body>";

async fn static_file(State(st): State<AppState>, uri: Uri) -> Response {
    serve_static(&st.dist, &uri)
}

/// Serve one file of the built web app (path-traversal safe).
pub fn serve_static(dist: &Path, uri: &Uri) -> Response {
    let rel = uri.path().trim_start_matches('/');
    let rel = if rel.is_empty() { "index.html" } else { rel };
    let safe = Path::new(rel).components().all(|c| matches!(c, Component::Normal(_)));
    if !safe {
        return StatusCode::NOT_FOUND.into_response();
    }
    let path = dist.join(rel);
    match std::fs::read(&path) {
        Ok(bytes) => ([(header::CONTENT_TYPE, mime(&path))], bytes).into_response(),
        Err(_) if rel == "index.html" => (StatusCode::SERVICE_UNAVAILABLE, Html(MISSING)).into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

/// Open `url` in the default browser. Failure is non-fatal.
pub fn open_browser(url: &str) -> bool {
    use std::process::{Command, Stdio};
    let mut cmd = if cfg!(target_os = "macos") {
        let mut c = Command::new("open");
        c.arg(url);
        c
    } else if cfg!(target_os = "windows") {
        let mut c = Command::new("cmd");
        c.args(["/c", "start", "", url]);
        c
    } else {
        let mut c = Command::new("xdg-open");
        c.arg(url);
        c
    };
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().is_ok()
}
