//! lemma-mcp: stdio MCP server to author, validate, CAS-check and render Lemma scenes.
//! Every tool in the `lemma-tools` registry is exposed automatically; the eight rendering/CAS/file
//! tools that need host code are run here. Toolsets: only `core` is listed until `toolsets_enable`.
use base64::Engine as _;
use lemma_core::{expr::Expr, frame_compiled, Compiled, Scene};
use lemma_tools::io::{safe_name, SceneIo};
use lemma_tools::outcome::{Result as ToolResult, ToolError};
use lemma_tools::registry::{self, parse_args, registry as all_tools, ToolDef};
use lemma_tools::tools::output::{OpenPreviewArgs, PreviewStatusArgs, ExportPngArgs, ExportSheetArgs, ExportVideoArgs, ExportVttArgs};
use lemma_tools::tools::legacy::{CasArgs, DlArgs, FrameArgs, SaveArgs, SceneRef, SheetArgs};
use rmcp::{
    model::{
        CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, GetPromptRequestParams, GetPromptResponse, ListPromptsResult,
        ListResourcesResult, ListToolsResult, PaginatedRequestParams, ReadResourceRequestParams, ReadResourceResponse, ReadResourceResult,
        Resource, ResourceContents, ServerCapabilities, ServerConfig, Tool,
    },
    service::RequestContext,
    ErrorData, RoleServer, ServerHandler, ServiceExt,
};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

mod export;
mod preview;
mod prompts;
mod resources;

const SCHEMA_TEXT: &str = include_str!("schema.txt");

/// Repo root: $LEMMA_ROOT, else the nearest ancestor of the cwd containing web/src/scenes,
/// else the root this binary was built from.
fn repo_root() -> PathBuf {
    if let Ok(r) = std::env::var("LEMMA_ROOT") {
        return PathBuf::from(r);
    }
    if let Ok(cwd) = std::env::current_dir() {
        for d in cwd.ancestors() {
            if d.join("web/src/scenes").is_dir() {
                return d.to_path_buf();
            }
        }
    }
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn scenes_dir() -> PathBuf {
    repo_root().join("web/src/scenes")
}

/// Scene storage on disk: web/src/scenes/<name>.json
struct FsIo;
impl SceneIo for FsIo {
    fn read(&self, name: &str) -> ToolResult<String> {
        let n = safe_name(name)?;
        std::fs::read_to_string(scenes_dir().join(format!("{n}.json"))).map_err(|e| ToolError(format!("cannot read scene `{n}`: {e}")))
    }
    fn write(&mut self, name: &str, json: &str) -> ToolResult<String> {
        let n = safe_name(name)?;
        let dir = scenes_dir();
        let path = dir.join(format!("{n}.json"));
        std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, json)).map_err(|e| ToolError(format!("cannot write {}: {e}", path.display())))?;
        Ok(path.display().to_string())
    }
    fn read_path(&self, path: &str) -> ToolResult<String> {
        lemma_tools::io::DirIo(repo_root()).read_path(path)
    }
    fn write_path(&mut self, path: &str, json: &str) -> ToolResult<String> {
        lemma_tools::io::DirIo(repo_root()).write_path(path, json)
    }
    fn list(&self) -> ToolResult<Vec<String>> {
        let mut names: Vec<String> = std::fs::read_dir(scenes_dir())
            .map(|rd| {
                rd.filter_map(|e| e.ok())
                    .filter_map(|e| e.path().file_stem().map(|s| s.to_string_lossy().to_string()).filter(|_| e.path().extension().is_some_and(|x| x == "json")))
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        Ok(names)
    }
}

fn ok_text(s: impl Into<String>) -> CallToolResult {
    CallToolResult::success(vec![ContentBlock::text(s)])
}
fn err_text(s: impl Into<String>) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(s)])
}
fn png_result(png: &[u8], note: String) -> CallToolResult {
    let b64 = base64::engine::general_purpose::STANDARD.encode(png);
    CallToolResult::success(vec![ContentBlock::image(b64, "image/png"), ContentBlock::text(note)])
}

