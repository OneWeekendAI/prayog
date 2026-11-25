//! Tier 2 animation, built ONLY by calling tier-1 tools through the registry:
//! `anim_pulse`, `anim_highlight`, `anim_morph`, `anim_trace_path`, `anim_count`.
use super::anim::{anim_args, EaseArg, composite_tag, current_color, safe_id, tag_actions_from, Acc};
use super::build::{as_num, n};
use crate::geometry::object_boxes;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::{call_nested, ToolDef};
use crate::scene::{find_object, fresh_id, kind_of, subst_ident};
use crate::session::Session;
use crate::tool;
use crate::types::{Color, Point, Time};
use lemma_core::expr::Expr;
use serde_json::{json, Value};

anim_args!(
    /// Scale up and back.
    PulseArgs {
        /// The object to emphasise.
        target: String,
        /// How big it gets (default 1.25).
        factor: Option<f64>,
    }
);
anim_args!(
    HighlightArgs {
        target: String,
        /// box (default: a rectangle flashes around it) | underline | color (it flashes the highlight colour).
        style: Option<String>,
        /// Highlight colour: palette role or hex (default accent).
        color: Option<Color>,
        /// Math objects only: highlight just these parts (`\\id{name}{...}` labels or numeric node ids, with everything inside them) by flashing their colour (style `color`, the default here), then restoring it. Unknown labels are an error listing the available ones.
        parts: Option<Vec<String>>,
    }
);
anim_args!(
    MorphArgs {
        /// Polygon that changes shape (on the same axes as `to`).
        from: String,
        /// Polygon it turns into (may be hidden: it never needs a reveal).
        to: String,
        /// Id for the morphing polygon (default `morph1` ...).
        shape_id: Option<String>,
        /// Fade the source polygon out when the morph starts (default true).
        hide_source: Option<bool>,
    }
);
anim_args!(
    TracePathArgs {
        /// A graph, derivative_graph or parametric object.
        path: String,
        /// Start of the run: x for a graph, s for a parametric (default: the start of its range).
        from: Option<f64>,
        /// End of the run (default: the end of its range).
        to: Option<f64>,
        /// Id for the travelling dot (default `dot1` ...).
        shape_id: Option<String>,
        /// Dot colour (palette role or hex; default accent).
        color: Option<Color>,
    }
);
anim_args!(
    CountArgs {
        /// Start value.
        count_from: f64,
        /// End value.
        count_to: f64,
        /// Template; `{n}` is the counting number, e.g. "n = {n:.0f}" (default "{n:.0f}").
        template: Option<String>,
        /// Where the text goes (canvas numbers, y down; or axes space with `space`).
        at: Point,
        space: Option<String>,
        size: Option<f32>,
        /// Id for the live text (default `val1` ...).
        shape_id: Option<String>,
    }
);

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!("anim_pulse", "anim", 2, "Emphasise an object: scale up and back (anim_scale twice). Default 0.6 s, factor 1.25.", PulseArgs, r#"{"target":"sq1","factor":1.3}"#, anim_pulse),
        tool!("anim_highlight", "anim", 2, "Flash a box or underline around an object, or flash its colour. With `parts` (labels of a math object) only those parts of the formula take the highlight colour and then return to their own. Default 1.2 s.", HighlightArgs, r#"{"target":"txt1","style":"box"}"#, anim_highlight),
        tool!("anim_morph", "anim", 2, "Morph one polygon into another through a lerp variable (both resampled to the same point count).", MorphArgs, r#"{"from":"poly1","to":"poly2","duration":2}"#, anim_morph),
        tool!("anim_trace_path", "anim", 2, "A dot travels along a graph or parametric curve (a variable drives it).", TracePathArgs, r#"{"path":"sin","duration":4}"#, anim_trace_path),
        tool!("anim_count", "anim", 2, "A live number counts from a to b (live text bound to a tweened variable).", CountArgs, r#"{"count_from":0,"count_to":100,"at":[640,360],"template":"n = {n:.0f}"}"#, anim_count),
    ]
}

fn t0(s: &Session, start: &Option<Time>) -> Result<f64> {
    Ok(match start {
        Some(t) => t.resolve(s.scene())?,
        None => Time::Ref("end".into()).resolve(s.scene())?,
    })
}

fn first_action(o: &Outcome) -> String {
    o.data["action"].as_str().unwrap_or("").to_string()
}

fn anim_pulse(s: &mut Session, a: PulseArgs) -> Result<Outcome> {
    let f = a.factor.unwrap_or(1.25);
    if !(f.is_finite() && f > 0.0 && f != 1.0) {
        return Err(ToolError(format!("factor {f} must be > 0 and not 1")));
    }
    let dur = a.duration.unwrap_or(0.6);
    if !(dur.is_finite() && dur > 0.0) {
        return Err(ToolError(format!("duration {dur} must be > 0")));
    }
    let tag = composite_tag(s.scene(), &a.id, &format!("pulse_{}", safe_id(&a.target)))?;
    s.batch("anim_pulse", |s| {
        let from = crate::scene::arr(s.scene(), "timeline").len();
        let start = t0(s, &a.start)?;
        let mut acc = Acc::default();
        let up = call_nested(s, "anim_pulse", "anim_scale", json!({"target": a.target, "factor": f, "duration": dur / 2.0, "start": start, "ease": a.ease}))?;
        acc.add(&up);
        let down = call_nested(s, "anim_pulse", "anim_scale", json!({"target": a.target, "factor": 1.0 / f, "duration": dur / 2.0, "start": format!("after:{}", first_action(&up)), "ease": a.ease}))?;
        acc.add(&down);
        tag_actions_from(s, from, &tag)?;
        Ok(acc.outcome(format!("pulse `{}` x{f} at {start}s", a.target), &tag))
    })
}

fn anim_highlight(s: &mut Session, a: HighlightArgs) -> Result<Outcome> {
    let style = a.style.clone().unwrap_or_else(|| if a.parts.is_some() { "color".into() } else { "box".into() });
    if !["box", "underline", "color"].contains(&style.as_str()) {
        return Err(ToolError(format!("unknown highlight style `{style}` (box, underline or color)")));
    }
    let dur = a.duration.unwrap_or(1.2);
    if !(dur.is_finite() && dur >= 0.6) {
        return Err(ToolError(format!("duration {dur} must be at least 0.6 s")));
    }
    if find_object(s.scene(), &a.target).is_none() {
        return Err(ToolError(format!("no object with id `{}` (see object_find)", a.target)));
    }
    if let Some(parts) = &a.parts {
        if style != "color" {
            return Err(ToolError("`parts` highlights by colour: use style \"color\" (or leave style out)".into()));
        }
        super::anim::check_parts(s.scene(), &a.target, parts)?;
    }
    let col = a.color.clone().unwrap_or(Color("accent".into()));
    let tag = composite_tag(s.scene(), &a.id, &format!("highlight_{}", safe_id(&a.target)))?;
    s.batch("anim_highlight", |s| {
        let from = crate::scene::arr(s.scene(), "timeline").len();
        let start = t0(s, &a.start)?;
        let mut acc = Acc::default();
        match style.as_str() {
            "color" if a.parts.is_some() => {
                let hex = col.resolve(s.palette())?;
                // parts with the same colour now share one recolor each way
                let mut groups: Vec<(String, Vec<String>)> = vec![];
                for p in a.parts.iter().flatten() {
                    let orig = super::anim::part_color(s.scene(), &a.target, p, start);
                    match groups.iter_mut().find(|g| g.0 == orig) {
                        Some(g) => g.1.push(p.clone()),
                        None => groups.push((orig, vec![p.clone()])),
                    }
                }
                for (orig, ps) in groups {
                    let o1 = call_nested(s, "anim_highlight", "anim_recolor", json!({"target": a.target, "parts": ps, "from": orig, "to": hex, "duration": 0.25, "start": start}))?;
                    acc.add(&o1);
                    let o2 = call_nested(s, "anim_highlight", "anim_recolor", json!({"target": a.target, "parts": ps, "from": hex, "to": orig, "duration": 0.35, "start": start + dur - 0.35}))?;
                    acc.add(&o2);
                }
            }
            "color" => {
                let hex = col.resolve(s.palette())?;
                let orig = current_color(s.scene(), &a.target, start, 0);
                let o1 = call_nested(s, "anim_highlight", "anim_recolor", json!({"target": a.target, "to": hex, "duration": 0.25, "start": start}))?;
                acc.add(&o1);
                let o2 = call_nested(s, "anim_highlight", "anim_recolor", json!({"target": a.target, "from": hex, "to": orig, "duration": 0.35, "start": start + dur - 0.35}))?;
                acc.add(&o2);
            }
            _ => {
                let boxes = object_boxes(s.scene())?;
                let b = boxes.get(&a.target).ok_or_else(|| ToolError(format!("`{}` draws nothing, so there is nothing to highlight", a.target)))?;
                let shape_id = fresh_id(s.scene(), "hl");
                let shape = if style == "box" {
                    let pad = 10.0;
                    call_nested(s, "anim_highlight", "shape_rect", json!({
                        "id": shape_id, "at": [(b.x0 + b.x1) / 2.0, (b.y0 + b.y1) / 2.0],
                        "width": b.x1 - b.x0 + 2.0 * pad, "height": b.y1 - b.y0 + 2.0 * pad,
                        "style": {"color": col, "width": 3}
                    }))?
                } else {
                    let y = b.y1 + 8.0;
                    call_nested(s, "anim_highlight", "shape_segment", json!({
                        "id": shape_id, "from": [b.x0, y], "to": [b.x1, y], "style": {"color": col, "width": 4}
                    }))?
                };
                acc.add(&shape);
                let id = shape.created[0].clone();
                let o1 = call_nested(s, "anim_highlight", "anim_draw", json!({"target": id, "duration": 0.3, "start": start}))?;
                acc.add(&o1);
                let o2 = call_nested(s, "anim_highlight", "anim_fade_out", json!({"target": id, "duration": 0.3, "start": start + dur - 0.3}))?;
                acc.add(&o2);
            }
        }
        tag_actions_from(s, from, &tag)?;
        Ok(acc.outcome(format!("highlight `{}` ({style}) at {start}s", a.target), &tag))
    })
}

type Pt = [String; 2];

fn polygon_points(scene: &Value, id: &str) -> Result<(String, Vec<Pt>, Value)> {
    let o = find_object(scene, id).ok_or_else(|| ToolError(format!("no object `{id}`")))?;
    if kind_of(o) != "polygon" {
        return Err(ToolError(format!("`{id}` is a {}; morph needs polygons (shape_polygon, shape_triangle ... make them)", kind_of(o))));
    }
    let on = o.get("on").and_then(Value::as_str).unwrap_or("").to_string();
    let pts: Vec<Pt> = o
        .get("points")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|p| Some([p.get(0)?.as_str()?.to_string(), p.get(1)?.as_str()?.to_string()]))
        .collect();
    Ok((on, pts, o.clone()))
}

fn lerp_s(a: &str, b: &str, f: f64) -> String {
    match (as_num(a), as_num(b)) {
        (Some(x), Some(y)) => n(x + (y - x) * f),
        _ => format!("({a})+({})*(({b})-({a}))", n(f)),
    }
}

fn num_of(src: &str, vars: &[(&str, f64)]) -> f64 {
    Expr::parse(src).ok().and_then(|e| e.eval(vars).ok()).filter(|v| v.is_finite()).unwrap_or(0.0)
}

/// Insert points along the longest edges until there are `count`.
fn resample(pts: &[Pt], count: usize, vars: &[(&str, f64)]) -> Vec<Pt> {
    let k = pts.len();
    let len: Vec<f64> = (0..k)
        .map(|i| {
            let (p, q) = (&pts[i], &pts[(i + 1) % k]);
            ((num_of(&q[0], vars) - num_of(&p[0], vars)).powi(2) + (num_of(&q[1], vars) - num_of(&p[1], vars)).powi(2)).sqrt().max(1e-6)
        })
        .collect();
    let mut extra = vec![0usize; k];
    for _ in 0..count.saturating_sub(k) {
        let best = (0..k).max_by(|&i, &j| (len[i] / (extra[i] + 1) as f64).partial_cmp(&(len[j] / (extra[j] + 1) as f64)).unwrap_or(std::cmp::Ordering::Equal)).unwrap_or(0);
        extra[best] += 1;
    }
    let mut out = vec![];
    for i in 0..k {
        let (p, q) = (&pts[i], &pts[(i + 1) % k]);
        out.push(p.clone());
        for j in 1..=extra[i] {
            let f = j as f64 / (extra[i] + 1) as f64;
            out.push([lerp_s(&p[0], &q[0], f), lerp_s(&p[1], &q[1], f)]);
        }
    }
    out
}

fn anim_morph(s: &mut Session, a: MorphArgs) -> Result<Outcome> {
    let (on_a, pa, oa) = polygon_points(s.scene(), &a.from)?;
    let (on_b, pb, _) = polygon_points(s.scene(), &a.to)?;
    if on_a != on_b {
        return Err(ToolError(format!("`{}` is on `{on_a}` but `{}` is on `{on_b}`; morph needs the same axes", a.from, a.to)));
    }
    if a.from == a.to {
        return Err("from and to are the same polygon".into());
    }
    let dur = a.duration.unwrap_or(1.5);
    if !(dur.is_finite() && dur > 0.0) {
        return Err(ToolError(format!("duration {dur} must be > 0")));
    }
    let count = pa.len().max(pb.len());
    let init: Vec<(String, f64)> = s.scene().get("trackers").and_then(Value::as_object).map(|m| m.iter().map(|(k, v)| (k.clone(), v.as_f64().unwrap_or(0.0))).collect()).unwrap_or_default();
    let vars: Vec<(&str, f64)> = init.iter().map(|(k, v)| (k.as_str(), *v)).collect();
    let (ra, rb) = (resample(&pa, count, &vars), resample(&pb, count, &vars));
    let shape_id = a.shape_id.clone().unwrap_or_else(|| fresh_id(s.scene(), "morph"));
    let var = format!("m_{}", safe_id(&shape_id));
    let tag = composite_tag(s.scene(), &a.id, &format!("morph_{}", safe_id(&a.from)))?;
    let pts: Vec<Value> = ra
        .iter()
        .zip(&rb)
        .map(|(p, q)| {
            let mix = |x: &str, y: &str| format!("(1-{var})*({x})+{var}*({y})");
            json!([mix(&p[0], &q[0]), mix(&p[1], &q[1])])
        })
        .collect();
    let mut style = serde_json::Map::new();
    for (k, src) in [("color", "color"), ("width", "width"), ("fill", "fill"), ("fill_opacity", "fill_opacity")] {
        if let Some(v) = oa.get(src) {
            style.insert(k.into(), v.clone());
        }
    }
    s.batch("anim_morph", |s| {
        let from = crate::scene::arr(s.scene(), "timeline").len();
        let start = t0(s, &a.start)?;
        let mut acc = Acc::default();
        acc.add(&call_nested(s, "anim_morph", "var_add", json!({"name": var, "value": 0}))?);
        acc.add(&call_nested(s, "anim_morph", "shape_polygon", json!({"id": shape_id, "label": format!("Morph {} to {}", a.from, a.to), "points": pts, "space": on_a, "style": style}))?);
        if a.hide_source != Some(false) {
            acc.add(&call_nested(s, "anim_morph", "anim_fade_out", json!({"target": a.from, "duration": 0.1, "start": start}))?);
        }
        acc.add(&call_nested(s, "anim_morph", "anim_fade_in", json!({"target": shape_id, "duration": 0.1, "start": start}))?);
        acc.add(&call_nested(s, "anim_morph", "anim_tween_var", json!({"var": var, "from": 0, "to": 1, "duration": dur, "start": start + 0.1, "ease": a.ease}))?);
        tag_actions_from(s, from, &tag)?;
        Ok(acc.outcome(format!("morph `{}` into `{}` as `{shape_id}` ({count} points)", a.from, a.to), &tag))
    })
}

fn anim_trace_path(s: &mut Session, a: TracePathArgs) -> Result<Outcome> {
    let typed = s.typed()?;
    let o = find_object(s.scene(), &a.path).ok_or_else(|| ToolError(format!("no object `{}`", a.path)))?.clone();
    let on = o.get("on").and_then(Value::as_str).unwrap_or("").to_string();
    let dur = a.duration.unwrap_or(3.0);
    if !(dur.is_finite() && dur > 0.0) {
        return Err(ToolError(format!("duration {dur} must be > 0")));
    }
    let axes = find_object(s.scene(), &on).cloned().unwrap_or(Value::Null);
    let axes_x = |i: usize| axes.get("x_range").and_then(|r| r.get(i)).and_then(Value::as_f64).unwrap_or(0.0);
    let shape_id = a.shape_id.clone().unwrap_or_else(|| fresh_id(s.scene(), "dot"));
    let var = format!("tp_{}", safe_id(&shape_id));
    // (x, y) as text in the variable `var`, plus the default range
    let (xe, ye, lo, hi) = match kind_of(&o) {
        "graph" | "derivative_graph" => {
            let e = typed.graph_expr(&a.path).map_err(ToolError)?.simplify().to_string();
            let (lo, hi) = o.get("x_range").and_then(Value::as_array).filter(|r| r.len() == 2).map(|r| (r[0].as_f64().unwrap_or(0.0), r[1].as_f64().unwrap_or(0.0))).unwrap_or((axes_x(0), axes_x(1)));
            (var.clone(), subst_ident(&e, "x", &var), lo, hi)
        }
        "parametric" => {
            let g = |k: &str| o.get(k).and_then(Value::as_str).unwrap_or("0").to_string();
            let r = o.get("s_range").and_then(Value::as_array).cloned().unwrap_or_default();
            (subst_ident(&g("x"), "s", &var), subst_ident(&g("y"), "s", &var), r.first().and_then(Value::as_f64).unwrap_or(0.0), r.get(1).and_then(Value::as_f64).unwrap_or(1.0))
        }
        k => return Err(ToolError(format!("`{}` is a {k}; trace_path needs a graph, derivative_graph or parametric", a.path))),
    };
    let (from_v, to_v) = (a.from.unwrap_or(lo), a.to.unwrap_or(hi));
    let tag = composite_tag(s.scene(), &a.id, &format!("trace_{}", safe_id(&a.path)))?;
    s.batch("anim_trace_path", |s| {
        let from = crate::scene::arr(s.scene(), "timeline").len();
        let start = t0(s, &a.start)?;
        let mut acc = Acc::default();
        acc.add(&call_nested(s, "anim_trace_path", "var_add", json!({"name": var, "value": from_v}))?);
        acc.add(&call_nested(s, "anim_trace_path", "shape_point", json!({"id": shape_id, "at": [xe, ye], "space": on, "style": {"color": a.color.clone().unwrap_or(Color("accent".into()))}}))?);
        acc.add(&call_nested(s, "anim_trace_path", "anim_fade_in", json!({"target": shape_id, "duration": 0.2, "start": start}))?);
        acc.add(&call_nested(s, "anim_trace_path", "anim_tween_var", json!({"var": var, "from": from_v, "to": to_v, "duration": dur, "start": start + 0.2, "ease": a.ease.unwrap_or(EaseArg::Linear)}))?);
        tag_actions_from(s, from, &tag)?;
        Ok(acc.outcome(format!("dot `{shape_id}` travels along `{}` from {from_v} to {to_v}", a.path), &tag))
    })
}

fn anim_count(s: &mut Session, a: CountArgs) -> Result<Outcome> {
    if !(a.count_from.is_finite() && a.count_to.is_finite()) {
        return Err("count_from and count_to must be finite numbers".into());
    }
    let dur = a.duration.unwrap_or(2.0);
    if !(dur.is_finite() && dur > 0.0) {
        return Err(ToolError(format!("duration {dur} must be > 0")));
    }
    let shape_id = a.shape_id.clone().unwrap_or_else(|| fresh_id(s.scene(), "val"));
    let var = format!("cnt_{}", safe_id(&shape_id));
    let template = a.template.clone().unwrap_or_else(|| "{n:.0f}".into());
    if !template.contains("{n") {
        return Err(ToolError(format!("template `{template}` must contain {{n}} (the counting number), e.g. \"n = {{n:.0f}}\"")));
    }
    let template = template.replace("{n", &format!("{{{var}"));
    let tag = composite_tag(s.scene(), &a.id, &format!("count_{}", safe_id(&shape_id)))?;
    s.batch("anim_count", |s| {
        let from = crate::scene::arr(s.scene(), "timeline").len();
        let start = t0(s, &a.start)?;
        let mut acc = Acc::default();
        acc.add(&call_nested(s, "anim_count", "var_add", json!({"name": var, "value": a.count_from}))?);
        acc.add(&call_nested(s, "anim_count", "text_value", json!({"id": shape_id, "template": template, "at": a.at, "space": a.space, "size": a.size}))?);
        acc.add(&call_nested(s, "anim_count", "anim_fade_in", json!({"target": shape_id, "duration": 0.3, "start": start}))?);
        acc.add(&call_nested(s, "anim_count", "anim_tween_var", json!({"var": var, "from": a.count_from, "to": a.count_to, "duration": dur, "start": start + 0.3, "ease": a.ease}))?);
        tag_actions_from(s, from, &tag)?;
        Ok(acc.outcome(format!("counter `{shape_id}` counts {} to {}", a.count_from, a.count_to), &tag))
    })
}
