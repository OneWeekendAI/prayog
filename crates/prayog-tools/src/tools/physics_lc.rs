//! Physics toolset: `phys_lc`. LC (undamped) and LCR (damped) oscillations: the capacitor starts charged to `q0` with no
//! current, `q(t) = q0 cos(w0 t)` with `w0 = 1/sqrt(LC)`, or the under, critical and overdamped closed forms from R against
//! `2 sqrt(L/C)`. Two cards: the circuit (capacitor, inductor, resistor) with the readouts beneath it, and the q(t) graph
//! (optionally i(t)) with the t marker above the energy bars (U_C, U_L, total). The maths lives in `crate::physics::lc`.
use super::build::n;
use super::physics::*;
use super::physics_gauss::{fin, Card, Ctx, CW};
use super::physics_look::{auto_look, hide_world_scale, is_25d, put_plate_rect, CARD_TITLE_DROP};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::lc;
use crate::registry::ToolDef;
use crate::session::Session;
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

const C_POS: &str = "#ef5350";
const C_NEG: &str = "#42a5f5";
const C_WIRE: &str = "#9fb0c8";
const C_CUR: &str = "#ffd166";
const C_Q: &str = "#4dd0e1";
const C_RES: &str = "#ba68c8";
const C_IND: &str = "#66bb6a";
const C_TOT: &str = "#e8eaed";

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_lc", "physics", 2, "LC and LCR oscillations. `mode`: `lc` (default; undamped, q(t) = q0 cos(w0 t), w0 = 1/sqrt(LC), energy swaps between capacitor and inductor with a constant total) or `lcr` (series resistor; the regime comes from R against Rc = 2 sqrt(L/C): underdamped q = q0 e^(-Rt/2L)(cos wd t + (R/2L wd) sin wd t) with wd = sqrt(w0^2 - (R/2L)^2), critically damped q = q0 (1 + a t) e^(-a t), overdamped with cosh and sinh; the capacitor starts charged with i(0) = 0). SI inputs `l` (H, default 0.1), `c` (F, default 100 uF), `r` (ohm, lcr only, default 0.3 Rc), the start as `q0` (C) or `v0` (V, q0 = C v0, default 10 V), `t` (s, marker time, default 1/8 of the period, or the span/8 when overdamped) and `show_i` (also draw i(t)). Draws a circuit card (capacitor with charge sign, inductor, resistor, current arrow) with readouts w0, f, T, regime and q, i at t, and a q(t) graph with the t marker (envelope for underdamped) above energy bars U_C = q^2/2C, U_L = L i^2/2 and the total. Static picture (hold `hold` seconds); 2.5D card look by default, `style: \"flat\"` opts out. Refuses non-positive l or c, a negative r, zero charge, r given with mode lc, and t beyond the plotted span. Returns w0, f, T, regime, alpha, w_d, q, i, U_C, U_L, U_total, U_0 and the span in SI units.", LcArgs, r#"{"id":"lc","mode":"lcr","l":0.1,"c":0.0001,"r":20}"#, phys_lc)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LcArgs {
    /// Id prefix (default `lc`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `lc` (default, undamped) or `lcr` (damped).
    pub mode: Option<String>,
    /// Inductance in H (default 0.1).
    pub l: Option<f64>,
    /// Capacitance in F (default 1e-4).
    pub c: Option<f64>,
    /// Resistance in ohm (lcr only; default 0.3 times the critical value 2 sqrt(L/C)).
    pub r: Option<f64>,
    /// Starting charge on the capacitor in C (default C times `v0`).
    pub q0: Option<f64>,
    /// Starting capacitor voltage in V (default 10; ignored when `q0` is given).
    pub v0: Option<f64>,
    /// Marker time in s (default 1/8 of the period; within the plotted span).
    pub t: Option<f64>,
    /// Also draw the current i(t) (dashed, scaled to its own peak; default false).
    pub show_i: Option<bool>,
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
    /// Seconds the finished picture stays after it appears (default 3).
    pub hold: Option<f64>,
}