/// Scene source from `scene_json` or `scene_name`; with neither, the session scene. Parsed and validated.
fn load(session: &lemma_tools::Session, scene_json: &Option<String>, scene_name: &Option<String>) -> Result<Compiled, String> {
    let src = match (scene_json, scene_name) {
        (Some(j), _) => j.clone(),
        (None, Some(n)) => FsIo.read(n).map_err(|e| e.0)?,
        (None, None) => return session.typed().map(Compiled::new).map_err(|e| e.0),
    };
    let scene = Scene::from_json(&src)?;
    let errs = scene.validate();
    if !errs.is_empty() {
        return Err(format!("{} error(s):\n- {}", errs.len(), errs.join("\n- ")));
    }
    Ok(Compiled::new(scene))
}

fn fmt_t(t: f64) -> String {
    format!("t={:.2}s", t)
}

fn render_at(cp: &Compiled, t: f64, width: u32) -> Result<lemma_raster::Image, String> {
    let t = t.clamp(0.0, cp.scene.duration);
    let dl = frame_compiled(cp, t);
    lemma_raster::render(&dl, cp.scene.viewport.w, cp.scene.viewport.h, &cp.scene.background, width)
}

/// Run one of the host tools (those with no function in the registry).
fn run_host(session: &mut lemma_tools::Session, name: &str, args: Value) -> CallToolResult {
    match run_host_inner(session, name, args) {
        Ok(r) => r,
        Err(e) => err_text(e),
    }
}

