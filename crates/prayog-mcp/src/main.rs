//! prayog-mcp: stdio MCP server to author, validate, CAS-check and render Prayog scenes.
//! Every tool in the `prayog-tools` registry is exposed automatically; the eight rendering/CAS/file
//! tools that need host code are run here. Toolsets: only `core` is listed until `toolsets_enable`.
use base64::Engine as _;
use prayog_core::{frame_compiled, Compiled, Scene};
use prayog_tools::io::{safe_name, SceneIo};
use prayog_tools::outcome::{Result as ToolResult, ToolError};
use prayog_tools::registry::{self, parse_args, registry as all_tools, ToolDef};
use prayog_tools::tools::output::{OpenPreviewArgs, PreviewStatusArgs, ExportPngArgs, ExportSheetArgs, ExportVideoArgs, ExportVttArgs};
use prayog_tools::tools::legacy::{CasArgs, DlArgs, FrameArgs, SaveArgs, SceneRef, SheetArgs};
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

mod editor;
mod export;
mod icons;
mod narrate;
mod tts;
mod preview;
mod prompts;
mod prompts_physics;
mod resources;

const SCHEMA_TEXT: &str = include_str!("schema.txt");

/// Repo root: $PRAYOG_ROOT, else the nearest ancestor of the cwd containing web/src/scenes,
/// else the root this binary was built from.
fn repo_root() -> PathBuf {
    if let Ok(r) = std::env::var("PRAYOG_ROOT") {
        return PathBuf::from(r);
    }
    if let Ok(cwd) = std::env::current_dir() {
        for d in cwd.ancestors() {
            if d.join("web/src/scenes").is_dir() {
                return d.to_path_buf();
            }
        }
    }
    let built = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if built.join("web/src/scenes").is_dir() {
        return built;
    }
    // Installed standalone (no checkout): keep the user's work in ~/Prayog rather than a path that only exists on the build machine.
    match std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        Some(h) => PathBuf::from(h).join("Prayog"),
        None => built,
    }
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
        prayog_tools::io::DirIo(repo_root()).read_path(path)
    }
    fn write_path(&mut self, path: &str, json: &str) -> ToolResult<String> {
        prayog_tools::io::DirIo(repo_root()).write_path(path, json)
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
fn load(session: &prayog_tools::Session, scene_json: &Option<String>, scene_name: &Option<String>) -> Result<Compiled, String> {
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

fn render_at(cp: &Compiled, t: f64, width: u32) -> Result<prayog_raster::Image, String> {
    let t = t.clamp(0.0, cp.scene.duration);
    let dl = frame_compiled(cp, t);
    prayog_raster::render(&dl, cp.scene.viewport.w, cp.scene.viewport.h, &cp.scene.background, width)
}

/// Run one of the host tools (those with no function in the registry).
fn run_host(session: &mut prayog_tools::Session, name: &str, args: Value) -> CallToolResult {
    match run_host_inner(session, name, args) {
        Ok(r) => r,
        Err(e) => err_text(e),
    }
}

fn run_host_inner(session: &mut prayog_tools::Session, name: &str, args: Value) -> Result<CallToolResult, String> {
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
            let png = render_at(&cp, a.t, a.width.unwrap_or(640)).and_then(|pm| prayog_raster::encode_png(&pm))?;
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
            let o = prayog_tools::tools::cas::run_cas(&a)?;
            let mut r = ok_text(o.text);
            r.structured_content = Some(o.data);
            r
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
            let png = render_at(&cp, t, a.width.unwrap_or(1280)).and_then(|pm| prayog_raster::encode_png(&pm))?;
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
            let text = prayog_tools::tools::output::vtt(session.scene());
            let cues = prayog_tools::tools::output::cues(session.scene()).len();
            if cues == 0 {
                return Err("the scene has no captions (text with role caption that is revealed): add some with timeline_beat or text_caption".into());
            }
            let title = session.scene()["title"].as_str().unwrap_or("scene").to_string();
            let path = export::resolve_path(&repo_root(), &a.path, &export::slug(&title), "vtt")?;
            export::write_file(&path, text.as_bytes())?;
            ok_text(serde_json::json!({"path": path.display().to_string(), "cues": cues, "size_bytes": text.len()}).to_string())
        }
        "narrate" => {
            let a: prayog_tools::tools::narration::NarrateArgs = parse_args(args).map_err(e)?;
            let r = narrate::narrate(session, &repo_root(), &a, None)?;
            ok_text(r.to_string())
        }
        "export_video" => {
            let a: ExportVideoArgs = parse_args(args).map_err(e)?;
            let cp = load(session, &None, &None)?;
            let ext = if a.format.as_deref().is_some_and(|f| f.eq_ignore_ascii_case("gif")) { "gif" } else { "mp4" };
            let path = export::resolve_path(&repo_root(), &a.path, &export::slug(&cp.scene.title), ext)?;
            if a.narration == Some(true) {
                if ext == "gif" {
                    return Err("narration: true needs format mp4 (a GIF has no sound)".into());
                }
                return Ok(ok_text(narrate::export_with_narration(&cp, session.scene(), &a, &path, None)?.to_string()));
            }
            let report = if ext == "gif" { export::export_gif(&cp, &a, &path)? } else { export::export_video(&cp, &a, &path)? };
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
    let sheet = prayog_raster::contact_sheet(&tiles, cols, &cp.scene.background)?;
    prayog_raster::encode_png(&sheet)
}

fn tool_for(def: &ToolDef) -> Tool {
    let schema = match (def.schema)() {
        Value::Object(m) => m,
        _ => Default::default(),
    };
    Tool::new(def.name, def.description, Arc::new(schema))
}

#[derive(Clone)]
struct Prayog {
    session: Arc<Mutex<prayog_tools::Session>>,
    /// Session revision; the one place the live preview hears about scene changes (see `dispatch`).
    rev: Arc<tokio::sync::watch::Sender<u64>>,
    preview: Arc<Mutex<Option<Arc<preview::Preview>>>>,
}

impl Prayog {
    fn new(all: bool) -> Self {
        let mut s = prayog_tools::Session::new(Box::new(FsIo));
        s.icons = Box::new(icons::FsIconHost::new(repo_root()));
        if all {
            s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
        }
        Prayog { session: Arc::new(Mutex::new(s)), rev: Arc::new(tokio::sync::watch::channel(0).0), preview: Arc::new(Mutex::new(None)) }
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

/// Server instructions shown to the assistant. Keep the live-preview sentence: assistants otherwise start a dev server.
pub(crate) const INSTRUCTIONS: &str = "Author Prayog animation scenes for maths, physics and chemistry. The server holds a session scene with undo. Start with help and toolsets_list; toolsets_enable([\"object\",\"style\",\"number\"]) adds tools (the list changes). Loop: scene_new or scene_open -> edit with tools -> lint_scene -> render_frame / render_contact_sheet to look -> scene_save. scene_schema describes the IR; cas checks the math. To let the user watch live, call toolsets_enable([\"output\"]) then open_preview once, before building: the open tab redraws itself after every edit, so never start a dev server (npm run dev, vite, python -m http.server) or reload the page.";

impl ServerHandler for Prayog {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().enable_tool_list_changed().enable_prompts().enable_resources().build()).with_server_info(rmcp::model::Implementation::new("prayog", env!("CARGO_PKG_VERSION")).with_title("Prayog")).with_instructions(INSTRUCTIONS)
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
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("editor") {
        return editor::run(&args[1..]).await.map_err(|e| e.into());
    }
    let all = args.iter().any(|a| a == "--all");
    let service = Prayog::new(all).serve(rmcp::transport::stdio()).await?;
    service.waiting().await?;
    Ok(())
}

#[cfg(test)]
mod instructions_tests {
    use super::INSTRUCTIONS;

    #[test]
    fn instructions_point_at_the_live_preview_and_forbid_dev_servers() {
        assert!(INSTRUCTIONS.contains("open_preview"), "instructions must name open_preview");
        assert!(INSTRUCTIONS.contains("toolsets_enable([\"output\"])"));
        assert!(INSTRUCTIONS.contains("never start a dev server"));
        assert!(INSTRUCTIONS.contains("npm run dev"));
    }
}
