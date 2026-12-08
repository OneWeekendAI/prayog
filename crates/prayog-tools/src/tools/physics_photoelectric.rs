//! Physics toolset: `phys_photoelectric`. The photoelectric effect: photon energy `hf`, the maximum kinetic energy
//! `KE = hf - phi`, the stopping potential `V0 = KE / e` and the threshold frequency `f0 = phi / h` (`ke`: the picture of a
//! metal plate, photons in and an ejected electron), the `KE_max` against `f` line of slope `h` (`graph`) and the
//! photocurrent against the applied voltage for two intensities (`iv`). The maths lives in `crate::physics::photoelectric`.
//! Two cards: the picture (no world axes) and the readouts.
use super::build::n;
use super::physics::*;
use super::physics_gauss::{fin, trim, Card, Ctx};
use super::physics_look::{CARD_TITLE_DROP, auto_look, hide_world_scale, is_25d, put_plate_rect};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::photoelectric as pe;
use crate::registry::ToolDef;
use crate::session::Session;
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

const C_METAL: &str = "#90a4ae";
const C_ELEC: &str = "#4fc3f7";
const C_VAL: &str = "#ffd166";
const C_RES: &str = "#ba68c8";
const C_AX: &str = "#9fb0c8";
const C_LINE2: &str = "#ff8a65";

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_photoelectric", "physics", 2, "The photoelectric effect. `mode`: `ke` (default: light of `wavelength_nm` (default 400) or frequency `f_hz` hits a metal of work function `phi_ev` (default 2.3, sodium) or a named `metal` (cs, k, na, ca, zn, cu, pt); the picture shows the plate, the photons in and the ejected electron with a KE arrow; readouts: photon energy hf, KE_max = hf - phi, stopping potential V0 = KE_max / e, threshold f0 = phi / h and lambda0; below threshold it reads `no emission` (a readout, not an error)), `graph` (KE_max against f: a straight line of slope h (shown as h/e = 4.136e-15 V s) with the intercept f0 on the f axis and -phi on the KE axis, the chosen f marked; a second metal `metal2` or `phi2_ev` is drawn parallel, same slope) or `iv` (photocurrent against the applied voltage for two intensities, `intensity` = the second one in units of the first, default 2: the saturation current is proportional to intensity and both curves stop at the same -V0; the curve shape between is schematic). h = 6.62607015e-34 J s, e = 1.602176634e-19 C, hc = 1239.84198 eV nm. Static picture (hold `hold` seconds) with no world axes; 2.5D card look by default, `style: \"flat\"` opts out. Refuses a non-positive wavelength, frequency or work function, both `wavelength_nm` and `f_hz`, and an unknown metal. Returns photon_ev, phi_ev, ke_max_ev, ke_max_j, stopping_v, f0_hz, lambda0_nm, emits and slope_v_s (SI and eV).", PeArgs, r#"{"id":"pe","mode":"ke","wavelength_nm":400,"phi_ev":2.3}"#, phys_photoelectric)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PeArgs {
    /// Id prefix (default `pe`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `ke` (default), `graph` or `iv`.
    pub mode: Option<String>,
    /// Wavelength of the light in nm (10 to 100000; default 400 when `f_hz` is not given).
    pub wavelength_nm: Option<f64>,
    /// Frequency of the light in Hz (instead of `wavelength_nm`).
    pub f_hz: Option<f64>,
    /// Work function in eV (0.1 to 20; default 2.3, sodium, unless `metal` is given).
    pub phi_ev: Option<f64>,
    /// Metal by name: cs, k, na, ca, zn, cu or pt (instead of `phi_ev`).
    pub metal: Option<String>,
    /// Second metal for `graph` (same names).
    pub metal2: Option<String>,
    /// Second work function in eV for `graph` (a second parallel line).
    pub phi2_ev: Option<f64>,
    /// `iv`: the second intensity in units of the first (0.1 to 10; default 2).
    pub intensity: Option<f64>,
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
fn ev(x: f64) -> String {
    format!("{} eV", sig3(x))
}
fn volt(x: f64) -> String {
    format!("{} V", sig3(x))
}
/// Frequency as `7.49e14 Hz`.
fn hz(f: f64) -> String {
    let e = f.abs().log10().floor();
    format!("{}e{} Hz", sig3(f / 10f64.powf(e)), e as i32)
}
/// Tick frequency as `4e14 Hz`.
fn hz_tick(f: f64) -> String {
    trim(f / 1e14)
}
/// Mark a text as an axis tick label (its unit is in the axis title, so the unit lint skips it).
fn tick_label(d: &mut crate::session::Doc, id: &str) {
    if let Some(o) = d.objects_mut().iter_mut().find(|o| o["id"] == id) {
        o["label"] = json!("tick label");
    }
}
/// Rough colour of light of wavelength `nm`.
fn light_color(nm: f64) -> &'static str {
    match nm {
        x if x < 380.0 => "#b388ff",
        x if x < 440.0 => "#7c4dff",
        x if x < 490.0 => "#42a5f5",
        x if x < 570.0 => "#66bb6a",
        x if x < 590.0 => "#ffee58",
        x if x < 640.0 => "#ffa726",
        x if x < 780.0 => "#ef5350",
        _ => "#ff8a80",
    }
}
fn metal_name(key: &str) -> String {
    match key {
        "cs" | "cesium" | "caesium" => "Cs",
        "k" | "potassium" => "K",
        "na" | "sodium" => "Na",
        "ca" | "calcium" => "Ca",
        "zn" | "zinc" => "Zn",
        "cu" | "copper" => "Cu",
        "pt" | "platinum" => "Pt",
        _ => "metal",
    }
    .into()
}
/// `(phi, name)` from a metal name and/or a value; `default_metal` is used when neither is given.
fn resolve_phi(metal: &Option<String>, phi: Option<f64>, default_metal: Option<&str>, what: &str) -> Result<Option<(f64, String)>> {
    if let Some(p) = phi {
        fin(p, what)?;
        if !(0.1..=20.0).contains(&p) {
            return Err(ToolError(format!("{what} must be between 0.1 and 20 eV")));
        }
        return Ok(Some((p, "".into())));
    }
    let key = metal.as_ref().map(|m| m.to_lowercase()).or_else(|| default_metal.map(String::from));
    match key {
        None => Ok(None),
        Some(k) => match pe::work_function(&k) {
            Some(p) => Ok(Some((p, metal_name(&k)))),
            None => Err(ToolError(format!("unknown metal `{k}` (cs, k, na, ca, zn, cu or pt, or give phi_ev)"))),
        },
    }
}

