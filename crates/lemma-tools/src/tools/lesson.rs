//! Tier 5 lesson tools, built ONLY by calling lower-tier tools through the registry:
//! `lesson_storyboard` (a whole scene from beats), `lesson_autofix` (fix what lint finds),
//! `lesson_retime` (rescale beats to a reading or speaking pace).
use super::anim::{r3, r6};
use super::build::{nested_set, transform_moved};
use super::group::{descendants, owner_of};
use super::lint::{blank_at_zero, dead_gaps_with, nothing_at_zero, CHARS_PER_SEC, DEAD_KEEP, MIN_CAPTION_SECS, MIN_TEXT};
use super::timeline_plus::{is_step_tool, Step};
use crate::geometry::{placed_at, sample_times, Rect};
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::{call_nested, find_tool, ToolDef};
use crate::scene::{action_kind, action_span, action_target, arr, find_object, is_reveal, kind_of, obj_id};
use crate::session::{check_scene, Session};
use crate::tool;
use crate::tools::core::Empty;
use crate::types::Time;
use lemma_core::Compiled;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

/// A recipe to run inside a beat.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RecipeCall {
    /// Recipe name, with or without the prefix: "derivative_slope" or "recipe_derivative_slope".
    pub name: String,
    /// The recipe's own arguments (f, x_range, a, b ...). The storyboard fills in `id`, `at`, `size`, `title` (the beat caption) and `speed` unless you set them.
    pub args: Option<Value>,
}

/// One beat of the lesson.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BeatSpec {
    /// What the viewer reads, shown as the caption at the bottom (long captions wrap). Also the heading of the beat unless `title` is given.
    pub caption: String,
    /// Section heading at the top of the beat: a text, `false` for none, or leave it out for the default (the caption, unless the storyboard has `show_titles: false`).
    pub title: Option<BeatTitle>,
    /// A recipe to build and play in this beat.
    pub recipe: Option<RecipeCall>,
    /// Tier-1 tool calls (creating tools, `anim_*`) played in this beat, wrapped in `timeline_beat` with the caption. After a recipe they play once the recipe ends.
    pub steps: Option<Vec<Step>>,
}

/// A beat's heading: its own text, or a switch (`false` hides it, `true` uses the caption).
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum BeatTitle {
    Show(bool),
    Text(String),
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StoryboardArgs {
    /// Lesson title: shown on the title card and used as the scene title.
    pub title: String,
    /// 16:9 (default), 9:16, 1:1 or 4:3.
    pub aspect: Option<String>,
    /// 1 to 12 beats, played in order.
    pub beats: Vec<BeatSpec>,
    /// Pace of recipes and the title card: 1 is the default, 2 twice as fast, 0.5 half speed (0.25 to 4).
    pub pace: Option<f64>,
    /// Add the closing recap (heading, list of the beat captions, "Recap: ..." caption). Default true. Pass false to build only part of a lesson and carry on with `timeline_beat`.
    pub recap: Option<bool>,
    /// Add the opening title card. Default true; false starts the first beat at 0 s.
    pub title_card: Option<bool>,
    /// Give every beat a heading (default true). false: no beat has a heading unless it sets its own `title` text; no "Intro" or caption-copy heading is ever invented.
    pub show_titles: Option<bool>,
    /// Add to the current scene instead of replacing it (default false). The beats start after the current end of the timeline (or at `start`); steps may use objects that already exist, and objects made by earlier beats of the same call. With `append` the title card and the recap default to false (set `title_card: true` / `recap: true` to add them).
    pub append: Option<bool>,
    /// Seconds where the first beat starts when `append` is true (default: the current end of the timeline).
    pub start: Option<f64>,
    /// primary | middle | secondary (default) | higher | university: scales default caption, tick-label and value-text sizes (ignored with `append`: the scene keeps its own).
    pub audience: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RetimeArgs {
    /// Reading speed in characters per second (3 to 40). Give this or `wpm`.
    pub chars_per_sec: Option<f64>,
    /// Speaking speed in words per minute (30 to 400; chars/s = wpm / 10, so 150 wpm = 15 chars/s). Give this or `chars_per_sec`.
    pub wpm: Option<f64>,
}

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!(
            "lesson_storyboard",
            "lesson",
            5,
            "Build a whole lesson in one call: a new scene (this REPLACES the current scene unless `append: true`, which adds the beats after the current end or at `start`) with a title card (visible from t=0, never a blank first frame), then each beat in order (1 to 12 beats; a recipe, or a caption with tier-1 or anim_* steps), then a recap. `recap: false` and `title_card: false` leave those out, so you can build a partial lesson and continue with `timeline_beat` (start \"end\" or \"after:<id>+s\"). `pace` speeds up or slows down recipes and the title card. A recipe beat plays the recipe's own captions first, then the beat's `caption` is shown as a closing caption (with any `steps` before it) while the recipe is still on screen, so the caption always appears in the video and in export_vtt. Recipes get a region that fits the canvas and fade out when their beat ends. Steps are validated before anything runs; any failure rolls the whole storyboard back (one undo step). Beats with the same caption as the one before keep one caption on screen (no fade out and in). `title: false` on a beat, or `show_titles: false`, leaves out the heading. Returns the scene summary with each beat's time span.",
            StoryboardArgs,
            r#"{"title":"What is a derivative?","beats":[{"caption":"The slope of a curve","recipe":{"name":"derivative_slope"}},{"caption":"Zooming in on a limit","recipe":{"name":"limit_approach"}}]}"#,
            lesson_storyboard
        ),
        tool!(
            "lesson_autofix",
            "lesson",
            5,
            "Run lint and fix what can be fixed: wrap text that runs past the canvas edge (sets or shrinks max_width) before moving it, nudge overlapping text apart, lengthen captions that are shown too briefly, pull off-canvas items back into the canvas, raise tiny text and text under the audience minimum, reveal never-shown objects that something else animates. Fixes `small_content` and `off_centre` by resizing and recentring the axes (everything on them follows; free groups beside them are moved too when only recentring). A text attached to another object (`text_label`, or placed on axes) is never translated: the free text it collides with moves instead, otherwise the issue stays in `remaining` with a reason. Also fixes `blank_start` (moves the first reveal to t=0, or shows it without a fade) and `dead_time` (pulls later actions earlier so no gap is over 0.8 s). Returns what was fixed and what remains (with reasons). One undo step.",
            Empty,
            "{}",
            lesson_autofix
        ),
        tool!(
            "lesson_retime",
            "lesson",
            5,
            "Rescale every beat to a reading or speaking pace: each captioned beat lasts its caption's reading time at that pace (plus a short pad), with the timing inside the beat kept in proportion. Beats stretch or shrink by at most 2x to 3x. Afterwards dead time (over 1.5 s with nothing moving and no caption being read) is closed to 0.8 s.",
            RetimeArgs,
            r#"{"wpm":130}"#,
            lesson_retime
        ),
    ]
}

// ---------------------------------------------------------------- shared helpers

fn viewport(scene: &Value) -> (f64, f64) {
    (scene.pointer("/viewport/w").and_then(Value::as_f64).unwrap_or(1280.0), scene.pointer("/viewport/h").and_then(Value::as_f64).unwrap_or(720.0))
}

fn end_of(scene: &Value) -> f64 {
    Time::Ref("end".into()).resolve(scene).unwrap_or(0.0)
}

fn short(text: &str, max: usize) -> String {
    let t = text.trim();
    if t.chars().count() <= max {
        t.to_string()
    } else {
        let cut: String = t.chars().take(max.saturating_sub(1)).collect();
        format!("{}…", cut.trim_end())
    }
}

/// Toolsets whose tools a storyboard beat may use as `recipe`: the topic recipes and the physics recipes.
fn is_recipe_set(toolset: &str) -> bool {
    toolset == "recipes" || toolset == "physics_recipes"
}

fn recipe_tool(name: &str) -> String {
    let n = name.trim();
    format!("recipe_{}", n.strip_prefix("recipe_").unwrap_or(n))
}

fn step_json(st: &Step) -> Value {
    let mut v = json!({"tool": st.tool});
    if let Some(a) = &st.args {
        v["args"] = a.clone();
    }
    if let Some(at) = st.at {
        v["at"] = json!(at);
    }
    v
}

fn note(created: &mut Vec<String>, o: &Outcome) {
    for c in &o.created {
        if !created.contains(c) {
            created.push(c.clone());
        }
    }
}

