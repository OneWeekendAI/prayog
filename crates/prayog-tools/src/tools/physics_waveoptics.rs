//! Physics toolset, part 18: `phys_waveoptics`. Analytic interference and diffraction patterns (no wave-field simulation):
//! `ydse` (double slit, optionally under the single-slit envelope) and `single_slit`. Each draws a schematic (slits, screen, two
//! rays with the path difference `d sin(theta)` or `a sin(theta)` marked), a fringe strip coloured by the wavelength, the
//! intensity-vs-position graph with the orders labelled, and a readout card. Closed forms in `crate::physics::waveoptics`.
use super::build::n;
use super::physics::*;
use super::physics_look::{CARD_TITLE_DROP, auto_look, hide_world_scale, is_25d, put_plate_rect};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::waveoptics as wo;
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

const C_ENV: &str = "#ffd166";
const C_PATH: &str = "#ff8a65";
const C_AXIS: &str = "#8892a6";
const BG: [f64; 3] = [0.06, 0.08, 0.14];
const COLS: usize = 64;

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_waveoptics", "physics", 2, "Wave optics, analytic (fast, no simulation). `mode: \"ydse\"` is Young's double slit: slit separation `slit_separation_mm` d, screen distance `screen_distance_m` D, `wavelength_nm` lambda (380 to 780, drawn in its visible colour). Bright fringes at y_m = m lambda D / d, dark at (m + 1/2) lambda D / d, fringe width beta = lambda D / d, I = I0 cos^2(pi d y / (lambda D)); give `slit_width_mm` a to put the single-slit envelope (sin alpha / alpha)^2 over the fringes. `mode: \"single_slit\"` is one slit of width `slit_width_mm` a: minima a sin(theta) = m lambda, central maximum width 2 lambda D / a, I = I0 (sin alpha / alpha)^2, alpha = pi a sin(theta) / lambda; a narrower than lambda has no minima (the central maximum fills the screen). The picture: slits and screen schematic with the path difference marked for the first order, a fringe strip with bright bands in the light's colour, the intensity graph with the orders labelled, and a readout card (beta, lambda, d, D). `orders` is how many orders each side the screen window shows (default 4 for ydse, 2 for single slit). Returns beta, the fringe and minimum positions in metres, widths and the map to the scene.", WaveOpticsArgs, r#"{"id":"wo","mode":"ydse","wavelength_nm":550,"slit_separation_mm":0.5,"screen_distance_m":2}"#, phys_waveoptics)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WaveOpticsArgs {
    /// Id prefix (default `wo`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `ydse` (double slit, default) or `single_slit`.
    pub mode: Option<String>,
    /// Wavelength lambda in nm (default 550; visible light, 380 to 780).
    pub wavelength_nm: Option<f64>,
    /// ydse: slit separation d in mm, centre to centre (default 0.5; must exceed the wavelength).
    pub slit_separation_mm: Option<f64>,
    /// Slit width a in mm: required for `single_slit` (default 0.1); optional for `ydse` (adds the single-slit envelope).
    pub slit_width_mm: Option<f64>,
    /// Distance D from the slits to the screen in m (default 2).
    pub screen_distance_m: Option<f64>,
    /// Orders shown each side of the centre (default 4 for ydse, 2 for single slit; ydse at most 6, single slit at most 5).
    pub orders: Option<u32>,
    /// Drawing area `[x_min, y_min, x_max, y_max]` in world metres (default: inset in the world).
    pub rect: Option<[f64; 4]>,
    /// Drawing area `[width, height]` in metres, centred in the world (instead of `rect`).
    pub size: Option<[f64; 2]>,
    /// Look: `2.5d` (default; inherits the world's `style`) or `flat`.
    pub style: Option<String>,
    /// Fade every object this tool created out over 0.45 s, 1.5 s after it is shown (default false).
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline).
    pub start: Option<f64>,
}

