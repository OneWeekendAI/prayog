//! `lint_scene`: quality checks that need no rendering, only the core's display list.
use crate::geometry::{placed_at, sample_times};
use crate::outcome::{Outcome, Result};
use crate::registry::ToolDef;
use crate::scene::{action_kind, action_span, action_target, arr, is_reveal, kind_of, obj_id, refs_of};
use crate::session::{check_scene, Session};
use crate::tool;
use crate::tools::core::Empty;
use prayog_core::Compiled;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};

/// Smallest readable text, in scene units on a 720-unit short side.
pub const MIN_TEXT: f64 = 18.0;
/// Smallest readable icon (longest side, at 720 px of canvas height).
pub const MIN_ICON: f64 = 16.0;
/// Reading speed for captions.
pub const CHARS_PER_SEC: f64 = 15.0;
pub const MIN_CAPTION_SECS: f64 = 1.5;
/// Near-empty frame rule: sampled every `EMPTY_STEP` s from `EMPTY_FROM`; a run longer than `EMPTY_SPAN` is flagged.
pub const EMPTY_STEP: f64 = 0.5;
pub const EMPTY_FROM: f64 = 1.0;
pub const EMPTY_SPAN: f64 = 1.5;
/// Share of the smaller box that may touch an axis tick label before it is reported.
pub const TICK_OVERLAP: f64 = 0.08;
/// A title this big (scene units on a 720-unit short side) is a title card, which counts as content.
pub const LARGE_TITLE: f64 = 48.0;
/// Dead time: a stretch longer than `DEAD_SPAN` s (outside the final `END_HOLD` s) where no action runs and no caption is being read.
pub const DEAD_SPAN: f64 = 1.5;
pub const END_HOLD: f64 = 2.0;
/// `lesson_retime` and `lesson_autofix` shrink such a stretch to this long.
pub const DEAD_KEEP: f64 = 0.8;
/// A reveal that starts within this many seconds of 0 counts as "starting at once".
pub const BLANK_START: f64 = 0.04;

/// One stretch of dead time between two actions: `(from, to)` clipped to before the final hold, and the real start of the next action.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeadGap {
    pub from: f64,
    pub to: f64,
    pub next: Option<f64>,

}

/// Dead stretches longer than `DEAD_SPAN`. Busy means: an action is running (the hidden `wait_clock` tween of `anim_wait`
/// does not count: a wait is a pause), or newly shown text is within its reading time (captions: at least 1.5 s).
pub fn dead_gaps(scene: &Value) -> Vec<DeadGap> {
    dead_gaps_in(scene, true)
}

/// As `dead_gaps`; `clip_hold: false` also counts the stretch that lies inside the last `END_HOLD` s (for a scene still being built).
pub fn dead_gaps_in(scene: &Value, clip_hold: bool) -> Vec<DeadGap> {
    dead_gaps_with(scene, clip_hold, CHARS_PER_SEC)
}

/// As `dead_gaps_in`, with the reading speed (characters per second) that text is allowed to be read at.
pub fn dead_gaps_with(scene: &Value, clip_hold: bool, cps: f64) -> Vec<DeadGap> {
    let duration = scene.get("duration").and_then(Value::as_f64).unwrap_or(0.0);
    let tl = arr(scene, "timeline");
    // a short automatic tail must not turn the last actions into the "final hold": count at least 1 s after the last action
    let last_end = tl.iter().map(|a| action_span(a).1).fold(0.0, f64::max);
    let hold = if clip_hold { (duration.max(last_end + 1.0) - END_HOLD).max(0.0) } else { f64::INFINITY };
    let mut busy: Vec<(f64, f64)> = vec![];
    for a in tl {
        if action_kind(a) == "tween" && a.get("tracker").and_then(Value::as_str) == Some("wait_clock") {
            continue;
        }
        busy.push(action_span(a));
    }
    // newly shown text is being read: a caption for its reading time, other text for the time its characters take
    for o in arr(scene, "objects").iter().filter(|o| kind_of(o) == "text") {
        let id = obj_id(o);
        let read = o.get("text").and_then(Value::as_str).map_or(0, |t| t.chars().count()) as f64 / cps;
        let need = if o.get("role").and_then(Value::as_str) == Some("caption") { read.max(MIN_CAPTION_SECS).max(crate::tools::narration::need_secs(scene, id).unwrap_or(0.0)) } else { read };
        for a in tl.iter().filter(|a| action_target(a) == Some(id) && is_reveal(a)) {
            let st = action_span(a).0;
            busy.push((st, st + need));
        }
    }
    busy.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut out = vec![];
    let mut covered = 0.0_f64;
    for &(st, en) in &busy {
        if st > covered {
            let to = st.min(hold);
            if to - covered > DEAD_SPAN {
                out.push(DeadGap { from: covered, to, next: Some(st) });
            }
        }
        covered = covered.max(en);
    }
    // a scene that simply ends long after its last action is a long hold, not dead time between actions
    out
}

