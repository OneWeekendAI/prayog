//! Physics toolset: `phys_bohr`. The Bohr model of a hydrogen-like atom: the orbit picture with `r_n = n^2 a0 / Z` (`orbits`),
//! the energy-level diagram with an optional transition (`levels`, emission or absorption) and the Lyman, Balmer and Paschen
//! series with a spectrum strip (`series`). The maths lives in `crate::physics::bohr`. Two cards: the picture (no world axes)
//! and the readouts.
use super::build::n;
use super::physics::*;
use super::physics_gauss::{fin, trim, Card, Ctx};
use super::physics_look::{CARD_TITLE_DROP, auto_look, hide_world_scale, is_25d, put_plate_rect};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::bohr as bh;
use crate::registry::ToolDef;
use crate::session::Session;
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

const C_NUC: &str = "#ef5350";
const C_ELEC: &str = "#4fc3f7";
const C_VAL: &str = "#ffd166";
const C_RES: &str = "#ba68c8";
const C_AX: &str = "#9fb0c8";
const C_LVL: &str = "#90a4ae";

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_bohr", "physics", 2, "The Bohr model of a hydrogen-like atom (nuclear charge `z`, default 1). `mode`: `orbits` (default: the nucleus and the circles r_n = n^2 a0 / Z for n = 1 to 5 (a0 = 0.529177 A, drawn to one common scale), the electron on level `n` (default 2, 1 to 5) with its velocity arrow; readouts r_n, E_n = -13.6 Z^2 / n^2 eV (Ry = 13.605693 eV) and v_n = 2.19e6 Z / n m/s), `levels` (the energy-level diagram with the E_n lines and an optional transition `from` -> `to` (both given): `to` below `from` is emission, `to` above `from` is absorption; the photon energy dE = |E_from - E_to| and the wavelength lambda = 1 / (R Z^2 (1/nl^2 - 1/nh^2)) (Rydberg formula, R = 1.0973731568e7 /m, about 1239.84198 / dE nm) are labelled; without a transition the levels are just listed) or `series` (`series` lyman (nf = 1, UV), balmer (nf = 2, visible) or paschen (nf = 3, IR): `lines` (default 5, up to 8) lines ni = nf + 1 ... drawn as arrows on the level diagram and as lines on a wavelength strip with the series limit marked; H-alpha is 656.1 nm, Lyman-alpha 121.5 nm). Static picture (hold `hold` seconds) with no world axes; 2.5D card look by default, `style: \"flat\"` opts out. Refuses a bad `z` (a whole number from 1 to 92), a level n below 1 (or above 5 for `orbits`, above 30 for `levels`), `from` equal to `to`, only one of `from` and `to`, an unknown series or mode. Returns z, the numbers of the mode (r_n_a0, r_n_angstrom, e_n_ev, v_n_ms; delta_ev, wavelength_nm, kind, region; or the series lines with wavelength_nm, energy_ev and region, plus limit_nm and region).", BohrArgs, r#"{"id":"bh","mode":"series","series":"balmer"}"#, phys_bohr)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BohrArgs {
    /// Id prefix (default `bh`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `orbits` (default), `levels` or `series`.
    pub mode: Option<String>,
    /// Nuclear charge number, a whole number from 1 to 92 (default 1, hydrogen).
    pub z: Option<f64>,
    /// `orbits`: the level the electron sits on, 1 to 5 (default 2).
    pub n: Option<f64>,
    /// `levels`: the level the transition starts on (give `to` as well).
    pub from: Option<f64>,
    /// `levels`: the level the transition ends on (give `from` as well). `to` below `from` is emission, above is absorption.
    pub to: Option<f64>,
    /// `series`: `lyman`, `balmer` (default) or `paschen`.
    pub series: Option<String>,
    /// `series`: how many lines to draw, 1 to 8 (default 5).
    pub lines: Option<f64>,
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
    sig(x, 3)
}
/// `k` significant digits, trailing zeros trimmed.
fn sig(x: f64, k: i32) -> String {
    if x == 0.0 {
        return "0".into();
    }
    let dec = ((k - 1) as f64 - x.abs().log10().floor()).clamp(0.0, 6.0) as usize;
    let s = format!("{x:.dec$}");
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
}
fn ev(x: f64) -> String {
    format!("{} eV", sig3(x))
}
fn nm4(x: f64) -> String {
    sig(x, 4)
}
/// `2.19e6` style.
fn sci3(x: f64) -> String {
    let e = x.abs().log10().floor();
    format!("{}e{}", sig3(x / 10f64.powf(e)), e as i32)
}
fn tick_label(d: &mut crate::session::Doc, id: &str) {
    if let Some(o) = d.objects_mut().iter_mut().find(|o| o["id"] == id) {
        o["label"] = json!("tick label");
    }
}
/// Rough colour of light of wavelength `nm` (UV violet, infrared deep red).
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
fn whole(v: f64, what: &str, lo: f64, hi: f64) -> Result<u32> {
    fin(v, what)?;
    if v.fract() != 0.0 || v < lo || v > hi {
        return Err(ToolError(format!("{what} must be a whole number from {lo} to {hi}, got {}", trim(v))));
    }
    Ok(v as u32)
}
/// A level number must be 1 or more: say so clearly.
fn level(v: f64, what: &str, hi: f64) -> Result<u32> {
    fin(v, what)?;
    if v < 1.0 {
        return Err(ToolError(format!("{what} = {} is not a level: n must be a whole number of 1 or more", trim(v))));
    }
    whole(v, what, 1.0, hi)
}

