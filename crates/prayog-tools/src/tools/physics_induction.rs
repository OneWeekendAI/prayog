//! Physics toolset, part 12: `phys_induction`. Electromagnetic induction in three pictures. `loop`: a conducting
//! loop of N turns with a magnet passing through it, or pulled out of / pushed into a uniform B region; live flux
//! Phi and emf = -N dPhi/dt, an induced-current arrow chosen by Lenz's law, and flux-vs-t and emf-vs-t graphs.
//! `rc`: charging or discharging a capacitor, V_C(t) with the time constant tau = R C marked. `lc`: an ideal LC
//! circuit, q(t) = Q cos(w t), the current, and the energy swapping between the electric and magnetic bars.
//! The pure formulas are the `pub fn`s below (no scene access); the drawn curves are the same formulas written as
//! expressions of the tracker `<id>_t`, which counts time in a convenient unit (s, ms, us ...).
use super::build::n;
use super::physics::*;
use super::physics_field::sci;
use super::physics_look::{box_style, glow_style, is_25d, lit_point, put_curve_fx, put_plate, set_style};
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_induction", "physics", 2, "Electromagnetic induction, three modes. `loop` (default): a loop of `turns` N with a bar magnet passing through (`motion` magnet) or pulled out of (`pull_out`) / pushed into (`push_in`) a uniform B region (dots = out of the screen, crosses = into it, `b_dir`). Live readouts Phi (Wb) and emf = -N dPhi/dt (V), an induced-current arrow whose direction follows Lenz's law with a caption, and flux-vs-t and emf-vs-t graphs with riding dots. `rc`: capacitor charging (or `discharge`) through R from V0: circuit drawing, V_C(t) = V0 (1 - e^(-t/RC)) curve with the tau marker at 63.2 % (36.8 % when discharging), readouts tau = R C (s), V_C, I. `lc`: ideal LC circuit, q(t) = Q cos(w t), w = 1/sqrt(L C): charge and current curves, electric and magnetic energy bars, readouts f (Hz) and period (s). SI inputs: width, height, b, speed, flux_max, reach (loop); v0, r, c (rc, lc); l (lc). Returns the peak values, phases (loop), tau, f, period, tracker.", InductionArgs, r#"{"id":"ind","mode":"loop","motion":"pull_out"}"#, phys_induction)]
}

// ---------------------------------------------------------------- pure formulas

/// Capacitor voltage while charging through R from a source `v0`: V0 (1 - e^(-t / R C)).
pub fn rc_voltage(v0: f64, r: f64, c: f64, t: f64) -> f64 {
    v0 * (1.0 - (-t / (r * c)).exp())
}
/// Capacitor voltage while discharging through R from `v0`: V0 e^(-t / R C).
pub fn rc_discharge(v0: f64, r: f64, c: f64, t: f64) -> f64 {
    v0 * (-t / (r * c)).exp()
}
/// Current in the RC loop (A), magnitude: (V0 / R) e^(-t / R C), both for charging and for discharging.
pub fn rc_current(v0: f64, r: f64, c: f64, t: f64) -> f64 {
    v0 / r * (-t / (r * c)).exp()
}
/// Angular frequency of an LC circuit, 1 / sqrt(L C), in rad/s.
pub fn lc_omega(l: f64, c: f64) -> f64 {
    1.0 / (l * c).sqrt()
}
/// Period of an LC circuit, 2 pi sqrt(L C), in s.
pub fn lc_period(l: f64, c: f64) -> f64 {
    std::f64::consts::TAU * (l * c).sqrt()
}
/// Charge on the capacitor, q(t) = Q cos(w t).
pub fn lc_charge(q0: f64, l: f64, c: f64, t: f64) -> f64 {
    q0 * (lc_omega(l, c) * t).cos()
}
/// Current, i = dq/dt = -Q w sin(w t).
pub fn lc_current(q0: f64, l: f64, c: f64, t: f64) -> f64 {
    -q0 * lc_omega(l, c) * (lc_omega(l, c) * t).sin()
}
/// (electric, magnetic) energy in J: q^2 / (2 C) and L i^2 / 2.
pub fn lc_energies(q0: f64, l: f64, c: f64, t: f64) -> (f64, f64) {
    let (q, i) = (lc_charge(q0, l, c, t), lc_current(q0, l, c, t));
    (q * q / (2.0 * c), 0.5 * l * i * i)
}
/// Faraday's law, emf = -N dPhi/dt (V), from the flux rate in Wb/s.
pub fn emf(turns: f64, dphi_dt: f64) -> f64 {
    -turns * dphi_dt
}
/// Flux (Wb) that grows linearly: Phi0 + rate t.
pub fn flux_ramp(phi0: f64, rate: f64, t: f64) -> f64 {
    phi0 + rate * t
}
/// emf (V) of N turns whose flux follows `flux_ramp` (constant, -N rate).
pub fn emf_ramp(turns: f64, rate: f64) -> f64 {
    emf(turns, rate)
}
/// Flux per turn (Wb) of a rectangular loop (height `h`, width `w`, left edge at `xl`) partly in a uniform field
/// filling x < 0. `sb` is +1 for B out of the screen, -1 for into it.
pub fn flux_pull(sb: f64, b: f64, h: f64, w: f64, xl: f64) -> f64 {
    sb * b * h * (-xl).clamp(0.0, w)
}
/// emf (V) of the same loop moving with velocity `vs` (m/s, along +x): N sb B h vs while it straddles the edge.
pub fn emf_pull(turns: f64, sb: f64, b: f64, h: f64, w: f64, xl: f64, vs: f64) -> f64 {
    if xl > -w && xl < 0.0 {
        turns * sb * b * h * vs
    } else {
        0.0
    }
}
/// Flux per turn (Wb) of a magnet at distance `z` from the loop along the axis: phi_max / (1 + (z/a)^2)^1.5.
pub fn magnet_flux(phi_max: f64, a: f64, z: f64) -> f64 {
    phi_max / (1.0 + (z / a).powi(2)).powf(1.5)
}
/// emf (V) of N turns for the magnet moving at speed `v` along its axis (the exact derivative of `magnet_flux`).
pub fn emf_magnet(turns: f64, phi_max: f64, a: f64, z: f64, v: f64) -> f64 {
    3.0 * turns * phi_max * v * z / (a * a) / (1.0 + (z / a).powi(2)).powf(2.5)
}

