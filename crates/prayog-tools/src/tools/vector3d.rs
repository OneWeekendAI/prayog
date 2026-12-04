//! `vector3d` (toolset graph): 3D vectors in the `geom3d` world. Modes: `cross` (a x b with the spanned parallelogram, angle,
//! dot product, triangle, scalar triple product with the parallelepiped), `line_plane`, `plane_plane`, `line_line`.
//! The maths is closed form in `vec3ops`; the main results are cross-checked with the `cas` evaluator.
use super::legacy::CasArgs;
use super::world3d::{add_axes, add_floor, camera_from, emit_views, nice_step_f, orbit_cams, put_backdrop, rect_of, style_flat, CameraArgs, OrbitArgs};
use crate::geom3d::*;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::session::Session;
use crate::tool;
use crate::types::Color;
use crate::vec3ops::*;
use serde_json::{json, Value};

#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Vector3dArgs {
    /// Wanted id (default `v3d`); objects `<id>_<k>`, group `<id>` (`<id>_f<j>` per orbit snapshot).
    pub id: Option<String>,
    /// cross | line_plane | plane_plane | line_line
    pub mode: String,
    /// "2.5d" (default: navy backdrop, key light, shading, soft shadows) or "flat".
    pub style: Option<String>,
    /// Canvas region [x, y, w, h] (default: the frame below a 60 px title strip).
    pub rect: Option<[f64; 4]>,
    /// cross: the vectors a and b (and optionally c for the scalar triple product / parallelepiped), drawn from `origin`.
    pub a: Option<[f64; 3]>,
    pub b: Option<[f64; 3]>,
    pub c: Option<[f64; 3]>,
    /// cross: base point of the vectors (default the origin).
    pub origin: Option<[f64; 3]>,
    /// cross: draw the a x b arrow at this fraction of its true length (default 1; use e.g. 0.5 when it dwarfs a and b; the label says so).
    pub cross_scale: Option<f64>,
    /// cross: draw the angle arc between a and b and show theta (default false).
    pub angle: Option<bool>,
    /// cross: show a . b (default false).
    pub dot: Option<bool>,
    /// cross: shade the triangle (half the parallelogram) and show its area (default false).
    pub triangle: Option<bool>,
    /// line_plane, plane_plane: the (first) plane. line_plane, line_line: see `line`.
    pub plane: Option<PlaneSpec>,
    /// plane_plane: the second plane.
    pub plane2: Option<PlaneSpec>,
    /// line_plane, line_line: the (first) line.
    pub line: Option<LineSpec>,
    /// line_line: the second line.
    pub line2: Option<LineSpec>,
    /// line_plane: a point whose distance to the plane is shown (dashed perpendicular).
    pub point: Option<[f64; 3]>,
    /// Draw 3D axes (default true); tick labels are kept sparse.
    pub axes: Option<bool>,
    /// Floor grid under everything that catches shadows (default true in 2.5d).
    pub floor: Option<bool>,
    /// Text block with the results at the top left (default true).
    pub labels: Option<bool>,
    pub camera: Option<CameraArgs>,
    pub orbit: Option<OrbitArgs>,
    /// Scene time it appears (default: end of the timeline so far).
    pub begin: Option<f64>,
}

/// A plane: `normal` + `point`, or `a` x `b` (two spanning directions) + `point`, or `coeffs` [a, b, c, d] for ax + by + cz = d.
#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlaneSpec {
    pub normal: Option<[f64; 3]>,
    pub point: Option<[f64; 3]>,
    pub a: Option<[f64; 3]>,
    pub b: Option<[f64; 3]>,
    pub coeffs: Option<[f64; 4]>,
    pub color: Option<String>,
}

#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LineSpec {
    pub point: [f64; 3],
    pub direction: [f64; 3],
    pub color: Option<String>,
}

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("vector3d", "graph", 2, "3D vectors and their geometry in the geom3d world (same camera, navy backdrop, key light, soft shadows, `style`, `orbit` as world3d). `mode`: cross = vectors `a`, `b` from `origin` (default 0,0,0) with axes, arrows, the shaded parallelogram they span, and the arrow a x b perpendicular to both (right-hand rule); |a x b| = the parallelogram area; result has cross, magnitude, dot, angle_deg, area, triangle_area; `angle` draws the angle arc, `dot` shows a . b, `triangle` shades half the parallelogram, a third vector `c` draws the parallelepiped and returns triple (signed) and volume. line_plane = `plane` ({normal, point} | {a, b, point} | {coeffs:[a,b,c,d]}) and `line` ({point, direction}): marks the intersection point (or reports parallel / in_plane), the normal arrow, and with `point` the distance to the plane. plane_plane = `plane` and `plane2`: draws the line of intersection (or reports parallel / coincident). line_line = `line` and `line2`: intersection, or the closest approach segment and distance for skew lines (or the parallel distance). The maths is exact closed form (Rust), main results cross-checked against the `cas` evaluator. Returns data {mode, ... results, frames, objects, camera, start, end}.", Vector3dArgs, r#"{"mode":"cross","a":[3,0,0],"b":[1,2,0],"angle":true}"#, vector3d)]
}

