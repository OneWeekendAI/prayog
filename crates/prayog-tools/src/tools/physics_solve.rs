//! `phys_solve`: a general motion solver. Integrates bodies under formula forces (or a preset system) at build
//! time with the RK4 helper, turns the path into tracker keyframes and draws the bodies in a `phys_world`.
//! The maths lives in `crate::physics::solver`; this file is the scene side.

use super::build::n;
use super::look25;
use super::physics::*;
use super::physics_look::{box_style, is_25d, put_block_shadow, put_contact_shadow, put_solid_wall, set_style, solid_block, sphere_body, P_SHADOW};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::sample_trace;
use crate::physics::solver::*;
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use crate::types::Coord;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub fn defs() -> Vec<ToolDef> {
    vec![tool!(
        "phys_solve",
        "physics",
        2,
        "General motion solver: integrates bodies under forces at build time (RK4) and animates them in a phys_world. `preset` is one of damped_spring, driven_spring, double_pendulum, coupled_masses, drag_projectile (SI defaults for every parameter), or give a custom system: `bodies` [{id, mass, pos, vel}], `forces` [{body, fx, fy}] as formulas of t, x, y, vx, vy, m, params and other bodies' `<id>_x` `<id>_y` `<id>_vx` `<id>_vy`, `params`, optional `energy` formula, and `sim_time`. Springs are drawn as zig-zags that follow the masses; spring presets also get an x(t) graph. Returns the tracker names `<id>_<body>_x|y|vx|vy` (world coordinates), `end`, `chain_start` (with fade_out), `energy_drift` when an energy is known, and each preset's own numbers (decay rate, steady amplitude and response_curve, normal modes, range ...).",
        SolveArgs,
        r#"{"preset":"damped_spring","id":"sol","m":1,"k":4,"c":0.4,"x0":1,"duration":8}"#,
        phys_solve
    )]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SolveBody {
    /// Body id: used in formulas as `<id>_x`, `<id>_y`, `<id>_vx`, `<id>_vy`.
    pub id: String,
    /// Mass in kg.
    pub mass: f64,
    /// Start position `[x, y]` in metres (world coordinates).
    pub pos: [f64; 2],
    /// Start velocity `[vx, vy]` in m/s (default `[0, 0]`).
    pub vel: Option<[f64; 2]>,
    /// Drawn diameter or width in metres (default `size` of the tool).
    pub size: Option<f64>,
    /// `ball` (default), `block`, `cart` or `spring_end`.
    pub kind: Option<String>,
    /// Palette role or hex.
    pub color: Option<String>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SolveForce {
    /// Id of the body this force acts on.
    pub body: String,
    /// x component of the force in N: an expression (default 0).
    pub fx: Option<String>,
    /// y component of the force in N (default 0).
    pub fy: Option<String>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SolveArgs {
    /// Prefix of everything created (default `sol`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `damped_spring`, `driven_spring`, `double_pendulum`, `coupled_masses` or `drag_projectile`. Omit for a custom system (`bodies`).
    pub preset: Option<String>,
    /// Reveal time (default: end of the timeline); the motion starts 0.8 s later.
    pub start: Option<f64>,
    /// Seconds the motion lasts on screen (default: real time, one physical second per second).
    pub duration: Option<f64>,
    /// Fade every object this tool created out over 0.45 s, ending when the motion ends (default false).
    pub fade_out: Option<bool>,
    /// Drawn body size in metres (ball diameter or block width; per-preset default).
    pub size: Option<f64>,
    /// Physical seconds to simulate (required for a custom system; per-preset default otherwise; drag_projectile runs to landing by default and is cut at sim_time if that comes first).
    pub sim_time: Option<f64>,
    /// RK4 step in physical seconds (default max(0.001, sim_time / 20000)).
    pub step: Option<f64>,
    /// Most keyframes per tracked quantity (default 400).
    pub max_keyframes: Option<usize>,
    // ---- custom system
    /// Custom system: the bodies (2D motion; a 1D system keeps y = 0 and fy = 0).
    pub bodies: Option<Vec<SolveBody>>,
    /// Custom system: one entry per body that feels a force.
    pub forces: Option<Vec<SolveForce>>,
    /// Custom system: named numbers usable in the formulas (k, c, g, F0, w ...).
    pub params: Option<BTreeMap<String, f64>>,
    /// Custom system: total energy as a formula (use `<id>_m` for a mass) so `energy_drift` can be reported.
    pub energy: Option<String>,
    // ---- springs (damped_spring, driven_spring), also coupled_masses and drag_projectile where noted
    /// Mass in kg (springs and projectile; default 1).
    pub m: Option<f64>,
    /// Spring constant in N/m (default 4).
    pub k: Option<f64>,
    /// Damping coefficient in kg/s (damped_spring default 0.2, driven_spring 0.2, coupled_masses 0); drag coefficient for drag_projectile (default 0.02).
    pub c: Option<f64>,
    /// Start displacement from equilibrium in metres (damped_spring default 1, driven_spring 0).
    pub x0: Option<f64>,
    /// Start velocity in m/s (default 0).
    pub v0: Option<f64>,
    /// Drive force amplitude F0 in N (driven_spring, default 1): the force is F0 cos(w t).
    pub f0: Option<f64>,
    /// Drive angular frequency in rad/s (driven_spring, default 1.5). Exposed as the tracker `<id>_w`.
    pub w: Option<f64>,
    /// Drive frequencies (rad/s) for the returned `response_curve` (default: 25 values from 0.4 to 1.6 times omega0).
    pub curve_freqs: Option<Vec<f64>>,
    /// x of the equilibrium position in metres (springs; default chosen to fit the world).
    pub x_eq: Option<f64>,
    /// Draw the x(t) graph for the spring presets (default true; skipped with a warning when there is no room).
    pub graph: Option<bool>,
    /// `[x, y, w, h]` of the graph axes (default: below the world).
    pub graph_rect: Option<[f64; 4]>,
    // ---- double pendulum
    /// Upper rod length in metres (default 1).
    pub l1: Option<f64>,
    /// Lower rod length in metres (default 1).
    pub l2: Option<f64>,
    /// Upper bob mass in kg (also coupled_masses, default 1).
    pub m1: Option<f64>,
    /// Lower bob mass in kg (also coupled_masses, default 1).
    pub m2: Option<f64>,
    /// Release angle of the upper rod from straight down, degrees (default about 114.6).
    pub theta1: Option<f64>,
    /// Release angle of the lower rod from straight down, degrees (default about 114.6).
    pub theta2: Option<f64>,
    /// Pivot `[x, y]` in metres (default: top centre of the world).
    pub pivot: Option<[f64; 2]>,
    // ---- coupled masses
    /// Wall spring constant in N/m (default 4).
    pub k1: Option<f64>,
    /// Middle spring constant in N/m (default 1).
    pub k2: Option<f64>,
    /// Right wall spring constant in N/m (default 4).
    pub k3: Option<f64>,
    /// Start displacement of mass 1 in metres (default 1).
    pub x1: Option<f64>,
    /// Start displacement of mass 2 in metres (default 0).
    pub x2: Option<f64>,
    /// Start velocity of mass 1 in m/s (default 0).
    pub v1: Option<f64>,
    /// Start velocity of mass 2 in m/s (default 0).
    pub v2: Option<f64>,
    // ---- drag projectile
    /// Launch speed in m/s (default 30).
    pub speed: Option<f64>,
    /// Launch angle in degrees, above 0 and below 90 (default 45).
    pub angle: Option<f64>,
    /// `quadratic` (default), `linear` or `none`.
    pub drag: Option<String>,
    /// Gravity in m/s^2 (double_pendulum and drag_projectile; default 9.81).
    pub g: Option<f64>,
    /// Draw the dashed path of the projectile (default true).
    pub trail: Option<bool>,
    /// x of the launch point in metres (default: world left edge + 0.8).
    pub launch_x: Option<f64>,
    /// Look: `2.5d` (default; inherits the world's `style`) draws balls as lit spheres and blocks as solid extruded boxes standing on the floor plane with soft contact shadows, springs as 3D steel coils, walls and ceilings as thick slabs, and glowing trails; `flat` draws plain outlines and zig-zag springs (no extra objects). Works with every preset and custom systems.
    pub style: Option<String>,
}

// ---------------------------------------------------------------------------------------------
// Pure part: solve and describe
// ---------------------------------------------------------------------------------------------

/// One body's sampled path: times and the four series x, y, vx, vy (relative to the layout offset).
pub(super) struct Track {
    pub(super) name: String,
    pub(super) t: Vec<f64>,
    pub(super) v: [Vec<f64>; 4],
}

pub(super) fn track(name: &str, rows: &Trace, f: &dyn Fn(&[f64]) -> [f64; 4]) -> Track {
    let mut v: [Vec<f64>; 4] = Default::default();
    let mut t = Vec::with_capacity(rows.len());
    for (tt, s) in rows {
        t.push(*tt);
        for (q, val) in f(s).iter().enumerate() {
            v[q].push(*val);
        }
    }
    Track { name: name.to_string(), t, v }
}

enum Kind {
    Spring { amp: f64, disp: Vec<(f64, f64)>, driven: bool, m: f64 },
    Pendulum { l1: f64, l2: f64 },
    Coupled { disp1: Vec<(f64, f64)>, disp2: Vec<(f64, f64)> },
    Projectile { range: f64, peak: f64, path: Vec<(f64, f64)> },
    Custom { bodies: Vec<SolveBody> },
}

struct Solved {
    kind: Kind,
    tracks: Vec<Track>,
    total: f64,
    drift: Option<f64>,
    data: Value,
}

fn pos(v: Option<f64>, d: f64, what: &str) -> Result<f64> {
    let x = v.unwrap_or(d);
    check_pos(x, what)?;
    Ok(x)
}

fn num(v: Option<f64>, d: f64, what: &str) -> Result<f64> {
    let x = v.unwrap_or(d);
    finite(x, what)?;
    Ok(x)
}

fn finite(v: f64, what: &str) -> Result<()> {
    if v.is_finite() {
        Ok(())
    } else {
        Err(ToolError(format!("{what} must be a finite number")))
    }
}

fn nonneg(v: Option<f64>, d: f64, what: &str) -> Result<f64> {
    let x = num(v, d, what)?;
    if x < 0.0 {
        return Err(ToolError(format!("{what} must be zero or positive")));
    }
    Ok(x)
}

const PRESETS: [&str; 5] = ["damped_spring", "driven_spring", "double_pendulum", "coupled_masses", "drag_projectile"];

/// Least-squares decay rate of the positive peaks of `x(t)` (None with fewer than three peaks).
fn measured_decay(xs: &[(f64, f64)]) -> Option<f64> {
    let peaks: Vec<(f64, f64)> = xs.windows(3).filter(|w| w[1].1 > w[0].1 && w[1].1 >= w[2].1 && w[1].1 > 0.0).map(|w| (w[1].0, w[1].1.ln())).collect();
    if peaks.len() < 3 {
        return None;
    }
    let nn = peaks.len() as f64;
    let (st, sy) = peaks.iter().fold((0.0, 0.0), |a, p| (a.0 + p.0, a.1 + p.1));
    let (mt, my) = (st / nn, sy / nn);
    let num: f64 = peaks.iter().map(|p| (p.0 - mt) * (p.1 - my)).sum();
    let den: f64 = peaks.iter().map(|p| (p.0 - mt).powi(2)).sum();
    if den <= 0.0 {
        None
    } else {
        Some(-num / den)
    }
}

fn pick_step(a: &SolveArgs, sim: f64) -> Result<f64> {
    let step = a.step.unwrap_or_else(|| 0.001f64.max(sim / 20000.0));
    check_pos(step, "step")?;
    if sim / step > 5.0e6 {
        return Err(ToolError(format!("{} steps is too many (limit 5000000): raise `step` or lower `sim_time`", (sim / step).ceil())));
    }
    Ok(step)
}

fn pick_sim(a: &SolveArgs, default: f64) -> Result<f64> {
    let sim = a.sim_time.unwrap_or(default);
    check_pos(sim, "sim_time")?;
    Ok(sim)
}

fn solve(a: &SolveArgs) -> Result<Solved> {
    match (&a.preset, &a.bodies) {
        (Some(_), Some(_)) => return Err(ToolError("give `preset` or `bodies`, not both".into())),
        (None, None) => return Err(ToolError(format!("give a `preset` ({}) or a custom system with `bodies`", PRESETS.join(", ")))),
        _ => {}
    }
    if a.preset.is_some() && (a.forces.is_some() || a.params.is_some() || a.energy.is_some()) {
        return Err(ToolError("`forces`, `params` and `energy` belong to a custom system; a preset fills them itself".into()));
    }
    let tau = std::f64::consts::TAU;
    match a.preset.as_deref() {
        Some("damped_spring") | Some("driven_spring") => {
            let driven = a.preset.as_deref() == Some("driven_spring");
            let d = if driven { SpringParams::driven_default() } else { SpringParams::default() };
            let p = SpringParams {
                m: pos(a.m, d.m, "m")?,
                k: pos(a.k, d.k, "k")?,
                c: nonneg(a.c, d.c, "c")?,
                x0: num(a.x0, d.x0, "x0")?,
                v0: num(a.v0, d.v0, "v0")?,
                f0: if driven { num(a.f0, d.f0, "f0")? } else { 0.0 },
                w: if driven { pos(a.w, d.w, "w")? } else { d.w },
            };
            let mut default_sim = 5.0 * tau / p.omega0();
            if driven {
                default_sim = 8.0 * tau / p.omega0().min(p.w);
                if p.decay_rate() > 0.0 {
                    default_sim = default_sim.max((4.0 / p.decay_rate()).min(40.0 * tau / p.omega0()));
                }
            }
            let sim = pick_sim(a, default_sim)?;
            let step = pick_step(a, sim)?;
            let rows = if driven { driven_spring(&p, sim, step).rows } else { damped_spring(&p, sim, step) };
            let disp: Vec<(f64, f64)> = rows.iter().map(|r| (r.0, r.1[0])).collect();
            let amp = disp.iter().map(|r| r.1.abs()).fold(0.0, f64::max).max(1e-6);
            let tr = track("m", &rows, &|s| [s[0], 0.0, s[1], 0.0]);
            let mut data = json!({"omega0": r6(p.omega0()), "zeta": r6(p.zeta()), "omega_d": r6(p.omega_d()), "decay_rate": r6(p.decay_rate()), "quality": if p.c > 0.0 { json!(r6(p.quality())) } else { Value::Null }, "m": p.m, "k": p.k, "c": p.c});
            let mut drift = None;
            if driven {
                let freqs: Vec<f64> = match &a.curve_freqs {
                    Some(f) if !f.is_empty() => {
                        for &w in f {
                            check_pos(w, "curve_freqs entry")?;
                        }
                        f.clone()
                    }
                    Some(_) => return Err(ToolError("curve_freqs must not be empty".into())),
                    None => (0..25).map(|i| p.omega0() * (0.4 + 1.2 * i as f64 / 24.0)).collect(),
                };
                let measured = measure_steady_amplitude(&p, p.w);
                let curve: Vec<Value> = response_curve(&p, &freqs).iter().map(|(w, am)| json!([r6(*w), r6(*am)])).collect();
                data["drive_w"] = json!(p.w);
                data["f0"] = json!(p.f0);
                data["steady_amplitude_measured"] = json!(r6(measured));
                data["steady_amplitude_closed"] = json!(r6(p.steady_amplitude()));
                data["resonance_freq"] = p.resonance_freq().map_or(Value::Null, |v| json!(r6(v)));
                data["response_curve"] = Value::Array(curve);
            } else {
                data["decay_rate_measured"] = measured_decay(&disp).map_or(Value::Null, |v| json!(r6(v)));
                data["period_damped"] = if p.omega_d() > 0.0 { json!(r6(tau / p.omega_d())) } else { Value::Null };
                if p.c == 0.0 {
                    let e = |s: &[f64]| 0.5 * p.m * s[1] * s[1] + 0.5 * p.k * s[0] * s[0];
                    let e0 = e(&rows[0].1).max(1e-12);
                    drift = Some(rows.iter().map(|r| (e(&r.1) - e0).abs()).fold(0.0, f64::max) / e0);
                }
            }
            let total = rows.last().map_or(sim, |r| r.0);
            Ok(Solved { kind: Kind::Spring { amp, disp, driven, m: p.m }, tracks: vec![tr], total, drift, data })
        }
        Some("double_pendulum") => {
            let d = DoublePendulumParams::default();
            let ang = |v: Option<f64>, def: f64, what: &str| -> Result<f64> { num(v.map(f64::to_radians), def, what) };
            let p = DoublePendulumParams {
                l1: pos(a.l1, d.l1, "l1")?,
                l2: pos(a.l2, d.l2, "l2")?,
                m1: pos(a.m1, d.m1, "m1")?,
                m2: pos(a.m2, d.m2, "m2")?,
                g: pos(a.g, d.g, "g")?,
                th1: ang(a.theta1, d.th1, "theta1")?,
                th2: ang(a.theta2, d.th2, "theta2")?,
            };
            let sim = pick_sim(a, 10.0)?;
            let step = pick_step(a, sim)?;
            let (rows, drift) = double_pendulum(&p, sim, step);
            if rows.iter().any(|r| r.1.iter().any(|v| !v.is_finite())) {
                return Err(ToolError("the pendulum solution became non-finite; try a smaller step".into()));
            }
            // relative to the pivot: x = l sin(th), y = -l cos(th)
            let b1 = track("b1", &rows, &|s| [p.l1 * s[0].sin(), -p.l1 * s[0].cos(), p.l1 * s[2] * s[0].cos(), p.l1 * s[2] * s[0].sin()]);
            let b2 = track("b2", &rows, &|s| {
                [
                    p.l1 * s[0].sin() + p.l2 * s[1].sin(),
                    -p.l1 * s[0].cos() - p.l2 * s[1].cos(),
                    p.l1 * s[2] * s[0].cos() + p.l2 * s[3] * s[1].cos(),
                    p.l1 * s[2] * s[0].sin() + p.l2 * s[3] * s[1].sin(),
                ]
            });
            let e0 = p.energy(&rows[0].1);
            let data = json!({"l1": p.l1, "l2": p.l2, "m1": p.m1, "m2": p.m2, "theta1_rad": r6(p.th1), "theta2_rad": r6(p.th2), "g": p.g, "total_energy": r6(e0)});
            let total = rows.last().map_or(sim, |r| r.0);
            Ok(Solved { kind: Kind::Pendulum { l1: p.l1, l2: p.l2 }, tracks: vec![b1, b2], total, drift: Some(drift), data })
        }
        Some("coupled_masses") => {
            let d = CoupledParams::default();
            let p = CoupledParams {
                m1: pos(a.m1, d.m1, "m1")?,
                m2: pos(a.m2, d.m2, "m2")?,
                k1: pos(a.k1, d.k1, "k1")?,
                k2: pos(a.k2, d.k2, "k2")?,
                k3: pos(a.k3, d.k3, "k3")?,
                c: nonneg(a.c, d.c, "c")?,
                x1: num(a.x1, d.x1, "x1")?,
                x2: num(a.x2, d.x2, "x2")?,
                v1: num(a.v1, d.v1, "v1")?,
                v2: num(a.v2, d.v2, "v2")?,
            };
            let (lo, hi) = p.mode_freqs();
            let sim = pick_sim(a, if lo > 0.0 { 5.0 * tau / lo } else { 10.0 })?;
            let step = pick_step(a, sim)?;
            let rows = coupled_masses(&p, sim, step);
            let t1 = track("m1", &rows, &|s| [s[0], 0.0, s[2], 0.0]);
            let t2 = track("m2", &rows, &|s| [s[1], 0.0, s[3], 0.0]);
            let mut drift = None;
            if p.c == 0.0 {
                let e = |s: &[f64]| {
                    0.5 * p.m1 * s[2] * s[2] + 0.5 * p.m2 * s[3] * s[3] + 0.5 * p.k1 * s[0] * s[0] + 0.5 * p.k2 * (s[0] - s[1]).powi(2) + 0.5 * p.k3 * s[1] * s[1]
                };
                let e0 = e(&rows[0].1).max(1e-12);
                drift = Some(rows.iter().map(|r| (e(&r.1) - e0).abs()).fold(0.0, f64::max) / e0);
            }
            let data = json!({"mode_low": r6(lo), "mode_high": r6(hi), "mode_freqs": [r6(lo), r6(hi)], "k1": p.k1, "k2": p.k2, "k3": p.k3, "m1": p.m1, "m2": p.m2, "c": p.c});
            let disp1 = rows.iter().map(|r| (r.0, r.1[0])).collect();
            let disp2 = rows.iter().map(|r| (r.0, r.1[1])).collect();
            let total = rows.last().map_or(sim, |r| r.0);
            Ok(Solved { kind: Kind::Coupled { disp1, disp2 }, tracks: vec![t1, t2], total, drift, data })
        }
        Some("drag_projectile") => {
            let d = ProjectileParams::default();
            let angle = num(a.angle, d.angle_deg, "angle")?;
            if !(angle > 0.0 && angle < 90.0) {
                return Err(ToolError("angle is the launch angle in degrees, above 0 and below 90".into()));
            }
            let model = match a.drag.as_deref().unwrap_or("quadratic") {
                "quadratic" => DragModel::Quadratic,
                "linear" => DragModel::Linear,
                "none" => DragModel::None,
                o => return Err(ToolError(format!("unknown drag `{o}` (quadratic, linear or none)"))),
            };
            let p = ProjectileParams { v0: pos(a.speed, d.v0, "speed")?, angle_deg: angle, g: pos(a.g, d.g, "g")?, m: pos(a.m, d.m, "m")?, c: nonneg(a.c, d.c, "c")?, model };
            let step = a.step.unwrap_or(0.001);
            check_pos(step, "step")?;
            let mut r = drag_projectile(&p, step);
            let mut total = r.flight_time;
            if let Some(st) = a.sim_time {
                check_pos(st, "sim_time")?;
                if st < r.flight_time {
                    // cut the flight at sim_time (interpolating the last sample); the landing numbers stay those of the full flight
                    let k = r.rows.iter().position(|row| row.0 >= st).unwrap_or(r.rows.len() - 1);
                    if k > 0 {
                        let (t0, s0) = r.rows[k - 1].clone();
                        let (t1, s1) = r.rows[k].clone();
                        let u = if t1 > t0 { (st - t0) / (t1 - t0) } else { 1.0 };
                        let cut: Vec<f64> = s0.iter().zip(&s1).map(|(x, y)| x + (y - x) * u).collect();
                        r.rows.truncate(k);
                        r.rows.push((st, cut));
                        total = st;
                    }
                }
            }
            let (vr, vh, vt) = p.vacuum();
            let tr = track("ball", &r.rows, &|s| [s[0], s[1], s[2], s[3]]);
            let path: Vec<(f64, f64)> = r.rows.iter().map(|row| (row.1[0], row.1[1])).collect();
            let data = json!({"range": r6(r.range), "peak_height": r6(r.peak_height), "flight_time": r6(r.flight_time), "vacuum_range": r6(vr), "vacuum_peak_height": r6(vh), "vacuum_flight_time": r6(vt), "drag": a.drag.clone().unwrap_or_else(|| "quadratic".into())});
            let drift = if model == DragModel::None || p.c == 0.0 {
                let e = |s: &[f64]| 0.5 * p.m * (s[2] * s[2] + s[3] * s[3]) + p.m * p.g * s[1];
                let e0 = e(&r.rows[0].1).max(1e-12);
                Some(r.rows.iter().map(|row| (e(&row.1) - e0).abs()).fold(0.0, f64::max) / e0)
            } else {
                None
            };
            Ok(Solved { kind: Kind::Projectile { range: r.range, peak: r.peak_height, path }, tracks: vec![tr], total, drift, data })
        }
        Some(o) => Err(ToolError(format!("unknown preset `{o}` ({}); omit it and give `bodies` for a custom system", PRESETS.join(", ")))),
        None => {
            let bodies = a.bodies.clone().unwrap_or_default();
            let sim = a.sim_time.ok_or_else(|| ToolError("a custom system needs `sim_time` (physical seconds to simulate)".into()))?;
            check_pos(sim, "sim_time")?;
            let step = pick_step(a, sim)?;
            let specs: Vec<BodySpec> = bodies.iter().map(|b| BodySpec { id: b.id.clone(), mass: b.mass, pos: b.pos, vel: b.vel.unwrap_or([0.0, 0.0]) }).collect();
            let forces: Vec<ForceSpec> = a
                .forces
                .iter()
                .flatten()
                .map(|f| ForceSpec { body: f.body.clone(), fx: f.fx.clone().unwrap_or_else(|| "0".into()), fy: f.fy.clone().unwrap_or_else(|| "0".into()) })
                .collect();
            let params: Vec<(String, f64)> = a.params.iter().flatten().map(|(k, v)| (k.clone(), *v)).collect();
            let sol = solve_custom(&specs, &forces, &params, a.energy.as_deref(), sim, step).map_err(ToolError)?;
            let tracks: Vec<Track> = bodies
                .iter()
                .enumerate()
                .map(|(i, b)| track(&b.id, &sol.rows, &|s| [s[4 * i], s[4 * i + 1], s[4 * i + 2], s[4 * i + 3]]))
                .collect();
            let total = sol.rows.last().map_or(sim, |r| r.0);
            Ok(Solved { kind: Kind::Custom { bodies }, tracks, total, drift: sol.energy_drift, data: json!({"step": step}) })
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Scene part
// ---------------------------------------------------------------------------------------------

/// Write each body's four series as tracker keyframes. Returns tracker names and the largest keyframe count.
pub(super) fn emit(d: &mut Doc, id: &str, tracks: &[Track], t0: f64, slow: f64, budget: usize) -> Result<(Vec<String>, usize)> {
    let mut names = vec![];
    let mut nk = 0;
    for tr in tracks {
        for (q, qn) in ["x", "y", "vx", "vy"].iter().enumerate() {
            let name = format!("{id}_{}_{qn}", tr.name);
            if d.scene.get("trackers").and_then(|t| t.get(&name)).is_some() {
                return Err(ToolError(format!("tracker `{name}` already exists (use another id)")));
            }
            let ser: Vec<(f64, f64)> = tr.t.iter().copied().zip(tr.v[q].iter().copied()).collect();
            let lo = ser.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
            let hi = ser.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
            if hi - lo < 1e-12 {
                ensure_tracker(d, &name, ser[0].1)?;
            } else {
                let k = sample_trace(&ser, budget);
                nk = nk.max(k.len());
                for w in k.windows(2) {
                    tween(d, &name, w[0].1, w[1].1, t0 + w[0].0 * slow, (w[1].0 - w[0].0) * slow)?;
                }
            }
            names.push(name);
        }
    }
    Ok((names, nk))
}

pub(super) fn shift(tr: &mut Track, dx: f64, dy: f64) {
    for v in tr.v[0].iter_mut() {
        *v += dx;
    }
    for v in tr.v[1].iter_mut() {
        *v += dy;
    }
}

/// Zig-zag spring between two x expressions at height `y`.
#[allow(clippy::too_many_arguments)]
pub(super) fn zigzag(d: &mut Doc, id: &str, wid: &str, x0: &str, x1: &str, y: f64, amp: f64, coils: usize) -> Result<()> {
    fresh_check(d, id)?;
    let verts = coils * 2;
    let mut pts: Vec<[String; 2]> = vec![[x0.to_string(), n(y)]];
    for j in 1..=verts {
        let f = j as f64 / (verts + 1) as f64;
        let sg = if j % 2 == 1 { 1.0 } else { -1.0 };
        pts.push([format!("({x0})+(({x1})-({x0}))*{}", n(f)), n(y + sg * amp)]);
    }
    pts.push([x1.to_string(), n(y)]);
    put(d, json!({"id": id, "label": "spring", "type": "polyline", "on": wid, "points": pts, "closed": false, "color": C_MUTED, "width": 3}));
    Ok(())
}

pub(super) fn trk(id: &str, body: &str, q: &str) -> String {
    format!("{id}_{body}_{q}")
}

#[allow(clippy::too_many_arguments)]
pub(super) fn body(d: &mut Doc, id: &str, wid: &str, kind: &str, x: Coord, y: Coord, size: f64, label: Option<String>, color: Option<String>, start: f64) -> Result<()> {
    make_body(d, &BodyArgs { id: id.to_string(), kind: Some(kind.to_string()), world: Some(wid.to_string()), x: Some(x), y: Some(y), size: Some(size), label, color, start: Some(start), reveal: Some(true), style: None })
}

/// A body in the chosen look. Flat: the plain `body`. 2.5D: balls are lit spheres, blocks solid boxes with a floor shadow (when the world has
/// a ground at y = 0), carts and hooks raised shapes. `xe` and `ye` are the centre expressions in metres.
#[allow(clippy::too_many_arguments)]
fn body_look(d: &mut Doc, created: &mut Vec<String>, id: &str, wid: &str, w: &World, look: bool, kind: &str, xe: Coord, ye: Coord, size: f64, label: Option<String>, color: Option<String>, start: f64) -> Result<()> {
    if !look {
        return body(d, id, wid, kind, xe, ye, size, label, color, start);
    }
    let col = color_of(&color, d, C_BODY)?;
    let ground = w.y[0] >= 0.0;
    let h = body_height_in(kind, size, w);
    let xs = match &xe {
        Coord::Expr(e) => e.clone(),
        Coord::Num(v) => n(*v),
        #[allow(unreachable_patterns)]
        _ => "0".into(),
    };
    let ys = match &ye {
        Coord::Expr(e) => e.clone(),
        Coord::Num(v) => n(*v),
        #[allow(unreachable_patterns)]
        _ => "0".into(),
    };
    let solid = matches!(kind, "block" | "spring_end");
    if ground {
        let sid = format!("{id}_shadow");
        if solid {
            put_block_shadow(d, &sid, wid, w, &xs, size, 0.0, start, created)?;
        } else {
            let height = format!("({ys})-{}", n(h / 2.0));
            put_contact_shadow(d, &sid, w, &xs, &height, body_left_reach(kind, size) * 0.9, (w.y[1] - w.y[0]).max(1.0) * 0.6)?;
            reveal(d, &sid, start, 0.5, true);
            created.push(sid);
        }
    }
    let styled = matches!(kind, "ball" | "block" | "spring_end");
    make_body(d, &BodyArgs { id: id.to_string(), kind: Some(kind.to_string()), world: Some(wid.to_string()), x: Some(xe), y: Some(ye), size: Some(size), label, color, start: Some(start), reveal: Some(true), style: styled.then(|| "none".to_string()) })?;
    match kind {
        "ball" => sphere_body(d, id, wid, w, (size * w.sx / 2.0).clamp(5.0, 60.0), &col)?,
        "block" | "spring_end" => solid_block(d, id, wid, w, size, h / 2.0, &col)?,
        _ => set_style(d, id, box_style()),
    }
    Ok(())
}

fn phys_solve(s: &mut Session, a: SolveArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "sol".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    if let Some(dd) = a.duration {
        check_pos(dd, "duration")?;
    }
    let budget = a.max_keyframes.unwrap_or(400).clamp(8, 5000);
    let mut sv = solve(&a)?;
    let mut warns: Vec<String> = vec![];
    let mut created: Vec<String> = vec![];
    let mut data = json!({});
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let look = is_25d(&w, &a.style)?;
        let pxl = look25::Px { sx: w.sx, sy: w.sy };
        fresh_check(d, &id)?;
        let start = default_start(d, a.start);
        let t0 = start + 0.8;
        let slow = a.duration.map_or(1.0, |dd| dd / sv.total);
        check_pos(slow, "duration")?;
        let end = t0 + sv.total * slow;
        let mut extra_trackers: Vec<String> = vec![];
        let mut x_eq = Value::Null;
        match &sv.kind {
            Kind::Spring { amp, disp, driven, m } => {
                let (amp, driven, m) = (*amp, *driven, *m);
                let bw = pos(a.size, 0.8, "size")?;
                let bh = body_height_in("block", bw, &w);
                let ym = bh / 2.0;
                let wall = w.x[0] + 0.4;
                let xeq = a.x_eq.unwrap_or(wall + amp + bw / 2.0 + 1.8);
                if xeq - amp - bw / 2.0 < wall + 0.5 {
                    return Err(ToolError(format!("the block would hit the wall: x_eq - amplitude - half width = {} m but the wall is at {} m (move x_eq right or reduce the amplitude)", n(xeq - amp - bw / 2.0), n(wall))));
                }
                if xeq + amp + bw / 2.0 > w.x[1] {
                    return Err(ToolError("the block would leave the world on the right (enlarge x_max, reduce the amplitude or the start displacement)".into()));
                }
                x_eq = json!(xeq);
                shift(&mut sv.tracks[0], xeq, ym);
                let (names, nk) = emit(d, &id, &sv.tracks, t0, slow, budget)?;
                extra_trackers.extend(names);
                data["keyframes"] = json!(nk);
                let xb = trk(&id, "m", "x");
                // wall, spring, equilibrium marker, block
                let wl = format!("{id}_wall");
                fresh_check(d, &wl)?;
                if look {
                    put_solid_wall(d, &wl, &wid, &w, wall, 0.0, (bh * w.sy * 2.1).max(90.0), start, &mut created)?;
                } else {
                    put(d, seg_obj(&wl, &wid, [n(wall), n(0.0)], [n(wall), n(bh + 0.4)], C_GROUND, 6.0, false));
                    reveal(d, &wl, start, 0.5, false);
                }
                let sp = format!("{id}_spring");
                if look {
                    let r_px = (bh * w.sy * 0.44).clamp(16.0, 52.0);
                    for p in look25::put_all(d, look25::spring_coil(&sp, &wid, pxl, &n(wall + pxl.x(17.0)), &format!("({xb})-{}", n(bw / 2.0)), ym, 9, r_px))? {
                        reveal(d, &p, start, 0.5, false);
                        if p != sp {
                            created.push(p);
                        }
                    }
                } else {
                    zigzag(d, &sp, &wid, &n(wall), &format!("({xb})-{}", n(bw / 2.0)), ym, (bh * 0.35).max(0.12), 8)?;
                    reveal(d, &sp, start, 0.5, false);
                }
                let eq = format!("{id}_eq");
                fresh_check(d, &eq)?;
                let mut eqo = seg_obj(&eq, &wid, [n(xeq), n(-0.2)], [n(xeq), n(if look { bh * 0.9 } else { bh + 0.5 })], C_MUTED, 2.0, false);
                eqo["dash"] = json!([6, 6]);
                put(d, eqo);
                reveal(d, &eq, start, 0.5, false);
                let bid = format!("{id}_m");
                body_look(d, &mut created, &bid, &wid, &w, look, "block", Coord::Expr(xb.clone()), Coord::Num(ym), bw, Some(format!("m = {} kg", r3(m))), None, start)?;
                created.extend([wl, sp, eq, bid]);
                if driven {
                    let wt = format!("{id}_w");
                    ensure_tracker(d, &wt, a.w.unwrap_or(1.5))?;
                    extra_trackers.push(wt);
                }
                // x(t) graph: the full curve is drawn, a dot rides on it
                if a.graph.unwrap_or(true) {
                    let gr = a.graph_rect.or_else(|| {
                        let y = w.rect[1] + w.rect[3] + 70.0;
                        let vh = d.scene.pointer("/viewport/h").and_then(Value::as_f64).unwrap_or(720.0);
                        if vh - y - 40.0 < 120.0 {
                            None
                        } else {
                            Some([w.rect[0], y, w.rect[2], vh - y - 40.0])
                        }
                    });
                    match gr {
                        None => warns.push("no room for the x(t) graph below the world: pass graph_rect [x, y, w, h], make the world shorter, or set graph:false".into()),
                        Some(gr) => {
                            let gid = format!("{id}_graph");
                            let (cur, dot, tt) = (format!("{id}_xt"), format!("{id}_xt_dot"), format!("{id}_t"));
                            for i in [&gid, &cur, &dot] {
                                fresh_check(d, i)?;
                            }
                            let ya = amp * 1.3;
                            let tmax = sv.total;
                            put(d, json!({"id": gid, "label": "x(t) graph", "type": "axes", "x_range": [0, r6(tmax), nice_step(tmax / 6.0)], "y_range": [r6(-ya), r6(ya), nice_step(ya)], "rect": gr, "show": true, "tick_format": "decimal"}));
                            reveal(d, &gid, start, 0.6, false);
                            let pts: Vec<[String; 2]> = sample_trace(disp, 240).iter().map(|p| [n(p.0), n(p.1)]).collect();
                            put(d, json!({"id": cur, "label": "x(t)", "type": "polyline", "on": gid, "points": pts, "closed": false, "color": C_BODY, "width": 3}));
                            reveal(d, &cur, start, 0.8, false);
                            ensure_tracker(d, &tt, 0.0)?;
                            tween(d, &tt, 0.0, tmax, t0, tmax * slow)?;
                            put(d, json!({"id": dot, "type": "point", "on": gid, "x": tt, "y": format!("({xb})-({})", n(xeq)), "radius": 6, "color": C_BODY}));
                            reveal(d, &dot, start, 0.5, true);
                            extra_trackers.push(tt);
                            created.extend([gid, cur, dot]);
                        }
                    }
                }
            }
            Kind::Pendulum { l1, l2 } => {
                let (l1, l2) = (*l1, *l2);
                let reach = l1 + l2;
                let pivot = a.pivot.unwrap_or([(w.x[0] + w.x[1]) / 2.0, w.y[1] - 0.3]);
                if pivot[1] - reach < w.y[0] - 1e-9 {
                    return Err(ToolError(format!("the pendulum can swing below the world (pivot y {} - total length {} < {} m): enlarge y_max, lower y_min or shorten the rods", n(pivot[1]), n(reach), n(w.y[0]))));
                }
                if pivot[1] + 1e-9 > w.y[1] + 0.3 || pivot[0] - reach < w.x[0] - 1e-9 || pivot[0] + reach > w.x[1] + 1e-9 {
                    return Err(ToolError("the pendulum can swing outside the world: widen the world, shorten the rods or move the pivot".into()));
                }
                for tr in sv.tracks.iter_mut() {
                    shift(tr, pivot[0], pivot[1]);
                }
                let (names, nk) = emit(d, &id, &sv.tracks, t0, slow, budget)?;
                extra_trackers.extend(names);
                data["keyframes"] = json!(nk);
                let (ceil, r1, r2, pv) = (format!("{id}_ceiling"), format!("{id}_rod1"), format!("{id}_rod2"), format!("{id}_pivot"));
                for i in [&ceil, &r1, &r2, &pv] {
                    fresh_check(d, i)?;
                }
                let (px, py) = (n(pivot[0]), n(pivot[1]));
                put(d, seg_obj(&ceil, &wid, [n(pivot[0] - 0.8), n(pivot[1] + 0.05)], [n(pivot[0] + 0.8), n(pivot[1] + 0.05)], C_GROUND, 5.0, false));
                put(d, seg_obj(&r1, &wid, [px.clone(), py.clone()], [trk(&id, "b1", "x"), trk(&id, "b1", "y")], C_MUTED, 3.0, false));
                put(d, seg_obj(&r2, &wid, [trk(&id, "b1", "x"), trk(&id, "b1", "y")], [trk(&id, "b2", "x"), trk(&id, "b2", "y")], C_MUTED, 3.0, false));
                put(d, json!({"id": pv, "type": "point", "on": wid, "x": px, "y": py, "radius": 5, "color": C_MUTED}));
                if look {
                    // steel rods with a soft shadow, a slab ceiling over the pivot and the glowing path of the lower bob
                    for r in [&r1, &r2] {
                        if let Some(o) = d.objects_mut().iter_mut().find(|o| o["id"] == r.as_str()) {
                            o["color"] = json!("#b8c4dc");
                            o["width"] = json!(4);
                        }
                        set_style(d, r, json!({"shadow": {"dx": 3, "dy": 5, "blur": 6, "color": P_SHADOW, "opacity": 0.5}}));
                    }
                    let cparts = look25::solid_box(&format!("{id}_ceiling_box"), &wid, pxl, pivot[0], pivot[1] + 0.05, 1.6 * w.sx, 16.0, 46.0, "#8c7a6b");
                    for p in look25::put_all(d, cparts)? {
                        reveal(d, &p, start, 0.5, false);
                        created.push(p);
                    }
                    if let Some(t2) = sv.tracks.get(1) {
                        let pts: Vec<[String; 2]> = sample_trace(&t2.v[0].iter().copied().zip(t2.v[1].iter().copied()).collect::<Vec<_>>(), 240).iter().map(|p| [n(p.0), n(p.1)]).collect();
                        let tid = format!("{id}_trail");
                        fresh_check(d, &tid)?;
                        put(d, json!({"id": tid, "label": "path of the lower bob", "type": "polyline", "on": wid, "points": pts, "closed": false, "color": "#e06c75", "width": 2, "opacity": "0.55",
                            "style": {"shadow": {"dx": 0, "dy": 0, "blur": 10, "color": "#e06c75", "opacity": 0.8}}}));
                        reveal(d, &tid, start, 0.8, false);
                        created.push(tid);
                    }
                }
                for i in [&ceil, &r1, &r2] {
                    reveal(d, i, start, 0.5, false);
                }
                reveal(d, &pv, start, 0.5, true);
                created.extend([ceil, r1, r2, pv]);
                let size = pos(a.size, 0.3, "size")?;
                for (nm, col) in [("b1", None), ("b2", Some("#e06c75".to_string()))] {
                    let bid = format!("{id}_{nm}");
                    body_look(d, &mut created, &bid, &wid, &w, look, "ball", Coord::Expr(trk(&id, nm, "x")), Coord::Expr(trk(&id, nm, "y")), size, None, col, start)?;
                    created.push(bid);
                }
                data["pivot"] = json!(pivot);
            }
            Kind::Coupled { disp1, disp2 } => {
                let bw = pos(a.size, 0.6, "size")?;
                let bh = body_height_in("block", bw, &w);
                let ym = bh / 2.0;
                let (wl, wr) = (w.x[0] + 0.4, w.x[1] - 0.4);
                let sp = (wr - wl) / 3.0;
                if sp - bw < 1.0 {
                    return Err(ToolError("the world is too narrow for two masses and three springs: widen it or reduce `size`".into()));
                }
                let (e1, e2) = (wl + sp, wl + 2.0 * sp);
                for (x1, x2) in disp1.iter().zip(disp2) {
                    let (l1, l2) = (e1 + x1.1, e2 + x2.1);
                    if l1 - bw / 2.0 < wl + 0.2 || l2 + bw / 2.0 > wr - 0.2 || l2 - l1 - bw < 0.1 {
                        return Err(ToolError("the amplitude is too large: the masses would hit a wall or each other (reduce x1, x2 or v1, v2)".into()));
                    }
                }
                x_eq = json!([r6(e1), r6(e2)]);
                shift(&mut sv.tracks[0], e1, ym);
                shift(&mut sv.tracks[1], e2, ym);
                let (names, nk) = emit(d, &id, &sv.tracks, t0, slow, budget)?;
                extra_trackers.extend(names);
                data["keyframes"] = json!(nk);
                let (x1, x2) = (trk(&id, "m1", "x"), trk(&id, "m2", "x"));
                for (nm, xw) in [("wall_l", wl), ("wall_r", wr)] {
                    let o = format!("{id}_{nm}");
                    fresh_check(d, &o)?;
                    if look {
                        put_solid_wall(d, &o, &wid, &w, xw, 0.0, (bh * w.sy * 2.1).max(90.0), start, &mut created)?;
                    } else {
                        put(d, seg_obj(&o, &wid, [n(xw), n(0.0)], [n(xw), n(bh + 0.4)], C_GROUND, 6.0, false));
                        reveal(d, &o, start, 0.5, false);
                        created.push(o);
                    }
                }
                let hb = n(bw / 2.0);
                let inset = if look { pxl.x(17.0) } else { 0.0 };
                let springs = [
                    ("spring1", n(wl + inset), format!("({x1})-{hb}")),
                    ("spring2", format!("({x1})+{hb}"), format!("({x2})-{hb}")),
                    ("spring3", format!("({x2})+{hb}"), n(wr - inset)),
                ];
                for (nm, a0, a1) in springs {
                    let o = format!("{id}_{nm}");
                    if look {
                        let r_px = (bh * w.sy * 0.44).clamp(14.0, 46.0);
                        for p in look25::put_all(d, look25::spring_coil(&o, &wid, pxl, &a0, &a1, ym, 7, r_px))? {
                            reveal(d, &p, start, 0.5, false);
                            if p != o {
                                created.push(p);
                            }
                        }
                    } else {
                        zigzag(d, &o, &wid, &a0, &a1, ym, (bh * 0.3).max(0.1), 6)?;
                        reveal(d, &o, start, 0.5, false);
                    }
                    created.push(o);
                }
                for nm in ["m1", "m2"] {
                    let bid = format!("{id}_{nm}");
                    let col = if nm == "m2" { Some("#e06c75".to_string()) } else { None };
                    body_look(d, &mut created, &bid, &wid, &w, look, "block", Coord::Expr(trk(&id, nm, "x")), Coord::Num(ym), bw, None, col, start)?;
                    created.push(bid);
                }
            }
            Kind::Projectile { range, peak, path } => {
                let size = pos(a.size, 0.4, "size")?;
                let lx = a.launch_x.unwrap_or(w.x[0] + 0.8);
                let y0 = size / 2.0;
                if lx + range + size / 2.0 > w.x[1] {
                    return Err(ToolError(format!("the projectile lands at x = {} m, beyond the world edge {} m: enlarge x_max, lower the speed or move launch_x left", n(lx + range), n(w.x[1]))));
                }
                if peak + y0 + size / 2.0 > w.y[1] {
                    return Err(ToolError(format!("the projectile climbs to y = {} m, above the world top {} m: enlarge y_max or lower the speed", n(peak + y0), n(w.y[1]))));
                }
                shift(&mut sv.tracks[0], lx, y0);
                let (names, nk) = emit(d, &id, &sv.tracks, t0, slow, budget)?;
                extra_trackers.extend(names);
                data["keyframes"] = json!(nk);
                if a.trail.unwrap_or(true) {
                    let tr = format!("{id}_trail");
                    fresh_check(d, &tr)?;
                    let pts: Vec<[String; 2]> = sample_trace(&path.iter().map(|p| p.0).zip(path.iter().map(|p| p.1)).collect::<Vec<_>>(), 200).iter().map(|p| [n(lx + p.0), n(y0 + p.1)]).collect();
                    let mut tro = json!({"id": tr, "label": "path", "type": "polyline", "on": wid, "points": pts, "closed": false, "color": C_MUTED, "width": 2, "dash": [6, 6]});
                    if look {
                        tro["color"] = json!(C_BODY);
                        tro["width"] = json!(3);
                        tro["style"] = json!({"shadow": {"dx": 0, "dy": 0, "blur": 10, "color": C_BODY, "opacity": 0.8}});
                    }
                    put(d, tro);
                    reveal(d, &tr, start, 0.6, false);
                    created.push(tr);
                }
                let bid = format!("{id}_ball");
                body_look(d, &mut created, &bid, &wid, &w, look, "ball", Coord::Expr(trk(&id, "ball", "x")), Coord::Expr(trk(&id, "ball", "y")), size, None, None, start)?;
                created.push(bid);
                data["launch"] = json!([lx, y0]);
            }
            Kind::Custom { bodies } => {
                for b in bodies {
                    let size = b.size.or(a.size).unwrap_or(0.4);
                    check_pos(size, "size")?;
                }
                for tr in &sv.tracks {
                    let outside = |q: usize, lo: f64, hi: f64| tr.v[q].iter().any(|v| *v < lo || *v > hi);
                    if outside(0, w.x[0], w.x[1]) || outside(1, w.y[0], w.y[1]) {
                        warns.push(format!("body `{}` leaves the world: enlarge the world ranges to keep it on screen", tr.name));
                    }
                }
                let (names, nk) = emit(d, &id, &sv.tracks, t0, slow, budget)?;
                extra_trackers.extend(names);
                data["keyframes"] = json!(nk);
                for b in bodies {
                    let bid = format!("{id}_{}", b.id);
                    let kind = b.kind.clone().unwrap_or_else(|| "ball".into());
                    body_look(d, &mut created, &bid, &wid, &w, look, &kind, Coord::Expr(trk(&id, &b.id, "x")), Coord::Expr(trk(&id, &b.id, "y")), b.size.or(a.size).unwrap_or(0.4), None, b.color.clone(), start)?;
                    created.push(bid);
                }
            }
        }
        let mut out = std::mem::take(&mut sv.data);
        for (k, v) in data.as_object().cloned().unwrap_or_default() {
            out[k] = v;
        }
        out["id"] = json!(id);
        out["preset"] = a.preset.clone().map_or(Value::Null, Value::from);
        out["trackers"] = json!(extra_trackers);
        out["created"] = json!(created);
        out["sim_time"] = json!(r6(sv.total));
        out["time_scale"] = json!(r6(slow));
        out["start"] = json!(start);
        out["motion_starts"] = json!(r3(t0));
        out["end"] = json!(r3(end));
        out["x_eq"] = x_eq;
        if let Some(e) = sv.drift {
            out["energy_drift"] = json!(e);
        }
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, end);
            out["fade_out_at"] = json!(f);
            out["chain_start"] = json!(r3(f + 0.15));
        }
        data = out;
        Ok(())
    })?;
    let what = a.preset.clone().unwrap_or_else(|| "custom system".into());
    Ok(Outcome::new(format!("solved `{id}` ({what}): {} s of motion, ends at t = {} s", data["sim_time"], data["end"])).created(created).warnings(warns).data(data))
}
