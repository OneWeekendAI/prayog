//! Tier 2 `conic` (toolset graph): parabola, ellipse and hyperbola on existing axes, in two modes. "conic" draws the curve
//! with its foci, vertices, directrices and asymptotes and an optional point at parameter t with its focal distances
//! (ellipse d1 + d2 = 2a, hyperbola |d1 - d2| = 2a, parabola PF = distance to the directrix). "eccentricity" draws the
//! focus-directrix polar form r = l / (1 + e cos(theta)) with a FIXED semi-latus rectum l and animates e from e0 to e1
//! through a variable, so the curve morphs continuously (circle e = 0, ellipse e < 1, parabola e = 1, hyperbola e > 1).
//! Built ONLY from tier-1 tools (`shape_polyline`, `shape_segment`, `shape_point`, `text_add`, `text_value`,
//! `graph_parametric`, `var_add`, `group_create`, `anim_draw`, `anim_fade_in`, `anim_tween_var`).
//! The geometry is pure functions so other tools can reuse them.
use super::algebra::{line_in_rect, Half};
use super::build::*;
use super::graph_field::axes_of;
use super::linear::{style_json, want_id};
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::{call_nested, ToolDef};
use crate::scene::{action_span, arr};
use crate::session::Session;
use crate::tool;
use serde_json::{json, Map, Value};
use std::f64::consts::PI;

// ---------------------------------------------------------------- pure geometry

fn clean(v: f64) -> f64 {
    let r = (v * 1e9).round() / 1e9;
    if r == 0.0 { 0.0 } else { r }
}

type P2 = [f64; 2];

/// A line through `q` with unit normal `n`: { P : n . (P - q) = 0 }.
#[derive(Debug, Clone, Copy)]
pub struct Line {
    pub q: P2,
    pub n: P2,
}

impl Line {
    pub fn dist(&self, p: P2) -> f64 {
        ((p[0] - self.q[0]) * self.n[0] + (p[1] - self.q[1]) * self.n[1]).abs()
    }
    fn half(&self) -> Half {
        Half { a: self.n[0], b: self.n[1], c: -(self.n[0] * self.q[0] + self.n[1] * self.q[1]), strict: false }
    }
}

#[derive(Debug, Clone)]
pub struct Geo {
    pub kind: String,
    pub centre: P2,
    pub rot: f64,
    /// Semi axes (ellipse: a, b as given; hyperbola: a, b; parabola: 0, 0).
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub e: f64,
    pub p: f64,
    pub foci: Vec<P2>,
    pub vertices: Vec<P2>,
    pub co_vertices: Vec<P2>,
    /// Each directrix paired with the focus it belongs to (same index as `foci`).
    pub directrices: Vec<Line>,
    /// Asymptotes: a point and a unit direction.
    pub asymptotes: Vec<(P2, P2)>,
    pub latus_rectum: f64,
    pub semi_latus: f64,
    /// Local unit vector along the transverse / major axis (0 = x, 1 = y).
    major_is_y: bool,
}

impl Geo {
    pub fn world(&self, l: P2) -> P2 {
        let (s, c) = self.rot.sin_cos();
        [self.centre[0] + c * l[0] - s * l[1], self.centre[1] + s * l[0] + c * l[1]]
    }
    fn dir(&self, l: P2) -> P2 {
        let (s, c) = self.rot.sin_cos();
        [c * l[0] - s * l[1], s * l[0] + c * l[1]]
    }
    /// The curve point at parameter t (ellipse: (a cos t, b sin t); hyperbola branch sg = +-1: (sg a cosh t, b sinh t);
    /// parabola y^2 = 4 p x: (p t^2, 2 p t)), in world coordinates.
    pub fn point(&self, t: f64, branch: f64) -> P2 {
        self.world(match self.kind.as_str() {
            "ellipse" => [self.a * t.cos(), self.b * t.sin()],
            "hyperbola" => [branch.signum() * self.a * t.cosh(), self.b * t.sinh()],
            _ => [self.p * t * t, 2.0 * self.p * t],
        })
    }
}

fn unit(v: P2) -> P2 {
    let m = v[0].hypot(v[1]);
    [v[0] / m, v[1] / m]
}

