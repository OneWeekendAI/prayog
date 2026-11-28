//! `check_geometry` (tier 2, toolset `check`): the builder states visual facts, the engine verifies them against the
//! computed frames (`prayog_core::motion::frame_compiled`). CAS only checks written equations; this checks what is DRAWN.
//! Facts are stored in the scene (`checks`), so `lint_scene` re-runs them after retime / autofix as `geometry_check` issues.
use super::lint::Issue;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::scene::{action_span, action_tags, arr, find_object, is_reveal, kind_of, obj_id};
use crate::session::Session;
use crate::tool;
use prayog_core::expr::Expr;
use prayog_core::{frame_compiled, Compiled, Item};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap};

/// Opacity above which something counts as visible.
pub const VISIBLE: f64 = 0.05;
/// Default angle tolerance (degrees).
pub const ANGLE_TOL: f64 = 1.0;
/// Default relative tolerance of `length_ratio`.
pub const RATIO_TOL: f64 = 0.02;

/// One stated fact. `kind` picks the assertion; the other fields are the ones that kind reads.
#[derive(Deserialize, Serialize, JsonSchema, Clone, Default, Debug)]
#[serde(deny_unknown_fields)]
pub struct Check {
    /// `on_line` | `parallel` | `at` | `in_view` | `visible_count` | `visible_during` | `color_of` | `length_ratio`.
    pub kind: String,
    /// Optional name shown in the result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// The object (a group means all its leaf objects). `length_ratio`: object A.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub object: Option<String>,
    /// Several objects (each must hold).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub objects: Option<Vec<String>>,
    /// Select every object whose id starts with this (leaf objects only, groups are skipped).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefix: Option<String>,
    /// Select the leaf objects inside this group.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// Keep only objects of this type (e.g. `point`, `segment`) in a prefix / group selection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of_type: Option<String>,
    /// Select the objects that MOVE or change shape during this beat (id or tag), e.g. the arrows a beat pulses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changing_in: Option<String>,
    /// `length_ratio`: object B (the ratio is length(object) / length(other)).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub other: Option<String>,
    /// Time(s) to check: a number, or `"end"`, `"reveal"` (end of the object's reveal), `"beat:<id>"` (end of a beat),
    /// `"beat_start:<id>"`, `"beat_mid:<id>"`; a single value or an array. Default: end of the object's reveal and the final frame.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Value>,
    /// Axes id: coordinates (`p`, `q`, `vector`, `point`, `expr`) and tolerances are then in that axes' data space; else scene px.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub space: Option<String>,
    /// Position tolerance (data units with `space`, else px; default 1% of the axes span / 1.5 px). `parallel`: degrees (default 1).
    /// `length_ratio`: relative (default 0.02).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tol: Option<f64>,
    /// `on_line`: two points of the line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub p: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub q: Option<[f64; 2]>,
    /// `on_line`: several lines `[[p, q], ...]`; on any one of them is enough.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines: Option<Vec<[[f64; 2]; 2]>>,
    /// `on_line`: the curve y = f(x) (expression in `x`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expr: Option<String>,
    /// `parallel`: the direction vector.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vector: Option<[f64; 2]>,
    /// `parallel`: also accept the opposite direction (default false).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sign_agnostic: Option<bool>,
    /// `at`: the expected position.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point: Option<[f64; 2]>,
    /// Which part is measured: `tip` (arrow head / end), `tail`, `ends` (tail and tip, default for on_line), `all` (every vertex).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    /// `in_view`: axes id whose rectangle must contain the object (default: the safe frame, 5% inside the viewport).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub within: Option<String>,
    /// Opacity above which an object counts as visible (default 0.05).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threshold: Option<f64>,
    /// `visible_count`: how many of the selected objects are visible.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n: Option<usize>,
    /// `visible_during`: a beat id or tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beat: Option<String>,
    /// `visible_during`: explicit span.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub t0: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub t1: Option<f64>,
    /// `visible_during`: seconds ignored at both ends of the span so fades do not count (default 1, at most a quarter of the span).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grace: Option<f64>,
    /// `color_of`: expected colour (hex, named, or palette role such as `good`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// `color_of`: a math object whose drawn TeX must contain the object's colour (the `\color{..}` the quantity has in the formula).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tex: Option<String>,
    /// `length_ratio`: expected length(object) / length(other).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ratio: Option<f64>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckArgs {
    /// The facts to verify (3 to 6 key visual facts per lesson is typical).
    pub checks: Vec<Check>,
    /// Keep the checks in the scene so `lint_scene` re-runs them (default true).
    pub store: Option<bool>,
    /// With `store`: replace the stored checks instead of adding to them (default false).
    pub replace: Option<bool>,
}

