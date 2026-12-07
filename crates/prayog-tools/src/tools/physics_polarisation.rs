//! Physics toolset: `phys_polarisation`. Modes `malus` (unpolarised light, a polariser leaves I0/2, an analyser at angle theta
//! passes I = I1 cos^2 theta), `third` (up to three polarisers at given axes: crossed polarisers pass nothing, a middle one at
//! 45 degrees restores I0/8) and `brewster` (theta_B = atan(n2/n1): the reflected ray is fully polarised, reflected and
//! refracted rays are 90 degrees apart, Rp = 0). Closed forms in `crate::physics::polarisation`. Static pictures on cards.
use super::build::n;
use super::physics::*;
use super::physics_look::{CARD_TITLE_DROP, auto_look, hide_world_scale, is_25d, put_plate_rect, set_style};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::polarisation as po;
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

const C_BEAM: &str = "#ffd166";
const C_POL: &str = "#ff8a65";
const C_AX: &str = "#ff8a65";
const C_NORM: &str = "#9aa5b8";
const C_GLASS: &str = "#8fc7e8";
const C_I: &str = "#58c4dd";
const C_E: &str = "#81c784";
const C_WHITE: &str = "#f4f4f4";

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_polarisation", "physics", 2, "Polarisation of light. `mode: \"malus\"` (default): unpolarised light I0 meets a polariser (axis vertical, 0 degrees) and leaves with I1 = I0/2, then an analyser at angle `theta_deg` to it passes I2 = I1 cos^2(theta) (Malus's law); the beam runs left to right with polarisation double-arrows in each region (unpolarised = several directions), slatted discs for the polariser and analyser with their axes, an intensity bar after each stage, readouts I1 and I2 and a graph of I against theta with the current theta marked. `mode: \"third\"`: a train of 2 or 3 polarisers with absolute axis angles `angles` (default [0, 45, 90]); the classic result is that crossed polarisers (0 and 90) pass nothing but a middle one at 45 degrees gives I0/8; the graph sweeps the middle polariser's angle (the last one's with two). `mode: \"brewster\"`: light at the Brewster angle theta_B = atan(n2/n1) (`n1` default 1, `n2` default 1.5: 56.31 degrees for glass) meets a flat interface; the reflected ray is fully polarised perpendicular to the plane of incidence (dots), the refracted ray is partly polarised (arrows and a dot), the reflected and refracted rays are 90 degrees apart (theta_B + theta_r = 90), with the angle marks, readouts and a graph of the Fresnel reflectances Rs and Rp against angle (Rp = 0 at theta_B). Returns the intensities or angles and the map to the scene.", PolArgs, r#"{"id":"pl","mode":"malus","theta_deg":30}"#, phys_polarisation)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PolArgs {
    /// Id prefix (default `pl`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `malus` (default), `third` or `brewster`.
    pub mode: Option<String>,
    /// Mode `malus`: angle of the analyser's axis to the polariser's in degrees (0 to 180, default 30).
    pub theta_deg: Option<f64>,
    /// Mode `third`: 2 or 3 polariser axis angles in degrees from the vertical (-180 to 180; default [0, 45, 90]).
    pub angles: Option<Vec<f64>>,
    /// Mode `brewster`: refractive index of the incident medium (1 to 3, default 1).
    pub n1: Option<f64>,
    /// Mode `brewster`: refractive index of the second medium (1 to 3, default 1.5, glass).
    pub n2: Option<f64>,
    /// Drawing area `[x_min, y_min, x_max, y_max]` in world metres (default: inset in the world).
    pub rect: Option<[f64; 4]>,
    /// Drawing area `[width, height]` in metres, centred in the world (instead of `rect`).
    pub size: Option<[f64; 2]>,
    /// Look: `2.5d` (default; inherits the world's `style`) or `flat`.
    pub style: Option<String>,
    /// Fade every object this tool created out over 0.45 s after it is shown (default false).
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline).
    pub start: Option<f64>,
}

fn f2(v: f64) -> String {
    let s = format!("{v:.2}");
    if s == "-0.00" { "0.00".into() } else { s }
}
fn trim(v: f64) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" { "0".into() } else { s.into() }
}
fn fin(v: f64, what: &str) -> Result<f64> {
    if v.is_finite() { Ok(v) } else { Err(ToolError(format!("{what} must be a finite number"))) }
}
/// `I0/8`, `I0/2`, `0.375 I0` or `0` for an intensity given as a fraction of I0.
fn frac(i: f64) -> String {
    if i.abs() < 1e-9 {
        return "0".into();
    }
    for den in [1.0, 2.0, 4.0, 8.0, 16.0] {
        if (i * den - 1.0).abs() < 1e-9 {
            return if den == 1.0 { "I0".into() } else { format!("I0/{den}") };
        }
    }
    format!("{} % of I0", trim(i * 100.0))
}

