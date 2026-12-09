//! Physics toolset: `phys_astro`. Five modes, `kepler3` | `parallax` | `hr` | `hubble` | `blackbody`. Two cards: the picture of the
//! mode (the T-a log-log plot, the parallax triangle, the Hertzsprung-Russell diagram, the Hubble diagram, the Planck curves) and a
//! second card with a supporting figure (the planet table, d = 1/p, the spectral classes, the line shift, the Stefan bars)
//! above the readouts. The maths lives in `crate::physics::astro`.
use super::build::n;
use super::physics::*;
use super::physics_gauss::{fin, Card, Ctx};
use super::physics_lc::{dashed, dot, seg, sig3, P};
use super::physics_look::{auto_look, hide_world_scale, is_25d, put_plate_rect, CARD_TITLE_DROP};
use super::physics_semiconductor::{circle, curve, fillpoly, rectp, tick, Gr};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::astro as ast;
use crate::registry::ToolDef;
use crate::session::Session;
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use std::f64::consts::PI;

const C_P: &str = "#ef5350";
const C_N: &str = "#4dd0e1";
const C_MOVE: &str = "#ffd166";
const C_RUN: &str = "#ba68c8";
const C_GREEN: &str = "#66bb6a";
const C_BLUE: &str = "#64b5f6";
const C_WIRE: &str = "#9fb0c8";
const C_LIGHT: &str = "#e8eaed";
const MODES: [&str; 5] = ["kepler3", "parallax", "hr", "hubble", "blackbody"];
/// Spectral classes with the lower temperature bound (K) and a colour.
const CLASSES: [(&str, f64, &str); 7] = [("O", 30000.0, "#5c7cfa"), ("B", 10000.0, "#74a0ff"), ("A", 7500.0, "#cfe0ff"), ("F", 6000.0, "#fff1c9"), ("G", 5200.0, "#ffd166"), ("K", 3700.0, "#ff9e57"), ("M", 0.0, "#ef5350")];
/// Named stars: name, class, temperature K, luminosity in solar units.
const STARS: [(&str, &str, f64, f64); 5] = [("Betelgeuse", "M", 3500.0, 126000.0), ("Aldebaran", "K", 3900.0, 440.0), ("Sirius A", "A", 9940.0, 25.4), ("Sun", "G", 5772.0, 1.0), ("Sirius B", "DA", 25200.0, 0.056)];

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_astro", "physics", 2, "Astronomy, `mode` kepler3 | parallax | hr | hubble | blackbody. `kepler3` (default): T^2 proportional to a^3 for the eight planets (real data, a in AU and T in years) on a log-log plot with the slope 3/2 line, `planet` marked (default earth) and a table of a, T and T^2/a^3. `parallax`: stellar parallax with the Sun, the Earth in January and July, the star and the parallax angle p (not to scale) plus the log-log line d = 1/p with the star marked; `parallax` in arcsec (0.001 to 1, default 0.25). `hr`: the Hertzsprung-Russell diagram (temperature falling to the right, luminosity in solar units) with the main sequence, the giant branch, the supergiants, the white dwarfs and the Sun, plus the spectral classes O to M and five named stars; `temperature` (K, 2500 to 40000) and `luminosity` (solar units, 1e-4 to 1e6) mark another star (default the Sun). `hubble`: v = H0 d as a line with a galaxy marked at `distance` (Mpc, default 300) for `h0` (km/s/Mpc, 20 to 150, default 70), and the spectral line at `wavelength` (nm, default 656.3, H-alpha) shifted by z = delta lambda / lambda = v/c (refuses v above 0.3 c). `blackbody`: Planck curves for up to three `temperatures` (K, default 4500, 5778 and 7000) with the Wien peaks lambda_max T = 2.898e-3 m K marked and bars for the Stefan law sigma T^4 and L = 4 pi R^2 sigma T^4 for a star of `radius` (solar radii, default 1). Static layout, revealed over 0.8 s and held `hold` seconds (default 5); 2.5D card look by default, `style: \"flat\"` opts out. Refuses an unknown mode or planet, a value out of range and an option used in a mode that does not take it. Returns the mode and per mode: planet, a_au, t_yr, ratio, ratios, max_deviation (kepler3); parallax_arcsec, distance_pc, distance_ly (parallax); temperature_k, luminosity_lsun, radius_rsun, spectral_class, region (hr); h0, distance_mpc, velocity_km_s, z, observed_nm, delta_nm, z_relativistic, hubble_time_gyr (hubble); temperatures_k, peak_nm, flux_w_m2, luminosity_lsun (blackbody).", AstroArgs, r#"{"id":"astro","mode":"kepler3","planet":"mars"}"#, phys_astro)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AstroArgs {
    /// Id prefix (default `astro`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `kepler3` (default), `parallax`, `hr`, `hubble` or `blackbody`.
    pub mode: Option<String>,
    /// Planet to mark, mercury to neptune (kepler3 only; default earth).
    pub planet: Option<String>,
    /// Parallax angle in arcseconds, 0.001 to 1 (parallax only; default 0.25).
    pub parallax: Option<f64>,
    /// Surface temperature in kelvin, 2500 to 40000 (hr only; default the Sun).
    pub temperature: Option<f64>,
    /// Luminosity in solar units, 1e-4 to 1e6 (hr only; default the Sun).
    pub luminosity: Option<f64>,
    /// Hubble constant in km/s/Mpc, 20 to 150 (hubble only; default 70).
    pub h0: Option<f64>,
    /// Distance to the galaxy in Mpc (hubble only; default 300).
    pub distance: Option<f64>,
    /// Rest wavelength of the spectral line in nm, 100 to 2000 (hubble only; default 656.3).
    pub wavelength: Option<f64>,
    /// One to three temperatures in kelvin, 1000 to 40000 (blackbody only; default 4500, 5778, 7000).
    pub temperatures: Option<Vec<f64>>,
    /// Stellar radius in solar radii for the luminosity bars, 0.001 to 1000 (blackbody only; default 1).
    pub radius: Option<f64>,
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
    /// Seconds the finished picture stays after it appears (default 5).
    pub hold: Option<f64>,
}

