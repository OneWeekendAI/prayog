//! Physics toolset: `phys_capacitor`. Capacitors in series and parallel (circuit picture with plates and a `C_eq` readout),
//! a parallel-plate capacitor with a dielectric slab partly or fully inserted (`C = K eps0 A / d`, with the battery kept
//! on or taken off), the stored energy `U = 1/2 C V^2`, and charge sharing between two capacitors. The maths lives in
//! `crate::physics::capacitor`. Two cards: the picture (no axes) and the readouts.
use super::build::n;
use super::physics::*;
use super::physics_gauss::{fin, trim, Card, Ctx, CW};
use super::physics_look::{CARD_TITLE_DROP, auto_look, hide_world_scale, is_25d, put_plate_rect};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::capacitor as cap;
use crate::registry::ToolDef;
use crate::session::Session;
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

const C_POS: &str = "#ef5350";
const C_NEG: &str = "#42a5f5";
const C_NEUT: &str = "#9fb0c8";
const C_WIRE: &str = "#9fb0c8";
const C_DIEL: &str = "#4dd0e1";
const C_VAL: &str = "#ffd166";
const C_RES: &str = "#ba68c8";

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_capacitor", "physics", 2, "Capacitors. `mode`: `series` (default) or `parallel` (2 to 4 capacitors `c` in uF on a battery of `v` volts; a circuit picture with plates, the C_eq readout, the charge and voltage on each and the energy U = 1/2 C V^2), `dielectric` (a parallel-plate capacitor, area `area` cm^2, gap `gap` mm, with a slab of constant `k` slid in over the fraction `inserted` (0 to 1) of the plate: C = eps0 A / d (1 + f (K - 1)); `fixed`: `v` keeps the battery on (V constant, Q grows, default) or `q` takes it off first (Q constant, V falls); readout shows C, Q, V and U before and after) or `sharing` (two capacitors `c` = [C1, C2] uF charged to `v` and `v2` volts, then joined with like plates together (a negative `v2` means the plates are joined the other way round): charge and voltage before and after, V = (Q1 + Q2) / (C1 + C2), and the energy lost = C1 C2 / (2 (C1 + C2)) (V1 - V2)^2). Static picture (hold `hold` seconds) with no axes; 2.5D card look by default, `style: \"flat\"` opts out. Refuses non-positive capacitances, a wrong number of capacitors, a zero voltage (series/parallel/dielectric) and k below 1. Returns the capacitances, charges, voltages and energies in SI units (F, C, V, J).", CapArgs, r#"{"id":"cp","mode":"series","c":[2,3,6],"v":12}"#, phys_capacitor)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CapArgs {
    /// Id prefix (default `cp`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `series` (default), `parallel`, `dielectric` or `sharing`.
    pub mode: Option<String>,
    /// Capacitances in uF: 2 to 4 for series/parallel (default [2, 3, 6]), exactly 2 for sharing (default [4, 2]); unused by dielectric.
    pub c: Option<Vec<f64>>,
    /// Battery voltage in V (series, parallel, dielectric; default 12, not zero) or the first capacitor's voltage (sharing, default 12).
    pub v: Option<f64>,
    /// Second capacitor's voltage in V, signed (sharing only; default 0).
    pub v2: Option<f64>,
    /// Plate area in cm^2 (dielectric; default 100).
    pub area: Option<f64>,
    /// Plate gap in mm (dielectric; default 1).
    pub gap: Option<f64>,
    /// Dielectric constant K, at least 1 (dielectric; default 4).
    pub k: Option<f64>,
    /// Fraction of the plate the slab covers, 0 to 1 (dielectric; default 1).
    pub inserted: Option<f64>,
    /// `v` (battery stays connected, default) or `q` (battery removed first) while the slab goes in (dielectric).
    pub fixed: Option<String>,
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

/// Three significant digits, trailing zeros trimmed.
fn sig3(x: f64) -> String {
    if x == 0.0 {
        return "0".into();
    }
    let dec = (2.0 - x.abs().log10().floor()).clamp(0.0, 4.0) as usize;
    let s = format!("{x:.dec$}");
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
}
/// Value with an SI prefix and a unit, e.g. `24 µC`.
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
fn col_of(v: f64) -> &'static str {
    if v.abs() < 1e-12 { C_NEUT } else if v > 0.0 { C_POS } else { C_NEG }
}