/// The conic from its shape numbers. `kind`: "ellipse" (a, b: either may be larger; a circle when equal),
/// "hyperbola" (x^2/a^2 - y^2/b^2 = 1 before rotation) or "parabola" (y^2 = 4 p x, vertex at the centre, p < 0 opens left).
pub fn build(kind: &str, centre: P2, a: f64, b: f64, p: f64, rot_deg: f64) -> Result<Geo> {
    let rot = rot_deg.to_radians();
    let mut g = Geo { kind: kind.into(), centre, rot, a, b, c: 0.0, e: 0.0, p: 0.0, foci: vec![], vertices: vec![], co_vertices: vec![], directrices: vec![], asymptotes: vec![], latus_rectum: 0.0, semi_latus: 0.0, major_is_y: false };
    match kind {
        "ellipse" => {
            if !(a > 0.0 && b > 0.0 && a.is_finite() && b.is_finite()) {
                return Err("an ellipse needs a > 0 and b > 0".into());
            }
            let (maj, min) = (a.max(b), a.min(b));
            g.major_is_y = b > a;
            let u = if g.major_is_y { [0.0, 1.0] } else { [1.0, 0.0] };
            let v = [u[1], u[0]];
            g.c = (maj * maj - min * min).sqrt();
            if g.c < 1e-12 * maj {
                g.c = 0.0;
            }
            g.e = g.c / maj;
            g.foci = if g.c == 0.0 { vec![g.world([0.0, 0.0])] } else { vec![g.world([g.c * u[0], g.c * u[1]]), g.world([-g.c * u[0], -g.c * u[1]])] };
            g.vertices = vec![g.world([maj * u[0], maj * u[1]]), g.world([-maj * u[0], -maj * u[1]])];
            g.co_vertices = vec![g.world([min * v[0], min * v[1]]), g.world([-min * v[0], -min * v[1]])];
            if g.c > 0.0 {
                let d = maj / g.e;
                let n = unit(g.dir(u));
                g.directrices = vec![Line { q: g.world([d * u[0], d * u[1]]), n }, Line { q: g.world([-d * u[0], -d * u[1]]), n }];
            }
            g.latus_rectum = 2.0 * min * min / maj;
            g.semi_latus = min * min / maj;
        }
        "hyperbola" => {
            if !(a > 0.0 && b > 0.0 && a.is_finite() && b.is_finite()) {
                return Err("a hyperbola needs a > 0 and b > 0".into());
            }
            g.c = (a * a + b * b).sqrt();
            g.e = g.c / a;
            g.foci = vec![g.world([g.c, 0.0]), g.world([-g.c, 0.0])];
            g.vertices = vec![g.world([a, 0.0]), g.world([-a, 0.0])];
            g.co_vertices = vec![g.world([0.0, b]), g.world([0.0, -b])];
            let n = unit(g.dir([1.0, 0.0]));
            let d = a / g.e;
            g.directrices = vec![Line { q: g.world([d, 0.0]), n }, Line { q: g.world([-d, 0.0]), n }];
            g.asymptotes = vec![(centre, unit(g.dir([a, b]))), (centre, unit(g.dir([a, -b])))];
            g.latus_rectum = 2.0 * b * b / a;
            g.semi_latus = b * b / a;
        }
        "parabola" => {
            if !(p.is_finite() && p != 0.0) {
                return Err("a parabola needs p != 0 (the distance from vertex to focus)".into());
            }
            g.p = p;
            g.e = 1.0;
            g.foci = vec![g.world([p, 0.0])];
            g.vertices = vec![centre];
            g.directrices = vec![Line { q: g.world([-p, 0.0]), n: unit(g.dir([1.0, 0.0])) }];
            g.latus_rectum = 4.0 * p.abs();
            g.semi_latus = 2.0 * p.abs();
        }
        _ => return Err(ToolError(format!("unknown kind `{kind}` (parabola, ellipse or hyperbola)"))),
    }
    Ok(g)
}

/// A distance for a label: two decimals, trailing zeros dropped.
fn n2(v: f64) -> String {
    n((v * 100.0).round() / 100.0)
}

fn dist(a: P2, b: P2) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The conic r = l / (1 + e cos(theta)) with its focus at `focus`, pericentre toward +x, as data:
/// kind, e, l, a, b, c, centre, foci, directrices (x values), vertices, pericentre / apocentre distances, latus rectum.
pub fn polar_conic(e: f64, l: f64, focus: P2) -> Value {
    let [fx, fy] = focus;
    let kind = if e < 1e-12 { "circle" } else if (e - 1.0).abs() < 1e-12 { "parabola" } else if e < 1.0 { "ellipse" } else { "hyperbola" };
    let peri = l / (1.0 + e);
    let mut v = json!({"kind": kind, "e": e, "l": l, "latus_rectum": 2.0 * l, "perihelion": clean(peri), "focus": focus});
    if kind == "parabola" {
        v["p"] = json!(clean(l / 2.0));
        v["a"] = Value::Null;
        v["b"] = Value::Null;
        v["c"] = Value::Null;
        v["centre"] = Value::Null;
        v["foci"] = json!([focus]);
        v["directrices"] = json!([clean(fx + l)]);
        v["vertices"] = json!([[clean(fx + peri), fy]]);
        v["aphelion"] = Value::Null;
        return v;
    }
    let a = (l / (1.0 - e * e)).abs();
    let b = l / (1.0 - e * e).abs().sqrt();
    let c = e * a;
    v["a"] = json!(clean(a));
    v["b"] = json!(clean(b));
    v["c"] = json!(clean(c));
    if e < 1.0 {
        v["centre"] = json!([clean(fx - c), fy]);
        v["foci"] = json!([[fx, fy], [clean(fx - 2.0 * c), fy]]);
        v["vertices"] = json!([[clean(fx + peri), fy], [clean(fx - 2.0 * c - peri), fy]]);
        v["aphelion"] = json!(clean(l / (1.0 - e)));
        v["directrices"] = if c > 1e-12 { json!([clean(fx + l / e), clean(fx - 2.0 * c - l / e)]) } else { json!([]) };
    } else {
        v["centre"] = json!([clean(fx + c), fy]);
        v["foci"] = json!([[fx, fy], [clean(fx + 2.0 * c), fy]]);
        v["vertices"] = json!([[clean(fx + peri), fy], [clean(fx + 2.0 * c - peri), fy]]);
        v["aphelion"] = Value::Null;
        v["directrices"] = json!([clean(fx + l / e), clean(fx + 2.0 * c - l / e)]);
    }
    v
}