/// A beat's heading, or None when it has none.
fn beat_heading(b: &BeatSpec, show_titles: bool) -> Option<String> {
    let own = match &b.title {
        Some(BeatTitle::Text(t)) => Some(t.trim().trim_end_matches('.').to_string()),
        Some(BeatTitle::Show(false)) => return None,
        Some(BeatTitle::Show(true)) => None,
        None if !show_titles => return None,
        None => None,
    };
    Some(own.unwrap_or_else(|| b.caption.trim().trim_end_matches('.').to_string()))
}

/// A prefix for beat object ids that no existing object uses (`l`, then `s2_l`, `s3_l` ...).
fn fresh_prefix(scene: &Value) -> String {
    let used = |p: &str| {
        arr(scene, "objects").iter().any(|o| {
            let id = obj_id(o);
            id.strip_prefix(p).is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()))
        })
    };
    if !used("l") {
        return "l".into();
    }
    (2..).map(|k| format!("s{k}_l")).find(|p| !used(p)).unwrap_or_default()
}

/// Blank first frame. `strict`: nothing drawn at t = 0 even if a fade starts there; otherwise as `lint_scene` reports it.
fn blank_now(s: &Session, strict: bool) -> bool {
    check_scene(s.scene()).is_ok_and(|t| {
        let cp = Compiled::new(t);
        if strict { nothing_at_zero(&cp, s.scene()) } else { blank_at_zero(&cp, s.scene()) }
    })
}

/// Two beats show the same caption: keep the earlier caption `keep` on screen until the later one `drop` would have
/// faded out, and remove `drop`.
fn merge_captions(s: &mut Session, keep: &str, drop: &str) -> Result<()> {
    const ME: &str = "lesson_storyboard";
    let rows = |s: &mut Session, target: &str| -> Result<Vec<Value>> {
        let l = call_nested(s, ME, "timeline_list", json!({"target": target, "kind": "fade_out"}))?;
        Ok(l.data["actions"].as_array().cloned().unwrap_or_default())
    };
    let new_out = rows(s, drop)?.first().and_then(|r| r["start"].as_f64());
    let old_out = rows(s, keep)?.first().and_then(|r| r["id"].as_str().map(String::from));
    let (Some(at), Some(id)) = (new_out, old_out) else { return Ok(()) };
    call_nested(s, ME, "timeline_retime", json!({"id": id, "start": r6(at)}))?;
    call_nested(s, ME, "object_delete", json!({"ids": [drop]}))?;
    Ok(())
}

/// Make something visible at t = 0: shift everything so the first reveal starts at 0 and, when `strict`, show the
/// first reveals at once (duration 0) instead of fading them in from nothing.
fn fix_blank_start(s: &mut Session, caller: &str, strict: bool) -> Result<Fix> {
    if !blank_now(s, strict) {
        return Ok(Fix::Gone);
    }
    let list = call_nested(s, caller, "timeline_list", json!({}))?;
    let rows: Vec<Value> = list.data["actions"].as_array().cloned().unwrap_or_default().into_iter().filter(|r| matches!(r["action"].as_str(), Some("create" | "fade_in"))).collect();
    let Some(first) = rows.iter().filter_map(|r| r["start"].as_f64()).reduce(f64::min) else { return Ok(Fix::Stuck("nothing is ever revealed".into())) };
    let mut what = String::new();
    if first > 1e-6 {
        call_nested(s, caller, "timeline_insert_time", json!({"at": r6(first), "amount": -r6(first)}))?;
        what = format!("the first reveal moved from {first:.1}s to 0s");
    }
    if strict && blank_now(s, true) {
        let list = call_nested(s, caller, "timeline_list", json!({}))?;
        let mut now: Vec<Value> = list.data["actions"].as_array().cloned().unwrap_or_default().into_iter().filter(|r| matches!(r["action"].as_str(), Some("create" | "fade_in")) && r["start"].as_f64().is_some_and(|x| x <= 1e-6) && r["duration"].as_f64().is_some_and(|x| x > 0.0)).collect();
        // headings and content before captions
        let scene = s.scene().clone();
        now.sort_by_key(|r| r["target"].as_str().is_some_and(|t| is_caption(&scene, t)));
        let mut shown = vec![];
        for r in now.iter().take(6) {
            let Some(id) = r["id"].as_str() else { continue };
            call_nested(s, caller, "timeline_retime", json!({"id": id, "duration": 0.0}))?;
            shown.push(r["target"].as_str().unwrap_or(id).to_string());
            if !blank_now(s, true) {
                break;
            }
        }
        if blank_now(s, true) {
            return Ok(Fix::Stuck("nothing can be made visible at t=0 (check the objects' opacity)".into()));
        }
        if !what.is_empty() {
            what.push_str("; ");
        }
        what.push_str(&format!("`{}` appears at once at t=0", shown.join("`, `")));
    }
    Ok(Fix::Fixed(what))
}

/// Pull later actions earlier so no dead stretch (from `min_from` on) stays longer than `DEAD_KEEP`.
fn fix_dead_time(s: &mut Session, caller: &str, min_from: f64, cps: f64) -> Result<Fix> {
    let gaps: Vec<_> = dead_gaps_with(s.scene(), true, cps).into_iter().filter(|g| g.from >= min_from - 1e-6).collect();
    if gaps.is_empty() {
        return Ok(Fix::Gone);
    }
    let mut done = vec![];
    // last first: closing a gap moves only what comes after it
    for g in gaps.iter().rev() {
        let Some(next) = g.next else { continue };
        let amount = (next - g.from) - DEAD_KEEP;
        if amount <= 1e-6 {
            continue;
        }
        call_nested(s, caller, "timeline_insert_time", json!({"at": r6(next), "amount": -r6(amount)}))?;
        done.push(format!("{:.1}s to {next:.1}s shortened by {amount:.1}s", g.from));
    }
    if done.is_empty() {
        return Ok(Fix::Stuck("the scene lasts longer than its last action: shorten its duration (scene_settings)".into()));
    }
    Ok(Fix::Fixed(format!("dead time closed ({})", done.join("; "))))
}

// ---------------------------------------------------------------- lesson_storyboard

/// Seconds the first beat starts before the title card has finished fading out.
const CARD_OVERLAP: f64 = 0.3;
/// Fade of the caption at the end of a beat (`timeline_beat`), and of the beat's content.
const CAPTION_FADE: f64 = 0.4;
const FADE_OUT: f64 = 0.6;
/// The recap lasts its reading time plus this; the first item shows after this long.
const RECAP_PAD: f64 = 1.5;
const RECAP_FIRST: f64 = 0.8;

/// Everything that can be checked without touching the session. Returns warnings.
fn validate_storyboard(a: &StoryboardArgs) -> Result<Vec<String>> {
    let mut warnings = vec![];
    if a.append == Some(true) && a.aspect.is_some() {
        warnings.push("`aspect` is ignored with append (the scene keeps its size)".to_string());
    }
    if a.start.is_some_and(|x| !(x.is_finite() && x >= 0.0)) {
        return Err("`start` must be seconds >= 0".into());
    }
    if a.title.trim().is_empty() {
        return Err("title is empty".into());
    }
    if a.beats.is_empty() || a.beats.len() > 12 {
        return Err(ToolError(format!("a storyboard needs 1 to 12 beats (got {})", a.beats.len())));
    }
    if let Some(p) = a.pace {
        if !(0.25..=4.0).contains(&p) {
            return Err(ToolError(format!("pace {p} must be between 0.25 and 4")));
        }
    }
    if let Some(asp) = &a.aspect {
        crate::session::viewport_for(asp)?;
    }
    for (i, b) in a.beats.iter().enumerate() {
        let at = |m: String| ToolError(format!("beat {} (\"{}\"): {m}", i + 1, short(&b.caption, 30)));
        if b.caption.trim().is_empty() {
            return Err(at("the caption is empty".into()));
        }
        if matches!(&b.title, Some(BeatTitle::Text(t)) if t.trim().is_empty()) {
            return Err(at("the title is empty (leave it out to use the caption)".into()));
        }
        if let Some(r) = &b.recipe {
            let tool = recipe_tool(&r.name);
            let def = find_tool(&tool).filter(|d| is_recipe_set(d.toolset)).ok_or_else(|| {
                let names: Vec<String> = crate::registry::registry().iter().filter(|d| is_recipe_set(d.toolset)).map(|d| d.name.trim_start_matches("recipe_").to_string()).collect();
                at(format!("no recipe `{}` (have: {})", r.name, names.join(", ")))
            })?;
            let args = match &r.args {
                None | Some(Value::Null) => json!({}),
                Some(v @ Value::Object(_)) => v.clone(),
                Some(_) => return Err(at("recipe args must be an object".into())),
            };
            (def.check_args)(args).map_err(|e| at(format!("{tool}: {e}")))?;
        }
        for (k, st) in b.steps.iter().flatten().enumerate() {
            let def = find_tool(&st.tool).ok_or_else(|| at(format!("step {} calls `{}`, which is not a registered tool (see help)", k + 1, st.tool)))?;
            if !is_step_tool(def) {
                return Err(at(format!("step {} calls `{}` (tier {}, {}); steps must be tier-1 tools or animation tools (anim_*) such as shape_*, graph_function, anim_draw, anim_fade_in, anim_highlight", k + 1, st.tool, def.tier, def.toolset)));
            }
            let args = match &st.args {
                None | Some(Value::Null) => json!({}),
                Some(v @ Value::Object(_)) => v.clone(),
                Some(_) => return Err(at(format!("args of step {} must be an object", k + 1))),
            };
            (def.check_args)(args).map_err(|e| at(format!("step {} `{}`: {e}", k + 1, st.tool)))?;
            if st.at.is_some_and(|x| !(x.is_finite() && x >= 0.0)) {
                return Err(at(format!("`at` of step {} must be seconds >= 0", k + 1)));
            }
        }
    }
    Ok(warnings)
}

