//! Physics toolset: `phys_rotation`. Three rotation scenes in a physics world (metres): `torque` (a rod on a pivot
//! with a force at distance r and angle theta, tau = r F sin(theta), alpha = tau / I), `rolling` (a disc, hoop or
//! sphere rolling without slipping on a flat or an incline, with a marker dot tracing a cycloid) and `banked` (a car on
//! a frictionless banked curve: N, mg and the net centripetal force). The maths lives in `crate::physics::rotation`.
//!
//! The motion runs in slow motion: the tracker `<id>_t` counts *physical* seconds and is tweened over `duration`; the
//! factor is reported as `slow` (physical s per scene s). Rolling uses x = R phi exactly: the centre moves s metres
//! while the marker turns through s / R radians.
use super::build::n;
use super::look25;
use super::physics::*;
use super::physics_look::{is_25d, set_style, P_SHADOW};
use super::physics_rays::p2;
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::rotation as m;
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};
use std::f64::consts::{PI, TAU};

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_rotation", "physics", 2, "Rotation in a world (metres). mode `torque` (default): a rod of length `length` m and mass `mass` kg on an end pivot, force `force` N at `arm` m from the pivot, angle `angle` deg between rod and force; tau = r F sin(theta) N m, alpha = tau / I rad/s^2 (I = m L^2/3 unless `inertia`), the rod turns through alpha t^2 / 2 (live angle and omega readouts, lever-arm line r sin(theta) drawn). mode `rolling`: `shape` cylinder|disc|hoop|sphere rolls without slipping down an incline of `angle` deg (0 = flat at `speed` m/s for `revolutions` turns); a = g sin(theta)/(1+k), k = I/(m R^2) (1/2, 1, 2/5); spokes, marker dot (cycloid trail), centre-velocity arrow, contact point with v = 0, live v = omega R, optional `energy` bars. Friction readout (`friction`, on by default with `mu`): static friction f = m g sin(theta) k/(1+k) up the slope, an arrow at the contact point labelled at its tip, and the least coefficient mu_min = k/(1+k) tan(theta). Give `mu`: if mu >= mu_min it still rolls without slipping (f <= mu N), otherwise it slips: a = g (sin(theta) - mu cos(theta)), alpha = mu m g cos(theta) R / I, kinetic friction mu N, omega R < v and the contact point visibly slides. `shapes` (2 to 4 of cylinder|disc|hoop|sphere) races them side by side from rest down the same incline: sphere > disc/cylinder > hoop, each with a = g sin(theta)/(1+k) and finish time t = sqrt(2 s/a) (independent of mass and radius), friction arrow on the winner. mode `banked`: a car on a friction-free banked curve of `radius` m, N / mg / net force, v = sqrt(r g tan(theta)) and tan(theta) = v^2/(r g); give `angle` or `speed` (or both), optional top view. Runs in slow motion (`slow`). Returns tau, alpha, k, a, v_ideal, theta_deg, scale and the readout values.", RotationArgs, r#"{"id":"rot","mode":"torque","force":20,"arm":0.6,"angle":90}"#, phys_rotation)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RotationArgs {
    /// Id prefix (default `rot`).
    pub id: Option<String>,
    /// World id (default `world`), in metres.
    pub world: Option<String>,
    /// `torque` (default), `rolling` or `banked`.
    pub mode: Option<String>,
    /// Angle in degrees. torque: between rod and force, 0 to 180 (default 90). rolling: incline angle 0 to 80, 0 = flat (default 30). banked: bank angle 1 to 75 (default 20, or derived from `speed`).
    pub angle: Option<f64>,
    /// torque: force in newtons (default 20).
    pub force: Option<f64>,
    /// torque: distance of the force from the pivot in metres (default 0.6, at most `length`).
    pub arm: Option<f64>,
    /// torque: rod length in metres (default 1). rolling: incline length in metres (default 3).
    pub length: Option<f64>,
    /// Mass in kg (torque 2, rolling 2, banked 1000).
    pub mass: Option<f64>,
    /// torque: moment of inertia in kg m^2 (default m L^2 / 3, rod about its end).
    pub inertia: Option<f64>,
    /// torque: physical seconds shown (default: until the rod has turned 60 degrees).
    pub time: Option<f64>,
    /// rolling: `cylinder` (default), `disc`, `hoop` or `sphere`.
    pub shape: Option<String>,
    /// rolling: body radius in metres (default 0.3). banked: curve radius in metres (default 100).
    pub radius: Option<f64>,
    /// rolling on the flat: speed in m/s (default 2). banked: car speed in m/s (default: the ideal speed).
    pub speed: Option<f64>,
    /// rolling on the flat: turns of the body shown, 0.25 to 10 (default 2).
    pub revolutions: Option<f64>,
    /// rolling: trace the marker dot's path (default true).
    pub trail: Option<bool>,
    /// rolling: translational / rotational kinetic energy bars (default false).
    pub energy: Option<bool>,
    /// banked: also draw the top view circle with the car going round (default true).
    pub topview: Option<bool>,
    /// Gravity in m/s^2 (default: the scene's `g`, else 9.81).
    pub g: Option<f64>,
    /// Size of the drawing, 0.3 to 2.5 (default 0.9). 0.9 is a comfortable picture; larger values grow the rod / incline / road towards the full world rect (never beyond it).
    pub size: Option<f64>,
    /// Seconds the motion lasts on screen (default 6).
    pub duration: Option<f64>,
    /// Fade every object this tool created out over 0.45 s, ending when the motion ends (default false).
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline); the motion starts 0.8 s later.
    pub start: Option<f64>,
    /// Optional placement offset [dx, dy] in world units for the whole drawing, readouts included (default [0, 0] = unchanged). Lets several drawings share one world, e.g. stacked lanes.
    pub at: Option<[f64; 2]>,
    /// rolling on an incline: coefficient of friction (>= 0). At or above mu_min = k/(1+k) tan(theta) the body rolls without slipping; below it, it slips with kinetic friction mu N (a = g (sin - mu cos), alpha = mu m g cos R / I). Default: enough friction to roll.
    pub mu: Option<f64>,
    /// rolling: race 2 to 4 shapes (cylinder|disc|hoop|sphere) side by side down the same incline from rest. Reports a and t = sqrt(2 s / a) per shape.
    pub shapes: Option<Vec<String>>,
    /// rolling on an incline: draw the friction arrow at the contact point (label at its tip) and the f / mu_min readout (default true when `mu` is given or in a race; else false). In a race only the winner gets the arrow.
    pub friction: Option<bool>,
    /// rolling: draw the three header readouts (shape, a, live v and omega) (default true). Set false when several bodies share a world and you place your own labels.
    pub readouts: Option<bool>,
    /// Look: `2.5d` (default; inherits the world's `style`) draws a lit, extruded rod or wheel with thickness (shaded face, darker depth, ringed hub, rim marker with glow), contact shadows, glowing trails, a lit road or incline with depth and curved angular arrows; `flat` draws plain lines and outlines (no extra objects).
    pub style: Option<String>,
}

fn q(x: f64) -> String {
    format!("({})", n(x))
}
fn f3(v: f64) -> String {
    n((v * 1000.0).round() / 1000.0)
}

struct Cx {
    id: String,
    wid: String,
    start: f64,
    created: Vec<String>,
    look: bool,
}