/// Polyline pieces of a parametric curve cut at the rectangle (crossings found by bisection).
pub fn trace(f: &dyn Fn(f64) -> P2, t0: f64, t1: f64, n: usize, xr: [f64; 2], yr: [f64; 2]) -> Vec<Vec<P2>> {
    let inside = |p: P2| p[0].is_finite() && p[1].is_finite() && p[0] >= xr[0] && p[0] <= xr[1] && p[1] >= yr[0] && p[1] <= yr[1];
    let edge = |tin: f64, tout: f64| {
        let (mut a, mut b) = (tin, tout);
        for _ in 0..50 {
            let m = 0.5 * (a + b);
            if inside(f(m)) {
                a = m;
            } else {
                b = m;
            }
        }
        f(a)
    };
    let (mut runs, mut cur): (Vec<Vec<P2>>, Vec<P2>) = (vec![], vec![]);
    let mut prev: Option<(f64, bool)> = None;
    for i in 0..=n {
        let t = t0 + (t1 - t0) * i as f64 / n as f64;
        let p = f(t);
        let ins = inside(p);
        if let Some((pt, pi)) = prev {
            if pi && !ins {
                cur.push(edge(pt, t));
                runs.push(std::mem::take(&mut cur));
            } else if !pi && ins {
                cur.push(edge(t, pt));
            }
        }
        if ins {
            cur.push(p);
        }
        prev = Some((t, ins));
    }
    if cur.len() >= 2 {
        runs.push(cur);
    }
    runs.retain(|r| r.len() >= 2);
    runs
}

// ---------------------------------------------------------------- args

shape_args!(
    ConicArgs {
        /// The axes to draw on (made with layout_axes).
        axes: String,
        /// "conic" (default) or "eccentricity" (animate e through the focus-directrix polar form).
        mode: Option<String>,
        /// conic: "parabola", "ellipse" or "hyperbola".
        kind: Option<String>,
        /// conic: centre of an ellipse / hyperbola, vertex of a parabola (default [0, 0]).
        centre: Option<[f64; 2]>,
        /// ellipse / hyperbola semi axes (hyperbola x^2/a^2 - y^2/b^2 = 1 before `rotation`; an ellipse with b > a is tall).
        a: Option<f64>,
        b: Option<f64>,
        /// parabola y^2 = 4 p x: distance vertex to focus (p < 0 opens to the left).
        p: Option<f64>,
        /// parabola: the focus as a point instead of `p` (the vertex is `centre`; the axis runs from the vertex through it).
        focus: Option<[f64; 2]>,
        /// conic: rotation in degrees (counter-clockwise about the centre / vertex), default 0.
        rotation: Option<f64>,
        /// conic: also draw a point at parameter t with its focal-distance segments. ellipse (a cos t, b sin t) t in
        /// radians; hyperbola (+-a cosh t, b sinh t); parabola (p t^2, 2 p t).
        t: Option<f64>,
        /// hyperbola: +1 (default) or -1, the branch of the point at t.
        branch: Option<i32>,
        /// conic: draw the foci (default true).
        foci: Option<bool>,
        /// conic: draw the vertices (default true).
        vertices: Option<bool>,
        /// conic: draw the directrices (default true).
        directrices: Option<bool>,
        /// conic: draw the hyperbola asymptotes (default true).
        asymptotes: Option<bool>,
        /// conic: write labels (F, directrix equation, distances) (default true).
        labels: Option<bool>,
        /// eccentricity: start and end eccentricity (e1 omitted = a still frame at e0), 0 <= e <= 10.
        e0: Option<f64>,
        e1: Option<f64>,
        /// eccentricity: the fixed semi-latus rectum l of r = l / (1 + e cos(theta)) (default 2).
        l: Option<f64>,
        /// eccentricity: the variable driven (default `<id>_e`); animate it elsewhere with anim_tween_var too.
        var: Option<String>,
        /// eccentricity: seconds of the morph (default 5).
        duration: Option<f64>,
        /// eccentricity: the angle in degrees of the point showing PF = e d (default 60).
        angle: Option<f64>,
        /// Scene time the animation starts (default: after everything so far).
        begin: Option<f64>,
    }
);

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("conic", "graph", 2, "A conic on existing axes, by `mode`. \"conic\" (default): kind \"ellipse\" (a, b, centre), \"hyperbola\" (a, b: x^2/a^2 - y^2/b^2 = 1) or \"parabola\" (p, or `focus`; y^2 = 4 p x), optional `rotation` in degrees. Draws the curve (cut at the axes), foci F, vertices, directrices (ellipse and hyperbola x = +-a/e, parabola x = -p) and the hyperbola asymptotes; `t` adds a point with its focal-distance segments labelled (ellipse d1 + d2 = 2a, hyperbola |d1 - d2| = 2a, parabola PF = distance to the directrix). Returns data {kind, e, a, b, c, p, centre, foci, vertices, co_vertices, directrices:[{point, normal, x|y when axis-aligned}], asymptotes, latus_rectum, point:{t, at, d1, d2, sum, difference, focus_distance, directrix_distance}}. \"eccentricity\": the focus-directrix curve r = l / (1 + e cos(theta)) with fixed semi-latus rectum l and the focus at `focus` (default the axes' [0, 0]), e animated from e0 to e1 through a variable (e = 0 circle, e < 1 ellipse, e = 1 parabola, e > 1 hyperbola), with the moving directrix x = l / e, the vertex, a point at `angle` with live PF and e*d readouts (equal: PF = e d) and a live e readout; returns data {e0, e1, l, var, states:[the conic at e0 and e1: kind, a, b, c, foci, directrices, vertices, perihelion, aphelion, latus_rectum]}. Ids: <id>_curve (<id>_curve1 / 2 for pieces) / <id>_f1 / <id>_f2 / <id>_v<k> / <id>_dir<k> / <id>_asym<k> / <id>_pt / <id>_d1 / <id>_d2 (conic), <id>_curve / <id>_dir / <id>_focus / <id>_peri / <id>_pf / <id>_pd / <id>_eval (eccentricity) with labels <id>_<name>_t; the whole drawing is group <id>.", ConicArgs, r#"{"axes":"ax1","kind":"ellipse","a":5,"b":3,"t":1}"#, conic)]
}

