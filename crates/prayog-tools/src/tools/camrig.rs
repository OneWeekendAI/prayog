//! Keyframed and variable-driven 3D cameras, and expression positions (time `t` and scene variables) for the 3D tools.
//!
//! The picture of a 3D world is a pure function of (scene, t): every vertex is written as an expression of camera
//! trackers (azimuth, elevation, distance, target, field of view), each tweened through the keyframes with the
//! easing of its segment. `CamTrack` is the same camera as plain Rust (`state_at`), used for the painter's-order
//! slices and by the tests.
use super::physics::{fade_out, fresh_check, reveal};
use crate::geom3d::*;
use crate::outcome::{Result, ToolError};
use crate::session::Doc;
use prayog_core::expr::Expr;
use prayog_core::ir::Ease;
use serde_json::{json, Value};

/// One camera keyframe. Fields left out keep the value of the previous key (the first key: the static camera).
#[derive(Debug, Clone, Default, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamKeyIn {
    /// Scene time in seconds (strictly increasing over the list). Before the first key the camera holds the first key; after the last it holds the last.
    pub t: f64,
    /// Degrees. Angles turn the short way round between keys (350 then 10 passes through 0).
    pub azimuth: Option<f64>,
    pub elevation: Option<f64>,
    /// Zoom: the distance from the target (smaller is closer). In an orthographic view it scales the picture the same way.
    pub distance: Option<f64>,
    /// Point the camera looks at.
    pub target: Option<[f64; 3]>,
    /// Vertical field of view in degrees (5 to 120): the lens zoom, independent of `distance`.
    pub fov: Option<f64>,
    /// Easing of the segment that ENDS at this key: "smooth" (ease in-out, default), "linear", "in" or "out" (ease-out).
    pub ease: Option<String>,
}

/// Camera parameters driven by an expression of the scene variables (so `anim_tween_var` moves the camera). A driven
/// parameter overrides the keyframes for that parameter.
#[derive(Debug, Clone, Default, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CamDrive {
    /// Degrees, e.g. "30 + 90*spin" with a variable `spin` made by var_add.
    pub azimuth: Option<String>,
    pub elevation: Option<String>,
    pub distance: Option<String>,
    pub fov: Option<String>,
    /// Target as three expressions, e.g. ["0", "0", "zc"].
    pub target: Option<[String; 3]>,
}

impl CamDrive {
    pub fn is_empty(&self) -> bool {
        self.azimuth.is_none() && self.elevation.is_none() && self.distance.is_none() && self.fov.is_none() && self.target.is_none()
    }
}

/// Callback that builds one camera parameter from its drive expression and a keyframe-state getter.
type OneFn<'a> = dyn FnMut(&str, &Option<String>, &dyn Fn(&CamState) -> f64) -> Param + 'a;

/// The camera numbers that can move.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CamState {
    pub az: f64,
    pub el: f64,
    pub dist: f64,
    pub target: Vec3,
    pub fov: f64,
}