type P = (f64, f64);
fn add(p: P, q: P) -> P {
    (p.0 + q.0, p.1 + q.1)
}
fn mul(p: P, k: f64) -> P {
    (p.0 * k, p.1 * k)
}
fn dir(deg: f64) -> P {
    (deg.to_radians().cos(), deg.to_radians().sin())
}
/// Direction of an axis `a` degrees counter-clockwise from the vertical.
fn axis_dir(a: f64) -> P {
    (-a.to_radians().sin(), a.to_radians().cos())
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
    fn p(&self, p: P) -> [String; 2] {
        self.pt(p.0, p.1)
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
    /// A value label (numbers carry their unit).
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, d: &mut Doc, name: &str, text: &str, at: [String; 2], color: &str, align: &str, t: f64) -> Result<String> {
        let v = text_obj(&format!("{}_{name}", self.id), &self.wid.clone(), text, at, 17.0, color, align);
        self.add(d, v, false, t)
    }
    /// Prose or a formula line.
    #[allow(clippy::too_many_arguments)]
    fn caption(&mut self, d: &mut Doc, name: &str, text: &str, at: [String; 2], color: &str, align: &str, t: f64) -> Result<String> {
        let v = text_obj(&format!("{}_{name}", self.id), &self.wid.clone(), text, at, 17.0, color, align);
        self.add(d, v, false, t)
    }
    fn tick(&mut self, d: &mut Doc, name: &str, text: &str, at: [String; 2], align: &str, t: f64) -> Result<String> {
        let mut v = text_obj(&format!("{}_{name}", self.id), &self.wid.clone(), text, at, 17.0, C_MUTED, align);
        v["label"] = json!("tick label");
        self.add(d, v, false, t)
    }
    fn title(&mut self, d: &mut Doc, name: &str, text: &str, at: [String; 2], t: f64) -> Result<String> {
        let mut v = text_obj(&format!("{}_{name}", self.id), &self.wid.clone(), text, at, 17.0, C_TEXT, "left");
        v["role"] = json!("title");
        self.add(d, v, false, t)
    }
    #[allow(clippy::too_many_arguments)]
    fn seg(&mut self, d: &mut Doc, name: &str, from: [String; 2], to: [String; 2], color: &str, width: f64, dash: bool, arrow: bool, label: &str, t: f64) -> Result<String> {
        let mut v = seg_obj(&format!("{}_{name}", self.id), &self.wid.clone(), from, to, color, width, arrow);
        v["label"] = json!(label);
        if dash {
            v["dash"] = json!([8, 6]);
        }
        self.add(d, v, false, t)
    }
    #[allow(clippy::too_many_arguments)]
    fn seg_p(&mut self, d: &mut Doc, c: &Card, name: &str, a: P, b: P, color: &str, width: f64, dash: bool, arrow: bool, label: &str, t: f64) -> Result<String> {
        self.seg(d, name, c.p(a), c.p(b), color, width, dash, arrow, label, t)
    }
    #[allow(clippy::too_many_arguments)]
    fn line(&mut self, d: &mut Doc, name: &str, label: &str, pts: Vec<[String; 2]>, color: &str, width: f64, t: f64) -> Result<String> {
        let v = json!({"id": format!("{}_{name}", self.id), "label": label, "type": "polyline", "on": self.wid, "closed": false, "color": color, "width": width, "points": pts});
        self.add(d, v, false, t)
    }
    #[allow(clippy::too_many_arguments)]
    fn poly(&mut self, d: &mut Doc, name: &str, label: &str, pts: Vec<[String; 2]>, color: &str, width: f64, fill: Option<f64>, t: f64) -> Result<String> {
        let mut v = json!({"id": format!("{}_{name}", self.id), "label": label, "type": "polygon", "on": self.wid, "closed": true, "color": color, "width": width, "points": pts});
        if let Some(o) = fill {
            v["fill"] = json!(color);
            v["fill_opacity"] = json!(o);
        }
        self.add(d, v, false, t)
    }
    #[allow(clippy::too_many_arguments)]
    fn dot(&mut self, d: &mut Doc, name: &str, label: &str, at: [String; 2], radius: f64, color: &str, t: f64) -> Result<String> {
        self.add(d, json!({"id": format!("{}_{name}", self.id), "label": label, "type": "point", "on": self.wid, "x": at[0], "y": at[1], "radius": radius, "color": color}), true, t)
    }
    /// A double-headed arrow centred on `ctr` along unit vector `v`, half length `h` (one polyline).
    #[allow(clippy::too_many_arguments)]
    fn dbl(&mut self, d: &mut Doc, c: &Card, name: &str, label: &str, ctr: P, v: P, h: f64, color: &str, width: f64, t: f64) -> Result<String> {
        let hh = (h * 0.32).clamp(4.0, 9.0);
        let p = (-v.1, v.0);
        let (a, b) = (add(ctr, mul(v, h)), add(ctr, mul(v, -h)));
        let head = |tip: P, s: f64, k: f64| add(add(tip, mul(v, -s * hh)), mul(p, k * hh * 0.55));
        let pts = [a, head(a, 1.0, 1.0), a, head(a, 1.0, -1.0), a, b, head(b, -1.0, 1.0), b, head(b, -1.0, -1.0)];
        self.line(d, name, label, pts.iter().map(|q| c.p(*q)).collect(), color, width, t)
    }
    /// An arc around `c0` from direction `a0` to `a1` (degrees).
    #[allow(clippy::too_many_arguments)]
    fn arc(&mut self, d: &mut Doc, c: &Card, name: &str, label: &str, c0: P, r: f64, a0: f64, a1: f64, color: &str, t: f64) -> Result<String> {
        let k = 14;
        let pts: Vec<[String; 2]> = (0..=k).map(|j| c.p(add(c0, mul(dir(a0 + (a1 - a0) * j as f64 / k as f64), r)))).collect();
        self.line(d, name, label, pts, color, 2.5, t)
    }
}