// ---------------------------------------------------------------- helpers

struct Maker<'a> {
    ids: Vec<String>,
    caller: &'a str,
}
impl Maker<'_> {
    fn make(&mut self, s: &mut Session, tool: &str, id: String, mut args: Value) -> Result<()> {
        args["id"] = json!(id);
        call_nested(s, self.caller, tool, args)?;
        self.ids.push(id);
        Ok(())
    }
    fn anim(&self, s: &mut Session, tool: &str, target: &str, start: f64, dur: f64) -> Result<()> {
        call_nested(s, self.caller, tool, json!({"target": target, "start": (start * 1000.0).round() / 1000.0, "duration": (dur * 1000.0).round() / 1000.0}))?;
        Ok(())
    }
}

fn timeline_end_of(scene: &Value) -> f64 {
    arr(scene, "timeline").iter().map(|a| action_span(a).1).fold(0.0, f64::max)
}

fn pj(p: P2) -> Value {
    json!([clean(p[0]), clean(p[1])])
}

fn user_color(user: &Map<String, Value>, dflt: &str) -> Value {
    user.get("color").cloned().unwrap_or(json!(dflt))
}

fn finish(s: &mut Session, mk: Maker, c: &Common, base: &str, summary: String, data: Value) -> Result<Outcome> {
    if mk.ids.is_empty() {
        return Err("nothing to draw".into());
    }
    let mut g = json!({"ids": mk.ids, "id": base});
    if let Some(l) = &c.label {
        g["label"] = json!(l);
    }
    if let Some(gr) = &c.group {
        g["group"] = json!(gr);
    }
    if let Some(rv) = c.reveal {
        g["reveal"] = json!(rv);
    }
    let o = call_nested(s, mk.caller, "group_create", g)?;
    let mut out = Outcome::new(format!("{summary} as group `{base}`")).created(o.created);
    out.data = data;
    Ok(out)
}

// ---------------------------------------------------------------- entry

fn conic(s: &mut Session, a: ConicArgs) -> Result<Outcome> {
    if let Some(t) = a.begin.filter(|t| !(t.is_finite() && *t >= 0.0)) {
        return Err(ToolError(format!("begin {t} must be a time >= 0")));
    }
    match a.mode.as_deref().unwrap_or("conic") {
        "conic" => static_conic(s, a),
        "eccentricity" => eccentricity(s, a),
        m => Err(ToolError(format!("unknown mode `{m}` (conic or eccentricity)"))),
    }
}

fn t_begin(s: &Session, a: &ConicArgs) -> f64 {
    a.begin.unwrap_or_else(|| (timeline_end_of(s.scene()) * 100.0).round() / 100.0)
}

fn axis_aligned(n: P2) -> Option<&'static str> {
    if n[1].abs() < 1e-9 {
        Some("x")
    } else if n[0].abs() < 1e-9 {
        Some("y")
    } else {
        None
    }
}

fn line_json(l: &Line) -> Value {
    let mut v = json!({"point": pj(l.q), "normal": [clean(l.n[0]), clean(l.n[1])]});
    match axis_aligned(l.n) {
        Some("x") => v["x"] = json!(clean(l.q[0])),
        Some(_) => v["y"] = json!(clean(l.q[1])),
        None => {}
    }
    v
}

fn line_label(l: &Line) -> String {
    match axis_aligned(l.n) {
        Some("x") => format!("x = {}", n(clean(l.q[0]))),
        Some(_) => format!("y = {}", n(clean(l.q[1]))),
        None => "directrix".into(),
    }
}

// ---------------------------------------------------------------- conic mode

