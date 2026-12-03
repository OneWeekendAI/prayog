//! Physics toolset, part 2: motion tools. `phys_projectile` and `phys_shm` are closed form (positions are
//! expressions of a physical-time tracker, so playback is exact and scrubbable). `phys_pendulum` is closed
//! form for small angles and RK4-sampled keyframes for large ones (see `crate::physics`).
use super::build::n;
use super::physics::*;
use super::physics_look::{ball_style, box_style, is_25d, put_contact_shadow, set_style};
use super::physics_fbd::{build_energy_bars, EnergySpec};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::{integrate, sample_trace, upward_zero_crossings};
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use crate::types::Coord;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!("phys_projectile", "physics", 2, "A projectile with a closed-form path: launch speed, angle (degrees) and height. Draws the moving ball, a growing trail, optional velocity vector with components, and peak and range markers. Returns range, peak height, flight time.", ProjectileArgs, r#"{"speed":20,"angle":45,"height":0,"id":"proj","show_components":true}"#, phys_projectile),
        tool!("phys_free_fall", "physics", 2, "Vertical free fall (dropped, or thrown up/down with v0) from a height: y = h + v0 t - g t^2 / 2. Ghost dots of the ball's position every `mark_every` seconds (default 0.5) labelled t = 0.5 s ..., optional velocity arrow and live readout; the tracker `<id>_t` counts physical seconds. Returns fall time and impact speed (v^2 = v0^2 + 2 g h).", FreeFallArgs, r#"{"height":20,"id":"ff","mark_every":0.5,"velocity":true}"#, phys_free_fall),
        tool!("phys_kinematics", "physics", 2, "1D constant-acceleration motion: a cart on the world's ground with its velocity and acceleration arrows, and synced x-t and v-t graphs (curve grows, a dot rides on it). x = x0 + u t + a t^2 / 2, v = u + a t. The tracker `<id>_t` counts physical seconds, so text_value can show t, v, x live. Returns displacement, final speed and the tracker.", KinematicsArgs, r#"{"u":2,"a":1.5,"time":4,"id":"kin"}"#, phys_kinematics),
        tool!("phys_shm", "physics", 2, "A spring-mass system on the ground: a zig-zag spring that stretches with the block, and a synced x(t) graph. T = 2*pi*sqrt(m/k). Returns period, omega, max speed and acceleration.", ShmArgs, r#"{"mass":1,"k":4,"amplitude":1,"id":"spring"}"#, phys_shm),
        tool!("phys_pendulum", "physics", 2, "A pendulum: small-angle closed form or RK4 keyframes for large angles (mode auto picks by angle). Optional energy bars. Returns the period (measured from the RK4 trace in rk4 mode), the small-angle period and the energy drift.", PendulumArgs, r#"{"length":1.5,"angle":30,"id":"pend","periods":2}"#, phys_pendulum),
    ]
}

fn finite(v: f64, what: &str) -> Result<()> {
    if v.is_finite() {
        Ok(())
    } else {
        Err(ToolError(format!("{what} must be a finite number")))
    }
}

/// `a + b*s` as an expression string, folding plain numbers.
fn lin(a: f64, b: f64, s: &str) -> String {
    if b == 0.0 {
        n(a)
    } else if a == 0.0 {
        format!("({})*{s}", n(b))
    } else {
        format!("({})+({})*{s}", n(a), n(b))
    }
}

// ---------------------------------------------------------------- phys_projectile

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProjectileArgs {
    /// Id of the ball group (default `proj`); other parts are `<id>_path`, `<id>_v` ...
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// Launch speed in m/s (> 0).
    pub speed: f64,
    /// Launch angle above the horizontal in degrees (-90 to 90).
    pub angle: f64,
    /// Launch height of the ball's centre above the ground in metres (default 0).
    pub height: Option<f64>,
    /// Launch x in metres (default: the world's left edge).
    pub x0: Option<f64>,
    /// Gravity in m/s^2 (default: the world's `g`).
    pub g: Option<f64>,
    /// Playback seconds per physical second (default 1; 2 = slow motion).
    pub time_scale: Option<f64>,
    /// Seconds the motion lasts on screen; sets the playback speed, so it replaces `time_scale` (give one of the two).
    pub duration: Option<f64>,
    /// Fade every object this tool created out over 0.45 s, ending when the motion ends (default false). The world is kept for later beats.
    pub fade_out: Option<bool>,
    /// Draw the velocity vector with its x and y components (default false).
    pub show_components: Option<bool>,
    /// Peak and range markers with labels (default true).
    pub markers: Option<bool>,
    /// Growing dashed trail behind the ball (default true).
    pub trail: Option<bool>,
    /// Icon for the moving body: `ball`, `block` or `cart` (default `ball`).
    pub body: Option<String>,
    /// Ball diameter in metres (default 0.4).
    pub size: Option<f64>,
    /// Palette role or hex for the whole run: ball, trail, peak/range markers and run label (default: yellow ball, green markers).
    pub color: Option<String>,
    /// Text beside the run, in its colour, drawn above the apex (e.g. `30 deg`). To compare runs in one world: call the tool once per run with
    /// distinct ids (`start: 0` plays them together), a `color` and a `label` each, and `markers: false` where the peak/range labels would collide.
    pub label: Option<String>,
    /// Live readout at the world's top-right: `true` for `t` and speed, or a template such as `v = {v:.1f} m/s`
    /// (placeholders t, v, vx, vy, x, y). Default false.
    pub readout: Option<ReadoutArg>,
    /// Reveal time of the ball (default: end of the timeline); the flight starts 0.6 s later.
    pub start: Option<f64>,
    /// `2.5d` (default, or the world's style): shaded ball with a ground contact shadow that follows it and shrinks with height, glowing trail, ringed markers with a drop line. `flat` is the plain look without style data.
    pub style: Option<String>,
}

fn phys_projectile(s: &mut Session, a: ProjectileArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "proj".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    check_pos(a.speed, "speed")?;
    finite(a.angle, "angle")?;
    if !(-90.0..=90.0).contains(&a.angle) {
        return Err(ToolError("angle is in degrees above the horizontal, from -90 to 90".into()));
    }
    let h = a.height.unwrap_or(0.0);
    if !(h >= 0.0 && h.is_finite()) {
        return Err(ToolError("height must be >= 0 (metres above the ground)".into()));
    }
    check_duration(a.duration, a.time_scale)?;
    let slow_arg = a.time_scale.unwrap_or(1.0);
    check_pos(slow_arg, "time_scale")?;
    let mut size = a.size.unwrap_or(0.4);
    let mut data = json!({});
    let mut created = vec![];
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let look = is_25d(&w, &a.style)?;
        if look && a.size.is_none() {
            // the subject fills the frame: a ball is about 5-6% of the frame width across
            let vw = d.scene.pointer("/viewport/w").and_then(Value::as_f64).unwrap_or(1280.0);
            size = size.max(super::look25::subject_size_m(vw, w.sx));
        }
        let g = gval(d, a.g);
        check_pos(g, "g")?;
        let th = a.angle.to_radians();
        let (vx, vy0) = (a.speed * th.cos(), a.speed * th.sin());
        let flight = (vy0 + (vy0 * vy0 + 2.0 * g * h).sqrt()) / g;
        if flight <= 1e-9 {
            return Err(ToolError("the projectile has no flight: it starts on the ground and is not going up".into()));
        }
        let slow = a.duration.map_or(slow_arg, |dd| dd / flight);
        let x0 = a.x0.unwrap_or(w.x[0]);
        let range = vx * flight;
        let t_peak = (vy0 / g).max(0.0);
        let peak = h + vy0 * t_peak - 0.5 * g * t_peak * t_peak;
        if x0 + range > w.x[1] + 1e-9 || peak > w.y[1] + 1e-9 {
            return Err(ToolError(format!("the projectile would leave the world: it reaches x = {} m and y = {} m but the world ends at x_max {} m, y_max {} m: enlarge the world (x_max >= {}, y_max >= {})", n(x0 + range), n(peak), n(w.x[1]), n(w.y[1]), n((x0 + range).ceil()), n(peak.ceil()))));
        }
        let tr = format!("{id}_t");
        fresh_check(d, &id)?;
        ensure_tracker(d, &tr, 0.0)?;
        let (xe, ye) = (lin(x0, vx, &tr), format!("{}+({})*{tr}-{}*{tr}^2", n(h), n(vy0), n(0.5 * g)));
        let start = default_start(d, a.start);
        let run_col = color_of(&a.color, d, C_BODY)?;
        let mark_col = color_of(&a.color, d, C_ACC)?;
        let bk = body_kind(&a.body, "ball", &["ball", "block", "cart"])?;
        let fs = if look { 25.0 } else { 22.0 };
        let px = super::look25::Px { sx: w.sx, sy: w.sy };
        let floor = super::look25::Floor::default();
        let ball_r = (size * w.sx / 2.0).clamp(5.0, 60.0);
        if look {
            // behind the body: a soft shadow on the floor thrown away from the key light, and an occlusion halo at contact
            let (sid, aid) = (format!("{id}_shadow"), format!("{id}_ao"));
            fresh_check(d, &aid)?;
            let rx = if bk == "ball" { ball_r * 1.5 } else { body_left_reach(&bk, size) * w.sx };
            put(d, super::look25::contact_shadow(&sid, &wid, px, &xe, &ye, rx, rx * 0.3, peak.max(h).max(1.0), floor.far_px));
            put(d, super::look25::ao_halo(&aid, &wid, px, &xe, &ye, rx * 0.8, rx * 0.22, (size * 2.0).max(1.0)));
            for i in [&sid, &aid] {
                reveal(d, i, start, 0.5, true);
            }
            created.extend([sid, aid]);
        }
        let is_ball_look = look && bk == "ball";
        make_body(d, &BodyArgs { id: id.clone(), kind: Some(bk.clone()), world: Some(wid.clone()), x: Some(Coord::Expr(xe.clone())), y: Some(Coord::Expr(ye.clone())), size: Some(size), label: None, color: a.color.clone(), start: Some(start), reveal: Some(true), style: is_ball_look.then(|| "none".to_string()) })?;
        if is_ball_look {
            // a lit sphere: dark base disc, light toward the key light, specular spot, cool rim
            set_style(d, &format!("{id}_shape"), super::look25::sphere_base_style(&run_col));
            let parts = super::look25::sphere_overlays(&id, &wid, px, 0.0, 0.0, ball_r, &run_col);
            let kids: Vec<String> = parts.iter().filter_map(|o| o["id"].as_str().map(str::to_string)).collect();
            for k in &kids {
                fresh_check(d, k)?;
            }
            super::look25::put_all(d, parts)?;
            super::look25::attach_to_group(d, &id, &kids);
        } else if look {
            set_style(d, &id, box_style());
        }
        created.push(id.clone());
        let t0 = start + 0.6;
        if a.trail.unwrap_or(true) {
            let pid = format!("{id}_path");
            fresh_check(d, &pid)?;
            if look {
                // a lit ribbon: soft shadow on the floor, wide glow, bright core, thin white highlight
                let gl = format!("{id}_glow");
                let (sh, hi) = (format!("{id}_path_shadow"), format!("{id}_path_hi"));
                for i in [&gl, &sh, &hi] {
                    fresh_check(d, i)?;
                }
                let hexp = |s: &str| format!("{}+({})*{s}-{}*{s}^2", n(h), n(vy0), n(0.5 * g));
                let k = (floor.far_px * 0.7 / w.sy) / peak.max(h).max(1.0);
                put(d, json!({"id": sh, "label": "trail shadow", "type": "parametric", "on": wid,
                    "x": format!("{}+{}*max(0,{})", lin(x0, vx, "s"), n(super::look25::OBL_DY), hexp("s")),
                    "y": format!("min({},{}*max(0,{}))", n(floor.far_px * 0.7 / w.sy), n(k), hexp("s")), "s_range": [0, tr], "color": super::look25::SHADOW, "width": 7, "opacity": "0.3"}));
                put(d, json!({"id": gl, "label": "trail glow", "type": "parametric", "on": wid, "x": lin(x0, vx, "s"),
                    "y": hexp("s"), "s_range": [0, tr], "color": run_col, "width": 16, "opacity": "0.2"}));
                put(d, json!({"id": hi, "label": "trail highlight", "type": "parametric", "on": wid, "x": lin(x0, vx, "s"),
                    "y": hexp("s"), "s_range": [0, tr], "color": "#fff4d6", "width": 1.6, "opacity": "0.8"}));
                for i in [&sh, &gl] {
                    reveal(d, i, start, 0.3, true);
                }
                put(d, json!({"id": pid, "label": "trajectory", "type": "parametric", "on": wid, "x": lin(x0, vx, "s"),
                    "y": hexp("s"), "s_range": [0, tr], "color": run_col, "width": 5.5}));
                reveal(d, &hi, start, 0.3, true);
                created.extend([sh, gl, hi]);
            } else {
                put(d, json!({"id": pid, "label": "trajectory", "type": "parametric", "on": wid, "x": lin(x0, vx, "s"),
                    "y": format!("{}+({})*s-{}*s^2", n(h), n(vy0), n(0.5 * g)), "s_range": [0, tr], "color": run_col, "width": 3, "dash": [8, 6]}));
            }
            reveal(d, &pid, start, 0.3, true);
            created.push(pid);
        }
        if is_ball_look {
            // the ball is drawn over its own trail
            let mut order = vec![format!("{id}_shape")];
            order.extend(["lit", "spec", "rim"].iter().map(|p| format!("{id}_{p}")));
            order.push(id.clone());
            super::look25::raise(d, &order);
        }
        if a.show_components.unwrap_or(false) {
            let vid = format!("{id}_v");
            let k = (0.12 * (w.x[1] - w.x[0]) / a.speed).max(1e-6);
            let translate = body_translate(d, &id)?;
            build_vector(d, &VecSpec { id: vid.clone(), world: wid.clone(), translate, vx: n(vx), vy: format!("({})-{}*{tr}", n(vy0), n(g)), color: C_VEL.into(), label: "v".into(), scale: k, components: true, start: start + 0.3, until: Some(((t0 + flight * slow - 0.6).min(t0 + ground_clear_time(&|t| h + vy0 * t - 0.5 * g * t * t, &|t| vy0 - g * t, k, w.sy, flight).map_or(f64::MAX, |t| t * slow - 0.1))).max(start + 1.2)), clear: body_half_extent(d, &id, &w) })?;
            created.push(vid);
        }
        if a.markers.unwrap_or(true) {
            let (hit, hlab) = (t0 + t_peak * slow, format!("H = {} m", r3_s(peak)));
            let (pk, pl) = (format!("{id}_peak"), format!("{id}_peak_lbl"));
            let (rg, rl) = (format!("{id}_range"), format!("{id}_range_lbl"));
            for i in [&pk, &pl, &rg, &rl] {
                fresh_check(d, i)?;
            }
            put(d, json!({"id": pk, "type": "point", "on": wid, "x": n(x0 + vx * t_peak), "y": n(peak), "radius": if look { 10 } else { 5 }, "color": mark_col}));
            if look {
                set_style(d, &pk, json!({"gradient": {"kind": "radial", "stops": ["lighter:0.6", "darker:0.2"]}, "shadow": {"dx": 0, "dy": 0, "blur": 12, "color": mark_col, "opacity": 0.9}, "border": {"color": "#ffffff", "width": 1.5}}));
                if peak > 0.2 {
                    let dp = format!("{id}_peak_drop");
                    fresh_check(d, &dp)?;
                    put(d, json!({"id": dp, "label": "height guide", "type": "segment", "on": wid, "from": [n(x0 + vx * t_peak), n(peak)], "to": [n(x0 + vx * t_peak), "0"], "color": mark_col, "width": 1.5, "dash": [3, 6], "opacity": "0.55"}));
                    reveal(d, &dp, hit, 0.3, true);
                    created.push(dp);
                }
            }
            put(d, text_obj(&pl, &wid, &hlab, [n(x0 + vx * t_peak), n(peak + 22.0 / w.sy)], fs, &mark_col, "center"));
            put(d, json!({"id": rg, "type": "point", "on": wid, "x": n(x0 + range), "y": "0", "radius": if look { 7 } else { 3 }, "color": mark_col}));
            if look {
                set_style(d, &rg, json!({"gradient": {"kind": "radial", "stops": ["lighter:0.6", "darker:0.2"]}, "shadow": {"dx": 0, "dy": 0, "blur": 10, "color": mark_col, "opacity": 0.9}, "border": {"color": "#ffffff", "width": 1.5}}));
            }
            // the trajectory comes down onto the landing point: put the label beside it, not on the descending line.
            // Right of the point when there is room; otherwise left of it and above the line (it descends to the right).
            let rtxt = format!("R = {} m", r3_s(range));
            let rw_px = prayog_core::text::text_width(&rtxt, fs as f32) as f64;
            let (rhalf, land) = (rw_px / 2.0 / w.sx, x0 + range);
            let (rx, ry) = if land + (10.0 + rw_px) / w.sx <= w.x[1] {
                (land + 10.0 / w.sx + rhalf, 14.0 / w.sy)
            } else {
                let slope_px = ((vy0 - g * flight) / vx.abs().max(1e-9)).abs() * w.sy / w.sx;
                (land - 6.0 / w.sx - rhalf, (14.0 + slope_px * (rw_px + 10.0)) / w.sy)
            };
            put(d, text_obj(&rl, &wid, &rtxt, [n(rx), n(ry)], fs, &mark_col, "center"));
            reveal(d, &pk, hit, 0.3, true);
            reveal(d, &pl, hit, 0.3, true);
            reveal(d, &rg, t0 + flight * slow, 0.3, true);
            reveal(d, &rl, t0 + flight * slow, 0.3, true);
            created.extend([pk, pl, rg, rl]);
        }
        if let Some(l) = &a.label {
            // above the apex; above the peak label when the markers are on
            let lid = format!("{id}_label");
            fresh_check(d, &lid)?;
            let lift = if a.markers.unwrap_or(true) { 46.0 } else { 24.0 };
            put(d, text_obj(&lid, &wid, l, [n(x0 + vx * t_peak), n(peak + lift / w.sy)], fs, &run_col, "center"));
            reveal(d, &lid, start, 0.4, false);
            created.push(lid);
        }
        let pv = format!("sqrt(({})^2+(({})-{}*{tr})^2)", n(vx), n(vy0), n(g));
        add_readout(d, &id, &wid, &w, &a.readout, &[("t", tr.clone()), ("v", pv), ("vx", n(vx)), ("vy", format!("(({})-{}*{tr})", n(vy0), n(g))), ("x", format!("({xe})")), ("y", format!("({ye})"))], "t = {t:.1f} s   v = {v:.1f} m/s", start, &mut created)?;
        tween(d, &tr, 0.0, flight, t0, flight * slow)?;
        let (imp_vx, imp_vy) = (vx, vy0 - g * flight);
        data = json!({"id": id, "time": tr, "range": r6(range), "peak_height": r6(peak), "flight_time": r6(flight), "time_to_peak": r6(t_peak),
            "vx": r6(vx), "vy0": r6(vy0), "impact_speed": r6(imp_vx.hypot(imp_vy)), "g": g, "x0": x0,
            "x_expr": xe, "y_expr": ye, "speed_expr": format!("sqrt(({})^2+(({})-{}*{tr})^2)", n(vx), n(vy0), n(g)), "height_expr": ye,
            "start": start, "flight_starts": r3(t0), "end": r3(t0 + flight * slow), "time_scale": r6(slow)});
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, t0 + flight * slow);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    Ok(Outcome::new(format!("projectile `{id}`: range {} m, peak {} m, flight {} s", data["range"], data["peak_height"], data["flight_time"])).created(created).data(data))
}

fn r3_s(v: f64) -> String {
    let r = (v * 100.0).round() / 100.0;
    format!("{}", if r == 0.0 { 0.0 } else { r })
}

// ---------------------------------------------------------------- phys_shm

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ShmArgs {
    /// Icon for the oscillating mass: `block` (default), `spring_end` (block with a hook the spring attaches to), `cart` (with wheels) or `ball`.
    pub body: Option<String>,
    /// Id of the block group (default `spring`); parts are `<id>_spring`, `<id>_graph` ...
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// Mass in kg.
    pub mass: f64,
    /// Spring constant in N/m.
    pub k: f64,
    /// Amplitude in metres: the block is released from rest at x_eq + amplitude.
    pub amplitude: f64,
    /// x of the wall in metres (default: world left edge + 0.4).
    pub wall_x: Option<f64>,
    /// x of the block centre at equilibrium (default: wall + amplitude + 2.2).
    pub x_eq: Option<f64>,
    /// Number of periods to play (default 3).
    pub periods: Option<f64>,
    /// Playback seconds per physical second (default: one period lasts about 2 s).
    pub time_scale: Option<f64>,
    /// Seconds the motion lasts on screen; sets the playback speed, so it replaces `time_scale` (give one of the two).
    pub duration: Option<f64>,
    /// Fade every object this tool created out over 0.45 s, ending when the motion ends (default false). The world is kept for later beats.
    pub fade_out: Option<bool>,
    /// Block width in metres (default 0.8).
    pub block_size: Option<f64>,
    /// Draw the synced x(t) graph (default true).
    pub graph: Option<bool>,
    /// Mark the period on the x(t) graph: a double arrow between two successive peaks labelled `T = 3.14 s` (the true 2 pi sqrt(m/k)), shown once those peaks are drawn (default true; needs the graph and at least one period).
    pub period_mark: Option<bool>,
    /// `[x, y, w, h]` of the graph axes (default: below the world).
    pub graph_rect: Option<[f64; 4]>,
    /// Live readout at the world top-right: `true` for `t` and `x`, or a template such as `v = {v:.2f} m/s` (placeholders t, x, v). Default false.
    pub readout: Option<ReadoutArg>,
    /// Reveal time (default: end of the timeline); the motion starts 0.8 s later.
    pub start: Option<f64>,
    /// `2.5d` (default, or the world's style): shaded block with a ground contact shadow, a wall with depth and hatching, a shaded steel coil. `flat` is the plain look without style data.
    pub style: Option<String>,
}

/// Shift every point's y of polygon `o` by `dy` metres (its points are expressions).
fn offset_y(o: &mut Value, dy: f64) {
    if let Some(pts) = o["points"].as_array_mut() {
        for p in pts {
            p[1] = json!(format!("{}+{}", n(dy), p[1].as_str().unwrap_or("0")));
        }
    }
}

/// Make a body's base shape draw nothing (it stays for sizing and clearances).
fn set_shape_invisible(d: &mut Doc, id: &str) {
    if let Some(o) = d.objects_mut().iter_mut().find(|o| o["id"] == id) {
        o["fill_opacity"] = json!(0.0);
        o["width"] = json!(0);
    }
}

/// Hide the world's axes, tick labels and axis titles: for pictorial scenes that need no numbers.
fn hide_world_axes(d: &mut Doc, wid: &str) {
    let (xl, yl, ft) = (format!("{wid}_xlab"), format!("{wid}_ylab"), format!("{wid}_ft_"));
    for o in d.objects_mut().iter_mut() {
        let oid = o["id"].as_str().unwrap_or_default().to_string();
        if oid == wid {
            o["show_x_axis"] = json!(false);
            o["show_y_axis"] = json!(false);
            if let Some(m) = o.as_object_mut() {
                m.remove("phys_ticks");
            }
        } else if oid == xl || oid == yl || oid.starts_with(&ft) {
            o["opacity"] = json!("0");
        }
    }
}

/// `3.14 s`, `2.0 s`: two decimals, but at least one.
fn fmt_period(t: f64) -> String {
    let s = format!("{t:.2}");
    let s = if s.ends_with('0') { s[..s.len() - 1].to_string() } else { s };
    format!("{s} s")
}

fn phys_shm(s: &mut Session, a: ShmArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "spring".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    for (v, w) in [(a.mass, "mass"), (a.k, "k"), (a.amplitude, "amplitude")] {
        check_pos(v, w)?;
    }
    let periods = a.periods.unwrap_or(3.0);
    check_pos(periods, "periods")?;
    let omega = (a.k / a.mass).sqrt();
    let period = 2.0 * std::f64::consts::PI / omega;
    check_duration(a.duration, a.time_scale)?;
    let slow = match a.duration {
        Some(dd) => dd / (periods * period),
        None => a.time_scale.unwrap_or(2.0 / period),
    };
    check_pos(slow, "time_scale")?;
    let mut created = vec![];
    let mut data = json!({});
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let look = is_25d(&w, &a.style)?;
        let mut bw = a.block_size.unwrap_or(0.8);
        check_pos(bw, "block_size")?;
        let bk = body_kind(&a.body, "block", &["block", "spring_end", "cart", "ball"])?;
        let wall = a.wall_x.unwrap_or(w.x[0] + 0.4);
        let xeq = a.x_eq.unwrap_or(wall + a.amplitude + 2.2);
        let solid = look && matches!(bk.as_str(), "block" | "spring_end");
        if look {
            hide_world_axes(d, &wid);
        }
        let px = super::look25::Px { sx: w.sx, sy: w.sy };
        if solid && a.block_size.is_none() {
            // a big, chunky block: about 16% of the frame width, as far as the wall, spring and world edge leave room
            let vw = d.scene.pointer("/viewport/w").and_then(Value::as_f64).unwrap_or(1280.0);
            let f = body_left_reach(&bk, 1.0);
            let fit = ((xeq - a.amplitude - wall - 0.7) / f).min((w.x[1] - xeq - a.amplitude) / 0.5);
            bw = bw.max((0.16 * vw / w.sx).min(fit));
        }
        let bh = bw * 0.6;
        let reach = body_left_reach(&bk, bw);
        let min_gap = 0.5;
        if xeq - a.amplitude - reach < wall + min_gap {
            return Err(ToolError(format!("the block would hit the wall: x_eq - amplitude - half width = {} m but the wall is at {wall} m (move x_eq right or reduce the amplitude)", r3_s(xeq - a.amplitude - reach))));
        }
        if xeq + a.amplitude + bw / 2.0 > w.x[1] {
            return Err(ToolError("the block would leave the world on the right (enlarge x_max or reduce the amplitude)".into()));
        }
        fresh_check(d, &id)?;
        let tr = format!("{id}_t");
        ensure_tracker(d, &tr, 0.0)?;
        let xb = format!("({})+({})*cos({}*{tr})", n(xeq), n(a.amplitude), n(omega));
        let ym = body_height_in(&bk, bw, &w) / 2.0;
        let start = default_start(d, a.start);
        // wall
        let wl = format!("{id}_wall");
        fresh_check(d, &wl)?;
        if look {
            // a thick slab wall standing on the floor: lit front and top, dark side, with a long soft shadow
            let (ww, wh, wd) = (34.0, (bh * w.sy * 2.1).max(90.0), 120.0);
            let sh = format!("{wl}_shadow");
            fresh_check(d, &sh)?;
            let mut shadow = super::look25::contact_shadow(&sh, &wid, px, &n(wall + px.x(30.0)), "0", 62.0, wd * 0.2, 1.0, 0.0);
            offset_y(&mut shadow, px.y(wd * 0.5 * super::look25::OBL_DY));
            put(d, shadow);
            reveal(d, &sh, start, 0.5, true);
            created.push(sh);
            let parts = super::look25::solid_box(&wl, &wid, px, wall - px.x(ww / 2.0), 0.0, ww, wh, wd, "#8c7a6b");
            for p in super::look25::put_all(d, parts)? {
                reveal(d, &p, start, 0.5, false);
                created.push(p);
            }
        } else {
            put(d, seg_obj(&wl, &wid, [n(wall), n(0.0)], [n(wall), n(bh + 0.4)], C_GROUND, 6.0, false));
            reveal(d, &wl, start, 0.5, false);
        }
        if !look {
            created.push(wl.clone());
        }
        // spring polyline: lead-in, zig-zag, lead-out to the block face
        let coils = 8usize;
        let amp = (bh * 0.35).max(0.12);
        let verts = coils * 2;
        let xl = format!("({xb})-{}", n(reach));
        let mut pts: Vec<[String; 2]> = vec![[n(wall), n(ym)]];
        for j in 1..=verts {
            let f = j as f64 / (verts + 1) as f64;
            let sg = if j % 2 == 1 { 1.0 } else { -1.0 };
            pts.push([format!("{}+(({xl})-{})*{}", n(wall), n(wall), n(f)), n(ym + sg * amp)]);
        }
        pts.push([xl.clone(), n(ym)]);
        let sp = format!("{id}_spring");
        fresh_check(d, &sp)?;
        if look {
            // a 3D steel coil: loops that lean along the depth direction, steel core, bright highlight, soft shadow
            let r_px = (bh * w.sy * 0.34).clamp(14.0, 44.0);
            let parts = super::look25::spring_coil(&sp, &wid, px, &n(wall), &xl, ym, 9, r_px);
            for p in super::look25::put_all(d, parts)? {
                reveal(d, &p, start, 0.5, false);
                if p != sp {
                    created.push(p);
                }
            }
        } else {
            put(d, json!({"id": sp, "label": "spring", "type": "polyline", "on": wid, "points": pts, "closed": false, "color": C_MUTED, "width": 3}));
            reveal(d, &sp, start, 0.5, false);
        }
        created.push(sp);
        // equilibrium marker
        let eq = format!("{id}_eq");
        fresh_check(d, &eq)?;
        let mut eqo = seg_obj(&eq, &wid, [n(xeq), n(-0.2)], [n(xeq), n(bh + 0.5)], C_MUTED, 2.0, false);
        eqo["dash"] = json!([6, 6]);
        put(d, eqo);
        let eql = format!("{id}_eq_lbl");
        fresh_check(d, &eql)?;
        let eq_y = if solid { -0.2 - 26.0 / w.sy } else { bh + 0.5 + 20.0 / w.sy };
        put(d, text_obj(&eql, &wid, "equilibrium", [n(xeq), n(eq_y)], 20.0, C_MUTED, "center"));
        reveal(d, &eq, start, 0.5, false);
        reveal(d, &eql, start, 0.5, false);
        created.extend([eq, eql]);
        // block
        let bdepth = 0.55 * bw * w.sx;
        if solid {
            // thrown right and back by the key light, centred under the block's footprint
            let sid = format!("{id}_shadow");
            let sh_cx = format!("({xb})+{}", n(px.x(super::look25::OBL_DX * bdepth * 0.5 + 18.0)));
            let mut shadow = super::look25::contact_shadow(&sid, &wid, px, &sh_cx, "0", bw * w.sx * 0.5 + 26.0, bdepth * 0.2 + 12.0, 1.0, 0.0);
            offset_y(&mut shadow, px.y(super::look25::OBL_DY * bdepth * 0.5));
            put(d, shadow);
            reveal(d, &sid, start, 0.5, true);
            created.push(sid);
        } else if look {
            let sid = format!("{id}_shadow");
            put_contact_shadow(d, &sid, &w, &xb, "0", body_left_reach(&bk, bw) * 0.9, 1.0)?;
            reveal(d, &sid, start, 0.5, true);
            created.push(sid);
        }
        make_body(d, &BodyArgs { id: id.clone(), kind: Some(bk.clone()), world: Some(wid.clone()), x: Some(Coord::Expr(xb.clone())), y: Some(Coord::Num(ym)), size: Some(bw), label: Some(format!("m = {} kg", r3_s(a.mass))), color: None, start: Some(start), reveal: Some(true), style: solid.then(|| "none".to_string()) })?;
        if solid {
            let col = color_of(&None, d, C_BODY)?;
            set_shape_invisible(d, &format!("{id}_shape"));
            let parts = super::look25::solid_box(&format!("{id}_box"), &wid, px, 0.0, -ym, bw * w.sx, bh * w.sy, bdepth, &col);
            let kids: Vec<String> = parts.iter().filter_map(|o| o["id"].as_str().map(str::to_string)).collect();
            super::look25::put_all(d, parts)?;
            super::look25::attach_to_group(d, &id, &kids);
            // the label rides above the top face
            if let Some(l) = d.objects_mut().iter_mut().find(|o| o["id"] == format!("{id}_label").as_str()) {
                l["at"][1] = json!(n(ym + super::look25::OBL_DY * bdepth / w.sy + 24.0 / w.sy));
            }
            let mut order = vec![format!("{id}_shape")];
            order.extend(kids);
            order.push(format!("{id}_label"));
            order.push(id.clone());
            super::look25::raise(d, &order);
        } else if look {
            set_style(d, &id, if bk == "ball" { ball_style() } else { box_style() });
        }
        created.push(id.clone());
        let t0 = start + 0.8;
        let dur = periods * period * slow;
        // x(t) graph
        if a.graph.unwrap_or(true) {
            let gr = match a.graph_rect {
                Some(r) => r,
                None => {
                    let y = w.rect[1] + w.rect[3] + 70.0;
                    let vh = d.scene.pointer("/viewport/h").and_then(Value::as_f64).unwrap_or(720.0);
                    if vh - y - 40.0 < 120.0 {
                        return Err(ToolError("no room for the graph below the world: pass graph_rect [x, y, w, h] or make the world shorter".into()));
                    }
                    [w.rect[0], y, w.rect[2], vh - y - 40.0]
                }
            };
            let gid = format!("{id}_graph");
            fresh_check(d, &gid)?;
            let tmax = periods * period;
            let tstep = crate::tools::physics::nice_step(tmax / 6.0);
            let mark = a.period_mark.unwrap_or(true) && periods >= 1.0;
            let ya = a.amplitude * if mark { 1.7 } else { 1.3 };
            put(d, json!({"id": gid, "label": "x(t) graph", "type": "axes", "x_range": [0, r6(tmax), tstep], "y_range": [r6(-ya), r6(ya), r6(nice_step(ya))], "rect": gr, "show": true, "tick_format": "decimal"}));
            reveal(d, &gid, start, 0.6, false);
            let (cur, dot) = (format!("{id}_xt"), format!("{id}_xt_dot"));
            let (xl_, yl_) = (format!("{id}_graph_xlab"), format!("{id}_graph_ylab"));
            for i in [&cur, &dot, &xl_, &yl_] {
                fresh_check(d, i)?;
            }
            put(d, json!({"id": cur, "label": "x(t)", "type": "graph", "on": gid, "expr": format!("({})*cos({}*x)", n(a.amplitude), n(omega)), "x_range": [0, tr], "color": C_BODY, "width": 3}));
            put(d, json!({"id": dot, "type": "point", "on": gid, "x": tr, "y": format!("({})*cos({}*{tr})", n(a.amplitude), n(omega)), "radius": 6, "color": C_BODY}));
            put(d, text_obj(&xl_, &gid, "t (s)", [n(tmax), n(-ya * 1.0 - (a.amplitude * 0.0))], 20.0, C_MUTED, "right"));
            put(d, text_obj(&yl_, &gid, "x - x_eq (m)", [n(tmax * 0.01), n(ya * 1.08)], 20.0, C_MUTED, "left"));
            reveal(d, &cur, t0, 0.2, true);
            reveal(d, &dot, t0, 0.2, true);
            reveal(d, &xl_, start, 0.5, false);
            reveal(d, &yl_, start, 0.5, false);
            if mark {
                // two successive peaks (the 2nd and 3rd when there are two periods or more, so the label clears the axis title) at t = j T
                let j = if periods >= 2.0 { 1.0 } else { 0.0 };
                let (ta, tb) = (j * period, (j + 1.0) * period);
                let ym = a.amplitude * 1.2;
                let (pa, pl, pt1, pt2) = (format!("{id}_period"), format!("{id}_period_lbl"), format!("{id}_period_l"), format!("{id}_period_r"));
                for i in [&pa, &pl, &pt1, &pt2] {
                    fresh_check(d, i)?;
                }
                let mut seg = seg_obj(&pa, &gid, [n(ta), n(ym)], [n(tb), n(ym)], C_ACC, 3.0, true);
                seg["arrow"] = json!("both");
                put(d, seg);
                for (tid, tt) in [(&pt1, ta), (&pt2, tb)] {
                    let mut o = seg_obj(tid, &gid, [n(tt), n(a.amplitude)], [n(tt), n(ym + 0.08 * a.amplitude)], C_MUTED, 2.0, false);
                    o["dash"] = json!([5, 5]);
                    put(d, o);
                }
                let pxu = gr[3] / (2.0 * ya);
                let ptxt = format!("T = {}", fmt_period(period));
                put(d, text_obj(&pl, &gid, &ptxt, [n((ta + tb) / 2.0), n(ym + 0.1 * a.amplitude + 22.0 / pxu)], 20.0, C_ACC, "center"));
                let t_show = t0 + tb * slow;
                for i in [&pa, &pl, &pt1, &pt2] {
                    reveal(d, i, t_show, 0.4, false);
                }
                created.extend([pa, pl, pt1, pt2]);
            }
            created.extend([gid, cur, dot, xl_, yl_]);
        }
        let sv =format!("(-({})*{}*sin({}*{tr}))", n(a.amplitude), n(omega), n(omega));
        add_readout(d, &id, &wid, &w, &a.readout, &[("t", tr.clone()), ("x", format!("(({})*cos({}*{tr}))", n(a.amplitude), n(omega))), ("v", sv)], "t = {t:.1f} s   x = {x:.2f} m", start, &mut created)?;
        tween(d, &tr, 0.0, periods * period, t0, dur)?;
        let (vmax, amax) = (a.amplitude * omega, a.amplitude * omega * omega);
        data = json!({"id": id, "time": tr, "period": r6(period), "omega": r6(omega), "frequency": r6(1.0 / period), "amplitude": a.amplitude,
            "max_speed": r6(vmax), "max_acceleration": r6(amax), "total_energy": r6(0.5 * a.k * a.amplitude * a.amplitude), "x_eq": xeq,
            "x_expr": xb, "speed_expr": format!("({})*{}*abs(sin({}*{tr}))", n(a.amplitude), n(omega), n(omega)),
            "start": start, "motion_starts": r3(t0), "end": r3(t0 + dur), "time_scale": r6(slow)});
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, t0 + dur);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    Ok(Outcome::new(format!("spring-mass `{id}`: T = {} s (2*pi*sqrt(m/k)), omega = {} rad/s", data["period"], data["omega"])).created(created).data(data))
}

// ---------------------------------------------------------------- phys_pendulum

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PendulumArgs {
    /// Id of the bob group (default `pend`); parts are `<id>_rod`, `<id>_pivot` ...
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// Length in metres.
    pub length: f64,
    /// Release angle from the vertical in degrees (0 to 170).
    pub angle: f64,
    /// Gravity in m/s^2 (default: the world's `g`).
    pub g: Option<f64>,
    /// `auto` (default: small-angle closed form up to 10 degrees, RK4 above), `small` or `rk4`.
    pub mode: Option<String>,
    /// Pivot `[x, y]` in metres (default: top centre of the world, a little below the edge).
    pub pivot: Option<[f64; 2]>,
    /// Number of periods to play (default 2).
    pub periods: Option<f64>,
    /// Playback seconds per physical second (default: one period lasts about 2.5 s).
    pub time_scale: Option<f64>,
    /// Seconds the motion lasts on screen; sets the playback speed, so it replaces `time_scale` (give one of the two).
    pub duration: Option<f64>,
    /// Fade every object this tool created out over 0.45 s, ending when the motion ends (default false). The world is kept for later beats.
    pub fade_out: Option<bool>,
    /// Bob mass in kg (default 1; used by the energy bars).
    pub mass: Option<f64>,
    /// Bob diameter in metres (default 0.4).
    pub size: Option<f64>,
    /// Also draw KE / PE / total energy bars at `bars_rect` (default false).
    pub energy_bars: Option<bool>,
    /// `[x, y, w, h]` of the energy bars axes (default: right side of the viewport).
    pub bars_rect: Option<[f64; 4]>,
    /// Most keyframes the RK4 trace may use per tracked quantity (default 400).
    pub max_keyframes: Option<usize>,
    /// Reveal time (default: end of the timeline); the swing starts 0.8 s later.
    pub start: Option<f64>,
}

fn phys_pendulum(s: &mut Session, a: PendulumArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "pend".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    check_pos(a.length, "length")?;
    finite(a.angle, "angle")?;
    if !(a.angle > 0.0 && a.angle <= 170.0) {
        return Err(ToolError("angle is the release angle in degrees, above 0 and at most 170".into()));
    }
    let periods = a.periods.unwrap_or(2.0);
    check_pos(periods, "periods")?;
    let mass = a.mass.unwrap_or(1.0);
    check_pos(mass, "mass")?;
    let mode = a.mode.clone().unwrap_or_else(|| "auto".into());
    if !["auto", "small", "rk4"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (auto, small or rk4)")));
    }
    let budget = a.max_keyframes.unwrap_or(400).clamp(8, 5000);
    let mut warns = vec![];
    let mut created = vec![];
    let mut data = json!({});
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let g = gval(d, a.g);
        check_pos(g, "g")?;
        let (l, th0) = (a.length, a.angle.to_radians());
        let rk = mode == "rk4" || (mode == "auto" && a.angle > 10.0);
        if mode == "small" && a.angle > 15.0 {
            warns.push(format!("small-angle closed form at {} degrees is only approximate: use mode rk4 or auto for the true motion", a.angle));
        }
        // above the horizontal the bob starts higher than the pivot: leave room at the top by default
        let up = (-th0.cos()).max(0.0) * l;
        let pivot = a.pivot.unwrap_or([(w.x[0] + w.x[1]) / 2.0, w.y[1] - 0.3 - up]);
        if pivot[1] + up > w.y[1] + 1e-9 {
            return Err(ToolError(format!("the pendulum bob would start above the world top (pivot y {} + {} m > {} m): enlarge y_max, lower the pivot, or use a smaller angle", n(pivot[1]), n(up), n(w.y[1]))));
        }
        if pivot[1] - l < w.y[0] - 1e-9 {
            return Err(ToolError(format!("the pendulum would swing below the world (pivot y {} - length {l} < {} m): enlarge y_max or shorten it", n(pivot[1]), n(w.y[0]))));
        }
        let reach = if th0 >= std::f64::consts::FRAC_PI_2 { l } else { l * th0.sin().abs() };
        if pivot[0] - reach < w.x[0] || pivot[0] + reach > w.x[1] {
            return Err(ToolError("the pendulum would swing outside the world horizontally".into()));
        }
        fresh_check(d, &id)?;
        let omega0 = (g / l).sqrt();
        let t_small = 2.0 * std::f64::consts::PI / omega0;
        let start = default_start(d, a.start);
        let t0 = start + 0.8;
        check_duration(a.duration, a.time_scale)?;
        let slow_arg = a.time_scale.unwrap_or(2.5 / t_small);
        check_pos(slow_arg, "time_scale")?;
        let slow;
        let (px_, py_) = (n(pivot[0]), n(pivot[1]));
        // ---- motion
        let (th_expr, period, drift, nkeys, show_end, om_expr, tracker_names);
        let mut sim_period = t_small;
        let mut energy_drift = 0.0;
        if rk {
            let th_t = format!("{id}_th");
            let om_t = format!("{id}_om");
            ensure_tracker(d, &th_t, th0)?;
            // estimate the period to size the run, then integrate (measure needs > 2 downward crossings)
            // exact period T0 * 2K(k)/pi via the arithmetic-geometric mean, k = sin(th0/2)
            let t_est = t_small / agm(1.0, (1.0 - (th0 / 2.0).sin().powi(2)).sqrt());
            let total = t_est * (periods.max(0.5) + 1.8);
            let steps = ((total / t_est) * 400.0).ceil() as usize;
            let tr = integrate(&|_, y| vec![y[1], -(g / l) * y[0].sin()], &[th0, 0.0], 0.0, total, steps);
            let energy = |y: &[f64]| 0.5 * l * l * y[1] * y[1] + g * l * (1.0 - y[0].cos());
            let e0 = energy(&tr[0].1);
            energy_drift = tr.iter().map(|r| (energy(&r.1) - e0).abs() / e0).fold(0.0, f64::max);
            let neg_theta: Vec<(f64, f64)> = tr.iter().map(|r| (r.0, -r.1[0])).collect();
            let cross = upward_zero_crossings(&neg_theta);
            sim_period = if cross.len() >= 2 { cross[1] - cross[0] } else { t_est };
            let show = periods * sim_period;
            slow = a.duration.map_or(slow_arg, |dd| dd / show);
            let th_tr: Vec<(f64, f64)> = tr.iter().filter(|r| r.0 <= show + 1e-9).map(|r| (r.0, r.1[0])).collect();
            let om_tr: Vec<(f64, f64)> = tr.iter().filter(|r| r.0 <= show + 1e-9).map(|r| (r.0, r.1[1])).collect();
            let th_k = sample_trace(&th_tr, budget);
            let om_k = sample_trace(&om_tr, budget);
            for k in th_k.windows(2) {
                tween(d, &th_t, k[0].1, k[1].1, t0 + k[0].0 * slow, (k[1].0 - k[0].0) * slow)?;
            }
            // the angular-velocity tracker always exists: ke_expr refers to it
            ensure_tracker(d, &om_t, 0.0)?;
            for k in om_k.windows(2) {
                tween(d, &om_t, k[0].1, k[1].1, t0 + k[0].0 * slow, (k[1].0 - k[0].0) * slow)?;
            }
            nkeys = th_k.len();
            show_end = t0 + show * slow;
            th_expr = th_t.clone();
            om_expr = om_t.clone();
            tracker_names = vec![th_t, om_t];
            period = sim_period;
            drift = energy_drift;
        } else {
            let tr = format!("{id}_t");
            ensure_tracker(d, &tr, 0.0)?;
            let show = periods * t_small;
            slow = a.duration.map_or(slow_arg, |dd| dd / show);
            tween(d, &tr, 0.0, show, t0, show * slow)?;
            th_expr = format!("({})*cos({}*{tr})", n(th0), n(omega0));
            om_expr = format!("-({})*{}*sin({}*{tr})", n(th0), n(omega0), n(omega0));
            nkeys = 0;
            show_end = t0 + show * slow;
            tracker_names = vec![tr];
            period = t_small;
            drift = 0.0;
        }
        let _ = (&mut sim_period, &mut energy_drift);
        // ---- drawing
        let bx = format!("({px_})+{}*sin({th_expr})", n(l));
        let by = format!("({py_})-{}*cos({th_expr})", n(l));
        let ceil = format!("{id}_ceiling");
        let (rod, pv) = (format!("{id}_rod"), format!("{id}_pivot"));
        for i in [&ceil, &rod, &pv] {
            fresh_check(d, i)?;
        }
        put(d, seg_obj(&ceil, &wid, [n(pivot[0] - 0.8), n(pivot[1] + 0.05)], [n(pivot[0] + 0.8), n(pivot[1] + 0.05)], C_GROUND, 5.0, false));
        put(d, seg_obj(&rod, &wid, [px_.clone(), py_.clone()], [bx.clone(), by.clone()], C_MUTED, 3.0, false));
        put(d, json!({"id": pv, "type": "point", "on": wid, "x": px_, "y": py_, "radius": 5, "color": C_MUTED}));
        for i in [&ceil, &rod] {
            reveal(d, i, start, 0.5, false);
        }
        reveal(d, &pv, start, 0.5, true);
        created.extend([ceil, rod, pv]);
        make_body(d, &BodyArgs { id: id.clone(), kind: Some("ball".into()), world: Some(wid.clone()), x: Some(Coord::Expr(bx.clone())), y: Some(Coord::Expr(by.clone())), size: a.size.or(Some(0.4)), label: None, color: None, start: Some(start), reveal: Some(true), style: None })?;
        created.push(id.clone());
        // energy: PE = m g L (1 - cos th), KE = 1/2 m L^2 om^2
        let (pe, ke) = (format!("{}*(1-cos({th_expr}))", n(mass * g * l)), format!("{}*({om_expr})^2", n(0.5 * mass * l * l)));
        let e0 = mass * g * l * (1.0 - th0.cos());
        if a.energy_bars.unwrap_or(false) {
            let rect = a.bars_rect;
            let bars = build_energy_bars(d, &EnergySpec { id: format!("{id}_bars"), ke: ke.clone(), pe: pe.clone(), e_max: e0 * 1.15, e_min: 0.0, rect, start, extra: vec![], total: true })?;
            created.extend(bars);
        }
        data = json!({"id": id, "mode": if rk { "rk4" } else { "small" }, "period": r6(period), "period_small_angle": r6(t_small), "omega_small": r6(omega0),
            "theta0_rad": r6(th0), "pivot_y": r6(pivot[1]), "energy_drift": drift, "keyframes": nkeys, "trackers": tracker_names, "mass": mass, "total_energy": r6(e0),
            "max_speed": r6((2.0 * e0 / mass).sqrt()), "ke_expr": ke, "pe_expr": pe, "start": start, "swing_starts": r3(t0), "end": r3(show_end), "time_scale": r6(slow)});
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, show_end);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    Ok(Outcome::new(format!("pendulum `{id}` ({}): T = {} s, small-angle T = {} s", data["mode"], data["period"], data["period_small_angle"])).created(created).warnings(warns).data(data))
}