type P = (f64, f64);
/// (series name, nf, number of lines)
type Ser = (String, u32, u32);
#[allow(clippy::too_many_arguments)]
fn seg(c: &mut Ctx, d: &mut crate::session::Doc, pc: &Card, name: &str, pts: &[P], color: &str, w: f64, dash: bool, t: f64) -> Result<()> {
    c.line(d, name, "line", pts.iter().map(|p| pc.pt(p.0, p.1)).collect(), color, w, dash, None, t)?;
    Ok(())
}
#[allow(clippy::too_many_arguments)]
fn disc(c: &mut Ctx, d: &mut crate::session::Doc, pc: &Card, name: &str, at: P, r: f64, color: &str, t: f64) -> Result<()> {
    let pts: Vec<[String; 2]> = (0..24).map(|i| { let a = i as f64 * std::f64::consts::TAU / 24.0; pc.pt(at.0 + r * a.cos(), at.1 + r * a.sin()) }).collect();
    let v = json!({"id": format!("{}_{name}", c.id), "label": "marker", "type": "polygon", "on": c.wid, "closed": true, "color": color, "width": 1.5, "fill": color, "fill_opacity": 0.95, "points": pts});
    c.add(d, v, false, t)?;
    Ok(())
}

fn region_of(nm: f64) -> &'static str {
    bh::region(nm)
}

/// Energy-level diagram geometry: level `n` sits at `yb + h (1 - 1/n^2)` (energy is linear in that), lines from `xl` to `xr`.
struct Lv {
    yb: f64,
    h: f64,
    xl: f64,
    xr: f64,
}
impl Lv {
    fn y(&self, n: u32) -> f64 {
        self.yb + self.h * (1.0 - 1.0 / (n * n) as f64)
    }
}