fn static_conic(s: &mut Session, a: ConicArgs) -> Result<Outcome> {
    for bad in [("e0", a.e0.is_some()), ("e1", a.e1.is_some()), ("l", a.l.is_some()), ("var", a.var.is_some()), ("duration", a.duration.is_some()), ("angle", a.angle.is_some())] {
        if bad.1 {
            return Err(ToolError(format!("`{}` is only for mode \"eccentricity\"", bad.0)));
        }
    }
    let kind = a.kind.clone().ok_or("conic needs `kind` (parabola, ellipse or hyperbola)")?;
    let centre = a.centre.unwrap_or([0.0, 0.0]);
    let (mut rot, mut p) = (a.rotation.unwrap_or(0.0), a.p.unwrap_or(0.0));
    if kind == "parabola" {
        if let Some(f) = a.focus {
            if a.p.is_some() || a.rotation.is_some() {
                return Err("give the parabola's `focus` point OR `p` (and `rotation`), not both".into());
            }
            p = dist(f, centre);
            rot = (f[1] - centre[1]).atan2(f[0] - centre[0]).to_degrees();
            if p < 1e-12 {
                return Err("the focus must differ from the vertex".into());
            }
        } else if a.p.is_none() {
            return Err("a parabola needs `p` (vertex to focus distance) or `focus`".into());
        }
        if a.a.is_some() || a.b.is_some() {
            return Err("a parabola takes `p`, not a and b".into());
        }
    } else {
        if a.p.is_some() || a.focus.is_some() {
            return Err("`p` and `focus` are for a parabola".into());
        }
        if a.a.is_none() || a.b.is_none() {
            return Err(ToolError(format!("{kind} needs `a` and `b`")));
        }
    }
    if !(rot.is_finite() && centre[0].is_finite() && centre[1].is_finite()) {
        return Err("centre and rotation must be finite".into());
    }
    let g = build(&kind, centre, a.a.unwrap_or(0.0), a.b.unwrap_or(0.0), p, rot)?;
    let c = a.common();
    let base = want_id(s, &c, "conic")?;
    let (xr, yr) = axes_of(s.doc(), &a.axes)?;
    let (xs, ys) = (xr[1] - xr[0], yr[1] - yr[0]);
    let branch = match a.branch {
        None | Some(1) => 1.0,
        Some(-1) => -1.0,
        Some(b) => return Err(ToolError(format!("branch {b} must be 1 or -1"))),
    };
    if a.branch.is_some() && kind != "hyperbola" {
        return Err("`branch` is for a hyperbola".into());
    }
    if a.asymptotes == Some(true) && kind != "hyperbola" {
        return Err("asymptotes exist only for a hyperbola".into());
    }
    let user = style_json(&a.style);
    let labels = a.labels != Some(false);
    let t0 = t_begin(s, &a);
    // the curve pieces
    let far = dist(g.centre, [xr[0], yr[0]]).max(dist(g.centre, [xr[1], yr[1]])).max(dist(g.centre, [xr[0], yr[1]])).max(dist(g.centre, [xr[1], yr[0]])) * 2.0 + xs + ys;
    let mut pieces: Vec<Vec<P2>> = vec![];
    match kind.as_str() {
        "ellipse" => pieces.extend(trace(&|t| g.point(t, 1.0), 0.0, 2.0 * PI, 720, xr, yr)),
        "hyperbola" => {
            let tm = (2.0 * far / g.a.min(g.b)).asinh() + 0.5;
            for br in [1.0, -1.0] {
                pieces.extend(trace(&|t| g.point(t, br), -tm, tm, 2400, xr, yr));
            }
        }
        _ => {
            let pa = g.p.abs();
            let tm = (far / pa).sqrt().min(far / (2.0 * pa));
            pieces.extend(trace(&|t| g.point(t, 1.0), -tm, tm, 1600, xr, yr));
        }
    }
    if pieces.is_empty() {
        return Err("the conic does not pass through the axes range".into());
    }
    // the point at t
    let pt = a.t.map(|t| (t, g.point(t, branch)));
    let in_view = |p: P2| p[0] >= xr[0] && p[0] <= xr[1] && p[1] >= yr[0] && p[1] <= yr[1];
    let mut warns = vec![];
    if let Some((_, p)) = pt {
        if !in_view(p) {
            warns.push("the point at t lies outside the axes range".to_string());
        }
    }
    let point_data = pt.map(|(t, p)| {
        let d1 = dist(p, g.foci[0]);
        let mut v = json!({"t": t, "at": pj(p), "d1": clean(d1)});
        if g.kind == "parabola" {
            let dd = g.directrices[0].dist(p);
            v["focus_distance"] = json!(clean(d1));
            v["directrix_distance"] = json!(clean(dd));
            v["ratio"] = json!(clean(d1 / dd));
        } else if g.c > 0.0 {
            let d2 = dist(p, g.foci[1]);
            v["d2"] = json!(clean(d2));
            v["sum"] = json!(clean(d1 + d2));
            v["difference"] = json!(clean((d1 - d2).abs()));
            let k = if g.kind == "hyperbola" { if branch > 0.0 { 0 } else { 1 } } else { 0 };
            let dd = g.directrices[k].dist(p);
            v["directrix_distance"] = json!(clean(dd));
            v["ratio"] = json!(clean(dist(p, g.foci[k]) / dd));
        } else {
            v["d2"] = json!(clean(d1));
            v["sum"] = json!(clean(2.0 * d1));
        }
        v
    });
    let draw_foci = a.foci != Some(false);
    let draw_vertices = a.vertices != Some(false);
    let draw_dirs = a.directrices != Some(false);
    let draw_asym = a.asymptotes != Some(false);
    let out = s.batch("conic", |s| {
        let mut mk = Maker { ids: vec![], caller: "conic" };
        let mut st = Map::new();
        st.insert("color".into(), user_color(&user, "a"));
        st.insert("width".into(), user.get("width").cloned().unwrap_or(json!(4)));
        let mut t = t0;
        let np = pieces.len();
        for (k, pc) in pieces.iter().enumerate() {
            let id = if np == 1 { format!("{base}_curve") } else { format!("{base}_curve{}", k + 1) };
            mk.make(s, "shape_polyline", id.clone(), json!({"points": pc.iter().map(|p| pj(*p)).collect::<Vec<_>>(), "space": a.axes, "style": st}))?;
            mk.anim(s, "anim_draw", &id, t, 1.2)?;
        }
        t += 1.3;
        if draw_asym {
            for (k, (q, d)) in g.asymptotes.iter().enumerate() {
                let h = Half { a: -d[1], b: d[0], c: -(-d[1] * q[0] + d[0] * q[1]), strict: false };
                if let Some((p1, p2)) = line_in_rect(&h, xr, yr) {
                    let id = format!("{base}_asym{}", k + 1);
                    mk.make(s, "shape_segment", id.clone(), json!({"from": pj(p1), "to": pj(p2), "space": a.axes, "style": {"color": "muted", "width": 2, "dash": "dashed"}}))?;
                    mk.anim(s, "anim_draw", &id, t, 0.6)?;
                }
            }
        }
        if draw_dirs {
            for (k, l) in g.directrices.iter().enumerate() {
                if let Some((p1, p2)) = line_in_rect(&l.half(), xr, yr) {
                    let id = format!("{base}_dir{}", k + 1);
                    mk.make(s, "shape_segment", id.clone(), json!({"from": pj(p1), "to": pj(p2), "space": a.axes, "style": {"color": "f", "width": 2.5, "dash": "dashed"}}))?;
                    mk.anim(s, "anim_draw", &id, t, 0.6)?;
                    if labels {
                        let low = if p1[1] <= p2[1] { p1 } else { p2 };
                        let side = if l.q[0] >= g.centre[0] { 1.0 } else { -1.0 };
                        let lid = format!("{base}_dir{}_t", k + 1);
                        mk.make(s, "text_add", lid.clone(), json!({"text": line_label(l), "at": pj([low[0] + side * xs * 0.012, low[1] + ys * 0.05]), "space": a.axes, "size": 22, "align": if side > 0.0 { "left" } else { "right" }, "style": {"color": "f"}}))?;
                        mk.anim(s, "anim_fade_in", &lid, t, 0.5)?;
                    }
                }
            }
        }
        t += 0.7;
        if draw_foci {
            for (k, f) in g.foci.iter().enumerate() {
                let id = format!("{base}_f{}", k + 1);
                mk.make(s, "shape_point", id.clone(), json!({"at": pj(*f), "space": a.axes, "radius": 7, "style": {"color": "warn"}}))?;
                mk.anim(s, "anim_fade_in", &id, t, 0.4)?;
                if labels {
                    let name = if g.foci.len() == 1 { "F".to_string() } else { format!("F{}", k + 1) };
                    // step aside from the focal-distance segment that ends here
                    let shift = pt.map(|(_, p)| if f[0] >= p[0] { 1.0 } else { -1.0 } * xs * 0.025).unwrap_or(0.0);
                    let lid = format!("{base}_f{}_t", k + 1);
                    mk.make(s, "text_add", lid.clone(), json!({"text": name, "at": pj([f[0] + shift, f[1] + ys * 0.045]), "space": a.axes, "size": 24, "style": {"color": "warn"}}))?;
                    mk.anim(s, "anim_fade_in", &lid, t, 0.4)?;
                }
            }
        }
        if draw_vertices {
            for (k, v) in g.vertices.iter().chain(g.co_vertices.iter()).enumerate() {
                let id = format!("{base}_v{}", k + 1);
                mk.make(s, "shape_point", id.clone(), json!({"at": pj(*v), "space": a.axes, "radius": 5, "style": {"color": "primary"}}))?;
                mk.anim(s, "anim_fade_in", &id, t, 0.4)?;
            }
        }
        t += 0.6;
        // the legend's left edge: the top-left corner, moved right of a vertical directrix that would cross it
        let mut legend_x = xr[0] + xs * 0.03;
        if draw_dirs {
            for l in &g.directrices {
                if axis_aligned(l.n) == Some("x") && l.q[0] > legend_x - xs * 0.02 && l.q[0] < legend_x + xs * 0.2 {
                    legend_x = l.q[0] + xs * 0.012;
                }
            }
        }
        if let Some((_, p)) = pt.filter(|(_, p)| in_view(*p)) {
            let fi = if g.kind == "hyperbola" && branch < 0.0 { 1 } else { 0 };
            let mut segs: Vec<(String, P2, &str, String)> = vec![];
            if g.kind == "parabola" {
                let l = &g.directrices[0];
                let foot = [p[0] - l.n[0] * ((p[0] - l.q[0]) * l.n[0] + (p[1] - l.q[1]) * l.n[1]), p[1] - l.n[1] * ((p[0] - l.q[0]) * l.n[0] + (p[1] - l.q[1]) * l.n[1])];
                segs.push((format!("{base}_d1"), g.foci[0], "good", format!("PF = {}", n2(dist(p, g.foci[0])))));
                segs.push((format!("{base}_d2"), foot, "d", format!("d = {}", n2(l.dist(p)))));
            } else {
                let fo: Vec<P2> = if g.foci.len() == 2 { vec![g.foci[fi], g.foci[1 - fi]] } else { vec![g.foci[0], g.foci[0]] };
                segs.push((format!("{base}_d1"), fo[0], "good", format!("d1 = {}", n2(dist(p, fo[0])))));
                segs.push((format!("{base}_d2"), fo[1], "d", format!("d2 = {}", n2(dist(p, fo[1])))));
            }
            for (li, (id, from, col, text)) in segs.iter().enumerate() {
                mk.make(s, "shape_segment", id.clone(), json!({"from": pj(*from), "to": pj(p), "space": a.axes, "style": {"color": col, "width": 3}}))?;
                mk.anim(s, "anim_draw", id, t, 0.6)?;
                if labels {
                    // a colour-keyed legend in the top-left corner (a label on the segment would sit on the curve)
                    let lid = format!("{id}_t");
                    mk.make(s, "text_add", lid.clone(), json!({"text": text, "at": pj([legend_x, yr[1] - ys * (0.06 + 0.075 * li as f64)]), "space": a.axes, "size": 24, "align": "left", "style": {"color": col}}))?;
                    mk.anim(s, "anim_fade_in", &lid, t + 0.3, 0.5)?;
                }
            }
            let id = format!("{base}_pt");
            mk.make(s, "shape_point", id.clone(), json!({"at": pj(p), "space": a.axes, "radius": 8, "style": {"color": "accent"}}))?;
            mk.anim(s, "anim_fade_in", &id, t, 0.4)?;
            if labels {
                let rel = match g.kind.as_str() {
                    "ellipse" => Some(format!("d1 + d2 = {}", n(clean(2.0 * g.a.max(g.b))))),
                    "hyperbola" => Some(format!("|d1 - d2| = {}", n(clean(2.0 * g.a)))),
                    _ => Some(format!("PF = d = {}", n(clean(dist(p, g.foci[0]))))),
                };
                if let Some(txt) = rel.filter(|_| g.kind != "parabola") {
                    let id = format!("{base}_rel_t");
                    mk.make(s, "text_add", id.clone(), json!({"text": txt, "at": pj([legend_x, yr[1] - ys * 0.21]), "space": a.axes, "size": 24, "align": "left", "style": {"color": "accent"}}))?;
                    mk.anim(s, "anim_fade_in", &id, t + 0.3, 0.5)?;
                }
            }
            t += 0.9;
        }
        let summary = format!("{kind}{}, e = {}", if g.kind == "ellipse" && g.c == 0.0 { " (circle)" } else { "" }, n(clean(g.e)));
        let data = json!({
            "kind": g.kind,
            "centre": pj(g.centre),
            "rotation": a.rotation.unwrap_or(rot),
            "a": if g.kind == "parabola" { Value::Null } else { json!(g.a) },
            "b": if g.kind == "parabola" { Value::Null } else { json!(g.b) },
            "c": if g.kind == "parabola" { Value::Null } else { json!(clean(g.c)) },
            "e": clean(g.e),
            "p": if g.kind == "parabola" { json!(clean(g.p)) } else { Value::Null },
            "foci": g.foci.iter().map(|f| pj(*f)).collect::<Vec<_>>(),
            "vertices": g.vertices.iter().map(|f| pj(*f)).collect::<Vec<_>>(),
            "co_vertices": g.co_vertices.iter().map(|f| pj(*f)).collect::<Vec<_>>(),
            "directrices": g.directrices.iter().map(line_json).collect::<Vec<_>>(),
            "asymptotes": g.asymptotes.iter().map(|(q, d)| json!({"point": pj(*q), "direction": [clean(d[0]), clean(d[1])]})).collect::<Vec<_>>(),
            "latus_rectum": clean(g.latus_rectum),
            "semi_latus_rectum": clean(g.semi_latus),
            "point": point_data,
            "start": t0,
            "end": t + 0.3,
        });
        finish(s, mk, &c, &base, summary, data)
    })?;
    let mut out = out;
    out.warnings.extend(warns);
    Ok(out)
}

