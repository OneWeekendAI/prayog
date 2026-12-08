//! Physics toolset: `phys_uncertainty`. Heisenberg: a Gaussian wave packet of position spread Dx has momentum spread
//! Dp = hbar / (2 Dx) (minimum uncertainty, Dx Dp = hbar / 2) or more (a phase-curved packet, Dx Dp = factor x hbar / 2).
//! The maths lives in `crate::physics::uncertainty`. Two cards: the picture (|psi(x)|^2 beside |phi(p)|^2) and the readouts.
use super::build::n;
use super::physics::*;
use super::physics_gauss::{fin, Card, Ctx};
use super::physics_look::{CARD_TITLE_DROP, auto_look, hide_world_scale, is_25d, put_plate_rect};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::debroglie as db;
use crate::physics::uncertainty as un;
use crate::registry::ToolDef;
use crate::session::Session;
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

const C_ONE: &str = "#4fc3f7";
const C_TWO: &str = "#ffb74d";
const C_VAL: &str = "#ffd166";
const C_RES: &str = "#ba68c8";
const C_AX: &str = "#90a4ae";

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_uncertainty", "physics", 2, "Heisenberg uncertainty with a Gaussian wave packet. Give the position spread `dx` (the standard deviation of |psi(x)|^2; in `unit` `angstrom` (default) or `nm`; default 1 angstrom) of a `particle` (`electron` (default), `proton`, `neutron` or `alpha`). The picture shows |psi(x)|^2 with Dx marked beside |phi(p)|^2 with Dp marked (narrow in x is broad in p), and the readouts give Dx, Dp = hbar / (2 Dx), Dx Dp, hbar / 2, the state and the velocity spread Dv = Dp / m (electron with Dx = 1 A: Dp = 5.27e-25 kg m/s, Dv = 5.8e5 m/s). The default packet is the minimum-uncertainty one: Dx Dp = hbar / 2 exactly. `factor` (>= 1, default 1) makes it a phase-curved (chirped) packet with Dx Dp = factor x hbar / 2, to show that the product is only ever >= hbar / 2 (Dp = factor hbar / (2 Dx)). An optional second packet `dx2` (same unit, within a factor 10 of `dx`, same `factor`) is drawn dashed on the same axes to show the trade-off (halve Dx and Dp doubles; Dx Dp stays the same). Non-relativistic: refuses a velocity spread above 0.3 c (a Dx too small). Static picture (hold `hold` seconds) with no world axes; 2.5D card look by default, `style: \"flat\"` opts out. Refuses a non-positive or non-finite value, `factor` below 1, an unknown particle or unit and a `dx2` more than 10 times above or below `dx`. Returns dx_m, dp_kg_m_s, product_j_s, hbar_over_2, product_over_hbar_half, state (minimum or chirped), dv_m_s, mass_kg and, with `dx2`, dx2_m, dp2_kg_m_s, product2_j_s.", UncertaintyArgs, r#"{"id":"un","particle":"electron","dx":1,"unit":"angstrom"}"#, phys_uncertainty)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UncertaintyArgs {
    /// Id prefix (default `un`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `electron` (default), `proton`, `neutron` or `alpha`.
    pub particle: Option<String>,
    /// Position spread Dx (standard deviation of |psi|^2) in `unit` (default 1).
    pub dx: Option<f64>,
    /// `angstrom` (default) or `nm`.
    pub unit: Option<String>,
    /// Product factor Dx Dp / (hbar / 2), at least 1 (default 1 = minimum uncertainty).
    pub factor: Option<f64>,
    /// A second packet's Dx in the same unit, drawn dashed.
    pub dx2: Option<f64>,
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

