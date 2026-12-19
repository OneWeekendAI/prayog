//! `world3d` (toolset graph): a 3D world drawn through the CPU projector in `crate::geom3d`. One call builds the 2.5D
//! backdrop, the camera, 3D axes with ticks and x / y / z labels, and the points, lines, arrows and planes you list, all
//! depth sorted together (painter's algorithm) and written as ordinary polygons, segments and text on the hidden canvas
//! frame. `orbit` sweeps the camera continuously (see `emit_orbit`).
//! Later 3D tools build a `geom3d::Scene3d` and call `emit_frames`.
use super::camrig::{emit_rig, live_pos, rig_plan, set_until, CamDrive, CamKeyIn, Extra, LiveCtx, Pos, RigPlan};
use super::physics::{fade_out, fresh_check, reveal};
use crate::geom3d::*;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use crate::types::Color;
use serde_json::{json, Value};

/// Deep navy of the 2.5D backdrop (scene background and the rim of the vignette).
pub const NAVY: &str = "#070c1a";
const NAVY_LIT: &str = "#26407a";

#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct World3dArgs {
    /// Wanted id (default `w3d`). Objects are `<id>_<k>` (one frame) or `<id>_f<j>_<k>`; group `<id>` / `<id>_f<j>`.
    pub id: Option<String>,
    /// "2.5d" (default: navy backdrop, key light upper-left, Lambert shading, soft floor shadows) or "flat" (no backdrop, shading or shadows).
    pub style: Option<String>,
    /// Canvas region [x, y, w, h] the world is drawn in (default: the whole frame below a 60 px title strip).
    pub rect: Option<[f64; 4]>,
    /// Axis ranges [min, max] or [min, max, step]; default [-3, 3, 1] each.
    pub x_range: Option<Vec<f64>>,
    pub y_range: Option<Vec<f64>>,
    pub z_range: Option<Vec<f64>>,
    /// Draw the three axes with ticks, tick numbers and labels (default true).
    pub axes: Option<bool>,
    /// Axis names (default ["x", "y", "z"]).
    pub axis_labels: Option<Vec<String>>,
    /// Draw a lit floor grid at z_min that catches shadows (default true in 2.5d).
    pub floor: Option<bool>,
    /// Camera: azimuth / elevation in degrees, distance, fov (deg), projection ("perspective" default or "orthographic"), target [x, y, z].
    pub camera: Option<CameraArgs>,
    /// Animate the camera continuously: azimuth_to (and optionally elevation_to) over `duration` seconds, eased.
    pub orbit: Option<OrbitArgs>,
    pub points: Option<Vec<PointIn>>,
    pub lines: Option<Vec<LineIn>>,
    pub arrows: Option<Vec<LineIn>>,
    pub planes: Option<Vec<PlaneIn>>,
    /// Scene time the world appears (default: end of the timeline so far).
    pub begin: Option<f64>,
    /// Seconds after `begin` that the time variable `t` runs for (default 8), when points or lines use `t`.
    pub animate_for: Option<f64>,
}

#[derive(Debug, Clone, Default, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CameraArgs {
    /// Keyframed camera: [{t, azimuth, elevation, distance, target, fov, ease}] (see `CamKeyIn`). Fields left out keep the previous key's value; angles take the short way; the camera moves between keys with the `ease` of the key it arrives at. Replaces `orbit`.
    pub keys: Option<Vec<CamKeyIn>>,
    /// Drive camera parameters from scene variables: {azimuth, elevation, distance, fov: "expression", target: [ex, ey, ez]}. `anim_tween_var` on those variables then moves the camera.
    pub drive: Option<CamDrive>,
    pub azimuth: Option<f64>,
    pub elevation: Option<f64>,
    pub distance: Option<f64>,
    pub fov: Option<f64>,
    pub projection: Option<String>,
    pub target: Option<[f64; 3]>,
}

#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OrbitArgs {
    /// Final azimuth (degrees); the sweep starts at the camera azimuth.
    pub azimuth_to: f64,
    /// Final elevation (default: unchanged).
    pub elevation_to: Option<f64>,
    /// Seconds the sweep takes (0.5 to 30).
    pub duration: f64,
    /// Ignored (kept for older scripts): the sweep is continuous, not stepped.
    pub fps: Option<f64>,
    /// Seconds the first view is held before the sweep (default 0.8).
    pub delay: Option<f64>,
}

#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PointIn {
    /// [x, y, z]; each may be an expression of `t` (seconds) and scene variables, e.g. ["cos(t)", "sin(t)", "t/4"].
    pub at: [Pos; 3],
    pub color: Option<String>,
    pub label: Option<String>,
    /// World radius (default 0.1).
    pub radius: Option<f64>,
}

/// A line (`from` + `to`, or a `points` polyline). For arrows `to` carries the head.
#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LineIn {
    /// Coordinates are numbers or expressions of `t` and scene variables.
    pub from: Option<[Pos; 3]>,
    pub to: Option<[Pos; 3]>,
    pub points: Option<Vec<[Pos; 3]>>,
    pub color: Option<String>,
    /// Pixels (default 3).
    pub width: Option<f64>,
    pub label: Option<String>,
}

