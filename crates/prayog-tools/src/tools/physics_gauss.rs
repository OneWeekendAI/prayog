//! Physics toolset: `phys_gauss`. Gauss's law: a closed surface (sphere, cylinder or pillbox) around a point, line or sheet
//! charge, the flux readout `Phi = q_enc / eps0` (only charges inside count) and the field from symmetry
//! (`E 4π r^2`, `E 2π r L`, `E 2 A`). The maths lives in `crate::physics::gauss`. Two cards: the picture (no axes) and the readouts.
use super::build::n;
use super::physics::*;
use super::physics_field::sci;
use super::physics_look::{CARD_TITLE_DROP, auto_look, glow_style, hide_world_scale, is_25d, lit_point, put_plate_rect, set_style};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::gauss as g;
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

const C_POS: &str = "#ef5350";
const C_NEG: &str = "#42a5f5";
const C_SURF: &str = "#4dd0e1";
const C_E: &str = "#ffd166";
const C_EVEC: &str = "#ba68c8";
/// Width of one text character in card px (17 px labels scaled by 1.2).
pub(super) const CW: f64 = 12.0;

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_gauss", "physics", 2, "Gauss's law with a closed surface. `mode`: `point` (default; a sphere of radius `r` m around a point charge `q` nC), `line` (a cylinder of radius `r` and length `length` m around an infinite line charge `lambda` nC/m) or `sheet` (a pillbox of cap area `area` m^2 and thickness `thickness` m across an infinite sheet `sigma` nC/m^2). `offset` (m, default 0) moves the charge (or line, or sheet) away from the middle of the surface, so it can end up outside. The readout gives q_enc (only charge inside the surface counts), the flux Phi = q_enc / eps0 (eps0 = 8.854e-12 F/m) and the field from symmetry shown as a formula and a value: E (4π r^2) = Phi, E (2π r L) = Phi, E (2 A) = Phi. A charge outside gives Phi = 0 (flux in = flux out). When the charge is off centre the sphere and cylinder have no symmetry, so only the mean normal field Phi / area is given. The picture is a cross-section with the surface dashed, the charge, and field arrows (inward for negative charge); no axes, a scale bar. 2.5D by default, `style: \"flat\"` opts out. Static picture (hold `hold` seconds). Refuses a charge on the surface and non-positive sizes. Returns q_enc, Phi, E, the area and a map from metres to the scene.", GaussArgs, r#"{"id":"gs","mode":"point","q":2,"r":1.5}"#, phys_gauss)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GaussArgs {
    /// Id prefix (default `gs`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `point` (sphere, default), `line` (cylinder) or `sheet` (pillbox).
    pub mode: Option<String>,
    /// Point charge in nC, signed, not zero (default 2). `point` only.
    pub q: Option<f64>,
    /// Line charge density in nC/m, signed, not zero (default 1). `line` only.
    pub lambda: Option<f64>,
    /// Sheet charge density in nC/m^2, signed, not zero (default 1). `sheet` only.
    pub sigma: Option<f64>,
    /// Radius in m of the sphere or cylinder (default 1.5, 0.3 to 6).
    pub r: Option<f64>,
    /// Cylinder length in m (default 2). `line` only.
    pub length: Option<f64>,
    /// Pillbox cap area in m^2 (default 0.5). `sheet` only.
    pub area: Option<f64>,
    /// Pillbox thickness in m, the distance between the caps (default 1.6). `sheet` only.
    pub thickness: Option<f64>,
    /// Distance in m of the charge from the middle of the surface (centre, axis or mid-plane); default 0.
    pub offset: Option<f64>,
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

pub(super) fn trim(v: f64) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" { "0".into() } else { s.into() }
}
pub(super) fn signed(v: f64) -> String {
    let s = sci(v);
    if v > 0.0 { format!("+{s}") } else { s }
}
pub(super) fn fin(v: f64, what: &str) -> Result<f64> {
    if v.is_finite() { Ok(v) } else { Err(ToolError(format!("{what} must be a finite number"))) }
}

