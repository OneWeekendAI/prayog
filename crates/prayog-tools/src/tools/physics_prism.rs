//! Physics toolset, part 19: `phys_prism`. A ray through a triangular prism of apex angle `A`: Snell's law at both faces
//! (`r1 = asin(sin i1 / n)`, `r2 = A - r1`, `e = asin(n sin r2)`, `delta = i1 + e - A`; total internal reflection leaves no
//! emergent ray). Modes: `single` (one wavelength, the path with both normals and the angles i1, r1, r2, e, the deviation
//! delta between the extended incident and emergent rays), `min_deviation` (the symmetric passage and the graph of delta
//! against i1 with the minimum marked) and `dispersion` (white light split into seven colours with Cauchy's `n(lambda) =
//! B + C / lambda^2`, a fan on a screen and a table). Closed forms in `crate::physics::prism`. Static pictures.
use super::build::n;
use super::physics::*;
use super::physics_look::{CARD_TITLE_DROP, auto_look, hide_world_scale, is_25d, put_plate_rect};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::prism as pr;
use crate::physics::waveoptics as wo;
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

const C_I: &str = "#58c4dd";
const C_R: &str = "#ff8a65";
const C_E: &str = "#81c784";
const C_DEL: &str = "#ffd166";
const C_NORM: &str = "#9aa5b8";
const C_GLASS: &str = "#8fc7e8";
const C_WHITE: &str = "#f4f4f4";
const BG: [f64; 3] = [0.06, 0.08, 0.14];
/// Seven wavelengths (nm) for the dispersion fan, violet to red, and their names.
const LAMS: [f64; 7] = [400.0, 440.0, 480.0, 530.0, 580.0, 620.0, 700.0];
const NAMES: [&str; 7] = ["violet", "indigo", "blue", "green", "yellow", "orange", "red"];

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_prism", "physics", 2, "Prism and dispersion. A ray enters a triangular prism of apex angle `apex_deg` A (10 to 80) at incidence angle `incidence_deg` i1 (0 to 90, from the face normal); Snell's law at both faces: r1 = asin(sin i1 / n), r2 = A - r1, e = asin(n sin r2), deviation delta = i1 + e - A. The index is `n` (1.05 to 3) or Cauchy's n(lambda) = B + C / lambda^2 (`wavelength_nm`, `glass` crown (default, B = 1.5046, C = 0.0042 um^2) or flint (B = 1.67, C = 0.0115), or `cauchy_b` with `cauchy_c`). `mode: \"single\"` (default): one ray with the normals at both faces and the angles i1, r1, r2, e labelled, delta drawn between the extended incident and emergent rays, and a readout card; when n sin r2 > 1 there is no emergent ray (total internal reflection at face 2): the ray is drawn reflected and the readout says so, no error. `mode: \"min_deviation\"`: the symmetric passage i1 = e, r1 = r2 = A/2 with delta_min = 2 asin(n sin(A/2)) - A, n = sin((A + delta_min)/2) / sin(A/2), plus the graph of delta against i1 with the minimum marked (no `incidence_deg`; refused when A is too large for the glass to let any ray out). `mode: \"dispersion\"`: a white ray (default i1 50) splits into 7 colours (400 to 700 nm) with their n(lambda) and delta(lambda), a spectrum fan on a screen (violet deviates most) and a table of lambda, n and delta (colours that are totally reflected are marked; refused when none emerges; takes no `n` or `wavelength_nm`). Returns the angles, deviation, minimum and the map to the scene.", PrismArgs, r#"{"id":"pr","mode":"single","apex_deg":60,"n":1.5,"incidence_deg":40}"#, phys_prism)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PrismArgs {
    /// Id prefix (default `pr`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `single` (default), `min_deviation` or `dispersion`.
    pub mode: Option<String>,
    /// Apex angle A of the prism in degrees (10 to 80, default 60).
    pub apex_deg: Option<f64>,
    /// Refractive index of the glass (1.05 to 3); modes `single` and `min_deviation`. Without it Cauchy's law gives n(`wavelength_nm`).
    pub n: Option<f64>,
    /// Wavelength in nm for Cauchy's law (380 to 780, default 589); modes `single` and `min_deviation`, instead of `n`.
    pub wavelength_nm: Option<f64>,
    /// Glass for Cauchy's law: `crown` (default; B = 1.5046, C = 0.0042 um^2) or `flint` (B = 1.67, C = 0.0115 um^2).
    pub glass: Option<String>,
    /// Cauchy coefficient B (dimensionless, 1.0 to 3.0); give it together with `cauchy_c`.
    pub cauchy_b: Option<f64>,
    /// Cauchy coefficient C in um^2 (0 to 0.1); give it together with `cauchy_b`.
    pub cauchy_c: Option<f64>,
    /// Incidence angle i1 on the first face in degrees (above 0, below 90; default 40 for `single`, 50 for `dispersion`). Not used by `min_deviation`.
    pub incidence_deg: Option<f64>,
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