fn sig(x: f64, k: i32) -> String {
    if x == 0.0 {
        return "0".into();
    }
    let dec = ((k - 1) as f64 - x.abs().log10().floor()).clamp(0.0, 6.0) as usize;
    let s = format!("{x:.dec$}");
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
}
fn sig3(x: f64) -> String {
    sig(x, 3)
}
fn sci(x: f64) -> String {
    if (0.01..1e4).contains(&x.abs()) { sig3(x) } else { format!("{:.2e}", x) }
}
/// A length with a unit the physics lint knows (fm, A, nm, or metres).
fn len(m: f64) -> String {
    if m < 1e-15 || m >= 1e-6 {
        format!("{} m", sci(m))
    } else if m < 1e-12 {
        format!("{} fm", sig3(m * 1e15))
    } else if m < 1e-9 {
        format!("{} A", sig3(m * 1e10))
    } else {
        format!("{} nm", sig3(m * 1e9))
    }
}
fn tick_label(d: &mut crate::session::Doc, id: &str) {
    if let Some(o) = d.objects_mut().iter_mut().find(|o| o["id"] == id) {
        o["label"] = json!("tick label");
    }
}
fn pos(v: f64, what: &str) -> Result<f64> {
    fin(v, what)?;
    if v <= 0.0 {
        return Err(ToolError(format!("{what} must be positive, got {}", sci(v))));
    }
    Ok(v)
}

type P = (f64, f64);
#[allow(clippy::too_many_arguments)]
fn seg(c: &mut Ctx, d: &mut crate::session::Doc, pc: &Card, name: &str, pts: &[P], color: &str, w: f64, dash: bool, t: f64) -> Result<()> {
    c.line(d, name, "line", pts.iter().map(|p| pc.pt(p.0, p.1)).collect(), color, w, dash, None, t)?;
    Ok(())
}

struct Packet {
    dx: f64,
    dp: f64,
}

