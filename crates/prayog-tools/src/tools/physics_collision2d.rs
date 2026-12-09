//! Physics toolset, part 15: `phys_collision2d`. An oblique collision of two frictionless discs with coefficient of restitution `e`,
//! animated in slow motion by one tracker `<id>_t` (physical seconds). The arena shows the discs approaching and separating, the line
//! of impact and the tangent through the contact point (dashed), and velocity arrows labelled at their tips (before the contact, then
//! after). Below, two cards show the momentum vectors before (left) and after (right) with the total momentum, and a readout card
//! gives v1', v2', the deflection angles, KE before and after, KE lost and the total momentum. The maths lives in
//! `crate::physics::collision2d`; the tool asserts that momentum is conserved and that the energy loss equals the closed form.
use super::build::n;
use super::physics::*;
use super::physics_look::{auto_look, hide_world_scale, is_25d, put_plate_rect};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::collision2d::{self as c2, V2};
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

const C1: &str = "#58c4dd";
const C2: &str = "#ff8a65";
const C_IMPACT: &str = "#81c784";
const C_TANGENT: &str = "#ba68c8";
const C_P: &str = "#ffd166";

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_collision2d", "physics", 2, "An oblique collision of two frictionless discs (masses `m1`, `m2`, optional radii `r1`, `r2`, velocities `v1` and `v2` as [vx, vy] in m/s) with coefficient of restitution `e` (0 to 1, default 1), animated in slow motion. The contact geometry is an impact parameter `b` (m, signed, |b| < r1 + r2; default half of r1 + r2) or the start positions `p1` and `p2` (then the time of contact follows). At contact the normal n points along the line of centres; the tangential velocity components are unchanged (no friction) and the normal ones follow v1n' = (m1 v1n + m2 v2n + m2 e (v2n - v1n)) / (m1 + m2), v2n' analogous. Drawn: the discs approaching and separating, the line of impact and the tangent (dashed), velocity arrows labelled at their tips, momentum vectors before (left card) and after (middle card) with the total momentum P (unchanged), and readouts for v1', v2', the deflection angles, KE before and after, KE lost = (1 - e^2) mu v_rel,n^2 / 2 (mu = m1 m2 / (m1 + m2)) and P. Returns the velocities after, momenta, kinetic energies, the closed-form loss, the angles, the contact normal and the map to the scene.", Collision2dArgs, r#"{"id":"c2d","m1":2,"m2":1,"v1":[3,0],"v2":[0,0],"b":0.4,"e":0.6}"#, phys_collision2d)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Collision2dArgs {
    /// Id prefix (default `c2d`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// Mass of disc 1 in kg.
    pub m1: f64,
    /// Mass of disc 2 in kg.
    pub m2: f64,
    /// Radius of disc 1 in m (default 0.6 sqrt(m1 / max(m1, m2)): equal-density discs).
    pub r1: Option<f64>,
    /// Radius of disc 2 in m (default 0.6 sqrt(m2 / max(m1, m2))).
    pub r2: Option<f64>,
    /// Velocity of disc 1 `[vx, vy]` in m/s.
    pub v1: [f64; 2],
    /// Velocity of disc 2 `[vx, vy]` in m/s (default at rest).
    pub v2: Option<[f64; 2]>,
    /// Impact parameter in m: distance between the centre of disc 2 and the line along which disc 1 moves relative to it (signed, positive
    /// when disc 1 passes on the counter-clockwise side; |b| < r1 + r2; default (r1 + r2) / 2). Not with `p1`, `p2`.
    pub b: Option<f64>,
    /// Start position of disc 1 `[x, y]` in m (give both `p1` and `p2`, or neither). The discs must meet.
    pub p1: Option<[f64; 2]>,
    /// Start position of disc 2 `[x, y]` in m.
    pub p2: Option<[f64; 2]>,
    /// Coefficient of restitution, 0 (stick along the normal) to 1 (elastic); default 1.
    pub e: Option<f64>,
    /// Drawing area `[x_min, y_min, x_max, y_max]` in world metres (default: inset in the world).
    pub rect: Option<[f64; 4]>,
    /// Drawing area `[width, height]` in metres, centred in the world (instead of `rect`).
    pub size: Option<[f64; 2]>,
    /// Look: `2.5d` (default; inherits the world's `style`) or `flat`.
    pub style: Option<String>,
    /// Seconds the motion lasts on screen (default 8): slow motion of the physical time shown.
    pub duration: Option<f64>,
    /// Fade every object this tool created out over 0.45 s, ending when the motion ends (default false).
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline); the motion starts 0.8 s later.
    pub start: Option<f64>,
}