pub(super) fn sig3(x: f64) -> String {
    if x == 0.0 {
        return "0".into();
    }
    let dec = (2.0 - x.abs().log10().floor()).clamp(0.0, 4.0) as usize;
    let s = format!("{x:.dec$}");
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
}
/// Value with an SI prefix and a unit, e.g. `50 ms`.
pub(super) fn si(v: f64, unit: &str) -> String {
    if v == 0.0 {
        return format!("0 {unit}");
    }
    let table = [(1e-12, "p"), (1e-9, "n"), (1e-6, "µ"), (1e-3, "m"), (1.0, ""), (1e3, "k"), (1e6, "M")];
    let mut pick = table[0];
    for t in table {
        if v.abs() >= t.0 * 0.9995 {
            pick = t;
        }
    }
    format!("{} {}{unit}", sig3(v / pick.0), pick.1)
}

pub(super) type P = (f64, f64);
#[allow(clippy::too_many_arguments)]
pub(super) fn seg(c: &mut Ctx, d: &mut crate::session::Doc, pc: &Card, name: &str, pts: &[P], color: &str, w: f64, t: f64) -> Result<()> {
    c.line(d, name, "wire", pts.iter().map(|p| pc.pt(p.0, p.1)).collect(), color, w, false, None, t)?;
    Ok(())
}
#[allow(clippy::too_many_arguments)]
pub(super) fn dashed(c: &mut Ctx, d: &mut crate::session::Doc, pc: &Card, name: &str, pts: &[P], color: &str, t: f64) -> Result<()> {
    c.line(d, name, "marker line", pts.iter().map(|p| pc.pt(p.0, p.1)).collect(), color, 2.0, true, None, t)?;
    Ok(())
}
pub(super) fn dot(c: &mut Ctx, d: &mut crate::session::Doc, pc: &Card, name: &str, at: P, color: &str, t: f64) -> Result<()> {
    let p = pc.pt(at.0, at.1);
    let v = json!({"id": format!("{}_{name}", c.id), "label": "marker dot", "type": "point", "on": c.wid, "x": p[0], "y": p[1], "radius": 8, "color": color});
    c.add(d, v, false, t)?;
    Ok(())
}


#[allow(clippy::too_many_arguments)]
fn bar(c: &mut Ctx, d: &mut crate::session::Doc, gc: &Card, name: &str, x0: f64, x1: f64, y: f64, color: &str, t: f64) -> Result<()> {
    let pts = vec![gc.pt(x0, y - 8.0), gc.pt(x1, y - 8.0), gc.pt(x1, y + 8.0), gc.pt(x0, y + 8.0)];
    let v = json!({"id": format!("{}_{name}", c.id), "label": "energy bar", "type": "polygon", "on": c.wid, "closed": true, "color": color, "width": 1, "fill": color, "fill_opacity": 0.85, "points": pts});
    c.add(d, v, false, t)?;
    Ok(())
}

