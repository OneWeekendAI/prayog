//! Tier 3 constructions, built ONLY by calling tier 1-2 tools through the registry.
//!
//! Positions are computed exactly at tool time. Inputs may be numbers or expressions over variables;
//! with variables the result is an expression too, so the construction stays live when they move.
//! The maths runs in frame coordinates (y up; canvas y is flipped), and assumes equal scale on both axes.
use super::build::*;
use super::graph::cj;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::{call_nested, ToolDef};
use crate::session::Session;
use crate::tool;
use crate::types::{Coord, Point};
use prayog_core::expr::Expr;
use serde_json::{json, Value};

type P = [String; 2];

// ---------------------------------------------------------------- expression arithmetic (folds numbers)

/// Fold an expression with no variables to a number.
pub fn simp(s: String) -> String {
    match Expr::parse(&s).ok().and_then(|e| e.eval(&[]).ok()).filter(|v| v.is_finite()) {
        Some(v) => n(v),
        None => s,
    }
}
fn add(a: &str, b: &str) -> String {
    simp(format!("({a})+({b})"))
}
fn sub(a: &str, b: &str) -> String {
    simp(format!("({a})-({b})"))
}
fn mul(a: &str, b: &str) -> String {
    simp(format!("({a})*({b})"))
}
fn div(a: &str, b: &str) -> String {
    simp(format!("({a})/({b})"))
}
fn sqrt(a: &str) -> String {
    simp(format!("sqrt({a})"))
}
fn padd(a: &P, b: &P) -> P {
    [add(&a[0], &b[0]), add(&a[1], &b[1])]
}
fn psub(a: &P, b: &P) -> P {
    [sub(&a[0], &b[0]), sub(&a[1], &b[1])]
}
fn pscale(a: &P, k: &str) -> P {
    [mul(&a[0], k), mul(&a[1], k)]
}
fn dot(a: &P, b: &P) -> String {
    add(&mul(&a[0], &b[0]), &mul(&a[1], &b[1]))
}
fn cross(a: &P, b: &P) -> String {
    sub(&mul(&a[0], &b[1]), &mul(&a[1], &b[0]))
}
fn len(a: &P) -> String {
    sqrt(&dot(a, a))
}
fn unit(a: &P) -> P {
    let l = len(a);
    [div(&a[0], &l), div(&a[1], &l)]
}
fn mid(a: &P, b: &P) -> P {
    pscale(&padd(a, b), "0.5")
}
/// Foot of the perpendicular from `p` to line `a`-`b`.
fn foot(p: &P, a: &P, b: &P) -> P {
    let ab = psub(b, a);
    let t = div(&dot(&psub(p, a), &ab), &dot(&ab, &ab));
    padd(a, &pscale(&ab, &t))
}
fn rot90(a: &P) -> P {
    [sub("0", &a[1]), a[0].clone()]
}

// ---------------------------------------------------------------- context

struct G {
    space: Option<String>,
    on: String,
    canvas: bool,
    vars: Vec<String>,
    init: Vec<(String, f64)>,
    px: [f64; 2],
}

impl G {
    fn new(s: &Session, space: &Option<String>) -> Result<G> {
        let mut d = s.doc().clone();
        let fr = frame_for(&mut d, space.as_deref())?;
        let init = s.scene().get("trackers").and_then(Value::as_object).map(|m| m.iter().filter_map(|(k, v)| v.as_f64().map(|x| (k.clone(), x))).collect()).unwrap_or_default();
        Ok(G { space: space.clone(), on: fr.on, canvas: fr.canvas, vars: vars(&d), init, px: fr.px })
    }
    /// Frame expressions of a user point.
    fn p(&self, p: &Point) -> Result<P> {
        let (x, y) = (p[0].to_expr(&self.vars)?, p[1].to_expr(&self.vars)?);
        Ok([x, if self.canvas { neg(&y) } else { y }])
    }
    fn ps(&self, ps: &[Point]) -> Result<Vec<P>> {
        ps.iter().map(|p| self.p(p)).collect()
    }
    fn coord(&self, c: &Coord) -> Result<String> {
        c.to_expr(&self.vars)
    }
    /// A frame point as the JSON a tier-1 tool wants in the caller's space.
    fn user(&self, p: &P) -> Value {
        let y = if self.canvas { neg(&p[1]) } else { p[1].clone() };
        json!([cj(&p[0]), cj(&y)])
    }
    fn ev(&self, e: &str) -> Option<f64> {
        let names: Vec<(&str, f64)> = self.init.iter().map(|(k, v)| (k.as_str(), *v)).collect();
        Expr::parse(e).ok()?.eval(&names).ok().filter(|v| v.is_finite())
    }
    fn evp(&self, p: &P) -> Option<[f64; 2]> {
        Some([self.ev(&p[0])?, self.ev(&p[1])?])
    }
    /// Numbers a model can read (user space, starting values of any variables).
    fn data_pt(&self, p: &P) -> Value {
        match self.evp(p) {
            Some(q) => json!([r6(q[0]), r6(if self.canvas { -q[1] } else { q[1] })]),
            None => Value::Null,
        }
    }
    fn live(&self, ps: &[&P]) -> bool {
        ps.iter().any(|p| p.iter().any(|e| as_num(e).is_none()))
    }
    fn space_json(&self) -> Value {
        json!(self.space)
    }
    /// A value that must be positive and finite at the starting variables.
    fn dist(&self, a: &P, b: &P, what: &str) -> Result<f64> {
        let d = self.ev(&len(&psub(a, b))).ok_or_else(|| ToolError(format!("{what}: the points are not defined at the variables' starting values")))?;
        if d < 1e-9 {
            return Err(ToolError(format!("{what}: the two points coincide")));
        }
        Ok(d)
    }
}

