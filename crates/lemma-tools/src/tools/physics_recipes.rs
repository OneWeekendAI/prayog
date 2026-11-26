//! Physics recipes (tier 3): each builds a complete, captioned physics beat sequence from the `phys_*` tools
//! (tier 2) and returns its key numbers so the lesson can quote them and `cas` can check them. A recipe
//! needs a scene (`scene_new`); it adds a title, a world, the motion and sequential captions, all timed.
use super::build::timeline_end;
use super::physics::*;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::{call_nested, ToolDef};
use crate::scene::find_object;
use crate::session::Session;
use crate::tool;
use crate::types::check_id;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

const PI: f64 = std::f64::consts::PI;

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!("recipe_projectile_range", "physics_recipes", 3, "Recipe: projectile range. Title, world, launched ball with velocity components, gravity arrow, peak and range markers and four captions. Returns range, peak_height, flight_time (checked by the closed forms v^2 sin(2a)/g, v^2 sin^2(a)/2g, 2 v sin(a)/g).", ProjArgs, r#"{"speed":20,"angle":45}"#, projectile_range),
        tool!("recipe_shm_spring", "physics_recipes", 3, "Recipe: mass on a spring with a synced x(t) graph. Returns period T = 2*pi*sqrt(m/k), omega, max_speed.", ShmRArgs, r#"{"mass":1,"k":4,"amplitude":1}"#, shm_spring),
        tool!("recipe_pendulum_period", "physics_recipes", 3, "Recipe: a pendulum with energy bars. Returns the period (RK4 above 10 degrees) and the small-angle period 2*pi*sqrt(L/g).", PendArgs, r#"{"length":2,"angle":30}"#, pendulum_period),
        tool!("recipe_inclined_plane", "physics_recipes", 3, "Recipe: block on an incline with weight components, normal, friction and net force. Returns the forces and the acceleration a = g (sin t - mu cos t).", InclArgs, r#"{"mass":2,"angle":30,"mu":0.2}"#, inclined_plane),
        tool!("recipe_newton_second_law", "physics_recipes", 3, "Recipe: F = ma. A block pushed by a force F (optional kinetic friction mu) with force and acceleration arrows; returns net force, a, v and s after `time` seconds.", NewtonArgs, r#"{"mass":2,"force":10}"#, newton_second_law),
        tool!("recipe_momentum_collision", "physics_recipes", 3, "Recipe: 1D collision of two blocks, elastic or inelastic (stick together), with velocity arrows. Returns momentum and kinetic energy before and after and the final velocities.", CollArgs, r#"{"m1":2,"v1":3,"m2":1,"v2":0,"kind":"elastic"}"#, momentum_collision),
        tool!("recipe_circular_motion", "physics_recipes", 3, "Recipe: uniform circular motion with tangential velocity and centripetal acceleration arrows. Returns v = 2*pi*r/T, a_c = v^2/r and F_c = m a_c.", CircArgs, r#"{"radius":2,"period":2,"mass":1}"#, circular_motion),
        tool!("recipe_energy_conservation", "physics_recipes", 3, "Recipe: a ball dropped (or thrown up) with KE / PE / total energy bars. Returns the total energy, impact speed and flight time.", EnergyArgs, r#"{"mass":1,"height":5}"#, energy_conservation),
    ]
}

// ---------------------------------------------------------------- builder

/// Seconds a caption needs to be read (matches the lint's reading speed, plus a little margin).
fn read_secs(text: &str) -> f64 {
    (text.chars().count() as f64 / crate::tools::lint::CHARS_PER_SEC).max(crate::tools::lint::MIN_CAPTION_SECS) + 0.35
}

/// Number to text with at most `dp` decimals, no trailing zeros.
fn fmt(v: f64, dp: usize) -> String {
    let s = format!("{v:.dp$}");
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
}

fn ceil_to(v: f64, step: f64) -> f64 {
    (v / step).ceil() * step
}

fn positive(v: f64, what: &str) -> Result<f64> {
    check_pos(v, what)?;
    Ok(v)
}

struct Pr<'a> {
    s: &'a mut Session,
    caller: &'static str,
    p: String,
    objs: Vec<String>,
    /// Start of the recipe (absolute seconds).
    t0: f64,
    /// Earliest start of the next caption.
    cap_free: f64,
    ncap: usize,
    captions: bool,
    end: f64,
}

impl<'a> Pr<'a> {
    fn new(s: &'a mut Session, caller: &'static str, id: &Option<String>, default: &str, start: Option<f64>, captions: Option<bool>) -> Result<Pr<'a>> {
        let p = id.clone().unwrap_or_else(|| default.to_string());
        check_id(&p)?;
        if p.len() > 12 || p.contains('.') {
            return Err(ToolError(format!("id `{p}` must be at most 12 characters without dots (it prefixes every part)")));
        }
        if find_object(s.scene(), &format!("{p}_world")).is_some() || find_object(s.scene(), &format!("{p}_title")).is_some() {
            return Err(ToolError(format!("id `{p}` is already used in this scene: pass another `id`")));
        }
        let t0 = start.unwrap_or_else(|| (timeline_end(s.doc()) * 10.0).round() / 10.0);
        Ok(Pr { s, caller, p, objs: vec![], t0, cap_free: t0 + 0.3, ncap: 0, captions: captions.unwrap_or(true), end: t0 })
    }

    fn id(&self, name: &str) -> String {
        format!("{}_{name}", self.p)
    }

    fn call(&mut self, tool: &str, args: Value) -> Result<Outcome> {
        let o = call_nested(self.s, self.caller, tool, args)?;
        for c in &o.created {
            if !self.objs.contains(c) {
                self.objs.push(c.clone());
            }
        }
        Ok(o)
    }

    fn title(&mut self, title: &Option<String>, default: &str) -> Result<()> {
        let t = title.clone().unwrap_or_else(|| default.to_string());
        if t.trim().is_empty() {
            return Ok(());
        }
        let id = self.id("title");
        self.call("text_title", json!({"id": id, "text": t}))?;
        let t0 = self.t0;
        self.call("anim_fade_in", json!({"target": id, "start": t0, "duration": 0.5}))?;
        Ok(())
    }

    /// Absolute time `rel` seconds into the recipe.
    fn at(&self, rel: f64) -> f64 {
        r3(self.t0 + rel)
    }

    fn world(&mut self, mut args: Value) -> Result<Outcome> {
        args["id"] = json!(self.id("world"));
        args["start"] = json!(self.at(0.2));
        self.call("phys_world", args)
    }

    fn wid(&self) -> String {
        self.id("world")
    }

    /// A caption shown from `from` (never before the previous caption is gone) for its reading time, at least until `min_end`.
    /// Returns the time its fade-out starts.
    fn caption(&mut self, text: &str, from: f64, min_end: f64) -> Result<f64> {
        let from = r3(from.max(self.cap_free));
        let end = r3(min_end.max(from + read_secs(text)));
        self.cap_free = end + 0.45;
        self.end = self.end.max(end + 0.4);
        if !self.captions {
            return Ok(end);
        }
        self.ncap += 1;
        let id = self.id(&format!("c{}", self.ncap));
        self.call("text_caption", json!({"id": id, "text": text}))?;
        self.call("anim_fade_in", json!({"target": id, "start": from, "duration": 0.4}))?;
        self.call("anim_fade_out", json!({"target": id, "start": end, "duration": 0.4}))?;
        Ok(end)
    }

    fn finish(self, summary: &str, mut data: Value) -> Result<Outcome> {
        data["prefix"] = json!(self.p);
        data["world"] = json!(self.wid());
        data["start"] = json!(r3(self.t0));
        data["end"] = json!(r3(self.end));
        data["objects"] = json!(self.objs);
        Ok(Outcome::new(summary.to_string()).created(self.objs).data(data))
    }
}

/// Fields every recipe shares.
macro_rules! rargs {
    ($(#[$m:meta])* $name:ident { $($body:tt)* }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Deserialize, JsonSchema)]
        #[serde(deny_unknown_fields)]
        pub struct $name {
            $($body)*
            /// Id prefix of every part (default: a short name for the recipe; at most 12 characters).
            pub id: Option<String>,
            /// Title at the top; "" for none (default: a fitting title).
            pub title: Option<String>,
            /// Start time in seconds (default: end of the timeline).
            pub start: Option<f64>,
            /// Add the explanatory captions (default true).
            pub captions: Option<bool>,
        }
    };
}

// ---------------------------------------------------------------- projectile_range

rargs!(
    /// Projectile range.
    ProjArgs {
        /// Launch speed in m/s.
        pub speed: f64,
        /// Launch angle in degrees above horizontal (0..90).
        pub angle: f64,
        /// Launch height in metres (default 0).
        pub height: Option<f64>,
        /// Gravity in m/s^2 (default 9.81).
        pub g: Option<f64>,
    }
);

fn projectile_range(s: &mut Session, a: ProjArgs) -> Result<Outcome> {
    positive(a.speed, "speed")?;
    if !(a.angle > 0.0 && a.angle < 90.0) {
        return Err(ToolError("angle must be between 0 and 90 degrees".into()));
    }
    let (g, h) = (a.g.unwrap_or(9.81), a.height.unwrap_or(0.0));
    positive(g, "g")?;
    if h < 0.0 {
        return Err(ToolError("height must not be negative".into()));
    }
    let th = a.angle.to_radians();
    let (vx, vy0) = (a.speed * th.cos(), a.speed * th.sin());
    let flight = (vy0 + (vy0 * vy0 + 2.0 * g * h).sqrt()) / g;
    let (range, peak) = (vx * flight, h + vy0 * vy0 / (2.0 * g));
    let x_max = ceil_to(range * 1.1, if range > 20.0 { 5.0 } else { 1.0 }).max(4.0);
    let y_max = ceil_to(peak * 1.35, if peak > 10.0 { 2.0 } else { 1.0 }).max(2.0);
    let slow = (7.5 / flight).clamp(1.0, 4.0);
    let mut r = Pr::new(s, "recipe_projectile_range", &a.id, "proj", a.start, a.captions)?;
    r.title(&a.title, "Projectile motion")?;
    r.world(json!({"x_max": x_max, "y_max": y_max, "g": g}))?;
    let (wid, bid) = (r.wid(), r.id("ball"));
    let t_start = r.at(0.9);
    let p = r.call("phys_projectile", json!({"id": bid, "world": wid, "speed": a.speed, "angle": a.angle, "height": h, "g": g, "time_scale": slow, "size": r4((0.03 * x_max).max(0.4)), "show_components": true, "start": t_start}))?;
    let d = p.data;
    let (fs, end) = (d["flight_starts"].as_f64().unwrap_or(0.0), d["end"].as_f64().unwrap_or(0.0));
    let gid = r.id("gravity");
    r.call("phys_vector", json!({"id": gid, "world": wid, "body": bid, "vx": 0, "vy": -g, "kind": "force", "label": "mg", "scale": r4(0.03 * x_max / g), "start": fs, "until": r3(end - 0.8)}))?;
    let t_peak = fs + d["time_to_peak"].as_f64().unwrap_or(0.0) * slow;
    let hs = if h > 0.0 { format!(" from {} m up", fmt(h, 1)) } else { String::new() };
    r.caption(&format!("Launched at {} m/s, {}° above horizontal{hs}.", fmt(a.speed, 1), fmt(a.angle, 1)), r.t0 + 0.3, 0.0)?;
    r.caption(&format!("Gravity pulls down: v_y falls {} m/s each second.", fmt(g, 1)), fs - 0.1, 0.0)?;
    r.caption(&format!("Peak: v_y = 0, H = {} m.", fmt(peak, 1)), t_peak, 0.0)?;
    r.caption(&format!("Range R = {} m.", fmt(range, 1)), end - 0.15, end + 1.4)?;
    r.end = r.end.max(end + 0.8);
    let data = json!({"range": d["range"], "peak_height": d["peak_height"], "flight_time": d["flight_time"], "time_to_peak": d["time_to_peak"], "impact_speed": d["impact_speed"], "speed": a.speed, "angle": a.angle, "g": g, "height": h, "motion_end": end});
    r.finish(&format!("projectile range: R = {} m, H = {} m, T = {} s", fmt(range, 2), fmt(peak, 2), fmt(flight, 2)), data)
}

// ---------------------------------------------------------------- shm_spring

rargs!(
    /// Spring-mass oscillator.
    ShmRArgs {
        /// Mass in kg.
        pub mass: f64,
        /// Spring constant in N/m.
        pub k: f64,
        /// Amplitude in metres.
        pub amplitude: f64,
        /// Periods to show (default 3).
        pub periods: Option<f64>,
    }
);

fn shm_spring(s: &mut Session, a: ShmRArgs) -> Result<Outcome> {
    for (v, w) in [(a.mass, "mass"), (a.k, "k"), (a.amplitude, "amplitude")] {
        positive(v, w)?;
    }
    let omega = (a.k / a.mass).sqrt();
    let period = 2.0 * PI / omega;
    let vmax = a.amplitude * omega;
    let x_max = 12f64.max(ceil_to(4.0 + 2.0 * a.amplitude, 1.0));
    let mut r = Pr::new(s, "recipe_shm_spring", &a.id, "shm", a.start, a.captions)?;
    r.title(&a.title, "Mass on a spring")?;
    r.world(json!({"x_max": x_max, "y_max": x_max / 5.0, "rect": [80, 90, 1120, 224], "scale_bar": false}))?;
    let (wid, sid) = (r.wid(), r.id("sp"));
    let t_start = r.at(0.4);
    let p = r.call("phys_shm", json!({"id": sid, "world": wid, "mass": a.mass, "k": a.k, "amplitude": a.amplitude, "periods": a.periods.unwrap_or(3.0), "time_scale": r4(2.6 / period), "block_size": r4(0.8 * x_max / 12.0), "graph_rect": [80, 400, 1120, 200], "start": t_start}))?;
    let (ms, end) = (p.data["motion_starts"].as_f64().unwrap_or(0.0), p.data["end"].as_f64().unwrap_or(0.0));
    r.caption(&format!("A {} kg block on a spring, k = {} N/m, is pulled {} m and let go.", fmt(a.mass, 2), fmt(a.k, 2), fmt(a.amplitude, 2)), r.t0 + 0.4, 0.0)?;
    r.caption(&format!("T = 2π√(m/k) = {} s: it repeats every {} s.", fmt(period, 2), fmt(period, 2)), ms + 1.0, 0.0)?;
    r.caption(&format!("Fastest at equilibrium: v_max = Aω = {} m/s.", fmt(vmax, 2)), ms + 1.5, end)?;
    let data = json!({"period": r6(period), "omega": r6(omega), "frequency": r6(1.0 / period), "max_speed": r6(vmax), "max_acceleration": r6(a.amplitude * omega * omega), "motion_end": end});
    r.finish(&format!("spring SHM: T = {} s", fmt(period, 3)), data)
}

// ---------------------------------------------------------------- pendulum_period

rargs!(
    /// Pendulum.
    PendArgs {
        /// String length in metres.
        pub length: f64,
        /// Release angle in degrees (up to 80).
        pub angle: f64,
        /// Gravity in m/s^2 (default 9.81).
        pub g: Option<f64>,
        /// Periods to show (default 3).
        pub periods: Option<f64>,
    }
);

fn pendulum_period(s: &mut Session, a: PendArgs) -> Result<Outcome> {
    positive(a.length, "length")?;
    if !(a.angle > 0.0 && a.angle <= 80.0) {
        return Err(ToolError("angle must be between 0 and 80 degrees".into()));
    }
    let g = a.g.unwrap_or(9.81);
    positive(g, "g")?;
    let y_max = r4(a.length + 1.2);
    let wx = r4(1.25 * y_max);
    let t_small = 2.0 * PI * (a.length / g).sqrt();
    let mut r = Pr::new(s, "recipe_pendulum_period", &a.id, "pend", a.start, a.captions)?;
    r.title(&a.title, "The pendulum")?;
    r.world(json!({"x_min": -wx, "x_max": wx, "y_max": y_max, "g": g, "rect": [60, 100, 760, 304]}))?;
    let (wid, pid) = (r.wid(), r.id("pd"));
    let t_start = r.at(0.4);
    let p = r.call("phys_pendulum", json!({"id": pid, "world": wid, "length": a.length, "angle": a.angle, "g": g, "periods": a.periods.unwrap_or(3.0), "time_scale": r4(2.5 / t_small * 1.14), "energy_bars": true, "bars_rect": [900, 110, 300, 300], "start": t_start}))?;
    let d = p.data;
    let (period, small, end) = (d["period"].as_f64().unwrap_or(t_small), d["period_small_angle"].as_f64().unwrap_or(t_small), d["end"].as_f64().unwrap_or(0.0));
    let ss = d["swing_starts"].as_f64().unwrap_or(0.0);
    r.caption(&format!("A {} m pendulum is released from {}°.", fmt(a.length, 2), fmt(a.angle, 1)), r.t0 + 0.4, 0.0)?;
    let c2 = if a.angle > 10.0 {
        format!("Small swings: T ≈ 2π√(L/g) = {} s. At {}° it is {} s.", fmt(small, 2), fmt(a.angle, 0), fmt(period, 2))
    } else {
        format!("T = 2π√(L/g) = {} s, whatever the mass.", fmt(small, 2))
    };
    r.caption(&c2, ss + 0.5, 0.0)?;
    r.caption("Energy swaps between PE and KE; the total is constant.", ss + 1.0, end)?;
    let data = json!({"period": d["period"], "period_small_angle": d["period_small_angle"], "mode": d["mode"], "energy_drift": d["energy_drift"], "total_energy": d["total_energy"], "max_speed": d["max_speed"], "length": a.length, "angle": a.angle, "g": g, "motion_end": end});
    r.finish(&format!("pendulum: T = {} s (small angle {} s)", fmt(period, 3), fmt(small, 3)), data)
}

// ---------------------------------------------------------------- inclined_plane

rargs!(
    /// Block on an incline.
    InclArgs {
        /// Mass in kg.
        pub mass: f64,
        /// Incline angle in degrees (1 to 80).
        pub angle: f64,
        /// Coefficient of kinetic/static friction (default 0).
        pub mu: Option<f64>,
        /// Gravity in m/s^2 (default 9.81).
        pub g: Option<f64>,
    }
);

fn inclined_plane(s: &mut Session, a: InclArgs) -> Result<Outcome> {
    positive(a.mass, "mass")?;
    if !(1.0..=80.0).contains(&a.angle) {
        return Err(ToolError("angle must be between 1 and 80 degrees (for 0 use phys_free_body)".into()));
    }
    let (g, mu) = (a.g.unwrap_or(9.81), a.mu.unwrap_or(0.0));
    positive(g, "g")?;
    let mut r = Pr::new(s, "recipe_inclined_plane", &a.id, "incl", a.start, a.captions)?;
    r.title(&a.title, "Block on an inclined plane")?;
    let fid = r.id("fbd");
    let t_start = r.at(0.3);
    let p = r.call("phys_free_body", json!({"id": fid, "mass": a.mass, "angle": a.angle, "mu": mu, "g": g, "components": true, "start": t_start}))?;
    let d = p.data;
    let f = |k: &str| d[k].as_f64().unwrap_or(0.0);
    let end = f("end");
    let slide = d["sliding"].as_bool().unwrap_or(false);
    r.caption(&format!("A {} kg block on a {}° slope{}.", fmt(a.mass, 2), fmt(a.angle, 1), if mu > 0.0 { format!(", μ = {}", fmt(mu, 2)) } else { String::new() }), r.t0 + 0.4, 0.0)?;
    r.caption(&format!("Weight splits: mg sin θ = {} N down the slope, mg cos θ = {} N into it.", fmt(f("weight_along_slope"), 1), fmt(f("weight_into_slope"), 1)), r.t0 + 3.0, 0.0)?;
    let c3 = if !slide {
        format!("Friction holds it: net force 0, it stays at rest.")
    } else if mu > 0.0 {
        format!("Friction f = μN = {} N, so F_net = {} N and a = {} m/s².", fmt(f("friction"), 1), fmt(f("net_force"), 1), fmt(f("acceleration").abs(), 2))
    } else {
        format!("F_net = mg sin θ = {} N, so a = g sin θ = {} m/s².", fmt(f("net_force"), 1), fmt(f("acceleration").abs(), 2))
    };
    r.caption(&c3, end - 2.0, end + 0.5)?;
    let data = json!({"weight": d["weight"], "normal": d["normal"], "friction": d["friction"], "weight_along_slope": d["weight_along_slope"], "weight_into_slope": d["weight_into_slope"], "net_force": d["net_force"], "acceleration": d["acceleration"], "sliding": d["sliding"], "direction": d["direction"], "mass": a.mass, "angle": a.angle, "mu": mu, "g": g});
    r.finish(&format!("incline: a = {} m/s^2", fmt(f("acceleration"), 3)), data)
}

// ---------------------------------------------------------------- newton_second_law

rargs!(
    /// F = ma on a block.
    NewtonArgs {
        /// Mass in kg.
        pub mass: f64,
        /// Applied force in newtons.
        pub force: f64,
        /// Kinetic friction coefficient (default 0).
        pub mu: Option<f64>,
        /// Seconds of motion to show (default 2).
        pub time: Option<f64>,
        /// Gravity in m/s^2 (default 9.81).
        pub g: Option<f64>,
    }
);

fn newton_second_law(s: &mut Session, a: NewtonArgs) -> Result<Outcome> {
    positive(a.mass, "mass")?;
    positive(a.force, "force")?;
    let (g, mu, time) = (a.g.unwrap_or(9.81), a.mu.unwrap_or(0.0), a.time.unwrap_or(2.0));
    positive(g, "g")?;
    positive(time, "time")?;
    if mu < 0.0 {
        return Err(ToolError("mu must not be negative".into()));
    }
    let fr = mu * a.mass * g;
    let net = a.force - fr;
    if net <= 1e-9 {
        return Err(ToolError(format!("the force {} N does not beat friction {} N: the block would not move", fmt(a.force, 2), fmt(fr, 2))));
    }
    let acc = net / a.mass;
    let (v, dist) = (acc * time, 0.5 * acc * time * time);
    let x0 = 1.0;
    // After `time` seconds the push stops (force arrow and a arrow fade) and the block coasts: at constant
    // velocity, or, with friction, slowing down at mu*g. The motion never ends while a force arrow is shown.
    let d_fric = mu * g;
    let coast = if d_fric > 1e-9 { (v / d_fric).min(2.0) } else { 2.0 };
    let coast_dist = v * coast - 0.5 * d_fric * coast * coast;
    let x_max = ceil_to(x0 + dist + coast_dist + 2.5, 2.0).max(10.0);
    let y_max = (x_max / 4.0).max(3.0);
    let size = r4(0.05 * x_max);
    let slow = 2.5;
    let mut r = Pr::new(s, "recipe_newton_second_law", &a.id, "n2", a.start, a.captions)?;
    r.title(&a.title, "Newton's second law")?;
    r.world(json!({"x_max": x_max, "y_max": y_max, "g": g}))?;
    let (wid, bid, tr) = (r.wid(), r.id("blk"), r.id("t"));
    // tracker u runs 0 .. time + coast; the position is 1/2 a u^2 while pushed, then coasts from s = u - time
    let cs = format!("min({tr},{})", fmt(time, 6));
    let xe = format!("{}+0.5*{}*{cs}^2+{}*max(0,{tr}-{})-0.5*{}*max(0,{tr}-{})^2", fmt(x0, 4), fmt(acc, 6), fmt(v, 6), fmt(time, 6), fmt(d_fric, 6), fmt(time, 6));
    let t_body = r.at(0.9);
    r.s.edit(|d| ensure_tracker(d, &tr, 0.0))?;
    r.call("phys_body", json!({"id": bid, "world": wid, "kind": "block", "x": xe, "y": r4(size * 0.3), "size": size, "label": format!("m = {} kg", fmt(a.mass, 2)), "start": t_body}))?;
    let t_move = r.at(1.8);
    let t_off = r3(t_move + time * slow);
    let t_end = r3(t_move + (time + coast) * slow);
    let (ks, ka) = (r4(0.07 * x_max / a.force), r4(0.07 * x_max / acc));
    let fid = r.id("force");
    r.call("phys_vector", json!({"id": fid, "world": wid, "body": bid, "vx": a.force, "vy": 0, "kind": "force", "label": format!("F = {} N", fmt(a.force, 1)), "scale": ks, "start": t_body + 0.4, "until": t_off}))?;
    if fr > 1e-9 {
        // friction acts for the whole motion; it fades when the block comes to rest (or the clip ends)
        let fr_id = r.id("fric");
        r.call("phys_vector", json!({"id": fr_id, "world": wid, "body": bid, "vx": -fr, "vy": 0, "kind": "force", "label": format!("f = {} N", fmt(fr, 1)), "scale": ks, "start": t_body + 0.4, "until": t_end}))?;
    }
    let aid = r.id("acc");
    r.call("phys_vector", json!({"id": aid, "world": wid, "at": [xe, r4(size * 0.3 + 0.9 * size + 0.4)], "vx": acc, "vy": 0, "kind": "acceleration", "label": format!("a = {} m/s²", fmt(acc, 2)), "scale": ka, "start": t_move - 0.4, "until": t_off}))?;
    r.s.edit(|d| tween(d, &tr, 0.0, time + coast, t_move, (time + coast) * slow))?;
    r.caption(&format!("{} N pushes a {} kg block.", fmt(a.force, 1), fmt(a.mass, 2)), r.t0 + 0.3, 0.0)?;
    let c2 = if fr > 1e-9 { format!("F_net = F − f = {} N, a = F_net/m = {} m/s².", fmt(net, 1), fmt(acc, 2)) } else { format!("F = ma, so a = F/m = {} m/s².", fmt(acc, 2)) };
    r.caption(&c2, t_move - 0.5, 0.0)?;
    r.caption(&format!("After {} s: v = {} m/s, s = {} m.", fmt(time, 1), fmt(v, 1), fmt(dist, 1)), t_off - 2.4, t_off)?;
    let c4 = if fr > 1e-9 { format!("Force removed: only friction acts, so the block slows (a = −{} m/s²).", fmt(d_fric, 2)) } else { format!("Force removed: a = 0, block coasts at {} m/s.", fmt(v, 1)) };
    r.caption(&c4, t_off, t_end - 0.2)?;
    r.end = r.end.max(t_end + 0.5);
    let data = json!({"net_force": r6(net), "acceleration": r6(acc), "friction": r6(fr), "velocity": r6(v), "distance": r6(dist), "time": time, "mass": a.mass, "force": a.force, "force_removed": t_off, "motion_end": t_end});
    r.finish(&format!("F = ma: a = {} m/s^2", fmt(acc, 3)), data)
}

// ---------------------------------------------------------------- momentum_collision

rargs!(
    /// 1D collision.
    CollArgs {
        /// Mass of the moving block in kg.
        pub m1: f64,
        /// Its velocity in m/s (positive, to the right).
        pub v1: f64,
        /// Mass of the second block in kg.
        pub m2: f64,
        /// Its velocity in m/s (default 0; must be below v1).
        pub v2: Option<f64>,
        /// `elastic` (default) or `inelastic` (they stick together).
        pub kind: Option<String>,
    }
);

fn momentum_collision(s: &mut Session, a: CollArgs) -> Result<Outcome> {
    positive(a.m1, "m1")?;
    positive(a.m2, "m2")?;
    positive(a.v1, "v1")?;
    let v2 = a.v2.unwrap_or(0.0);
    if v2 >= a.v1 {
        return Err(ToolError("v2 must be below v1 so that the first block catches the second".into()));
    }
    let kind = a.kind.clone().unwrap_or_else(|| "elastic".into());
    if kind != "elastic" && kind != "inelastic" {
        return Err(ToolError("kind must be `elastic` or `inelastic`".into()));
    }
    let (m1, m2, v1) = (a.m1, a.m2, a.v1);
    let (u1, u2) = if kind == "elastic" {
        (((m1 - m2) * v1 + 2.0 * m2 * v2) / (m1 + m2), ((m2 - m1) * v2 + 2.0 * m1 * v1) / (m1 + m2))
    } else {
        let u = (m1 * v1 + m2 * v2) / (m1 + m2);
        (u, u)
    };
    let (p0, p1) = (m1 * v1 + m2 * v2, m1 * u1 + m2 * u2);
    let (k0, k1) = (0.5 * m1 * v1 * v1 + 0.5 * m2 * v2 * v2, 0.5 * m1 * u1 * u1 + 0.5 * m2 * u2 * u2);
    let (w, tc, tpost) = (1.2, 2.0, 2.0);
    let slow = 1.5;
    let x10 = 1.5;
    let x20 = x10 + w + (v1 - v2) * tc;
    let ttot = tc + tpost;
    let xs = |t: f64| (x10 + v1 * t + (u1 - v1) * (t - tc).max(0.0), x20 + v2 * t + (u2 - v2) * (t - tc).max(0.0));
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    for i in 0..=40 {
        let (p, q) = xs(ttot * i as f64 / 40.0);
        lo = lo.min(p.min(q) - w / 2.0);
        hi = hi.max(p.max(q) + w / 2.0);
    }
    let (x_min, x_max) = ((lo - 1.0).floor().min(0.0), ceil_to(hi + 1.0, 2.0));
    let y_max = ((x_max - x_min) / 4.0).max(3.5);
    let (xa, xb) = (format!("{}+{}*{{t}}+{}*max(0,{{t}}-{})", fmt(x10, 4), fmt(v1, 6), fmt(u1 - v1, 6), fmt(tc, 4)), format!("{}+{}*{{t}}+{}*max(0,{{t}}-{})", fmt(x20, 4), fmt(v2, 6), fmt(u2 - v2, 6), fmt(tc, 4)));
    let mut r = Pr::new(s, "recipe_momentum_collision", &a.id, "coll", a.start, a.captions)?;
    r.title(&a.title, if kind == "elastic" { "Elastic collision" } else { "Inelastic collision" })?;
    r.world(json!({"x_min": x_min, "x_max": x_max, "y_max": y_max}))?;
    let (wid, tr) = (r.wid(), r.id("t"));
    r.s.edit(|d| ensure_tracker(d, &tr, 0.0))?;
    let (xa, xb) = (xa.replace("{t}", &tr), xb.replace("{t}", &tr));
    let size = r4(w);
    let (b1, b2) = (r.id("b1"), r.id("b2"));
    let tb = r.at(0.9);
    r.call("phys_body", json!({"id": b1, "world": wid, "kind": "block", "x": xa, "size": size, "label": format!("{} kg", fmt(m1, 2)), "start": tb}))?;
    r.call("phys_body", json!({"id": b2, "world": wid, "kind": "block", "x": xb, "size": size, "label": format!("{} kg", fmt(m2, 2)), "color": "#b39ddb", "start": tb}))?;
    let vmax = v1.abs().max(u1.abs()).max(u2.abs()).max(v2.abs());
    let k = r4(0.05 * (x_max - x_min) / vmax);
    let tm = r.at(1.8);
    // the two arrows ride at different heights above their blocks so their labels never meet
    for (id, xe, row, v, u, lab) in [(r.id("v1"), xa.clone(), 1.7, v1, u1, "v1"), (r.id("v2"), xb.clone(), 2.5, v2, u2, "v2")] {
        let vx = format!("({})+({})*step({tr}-{})", fmt(v, 6), fmt(u - v, 6), fmt(tc, 4));
        r.call("phys_vector", json!({"id": id, "world": wid, "at": [xe, row], "vx": vx, "vy": 0, "kind": "velocity", "label": lab, "scale": k, "start": if v.abs() < 1e-9 { tm + tc * slow } else { tm - 0.4 }, "until": r3(tm + ttot * slow - 0.1)}))?;
    }
    r.s.edit(|d| tween(d, &tr, 0.0, ttot, tm, ttot * slow))?;
    let tcoll = tm + tc * slow;
    r.caption(&format!("{} kg at {} m/s hits {} kg{}.", fmt(m1, 2), fmt(v1, 1), fmt(m2, 2), if v2 == 0.0 { " at rest".to_string() } else { format!(" moving at {} m/s", fmt(v2, 1)) }), r.t0 + 0.3, 0.0)?;
    r.caption(&format!("Momentum is conserved: p = {} kg·m/s.", fmt(p0, 2)), tcoll - 0.5, 0.0)?;
    let c3 = if kind == "elastic" {
        format!("Elastic: KE kept ({} J). v1 = {} m/s, v2 = {} m/s.", fmt(k0, 1), fmt(u1, 2), fmt(u2, 2))
    } else {
        format!("They stick: v = p/(m1+m2) = {} m/s. KE {} J to {} J.", fmt(u1, 2), fmt(k0, 1), fmt(k1, 1))
    };
    r.caption(&c3, tcoll + 0.3, tm + ttot * slow + 0.5)?;
    r.end = r.end.max(tm + ttot * slow + 0.8);
    let data = json!({"kind": kind, "p_before": r6(p0), "p_after": r6(p1), "ke_before": r6(k0), "ke_after": r6(k1), "v1_after": r6(u1), "v2_after": r6(u2), "collision_time": r3(tcoll), "motion_end": r3(tm + ttot * slow)});
    r.finish(&format!("{kind} collision: p = {} kg m/s, v1' = {} m/s, v2' = {} m/s", fmt(p0, 3), fmt(u1, 3), fmt(u2, 3)), data)
}

// ---------------------------------------------------------------- circular_motion

rargs!(
    /// Uniform circular motion.
    CircArgs {
        /// Radius in metres.
        pub radius: f64,
        /// Period in seconds.
        pub period: f64,
        /// Mass in kg (default 1).
        pub mass: Option<f64>,
        /// Revolutions to show (default 2).
        pub revolutions: Option<f64>,
    }
);

fn circular_motion(s: &mut Session, a: CircArgs) -> Result<Outcome> {
    positive(a.radius, "radius")?;
    positive(a.period, "period")?;
    let (m, rad) = (a.mass.unwrap_or(1.0), a.radius);
    positive(m, "mass")?;
    let revs = a.revolutions.unwrap_or(2.0);
    positive(revs, "revolutions")?;
    let w = 2.0 * PI / a.period;
    let (v, ac) = (w * rad, w * w * rad);
    let fc = m * ac;
    let slow = 3.5 / a.period;
    let caps = [
        format!("A {} kg ball circles at radius {} m, period {} s.", fmt(m, 2), fmt(rad, 2), fmt(a.period, 2)),
        format!("Constant speed v = 2πr/T = {} m/s, direction changing.", fmt(v, 2)),
        format!("So it accelerates inward: a = v²/r = {} m/s².", fmt(ac, 2)),
        format!("Centripetal force F = ma = {} N.", fmt(fc, 2)),
    ];
    // the motion lasts as long as the captions need to be read: whole revolutions, so it ends where it began
    let read: f64 = caps.iter().map(|c| read_secs(c) + 0.45).sum();
    let revs = revs.max(((read - 1.5) / (a.period * slow)).ceil());
    let dur = revs * a.period * slow;
    let (wx, wy) = (2.2 * rad, 1.45 * rad);
    let mut r = Pr::new(s, "recipe_circular_motion", &a.id, "circ", a.start, a.captions)?;
    r.title(&a.title, "Circular motion")?;
    r.world(json!({"x_min": -wx, "x_max": wx, "y_min": -wy, "y_max": wy, "ground": false, "scale_bar": false, "axis_labels": false}))?;
    let (wid, ph) = (r.wid(), r.id("phi"));
    // the axes would cross at the centre with tick labels everywhere: keep only the coordinate frame
    r.s.edit(|d| {
        d.objects_mut().iter_mut().filter(|o| o["id"] == wid.as_str()).for_each(|o| o["show"] = json!(false));
        Ok(())
    })?;
    r.s.edit(|d| ensure_tracker(d, &ph, 0.0))?;
    let t_obj = r.at(0.7);
    let (path, cen, rad_lbl) = (r.id("path"), r.id("centre"), r.id("r_lbl"));
    r.s.edit(|d| {
        put(d, json!({"id": path, "label": "circular path", "type": "parametric", "on": wid, "x": format!("{}*cos(s)", fmt(rad, 6)), "y": format!("{}*sin(s)", fmt(rad, 6)), "s_range": [0, 6.283185], "color": C_MUTED, "width": 2, "dash": [8, 6]}));
        put(d, json!({"id": cen, "type": "point", "on": wid, "x": "0", "y": "0", "radius": 4, "color": C_MUTED}));
        put(d, text_obj(&rad_lbl, &wid, &format!("r = {} m, T = {} s", fmt(rad, 2), fmt(a.period, 2)), [n_(-2.1 * rad), n_(1.2 * rad)], 22.0, C_MUTED, "left"));
        reveal(d, &path, t_obj, 0.6, false);
        reveal(d, &cen, t_obj, 0.4, true);
        reveal(d, &rad_lbl, t_obj + 0.3, 0.5, false);
        Ok(())
    })?;
    r.objs.extend([path, cen, rad_lbl]);
    let bid = r.id("ball");
    r.call("phys_body", json!({"id": bid, "world": wid, "kind": "ball", "x": format!("{}*cos({ph})", fmt(rad, 6)), "y": format!("{}*sin({ph})", fmt(rad, 6)), "size": r4(0.2 * rad), "start": r.at(1.0)}))?;
    let t_move = r.at(1.8);
    let (vid, aid) = (r.id("vel"), r.id("acc"));
    r.call("phys_vector", json!({"id": vid, "world": wid, "body": bid, "vx": format!("-{}*sin({ph})", fmt(v, 6)), "vy": format!("{}*cos({ph})", fmt(v, 6)), "kind": "velocity", "label": "v", "scale": r4(0.5 * rad / v), "start": t_move - 0.5, "until": r3(t_move + dur - 0.2)}))?;
    r.call("phys_vector", json!({"id": aid, "world": wid, "body": bid, "vx": format!("-{}*cos({ph})", fmt(ac, 6)), "vy": format!("-{}*sin({ph})", fmt(ac, 6)), "kind": "acceleration", "label": "a_c", "scale": r4(0.5 * rad / ac), "start": t_move - 0.5, "until": r3(t_move + dur - 0.2)}))?;
    r.s.edit(|d| tween(d, &ph, 0.0, revs * 2.0 * PI, t_move, dur))?;
    r.caption(&caps[0], r.t0 + 0.3, 0.0)?;
    r.caption(&caps[1], t_move, 0.0)?;
    r.caption(&caps[2], t_move + 2.0, 0.0)?;
    r.caption(&caps[3], t_move + 4.0, t_move + dur)?;
    r.end = r.end.max(t_move + dur + 0.6);
    let data = json!({"speed": r6(v), "centripetal_acceleration": r6(ac), "centripetal_force": r6(fc), "omega": r6(w), "period": a.period, "radius": rad, "mass": m, "motion_end": r3(t_move + dur)});
    r.finish(&format!("circular motion: v = {} m/s, a_c = {} m/s^2", fmt(v, 3), fmt(ac, 3)), data)
}

fn n_(v: f64) -> String {
    crate::tools::build::n(v)
}

// ---------------------------------------------------------------- energy_conservation

rargs!(
    /// Energy conservation of a falling or thrown ball.
    EnergyArgs {
        /// Mass in kg.
        pub mass: f64,
        /// Starting height in metres.
        pub height: f64,
        /// Initial upward speed in m/s (default 0: a drop).
        pub v0: Option<f64>,
        /// Gravity in m/s^2 (default 9.81).
        pub g: Option<f64>,
    }
);

fn energy_conservation(s: &mut Session, a: EnergyArgs) -> Result<Outcome> {
    positive(a.mass, "mass")?;
    positive(a.height, "height")?;
    let (g, v0, h, m) = (a.g.unwrap_or(9.81), a.v0.unwrap_or(0.0), a.height, a.mass);
    positive(g, "g")?;
    if v0 < 0.0 {
        return Err(ToolError("v0 must not be negative (it is the upward speed)".into()));
    }
    let flight = (v0 + (v0 * v0 + 2.0 * g * h).sqrt()) / g;
    let hmax = h + v0 * v0 / (2.0 * g);
    let e_tot = m * g * h + 0.5 * m * v0 * v0;
    let v_imp = (v0 * v0 + 2.0 * g * h).sqrt();
    let y_max = ceil_to(hmax * 1.2, 1.0).max(3.0);
    let ppm = 440.0 / y_max;
    let wmet = 4.0;
    let (rw, rx) = (wmet * ppm, 490.0 - wmet * ppm / 2.0);
    let slow = (4.5 / flight).clamp(1.0, 5.0);
    let mut r = Pr::new(s, "recipe_energy_conservation", &a.id, "energy", a.start, a.captions)?;
    r.title(&a.title, "Conservation of energy")?;
    r.world(json!({"x_max": wmet, "y_max": y_max, "g": g, "rect": [r4(rx), 100, r4(rw), 440], "scale_bar": false}))?;
    let (wid, tr, bid) = (r.wid(), r.id("t"), r.id("ball"));
    r.s.edit(|d| ensure_tracker(d, &tr, 0.0))?;
    let ye = format!("{}+{}*{tr}-{}*{tr}^2", fmt(h, 6), fmt(v0, 6), fmt(0.5 * g, 6));
    let speed = format!("abs({}-{}*{tr})", fmt(v0, 6), fmt(g, 6));
    let tb = r.at(0.7);
    r.call("phys_body", json!({"id": bid, "world": wid, "kind": "ball", "x": 2, "y": ye, "size": r4(0.07 * y_max), "start": tb}))?;
    let bars = r.id("bars");
    r.call("phys_energy_bars", json!({"id": bars, "mass": m, "speed": speed, "height": ye.clone(), "g": g, "e_max": r4(1.15 * e_tot), "start": tb}))?;
    let t_move = r.at(1.8);
    let vid = r.id("vel");
    let vs = r4(0.1 * y_max / v_imp);
    let sy = get_world(r.s.doc(), &wid)?.sy;
    let clear = ground_clear_time(&|t| h + v0 * t - 0.5 * g * t * t, &|t| v0 - g * t, vs, sy, flight).map_or(f64::MAX, |t| t * slow - 0.1);
    r.call("phys_vector", json!({"id": vid, "world": wid, "body": bid, "vx": 0, "vy": format!("{}-{}*{tr}", fmt(v0, 6), fmt(g, 6)), "kind": "velocity", "label": "v", "scale": vs, "start": t_move - 0.3, "until": r3((t_move + flight * slow - 0.1).min(t_move + clear))}))?;
    r.s.edit(|d| tween(d, &tr, 0.0, flight, t_move, flight * slow))?;
    let c1 = if v0 > 0.0 { format!("A {} kg ball is thrown up at {} m/s from {} m.", fmt(m, 2), fmt(v0, 1), fmt(h, 1)) } else { format!("A {} kg ball is released from {} m.", fmt(m, 2), fmt(h, 1)) };
    r.caption(&c1, r.t0 + 0.3, 0.0)?;
    r.caption(&format!("PE and KE trade places; the total stays {} J.", fmt(e_tot, 1)), t_move, 0.0)?;
    let end = t_move + flight * slow;
    r.caption(&format!("On the ground: all KE, v = {} m/s.", fmt(v_imp, 2)), end - 0.9, end + 1.4)?;
    r.end = r.end.max(end + 0.8);
    let data = json!({"total_energy": r6(e_tot), "pe_start": r6(m * g * h), "ke_start": r6(0.5 * m * v0 * v0), "impact_speed": r6(v_imp), "ke_impact": r6(0.5 * m * v_imp * v_imp), "flight_time": r6(flight), "max_height": r6(hmax), "motion_end": r3(end)});
    r.finish(&format!("energy conservation: E = {} J, v = {} m/s at the ground", fmt(e_tot, 2), fmt(v_imp, 2)), data)
}