fn lesson_storyboard(s: &mut Session, a: StoryboardArgs) -> Result<Outcome> {
    let warnings = validate_storyboard(&a)?;
    let saved_name = s.name.clone();
    let r = s.batch("lesson_storyboard", |s| build_storyboard(s, &a, warnings));
    if r.is_err() {
        s.name = saved_name;
    }
    r.map_err(|e| ToolError(format!("{e} (nothing was changed)")))
}

fn build_storyboard(s: &mut Session, a: &StoryboardArgs, warnings: Vec<String>) -> Result<Outcome> {
    const ME: &str = "lesson_storyboard";
    let title = a.title.trim().to_string();
    let pace = a.pace.unwrap_or(1.0);
    let mut created: Vec<String> = vec![];
    let append = a.append == Some(true);
    let show_titles = a.show_titles != Some(false);
    let want_card = a.title_card.unwrap_or(!append);
    let want_recap = a.recap.unwrap_or(!append);
    if !append {
        let mut args = json!({"title": title, "aspect": a.aspect.clone().unwrap_or_else(|| "16:9".into())});
        if let Some(au) = &a.audience {
            args["audience"] = json!(au);
        }
        note(&mut created, &call_nested(s, ME, "scene_new", args)?);
    }
    let pfx = fresh_prefix(s.scene());
    let t0 = if append { a.start.unwrap_or_else(|| end_of(s.scene())) } else { 0.0 };
    let (vw, vh) = viewport(s.scene());
    let u = vw.min(vh) / 720.0;

    // title card (wraps to at most two lines); visible from its first frame
    if want_card {
        let safe = r3(vw * 0.9);
        let mut size = 60.0 * u;
        while size > 30.0 * u && lemma_core::text::line_count(&title, size as f32, Some(safe as f32)) > 2 {
            size *= 0.92;
        }
        let lh = size * lemma_core::text::LINE_HEIGHT as f64;
        let card_lines = lemma_core::text::line_count(&title, size as f32, Some(safe as f32)) as f64;
        note(&mut created, &call_nested(s, ME, "text_add", json!({"text": title, "at": [r3(vw / 2.0), r3(vh * 0.48 - (card_lines - 1.0) * lh / 2.0)], "size": r3(size), "max_width": safe, "id": "card_title"}))?);
        note(
            &mut created,
            &call_nested(
                s,
                ME,
                "timeline_sequence",
                json!({"id": "card", "gap": 0.0, "start": r3(t0), "steps": [
                    // a card at t=0 is on screen from the first frame; a later one fades in
                    {"tool": "anim_fade_in", "args": {"target": "card_title", "duration": if t0 <= 0.0 { 0.0 } else { r3(0.5 / pace) }}},
                    {"tool": "anim_wait", "args": {"seconds": r3(1.4 / pace.max(1.0))}},
                    {"tool": "anim_fade_out", "args": {"target": "card_title", "duration": r3(0.5 / pace)}}
                ]}),
            )?,
        );

    }

    let mut spans: Vec<Value> = vec![];
    let region_at = [r3(vw / 2.0), r3(vh * 0.52)];
    let region_size = [r3(vw * 0.94), r3(vh * 0.69)];
    // the next beat starts while the previous one is still fading out (a small overlap, no empty frame in between)
    let mut next_start = if want_card { (end_of(s.scene()) - CARD_OVERLAP).max(0.0) } else { t0 };
    // the previous beat's own caption (text, object id), for beats that repeat it
    let mut prev_cap: Option<(String, String)> = None;
    for (i, b) in a.beats.iter().enumerate() {
        let n = i + 1;
        let fail = |e: ToolError| ToolError(format!("beat {n} (\"{}\"): {e}", short(&b.caption, 30)));
        let start = next_start;
        let heading_opt = beat_heading(b, show_titles);
        let heading = heading_opt.clone().unwrap_or_default();
        let mut mine: Vec<String> = vec![];
        let mut kept_cap: Option<(String, String)> = None;
        let steps: Vec<Value> = b.steps.iter().flatten().map(step_json).collect();
        let kind;
        if let Some(r) = &b.recipe {
            kind = format!("recipe {}", r.name.trim_start_matches("recipe_"));
            let mut args = match &r.args {
                Some(v @ Value::Object(_)) => v.clone(),
                _ => json!({}),
            };
            // physics recipes size their own world: they take no region (`at`, `size`) and no `speed`
            let physics = find_tool(&recipe_tool(&r.name)).is_some_and(|d| d.toolset == "physics_recipes");
            for (k, v) in [("id", json!(format!("{pfx}{n}"))), ("at", json!(region_at)), ("size", json!(region_size)), ("title", json!(heading)), ("start", json!(r3(start)))] {
                if physics && (k == "at" || k == "size") {
                    continue;
                }
                if args.get(k).is_none() {
                    args[k] = v;
                }
            }
            if pace != 1.0 && !physics && args.get("speed").is_none() {
                args["speed"] = json!(pace);
            }
            let o = call_nested(s, ME, &recipe_tool(&r.name), args).map_err(fail)?;
            mine.extend(o.created.iter().cloned());
            note(&mut created, &o);
            if !steps.is_empty() {
                let o = call_nested(s, ME, "timeline_sequence", json!({"steps": steps, "gap": 0.2, "id": format!("{pfx}{n}_steps")})).map_err(fail)?;
                mine.extend(o.created.iter().cloned());
                note(&mut created, &o);
            }
            // the beat's own caption closes the beat, shown while the recipe's picture is still on screen
            let o = call_nested(s, ME, "timeline_beat", json!({"caption": b.caption.trim(), "steps": [], "start": r3(end_of(s.scene())), "id": format!("{pfx}{n}_caption")})).map_err(fail)?;
            mine.extend(o.created.iter().cloned());
            note(&mut created, &o);
        } else {
            kind = if steps.is_empty() { "caption".to_string() } else { "steps".to_string() };
            // a beat has a section title that fades in with it (unless hidden)
            let tid = format!("{pfx}{n}_title");
            let mut all: Vec<Value> = vec![];
            if heading_opt.is_some() {
                // a beat that is only words has nothing else to look at: its heading becomes a large centred title
                // (a large title counts as content for the near-empty-frame lint)
                let mut targs = json!({"text": heading, "id": tid});
                if steps.is_empty() {
                    let size = 50.0 * u;
                    let safe = r3(vw * 0.9);
                    let lines = lemma_core::text::line_count(&heading, size as f32, Some(safe as f32)) as f64;
                    let lh = size * lemma_core::text::LINE_HEIGHT as f64;
                    targs["size"] = json!(r3(size));
                    targs["at"] = json!([r3(vw / 2.0), r3(vh * 0.45 - (lines - 1.0) * lh / 2.0)]);
                }
                let o = call_nested(s, ME, "text_title", targs).map_err(fail)?;
                mine.extend(o.created.iter().cloned());
                note(&mut created, &o);
                // the very first beat of a scene is on screen from t=0
                let first_frame = start <= 0.0 && n == 1;
                all.push(json!({"tool": "anim_fade_in", "args": {"target": tid, "duration": if first_frame { 0.0 } else { 0.6 }}, "at": 0.0}));
            }
            all.extend(steps);
            let o = call_nested(s, ME, "timeline_beat", json!({"caption": b.caption.trim(), "steps": all, "start": r3(start)})).map_err(fail)?;
            mine.extend(o.created.iter().cloned());
            note(&mut created, &o);
            // the same caption as the beat before: keep that one on screen through this beat, no fade out and in
            let text = b.caption.trim().to_string();
            let mine_cap = mine.iter().rev().find(|id| is_caption(s.scene(), id)).cloned();
            if let (Some((ptext, pid)), Some(cid)) = (prev_cap.clone(), mine_cap) {
                if ptext == text {
                    merge_captions(s, &pid, &cid).map_err(fail)?;
                    mine.retain(|x| *x != cid);
                    created.retain(|x| *x != cid);
                    kept_cap = Some((text, pid));
                }
            }
        }
        let end = end_of(s.scene());
        prev_cap = kept_cap.or_else(|| mine.iter().rev().find(|id| is_caption(s.scene(), id)).map(|id| (b.caption.trim().to_string(), id.clone())));
        spans.push(json!({"beat": n, "caption": b.caption.trim(), "title": heading_opt, "kind": kind, "start": r3(start), "end": r3(end)}));

        // clear the stage: fade out what this beat showed (top-level things that were revealed), starting as the caption
        // fades, so the next beat (which starts at `end`) fades in over the tail of this fade-out.
        // A group built by a recipe has no reveal of its own (its children are revealed one by one) and the
        // engine keeps an object hidden until its first action, so such a group is switched on at the beat start first.
        let scene = s.scene().clone();
        let revealed = |id: &str| arr(&scene, "timeline").iter().any(|a| action_target(a) == Some(id) && is_reveal(a));
        let top: Vec<&String> = mine
            .iter()
            .filter(|id| {
                find_object(&scene, id).is_some_and(|o| o.get("role").and_then(Value::as_str) != Some("caption") && !(kind_of(o) == "axes" && o.get("show") == Some(&json!(false))))
                    && owner_of(&scene, id).is_none()
            })
            .collect();
        let mut gone: Vec<Value> = vec![];
        for id in top {
            let is_group = find_object(&scene, id).is_some_and(|o| kind_of(o) == "group");
            if !revealed(id) {
                if !is_group {
                    continue;
                }
                note(&mut created, &call_nested(s, ME, "anim_fade_in", json!({"target": id, "start": r6(start), "duration": 0.01})).map_err(fail)?);
            }
            gone.push(json!({"tool": "anim_fade_out", "args": {"target": id, "duration": FADE_OUT}}));
        }
        if !gone.is_empty() {
            let o = call_nested(s, ME, "timeline_parallel", json!({"steps": gone, "id": if pfx == "l" { format!("out{n}") } else { format!("{pfx}out{n}") }, "start": r6((end - CAPTION_FADE).max(start))})).map_err(fail)?;
            note(&mut created, &o);
        }
        next_start = end;
    }

    if want_recap {
        // recap: items appear one by one, each readable for its reading time; the recap lasts reading time + RECAP_PAD
        let u_chars = |t: &str| t.chars().count() as f64;
        let reads: Vec<f64> = a.beats.iter().map(|b| (u_chars(b.caption.trim()) / CHARS_PER_SEC).max(1.0)).collect();
        let reading: f64 = reads.iter().sum();
        let left = vw * 0.12;
        let max_w = (vw * 0.95 - left).max(120.0);
        let items: Vec<String> = a.beats.iter().map(|b| b.caption.trim().to_string()).collect();
        let (y0, y_max) = (vh * 0.30, vh * 0.9);
        let layout = |sz: f64| -> (f64, f64) {
            let lh = sz * lemma_core::text::LINE_HEIGHT as f64;
            let spacing = sz * 1.5;
            let h: f64 = items.iter().map(|t| spacing + (lemma_core::text::line_count(&format!("• {t}"), sz as f32, Some(max_w as f32)) as f64 - 1.0) * lh).sum::<f64>() - spacing;
            (spacing, h)
        };
        let mut sz = 30.0 * u;
        while sz > 20.0 * u && y0 + layout(sz).1 > y_max {
            sz *= 0.94;
        }
        let spacing = layout(sz).0;
        note(&mut created, &call_nested(s, ME, "text_add", json!({"text": "Recap", "at": [r3(vw / 2.0), r3(vh * 0.17)], "size": r3(44.0 * u), "id": "recap_head"}))?);
        note(&mut created, &call_nested(s, ME, "text_list", json!({"items": items, "at": [r3(left), r3(y0)], "size": r3(sz), "spacing": r3(spacing), "max_width": r3(max_w), "id": "recap_list"}))?);
        let start = next_start;
        let want = reading + RECAP_PAD;
        let cap = if title.chars().count() <= 60 && (u_chars(&title) + 7.0) / CHARS_PER_SEC <= want { format!("Recap: {title}") } else { "Recap".to_string() };
        let mut steps = vec![
            json!({"tool": "anim_fade_in", "args": {"target": "recap_head", "duration": 0.6}}),
            // the list group has no reveal of its own: switch it on, then reveal the items one at a time
            json!({"tool": "anim_fade_in", "args": {"target": "recap_list", "duration": 0.01}}),
        ];
        let mut t = RECAP_FIRST;
        for (k, r) in reads.iter().enumerate() {
            steps.push(json!({"tool": "anim_fade_in", "args": {"target": format!("recap_list_i{k}"), "duration": 0.5}, "at": r3(t)}));
            t += r;
        }
        let o = call_nested(s, ME, "timeline_beat", json!({"caption": cap, "start": r3(start), "min_duration": r3(want), "steps": steps}))?;
        note(&mut created, &o);
        let beat_end = o.data["beat_end"].as_f64().unwrap_or(start + want);
        spans.push(json!({"beat": a.beats.len() + 1, "caption": cap, "kind": "recap", "start": r3(start), "end": r3(end_of(s.scene())), "reading_time": r3(reading), "duration": r3(beat_end - start)}));

    }

    // a lesson that starts at 0 never starts on an empty frame
    if t0 <= 0.0 {
        fix_blank_start(s, ME, true)?;
    }

    let summary = call_nested(s, ME, "scene_summary", json!({}))?;
    let duration = s.scene()["duration"].as_f64().unwrap_or(0.0);
    let nobj = arr(s.scene(), "objects").len();
    Ok(Outcome::new(format!(
        "lesson \"{title}\": {} beat(s){}{}, {duration:.1}s, {nobj} objects",
        a.beats.len(),
        if !want_card { "" } else { " plus title card" },
        if !want_recap { "" } else if !want_card { " plus recap" } else { " and recap" }
    ))
        .created(created)
        .warnings(warnings)
        .data(json!({
            "title": title,
            "duration": duration,
            "objects": nobj,
            "beats": spans,
            "scene": {"title": summary.data["title"], "duration": summary.data["duration"], "viewport": summary.data["viewport"], "captions": summary.data["beats"]},
        })))
}

