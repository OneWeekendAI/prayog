//! Tier 1 animation: one timeline action (or one transform variable plus its tween) per tool.
//! Motion on ANY object works by giving it a `transform` bound to fresh variables and tweening them;
//! an object's existing transform variables are reused, so a second move continues where the first ended.
use super::build::{as_num, n};
use crate::geometry::object_boxes;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::scene::{require_object, action_kind, action_span, action_target, arr, find_object, find_object_mut, fresh_action_id, kind_of};
use crate::session::{check_scene, Doc, Session};
use crate::tool;
use crate::types::{check_id, resolve_space, Color, Coord, Point, Space, Time};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Map, Value};

/// smooth (default, eased) or linear.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, serde::Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum EaseArg {
    Smooth,
    Linear,
}
impl EaseArg {
    fn name(self) -> &'static str {
        match self {
            EaseArg::Smooth => "smooth",
            EaseArg::Linear => "linear",
        }
    }
}

/// Declares an args struct that starts with the shared timing fields (id, start, duration, ease).
macro_rules! anim_args {
    ($(#[$m:meta])* $name:ident { $($body:tt)* }) => {
        $(#[$m])*
        #[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
        #[serde(deny_unknown_fields)]
        pub struct $name {
            /// Wanted action id (letters, digits, `_`); generated (`draw_sin`, `move_pt` ...) when absent.
            pub id: Option<String>,
            /// When it starts: seconds, "after:<id>" (an action, beat or object id), "with:<id>" or "end" (default: after everything so far).
            pub start: Option<$crate::types::Time>,
            /// Seconds (each tool has its own default).
            pub duration: Option<f64>,
            /// smooth (default) or linear.
            pub ease: Option<$crate::tools::anim::EaseArg>,
            $($body)*
        }
        impl $name {
            pub fn timing(&self, d: &$crate::session::Doc, default_duration: f64) -> $crate::outcome::Result<$crate::tools::anim::Tm> {
                $crate::tools::anim::timing(d, &self.id, &self.start, self.duration, self.ease, default_duration)
            }
        }
    };
}
pub(crate) use anim_args;

/// Resolved timing of one action.
#[derive(Debug, Clone)]
pub struct Tm {
    pub id: Option<String>,
    pub start: f64,
    pub duration: f64,
    pub ease: &'static str,
}
impl Tm {
    pub fn end(&self) -> f64 {
        self.start + self.duration
    }
}

pub fn r3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}
pub fn r6(v: f64) -> f64 {
    let v = (v * 1e6).round() / 1e6;
    if v == 0.0 { 0.0 } else { v }
}

pub fn timing(d: &Doc, id: &Option<String>, start: &Option<Time>, duration: Option<f64>, ease: Option<EaseArg>, default_duration: f64) -> Result<Tm> {
    if let Some(i) = id {
        check_id(i)?;
        if fresh_action_id(&d.scene, i) != *i {
            return Err(ToolError(format!("action id `{i}` is already used (see timeline_list)")));
        }
    }
    let start = match start {
        Some(t) => t.resolve(&d.scene)?,
        None => Time::Ref("end".into()).resolve(&d.scene)?,
    };
    let duration = duration.unwrap_or(default_duration);
    if !(duration.is_finite() && duration >= 0.0) {
        return Err(ToolError(format!("duration {duration} must be a number of seconds >= 0")));
    }
    Ok(Tm { id: id.clone(), start: r3(start), duration: r3(duration), ease: ease.map_or("smooth", EaseArg::name) })
}

/// Append one action. `fields` holds the action kind and its target/tracker fields.
pub fn push_action(d: &mut Doc, tm: &Tm, base: &str, fields: Value, tag: Option<&str>) -> String {
    let id = tm.id.clone().unwrap_or_else(|| fresh_action_id(&d.scene, base));
    let mut m = Map::new();
    m.insert("id".into(), json!(id));
    if let Value::Object(f) = fields {
        m.extend(f);
    }
    m.insert("start".into(), json!(tm.start));
    m.insert("duration".into(), json!(tm.duration));
    m.insert("ease".into(), json!(tm.ease));
    if let Some(t) = tag {
        m.insert("tags".into(), json!([t]));
    }
    d.timeline_mut().push(Value::Object(m));
    id
}

fn safe(id: &str) -> String {
    id.replace('.', "_")
}

pub fn must_obj(d: &Doc, id: &str) -> Result<()> {
    require_object(&d.scene, id).map(|_| ())
}

fn finish(summary: String, aid: String, target: Option<&str>, tm: &Tm, created: Vec<String>, warns: Vec<String>) -> Outcome {
    let mut ids = vec![aid.clone()];
    ids.extend(created);
    let mut o = Outcome::new(summary).created(ids).warnings(warns).data(json!({"action": aid, "start": tm.start, "end": r3(tm.end())}));
    if let Some(t) = target {
        o = o.changed(vec![t.to_string()]);
    }
    o
}

/// Tag every action from index `from` on (used by sequences, beats ...). Metadata only.
pub fn tag_actions_from(s: &mut Session, from: usize, tag: &str) -> Result<()> {
    s.edit(|d| {
        for a in d.timeline_mut().iter_mut().skip(from) {
            if let Some(m) = a.as_object_mut() {
                let mut tags: Vec<Value> = m.get("tags").and_then(Value::as_array).cloned().unwrap_or_default();
                if !tags.iter().any(|t| t.as_str() == Some(tag)) {
                    tags.push(json!(tag));
                }
                m.insert("tags".into(), Value::Array(tags));
            }
        }
        Ok(())
    })
}

// ---------------------------------------------------------------- variables and transforms

/// Value of tracker `var` at time `t`, after the tweens already on the timeline.
pub fn var_at(scene: &Value, var: &str, t: f64) -> f64 {
    if let Ok(ts) = check_scene(scene) {
        if let Some((_, v)) = prayog_core::motion::tracker_values(&ts, t).into_iter().find(|(k, _)| k == var) {
            return v;
        }
    }
    scene.pointer(&format!("/trackers/{var}")).and_then(Value::as_f64).unwrap_or(0.0)
}

pub fn var_init(scene: &Value, var: &str) -> f64 {
    scene.pointer(&format!("/trackers/{var}")).and_then(Value::as_f64).unwrap_or(0.0)
}

fn fresh_var(d: &Doc, base: &str) -> String {
    let used = |c: &str| d.scene.pointer(&format!("/trackers/{c}")).is_some();
    if !used(base) {
        return base.to_string();
    }
    (2..).map(|k| format!("{base}{k}")).find(|c| !used(c)).unwrap_or_default()
}

/// The variables behind `transform.<what>` of `id` (translate: 2, rotate and scale: 1). Existing
/// variables are reused; plain numbers become the starting value of fresh ones. Returns (names, created).
fn transform_vars(d: &mut Doc, id: &str, what: &str) -> Result<(Vec<String>, Vec<String>)> {
    let o = require_object(&d.scene, id)?;
    let cur = o.get("transform").and_then(|t| t.get(what)).cloned();
    let (prefixes, default): (Vec<&str>, f64) = match what {
        "translate" => (vec!["mx", "my"], 0.0),
        "rotate" => (vec!["rot"], 0.0),
        _ => (vec!["sc"], 1.0),
    };
    let items: Vec<Option<Value>> = match (&cur, what) {
        (Some(Value::Array(a)), "translate") if a.len() == 2 => a.iter().cloned().map(Some).collect(),
        (Some(v), "rotate" | "scale") if !v.is_array() => vec![Some(v.clone())],
        (None, _) => vec![None; prefixes.len()],
        (Some(v), _) => return Err(ToolError(format!("`{id}` has an unusual transform.{what} ({v}); fix it with object_set first"))),
    };
    let (mut names, mut created) = (vec![], vec![]);
    for (item, pre) in items.into_iter().zip(prefixes) {
        let name = match item {
            None => None,
            Some(Value::String(s)) if d.scene.pointer(&format!("/trackers/{}", s.trim())).is_some() => Some(s.trim().to_string()),
            Some(Value::String(s)) => match as_num(&s) {
                Some(v) => {
                    let nm = fresh_var(d, &format!("{pre}_{}", safe(id)));
                    d.trackers_mut().insert(nm.clone(), json!(v));
                    created.push(nm.clone());
                    Some(nm)
                }
                None => return Err(ToolError(format!("`{id}` has transform.{what} = `{s}`, an expression that is not one variable; animate it with anim_tween_var or reset it with object_set"))),
            },
            Some(Value::Number(x)) => {
                let nm = fresh_var(d, &format!("{pre}_{}", safe(id)));
                d.trackers_mut().insert(nm.clone(), json!(x.as_f64().unwrap_or(default)));
                created.push(nm.clone());
                Some(nm)
            }
            Some(v) => return Err(ToolError(format!("unexpected transform.{what} value {v} on `{id}`"))),
        };
        let nm = match name {
            Some(nm) => nm,
            None => {
                let nm = fresh_var(d, &format!("{pre}_{}", safe(id)));
                d.trackers_mut().insert(nm.clone(), json!(default));
                created.push(nm.clone());
                nm
            }
        };
        names.push(nm);
    }
    let o = find_object_mut(&mut d.scene, id).and_then(Value::as_object_mut).ok_or("object vanished")?;
    if !o.get("transform").is_some_and(Value::is_object) {
        o.insert("transform".into(), json!({}));
    }
    let tf = o.get_mut("transform").and_then(Value::as_object_mut).ok_or("transform vanished")?;
    tf.insert(what.into(), if what == "translate" { json!(names) } else { json!(names[0]) });
    Ok((names, created))
}

fn plain(c: &Coord, what: &str) -> Result<f64> {
    match c {
        Coord::Num(v) if v.is_finite() => Ok(*v),
        Coord::Expr(s) => as_num(s).ok_or_else(|| ToolError(format!("{what} needs plain numbers, not the expression `{s}` (animate a variable with anim_tween_var instead)"))),
        _ => Err(ToolError(format!("{what}: not a finite number"))),
    }
}

/// A point in `space` to scene px (y down).
pub fn to_px(d: &Doc, space: Option<&str>, p: &Point, what: &str) -> Result<[f64; 2]> {
    let (x, y) = (plain(&p[0], what)?, plain(&p[1], what)?);
    Ok(match resolve_space(&d.scene, space)? {
        Space::Canvas => [x, y],
        Space::Axes(id) => {
            let (sx, sy, rect) = axes_map(d, &id)?;
            [rect[0] + (x - sx[0]) / (sx[1] - sx[0]) * rect[2], rect[1] + rect[3] - (y - sy[0]) / (sy[1] - sy[0]) * rect[3]]
        }
    })
}

/// A displacement in `space` units to scene px.
fn delta_px(d: &Doc, space: Option<&str>, p: &Point) -> Result<[f64; 2]> {
    let (x, y) = (plain(&p[0], "by")?, plain(&p[1], "by")?);
    Ok(match resolve_space(&d.scene, space)? {
        Space::Canvas => [x, y],
        Space::Axes(id) => {
            let (sx, sy, rect) = axes_map(d, &id)?;
            [x / (sx[1] - sx[0]) * rect[2], -y / (sy[1] - sy[0]) * rect[3]]
        }
    })
}

#[allow(clippy::type_complexity)]
fn axes_map(d: &Doc, id: &str) -> Result<([f64; 2], [f64; 2], [f64; 4])> {
    let o = find_object(&d.scene, id).ok_or_else(|| ToolError(format!("unknown space `{id}`")))?;
    let g = |k: &str, i: usize| o.get(k).and_then(Value::as_array).and_then(|a| a.get(i)).and_then(Value::as_f64).unwrap_or(0.0);
    Ok(([g("x_range", 0), g("x_range", 1)], [g("y_range", 0), g("y_range", 1)], [g("rect", 0), g("rect", 1), g("rect", 2), g("rect", 3)]))
}

fn later_tween_warning(scene: &Value, var: &str, start: f64) -> Option<String> {
    arr(scene, "timeline")
        .iter()
        .any(|a| action_kind(a) == "tween" && a.get("tracker").and_then(Value::as_str) == Some(var) && action_span(a).0 > start)
        .then(|| format!("`{var}` already has a tween that starts later; its `from` value was set for the old order, so check the motion with timeline_list"))
}

fn tween(d: &mut Doc, tm: &Tm, base: &str, var: &str, from: f64, to: f64, tag: Option<&str>) -> String {
    push_action(d, tm, base, json!({"action": "tween", "tracker": var, "from": r6(from), "to": r6(to)}), tag)
}

// ---------------------------------------------------------------- args

anim_args!(
    /// Draw / reveal one object.
    TargetArgs {
        /// The object to animate.
        target: String,
    }
);
anim_args!(
    /// Write text or math in.
    WriteArgs {
        /// The text or math object (or text_equation group) to write.
        target: String,
        /// How a math object appears: "auto" (default) writes short TeX glyph by glyph and wide TeX in overlapping fading chunks of whole terms (never a lone delimiter or glyph), "term" reveals whole terms, fractions and words one after another, "glyph" one glyph at a time, "fade" fades the terms in one after another.
        mode: Option<String>,
    }
);
anim_args!(
    TweenVarArgs {
        /// The variable to animate (var_add).
        var: String,
        /// Final value.
        to: f64,
        /// Start value (default: the variable's value when the tween starts).
        from: Option<f64>,
    }
);
anim_args!(
    /// Fade an object to a partial opacity (it stays visible, dimmed).
    OpacityArgs {
        /// The object to dim (or brighten).
        target: String,
        /// Final opacity, 0 to 1 (for example 0.3 for a dimmed reference copy).
        to: f64,
        /// Start opacity (default: its current opacity).
        from: Option<f64>,
    }
);
anim_args!(
    MoveArgs {
        target: String,
        /// Move the object's centre to this point (plain numbers) in `space`.
        to: Option<Point>,
        /// Or move it by this much, in `space` units.
        by: Option<Point>,
        /// "canvas" (default; y points down) or an axes id (y points up).
        space: Option<String>,
    }
);
anim_args!(
    RotateArgs {
        target: String,
        /// Degrees, counter-clockwise on screen, added to the current rotation.
        angle: f64,
        /// Centre of rotation (plain numbers, in `space`); default the object's centre.
        about: Option<Point>,
        space: Option<String>,
    }
);
anim_args!(
    ScaleArgs {
        target: String,
        /// Multiplies the current size (2 doubles it, 0.5 halves it); > 0.
        factor: f64,
        /// Fixed point (plain numbers, in `space`); default the object's centre.
        about: Option<Point>,
        space: Option<String>,
    }
);
anim_args!(
    RecolorArgs {
        target: String,
        /// New colour: palette role or hex.
        to: Color,
        /// Start colour (default: the colour it has when the recolor starts).
        from: Option<Color>,
        /// Only for a `math` target: recolour just these parts (`\id{name}{...}` labels or numeric node ids) and everything inside them. An unknown label is an error that lists the available ones.
        parts: Option<Vec<String>>,
        /// Recolour a part of the 2.5D style instead of the fill: border, shadow or highlight. Pass `from` when the current colour is relative (from a preset).
        prop: Option<String>,
    }
);
anim_args!(
    StyleAnimArgs {
        target: String,
        /// Which style value: shadow.dx, shadow.dy, shadow.blur, shadow.opacity, extrude.depth, extrude.angle, extrude.side_shade, corner_radius, border.width, highlight.opacity, highlight.width, gradient.angle. A group animates its children that have no style of their own.
        prop: String,
        to: f64,
        /// Start value (default: the value it has now, presets included).
        from: Option<f64>,
    }
);
anim_args!(
    MorphMathArgs {
        /// The math object that morphs. It keeps its id: afterwards it shows the new TeX (or the placement of `to`), so later actions on it (fade out, recolor, another morph) follow on.
        target: String,
        /// New TeX for `target`, same placement (give this or `to`). Mark parts with `\\id{name}{...}` on both sides to pin what moves where.
        to_tex: Option<String>,
        /// Alternatively an existing math object whose TeX and placement `target` morphs into (leave it hidden: it needs no reveal).
        to: Option<String>,
        /// auto (default) or arc: a piece whose straight way would cross another detours above the formula (rightwards on a low lane, leftwards on a higher one); line: always straight.
        path: Option<String>,
        /// Forced matches `{source: target}`: each an `\\id` label or a TeX fragment present in that formula (e.g. {"3": "3", "+": "-"}). Applied before automatic matching.
        map: Option<std::collections::BTreeMap<String, String>>,
        /// Staged (default true): leftovers of the old formula fade out first, matched pieces then travel (arcs rise well clear of the formula), new pieces fade in last. false: everything at once.
        stage: Option<bool>,
    }
);
anim_args!(
    WaitArgs {
        /// Seconds to hold (default 1). Anything started with "end" or "after:<id>" waits for it.
        seconds: Option<f64>,
    }
);

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!("anim_draw", "anim", 1, "Draw an object in: strokes trace along their length, text types out, math appears glyph by glyph in reading order, points and fills fade in. A group of text parts (text_equation, text_list) is typed part by part, left to right, so every frame shows a clean prefix. Default 1 s, starts after everything so far.", TargetArgs, r#"{"target":"sin","duration":2}"#, anim_draw),
        tool!("anim_fade_in", "anim", 1, "Fade an object in (default 0.6 s).", TargetArgs, r#"{"target":"title","duration":0.8}"#, anim_fade_in),
        tool!("anim_fade_out", "anim", 1, "Fade an object out (default 0.6 s). It can be revealed again later.", TargetArgs, r#"{"target":"title"}"#, anim_fade_out),
        tool!("anim_opacity", "anim", 1, "Fade an object to a partial opacity (0 to 1) and keep it there: a dimmed 'ghost' instead of a full fade-out. Uses a hidden variable multiplied into the object's opacity; combine with anim_fade_in to reveal first.", OpacityArgs, r#"{"target":"square","to":0.3,"duration":0.6}"#, anim_opacity),
        tool!("anim_write", "anim", 1, "Write text with a typewriter reveal (duration defaults to about 25 chars/s). A math object is written term by term (`mode` \"auto\" default, or \"term\": whole fractions, scripts, words and symbols appear in reading order, so no frame shows half a glyph; \"glyph\" is the old glyph-by-glyph reveal, \"fade\" fades the terms in one after another); about 12 glyphs/s. A text_equation group of lines is written line by line.", WriteArgs, r#"{"target":"txt1"}"#, anim_write),
        tool!("anim_tween_var", "anim", 1, "Animate a variable to a value. Anything built on the variable (points, tangents, live text) follows.", TweenVarArgs, r#"{"var":"t","from":-6,"to":6,"duration":6,"ease":"linear"}"#, anim_tween_var),
        tool!("anim_move", "anim", 1, "Move any object to a point or by an offset. Uses a transform bound to hidden variables; a second move continues from where the first ended.", MoveArgs, r#"{"target":"sq1","by":[200,0]}"#, anim_move),
        tool!("anim_rotate", "anim", 1, "Rotate any object by an angle in degrees (counter-clockwise), about its centre or a point.", RotateArgs, r#"{"target":"tri","angle":90}"#, anim_rotate),
        tool!("anim_scale", "anim", 1, "Scale any object by a factor, about its centre or a point.", ScaleArgs, r#"{"target":"circ","factor":1.5}"#, anim_scale),
        tool!("anim_style", "anim", 1, "Animate one numeric 2.5D style value (shadow offset/blur/strength, extrude depth/angle, corner radius, border width ...) of an object. Works on objects without a style (the look is created). To animate a style colour use anim_recolor with `prop`.", StyleAnimArgs, r#"{"target":"sq1","prop":"extrude.depth","from":0,"to":24,"duration":1}"#, anim_style),
        tool!("anim_recolor", "anim", 1, "Change an object's colour smoothly (palette role or hex). With `parts` on a math object only those labelled parts change.", RecolorArgs, r#"{"target":"sq1","to":"warn"}"#, anim_recolor),
        tool!("anim_morph_math", "anim", 1, "Equation morph for algebra steps: a math object turns into new TeX (`to_tex`) or into another math object (`to`). Pieces are matched by `\\id{name}{...}` tags present on both sides, then identical sub-expressions (largest first, in reading order), then identical glyphs by nearest position; matched pieces glide and resize (default: a piece whose straight way would cross another detours over the top, staged so leavers fade first and newcomers fade in last; path \"line\" forces straight paths), unmatched ones fade out or in; `map` forces matches. Default 1.2 s. Example: x+3=7 to x=7-3 with path arc.", MorphMathArgs, r#"{"target":"eq1","to_tex":"x=7-3","path":"arc"}"#, anim_morph_math),
        tool!("anim_wait", "anim", 1, "Hold still for some seconds; later steps started with \"end\" or \"after:<id>\" wait for it.", WaitArgs, r#"{"seconds":1.5}"#, anim_wait),
    ]
}

// ---------------------------------------------------------------- reveal tools

fn reveal(s: &mut Session, a: TargetArgs, kind: &str, default_dur: f64, verb: &str) -> Result<Outcome> {
    reveal_mode(s, a, kind, default_dur, verb, None)
}

fn reveal_mode(s: &mut Session, a: TargetArgs, kind: &str, default_dur: f64, verb: &str, mode: Option<&str>) -> Result<Outcome> {
    let aid = s.edit(|d| {
        must_obj(d, &a.target)?;
        let tm = {
            let tgt = find_object(&d.scene, &a.target);
            let dur = if kind == "create" && tgt.is_some_and(|o| kind_of(o) == "text") && a.duration.is_none() {
                default_dur.max(0.6)
            } else if kind == "create" && tgt.is_some_and(|o| kind_of(o) == "math") {
                (math_glyphs(tgt.unwrap_or(&Value::Null)) / MATH_GLYPHS_PER_S).clamp(default_dur, 5.0)
            } else {
                default_dur
            };
            a.timing(d, dur)?
        };
        let base = format!("{}_{}", match kind { "create" => "draw", "fade_in" => "fadein", _ => "fadeout" }, safe(&a.target));
        // a group of text parts (text_equation, text_list) is typed part by part, left to right: if every part were
        // typed at once, a frame halfway through would show a prefix of each part (garbled)
        if kind == "create" {
            if let Some(kids) = text_parts(&d.scene, &a.target) {
                let tm = if a.duration.is_none() && kids.iter().any(|(k, _)| find_object(&d.scene, k).is_some_and(|o| kind_of(o) == "math")) {
                    Tm { duration: r6((kids.iter().map(|(_, n)| n).sum::<f64>() / MATH_GLYPHS_PER_S).clamp(default_dur, 8.0)), ..tm }
                } else {
                    tm
                };
                let id = push_action(d, &Tm { duration: 0.01, ..tm.clone() }, &base, json!({"action": "fade_in", "target": a.target}), None);
                let total: f64 = kids.iter().map(|(_, n)| *n).sum();
                let mut at = tm.start;
                for (kid, n) in &kids {
                    let dur = tm.duration * n / total;
                    let part = Tm { id: None, start: r6(at), duration: r6(dur), ease: "linear" };
                    let mut act = json!({"action": "create", "target": kid});
                    if find_object(&d.scene, kid).is_some_and(|o| kind_of(o) == "math") {
                        if let Some(m) = mode {
                            act["mode"] = json!(m);
                        }
                    }
                    push_action(d, &part, &format!("draw_{}", safe(kid)), act, None);
                    at += dur;
                }
                return Ok((id, tm));
            }
        }
        let mut act = json!({"action": kind, "target": a.target});
        if let (Some(m), "create", true) = (mode, kind, find_object(&d.scene, &a.target).is_some_and(|o| kind_of(o) == "math")) {
            act["mode"] = json!(m);
        }
        let id = push_action(d, &tm, &base, act, None);
        Ok((id, tm))
    })?;
    Ok(finish(format!("{verb} `{}` at {}s for {}s", a.target, aid.1.start, aid.1.duration), aid.0, Some(&a.target), &aid.1, vec![], vec![]))
}

const MATH_GLYPHS_PER_S: f64 = 12.0;

/// Number of glyph/rule shapes a math object draws (1 when the TeX does not typeset).
fn math_glyphs(o: &Value) -> f64 {
    let tex = o.get("tex").and_then(Value::as_str).unwrap_or("");
    let display = o.get("display").and_then(Value::as_bool).unwrap_or(true);
    prayog_core::math::layout(tex, display).map_or(1.0, |l| l.shapes.len().max(1) as f64)
}

/// The children (id, weight) of group `id` when it holds only text or math objects that have no reveal of their own.
/// The weight is the character count (text) or the glyph count (math).
fn text_parts(scene: &Value, id: &str) -> Option<Vec<(String, f64)>> {
    let g = find_object(scene, id).filter(|o| kind_of(o) == "group")?;
    let kids: Vec<String> = g.get("children")?.as_array()?.iter().filter_map(|c| c.as_str().map(String::from)).collect();
    if kids.is_empty() {
        return None;
    }
    let tl = arr(scene, "timeline");
    let mut out = vec![];
    for k in kids {
        let o = find_object(scene, &k).filter(|o| matches!(kind_of(o), "text" | "math"))?;
        if tl.iter().any(|a| action_target(a) == Some(k.as_str())) {
            return None;
        }
        let w = if kind_of(o) == "math" { math_glyphs(o) } else { (o.get("text").and_then(Value::as_str).map_or(1, |t| t.chars().count()).max(1)) as f64 };
        out.push((k, w));
    }
    Some(out)
}

fn anim_draw(s: &mut Session, a: TargetArgs) -> Result<Outcome> {
    reveal(s, a, "create", 1.0, "draw")
}
fn anim_fade_in(s: &mut Session, a: TargetArgs) -> Result<Outcome> {
    reveal(s, a, "fade_in", 0.6, "fade in")
}
fn anim_fade_out(s: &mut Session, a: TargetArgs) -> Result<Outcome> {
    reveal(s, a, "fade_out", 0.6, "fade out")
}

fn anim_opacity(s: &mut Session, a: OpacityArgs) -> Result<Outcome> {
    if !(a.to.is_finite() && (0.0..=1.0).contains(&a.to)) || a.from.is_some_and(|f| !(f.is_finite() && (0.0..=1.0).contains(&f))) {
        return Err("to and from must be numbers between 0 and 1".into());
    }
    let (aid, tm, created) = s.edit(|d| {
        must_obj(d, &a.target)?;
        let tm = a.timing(d, 0.6)?;
        // the object's opacity becomes `op_<id>` (or `(old)*op_<id>`), a variable that starts at 1
        let old = find_object(&d.scene, &a.target).and_then(|o| o.get("opacity")).and_then(Value::as_str).map(|x| x.trim().to_string());
        let existing = old.as_deref().filter(|v| d.scene.pointer(&format!("/trackers/{v}")).is_some() && v.starts_with("op_")).map(String::from);
        let (var, created) = match existing {
            Some(v) => (v, vec![]),
            None => {
                let nm = fresh_var(d, &format!("op_{}", safe(&a.target)));
                d.trackers_mut().insert(nm.clone(), json!(1.0));
                let expr = match old.as_deref() {
                    None | Some("1") => nm.clone(),
                    Some(o) => format!("({o})*{nm}"),
                };
                find_object_mut(&mut d.scene, &a.target).and_then(Value::as_object_mut).ok_or("object vanished")?.insert("opacity".into(), json!(expr));
                (nm.clone(), vec![nm])
            }
        };
        let from = a.from.unwrap_or_else(|| var_at(&d.scene, &var, tm.start));
        let id = tween(d, &tm, &format!("opacity_{}", safe(&a.target)), &var, from, a.to, None);
        Ok((id, tm, created))
    })?;
    Ok(finish(format!("fade `{}` to opacity {} at {}s for {}s", a.target, a.to, tm.start, tm.duration), aid, Some(&a.target), &tm, created, vec![]))
}

fn anim_write(s: &mut Session, w: WriteArgs) -> Result<Outcome> {
    let mode = match w.mode.as_deref() {
        None | Some("auto") => "auto",
        Some("term") => "term",
        Some("glyph") => "glyph",
        Some("fade") => "fade",
        Some(o) => return Err(ToolError(format!("mode `{o}` is not one of \"auto\", \"term\", \"glyph\", \"fade\""))),
    };
    let a = TargetArgs { target: w.target, start: w.start, duration: w.duration, ease: w.ease, id: w.id };
    let kind = s.edit(|d| {
        must_obj(d, &a.target)?;
        Ok(find_object(&d.scene, &a.target).map(|o| kind_of(o).to_string()).unwrap_or_default())
    })?;
    if kind == "math" {
        // glyph by glyph in reading order: the engine's reveal fraction shows the first shapes
        return reveal_mode(s, a, "create", 1.0, "write", Some(mode));
    }
    if kind == "group" {
        if let Some(kids) = text_parts(s.scene(), &a.target) {
            let chars: f64 = kids.iter().map(|(_, n)| n).sum();
            let math = kids.iter().any(|(id, _)| find_object(s.scene(), id).is_some_and(|o| kind_of(o) == "math"));
            let mut a = a;
            if a.duration.is_none() && !math {
                a.duration = Some((chars / 25.0).max(0.6));
            }
            return reveal_mode(s, a, "create", 1.0, "write", Some(mode));
        }
    }
    let (aid, tm) = s.edit(|d| {
        let o = find_object(&d.scene, &a.target).ok_or("vanished")?;
        if kind_of(o) != "text" {
            return Err(ToolError(format!("anim_write needs a text object or a math object (or a group of them), but `{}` is a {} (use anim_draw)", a.target, kind_of(o))));
        }
        let chars = o.get("text").and_then(Value::as_str).map_or(0, |t| t.chars().count()) as f64;
        let tm = a.timing(d, (chars / 25.0).max(0.6))?;
        let id = push_action(d, &tm, &format!("write_{}", safe(&a.target)), json!({"action": "create", "target": a.target}), None);
        Ok((id, tm))
    })?;
    Ok(finish(format!("write `{}` at {}s for {}s", a.target, tm.start, tm.duration), aid, Some(&a.target), &tm, vec![], vec![]))
}

// ---------------------------------------------------------------- variables and transforms

fn anim_tween_var(s: &mut Session, a: TweenVarArgs) -> Result<Outcome> {
    if !a.to.is_finite() || a.from.is_some_and(|f| !f.is_finite()) {
        return Err("from and to must be finite numbers".into());
    }
    let (aid, tm, warn) = s.edit(|d| {
        if d.scene.pointer(&format!("/trackers/{}", a.var)).is_none() {
            let have = crate::scene::var_names(&d.scene);
            return Err(ToolError(format!("no variable `{}` (have: {}; add one with var_add)", a.var, if have.is_empty() { "none".into() } else { have.join(", ") })));
        }
        let tm = a.timing(d, 1.0)?;
        let from = a.from.unwrap_or_else(|| var_at(&d.scene, &a.var, tm.start));
        let warn = later_tween_warning(&d.scene, &a.var, tm.start);
        let id = tween(d, &tm, &format!("tween_{}", a.var), &a.var, from, a.to, None);
        Ok((id, tm, warn))
    })?;
    Ok(finish(format!("tween `{}` to {} at {}s for {}s", a.var, a.to, tm.start, tm.duration), aid, None, &tm, vec![], warn.into_iter().collect()).changed(vec![a.var]))
}

fn anim_move(s: &mut Session, a: MoveArgs) -> Result<Outcome> {
    if a.to.is_some() == a.by.is_some() {
        return Err("give exactly one of `to` (where the centre goes) or `by` (how far to move)".into());
    }
    let (ids, tm, created, warns) = s.edit(|d| {
        must_obj(d, &a.target)?;
        let tm = a.timing(d, 0.8)?;
        let (vs, created) = transform_vars(d, &a.target, "translate")?;
        let cur = [var_at(&d.scene, &vs[0], tm.start), var_at(&d.scene, &vs[1], tm.start)];
        let delta = match (&a.by, &a.to) {
            (Some(by), _) => delta_px(d, a.space.as_deref(), by)?,
            (_, Some(to)) => {
                let target = to_px(d, a.space.as_deref(), to, "to")?;
                let boxes = object_boxes(&d.scene)?;
                let c = boxes.get(&a.target).ok_or_else(|| ToolError(format!("`{}` draws nothing, so it has no position (use `by`)", a.target)))?.center();
                let now = [c[0] + cur[0] - var_init(&d.scene, &vs[0]), c[1] + cur[1] - var_init(&d.scene, &vs[1])];
                [target[0] - now[0], target[1] - now[1]]
            }
            _ => unreachable!(),
        };
        let base = a.id.clone().unwrap_or_else(|| fresh_action_id(&d.scene, &format!("move_{}", safe(&a.target))));
        let mut ids = vec![];
        let mut warns = vec![];
        for (i, suffix) in ["x", "y"].iter().enumerate() {
            if delta[i].abs() > 1e-9 {
                let t2 = Tm { id: Some(format!("{base}_{suffix}")), ..tm.clone() };
                warns.extend(later_tween_warning(&d.scene, &vs[i], tm.start));
                ids.push(tween(d, &t2, "", &vs[i], cur[i], cur[i] + delta[i], Some(&base)));
            }
        }
        if ids.is_empty() {
            warns.push(format!("`{}` is already there; nothing was added", a.target));
        }
        Ok((ids.into_iter().map(|_| base.clone()).take(1).collect::<Vec<_>>(), tm, created, warns))
    })?;
    let aid = ids.first().cloned().unwrap_or_default();
    let mut o = finish(format!("move `{}` at {}s for {}s", a.target, tm.start, tm.duration), aid, Some(&a.target), &tm, created, warns);
    o.created.retain(|c| !c.is_empty());
    Ok(o)
}

fn about_origin(d: &mut Doc, target: &str, about: &Option<Point>, space: &Option<String>) -> Result<()> {
    if let Some(p) = about {
        let px = to_px(d, space.as_deref(), p, "about")?;
        let o = find_object_mut(&mut d.scene, target).and_then(Value::as_object_mut).ok_or("object vanished")?;
        o.get_mut("transform").and_then(Value::as_object_mut).ok_or("transform missing")?.insert("origin".into(), json!([n(px[0]), n(px[1])]));
    }
    Ok(())
}

fn anim_rotate(s: &mut Session, a: RotateArgs) -> Result<Outcome> {
    if !a.angle.is_finite() {
        return Err("angle must be a finite number of degrees".into());
    }
    let (aid, tm, created, warn) = s.edit(|d| {
        must_obj(d, &a.target)?;
        let tm = a.timing(d, 0.8)?;
        let (vs, created) = transform_vars(d, &a.target, "rotate")?;
        about_origin(d, &a.target, &a.about, &a.space)?;
        let cur = var_at(&d.scene, &vs[0], tm.start);
        let warn = later_tween_warning(&d.scene, &vs[0], tm.start);
        let id = tween(d, &tm, &format!("rotate_{}", safe(&a.target)), &vs[0], cur, cur + a.angle.to_radians(), None);
        Ok((id, tm, created, warn))
    })?;
    Ok(finish(format!("rotate `{}` by {} degrees at {}s", a.target, a.angle, tm.start), aid, Some(&a.target), &tm, created, warn.into_iter().collect()))
}

fn anim_scale(s: &mut Session, a: ScaleArgs) -> Result<Outcome> {
    if !(a.factor.is_finite() && a.factor > 0.0) {
        return Err(ToolError(format!("factor {} must be a number > 0", a.factor)));
    }
    let (aid, tm, created, warn) = s.edit(|d| {
        must_obj(d, &a.target)?;
        let tm = a.timing(d, 0.6)?;
        let (vs, created) = transform_vars(d, &a.target, "scale")?;
        about_origin(d, &a.target, &a.about, &a.space)?;
        let cur = var_at(&d.scene, &vs[0], tm.start);
        let warn = later_tween_warning(&d.scene, &vs[0], tm.start);
        let id = tween(d, &tm, &format!("scale_{}", safe(&a.target)), &vs[0], cur, cur * a.factor, None);
        Ok((id, tm, created, warn))
    })?;
    Ok(finish(format!("scale `{}` by {} at {}s", a.target, a.factor, tm.start), aid, Some(&a.target), &tm, created, warn.into_iter().collect()))
}

/// The colour `id` shows at `t`: the latest recolor before `t`, else its own colour (first coloured child for a group).
pub fn current_color(scene: &Value, id: &str, t: f64, depth: u32) -> String {
    let latest = arr(scene, "timeline")
        .iter()
        .filter(|a| action_kind(a) == "recolor" && a.get("target").and_then(Value::as_str) == Some(id) && !has_parts(a) && action_span(a).0 <= t + 1e-9)
        .max_by(|x, y| action_span(x).0.partial_cmp(&action_span(y).0).unwrap_or(std::cmp::Ordering::Equal));
    if let Some(c) = latest.and_then(|a| a.get("to")).and_then(Value::as_str) {
        return c.to_string();
    }
    let Some(o) = find_object(scene, id) else { return "#e8eaed".into() };
    if let Some(c) = o.get("color").and_then(Value::as_str) {
        return c.to_string();
    }
    if depth < 8 && kind_of(o) == "group" {
        for k in o.get("children").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
            let c = current_color(scene, k, t, depth + 1);
            if c != "#e8eaed" {
                return c;
            }
        }
    }
    "#e8eaed".into()
}

fn has_parts(a: &Value) -> bool {
    a.get("parts").and_then(Value::as_array).is_some_and(|p| !p.is_empty())
}

/// `parts` of a math `target` must all exist; the error lists the available labels.
pub fn check_parts(scene: &Value, target: &str, parts: &[String]) -> Result<()> {
    let o = require_object(scene, target)?;
    if kind_of(o) != "math" {
        let hint = if kind_of(o) == "group" { " (for a text_equation of tex lines target one line, e.g. `<id>.l0`)" } else { "" };
        return Err(ToolError(format!("`parts` needs a math object, but `{target}` is a {}{hint}", kind_of(o))));
    }
    if parts.is_empty() {
        return Err("`parts` is empty: list labels like [\"num\"] or leave it out".into());
    }
    let tex = o.get("tex").and_then(Value::as_str).unwrap_or("");
    let display = o.get("display").and_then(Value::as_bool).unwrap_or(true);
    let lay = prayog_core::math::layout(tex, display).map_err(|e| ToolError(format!("`{target}` has bad tex: {e}")))?;
    for p in parts {
        if !prayog_core::math::has_part(&lay, p) {
            let l = prayog_core::math::labels(&lay);
            return Err(ToolError(format!(
                "no part `{p}` in `{target}`; available labels: {}",
                if l.is_empty() { "none (mark parts with \\id{name}{...} in the tex)".to_string() } else { l.join(", ") }
            )));
        }
    }
    Ok(())
}

/// The colour a part of a math object has at time `t`: the latest earlier recolor of that part, else its
/// `node_colors` entry, else the object's colour.
pub fn part_color(scene: &Value, target: &str, part: &str, t: f64) -> String {
    let latest = arr(scene, "timeline")
        .iter()
        .filter(|a| action_kind(a) == "recolor" && a.get("target").and_then(Value::as_str) == Some(target) && action_span(a).0 <= t + 1e-9)
        .filter(|a| a.get("parts").and_then(Value::as_array).is_some_and(|p| p.iter().any(|x| x.as_str() == Some(part))))
        .max_by(|x, y| action_span(x).0.partial_cmp(&action_span(y).0).unwrap_or(std::cmp::Ordering::Equal));
    if let Some(c) = latest.and_then(|a| a.get("to")).and_then(Value::as_str) {
        return c.to_string();
    }
    if let Some(c) = find_object(scene, target).and_then(|o| o.pointer(&format!("/node_colors/{part}"))).and_then(Value::as_str) {
        return c.to_string();
    }
    current_color(scene, target, t, 0)
}

fn style_spec_of(d: &Doc, id: &str) -> prayog_core::style::StyleSpec {
    find_object(&d.scene, id).and_then(|o| o.get("style")).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default()
}

fn anim_style(s: &mut Session, a: StyleAnimArgs) -> Result<Outcome> {
    if !prayog_core::style::NUM_PROPS.contains(&a.prop.as_str()) {
        return Err(crate::look::bad_key("style value", &a.prop, &prayog_core::style::NUM_PROPS));
    }
    if !a.to.is_finite() || a.from.is_some_and(|f| !f.is_finite()) {
        return Err(ToolError("from and to must be finite numbers".into()));
    }
    let (aid, tm, from) = s.edit(|d| {
        must_obj(d, &a.target)?;
        let tm = a.timing(d, 1.0)?;
        let from = a.from.unwrap_or_else(|| r3(prayog_core::style::num_value(&style_spec_of(d, &a.target), &a.prop) as f64));
        let id = push_action(d, &tm, &format!("style_{}", safe(&a.target)), json!({"action": "style_tween", "target": a.target, "prop": a.prop, "from": from, "to": a.to}), None);
        Ok((id, tm, from))
    })?;
    Ok(finish(format!("animate `{}` {} from {from} to {} at {}s", a.target, a.prop, a.to, tm.start), aid, Some(&a.target), &tm, vec![], vec![]))
}

fn anim_recolor(s: &mut Session, a: RecolorArgs) -> Result<Outcome> {
    let pal = s.palette().clone();
    let to = a.to.resolve(&pal)?;
    let from_arg = a.from.as_ref().map(|c| c.resolve(&pal)).transpose()?;
    if let Some(prop) = &a.prop {
        if !prayog_core::style::COLOR_PROPS.contains(&prop.as_str()) {
            return Err(crate::look::bad_key("style colour", prop, &prayog_core::style::COLOR_PROPS));
        }
        if a.parts.is_some() {
            return Err(ToolError("`prop` and `parts` cannot be combined".into()));
        }
        let (aid, tm) = s.edit(|d| {
            must_obj(d, &a.target)?;
            let tm = a.timing(d, 0.5)?;
            let cur = style_spec_of(d, &a.target);
            let cur = prayog_core::style::expand(&cur);
            let own = match prop.as_str() {
                "border" => cur.border.and_then(|b| b.color),
                "shadow" => cur.shadow.and_then(|b| b.color),
                _ => cur.highlight.and_then(|b| b.color),
            };
            let from = from_arg.clone().or(own.filter(|c| prayog_core::ir::parse_hex_color(c).is_some())).ok_or_else(|| {
                ToolError(format!("`{}` has no explicit {prop} colour to start from (it comes from a preset or the fill); pass `from`", a.target))
            })?;
            let id = push_action(d, &tm, &format!("recolor_{}_{prop}", safe(&a.target)), json!({"action": "recolor", "target": a.target, "from": expand_hex(&from), "to": expand_hex(&to), "prop": prop}), None);
            Ok((id, tm))
        })?;
        return Ok(finish(format!("recolor `{}` {prop} to {} at {}s", a.target, to, tm.start), aid, Some(&a.target), &tm, vec![], vec![]));
    }
    let (aid, tm) = s.edit(|d| {
        must_obj(d, &a.target)?;
        let tm = a.timing(d, 0.5)?;
        let to6 = expand_hex(&to);
        if let Some(parts) = &a.parts {
            check_parts(&d.scene, &a.target, parts)?;
            // parts may start from different colours: one action per distinct start colour
            let mut groups: Vec<(String, Vec<String>)> = vec![];
            for p in parts {
                let from = from_arg.clone().unwrap_or_else(|| part_color(&d.scene, &a.target, p, tm.start));
                if prayog_core::ir::parse_hex_color(&from).is_none() {
                    return Err(ToolError(format!("start colour `{from}` is not a hex colour; pass `from`")));
                }
                let from = expand_hex(&from);
                match groups.iter_mut().find(|g| g.0 == from) {
                    Some(g) => g.1.push(p.clone()),
                    None => groups.push((from, vec![p.clone()])),
                }
            }
            let mut first = None;
            for (i, (from, ps)) in groups.into_iter().enumerate() {
                let t = if i == 0 { tm.clone() } else { Tm { id: None, ..tm.clone() } };
                let id = push_action(d, &t, &format!("recolor_{}", safe(&a.target)), json!({"action": "recolor", "target": a.target, "from": from, "to": to6, "parts": ps}), None);
                first.get_or_insert(id);
            }
            return Ok((first.unwrap_or_default(), tm));
        }
        let from = from_arg.clone().unwrap_or_else(|| current_color(&d.scene, &a.target, tm.start, 0));
        if prayog_core::ir::parse_hex_color(&from).is_none() {
            return Err(ToolError(format!("start colour `{from}` is not a hex colour; pass `from`")));
        }
        let from6 = expand_hex(&from);
        let id = push_action(d, &tm, &format!("recolor_{}", safe(&a.target)), json!({"action": "recolor", "target": a.target, "from": from6, "to": to6}), None);
        Ok((id, tm))
    })?;
    Ok(finish(format!("recolor `{}` to {} at {}s", a.target, to, tm.start), aid, Some(&a.target), &tm, vec![], vec![]))
}

fn anim_morph_math(s: &mut Session, a: MorphMathArgs) -> Result<Outcome> {
    if a.to_tex.is_some() == a.to.is_some() {
        return Err(ToolError("give exactly one of `to_tex` (new TeX for the same object) and `to` (another math object to morph into)".into()));
    }
    if let Some(p) = &a.path {
        if !matches!(p.as_str(), "line" | "arc") {
            return Err(ToolError(format!("path `{p}` must be line or arc")));
        }
    }
    let mut warns = vec![];
    let (aid, tm) = s.edit(|d| {
        let obj = require_object(&d.scene, &a.target)?;
        if kind_of(obj) != "math" {
            return Err(ToolError(format!("`{}` is a {} object; anim_morph_math needs a math object (text_math)", a.target, kind_of(obj))));
        }
        let cur = obj.get("tex").and_then(Value::as_str).unwrap_or("").to_string();
        if let Some(b) = &a.to {
            let bo = require_object(&d.scene, b)?;
            if kind_of(bo) != "math" || *b == a.target {
                return Err(ToolError(format!("`to` must be another math object, `{b}` is not")));
            }
        }
        if a.to_tex.as_deref() == Some(cur.as_str()) {
            warns.push("to_tex equals the current TeX: nothing moves".to_string());
        }
        let tm = a.timing(d, 1.2)?;
        let mut f = json!({"action": "morph", "target": a.target});
        if let Some(t) = &a.to_tex {
            f["to_tex"] = json!(t);
        }
        if let Some(b) = &a.to {
            f["to"] = json!(b);
        }
        if let Some(p) = &a.path {
            f["path"] = json!(p);
        }
        if let Some(m) = &a.map {
            f["map"] = json!(m);
        }
        if let Some(st) = a.stage {
            f["stage"] = json!(st);
        }
        let id = push_action(d, &tm, &format!("morph_{}", safe(&a.target)), f, None);
        Ok((id, tm))
    })?;
    Ok(finish(format!("morph `{}` at {}s for {}s", a.target, tm.start, tm.duration), aid, Some(&a.target), &tm, vec![], warns))
}

/// `#rrggbbaa` to `#rrggbb` (the engine's recolor takes opaque colours).
fn expand_hex(c: &str) -> String {
    if c.len() == 9 { c[..7].to_string() } else { c.to_string() }
}

fn anim_wait(s: &mut Session, a: WaitArgs) -> Result<Outcome> {
    let secs = a.seconds.unwrap_or(1.0);
    if !(secs.is_finite() && secs > 0.0) {
        return Err(ToolError(format!("seconds {secs} must be > 0")));
    }
    let a = WaitArgs { duration: a.duration.or(Some(secs)), ..a };
    let (aid, tm, created) = s.edit(|d| {
        let tm = a.timing(d, secs)?;
        let mut created = vec![];
        if d.scene.pointer("/trackers/wait_clock").is_none() {
            d.trackers_mut().insert("wait_clock".into(), json!(0));
            created.push("wait_clock".to_string());
        }
        let id = push_action(d, &tm, "wait", json!({"action": "tween", "tracker": "wait_clock", "from": 0, "to": 0}), None);
        Ok((id, tm, created))
    })?;
    Ok(finish(format!("wait {}s from {}s", tm.duration, tm.start), aid, None, &tm, created, vec![]))
}

// ---------------------------------------------------------------- helpers for composites

/// Collects what nested tool calls created and changed, and the time span they cover.
#[derive(Debug, Default)]
pub struct Acc {
    pub created: Vec<String>,
    pub changed: Vec<String>,
    pub warns: Vec<String>,
    pub start: Option<f64>,
    pub end: Option<f64>,
}
impl Acc {
    pub fn add(&mut self, o: &Outcome) {
        for c in &o.created {
            if !self.created.contains(c) {
                self.created.push(c.clone());
            }
        }
        for c in &o.changed {
            if !self.changed.contains(c) && !self.created.contains(c) {
                self.changed.push(c.clone());
            }
        }
        self.warns.extend(o.warnings.iter().cloned());
        if let Some(st) = o.data.get("start").and_then(Value::as_f64) {
            self.start = Some(self.start.map_or(st, |x| x.min(st)));
        }
        if let Some(e) = o.data.get("end").and_then(Value::as_f64) {
            self.end = Some(self.end.map_or(e, |x| x.max(e)));
        }
    }
    pub fn outcome(self, summary: String, tag: &str) -> Outcome {
        let (st, en) = (self.start.unwrap_or(0.0), self.end.unwrap_or(0.0));
        Outcome::new(summary).created(self.created).changed(self.changed).warnings(self.warns).data(json!({"action": tag, "start": r3(st), "end": r3(en)}))
    }
}

/// The tag/id a composite gives its actions: the caller's `id`, else a fresh `<base>`.
pub fn composite_tag(scene: &Value, id: &Option<String>, base: &str) -> Result<String> {
    match id {
        Some(i) => {
            check_id(i)?;
            if fresh_action_id(scene, i) != *i {
                return Err(ToolError(format!("action id `{i}` is already used (see timeline_list)")));
            }
            Ok(i.clone())
        }
        None => Ok(fresh_action_id(scene, base)),
    }
}

pub fn safe_id(id: &str) -> String {
    safe(id)
}