#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlaneIn {
    /// A point on the plane (default the origin).
    pub point: Option<[f64; 3]>,
    /// Normal vector (default [0, 0, 1]).
    pub normal: Option<[f64; 3]>,
    /// Half side of the square drawn (default 2).
    pub size: Option<f64>,
    pub color: Option<String>,
    /// 0..1 (default 0.35).
    pub opacity: Option<f64>,
    /// Grid cells per side (default 4, 0 for none).
    pub grid: Option<usize>,
    pub label: Option<String>,
}

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("world3d", "graph", 2, "A 3D world on the 2D canvas: CPU projection, painter's-algorithm depth sorting, Lambert shading from a key light upper-left, soft floor shadows, navy 2.5D backdrop (`style`: \"flat\" turns the backdrop, shading and shadows off; the scene background is set to deep navy in 2.5d). One call draws everything: `camera` {azimuth, elevation, distance, fov, projection: perspective|orthographic, target}; 3D axes with ticks, numbers and labels (`x_range`, `y_range`, `z_range` as [min, max, step], `axis_labels`); `points` [{at:[x,y,z], color, label, radius}]; `lines` [{from, to | points, color, width, label}]; `arrows` (same fields, head at the end); `planes` [{point, normal, size, color, opacity, grid, label}] (translucent quad with a grid); `floor` grid at z_min that catches shadows. z is up. `orbit` {azimuth_to, elevation_to, duration, fps, delay} sweeps the camera: the camera moves continuously: every vertex is an expression of a tracker tweened with smooth easing, so a frame at any time t shows the camera at the eased azimuth/elevation for t (the draw order is re-chosen in slices of about 15 degrees, one object set per slice: keep scenes light when orbiting). Faces are sorted by their centre, so very large faces next to small ones can mis-order. `camera.keys` [{t, azimuth, elevation, distance, target, fov, ease: smooth|linear|in|out}] keyframes the camera (omitted fields keep the previous key, angles turn the short way, the camera holds the first / last key outside them; instead of `orbit`); `camera.drive` {azimuth, elevation, distance, fov, target} are expressions of scene variables so `anim_tween_var` moves the camera. `points[].at`, `lines` / `arrows` `from`, `to`, `points` coordinates may be numbers or expressions of `t` (seconds, runs for `animate_for` seconds, default 8) and scene variables, e.g. [\"cos(t)\", \"sin(t)\", \"t/4\"]. For a parametric space curve with wall shadows use `curve3d`. Returns data {frames, objects, camera:{azimuth, elevation, distance, scale}, start, end}. Ids <id>_<k> in draw order (far first); group <id> (or <id>_f<j> per snapshot).", World3dArgs, r#"{"points":[{"at":[1,2,1],"label":"P"}],"planes":[{"normal":[0,0,1],"point":[0,0,0.5]}],"camera":{"azimuth":35,"elevation":25}}"#, world3d)]
}

// ---------------------------------------------------------------- building the scene

pub fn col(pal: &crate::types::Palette, c: &Option<String>, dflt: &str) -> Result<Rgb> {
    let hexs = Color(c.clone().unwrap_or_else(|| dflt.to_string())).resolve(pal)?;
    parse_rgb(&hexs).ok_or_else(|| ToolError(format!("bad colour `{hexs}`")))
}

pub fn range(a: &Option<Vec<f64>>, name: &str) -> Result<[f64; 3]> {
    match a {
        None => Ok([-3.0, 3.0, 1.0]),
        Some(v) if (v.len() == 2 || v.len() == 3) && v.iter().all(|x| x.is_finite()) && v[1] > v[0] => Ok([v[0], v[1], v.get(2).copied().unwrap_or(1.0)]),
        Some(_) => Err(ToolError(format!("{name} must be [min, max] or [min, max, step] with max > min"))),
    }
    .and_then(|r| if r[2] > 0.0 && (r[1] - r[0]) / r[2] <= 40.0 { Ok(r) } else { Err(ToolError(format!("{name}: step must be > 0 and give at most 40 ticks"))) })
}

fn finite3(p: [f64; 3], what: &str) -> Result<Vec3> {
    if p.iter().all(|v| v.is_finite()) {
        Ok(Vec3::from_arr(p))
    } else {
        Err(ToolError(format!("{what}: coordinates must be finite")))
    }
}

/// Ticks at multiples of `step` inside [lo, hi].
fn ticks(r: [f64; 3]) -> Vec<f64> {
    let mut out = vec![];
    let mut k = (r[0] / r[2]).ceil();
    while k * r[2] <= r[1] + 1e-9 {
        out.push((k * r[2] * 1e6).round() / 1e6);
        k += 1.0;
    }
    out
}

const LABEL_COL: Rgb = [0xcf, 0xd8, 0xea];
const AXIS_COLS: [Rgb; 3] = [[0xff, 0x7a, 0x7a], [0x6f, 0xe0, 0x8f], [0x72, 0xb0, 0xff]];