type P = (f64, f64);
#[allow(clippy::too_many_arguments)]
fn seg(c: &mut Ctx, d: &mut crate::session::Doc, pc: &Card, name: &str, pts: &[P], color: &str, w: f64, t: f64) -> Result<()> {
    c.line(d, name, "wire", pts.iter().map(|p| pc.pt(p.0, p.1)).collect(), color, w, false, None, t)?;
    Ok(())
}
/// A capacitor symbol: two plates `gap` apart, `half` long. `wire_vertical`: the wire runs up/down (plates horizontal).
#[allow(clippy::too_many_arguments)]
fn cap_sym(c: &mut Ctx, d: &mut crate::session::Doc, pc: &Card, name: &str, at: P, wire_vertical: bool, half: f64, gap: f64, cols: (&str, &str), t: f64) -> Result<()> {
    let g = gap / 2.0;
    let (a, b) = if wire_vertical { ([(at.0 - half, at.1 + g), (at.0 + half, at.1 + g)], [(at.0 - half, at.1 - g), (at.0 + half, at.1 - g)]) } else { ([(at.0 - g, at.1 - half), (at.0 - g, at.1 + half)], [(at.0 + g, at.1 - half), (at.0 + g, at.1 + half)]) };
    seg(c, d, pc, &format!("{name}_pa"), &a, cols.0, 6.0, t)?;
    seg(c, d, pc, &format!("{name}_pb"), &b, cols.1, 6.0, t)
}
/// A battery symbol: long plate (+) and short plate (-).
fn batt_sym(c: &mut Ctx, d: &mut crate::session::Doc, pc: &Card, name: &str, at: P, t: f64) -> Result<()> {
    seg(c, d, pc, &format!("{name}_pos"), &[(at.0 - 22.0, at.1 + 7.0), (at.0 + 22.0, at.1 + 7.0)], C_POS, 5.0, t)?;
    seg(c, d, pc, &format!("{name}_neg"), &[(at.0 - 11.0, at.1 - 7.0), (at.0 + 11.0, at.1 - 7.0)], C_NEG, 8.0, t)
}