// ---------------------------------------------------------------- lesson_autofix

enum Fix {
    Fixed(String),
    /// Nothing to do any more (an earlier fix removed the problem).
    Gone,
    Stuck(String),
}

pub const MARGIN: f64 = 6.0;

/// Rect of `ids` (union of their items) at `t`, for items at least `min_opacity` visible.
fn rect_at(cp: &Compiled, t: f64, ids: &[String], min_opacity: f32) -> Option<Rect> {
    let mut acc: Option<Rect> = None;
    for p in placed_at(cp, t).iter().filter(|p| p.opacity >= min_opacity && ids.contains(&p.id)) {
        acc = Some(acc.map_or(p.rect, |a| a.union(&p.rect)));
    }
    acc
}

fn move_obj(s: &mut Session, id: &str, dx: f64, dy: f64) -> Result<()> {
    let cur = find_object(s.scene(), id).cloned().ok_or_else(|| ToolError(format!("no object `{id}`")))?;
    let t = transform_moved(&cur, dx, dy)?;
    nested_set(s, "lesson_autofix", id, json!({"transform": t}))?;
    Ok(())
}

fn is_caption(scene: &Value, id: &str) -> bool {
    find_object(scene, id).is_some_and(|o| o.get("role").and_then(Value::as_str) == Some("caption"))
}