/// A number trimmed of trailing zeros.
fn trim(v: f64) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" {
        "0".into()
    } else {
        s.into()
    }
}
/// A number with at most two decimals, trailing zeros trimmed.
fn trim2(v: f64) -> String {
    let s = if v.abs() >= 10.0 { format!("{v:.1}") } else { format!("{v:.2}") };
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" {
        "0".into()
    } else {
        s.into()
    }
}
fn fin(v: f64, what: &str) -> Result<f64> {
    if v.is_finite() {
        Ok(v)
    } else {
        Err(ToolError(format!("{what} must be a finite number")))
    }
}
fn signed(m: i64) -> String {
    format!("m={m}")
}

#[derive(Clone, Copy)]
struct Card {
    r: [f64; 4],
    sx: f64,
    sy: f64,
}
impl Card {
    fn w(&self) -> f64 {
        (self.r[2] - self.r[0]) * self.sx
    }
    fn h(&self) -> f64 {
        (self.r[3] - self.r[1]) * self.sy
    }
    fn pt(&self, x: f64, y: f64) -> [String; 2] {
        [n(self.r[0] + x / self.sx), n(self.r[1] + y / self.sy)]
    }
}

struct Ctx {
    id: String,
    wid: String,
    created: Vec<String>,
}
impl Ctx {
    fn add(&mut self, d: &mut Doc, v: Value, fade: bool, at: f64) -> Result<String> {
        let id = v["id"].as_str().unwrap_or_default().to_string();
        fresh_check(d, &id)?;
        put(d, v);
        reveal(d, &id, at, 0.8, fade);
        self.created.push(id.clone());
        Ok(id)
    }
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, d: &mut Doc, name: &str, text: &str, at: [String; 2], color: &str, align: &str, tick: bool, t: f64) -> Result<String> {
        let mut v = text_obj(&format!("{}_{name}", self.id), &self.wid.clone(), text, at, 17.0, color, align);
        if tick {
            // order numbers and axis values: the unit sits in the axis title
            v["label"] = json!("tick label");
        }
        self.add(d, v, false, t)
    }
    #[allow(clippy::too_many_arguments)]
    fn seg(&mut self, d: &mut Doc, name: &str, from: [String; 2], to: [String; 2], color: &str, width: f64, dash: bool, label: &str, t: f64) -> Result<String> {
        let mut v = seg_obj(&format!("{}_{name}", self.id), &self.wid.clone(), from, to, color, width, false);
        v["label"] = json!(label);
        if dash {
            v["dash"] = json!([8, 6]);
        }
        self.add(d, v, false, t)
    }
    #[allow(clippy::too_many_arguments)]
    fn line(&mut self, d: &mut Doc, name: &str, label: &str, pts: Vec<[String; 2]>, color: &str, width: f64, dash: bool, t: f64) -> Result<String> {
        let mut v = json!({"id": format!("{}_{name}", self.id), "label": label, "type": "polyline", "on": self.wid, "closed": false, "color": color, "width": width, "points": pts});
        if dash {
            v["dash"] = json!([8, 6]);
        }
        self.add(d, v, false, t)
    }
    /// A filled rectangle from card pixels `[x0, y0, x1, y1]`.
    #[allow(clippy::too_many_arguments)]
    fn rect(&mut self, d: &mut Doc, c: &Card, name: &str, label: &str, r: [f64; 4], color: &str, fill: bool, t: f64) -> Result<String> {
        let pts = vec![c.pt(r[0], r[1]), c.pt(r[2], r[1]), c.pt(r[2], r[3]), c.pt(r[0], r[3])];
        let mut v = json!({"id": format!("{}_{name}", self.id), "label": label, "type": "polygon", "on": self.wid, "closed": true, "color": color, "width": 1, "points": pts});
        if fill {
            v["fill"] = json!(color);
            v["fill_opacity"] = json!(1.0);
        }
        self.add(d, v, false, t)
    }
    #[allow(clippy::too_many_arguments)]
    fn dot(&mut self, d: &mut Doc, name: &str, label: &str, at: [String; 2], radius: f64, color: &str, t: f64) -> Result<String> {
        self.add(d, json!({"id": format!("{}_{name}", self.id), "label": label, "type": "point", "on": self.wid, "x": at[0], "y": at[1], "radius": radius, "color": color}), true, t)
    }
}

