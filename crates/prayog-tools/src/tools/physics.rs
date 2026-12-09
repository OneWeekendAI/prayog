//! Physics toolset, part 1: the world (SI axes, ground, scale bar, g), bodies and labelled vectors.
//! Everything here is built from existing engine kinds (axes, segment, polygon, point, text, group) and
//! trackers; no engine changes. Positions are expressions of a time tracker, so playback stays exact.
//! Helpers shared with `physics_motion` and `physics_fbd` live in this file.
use super::build::{as_num, n, timeline_end};
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::scene::{find_object, kind_of, var_names};
use crate::session::{Doc, Session};
use crate::tool;
use crate::types::{check_id, check_expr, Coord};
use prayog_core::expr::Expr;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

pub const C_FORCE: &str = "#ff8a65";
pub const C_VEL: &str = "#58c4dd";
pub const C_ACC: &str = "#81c784";
pub const C_BODY: &str = "#ffd166";
pub const C_GROUND: &str = "#a1887f";
pub const C_TEXT: &str = "#e8eaed";
pub const C_MUTED: &str = "#c9ced6";
/// Cart wheels and hubs: dark tyre, light hub, so a cart reads as a cart whatever the body colour.
pub const C_WHEEL: &str = "#6b7480";
pub const C_HUB: &str = "#b8bfca";
pub const C_NET: &str = "#ba68c8";

