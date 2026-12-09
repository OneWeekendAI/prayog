//! Physics toolset: `phys_rl`. RL circuit current growth (`i = (V/R)(1 - e^(-t/tau))`) and decay (`i = I0 e^(-t/tau)`)
//! with `tau = L/R`. Two cards: the circuit (battery, switch, resistor, inductor) with the readouts beneath it, and the
//! i(t) graph with the tau marker (63.2 % rise, 36.8 % fall) and a `t` marker. The maths lives in `crate::physics::rl`.
use super::build::n;
use super::physics::*;
use super::physics_gauss::{fin, Card, Ctx, CW};
use super::physics_look::{auto_look, hide_world_scale, is_25d, put_plate_rect, CARD_TITLE_DROP};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::rl;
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
const C_TAU: &str = "#4dd0e1";
const C_RES: &str = "#ba68c8";
const C_IND: &str = "#66bb6a";

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_rl", "physics", 2, "RL circuit current growth or decay. `mode`: `growth` (default; the switch closes at t = 0 and i = (V/R)(1 - e^(-t/tau)) climbs from 0 to V/R) or `decay` (the source is shorted out and i = I0 e^(-t/tau) falls from I0, default V/R), with tau = L/R. SI inputs `v` (V, default 12), `r` (ohm, default 10), `l` (H, default 0.5), `t` (s, the marker time, default 2 tau, 0 to 10 tau) and `i0` (A, decay only). Draws a circuit card (battery, switch, resistor, inductor, current arrow) with readouts tau, i(t), V_L = L di/dt, V_R = i R and the energy U = 1/2 L i^2, and an i(t) graph with the tau marker at 63.2 % (growth) or 36.8 % (decay) and the t marker dot. Static picture (hold `hold` seconds); 2.5D card look by default, `style: \"flat\"` opts out. Refuses non-positive r or l, a zero v (growth), a negative t and t beyond 10 tau. Returns tau, i, di/dt, V_L, V_R, U and the tau-point current in SI units.", RlArgs, r#"{"id":"rl","mode":"growth","v":12,"r":10,"l":0.5}"#, phys_rl)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RlArgs {
    /// Id prefix (default `rl`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `growth` (default) or `decay`.
    pub mode: Option<String>,
    /// Source voltage in V (default 12; not zero for growth).
    pub v: Option<f64>,
    /// Resistance in ohm (default 10).
    pub r: Option<f64>,
    /// Inductance in H (default 0.5).
    pub l: Option<f64>,
    /// Marker time in s after the switch changes (default 2 tau, 0 to 10 tau).
    pub t: Option<f64>,
    /// Decay only: the starting current in A (default V/R).
    pub i0: Option<f64>,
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