fn phys_lc(s: &mut Session, a: LcArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "lc".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let hold = fin(a.hold.unwrap_or(3.0), "hold")?;
    if hold <= 0.0 {
        return Err(ToolError("hold must be positive".into()));
    }
    let mode = a.mode.clone().unwrap_or_else(|| "lc".into()).to_lowercase();
    if mode != "lc" && mode != "lcr" {
        return Err(ToolError(format!("unknown mode `{mode}` (`lc` or `lcr`)")));
    }
    let damped = mode == "lcr";
    let l = fin(a.l.unwrap_or(0.1), "l")?;
    let cc = fin(a.c.unwrap_or(1e-4), "c")?;
    if !(1e-9..=1e6).contains(&l) || !(1e-12..=1e3).contains(&cc) {
        return Err(ToolError("l must be positive (1e-9 to 1e6 H) and c positive (1e-12 to 1e3 F)".into()));
    }
    let rc = lc::r_crit(l, cc);
    if !damped && a.r.is_some() {
        return Err(ToolError("r is for mode `lcr` only (mode `lc` has no resistor)".into()));
    }
    let r = if damped { fin(a.r.unwrap_or(0.3 * rc), "r")? } else { 0.0 };
    if r < 0.0 || r > 1e9 {
        return Err(ToolError("r must not be negative (0 to 1e9 ohm)".into()));
    }
    let q0 = match (a.q0, a.v0) {
        (Some(q), _) => fin(q, "q0")?,
        (None, Some(v)) => cc * fin(v, "v0")?,
        (None, None) => cc * 10.0,
    };
    if q0 == 0.0 || q0.abs() > 1e6 {
        return Err(ToolError("the starting charge must not be zero (give `q0` or a non-zero `v0`; at most 1e6 C)".into()));
    }
    let w0 = lc::omega0(l, cc);
    let al = lc::alpha(l, r);
    let reg = lc::regime(l, cc, r);
    let wd = if damped && reg == lc::Regime::Under { lc::omega_d(l, cc, r) } else { w0 };
    let period0 = std::f64::consts::TAU / w0;
    // the plotted span and the default marker time
    let (tmax, t_def) = if !damped {
        (2.0 * period0, period0 / 8.0)
    } else if reg == lc::Regime::Under {
        let td = std::f64::consts::TAU / wd;
        let span = if al > 0.0 { (3.0 * td).min(5.0 / al) } else { 3.0 * td };
        (span, td / 8.0)
    } else {
        let beta = if reg == lc::Regime::Over { (al * al - w0 * w0).sqrt() } else { 0.0 };
        let span = 5.0 / (al - beta);
        (span, span / 8.0)
    };
    let t = fin(a.t.unwrap_or(t_def), "t")?;
    if t < 0.0 {
        return Err(ToolError("t must not be negative".into()));
    }
    if t > tmax * (1.0 + 1e-9) {
        return Err(ToolError(format!("t must be within the plotted span {} s", sig3(tmax))));
    }
    let show_i = a.show_i.unwrap_or(false);
    let q_t = lc::charge(l, cc, r, q0, t);
    let i_t = lc::current(l, cc, r, q0, t);
    let ucv = lc::u_c(cc, q_t);
    let ulv = lc::u_l(l, i_t);
    let utot = ucv + ulv;
    let u0 = lc::u_c(cc, q0);
    let lost = (u0 - utot).max(0.0);
    let regime_key = if !damped { "undamped" } else { match reg { lc::Regime::Under => "under", lc::Regime::Critical => "critical", lc::Regime::Over => "over" } };
    let data = json!({"mode": mode, "l": l, "c": cc, "r": r, "q0": q0, "v0": q0 / cc, "omega0": w0, "f": w0 / std::f64::consts::TAU, "period": period0, "r_crit": rc,
        "regime": regime_key, "alpha": al, "omega_d": if damped && reg == lc::Regime::Under { wd } else { 0.0 }, "t": t, "span": tmax,
        "q": q_t, "i": i_t, "u_c": ucv, "u_l": ulv, "u_total": utot, "u0": u0, "u_lost": lost});
    let mut data = data;

    let mut lines: Vec<(String, &str)> = vec![];
    lines.push((format!("ω0 = 1/sqrt(LC) = {}", rps(w0)), C_Q));
    lines.push((format!("f = {}, T = {}", si(w0 / std::f64::consts::TAU, "Hz"), si(period0, "s")), C_Q));
    lines.push(if !damped {
        ("undamped (R = 0)".to_string(), C_TOT)
    } else {
        match reg {
            lc::Regime::Under => (format!("underdamped, R < Rc = {}", si(rc, "Ω")), C_RES),
            lc::Regime::Critical => (format!("critically damped, R = Rc = {}", si(rc, "Ω")), C_RES),
            lc::Regime::Over => (format!("overdamped, R > Rc = {}", si(rc, "Ω")), C_RES),
        }
    });
    lines.push((format!("q = {}, i = {}", si(q_t, "C"), si(i_t, "A")), C_CUR));
    lines.push(if !damped {
        (format!("U = q0^2/2C = {}", si(u0, "J")), C_TOT)
    } else {
        match reg {
            lc::Regime::Under => (format!("α = {}, ωd = {}", rps(al), rps(wd)), C_TOT),
            lc::Regime::Critical => (format!("α = ω0 = {}", rps(al)), C_TOT),
            lc::Regime::Over => (format!("α = {}, β = {}", rps(al), rps((al * al - w0 * w0).sqrt())), C_TOT),
        }
    });

    let mut created: Vec<String> = vec![];
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let look = is_25d(&w, &a.style)?;
        let (xw, yh) = (w.x[1] - w.x[0], w.y[1] - w.y[0]);
        let start = default_start(d, a.start);
        let t_end = start + 0.8 + hold;
        let area_r = [w.x[0] + 0.04 * xw, w.y[0] + 0.05 * yh, w.x[1] - 0.04 * xw, w.y[1] - 0.05 * yh];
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
        if rc_[0] < w.x[0] - eps || rc_[2] > w.x[1] + eps || rc_[1] < w.y[0] - eps || rc_[3] > w.y[1] + eps {
            return Err(ToolError(format!("the drawing does not fit in the world: rect {:?} m is outside x {}..{} m, y {}..{} m", rc_, n(w.x[0]), n(w.x[1]), n(w.y[0]), n(w.y[1]))));
        }
        let (rw, rh) = (rc_[2] - rc_[0], rc_[3] - rc_[1]);
        if rh * w.sy < 430.0 || rw * w.sx < 760.0 {
            return Err(ToolError(format!("the drawing area ({} by {} px) is too small for the circuit, graph and readouts (needs at least 760 by 430 px): enlarge `rect` or `size`", (rw * w.sx).round(), (rh * w.sy).round())));
        }
        hide_world_scale(d, &wid);
        let gx = 14.0 / w.sx;
        let split = rc_[0] + 0.48 * rw;
        let mk = |r: [f64; 4]| Card { r, sx: w.sx, sy: w.sy };
        let pc = mk([rc_[0], rc_[1], split - gx / 2.0, rc_[3]]);
        let gc = mk([split + gx / 2.0, rc_[1], rc_[2], rc_[3]]);
        let mut c = Ctx { id: id.clone(), wid: wid.clone(), created: vec![] };
        for (nm, cd) in [("circuit", pc), ("graph", gc)] {
            let pid = format!("plate_{id}_{nm}");
            if look {
                put_plate_rect(d, &pid, &wid, &w, cd.r, start, &mut c.created)?;
            } else {
                let p = cd.r;
                let q4 = vec![[n(p[0]), n(p[1])], [n(p[2]), n(p[1])], [n(p[2]), n(p[3])], [n(p[0]), n(p[3])]];
                c.add(d, json!({"id": pid, "label": "panel", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 2, "points": q4}), true, start)?;
            }
        }

        // ---------------- circuit card: picture on top, readouts beneath
        let title = if damped { "LCR circuit: damped oscillation" } else { "LC circuit: oscillation" };
        c.text(d, "title", title, pc.pt(16.0, pc.h() - CARD_TITLE_DROP), C_TEXT, "left", start)?;
        let ro_h = 5.0 * 30.0 + 14.0;
        let (vx0, vy0, vx1, vy1) = (18.0, ro_h + 8.0, pc.w() - 18.0, pc.h() - 48.0);
        let vb = vec![pc.pt(vx0, vy0), pc.pt(vx1, vy0), pc.pt(vx1, vy1), pc.pt(vx0, vy1)];
        c.add(d, json!({"id": format!("{id}_view"), "label": "picture area", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 1.5, "fill": "#0b1224", "fill_opacity": 0.9, "points": vb}), false, start)?;
        let (xl, xr) = (vx0 + 60.0, vx1 - 56.0);
        let (yt, yb) = (vy1 - 50.0, vy0 + 46.0);
        let ym = (yt + yb) / 2.0;
        let xm = (xl + xr) / 2.0;
        // left rail: the capacitor, top plate carries q
        let qn = q_t / q0.abs();
        let (top_c, bot_c) = if qn.abs() < 1e-6 { (C_WIRE, C_WIRE) } else if q_t > 0.0 { (C_POS, C_NEG) } else { (C_NEG, C_POS) };
        seg(&mut c, d, &pc, "w_ct", &[(xl, yt), (xl, ym + 9.0)], C_WIRE, 3.0, start)?;
        seg(&mut c, d, &pc, "w_cb", &[(xl, ym - 9.0), (xl, yb)], C_WIRE, 3.0, start)?;
        seg(&mut c, d, &pc, "cap_top", &[(xl - 26.0, ym + 9.0), (xl + 26.0, ym + 9.0)], top_c, 6.0, start)?;
        seg(&mut c, d, &pc, "cap_bot", &[(xl - 26.0, ym - 9.0), (xl + 26.0, ym - 9.0)], bot_c, 6.0, start)?;
        c.chip(d, "c_lbl", &pc, &format!("C = {}", si(cc, "F")), xl + 34.0, ym + 34.0, "left", C_Q, start)?;
        // top wire with the current arrow (clockwise when the top plate is discharging)
        seg(&mut c, d, &pc, "w_t", &[(xl, yt), (xr, yt), (xr, ym + 34.0)], C_WIRE, 3.0, start)?;
        let ax = xm;
        let ipeak = q0.abs() * w0;
        if i_t.abs() > 1e-6 * ipeak {
            let (p0, p1) = if i_t < 0.0 { (ax - 22.0, ax + 22.0) } else { (ax + 22.0, ax - 22.0) };
            c.arrow(d, "i_arrow", &pc, (p0, yt), (p1, yt), C_CUR, start)?;
        }
        c.chip(d, "i_lbl", &pc, &format!("i = {}", si(i_t, "A")), ax, yt + 34.0, "center", C_CUR, start)?;
        // right rail: the resistor (lcr) or a plain wire (lc)
        if damped {
            let rz: Vec<P> = {
                let mut p = vec![(xr, ym + 34.0)];
                for k in 0..6 {
                    p.push((xr + if k % 2 == 0 { -11.0 } else { 11.0 }, ym + 34.0 - 68.0 * (k as f64 + 0.5) / 6.0));
                }
                p.push((xr, ym - 34.0));
                p
            };
            seg(&mut c, d, &pc, "res", &rz, C_RES, 4.0, start)?;
            seg(&mut c, d, &pc, "w_rb", &[(xr, ym - 34.0), (xr, yb), (xm + 50.0, yb)], C_WIRE, 3.0, start)?;
            c.chip(d, "r_lbl", &pc, &format!("R = {}", si(r, "Ω")), xr - 22.0, ym, "right", C_RES, start)?;
        } else {
            seg(&mut c, d, &pc, "w_rb", &[(xr, ym + 34.0), (xr, yb), (xm + 50.0, yb)], C_WIRE, 3.0, start)?;
        }
        // inductor (coils, bottom wire)
        let (lx0, lx1) = (xm - 50.0, xm + 50.0);
        seg(&mut c, d, &pc, "w_bl", &[(xl, yb), (lx0, yb)], C_WIRE, 3.0, start)?;
        let rad = (lx1 - lx0) / 8.0;
        let mut coil: Vec<P> = vec![];
        for k in 0..4 {
            let cx = lx0 + rad * (2.0 * k as f64 + 1.0);
            for j in 0..=10 {
                let th = std::f64::consts::PI * (1.0 - j as f64 / 10.0);
                coil.push((cx + rad * th.cos(), yb + 0.9 * rad * th.sin()));
            }
        }
        seg(&mut c, d, &pc, "coil", &coil, C_IND, 4.0, start)?;
        c.chip(d, "l_lbl", &pc, &format!("L = {}", si(l, "H")), xm, yb - 34.0, "center", C_IND, start)?;
        for (i, (txt, colr)) in lines.iter().enumerate() {
            c.text(d, &format!("rd{}", i + 1), txt, pc.pt(18.0, ro_h - 30.0 - 30.0 * i as f64), colr, "left", start)?;
        }

        // ---------------- graph card: q(t) on top, energy bars beneath
        c.text(d, "g_title", "q(t) on the capacitor", gc.pt(16.0, gc.h() - CARD_TITLE_DROP), C_TEXT, "left", start)?;
        if show_i {
            c.chip(d, "leg_i", &gc, "i(t) scaled", gc.w() - 18.0, gc.h() - CARD_TITLE_DROP + 4.0, "right", C_CUR, start)?;
        }
        let nrow = if damped { 4 } else { 3 };
        let bars_h = nrow as f64 * 34.0 + 14.0;
        let (gx0, gy0, gx1, gy1) = (18.0, bars_h + 26.0, gc.w() - 18.0, gc.h() - 48.0);
        let gb = vec![gc.pt(gx0, gy0), gc.pt(gx1, gy0), gc.pt(gx1, gy1), gc.pt(gx0, gy1)];
        c.add(d, json!({"id": format!("{id}_gview"), "label": "graph area", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 1.5, "fill": "#0b1224", "fill_opacity": 0.9, "points": gb}), false, start)?;
        let (px0, px1) = (gx0 + 100.0, gx1 - 44.0);
        let (py0, py1) = (gy0 + 54.0, gy1 - 46.0);
        let ymid = (py0 + py1) / 2.0;
        let half = (py1 - py0) / 2.0 / 1.2;
        let fx = |tt: f64| px0 + (px1 - px0) * tt / tmax;
        let fy = |qn: f64| ymid + half * qn;
        let samples = 240;
        let qcurve: Vec<P> = (0..=samples).map(|k| { let tt = tmax * k as f64 / samples as f64; (fx(tt), fy(lc::charge(l, cc, r, q0, tt) / q0)) }).collect();
        seg(&mut c, d, &gc, "ax_x", &[(px0, py0), (px1 + 10.0, py0)], C_WIRE, 3.0, start)?;
        seg(&mut c, d, &gc, "ax_y", &[(px0, py0), (px0, py1 + 8.0)], C_WIRE, 3.0, start)?;
        dashed(&mut c, d, &gc, "zero", &[(px0, ymid), (px1, ymid)], C_MUTED, start)?;
        for (nm, sg) in [("hi", 1.0), ("lo", -1.0)] {
            dashed(&mut c, d, &gc, &format!("lvl_{nm}"), &[(px0, fy(sg * q0.signum())), (px1, fy(sg * q0.signum()))], C_MUTED, start)?;
            let lab = format!("{}{}", if sg * q0 > 0.0 { "+" } else { "-" }, si(q0.abs(), "C"));
            c.chip(d, &format!("lvl_{nm}_lbl"), &gc, &lab, px0 - 8.0, fy(sg * q0.signum()), "right", C_MUTED, start)?;
        }
        for k in 1..=4 {
            let xx = fx(tmax * k as f64 / 4.0);
            seg(&mut c, d, &gc, &format!("tk{k}"), &[(xx, py0), (xx, py0 - 8.0)], C_WIRE, 2.0, start)?;
            if k % 2 == 0 {
                c.text(d, &format!("tkl{k}"), &si(tmax * k as f64 / 4.0, "s"), gc.pt(xx, py0 - 36.0), C_MUTED, "center", start)?;
            }
        }
        if damped && reg == lc::Regime::Under && al < 0.5 * wd && al > 0.0 {
            let amp = (1.0 + (al / wd).powi(2)).sqrt();
            for (nm, sg) in [("env_hi", 1.0), ("env_lo", -1.0)] {
                let pts: Vec<P> = (0..=60).map(|k| { let tt = tmax * k as f64 / 60.0; (fx(tt), fy(sg * amp * (-al * tt).exp())) }).collect();
                dashed(&mut c, d, &gc, nm, &pts, C_RES, start)?;
            }
        }
        if show_i {
            let ip = (0..=samples).map(|k| lc::current(l, cc, r, q0, tmax * k as f64 / samples as f64).abs()).fold(0.0f64, f64::max).max(1e-300);
            let icurve: Vec<P> = (0..=samples).map(|k| { let tt = tmax * k as f64 / samples as f64; (fx(tt), fy(lc::current(l, cc, r, q0, tt) / ip)) }).collect();
            seg(&mut c, d, &gc, "i_curve", &icurve, C_CUR, 3.0, start)?;
        }
        seg(&mut c, d, &gc, "q_curve", &qcurve, C_Q, 4.5, start)?;
        let (xm2, ym2) = (fx(t), fy(q_t / q0));
        if t > 1e-12 * tmax {
            dashed(&mut c, d, &gc, "t_v", &[(xm2, py0), (xm2, py1)], C_RES, start)?;
        }
        dot(&mut c, d, &gc, "t_dot", (xm2, ym2), C_RES, start)?;
        let tw = CW * format!("t = {}", si(t, "s")).chars().count() as f64 + 12.0;
        let tx = (xm2 - tw / 2.0).clamp(px0 + 8.0, px1 - tw) + tw / 2.0;
        c.chip(d, "t_lbl", &gc, &format!("t = {}", si(t, "s")), tx, py1 + 30.0, "center", C_RES, start)?;

        // energy bars: full length is the starting energy
        let bb = vec![gc.pt(gx0, 14.0), gc.pt(gx1, 14.0), gc.pt(gx1, 14.0 + bars_h), gc.pt(gx0, 14.0 + bars_h)];
        c.add(d, json!({"id": format!("{id}_bview"), "label": "energy area", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 1.5, "fill": "#0b1224", "fill_opacity": 0.9, "points": bb}), false, start)?;
        let (bx0, bx1) = (gx0 + 70.0, gx1 - 130.0);
        let mut rows: Vec<(&str, &str, f64, &str)> = vec![("U_C", "cap", ucv, C_Q), ("U_L", "ind", ulv, C_IND), ("total", "tot", utot, C_TOT)];
        if damped {
            rows.push(("lost", "lost", lost, C_RES));
        }
        for (k, (lab, nm, val, colr)) in rows.iter().enumerate() {
            let y = 14.0 + bars_h - 24.0 - 34.0 * k as f64;
            let ol = vec![(bx0, y - 8.0), (bx1, y - 8.0), (bx1, y + 8.0), (bx0, y + 8.0), (bx0, y - 8.0)];
            seg(&mut c, d, &gc, &format!("bo_{nm}"), &ol, C_MUTED, 1.0, start)?;
            let frac = (val / u0).clamp(0.0, 1.0);
            if frac > 1e-6 {
                bar(&mut c, d, &gc, &format!("bar_{nm}"), bx0, bx0 + (bx1 - bx0) * frac, y, colr, start)?;
            }
            c.text(d, &format!("bl_{nm}"), lab, gc.pt(gx0 + 12.0, y - 6.0), colr, "left", start)?;
            c.text(d, &format!("bv_{nm}"), &si(*val, "J"), gc.pt(gx1 - 12.0, y - 6.0), colr, "right", start)?;
        }

        data["start"] = json!(start);
        data["end"] = json!(r3(t_end));
        data["motion_end"] = json!(r3(t_end));
        if look {
            auto_look(d, &c.created, &[]);
        }
        created = c.created.clone();
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, t_end);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    let summary = format!("LC `{id}` ({mode}, {}): w0 = {}, T = {}, q({}) = {}, U_total = {}", regime_key, rps(w0), si(period0, "s"), si(t, "s"), si(q_t, "C"), si(utot, "J"));
    Ok(Outcome::new(summary).created(created).data(data))
}

/// A rate in rad/s without an SI prefix (the lint knows `rad`, not `krad`).
pub(super) fn rps(x: f64) -> String {
    format!("{} rad/s", sig3(x))
}