const BLUE: Rgb = [0x5a, 0xa0, 0xff];
const ORANGE: Rgb = [0xff, 0x8a, 0x65];
const GREEN: Rgb = [0x7a, 0xd9, 0xa0];
const PURPLE: Rgb = [0xc7, 0x92, 0xea];
const GOLD: Rgb = [0xff, 0xd1, 0x66];
const WHITE: Rgb = [0xf2, 0xf5, 0xff];
const GREY: Rgb = [0xcf, 0xd8, 0xea];

fn v3(a: Option<[f64; 3]>, what: &str) -> Result<Vec3> {
    let a = a.ok_or_else(|| ToolError(format!("`{what}` is required for this mode")))?;
    if a.iter().all(|x| x.is_finite() && x.abs() < 1e6) {
        Ok(Vec3::from_arr(a))
    } else {
        Err(ToolError(format!("`{what}` must be three finite numbers")))
    }
}

fn colour(pal: &crate::types::Palette, c: &Option<String>, dflt: Rgb) -> Result<Rgb> {
    match c {
        None => Ok(dflt),
        Some(c) => {
            let h = Color(c.clone()).resolve(pal)?;
            parse_rgb(&h).ok_or_else(|| ToolError(format!("bad colour `{h}`")))
        }
    }
}

fn plane_of(p: &Option<PlaneSpec>, what: &str) -> Result<Plane> {
    let p = p.as_ref().ok_or_else(|| ToolError(format!("`{what}` is required for this mode")))?;
    let given = p.normal.is_some() as u8 + (p.a.is_some() || p.b.is_some()) as u8 + p.coeffs.is_some() as u8;
    if given != 1 {
        return Err(ToolError(format!("`{what}`: give exactly one of `normal` (+ `point`), `a` and `b` (+ `point`), or `coeffs` [a, b, c, d]")));
    }
    let point = || -> Result<Vec3> { Ok(if p.point.is_some() { v3(p.point, &format!("{what}.point"))? } else { Vec3::ZERO }) };
    let pl = if p.normal.is_some() {
        Plane::from_point_normal(point()?, v3(p.normal, &format!("{what}.normal"))?)
    } else if let Some(c) = p.coeffs {
        if !c.iter().all(|x| x.is_finite()) {
            return Err(ToolError(format!("`{what}.coeffs` must be finite numbers")));
        }
        Plane::from_coeffs(c[0], c[1], c[2], c[3])
    } else {
        Plane::from_span(point()?, v3(p.a, &format!("{what}.a"))?, v3(p.b, &format!("{what}.b"))?)
    };
    pl.ok_or_else(|| ToolError(format!("`{what}`: the normal is the zero vector (or a and b are parallel): not a plane")))
}

fn line_of(l: &Option<LineSpec>, what: &str) -> Result<(Vec3, Vec3)> {
    let l = l.as_ref().ok_or_else(|| ToolError(format!("`{what}` is required for this mode")))?;
    let (p, d) = (v3(Some(l.point), &format!("{what}.point"))?, v3(Some(l.direction), &format!("{what}.direction"))?);
    if d.len() < 1e-12 {
        return Err(ToolError(format!("`{what}.direction` is the zero vector: not a line")));
    }
    Ok((p, d))
}

/// Evaluate an expression with the `cas` evaluator.
fn cas_eval(expr: &str, vars: &[(&str, f64)]) -> Option<f64> {
    let m: std::collections::BTreeMap<String, f64> = vars.iter().map(|(k, v)| (k.to_string(), *v)).collect();
    let a = CasArgs { op: "evaluate".into(), expr: expr.into(), var: None, other: None, vars: Some(m), lo: None, hi: None };
    super::cas::run_cas(&a).ok()?.data["value"].as_f64()
}

fn agree(rust: f64, cas: Option<f64>) -> Option<bool> {
    cas.map(|c| (c - rust).abs() <= 1e-9 * rust.abs().max(1.0))
}

fn check(name: &str, ok: Option<bool>, rust: f64) -> Result<Option<bool>> {
    if ok == Some(false) {
        return Err(ToolError(format!("{name}: the closed form ({rust}) disagrees with the cas evaluator")));
    }
    Ok(ok)
}

// ------------------------------------------------------------------ drawing helpers

fn arrow(sc: &mut Scene3d, from: Vec3, to: Vec3, c: Rgb, w: f64) {
    // split into pieces so it sorts correctly against translucent faces
    let n = 8;
    for k in 0..n {
        let mut l = Polyline::new(vec![from.lerp(to, k as f64 / n as f64), from.lerp(to, (k + 1) as f64 / n as f64)], c, w);
        l.arrow = k == n - 1;
        sc.add_polyline(l);
    }
}

fn dashed(sc: &mut Scene3d, from: Vec3, to: Vec3, c: Rgb, w: f64) {
    let n = 12;
    for k in 0..n {
        sc.add_polyline(Polyline::new(vec![from.lerp(to, (k as f64 + 0.15) / n as f64), from.lerp(to, (k as f64 + 0.65) / n as f64)], c, w));
    }
}

