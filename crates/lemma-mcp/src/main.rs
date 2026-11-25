//! lemma-mcp: stdio MCP server to author, validate, CAS-check and render Lemma scenes.
use base64::Engine as _;
use lemma_core::{expr::Expr, frame_compiled, Compiled, Scene};
use rmcp::{
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::{CallToolResult, ContentBlock, ServerCapabilities, ServerConfig},
    schemars, tool, tool_handler, tool_router, ErrorData, ServerHandler, ServiceExt,
};
use serde::Deserialize;
use std::path::{Path, PathBuf};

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

fn ok_text(s: impl Into<String>) -> Result<CallToolResult, ErrorData> {
    Ok(CallToolResult::success(vec![ContentBlock::text(s)]))
}
fn err_text(s: impl Into<String>) -> Result<CallToolResult, ErrorData> {
    Ok(CallToolResult::error(vec![ContentBlock::text(s)]))
}
fn png_result(png: &[u8], note: String) -> Result<CallToolResult, ErrorData> {
    let b64 = base64::engine::general_purpose::STANDARD.encode(png);
    Ok(CallToolResult::success(vec![ContentBlock::image(b64, "image/png"), ContentBlock::text(note)]))
}

/// Scene source from `scene_json` or `scene_name`, parsed and validated.
fn load(scene_json: &Option<String>, scene_name: &Option<String>) -> Result<Compiled, String> {
    let src = match (scene_json, scene_name) {
        (Some(j), _) => j.clone(),
        (None, Some(n)) => {
            let n = safe_name(n)?;
            let p = scenes_dir().join(format!("{n}.json"));
            std::fs::read_to_string(&p).map_err(|e| format!("cannot read scene `{n}`: {e}"))?
        }
        _ => return Err("provide scene_json or scene_name".into()),
    };
    let scene = Scene::from_json(&src)?;
    let errs = scene.validate();
    if !errs.is_empty() {
        return Err(format!("{} error(s):\n- {}", errs.len(), errs.join("\n- ")));
    }
    Ok(Compiled::new(scene))
}

fn safe_name(n: &str) -> Result<&str, String> {
    if !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        Ok(n)
    } else {
        Err(format!("invalid scene name `{n}` (use letters, digits, - and _)"))
    }
}

fn fmt_t(t: f64) -> String {
    format!("t={:.2}s", t)
}