fn fix_caption(s: &mut Session, id: &str) -> Result<Fix> {
    let scene = s.scene().clone();
    let Some(o) = find_object(&scene, id) else { return Ok(Fix::Gone) };
    let chars = o.get("text").and_then(Value::as_str).map_or(0, |t| t.chars().count()) as f64;
    let need = (chars / CHARS_PER_SEC).max(MIN_CAPTION_SECS);
    let tl = arr(&scene, "timeline");
    let Some(start) = tl.iter().filter(|a| action_target(a) == Some(id) && is_reveal(a)).map(|a| action_span(a).0).reduce(f64::min) else { return Ok(Fix::Gone) };
    let fade = tl.iter().filter(|a| action_target(a) == Some(id) && action_kind(a) == "fade_out" && action_span(a).0 >= start).map(|a| action_span(a).0).reduce(f64::min);
    let Some(fade) = fade else { return Ok(Fix::Stuck("the caption stays until the scene ends, so lengthen the scene (scene_settings duration)".into())) };
    let missing = need - (fade - start);
    if missing <= 1e-6 {
        return Ok(Fix::Gone);
    }
    let amount = ((missing + 0.05) * 10.0).ceil() / 10.0;
    call_nested(s, "lesson_autofix", "timeline_insert_time", json!({"at": r6(fade), "amount": amount}))?;
    Ok(Fix::Fixed(format!("caption `{id}` now stays {amount:.1}s longer (needs {need:.1}s to read)")))
}

/// Move text `t` (never the axes) clear of the tick labels of axes `ax` and of other text: the smallest
/// shift, tried up, down, left, right, that stays on the canvas and is clear at every moment the text is visible.
fn fix_tick_overlap(s: &mut Session, t: &str, ax: &str) -> Result<Fix> {
    use super::lint::TICK_OVERLAP;
    let scene = s.scene().clone();
    if let Some(why) = anchored_text(&scene, t) {
        return Ok(Fix::Stuck(format!("{why} and overlaps the tick labels of `{ax}`; it stays attached, so move the object or its label by hand, or change the axes ranges")));
    }
    let Ok(typed) = check_scene(&scene) else { return Ok(Fix::Stuck("the scene is invalid".into())) };
    let (vw, vh) = viewport(&scene);
    let cp = Compiled::new(typed);
    // per sampled time: the text's box, every tick label box of any axes, every other text box
    struct Snap {
        text: Rect,
        ticks: Vec<Rect>,
        others: Vec<Rect>,
    }
    let mut snaps: Vec<Snap> = vec![];
    let mut touching = false;
    for tm in sample_times(&cp.scene) {
        let placed = placed_at(&cp, tm);
        let mine: Vec<&crate::geometry::Placed> = placed.iter().filter(|p| p.is_text && p.opacity >= 0.5 && p.id == t).collect();
        let Some(text) = mine.iter().map(|p| p.rect).reduce(|a, b| a.union(&b)) else { continue };
        let axes_like = |id: &str| find_object(&scene, id).is_some_and(|o| kind_of(o) == "axes");
        let ticks: Vec<Rect> = placed.iter().filter(|p| p.is_text && p.opacity >= 0.5 && axes_like(&p.id)).map(|p| p.rect).collect();
        let others: Vec<Rect> = placed.iter().filter(|p| p.is_text && p.opacity >= 0.5 && p.id != t && !axes_like(&p.id) && !p.id.is_empty()).map(|p| p.rect).collect();
        let own_ticks = placed.iter().filter(|p| p.is_text && p.opacity >= 0.5 && p.id == ax);
        for p in own_ticks {
            let small = p.rect.area().min(text.area());
            if small > 0.0 && p.rect.intersection_area(&text) > TICK_OVERLAP * small {
                touching = true;
            }
        }
        snaps.push(Snap { text, ticks, others });
    }
    if !touching {
        return Ok(Fix::Gone);
    }
    let clear = |dx: f64, dy: f64| -> bool {
        snaps.iter().all(|sn| {
            let r = Rect { x0: sn.text.x0 + dx, y0: sn.text.y0 + dy, x1: sn.text.x1 + dx, y1: sn.text.y1 + dy };
            r.x0 >= MARGIN && r.y0 >= MARGIN && r.x1 <= vw - MARGIN && r.y1 <= vh - MARGIN
                && sn.ticks.iter().all(|k| r.intersection_area(&Rect { x0: k.x0 - 8.0, y0: k.y0 - 8.0, x1: k.x1 + 8.0, y1: k.y1 + 8.0 }) <= 0.0)
                && sn.others.iter().all(|o| r.intersection_area(o) <= 0.15 * r.area().min(o.area()))
        })
    };
    let mut best: Option<(f64, f64, f64)> = None; // (distance, dx, dy)
    for (ux, uy) in [(0.0, -1.0), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0)] {
        for k in 1..=100 {
            let d = 3.0 * k as f64;
            if clear(ux * d, uy * d) {
                if best.is_none_or(|b| d < b.0) {
                    best = Some((d, ux * d, uy * d));
                }
                break;
            }
        }
    }
    match best {
        Some((_, dx, dy)) => match move_obj(s, t, dx, dy) {
            Ok(()) => Ok(Fix::Fixed(format!("moved `{t}` by ({dx:.0}, {dy:.0}) off the tick labels of `{ax}`"))),
            Err(e) => Ok(Fix::Stuck(e.0)),
        },
        None => Ok(Fix::Stuck(format!("no free place near `{t}` that avoids the tick labels of `{ax}`; move it by hand or shorten it"))),
    }
}

/// Why text/math `id` must never be translated: its position is derived from another object (a label attached to a
/// bar, point or vector, or text placed in the coordinates of axes).
fn anchored_text(scene: &Value, id: &str) -> Option<String> {
    let o = find_object(scene, id)?;
    if !matches!(kind_of(o), "text" | "math") {
        return None;
    }
    if let Some(t) = o.get("anchored_to").and_then(Value::as_str) {
        return Some(format!("`{id}` is a label attached to `{t}`"));
    }
    o.get("on").and_then(Value::as_str).map(|on| format!("`{id}` is placed in the coordinates of axes `{on}`"))
}

fn fix_overlap(s: &mut Session, a: &str, b: &str) -> Result<Fix> {
    let scene = s.scene().clone();
    let pinned: Vec<(String, String)> = [a, b].iter().filter_map(|i| anchored_text(&scene, i).map(|w| (i.to_string(), w))).collect();
    // an axes object is never moved: the curves drawn on it would stay behind
    if [a, b].iter().any(|i| find_object(&scene, i).is_some_and(|o| kind_of(o) == "axes")) {
        return Ok(Fix::Stuck("one of the two is an axes object, which autofix does not move; move the text instead".into()));
    }
    let Ok(typed) = check_scene(&scene) else { return Ok(Fix::Stuck("the scene is invalid".into())) };
    let (vw, vh) = viewport(&scene);
    let cp = Compiled::new(typed);
    let (ia, ib) = (vec![a.to_string()], vec![b.to_string()]);
    let mut found = None;
    for tm in sample_times(&cp.scene) {
        if let (Some(ra), Some(rb)) = (rect_at(&cp, tm, &ia, 0.5), rect_at(&cp, tm, &ib, 0.5)) {
            let small = ra.area().min(rb.area());
            if small > 0.0 && ra.intersection_area(&rb) > 0.15 * small {
                found = Some((ra, rb));
                break;
            }
        }
    }
    let Some((ra, rb)) = found else { return Ok(Fix::Gone) };
    // (id, dx, dy, resulting rect)
    let mut cands: Vec<(String, f64, f64)> = vec![];
    let ((up_id, up), (dn_id, dn)) = if ra.center()[1] <= rb.center()[1] { ((a, ra), (b, rb)) } else { ((b, rb), (a, ra)) };
    let dy = up.y1 - dn.y0 + MARGIN;
    cands.push((dn_id.to_string(), 0.0, dy));
    cands.push((up_id.to_string(), 0.0, -dy));
    let ((l_id, l), (r_id, r)) = if ra.center()[0] <= rb.center()[0] { ((a, ra), (b, rb)) } else { ((b, rb), (a, ra)) };
    let dx = l.x1 - r.x0 + MARGIN;
    cands.push((r_id.to_string(), dx, 0.0));
    cands.push((l_id.to_string(), -dx, 0.0));
    // captions stay where they are when anything else can move
    cands.sort_by_key(|(id, _, _)| is_caption(&scene, id));
    // a label attached to another object never moves: the free text it collides with does
    cands.retain(|(id, _, _)| !pinned.iter().any(|(p, _)| p == id));
    let mut why = if pinned.is_empty() {
        String::from("no free place on the canvas")
    } else {
        format!("{}; it stays attached, so move the other text, the object or its label by hand", pinned.iter().map(|(_, w)| w.as_str()).collect::<Vec<_>>().join(" and "))
    };
    for (id, dx, dy) in cands {
        let r = if id == a { ra } else { rb };
        let (x0, y0, x1, y1) = (r.x0 + dx, r.y0 + dy, r.x1 + dx, r.y1 + dy);
        if x0 < MARGIN || y0 < MARGIN || x1 > vw - MARGIN || y1 > vh - MARGIN {
            continue;
        }
        match move_obj(s, &id, dx, dy) {
            Ok(()) => return Ok(Fix::Fixed(format!("moved `{id}` by ({dx:.0}, {dy:.0}) so `{a}` and `{b}` no longer overlap"))),
            Err(e) => why = e.0,
        }
    }
    Ok(Fix::Stuck(why))
}