// ---------------------------------------------------------------- arguments

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct InductionArgs {
    /// Id prefix (default `ind`); loop `<id>_loop`, magnet `<id>_mag_n` / `<id>_mag_s`, arrows `<id>_ccw<k>` / `<id>_cw<k>`, readouts `<id>_phi`, `<id>_emf`, graphs `<id>_g1_axes` ..., tracker `<id>_t` (time in the graph unit).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `loop` (default), `rc` or `lc`.
    pub mode: Option<String>,
    /// loop: `pull_out` (default: loop leaves a uniform B region), `push_in` or `magnet` (bar magnet through the loop).
    pub motion: Option<String>,
    /// loop: number of turns N (default 10, or 100 for the magnet).
    pub turns: Option<u32>,
    /// loop: loop width in m along the motion (default 0.2).
    pub width: Option<f64>,
    /// loop: loop height in m (default 0.15).
    pub height: Option<f64>,
    /// loop: uniform field B in T (default 0.5).
    pub b: Option<f64>,
    /// loop: `out` of the screen (dots, default) or `in` (crosses).
    pub b_dir: Option<String>,
    /// loop: speed in m/s (default 2, or 1 for the magnet).
    pub speed: Option<f64>,
    /// loop magnet: flux through the loop when the magnet is centred, in Wb per turn (default 0.002).
    pub flux_max: Option<f64>,
    /// loop magnet: distance in m over which the flux falls off (default 0.4 x loop height).
    pub reach: Option<f64>,
    /// rc, lc: source voltage V0 in V (lc: the capacitor starts charged to V0). Default 9.
    pub v0: Option<f64>,
    /// rc, lc: resistance in ohm (rc only, default 1000).
    pub r: Option<f64>,
    /// rc, lc: capacitance in F (default 0.001 for rc, 0.000001 for lc).
    pub c: Option<f64>,
    /// lc: inductance in H (default 0.01).
    pub l: Option<f64>,
    /// rc: discharge an initially charged capacitor instead of charging it (default false).
    pub discharge: Option<bool>,
    /// rc: how many time constants the curve covers (default 5, 1 to 12). lc: periods shown (default 2, 0.5 to 8).
    pub span: Option<f64>,
    /// Draw the graphs (default true).
    pub graphs: Option<bool>,
    /// Draw the live readouts (default true).
    pub readouts: Option<bool>,
    /// Size of the picture (loop, field region or magnet): a scale 0.3 to 2.5 of the default (1 = the default, larger grows the picture up to the edge of the graph column), or `[width, height]` in world units.
    pub size: Option<SizeArg>,
    /// Seconds the motion lasts (default 6).
    pub duration: Option<f64>,
    /// Fade every object this tool created out over 0.45 s, ending when the motion ends (default false). The world is kept.
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline); the motion starts 0.8 s later.
    pub start: Option<f64>,
    /// `2.5d` (default, inherits the world's `style`): a raised dark panel under the picture, glowing graph curves with lit dots, a glowing loop and coil, shaded magnet poles and level bars. `flat` is the plain shapes.
    pub style: Option<String>,
}

// ---------------------------------------------------------------- helpers

/// Plain decimal with 9 places (expressions have no exponent notation).
pub(crate) fn f9(v: f64) -> String {
    let s = format!("{v:.9}");
    let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    if s.is_empty() || s == "-0" {
        "0".into()
    } else {
        s
    }
}

/// A scale for displaying values of size `maxabs`: (factor, SI prefix) so that the scaled value is 1 to 1000.
pub(crate) fn unit(maxabs: f64) -> (f64, &'static str) {
    if !maxabs.is_finite() || maxabs <= 0.0 {
        return (1.0, "");
    }
    for (f, p) in [(1.0, ""), (1e3, "m"), (1e6, "u"), (1e9, "n"), (1e12, "p")] {
        if maxabs * f >= 0.999 {
            return (f, p);
        }
    }
    (1e12, "p")
}

fn fresh_tracker_check(d: &Doc, name: &str) -> Result<()> {
    if d.scene.get("trackers").and_then(Value::as_object).is_some_and(|m| m.contains_key(name)) {
        return Err(ToolError(format!("tracker `{name}` already exists (use another id)")));
    }
    Ok(())
}

/// Adds objects with a reveal at `start` and remembers their ids.
pub(crate) struct Ctx {
    pub wid: String,
    pub start: f64,
    pub created: Vec<String>,
    /// The 2.5D look is on.
    pub look: bool,
}

impl Ctx {
    pub fn add_at(&mut self, d: &mut Doc, v: Value, at: f64, fade: bool) -> Result<()> {
        let oid = v["id"].as_str().unwrap_or_default().to_string();
        fresh_check(d, &oid)?;
        let st = if self.look { look_style(&v) } else { None };
        put(d, v);
        if let Some(st) = st {
            set_style(d, &oid, st);
        }
        reveal(d, &oid, at, 0.8, fade);
        self.created.push(oid);
        Ok(())
    }
    pub fn add(&mut self, d: &mut Doc, v: Value, fade: bool) -> Result<()> {
        let at = self.start;
        self.add_at(d, v, at, fade)
    }
}

/// The 2.5D `style` of a tool object by what it is: solid filled shapes are shaded, loops and coils glow.
fn look_style(v: &Value) -> Option<Value> {
    let id = v["id"].as_str().unwrap_or_default();
    let col = v["color"].as_str().unwrap_or(C_BODY);
    if v["type"] == "polygon" && v.get("dash").is_none() && v["fill_opacity"].as_f64().unwrap_or(0.0) >= 0.5 {
        return Some(box_style());
    }
    if id.ends_with("_loop") || id.ends_with("_loop2") || id.ends_with("_res") || id.ends_with("_coil") {
        return Some(glow_style(col, 10.0, 0.7));
    }
    None
}

/// Where things go: the world, the picture area (world units) and the graph column (pixels).
struct Lay {
    w: World,
    xw: f64,
    area: [f64; 4],
    graphs: bool,
}

impl Lay {
    fn new(w: &World, graphs: bool, size: Option<SizeArg>) -> Result<Lay> {
        let (xw, yh) = (w.x[1] - w.x[0], w.y[1] - w.y[0]);
        let right = if graphs { 0.6 } else { 0.97 };
        let base = [w.x[0] + 0.03 * xw, w.y[0] + 0.16 * yh, w.x[0] + right * xw, w.y[1] - 0.26 * yh];
        // free space: the picture may grow until it meets the graph column and the readouts / caption
        let free = [w.x[0] + 0.02 * xw, w.y[0] + 0.12 * yh, w.x[0] + (if graphs { 0.62 } else { 0.98 }) * xw, w.y[1] - 0.22 * yh];
        let area = size_area(base, free, size)?;
        Ok(Lay { w: w.clone(), xw, area, graphs })
    }
    fn px(&self) -> f64 {
        1.0 / self.w.sx
    }
    fn py(&self) -> f64 {
        1.0 / self.w.sy
    }
    /// Pixel rect of graph `k` of `of` (stacked on the right of the world).
    fn graph_rect(&self, k: usize, of: usize) -> [f64; 4] {
        let r = self.w.rect;
        let (gx, gw) = (r[0] + 0.64 * r[2], 0.32 * r[2]);
        if of == 1 {
            [gx, r[1] + 0.2 * r[3], gw, 0.45 * r[3]]
        } else {
            [gx, r[1] + (0.16 + 0.4 * k as f64) * r[3], gw, 0.24 * r[3]]
        }
    }
}

struct Curve {
    name: &'static str,
    expr: Box<dyn Fn(&str) -> String>,
    color: &'static str,
    label: &'static str,
}

struct GraphSpec {
    name: &'static str,
    rect: [f64; 4],
    xmax: f64,
    y: [f64; 2],
    xlab: String,
    ylab: String,
    curves: Vec<Curve>,
}