fn run_host_inner(session: &mut lemma_tools::Session, name: &str, args: Value) -> Result<CallToolResult, String> {
    let e = |e: ToolError| e.0;
    Ok(match name {
        "scene_schema" => {
            let demo = scenes_dir().join("derivative-of-sin.json");
            ok_text(format!("{SCHEMA_TEXT}\nExample scene: {}\n", demo.display()))
        }
        "validate_scene" => {
            let a: SceneRef = parse_args(args).map_err(e)?;
            let cp = load(session, &a.scene_json, &a.scene_name)?;
            ok_text(format!("ok (duration {}s, {} objects, {} actions)", cp.scene.duration, cp.scene.objects.len(), cp.scene.timeline.len()))
        }
        "render_frame" => {
            let a: FrameArgs = parse_args(args).map_err(e)?;
            let cp = load(session, &a.scene_json, &a.scene_name)?;
            let png = render_at(&cp, a.t, a.width.unwrap_or(640)).and_then(|pm| lemma_raster::encode_png(&pm))?;
            png_result(&png, format!("{} of {}s", fmt_t(a.t.clamp(0.0, cp.scene.duration)), cp.scene.duration))
        }
        "render_contact_sheet" => {
            let a: SheetArgs = parse_args(args).map_err(e)?;
            let cp = load(session, &a.scene_json, &a.scene_name)?;
            let png = contact_sheet_png(&cp, a.frames.unwrap_or(6), a.width.unwrap_or(960))?;
            png_result(&png, format!("{} frames over {}s", a.frames.unwrap_or(6).clamp(1, 24), cp.scene.duration))
        }
        "display_list" => {
            let a: DlArgs = parse_args(args).map_err(e)?;
            let cp = load(session, &a.scene_json, &a.scene_name)?;
            let dl = frame_compiled(&cp, a.t.clamp(0.0, cp.scene.duration));
            ok_text(serde_json::to_string(&dl).unwrap_or_default())
        }
        "cas" => {
            let a: CasArgs = parse_args(args).map_err(e)?;
            ok_text(run_cas(&a)?)
        }
        "save_scene" => {
            let a: SaveArgs = parse_args(args).map_err(e)?;
            let name = safe_name(&a.name).map_err(e)?.to_string();
            let json = match &a.scene_json {
                Some(j) => {
                    load(session, &Some(j.clone()), &None).map_err(|x| format!("not saved: {x}"))?;
                    let v: Value = serde_json::from_str(j).map_err(|x| x.to_string())?;
                    serde_json::to_string_pretty(&v).map_err(|x| x.to_string())? + "\n"
                }
                None => {
                    session.typed().map_err(|x| format!("not saved: {}", x.0))?;
                    serde_json::to_string_pretty(session.scene()).map_err(|x| x.to_string())? + "\n"
                }
            };
            let at = FsIo.write(&name, &json).map_err(e)?;
            ok_text(format!("saved {at}"))
        }
        "list_scenes" => {
            let names = FsIo.list().map_err(e)?;
            ok_text(if names.is_empty() { "(none)".into() } else { names.join("\n") })
        }
        "export_png" => {
            let a: ExportPngArgs = parse_args(args).map_err(e)?;
            let cp = load(session, &None, &None)?;
            let t = a.t.clamp(0.0, cp.scene.duration);
            let png = render_at(&cp, t, a.width.unwrap_or(1280)).and_then(|pm| lemma_raster::encode_png(&pm))?;
            let path = export::resolve_path(&repo_root(), &a.path, &format!("{}-t{}", export::slug(&cp.scene.title), t), "png")?;
            export::write_file(&path, &png)?;
            png_result(&png, serde_json::json!({"path": path.display().to_string(), "t": t, "size_bytes": png.len()}).to_string())
        }
        "export_contact_sheet" => {
            let a: ExportSheetArgs = parse_args(args).map_err(e)?;
            let cp = load(session, &None, &None)?;
            let png = contact_sheet_png(&cp, a.frames.unwrap_or(8), a.width.unwrap_or(1600))?;
            let path = export::resolve_path(&repo_root(), &a.path, &format!("{}-sheet", export::slug(&cp.scene.title)), "png")?;
            export::write_file(&path, &png)?;
            png_result(&png, serde_json::json!({"path": path.display().to_string(), "frames": a.frames.unwrap_or(8).clamp(1, 24), "size_bytes": png.len()}).to_string())
        }
        "export_vtt" => {
            let a: ExportVttArgs = parse_args(args).map_err(e)?;
            session.typed().map_err(|x| x.0)?;
            let text = lemma_tools::tools::output::vtt(session.scene());
            let cues = lemma_tools::tools::output::cues(session.scene()).len();
            if cues == 0 {
                return Err("the scene has no captions (text with role caption that is revealed): add some with timeline_beat or text_caption".into());
            }
            let title = session.scene()["title"].as_str().unwrap_or("scene").to_string();
            let path = export::resolve_path(&repo_root(), &a.path, &export::slug(&title), "vtt")?;
            export::write_file(&path, text.as_bytes())?;
            ok_text(serde_json::json!({"path": path.display().to_string(), "cues": cues, "size_bytes": text.len()}).to_string())
        }
        "export_video" => {
            let a: ExportVideoArgs = parse_args(args).map_err(e)?;
            let cp = load(session, &None, &None)?;
            let path = export::resolve_path(&repo_root(), &a.path, &export::slug(&cp.scene.title), "mp4")?;
            let report = export::export_video(&cp, &a, &path)?;
            ok_text(report.to_string())
        }
        other => return Err(format!("unknown tool `{other}`")),
    })
}

fn contact_sheet_png(cp: &Compiled, frames: u32, width: u32) -> Result<Vec<u8>, String> {
    let n = frames.clamp(1, 24);
    let cols = if n <= 2 { n } else if n <= 4 { 2 } else { 3 };
    let width = width.clamp(240, 4096);
    let tile_w = ((width.saturating_sub(8 * (cols + 1))) / cols).max(64);
    let mut tiles = Vec::new();
    for i in 0..n {
        let t = if n == 1 { 0.0 } else { cp.scene.duration * i as f64 / (n - 1) as f64 };
        tiles.push((fmt_t(t), render_at(cp, t, tile_w)?));
    }
    let sheet = lemma_raster::contact_sheet(&tiles, cols, &cp.scene.background)?;
    lemma_raster::encode_png(&sheet)
}

