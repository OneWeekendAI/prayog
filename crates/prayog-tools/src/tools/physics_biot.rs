//! Physics toolset: `phys_biot`. Magnetic fields of currents in 3D (the `geom3d` camera), `mode` wire | element | loop | solenoid |
//! force: the long straight wire (concentric field circles, B = mu0 I / 2 pi r, right-hand rule), one current element (the
//! Biot-Savart vector dB = mu0 I dl x r_hat / 4 pi r^2), a circular loop (on-axis and centre field, field lines), a cut-away
//! solenoid (uniform inside, weak outside) and the force between two parallel wires. The maths lives in `crate::physics::biot`.
//! Three cards: the picture (no world axes), the readouts and the law (TeX).
use super::build::n;
use super::physics::*;
use super::physics_emwave::{eng, num, sci4, sig};
use super::physics_gauss::{fin, Card, Ctx};
use super::physics_look::{auto_look, hide_world_scale, is_25d, put_plate_rect, CARD_TITLE_DROP};
use crate::geom3d::{Camera, Projection, Vec3, Viewport};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::biot as bs;
use crate::physics::biot::V3;
use crate::registry::ToolDef;
use crate::session::Session;
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use std::f64::consts::{PI, TAU};

const C_I: &str = "#ffd166";
const C_I2: &str = "#ff9e57";
const C_B: &str = "#4fc3f7";
const C_BV: &str = "#80f0ff";
const C_R: &str = "#c9ced6";
const C_F: &str = "#ef5350";

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_biot", "physics", 2, "Magnetic fields of steady currents in 3D, `mode` wire | element | loop | solenoid | force. `wire` (default): a long straight wire with concentric field circles at r, 2r and 3r, arrows that shrink as 1/r, the right-hand rule and B = mu0 I / (2 pi r) at the distance `r` (m, default 0.05) for the current `current` (A, default 10). `element`: one current element `dl` (vector in m, default [0, 0.01, 0]) carrying `current` at the origin and the field point `point` (m, default [0.05, -0.03, 0.012]): the Biot-Savart vector dB = mu0 I dl x r_hat / (4 pi r^2) drawn at the point, perpendicular to both dl and r, with the plane of dl and r. `loop`: a circular loop of `radius` (m, default 0.05) and `turns` (default 1) with the field lines in a plane through the axis, the centre field B = mu0 N I / (2 R) and the on-axis field B = mu0 N I R^2 / (2 (R^2 + x^2)^(3/2)) at the axial distance `x` (m, default R). `solenoid`: a cut-away coil (`turns_per_m` n, default 1000; `length` m, default 0.5; `radius` m, default 0.04; `current` default 2 A): uniform B = mu0 n I inside, half of it at the ends (finite-length formula), weak return field outside. `force`: two long parallel wires `distance` apart (m, default 0.1) with `current` and `current2` (signed; opposite signs repel; default equal): F/L = mu0 I1 I2 / (2 pi d), attraction or repulsion. A card of the law in TeX. Static layout, revealed over 0.8 s and held `hold` seconds (default 4); 2.5D card look by default, `style: \"flat\"` opts out. Refuses a non-positive current, radius, distance, length or turns, a zero dl, a field point on the element or on the wire, a point on the wire in `wire` mode (r below 1e-6 m) and an unknown mode. Returns the mode, the inputs, b (T) and the other readouts (b_centre, b_axis, b_inside, b_end, force_per_length, b_vec, b_dir, r_vec, force_dir).", BiotArgs, r#"{"id":"bs","mode":"wire","current":10,"r":0.05}"#, phys_biot)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BiotArgs {
    /// Id prefix (default `bs`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `wire` (default), `element`, `loop`, `solenoid` or `force`.
    pub mode: Option<String>,
    /// Current in amperes (default 10; solenoid 2; element 5; loop 5; must be positive).
    pub current: Option<f64>,
    /// `force`: the second current in A, signed (default: equal to `current`; negative = opposite direction).
    pub current2: Option<f64>,
    /// `wire`: distance from the wire in metres (default 0.05).
    pub r: Option<f64>,
    /// `element`: the current element `dl` as a vector `[x, y, z]` in metres (default [0, 0.01, 0]).
    pub dl: Option<[f64; 3]>,
    /// `element`: the field point `[x, y, z]` in metres from the element (default [0.05, -0.03, 0.012]).
    pub point: Option<[f64; 3]>,
    /// `loop` / `solenoid`: radius in metres (default 0.05 loop, 0.04 solenoid).
    pub radius: Option<f64>,
    /// `loop`: number of turns (default 1).
    pub turns: Option<f64>,
    /// `loop`: distance along the axis for the on-axis field, metres (default the radius).
    pub x: Option<f64>,
    /// `solenoid`: turns per metre (default 1000).
    pub turns_per_m: Option<f64>,
    /// `solenoid`: length in metres (default 0.5).
    pub length: Option<f64>,
    /// `force`: separation of the wires in metres (default 0.1).
    pub distance: Option<f64>,
    /// Drawing area `[x_min, y_min, x_max, y_max]` in world metres (default: inset in the world).
    pub rect: Option<[f64; 4]>,
    /// Drawing area `[width, height]` in metres, centred in the world (instead of `rect`).
    pub size: Option<[f64; 2]>,
    /// Look: `2.5d` (default; inherits the world's `style`) or `flat`.
    pub style: Option<String>,
    /// Fade every object this tool created out over 0.45 s after the hold (default false).
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline).
    pub start: Option<f64>,
    /// Seconds the picture is held after the reveal (default 4).
    pub hold: Option<f64>,
}