/// Arithmetic-geometric mean.
fn agm(mut a: f64, mut b: f64) -> f64 {
    for _ in 0..40 {
        let (an, bn) = ((a + b) / 2.0, (a * b).sqrt());
        a = an;
        b = bn;
    }
    a
}

fn nice_step(v: f64) -> f64 {
    crate::tools::physics::nice_step(v)
}

pub fn _unused(_: &Doc) {}

// ---------------------------------------------------------------- phys_kinematics

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KinematicsArgs {
    /// Icon for the moving body: `cart`, `block` or `ball` (default `cart`).
    pub body: Option<String>,
    /// Id of the cart (default `kin`); parts are `<id>_v`, `<id>_a`, `<id>_xt`, `<id>_vt` ...
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// Initial velocity in m/s (default 0).
    pub u: Option<f64>,
    /// Constant acceleration in m/s^2 (default 0).
    pub a: Option<f64>,
    /// Physical seconds of motion.
    pub time: f64,
    /// Starting x of the cart centre in metres (default: placed so the whole motion fits at the left).
    pub x0: Option<f64>,
    /// Playback seconds per physical second (default 1).
    pub time_scale: Option<f64>,
    /// Seconds the motion lasts on screen; sets the playback speed, so it replaces `time_scale` (give one of the two).
    pub duration: Option<f64>,
    /// Fade every object this tool created out over 0.45 s, ending when the motion ends (default false). The world is kept for later beats.
    pub fade_out: Option<bool>,
    /// Cart size in metres (default 8% of the world width).
    pub size: Option<f64>,
    /// Draw the x-t and v-t graphs below the world (default true).
    pub graphs: Option<bool>,
    /// Draw the velocity and acceleration arrows (default true).
    pub vectors: Option<bool>,
    /// `[x, y, w, h]` of the area for the two graphs (default: below the world).
    pub graph_rect: Option<[f64; 4]>,
    /// Live readout at the world top-right: `true` for `t` and `v`, or a template such as `x = {x:.1f} m` (placeholders t, x, v). Default false.
    pub readout: Option<ReadoutArg>,
    /// Reveal time (default: end of the timeline); the motion starts 0.8 s later.
    pub start: Option<f64>,
}