impl Cx {
    fn add(&mut self, d: &mut Doc, v: Value, at: f64, fade: bool) -> Result<()> {
        let id = v["id"].as_str().unwrap_or_default().to_string();
        fresh_check(d, &id)?;
        put(d, v);
        reveal(d, &id, at, 0.8, fade);
        self.created.push(id);
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    fn seg(&mut self, d: &mut Doc, nm: &str, a: [String; 2], b: [String; 2], color: &str, width: f64, arrow: bool, dash: bool) -> Result<()> {
        let mut v = seg_obj(&format!("{}_{nm}", self.id), &self.wid, a, b, color, width, arrow);
        v["label"] = json!(nm.replace('_', " "));
        if dash {
            v["dash"] = json!([8, 6]);
        }
        let s = self.start;
        self.add(d, v, s, false)
    }
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, d: &mut Doc, nm: &str, t: &str, at: [String; 2], size: f64, color: &str, align: &str) -> Result<()> {
        let v = text_obj(&format!("{}_{nm}", self.id), &self.wid, t, at, size, color, align);
        let s = self.start;
        self.add(d, v, s, false)
    }
    #[allow(clippy::too_many_arguments)]
    fn dot(&mut self, d: &mut Doc, nm: &str, label: &str, at: [String; 2], radius: f64, color: &str, when: f64) -> Result<()> {
        let v = json!({"id": format!("{}_{nm}", self.id), "label": label, "type": "point", "on": self.wid, "x": at[0], "y": at[1], "radius": radius, "color": color});
        self.add(d, v, when, true)
    }
    #[allow(clippy::too_many_arguments)]
    fn poly(&mut self, d: &mut Doc, nm: &str, label: &str, pts: Vec<[String; 2]>, color: &str, fill: Option<f64>, width: f64) -> Result<()> {
        let mut v = json!({"id": format!("{}_{nm}", self.id), "label": label, "type": "polygon", "on": self.wid, "closed": true, "color": color, "width": width, "points": pts});
        if let Some(o) = fill {
            v["fill"] = json!(color);
            v["fill_opacity"] = json!(o);
        }
        let s = self.start;
        self.add(d, v, s, false)
    }
}

/// Everything a mode needs about the drawing space, in world units.
struct Space {
    x0: f64,
    x1: f64,
    yb: f64,
    hd: f64,
    ay: f64,
    w: World,
    yh: f64,
    oy: f64,
}

impl Space {
    /// Isotropic height of the drawing zone, in x-units.
    fn hiso(&self) -> f64 {
        self.hd / self.ay
    }
    /// Header line `i` (top-left readouts).
    fn head(&self, i: usize) -> [String; 2] {
        p2(self.x0, self.w.y[1] + self.oy - 0.06 * self.yh - i as f64 * 34.0 / self.w.sy)
    }
}

fn phys_rotation(s: &mut Session, a: RotationArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "rot".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let mode = a.mode.clone().unwrap_or_else(|| "torque".into());
    if !["torque", "rolling", "banked"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (torque, rolling or banked)")));
    }
    let dur = a.duration.unwrap_or(6.0);
    check_pos(dur, "duration")?;
    let sz = a.size.unwrap_or(0.9);
    if !sz.is_finite() || !(0.3..=2.5).contains(&sz) {
        return Err(ToolError("size scales the drawing, 0.3 to 2.5 (0.9 is the default; large values fill the world)".into()));
    }
    let g = match a.g {
        Some(g) => {
            check_pos(g, "g")?;
            g
        }
        None => s.scene().pointer("/trackers/g").and_then(Value::as_f64).unwrap_or(9.81),
    };
    let p: Plan = match mode.as_str() {
        "torque" => {
            let (arm, force, th) = (a.arm.unwrap_or(0.6), a.force.unwrap_or(20.0), a.angle.unwrap_or(90.0));
            let (mass, len) = (a.mass.unwrap_or(2.0), a.length.unwrap_or(1.0));
            check_pos(arm, "arm")?;
            check_pos(force, "force")?;
            check_pos(mass, "mass")?;
            check_pos(len, "length")?;
            if !th.is_finite() || !(0.0..=180.0).contains(&th) {
                return Err(ToolError("angle is between the rod and the force: 0 to 180 degrees".into()));
            }
            if arm > len + 1e-12 {
                return Err(ToolError(format!("arm {} m is beyond the rod's end ({} m): the force must act on the rod", n(arm), n(len))));
            }
            let inertia = a.inertia.unwrap_or_else(|| m::rod_inertia_end(mass, len));
            check_pos(inertia, "inertia")?;
            let tau = m::torque(arm, force, th);
            let alpha = m::angular_accel(tau, inertia);
            let t_phys = match a.time {
                Some(t) => {
                    check_pos(t, "time")?;
                    t
                }
                None if alpha > 1e-9 => (2.0 * (PI / 3.0) / alpha).sqrt(),
                None => 3.0,
            };
            Plan { arm, force, th, mass, len, inertia, tau, alpha, t_phys, ..Plan::default() }
        }
        "rolling" => 'plan: {
            let shape_s = a.shape.clone().unwrap_or_else(|| "cylinder".into());
            let shape = m::Shape::from_name(&shape_s).ok_or_else(|| ToolError(format!("unknown shape `{shape_s}` (cylinder, disc, hoop or sphere)")))?;
            let th = a.angle.unwrap_or(30.0);
            if !th.is_finite() || !(0.0..=80.0).contains(&th) {
                return Err(ToolError("incline angle is 0 (flat) to 80 degrees".into()));
            }
            let (r, mass) = (a.radius.unwrap_or(0.3), a.mass.unwrap_or(2.0));
            check_pos(r, "radius")?;
            check_pos(mass, "mass")?;
            let flat = th < 1e-9;
            let (v, revs, len) = (a.speed.unwrap_or(2.0), a.revolutions.unwrap_or(2.0), a.length.unwrap_or(3.0));
            let (mut acc, dist, t_phys);
            let mut alpha_s = 0.0;
            let mut slip = false;
            let g_ = g;
            if let Some(mu) = a.mu {
                if !mu.is_finite() || mu < 0.0 {
                    return Err(ToolError("mu is a coefficient of friction, 0 or more".into()));
                }
                if flat {
                    return Err(ToolError("mu needs an incline (angle above 0)".into()));
                }
            }
            if let Some(list) = &a.shapes {
                if flat {
                    return Err(ToolError("a race needs an incline (angle above 0)".into()));
                }
                if a.mu.is_some() {
                    return Err(ToolError("a race rolls without slipping: drop mu".into()));
                }
                if list.is_empty() || list.len() < 2 || list.len() > 4 {
                    return Err(ToolError("shapes is a list of 2 to 4 shapes (cylinder, disc, hoop, sphere)".into()));
                }
                let mut sh = vec![];
                for x in list {
                    sh.push(m::Shape::from_name(x).ok_or_else(|| ToolError(format!("unknown shape `{x}` in shapes (cylinder, disc, hoop or sphere)")))?);
                }
                check_pos(len, "length")?;
                if len < 5.0 * r {
                    return Err(ToolError(format!("the incline ({} m) must be at least 5 body radii ({} m)", n(len), n(5.0 * r))));
                }
                let dist = len - 2.2 * r;
                let lanes: Vec<(m::Shape, f64, f64)> = sh.iter().map(|&x| { let ac = m::roll_accel(x, th, g_); (x, ac, m::race_time(dist, ac)) }).collect();
                let (wi, _) = lanes.iter().enumerate().fold((0, f64::MAX), |b, (i, l)| if l.2 < b.1 - 1e-12 { (i, l.2) } else { b });
                let tmax = lanes.iter().map(|l| l.2).fold(0.0, f64::max);
                let (ws, wa, _) = lanes[wi];
                let fr = m::roll_friction(ws, mass, th, g_);
                break 'plan Plan { th, mass, r, shape: Some(ws), v, acc: wa, dist, t_phys: tmax, len, fric: a.friction.unwrap_or(true), f: fr, mu_min: m::mu_min(ws, th), lanes, lane: wi, ratio: 1.0 / r, ..Plan::default() };
            }
            if flat {
                check_pos(v, "speed")?;
                if !revs.is_finite() || !(0.25..=10.0).contains(&revs) {
                    return Err(ToolError("revolutions is 0.25 to 10".into()));
                }
                dist = revs * TAU * r;
                t_phys = dist / v;
                acc = 0.0;
            } else {
                check_pos(len, "length")?;
                if len < 5.0 * r {
                    return Err(ToolError(format!("the incline ({} m) must be at least 5 body radii ({} m)", n(len), n(5.0 * r))));
                }
                acc = m::roll_accel(shape, th, g);
                if let Some(mu) = a.mu {
                    if mu < m::mu_min(shape, th) - 1e-12 {
                        slip = true;
                        acc = m::slip_accel(mu, th, g);
                        alpha_s = m::slip_alpha(shape, mu, mass, th, g, r);
                    }
                }
                dist = len - 2.2 * r;
                t_phys = (2.0 * dist / acc).sqrt();
            }
            let mu_m = if flat { 0.0 } else { m::mu_min(shape, th) };
            let f = if flat { 0.0 } else if slip { a.mu.unwrap_or(0.0) * mass * g * th.to_radians().cos() } else { m::roll_friction(shape, mass, th, g) };
            let ratio = if slip { alpha_s / acc } else { 1.0 / r };
            Plan { th, mass, r, shape: Some(shape), flat, v, acc, dist, t_phys, len, mu: a.mu, slip, alpha_s, ratio, fric: !flat && a.friction.unwrap_or(a.mu.is_some()), f, mu_min: mu_m, ..Plan::default() }
        }
        _ => {
            let r = a.radius.unwrap_or(100.0);
            let mass = a.mass.unwrap_or(1000.0);
            check_pos(r, "radius")?;
            check_pos(mass, "mass")?;
            if let Some(v) = a.speed {
                check_pos(v, "speed")?;
            }
            let th = match (a.angle, a.speed) {
                (Some(t), _) => t,
                (None, Some(v)) => m::banked_angle(v, r, g),
                (None, None) => 20.0,
            };
            if !th.is_finite() || !(1.0..=75.0).contains(&th) {
                return Err(ToolError(format!("the bank angle is 1 to 75 degrees (got {} degrees)", n(th))));
            }
            let v_ideal = m::banked_speed(th, r, g);
            let v = a.speed.unwrap_or(v_ideal);
            Plan { th, mass, r, v, v_ideal, t_phys: TAU * r / v, ..Plan::default() }
        }
    };
    let slow = p.t_phys / dur;
    let mut data = json!({});
    let mut created: Vec<String> = vec![];
    s.edit(|d| {
        clear_size_notes();
        let w = get_world(d, &wid)?;
        let (xw, yh) = (w.x[1] - w.x[0], w.y[1] - w.y[0]);
        let (dx, dy) = a.at.map_or((0.0, 0.0), |v| (v[0], v[1]));
        let sp = Space { x0: w.x[0] + 0.03 * xw + dx, x1: w.x[1] - 0.03 * xw + dx, yb: w.y[0] + 0.06 * yh + dy, hd: 0.64 * yh, ay: w.sx / w.sy, w: w.clone(), yh, oy: dy };
        let start = default_start(d, a.start);
        let t0 = start + 0.8;
        let t_end = t0 + dur;
        let tr = format!("{id}_t");
        ensure_tracker(d, &tr, 0.0)?;
        let mut c = Cx { id: id.clone(), wid: wid.clone(), start, created: vec![], look: is_25d(&w, &a.style)? };
        match mode.as_str() {
            "torque" => data = torque_scene(d, &mut c, &sp, &p, &tr, sz)?,
            "rolling" if !p.lanes.is_empty() => data = race_scene(d, &mut c, &sp, &p, &id, sz, &a, t0, slow, dur)?,
            "rolling" => data = rolling_scene(d, &mut c, &sp, &p, &tr, sz, &a, t0, slow)?,
            _ => data = banked_scene(d, &mut c, &sp, &p, &tr, sz, &a, g)?,
        }
        tween(d, &tr, 0.0, p.t_phys, t0, dur)?;
        created = c.created.clone();
        data["slow"] = json!(r6(slow));
        data["physical_time"] = json!(r6(p.t_phys));
        data["t_tracker"] = json!(tr);
        data["g"] = json!(g);
        if mode == "rolling" && !p.flat {
            if let Some(u) = a.mu {
                data["friction_max"] = json!(u * p.mass * g * p.th.to_radians().cos());
            }
            data["normal"] = json!(p.mass * g * p.th.to_radians().cos());
        }
        data["start"] = json!(start);
        data["motion_starts"] = json!(r3(t0));
        data["motion_end"] = json!(r3(t_end));
        data["end"] = json!(r3(t_end));
        if a.fade_out.unwrap_or(false) {
            let fo = fade_created(d, &created, &wid, t_end);
            data["fade_out_at"] = json!(fo);
            data["chain_start"] = json!(r3(fo + 0.15));
        }
        Ok(())
    })?;
    let summary = match mode.as_str() {
        "torque" => format!("rotation `{id}`: tau = {} N m, I = {} kg m^2, alpha = {} rad/s^2", f3(p.tau), f3(p.inertia), f3(p.alpha)),
        "rolling" => {
            let sh = p.shape.map(|x| x.name()).unwrap_or("body");
            if p.flat {
                format!("rotation `{id}`: {sh} rolling on the flat at {} m/s, omega = {} rad/s", f3(p.v), f3(p.v / p.r))
            } else {
                format!("rotation `{id}`: {sh} on {} deg, a = {} m/s^2", f3(p.th), f3(p.acc))
            }
        }
        _ => format!("rotation `{id}`: banked curve r = {} m at {} deg, ideal speed {} m/s", f3(p.r), f3(p.th), f3(p.v_ideal)),
    };
    Ok(Outcome::new(summary).created(created).data(data).warnings(take_size_notes()))
}