// ---------------------------------------------------------------- eccentricity mode

fn eccentricity(s: &mut Session, a: ConicArgs) -> Result<Outcome> {
    for bad in [("kind", a.kind.is_some()), ("centre", a.centre.is_some()), ("a", a.a.is_some()), ("b", a.b.is_some()), ("p", a.p.is_some()), ("rotation", a.rotation.is_some()), ("t", a.t.is_some()), ("branch", a.branch.is_some())] {
        if bad.1 {
            return Err(ToolError(format!("`{}` is only for mode \"conic\"", bad.0)));
        }
    }
    let e0 = a.e0.ok_or("eccentricity needs `e0` (and usually `e1`)")?;
    let e1 = a.e1.unwrap_or(e0);
    let l = a.l.unwrap_or(2.0);
    for (name, v) in [("e0", e0), ("e1", e1)] {
        if !(v.is_finite() && (0.0..=10.0).contains(&v)) {
            return Err(ToolError(format!("{name} = {v} must be between 0 and 10")));
        }
    }
    if !(l.is_finite() && l > 0.0) {
        return Err("l (the semi-latus rectum) must be > 0".into());
    }
    let dur = a.duration.unwrap_or(5.0);
    if !(dur.is_finite() && (0.1..=120.0).contains(&dur)) {
        return Err("duration must be between 0.1 and 120 seconds".into());
    }
    let focus = a.focus.unwrap_or([0.0, 0.0]);
    let c = a.common();
    let base = want_id(s, &c, "conic")?;
    let (xr, yr) = axes_of(s.doc(), &a.axes)?;
    let (xs, ys) = (xr[1] - xr[0], yr[1] - yr[0]);
    let var = a.var.clone().unwrap_or_else(|| format!("{base}_e"));
    let th = a.angle.unwrap_or(60.0).to_radians();
    if a.angle.is_some_and(|d| !d.is_finite()) {
        return Err("angle must be finite".into());
    }
    let emax = e0.max(e1);
    if 1.0 + emax * th.cos() < 0.05 {
        return Err(ToolError(format!("the point at angle {} deg runs off to infinity for e = {}; choose a smaller angle", n(th.to_degrees()), n(emax))));
    }
    let user = style_json(&a.style);
    let t0 = t_begin(s, &a);
    // the farthest the curve may reach from the focus (keeps hyperbola / parabola arms finite)
    let rr = [[xr[0], yr[0]], [xr[1], yr[0]], [xr[0], yr[1]], [xr[1], yr[1]]].iter().map(|p| dist(*p, focus)).fold(0.0, f64::max) * 1.05;
    let (fx, fy) = (n(focus[0]), n(focus[1]));
    // the readouts go below the axes box (canvas space), clear of the moving curve and directrix
    let rc: [f64; 4] = crate::scene::find_object(s.scene(), &a.axes)
        .and_then(|o| o.get("rect"))
        .and_then(Value::as_array)
        .and_then(|r| if r.len() == 4 { Some([r[0].as_f64()?, r[1].as_f64()?, r[2].as_f64()?, r[3].as_f64()?]) } else { None })
        .ok_or("the axes have no rect")?;
    let e = &var;
    let smax = format!("acos(max(-1, ({}/{} - 1)/max({e}, 0.000001)))", n(l), n(rr));
    let ls = n(l);
    let denom = format!("(1+{e}*cos(s))");
    let states: Vec<Value> = if e0 == e1 { vec![polar_conic(e0, l, focus)] } else { vec![polar_conic(e0, l, focus), polar_conic(e1, l, focus)] };
    let moving = e0 != e1;
    let out = s.batch("conic", |s| {
        let mut mk = Maker { ids: vec![], caller: "conic" };
        call_nested(s, "conic", "var_add", json!({"name": var, "value": e0}))?;
        let mut st = Map::new();
        st.insert("color".into(), user_color(&user, "a"));
        st.insert("width".into(), user.get("width").cloned().unwrap_or(json!(4)));
        mk.make(s, "graph_parametric", format!("{base}_curve"), json!({"on": a.axes, "x": format!("{fx} + {ls}*cos(s)/{denom}"), "y": format!("{fy} + {ls}*sin(s)/{denom}"), "s_range": [format!("-{smax}"), smax], "style": st}))?;
        mk.anim(s, "anim_draw", &format!("{base}_curve"), t0, 1.0)?;
        // the directrix x = l / e (moves with e), clamped far away at tiny e
        mk.make(s, "graph_parametric", format!("{base}_dir"), json!({"on": a.axes, "x": format!("{fx} + min({ls}/max({e}, 0.05), 1000)"), "y": "s", "s_range": [n(yr[0]), n(yr[1])], "style": {"color": "f", "width": 2.5, "dash": "dashed"}}))?;
        mk.anim(s, "anim_fade_in", &format!("{base}_dir"), t0 + 0.3, 0.6)?;
        mk.make(s, "shape_point", format!("{base}_focus"), json!({"at": [focus[0], focus[1]], "space": a.axes, "radius": 7, "style": {"color": "warn"}}))?;
        mk.anim(s, "anim_fade_in", &format!("{base}_focus"), t0 + 0.6, 0.4)?;
        mk.make(s, "text_add", format!("{base}_focus_t"), json!({"text": "F", "at": [focus[0] - xs * 0.025, focus[1] + ys * 0.045], "space": a.axes, "size": 24, "style": {"color": "warn"}}))?;
        mk.anim(s, "anim_fade_in", &format!("{base}_focus_t"), t0 + 0.6, 0.4)?;
        mk.make(s, "shape_point", format!("{base}_peri"), json!({"at": [format!("{fx} + {ls}/(1+{e})"), fy.clone()], "space": a.axes, "radius": 5, "style": {"color": "primary"}}))?;
        mk.anim(s, "anim_fade_in", &format!("{base}_peri"), t0 + 0.6, 0.4)?;
        {
            let (cs, sn) = (n(th.cos()), n(th.sin()));
            let r = format!("{ls}/(1+{e}*{cs})");
            let px = format!("{fx} + {r}*{cs}");
            let py = format!("{fy} + {r}*{sn}");
            mk.make(s, "shape_segment", format!("{base}_pf"), json!({"from": [focus[0], focus[1]], "to": [px.clone(), py.clone()], "space": a.axes, "style": {"color": "good", "width": 3}}))?;
            mk.make(s, "shape_segment", format!("{base}_pd"), json!({"from": [px.clone(), py.clone()], "to": [format!("{fx} + min({ls}/max({e}, 0.05), 1000)"), py.clone()], "space": a.axes, "style": {"color": "d", "width": 3}}))?;
            mk.make(s, "shape_point", format!("{base}_pt"), json!({"at": [px, py], "space": a.axes, "radius": 8, "style": {"color": "accent"}}))?;
            for k in ["pf", "pd", "pt"] {
                mk.anim(s, "anim_fade_in", &format!("{base}_{k}"), t0 + 0.9, 0.5)?;
            }
            let ed = format!("{ls} - {e}*{r}*{cs}");
            mk.make(s, "text_value", format!("{base}_eval"), json!({"template": format!("PF = {{{r}:.2f}}    e·d = {{{ed}:.2f}}"), "at": [rc[0], rc[1] + rc[3] + 56.0], "size": 26, "align": "left", "style": {"color": "accent"}}))?;
            mk.anim(s, "anim_fade_in", &format!("{base}_eval"), t0 + 0.9, 0.5)?;
        }
        mk.make(s, "text_value", format!("{base}_e_t"), json!({"template": format!("e = {{{e}:.2f}}"), "at": [rc[0] + rc[2], rc[1] + rc[3] + 56.0], "size": 30, "align": "right", "style": {"color": "primary"}}))?;
        mk.anim(s, "anim_fade_in", &format!("{base}_e_t"), t0 + 0.9, 0.5)?;
        let end = if moving {
            call_nested(s, "conic", "anim_tween_var", json!({"var": var, "from": e0, "to": e1, "start": t0 + 1.6, "duration": dur, "ease": "smooth"}))?;
            t0 + 1.6 + dur
        } else {
            t0 + 1.6
        };
        let summary = format!("focus-directrix conic, e from {} to {}, l = {}", n(e0), n(e1), n(l));
        let data = json!({"e0": e0, "e1": e1, "l": l, "var": var, "focus": focus, "angle_deg": th.to_degrees(), "states": states, "start": t0, "end": end + 0.3});
        finish(s, mk, &c, &base, summary, data)
    })?;
    Ok(out)
}
