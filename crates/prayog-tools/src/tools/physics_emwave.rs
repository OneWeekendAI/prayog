//! Physics toolset: `phys_emwave`. A plane electromagnetic wave in 3D (the `geom3d` camera): E along y, B along z, both travelling
//! along +x, in phase and at right angles, animated by one phase tracker. Linear or circular polarisation. Readouts c = E0/B0,
//! lambda, f, c = f lambda and the intensity I = 1/2 c eps0 E0^2; a TeX card with Maxwell's four equations. The maths lives in
//! `crate::physics::emwave`. Three cards: the picture (no world axes), the readouts and the equations.
use super::build::n;
use super::physics::*;
use super::physics_gauss::{fin, Card, Ctx};
use super::physics_look::{auto_look, hide_world_scale, is_25d, put_plate_rect, CARD_TITLE_DROP};
use crate::geom3d::{Camera, Projection, Vec3, Viewport};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::emwave as em;
use crate::registry::ToolDef;
use crate::session::Session;
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

const C_E: &str = "#ff7043";
const C_B: &str = "#4fc3f7";
const C_K: &str = "#e8eaed";
const TEX: [(&str, &str, &str); 4] = [
    ("Gauss, electric", r"\nabla\cdot\mathbf{E}=\frac{\rho}{\varepsilon_0}", "E"),
    ("Gauss, magnetic", r"\nabla\cdot\mathbf{B}=0", "B"),
    ("Faraday", r"\nabla\times\mathbf{E}=-\frac{\partial\mathbf{B}}{\partial t}", "E"),
    ("Ampere-Maxwell", r"\nabla\times\mathbf{B}=\mu_0\mathbf{J}+\mu_0\varepsilon_0\frac{\partial\mathbf{E}}{\partial t}", "B"),
];
/// Drawn wavelength and amplitude in picture units (the real wave is only the readouts: the picture is schematic).
const LAM_D: f64 = 4.0;
const LEN_D: f64 = 10.0;
const AMP_D: f64 = 1.7;
/// Phase at which the picture starts (so the first frame already shows crests and troughs).
const PHASE0: f64 = 0.9;

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_emwave", "physics", 2, "A plane electromagnetic wave in 3D, travelling along +x in vacuum: the electric field E along y (orange) and the magnetic field B along z (blue) as sinusoids in phase and at right angles to each other and to the direction of travel, with translucent sheets and field stems, animated as the phase runs (slow motion: the picture shows a few wavelengths whatever the real size; the numbers are real). Give the wavelength `wavelength` (m) or the frequency `frequency` (Hz), not both (default frequency 100 MHz, lambda about 3 m), and the electric amplitude `e0` (V/m, default 100). `polarisation`: `linear` (default; E along y, B along z) or `circular` (E and B rotate about the x axis as helices, B = x_hat x E / c, a quarter turn apart). Readouts E0, B0 = E0/c, c = E0/B0, lambda, f, c = f lambda, the intensity I = 1/2 c eps0 E0^2 (circular: c eps0 E0^2, two perpendicular linear waves) and the band of the spectrum; a card of Maxwell's four equations in TeX (and c = 1 / sqrt(mu0 eps0) in vacuum). Static layout with an animated phase for `hold` seconds (default 6, `periods` default 2 cycles); 2.5D card look by default, `style: \"flat\"` opts out. Refuses a non-positive amplitude, wavelength, frequency, periods or hold, both wavelength and frequency, a value outside 1e-15 to 1e8 m, and an unknown polarisation. Returns e0, b0, c_ratio (E0/B0), wavelength, frequency, period, k, omega, f_lambda, c_from_constants, intensity, band, polarisation and the unit vectors e_dir, b_dir, k_dir.", EmwaveArgs, r#"{"id":"em","frequency":100000000,"e0":100}"#, phys_emwave)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EmwaveArgs {
    /// Id prefix (default `em`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// Wavelength in metres (1e-15 to 1e8). Not together with `frequency`.
    pub wavelength: Option<f64>,
    /// Frequency in Hz (default 1e8). Not together with `wavelength`.
    pub frequency: Option<f64>,
    /// Electric field amplitude E0 in V/m (default 100).
    pub e0: Option<f64>,
    /// `linear` (default) or `circular`.
    pub polarisation: Option<String>,
    /// Cycles of the phase animation (default 2, 0.25 to 20).
    pub periods: Option<f64>,
    /// Drawing area `[x_min, y_min, x_max, y_max]` in world metres (default: inset in the world).
    pub rect: Option<[f64; 4]>,
    /// Drawing area `[width, height]` in metres, centred in the world (instead of `rect`).
    pub size: Option<[f64; 2]>,
    /// Look: `2.5d` (default; inherits the world's `style`) or `flat`.
    pub style: Option<String>,
    /// Fade every object this tool created out over 0.45 s after the hold (default false).
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline); the animation starts 0.8 s later.
    pub start: Option<f64>,
    /// Seconds the animation runs (default 6).
    pub hold: Option<f64>,
}