fn drawing_rect(a: &PolArgs, w: &World, min: (f64, f64)) -> Result<[f64; 4]> {
    let (xw, yh) = (w.x[1] - w.x[0], w.y[1] - w.y[0]);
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
    let (rw, rh) = ((rc[2] - rc[0]) * w.sx, (rc[3] - rc[1]) * w.sy);
    if rw < min.0 || rh < min.1 {
        return Err(ToolError(format!("the drawing area ({} by {} px) is too small for the picture, graph and readouts (needs at least {} by {} px): enlarge `rect` or `size`", rw.round(), rh.round(), min.0, min.1)));
    }
    Ok(rc)
}

fn panel(c: &mut Ctx, d: &mut Doc, w: &World, look: bool, name: &str, r: [f64; 4], start: f64) -> Result<()> {
    let pid = format!("plate_{}_{name}", c.id);
    if look {
        put_plate_rect(d, &pid, &c.wid.clone(), w, r, start, &mut c.created)
    } else {
        let q = vec![[n(r[0]), n(r[1])], [n(r[2]), n(r[1])], [n(r[2]), n(r[3])], [n(r[0]), n(r[3])]];
        c.add(d, json!({"id": pid, "label": "panel", "type": "polygon", "on": c.wid, "closed": true, "color": C_MUTED, "width": 2, "points": q}), true, start).map(|_| ())
    }
}

/// A graph frame inside card `gc`: axes, ticks and labels; returns the pixel mappers' parameters `(gx0, gx1, gy0, gy1)`.
#[allow(clippy::too_many_arguments)]
fn frame(c: &mut Ctx, d: &mut Doc, gc: &Card, xticks: &[f64], yticks: &[(f64, String)], xmax: f64, ymax: f64, xlab: &str, t: f64) -> Result<(f64, f64, f64, f64)> {
    let (gw, gh) = (gc.w(), gc.h());
    let (gx0, gx1, gy0, gy1) = (58.0, gw - 16.0, 52.0, gh - 52.0);
    let px = |x: f64| gx0 + (gx1 - gx0) * x / xmax;
    let py = |y: f64| gy0 + (gy1 - gy0) * y / ymax;
    c.seg(d, "g_x", gc.pt(gx0, gy0), gc.pt(gx1, gy0), C_MUTED, 2.0, false, false, "angle axis", t)?;
    c.seg(d, "g_y", gc.pt(gx0, gy0), gc.pt(gx0, gy1), C_MUTED, 2.0, false, false, "intensity axis", t)?;
    for &x in xticks {
        c.seg(d, &format!("g_xt{}", x as i64), gc.pt(px(x), gy0), gc.pt(px(x), gy0 - 5.0), C_MUTED, 2.0, false, false, "tick", t)?;
        c.tick(d, &format!("g_xt{}_lbl", x as i64), &trim(x), gc.pt(px(x), gy0 - 16.0), "center", t)?;
    }
    c.caption(d, "g_xlab", xlab, gc.pt((gx0 + gx1) / 2.0, 11.0), C_MUTED, "center", t)?;
    for (k, (y, lab)) in yticks.iter().enumerate() {
        c.seg(d, &format!("g_yt{k}"), gc.pt(gx0 - 5.0, py(*y)), gc.pt(gx0, py(*y)), C_MUTED, 2.0, false, false, "tick", t)?;
        c.tick(d, &format!("g_yt{k}_lbl"), lab, gc.pt(gx0 - 8.0, py(*y)), "right", t)?;
    }
    Ok((gx0, gx1, gy0, gy1))
}