pub fn defs() -> Vec<ToolDef> {
    let mut v = vec![
        tool!("phys_world", "physics", 2, "Set up a physics world: SI axes (m), ground line, scale bar, axis labels, and the tracker `g` (m/s^2). Equal scale on both axes. Other physics tools draw into it.", WorldArgs, r#"{"x_max":20,"y_max":8,"g":9.81}"#, phys_world),
        tool!("phys_body", "physics", 2, "A labelled body (ball, block or cart) as a group centred at (x, y) metres; x and y may be expressions of trackers so the body follows a trajectory.", BodyArgs, r#"{"id":"ball","kind":"ball","x":"2*t","y":"1+3*t-4.905*t^2","label":"m = 0.5 kg"}"#, phys_body),
        tool!("phys_vector", "physics", 2, "A labelled force/velocity/acceleration arrow attached to a body (or a point). Components vx, vy are expressions; arrow length = scale * magnitude (metres per unit). Optional dashed x/y components. Fades out when the body's motion ends (fade_at_rest:false to keep it).", VectorArgs, r#"{"id":"v1","body":"ball","vx":"2","vy":"3-9.81*t","kind":"velocity","label":"v","scale":0.3,"components":true}"#, phys_vector),
    ];
    v.extend(super::physics_motion::defs());
    v.extend(super::physics_solve::defs());
    v.extend(super::physics_fbd::defs());
    v.extend(super::physics_waves::defs());
    v.extend(super::physics_dynamics::defs());
    v.extend(super::physics_orbit::defs());
    v.extend(super::physics_rays::defs());
    v.extend(super::physics_lens::defs());
    v.extend(super::physics_doppler::defs());
    v.extend(super::physics_rotation::defs());
    v.extend(super::physics_circuit::defs());
    v.extend(super::physics_lever::defs());
    v.extend(super::physics_relative::defs());
    v.extend(super::physics_pulley::defs());
    v.extend(super::physics_vcircle::defs());
    v.extend(super::physics_work::defs());
    v.extend(super::physics_cm::defs());
    v.extend(super::physics_collision2d::defs());
    v.extend(super::physics_angmom::defs());
    v.extend(super::physics_beats::defs());
    v.extend(super::physics_electrostatics::defs());
    v.extend(super::physics_gauss::defs());
    v.extend(super::physics_capacitor::defs());
    v.extend(super::physics_lc::defs());
    v.extend(super::physics_rl::defs());
    v.extend(super::physics_photoelectric::defs());
    v.extend(super::physics_bohr::defs());
    v.extend(super::physics_nuclear::defs());
    v.extend(super::physics_emwave::defs());
    v.extend(super::physics_biot::defs());
    v.extend(super::physics_ac::defs());
    v.extend(super::physics_relativity::defs());
    v.extend(super::physics_semiconductor::defs());
    v.extend(super::physics_astro::defs());
    v.extend(super::physics_debroglie::defs());
    v.extend(super::physics_uncertainty::defs());
    v.extend(super::physics_entropy::defs());
    v.extend(super::physics_bernoulli::defs());
    v.extend(super::physics_heat::defs());
    v.extend(super::physics_heatengine::defs());
    v.extend(super::physics_kinetic::defs());
    v.extend(super::physics_sound::defs());
    v.extend(super::physics_waveoptics::defs());
    v.extend(super::physics_polarisation::defs());
    v.extend(super::physics_prism::defs());
    v.extend(super::physics_particles::defs());
    v.extend(super::physics_fluid::defs());
    v.extend(super::physics_field::defs());
    v.extend(super::physics_wavefield::defs());
    v.extend(super::physics_quantum::defs());
    v.extend(super::physics_spacetime::defs());
    v.extend(super::physics_coupled::defs());
    v.extend(super::physics_fourier::defs());
    v.extend(super::physics_maxwell::defs());
    v.extend(super::physics_bfield::defs());
    v.extend(super::physics_induction::defs());
    v.extend(super::physics_gas::defs());
    v.extend(super::physics_sky::defs());
    v.extend(super::physics_recipes::defs());
    v
}

// ---------------------------------------------------------------- shared helpers

/// `size` of a picture area: a number (scale of the default area, 0.3 to 2.5, clamped to the free part of the world) or
/// `[width, height]` in world units.
#[derive(Debug, Clone, Copy, serde::Deserialize, schemars::JsonSchema)]
#[serde(untagged)]
pub enum SizeArg {
    Scale(f64),
    Dims([f64; 2]),
}

thread_local! {
    static SIZE_NOTES: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Forget size notes left by an earlier call (a tool calls this before it lays out its picture).
pub fn clear_size_notes() {
    SIZE_NOTES.with(|n| n.borrow_mut().clear());
}

/// Record that the picture was asked for a scale `asked` but only `got` fits, with the hint to use.
pub fn size_note(asked: f64, got: f64) {
    let best = (got * 100.0).floor() / 100.0;
    let msg = format!("size {asked} does not fit here: the picture was reduced to a scale of {best:.2} (the rest of the frame is used by graphs, readouts or the world edge); use size <= {best:.2}, give [width, height] in world units, or enlarge the world (phys_world)");
    SIZE_NOTES.with(|n| {
        let mut n = n.borrow_mut();
        if !n.contains(&msg) {
            n.push(msg);
        }
    });
}

/// The size notes recorded since `clear_size_notes`, for the tool's `Outcome::warnings`.
pub fn take_size_notes() -> Vec<String> {
    SIZE_NOTES.with(|n| std::mem::take(&mut *n.borrow_mut()))
}

/// The picture area `base` of a tool resized by `size`, centred on the same point. A scale that would not fit in `free` (so the
/// picture would run into the graphs or readouts) is reduced to the largest scale that fits and the tool warns (see `size_note`); `[w, h]` is taken as given.
pub fn size_area(base: [f64; 4], free: [f64; 4], size: Option<SizeArg>) -> Result<[f64; 4]> {
    size_area_max(base, free, size, 2.5)
}

/// Like [`size_area`] with a larger upper bound `max` for the scale.
pub fn size_area_max(base: [f64; 4], free: [f64; 4], size: Option<SizeArg>, max: f64) -> Result<[f64; 4]> {
    let (cx, cy) = ((base[0] + base[2]) / 2.0, (base[1] + base[3]) / 2.0);
    match size {
        None => Ok(base),
        Some(SizeArg::Dims(sz)) => {
            check_pos(sz[0], "size width")?;
            check_pos(sz[1], "size height")?;
            Ok([cx - sz[0] / 2.0, cy - sz[1] / 2.0, cx + sz[0] / 2.0, cy + sz[1] / 2.0])
        }
        Some(SizeArg::Scale(z)) => {
            if !z.is_finite() || !(0.3..=max).contains(&z) {
                return Err(ToolError(format!("size is a scale of the picture, 0.3 to {max} (or [width, height] in world units)")));
            }
            let (hw, hh) = ((base[2] - base[0]) / 2.0 * z, (base[3] - base[1]) / 2.0 * z);
            let (x0, x1) = ((cx - hw).max(free[0].min(base[0])), (cx + hw).min(free[2].max(base[2])));
            let (y0, y1) = ((cy - hh).max(free[1].min(base[1])), (cy + hh).min(free[3].max(base[3])));
            // never silently smaller than asked: the tool reports how far the picture can grow here
            let fit = ((x1 - x0) / (hw * 2.0)).min((y1 - y0) / (hh * 2.0));
            if fit < 0.98 {
                size_note(z, z * fit);
            }
            Ok([x0, y0, x1, y1])
        }
    }
}

/// A world's frame: ranges, rect and pixels per metre.
#[derive(Debug, Clone)]
pub struct World {
    pub id: String,
    pub x: [f64; 2],
    pub y: [f64; 2],
    pub rect: [f64; 4],
    pub sx: f64,
    pub sy: f64,
    /// The world's look: true for the default 2.5D, false for `style: "flat"`.
    pub style25: bool,
}

pub fn get_world(d: &Doc, id: &str) -> Result<World> {
    let o = find_object(&d.scene, id).ok_or_else(|| ToolError(format!("unknown world `{id}` (create it with phys_world first)")))?;
    if kind_of(o) != "axes" {
        return Err(ToolError(format!("`{id}` is not a world (axes)")));
    }
    let rng = |k: &str| -> [f64; 2] {
        let a = o.get(k).and_then(Value::as_array).cloned().unwrap_or_default();
        [a.first().and_then(Value::as_f64).unwrap_or(0.0), a.get(1).and_then(Value::as_f64).unwrap_or(1.0)]
    };
    let (x, y) = (rng("x_range"), rng("y_range"));
    let r = o.get("rect").and_then(Value::as_array).cloned().unwrap_or_default();
    let rv = |i: usize| r.get(i).and_then(Value::as_f64).unwrap_or(1.0);
    let rect = [rv(0), rv(1), rv(2), rv(3)];
    Ok(World { id: id.into(), x, y, rect, sx: rect[2] / (x[1] - x[0]), sy: rect[3] / (y[1] - y[0]), style25: o.get("phys_style").and_then(Value::as_str) != Some("flat") })
}

pub fn tracker_vals(d: &Doc) -> Vec<(String, f64)> {
    d.scene.get("trackers").and_then(Value::as_object).map(|m| m.iter().filter_map(|(k, v)| v.as_f64().map(|x| (k.clone(), x))).collect()).unwrap_or_default()
}

/// Value of an expression at the trackers' starting values.
pub fn eval0(d: &Doc, e: &str) -> Option<f64> {
    let tv = tracker_vals(d);
    let names: Vec<(&str, f64)> = tv.iter().map(|(k, v)| (k.as_str(), *v)).collect();
    Expr::parse(e).ok()?.eval(&names).ok().filter(|v| v.is_finite())
}

pub fn expr_of(d: &Doc, c: &Coord) -> Result<String> {
    c.to_expr(&var_names(&d.scene))
}

pub fn opt_expr(d: &Doc, c: &Option<Coord>, default: &str) -> Result<String> {
    match c {
        Some(c) => expr_of(d, c),
        None => Ok(default.to_string()),
    }
}

/// `k * e`, folded when `e` is a plain number.
pub fn scale_e(k: f64, e: &str) -> String {
    match as_num(e) {
        Some(v) => n(k * v),
        None => format!("({})*({})", n(k), e.trim()),
    }
}

pub fn add_e(a: &str, b: &str) -> String {
    match (as_num(a), as_num(b)) {
        (Some(x), Some(y)) => n(x + y),
        _ => format!("({})+({})", a.trim(), b.trim()),
    }
}

/// Group translate (scene px) that puts the world origin point at world position (x, y).
pub fn translate(w: &World, x: &str, y: &str) -> [String; 2] {
    [scale_e(w.sx, x), scale_e(-w.sy, y)]
}

pub fn fresh_check(d: &Doc, id: &str) -> Result<()> {
    check_id(id)?;
    if find_object(&d.scene, id).is_some() {
        return Err(ToolError(format!("id `{id}` already exists (pick another, or object_delete it first)")));
    }
    Ok(())
}

pub fn put(d: &mut Doc, v: Value) {
    d.objects_mut().push(v);
}

pub fn ensure_tracker(d: &mut Doc, name: &str, init: f64) -> Result<()> {
    check_id(name)?;
    let m = d.trackers_mut();
    if !m.contains_key(name) {
        m.insert(name.into(), json!(init));
    }
    Ok(())
}

pub fn action_id(d: &Doc, base: &str) -> String {
    crate::scene::fresh_action_id(&d.scene, base)
}

/// `create` (draw, for strokes and text) or `fade_in` (for groups and fills).
pub fn reveal(d: &mut Doc, id: &str, start: f64, dur: f64, fade: bool) {
    // an object that starts with the scene (t = 0) is on screen from the first frame: no reveal animation
    let dur = if start <= 1e-9 { 0.0 } else { dur };
    let aid = action_id(d, &format!("{}_{}", if fade { "fade_in" } else { "create" }, id.replace('.', "_")));
    d.timeline_mut().push(json!({"id": aid, "action": if fade { "fade_in" } else { "create" }, "target": id, "start": r3(start), "duration": dur, "ease": "smooth"}));
}

pub fn fade_out(d: &mut Doc, id: &str, start: f64, dur: f64) {
    let aid = action_id(d, &format!("fade_out_{}", id.replace('.', "_")));
    d.timeline_mut().push(json!({"id": aid, "action": "fade_out", "target": id, "start": r3(start), "duration": dur, "ease": "smooth"}));
}

/// Shared by the motion tools: `duration` (seconds the motion lasts) replaces `time_scale`; both is an error.
pub fn check_duration(duration: Option<f64>, time_scale: Option<f64>) -> Result<()> {
    if duration.is_some() && time_scale.is_some() {
        return Err(ToolError("give `duration` or `time_scale`, not both".into()));
    }
    if let Some(dd) = duration {
        check_pos(dd, "duration")?;
    }
    Ok(())
}

/// `fade_out: true` helper: fade every object in `created` (not the shared world, not group children: the group
/// carries them) over 0.45 s ending at `end`. Returns the time the fade starts.
pub fn fade_created(d: &mut Doc, created: &[String], world: &str, end: f64) -> f64 {
    let mut children: Vec<String> = vec![];
    let mut faded: Vec<String> = vec![];
    for o in d.scene.get("objects").and_then(Value::as_array).into_iter().flatten() {
        for c in o.get("children").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
            children.push(c.to_string());
        }
    }
    for a in d.scene.get("timeline").and_then(Value::as_array).into_iter().flatten() {
        if a["action"] == "fade_out" {
            if let Some(t) = a["target"].as_str() {
                faded.push(t.to_string());
            }
        }
    }
    let at = r3((end - 0.45).max(0.0));
    for id in created {
        if id == world || children.contains(id) || faded.contains(id) || find_object(&d.scene, id).is_none() {
            continue;
        }
        fade_out(d, id, at, 0.45);
    }
    at
}

/// Linear tween of a tracker; creates the tracker (at `from`) when missing.
pub fn tween(d: &mut Doc, tracker: &str, from: f64, to: f64, start: f64, dur: f64) -> Result<()> {
    ensure_tracker(d, tracker, from)?;
    // numbered ids without the quadratic search of fresh_action_id (keyframe chains have hundreds of tweens)
    let k = d.timeline_mut().iter().filter(|a| a.get("tracker").and_then(Value::as_str) == Some(tracker)).count();
    let cand = if k == 0 { format!("tween_{tracker}") } else { format!("tween_{tracker}_{}", k + 1) };
    let used = d.timeline_mut().iter().any(|a| a.get("id").and_then(Value::as_str) == Some(cand.as_str()));
    let aid = if used { action_id(d, &cand) } else { cand };
    d.timeline_mut().push(json!({"id": aid, "action": "tween", "tracker": tracker, "from": r6(from), "to": r6(to), "start": r3(start), "duration": r6(dur.max(1e-6)), "ease": "linear"}));
    Ok(())
}

pub fn r3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}
pub fn r6(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}
/// Round to 4 significant-ish decimals for numbers a caption will quote.
pub fn r4(v: f64) -> f64 {
    (v * 1e4).round() / 1e4
}

/// Where the next tool starts when `start` is not given: the end of the timeline, except that when the timeline ends
/// with a `fade_out` (a tool's `fade_out: true`; a stray late reveal within 1.5 s of it does not count) the next tool
/// starts as that fade begins, so the old picture fades out while the new one fades in and there is never an empty
/// frame between them (the alpha sum stays well above zero).
pub fn default_start(d: &Doc, start: Option<f64>) -> f64 {
    start.unwrap_or_else(|| {
        let end = timeline_end(d);
        let fades: Vec<(f64, f64)> = d
            .scene
            .get("timeline")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|a| a["action"] == "fade_out")
            .map(crate::scene::action_span)
            .collect();
        let fe = fades.iter().map(|f| f.1).fold(f64::NEG_INFINITY, f64::max);
        let at = if fe.is_finite() && fe >= end - 1.5 {
            fades.iter().filter(|f| f.1 >= fe - 0.02).map(|f| f.0).fold(f64::INFINITY, f64::min)
        } else {
            end
        };
        (at * 100.0).round() / 100.0
    })
}

/// Physics label sizes below were tuned for full-size viewing; this keeps them readable at contact-sheet / phone scale.
pub const LABEL_SCALE: f64 = 1.2;

pub fn text_obj(id: &str, world: &str, text: &str, at: [String; 2], size: f64, color: &str, align: &str) -> Value {
    json!({"id": id, "type": "text", "text": text, "pos": [0, 0], "size": (size * LABEL_SCALE).round(), "align": align, "on": world, "at": at, "color": color})
}

pub fn seg_obj(id: &str, world: &str, from: [String; 2], to: [String; 2], color: &str, width: f64, arrow: bool) -> Value {
    let mut v = json!({"id": id, "type": "segment", "on": world, "from": from, "to": to, "color": color, "width": width});
    if arrow {
        v["arrow"] = json!("end");
    }
    v
}

/// 1, 2 or 5 times a power of ten near `target`.
pub fn nice_step(target: f64) -> f64 {
    let target = target.max(1e-9);
    let p = 10f64.powf(target.log10().floor());
    let m = target / p;
    p * if m < 1.5 { 1.0 } else if m < 3.5 { 2.0 } else if m < 7.5 { 5.0 } else { 10.0 }
}

pub fn gval(d: &Doc, g: Option<f64>) -> f64 {
    g.unwrap_or_else(|| d.scene.pointer("/trackers/g").and_then(Value::as_f64).unwrap_or(9.81))
}

pub fn check_pos(v: f64, what: &str) -> Result<()> {
    if v.is_finite() && v > 0.0 {
        Ok(())
    } else {
        Err(ToolError(format!("{what} must be a positive number")))
    }
}

pub fn color_of(c: &Option<String>, d: &Doc, default: &str) -> Result<String> {
    match c {
        None => Ok(default.to_string()),
        Some(s) => crate::types::Color(s.clone()).resolve(&d.palette),
    }
}

// ---------------------------------------------------------------- phys_world

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WorldArgs {
    /// Id of the world axes (default `world`).
    pub id: Option<String>,
    /// Right end of the x axis in metres (default 20).
    pub x_max: Option<f64>,
    /// Top of the y axis in metres (default 8).
    pub y_max: Option<f64>,
    /// Left end of the x axis in metres (default 0).
    pub x_min: Option<f64>,
    /// Bottom of the y axis in metres (default 0; use a negative value to draw below the ground).
    pub y_min: Option<f64>,
    /// Gravity in m/s^2, stored as the tracker `g` (default 9.81).
    pub g: Option<f64>,
    /// `[x, y, w, h]` in scene units. Default: the largest equal-scale box in the free area (a bit of room is left for a title and caption).
    pub rect: Option<[f64; 4]>,
    /// Draw the ground line at y = 0 (default true).
    pub ground: Option<bool>,
    /// Draw the scale bar (default true).
    pub scale_bar: Option<bool>,
    /// Draw the `x (m)` and `y (m)` axis labels (default true).
    pub axis_labels: Option<bool>,
    /// Draw the vertical (y) axis with its ticks and `y (m)` label (default true). Use `false` for 1-D motion along x, where height means nothing.
    pub y_axis: Option<bool>,
    /// Draw the x axis line and its ticks (default true). `false` hides both axes and the `x (m)`/`y (m)` labels for a purely pictorial world; the physics lint stays on but skips the axis unit rule for this world.
    pub axes: Option<bool>,
    /// Start time of the reveal in seconds (default: end of the timeline).
    pub start: Option<f64>,
    /// `2.5d` (default): the ground is an earth slab with depth (lit top plane, gradient front, soft shadow) and the physics tools drawn in this world are shaded, shadowed and glowing. `flat` is the plain line-and-fill look. Other physics tools inherit this and may override it with their own `style`.
    pub style: Option<String>,
}

fn phys_world(s: &mut Session, a: WorldArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "world".into());
    let (x0, x1) = (a.x_min.unwrap_or(0.0), a.x_max.unwrap_or(20.0));
    let (y0, y1) = (a.y_min.unwrap_or(0.0), a.y_max.unwrap_or(8.0));
    if !(x1 > x0 && y1 > y0 && [x0, x1, y0, y1].iter().all(|v| v.is_finite())) {
        return Err(ToolError("x_max must be above x_min and y_max above y_min".into()));
    }
    let g = a.g.unwrap_or(9.81);
    check_pos(g, "g")?;
    let look25 = super::physics_look::parse_style(&a.style)?.unwrap_or(true);
    let mut warns = vec![];
    let out = s.edit(|d| {
        fresh_check(d, &id)?;
        let (vw, vh) = (d.scene.pointer("/viewport/w").and_then(Value::as_f64).unwrap_or(1280.0), d.scene.pointer("/viewport/h").and_then(Value::as_f64).unwrap_or(720.0));
        let (dx, dy) = (x1 - x0, y1 - y0);
        let has_ground = a.ground.unwrap_or(true) && y0 <= 0.0 && y1 >= 0.0;
        let mut wide = false;
        let rect = match a.rect {
            Some(r) => r,
            // 2.5D with a floor: tight framing, room below for the receding floor and above for the sky
            // a wide world leaves vertical slack: spend it on the full floor depth and balanced margins, so the scene fills the height
            None if look25 && has_ground && y0 >= 0.0 && dy * ((vw - 160.0) / dx) + 140.0 + super::look25::Floor::default().near_px + super::look25::Floor::default().thick_px <= vh => {
                wide = true;
                super::look25::frame_rect(vw, vh, dx, dy, 70.0, 70.0 + super::look25::Floor::default().near_px + super::look25::Floor::default().thick_px, 80.0)
            }
            None if look25 && has_ground && y0 >= 0.0 => super::look25::frame_rect(vw, vh, dx, dy, 95.0, 135.0, 80.0),
            None => {
                let (aw, ah) = (vw - 160.0, vh - 230.0);
                let k = (aw / dx).min(ah / dy);
                let (w, h) = (dx * k, dy * k);
                [((vw - w) / 2.0).round(), (95.0 + (ah - h) / 2.0).round(), w.round(), h.round()]
            }
        };
        let sxy = [rect[2] / dx, rect[3] / dy];
        if ((sxy[0] / sxy[1]) - 1.0).abs() > 0.02 {
            warns.push(format!("the world is not drawn at equal scale ({:.1} px/m horizontally, {:.1} px/m vertically): circles and angles will look distorted", sxy[0], sxy[1]));
        }
        let step = nice_step(dx.max(dy) / 8.0);
        let ystep = nice_step(dy / 6.0);
        let mut wobj = json!({"id": id, "label": "Physics world", "type": "axes", "x_range": [x0, x1, step.max(nice_step(dx / 8.0))], "y_range": [y0, y1, ystep],
            "rect": rect, "show": true, "clip": true, "tick_format": "decimal", "show_y_axis": a.y_axis.unwrap_or(true)});
        if a.axes == Some(false) {
            wobj["show_x_axis"] = json!(false);
            wobj["show_y_axis"] = json!(false);
        }
        if !look25 {
            wobj["phys_style"] = json!("flat");
        } else {
            wobj["color"] = json!(super::look25::AXES_SUBTLE);
        }
        let start = default_start(d, a.start);
        let mut slab = vec![];
        let mut floor = None;
        if look25 && has_ground {
            // before the axes, so the tick labels are drawn over the slab
            let (ids, fl) = super::physics_look::put_ground_slab(d, &id, [x0, x1], sxy[0], sxy[1], y0, y1, (vh - if wide { 60.0 } else { 130.0 } - (rect[1] + rect[3])).max(24.0), rect[0].min(vw - rect[0] - rect[2]) - 4.0, rect[1] - 40.0)?;
            slab = ids;
            floor = Some(fl);
        }
        let ground_ticks = match floor {
            // ticks belong on the floor's front edge, not across the floor: hide the axis' own x ticks
            Some(fl) if a.axes != Some(false) && y0 >= 0.0 => {
                wobj["show_x_axis"] = json!(false);
                wobj["phys_ticks"] = json!("floor");
                let px = super::look25::Px { sx: sxy[0], sy: sxy[1] };
                let st = step.max(nice_step(dx / 8.0));
                let mut ticks = vec![];
                let mut v = (x0 / st).ceil() * st;
                while v <= x1 + 1e-9 {
                    // not wide: the scale bar sits on the near edge at the right, so no tick under it
                    let bar_clear = wide || !a.scale_bar.unwrap_or(true) || v < x1 - 0.8 - nice_step(dx / 6.0) - px.x(8.0);
                    if x1 - v > px.x(75.0) && bar_clear {
                        ticks.push((v, n(v)));
                    }
                    v += st;
                }
                super::look25::floor_ticks(&format!("{id}_ft"), &id, px, -px.y(fl.near_px), &ticks)
            }
            _ => vec![],
        };
        put(d, wobj);
        ensure_tracker(d, "g", g)?;
        d.trackers_mut().insert("g".into(), json!(g));
        reveal(d, &id, start, 0.8, false);
        let mut created = vec![id.clone()];
        for sid in slab {
            reveal(d, &sid, start, 0.8, true);
            created.push(sid);
        }
        if has_ground {
            let gid = format!("{id}_ground");
            fresh_check(d, &gid)?;
            let (gc, gw) = if look25 { (super::look25::GRID, 1.5) } else { (C_GROUND, 5.0) };
            let mut gobj = seg_obj(&gid, &id, [n(x0), "0".into()], [n(x1), "0".into()], gc, gw, false);
            if look25 {
                gobj["opacity"] = json!("0.3");
            }
            put(d, gobj);
            reveal(d, &gid, start, 0.8, false);
            created.push(gid);
        }
        for o in ground_ticks {
            let oid = o["id"].as_str().unwrap_or_default().to_string();
            put(d, o);
            reveal(d, &oid, start + 0.2, 0.6, false);
            created.push(oid);
        }
        // on the floor's front slab, unless the world itself extends below the ground line (the slab then lies inside it)
        // in a wide frame there is room under the slab: the bar and label sit there, clear of the tick labels on the floor's near edge
        let by_floor = floor.filter(|_| y0 >= 0.0).map(|fl| -(fl.near_px + if wide { fl.thick_px + 22.0 } else { 0.5 * fl.thick_px }) / sxy[1]);
        if a.scale_bar.unwrap_or(true) {
            // below the x axis at the left, outside the plot (never floating inside the trajectory area)
            let len = nice_step(dx / 6.0);
            let (bx0, by) = (if by_floor.is_some() { x1 - 0.8 - len } else { x0 }, by_floor.unwrap_or(y0 - 64.0 / sxy[1]));
            let (sid, lid) = (format!("{id}_scale"), format!("{id}_scale_lbl"));
            fresh_check(d, &sid)?;
            fresh_check(d, &lid)?;
            put(d, seg_obj(&sid, &id, [n(bx0), n(by)], [n(bx0 + len), n(by)], C_MUTED, 4.0, false));
            if by_floor.is_some() && wide {
                // at the right end of the floor, label to the left of the bar
                put(d, text_obj(&lid, &id, &format!("{} m", n(len)), [n(bx0 - 14.0 / sxy[0]), n(by)], 20.0, C_MUTED, "right"));
            } else {
                // on a floor that is not wide the label drops a little, clear of the "x (m)" title above the floor edge
                let ly = if by_floor.is_some() { by - 5.0 / sxy[1] } else { by };
                put(d, text_obj(&lid, &id, &format!("{} m", n(len)), [n(bx0 + len + 14.0 / sxy[0]), n(ly)], 20.0, C_MUTED, "left"));
            }
            reveal(d, &sid, start + 0.4, 0.6, false);
            reveal(d, &lid, start + 0.4, 0.6, false);
            created.extend([sid, lid]);
        }
        if a.axis_labels.unwrap_or(true) && a.axes != Some(false) {
            let (xl, yl) = (format!("{id}_xlab"), format!("{id}_ylab"));
            fresh_check(d, &xl)?;
            fresh_check(d, &yl)?;
            let xly = floor.filter(|_| y0 >= 0.0).map_or(y0 - 64.0 / sxy[1], |fl| -(fl.near_px - 20.0) / sxy[1]);
            put(d, text_obj(&xl, &id, "x (m)", [n(x1), n(xly)], 20.0, C_MUTED, "right"));
            reveal(d, &xl, start + 0.4, 0.6, false);
            created.push(xl);
            if a.y_axis.unwrap_or(true) {
                put(d, text_obj(&yl, &id, "y (m)", [n(x0 + 0.015 * dx), n(y1 + 0.04 * dy)], 20.0, C_MUTED, "left"));
                reveal(d, &yl, start + 0.4, 0.6, false);
                created.push(yl);
            }
        }
        Ok((created, rect, sxy, start))
    })?;
    let (created, rect, sxy, start) = out;
    Ok(Outcome::new(format!("world `{id}`: x {x0}..{x1} m, y {y0}..{y1} m, g = {g} m/s^2, {:.1} px per metre", sxy[0]))
        .created(created)
        .warnings(warns)
        .data(json!({"world": id, "x_range": [x0, x1], "y_range": [y0, y1], "rect": rect, "px_per_m": [r4(sxy[0]), r4(sxy[1])], "g": g, "start": start, "end": r3(start + 1.2)})))
}