#[derive(Clone, Copy)]
pub(super) struct Card {
    pub(super) r: [f64; 4],
    pub(super) sx: f64,
    pub(super) sy: f64,
}
impl Card {
    pub(super) fn w(&self) -> f64 {
        (self.r[2] - self.r[0]) * self.sx
    }
    pub(super) fn h(&self) -> f64 {
        (self.r[3] - self.r[1]) * self.sy
    }
    pub(super) fn pt(&self, x: f64, y: f64) -> [String; 2] {
        [n(self.r[0] + x / self.sx), n(self.r[1] + y / self.sy)]
    }
}

pub(super) struct Ctx {
    pub(super) id: String,
    pub(super) wid: String,
    pub(super) created: Vec<String>,
}
impl Ctx {
    pub(super) fn add(&mut self, d: &mut Doc, v: Value, fade: bool, at: f64) -> Result<String> {
        let id = v["id"].as_str().unwrap_or_default().to_string();
        fresh_check(d, &id)?;
        put(d, v);
        reveal(d, &id, at, 0.8, fade);
        self.created.push(id.clone());
        Ok(id)
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn text(&mut self, d: &mut Doc, name: &str, text: &str, at: [String; 2], color: &str, align: &str, t: f64) -> Result<()> {
        let v = text_obj(&format!("{}_{name}", self.id), &self.wid.clone(), text, at, 17.0, color, align);
        self.add(d, v, false, t)?;
        Ok(())
    }
    /// A polyline (`fill` = Some(colour) makes a closed, softly filled polygon).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn line(&mut self, d: &mut Doc, name: &str, label: &str, pts: Vec<[String; 2]>, color: &str, width: f64, dash: bool, fill: Option<&str>, t: f64) -> Result<String> {
        let mut v = json!({"id": format!("{}_{name}", self.id), "label": label, "type": if fill.is_some() { "polygon" } else { "polyline" }, "on": self.wid, "closed": fill.is_some(), "color": color, "width": width, "points": pts});
        if dash {
            v["dash"] = json!([8, 6]);
        }
        if let Some(f) = fill {
            v["fill"] = json!(f);
            v["fill_opacity"] = json!(0.1);
        }
        self.add(d, v, false, t)
    }
    /// A field arrow: a line from `from` to `to` (card px) with a filled triangle head at `to`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn arrow(&mut self, d: &mut Doc, name: &str, c: &Card, from: (f64, f64), to: (f64, f64), color: &str, t: f64) -> Result<()> {
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let l = dx.hypot(dy).max(1e-9);
        let (ux, uy) = (dx / l, dy / l);
        let head = 13.0f64.min(0.6 * l);
        let base = (to.0 - head * ux, to.1 - head * uy);
        self.line(d, name, "field line", vec![c.pt(from.0, from.1), c.pt(base.0, base.1)], color, 3.0, false, None, t)?;
        let pts = vec![c.pt(to.0, to.1), c.pt(base.0 - 0.45 * head * uy, base.1 + 0.45 * head * ux), c.pt(base.0 + 0.45 * head * uy, base.1 - 0.45 * head * ux)];
        let v = json!({"id": format!("{}_{name}_head", self.id), "label": "field arrowhead", "type": "polygon", "on": self.wid, "closed": true, "color": color, "width": 1, "fill": color, "fill_opacity": 1.0, "points": pts});
        self.add(d, v, false, t)?;
        Ok(())
    }
    /// A label on a dark chip, centred or left/right aligned at `(x, y)` (card px; `y` is the text middle).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn chip(&mut self, d: &mut Doc, name: &str, c: &Card, text: &str, x: f64, y: f64, align: &str, color: &str, t: f64) -> Result<()> {
        let w = CW * text.chars().count() as f64 + 12.0;
        let (x0, x1) = match align {
            "left" => (x - 6.0, x + w - 6.0),
            "right" => (x - w + 6.0, x + 6.0),
            _ => (x - w / 2.0, x + w / 2.0),
        };
        let pts = vec![c.pt(x0, y - 15.0), c.pt(x1, y - 15.0), c.pt(x1, y + 15.0), c.pt(x0, y + 15.0)];
        let v = json!({"id": format!("{}_{name}_bg", self.id), "label": "label background", "type": "polygon", "on": self.wid, "closed": true, "color": "#00000000", "width": 1, "fill": "#0b1224", "fill_opacity": 0.95, "points": pts});
        self.add(d, v, false, t)?;
        self.text(d, name, text, c.pt(x, y - 4.0), color, align, t)
    }
}