/// Axis range `[lo, hi, step]` that contains `[lo, hi]` with nice ends.
fn nice_range(lo: f64, hi: f64) -> [f64; 3] {
    let span = (hi - lo).max(1e-6);
    let step = nice_step(span / 3.0);
    let (l, h) = ((lo / step).floor() * step, (hi / step).ceil() * step);
    let h = if h - l < 1e-9 { l + step } else { h };
    [r6(l), r6(h), r6(step)]
}

fn phys_kinematics(s: &mut Session, a: KinematicsArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "kin".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    check_pos(a.time, "time")?;
    let (u, acc) = (a.u.unwrap_or(0.0), a.a.unwrap_or(0.0));
    finite(u, "u")?;
    finite(acc, "a")?;
    check_duration(a.duration, a.time_scale)?;
    let tt = a.time;
    let slow = a.duration.map_or_else(|| a.time_scale.unwrap_or(1.0), |dd| dd / tt);
    check_pos(slow, "time_scale")?;
    // extremes of the displacement and velocity over the run
    let disp = |t: f64| u * t + 0.5 * acc * t * t;
    let mut ts = vec![0.0, tt];
    if acc != 0.0 && (0.0..=tt).contains(&(-u / acc)) {
        ts.push(-u / acc);
    }
    let (dmin, dmax) = ts.iter().fold((f64::MAX, f64::MIN), |(lo, hi), t| (lo.min(disp(*t)), hi.max(disp(*t))));
    let (v_end, vmin, vmax) = (u + acc * tt, u.min(u + acc * tt), u.max(u + acc * tt));
    let mut created = vec![];
    let mut data = json!({});
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let xr = w.x[1] - w.x[0];
        let size = a.size.unwrap_or(0.08 * xr);
        check_pos(size, "size")?;
        let vectors = a.vectors.unwrap_or(true);
        let half = size * 0.7;
        let room = 0.16 * xr;
        let (lo_pad, hi_pad) = (half + if vectors && vmin < 0.0 { room } else { 0.0 }, half + if vectors && vmax > 0.0 { room } else { 0.0 });
        let x0 = a.x0.unwrap_or(w.x[0] + 0.4 + lo_pad - dmin);
        if x0 + dmin - lo_pad < w.x[0] - 1e-9 || x0 + dmax + hi_pad > w.x[1] + 1e-9 {
            return Err(ToolError(format!("the cart would leave the world: it travels from x = {} to {} m (plus arrows) but the world spans {} to {} m (enlarge x_max, lower the time or move x0)", r3_s(x0 + dmin), r3_s(x0 + dmax), r3_s(w.x[0]), r3_s(w.x[1]))));
        }
        fresh_check(d, &id)?;
        let tr = format!("{id}_t");
        ensure_tracker(d, &tr, 0.0)?;
        let xe = format!("({})+({})*{tr}+({})*{tr}^2", n(x0), n(u), n(0.5 * acc));
        let start = default_start(d, a.start);
        let bk = body_kind(&a.body, "cart", &["cart", "block", "ball"])?;
        make_body(d, &BodyArgs { id: id.clone(), kind: Some(bk.clone()), world: Some(wid.clone()), x: Some(Coord::Expr(xe.clone())), y: None, size: Some(size), label: Some(bk.clone()), color: None, start: Some(start), reveal: Some(true), style: None })?;
        created.push(id.clone());
        let t0 = start + 0.8;
        let h = body_height_in("cart", size, &w);
        if vectors {
            let clear = body_half_extent(d, &id, &w);
            if vmax.abs().max(vmin.abs()) > 1e-9 {
                let vm = vmax.abs().max(vmin.abs());
                let (vid, translate) = (format!("{id}_v"), body_translate(d, &id)?);
                build_vector(d, &VecSpec { id: vid.clone(), world: wid.clone(), translate, vx: format!("({})+({})*{tr}", n(u), n(acc)), vy: "0".into(), color: C_VEL.into(), label: "v".into(), scale: 0.12 * xr / vm, components: false, start: start + 0.4, until: None, clear })?;
                created.push(vid);
            }
            if acc.abs() > 1e-9 {
                let aid = format!("{id}_a");
                let ya = h + 0.4 * (w.y[1] - h).max(0.0);
                build_vector(d, &VecSpec { id: aid.clone(), world: wid.clone(), translate: translate(&w, &xe, &n(ya)), vx: n(acc), vy: "0".into(), color: C_ACC.into(), label: format!("a = {} m/s²", r3_s(acc)), scale: 0.1 * xr / acc.abs(), components: false, start: start + 0.8, until: None, clear: [0.0, 0.0] })?;
                created.push(aid);
            }
        }
        if a.graphs.unwrap_or(true) {
            let vh = d.scene.pointer("/viewport/h").and_then(Value::as_f64).unwrap_or(720.0);
            let area = match a.graph_rect {
                Some(r) => r,
                None => {
                    let y = w.rect[1] + w.rect[3] + 80.0;
                    // leave the bottom 150 px for the captions
                    if vh - y - 150.0 < 130.0 {
                        return Err(ToolError("no room for the graphs below the world: pass graph_rect [x, y, w, h] or make the world shorter".into()));
                    }
                    [w.rect[0], y, w.rect[2], vh - y - 150.0]
                }
            };
            if area[3] < 110.0 {
                return Err(ToolError(format!("graph_rect is only {} px tall: the x-t and v-t graphs need at least 110 px (make the world shorter or the rect taller)", r3_s(area[3]))));
            }
            let gap = 100.0;
            let gw = (area[2] - gap) / 2.0;
            let xs = nice_range(x0 + dmin, x0 + dmax);
            let vs = nice_range(vmin.min(0.0), vmax.max(0.0));
            let tstep = nice_step(tt / 3.0);
            for (k, (kind, lab, rng, expr)) in [("xt", "x (m)", xs, format!("({})+({})*x+({})*x^2", n(x0), n(u), n(0.5 * acc))), ("vt", "v (m/s)", vs, format!("({})+({})*x", n(u), n(acc)))].into_iter().enumerate() {
                let (gid, cur, dot) = (format!("{id}_{kind}_axes"), format!("{id}_{kind}"), format!("{id}_{kind}_dot"));
                let (xl_, yl_) = (format!("{id}_{kind}_xlab"), format!("{id}_{kind}_ylab"));
                for i in [&gid, &cur, &dot, &xl_, &yl_] {
                    fresh_check(d, i)?;
                }
                put(d, json!({"id": gid, "label": format!("{kind} graph"), "type": "axes", "x_range": [0, r6(tt), tstep], "y_range": rng, "rect": [area[0] + k as f64 * (gw + gap), area[1], gw, area[3]], "show": true, "tick_format": "decimal", "tick_label_size": 22}));
                reveal(d, &gid, start, 0.6, false);
                put(d, json!({"id": cur, "label": format!("{kind} curve"), "type": "graph", "on": gid, "expr": expr, "x_range": [0, tr], "color": if k == 0 { C_BODY } else { C_VEL }, "width": 3}));
                put(d, json!({"id": dot, "type": "point", "on": gid, "x": tr, "y": expr.replace('x', &tr), "radius": 6, "color": if k == 0 { C_BODY } else { C_VEL }}));
                // the curve's end value: when it finishes on the baseline (a body braking to rest) the "t (s)" label would sit on it, so it moves to the free top-right corner
                let end_val = if k == 0 { x0 + disp(tt) } else { v_end };
                let on_baseline = end_val - rng[0] < 0.2 * (rng[1] - rng[0]);
                let xl_y = if on_baseline { rng[1] + 0.08 * (rng[1] - rng[0]) } else { rng[0] };
                put(d, text_obj(&xl_, &gid, "t (s)", [n(tt), n(xl_y)], 20.0, C_MUTED, "right"));
                put(d, text_obj(&yl_, &gid, lab, [n(tt * 0.01), n(rng[1] + 0.08 * (rng[1] - rng[0]))], 20.0, C_MUTED, "left"));
                reveal(d, &cur, t0, 0.2, true);
                reveal(d, &dot, t0, 0.2, true);
                reveal(d, &xl_, start, 0.5, false);
                reveal(d, &yl_, start, 0.5, false);
                created.extend([gid, cur, dot, xl_, yl_]);
            }
        }
        let dur = tt * slow;
        add_readout(d, &id, &wid, &w, &a.readout, &[("t", tr.clone()), ("x", format!("({xe})")), ("v", format!("(({})+({})*{tr})", n(u), n(acc)))], "t = {t:.1f} s   v = {v:.1f} m/s", start, &mut created)?;
        tween(d, &tr, 0.0, tt, t0, dur)?;
        data = json!({"id": id, "time_tracker": tr, "u": u, "a": acc, "duration": tt, "x0": r6(x0), "displacement": r6(disp(tt)), "final_position": r6(x0 + disp(tt)), "final_speed": r6(v_end),
            "x_expr": xe, "v_expr": format!("({})+({})*{tr}", n(u), n(acc)), "start": start, "motion_starts": r3(t0), "end": r3(t0 + dur), "time_scale": r6(slow)});
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, t0 + dur);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    Ok(Outcome::new(format!("kinematics `{id}`: s = {} m, v = {} m/s after {} s", data["displacement"], data["final_speed"], r3_s(tt))).created(created).data(data))
}