/// Nothing is drawn at t = 0 (only meaningful when the scene reveals something at all).
pub fn nothing_at_zero(cp: &Compiled, scene: &Value) -> bool {
    arr(scene, "timeline").iter().any(is_reveal) && !placed_at(cp, 0.0).iter().any(|p| p.opacity > 0.05 && !p.id.is_empty())
}

/// Start of the earliest reveal, if any.
pub fn first_reveal(scene: &Value) -> Option<f64> {
    arr(scene, "timeline").iter().filter(|a| is_reveal(a)).map(|a| action_span(a).0).reduce(f64::min)
}

/// A blank first frame: nothing drawn at t = 0 and nothing even starting to appear within the first frame
/// (a fade that starts at 0 is on its way in; a first reveal later than `BLANK_START` s leaves the opening empty).
pub fn blank_at_zero(cp: &Compiled, scene: &Value) -> bool {
    nothing_at_zero(cp, scene) && first_reveal(scene).is_some_and(|f| f > BLANK_START)
}

pub fn defs() -> Vec<ToolDef> {
    vec![tool!(
        "lint_scene",
        "core",
        0,
        "Quality report on the session scene: off-canvas items, overlapping text, text under ~18 units, objects never revealed, references to missing ids, captions shown shorter than their reading time (~15 chars/s, min 1.5 s), near-empty frames (more than 1.5 s, after the first second, with only axes, ticks, captions or small titles visible; a large title card counts as content), nothing visible at t=0 (`blank_start`), dead time over 1.5 s outside the last 2 s where no action runs and no caption is being read (`dead_time`), text overlapping axis tick labels, text below the minimum for the scene's `audience` (`text_too_small_for_audience`: primary 26, middle 22, secondary 20, higher and university 18; also explicit tick_label_size), a small picture (`small_content`: main visual under 30% of the safe frame for over 3 s with the rest empty) or one pushed to a side (`off_centre`: centre over 20% of the width from the middle, other side empty), graphs and parametric curves whose formula is undefined (NaN, infinite or a pole) inside the drawn range (`undefined_region`, sampled densely at several scene times), nothing at all visible for 0.2 s or more between two beats (`empty_frame`), a single character as the only thing on screen (`lone_glyph`), and text lying on a drawn graph or parametric curve (`text_over_curve`; axis tick labels and the labels of vector arrows are exempt). Objects marked `helper: true`, and graphs that a trace, point, tangent or derivative uses, are not reported as never shown.",
        Empty,
        "{}",
        lint_scene
    )]
}

pub struct Issue {
    pub severity: &'static str,
    pub code: &'static str,
    pub ids: Vec<String>,
    pub message: String,
}