type P = (f64, f64);
#[allow(clippy::too_many_arguments)]
fn seg(c: &mut Ctx, d: &mut crate::session::Doc, pc: &Card, name: &str, pts: &[P], color: &str, w: f64, dash: bool, t: f64) -> Result<()> {
    c.line(d, name, "line", pts.iter().map(|p| pc.pt(p.0, p.1)).collect(), color, w, dash, None, t)?;
    Ok(())
}
/// A filled disc (polygon) of radius `r` px.
#[allow(clippy::too_many_arguments)]
fn disc(c: &mut Ctx, d: &mut crate::session::Doc, pc: &Card, name: &str, at: P, r: f64, color: &str, t: f64) -> Result<()> {
    let pts: Vec<[String; 2]> = (0..24).map(|i| { let a = i as f64 * std::f64::consts::TAU / 24.0; pc.pt(at.0 + r * a.cos(), at.1 + r * a.sin()) }).collect();
    let v = json!({"id": format!("{}_{name}", c.id), "label": "marker", "type": "polygon", "on": c.wid, "closed": true, "color": color, "width": 1.5, "fill": color, "fill_opacity": 0.95, "points": pts});
    c.add(d, v, false, t)?;
    Ok(())
}
/// A photon: a wavy line from `a` to `b` with an arrowhead at `b`.
#[allow(clippy::too_many_arguments)]
fn photon(c: &mut Ctx, d: &mut crate::session::Doc, pc: &Card, name: &str, a: P, b: P, color: &str, t: f64) -> Result<()> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l = dx.hypot(dy);
    let (ux, uy) = (dx / l, dy / l);
    let body = l - 12.0;
    let pts: Vec<P> = (0..=60).map(|i| { let s = i as f64 / 60.0; let w = 6.0 * (s * body / 22.0 * std::f64::consts::TAU).sin(); (a.0 + ux * s * body - uy * w, a.1 + uy * s * body + ux * w) }).collect();
    seg(c, d, pc, name, &pts, color, 3.0, false, t)?;
    let base = (b.0 - 14.0 * ux, b.1 - 14.0 * uy);
    let hp = vec![pc.pt(b.0, b.1), pc.pt(base.0 - 6.0 * uy, base.1 + 6.0 * ux), pc.pt(base.0 + 6.0 * uy, base.1 - 6.0 * ux)];
    let v = json!({"id": format!("{}_{name}_head", c.id), "label": "photon head", "type": "polygon", "on": c.wid, "closed": true, "color": color, "width": 1, "fill": color, "fill_opacity": 1.0, "points": hp});
    c.add(d, v, false, t)?;
    Ok(())
}