// ---------------------------------------------------------------- phys_body

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyArgs {
    /// Id of the body group (children are `<id>_shape`, `<id>_label` ...).
    pub id: String,
    /// `ball` (default), `block`, `cart` (body with two wheels) or `spring_end` (mass block with a hook on its left face, where a spring attaches).
    pub kind: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// Centre x in metres: a number or an expression of trackers (default 0).
    pub x: Option<Coord>,
    /// Centre y in metres (default: resting on the ground, i.e. half the body height).
    pub y: Option<Coord>,
    /// Characteristic size in metres: ball diameter, block width, cart width / 1.4 (default 0.6).
    pub size: Option<f64>,
    /// Text drawn above the body, e.g. `m = 2 kg`.
    pub label: Option<String>,
    /// Palette role or hex (default yellow).
    pub color: Option<String>,
    /// Reveal time in seconds (default: end of the timeline); `reveal:false` skips the reveal.
    pub start: Option<f64>,
    pub reveal: Option<bool>,
    /// 2.5D look: a style preset (`flat`, `soft`, `raised`, `extruded`, `glass`) or `none` for a flat, unstyled body.
    /// Default: `raised` (a ball also gets a radial-gradient shading).
    pub style: Option<String>,
}

/// Body kinds `phys_body` can draw.
pub const BODY_KINDS: [&str; 4] = ["ball", "block", "cart", "spring_end"];