impl CamState {
    pub fn of(c: &Camera) -> CamState {
        CamState { az: c.azimuth_deg, el: c.elevation_deg, dist: c.distance, target: c.target, fov: c.fov_deg }
    }
    pub fn apply(&self, base: &Camera) -> Camera {
        Camera { azimuth_deg: self.az, elevation_deg: self.el, distance: self.dist, target: self.target, fov_deg: self.fov, ..*base }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CamKey {
    pub t: f64,
    pub s: CamState,
    /// Easing of the segment ending at this key.
    pub ease: Ease,
}

/// The keyframed camera as a pure function of time.
#[derive(Debug, Clone, PartialEq)]
pub struct CamTrack {
    pub keys: Vec<CamKey>,
}

fn ease_of(name: &Option<String>) -> Result<Ease> {
    Ok(match name.as_deref().map(str::to_lowercase).as_deref() {
        None | Some("smooth") | Some("ease_in_out") | Some("in_out") | Some("ease-in-out") => Ease::Smooth,
        Some("linear") => Ease::Linear,
        Some("in") | Some("ease_in") | Some("ease-in") => Ease::In,
        Some("out") | Some("ease_out") | Some("ease-out") => Ease::Out,
        Some(o) => return Err(ToolError(format!("camera key ease `{o}` is not one of smooth, linear, in, out"))),
    })
}

fn ease_name(e: Ease) -> &'static str {
    match e {
        Ease::Linear => "linear",
        Ease::Smooth => "smooth",
        Ease::In => "in",
        Ease::Out => "out",
    }
}

/// The signed angle step from `from` to `to` the short way round (in -180..180).
pub fn short_way(from: f64, to: f64) -> f64 {
    (to - from + 180.0).rem_euclid(360.0) - 180.0
}

impl CamTrack {
    /// Validate `keys` (omitted fields inherit) and unwrap the angles so each step takes the short way round.
    pub fn build(start: CamState, keys: &[CamKeyIn]) -> Result<CamTrack> {
        if keys.is_empty() {
            return Err("camera.keys must not be empty".into());
        }
        if keys.len() > 200 {
            return Err("camera.keys: at most 200 keyframes".into());
        }
        let mut out: Vec<CamKey> = vec![];
        let mut prev = start;
        for (k, key) in keys.iter().enumerate() {
            if !(key.t.is_finite() && key.t >= 0.0) {
                return Err(ToolError(format!("camera.keys[{k}].t must be a time >= 0")));
            }
            if let Some(p) = out.last() {
                if key.t <= p.t {
                    return Err(ToolError(format!("camera.keys[{k}].t ({}) must be later than the previous key ({})", key.t, p.t)));
                }
            }
            let mut s = prev;
            if let Some(a) = key.azimuth {
                s.az = prev.az + short_way(prev.az, a);
            }
            if let Some(e) = key.elevation {
                s.el = e;
            }
            if let Some(d) = key.distance {
                s.dist = d;
            }
            if let Some(t) = key.target {
                s.target = Vec3::from_arr(t);
            }
            if let Some(f) = key.fov {
                s.fov = f;
            }
            let nums = [s.az, s.el, s.dist, s.target.x, s.target.y, s.target.z, s.fov];
            if !nums.iter().all(|v| v.is_finite()) {
                return Err(ToolError(format!("camera.keys[{k}]: every value must be a finite number")));
            }
            if !(-89.0..=89.0).contains(&s.el) {
                return Err(ToolError(format!("camera.keys[{k}].elevation must be between -89 and 89 degrees")));
            }
            if s.dist <= 0.1 {
                return Err(ToolError(format!("camera.keys[{k}].distance must be above 0.1")));
            }
            if !(5.0..=120.0).contains(&s.fov) {
                return Err(ToolError(format!("camera.keys[{k}].fov must be between 5 and 120 degrees")));
            }
            out.push(CamKey { t: key.t, s, ease: ease_of(&key.ease)? });
            prev = s;
        }
        Ok(CamTrack { keys: out })
    }

    /// The camera at scene time `t`: the first key before it, then each segment eased, the last key after.
    pub fn state_at(&self, t: f64) -> CamState {
        let k = &self.keys;
        if t <= k[0].t {
            return k[0].s;
        }
        for i in 0..k.len() - 1 {
            if t < k[i + 1].t {
                let u = k[i + 1].ease.apply((t - k[i].t) / (k[i + 1].t - k[i].t));
                let (a, b) = (k[i].s, k[i + 1].s);
                let l = |x: f64, y: f64| x + (y - x) * u;
                return CamState { az: l(a.az, b.az), el: l(a.el, b.el), dist: l(a.dist, b.dist), target: Vec3::new(l(a.target.x, b.target.x), l(a.target.y, b.target.y), l(a.target.z, b.target.z)), fov: l(a.fov, b.fov) };
            }
        }
        k[k.len() - 1].s
    }