fn phys_photoelectric(s: &mut Session, a: PeArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "pe".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let hold = fin(a.hold.unwrap_or(3.0), "hold")?;
    if hold <= 0.0 {
        return Err(ToolError("hold must be positive".into()));
    }
    let mode = a.mode.clone().unwrap_or_else(|| "ke".into()).to_lowercase();
    if !["ke", "graph", "iv"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (`ke`, `graph` or `iv`)")));
    }
    // ---- the light
    if a.wavelength_nm.is_some() && a.f_hz.is_some() {
        return Err(ToolError("give `wavelength_nm` or `f_hz`, not both".into()));
    }
    let (lam, f) = match (a.wavelength_nm, a.f_hz) {
        (_, Some(f)) => {
            fin(f, "f_hz")?;
            if !(1e12..=1e18).contains(&f) {
                return Err(ToolError("f_hz must be positive, between 1e12 and 1e18 Hz".into()));
            }
            (pe::wavelength_of_freq(f), f)
        }
        (w, None) => {
            let w = fin(w.unwrap_or(400.0), "wavelength_nm")?;
            if !(1.0..=1e5).contains(&w) {
                return Err(ToolError("wavelength_nm must be positive, between 1 and 100000 nm".into()));
            }
            (w, pe::freq_of_wavelength(w))
        }
    };
    let (phi, mname) = resolve_phi(&a.metal, a.phi_ev, Some("na"), "phi_ev")?.unwrap_or((2.3, "Na".into()));
    let phi2 = if mode == "graph" { resolve_phi(&a.metal2, a.phi2_ev, None, "phi2_ev")? } else { None };
    let ratio = fin(a.intensity.unwrap_or(2.0), "intensity")?;
    if !(0.1..=10.0).contains(&ratio) {
        return Err(ToolError("intensity must be between 0.1 and 10".into()));
    }

    // ---- the numbers
    let e_ph = if a.f_hz.is_some() { pe::photon_ev(f) } else { pe::photon_ev_nm(lam) };
    let ke = pe::ke_max_ev(e_ph, phi);
    let ke_ev = ke.unwrap_or(0.0);
    let v0 = pe::stopping_v(ke_ev);
    let f0 = pe::threshold_hz(phi);
    let lam0 = pe::threshold_nm(phi);
    let slope = pe::slope_v_s();
    let label = if mname.is_empty() { format!("phi = {}", ev(phi)) } else { format!("{mname}, phi = {}", ev(phi)) };
    let mut data = json!({"mode": mode, "wavelength_nm": lam, "f_hz": f, "photon_ev": e_ph, "phi_ev": phi, "ke_max_ev": ke_ev, "ke_max_j": ke_ev * pe::E,
        "stopping_v": v0, "f0_hz": f0, "lambda0_nm": lam0, "emits": ke.is_some(), "slope_v_s": slope, "h": pe::H, "e": pe::E});
    let mut lines: Vec<(String, String)> = vec![];
    let eq = |t: &str, c: &str| (t.to_string(), c.to_string());
    match mode.as_str() {
        "ke" => {
            lines.push(eq(&format!("lambda = {} nm", sig3(lam)), C_TEXT));
            lines.push(eq(&format!("f = {}", hz(f)), C_TEXT));
            lines.push(eq(&format!("hf = {}", ev(e_ph)), C_VAL));
            lines.push(eq(&format!("phi = {}", ev(phi)), C_TEXT));
            if ke.is_some() {
                lines.push(eq("KE_max = hf - phi", C_VAL));
                lines.push(eq(&format!("       = {}", ev(ke_ev)), C_VAL));
                lines.push(eq(&format!("V0 = KE_max/e = {}", volt(v0)), C_RES));
            } else {
                lines.push(eq("hf < phi: no emission", C_VAL));
                lines.push(eq("KE_max = 0 eV", C_RES));
                lines.push(eq("V0 = 0 V", C_RES));
            }
            lines.push(eq(&format!("f0 = phi/h = {}", hz(f0)), C_TEXT));
            lines.push(eq(&format!("lambda0 = {} nm", sig3(lam0)), C_TEXT));
        }
        "graph" => {
            lines.push(eq("KE_max = h f - phi", C_TEXT));
            lines.push(eq("slope = h/e", C_VAL));
            lines.push(eq(&format!("      = {:.3e} V s", slope), C_VAL));
            lines.push(eq("(same for every metal)", C_MUTED));
            lines.push(eq("intercept = -phi", C_TEXT));
            lines.push(eq(&format!("          = -{}", ev(phi)), C_TEXT));
            lines.push(eq(&format!("f0 = phi/h = {}", hz(f0)), C_RES));
            lines.push(eq(&format!("f = {}:", hz(f)), C_ELEC));
            if ke.is_some() {
                lines.push(eq(&format!("KE_max = {}", ev(ke_ev)), C_ELEC));
            } else {
                lines.push(eq("no emission", C_ELEC));
            }
            if let Some((p2, n2)) = &phi2 {
                let nm = if n2.is_empty() { "metal B".to_string() } else { n2.clone() };
                lines.push(eq(&format!("{nm} f0 = {}", hz(pe::threshold_hz(*p2))), C_LINE2));
                data["phi2_ev"] = json!(p2);
                data["f0_2_hz"] = json!(pe::threshold_hz(*p2));
            }
            data["slope_ev_per_hz"] = json!(pe::H / pe::E);
            data["intercept_ev"] = json!(-phi);
        }
        _ => {
            lines.push(eq(&format!("hf = {}", ev(e_ph)), C_TEXT));
            lines.push(eq(&format!("phi = {}", ev(phi)), C_TEXT));
            if ke.is_some() {
                lines.push(eq(&format!("V0 = KE_max/e = {}", volt(v0)), C_VAL));
                lines.push(eq("same V0 at any intensity", C_TEXT));
            } else {
                lines.push(eq("hf < phi: no emission", C_VAL));
                lines.push(eq("no current at any intensity", C_TEXT));
            }
            lines.push(eq("I_sat grows with intensity:", C_RES));
            lines.push(eq(&format!("{}x light, {}x I_sat", sig3(ratio), sig3(ratio)), C_RES));
            lines.push(eq("(more photons, same hf)", C_MUTED));
            data["intensity_ratio"] = json!(ratio);
            data["isat_ratio"] = json!(ratio);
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
            "ke" => "Photoelectric effect: KE = hf - phi",
            "graph" => "KE_max against frequency",
            _ => "Photocurrent against applied voltage",
        };
        c.text(d, "title", title, pc.pt(16.0, pc.h() - CARD_TITLE_DROP), C_TEXT, "left", start)?;
        let vb = vec![pc.pt(vx0, vy0), pc.pt(vx1, vy0), pc.pt(vx1, vy1), pc.pt(vx0, vy1)];
        c.add(d, json!({"id": format!("{id}_view"), "label": "picture area", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 1.5, "fill": "#0b1224", "fill_opacity": 0.9, "points": vb}), false, start)?;
        let vw = vx1 - vx0;

        match mode.as_str() {
            "ke" => {
                // the metal plate along the bottom
                let ys = vy0 + 96.0;
                let (xa, xb) = (vx0 + 24.0, vx1 - 24.0);
                let slab = vec![pc.pt(xa, vy0 + 28.0), pc.pt(xb, vy0 + 28.0), pc.pt(xb, ys), pc.pt(xa, ys)];
                c.add(d, json!({"id": format!("{id}_metal"), "label": "metal plate", "type": "polygon", "on": wid, "closed": true, "color": C_METAL, "width": 3, "fill": C_METAL, "fill_opacity": 0.35, "points": slab}), false, start)?;
                c.chip(d, "metal_lbl", &pc, &label, (xa + xb) / 2.0, (vy0 + 28.0 + ys) / 2.0, "center", C_TEXT, start)?;
                // photons: three parallel, the middle one ejects the electron
                let p = (vx0 + 0.50 * vw, ys);
                let ang = 50f64.to_radians();
                let u = (ang.cos(), -ang.sin());
                let lp = (0.5 * (vy1 - ys)).min(190.0) / ang.sin();
                let pcol = light_color(lam);
                for (k, dx) in [-60.0, 0.0, 60.0].iter().enumerate() {
                    let tip = (p.0 + dx, p.1);
                    photon(&mut c, d, &pc, &format!("ph{}", k + 1), (tip.0 - lp * u.0, tip.1 - lp * u.1), tip, pcol, start)?;
                }
                let s0 = (p.0 - lp * u.0, p.1 - lp * u.1);
                c.chip(d, "ph_lbl", &pc, &format!("photon hf = {}", ev(e_ph)), (s0.0 - 20.0).max(vx0 + 12.0), s0.1 + 26.0, "left", pcol, start)?;
                c.chip(d, "lam_lbl", &pc, &format!("{} nm", sig3(lam)), (s0.0 - 20.0).max(vx0 + 12.0), s0.1 + 62.0, "left", pcol, start)?;
                if ke.is_some() {
                    let ea = 38f64.to_radians();
                    let dir = (ea.cos(), ea.sin());
                    let dist = 90.0;
                    let ec = (p.0 + dist * dir.0, p.1 + dist * dir.1);
                    seg(&mut c, d, &pc, "path", &[p, (ec.0 - 14.0 * dir.0, ec.1 - 14.0 * dir.1)], C_ELEC, 2.0, true, start)?;
                    disc(&mut c, d, &pc, "electron", ec, 11.0, C_ELEC, start)?;
                    c.chip(d, "e_lbl", &pc, "e-", ec.0 + 6.0, ec.1 - 26.0, "center", C_ELEC, start)?;
                    let alen = 34.0 + (ke_ev / 4.0).min(1.0) * 36.0;
                    let from = (ec.0 + 16.0 * dir.0, ec.1 + 16.0 * dir.1);
                    let to = (from.0 + alen * dir.0, from.1 + alen * dir.1);
                    c.arrow(d, "ke_arrow", &pc, from, to, C_VAL, start)?;
                    c.chip(d, "ke_lbl", &pc, &format!("KE = {}", ev(ke_ev)), (to.0 + 6.0).min(vx1 - 160.0), to.1 + 20.0, "left", C_VAL, start)?;
                } else {
                    c.chip(d, "none_lbl", &pc, "no emission", p.0 + 40.0, ys + 50.0, "left", C_VAL, start)?;
                }
            }
            "graph" => {
                let (gx0, gx1) = (vx0 + 78.0, vx1 - 26.0);
                let mut phis = vec![(phi, if mname.is_empty() { "metal A".to_string() } else { mname.clone() }, C_VAL)];
                if let Some((p2, n2)) = &phi2 {
                    phis.push((*p2, if n2.is_empty() { "metal B".to_string() } else { n2.clone() }, C_LINE2));
                }
                let m = phis.iter().map(|x| pe::threshold_hz(x.0)).fold(f, f64::max);
                let fmax = ((1.25 * m / 4e14).ceil() * 4e14).max(8e14);
                let pmax = phis.iter().map(|x| x.0).fold(0.0, f64::max);
                let pmin = phis.iter().map(|x| x.0).fold(f64::MAX, f64::min);
                let ytop = (pe::photon_ev(fmax) - pmin).ceil().max(1.0);
                let ybot = -pmax.ceil();
                let (gy0, gy1) = (vy0 + 40.0, vy1 - 30.0);
                let fx = |x: f64| gx0 + x / fmax * (gx1 - gx0);
                let ky = |y: f64| gy0 + (y - ybot) / (ytop - ybot) * (gy1 - gy0);
                let y0 = ky(0.0);
                seg(&mut c, d, &pc, "ax_x", &[(gx0, y0), (gx1, y0)], C_AX, 2.5, false, start)?;
                seg(&mut c, d, &pc, "ax_y", &[(gx0, gy0 - 10.0), (gx0, gy1 + 6.0)], C_AX, 2.5, false, start)?;
                for i in 1..=4 {
                    let fv = fmax * i as f64 / 4.0;
                    seg(&mut c, d, &pc, &format!("tx{i}"), &[(fx(fv), y0 - 5.0), (fx(fv), y0 + 5.0)], C_AX, 2.0, false, start)?;
                    c.text(d, &format!("tx{i}_l"), &hz_tick(fv), pc.pt(fx(fv), y0 - 26.0), C_MUTED, "center", start)?;
                    tick_label(d, &format!("{id}_tx{i}_l"));
                }
                let ystep = if ytop - ybot > 8.0 { 2.0 } else { 1.0 };
                let mut yv = (ybot / ystep).ceil() * ystep;
                while yv <= ytop + 1e-9 {
                    if yv.abs() > 1e-9 {
                        seg(&mut c, d, &pc, &format!("ty{}", (yv * 10.0).round() as i64 + 1000), &[(gx0 - 5.0, ky(yv)), (gx0 + 5.0, ky(yv))], C_AX, 2.0, false, start)?;
                        c.text(d, &format!("ty{}_l", (yv * 10.0).round() as i64 + 1000), &format!("{} eV", trim(yv)), pc.pt(gx0 - 10.0, ky(yv) - 4.0), C_MUTED, "right", start)?;
                    }
                    yv += ystep;
                }
                c.text(d, "ax_x_t", "f (1e14 Hz)", pc.pt(gx1, (y0 - 94.0).max(vy0 + 16.0)), C_MUTED, "right", start)?;
                c.text(d, "ax_y_t", "KE_max", pc.pt(gx0 + 10.0, gy1 + 2.0), C_MUTED, "left", start)?;
                for (k, (p, nm, col)) in phis.iter().enumerate() {
                    let f0k = pe::threshold_hz(*p);
                    seg(&mut c, d, &pc, &format!("l{k}_dash"), &[(fx(0.0), ky(-p)), (fx(f0k), y0)], col, 3.0, true, start)?;
                    seg(&mut c, d, &pc, &format!("l{k}"), &[(fx(f0k), y0), (fx(fmax), ky(pe::line_ev(fmax, *p)))], col, 4.5, false, start)?;
                    disc(&mut c, d, &pc, &format!("f0_{k}"), (fx(f0k), y0), 6.0, col, start)?;
                    let xe = fx(fmax) - 4.0;
                    c.chip(d, &format!("l{k}_name"), &pc, nm, xe, ky(pe::line_ev(fmax, *p)) - 24.0 - 6.0 * k as f64, "right", col, start)?;
                    if k == 0 {
                        c.chip(d, "f0_lbl", &pc, "f0", fx(f0k), y0 + 30.0, "center", col, start)?;
                        c.chip(d, "phi_lbl", &pc, &format!("-phi = -{}", ev(*p)), gx0 + 14.0, ky(-p) - 28.0, "left", col, start)?;
                    } else {
                        c.chip(d, "f0b_lbl", &pc, "f0", fx(f0k), y0 + 30.0, "center", col, start)?;
                    }
                }
                // the chosen frequency
                if ke.is_some() {
                    let pt = (fx(f), ky(ke_ev));
                    seg(&mut c, d, &pc, "pick_v", &[(fx(f), y0), pt], C_ELEC, 2.0, true, start)?;
                    disc(&mut c, d, &pc, "pick", pt, 8.0, C_ELEC, start)?;
                    c.chip(d, "pick_lbl", &pc, &format!("KE = {}", ev(ke_ev)), pt.0 - 18.0, pt.1 + 46.0, "right", C_ELEC, start)?;
                } else {
                    disc(&mut c, d, &pc, "pick", (fx(f), y0), 8.0, C_ELEC, start)?;
                    c.chip(d, "pick_lbl", &pc, "no emission", fx(f), y0 + 30.0, "center", C_ELEC, start)?;
                }
                c.chip(d, "slope_lbl", &pc, "slope = h/e", gx1, y0 - 58.0, "right", C_TEXT, start)?;
            }
            _ => {
                let (gx0, gx1) = (vx0 + 40.0, vx1 - 30.0);
                let (gy0, gy1) = (vy0 + 70.0, vy1 - 34.0);
                let l = v0.max(0.5);
                let (xl, xr) = (-1.7 * l, 2.3 * l);
                let vsat = 1.0 * l;
                let vx = |v: f64| gx0 + (v - xl) / (xr - xl) * (gx1 - gx0);
                let ymax = ratio.max(1.0) * 1.18;
                let iy = |i: f64| gy0 + i / ymax * (gy1 - gy0);
                seg(&mut c, d, &pc, "ax_x", &[(gx0, gy0), (gx1, gy0)], C_AX, 2.5, false, start)?;
                seg(&mut c, d, &pc, "ax_y", &[(vx(0.0), gy0 - 8.0), (vx(0.0), gy1 + 6.0)], C_AX, 2.5, false, start)?;
                c.text(d, "ax_x_t", "applied voltage V", pc.pt(gx1, gy0 - 52.0), C_MUTED, "right", start)?;
                c.text(d, "ax_y_t", "photocurrent I", pc.pt(vx(0.0) - 10.0, gy1 + 2.0), C_MUTED, "right", start)?;
                c.text(d, "t0_l", "0 V", pc.pt(vx(0.0), gy0 - 28.0), C_MUTED, "center", start)?;
                for (k, (ir, col)) in [(1.0, C_VAL), (ratio, C_LINE2)].iter().enumerate() {
                    let pts: Vec<P> = (0..=80).map(|i| { let v = xl + (xr - xl) * i as f64 / 80.0; let fr = if ke.is_some() { pe::current_fraction(v, v0, vsat) } else { 0.0 }; (vx(v), iy(ir * fr)) }).collect();
                    seg(&mut c, d, &pc, &format!("curve{k}"), &pts, col, 4.5, false, start)?;
                }
                if ke.is_some() {
                    seg(&mut c, d, &pc, "stop", &[(vx(-v0), gy0), (vx(-v0), iy(ratio.max(1.0) * 0.55))], C_ELEC, 2.0, true, start)?;
                    disc(&mut c, d, &pc, "stop_pt", (vx(-v0), gy0), 6.0, C_ELEC, start)?;
                    c.text(d, "stop_l", &format!("-V0 = -{}", volt(v0)), pc.pt(vx(-v0), gy0 - 28.0), C_ELEC, "center", start)?;
                    c.chip(d, "stop_lbl", &pc, "same V0", vx(-v0) - 6.0, iy(ratio.max(1.0) * 0.55) + 22.0, "left", C_ELEC, start)?;
                } else {
                    c.chip(d, "none_lbl", &pc, "no emission: no current", (gx0 + gx1) / 2.0, (gy0 + gy1) / 2.0, "center", C_VAL, start)?;
                }
                let xe = vx(xr) - 2.0;
                let (hi, lo) = if ratio >= 1.0 { (1, 0) } else { (0, 1) };
                let _ = (hi, lo);
                let lab = |k: usize| if k == 0 { "intensity 1x".to_string() } else { format!("intensity {}x", sig3(ratio)) };
                for (k, (ir, col)) in [(1.0, C_VAL), (ratio, C_LINE2)].iter().enumerate() {
                    let up = if (k == 1) == (ratio >= 1.0) { 24.0 } else { -24.0 };
                    let base = if ke.is_some() { iy(*ir) } else { gy0 };
                    c.chip(d, &format!("int{k}"), &pc, &lab(k), xe, base + up, "right", col, start)?;
                }
            }
        }

        // ---- readouts
        c.text(d, "rd_title", "Readouts", rd.pt(16.0, rd.h() - CARD_TITLE_DROP), C_MUTED, "left", start)?;
        for (i, (t, colr)) in lines.iter().enumerate() {
            c.text(d, &format!("rd{}", i + 1), t, rd.pt(16.0, rd.h() - 84.0 - 38.0 * i as f64), colr, "left", start)?;
        }
        data["start"] = json!(start);
        data["end"] = json!(r3(t_end));
        data["motion_end"] = json!(r3(t_end));
        if look {
            auto_look(d, &c.created, &["_electron", "_pick"]);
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
        "ke" if ke.is_some() => format!("photoelectric `{id}`: hf = {}, KE_max = {}, V0 = {}", ev(e_ph), ev(ke_ev), volt(v0)),
        "ke" => format!("photoelectric `{id}`: hf = {} is below phi = {}: no emission (f0 = {})", ev(e_ph), ev(phi), hz(f0)),
        "graph" => format!("photoelectric `{id}` (graph): slope h/e = {:.4e} V s, f0 = {}", slope, hz(f0)),
        _ => format!("photoelectric `{id}` (iv): V0 = {}, intensity ratio {}", volt(v0), sig3(ratio)),
    };
    Ok(Outcome::new(summary).created(created).data(data))
}