/// Everything the beam figure draws: stages, glyphs, discs, bars.
#[allow(clippy::too_many_arguments)]
fn draw_beam(c: &mut Ctx, d: &mut Doc, bc: &Card, axes: &[f64], inten: &[f64], names: &[&str], look: bool, start: f64) -> Result<()> {
    let (w, h) = (bc.w(), bc.h());
    let np = axes.len();
    let yb = h - 96.0 - (CARD_TITLE_DROP - 24.0);
    let rad = 34.0;
    let xp: Vec<f64> = (0..np).map(|k| 76.0 + (w - 136.0) * (k + 1) as f64 / (np + 1) as f64).collect();
    let mut edge = vec![76.0];
    edge.extend(xp.iter().cloned());
    edge.push(w - 60.0);
    // beam regions
    for r in 0..=np {
        let i = if r == 0 { 1.0 } else { inten[r - 1] };
        let (x0, x1) = (edge[r] + if r > 0 { rad + 4.0 } else { 8.0 }, edge[r + 1] - if r < np { rad + 4.0 } else { 0.0 });
        let lab = if r == 0 { "beam before the polariser".to_string() } else { format!("beam after polariser {r}") };
        if i > 1e-9 {
            c.seg_p(d, bc, &format!("beam{r}"), (x0, yb), (x1, yb), C_BEAM, 1.5 + 6.0 * i, false, false, &lab, start)?;
        } else {
            c.seg_p(d, bc, &format!("beam{r}"), (x0, yb), (x1, yb), C_NORM, 1.5, true, false, "no light", start)?;
        }
    }
    c.dot(d, "source", "light source", bc.pt(76.0, yb), 6.0, C_BEAM, start)?;
    c.caption(d, "source_lbl", "unpolarised", bc.pt(76.0, yb + 26.0), C_TEXT, "center", start)?;
    c.seg_p(d, bc, "screen", (w - 60.0, yb - 30.0), (w - 60.0, yb + 30.0), C_TEXT, 4.0, false, false, "screen", start)?;
    c.caption(d, "screen_lbl", "screen", bc.pt(w - 60.0, yb + 46.0), C_TEXT, "center", start)?;
    // polarisation glyphs, one per region
    for r in 0..=np {
        let xm = (edge[r] + edge[r + 1]) / 2.0;
        let i = if r == 0 { 1.0 } else { inten[r - 1] };
        if r == 0 {
            for (k, a) in [0.0, 45.0, 90.0, 135.0].iter().enumerate() {
                c.dbl(d, bc, &format!("g0_{k}"), "unpolarised direction", (xm, yb), axis_dir(*a), 26.0, C_MUTED, 2.5, start)?;
            }
        } else if i > 1e-9 {
            c.dbl(d, bc, &format!("g{r}"), "polarisation direction", (xm, yb), axis_dir(axes[r - 1]), 26.0, C_POL, 3.0, start)?;
        } else {
            c.caption(d, &format!("g{r}_lbl"), "no light", bc.pt(xm, yb + 26.0), C_TEXT, "center", start)?;
        }
    }
    // polarisers as slatted discs
    for k in 0..np {
        let ctr = (xp[k], yb);
        let pts: Vec<[String; 2]> = (0..28).map(|j| bc.p(add(ctr, mul(dir(360.0 * j as f64 / 28.0), rad)))).collect();
        let did = c.poly(d, &format!("disc{k}"), "polariser disc", pts, C_GLASS, 2.5, Some(0.2), start)?;
        if look {
            set_style(d, &did, json!({"gradient": {"kind": "radial", "stops": ["lighter:0.45", C_GLASS, "darker:0.4"]},
                "shadow": {"dx": 0, "dy": 6, "blur": 12, "color": "#000000", "opacity": 0.5}}));
        }
        let v = axis_dir(axes[k]);
        let p = (v.1, -v.0);
        for j in -3..=3 {
            let t = rad * 0.25 * j as f64;
            let half = (rad * rad - t * t).sqrt() * 0.94;
            let m = add(ctr, mul(p, t));
            c.seg_p(d, bc, &format!("slat{k}_{}", j + 3), add(m, mul(v, -half)), add(m, mul(v, half)), C_NORM, 1.2, false, false, "polariser slat", start)?;
        }
        c.dbl(d, bc, &format!("axis{k}"), "transmission axis", ctr, v, rad - 6.0, C_AX, 3.0, start)?;
        c.caption(d, &format!("name{k}"), names[k], bc.pt(xp[k], yb + rad + 20.0), C_TEXT, "center", start)?;
        c.text(d, &format!("axis{k}_txt"), &format!("axis {}°", trim(axes[k])), bc.pt(xp[k], yb - rad - 20.0), C_AX, "center", start)?;
    }
    // intensity bars
    let (base, hb, bw) = (34.0, 56.0, 26.0);
    for r in 0..=np {
        let xm = (edge[r] + edge[r + 1]) / 2.0;
        let i = if r == 0 { 1.0 } else { inten[r - 1] };
        let q = |x: f64, y: f64| bc.pt(x, y);
        c.poly(d, &format!("barref{r}"), "full-intensity frame", vec![q(xm - bw / 2.0, base), q(xm + bw / 2.0, base), q(xm + bw / 2.0, base + hb), q(xm - bw / 2.0, base + hb)], C_MUTED, 1.5, None, start)?;
        if i > 1e-9 {
            c.poly(d, &format!("bar{r}"), "intensity bar", vec![q(xm - bw / 2.0, base), q(xm + bw / 2.0, base), q(xm + bw / 2.0, base + hb * i), q(xm - bw / 2.0, base + hb * i)], C_BEAM, 1.0, Some(0.9), start)?;
        }
        let txt = if r == 0 { "I0".to_string() } else { format!("I{r} = {}", frac(i)) };
        c.caption(d, &format!("bar{r}_lbl"), &txt, bc.pt(xm, base - 17.0), C_BEAM, "center", start)?;
    }
    Ok(())
}