#[derive(Default, Clone)]
struct Plan {
    arm: f64,
    force: f64,
    th: f64,
    mass: f64,
    len: f64,
    inertia: f64,
    tau: f64,
    alpha: f64,
    t_phys: f64,
    r: f64,
    shape: Option<m::Shape>,
    flat: bool,
    v: f64,
    acc: f64,
    dist: f64,
    v_ideal: f64,
    mu: Option<f64>,
    slip: bool,
    alpha_s: f64,
    ratio: f64,
    fric: bool,
    f: f64,
    mu_min: f64,
    lanes: Vec<(m::Shape, f64, f64)>,
    lane: usize,
}

/// Offset an expression point by (`dx`, `dy`) world units.
fn off(p: &[String; 2], dx: f64, dy: f64) -> [String; 2] {
    [format!("({})+{}", p[0], q(dx)), format!("({})+{}", p[1], q(dy))]
}

/// Depth of an extruded body in pixels, as world offsets (right, up) along the shared oblique camera.
fn depth_off(sp: &Space, dep_px: f64) -> (f64, f64) {
    let px = look25::Px { sx: sp.w.sx, sy: sp.w.sy };
    (px.x(look25::OBL_DX * dep_px), px.y(look25::OBL_DY * dep_px))
}

/// Extrusion of a closed outline: `steps` copies shifted up to (`dx`, `dy`), farthest and darkest first, so the stack reads as
/// the thickness of the body. Ids `{nm}_d{k}`.
#[allow(clippy::too_many_arguments)]
fn extrude(d: &mut Doc, c: &mut Cx, nm: &str, label: &str, pts: &[[String; 2]], color: &str, dx: f64, dy: f64, steps: usize, fill: bool, width: f64) -> Result<()> {
    for k in (1..=steps).rev() {
        let u = k as f64 / steps as f64;
        let col = look25::shade(color, -0.22 - 0.3 * u);
        let moved: Vec<[String; 2]> = pts.iter().map(|p| off(p, dx * u, dy * u)).collect();
        c.poly(d, &format!("{nm}_d{k}"), label, moved, &col, if fill { Some(1.0) } else { None }, width)?;
    }
    Ok(())
}

/// A curved arrow (open arc with a head) about (`cx`, `cy`) from angle `a0` to `a1` (rad, either direction) of radius `r` world x-units.
#[allow(clippy::too_many_arguments)]
fn arc_arrow(d: &mut Doc, c: &mut Cx, nm: &str, lbl: &str, lpx: (f64, f64), ay: f64, cx: &str, cy: &str, r: f64, a0: f64, a1: f64, color: &str) -> Result<()> {
    let k = 24;
    let at = |a: f64| -> [String; 2] { [format!("({cx})+{}", q(r * a.cos())), format!("({cy})+{}", q(ay * r * a.sin()))] };
    let pts: Vec<[String; 2]> = (0..=k).map(|i| at(a0 + (a1 - a0) * i as f64 / k as f64)).collect();
    let v = json!({"id": format!("{}_{nm}", c.id), "label": "angular arrow", "type": "polyline", "on": c.wid, "points": pts, "closed": false, "color": color, "width": 4, "opacity": "0.9"});
    let s = c.start;
    c.add(d, v, s, false)?;
    let sgn = if a1 >= a0 { 1.0 } else { -1.0 };
    c.seg(d, &format!("{nm}_head"), at(a1 - sgn * 0.22), at(a1), color, 4.0, true, false)?;
    // the label sits just outside the arrow head
    let tip = at(a1);
    let (sx, sy) = c_s(d, &c.wid);
    let out = [format!("({})+{}", tip[0], q(lpx.0 / sx)), format!("({})+{}", tip[1], q(lpx.1 / sy))];
    c.text(d, &format!("{nm}_head_lbl"), lbl, out, 20.0, color, "center")
}