/// Set or shrink the `max_width` of text `id` so its lines fit between the canvas margins, keeping the alignment point.
fn wrap_text_in(s: &mut Session, id: &str, r: &Rect, vw: f64) -> Result<Option<Fix>> {
    let Some(o) = find_object(s.scene(), id).cloned() else { return Ok(None) };
    let align = o.get("align").and_then(Value::as_str).unwrap_or("left");
    let cx = (r.x0 + r.x1) / 2.0;
    let room = match align {
        "center" => 2.0 * (cx - MARGIN).min(vw - MARGIN - cx),
        "right" => r.x1 - MARGIN,
        _ => vw - MARGIN - r.x0,
    };
    let widest = r.x1 - r.x0;
    let cur = o.get("max_width").and_then(Value::as_f64).unwrap_or(f64::MAX);
    let new = (room.min(widest.max(0.0)).min(cur) * 0.98).floor();
    let size = o.get("size").and_then(Value::as_f64).unwrap_or(28.0);
    // below a few characters wide it cannot wrap usefully (leave it to moving or shrinking)
    if new < size * 3.0 || new >= cur.min(widest) - 0.5 {
        return Ok(None);
    }
    match nested_set(s, "lesson_autofix", id, json!({"max_width": new})) {
        Ok(_) => Ok(Some(Fix::Fixed(format!("text `{id}` wraps at {new:.0} units (it ran past the side of the canvas)")))),
        Err(_) => Ok(None),
    }
}

/// Why moving `ids` (a target and its descendants) with a static translate would break them, if it would: they sit in
/// the maths space of axes outside the moved set, or their geometry is an expression over variables.
fn anchored(scene: &Value, ids: &[String]) -> Option<String> {
    fn exprs(v: &Value, out: &mut bool) {
        match v {
            Value::String(t) if t.trim().parse::<f64>().is_err() => *out = true,
            Value::Array(a) => a.iter().for_each(|x| exprs(x, out)),
            _ => {}
        }
    }
    for id in ids {
        let Some(o) = find_object(scene, id) else { continue };
        let kind = kind_of(o);
        if kind == "group" || kind == "text" || kind == "math" {
            continue;
        }
        let mut driven = false;
        for f in ["points", "from", "to", "center", "at", "x", "y", "graph"] {
            if let Some(v) = o.get(f) {
                exprs(v, &mut driven);
            }
        }
        if driven {
            return Some(format!("`{id}` is a {kind} whose geometry depends on variables or other objects"));
        }
        if let Some(on) = o.get("on").and_then(Value::as_str) {
            if on != "canvas" && !ids.iter().any(|i| i == on) {
                return Some(format!("`{id}` is drawn in the coordinates of axes `{on}`"));
            }
        }
    }
    None
}

fn fix_off_canvas(s: &mut Session, id: &str) -> Result<Fix> {
    let scene = s.scene().clone();
    let Some(o) = find_object(&scene, id) else { return Ok(Fix::Gone) };
    let Ok(typed) = check_scene(&scene) else { return Ok(Fix::Stuck("the scene is invalid".into())) };
    let (vw, vh) = viewport(&scene);
    // what to move: the text itself, otherwise the whole group it belongs to
    let mut target = id.to_string();
    if kind_of(o) != "text" {
        while let Some(g) = owner_of(&scene, &target) {
            target = g;
        }
    }
    let tk = find_object(&scene, &target).map(kind_of).unwrap_or("").to_string();
    if ["axes", "graph", "derivative_graph", "tangent", "trace"].contains(&tk.as_str()) {
        return Ok(Fix::Stuck(format!("`{id}` is a {tk}: moving it alone would break its link to the axes; resize the figure instead")));
    }
    let ids = descendants(&scene, &target);
    if let Some(why) = anchored(&scene, &ids) {
        return Ok(Fix::Stuck(format!("{why}: moving it would detach it from what it follows; resize or move the figure it belongs to (axes rect or ranges), or make it smaller")));
    }
    let cp = Compiled::new(typed);
    let mut worst: Option<(f64, Rect)> = None;
    for tm in sample_times(&cp.scene) {
        if let Some(r) = rect_at(&cp, tm, &ids, 0.05) {
            let over = (-r.x0).max(r.x1 - vw).max(-r.y0).max(r.y1 - vh);
            if over > 2.0 && worst.as_ref().is_none_or(|w| over > w.0) {
                worst = Some((over, r));
            }
        }
    }
    let Some((_, r)) = worst else { return Ok(Fix::Gone) };
    // text sticking out sideways: wrap it (set or shrink `max_width`) before moving anything
    if tk == "text" && (r.x0 < MARGIN || r.x1 > vw - MARGIN) {
        if let Some(fix) = wrap_text_in(s, &target, &r, vw)? {
            return Ok(fix);
        }
    }
    if let Some(why) = anchored_text(&scene, &target) {
        return Ok(Fix::Stuck(format!("{why} and runs off the canvas; it stays attached, so move the object it labels or shorten the label")));
    }
    if r.x1 - r.x0 > vw - 2.0 * MARGIN || r.y1 - r.y0 > vh - 2.0 * MARGIN {
        return Ok(Fix::Stuck(format!("`{target}` is larger than the canvas ({:.0} x {:.0}); shorten the text or make it smaller", r.x1 - r.x0, r.y1 - r.y0)));
    }
    let dx = if r.x0 < MARGIN { MARGIN - r.x0 } else if r.x1 > vw - MARGIN { vw - MARGIN - r.x1 } else { 0.0 };
    let dy = if r.y0 < MARGIN { MARGIN - r.y0 } else if r.y1 > vh - MARGIN { vh - MARGIN - r.y1 } else { 0.0 };
    match move_obj(s, &target, dx, dy) {
        Ok(()) => Ok(Fix::Fixed(format!("moved `{target}` by ({dx:.0}, {dy:.0}) back onto the canvas"))),
        Err(e) => Ok(Fix::Stuck(e.0)),
    }
}

fn fix_tiny_text(s: &mut Session, id: &str) -> Result<Fix> {
    let (vw, vh) = viewport(s.scene());
    let min = (MIN_TEXT * vw.min(vh) / 720.0).ceil();
    let Some(o) = find_object(s.scene(), id) else { return Ok(Fix::Gone) };
    if o.get("size").and_then(Value::as_f64).unwrap_or(0.0) >= min {
        return Ok(Fix::Gone);
    }
    nested_set(s, "lesson_autofix", id, json!({"size": min}))?;
    Ok(Fix::Fixed(format!("text `{id}` raised to size {min}")))
}

/// Raise text (or the tick labels of axes) to the minimum for the scene's audience.
fn fix_audience_size(s: &mut Session, id: &str) -> Result<Fix> {
    let (vw, vh) = viewport(s.scene());
    let aud = s.scene().get("audience").and_then(Value::as_str).map(String::from);
    let min = (lemma_core::audience::sizes(aud.as_deref()).min_text as f64 * vw.min(vh) / 720.0).ceil();
    let Some(o) = find_object(s.scene(), id) else { return Ok(Fix::Gone) };
    let field = if kind_of(o) == "axes" { "tick_label_size" } else { "size" };
    if o.get(field).and_then(Value::as_f64).unwrap_or(0.0) >= min {
        return Ok(Fix::Gone);
    }
    nested_set(s, "lesson_autofix", id, json!({ field: min }))?;
    Ok(Fix::Fixed(format!("`{id}` {field} raised to {min}")))
}

