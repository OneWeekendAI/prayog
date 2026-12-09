//! Physics toolset: `phys_entropy`. `process` draws a schematic (gas boxes, a heated block, melting ice, two beakers) next to a T-S
//! graph (the area under the line is the heat Q, the width is dS = Q/T) or, for mixing, a bar chart of the entropy change of each
//! part and the total, with a readout card. `cycle` draws a reversible cycle (Carnot or Otto) in the T-S plane: the enclosed area
//! is the net work, the areas under the top and bottom edges are Qh and Qc. Closed forms in `crate::physics::entropy`.
use super::build::n;
use super::physics::*;
use super::physics_look::{CARD_TITLE_DROP, auto_look, hide_world_scale, is_25d, put_plate_rect};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::entropy as en;
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

const C_Q: &str = "#ff8a65";
const C_S: &str = "#58c4dd";
const C_W: &str = "#81c784";
const C_HOT: &str = "#ff8a65";
const C_COLD: &str = "#58c4dd";
const C_GAS: &str = "#ffd166";

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_entropy", "physics", 2, "Entropy, dS = dQ/T (reversible). Mode `process` (default) with `kind`: `isothermal` (default; ideal gas, `n` mol from volume `v1` to `v2` (litres, either order) at `t` K: dS = n R ln(V2/V1) = Q/T, the same for a reversible free expansion), `heating` (mass `m` kg, specific heat `c` J/(kg K), `t1` to `t2` K: dS = m c ln(T2/T1)), `melting` (`m` kg, latent heat `l` J/kg, melting point `tm` K: dS = m L / Tm) or `mixing` (water masses `m1` at `t1` and `m2` at `t2`, final Tf = (m1 T1 + m2 T2)/(m1 + m2); dS_total = m1 c ln(Tf/T1) + m2 c ln(Tf/T2) > 0, and 0 when T1 = T2). Draws an honest schematic of the process next to a T-S graph (T axis from 0, so the shaded area under the line is the heat Q and the width is dS) or, for mixing, a bar chart of dS of the hot part, the cold part and the total in J/K, plus readouts. Mode `cycle` with `kind` `carnot` (default; `th`, `tc` K, `delta_s` J/K) or `otto` (`n` mol diatomic gas, compression ratio `r`, start temperature `t1`, peak `t3`; from first principles with isochores S = n cv ln T): a reversible cycle on a T-S diagram (T from 0, S relative to the start), the enclosed area shaded as the net work W = Qh - Qc, the areas under the top and bottom edges as Qh and Qc, and eta = W/Qh (Carnot: 1 - Tc/Th). Static picture (hold `hold` seconds). Returns every number and the map from graph values to the scene.", EntropyArgs, r#"{"id":"en","mode":"process"}"#, phys_entropy)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EntropyArgs {
    /// Id prefix (default `en`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `process` (default) or `cycle`.
    pub mode: Option<String>,
    /// process: `isothermal` (default), `heating`, `melting`, `mixing`; cycle: `carnot` (default), `otto`.
    pub kind: Option<String>,
    /// Moles of gas (isothermal default 1, otto default 1).
    pub n: Option<f64>,
    /// Isothermal: initial volume in litres (default 1; positive).
    pub v1: Option<f64>,
    /// Isothermal: final volume in litres (default 2; positive; at most 20 times or 1/20 of v1 to draw).
    pub v2: Option<f64>,
    /// Isothermal: temperature in K (default 300; positive).
    pub t: Option<f64>,
    /// Heating, melting: mass in kg (default 1).
    pub m: Option<f64>,
    /// Specific heat in J/(kg K) (default 4186, water).
    pub c: Option<f64>,
    /// Heating: start T; mixing: T of water 1; otto: T at the start of compression (K; defaults 300, 350, 300).
    pub t1: Option<f64>,
    /// Heating: end T; mixing: T of water 2 (K; defaults 350, 290).
    pub t2: Option<f64>,
    /// Melting: latent heat in J/kg (default 3.34e5, ice).
    pub l: Option<f64>,
    /// Melting: melting point in K (default 273.15).
    pub tm: Option<f64>,
    /// Mixing: mass of water 1 in kg (default 1).
    pub m1: Option<f64>,
    /// Mixing: mass of water 2 in kg (default 1).
    pub m2: Option<f64>,
    /// Carnot: hot reservoir in K (default 500).
    pub th: Option<f64>,
    /// Carnot: cold reservoir in K (default 300; below th).
    pub tc: Option<f64>,
    /// Carnot: entropy width dS of the rectangle in J/K (default 10).
    pub delta_s: Option<f64>,
    /// Otto: compression ratio (default 8; above 1).
    pub r: Option<f64>,
    /// Otto: peak temperature in K (default 1500).
    pub t3: Option<f64>,
    /// Seconds the finished picture stays (default 3).
    pub hold: Option<f64>,
    /// Drawing area `[x_min, y_min, x_max, y_max]` in world metres (default: inset in the world).
    pub rect: Option<[f64; 4]>,
    /// Drawing area `[width, height]` in metres, centred in the world (instead of `rect`).
    pub size: Option<[f64; 2]>,
    /// Look: `2.5d` (default; inherits the world's `style`) or `flat`.
    pub style: Option<String>,
    /// Fade every object this tool created out over 0.45 s at the end (default false).
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline).
    pub start: Option<f64>,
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
fn d1(v: f64) -> String {
    let s = format!("{v:.1}");
    if s == "-0.0" { "0.0".into() } else { s }
}
fn d2(v: f64) -> String {
    let s = format!("{v:.2}");
    if s == "-0.00" { "0.00".into() } else { s }
}
/// Heat in J or kJ.
fn fq(v: f64) -> String {
    if v.abs() >= 1.0e4 { format!("{} kJ", d2(v / 1000.0)) } else { format!("{} J", d1(v)) }
}
fn sgn(v: f64) -> String {
    if v >= 0.0 { format!("+{}", d1(v)) } else { d1(v) }
}
fn fin(v: f64, what: &str) -> Result<f64> {
    if v.is_finite() { Ok(v) } else { Err(ToolError(format!("{what} must be a finite number"))) }
}
fn pos(v: Option<f64>, def: f64, what: &str) -> Result<f64> {
    let v = fin(v.unwrap_or(def), what)?;
    if v > 0.0 { Ok(v) } else { Err(ToolError(format!("{what} must be positive (got {})", trim(v)))) }
}
fn kelvin(v: Option<f64>, def: f64, what: &str) -> Result<f64> {
    let v = fin(v.unwrap_or(def), what)?;
    if v > 0.0 { Ok(v) } else { Err(ToolError(format!("{what} must be a positive temperature in kelvin (got {} K)", trim(v)))) }
}
/// Blend cold blue to hot orange for a temperature between `lo` and `hi`.
fn tcol(t: f64, lo: f64, hi: f64) -> String {
    let f = if hi > lo { ((t - lo) / (hi - lo)).clamp(0.0, 1.0) } else { 0.5 };
    let (a, b) = ([88.0, 196.0, 221.0], [255.0, 138.0, 101.0]);
    let c: Vec<u8> = (0..3).map(|i| (a[i] + (b[i] - a[i]) * f).round() as u8).collect();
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
        Plot { c, x0: 92.0, y0: 88.0, x1: c.w() - 24.0, y1: c.h() - 80.0, xr, yr }
    }
    fn px(&self, x: f64, y: f64) -> (f64, f64) {
        (self.x0 + (x - self.xr[0]) / (self.xr[1] - self.xr[0]) * (self.x1 - self.x0), self.y0 + (y - self.yr[0]) / (self.yr[1] - self.yr[0]) * (self.y1 - self.y0))
    }
    fn at(&self, x: f64, y: f64) -> [String; 2] {
        let (a, b) = self.px(x, y);
        self.c.pt(a, b)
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
    fn text(&mut self, d: &mut Doc, name: &str, text: &str, at: [String; 2], color: &str, align: &str, t: f64) -> Result<()> {
        let v = text_obj(&format!("{}_{name}", self.id), &self.wid.clone(), text, at, 17.0, color, align);
        self.add(d, v, false, t)?;
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    fn seg(&mut self, d: &mut Doc, name: &str, from: [String; 2], to: [String; 2], color: &str, width: f64, arrow: bool, label: &str, t: f64) -> Result<()> {
        let mut v = seg_obj(&format!("{}_{name}", self.id), &self.wid.clone(), from, to, color, width, arrow);
        v["label"] = json!(label);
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
    /// Closed polygon: filled with `fill` (opacity) or just an outline (dashed when `dash`).
    #[allow(clippy::too_many_arguments)]
    fn poly(&mut self, d: &mut Doc, name: &str, label: &str, pts: Vec<[String; 2]>, color: &str, width: f64, fill: Option<f64>, dash: bool, t: f64) -> Result<()> {
        let mut v = json!({"id": format!("{}_{name}", self.id), "label": label, "type": "polygon", "on": self.wid, "closed": true, "color": color, "width": width, "points": pts});
        if let Some(o) = fill {
            v["fill"] = json!(color);
            v["fill_opacity"] = json!(o);
        }
        if dash {
            v["dash"] = json!([8, 6]);
        }
        self.add(d, v, false, t)?;
        Ok(())
    }
    /// An arrow made of a plain line and a filled triangle head (pixels of card `c`).
    #[allow(clippy::too_many_arguments)]
    fn arrow(&mut self, d: &mut Doc, name: &str, c: &Card, a: (f64, f64), b: (f64, f64), color: &str, width: f64, label: &str, t: f64) -> Result<()> {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = (dx * dx + dy * dy).sqrt().max(1e-9);
        let (ux, uy) = (dx / l, dy / l);
        let hl = 6.0 + 2.0 * width;
        let base = (b.0 - ux * hl, b.1 - uy * hl);
        self.seg(d, name, c.pt(a.0, a.1), c.pt(base.0, base.1), color, width, false, label, t)?;
        let hw = hl * 0.5;
        let pts = vec![c.pt(b.0, b.1), c.pt(base.0 - uy * hw, base.1 + ux * hw), c.pt(base.0 + uy * hw, base.1 - ux * hw)];
        self.poly(d, &format!("{name}_head"), label, pts, color, 1.0, Some(1.0), false, t)
    }
    #[allow(clippy::too_many_arguments)]
    fn dot(&mut self, d: &mut Doc, name: &str, label: &str, at: [String; 2], radius: f64, color: &str, t: f64) -> Result<()> {
        self.add(d, json!({"id": format!("{}_{name}", self.id), "label": label, "type": "point", "on": self.wid, "x": at[0], "y": at[1], "radius": radius, "color": color}), true, t)?;
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    fn rect(&mut self, d: &mut Doc, name: &str, label: &str, c: &Card, x0: f64, y0: f64, x1: f64, y1: f64, color: &str, op: f64, edge: &str, t: f64) -> Result<()> {
        let pts = vec![c.pt(x0, y0), c.pt(x1, y0), c.pt(x1, y1), c.pt(x0, y1)];
        let mut v = json!({"id": format!("{}_{name}", self.id), "label": label, "type": "polygon", "on": self.wid, "closed": true, "color": edge, "width": 3, "points": pts});
        if op > 0.0 {
            v["fill"] = json!(color);
            v["fill_opacity"] = json!(op);
        }
        self.add(d, v, false, t)?;
        Ok(())
    }
    /// Axes with ticks and labels for a plot. `x_axis_at_bottom` draws the x axis along the bottom edge.
    #[allow(clippy::too_many_arguments)]
    fn axes(&mut self, d: &mut Doc, p: &Plot, xlabel: &str, ylabel: &str, yunit: &str, x_axis: bool, t: f64) -> Result<()> {
        let c = &p.c;
        self.seg(d, "ax_y", c.pt(p.x0, p.y0), c.pt(p.x0, p.y1), C_MUTED, 2.0, false, "vertical axis", t)?;
        if x_axis {
            self.seg(d, "ax_x", c.pt(p.x0, p.y0), c.pt(p.x1, p.y0), C_MUTED, 2.0, false, "horizontal axis", t)?;
        }
        let sy = nice_step((p.yr[1] - p.yr[0]) / 5.0);
        let mut k = (p.yr[0] / sy - 1e-9).ceil();
        while k * sy <= p.yr[1] * (1.0 + 1e-9) + 1e-12 {
            let v = k * sy;
            let (px, py) = p.px(p.xr[0], v);
            self.seg(d, &format!("yt{}", k as i64 + 1000), c.pt(px - 8.0, py), c.pt(px, py), C_MUTED, 2.0, false, "tick", t)?;
            self.text(d, &format!("yt{}_lbl", k as i64 + 1000), &format!("{} {yunit}", trim(v)), c.pt(px - 14.0, py - 7.0), C_MUTED, "right", t)?;
            k += 1.0;
        }
        if x_axis {
            let sx = nice_step((p.xr[1] - p.xr[0]) / 3.0);
            let mut k = (p.xr[0] / sx - 1e-9).ceil();
            while k * sx <= p.xr[1] * (1.0 + 1e-9) + 1e-12 {
                let v = k * sx;
                let (px, py) = p.px(v, p.yr[0]);
                self.seg(d, &format!("xt{}", k as i64 + 1000), c.pt(px, py), c.pt(px, py - 8.0), C_MUTED, 2.0, false, "tick", t)?;
                self.text(d, &format!("xt{}_lbl", k as i64 + 1000), &format!("{} J/K", trim(v)), c.pt(px, py - 30.0), C_MUTED, "center", t)?;
                k += 1.0;
            }
            self.text(d, "xlab", xlabel, c.pt((p.x0 + p.x1) / 2.0, p.y0 - 62.0), C_TEXT, "center", t)?;
        }
        self.text(d, "ylab", ylabel, c.pt(p.x0 - 40.0, p.y1 + 22.0), C_TEXT, "left", t)?;
        Ok(())
    }
}

fn kind_of_args(a: &EntropyArgs, mode: &str) -> Result<String> {
    let k = a.kind.clone().unwrap_or_else(|| if mode == "cycle" { "carnot".into() } else { "isothermal".into() }).to_lowercase();
    let ok: &[&str] = if mode == "cycle" { &["carnot", "otto"] } else { &["isothermal", "heating", "melting", "mixing"] };
    if ok.contains(&k.as_str()) {
        Ok(k)
    } else {
        Err(ToolError(format!("unknown kind `{k}` for mode `{mode}` (one of: {})", ok.join(", "))))
    }
}

fn phys_entropy(s: &mut Session, a: EntropyArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "en".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let mode = a.mode.clone().unwrap_or_else(|| "process".into()).to_lowercase();
    if mode != "process" && mode != "cycle" {
        return Err(ToolError(format!("unknown mode `{mode}` (`process` or `cycle`)")));
    }
    let kind = kind_of_args(&a, &mode)?;
    let hold = pos(a.hold, 3.0, "hold")?;
    // ---- inputs and closed forms
    let mut data = json!({"mode": mode, "kind": kind});
    // process quantities
    let (mut ds_tot, mut q) = (0.0, 0.0);
    let mut summary;
    let (mut n_, mut v1, mut v2, mut t_, mut m, mut cc, mut t1, mut t2, mut lat, mut tm) = (1.0, 1.0, 2.0, 300.0, 1.0, en::C_WATER, 300.0, 350.0, en::L_ICE, en::T_MELT);
    let (mut m1, mut m2, mut tf, mut ds1, mut ds2) = (1.0, 1.0, 0.0, 0.0, 0.0);
    // cycle quantities
    let (mut th, mut tc, mut dsw) = (500.0, 300.0, 10.0);
    let mut rr = 8.0;
    let (mut qh, mut qc, mut w_net, mut eta) = (0.0, 0.0, 0.0, 0.0);
    let mut otto_t = [0.0; 4];
    if mode == "process" {
        match kind.as_str() {
            "isothermal" => {
                n_ = pos(a.n, 1.0, "n")?;
                v1 = pos(a.v1, 1.0, "v1")?;
                v2 = pos(a.v2, 2.0, "v2")?;
                t_ = kelvin(a.t, 300.0, "t")?;
                let ratio = v2 / v1;
                if !(0.05..=20.0).contains(&ratio) {
                    return Err(ToolError(format!("v2/v1 = {} is too extreme to draw to scale (between 0.05 and 20)", trim(ratio))));
                }
                ds_tot = en::ds_isothermal(n_, v1, v2);
                q = t_ * ds_tot;
                summary = format!("entropy `{id}` isothermal: dS = n R ln(V2/V1) = {} J/K, Q = T dS = {}", d2(ds_tot), fq(q));
            }
            "heating" => {
                m = pos(a.m, 1.0, "m")?;
                cc = pos(a.c, en::C_WATER, "c")?;
                t1 = kelvin(a.t1, 300.0, "t1")?;
                t2 = kelvin(a.t2, 350.0, "t2")?;
                ds_tot = en::ds_heating(m, cc, t1, t2);
                q = en::q_heating(m, cc, t1, t2);
                summary = format!("entropy `{id}` heating: dS = m c ln(T2/T1) = {} J/K, Q = {}", d2(ds_tot), fq(q));
            }
            "melting" => {
                m = pos(a.m, 1.0, "m")?;
                lat = pos(a.l, en::L_ICE, "l")?;
                tm = kelvin(a.tm, en::T_MELT, "tm")?;
                ds_tot = en::ds_melting(m, lat, tm);
                q = m * lat;
                summary = format!("entropy `{id}` melting: dS = m L / Tm = {} J/K, Q = {}", d2(ds_tot), fq(q));
            }
            _ => {
                m1 = pos(a.m1, 1.0, "m1")?;
                m2 = pos(a.m2, 1.0, "m2")?;
                cc = pos(a.c, en::C_WATER, "c")?;
                t1 = kelvin(a.t1, 350.0, "t1")?;
                t2 = kelvin(a.t2, 290.0, "t2")?;
                tf = en::t_final(m1, t1, m2, t2);
                ds1 = en::ds_part(m1, cc, tf, t1);
                ds2 = en::ds_part(m2, cc, tf, t2);
                ds_tot = en::ds_mixing(m1, t1, m2, t2, cc);
                if (t1 - t2).abs() < 1e-12 {
                    ds_tot = 0.0;
                    ds1 = 0.0;
                    ds2 = 0.0;
                }
                q = m1 * cc * (t1 - tf).abs();
                summary = format!("entropy `{id}` mixing: Tf = {} K, dS1 = {} J/K, dS2 = {} J/K, total {} J/K", d2(tf), d2(ds1), d2(ds2), d2(ds_tot));
            }
        }
    } else if kind == "carnot" {
        th = kelvin(a.th, 500.0, "th")?;
        tc = kelvin(a.tc, 300.0, "tc")?;
        if tc >= th {
            return Err(ToolError(format!("tc = {} K must be below th = {} K for a heat engine", trim(tc), trim(th))));
        }
        dsw = pos(a.delta_s, 10.0, "delta_s")?;
        qh = en::carnot_qh(th, dsw);
        qc = en::carnot_qc(tc, dsw);
        w_net = en::carnot_w(th, tc, dsw);
        eta = w_net / qh;
        summary = format!("entropy `{id}` Carnot cycle: W = (Th - Tc) dS = {}, Qh = {}, eta = {}", fq(w_net), fq(qh), d2(eta));
    } else {
        n_ = pos(a.n, 1.0, "n")?;
        rr = pos(a.r, 8.0, "r")?;
        if rr <= 1.0 {
            return Err(ToolError(format!("compression ratio r = {} must be above 1", trim(rr))));
        }
        t1 = kelvin(a.t1, 300.0, "t1")?;
        let t3 = kelvin(a.t3, 1500.0, "t3")?;
        otto_t = en::otto_temps(t1, rr, t3);
        if otto_t[2] <= otto_t[1] {
            return Err(ToolError(format!("t3 = {} K must be above the compressed temperature T2 = {} K", trim(t3), trim(otto_t[1]))));
        }
        qh = en::otto_qh(n_, &otto_t);
        qc = en::otto_qc(n_, &otto_t);
        w_net = qh - qc;
        eta = w_net / qh;
        summary = format!("entropy `{id}` Otto cycle: W = {}, Qh = {}, eta = {} (= 1 - r^(1-gamma))", fq(w_net), fq(qh), d2(eta));
    }
    let _ = &mut summary;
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
        if rh * w.sy < 430.0 || rw * w.sx < 780.0 {
            return Err(ToolError(format!("the drawing area ({} by {} px) is too small for the schematic, graph and readouts (needs at least 780 by 430 px): enlarge `rect` or `size`", (rw * w.sx).round(), (rh * w.sy).round())));
        }
        hide_world_scale(d, &wid);
        let gx = 14.0 / w.sx;
        let gy = 14.0 / w.sy;
        let mk = |r: [f64; 4]| Card { r, sx: w.sx, sy: w.sy };
        let mut c = Ctx { id: id.clone(), wid: wid.clone(), created: vec![] };
        let (sch, rd, gr);
        let mut cards: Vec<(&str, Card)> = vec![];
        if mode == "process" {
            let split = rc[0] + 0.45 * rw;
            let ysplit = rc[1] + 0.44 * rh;
            sch = Some(mk([rc[0], ysplit + gy / 2.0, split - gx / 2.0, rc[3]]));
            rd = mk([rc[0], rc[1], split - gx / 2.0, ysplit - gy / 2.0]);
            gr = mk([split + gx / 2.0, rc[1], rc[2], rc[3]]);
            cards.push(("schematic", sch.unwrap()));
        } else {
            let split = rc[0] + 0.62 * rw;
            sch = None;
            gr = mk([rc[0], rc[1], split - gx / 2.0, rc[3]]);
            rd = mk([split + gx / 2.0, rc[1], rc[2], rc[3]]);
        }
        cards.push(("graph", gr));
        cards.push(("readout", rd));
        for (nm, cd) in &cards {
            let pid = format!("plate_{id}_{nm}");
            if look {
                put_plate_rect(d, &pid, &wid, &w, cd.r, start, &mut c.created)?;
            } else {
                let p = cd.r;
                let q4 = vec![[n(p[0]), n(p[1])], [n(p[2]), n(p[1])], [n(p[2]), n(p[3])], [n(p[0]), n(p[3])]];
                c.add(d, json!({"id": pid, "label": "panel", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 2, "points": q4}), true, start)?;
            }
        }
        let gh = gr.h();
        let mut lines: Vec<(String, String)> = vec![];
        if mode == "process" {
            let sc = sch.unwrap();
            let (sw, sh) = (sc.w(), sc.h());
            let ds_s = format!("{} J/K", d2(ds_tot));
            // ---- schematic
            match kind.as_str() {
                "isothermal" => {
                    c.text(d, "title", "Gas expands at constant T", sc.pt(16.0, sh - CARD_TITLE_DROP), C_TEXT, "left", start)?;
                    let avail = sw - 40.0 - 50.0;
                    let ratio = v2 / v1;
                    let (w1, w2) = (avail / (1.0 + ratio), avail * ratio / (1.0 + ratio));
                    let (yb0, bh) = (0.42 * sh, 0.26 * sh);
                    let (b1, b2) = ((20.0, 20.0 + w1), (20.0 + w1 + 50.0, 20.0 + w1 + 50.0 + w2));
                    for (nm, bx, lab) in [("box1", b1, "gas, volume V1"), ("box2", b2, "gas, volume V2")] {
                        c.rect(d, nm, lab, &sc, bx.0, yb0, bx.1, yb0 + bh, C_GAS, 0.12, C_TEXT, start)?;
                        let (bw, cols, rows) = (bx.1 - bx.0, 4usize, 4usize);
                        for j in 0..rows {
                            for i in 0..cols {
                                let jx = (((i * 7 + j * 13) % 5) as f64 / 5.0 - 0.4) * 0.35;
                                let jy = (((i * 11 + j * 3) % 5) as f64 / 5.0 - 0.4) * 0.35;
                                let (x, y) = (bx.0 + bw * (i as f64 + 0.5 + jx) / cols as f64, yb0 + bh * (j as f64 + 0.5 + jy) / rows as f64);
                                c.dot(d, &format!("{nm}_g{}", j * cols + i), "gas molecule", sc.pt(x, y), 5.0, C_GAS, start)?;
                            }
                        }
                    }
                    c.arrow(d, "expand", &sc, (b1.1 + 8.0, yb0 + bh / 2.0), (b2.0 - 8.0, yb0 + bh / 2.0), C_TEXT, 3.0, "expansion", start)?;
                    c.text(d, "v1_lbl", &format!("V1 = {} L", trim(v1)), sc.pt(b1.0, yb0 + bh + 14.0), C_TEXT, "left", start)?;
                    c.text(d, "v2_lbl", &format!("V2 = {} L", trim(v2)), sc.pt(b2.1, yb0 + bh + 14.0), C_TEXT, "right", start)?;
                    let yr = yb0 - 36.0;
                    c.seg(d, "bath", sc.pt(b1.0, yr), sc.pt(b2.1, yr), C_Q, 8.0, false, "heat bath", start)?;
                    for (nm, bx) in [("q1", b1), ("q2", b2)] {
                        let xm = (bx.0 + bx.1) / 2.0;
                        let (a_, b_) = if q >= 0.0 { (yr + 6.0, yb0 - 3.0) } else { (yb0 - 3.0, yr + 6.0) };
                        c.arrow(d, nm, &sc, (xm, a_), (xm, b_), C_Q, 3.0, "heat flow", start)?;
                    }
                    c.text(d, "bath_lbl", &format!("{} K bath: Q = {}", trim(t_), fq(q)), sc.pt(20.0, yr - 30.0), C_Q, "left", start)?;
                    lines = vec![
                        (format!("n = {} mol, T = {} K", trim(n_), trim(t_)), C_TEXT.into()),
                        (format!("V1 = {} L to V2 = {} L", trim(v1), trim(v2)), C_TEXT.into()),
                        (format!("dS = n R ln(V2/V1) = {ds_s}"), C_S.into()),
                        (format!("Q = T dS = {}", fq(q)), C_Q.into()),
                        ("free expansion: same dS".into(), C_MUTED.into()),
                    ];
                }
                "heating" | "melting" => {
                    let melt = kind == "melting";
                    c.text(d, "title", if melt { "Ice melts at constant T" } else { "A block is heated" }, sc.pt(16.0, sh - CARD_TITLE_DROP), C_TEXT, "left", start)?;
                    let bw = ((sw - 40.0 - 70.0) / 2.0).min(210.0);
                    let (y0, bh) = (0.42 * sh, 0.20 * sh);
                    let (a0, b0) = (20.0, sw - 20.0 - bw);
                    let (lo, hi) = (t1.min(t2), t1.max(t2));
                    if melt {
                        c.rect(d, "blk1", "ice", &sc, a0, y0, a0 + bw, y0 + bh, "#cfe9ff", 0.85, C_TEXT, start)?;
                        c.rect(d, "blk2", "liquid water", &sc, b0, y0, b0 + bw, y0 + bh * 0.8, "#4aa3df", 0.8, C_TEXT, start)?;
                        let wave: Vec<[String; 2]> = (0..=24).map(|i| sc.pt(b0 + bw * i as f64 / 24.0, y0 + bh * 0.8 + 5.0 * (i as f64 * 0.9).sin())).collect();
                        c.line(d, "wave", "water surface", wave, "#9bd4ff", 3.0, false, start)?;
                    } else {
                        c.rect(d, "blk1", "block at T1", &sc, a0, y0, a0 + bw, y0 + bh, &tcol(t1, lo, hi), 0.85, C_TEXT, start)?;
                        c.rect(d, "blk2", "block at T2", &sc, b0, y0, b0 + bw, y0 + bh, &tcol(t2, lo, hi), 0.85, C_TEXT, start)?;
                    }
                    c.arrow(d, "go", &sc, (a0 + bw + 10.0, y0 + bh / 2.0), (b0 - 10.0, y0 + bh / 2.0), C_TEXT, 3.0, "process", start)?;
                    let (l1, l2) = if melt {
                        ("ice".to_string(), "water".to_string())
                    } else {
                        (format!("{} K", trim(t1)), format!("{} K", trim(t2)))
                    };
                    c.text(d, "t1_lbl", &l1, sc.pt(a0 + bw / 2.0, y0 + bh + 14.0), C_TEXT, "center", start)?;
                    c.text(d, "t2_lbl", &l2, sc.pt(b0 + bw / 2.0, y0 + bh + 14.0), C_TEXT, "center", start)?;
                    let xm = a0 + bw / 2.0;
                    for k in 0..3 {
                        let x = xm + (k as f64 - 1.0) * 34.0;
                        let (a_, b_) = if q >= 0.0 { (y0 - 36.0, y0 - 4.0) } else { (y0 - 4.0, y0 - 36.0) };
                        c.arrow(d, &format!("q{k}"), &sc, (x, a_), (x, b_), C_Q, 3.0, "heat flow", start)?;
                    }
                    c.text(d, "q_lbl", &if melt { format!("Q = m L = {}", fq(q)) } else { format!("Q = m c (T2 - T1) = {}", fq(q)) }, sc.pt(20.0, y0 - 54.0), C_Q, "left", start)?;
                    lines = if melt {
                        vec![
                            (format!("m = {} kg, L = {} kJ/kg", trim(m), trim(lat / 1000.0)), C_TEXT.into()),
                            (format!("Tm = {} K, T stays at Tm", trim(tm)), C_TEXT.into()),
                            (format!("dS = m L / Tm = {ds_s}"), C_S.into()),
                            (format!("Q = m L = {}", fq(q)), C_Q.into()),
                        ]
                    } else {
                        vec![
                            (format!("m = {} kg, c = {} J/(kg K)", trim(m), trim(cc)), C_TEXT.into()),
                            (format!("T1 = {} K to T2 = {} K", trim(t1), trim(t2)), C_TEXT.into()),
                            (format!("dS = m c ln(T2/T1) = {ds_s}"), C_S.into()),
                            (format!("Q = m c dT = {}", fq(q)), C_Q.into()),
                            ("dS = dQ/T = m c dT/T".into(), C_MUTED.into()),
                        ]
                    };
                }
                _ => {
                    c.text(d, "title", "Two water masses mix", sc.pt(16.0, sh - CARD_TITLE_DROP), C_TEXT, "left", start)?;
                    let bw = 72.0;
                    let gap = (sw - 32.0 - 3.0 * bw) / 2.0;
                    let (y0, bhg) = (0.40 * sh, 0.38 * sh);
                    let (lo, hi) = (t1.min(t2), t1.max(t2));
                    let per = (bhg - 14.0) / (m1 + m2);
                    let items = [("hot", m1, t1, "water 1".to_string(), format!("{} K", trim(t1))), ("cold", m2, t2, "water 2".to_string(), format!("{} K", trim(t2))), ("mix", m1 + m2, tf, "mixture".to_string(), format!("{} K", trim(tf)))];
                    for (k, (nm, mass, temp, lab, tl)) in items.iter().enumerate() {
                        let x0 = 16.0 + k as f64 * (bw + gap);
                        let beaker = vec![sc.pt(x0, y0 + bhg), sc.pt(x0, y0), sc.pt(x0 + bw, y0), sc.pt(x0 + bw, y0 + bhg)];
                        c.rect(d, &format!("{nm}_water"), lab, &sc, x0, y0, x0 + bw, y0 + per * mass, &tcol(*temp, lo.min(tf), hi.max(tf)), 0.8, "#00000000", start)?;
                        c.line(d, &format!("{nm}_glass"), "beaker", beaker, C_TEXT, 3.0, false, start)?;
                        c.text(d, &format!("{nm}_m"), &format!("{} kg", trim(*mass)), sc.pt(x0 + bw / 2.0, y0 - 26.0), C_TEXT, "center", start)?;
                        c.text(d, &format!("{nm}_t"), tl, sc.pt(x0 + bw / 2.0, y0 - 52.0), if k == 0 { C_HOT } else if k == 1 { C_COLD } else { C_W }, "center", start)?;
                    }
                    let ym = y0 + bhg * 0.45;
                    c.text(d, "plus", "+", sc.pt(16.0 + bw + gap / 2.0, ym - 8.0), C_TEXT, "center", start)?;
                    c.arrow(d, "go", &sc, (16.0 + 2.0 * bw + gap + 8.0, ym), (16.0 + 2.0 * (bw + gap) - 8.0, ym), C_TEXT, 3.0, "mixing", start)?;
                    lines = vec![
                        (format!("hot {} kg: {} K to {} K", trim(m1), trim(t1), trim(tf)), C_HOT.into()),
                        (format!("dS1 = {} J/K", sgn(ds1)), C_HOT.into()),
                        (format!("cold {} kg: {} K to {} K", trim(m2), trim(t2), trim(tf)), C_COLD.into()),
                        (format!("dS2 = {} J/K", sgn(ds2)), C_COLD.into()),
                        (format!("total dS = {} J/K", sgn(ds_tot)), C_W.into()),
                        ("positive; 0 only if T1 = T2".into(), C_MUTED.into()),
                    ];
                }
            }
            // ---- graph
            let ytitle = gh - CARD_TITLE_DROP;
            if kind == "mixing" {
                c.text(d, "g_title", "Entropy change of each part (J/K)", gr.pt(16.0, ytitle), C_TEXT, "left", start)?;
                let vals = [ds1, ds2, ds_tot];
                let top = vals.iter().cloned().fold(0.0, f64::max);
                let bot = vals.iter().cloned().fold(0.0, f64::min);
                let span = (top - bot).max(1.0);
                let yr = [if bot < 0.0 { bot - 0.18 * span } else { 0.0 }, top + 0.18 * span];
                let mut p = Plot::new(gr, [0.0, 3.0], yr);
                p.x0 = 120.0;
                c.axes(d, &p, "", "dS (J/K)", "J/K", false, start)?;
                let z = p.px(0.0, 0.0).1;
                c.seg(d, "zero", gr.pt(p.x0, z), gr.pt(p.x1, z), C_MUTED, 2.0, false, "zero line", start)?;
                let names = ["hot", "cold", "total"];
                let cols = [C_HOT, C_COLD, C_W];
                for k in 0..3 {
                    let (xa, _) = p.px(k as f64 + 0.2, 0.0);
                    let (xb, _) = p.px(k as f64 + 0.8, 0.0);
                    let (_, yv) = p.px(0.0, vals[k]);
                    c.rect(d, &format!("bar{k}"), names[k], &gr, xa, z.min(yv), xb, z.max(yv), cols[k], 0.75, cols[k], start)?;
                    let up = vals[k] >= 0.0;
                    c.text(d, &format!("bar{k}_val"), &format!("{} J/K", { let r = vals[k].round(); if r >= 0.0 { format!("+{r:.0}") } else { format!("{r:.0}") } }), gr.pt((xa + xb) / 2.0, if up { yv + 10.0 } else { yv - 30.0 }), cols[k], "center", start)?;
                    c.text(d, &format!("bar{k}_name"), names[k], gr.pt((xa + xb) / 2.0, p.y0 - 30.0), cols[k], "center", start)?;
                }
                c.text(d, "g_note", "dS = m c ln(Tf/T) per part", gr.pt(p.x0, p.y0 - 62.0), C_MUTED, "left", start)?;
                graph_map = json!({"x0": gr.r[0] + p.x0 / w.sx, "x1": gr.r[0] + p.x1 / w.sx, "y0": gr.r[1] + p.y0 / w.sy, "y1": gr.r[1] + p.y1 / w.sy, "y_min": yr[0], "y_max": yr[1], "bars": ["hot", "cold", "total"], "sx": w.sx, "sy": w.sy});
            } else {
                c.text(d, "g_title", "T-S diagram: area under the line is Q", gr.pt(16.0, ytitle), C_TEXT, "left", start)?;
                let tmax_v = if kind == "isothermal" { t_ } else if kind == "melting" { tm } else { t1.max(t2) };
                let span = if ds_tot.abs() < 1e-9 { 1.0 } else { ds_tot.abs() };
                let xr = if ds_tot >= 0.0 { [0.0, 1.3 * span] } else { [-1.3 * span, 0.0] };
                let tt = {
                    let raw = tmax_v * 1.25;
                    let st = nice_step(raw / 5.0);
                    (raw / st).ceil() * st
                };
                let p = Plot::new(gr, xr, [0.0, tt]);
                c.axes(d, &p, "S - S_start (J/K)", "T (K)", "K", true, start)?;
                let curve: Vec<(f64, f64)> = if kind == "heating" {
                    (0..=80).map(|i| {
                        let tv = t1 + (t2 - t1) * i as f64 / 80.0;
                        (en::s_isochore(m * cc / en::cv_molar(), tv, t1), tv)
                    }).collect()
                } else {
                    vec![(0.0, if kind == "isothermal" { t_ } else { tm }), (ds_tot, if kind == "isothermal" { t_ } else { tm })]
                };
                let mut poly: Vec<[String; 2]> = curve.iter().map(|&(sv, tv)| p.at(sv, tv)).collect();
                poly.push(p.at(curve.last().unwrap().0, 0.0));
                poly.push(p.at(0.0, 0.0));
                c.poly(d, "area", "area under the line (heat Q)", poly, C_Q, 1.0, Some(0.35), false, start)?;
                c.line(d, "curve", "T-S path", curve.iter().map(|&(sv, tv)| p.at(sv, tv)).collect(), C_S, 4.0, false, start)?;
                let (ea, eb) = (curve[0], *curve.last().unwrap());
                c.dot(d, "p_start", "start state", p.at(ea.0, ea.1), 6.0, C_TEXT, start)?;
                c.dot(d, "p_end", "end state", p.at(eb.0, eb.1), 6.0, C_TEXT, start)?;
                // dS bracket just above the path, Q label inside the area
                let yb = ea.1.max(eb.1);
                let (bx0, byy) = p.px(0.0, yb);
                let (bx1, _) = p.px(ds_tot, yb);
                let yy = byy + 26.0;
                c.seg(d, "ds_br", gr.pt(bx0, yy), gr.pt(bx1, yy), C_S, 3.0, false, "entropy change", start)?;
                for (nm, x) in [("ds_e0", bx0), ("ds_e1", bx1)] {
                    c.seg(d, nm, gr.pt(x, yy - 7.0), gr.pt(x, yy + 7.0), C_S, 3.0, false, "end of the bracket", start)?;
                }
                c.text(d, "ds_lbl", &format!("dS = {ds_s}"), gr.pt((bx0 + bx1) / 2.0, yy + 12.0), C_S, "center", start)?;
                let (qx, qy) = p.px(ds_tot / 2.0, yb * 0.45);
                c.text(d, "q_area", &format!("area = Q = {}", fq(q)), gr.pt(qx, qy), C_TEXT, "center", start)?;
                graph_map = json!({"x0": gr.r[0] + p.x0 / w.sx, "x1": gr.r[0] + p.x1 / w.sx, "y0": gr.r[1] + p.y0 / w.sy, "y1": gr.r[1] + p.y1 / w.sy,
                    "s_min": xr[0], "s_max": xr[1], "t_min": 0.0, "t_max": tt, "sx": w.sx, "sy": w.sy});
            }
        } else {
            // ---- cycle graph
            let kn = if kind == "carnot" { "Carnot" } else { "Otto" };
            c.text(d, "g_title", &format!("{kn} cycle on a T-S diagram"), gr.pt(16.0, gh - CARD_TITLE_DROP), C_TEXT, "left", start)?;
            let (corners, path) = if kind == "carnot" {
                let corners = vec![(0.0, tc), (0.0, th), (dsw, th), (dsw, tc)];
                (corners.clone(), corners)
            } else {
                let tt = otto_t;
                let s3 = en::s_isochore(n_, tt[2], tt[1]);
                let corners = vec![(0.0, tt[0]), (0.0, tt[1]), (s3, tt[2]), (s3, tt[3])];
                let mut pth = vec![(0.0, tt[0]), (0.0, tt[1])];
                for i in 1..=60 {
                    let tv = tt[1] + (tt[2] - tt[1]) * i as f64 / 60.0;
                    pth.push((en::s_isochore(n_, tv, tt[1]), tv));
                }
                pth.push((s3, tt[3]));
                for i in 1..60 {
                    let tv = tt[3] + (tt[0] - tt[3]) * i as f64 / 60.0;
                    pth.push((en::s_isochore(n_, tv, tt[0]), tv));
                }
                (corners, pth)
            };
            let smax = corners.iter().map(|p| p.0).fold(0.0, f64::max);
            let tmax = corners.iter().map(|p| p.1).fold(0.0, f64::max);
            let tt = {
                let raw = tmax * 1.2;
                let st = nice_step(raw / 5.0);
                (raw / st).ceil() * st
            };
            let p = Plot::new(gr, [0.0, smax * 1.25], [0.0, tt]);
            c.axes(d, &p, "S - S_start (J/K)", "T (K)", "K", true, start)?;
            // area under the bottom edge (Qc) and the enclosed area (W)
            let ps = |v: &[(f64, f64)]| -> Vec<[String; 2]> { v.iter().map(|q| p.at(q.0, q.1)).collect() };
            let (under_bottom, under_top): (Vec<[String; 2]>, Vec<[String; 2]>) = if kind == "carnot" {
                (ps(&[(0.0, tc), (dsw, tc), (dsw, 0.0), (0.0, 0.0)]), ps(&[(0.0, th), (dsw, th), (dsw, 0.0), (0.0, 0.0)]))
            } else {
                let s3 = corners[2].0;
                let mut ub = vec![(s3, 0.0)];
                ub.extend_from_slice(&path[62..]);
                ub.extend_from_slice(&[path[0], (0.0, 0.0)]);
                let mut ut = vec![(0.0, 0.0)];
                ut.extend_from_slice(&path[1..=61]);
                ut.push((s3, 0.0));
                (ps(&ub), ps(&ut))
            };
            c.poly(d, "qc_area", "area under the bottom edge (Qc)", under_bottom, C_COLD, 1.0, Some(0.30), false, start)?;
            c.poly(d, "w", "enclosed area (net work W)", path.iter().map(|&(sv, tv)| p.at(sv, tv)).collect(), C_W, 1.0, Some(0.55), false, start)?;
            c.poly(d, "qh_area", "area under the top edge (Qh)", under_top, C_Q, 2.0, None, true, start)?;
            c.poly(d, "cycle", "reversible cycle", path.iter().map(|&(sv, tv)| p.at(sv, tv)).collect(), C_TEXT, 4.0, None, false, start)?;
            // direction arrows at the leg midpoints (clockwise: heat engine)
            for k in 0..4 {
                let (pa, pb) = (corners[k], corners[(k + 1) % 4]);
                let mid = ((pa.0 + pb.0) / 2.0, (pa.1 + pb.1) / 2.0);
                if kind == "carnot" {
                    let (ma, mb) = (p.px(mid.0, mid.1), p.px(pb.0, pb.1));
                    let (dx, dy) = (mb.0 - ma.0, mb.1 - ma.1);
                    let l = (dx * dx + dy * dy).sqrt().max(1.0);
                    c.arrow(d, &format!("dir{k}"), &gr, (ma.0 - dx / l * 14.0, ma.1 - dy / l * 14.0), (ma.0 + dx / l * 14.0, ma.1 + dy / l * 14.0), C_TEXT, 4.0, "direction of the cycle", start)?;
                }
            }
            for (k, &(sv, tv)) in corners.iter().enumerate() {
                let (px, py) = p.px(sv, tv);
                c.dot(d, &format!("c{}", k + 1), &format!("state {}", ["A", "B", "C", "D"][k]), gr.pt(px, py), 6.0, C_TEXT, start)?;
                let (ox, oy) = if kind == "otto" && k == 0 { (16.0, -26.0) } else { [(16.0, 12.0), (16.0, -26.0), (-16.0, -26.0), (-16.0, 12.0)][k] };
                c.text(d, &format!("c{}_lbl", k + 1), ["A", "B", "C", "D"][k], gr.pt(px + ox, py + oy), C_TEXT, "center", start)?;
            }
            // labels at their areas
            let (cs, ct) = (corners.iter().map(|q| q.0).sum::<f64>() / 4.0, corners.iter().map(|q| q.1).sum::<f64>() / 4.0);
            let (wx, wy) = p.px(cs, ct);
            c.text(d, "w_lbl", &format!("W = {}", fq(w_net)), gr.pt(wx, wy + 6.0), C_TEXT, "center", start)?;
            c.text(d, "w_sub", "enclosed area", gr.pt(wx, wy - 22.0), C_TEXT, "center", start)?;
            let low = if kind == "carnot" { tc } else { otto_t[0] };
            let (qcx, qcy) = p.px(smax / 2.0, low * 0.5);
            c.text(d, "qc_lbl", &format!("Qc = {}", fq(qc)), gr.pt(qcx, qcy - 8.0), C_COLD, "center", start)?;
            let top_t = if kind == "carnot" { th } else { otto_t[2] };
            let (qhx, qhy) = p.px(smax / 2.0, top_t);
            if kind == "carnot" {
                c.text(d, "qh_lbl", &format!("Qh = {}", fq(qh)), gr.pt(qhx, qhy + 14.0), C_Q, "center", start)?;
            } else {
                c.text(d, "qh_lbl", &format!("Qh = {}", fq(qh)), gr.pt(p.x0 + 10.0, qhy + 10.0), C_Q, "left", start)?;
            }
            let legs: Vec<String> = if kind == "carnot" {
                vec!["A-B S const (isentrope)".into(), "B-C T = Th: Qh in".into(), "C-D S const (isentrope)".into(), "D-A T = Tc: Qc out".into()]
            } else {
                vec!["A-B compression, S const".into(), "B-C heat in, V const".into(), "C-D expansion, S const".into(), "D-A heat out, V const".into()]
            };
            lines = legs.into_iter().map(|l| (l, C_MUTED.to_string())).collect();
            if kind == "carnot" {
                lines.push((format!("Th = {} K, Tc = {} K", trim(th), trim(tc)), C_TEXT.into()));
                lines.push((format!("dS = {} J/K", trim(dsw)), C_S.into()));
            } else {
                let tt4 = otto_t;
                for (k, nm) in ["A", "B", "C", "D"].iter().enumerate() {
                    lines.push((format!("T_{nm} = {} K", d1(tt4[k])), C_S.into()));
                }
            }
            lines.push((format!("Qh = {} (dashed)", fq(qh)), C_Q.into()));
            lines.push((format!("Qc = {}", fq(qc)), C_COLD.into()));
            lines.push((format!("W = Qh - Qc = {}", fq(w_net)), C_W.into()));
            lines.push((format!("eta = W/Qh = {} %", d1(eta * 100.0)), C_TEXT.into()));
            lines.push((if kind == "carnot" { "Carnot: eta = (Th - Tc)/Th".to_string() } else { format!("Otto: r = {} (ratio)", trim(rr)) }, C_MUTED.into()));
            graph_map = json!({"x0": gr.r[0] + p.x0 / w.sx, "x1": gr.r[0] + p.x1 / w.sx, "y0": gr.r[1] + p.y0 / w.sy, "y1": gr.r[1] + p.y1 / w.sy,
                "s_min": 0.0, "s_max": smax * 1.25, "t_min": 0.0, "t_max": tt, "sx": w.sx, "sy": w.sy});
        }
        // ---- readouts
        let rh_px = rd.h();
        let nl = lines.len() as f64;
        let titled = rh_px >= 82.0 + 26.0 * (nl - 1.0);
        let top = if titled { rh_px - 64.0 } else { rh_px - CARD_TITLE_DROP };
        if titled {
            c.text(d, "rd_title", "Readouts", rd.pt(16.0, rh_px - CARD_TITLE_DROP), C_MUTED, "left", start)?;
        }
        let step = if nl > 1.0 { ((top - 14.0) / (nl - 1.0)).min(26.0) } else { 26.0 };
        for (i, (t, col)) in lines.iter().enumerate() {
            c.text(d, &format!("rd{}", i + 1), t, rd.pt(16.0, top - step * i as f64), col, "left", start)?;
        }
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
    data["map"] = graph_map;
    if mode == "process" {
        data["ds"] = json!(ds_tot);
        data["q"] = json!(q);
        match kind.as_str() {
            "isothermal" => {
                data["n"] = json!(n_);
                data["v1"] = json!(v1);
                data["v2"] = json!(v2);
                data["t"] = json!(t_);
            }
            "heating" => {
                data["m"] = json!(m);
                data["c"] = json!(cc);
                data["t1"] = json!(t1);
                data["t2"] = json!(t2);
            }
            "melting" => {
                data["m"] = json!(m);
                data["l"] = json!(lat);
                data["tm"] = json!(tm);
            }
            _ => {
                data["m1"] = json!(m1);
                data["m2"] = json!(m2);
                data["t1"] = json!(t1);
                data["t2"] = json!(t2);
                data["t_final"] = json!(tf);
                data["ds_parts"] = json!({"hot": ds1, "cold": ds2});
                data["ds_hot"] = json!(ds1);
                data["ds_cold"] = json!(ds2);
                data["ds_total"] = json!(ds_tot);
            }
        }
    } else {
        data["qh"] = json!(qh);
        data["qc"] = json!(qc);
        data["w"] = json!(w_net);
        data["eta"] = json!(eta);
        if kind == "carnot" {
            if let Some(o) = data.as_object_mut() {
                o.insert("th".into(), json!(th));
                o.insert("tc".into(), json!(tc));
                o.insert("delta_s".into(), json!(dsw));
                o.insert("eta_carnot".into(), json!(en::carnot_eta(th, tc)));
            }
        } else {
            data["temps"] = json!(otto_t);
            data["r"] = json!(rr);
            data["n"] = json!(n_);
            data["eta_otto"] = json!(en::otto_eta(rr));
        }
    }
    Ok(Outcome::new(summary).created(created).data(data))
}