fn phys_waveoptics(s: &mut Session, a: WaveOpticsArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "wo".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let mode = a.mode.clone().unwrap_or_else(|| "ydse".into());
    if mode != "ydse" && mode != "single_slit" {
        return Err(ToolError(format!("unknown mode `{mode}`: use `ydse` or `single_slit`")));
    }
    let ydse = mode == "ydse";
    let lam_nm = fin(a.wavelength_nm.unwrap_or(550.0), "wavelength_nm")?;
    if !(380.0..=780.0).contains(&lam_nm) {
        return Err(ToolError(format!("wavelength_nm {} is outside visible light (380 to 780 nm)", trim(lam_nm))));
    }
    let lam = lam_nm * 1e-9;
    let big_d = fin(a.screen_distance_m.unwrap_or(2.0), "screen_distance_m")?;
    check_pos(big_d, "screen_distance_m")?;
    let d_mm = fin(a.slit_separation_mm.unwrap_or(0.5), "slit_separation_mm")?;
    let a_mm = match a.slit_width_mm {
        Some(v) => Some(fin(v, "slit_width_mm")?),
        None if !ydse => Some(0.1),
        None => None,
    };
    if !ydse && a.slit_separation_mm.is_some() {
        return Err(ToolError("`slit_separation_mm` is for mode `ydse`; `single_slit` takes `slit_width_mm`".into()));
    }
    if let Some(v) = a_mm {
        check_pos(v, "slit_width_mm")?;
    }
    let d = d_mm * 1e-3;
    let aw = a_mm.map(|v| v * 1e-3);
    if ydse {
        check_pos(d_mm, "slit_separation_mm")?;
        if d <= lam {
            return Err(ToolError(format!("slit separation d = {} mm must exceed the wavelength ({} nm): d sin(theta) = m lambda needs sin(theta) <= 1", trim(d_mm), trim(lam_nm))));
        }
        if let Some(w) = aw {
            if w >= d {
                return Err(ToolError(format!("slit width a = {} mm must be smaller than the slit separation d = {} mm", trim(a_mm.unwrap_or(0.0)), trim(d_mm))));
            }
        }
    }
    let max_orders = if ydse { 6 } else { 5 };
    let orders = a.orders.unwrap_or(if ydse { 4 } else { 2 });
    if orders < 1 || orders > max_orders {
        return Err(ToolError(format!("orders must be 1 to {max_orders} for `{mode}`")));
    }
    let nord = orders as i64;
    // window half-width on the screen (m) and the intensity as a function of screen position y
    let beta = wo::fringe_width(lam, big_d, if ydse { d } else { aw.unwrap_or(1.0) }); // lambda D / d, or lambda D / a for a single slit
    let half = (orders as f64 + 0.5) * beta;
    let half = if ydse { half } else { half.min(3.0 * big_d) };
    if ydse && half / big_d > 0.3 {
        return Err(ToolError(format!("the window reaches y/D = {:.2}, too wide for the small-angle fringe formulas: increase `screen_distance_m` or lower `orders`", half / big_d)));
    }
    let inten = |y: f64| -> f64 {
        if ydse {
            let sn = y / big_d; // small angles: d sin(theta) = d y / D
            match aw {
                Some(w) => wo::ydse_envelope_intensity_sin(1.0, lam, d, w, sn),
                None => wo::ydse_intensity_sin(1.0, lam, d, sn),
            }
        } else {
            wo::single_slit_intensity_sin(1.0, lam, aw.unwrap_or(1.0), wo::sin_of(y, big_d))
        }
    };
    let envelope = |y: f64| -> f64 { wo::single_slit_intensity_sin(1.0, lam, aw.unwrap_or(1.0), y / big_d) };
    let rgb = wo::wavelength_rgb(lam_nm);
    let col = wo::hex_at(rgb, BG, 1.0);
    let mm = |v: f64| trim(v * 1e3);
    // fringe and minima positions (m)
    let bright: Vec<(i64, f64)> = if ydse { (-nord..=nord).map(|m| (m, wo::bright_y(m as f64, lam, big_d, d))).collect() } else { vec![] };
    let dark: Vec<(i64, f64)> = if ydse { (0..nord).flat_map(|m| [(m, wo::dark_y(m as f64, lam, big_d, d)), (-m - 1, -wo::dark_y(m as f64, lam, big_d, d))]).collect() } else { vec![] };
    let minima: Vec<(i64, f64)> = if ydse {
        vec![]
    } else {
        (1..=orders).filter_map(|m| wo::minimum_y(m, lam, big_d, aw.unwrap_or(1.0)).filter(|&y| y <= half * (1.0 + 1e-9)).map(|y| (m as i64, y))).flat_map(|(m, y)| [(m, y), (-m, -y)]).collect()
    };
    let narrow = !ydse && aw.is_some_and(|w| w < lam);
    let centre_w = if ydse { None } else { aw.map(|w| wo::central_width(lam, big_d, w)) };
    let env_zero = if ydse { aw.map(|w| wo::fringe_width(lam, big_d, w)) } else { None };
    let (mut created, mut data) = (vec![], json!({}));
    let mut t_end = 0.0;
    s.edit(|dd| {
        let w = get_world(dd, &wid)?;
        let look = is_25d(&w, &a.style)?;
        let (xw, yh) = (w.x[1] - w.x[0], w.y[1] - w.y[0]);
        let start = default_start(dd, a.start);
        t_end = start + 1.6;
        let area = [w.x[0] + 0.04 * xw, w.y[0] + 0.05 * yh, w.x[1] - 0.04 * xw, w.y[1] - 0.05 * yh];
        let rc = match (a.rect, a.size) {
            (Some(_), Some(_)) => return Err(ToolError("give `rect` or `size`, not both".into())),
            (Some(r), None) => r,
            (None, Some(sz)) => {
                check_pos(sz[0], "size width")?;
                check_pos(sz[1], "size height")?;
                let (cx, cy) = ((area[0] + area[2]) / 2.0, (area[1] + area[3]) / 2.0);
                [cx - sz[0] / 2.0, cy - sz[1] / 2.0, cx + sz[0] / 2.0, cy + sz[1] / 2.0]
            }
            (None, None) => area,
        };
        let eps = 1e-9;
        if !rc.iter().all(|x| x.is_finite()) || rc[2] <= rc[0] || rc[3] <= rc[1] {
            return Err(ToolError("rect is [x_min, y_min, x_max, y_max] with max above min".into()));
        }
        if rc[0] < w.x[0] - eps || rc[2] > w.x[1] + eps || rc[1] < w.y[0] - eps || rc[3] > w.y[1] + eps {
            return Err(ToolError(format!("the drawing does not fit in the world: rect {:?} m is outside x {}..{} m, y {}..{} m", rc, n(w.x[0]), n(w.x[1]), n(w.y[0]), n(w.y[1]))));
        }
        let (rw, rh) = (rc[2] - rc[0], rc[3] - rc[1]);
        if rh * w.sy < 400.0 || rw * w.sx < 700.0 {
            return Err(ToolError(format!("the drawing area ({} by {} px) is too small for the schematic, fringes and graph (needs at least 700 by 400 px): enlarge `rect` or `size`", (rw * w.sx).round(), (rh * w.sy).round())));
        }
        hide_world_scale(dd, &wid);
        let gx = 14.0 / w.sx;
        let gy = 14.0 / w.sy;
        let mk = |r: [f64; 4]| Card { r, sx: w.sx, sy: w.sy };
        let split = rc[0] + 0.47 * rw;
        let ysplit = rc[1] + 0.42 * rh;
        let sc_card = mk([rc[0], ysplit + gy / 2.0, split - gx / 2.0, rc[3]]);
        let rd_card = mk([rc[0], rc[1], split - gx / 2.0, ysplit - gy / 2.0]);
        let gr_card = mk([split + gx / 2.0, rc[1], rc[2], rc[3]]);
        let mut c = Ctx { id: id.clone(), wid: wid.clone(), created: vec![] };
        for (nm, cd) in [("schematic", sc_card), ("readout", rd_card), ("graph", gr_card)] {
            let pid = format!("plate_{id}_{nm}");
            if look {
                put_plate_rect(dd, &pid, &wid, &w, cd.r, start, &mut c.created)?;
            } else {
                let p = cd.r;
                let q = vec![[n(p[0]), n(p[1])], [n(p[2]), n(p[1])], [n(p[2]), n(p[3])], [n(p[0]), n(p[3])]];
                c.add(dd, json!({"id": pid, "label": "panel", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 2, "points": q}), true, start)?;
            }
        }
        // ================= schematic card =================
        let sc = &sc_card;
        let (cw, ch) = (sc.w(), sc.h());
        let title = if ydse { "Double slit (not to scale)" } else { "Single slit (not to scale)" };
        c.text(dd, "sc_title", title, sc.pt(16.0, ch - CARD_TITLE_DROP), C_TEXT, "left", false, start)?;
        let yc = ch * 0.44;
        let (bx, xs) = (cw * 0.46, cw - 72.0);
        let sep = 50.0; // pixel distance between the two ray sources (drawn large)
        let gap = if ydse { 8.0 } else { sep };
        let (s1y, s2y) = (yc + sep / 2.0, yc - sep / 2.0);
        let barrier = "#9aa5b8";
        let span = 72.0;
        if ydse {
            c.seg(dd, "bar_top", sc.pt(bx, yc + span), sc.pt(bx, s1y + gap / 2.0), barrier, 5.0, false, "barrier", start)?;
            c.seg(dd, "bar_mid", sc.pt(bx, s1y - gap / 2.0), sc.pt(bx, s2y + gap / 2.0), barrier, 5.0, false, "barrier between the slits", start)?;
            c.seg(dd, "bar_bot", sc.pt(bx, s2y - gap / 2.0), sc.pt(bx, yc - span), barrier, 5.0, false, "barrier", start)?;
        } else {
            c.seg(dd, "bar_top", sc.pt(bx, yc + span), sc.pt(bx, s1y), barrier, 5.0, false, "barrier", start)?;
            c.seg(dd, "bar_bot", sc.pt(bx, s2y), sc.pt(bx, yc - span), barrier, 5.0, false, "barrier", start)?;
        }
        c.seg(dd, "screen", sc.pt(xs, yc + span), sc.pt(xs, yc - span), C_TEXT, 5.0, false, "screen", start)?;
        c.seg(dd, "axis", sc.pt(bx, yc), sc.pt(xs, yc), C_AXIS, 1.5, true, "central axis", start)?;
        // incident plane wave
        let dx = bx - 26.0;
        for (k, dy) in [-60.0, -42.0, 42.0, 60.0].iter().enumerate() {
            let mut v = seg_obj(&format!("{id}_inc{}", k + 1), &wid, sc.pt(12.0, yc + dy), sc.pt(dx - 12.0, yc + dy), &col, 3.0, k == 3);
            v["label"] = json!("incident light");
            c.add(dd, v, false, start)?;
        }
        c.text(dd, "inc4_lbl", &format!("plane wave, λ = {} nm", trim(lam_nm)), sc.pt(16.0, ch - CARD_TITLE_DROP - 28.0), &col, "left", false, start)?;
        // rays to the first fringe / first minimum
        let (px, py) = (xs, yc + 40.0);
        c.line(dd, "ray1", "ray from the upper slit edge", vec![sc.pt(bx, s1y), sc.pt(px, py)], &col, 3.0, false, start)?;
        c.line(dd, "ray2", "ray from the lower slit edge", vec![sc.pt(bx, s2y), sc.pt(px, py)], &col, 3.0, false, start)?;
        // path difference: drop a perpendicular from the upper source onto the lower ray
        let (ux, uy) = (px - bx, py - s2y);
        let len = ux.hypot(uy);
        let (ux, uy) = (ux / len, uy / len);
        let proj = sep * uy; // (S1 - S2) . u with S1 - S2 = (0, sep)
        let q = (bx + ux * proj, s2y + uy * proj);
        c.seg(dd, "perp", sc.pt(bx, s1y), sc.pt(q.0, q.1), C_AXIS, 2.0, true, "perpendicular from the upper source onto the lower ray", start)?;
        c.seg(dd, "delta", sc.pt(bx, s2y), sc.pt(q.0, q.1), C_PATH, 5.0, false, "path difference", start)?;
        let sym = if ydse { "d" } else { "a" };
        let ord = if ydse { "first bright fringe" } else { "first minimum" };
        c.text(dd, "delta_lbl", &format!("δ = {sym} sinθ"), sc.pt(bx + 8.0, s2y - 20.0), C_PATH, "left", false, start)?;
        c.dot(dd, "p", ord, sc.pt(px, py), 5.0, &col, start)?;
        c.text(dd, "p_lbl", "m=1", sc.pt(px + 10.0, py), C_TEXT, "left", true, start)?;
        // dimensions d (or a) and D
        c.seg(dd, "dim_d", sc.pt(dx, s2y), sc.pt(dx, s1y), C_TEXT, 2.0, false, if ydse { "slit separation" } else { "slit width" }, start)?;
        for (k, y) in [s1y, s2y].iter().enumerate() {
            c.seg(dd, &format!("dim_d_e{}", k + 1), sc.pt(dx - 5.0, *y), sc.pt(dx + 5.0, *y), C_TEXT, 2.0, false, "dimension end", start)?;
        }
        let dtxt = if ydse { format!("d = {} mm", trim(d_mm)) } else { format!("a = {} mm", trim(a_mm.unwrap_or(0.0))) };
        c.text(dd, "dim_d_lbl", &dtxt, sc.pt(dx - 8.0, yc), C_TEXT, "right", false, start)?;
        let yd = yc - span - 18.0;
        c.seg(dd, "dim_D", sc.pt(bx, yd), sc.pt(xs, yd), C_TEXT, 2.0, false, "screen distance", start)?;
        for (k, x) in [bx, xs].iter().enumerate() {
            c.seg(dd, &format!("dim_D_e{}", k + 1), sc.pt(*x, yd - 5.0), sc.pt(*x, yd + 5.0), C_TEXT, 2.0, false, "dimension end", start)?;
        }
        c.text(dd, "dim_D_lbl", &format!("D = {} m", trim(big_d)), sc.pt((bx + xs) / 2.0, yd + 16.0), C_TEXT, "center", false, start)?;

        // ================= graph card =================
        let gc = &gr_card;
        let (gw, gh) = (gc.w(), gc.h());
        let (gx0, gx1) = (58.0, gw - 18.0);
        let xp = |y: f64| gx0 + (y + half) / (2.0 * half) * (gx1 - gx0);
        c.text(dd, "gr_title", "Pattern on the screen", gc.pt(16.0, gh - CARD_TITLE_DROP), C_TEXT, "left", false, start)?;
        // fringe strip
        let (st_top, st_bot) = (gh - 44.0, gh - 92.0);
        let cwid = (gx1 - gx0) / COLS as f64;
        for k in 0..COLS {
            let yk = -half + (k as f64 + 0.5) / COLS as f64 * 2.0 * half;
            let i = inten(yk).clamp(0.0, 1.0);
            let hex = wo::hex_at(rgb, BG, i.powf(0.7));
            c.rect(dd, gc, &format!("band{k}"), "fringe strip column", [gx0 + cwid * k as f64, st_bot, gx0 + cwid * (k as f64 + 1.0), st_top], &hex, true, start)?;
        }
        c.rect(dd, gc, "strip_frame", "fringe strip frame", [gx0, st_bot, gx1, st_top], C_AXIS, false, start)?;
        // graph
        let (gb, gtop) = (if ydse { 74.0 } else { 96.0 }, gh - 128.0);
        let ph = gtop - gb;
        c.seg(dd, "g_axis", gc.pt(gx0, gb), gc.pt(gx1, gb), C_AXIS, 2.0, false, "position axis", start)?;
        c.seg(dd, "i_axis", gc.pt(gx0, gb), gc.pt(gx0, gtop + 8.0), C_AXIS, 2.0, false, "intensity axis", start)?;
        for (k, v) in [0.0, 0.5, 1.0].iter().enumerate() {
            c.seg(dd, &format!("i_tick{k}"), gc.pt(gx0 - 5.0, gb + ph * v), gc.pt(gx0, gb + ph * v), C_AXIS, 2.0, false, "tick", start)?;
            c.text(dd, &format!("i_tick{k}_lbl"), &trim(*v), gc.pt(gx0 - 9.0, gb + ph * v), C_MUTED, "right", true, start)?;
        }
        c.text(dd, "i_title", "I/I0", gc.pt(gx0 - 9.0, gb + ph * 0.75), C_TEXT, "right", false, start)?;
        let ns = 360;
        let curve: Vec<[String; 2]> = (0..=ns).map(|k| {
            let y = -half + 2.0 * half * k as f64 / ns as f64;
            gc.pt(xp(y), gb + ph * inten(y))
        }).collect();
        if ydse && aw.is_some() {
            let env: Vec<[String; 2]> = (0..=ns).map(|k| {
                let y = -half + 2.0 * half * k as f64 / ns as f64;
                gc.pt(xp(y), gb + ph * envelope(y))
            }).collect();
            c.line(dd, "envelope", "single-slit envelope", env, C_ENV, 3.0, true, start)?;
        }
        c.line(dd, "curve", "intensity", curve, &col, 4.0, false, start)?;
        // ticks and order labels
        let ticks: Vec<(i64, f64)> = if ydse { bright.clone() } else { std::iter::once((0, 0.0)).chain(minima.iter().copied()).collect() };
        let mut sorted = ticks.clone();
        sorted.sort_by(|p, q| p.1.total_cmp(&q.1));
        let spacing = if sorted.len() > 1 { (xp(sorted[1].1) - xp(sorted[0].1)).abs() } else { 999.0 };
        let lab_w = sorted.iter().map(|(_, y)| trim2(y * 1e3).chars().count()).max().unwrap_or(4).max(4) as f64 * 11.0 + 8.0;
        let stride = (lab_w / spacing).ceil().max(1.0) as usize;
        for (k, (m, y)) in sorted.iter().enumerate() {
            let x = xp(*y);
            c.seg(dd, &format!("g_tick{k}"), gc.pt(x, gb), gc.pt(x, gb - 5.0), C_AXIS, 2.0, false, "tick", start)?;
            // keep the centre label and every stride-th order
            let keep = (m.unsigned_abs() as usize).is_multiple_of(stride);
            if keep {
                c.text(dd, &format!("g_tick{k}_lbl"), &trim2(y * 1e3), gc.pt(x, gb - 26.0), C_MUTED, "center", true, start)?;
                let lab = signed(*m);
                if ydse {
                    c.text(dd, &format!("g_ord{k}"), &lab, gc.pt(x, gb + ph * inten(*y) + 16.0), &col, "center", true, start)?;
                } else {
                    c.text(dd, &format!("g_ord{k}"), &lab, gc.pt(x, gb - 48.0), &col, "center", true, start)?;
                }
            }
        }
        c.text(dd, "g_title", "screen position y (mm)", gc.pt((gx0 + gx1) / 2.0, gb - if ydse { 52.0 } else { 72.0 }), C_TEXT, "center", false, start)?;

        // ================= readout card =================
        let rr = &rd_card;
        let rh_px = rr.h();
        let mut lines: Vec<(String, String)> = vec![(format!("λ = {} nm, D = {} m", trim(lam_nm), trim(big_d)), col.clone())];
        match (ydse, a_mm) {
            (true, Some(v)) => lines.push((format!("d = {} mm, a = {} mm", trim(d_mm), trim(v)), C_TEXT.into())),
            (true, None) => lines.push((format!("d = {} mm", trim(d_mm)), C_TEXT.into())),
            (false, v) => lines.push((format!("a = {} mm", trim(v.unwrap_or(0.0))), C_TEXT.into())),
        }
        if ydse {
            lines.push((format!("β = λD/d = {} mm", mm(beta)), C_ENV.into()));
            lines.push(("bright: y = mλD/d".into(), col.clone()));
            lines.push(("I = I0 cos²(π d y/(λD))".into(), C_TEXT.into()));
            if let Some(z) = env_zero {
                lines.push((format!("envelope zero ±λD/a = ±{} mm", mm(z)), C_ENV.into()));
            }
        } else if narrow {
            lines.push(("a < λ: no minima".into(), C_ENV.into()));
            lines.push(("a sinθ = mλ has no solution".into(), C_TEXT.into()));
            lines.push(("central maximum fills the screen".into(), col.clone()));
        } else {
            lines.push((format!("central max width = {} mm", mm(centre_w.unwrap_or(0.0))), C_ENV.into()));
            lines.push(("twice λD/a; minima a sinθ = mλ".into(), col.clone()));
            lines.push(("I = I0 (sin α/α)², α = π a sinθ/λ".into(), C_TEXT.into()));
        }
        for (i, (t, cl)) in lines.iter().enumerate() {
            c.text(dd, &format!("rd{}", i + 1), t, rr.pt(12.0, rh_px - 36.0 - 23.0 * i as f64), cl, "left", false, start)?;
        }
        data = json!({"mode": mode, "wavelength_nm": lam_nm, "wavelength_m": lam, "colour": col, "screen_distance_m": big_d,
            "slit_separation_m": if ydse { json!(d) } else { Value::Null }, "slit_width_m": aw, "orders": orders,
            "fringe_width_m": if ydse { json!(beta) } else { Value::Null },
            "bright_fringes": bright.iter().map(|(m, y)| json!({"m": m, "y_m": y})).collect::<Vec<_>>(),
            "dark_fringes": dark.iter().map(|(m, y)| json!({"m": m, "y_m": y})).collect::<Vec<_>>(),
            "minima": minima.iter().map(|(m, y)| json!({"m": m, "y_m": y})).collect::<Vec<_>>(),
            "central_width_m": centre_w, "envelope_first_zero_m": env_zero, "no_minima": narrow, "window_half_m": half,
            "bands": COLS, "start": start, "end": r3(t_end),
            "map": {"sx": w.sx, "sy": w.sy, "graph_card": {"x0": gc.r[0] + gx0 / w.sx, "x1": gc.r[0] + gx1 / w.sx, "base_y": gc.r[1] + gb / w.sy, "height_px": ph, "half_m": half}}});
        if look {
            auto_look(dd, &c.created, &[]);
        }
        created = c.created.clone();
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(dd, &created, &wid, t_end);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    let summary = if ydse {
        format!("double slit `{id}`: λ = {} nm, d = {} mm, D = {} m, fringe width β = {} mm", trim(lam_nm), trim(d_mm), trim(big_d), mm(beta))
    } else if narrow {
        format!("single slit `{id}`: λ = {} nm, a = {} mm (a < λ: no minima), D = {} m", trim(lam_nm), trim(a_mm.unwrap_or(0.0)), trim(big_d))
    } else {
        format!("single slit `{id}`: λ = {} nm, a = {} mm, D = {} m, central maximum {} mm wide", trim(lam_nm), trim(a_mm.unwrap_or(0.0)), trim(big_d), mm(centre_w.unwrap_or(0.0)))
    };
    Ok(Outcome::new(summary).created(created).data(data))
}