pub fn defs() -> Vec<ToolDef> {
    vec![tool!(
        "check_geometry",
        "check",
        2,
        "State visual facts and verify them against the frames the engine actually draws (CAS only checks written equations). `checks` is an array; each has `kind` and optional `at` time(s) (default: end of the object's reveal and the final frame). Kinds: `on_line` (arrow tip / point / segment ends lie on the line through p,q, on any of `lines`, or on y=expr; tol), `parallel` (arrow or segment direction parallel to `vector`, tol in degrees, `sign_agnostic`), `at` (object's tip / centre equals `point`), `in_view` (visible, opacity above threshold, inside the `within` axes rect or the safe frame; a point clipped off the plot fails), `visible_count` (how many selected objects are visible equals `n`), `visible_during` (visible for the whole of a `beat` or t0..t1), `color_of` (stroke / fill / text colour equals `color`, a palette role or hex; `tex` also requires that colour inside a math object's drawn TeX), `length_ratio` (length of `object` / length of `other` equals `ratio`, e.g. an unwrapped arc keeps its length). Select objects with `object`, `objects`, `prefix`, `group` (with `of_type`), or `changing_in` (the objects a beat moves or pulses). `space` = an axes id gives data coordinates. Returns pass/fail with measured values; failures are also lint issues (code `geometry_check`). With `store` (default) the checks are saved in the scene and `lint_scene` re-runs them, so call it once after `lesson_retime`.",
        CheckArgs,
        r#"{"checks": [{"kind": "on_line", "object": "ar6", "space": "ax", "p": [0, 0], "q": [1, -1]}, {"kind": "visible_count", "prefix": "dot", "n": 1000}]}"#,
        check_geometry
    )]
}

fn check_geometry(s: &mut Session, a: CheckArgs) -> Result<Outcome> {
    if a.checks.is_empty() {
        return Err(ToolError("`checks` is empty: state at least one fact".into()));
    }
    let scene = s.scene().clone();
    let typed = s.typed()?;
    let cp = Compiled::new(typed);
    let values: Vec<Value> = a.checks.iter().map(|c| serde_json::to_value(c).unwrap_or(Value::Null)).collect();
    let results = run_checks(&cp, &scene, &values);
    if a.store.unwrap_or(true) {
        let replace = a.replace.unwrap_or(false);
        s.edit(|d| {
            let list = d.scene.as_object_mut().ok_or_else(|| ToolError("scene is not an object".into()))?.entry("checks").or_insert_with(|| json!([]));
            let arrv = list.as_array_mut().ok_or_else(|| ToolError("scene `checks` is not an array".into()))?;
            if replace {
                arrv.clear();
            }
            arrv.extend(values.iter().cloned());
            Ok(())
        })?;
    }
    let failed = results.iter().filter(|r| !r.pass).count();
    let list: Vec<Value> = results.iter().map(|r| r.to_json()).collect();
    let summary = if failed == 0 { format!("{} check(s) pass", results.len()) } else { format!("{failed} of {} check(s) FAIL: {}", results.len(), results.iter().filter(|r| !r.pass).map(|r| r.message.clone()).collect::<Vec<_>>().join(" | ")) };
    Ok(Outcome::new(summary).data(json!({ "pass": failed == 0, "failed": failed, "results": list })))
}

/// Failures of the stored `checks` as lint issues.
pub fn issues(cp: &Compiled, scene: &Value) -> Vec<Issue> {
    let Some(list) = scene.get("checks").and_then(Value::as_array).filter(|l| !l.is_empty()) else { return vec![] };
    run_checks(cp, scene, list)
        .into_iter()
        .filter(|r| !r.pass)
        .map(|r| Issue { severity: "error", code: "geometry_check", ids: r.ids.clone(), message: format!("check {} ({}): {}", r.index, r.kind, r.message) })
        .collect()
}

#[derive(Debug, Clone)]
pub struct CheckResult {
    pub index: usize,
    pub kind: String,
    pub label: Option<String>,
    pub pass: bool,
    pub measured: Value,
    pub expected: Value,
    pub message: String,
    pub ids: Vec<String>,
}

impl CheckResult {
    pub fn to_json(&self) -> Value {
        json!({"index": self.index, "kind": self.kind, "label": self.label, "pass": self.pass, "measured": self.measured, "expected": self.expected, "message": self.message})
    }
}

// ------------------------------------------------------------------ geometry of one object in one frame

#[derive(Debug, Clone, Default)]
struct Geo {
    tail: [f64; 2],
    tip: [f64; 2],
    /// every vertex of every stroke / polygon, in scene px
    pts: Vec<[f64; 2]>,
    /// length along the stroke (shaft plus head), px
    length: f64,
    opacity: f64,
    colors: Vec<String>,
    has_head: bool,
}

type Frame = Vec<Item>;

struct Ctx<'a> {
    cp: &'a Compiled,
    scene: &'a Value,
    frames: std::cell::RefCell<HashMap<u64, std::rc::Rc<Frame>>>,
    palette: std::collections::BTreeMap<String, String>,
}

