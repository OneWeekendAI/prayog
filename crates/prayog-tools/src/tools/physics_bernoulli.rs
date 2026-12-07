//! Physics toolset, part 18: `phys_bernoulli`, three fluid pictures with closed forms in `crate::physics::bernoulli`.
//! `venturi`: a pipe with a narrow throat, two manometer columns whose drawn height difference is `dP / (rho g)`, streamline arrows
//! scaled to speed. `torricelli`: a tank with a side hole, efflux `sqrt(2 g d)`, the jet drawn as its projectile parabola.
//! `stokes`: a sphere sinking in a viscous fluid, force arrows (weight, buoyancy, drag) and a v-t graph approaching `v_t`.
use super::build::n;
use super::physics::*;
use super::physics_look::{CARD_TITLE_DROP, auto_look, hide_world_scale, is_25d, put_plate_rect};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::bernoulli as bn;
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};
use std::f64::consts::PI;

const C_WATER: &str = "#58c4dd";
const C_WALL: &str = "#b8bfca";
const C_W: &str = "#ff8a65";
const C_B: &str = "#81c784";
const C_D: &str = "#ba68c8";
const C_V: &str = "#ffd166";

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_bernoulli", "physics", 2, "Fluid dynamics in three modes (`mode`). `venturi`: a horizontal pipe with a narrow throat; give inlet/throat radii `r1`, `r2` (m) or areas `a1`, `a2` (m^2) and the flow rate `flow_rate` (m^3/s) or inlet speed `v1` (m/s, default 2). Continuity A1 v1 = A2 v2 and Bernoulli P1 + rho v1^2/2 = P2 + rho v2^2/2 give dP = P1 - P2; two manometer columns are drawn whose height difference is exactly dP/(rho g); arrows scale with speed. Readouts v1, v2, dP, height difference. `torricelli`: a tank filled to `water_height` H with a side hole at `hole_height` y above the floor (depth d = H - y); efflux speed v = sqrt(2 g d); the jet is the projectile parabola with range x = 2 sqrt(d y) (measured from the tank wall to where it lands on the floor); the best hole is at mid-height (range H), shown dashed. `stokes`: a sphere of radius `radius` and density `rho_s` sinking in a fluid (`rho_f`, viscosity `eta`) in a tall column; drag 6 pi eta r v, terminal speed v_t = 2 r^2 (rho_s - rho_f) g / (9 eta), v(t) = v_t (1 - exp(-t/tau)), tau = m/(6 pi eta r) with m = rho_s V (added mass ignored); force arrows (weight, buoyancy, drag) and a v-t graph with dashed v_t. A sphere not denser than the fluid is refused (it would rise). Reynolds number is reported (Stokes needs Re well below 1). Everything is ideal (steady, no friction in venturi/torricelli). Returns the closed-form numbers and the map to the scene.", BernoulliArgs, r#"{"id":"bn","mode":"venturi"}"#, phys_bernoulli)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BernoulliArgs {
    /// Id prefix (default `bn`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `venturi` (default), `torricelli` or `stokes`.
    pub mode: Option<String>,
    /// Gravity in m/s^2 (default: the world's `g`).
    pub g: Option<f64>,
    /// venturi: inlet pipe radius in m (default 0.05).
    pub r1: Option<f64>,
    /// venturi: throat radius in m (default 0.025; narrower than the inlet, at least a tenth of it).
    pub r2: Option<f64>,
    /// venturi: inlet area in m^2 (instead of `r1`).
    pub a1: Option<f64>,
    /// venturi: throat area in m^2 (instead of `r2`).
    pub a2: Option<f64>,
    /// venturi: volume flow rate Q in m^3/s (instead of `v1`).
    pub flow_rate: Option<f64>,
    /// venturi: inlet speed in m/s (default 2).
    pub v1: Option<f64>,
    /// venturi: liquid density in kg/m^3 (default 1000).
    pub rho: Option<f64>,
    /// venturi: gauge pressure at the inlet in Pa (default 1.4 dP, so the throat column stands at 0.4 dP/(rho g); must keep the throat pressure at or above atmospheric).
    pub inlet_gauge_pressure: Option<f64>,
    /// torricelli: water height H above the floor in m (default 1).
    pub water_height: Option<f64>,
    /// torricelli: height y of the hole above the floor in m (default 0.3 H; between 0 and H).
    pub hole_height: Option<f64>,
    /// stokes: sphere radius in m (default 0.005).
    pub radius: Option<f64>,
    /// stokes: sphere density in kg/m^3 (default 2500).
    pub rho_s: Option<f64>,
    /// stokes: fluid density in kg/m^3 (default 1260, glycerol).
    pub rho_f: Option<f64>,
    /// stokes: dynamic viscosity in Pa s (default 1.4, glycerol).
    pub eta: Option<f64>,
    /// stokes: time window in s (default 5 tau).
    pub duration: Option<f64>,
    /// stokes: animate the fall (default true; `false` shows the finished picture).
    pub animate: Option<bool>,
    /// stokes: seconds the animation takes on screen (default 8; a slow motion of the real fall).
    pub sweep_time: Option<f64>,
    /// Drawing area `[x_min, y_min, x_max, y_max]` in world metres (default: inset in the world).
    pub rect: Option<[f64; 4]>,
    /// Drawing area `[width, height]` in metres, centred in the world (instead of `rect`).
    pub size: Option<[f64; 2]>,
    /// Look: `2.5d` (default; inherits the world's `style`) or `flat`.
    pub style: Option<String>,
    /// Fade every object this tool created out over 0.45 s, ending when the scene ends (default false).
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline); the stokes motion starts 0.8 s later.
    pub start: Option<f64>,
}