/// Pixels per metre of the world `wid` (for label offsets).
fn c_s(d: &Doc, wid: &str) -> (f64, f64) {
    get_world(d, wid).map_or((100.0, 100.0), |w| (w.sx, w.sy))
}

/// `size` is a promise: when the world cannot hold the drawing at the asked size it is reduced and the tool warns.
fn check_fit(sz: f64, wanted: f64, got: f64) -> Result<()> {
    if got < 0.98 * wanted {
        size_note(sz, sz * got / wanted);
    }
    Ok(())
}

fn torque_scene(d: &mut Doc, c: &mut Cx, sp: &Space, p: &Plan, tr: &str, sz: f64) -> Result<Value> {
    let ay = sp.ay;
    let (ox, oy) = (sp.x0 + 0.2 * (sp.x1 - sp.x0), sp.yb + 0.12 * sp.hd);
    // the rod must stay inside the world (below the readouts) at the largest angle it reaches
    let phi_end = (0.5 * p.alpha * p.t_phys * p.t_phys).clamp(0.0, PI / 2.0);
    let room = (sp.yb + 1.02 * sp.hd - oy) / ay;
    let ld_want = sz * (0.6 * (sp.x1 - sp.x0)).min(0.55 * sp.hiso());
    let ld = ld_want.min(0.62 * (sp.x1 - sp.x0)).min(room / phi_end.sin().max(0.35));
    check_fit(sz, ld_want, ld)?;
    let k = ld / p.len; // world units per metre
    let phi = format!("({})*{tr}*{tr}", n(0.5 * p.alpha));
    let at = |dist: f64, extra: &str| -> [String; 2] {
        [format!("{}+{}*cos({phi}+{extra})", q(ox), q(dist)), format!("{}+{}*{}*sin({phi}+{extra})", q(oy), q(ay), q(dist))]
    };
    let th = p.th.to_radians();
    let ex = n(th);
    // pivot support
    let (tw, thh) = (0.03 * ld, 0.09 * ld);
    let pxs = look25::Px { sx: sp.w.sx, sy: sp.w.sy };
    let (ddx, ddy) = depth_off(sp, 16.0);
    if c.look {
        // soft shadow on the ground under the stand, then the stand itself
        let base = (ox + 0.5 * ddx, oy - ay * thh);
        let sh = look25::ellipse_pts(base.0, base.1, 2.2 * tw + ddx, pxs.y(9.0), 32);
        let shadow = look25::poly(&format!("{}_pivot_shadow", c.id), "stand shadow", &c.wid, &sh, P_SHADOW, 0.5, json!({"shadow": {"dx": 0, "dy": 0, "blur": 12, "color": P_SHADOW, "opacity": 0.5}}));
        let st = c.start;
        c.add(d, shadow, st, false)?;
    }
    c.poly(d, "pivot", "pivot", vec![p2(ox, oy), p2(ox - tw, oy - ay * thh), p2(ox + tw, oy - ay * thh)], C_GROUND, Some(0.5), 4.0)?;
    if c.look {
        set_style(d, &format!("{}_pivot", c.id), json!({"gradient": {"kind": "linear", "angle": 90, "stops": [look25::shade(C_GROUND, 0.35), look25::shade(C_GROUND, -0.4)]}, "shadow": {"dx": 3, "dy": 5, "blur": 8, "color": P_SHADOW, "opacity": 0.5}}));
        // the rod has thickness: copies shifted along the depth direction, farthest and darkest first
        let tip = at(ld, "0");
        for k in (1..=4).rev() {
            let u = k as f64 / 4.0;
            let col = look25::shade(C_BODY, -0.25 - 0.3 * u);
            c.seg(d, &format!("rod_d{k}"), off(&p2(ox, oy), ddx * u, ddy * u), off(&tip, ddx * u, ddy * u), &col, 10.0, false, false)?;
        }
    }
    c.seg(d, "rod", p2(ox, oy), at(ld, "0"), C_BODY, 10.0, false, false)?;
    if c.look {
        let hi = look25::shade(C_BODY, 0.65);
        let lift = pxs.y(3.0);
        c.seg(d, "rod_hi", off(&p2(ox, oy), 0.0, lift), off(&at(ld, "0"), 0.0, lift), &hi, 2.5, false, false)?;
    }
    let pt = at(p.arm * k, "0");
    c.dot(d, "point", "point of application", pt.clone(), 8.0, C_FORCE, c.start)?;
    if c.look {
        // hub on the pivot: a lit steel sphere, and the curved arrow of the turning sense
        let hub = look25::sphere(&format!("{}_hub", c.id), &c.wid, pxs, ox, oy, 14.0, "#9fb3d1");
        let st = c.start;
        for o in hub {
            c.add(d, o, st, false)?;
        }
        arc_arrow(d, c, "turn", "alpha", (46.0, 6.0), ay, &q(ox), &q(oy), 1.1 * ld, 0.05, (phi_end + 0.1).clamp(0.5, 1.45), C_ACC)?;
    }
    // force arrow along the direction phi + theta
    let fl = 0.35 * ld;
    let tip = [format!("({})+{}*cos({phi}+{ex})", pt[0], q(fl)), format!("({})+{}*{}*sin({phi}+{ex})", pt[1], q(ay), q(fl))];
    c.seg(d, "force", pt.clone(), tip.clone(), C_FORCE, 6.0, true, false)?;
    c.text(d, "force_lbl", &format!("F = {} N", f3(p.force)), [format!("({})+{}", tip[0], q(0.02 * ld)), format!("({})+{}", tip[1], q(0.02 * ld * ay))], 22.0, C_FORCE, "left")?;
    // lever arm: from the pivot perpendicular to the line of action
    let (sin_t, cos_t) = (th.sin(), th.cos());
    if sin_t > 1e-6 {
        let foot = [format!("({})-{}*cos({phi}+{ex})", pt[0], q(p.arm * k * cos_t)), format!("({})-{}*{}*sin({phi}+{ex})", pt[1], q(ay), q(p.arm * k * cos_t))];
        if cos_t.abs() > 1e-6 {
            c.seg(d, "line_of_action", foot.clone(), pt.clone(), C_MUTED, 3.0, false, true)?;
        }
        c.seg(d, "lever_arm", p2(ox, oy), foot.clone(), C_VEL, 5.0, false, false)?;
        c.text(d, "lever_arm_lbl", &format!("d = r sin(theta) = {} m", f3(p.arm * sin_t)), [format!("({})+{}", foot[0], q(-6.0 / sp.w.sx)), format!("({})-{}", foot[1], q(26.0 / sp.w.sy))], 20.0, C_VEL, "left")?;
    }
    c.text(d, "info", &format!("r = {} m, F = {} N, theta = {} deg, m = {} kg, L = {} m", f3(p.arm), f3(p.force), f3(p.th), f3(p.mass), f3(p.len)), sp.head(0), 22.0, C_TEXT, "left")?;
    c.text(d, "tau", &format!("tau = r F sin(theta) = {} N m", f3(p.tau)), sp.head(1), 24.0, C_ACC, "left")?;
    c.text(d, "alpha", &format!("I = {} kg m^2, alpha = tau / I = {} rad/s^2", f3(p.inertia), f3(p.alpha)), sp.head(2), 22.0, C_VEL, "left")?;
    let omega = format!("{}*{tr}", n(p.alpha));
    let ang = format!("{}*{tr}*{tr}", n(0.5 * p.alpha * 180.0 / PI));
    let live = format!("omega = {{{omega}:.2f}} rad/s, angle = {{{ang}:.1f}} deg");
    crate::tools::text::check_template(d, &live).map_err(|e| ToolError(format!("internal readout template: {}", e.0)))?;
    c.text(d, "live", &live, sp.head(3), 24.0, C_BODY, "left")?;
    Ok(json!({"mode": "torque", "tau": p.tau, "alpha": p.alpha, "inertia": p.inertia, "lever_arm": p.arm * sin_t, "omega_end": p.alpha * p.t_phys,
        "angle_end_deg": (0.5 * p.alpha * p.t_phys * p.t_phys).to_degrees(), "scale": k, "pivot": [ox, oy], "rod_length_world": ld, "units": "N m, kg m^2, rad/s^2, rad/s, deg"}))
}