/// Axes in pixels, a curve that grows with the tracker and a dot that rides on it; returns the axes id.
fn add_graph(d: &mut Doc, cx: &mut Ctx, id: &str, tr: &str, t0: f64, g: GraphSpec) -> Result<String> {
    let gid = format!("{id}_{}_axes", g.name);
    let (lo, hi) = (g.y[0], g.y[1]);
    let span = hi - lo;
    let ystep = nice_step(span / 4.0);
    let xstep = nice_step(g.xmax / 4.0);
    cx.add(d, json!({"id": gid, "label": format!("{} graph", g.name), "type": "axes", "x_range": [0, r6(g.xmax), xstep], "y_range": [r6(lo), r6(hi), ystep], "rect": g.rect, "show": true, "tick_format": "decimal", "tick_label_size": 20}), false)?;
    for c in &g.curves {
        let (cur, dot) = (format!("{id}_{}_{}", g.name, c.name), format!("{id}_{}_{}_dot", g.name, c.name));
        fresh_check(d, &cur)?;
        let cv = json!({"id": cur, "label": c.label, "type": "graph", "on": gid, "expr": (c.expr)("x"), "x_range": [0, tr], "color": c.color, "width": 3});
        if cx.look {
            let gw = World { id: gid.clone(), x: [0.0, g.xmax], y: [lo, hi], rect: g.rect, sx: g.rect[2] / g.xmax, sy: g.rect[3] / span, style25: true };
            put_curve_fx(d, &cv, &gw, 4.0, t0, &mut cx.created)?;
        }
        put(d, cv);
        put(d, json!({"id": dot, "type": "point", "on": gid, "x": tr, "y": (c.expr)(tr), "radius": if cx.look { 8 } else { 6 }, "color": c.color}));
        if cx.look {
            lit_point(d, &dot, c.color);
        }
        reveal(d, &cur, t0, 0.2, true);
        reveal(d, &dot, t0, 0.2, true);
        cx.created.extend([cur, dot]);
    }
    let xl = text_obj(&format!("{id}_{}_xlab", g.name), &cx.wid, &g.xlab, [n(g.xmax), n(lo - 0.2 * span - 28.0 * span / g.rect[3])], 20.0, C_MUTED, "right");
    let mut xl = xl;
    xl["on"] = json!(gid);
    cx.add(d, xl, false)?;
    let mut yl = text_obj(&format!("{id}_{}_ylab", g.name), &cx.wid, &g.ylab, [n(g.xmax * 0.01), n(hi + 0.1 * span)], 20.0, C_MUTED, "left");
    yl["on"] = json!(gid);
    cx.add(d, yl, false)?;
    Ok(gid)
}

fn pad_range(lo: f64, hi: f64) -> [f64; 2] {
    let (lo, hi) = (lo.min(0.0), hi.max(0.0));
    let s = if hi - lo < 1e-30 { 1.0 } else { hi - lo };
    [if lo < 0.0 { lo - 0.1 * s } else { 0.0 }, if hi > 0.0 { hi + 0.1 * s } else { 0.0 }]
}

/// Intervals of the motion with no induced current (0), a counter-clockwise current (+1) or a clockwise one (-1).
fn phases(f: &dyn Fn(f64) -> f64, t_end: f64, peak: f64) -> Vec<(f64, f64, i8)> {
    let m = 4000usize;
    let thr = 0.02 * peak;
    let kind = |t: f64| -> i8 {
        let e = f(t);
        if e > thr {
            1
        } else if e < -thr {
            -1
        } else {
            0
        }
    };
    let mut out: Vec<(f64, f64, i8)> = vec![];
    for i in 0..m {
        let (ta, tb) = (t_end * i as f64 / m as f64, t_end * (i + 1) as f64 / m as f64);
        let k = kind(0.5 * (ta + tb));
        match out.last_mut() {
            Some(l) if l.2 == k => l.1 = tb,
            _ => out.push((ta, tb, k)),
        }
    }
    // a short still gap between two opposite currents (the flux maximum) is not a phase of its own
    let mut k = 1;
    while k + 1 < out.len() {
        if out[k].2 == 0 && out[k].1 - out[k].0 < 0.05 * t_end {
            let mid = 0.5 * (out[k].0 + out[k].1);
            out[k - 1].1 = mid;
            out[k + 1].0 = mid;
            out.remove(k);
            if out[k - 1].2 == out[k].2 {
                out[k - 1].1 = out[k].1;
                out.remove(k);
            }
        } else {
            k += 1;
        }
    }
    out
}

fn tmpl(expr: &str, fmt: &str) -> String {
    format!("{{({expr}):{fmt}}}")
}

// ---------------------------------------------------------------- the tool