impl<'a> Ctx<'a> {
    fn frame(&self, t: f64) -> std::rc::Rc<Frame> {
        let key = t.to_bits();
        if let Some(f) = self.frames.borrow().get(&key) {
            return f.clone();
        }
        let f = std::rc::Rc::new(frame_compiled(self.cp, t));
        self.frames.borrow_mut().insert(key, f.clone());
        f
    }
}

fn item_id(it: &Item) -> &str {
    match it {
        Item::Path { id, .. } | Item::Circle { id, .. } | Item::Text { id, .. } | Item::Shape { id, .. } => id,
        #[allow(unreachable_patterns)]
        _ => "",
    }
}

fn p64(p: [f32; 2]) -> [f64; 2] {
    [p[0] as f64, p[1] as f64]
}

fn dist(a: [f64; 2], b: [f64; 2]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// What object `id` draws in `frame`; `None` when nothing of it is drawn above `thr`.
fn geo_of(frame: &Frame, id: &str, thr: f64) -> Option<Geo> {
    let mut g = Geo::default();
    let mut shaft: Vec<[f64; 2]> = vec![];
    let mut head: Option<[f64; 2]> = None;
    let mut any = false;
    let mut max_op = 0.0_f64;
    for it in frame.iter().filter(|it| item_id(it) == id) {
        match it {
            Item::Path { points, stroke, fill, opacity, closed, width, .. } => {
                let op = *opacity as f64;
                if op <= thr || points.is_empty() {
                    continue;
                }
                any = true;
                max_op = max_op.max(op);
                let pts: Vec<[f64; 2]> = points.iter().map(|p| p64(*p)).collect();
                // an arrow head: a filled triangle drawn with no stroke width
                if fill.is_some() && *closed && points.len() == 3 && *width <= 0.01 {
                    head = Some(pts[0]);
                    g.colors.push(fill.clone().unwrap_or_default());
                    continue;
                }
                if let Some(f) = fill {
                    g.colors.push(f.clone());
                }
                if !stroke.is_empty() && *width > 0.0 {
                    g.colors.push(stroke.clone());
                }
                g.pts.extend(pts.iter().copied());
                if shaft.is_empty() {
                    shaft = pts;
                } else {
                    shaft.extend(pts);
                }
            }
            Item::Circle { c, fill, opacity, .. } => {
                let op = *opacity as f64;
                if op <= thr {
                    continue;
                }
                any = true;
                max_op = max_op.max(op);
                g.pts.push(p64(*c));
                g.colors.push(fill.clone());
                if shaft.is_empty() {
                    shaft = vec![p64(*c)];
                }
            }
            Item::Text { pos, color, opacity, .. } => {
                let op = *opacity as f64;
                if op <= thr {
                    continue;
                }
                any = true;
                max_op = max_op.max(op);
                g.pts.push(p64(*pos));
                g.colors.push(color.clone());
                if shaft.is_empty() {
                    shaft = vec![p64(*pos)];
                }
            }
            Item::Shape { fill, opacity, d, stroke, .. } => {
                let op = *opacity as f64;
                if op <= thr {
                    continue;
                }
                any = true;
                max_op = max_op.max(op);
                match stroke {
                    Some(st) if prayog_core::display::no_fill(fill) => g.colors.push(st.color.clone()),
                    _ => g.colors.push(fill.clone()),
                }
                if let Some(b) = prayog_core::display::path_bbox(d) {
                    let c = [(b[0] as f64 + b[2] as f64) / 2.0, (b[1] as f64 + b[3] as f64) / 2.0];
                    g.pts.push(c);
                    if shaft.is_empty() {
                        shaft = vec![c];
                    }
                }
            }
            #[allow(unreachable_patterns)]
            _ => {}
        }
    }
    if !any {
        return None;
    }
    g.opacity = max_op;
    g.has_head = head.is_some();
    if let Some(&first) = shaft.first() {
        g.tail = first;
        g.tip = head.unwrap_or(*shaft.last().unwrap_or(&first));
        let mut len: f64 = shaft.windows(2).map(|w| dist(w[0], w[1])).sum();
        if let (Some(h), Some(&last)) = (head, shaft.last()) {
            len += dist(last, h);
        }
        g.length = len;
    } else if let Some(h) = head {
        g.tail = h;
        g.tip = h;
    }
    if let Some(h) = head {
        g.pts.push(h);
    }
    Some(g)
}

// ------------------------------------------------------------------ spaces and selection

#[derive(Clone, Copy)]
struct Space {
    rect: [f64; 4],
    xr: [f64; 3],
    yr: [f64; 3],
}

impl Space {
    fn to_data(self, p: [f64; 2]) -> [f64; 2] {
        [self.xr[0] + (p[0] - self.rect[0]) / self.rect[2] * (self.xr[1] - self.xr[0]), self.yr[0] + (self.rect[1] + self.rect[3] - p[1]) / self.rect[3] * (self.yr[1] - self.yr[0])]
    }
    fn span(&self) -> f64 {
        (self.xr[1] - self.xr[0]).abs().max((self.yr[1] - self.yr[0]).abs())
    }
}

fn axes_space(scene: &Value, id: &str) -> std::result::Result<Space, String> {
    let o = find_object(scene, id).filter(|o| kind_of(o) == "axes").ok_or_else(|| format!("`{id}` is not an axes object"))?;
    let rr = |k: &str| -> Option<Vec<f64>> { o.get(k)?.as_array()?.iter().map(Value::as_f64).collect() };
    let (rect, xr, yr) = (rr("rect").ok_or("axes without rect")?, rr("x_range").ok_or("axes without x_range")?, rr("y_range").ok_or("axes without y_range")?);
    if rect.len() < 4 || xr.len() < 3 || yr.len() < 3 {
        return Err(format!("axes `{id}` is malformed"));
    }
    Ok(Space { rect: [rect[0], rect[1], rect[2], rect[3]], xr: [xr[0], xr[1], xr[2]], yr: [yr[0], yr[1], yr[2]] })
}

fn leaves(scene: &Value, id: &str, out: &mut Vec<String>, depth: u32) {
    let Some(o) = find_object(scene, id) else { return };
    if kind_of(o) == "group" {
        if depth < 16 {
            for c in o.get("children").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
                leaves(scene, c, out, depth + 1);
            }
        }
    } else {
        out.push(id.to_string());
    }
}