fn phys_uncertainty(s: &mut Session, a: UncertaintyArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "un".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let hold = fin(a.hold.unwrap_or(3.0), "hold")?;
    if hold <= 0.0 {
        return Err(ToolError("hold must be positive".into()));
    }
    let pname = a.particle.clone().unwrap_or_else(|| "electron".into()).to_lowercase();
    let (m, _q) = db::particle(&pname).ok_or_else(|| ToolError(format!("unknown particle `{pname}` (`electron`, `proton`, `neutron` or `alpha`)")))?;
    let unit = a.unit.clone().unwrap_or_else(|| "angstrom".into()).to_lowercase();
    let per_unit = match unit.as_str() {
        "angstrom" | "a" => 1e-10,
        "nm" => 1e-9,
        _ => return Err(ToolError(format!("unknown unit `{unit}` (`angstrom` or `nm`)"))),
    };
    let dx_in = pos(a.dx.unwrap_or(1.0), "dx")?;
    let factor = fin(a.factor.unwrap_or(1.0), "factor")?;
    if factor < 1.0 {
        return Err(ToolError(format!("factor must be at least 1 (Dx Dp is never below hbar / 2), got {}", sci(factor))));
    }
    let b = un::curvature_for_factor(factor);
    let dx1 = dx_in * per_unit;
    let mk = |dx: f64| Packet { dx, dp: un::sigma_p(dx, b) };
    let p1 = mk(dx1);
    let p2 = match a.dx2 {
        Some(v) => {
            let v = pos(v, "dx2")?;
            let r = v / dx_in;
            if !(0.1..=10.0).contains(&r) {
                return Err(ToolError(format!("dx2 must be within a factor 10 of dx (got a ratio of {})", sci(r))));
            }
            Some(mk(v * per_unit))
        }
        None => None,
    };
    for p in std::iter::once(&p1).chain(p2.iter()) {
        let dv = p.dp / m;
        if dv > 0.3 * db::C {
            return Err(ToolError(format!("Dx {} gives a velocity spread {} m/s, above 0.3 c: the non-relativistic p = m v no longer holds (use a larger dx)", len(p.dx), sci(dv))));
        }
    }
    let half = db::HBAR / 2.0;
    let state = if factor == 1.0 { "minimum" } else { "chirped" };
    let prod = p1.dx * p1.dp;
    let dv1 = p1.dp / m;
    let mut data = json!({"mode": "packet", "particle": pname, "mass_kg": m, "dx_m": p1.dx, "dp_kg_m_s": p1.dp, "product_j_s": prod, "hbar_over_2": half,
        "product_over_hbar_half": prod / half, "factor": factor, "state": state, "dv_m_s": dv1, "hbar_j_s": db::HBAR});
    if let Some(p) = &p2 {
        data["dx2_m"] = json!(p.dx);
        data["dp2_kg_m_s"] = json!(p.dp);
        data["product2_j_s"] = json!(p.dx * p.dp);
        data["dv2_m_s"] = json!(p.dp / m);
    }
    let (verdict, verdict2) = if factor == 1.0 { ("minimum uncertainty".to_string(), "Dx Dp = hbar / 2".to_string()) } else { ("chirped packet".to_string(), format!("Dx Dp = {} x hbar / 2", sig3(factor))) };
    let mut lines: Vec<(String, &str, bool)> = vec![
        (format!("{pname}: {} kg", sci(m)), C_TEXT, false),
        (format!("Dx = {}", len(p1.dx)), C_ONE, false),
        ("Dp = hbar / (2 Dx)".to_string(), C_TEXT, true),
        (format!("Dp = {} kg m/s", sci(p1.dp)), C_RES, false),
        (format!("Dx Dp = {} J s", sci(prod)), C_VAL, false),
        (format!("hbar / 2 = {} J s", sci(half)), C_TEXT, true),
        (verdict, C_VAL, false),
        (verdict2, C_VAL, true),
        (format!("Dv = Dp / m = {} m/s", sci(dv1)), C_TEXT, false),
    ];
    if let Some(p) = &p2 {
        lines.push((format!("dashed: Dx = {}", len(p.dx)), C_TWO, false));
        lines.push((format!("Dp = {} kg m/s", sci(p.dp)), C_TWO, false));
    }
    if factor != 1.0 {
        lines[2].0 = "Dp = factor hbar / (2 Dx)".to_string();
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
        if rh * w.sy < 430.0 || rw * w.sx < 780.0 {
            return Err(ToolError(format!("the drawing area ({} by {} px) is too small for the two panels and readouts (needs at least 780 by 430 px): enlarge `rect` or `size`", (rw * w.sx).round(), (rh * w.sy).round())));
        }
        hide_world_scale(d, &wid);
        let gx = 14.0 / w.sx;
        let split = rc[0] + 0.63 * rw;
        let mkc = |r: [f64; 4]| Card { r, sx: w.sx, sy: w.sy };
        let pc = mkc([rc[0], rc[1], split - gx / 2.0, rc[3]]);
        let rd = mkc([split + gx / 2.0, rc[1], rc[2], rc[3]]);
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
        c.text(d, "title", "Heisenberg: narrow in x, broad in p", pc.pt(16.0, pc.h() - CARD_TITLE_DROP), C_TEXT, "left", start)?;
        let (vx0, vy0, vx1, vy1) = (18.0, 18.0, pc.w() - 18.0, pc.h() - 64.0);
        let mid = (vx0 + vx1) / 2.0;
        // two panels side by side: position on the left, momentum on the right
        let panels = [(vx0, mid - 5.0, "x", "|psi(x)|^2", false), (mid + 5.0, vx1, "p", "|phi(p)|^2", true)];
        let ybase = vy0 + 80.0;
        let ytop = vy1 - 56.0;
        let hh = ytop - ybase;
        let smin_x = p2.as_ref().map_or(p1.dx, |p| p.dx.min(p1.dx));
        let smin_p = p2.as_ref().map_or(p1.dp, |p| p.dp.min(p1.dp));
        for (px0, px1, axis, ttl, is_p) in panels.iter() {
            let nm = if *is_p { "p" } else { "x" };
            let vb = vec![pc.pt(*px0, vy0), pc.pt(*px1, vy0), pc.pt(*px1, vy1), pc.pt(*px0, vy1)];
            c.add(d, json!({"id": format!("{id}_{nm}_view"), "label": "picture area", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 1.5, "fill": "#0b1224", "fill_opacity": 0.9, "points": vb}), false, start)?;
            let cx = (px0 + px1) / 2.0;
            let spreads: Vec<f64> = std::iter::once(if *is_p { p1.dp } else { p1.dx }).chain(p2.iter().map(|p| if *is_p { p.dp } else { p.dx })).collect();
            let smax = spreads.iter().cloned().fold(0.0, f64::max);
            let smin = if *is_p { smin_p } else { smin_x };
            let range = 3.4 * smax;
            let ppu = ((px1 - px0) / 2.0 - 14.0) / range;
            c.chip(d, &format!("{nm}_ttl"), &pc, ttl, px0 + 10.0, vy1 - 22.0, "left", C_TEXT, start)?;
            seg(&mut c, d, &pc, &format!("{nm}_axis"), &[(px0 + 8.0, ybase), (px1 - 8.0, ybase)], C_AX, 2.0, false, start)?;
            seg(&mut c, d, &pc, &format!("{nm}_zero"), &[(cx, ybase - 6.0), (cx, ytop + 6.0)], C_AX, 1.5, true, start)?;
            c.chip(d, &format!("{nm}_axl"), &pc, axis, px1 - 22.0, ybase + 20.0, "center", C_AX, start)?;
            for (k, sgm) in spreads.iter().enumerate() {
                let col = if k == 0 { C_ONE } else { C_TWO };
                let h = hh * smin / sgm;
                let npt = 120usize;
                let pts: Vec<P> = (0..=npt).map(|i| {
                    let u = -range + 2.0 * range * i as f64 / npt as f64;
                    (cx + u * ppu, ybase + h * (-u * u / (2.0 * sgm * sgm)).exp())
                }).collect();
                let name = format!("{nm}_c{k}");
                if k == 0 {
                    // closed, softly filled curve down to the axis
                    let mut poly = pts.clone();
                    poly.push((cx + range * ppu, ybase));
                    poly.push((cx - range * ppu, ybase));
                    c.line(d, &name, "curve", poly.iter().map(|q| pc.pt(q.0, q.1)).collect(), col, 3.5, false, Some(col), start)?;
                } else {
                    seg(&mut c, d, &pc, &name, &pts, col, 3.5, true, start)?;
                }
                // the spread: two arrows from the centre to +-sigma at the height exp(-1/2) of the peak
                let (sp, hy) = (sgm * ppu, ybase + h * (-0.5f64).exp());
                c.arrow(d, &format!("{nm}_r{k}"), &pc, (cx, hy), (cx + sp, hy), col, start)?;
                c.arrow(d, &format!("{nm}_l{k}"), &pc, (cx, hy), (cx - sp, hy), col, start)?;
                seg(&mut c, d, &pc, &format!("{nm}_dl{k}"), &[(cx - sp, hy), (cx - sp, ybase - 10.0)], col, 1.5, true, start)?;
                seg(&mut c, d, &pc, &format!("{nm}_dr{k}"), &[(cx + sp, hy), (cx + sp, ybase - 10.0)], col, 1.5, true, start)?;
                let text = if *is_p { if p2.is_some() { format!("Dp{}", k + 1) } else { "Dp".to_string() } } else { if p2.is_some() { format!("Dx{} = {}", k + 1, len(if k == 0 { p1.dx } else { p2.as_ref().unwrap().dx })) } else { format!("Dx = {}", len(p1.dx)) } };
                // one chip per packet below the axis: the first left of the centre, the second right of it
                let (x, al) = (cx, "center");
                let yy = ybase - 30.0 - 30.0 * k as f64;
                c.chip(d, &format!("{nm}_lbl{k}"), &pc, &text, x, yy, al, col, start)?;
            }
        }
        // ---- readouts
        c.text(d, "rd_title", "Readouts", rd.pt(16.0, rd.h() - CARD_TITLE_DROP), C_MUTED, "left", start)?;
        for (i, (t, colr, tick)) in lines.iter().enumerate() {
            c.text(d, &format!("rd{}", i + 1), t, rd.pt(16.0, rd.h() - 84.0 - 38.0 * i as f64), colr, "left", start)?;
            if *tick {
                tick_label(d, &format!("{id}_rd{}", i + 1));
            }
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
    let summary = format!("uncertainty `{id}` ({pname}): Dx = {}, Dp = {} kg m/s, Dx Dp = {} x hbar / 2", len(p1.dx), sci(p1.dp), sig3(prod / half));
    Ok(Outcome::new(summary).created(created).data(data))
}