#[allow(clippy::too_many_arguments)]
fn rolling_scene(d: &mut Doc, c: &mut Cx, sp: &Space, p: &Plan, tr: &str, sz: f64, a: &RotationArgs, t0: f64, slow: f64) -> Result<Value> {
    let ay = sp.ay;
    let shape = p.shape.unwrap_or(m::Shape::Cylinder);
    let kk = shape.k();
    let (r, th) = (p.r, p.th.to_radians());
    let (tx, ty, nx, ny) = (th.cos(), -th.sin(), th.sin(), th.cos());
    let wdt = sp.x1 - sp.x0;
    let d0 = 1.1 * r;
    // scale: world units per metre
    let mut k = if p.flat { 0.9 * wdt / (p.dist + 2.2 * r) } else { (0.9 * wdt / (p.len * tx)).min(0.75 * sp.hiso() / (p.len * th.sin() + 2.0 * r)) };
    k = k.min(0.22 * sp.hiso() / r) * sz / 0.9;
    let k_want = k;
    if !p.flat {
        // never beyond the world: the incline keeps inside the width and below the readouts
        k = k.min(0.93 * wdt / (p.len * tx)).min(0.74 * sp.yh / ay / (p.len * th.sin() + 2.0 * r));
        check_fit(sz, k_want, k)?;
    }
    let (s0x, s0y) = if p.flat {
        (sp.x0 + 0.04 * wdt, sp.yb + 0.1 * sp.hd)
    } else {
        (sp.x0 + 0.04 * wdt, sp.yb + 0.12 * sp.hd + ay * 0.0 + p.len * k * th.sin() * ay)
    };
    // metres rolled so far and the geometry built on it
    let s_m = if p.flat { format!("{}*{tr}", q(p.v)) } else { format!("{}*{tr}*{tr}", q(0.5 * p.acc)) };
    let cx = format!("{}+{}*({}+{s_m})+{}", q(s0x), q(k * tx), q(d0), q(r * k * nx));
    let cy = format!("{}+{}*({}*({}+{s_m})+{})", q(s0y), q(ay), q(k * ty), q(d0), q(r * k * ny));
    let psi = format!("({s_m})*{}", q(p.ratio));
    let race = !p.lanes.is_empty();
    let rk = r * k;
    // ground or incline
    let (ddx, ddy) = depth_off(sp, 22.0);
    let pxs = look25::Px { sx: sp.w.sx, sy: sp.w.sy };
    let lit = |col: &str| json!({"gradient": {"kind": "linear", "angle": 90, "stops": [look25::shade(col, 0.4), look25::shade(col, -0.25)]}, "shadow": {"dx": 3, "dy": 6, "blur": 10, "color": P_SHADOW, "opacity": 0.45}});
    if p.flat {
        if c.look {
            // a road slab: lit top plane receding up-right, dark front face
            let (yt, th_f) = (s0y, pxs.y(16.0));
            let top = vec![p2(sp.x0, yt), p2(sp.x1, yt), p2(sp.x1 + ddx, yt + ddy), p2(sp.x0 + ddx, yt + ddy)];
            c.poly(d, "ground_top", "ground top", top, &look25::shade(C_GROUND, 0.2), Some(1.0), 0.0)?;
            c.poly(d, "ground_front", "ground front", vec![p2(sp.x0, yt), p2(sp.x1, yt), p2(sp.x1, yt - th_f), p2(sp.x0, yt - th_f)], &look25::shade(C_GROUND, -0.35), Some(1.0), 0.0)?;
            set_style(d, &format!("{}_ground_top", c.id), json!({"gradient": {"kind": "linear", "angle": 90, "stops": [look25::shade(C_GROUND, 0.1), look25::shade(C_GROUND, 0.45)]}, "highlight": {"opacity": 0.4, "width": 1.5}}));
            set_style(d, &format!("{}_ground_front", c.id), json!({"gradient": {"kind": "linear", "angle": 90, "stops": [look25::shade(C_GROUND, -0.2), look25::shade(C_GROUND, -0.6)]}, "shadow": {"dx": 3, "dy": 7, "blur": 10, "color": P_SHADOW, "opacity": 0.5}}));
        }
        c.seg(d, "ground", p2(sp.x0, s0y), p2(sp.x1, s0y), C_GROUND, 6.0, false, false)?;
    } else {
        let (xb, yb) = (s0x + p.len * k * tx, s0y + ay * p.len * k * ty);
        if c.look {
            let tri: Vec<[String; 2]> = vec![p2(s0x, s0y), p2(xb, yb), p2(s0x, yb)];
            extrude(d, c, "incline", "incline thickness", &tri, C_GROUND, ddx, ddy, 3, true, 1.0)?;
        }
        c.poly(d, "incline", "incline", vec![p2(s0x, s0y), p2(xb, yb), p2(s0x, yb)], C_GROUND, Some(0.35), 4.0)?;
        if c.look {
            let id = format!("{}_incline", c.id);
            set_style(d, &id, lit(C_GROUND));
            if let Some(o) = d.objects_mut().iter_mut().find(|o| o["id"] == id.as_str()) {
                o["fill_opacity"] = json!(1.0);
            }
        }
    }
    // body: outline, four spokes and the marker dot on the rim of spoke 0
    let pts: Vec<[String; 2]> = (0..32).map(|i| {
        let aa = TAU * i as f64 / 32.0;
        [format!("{}+{}", q_e(&cx), q(rk * aa.cos())), format!("{}+{}", q_e(&cy), q(ay * rk * aa.sin()))]
    }).collect();
    let fill = match shape {
        m::Shape::Hoop => None,
        m::Shape::Cylinder => Some(0.3),
        m::Shape::Sphere => Some(0.5),
    };
    if c.look {
        // contact shadow along the surface under the rolling point, then the thickness of the wheel
        let sh: Vec<[String; 2]> = (0..28)
            .map(|i| {
                let aa = TAU * i as f64 / 28.0;
                let (u, v) = (1.7 * rk * aa.cos(), 0.26 * rk * aa.sin());
                [format!("{}+{}", q_e(&contact_x(&cx, rk, nx)), q(u * tx + v * nx + 0.5 * ddx)), format!("{}+{}", q_e(&contact_y(&cy, rk, ay, ny)), q(ay * (u * ty + v * ny) + 0.5 * ddy))]
            })
            .collect();
        c.poly(d, "shadow", "contact shadow", sh, P_SHADOW, Some(0.5), 0.0)?;
        set_style(d, &format!("{}_shadow", c.id), json!({"shadow": {"dx": 0, "dy": 0, "blur": 14, "color": P_SHADOW, "opacity": 0.4}}));
        extrude(d, c, "body", shape.name(), &pts, C_BODY, ddx, ddy, 5, !matches!(shape, m::Shape::Hoop), 3.0)?;
    }
    c.poly(d, "body", shape.name(), pts, C_BODY, fill, 5.0)?;
    if c.look {
        let id = format!("{}_body", c.id);
        let st = match shape {
            m::Shape::Hoop => json!({"shadow": {"dx": 2, "dy": 4, "blur": 6, "color": P_SHADOW, "opacity": 0.4}}),
            _ => json!({"gradient": {"kind": "radial", "stops": [look25::shade(C_BODY, 0.65), look25::shade(C_BODY, 0.1), look25::shade(C_BODY, -0.35)]},
                "highlight": {"opacity": 0.6, "width": 2.5}, "shadow": {"dx": 0, "dy": 0, "blur": 6, "color": P_SHADOW, "opacity": 0.3}}),
        };
        set_style(d, &id, st);
        if !matches!(shape, m::Shape::Hoop) {
            if let Some(o) = d.objects_mut().iter_mut().find(|o| o["id"] == id.as_str()) {
                o["fill_opacity"] = json!(1.0);
            }
        }
    }
    let rim = |j: usize| -> [String; 2] {
        let off = j as f64 * PI / 2.0;
        let arg = format!("{psi}+{}", q(off));
        [format!("{}+{}*({}*cos({arg})+{}*sin({arg}))", q_e(&cx), q(rk), q(-nx), q(-tx)), format!("{}+{}*{}*({}*cos({arg})+{}*sin({arg}))", q_e(&cy), q(ay), q(rk), q(-ny), q(-ty))]
    };
    for j in 0..4 {
        c.seg(d, &format!("spoke{j}"), [cx.clone(), cy.clone()], rim(j), C_MUTED, 3.0, false, false)?;
    }
    c.dot(d, "marker", "marker dot on the rim", rim(0), 9.0, C_NET, c.start)?;
    c.dot(d, "centre", "centre", [cx.clone(), cy.clone()], 6.0, C_TEXT, c.start)?;
    if c.look {
        for id in ["marker", "centre"] {
            set_style(d, &format!("{}_{id}", c.id), json!({"shadow": {"dx": 0, "dy": 0, "blur": if id == "marker" { 14 } else { 6 }, "color": if id == "marker" { C_NET } else { P_SHADOW }, "opacity": 0.9}}));
        }
        // angular velocity: a curved arrow turning with the rolling sense (clockwise), inside the rim
        arc_arrow(d, c, "omega_arc", "omega", (0.0, 34.0), ay, &q_e(&cx), &q_e(&cy), 0.62 * rk, 3.0, 1.3, C_ACC)?;
    }
    // contact point: v = 0
    let contact = [format!("{}+{}", q_e(&cx), q(-rk * nx)), format!("{}+{}", q_e(&cy), q(-ay * rk * ny))];
    c.dot(d, "contact", "contact point", contact.clone(), 7.0, C_FORCE, c.start)?;
    // on an incline the label stands clear of the slope, beyond its foot; flat, it sits under the wheel
    let clbl = if p.flat {
        [format!("{}+{}", q_e(&contact[0]), q(0.02 * wdt)), format!("{}-{}", q_e(&contact[1]), q(30.0 / sp.w.sy))]
    } else {
        [q(s0x + p.len * k * tx + 0.03 * wdt), q(s0y + ay * p.len * k * ty + 14.0 / sp.w.sy)]
    };
    if !race {
        let ctxt = if p.slip { "contact point slides: v > omega R" } else { "contact point: v = 0" };
        c.text(d, "contact_lbl", ctxt, clbl, 20.0, C_FORCE, "left")?;
    }
    // centre-velocity arrow
    let frac = if p.flat { String::from("0") } else { format!("{}*{tr}", q(1.0 / p.t_phys)) };
    let lv = if p.flat { q(2.2 * rk) } else { format!("{}+{}*({frac})", q(0.6 * rk), q(1.6 * rk)) };
    let tip = [format!("{}+({lv})*{}", q_e(&cx), q(tx)), format!("{}+{}*({lv})*{}", q_e(&cy), q(ay), q(ty))];
    c.seg(d, "v_arrow", [cx.clone(), cy.clone()], tip.clone(), C_VEL, 6.0, true, false)?;
    c.text(d, "v_arrow_lbl", "v", [format!("{}+{}", q_e(&tip[0]), q(0.01 * wdt)), format!("{}+{}", q_e(&tip[1]), q(24.0 / sp.w.sy))], 22.0, C_VEL, "left")?;
    // friction at the contact point: up the slope, label at the arrow tip
    if p.fric && !p.flat {
        let lf = 1.7 * rk;
        let ftip = [format!("{}+{}", q_e(&contact[0]), q(-lf * tx)), format!("{}+{}", q_e(&contact[1]), q(-ay * lf * ty))];
        c.seg(d, "friction_arrow", contact.clone(), ftip.clone(), C_FORCE, 6.0, true, false)?;
        c.text(d, "friction_arrow_lbl", "f", [format!("{}+{}", q_e(&ftip[0]), q(-0.008 * wdt)), format!("{}+{}", q_e(&ftip[1]), q(24.0 / sp.w.sy))], 20.0, C_FORCE, "right")?;
    }
    if p.slip {
        // the contact point slides down the slope: v - omega R = (a - alpha R) t grows from zero
        let fr = format!("{}*{tr}", q(1.0 / p.t_phys));
        let ls = format!("{}+{}*({fr})", q(0.4 * rk), q(1.4 * rk));
        let stip = [format!("{}+({ls})*{}", q_e(&contact[0]), q(tx)), format!("{}+{}*({ls})*{}", q_e(&contact[1]), q(ay), q(ty))];
        c.seg(d, "slip_arrow", contact.clone(), stip.clone(), C_ACC, 5.0, true, false)?;
        c.text(d, "slip_arrow_lbl", "slips", [format!("{}+{}", q_e(&stip[0]), q(0.008 * wdt)), format!("{}-{}", q_e(&stip[1]), q(30.0 / sp.w.sy))], 20.0, C_ACC, "left")?;
    }
    // trail: the marker's cycloid, dots revealed as the marker passes
    let psi_end = p.dist * p.ratio;
    let mut ndots = 0;
    if a.trail.unwrap_or(true) {
        ndots = ((psi_end / TAU * 36.0).ceil() as usize).clamp(12, 120);
        for i in 0..=ndots {
            let sm = p.dist * i as f64 / ndots as f64;
            let ps = sm * p.ratio;
            let (ccx, ccy) = (s0x + k * tx * (d0 + sm) + rk * nx, s0y + ay * (k * ty * (d0 + sm) + rk * ny));
            let (mx, my) = (-nx * ps.cos() - tx * ps.sin(), -ny * ps.cos() - ty * ps.sin());
            let tp = if p.flat { sm / p.v } else { (2.0 * sm / p.acc).sqrt() };
            c.dot(d, &format!("trail{i}"), "marker trail", p2(ccx + rk * mx, ccy + ay * rk * my), 3.0, C_NET, t0 + tp / slow)?;
            if c.look {
                set_style(d, &format!("{}_trail{i}", c.id), json!({"shadow": {"dx": 0, "dy": 0, "blur": 8, "color": C_NET, "opacity": 0.85}}));
            }
        }
    }
    // readouts
    let (vexp, wexp) = if p.flat { (n(p.v), format!("{}/{}", n(p.v), n(r))) } else if p.slip { (format!("{}*{tr}", n(p.acc)), format!("{}*{tr}", n(p.alpha_s))) } else { (format!("{}*{tr}", n(p.acc)), format!("{}*{tr}/{}", n(p.acc), n(r))) };
    if a.readouts.unwrap_or(true) {
        c.text(d, "info", &format!("{}: I = {}, R = {} m, m = {} kg", shape.name(), shape.k_text(), f3(r), f3(p.mass)), sp.head(0), 22.0, C_TEXT, "left")?;
        let acc_txt = if p.slip { format!("slips: a = g (sin(theta) - mu cos(theta)) = {} m/s^2", f3(p.acc)) } else if p.flat { format!("flat: v = {} m/s constant, a = 0 m/s^2", f3(p.v)) } else { format!("a = g sin(theta) m R^2/(I + m R^2) = {} m/s^2", f3(p.acc)) };
        c.text(d, "accel", &acc_txt, sp.head(1), 24.0, C_ACC, "left")?;
        let live = if p.slip { format!("v = {{{vexp}:.2f}} m/s > omega R = {{{r}*({wexp}):.2f}} m/s", r = n(r)) } else { format!("v = omega R = {{{vexp}:.2f}} m/s, omega = {{{wexp}:.2f}} rad/s") };
        crate::tools::text::check_template(d, &live).map_err(|e| ToolError(format!("internal readout template: {}", e.0)))?;
        c.text(d, "live", &live, sp.head(2), 24.0, C_BODY, "left")?;
    }
    if p.fric && !p.flat && race {
        c.text(d, "friction_info", &format!("f = {} N", f3(p.f)), sp.head(3), 22.0, C_FORCE, "left")?;
    }
    if p.fric && !p.flat && !race && a.readouts.unwrap_or(true) {
        let ft = if p.slip { format!("kinetic f = mu N = {} N, alpha = {} rad/s^2", f3(p.f), f3(p.alpha_s)) } else { format!("static f = {} N, μ_min = {}", f3(p.f), f3(p.mu_min)) };
        c.text(d, "friction_info", &ft, sp.head(3), 22.0, C_FORCE, "left")?;
    }
    if a.energy.unwrap_or(false) {
        let (bx0, bx1) = (sp.x1 - 0.34 * wdt, sp.x1);
        let (by, bh) = (sp.w.y[1] + sp.oy - 0.06 * sp.yh - 3.0 * 34.0 / sp.w.sy, 0.03 * sp.yh);
        let split = bx0 + (bx1 - bx0) / (1.0 + kk);
        let bar = |x0: f64, x1: f64| vec![p2(x0, by), p2(x1, by), p2(x1, by - bh), p2(x0, by - bh)];
        c.poly(d, "ke_trans", "translational kinetic energy", bar(bx0, split), C_VEL, Some(0.7), 3.0)?;
        c.poly(d, "ke_rot", "rotational kinetic energy", bar(split, bx1), C_FORCE, Some(0.7), 3.0)?;
        let e = format!("{vexp}*{vexp}");
        let t1 = format!("translational {{0.5*{}*{e}:.2f}} J ({}%)", n(p.mass), f3(100.0 / (1.0 + kk)));
        let t2 = format!("rotational {{0.5*{}*{}*{e}:.2f}} J ({}%)", n(p.mass), n(kk), f3(100.0 * kk / (1.0 + kk)));
        for t in [&t1, &t2] {
            crate::tools::text::check_template(d, t).map_err(|e| ToolError(format!("internal readout template: {}", e.0)))?;
        }
        c.text(d, "ke_trans_lbl", &t1, p2(bx1, by - bh - 30.0 / sp.w.sy), 20.0, C_VEL, "right")?;
        c.text(d, "ke_rot_lbl", &t2, p2(bx1, by - bh - 60.0 / sp.w.sy), 20.0, C_FORCE, "right")?;
    }
    let v_end = if p.flat { p.v } else { p.acc * p.t_phys };
    let om_end = if p.slip { p.alpha_s * p.t_phys } else { v_end / r };
    Ok(json!({"mode": "rolling", "mu": p.mu, "slips": p.slip, "regime": if p.slip { "slipping" } else { "rolling" }, "friction": p.f, "mu_min": p.mu_min, "alpha": if p.slip { json!(p.alpha_s) } else { json!(p.acc / r) }, "shape": shape.name(), "k": kk, "radius": r, "incline_deg": p.th, "flat": p.flat, "a": p.acc, "v": if p.flat { json!(p.v) } else { Value::Null },
        "v_end": v_end, "omega_end": om_end, "distance": p.dist, "revolution_time": if p.flat { json!(TAU * r / p.v) } else { Value::Null },
        "ke_trans_fraction": 1.0 / (1.0 + kk), "ke_rot_fraction": kk / (1.0 + kk), "scale": k, "trail_dots": ndots, "units": "m, s, m/s, rad/s, m/s^2",
        "marker": format!("{}_marker", c.id), "rolling_residual": m::rolling_residual(v_end, om_end, r)}))
}