/// The beat (an action id or tag): its first start and last end.
fn beat_span(scene: &Value, name: &str) -> Option<(f64, f64)> {
    let mut span: Option<(f64, f64)> = None;
    for a in arr(scene, "timeline") {
        if crate::scene::action_id(a) == Some(name) || action_tags(a).contains(&name) {
            let (s, e) = action_span(a);
            span = Some(span.map_or((s, e), |(x, y)| (x.min(s), y.max(e))));
        }
    }
    span
}

/// End of the object's reveal (its own, else the nearest group above it).
fn reveal_end(scene: &Value, id: &str) -> f64 {
    let mut cur = id.to_string();
    for _ in 0..16 {
        let best = arr(scene, "timeline")
            .iter()
            .filter(|a| is_reveal(a) && crate::scene::action_target(a) == Some(cur.as_str()))
            .map(action_span)
            .reduce(|a, b| if b.0 < a.0 { b } else { a });
        if let Some((_, e)) = best {
            return e;
        }
        let parent = arr(scene, "objects").iter().find(|o| kind_of(o) == "group" && o.get("children").and_then(Value::as_array).is_some_and(|c| c.iter().any(|x| x.as_str() == Some(cur.as_str()))));
        match parent {
            Some(p) => cur = obj_id(p).to_string(),
            None => break,
        }
    }
    0.0
}

fn dur(scene: &Value) -> f64 {
    scene.get("duration").and_then(Value::as_f64).unwrap_or(0.0)
}

fn time_of(scene: &Value, v: &Value, id: &str) -> std::result::Result<f64, String> {
    if let Some(n) = v.as_f64() {
        return Ok(n);
    }
    let w = v.as_str().ok_or_else(|| format!("`at` entry {v} is neither a number nor a word"))?;
    let beat = |name: &str| beat_span(scene, name).ok_or_else(|| format!("no beat or action tagged `{name}`"));
    match w {
        "end" => Ok(dur(scene)),
        "reveal" | "reveal_end" => Ok(reveal_end(scene, id)),
        _ => {
            if let Some(b) = w.strip_prefix("beat:") {
                Ok(beat(b)?.1)
            } else if let Some(b) = w.strip_prefix("beat_start:") {
                Ok(beat(b)?.0)
            } else if let Some(b) = w.strip_prefix("beat_mid:") {
                let (s, e) = beat(b)?;
                Ok((s + e) / 2.0)
            } else {
                Err(format!("unknown time `{w}` (use a number, end, reveal, beat:<id>, beat_start:<id>, beat_mid:<id>)"))
            }
        }
    }
}

/// Points an object draws that differ between two frames count as "changing".
fn signature(frame: &Frame, id: &str) -> Option<Vec<[f64; 2]>> {
    let g = geo_of(frame, id, VISIBLE)?;
    let mut v = g.pts.clone();
    v.push(g.tip);
    v.push(g.tail);
    Some(v)
}