/// Draw the level lines and the left-gutter labels (`labelled` levels plus `n = inf` on top, pushed apart so they never touch).
#[allow(clippy::too_many_arguments)]
fn draw_levels(c: &mut Ctx, d: &mut crate::session::Doc, pc: &Card, lv: &Lv, n_top: u32, labelled: &[u32], z: f64, hi: &[u32], t: f64) -> Result<()> {
    for k in 1..=n_top {
        let col = if hi.contains(&k) { C_VAL } else { C_LVL };
        seg(c, d, pc, &format!("lvl{k}"), &[(lv.xl, lv.y(k)), (lv.xr, lv.y(k))], col, if hi.contains(&k) { 3.5 } else { 2.5 }, false, t)?;
    }
    let ytop = lv.yb + lv.h;
    seg(c, d, pc, "lvl_inf", &[(lv.xl, ytop), (lv.xr, ytop)], C_AX, 2.0, true, t)?;
    c.chip(d, "lbl_inf", pc, "n=inf  0 eV", lv.xl - 12.0, ytop, "right", C_AX, t)?;
    let mut ns: Vec<u32> = labelled.to_vec();
    ns.sort_unstable();
    ns.dedup();
    ns.reverse();
    let mut prev = ytop;
    for k in ns {
        let want = lv.y(k);
        let y = want.min(prev - 32.0);
        let txt = format!("n={k} {}", ev(bh::energy_ev(k, z)));
        let col = if hi.contains(&k) { C_VAL } else { C_TEXT };
        if (y - want).abs() > 3.0 {
            seg(c, d, pc, &format!("lead{k}"), &[(lv.xl, want), (lv.xl - 8.0, y)], C_LVL, 1.5, false, t)?;
        }
        c.chip(d, &format!("lbl{k}"), pc, &txt, lv.xl - 12.0, y, "right", col, t)?;
        prev = y;
    }
    Ok(())
}