fn phys_capacitor(s: &mut Session, a: CapArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "cp".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let hold = fin(a.hold.unwrap_or(3.0), "hold")?;
    if hold <= 0.0 {
        return Err(ToolError("hold must be positive".into()));
    }
    let mode = a.mode.clone().unwrap_or_else(|| "series".into()).to_lowercase();
    if !["series", "parallel", "dielectric", "sharing"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (`series`, `parallel`, `dielectric` or `sharing`)")));
    }
    let v = fin(a.v.unwrap_or(12.0), "v")?;
    if v.abs() > 1e4 {
        return Err(ToolError("v must be within 10000 V".into()));
    }
    if mode != "sharing" && v == 0.0 {
        return Err(ToolError("v must not be zero".into()));
    }
    // capacitances in uF
    let cs_uf: Vec<f64> = match (&a.c, mode.as_str()) {
        (Some(c), _) => c.clone(),
        (None, "sharing") => vec![4.0, 2.0],
        _ => vec![2.0, 3.0, 6.0],
    };
    if mode == "series" || mode == "parallel" {
        if !(2..=4).contains(&cs_uf.len()) {
            return Err(ToolError("c needs 2 to 4 capacitances for series or parallel".into()));
        }
    } else if mode == "sharing" && cs_uf.len() != 2 {
        return Err(ToolError("c needs exactly 2 capacitances for sharing".into()));
    }
    if mode != "dielectric" {
        for x in &cs_uf {
            fin(*x, "c")?;
            if *x <= 0.0 || *x > 1e6 {
                return Err(ToolError("each capacitance must be positive and at most 1e6 uF".into()));
            }
        }
    }
    let cs: Vec<f64> = cs_uf.iter().map(|x| x * 1e-6).collect();
    let v2 = fin(a.v2.unwrap_or(0.0), "v2")?;
    if v2.abs() > 1e4 {
        return Err(ToolError("v2 must be within 10000 V".into()));
    }
    let area_cm2 = fin(a.area.unwrap_or(100.0), "area")?;
    let gap_mm = fin(a.gap.unwrap_or(1.0), "gap")?;
    let k = fin(a.k.unwrap_or(4.0), "k")?;
    let f_in = fin(a.inserted.unwrap_or(1.0), "inserted")?;
    let fixed = a.fixed.clone().unwrap_or_else(|| "v".into()).to_lowercase();
    if mode == "dielectric" {
        if !(0.01..=1e5).contains(&area_cm2) || !(0.001..=1e3).contains(&gap_mm) {
            return Err(ToolError("area must be 0.01 to 100000 cm^2 and gap 0.001 to 1000 mm".into()));
        }
        if k < 1.0 || k > 1e4 {
            return Err(ToolError("k must be at least 1 (and at most 10000)".into()));
        }
        if !(0.0..=1.0).contains(&f_in) {
            return Err(ToolError("inserted must be between 0 and 1".into()));
        }
        if fixed != "v" && fixed != "q" {
            return Err(ToolError("fixed must be `v` or `q`".into()));
        }
    }

    // ---- the numbers (SI)
    let mut data = json!({"mode": mode});
    let mut lines: Vec<(String, String)> = vec![];
    let eq = |t: &str, c: &str| (t.to_string(), c.to_string());
    let (c_eq, q_per, v_per): (f64, Vec<f64>, Vec<f64>) = match mode.as_str() {
        "series" => {
            let ce = cap::series(&cs);
            let q = ce * v;
            (ce, vec![q; cs.len()], cs.iter().map(|c| q / c).collect())
        }
        "parallel" => (cap::parallel(&cs), cs.iter().map(|c| c * v).collect(), vec![v; cs.len()]),
        _ => (0.0, vec![], vec![]),
    };
    // dielectric
    let area_m2 = area_cm2 * 1e-4;
    let gap_m = gap_mm * 1e-3;
    let c0 = cap::plate(1.0, area_m2, gap_m);
    let c_d = cap::plate_partial(k, f_in, area_m2, gap_m);
    // sharing
    let (sc1, sc2) = (cs.first().copied().unwrap_or(1.0), cs.get(1).copied().unwrap_or(1.0));
    let (q1, q2) = (sc1 * v, sc2 * v2);
    let vf = cap::shared_voltage(sc1, v, sc2, v2);
    let (q1f, q2f) = (sc1 * vf, sc2 * vf);
    let u0 = cap::energy(sc1, v) + cap::energy(sc2, v2);
    let u1 = cap::energy(sc1 + sc2, vf);
    let loss = cap::sharing_loss(sc1, v, sc2, v2);

    match mode.as_str() {
        "series" | "parallel" => {
            let ser = mode == "series";
            let u = cap::energy(c_eq, v);
            let q_tot = if ser { c_eq * v } else { q_per.iter().sum() };
            lines.push(eq(if ser { "1/C = 1/C1 + 1/C2 + ..." } else { "C = C1 + C2 + ..." }, C_TEXT));
            lines.push(eq(&format!("C_eq = {}", si(c_eq, "F")), C_VAL));
            if ser {
                lines.push(eq(&format!("Q = C_eq V = {}", si(q_tot, "C")), C_TEXT));
                for (i, vi) in v_per.iter().enumerate() {
                    lines.push(eq(&format!("V{} = Q/C{} = {}", i + 1, i + 1, si(*vi, "V")), C_RES));
                }
            } else {
                lines.push(eq(&format!("V = {} (same)", si(v, "V")), C_TEXT));
                for (i, qi) in q_per.iter().enumerate() {
                    lines.push(eq(&format!("Q{} = C{} V = {}", i + 1, i + 1, si(*qi, "C")), C_RES));
                }
                lines.push(eq(&format!("Q = {}", si(q_tot, "C")), C_TEXT));
            }
            lines.push(eq(&format!("U = 1/2 C V^2 = {}", si(u, "J")), C_TEXT));
            data = json!({"mode": mode, "c_eq": c_eq, "v": v, "q_total": q_tot, "q": q_per, "v_each": v_per, "c": cs, "u": u});
        }
        "dielectric" => {
            let v_fixed = fixed == "v";
            lines.push(eq("C0 = eps0 A / d", C_TEXT));
            lines.push(eq(&format!("   = {}", si(c0, "F")), C_TEXT));
            lines.push(eq("C = f K C0 + C0 - f C0", C_TEXT));
            lines.push(eq(&format!("  = {} (x{})", si(c_d, "F"), sig3(c_d / c0)), C_VAL));
            let (qa, qb, va, vb);
            if v_fixed {
                (qa, qb, va, vb) = (c0 * v, c_d * v, v, v);
                lines.push(eq(&format!("V = {} (battery on)", si(v, "V")), C_TEXT));
                lines.push(eq(&format!("Q: {} -> {}", si(qa, "C"), si(qb, "C")), C_RES));
            } else {
                (qa, qb, va, vb) = (c0 * v, c0 * v, v, c0 * v / c_d);
                lines.push(eq(&format!("Q = {} (isolated)", si(qa, "C")), C_TEXT));
                lines.push(eq(&format!("V: {} -> {}", si(va, "V"), si(vb, "V")), C_RES));
            }
            let (ua, ub) = (cap::energy(c0, va), cap::energy(c_d, vb));
            lines.push(eq(&format!("U = 1/2 C V^2: {}", si(ua, "J")), C_TEXT));
            lines.push(eq(&format!("   -> {}", si(ub, "J")), C_TEXT));
            data = json!({"mode": mode, "c0": c0, "c": c_d, "ratio": c_d / c0, "q_before": qa, "q_after": qb, "v_before": va, "v_after": vb, "u_before": ua, "u_after": ub, "k": k, "inserted": f_in, "fixed": fixed, "area_m2": area_m2, "gap_m": gap_m});
        }
        _ => {
            lines.push(eq(&format!("Q = Q1 + Q2 = {}", si(q1 + q2, "C")), C_TEXT));
            lines.push(eq(&format!("V = Q/(C1+C2) = {}", si(vf, "V")), C_VAL));
            lines.push(eq(&format!("Q1' = {}", si(q1f, "C")), C_RES));
            lines.push(eq(&format!("Q2' = {}", si(q2f, "C")), C_RES));
            lines.push(eq(&format!("U before = {}", si(u0, "J")), C_TEXT));
            lines.push(eq(&format!("U after = {}", si(u1, "J")), C_TEXT));
            lines.push(eq(&format!("Lost = {}", si(u0 - u1, "J")), C_VAL));
            lines.push(eq("= C1C2(V1-V2)^2/2(C1+C2)", C_MUTED));
            data = json!({"mode": mode, "c1": sc1, "c2": sc2, "v1": v, "v2": v2, "q1": q1, "q2": q2, "q_total": q1 + q2, "v_final": vf, "q1_after": q1f, "q2_after": q2f,
                "u_before": u0, "u_after": u1, "energy_lost": u0 - u1, "loss_closed_form": loss});
        }
    }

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
            return Err(ToolError(format!("the drawing area ({} by {} px) is too small for the picture and readouts (needs at least 760 by 430 px): enlarge `rect` or `size`", (rw * w.sx).round(), (rh * w.sy).round())));
        }
        hide_world_scale(d, &wid);
        let gx = 14.0 / w.sx;
        let split = rc[0] + 0.57 * rw;
        let mk = |r: [f64; 4]| Card { r, sx: w.sx, sy: w.sy };
        let pc = mk([rc[0], rc[1], split - gx / 2.0, rc[3]]);
        let rd = mk([split + gx / 2.0, rc[1], rc[2], rc[3]]);
        let mut c = Ctx { id: id.clone(), wid: wid.clone(), created: vec![] };
        for (nm, cd) in [("picture", pc), ("readout", rd)] {
            let pid = format!("plate_{id}_{nm}");
            if look {
                put_plate_rect(d, &pid, &wid, &w, cd.r, start, &mut c.created)?;
            } else {
                let p = cd.r;
                let q4 = vec![[n(p[0]), n(p[1])], [n(p[2]), n(p[1])], [n(p[2]), n(p[3])], [n(p[0]), n(p[3])]];
                c.add(d, json!({"id": pid, "label": "panel", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 2, "points": q4}), true, start)?;
            }
        }
        let (vx0, vy0, vx1, vy1) = (18.0, 18.0, pc.w() - 18.0, pc.h() - 64.0);
        let title = match mode.as_str() {
            "series" => "Capacitors in series",
            "parallel" => "Capacitors in parallel",
            "dielectric" => "Dielectric slab in a capacitor",
            _ => "Charge sharing",
        };
        c.text(d, "title", title, pc.pt(16.0, pc.h() - CARD_TITLE_DROP), C_TEXT, "left", start)?;
        let vb = vec![pc.pt(vx0, vy0), pc.pt(vx1, vy0), pc.pt(vx1, vy1), pc.pt(vx0, vy1)];
        c.add(d, json!({"id": format!("{id}_view"), "label": "picture area", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 1.5, "fill": "#0b1224", "fill_opacity": 0.9, "points": vb}), false, start)?;
        let vmid = (vx0 + vx1) / 2.0;

        match mode.as_str() {
            "series" | "parallel" => {
                let ser = mode == "series";
                let nc = cs.len();
                let (xl, xr) = (vx0 + 36.0, vx1 - 36.0);
                let (yt, yb) = if ser { (vy1 - 92.0, vy0 + 72.0) } else { (vy1 - 60.0, vy0 + 80.0) };
                let ym = (yt + yb) / 2.0;
                let pos: Vec<f64> = if ser { (0..nc).map(|i| xl + (i + 1) as f64 * (xr - xl) / (nc + 1) as f64).collect() } else { let sp = (vx1 - 44.0 - xl) / nc as f64; (0..nc).map(|i| xl + (i + 1) as f64 * sp).collect() };
                let xend = if ser { xr } else { *pos.last().unwrap() };
                // the battery on the left rail
                seg(&mut c, d, &pc, "w_bt", &[(xl, yt), (xl, ym + 7.0)], C_WIRE, 3.0, start)?;
                seg(&mut c, d, &pc, "w_bb", &[(xl, ym - 7.0), (xl, yb)], C_WIRE, 3.0, start)?;
                batt_sym(&mut c, d, &pc, "batt", (xl, ym), start)?;
                c.chip(d, "v_lbl", &pc, &si(v, "V"), xl, ym - 34.0, "center", C_VAL, start)?;
                let cols = (col_of(v), col_of(-v));
                if ser {
                    // top wire with the capacitors in line, bottom wire plain
                    let mut x = xl;
                    for (i, px) in pos.iter().enumerate() {
                        seg(&mut c, d, &pc, &format!("w_t{i}"), &[(x, yt), (px - 6.0, yt)], C_WIRE, 3.0, start)?;
                        cap_sym(&mut c, d, &pc, &format!("cap{}", i + 1), (*px, yt), false, 24.0, 12.0, cols, start)?;
                        x = px + 6.0;
                    }
                    seg(&mut c, d, &pc, "w_t_end", &[(x, yt), (xend, yt), (xend, yb)], C_WIRE, 3.0, start)?;
                    seg(&mut c, d, &pc, "w_bot", &[(xl, yb), (xend, yb)], C_WIRE, 3.0, start)?;
                    for (i, px) in pos.iter().enumerate() {
                        c.chip(d, &format!("n{}", i + 1), &pc, &format!("C{}", i + 1), *px, yt + 36.0, "center", C_TEXT, start)?;
                        c.chip(d, &format!("c{}", i + 1), &pc, &si(cs[i], "F"), *px, yt - 34.0, "center", C_VAL, start)?;
                        c.chip(d, &format!("v{}", i + 1), &pc, &si(v_per[i], "V"), *px, yt - 66.0, "center", C_RES, start)?;
                    }
                } else {
                    seg(&mut c, d, &pc, "w_top", &[(xl, yt), (xend, yt)], C_WIRE, 3.0, start)?;
                    seg(&mut c, d, &pc, "w_bot", &[(xl, yb), (xend, yb)], C_WIRE, 3.0, start)?;
                    for (i, px) in pos.iter().enumerate() {
                        seg(&mut c, d, &pc, &format!("w_u{i}"), &[(*px, yt), (*px, ym + 6.0 + 6.0)], C_WIRE, 3.0, start)?;
                        seg(&mut c, d, &pc, &format!("w_d{i}"), &[(*px, ym - 12.0), (*px, yb)], C_WIRE, 3.0, start)?;
                        cap_sym(&mut c, d, &pc, &format!("cap{}", i + 1), (*px, ym), true, 24.0, 12.0, cols, start)?;
                        c.chip(d, &format!("n{}", i + 1), &pc, &format!("C{}", i + 1), *px, ym + 38.0, "center", C_TEXT, start)?;
                        c.chip(d, &format!("c{}", i + 1), &pc, &si(cs[i], "F"), *px, ym - 36.0, "center", C_VAL, start)?;
                        c.chip(d, &format!("q{}", i + 1), &pc, &si(q_per[i], "C"), *px, ym - 68.0, "center", C_RES, start)?;
                    }
                }
                c.chip(d, "ceq_lbl", &pc, &format!("C_eq = {}", si(c_eq, "F")), vmid, yb - 30.0, "center", C_VAL, start)?;
            }
            "dielectric" => {
                let (px0, px1) = (vx0 + 112.0, vx1 - 28.0);
                let ym = (vy0 + vy1) / 2.0 + 6.0;
                let gp = 76.0;
                let (yt, yb) = (ym + gp / 2.0, ym - gp / 2.0);
                let plen = px1 - px0;
                let v_fixed = fixed == "v";
                let c_a = if v >= 0.0 { C_POS } else { C_NEG };
                let c_b = if v >= 0.0 { C_NEG } else { C_POS };
                // the slab slides in from the right
                if f_in > 1e-9 {
                    let x0 = px1 - f_in * plen;
                    let pts = vec![pc.pt(x0, yb + 4.0), pc.pt(px1, yb + 4.0), pc.pt(px1, yt - 4.0), pc.pt(x0, yt - 4.0)];
                    c.add(d, json!({"id": format!("{id}_slab"), "label": "dielectric slab", "type": "polygon", "on": wid, "closed": true, "color": C_DIEL, "width": 2.5, "fill": C_DIEL, "fill_opacity": 0.3, "points": pts}), false, start)?;
                    let kt = format!("K = {}", trim(k));
                    c.chip(d, "k_lbl", &pc, &kt, px1, yb - 34.0, "right", C_DIEL, start)?;
                    let it = if f_in >= 1.0 - 1e-9 { "full".to_string() } else { format!("{}% in", trim(f_in * 100.0)) };
                    c.chip(d, "in_lbl", &pc, &it, px1, yt + 28.0, "right", C_DIEL, start)?;
                }
                seg(&mut c, d, &pc, "plate_top", &[(px0, yt), (px1, yt)], c_a, 7.0, start)?;
                seg(&mut c, d, &pc, "plate_bot", &[(px0, yb), (px1, yb)], c_b, 7.0, start)?;
                // charge marks: more when Q is larger
                let (qa, qb) = (data["q_before"].as_f64().unwrap_or(0.0).abs(), data["q_after"].as_f64().unwrap_or(0.0).abs());
                let qmax = qa.max(qb).max(1e-30);
                let nmark = ((4.0 * qb / qmax).round() as usize).clamp(1, 4);
                let marks = |ch: &str| vec![ch; nmark].join(" ");
                let (sa, sb) = if v >= 0.0 { ("+", "-") } else { ("-", "+") };
                let mid = px0 + plen * 0.22;
                c.text(d, "mk_top", &marks(sa), pc.pt(mid, yt - 24.0), c_a, "center", start)?;
                c.text(d, "mk_bot", &marks(sb), pc.pt(mid, yb + 12.0), c_b, "center", start)?;
                c.chip(d, "a_lbl", &pc, &format!("A = {} cm^2", trim(area_cm2)), px0, yt + 28.0, "left", C_TEXT, start)?;
                c.chip(d, "d_lbl", &pc, &format!("d = {} mm", trim(gap_mm)), px0, yb - 34.0, "left", C_TEXT, start)?;
                if v_fixed {
                    let xb = vx0 + 40.0;
                    seg(&mut c, d, &pc, "w_t", &[(px0, yt), (xb, yt), (xb, ym + 7.0)], C_WIRE, 3.0, start)?;
                    seg(&mut c, d, &pc, "w_b", &[(px0, yb), (xb, yb), (xb, ym - 7.0)], C_WIRE, 3.0, start)?;
                    batt_sym(&mut c, d, &pc, "batt", (xb, ym), start)?;
                    c.chip(d, "v_lbl", &pc, &si(v, "V"), xb, ym - 34.0, "center", C_VAL, start)?;
                } else {
                    c.chip(d, "v_lbl", &pc, "battery removed", vx0 + 12.0, ym + 2.0, "left", C_VAL, start)?;
                }
            }
            _ => {
                let rowh = (vy1 - vy0) / 2.0;
                let (cx1, cx2) = (vx0 + 0.27 * (vx1 - vx0), vx0 + 0.73 * (vx1 - vx0));
                let cmax = sc1.max(sc2);
                let half = |cv: f64| 18.0 + 22.0 * cv / cmax;
                for (row, after) in [false, true].iter().enumerate() {
                    let ry = vy1 - rowh * row as f64;
                    let yc = ry - 100.0;
                    let (ytw, ybw) = (yc + 34.0, yc - 34.0);
                    let (va, vb2) = if *after { (vf, vf) } else { (v, v2) };
                    let (qa, qb) = if *after { (q1f, q2f) } else { (q1, q2) };
                    let rn = if *after { "after" } else { "before" };
                    c.chip(d, &format!("hd_{rn}"), &pc, if *after { "After joining" } else { "Before" }, vx0 + 14.0, ry - 18.0, "left", C_TEXT, start)?;
                    for (k, (cx, cv, vv, qq)) in [(cx1, sc1, va, qa), (cx2, sc2, vb2, qb)].iter().enumerate() {
                        let nm = format!("{rn}{}", k + 1);
                        let h = half(*cv);
                        cap_sym(&mut c, d, &pc, &nm, (*cx, yc), true, h, 18.0, (col_of(*vv), col_of(-*vv)), start)?;
                        seg(&mut c, d, &pc, &format!("{nm}_wu"), &[(*cx, ytw), (*cx, yc + 9.0 + 0.0)], C_WIRE, 3.0, start)?;
                        seg(&mut c, d, &pc, &format!("{nm}_wd"), &[(*cx, yc - 9.0), (*cx, ybw)], C_WIRE, 3.0, start)?;
                        c.chip(d, &format!("{nm}_c"), &pc, &format!("C{} = {}", k + 1, si(*cv, "F")), *cx, ry - 50.0, "center", C_VAL, start)?;
                        c.chip(d, &format!("{nm}_q"), &pc, &format!("{}, {}", si(*vv, "V"), si(*qq, "C")), *cx, yc - 56.0, "center", C_RES, start)?;
                    }
                    // top wire with the switch, bottom wire straight
                    let (sl, sr) = (vmid - 18.0, vmid + 18.0);
                    seg(&mut c, d, &pc, &format!("{rn}_wt1"), &[(cx1, ytw), (sl, ytw)], C_WIRE, 3.0, start)?;
                    seg(&mut c, d, &pc, &format!("{rn}_wt2"), &[(sr, ytw), (cx2, ytw)], C_WIRE, 3.0, start)?;
                    if *after {
                        seg(&mut c, d, &pc, &format!("{rn}_sw"), &[(sl, ytw), (sr, ytw)], C_VAL, 4.0, start)?;
                    } else {
                        seg(&mut c, d, &pc, &format!("{rn}_sw"), &[(sl, ytw), (sr - 2.0, ytw + 20.0)], C_VAL, 4.0, start)?;
                    }
                    seg(&mut c, d, &pc, &format!("{rn}_wb"), &[(cx1, ybw), (cx2, ybw)], C_WIRE, 3.0, start)?;
                }
            }
        }

        // ---- readouts
        c.text(d, "rd_title", "Readouts", rd.pt(16.0, rd.h() - CARD_TITLE_DROP), C_MUTED, "left", start)?;
        for (i, (t, colr)) in lines.iter().enumerate() {
            c.text(d, &format!("rd{}", i + 1), t, rd.pt(16.0, rd.h() - 84.0 - 38.0 * i as f64), colr, "left", start)?;
        }
        let _ = CW;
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
    let summary = match mode.as_str() {
        "series" | "parallel" => format!("capacitor `{id}` ({mode}): C_eq = {}, Q = {}, U = {}", si(c_eq, "F"), si(data["q_total"].as_f64().unwrap_or(0.0), "C"), si(data["u"].as_f64().unwrap_or(0.0), "J")),
        "dielectric" => format!("capacitor `{id}` (dielectric): C0 = {}, C = {}", si(c0, "F"), si(c_d, "F")),
        _ => format!("capacitor `{id}` (sharing): V = {}, energy lost = {}", si(vf, "V"), si(u0 - u1, "J")),
    };
    Ok(Outcome::new(summary).created(created).data(data))
}