/// Add 3D axes (lines through the origin clamped into the ranges, ticks, tick numbers, name labels).
pub fn add_axes(sc: &mut Scene3d, r: [[f64; 3]; 3], names: &[String]) {
    add_axes_at(sc, r, names, Vec3::new(0f64.clamp(r[0][0], r[0][1]), 0f64.clamp(r[1][0], r[1][1]), 0f64.clamp(r[2][0], r[2][1])));
}

/// `add_axes` with the three axes meeting at `o` (inside the ranges), e.g. a corner of the floor.
pub fn add_axes_at(sc: &mut Scene3d, r: [[f64; 3]; 3], names: &[String], o: Vec3) {
    let dirs = [Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, 0.0, 1.0)];
    let span = (0..3).map(|i| r[i][1] - r[i][0]).fold(0.0, f64::max);
    for i in 0..3 {
        let (d, c) = (dirs[i], AXIS_COLS[i]);
        let at = |t: f64| Vec3::new(o.x, o.y, o.z) + d * (t - [o.x, o.y, o.z][i]);
        // split at the ticks so the axis sorts correctly against planes and solids
        let mut cuts = vec![r[i][0]];
        cuts.extend(ticks(r[i]).into_iter().filter(|t| *t > r[i][0] + 1e-9 && *t < r[i][1] - 1e-9));
        cuts.push(r[i][1]);
        for w in cuts.windows(2) {
            let mut l = Polyline::new(vec![at(w[0]), at(w[1])], c, 2.5);
            l.arrow = (w[1] - r[i][1]).abs() < 1e-9;
            sc.add_polyline(l);
        }
        // tick marks and numbers, pushed away from the other axes
        let side = dirs[(i + 1) % 3];
        for t in ticks(r[i]) {
            if t.abs() < 1e-9 {
                continue;
            }
            let tick = span * 0.02;
            sc.add_polyline(Polyline::new(vec![at(t), at(t) + side * tick], c, 2.0));
            let mut lb = Label::new(at(t) - side * (span * 0.05) + Vec3::Z * (if i == 2 { 0.0 } else { -span * 0.03 }), &fmt_tick(t), LABEL_COL);
            lb.size = 18.0;
            if i == 2 {
                lb.align = "right";
                lb.dx = -4.0;
            }
            sc.add_label(lb);
        }
        let nm = names.get(i).cloned().unwrap_or_else(|| ["x", "y", "z"][i].to_string());
        let mut lb = Label::new(at(r[i][1]) + d * (span * 0.11), &nm, c);
        lb.size = 28.0;
        sc.add_label(lb);
    }
}

fn fmt_tick(t: f64) -> String {
    if (t - t.round()).abs() < 1e-9 {
        format!("{}", t.round() as i64)
    } else {
        format!("{}", (t * 100.0).round() / 100.0)
    }
}

/// Add a lit floor at `z` over the x and y ranges with a grid at the tick positions.
pub fn add_floor(sc: &mut Scene3d, r: [[f64; 3]; 3], z: f64) {
    let c = |x: f64, y: f64| Vec3::new(x, y, z);
    let mut m = Mesh::new(vec![Face::new(vec![c(r[0][0], r[1][0]), c(r[0][1], r[1][0]), c(r[0][1], r[1][1]), c(r[0][0], r[1][1])])], [0x2e, 0x4c, 0x8c]);
    m.cull = Cull::None;
    m.opacity = 0.75;
    m.shadow = false;
    m.layer = 0;
    m.grid_color = [0x8f, 0xa8, 0xd8];
    for x in ticks(r[0]) {
        m.grid.push([c(x, r[1][0]), c(x, r[1][1])]);
    }
    for y in ticks(r[1]) {
        m.grid.push([c(r[0][0], y), c(r[0][1], y)]);
    }
    sc.add_mesh(m);
    sc.floor_z = Some(z);
}

// ---------------------------------------------------------------- emitting

/// Write `scene` into the document as IR objects seen through each camera of `cams` (one: a still; several: snapshots
/// of an orbit shown one after the other, first at `start`, the others from `t0 + j / fps`). Returns (group ids,
/// objects written, end time). The caller has ensured `base` is free (use `fresh_check`).
pub fn emit_frames(d: &mut Doc, base: &str, sc: &Scene3d, cams: &[Camera], start: f64, t0: f64, fps: f64) -> Result<(Vec<String>, usize, f64)> {
    let views: Vec<(&Scene3d, &Camera)> = cams.iter().map(|c| (sc, c)).collect();
    emit_views(d, base, &views, start, t0, fps)
}