/// The `body` option of the motion tools: the icon drawn for the moving body. `default` when absent; an error listing `allowed` otherwise.
pub fn body_kind(arg: &Option<String>, default: &str, allowed: &[&str]) -> Result<String> {
    match arg.as_deref() {
        None => Ok(default.to_string()),
        Some(k) if allowed.contains(&k) => Ok(k.to_string()),
        Some(k) => Err(ToolError(format!("unknown body `{k}` (one of: {})", allowed.join(", ")))),
    }
}

/// How far the body reaches left of its centre, in metres (where a spring ends).
pub fn body_left_reach(kind: &str, size: f64) -> f64 {
    match kind {
        "cart" => size * 0.7,
        "spring_end" => size * 0.5 + size * 0.15,
        _ => size * 0.5,
    }
}

/// Height of a body in metres of world `w`. A cart is drawn with pixel proportions (width `1.4 size` metres, wheels round),
/// so on a world whose x and y scales differ its height in metres is converted with `sx / sy`.
pub fn body_height_in(kind: &str, size: f64, w: &World) -> f64 {
    match kind {
        "cart" => body_height(kind, size) * w.sx / w.sy,
        _ => body_height(kind, size),
    }
}

pub fn body_height(kind: &str, size: f64) -> f64 {
    match kind {
        "ball" => size,
        "block" | "spring_end" => size * 0.6,
        _ => size * 0.5 + size * 0.32,
    }
}