/// `v` to `k` significant digits, no trailing zeros.
pub(super) fn sig(v: f64, k: i32) -> String {
    if v == 0.0 {
        return "0".into();
    }
    let dec = ((k - 1) as f64 - v.abs().log10().floor()).clamp(0.0, 9.0) as usize;
    let s = format!("{v:.dec$}");
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
}
/// A plain number for 0.01 to 100000, else `1.327e1` style.
pub(super) fn num(v: f64) -> String {
    if (0.01..1e5).contains(&v.abs()) { sig(v, 4) } else { sci4(v) }
}
/// `2.998e8` style.
pub(super) fn sci4(v: f64) -> String {
    if v == 0.0 || !v.is_finite() {
        return sig(v, 4);
    }
    let e = v.abs().log10().floor();
    let m = v / 10f64.powf(e);
    format!("{}e{}", sig(m, 4), e as i32)
}
/// A value with an SI prefix: `333.6 nT`, `99.93 MHz`, `600 nm`.
pub(super) fn eng(v: f64, unit: &str) -> String {
    const P: [(i32, &str); 12] = [(-15, "f"), (-12, "p"), (-9, "n"), (-6, "µ"), (-3, "m"), (0, ""), (3, "k"), (6, "M"), (9, "G"), (12, "T"), (15, "P"), (18, "E")];
    if v == 0.0 || !v.is_finite() {
        return format!("{} {unit}", sig(v, 4));
    }
    // Clamp before the integer multiply: debug builds panic on overflow.
    let e = ((v.abs().log10().floor() / 3.0).floor().clamp(-5.0, 6.0) as i32) * 3;
    let (pe, pf) = P.iter().copied().find(|p| p.0 == e.clamp(-15, 18)).unwrap_or((0, ""));
    format!("{} {pf}{unit}", sig(v / 10f64.powi(pe), 4))
}
/// A sample term `+ a*fun(th)` (empty when `a` is 0).
fn term(a: f64, fun: &str, th: &str) -> String {
    if a.abs() < 1e-9 {
        return String::new();
    }
    let a = (a * 1e8).round() / 1e8;
    if a < 0.0 { format!("+({a})*{fun}({th})") } else { format!("+{a}*{fun}({th})") }
}