// ---------------------------------------------------------------- phys_free_fall

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FreeFallArgs {
    /// Icon for the moving body: `ball`, `block` or `cart` (default `ball`).
    pub body: Option<String>,
    /// Id of the ball group (default `ff`); other parts are `<id>_mark1`, `<id>_v` ... and the tracker `<id>_t` (physical seconds).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// Start height of the ball's centre above the ground in metres (> 0, or >= 0 when thrown up).
    pub height: f64,
    /// Initial velocity in m/s, positive up (default 0: dropped). Negative throws it down.
    pub v0: Option<f64>,
    /// x of the fall in metres (default: the middle of the world).
    pub x: Option<f64>,
    /// Gravity in m/s^2 (default: the world's `g`).
    pub g: Option<f64>,
    /// Ghost dots of the ball's position every this many physical seconds, each labelled `t = 0.5 s` (default 0.5; 0 = none).
    pub mark_every: Option<f64>,
    /// Draw the velocity arrow on the ball (default false).
    pub velocity: Option<bool>,
    /// Playback seconds per physical second (default 1).
    pub time_scale: Option<f64>,
    /// Seconds the motion lasts on screen; sets the playback speed, so it replaces `time_scale` (give one of the two).
    pub duration: Option<f64>,
    /// Fade every object this tool created out over 0.45 s, ending when the motion ends (default false). The world is kept for later beats.
    pub fade_out: Option<bool>,
    /// Palette role or hex for the ball and its ghost dots (default yellow).
    pub color: Option<String>,
    /// Ball diameter in metres (default 0.5).
    pub size: Option<f64>,
    /// Live readout at the world top-right: `true` for `t` and speed, or a template such as `v = {v:.1f} m/s` (placeholders t, y, v (speed), vy). Default false.
    pub readout: Option<ReadoutArg>,
    /// Reveal time of the ball (default: end of the timeline); the fall starts 0.6 s later.
    pub start: Option<f64>,
}

