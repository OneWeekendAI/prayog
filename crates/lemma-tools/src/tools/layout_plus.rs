//! Tier 2 layout, built ONLY from tier-1 tools (`object_set` moves things by setting `transform`; `group_create` wraps).
//! Objects are measured by what they really draw, even while hidden, so layout works before any animation exists.
use super::build::*;
use crate::geometry::{object_boxes, Rect};
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::{call_nested, ToolDef};
use crate::scene::{arr, find_object, kind_of, obj_id};
use crate::session::Session;
use crate::tool;
use crate::tools::group::owner_of;
use crate::types::AnchorArg;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlaceArgs {
    /// Object (or group) to move.
    pub target: String,
    /// Canvas point `[x, y]` to put the target's `anchor` at. Give this or `relative_to`.
    pub at: Option<[f64; 2]>,
    /// Which point of the target goes to `at`: center (default) | top | bottom | left | right.
    pub anchor: Option<AnchorArg>,
    /// Place next to this object instead.
    pub relative_to: Option<String>,
    /// above | below | left_of | right_of (with relative_to).
    pub position: Option<String>,
    /// Gap in scene units (default 20).
    pub gap: Option<f64>,
    /// Alignment along the other axis: center (default) | start | end.
    pub align: Option<String>,
    /// true: also reveal the moved object (default reveal at the end of the timeline).
    pub reveal: Option<bool>,
}
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AlignArgs {
    pub ids: Vec<String>,
    /// left | right | top | bottom | center_x | center_y
    pub edge: String,
    /// "canvas" or an object id to align to (default: the first id, which stays put).
    pub to: Option<String>,
    pub reveal: Option<bool>,
}
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DistributeArgs {
    /// At least 3 objects.
    pub ids: Vec<String>,
    /// x (spread left to right) or y (top to bottom).
    pub axis: String,
    /// Equal gap between neighbours, starting from the first object. Default: keep the two outer objects and equalise the gaps.
    pub gap: Option<f64>,
    pub reveal: Option<bool>,
}
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StackArgs {
    /// Objects in order (left to right for a row, top to bottom for a column).
    pub ids: Vec<String>,
    /// Centre of the whole row or column on the canvas (default: canvas centre).
    pub at: Option<[f64; 2]>,
    /// Gap between neighbours (default 30).
    pub gap: Option<f64>,
    /// Alignment across: center (default) | start | end.
    pub align: Option<String>,
    pub reveal: Option<bool>,
}
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FitArgs {
    /// Objects to fit (default: every top-level drawn object). They are wrapped in a group.
    pub ids: Option<Vec<String>>,
    /// Margin to the canvas edge (default 40).
    pub margin: Option<f64>,
    /// Allow enlarging small content (default false: only shrink and centre).
    pub grow: Option<bool>,
    /// Id for the wrapping group (default `fit1`).
    pub id: Option<String>,
    pub reveal: Option<bool>,
}

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!("layout_place", "layout", 2, "Move an object so an anchor lands on a canvas point, or next to another object (above, below, left_of, right_of) with a gap.", PlaceArgs, r#"{"target":"eq1","relative_to":"tri","position":"right_of","gap":40}"#, layout_place),
        tool!("layout_align", "layout", 2, "Align objects by an edge or centre to the first one, another object or the canvas.", AlignArgs, r#"{"ids":["a","b","c"],"edge":"left"}"#, layout_align),
        tool!("layout_distribute", "layout", 2, "Spread objects with equal gaps along x or y.", DistributeArgs, r#"{"ids":["a","b","c"],"axis":"x"}"#, layout_distribute),
        tool!("layout_row", "layout", 2, "Arrange objects left to right with a gap, centred on a point.", StackArgs, r#"{"ids":["a","b","c"],"at":[640,360],"gap":40}"#, layout_row),
        tool!("layout_column", "layout", 2, "Arrange objects top to bottom with a gap, centred on a point.", StackArgs, r#"{"ids":["a","b","c"],"at":[640,360],"gap":24}"#, layout_column),
        tool!("layout_fit", "layout", 2, "Scale and centre content so it fits the canvas inside a margin (wraps it in a group).", FitArgs, r#"{"margin":40}"#, layout_fit),
    ]
}

type Boxes = BTreeMap<String, Rect>;

fn viewport(s: &Session) -> Rect {
    let sc = s.scene();
    Rect { x0: 0.0, y0: 0.0, x1: sc.pointer("/viewport/w").and_then(Value::as_f64).unwrap_or(1280.0), y1: sc.pointer("/viewport/h").and_then(Value::as_f64).unwrap_or(720.0) }
}

fn boxes(s: &Session) -> Result<Boxes> {
    object_boxes(s.scene())
}

fn need<'a>(b: &'a Boxes, s: &Session, id: &str) -> Result<&'a Rect> {
    if find_object(s.scene(), id).is_none() {
        return Err(ToolError(format!("no object `{id}` (see object_find)")));
    }
    if let Some(g) = owner_of(s.scene(), id) {
        return Err(ToolError(format!("`{id}` is inside group `{g}`; move the group `{g}` (or group_ungroup it)")));
    }
    b.get(id).ok_or_else(|| ToolError(format!("`{id}` draws nothing, so it cannot be laid out (is it an invisible frame, or a point outside its axes?)")))
}

fn move_by(s: &mut Session, caller: &str, id: &str, dx: f64, dy: f64) -> Result<()> {
    if dx.abs() < 1e-9 && dy.abs() < 1e-9 {
        return Ok(());
    }
    let cur = find_object(s.scene(), id).cloned().ok_or_else(|| ToolError(format!("no object `{id}`")))?;
    let t = transform_moved(&cur, dx, dy)?;
    nested_set(s, caller, id, json!({"transform": t}))?;
    Ok(())
}

fn reveal_ids(s: &mut Session, ids: &[String], on: Option<bool>) -> Result<()> {
    if on == Some(true) {
        s.edit(|d| {
            for id in ids {
                push_reveal(d, id);
            }
            Ok(())
        })?;
    }
    Ok(())
}

fn finish(summary: String, moved: Vec<String>) -> Result<Outcome> {
    Ok(Outcome::new(summary).changed(moved))
}

fn check_ids(s: &Session, ids: &[String], min: usize, what: &str) -> Result<()> {
    if ids.len() < min {
        return Err(ToolError(format!("{what} needs at least {min} ids, got {}", ids.len())));
    }
    for (i, id) in ids.iter().enumerate() {
        if ids[..i].contains(id) {
            return Err(ToolError(format!("`{id}` is listed twice")));
        }
    }
    let _ = s;
    Ok(())
}

fn align_offset(kind: &str, cross_target: f64, cross_len: f64, cross_ref_lo: f64, cross_ref_hi: f64) -> Result<f64> {
    // returns the delta that aligns the target (lo = cross_target, length cross_len) within [ref_lo, ref_hi]
    Ok(match kind {
        "center" => (cross_ref_lo + cross_ref_hi) / 2.0 - (cross_target + cross_len / 2.0),
        "start" => cross_ref_lo - cross_target,
        "end" => cross_ref_hi - (cross_target + cross_len),
        o => return Err(ToolError(format!("unknown align `{o}` (center, start, end)"))),
    })
}

fn layout_place(s: &mut Session, a: PlaceArgs) -> Result<Outcome> {
    let b = boxes(s)?;
    let t = *need(&b, s, &a.target)?;
    let gap = a.gap.unwrap_or(20.0);
    let (dx, dy) = match (&a.at, &a.relative_to) {
        (Some(_), Some(_)) | (None, None) => return Err("give exactly one of `at` or `relative_to`".into()),
        (Some(at), None) => {
            let anchor = a.anchor.as_ref().map(|x| x.0.as_str()).unwrap_or("center");
            let cur = match anchor {
                "center" => t.center(),
                "top" => [t.center()[0], t.y0],
                "bottom" => [t.center()[0], t.y1],
                "left" => [t.x0, t.center()[1]],
                "right" => [t.x1, t.center()[1]],
                o => return Err(ToolError(format!("place anchors are center, top, bottom, left, right; got `{o}`"))),
            };
            (at[0] - cur[0], at[1] - cur[1])
        }
        (None, Some(rel)) => {
            let r = *need(&b, s, rel)?;
            if *rel == a.target {
                return Err("an object cannot be placed relative to itself".into());
            }
            let pos = a.position.as_deref().ok_or("relative_to needs `position`: above, below, left_of or right_of")?;
            let al = a.align.as_deref().unwrap_or("center");
            match pos {
                "above" => (align_offset(al, t.x0, t.x1 - t.x0, r.x0, r.x1)?, r.y0 - gap - t.y1),
                "below" => (align_offset(al, t.x0, t.x1 - t.x0, r.x0, r.x1)?, r.y1 + gap - t.y0),
                "left_of" => (r.x0 - gap - t.x1, align_offset(al, t.y0, t.y1 - t.y0, r.y0, r.y1)?),
                "right_of" => (r.x1 + gap - t.x0, align_offset(al, t.y0, t.y1 - t.y0, r.y0, r.y1)?),
                o => return Err(ToolError(format!("unknown position `{o}` (above, below, left_of, right_of)"))),
            }
        }
    };
    s.batch("layout_place", |s| {
        move_by(s, "layout_place", &a.target, dx, dy)?;
        reveal_ids(s, std::slice::from_ref(&a.target), a.reveal)?;
        finish(format!("moved `{}` by ({}, {})", a.target, n(dx), n(dy)), vec![a.target.clone()])
    })
}

fn layout_align(s: &mut Session, a: AlignArgs) -> Result<Outcome> {
    check_ids(s, &a.ids, 1, "align")?;
    let edges = ["left", "right", "top", "bottom", "center_x", "center_y"];
    if !edges.contains(&a.edge.as_str()) {
        return Err(ToolError(format!("unknown edge `{}` ({})", a.edge, edges.join(", "))));
    }
    let b = boxes(s)?;
    for id in &a.ids {
        need(&b, s, id)?;
    }
    let reference = match a.to.as_deref() {
        Some("canvas") => viewport(s),
        Some(id) => *need(&b, s, id)?,
        None => b[&a.ids[0]],
    };
    let pick = |r: &Rect| match a.edge.as_str() {
        "left" => r.x0,
        "right" => r.x1,
        "top" => r.y0,
        "bottom" => r.y1,
        "center_x" => r.center()[0],
        _ => r.center()[1],
    };
    let horizontal = matches!(a.edge.as_str(), "left" | "right" | "center_x");
    let want = pick(&reference);
    s.batch("layout_align", |s| {
        let mut moved = vec![];
        for id in &a.ids {
            let d = want - pick(&b[id]);
            if d.abs() < 1e-9 {
                continue;
            }
            let (dx, dy) = if horizontal { (d, 0.0) } else { (0.0, d) };
            move_by(s, "layout_align", id, dx, dy)?;
            moved.push(id.clone());
        }
        reveal_ids(s, &a.ids, a.reveal)?;
        finish(format!("aligned {} object(s) by {}", a.ids.len(), a.edge), moved)
    })
}

fn layout_distribute(s: &mut Session, a: DistributeArgs) -> Result<Outcome> {
    check_ids(s, &a.ids, 3, "distribute")?;
    if !["x", "y"].contains(&a.axis.as_str()) {
        return Err(ToolError(format!("axis must be x or y, got `{}`", a.axis)));
    }
    let b = boxes(s)?;
    for id in &a.ids {
        need(&b, s, id)?;
    }
    let x = a.axis == "x";
    let lo = |r: &Rect| if x { r.x0 } else { r.y0 };
    let hi = |r: &Rect| if x { r.x1 } else { r.y1 };
    let mut order: Vec<&String> = a.ids.iter().collect();
    order.sort_by(|p, q| lo(&b[*p]).partial_cmp(&lo(&b[*q])).unwrap_or(std::cmp::Ordering::Equal));
    let sizes: Vec<f64> = order.iter().map(|id| hi(&b[*id]) - lo(&b[*id])).collect();
    let gap = match a.gap {
        Some(g) => g,
        None => {
            let span = hi(&b[order[order.len() - 1]]) - lo(&b[order[0]]);
            (span - sizes.iter().sum::<f64>()) / (order.len() as f64 - 1.0)
        }
    };
    let mut cursor = lo(&b[order[0]]);
    let mut plan = vec![];
    for (i, id) in order.iter().enumerate() {
        plan.push(((*id).clone(), cursor - lo(&b[*id])));
        cursor += sizes[i] + gap;
    }
    s.batch("layout_distribute", |s| {
        let mut moved = vec![];
        for (id, d) in &plan {
            if d.abs() < 1e-9 {
                continue;
            }
            move_by(s, "layout_distribute", id, if x { *d } else { 0.0 }, if x { 0.0 } else { *d })?;
            moved.push(id.clone());
        }
        reveal_ids(s, &a.ids, a.reveal)?;
        finish(format!("distributed {} objects along {} with gap {}", a.ids.len(), a.axis, n(gap)), moved)
    })
}

fn stack(s: &mut Session, a: StackArgs, row: bool) -> Result<Outcome> {
    let name = if row { "layout_row" } else { "layout_column" };
    check_ids(s, &a.ids, 1, name)?;
    let b = boxes(s)?;
    for id in &a.ids {
        need(&b, s, id)?;
    }
    let gap = a.gap.unwrap_or(30.0);
    let vp = viewport(s);
    let centre = a.at.unwrap_or([vp.x1 / 2.0, vp.y1 / 2.0]);
    let al = a.align.as_deref().unwrap_or("center");
    let main = |r: &Rect| if row { r.x1 - r.x0 } else { r.y1 - r.y0 };
    let total: f64 = a.ids.iter().map(|id| main(&b[id])).sum::<f64>() + gap * (a.ids.len() as f64 - 1.0);
    // cross-axis reference band: the tallest (or widest) object centred on `at`
    let cross = |r: &Rect| if row { r.y1 - r.y0 } else { r.x1 - r.x0 };
    let band = a.ids.iter().map(|id| cross(&b[id])).fold(0.0, f64::max);
    let (c_main, c_cross) = if row { (centre[0], centre[1]) } else { (centre[1], centre[0]) };
    let mut cursor = c_main - total / 2.0;
    let mut plan = vec![];
    for id in &a.ids {
        let r = &b[id];
        let d_main = cursor - if row { r.x0 } else { r.y0 };
        let cross_lo = if row { r.y0 } else { r.x0 };
        let d_cross = align_offset(al, cross_lo, cross(r), c_cross - band / 2.0, c_cross + band / 2.0)?;
        plan.push((id.clone(), if row { (d_main, d_cross) } else { (d_cross, d_main) }));
        cursor += main(r) + gap;
    }
    s.batch(name, |s| {
        let mut moved = vec![];
        for (id, (dx, dy)) in &plan {
            move_by(s, name, id, *dx, *dy)?;
            moved.push(id.clone());
        }
        reveal_ids(s, &a.ids, a.reveal)?;
        finish(format!("arranged {} objects in a {}", a.ids.len(), if row { "row" } else { "column" }), moved)
    })
}

fn layout_row(s: &mut Session, a: StackArgs) -> Result<Outcome> {
    stack(s, a, true)
}

fn layout_column(s: &mut Session, a: StackArgs) -> Result<Outcome> {
    stack(s, a, false)
}

fn layout_fit(s: &mut Session, a: FitArgs) -> Result<Outcome> {
    let margin = a.margin.unwrap_or(40.0);
    let vp = viewport(s);
    if !(margin >= 0.0 && margin * 2.0 < vp.x1.min(vp.y1)) {
        return Err(ToolError(format!("margin {margin} is too large for this canvas")));
    }
    let b = boxes(s)?;
    let ids: Vec<String> = match &a.ids {
        Some(v) => v.clone(),
        None => arr(s.scene(), "objects")
            .iter()
            .map(obj_id)
            .filter(|id| b.contains_key(*id) && owner_of(s.scene(), id).is_none() && find_object(s.scene(), id).is_some_and(|o| kind_of(o) != "axes" || o.get("show") != Some(&json!(false))))
            .map(String::from)
            .collect(),
    };
    if ids.is_empty() {
        return Err("nothing to fit: no drawn objects (or ids is empty)".into());
    }
    for id in &ids {
        need(&b, s, id)?;
    }
    let u = ids.iter().map(|id| b[id]).reduce(|p, q| p.union(&q)).ok_or("nothing to fit")?;
    let (uw, uh) = ((u.x1 - u.x0).max(1e-6), (u.y1 - u.y0).max(1e-6));
    let (tw, th) = (vp.x1 - 2.0 * margin, vp.y1 - 2.0 * margin);
    let mut k = (tw / uw).min(th / uh);
    if a.grow != Some(true) {
        k = k.min(1.0);
    }
    let (uc, tc) = (u.center(), [vp.x1 / 2.0, vp.y1 / 2.0]);
    s.batch("layout_fit", |s| {
        // one object to transform: the single given group, else a new group
        let target = if ids.len() == 1 && find_object(s.scene(), &ids[0]).is_some_and(|o| kind_of(o) == "group") {
            ids[0].clone()
        } else {
            let mut g = json!({"ids": ids, "label": "Fitted content"});
            if let Some(id) = &a.id {
                g["id"] = json!(id);
            } else {
                g["id"] = json!(crate::scene::fresh_id(s.scene(), "fit"));
            }
            call_nested(s, "layout_fit", "group_create", g)?.created.first().cloned().ok_or("group_create made nothing")?
        };
        let cur = find_object(s.scene(), &target).cloned().ok_or("group vanished")?;
        if cur.get("transform").is_some() {
            return Err(ToolError(format!("`{target}` already has a transform; fit would overwrite it")));
        }
        let t = json!({"scale": n(k), "origin": [n(uc[0]), n(uc[1])], "translate": [n(tc[0] - uc[0]), n(tc[1] - uc[1])]});
        nested_set(s, "layout_fit", &target, json!({"transform": t}))?;
        reveal_ids(s, std::slice::from_ref(&target), a.reveal)?;
        finish(format!("fitted {} object(s) into the canvas (scale {})", ids.len(), n(k)), vec![target.clone()])
    })
}