fn phys_emwave(s: &mut Session, a: EmwaveArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "em".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let hold = fin(a.hold.unwrap_or(6.0), "hold")?;
    if hold <= 0.0 {
        return Err(ToolError("hold must be positive".into()));
    }
    let periods = fin(a.periods.unwrap_or(2.0), "periods")?;
    if !(0.25..=20.0).contains(&periods) {
        return Err(ToolError(format!("periods must be 0.25 to 20, got {}", sig(periods, 4))));
    }
    let pol_name = a.polarisation.clone().unwrap_or_else(|| "linear".into()).to_lowercase();
    let pol = match pol_name.as_str() {
        "linear" => em::Pol::Linear,
        "circular" => em::Pol::Circular,
        o => return Err(ToolError(format!("unknown polarisation `{o}` (`linear` or `circular`)"))),
    };
    let e0 = fin(a.e0.unwrap_or(100.0), "e0")?;
    if e0 <= 0.0 {
        return Err(ToolError(format!("e0 must be positive, got {}", sig(e0, 4))));
    }
    let (lam, f) = match (a.wavelength, a.frequency) {
        (Some(_), Some(_)) => return Err(ToolError("give `wavelength` or `frequency`, not both".into())),
        (Some(l), None) => {
            let l = fin(l, "wavelength")?;
            if l <= 0.0 {
                return Err(ToolError(format!("wavelength must be positive, got {}", sig(l, 4))));
            }
            (l, em::frequency(l))
        }
        (None, fr) => {
            let fr = fin(fr.unwrap_or(1e8), "frequency")?;
            if fr <= 0.0 {
                return Err(ToolError(format!("frequency must be positive, got {}", sig(fr, 4))));
            }
            (em::wavelength(fr), fr)
        }
    };
    if !(1e-15..=1e8).contains(&lam) {
        return Err(ToolError(format!("wavelength {} m is outside 1e-15 to 1e8 m", sci4(lam))));
    }
    let (b0, k, w) = (em::b0(e0), em::wave_number(lam), em::omega(f));
    let inten = em::intensity(pol, e0);
    let band = em::band(lam);
    let c_const = 1.0 / (em::MU0 * em::EPS0).sqrt();
    let circ = pol == em::Pol::Circular;
    let (ec, bc) = em::unit_coeffs(pol);
    let data = json!({
        "e0": e0, "b0": b0, "c_ratio": e0 / b0, "wavelength": lam, "frequency": f, "period": 1.0 / f, "k": k, "omega": w,
        "f_lambda": f * lam, "c_from_constants": c_const, "intensity": inten, "band": band, "polarisation": pol_name,
        "e_dir": [0, 1, 0], "b_dir": [0, 0, 1], "k_dir": [1, 0, 0]
    });
    let mut data = data;
    let mut created: Vec<String> = vec![];
    s.edit(|d| {
        let w_ = get_world(d, &wid)?;
        let look = is_25d(&w_, &a.style)?;
        let (xw, yh) = (w_.x[1] - w_.x[0], w_.y[1] - w_.y[0]);
        let start = default_start(d, a.start);
        let t_end = start + 0.8 + hold;
        let area_r = [w_.x[0] + 0.04 * xw, w_.y[0] + 0.05 * yh, w_.x[1] - 0.04 * xw, w_.y[1] - 0.05 * yh];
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
        if rc[0] < w_.x[0] - eps || rc[2] > w_.x[1] + eps || rc[1] < w_.y[0] - eps || rc[3] > w_.y[1] + eps {
            return Err(ToolError(format!("the drawing does not fit in the world: rect {:?} m is outside x {}..{} m, y {}..{} m", rc, n(w_.x[0]), n(w_.x[1]), n(w_.y[0]), n(w_.y[1]))));
        }
        let (rw, rh) = (rc[2] - rc[0], rc[3] - rc[1]);
        if rh * w_.sy < 440.0 || rw * w_.sx < 1000.0 {
            return Err(ToolError(format!("the drawing area ({} by {} px) is too small for the picture, readouts and equations (needs at least 1000 by 440 px; a world 20 m by 9 m gives 1088 by 490 px): enlarge `rect` or `size`", (rw * w_.sx).round(), (rh * w_.sy).round())));
        }
        hide_world_scale(d, &wid);
        let gx = 14.0 / w_.sx;
        let gy = 14.0 / w_.sy;
        let split = rc[0] + 0.55 * rw;
        let ysplit = rc[3] - 0.49 * rh;
        let mk = |r: [f64; 4]| Card { r, sx: w_.sx, sy: w_.sy };
        let pc = mk([rc[0], rc[1], split - gx / 2.0, rc[3]]);
        let rd = mk([split + gx / 2.0, ysplit + gy / 2.0, rc[2], rc[3]]);
        let mc = mk([split + gx / 2.0, rc[1], rc[2], ysplit - gy / 2.0]);
        let mut c = Ctx { id: id.clone(), wid: wid.clone(), created: vec![] };
        for (nm, cd) in [("picture", pc), ("readout", rd), ("maxwell", mc)] {
            let pid = format!("plate_{id}_{nm}");
            if look {
                put_plate_rect(d, &pid, &wid, &w_, cd.r, start, &mut c.created)?;
            } else {
                let p = cd.r;
                let q4 = vec![[n(p[0]), n(p[1])], [n(p[2]), n(p[1])], [n(p[2]), n(p[3])], [n(p[0]), n(p[3])]];
                c.add(d, json!({"id": pid, "label": "panel", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 2, "points": q4}), true, start)?;
            }
        }
        let (vx0, vy0, vx1, vy1) = (18.0, 18.0, pc.w() - 18.0, pc.h() - 64.0);
        let title = if circ { "Circularly polarised EM wave" } else { "Plane EM wave: E, B and k at right angles" };
        c.text(d, "title", title, pc.pt(16.0, pc.h() - CARD_TITLE_DROP), C_TEXT, "left", start)?;
        let vb = vec![pc.pt(vx0, vy0), pc.pt(vx1, vy0), pc.pt(vx1, vy1), pc.pt(vx0, vy1)];
        c.add(d, json!({"id": format!("{id}_view"), "label": "picture area", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 1.5, "fill": "#0b1224", "fill_opacity": 0.9, "points": vb}), false, start)?;

        // ---- the 3D view: physics (x, y, z) -> geom3d (X, Z, -Y), so E is up the screen and B points at the viewer
        let cam = Camera {
            target: Vec3::new(LEN_D / 2.0, 0.0, 0.0),
            distance: 30.0,
            azimuth_deg: -60.0,
            elevation_deg: 24.0,
            fov_deg: 35.0,
            projection: Projection::Orthographic,
            viewport: Viewport { cx: 0.0, cy: 0.0, w: 100.0, h: 100.0 },
        };
        let raw = |x: f64, uy: f64, uz: f64| {
            let p = cam.project(Vec3::new(x, -uz, uy));
            (p.x, -p.y) // y up
        };
        let (xa, ya) = (LEN_D + 0.9, 1.5 * AMP_D);
        let mut bb = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        // what is drawn: the field axes at x = 0 (to `ya`), the wave itself (amplitude AMP_D) along the whole length and the arrow of k
        for (x, uy, uz) in [(0.0, -ya, 0.0), (0.0, ya, 0.0), (0.0, 0.0, -ya), (0.0, 0.0, ya), (xa, 0.0, 0.0), (LEN_D, -AMP_D, 0.0), (LEN_D, AMP_D, 0.0), (LEN_D, 0.0, -AMP_D), (LEN_D, 0.0, AMP_D), (LEN_D / 2.0, -AMP_D, 0.0), (LEN_D / 2.0, AMP_D, 0.0), (LEN_D / 2.0, 0.0, -AMP_D), (LEN_D / 2.0, 0.0, AMP_D)] {
            let p = raw(x, uy, uz);
            bb = [bb[0].min(p.0), bb[1].min(p.1), bb[2].max(p.0), bb[3].max(p.1)];
        }
        let (ax0, ax1, ay0, ay1) = (vx0 + 34.0, vx1 - 46.0, vy0 + 56.0, vy1 - 10.0);
        let sc = ((ax1 - ax0) / (bb[2] - bb[0])).min((ay1 - ay0) / (bb[3] - bb[1]));
        let (ox, oy) = (ax0 + ((ax1 - ax0) - sc * (bb[2] - bb[0])) / 2.0 - sc * bb[0], ay0 + ((ay1 - ay0) - sc * (bb[3] - bb[1])) / 2.0 - sc * bb[1]);
        let scr = |x: f64, uy: f64, uz: f64| {
            let p = raw(x, uy, uz);
            (ox + sc * p.0, oy + sc * p.1)
        };
        let o0 = scr(0.0, 0.0, 0.0);
        let uvec = |uy: f64, uz: f64| {
            let p = scr(0.0, uy, uz);
            (p.0 - o0.0, p.1 - o0.1)
        };
        let (vy_, vz_) = (uvec(1.0, 0.0), uvec(0.0, 1.0));
        let tr = format!("{id}_ph");
        ensure_tracker(d, &tr, 0.0)?;
        // an animated point: base (x on the axis) + AMP * (y part * vy + z part * vz), with the part = s sin(th) + c cos(th)
        let pt_at = |x: f64, co: &em::Coef| -> [String; 2] {
            let b = scr(x, 0.0, 0.0);
            let th = format!("{}-{tr}", n(em::wave_number(LAM_D) * x + PHASE0));
            let (ssin, scos) = ((co[0].0 * vy_.0 + co[1].0 * vz_.0) * AMP_D, (co[0].1 * vy_.0 + co[1].1 * vz_.0) * AMP_D);
            let (tsin, tcos) = ((co[0].0 * vy_.1 + co[1].0 * vz_.1) * AMP_D, (co[0].1 * vy_.1 + co[1].1 * vz_.1) * AMP_D);
            let bx = pc.r[0] + b.0 / pc.sx;
            let by = pc.r[1] + b.1 / pc.sy;
            [
                format!("{}{}{}", n(bx), term(ssin / pc.sx, "sin", &th), term(scos / pc.sx, "cos", &th)),
                format!("{}{}{}", n(by), term(tsin / pc.sy, "sin", &th), term(tcos / pc.sy, "cos", &th)),
            ]
        };
        let axis_pt = |x: f64| -> [String; 2] {
            let b = scr(x, 0.0, 0.0);
            pc.pt(b.0, b.1)
        };
        let npts = 72;
        let xs: Vec<f64> = (0..=npts).map(|i| LEN_D * i as f64 / npts as f64).collect();
        let fields = [("e", &ec, C_E), ("b", &bc, C_B)];
        // the x axis and the dashed E / B axes at the origin
        let tip = scr(xa, 0.0, 0.0);
        c.arrow(d, "k_axis", &pc, scr(0.0, 0.0, 0.0), tip, C_K, start)?;
        // sheets (linear only), stems, curves
        for (nm, co, col) in fields {
            if !circ {
                let mut pts: Vec<[String; 2]> = xs.iter().map(|&x| pt_at(x, co)).collect();
                pts.push(axis_pt(LEN_D));
                pts.push(axis_pt(0.0));
                let mut v = json!({"id": format!("{id}_{nm}_sheet"), "label": format!("{} sheet", nm.to_uppercase()), "type": "polygon", "on": wid, "closed": true, "color": col, "width": 0, "fill": col, "fill_opacity": 0.22, "points": pts});
                if !look {
                    v["fill_opacity"] = json!(0.16);
                }
                c.add(d, v, false, start)?;
            }
        }
        for (nm, co, col) in fields {
            for i in 1..=20 {
                let x = 0.5 * i as f64;
                c.add(d, seg_obj(&format!("{id}_{nm}_stem{i}"), &wid, axis_pt(x), pt_at(x, co), col, 2.0, false), false, start)?;
            }
        }
        for (nm, co, col) in fields {
            let pts: Vec<[String; 2]> = xs.iter().map(|&x| pt_at(x, co)).collect();
            let lab = if nm == "e" { "E field curve" } else { "B field curve" };
            c.line(d, &format!("{nm}_curve"), lab, pts, col, 4.5, false, None, start)?;
        }
        for (nm, col, (u1, u2)) in [("e", C_E, (-1.45 * AMP_D, 0.0)), ("b", C_B, (0.0, -1.45 * AMP_D))] {
            let (a1, a2) = (scr(0.0, u1, u2), scr(0.0, -u1, -u2));
            c.line(d, &format!("{nm}_axis"), "field axis", vec![pc.pt(a1.0, a1.1), pc.pt(a2.0, a2.1)], col, 2.0, true, None, start)?;
        }
        // labels at their objects
        let e_top = scr(0.0, 1.45 * AMP_D, 0.0);
        c.chip(d, "e_lbl", &pc, "E", e_top.0 - 22.0, e_top.1 + 4.0, "center", C_E, start)?;
        let b_end = scr(0.0, 0.0, 1.45 * AMP_D);
        c.chip(d, "b_lbl", &pc, "B", b_end.0 - 22.0, b_end.1 - 4.0, "center", C_B, start)?;
        c.chip(d, "k_lbl", &pc, "k", tip.0 + 6.0, tip.1 + 24.0, "left", C_K, start)?;
        // the wavelength as a dimension line under the wave
        let (l1, l2) = (scr(0.0, -1.5 * AMP_D, 0.0), scr(LAM_D, -1.5 * AMP_D, 0.0));
        let mid = ((l1.0 + l2.0) / 2.0, (l1.1 + l2.1) / 2.0);
        c.arrow(d, "lam_a", &pc, mid, l1, C_MUTED, start)?;
        c.arrow(d, "lam_b", &pc, mid, l2, C_MUTED, start)?;
        c.chip(d, "lam_lbl", &pc, &format!("λ = {}", eng(lam, "m")), mid.0, mid.1 - 28.0, "center", C_MUTED, start)?;
        // legend
        c.chip(d, "lg_e", &pc, "E  electric field", vx0 + 14.0, vy0 + 26.0, "left", C_E, start)?;
        c.chip(d, "lg_b", &pc, "B  magnetic field", vx0 + 230.0, vy0 + 26.0, "left", C_B, start)?;

        // ---- readouts
        c.text(d, "rd_title", "Readouts", rd.pt(16.0, rd.h() - CARD_TITLE_DROP), C_MUTED, "left", start)?;
        c.text(d, "rd_band", &format!("{band}, {pol_name}"), rd.pt(rd.w() - 16.0, rd.h() - CARD_TITLE_DROP), C_MUTED, "right", start)?;
        let i_line = if circ { format!("I = c ε0 E0² = {} W/m²", num(inten)) } else { format!("I = ½ c ε0 E0² = {} W/m²", num(inten)) };
        let lines: Vec<(String, &str)> = vec![
            (format!("E0 = {} V/m", num(e0)), C_E),
            (format!("B0 = E0/c = {}", eng(b0, "T")), C_B),
            (format!("c = E0/B0 = {} m/s", sci4(e0 / b0)), C_TEXT),
            (format!("λ = {}", eng(lam, "m")), C_TEXT),
            (format!("f = {}", eng(f, "Hz")), C_TEXT),
            (format!("c = f λ = {} m/s", sci4(f * lam)), C_K),
            (i_line, C_E),
        ];
        for (i, (t, colr)) in lines.iter().enumerate() {
            c.text(d, &format!("rd{}", i + 1), t, rd.pt(16.0, rd.h() - 58.0 - 23.0 * i as f64), colr, "left", start)?;
        }

        // ---- Maxwell's equations
        c.text(d, "mx_title", "Maxwell's equations", mc.pt(16.0, mc.h() - CARD_TITLE_DROP), C_MUTED, "left", start)?;
        let widest = TEX.iter().map(|t| prayog_core::math::layout(t.1, true).map(|l| l.width as f64).unwrap_or(8.0)).fold(1.0, f64::max);
        let size = (21.0f64).min((mc.w() - 32.0 - 180.0) / widest);
        let (top, bot) = (mc.h() - 50.0, 6.0);
        let row = (top - bot) / 4.0;
        for (i, (name, tex, _)) in TEX.iter().enumerate() {
            let lay = prayog_core::math::layout(tex, true).map_err(ToolError)?;
            let cy = top - row * (i as f64 + 0.5);
            let base_y = cy - 0.5 * (lay.ascent as f64 - lay.descent as f64) * size;
            let at = mc.pt(16.0, base_y);
            c.add(d, json!({"id": format!("{id}_mx{}", i + 1), "label": format!("Maxwell: {name}"), "type": "math", "tex": tex, "on": wid, "at": at, "size": size, "align": "left", "display": true, "color": C_TEXT}), false, start)?;
            c.text(d, &format!("mx{}_name", i + 1), name, mc.pt(mc.w() - 16.0, cy - 6.0), C_MUTED, "right", start)?;
        }

        // ---- the animation: the phase runs while the wave propagates along +x
        tween(d, &tr, 0.0, std::f64::consts::TAU * periods, start + 0.8, hold)?;
        let mut data2 = data.clone();
        data2["start"] = json!(start);
        data2["end"] = json!(r3(t_end));
        data2["motion_end"] = json!(r3(t_end));
        if look {
            auto_look(d, &c.created, &[]);
        }
        created = c.created.clone();
        if a.fade_out.unwrap_or(false) {
            let fo = fade_created(d, &created, &wid, t_end);
            data2["fade_out_at"] = json!(fo);
            data2["chain_start"] = json!(r3(fo + 0.15));
        }
        data = data2;
        Ok(())
    })?;
    let summary = format!("emwave `{id}` ({pol_name}): E0 = {} V/m, B0 = {}, λ = {}, f = {}, I = {} W/m²", sig(e0, 4), eng(b0, "T"), eng(lam, "m"), eng(f, "Hz"), sig(inten, 4));
    Ok(Outcome::new(summary).created(created).data(data))
}