#[derive(Deserialize, schemars::JsonSchema)]
struct SceneRef {
    /// Scene IR as a JSON string.
    scene_json: Option<String>,
    /// Name of a saved scene in web/src/scenes (without .json); used if scene_json is absent.
    scene_name: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct FrameArgs {
    /// Scene IR as a JSON string.
    scene_json: Option<String>,
    /// Saved scene name (alternative to scene_json).
    scene_name: Option<String>,
    /// Time in seconds (clamped to 0..duration).
    t: f64,
    /// Output width in pixels (default 640).
    width: Option<u32>,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct SheetArgs {
    /// Scene IR as a JSON string.
    scene_json: Option<String>,
    /// Saved scene name (alternative to scene_json).
    scene_name: Option<String>,
    /// Number of evenly spaced frames, 1..=24 (default 6).
    frames: Option<u32>,
    /// Total sheet width in pixels (default 960).
    width: Option<u32>,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct DlArgs {
    /// Scene IR as a JSON string.
    scene_json: Option<String>,
    /// Saved scene name (alternative to scene_json).
    scene_name: Option<String>,
    /// Time in seconds.
    t: f64,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct CasArgs {
    /// derivative | simplify | evaluate | equivalent
    op: String,
    /// Expression, e.g. "sin(x)^2". Functions: sin cos tan exp ln sqrt abs; operators + - * / ^.
    expr: String,
    /// Variable name (default "x").
    var: Option<String>,
    /// Second expression for op=equivalent.
    other: Option<String>,
    /// Variable bindings for op=evaluate, e.g. {"x": 1.5}.
    vars: Option<std::collections::BTreeMap<String, f64>>,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct SaveArgs {
    /// File name without extension (letters, digits, - and _).
    name: String,
    /// Scene IR as a JSON string.
    scene_json: String,
}

#[derive(Clone)]
struct Lemma {
    #[expect(dead_code, reason = "read by the tool_handler macro")]
    tool_router: ToolRouter<Self>,
}

fn render_at(cp: &Compiled, t: f64, width: u32) -> Result<lemma_raster::Image, String> {
    let t = t.clamp(0.0, cp.scene.duration);
    let dl = frame_compiled(cp, t);
    lemma_raster::render(&dl, cp.scene.viewport.w, cp.scene.viewport.h, &cp.scene.background, width)
}

#[tool_router]
impl Lemma {
    fn new() -> Self {
        Self { tool_router: Self::tool_router() }
    }

    #[tool(description = "Describe the Lemma scene IR (object kinds, actions, easing, fields) and where the demo example lives.")]
    async fn scene_schema(&self) -> Result<CallToolResult, ErrorData> {
        let demo = scenes_dir().join("derivative-of-sin.json");
        ok_text(format!("{SCHEMA_TEXT}\nExample scene: {}\n", demo.display()))
    }

    #[tool(description = "Validate a scene. Returns 'ok (duration Ns)' or a list of errors. Accepts scene_json or scene_name.")]
    async fn validate_scene(&self, Parameters(a): Parameters<SceneRef>) -> Result<CallToolResult, ErrorData> {
        match load(&a.scene_json, &a.scene_name) {
            Ok(cp) => ok_text(format!("ok (duration {}s, {} objects, {} actions)", cp.scene.duration, cp.scene.objects.len(), cp.scene.timeline.len())),
            Err(e) => err_text(e),
        }
    }

    #[tool(description = "Render one frame at time t as a PNG image. Use to look at the scene.")]
    async fn render_frame(&self, Parameters(a): Parameters<FrameArgs>) -> Result<CallToolResult, ErrorData> {
        let cp = match load(&a.scene_json, &a.scene_name) {
            Ok(c) => c,
            Err(e) => return err_text(e),
        };
        let r = render_at(&cp, a.t, a.width.unwrap_or(640)).and_then(|pm| lemma_raster::encode_png(&pm));
        match r {
            Ok(png) => png_result(&png, format!("{} of {}s", fmt_t(a.t.clamp(0.0, cp.scene.duration)), cp.scene.duration)),
            Err(e) => err_text(e),
        }
    }

    #[tool(description = "Render N evenly spaced frames (first at t=0, last at the end) as one labelled PNG grid, to check the whole animation in one call.")]
    async fn render_contact_sheet(&self, Parameters(a): Parameters<SheetArgs>) -> Result<CallToolResult, ErrorData> {
        let cp = match load(&a.scene_json, &a.scene_name) {
            Ok(c) => c,
            Err(e) => return err_text(e),
        };
        match contact_sheet_png(&cp, a.frames.unwrap_or(6), a.width.unwrap_or(960)) {
            Ok(png) => png_result(&png, format!("{} frames over {}s", a.frames.unwrap_or(6).clamp(1, 24), cp.scene.duration)),
            Err(e) => err_text(e),
        }
    }

    #[tool(description = "The JSON display list (paths, circles, text in scene pixel space) at time t, for precise checks.")]
    async fn display_list(&self, Parameters(a): Parameters<DlArgs>) -> Result<CallToolResult, ErrorData> {
        match load(&a.scene_json, &a.scene_name) {
            Ok(cp) => {
                let dl = frame_compiled(&cp, a.t.clamp(0.0, cp.scene.duration));
                ok_text(serde_json::to_string(&dl).unwrap_or_default())
            }
            Err(e) => err_text(e),
        }
    }

    #[tool(description = "Tiny CAS. op=derivative|simplify|evaluate (needs vars)|equivalent (numeric spot-check of expr vs other at ~20 points).")]
    async fn cas(&self, Parameters(a): Parameters<CasArgs>) -> Result<CallToolResult, ErrorData> {
        match run_cas(&a) {
            Ok(s) => ok_text(s),
            Err(e) => err_text(e),
        }
    }

    #[tool(description = "Validate a scene and write it to web/src/scenes/<name>.json so the web player lists it.")]
    async fn save_scene(&self, Parameters(a): Parameters<SaveArgs>) -> Result<CallToolResult, ErrorData> {
        let name = match safe_name(&a.name) {
            Ok(n) => n,
            Err(e) => return err_text(e),
        };
        if let Err(e) = load(&Some(a.scene_json.clone()), &None) {
            return err_text(format!("not saved: {e}"));
        }
        let dir = scenes_dir();
        let pretty = serde_json::from_str::<serde_json::Value>(&a.scene_json)
            .and_then(|v| serde_json::to_string_pretty(&v))
            .unwrap_or(a.scene_json.clone());
        let path = dir.join(format!("{name}.json"));
        if let Err(e) = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, pretty + "\n")) {
            return err_text(format!("cannot write {}: {e}", path.display()));
        }
        ok_text(format!("saved {}", path.display()))
    }

    #[tool(description = "List saved scene names in web/src/scenes.")]
    async fn list_scenes(&self) -> Result<CallToolResult, ErrorData> {
        let mut names: Vec<String> = std::fs::read_dir(scenes_dir())
            .map(|rd| {
                rd.filter_map(|e| e.ok())
                    .filter_map(|e| e.path().file_stem().map(|s| s.to_string_lossy().to_string()).filter(|_| e.path().extension().is_some_and(|x| x == "json")))
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        ok_text(if names.is_empty() { "(none)".into() } else { names.join("\n") })
    }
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

#[tool_handler]
impl ServerHandler for Lemma {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build()).with_instructions(
            "Author Lemma math-animation scenes. Loop: scene_schema -> write scene JSON -> validate_scene -> render_contact_sheet / render_frame to look at it -> cas to check the math -> save_scene.",
        )
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let service = Lemma::new().serve(rmcp::transport::stdio()).await?;
    service.waiting().await?;
    Ok(())
}