fn f1(v: f64) -> String {
    let s = format!("{v:.1}");
    if s == "-0.0" {
        "0.0".into()
    } else {
        s
    }
}
fn f2(v: f64) -> String {
    let s = format!("{v:.2}");
    if s == "-0.00" {
        "0.00".into()
    } else {
        s
    }
}
fn f4(v: f64) -> String {
    format!("{v:.4}")
}
/// A number trimmed of trailing zeros, for axis ticks and short labels.
fn trim(v: f64) -> String {
    let s = format!("{v:.3}");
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
fn setf(d: &mut Doc, id: &str, key: &str, val: &str) {
    if let Some(o) = d.objects_mut().iter_mut().find(|o| o["id"] == id) {
        o[key] = json!(val);
    }
}

type P = (f64, f64);
fn dir(deg: f64) -> P {
    (deg.to_radians().cos(), deg.to_radians().sin())
}
fn add(p: P, q: P) -> P {
    (p.0 + q.0, p.1 + q.1)
}
fn mul(p: P, k: f64) -> P {
    (p.0 * k, p.1 * k)
}
fn sub(p: P, q: P) -> P {
    (p.0 - q.0, p.1 - q.1)
}
fn cross(p: P, q: P) -> f64 {
    p.0 * q.1 - p.1 * q.0
}
fn dist(p: P, q: P) -> f64 {
    (p.0 - q.0).hypot(p.1 - q.1)
}
/// Where the ray `p + t d` first meets the segment `a b` (t > 1e-6).
fn hit_seg(p: P, d: P, a: P, b: P) -> Option<f64> {
    let e = sub(b, a);
    let den = cross(d, e);
    if den.abs() < 1e-12 {
        return None;
    }
    let t = cross(sub(a, p), e) / den;
    let u = cross(sub(a, p), d) / den;
    (t > 1e-6 && (0.0..=1.0).contains(&u)).then_some(t)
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
    /// A value label.
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, d: &mut Doc, name: &str, text: &str, at: [String; 2], color: &str, align: &str, t: f64) -> Result<String> {
        let v = text_obj(&format!("{}_{name}", self.id), &self.wid.clone(), text, at, 17.0, color, align);
        self.add(d, v, false, t)
    }
    /// Prose or a formula line (any numbers in it carry their unit).
    #[allow(clippy::too_many_arguments)]
    fn caption(&mut self, d: &mut Doc, name: &str, text: &str, at: [String; 2], color: &str, align: &str, t: f64) -> Result<String> {
        let v = text_obj(&format!("{}_{name}", self.id), &self.wid.clone(), text, at, 17.0, color, align);
        self.add(d, v, false, t)
    }
    /// An axis value: the unit is in the axis title.
    #[allow(clippy::too_many_arguments)]
    fn tick(&mut self, d: &mut Doc, name: &str, text: &str, at: [String; 2], color: &str, align: &str, t: f64) -> Result<String> {
        let id = self.text(d, name, text, at, color, align, t)?;
        setf(d, &id, "label", "tick label");
        Ok(id)
    }
    #[allow(clippy::too_many_arguments)]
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
    /// A dashed or solid line between two card points.
    #[allow(clippy::too_many_arguments)]
    fn seg_p(&mut self, d: &mut Doc, c: &Card, name: &str, a: P, b: P, color: &str, width: f64, dash: bool, arrow: bool, label: &str, t: f64) -> Result<String> {
        self.seg(d, name, c.p(a), c.p(b), color, width, dash, arrow, label, t)
    }
    /// An arc around `c0` from direction `a0` to `a1` (degrees, counter-clockwise from `a0`).
    #[allow(clippy::too_many_arguments)]
    fn arc(&mut self, d: &mut Doc, c: &Card, name: &str, label: &str, c0: P, r: f64, a0: f64, a1: f64, color: &str, t: f64) -> Result<String> {
        let k = 14;
        let pts: Vec<[String; 2]> = (0..=k).map(|j| c.p(add(c0, mul(dir(a0 + (a1 - a0) * j as f64 / k as f64), r)))).collect();
        self.line(d, name, label, pts, color, 2.5, t)
    }
    /// An angle label beside its arc, between the lines at directions `a_norm` and `a_ray` (degrees): on the bisector, or
    /// just beyond the ray when the angle is too small for the label to clear both lines.
    #[allow(clippy::too_many_arguments)]
    fn angle_label(&mut self, d: &mut Doc, c: &Card, name: &str, text: &str, c0: P, r_arc: f64, a_norm: f64, a_ray: f64, color: &str, t: f64) -> Result<String> {
        let ang = a_ray - a_norm;
        let (v, rl) = if ang.abs() >= 26.0 {
            (dir((a_norm + a_ray) / 2.0), r_arc + 12.0)
        } else {
            (dir(a_ray + ang.signum() * 17.0), r_arc + 16.0)
        };
        let align = if v.0 > 0.25 { "left" } else if v.0 < -0.25 { "right" } else { "center" };
        self.text(d, name, text, c.p(add(c0, mul(v, rl))), color, align, t)
    }
}

/// A resolved medium: a constant index, or Cauchy coefficients.
#[derive(Clone, Copy)]
struct Medium {
    b: f64,
    c: f64,
    fixed: Option<f64>,
}
impl Medium {
    fn n_at(&self, lam_nm: f64) -> f64 {
        self.fixed.unwrap_or_else(|| pr::cauchy(self.b, self.c, lam_nm))
    }
}

/// A pale tint of the wavelength colour for text on the dark cards.
fn light(lam_nm: f64) -> String {
    wo::hex_at(wo::wavelength_rgb(lam_nm), [1.0, 1.0, 1.0], 0.72)
}

fn medium(a: &PrismArgs, allow_n: bool) -> Result<(Medium, String)> {
    let (gb, gc, gname) = match a.glass.as_deref().map(str::to_lowercase).as_deref() {
        None | Some("crown") => (pr::CROWN_B, pr::CROWN_C, "crown glass"),
        Some("flint") => (pr::FLINT_B, pr::FLINT_C, "flint glass"),
        Some(o) => return Err(ToolError(format!("unknown glass `{o}` (`crown` or `flint`)"))),
    };
    let custom = match (a.cauchy_b, a.cauchy_c) {
        (Some(b), Some(c)) => {
            fin(b, "cauchy_b")?;
            fin(c, "cauchy_c")?;
            if !(1.0..=3.0).contains(&b) || !(0.0..=0.1).contains(&c) {
                return Err(ToolError("cauchy_b is 1.0 to 3.0 and cauchy_c is 0 to 0.1 (um^2)".into()));
            }
            if a.glass.is_some() {
                return Err(ToolError("give `glass` or `cauchy_b` with `cauchy_c`, not both".into()));
            }
            Some((b, c))
        }
        (None, None) => None,
        _ => return Err(ToolError("`cauchy_b` and `cauchy_c` go together: give both or neither".into())),
    };
    if let Some(nv) = a.n {
        if !allow_n {
            return Err(ToolError("`n` is not used in mode `dispersion` (Cauchy's law gives n(lambda)); use `glass` or `cauchy_b` with `cauchy_c`".into()));
        }
        fin(nv, "n")?;
        if !(1.05..=3.0).contains(&nv) {
            return Err(ToolError(format!("n = {} is outside 1.05 to 3", trim(nv))));
        }
        if a.wavelength_nm.is_some() || a.glass.is_some() || custom.is_some() {
            return Err(ToolError("give `n`, or `wavelength_nm` with `glass` / `cauchy_b` and `cauchy_c`, not both".into()));
        }
        return Ok((Medium { b: nv, c: 0.0, fixed: Some(nv) }, "given index".into()));
    }
    let (b, c, name) = match custom {
        Some((b, c)) => (b, c, "Cauchy glass".to_string()),
        None => (gb, gc, gname.to_string()),
    };
    Ok((Medium { b, c, fixed: None }, name))
}