/// Like `emit_frames` but every view has its own scene (a sweep that grows, a changing surface): one view = a still
/// group `base`; several = snapshot groups `base_f<j>`, the first at `start`, the others from `t0 + j / fps`.
pub fn emit_views(d: &mut Doc, base: &str, views: &[(&Scene3d, &Camera)], start: f64, t0: f64, fps: f64) -> Result<(Vec<String>, usize, f64)> {
    super::build::frame_for(d, None)?;
    let (mut groups, mut count) = (vec![], 0usize);
    let n = views.len();
    for (j, (sc, cam)) in views.iter().enumerate() {
        let items = sc.render(cam);
        let gid = if n == 1 { base.to_string() } else { format!("{base}_f{j}") };
        fresh_check(d, &gid)?;
        let prefix = gid.clone();
        let objs = to_ir(&items, &prefix, sc.look.flat);
        let ids: Vec<String> = objs.iter().map(|o| o["id"].as_str().unwrap_or("").to_string()).collect();
        for o in &objs {
            fresh_check(d, o["id"].as_str().unwrap_or(""))?;
        }
        count += objs.len();
        d.objects_mut().extend(objs);
        d.objects_mut().push(json!({"id": gid, "label": format!("3D view {j}"), "type": "group", "children": ids}));
        if n == 1 {
            reveal(d, &gid, start, 0.8, true);
        } else if j == 0 {
            reveal(d, &gid, start, 0.6, true);
        } else {
            reveal(d, &gid, t0 + (j as f64 - 1.0) / fps, 0.0, true);
        }
        if n > 1 && j + 1 < n {
            fade_out(d, &gid, t0 + j as f64 / fps, 0.0);
        }
        groups.push(gid);
    }
    let end = if n == 1 { start + 0.8 } else { t0 + (n as f64 - 1.0) / fps };
    Ok((groups, count, end))
}

/// Time (0..1 of the sweep) at which the smooth-eased tracker reaches `u` (inverse of `Ease::Smooth`).
fn smooth_inverse(u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    if u < 0.5 {
        (u / 4.0).cbrt()
    } else {
        1.0 - (2.0 * (1.0 - u)).cbrt() / 2.0
    }
}

/// A validated continuous orbit: the closed-form camera path plus the sweep's start time offset and duration.
#[derive(Debug, Clone)]
pub struct OrbitPlan {
    pub path: OrbitPath,
    pub duration: f64,
    pub delay: f64,
    /// How many draw orders the sweep is cut into (each is valid for a slice of the sweep).
    pub epochs: usize,
}

/// The continuous orbit of `orbit` from `cam0`, or None without an orbit. The camera is a function of time: a
/// tracker tweened 0 to 1 with the scene's smooth easing drives every vertex (see `geom3d::OrbitPath`).
pub fn orbit_plan(cam0: Camera, orbit: &Option<OrbitArgs>, base: &str) -> Result<Option<OrbitPlan>> {
    let Some(o) = orbit else { return Ok(None) };
    if !(0.5..=30.0).contains(&o.duration) || !o.azimuth_to.is_finite() {
        return Err("orbit: duration must be 0.5 to 30 seconds and azimuth_to a number".into());
    }
    if let Some(e) = o.elevation_to {
        if !e.is_finite() {
            return Err("orbit.elevation_to must be a number".into());
        }
    }
    let el1 = o.elevation_to.unwrap_or(cam0.elevation_deg).clamp(-89.0, 89.0);
    let sweep = (o.azimuth_to - cam0.azimuth_deg).abs().max((el1 - cam0.elevation_deg).abs());
    let epochs = ((sweep / 15.0).ceil() as usize).clamp(1, 24);
    Ok(Some(OrbitPlan { path: OrbitPath { cam0, az1: o.azimuth_to, el1, tracker: format!("{base}_orb") }, duration: o.duration, delay: o.delay.unwrap_or(0.8).max(0.0), epochs }))
}

/// Write `sc` seen through a continuously moving camera. Every vertex is an expression of the orbit tracker, which
/// is tweened from the sweep start `t0` over `plan.duration`: the picture at any time t is the scene seen by
/// `plan.path.at(ease((t - t0) / duration))`. The painter's order, culling and label offsets cannot move with
/// time, so the sweep is cut into `plan.epochs` slices; each slice is a group drawn in the order of its middle
/// camera and shown only during its part of the sweep. Returns (group ids, objects written, end time).
pub fn emit_orbit(d: &mut Doc, base: &str, sc: &Scene3d, plan: &OrbitPlan, start: f64, t0: f64) -> Result<(Vec<String>, usize, f64)> {
    super::build::frame_for(d, None)?;
    let tracker = plan.path.tracker.clone();
    if d.scene.pointer(&format!("/trackers/{tracker}")).is_some() {
        return Err(ToolError(format!("tracker `{tracker}` already exists: use another id")));
    }
    d.trackers_mut().insert(tracker.clone(), json!(0.0));
    let aid = super::physics::action_id(d, &format!("orbit_{base}"));
    d.timeline_mut().push(json!({"id": aid, "action": "tween", "tracker": tracker, "from": 0, "to": 1, "start": (t0 * 1000.0).round() / 1000.0, "duration": plan.duration, "ease": "smooth"}));
    let (mut groups, mut count) = (vec![], 0usize);
    let n = plan.epochs;
    for j in 0..n {
        let cam = plan.path.at((j as f64 + 0.5) / n as f64);
        let items = sc.render(&cam);
        let gid = format!("{base}_f{j}");
        fresh_check(d, &gid)?;
        let objs = to_ir_orbit(&items, &gid, sc.look.flat, &plan.path, &cam);
        let ids: Vec<String> = objs.iter().map(|o| o["id"].as_str().unwrap_or("").to_string()).collect();
        for o in &objs {
            fresh_check(d, o["id"].as_str().unwrap_or(""))?;
        }
        count += objs.len();
        d.objects_mut().extend(objs);
        d.objects_mut().push(json!({"id": gid, "label": format!("3D view {j}"), "type": "group", "children": ids}));
        let (from, to) = (t0 + plan.duration * smooth_inverse(j as f64 / n as f64), t0 + plan.duration * smooth_inverse((j as f64 + 1.0) / n as f64));
        if j == 0 {
            reveal(d, &gid, start, 0.6, true);
        } else {
            reveal(d, &gid, from, 0.0, true);
        }
        if j + 1 < n {
            fade_out(d, &gid, to, 0.0);
        }
        groups.push(gid);
    }
    Ok((groups, count, t0 + plan.duration))
}