fn select(ctx: &Ctx, c: &Check) -> std::result::Result<Vec<String>, String> {
    let scene = ctx.scene;
    let mut ids: Vec<String> = vec![];
    let mut named = false;
    let add_obj = |id: &str, ids: &mut Vec<String>| -> std::result::Result<(), String> {
        if find_object(scene, id).is_none() {
            return Err(format!("object `{id}` does not exist"));
        }
        leaves(scene, id, ids, 0);
        Ok(())
    };
    if let Some(o) = &c.object {
        add_obj(o, &mut ids)?;
        named = true;
    }
    for o in c.objects.iter().flatten() {
        add_obj(o, &mut ids)?;
        named = true;
    }
    if let Some(g) = &c.group {
        add_obj(g, &mut ids)?;
        named = true;
    }
    if let Some(p) = &c.prefix {
        for o in arr(scene, "objects").iter().filter(|o| obj_id(o).starts_with(p.as_str()) && kind_of(o) != "group") {
            ids.push(obj_id(o).to_string());
        }
        named = true;
    }
    if let Some(b) = &c.changing_in {
        let (t0, t1) = beat_span(scene, b).ok_or_else(|| format!("no beat or action tagged `{b}`"))?;
        let times: Vec<f64> = (0..=12).map(|i| t0 + (t1 - t0) * i as f64 / 12.0).collect();
        let frames: Vec<std::rc::Rc<Frame>> = times.iter().map(|&t| ctx.frame(t)).collect();
        let candidates: BTreeSet<String> = frames.iter().flat_map(|f| f.iter().map(|it| item_id(it).to_string())).filter(|i| !i.is_empty()).collect();
        for id in candidates {
            let sigs: Vec<Option<Vec<[f64; 2]>>> = frames.iter().map(|f| signature(f, &id)).collect();
            let moved = sigs.windows(2).any(|w| match (&w[0], &w[1]) {
                (Some(a), Some(b)) => a.len() != b.len() || a.iter().zip(b).any(|(p, q)| dist(*p, *q) > 0.5),
                _ => false,
            });
            if moved && find_object(scene, &id).is_some_and(|o| kind_of(o) != "group" && kind_of(o) != "axes") && !ids.contains(&id) {
                ids.push(id);
            }
        }
        named = true;
    }
    if let Some(t) = &c.of_type {
        ids.retain(|i| find_object(scene, i).is_some_and(|o| kind_of(o) == t.as_str()));
    }
    ids.dedup();
    if !named {
        return Err("select objects with `object`, `objects`, `prefix`, `group` or `changing_in`".into());
    }
    Ok(ids)
}

// ------------------------------------------------------------------ the checks

struct Out {
    /// worst violation, for the message
    pass: bool,
    measured: Value,
    note: String,
}

fn num(x: f64) -> Value {
    json!((x * 1000.0).round() / 1000.0)
}
fn pt(p: [f64; 2]) -> Value {
    json!([(p[0] * 1000.0).round() / 1000.0, (p[1] * 1000.0).round() / 1000.0])
}

fn norm_color(s: &str) -> String {
    let l = s.trim().to_lowercase();
    if l.len() == 4 && l.starts_with('#') {
        let c: Vec<char> = l.chars().collect();
        return format!("#{0}{0}{1}{1}{2}{2}", c[1], c[2], c[3]);
    }
    if l.len() == 9 && l.starts_with('#') && l.ends_with("ff") {
        return l[..7].to_string();
    }
    l
}

fn resolve(ctx: &Ctx, s: &str) -> String {
    norm_color(&prayog_core::math::resolve_colour(s, &ctx.palette))
}

fn run_checks(cp: &Compiled, scene: &Value, list: &[Value]) -> Vec<CheckResult> {
    let ctx = Ctx { cp, scene, frames: Default::default(), palette: cp.scene.palette.clone() };
    list.iter()
        .enumerate()
        .map(|(i, v)| {
            let parsed: std::result::Result<Check, _> = serde_json::from_value(v.clone());
            let fail = |kind: &str, label: Option<String>, msg: String| CheckResult { index: i, kind: kind.to_string(), label, pass: false, measured: Value::Null, expected: Value::Null, message: msg, ids: vec![] };
            match parsed {
                Err(e) => fail("?", None, format!("not a valid check: {e}")),
                Ok(c) => match run_one(&ctx, i, &c) {
                    Ok(r) => r,
                    Err(m) => fail(&c.kind, c.label.clone(), m),
                },
            }
        })
        .collect()
}

const KINDS: &[&str] = &["on_line", "parallel", "at", "in_view", "visible_count", "visible_during", "color_of", "length_ratio"];