    pub fn end(&self) -> f64 {
        self.keys[self.keys.len() - 1].t
    }
}

// ---------------------------------------------------------------- expressions of time and scene variables

/// Scene variables at the reference time, for evaluating expression positions at author time.
pub struct LiveCtx {
    pub vars: Vec<(String, f64)>,
    pub trackers: Vec<String>,
    pub t: f64,
    pub uses_t: std::cell::Cell<bool>,
    /// Scene time up to which the variable `t` runs (it holds its last value afterwards).
    pub until: f64,
}

impl LiveCtx {
    /// The variables of `scene` at time `t` (the tweens already on the timeline included).
    pub fn new(scene: &Value, t: f64) -> LiveCtx {
        let mut vars: Vec<(String, f64)> = match crate::session::check_scene(scene) {
            Ok(sc) => prayog_core::motion::tracker_values(&sc, t),
            Err(_) => scene.get("trackers").and_then(Value::as_object).map(|m| m.iter().map(|(k, v)| (k.clone(), v.as_f64().unwrap_or(0.0))).collect()).unwrap_or_default(),
        };
        let trackers: Vec<String> = vars.iter().map(|(k, _)| k.clone()).collect();
        if !trackers.iter().any(|k| k == "t") {
            vars.push(("t".into(), t));
        }
        LiveCtx { vars, trackers, t, uses_t: std::cell::Cell::new(false), until: t + 8.0 }
    }

    pub fn at_time(&self, scene: &Value, t: f64) -> LiveCtx {
        let c = LiveCtx::new(scene, t);
        c.uses_t.set(self.uses_t.get());
        LiveCtx { until: self.until, ..c }
    }

    /// Parse `src`; its variables must be `extra`, `t` or scene variables.
    pub fn parse(&self, src: &str, extra: &[&str], what: &str) -> Result<Expr> {
        let e = Expr::parse(src).map_err(|m| ToolError(format!("{what}: {m}")))?;
        let mut free = vec![];
        e.free_vars(&mut free);
        for v in &free {
            if v == "t" && !self.trackers.iter().any(|k| k == "t") {
                self.uses_t.set(true);
            } else if !(extra.contains(&v.as_str()) || self.trackers.iter().any(|k| k == v)) {
                let mut have: Vec<String> = extra.iter().map(|s| s.to_string()).collect();
                have.push("t".into());
                have.extend(self.trackers.iter().cloned());
                return Err(ToolError(format!("{what}: unknown variable `{v}` (have: {}; add a variable with var_add)", have.join(", "))));
            }
        }
        Ok(e)
    }

