//! Physics toolset: `phys_heat`. Mode `conduction`: steady heat flow along a lagged rod, drawn with a temperature colour gradient,
//! a T-x graph (a straight line; piecewise linear with kinks for slabs in series), and readouts `Q/t = k A (Th - Tc) / L`, `dT/dx`,
//! `R = L / (k A)`; slabs in `series` (resistances add, one common `Q/t`) or `parallel` (each slab's share of `Q/t`). Mode
//! `calorimetry`: a hot body mixed into a cold liquid (optionally with ice), final temperature from energy conservation, before and
//! after pictures, a heating curve with the flat latent-heat plateau, and the heat lost / gained balance. Closed forms in
//! `crate::physics::heat`.
use super::build::n;
use super::physics::*;
use super::physics_look::{CARD_TITLE_DROP, auto_look, hide_world_scale, is_25d, put_plate_rect};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::heat as ht;
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

const C_HOT: &str = "#ff8a65";
const C_COLD: &str = "#58c4dd";
const C_LINE: &str = "#ffd166";
const C_OK: &str = "#81c784";
const SLAB_COL: [&str; 3] = ["#58c4dd", "#ffd166", "#ba68c8"];
const C_ICE: &str = "#cfe9ff";

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_heat", "physics", 2, "Heat transfer and calorimetry. Mode `conduction` (default): steady heat flow along a rod of length `length` (m, default 1) and cross-section `area` (cm^2, default 4) with conductivity `k` (W/(m K), default copper 385), hot end `th` and cold end `tc` (`unit` `C` default or `K`; default 100 and 0 degC), sides lagged. The rod is drawn with a temperature colour gradient (hot to cold) between a hot and a cold reservoir, next to a T-x graph (a straight line in the steady state; honest axes in m and degC or K) and readouts Q/t = k A (Th - Tc)/L, dT/dx = (Tc - Th)/L and R = L/(k A). Optional `slabs` (2 or 3 of `{k, l, area}`) with `arrangement` `series` (default; common `area`, each slab `k` and length `l`, default `length`/n: R_total = sum L_i/(k_i A), the same Q/t through every slab, interface temperatures computed, piecewise-linear T-x graph with kinks at the interfaces) or `parallel` (slabs side by side between the same ends: common `length`, each slab `k` and `area`; Q/t = sum k_i A_i (Th - Tc)/L, each slab's share shown). Mode `calorimetry`: a hot body (`m1` kg, `c1` J/(kg K) default copper 385, `t1` degC default 200) put into a cold liquid (`m2` kg default 0.3, `c2` default water 4186, `t2` degC default 20), optionally with `ice_g` grams of ice at `t_ice` (default 0, at most 0 degC, `c_ice` default 2100; latent heat of fusion 334 kJ/kg). The final temperature Tf follows from energy conservation (heat lost = heat gained); if not all the ice melts, Tf = 0 degC and the melted mass is reported. Draws the bodies before and after with temperatures, a heating curve (T against heat absorbed; flat plateau for melting) and readouts Q_lost, Q_gained, Tf and their balance. Refuses nonsense (Th <= Tc, non-positive sizes, ...). Static picture (hold `hold` seconds). Returns every number and the map from graph values to the scene.", HeatArgs, r#"{"id":"ht","mode":"conduction"}"#, phys_heat)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SlabArg {
    /// Thermal conductivity of the slab in W/(m K).
    pub k: f64,
    /// series: length along the heat flow in m (default `length`/n).
    pub l: Option<f64>,
    /// parallel: cross-section in cm^2 (default `area`).
    pub area: Option<f64>,
    /// Optional name shown in the picture (default `slab i`).
    pub name: Option<String>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HeatArgs {
    /// Id prefix (default `ht`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `conduction` (default) or `calorimetry`.
    pub mode: Option<String>,
    /// conduction: rod length in m (default 1; series slabs: the sum of the slab lengths).
    pub length: Option<f64>,
    /// conduction: cross-section in cm^2 (default 4).
    pub area: Option<f64>,
    /// conduction: conductivity in W/(m K) (default copper 385).
    pub k: Option<f64>,
    /// conduction: hot-end temperature (default 100 degC or 373.15 K).
    pub th: Option<f64>,
    /// conduction: cold-end temperature (default 0 degC or 273.15 K).
    pub tc: Option<f64>,
    /// conduction: temperature unit of `th`, `tc` and the graph, `C` (default) or `K`.
    pub unit: Option<String>,
    /// conduction: `series` (default) or `parallel`; needs `slabs`.
    pub arrangement: Option<String>,
    /// conduction: two or three slabs instead of one uniform rod.
    pub slabs: Option<Vec<SlabArg>>,
    /// calorimetry: mass of the hot body in kg (default 0.5).
    pub m1: Option<f64>,
    /// calorimetry: specific heat of the hot body in J/(kg K) (default copper 385).
    pub c1: Option<f64>,
    /// calorimetry: temperature of the hot body in degC (default 200).
    pub t1: Option<f64>,
    /// calorimetry: mass of the cold liquid in kg (default 0.3).
    pub m2: Option<f64>,
    /// calorimetry: specific heat of the liquid in J/(kg K) (default water 4186).
    pub c2: Option<f64>,
    /// calorimetry: temperature of the liquid in degC (default 20; not below 0).
    pub t2: Option<f64>,
    /// calorimetry: mass of ice added in grams (default 0, none).
    pub ice_g: Option<f64>,
    /// calorimetry: temperature of the ice in degC (default 0; at most 0).
    pub t_ice: Option<f64>,
    /// calorimetry: specific heat of ice in J/(kg K) (default 2100).
    pub c_ice: Option<f64>,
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

fn trim(v: f64) -> String {
    let s = format!("{v:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" {
        "0".into()
    } else {
        s.into()
    }
}
/// About three significant digits.
fn sg(v: f64) -> String {
    if v == 0.0 || !v.is_finite() {
        return "0".into();
    }
    let d = (2 - v.abs().log10().floor() as i32).clamp(0, 6) as usize;
    let s = format!("{v:.d$}");
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
    if s == "-0" { "0".into() } else { s }
}
fn d2(v: f64) -> String {
    let s = format!("{v:.2}");
    if s == "-0.00" { "0.00".into() } else { s }
}
fn d1(v: f64) -> String {
    let s = format!("{v:.1}");
    if s == "-0.0" { "0.0".into() } else { s }
}
/// Heat in J or kJ.
fn fq(v: f64) -> String {
    if v.abs() >= 1.0e4 { format!("{} kJ", d2(v / 1000.0)) } else { format!("{} J", d1(v)) }
}
fn fin(v: f64, what: &str) -> Result<f64> {
    if v.is_finite() { Ok(v) } else { Err(ToolError(format!("{what} must be a finite number"))) }
}
fn pos(v: Option<f64>, def: f64, what: &str) -> Result<f64> {
    let v = fin(v.unwrap_or(def), what)?;
    if v > 0.0 { Ok(v) } else { Err(ToolError(format!("{what} must be positive (got {})", trim(v)))) }
}

/// Thermal colours from cold (blue) through cyan and yellow to hot (red) for a temperature between `lo` and `hi`.
fn tcol(t: f64, lo: f64, hi: f64) -> String {
    let f = if hi > lo { ((t - lo) / (hi - lo)).clamp(0.0, 1.0) } else { 0.5 };
    let stops = [[59.0, 91.0, 219.0], [70.0, 190.0, 220.0], [250.0, 220.0, 90.0], [255.0, 140.0, 60.0], [225.0, 50.0, 50.0]];
    let x = f * 4.0;
    let i = (x.floor() as usize).min(3);
    let u = x - i as f64;
    let c: Vec<u8> = (0..3).map(|k| (stops[i][k] + (stops[i + 1][k] - stops[i][k]) * u).round() as u8).collect();
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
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

/// A plot area inside a card: pixel box and the value ranges it shows.
#[derive(Clone, Copy)]
struct Plot {
    c: Card,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    xr: [f64; 2],
    yr: [f64; 2],
}
impl Plot {
    fn new(c: Card, xr: [f64; 2], yr: [f64; 2]) -> Plot {
        Plot { c, x0: 84.0, y0: 52.0, x1: c.w() - 76.0, y1: c.h() - 76.0, xr, yr }
    }
    fn px(&self, x: f64, y: f64) -> (f64, f64) {
        (self.x0 + (x - self.xr[0]) / (self.xr[1] - self.xr[0]) * (self.x1 - self.x0), self.y0 + (y - self.yr[0]) / (self.yr[1] - self.yr[0]) * (self.y1 - self.y0))
    }
    fn at(&self, x: f64, y: f64) -> [String; 2] {
        let (a, b) = self.px(x, y);
        self.c.pt(a, b)
    }
    /// The plot box in world metres: `[x_min, y_min, x_max, y_max]`.
    fn world_box(&self) -> [f64; 4] {
        [self.c.r[0] + self.x0 / self.c.sx, self.c.r[1] + self.y0 / self.c.sy, self.c.r[0] + self.x1 / self.c.sx, self.c.r[1] + self.y1 / self.c.sy]
    }
}

fn nice_ticks(lo: f64, hi: f64, target: f64) -> Vec<f64> {
    let st = nice_step((hi - lo) / target);
    let mut k = (lo / st - 1e-9).ceil();
    let mut v = vec![];
    while k * st <= hi + 1e-9 * st {
        v.push(k * st);
        k += 1.0;
    }
    v
}

struct Ctx {
    id: String,
    wid: String,
    created: Vec<String>,
    look: bool,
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
    fn text(&mut self, d: &mut Doc, name: &str, text: &str, at: [String; 2], color: &str, align: &str, t: f64) -> Result<()> {
        let v = text_obj(&format!("{}_{name}", self.id), &self.wid.clone(), text, at, 17.0, color, align);
        self.add(d, v, false, t)?;
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    fn seg(&mut self, d: &mut Doc, name: &str, from: [String; 2], to: [String; 2], color: &str, width: f64, dash: bool, label: &str, t: f64) -> Result<()> {
        let mut v = seg_obj(&format!("{}_{name}", self.id), &self.wid.clone(), from, to, color, width, false);
        v["label"] = json!(label);
        if dash {
            v["dash"] = json!([8, 6]);
        }
        self.add(d, v, false, t)?;
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    fn line(&mut self, d: &mut Doc, name: &str, label: &str, pts: Vec<[String; 2]>, color: &str, width: f64, dash: bool, t: f64) -> Result<()> {
        let mut v = json!({"id": format!("{}_{name}", self.id), "label": label, "type": "polyline", "on": self.wid, "closed": false, "color": color, "width": width, "points": pts});
        if dash {
            v["dash"] = json!([8, 6]);
        }
        self.add(d, v, false, t)?;
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    fn dot(&mut self, d: &mut Doc, name: &str, label: &str, at: [String; 2], radius: f64, color: &str, t: f64) -> Result<()> {
        self.add(d, json!({"id": format!("{}_{name}", self.id), "label": label, "type": "point", "on": self.wid, "x": at[0], "y": at[1], "radius": radius, "color": color}), true, t)?;
        Ok(())
    }
    /// A rectangle in pixels of card `c`: filled with `color` at opacity `op` (0 = outline only), edge colour `edge`.
    #[allow(clippy::too_many_arguments)]
    fn rect(&mut self, d: &mut Doc, name: &str, label: &str, c: &Card, b: [f64; 4], color: &str, op: f64, edge: &str, ew: f64, t: f64) -> Result<()> {
        let pts = vec![c.pt(b[0], b[1]), c.pt(b[2], b[1]), c.pt(b[2], b[3]), c.pt(b[0], b[3])];
        let mut v = json!({"id": format!("{}_{name}", self.id), "label": label, "type": "polygon", "on": self.wid, "closed": true, "color": edge, "width": ew, "points": pts});
        if op > 0.0 {
            v["fill"] = json!(color);
            v["fill_opacity"] = json!(op);
        }
        self.add(d, v, false, t)?;
        Ok(())
    }
    /// Cylinder-like light on a solid box (2.5D only): a bright band on top, a dark band at the bottom.
    fn sheen(&mut self, d: &mut Doc, name: &str, c: &Card, b: [f64; 4], t: f64) -> Result<()> {
        if !self.look {
            return Ok(());
        }
        let h = b[3] - b[1];
        self.rect(d, &format!("{name}_hi"), "light", c, [b[0], b[3] - 0.3 * h, b[2], b[3]], "#ffffff", 0.2, "#00000000", 1.0, t)?;
        self.rect(d, &format!("{name}_lo"), "shade", c, [b[0], b[1], b[2], b[1] + 0.28 * h], "#000000", 0.25, "#00000000", 1.0, t)
    }
    /// A dark label pill with text centred at `(cx, y)`.
    #[allow(clippy::too_many_arguments)]
    fn pill(&mut self, d: &mut Doc, name: &str, c: &Card, cx: f64, y: f64, text: &str, color: &str, t: f64) -> Result<()> {
        let w = text.chars().count() as f64 * 10.0 + 14.0;
        self.rect(d, &format!("{name}_bg"), "label background", c, [cx - w / 2.0, y - 3.0, cx + w / 2.0, y + 23.0], "#101624", 0.78, "#00000000", 1.0, t)?;
        self.text(d, name, text, c.pt(cx, y), color, "center", t)
    }
    /// Axes with ticks `(value, label)` on both axes (a tick is dropped when it would sit within 26 px of an earlier one).
    #[allow(clippy::too_many_arguments)]
    fn axes(&mut self, d: &mut Doc, p: &Plot, xt: &[(f64, String)], yt: &[(f64, String)], xlab: &str, ylab: &str, t: f64) -> Result<()> {
        let c = &p.c;
        self.seg(d, "ax_y", c.pt(p.x0, p.y0), c.pt(p.x0, p.y1), C_MUTED, 2.0, false, "vertical axis", t)?;
        self.seg(d, "ax_x", c.pt(p.x0, p.y0), c.pt(p.x1, p.y0), C_MUTED, 2.0, false, "horizontal axis", t)?;
        let mut kept: Vec<f64> = vec![];
        for (i, (v, lab)) in yt.iter().enumerate() {
            let (px, py) = p.px(p.xr[0], *v);
            if kept.iter().any(|k| (k - py).abs() < 26.0) {
                continue;
            }
            kept.push(py);
            self.seg(d, &format!("yt{i}"), c.pt(px - 8.0, py), c.pt(px, py), C_MUTED, 2.0, false, "tick", t)?;
            self.text(d, &format!("yt{i}_lbl"), lab, c.pt(px - 14.0, py - 7.0), C_MUTED, "right", t)?;
        }
        let mut kx: Vec<f64> = vec![];
        for (i, (v, lab)) in xt.iter().enumerate() {
            let (px, py) = p.px(*v, p.yr[0]);
            if kx.iter().any(|k| (k - px).abs() < 80.0) {
                continue;
            }
            kx.push(px);
            self.seg(d, &format!("xt{i}"), c.pt(px, py), c.pt(px, py - 8.0), C_MUTED, 2.0, false, "tick", t)?;
            self.text(d, &format!("xt{i}_lbl"), lab, c.pt(px, py - 34.0), C_MUTED, "center", t)?;
        }
        self.text(d, "xlab", xlab, c.pt(p.x1 + 12.0, p.y0 - 10.0), C_TEXT, "left", t)?;
        self.text(d, "ylab", ylab, c.pt(p.x0 - 74.0, p.y1 + 8.0), C_TEXT, "left", t)?;
        Ok(())
    }
}

/// One slab as the picture and the readouts use it.
#[derive(Clone)]
struct SlabRow {
    k: f64,
    l: f64,
    a: f64, // m^2
    name: String,
}

#[allow(clippy::too_many_arguments)]
fn phys_heat(s: &mut Session, a: HeatArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "ht".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let mode = a.mode.clone().unwrap_or_else(|| "conduction".into()).to_lowercase();
    if mode != "conduction" && mode != "calorimetry" {
        return Err(ToolError(format!("unknown mode `{mode}` (`conduction` or `calorimetry`)")));
    }
    let foreign: Vec<&str> = if mode == "conduction" {
        [("m1", a.m1), ("c1", a.c1), ("t1", a.t1), ("m2", a.m2), ("c2", a.c2), ("t2", a.t2), ("ice_g", a.ice_g), ("t_ice", a.t_ice), ("c_ice", a.c_ice)].iter().filter(|x| x.1.is_some()).map(|x| x.0).collect()
    } else {
        [("length", a.length), ("area", a.area), ("k", a.k), ("th", a.th), ("tc", a.tc)].iter().filter(|x| x.1.is_some()).map(|x| x.0).chain(a.unit.iter().map(|_| "unit")).chain(a.arrangement.iter().map(|_| "arrangement")).chain(a.slabs.iter().map(|_| "slabs")).collect()
    };
    if !foreign.is_empty() {
        return Err(ToolError(format!("{} only apply to the other mode: mode `{mode}` does not use them", foreign.join(", "))));
    }
    let hold = pos(a.hold, 3.0, "hold")?;
    let mut data = json!({"mode": mode});
    let summary: String;

    // ---------------------------------------------------------------- inputs and physics
    let mut rows: Vec<SlabRow> = vec![];
    let mut arrangement = String::new();
    let (mut th, mut tc, mut length, mut area_m2) = (0.0, 0.0, 1.0, 4e-4);
    let mut unit_c = true;
    let (mut q_total, mut r_total) = (0.0, 0.0);
    let mut temps: Vec<f64> = vec![];
    let mut shares: Vec<f64> = vec![];
    let mut cal: Option<ht::Mix> = None;
    let (mut m1, mut c1, mut t1, mut m2, mut c2, mut t2, mut mi, mut t_ice, mut c_ice) = (0.5, 385.0, 200.0, 0.3, 4186.0, 20.0, 0.0, 0.0, 2100.0);
    if mode == "conduction" {
        let u = a.unit.clone().unwrap_or_else(|| "C".into()).to_lowercase();
        unit_c = match u.as_str() {
            "c" | "degc" | "celsius" | "°c" => true,
            "k" | "kelvin" => false,
            _ => return Err(ToolError(format!("unknown unit `{u}` (`C` or `K`)"))),
        };
        th = fin(a.th.unwrap_or(if unit_c { 100.0 } else { 373.15 }), "th")?;
        tc = fin(a.tc.unwrap_or(if unit_c { 0.0 } else { 273.15 }), "tc")?;
        let floor = if unit_c { -273.15 } else { 0.0 };
        if tc <= floor || th <= floor {
            return Err(ToolError(format!("temperatures must be above absolute zero ({} {})", trim(floor), if unit_c { "°C" } else { "K" })));
        }
        if th <= tc {
            return Err(ToolError(format!("the hot end must be hotter than the cold end: th = {} must exceed tc = {} (heat flows from hot to cold)", trim(th), trim(tc))));
        }
        length = pos(a.length, 1.0, "length")?;
        area_m2 = pos(a.area, 4.0, "area")? * 1e-4;
        let k = pos(a.k, ht::K_COPPER, "k")?;
        if let Some(sl) = &a.slabs {
            if sl.len() < 2 || sl.len() > 3 {
                return Err(ToolError(format!("`slabs` takes two or three slabs (got {})", sl.len())));
            }
            if a.k.is_some() {
                return Err(ToolError("with `slabs` give each slab its own `k` (the top-level `k` is for a single uniform rod)".into()));
            }
            arrangement = a.arrangement.clone().unwrap_or_else(|| "series".into()).to_lowercase();
            if arrangement != "series" && arrangement != "parallel" {
                return Err(ToolError(format!("unknown arrangement `{arrangement}` (`series` or `parallel`)")));
            }
            let nn = sl.len() as f64;
            for (i, x) in sl.iter().enumerate() {
                let kk = pos(Some(x.k), 1.0, &format!("slab {} k", i + 1))?;
                let name = x.name.clone().unwrap_or_else(|| format!("slab {}", i + 1));
                if arrangement == "series" {
                    if x.area.is_some() {
                        return Err(ToolError("series slabs share the cross-section: set the top-level `area`, not a slab `area`".into()));
                    }
                    let l = pos(x.l, length / nn, &format!("slab {} l", i + 1))?;
                    rows.push(SlabRow { k: kk, l, a: area_m2, name });
                } else {
                    if x.l.is_some() {
                        return Err(ToolError("parallel slabs share the length: set the top-level `length`, not a slab `l`".into()));
                    }
                    let aa = pos(x.area, area_m2 * 1e4, &format!("slab {} area", i + 1))? * 1e-4;
                    rows.push(SlabRow { k: kk, l: length, a: aa, name });
                }
            }
            if arrangement == "series" {
                let tot: f64 = rows.iter().map(|r| r.l).sum();
                if a.length.is_some() && (tot - length).abs() > 1e-6 * length {
                    return Err(ToolError(format!("`length` = {} m does not match the slab lengths, which add up to {} m", trim(length), trim(tot))));
                }
                length = tot;
                if rows.iter().any(|r| r.l < 0.22 * tot) {
                    return Err(ToolError("each series slab must be at least 22% of the total length so its label fits (make the lengths less lopsided)".into()));
                }
            }
        } else if a.arrangement.is_some() {
            return Err(ToolError("`arrangement` needs `slabs`".into()));
        }
        if rows.is_empty() {
            rows.push(SlabRow { k, l: length, a: area_m2, name: "rod".into() });
            q_total = ht::rate(k, area_m2, th, tc, length);
            r_total = ht::resistance(length, k, area_m2);
            temps = vec![th, tc];
        } else {
            let sl: Vec<ht::Slab> = rows.iter().map(|r| ht::Slab { k: r.k, l: r.l, a: r.a }).collect();
            if arrangement == "series" {
                q_total = ht::series_rate(&sl, th, tc);
                r_total = ht::series_resistance(&sl);
                temps = ht::series_temps(&sl, th, tc);
            } else {
                shares = ht::parallel_rates(&sl, th, tc, length);
                q_total = shares.iter().sum();
                r_total = (th - tc) / q_total;
                temps = vec![th, tc];
            }
        }
        let ul = if unit_c { "°C" } else { "K" };
        summary = format!("heat `{id}` conduction{}: Q/t = {} W, R = {} K/W, dT/dx = {} K/m (Th = {} {ul}, Tc = {} {ul})", if arrangement.is_empty() { String::new() } else { format!(" ({arrangement} slabs)") }, sg(q_total), sg(r_total), sg(ht::gradient(th, tc, length)), trim(th), trim(tc));
    } else {
        m1 = pos(a.m1, 0.5, "m1")?;
        c1 = pos(a.c1, ht::K_COPPER, "c1")?;
        t1 = fin(a.t1.unwrap_or(200.0), "t1")?;
        m2 = pos(a.m2, 0.3, "m2")?;
        c2 = pos(a.c2, ht::C_WATER, "c2")?;
        t2 = fin(a.t2.unwrap_or(20.0), "t2")?;
        let ice_g = fin(a.ice_g.unwrap_or(0.0), "ice_g")?;
        if ice_g < 0.0 {
            return Err(ToolError(format!("ice_g must not be negative (got {} g)", trim(ice_g))));
        }
        mi = ice_g / 1000.0;
        t_ice = fin(a.t_ice.unwrap_or(0.0), "t_ice")?;
        if t_ice > 0.0 {
            return Err(ToolError(format!("ice cannot be warmer than 0 °C (t_ice = {} °C)", trim(t_ice))));
        }
        c_ice = pos(a.c_ice, ht::C_ICE, "c_ice")?;
        if a.t_ice.is_some() && mi <= 0.0 {
            return Err(ToolError("`t_ice` needs `ice_g` above 0".into()));
        }
        if t2 < 0.0 {
            return Err(ToolError(format!("the liquid must start at 0 °C or above (t2 = {} °C): freezing is not modelled", trim(t2))));
        }
        if t1 <= t2 {
            return Err(ToolError(format!("the body must start hotter than the liquid: t1 = {} °C must exceed t2 = {} °C", trim(t1), trim(t2))));
        }
        let m = ht::mix(m1, c1, t1, m2, c2, t2, mi, t_ice, c_ice).map_err(ToolError)?;
        summary = if mi > 0.0 && m.ice_left > 1e-12 {
            format!("heat `{id}` calorimetry: Tf = 0 °C, {} g of {} g ice melts ({} g remain); Q_lost = {} = Q_gained = {}", sg(m.melted * 1000.0), sg(ice_g), sg(m.ice_left * 1000.0), fq(m.q_lost), fq(m.q_gained))
        } else {
            format!("heat `{id}` calorimetry: Tf = {} °C; Q_lost = {} = Q_gained = {}", sg(m.tf), fq(m.q_lost), fq(m.q_gained))
        };
        cal = Some(m);
    }

    // ---------------------------------------------------------------- drawing
    let mut created: Vec<String> = vec![];
    let mut graph_map = json!({});
    let mut t_end = 0.0;
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let look = is_25d(&w, &a.style)?;
        let (xw, yh) = (w.x[1] - w.x[0], w.y[1] - w.y[0]);
        let start = default_start(d, a.start);
        t_end = start + 0.8 + hold;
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
        if rh * w.sy < 430.0 || rw * w.sx < 760.0 {
            return Err(ToolError(format!("the drawing area ({} by {} px) is too small for the picture, graph and readouts (needs at least 760 by 430 px): enlarge `rect` or `size`", (rw * w.sx).round(), (rh * w.sy).round())));
        }
        hide_world_scale(d, &wid);
        let gx = 14.0 / w.sx;
        let gy = 14.0 / w.sy;
        let mk = |r: [f64; 4]| Card { r, sx: w.sx, sy: w.sy };
        let ysplit = rc[3] - 176.0 / w.sy;
        let sc = mk([rc[0], ysplit + gy / 2.0, rc[2], rc[3]]);
        let split = rc[0] + 0.58 * rw;
        let gr = mk([rc[0], rc[1], split - gx / 2.0, ysplit - gy / 2.0]);
        let rd = mk([split + gx / 2.0, rc[1], rc[2], ysplit - gy / 2.0]);
        let mut c = Ctx { id: id.clone(), wid: wid.clone(), created: vec![], look };
        for (nm, cd) in [("schematic", sc), ("graph", gr), ("readout", rd)] {
            let pid = format!("plate_{id}_{nm}");
            if look {
                put_plate_rect(d, &pid, &wid, &w, cd.r, start, &mut c.created)?;
            } else {
                let p = cd.r;
                let q4 = vec![[n(p[0]), n(p[1])], [n(p[2]), n(p[1])], [n(p[2]), n(p[3])], [n(p[0]), n(p[3])]];
                c.add(d, json!({"id": pid, "label": "panel", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 2, "points": q4}), true, start)?;
            }
        }
        let (sw, sh) = (sc.w(), sc.h());
        let gh = gr.h();
        let rh_px = rd.h();
        let mut lines: Vec<(String, String)> = vec![];
        c.text(d, "rd_title", "Readouts", rd.pt(16.0, rh_px - CARD_TITLE_DROP), C_MUTED, "left", start)?;

        if mode == "conduction" {
            let ul = if unit_c { "°C" } else { "K" };
            let tf = |v: f64| format!("{} {ul}", trim((v * 100.0).round() / 100.0));
            let (lo_t, hi_t) = (tc, th);
            let parallel = arrangement == "parallel";
            let single = rows.len() == 1;
            let title = match (single, parallel) {
                (true, _) => "Steady conduction along a lagged rod",
                (false, false) => "Slabs in series: one Q/t through all",
                (false, true) => "Slabs in parallel: the Q/t add",
            };
            c.text(d, "title", title, sc.pt(16.0, sh - CARD_TITLE_DROP), C_TEXT, "left", start)?;
            let (rx0, rx1) = (160.0, sw - 160.0);
            let nn = rows.len() as f64;
            let (slab_h, gap) = (22.0, 3.0);
            let (ytop, ybot) = if parallel { let cy = 76.0; (cy + (nn * slab_h + (nn - 1.0) * gap) / 2.0, cy - (nn * slab_h + (nn - 1.0) * gap) / 2.0) } else { (86.0, 58.0) };
            let bh = [ybot - 12.0, ytop + 12.0];
            let ymid = (bh[0] + bh[1]) / 2.0;
            for (nm, lab, x0, x1, tv, side) in [("res_hot", "hot reservoir", 12.0, rx0, th, "Th"), ("res_cold", "cold reservoir", rx1, sw - 12.0, tc, "Tc")] {
                c.rect(d, nm, lab, &sc, [x0, bh[0], x1, bh[1]], &tcol(tv, lo_t, hi_t), 0.95, C_TEXT, 2.0, start)?;
                c.sheen(d, nm, &sc, [x0, bh[0], x1, bh[1]], start)?;
                c.pill(d, &format!("{nm}_t"), &sc, (x0 + x1) / 2.0, ymid - 10.0, &format!("{side} = {}", tf(tv)), C_TEXT, start)?;
            }
            // temperature along the rod (series: piecewise; one rod and parallel: straight)
            let t_at = |xm: f64| -> f64 {
                if parallel || single {
                    return ht::temp_at(th, tc, length, xm);
                }
                let mut x = 0.0;
                for (i, r) in rows.iter().enumerate() {
                    if xm <= x + r.l + 1e-12 || i == rows.len() - 1 {
                        return temps[i] + (temps[i + 1] - temps[i]) * ((xm - x) / r.l).clamp(0.0, 1.0);
                    }
                    x += r.l;
                }
                tc
            };
            let rodw = rx1 - rx0;
            let nstrip = 48usize;
            c.rect(d, "lag_top", "lagging", &sc, [rx0, ytop + 2.0, rx1, ytop + 8.0], "#8d97a8", 0.95, "#c9ced6", 1.0, start)?;
            c.rect(d, "lag_bot", "lagging", &sc, [rx0, ybot - 8.0, rx1, ybot - 2.0], "#8d97a8", 0.95, "#c9ced6", 1.0, start)?;
            let nrow = if parallel { rows.len() } else { 1 };
            for r in 0..nrow {
                let (y1, y0) = if parallel { (ytop - r as f64 * (slab_h + gap), ytop - r as f64 * (slab_h + gap) - slab_h) } else { (ytop, ybot) };
                for i in 0..nstrip {
                    let (xa, xb) = (rx0 + rodw * i as f64 / nstrip as f64, rx0 + rodw * (i + 1) as f64 / nstrip as f64);
                    let tm = t_at(length * (i as f64 + 0.5) / nstrip as f64);
                    let col = tcol(tm, lo_t, hi_t);
                    c.rect(d, &format!("strip{}_{i}", r + 1), &format!("rod slice at {}", tf(tm)), &sc, [xa, y0, (xb + 0.6).min(rx1), y1], &col, 1.0, &col, 1.0, start)?;
                }
                c.sheen(d, &format!("rod{}", r + 1), &sc, [rx0, y0, rx1, y1], start)?;
                c.rect(d, &format!("rod{}_edge", r + 1), "rod outline", &sc, [rx0, y0, rx1, y1], C_TEXT, 0.0, C_TEXT, 2.0, start)?;
            }
            if !parallel {
                // labels above the rod, lengths below it
                let dy = 34.0;
                c.seg(d, "dim", sc.pt(rx0, dy), sc.pt(rx1, dy), C_MUTED, 2.0, false, "length", start)?;
                let mut x = 0.0;
                let mut edges = vec![rx0];
                for (i, r) in rows.iter().enumerate() {
                    let (xa, xb) = (rx0 + rodw * x / length, rx0 + rodw * (x + r.l) / length);
                    let mid = (xa + xb) / 2.0;
                    let col = if single { C_TEXT } else { SLAB_COL[i] };
                    if single {
                        c.text(d, "rod_k", &format!("k = {} W/mK, A = {} cm²", sg(r.k), sg(r.a * 1e4)), sc.pt(mid, 100.0), col, "center", start)?;
                        c.text(d, "dim_lbl", &format!("L = {} m", sg(r.l)), sc.pt(mid, 8.0), col, "center", start)?;
                    } else {
                        c.text(d, &format!("sl{i}_k"), &format!("{} W/mK", sg(r.k)), sc.pt(mid, 100.0), col, "center", start)?;
                        c.text(d, &format!("sl{i}_l"), &format!("{} m", sg(r.l)), sc.pt(mid, 8.0), col, "center", start)?;
                        if i > 0 {
                            c.seg(d, &format!("bound{i}"), sc.pt(xa, dy - 6.0), sc.pt(xa, ytop + 8.0), SLAB_COL[i], 2.0, true, "slab boundary", start)?;
                        }
                    }
                    edges.push(xb);
                    x += r.l;
                }
                for (i, ex) in edges.iter().enumerate() {
                    c.seg(d, &format!("dim_e{i}"), sc.pt(*ex, dy - 6.0), sc.pt(*ex, dy + 6.0), C_MUTED, 2.0, false, "end of the length", start)?;
                }
                if !single {
                    c.text(d, "area_lbl", &format!("common A = {} cm²", sg(area_m2 * 1e4)), sc.pt(sw - 16.0, sh - CARD_TITLE_DROP), C_MUTED, "right", start)?;
                }
            } else {
                let tot: f64 = shares.iter().sum();
                for (r, row) in rows.iter().enumerate() {
                    let y0 = ytop - r as f64 * (slab_h + gap) - slab_h;
                    let txt = format!("{} W/mK, {} cm²: {} W ({:.0}%)", sg(row.k), sg(row.a * 1e4), sg(shares[r]), 100.0 * shares[r] / tot);
                    c.pill(d, &format!("sh{r}"), &sc, (rx0 + rx1) / 2.0, y0 + 0.0, &txt, SLAB_COL[r], start)?;
                }
                c.text(d, "thick_note", &format!("common L = {} m; slab thickness not to scale", sg(length)), sc.pt(sw / 2.0, 6.0), C_MUTED, "center", start)?;
            }

            // ---- T-x graph
            c.text(d, "g_title", if parallel { "Temperature along the slabs" } else if !single { "Temperature: kinks at the interfaces" } else { "Temperature along the rod" }, gr.pt(16.0, gh - CARD_TITLE_DROP), C_TEXT, "left", start)?;
            let span = th - tc;
            let yr = [tc - 0.3 * span, th + 0.2 * span];
            let p = Plot::new(gr, [0.0, length], yr);
            let mut xv: Vec<f64> = vec![];
            let mut xs = vec![0.0];
            if !parallel && !single {
                let mut x = 0.0;
                for r in &rows {
                    x += r.l;
                    xs.push(x);
                }
                xv = xs.clone();
            } else {
                xs.push(length);
                xv.extend(nice_ticks(0.0, length, 4.0));
            }
            let xt: Vec<(f64, String)> = xv.iter().map(|v| (*v, format!("{} m", sg(*v)))).collect();
            // priority: the two ends first, then the interfaces
            let mut yt: Vec<(f64, String)> = vec![(th, tf(th)), (tc, tf(tc))];
            if !parallel && !single {
                for tv in &temps[1..temps.len() - 1] {
                    yt.push((*tv, tf(*tv)));
                }
            }
            c.axes(d, &p, &xt, &yt, "x (m)", &format!("T ({ul})"), start)?;
            for (i, (xv_, tv)) in xs.iter().zip(temps.iter()).enumerate() {
                let (px, py) = p.px(*xv_, *tv);
                if i > 0 && i < xs.len() - 1 {
                    c.seg(d, &format!("guide_x{i}"), gr.pt(px, p.y0), gr.pt(px, py), C_MUTED, 1.5, true, "interface guide", start)?;
                }
            }
            for (i, tv) in [th, tc].iter().enumerate() {
                let (px, py) = p.px(if i == 0 { 0.0 } else { length }, *tv);
                c.seg(d, &format!("guide_t{i}"), gr.pt(p.x0, py), gr.pt(px, py), C_MUTED, 1.5, true, "temperature guide", start)?;
            }
            let pts: Vec<[String; 2]> = xs.iter().zip(temps.iter()).map(|(x, t)| p.at(*x, *t)).collect();
            c.line(d, "tx", "temperature against distance", pts, C_LINE, 4.0, false, start)?;
            for (i, (xv_, tv)) in xs.iter().zip(temps.iter()).enumerate() {
                let (px, py) = p.px(*xv_, *tv);
                c.dot(d, &format!("pt{i}"), "temperature point", gr.pt(px, py), 7.0, C_LINE, start)?;
                if i > 0 && i < xs.len() - 1 {
                    c.text(d, &format!("pt{i}_lbl"), &format!("T{}{} = {}", i, i + 1, tf(*tv)), gr.pt(px + 12.0, py + 12.0), C_LINE, "left", start)?;
                }
            }
            if single || parallel {
                let (px, py) = p.px(length * 0.5, ht::temp_at(th, tc, length, length * 0.5));
                c.text(d, "slope_lbl", &format!("{} K/m", sg(ht::gradient(th, tc, length))), gr.pt(px + 16.0, py + 12.0), C_MUTED, "left", start)?;
            }
            let wb = p.world_box();
            graph_map = json!({"x0": wb[0], "y0": wb[1], "x1": wb[2], "y1": wb[3], "xr": p.xr, "yr": p.yr, "line_id": format!("{id}_tx")});

            // ---- readouts
            let dt = th - tc;
            if single {
                lines.push((format!("Q/t = kA(Th-Tc)/L = {} W", sg(q_total)), C_LINE.into()));
                lines.push((format!("Th - Tc = {} K", sg(dt)), C_TEXT.into()));
                lines.push((format!("dT/dx = {} K/m", sg(ht::gradient(th, tc, length))), C_TEXT.into()));
                lines.push((format!("R = L/(kA) = {} K/W", sg(r_total)), C_OK.into()));
                lines.push((format!("check: (Th-Tc)/R = {} W", sg(dt / r_total)), C_MUTED.into()));
            } else if !parallel {
                lines.push((format!("R = ΣL/(kA) = {} K/W", sg(r_total)), C_OK.into()));
                lines.push((format!("Q/t = (Th-Tc)/R = {} W", sg(q_total)), C_LINE.into()));
                for (i, r) in rows.iter().enumerate() {
                    lines.push((format!("{}: dT = {} K, {} W", r.name, sg(temps[i] - temps[i + 1]), sg(r.k * r.a * (temps[i] - temps[i + 1]) / r.l)), SLAB_COL[i].into()));
                }
                for (i, &ti) in temps.iter().enumerate().take(rows.len()).skip(1) {
                    lines.push((format!("interface T{}{} = {}", i, i + 1, tf(ti)), C_LINE.into()));
                }
            } else {
                lines.push((format!("Q/t = ΣkA(Th-Tc)/L = {} W", sg(q_total)), C_LINE.into()));
                for (i, r) in rows.iter().enumerate() {
                    lines.push((format!("{}: {} W ({:.0}%)", r.name, sg(shares[i]), 100.0 * shares[i] / q_total), SLAB_COL[i].into()));
                }
                lines.push((format!("R = (Th-Tc)/(Q/t) = {} K/W", sg(r_total)), C_OK.into()));
                lines.push((format!("dT/dx = {} K/m, all slabs", sg(ht::gradient(th, tc, length))), C_TEXT.into()));
            }
            data["unit"] = json!(if unit_c { "C" } else { "K" });
            data["length"] = json!(length);
            data["area_m2"] = json!(area_m2);
            data["th"] = json!(th);
            data["tc"] = json!(tc);
            data["delta_t"] = json!(dt);
            data["q_rate"] = json!(q_total);
            data["gradient"] = json!(ht::gradient(th, tc, length));
            data["resistance"] = json!(r_total);
            data["arrangement"] = json!(if single { "single".to_string() } else { arrangement.clone() });
            data["k"] = if single { json!(rows[0].k) } else { Value::Null };
            let sl_data: Vec<Value> = rows.iter().enumerate().map(|(i, r)| {
                if parallel {
                    json!({"name": r.name, "k": r.k, "area_m2": r.a, "length": r.l, "q_rate": shares[i], "share": shares[i] / q_total, "resistance": r.l / (r.k * r.a)})
                } else {
                    let dti = if single { dt } else { temps[i] - temps[i + 1] };
                    json!({"name": r.name, "k": r.k, "length": r.l, "area_m2": r.a, "delta_t": dti, "q_rate": r.k * r.a * dti / r.l, "resistance": r.l / (r.k * r.a)})
                }
            }).collect();
            data["slabs"] = json!(sl_data);
            data["temps"] = json!(temps);
            data["interface_temps"] = json!(if !single && !parallel { temps[1..temps.len() - 1].to_vec() } else { vec![] });
            data["strips"] = json!(nstrip);
        } else {
            // ================================================================= calorimetry
            let m = cal.clone().unwrap();
            let ice = mi > 0.0;
            let partial = ice && m.ice_left > 1e-12;
            c.text(d, "title", "Heat lost by the body = heat gained", sc.pt(16.0, sh - CARD_TITLE_DROP), C_TEXT, "left", start)?;
            let lo = t2.min(m.tf).min(if ice { t_ice.min(0.0) } else { t2 });
            let hi = t1;
            let (tot_w, bw, bhg, y0) = (m2 + mi, 100.0, 76.0, 36.0);
            let per = (bhg - 24.0) / tot_w;
            let (cb, cl, ci, ca) = if ice { (95.0, 260.0, 425.0, 640.0) } else { (130.0, 300.0, 0.0, 620.0) };
            let beaker = |c: &mut Ctx, d: &mut Doc, nm: &str, cx: f64, level: f64, col: &str, t: f64| -> Result<()> {
                let x0 = cx - bw / 2.0;
                if level > 0.0 {
                    c.rect(d, &format!("{nm}_water"), "liquid", &sc, [x0 + 2.0, y0, x0 + bw - 2.0, y0 + level], col, 0.8, "#00000000", 1.0, t)?;
                    c.sheen(d, &format!("{nm}_water"), &sc, [x0 + 2.0, y0, x0 + bw - 2.0, y0 + level], t)?;
                }
                c.line(d, &format!("{nm}_glass"), "beaker", vec![sc.pt(x0, y0 + bhg), sc.pt(x0, y0), sc.pt(x0 + bw, y0), sc.pt(x0 + bw, y0 + bhg)], C_TEXT, 3.0, false, t)
            };
            let nc = ((mi / tot_w * 8.0).round() as usize).clamp(1, 4);
            // hot body
            let hot_col = tcol(t1, lo, hi);
            c.rect(d, "body", "hot body", &sc, [cb - 32.0, y0, cb + 32.0, y0 + 60.0], &hot_col, 0.98, C_TEXT, 2.0, start)?;
            c.sheen(d, "body", &sc, [cb - 32.0, y0, cb + 32.0, y0 + 60.0], start)?;
            c.text(d, "body_t", &format!("{} kg, {} °C", sg(m1), sg(t1)), sc.pt(cb, 8.0), C_HOT, "center", start)?;
            c.text(d, "plus1", "+", sc.pt((cb + cl) / 2.0 - 4.0, y0 + 24.0), C_TEXT, "center", start)?;
            // liquid
            beaker(&mut c, d, "b2", cl, per * m2, &tcol(t2, lo, hi), start)?;
            c.text(d, "liq_t", &format!("{} kg, {} °C", sg(m2), sg(t2)), sc.pt(cl, 8.0), C_COLD, "center", start)?;
            if ice {
                c.text(d, "plus2", "+", sc.pt((cl + ci) / 2.0 - 4.0, y0 + 24.0), C_TEXT, "center", start)?;
                for i in 0..nc {
                    let (cx, cyy) = (ci - 28.0 + (i % 2) as f64 * 29.0, y0 + (i / 2) as f64 * 29.0);
                    c.rect(d, &format!("pile_ice{i}"), "ice cube", &sc, [cx, cyy, cx + 26.0, cyy + 26.0], C_ICE, 0.92, C_TEXT, 2.0, start)?;
                }
                c.text(d, "ice_t", &format!("{} g, {} °C", sg(mi * 1000.0), sg(t_ice)), sc.pt(ci, 8.0), C_ICE, "center", start)?;
            }
            // arrow
            let (xa0, xa1) = if ice { (490.0, 556.0) } else { (410.0, 490.0) };
            let ya = y0 + 38.0;
            c.seg(d, "go", sc.pt(xa0, ya), sc.pt(xa1 - 14.0, ya), C_TEXT, 4.0, false, "mix", start)?;
            c.add(d, json!({"id": format!("{id}_go_head"), "label": "mix", "type": "polygon", "on": wid, "closed": true, "color": C_TEXT, "width": 1, "fill": C_TEXT, "fill_opacity": 1.0,
                "points": [sc.pt(xa1, ya), sc.pt(xa1 - 16.0, ya + 9.0), sc.pt(xa1 - 16.0, ya - 9.0)]}), false, start)?;
            c.text(d, "go_lbl", "mix", sc.pt((xa0 + xa1) / 2.0, ya + 14.0), C_MUTED, "center", start)?;
            // after
            let after_col = tcol(m.tf, lo, hi);
            beaker(&mut c, d, "a", ca, per * tot_w, &after_col, start)?;
            c.rect(d, "a_body", "hot body, now cooler", &sc, [ca - 20.0, y0 + 2.0, ca + 20.0, y0 + 32.0], &after_col, 1.0, C_TEXT, 2.0, start)?;
            c.sheen(d, "a_body", &sc, [ca - 20.0, y0 + 2.0, ca + 20.0, y0 + 32.0], start)?;
            if partial {
                let left = (((m.ice_left / mi) * nc as f64).ceil() as usize).clamp(1, 3);
                for i in 0..left {
                    let cx = ca - bw / 2.0 + 8.0 + i as f64 * 30.0;
                    c.rect(d, &format!("a_ice{i}"), "ice cube left", &sc, [cx, y0 + per * tot_w - 8.0, cx + 26.0, y0 + per * tot_w + 18.0], C_ICE, 0.92, C_TEXT, 2.0, start)?;
                }
            }
            c.text(d, "a_t", &format!("Tf = {} °C", sg(m.tf)), sc.pt(ca, 8.0), C_LINE, "center", start)?;

            // ---- heating curve
            let curve_pts: Vec<(f64, f64)>;
            let q_axis = if ice { ht::ice_curve(mi, t_ice, c_ice, c2, &m).last().map(|p| p.0).unwrap_or(0.0) } else { m.q_hot };
            let q_full = if ice { mi * c_ice * (0.0 - t_ice) + mi * ht::LF_ICE } else { q_axis };
            c.text(d, "g_title", if ice { "Heating curve of the ice" } else { "Heating curves" }, gr.pt(16.0, gh - CARD_TITLE_DROP), C_TEXT, "left", start)?;
            let xmax = q_axis.max(if partial { q_full } else { 0.0 }) * 1.12;
            let (ymin, ymax) = (lo, if ice { m.tf.max(0.0).max(t_ice) } else { t1 });
            let span = (ymax - ymin).max(1.0);
            let p = Plot::new(gr, [0.0, xmax], [ymin - 0.3 * span, ymax + 0.18 * span]);
            let qf = |v: f64| if xmax >= 2.0e4 { format!("{} kJ", sg(v / 1000.0)) } else { format!("{} J", sg(v)) };
            let xt: Vec<(f64, String)> = nice_ticks(0.0, xmax, 3.0).into_iter().map(|v| (v, qf(v))).collect();
            let mut yt: Vec<(f64, String)> = vec![(m.tf, format!("{} °C", sg(m.tf)))];
            if ice {
                yt.push((0.0, "0 °C".into()));
                if t_ice < 0.0 {
                    yt.push((t_ice, format!("{} °C", sg(t_ice))));
                }
            } else {
                yt.push((t2, format!("{} °C", sg(t2))));
                yt.push((t1, format!("{} °C", sg(t1))));
            }
            c.axes(d, &p, &xt, &yt, if xmax >= 2.0e4 { "Q (kJ)" } else { "Q (J)" }, "T (°C)", start)?;
            let (_, tfy) = p.px(0.0, m.tf);
            c.seg(d, "tf_line", gr.pt(p.x0, tfy), gr.pt(p.x1, tfy), C_LINE, 2.0, true, "final temperature", start)?;
            if ice {
                c.text(d, "tf_lbl", &format!("Tf = {} °C", sg(m.tf)), gr.pt(p.x1, tfy + 10.0), C_LINE, "right", start)?;
                curve_pts = ht::ice_curve(mi, t_ice, c_ice, c2, &m);
                let pts: Vec<[String; 2]> = curve_pts.iter().map(|(q, t)| p.at(*q, *t)).collect();
                c.line(d, "cold", "heating curve of the ice", pts, C_COLD, 4.0, false, start)?;
                if partial {
                    let (qa, qb) = (curve_pts.last().unwrap().0, q_full);
                    c.line(d, "plateau_rest", "melting still needed for all the ice", vec![p.at(qa, 0.0), p.at(qb, 0.0)], C_COLD, 3.0, true, start)?;
                }
                let qa = mi * c_ice * (0.0 - t_ice);
                let qb = qa + m.melted * ht::LF_ICE;
                let ptxt = format!("m Lf = {}", fq(m.melted * ht::LF_ICE));
                let half = ptxt.chars().count() as f64 * 5.5;
                let mid = p.px((qa + qb) / 2.0, 0.0).0.max(p.x0 + 12.0 + half);
                c.text(d, "plateau_lbl", &ptxt, gr.pt(mid, p.px(0.0, 0.0).1 + 8.0), C_ICE, "center", start)?;
                let end = *curve_pts.last().unwrap();
                c.dot(d, "end", "final state", p.at(end.0, end.1), 8.0, C_LINE, start)?;
            } else {
                c.text(d, "tf_lbl", &format!("Tf = {} °C", sg(m.tf)), gr.pt(p.x0 + 14.0, tfy + 10.0), C_LINE, "left", start)?;
                let cold = [(0.0, t2), (m.q_hot, m.tf)];
                let hot = [(0.0, t1), (m.q_hot, m.tf)];
                c.line(d, "cold", "liquid warming", cold.iter().map(|(q, t)| p.at(*q, *t)).collect(), C_COLD, 4.0, false, start)?;
                c.line(d, "hot", "body cooling", hot.iter().map(|(q, t)| p.at(*q, *t)).collect(), C_HOT, 4.0, false, start)?;
                c.dot(d, "end", "equilibrium", p.at(m.q_hot, m.tf), 8.0, C_LINE, start)?;
                let (px, py) = p.px(m.q_hot * 0.45, t1 + (m.tf - t1) * 0.45);
                c.text(d, "hot_lbl", "body", gr.pt(px + 14.0, py + 8.0), C_HOT, "left", start)?;
                let (px, py) = p.px(m.q_hot * 0.45, t2 + (m.tf - t2) * 0.45);
                c.text(d, "cold_lbl", "liquid", gr.pt(px + 14.0, py - 30.0), C_COLD, "left", start)?;
                curve_pts = vec![(0.0, t2), (m.q_hot, m.tf)];
            }
            let wb = p.world_box();
            graph_map = json!({"x0": wb[0], "y0": wb[1], "x1": wb[2], "y1": wb[3], "xr": p.xr, "yr": p.yr, "line_id": format!("{id}_cold")});
            data["curve"] = json!(curve_pts.iter().map(|(q, t)| json!([q, t])).collect::<Vec<_>>());

            // ---- readouts
            lines.push((format!("Q_lost = {}", fq(m.q_lost)), C_HOT.into()));
            lines.push((format!("Q_gained = {}", fq(m.q_gained)), C_COLD.into()));
            lines.push((format!("Q_lost - Q_gained = {}", fq(m.q_lost - m.q_gained)), C_OK.into()));
            lines.push((format!("Tf = {} °C", sg(m.tf)), C_LINE.into()));
            if ice {
                lines.push((format!("ice takes {}", fq(m.q_ice)), C_ICE.into()));
                lines.push((if partial { format!("melts {} g of {} g", sg(m.melted * 1000.0), sg(mi * 1000.0)) } else { format!("all {} g melts", sg(mi * 1000.0)) }, C_ICE.into()));
                lines.push((if partial { "Tf stays at 0 °C".to_string() } else { "Lf = 334 kJ/kg".to_string() }, C_MUTED.into()));
            } else {
                lines.push((format!("body loses {}", fq(m.q_hot)), C_HOT.into()));
                lines.push((format!("liquid gains {}", fq(m.q_liquid)), C_COLD.into()));
            }
            data["m1"] = json!(m1);
            data["c1"] = json!(c1);
            data["t1"] = json!(t1);
            data["m2"] = json!(m2);
            data["c2"] = json!(c2);
            data["t2"] = json!(t2);
            data["ice_kg"] = json!(mi);
            data["t_ice"] = json!(t_ice);
            data["c_ice"] = json!(c_ice);
            data["lf"] = json!(ht::LF_ICE);
            data["t_final"] = json!(m.tf);
            data["q_lost"] = json!(m.q_lost);
            data["q_gained"] = json!(m.q_gained);
            data["q_hot"] = json!(m.q_hot);
            data["q_liquid"] = json!(m.q_liquid);
            data["q_ice"] = json!(m.q_ice);
            data["melted_kg"] = json!(m.melted);
            data["ice_left_kg"] = json!(m.ice_left);
            data["all_melted"] = json!(ice && !partial);
            data["balance"] = json!(m.q_lost - m.q_gained);
        }
        if lines.len() > 7 {
            return Err(ToolError("internal: too many readout lines for the card".into()));
        }
        for (i, (t, col)) in lines.iter().enumerate() {
            c.text(d, &format!("rd{}", i + 1), t, rd.pt(16.0, rh_px - 72.0 - 26.0 * i as f64), col, "left", start)?;
        }
        data["map"] = json!({"sx": w.sx, "sy": w.sy, "graph": graph_map.clone()});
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
    Ok(Outcome::new(summary).created(created).data(data))
}