type Dc = crate::session::Doc;

/// Shared layout (card px): the main view and the aux area of the side card.
struct Env {
    start: f64,
    vx0: f64,
    vy0: f64,
    vx1: f64,
    vy1: f64,
    aw0: f64,
    aw1: f64,
    ay0: f64,
    ay1: f64,
}

fn lg(v: f64) -> f64 {
    v.log10()
}
/// A label cell with an explicit alignment, marked like a tick label (the unit lint leaves it alone).
#[allow(clippy::too_many_arguments)]
fn cellw(c: &mut Ctx, d: &mut Dc, name: &str, text: &str, at: [String; 2], col: &str, align: &str, start: f64) -> Result<()> {
    let mut v = text_obj(&format!("{}_{name}", c.id), &c.wid.clone(), text, at, 17.0, col, align);
    v["label"] = json!("tick label");
    c.add(d, v, false, start).map(|_| ())
}
/// Left and bottom axes with tick labels. Tick positions are in the graph's own (already transformed) coordinates.
#[allow(clippy::too_many_arguments)]
fn frame(c: &mut Ctx, d: &mut Dc, cd: &Card, g: &Gr, tag: &str, xt: &[(f64, String)], yt: &[(f64, String)], xn: &str, yn: &str, start: f64) -> Result<()> {
    seg(c, d, cd, &format!("{tag}ax_x"), &[(g.x0, g.y0), (g.x1 + 10.0, g.y0)], C_WIRE, 3.0, start)?;
    seg(c, d, cd, &format!("{tag}ax_y"), &[(g.x0, g.y0), (g.x0, g.y1 + 10.0)], C_WIRE, 3.0, start)?;
    for (i, (v, s)) in xt.iter().enumerate() {
        let x = g.fx(*v);
        seg(c, d, cd, &format!("{tag}xt{i}"), &[(x, g.y0), (x, g.y0 - 7.0)], C_WIRE, 2.0, start)?;
        tick(c, d, &format!("{tag}xl{i}"), s, cd.pt(x, g.y0 - 34.0), "center", start)?;
    }
    for (i, (v, s)) in yt.iter().enumerate() {
        let y = g.fy(*v);
        seg(c, d, cd, &format!("{tag}yt{i}"), &[(g.x0, y), (g.x0 - 7.0, y)], C_WIRE, 2.0, start)?;
        tick(c, d, &format!("{tag}yl{i}"), s, cd.pt(g.x0 - 14.0, y - 4.0), "right", start)?;
    }
    tick(c, d, &format!("{tag}xn"), xn, cd.pt(g.x1, g.y0 - 64.0), "right", start)?;
    tick(c, d, &format!("{tag}yn"), yn, cd.pt(g.x0 + 10.0, g.y1 + 14.0), "left", start)
}
/// Tick list from plain values, each labelled with `sig3`.
fn plain(vs: &[f64]) -> Vec<(f64, String)> {
    vs.iter().map(|v| (*v, sig3(*v))).collect()
}
/// Log-axis tick list: `(log10 v, label)`.
fn logt(vs: &[f64]) -> Vec<(f64, String)> {
    vs.iter().map(|v| (lg(*v), sig3(*v))).collect()
}
/// A polyline through (T, L) star points on an HR graph (log-log).
#[allow(clippy::too_many_arguments)]
fn hr_line(c: &mut Ctx, d: &mut Dc, cd: &Card, g: &Gr, name: &str, pts: &[(f64, f64)], col: &str, w: f64, start: f64) -> Result<()> {
    let p: Vec<P> = pts.iter().map(|(t, l)| (g.fx(lg(*t)), g.fy(lg(*l)))).collect();
    seg(c, d, cd, name, &p, col, w, start)
}
/// 1, 2, 5 times a power of ten, at or above `x`.
fn nice_step(x: f64) -> f64 {
    let p = 10f64.powf(x.log10().floor());
    for m in [1.0, 2.0, 5.0, 10.0] {
        if m * p >= x * 0.999 {
            return m * p;
        }
    }
    10.0 * p
}
fn class_of(t: f64) -> &'static str {
    CLASSES.iter().find(|c| t >= c.1).map(|c| c.0).unwrap_or("M")
}
fn region_of(t: f64, l: f64) -> &'static str {
    let ms = ast::main_sequence_l(t);
    if l > 1e4 && t < 30000.0 && l > ms * 50.0 {
        "supergiant"
    } else if l > ms * 4.0 {
        "giant"
    } else if l < ms / 100.0 && t > 4000.0 {
        "white dwarf"
    } else if l < ms / 4.0 {
        "below the main sequence"
    } else {
        "main sequence"
    }
}
fn sci(v: f64) -> String {
    if (0.01..100000.0).contains(&v.abs()) {
        sig3(v)
    } else {
        let e = v.abs().log10().floor();
        format!("{}e{}", sig3(v / 10f64.powf(e)), e as i32)
    }
}