/// `shapes`: several bodies race down identical inclines side by side, each lane with its own header and finish time.
#[allow(clippy::too_many_arguments)]
fn race_scene(d: &mut Doc, c: &mut Cx, sp: &Space, p: &Plan, id: &str, sz: f64, a: &RotationArgs, t0: f64, slow: f64, _dur: f64) -> Result<Value> {
    let n_l = p.lanes.len();
    let lane_w = (sp.x1 - sp.x0) / n_l as f64;
    let mut rows = vec![];
    let mut scale = 0.0;
    for (i, &(shape, acc, t_i)) in p.lanes.iter().enumerate() {
        let lsp = Space { x0: sp.x0 + i as f64 * lane_w, x1: sp.x0 + (i as f64 + 0.97) * lane_w, yb: sp.yb, hd: sp.hd, ay: sp.ay, w: sp.w.clone(), yh: sp.yh, oy: sp.oy };
        let mut lc = Cx { id: format!("{id}_l{i}"), wid: c.wid.clone(), start: c.start, created: vec![], look: c.look };
        let ltr = format!("{id}_t{i}");
        ensure_tracker(d, &ltr, 0.0)?;
        let lp = Plan { shape: Some(shape), acc, t_phys: t_i, fric: p.fric && i == p.lane, ..p.clone() };
        let mut la = a.clone();
        la.readouts = Some(false);
        la.trail = Some(false);
        la.energy = Some(false);
        let o = rolling_scene(d, &mut lc, &lsp, &lp, &ltr, sz, &la, t0, slow)?;
        scale = o["scale"].as_f64().unwrap_or(0.0);
        lc.text(d, "info", shape.name().trim_start_matches("solid "), lsp.head(0), 22.0, C_TEXT, "left")?;
        lc.text(d, "accel", &format!("a = {} m/s^2", f3(acc)), lsp.head(1), 22.0, C_ACC, "left")?;
        lc.text(d, "time", &format!("t = {} s", f3(t_i)), lsp.head(2), 22.0, C_BODY, "left")?;
        tween(d, &ltr, 0.0, t_i, t0, t_i / slow)?;
        c.created.extend(lc.created.iter().cloned());
        rows.push(json!({"shape": shape.name(), "k": shape.k(), "a": acc, "t": t_i, "v_end": acc * t_i, "lane": i}));
    }
    let mut order: Vec<usize> = (0..n_l).collect();
    order.sort_by(|&x, &y| p.lanes[x].2.partial_cmp(&p.lanes[y].2).unwrap());
    let sh = p.shape.unwrap_or(m::Shape::Cylinder);
    Ok(json!({"mode": "rolling", "race": rows, "order": order, "winner": p.lane, "winner_shape": sh.name(), "incline_deg": p.th, "distance": p.dist, "a": p.acc,
        "friction": p.f, "mu_min": p.mu_min, "scale": scale, "flat": false, "mass": p.mass, "radius": p.r, "units": "m, s, m/s, m/s^2, N"}))
}