fn r6(v: f64) -> f64 {
    let v = (v * 1e6).round() / 1e6;
    if v == 0.0 { 0.0 } else { v }
}

/// Style/label/id/group/reveal pass-through for one tier-1 call.
fn common_args(c: &Common, style: &Option<crate::types::StyleArgs>) -> Value {
    let mut a = json!({"style": style});
    if let Some(i) = &c.id {
        a["id"] = json!(i);
    }
    if let Some(l) = &c.label {
        a["label"] = json!(l);
    }
    if let Some(g) = &c.group {
        a["group"] = json!(g);
    }
    if let Some(r) = c.reveal {
        a["reveal"] = json!(r);
    }
    a
}

fn merged(base: Value, extra: Value) -> Value {
    let mut b = base;
    if let (Some(m), Value::Object(e)) = (b.as_object_mut(), extra) {
        for (k, v) in e {
            m.insert(k, v);
        }
    }
    b
}

/// Wrap several created ids as one group named like the caller asked (or return the single id).
fn finish(s: &mut Session, caller: &str, c: &Common, mut kids: Vec<String>, summary: String, data: Value, warns: Vec<String>) -> Result<Outcome> {
    let mut created = kids.clone();
    if kids.len() > 1 {
        let mut g = json!({"ids": kids});
        if let Some(i) = &c.id {
            g["id"] = json!(i);
        }
        if let Some(l) = &c.label {
            g["label"] = json!(l);
        }
        if let Some(gr) = &c.group {
            g["group"] = json!(gr);
        }
        if let Some(r) = c.reveal {
            g["reveal"] = json!(r);
        }
        let o = call_nested(s, caller, "group_create", g)?;
        created.extend(o.created.clone());
        kids = o.created;
    }
    let _ = kids;
    Ok(Outcome::new(summary).created(created).warnings(warns).data(data))
}

/// Parts of a multi-part result get no id/label/group/reveal of their own (the group has them).
fn part_args(c: &Common, style: &Option<crate::types::StyleArgs>, multi: bool) -> Value {
    if multi { json!({"style": style}) } else { common_args(c, style) }
}

fn dashed_style(style: &Option<crate::types::StyleArgs>, color: &str) -> Value {
    let mut m = match style.as_ref().map(serde_json::to_value) {
        Some(Ok(Value::Object(m))) => m.into_iter().filter(|(_, v)| !v.is_null()).collect(),
        _ => serde_json::Map::new(),
    };
    m.entry("dash").or_insert(json!("dashed"));
    m.entry("color").or_insert(json!(color));
    Value::Object(m)
}

fn point_call(s: &mut Session, caller: &str, g: &G, p: &P, base: Value) -> Result<String> {
    let args = merged(base, json!({"at": g.user(p), "space": g.space_json()}));
    Ok(call_nested(s, caller, "shape_point", args)?.created.remove(0))
}

fn segment_call(s: &mut Session, caller: &str, g: &G, a: &P, b: &P, base: Value) -> Result<String> {
    let args = merged(base, json!({"from": g.user(a), "to": g.user(b), "space": g.space_json()}));
    Ok(call_nested(s, caller, "shape_segment", args)?.created.remove(0))
}

// 6.283185307 is the intentionally truncated literal used in scene output, not exact TAU.
#[allow(clippy::approx_constant)]
fn circle_call(s: &mut Session, caller: &str, g: &G, centre: &P, r: &str, base: Value) -> Result<String> {
    let x = format!("({})+({})*cos(s)", centre[0], r);
    let y = format!("({})+({})*sin(s)", centre[1], r);
    let args = merged(base, json!({"on": g.on, "x": x, "y": y, "s_range": [0, 6.283185307]}));
    Ok(call_nested(s, caller, "graph_parametric", args)?.created.remove(0))
}