fn tag(sc: &mut Scene3d, at: Vec3, text: &str, c: Rgb, size: f64, dx: f64, dy: f64) {
    let mut lb = Label::new(at, text, c);
    lb.size = size;
    lb.dx = dx;
    lb.dy = dy;
    lb.bias = -1000.0;
    sc.add_label(lb);
}

fn dot_at(sc: &mut Scene3d, p: Vec3, r: f64, c: Rgb) {
    sc.add_dot(Dot { pos: p, radius: r, color: c, shadow: false, bias: -50.0 });
}

/// A translucent parallelogram o + s u + t v (s, t in 0..1) as a grid of quads, with a border.
fn sheet(sc: &mut Scene3d, o: Vec3, u: Vec3, v: Vec3, c: Rgb, opacity: f64, div: usize) {
    let p = |i: usize, j: usize| o + u * (i as f64 / div as f64) + v * (j as f64 / div as f64);
    let mut faces = vec![];
    for i in 0..div {
        for j in 0..div {
            let mut f = Face::new(vec![p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)]);
            f.outline = false;
            faces.push(f);
        }
    }
    let mut m = Mesh::new(faces, c);
    m.cull = Cull::None;
    m.opacity = opacity;
    m.shadow = false;
    sc.add_mesh(m);
    {
        let edge = shade(c, 1.35);
        for (a, b) in [(o, o + u), (o + u, o + u + v), (o + u + v, o + v), (o + v, o)] {
            let n = 4;
            for k in 0..n {
                sc.add_polyline(Polyline::new(vec![a.lerp(b, k as f64 / n as f64), a.lerp(b, (k + 1) as f64 / n as f64)], edge, 2.0));
            }
        }
    }
}

/// A square patch of a plane centred at `centre` (a point of the plane) with half side `half`.
fn plane_patch(sc: &mut Scene3d, centre: Vec3, n: Vec3, half: f64, c: Rgb) {
    let (u, v) = plane_basis(n);
    sheet(sc, centre - u * half - v * half, u * (2.0 * half), v * (2.0 * half), c, 0.34, 8);
    let mut m = Mesh::new(vec![], c);
    m.grid = plane_grid(centre, n, half, 8);
    m.grid_color = shade(c, 1.3);
    m.cull = Cull::None;
    m.shadow = false;
    m.opacity = 0.0;
    // the grid lines are drawn as thin segments of their own so they sort with the sheet
    for [a, b] in m.grid {
        let mut l = Polyline::new(vec![a, b], shade(c, 1.25), 1.0);
        l.opacity = 0.35;
        sc.add_polyline(l);
    }
}

/// Points whose bounding box (with the origin) sets the axes.
struct Bounds {
    lo: Vec3,
    hi: Vec3,
}
impl Bounds {
    fn new() -> Bounds {
        Bounds { lo: Vec3::ZERO, hi: Vec3::ZERO }
    }
    fn add(&mut self, p: Vec3) {
        self.lo = Vec3::new(self.lo.x.min(p.x), self.lo.y.min(p.y), self.lo.z.min(p.z));
        self.hi = Vec3::new(self.hi.x.max(p.x), self.hi.y.max(p.y), self.hi.z.max(p.z));
    }
    fn centre(&self) -> Vec3 {
        (self.lo + self.hi) * 0.5
    }
}

// ------------------------------------------------------------------ the tool

type Draw3d = Box<dyn FnOnce(&mut Scene3d)>;