fn lint_scene(s: &mut Session, _: Empty) -> Result<Outcome> {
    let scene = s.scene();
    let mut issues: Vec<Issue> = Vec::new();
    let ids: HashSet<&str> = arr(scene, "objects").iter().map(obj_id).collect();

    // references to missing ids
    for o in arr(scene, "objects") {
        for r in refs_of(o) {
            if r != "canvas" && !ids.contains(r.as_str()) {
                issues.push(Issue { severity: "error", code: "missing_ref", ids: vec![obj_id(o).into(), r.clone()], message: format!("`{}` refers to `{r}`, which does not exist", obj_id(o)) });
            }
        }
    }
    for (i, a) in arr(scene, "timeline").iter().enumerate() {
        if let Some(t) = action_target(a) {
            if !ids.contains(t) {
                issues.push(Issue { severity: "error", code: "missing_ref", ids: vec![t.into()], message: format!("timeline[{i}] ({}) targets `{t}`, which does not exist", action_kind(a)) });
            }
        }
    }

    let typed = match check_scene(scene) {
        Ok(t) => Some(t),
        Err(errs) => {
            for e in errs.into_iter().filter(|e| !e.contains("unknown object id") && !e.contains("not an axes object") && !e.contains("unknown graph id")) {
                issues.push(Issue { severity: "error", code: "invalid", ids: vec![], message: e });
            }
            None
        }
    };

    let (vw, vh) = (
        scene.pointer("/viewport/w").and_then(Value::as_f64).unwrap_or(1280.0),
        scene.pointer("/viewport/h").and_then(Value::as_f64).unwrap_or(720.0),
    );
    let duration = scene.get("duration").and_then(Value::as_f64).unwrap_or(0.0);
    let min_text = MIN_TEXT * vw.min(vh) / 720.0;

    // tiny text, and text that is readable but too small for the audience
    let audience = scene.get("audience").and_then(Value::as_str).unwrap_or(prayog_core::audience::DEFAULT_AUDIENCE);
    let aud_min = prayog_core::audience::sizes(Some(audience)).min_text as f64 * vw.min(vh) / 720.0;
    for o in arr(scene, "objects") {
        if kind_of(o) == "text" {
            let size = o.get("size").and_then(Value::as_f64).unwrap_or(0.0);
            if size < min_text {
                issues.push(Issue { severity: "warning", code: "tiny_text", ids: vec![obj_id(o).into()], message: format!("text `{}` has size {size}, below the readable minimum of {min_text:.0}", obj_id(o)) });
            } else if size < aud_min - 1e-6 {
                issues.push(Issue { severity: "warning", code: "text_too_small_for_audience", ids: vec![obj_id(o).into()], message: format!("text `{}` has size {size}, below the minimum of {aud_min:.0} for a {audience} audience", obj_id(o)) });
            }
        } else if kind_of(o) == "icon" {
            // an icon under ~16 px (at 720 px of canvas height) is a smudge; the size may be an expression over the trackers' start values
            let min_icon = MIN_ICON * vw.min(vh) / 720.0;
            let src = o.get("size").and_then(Value::as_str).unwrap_or("0");
            let vars: Vec<(&str, f64)> = scene.get("trackers").and_then(Value::as_object).map(|m| m.iter().filter_map(|(k, v)| v.as_f64().map(|x| (k.as_str(), x))).collect()).unwrap_or_default();
            let size = prayog_core::expr::Expr::parse(src).ok().and_then(|e| e.eval(&vars).ok()).unwrap_or(f64::INFINITY);
            if size < min_icon {
                issues.push(Issue { severity: "warning", code: "tiny_icon", ids: vec![obj_id(o).into()], message: format!("icon `{}` is {size:.0} units across, below the readable minimum of {min_icon:.0}", obj_id(o)) });
            }
        } else if kind_of(o) == "axes" && o.get("show") != Some(&json!(false)) {
            if let Some(size) = o.get("tick_label_size").and_then(Value::as_f64) {
                if size < aud_min - 1e-6 {
                    issues.push(Issue { severity: "warning", code: "text_too_small_for_audience", ids: vec![obj_id(o).into()], message: format!("tick labels of `{}` have size {size}, below the minimum of {aud_min:.0} for a {audience} audience", obj_id(o)) });
                }
            }
        }
    }

    // never revealed (a child counts as revealed when its group, or a group above it, is; a group when a child is)
    let revealed_own: HashSet<String> = arr(scene, "timeline")
        .iter()
        .filter(|a| is_reveal(a) && action_span(a).0 < duration)
        .filter_map(|a| action_target(a).map(String::from))
        .collect();
    let parent_of: BTreeMap<String, String> = arr(scene, "objects")
        .iter()
        .filter(|o| kind_of(o) == "group")
        .flat_map(|g| g.get("children").and_then(Value::as_array).into_iter().flatten().filter_map(|c| c.as_str()).map(|c| (c.to_string(), obj_id(g).to_string())).collect::<Vec<_>>())
        .collect();
    fn child_revealed(scene: &Value, id: &str, own: &HashSet<String>, depth: u32) -> bool {
        if own.contains(id) {
            return true;
        }
        if depth > 16 {
            return false;
        }
        crate::scene::find_object(scene, id)
            .filter(|o| kind_of(o) == "group")
            .and_then(|o| o.get("children").and_then(Value::as_array))
            .is_some_and(|c| c.iter().filter_map(|x| x.as_str()).any(|k| child_revealed(scene, k, own, depth + 1)))
    }
    let ancestor_revealed = |id: &str| {
        let (mut cur, mut hops) = (id.to_string(), 0);
        while let Some(p) = parent_of.get(&cur) {
            if revealed_own.contains(p) {
                return true;
            }
            cur = p.clone();
            hops += 1;
            if hops > 16 {
                break;
            }
        }
        false
    };
    for o in arr(scene, "objects") {
        let id = obj_id(o);
        if kind_of(o) == "axes" && o.get("show") == Some(&json!(false)) {
            continue;
        }
        if revealed_own.contains(id) || ancestor_revealed(id) || child_revealed(scene, id, &revealed_own, 0) {
            continue;
        }
        // intentional helpers: flagged, or a graph that another object is built on
        if o.get("helper").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        if matches!(kind_of(o), "graph" | "derivative_graph") && arr(scene, "objects").iter().any(|p| obj_id(p) != id && refs_of(p).iter().any(|r| r == id)) {
            continue;
        }
        let late = arr(scene, "timeline").iter().any(|a| action_target(a) == Some(id) && is_reveal(a));
        if late {
            issues.push(Issue { severity: "warning", code: "never_revealed", ids: vec![id.into()], message: format!("`{id}` is only revealed at or after the end of the scene ({duration}s)") });
        } else {
            issues.push(Issue { severity: "warning", code: "never_revealed", ids: vec![id.into()], message: format!("`{id}` is never shown: add a create or fade_in for it") });
        }
    }

    // captions shown too briefly
    for o in arr(scene, "objects") {
        if kind_of(o) == "text" && o.get("role").and_then(Value::as_str) == Some("caption") {
            let id = obj_id(o);
            let text = o.get("text").and_then(Value::as_str).unwrap_or("");
            let Some(start) = arr(scene, "timeline").iter().filter(|a| action_target(a) == Some(id) && is_reveal(a)).map(|a| action_span(a).0).reduce(f64::min) else { continue };
            let end = arr(scene, "timeline")
                .iter()
                .filter(|a| action_target(a) == Some(id) && action_kind(a) == "fade_out" && action_span(a).0 >= start)
                .map(|a| action_span(a).0)
                .reduce(f64::min)
                .unwrap_or(duration);
            let need = (text.chars().count() as f64 / CHARS_PER_SEC).max(MIN_CAPTION_SECS).max(crate::tools::narration::need_secs(scene, id).unwrap_or(0.0));
            if end - start + 1e-6 < need {
                issues.push(Issue { severity: "warning", code: "caption_too_short", ids: vec![id.into()], message: format!("caption `{id}` is shown for {:.1}s but needs {need:.1}s to read or hear ({} chars)", (end - start).max(0.0), text.chars().count()) });
            }
        }
    }

    // geometry
    if let Some(t) = typed {
        let cp = Compiled::new(t);
        let times = sample_times(&cp.scene);
        issues.extend(super::lint_undefined::undefined_regions(&cp.scene, scene, &times));
        issues.extend(super::check_geometry::issues(&cp, scene));
        issues.extend(super::lint_physics::physics_issues(&cp, scene, &times));
        let mut off: BTreeMap<String, (f64, f64, String)> = BTreeMap::new();
        let mut overlaps: BTreeMap<(String, String), f64> = BTreeMap::new();
        // (text id, axes id) -> first time a text overlaps that axes' tick labels
        let mut tick_overlaps: BTreeMap<(String, String), f64> = BTreeMap::new();
        // a set, not a scan of the scene per text pair: a 100-cell table has tens of thousands of pairs per sample
        let axes_ids: HashSet<&str> = arr(scene, "objects").iter().filter(|o| kind_of(o) == "axes").map(obj_id).collect();
        let is_axes = |id: &str| axes_ids.contains(id);
        for &tm in &times {
            let placed = placed_at(&cp, tm);
            for p in placed.iter().filter(|p| p.opacity > 0.05 && !p.id.is_empty()) {
                let r = p.rect;
                let (l, rt, tp, bt) = (-r.x0, r.x1 - vw, -r.y0, r.y1 - vh);
                let (worst, side) = [(l, "left"), (rt, "right"), (tp, "top"), (bt, "bottom")].into_iter().fold((0.0, ""), |a, b| if b.0 > a.0 { b } else { a });
                if worst > 2.0 && off.get(&p.id).is_none_or(|e| worst > e.0) {
                    off.insert(p.id.clone(), (worst, tm, side.to_string()));
                }
            }
            let texts: Vec<_> = placed.iter().filter(|p| p.is_text && p.opacity >= 0.5 && !p.id.is_empty()).collect();
            for (i, a) in texts.iter().enumerate() {
                for b in &texts[i + 1..] {
                    // floor tick labels (`..._ft_tl<k>`) are scale ticks like axis tick labels: a passing vector label may cross them
                    if a.id == b.id || a.id.contains("_ft_tl") || b.id.contains("_ft_tl") {
                        continue;
                    }
                    let small = a.rect.area().min(b.rect.area());
                    let (a_ax, b_ax) = (is_axes(&a.id), is_axes(&b.id));
                    if a_ax && b_ax {
                        continue;
                    }
                    if a_ax || b_ax {
                        // text against axis tick labels: even a light touch looks wrong
                        if small > 0.0 && a.rect.intersection_area(&b.rect) > TICK_OVERLAP * small {
                            let key = if a_ax { (b.id.clone(), a.id.clone()) } else { (a.id.clone(), b.id.clone()) };
                            tick_overlaps.entry(key).or_insert(tm);
                        }
                    } else if small > 0.0 && a.rect.intersection_area(&b.rect) > 0.15 * small {
                        let key = if a.id < b.id { (a.id.clone(), b.id.clone()) } else { (b.id.clone(), a.id.clone()) };
                        overlaps.entry(key).or_insert(tm);
                    }
                }
            }
        }
        // near-empty frames: sampled every 0.5 s from t = 1 s, only axes, ticks, captions and small titles
        // visible (or nothing). A caption is chrome (it narrates, it is not the picture); a large title is a title card.
        let u = vw.min(vh) / 720.0;
        let chrome = |id: &str| {
            crate::scene::find_object(scene, id).is_some_and(|o| {
                let role = o.get("role").and_then(Value::as_str);
                kind_of(o) == "axes"
                    || (kind_of(o) == "text" && role == Some("caption"))
                    || (kind_of(o) == "text" && role == Some("title") && o.get("size").and_then(Value::as_f64).unwrap_or(0.0) < LARGE_TITLE * u)
            })
        };
        let mut run: Vec<f64> = vec![];
        let mut spans: Vec<(f64, f64)> = vec![];
        let mut tm = EMPTY_FROM;
        while tm < duration - 1e-9 {
            let content = placed_at(&cp, tm).iter().any(|p| p.opacity > 0.05 && !p.id.is_empty() && !chrome(&p.id));
            if content {
                if run.len() as f64 * EMPTY_STEP > EMPTY_SPAN {
                    spans.push((run[0], run[run.len() - 1] + EMPTY_STEP));
                }
                run.clear();
            } else {
                run.push(tm);
            }
            tm += EMPTY_STEP;
        }
        if run.len() as f64 * EMPTY_STEP > EMPTY_SPAN {
            spans.push((run[0], run[run.len() - 1] + EMPTY_STEP));
        }
        if blank_at_zero(&cp, scene) {
            let first = first_reveal(scene).unwrap_or(0.0);
            issues.push(Issue { severity: "warning", code: "blank_start", ids: vec![], message: format!("nothing is visible at t=0: the first reveal only starts at {first:.1}s; start it at 0 s (lesson_autofix shifts everything up)") });
        }
        issues.extend(super::lint_layout::composition(&cp, scene, vw, vh, duration));
        issues.extend(super::lint_quality::quality(&cp, scene, duration));
        for (a, b) in spans {
            issues.push(Issue { severity: "warning", code: "near_empty_frame", ids: vec![], message: format!("from {a:.1}s to {:.1}s only axes, ticks, captions or titles (or nothing) are visible: add content, show a large title, or overlap the previous and next beat", b.min(duration)) });
        }
        for (id, (by, tm, side)) in off {
            issues.push(Issue { severity: "warning", code: "off_canvas", ids: vec![id.clone()], message: format!("`{id}` extends {by:.0} units past the {side} edge at t={tm:.1}s") });
        }
        for ((t, ax), tm) in tick_overlaps {
            issues.push(Issue { severity: "warning", code: "tick_overlap", ids: vec![t.clone(), ax.clone()], message: format!("text `{t}` overlaps the tick labels of axes `{ax}` at t={tm:.1}s") });
        }
        for ((a, b), tm) in overlaps {
            issues.push(Issue { severity: "warning", code: "text_overlap", ids: vec![a.clone(), b.clone()], message: format!("text of `{a}` and `{b}` overlap at t={tm:.1}s") });
        }
    }

    for g in dead_gaps(scene) {
        issues.push(Issue { severity: "warning", code: "dead_time", ids: vec![], message: format!("dead time from {:.1}s to {:.1}s ({:.1}s): no action runs and no caption is being read; pull the next action earlier or fill the gap (lesson_retime / lesson_autofix close it)", g.from, g.to, g.to - g.from) });
    }
    let errors = issues.iter().filter(|i| i.severity == "error").count();
    let warns = issues.len() - errors;
    let summary = if issues.is_empty() { "lint clean".to_string() } else { format!("{} issue(s): {errors} error(s), {warns} warning(s)", issues.len()) };
    let list: Vec<Value> = issues.iter().map(|i| json!({"severity": i.severity, "code": i.code, "ids": i.ids, "message": i.message})).collect();
    Ok(Outcome::new(summary).data(json!({ "clean": issues.is_empty(), "errors": errors, "warnings": warns, "issues": list })))
}