    /// Evaluate at the reference time with `extra` bindings.
    pub fn eval(&self, e: &Expr, extra: &[(&str, f64)]) -> f64 {
        let mut vs: Vec<(&str, f64)> = self.vars.iter().map(|(k, v)| (k.as_str(), *v)).collect();
        vs.extend(extra.iter().copied());
        e.eval(&vs).unwrap_or(f64::NAN)
    }
}

/// A coordinate: a number or an expression of `t` and scene variables.
#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
#[serde(untagged)]
pub enum Pos {
    N(f64),
    E(String),
}

/// A point whose coordinates may be expressions, with its value at the reference time.
pub struct LivePos {
    pub at: Vec3,
    pub expr: Option<[String; 3]>,
}

fn n(v: f64) -> String {
    if v < 0.0 {
        format!("({v})")
    } else {
        format!("{v}")
    }
}

/// Fully parenthesised source text of `e` that the scene expression parser reads back.
pub fn to_src(e: &Expr) -> String {
    use Expr::*;
    match e {
        Num(v) => n(*v),
        Var(s) => s.clone(),
        Neg(a) => format!("(-{})", to_src(a)),
        Add(a, b) => format!("({}+{})", to_src(a), to_src(b)),
        Sub(a, b) => format!("({}-{})", to_src(a), to_src(b)),
        Mul(a, b) => format!("({}*{})", to_src(a), to_src(b)),
        Div(a, b) => format!("({}/{})", to_src(a), to_src(b)),
        Pow(a, b) => format!("({}^{})", to_src(a), to_src(b)),
        Call(f, a) => format!("{}({})", call_name(f), to_src(a)),
        CallN(f, args) => format!("{}({})", f.name(), args.iter().map(to_src).collect::<Vec<_>>().join(",")),
    }
}

fn call_name(f: &prayog_core::expr::Func) -> String {
    // the Display of a call prints its name first: `sin(x)` -> "sin"
    let s = Expr::Call(*f, Box::new(Expr::Num(0.0))).to_string();
    s.split('(').next().unwrap_or("").to_string()
}

pub fn live_pos(p: &[Pos; 3], what: &str, cx: &LiveCtx) -> Result<LivePos> {
    let mut at = [0.0; 3];
    let mut ex: [String; 3] = Default::default();
    let mut any = false;
    for (i, c) in p.iter().enumerate() {
        match c {
            Pos::N(v) => {
                if !v.is_finite() {
                    return Err(ToolError(format!("{what}: coordinates must be finite")));
                }
                at[i] = *v;
                ex[i] = n(*v);
            }
            Pos::E(s) => {
                let e = cx.parse(s, &[], what)?;
                at[i] = cx.eval(&e, &[]);
                if !at[i].is_finite() {
                    return Err(ToolError(format!("{what}: `{s}` is not finite at the start time")));
                }
                ex[i] = to_src(&e.simplify());
                any = true;
            }
        }
    }
    Ok(LivePos { at: Vec3::from_arr(at), expr: any.then_some(ex) })
}

/// Set how long `t` runs: `animate_for` seconds after `start` (default 8, 0.5 to 500).
pub fn set_until(cx: &mut LiveCtx, start: f64, animate_for: Option<f64>) -> Result<()> {
    let d = animate_for.unwrap_or(8.0);
    if !(d.is_finite() && (0.5..=500.0).contains(&d)) {
        return Err("animate_for must be between 0.5 and 500 seconds".into());
    }
    cx.until = start + d;
    Ok(())
}

/// Make the scene variable `t` (seconds, a linear tween from 0 to `cx.until`) when an expression uses it and the
/// scene has none; a `t` made by an earlier call is extended when this call needs it longer.
pub fn ensure_time_var(d: &mut Doc, cx: &LiveCtx) {
    if !cx.uses_t.get() {
        return;
    }
    if d.scene.pointer("/trackers/t").is_none() {
        d.trackers_mut().insert("t".into(), json!(0.0));
        let aid = super::physics::action_id(d, "time_t");
        d.timeline_mut().push(json!({"id": aid, "action": "tween", "tracker": "t", "from": 0, "to": cx.until, "start": 0, "duration": cx.until, "ease": "linear"}));
    } else if let Some(a) = d.timeline_mut().iter_mut().find(|a| a["id"].as_str().is_some_and(|i| i.starts_with("time_t")) && a["tracker"] == "t") {
        if a["duration"].as_f64().unwrap_or(0.0) < cx.until {
            a["to"] = json!(cx.until);
            a["duration"] = json!(cx.until);
        }
    }
}

// ---------------------------------------------------------------- the camera plan

/// A validated camera path: keyframes and/or driven parameters, plus how to write them.
#[derive(Debug, Clone)]
pub struct RigPlan {
    pub base: Camera,
    pub track: Option<CamTrack>,
    pub drive: CamDrive,
    /// Tracker name prefix (`<id>_cam`).
    pub prefix: String,
    /// The scene has expression positions, so the camera must be written as a rig even if it never moves.
    pub live: bool,
    /// Seconds the keyed camera takes to finish (end of the last key), and the scene time it must cover for driven cameras.
    pub horizon: f64,
}

/// A rig plan when the camera has keys, driven parameters, an orbit to convert, or the scene has live positions.
pub fn rig_plan(cam0: Camera, keys: &Option<Vec<CamKeyIn>>, drive: &Option<CamDrive>, orbit: Option<(f64, Option<f64>, f64, f64)>, base: &str, live: bool, scene: &Value) -> Result<Option<RigPlan>> {
    let drive = drive.clone().unwrap_or_default();
    let start = CamState::of(&cam0);
    let track = match (keys, orbit) {
        (Some(_), Some(_)) => return Err("give either camera.keys or orbit, not both (an orbit is just two keys)".into()),
        (Some(k), None) => Some(CamTrack::build(start, k)?),
        (None, Some((az1, el1, duration, t0))) => {
            let ks = [
                CamKeyIn { t: t0, ..Default::default() },
                CamKeyIn { t: t0 + duration, azimuth: Some(az1), elevation: el1, ..Default::default() },
            ];
            Some(CamTrack::build(start, &ks)?)
        }
        (None, None) => None,
    };
    if track.is_none() && drive.is_empty() && !live {
        return Ok(None);
    }
    let cx = LiveCtx::new(scene, 0.0);
    for (name, v) in [("azimuth", &drive.azimuth), ("elevation", &drive.elevation), ("distance", &drive.distance), ("fov", &drive.fov)] {
        if let Some(s) = v {
            cx.parse(s, &[], &format!("camera.drive.{name}"))?;
        }
    }
    if let Some(t) = &drive.target {
        for (i, s) in t.iter().enumerate() {
            cx.parse(s, &[], &format!("camera.drive.target[{i}]"))?;
        }
    }
    let dur = scene.get("duration").and_then(Value::as_f64).unwrap_or(10.0);
    let horizon = track.as_ref().map_or(0.0, CamTrack::end).max(if drive.is_empty() { 0.0 } else { dur });
    Ok(Some(RigPlan { base: cam0, track, drive, prefix: format!("{base}_cam"), live, horizon }))
}

impl RigPlan {
    /// The parameters as the expression writer needs them, and the trackers + tweens that make them move.
    fn params(&self) -> (RigPath, Vec<(String, f64)>, Vec<Value>) {
        let mut trackers: Vec<(String, f64)> = vec![];
        let mut tweens: Vec<Value> = vec![];
        let b = CamState::of(&self.base);
        let mut one = |name: &str, drive: &Option<String>, get: &dyn Fn(&CamState) -> f64| -> Param {
            if let Some(e) = drive {
                return Param::Expr(e.clone());
            }
            let Some(tr) = &self.track else { return Param::Const(get(&b)) };
            let vals: Vec<f64> = tr.keys.iter().map(|k| get(&k.s)).collect();
            if vals.iter().all(|v| (*v - vals[0]).abs() < 1e-12) {
                return Param::Const(vals[0]);
            }
            let tn = format!("{}_{name}", self.prefix);
            trackers.push((tn.clone(), vals[0]));
            for i in 0..vals.len() - 1 {
                if (vals[i] - vals[i + 1]).abs() > 1e-12 {
                    let (k0, k1) = (&tr.keys[i], &tr.keys[i + 1]);
                    tweens.push(json!({"action": "tween", "tracker": tn, "from": vals[i], "to": vals[i + 1], "start": k0.t, "duration": k1.t - k0.t, "ease": ease_name(k1.ease), "_base": format!("{}_{name}", self.prefix)}));
                }
            }
            Param::Var(tn)
        };
        let d = &self.drive;
        let az = one("az", &d.azimuth, &|s| s.az);
        let el = one("el", &d.elevation, &|s| s.el);
        let dist = one("dist", &d.distance, &|s| s.dist);
        let fov = one("fov", &d.fov, &|s| s.fov);
        let tg = |i: usize, name: &str, one: &mut OneFn| -> Param {
            let drive = d.target.as_ref().map(|t| t[i].clone());
            match i {
                0 => one(name, &drive, &|s| s.target.x),
                1 => one(name, &drive, &|s| s.target.y),
                _ => one(name, &drive, &|s| s.target.z),
            }
        };
        let (tx, ty, tz) = (tg(0, "tx", &mut one), tg(1, "ty", &mut one), tg(2, "tz", &mut one));
        (RigPath { cam0: self.base, az, el, dist, target: [tx, ty, tz], fov }, trackers, tweens)
    }

