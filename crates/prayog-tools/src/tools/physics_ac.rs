//! Physics toolset: `phys_ac`. A series RLC circuit on an AC source, `mode` phasor | impedance | resonance | transformer. Two
//! cards: the circuit (or the transformer) with the readouts beneath it, and the picture of the mode (phasors with v(t), i(t);
//! the impedance triangle with the reactances against frequency; the I_rms(f) resonance curves; the two waveforms of the
//! transformer). The maths lives in `crate::physics::ac`.
use super::build::n;
use super::physics::*;
use super::physics_gauss::{fin, Card, Ctx, CW};
use super::physics_lc::{dashed, dot, seg, si, sig3, rps, P};
use super::physics_look::{auto_look, hide_world_scale, is_25d, put_plate_rect, CARD_TITLE_DROP};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::ac;
use crate::registry::ToolDef;
use crate::session::Session;
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use std::f64::consts::{PI, TAU};

const C_WIRE: &str = "#9fb0c8";
const C_I: &str = "#ffd166";
const C_VR: &str = "#ef5350";
const C_VL: &str = "#66bb6a";
const C_VC: &str = "#42a5f5";
const C_V: &str = "#e8eaed";
const C_ACC: &str = "#ba68c8";
const R_COL: [&str; 3] = ["#ef5350", "#ffd166", "#4dd0e1"];

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_ac", "physics", 2, "AC series RLC circuit, `mode` phasor | impedance | resonance | transformer. SI inputs `r` (ohm, default 20), `l` (H, default 0.1), `c` (F, default 50 uF), `v_rms` (V, default 100) and `f` (Hz, default 100). `phasor` (default): the voltage phasors V_R (in phase with the current I), V_L (leads by 90 degrees) and V_C (lags by 90 degrees) tip to tail with the resultant V and the phase angle phi = atan((XL - XC)/R), starting at wt = `wt_deg` (default 30) and turning one full turn over the hold, above the sinusoids v(t) = V sin(wt + phi) and i(t) (each scaled to its own peak) with a marker running along them. `impedance`: XL = wL, XC = 1/(wC), the triangle Z = sqrt(R^2 + (XL - XC)^2), I_rms = V_rms/Z, the power factor cos phi = R/Z and the average power P = V_rms I_rms cos phi, with XL, XC and Z against frequency. `resonance`: I_rms(f) curves for `r` and the extra resistances `r_extra` (up to two; default r/2 and 2r), f0 = 1/(2 pi sqrt(LC)), Q = (1/R) sqrt(L/C), the bandwidth f0/Q between the half-power points. `transformer`: an ideal transformer, Vs/Vp = Ns/Np with `np` (default 100) and `ns` (default 400) turns, primary `v_rms`, load `r`, and the primary and secondary waveforms. A circuit diagram card (the series RLC with its source, or the transformer) carries the readouts. Static layout, revealed over 0.8 s and held `hold` seconds (default 4); 2.5D card look by default, `style: \"flat\"` opts out. Refuses a non-positive r, l, c, v_rms, f, np, ns, more than two r_extra, an unknown mode and `r_extra`, `wt_deg` or `np`, `ns` in a mode that does not use them. Returns the mode, the inputs, omega, x_l, x_c, z, phi (rad; positive = voltage leads), phi_deg, leading, i_rms, i_peak, power_factor, power, v_r, v_l, v_c (rms), the phasors (x, y of v_r, v_l, v_c, v at wt), f0, q, bandwidth, f_low, f_high, i_resonance and, for the transformer, v_s, i_s, i_p, ratio.", AcArgs, r#"{"id":"ac","mode":"phasor","r":20,"l":0.1,"c":0.00005,"v_rms":100,"f":100}"#, phys_ac)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AcArgs {
    /// Id prefix (default `ac`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `phasor` (default), `impedance`, `resonance` or `transformer`.
    pub mode: Option<String>,
    /// Resistance in ohm (default 20; the load of the transformer).
    pub r: Option<f64>,
    /// Inductance in H (default 0.1).
    pub l: Option<f64>,
    /// Capacitance in F (default 5e-5).
    pub c: Option<f64>,
    /// Source rms voltage in V (default 100; the primary voltage of the transformer).
    pub v_rms: Option<f64>,
    /// Source frequency in Hz (default 100).
    pub f: Option<f64>,
    /// Phasor angle wt in degrees (phasor mode only; default 30).
    pub wt_deg: Option<f64>,
    /// Extra resistances for the resonance curves in ohm (resonance only; up to two; default r/2 and 2r).
    pub r_extra: Option<Vec<f64>>,
    /// Primary turns (transformer only; default 100).
    pub np: Option<f64>,
    /// Secondary turns (transformer only; default 400).
    pub ns: Option<f64>,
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
    /// Seconds the finished picture stays after it appears (default 4).
    pub hold: Option<f64>,
}