/// How the camera of a 3D tool moves: the older closed-form orbit, or a keyframed / variable-driven rig.
#[derive(Debug, Clone)]
pub enum CamPlan {
    Orbit(OrbitPlan),
    Rig(RigPlan),
}

/// Pick the camera plan from `camera.keys` / `camera.drive` / `orbit`. `live`: the scene has expression positions
/// (so even a still camera is written as a rig). None: a still picture.
pub fn camera_plan(cam0: Camera, ca: &Option<CameraArgs>, orbit: &Option<OrbitArgs>, base: &str, live: bool, scene: &Value, start: f64) -> Result<Option<CamPlan>> {
    let (keys, drive) = ca.as_ref().map_or((None, None), |c| (c.keys.clone(), c.drive.clone()));
    let op = orbit_plan(cam0, orbit, base)?;
    if keys.is_some() || drive.is_some() || (live && op.is_some()) || live {
        let ob = match (&op, &keys) {
            (Some(p), None) => orbit.as_ref().map(|o| (o.azimuth_to, o.elevation_to, p.duration, start + p.delay)),
            _ => None,
        };
        if orbit.is_some() && keys.is_some() {
            return Err("give either camera.keys or orbit, not both".into());
        }
        return Ok(rig_plan(cam0, &keys, &drive, ob, base, live, scene)?.map(CamPlan::Rig));
    }
    Ok(op.map(CamPlan::Orbit))
}

/// Number of draw-order slices (views) of a plan, for the tool's report.
pub fn plan_views(p: &Option<CamPlan>) -> usize {
    match p {
        Some(CamPlan::Orbit(o)) => o.epochs,
        _ => 1,
    }
}

/// Write `sc` for `plan` (still, orbit or rig). `extra` adds objects on top of each slice (rig only).
#[allow(clippy::too_many_arguments)]
pub fn emit_cam(d: &mut Doc, base: &str, sc: &Scene3d, cam0: Camera, plan: &Option<CamPlan>, start: f64, cx: &LiveCtx, extra: Option<Extra>) -> Result<(Vec<String>, usize, f64)> {
    match plan {
        Some(CamPlan::Orbit(p)) => emit_orbit(d, base, sc, p, start, start + p.delay),
        Some(CamPlan::Rig(r)) => emit_rig(d, base, sc, r, start, cx, extra),
        None => emit_frames(d, base, sc, &[cam0], start, start, 10.0),
    }
}

/// The 2.5D backdrop: deep navy scene background plus a lit vignette rectangle under everything.
pub fn put_backdrop(d: &mut Doc, id: &str) -> Result<()> {
    fresh_check(d, id)?;
    super::build::frame_for(d, None)?;
    let at = d.objects_mut().iter().position(|o| o["id"] == "canvas").map_or(0, |i| i + 1);
    let (w, h) = (d.scene.pointer("/viewport/w").and_then(Value::as_f64).unwrap_or(1280.0), d.scene.pointer("/viewport/h").and_then(Value::as_f64).unwrap_or(720.0));
    d.scene["background"] = json!(NAVY);
    let fpt = |x: f64, y: f64| json!([format!("{x}"), format!("{}", -y)]);
    d.objects_mut().insert(
        at,
        json!({"id": id, "label": "3D backdrop", "type": "polygon", "on": "canvas", "closed": true, "color": NAVY, "width": 0, "fill": NAVY_LIT, "fill_opacity": 1.0,
            "points": [fpt(0.0, 0.0), fpt(w, 0.0), fpt(w, h), fpt(0.0, h)],
            "style": {"gradient": {"kind": "radial", "stops": [NAVY_LIT, NAVY]}}}),
    );
    reveal(d, id, 0.0, 0.0, true);
    Ok(())
}