fn phys_gauss(s: &mut Session, a: GaussArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "gs".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let hold = fin(a.hold.unwrap_or(3.0), "hold")?;
    if hold <= 0.0 {
        return Err(ToolError("hold must be positive".into()));
    }
    let mode = a.mode.clone().unwrap_or_else(|| "point".into()).to_lowercase();
    if !["point", "line", "sheet"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (`point`, `line` or `sheet`)")));
    }
    let r = fin(a.r.unwrap_or(1.5), "r")?;
    if !(0.3..=6.0).contains(&r) {
        return Err(ToolError("r must be between 0.3 and 6 m".into()));
    }
    let off = fin(a.offset.unwrap_or(0.0), "offset")?;
    let len = fin(a.length.unwrap_or(2.0), "length")?;
    let area_a = fin(a.area.unwrap_or(0.5), "area")?;
    let thick = fin(a.thickness.unwrap_or(1.6), "thickness")?;
    if len <= 0.0 || len > 10.0 || area_a <= 0.0 || area_a > 10.0 || thick <= 0.0 || thick > 6.0 {
        return Err(ToolError("length must be in 0..10 m, area in 0..10 m^2 and thickness in 0..6 m".into()));
    }
    // the source: signed density in SI and the name of the quantity
    let (dens_nc, dens_name) = match mode.as_str() {
        "point" => (fin(a.q.unwrap_or(2.0), "q")?, "q"),
        "line" => (fin(a.lambda.unwrap_or(1.0), "lambda")?, "lambda"),
        _ => (fin(a.sigma.unwrap_or(1.0), "sigma")?, "sigma"),
    };
    if dens_nc == 0.0 {
        return Err(ToolError(format!("{dens_name} must not be zero")));
    }
    let edge = match mode.as_str() {
        "sheet" => thick / 2.0,
        _ => r,
    };
    if (off.abs() - edge).abs() < 0.05 {
        return Err(ToolError(format!("the charge sits on the surface (offset {} m): move it inside or outside by at least 0.05 m", trim(off))));
    }
    let dens = dens_nc * 1e-9;
    let (q_enc, area, surface) = match mode.as_str() {
        "point" => (g::q_enc_point(dens, off, r), g::sphere_area(r), "sphere"),
        "line" => (g::q_enc_line(dens, len, off, r), g::cylinder_area(r, len), "cylinder"),
        _ => (g::q_enc_sheet(dens, area_a, off, thick), g::pillbox_area(area_a), "pillbox"),
    };
    let inside = q_enc != 0.0;
    let flux = g::flux(q_enc);
    let centred = off.abs() < 1e-9;
    // E from symmetry (sheet: always, the field of an infinite sheet is uniform) or the mean normal field
    let sym = mode == "sheet" || centred;
    let e_val = if sym {
        match mode.as_str() {
            "point" => g::e_point(dens, r),
            "line" => g::e_line(dens, r),
            _ => g::e_sheet(dens),
        }
    } else {
        flux / area
    };
    if !sym && !inside {
        // nothing enclosed: the net flux is zero and so is the mean normal field
    }
    let sgn = if dens > 0.0 { 1.0 } else { -1.0 };
    let col = if dens > 0.0 { C_POS } else { C_NEG };

    let mut created: Vec<String> = vec![];
    let mut data = json!({});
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
        // the view box in the picture card and the metre scale
        let (vx0, vy0, vx1, vy1) = (18.0, 18.0, pc.w() - 18.0, pc.h() - 64.0);
        let (cxp, cyp) = ((vx0 + vx1) / 2.0, (vy0 + vy1) / 2.0);
        let (half_w_m, half_h_m) = match mode.as_str() {
            "point" => ((1.75 * r).max(if off.abs() > 1e-9 { 2.0 * (off.abs() + 0.5 * r) + 0.6 } else { 0.0 }), 1.55 * r),
            "line" => (1.9 * r.max(off.abs() + 0.5 * r), len / 2.0 + 0.25 * r + 0.95),
            _ => ((thick / 2.0 + off.abs() + 0.6).max(1.2 * thick) + 0.9, (area_a.sqrt() / 2.0 + 0.9).max(1.2)),
        };
        let ppm = ((vx1 - vx0) / 2.0 / half_w_m).min((vy1 - vy0) / 2.0 / half_h_m);
        let m = |x: f64, y: f64| -> (f64, f64) { (cxp + x * ppm, cyp + y * ppm) };
        let at = |x: f64, y: f64| -> [String; 2] {
            let (a, b) = m(x, y);
            pc.pt(a, b)
        };
        let atp = |x: f64, y: f64| -> [String; 2] { pc.pt(x, y) };
        let top_y = vy1 - 6.0;
        c.text(d, "title", match mode.as_str() {
            "point" => "Gauss: sphere around a point charge",
            "line" => "Gauss: cylinder around a line charge",
            _ => "Gauss: pillbox across a sheet",
        }, pc.pt(16.0, pc.h() - CARD_TITLE_DROP), C_TEXT, "left", start)?;
        let vb = vec![pc.pt(vx0, vy0), pc.pt(vx1, vy0), pc.pt(vx1, vy1), pc.pt(vx0, vy1)];
        c.add(d, json!({"id": format!("{id}_view"), "label": "picture area", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 1.5, "fill": "#0b1224", "fill_opacity": 0.9, "points": vb}), false, start)?;

        // helper: an arrow from `a` to `b` (card px), reversed for a negative charge
        let ends = |a: (f64, f64), b: (f64, f64)| if sgn > 0.0 { (a, b) } else { (b, a) };
        match mode.as_str() {
            "point" => {
                let rp = r * ppm;
                let cpt: Vec<[String; 2]> = (0..72).map(|k| { let th = k as f64 * std::f64::consts::TAU / 72.0; at(r * th.cos(), r * th.sin()) }).collect();
                c.line(d, "surface", "Gaussian sphere (cross-section)", cpt, C_SURF, 3.0, true, Some(C_SURF), start)?;
                let (qx, qy) = m(off, 0.0);
                let mut ray_pts: Vec<(f64, f64)> = vec![];
                for k in 0..6 {
                    let th = (30.0 + 60.0 * k as f64).to_radians();
                    let (ux, uy) = (th.cos(), th.sin());
                    // the longest ray that stays inside the view box
                    let mut len_px = (1.55 * rp + off.abs() * ppm).max(rp + 30.0);
                    for (lim, comp, base) in [(vx1 - 10.0, ux, qx), (vx0 + 10.0, ux, qx), (vy1 - 10.0, uy, qy), (vy0 + 10.0, uy, qy)] {
                        if comp.abs() > 1e-9 {
                            let t = (lim - base) / comp;
                            if t > 0.0 {
                                len_px = len_px.min(t);
                            }
                        }
                    }
                    let (f, t2) = ends((qx + 26.0 * ux, qy + 26.0 * uy), (qx + len_px * ux, qy + len_px * uy));
                    for i in 0..=((len_px / 6.0) as usize) {
                        ray_pts.push((qx + (26.0 + 6.0 * i as f64) * ux, qy + (26.0 + 6.0 * i as f64) * uy));
                    }
                    c.arrow(d, &format!("ray{k}"), &pc, f, t2, C_E, start)?;
                    if k == 0 {
                        c.text(d, "e_lbl", "E", atp((qx + (len_px + 16.0) * ux).clamp(vx0 + 14.0, vx1 - 14.0), (qy + (len_px + 16.0) * uy - 4.0).clamp(vy0 + 14.0, vy1 - 14.0)), C_E, "center", start)?;
                    }
                }
                let pid = format!("{id}_charge");
                c.add(d, json!({"id": pid, "label": if dens > 0.0 { "positive charge" } else { "negative charge" }, "type": "point", "on": wid, "x": atp(qx, qy)[0], "y": atp(qx, qy)[1], "radius": 14, "color": col}), true, start)?;
                if look {
                    lit_point(d, &pid, col);
                }
                c.text(d, "sign", if dens > 0.0 { "+" } else { "-" }, atp(qx, qy - 6.0), "#ffffff", "center", start)?;
                // the charge label goes on the side of the charge (right, else left) that stays clear of the sphere line and the view edge
                let lt = format!("{} nC", signed(dens_nc));
                let wchip = CW * lt.chars().count() as f64 + 12.0;
                let cross = |x0: f64, x1: f64| [cxp - rp, cxp + rp].iter().any(|e| *e > x0 - 4.0 && *e < x1 + 4.0);
                let right_ok = qx + 40.0 + wchip < vx1 - 4.0 && !cross(qx + 36.0, qx + 40.0 + wchip);
                if right_ok {
                    c.chip(d, "q_lbl", &pc, &lt, qx + 46.0, qy, "left", col, start)?;
                } else {
                    c.chip(d, "q_lbl", &pc, &lt, qx - 46.0, qy, "right", col, start)?;
                }
                // the surface label: the first spot that touches no ray, the charge, its label or the view edge
                let sl = "Sphere".to_string();
                let wl = CW * sl.chars().count() as f64 + 12.0;
                let qbox = if right_ok { (qx + 46.0 + wchip / 2.0 - 6.0, qy) } else { (qx - 46.0 - wchip / 2.0 + 6.0, qy) };
                let spots = [(cxp - rp - 16.0 - wl / 2.0, cyp), (cxp, cyp + rp + 24.0), (cxp, cyp - rp - 24.0), (cxp + 0.55 * (rp + 24.0) + wl / 2.0, cyp + 0.85 * (rp + 24.0)), (cxp - 0.55 * (rp + 24.0) - wl / 2.0, cyp - 0.85 * (rp + 24.0)), (cxp - 0.55 * (rp + 24.0) - wl / 2.0, cyp + 0.85 * (rp + 24.0)), (cxp + 0.55 * (rp + 24.0) + wl / 2.0, cyp - 0.85 * (rp + 24.0))];
                let mut best = (usize::MAX, spots[0]);
                for sp in spots {
                    let inside = sp.0 - wl / 2.0 > vx0 + 4.0 && sp.0 + wl / 2.0 < vx1 - 4.0 && sp.1 - 17.0 > vy0 + 4.0 && sp.1 + 17.0 < vy1 - 4.0;
                    let mut h = ray_pts.iter().filter(|p| (p.0 - sp.0).abs() < wl / 2.0 + 3.0 && (p.1 - sp.1).abs() < 18.0).count();
                    if (qbox.0 - sp.0).abs() < wchip / 2.0 + wl / 2.0 && (qbox.1 - sp.1).abs() < 32.0 {
                        h += 100;
                    }
                    if (qx - sp.0).abs() < wl / 2.0 + 18.0 && (qy - sp.1).abs() < 32.0 {
                        h += 100;
                    }
                    if !inside {
                        h += 1000;
                    }
                    if h < best.0 {
                        best = (h, sp);
                    }
                }
                c.chip(d, "surf_lbl", &pc, &sl, best.1 .0, best.1 .1, "center", C_SURF, start)?;
            }
            "line" => {
                let (hh, rr) = (len / 2.0, r);
                let ell = |yc: f64| -> Vec<[String; 2]> { (0..72).map(|k| { let th = k as f64 * std::f64::consts::TAU / 72.0; at(rr * th.cos(), yc + 0.25 * rr * th.sin()) }).collect() };
                let body = vec![at(-rr, -hh), at(rr, -hh), at(rr, hh), at(-rr, hh)];
                c.line(d, "surface", "Gaussian cylinder (side view)", body, C_SURF, 3.0, false, Some(C_SURF), start)?;
                c.line(d, "cap_top", "top cap", ell(hh), C_SURF, 2.0, true, None, start)?;
                c.line(d, "cap_bot", "bottom cap", ell(-hh), C_SURF, 2.0, true, None, start)?;
                // the line charge, full height
                let ytop = half_h_m - 0.25;
                c.line(d, "wire", "line charge", vec![at(off, -ytop), at(off, ytop)], col, 6.0, false, None, start)?;
                for k in 0..2 {
                    let yy = if k == 0 { hh / 2.0 } else { -hh / 2.0 };
                    let (lx, ly) = m(off, yy);
                    let reach = (rr * 1.0 + 0.5) * ppm;
                    for (si, dir) in [1.0f64, -1.0].iter().enumerate() {
                        let far = (lx + dir * (reach + off.abs() * ppm * if *dir * off.signum() > 0.0 { 1.0 } else { 0.0 }).min(vx1 - 12.0 - lx).max(0.0)).clamp(vx0 + 12.0, vx1 - 12.0);
                        let far = if *dir > 0.0 { far.max(lx + 40.0) } else { far.min(lx - 40.0) };
                        let (f, t2) = ends((lx + dir * 10.0, ly), (far, ly));
                        c.arrow(d, &format!("ray{k}{si}"), &pc, f, t2, C_E, start)?;
                    }
                }
                let (lx, ly) = m(off, hh / 2.0);
                let reach = (rr + 0.5) * ppm;
                c.text(d, "e_lbl", "E", atp((lx + reach + 16.0).min(vx1 - 16.0), ly + 14.0), C_E, "center", start)?;
                let lt = format!("λ = {} nC/m", signed(dens_nc));
                let (lx0, _) = m(off, 0.0);
                if lx0 + 16.0 + CW * (lt.chars().count() as f64) < vx1 - 6.0 {
                    c.chip(d, "q_lbl", &pc, &lt, lx0 + 16.0, top_y - 14.0, "left", col, start)?;
                } else {
                    c.chip(d, "q_lbl", &pc, &lt, lx0 - 16.0, top_y - 14.0, "right", col, start)?;
                }
                let (_, yb) = m(0.0, -hh - 0.25 * rr);
                c.chip(d, "surf_lbl", &pc, "Cylinder", m(off.min(0.0), 0.0).0 - 18.0, yb - 24.0, "right", C_SURF, start)?;
            }
            _ => {
                let s = area_a.sqrt();
                let (x0b, x1b) = (off - thick / 2.0, off + thick / 2.0);
                c.line(d, "wire", "charged sheet", vec![atp(m(0.0, 0.0).0, vy0 + 8.0), atp(m(0.0, 0.0).0, vy1 - 8.0)], col, 6.0, false, None, start)?;
                let body = vec![at(x0b, -s / 2.0), at(x1b, -s / 2.0), at(x1b, s / 2.0), at(x0b, s / 2.0)];
                c.line(d, "surface", "Gaussian pillbox (cross-section)", body, C_SURF, 3.0, true, Some(C_SURF), start)?;
                let (sx0, _) = m(0.0, 0.0);
                for k in 0..2 {
                    let yy = if k == 0 { s / 4.0 } else { -s / 4.0 };
                    let (_, ly) = m(0.0, yy);
                    let xr = m(x1b.max(0.0) + 0.7, 0.0).0.min(vx1 - 12.0);
                    let xl = m(x0b.min(0.0) - 0.7, 0.0).0.max(vx0 + 12.0);
                    let (f, t2) = ends((sx0 + 10.0, ly), (xr, ly));
                    c.arrow(d, &format!("ray{k}r"), &pc, f, t2, C_E, start)?;
                    let (f, t2) = ends((sx0 - 10.0, ly), (xl, ly));
                    c.arrow(d, &format!("ray{k}l"), &pc, f, t2, C_E, start)?;
                }
                let xr = m(x1b.max(0.0) + 0.7, 0.0).0.min(vx1 - 12.0);
                let (_, ly) = m(0.0, s / 4.0);
                c.text(d, "e_lbl", "E", atp(xr - 2.0, ly + 24.0), C_E, "center", start)?;
                let lt = format!("σ = {} nC/m^2", signed(dens_nc));
                if sx0 + 16.0 + CW * (lt.chars().count() as f64) < vx1 - 6.0 {
                    c.chip(d, "q_lbl", &pc, &lt, sx0 + 16.0, top_y - 14.0, "left", col, start)?;
                } else {
                    c.chip(d, "q_lbl", &pc, &lt, sx0 - 16.0, top_y - 14.0, "right", col, start)?;
                }
                let pl = "Pillbox".to_string();
                let yb = m(0.0, -s / 2.0).1 - 30.0;
                let right_ok = sx0 + 16.0 + CW * (pl.chars().count() as f64) < vx1 - 6.0 && off <= thick / 2.0 + 1e-9;
                if right_ok {
                    c.chip(d, "surf_lbl", &pc, &pl, sx0 + 16.0, yb, "left", C_SURF, start)?;
                } else {
                    c.chip(d, "surf_lbl", &pc, &pl, sx0 - 16.0, yb, "right", C_SURF, start)?;
                }
            }
        }
        // scale bar
        let bar_m = nice_step(half_w_m / 4.0);
        let (sbx, sby) = (vx1 - 22.0 - bar_m * ppm, vy0 + 30.0);
        c.line(d, "scale", "scale bar", vec![pc.pt(sbx, sby), pc.pt(sbx + bar_m * ppm, sby)], C_TEXT, 3.0, false, None, start)?;
        c.text(d, "scale_lbl", &format!("{} m", trim(bar_m)), pc.pt(sbx + bar_m * ppm / 2.0, sby + 24.0), C_TEXT, "center", start)?;

        // ---- readouts
        let mut lines: Vec<(String, String)> = vec![];
        let eq = |t: &str, colr: &str| (t.to_string(), colr.to_string());
        let nc = signed(dens_nc);
        let qline = if inside { format!("q_enc = {} nC (inside)", signed(q_enc * 1e9)) } else { "q_enc = 0 (charge outside)".to_string() };
        let flux_s = if inside { sci(flux) } else { "0".into() };
        match mode.as_str() {
            "point" => {
                lines.push(eq(&format!("Sphere: r = {} m", trim(r)), C_SURF));
                lines.push(eq(&format!("q = {nc} nC at x = {} m", trim(off)), col));
                lines.push(eq(&qline, C_TEXT));
                lines.push(eq("Phi = q_enc / eps0", C_TEXT));
                lines.push(eq(&format!("    = {flux_s} N m^2/C"), C_TEXT));
                if sym {
                    lines.push(eq("Phi = E (4π r^2)", C_TEXT));
                    lines.push(eq(&format!("4π r^2 = {} m^2", sci(area)), C_MUTED));
                    lines.push(eq(&format!("E = {} N/C", sci(e_val)), C_EVEC));
                } else if inside {
                    lines.push(eq("Off centre: E not uniform", C_MUTED));
                    lines.push(eq(&format!("Mean E_n = Phi / {} m^2", sci(area)), C_EVEC));
                    lines.push(eq(&format!("         = {} N/C", sci(e_val)), C_EVEC));
                } else {
                    lines.push(eq("Flux in = flux out, Phi = 0", C_EVEC));
                }
            }
            "line" => {
                lines.push(eq(&format!("Cylinder: r = {}, L = {} m", trim(r), trim(len)), C_SURF));
                lines.push(eq(&format!("lambda = {nc} nC/m, off {} m", trim(off)), col));
                lines.push(eq(&if inside { format!("q_enc = lambda L = {} nC", signed(q_enc * 1e9)) } else { "q_enc = 0 (line outside)".into() }, C_TEXT));
                lines.push(eq("Phi = q_enc / eps0", C_TEXT));
                lines.push(eq(&format!("    = {flux_s} N m^2/C"), C_TEXT));
                if sym {
                    lines.push(eq("Phi = E (2π r L)", C_TEXT));
                    lines.push(eq(&format!("2π r L = {} m^2", sci(area)), C_MUTED));
                    lines.push(eq("E = lambda / (2π eps0 r)", C_EVEC));
                    lines.push(eq(&format!("  = {} N/C", sci(e_val)), C_EVEC));
                } else if inside {
                    lines.push(eq("Off axis: E not uniform", C_MUTED));
                    lines.push(eq(&format!("Mean E_n = Phi / {} m^2", sci(area)), C_EVEC));
                    lines.push(eq(&format!("         = {} N/C", sci(e_val)), C_EVEC));
                } else {
                    lines.push(eq("Flux in = flux out, Phi = 0", C_EVEC));
                }
            }
            _ => {
                lines.push(eq(&format!("A = {} m^2, h = {} m", trim(area_a), trim(thick)), C_SURF));
                lines.push(eq(&format!("sigma = {nc} nC/m^2, off {} m", trim(off)), col));
                lines.push(eq(&if inside { format!("q_enc = sigma A = {} nC", signed(q_enc * 1e9)) } else { "q_enc = 0 (box misses sheet)".into() }, C_TEXT));
                lines.push(eq("Phi = q_enc / eps0", C_TEXT));
                lines.push(eq(&format!("    = {flux_s} N m^2/C"), C_TEXT));
                if inside {
                    lines.push(eq("Phi = E (2 A)", C_TEXT));
                    lines.push(eq(&format!("2 A = {} m^2", sci(area)), C_MUTED));
                } else {
                    lines.push(eq("Phi = E A - E A = 0", C_TEXT));
                }
                lines.push(eq("E = sigma/eps0/2", C_EVEC));
                lines.push(eq(&format!("  = {} N/C", sci(e_val)), C_EVEC));
            }
        }
        lines.push(eq("eps0 = 8.854e-12 F/m", C_MUTED));
        c.text(d, "rd_title", "Readouts", rd.pt(16.0, rd.h() - CARD_TITLE_DROP), C_MUTED, "left", start)?;
        for (i, (t, colr)) in lines.iter().enumerate() {
            c.text(d, &format!("rd{}", i + 1), t, rd.pt(16.0, rd.h() - 84.0 - 38.0 * i as f64), colr, "left", start)?;
        }

        data = json!({"mode": mode, "surface": surface, "q_enc_nc": q_enc * 1e9, "inside": inside, "flux": flux, "area": area,
            "e": e_val, "e_from_symmetry": sym, "e_times_area": e_val * area, "offset": off, "eps0": g::EPS0,
            "map": {"sx": w.sx, "sy": w.sy, "view": {"x0": r6(pc.r[0] + vx0 / w.sx), "y0": r6(pc.r[1] + vy0 / w.sy), "x1": r6(pc.r[0] + vx1 / w.sx), "y1": r6(pc.r[1] + vy1 / w.sy), "xr": [-half_w_m, half_w_m], "yr": [-half_h_m, half_h_m]}},
            "start": start, "end": r3(t_end), "motion_end": r3(t_end)});
        if look {
            for lid in c.created.clone() {
                if lid.contains("_ray") && !lid.ends_with("_head") {
                    set_style(d, &lid, glow_style(C_E, 6.0, 0.6));
                }
            }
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
    let summary = format!("gauss `{id}` ({surface} around {mode} charge): q_enc = {} nC, Phi = {} N m^2/C, E = {} N/C", sci(q_enc * 1e9), sci(flux), sci(e_val));
    Ok(Outcome::new(summary).created(created).data(data))
}