fn poly(c: &mut Ctx, d: &mut crate::session::Doc, cd: &Card, name: &str, b: [f64; 4], start: f64) -> Result<()> {
    let pts = vec![cd.pt(b[0], b[1]), cd.pt(b[2], b[1]), cd.pt(b[2], b[3]), cd.pt(b[0], b[3])];
    c.add(d, json!({"id": format!("{}_{name}", c.id), "label": "panel area", "type": "polygon", "on": c.wid, "closed": true, "color": C_MUTED, "width": 1.5, "fill": "#0b1224", "fill_opacity": 0.9, "points": pts}), false, start)?;
    Ok(())
}
#[allow(clippy::too_many_arguments)]
fn zigzag(c: &mut Ctx, d: &mut crate::session::Doc, cd: &Card, name: &str, a: P, b: P, col: &str, start: f64) -> Result<()> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l = dx.hypot(dy);
    let (ux, uy) = (dx / l, dy / l);
    let mut p = vec![a];
    for k in 0..6 {
        let t = (k as f64 + 0.5) / 6.0 * l;
        let s = if k % 2 == 0 { 11.0 } else { -11.0 };
        p.push((a.0 + ux * t - uy * s, a.1 + uy * t + ux * s));
    }
    p.push(b);
    seg(c, d, cd, name, &p, col, 4.0, start)
}
/// Coil of `k` bumps along a vertical run from `y0` (top) down to `y1`, bulging to `side` (+1 right, -1 left).
#[allow(clippy::too_many_arguments)]
fn coil_v(c: &mut Ctx, d: &mut crate::session::Doc, cd: &Card, name: &str, x: f64, y0: f64, y1: f64, k: usize, side: f64, col: &str, start: f64) -> Result<()> {
    let rad = (y0 - y1) / (2.0 * k as f64);
    let mut p: Vec<P> = vec![];
    for i in 0..k {
        let cy = y0 - rad * (2.0 * i as f64 + 1.0);
        for j in 0..=10 {
            let th = PI / 2.0 - PI * j as f64 / 10.0;
            p.push((x + side * 1.1 * rad * th.cos(), cy + rad * th.sin()));
        }
    }
    seg(c, d, cd, name, &p, col, 4.0, start)
}
/// Horizontal coil of four bumps over `x.0..x.1` at height `y`.
#[allow(clippy::too_many_arguments)]
fn coil_h(c: &mut Ctx, d: &mut crate::session::Doc, cd: &Card, name: &str, x: (f64, f64), y: f64, col: &str, start: f64) -> Result<()> {
    let rad = (x.1 - x.0) / 8.0;
    let mut p: Vec<P> = vec![];
    for k in 0..4 {
        let cx = x.0 + rad * (2.0 * k as f64 + 1.0);
        for j in 0..=10 {
            let th = PI * (1.0 - j as f64 / 10.0);
            p.push((cx + rad * th.cos(), y + 0.9 * rad * th.sin()));
        }
    }
    seg(c, d, cd, name, &p, col, 4.0, start)
}
#[allow(clippy::too_many_arguments)]
fn circle(c: &mut Ctx, d: &mut crate::session::Doc, cd: &Card, name: &str, at: P, rad: f64, col: &str, start: f64) -> Result<()> {
    let p: Vec<P> = (0..=40).map(|k| { let th = TAU * k as f64 / 40.0; (at.0 + rad * th.cos(), at.1 + rad * th.sin()) }).collect();
    seg(c, d, cd, name, &p, col, 3.5, start)?;
    let s: Vec<P> = (0..=16).map(|k| { let u = k as f64 / 16.0; (at.0 - 0.6 * rad + 1.2 * rad * u, at.1 + 0.4 * rad * (TAU * u).sin()) }).collect();
    seg(c, d, cd, &format!("{name}_sine"), &s, col, 3.0, start)
}
/// Tick marks and labels on a horizontal axis from `x0` to `x1` (card px) spanning 0..`span` (unit `unit`).
#[allow(clippy::too_many_arguments)]
fn x_ticks(c: &mut Ctx, d: &mut crate::session::Doc, cd: &Card, tag: &str, x0: f64, x1: f64, y: f64, span: f64, unit: &str, start: f64) -> Result<()> {
    for k in 1..=4 {
        let xx = x0 + (x1 - x0) * k as f64 / 4.0;
        seg(c, d, cd, &format!("{tag}{k}"), &[(xx, y), (xx, y - 8.0)], C_WIRE, 2.0, start)?;
        if k % 2 == 0 {
            c.text(d, &format!("{tag}l{k}"), &si(span * k as f64 / 4.0, unit), cd.pt(xx, y - 36.0), C_MUTED, "center", start)?;
        }
    }
    Ok(())
}
/// A curve clipped to `[ylo, yhi]` (card px): consecutive in-range points form runs, each drawn as its own line.
#[allow(clippy::too_many_arguments)]
fn clipped(c: &mut Ctx, d: &mut crate::session::Doc, cd: &Card, name: &str, pts: &[P], ylo: f64, yhi: f64, col: &str, w: f64, start: f64) -> Result<()> {
    let mut run: Vec<P> = vec![];
    let mut k = 0;
    for (i, p) in pts.iter().enumerate() {
        if p.1 >= ylo && p.1 <= yhi {
            run.push(*p);
        }
        if (p.1 < ylo || p.1 > yhi || i + 1 == pts.len()) && !run.is_empty() {
            if run.len() >= 2 {
                seg(c, d, cd, &format!("{name}{k}"), &run, col, w, start)?;
                k += 1;
            }
            run.clear();
        }
    }
    Ok(())
}