/// The group style of a body: `raised` by default (a ball is shaded with a radial gradient so it reads as a sphere),
/// `none` for no style, or any preset name.
fn body_style(kind: &str, style: &Option<String>) -> Result<Option<Value>> {
    match style.as_deref() {
        Some("none") => Ok(None),
        Some(p) => {
            let m = json!({"preset": p});
            crate::look::check_look(m.as_object().unwrap())?;
            Ok(Some(m))
        }
        None if kind == "ball" => Ok(Some(json!({"preset": "raised", "gradient": {"kind": "radial", "stops": ["lighter:0.55", "darker:0.25"]}}))),
        None => Ok(Some(json!({"preset": "raised"}))),
    }
}

/// `readout` option of the motion tools: `true` (default text) or a template with named placeholders.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum ReadoutArg {
    On(bool),
    Template(String),
}

/// Add a live text readout at the world's top-right corner when `arg` asks for one. `vars` maps placeholder names
/// (`{t}`, `{v}` ...) to expressions of the tool's tracker; `{name}` or `{name:.1f}` become live values.
// mirrors the tool's local state
#[allow(clippy::too_many_arguments)]
pub fn add_readout(d: &mut Doc, id: &str, wid: &str, w: &World, arg: &Option<ReadoutArg>, vars: &[(&str, String)], default: &str, start: f64, created: &mut Vec<String>) -> Result<()> {
    let mut text = match arg {
        None | Some(ReadoutArg::On(false)) => return Ok(()),
        Some(ReadoutArg::On(true)) => default.to_string(),
        Some(ReadoutArg::Template(t)) => t.clone(),
    };
    for (name, expr) in vars {
        text = text.replace(&format!("{{{name}}}"), &format!("{{({expr}):.2f}}")).replace(&format!("{{{name}:"), &format!("{{({expr}):"));
    }
    if !text.contains('{') {
        return Err(ToolError("readout needs at least one {placeholder}, e.g. \"v = {v:.1f} m/s\"".into()));
    }
    let known: Vec<&str> = vars.iter().map(|v| v.0).collect();
    crate::tools::text::check_template(d, &text).map_err(|e| ToolError(format!("{} (readout placeholders here: {})", e.0, known.join(", "))))?;
    let rid = format!("{id}_readout");
    fresh_check(d, &rid)?;
    put(d, text_obj(&rid, wid, &text, [n(w.x[1] - 10.0 / w.sx), n(w.y[1] - 22.0 / w.sy)], 26.0, C_MUTED, "right"));
    reveal(d, &rid, start, 0.5, false);
    created.push(rid);
    Ok(())
}

