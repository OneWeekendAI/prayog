//! Physics toolset: `phys_debroglie`. Matter waves: `wavelength` (lambda = h / p of a particle, with the wave drawn along its path
//! to scale and compared with an atom) and `orbit` (the standing matter wave on Bohr orbit n: n lambda = 2 pi r_n, L = n hbar).
//! The maths lives in `crate::physics::debroglie`. Two cards: the picture (no world axes) and the readouts.
use super::build::n;
use super::physics::*;
use super::physics_gauss::{fin, trim, Card, Ctx};
use super::physics_look::{CARD_TITLE_DROP, auto_look, hide_world_scale, is_25d, put_plate_rect};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::debroglie as db;
use crate::registry::ToolDef;
use crate::session::Session;
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use std::f64::consts::TAU;

const C_NUC: &str = "#ef5350";
const C_ELEC: &str = "#4fc3f7";
const C_VAL: &str = "#ffd166";
const C_RES: &str = "#ba68c8";
const C_WAVE: &str = "#7bdff2";
const C_ATOM: &str = "#ffb74d";
const C_LVL: &str = "#90a4ae";

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_debroglie", "physics", 2, "de Broglie matter waves. `mode`: `wavelength` (default: lambda = h / p for a `particle` (`electron`, `proton`, `neutron`, `alpha` or `ball` with `mass_kg`) given exactly one of `v_m_s` (p = m v), `ke_ev` (p = sqrt(2 m KE)) or `voltage_v` (an electron, proton or alpha accelerated through V: KE = q V; for an electron lambda = 12.27 / sqrt(V) angstrom). With no speed at all the electron at 100 V is shown. The picture is the particle with its wave drawn along the path to scale (one wavelength bracketed and labelled), plus a hydrogen atom (2 a0 = 1.06 A) drawn to the same scale when it is of comparable size or a ratio when it is not; the readouts give m, v, KE, p, lambda, lambda / atom and a verdict: an electron at 100 V has lambda about 1.23 A (atomic size, crystals diffract it), a 0.15 kg ball at 40 m/s has lambda about 1e-34 m (unobservable)) or `orbit` (the standing matter wave of the electron on Bohr orbit `n` (default 2, a whole number from 1 to 20) of hydrogen, r_n = n^2 a0: a circle with a wave around it of exactly n wavelengths, lambda = h / (m v_n) so that n lambda = 2 pi r_n; the readouts show lambda, n lambda, 2 pi r and the quantised angular momentum L = m v r = n hbar). Non-relativistic: refuses a speed above 0.3 c. Static picture (hold `hold` seconds) with no world axes; 2.5D card look by default, `style: \"flat\"` opts out. Refuses an unknown mode or particle, a `ball` without a positive `mass_kg` and `v_m_s`, `mass_kg` for a named particle, more than one of v_m_s / ke_ev / voltage_v, `voltage_v` for a neutron or a ball, a non-positive or non-finite value, and an `n` that is not a whole number from 1 to 20. Returns the numbers of the mode (particle, mass_kg, speed_m_s, ke_ev, p_kg_m_s, wavelength_m, wavelength_angstrom, ratio_to_atom, verdict; or n, r_n_m, v_n_ms, wavelength_m, n_wavelength_m, circumference_m, angular_momentum, l_over_hbar).", DeBroglieArgs, r#"{"id":"db","particle":"electron","voltage_v":100}"#, phys_debroglie)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeBroglieArgs {
    /// Id prefix (default `db`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `wavelength` (default) or `orbit`.
    pub mode: Option<String>,
    /// `wavelength`: `electron` (default), `proton`, `neutron`, `alpha` or `ball`.
    pub particle: Option<String>,
    /// `ball`: the mass in kg (required for `ball`, refused for the others).
    pub mass_kg: Option<f64>,
    /// `wavelength`: the speed in m/s (p = m v).
    pub v_m_s: Option<f64>,
    /// `wavelength`: the kinetic energy in eV (p = sqrt(2 m KE)); not for `ball`.
    pub ke_ev: Option<f64>,
    /// `wavelength`: the accelerating voltage in V (KE = q V); electron, proton or alpha.
    pub voltage_v: Option<f64>,
    /// `orbit`: the Bohr orbit, a whole number from 1 to 20 (default 2).
    pub n: Option<f64>,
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
/// Three significant digits: plain for everyday sizes (0.15, 40, 6), `1.23e-34` style otherwise.
fn sci(x: f64) -> String {
    if (0.01..1e4).contains(&x.abs()) { sig3(x) } else { format!("{:.2e}", x) }
}
/// A length with a unit the physics lint knows: fm, A (angstrom), nm, or `e` notation in m.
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
#[allow(clippy::too_many_arguments)]
fn disc(c: &mut Ctx, d: &mut crate::session::Doc, pc: &Card, name: &str, at: P, r: f64, color: &str, t: f64) -> Result<()> {
    let pts: Vec<[String; 2]> = (0..24).map(|i| { let a = i as f64 * TAU / 24.0; pc.pt(at.0 + r * a.cos(), at.1 + r * a.sin()) }).collect();
    let v = json!({"id": format!("{}_{name}", c.id), "label": "marker", "type": "polygon", "on": c.wid, "closed": true, "color": color, "width": 1.5, "fill": color, "fill_opacity": 0.95, "points": pts});
    c.add(d, v, false, t)?;
    Ok(())
}