fn f2(v: f64) -> String {
    n((v * 100.0).round() / 100.0)
}
fn f3(v: f64) -> String {
    n((v * 1000.0).round() / 1000.0)
}
/// A number with exactly two decimals (never `-0.00`).
fn d2(v: f64) -> String {
    let s = format!("{v:.2}");
    if s == "-0.00" {
        "0.00".into()
    } else {
        s
    }
}
/// Distance (px) from a card's top edge down to its title / first readout line.
const CARD_PAD: f64 = 30.0;

fn p2(x: f64, y: f64) -> [String; 2] {
    [n(x), n(y)]
}
fn fin(v: f64, what: &str) -> Result<f64> {
    if v.is_finite() {
        Ok(v)
    } else {
        Err(ToolError(format!("{what} must be a finite number")))
    }
}
fn fin2(v: V2, what: &str) -> Result<V2> {
    if v[0].is_finite() && v[1].is_finite() {
        Ok(v)
    } else {
        Err(ToolError(format!("{what} must be two finite numbers")))
    }
}
fn vstr(v: V2) -> String {
    format!("({}, {})", d2(v[0]), d2(v[1]))
}
fn vunit(v: V2, unit: &str) -> String {
    format!("({} {unit}, {} {unit})", d2(v[0]), d2(v[1]))
}

struct Ctx {
    id: String,
    wid: String,
    created: Vec<String>,
}

impl Ctx {
    fn add(&mut self, d: &mut Doc, v: Value, fade: bool, at: f64, dur: f64) -> Result<String> {
        let id = v["id"].as_str().unwrap_or_default().to_string();
        fresh_check(d, &id)?;
        put(d, v);
        reveal(d, &id, at, dur, fade);
        self.created.push(id.clone());
        Ok(id)
    }
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, d: &mut Doc, name: &str, text: &str, at: [String; 2], size: f64, color: &str, align: &str, t: f64, dur: f64) -> Result<String> {
        let v = text_obj(&format!("{}_{name}", self.id), &self.wid.clone(), text, at, size, color, align);
        self.add(d, v, false, t, dur)
    }
}