/// Build a body group into `d` (shared with the motion tools).
pub fn make_body(d: &mut Doc, a: &BodyArgs) -> Result<()> {
    let kind = a.kind.clone().unwrap_or_else(|| "ball".into());
    if !BODY_KINDS.contains(&kind.as_str()) {
        return Err(ToolError(format!("unknown body kind `{kind}` (ball, block, cart or spring_end)")));
    }
    let size = a.size.unwrap_or(0.6);
    check_pos(size, "size")?;
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let id = a.id.clone();
    fresh_check(d, &id)?;
    let w = get_world(d, &wid)?;
    let col = color_of(&a.color, d, C_BODY)?;
    let h = body_height_in(&kind, size, &w);
    let x = opt_expr(d, &a.x, "0")?;
    let y = match &a.y {
        Some(c) => expr_of(d, c)?,
        None => n(h / 2.0),
    };
    let mut kids = vec![];
    let shape = format!("{id}_shape");
    match kind.as_str() {
        "ball" => {
            let r = (size * w.sx / 2.0).clamp(5.0, 60.0);
            put(d, json!({"id": shape, "type": "point", "on": wid, "x": "0", "y": "0", "radius": r, "color": col}));
            kids.push(shape.clone());
        }
        "block" | "spring_end" => {
            let (hw, hh) = (size / 2.0, h / 2.0);
            put(d, json!({"id": shape, "type": "polygon", "on": wid, "closed": true, "color": col, "width": 3, "fill": col, "fill_opacity": 0.35,
                "points": [[n(-hw), n(-hh)], [n(hw), n(-hh)], [n(hw), n(hh)], [n(-hw), n(hh)]]}));
            kids.push(shape.clone());
            if kind == "spring_end" {
                // a hook on the left face: out, up and back, like the eye a spring catches on
                let hook = format!("{id}_hook");
                fresh_check(d, &hook)?;
                let (o, u) = (size * 0.15, size * 0.12);
                put(d, json!({"id": hook, "type": "polyline", "on": wid, "closed": false, "color": C_HUB, "width": 3,
                    "points": [[n(-hw), n(0.0)], [n(-hw - o), n(0.0)], [n(-hw - o), n(u)], [n(-hw - o * 0.3), n(u)]]}));
                kids.push(hook);
            }
        }
        _ => {
            let hw = size * 0.7;
            let wr = size * 0.16;
            // pixel proportions: a metre of height may be a different length than a metre of width
            let ky = w.sx / w.sy;
            let (b0, b1) = (-h / 2.0 + wr * ky * 2.0, h / 2.0);
            put(d, json!({"id": shape, "type": "polygon", "on": wid, "closed": true, "color": col, "width": 3, "fill": col, "fill_opacity": 0.35,
                "points": [[n(-hw), n(b0)], [n(hw), n(b0)], [n(hw), n(b1)], [n(-hw), n(b1)]]}));
            kids.push(shape.clone());
            for (i, wx) in [-hw * 0.55, hw * 0.55].iter().enumerate() {
                let wheel = format!("{id}_wheel{}", i + 1);
                fresh_check(d, &wheel)?;
                // wheels are polygons, not points: a point whose group-relative y is below the world's y_min is culled
                let ring = |rad: f64| -> Vec<[String; 2]> { (0..24).map(|k| { let t = std::f64::consts::TAU * k as f64 / 24.0; [n(wx + rad * t.cos()), n(-h / 2.0 + (wr + rad * t.sin()) * ky)] }).collect() };
                put(d, json!({"id": wheel, "type": "polygon", "on": wid, "closed": true, "color": C_WHEEL, "width": 2, "fill": C_WHEEL, "fill_opacity": 0.9, "points": ring(wr)}));
                kids.push(wheel);
                let hub = format!("{id}_hub{}", i + 1);
                fresh_check(d, &hub)?;
                put(d, json!({"id": hub, "type": "polygon", "on": wid, "closed": true, "color": C_HUB, "width": 1, "fill": C_HUB, "fill_opacity": 1.0, "points": ring(wr * 0.4)}));
                kids.push(hub);
            }
        }
    }
    if let Some(l) = &a.label {
        let lid = format!("{id}_label");
        fresh_check(d, &lid)?;
        // keep the label off the y axis: when the body is within half a label of the left edge, shift the label right
        let need = (prayog_core::text::text_width(l, (20.0 * LABEL_SCALE).round() as f32) as f64 / 2.0 + 12.0) / w.sx;
        let near = match eval0(d, &x) {
            Some(x0) if as_num(&x).is_some() => x0 - w.x[0] < need,
            _ => true,
        };
        let lx = if near { format!("max(0,{}-(({x})-{}))", n(need), n(w.x[0])) } else { "0".to_string() };
        put(d, text_obj(&lid, &wid, l, [lx, n(h / 2.0 + 18.0 / w.sy)], 20.0, C_TEXT, "center"));
        kids.push(lid);
    }
    let tr = translate(&w, &x, &y);
    let mut grp = json!({"id": id, "label": format!("{kind} {id}"), "type": "group", "children": kids, "transform": {"translate": tr, "origin": ["0", "0"]}});
    if let Some(st) = body_style(&kind, &a.style)? {
        grp["style"] = st;
    }
    put(d, grp);
    if a.reveal.unwrap_or(true) {
        let st = default_start(d, a.start);
        reveal(d, &id, st, 0.5, true);
    }
    Ok(())
}