fn phys_astro(s: &mut Session, a: AstroArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "astro".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let hold = fin(a.hold.unwrap_or(5.0), "hold")?;
    if hold <= 0.0 {
        return Err(ToolError("hold must be positive".into()));
    }
    let mode = a.mode.clone().unwrap_or_else(|| "kepler3".into()).to_lowercase();
    if !MODES.contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (`kepler3`, `parallax`, `hr`, `hubble` or `blackbody`)")));
    }
    let only = |given: bool, name: &str, modes: &[&str]| -> Result<()> {
        if given && !modes.contains(&mode.as_str()) {
            return Err(ToolError(format!("{name} is for mode {} only", modes.iter().map(|m| format!("`{m}`")).collect::<Vec<_>>().join(" or "))));
        }
        Ok(())
    };
    only(a.planet.is_some(), "planet", &["kepler3"])?;
    only(a.parallax.is_some(), "parallax", &["parallax"])?;
    only(a.temperature.is_some(), "temperature", &["hr"])?;
    only(a.luminosity.is_some(), "luminosity", &["hr"])?;
    only(a.h0.is_some(), "h0", &["hubble"])?;
    only(a.distance.is_some(), "distance", &["hubble"])?;
    only(a.wavelength.is_some(), "wavelength", &["hubble"])?;
    only(a.temperatures.is_some(), "temperatures", &["blackbody"])?;
    only(a.radius.is_some(), "radius", &["blackbody"])?;

    let pname = a.planet.clone().unwrap_or_else(|| "earth".into()).to_lowercase();
    let pi = match ast::PLANETS.iter().position(|p| p.0.to_lowercase() == pname) {
        Some(i) => i,
        None => return Err(ToolError(format!("unknown planet `{pname}` (mercury, venus, earth, mars, jupiter, saturn, uranus or neptune)"))),
    };
    let par = fin(a.parallax.unwrap_or(0.25), "parallax")?;
    if !(0.001..=1.0).contains(&par) {
        return Err(ToolError("parallax must be 0.001 to 1 arcsec".into()));
    }
    let tk = fin(a.temperature.unwrap_or(5772.0), "temperature")?;
    let ls = fin(a.luminosity.unwrap_or(1.0), "luminosity")?;
    if !(2500.0..=40000.0).contains(&tk) || !(1e-4..=1e6).contains(&ls) {
        return Err(ToolError("temperature must be 2500 to 40000 K and luminosity 1e-4 to 1e6 solar units".into()));
    }
    let h0 = fin(a.h0.unwrap_or(70.0), "h0")?;
    let dist = fin(a.distance.unwrap_or(300.0), "distance")?;
    let lam0 = fin(a.wavelength.unwrap_or(656.3), "wavelength")?;
    if !(20.0..=150.0).contains(&h0) || dist <= 0.0 || !(100.0..=2000.0).contains(&lam0) {
        return Err(ToolError("h0 must be 20 to 150 km/s/Mpc, distance positive and wavelength 100 to 2000 nm".into()));
    }
    let vel = ast::hubble_velocity(h0, dist);
    let zh = vel / (ast::C / 1e3);
    if mode == "hubble" && zh > 0.3 {
        return Err(ToolError(format!("v = H0 d = {} km/s is above 0.3 c (z {}): use a smaller distance or H0", sig3(vel), sig3(zh))));
    }
    let temps = a.temperatures.clone().unwrap_or_else(|| vec![4500.0, 5778.0, 7000.0]);
    if temps.is_empty() || temps.len() > 3 || temps.iter().any(|t| !t.is_finite() || !(1000.0..=40000.0).contains(t)) {
        return Err(ToolError("temperatures needs one to three values of 1000 to 40000 K".into()));
    }
    let rad = fin(a.radius.unwrap_or(1.0), "radius")?;
    if !(0.001..=1000.0).contains(&rad) {
        return Err(ToolError("radius must be 0.001 to 1000 solar radii".into()));
    }

    // physics
    let (pa, pt) = (ast::PLANETS[pi].1, ast::PLANETS[pi].2);
    let ratios: Vec<f64> = ast::PLANETS.iter().map(|p| ast::kepler_ratio(p.1, p.2)).collect();
    let max_dev = ratios.iter().map(|r| (r - 1.0).abs()).fold(0.0, f64::max);
    let dpc = ast::parallax_distance_pc(par);
    let rsun = ast::radius_solar(ls, tk);
    let obs = lam0 * (1.0 + zh);
    let lum_of = |t: f64| ast::luminosity_w(rad * ast::R_SUN_M, t) / ast::L_SUN_W;
    let peaks: Vec<f64> = temps.iter().map(|t| ast::wien_peak_m(*t) * 1e9).collect();
    let mut data = json!({"mode": mode});
    match mode.as_str() {
        "kepler3" => {
            data["planet"] = json!(ast::PLANETS[pi].0);
            data["a_au"] = json!(pa);
            data["t_yr"] = json!(pt);
            data["ratio"] = json!(ratios[pi]);
            data["ratios"] = json!(ratios);
            data["max_deviation"] = json!(max_dev);
        }
        "parallax" => {
            data["parallax_arcsec"] = json!(par);
            data["distance_pc"] = json!(dpc);
            data["distance_ly"] = json!(dpc * ast::LY_PER_PC);
        }
        "hr" => {
            data["temperature_k"] = json!(tk);
            data["luminosity_lsun"] = json!(ls);
            data["radius_rsun"] = json!(rsun);
            data["spectral_class"] = json!(class_of(tk));
            data["region"] = json!(region_of(tk, ls));
        }
        "hubble" => {
            data["h0"] = json!(h0);
            data["distance_mpc"] = json!(dist);
            data["velocity_km_s"] = json!(vel);
            data["z"] = json!(zh);
            data["observed_nm"] = json!(obs);
            data["delta_nm"] = json!(obs - lam0);
            data["z_relativistic"] = json!(ast::z_relativistic(zh));
            data["hubble_time_gyr"] = json!(977.8 / h0);
        }
        _ => {
            data["temperatures_k"] = json!(temps);
            data["peak_nm"] = json!(peaks);
            data["flux_w_m2"] = json!(temps.iter().map(|t| ast::stefan_flux(*t)).collect::<Vec<_>>());
            data["luminosity_lsun"] = json!(temps.iter().map(|t| lum_of(*t)).collect::<Vec<_>>());
        }
    }

    // readouts
    let lines: Vec<(String, &str)> = match mode.as_str() {
        "kepler3" => vec![
            ("T² = k a³ (a in AU, T in years)".to_string(), C_LIGHT),
            (format!("{}: a = {} AU, T = {} yr", ast::PLANETS[pi].0, sig3(pa), sig3(pt)), C_RUN),
            (format!("ratio = {} (T² / a³)", sig3(ratios[pi])), C_MOVE),
            (format!("all eight within {}%", sig3((max_dev * 100.0 * 10.0).ceil() / 10.0)), C_GREEN),
            ("the log-log slope is 3/2".to_string(), C_P),
        ],
        "parallax" => vec![
            (format!("p = {} arcsec", sig3(par)), C_RUN),
            (format!("d = 1/p = {} pc", sig3(dpc)), C_MOVE),
            (format!("= {} ly", sig3(dpc * ast::LY_PER_PC)), C_GREEN),
            ("1 pc: where 1 AU subtends 1 arcsec".to_string(), C_LIGHT),
            ("baseline: two views six months apart".to_string(), C_P),
        ],
        "hr" => vec![
            (format!("T = {} K, class {}", sig3(tk), class_of(tk)), C_RUN),
            (format!("L = {} solar", sci(ls)), C_MOVE),
            (format!("R = {} solar radii", sig3(rsun)), C_GREEN),
            (region_of(tk, ls).to_string(), C_LIGHT),
            ("L = 4π R² σ T⁴".to_string(), C_P),
        ],
        "hubble" => vec![
            (format!("H0 = {} km/s/Mpc, d = {} Mpc", sig3(h0), sig3(dist)), C_LIGHT),
            (format!("v = H0 d = {} km/s", sig3(vel)), C_MOVE),
            (format!("redshift = {} (Δλ / λ = v / c)", sig3(zh)), C_RUN),
            (format!("observed {} nm (rest {} nm)", sig3(obs), sig3(lam0)), C_GREEN),
            (format!("age scale 1/H0 = {} Gyr", sig3(977.8 / h0)), C_P),
        ],
        _ => {
            let mut v = vec![("Wien: λmax T = 2.898e-3 m K".to_string(), C_LIGHT)];
            let cols = [C_P, C_MOVE, C_BLUE];
            let mut order: Vec<usize> = (0..temps.len()).collect();
            order.sort_by(|x, y| temps[*x].partial_cmp(&temps[*y]).unwrap());
            for (k, i) in order.iter().enumerate() {
                v.push((format!("{} K: peak {} nm", sig3(temps[*i]), sig3(peaks[*i])), cols[k + 3 - temps.len()]));
            }
            v.push(("Stefan: P/A = σ T⁴".to_string(), C_GREEN));
            v.push((format!("L = 4π R² σ T⁴, R = {} solar", sig3(rad)), C_RUN));
            v
        }
    };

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
            return Err(ToolError(format!("the drawing area ({} by {} px) is too small for the picture and readouts (needs at least 760 by 430 px): enlarge `rect` or `size`", (rw * wd.sx).round(), (rh * wd.sy).round())));
        }
        hide_world_scale(d, &wid);
        let gx = 14.0 / wd.sx;
        let split = rc_[0] + 0.5 * rw;
        let mk = |r: [f64; 4]| Card { r, sx: wd.sx, sy: wd.sy };
        let pc = mk([rc_[0], rc_[1], split - gx / 2.0, rc_[3]]);
        let gc = mk([split + gx / 2.0, rc_[1], rc_[2], rc_[3]]);
        let mut c = Ctx { id: id.clone(), wid: wid.clone(), created: vec![] };
        for (nm, cd) in [("main", pc), ("side", gc)] {
            let pid = format!("plate_{id}_{nm}");
            if look {
                put_plate_rect(d, &pid, &wid, &wd, cd.r, start, &mut c.created)?;
            } else {
                let p = cd.r;
                let q4 = vec![[n(p[0]), n(p[1])], [n(p[2]), n(p[1])], [n(p[2]), n(p[3])], [n(p[0]), n(p[3])]];
                c.add(d, json!({"id": pid, "label": "panel", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 2, "points": q4}), true, start)?;
            }
        }
        let titles = match mode.as_str() {
            "kepler3" => ("Kepler's third law: T² ∝ a³", "The eight planets"),
            "parallax" => ("Stellar parallax (not to scale)", "Distance from the parallax"),
            "hr" => ("Hertzsprung–Russell diagram", "Spectral classes and named stars"),
            "hubble" => ("Hubble's law: v = H0 d", "Redshift of a spectral line"),
            _ => ("Black-body spectra", "Stefan's law: total power"),
        };
        c.text(d, "title", titles.0, pc.pt(16.0, pc.h() - CARD_TITLE_DROP), C_TEXT, "left", start)?;
        c.text(d, "s_title", titles.1, gc.pt(16.0, gc.h() - CARD_TITLE_DROP), C_TEXT, "left", start)?;
        let ro_h = lines.len() as f64 * 30.0 + 14.0;
        for (i, (txt, colr)) in lines.iter().enumerate() {
            c.text(d, &format!("rd{}", i + 1), txt, gc.pt(18.0, ro_h - 30.0 - 30.0 * i as f64), colr, "left", start)?;
        }
        let (aw0, aw1, ay0, ay1) = (18.0, gc.w() - 18.0, ro_h + 8.0, gc.h() - 48.0);
        fillpoly(&mut c, d, &gc, "aux", &rectp(aw0, ay0, aw1, ay1), "#0b1224", 0.9, 1.5, start)?;
        let (vx0, vy0, vx1, vy1) = (18.0, 18.0, pc.w() - 18.0, pc.h() - 48.0);
        fillpoly(&mut c, d, &pc, "view", &rectp(vx0, vy0, vx1, vy1), "#0b1224", 0.9, 1.5, start)?;
        let e = Env { start, vx0, vy0, vx1, vy1, aw0, aw1, ay0, ay1 };

        match mode.as_str() {
            "kepler3" => kepler3(&mut c, d, &pc, &gc, &e, pi, ratios.as_slice())?,
            "parallax" => parallax(&mut c, d, &pc, &gc, &e, par)?,
            "hr" => hr(&mut c, d, &pc, &gc, &e, tk, ls, a.temperature.is_some() || a.luminosity.is_some())?,
            "hubble" => hubble(&mut c, d, &pc, &gc, &e, (h0, dist, lam0, zh, obs))?,
            _ => blackbody(&mut c, d, &pc, &gc, &e, &temps, rad, &lum_of)?,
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
    let summary = match mode.as_str() {
        "kepler3" => format!("Kepler III `{id}`: {} a = {} AU, T = {} yr, T²/a³ = {}", ast::PLANETS[pi].0, sig3(pa), sig3(pt), sig3(ratios[pi])),
        "parallax" => format!("Parallax `{id}`: p = {} arcsec, d = {} pc", sig3(par), sig3(dpc)),
        "hr" => format!("HR diagram `{id}`: {} K, {} solar, {}", sig3(tk), sci(ls), region_of(tk, ls)),
        "hubble" => format!("Hubble `{id}`: d = {} Mpc, v = {} km/s, z = {}", sig3(dist), sig3(vel), sig3(zh)),
        _ => format!("Black body `{id}`: {} K", temps.iter().map(|t| sig3(*t)).collect::<Vec<_>>().join(", ")),
    };
    Ok(Outcome::new(summary).created(created).data(data))
}