/// What the wavelength means next to an atom (diameter 2 a0).
fn verdict(ratio: f64) -> &'static str {
    if ratio < 1e-5 {
        "unobservable"
    } else if ratio < 0.1 {
        "smaller than an atom"
    } else if ratio <= 10.0 {
        "atomic size: crystals diffract it"
    } else {
        "larger than an atom"
    }
}

fn phys_debroglie(s: &mut Session, a: DeBroglieArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "db".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let hold = fin(a.hold.unwrap_or(3.0), "hold")?;
    if hold <= 0.0 {
        return Err(ToolError("hold must be positive".into()));
    }
    let mode = a.mode.clone().unwrap_or_else(|| "wavelength".into()).to_lowercase();
    if !["wavelength", "orbit"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (`wavelength` or `orbit`)")));
    }
    let mut data = json!({"mode": mode, "h_j_s": db::H});
    let mut lines: Vec<(String, String, bool)> = vec![];
    let ln = |t: &str, c: &str, tick: bool| (t.to_string(), c.to_string(), tick);
    // wavelength mode results
    let (mut pname, mut lam, mut ratio) = (String::from("electron"), 0.0, 0.0);
    // orbit mode results
    let mut n_sel = 2u32;
    if mode == "wavelength" {
        pname = a.particle.clone().unwrap_or_else(|| "electron".into()).to_lowercase();
        let ball = pname == "ball";
        let (m, q) = if ball {
            let m = a.mass_kg.ok_or_else(|| ToolError("a `ball` needs `mass_kg` (and `v_m_s`)".into()))?;
            (pos(m, "mass_kg")?, 0.0)
        } else {
            if a.mass_kg.is_some() {
                return Err(ToolError(format!("`mass_kg` is only for `ball`; the {pname} has a fixed mass")));
            }
            db::particle(&pname).ok_or_else(|| ToolError(format!("unknown particle `{pname}` (`electron`, `proton`, `neutron`, `alpha` or `ball`)")))?
        };
        let given = [a.v_m_s.is_some(), a.ke_ev.is_some(), a.voltage_v.is_some()].iter().filter(|b| **b).count();
        if given > 1 {
            return Err(ToolError("give only one of `v_m_s`, `ke_ev` and `voltage_v`".into()));
        }
        let (mut v_in, mut ke_in, mut volt_in) = (a.v_m_s, a.ke_ev, a.voltage_v);
        if given == 0 {
            if a.particle.is_none() {
                volt_in = Some(100.0);
            } else if ball {
                return Err(ToolError("a `ball` needs `v_m_s`".into()));
            } else {
                return Err(ToolError("give one of `v_m_s`, `ke_ev` or `voltage_v`".into()));
            }
        }
        if ball && (ke_in.is_some() || volt_in.is_some()) {
            return Err(ToolError("a `ball` takes `mass_kg` and `v_m_s` (not `ke_ev` or `voltage_v`)".into()));
        }
        if let Some(v) = volt_in {
            pos(v, "voltage_v")?;
            if q == 0.0 {
                return Err(ToolError(format!("`voltage_v` accelerates a charged particle: the {pname} has no charge (give `ke_ev` or `v_m_s`)")));
            }
            ke_in = Some(q * v);
            data["voltage_v"] = json!(v);
        }
        let (v, ke_j, p);
        if let Some(vv) = v_in.take() {
            let vv = pos(vv, "v_m_s")?;
            v = vv;
            p = db::momentum(m, v);
            ke_j = 0.5 * m * v * v;
        } else {
            let e = pos(ke_in.unwrap_or(0.0), "ke_ev")?;
            ke_j = e * db::E_CHARGE;
            p = db::momentum_ke(m, ke_j);
            v = p / m;
        }
        if v > 0.3 * db::C {
            return Err(ToolError(format!("speed {} m/s is above 0.3 c: the non-relativistic p = m v no longer holds", sci(v))));
        }
        lam = db::wavelength(p);
        ratio = lam / db::ATOM_M;
        let ke_ev = ke_j / db::E_CHARGE;
        data["particle"] = json!(pname);
        data["mass_kg"] = json!(m);
        data["speed_m_s"] = json!(v);
        data["v_over_c"] = json!(v / db::C);
        data["ke_j"] = json!(ke_j);
        data["ke_ev"] = json!(ke_ev);
        data["p_kg_m_s"] = json!(p);
        data["wavelength_m"] = json!(lam);
        data["wavelength_angstrom"] = json!(lam * 1e10);
        data["wavelength_pm"] = json!(lam * 1e12);
        data["atom_diameter_m"] = json!(db::ATOM_M);
        data["ratio_to_atom"] = json!(ratio);
        data["verdict"] = json!(verdict(ratio));
        if pname == "electron" && a.voltage_v.is_some() || (pname == "electron" && given == 0) {
            let vv = data["voltage_v"].as_f64().unwrap_or(0.0);
            data["wavelength_shortcut_angstrom"] = json!(12.27 / vv.sqrt());
        }
        lines.push(ln("lambda = h / p", C_TEXT, true));
        lines.push(ln(&format!("{pname}, m = {} kg", sci(m)), C_TEXT, false));
        lines.push(ln(&format!("v = {} m/s", sci(v)), C_TEXT, false));
        lines.push(ln(&format!("KE = {} eV", if ke_ev >= 1e4 || ke_ev < 0.01 { sci(ke_ev) } else { sig3(ke_ev) }), C_TEXT, false));
        lines.push(ln(&format!("p = {} kg m/s", sci(p)), C_VAL, false));
        lines.push(ln(&format!("lambda = {}", len(lam)), C_RES, false));
        lines.push(ln(&format!("lambda / atom = {}", if (0.01..1e4).contains(&ratio) { sig3(ratio) } else { sci(ratio) }), C_TEXT, true));
        lines.push(ln(verdict(ratio), if ratio < 1e-5 { C_NUC } else { C_VAL }, false));
    } else {
        let nv = a.n.unwrap_or(2.0);
        fin(nv, "n")?;
        if nv.fract() != 0.0 || !(1.0..=20.0).contains(&nv) {
            return Err(ToolError(format!("n must be a whole number from 1 to 20 (the Bohr orbit), got {}", trim(nv))));
        }
        n_sel = nv as u32;
        if a.particle.is_some() || a.mass_kg.is_some() || a.v_m_s.is_some() || a.ke_ev.is_some() || a.voltage_v.is_some() {
            return Err(ToolError("`orbit` is the electron in hydrogen: it takes only `n`".into()));
        }
        let nn = n_sel as f64;
        let (r, v, l1, circ) = (db::orbit_radius_m(n_sel), db::orbit_speed(n_sel), db::orbit_wavelength(n_sel), db::orbit_circumference(n_sel));
        let l_mvr = db::orbit_angular_momentum(n_sel);
        data["n"] = json!(n_sel);
        data["r_n_m"] = json!(r);
        data["r_n_a0"] = json!(nn * nn);
        data["v_n_ms"] = json!(v);
        data["wavelength_m"] = json!(l1);
        data["wavelength_angstrom"] = json!(l1 * 1e10);
        data["n_wavelength_m"] = json!(nn * l1);
        data["circumference_m"] = json!(circ);
        data["angular_momentum"] = json!(l_mvr);
        data["l_quantised"] = json!(nn * db::HBAR);
        data["l_over_hbar"] = json!(l_mvr / db::HBAR);
        lines.push(ln(&format!("n = {n_sel}   r = n^2 a0"), C_TEXT, true));
        lines.push(ln(&format!("r = {}", len(r)), C_TEXT, false));
        lines.push(ln(&format!("v = {} m/s", sci(v)), C_TEXT, false));
        lines.push(ln("lambda = h / (m v)", C_TEXT, true));
        lines.push(ln(&format!("lambda = {}", len(l1)), C_RES, false));
        lines.push(ln(&format!("n lambda = {}", len(nn * l1)), C_VAL, true));
        lines.push(ln(&format!("2 pi r = {}", len(circ)), C_VAL, true));
        lines.push(ln(&format!("L = n hbar = {} J s", sci(nn * db::HBAR)), C_ELEC, false));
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
        let title = if mode == "wavelength" { "Matter wave of a particle".to_string() } else { "Standing matter wave on a Bohr orbit".to_string() };
        c.text(d, "title", &title, pc.pt(16.0, pc.h() - CARD_TITLE_DROP), C_TEXT, "left", start)?;
        let vb = vec![pc.pt(vx0, vy0), pc.pt(vx1, vy0), pc.pt(vx1, vy1), pc.pt(vx0, vy1)];
        c.add(d, json!({"id": format!("{id}_view"), "label": "picture area", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 1.5, "fill": "#0b1224", "fill_opacity": 0.9, "points": vb}), false, start)?;
        let (vw, vh) = (vx1 - vx0, vy1 - vy0);

        if mode == "wavelength" {
            let cy = vy0 + 0.5 * vh;
            let amp = 28.0;
            let x0 = vx0 + 104.0;
            let x1 = vx1 - 22.0;
            let tw = x1 - x0;
            let atom_ratio = db::ATOM_M / lam;
            let room = (vy1 - 34.0) - (cy + amp + 16.0);
            let mut k = 6usize;
            let mut atom = false;
            if (0.2..=10.0).contains(&atom_ratio) {
                let need = (atom_ratio * tw / room).ceil() as usize;
                if need <= 36 {
                    k = k.max(need);
                    atom = true;
                }
            }
            let pxl = tw / k as f64;
            // the particle, its momentum arrow and the wave to scale
            let (pcol, pr) = match pname.as_str() { "electron" => (C_ELEC, 9.0), "proton" => (C_NUC, 10.0), "neutron" => (C_LVL, 10.0), "alpha" => (C_RES, 11.0), _ => (C_VAL, 13.0) };
            let npt = 16 * k;
            let wpts: Vec<P> = (0..=npt).map(|i| { let f = i as f64 / npt as f64; (x0 + tw * f, cy + amp * (TAU * k as f64 * f).sin()) }).collect();
            seg(&mut c, d, &pc, "path", &[(vx0 + 10.0, cy), (x1 + 8.0, cy)], C_LVL, 1.5, true, start)?;
            seg(&mut c, d, &pc, "wave", &wpts, C_WAVE, 3.5, false, start)?;
            disc(&mut c, d, &pc, "particle", (vx0 + 34.0, cy), pr, pcol, start)?;
            c.arrow(d, "mom", &pc, (vx0 + 52.0, cy), (vx0 + 88.0, cy), C_VAL, start)?;
            c.chip(d, "p_lbl", &pc, "p", vx0 + 70.0, cy + 28.0, "center", C_VAL, start)?;
            c.chip(d, "part_lbl", &pc, &pname, vx0 + 10.0, cy - 32.0, "left", pcol, start)?;
            // one wavelength bracketed below the wave
            let yb = cy - amp - 18.0;
            seg(&mut c, d, &pc, "br", &[(x0, yb), (x0 + pxl, yb)], C_RES, 3.0, false, start)?;
            seg(&mut c, d, &pc, "br_a", &[(x0, yb - 7.0), (x0, cy)], C_RES, 1.5, true, start)?;
            seg(&mut c, d, &pc, "br_b", &[(x0 + pxl, yb - 7.0), (x0 + pxl, cy)], C_RES, 1.5, true, start)?;
            c.chip(d, "lam_lbl", &pc, &format!("lambda = {}", len(lam)), x0, yb - 30.0, "left", C_RES, start)?;
            // the atom to the same scale, or the ratio when it cannot be drawn
            if atom {
                let ar = 0.5 * atom_ratio * pxl;
                let (ax, ay) = (x1 - ar, cy + amp + 16.0 + ar);
                let pts: Vec<[String; 2]> = (0..48).map(|i| { let t = i as f64 * TAU / 48.0; pc.pt(ax + ar * t.cos(), ay + ar * t.sin()) }).collect();
                let v = json!({"id": format!("{id}_atom"), "label": "atom outline", "type": "polygon", "on": wid, "closed": true, "color": C_ATOM, "width": 3, "fill": C_ATOM, "fill_opacity": 0.12, "points": pts});
                c.add(d, v, false, start)?;
                c.chip(d, "atom_lbl", &pc, &format!("H atom {}", len(db::ATOM_M)), ax - ar - 8.0, ay, "right", C_ATOM, start)?;
            } else {
                let txt = if atom_ratio >= 1.0 { format!("atom {} = {} lambda", len(db::ATOM_M), if atom_ratio < 1e4 { sig3(atom_ratio) } else { sci(atom_ratio) }) } else { format!("lambda = {} atoms", sig3(1.0 / atom_ratio)) };
                c.chip(d, "atom_lbl", &pc, &txt, x1, cy + amp + 44.0, "right", C_ATOM, start)?;
                tick_label(d, &format!("{id}_atom_lbl"));
            }
            c.chip(d, "view_lbl", &pc, &format!("view = {k} lambda = {}", len(k as f64 * lam)), x1, yb - 64.0, "right", C_MUTED, start)?;
            tick_label(d, &format!("{id}_view_lbl"));
        } else {
            let (cx, cy) = ((vx0 + vx1) / 2.0, (vy0 + vy1) / 2.0);
            let r = (vw.min(vh) / 2.0 - 58.0).max(50.0);
            let amp = (0.1 * r).clamp(8.0, 20.0);
            let nn = n_sel as f64;
            let np = 48 * n_sel as usize;
            let ring: Vec<P> = (0..=96).map(|i| { let t = i as f64 * TAU / 96.0; (cx + r * t.cos(), cy + r * t.sin()) }).collect();
            seg(&mut c, d, &pc, "orbit", &ring, C_LVL, 2.0, true, start)?;
            let wpts: Vec<P> = (0..=np).map(|i| { let t = i as f64 * TAU / np as f64; let rr = r + amp * (nn * t).cos(); (cx + rr * t.cos(), cy + rr * t.sin()) }).collect();
            seg(&mut c, d, &pc, "wave", &wpts, C_WAVE, 3.5, false, start)?;
            for k in 0..n_sel {
                let t = TAU * k as f64 / nn;
                seg(&mut c, d, &pc, &format!("crest{k}"), &[(cx + (r - 10.0) * t.cos(), cy + (r - 10.0) * t.sin()), (cx + (r + amp + 10.0) * t.cos(), cy + (r + amp + 10.0) * t.sin())], C_VAL, 2.5, false, start)?;
            }
            let th = -55f64.to_radians();
            seg(&mut c, d, &pc, "radius", &[(cx + 5.0 * th.cos(), cy + 5.0 * th.sin()), (cx + r * th.cos(), cy + r * th.sin())], C_VAL, 2.0, true, start)?;
            disc(&mut c, d, &pc, "nucleus", (cx, cy), 4.0, C_NUC, start)?;
            disc(&mut c, d, &pc, "electron", (cx + r, cy), 7.0, C_ELEC, start)?;
            c.chip(d, "e_lbl", &pc, "e-", cx + r + 12.0, cy + 26.0, "left", C_ELEC, start)?;
            c.chip(d, "nuc_lbl", &pc, "nucleus", cx - 30.0, cy + 30.0, "right", C_NUC, start)?;
            seg(&mut c, d, &pc, "lead_nuc", &[(cx - 24.0, cy + 26.0), (cx - 4.0, cy + 4.0)], C_NUC, 1.5, false, start)?;
            let (mx, my) = (cx + 0.5 * r * th.cos(), cy + 0.5 * r * th.sin());
            c.chip(d, "r_lbl", &pc, &format!("r = {}", len(db::orbit_radius_m(n_sel))), mx - 12.0, my - 6.0, "right", C_VAL, start)?;
            c.chip(d, "n_lbl", &pc, &format!("n = {n_sel}: {n_sel} wavelength{}", if n_sel == 1 { "" } else { "s" }), cx, vy1 - 22.0, "center", C_VAL, start)?;
            tick_label(d, &format!("{id}_n_lbl"));
            c.chip(d, "eq_lbl", &pc, "n lambda = 2 pi r", cx, vy0 + 24.0, "center", C_RES, start)?;
            tick_label(d, &format!("{id}_eq_lbl"));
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
            auto_look(d, &c.created, &["_electron", "_nucleus", "_particle"]);
        }
        created = c.created.clone();
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, t_end);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    let summary = if mode == "wavelength" {
        format!("debroglie `{id}` ({pname}): lambda = {} ({})", len(lam), verdict(ratio))
    } else {
        format!("debroglie `{id}` (orbit n = {n_sel}): n lambda = {} = 2 pi r = {}", len(n_sel as f64 * db::orbit_wavelength(n_sel)), len(db::orbit_circumference(n_sel)))
    };
    Ok(Outcome::new(summary).created(created).data(data))
}