// ---------------------------------------------------------------- arguments

shape_args!(
    GeoMidpointArgs {
        /// The two end points: `[x, y]`, numbers or expressions over variables.
        a: Point,
        b: Point,
        space: Option<String>,
    }
);
shape_args!(
    GeoLineThroughArgs {
        /// The point the new line passes through.
        through: Point,
        /// The reference line, as two points A and B.
        to: [Point; 2],
        /// Length of the drawn segment, centred on `through` (default 1.5 x |AB|).
        length: Option<f64>,
        space: Option<String>,
    }
);
shape_args!(
    GeoPerpBisectorArgs {
        a: Point,
        b: Point,
        /// Length of the drawn segment, centred on the midpoint (default 1.5 x |AB|).
        length: Option<f64>,
        /// Also mark the midpoint (default true).
        mark_midpoint: Option<bool>,
        space: Option<String>,
    }
);
shape_args!(
    GeoAngleBisectorArgs {
        /// The corner of the angle.
        vertex: Point,
        /// A point on each arm.
        a: Point,
        b: Point,
        /// Length of the bisector (default: the shorter arm).
        length: Option<f64>,
        space: Option<String>,
    }
);
shape_args!(
    GeoFootArgs {
        /// The point to drop the perpendicular from.
        point: Point,
        /// The line, as two points A and B.
        to: [Point; 2],
        /// Draw the right-angle marker (default true).
        right_angle: Option<bool>,
        space: Option<String>,
    }
);
shape_args!(
    GeoTriangleArgs {
        a: Point,
        b: Point,
        c: Point,
        /// Mark the centre with a dot (default true).
        mark_center: Option<bool>,
        space: Option<String>,
    }
);
shape_args!(
    GeoSquaresArgs {
        a: Point,
        b: Point,
        c: Point,
        space: Option<String>,
    }
);
shape_args!(
    GeoReflectArgs {
        /// The points to mirror (one point gives one dot; with `polygon` they become a filled shape).
        points: Vec<Point>,
        /// The mirror line, as two points.
        line: [Point; 2],
        /// Join the images into a polygon (default false: separate dots).
        polygon: Option<bool>,
        space: Option<String>,
    }
);
shape_args!(
    GeoRotateArgs {
        points: Vec<Point>,
        /// The centre of rotation.
        about: Point,
        /// Degrees, counter-clockwise (a number, or an expression over variables so it can animate).
        angle: Coord,
        polygon: Option<bool>,
        space: Option<String>,
    }
);
shape_args!(
    GeoTranslateArgs {
        points: Vec<Point>,
        /// The shift `[dx, dy]`.
        by: Point,
        polygon: Option<bool>,
        space: Option<String>,
    }
);
shape_args!(
    GeoDilateArgs {
        points: Vec<Point>,
        /// The centre of the dilation.
        center: Point,
        /// Scale factor (number or expression; negative flips through the centre).
        factor: Coord,
        polygon: Option<bool>,
        space: Option<String>,
    }
);
shape_args!(
    GeoMeasureArgs {
        /// length | angle | area
        kind: String,
        /// length: 2 points. angle: 3 points (arm, vertex, arm). area: 3 or more polygon points.
        points: Vec<Point>,
        /// Add a text label with the value (default false).
        show: Option<bool>,
        /// Where the label goes (default: beside the middle of the measured thing).
        at: Option<Point>,
        /// Decimals in the label (default 2).
        decimals: Option<u32>,
        space: Option<String>,
    }
);

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!("geo_midpoint", "geometry", 3, "The midpoint of A and B as a dot. Inputs may use variables, so the dot follows them.", GeoMidpointArgs, r#"{"a":[100,300],"b":[500,200],"id":"m","label":"Midpoint"}"#, geo_midpoint),
        tool!("geo_perpendicular", "geometry", 3, "A segment through a point, perpendicular to line AB (centred on the point).", GeoLineThroughArgs, r#"{"through":[3,3],"to":[[0,0],[6,0]],"space":"ax"}"#, geo_perpendicular),
        tool!("geo_parallel", "geometry", 3, "A segment through a point, parallel to line AB (centred on the point).", GeoLineThroughArgs, r#"{"through":[3,3],"to":[[0,0],[6,1]],"space":"ax"}"#, geo_parallel),
        tool!("geo_perp_bisector", "geometry", 3, "The perpendicular bisector of AB: a segment through the midpoint (marked by default).", GeoPerpBisectorArgs, r#"{"a":[0,0],"b":[6,2],"space":"ax"}"#, geo_perp_bisector),
        tool!("geo_angle_bisector", "geometry", 3, "The bisector of the angle at `vertex` between the arms through A and B, as a segment from the vertex.", GeoAngleBisectorArgs, r#"{"vertex":[0,0],"a":[5,0],"b":[2,4],"space":"ax"}"#, geo_angle_bisector),
        tool!("geo_foot", "geometry", 3, "The foot of the perpendicular from a point to line AB: the foot dot, a dashed perpendicular and a right-angle marker.", GeoFootArgs, r#"{"point":[2,4],"to":[[0,0],[6,1]],"space":"ax"}"#, geo_foot),
        tool!("geo_circumcircle", "geometry", 3, "The circle through the three vertices of a triangle, with its centre. Returns centre and radius.", GeoTriangleArgs, r#"{"a":[0,0],"b":[6,0],"c":[2,4],"space":"ax"}"#, geo_circumcircle),
        tool!("geo_incircle", "geometry", 3, "The circle inside a triangle touching all three sides, with its centre. Returns incentre and radius.", GeoTriangleArgs, r#"{"a":[0,0],"b":[6,0],"c":[2,4],"space":"ax"}"#, geo_incircle),
        tool!("geo_squares_on_sides", "geometry", 3, "A square on each side of triangle ABC, drawn outward (for Pythagoras). Returns the three areas.", GeoSquaresArgs, r#"{"a":[0,0],"b":[3,0],"c":[0,4],"space":"ax"}"#, geo_squares_on_sides),
        tool!("geo_reflect", "geometry", 3, "Mirror points (or a polygon of them) in a line.", GeoReflectArgs, r#"{"points":[[1,1],[3,1],[2,3]],"line":[[0,0],[0,1]],"polygon":true,"space":"ax"}"#, geo_reflect),
        tool!("geo_rotate", "geometry", 3, "Rotate points (or a polygon of them) by an angle in degrees, counter-clockwise, about a centre. The angle may be a variable expression.", GeoRotateArgs, r#"{"points":[[1,0],[3,0],[2,2]],"about":[0,0],"angle":90,"polygon":true,"space":"ax"}"#, geo_rotate),
        tool!("geo_translate", "geometry", 3, "Shift points (or a polygon of them) by a vector.", GeoTranslateArgs, r#"{"points":[[0,0],[2,0],[1,2]],"by":[3,1],"polygon":true,"space":"ax"}"#, geo_translate),
        tool!("geo_dilate", "geometry", 3, "Scale points (or a polygon of them) about a centre by a factor.", GeoDilateArgs, r#"{"points":[[1,1],[2,1],[1,2]],"center":[0,0],"factor":2,"polygon":true,"space":"ax"}"#, geo_dilate),
        tool!("geo_measure", "geometry", 3, "Measure a length, an angle (degrees) or an area. Returns the number in data.value; show:true adds a text label with it.", GeoMeasureArgs, r#"{"kind":"length","points":[[0,0],[3,4]],"show":true,"space":"ax"}"#, geo_measure),
    ]
}

// ---------------------------------------------------------------- tools

fn geo_midpoint(s: &mut Session, a: GeoMidpointArgs) -> Result<Outcome> {
    let g = G::new(s, &a.space)?;
    let (pa, pb) = (g.p(&a.a)?, g.p(&a.b)?);
    let m = mid(&pa, &pb);
    let c = a.common();
    let id = point_call(s, "geo_midpoint", &g, &m, common_args(&c, &a.style))?;
    let data = json!({"point": g.data_pt(&m)});
    Ok(Outcome::new(format!("midpoint `{id}` of the two points")).created(vec![id]).data(data))
}

/// Segment of `length` centred on `through`, along `dir` (a frame vector, not necessarily unit).
// mirrors the tool parameter list.
#[allow(clippy::too_many_arguments)]
fn centred(s: &mut Session, caller: &str, g: &G, c: &Common, style: &Option<crate::types::StyleArgs>, through: &P, dir: &P, length: f64, what: &str) -> Result<Outcome> {
    let half = pscale(&unit(dir), &n(length / 2.0));
    let (p0, p1) = (psub(through, &half), padd(through, &half));
    let id = segment_call(s, caller, g, &p0, &p1, common_args(c, style))?;
    Ok(Outcome::new(format!("{what} `{id}` through the point, length {}", n(length))).created(vec![id]).data(json!({"from": g.data_pt(&p0), "to": g.data_pt(&p1)})))
}

fn line_through(s: &mut Session, caller: &str, a: GeoLineThroughArgs, perp: bool) -> Result<Outcome> {
    let g = G::new(s, &a.space)?;
    let (pa, pb) = (g.p(&a.to[0])?, g.p(&a.to[1])?);
    let th = g.p(&a.through)?;
    let d0 = g.dist(&pa, &pb, "the reference line")?;
    let length = a.length.unwrap_or(1.5 * d0);
    if !(length > 0.0 && length.is_finite()) {
        return Err(ToolError(format!("length must be positive, got {length}")));
    }
    let ab = psub(&pb, &pa);
    let dir = if perp { rot90(&ab) } else { ab };
    centred(s, caller, &g, &a.common(), &a.style, &th, &dir, length, if perp { "perpendicular" } else { "parallel" })
}

fn geo_perpendicular(s: &mut Session, a: GeoLineThroughArgs) -> Result<Outcome> {
    line_through(s, "geo_perpendicular", a, true)
}

fn geo_parallel(s: &mut Session, a: GeoLineThroughArgs) -> Result<Outcome> {
    line_through(s, "geo_parallel", a, false)
}

fn geo_perp_bisector(s: &mut Session, a: GeoPerpBisectorArgs) -> Result<Outcome> {
    let g = G::new(s, &a.space)?;
    let (pa, pb) = (g.p(&a.a)?, g.p(&a.b)?);
    let d0 = g.dist(&pa, &pb, "perpendicular bisector")?;
    let length = a.length.unwrap_or(1.5 * d0);
    if !(length > 0.0 && length.is_finite()) {
        return Err(ToolError(format!("length must be positive, got {length}")));
    }
    let m = mid(&pa, &pb);
    let half = pscale(&unit(&rot90(&psub(&pb, &pa))), &n(length / 2.0));
    let c = a.common();
    let mark = a.mark_midpoint != Some(false);
    s.batch("geo_perp_bisector", |s| {
        let multi = mark;
        let seg = segment_call(s, "geo_perp_bisector", &g, &psub(&m, &half), &padd(&m, &half), part_args(&c, &a.style, multi))?;
        let mut kids = vec![seg];
        if mark {
            kids.push(point_call(s, "geo_perp_bisector", &g, &m, json!({"style": {"color": "accent"}}))?);
        }
        finish(s, "geo_perp_bisector", &c, kids, "perpendicular bisector of AB".into(), json!({"midpoint": g.data_pt(&m)}), vec![])
    })
}

fn geo_angle_bisector(s: &mut Session, a: GeoAngleBisectorArgs) -> Result<Outcome> {
    let g = G::new(s, &a.space)?;
    let (v, pa, pb) = (g.p(&a.vertex)?, g.p(&a.a)?, g.p(&a.b)?);
    let (la, lb) = (g.dist(&pa, &v, "angle bisector")?, g.dist(&pb, &v, "angle bisector")?);
    let (ua, ub) = (unit(&psub(&pa, &v)), unit(&psub(&pb, &v)));
    let dir = padd(&ua, &ub);
    if g.evp(&dir).is_some_and(|d| d[0].hypot(d[1]) < 1e-9) {
        return Err(ToolError("the two arms point in opposite directions, so the angle is straight: its bisector is the perpendicular (use geo_perpendicular)".into()));
    }
    let length = a.length.unwrap_or(la.min(lb));
    if !(length > 0.0 && length.is_finite()) {
        return Err(ToolError(format!("length must be positive, got {length}")));
    }
    let end = padd(&v, &pscale(&unit(&dir), &n(length)));
    let c = a.common();
    let id = segment_call(s, "geo_angle_bisector", &g, &v, &end, common_args(&c, &a.style))?;
    Ok(Outcome::new(format!("angle bisector `{id}`, length {}", n(length))).created(vec![id]).data(json!({"end": g.data_pt(&end)})))
}

fn geo_foot(s: &mut Session, a: GeoFootArgs) -> Result<Outcome> {
    let g = G::new(s, &a.space)?;
    let (pa, pb, p) = (g.p(&a.to[0])?, g.p(&a.to[1])?, g.p(&a.point)?);
    g.dist(&pa, &pb, "foot of perpendicular")?;
    let f = foot(&p, &pa, &pb);
    let c = a.common();
    let right = a.right_angle != Some(false);
    s.batch("geo_foot", |s| {
        let mut kids = vec![point_call(s, "geo_foot", &g, &f, part_args(&c, &a.style, true))?];
        kids.push(segment_call(s, "geo_foot", &g, &p, &f, json!({"style": dashed_style(&a.style, "muted")}))?);
        let off_line = g.evp(&psub(&p, &f)).is_some_and(|d| d[0].hypot(d[1]) > 1e-6);
        if right && off_line {
            let ra = json!({"at": g.user(&f), "dir1": g.user(&psub(&p, &f)), "dir2": g.user(&psub(&pb, &pa)), "space": g.space_json(), "style": {"color": "muted"}});
            kids.push(call_nested(s, "geo_foot", "shape_right_angle", ra)?.created.remove(0));
        }
        let data = json!({"foot": g.data_pt(&f), "distance": g.ev(&len(&psub(&p, &f))).map(r6)});
        finish(s, "geo_foot", &c, kids, "foot of the perpendicular with its dashed segment".into(), data, vec![])
    })
}

fn triangle_pts(g: &G, a: &GeoTriangleArgs) -> Result<[P; 3]> {
    let t = [g.p(&a.a)?, g.p(&a.b)?, g.p(&a.c)?];
    let area2 = g.ev(&cross(&psub(&t[1], &t[0]), &psub(&t[2], &t[0])));
    match area2 {
        Some(v) if v.abs() > 1e-9 => Ok(t),
        Some(_) => Err(ToolError("the three points are on one line, so they make no triangle".into())),
        None => Err(ToolError("the triangle is not defined at the variables' starting values".into())),
    }
}

fn geo_circumcircle(s: &mut Session, a: GeoTriangleArgs) -> Result<Outcome> {
    let g = G::new(s, &a.space)?;
    let [pa, pb, pc] = triangle_pts(&g, &a)?;
    // translate to A so the formula stays small
    let (b, c2) = (psub(&pb, &pa), psub(&pc, &pa));
    let d = mul("2", &cross(&b, &c2));
    let (b2, c22) = (dot(&b, &b), dot(&c2, &c2));
    let ux = div(&sub(&mul(&c2[1], &b2), &mul(&b[1], &c22)), &d);
    let uy = div(&sub(&mul(&b[0], &c22), &mul(&c2[0], &b2)), &d);
    let centre = padd(&pa, &[ux.clone(), uy.clone()]);
    let r = sqrt(&add(&mul(&ux, &ux), &mul(&uy, &uy)));
    let c = a.common();
    let mark = a.mark_center != Some(false);
    s.batch("geo_circumcircle", |s| {
        let circ = circle_call(s, "geo_circumcircle", &g, &centre, &r, part_args(&c, &a.style, mark))?;
        let mut kids = vec![circ];
        if mark {
            kids.push(point_call(s, "geo_circumcircle", &g, &centre, json!({"style": {"color": "accent"}}))?);
        }
        let data = json!({"center": g.data_pt(&centre), "radius": g.ev(&r).map(r6)});
        finish(s, "geo_circumcircle", &c, kids, "circumcircle through the three vertices".into(), data, vec![])
    })
}

fn geo_incircle(s: &mut Session, a: GeoTriangleArgs) -> Result<Outcome> {
    let g = G::new(s, &a.space)?;
    let [pa, pb, pc] = triangle_pts(&g, &a)?;
    let (la, lb, lc) = (len(&psub(&pb, &pc)), len(&psub(&pc, &pa)), len(&psub(&pa, &pb)));
    let sum = add(&add(&la, &lb), &lc);
    let wx = add(&add(&mul(&la, &pa[0]), &mul(&lb, &pb[0])), &mul(&lc, &pc[0]));
    let wy = add(&add(&mul(&la, &pa[1]), &mul(&lb, &pb[1])), &mul(&lc, &pc[1]));
    let centre = [div(&wx, &sum), div(&wy, &sum)];
    let r = div(&simp(format!("abs({})", cross(&psub(&pb, &pa), &psub(&pc, &pa)))), &sum);
    let c = a.common();
    let mark = a.mark_center != Some(false);
    s.batch("geo_incircle", |s| {
        let circ = circle_call(s, "geo_incircle", &g, &centre, &r, part_args(&c, &a.style, mark))?;
        let mut kids = vec![circ];
        if mark {
            kids.push(point_call(s, "geo_incircle", &g, &centre, json!({"style": {"color": "accent"}}))?);
        }
        let data = json!({"center": g.data_pt(&centre), "radius": g.ev(&r).map(r6)});
        finish(s, "geo_incircle", &c, kids, "incircle touching the three sides".into(), data, vec![])
    })
}

fn geo_squares_on_sides(s: &mut Session, a: GeoSquaresArgs) -> Result<Outcome> {
    let g = G::new(s, &a.space)?;
    let ta = GeoTriangleArgs { id: None, label: None, style: None, group: None, reveal: None, a: a.a.clone(), b: a.b.clone(), c: a.c.clone(), mark_center: None, space: a.space.clone() };
    let [pa, pb, pc] = triangle_pts(&g, &ta)?;
    // orientation: counter-clockwise in frame space means "outward" is to the right of each edge A->B
    let ccw = g.ev(&cross(&psub(&pb, &pa), &psub(&pc, &pa))).unwrap_or(1.0) > 0.0;
    let c = a.common();
    let sides = [(&pa, &pb, "c", "a"), (&pb, &pc, "a", "b"), (&pc, &pa, "b", "c")];
    s.batch("geo_squares_on_sides", |s| {
        let mut kids = vec![];
        let mut areas = vec![];
        for (p, q, name, col) in sides {
            let e = psub(q, p);
            let out = if ccw { [e[1].clone(), sub("0", &e[0])] } else { rot90(&e) };
            let (p3, p4) = (padd(q, &out), padd(p, &out));
            let mut st = serde_json::Map::new();
            st.insert("color".into(), json!(col));
            st.insert("fill".into(), json!(col));
            st.insert("fill_opacity".into(), json!(0.25));
            if let Some(Ok(Value::Object(m))) = a.style.as_ref().map(serde_json::to_value) {
                for (k, v) in m.into_iter().filter(|(_, v)| !v.is_null()) {
                    st.insert(k, v);
                }
            }
            let pts: Vec<Value> = [p, q, &p3, &p4].iter().map(|x| g.user(x)).collect();
            let o = call_nested(s, "geo_squares_on_sides", "shape_polygon", json!({"points": pts, "space": g.space_json(), "style": st, "label": format!("Square on side {name}")}))?;
            kids.push(o.created[0].clone());
            areas.push(g.ev(&dot(&e, &e)).map(r6));
        }
        finish(s, "geo_squares_on_sides", &c, kids, "three outward squares on the sides".into(), json!({"areas": areas}), vec![])
    })
}

/// Shared tail of reflect/rotate/translate/dilate: draw the images as dots or one polygon.
// mirrors the tool parameter list.
#[allow(clippy::too_many_arguments)]
fn images(s: &mut Session, caller: &str, g: &G, c: &Common, style: &Option<crate::types::StyleArgs>, polygon: Option<bool>, imgs: Vec<P>, what: &str) -> Result<Outcome> {
    let data = json!({"points": imgs.iter().map(|p| g.data_pt(p)).collect::<Vec<_>>()});
    if polygon == Some(true) {
        if imgs.len() < 3 {
            return Err(ToolError("polygon needs at least 3 points".into()));
        }
        let pts: Vec<Value> = imgs.iter().map(|p| g.user(p)).collect();
        let args = merged(common_args(c, style), json!({"points": pts, "space": g.space_json()}));
        let id = call_nested(s, caller, "shape_polygon", args)?.created.remove(0);
        return Ok(Outcome::new(format!("{what}: polygon `{id}`")).created(vec![id]).data(data));
    }
    s.batch(caller, |s| {
        let multi = imgs.len() > 1;
        let mut kids = vec![];
        for p in &imgs {
            kids.push(point_call(s, caller, g, p, part_args(c, style, multi))?);
        }
        finish(s, caller, c, kids, format!("{what}: {} point(s)", imgs.len()), data, vec![])
    })
}

fn need_points(ps: &[Point]) -> Result<()> {
    if ps.is_empty() {
        return Err(ToolError("`points` is empty: give at least one point".into()));
    }
    if ps.len() > 60 {
        return Err(ToolError("at most 60 points".into()));
    }
    Ok(())
}

fn geo_reflect(s: &mut Session, a: GeoReflectArgs) -> Result<Outcome> {
    need_points(&a.points)?;
    let g = G::new(s, &a.space)?;
    let (la, lb) = (g.p(&a.line[0])?, g.p(&a.line[1])?);
    g.dist(&la, &lb, "mirror line")?;
    let imgs: Vec<P> = g.ps(&a.points)?.iter().map(|p| psub(&pscale(&foot(p, &la, &lb), "2"), p)).collect();
    images(s, "geo_reflect", &g, &a.common(), &a.style, a.polygon, imgs, "reflection")
}

fn geo_rotate(s: &mut Session, a: GeoRotateArgs) -> Result<Outcome> {
    need_points(&a.points)?;
    let g = G::new(s, &a.space)?;
    let o = g.p(&a.about)?;
    let ang = simp(format!("({})*pi/180", g.coord(&a.angle)?));
    let (co, si) = (simp(format!("cos({ang})")), simp(format!("sin({ang})")));
    let imgs: Vec<P> = g
        .ps(&a.points)?
        .iter()
        .map(|p| {
            let v = psub(p, &o);
            padd(&o, &[sub(&mul(&co, &v[0]), &mul(&si, &v[1])), add(&mul(&si, &v[0]), &mul(&co, &v[1]))])
        })
        .collect();
    images(s, "geo_rotate", &g, &a.common(), &a.style, a.polygon, imgs, "rotation")
}

fn geo_translate(s: &mut Session, a: GeoTranslateArgs) -> Result<Outcome> {
    need_points(&a.points)?;
    let g = G::new(s, &a.space)?;
    let v = g.p(&a.by)?;
    let imgs: Vec<P> = g.ps(&a.points)?.iter().map(|p| padd(p, &v)).collect();
    images(s, "geo_translate", &g, &a.common(), &a.style, a.polygon, imgs, "translation")
}

fn geo_dilate(s: &mut Session, a: GeoDilateArgs) -> Result<Outcome> {
    need_points(&a.points)?;
    let g = G::new(s, &a.space)?;
    let o = g.p(&a.center)?;
    let k = g.coord(&a.factor)?;
    if as_num(&k).is_some_and(|v| v == 0.0) {
        return Err(ToolError("factor 0 would collapse every point onto the centre".into()));
    }
    let imgs: Vec<P> = g.ps(&a.points)?.iter().map(|p| padd(&o, &pscale(&psub(p, &o), &k))).collect();
    images(s, "geo_dilate", &g, &a.common(), &a.style, a.polygon, imgs, "dilation")
}

fn geo_measure(s: &mut Session, a: GeoMeasureArgs) -> Result<Outcome> {
    let g = G::new(s, &a.space)?;
    let ps = g.ps(&a.points)?;
    let (value, unit_name, centre): (f64, &str, P) = match a.kind.as_str() {
        "length" => {
            if ps.len() != 2 {
                return Err(ToolError(format!("length needs exactly 2 points, got {}", ps.len())));
            }
            (g.dist(&ps[0], &ps[1], "length")?, "units", mid(&ps[0], &ps[1]))
        }
        "angle" => {
            if ps.len() != 3 {
                return Err(ToolError(format!("angle needs exactly 3 points (arm, vertex, arm), got {}", ps.len())));
            }
            let (u, v) = (psub(&ps[0], &ps[1]), psub(&ps[2], &ps[1]));
            g.dist(&ps[0], &ps[1], "angle")?;
            g.dist(&ps[2], &ps[1], "angle")?;
            let (d, cr) = (g.ev(&dot(&u, &v)), g.ev(&cross(&u, &v)));
            let deg = match (d, cr) {
                (Some(d), Some(cr)) => cr.abs().atan2(d).to_degrees(),
                _ => return Err(ToolError("angle is not defined at the variables' starting values".into())),
            };
            (deg, "degrees", ps[1].clone())
        }
        "area" => {
            if ps.len() < 3 {
                return Err(ToolError(format!("area needs at least 3 polygon points, got {}", ps.len())));
            }
            let mut sum = "0".to_string();
            for i in 0..ps.len() {
                sum = add(&sum, &cross(&ps[i], &ps[(i + 1) % ps.len()]));
            }
            let v = g.ev(&sum).ok_or_else(|| ToolError("area is not defined at the variables' starting values".to_string()))?;
            let k = ps.len() as f64;
            let cx = ps.iter().filter_map(|p| g.ev(&p[0])).sum::<f64>() / k;
            let cy = ps.iter().filter_map(|p| g.ev(&p[1])).sum::<f64>() / k;
            (v.abs() / 2.0, "square units", [n(cx), n(cy)])
        }
        o => return Err(ToolError(format!("unknown kind `{o}` (length, angle or area)"))),
    };
    let value = r6(value);
    let mut out = Outcome::new(format!("{} = {} {unit_name}", a.kind, value)).data(json!({"value": value, "unit": unit_name}));
    if a.show == Some(true) {
        let dec = a.decimals.unwrap_or(2).min(6) as usize;
        let text = match a.kind.as_str() {
            "angle" => format!("{value:.dec$}°"),
            "area" => format!("area = {value:.dec$}"),
            _ => format!("{value:.dec$}"),
        };
        let c = a.common();
        let at = match &a.at {
            Some(p) => g.user(&g.p(p)?),
            None => {
                g.user(&[centre[0].clone(), add(&centre[1], &n(28.0 / g.px[1]))])
            }
        };
        let mut args = common_args(&c, &a.style);
        args = merged(args, json!({"text": text, "at": at, "space": g.space_json(), "size": 22}));
        let o = call_nested(s, "geo_measure", "text_add", args)?;
        if g.live(&ps.iter().collect::<Vec<_>>()) {
            out.warnings.push("the label shows the value at the variables' starting values; it does not update as they move".into());
        }
        out.created = o.created;
    }
    Ok(out)
}
