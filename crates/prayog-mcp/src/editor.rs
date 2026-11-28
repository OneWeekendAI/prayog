//! `prayog-mcp editor`: the full web editor served from the installed binary, no AI client needed.
//! `GET /api/health` identifies the server; `POST /api/export` renders `{"scene": {...}, "args": {...}}` with the
//! native exporter (same code as the `export_video` tool) and returns the MP4 or GIF bytes. Everything else is the built web app.
use axum::{
    body::Bytes,
    extract::State,
    http::{header, StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::{get, post},
    Router,
};
use prayog_core::{Compiled, Scene};
use prayog_tools::tools::output::ExportVideoArgs;
use serde_json::{json, Value};
use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;

use crate::{export, preview};

#[derive(Clone)]
struct St {
    dist: PathBuf,
}

fn usage() -> &'static str {
    "usage: prayog-mcp editor [--no-open] [--port N]\n  Starts the Prayog editor on 127.0.0.1 (free port unless --port) and opens it in the browser.\n  PRAYOG_WEB_DIST overrides where the built web app is looked up."
}

pub async fn run(args: &[String]) -> Result<(), String> {
    let mut open = true;
    let mut port: u16 = 0;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--no-open" => open = false,
            "--port" => port = it.next().and_then(|v| v.parse().ok()).ok_or("--port needs a number")?,
            "-h" | "--help" => {
                println!("{}", usage());
                return Ok(());
            }
            o => return Err(format!("unknown argument `{o}`\n{}", usage())),
        }
    }
    let dist = preview::web_dist();
    if !dist.join("index.html").is_file() {
        return Err(format!(
            "the web app was not found at {}.\nIt ships next to the binary (web/ or ../share/prayog/web); from a source checkout run `cd web && npm run build`, or set PRAYOG_WEB_DIST.",
            dist.display()
        ));
    }
    let listener = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await.map_err(|e| format!("cannot listen on 127.0.0.1:{port}: {e}"))?;
    let addr: SocketAddr = listener.local_addr().map_err(|e| e.to_string())?;
    let url = format!("http://127.0.0.1:{}/", addr.port());
    println!("Prayog editor: {url}");
    println!("Press Ctrl-C to stop.");
    if open && !preview::open_browser(&url) {
        eprintln!("could not open a browser; open {url} yourself");
    }
    let app = Router::new()
        .route("/api/health", get(|| async { ([(header::CONTENT_TYPE, "application/json")], json!({"editor": true, "export": ["mp4", "gif"]}).to_string()) }))
        .route("/api/export", post(export_handler))
        .fallback(|State(st): State<St>, uri: Uri| async move { preview::serve_static(&st.dist, &uri) })
        .layer(axum::extract::DefaultBodyLimit::max(64 * 1024 * 1024))
        .with_state(St { dist });
    axum::serve(listener, app).await.map_err(|e| e.to_string())
}

fn bad(msg: String) -> Response {
    (StatusCode::BAD_REQUEST, [(header::CONTENT_TYPE, "application/json")], json!({"error": msg}).to_string()).into_response()
}

/// Render a scene to MP4/GIF bytes. Pure function of the request body so tests can call it directly.
pub fn render_export(body: &[u8]) -> Result<(Vec<u8>, &'static str, String), String> {
    let v: Value = serde_json::from_slice(body).map_err(|e| format!("bad JSON: {e}"))?;
    let scene_v = v.get("scene").ok_or("missing `scene`")?;
    let a: ExportVideoArgs = match v.get("args") {
        Some(a) => serde_json::from_value(a.clone()).map_err(|e| format!("bad args: {e}"))?,
        None => serde_json::from_value(json!({})).unwrap(),
    };
    if a.narration == Some(true) {
        return Err("narration is not available in the editor export".into());
    }
    let scene = Scene::from_json(&scene_v.to_string())?;
    let errs = scene.validate();
    if !errs.is_empty() {
        return Err(format!("{} error(s):\n- {}", errs.len(), errs.join("\n- ")));
    }
    let cp = Compiled::new(scene);
    let gif = a.format.as_deref().is_some_and(|f| f.eq_ignore_ascii_case("gif"));
    let ext = if gif { "gif" } else { "mp4" };
    let tmp = std::env::temp_dir().join(format!("prayog-editor-{}-{:?}.{ext}", std::process::id(), std::thread::current().id()).replace(['(', ')', ' '], ""));
    let r = if gif { export::export_gif(&cp, &a, &tmp) } else { export::export_video(&cp, &a, &tmp) };
    let bytes = r.and_then(|_| std::fs::read(&tmp).map_err(|e| e.to_string()));
    let _ = std::fs::remove_file(&tmp);
    Ok((bytes?, if gif { "image/gif" } else { "video/mp4" }, format!("{}.{ext}", export::slug(&cp.scene.title))))
}

async fn export_handler(body: Bytes) -> Response {
    match tokio::task::spawn_blocking(move || render_export(&body)).await {
        Ok(Ok((bytes, mime, name))) => (
            [(header::CONTENT_TYPE, mime.to_string()), (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{name}\""))],
            bytes,
        )
            .into_response(),
        Ok(Err(e)) => bad(e),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}