/// `small_content` / `off_centre`: resize and recentre the axes everything is drawn on (what is attached to them
/// follows), or translate a free group. Anything placed on the canvas over the axes would not follow, so that is reported.
fn fix_composition(s: &mut Session, code: &str) -> Result<Fix> {
    use super::lint_layout::{is_small, off_centre_shift, runs};
    let scene = s.scene().clone();
    let Ok(typed) = check_scene(&scene) else { return Ok(Fix::Stuck("the scene is invalid".into())) };
    let (vw, vh) = viewport(&scene);
    let cp = Compiled::new(typed);
    let duration = cp.scene.duration;
    let found = if code == "small_content" { runs(&cp, &scene, duration, &|b| is_small(b, vw, vh)) } else { runs(&cp, &scene, duration, &|b| off_centre_shift(b, vw).is_some()) };
    let Some(first) = found.first() else { return Ok(Fix::Gone) };
    let (r, ids) = (first.rect, first.ids.clone());
    // the axes the content is drawn on: the axes themselves and whatever has `on`
    let axes_of = |id: &str| -> Option<String> {
        let o = find_object(&scene, id)?;
        // the hidden "canvas" frame is the page itself, not a figure that can be resized
        if kind_of(o) == "axes" { Some(id.to_string()) } else { o.get("on").and_then(Value::as_str).filter(|on| *on != "canvas").map(String::from) }
    };
    let owners: Vec<Option<String>> = ids.iter().map(|i| axes_of(i)).collect();
    let mut axes: Vec<String> = owners.iter().flatten().cloned().collect();
    axes.sort();
    axes.dedup();
    let target = [vw * 0.06, vh * 0.12, vw * 0.88, vh * 0.70];
    let tcx = target[0] + target[2] / 2.0;
    let tcy = target[1] + target[3] / 2.0;
    let (w, h) = (r.x1 - r.x0, r.y1 - r.y0);
    let (cx, cy) = ((r.x0 + r.x1) / 2.0, (r.y0 + r.y1) / 2.0);
    // the new box: scale about its centre and move the centre to the middle of the target area (small), or just move horizontally (off-centre)
    let (k, dx, dy) = if code == "small_content" {
        let k = (target[2] / w).min(target[3] / h).min(3.0);
        if k < 1.05 {
            return Ok(Fix::Stuck("the picture cannot be enlarged inside the safe area".into()));
        }
        (k, tcx - cx, tcy - cy)
    } else {
        (1.0, vw / 2.0 - cx, 0.0)
    };
    if axes.is_empty() {
        // free objects on the canvas
        if code == "small_content" {
            return Ok(Fix::Stuck("the picture is made of free shapes on the canvas: build it larger, or put it on axes or a frame so it can be resized".into()));
        }
        let mut tops: Vec<String> = vec![];
        for i in &ids {
            let mut t = i.clone();
            while let Some(g) = owner_of(&scene, &t) {
                t = g;
            }
            if !tops.contains(&t) {
                tops.push(t);
            }
        }
        let all: Vec<String> = tops.iter().flat_map(|t| descendants(&scene, t)).collect();
        if let Some(why) = anchored(&scene, &all) {
            return Ok(Fix::Stuck(format!("{why}: moving it would detach it; resize or move the figure it belongs to")));
        }
        if let Some(why) = all.iter().find_map(|i| anchored_text(&scene, i)) {
            return Ok(Fix::Stuck(format!("{why}: it stays attached, so move the axes it sits on instead")));
        }
        for t in &tops {
            if let Err(e) = move_obj(s, t, dx, dy) {
                return Ok(Fix::Stuck(e.0));
            }
        }
        return Ok(Fix::Fixed(format!("moved {} by ({dx:.0}, {dy:.0}) to centre it", tops.iter().map(|t| format!("`{t}`")).collect::<Vec<_>>().join(", "))));
    }
    // something drawn on the canvas over the picture would not follow a resize or move of the axes
    let boxes = crate::geometry::object_boxes(&scene).unwrap_or_default();
    let mut free_tops: Vec<String> = vec![];
    let grown = Rect { x0: r.x0 - 0.05 * w, y0: r.y0 - 0.05 * h, x1: r.x1 + 0.05 * w, y1: r.y1 + 0.05 * h };
    for o in arr(&scene, "objects") {
        let id = obj_id(o);
        let kind = kind_of(o);
        if kind == "group" || axes_of(id).as_ref().is_some_and(|a| axes.contains(a)) || o.get("role").and_then(Value::as_str).is_some_and(|r| r == "caption" || r == "title") {
            continue;
        }
        if boxes.get(id).is_some_and(|b| b.intersection_area(&grown) > 0.0) {
            // a free group moves along with the axes when the picture is only shifted; anything else is left to the author
            let mut top = id.to_string();
            while let Some(g) = owner_of(&scene, &top) {
                top = g;
            }
            let all = descendants(&scene, &top);
            let free = code == "off_centre" && anchored(&scene, &all).is_none() && !all.iter().any(|i| anchored_text(&scene, i).is_some());
            if !free {
                return Ok(Fix::Stuck(format!("`{id}` is drawn on the canvas over the picture and would not follow if the axes were resized or moved; move it by hand")));
            }
            if !free_tops.contains(&top) {
                free_tops.push(top);
            }
        }
    }
    // the picture's new place must be clear of everything else that stays where it is (at any time in the scene)
    let newbox = Rect { x0: tcx_of(r.x0, cx, k, dx), y0: tcx_of(r.y0, cy, k, dy), x1: tcx_of(r.x1, cx, k, dx), y1: tcx_of(r.y1, cy, k, dy) };
    let moving: Vec<String> = free_tops.iter().flat_map(|t| descendants(&scene, t)).collect();
    for o in arr(&scene, "objects") {
        let id = obj_id(o);
        if kind_of(o) == "group" || moving.iter().any(|m| m == id) || axes_of(id).as_ref().is_some_and(|a| axes.contains(a)) || o.get("role").and_then(Value::as_str).is_some_and(|r| r == "caption" || r == "title") {
            continue;
        }
        if boxes.get(id).is_some_and(|b| b.intersection_area(&newbox) > 0.0) {
            return Ok(Fix::Stuck(format!("`{id}` is placed where the picture would go; rearrange it by hand")));
        }
    }
    for t in &free_tops {
        if let Err(e) = move_obj(s, t, dx, dy) {
            return Ok(Fix::Stuck(e.0));
        }
    }
    let mut did = vec![];
    for ax in &axes {
        let Some(rect) = find_object(&scene, ax).and_then(|o| o.get("rect")).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_f64).collect::<Vec<_>>()) else { continue };
        if rect.len() != 4 {
            continue;
        }
        let nr = [tcx_of(rect[0], cx, k, dx), tcx_of(rect[1], cy, k, dy), rect[2] * k, rect[3] * k].map(r3);
        if let Err(e) = nested_set(s, "lesson_autofix", ax, json!({"rect": nr})) {
            return Ok(Fix::Stuck(e.0));
        }
        did.push(format!("`{ax}`"));
    }
    if did.is_empty() {
        return Ok(Fix::Stuck("no axes rect to change".into()));
    }
    Ok(Fix::Fixed(if code == "small_content" {
        format!("enlarged {} by {k:.2}x and centred it (everything on the axes follows)", did.join(", "))
    } else {
        format!("moved {} by {dx:.0} to centre the picture", did.join(", "))
    }))
}

/// A coordinate scaled by `k` about `c`, then shifted by `d`.
fn tcx_of(v: f64, c: f64, k: f64, d: f64) -> f64 {
    c + (v - c) * k + d
}