fn phys_body(s: &mut Session, a: BodyArgs) -> Result<Outcome> {
    let kind = a.kind.clone().unwrap_or_else(|| "ball".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let size = a.size.unwrap_or(0.6);
    let id = a.id.clone();
    s.edit(|d| make_body(d, &a))?;
    let d = s.doc();
    let (x0, y0) = (eval0(d, &opt_expr(d, &a.x, "0")?), a.y.as_ref().and_then(|c| expr_of(d, c).ok()).and_then(|e| eval0(d, &e)));
    Ok(Outcome::new(format!("{kind} `{id}` on world `{wid}`")).created(vec![id]).data(json!({"x0": x0, "y0": y0, "height_m": r4(get_world(d, &wid).map_or_else(|_| body_height(&kind, size), |w| body_height_in(&kind, size, &w)))})))
}

// ---------------------------------------------------------------- phys_vector

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VectorArgs {
    /// Id of the vector group.
    pub id: String,
    /// Body (from phys_body) the arrow is attached to: it moves with it.
    pub body: Option<String>,
    /// Fixed tail position `[x, y]` in metres when there is no body.
    pub at: Option<[Coord; 2]>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// x component: number or expression of trackers, in the vector's own unit (N, m/s, m/s^2).
    pub vx: Coord,
    /// y component.
    pub vy: Coord,
    /// `force` (default), `velocity` or `acceleration`: sets the default colour.
    pub kind: Option<String>,
    /// Palette role or hex colour overriding the colour of the kind (arrow and label).
    pub color: Option<String>,
    /// Label text, e.g. `mg`, `v`, `F = 12 N`. Default: F, v or a by kind.
    pub label: Option<String>,
    /// Metres of arrow per unit of the vector (default 0.1).
    pub scale: Option<f64>,
    /// Also draw dashed x and y components (default false).
    pub components: Option<bool>,
    /// Reveal time in seconds (default: end of the timeline).
    pub start: Option<f64>,
    /// Time in seconds at which the arrow fades out again. Default: when the attached body's motion ends (its last tween), if that is known when the vector is made; otherwise it stays.
    pub until: Option<f64>,
    /// Fade the arrow out automatically when the body's motion ends (default true). `false` keeps it on screen.
    pub fade_at_rest: Option<bool>,
}

/// End time of the motion of `body`: the last tween (start + duration) of any tracker its position uses.
pub fn body_motion_end(d: &Doc, body: &str) -> Option<f64> {
    let tr = body_translate(d, body).ok()?;
    let mut names = vec![];
    for e in &tr {
        if let Ok(x) = Expr::parse(e) {
            x.free_vars(&mut names);
        }
    }
    let tl = d.scene.get("timeline").and_then(Value::as_array)?;
    tl.iter()
        .filter(|a| a.get("action").and_then(Value::as_str) == Some("tween"))
        .filter(|a| a.get("tracker").and_then(Value::as_str).is_some_and(|t| names.iter().any(|n| n == t)))
        .filter_map(|a| Some(a.get("start")?.as_f64()? + a.get("duration")?.as_f64()?))
        .fold(None, |m: Option<f64>, e| Some(m.map_or(e, |x| x.max(e))))
}

pub struct VecSpec {
    pub id: String,
    pub world: String,
    pub translate: [String; 2],
    pub vx: String,
    pub vy: String,
    pub color: String,
    pub label: String,
    pub scale: f64,
    pub components: bool,
    pub start: f64,
    pub until: Option<f64>,
    /// Half extent `[x, y]` in metres of the body the arrow starts from: the label keeps clear of it.
    pub clear: [f64; 2],
}

/// First time in `0..t_max` at which the label of a downward-pointing vector (tail at height `y(t)`, tip at `y + k * vy`)
/// would reach the axis tick labels below the ground line; `None` if it never does.
pub fn ground_clear_time(y: &dyn Fn(f64) -> f64, vy: &dyn Fn(f64) -> f64, k: f64, sy: f64, t_max: f64) -> Option<f64> {
    (0..=400).map(|i| t_max * i as f64 / 400.0).find(|t| y(*t) + k * vy(*t) < 30.0 / sy)
}

/// Half extent in metres of a body group's shape (for label clearance); `[0, 0]` when unknown.
pub fn body_half_extent(d: &Doc, body: &str, w: &World) -> [f64; 2] {
    let Some(o) = find_object(&d.scene, body) else { return [0.0, 0.0] };
    let Some(shape) = o.get("children").and_then(Value::as_array).and_then(|c| c.first()).and_then(Value::as_str).and_then(|id| find_object(&d.scene, id)) else { return [0.0, 0.0] };
    if let Some(r) = shape.get("radius").and_then(Value::as_f64) {
        return [r / w.sx, r / w.sy];
    }
    let mut m = [0.0f64; 2];
    for p in shape.get("points").and_then(Value::as_array).into_iter().flatten() {
        for (i, mi) in m.iter_mut().enumerate() {
            if let Some(v) = p.get(i).and_then(Value::as_str).and_then(as_num) {
                *mi = mi.max(v.abs());
            }
        }
    }
    m
}

/// Build a vector group (arrow, label, optional components). `translate` is the tail position in px.
pub fn build_vector(d: &mut Doc, v: &VecSpec) -> Result<()> {
    let id = &v.id;
    fresh_check(d, id)?;
    let (tx, ty) = (scale_e(v.scale, &v.vx), scale_e(v.scale, &v.vy));
    let mut kids = vec![];
    let aid = format!("{id}_arrow");
    fresh_check(d, &aid)?;
    put(d, seg_obj(&aid, &v.world, ["0".into(), "0".into()], [tx.clone(), ty.clone()], &v.color, 5.0, true));
    kids.push(aid);
    let lid = format!("{id}_label");
    fresh_check(d, &lid)?;
    // label a little beyond the tip, on the side the arrow points
    let w = get_world(d, &v.world)?;
    // The label sits just beyond the tip, and never closer to the tail than the body's edge plus the label itself.
    let half_w = prayog_core::text::text_width(&v.label, (22.0 * LABEL_SCALE).round() as f32) as f64 / 2.0;
    // a (nearly) vertical arrow keeps its label to the right of the shaft, clear of the y axis and the arrow itself
    let lx = format!("sign({tx})*(max(abs({tx}),{})+{})+step(4-abs({tx})*{})*{}", n(v.clear[0]), n((half_w + 6.0) / w.sx), n(w.sx), n((half_w + 8.0) / w.sx));
    // text is drawn above its baseline: 8 px above an up-pointing tip, 22 px below a down-pointing one, centred on a horizontal arrow
    let ly = format!("sign({ty})*max(abs({ty}),{})+(20*sign({ty})-9)*{}", n(v.clear[1]), n(1.0 / w.sy));
    let mut lbl = text_obj(&lid, &v.world, &v.label, [lx, ly], 22.0, &v.color, "center");
    // an arrow shorter than 6 px has nothing to name: hide its label (e.g. vA when vA = 0)
    lbl["opacity"] = json!(format!("step(abs({tx})*{}+abs({ty})*{}-6)", n(w.sx), n(w.sy)));
    put(d, lbl);
    kids.push(lid);
    if v.components {
        for (suffix, to) in [("x", [tx.clone(), "0".to_string()]), ("y", ["0".to_string(), ty.clone()])] {
            let cid = format!("{id}_{suffix}");
            fresh_check(d, &cid)?;
            let mut o = seg_obj(&cid, &v.world, ["0".into(), "0".into()], to, &v.color, 3.0, true);
            o["dash"] = json!([8, 6]);
            o["opacity"] = json!("0.7");
            put(d, o);
            kids.push(cid);
        }
    }
    put(d, json!({"id": id, "label": format!("vector {}", v.label), "type": "group", "children": kids, "transform": {"translate": v.translate, "origin": ["0", "0"]}}));
    reveal(d, id, v.start, 0.5, true);
    if let Some(u) = v.until {
        if u <= v.start + 0.5 {
            return Err(ToolError(format!("`until` ({u} s) must be after the reveal ({} s + 0.5 s)", r3(v.start))));
        }
        fade_out(d, id, u, 0.4);
    }
    Ok(())
}

/// The translate strings of a body group.
pub fn body_translate(d: &Doc, body: &str) -> Result<[String; 2]> {
    let o = find_object(&d.scene, body).ok_or_else(|| ToolError(format!("unknown body `{body}` (create it with phys_body)")))?;
    let t = o.pointer("/transform/translate").and_then(Value::as_array).ok_or_else(|| ToolError(format!("`{body}` is not a body made by phys_body (no position)")))?;
    let g = |i: usize| t.get(i).and_then(Value::as_str).map(str::to_string).ok_or_else(|| ToolError("body position is malformed".into()));
    Ok([g(0)?, g(1)?])
}

fn phys_vector(s: &mut Session, a: VectorArgs) -> Result<Outcome> {
    let kind = a.kind.clone().unwrap_or_else(|| "force".into());
    let (col, deflabel) = match kind.as_str() {
        "force" => (C_FORCE, "F"),
        "velocity" => (C_VEL, "v"),
        "acceleration" => (C_ACC, "a"),
        o => return Err(ToolError(format!("unknown vector kind `{o}` (force, velocity or acceleration)"))),
    };
    let scale = a.scale.unwrap_or(0.1);
    check_pos(scale, "scale")?;
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let id = a.id.clone();
    let mut info = json!({});
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let (vx, vy) = (expr_of(d, &a.vx)?, expr_of(d, &a.vy)?);
        let translate = match (&a.body, &a.at) {
            (Some(b), _) => body_translate(d, b)?,
            (None, Some(p)) => translate(&w, &expr_of(d, &p[0])?, &expr_of(d, &p[1])?),
            (None, None) => return Err(ToolError("give `body` (attach to a body) or `at` (a fixed tail position)".into())),
        };
        check_expr(&vx, &var_names(&d.scene))?;
        let (mx, my) = (eval0(d, &vx), eval0(d, &vy));
        if let (Some(x), Some(y)) = (mx, my) {
            info = json!({"magnitude_at_start": r4((x * x + y * y).sqrt()), "length_m_at_start": r4(scale * (x * x + y * y).sqrt())});
        }
        let start = default_start(d, a.start);
        let mut until = a.until;
        if until.is_none() && a.fade_at_rest.unwrap_or(true) {
            if let Some(end) = a.body.as_deref().and_then(|b| body_motion_end(d, b)) {
                if end > start + 0.5 {
                    until = Some(r3(end));
                    info["fades_at"] = json!(r3(end));
                }
            }
        }
        let clear = a.body.as_deref().map_or([0.0, 0.0], |b| body_half_extent(d, b, &w));
        let col = color_of(&a.color, d, col)?;
        build_vector(d, &VecSpec { id: id.clone(), world: wid.clone(), translate, vx, vy, color: col, label: a.label.clone().unwrap_or_else(|| deflabel.to_string()), scale, components: a.components.unwrap_or(false), start, until, clear })
    })?;
    Ok(Outcome::new(format!("{kind} vector `{id}`")).created(vec![id]).data(info))
}