fn run_cas(a: &CasArgs) -> Result<String, String> {
    let var = a.var.clone().unwrap_or_else(|| "x".into());
    let e = Expr::parse(&a.expr)?;
    match a.op.as_str() {
        "derivative" => Ok(e.derivative(&var).to_string()),
        "simplify" => Ok(e.simplify().to_string()),
        "evaluate" => {
            let vars = a.vars.clone().ok_or("evaluate needs `vars`, e.g. {\"x\": 1.5}")?;
            let b: Vec<(&str, f64)> = vars.iter().map(|(k, v)| (k.as_str(), *v)).collect();
            e.eval(&b).map(|v| v.to_string())
        }
        "equivalent" => {
            let o = Expr::parse(a.other.as_deref().ok_or("equivalent needs `other`")?)?;
            let mut names = Vec::new();
            e.free_vars(&mut names);
            o.free_vars(&mut names);
            if names.is_empty() {
                names.push(var);
            }
            // deterministic LCG so results are reproducible
            let mut s: u64 = 0x2545F4914F6CDD1D;
            let mut rnd = || {
                s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                ((s >> 11) as f64 / (1u64 << 53) as f64) * 6.0 - 3.0
            };
            let (mut tested, mut worst) = (0, 0.0f64);
            for _ in 0..60 {
                let vals: Vec<(String, f64)> = names.iter().map(|n| (n.clone(), rnd())).collect();
                let b: Vec<(&str, f64)> = vals.iter().map(|(k, v)| (k.as_str(), *v)).collect();
                let (Ok(x), Ok(y)) = (e.eval(&b), o.eval(&b)) else { continue };
                if !x.is_finite() || !y.is_finite() {
                    continue;
                }
                tested += 1;
                let err = (x - y).abs() / (1.0 + x.abs().max(y.abs()));
                worst = worst.max(err);
                if err > 1e-9 {
                    return Ok(format!("NOT equivalent: at {:?} lhs={x} rhs={y}", vals));
                }
                if tested >= 20 {
                    break;
                }
            }
            if tested < 5 {
                return Err(format!("only {tested} usable sample points (expressions undefined on the sampled range)"));
            }
            Ok(format!("equivalent at {tested} random points (max relative error {worst:.1e})"))
        }
        other => Err(format!("unknown op `{other}` (derivative | simplify | evaluate | equivalent)")),
    }
}

fn tool_for(def: &ToolDef) -> Tool {
    let schema = match (def.schema)() {
        Value::Object(m) => m,
        _ => Default::default(),
    };
    Tool::new(def.name, def.description, Arc::new(schema))
}

#[derive(Clone)]
struct Lemma {
    session: Arc<Mutex<lemma_tools::Session>>,
    /// Session revision; the one place the live preview hears about scene changes (see `dispatch`).
    rev: Arc<tokio::sync::watch::Sender<u64>>,
    preview: Arc<Mutex<Option<Arc<preview::Preview>>>>,
}

impl Lemma {
    fn new(all: bool) -> Self {
        let mut s = lemma_tools::Session::new(Box::new(FsIo));
        if all {
            s.enabled = lemma_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
        }
        Lemma { session: Arc::new(Mutex::new(s)), rev: Arc::new(tokio::sync::watch::channel(0).0), preview: Arc::new(Mutex::new(None)) }
    }

    /// Run a tool; returns the result and whether the visible tool list changed.
    fn dispatch(&self, name: &str, args: Value) -> (CallToolResult, bool) {
        let mut s = self.session.lock().unwrap_or_else(|p| p.into_inner());
        let before = s.enabled.clone();
        let Some(def) = registry::find_tool(name) else {
            return (err_text(format!("unknown tool `{name}` (call help for the list)")), false);
        };
        let res = if def.run.is_some() {
            match registry::call(&mut s, name, args) {
                Ok(o) => ok_text(serde_json::to_string(&o).unwrap_or_default()),
                Err(e) => err_text(e.0),
            }
        } else if s.enabled.contains(def.toolset) {
            match name {
                "open_preview" | "preview_status" => self.run_preview(name, args, s.revision()),
                _ => run_host(&mut s, name, args),
            }
        } else {
            err_text(format!("tool `{name}` is in the `{0}` toolset, which is off. Call toolsets_enable([\"{0}\"]) first", def.toolset))
        };
        let changed = s.enabled != before;
        // The single choke point for live preview: every scene change bumps the session revision.
        let rev = s.revision();
        self.rev.send_if_modified(|cur| std::mem::replace(cur, rev) != rev);
        (res, changed)
    }