fn phys_induction(s: &mut Session, a: InductionArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "ind".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let mode = a.mode.clone().unwrap_or_else(|| "loop".into());
    if !["loop", "rc", "lc"].contains(&mode.as_str()) {
        return Err(ToolError(format!("mode must be `loop`, `rc` or `lc`, not `{mode}`")));
    }
    let dur = a.duration.unwrap_or(6.0);
    check_pos(dur, "duration")?;
    let mut data = json!({});
    let mut created: Vec<String> = vec![];
    let mut t_end = 0.0;
    s.edit(|d| {
        clear_size_notes();
        let w = get_world(d, &wid)?;
        let start = default_start(d, a.start);
        let t0 = start + 0.8;
        t_end = t0 + dur + 0.5;
        let lay = Lay::new(&w, a.graphs.unwrap_or(true), a.size)?;
        let tr = format!("{id}_t");
        fresh_tracker_check(d, &tr)?;
        let look = is_25d(&w, &a.style)?;
        let mut cx = Ctx { wid: wid.clone(), start, created: vec![], look };
        if look {
            put_plate(d, &format!("plate_{id}"), &wid, &w, start, &mut cx.created)?;
        }
        data = match mode.as_str() {
            "loop" => loop_mode(d, &mut cx, &lay, &a, &id, &tr, t0, dur)?,
            "rc" => rc_mode(d, &mut cx, &lay, &a, &id, &tr, t0, dur)?,
            _ => lc_mode(d, &mut cx, &lay, &a, &id, &tr, t0, dur)?,
        };
        created = cx.created;
        data["id"] = json!(id);
        data["mode"] = json!(mode);
        data["tracker"] = json!(tr);
        data["start"] = json!(start);
        data["motion_starts"] = json!(r3(t0));
        data["motion_end"] = json!(r3(t0 + dur));
        data["end"] = json!(r3(t_end));
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, t_end);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    let summary = match mode.as_str() {
        "rc" => format!("induction `{id}` rc: tau = {} s", sci(data["tau_s"].as_f64().unwrap_or(0.0))),
        "lc" => format!("induction `{id}` lc: f = {} Hz, T = {} s", sci(data["frequency_hz"].as_f64().unwrap_or(0.0)), sci(data["period_s"].as_f64().unwrap_or(0.0))),
        _ => format!("induction `{id}` loop: peak emf = {} V", sci(data["emf_peak_v"].as_f64().unwrap_or(0.0))),
    };
    Ok(Outcome::new(summary).created(created).data(data).warnings(take_size_notes()))
}

/// Three readout lines at the top-left of the world: (name, text template, colour).
fn readouts(d: &mut Doc, cx: &mut Ctx, lay: &Lay, id: &str, lines: Vec<(&str, String, &str)>) -> Result<()> {
    let (xl, mut yl) = (lay.w.x[0] + 12.0 * lay.px(), lay.w.y[1] - 24.0 * lay.py());
    for (nm, text, col) in lines {
        cx.add(d, text_obj(&format!("{id}_{nm}"), &cx.wid.clone(), &text, [n(xl), n(yl)], 22.0, col, "left"), true)?;
        yl -= 30.0 * lay.py();
    }
    Ok(())
}

// ---------------------------------------------------------------- loop

// the mode functions mirror the tool's local state
#[allow(clippy::too_many_arguments)]
fn loop_mode(d: &mut Doc, cx: &mut Ctx, lay: &Lay, a: &InductionArgs, id: &str, tr: &str, t0: f64, dur: f64) -> Result<Value> {
    let motion = a.motion.clone().unwrap_or_else(|| "pull_out".into());
    if !["pull_out", "push_in", "magnet"].contains(&motion.as_str()) {
        return Err(ToolError(format!("motion must be `pull_out`, `push_in` or `magnet`, not `{motion}`")));
    }
    let magnet = motion == "magnet";
    let turns = a.turns.unwrap_or(if magnet { 100 } else { 10 });
    if !(1..=100_000).contains(&turns) {
        return Err(ToolError("turns must be between 1 and 100000".into()));
    }
    let nt = turns as f64;
    let (lw, lh) = (a.width.unwrap_or(0.2), a.height.unwrap_or(0.15));
    check_pos(lw, "width")?;
    check_pos(lh, "height")?;
    let b = a.b.unwrap_or(0.5);
    check_pos(b, "b")?;
    let sb = match a.b_dir.as_deref().unwrap_or("out") {
        "out" => 1.0,
        "in" => -1.0,
        o => return Err(ToolError(format!("b_dir must be `out` or `in`, not `{o}`"))),
    };
    let v = a.speed.unwrap_or(if magnet { 1.0 } else { 2.0 });
    check_pos(v, "speed")?;
    let phi_max = a.flux_max.unwrap_or(2e-3);
    check_pos(phi_max, "flux_max")?;
    let reach = a.reach.unwrap_or(0.4 * lh);
    check_pos(reach, "reach")?;
    // kinematics: x0 is the loop's left edge (field region) or the magnet's distance z from the loop (magnet)
    let (x0, vs, t_tot) = if magnet {
        (-4.0 * reach, v, 8.0 * reach / v)
    } else if motion == "pull_out" {
        (-2.2 * lw, v, 3.0 * lw / v)
    } else {
        (0.8 * lw, -v, 3.0 * lw / v)
    };
    let flux = |t: f64| if magnet { magnet_flux(phi_max, reach, x0 + vs * t) } else { flux_pull(sb, b, lh, lw, x0 + vs * t) };
    let emf_t = |t: f64| if magnet { emf_magnet(nt, phi_max, reach, x0 + vs * t, v) } else { emf_pull(nt, sb, b, lh, lw, x0 + vs * t, vs) };
    let (mut fl_lo, mut fl_hi, mut e_lo, mut e_hi) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for i in 0..=400 {
        let t = t_tot * i as f64 / 400.0;
        fl_lo = fl_lo.min(flux(t));
        fl_hi = fl_hi.max(flux(t));
        e_lo = e_lo.min(emf_t(t));
        e_hi = e_hi.max(emf_t(t));
    }
    let e_peak = e_lo.abs().max(e_hi.abs());
    let (tf, t_unit) = unit(t_tot);
    let (ff, f_unit) = unit(fl_lo.abs().max(fl_hi.abs()));
    let (ef, e_unit) = unit(e_peak);
    let t_u = t_tot * tf; // tracker end value
    let vu = vs / tf; // metres per tracker unit
    // expressions of a time variable (in the tracker's unit)
    let pos = move |var: &str| format!("({}+({})*({var}))", f9(x0), f9(vu));
    let flux_e = move |var: &str| -> String {
        if magnet {
            format!("({})/(1+({}/{})^2)^1.5", f9(ff * phi_max), pos(var), f9(reach))
        } else {
            format!("({})*clamp(-{}, 0, {})", f9(ff * sb * b * lh), pos(var), f9(lw))
        }
    };
    let ph = phases(&emf_t, t_tot, e_peak);
    let (pa, pb) = ph.iter().find(|p| p.2 != 0).map_or((0.0, 0.0), |p| (p.0 * tf, p.1 * tf));
    let emf_e = move |var: &str| -> String {
        if magnet {
            format!("({})*{}/(1+({}/{})^2)^2.5", f9(ef * 3.0 * nt * phi_max * v / (reach * reach)), pos(var), pos(var), f9(reach))
        } else {
            format!("({})*(step({var}-({}))-step({var}-({})))", f9(ef * nt * sb * b * lh * vs), f9(pa), f9(pb))
        }
    };
    // ---- picture
    let ar = lay.area;
    let (acx, acy, aw, ah) = ((ar[0] + ar[2]) / 2.0, (ar[1] + ar[3]) / 2.0, ar[2] - ar[0], ar[3] - ar[1]);
    let (view_w, view_h, view_cx) = if magnet { (8.0 * reach + 1.4 * lh, 1.3 * lh, 0.0) } else { (5.0 * lw, 1.8 * lh, -0.7 * lw) };
    let sc = (aw / view_w).min(ah / view_h);
    let (ox, oy) = (acx - sc * view_cx, acy);
    let kx = sc * vu; // world units per tracker unit
    let (hw, hh) = (0.5 * sc * lw, 0.5 * sc * lh);
    let dim = "#5b6573";
    let pxw = lay.px();
    if magnet {
        // the loop seen side-on: a thin tall ellipse with the turn count
        let ring: Vec<Value> = (0..32).map(|k| {
            let th = std::f64::consts::TAU * k as f64 / 32.0;
            json!([n(ox + 0.12 * hh * th.cos()), n(oy + hh * th.sin())])
        }).collect();
        cx.add(d, json!({"id": format!("{id}_loop"), "label": "loop, seen side-on", "type": "polygon", "on": cx.wid, "closed": true, "color": C_BODY, "width": 5, "fill": C_BODY, "fill_opacity": 0.12, "points": ring}), true)?;
        cx.add(d, text_obj(&format!("{id}_n"), &cx.wid.clone(), &format!("N = {turns} turns"), [n(ox), n(oy + hh + 22.0 * lay.py())], 20.0, C_BODY, "center"), true)?;
        let (mh, ml) = (0.5 * sc * 0.4 * lh, 0.5 * sc * 1.2 * lh);
        let xm = format!("({}+({})*{tr})", f9(ox + sc * x0), f9(kx));
        for (nm, lab, col, x_lo, x_hi) in [("s", "S", "#58c4dd", format!("({xm}-{})", f9(ml)), xm.clone()), ("n", "N", "#ff6b6b", xm.clone(), format!("({xm}+{})", f9(ml)))] {
            let pts = json!([[x_lo.clone(), n(oy - mh)], [x_hi.clone(), n(oy - mh)], [x_hi.clone(), n(oy + mh)], [x_lo.clone(), n(oy + mh)]]);
            cx.add(d, json!({"id": format!("{id}_mag_{nm}"), "label": format!("{lab} pole of the magnet"), "type": "polygon", "on": cx.wid, "closed": true, "color": col, "width": 2, "fill": col, "fill_opacity": 0.55, "points": pts}), true)?;
            let xc = format!("(({x_lo})+({x_hi}))/2");
            cx.add(d, text_obj(&format!("{id}_mag_l{nm}"), &cx.wid.clone(), lab, [xc, n(oy)], 22.0, C_TEXT, "center"), true)?;
        }
    } else {
        // the field region x < 0 with dots or crosses, and the moving loop
        let (rx0, rx1) = (ox + sc * -3.2 * lw, ox);
        let (ry0, ry1) = (oy - 0.9 * sc * lh, oy + 0.9 * sc * lh);
        cx.add(d, json!({"id": format!("{id}_region"), "label": "region with a magnetic field", "type": "polygon", "on": cx.wid, "closed": true, "color": dim, "width": 2, "dash": [8, 6], "fill": dim, "fill_opacity": 0.12,
            "points": [[n(rx0), n(ry0)], [n(rx1), n(ry0)], [n(rx1), n(ry1)], [n(rx0), n(ry1)]]}), true)?;
        let (cols, rows) = (7usize, 3usize);
        let (dx, dy) = ((rx1 - rx0) / cols as f64, (ry1 - ry0) / rows as f64);
        for j in 0..rows {
            for i in 0..cols {
                let (x, y) = (rx0 + (i as f64 + 0.5) * dx, ry0 + (j as f64 + 0.5) * dy);
                let k = j * cols + i;
                let sym = if sb > 0.0 {
                    json!({"id": format!("{id}_s{k}"), "label": "B out of screen", "type": "point", "on": cx.wid, "x": n(x), "y": n(y), "radius": 3, "color": "#8b95a5"})
                } else {
                    let hs = 6.0 * pxw;
                    json!({"id": format!("{id}_s{k}"), "label": "B into screen", "type": "polyline", "on": cx.wid, "closed": false, "color": "#8b95a5", "width": 2,
                        "points": [[n(x - hs), n(y - hs)], [n(x + hs), n(y + hs)], [n(x), n(y)], [n(x - hs), n(y + hs)], [n(x + hs), n(y - hs)]]})
                };
                cx.add(d, sym, sb < 0.0)?;
            }
        }
        let xl = format!("({}+({})*{tr})", f9(ox + sc * x0), f9(kx));
        let xr = format!("({xl}+{})", f9(2.0 * hw));
        let rect_pts = |inset: f64| json!([[format!("({xl}+{})", f9(inset)), n(oy - hh + inset)], [format!("({xr}-{})", f9(inset)), n(oy - hh + inset)], [format!("({xr}-{})", f9(inset)), n(oy + hh - inset)], [format!("({xl}+{})", f9(inset)), n(oy + hh - inset)]]);
        cx.add(d, json!({"id": format!("{id}_loop"), "label": "conducting loop", "type": "polygon", "on": cx.wid, "closed": true, "color": C_BODY, "width": 5, "fill": C_BODY, "fill_opacity": 0.1, "points": rect_pts(0.0)}), true)?;
        if turns > 1 {
            cx.add(d, json!({"id": format!("{id}_loop2"), "label": "more turns of the loop", "type": "polygon", "on": cx.wid, "closed": true, "color": C_BODY, "width": 2, "points": rect_pts(0.12 * hh)}), true)?;
        }
        cx.add(d, text_obj(&format!("{id}_n"), &cx.wid.clone(), &format!("N = {turns}"), [format!("({xl}+{})", f9(hw)), n(oy + hh + 22.0 * lay.py())], 20.0, C_BODY, "center"), true)?;
    }
    // ---- Lenz arrows and captions, switched at the phase boundaries
    let at = |tp: f64| t0 + dur * tp / t_tot;
    let n_ph = ph.len();
    for (k, &(ta, tb, kind)) in ph.iter().enumerate() {
        let first = k == 0;
        let falling = kind > 0; // emf > 0 here means the flux falls (emf = -N dPhi/dt)
        let ccw = if magnet { kind < 0 } else { kind > 0 };
        let text = if magnet {
            match kind {
                0 => "Magnet far away: no flux change, no current.".to_string(),
                x if x < 0 => "Flux growing: the induced field opposes the magnet (counter-clockwise seen from the magnet).".to_string(),
                _ => "Flux falling: the induced field points along the magnet's (clockwise seen from the magnet).".to_string(),
            }
        } else if kind == 0 {
            let inside = (motion == "pull_out") == first;
            if inside { "Loop inside the field: flux steady, emf = 0, no current.".to_string() } else { "Loop outside the field: flux = 0, no current.".to_string() }
        } else {
            format!("Flux {}: the induced field opposes the change and points {} the screen ({}).", if falling { "falling" } else { "rising" }, if ccw { "out of" } else { "into" }, if ccw { "counter-clockwise" } else { "clockwise" })
        };
        let cid = format!("{id}_cap{k}");
        let mut cap = text_obj(&cid, &cx.wid.clone(), &text, [n(lay.w.x[0] + 0.5 * lay.xw), n(lay.w.y[0] + 70.0 * lay.py())], 20.0, if kind == 0 { C_MUTED } else { C_VEL }, "center");
        let cap_w = if lay.graphs { 0.5 } else { 0.9 };
        cap["max_width"] = json!(cap_w * lay.w.rect[2]);
        cap["at"][0] = json!(n(lay.w.x[0] + (cap_w / 2.0 + 0.02) * lay.xw));
        cx.add_at(d, cap, if first { cx.start } else { at(ta) }, true)?;
        if k + 1 < n_ph {
            fade_out(d, &cid, at(tb), 0.2);
        }
        if kind != 0 {
            // four arrows around the loop (or two on the side-on loop), the set matching the direction
            let segs: Vec<([String; 2], [String; 2])> = if magnet {
                let (y0, y1) = (oy - 0.7 * hh, oy + 0.7 * hh);
                let (from, to) = if ccw { (y0, y1) } else { (y1, y0) };
                vec![([n(ox), n(from)], [n(ox), n(to)])]
            } else {
                let c = format!("({}+({})*{tr}+{})", f9(ox + sc * x0), f9(kx), f9(hw));
                let (ex, ey) = (0.3 * sc * lw, 0.3 * sc * lh);
                let pt = |dx: f64, dy: f64, edge_x: f64, edge_y: f64| -> [String; 2] { [format!("({c}+{})", f9(edge_x + dx)), n(oy + edge_y + dy)] };
                let mut v = vec![
                    (pt(ex, 0.0, 0.0, hh), pt(-ex, 0.0, 0.0, hh)),   // top edge, leftwards
                    (pt(0.0, ey, -hw, 0.0), pt(0.0, -ey, -hw, 0.0)), // left edge, down
                    (pt(-ex, 0.0, 0.0, -hh), pt(ex, 0.0, 0.0, -hh)), // bottom edge, rightwards
                    (pt(0.0, -ey, hw, 0.0), pt(0.0, ey, hw, 0.0)),   // right edge, up
                ];
                if !ccw {
                    v = v.into_iter().map(|(p, q)| (q, p)).collect();
                }
                v
            };
            for (j, (p, q)) in segs.into_iter().enumerate() {
                let aid = format!("{id}_{}{k}_{j}", if ccw { "ccw" } else { "cw" });
                let mut ob = seg_obj(&aid, &cx.wid.clone(), p, q, C_VEL, 6.0, true);
                ob["label"] = json!(if ccw { "induced current, counter-clockwise" } else { "induced current, clockwise" });
                cx.add_at(d, ob, at(ta), true)?;
                if k + 1 < n_ph {
                    fade_out(d, &aid, at(tb), 0.2);
                }
            }
        }
    }
    // ---- readouts and graphs
    let fv = |var: &str| flux_e(var);
    let ev = |var: &str| emf_e(var);
    if a.readouts.unwrap_or(true) {
        let hdr = if magnet { format!("N = {turns} turns, speed {} m/s, Phi max {} Wb", sci(v), sci(phi_max)) } else { format!("N = {turns} turns, B = {} T ({}), v = {} m/s", sci(b), if sb > 0.0 { "out of the screen" } else { "into the screen" }, sci(v)) };
        readouts(d, cx, lay, id, vec![
            ("hdr", hdr, C_MUTED),
            ("phi", format!("Phi = {} {f_unit}Wb", tmpl(&fv(tr), ".2f")), C_BODY),
            ("emf", format!("emf = -N dPhi/dt = {} {e_unit}V", tmpl(&ev(tr), ".2f")), C_VEL),
        ])?;
    }
    if lay.graphs {
        let (fr, er) = (pad_range(fl_lo * ff, fl_hi * ff), pad_range(e_lo * ef, e_hi * ef));
        add_graph(d, cx, id, tr, t0, GraphSpec { name: "g1", rect: lay.graph_rect(0, 2), xmax: t_u, y: fr, xlab: format!("t ({t_unit}s)"), ylab: format!("Phi ({f_unit}Wb)"), curves: vec![Curve { name: "phi", expr: Box::new(flux_e), color: C_BODY, label: "flux curve" }] })?;
        add_graph(d, cx, id, tr, t0, GraphSpec { name: "g2", rect: lay.graph_rect(1, 2), xmax: t_u, y: er, xlab: format!("t ({t_unit}s)"), ylab: format!("emf ({e_unit}V)"), curves: vec![Curve { name: "emf", expr: Box::new(emf_e), color: C_VEL, label: "emf curve" }] })?;
    }
    tween(d, tr, 0.0, t_u, t0, dur)?;
    Ok(json!({"motion": motion, "turns": turns, "flux_max_wb": fl_hi.abs().max(fl_lo.abs()), "emf_peak_v": e_peak, "t_total_s": t_tot, "time_unit": format!("{t_unit}s"),
        "phases": ph.iter().map(|p| json!({"from_s": r6(p.0), "to_s": r6(p.1), "current": match p.2 { 0 => "none", k if (k > 0) != magnet => "counter-clockwise", _ => "clockwise" }})).collect::<Vec<_>>(),
        "scale_units_per_m": sc}))
}

// ---------------------------------------------------------------- rc

#[allow(clippy::too_many_arguments)]
fn rc_mode(d: &mut Doc, cx: &mut Ctx, lay: &Lay, a: &InductionArgs, id: &str, tr: &str, t0: f64, dur: f64) -> Result<Value> {
    let (v0, r, c) = (a.v0.unwrap_or(9.0), a.r.unwrap_or(1000.0), a.c.unwrap_or(1e-3));
    check_pos(v0, "v0")?;
    check_pos(r, "r")?;
    check_pos(c, "c")?;
    let discharge = a.discharge.unwrap_or(false);
    let span = a.span.unwrap_or(5.0);
    if !(1.0..=12.0).contains(&span) {
        return Err(ToolError("span is 1 to 12 time constants".into()));
    }
    let tau = r * c;
    let t_tot = span * tau;
    let (tf, t_unit) = unit(tau);
    let (tau_u, t_u) = (tau * tf, t_tot * tf);
    let vc = move |var: &str| if discharge { format!("{}*exp(-({var})/{})", f9(v0), f9(tau_u)) } else { format!("{}*(1-exp(-({var})/{}))", f9(v0), f9(tau_u)) };
    let (iu_f, i_unit) = unit(v0 / r);
    let cur = move |var: &str| format!("{}*exp(-({var})/{})", f9(iu_f * v0 / r), f9(tau_u));
    let v_tau = if discharge { rc_discharge(v0, r, c, tau) } else { rc_voltage(v0, r, c, tau) };
    // ---- circuit
    let ar = lay.area;
    let (aw, ah) = (ar[2] - ar[0], ar[3] - ar[1]);
    let (cw, ch) = (0.78 * aw.min(1.6 * ah), 0.8 * ah);
    let (x0, y0) = ((ar[0] + ar[2]) / 2.0 - 0.55 * cw, (ar[1] + ar[3]) / 2.0 - ch / 2.0);
    let (x1, y1) = (x0 + cw, y0 + ch);
    let ym = (y0 + y1) / 2.0;
    let wire = C_MUTED;
    let mut wires: Vec<([f64; 2], [f64; 2])> = vec![];
    // top wire with a zig-zag resistor
    let (rx0, rx1) = (x0 + 0.3 * cw, x0 + 0.7 * cw);
    wires.push(([x0, y1], [rx0, y1]));
    wires.push(([rx1, y1], [x1, y1]));
    // bottom wire with the switch gap
    let (sx0, sx1) = (x0 + 0.4 * cw, x0 + 0.6 * cw);
    wires.push(([x0, y0], [sx0, y0]));
    wires.push(([sx1, y0], [x1, y0]));
    // left side: battery gap (or plain wire when discharging)
    let (bg0, bg1) = (ym - 0.06 * ch, ym + 0.06 * ch);
    if discharge {
        wires.push(([x0, y0], [x0, y1]));
    } else {
        wires.push(([x0, y0], [x0, bg0]));
        wires.push(([x0, bg1], [x0, y1]));
    }
    // right side: capacitor gap
    let (cg0, cg1) = (ym - 0.06 * ch, ym + 0.06 * ch);
    wires.push(([x1, y0], [x1, cg0]));
    wires.push(([x1, cg1], [x1, y1]));
    for (k, (p, q)) in wires.iter().enumerate() {
        cx.add(d, seg_obj(&format!("{id}_wire{k}"), &cx.wid.clone(), [n(p[0]), n(p[1])], [n(q[0]), n(q[1])], wire, 4.0, false), false)?;
    }
    // resistor zig-zag
    let mut zz: Vec<Value> = vec![json!([n(rx0), n(y1)])];
    for k in 0..6 {
        let xx = rx0 + (k as f64 + 0.5) * (rx1 - rx0) / 6.0;
        zz.push(json!([n(xx), n(y1 + if k % 2 == 0 { 0.05 } else { -0.05 } * ch)]));
    }
    zz.push(json!([n(rx1), n(y1)]));
    cx.add(d, json!({"id": format!("{id}_res"), "label": "resistor", "type": "polyline", "on": cx.wid, "closed": false, "color": C_FORCE, "width": 4, "points": zz}), false)?;
    // switch (closed)
    cx.add(d, seg_obj(&format!("{id}_switch"), &cx.wid.clone(), [n(sx0), n(y0)], [n(sx1), n(y0 + 0.03 * ch)], C_BODY, 5.0, false), false)?;
    cx.add(d, json!({"id": format!("{id}_swpivot"), "type": "point", "on": cx.wid, "x": n(sx0), "y": n(y0), "radius": 4, "color": C_BODY}), true)?;
    // battery (long plate = +, on top) and capacitor plates
    if !discharge {
        let hw = 0.04 * cw;
        cx.add(d, seg_obj(&format!("{id}_batt_p"), &cx.wid.clone(), [n(x0 - 1.4 * hw), n(bg1)], [n(x0 + 1.4 * hw), n(bg1)], C_BODY, 6.0, false), false)?;
        cx.add(d, seg_obj(&format!("{id}_batt_n"), &cx.wid.clone(), [n(x0 - 0.7 * hw), n(bg0)], [n(x0 + 0.7 * hw), n(bg0)], C_BODY, 6.0, false), false)?;
        cx.add(d, text_obj(&format!("{id}_batt_l"), &cx.wid.clone(), &format!("{} V", sci(v0)), [n(x0 - 2.0 * hw), n(ym)], 20.0, C_BODY, "right"), true)?;
    }
    let hw = 0.05 * cw;
    for (nm, y) in [("cap_p", cg1), ("cap_n", cg0)] {
        cx.add(d, seg_obj(&format!("{id}_{nm}"), &cx.wid.clone(), [n(x1 - hw), n(y)], [n(x1 + hw), n(y)], C_VEL, 6.0, false), false)?;
    }
    cx.add(d, text_obj(&format!("{id}_res_l"), &cx.wid.clone(), &format!("R = {} ohm", sci(r)), [n((rx0 + rx1) / 2.0), n(y1 + 0.16 * ch)], 20.0, C_FORCE, "center"), true)?;
    cx.add(d, text_obj(&format!("{id}_cap_l"), &cx.wid.clone(), &format!("C = {} F", sci(c)), [n(x1 - 2.0 * hw), n(ym)], 20.0, C_VEL, "right"), true)?;
    // V_C level bar to the right of the capacitor, and a current arrow that shrinks
    let (bx0, bx1, by0, by1) = (x1 + 0.2 * cw, x1 + 0.28 * cw, y0, y1);
    cx.add(d, json!({"id": format!("{id}_bar_frame"), "label": "V_C scale", "type": "polyline", "on": cx.wid, "closed": true, "color": dim_c(), "width": 2, "points": [[n(bx0), n(by0)], [n(bx1), n(by0)], [n(bx1), n(by1)], [n(bx0), n(by1)]]}), false)?;
    let top = format!("({}+{}*({})/{})", n(by0), n(by1 - by0), vc(tr), f9(v0));
    cx.add(d, json!({"id": format!("{id}_bar"), "label": "capacitor voltage level", "type": "polygon", "on": cx.wid, "closed": true, "color": C_VEL, "width": 1, "fill": C_VEL, "fill_opacity": 0.6, "points": [[n(bx0), n(by0)], [n(bx1), n(by0)], [n(bx1), top.clone()], [n(bx0), top]]}), true)?;
    cx.add(d, text_obj(&format!("{id}_bar_l"), &cx.wid.clone(), "V_C", [n((bx0 + bx1) / 2.0), n(by1 + 0.07 * ch)], 20.0, C_VEL, "center"), true)?;
    let alen = 0.16 * cw;
    let (ax, ay) = (x0 + 0.85 * cw, y1 + 0.1 * ch);
    let frac = format!("max(exp(-({tr})/{}), 0.04)", f9(tau_u));
    let (p, q) = if discharge { ([format!("({}+{}*{frac})", n(ax), f9(alen)), n(ay)], [n(ax), n(ay)]) } else { ([n(ax), n(ay)], [format!("({}+{}*{frac})", n(ax), f9(alen)), n(ay)]) };
    cx.add(d, seg_obj(&format!("{id}_i_arrow"), &cx.wid.clone(), p, q, C_VEL, 6.0, true), true)?;
    // ---- readouts
    if a.readouts.unwrap_or(true) {
        readouts(d, cx, lay, id, vec![
            ("hdr", format!("V0 = {} V, R = {} ohm, C = {} F, {}", sci(v0), sci(r), sci(c), if discharge { "discharging" } else { "charging" }), C_MUTED),
            ("tau", format!("tau = R C = {} s", sci(tau)), C_BODY),
            ("vc", format!("V_C = {} V", tmpl(&vc(tr), ".2f")), C_VEL),
            ("i", format!("I = {} {i_unit}A", tmpl(&cur(tr), ".2f")), C_FORCE),
        ])?;
    }
    // ---- graph
    if lay.graphs {
        let gid = add_graph(d, cx, id, tr, t0, GraphSpec { name: "g1", rect: lay.graph_rect(0, 1), xmax: t_u, y: [0.0, 1.12 * v0], xlab: format!("t ({t_unit}s)"), ylab: "V_C (V)".into(), curves: vec![Curve { name: "vc", expr: Box::new(vc), color: C_VEL, label: "capacitor voltage" }] })?;
        // tau marker: dashed guides to the point (tau, V_C(tau)), and the V0 line
        for (nm, p, q) in [("tau_v", [tau_u, 0.0], [tau_u, v_tau]), ("tau_h", [0.0, v_tau], [tau_u, v_tau]), ("v0_line", [0.0, v0], [t_u, v0])] {
            let mut ob = seg_obj(&format!("{id}_{nm}"), &cx.wid.clone(), [n(p[0]), n(p[1])], [n(q[0]), n(q[1])], if nm == "v0_line" { C_MUTED } else { C_BODY }, 2.0, false);
            ob["on"] = json!(gid);
            ob["dash"] = json!([6, 5]);
            cx.add(d, ob, false)?;
        }
        cx.add(d, json!({"id": format!("{id}_tau_pt"), "type": "point", "on": gid, "x": n(tau_u), "y": n(v_tau), "radius": 6, "color": C_BODY}), true)?;
        let mut tl = text_obj(&format!("{id}_tau_l"), &cx.wid.clone(), &format!("tau: {} % of V0", sci(100.0 * v_tau / v0)), [n(tau_u * 1.05), n(v_tau * if discharge { 1.12 } else { 0.78 })], 20.0, C_BODY, "left");
        tl["on"] = json!(gid);
        cx.add(d, tl, true)?;
    }
    tween(d, tr, 0.0, t_u, t0, dur)?;
    Ok(json!({"v0_v": v0, "r_ohm": r, "c_f": c, "discharge": discharge, "tau_s": tau, "v_at_tau_v": v_tau, "v_at_tau_fraction": v_tau / v0, "t_total_s": t_tot, "time_unit": format!("{t_unit}s"), "i0_a": v0 / r}))
}

fn dim_c() -> &'static str {
    "#5b6573"
}