fn drawing_rect(a: &PrismArgs, w: &World) -> Result<[f64; 4]> {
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
    if rw < 780.0 || rh < 430.0 {
        return Err(ToolError(format!("the drawing area ({} by {} px) is too small for the prism, graph and readouts (needs at least 780 by 430 px): enlarge `rect` or `size`", rw.round(), rh.round())));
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

/// The prism in a card (pixels): apex, side length, both faces and their normals.
struct Geo {
    apex: P,
    l: f64,
    half: f64,
}
impl Geo {
    fn new(card: &Card, a_deg: f64, apex_x: f64, wfrac: f64) -> Geo {
        let half = (a_deg / 2.0).to_radians();
        let (cw, ch) = (card.w(), card.h());
        let l = (0.46 * ch / half.cos()).min(wfrac * cw / (2.0 * half.sin()));
        Geo { apex: (apex_x * cw, ch - 104.0), l, half }
    }
    fn dl(&self) -> P {
        (-self.half.sin(), -self.half.cos())
    }
    fn dr(&self) -> P {
        (self.half.sin(), -self.half.cos())
    }
    fn bl(&self) -> P {
        add(self.apex, mul(self.dl(), self.l))
    }
    fn br(&self) -> P {
        add(self.apex, mul(self.dr(), self.l))
    }
    /// Outward normal of the left (first) face.
    fn nl(&self) -> P {
        (-self.half.cos(), self.half.sin())
    }
    /// Outward normal of the right (second) face.
    fn nr(&self) -> P {
        (self.half.cos(), self.half.sin())
    }
    fn on_left(&self, t: f64) -> P {
        add(self.apex, mul(self.dl(), t))
    }
    fn on_right(&self, s: f64) -> P {
        add(self.apex, mul(self.dr(), s))
    }
}

/// Everything the single and minimum-deviation figures draw, from the physics.
struct Ray {
    a: f64,
    i1: f64,
    r1: f64,
    r2: f64,
    ps: Option<pr::Passage>,
}

#[allow(clippy::too_many_arguments)]
fn draw_prism(c: &mut Ctx, d: &mut Doc, rc: &Card, g: &Geo, start: f64) -> Result<()> {
    let tri = vec![rc.p(g.apex), rc.p(g.bl()), rc.p(g.br())];
    c.poly(d, "prism", "glass prism", tri, C_GLASS, 3.0, Some(0.22), start)?;
    Ok(())
}

/// Incident ray (arrow), normals, internal ray, emergent ray, extensions and angle marks for one wavelength.
#[allow(clippy::too_many_arguments)]
fn draw_single(c: &mut Ctx, d: &mut Doc, rc: &Card, g: &Geo, ry: &Ray, col: &str, start: f64) -> Result<Value> {
    let cw = rc.w();
    let (a_deg, i1, r1) = (ry.a.to_degrees(), ry.i1.to_degrees(), ry.r1.to_degrees());
    let th_in = -a_deg / 2.0 + i1;
    let th1 = -a_deg / 2.0 + r1;
    // where the ray meets the faces (law of sines in the triangle apex, P1, P2)
    let big = ry.r1.cos().max(ry.r2.cos()).max(0.2);
    let mut t1 = 0.5 * g.l * ry.r2.cos() / big;
    let mut s = t1 * ry.r1.cos() / ry.r2.cos().max(1e-3);
    if s > 0.9 * g.l {
        t1 *= 0.9 * g.l / s;
        s = 0.9 * g.l;
    }
    let p1 = g.on_left(t1);
    let p2 = g.on_right(s);
    let u_in = dir(th_in);
    // incident ray from the left, with an arrow into the prism; its label on the side away from the ray
    let len_in = 170.0f64.min((p1.0 - 20.0) / u_in.0.max(0.2));
    let from = sub(p1, mul(u_in, len_in));
    c.seg_p(d, rc, "inc", from, p1, col, 4.0, false, true, "incident ray", start)?;
    let below = if th_in >= 0.0 { -20.0 } else { 20.0 };
    c.text(d, "inc_lbl", "incident", rc.p(add(from, (-4.0, below))), col, "left", start)?;
    // normals
    let nl = g.nl();
    c.seg_p(d, rc, "norm1", add(p1, mul(nl, 62.0)), sub(p1, mul(nl, 34.0)), C_NORM, 2.0, true, false, "normal at the first face", start)?;
    c.text(d, "norm1_lbl", "normal", rc.p(add(p1, mul(nl, 90.0))), C_NORM, "right", start)?;
    // angles at the first face: i1 outside, r1 inside
    c.arc(d, rc, "arc_i1", "angle of incidence", p1, 40.0, 180.0 - a_deg / 2.0, 180.0 - a_deg / 2.0 + i1, C_I, start)?;
    c.angle_label(d, rc, "i1_lbl", "i1", p1, 40.0, 180.0 - a_deg / 2.0, 180.0 - a_deg / 2.0 + i1, C_I, start)?;
    c.arc(d, rc, "arc_r1", "angle of refraction at face 1", p1, 30.0, -a_deg / 2.0, -a_deg / 2.0 + r1, C_R, start)?;
    c.text(d, "r1_lbl", "r1", rc.p(sub(p1, mul(nl, 48.0))), C_R, "center", start)?;
    // internal ray
    c.seg_p(d, rc, "inside", p1, p2, col, 4.0, false, false, "ray inside the prism", start)?;
    // the second face
    let nr = g.nr();
    c.seg_p(d, rc, "norm2", add(p2, mul(nr, 62.0)), sub(p2, mul(nr, 34.0)), C_NORM, 2.0, true, false, "normal at the second face", start)?;
    c.text(d, "norm2_lbl", "normal", rc.p(add(p2, mul(nr, 90.0))), C_NORM, "left", start)?;
    c.arc(d, rc, "arc_r2", "angle of incidence at face 2", p2, 30.0, 180.0 - a_deg / 2.0 + r1, 180.0 + a_deg / 2.0, C_R, start)?;
    // the r2 label clears the r1 label when the two faces are close together
    let r1p = sub(p1, mul(nl, 48.0));
    let mut r2p = sub(p2, mul(nr, 48.0));
    if (r2p.0 - r1p.0).abs() < 60.0 && (r2p.1 - r1p.1).abs() < 32.0 {
        r2p.1 = r1p.1 - 32.0;
    }
    c.text(d, "r2_lbl", "r2", rc.p(r2p), C_R, "center", start)?;
    let mut data = json!({"p1": [p1.0, p1.1], "p2": [p2.0, p2.1]});
    match ry.ps {
        Some(ps) => {
            let (e, delta) = (ps.e.to_degrees(), ps.delta.to_degrees());
            let th_out = a_deg / 2.0 - e;
            let u_out = dir(th_out);
            let mut len_out = 190.0f64.min((cw - 16.0 - p2.0) / u_out.0.max(0.2));
            if u_out.1 < -0.05 {
                len_out = len_out.min((p2.1 - 24.0) / -u_out.1);
            }
            let to = add(p2, mul(u_out, len_out));
            c.seg_p(d, rc, "out", p2, to, col, 4.0, false, true, "emergent ray", start)?;
            let side = -40.0;
            c.text(d, "out_lbl", "emergent", rc.p(add(add(p2, mul(u_out, 0.75 * len_out)), (0.0, side))), col, "center", start)?;
            c.arc(d, rc, "arc_e", "emergent angle", p2, 40.0, th_out, a_deg / 2.0, C_E, start)?;
            c.angle_label(d, rc, "e_lbl", "e", p2, 40.0, a_deg / 2.0, th_out, C_E, start)?;
            // the deviation: the extended incident ray and the emergent ray traced back meet at X
            let den = cross(u_in, u_out);
            if delta.abs() > 2.0 && den.abs() > 1e-6 {
                let tx = cross(sub(p2, p1), u_out) / den;
                let x = add(p1, mul(u_in, tx));
                let ext_in = add(p1, mul(u_in, tx + 80.0));
                c.seg_p(d, rc, "ext_in", p1, ext_in, C_DEL, 2.0, true, false, "incident ray extended", start)?;
                c.seg_p(d, rc, "ext_out", p2, x, C_DEL, 2.0, true, false, "emergent ray traced back", start)?;
                let ra = (0.4 * dist(x, p2).min(dist(x, p1))).clamp(24.0, 48.0);
                c.arc(d, rc, "arc_delta", "deviation", x, ra, th_out, th_in, C_DEL, start)?;
                c.angle_label(d, rc, "delta_lbl", "δ", x, ra, th_out, th_in, C_DEL, start)?;
                data["x"] = json!([x.0, x.1]);
            }
            data["p_out_end"] = json!([to.0, to.1]);
        }
        None => {
            // total internal reflection at the second face: the ray is reflected about the normal
            let dv = dir(th1);
            let rf = sub(dv, mul(nr, 2.0 * (dv.0 * nr.0 + dv.1 * nr.1)));
            let edges = [(g.apex, g.bl()), (g.bl(), g.br())];
            let t = edges.iter().filter_map(|(a, b)| hit_seg(p2, rf, *a, *b)).fold(f64::MAX, f64::min);
            let t = if t.is_finite() && t < 1e6 { t } else { 150.0 };
            let end = add(p2, mul(rf, t));
            c.seg_p(d, rc, "refl", p2, end, col, 4.0, false, true, "totally reflected ray", start)?;
            c.text(d, "refl_lbl", "reflected", rc.p(add(add(p2, mul(rf, 0.5 * t)), (-8.0, -26.0))), col, "right", start)?;
        }
    }
    Ok(data)
}

#[allow(clippy::too_many_arguments)]
fn phys_prism(s: &mut Session, a: PrismArgs) -> Result<Outcome> {
    let mode = a.mode.clone().unwrap_or_else(|| "single".into()).to_lowercase();
    if !["single", "min_deviation", "dispersion"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (`single`, `min_deviation` or `dispersion`)")));
    }
    let id = a.id.clone().unwrap_or_else(|| "pr".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let a_deg = fin(a.apex_deg.unwrap_or(60.0), "apex_deg")?;
    if !(10.0..=80.0).contains(&a_deg) {
        return Err(ToolError(format!("apex_deg = {} is outside 10 to 80 degrees", trim(a_deg))));
    }
    let ar = a_deg.to_radians();
    if mode == "min_deviation" && a.incidence_deg.is_some() {
        return Err(ToolError("`incidence_deg` is not used in mode `min_deviation` (the minimum is at i1 = (A + delta_min)/2)".into()));
    }
    let disp = mode == "dispersion";
    if disp && a.wavelength_nm.is_some() {
        return Err(ToolError("`wavelength_nm` is not used in mode `dispersion` (it draws seven colours)".into()));
    }
    let i1_deg = fin(a.incidence_deg.unwrap_or(if disp { 50.0 } else { 40.0 }), "incidence_deg")?;
    if !(i1_deg > 0.0 && i1_deg < 90.0) {
        return Err(ToolError(format!("incidence_deg = {} must be above 0 and below 90 degrees", trim(i1_deg))));
    }
    let lam_nm = fin(a.wavelength_nm.unwrap_or(589.0), "wavelength_nm")?;
    if !(380.0..=780.0).contains(&lam_nm) {
        return Err(ToolError(format!("wavelength_nm {} is outside visible light (380 to 780 nm)", trim(lam_nm))));
    }
    let (med, glass_name) = medium(&a, !disp)?;
    // ---- physics
    let nn = med.n_at(lam_nm);
    let crit = pr::critical_angle(nn).to_degrees();
    let mut min_dev: Option<(f64, f64)> = None; // (delta_min, i1_min) in radians
    if mode == "min_deviation" {
        let dm = pr::min_deviation(ar, nn).ok_or_else(|| ToolError(format!("no ray emerges at any incidence: A = {} degrees exceeds 2 asin(1/n) = {} degrees for n = {}: lower `apex_deg` or raise the index", trim(a_deg), f1(2.0 * crit), f4(nn))))?;
        min_dev = Some((dm, pr::min_incidence(ar, dm)));
    }
    let i1 = match min_dev {
        Some((_, im)) => im,
        None => i1_deg.to_radians(),
    };
    let (r1, r2, sin_e) = pr::inside(ar, nn, i1);
    let ps = pr::pass(ar, nn, i1);
    struct Col {
        lam: f64,
        n: f64,
        ps: Option<pr::Passage>,
        r1: f64,
        r2: f64,
    }
    let cols: Vec<Col> = if disp {
        LAMS.iter()
            .map(|&l| {
                let nv = med.n_at(l);
                let (r1, r2, _) = pr::inside(ar, nv, i1);
                Col { lam: l, n: nv, ps: pr::pass(ar, nv, i1), r1, r2 }
            })
            .collect()
    } else {
        vec![]
    };
    if disp && cols.iter().all(|k| k.ps.is_none()) {
        return Err(ToolError(format!("no colour emerges: every ray is totally internally reflected at face 2 for A = {} degrees and i1 = {} degrees ({}): lower `apex_deg` or raise `incidence_deg`", trim(a_deg), trim(i1_deg), glass_name)));
    }
    let col_hex = |l: f64| wo::hex_at(wo::wavelength_rgb(l), BG, 1.0);
    let ray_col = if mode == "min_deviation" && a.wavelength_nm.is_none() && a.n.is_some() { C_WHITE.to_string() } else { col_hex(lam_nm) };
    let ray_col = if a.n.is_some() { C_WHITE.to_string() } else { ray_col };
    let n_label = if med.fixed.is_some() { format!("n = {}", f4(nn)) } else { format!("n({} nm) = {}", trim(lam_nm), f4(nn)) };
    let g_i = pr::first_emergent_incidence(ar, nn);

    let (mut created, mut data) = (vec![], json!({}));
    let mut t_end = 0.0;
    s.edit(|dd| {
        let w = get_world(dd, &wid)?;
        let look = is_25d(&w, &a.style)?;
        let start = default_start(dd, a.start);
        t_end = start + 1.6;
        let rc = drawing_rect(&a, &w)?;
        hide_world_scale(dd, &wid);
        let (rw, rh) = (rc[2] - rc[0], rc[3] - rc[1]);
        let gx = 14.0 / w.sx;
        let gy = 14.0 / w.sy;
        let split = rc[0] + 0.58 * rw;
        let mk = |r: [f64; 4]| Card { r, sx: w.sx, sy: w.sy };
        let ray_card = mk([rc[0], rc[1], split - gx / 2.0, rc[3]]);
        let mut c = Ctx { id: id.clone(), wid: wid.clone(), created: vec![] };
        // right column: single readouts / (readouts + graph) / table
        let ysplit = rc[1] + 0.50 * rh;
        let (top_card, bot_card) = match mode.as_str() {
            "min_deviation" => (mk([split + gx / 2.0, ysplit + gy / 2.0, rc[2], rc[3]]), Some(mk([split + gx / 2.0, rc[1], rc[2], ysplit - gy / 2.0]))),
            _ => (mk([split + gx / 2.0, rc[1], rc[2], rc[3]]), None),
        };
        panel(&mut c, dd, &w, look, "ray", ray_card.r, start)?;
        panel(&mut c, dd, &w, look, "readout", top_card.r, start)?;
        if let Some(b) = &bot_card {
            panel(&mut c, dd, &w, look, "graph", b.r, start)?;
        }
        let rcd = &ray_card;
        let (cw, ch) = (rcd.w(), rcd.h());
        let geo = if disp { Geo::new(rcd, a_deg, 0.36, 0.42) } else { Geo::new(rcd, a_deg, 0.47, 0.52) };
        let title = match mode.as_str() {
            "single" => "Ray through the prism",
            "min_deviation" => "Minimum deviation",
            _ => "White light splits",
        };
        c.title(dd, "ray_title", title, rcd.pt(14.0, ch - CARD_TITLE_DROP), start)?;
        draw_prism(&mut c, dd, rcd, &geo, start)?;
        c.text(dd, "apex_lbl", &format!("A = {}°", f1(a_deg)), rcd.p(add(geo.apex, (0.0, 20.0))), C_TEXT, "center", start)?;
        let mut fig = json!({});
        let mut cdata = json!([]);
        let mut spread = Value::Null;
        if !disp {
            let ry = Ray { a: ar, i1, r1, r2, ps };
            fig = draw_single(&mut c, dd, rcd, &geo, &ry, &ray_col, start)?;
            if min_dev.is_some() {
                c.caption(dd, "sym_note", "symmetric: i1 = e", rcd.pt(cw / 2.0, 18.0), C_TEXT, "center", start)?;
            } else if ps.is_none() {
                c.caption(dd, "tir_note", "no emergent ray: total reflection", rcd.pt(cw / 2.0, 18.0), C_DEL, "center", start)?;
            }
        } else {
            // white ray in, seven coloured rays out to the screen
            let mid = &cols[3];
            let big = mid.r1.cos().max(mid.r2.cos()).max(0.2);
            let mut t1 = 0.5 * geo.l * mid.r2.cos() / big;
            let smax = cols.iter().map(|k| t1 * k.r1.cos() / k.r2.cos().max(1e-3)).fold(0.0, f64::max);
            if smax > 0.92 * geo.l {
                t1 *= 0.92 * geo.l / smax;
            }
            let p1 = geo.on_left(t1);
            let th_in = -a_deg / 2.0 + i1_deg;
            let u_in = dir(th_in);
            let len_in = 170.0f64.min((p1.0 - 20.0) / u_in.0.max(0.2));
            let from = sub(p1, mul(u_in, len_in));
            c.seg_p(dd, rcd, "inc", from, p1, C_WHITE, 5.0, false, true, "white incident ray", start)?;
            c.text(dd, "inc_lbl", "white", rcd.p(add(from, (-4.0, if th_in >= 0.0 { -20.0 } else { 20.0 }))), C_WHITE, "left", start)?;
            let nl = geo.nl();
            c.seg_p(dd, rcd, "norm1", add(p1, mul(nl, 62.0)), sub(p1, mul(nl, 34.0)), C_NORM, 2.0, true, false, "normal at the first face", start)?;
            c.text(dd, "norm1_lbl", "normal", rcd.p(add(p1, mul(nl, 90.0))), C_NORM, "left", start)?;
            c.arc(dd, rcd, "arc_i1", "angle of incidence", p1, 38.0, 180.0 - a_deg / 2.0, 180.0 - a_deg / 2.0 + i1_deg, C_I, start)?;
            c.angle_label(dd, rcd, "i1_lbl", "i1", p1, 40.0, 180.0 - a_deg / 2.0, 180.0 - a_deg / 2.0 + i1_deg, C_I, start)?;
            // exit points and screen position
            let ends: Vec<(P, Option<P>)> = cols
                .iter()
                .map(|k| {
                    let s2 = t1 * k.r1.cos() / k.r2.cos().max(1e-3);
                    let p2 = geo.on_right(s2);
                    let u_out = k.ps.map(|q| dir(a_deg / 2.0 - q.e.to_degrees()));
                    (p2, u_out)
                })
                .collect();
            let max_x = ends.iter().map(|e| e.0 .0).fold(0.0, f64::max);
            let mut xs = cw - 96.0;
            loop {
                let low = ends.iter().filter_map(|(p, u)| u.map(|u| p.1 + (xs - p.0) * u.1 / u.0)).fold(f64::MAX, f64::min);
                if low >= 30.0 || xs <= max_x + 70.0 {
                    break;
                }
                xs -= 6.0;
            }
            let mut hits: Vec<(usize, f64)> = vec![];
            for (k, (p2, u)) in ends.iter().enumerate() {
                let kc = &cols[k];
                let hex = col_hex(kc.lam);
                c.seg_p(dd, rcd, &format!("in{k}"), p1, *p2, &hex, 3.0, false, false, "ray inside the prism", start)?;
                if let Some(u) = u {
                    let y = p2.1 + (xs - p2.0) * u.1 / u.0;
                    c.seg_p(dd, rcd, &format!("out{k}"), *p2, (xs, y), &hex, 3.0, false, false, "emergent coloured ray", start)?;
                    hits.push((k, y));
                }
            }
            // the screen with the spectrum band
            let ys: Vec<f64> = hits.iter().map(|h| h.1).collect();
            let (ytop, ybot) = (ys.iter().cloned().fold(f64::MIN, f64::max), ys.iter().cloned().fold(f64::MAX, f64::min));
            let pad = 26.0;
            c.seg_p(dd, rcd, "screen", (xs, ytop + pad), (xs, ybot - pad), C_TEXT, 5.0, false, false, "screen", start)?;
            let mut sorted = hits.clone();
            sorted.sort_by(|p, q| q.1.total_cmp(&p.1));
            for (j, (k, y)) in sorted.iter().enumerate() {
                let up = if j == 0 { 4.0 } else { (sorted[j - 1].1 - y) / 2.0 };
                let dn = if j + 1 == sorted.len() { 4.0 } else { (y - sorted[j + 1].1) / 2.0 };
                let hex = col_hex(cols[*k].lam);
                let quad = vec![rcd.pt(xs + 3.0, y + up), rcd.pt(xs + 13.0, y + up), rcd.pt(xs + 13.0, y - dn), rcd.pt(xs + 3.0, y - dn)];
                c.poly(dd, &format!("band{k}"), "spectrum band", quad, &hex, 1.0, Some(1.0), start)?;
            }
            if let (Some(top), Some(bot)) = (sorted.first(), sorted.last()) {
                // the two end labels keep 32 px apart even when the spectrum is narrow
                let (mut yt, mut yb) = (top.1, bot.1);
                if yt - yb < 32.0 {
                    let m = (yt + yb) / 2.0;
                    (yt, yb) = (m + 16.0, m - 16.0);
                }
                c.text(dd, "top_lbl", NAMES[top.0], rcd.pt(xs + 20.0, yt), &light(cols[top.0].lam), "left", start)?;
                if bot.0 != top.0 {
                    c.text(dd, "bot_lbl", NAMES[bot.0], rcd.pt(xs + 20.0, yb), &light(cols[bot.0].lam), "left", start)?;
                }
            }
            c.caption(dd, "bend_note", "violet bends the most", rcd.pt(cw / 2.0, 18.0), C_TEXT, "center", start)?;
            c.caption(dd, "scr_lbl", "screen", rcd.pt(xs, ytop + pad + 14.0), C_TEXT, "center", start)?;
            let em: Vec<&Col> = cols.iter().filter(|k| k.ps.is_some()).collect();
            if em.len() >= 2 {
                let (first, last) = (em[0], em[em.len() - 1]);
                spread = json!((first.ps.map_or(0.0, |p| p.delta) - last.ps.map_or(0.0, |p| p.delta)).to_degrees());
            }
            cdata = json!(cols.iter().enumerate().map(|(k, kc)| json!({"colour": NAMES[k], "wavelength_nm": kc.lam, "n": kc.n, "r1_deg": kc.r1.to_degrees(), "r2_deg": kc.r2.to_degrees(),
                "emergent": kc.ps.is_some(), "e_deg": kc.ps.map(|q| q.e.to_degrees()), "deviation_deg": kc.ps.map(|q| q.delta.to_degrees())})).collect::<Vec<_>>());
            fig = json!({"screen_x": xs});
        }

        // ================= right column =================
        let rr = &top_card;
        let rh_px = rr.h();
        let rwd = rr.w();
        let mut lines: Vec<(String, String)> = vec![];
        match mode.as_str() {
            "single" => {
                c.title(dd, "rd_title", "Readouts", rr.pt(14.0, rh_px - 20.0), start)?;
                lines.push((format!("A = {}°, n = {}", f1(a_deg), f4(nn)), C_TEXT.into()));
                lines.push((format!("i1 = {}°", f2(i1_deg)), C_I.into()));
                lines.push(("sin r1 = sin i1 / n".into(), C_MUTED.into()));
                lines.push((format!("r1 = {}°", f2(r1.to_degrees())), C_R.into()));
                lines.push((format!("r2 = A − r1 = {}°", f2(r2.to_degrees())), C_R.into()));
                match ps {
                    Some(q) => {
                        lines.push(("sin e = n sin r2".into(), C_MUTED.into()));
                        lines.push((format!("e = {}°", f2(q.e.to_degrees())), C_E.into()));
                        lines.push(("δ = i1 + e − A".into(), C_MUTED.into()));
                        lines.push((format!("δ = {}°", f2(q.delta.to_degrees())), C_DEL.into()));
                    }
                    None => {
                        lines.push(("n sin r2 is above one".into(), C_MUTED.into()));
                        lines.push(("no emergent ray".into(), C_DEL.into()));
                        lines.push(("total internal reflection".into(), C_DEL.into()));
                        lines.push((format!("critical angle {}°", f2(crit)), C_TEXT.into()));
                        if let Some(g) = g_i {
                            lines.push((format!("i1 above {}° emerges", f1(g.to_degrees())), C_TEXT.into()));
                        }
                    }
                }
            }
            "min_deviation" => {
                let (dm, im) = min_dev.unwrap_or((0.0, 0.0));
                c.title(dd, "rd_title", "Readouts", rr.pt(14.0, rh_px - 20.0), start)?;
                lines.push((format!("A = {}°, n = {}", f1(a_deg), f4(nn)), C_TEXT.into()));
                lines.push((format!("δmin = {}°", f2(dm.to_degrees())), C_DEL.into()));
                lines.push((format!("i1 = e = {}°", f2(im.to_degrees())), C_I.into()));
                lines.push((format!("r1 = r2 = {}°", f2(a_deg / 2.0)), C_R.into()));
                lines.push(("n = sin((A+δmin)/2)/sin(A/2)".into(), C_MUTED.into()));
                lines.push((format!("n = {}", f4(pr::n_from_min(ar, dm))), C_E.into()));
            }
            _ => {
                c.title(dd, "rd_title", "Colours: n(λ) and δ(λ)", rr.pt(14.0, rh_px - 20.0), start)?;
                let hy = rh_px - 54.0;
                let (x0, x1, x2) = (38.0, 126.0, rwd - 86.0);
                c.caption(dd, "h_lam", "λ", rr.pt(x0, hy), C_MUTED, "left", start)?;
                c.caption(dd, "h_n", "n(λ)", rr.pt(x1, hy), C_MUTED, "left", start)?;
                c.caption(dd, "h_d", "δ(λ)", rr.pt(x2, hy), C_MUTED, "left", start)?;
                for (k, kc) in cols.iter().enumerate() {
                    let y = hy - 26.0 - 29.0 * k as f64;
                    let hex = col_hex(kc.lam);
                    c.dot(dd, &format!("sw{k}"), "colour swatch", rr.pt(22.0, y), 7.0, &hex, start)?;
                    c.text(dd, &format!("row{k}_lam"), &format!("{} nm", trim(kc.lam)), rr.pt(x0, y), &light(kc.lam), "left", start)?;
                    c.tick(dd, &format!("row{k}_n"), &f4(kc.n), rr.pt(x1, y), C_TEXT, "left", start)?;
                    match kc.ps {
                        Some(q) => c.text(dd, &format!("row{k}_d"), &format!("{}°", f2(q.delta.to_degrees())), rr.pt(x2, y), C_DEL, "left", start)?,
                        None => c.caption(dd, &format!("row{k}_d"), "no ray (TIR)", rr.pt(x2, y), C_DEL, "left", start)?,
                    };
                }
                let by = hy - 26.0 - 29.0 * 7.0 - 6.0;
                lines.push((format!("A = {}°, i1 = {}°", f1(a_deg), f1(i1_deg)), C_TEXT.into()));
                lines.push((format!("{}: n = B + C/λ²", glass_name.trim_end_matches(" glass")), C_MUTED.into()));
                lines.push((match spread.as_f64() {
                    Some(sp) => format!("δviolet − δred = {}°", f2(sp)),
                    None => "only one colour emerges".into(),
                }, C_DEL.into()));
                for (i, (t, cl)) in lines.iter().enumerate() {
                    c.caption(dd, &format!("rd{}", i + 1), t, rr.pt(14.0, by - 24.0 * i as f64), cl, "left", start)?;
                }
                lines.clear();
            }
        }
        for (i, (t, cl)) in lines.iter().enumerate() {
            c.caption(dd, &format!("rd{}", i + 1), t, rr.pt(14.0, rh_px - 50.0 - 26.0 * i as f64), cl, "left", start)?;
        }

        // ---- graph: deviation against incidence, minimum marked
        let mut gmap = Value::Null;
        if let (Some(gc), Some((dm, im))) = (&bot_card, min_dev) {
            let (gw, gh) = (gc.w(), gc.h());
            c.title(dd, "g_title", "Deviation δ (°)", gc.pt(14.0, gh - CARD_TITLE_DROP), start)?;
            let gi = g_i.unwrap_or(0.0).to_degrees().max(0.0);
            let xlo = (gi / 20.0).floor() * 20.0;
            let xhi = 90.0;
            let curve_d = |i_deg: f64| pr::deviation(ar, nn, i_deg.to_radians()).map(f64::to_degrees);
            let dmax = [gi + 1e-6, 90.0].iter().filter_map(|&i| curve_d(i)).fold(dm.to_degrees(), f64::max);
            let ylo = ((dm.to_degrees() - 1.0) / 10.0).floor() * 10.0;
            let yhi = (dmax / 10.0).ceil() * 10.0;
            let ystep = if yhi - ylo > 50.0 { 20.0 } else { 10.0 };
            let yhi = ylo + ((yhi - ylo) / ystep).ceil() * ystep;
            let (gx0, gx1, gy0, gy1) = (58.0, gw - 18.0, 54.0, gh - CARD_TITLE_DROP - 34.0);
            let px = |x: f64| gx0 + (gx1 - gx0) * (x - xlo) / (xhi - xlo);
            let py = |y: f64| gy0 + (gy1 - gy0) * (y - ylo) / (yhi - ylo);
            c.seg(dd, "g_x", gc.pt(gx0, gy0), gc.pt(gx1, gy0), C_MUTED, 2.0, false, false, "incidence axis", start)?;
            c.seg(dd, "g_y", gc.pt(gx0, gy0), gc.pt(gx0, gy1), C_MUTED, 2.0, false, false, "deviation axis", start)?;
            let mut x = xlo;
            while x <= xhi + 1e-9 {
                c.seg(dd, &format!("g_xt{}", x as i64), gc.pt(px(x), gy0), gc.pt(px(x), gy0 - 8.0), C_MUTED, 2.0, false, false, "tick", start)?;
                c.tick(dd, &format!("g_xt{}_lbl", x as i64), &trim(x), gc.pt(px(x), gy0 - 19.0), C_MUTED, "center", start)?;
                x += 20.0;
            }
            c.text(dd, "g_xlab", "incidence i1 (°)", gc.pt((gx0 + gx1) / 2.0, 8.0), C_MUTED, "center", start)?;
            let mut y = ylo;
            while y <= yhi + 1e-9 {
                c.seg(dd, &format!("g_yt{}", y as i64), gc.pt(gx0 - 8.0, py(y)), gc.pt(gx0, py(y)), C_MUTED, 2.0, false, false, "tick", start)?;
                c.tick(dd, &format!("g_yt{}_lbl", y as i64), &trim(y), gc.pt(gx0 - 12.0, py(y)), C_MUTED, "right", start)?;
                y += ystep;
            }
            let ns = 90;
            let pts: Vec<[String; 2]> = (0..=ns)
                .filter_map(|j| {
                    let i_deg = (gi + 1e-6) + (xhi - gi - 1e-6) * j as f64 / ns as f64;
                    curve_d(i_deg).map(|dv| gc.pt(px(i_deg), py(dv)))
                })
                .collect();
            c.line(dd, "g_curve", "deviation against incidence", pts, &ray_col, 4.0, start)?;
            let (mx, my) = (px(im.to_degrees()), py(dm.to_degrees()));
            c.seg(dd, "g_gx", gc.pt(mx, gy0), gc.pt(mx, my), C_DEL, 2.0, true, false, "minimum, incidence", start)?;
            c.seg(dd, "g_gy", gc.pt(gx0, my), gc.pt(mx, my), C_DEL, 2.0, true, false, "minimum, deviation", start)?;
            c.dot(dd, "g_min", "minimum deviation", gc.pt(mx, my), 7.0, C_DEL, start)?;
            c.text(dd, "g_min_lbl", "min", gc.pt(mx, my + 22.0), C_DEL, "center", start)?;
            gmap = json!({"x0": gc.r[0] + gx0 / w.sx, "x1": gc.r[0] + gx1 / w.sx, "y0": gc.r[1] + gy0 / w.sy, "y1": gc.r[1] + gy1 / w.sy,
                "x_lo_deg": xlo, "x_hi_deg": xhi, "y_lo_deg": ylo, "y_hi_deg": yhi});
        }

        data = json!({"mode": mode, "apex_deg": a_deg, "n": nn, "glass": glass_name, "wavelength_nm": if med.fixed.is_some() { Value::Null } else { json!(lam_nm) },
            "cauchy_b": med.b, "cauchy_c_um2": med.c, "incidence_deg": i1.to_degrees(), "r1_deg": r1.to_degrees(), "r2_deg": r2.to_degrees(),
            "sin_e": sin_e, "emergent": ps.is_some(), "e_deg": ps.map(|q| q.e.to_degrees()), "deviation_deg": ps.map(|q| q.delta.to_degrees()),
            "critical_angle_deg": crit, "first_emergent_incidence_deg": g_i.map(f64::to_degrees),
            "min_deviation_deg": min_dev.map(|m| m.0.to_degrees()), "min_incidence_deg": min_dev.map(|m| m.1.to_degrees()),
            "n_from_min": min_dev.map(|m| pr::n_from_min(ar, m.0)),
            "colours": cdata, "spread_deg": spread, "figure": fig,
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
        "min_deviation" => {
            let (dm, im) = min_dev.unwrap_or((0.0, 0.0));
            format!("prism `{id}`: A = {} deg, {}, minimum deviation {} deg at i1 = {} deg (n = sin((A + dmin)/2) / sin(A/2))", trim(a_deg), n_label, f2(dm.to_degrees()), f2(im.to_degrees()))
        }
        "dispersion" => format!("prism `{id}`: white light at i1 = {} deg through A = {} deg {}: violet deviates {} deg more than red", trim(i1_deg), trim(a_deg), glass_name, data["spread_deg"].as_f64().map_or("-".into(), f2)),
        _ => match ps {
            Some(q) => format!("prism `{id}`: A = {} deg, {}, i1 = {} deg: r1 = {}, r2 = {}, e = {}, deviation {} deg", trim(a_deg), n_label, trim(i1_deg), f2(r1.to_degrees()), f2(r2.to_degrees()), f2(q.e.to_degrees()), f2(q.delta.to_degrees())),
            None => format!("prism `{id}`: A = {} deg, {}, i1 = {} deg: no emergent ray (total internal reflection at face 2, r2 = {} deg > critical {} deg)", trim(a_deg), n_label, trim(i1_deg), f2(r2.to_degrees()), f2(crit)),
        },
    };
    Ok(Outcome::new(summary).created(created).data(data))
}