fn fix_never_revealed(s: &mut Session, id: &str) -> Result<Fix> {
    let scene = s.scene().clone();
    let tl = arr(&scene, "timeline");
    if tl.iter().any(|a| action_target(a) == Some(id) && is_reveal(a)) {
        return Ok(Fix::Stuck(format!("`{id}` is revealed at or after the end of the scene: move that reveal earlier (timeline_retime)")));
    }
    let first = tl.iter().filter(|a| action_target(a) == Some(id) && action_kind(a) != "fade_out").map(|a| action_span(a).0).reduce(f64::min);
    match first {
        Some(t) => {
            call_nested(s, "lesson_autofix", "anim_fade_in", json!({"target": id, "start": r6(t), "duration": 0.3}))?;
            Ok(Fix::Fixed(format!("`{id}` fades in at {t:.1}s, where the timeline first uses it")))
        }
        None => Ok(Fix::Stuck(format!("`{id}` is never shown and nothing animates it: reveal it with anim_fade_in or anim_draw at the right moment, or delete it"))),
    }
}

fn lesson_autofix(s: &mut Session, _: Empty) -> Result<Outcome> {
    s.batch("lesson_autofix", |s| {
        let mut fixed: Vec<Value> = vec![];
        let mut stuck: Vec<(String, String)> = vec![]; // (key, reason) from the last round
        let mut rounds = 0;
        let mut issues: Vec<Value>;
        loop {
            let lint = call_nested(s, "lesson_autofix", "lint_scene", json!({}))?;
            issues = lint.data["issues"].as_array().cloned().unwrap_or_default();
            if issues.is_empty() || rounds >= 8 {
                break;
            }
            rounds += 1;
            stuck.clear();
            let mut progress = false;
            for is in &issues {
                let code = is["code"].as_str().unwrap_or("");
                let ids: Vec<String> = is["ids"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                let key = format!("{code} {}", ids.join(" "));
                let r = match (code, ids.as_slice()) {
                    ("caption_too_short", [id]) => fix_caption(s, id),
                    ("text_overlap", [a, b]) => fix_overlap(s, a, b),
                    ("tick_overlap", [t, ax]) => fix_tick_overlap(s, t, ax),
                    ("off_canvas", [id]) => fix_off_canvas(s, id),
                    ("tiny_text", [id]) => fix_tiny_text(s, id),
                    ("text_too_small_for_audience", [id]) => fix_audience_size(s, id),
                    ("small_content" | "off_centre", _) => fix_composition(s, code),
                    ("never_revealed", [id]) => fix_never_revealed(s, id),
                    ("blank_start", _) => fix_blank_start(s, "lesson_autofix", false),
                    ("dead_time", _) => fix_dead_time(s, "lesson_autofix", 0.0, CHARS_PER_SEC),
                    ("undefined_region", _) => Ok(Fix::Stuck("formula undefined in range; narrow x_range or change formula".into())),
                    _ => Ok(Fix::Stuck("lesson_autofix cannot fix this kind of issue; edit the scene by hand".into())),
                };
                match r? {
                    Fix::Fixed(what) => {
                        progress = true;
                        fixed.push(json!({"code": code, "ids": ids, "what": what}));
                    }
                    Fix::Gone => {}
                    Fix::Stuck(why) => stuck.push((key, why)),
                }
            }
            if !progress {
                break;
            }
        }
        // the very first frame shows something: a first reveal that fades in from nothing at t=0 appears at once
        if let Fix::Fixed(what) = fix_blank_start(s, "lesson_autofix", true)? {
            fixed.push(json!({"code": "blank_start", "ids": Vec::<String>::new(), "what": what}));
        }
        let remaining: Vec<Value> = issues
            .iter()
            .map(|is| {
                let key = format!("{} {}", is["code"].as_str().unwrap_or(""), is["ids"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(" ")).unwrap_or_default());
                let mut v = is.clone();
                if let Some((_, why)) = stuck.iter().find(|(k, _)| *k == key) {
                    v["reason"] = json!(why);
                }
                v
            })
            .collect();
        let summary = if remaining.is_empty() { format!("fixed {} issue(s); lint is clean", fixed.len()) } else { format!("fixed {} issue(s); {} remain", fixed.len(), remaining.len()) };
        Ok(Outcome::new(summary).data(json!({"clean": remaining.is_empty(), "fixed": fixed, "remaining": remaining, "rounds": rounds})))
    })
}

// ---------------------------------------------------------------- lesson_retime

/// Pad after the reading time: the caption fades in over 0.4 s and needs a moment before it fades out.
const PAD: f64 = 0.6;

fn lesson_retime(s: &mut Session, a: RetimeArgs) -> Result<Outcome> {
    let cps = match (a.chars_per_sec, a.wpm) {
        (Some(_), Some(_)) => return Err("give chars_per_sec or wpm, not both".into()),
        (Some(c), None) if (3.0..=40.0).contains(&c) => c,
        (Some(c), None) => return Err(ToolError(format!("chars_per_sec {c} must be between 3 and 40"))),
        (None, Some(w)) if (30.0..=400.0).contains(&w) => w / 10.0,
        (None, Some(w)) => return Err(ToolError(format!("wpm {w} must be between 30 and 400"))),
        (None, None) => return Err("give chars_per_sec (e.g. 15) or wpm (e.g. 150)".into()),
    };
    let before = s.scene()["duration"].as_f64().unwrap_or(0.0);
    s.batch("lesson_retime", |s| {
        // beats: every caption with its reveal start and the start of its fade-out
        let scene = s.scene().clone();
        let tl = arr(&scene, "timeline");
        let mut beats: Vec<(f64, f64, String, f64)> = vec![]; // (start, shown, text, factor)
        for o in arr(&scene, "objects").iter().filter(|o| kind_of(o) == "text" && o.get("role").and_then(Value::as_str) == Some("caption")) {
            let id = obj_id(o);
            let Some(start) = tl.iter().filter(|x| action_target(x) == Some(id) && is_reveal(x)).map(|x| action_span(x).0).reduce(f64::min) else { continue };
            let Some(fade) = tl.iter().filter(|x| action_target(x) == Some(id) && action_kind(x) == "fade_out" && action_span(x).0 >= start).map(|x| action_span(x).0).reduce(f64::min) else { continue };
            let text = o.get("text").and_then(Value::as_str).unwrap_or("").to_string();
            let want = (text.chars().count() as f64 / cps).max(MIN_CAPTION_SECS) + PAD;
            let shown = (fade - start).max(0.1);
            beats.push((start, shown, text, (want / shown).clamp(0.5, 3.0)));
        }
        beats.sort_by(|x, y| x.0.total_cmp(&y.0));
        if beats.is_empty() {
            return Err("the scene has no captioned beats to retime (add some with timeline_beat or lesson_storyboard)".into());
        }
        // new start of each segment [beats[i].start, beats[i+1].start)
        let mut new_start = vec![beats[0].0];
        for i in 1..beats.len() {
            let prev = new_start[i - 1] + (beats[i].0 - beats[i - 1].0) * beats[i - 1].3;
            new_start.push(prev);
        }
        let list = call_nested(s, "lesson_retime", "timeline_list", json!({}))?;
        let rows = list.data["actions"].as_array().cloned().unwrap_or_default();
        let mut changed = 0;
        for row in &rows {
            let (Some(id), Some(st), Some(du)) = (row["id"].as_str(), row["start"].as_f64(), row["duration"].as_f64()) else { continue };
            let Some(i) = beats.iter().rposition(|b| b.0 <= st + 1e-9) else { continue };
            let f = beats[i].3;
            let (ns, nd) = (new_start[i] + (st - beats[i].0) * f, du * f);
            if (ns - st).abs() < 1e-4 && (nd - du).abs() < 1e-4 {
                continue;
            }
            call_nested(s, "lesson_retime", "timeline_retime", json!({"id": id, "start": r6(ns), "duration": r6(nd)}))?;
            changed += 1;
        }
        // pull the rest of the lesson up to close dead stretches the new pace left behind
        let closed = matches!(fix_dead_time(s, "lesson_retime", 0.0, cps.min(CHARS_PER_SEC))?, Fix::Fixed(_));
        let after = s.scene()["duration"].as_f64().unwrap_or(0.0);
        let list: Vec<Value> = beats.iter().map(|b| json!({"caption": short(&b.2, 50), "shown_before": r3(b.1), "shown_after": r3(b.1 * b.3), "factor": r3(b.3)})).collect();
        Ok(Outcome::new(format!("retimed {} beat(s) to {cps:.1} chars/s: {} action(s) moved, {before:.1}s to {after:.1}s", beats.len(), changed)).data(json!({"chars_per_sec": cps, "beats": list, "actions_moved": changed, "duration_before": before, "duration_after": after, "dead_time_closed": closed})))
    })
}