// ---------------------------------------------------------------- lc

#[allow(clippy::too_many_arguments)]
fn lc_mode(d: &mut Doc, cx: &mut Ctx, lay: &Lay, a: &InductionArgs, id: &str, tr: &str, t0: f64, dur: f64) -> Result<Value> {
    let (v0, l, c) = (a.v0.unwrap_or(9.0), a.l.unwrap_or(0.01), a.c.unwrap_or(1e-6));
    check_pos(v0, "v0")?;
    check_pos(l, "l")?;
    check_pos(c, "c")?;
    let periods = a.span.unwrap_or(2.0);
    if !(0.5..=8.0).contains(&periods) {
        return Err(ToolError("span is 0.5 to 8 periods".into()));
    }
    let q0 = c * v0;
    let (om, per) = (lc_omega(l, c), lc_period(l, c));
    let f_hz = 1.0 / per;
    let i0 = q0 * om;
    let u_tot = q0 * q0 / (2.0 * c);
    let t_tot = periods * per;
    let (tf, t_unit) = unit(per);
    let t_u = t_tot * tf;
    let wu = om / tf; // rad per tracker unit
    let q_e = move |var: &str| format!("cos({}*({var}))", f9(wu));
    let i_e = move |var: &str| format!("-sin({}*({var}))", f9(wu));
    // ---- circuit: capacitor on the left, coil on the right, energy bars at the far right
    let ar = lay.area;
    let (aw, ah) = (ar[2] - ar[0], ar[3] - ar[1]);
    let (cw, ch) = (0.6 * aw.min(1.5 * ah), 0.8 * ah);
    let (x0, y0) = (ar[0] + 0.05 * aw, (ar[1] + ar[3]) / 2.0 - ch / 2.0);
    let (x1, y1) = (x0 + cw, y0 + ch);
    let ym = (y0 + y1) / 2.0;
    let gap = 0.06 * ch;
    for (k, (p, q)) in [([x0, y0], [x0, ym - gap]), ([x0, ym + gap], [x0, y1]), ([x0, y1], [x1, y1]), ([x0, y0], [x1, y0]), ([x1, y0], [x1, ym - 0.2 * ch]), ([x1, ym + 0.2 * ch], [x1, y1])].iter().enumerate() {
        cx.add(d, seg_obj(&format!("{id}_wire{k}"), &cx.wid.clone(), [n(p[0]), n(p[1])], [n(q[0]), n(q[1])], C_MUTED, 4.0, false), false)?;
    }
    let hw = 0.05 * cw;
    for (nm, y) in [("cap_p", ym + gap), ("cap_n", ym - gap)] {
        cx.add(d, seg_obj(&format!("{id}_{nm}"), &cx.wid.clone(), [n(x0 - hw), n(y)], [n(x0 + hw), n(y)], C_VEL, 6.0, false), false)?;
    }
    // coil: a chain of loops along the right wire
    let mut coil: Vec<Value> = vec![];
    let loops = 5;
    let (cy0, cy1) = (ym - 0.2 * ch, ym + 0.2 * ch);
    for k in 0..=loops * 12 {
        let th = std::f64::consts::TAU * k as f64 / 12.0;
        let yy = cy0 + (cy1 - cy0) * k as f64 / (loops * 12) as f64;
        coil.push(json!([n(x1 + 0.05 * cw * th.sin()), n(yy)]));
    }
    cx.add(d, json!({"id": format!("{id}_coil"), "label": "inductor", "type": "polyline", "on": cx.wid, "closed": false, "color": C_FORCE, "width": 4, "points": coil}), false)?;
    cx.add(d, text_obj(&format!("{id}_cap_l"), &cx.wid.clone(), &format!("C = {} F", sci(c)), [n(x0 + 2.0 * hw), n(ym)], 20.0, C_VEL, "left"), true)?;
    cx.add(d, text_obj(&format!("{id}_coil_l"), &cx.wid.clone(), &format!("L = {} H", sci(l)), [n(x1), n(cy1 + 0.06 * ch)], 20.0, C_FORCE, "center"), true)?;
    // energy bars
    let (bw, bgap) = (0.08 * aw, 0.03 * aw);
    let bx = x1 + 0.2 * cw;
    let (by0, bh) = (y0, ch);
    for (k, (nm, col, lab, f)) in [("ue", C_VEL, "electric", format!("cos({}*({tr}))^2", f9(wu))), ("ub", C_FORCE, "magnetic", format!("sin({}*({tr}))^2", f9(wu)))].into_iter().enumerate() {
        let (xa, xb) = (bx + k as f64 * (bw + bgap), bx + k as f64 * (bw + bgap) + bw);
        cx.add(d, json!({"id": format!("{id}_{nm}_frame"), "label": format!("{lab} energy scale"), "type": "polyline", "on": cx.wid, "closed": true, "color": dim_c(), "width": 2, "points": [[n(xa), n(by0)], [n(xb), n(by0)], [n(xb), n(by0 + bh)], [n(xa), n(by0 + bh)]]}), false)?;
        let top = format!("({}+{}*{f})", n(by0), n(bh));
        cx.add(d, json!({"id": format!("{id}_{nm}"), "label": format!("{lab} energy"), "type": "polygon", "on": cx.wid, "closed": true, "color": col, "width": 1, "fill": col, "fill_opacity": 0.65, "points": [[n(xa), n(by0)], [n(xb), n(by0)], [n(xb), top.clone()], [n(xa), top]]}), true)?;
        cx.add(d, text_obj(&format!("{id}_{nm}_l"), &cx.wid.clone(), if k == 0 { "U_E" } else { "U_B" }, [n((xa + xb) / 2.0), n(by0 + bh + 0.07 * ch)], 20.0, col, "center"), true)?;
    }
    // ---- readouts
    let (qf, q_unit) = unit(q0);
    let (if_, i_unit) = unit(i0);
    if a.readouts.unwrap_or(true) {
        readouts(d, cx, lay, id, vec![
            ("hdr", format!("L = {} H, C = {} F, V0 = {} V", sci(l), sci(c), sci(v0)), C_MUTED),
            ("f", format!("f = 1 / (2 pi sqrt(L C)) = {} Hz, T = {} s", sci(f_hz), sci(per)), C_BODY),
            ("q", format!("q = {} {q_unit}C, i = {} {i_unit}A", tmpl(&format!("{}*{}", f9(qf * q0), q_e(tr)), ".2f"), tmpl(&format!("{}*{}", f9(if_ * i0), i_e(tr)), ".2f")), C_VEL),
        ])?;
    }
    if lay.graphs {
        add_graph(d, cx, id, tr, t0, GraphSpec { name: "g1", rect: lay.graph_rect(0, 1), xmax: t_u, y: [-1.2, 1.2], xlab: format!("t ({t_unit}s)"), ylab: "q / Q  (blue),  i / I0  (orange)".into(), curves: vec![
            Curve { name: "q", expr: Box::new(q_e), color: C_VEL, label: "charge q(t)" },
            Curve { name: "i", expr: Box::new(i_e), color: C_FORCE, label: "current i(t)" },
        ] })?;
    }
    tween(d, tr, 0.0, t_u, t0, dur)?;
    Ok(json!({"v0_v": v0, "l_h": l, "c_f": c, "q_c": q0, "i_max_a": i0, "omega_rad_s": om, "frequency_hz": f_hz, "period_s": per, "energy_j": u_tot, "t_total_s": t_tot, "time_unit": format!("{t_unit}s")}))
}