fn term(a: f64, fun: &str, th: &str) -> String {
    if a.abs() < 1e-9 {
        return String::new();
    }
    let a = (a * 1e8).round() / 1e8;
    format!("+({a})*{fun}({th})")
}
/// A card-px point `p` (relative to the pivot `o`) turned by the angle expression `t` about `o`, as world expressions.
fn rot(cd: &Card, o: P, p: P, t: &str) -> [String; 2] {
    [
        format!("{}{}{}", n(cd.r[0] + o.0 / cd.sx), term(p.0 / cd.sx, "cos", t), term(-p.1 / cd.sx, "sin", t)),
        format!("{}{}{}", n(cd.r[1] + o.1 / cd.sy), term(p.0 / cd.sy, "sin", t), term(p.1 / cd.sy, "cos", t)),
    ]
}
#[allow(clippy::too_many_arguments)]
fn chip_rot(c: &mut Ctx, d: &mut crate::session::Doc, cd: &Card, name: &str, text: &str, o: P, q: P, col: &str, tt: &str, start: f64) -> Result<()> {
    let w = CW * text.chars().count() as f64 + 12.0;
    let ctr = rot(cd, o, q, tt);
    let corner = |dx: f64, dy: f64| -> [String; 2] { [format!("{}+({})", ctr[0], n(dx / cd.sx)), format!("{}+({})", ctr[1], n(dy / cd.sy))] };
    let pts = vec![corner(-w / 2.0, -15.0), corner(w / 2.0, -15.0), corner(w / 2.0, 15.0), corner(-w / 2.0, 15.0)];
    let v = json!({"id": format!("{}_{name}_bg", c.id), "label": "label background", "type": "polygon", "on": c.wid, "closed": true, "color": "#00000000", "width": 1, "fill": "#0b1224", "fill_opacity": 0.95, "points": pts});
    c.add(d, v, false, start)?;
    let at = corner(0.0, -4.0);
    let v = text_obj(&format!("{}_{name}", c.id), &c.wid.clone(), text, at, 17.0, col, "center");
    c.add(d, v, false, start)?;
    Ok(())
}
/// The phasor diagram turning about its origin with the angle `wt0 + tr`: V_R along the current, V_L 90 degrees ahead, V_C 90 degrees behind.
#[allow(clippy::too_many_arguments)]
fn phasors_anim(c: &mut Ctx, d: &mut crate::session::Doc, cd: &Card, b: [f64; 4], tr: &str, wt0: f64, v: (f64, f64, f64), phi: f64, start: f64) -> Result<()> {
    let o = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
    let half = ((b[2] - b[0]).min(b[3] - b[1])) / 2.0;
    let tt = format!("({}+{tr})", n(wt0));
    let loc0 = [(0.0, 0.0), (v.0, 0.0), (v.0, v.1), (v.0, v.1 - v.2)];
    // turn the diagram about the middle of its farthest pair of points, so that it fills the card instead of one half of it
    let mut c0 = (0.0, 0.0);
    let mut far = -1.0;
    for p in &loc0 {
        for q in &loc0 {
            let dd = (p.0 - q.0).hypot(p.1 - q.1);
            if dd > far {
                far = dd;
                c0 = ((p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0);
            }
        }
    }
    let loc: Vec<(f64, f64)> = loc0.iter().map(|p| (p.0 - c0.0, p.1 - c0.1)).collect();
    let ends = [(0usize, 1usize), (1, 2), (2, 3), (0, 3)];
    let rt = loc.iter().map(|p| p.0.hypot(p.1)).fold(1e-12, f64::max);
    let rm = ends.iter().map(|e| ((loc[e.0].0 + loc[e.1].0) / 2.0).hypot((loc[e.0].1 + loc[e.1].1) / 2.0)).fold(1e-12, f64::max);
    let sc = ((half - 10.0) / rt).min((half - 40.0) / rm).max(1e-9);
    let pp: Vec<P> = loc.iter().map(|p| (p.0 * sc, p.1 * sc)).collect();
    let org = pp[0]; // the true origin of the phasors (the phase arc is drawn there)
    let names = ["V_R", "V_L", "V_C", "V"];
    let cols = [C_VR, C_VL, C_VC, C_V];
    let shift = [(0.0, 0.0), (0.0, 0.0), (14.0, 0.0), (0.0, 0.0)];
    let mut placed: Vec<(f64, f64, f64)> = vec![];
    let mut first_sign = 1.0;
    // every arrow as a segment: a label keeps clear of all of them, not only of the other labels
    let arrows: Vec<(P, P)> = ends.iter().enumerate().map(|(i, e)| ((pp[e.0].0 + shift[i].0, pp[e.0].1 + shift[i].1), (pp[e.1].0 + shift[i].0, pp[e.1].1 + shift[i].1))).collect();
    let arrow_gap = |q: P| -> f64 {
        arrows.iter().map(|(a, b)| {
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let t = (((q.0 - a.0) * dx + (q.1 - a.1) * dy) / (dx * dx + dy * dy).max(1e-12)).clamp(0.0, 1.0);
            (q.0 - a.0 - t * dx).hypot(q.1 - a.1 - t * dy)
        }).fold(f64::MAX, f64::min)
    };
    for (i, e) in ends.iter().enumerate() {
        let (a, bb) = ((pp[e.0].0 + shift[i].0, pp[e.0].1 + shift[i].1), (pp[e.1].0 + shift[i].0, pp[e.1].1 + shift[i].1));
        let (dx, dy) = (bb.0 - a.0, bb.1 - a.1);
        let l = dx.hypot(dy);
        if l < 6.0 {
            continue;
        }
        let (ux, uy) = (dx / l, dy / l);
        let head = 13.0f64.min(0.6 * l);
        let base = (bb.0 - head * ux, bb.1 - head * uy);
        c.line(d, &format!("ph_{}", names[i].to_lowercase()), "phasor", vec![rot(cd, o, a, &tt), rot(cd, o, base, &tt)], cols[i], 3.0, false, None, start)?;
        let tri = vec![rot(cd, o, bb, &tt), rot(cd, o, (base.0 - 0.45 * head * uy, base.1 + 0.45 * head * ux), &tt), rot(cd, o, (base.0 + 0.45 * head * uy, base.1 - 0.45 * head * ux), &tt)];
        let hv = json!({"id": format!("{}_ph_{}_head", c.id, names[i].to_lowercase()), "label": "phasor arrowhead", "type": "polygon", "on": c.wid, "closed": true, "color": cols[i], "width": 1, "fill": cols[i], "fill_opacity": 1.0, "points": tri});
        c.add(d, hv, false, start)?;
        // label: left of its own arrow (V on the other side of V_R when they nearly coincide); turns rigidly with the diagram
        let mid = ((a.0 + bb.0) / 2.0, (a.1 + bb.1) / 2.0);
        let (nx, ny) = (-uy, ux);
        let w = CW * names[i].chars().count() as f64 + 12.0;
        let want = if i == 3 && phi.abs() < 0.4 { -first_sign } else { 1.0 };
        let mut spot = (mid.0 + want * nx * 30.0, mid.1 + want * ny * 30.0);
        let mut chosen = want;
        let mut best_m = f64::MIN;
        'pick: for (dist, frac) in [(26.0, 0.5), (26.0, 0.3), (26.0, 0.7), (46.0, 0.5), (46.0, 0.3), (46.0, 0.7), (70.0, 0.5), (70.0, 0.3), (70.0, 0.7)] {
            for sg in [want, -want] {
                let at = (a.0 + (bb.0 - a.0) * frac, a.1 + (bb.1 - a.1) * frac);
                let q = (at.0 + sg * nx * dist, at.1 + sg * ny * dist);
                let reach = q.0.hypot(q.1);
                let inside = reach + w / 2.0 < (b[2] - b[0]) / 2.0 - 4.0 && reach + 17.0 < (b[3] - b[1]) / 2.0 - 2.0;
                // the chips turn about the origin, so keep their centres further apart than the worst-case box overlap
                let m = placed.iter().map(|p: &(f64, f64, f64)| (q.0 - p.0).hypot(q.1 - p.1) - (((w + p.2) / 2.0 + 6.0).powi(2) + 38.0f64.powi(2)).sqrt()).fold(f64::MAX, f64::min).min(arrow_gap(q) - 24.0) - if inside { 0.0 } else { 1000.0 };
                if m > best_m {
                    best_m = m;
                    spot = q;
                    chosen = sg;
                }
                if m >= 0.0 {
                    break 'pick;
                }
            }
        }
        if i == 0 {
            first_sign = chosen;
        }
        chip_rot(c, d, cd, &format!("ph_{}_lbl", names[i].to_lowercase()), names[i], o, spot, cols[i], &tt, start)?;
        placed.push((spot.0, spot.1, w));
    }
    let tot = pp[3].0.hypot(pp[3].1);
    if phi.abs() > 1e-3 && tot > 40.0 {
        let rad = (0.35 * tot).clamp(20.0, 50.0);
        let arc: Vec<[String; 2]> = (0..=16).map(|k| { let a = phi * k as f64 / 16.0; rot(cd, o, (org.0 + rad * a.cos(), org.1 + rad * a.sin()), &tt) }).collect();
        c.line(d, "ph_phi_arc", "phase angle", arc, C_ACC, 3.0, false, None, start)?;
        let text = format!("φ = {:+.1}°", phi.to_degrees());
        let w = CW * text.chars().count() as f64 + 12.0;
        // the spot around the arc with the most room to the other chips (inside the panel when possible)
        let mut best = (org.0 + (rad + 40.0) * (phi / 2.0).cos(), org.1 + (rad + 40.0) * (phi / 2.0).sin());
        let mut best_m = f64::MIN;
        for rr in [rad + 40.0, rad + 64.0, rad + 88.0] {
            for da in [0.0, 0.4, -0.4, 0.8, -0.8, 1.2, -1.2, 1.6, -1.6, 2.0, -2.0, 2.4, -2.4, PI] {
                let q = (org.0 + rr * (phi / 2.0 + da).cos(), org.1 + rr * (phi / 2.0 + da).sin());
                let reach = q.0.hypot(q.1);
                let inside = reach + w / 2.0 < (b[2] - b[0]) / 2.0 - 4.0 && reach + 17.0 < (b[3] - b[1]) / 2.0 - 2.0;
                let m = placed.iter().map(|p| (q.0 - p.0).hypot(q.1 - p.1) - (((w + p.2) / 2.0 + 6.0).powi(2) + 38.0f64.powi(2)).sqrt()).fold(f64::MAX, f64::min).min(arrow_gap(q) - 24.0) - if inside { 0.0 } else { 1000.0 };
                if m > best_m {
                    best_m = m;
                    best = q;
                }
            }
        }
        chip_rot(c, d, cd, "ph_phi_lbl", &text, o, best, C_ACC, &tt, start)?;
    }
    Ok(())
}
fn dir(a: f64) -> P {
    (a.cos(), a.sin())
}