fn phys_polarisation(s: &mut Session, a: PolArgs) -> Result<Outcome> {
    let mode = a.mode.clone().unwrap_or_else(|| "malus".into()).to_lowercase();
    if !["malus", "third", "brewster"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (`malus`, `third` or `brewster`)")));
    }
    let id = a.id.clone().unwrap_or_else(|| "pl".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let brew = mode == "brewster";
    if !brew && (a.n1.is_some() || a.n2.is_some()) {
        return Err(ToolError("`n1` and `n2` are only used in mode `brewster`".into()));
    }
    if mode != "malus" && a.theta_deg.is_some() {
        return Err(ToolError("`theta_deg` is only used in mode `malus` (mode `third` takes `angles`)".into()));
    }
    if mode != "third" && a.angles.is_some() {
        return Err(ToolError("`angles` is only used in mode `third` (mode `malus` takes `theta_deg`)".into()));
    }
    let (n1, n2) = (fin(a.n1.unwrap_or(1.0), "n1")?, fin(a.n2.unwrap_or(1.5), "n2")?);
    if brew {
        for (v, nm) in [(n1, "n1"), (n2, "n2")] {
            if !(1.0..=3.0).contains(&v) {
                return Err(ToolError(format!("{nm} = {} is outside 1 to 3", trim(v))));
            }
        }
    }
    let theta = fin(a.theta_deg.unwrap_or(30.0), "theta_deg")?;
    if !(0.0..=180.0).contains(&theta) {
        return Err(ToolError(format!("theta_deg = {} is outside 0 to 180 degrees", trim(theta))));
    }
    let axes: Vec<f64> = match mode.as_str() {
        "malus" => vec![0.0, theta],
        "third" => {
            let v = a.angles.clone().unwrap_or_else(|| vec![0.0, 45.0, 90.0]);
            if !(2..=3).contains(&v.len()) {
                return Err(ToolError(format!("`angles` takes 2 or 3 polariser angles, got {}", v.len())));
            }
            for x in &v {
                fin(*x, "angles")?;
                if !(-180.0..=180.0).contains(x) {
                    return Err(ToolError(format!("angle {} is outside -180 to 180 degrees", trim(*x))));
                }
            }
            v
        }
        _ => vec![],
    };
    let rads: Vec<f64> = axes.iter().map(|x| x.to_radians()).collect();
    let inten = po::train(1.0, &rads);
    let (tb, tr) = (po::brewster(n1, n2), po::refraction(n1, n2, po::brewster(n1, n2)).unwrap_or(0.0));
    let (rs_b, rp_b) = po::reflectance(n1, n2, tb);
    // the swept polariser: the middle of three, else the last
    let vary = if axes.len() == 3 { 1 } else { axes.len().saturating_sub(1) };
    let sweep = |x_deg: f64| -> f64 {
        let mut ax = rads.clone();
        ax[vary] = x_deg.to_radians();
        po::train(1.0, &ax).last().copied().unwrap_or(0.0)
    };

    let (mut created, mut data) = (vec![], json!({}));
    let mut t_end = 0.0;
    s.edit(|dd| {
        let w = get_world(dd, &wid)?;
        let look = is_25d(&w, &a.style)?;
        let start = default_start(dd, a.start);
        t_end = start + 1.6;
        let rc = drawing_rect(&a, &w, (780.0, 430.0))?;
        hide_world_scale(dd, &wid);
        let (rw, rh) = (rc[2] - rc[0], rc[3] - rc[1]);
        let (gx, gy) = (14.0 / w.sx, 14.0 / w.sy);
        let mk = |r: [f64; 4]| Card { r, sx: w.sx, sy: w.sy };
        let mut c = Ctx { id: id.clone(), wid: wid.clone(), created: vec![] };
        // the figure card, readout card and graph card
        let (fig, rd, gr) = if brew {
            let (split, ys) = (rc[0] + 0.52 * rw, rc[1] + 0.5 * rh);
            (mk([rc[0], rc[1], split - gx / 2.0, rc[3]]), mk([split + gx / 2.0, ys + gy / 2.0, rc[2], rc[3]]), mk([split + gx / 2.0, rc[1], rc[2], ys - gy / 2.0]))
        } else {
            let (ys, xm) = (rc[1] + 0.44 * rh, rc[0] + 0.5 * rw);
            (mk([rc[0], ys + gy / 2.0, rc[2], rc[3]]), mk([rc[0], rc[1], xm - gx / 2.0, ys - gy / 2.0]), mk([xm + gx / 2.0, rc[1], rc[2], ys - gy / 2.0]))
        };
        panel(&mut c, dd, &w, look, "fig", fig.r, start)?;
        panel(&mut c, dd, &w, look, "readout", rd.r, start)?;
        panel(&mut c, dd, &w, look, "graph", gr.r, start)?;
        let mut lines: Vec<(String, String)> = vec![];
        #[allow(clippy::needless_late_init)]
        let gmap: Value;
        if !brew {
            let names: Vec<&str> = if axes.len() == 2 { vec!["polariser", "analyser"] } else { vec!["polariser", "middle", "analyser"] };
            let title = if mode == "malus" { "Malus's law: polariser and analyser" } else { "Polarisers in a row" };
            c.title(dd, "fig_title", title, fig.pt(12.0, fig.h() - CARD_TITLE_DROP), start)?;
            draw_beam(&mut c, dd, &fig, &axes, &inten, &names, look, start)?;
            // readouts
            c.title(dd, "rd_title", "Readouts", rd.pt(12.0, rd.h() - CARD_TITLE_DROP), start)?;
            lines.push(("unpolarised light I0 → polariser".into(), C_TEXT.into()));
            lines.push(("I1 = I0/2".into(), C_BEAM.into()));
            for k in 1..axes.len() {
                let dlt = axes[k] - axes[k - 1];
                lines.push((format!("angle between axes {}°", trim(dlt)), C_POL.into()));
                lines.push((format!("I{} = I{} cos²({}°) = {}", k + 1, k, trim(dlt), frac(inten[k])), C_BEAM.into()));
            }
            if mode == "third" && axes.len() == 3 {
                let cross = (axes[2] - axes[0]).to_radians().cos().abs() < 1e-9;
                if cross && inten[2] > 1e-9 {
                    lines.push(("the middle one lets light pass".into(), C_TEXT.into()));
                } else if cross {
                    lines.push(("crossed polarisers pass nothing".into(), C_TEXT.into()));
                }
            }
            // graph: final intensity against the swept polariser's angle
            let gtitle = if mode == "malus" { "I2 / I0 against analyser angle θ" } else if axes.len() == 3 { "I3 / I0 against middle axis" } else { "I2 / I0 against analyser axis" };
            c.title(dd, "g_title", gtitle, gr.pt(12.0, gr.h() - CARD_TITLE_DROP), start)?;
            let xlab = if mode == "malus" { "analyser angle θ (°)" } else { "angle of the swept polariser (°)" };
            let (gx0, gx1, gy0, gy1) = frame(&mut c, dd, &gr, &[0.0, 45.0, 90.0, 135.0, 180.0], &[(0.0, "0".into()), (0.25, "0.25".into()), (0.5, "0.5".into())], 180.0, 0.5, xlab, start)?;
            let (px, py) = (|x: f64| gx0 + (gx1 - gx0) * x / 180.0, |y: f64| gy0 + (gy1 - gy0) * y / 0.5);
            // the mode `malus` sweep is the analyser angle against the polariser at 0
            let pts: Vec<[String; 2]> = (0..=90).map(|j| 2.0 * j as f64).map(|x| gr.pt(px(x), py(sweep(x)))).collect();
            c.line(dd, "g_curve", "intensity against angle", pts, C_BEAM, 3.0, start)?;
            let cur = axes[vary];
            let (mx, my) = (px(cur.rem_euclid(180.0)), py(*inten.last().unwrap_or(&0.0)));
            c.seg(dd, "g_gx", gr.pt(mx, gy0), gr.pt(mx, my), C_POL, 2.0, true, false, "current angle", start)?;
            c.dot(dd, "g_cur", "current angle", gr.pt(mx, my), 7.0, C_POL, start)?;
            let lab = format!("{}° → {}", trim(cur), frac(*inten.last().unwrap_or(&0.0)));
            let lx = mx.clamp(gx0 + 105.0, gx1 - 105.0);
            c.text(dd, "g_cur_lbl", &lab, gr.pt(lx, py(0.5) - 4.0), C_POL, "center", start)?;
            gmap = json!({"x0": gr.r[0] + gx0 / w.sx, "x1": gr.r[0] + gx1 / w.sx, "y0": gr.r[1] + gy0 / w.sy, "y1": gr.r[1] + gy1 / w.sy, "x_hi_deg": 180, "y_hi": 0.5});
        } else {
            draw_brewster(&mut c, dd, &fig, n1, n2, tb, tr, start)?;
            c.title(dd, "rd_title", "Readouts", rd.pt(12.0, rd.h() - CARD_TITLE_DROP), start)?;
            lines.push((format!("n = {} into n = {}", f2(n1), f2(n2)), C_TEXT.into()));
            lines.push(("tan θB = n2 / n1".into(), C_MUTED.into()));
            lines.push((format!("θB = {}°", f2(tb.to_degrees())), C_BEAM.into()));
            lines.push((format!("θr = 90° − θB = {}°", f2(tr.to_degrees())), C_E.into()));
            lines.push((format!("θB + θr = {}°", f2((tb + tr).to_degrees())), C_TEXT.into()));
            lines.push((format!("Rp = {} % at θB", f2(rp_b * 100.0)), C_POL.into()));
            lines.push((format!("Rs = {} % at θB", f2(rs_b * 100.0)), C_I.into()));
            c.title(dd, "g_title", "Reflectance Rs and Rp (%)", gr.pt(12.0, gr.h() - CARD_TITLE_DROP), start)?;
            let (gx0, gx1, gy0, gy1) = frame(&mut c, dd, &gr, &[0.0, 30.0, 60.0, 90.0], &[(0.0, "0".into()), (0.5, "50".into()), (1.0, "100".into())], 90.0, 1.0, "angle of incidence (°)", start)?;
            let (px, py) = (|x: f64| gx0 + (gx1 - gx0) * x / 90.0, |y: f64| gy0 + (gy1 - gy0) * y);
            let rs_pts: Vec<[String; 2]> = (0..=90).map(|j| 89.9 * j as f64 / 90.0).map(|x| gr.pt(px(x), py(po::reflectance(n1, n2, x.to_radians()).0))).collect();
            let rp_pts: Vec<[String; 2]> = (0..=90).map(|j| 89.9 * j as f64 / 90.0).map(|x| gr.pt(px(x), py(po::reflectance(n1, n2, x.to_radians()).1))).collect();
            c.line(dd, "g_rs", "Rs against angle", rs_pts, C_I, 3.0, start)?;
            c.line(dd, "g_rp", "Rp against angle", rp_pts, C_POL, 3.0, start)?;
            let mx = px(tb.to_degrees());
            c.seg(dd, "g_gx", gr.pt(mx, gy0), gr.pt(mx, py(0.6)), C_BEAM, 2.0, true, false, "Brewster angle", start)?;
            c.dot(dd, "g_b", "Rp is zero at the Brewster angle", gr.pt(mx, gy0), 7.0, C_BEAM, start)?;
            c.text(dd, "g_b_lbl", &format!("θB = {}°", f2(tb.to_degrees())), gr.pt(if mx - gx0 < 150.0 { mx + 6.0 } else { mx - 6.0 }, py(0.5)), C_BEAM, if mx - gx0 < 150.0 { "left" } else { "right" }, start)?;
            for (k, (nm, col, txt)) in [("rs", C_I, "Rs (s: perpendicular)"), ("rp", C_POL, "Rp (p: in the plane)")].iter().enumerate() {
                let y = gy1 - 10.0 - 19.0 * k as f64;
                c.seg(dd, &format!("g_leg_{nm}"), gr.pt(gx0 + 10.0, y), gr.pt(gx0 + 34.0, y), col, 3.0, false, false, "legend line", start)?;
                c.caption(dd, &format!("g_leg_{nm}_t"), txt, gr.pt(gx0 + 42.0, y), col, "left", start)?;
            }
            gmap = json!({"x0": gr.r[0] + gx0 / w.sx, "x1": gr.r[0] + gx1 / w.sx, "y0": gr.r[1] + gy0 / w.sy, "y1": gr.r[1] + gy1 / w.sy, "x_hi_deg": 90, "y_hi": 1.0});
        }
        for (i, (t, cl)) in lines.iter().enumerate() {
            c.caption(dd, &format!("rd{}", i + 1), t, rd.pt(12.0, rd.h() - CARD_TITLE_DROP - 26.0 - 22.0 * i as f64), cl, "left", start)?;
        }
        data = json!({"mode": mode, "axes_deg": axes, "intensities_over_i0": inten, "theta_deg": if mode == "malus" { json!(theta) } else { Value::Null },
            "i1_over_i0": inten.first().copied(), "i_last_over_i0": inten.last().copied(),
            "n1": if brew { json!(n1) } else { Value::Null }, "n2": if brew { json!(n2) } else { Value::Null },
            "brewster_deg": if brew { json!(tb.to_degrees()) } else { Value::Null }, "refraction_deg": if brew { json!(tr.to_degrees()) } else { Value::Null },
            "rp_at_brewster": if brew { json!(rp_b) } else { Value::Null }, "rs_at_brewster": if brew { json!(rs_b) } else { Value::Null },
            "map": {"sx": w.sx, "sy": w.sy, "graph": gmap}, "start": start, "end": r3(t_end)});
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
    let summary = match mode.as_str() {
        "malus" => format!("polarisation `{id}`: I1 = I0/2 after the polariser, then I2 = I1 cos^2({} deg) = {} of I0 (Malus's law)", trim(theta), trim(inten[1])),
        "third" => format!("polarisation `{id}`: polarisers at {} deg: I0 -> {} of I0 at the end", axes.iter().map(|x| trim(*x)).collect::<Vec<_>>().join(", "), trim(*inten.last().unwrap_or(&0.0))),
        _ => format!("polarisation `{id}`: Brewster angle {} deg for n1 = {} to n2 = {}; refracted ray at {} deg (sum 90), Rp = 0", f2(tb.to_degrees()), trim(n1), trim(n2), f2(tr.to_degrees())),
    };
    Ok(Outcome::new(summary).created(created).data(data))
}

/// The interface, the three rays with their polarisation glyphs, the angle marks and labels, in the figure card.
#[allow(clippy::too_many_arguments)]
fn draw_brewster(c: &mut Ctx, d: &mut Doc, fc: &Card, n1: f64, n2: f64, tb: f64, tr: f64, start: f64) -> Result<()> {
    let (w, h) = (fc.w(), fc.h());
    let o = (w / 2.0, h * 0.50);
    let l = (0.24 * h).min(0.30 * w);
    let (thb, thr) = (tb.to_degrees(), tr.to_degrees());
    c.title(d, "fig_title", "Brewster's angle", fc.pt(12.0, h - CARD_TITLE_DROP), start)?;
    // glass below the interface
    let bot = 62.0;
    c.poly(d, "glass", "second medium", vec![fc.pt(18.0, o.1), fc.pt(w - 18.0, o.1), fc.pt(w - 18.0, bot), fc.pt(18.0, bot)], C_GLASS, 2.0, Some(0.2), start)?;
    c.seg_p(d, fc, "iface", (18.0, o.1), (w - 18.0, o.1), C_WHITE, 2.5, false, false, "interface", start)?;
    c.text(d, "n1_txt", &format!("n = {}", f2(n1)), fc.pt(w - 24.0, o.1 + 16.0), C_TEXT, "right", start)?;
    c.text(d, "n2_txt", &format!("n = {}", f2(n2)), fc.pt(w - 24.0, o.1 - 16.0), C_TEXT, "right", start)?;
    c.seg_p(d, fc, "normal", (o.0, o.1 - l - 8.0), (o.0, o.1 + l + 8.0), C_NORM, 1.5, true, false, "normal", start)?;
    let u_in = (thb.to_radians().sin(), -thb.to_radians().cos());
    let u_rf = (thb.to_radians().sin(), thb.to_radians().cos());
    let u_tr = (thr.to_radians().sin(), -thr.to_radians().cos());
    let (s_in, e_rf, e_tr) = (add(o, mul(u_in, -l)), add(o, mul(u_rf, l)), add(o, mul(u_tr, l)));
    c.seg_p(d, fc, "inc", s_in, o, C_WHITE, 3.0, false, true, "incident ray", start)?;
    c.seg_p(d, fc, "refl", o, e_rf, C_POL, 3.0, false, true, "reflected ray", start)?;
    c.seg_p(d, fc, "refr", o, e_tr, C_E, 3.0, false, true, "refracted ray", start)?;
    for (nm, p, dy, col, a, b) in [("inc", s_in, 44.0, C_WHITE, "incident", "unpolarised"), ("refl", e_rf, 44.0, C_POL, "reflected", "fully polarised"), ("refr", e_tr, -20.0, C_E, "refracted", "partly polarised")] {
        let (y1, y2) = (dy, dy - 22.0);
        c.caption(d, &format!("{nm}_lbl"), a, fc.p(add(p, (0.0, y1))), col, "center", start)?;
        c.caption(d, &format!("{nm}_lbl2"), b, fc.p(add(p, (0.0, y2))), col, "center", start)?;
    }
    // angle marks
    let ra = 34.0;
    c.arc(d, fc, "arc_i", "angle of incidence", o, ra, 90.0, 90.0 + thb, C_WHITE, start)?;
    c.text(d, "arc_i_lbl", "θB", fc.p(add(o, mul(dir(90.0 + thb / 2.0), ra + 15.0))), C_WHITE, "center", start)?;
    c.arc(d, fc, "arc_r", "angle of reflection", o, ra, 90.0 - thb, 90.0, C_POL, start)?;
    c.text(d, "arc_r_lbl", "θB", fc.p(add(o, mul(dir(90.0 - thb / 2.0), ra + 15.0))), C_POL, "center", start)?;
    c.arc(d, fc, "arc_t", "angle of refraction", o, ra, -90.0, -90.0 + thr, C_E, start)?;
    c.text(d, "arc_t_lbl", "θr", fc.p(add(o, (-8.0, -44.0))), C_E, "right", start)?;
    let (a, b) = (mul(u_rf, 14.0), mul(u_tr, 14.0));
    c.line(d, "right_angle", "right angle between reflected and refracted rays", vec![fc.p(add(o, a)), fc.p(add(add(o, a), b)), fc.p(add(o, b))], C_BEAM, 2.0, start)?;
    c.text(d, "right_lbl", "90°", fc.p(add(o, mul(dir(-26.0), 40.0))), C_BEAM, "left", start)?;
    // polarisation glyphs: arrows in the plane (perpendicular to the ray), dots out of the page
    let perp = |u: P| (-u.1, u.0);
    let glyph_arrow = |c: &mut Ctx, d: &mut Doc, name: &str, at: P, u: P| c.dbl(d, fc, name, "polarisation in the plane", at, perp(u), 13.0, C_BEAM, 2.5, start);
    let glyph_dot = |c: &mut Ctx, d: &mut Doc, name: &str, at: P| -> Result<()> {
        let ring: Vec<[String; 2]> = (0..14).map(|j| fc.p(add(at, mul(dir(360.0 * j as f64 / 14.0), 7.0)))).collect();
        c.poly(d, &format!("{name}_ring"), "polarisation out of the page", ring, C_BEAM, 2.0, None, start)?;
        c.dot(d, name, "polarisation out of the page", fc.p(at), 2.5, C_BEAM, start)?;
        Ok(())
    };
    let on = |u: P, f: f64| add(o, mul(u, f * l));
    let uin_r = mul(u_in, -1.0);
    glyph_arrow(c, d, "ga_in1", on(uin_r, 0.36), uin_r)?;
    glyph_dot(c, d, "gd_in1", on(uin_r, 0.56))?;
    glyph_arrow(c, d, "ga_in2", on(uin_r, 0.76), uin_r)?;
    glyph_dot(c, d, "gd_in2", on(uin_r, 0.96))?;
    for (k, f) in [0.45, 0.70, 0.95].iter().enumerate() {
        glyph_dot(c, d, &format!("gd_rf{k}"), on(u_rf, *f))?;
    }
    glyph_arrow(c, d, "ga_tr1", on(u_tr, 0.58), u_tr)?;
    glyph_arrow(c, d, "ga_tr2", on(u_tr, 0.80), u_tr)?;
    glyph_dot(c, d, "gd_tr1", on(u_tr, 1.0))?;
    // legend
    glyph_dot(c, d, "leg_dot", (28.0, 40.0))?;
    c.caption(d, "leg_dot_t", "dot: s, out of the page", fc.pt(44.0, 40.0), C_TEXT, "left", start)?;
    c.dbl(d, fc, "leg_arrow", "polarisation in the plane", (28.0, 16.0), (0.0, 1.0), 10.0, C_BEAM, 2.5, start)?;
    c.caption(d, "leg_arrow_t", "arrow: p, in the plane", fc.pt(44.0, 16.0), C_TEXT, "left", start)?;
    Ok(())
}