fn vector3d(s: &mut Session, a: Vector3dArgs) -> Result<Outcome> {
    let base = a.id.clone().unwrap_or_else(|| "v3d".into());
    let flat = style_flat(&a.style)?;
    let rect = rect_of(s, a.rect)?;
    let pal = s.palette().clone();
    let mode = a.mode.to_lowercase();
    let mut sc_items: Vec<Draw3d> = vec![];
    let mut hud: Vec<(String, Rgb, f64)> = vec![];
    let mut bounds = Bounds::new();
    let mut fit_pts: Vec<Vec3> = vec![];
    let mut data = json!({});
    let summary: String;

    match mode.as_str() {
        "cross" => {
            let (va, vb) = (v3(a.a, "a")?, v3(a.b, "b")?);
            let vc = if a.c.is_some() { Some(v3(a.c, "c")?) } else { None };
            let o = if a.origin.is_some() { v3(a.origin, "origin")? } else { Vec3::ZERO };
            let ci = cross_info(va, vb);
            let m2 = ci.cross.dot(ci.cross);
            // cas cross-checks: |a x b| directly, and Lagrange's identity |a|^2 |b|^2 - (a . b)^2
            let vars = [("ax", va.x), ("ay", va.y), ("az", va.z), ("bx", vb.x), ("by", vb.y), ("bz", vb.z)];
            let cas_mag = cas_eval("sqrt((ay*bz-az*by)^2+(az*bx-ax*bz)^2+(ax*by-ay*bx)^2)", &vars);
            let cas_lag = cas_eval("sqrt((ax^2+ay^2+az^2)*(bx^2+by^2+bz^2)-(ax*bx+ay*by+az*bz)^2)", &vars);
            let scale = ci.magnitude.max(1.0);
            let ok_mag = check("|a x b|", agree(ci.magnitude, cas_mag), ci.magnitude)?;
            // Lagrange loses digits by cancellation: compare on |a x b|^2 with a tolerance relative to |a|^2 |b|^2
            let lag_ok = cas_lag.map(|c| (c * c - m2).abs() <= 1e-9 * (va.dot(va) * vb.dot(vb)).max(scale));
            if lag_ok == Some(false) {
                return Err("|a x b|: Lagrange's identity disagrees with the cross product".into());
            }
            let tp = vc.map(|c| triple(va, vb, c));
            let cas_tp = vc.and_then(|c| cas_eval("ax*(by*cz-bz*cy)+ay*(bz*cx-bx*cz)+az*(bx*cy-by*cx)", &[vars[0], vars[1], vars[2], vars[3], vars[4], vars[5], ("cx", c.x), ("cy", c.y), ("cz", c.z)]));
            let ok_tp = match tp {
                Some(t) => check("triple product", agree(t, cas_tp), t)?,
                None => None,
            };
            if ci.parallel && vc.is_none() {
                // allowed: a degenerate parallelogram, flagged in the result
            }
            let cs = a.cross_scale.unwrap_or(1.0);
            if !(cs.is_finite() && cs > 0.0 && cs <= 10.0) {
                return Err("cross_scale must be a number in (0, 10]".into());
            }
            let tips = [o, o + va, o + vb, o + va + vb, o + ci.cross * cs];
            for p in tips {
                bounds.add(p);
                fit_pts.push(p);
            }
            if let Some(c) = vc {
                for p in [o + c, o + va + c, o + vb + c, o + va + vb + c] {
                    bounds.add(p);
                    fit_pts.push(p);
                }
            }
            let (ca, cb, cx, cc) = (colour(&pal, &None, BLUE)?, ORANGE, GREEN, PURPLE);
            let (show_angle, show_dot, show_tri) = (a.angle.unwrap_or(false), a.dot.unwrap_or(false), a.triangle.unwrap_or(false));
            let span = (bounds.hi - bounds.lo).len().max(1.0);
            let cl = ci.cross * cs;
            let angle = ci.angle_deg;
            sc_items.push(Box::new(move |sc| {
                if !ci.parallel {
                    sheet(sc, o, va, vb, [0x7a, 0xa7, 0xff], 0.42, 6);
                }
                if let Some(c) = vc {
                    // parallelepiped: six faces of one convex unit
                    let p = |i: f64, j: f64, k: f64| o + va * i + vb * j + c * k;
                    let quad = |p0: Vec3, u: Vec3, v: Vec3| {
                        let mut f = Face::new(vec![p0, p0 + u, p0 + u + v, p0 + v]);
                        f.outline = true;
                        f
                    };
                    let faces = vec![
                        quad(p(0., 0., 0.), va, vb),
                        quad(p(0., 0., 1.), va, vb),
                        quad(p(0., 0., 0.), va, c),
                        quad(p(0., 1., 0.), va, c),
                        quad(p(0., 0., 0.), vb, c),
                        quad(p(1., 0., 0.), vb, c),
                    ];
                    let mut m = Mesh::new(faces, cc);
                    m.cull = Cull::None;
                    m.opacity = 0.3;
                    m.shadow = false;
                    m.compact = true;
                    m.edge = Some((shade(cc, 1.2), 1.6));
                    sc.add_mesh(m);
                }
                if show_tri && !ci.parallel {
                    let mut f = Face::new(vec![o, o + va, o + vb]);
                    f.outline = false;
                    let mut m = Mesh::new(vec![f], GOLD);
                    m.cull = Cull::None;
                    m.opacity = 0.5;
                    m.shadow = false;
                    m.bias = -20.0;
                    sc.add_mesh(m);
                }
                if show_angle {
                    if let Some(th) = angle {
                        if th > 1e-6 && th < 180.0 - 1e-6 {
                            let r = 0.3 * va.len().min(vb.len());
                            let (e1, e2) = (va.norm(), (vb - va.norm() * (vb.dot(va.norm()))).norm());
                            let n = 24;
                            let pts: Vec<Vec3> = (0..=n).map(|k| {
                                let phi = th.to_radians() * k as f64 / n as f64;
                                o + (e1 * phi.cos() + e2 * phi.sin()) * r
                            }).collect();
                            for w in pts.windows(2) {
                                sc.add_polyline(Polyline::new(w.to_vec(), WHITE, 2.5));
                            }
                            let mid = th.to_radians() / 2.0;
                            tag(sc, o + (e1 * mid.cos() + e2 * mid.sin()) * (r * 1.7), "θ", WHITE, 26.0, 0.0, 0.0);
                        }
                    }
                }
                for (v, c, name) in [(va, ca, "a"), (vb, cb, "b")] {
                    arrow(sc, o, o + v, c, 4.5);
                    tag(sc, o + v + v.norm() * (span * 0.05), name, c, 30.0, 0.0, 0.0);
                }
                if let Some(c) = vc {
                    arrow(sc, o, o + c, cc, 4.5);
                    tag(sc, o + c + c.norm() * (span * 0.05), "c", cc, 30.0, 0.0, 0.0);
                }
                if cl.len() > 1e-12 {
                    arrow(sc, o, o + cl, cx, 5.5);
                    tag(sc, o + cl + cl.norm() * (span * 0.06), &if cs == 1.0 { "a × b".to_string() } else { format!("a × b (×{})", num(cs)) }, cx, 30.0, 95.0, -8.0);
                }
                dot_at(sc, o, span * 0.012, WHITE);
            }));
            let mag_text = match sqrt_text(m2) {
                Some(t) if t.contains('√') => format!("{t} ≈ {}", num(ci.magnitude)),
                _ => num(ci.magnitude),
            };
            hud.push((format!("a × b = {}", vec_text(ci.cross)), WHITE, 28.0));
            hud.push((format!("|a × b| = {mag_text} = area of the parallelogram"), GREEN, 24.0));
            if show_dot || show_angle {
                let mut t = String::new();
                if show_dot {
                    t.push_str(&format!("a · b = {}", num(ci.dot)));
                }
                if show_angle {
                    if let Some(th) = ci.angle_deg {
                        t.push_str(&format!("{}θ = {}°", if t.is_empty() { "" } else { "     " }, num(th)));
                    }
                }
                hud.push((t, GREY, 22.0));
            }
            if show_tri {
                hud.push((format!("triangle area = ½|a × b| = {}", num(ci.triangle_area)), GOLD, 22.0));
            }
            if let Some(t) = tp {
                hud.push((format!("a · (b × c) = {}   volume = {}", num(t), num(t.abs())), PURPLE, 22.0));
            }
            if ci.parallel {
                hud.push(("a and b are parallel: the parallelogram is flat (area 0)".into(), GREY, 20.0));
            }
            data = json!({
                "cross": [cl.x, cl.y, cl.z], "magnitude": ci.magnitude, "magnitude_text": sqrt_text(m2), "area": ci.magnitude, "dot": ci.dot,
                "angle_deg": ci.angle_deg, "triangle_area": ci.triangle_area, "parallel": ci.parallel,
                "perpendicular_to_a": (cl.dot(va)).abs() <= 1e-9 * (1.0 + va.len() * cl.len()), "perpendicular_to_b": (cl.dot(vb)).abs() <= 1e-9 * (1.0 + vb.len() * cl.len()),
                "triple": tp, "volume": tp.map(f64::abs), "cas_check": ok_mag.zip(lag_ok).map(|(x, y)| x && y).or(ok_mag), "cas_check_triple": ok_tp,
            });
            summary = format!("a x b = {}, |a x b| = {}", vec_text(ci.cross), num(ci.magnitude));
        }
        "line_plane" => {
            let pl = plane_of(&a.plane, "plane")?;
            let (p0, dv) = line_of(&a.line, "line")?;
            let q = if a.point.is_some() { Some(v3(a.point, "point")?) } else { None };
            let res = line_plane(p0, dv, &pl);
            // cas check of the parameter t
            let (mut cas_ok, mut hit) = (None, None);
            if let LinePlane::Point { t, p } = res {
                let c = cas_eval("(k-nx*px-ny*py-nz*pz)/(nx*vx+ny*vy+nz*vz)", &[("k", pl.d), ("nx", pl.n.x), ("ny", pl.n.y), ("nz", pl.n.z), ("px", p0.x), ("py", p0.y), ("pz", p0.z), ("vx", dv.x), ("vy", dv.y), ("vz", dv.z)]);
                cas_ok = check("intersection parameter t", agree(t, c), t)?;
                hit = Some((t, p));
            }
            let foot_q = q.map(|q| pl.project(q));
            let dist_q = q.map(|q| pl.signed_distance(q).abs());
            if let (Some(qq), Some(dq)) = (q, dist_q) {
                let c = cas_eval("abs(nx*qx+ny*qy+nz*qz-k)/sqrt(nx^2+ny^2+nz^2)", &[("k", pl.d), ("nx", pl.n.x), ("ny", pl.n.y), ("nz", pl.n.z), ("qx", qq.x), ("qy", qq.y), ("qz", qq.z)]);
                check("distance to the plane", agree(dq, c), dq)?;
            }
            // the patch is centred on the intersection, else on the point of the plane nearest the line's point
            let centre = hit.map(|(_, p)| p).unwrap_or_else(|| pl.project(p0));
            let mut keys = vec![centre, p0, pl.project(Vec3::ZERO)];
            keys.extend(q);
            keys.extend(foot_q);
            for p in &keys {
                bounds.add(*p);
            }
            let r0 = (bounds.hi - bounds.lo).len().max(2.0);
            let half = (0.4 * r0).max(1.5);
            let tc = hit.map(|(t, _)| t).unwrap_or_else(|| dv.dot(centre - p0) / dv.dot(dv));
            let reach = (1.15 * half) / dv.len();
            let (la, lb) = (p0 + dv * (tc - reach), p0 + dv * (tc + reach));
            let nrm = pl.n.norm();
            for p in [la, lb, centre + nrm * (half * 0.7)] {
                bounds.add(p);
            }
            fit_pts.extend([la, lb, centre + nrm * (half * 0.7)]);
            fit_pts.extend(keys.iter().copied());
            let (bu, bv) = plane_basis(pl.n);
            for (i, j) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                fit_pts.push(centre + bu * (i * half) + bv * (j * half));
            }
            let (cp, cl_) = (colour(&pal, &a.plane.as_ref().and_then(|p| p.color.clone()), BLUE)?, colour(&pal, &a.line.as_ref().and_then(|l| l.color.clone()), ORANGE)?);
            let span = half * 2.0;
            sc_items.push(Box::new(move |sc| {
                plane_patch(sc, centre, pl.n, half, cp);
                // the line in short pieces so it sorts against the translucent patch
                let n = 28;
                for k in 0..n {
                    let (u0, u1) = (k as f64 / n as f64, (k + 1) as f64 / n as f64);
                    sc.add_polyline(Polyline::new(vec![la.lerp(lb, u0), la.lerp(lb, u1)], cl_, 4.0));
                }
                tag(sc, lb + dv.norm() * (half * 0.1), "line", cl_, 24.0, 0.0, 0.0);
                arrow(sc, centre, centre + nrm * (half * 0.7), GREEN, 5.0);
                tag(sc, centre + nrm * (half * 0.78), "n", GREEN, 30.0, 0.0, 0.0);
                if let Some((_, p)) = hit {
                    dot_at(sc, p, span * 0.03, GOLD);
                    tag(sc, p, &format!("P = {}", vec_text(p)), GOLD, 26.0, 125.0, 0.0);
                }
                if let (Some(qq), Some(ff), Some(dq)) = (q, foot_q, dist_q) {
                    dashed(sc, qq, ff, WHITE, 2.5);
                    dot_at(sc, qq, span * 0.02, WHITE);
                    dot_at(sc, ff, span * 0.015, WHITE);
                    tag(sc, qq, &format!("Q, d = {}", num(dq)), WHITE, 24.0, 90.0, 26.0);
                }
            }));
            hud.push((format!("plane: {}", plane_text(&pl)), BLUE, 24.0));
            hud.push((format!("line: {} + t {}", vec_text(p0), vec_text(dv)), ORANGE, 24.0));
            let (kind, line3) = match res {
                LinePlane::Point { t, p } => ("point", format!("intersection P = {}  (t = {})", vec_text(p), num(t))),
                LinePlane::Parallel => ("parallel", "the line is parallel to the plane: no intersection".to_string()),
                LinePlane::InPlane => ("in_plane", "the line lies in the plane: every point is common".to_string()),
            };
            hud.push((line3, GOLD, 26.0));
            if let Some(dq) = dist_q {
                hud.push((format!("distance from Q to the plane = {}", num(dq)), WHITE, 22.0));
            }
            data = json!({
                "plane": {"normal": [pl.n.x, pl.n.y, pl.n.z], "d": pl.d, "text": plane_text(&pl)},
                "result": kind, "intersection": hit.map(|(_, p)| [p.x, p.y, p.z]), "t": hit.map(|(t, _)| t), "cas_check": cas_ok,
                "distance": dist_q, "foot": foot_q.map(|f| [f.x, f.y, f.z]),
                "angle_line_plane_deg": (pl.n.dot(dv).abs() / (pl.n.len() * dv.len())).clamp(0.0, 1.0).asin().to_degrees(),
            });
            summary = format!("line and plane: {kind}");
        }
        "plane_plane" => {
            let (p1, p2) = (plane_of(&a.plane, "plane")?, plane_of(&a.plane2, "plane2")?);
            let res = plane_plane(&p1, &p2);
            let c0 = match res {
                PlanePlane::Line { point, .. } => point,
                _ => p1.foot_of_origin(),
            };
            bounds.add(c0);
            bounds.add(p1.foot_of_origin());
            bounds.add(p2.foot_of_origin());
            let r0 = (bounds.hi - bounds.lo).len().max(2.0);
            let half = (0.5 * r0).max(2.0);
            let c1 = p1.project(c0);
            let c2 = p2.project(c0);
            fit_pts.extend([c1 + (p1.n.norm() * half), c2 + (p2.n.norm() * half), c1, c2, c0, p1.foot_of_origin(), p2.foot_of_origin()]);
            let (cpa, cpb) = (colour(&pal, &a.plane.as_ref().and_then(|p| p.color.clone()), BLUE)?, colour(&pal, &a.plane2.as_ref().and_then(|p| p.color.clone()), ORANGE)?);
            let line = if let PlanePlane::Line { point, dir } = res { Some((point, dir.norm())) } else { None };
            if let Some((p, d)) = line {
                // the plane's own corners reach the line's ends
                for q in [p - d * (half * 1.2), p + d * (half * 1.2)] {
                    fit_pts.push(q);
                    bounds.add(q);
                }
            }
            sc_items.push(Box::new(move |sc| {
                plane_patch(sc, c1, p1.n, half, cpa);
                plane_patch(sc, c2, p2.n, half, cpb);
                if let Some((p, d)) = line {
                    let (la, lb) = (p - d * (half * 1.2), p + d * (half * 1.2));
                    let n = 24;
                    for k in 0..n {
                        sc.add_polyline(Polyline::new(vec![la.lerp(lb, k as f64 / n as f64), la.lerp(lb, (k + 1) as f64 / n as f64)], GOLD, 5.0));
                    }
                    tag(sc, lb + d * (half * 0.1), "line", GOLD, 24.0, 0.0, 0.0);
                }
            }));
            hud.push((format!("plane 1: {}", plane_text(&p1)), BLUE, 24.0));
            hud.push((format!("plane 2: {}", plane_text(&p2)), ORANGE, 24.0));
            let (kind, t) = match res {
                PlanePlane::Line { point, dir } => ("line", format!("intersection line: {} + t {}", vec_text(point), vec_text(dir))),
                PlanePlane::Parallel => ("parallel", "the planes are parallel: no intersection".into()),
                PlanePlane::Coincident => ("coincident", "the planes are the same plane".into()),
            };
            hud.push((t, GOLD, 26.0));
            let ang = (p1.n.dot(p2.n).abs() / (p1.n.len() * p2.n.len())).clamp(0.0, 1.0).acos().to_degrees();
            hud.push((format!("angle between the planes = {}°", num(ang)), GREY, 22.0));
            data = json!({"result": kind, "point": line.map(|(p, _)| [p.x, p.y, p.z]), "direction": if let PlanePlane::Line { dir, .. } = res { Some([dir.x, dir.y, dir.z]) } else { None }, "angle_deg": ang});
            summary = format!("plane and plane: {kind}");
        }
        "line_line" => {
            let ((p1, d1), (p2, d2)) = (line_of(&a.line, "line")?, line_of(&a.line2, "line2")?);
            let res = line_line(p1, d1, p2, d2);
            let (pa, pb, kind, dist, sa, tb) = match res {
                LineLine::Intersect { p, s, t } => (p, p, "intersect", 0.0, s, t),
                LineLine::Skew { p, q, s, t, distance } => (p, q, "skew", distance, s, t),
                LineLine::Parallel { p, q, t, distance } => (p, q, "parallel", distance, 0.0, t),
            };
            // cas check of the skew distance |(p2-p1) . (d1 x d2)| / |d1 x d2|
            let mut cas_ok = None;
            if kind == "skew" {
                let u = d1.cross(d2);
                let c = cas_eval("abs(wx*ux+wy*uy+wz*uz)/sqrt(ux^2+uy^2+uz^2)", &[("wx", (p2 - p1).x), ("wy", (p2 - p1).y), ("wz", (p2 - p1).z), ("ux", u.x), ("uy", u.y), ("uz", u.z)]);
                cas_ok = check("skew distance", agree(dist, c), dist)?;
            }
            for p in [p1, p2, pa, pb] {
                bounds.add(p);
            }
            let reach = ((bounds.hi - bounds.lo).len().max(3.0) * 0.45).max(dist);
            let seg = |p: Vec3, d: Vec3, t0: f64| (p + d * (t0 - reach / d.len()), p + d * (t0 + reach / d.len()));
            let l1 = seg(p1, d1, sa);
            let l2 = seg(p2, d2, tb);
            for p in [l1.0, l1.1, l2.0, l2.1, pa, pb] {
                bounds.add(p);
                fit_pts.push(p);
            }
            let (c1, c2) = (colour(&pal, &a.line.as_ref().and_then(|l| l.color.clone()), BLUE)?, colour(&pal, &a.line2.as_ref().and_then(|l| l.color.clone()), ORANGE)?);
            let span = (bounds.hi - bounds.lo).len().max(2.0);
            sc_items.push(Box::new(move |sc| {
                for (l, c, name) in [(l1, c1, "line 1"), (l2, c2, "line 2")] {
                    let n = 20;
                    for k in 0..n {
                        sc.add_polyline(Polyline::new(vec![l.0.lerp(l.1, k as f64 / n as f64), l.0.lerp(l.1, (k + 1) as f64 / n as f64)], c, 4.0));
                    }
                    tag(sc, l.1, name, c, 24.0, 0.0, -14.0);
                }
                if kind == "intersect" {
                    dot_at(sc, pa, span * 0.025, GOLD);
                    tag(sc, pa, &format!("P = {}", vec_text(pa)), GOLD, 26.0, 16.0, 30.0);
                } else {
                    dashed(sc, pa, pb, GOLD, 3.5);
                    dot_at(sc, pa, span * 0.018, GOLD);
                    dot_at(sc, pb, span * 0.018, GOLD);
                    tag(sc, pa.lerp(pb, 0.5), &format!("d = {}", num(dist)), GOLD, 26.0, 16.0, -10.0);
                }
            }));
            hud.push((format!("line 1: {} + s {}", vec_text(p1), vec_text(d1)), BLUE, 24.0));
            hud.push((format!("line 2: {} + t {}", vec_text(p2), vec_text(d2)), ORANGE, 24.0));
            hud.push((
                match kind {
                    "intersect" => format!("the lines meet at P = {}", vec_text(pa)),
                    "skew" => format!("skew lines: closest approach d = {}", num(dist)),
                    _ => format!("parallel lines: distance d = {}", num(dist)),
                },
                GOLD,
                26.0,
            ));
            data = json!({"result": kind, "distance": dist, "closest_on_line1": [pa.x, pa.y, pa.z], "closest_on_line2": [pb.x, pb.y, pb.z], "s": sa, "t": tb, "cas_check": cas_ok});
            summary = format!("line and line: {kind}");
        }
        other => return Err(ToolError(format!("unknown mode `{other}` (cross, line_plane, plane_plane, line_line)"))),
    }

    // axes ranges: tick-aligned box round the bounds, sparse ticks
    let span = (bounds.hi - bounds.lo).x.max((bounds.hi - bounds.lo).y).max((bounds.hi - bounds.lo).z).max(1.0);
    let step = nice_step_f(span * 1.5);
    let pad = span * 0.06;
    let rng = |lo: f64, hi: f64| [if lo < -1e-9 { ((lo - pad) / step).floor() * step } else { 0.0 }, if hi > 1e-9 { ((hi + pad) / step).ceil() * step } else if lo < -1e-9 { 0.0 } else { step }, step];
    let r = [rng(bounds.lo.x, bounds.hi.x), rng(bounds.lo.y, bounds.hi.y), rng(bounds.lo.z, bounds.hi.z)];
    let (lo, hi) = (Vec3::new(r[0][0], r[1][0], r[2][0]), Vec3::new(r[0][1], r[1][1], r[2][1]));
    let rad = ((hi - lo).len() / 2.0).max(1.0);
    let mut cam0 = camera_from(&a.camera, rect, bounds.centre(), rad, 32.0, 24.0)?;
    let floor_on = a.floor.unwrap_or(!flat);
    let labels = a.labels.unwrap_or(true);
    if a.camera.as_ref().and_then(|c| c.distance).is_none() {
        cam0.viewport.cy += if labels { 28.0 } else { 0.0 };
        let mut pts = fit_pts.clone();
        for k in 0..3 {
            for e in [r[k][0], r[k][1]] {
                let mut p = [0.0; 3];
                p[k] = e * 1.12;
                pts.push(Vec3::from_arr(p));
            }
        }
        cam0.fit(&pts, 0.8);
    }
    let mut sc = Scene3d::new(cam0.key_light(), flat);
    if floor_on {
        add_floor(&mut sc, r, r[2][0]);
    } else if !flat {
        sc.floor_z = Some(r[2][0]);
    }
    if a.axes.unwrap_or(true) {
        add_axes(&mut sc, r, &[]);
    }
    for f in sc_items {
        f(&mut sc);
    }
    if labels {
        // a fixed screen block at the top left: anchored on the camera target, which projects to the viewport centre
        let (cx, cy) = (cam0.viewport.cx, cam0.viewport.cy);
        let mut y = rect[1] + 30.0;
        for (t, c, size) in &hud {
            let mut lb = Label::new(cam0.target, t, *c);
            lb.size = *size;
            lb.align = "left";
            lb.dx = rect[0] + 40.0 - cx;
            lb.dy = y - cy;
            lb.bias = -2000.0;
            sc.add_label(lb);
            y += size * 1.35;
        }
    }

    let (cams, fps, delay) = orbit_cams(cam0, &a.orbit)?;
    let start = a.begin.unwrap_or_else(|| super::physics::default_start(s.doc(), None));
    if !(start.is_finite() && start >= 0.0) {
        return Err("begin must be a time >= 0".into());
    }
    let views: Vec<(&Scene3d, &Camera)> = cams.iter().map(|c| (&sc, c)).collect();
    let nframes = views.len();
    let (groups, count, end) = s.edit(|d| {
        super::physics::fresh_check(d, &base)?;
        if !flat {
            put_backdrop(d, &format!("{base}_bg"))?;
        }
        emit_views(d, &base, &views, start, start + delay, fps)
    })?;
    let mut out = Outcome::new(format!("vector3d `{base}` ({mode}): {summary}, {count} objects in {nframes} view(s)"));
    out.created = groups.iter().cloned().chain((!flat).then(|| format!("{base}_bg"))).collect();
    let mut dm = data.as_object().cloned().unwrap_or_default();
    dm.insert("mode".into(), json!(mode));
    dm.insert("frames".into(), json!(nframes));
    dm.insert("objects".into(), json!(count));
    dm.insert("groups".into(), json!(groups));
    dm.insert("camera".into(), json!({"azimuth": cams[0].azimuth_deg, "elevation": cams[0].elevation_deg, "distance": cams[0].distance}));
    dm.insert("start".into(), json!(start));
    dm.insert("end".into(), json!((end * 1000.0).round() / 1000.0));
    out.data = Value::Object(dm);
    Ok(out)
}
