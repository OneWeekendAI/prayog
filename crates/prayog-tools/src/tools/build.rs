//! Shared building blocks for the creating tools (shape, text, layout, group): spaces, ids, style,
//! group membership and the optional default reveal.
//!
//! Canvas space is scene units with the origin at the top-left and y pointing DOWN (like text positions).
//! Shapes on the canvas live on a hidden axes object with id `canvas` whose frame coordinates are
//! x right and y UP (so y_frame = -y_canvas). Every builder here works in frame coordinates.
use crate::outcome::{Outcome, Result, ToolError};
use crate::scene::{arr, find_object, kind_of, obj_id, var_names};
use crate::session::Doc;
use crate::types::{check_id, fmt_num, resolve_space, Coord, Palette, Point, Space, StyleArgs};
use serde_json::{json, Map, Value};

/// The arguments every creating tool shares.
#[derive(Debug, Clone, Default)]
pub struct Common {
    pub id: Option<String>,
    pub label: Option<String>,
    pub style: Option<StyleArgs>,
    pub group: Option<String>,
    pub reveal: Option<bool>,
}

/// Declares an args struct that starts with the shared fields (id, label, style, group, reveal).
macro_rules! shape_args {
    ($(#[$m:meta])* $name:ident { $($body:tt)* }) => {
        $(#[$m])*
        #[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
        #[serde(deny_unknown_fields)]
        pub struct $name {
            /// Wanted id (letters, digits, `_`); generated (`seg1`, `pt2` ...) when absent.
            pub id: Option<String>,
            /// Friendly name shown in the UI.
            pub label: Option<String>,
            /// color, width, opacity, fill, fill_opacity, dash. Colours take a palette role or hex.
            pub style: Option<$crate::types::StyleArgs>,
            /// Id of an existing group to add the result to.
            pub group: Option<String>,
            /// true: also append a default reveal (create) at the end of the timeline.
            pub reveal: Option<bool>,
            $($body)*
        }
        impl $name {
            pub fn common(&self) -> $crate::tools::build::Common {
                $crate::tools::build::Common { id: self.id.clone(), label: self.label.clone(), style: self.style.clone(), group: self.group.clone(), reveal: self.reveal }
            }
        }
    };
}
pub(crate) use shape_args;

// ---------------------------------------------------------------- numbers and expressions

/// A number for an expression: rounded, no trailing noise.
pub fn n(v: f64) -> String {
    let v = (v * 1e6).round() / 1e6;
    fmt_num(if v == 0.0 { 0.0 } else { v })
}

pub fn as_num(s: &str) -> Option<f64> {
    s.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

/// `s` safe to embed in a bigger expression.
pub fn paren(s: &str) -> String {
    if as_num(s).is_some() { s.trim().to_string() } else { format!("({})", s.trim()) }
}

/// `s + d`, folded when `s` is a plain number.
pub fn shift(s: &str, d: f64) -> String {
    match as_num(s) {
        Some(v) => n(v + d),
        None if d == 0.0 => s.trim().to_string(),
        None => format!("({})+({})", s.trim(), n(d)),
    }
}

pub fn neg(s: &str) -> String {
    match as_num(s) {
        Some(v) => n(-v),
        None => format!("-({})", s.trim()),
    }
}

/// `a*x + b*y + c` over two expression strings, folded when both are numbers.
pub fn affine(x: &str, y: &str, a: f64, b: f64, c: f64) -> String {
    if let (Some(xv), Some(yv)) = (as_num(x), as_num(y)) {
        return n(a * xv + b * yv + c);
    }
    let mut parts: Vec<String> = vec![];
    if a != 0.0 {
        parts.push(format!("({})*{}", n(a), paren(x)));
    }
    if b != 0.0 {
        parts.push(format!("({})*{}", n(b), paren(y)));
    }
    if c != 0.0 || parts.is_empty() {
        parts.push(n(c));
    }
    parts.join("+")
}

// ---------------------------------------------------------------- spaces

/// Where a shape's coordinates live, resolved against the scene.
#[derive(Debug, Clone)]
pub struct Fr {
    /// Axes id the objects go `on` (`canvas` for the canvas frame).
    pub on: String,
    pub canvas: bool,
    /// Visible extent in frame coordinates: [x0, x1], [y0, y1].
    pub xr: [f64; 2],
    pub yr: [f64; 2],
    /// Pixels per frame unit along x and y.
    pub px: [f64; 2],
}

fn viewport(scene: &Value) -> (f64, f64) {
    (scene.pointer("/viewport/w").and_then(Value::as_f64).unwrap_or(1280.0), scene.pointer("/viewport/h").and_then(Value::as_f64).unwrap_or(720.0))
}

/// Resolve `space` ("canvas", absent, or an axes id), creating the hidden canvas frame when needed.
pub fn frame_for(d: &mut Doc, space: Option<&str>) -> Result<Fr> {
    let (w, h) = viewport(&d.scene);
    match resolve_space(&d.scene, space)? {
        Space::Canvas => {
            match find_object(&d.scene, "canvas") {
                None => d.objects_mut().insert(
                    0,
                    json!({"id": "canvas", "label": "Canvas frame (invisible)", "type": "axes",
                        "x_range": [-w, 2.0 * w, 100], "y_range": [-2.0 * h, h, 100], "rect": [-w, -h, 3.0 * w, 3.0 * h], "show": false}),
                ),
                Some(o) if kind_of(o) == "axes" => {}
                Some(o) => return Err(ToolError(format!("the id `canvas` is taken by a {}; rename it so the canvas frame can be created", kind_of(o)))),
            }
            Ok(Fr { on: "canvas".into(), canvas: true, xr: [0.0, w], yr: [-h, 0.0], px: [1.0, 1.0] })
        }
        Space::Axes(id) => {
            let o = find_object(&d.scene, &id).ok_or_else(|| ToolError(format!("unknown space `{id}`")))?;
            let f = |k: &str| -> [f64; 3] {
                let a = o.get(k).and_then(Value::as_array).cloned().unwrap_or_default();
                [0, 1, 2].map(|i| a.get(i).and_then(Value::as_f64).unwrap_or(0.0))
            };
            let (xr, yr) = (f("x_range"), f("y_range"));
            let rect = o.get("rect").and_then(Value::as_array).cloned().unwrap_or_default();
            let rv = |i: usize| rect.get(i).and_then(Value::as_f64).unwrap_or(1.0);
            Ok(Fr { on: id, canvas: false, xr: [xr[0], xr[1]], yr: [yr[0], yr[1]], px: [rv(2) / (xr[1] - xr[0]), rv(3) / (yr[1] - yr[0])] })
        }
    }
}

impl Fr {
    /// Expression pair in frame coordinates.
    pub fn pt(&self, p: &Point, vars: &[String]) -> Result<[String; 2]> {
        let (x, y) = (p[0].to_expr(vars)?, p[1].to_expr(vars)?);
        Ok([x, if self.canvas { neg(&y) } else { y }])
    }

    /// Plain numbers in frame coordinates (for geometry that must be computed).
    pub fn num(&self, p: &Point, what: &str) -> Result<[f64; 2]> {
        let get = |c: &Coord| -> Result<f64> {
            match c {
                Coord::Num(v) if v.is_finite() => Ok(*v),
                Coord::Expr(s) => as_num(s).ok_or_else(|| ToolError(format!("{what} needs plain numbers here, not the expression `{s}`"))),
                _ => Err(ToolError(format!("{what}: coordinate is not a finite number"))),
            }
        };
        let (x, y) = (get(&p[0])?, get(&p[1])?);
        Ok([x, if self.canvas { -y } else { y }])
    }

    pub fn strs(&self, p: [f64; 2]) -> [String; 2] {
        [n(p[0]), n(p[1])]
    }

    /// Frame coordinates back to what the caller wrote (canvas y flips back).
    pub fn user(&self, p: [f64; 2]) -> [f64; 2] {
        [p[0], if self.canvas { -p[1] } else { p[1] }]
    }

    /// Unit vector in frame space pointing along screen px direction (dx, dy), scaled to `len` px.
    pub fn px_vec(&self, dir_frame: [f64; 2], len_px: f64) -> [f64; 2] {
        let (a, b) = (dir_frame[0] * self.px[0], dir_frame[1] * self.px[1]);
        let m = (a * a + b * b).sqrt().max(1e-12);
        [a / m * len_px / self.px[0], b / m * len_px / self.px[1]]
    }
}

pub fn vars(d: &Doc) -> Vec<String> {
    var_names(&d.scene)
}

// ---------------------------------------------------------------- creating objects

fn apply_style(m: &mut Map<String, Value>, style: &StyleArgs, pal: &Palette, warns: &mut Vec<String>) -> Result<()> {
    let kind = m.get("type").and_then(Value::as_str).unwrap_or("").to_string();
    warns.extend(crate::look::relevance_warnings(&kind, m.get("id").and_then(Value::as_str).unwrap_or("the object"), &style.look));
    for (k, v) in style.to_fields(pal)? {
        let ok = match k {
            "fill" | "fill_opacity" => kind == "polygon",
            "width" | "dash" => !matches!(kind.as_str(), "text" | "point" | "group" | "axes" | "icon"),
            _ => true,
        };
        if ok {
            if v.is_null() { m.shift_remove(k); } else { m.insert(k.into(), v); }
        } else if matches!(k, "fill" | "fill_opacity") || (kind == "icon" && matches!(k, "width" | "dash")) {
            let alt = if kind == "icon" { " (use stroke_scale for outline thickness)" } else { "" };
            warns.push(format!("style.{k} has no effect on a {kind}{alt}"));
        }
    }
    Ok(())
}

pub fn exists(d: &Doc, id: &str) -> bool {
    find_object(&d.scene, id).is_some()
}

/// Last end time of any action (where a default reveal goes).
pub fn timeline_end(d: &Doc) -> f64 {
    arr(&d.scene, "timeline").iter().map(|a| crate::scene::action_span(a).1).fold(0.0, f64::max)
}

pub fn push_reveal(d: &mut Doc, id: &str) {
    let dur = if find_object(&d.scene, id).is_some_and(|o| kind_of(o) == "text") { 0.6 } else { 0.8 };
    let start = (timeline_end(d) * 10.0).round() / 10.0;
    let aid = crate::scene::fresh_action_id(&d.scene, &format!("create_{}", id.replace('.', "_")));
    d.timeline_mut().push(json!({"id": aid, "action": "create", "target": id, "start": start, "duration": dur, "ease": "smooth"}));
}

pub fn join_group(d: &mut Doc, group: &str, id: &str) -> Result<()> {
    match find_object(&d.scene, group) {
        Some(g) if kind_of(g) == "group" => {}
        Some(g) => return Err(ToolError(format!("`{group}` is a {}, not a group (see group_create)", kind_of(g)))),
        None => return Err(ToolError(format!("unknown group `{group}` (create it with group_create)"))),
    }
    let g = crate::scene::find_object_mut(&mut d.scene, group).and_then(|g| g.get_mut("children")).and_then(Value::as_array_mut).ok_or("group has no children list")?;
    g.push(json!(id));
    Ok(())
}

/// Check the optional shared args before doing any work.
pub fn check_common(d: &Doc, c: &Common) -> Result<()> {
    if let Some(id) = &c.id {
        check_id(id)?;
        if exists(d, id) {
            return Err(ToolError(format!("id `{id}` already exists (pick another, or object_delete it first)")));
        }
    }
    if let Some(g) = &c.group {
        if find_object(&d.scene, g).is_none_or(|o| kind_of(o) != "group") {
            return Err(ToolError(format!("`{g}` is not an existing group (create it with group_create)")));
        }
    }
    Ok(())
}

/// Add one object. `fields` is an object with `type` and the kind's fields. Returns its id.
/// `inner`: it is part of a bigger shape, so group and reveal are left to the caller.
pub fn add_object(d: &mut Doc, pal: &Palette, c: &Common, prefix: &str, fields: Value, warns: &mut Vec<String>, inner: bool) -> Result<String> {
    check_common(d, c)?;
    let id = c.id.clone().unwrap_or_else(|| d.fresh_id(prefix));
    let mut m = Map::new();
    m.insert("id".into(), json!(id));
    if let Some(l) = &c.label {
        m.insert("label".into(), json!(l));
    }
    if let Value::Object(f) = fields {
        for (k, v) in f {
            m.insert(k, v);
        }
    }
    if let Some(st) = &c.style {
        apply_style(&mut m, st, pal, warns)?;
    }
    d.objects_mut().push(Value::Object(m));
    if !inner {
        if let Some(g) = &c.group {
            join_group(d, g, &id)?;
        }
        if c.reveal == Some(true) {
            push_reveal(d, &id);
        }
    }
    Ok(id)
}

/// An `id` for a part of a bigger shape: `<id>_edge`, falling back to a fresh generated one.
pub fn part_id(d: &Doc, base: &str, suffix: &str) -> String {
    let want = format!("{base}_{suffix}");
    if !exists(d, &want) { want } else { d.fresh_id(&format!("{base}_{suffix}")) }
}

/// Wrap `children` in a new group named like the caller asked, then handle group/reveal.
pub fn finish_group(d: &mut Doc, c: &Common, prefix: &str, children: Vec<String>, warns: &mut Vec<String>, id: String) -> Result<String> {
    let _ = warns;
    let _ = prefix;
    let at = children.iter().filter_map(|ch| arr(&d.scene, "objects").iter().position(|o| obj_id(o) == ch)).min().unwrap_or(d.objects_mut().len());
    d.objects_mut().insert(at, json!({"id": id, "label": c.label, "type": "group", "children": children}));
    if c.label.is_none() {
        if let Some(o) = crate::scene::find_object_mut(&mut d.scene, &id).and_then(Value::as_object_mut) {
            o.shift_remove("label");
        }
    }
    if let Some(g) = &c.group {
        join_group(d, g, &id)?;
    }
    if c.reveal == Some(true) {
        push_reveal(d, &id);
    }
    Ok(id)
}

/// The id a multi-part shape will use for its group.
pub fn want_id(d: &Doc, c: &Common, prefix: &str) -> Result<String> {
    check_common(d, c)?;
    Ok(c.id.clone().unwrap_or_else(|| d.fresh_id(prefix)))
}

pub fn done(summary: String, created: Vec<String>, warns: Vec<String>) -> Outcome {
    Outcome::new(summary).created(created).warnings(warns)
}

/// Style without fill/fill_opacity (for outlines whose fill is a separate part).
pub fn without_fill(c: &Common) -> Common {
    let mut o = c.clone();
    if let Some(s) = &mut o.style {
        s.fill = None;
        s.fill_opacity = None;
    }
    o
}

/// Common args for the parts of a multi-part shape: same style, no id/label/group/reveal.
pub fn part_common(c: &Common, with_fill: bool) -> Common {
    let mut o = if with_fill { c.clone() } else { without_fill(c) };
    o.id = None;
    o.label = None;
    o.group = None;
    o.reveal = None;
    o
}

pub fn pt_json(p: &[String; 2]) -> Value {
    json!([p[0], p[1]])
}

/// Sampled ring of an ellipse as expression-free points (for fills), in frame coordinates.
// mirrors the tool parameter list.
#[allow(clippy::too_many_arguments)]
pub fn ellipse_ring(cx: &str, cy: &str, rx: f64, ry: f64, a0: f64, a1: f64, steps: usize, pie_centre: bool) -> Vec<[String; 2]> {
    let mut out = vec![];
    if pie_centre {
        out.push([cx.to_string(), cy.to_string()]);
    }
    for i in 0..=steps {
        let a = a0 + (a1 - a0) * i as f64 / steps as f64;
        out.push([shift(cx, rx * a.cos()), shift(cy, ry * a.sin())]);
    }
    out
}

// ---------------------------------------------------------------- transforms on existing objects

fn tf_num(v: Option<&Value>) -> Result<Option<f64>> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => as_num(s).map(Some).ok_or_else(|| ToolError(format!("this object's transform uses the expression `{s}`; layout and copy tools only work with static transforms"))),
        Some(Value::Number(x)) => Ok(x.as_f64()),
        Some(_) => Err(ToolError("unexpected transform value".into())),
    }
}

/// The object's `transform` with its translate moved by (dx, dy) scene units.
pub fn transform_moved(o: &Value, dx: f64, dy: f64) -> Result<Value> {
    let mut t = o.get("transform").cloned().unwrap_or_else(|| json!({}));
    let cur = match t.get("translate").and_then(Value::as_array) {
        Some(a) => [tf_num(a.first())?.unwrap_or(0.0), tf_num(a.get(1))?.unwrap_or(0.0)],
        None => [0.0, 0.0],
    };
    t["translate"] = json!([n(cur[0] + dx), n(cur[1] + dy)]);
    Ok(t)
}

/// The object's `transform` with `rad` (counter-clockwise on screen) added to its rotation, about `origin` (canvas units).
pub fn transform_rotated(o: &Value, rad: f64, origin: Option<[f64; 2]>) -> Result<Value> {
    let mut t = o.get("transform").cloned().unwrap_or_else(|| json!({}));
    let cur = tf_num(t.get("rotate"))?.unwrap_or(0.0);
    t["rotate"] = json!(n(cur + rad));
    if let Some(p) = origin {
        t["origin"] = json!([n(p[0]), n(p[1])]);
    }
    Ok(t)
}

/// Run `object_set` (tier 1) from a composite tool.
pub fn nested_set(s: &mut crate::session::Session, caller: &str, id: &str, fields: Value) -> Result<Outcome> {
    crate::registry::call_nested(s, caller, "object_set", json!({"id": id, "fields": fields}))
}