/// Tip-to-tail drawing of three vectors (R along `theta`, L 90 degrees ahead, C 90 degrees behind) and their sum, fitted in `b`.
#[allow(clippy::too_many_arguments)]
fn tip_to_tail(c: &mut Ctx, d: &mut crate::session::Doc, cd: &Card, b: [f64; 4], theta: f64, v: (f64, f64, f64), names: [&str; 4], phi: f64, start: f64) -> Result<()> {
    let (ur, ul, uc) = (dir(theta), dir(theta + PI / 2.0), dir(theta - PI / 2.0));
    let p1 = (v.0 * ur.0, v.0 * ur.1);
    let p2 = (p1.0 + v.1 * ul.0, p1.1 + v.1 * ul.1);
    let p3 = (p2.0 + v.2 * uc.0, p2.1 + v.2 * uc.1);
    let pts = [(0.0, 0.0), p1, p2, p3];
    let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for p in pts {
        x0 = x0.min(p.0);
        x1 = x1.max(p.0);
        y0 = y0.min(p.1);
        y1 = y1.max(p.1);
    }
    let (mx, my) = (74.0, 46.0);
    let sc = ((b[2] - b[0] - 2.0 * mx) / (x1 - x0).max(1e-12)).min((b[3] - b[1] - 2.0 * my) / (y1 - y0).max(1e-12));
    let (ox, oy) = ((b[0] + b[2]) / 2.0 - sc * (x0 + x1) / 2.0, (b[1] + b[3]) / 2.0 - sc * (y0 + y1) / 2.0);
    let m = |p: P| (ox + sc * p.0, oy + sc * p.1);
    let cen = m(((x0 + x1) / 2.0, (y0 + y1) / 2.0));
    // the C arrow is drawn 14 px aside so that it does not hide the L arrow it runs back along
    let sh = (-uc.1 * 14.0, uc.0 * 14.0);
    let segs: [(&str, P, P, &str, P); 4] = [
        ("vr", pts[0], pts[1], C_VR, (0.0, 0.0)),
        ("vl", pts[1], pts[2], C_VL, (0.0, 0.0)),
        ("vc", pts[2], pts[3], C_VC, sh),
        ("vt", pts[0], pts[3], C_V, (0.0, 0.0)),
    ];
    let mut placed: Vec<(f64, f64, f64)> = vec![];
    // sample points along every drawn arrow: a label chip must not cover any of them
    let on_arrows: Vec<P> = segs.iter().flat_map(|(_, a, bb, _, off)| {
        let (pa, pb) = (m(*a), m(*bb));
        (0..=24).map(move |k| { let t = k as f64 / 24.0; (pa.0 + off.0 + (pb.0 - pa.0) * t, pa.1 + off.1 + (pb.1 - pa.1) * t) })
    }).collect();
    for (i, (nm, a, bb, col, off)) in segs.iter().enumerate() {
        let (pa, pb) = (m(*a), m(*bb));
        let (pa, pb) = ((pa.0 + off.0, pa.1 + off.1), (pb.0 + off.0, pb.1 + off.1));
        if (pb.0 - pa.0).hypot(pb.1 - pa.1) < 6.0 {
            continue;
        }
        c.arrow(d, nm, cd, pa, pb, col, start)?;
        let mid = ((pa.0 + pb.0) / 2.0, (pa.1 + pb.1) / 2.0);
        let (ex, ey) = (pb.0 - pa.0, pb.1 - pa.1);
        let l = ex.hypot(ey);
        let (mut nx, mut ny) = (-ey / l, ex / l);
        // L and C run back and forth along one line: each label goes on the left of its own arrow, so they part
        if (i == 0 || i == 3) && (mid.0 - cen.0) * nx + (mid.1 - cen.1) * ny < 0.0 {
            nx = -nx;
            ny = -ny;
        }
        if i == 0 {
            // R goes on the side away from the resultant, clear of the phase arc that sits between them
            let t = m(pts[3]);
            if (t.0 - mid.0) * nx + (t.1 - mid.1) * ny > 0.0 {
                nx = -nx;
                ny = -ny;
            }
        }
        if i == 3 {
            // the resultant sits on the other side of the path
            nx = -nx;
            ny = -ny;
        }
        let w = CW * names[i].chars().count() as f64 + 12.0;
        // preferred side first, then the other; each a little further out until the chip clears the others (and the panel)
        let mut spot = (mid.0 + nx * (30.0 + w / 3.0 * nx.abs()), mid.1 + ny * 30.0);
        'pick: for need_inside in [true, false] {
            for dist in if i == 0 { [24.0, 30.0, 56.0, 84.0] } else { [30.0, 30.0, 56.0, 84.0] } {
                for sg in [1.0, -1.0] {
                    let q = (mid.0 + sg * nx * (dist + w / 3.0 * nx.abs()), mid.1 + sg * ny * dist);
                    let inside = q.0 - w / 2.0 > b[0] + 4.0 && q.0 + w / 2.0 < b[2] - 4.0 && q.1 - 17.0 > b[1] + 2.0 && q.1 + 17.0 < b[3] - 2.0;
                    let clear = placed.iter().all(|p| (q.0 - p.0).abs() > (w + p.2) / 2.0 + 4.0 || (q.1 - p.1).abs() > 34.0)
                        && on_arrows.iter().all(|p| (q.0 - p.0).abs() > w / 2.0 + 4.0 || (q.1 - p.1).abs() > 21.0);
                    if clear && (inside || !need_inside) {
                        spot = q;
                        break 'pick;
                    }
                }
            }
        }
        let (lx, ly) = spot;
        c.chip(d, &format!("{nm}_lbl"), cd, names[i], lx, ly, "center", col, start)?;
        placed.push((lx, ly, w));
    }
    // the phase arc at the origin from the V_R direction to V
    let o = m((0.0, 0.0));
    let tot = (p3.0.hypot(p3.1)) * sc;
    let rad = (0.35 * tot).clamp(26.0, 64.0);
    if phi.abs() > 1e-3 && tot > 60.0 {
        let arc: Vec<P> = (0..=16).map(|k| { let a = theta + phi * k as f64 / 16.0; (o.0 + rad * a.cos(), o.1 + rad * a.sin()) }).collect();
        seg(c, d, cd, "phi_arc", &arc, C_ACC, 3.0, start)?;
        let am = theta + phi / 2.0;
        let text = format!("φ = {:+.1}°", phi.to_degrees());
        let w = CW * text.chars().count() as f64 + 12.0;
        // the first spot around the arc that clears the other labels and stays inside the panel
        let mut best = (o.0 + (rad + 52.0) * am.cos(), o.1 + (rad + 52.0) * am.sin());
        let mut cands: Vec<P> = vec![];
        for rr in [rad + 46.0, rad + 78.0, rad + 110.0] {
            for da in [0.0, 0.35, -0.35, 0.7, -0.7, 1.05, -1.05] {
                cands.push((o.0 + rr * (am + da).cos(), o.1 + rr * (am + da).sin()));
            }
        }
        // last resorts: left of the origin, where nothing is drawn
        cands.push((o.0 - w / 2.0 - 14.0, o.1 + 24.0));
        cands.push((o.0 - w / 2.0 - 14.0, o.1 - 24.0));
        'find: {
            for q in cands {
                let inside = q.0 - w / 2.0 > b[0] + 4.0 && q.0 + w / 2.0 < b[2] - 4.0 && q.1 - 17.0 > b[1] + 2.0 && q.1 + 17.0 < b[3] - 2.0;
                let clear = placed.iter().all(|p| (q.0 - p.0).abs() > (w + p.2) / 2.0 + 4.0 || (q.1 - p.1).abs() > 34.0)
                    && on_arrows.iter().all(|p| (q.0 - p.0).abs() > w / 2.0 + 4.0 || (q.1 - p.1).abs() > 21.0);
                if inside && clear {
                    best = q;
                    break 'find;
                }
            }
        }
        c.chip(d, "phi_lbl", cd, &text, best.0, best.1, "center", C_ACC, start)?;
    }
    Ok(())
}