    /// The camera at scene time `t`. `vars` are the scene variables at `t` (for driven parameters).
    pub fn camera_at(&self, t: f64, vars: &[(String, f64)]) -> Camera {
        let mut s = self.track.as_ref().map_or_else(|| CamState::of(&self.base), |k| k.state_at(t));
        let vs: Vec<(&str, f64)> = vars.iter().map(|(k, v)| (k.as_str(), *v)).chain(std::iter::once(("t", t))).collect();
        let ev = |src: &str| Expr::parse(src).ok().and_then(|e| e.eval(&vs).ok()).filter(|v| v.is_finite());
        let d = &self.drive;
        if let Some(v) = d.azimuth.as_deref().and_then(ev) {
            s.az = v;
        }
        if let Some(v) = d.elevation.as_deref().and_then(ev) {
            s.el = v.clamp(-89.0, 89.0);
        }
        if let Some(v) = d.distance.as_deref().and_then(ev) {
            s.dist = v.max(0.2);
        }
        if let Some(v) = d.fov.as_deref().and_then(ev) {
            s.fov = v.clamp(5.0, 120.0);
        }
        if let Some(tg) = &d.target {
            if let (Some(x), Some(y), Some(z)) = (ev(&tg[0]), ev(&tg[1]), ev(&tg[2])) {
                s.target = Vec3::new(x, y, z);
            }
        }
        s.apply(&self.base)
    }
}

/// Cut [t0, t1] into spans in each of which the camera stays within `thr` degrees of its middle direction (and about
/// the same distance): each span gets one painter's order. Returns (from, to) pairs covering t0.. (the last open).
pub fn epochs(cam_at: &dyn Fn(f64) -> Camera, t0: f64, t1: f64, max_n: usize) -> Vec<(f64, f64)> {
    if t1 <= t0 + 1e-9 {
        return vec![(t0, f64::INFINITY)];
    }
    let steps = 400usize;
    let dir = |t: f64| {
        let c = cam_at(t);
        (c.eye_dir(), c.distance, c.target)
    };
    let mut thr = 15.0f64;
    loop {
        let mut cuts = vec![t0];
        let mut r = dir(t0);
        for i in 1..=steps {
            let t = t0 + (t1 - t0) * i as f64 / steps as f64;
            let c = dir(t);
            let ang = r.0.dot(c.0).clamp(-1.0, 1.0).acos().to_degrees();
            let ratio = c.1 / r.1;
            let shift = (c.2 - r.2).len() / r.1;
            if ang > thr || !(0.6..=1.67).contains(&ratio) || shift > 0.3 {
                cuts.push(t);
                r = c;
            }
        }
        if cuts.len() <= max_n || thr > 400.0 {
            let mut out = vec![];
            for (i, c) in cuts.iter().enumerate() {
                out.push((*c, cuts.get(i + 1).copied().unwrap_or(f64::INFINITY)));
            }
            return out;
        }
        thr *= 1.4;
    }
}

/// Extra IR objects drawn on top of each slice (ids must start with the slice group id).
pub type Extra<'a> = &'a dyn Fn(&RigPath, &Camera, &str) -> Vec<Value>;

/// Write `sc` seen through the rig of `plan`. Every vertex is an expression of the camera trackers (and of `t` and
/// the scene variables for live positions); the draw order is re-chosen per slice of the camera path. Returns
/// (group ids, objects written, end time = the time the keyed camera arrives).
pub fn emit_rig(d: &mut Doc, base: &str, sc: &Scene3d, plan: &RigPlan, start: f64, cx: &LiveCtx, extra: Option<Extra>) -> Result<(Vec<String>, usize, f64)> {
    super::build::frame_for(d, None)?;
    ensure_time_var(d, cx);
    let (rig, trackers, tweens) = plan.params();
    for (name, init) in &trackers {
        if d.scene.pointer(&format!("/trackers/{name}")).is_some() {
            return Err(ToolError(format!("tracker `{name}` already exists: use another id")));
        }
        d.trackers_mut().insert(name.clone(), json!(init));
    }
    for mut tw in tweens {
        let b = tw.as_object_mut().and_then(|m| m.remove("_base")).and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
        let aid = super::physics::action_id(d, &format!("cam_{b}"));
        tw["id"] = json!(aid);
        d.timeline_mut().push(tw);
    }
    let sampler = crate::session::check_scene(&d.scene).ok();
    let vars_at = |t: f64| sampler.as_ref().map(|s| prayog_core::motion::tracker_values(s, t)).unwrap_or_default();
    let has_drive = !plan.drive.is_empty();
    let cam_at = |t: f64| plan.camera_at(t, &if has_drive { vars_at(t) } else { vec![] });
    let per = sc.render(&cam_at(start)).len().max(1);
    let max_n = (60000 / per).clamp(1, 40);
    let t_end = plan.horizon.max(start);
    let spans = epochs(&cam_at, start, t_end, max_n);
    let (mut groups, mut count) = (vec![], 0usize);
    let n = spans.len();
    for (j, (from, to)) in spans.iter().enumerate() {
        let mid = if to.is_finite() { (from + to) / 2.0 } else { (*from + t_end.max(*from)) / 2.0 };
        let cam = cam_at(mid);
        let items = sc.render(&cam);
        let gid = if n == 1 { base.to_string() } else { format!("{base}_f{j}") };
        fresh_check(d, &gid)?;
        let mut objs = to_ir_rig(&items, &gid, sc.look.flat, &rig, &cam, &sc.live);
        if let Some(x) = extra {
            objs.extend(x(&rig, &cam, &gid));
        }
        let ids: Vec<String> = objs.iter().map(|o| o["id"].as_str().unwrap_or("").to_string()).collect();
        for o in &objs {
            fresh_check(d, o["id"].as_str().unwrap_or(""))?;
            if let Some(n) = longest_text(o).filter(|n| *n > 1000) {
                return Err(ToolError(format!("a projected expression grew to {n} characters (limit 1024): shorten the x / y / z / at expressions or give the camera fewer driven parameters")));
            }
        }
        count += objs.len();
        d.objects_mut().extend(objs);
        d.objects_mut().push(json!({"id": gid, "label": format!("3D view {j}"), "type": "group", "children": ids}));
        if j == 0 {
            reveal(d, &gid, start, if n == 1 { 0.8 } else { 0.6 }, true);
        } else {
            reveal(d, &gid, *from, 0.0, true);
        }
        if j + 1 < n {
            fade_out(d, &gid, *to, 0.0);
        }
        groups.push(gid);
    }
    Ok((groups, count, t_end.max(start + 0.8)))
}

/// Length of the longest string inside `v`.
fn longest_text(v: &Value) -> Option<usize> {
    match v {
        Value::String(s) => Some(s.len()),
        Value::Array(a) => a.iter().filter_map(longest_text).max(),
        Value::Object(m) => m.iter().filter(|(k, _)| k.as_str() != "text").filter_map(|(_, x)| longest_text(x)).max(),
        _ => None,
    }
}