fn phys_free_fall(s: &mut Session, a: FreeFallArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "ff".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let (h, v0) = (a.height, a.v0.unwrap_or(0.0));
    finite(h, "height")?;
    finite(v0, "v0")?;
    if h < 0.0 || (h == 0.0 && v0 <= 0.0) {
        return Err(ToolError("height must be > 0 (metres above the ground), or >= 0 with a positive v0 (thrown up from the ground)".into()));
    }
    check_duration(a.duration, a.time_scale)?;
    let slow_arg = a.time_scale.unwrap_or(1.0);
    check_pos(slow_arg, "time_scale")?;
    let every = a.mark_every.unwrap_or(0.5);
    if !(every.is_finite() && every >= 0.0) {
        return Err(ToolError("mark_every must be >= 0 seconds (0 = no ghost dots)".into()));
    }
    let size = a.size.unwrap_or(0.5);
    check_pos(size, "size")?;
    let mut data = json!({});
    let mut created = vec![];
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let g = gval(d, a.g);
        check_pos(g, "g")?;
        let fall = (v0 + (v0 * v0 + 2.0 * g * h).sqrt()) / g;
        let impact = (v0 * v0 + 2.0 * g * h).sqrt();
        let peak = if v0 > 0.0 { h + v0 * v0 / (2.0 * g) } else { h };
        if peak > w.y[1] + 1e-9 {
            return Err(ToolError(format!("the ball reaches y = {} m but the world ends at y_max {} m: enlarge the world (y_max >= {})", n(r6(peak)), n(w.y[1]), n(peak.ceil()))));
        }
        let x = a.x.unwrap_or((w.x[0] + w.x[1]) / 2.0);
        finite(x, "x")?;
        if x < w.x[0] || x > w.x[1] {
            return Err(ToolError(format!("x = {} m is outside the world ({} to {} m)", n(x), n(w.x[0]), n(w.x[1]))));
        }
        let slow = a.duration.map_or(slow_arg, |dd| dd / fall);
        let nmarks = if every > 0.0 { ((fall - 1e-9) / every).floor() as usize } else { 0 };
        if nmarks > 40 {
            return Err(ToolError(format!("mark_every {} s would draw {nmarks} ghost dots (max 40): raise it", n(every))));
        }
        fresh_check(d, &id)?;
        let tr = format!("{id}_t");
        ensure_tracker(d, &tr, 0.0)?;
        let ye = format!("{}+({})*{tr}-{}*{tr}^2", n(h), n(v0), n(0.5 * g));
        let start = default_start(d, a.start);
        let col = color_of(&a.color, d, C_BODY)?;
        let bk = body_kind(&a.body, "ball", &["ball", "block", "cart"])?;
        make_body(d, &BodyArgs { id: id.clone(), kind: Some(bk), world: Some(wid.clone()), x: Some(Coord::Num(x)), y: Some(Coord::Expr(ye.clone())), size: Some(size), label: None, color: a.color.clone(), start: Some(start), reveal: Some(true), style: None })?;
        created.push(id.clone());
        let t0 = start + 0.6;
        let r_px = (size * w.sx / 2.0).clamp(5.0, 60.0);
        for k in 1..=nmarks {
            let tk = k as f64 * every;
            let yk = h + v0 * tk - 0.5 * g * tk * tk;
            let (dot, lbl) = (format!("{id}_mark{k}"), format!("{id}_mark{k}_lbl"));
            fresh_check(d, &dot)?;
            fresh_check(d, &lbl)?;
            put(d, json!({"id": dot, "type": "point", "on": wid, "x": n(x), "y": n(yk), "radius": (r_px * 0.55).max(3.0), "color": col, "opacity": "0.45"}));
            put(d, text_obj(&lbl, &wid, &format!("t = {} s", r3_s(tk)), [n(x + (r_px + 10.0) / w.sx), n(yk)], 20.0, C_MUTED, "left"));
            let at = t0 + tk * slow;
            reveal(d, &dot, at, 0.2, true);
            reveal(d, &lbl, at, 0.2, true);
            created.extend([dot, lbl]);
        }
        let vexp = format!("(({})-{}*{tr})", n(v0), n(g));
        if a.velocity.unwrap_or(false) {
            let vid = format!("{id}_v");
            let vmax = v0.abs().max(impact);
            let k = (0.25 * (w.y[1] - w.y[0]) / vmax).max(1e-6);
            let translate = body_translate(d, &id)?;
            build_vector(d, &VecSpec { id: vid.clone(), world: wid.clone(), translate, vx: "0".into(), vy: vexp.clone(), color: C_VEL.into(), label: "v".into(), scale: k, components: false, start: start + 0.3, until: Some((t0 + fall * slow - 0.1).max(start + 0.8)), clear: body_half_extent(d, &id, &w) })?;
            created.push(vid);
        }
        add_readout(d, &id, &wid, &w, &a.readout, &[("t", tr.clone()), ("y", format!("({ye})")), ("v", format!("sqrt({vexp}^2)")), ("vy", vexp.clone())], "t = {t:.1f} s   v = {v:.1f} m/s", start, &mut created)?;
        tween(d, &tr, 0.0, fall, t0, fall * slow)?;
        data = json!({"id": id, "time": tr, "fall_time": r6(fall), "impact_speed": r6(impact), "height": h, "v0": v0, "g": g, "x": x, "peak_height": r6(peak),
            "y_expr": ye, "velocity_expr": vexp, "marks": nmarks, "start": start, "fall_starts": r3(t0), "end": r3(t0 + fall * slow), "time_scale": r6(slow)});
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, t0 + fall * slow);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    Ok(Outcome::new(format!("free fall `{id}`: falls for {} s, hits the ground at {} m/s", data["fall_time"], data["impact_speed"])).created(created).data(data))
}