/// Smooth 0..1.
pub fn ease(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

// ---------------------------------------------------------------- the tool

fn world3d(s: &mut Session, a: World3dArgs) -> Result<Outcome> {
    let base = a.id.clone().unwrap_or_else(|| "w3d".into());
    let flat = match a.style.as_deref().map(str::to_lowercase).as_deref() {
        None | Some("2.5d") | Some("25d") => false,
        Some("flat") => true,
        Some(o) => return Err(ToolError(format!("unknown style `{o}` (`2.5d` (default) or `flat`)"))),
    };
    let r = [range(&a.x_range, "x_range")?, range(&a.y_range, "y_range")?, range(&a.z_range, "z_range")?];
    let pal = s.palette().clone();
    let (vw, vh) = (s.scene().pointer("/viewport/w").and_then(Value::as_f64).unwrap_or(1280.0), s.scene().pointer("/viewport/h").and_then(Value::as_f64).unwrap_or(720.0));
    let rect = a.rect.unwrap_or([0.0, 60.0, vw, vh - 60.0]);
    if !(rect.iter().all(|v| v.is_finite()) && rect[2] > 100.0 && rect[3] > 100.0) {
        return Err(ToolError("rect must be [x, y, w, h] with w and h above 100".into()));
    }
    let ca = a.camera.clone().unwrap_or_default();
    let centre = Vec3::new((r[0][0] + r[0][1]) / 2.0, (r[1][0] + r[1][1]) / 2.0, (r[2][0] + r[2][1]) / 2.0);
    let radius = Vec3::new(r[0][1] - r[0][0], r[1][1] - r[1][0], r[2][1] - r[2][0]).len() / 2.0;
    let fov = ca.fov.unwrap_or(35.0);
    if !(5.0..=120.0).contains(&fov) {
        return Err("camera.fov must be between 5 and 120 degrees".into());
    }
    let projection = match ca.projection.as_deref() {
        None | Some("perspective") => Projection::Perspective,
        Some("orthographic") => Projection::Orthographic,
        Some(o) => return Err(ToolError(format!("unknown projection `{o}` (perspective or orthographic)"))),
    };
    let distance = ca.distance.unwrap_or(radius / (fov.to_radians() / 2.0).sin());
    if !(distance.is_finite() && distance > 0.1) {
        return Err("camera.distance must be a number above 0.1".into());
    }
    let cam0 = Camera {
        target: match ca.target {
            Some(t) => finite3(t, "camera.target")?,
            None => centre,
        },
        distance,
        azimuth_deg: ca.azimuth.unwrap_or(35.0),
        elevation_deg: ca.elevation.unwrap_or(24.0).clamp(-89.0, 89.0),
        fov_deg: fov,
        projection,
        viewport: Viewport { cx: rect[0] + rect[2] / 2.0, cy: rect[1] + rect[3] / 2.0, w: rect[2], h: rect[3] },
    };
    let mut cam0 = cam0;
    if ca.distance.is_none() {
        let corners: Vec<Vec3> = (0..8).map(|k| Vec3::new(r[0][(k & 1) as usize], r[1][((k >> 1) & 1) as usize], r[2][((k >> 2) & 1) as usize])).collect();
        cam0.fit(&corners, 0.95);
    }
    let start = a.begin.unwrap_or_else(|| super::physics::default_start(s.doc(), None));
    if !(start.is_finite() && start >= 0.0) {
        return Err("begin must be a time >= 0".into());
    }
    let mut cx = LiveCtx::new(s.scene(), start);
    set_until(&mut cx, start, a.animate_for)?;
    let mut live_any = false;
    let mut sc = Scene3d::new(cam0.key_light(), flat);
    if a.floor.unwrap_or(!flat) {
        add_floor(&mut sc, r, r[2][0]);
    } else if !flat {
        sc.floor_z = Some(r[2][0]);
    }
    if a.axes.unwrap_or(true) {
        let names = a.axis_labels.clone().unwrap_or_default();
        add_axes(&mut sc, r, &names);
    }
    // planes first so the points and lines sort against them
    for (k, p) in a.planes.iter().flatten().enumerate() {
        let normal = finite3(p.normal.unwrap_or([0.0, 0.0, 1.0]), "plane.normal")?;
        if normal.len() < 1e-9 {
            return Err(ToolError(format!("planes[{k}].normal must not be the zero vector")));
        }
        let (pt, half) = (finite3(p.point.unwrap_or([0.0; 3]), "plane.point")?, p.size.unwrap_or(2.0));
        if !(half.is_finite() && half > 0.0) {
            return Err(ToolError(format!("planes[{k}].size must be above 0")));
        }
        let mut m = Mesh::new(vec![plane_quad(pt, normal.norm(), half)], col(&pal, &p.color, "#6aa7ff")?);
        m.cull = Cull::None;
        m.opacity = p.opacity.unwrap_or(0.35).clamp(0.0, 1.0);
        m.shadow = true;
        m.grid_color = [0xdd, 0xe8, 0xff];
        let g = p.grid.unwrap_or(4);
        if g > 0 {
            m.grid = plane_grid(pt, normal.norm(), half, g.min(20));
        }
        sc.add_mesh(m);
        if let Some(t) = &p.label {
            let (u, _) = plane_basis(normal);
            let mut lb = Label::new(pt + u * half, t, LABEL_COL);
            lb.dx = 6.0;
            lb.align = "left";
            sc.add_label(lb);
        }
    }
    for (what, list, arrow) in [("lines", &a.lines, false), ("arrows", &a.arrows, true)] {
        for (k, l) in list.iter().flatten().enumerate() {
            let mut lp = |q: &[Pos; 3], sc: &mut Scene3d| -> Result<Vec3> {
                let p = live_pos(q, &format!("{what}[{k}]"), &cx)?;
                if let Some(e) = p.expr {
                    live_any = true;
                    sc.set_live(p.at, e);
                }
                Ok(p.at)
            };
            let pts: Vec<Vec3> = match (&l.points, &l.from, &l.to) {
                (Some(p), None, None) if p.len() >= 2 => p.iter().map(|q| lp(q, &mut sc)).collect::<Result<_>>()?,
                (None, Some(f), Some(t)) => vec![lp(f, &mut sc)?, lp(t, &mut sc)?],
                _ => return Err(ToolError(format!("{what}[{k}] needs `from` and `to`, or `points` (2 or more)"))),
            };
            let end = *pts.last().unwrap_or(&Vec3::ZERO);
            let mut pl = Polyline::new(pts, col(&pal, &l.color, if arrow { "#ffd166" } else { "#e8eaed" })?, l.width.unwrap_or(3.0));
            pl.arrow = arrow;
            let c = pl.color;
            sc.add_polyline(pl);
            if let Some(t) = &l.label {
                let mut lb = Label::new(end, t, c);
                lb.dx = 10.0;
                lb.dy = -12.0;
                lb.align = "left";
                sc.add_label(lb);
            }
        }
    }
    for (k, p) in a.points.iter().flatten().enumerate() {
        let lpz = live_pos(&p.at, &format!("points[{k}].at"), &cx)?;
        let pos = lpz.at;
        if let Some(e) = lpz.expr {
            live_any = true;
            sc.set_live(pos, e);
        }
        let c = col(&pal, &p.color, "#ffd166")?;
        sc.add_dot(Dot { pos, radius: p.radius.unwrap_or(0.1).max(0.005), color: c, shadow: true, bias: -0.01 });
        if let Some(t) = &p.label {
            let mut lb = Label::new(pos, t, [0xff, 0xff, 0xff]);
            lb.dx = 12.0;
            lb.dy = -14.0;
            lb.align = "left";
            lb.bias = -0.02;
            sc.add_label(lb);
        }
    }

    // camera path
    let plan = camera_plan(cam0, &a.camera, &a.orbit, &base, live_any, s.scene(), start)?;
    let nframes = plan_views(&plan);
    let (groups, count, end) = s.edit(|d| {
        fresh_check(d, &base)?;
        if !flat {
            put_backdrop(d, &format!("{base}_bg"))?;
        }
        emit_cam(d, &base, &sc, cam0, &plan, start, &cx, None)
    })?;
    let mut out = Outcome::new(format!("3D world `{base}`: {count} objects in {nframes} view(s)"));
    out.created = groups.iter().cloned().chain((!flat).then(|| format!("{base}_bg"))).collect();
    out.data = json!({
        "frames": nframes, "objects": count, "groups": groups,
        "camera": {"azimuth": cam0.azimuth_deg, "elevation": cam0.elevation_deg, "distance": cam0.distance, "scale": (cam0.scale() * 100.0).round() / 100.0},
        "continuous": plan.is_some(), "live": live_any, "start": start, "end": (end * 1000.0).round() / 1000.0,
    });
    Ok(out)
}

// ---------------------------------------------------------------- shared tool helpers (surface3d, revolve3d)

/// `style` argument to the flat flag.
pub fn style_flat(style: &Option<String>) -> Result<bool> {
    match style.as_deref().map(str::to_lowercase).as_deref() {
        None | Some("2.5d") | Some("25d") => Ok(false),
        Some("flat") => Ok(true),
        Some(o) => Err(ToolError(format!("unknown style `{o}` (`2.5d` (default) or `flat`)"))),
    }
}

/// The canvas rectangle [x, y, w, h] (default: the frame below a 60 px title strip).
pub fn rect_of(s: &Session, rect: Option<[f64; 4]>) -> Result<[f64; 4]> {
    let (vw, vh) = (s.scene().pointer("/viewport/w").and_then(Value::as_f64).unwrap_or(1280.0), s.scene().pointer("/viewport/h").and_then(Value::as_f64).unwrap_or(720.0));
    let rect = rect.unwrap_or([0.0, 60.0, vw, vh - 60.0]);
    if rect.iter().all(|v| v.is_finite()) && rect[2] > 100.0 && rect[3] > 100.0 {
        Ok(rect)
    } else {
        Err(ToolError("rect must be [x, y, w, h] with w and h above 100".into()))
    }
}

/// A camera from `CameraArgs` looking at `centre`; unless a distance is given it is chosen so a sphere of radius `rad` fits.
pub fn camera_from(ca: &Option<CameraArgs>, rect: [f64; 4], centre: Vec3, rad: f64, az: f64, el: f64) -> Result<Camera> {
    if ca.as_ref().is_some_and(|c| c.keys.is_some() || c.drive.is_some()) {
        return Err("camera.keys / camera.drive are supported by world3d, solid3d, surface3d and curve3d; this tool takes a static camera (and `orbit`)".into());
    }
    camera_from_any(ca, rect, centre, rad, az, el)
}

/// `camera_from` for tools that also accept `camera.keys` and `camera.drive` (they start from the static camera).
pub fn camera_from_any(ca: &Option<CameraArgs>, rect: [f64; 4], centre: Vec3, rad: f64, az: f64, el: f64) -> Result<Camera> {
    let ca = ca.clone().unwrap_or_default();
    let fov = ca.fov.unwrap_or(35.0);
    if !(5.0..=120.0).contains(&fov) {
        return Err("camera.fov must be between 5 and 120 degrees".into());
    }
    let projection = match ca.projection.as_deref() {
        None | Some("perspective") => Projection::Perspective,
        Some("orthographic") => Projection::Orthographic,
        Some(o) => return Err(ToolError(format!("unknown projection `{o}` (perspective or orthographic)"))),
    };
    let cam = Camera {
        target: match ca.target {
            Some(t) if t.iter().all(|v| v.is_finite()) => Vec3::from_arr(t),
            Some(_) => return Err("camera.target must be finite".into()),
            None => centre,
        },
        distance: ca.distance.unwrap_or(rad / (fov.to_radians() / 2.0).sin()),
        azimuth_deg: ca.azimuth.unwrap_or(az),
        elevation_deg: ca.elevation.unwrap_or(el).clamp(-89.0, 89.0),
        fov_deg: fov,
        projection,
        viewport: Viewport { cx: rect[0] + rect[2] / 2.0, cy: rect[1] + rect[3] / 2.0, w: rect[2], h: rect[3] },
    };
    if cam.distance.is_finite() && cam.distance > 0.1 {
        Ok(cam)
    } else {
        Err("camera.distance must be a number above 0.1".into())
    }
}

/// The cameras of an orbit (or just `cam0`), the snapshot rate and the hold before the sweep.
pub fn orbit_cams(cam0: Camera, orbit: &Option<OrbitArgs>) -> Result<(Vec<Camera>, f64, f64)> {
    match orbit {
        None => Ok((vec![cam0], 10.0, 0.0)),
        Some(o) => {
            if !(0.5..=30.0).contains(&o.duration) || !o.azimuth_to.is_finite() {
                return Err("orbit: duration must be 0.5 to 30 seconds and azimuth_to a number".into());
            }
            let fps = o.fps.unwrap_or(10.0);
            if !(2.0..=24.0).contains(&fps) {
                return Err("orbit.fps must be between 2 and 24".into());
            }
            let n = (o.duration * fps).round() as usize + 1;
            if n > 90 {
                return Err(ToolError(format!("the orbit needs {n} snapshots, more than 90: shorten `duration` or lower `fps`")));
            }
            let el1 = o.elevation_to.unwrap_or(cam0.elevation_deg).clamp(-89.0, 89.0);
            let cams = (0..n)
                .map(|j| {
                    let t = ease(j as f64 / (n - 1) as f64);
                    Camera { azimuth_deg: cam0.azimuth_deg + (o.azimuth_to - cam0.azimuth_deg) * t, elevation_deg: cam0.elevation_deg + (el1 - cam0.elevation_deg) * t, ..cam0 }
                })
                .collect();
            Ok((cams, fps, o.delay.unwrap_or(0.8).max(0.0)))
        }
    }
}

/// A "nice" tick step for a span.
pub fn nice_step(span: f64) -> f64 {
    if span <= 14.0 {
        1.0
    } else if span <= 28.0 {
        2.0
    } else {
        5.0
    }
}

/// A 1-2-5 tick step giving roughly 4 to 8 ticks over `span` (works for fractional spans).
pub fn nice_step_f(span: f64) -> f64 {
    let raw = (span / 6.0).max(1e-12);
    let p = 10f64.powf(raw.log10().floor());
    let m = raw / p;
    p * if m < 1.5 {
        1.0
    } else if m < 3.5 {
        2.0
    } else if m < 7.5 {
        5.0
    } else {
        10.0
    }
}

/// Pull the camera back until `pts` and the label block (`below` px under the projection of `label_at`) fit inside `rect`.
pub fn fit_labelled(cam: &mut Camera, pts: &[Vec3], label_at: Vec3, below: f64, rect: [f64; 4]) {
    cam.fit(pts, 0.9);
    for _ in 0..600 {
        let ok = pts.iter().all(|p| {
            let q = cam.project(*p);
            q.depth > NEAR && q.x >= rect[0] + 10.0 && q.x <= rect[0] + rect[2] - 10.0 && q.y >= rect[1] + 8.0 && q.y <= rect[1] + rect[3] - 8.0
        });
        let lab = cam.project(label_at);
        if ok && lab.y + below <= rect[1] + rect[3] - 6.0 {
            return;
        }
        cam.distance *= 1.01;
    }
}