fn run_one(ctx: &Ctx, index: usize, c: &Check) -> std::result::Result<CheckResult, String> {
    if !KINDS.contains(&c.kind.as_str()) {
        return Err(format!("unknown kind `{}` (one of: {})", c.kind, KINDS.join(", ")));
    }
    let scene = ctx.scene;
    let space = match &c.space {
        Some(a) => Some(axes_space(scene, a)?),
        None => None,
    };
    let thr = c.threshold.unwrap_or(VISIBLE);
    let to_u = |p: [f64; 2]| space.map_or(p, |s| s.to_data(p));
    let pos_tol = c.tol.unwrap_or_else(|| space.map_or(1.5, |s| s.span() * 0.01));
    let label = c.label.clone().unwrap_or_else(|| c.kind.clone());
    let mut ids = select(ctx, c).or_else(|e| if c.kind == "length_ratio" { Ok(vec![]) } else { Err(e) })?;
    if ids.is_empty() && c.kind != "visible_count" && c.kind != "length_ratio" {
        return Err("the selection matched no objects".into());
    }
    let d = dur(scene);
    let mut failures: Vec<String> = vec![];
    let mut worst: Option<Value> = None;
    let mut evaluated = 0usize;
    let expected;

    match c.kind.as_str() {
        "visible_count" => {
            let n = c.n.ok_or("visible_count needs `n`")?;
            expected = json!(n);
            let times: Vec<f64> = match &c.at {
                None => vec![d],
                Some(a) => time_list(scene, a, "")?,
            };
            for t in times {
                let fr = ctx.frame(t);
                let visible: BTreeSet<&str> = fr.iter().filter(|it| match it {
                    Item::Path { opacity, .. } | Item::Circle { opacity, .. } | Item::Text { opacity, .. } | Item::Shape { opacity, .. } => *opacity as f64 > thr,
                    #[allow(unreachable_patterns)]
                    _ => false,
                }).map(item_id).collect();
                let count = ids.iter().filter(|i| visible.contains(i.as_str())).count();
                evaluated += 1;
                worst = Some(json!(count));
                if count != n {
                    failures.push(format!("{count} of the {} selected objects are visible at {t:.2}s, expected {n}", ids.len()));
                }
            }
        }
        "visible_during" => {
            let (t0, t1) = match (&c.beat, c.t0, c.t1) {
                (Some(b), _, _) => beat_span(scene, b).ok_or_else(|| format!("no beat or action tagged `{b}`"))?,
                (None, Some(a), Some(b)) => (a, b),
                _ => return Err("visible_during needs `beat` or `t0` and `t1`".into()),
            };
            let grace = c.grace.unwrap_or(1.0).min((t1 - t0) / 4.0).max(0.0);
            let (a, b) = (t0 + grace, (t1 - grace).max(t0 + grace));
            let steps = (((b - a) / 0.1).ceil() as usize).clamp(1, 400);
            expected = json!(format!("visible {a:.2}s to {b:.2}s"));
            for id in &ids {
                let mut hidden: Option<f64> = None;
                for k in 0..=steps {
                    let t = a + (b - a) * k as f64 / steps as f64;
                    if geo_of(&ctx.frame(t), id, thr).is_none() {
                        hidden = Some(t);
                        break;
                    }
                }
                evaluated += 1;
                if let Some(t) = hidden {
                    failures.push(format!("`{id}` is not visible at {t:.2}s (needed {a:.2}s to {b:.2}s)"));
                }
            }
            worst = Some(json!(if failures.is_empty() { "visible" } else { "hidden" }));
        }
        "length_ratio" => {
            let (Some(oa), Some(ob), Some(r)) = (&c.object, &c.other, c.ratio) else { return Err("length_ratio needs `object`, `other` and `ratio`".into()) };
            for o in [oa, ob] {
                if find_object(scene, o).is_none() {
                    return Err(format!("object `{o}` does not exist"));
                }
            }
            ids = vec![oa.clone(), ob.clone()];
            expected = json!(r);
            let tol = c.tol.unwrap_or(RATIO_TOL);
            let times = match &c.at {
                Some(a) => time_list(scene, a, oa)?.into_iter().map(|t| (t, true)).collect::<Vec<_>>(),
                None => default_times(scene, oa),
            };
            let len = |g: &Geo| -> f64 { g.length };
            for (t, must) in times {
                let fr = ctx.frame(t);
                let (ga, gb) = (geo_of(&fr, oa, thr), geo_of(&fr, ob, thr));
                let (Some(ga), Some(gb)) = (ga, gb) else {
                    if must {
                        failures.push(format!("`{oa}` or `{ob}` is not visible at {t:.2}s"));
                    }
                    continue;
                };
                let (la, lb) = if let Some(s) = space {
                    let l = |g: &Geo| g.length * 0.0 + dist(s.to_data(g.tail), s.to_data(g.tip));
                    (l(&ga), l(&gb))
                } else {
                    (len(&ga), len(&gb))
                };
                evaluated += 1;
                let got = if lb > 1e-9 { la / lb } else { f64::INFINITY };
                worst = Some(num(got));
                if !got.is_finite() || (got - r).abs() > tol * r.abs().max(1e-9) {
                    failures.push(format!("length of `{oa}` / `{ob}` is {got:.3} ({la:.1} / {lb:.1}) at {t:.2}s, expected {r}"));
                }
            }
        }
        _ => {
            // geometric kinds, evaluated per object at the requested times
            let mut worst_err = -1.0_f64;
            for id in &ids {
                let times: Vec<(f64, bool)> = match &c.at {
                    Some(a) => time_list(scene, a, id)?.into_iter().map(|t| (t, true)).collect(),
                    None if c.changing_in.is_some() => {
                        let b = c.changing_in.as_deref().unwrap_or("");
                        vec![(time_of(scene, &json!(format!("beat_mid:{b}")), id)?, false)]
                    }
                    None => default_times(scene, id),
                };
                for (t, must) in times {
                    let fr = ctx.frame(t);
                    let Some(g) = geo_of(&fr, id, thr) else {
                        if must {
                            failures.push(format!("`{id}` is not drawn (hidden, faded out or clipped off its axes) at {t:.2}s"));
                        }
                        continue;
                    };
                    let o = eval_kind(ctx, c, &g, t, &to_u, pos_tol)?;
                    evaluated += 1;
                    if o.pass {
                        if worst.is_none() || worst_err < 0.0 {
                            worst = Some(o.measured.clone());
                        }
                    } else {
                        worst_err = worst_err.max(0.0);
                        worst = Some(o.measured.clone());
                        failures.push(format!("`{id}` {} at {t:.2}s", o.note));
                    }
                }
            }
            expected = expected_of(c);
        }
    }
    if evaluated == 0 && failures.is_empty() {
        failures.push("nothing to evaluate: the objects are not visible at the checked times".into());
    }
    let pass = failures.is_empty();
    let message = if pass { format!("{label}: ok") } else { format!("{label}: {}{}", failures.iter().take(4).cloned().collect::<Vec<_>>().join("; "), if failures.len() > 4 { format!("; and {} more", failures.len() - 4) } else { String::new() }) };
    let shown: Vec<String> = ids.iter().take(8).cloned().collect();
    Ok(CheckResult { index, kind: c.kind.clone(), label: c.label.clone(), pass, measured: worst.unwrap_or(Value::Null), expected, message, ids: shown })
}