/// A number with `k` significant digits, trailing zeros trimmed.
fn sig(v: f64, k: i32) -> String {
    if v == 0.0 || !v.is_finite() {
        return "0".into();
    }
    let dec = (k - 1 - v.abs().log10().floor() as i32).max(0) as usize;
    let s = format!("{v:.dec$}");
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
    if s == "-0" { "0".into() } else { s }
}
/// SI prefix factor and symbol that suit the size `v`.
fn prefix(v: f64) -> (f64, &'static str) {
    let a = v.abs();
    for (f, p) in [(1e6, "M"), (1e3, "k"), (1.0, ""), (1e-3, "m"), (1e-6, "µ")] {
        if a >= f * 0.9999 {
            return (f, p);
        }
    }
    (1e-9, "n")
}
/// `v` with a fitting SI prefix and 3 significant digits.
fn eng(v: f64, unit: &str) -> String {
    let (f, p) = prefix(v);
    format!("{} {p}{unit}", sig(v / f, 3))
}
fn fin(v: f64, what: &str) -> Result<f64> {
    if v.is_finite() {
        Ok(v)
    } else {
        Err(ToolError(format!("{what} must be a finite number")))
    }
}
fn pos(v: Option<f64>, default: f64, what: &str) -> Result<f64> {
    let v = fin(v.unwrap_or(default), what)?;
    check_pos(v, what)?;
    Ok(v)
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
    fn pe(&self, x: &str, y: &str) -> [String; 2] {
        [format!("({})+({x})/{}", n(self.r[0]), n(self.sx)), format!("({})+({y})/{}", n(self.r[1]), n(self.sy))]
    }
    fn wx(&self, x: f64) -> f64 {
        self.r[0] + x / self.sx
    }
    fn wy(&self, y: f64) -> f64 {
        self.r[1] + y / self.sy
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
    fn text(&mut self, d: &mut Doc, name: &str, text: &str, at: [String; 2], color: &str, align: &str, t: f64) -> Result<String> {
        let mut v = text_obj(&format!("{}_{name}", self.id), &self.wid.clone(), text, at, 17.0, color, align);
        if ["rtick", "xt", "yt"].iter().any(|p| name.starts_with(p)) && name.ends_with("_lbl") && name != "xt_title" {
            v["label"] = json!("tick label");
        }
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
    /// A double-headed dimension arrow.
    #[allow(clippy::too_many_arguments)]
    fn dim(&mut self, d: &mut Doc, name: &str, from: [String; 2], to: [String; 2], color: &str, label: &str, t: f64) -> Result<String> {
        let mut v = seg_obj(&format!("{}_{name}", self.id), &self.wid.clone(), from, to, color, 3.0, true);
        v["arrow"] = json!("both");
        v["label"] = json!(label);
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
    #[allow(clippy::too_many_arguments)]
    fn poly(&mut self, d: &mut Doc, name: &str, label: &str, pts: Vec<[String; 2]>, color: &str, opacity: f64, t: f64) -> Result<String> {
        let v = json!({"id": format!("{}_{name}", self.id), "label": label, "type": "polygon", "on": self.wid, "closed": true, "color": color, "width": 0, "fill": color, "fill_opacity": opacity, "points": pts});
        self.add(d, v, true, t)
    }
    #[allow(clippy::too_many_arguments)]
    fn dot(&mut self, d: &mut Doc, name: &str, label: &str, x: String, y: String, radius: f64, color: &str, t: f64) -> Result<String> {
        self.add(d, json!({"id": format!("{}_{name}", self.id), "label": label, "type": "point", "on": self.wid, "x": x, "y": y, "radius": radius, "color": color}), true, t)
    }
}

fn phys_bernoulli(s: &mut Session, a: BernoulliArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "bn".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let mode = a.mode.clone().unwrap_or_else(|| "venturi".into());
    if !["venturi", "torricelli", "stokes"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}`: use venturi, torricelli or stokes")));
    }
    let mut data = json!({});
    let mut created: Vec<String> = vec![];
    let mut summary = String::new();
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let look = is_25d(&w, &a.style)?;
        let g = fin(gval(d, a.g), "g")?;
        check_pos(g, "g")?;
        let (xw, yh) = (w.x[1] - w.x[0], w.y[1] - w.y[0]);
        let start = default_start(d, a.start);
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
            return Err(ToolError(format!("the drawing area ({} by {} px) is too small for the picture and the readouts (needs at least 700 by 400 px): enlarge `rect` or `size`", (rw * w.sx).round(), (rh * w.sy).round())));
        }
        // ---- physics first (errors before anything is drawn)
        let mut ph = Phys::default();
        match mode.as_str() {
            "venturi" => ph.venturi(&a, g)?,
            "torricelli" => ph.torricelli(&a, g)?,
            _ => ph.stokes(&a, g)?,
        }
        hide_world_scale(d, &wid);
        let gx = 14.0 / w.sx;
        let mk = |r: [f64; 4]| Card { r, sx: w.sx, sy: w.sy };
        let split = rc[0] + 0.62 * rw;
        let fg = mk([rc[0], rc[1], split - gx / 2.0, rc[3]]);
        let rd = mk([split + gx / 2.0, rc[1], rc[2], rc[3]]);
        let mut c = Ctx { id: id.clone(), wid: wid.clone(), created: vec![] };
        for (nm, cd) in [("figure", fg), ("readout", rd)] {
            let pid = format!("plate_{id}_{nm}");
            if look {
                put_plate_rect(d, &pid, &wid, &w, cd.r, start, &mut c.created)?;
            } else {
                let p = cd.r;
                let q = vec![[n(p[0]), n(p[1])], [n(p[2]), n(p[1])], [n(p[2]), n(p[3])], [n(p[0]), n(p[3])]];
                c.add(d, json!({"id": pid, "label": "panel", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 2, "points": q}), true, start)?;
            }
        }
        let mut map = json!({"sx": w.sx, "sy": w.sy});
        let mut end = start + 0.8;
        let mut extra = json!({});
        let lines: Vec<(String, &str)> = match mode.as_str() {
            "venturi" => draw_venturi(d, &mut c, &fg, &ph, start, &mut map, &mut extra)?,
            "torricelli" => draw_torricelli(d, &mut c, &fg, &ph, start, &mut map, &mut extra)?,
            _ => draw_stokes(d, &mut c, &fg, &ph, &a, start, &mut map, &mut extra, &mut end, &rd)?,
        };
        // readout card
        let rh_px = rd.h();
        c.text(d, "rd_title", "Readouts", rd.pt(16.0, rh_px - CARD_TITLE_DROP), C_MUTED, "left", start)?;
        for (i, (t, col)) in lines.iter().enumerate() {
            c.text(d, &format!("rd{}", i + 1), t, rd.pt(16.0, rh_px - 64.0 - 28.0 * i as f64), col, "left", start)?;
        }
        data = ph.data();
        data["mode"] = json!(mode);
        data["map"] = map;
        for (k, v) in extra.as_object().cloned().unwrap_or_default() {
            data[&k] = v;
        }
        data["start"] = json!(start);
        data["motion_end"] = json!(r3(end));
        data["end"] = json!(r3(end));
        if look {
            auto_look(d, &c.created, &[]);
        }
        created = c.created.clone();
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, end);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        summary = ph.summary(&id);
        Ok(())
    })?;
    Ok(Outcome::new(summary).created(created).data(data))
}

#[derive(Default)]
struct Phys {
    mode: String,
    g: f64,
    // venturi
    r1: f64,
    r2: f64,
    a1: f64,
    a2: f64,
    v1: f64,
    v2: f64,
    q: f64,
    rho: f64,
    dp: f64,
    dh: f64,
    p1: f64,
    // torricelli
    h: f64,
    y: f64,
    dep: f64,
    vj: f64,
    range: f64,
    // stokes
    rad: f64,
    rho_s: f64,
    rho_f: f64,
    eta: f64,
    mass: f64,
    vt: f64,
    tau: f64,
    win: f64,
    re: f64,
}
impl Phys {
    fn venturi(&mut self, a: &BernoulliArgs, g: f64) -> Result<()> {
        self.mode = "venturi".into();
        self.g = g;
        self.rho = pos(a.rho, 1000.0, "rho")?;
        let a1 = match (a.r1, a.a1) {
            (Some(_), Some(_)) => return Err(ToolError("give the inlet as `r1` or `a1`, not both".into())),
            (_, Some(x)) => pos(Some(x), 0.0, "a1")?,
            (r, None) => bn::area(pos(r, 0.05, "r1")?),
        };
        let a2 = match (a.r2, a.a2) {
            (Some(_), Some(_)) => return Err(ToolError("give the throat as `r2` or `a2`, not both".into())),
            (_, Some(x)) => pos(Some(x), 0.0, "a2")?,
            (None, None) => a1 / 4.0,
            (r, None) => bn::area(pos(r, 0.0, "r2")?),
        };
        if a2 >= a1 {
            return Err(ToolError(format!("the throat must be narrower than the inlet: A2 = {} cm^2 is not below A1 = {} cm^2", sig(a2 * 1e4, 3), sig(a1 * 1e4, 3))));
        }
        if (a2 / a1).sqrt() < 0.1 {
            return Err(ToolError("the throat radius must be at least a tenth of the inlet radius (A2/A1 >= 0.01) to be drawn".into()));
        }
        self.v1 = match (a.flow_rate, a.v1) {
            (Some(_), Some(_)) => return Err(ToolError("give the flow as `flow_rate` or `v1`, not both".into())),
            (Some(q), None) => pos(Some(q), 0.0, "flow_rate")? / a1,
            (None, v) => pos(v, 2.0, "v1")?,
        };
        if a1 / a2 > 10.0 {
            return Err(ToolError(format!("the throat speeds the flow up {} times: above 10 the speed arrows cannot be drawn to scale; use a wider throat (A1/A2 at most 10)", sig(a1 / a2, 3))));
        }
        (self.a1, self.a2, self.r1, self.r2) = (a1, a2, (a1 / PI).sqrt(), (a2 / PI).sqrt());
        self.v2 = bn::continuity_v2(self.v1, a1, a2);
        self.q = a1 * self.v1;
        self.dp = bn::pressure_drop(self.rho, self.v1, self.v2);
        self.dh = bn::column_height(self.dp, self.rho, g);
        self.p1 = fin(a.inlet_gauge_pressure.unwrap_or(1.4 * self.dp), "inlet_gauge_pressure")?;
        if self.p1 - self.dp < 0.0 {
            return Err(ToolError(format!("the throat pressure would be below atmospheric (gauge {} Pa): raise `inlet_gauge_pressure` to at least dP = {} Pa", sig(self.p1 - self.dp, 3), sig(self.dp, 4))));
        }
        Ok(())
    }
    fn torricelli(&mut self, a: &BernoulliArgs, g: f64) -> Result<()> {
        self.mode = "torricelli".into();
        self.g = g;
        self.h = pos(a.water_height, 1.0, "water_height")?;
        self.y = fin(a.hole_height.unwrap_or(0.3 * self.h), "hole_height")?;
        if self.y <= 0.0 || self.y >= self.h {
            return Err(ToolError(format!("hole_height {} m must lie between the floor (0) and the water surface (water_height = {} m)", sig(self.y, 3), sig(self.h, 3))));
        }
        self.dep = self.h - self.y;
        self.vj = bn::efflux_speed(g, self.dep);
        self.range = bn::jet_range(self.dep, self.y);
        Ok(())
    }
    fn stokes(&mut self, a: &BernoulliArgs, g: f64) -> Result<()> {
        self.mode = "stokes".into();
        self.g = g;
        self.rad = pos(a.radius, 0.005, "radius")?;
        self.rho_s = pos(a.rho_s, 2500.0, "rho_s")?;
        self.rho_f = pos(a.rho_f, 1260.0, "rho_f")?;
        self.eta = pos(a.eta, 1.4, "eta")?;
        if self.rho_s <= self.rho_f {
            let vt = bn::terminal_velocity(self.rad, self.rho_s, self.rho_f, self.eta, g);
            return Err(ToolError(format!("the sphere is not denser than the fluid (rho_s = {} <= rho_f = {} kg/m^3): it would rise (v_t = {} m/s, negative = upward), and this mode draws a falling sphere: use rho_s > rho_f", sig(self.rho_s, 4), sig(self.rho_f, 4), sig(vt, 3))));
        }
        self.mass = self.rho_s * bn::sphere_volume(self.rad);
        self.vt = bn::terminal_velocity(self.rad, self.rho_s, self.rho_f, self.eta, g);
        self.tau = bn::tau(self.rad, self.rho_s, self.eta);
        self.win = pos(a.duration, 5.0 * self.tau, "duration")?;
        if self.win > 50.0 * self.tau {
            return Err(ToolError(format!("duration {} s is more than 50 relaxation times (tau = {} s): the curve would be flat; use at most {} s", sig(self.win, 3), sig(self.tau, 3), sig(50.0 * self.tau, 3))));
        }
        self.re = bn::reynolds(self.rho_f, self.vt, self.rad, self.eta);
        Ok(())
    }
    fn data(&self) -> Value {
        match self.mode.as_str() {
            "venturi" => json!({"r1": self.r1, "r2": self.r2, "a1": self.a1, "a2": self.a2, "v1": self.v1, "v2": self.v2, "flow_rate": self.q, "rho": self.rho, "g": self.g,
                "pressure_drop": self.dp, "height_difference": self.dh, "inlet_gauge_pressure": self.p1, "throat_gauge_pressure": self.p1 - self.dp}),
            "torricelli" => json!({"water_height": self.h, "hole_height": self.y, "depth": self.dep, "g": self.g, "speed": self.vj, "range": self.range,
                "best_hole_height": self.h / 2.0, "best_range": self.h, "fall_time": bn::fall_time(self.g, self.y)}),
            _ => json!({"radius": self.rad, "rho_s": self.rho_s, "rho_f": self.rho_f, "eta": self.eta, "g": self.g, "mass": self.mass,
                "weight": self.mass * self.g, "buoyancy": self.rho_f * bn::sphere_volume(self.rad) * self.g, "terminal_velocity": self.vt, "tau": self.tau,
                "reynolds": self.re, "stokes_valid": self.re < 1.0, "window": self.win, "added_mass_ignored": true}),
        }
    }
    fn summary(&self, id: &str) -> String {
        match self.mode.as_str() {
            "venturi" => format!("venturi `{id}`: v1 = {} m/s, v2 = {} m/s, dP = {} Pa, height difference {} m", sig(self.v1, 4), sig(self.v2, 4), sig(self.dp, 4), sig(self.dh, 4)),
            "torricelli" => format!("torricelli `{id}`: depth {} m, v = {} m/s, range {} m (best hole at H/2 gives {} m)", sig(self.dep, 4), sig(self.vj, 4), sig(self.range, 4), sig(self.h, 4)),
            _ => format!("stokes `{id}`: v_t = {} m/s, tau = {} s, Re = {}", sig(self.vt, 4), sig(self.tau, 4), sig(self.re, 3)),
        }
    }
}

type Lines = Vec<(String, &'static str)>;

fn draw_venturi(d: &mut Doc, c: &mut Ctx, fg: &Card, p: &Phys, t: f64, map: &mut Value, extra: &mut Value) -> Result<Lines> {
    let (cw, ch) = (fg.w(), fg.h());
    c.text(d, "title", "Venturi pipe: fast flow, low pressure", fg.pt(16.0, ch - CARD_TITLE_DROP), C_TEXT, "left", t)?;
    let r1px = (0.09 * ch).clamp(34.0, 60.0);
    let r2px = r1px * (p.a2 / p.a1).sqrt();
    let cy = r1px + 88.0;
    // half height of the pipe at x (pixels): inlet, converging cone, throat, diverging cone, outlet
    let xs = [0.05, 0.27, 0.40, 0.60, 0.73, 0.95].map(|f| f * cw);
    let half = |x: f64| -> f64 {
        if x <= xs[1] {
            r1px
        } else if x <= xs[2] {
            r1px + (r2px - r1px) * (x - xs[1]) / (xs[2] - xs[1])
        } else if x <= xs[3] {
            r2px
        } else if x <= xs[4] {
            r2px + (r1px - r2px) * (x - xs[3]) / (xs[4] - xs[3])
        } else {
            r1px
        }
    };
    let top_ok = ch - 95.0;
    let h1 = p.p1 / (p.rho * p.g);
    let h2 = h1 - p.dh;
    let kh = (top_ok - cy) / h1;
    if kh * h2 < r1px.max(r2px) + 14.0 {
        return Err(ToolError("the throat column would stand lower than the pipe at this drawing scale: raise `inlet_gauge_pressure` (the throat column is then taller)".into()));
    }
    let (l1, l2) = (cy + kh * h1, cy + kh * h2);
    let pipe_x: Vec<f64> = (0..=80).map(|i| xs[0] + (xs[5] - xs[0]) * i as f64 / 80.0).collect();
    let mut poly: Vec<[String; 2]> = pipe_x.iter().map(|&x| fg.pt(x, cy + half(x))).collect();
    poly.extend(pipe_x.iter().rev().map(|&x| fg.pt(x, cy - half(x))));
    c.poly(d, "fluid", "liquid in the pipe", poly, C_WATER, 0.16, t)?;
    c.line(d, "wall_top", "pipe wall", pipe_x.iter().map(|&x| fg.pt(x, cy + half(x))).collect(), C_WALL, 4.0, false, t)?;
    c.line(d, "wall_bot", "pipe wall", pipe_x.iter().map(|&x| fg.pt(x, cy - half(x))).collect(), C_WALL, 4.0, false, t)?;
    // streamlines and speed arrows (arrow length proportional to speed)
    let k_arrow = 0.17 * cw / p.v2;
    for (i, f) in [-0.6, 0.0, 0.6].iter().enumerate() {
        c.line(d, &format!("stream{i}"), "streamline", pipe_x.iter().map(|&x| fg.pt(x, cy + f * half(x))).collect(), C_MUTED, 1.5, true, t)?;
    }
    for (nm, xc, v, txt) in [("in", 0.16 * cw, p.v1, format!("v1 = {} m/s", sig(p.v1, 3))), ("th", 0.5 * cw, p.v2, format!("v2 = {} m/s", sig(p.v2, 3)))] {
        let l = k_arrow * v;
        c.seg(d, &format!("arrow_{nm}"), fg.pt(xc - l / 2.0, cy), fg.pt(xc + l / 2.0, cy), C_V, 4.0, false, true, "flow speed arrow", t)?;
        c.text(d, &format!("arrow_{nm}_lbl"), &txt, fg.pt(xc, cy - r1px - 28.0), C_V, "center", t)?;
    }
    // manometer columns
    let (xc1, xc2, tw) = (0.16 * cw, 0.5 * cw, 10.0);
    for (k, (xc, lev, lbl)) in [(xc1, l1, "P1"), (xc2, l2, "P2")].iter().enumerate() {
        let base = cy + half(*xc);
        c.poly(d, &format!("col{}_liq", k + 1), "liquid in the manometer column", vec![fg.pt(xc - tw, base), fg.pt(xc + tw, base), fg.pt(xc + tw, *lev), fg.pt(xc - tw, *lev)], C_WATER, 0.5, t)?;
        c.line(d, &format!("col{}_wall_l", k + 1), "manometer tube", vec![fg.pt(xc - tw, base), fg.pt(xc - tw, lev + 12.0)], C_WALL, 3.0, false, t)?;
        c.line(d, &format!("col{}_wall_r", k + 1), "manometer tube", vec![fg.pt(xc + tw, base), fg.pt(xc + tw, lev + 12.0)], C_WALL, 3.0, false, t)?;
        c.seg(d, &format!("col{}_level", k + 1), fg.pt(xc - tw, *lev), fg.pt(xc + tw, *lev), C_TEXT, 3.0, false, false, "liquid level", t)?;
        c.text(d, &format!("col{}_lbl", k + 1), lbl, fg.pt(*xc, lev + 26.0), C_TEXT, "center", t)?;
    }
    let xd = xc2 + 60.0;
    c.seg(d, "ref1", fg.pt(xc1 + tw, l1), fg.pt(xd + 14.0, l1), C_MUTED, 1.5, true, false, "level of column 1", t)?;
    c.seg(d, "ref2", fg.pt(xc2 + tw, l2), fg.pt(xd + 14.0, l2), C_MUTED, 1.5, true, false, "level of column 2", t)?;
    let mid = (l1 + l2) / 2.0;
    c.dim(d, "dh", fg.pt(xd, l2), fg.pt(xd, l1), C_B, "height difference", t)?;
    c.text(d, "dh_lbl", &format!("Δh = {} m", sig(p.dh, 3)), fg.pt(xd + 22.0, mid), C_B, "left", t)?;
    c.text(d, "note", "pipe length not to scale", fg.pt(16.0, 20.0), C_MUTED, "left", t)?;
    *map = json!({"sx": fg.sx, "sy": fg.sy, "figure": {"col_px_per_m": kh, "pipe_axis_y": fg.wy(cy), "col1_top_y": fg.wy(l1), "col2_top_y": fg.wy(l2),
        "col1_x": fg.wx(xc1), "col2_x": fg.wx(xc2), "inlet_half_px": r1px, "throat_half_px": r2px, "arrow_in_px": k_arrow * p.v1, "arrow_throat_px": k_arrow * p.v2}});
    *extra = json!({"column1_height": h1, "column2_height": h2});
    Ok(vec![
        (format!("v1 = {} m/s", sig(p.v1, 3)), C_V),
        (format!("v2 = {} m/s", sig(p.v2, 3)), C_V),
        (format!("A1 = {} cm²", sig(p.a1 * 1e4, 3)), C_TEXT),
        (format!("A2 = {} cm²", sig(p.a2 * 1e4, 3)), C_TEXT),
        (format!("Q = A1 v1 = {} m³/s", sig(p.q, 3)), C_TEXT),
        (format!("P1 - P2 = {}", eng(p.dp, "Pa")), C_B),
        (format!("Δh = dP/(ρg) = {} m", sig(p.dh, 3)), C_B),
        (format!("ρ = {} kg/m³", sig(p.rho, 4)), C_MUTED),
        ("ideal, no friction".into(), C_MUTED),
    ])
}

fn draw_torricelli(d: &mut Doc, c: &mut Ctx, fg: &Card, p: &Phys, t: f64, map: &mut Value, extra: &mut Value) -> Result<Lines> {
    let (cw, ch) = (fg.w(), fg.h());
    c.text(d, "title", "Torricelli: efflux speed v = √(2 g d)", fg.pt(16.0, ch - CARD_TITLE_DROP), C_TEXT, "left", t)?;
    let floor = 90.0;
    let tank_w = 0.4 * p.h; // metres
    let x_tank = 165.0;
    let k = ((ch - floor - 110.0) / p.h).min((cw - x_tank - 30.0) / (tank_w + p.h));
    let (x_l, x_r) = (x_tank, x_tank + tank_w * k);
    let ys = |m: f64| floor + k * m;
    let (y_surf, y_hole) = (ys(p.h), ys(p.y));
    c.poly(d, "water", "water", vec![fg.pt(x_l, floor), fg.pt(x_r, floor), fg.pt(x_r, y_surf), fg.pt(x_l, y_surf)], C_WATER, 0.28, t)?;
    c.seg(d, "floor", fg.pt(20.0, floor), fg.pt(cw - 20.0, floor), C_GROUND, 4.0, false, false, "floor", t)?;
    c.line(d, "wall_l", "tank wall", vec![fg.pt(x_l, y_surf + 14.0), fg.pt(x_l, floor), fg.pt(x_r, floor)], C_WALL, 4.0, false, t)?;
    let gap = 5.0;
    c.line(d, "wall_r_lo", "tank wall below the hole", vec![fg.pt(x_r, floor), fg.pt(x_r, y_hole - gap)], C_WALL, 4.0, false, t)?;
    c.line(d, "wall_r_hi", "tank wall above the hole", vec![fg.pt(x_r, y_hole + gap), fg.pt(x_r, y_surf + 14.0)], C_WALL, 4.0, false, t)?;
    c.seg(d, "surface", fg.pt(x_l, y_surf), fg.pt(x_r, y_surf), C_TEXT, 3.0, false, false, "water surface", t)?;
    c.text(d, "surface_lbl", &format!("surface, H = {} m", sig(p.h, 3)), fg.pt((x_l + x_r) / 2.0, y_surf + 24.0), C_TEXT, "center", t)?;
    // dimension brackets on the left: depth d (surface to hole) and hole height y (floor to hole)
    let xb = x_l - 22.0;
    for (nm, y0, y1, lbl, col) in [("dim_d", y_hole, y_surf, format!("d = {} m", sig(p.dep, 3)), C_W), ("dim_y", floor, y_hole, format!("y = {} m", sig(p.y, 3)), C_B)] {
        let m = (y0 + y1) / 2.0;
        c.dim(d, nm, fg.pt(xb, y0), fg.pt(xb, y1), col, "dimension", t)?;
        c.text(d, &format!("{nm}_lbl"), &lbl, fg.pt(xb - 14.0, m), col, "right", t)?;
    }
    // best hole (dashed): mid-height, range H
    let y_mid = p.h / 2.0;
    let mid_hole = (p.y - y_mid).abs() > 0.04 * p.h;
    let jet = |dep: f64, y0: f64, n_pts: usize| -> Vec<[String; 2]> {
        let rg = bn::jet_range(dep, y0);
        (0..=n_pts).map(|i| {
            let x = rg * i as f64 / n_pts as f64;
            fg.pt(x_r + k * x, ys(bn::jet_height(dep, y0, x).max(0.0)))
        }).collect()
    };
    if mid_hole {
        c.line(d, "jet_best", "jet from the mid-height hole", jet(p.h / 2.0, y_mid, 60), C_MUTED, 2.0, true, t)?;
        c.dot(d, "best_mark", "mid-height", n(fg.wx(x_r)), n(fg.wy(ys(y_mid))), 5.0, C_MUTED, t)?;
        c.text(d, "best_lbl", "dashed: best hole, H/2", fg.pt(cw - 16.0, ch - 70.0), C_MUTED, "right", t)?;
    } else {
        c.text(d, "best_lbl", "best hole: H/2", fg.pt(cw - 16.0, ch - 70.0), C_MUTED, "right", t)?;
    }
    c.line(d, "jet", "water jet", jet(p.dep, p.y, 80), C_WATER, 5.0, false, t)?;
    c.dot(d, "hole", "hole", n(fg.wx(x_r)), n(fg.wy(y_hole)), 5.0, C_W, t)?;
    // range
    let x_land = x_r + k * p.range;
    let yr = floor - 30.0;
    c.dim(d, "range", fg.pt(x_r, yr), fg.pt(x_land, yr), C_V, "range", t)?;
    c.seg(d, "range_g0", fg.pt(x_r, floor), fg.pt(x_r, yr - 8.0), C_V, 1.5, true, false, "range guide", t)?;
    c.seg(d, "range_g1", fg.pt(x_land, floor), fg.pt(x_land, yr - 8.0), C_V, 1.5, true, false, "range guide", t)?;
    c.text(d, "range_lbl", &format!("range = {} m", sig(p.range, 3)), fg.pt((x_r + x_land) / 2.0, yr - 30.0), C_V, "center", t)?;
    *map = json!({"sx": fg.sx, "sy": fg.sy, "figure": {"px_per_m": k, "floor_y": fg.wy(floor), "wall_x": fg.wx(x_r), "hole_y": fg.wy(y_hole), "surface_y": fg.wy(y_surf), "land_x": fg.wx(x_land)}});
    *extra = json!({"mid_hole_drawn": mid_hole});
    Ok(vec![
        (format!("H = {} m above floor", sig(p.h, 3)), C_TEXT),
        (format!("hole at y = {} m", sig(p.y, 3)), C_B),
        (format!("depth d = H - y = {} m", sig(p.dep, 3)), C_W),
        (format!("v = √(2 g d) = {} m/s", sig(p.vj, 3)), C_WATER),
        (format!("fall time = {} s", sig(bn::fall_time(p.g, p.y), 3)), C_MUTED),
        (format!("range 2√(d y) = {} m", sig(p.range, 3)), C_V),
        (format!("H/2 hole: range H = {} m", sig(p.h, 3)), C_MUTED),
        ("no air drag, no viscosity".into(), C_MUTED),
    ])
}

#[allow(clippy::too_many_arguments)]
fn draw_stokes(d: &mut Doc, c: &mut Ctx, fg: &Card, p: &Phys, a: &BernoulliArgs, t: f64, map: &mut Value, extra: &mut Value, end: &mut f64, rd: &Card) -> Result<Lines> {
    let (cw, ch) = (fg.w(), fg.h());
    c.text(d, "title", "Stokes drag: sinking to terminal speed", fg.pt(16.0, ch - CARD_TITLE_DROP), C_TEXT, "left", t)?;
    let animate = a.animate.unwrap_or(true);
    let sweep = fin(a.sweep_time.unwrap_or(8.0), "sweep_time")?;
    check_pos(sweep, "sweep_time")?;
    let t0 = t + 0.8;
    *end = t0 + if animate { sweep } else { 0.0 } + 0.5;
    let big_s = p.win / p.tau; // window in units of tau
    let vol = bn::sphere_volume(p.rad);
    let (wgt, buoy) = (p.mass * p.g, p.rho_f * vol * p.g);
    let zmax = bn::distance(p.vt, p.tau, p.win);
    let (tf, tp) = prefix(p.win);
    let (vf, vp) = prefix(p.vt);
    let (lf, lp) = prefix(zmax);
    let (ff, fp) = prefix(wgt - buoy);
    // column
    let floor = 84.0;
    let lw = 0.38 * cw;
    let xc = lw / 2.0 + 30.0;
    let half_w = 55.0;
    let (col_l, col_r) = (xc - half_w, xc + half_w);
    let ytop = ch - 70.0;
    let (y_surf, y_start, y_end, rb) = (ytop - 10.0, ytop - 50.0, floor + 135.0, 14.0);
    c.poly(d, "fluid", "fluid", vec![fg.pt(col_l, floor), fg.pt(col_r, floor), fg.pt(col_r, y_surf), fg.pt(col_l, y_surf)], C_WATER, 0.25, t)?;
    c.line(d, "tube", "tall column", vec![fg.pt(col_l, ytop), fg.pt(col_l, floor), fg.pt(col_r, floor), fg.pt(col_r, ytop)], C_WALL, 4.0, false, t)?;
    c.seg(d, "surface", fg.pt(col_l, y_surf), fg.pt(col_r, y_surf), C_TEXT, 2.5, false, false, "fluid surface", t)?;
    // depth ruler (honest scale: depth fallen in the window)
    let kz = (y_start - y_end) / zmax;
    let xr = col_l - 18.0;
    c.seg(d, "ruler", fg.pt(xr, y_start), fg.pt(xr, y_end), C_MUTED, 2.0, false, false, "depth ruler", t)?;
    let step = nice_step(zmax / lf / 3.0) * lf;
    let mut i = 0;
    while (i as f64) * step <= zmax * (1.0 + 1e-9) {
        let z = i as f64 * step;
        c.seg(d, &format!("rtick{i}"), fg.pt(xr, y_start - kz * z), fg.pt(xr + 8.0, y_start - kz * z), C_MUTED, 2.0, false, false, "tick", t)?;
        c.text(d, &format!("rtick{i}_lbl"), &sig(z / lf, 3), fg.pt(xr - 12.0, y_start - kz * z), C_MUTED, "right", t)?;
        i += 1;
    }
    c.text(d, "ruler_lbl", &format!("depth fallen ({lp}m)"), fg.pt(xc, 30.0), C_MUTED, "center", t)?;
    c.text(d, "ball_note", "(ball not to scale)", fg.pt(xc, 56.0), C_MUTED, "center", t)?;
    // graph
    let (gx0, gx1, y_ax, top) = (lw + 80.0, cw - 30.0, 100.0, ch - 120.0);
    let (xw, ky) = (gx1 - gx0 - 20.0, (top - y_ax) / (1.15 * p.vt));
    let xg = |tt: f64| gx0 + xw * tt / p.win;
    let yg = |v: f64| y_ax + ky * v;
    c.seg(d, "axis_x", fg.pt(gx0, y_ax), fg.pt(gx1, y_ax), C_MUTED, 2.0, false, false, "time axis", t)?;
    c.seg(d, "axis_y", fg.pt(gx0, y_ax), fg.pt(gx0, top + 10.0), C_MUTED, 2.0, false, false, "speed axis", t)?;
    let ts = nice_step(p.win / tf / 3.0) * tf;
    let mut i = 0;
    while (i as f64) * ts <= p.win * (1.0 + 1e-9) {
        let x = xg(i as f64 * ts);
        c.seg(d, &format!("xt{i}"), fg.pt(x, y_ax), fg.pt(x, y_ax - 8.0), C_MUTED, 2.0, false, false, "tick", t)?;
        c.text(d, &format!("xt{i}_lbl"), &sig(i as f64 * ts / tf, 3), fg.pt(x, y_ax - 26.0), C_MUTED, "center", t)?;
        i += 1;
    }
    let vs = nice_step(1.1 * p.vt / vf / 3.0) * vf;
    let mut i = 0;
    while (i as f64) * vs <= 1.12 * p.vt {
        let y = yg(i as f64 * vs);
        c.seg(d, &format!("yt{i}"), fg.pt(gx0, y), fg.pt(gx0 - 8.0, y), C_MUTED, 2.0, false, false, "tick", t)?;
        // keep the label off the dashed v_t line label
        c.text(d, &format!("yt{i}_lbl"), &sig(i as f64 * vs / vf, 3), fg.pt(gx0 - 14.0, y), C_MUTED, "right", t)?;
        i += 1;
    }
    c.text(d, "x_title", &format!("t ({tp}s)"), fg.pt(gx1, y_ax - 56.0), C_MUTED, "right", t)?;
    c.text(d, "y_title", &format!("v ({vp}m/s)"), fg.pt(gx0, top + 30.0), C_MUTED, "left", t)?;
    let m = 160;
    let curve: Vec<[String; 2]> = (0..=m).map(|i| { let tt = p.win * i as f64 / m as f64; fg.pt(xg(tt), yg(bn::velocity(p.vt, p.tau, tt))) }).collect();
    c.seg(d, "vt_line", fg.pt(gx0, yg(p.vt)), fg.pt(gx1 - 10.0, yg(p.vt)), C_V, 2.0, true, false, "terminal speed", t)?;
    c.text(d, "vt_lbl", &format!("v_t = {}", eng(p.vt, "m/s")), fg.pt(gx1 - 10.0, yg(p.vt) + 20.0), C_V, "right", t)?;
    c.line(d, "vt_curve", "speed against time", curve, C_WATER, 4.0, false, t)?;
    let (xt, yt) = (xg(p.tau), yg(bn::velocity(p.vt, p.tau, p.tau)));
    c.seg(d, "tau_guide", fg.pt(xt, y_ax), fg.pt(xt, yt), C_MUTED, 1.5, true, false, "t = tau", t)?;
    c.dot(d, "tau_dot", "t = tau", n(fg.wx(xt)), n(fg.wy(yt)), 5.0, C_MUTED, t)?;
    c.text(d, "tau_lbl", "τ: 63% v_t", fg.pt(xt + 16.0, yt - 22.0), C_MUTED, "left", t)?;
    // the sphere and its forces
    let kf = 70.0 / wgt;
    let (lw_px, lb_px, ld_max) = (wgt * kf, buoy * kf, (wgt - buoy) * kf);
    let sn = format!("({}_s)", c.id);
    let (y_e, ld_e, tau_unit);
    if animate {
        let tt = format!("{}_s", c.id);
        ensure_tracker(d, &tt, 0.0)?;
        tween(d, &tt, 0.0, big_s, t0, sweep)?;
        let kzs = (y_start - y_end) / (big_s - 1.0 + (-big_s).exp());
        y_e = format!("({})-({})*({sn}-1+exp(-{sn}))", n(y_start), n(kzs));
        ld_e = format!("({})*(1-exp(-{sn}))", n(ld_max));
        tau_unit = p.tau / tf;
    } else {
        y_e = n(y_end);
        ld_e = n(ld_max);
        tau_unit = 0.0;
    }
    // an animated picture keeps the positions as expressions of the tracker; a still one evaluates them (plain numbers)
    let place = |d: &Doc, x: f64, y: &str| -> [String; 2] {
        if animate {
            fg.pe(&n(x), y)
        } else {
            fg.pt(x, eval0(d, y).unwrap_or(0.0))
        }
    };
    let ball = place(d, xc, &y_e);
    c.dot(d, "ball", "sphere", ball[0].clone(), ball[1].clone(), rb, C_V, t)?;
    let arrows = [
        ("w", xc, format!("({y_e})-{}", n(rb)), format!("({y_e})-{}-{}", n(rb), n(lw_px)), C_W, "weight W"),
        ("b", xc - 14.0, format!("({y_e})+{}", n(rb)), format!("({y_e})+{}+{}", n(rb), n(lb_px)), C_B, "buoyancy B"),
        ("d", xc + 14.0, format!("({y_e})+{}", n(rb)), format!("({y_e})+{}+({ld_e})", n(rb)), C_D, "drag D"),
    ];
    for (nm, x, y0, y1, col, lbl) in &arrows {
        let (from, to) = (place(d, *x, y0), place(d, *x, y1));
        c.seg(d, &format!("f_{nm}"), from, to, col, 4.0, false, true, lbl, t)?;
    }
    for (nm, x, ye, col, al, txt) in [
        ("w", xc + 28.0, format!("({y_e})-{}-{}", n(rb), n(lw_px / 2.0)), C_W, "left", "W"),
        ("b", xc - 28.0, format!("({y_e})+{}+{}", n(rb), n(lb_px / 2.0)), C_B, "right", "B"),
        ("d", xc + 28.0, format!("({y_e})+{}+({ld_e})/2", n(rb)), C_D, "left", "D"),
    ] {
        let at = place(d, x, &ye);
        c.text(d, &format!("f_{nm}_lbl"), txt, at, col, al, t)?;
    }
    if animate {
        let tt = format!("{}_s", c.id);
        let sn = format!("({tt})");
        let xe = format!("{}+{}*{sn}", n(gx0), n(xw / big_s));
        let ve = format!("{}+({})*(1-exp(-{sn}))", n(y_ax), n(ky * p.vt));
        let pt = fg.pe(&xe, &ve);
        c.dot(d, "now", "speed now", pt[0].clone(), pt[1].clone(), 6.0, C_B, t)?;
        c.seg(d, "cursor", fg.pe(&xe, &n(y_ax)), fg.pe(&xe, &ve), C_B, 1.5, true, false, "time cursor", t)?;
        let live = [
            (format!("t = {{{sn}*{}:.2f}} {tp}s", n(tau_unit)), C_TEXT),
            (format!("v = {{{}*(1-exp(-{sn})):.2f}} {vp}m/s", n(p.vt / vf)), C_WATER),
            (format!("D = {{{}*(1-exp(-{sn})):.2f}} {fp}N", n((wgt - buoy) / ff)), C_D),
        ];
        let rh_px = rd.h();
        let base = rh_px - 64.0 - 28.0 * 9.0 - 22.0;
        c.text(d, "live_title", "Live (slow motion)", rd.pt(16.0, base + 6.0), C_MUTED, "left", t)?;
        for (i, (tx, col)) in live.iter().enumerate() {
            crate::tools::text::check_template(d, tx).map_err(|e| ToolError(format!("internal readout template: {}", e.0)))?;
            c.text(d, &format!("live{}", i + 1), tx, rd.pt(16.0, base - 28.0 - 28.0 * i as f64), col, "left", t)?;
        }
        extra["tracker"] = json!(tt);
        extra["tracker_unit"] = json!("t / tau");
    }
    extra["animate"] = json!(animate);
    *map = json!({"sx": fg.sx, "sy": fg.sy, "figure": {"ball_x": fg.wx(xc), "ball_y_start": fg.wy(y_start), "ball_y_end": fg.wy(y_end), "px_per_m": kz, "force_px_per_n": kf,
        "weight_px": lw_px, "buoyancy_px": lb_px, "drag_px_final": ld_max, "graph_x0": fg.wx(gx0), "graph_px_per_s": xw / p.win, "graph_px_per_mps": ky, "graph_axis_y": fg.wy(y_ax)}});
    let mut v = vec![
        (format!("m = ρs V = {}", eng(p.mass, "g")), C_TEXT),
        (format!("W = m g = {}", eng(wgt, "N")), C_W),
        (format!("B = ρf V g = {}", eng(buoy, "N")), C_B),
        (format!("v_t = {}", eng(p.vt, "m/s")), C_V),
        (format!("τ = m/(6πηr) = {}", eng(p.tau, "s")), C_TEXT),
        (format!("Re = {}", sig(p.re, 2)), if p.re < 1.0 { C_TEXT } else { C_W }),
        (if p.re < 1.0 { "Stokes drag valid".into() } else { "Stokes approximate".into() }, if p.re < 1.0 { C_MUTED } else { C_W }),
        ("added mass ignored".into(), C_MUTED),
        ("drag D = 6π η r v".into(), C_D),
    ];
    // the mass is shown in kg (eng above would print grams as "g" prefix of kg: fix the text)
    v[0].0 = format!("m = ρs V = {} kg", sig(p.mass, 3));
    Ok(v)
}