fn phys_ac(s: &mut Session, a: AcArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "ac".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let hold = fin(a.hold.unwrap_or(4.0), "hold")?;
    if hold <= 0.0 {
        return Err(ToolError("hold must be positive".into()));
    }
    let mode = a.mode.clone().unwrap_or_else(|| "phasor".into()).to_lowercase();
    if !["phasor", "impedance", "resonance", "transformer"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (`phasor`, `impedance`, `resonance` or `transformer`)")));
    }
    let r = fin(a.r.unwrap_or(20.0), "r")?;
    let l = fin(a.l.unwrap_or(0.1), "l")?;
    let cc = fin(a.c.unwrap_or(5e-5), "c")?;
    let v = fin(a.v_rms.unwrap_or(100.0), "v_rms")?;
    let f = fin(a.f.unwrap_or(100.0), "f")?;
    if !(1e-3..=1e7).contains(&r) || !(1e-9..=1e6).contains(&l) || !(1e-12..=1e3).contains(&cc) {
        return Err(ToolError("r must be positive (1e-3 to 1e7 ohm), l positive (1e-9 to 1e6 H) and c positive (1e-12 to 1e3 F)".into()));
    }
    if !(1e-6..=1e9).contains(&v) || !(1e-3..=1e9).contains(&f) {
        return Err(ToolError("v_rms must be positive (1e-6 to 1e9 V) and f positive (1e-3 to 1e9 Hz)".into()));
    }
    let trans = mode == "transformer";
    if a.wt_deg.is_some() && mode != "phasor" {
        return Err(ToolError("wt_deg is for mode `phasor` only".into()));
    }
    if a.r_extra.is_some() && mode != "resonance" {
        return Err(ToolError("r_extra is for mode `resonance` only".into()));
    }
    if (a.np.is_some() || a.ns.is_some()) && !trans {
        return Err(ToolError("np and ns are for mode `transformer` only".into()));
    }
    let wt = fin(a.wt_deg.unwrap_or(30.0), "wt_deg")?.to_radians();
    let np = fin(a.np.unwrap_or(100.0), "np")?;
    let ns = fin(a.ns.unwrap_or(400.0), "ns")?;
    if !(1.0..=1e6).contains(&np) || !(1.0..=1e6).contains(&ns) {
        return Err(ToolError("np and ns must be between 1 and 1e6 turns".into()));
    }
    let mut rs = vec![r];
    match &a.r_extra {
        Some(x) => {
            if x.len() > 2 {
                return Err(ToolError("r_extra takes at most two resistances".into()));
            }
            for &q in x {
                if !(1e-3..=1e7).contains(&fin(q, "r_extra")?) {
                    return Err(ToolError("each r_extra must be positive (1e-3 to 1e7 ohm)".into()));
                }
                rs.push(q);
            }
        }
        None => rs.extend([r / 2.0, 2.0 * r]),
    }
    let w = TAU * f;
    let (xl, xc) = (ac::x_l(w, l), ac::x_c(w, cc));
    let zz = ac::z(r, xl, xc);
    let phi = ac::phi(r, xl, xc);
    let irms = ac::i_rms(v, zz);
    let pf = ac::power_factor(r, zz);
    let pw = ac::power(v, irms, phi);
    let (vr, vl, vc) = ac::phasor_volts(irms, r, xl, xc);
    let f0 = ac::f0(l, cc);
    let q = ac::q_factor(r, l, cc);
    let bw = ac::bandwidth(r, l);
    let (f_lo, f_hi) = ac::half_power(f0, q);
    let leading = if phi.abs() < 1e-9 { "in phase" } else if phi > 0.0 { "voltage leads" } else { "voltage lags" };
    let kind = if phi.abs() < 1e-9 { "resistive" } else if phi > 0.0 { "inductive" } else { "capacitive" };
    // rms phasors at wt: R along the current, L 90 degrees ahead, C 90 degrees behind
    let pv = |m: f64, ang: f64| json!([m * ang.cos(), m * ang.sin()]);
    let (sx_, sy_) = (vr * wt.cos() - (vl - vc) * wt.sin(), vr * wt.sin() + (vl - vc) * wt.cos());
    let vs = ac::v_secondary(v, np, ns);
    let (is_, ip) = (vs / r, vs / r * ns / np);
    let mut data = json!({"mode": mode, "r": r, "l": l, "c": cc, "v_rms": v, "f": f, "omega": w, "x_l": xl, "x_c": xc, "z": zz, "phi": phi, "phi_deg": phi.to_degrees(),
        "leading": leading, "character": kind, "i_rms": irms, "i_peak": irms * 2f64.sqrt(), "power_factor": pf, "power": pw, "v_r": vr, "v_l": vl, "v_c": vc,
        "wt": wt, "phasors": {"v_r": pv(vr, wt), "v_l": pv(vl, wt + PI / 2.0), "v_c": pv(vc, wt - PI / 2.0), "v": [sx_, sy_]},
        "f0": f0, "q": q, "bandwidth": bw, "f_low": f_lo, "f_high": f_hi, "i_resonance": v / r});
    if mode == "resonance" {
        data["curves"] = json!(rs.iter().map(|&rr| json!({"r": rr, "q": ac::q_factor(rr, l, cc), "bandwidth": ac::bandwidth(rr, l), "i_peak_rms": v / rr})).collect::<Vec<_>>());
    }
    if trans {
        data["np"] = json!(np);
        data["ns"] = json!(ns);
        data["ratio"] = json!(ns / np);
        data["v_s"] = json!(vs);
        data["i_s"] = json!(is_);
        data["i_p"] = json!(ip);
        data["power"] = json!(vs * is_);
    }

    let hz = |x: f64| si(x, "Hz");
    let mut lines: Vec<(String, &str)> = vec![];
    match mode.as_str() {
        "phasor" => {
            lines.push((format!("f = {}, ω = {}", hz(f), rps(w)), C_V));
            lines.push((format!("V_R = {}, V_L = {}", si(vr, "V"), si(vl, "V")), C_VR));
            lines.push((format!("V_C = {}, V = {} rms", si(vc, "V"), si(v, "V")), C_VC));
            lines.push((format!("φ = atan((XL - XC)/R) = {:+.1}°", phi.to_degrees()), C_ACC));
            lines.push((format!("{leading} ({kind})"), C_ACC));
        }
        "impedance" => {
            lines.push((format!("XL = ωL = {}, XC = {}", si(xl, "Ω"), si(xc, "Ω")), C_VL));
            lines.push(("Z = sqrt(R^2 + (XL - XC)^2)".to_string(), C_V));
            lines.push((format!("Z = {}, I = V/Z = {}", si(zz, "Ω"), si(irms, "A")), C_I));
            lines.push((format!("P = V I cos φ = {}", si(pw, "W")), C_VR));
            lines.push((format!("φ = {:+.1}°, cos φ ratio = {}", phi.to_degrees(), sig3(pf)), C_ACC));
        }
        "resonance" => {
            lines.push((format!("f0 = 1/(2π sqrt(LC)) = {}", hz(f0)), C_V));
            lines.push((format!("Q ratio = {} = sqrt(L/C)/R", sig3(q)), C_ACC));
            lines.push((format!("bandwidth f0/Q = {}", hz(bw)), C_VL));
            lines.push((format!("I at resonance = V/R = {}", si(v / r, "A")), C_I));
            lines.push((format!("at {}: I = {}, φ = {:+.0}°", hz(f), si(irms, "A"), phi.to_degrees()), C_VC));
        }
        _ => {
            lines.push((format!("Vs/Vp = Ns/Np, ratio = {}", sig3(ns / np)), C_V));
            lines.push((format!("Vp = {}, Vs = {}", si(v, "V"), si(vs, "V")), C_VL));
            lines.push((format!("Is = Vs/R = {}", si(is_, "A")), C_VC));
            lines.push((format!("Ip = Is Ns/Np = {}", si(ip, "A")), C_I));
            lines.push((format!("P in = P out = {}", si(vs * is_, "W")), C_VR));
        }
    }

    let mut created: Vec<String> = vec![];
    s.edit(|dd| {
        let d = dd;
        let wd = get_world(d, &wid)?;
        let look = is_25d(&wd, &a.style)?;
        let (xw, yh) = (wd.x[1] - wd.x[0], wd.y[1] - wd.y[0]);
        let start = default_start(d, a.start);
        let t_end = start + 0.8 + hold;
        let area_r = [wd.x[0] + 0.04 * xw, wd.y[0] + 0.05 * yh, wd.x[1] - 0.04 * xw, wd.y[1] - 0.05 * yh];
        let rc_ = match (a.rect, a.size) {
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
        if !rc_.iter().all(|x| x.is_finite()) || rc_[2] <= rc_[0] || rc_[3] <= rc_[1] {
            return Err(ToolError("rect is [x_min, y_min, x_max, y_max] with max above min".into()));
        }
        if rc_[0] < wd.x[0] - eps || rc_[2] > wd.x[1] + eps || rc_[1] < wd.y[0] - eps || rc_[3] > wd.y[1] + eps {
            return Err(ToolError(format!("the drawing does not fit in the world: rect {:?} m is outside x {}..{} m, y {}..{} m", rc_, n(wd.x[0]), n(wd.x[1]), n(wd.y[0]), n(wd.y[1]))));
        }
        let (rw, rh) = (rc_[2] - rc_[0], rc_[3] - rc_[1]);
        if rh * wd.sy < 430.0 || rw * wd.sx < 760.0 {
            return Err(ToolError(format!("the drawing area ({} by {} px) is too small for the circuit, picture and readouts (needs at least 760 by 430 px): enlarge `rect` or `size`", (rw * wd.sx).round(), (rh * wd.sy).round())));
        }
        hide_world_scale(d, &wid);
        let gx = 14.0 / wd.sx;
        let split = rc_[0] + 0.48 * rw;
        let mk = |r: [f64; 4]| Card { r, sx: wd.sx, sy: wd.sy };
        let pc = mk([rc_[0], rc_[1], split - gx / 2.0, rc_[3]]);
        let gc = mk([split + gx / 2.0, rc_[1], rc_[2], rc_[3]]);
        let mut c = Ctx { id: id.clone(), wid: wid.clone(), created: vec![] };
        for (nm, cd) in [("circuit", pc), ("graph", gc)] {
            let pid = format!("plate_{id}_{nm}");
            if look {
                put_plate_rect(d, &pid, &wid, &wd, cd.r, start, &mut c.created)?;
            } else {
                let p = cd.r;
                let q4 = vec![[n(p[0]), n(p[1])], [n(p[2]), n(p[1])], [n(p[2]), n(p[3])], [n(p[0]), n(p[3])]];
                c.add(d, json!({"id": pid, "label": "panel", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 2, "points": q4}), true, start)?;
            }
        }

        // ---------------- circuit card: picture on top, readouts beneath
        let title = if trans { "Ideal transformer" } else { "Series RLC circuit, AC source" };
        c.text(d, "title", title, pc.pt(16.0, pc.h() - CARD_TITLE_DROP), C_TEXT, "left", start)?;
        let ro_h = 5.0 * 30.0 + 14.0;
        let (vx0, vy0, vx1, vy1) = (18.0, ro_h + 8.0, pc.w() - 18.0, pc.h() - 48.0);
        poly(&mut c, d, &pc, "view", [vx0, vy0, vx1, vy1], start)?;
        let (xl_, xr) = (vx0 + 34.0, vx1 - 26.0);
        let (yt, yb) = (vy1 - 50.0, vy0 + 56.0);
        let ym = (yt + yb) / 2.0;
        let xm = (xl_ + xr) / 2.0;
        if !trans {
            let (cr, cl) = (xl_ + 62.0, xl_ + 62.0 + 138.0);
            circle(&mut c, d, &pc, "src", (xl_, ym), 22.0, C_V, start)?;
            seg(&mut c, d, &pc, "w_st", &[(xl_, ym + 22.0), (xl_, yt), (cr - 35.0, yt)], C_WIRE, 3.0, start)?;
            seg(&mut c, d, &pc, "w_sb", &[(xl_, ym - 22.0), (xl_, yb), (xm - 9.0, yb)], C_WIRE, 3.0, start)?;
            zigzag(&mut c, d, &pc, "res", (cr - 35.0, yt), (cr + 35.0, yt), C_VR, start)?;
            seg(&mut c, d, &pc, "w_rl", &[(cr + 35.0, yt), (cl - 40.0, yt)], C_WIRE, 3.0, start)?;
            coil_h(&mut c, d, &pc, "coil", (cl - 40.0, cl + 40.0), yt, C_VL, start)?;
            seg(&mut c, d, &pc, "w_tr", &[(cl + 40.0, yt), (xr, yt), (xr, yb), (xm + 9.0, yb)], C_WIRE, 3.0, start)?;
            seg(&mut c, d, &pc, "cap_l", &[(xm - 9.0, yb - 18.0), (xm - 9.0, yb + 18.0)], C_VC, 6.0, start)?;
            seg(&mut c, d, &pc, "cap_r", &[(xm + 9.0, yb - 18.0), (xm + 9.0, yb + 18.0)], C_VC, 6.0, start)?;
            c.arrow(d, "i_arrow", &pc, (xr, ym + 18.0), (xr, ym - 18.0), C_I, start)?;
            c.chip(d, "i_lbl", &pc, &format!("I = {}", si(irms, "A")), xr - 14.0, ym, "right", C_I, start)?;
            c.chip(d, "r_lbl", &pc, &format!("R = {}", si(r, "Ω")), cr, yt + 32.0, "center", C_VR, start)?;
            c.chip(d, "l_lbl", &pc, &format!("L = {}", si(l, "H")), cl, yt + 32.0, "center", C_VL, start)?;
            c.chip(d, "c_lbl", &pc, &format!("C = {}", si(cc, "F")), xm, yb - 36.0, "center", C_VC, start)?;
            c.chip(d, "v_lbl", &pc, &si(v, "V"), xl_ + 32.0, ym, "left", C_V, start)?;
        } else {
            let (xp, xs) = (xl_ + 78.0, xr - 76.0);
            let (ct, cb) = (ym + 48.0, ym - 48.0);
            circle(&mut c, d, &pc, "src", (xl_, ym), 22.0, C_V, start)?;
            seg(&mut c, d, &pc, "w_st", &[(xl_, ym + 22.0), (xl_, ct), (xp, ct)], C_WIRE, 3.0, start)?;
            seg(&mut c, d, &pc, "w_sb", &[(xl_, ym - 22.0), (xl_, cb), (xp, cb)], C_WIRE, 3.0, start)?;
            coil_v(&mut c, d, &pc, "coil_p", xp, ct, cb, 5, 1.0, C_VL, start)?;
            coil_v(&mut c, d, &pc, "coil_s", xs, ct, cb, 5, -1.0, C_VC, start)?;
            for (nm, x) in [("core_a", xm - 5.0), ("core_b", xm + 5.0)] {
                seg(&mut c, d, &pc, nm, &[(x, ct + 14.0), (x, cb - 14.0)], C_WIRE, 5.0, start)?;
            }
            seg(&mut c, d, &pc, "w_pt", &[(xs, ct), (xr, ct), (xr, ym + 30.0)], C_WIRE, 3.0, start)?;
            zigzag(&mut c, d, &pc, "load", (xr, ym + 30.0), (xr, ym - 30.0), C_VR, start)?;
            seg(&mut c, d, &pc, "w_pb", &[(xr, ym - 30.0), (xr, cb), (xs, cb)], C_WIRE, 3.0, start)?;
            c.chip(d, "np_lbl", &pc, &format!("{} turns", sig3(np)), xp, ct + 30.0, "center", C_VL, start)?;
            c.chip(d, "ns_lbl", &pc, &format!("{} turns", sig3(ns)), xs, ct + 30.0, "center", C_VC, start)?;
            c.chip(d, "r_lbl", &pc, &format!("R = {}", si(r, "Ω")), xr + 6.0, cb - 30.0, "right", C_VR, start)?;
            c.chip(d, "v_lbl", &pc, &si(v, "V"), xl_ + 2.0, cb - 30.0, "left", C_V, start)?;
        }
        for (i, (txt, colr)) in lines.iter().enumerate() {
            c.text(d, &format!("rd{}", i + 1), txt, pc.pt(18.0, ro_h - 30.0 - 30.0 * i as f64), colr, "left", start)?;
        }

        // ---------------- graph card
        let gtitle = match mode.as_str() {
            "phasor" => "Phasors, v(t) and i(t)",
            "impedance" => "Impedance triangle, reactances",
            "resonance" => "Resonance: I_rms against f",
            _ => "Primary and secondary voltage",
        };
        c.text(d, "g_title", gtitle, gc.pt(16.0, gc.h() - CARD_TITLE_DROP), C_TEXT, "left", start)?;
        let (gx0, gy1, gx1) = (18.0, gc.h() - 48.0, gc.w() - 18.0);
        let two = mode == "phasor" || mode == "impedance";
        let tr = format!("{id}_ph");
        ensure_tracker(d, &tr, 0.0)?;
        let wave_top = if two { 14.0 + 0.30 * (gy1 - 14.0) } else { gy1 };
        let wav_b = [gx0, 14.0, gx1, wave_top];
        let pic_b = [gx0, wave_top + 8.0, gx1, gy1];
        // legend rows sit under the curves (resonance, transformer); the plot is above them
        let rows = if mode == "resonance" { rs.len() } else if trans { 2 } else { 0 };
        let (px0, px1) = (wav_b[0] + if two { 36.0 } else { 70.0 }, wav_b[2] - 40.0);
        let py0 = wav_b[1] + if two { 16.0 } else { 52.0 + 34.0 * rows as f64 };
        let py1 = wav_b[3] - if two { 44.0 } else { 54.0 };
        if two {
            poly(&mut c, d, &gc, "pic", pic_b, start)?;
            if mode == "phasor" {
                phasors_anim(&mut c, d, &gc, pic_b, &tr, wt, (vr, vl, vc), phi, start)?;
            } else {
                tip_to_tail(&mut c, d, &gc, pic_b, 0.0, (r, xl, xc), ["R", "XL", "XC", &format!("Z = {}", si(zz, "Ω"))], phi, start)?;
            }
        }
        poly(&mut c, d, &gc, "wave", wav_b, start)?;
        seg(&mut c, d, &gc, "ax_x", &[(px0, py0), (px1 + 10.0, py0)], C_WIRE, 3.0, start)?;
        seg(&mut c, d, &gc, "ax_y", &[(px0, py0), (px0, py1 + 8.0)], C_WIRE, 3.0, start)?;
        let ymid = (py0 + py1) / 2.0;
        let half = (py1 - py0) / 2.0 / 1.15;
        let top_row = wav_b[3] - 22.0;
        match mode.as_str() {
            "phasor" => {
                let fx = |th: f64| px0 + (px1 - px0) * th / (2.0 * TAU);
                dashed(&mut c, d, &gc, "zero", &[(px0, ymid), (px1, ymid)], C_MUTED, start)?;
                let vc_: Vec<P> = (0..=240).map(|k| { let th = 2.0 * TAU * k as f64 / 240.0; (fx(th), ymid + half * (th + phi).sin()) }).collect();
                let ic_: Vec<P> = (0..=240).map(|k| { let th = 2.0 * TAU * k as f64 / 240.0; (fx(th), ymid + half * th.sin()) }).collect();
                seg(&mut c, d, &gc, "i_curve", &ic_, C_I, 3.5, start)?;
                seg(&mut c, d, &gc, "v_curve", &vc_, C_V, 3.5, start)?;
                let tm = wt.rem_euclid(TAU);
                let tt = format!("({}+{tr})", n(tm));
                let kx = (px1 - px0) / (2.0 * TAU);
                let xe = format!("{}+({})*{tt}", n(gc.r[0] + px0 / gc.sx), n(kx / gc.sx));
                let ye = |amp: f64, ph: f64| format!("{}+({})*sin({tt}+({}))", n(gc.r[1] + ymid / gc.sy), n(amp / gc.sy), n(ph));
                c.line(d, "t_v", "marker line", vec![[xe.clone(), n(gc.r[1] + py0 / gc.sy)], [xe.clone(), n(gc.r[1] + py1 / gc.sy)]], C_ACC, 2.0, true, None, start)?;
                for (nm, col, ph) in [("t_dv", C_V, phi), ("t_di", C_I, 0.0)] {
                    let pv = json!({"id": format!("{id}_{nm}"), "label": "marker dot", "type": "point", "on": wid, "x": xe, "y": ye(half, ph), "radius": 8, "color": col});
                    c.add(d, pv, false, start)?;
                }
                c.chip(d, "leg_v", &gc, &format!("v: {} peak", si(v * 2f64.sqrt(), "V")), px1 + 6.0, top_row, "right", C_V, start)?;
                c.chip(d, "leg_i", &gc, &format!("i: {} peak", si(irms * 2f64.sqrt(), "A")), px0 - 6.0, top_row, "left", C_I, start)?;
                c.text(d, "wt_lbl", "ωt", gc.pt(px1 + 16.0, py0 - 8.0), C_MUTED, "left", start)?;
            }
            "impedance" => {
                // reactances against frequency
                let fmax = 2.2 * f.max(f0);
                let ymax = (3.0 * r).max(1.6 * zz).max(1.3 * xl);
                let fx = |ff: f64| px0 + (px1 - px0) * ff / fmax;
                let fy = |y: f64| py0 + (py1 - py0) * y / ymax;
                let nn = 300;
                let fs: Vec<f64> = (1..=nn).map(|k| fmax * k as f64 / nn as f64).collect();
                let line = |g: &dyn Fn(f64) -> f64| -> Vec<P> { fs.iter().map(|&ff| (fx(ff), fy(g(ff)))).collect() };
                let (ylo, yhi) = (py0, py1 + 6.0);
                clipped(&mut c, d, &gc, "xl_c", &line(&|ff| ac::x_l(TAU * ff, l)), ylo, yhi, C_VL, 3.5, start)?;
                clipped(&mut c, d, &gc, "xc_c", &line(&|ff| ac::x_c(TAU * ff, cc)), ylo, yhi, C_VC, 3.5, start)?;
                clipped(&mut c, d, &gc, "z_c", &line(&|ff| ac::z(r, ac::x_l(TAU * ff, l), ac::x_c(TAU * ff, cc))), ylo, yhi, C_V, 4.5, start)?;
                dashed(&mut c, d, &gc, "r_line", &[(px0, fy(r)), (px1, fy(r))], C_VR, start)?;
                dashed(&mut c, d, &gc, "f_v", &[(fx(f), py0), (fx(f), py1)], C_ACC, start)?;
                dot(&mut c, d, &gc, "f_dot", (fx(f), fy(zz)), C_V, start)?;
                c.chip(d, "leg_xl", &gc, "XL", px0 - 6.0, top_row, "left", C_VL, start)?;
                c.chip(d, "leg_xc", &gc, "XC", px0 + 40.0, top_row, "left", C_VC, start)?;
                c.chip(d, "leg_z", &gc, "Z", px0 + 86.0, top_row, "left", C_V, start)?;
                c.chip(d, "leg_r", &gc, "R", px0 + 118.0, top_row, "left", C_VR, start)?;
                c.chip(d, "f_lbl", &gc, &format!("f = {}", si(f, "Hz")), px1 + 6.0, top_row, "right", C_ACC, start)?;
                c.text(d, "f_ax", "f", gc.pt(px1 + 16.0, py0 - 8.0), C_MUTED, "left", start)?;
            }
            "resonance" => {
                let fmax = (2.0 * f0).max(1.15 * f);
                let rmin = rs.iter().cloned().fold(f64::MAX, f64::min);
                let imax = 1.12 * v / rmin;
                let fx = |ff: f64| px0 + (px1 - px0) * ff / fmax;
                let fy = |i: f64| py0 + (py1 - py0) * i / imax;
                let nn = 400;
                for (k, &rr) in rs.iter().enumerate() {
                    let pts: Vec<P> = (1..=nn).map(|j| { let ff = fmax * j as f64 / nn as f64; (fx(ff), fy(ac::i_at(v, rr, l, cc, ff))) }).collect();
                    let col = R_COL[if k == 0 { 1 } else if k == 1 { 0 } else { 2 }];
                    seg(&mut c, d, &gc, &format!("curve{k}"), &pts, col, if k == 0 { 4.5 } else { 3.0 }, start)?;
                    let lab = format!("R = {}, Q ratio = {}", si(rr, "Ω"), sig3(ac::q_factor(rr, l, cc)));
                    c.chip(d, &format!("leg{k}"), &gc, &lab, gx0 + 14.0, 14.0 + 22.0 + 34.0 * (rows - 1 - k) as f64, "left", col, start)?;
                }
                dashed(&mut c, d, &gc, "f0_v", &[(fx(f0), py0), (fx(f0), py1 + 6.0)], C_V, start)?;
                c.chip(d, "f0_lbl", &gc, &format!("f0 = {}", si(f0, "Hz")), fx(f0), py1 + 28.0, "center", C_V, start)?;
                // half-power bandwidth of the main curve
                let hp = fy(v / r / 2f64.sqrt());
                seg(&mut c, d, &gc, "bw_line", &[(fx(f_lo), hp), (fx(f_hi), hp)], C_ACC, 4.0, start)?;
                dot(&mut c, d, &gc, "bw_a", (fx(f_lo), hp), C_ACC, start)?;
                dot(&mut c, d, &gc, "bw_b", (fx(f_hi), hp), C_ACC, start)?;
                c.chip(d, "bw_lbl", &gc, &format!("Δf = {}", si(bw, "Hz")), px1 + 6.0, py1 - 22.0, "right", C_ACC, start)?;
                dashed(&mut c, d, &gc, "f_v", &[(fx(f), py0), (fx(f), fy(irms))], C_MUTED, start)?;
                dot(&mut c, d, &gc, "f_dot", (fx(f), fy(irms)), C_I, start)?;
                c.chip(d, "f_lbl", &gc, &format!("f = {}", si(f, "Hz")), px1 + 6.0, py1 - 58.0, "right", C_I, start)?;
                c.text(d, "y_lbl", "I_rms", gc.pt(px0 - 10.0, py1 - 2.0), C_MUTED, "right", start)?;
                x_ticks(&mut c, d, &gc, "tk", px0, px1, py0, fmax, "Hz", start)?;
            }
            _ => {
                let per = 1.0 / f;
                let fx = |t: f64| px0 + (px1 - px0) * t / (2.0 * per);
                let top = v.max(vs);
                dashed(&mut c, d, &gc, "zero", &[(px0, ymid), (px1, ymid)], C_MUTED, start)?;
                let vp_: Vec<P> = (0..=240).map(|k| { let th = TAU * 2.0 * k as f64 / 240.0; (fx(th / TAU * per), ymid + half * v / top * th.sin()) }).collect();
                let vs_: Vec<P> = (0..=240).map(|k| { let th = TAU * 2.0 * k as f64 / 240.0; (fx(th / TAU * per), ymid + half * vs / top * th.sin()) }).collect();
                seg(&mut c, d, &gc, "vp_curve", &vp_, C_VL, 3.5, start)?;
                seg(&mut c, d, &gc, "vs_curve", &vs_, C_VC, 3.5, start)?;
                c.chip(d, "leg_p", &gc, &format!("vp: {} peak", si(v * 2f64.sqrt(), "V")), gx0 + 14.0, 14.0 + 22.0 + 34.0, "left", C_VL, start)?;
                c.chip(d, "leg_s", &gc, &format!("vs: {} peak", si(vs * 2f64.sqrt(), "V")), gx0 + 14.0, 14.0 + 22.0, "left", C_VC, start)?;
                x_ticks(&mut c, d, &gc, "tk", px0, px1, py0, 2.0 * per, "s", start)?;
            }
        }

        if mode == "phasor" {
            // one turn of the phasors while the marker runs along the traces
            tween(d, &tr, 0.0, TAU, start + 0.8, hold)?;
        }
        data["start"] = json!(start);
        data["end"] = json!(r3(t_end));
        data["motion_end"] = json!(r3(t_end));
        if look {
            auto_look(d, &c.created, &[]);
        }
        created = c.created.clone();
        if a.fade_out.unwrap_or(false) {
            let fo = fade_created(d, &created, &wid, t_end);
            data["fade_out_at"] = json!(fo);
            data["chain_start"] = json!(r3(fo + 0.15));
        }
        Ok(())
    })?;
    let summary = format!("AC `{id}` ({mode}): Z = {}, phi = {:+.1} deg, I = {}, f0 = {}", si(zz, "Ω"), phi.to_degrees(), si(irms, "A"), si(f0, "Hz"));
    Ok(Outcome::new(summary).created(created).data(data))
}
