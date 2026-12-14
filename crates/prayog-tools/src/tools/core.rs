//! Tier 0: scene lifecycle, history, toolsets, help.
use crate::io::safe_name;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::{find_tool, registry, toolsets, ToolDef};
use crate::scene::{action_kind, action_span, action_target, arr, kind_of, obj_id};
use crate::session::{new_scene_value, viewport_for, Doc, Session};
use crate::tool;
use crate::types::default_palette;
use prayog_core::names::display_name;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum DurationArg {
    Seconds(f64),
    /// `"auto"`: follow the timeline.
    Word(String),
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Empty {}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SceneNewArgs {
    /// Scene title (default "Untitled").
    pub title: Option<String>,
    /// 16:9 (default), 9:16, 1:1 or 4:3.
    pub aspect: Option<String>,
    /// Background hex colour (default #0f1117).
    pub background: Option<String>,
    /// Seconds, or "auto" (default) to follow the timeline.
    pub duration: Option<DurationArg>,
    /// primary | middle | secondary (default) | higher | university: scales the default caption, tick-label and value-text sizes and the lint minimum.
    pub audience: Option<String>,
}

fn check_audience(a: &str) -> Result<()> {
    if prayog_core::audience::AUDIENCES.contains(&a) {
        Ok(())
    } else {
        Err(ToolError(format!("audience must be one of {}, got `{a}`", prayog_core::audience::AUDIENCES.join(", "))))
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SceneOpenArgs {
    /// Saved sample name (see scene_list). Give this or `path`.
    pub name: Option<String>,
    /// Repo-relative .json path, e.g. projects/my-lesson/scene.json (no `..`, not absolute).
    pub path: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SceneSaveArgs {
    /// Name to save under; defaults to the name the scene was opened or last saved with.
    pub name: Option<String>,
    /// Repo-relative .json path to write (parent dirs are created; no `..`, not absolute). Default: projects/<title-slug>/scene.json.
    pub path: Option<String>,
    /// true: write web/src/scenes/<name>.json as a built-in sample instead (must then be registered in prayog-mcp resources SAMPLES). Default false.
    pub as_sample: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SceneSettingsArgs {
    pub title: Option<String>,
    pub aspect: Option<String>,
    pub background: Option<String>,
    /// Seconds, or "auto".
    pub duration: Option<DurationArg>,
    /// primary | middle | secondary (default) | higher | university: scales the default caption, tick-label and value-text sizes and the lint minimum. Set it before adding objects.
    pub audience: Option<String>,
    /// Seconds the scene holds after its last action when the duration is "auto" (0 to 10, default 0.25; the scene is never shorter than 2 s).
    pub tail: Option<f64>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StepsArgs {
    /// How many steps (default 1).
    pub steps: Option<u32>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ToolsetNames {
    /// Toolset names, or ["all"].
    pub names: Vec<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HelpArgs {
    /// A tool name or a toolset name; omit for an overview.
    pub topic: Option<String>,
}

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!("scene_new", "core", 0, "Start a new empty scene (replaces the session scene; undoable). Duration follows the timeline unless you set it. audience (primary|middle|secondary default|higher|university) scales default text sizes.", SceneNewArgs, r#"{"title":"Pythagoras","aspect":"16:9"}"#, scene_new),
        tool!("scene_open", "core", 0, "Load a scene into the session: `path` (repo-relative .json, e.g. projects/<slug>/scene.json) or `name` (a built-in sample).", SceneOpenArgs, r#"{"path":"projects/my-lesson/scene.json"}"#, scene_open),
        tool!("scene_save", "core", 0, "Validate and save the session scene to `path` (repo-relative .json, parent dirs created; default projects/<title-slug>/scene.json). Only as_sample:true writes web/src/scenes. Returns the absolute path.", SceneSaveArgs, r#"{"path":"projects/my-lesson/scene.json"}"#, scene_save),
        tool!("scene_list", "core", 0, "List saved scene names.", Empty, "{}", scene_list),
        tool!("scene_summary", "core", 0, "Compact outline of the session scene: objects, labels, beats, timeline. Cheap to read.", Empty, "{}", scene_summary),
        tool!("scene_settings", "core", 0, "Read or change title, aspect, background, duration and audience (primary|middle|secondary|higher|university: scales default caption, tick-label and value-text sizes and the lint minimum; set it before adding objects). With no arguments it just reports them.", SceneSettingsArgs, r##"{"background":"#101820","duration":"auto"}"##, scene_settings),
        tool!("undo", "core", 0, "Undo the last edit(s) of the session scene.", StepsArgs, r#"{"steps":1}"#, undo),
        tool!("redo", "core", 0, "Redo undone edit(s).", StepsArgs, r#"{"steps":1}"#, redo),
        tool!("toolsets_list", "core", 0, "List toolsets (compartments) with their tools and whether each is on.", Empty, "{}", toolsets_list),
        tool!("toolsets_enable", "core", 0, "Turn toolsets on; the tool list changes (tools/list_changed).", ToolsetNames, r#"{"names":["object","style","number"]}"#, toolsets_enable),
        tool!("toolsets_disable", "core", 0, "Turn toolsets off (core stays on).", ToolsetNames, r#"{"names":["style"]}"#, toolsets_disable),
        tool!("help", "core", 0, "Usage, schema and an example for a tool or a toolset; with no topic, an overview.", HelpArgs, r#"{"topic":"style_set"}"#, help),
    ]
}

fn parse_duration(d: &Option<DurationArg>) -> Result<Option<Option<f64>>> {
    Ok(match d {
        None => None,
        Some(DurationArg::Seconds(s)) if *s > 0.0 && s.is_finite() => Some(Some(*s)),
        Some(DurationArg::Seconds(s)) => return Err(ToolError(format!("duration {s} must be > 0 seconds"))),
        Some(DurationArg::Word(w)) if w == "auto" => Some(None),
        Some(DurationArg::Word(w)) => return Err(ToolError(format!("bad duration `{w}` (seconds or \"auto\")"))),
    })
}

fn check_bg(b: &str) -> Result<String> {
    crate::types::parse_hex(b).ok_or_else(|| ToolError(format!("bad background `{b}` (use a hex colour like #0f1117)")))
}

fn scene_new(s: &mut Session, a: SceneNewArgs) -> Result<Outcome> {
    let vp = viewport_for(a.aspect.as_deref().unwrap_or("16:9"))?;
    let bg = check_bg(a.background.as_deref().unwrap_or("#0f1117"))?;
    let dur = parse_duration(&a.duration)?.unwrap_or(None);
    let title = a.title.unwrap_or_else(|| "Untitled".into());
    let mut scene = new_scene_value(&title, vp, &bg, dur.unwrap_or(2.0));
    if let Some(au) = &a.audience {
        check_audience(au)?;
        scene["audience"] = json!(au);
    }
    s.replace(Doc { scene, palette: default_palette(), auto_duration: dur.is_none(), tail: crate::session::DEFAULT_TAIL })?;
    s.name = None;
    Ok(Outcome::new(format!("new scene \"{title}\" {}x{}", vp.0, vp.1)))
}

fn scene_open(s: &mut Session, a: SceneOpenArgs) -> Result<Outcome> {
    let (label, text) = match (&a.path, &a.name) {
        (Some(p), _) => (p.clone(), s.io.read_path(p)?),
        (None, Some(n)) => {
            let n = safe_name(n)?;
            (n.to_string(), s.io.read(n)?)
        }
        (None, None) => return Err(ToolError("give `path` (projects/<slug>/scene.json) or `name` (a sample)".into())),
    };
    let scene: Value = serde_json::from_str(&text).map_err(|e| ToolError(format!("`{label}` is not valid JSON: {e}")))?;
    s.replace(Doc { scene, palette: default_palette(), auto_duration: false, tail: crate::session::DEFAULT_TAIL })?;
    s.name = Some(label.clone());
    let ids: Vec<String> = arr(s.scene(), "objects").iter().map(|o| obj_id(o).to_string()).collect();
    Ok(Outcome::new(format!("opened `{label}`: {}", one_line(s.scene()))).created(ids))
}

fn title_slug(scene: &Value) -> String {
    let t = scene.get("title").and_then(Value::as_str).unwrap_or("");
    let mut out = String::new();
    for c in t.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-').to_string();
    if out.is_empty() { "untitled".into() } else { out }
}

fn scene_save(s: &mut Session, a: SceneSaveArgs) -> Result<Outcome> {
    s.typed().map_err(|e| ToolError(format!("not saved: {e}")))?;
    let text = serde_json::to_string_pretty(s.scene()).map_err(|e| ToolError(e.to_string()))? + "\n";
    if a.as_sample.unwrap_or(false) {
        if a.path.is_some() {
            return Err(ToolError("as_sample writes web/src/scenes/<name>.json; drop `path`".into()));
        }
        let name = a.name.or_else(|| s.name.clone()).unwrap_or_else(|| title_slug(s.scene()));
        let name = safe_name(&name)?.to_string();
        let at = s.io.write(&name, &text)?;
        s.name = Some(name.clone());
        return Ok(Outcome::new(format!("saved sample `{name}` ({at}). Register it in crates/prayog-mcp/src/resources.rs SAMPLES (a test fails until you do)."))
            .data(json!({ "path": at })));
    }
    let path = match (a.path, a.name) {
        (Some(p), _) => p,
        (None, Some(n)) => format!("projects/{}/scene.json", safe_name(&n)?),
        (None, None) => format!("projects/{}/scene.json", title_slug(s.scene())),
    };
    let at = s.io.write_path(&path, &text)?;
    s.name = Some(path.clone());
    Ok(Outcome::new(format!("saved `{path}` ({at})")).data(json!({ "path": at })))
}

fn scene_list(s: &mut Session, _: Empty) -> Result<Outcome> {
    let names = s.io.list()?;
    Ok(Outcome::new(format!("{} saved scene(s)", names.len())).data(json!({ "scenes": names })))
}

pub fn one_line(scene: &Value) -> String {
    let n = |k: &str| arr(scene, k).len();
    let vars = scene.get("trackers").and_then(Value::as_object).map_or(0, |m| m.len());
    format!(
        "\"{}\", {}s, {} objects, {} actions, {} vars",
        scene.get("title").and_then(Value::as_str).unwrap_or(""),
        scene.get("duration").and_then(Value::as_f64).unwrap_or(0.0),
        n("objects"),
        n("timeline"),
        vars
    )
}

fn scene_summary(s: &mut Session, _: Empty) -> Result<Outcome> {
    let scene = s.scene();
    let typed = s.typed().ok();
    let name_of = |id: &str| typed.as_ref().map(|t| display_name(t, id)).unwrap_or_else(|| id.to_string());
    let objects: Vec<Value> = arr(scene, "objects")
        .iter()
        .map(|o| json!({"id": obj_id(o), "kind": kind_of(o), "name": name_of(obj_id(o))}))
        .collect();
    let reveal_start = |id: &str| arr(scene, "timeline").iter().filter(|a| action_target(a) == Some(id) && matches!(action_kind(a), "create" | "fade_in")).map(|a| action_span(a).0).fold(f64::INFINITY, f64::min);
    let mut beats: Vec<(f64, String)> = arr(scene, "objects")
        .iter()
        .filter(|o| kind_of(o) == "text" && o.get("role").and_then(Value::as_str) == Some("caption"))
        .map(|o| (reveal_start(obj_id(o)), o.get("text").and_then(Value::as_str).unwrap_or("").to_string()))
        .collect();
    beats.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let timeline: Vec<String> = arr(scene, "timeline")
        .iter()
        .map(|a| {
            let (st, en) = action_span(a);
            let what = action_target(a).map(String::from).or_else(|| a.get("tracker").and_then(Value::as_str).map(|t| format!("var {t}"))).unwrap_or_default();
            format!("{st:.1}-{en:.1}s {} {what}", action_kind(a))
        })
        .collect();
    let mut outline = vec![one_line(scene)];
    outline.extend(objects.iter().map(|o| format!("  {} [{}] {}", o["id"].as_str().unwrap_or(""), o["kind"].as_str().unwrap_or(""), o["name"].as_str().unwrap_or(""))));
    if !beats.is_empty() {
        outline.push("beats:".into());
        outline.extend(beats.iter().map(|(t, c)| format!("  {t:.1}s \"{c}\"")));
    }
    if !timeline.is_empty() {
        outline.push("timeline:".into());
        outline.extend(timeline.iter().map(|l| format!("  {l}")));
    }
    let vars = scene.get("trackers").cloned().unwrap_or(json!({}));
    Ok(Outcome::new(one_line(scene)).data(json!({
        "title": scene.get("title"), "duration": scene.get("duration"), "viewport": scene.get("viewport"),
        "vars": vars, "objects": objects,
        "beats": beats.iter().map(|(t, c)| json!({"start": t, "text": c})).collect::<Vec<_>>(),
        "timeline": timeline, "outline": outline.join("\n"),
    })))
}

fn scene_settings(s: &mut Session, a: SceneSettingsArgs) -> Result<Outcome> {
    let dur = parse_duration(&a.duration)?;
    let bg = a.background.as_deref().map(check_bg).transpose()?;
    let vp = a.aspect.as_deref().map(viewport_for).transpose()?;
    if let Some(au) = &a.audience {
        check_audience(au)?;
    }
    if let Some(t) = a.tail {
        if !(t.is_finite() && (0.0..=10.0).contains(&t)) {
            return Err(ToolError(format!("tail {t} must be between 0 and 10 seconds (hint: 0.25 is the default, 0 ends the scene on the last action)")));
        }
    }
    if a.title.is_none() && dur.is_none() && bg.is_none() && vp.is_none() && a.audience.is_none() && a.tail.is_none() {
        let sc = s.scene();
        return Ok(Outcome::new(one_line(sc)).data(json!({
            "title": sc.get("title"), "duration": sc.get("duration"), "auto_duration": s.doc().auto_duration, "tail": s.doc().tail,
            "background": sc.get("background"), "viewport": sc.get("viewport"),
            "audience": sc.get("audience").cloned().unwrap_or(json!("secondary")),
        })));
    }
    let mut warnings = vec![];
    let mut did = vec![];
    s.edit(|d| {
        if let Some(t) = &a.title {
            d.scene["title"] = json!(t);
            did.push("title");
        }
        if let Some(b) = &bg {
            d.scene["background"] = json!(b);
            did.push("background");
        }
        if let Some(au) = &a.audience {
            d.scene["audience"] = json!(au);
            did.push("audience");
        }
        if let Some(v) = vp {
            d.scene["viewport"] = json!({"w": v.0, "h": v.1});
            warnings.push("aspect changed: existing objects keep their positions and are not rescaled".to_string());
            did.push("aspect");
        }
        if let Some(t) = a.tail {
            d.tail = t;
            did.push("tail");
        }
        match dur {
            Some(Some(x)) => {
                d.scene["duration"] = json!(x);
                d.auto_duration = false;
                did.push("duration");
            }
            Some(None) => {
                d.auto_duration = true;
                did.push("duration");
            }
            None => {}
        }
        Ok(())
    })?;
    Ok(Outcome::new(format!("updated {}", did.join(", "))).warnings(warnings))
}

fn undo(s: &mut Session, a: StepsArgs) -> Result<Outcome> {
    let n = a.steps.unwrap_or(1).clamp(1, 100);
    let mut done = vec![];
    for _ in 0..n {
        match s.undo() {
            Ok(l) => done.push(l),
            Err(e) if done.is_empty() => return Err(e),
            Err(_) => break,
        }
    }
    Ok(Outcome::new(format!("undid {}; now {}", done.join(", "), one_line(s.scene()))))
}

fn redo(s: &mut Session, a: StepsArgs) -> Result<Outcome> {
    let n = a.steps.unwrap_or(1).clamp(1, 100);
    let mut done = vec![];
    for _ in 0..n {
        match s.redo() {
            Ok(l) => done.push(l),
            Err(e) if done.is_empty() => return Err(e),
            Err(_) => break,
        }
    }
    Ok(Outcome::new(format!("redid {}; now {}", done.join(", "), one_line(s.scene()))))
}

fn toolsets_list(s: &mut Session, _: Empty) -> Result<Outcome> {
    let list: Vec<Value> = toolsets()
        .iter()
        .map(|(n, c)| {
            let tools: Vec<&str> = registry().iter().filter(|t| t.toolset == *n).map(|t| t.name).collect();
            json!({"name": n, "enabled": s.enabled.contains(*n), "tools": c, "tool_names": tools})
        })
        .collect();
    let on: Vec<&str> = s.enabled.iter().map(|x| x.as_str()).collect();
    Ok(Outcome::new(format!("enabled: {}", on.join(", "))).data(json!({ "toolsets": list })))
}

fn resolve_names(names: &[String]) -> Result<Vec<String>> {
    let known: Vec<&str> = toolsets().iter().map(|t| t.0).collect();
    if names.iter().any(|n| n == "all") {
        return Ok(known.iter().map(|s| s.to_string()).collect());
    }
    for n in names {
        if !known.contains(&n.as_str()) {
            return Err(ToolError(format!("unknown toolset `{n}` (available: {})", known.join(", "))));
        }
    }
    Ok(names.to_vec())
}

fn toolsets_enable(s: &mut Session, a: ToolsetNames) -> Result<Outcome> {
    let names = resolve_names(&a.names)?;
    let added: Vec<String> = names.into_iter().filter(|n| s.enabled.insert(n.clone())).collect();
    let n: usize = toolsets().iter().filter(|t| added.iter().any(|a| a == t.0)).map(|t| t.1).sum();
    Ok(Outcome::new(format!("enabled {} ({n} new tools)", if added.is_empty() { "nothing new".into() } else { added.join(", ") })))
}

fn toolsets_disable(s: &mut Session, a: ToolsetNames) -> Result<Outcome> {
    let names = resolve_names(&a.names)?;
    let mut warnings = vec![];
    let mut off = vec![];
    for n in names {
        if n == "core" {
            warnings.push("core cannot be turned off".to_string());
        } else if s.enabled.remove(&n) {
            off.push(n);
        }
    }
    Ok(Outcome::new(format!("disabled {}", if off.is_empty() { "nothing".into() } else { off.join(", ") })).warnings(warnings))
}

/// The "watch it live" section of `help` (also pinned by a test).
pub const LIVE_PREVIEW_HELP: &str = "Live preview: to let the user watch the scene being built, call toolsets_enable([\"output\"]) then open_preview once, before building. The browser tab it opens redraws itself after every edit, undo or redo (preview_status shows connected tabs). Never start a dev server (npm run dev, vite, python -m http.server) and never reload the page.";

fn help(_: &mut Session, a: HelpArgs) -> Result<Outcome> {
    let Some(topic) = a.topic else {
        let sets: Vec<String> = toolsets().iter().map(|(n, c)| format!("{n} ({c})")).collect();
        return Ok(Outcome::new(format!("toolsets: {}. help {{topic}} for a tool or toolset; toolsets_enable to turn one on. {LIVE_PREVIEW_HELP}", sets.join(", ")))
            .data(json!({"toolsets": sets})));
    };
    if let Some(t) = find_tool(&topic) {
        let example = serde_json::from_str::<Value>(t.example).unwrap_or(Value::Null);
        return Ok(Outcome::new(t.description).data(json!({
            "tool": t.name, "toolset": t.toolset, "tier": t.tier, "schema": (t.schema)(), "example": example,
        })));
    }
    let tools: Vec<Value> = registry().iter().filter(|t| t.toolset == topic).map(|t| json!({"name": t.name, "tier": t.tier, "description": t.description})).collect();
    if tools.is_empty() {
        let known: Vec<&str> = toolsets().iter().map(|t| t.0).collect();
        return Err(ToolError(format!("no tool or toolset named `{topic}` (toolsets: {})", known.join(", "))));
    }
    Ok(Outcome::new(format!("toolset `{topic}`: {} tools", tools.len())).data(json!({ "toolset": topic, "tools": tools })))
}