fn sig3(x: f64) -> String {
    if x == 0.0 {
        return "0".into();
    }
    let dec = (2.0 - x.abs().log10().floor()).clamp(0.0, 4.0) as usize;
    let s = format!("{x:.dec$}");
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
}
/// Value with an SI prefix and a unit, e.g. `50 ms`.
fn si(v: f64, unit: &str) -> String {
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

type P = (f64, f64);
#[allow(clippy::too_many_arguments)]
fn seg(c: &mut Ctx, d: &mut crate::session::Doc, pc: &Card, name: &str, pts: &[P], color: &str, w: f64, t: f64) -> Result<()> {
    c.line(d, name, "wire", pts.iter().map(|p| pc.pt(p.0, p.1)).collect(), color, w, false, None, t)?;
    Ok(())
}
#[allow(clippy::too_many_arguments)]
fn dashed(c: &mut Ctx, d: &mut crate::session::Doc, pc: &Card, name: &str, pts: &[P], color: &str, t: f64) -> Result<()> {
    c.line(d, name, "marker line", pts.iter().map(|p| pc.pt(p.0, p.1)).collect(), color, 2.0, true, None, t)?;
    Ok(())
}
fn dot(c: &mut Ctx, d: &mut crate::session::Doc, pc: &Card, name: &str, at: P, color: &str, t: f64) -> Result<()> {
    let p = pc.pt(at.0, at.1);
    let v = json!({"id": format!("{}_{name}", c.id), "label": "marker dot", "type": "point", "on": c.wid, "x": p[0], "y": p[1], "radius": 8, "color": color});
    c.add(d, v, false, t)?;
    Ok(())
}

fn phys_rl(s: &mut Session, a: RlArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "rl".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let hold = fin(a.hold.unwrap_or(3.0), "hold")?;
    if hold <= 0.0 {
        return Err(ToolError("hold must be positive".into()));
    }
    let mode = a.mode.clone().unwrap_or_else(|| "growth".into()).to_lowercase();
    if mode != "growth" && mode != "decay" {
        return Err(ToolError(format!("unknown mode `{mode}` (`growth` or `decay`)")));
    }
    let grow = mode == "growth";
    let v = fin(a.v.unwrap_or(12.0), "v")?;
    let r = fin(a.r.unwrap_or(10.0), "r")?;
    let l = fin(a.l.unwrap_or(0.5), "l")?;
    if v.abs() > 1e5 || !(1e-6..=1e9).contains(&r) || !(1e-9..=1e6).contains(&l) {
        return Err(ToolError("r must be positive (1e-6 to 1e9 ohm), l positive (1e-9 to 1e6 H) and v within 100000 V".into()));
    }
    if grow && v == 0.0 {
        return Err(ToolError("v must not be zero for growth".into()));
    }
    let tau = rl::tau(l, r);
    let i0 = match a.i0 {
        Some(x) => fin(x, "i0")?,
        None => v / r,
    };
    if !grow && i0 == 0.0 {
        return Err(ToolError("the starting current must not be zero for decay (give `i0` or a non-zero `v`)".into()));
    }
    let t = fin(a.t.unwrap_or(2.0 * tau), "t")?;
    if t < 0.0 {
        return Err(ToolError("t must not be negative".into()));
    }
    if t > 10.0 * tau * (1.0 + 1e-9) {
        return Err(ToolError(format!("t must be within 10 tau = {} s", sig3(10.0 * tau))));
    }
    let i_top = if grow { v / r } else { i0 }; // the level the curve starts from or heads for
    let i_t = if grow { rl::growth(v, r, l, t) } else { rl::decay(i0, r, l, t) };
    let didt = if grow { rl::didt_growth(v, r, l, t) } else { rl::didt_decay(i0, r, l, t) };
    let vl = rl::v_l(l, didt);
    let vr = i_t * r;
    let u = rl::energy(l, i_t);
    let i_tau = if grow { rl::growth(v, r, l, tau) } else { rl::decay(i0, r, l, tau) };
    let frac_tau = i_tau / i_top;
    let pct = if grow { "63.2%" } else { "36.8%" };
    let data0 = json!({"mode": mode, "v": v, "r": r, "l": l, "tau": tau, "t": t, "i0": if grow { 0.0 } else { i0 }, "i_final": if grow { v / r } else { 0.0 }, "i_scale": i_top,
        "i": i_t, "di_dt": didt, "v_l": vl, "v_r": vr, "u": u, "i_tau": i_tau, "tau_fraction": frac_tau, "u_max": rl::energy(l, i_top)});
    let mut data = data0;

    let mut lines: Vec<(String, &str)> = vec![];
    lines.push((format!("tau = L/R = {}", si(tau, "s")), C_TAU));
    lines.push((format!("t = {}: i = {}", si(t, "s"), si(i_t, "A")), C_CUR));
    lines.push((format!("V_L = L di/dt = {}", si(vl, "V")), C_IND));
    lines.push((format!("V_R = i R = {}", si(vr, "V")), C_RES));
    lines.push((format!("U = 1/2 L i^2 = {}", si(u, "J")), C_TEXT));

    let mut created: Vec<String> = vec![];
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let look = is_25d(&w, &a.style)?;
        let (xw, yh) = (w.x[1] - w.x[0], w.y[1] - w.y[0]);
        let start = default_start(d, a.start);
        let t_end = start + 0.8 + hold;
        let area_r = [w.x[0] + 0.04 * xw, w.y[0] + 0.05 * yh, w.x[1] - 0.04 * xw, w.y[1] - 0.05 * yh];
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
        if rc[0] < w.x[0] - eps || rc[2] > w.x[1] + eps || rc[1] < w.y[0] - eps || rc[3] > w.y[1] + eps {
            return Err(ToolError(format!("the drawing does not fit in the world: rect {:?} m is outside x {}..{} m, y {}..{} m", rc, n(w.x[0]), n(w.x[1]), n(w.y[0]), n(w.y[1]))));
        }
        let (rw, rh) = (rc[2] - rc[0], rc[3] - rc[1]);
        if rh * w.sy < 430.0 || rw * w.sx < 760.0 {
            return Err(ToolError(format!("the drawing area ({} by {} px) is too small for the circuit, graph and readouts (needs at least 760 by 430 px): enlarge `rect` or `size`", (rw * w.sx).round(), (rh * w.sy).round())));
        }
        hide_world_scale(d, &wid);
        let gx = 14.0 / w.sx;
        let split = rc[0] + 0.48 * rw;
        let mk = |r: [f64; 4]| Card { r, sx: w.sx, sy: w.sy };
        let pc = mk([rc[0], rc[1], split - gx / 2.0, rc[3]]);
        let gc = mk([split + gx / 2.0, rc[1], rc[2], rc[3]]);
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
        let title = if grow { "RL circuit: current growth" } else { "RL circuit: current decay" };
        c.text(d, "title", title, pc.pt(16.0, pc.h() - CARD_TITLE_DROP), C_TEXT, "left", start)?;
        let ro_h = 5.0 * 30.0 + 14.0;
        let (vx0, vy0, vx1, vy1) = (18.0, ro_h + 8.0, pc.w() - 18.0, pc.h() - 48.0);
        let vb = vec![pc.pt(vx0, vy0), pc.pt(vx1, vy0), pc.pt(vx1, vy1), pc.pt(vx0, vy1)];
        c.add(d, json!({"id": format!("{id}_view"), "label": "picture area", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 1.5, "fill": "#0b1224", "fill_opacity": 0.9, "points": vb}), false, start)?;
        let (xl, xr) = (vx0 + 48.0, vx1 - 48.0);
        let (yt, yb) = (vy1 - 50.0, vy0 + 46.0);
        let ym = (yt + yb) / 2.0;
        let xm = (xl + xr) / 2.0;
        // left rail: battery (growth) or a plain shorting wire (decay)
        if grow {
            seg(&mut c, d, &pc, "w_bt", &[(xl, yt), (xl, ym + 7.0)], C_WIRE, 3.0, start)?;
            seg(&mut c, d, &pc, "w_bb", &[(xl, ym - 7.0), (xl, yb)], C_WIRE, 3.0, start)?;
            let (top_c, bot_c) = if v >= 0.0 { (C_POS, C_NEG) } else { (C_NEG, C_POS) };
            seg(&mut c, d, &pc, "batt_pos", &[(xl - 22.0, ym + 7.0), (xl + 22.0, ym + 7.0)], top_c, 5.0, start)?;
            seg(&mut c, d, &pc, "batt_neg", &[(xl - 11.0, ym - 7.0), (xl + 11.0, ym - 7.0)], bot_c, 8.0, start)?;
            c.chip(d, "v_lbl", &pc, &si(v, "V"), xl + 30.0, ym, "left", C_CUR, start)?;
        } else {
            seg(&mut c, d, &pc, "w_short", &[(xl, yt), (xl, yb)], C_WIRE, 3.0, start)?;
            c.chip(d, "v_lbl", &pc, "shorted", xl + 20.0, ym, "left", C_MUTED, start)?;
        }
        // top wire with the switch (closed) and the current arrow
        let (sl, sr) = (xm - 20.0, xm + 20.0);
        seg(&mut c, d, &pc, "w_t1", &[(xl, yt), (sl, yt)], C_WIRE, 3.0, start)?;
        seg(&mut c, d, &pc, "w_t2", &[(sr, yt), (xr, yt), (xr, ym + 34.0)], C_WIRE, 3.0, start)?;
        seg(&mut c, d, &pc, "sw", &[(sl, yt), (sr, yt)], C_CUR, 4.0, start)?;
        dot(&mut c, d, &pc, "sw_l", (sl, yt), C_CUR, start)?;
        dot(&mut c, d, &pc, "sw_r", (sr, yt), C_CUR, start)?;
        c.chip(d, "sw_lbl", &pc, "S", xm, yt - 34.0, "center", C_CUR, start)?;
        let ax = xm + (xr - xm) * 0.55;
        c.arrow(d, "i_arrow", &pc, (ax - 20.0, yt), (ax + 20.0, yt), C_CUR, start)?;
        c.chip(d, "i_lbl", &pc, &format!("i = {}", si(i_t, "A")), ax, yt + 34.0, "center", C_CUR, start)?;
        // resistor (zigzag, right rail)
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
        // readouts
        for (i, (txt, colr)) in lines.iter().enumerate() {
            c.text(d, &format!("rd{}", i + 1), txt, pc.pt(18.0, ro_h - 30.0 - 30.0 * i as f64), colr, "left", start)?;
        }

        // ---------------- graph card
        c.text(d, "g_title", if grow { "i(t): rising to V/R" } else { "i(t): falling from I0" }, gc.pt(16.0, gc.h() - CARD_TITLE_DROP), C_TEXT, "left", start)?;
        let (gx0, gy0, gx1, gy1) = (18.0, 18.0, gc.w() - 18.0, gc.h() - 48.0);
        let gb = vec![gc.pt(gx0, gy0), gc.pt(gx1, gy0), gc.pt(gx1, gy1), gc.pt(gx0, gy1)];
        c.add(d, json!({"id": format!("{id}_gview"), "label": "graph area", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 1.5, "fill": "#0b1224", "fill_opacity": 0.9, "points": gb}), false, start)?;
        let (px0, px1) = (gx0 + 74.0, gx1 - 44.0);
        let (py0, py1) = (gy0 + 62.0, gy1 - 62.0);
        let nt = (t / tau).ceil().clamp(5.0, 10.0);
        let step = if nt > 6.0 { 2.0 } else { 1.0 };
        let (tmax, ymax) = (nt * tau, 1.15 * i_top.abs());
        let sgn = if i_top < 0.0 { -1.0 } else { 1.0 };
        // a negative current (v < 0) is drawn mirrored: the curve is plotted as |i|
        let fx = |tt: f64| px0 + (px1 - px0) * tt / tmax;
        let fy = |ii: f64| py0 + (py1 - py0) * (sgn * ii) / ymax;
        let curve: Vec<P> = (0..=120)
            .map(|k| {
                let tt = tmax * k as f64 / 120.0;
                let ii = if grow { rl::growth(v, r, l, tt) } else { rl::decay(i0, r, l, tt) };
                (fx(tt), fy(ii))
            })
            .collect();
        seg(&mut c, d, &gc, "ax_x", &[(px0, py0), (px1 + 10.0, py0)], C_WIRE, 3.0, start)?;
        seg(&mut c, d, &gc, "ax_y", &[(px0, py0), (px0, py1 + 14.0)], C_WIRE, 3.0, start)?;
        c.chip(d, "ax_t", &gc, "t", px1 + 18.0, py0, "left", C_MUTED, start)?;
        c.chip(d, "ax_i", &gc, "i", px0 + 4.0, py1 + 34.0, "left", C_MUTED, start)?;
        let mut kk = 1.0;
        while kk <= nt + 1e-9 {
            let xx = fx(kk * tau);
            seg(&mut c, d, &gc, &format!("tk{}", kk as i32), &[(xx, py0), (xx, py0 - 8.0)], C_WIRE, 2.0, start)?;
            let lab = if kk == 1.0 { "τ".to_string() } else { format!("{}τ", kk as i32) };
            c.text(d, &format!("tkl{}", kk as i32), &lab, gc.pt(xx, py0 - 36.0), C_MUTED, "center", start)?;
            kk += step;
        }
        // 100 % level (the plateau for growth, the start for decay)
        let ytop = fy(i_top);
        dashed(&mut c, d, &gc, "lvl", &[(px0, ytop), (px1, ytop)], C_MUTED, start)?;
        c.chip(d, "lvl_lbl", &gc, "100%", px0 - 8.0, ytop, "right", C_MUTED, start)?;
        seg(&mut c, d, &gc, "curve", &curve, C_CUR, 4.5, start)?;
        // tau marker
        let (xt, yt2) = (fx(tau), fy(i_tau));
        dashed(&mut c, d, &gc, "tau_v", &[(xt, py0), (xt, yt2)], C_TAU, start)?;
        dashed(&mut c, d, &gc, "tau_h", &[(px0, yt2), (xt, yt2)], C_TAU, start)?;
        dot(&mut c, d, &gc, "tau_dot", (xt, yt2), C_TAU, start)?;
        c.chip(d, "tau_lbl", &gc, pct, px0 - 8.0, yt2, "right", C_TAU, start)?;
        // t marker
        let (xm2, ym2) = (fx(t), fy(i_t));
        if t > 1e-12 * tau && (t - tau).abs() > 1e-9 * tau {
            dashed(&mut c, d, &gc, "t_v", &[(xm2, py0), (xm2, py1)], C_RES, start)?;
        }
        dot(&mut c, d, &gc, "t_dot", (xm2, ym2), C_RES, start)?;
        let tw = CW * format!("t = {}", si(t, "s")).chars().count() as f64 + 12.0;
        let tx = (xm2 - tw / 2.0).clamp(px0 + 8.0, px1 - tw) + tw / 2.0;
        c.chip(d, "t_lbl", &gc, &format!("t = {}", si(t, "s")), tx, py1 + 34.0, "center", C_RES, start)?;
        let iw = CW * format!("i = {}", si(i_t, "A")).chars().count() as f64 + 12.0;
        let ix = (xm2 + 16.0).min(px1 - iw + 6.0);
        let iy = if grow { (ym2 - 30.0).max(py0 + 24.0) } else { (ym2 + 30.0).min(py1 - 10.0) };
        c.chip(d, "i_at_t", &gc, &format!("i = {}", si(i_t, "A")), ix, iy, "left", C_RES, start)?;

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
    let summary = format!("RL `{id}` ({mode}): tau = {}, i({}) = {}, U = {}", si(tau, "s"), si(t, "s"), si(i_t, "A"), si(u, "J"));
    Ok(Outcome::new(summary).created(created).data(data))
}