/// A 3D drawing primitive in picture units (physics axes: y up the screen, x right, z towards the viewer).
enum Prim {
    Line { label: &'static str, pts: Vec<V3>, color: &'static str, width: f64, dash: bool },
    Poly { pts: Vec<V3>, color: &'static str },
    Arrow { from: V3, to: V3, color: &'static str },
    Chip { at: V3, dx: f64, dy: f64, text: String, color: &'static str, align: &'static str },
}
use Prim::*;

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Wire,
    Element,
    Loop,
    Solenoid,
    Force,
}

/// Validated physical inputs.
struct P {
    mode: Mode,
    i: f64,
    i2: f64,
    r: f64,
    dl: V3,
    pt: V3,
    rad: f64,
    turns: f64,
    x: f64,
    nn: f64,
    len: f64,
    dist: f64,
}

fn v(x: f64, y: f64, z: f64) -> V3 {
    [x, y, z]
}
fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn circle(c: V3, r: f64, n_: usize) -> Vec<V3> {
    // in the horizontal plane (x, z) around the vertical axis through `c`
    (0..=n_).map(|k| { let a = TAU * k as f64 / n_ as f64; v(c[0] + r * a.cos(), c[1], c[2] + r * a.sin()) }).collect()
}
/// Short arrow along a curve: from point `a` to point `b`.
fn arr(a: V3, b: V3, color: &'static str) -> Prim {
    Arrow { from: a, to: b, color }
}
fn chip(at: V3, dx: f64, dy: f64, text: &str, color: &'static str) -> Prim {
    Chip { at, dx, dy, text: text.to_string(), color, align: "center" }
}

fn prims_wire(p: &P) -> Vec<Prim> {
    let mut o = vec![];
    for k in 1..=3 {
        let r = k as f64;
        o.push(Line { label: "field circle", pts: circle(v(0.0, 0.0, 0.0), r, 72), color: C_B, width: 3.2 - 0.5 * r, dash: false });
    }
    for y in [-1.5, 1.5] {
        o.push(Line { label: "field circle", pts: circle(v(0.0, y, 0.0), 1.0, 48), color: C_B, width: 1.4, dash: true });
    }
    o.push(Line { label: "wire", pts: vec![v(0.0, -1.9, 0.0), v(0.0, 1.9, 0.0)], color: C_I, width: 7.0, dash: false });
    o.push(arr(v(0.0, 0.8, 0.0), v(0.0, 2.3, 0.0), C_I));
    o.push(chip(v(0.0, 2.3, 0.0), 22.0, 6.0, "I", C_I));
    // field arrows at one azimuth on the three circles, length ~ 1/r
    let a = 0.55f64;
    for (k, tx) in [(1.0, "B"), (2.0, "B/2"), (3.0, "B/3")] {
        let pos = v(k * a.cos(), 0.0, k * a.sin());
        let d = bs::wire_dir(pos);
        let l = 1.2 / k;
        let tip = add(pos, bs::scale(d, l));
        o.push(arr(pos, tip, C_BV));
        o.push(chip(tip, 0.0, 22.0, tx, C_BV));
    }
    let pp = v(a.cos(), 0.0, a.sin());
    o.push(Line { label: "radius", pts: vec![v(0.0, 0.0, 0.0), pp], color: C_R, width: 2.0, dash: true });
    o.push(chip(bs::scale(pp, 0.5), -22.0, -8.0, "r", C_R));
    let _ = p;
    o
}

fn prims_element(p: &P) -> Vec<Prim> {
    let mut o = vec![];
    let k = 2.8 / bs::len(p.pt);
    let pk = bs::scale(p.pt, k);
    let u = bs::unit(p.dl);
    let db = bs::b_element(p.i, p.dl, p.pt);
    // the plane of dl and r
    let (a, b) = (bs::scale(u, 1.3), bs::scale(u, -1.3));
    o.push(Poly { pts: vec![b, a, add(pk, a), add(pk, b)], color: C_R });
    o.push(Line { label: "radius vector", pts: vec![v(0.0, 0.0, 0.0), pk], color: C_R, width: 2.2, dash: true });
    o.push(chip(bs::scale(pk, 0.5), 0.0, -22.0, "r", C_R));
    o.push(arr(bs::scale(u, -0.6), bs::scale(u, 0.6), C_I));
    o.push(chip(bs::scale(u, 0.6), 30.0, 10.0, "I dl", C_I));
    if bs::len(db) > 1e-30 * (1.0 + bs::len(p.pt)) {
        let tip = add(pk, bs::scale(bs::unit(db), 1.7));
        o.push(arr(pk, tip, C_BV));
        o.push(chip(tip, 0.0, 22.0, "dB", C_BV));
    }
    o.push(chip(pk, 0.0, -22.0, "P", C_TEXT));
    o
}

fn prims_loop(p: &P) -> Vec<Prim> {
    let mut o = vec![];
    let rd = 1.6;
    let ring: Vec<V3> = (0..=72).map(|k| { let a = TAU * k as f64 / 72.0; v(0.0, rd * a.cos(), rd * a.sin()) }).collect();
    o.push(Line { label: "axis", pts: vec![v(-3.4, 0.0, 0.0), v(3.4, 0.0, 0.0)], color: C_R, width: 1.5, dash: true });
    // field lines in the plane z = 0 (unit radius, scaled), upper half and its mirror
    for y0 in [0.25, 0.55, 1.5] {
        let fw = bs::trace_loop_line(1.0, 1.0, 0.0, y0, 1.0, 0.04, 2.0, 1.9, 500);
        let closed = fw.len() > 30 && ((fw[fw.len() - 1].0).hypot(fw[fw.len() - 1].1 - y0) < 0.1);
        let mut line: Vec<(f64, f64)> = if closed {
            fw
        } else {
            let mut bw = bs::trace_loop_line(1.0, 1.0, 0.0, y0, -1.0, 0.04, 2.0, 1.9, 500);
            bw.reverse();
            bw.extend(fw.into_iter().skip(1));
            bw
        };
        line.dedup();
        let pts3 = |m: f64| -> Vec<V3> { line.iter().map(|q| v(q.0 * rd, m * q.1 * rd, 0.0)).collect() };
        for m in [1.0, -1.0] {
            let pts = pts3(m);
            let ia = pts.len() / 3;
            if pts.len() > ia + 4 {
                o.push(arr(pts[ia], pts[ia + 4], C_B));
            }
            o.push(Line { label: "field line", pts, color: C_B, width: 2.2, dash: false });
        }
    }
    o.push(Line { label: "loop", pts: ring, color: C_I, width: 6.0, dash: false });
    // current direction on the loop: dl = (0, -sin, cos)
    for ph in [PI * 0.5, PI * 1.5] {
        let a = |q: f64| v(0.0, rd * q.cos(), rd * q.sin());
        o.push(arr(a(ph - 0.22), a(ph + 0.22), C_I));
    }
    o.push(chip(v(0.0, -rd, 0.0), 0.0, -24.0, "I", C_I));
    // on-axis field arrows: centre and at x
    let xd = (p.x / p.rad) * rd;
    o.push(arr(v(0.0, 0.0, 0.0), v(1.0, 0.0, 0.0), C_BV));
    o.push(chip(v(0.5, 0.0, 0.0), -14.0, -24.0, "B0", C_BV));
    if xd.abs() > 1.3 {
        o.push(arr(v(xd, 0.0, 0.0), v(xd + 1.0 * xd.signum(), 0.0, 0.0), C_BV));
        o.push(Line { label: "axial distance", pts: vec![v(xd, -0.15, 0.0), v(xd, 0.15, 0.0)], color: C_R, width: 2.0, dash: false });
        o.push(chip(v(xd + 0.5 * xd.signum(), 0.0, 0.0), 14.0, 26.0, "Bx", C_BV));
    }
    o.push(Line { label: "radius", pts: vec![v(0.0, 0.0, 0.0), v(0.0, rd, 0.0)], color: C_R, width: 1.8, dash: true });
    o.push(chip(v(0.0, rd, 0.0), -20.0, 6.0, "R", C_R));
    o
}

fn prims_solenoid(p: &P, cam: &Camera) -> Vec<Prim> {
    let mut o = vec![];
    let (rd, ld, turns) = (1.0, 4.0, 12usize);
    let geo = |q: V3| Vec3::new(q[0], -q[2], q[1]);
    let mid_depth = cam.project(Vec3::new(0.0, 0.0, 0.0)).depth;
    // the back half of every winding (the front half is cut away)
    for t in 0..turns {
        let x = -ld / 2.0 + ld * (t as f64 + 0.5) / turns as f64;
        let ring = |ph: f64| v(x, rd * ph.cos(), rd * ph.sin());
        let m = 48;
        let back: Vec<bool> = (0..m).map(|k| cam.project(geo(ring(TAU * k as f64 / m as f64))).depth > mid_depth).collect();
        if let Some(s) = (0..m).find(|&k| back[k] && !back[(k + m - 1) % m]) {
            let mut pts = vec![];
            let mut k = s;
            while back[k % m] && pts.len() <= m {
                pts.push(ring(TAU * (k % m) as f64 / m as f64));
                k += 1;
            }
            // direction of the current in this run (dl = (0, -sin, cos)); arrow at the middle of the first winding
            if t == 3 && pts.len() > 8 {
                let c = pts.len() / 2;
                o.push(Line { label: "winding", pts: pts.clone(), color: C_I, width: 4.0, dash: false });
                o.push(arr(pts[c - 2], pts[c + 2], C_I));
                continue;
            }
            o.push(Line { label: "winding", pts, color: C_I, width: 4.0, dash: false });
        }
    }
    for x in [-ld / 2.0, ld / 2.0] {
        o.push(Line { label: "end of the coil", pts: (0..=48).map(|k| { let a = TAU * k as f64 / 48.0; v(x, rd * a.cos(), rd * a.sin()) }).collect(), color: C_R, width: 1.5, dash: true });
    }
    // inside: uniform field lines along +x
    for y0 in [-0.55, -0.15, 0.15, 0.55] {
        o.push(Line { label: "field line", pts: vec![v(-ld / 2.0 - 0.6, y0, 0.0), v(ld / 2.0 + 0.4, y0, 0.0)], color: C_B, width: 2.6, dash: false });
        o.push(arr(v(0.0, y0, 0.0), v(0.9, y0, 0.0), C_B));
    }
    // outside: the return lines bulge out and round
    let w = 0.35 * ld;
    for (y0, h) in [(0.55, 1.0), (0.15, 2.0)] {
        for s in [1.0, -1.0] {
            let pts: Vec<V3> = (0..=48).map(|k| { let t = PI * k as f64 / 48.0; v((ld / 2.0 + w * t.sin()) * t.cos(), s * (y0 + h * t.sin()), 0.0) }).collect();
            let c = 24;
            o.push(arr(pts[c + 2], pts[c - 2], C_B));
            o.push(Line { label: "return field line", pts, color: C_B, width: 1.6, dash: false });
        }
    }
    o.push(chip(v(0.0, 0.0, 0.0), 0.0, -24.0, "B = μ0 n I", C_BV));
    o.push(chip(v(0.0, 2.15, 0.0), 0.0, 24.0, "weak outside", C_R));
    o.push(chip(v(ld / 2.0, rd, 0.0), 22.0, 14.0, "R", C_R));
    o.push(Line { label: "radius", pts: vec![v(ld / 2.0, 0.0, 0.0), v(ld / 2.0, rd, 0.0)], color: C_R, width: 1.8, dash: true });
    // length dimension under the coil
    o.push(arr(v(0.0, -1.35, 0.0), v(-ld / 2.0, -1.35, 0.0), C_R));
    o.push(arr(v(0.0, -1.35, 0.0), v(ld / 2.0, -1.35, 0.0), C_R));
    o.push(chip(v(0.0, -1.35, 0.0), 0.0, -22.0, "L", C_R));
    let _ = p;
    o
}

fn prims_force(p: &P) -> Vec<Prim> {
    let mut o = vec![];
    let xs = [-1.6, 1.6];
    let attract = p.i * p.i2 > 0.0;
    o.push(Line { label: "field circle of wire 1", pts: circle(v(xs[0], 0.0, 0.0), 3.2, 72), color: C_B, width: 1.8, dash: true });
    for (k, (&x, col)) in xs.iter().zip([C_I, C_I2]).enumerate() {
        let up = if k == 0 || p.i2 > 0.0 { 1.0 } else { -1.0 };
        o.push(Line { label: "wire", pts: vec![v(x, -2.2, 0.0), v(x, 2.2, 0.0)], color: col, width: 7.0, dash: false });
        o.push(arr(v(x, 0.9 * (1.0 - up) * 0.0 + (if up > 0.0 { 1.0 } else { 1.9 }), 0.0), v(x, if up > 0.0 { 2.7 } else { -0.2 }, 0.0), col));
        o.push(chip(v(x, if up > 0.0 { 2.7 } else { 2.3 }, 0.0), if k == 0 { -24.0 } else { 24.0 }, 8.0, if k == 0 { "I1" } else { "I2" }, col));
    }
    // force on each wire
    let s = if attract { 1.0 } else { -1.0 };
    o.push(arr(v(xs[0], -1.0, 0.0), v(xs[0] + 1.1 * s, -1.0, 0.0), C_F));
    o.push(arr(v(xs[1], -1.0, 0.0), v(xs[1] - 1.1 * s, -1.0, 0.0), C_F));
    o.push(chip(v(xs[0] + 0.55 * s, -1.0, 0.0), 0.0, -22.0, "F", C_F));
    o.push(chip(v(xs[1] - 0.55 * s, -1.0, 0.0), 0.0, -22.0, "F", C_F));
    // B of wire 1 at wire 2 (right-hand rule: points away from the viewer, drawn along -z)
    o.push(arr(v(xs[1], 0.4, 0.0), v(xs[1], 0.4, -1.4), C_BV));
    o.push(chip(v(xs[1], 0.4, -1.4), 24.0, 8.0, "B1", C_BV));
    // separation
    o.push(arr(v(0.0, 1.6, 0.0), v(xs[0], 1.6, 0.0), C_R));
    o.push(arr(v(0.0, 1.6, 0.0), v(xs[1], 1.6, 0.0), C_R));
    o.push(chip(v(0.0, 1.6, 0.0), 0.0, 22.0, "d", C_R));
    o
}

/// Everything a mode shows besides the picture.
struct Info {
    title: String,
    lines: Vec<(String, &'static str)>,
    laws: Vec<(&'static str, &'static str)>,
    data: serde_json::Value,
    summary: String,
}

fn tvec(a: V3) -> String {
    format!("({}, {}, {})", sci_s(a[0]), sci_s(a[1]), sci_s(a[2]))
}
fn sci_s(x: f64) -> String {
    if x == 0.0 || x.abs() < 1e-300 { "0".into() } else { sci4(x) }
}
fn tesla(x: f64) -> String {
    if x == 0.0 { "0 T".into() } else { eng(x, "T") }
}

fn describe(p: &P) -> Info {
    match p.mode {
        Mode::Wire => {
            let b = bs::b_wire(p.i, p.r);
            Info {
                title: "Long straight wire: B circles the current".into(),
                lines: vec![
                    (format!("I = {} A", num(p.i)), C_I),
                    (format!("r = {}", eng(p.r, "m")), C_R),
                    (format!("B = μ0 I / 2π r = {}", tesla(b)), C_BV),
                    (format!("B at double r = {}", tesla(bs::b_wire(p.i, 2.0 * p.r))), C_B),
                    (format!("B at triple r = {}", tesla(bs::b_wire(p.i, 3.0 * p.r))), C_B),
                    ("B follows the right-hand rule".into(), C_TEXT),
                    ("thumb along I, fingers curl along B".into(), C_TEXT),
                ],
                laws: vec![("Long straight wire", r"B=\frac{\mu_0 I}{2\pi r}"), ("Ampere's law", r"\oint \mathbf{B}\cdot d\mathbf{l}=\mu_0 I")],
                data: json!({"mode": "wire", "current": p.i, "r": p.r, "b": b, "b_2r": b / 2.0, "b_3r": b / 3.0, "b_dir": [0, 0, -1], "note": "b_dir is the direction at the point (x = r, z = 0) for current along +y"}),
                summary: format!("wire: B = {} at r = {}", tesla(b), eng(p.r, "m")),
            }
        }
        Mode::Element => {
            let db = bs::b_element(p.i, p.dl, p.pt);
            let (rl, dll) = (bs::len(p.pt), bs::len(p.dl));
            let sin_t = bs::len(bs::cross(p.dl, p.pt)) / (dll * rl);
            let mag = bs::len(db);
            let dir = bs::unit(db);
            Info {
                title: "Current element: dB is perpendicular to dl and r".into(),
                lines: vec![
                    (format!("I = {} A, |dl| = {}", num(p.i), eng(dll, "m")), C_I),
                    (format!("r = {}, θ = {} deg", eng(rl, "m"), sig((bs::dot(p.dl, p.pt) / (dll * rl)).clamp(-1.0, 1.0).acos().to_degrees(), 4)), C_R),
                    (format!("dB = μ0 I dl sin θ / 4π r² = {}", tesla(mag)), C_BV),
                    (format!("dB = ({}, {}, {})", tesla(db[0]), tesla(db[1]), tesla(db[2])), C_B),
                    ("dB is perpendicular to dl and to r".into(), C_B),
                    ("dB along dl × r (right-hand rule)".into(), C_TEXT),
                    ("dB = 0 along the line of dl".into(), C_TEXT),
                ],
                laws: vec![("Biot-Savart law", r"d\mathbf{B}=\frac{\mu_0}{4\pi}\frac{I\,d\mathbf{l}\times\hat{\mathbf{r}}}{r^2}")],
                data: json!({"mode": "element", "current": p.i, "dl": p.dl, "point": p.pt, "r": rl, "sin_theta": sin_t, "b": mag, "b_vec": db, "b_dir": dir, "r_vec": p.pt}),
                summary: format!("element: dB = {} T at r = {}", tvec(db), eng(rl, "m")),
            }
        }
        Mode::Loop => {
            let bc = bs::b_loop_centre(p.i, p.rad, p.turns);
            let bx = bs::b_loop_axis(p.i, p.rad, p.x, p.turns);
            Info {
                title: "Circular loop: field on the axis".into(),
                lines: vec![
                    (format!("I = {} A, R = {}, N = {} turns", num(p.i), eng(p.rad, "m"), num(p.turns)), C_I),
                    (format!("centre: B = {}", tesla(bc)), C_BV),
                    (format!("x = {}", eng(p.x, "m")), C_R),
                    (format!("axis: B = {}", tesla(bx)), C_BV),
                    (format!("B(x) is {} % of the centre value", sig(100.0 * bx / bc, 4)), C_B),
                    ("B points along the axis (right-hand rule)".into(), C_TEXT),
                    ("far away B falls as 1/x³ (dipole)".into(), C_TEXT),
                ],
                laws: vec![("On the axis", r"B=\frac{\mu_0 N I R^2}{2\left(R^2+x^2\right)^{3/2}}"), ("At the centre", r"B_0=\frac{\mu_0 N I}{2R}")],
                data: json!({"mode": "loop", "current": p.i, "radius": p.rad, "turns": p.turns, "x": p.x, "b_centre": bc, "b_axis": bx, "b_dir": [1, 0, 0]}),
                summary: format!("loop: B centre = {}, B(x) = {}", tesla(bc), tesla(bx)),
            }
        }
        Mode::Solenoid => {
            let bi = bs::b_solenoid_inside(p.nn, p.i);
            let bmid = bs::b_solenoid_axis(p.nn, p.i, p.len, p.rad, 0.0);
            let bend = bs::b_solenoid_axis(p.nn, p.i, p.len, p.rad, p.len / 2.0);
            Info {
                title: "Solenoid: uniform inside, weak outside".into(),
                lines: vec![
                    (format!("I = {} A, n = {} turns/m", num(p.i), num(p.nn)), C_I),
                    (format!("L = {}, R = {}", eng(p.len, "m"), eng(p.rad, "m")), C_R),
                    (format!("inside: B = μ0 n I = {}", tesla(bi)), C_BV),
                    (format!("at the middle: B = {}", tesla(bmid)), C_B),
                    (format!("at an end: B = {} (about half)", tesla(bend)), C_B),
                    (format!("N = n L = {} turns", num((p.nn * p.len).round())), C_TEXT),
                    ("outside B is close to zero".into(), C_TEXT),
                ],
                laws: vec![("Inside a long solenoid", r"B=\mu_0 n I"), ("At an end", r"B_{end}\approx\frac{1}{2}\mu_0 n I")],
                data: json!({"mode": "solenoid", "current": p.i, "turns_per_m": p.nn, "length": p.len, "radius": p.rad, "b_inside": bi, "b_middle": bmid, "b_end": bend, "b_dir": [1, 0, 0]}),
                summary: format!("solenoid: B inside = {}", tesla(bi)),
            }
        }
        Mode::Force => {
            let f = bs::force_per_length(p.i, p.i2, p.dist);
            let b1 = bs::b_wire(p.i, p.dist);
            let attract = f > 0.0;
            Info {
                title: if attract { "Parallel currents attract" } else { "Opposite currents repel" }.into(),
                lines: vec![
                    (format!("I1 = {} A, I2 = {} A", num(p.i), num(p.i2)), C_I),
                    (format!("d = {}", eng(p.dist, "m")), C_R),
                    (format!("B1 at the second wire = {}", tesla(b1)), C_BV),
                    (format!("F/L = μ0 I1 I2 / 2π d = {} N/m", sci4(f.abs())), C_F),
                    (if attract { "same direction: the wires attract" } else { "opposite directions: they repel" }.to_string(), C_TEXT),
                    ("F = I2 L × B1 on the second wire".into(), C_TEXT),
                    ("equal and opposite on the first wire".into(), C_TEXT),
                ],
                laws: vec![("Force per length", r"\frac{F}{L}=\frac{\mu_0 I_1 I_2}{2\pi d}")],
                data: json!({"mode": "force", "current": p.i, "current2": p.i2, "distance": p.dist, "force_per_length": f.abs(), "attractive": attract, "b1_at_wire2": b1, "force_dir": if attract { [-1, 0, 0] } else { [1, 0, 0] }, "note": "force_dir is the force on wire 2 (wire 1 at lower x)"}),
                summary: format!("force: F/L = {} N/m, {}", sci4(f.abs()), if attract { "attraction" } else { "repulsion" }),
            }
        }
    }
}

fn phys_biot(s: &mut Session, a: BiotArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "bs".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let hold = fin(a.hold.unwrap_or(4.0), "hold")?;
    if hold <= 0.0 {
        return Err(ToolError("hold must be positive".into()));
    }
    let mode_name = a.mode.clone().unwrap_or_else(|| "wire".into()).to_lowercase();
    let mode = match mode_name.as_str() {
        "wire" => Mode::Wire,
        "element" => Mode::Element,
        "loop" => Mode::Loop,
        "solenoid" => Mode::Solenoid,
        "force" => Mode::Force,
        o => return Err(ToolError(format!("unknown mode `{o}` (`wire`, `element`, `loop`, `solenoid` or `force`)"))),
    };
    let pos = |val: Option<f64>, def: f64, what: &str, hi: f64| -> Result<f64> {
        let x = fin(val.unwrap_or(def), what)?;
        if x <= 0.0 {
            return Err(ToolError(format!("{what} must be positive, got {}", sig(x, 4))));
        }
        if x > hi {
            return Err(ToolError(format!("{what} must be at most {}, got {}", num(hi), sig(x, 4))));
        }
        Ok(x)
    };
    let def_i = match mode {
        Mode::Wire | Mode::Force => 10.0,
        Mode::Solenoid => 2.0,
        _ => 5.0,
    };
    let i = pos(a.current, def_i, "current", 1e6)?;
    let r = pos(a.r, 0.05, "r", 1e3)?;
    if r < 1e-6 {
        return Err(ToolError("r must be at least 1e-6 m: the field of a wire diverges on it".into()));
    }
    let def_rad = if mode == Mode::Solenoid { 0.04 } else { 0.05 };
    let rad = pos(a.radius, def_rad, "radius", 1e3)?;
    let turns = pos(a.turns, 1.0, "turns", 1e6)?;
    let nn = pos(a.turns_per_m, 1000.0, "turns_per_m", 1e7)?;
    let len = pos(a.length, 0.5, "length", 1e3)?;
    let dist = pos(a.distance, 0.1, "distance", 1e3)?;
    let i2 = fin(a.current2.unwrap_or(i), "current2")?;
    if i2 == 0.0 || i2.abs() > 1e6 {
        return Err(ToolError(format!("current2 must be non-zero and at most 1e6 A in size, got {}", sig(i2, 4))));
    }
    let x = fin(a.x.unwrap_or(rad), "x")?;
    if x.abs() > 1e3 {
        return Err(ToolError("x must be within 1000 m of the loop".into()));
    }
    let dl = a.dl.unwrap_or([0.0, 0.01, 0.0]);
    let pt = a.point.unwrap_or([0.05, -0.03, 0.012]);
    for (nm, vv) in [("dl", dl), ("point", pt)] {
        if !vv.iter().all(|c| c.is_finite() && c.abs() < 1e6) {
            return Err(ToolError(format!("{nm} must be three finite numbers")));
        }
    }
    if mode == Mode::Element {
        if bs::len(dl) < 1e-12 {
            return Err(ToolError("dl must not be zero: give the current element as a vector in metres".into()));
        }
        if bs::len(pt) < 1e-9 {
            return Err(ToolError("point must not sit on the current element (r = 0)".into()));
        }
    }
    let p = P { mode, i, i2, r, dl, pt, rad, turns, x, nn, len, dist };
    let info = describe(&p);
    let mut data = info.data.clone();
    let mut created: Vec<String> = vec![];
    s.edit(|d| {
        let w_ = get_world(d, &wid)?;
        let look = is_25d(&w_, &a.style)?;
        let (xw, yh) = (w_.x[1] - w_.x[0], w_.y[1] - w_.y[0]);
        let start = default_start(d, a.start);
        let t_end = start + 0.8 + hold;
        let area_r = [w_.x[0] + 0.04 * xw, w_.y[0] + 0.05 * yh, w_.x[1] - 0.04 * xw, w_.y[1] - 0.05 * yh];
        let rc = match (a.rect, a.size) {
            (Some(_), Some(_)) => return Err(ToolError("give `rect` or `size`, not both".into())),
            (Some(r), None) => r,
            (None, Some(sz)) => {
                check_pos(sz[0], "size width")?;
                check_pos(sz[1], "size height")?;
                let (mx, my) = ((area_r[0] + area_r[2]) / 2.0, (area_r[1] + area_r[3]) / 2.0);
                [mx - sz[0] / 2.0, my - sz[1] / 2.0, mx + sz[0] / 2.0, my + sz[1] / 2.0]
            }
            (None, None) => area_r,
        };
        let eps = 1e-9;
        if !rc.iter().all(|x| x.is_finite()) || rc[2] <= rc[0] || rc[3] <= rc[1] {
            return Err(ToolError("rect is [x_min, y_min, x_max, y_max] with max above min".into()));
        }
        if rc[0] < w_.x[0] - eps || rc[2] > w_.x[1] + eps || rc[1] < w_.y[0] - eps || rc[3] > w_.y[1] + eps {
            return Err(ToolError(format!("the drawing does not fit in the world: rect {:?} m is outside x {}..{} m, y {}..{} m", rc, n(w_.x[0]), n(w_.x[1]), n(w_.y[0]), n(w_.y[1]))));
        }
        let (rw, rh) = (rc[2] - rc[0], rc[3] - rc[1]);
        if rh * w_.sy < 440.0 || rw * w_.sx < 1000.0 {
            return Err(ToolError(format!("the drawing area ({} by {} px) is too small for the picture, readouts and law (needs at least 1000 by 440 px; a world 20 m by 9 m gives 1088 by 490 px): enlarge `rect` or `size`", (rw * w_.sx).round(), (rh * w_.sy).round())));
        }
        hide_world_scale(d, &wid);
        let gx = 14.0 / w_.sx;
        let gy = 14.0 / w_.sy;
        let split = rc[0] + 0.55 * rw;
        let ysplit = rc[3] - 0.56 * rh;
        let mk = |r: [f64; 4]| Card { r, sx: w_.sx, sy: w_.sy };
        let pc = mk([rc[0], rc[1], split - gx / 2.0, rc[3]]);
        let rd = mk([split + gx / 2.0, ysplit + gy / 2.0, rc[2], rc[3]]);
        let mc = mk([split + gx / 2.0, rc[1], rc[2], ysplit - gy / 2.0]);
        let mut c = Ctx { id: id.clone(), wid: wid.clone(), created: vec![] };
        for (nm, cd) in [("picture", pc), ("readout", rd), ("law", mc)] {
            let pid = format!("plate_{id}_{nm}");
            if look {
                put_plate_rect(d, &pid, &wid, &w_, cd.r, start, &mut c.created)?;
            } else {
                let q = cd.r;
                let q4 = vec![[n(q[0]), n(q[1])], [n(q[2]), n(q[1])], [n(q[2]), n(q[3])], [n(q[0]), n(q[3])]];
                c.add(d, json!({"id": pid, "label": "panel", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 2, "points": q4}), true, start)?;
            }
        }
        let (vx0, vy0, vx1, vy1) = (18.0, 18.0, pc.w() - 18.0, pc.h() - 64.0);
        c.text(d, "title", &info.title, pc.pt(16.0, pc.h() - CARD_TITLE_DROP), C_TEXT, "left", start)?;
        let vb = vec![pc.pt(vx0, vy0), pc.pt(vx1, vy0), pc.pt(vx1, vy1), pc.pt(vx0, vy1)];
        c.add(d, json!({"id": format!("{id}_view"), "label": "picture area", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 1.5, "fill": "#0b1224", "fill_opacity": 0.9, "points": vb}), false, start)?;

        // ---- the 3D view: physics (x, y, z) -> geom3d (x, -z, y): y up the screen, x to the right, z towards the viewer
        let cam = Camera {
            target: Vec3::new(0.0, 0.0, 0.0),
            distance: 30.0,
            azimuth_deg: match mode {
                Mode::Solenoid => -62.0,
                Mode::Loop => -34.0,
                _ => -58.0,
            },
            elevation_deg: match mode {
                Mode::Solenoid => 26.0,
                Mode::Wire => 34.0,
                Mode::Loop => 22.0,
                Mode::Element => 30.0,
                Mode::Force => 24.0,
            },
            fov_deg: 35.0,
            projection: Projection::Orthographic,
            viewport: Viewport { cx: 0.0, cy: 0.0, w: 100.0, h: 100.0 },
        };
        let raw = |q: V3| {
            let pr = cam.project(Vec3::new(q[0], -q[2], q[1]));
            (pr.x, -pr.y)
        };
        let prims = match mode {
            Mode::Wire => prims_wire(&p),
            Mode::Element => prims_element(&p),
            Mode::Loop => prims_loop(&p),
            Mode::Solenoid => prims_solenoid(&p, &cam),
            Mode::Force => prims_force(&p),
        };
        let mut bb = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        let mut grow = |q: V3| {
            let pr = raw(q);
            bb = [bb[0].min(pr.0), bb[1].min(pr.1), bb[2].max(pr.0), bb[3].max(pr.1)];
        };
        for pr in &prims {
            match pr {
                Line { pts, .. } | Poly { pts, .. } => pts.iter().for_each(|&q| grow(q)),
                Arrow { from, to, .. } => {
                    grow(*from);
                    grow(*to);
                }
                Chip { at, .. } => grow(*at),
            }
        }
        let (ax0, ax1, ay0, ay1) = (vx0 + 52.0, vx1 - 52.0, vy0 + 40.0, vy1 - 40.0);
        let sc = ((ax1 - ax0) / (bb[2] - bb[0]).max(1e-9)).min((ay1 - ay0) / (bb[3] - bb[1]).max(1e-9));
        let (ox, oy) = (ax0 + ((ax1 - ax0) - sc * (bb[2] - bb[0])) / 2.0 - sc * bb[0], ay0 + ((ay1 - ay0) - sc * (bb[3] - bb[1])) / 2.0 - sc * bb[1]);
        let scr = |q: V3| {
            let pr = raw(q);
            (ox + sc * pr.0, oy + sc * pr.1)
        };
        for (k, pr) in prims.iter().enumerate() {
            let nm = format!("p{k}");
            match pr {
                Line { label, pts, color, width, dash } => {
                    let pp: Vec<[String; 2]> = pts.iter().map(|&q| { let s_ = scr(q); pc.pt(s_.0, s_.1) }).collect();
                    c.line(d, &nm, label, pp, color, *width, *dash, None, start)?;
                }
                Poly { pts, color } => {
                    let pp: Vec<[String; 2]> = pts.iter().map(|&q| { let s_ = scr(q); pc.pt(s_.0, s_.1) }).collect();
                    c.line(d, &nm, "plane of dl and r", pp, color, 1.2, false, Some(color), start)?;
                }
                Arrow { from, to, color } => c.arrow(d, &nm, &pc, scr(*from), scr(*to), color, start)?,
                Chip { at, dx, dy, text, color, align } => {
                    let q = scr(*at);
                    c.chip(d, &nm, &pc, text, q.0 + dx, q.1 + dy, align, color, start)?;
                }
            }
        }

        // ---- readouts
        c.text(d, "rd_title", "Readouts", rd.pt(16.0, rd.h() - CARD_TITLE_DROP), C_MUTED, "left", start)?;
        c.text(d, "rd_mode", &mode_name, rd.pt(rd.w() - 16.0, rd.h() - CARD_TITLE_DROP), C_MUTED, "right", start)?;
        for (i_, (t, colr)) in info.lines.iter().enumerate() {
            c.text(d, &format!("rd{}", i_ + 1), t, rd.pt(16.0, rd.h() - 58.0 - 23.0 * i_ as f64), colr, "left", start)?;
        }

        // ---- the law
        c.text(d, "law_title", "The law", mc.pt(16.0, mc.h() - CARD_TITLE_DROP), C_MUTED, "left", start)?;
        let widest = info.laws.iter().map(|t| prayog_core::math::layout(t.1, true).map(|l| l.width as f64).unwrap_or(8.0)).fold(1.0, f64::max);
        let size = (24.0f64).min((mc.w() - 32.0 - 190.0) / widest);
        let (top, bot) = (mc.h() - 50.0, 6.0);
        let row = (top - bot) / info.laws.len() as f64;
        for (i_, (name, tex)) in info.laws.iter().enumerate() {
            let lay = prayog_core::math::layout(tex, true).map_err(ToolError)?;
            let cy = top - row * (i_ as f64 + 0.5);
            let base_y = cy - 0.5 * (lay.ascent as f64 - lay.descent as f64) * size;
            let at = mc.pt(16.0, base_y);
            c.add(d, json!({"id": format!("{id}_law{}", i_ + 1), "label": format!("Law: {name}"), "type": "math", "tex": tex, "on": wid, "at": at, "size": size, "align": "left", "display": true, "color": C_TEXT}), false, start)?;
            c.text(d, &format!("law{}_name", i_ + 1), name, mc.pt(mc.w() - 16.0, cy - 6.0), C_MUTED, "right", start)?;
        }

        let mut data2 = data.clone();
        data2["start"] = json!(start);
        data2["end"] = json!(r3(t_end));
        data2["motion_end"] = json!(r3(t_end));
        if look {
            auto_look(d, &c.created, &[]);
        }
        created = c.created.clone();
        if a.fade_out.unwrap_or(false) {
            let fo = fade_created(d, &created, &wid, t_end);
            data2["fade_out_at"] = json!(fo);
            data2["chain_start"] = json!(r3(fo + 0.15));
        }
        data = data2;
        Ok(())
    })?;
    Ok(Outcome::new(format!("biot `{id}` ({mode_name}): {}", info.summary)).created(created).data(data))
}