/// x / y expressions of the contact point of a wheel with centre expressions `cx`, `cy`.
fn contact_x(cx: &str, rk: f64, nx: f64) -> String {
    format!("{}+{}", q_e(cx), q(-rk * nx))
}
fn contact_y(cy: &str, rk: f64, ay: f64, ny: f64) -> String {
    format!("{}+{}", q_e(cy), q(-ay * rk * ny))
}

/// Wrap an expression in parentheses (always).
fn q_e(e: &str) -> String {
    format!("({e})")
}

#[allow(clippy::too_many_arguments)]
fn banked_scene(d: &mut Doc, c: &mut Cx, sp: &Space, p: &Plan, tr: &str, sz: f64, a: &RotationArgs, g: f64) -> Result<Value> {
    let ay = sp.ay;
    let top = a.topview.unwrap_or(true);
    let th = p.th.to_radians();
    let (xl0, xl1) = (sp.x0, if top { sp.x0 + 0.52 * (sp.x1 - sp.x0) } else { sp.x1 });
    let wc_want = (0.85 * (xl1 - xl0)).min(0.75 * sp.hiso() / th.tan()) * sz / 0.9;
    let wc = wc_want.min(0.9 * (xl1 - xl0)).min(0.74 * sp.yh / ay / th.tan());
    check_fit(sz, wc_want, wc)?;
    let (ax, aya) = (xl0 + 0.08 * (xl1 - xl0), sp.yb + 0.04 * sp.hd);
    let (bx, by) = (ax + wc, aya + ay * wc * th.tan());
    let (ddx, ddy) = depth_off(sp, 22.0);
    if c.look {
        let tri: Vec<[String; 2]> = vec![p2(ax, aya), p2(bx, by), p2(bx, aya)];
        extrude(d, c, "road", "road thickness", &tri, C_GROUND, ddx, ddy, 3, true, 1.0)?;
    }
    c.poly(d, "road", "banked road cross-section", vec![p2(ax, aya), p2(bx, by), p2(bx, aya)], C_GROUND, Some(0.35), 4.0)?;
    if c.look {
        let id = format!("{}_road", c.id);
        set_style(d, &id, json!({"gradient": {"kind": "linear", "angle": 90, "stops": [look25::shade(C_GROUND, 0.4), look25::shade(C_GROUND, -0.25)]}, "shadow": {"dx": 3, "dy": 6, "blur": 10, "color": P_SHADOW, "opacity": 0.45}}));
        if let Some(o) = d.objects_mut().iter_mut().find(|o| o["id"] == id.as_str()) {
            o["fill_opacity"] = json!(1.0);
        }
    }
    // car: a box lying on the slope
    let (tx, ty, nx, ny) = (th.cos(), th.sin(), -th.sin(), th.cos());
    let (mx, my) = (ax + 0.5 * wc, aya + ay * 0.5 * wc * th.tan());
    let (wb, hb) = (0.2 * wc / th.cos(), 0.1 * wc / th.cos());
    let corner = |u: f64, v: f64| p2(mx + u * tx + v * nx, my + ay * (u * ty + v * ny));
    let car_pts = vec![corner(-wb / 2.0, 0.0), corner(wb / 2.0, 0.0), corner(wb / 2.0, hb), corner(-wb / 2.0, hb)];
    if c.look {
        extrude(d, c, "car", "car thickness", &car_pts, C_BODY, 0.6 * ddx, 0.6 * ddy, 3, true, 1.0)?;
    }
    c.poly(d, "car", "car", car_pts, C_BODY, Some(0.6), 4.0)?;
    if c.look {
        let id = format!("{}_car", c.id);
        set_style(d, &id, json!({"gradient": {"kind": "linear", "angle": 90, "stops": [look25::shade(C_BODY, 0.45), look25::shade(C_BODY, -0.25)]}, "highlight": {"opacity": 0.5, "width": 2}, "shadow": {"dx": 2, "dy": 5, "blur": 8, "color": P_SHADOW, "opacity": 0.5}}));
        if let Some(o) = d.objects_mut().iter_mut().find(|o| o["id"] == id.as_str()) {
            o["fill_opacity"] = json!(1.0);
        }
    }
    let (cmx, cmy) = (mx + hb / 2.0 * nx, my + ay * hb / 2.0 * ny);
    let lm = 0.25 * sp.hiso() * sz / 0.9;
    let mg = p.mass * g;
    let n_force = mg / th.cos();
    let f_net = mg * th.tan();
    let tipp = |dx: f64, dy: f64| p2(cmx + dx, cmy + ay * dy);
    c.dot(d, "cm", "centre of mass", p2(cmx, cmy), 5.0, C_TEXT, c.start)?;
    c.seg(d, "mg", p2(cmx, cmy), tipp(0.0, -lm), C_FORCE, 5.0, true, false)?;
    c.seg(d, "normal", p2(cmx, cmy), tipp(nx * lm / th.cos(), ny * lm / th.cos()), C_VEL, 5.0, true, false)?;
    c.seg(d, "net", p2(cmx, cmy), tipp(-lm * th.tan(), 0.0), C_NET, 6.0, true, false)?;
    c.seg(d, "to_centre", p2(cmx - lm * th.tan(), cmy), p2(xl0, cmy), C_MUTED, 3.0, false, true)?;
    c.text(d, "mg_lbl", &format!("mg = {} N", f3(mg)), tipp(0.02 * wc, -lm), 20.0, C_FORCE, "left")?;
    c.text(d, "normal_lbl", &format!("N = {} N", f3(n_force)), tipp(nx * lm / th.cos() + 0.02 * wc, ny * lm / th.cos()), 20.0, C_VEL, "left")?;
    c.text(d, "net_lbl", &format!("F_net = {} N", f3(f_net)), tipp(-lm * th.tan() - 0.01 * wc, 0.03 * lm), 20.0, C_NET, "right")?;
    c.text(d, "to_centre_lbl", &format!("towards the centre, r = {} m", f3(p.r)), p2(xl0, cmy - 28.0 / sp.w.sy), 18.0, C_MUTED, "left")?;
    // readouts
    let tan_t = th.tan();
    c.text(d, "ideal", &format!("ideal speed v = sqrt(r g tan(theta)) = {} m/s (r = {} m, theta = {} deg)", f3(p.v_ideal), f3(p.r), f3(p.th)), sp.head(0), 22.0, C_ACC, "left")?;
    c.text(d, "angle", &format!("tan(theta) = v^2/(r g) = {} m^2/s^2 / {} m^2/s^2, theta = {} deg", f3(p.v_ideal * p.v_ideal), f3(p.r * g), f3(p.th)), sp.head(1), 22.0, C_VEL, "left")?;
    let matched = (p.v - p.v_ideal).abs() <= 1e-6 * p.v_ideal.max(1.0);
    let car_txt = if matched { format!("car speed v = {} m/s: no friction needed, m v^2/r = {} N", f3(p.v), f3(p.mass * p.v * p.v / p.r)) } else { format!("car speed v = {} m/s is not the ideal speed: friction would be needed", f3(p.v)) };
    c.text(d, "car_info", &car_txt, sp.head(2), 22.0, if matched { C_BODY } else { C_FORCE }, "left")?;
    // top view
    if top {
        let rt = 0.4 * (0.44 * (sp.x1 - sp.x0)).min(sp.hiso());
        let (ctx, cty) = (sp.x1 - 0.5 * 0.46 * (sp.x1 - sp.x0), sp.yb + 0.5 * sp.hd);
        let ring: Vec<[String; 2]> = (0..48).map(|i| { let aa = TAU * i as f64 / 48.0; p2(ctx + rt * aa.cos(), cty + ay * rt * aa.sin()) }).collect();
        if c.look {
            let low = look25::shade(C_GROUND, -0.45);
            let ring_dn: Vec<[String; 2]> = ring.iter().map(|p| off(p, 0.0, -7.0 / sp.w.sy)).collect();
            c.poly(d, "track_edge", "track thickness", ring_dn, &low, None, 6.0)?;
        }
        c.poly(d, "track", "circular track, top view", ring, C_GROUND, None, 4.0)?;
        if c.look {
            set_style(d, &format!("{}_track", c.id), json!({"shadow": {"dx": 0, "dy": 0, "blur": 10, "color": C_GROUND, "opacity": 0.6}}));
        }
        c.dot(d, "axis", "centre of the circle", p2(ctx, cty), 5.0, C_TEXT, c.start)?;
        let psi = format!("{}*{tr}", n(p.v / p.r));
        let car = [format!("{}+{}*cos({psi})", q(ctx), q(rt)), format!("{}+{}*{}*sin({psi})", q(cty), q(ay), q(rt))];
        c.dot(d, "car_top", "car, top view", car.clone(), 10.0, C_BODY, c.start)?;
        if c.look {
            set_style(d, &format!("{}_car_top", c.id), json!({"shadow": {"dx": 0, "dy": 0, "blur": 14, "color": C_BODY, "opacity": 0.9}}));
        }
        let inw = [format!("({})-{}*cos({psi})", car[0], q(0.3 * rt)), format!("({})-{}*{}*sin({psi})", car[1], q(ay), q(0.3 * rt))];
        c.seg(d, "centripetal", car.clone(), inw.clone(), C_NET, 5.0, true, false)?;
        c.text(d, "centripetal_lbl", "F_net", [format!("({})-{}*cos({psi})", inw[0], q(0.22 * rt)), format!("({})-{}*{}*sin({psi})", inw[1], q(ay), q(0.22 * rt))], 18.0, C_NET, "center")?;
        let vel = [format!("({})-{}*sin({psi})", car[0], q(0.3 * rt)), format!("({})+{}*{}*cos({psi})", car[1], q(ay), q(0.3 * rt))];
        c.seg(d, "velocity", car.clone(), vel.clone(), C_VEL, 5.0, true, false)?;
        c.text(d, "velocity_lbl", "v", [format!("({})-{}*sin({psi})", vel[0], q(0.22 * rt)), format!("({})+{}*{}*cos({psi})", vel[1], q(ay), q(0.22 * rt))], 18.0, C_VEL, "center")?;
        c.seg(d, "radius_line", p2(ctx, cty), car, C_MUTED, 2.0, false, true)?;
        c.text(d, "top_lbl", &format!("top view: r = {} m, v = {} m/s, a = v^2/r = {} m/s^2", f3(p.r), f3(p.v), f3(p.v * p.v / p.r)), sp.head(3), 22.0, C_TEXT, "left")?;
    }
    Ok(json!({"mode": "banked", "theta_deg": p.th, "tan_theta": tan_t, "radius": p.r, "v_ideal": p.v_ideal, "v": p.v, "matched": matched, "mg": mg, "normal": n_force,
        "f_net": f_net, "f_centripetal": p.mass * p.v_ideal * p.v_ideal / p.r, "lap_time": TAU * p.r / p.v, "top_view": top, "units": "m, m/s, N, deg"}))
}