fn phys_collision2d(s: &mut Session, a: Collision2dArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "c2d".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let dur = fin(a.duration.unwrap_or(8.0), "duration")?;
    check_pos(dur, "duration")?;
    check_pos(a.m1, "m1")?;
    check_pos(a.m2, "m2")?;
    let (m1, m2) = (a.m1, a.m2);
    let mmax = m1.max(m2);
    let r1 = a.r1.unwrap_or(0.6 * (m1 / mmax).sqrt());
    let r2 = a.r2.unwrap_or(0.6 * (m2 / mmax).sqrt());
    check_pos(r1, "r1")?;
    check_pos(r2, "r2")?;
    let v1 = fin2(a.v1, "v1")?;
    let v2 = fin2(a.v2.unwrap_or([0.0, 0.0]), "v2")?;
    let e = fin(a.e.unwrap_or(1.0), "e")?;
    if !(0.0..=1.0).contains(&e) {
        return Err(ToolError("e must be between 0 and 1".into()));
    }
    let dd = r1 + r2;
    let vr = c2::sub(v1, v2);
    if c2::norm(vr) < 1e-9 {
        return Err(ToolError("v1 and v2 must differ: the discs need a relative velocity to collide".into()));
    }
    // contact geometry: the normal n (from disc 1 to disc 2) and the time of contact
    let (n_vec, tc, b_signed, positions) = match (a.p1, a.p2, a.b) {
        (Some(_), Some(_), Some(_)) => return Err(ToolError("give the impact parameter `b` or the positions `p1` and `p2`, not both".into())),
        (Some(p1), Some(p2), None) => {
            let (p1, p2) = (fin2(p1, "p1")?, fin2(p2, "p2")?);
            let (tc, nv) = c2::contact_from_positions(p1, p2, v1, v2, dd).ok_or_else(|| ToolError("with these positions and velocities the discs never touch (they miss, overlap already, or move apart)".into()))?;
            let u = [vr[0] / c2::norm(vr), vr[1] / c2::norm(vr)];
            let b = c2::dot(c2::sub(p1, p2), [-u[1], u[0]]);
            (nv, tc, b, Some((p1, p2)))
        }
        (None, None, b) => {
            let b = fin(b.unwrap_or(0.5 * dd), "b")?;
            let nv = c2::normal_from_b(v1, v2, dd, b).ok_or_else(|| ToolError(format!("the discs miss: |b| = {} m must be less than r1 + r2 = {} m", f3(b.abs()), f3(dd))))?;
            (nv, 3.0 * dd / c2::norm(vr), b, None)
        }
        _ => return Err(ToolError("give both `p1` and `p2`, or neither".into())),
    };
    let t_end = 2.0 * tc;
    // ---- the physics
    let (u1, u2) = c2::collide(m1, m2, v1, v2, n_vec, e);
    let (p_before, p_after) = (c2::momentum(m1, m2, v1, v2), c2::momentum(m1, m2, u1, u2));
    let (ke0, ke1) = (c2::ke(m1, v1) + c2::ke(m2, v2), c2::ke(m1, u1) + c2::ke(m2, u2));
    let lost_closed = c2::ke_lost_closed(m1, m2, v1, v2, n_vec, e);
    let scale_p = 1.0 + c2::norm(p_before) + m1 * c2::norm(v1) + m2 * c2::norm(v2);
    if c2::norm(c2::sub(p_before, p_after)) > 1e-9 * scale_p {
        return Err(ToolError("internal check failed: momentum not conserved".into()));
    }
    if ((ke0 - ke1) - lost_closed).abs() > 1e-9 * (1.0 + ke0) {
        return Err(ToolError("internal check failed: kinetic energy loss differs from (1 - e^2) mu v_rel,n^2 / 2".into()));
    }
    let tvec = [-n_vec[1], n_vec[0]];
    let (v1n, v2n, v1t, v2t) = (c2::dot(v1, n_vec), c2::dot(v2, n_vec), c2::dot(v1, tvec), c2::dot(v2, tvec));
    let (u1n, u2n) = (c2::dot(u1, n_vec), c2::dot(u2, n_vec));
    let th1 = c2::angle_deg(v1, u1);
    let th2 = if c2::norm(v2) > 1e-9 { c2::angle_deg(v2, u2) } else { c2::angle_deg(v1, u2) };
    let between = c2::angle_deg(u1, u2);
    let mu = c2::reduced_mass(m1, m2);
    // ---- contact configuration and the paths (metres)
    let (c1c, c2c, s1, s2) = match positions {
        Some((p1, p2)) => ([p1[0] + v1[0] * tc, p1[1] + v1[1] * tc], [p2[0] + v2[0] * tc, p2[1] + v2[1] * tc], p1, p2),
        None => {
            let c2c = [0.0, 0.0];
            let c1c = [-dd * n_vec[0], -dd * n_vec[1]];
            (c1c, c2c, [c1c[0] - v1[0] * tc, c1c[1] - v1[1] * tc], [c2c[0] - v2[0] * tc, c2c[1] - v2[1] * tc])
        }
    };
    let pos_at = |s: V2, v: V2, u: V2, t: f64| -> V2 { [s[0] + v[0] * t.min(tc) + u[0] * (t - tc).max(0.0), s[1] + v[1] * t.min(tc) + u[1] * (t - tc).max(0.0)] };
    let vmax = [v1, v2, u1, u2].iter().map(|v| c2::norm(*v)).fold(1e-9, f64::max);
    let sc = 0.9 * dd / vmax; // arrow length in metres per m/s
    let q = [c1c[0] + r1 * n_vec[0], c1c[1] + r1 * n_vec[1]]; // the contact point
    let ext = 0.7 * dd;
    let ia = [c1c[0] - n_vec[0] * (r1 + ext), c1c[1] - n_vec[1] * (r1 + ext)];
    let ib = [c2c[0] + n_vec[0] * (r2 + ext), c2c[1] + n_vec[1] * (r2 + ext)];
    let th = 1.1 * dd;
    let ta = [q[0] - tvec[0] * th, q[1] - tvec[1] * th];
    let tb = [q[0] + tvec[0] * th, q[1] + tvec[1] * th];
    let (mut xmin, mut xmax, mut ymin, mut ymax) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    let mut grow = |x: f64, y: f64, r: f64| {
        xmin = xmin.min(x - r);
        xmax = xmax.max(x + r);
        ymin = ymin.min(y - r);
        ymax = ymax.max(y + r);
    };
    for t in [0.0, tc, t_end] {
        let (a1, a2) = (pos_at(s1, v1, u1, t), pos_at(s2, v2, u2, t));
        grow(a1[0], a1[1], r1);
        grow(a2[0], a2[1], r2);
        let (w1, w2) = if t <= tc { (v1, v2) } else { (u1, u2) };
        grow(a1[0] + sc * w1[0], a1[1] + sc * w1[1], 0.0);
        grow(a2[0] + sc * w2[0], a2[1] + sc * w2[1], 0.0);
        if t == tc {
            for (p, w) in [(a1, u1), (a2, u2)] {
                grow(p[0] + sc * w[0], p[1] + sc * w[1], 0.0);
            }
        }
    }
    for p in [ia, ib, ta, tb] {
        grow(p[0], p[1], 0.0);
    }
    let (ext_w, ext_h) = ((xmax - xmin).max(0.5), (ymax - ymin).max(0.5));
    let tt = format!("{id}_t");
    let mut data = json!({});
    let mut created: Vec<String> = vec![];
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let look = is_25d(&w, &a.style)?;
        let (xw, yh) = (w.x[1] - w.x[0], w.y[1] - w.y[0]);
        let start = default_start(d, a.start);
        let t0 = start + 0.8;
        let t_end_s = t0 + dur + 0.5;
        let area = [w.x[0] + 0.04 * xw, w.y[0] + 0.05 * yh, w.x[1] - 0.04 * xw, w.y[1] - 0.05 * yh];
        let rc = match (a.rect, a.size) {
            (Some(_), Some(_)) => return Err(ToolError("give `rect` or `size`, not both".into())),
            (Some(r), None) => r,
            (None, Some(sz)) => {
                check_pos(sz[0], "size width")?;
                check_pos(sz[1], "size height")?;
                let (cx, cy) = ((area[0] + area[2]) / 2.0, (area[1] + area[3]) / 2.0);
                [cx - sz[0] / 2.0, cy - sz[1] / 2.0, cx + sz[0] / 2.0, cy + sz[1] / 2.0]
            }
            (None, None) => area,
        };
        let eps = 1e-9;
        if !rc.iter().all(|x| x.is_finite()) || rc[2] <= rc[0] || rc[3] <= rc[1] {
            return Err(ToolError("rect is [x_min, y_min, x_max, y_max] with max above min".into()));
        }
        if rc[0] < w.x[0] - eps || rc[2] > w.x[1] + eps || rc[1] < w.y[0] - eps || rc[3] > w.y[1] + eps {
            return Err(ToolError(format!("the drawing does not fit in the world: rect {:?} m is outside x {}..{} m, y {}..{} m", rc, n(w.x[0]), n(w.x[1]), n(w.y[0]), n(w.y[1]))));
        }
        let px = |p: f64| p / w.sy;
        let pxx = |p: f64| p / w.sx;
        let (rw, rh) = (rc[2] - rc[0], rc[3] - rc[1]);
        if rh < px(380.0) || rw < pxx(700.0) {
            return Err(ToolError("the drawing area is too small for the arena, the momentum cards and the readouts: enlarge `rect` or `size`".into()));
        }
        hide_world_scale(d, &wid);
        // ---- layout: the arena on top, three cards below (before, after, readouts)
        let gap = pxx(10.0);
        let gapy = px(10.0);
        let card_h = (0.5 * rh).min(px(300.0));
        let cards_top = rc[1] + card_h;
        let ap = [rc[0], cards_top + gapy, rc[2], rc[3]];
        let cw = (rw - 2.0 * gap) * 0.28;
        let cx = [rc[0], rc[0] + cw + gap, rc[0] + 2.0 * (cw + gap)];
        let cards: Vec<[f64; 4]> = vec![[cx[0], rc[1], cx[0] + cw, cards_top], [cx[1], rc[1], cx[1] + cw, cards_top], [cx[2], rc[1], rc[2], cards_top]];
        ensure_tracker(d, &tt, 0.0)?;
        tween(d, &tt, 0.0, t_end, t0, dur)?;
        let mut c = Ctx { id: id.clone(), wid: wid.clone(), created: vec![] };
        let names = ["arena", "before", "after", "readout"];
        for (nm, p) in names.iter().zip([ap, cards[0], cards[1], cards[2]]) {
            let pid = format!("plate_{id}_{nm}");
            if look {
                put_plate_rect(d, &pid, &wid, &w, p, start, &mut c.created)?;
            } else {
                let q = vec![p2(p[0], p[1]), p2(p[2], p[1]), p2(p[2], p[3]), p2(p[0], p[3])];
                c.add(d, json!({"id": pid, "label": "panel", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 2, "points": q}), true, start, 0.8)?;
            }
        }
        // ---- arena scale: one scale for x and y, everything inside
        let (aw_px, ah_px) = ((ap[2] - ap[0]) * w.sx, (ap[3] - ap[1]) * w.sy);
        let (ml, mr, mb, mtp) = (40.0, 40.0, 48.0, 40.0);
        let (av_w, av_h) = (aw_px - ml - mr, ah_px - mb - mtp);
        let k = (av_w / ext_w).min(av_h / ext_h).min(50.0 / r1.max(r2));
        let (offx, offy) = (ml + (av_w - ext_w * k) / 2.0, mb + (av_h - ext_h * k) / 2.0);
        let (kx, ky) = (k / w.sx, k / w.sy);
        let ox = ap[0] + offx / w.sx - kx * xmin;
        let oy = ap[1] + offy / w.sy - ky * ymin;
        let wx = |x: f64| ox + kx * x;
        let wy = |y: f64| oy + ky * y;
        let sec = |t: f64| t0 + dur * t / t_end;
        let tr = format!("({tt})");
        let tcs = n(tc);
        let disc_xy = |s: V2, v: V2, u: V2| -> [String; 2] {
            [
                format!("({})+({})*min({tr},{tcs})+({})*max({tr}-{tcs},0)", n(wx(s[0])), n(kx * v[0]), n(kx * u[0])),
                format!("({})+({})*min({tr},{tcs})+({})*max({tr}-{tcs},0)", n(wy(s[1])), n(ky * v[1]), n(ky * u[1])),
            ]
        };
        let (xy1, xy2) = (disc_xy(s1, v1, u1), disc_xy(s2, v2, u2));
        // caption, legend, slow-motion note
        c.text(d, "caption", &format!("Oblique collision of two discs, e = {}", f2(e)), p2(ap[0] + pxx(16.0), ap[3] - px(CARD_PAD)), 17.0, C_TEXT, "left", start, 0.8)?;
        let slow = dur / t_end;
        if slow > 1.2 {
            c.text(d, "slowmo", &format!("{} s of motion in {} s", f2(t_end), f2(dur)), p2(ap[2] - pxx(16.0), ap[3] - px(CARD_PAD)), 17.0, C_MUTED, "right", start, 0.8)?;
        }
        c.text(d, "legend_impact", "dashed: line of impact (normal)", p2(ap[0] + pxx(16.0), ap[1] + px(36.0)), 17.0, C_IMPACT, "left", start, 0.8)?;
        c.text(d, "legend_tangent", "dashed: tangent", p2(ap[0] + pxx(16.0), ap[1] + px(14.0)), 17.0, C_TANGENT, "left", start, 0.8)?;
        // paths of the centres (grow with the motion), then the line of impact and tangent, then discs and arrows
        for (j, (s, v, u, col)) in [(s1, v1, u1, C1), (s2, v2, u2, C2)].into_iter().enumerate() {
            let pts: Vec<[String; 2]> = [0.0, tc, t_end].iter().map(|&t| {
                let p = pos_at(s, v, u, t);
                p2(wx(p[0]), wy(p[1]))
            }).collect();
            let tid = format!("{id}_d{}_trail", j + 1);
            fresh_check(d, &tid)?;
            put(d, json!({"id": tid, "label": "path of the centre", "type": "polyline", "on": wid, "closed": false, "color": col, "width": 2, "dash": [6, 6], "points": pts}));
            let aid = action_id(d, &format!("create_{tid}"));
            d.timeline_mut().push(json!({"id": aid, "action": "create", "target": tid, "start": r3(t0), "duration": r3(dur), "ease": "linear"}));
            c.created.push(tid);
        }
        for (nm, from, to, col, lab) in [("impact", ia, ib, C_IMPACT, "line of impact"), ("tangent", ta, tb, C_TANGENT, "tangent")] {
            let mut sg = seg_obj(&format!("{id}_{nm}"), &wid, p2(wx(from[0]), wy(from[1])), p2(wx(to[0]), wy(to[1])), col, 2.5, false);
            sg["dash"] = json!([10, 7]);
            sg["label"] = json!(lab);
            c.add(d, sg, false, sec(tc), 0.3)?;
        }
        let rp1 = r1 * k;
        let rp2 = r2 * k;
        for (j, (xy, r_px, col)) in [(&xy1, rp1, C1), (&xy2, rp2, C2)].into_iter().enumerate() {
            let pid = format!("{id}_d{}", j + 1);
            c.add(d, json!({"id": pid, "label": "disc", "type": "point", "on": wid, "x": xy[0].clone(), "y": xy[1].clone(), "radius": r_px, "color": col}), true, start, 0.8)?;
        }
        // velocity arrows with the label at the tip: before the contact, then after
        let tip = |xy: &[String; 2], v: V2| -> [String; 2] { [format!("{}+({})", xy[0], n(kx * sc * v[0])), format!("{}+({})", xy[1], n(ky * sc * v[1]))] };
        // the label sits beside the tip, on the side of the arrow away from the other disc (disc 1: away from n, disc 2: towards n);
        // for an arrow along the line of centres the discs take opposite sides (disc 1 above, disc 2 below)
        let lab_at = |xy: &[String; 2], v: V2, j: usize| -> [String; 2] {
            let l = c2::norm(v);
            let (ux, uy) = (v[0] / l, v[1] / l);
            let left = [-uy, ux];
            let dn = c2::dot(left, n_vec);
            let want = if j == 0 { -dn } else { dn };
            let sgn = if want.abs() > 0.15 { want.signum() } else if (left[1] > 0.0) == (j == 0) { 1.0 } else { -1.0 };
            let (wx_, wy_) = (sgn * left[0], sgn * left[1]);
            [format!("{}+({})", xy[0], n(kx * sc * v[0] + pxx(14.0 * ux + 22.0 * wx_))), format!("{}+({})", xy[1], n(ky * sc * v[1] + px(14.0 * uy + 20.0 * wy_)))]
        };
        for (phase, (w1, w2), at, off) in [("", (v1, v2), start, Some(sec(tc))), ("p", (u1, u2), sec(tc), None)] {
            for (j, (xy, vv, col)) in [(&xy1, w1, C1), (&xy2, w2, C2)].into_iter().enumerate() {
                if c2::norm(vv) < 1e-9 {
                    continue;
                }
                let name = format!("{id}_v{}{}", j + 1, phase);
                let mut va = seg_obj(&name, &wid, xy.clone(), tip(xy, vv), col, 3.5, true);
                va["label"] = json!(format!("velocity of disc {}{}", j + 1, if phase.is_empty() { "" } else { " after" }));
                c.add(d, va, false, at, if phase.is_empty() { 0.8 } else { 0.3 })?;
                let lt = c.text(d, &format!("v{}{}_lbl", j + 1, phase), &format!("v{}{}", j + 1, if phase.is_empty() { "" } else { "'" }), lab_at(xy, vv, j), 17.0, col, "center", at, if phase.is_empty() { 0.8 } else { 0.3 })?;
                if let Some(tf) = off {
                    fade_out(d, &name, tf, 0.2);
                    fade_out(d, &lt, tf, 0.2);
                }
            }
        }
        // ---- the momentum cards: vectors from one origin, labelled at the tips, same scale in both
        let pv = |m: f64, v: V2| -> V2 { [m * v[0], m * v[1]] };
        let sets = [("before", [pv(m1, v1), pv(m2, v2), p_before]), ("after", [pv(m1, u1), pv(m2, u2), p_after])];
        let pmax = sets.iter().flat_map(|(_, s)| s.iter()).map(|v| c2::norm(*v)).fold(1e-9, f64::max);
        let (mut qxmin, mut qxmax, mut qymin, mut qymax) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        for (_, s) in &sets {
            for v in s {
                qxmin = qxmin.min(v[0]);
                qxmax = qxmax.max(v[0]);
                qymin = qymin.min(v[1]);
                qymax = qymax.max(v[1]);
            }
        }
        let (qw, qh) = ((qxmax - qxmin).max(0.3 * pmax), (qymax - qymin).max(0.3 * pmax));
        let (cwp, chp) = (cw * w.sx, card_h * w.sy);
        let (cml, cmr, cmb, cmt) = (40.0, 44.0, 32.0, 96.0);
        let kp = ((cwp - cml - cmr) / qw).min((chp - cmb - cmt) / qh);
        let (qox, qoy) = (cml + ((cwp - cml - cmr) - qw * kp) / 2.0 - qxmin * kp, cmb + ((chp - cmb - cmt) - qh * kp) / 2.0 - qymin * kp);
        for (ci, (nm, vecs)) in sets.iter().enumerate() {
            let cr = cards[ci];
            let wpt = |v: V2| -> [String; 2] { p2(cr[0] + pxx(qox + kp * v[0]), cr[1] + px(qoy + kp * v[1])) };
            let (title, sub) = if ci == 0 { ("Before", "P = p1 + p2") } else { ("After", "P' = p1' + p2' = P") };
            c.text(d, &format!("{nm}_title"), title, p2(cr[0] + pxx(12.0), cr[3] - px(CARD_PAD)), 17.0, C_TEXT, "left", start, 0.8)?;
            c.text(d, &format!("{nm}_sub"), sub, p2(cr[0] + pxx(12.0), cr[3] - px(CARD_PAD + 22.0)), 17.0, C_MUTED, "left", start, 0.8)?;
            let pr = |s: &str| if ci == 0 { s.to_string() } else { format!("{s}'") };
            let items = [(pr("p1"), vecs[0], C1, 4.0), (pr("p2"), vecs[1], C2, 4.0), ("P".to_string(), vecs[2], C_P, 5.0)];
            // dashed parallelogram sides from the tips of p1 and p2 to the tip of P
            if c2::norm(vecs[0]) * kp > 3.0 && c2::norm(vecs[1]) * kp > 3.0 {
                for (j, col) in [(0usize, C1), (1usize, C2)] {
                    let mut sg = seg_obj(&format!("{id}_{nm}_par{j}"), &wid, wpt(vecs[j]), wpt(vecs[2]), col, 1.5, false);
                    sg["dash"] = json!([5, 6]);
                    sg["label"] = json!("parallelogram side");
                    c.add(d, sg, false, start, 0.8)?;
                }
            }
            for (j, (lab, v, col, wd)) in items.iter().enumerate() {
                let len = c2::norm(*v) * kp;
                if len < 3.0 {
                    continue;
                }
                let mut sg = seg_obj(&format!("{id}_{nm}_arrow{}", j + 1), &wid, wpt([0.0, 0.0]), wpt(*v), col, *wd, true);
                sg["label"] = json!(format!("momentum {lab}"));
                c.add(d, sg, false, start, 0.8)?;
            }
            // labels at the tips (named `<arrow>_lbl`); when the tip of P coincides with the tip of p1 or p2, P's label goes beside the middle of its arrow
            let tips_close = |a: V2, b: V2| c2::norm(c2::sub(a, b)) * kp < 24.0;
            for (j, (lab, v, col, _)) in items.iter().enumerate() {
                let len = c2::norm(*v) * kp;
                if len < 3.0 {
                    continue;
                }
                let (ux, uy) = (v[0] / c2::norm(*v), v[1] / c2::norm(*v));
                let merged = j == 2 && (0..2).any(|i| c2::norm(vecs[i]) * kp >= 3.0 && tips_close(vecs[i], vecs[2]));
                // keep the label inside the card: centre at least half its width + 10 px from the side edges
                let hw = 4.5 * lab.len() as f64 + 10.0;
                let clampx = |xpx: f64| xpx.clamp(hw, (cwp - hw).max(hw));
                let at = if merged {
                    p2(cr[0] + pxx(clampx(qox + 0.5 * kp * v[0] - 18.0 * uy)), cr[1] + px(qoy + 0.5 * kp * v[1] + 18.0 * ux))
                } else {
                    p2(cr[0] + pxx(clampx(qox + kp * v[0] + (14.0 + 4.5 * lab.len() as f64) * ux)), cr[1] + px(qoy + kp * v[1] + 13.0 * uy))
                };
                c.text(d, &format!("{nm}_arrow{}_lbl", j + 1), lab, at, 17.0, col, "center", start, 0.8)?;
            }
            // a body at rest has no arrow: say so (p2 = 0) beside the origin
            for (j, (lab, v, col, _)) in items.iter().enumerate().take(2) {
                if c2::norm(*v) < 1e-9 {
                    c.text(d, &format!("{nm}_p{}zero", j + 1), &format!("{lab} = 0"), p2(cr[0] + pxx(qox), cr[1] + px(qoy - 22.0)), 17.0, col, "center", start, 0.8)?;
                }
            }
            c.add(d, json!({"id": format!("{id}_{nm}_origin"), "label": "origin", "type": "point", "on": wid, "x": n(cr[0] + pxx(qox)), "y": n(cr[1] + px(qoy)), "radius": 3, "color": C_MUTED}), false, start, 0.8)?;
        }
        // ---- readouts
        let deg = |a: Option<f64>| a.map(|x| format!("{}°", d2(x))).unwrap_or_else(|| "n/a".into());
        let lines: Vec<(String, &str)> = vec![
            (format!("e = {},  b = {} m", f2(e), f3(b_signed)), C_MUTED),
            (format!("v1' = {}", vunit(u1, "m/s")), C1),
            (format!("v2' = {}", vunit(u2, "m/s")), C2),
            (format!("θ1 = {},  θ2 = {}", deg(th1), deg(th2)), C_TEXT),
            (format!("KE: {} J to {} J", d2(ke0), d2(ke1)), C_TEXT),
            (format!("KE lost = {} J", d2(ke0 - ke1)), C_FORCE),
            (format!("|P| = {} kg·m/s", d2(c2::norm(p_after))), C_P),
        ];
        let rr = cards[2];
        let nl = lines.len() as f64;
        let step = (((rr[3] - rr[1]) / px(1.0) - CARD_PAD - 20.0) / nl).min(26.0);
        for (i, (text, col)) in lines.iter().enumerate() {
            c.text(d, &format!("readout{}", i + 1), text, [n(rr[0] + pxx(14.0)), n(rr[3] - px(CARD_PAD + step * i as f64))], 17.0, col, "left", start, 0.8)?;
        }
        let disc_json: Vec<Value> = [(1, m1, r1, s1, v1, u1), (2, m2, r2, s2, v2, u2)].iter().map(|(j, m, r, s0, v, u)| json!({"object": format!("{id}_d{j}"), "m": m, "r": r, "start": s0, "v": v, "v_after": u})).collect();
        data = json!({"m1": m1, "m2": m2, "r1": r1, "r2": r2, "e": e, "b": b_signed, "mu": mu,
            "n": n_vec, "t": tvec, "t_contact": tc, "t_end": t_end, "contact_point": q, "centres_at_contact": [c1c, c2c],
            "v1": v1, "v2": v2, "v1_after": u1, "v2_after": u2, "speed1_after": c2::norm(u1), "speed2_after": c2::norm(u2)});
        let more = json!({"v1n": v1n, "v2n": v2n, "v1t": v1t, "v2t": v2t, "v1n_after": u1n, "v2n_after": u2n, "v_rel_n": v1n - v2n,
            "p_before": p_before, "p_after": p_after, "p_total": p_after, "p_conserved": true,
            "ke_before": ke0, "ke_after": ke1, "ke_lost": ke0 - ke1, "ke_lost_closed": lost_closed});
        let more2 = json!({"theta1_deg": th1, "theta2_deg": th2, "angle_between_after_deg": between,
            "discs": disc_json, "tracker": tt, "map": {"ox": ox, "oy": oy, "kx": kx, "ky": ky}, "slow_motion": slow,
            "cards": {"before": cards[0], "after": cards[1], "readout": cards[2]}, "card_sx": w.sx, "card_sy": w.sy,
            "duration": dur, "start": start, "motion_starts": r3(t0), "motion_end": r3(t_end_s), "end": r3(t_end_s)});
        for extra in [more, more2] {
            for (kk, vv) in extra.as_object().cloned().unwrap_or_default() {
                data[kk] = vv;
            }
        }
        if look {
            auto_look(d, &c.created, &[]);
        }
        created = c.created.clone();
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, t_end_s);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    let summary = format!("oblique collision `{id}` (e = {}): v1' = {} m/s, v2' = {} m/s, P = {} kg m/s kept, KE lost {} J", f2(e), vstr(u1), vstr(u2), vstr(p_after), f3(ke0 - ke1));
    Ok(Outcome::new(summary).created(created).data(data))
}
