//! Groups. `group_create` and `group_ungroup` are tier 1 (they edit group objects); `group_array`,
//! `group_reflect` and `group_rotate_copy` are tier 2 and only call tier-1 tools (object_duplicate,
//! object_set, group_create, style_set).
use super::build::*;
use crate::geometry::object_boxes;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::{call_nested, ToolDef};
use crate::scene::{arr, find_object, find_object_mut, kind_of, obj_id};
use crate::session::{Doc, Session};
use crate::tool;
use crate::types::Point;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Map, Value};

shape_args!(
    GroupCreateArgs {
        /// Objects to group (each in at most one group). The group shares their transform, opacity and reveal.
        ids: Vec<String>,
    }
);
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GroupUngroupArgs {
    /// The group to dissolve.
    pub id: String,
    /// Dissolve even if the group has a transform or opacity (they are dropped).
    pub force: Option<bool>,
}
shape_args!(
    GroupArrayArgs {
        /// Object or group to repeat.
        source: String,
        /// Number of NEW copies, 1..=40.
        count: u32,
        /// "line" (default) or "circle".
        mode: Option<String>,
        /// line: canvas offset [dx, dy] between neighbours (default [60, 0]).
        step: Option<[f64; 2]>,
        /// circle: canvas centre of the ring (default: canvas centre).
        center: Option<[f64; 2]>,
        /// circle: degrees between neighbours (default 360 / (count + 1)).
        angle_step: Option<f64>,
        /// circle: keep copies upright (default false: they turn with the ring).
        upright: Option<bool>,
    }
);
shape_args!(
    GroupReflectArgs {
        /// Objects to mirror (copies are made; originals stay).
        ids: Vec<String>,
        /// Mirror in the vertical line x = this value.
        x: Option<f64>,
        /// Mirror in the horizontal line y = this value.
        y: Option<f64>,
        /// Mirror in the line through two points (plain numbers; use an isotropic space).
        line: Option<[Point; 2]>,
        /// The space the mirror line is given in, and where the objects live: "canvas" (default) or an axes id.
        space: Option<String>,
    }
);
shape_args!(
    GroupRotateCopyArgs {
        source: String,
        /// Degrees, counter-clockwise; copy k is rotated k times this.
        angle: f64,
        /// Number of copies (default 1, max 40).
        copies: Option<u32>,
        /// Centre of rotation in canvas units (default: the object's own centre).
        about: Option<[f64; 2]>,
    }
);

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!("group_create", "group", 1, "Group objects so they share transform, opacity and reveal. Each object can be in one group.", GroupCreateArgs, r#"{"ids":["seg1","seg2"],"id":"tri"}"#, group_create),
        tool!("group_ungroup", "group", 1, "Dissolve a group; its reveal actions move to the children.", GroupUngroupArgs, r#"{"id":"tri"}"#, group_ungroup),
        tool!("group_array", "group", 2, "N copies of an object or group along a line or around a circle.", GroupArrayArgs, r#"{"source":"sq1","count":3,"step":[80,0]}"#, group_array),
        tool!("group_reflect", "group", 2, "Mirror copies of objects in a vertical, horizontal or sloped line (coordinates are rewritten).", GroupReflectArgs, r#"{"ids":["poly1"],"x":0,"space":"frame"}"#, group_reflect),
        tool!("group_rotate_copy", "group", 2, "Rotated copies of an object about a point.", GroupRotateCopyArgs, r#"{"source":"poly1","angle":90,"copies":3,"about":[640,360]}"#, group_rotate_copy),
    ]
}

pub fn owner_of(scene: &Value, id: &str) -> Option<String> {
    arr(scene, "objects").iter().find(|o| kind_of(o) == "group" && o.get("children").and_then(Value::as_array).is_some_and(|c| c.iter().any(|x| x.as_str() == Some(id)))).map(|o| obj_id(o).to_string())
}

pub fn descendants(scene: &Value, id: &str) -> Vec<String> {
    let mut out = vec![id.to_string()];
    let mut i = 0;
    while i < out.len() {
        if let Some(o) = find_object(scene, &out[i]) {
            if kind_of(o) == "group" {
                let kids: Vec<String> = o.get("children").and_then(Value::as_array).map(|c| c.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                out.extend(kids);
            }
        }
        i += 1;
        if out.len() > 4000 {
            break;
        }
    }
    out
}

fn must_exist(d: &Doc, id: &str) -> Result<()> {
    if exists(d, id) { Ok(()) } else { Err(ToolError(format!("no object `{id}` (see object_find)"))) }
}

fn group_create(s: &mut Session, a: GroupCreateArgs) -> Result<Outcome> {
    if a.ids.is_empty() {
        return Err("ids is empty: name the objects to group".into());
    }
    let (c, pal) = (a.common(), s.palette().clone());
    let mut w = vec![];
    let id = s.edit(|d| {
        let gid = want_id(d, &c, "grp")?;
        for (i, k) in a.ids.iter().enumerate() {
            must_exist(d, k)?;
            if *k == gid {
                return Err(ToolError("a group cannot contain itself".into()));
            }
            if a.ids[..i].contains(k) {
                return Err(ToolError(format!("`{k}` is listed twice")));
            }
            if let Some(g) = owner_of(&d.scene, k) {
                return Err(ToolError(format!("`{k}` is already in group `{g}` (group_ungroup it first)")));
            }
            if kind_of(find_object(&d.scene, k).ok_or("vanished")?) == "axes" {
                return Err(ToolError(format!("`{k}` is an axes frame; frames cannot be grouped")));
            }
        }
        let mut cc = c.clone();
        cc.style = None;
        let id = finish_group(d, &cc, "grp", a.ids.clone(), &mut w, gid)?;
        let _ = &pal;
        Ok(id)
    })?;
    if let Some(st) = &a.style {
        call_nested_style(s, "group_create", &a.ids, st)?;
    }
    Ok(done(format!("grouped {} object(s) as `{id}`", a.ids.len()), vec![id], w))
}

fn call_nested_style(s: &mut Session, caller: &str, ids: &[String], st: &crate::types::StyleArgs) -> Result<()> {
    call_nested(s, caller, "style_set", json!({"ids": ids, "style": st}))?;
    Ok(())
}

fn group_ungroup(s: &mut Session, a: GroupUngroupArgs) -> Result<Outcome> {
    let g = find_object(s.scene(), &a.id).cloned().ok_or_else(|| ToolError(format!("no object `{}`", a.id)))?;
    if kind_of(&g) != "group" {
        return Err(ToolError(format!("`{}` is a {}, not a group", a.id, kind_of(&g))));
    }
    if (g.get("transform").is_some() || g.get("opacity").is_some()) && a.force != Some(true) {
        return Err(ToolError(format!("group `{}` has a transform or opacity that its children would lose; pass force=true to drop it", a.id)));
    }
    let kids: Vec<String> = g.get("children").and_then(Value::as_array).map(|c| c.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    s.edit(|d| {
        let parent = owner_of(&d.scene, &a.id);
        // the group's reveal/hide/recolor actions go to each child
        let acts: Vec<Value> = arr(&d.scene, "timeline").iter().filter(|x| x.get("target").and_then(Value::as_str) == Some(a.id.as_str())).cloned().collect();
        d.timeline_mut().retain(|x| x.get("target").and_then(Value::as_str) != Some(a.id.as_str()));
        let only_pass_through = parent.is_none();
        for k in &kids {
            for x in &acts {
                let mut x = x.clone();
                x["target"] = json!(k);
                d.timeline_mut().push(x);
            }
        }
        let _ = only_pass_through;
        if let Some(p) = &parent {
            let ch = find_object_mut(&mut d.scene, p).and_then(|o| o.get_mut("children")).and_then(Value::as_array_mut).ok_or("parent group vanished")?;
            let pos = ch.iter().position(|x| x.as_str() == Some(a.id.as_str())).unwrap_or(ch.len());
            ch.retain(|x| x.as_str() != Some(a.id.as_str()));
            for (i, k) in kids.iter().enumerate() {
                ch.insert((pos + i).min(ch.len()), json!(k));
            }
        }
        d.objects_mut().retain(|o| obj_id(o) != a.id);
        Ok(())
    })?;
    Ok(Outcome::new(format!("dissolved `{}`; {} object(s) are free", a.id, kids.len())).changed(kids))
}

// ---------------------------------------------------------------- tier 2

fn tidy_copies(s: &mut Session, caller: &str, copies: Vec<String>, c: &Common, prefix_id: Option<String>, label: &str) -> Result<String> {
    let mut args = json!({"ids": copies, "reveal": c.reveal.unwrap_or(false)});
    if let Some(i) = prefix_id {
        args["id"] = json!(i);
    }
    args["label"] = json!(c.label.clone().unwrap_or_else(|| label.to_string()));
    if let Some(g) = &c.group {
        args["group"] = json!(g);
    }
    let out = call_nested(s, caller, "group_create", args)?;
    Ok(out.created.first().cloned().unwrap_or_default())
}

fn duplicate_one(s: &mut Session, caller: &str, id: &str) -> Result<String> {
    let out = call_nested(s, caller, "object_duplicate", json!({"id": id, "copies": 1, "with_actions": false}))?;
    out.created.first().cloned().ok_or_else(|| ToolError("duplicate made nothing".into()))
}

fn restyle(s: &mut Session, caller: &str, ids: &[String], st: &Option<crate::types::StyleArgs>) -> Result<()> {
    if let Some(st) = st {
        if !st.is_empty() {
            call_nested_style(s, caller, ids, st)?;
        }
    }
    Ok(())
}

fn group_array(s: &mut Session, a: GroupArrayArgs) -> Result<Outcome> {
    if !(1..=40).contains(&a.count) {
        return Err(ToolError(format!("count must be between 1 and 40, got {}", a.count)));
    }
    let mode = a.mode.as_deref().unwrap_or("line");
    if !["line", "circle"].contains(&mode) {
        return Err(ToolError(format!("unknown mode `{mode}` (line or circle)")));
    }
    let src = find_object(s.scene(), &a.source).cloned().ok_or_else(|| ToolError(format!("no object `{}` (see object_find)", a.source)))?;
    if kind_of(&src) == "axes" {
        return Err("an axes frame cannot be repeated".into());
    }
    let c = a.common();
    if let Some(i) = &c.id {
        crate::types::check_id(i)?;
        if exists_in(s, i) {
            return Err(ToolError(format!("id `{i}` already exists")));
        }
    }
    let boxes = object_boxes(s.scene())?;
    let centre = boxes.get(&a.source).map(|b| b.center()).ok_or_else(|| ToolError(format!("`{}` draws nothing, so it cannot be repeated", a.source)))?;
    s.batch("group_array", |s| {
        let mut copies = vec![];
        for k in 1..=a.count {
            let id = duplicate_one(s, "group_array", &a.source)?;
            let cur = find_object(s.scene(), &id).cloned().ok_or("copy vanished")?;
            let t = if mode == "line" {
                let st = a.step.unwrap_or([60.0, 0.0]);
                transform_moved(&cur, st[0] * k as f64, st[1] * k as f64)?
            } else {
                let ctr = a.center.unwrap_or_else(|| {
                    let (w, h) = (s.scene().pointer("/viewport/w").and_then(Value::as_f64).unwrap_or(1280.0), s.scene().pointer("/viewport/h").and_then(Value::as_f64).unwrap_or(720.0));
                    [w / 2.0, h / 2.0]
                });
                let step = a.angle_step.unwrap_or(360.0 / (a.count as f64 + 1.0)).to_radians();
                let th = step * k as f64;
                if a.upright == Some(true) {
                    let v = [centre[0] - ctr[0], centre[1] - ctr[1]];
                    let r = [v[0] * th.cos() + v[1] * th.sin(), -v[0] * th.sin() + v[1] * th.cos()];
                    transform_moved(&cur, r[0] - v[0], r[1] - v[1])?
                } else {
                    transform_rotated(&cur, th, Some(ctr))?
                }
            };
            nested_set(s, "group_array", &id, json!({"transform": t}))?;
            copies.push(id);
        }
        restyle(s, "group_array", &copies, &a.style)?;
        let g = tidy_copies(s, "group_array", copies.clone(), &c, c.id.clone(), &format!("{} x{}", a.source, a.count))?;
        let mut created = vec![g];
        created.extend(copies);
        Ok(Outcome::new(format!("{} copies of `{}` ({mode})", a.count, a.source)).created(created))
    })
}

fn exists_in(s: &Session, id: &str) -> bool {
    find_object(s.scene(), id).is_some()
}

fn group_rotate_copy(s: &mut Session, a: GroupRotateCopyArgs) -> Result<Outcome> {
    let copies = a.copies.unwrap_or(1);
    if !(1..=40).contains(&copies) {
        return Err(ToolError(format!("copies must be between 1 and 40, got {copies}")));
    }
    if !a.angle.is_finite() || a.angle % 360.0 == 0.0 {
        return Err(ToolError(format!("angle {} would put every copy on the original; use e.g. 90", a.angle)));
    }
    if !exists_in(s, &a.source) {
        return Err(ToolError(format!("no object `{}` (see object_find)", a.source)));
    }
    let c = a.common();
    if let Some(i) = &c.id {
        crate::types::check_id(i)?;
        if exists_in(s, i) {
            return Err(ToolError(format!("id `{i}` already exists")));
        }
    }
    s.batch("group_rotate_copy", |s| {
        let mut made = vec![];
        for k in 1..=copies {
            let id = duplicate_one(s, "group_rotate_copy", &a.source)?;
            let cur = find_object(s.scene(), &id).cloned().ok_or("copy vanished")?;
            let t = transform_rotated(&cur, a.angle.to_radians() * k as f64, a.about)?;
            nested_set(s, "group_rotate_copy", &id, json!({"transform": t}))?;
            made.push(id);
        }
        restyle(s, "group_rotate_copy", &made, &a.style)?;
        let g = tidy_copies(s, "group_rotate_copy", made.clone(), &c, c.id.clone(), &format!("{} rotated", a.source))?;
        let mut created = vec![g];
        created.extend(made);
        Ok(Outcome::new(format!("{copies} rotated copy(ies) of `{}` by {} degrees", a.source, a.angle)).created(created))
    })
}

/// v' = M v + c with M = [[a, b], [a2, b2]]: a reflection in a line, in frame coordinates.
struct Mirror {
    m: [f64; 4],
    c: [f64; 2],
}

impl Mirror {
    fn through(p: [f64; 2], u: [f64; 2]) -> Mirror {
        let l = (u[0] * u[0] + u[1] * u[1]).sqrt();
        let (ux, uy) = (u[0] / l, u[1] / l);
        let m = [2.0 * ux * ux - 1.0, 2.0 * ux * uy, 2.0 * ux * uy, 2.0 * uy * uy - 1.0];
        Mirror { m, c: [p[0] - m[0] * p[0] - m[1] * p[1], p[1] - m[2] * p[0] - m[3] * p[1]] }
    }
    fn point(&self, x: &str, y: &str) -> [String; 2] {
        [affine(x, y, self.m[0], self.m[1], self.c[0]), affine(x, y, self.m[2], self.m[3], self.c[1])]
    }
    fn dir(&self, x: &str, y: &str) -> [String; 2] {
        [affine(x, y, self.m[0], self.m[1], 0.0), affine(x, y, self.m[2], self.m[3], 0.0)]
    }
}

fn pair(o: &Value, k: &str) -> Result<[String; 2]> {
    let a = o.get(k).and_then(Value::as_array).ok_or_else(|| ToolError(format!("`{}` has no `{k}`", obj_id(o))))?;
    Ok([a.first().and_then(Value::as_str).unwrap_or("0").to_string(), a.get(1).and_then(Value::as_str).unwrap_or("0").to_string()])
}

/// The fields of `o` after mirroring; `frame` is the id of the frame the mirror is defined in.
fn mirrored_fields(o: &Value, m: &Mirror, frame: &str) -> Result<Map<String, Value>> {
    let id = obj_id(o);
    let mut f = Map::new();
    let on = o.get("on").and_then(Value::as_str);
    let kind = kind_of(o);
    if kind != "group" && o.get("transform").is_some() {
        return Err(ToolError(format!("`{id}` has a transform; reflect the object before moving or rotating it")));
    }
    if kind != "group" && !(kind == "text" && on.is_none()) && on != Some(frame) {
        return Err(ToolError(format!("`{id}` lives on `{}` but the mirror line is in `{frame}`; pass the matching space", on.unwrap_or("the canvas"))));
    }
    match kind {
        "group" => {}
        "point" => {
            let x = o.get("x").and_then(Value::as_str).unwrap_or("0");
            let y = o.get("y").and_then(Value::as_str).ok_or_else(|| ToolError(format!("point `{id}` follows a graph and cannot be mirrored")))?;
            let p = m.point(x, y);
            f.insert("x".into(), json!(p[0]));
            f.insert("y".into(), json!(p[1]));
        }
        "segment" => {
            for k in ["from", "to"] {
                let p = pair(o, k)?;
                f.insert(k.into(), json!(m.point(&p[0], &p[1])));
            }
        }
        "polygon" | "polyline" => {
            let pts: Vec<Value> = o
                .get("points")
                .and_then(Value::as_array)
                .ok_or("no points")?
                .iter()
                .map(|p| {
                    let (x, y) = (p.get(0).and_then(Value::as_str).unwrap_or("0"), p.get(1).and_then(Value::as_str).unwrap_or("0"));
                    json!(m.point(x, y))
                })
                .collect();
            f.insert("points".into(), json!(pts));
        }
        "parametric" => {
            let (x, y) = (o.get("x").and_then(Value::as_str).unwrap_or("0"), o.get("y").and_then(Value::as_str).unwrap_or("0"));
            let p = m.point(x, y);
            f.insert("x".into(), json!(p[0]));
            f.insert("y".into(), json!(p[1]));
        }
        "right_angle" => {
            let at = pair(o, "at")?;
            f.insert("at".into(), json!(m.point(&at[0], &at[1])));
            for k in ["dir1", "dir2"] {
                let p = pair(o, k)?;
                f.insert(k.into(), json!(m.dir(&p[0], &p[1])));
            }
        }
        "text" => {
            if on.is_some() {
                let at = pair(o, "at")?;
                f.insert("at".into(), json!(m.point(&at[0], &at[1])));
            } else {
                let pos = o.get("pos").and_then(Value::as_array).ok_or("text has no pos")?;
                let (x, y) = (pos.first().and_then(Value::as_f64).unwrap_or(0.0), pos.get(1).and_then(Value::as_f64).unwrap_or(0.0));
                let p = m.point(&n(x), &n(-y));
                let (px, py) = (as_num(&p[0]).unwrap_or(0.0), -as_num(&p[1]).unwrap_or(0.0));
                f.insert("pos".into(), json!([px, py]));
            }
        }
        k => return Err(ToolError(format!("`{id}` is a {k}; group_reflect handles points, segments, polygons, polylines, curves, right angles, text and groups of them"))),
    }
    Ok(f)
}

fn group_reflect(s: &mut Session, a: GroupReflectArgs) -> Result<Outcome> {
    if a.ids.is_empty() {
        return Err("ids is empty: name the objects to mirror".into());
    }
    let given = [a.x.is_some(), a.y.is_some(), a.line.is_some()].iter().filter(|b| **b).count();
    if given != 1 {
        return Err("give exactly one mirror: x (vertical line), y (horizontal line) or line (two points)".into());
    }
    let c = a.common();
    let mut scratch = s.doc().clone();
    let fr = frame_for(&mut scratch, a.space.as_deref())?;
    let (p, u) = if let Some(x) = a.x {
        ([x, 0.0], [0.0, 1.0])
    } else if let Some(y) = a.y {
        ([0.0, if fr.canvas { -y } else { y }], [1.0, 0.0])
    } else {
        let l = a.line.as_ref().ok_or("line missing")?;
        let (p, q) = (fr.num(&l[0], "a mirror line")?, fr.num(&l[1], "a mirror line")?);
        if p == q {
            return Err("the mirror line needs two different points".into());
        }
        (p, [q[0] - p[0], q[1] - p[1]])
    };
    let mir = Mirror::through(p, u);
    for id in &a.ids {
        if !exists_in(s, id) {
            return Err(ToolError(format!("no object `{id}` (see object_find)")));
        }
        for k in super::group::descendants(s.scene(), id) {
            let o = find_object(s.scene(), &k).cloned().ok_or("vanished")?;
            mirrored_fields(&o, &mir, &fr.on)?; // fail early, before anything is copied
        }
    }
    if let Some(i) = &c.id {
        crate::types::check_id(i)?;
        if exists_in(s, i) {
            return Err(ToolError(format!("id `{i}` already exists")));
        }
    }
    s.batch("group_reflect", |s| {
        let mut copies = vec![];
        for id in &a.ids {
            let nid = duplicate_one(s, "group_reflect", id)?;
            for k in descendants(s.scene(), &nid) {
                let o = find_object(s.scene(), &k).cloned().ok_or("copy vanished")?;
                let f = mirrored_fields(&o, &mir, &fr.on)?;
                if !f.is_empty() {
                    nested_set(s, "group_reflect", &k, Value::Object(f))?;
                }
            }
            copies.push(nid);
        }
        restyle(s, "group_reflect", &copies, &a.style)?;
        let mut created = copies.clone();
        if copies.len() > 1 || c.id.is_some() || c.reveal == Some(true) || c.group.is_some() {
            let g = tidy_copies(s, "group_reflect", copies.clone(), &c, c.id.clone(), "Mirror image")?;
            created.insert(0, g);
        }
        Ok(Outcome::new(format!("mirrored {} object(s)", a.ids.len())).created(created))
    })
}