fn kepler3(c: &mut Ctx, d: &mut Dc, pc: &Card, gc: &Card, e: &Env, pi: usize, ratios: &[f64]) -> Result<()> {
    let st = e.start;
    let g = Gr { x0: 96.0, x1: e.vx1 - 30.0, y0: 92.0, y1: e.vy1 - 40.0, a: -1.0, b: 2.1, ya: -1.5, yb: 2.7 };
    frame(c, d, pc, &g, "g", &logt(&[0.5, 1.0, 2.0, 5.0, 10.0, 30.0]), &logt(&[0.1, 0.3, 1.0, 3.0, 10.0, 30.0, 100.0, 300.0]), "a (AU)", "T (years)", st)?;
    curve(c, d, pc, &g, "line", &|x| 1.5 * x, C_BLUE, 4.0, st)?;
    for (i, p) in ast::PLANETS.iter().enumerate() {
        let at = (g.fx(lg(p.1)), g.fy(lg(p.2)));
        dot(c, d, pc, &format!("p{i}"), at, if i == pi { C_RUN } else { C_MOVE }, st)?;
        let (dx, dy, al) = if i % 2 == 0 { (16.0, -26.0, "left") } else { (-16.0, 26.0, "right") };
        c.chip(d, &format!("n{i}"), pc, p.0, at.0 + dx, at.1 + dy, al, if i == pi { C_RUN } else { C_MOVE }, st)?;
    }
    // the table
    let top = e.ay1 - 34.0;
    let rh = ((top - e.ay0 - 14.0) / 9.0).clamp(18.0, 34.0);
    let cols = [e.aw0 + 18.0, e.aw0 + (e.aw1 - e.aw0) * 0.50, e.aw0 + (e.aw1 - e.aw0) * 0.70, e.aw1 - 18.0];
    for (k, h) in ["Planet", "a (AU)", "T (yr)", "T²/a³"].iter().enumerate() {
        cellw(c, d, &format!("h{k}"), h, gc.pt(cols[k], top), C_LIGHT, if k == 0 { "left" } else { "right" }, st)?;
    }
    for (i, p) in ast::PLANETS.iter().enumerate() {
        let y = top - rh * (i as f64 + 1.0) - 6.0;
        let col = if i == pi { C_RUN } else { C_MUTED };
        cellw(c, d, &format!("r{i}c0"), p.0, gc.pt(cols[0], y), col, "left", st)?;
        for (k, v) in [sig3(p.1), sig3(p.2), format!("{:.3}", ratios[i])].iter().enumerate() {
            cellw(c, d, &format!("r{i}c{}", k + 1), v, gc.pt(cols[k + 1], y), col, "right", st)?;
        }
    }
    Ok(())
}