fn phys_bohr(s: &mut Session, a: BohrArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "bh".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let hold = fin(a.hold.unwrap_or(3.0), "hold")?;
    if hold <= 0.0 {
        return Err(ToolError("hold must be positive".into()));
    }
    let mode = a.mode.clone().unwrap_or_else(|| "orbits".into()).to_lowercase();
    if !["orbits", "levels", "series"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (`orbits`, `levels` or `series`)")));
    }
    let zi = whole(a.z.unwrap_or(1.0), "z", 1.0, 92.0)?;
    let z = zi as f64;
    let mut data = json!({"mode": mode, "z": z, "a0_angstrom": bh::A0_ANGSTROM, "ry_ev": bh::RY_EV, "rydberg_per_m": bh::R_INF});
    let mut lines: Vec<(String, String)> = vec![];
    let eq = |t: &str, c: &str| (t.to_string(), c.to_string());
    let mut n_sel = 2u32;
    let mut tr: Option<(u32, u32)> = None;
    let mut ser: Option<Ser> = None;
    match mode.as_str() {
        "orbits" => {
            n_sel = level(a.n.unwrap_or(2.0), "n", 5.0).map_err(|e| ToolError(format!("{e} (the orbit picture shows n = 1 to 5)")))?;
            let (r_a0, r_a, e_n, v_n) = (bh::radius_a0(n_sel, z), bh::radius_angstrom(n_sel, z), bh::energy_ev(n_sel, z), bh::speed_ms(n_sel, z));
            data["n"] = json!(n_sel);
            data["r_n_a0"] = json!(r_a0);
            data["r_n_angstrom"] = json!(r_a);
            data["r_n_m"] = json!(r_a * 1e-10);
            data["e_n_ev"] = json!(e_n);
            data["v_n_ms"] = json!(v_n);
            lines.push(eq(&format!("Z = {zi},  n = {n_sel}"), C_TEXT));
            lines.push(eq("r_n = n^2 a0 / Z", C_TEXT));
            lines.push(eq(&format!("r = {} a0", sig3(r_a0)), C_VAL));
            lines.push(eq(&format!("r = {} A", sig3(r_a)), C_VAL));
            lines.push(eq("E_n = -13.6 Z^2/n^2 eV", C_TEXT));
            lines.push(eq(&format!("E = {}", ev(e_n)), C_RES));
            lines.push(eq("v_n = 2.19e6 Z/n m/s", C_TEXT));
            lines.push(eq(&format!("v = {} m/s", sci3(v_n)), C_ELEC));
        }
        "levels" => {
            match (a.from, a.to) {
                (Some(f), Some(t)) => {
                    let (f, t) = (level(f, "from", 30.0)?, level(t, "to", 30.0)?);
                    if f == t {
                        return Err(ToolError(format!("from and to are both {f}: a transition needs two different levels")));
                    }
                    tr = Some((f, t));
                }
                (None, None) => {}
                _ => return Err(ToolError("give both `from` and `to` for a transition (or neither)".into())),
            }
            lines.push(eq(&format!("Z = {zi}"), C_TEXT));
            lines.push(eq("E_n = -13.6 Z^2/n^2 eV", C_TEXT));
            if let Some((f, t)) = tr {
                let de = bh::delta_ev(f, t, z);
                let lam = bh::wavelength_nm(f, t, z);
                let emit = t < f;
                data["from"] = json!(f);
                data["to"] = json!(t);
                data["kind"] = json!(if emit { "emission" } else { "absorption" });
                data["e_from_ev"] = json!(bh::energy_ev(f, z));
                data["e_to_ev"] = json!(bh::energy_ev(t, z));
                data["delta_ev"] = json!(de);
                data["wavelength_nm"] = json!(lam);
                data["wavelength_hc_nm"] = json!(bh::HC_EV_NM / de);
                data["region"] = json!(region_of(lam));
                lines.push(eq(&format!("{} n={f} to n={t}", if emit { "emission" } else { "absorption" }), C_VAL));
                lines.push(eq(&format!("E{f} = {}", ev(bh::energy_ev(f, z))), C_TEXT));
                lines.push(eq(&format!("E{t} = {}", ev(bh::energy_ev(t, z))), C_TEXT));
                lines.push(eq(&format!("dE = {}", ev(de)), C_VAL));
                                lines.push(eq(&format!("lambda = {} nm", nm4(lam)), C_RES));
                lines.push(eq(&format!("({})", region_of(lam)), C_MUTED));
                lines.push(eq(if emit { "photon leaves the atom" } else { "photon is absorbed" }, C_MUTED));
            } else {
                for k in 1..=4 {
                    lines.push(eq(&format!("E{k} = {}", ev(bh::energy_ev(k, z))), if k == 1 { C_VAL } else { C_TEXT }));
                }
                lines.push(eq("E_inf = 0 eV", C_MUTED));
                lines.push(eq("(ionised atom)", C_MUTED));
                data["levels_ev"] = json!((1..=6).map(|k| bh::energy_ev(k, z)).collect::<Vec<_>>());
            }
        }
        _ => {
            let name = a.series.clone().unwrap_or_else(|| "balmer".into()).to_lowercase();
            let nf = bh::series_nf(&name).ok_or_else(|| ToolError(format!("unknown series `{name}` (`lyman`, `balmer` or `paschen`)")))?;
            let nl = match a.lines {
                None => 5,
                Some(v) => whole(v, "lines", 1.0, 8.0)?,
            };
            ser = Some((name.clone(), nf, nl));
            let cap = format!("{}{}", name[..1].to_uppercase(), &name[1..]);
            let lim = bh::limit_nm(nf, z);
            let mut ls = vec![];
            lines.push(eq(&format!("{cap}: nf = {nf}"), C_VAL));
            lines.push(eq("1/L = R Z^2 (1/nf^2", C_TEXT));
            lines.push(eq("        - 1/ni^2)", C_TEXT));
            for k in 1..=nl {
                let ni = nf + k;
                let (lam, de) = (bh::wavelength_nm(ni, nf, z), bh::delta_ev(ni, nf, z));
                ls.push(json!({"ni": ni, "nf": nf, "wavelength_nm": lam, "energy_ev": de, "region": region_of(lam)}));
                lines.push(eq(&format!("n={ni} to {nf}: {} nm", nm4(lam)), light_color(lam)));
            }
            lines.push(eq(&format!("limit = {} nm", nm4(lim)), C_RES));
            lines.push(eq(&format!("({})", region_of(lim)), C_MUTED));
            let first = bh::wavelength_nm(nf + 1, nf, z);
            data["series"] = json!(name);
            data["nf"] = json!(nf);
            data["lines"] = json!(ls);
            data["limit_nm"] = json!(lim);
            data["limit_ev"] = json!(bh::RY_EV * z * z / (nf * nf) as f64);
            data["limit_region"] = json!(region_of(lim));
            data["region"] = json!(region_of(first));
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
            "orbits" => "Bohr orbits of a hydrogen-like atom".to_string(),
            "levels" => "Energy levels and transitions".to_string(),
            _ => format!("{} series", ser.as_ref().map(|s| format!("{}{}", s.0[..1].to_uppercase(), &s.0[1..])).unwrap_or_default()),
        };
        c.text(d, "title", &title, pc.pt(16.0, pc.h() - CARD_TITLE_DROP), C_TEXT, "left", start)?;
        let vb = vec![pc.pt(vx0, vy0), pc.pt(vx1, vy0), pc.pt(vx1, vy1), pc.pt(vx0, vy1)];
        c.add(d, json!({"id": format!("{id}_view"), "label": "picture area", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 1.5, "fill": "#0b1224", "fill_opacity": 0.9, "points": vb}), false, start)?;
        let (vw, vh) = (vx1 - vx0, vy1 - vy0);

        match mode.as_str() {
            "orbits" => {
                let (cx, cy) = ((vx0 + vx1) / 2.0, (vy0 + vy1) / 2.0);
                let r5 = (vw.min(vh) / 2.0 - 44.0).max(60.0);
                let kpx = r5 / 25.0;
                for k in 1..=5u32 {
                    let rr = kpx * (k * k) as f64;
                    let pts: Vec<P> = (0..=96).map(|i| { let a = i as f64 * std::f64::consts::TAU / 96.0; (cx + rr * a.cos(), cy + rr * a.sin()) }).collect();
                    let sel = k == n_sel;
                    seg(&mut c, d, &pc, &format!("orb{k}"), &pts, if sel { C_VAL } else { C_LVL }, if sel { 4.0 } else { 2.5 }, false, start)?;
                }
                let rr = kpx * (n_sel * n_sel) as f64;
                let th = -35f64.to_radians();
                let (ex, ey) = (cx + rr * th.cos(), cy + rr * th.sin());
                seg(&mut c, d, &pc, "radius", &[(cx + 3.0 * th.cos(), cy + 3.0 * th.sin()), (ex, ey)], C_VAL, 2.0, true, start)?;
                disc(&mut c, d, &pc, "nucleus", (cx, cy), 3.0, C_NUC, start)?;
                disc(&mut c, d, &pc, "electron", (ex, ey), 7.0, C_ELEC, start)?;
                let tan = (-th.sin(), th.cos());
                c.arrow(d, "vel", &pc, (ex + 10.0 * tan.0, ey + 10.0 * tan.1), (ex + 52.0 * tan.0, ey + 52.0 * tan.1), C_ELEC, start)?;
                // ring labels: n = 3 to 5 stacked above the centre; the two tiny rings get callouts in the side margins
                for k in 3..=5u32 {
                    let rk = kpx * (k * k) as f64;
                    c.chip(d, &format!("n{k}_lbl"), &pc, &format!("n={k}"), cx, cy + rk + 22.0, "center", if k == n_sel { C_VAL } else { C_TEXT }, start)?;
                }
                let r1 = kpx;
                let r2 = 4.0 * kpx;
                let (a1, a2) = (160f64.to_radians(), 20f64.to_radians());
                let y_call = cy + 70.0;
                seg(&mut c, d, &pc, "lead1", &[(cx + r1 * a1.cos(), cy + r1 * a1.sin()), (vx0 + 62.0, y_call)], C_LVL, 1.5, false, start)?;
                seg(&mut c, d, &pc, "lead2", &[(cx + r2 * a2.cos(), cy + r2 * a2.sin()), (vx1 - 62.0, y_call)], C_LVL, 1.5, false, start)?;
                c.chip(d, "n1_lbl", &pc, "n=1", vx0 + 8.0, y_call, "left", if n_sel == 1 { C_VAL } else { C_TEXT }, start)?;
                c.chip(d, "n2_lbl", &pc, "n=2", vx1 - 8.0, y_call, "right", if n_sel == 2 { C_VAL } else { C_TEXT }, start)?;
                // labels at the objects
                c.chip(d, "nuc_lbl", &pc, "nucleus +Ze", cx - 52.0, cy - 70.0, "right", C_NUC, start)?;
                seg(&mut c, d, &pc, "lead_nuc", &[(cx - 40.0, cy - 66.0), (cx - 3.0, cy - 3.0)], C_NUC, 1.5, false, start)?;
                c.chip(d, "e_lbl", &pc, "e-", ex + 22.0, ey - 26.0, "left", C_ELEC, start)?;
                c.chip(d, "v_lbl", &pc, "v", ex + 52.0 * tan.0 + 18.0, ey + 52.0 * tan.1 + 4.0, "left", C_ELEC, start)?;
                c.chip(d, "r_lbl", &pc, &format!("r = {} a0", trim(bh::radius_a0(n_sel, z))), cx + 6.0, cy - 36.0, "right", C_VAL, start)?;
            }
            "levels" => {
                let labelled: Vec<u32> = {
                    let mut v = vec![1, 2, 3, 4];
                    if let Some((f, t)) = tr { v.extend([f, t]); }
                    v
                };
                let n_top = tr.map_or(6, |(f, t)| f.max(t).max(6));
                let gut = labelled.iter().map(|&k| 3 + k.to_string().len() + 1 + ev(bh::energy_ev(k, z)).chars().count()).max().unwrap_or(14) as f64 * 12.0 + 40.0;
                let lv = Lv { yb: vy0 + 40.0, h: vh - 80.0, xl: vx0 + gut, xr: vx1 - 14.0 };
                let hi: Vec<u32> = tr.map(|(f, t)| vec![f, t]).unwrap_or_default();
                draw_levels(&mut c, d, &pc, &lv, n_top, &labelled, z, &hi, start)?;
                if let Some((f, t)) = tr {
                    let lam = bh::wavelength_nm(f, t, z);
                    let de = bh::delta_ev(f, t, z);
                    let col = light_color(lam);
                    let ax = lv.xl + 30.0;
                    let (y0, y1) = (lv.y(f), lv.y(t));
                    c.arrow(d, "photon", &pc, (ax, y0), (ax, y1), col, start)?;
                    // labels beside the arrow when it is long, else just below the lower level (clear of the lines)
                    let (ya, yb2) = if (y0 - y1).abs() > 120.0 { (0.5 * (y0 + y1) + 20.0, 0.5 * (y0 + y1) - 20.0) } else { (y0.min(y1) - 30.0, y0.min(y1) - 64.0) };
                    c.chip(d, "lam_lbl", &pc, &format!("{} nm", nm4(lam)), ax + 18.0, ya, "left", col, start)?;
                    c.chip(d, "de_lbl", &pc, &format!("dE = {}", ev(de)), ax + 18.0, yb2, "left", C_VAL, start)?;
                    c.chip(d, "kind_lbl", &pc, if t < f { "emission" } else { "absorption" }, lv.xr, lv.yb + 24.0, "right", C_TEXT, start)?;
                } else {
                    c.chip(d, "gs_lbl", &pc, "ground state", lv.xr, lv.yb + 24.0, "right", C_MUTED, start)?;
                }
            }
            _ => {
                let (_, nf, nl) = ser.clone().unwrap_or_default();
                let n_top = (nf + nl).max(6);
                let (sx0, sx1) = (vx0 + 30.0, vx1 - 62.0);
                let ys = vy0 + 44.0;
                let rows = 3usize;
                let strip_top = ys + 22.0 + 32.0 * (rows - 1) as f64 + 18.0;
                // wavelength strip
                let lim = bh::limit_nm(nf, z);
                let lams: Vec<f64> = (1..=nl).map(|k| bh::wavelength_nm(nf + k, nf, z)).collect();
                let longest = lams[0];
                let span = longest - lim;
                let (lo, hi) = (lim - 0.275 * span, longest + 0.1 * span);
                let lx = |l: f64| sx0 + (l - lo) / (hi - lo) * (sx1 - sx0);
                let band = vec![pc.pt(vx0 + 6.0, ys), pc.pt(vx1 - 6.0, ys), pc.pt(vx1 - 6.0, strip_top), pc.pt(vx0 + 6.0, strip_top)];
                c.add(d, json!({"id": format!("{id}_strip"), "label": "spectrum strip", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 1.5, "fill": "#05070f", "fill_opacity": 0.95, "points": band}), false, start)?;
                seg(&mut c, d, &pc, "ax", &[(sx0, ys), (sx1, ys)], C_AX, 2.5, false, start)?;
                c.text(d, "ax_t", "nm", pc.pt(sx1 + 14.0, ys - 24.0), C_MUTED, "left", start)?;
                let raw = (hi - lo) / 5.0;
                let step = [1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0].iter().cloned().find(|s| *s >= raw).unwrap_or(5000.0);
                let mut tv = (lo / step).ceil() * step;
                let mut ti = 0;
                while tv <= hi {
                    seg(&mut c, d, &pc, &format!("tk{ti}"), &[(lx(tv), ys), (lx(tv), ys - 6.0)], C_AX, 2.0, false, start)?;
                    c.text(d, &format!("tk{ti}_l"), &trim(tv), pc.pt(lx(tv), ys - 24.0), C_MUTED, "center", start)?;
                    tick_label(d, &format!("{id}_tk{ti}_l"));
                    tv += step;
                    ti += 1;
                }
                // labels go in the first row with room; a line too close to the others stays unlabelled (the readouts list it)
                let mut taken: Vec<Vec<(f64, f64)>> = vec![vec![]; rows];
                let mut stems: Vec<(f64, usize)> = vec![];
                // a label fits in row `r` when no chip in the row touches it, its stem crosses no chip in the rows below and no
                // stem from a higher row runs through it
                let free = |taken: &Vec<Vec<(f64, f64)>>, stems: &Vec<(f64, usize)>, r: usize, a: f64, b: f64| {
                    let x = 0.5 * (a + b);
                    taken[r].iter().all(|(p, q)| b + 4.0 <= *p || a >= *q + 4.0)
                        && (0..r).all(|q| taken[q].iter().all(|(p, e)| x + 4.0 <= *p || x - 4.0 >= *e))
                        && stems.iter().all(|(sx, sr)| *sr <= r || *sx + 4.0 <= a || *sx - 4.0 >= b)
                };
                let ylim = ys + 22.0;
                seg(&mut c, d, &pc, "lim_line", &[(lx(lim), ys), (lx(lim), ylim - 15.0)], C_RES, 2.5, true, start)?;
                c.chip(d, "lim_lbl", &pc, "limit", lx(lim), ylim, "right", C_RES, start)?;
                taken[0].push((lx(lim) - 66.0, lx(lim) + 6.0));
                for (k, lam) in lams.iter().enumerate() {
                    let (x, col) = (lx(*lam), light_color(*lam));
                    let (wa, wb) = (x - 36.0, x + 36.0);
                    let row = (0..rows).find(|&r| free(&taken, &stems, r, wa, wb));
                    let ytop = ys + 22.0 + 32.0 * row.unwrap_or(0) as f64;
                    seg(&mut c, d, &pc, &format!("sl{k}"), &[(x, ys), (x, if row.is_some() { ytop - 15.0 } else { ys + 12.0 })], col, 3.5, false, start)?;
                    if let Some(r) = row {
                        taken[r].push((wa, wb));
                        stems.push((x, r));
                        c.chip(d, &format!("sl{k}_lbl"), &pc, &nm4(*lam), x, ytop, "center", col, start)?;
                        tick_label(d, &format!("{id}_sl{k}_lbl"));
                    }
                }
                // level diagram above the strip
                let mut labelled = vec![1, 2, 3, nf];
                labelled.sort_unstable();
                let gut = labelled.iter().map(|&k| 3 + k.to_string().len() + 1 + ev(bh::energy_ev(k, z)).chars().count()).max().unwrap_or(14) as f64 * 12.0 + 40.0;
                let yb = strip_top + 30.0;
                let lv = Lv { yb, h: (vy1 - 44.0 - yb).max(80.0), xl: vx0 + gut, xr: vx1 - 14.0 };
                draw_levels(&mut c, d, &pc, &lv, n_top, &labelled, z, &[nf], start)?;
                for (k, lam) in lams.iter().enumerate() {
                    let ni = nf + 1 + k as u32;
                    let ax = lv.xl + (k as f64 + 0.5) / nl as f64 * (lv.xr - lv.xl);
                    let col = light_color(*lam);
                    c.arrow(d, &format!("ar{k}"), &pc, (ax, lv.y(ni)), (ax, lv.y(nf)), col, start)?;
                    let up = if nl > 5 && k % 2 == 1 { 52.0 } else { 22.0 };
                    c.chip(d, &format!("ar{k}_lbl"), &pc, &ni.to_string(), ax, lv.y(ni) + up, "center", col, start)?;
                    tick_label(d, &format!("{id}_ar{k}_lbl"));
                }
            }
        }

        // ---- readouts
        c.text(d, "rd_title", "Readouts", rd.pt(16.0, rd.h() - CARD_TITLE_DROP), C_MUTED, "left", start)?;
        for (i, (t, colr)) in lines.iter().enumerate() {
            c.text(d, &format!("rd{}", i + 1), t, rd.pt(16.0, rd.h() - 84.0 - 38.0 * i as f64), colr, "left", start)?;
            // formulas and symbol lines (Z = 1, nf = 2, 13.6 Z^2/n^2 ...) carry their units in the formula itself
            if t.starts_with("Z =") || t.contains("Z^2") || t.contains("Z/n") || t.contains("nf =") {
                tick_label(d, &format!("{id}_rd{}", i + 1));
            }
        }
        data["start"] = json!(start);
        data["end"] = json!(r3(t_end));
        data["motion_end"] = json!(r3(t_end));
        if look {
            auto_look(d, &c.created, &["_electron", "_nucleus"]);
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
        "orbits" => format!("bohr `{id}` (orbits): Z = {zi}, n = {n_sel}: r = {} a0, E = {}", sig3(bh::radius_a0(n_sel, z)), ev(bh::energy_ev(n_sel, z))),
        "levels" => match tr {
            Some((f, t)) => format!("bohr `{id}` (levels): {} {f} -> {t}: dE = {}, lambda = {} nm", if t < f { "emission" } else { "absorption" }, ev(bh::delta_ev(f, t, z)), nm4(bh::wavelength_nm(f, t, z))),
            None => format!("bohr `{id}` (levels): Z = {zi}, E1 = {}", ev(bh::energy_ev(1, z))),
        },
        _ => {
            let (nm, nf, nl) = ser.unwrap_or_default();
            format!("bohr `{id}` ({nm}, {nl} lines): first line {} nm, limit {} nm", nm4(bh::wavelength_nm(nf + 1, nf, z)), nm4(bh::limit_nm(nf, z)))
        }
    };
    Ok(Outcome::new(summary).created(created).data(data))
}