fn expected_of(c: &Check) -> Value {
    match c.kind.as_str() {
        "on_line" => json!({"p": c.p, "q": c.q, "lines": c.lines, "expr": c.expr}),
        "parallel" => json!({"vector": c.vector, "sign_agnostic": c.sign_agnostic.unwrap_or(false)}),
        "at" => json!(c.point),
        "in_view" => json!(c.within.clone().unwrap_or_else(|| "safe frame".into())),
        "color_of" => json!({"color": c.color, "tex": c.tex}),
        _ => Value::Null,
    }
}

fn time_list(scene: &Value, at: &Value, id: &str) -> std::result::Result<Vec<f64>, String> {
    match at {
        Value::Array(a) => a.iter().map(|v| time_of(scene, v, id)).collect(),
        v => Ok(vec![time_of(scene, v, id)?]),
    }
}

/// Default times: the end of the object's reveal (must be visible) and the final frame (skipped when the object is gone by then).
fn default_times(scene: &Value, id: &str) -> Vec<(f64, bool)> {
    let r = reveal_end(scene, id).min(dur(scene));
    let d = dur(scene);
    if (d - r).abs() < 1e-9 { vec![(r, true)] } else { vec![(r, true), (d, false)] }
}

fn eval_kind(ctx: &Ctx, c: &Check, g: &Geo, t: f64, to_u: &dyn Fn([f64; 2]) -> [f64; 2], pos_tol: f64) -> std::result::Result<Out, String> {
    let unit = if c.space.is_some() { "" } else { " px" };
    match c.kind.as_str() {
        "on_line" => {
            let lines: Vec<[[f64; 2]; 2]> = match (&c.lines, c.p, c.q) {
                (Some(l), _, _) => l.clone(),
                (None, Some(p), Some(q)) => vec![[p, q]],
                _ => vec![],
            };
            let expr = match &c.expr {
                Some(e) => Some(Expr::parse(e).map_err(|e| format!("expr: {e}"))?),
                None => None,
            };
            if lines.is_empty() && expr.is_none() {
                return Err("on_line needs `p` and `q`, `lines`, or `expr`".into());
            }
            for l in &lines {
                if dist(l[0], l[1]) < 1e-12 {
                    return Err("on_line: `p` and `q` are the same point".into());
                }
            }
            let part = c.part.as_deref().unwrap_or("ends");
            let pts: Vec<[f64; 2]> = match part {
                "tip" => vec![g.tip],
                "tail" => vec![g.tail],
                "all" => g.pts.clone(),
                "ends" => vec![g.tail, g.tip],
                o => return Err(format!("unknown part `{o}` (tip, tail, ends, all)")),
            };
            let mut worst = 0.0_f64;
            for p in pts.iter().map(|p| to_u(*p)) {
                let mut best = f64::INFINITY;
                for l in &lines {
                    let (a, b) = (l[0], l[1]);
                    let cross = ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])).abs();
                    best = best.min(cross / dist(a, b));
                }
                if let Some(e) = &expr {
                    let f = e.eval(&[("x", p[0])]).map_err(|er| format!("expr: {er}"))?;
                    best = best.min((p[1] - f).abs());
                }
                worst = worst.max(best);
            }
            Ok(Out { pass: worst <= pos_tol, measured: num(worst), note: format!("is {worst:.3}{unit} off the line (tolerance {pos_tol:.3})") })
        }
        "parallel" => {
            let v = c.vector.ok_or("parallel needs `vector`")?;
            let (a, b) = (to_u(g.tail), to_u(g.tip));
            let dir = [b[0] - a[0], b[1] - a[1]];
            let (nd, nv) = (dist(dir, [0.0, 0.0]), dist(v, [0.0, 0.0]));
            if nd < 1e-9 || nv < 1e-12 {
                return Ok(Out { pass: false, measured: Value::Null, note: "has zero length, so no direction".into() });
            }
            let cosang = ((dir[0] * v[0] + dir[1] * v[1]) / (nd * nv)).clamp(-1.0, 1.0);
            let ang = if c.sign_agnostic.unwrap_or(false) { cosang.abs().acos().to_degrees() } else { cosang.acos().to_degrees() };
            let tol = c.tol.unwrap_or(ANGLE_TOL);
            Ok(Out { pass: ang <= tol, measured: num(ang), note: format!("points {ang:.2} deg away from the vector (tolerance {tol} deg)") })
        }
        "at" => {
            let want = c.point.ok_or("at needs `point`")?;
            let p = to_u(match c.part.as_deref() {
                Some("tail") => g.tail,
                Some("all") | Some("ends") => return Err("at: part is `tip` or `tail`".into()),
                _ => g.tip,
            });
            let e = dist(p, want);
            Ok(Out { pass: e <= pos_tol, measured: pt(p), note: format!("is at ({:.3}, {:.3}), {e:.3}{unit} from ({}, {}) (tolerance {pos_tol:.3})", p[0], p[1], want[0], want[1]) })
        }
        "in_view" => {
            let (vw, vh) = (ctx.scene.pointer("/viewport/w").and_then(Value::as_f64).unwrap_or(1280.0), ctx.scene.pointer("/viewport/h").and_then(Value::as_f64).unwrap_or(720.0));
            let rect = match c.within.as_deref().or(c.space.as_deref()) {
                Some(a) => axes_space(ctx.scene, a)?.rect,
                None => [vw * 0.05, vh * 0.05, vw * 0.9, vh * 0.9],
            };
            let tol = 1.5;
            let outside: Vec<[f64; 2]> = g.pts.iter().copied().filter(|p| p[0] < rect[0] - tol || p[0] > rect[0] + rect[2] + tol || p[1] < rect[1] - tol || p[1] > rect[1] + rect[3] + tol).collect();
            Ok(Out { pass: outside.is_empty(), measured: pt(g.tip), note: format!("is visible but {} of its points lie outside the view at ({:.0}, {:.0})", outside.len(), outside.first().map_or(0.0, |p| p[0]), outside.first().map_or(0.0, |p| p[1])) })
        }
        "color_of" => {
            let mut want: Option<String> = c.color.as_deref().map(|x| resolve(ctx, x));
            let have: Vec<String> = g.colors.iter().map(|x| norm_color(x)).collect();
            let mut ok = true;
            let mut note = String::new();
            if let Some(w) = &want {
                if !have.contains(w) {
                    ok = false;
                    note = format!("is drawn in {} but should be {w}", have.join("/"));
                }
            }
            if let Some(m) = &c.tex {
                if find_object(ctx.scene, m).is_none() {
                    return Err(format!("object `{m}` does not exist"));
                }
                let fr = ctx.frame(t);
                let fills: BTreeSet<String> = fr.iter().filter_map(|it| match it {
                    Item::Shape { id, fill, opacity, .. } if id == m && *opacity as f64 > VISIBLE => Some(norm_color(fill)),
                    _ => None,
                }).collect();
                if want.is_none() {
                    want = have.first().cloned();
                }
                if let Some(w) = &want {
                    if !fills.contains(w) {
                        ok = false;
                        note = format!("is drawn in {w} but the TeX of `{m}` uses {}", fills.iter().cloned().collect::<Vec<_>>().join(", "));
                    }
                }
            }
            if want.is_none() && c.tex.is_none() {
                return Err("color_of needs `color` and/or `tex`".into());
            }
            Ok(Out { pass: ok, measured: json!(have), note })
        }
        _ => Err("internal: unhandled kind".into()),
    }
}