fn parallax(c: &mut Ctx, d: &mut Dc, pc: &Card, gc: &Card, e: &Env, par: f64) -> Result<()> {
    let st = e.start;
    let (vw, vh) = (e.vx1 - e.vx0, e.vy1 - e.vy0);
    // the drawn angle grows with log p, so a smaller parallax draws a narrower triangle
    let th = (7.0 + 23.0 * (lg(par) + 3.0) / 3.0).to_radians();
    let hs = 0.42 * vh;
    let r = (hs * th.tan()).min(0.4 * vw);
    let sun = (e.vx0 + vw / 2.0, e.vy0 + r + 70.0);
    let star = (sun.0, sun.1 + hs);
    let yb = e.vy1 - 46.0;
    let (e1, e2) = ((sun.0 - r, sun.1), (sun.0 + r, sun.1));
    // orbit, then the Sun and the two Earths
    seg(c, d, pc, "orbit", &circle(sun.0, sun.1, r).into_iter().chain(std::iter::once((sun.0 + r, sun.1))).collect::<Vec<_>>(), C_WIRE, 2.0, st)?;
    fillpoly(c, d, pc, "sun", &circle(sun.0, sun.1, 11.0), C_MOVE, 0.9, 2.0, st)?;
    fillpoly(c, d, pc, "e1", &circle(e1.0, e1.1, 7.0), C_BLUE, 0.9, 2.0, st)?;
    fillpoly(c, d, pc, "e2", &circle(e2.0, e2.1, 7.0), C_GREEN, 0.9, 2.0, st)?;
    // the background strip with the two apparent positions
    seg(c, d, pc, "bg", &[(e.vx0 + 20.0, yb), (e.vx1 - 20.0, yb)], C_WIRE, 2.0, st)?;
    for (k, ex) in [e1, e2].iter().enumerate() {
        let t = (yb - ex.1) / (star.1 - ex.1);
        let xb = ex.0 + (star.0 - ex.0) * t;
        let col = if k == 0 { C_BLUE } else { C_GREEN };
        seg(c, d, pc, &format!("ray{k}"), &[*ex, (xb, yb)], col, 3.0, st)?;
        dot(c, d, pc, &format!("bgd{k}"), (xb, yb), col, st)?;
        c.chip(d, &format!("bgl{k}"), pc, if k == 0 { "January view" } else { "July view" }, xb + if k == 0 { -6.0 } else { 6.0 }, yb + 30.0, if k == 0 { "left" } else { "right" }, col, st)?;
    }
    dashed(c, d, pc, "base", &[sun, star], C_MUTED, st)?;
    dashed(c, d, pc, "diam", &[(e1.0, e1.1), (e2.0, e2.1)], C_MUTED, st)?;
    dot(c, d, pc, "star", star, C_P, st)?;
    c.chip(d, "star_l", pc, "star", star.0 + 20.0, star.1 - 8.0, "left", C_P, st)?;
    c.chip(d, "sun_l", pc, "Sun", sun.0 + 14.0, sun.1 - 28.0, "left", C_MOVE, st)?;
    c.chip(d, "e1_l", pc, "Earth Jan", e1.0 - 10.0, e1.1 + 30.0, "right", C_BLUE, st)?;
    c.chip(d, "e2_l", pc, "Earth Jul", e2.0 + 10.0, e2.1 + 30.0, "left", C_GREEN, st)?;
    c.chip(d, "au_l", pc, "orbit radius 1 AU", sun.0, sun.1 - r - 34.0, "center", C_LIGHT, st)?;
    // the angle p at the star, between the Sun line and the July line
    let ang0 = -PI / 2.0;
    let arc: Vec<P> = (0..=10).map(|i| (star.0 + 70.0 * (ang0 + th * i as f64 / 10.0).cos(), star.1 + 70.0 * (ang0 + th * i as f64 / 10.0).sin())).collect();
    seg(c, d, pc, "arc", &arc, C_RUN, 3.0, st)?;
    c.chip(d, "p_l", pc, "p", star.0 + 100.0 * (ang0 + th / 2.0).cos() + 6.0, star.1 + 100.0 * (ang0 + th / 2.0).sin(), "left", C_RUN, st)?;
    // d = 1/p, log-log
    let g = Gr { x0: e.aw0 + 80.0, x1: e.aw1 - 30.0, y0: e.ay0 + 74.0, y1: e.ay1 - 44.0, a: -3.0, b: 0.0, ya: 0.0, yb: 3.0 };
    frame(c, d, gc, &g, "z", &logt(&[0.001, 0.01, 0.1, 1.0]), &logt(&[1.0, 10.0, 100.0, 1000.0]), "p (arcsec)", "d (pc)", st)?;
    curve(c, d, gc, &g, "dp", &|x| -x, C_MOVE, 4.0, st)?;
    let at = (g.fx(lg(par)), g.fy(-lg(par)));
    dashed(c, d, gc, "m_x", &[(at.0, g.y0), at], C_MUTED, st)?;
    dashed(c, d, gc, "m_y", &[(g.x0, at.1), at], C_MUTED, st)?;
    dot(c, d, gc, "m_dot", at, C_RUN, st)?;
    c.chip(d, "m_lbl", gc, &format!("{} pc", sig3(1.0 / par)), at.0 + 18.0, at.1 + 28.0, "left", C_RUN, st)?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn hr(c: &mut Ctx, d: &mut Dc, pc: &Card, gc: &Card, e: &Env, tk: f64, ls: f64, marked: bool) -> Result<()> {
    let st = e.start;
    let g = Gr { x0: 110.0, x1: e.vx1 - 30.0, y0: 92.0, y1: e.vy1 - 40.0, a: lg(40000.0), b: lg(2000.0), ya: -4.5, yb: 6.7 };
    frame(c, d, pc, &g, "g", &logt(&[30000.0, 10000.0, 4000.0]), &(-4..=6).step_by(2).map(|k| (k as f64, sci(10f64.powi(k)))).collect::<Vec<_>>(), "temperature (K)", "L (solar)", st)?;
    let ms: Vec<(f64, f64)> = (0..=40).map(|i| 2800.0 * (40000.0f64 / 2800.0).powf(i as f64 / 40.0)).map(|t| (t, ast::main_sequence_l(t))).collect();
    hr_line(c, d, pc, &g, "ms", &ms, C_BLUE, 7.0, st)?;
    hr_line(c, d, pc, &g, "gi", &[(5500.0, 3.0), (5000.0, 20.0), (4500.0, 100.0), (3800.0, 500.0), (3300.0, 1500.0)], C_P, 7.0, st)?;
    hr_line(c, d, pc, &g, "sg", &[(3400.0, 1.2e5), (4500.0, 1.5e5), (7000.0, 2e5), (12000.0, 2.5e5), (22000.0, 3e5)], C_RUN, 7.0, st)?;
    let wd: Vec<(f64, f64)> = (0..=10).map(|i| 4500.0 + 23000.0 * i as f64 / 10.0).map(|t| (t, 1e-4 * (t / ast::T_SUN).powi(4))).collect();
    hr_line(c, d, pc, &g, "wd", &wd, C_N, 7.0, st)?;
    let pt = |t: f64, l: f64| (g.fx(lg(t)), g.fy(lg(l)));
    let m = pt(15000.0, ast::main_sequence_l(15000.0));
    c.chip(d, "ms_l", pc, "Main sequence", m.0 + 14.0, m.1 + 28.0, "left", C_BLUE, st)?;
    let q = pt(4200.0, 250.0);
    c.chip(d, "gi_l", pc, "Giants", q.0 + 16.0, q.1, "left", C_P, st)?;
    let q = pt(9000.0, 2e5);
    c.chip(d, "sg_l", pc, "Supergiants", q.0, q.1 + 34.0, "left", C_RUN, st)?;
    let q = pt(27000.0, 1e-4 * (27000.0f64 / ast::T_SUN).powi(4));
    c.chip(d, "wd_l", pc, "White dwarf", g.x0 + 6.0, q.1 + 34.0, "left", C_N, st)?;
    let sun = pt(ast::T_SUN, 1.0);
    dot(c, d, pc, "sun", sun, C_MOVE, st)?;
    c.chip(d, "sun_l", pc, "Sun", sun.0 - 18.0, sun.1 - 44.0, "right", C_MOVE, st)?;
    if marked {
        let q = pt(tk, ls);
        dot(c, d, pc, "star", q, C_GREEN, st)?;
        c.chip(d, "star_l", pc, "star", q.0, q.1 - 32.0, "center", C_GREEN, st)?;
    }
    // spectral classes
    let bw = (e.aw1 - e.aw0 - 28.0) / 7.0;
    let (by0, by1) = (e.ay1 - 54.0, e.ay1 - 14.0);
    let here = class_of(tk);
    for (i, cl) in CLASSES.iter().enumerate() {
        let x0 = e.aw0 + 14.0 + bw * i as f64;
        let on = marked && cl.0 == here;
        fillpoly(c, d, gc, &format!("cl{i}"), &rectp(x0 + 2.0, by0, x0 + bw - 2.0, by1), cl.2, if on { 0.75 } else { 0.28 }, 2.5, st)?;
        cellw(c, d, &format!("cn{i}"), cl.0, gc.pt(x0 + bw / 2.0, by0 + 14.0), C_LIGHT, "center", st)?;
        cellw(c, d, &format!("ct{i}"), &(if cl.1 > 0.0 { sig3(cl.1 / 1000.0) } else { "2.4".to_string() }), gc.pt(x0 + bw / 2.0, by0 - 22.0), C_MUTED, "center", st)?;
    }
    // named stars
    let cols = [e.aw0 + 18.0, e.aw0 + (e.aw1 - e.aw0) * 0.50, e.aw0 + (e.aw1 - e.aw0) * 0.68, e.aw1 - 18.0];
    let top = by0 - 56.0;
    for (k, h) in ["Star", "class", "T (K)", "L (sun)"].iter().enumerate() {
        cellw(c, d, &format!("h{k}"), h, gc.pt(cols[k], top), C_LIGHT, if k == 0 { "left" } else { "right" }, st)?;
    }
    let rh = ((top - e.ay0 - 26.0) / 5.0).clamp(18.0, 34.0);
    for (i, s) in STARS.iter().enumerate() {
        let y = top - rh * (i as f64 + 1.0);
        cellw(c, d, &format!("s{i}a"), s.0, gc.pt(cols[0], y), C_MUTED, "left", st)?;
        cellw(c, d, &format!("s{i}b"), s.1, gc.pt(cols[1], y), C_MUTED, "right", st)?;
        cellw(c, d, &format!("s{i}c"), &sig3(s.2), gc.pt(cols[2], y), C_MUTED, "right", st)?;
        cellw(c, d, &format!("s{i}d"), &sci(s.3), gc.pt(cols[3], y), C_MUTED, "right", st)?;
    }
    Ok(())
}

fn vel_of(h0: f64, d: f64) -> f64 {
    ast::hubble_velocity(h0, d)
}

fn hubble(c: &mut Ctx, d: &mut Dc, pc: &Card, gc: &Card, e: &Env, p: (f64, f64, f64, f64, f64)) -> Result<()> {
    let (h0, dist, lam0, _, obs) = p;
    let st = e.start;
    let dmax = nice_step(dist * 1.3 / 3.0) * 3.0;
    let vmax_raw = h0 * dmax;
    let vs = nice_step(vmax_raw / 4.0);
    let vmax = vs * (vmax_raw / vs).ceil();
    let g = Gr { x0: 110.0, x1: e.vx1 - 30.0, y0: 92.0, y1: e.vy1 - 40.0, a: 0.0, b: dmax, ya: 0.0, yb: vmax };
    let xt: Vec<f64> = (0..=3).map(|k| dmax / 3.0 * k as f64).collect();
    let yt: Vec<f64> = (0..=((vmax / vs).round() as i32)).map(|k| vs * k as f64).collect();
    frame(c, d, pc, &g, "g", &plain(&xt), &plain(&yt), "d (Mpc)", "v (km/s)", st)?;
    curve(c, d, pc, &g, "line", &|x| h0 * x, C_BLUE, 5.0, st)?;
    let at = (g.fx(dist), g.fy(h0 * dist));
    dashed(c, d, pc, "m_x", &[(at.0, g.y0), at], C_MUTED, st)?;
    dashed(c, d, pc, "m_y", &[(g.x0, at.1), at], C_MUTED, st)?;
    dot(c, d, pc, "m_dot", at, C_RUN, st)?;
    c.chip(d, "m_v", pc, &format!("v = {} km/s", sig3(vel_of(h0, dist))), g.x0 + 8.0, at.1 + 90.0, "left", C_RUN, st)?;
    if (at.0 - g.x0) / (g.x1 - g.x0) >= 0.59 {
        c.chip(d, "m_d", pc, &format!("d = {} Mpc", sig3(dist)), at.0 - 8.0, g.y0 + 24.0, "right", C_RUN, st)?;
    } else {
        c.chip(d, "m_d", pc, &format!("d = {} Mpc", sig3(dist)), at.0 + 8.0, g.y0 + 24.0, "left", C_RUN, st)?;
    }
    let end = (g.fx(dmax), g.fy(h0 * dmax).min(g.y1));
    c.chip(d, "slope", pc, "v = H0 d", end.0 - 14.0, end.1 + 26.0, "right", C_BLUE, st)?;
    // the spectral line
    let (l0, l1) = (lam0 * 0.6, lam0 * 1.4);
    let step = nice_step((l1 - l0) / 4.0);
    let ws = Gr { x0: e.aw0 + 40.0, x1: e.aw1 - 40.0, y0: e.ay0 + 90.0, y1: e.ay1 - 90.0, a: l0, b: l1, ya: 0.0, yb: 1.0 };
    fillpoly(c, d, gc, "strip", &rectp(ws.x0, ws.y0 + 40.0, ws.x1, ws.y1 - 20.0), "#1a2744", 0.9, 2.0, st)?;
    seg(c, d, gc, "wax", &[(ws.x0, ws.y0), (ws.x1, ws.y0)], C_WIRE, 3.0, st)?;
    let mut tv = (l0 / step).ceil() * step;
    let mut k = 0;
    while tv <= l1 {
        let x = ws.fx(tv);
        seg(c, d, gc, &format!("wt{k}"), &[(x, ws.y0), (x, ws.y0 - 7.0)], C_WIRE, 2.0, st)?;
        tick(c, d, &format!("wl{k}"), &sig3(tv), gc.pt(x, ws.y0 - 34.0), "center", st)?;
        tv += step;
        k += 1;
    }
    tick(c, d, "wn", "wavelength (nm)", gc.pt(ws.x1, ws.y0 - 64.0), "right", st)?;
    let (xr, xo) = (ws.fx(lam0), ws.fx(obs));
    let (sy0, sy1) = (ws.y0 + 40.0, ws.y1 - 20.0);
    seg(c, d, gc, "rest", &[(xr, sy0), (xr, sy1)], C_N, 5.0, st)?;
    seg(c, d, gc, "obs", &[(xo, sy0), (xo, sy1)], C_P, 5.0, st)?;
    c.chip(d, "rest_l", gc, &format!("rest {} nm", sig3(lam0)), xr + 6.0, sy1 + 34.0, "right", C_N, st)?;
    let right = (xo - ws.x0) / (ws.x1 - ws.x0) > 0.5;
    let (ox, oal) = if right { (xo + 6.0, "right") } else { (xo - 6.0, "left") };
    c.chip(d, "obs_l", gc, &format!("observed {} nm", sig3(obs)), ox, sy1 + 76.0, oal, C_P, st)?;
    if (xo - xr).abs() > 14.0 {
        c.arrow(d, "shift", gc, ((xr + 3.0).min(xo), (sy0 + sy1) / 2.0), (xo - 3.0, (sy0 + sy1) / 2.0), C_MOVE, st)?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn blackbody(c: &mut Ctx, d: &mut Dc, pc: &Card, gc: &Card, e: &Env, temps: &[f64], rad: f64, lum_of: &dyn Fn(f64) -> f64) -> Result<()> {
    let st = e.start;
    let (tmax, tmin) = (temps.iter().cloned().fold(0.0, f64::max), temps.iter().cloned().fold(f64::MAX, f64::min));
    let need = 2.6 * ast::wien_peak_m(tmin) * 1e9;
    let steps = [1000.0, 1500.0, 2000.0, 3000.0, 4000.0, 5000.0, 6000.0, 8000.0, 10000.0, 15000.0, 20000.0, 30000.0];
    let xmax = steps.iter().copied().find(|s| *s >= need).unwrap_or(30000.0);
    let norm = ast::planck(ast::wien_peak_m(tmax), tmax);
    let g = Gr { x0: 96.0, x1: e.vx1 - 30.0, y0: 92.0, y1: e.vy1 - 40.0, a: 0.0, b: xmax, ya: 0.0, yb: 1.3 };
    let xt: Vec<f64> = (0..=4).map(|k| xmax / 4.0 * k as f64).collect();
    frame(c, d, pc, &g, "g", &plain(&xt), &plain(&[0.0, 0.5, 1.0]), "wavelength (nm)", "relative intensity", st)?;
    // the visible band
    let (v0, v1) = (380.0f64.min(xmax), 750.0f64.min(xmax));
    fillpoly(c, d, pc, "vis", &rectp(g.fx(v0), g.y0, g.fx(v1), g.y1), C_LIGHT, 0.08, 1.0, st)?;
    c.chip(d, "vis_l", pc, "visible light", g.fx(v1) + 10.0, g.y1 - 14.0, "left", C_LIGHT, st)?;
    let cols = [C_P, C_MOVE, C_BLUE];
    let mut order: Vec<usize> = (0..temps.len()).collect();
    order.sort_by(|x, y| temps[*x].partial_cmp(&temps[*y]).unwrap());
    // the Wien locus through the peaks
    let loc: Vec<P> = (0..=60).map(|i| tmin * 0.8 * (tmax * 1.15 / (tmin * 0.8)).powf(i as f64 / 60.0)).map(|t| (ast::wien_peak_m(t) * 1e9, ast::planck(ast::wien_peak_m(t), t) / norm)).filter(|p| p.1 <= g.yb && p.0 <= xmax).map(|p| (g.fx(p.0), g.fy(p.1))).collect();
    if loc.len() >= 2 {
        dashed(c, d, pc, "wien", &loc, C_MUTED, st)?;
    }
    for (k, i) in order.iter().enumerate() {
        let t = temps[*i];
        let col = cols[k + 3 - temps.len()];
        curve(c, d, pc, &g, &format!("pl{k}_"), &|x| ast::planck(x * 1e-9, t) / norm, col, 4.5, st)?;
        let lp = ast::wien_peak_m(t) * 1e9;
        let at = (g.fx(lp), g.fy(ast::planck(lp * 1e-9, t) / norm));
        dot(c, d, pc, &format!("pk{k}"), at, col, st)?;
        c.chip(d, &format!("pk_l{k}"), pc, &format!("{} K", sig3(t)), g.x1, g.y1 - 60.0 - 34.0 * (temps.len() - 1 - k) as f64, "right", col, st)?;
    }
    // Stefan bars
    let fl: Vec<f64> = order.iter().map(|i| ast::stefan_flux(temps[*i])).collect();
    let fmax = fl.iter().cloned().fold(0.0, f64::max);
    let nb = temps.len() as f64;
    let slot = (e.aw1 - e.aw0 - 20.0) / nb;
    let (b0, b1) = (e.ay0 + 44.0, e.ay1 - 92.0);
    seg(c, d, gc, "base", &[(e.aw0 + 10.0, b0), (e.aw1 - 10.0, b0)], C_WIRE, 3.0, st)?;
    for (k, i) in order.iter().enumerate() {
        let col = cols[k + 3 - temps.len()];
        let xc = e.aw0 + 10.0 + slot * (k as f64 + 0.5);
        let h = (b1 - b0) * fl[k] / fmax;
        fillpoly(c, d, gc, &format!("bar{k}"), &rectp(xc - 40.0, b0, xc + 40.0, b0 + h), col, 0.55, 3.0, st)?;
        cellw(c, d, &format!("bt{k}"), &format!("{} K", sig3(temps[*i])), gc.pt(xc, b0 - 30.0), col, "center", st)?;
        cellw(c, d, &format!("bv{k}"), &sig3(fl[k] / 1e6), gc.pt(xc, b0 + h + 40.0), col, "center", st)?;
        cellw(c, d, &format!("bl{k}"), &format!("L {}", sci(lum_of(temps[*i]))), gc.pt(xc, b0 + h + 14.0), col, "center", st)?;
    }
    cellw(c, d, "cap", "power MW/m2, L in solar units", gc.pt(e.aw0 + 14.0, e.ay1 - 18.0), C_MUTED, "left", st)?;
    let _ = rad;
    Ok(())
}