    fn run_preview(&self, name: &str, args: Value, revision: u64) -> CallToolResult {
        let mut slot = self.preview.lock().unwrap_or_else(|p| p.into_inner());
        if name == "preview_status" {
            if let Err(e) = parse_args::<PreviewStatusArgs>(args) {
                return err_text(e.0);
            }
            let v = match slot.as_ref() {
                Some(p) => serde_json::json!({"running": true, "url": p.url(), "clients": p.clients(), "revision": revision}),
                None => serde_json::json!({"running": false, "url": null, "clients": 0, "revision": revision}),
            };
            return ok_text(v.to_string());
        }
        let a: OpenPreviewArgs = match parse_args(args) {
            Ok(a) => a,
            Err(e) => return err_text(e.0),
        };
        if slot.is_none() {
            match preview::start(self.session.clone(), self.rev.subscribe()) {
                Ok(p) => *slot = Some(Arc::new(p)),
                Err(e) => return err_text(e),
            }
        }
        let p = slot.as_ref().expect("just started");
        let url = p.url();
        let opened = a.open_browser.unwrap_or(true) && preview::open_browser(&url);
        ok_text(serde_json::json!({"url": url, "browser_opened": opened, "revision": revision}).to_string())
    }
}

impl ServerHandler for Lemma {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().enable_tool_list_changed().enable_prompts().enable_resources().build()).with_instructions(
            "Author Lemma math-animation scenes. The server holds a session scene with undo. Start with help and toolsets_list; toolsets_enable([\"object\",\"style\",\"number\"]) adds tools (the list changes). Loop: scene_new or scene_open -> edit with tools -> lint_scene -> render_frame / render_contact_sheet to look -> scene_save. scene_schema describes the IR; cas checks the math.",
        )
    }

    async fn list_tools(&self, _: Option<PaginatedRequestParams>, _: RequestContext<RoleServer>) -> Result<ListToolsResult, ErrorData> {
        let enabled = self.session.lock().unwrap_or_else(|p| p.into_inner()).enabled.clone();
        let tools: Vec<Tool> = all_tools().iter().filter(|d| enabled.contains(d.toolset)).map(tool_for).collect();
        Ok(ListToolsResult::with_all_items(tools))
    }

    async fn list_prompts(&self, _: Option<PaginatedRequestParams>, _: RequestContext<RoleServer>) -> Result<ListPromptsResult, ErrorData> {
        Ok(ListPromptsResult::with_all_items(prompts::list()))
    }

    async fn get_prompt(&self, request: GetPromptRequestParams, _: RequestContext<RoleServer>) -> Result<GetPromptResponse, ErrorData> {
        prompts::get(&request.name, request.arguments.as_ref()).map(Into::into).map_err(|m| ErrorData::invalid_params(m, None))
    }

    async fn list_resources(&self, _: Option<PaginatedRequestParams>, _: RequestContext<RoleServer>) -> Result<ListResourcesResult, ErrorData> {
        let items = resources::list().into_iter().map(|e| Resource::new(e.uri, e.name).with_description(e.description).with_mime_type(e.mime)).collect();
        Ok(ListResourcesResult::with_all_items(items))
    }

    async fn read_resource(&self, request: ReadResourceRequestParams, _: RequestContext<RoleServer>) -> Result<ReadResourceResponse, ErrorData> {
        match resources::read(&request.uri) {
            Some((mime, text)) => Ok(ReadResourceResult::new(vec![ResourceContents::text(text, request.uri).with_mime_type(mime)]).into()),
            None => Err(ErrorData::resource_not_found(format!("unknown resource `{}`", request.uri), None)),
        }
    }

    async fn call_tool(&self, request: CallToolRequestParams, context: RequestContext<RoleServer>) -> Result<CallToolResponse, ErrorData> {
        let args = request.arguments.map(Value::Object).unwrap_or(Value::Null);
        let (res, changed) = self.dispatch(&request.name, args);
        if changed {
            if let Err(e) = context.peer.notify_tool_list_changed().await {
                eprintln!("could not send tools/list_changed: {e}");
            }
        }
        Ok(res.into())
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let all = std::env::args().any(|a| a == "--all");
    let service = Lemma::new(all).serve(rmcp::transport::stdio()).await?;
    service.waiting().await?;
    Ok(())
}
