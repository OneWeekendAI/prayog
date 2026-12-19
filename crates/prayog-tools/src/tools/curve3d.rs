//! `curve3d` (toolset graph): a parametric space curve x(s, t), y(s, t), z(s, t) in the 3D world of `geom3d`, optionally
//! drawn on over time, with dimmer shadows of the curve (and of moving points) on axis-aligned wall planes: the e^(i theta)
//! helix casts cos on one wall and sin on the other. The camera takes `keys` / `drive` / `orbit` like world3d.
//! The curve is one parametric object per draw-order slice whose x and y are the projection written as an expression, so
//! the picture is a pure function of (scene, t).
use super::camrig::{live_pos, set_until, to_src, LiveCtx, Pos};
use super::world3d::{add_axes, add_floor, camera_from_any, camera_plan, col, emit_cam, plan_views, put_backdrop, range, rect_of, style_flat, CameraArgs, OrbitArgs};
use crate::geom3d::*;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::session::Session;
use crate::tool;
use serde_json::{json, Value};

#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Curve3dArgs {
    /// Wanted id (default `curve`). Slice groups `<id>` (or `<id>_f<j>`), the curve `<group>_curve`, shadows `<group>_shadow<k>`.
    pub id: Option<String>,
    /// "2.5d" (default) or "flat".
    pub style: Option<String>,
    /// Canvas region [x, y, w, h] (default: the frame below a 60 px title strip).
    pub rect: Option<[f64; 4]>,
    /// x(s, t): expression of the curve parameter `s`, the time `t` (seconds) and scene variables, e.g. "cos(s - t)".
    pub x: String,
    pub y: String,
    pub z: String,
    /// [a, b] of the parameter s (default [0, 1]).
    pub s_range: Option<[f64; 2]>,
    /// Axis ranges [min, max] or [min, max, step]; default [-3, 3, 1] each.
    pub x_range: Option<Vec<f64>>,
    pub y_range: Option<Vec<f64>>,
    pub z_range: Option<Vec<f64>>,
    pub axes: Option<bool>,
    pub axis_labels: Option<Vec<String>>,
    /// Lit floor grid at z_min (default true in 2.5d).
    pub floor: Option<bool>,
    /// Curve colour (default "#ffd166") and stroke width in px (default 4).
    pub color: Option<String>,
    pub width: Option<f64>,
    /// Draw the curve on along s: starts `delay` seconds after the world appears and takes `duration` seconds.
    pub draw_on: Option<DrawOn>,
    /// Shadows of the curve and of `points` projected onto wall planes.
    pub shadows: Option<Vec<ShadowIn>>,
    /// Points (coordinates may be expressions of `t` and scene variables); with `shadow` they drop a line to each wall.
    pub points: Option<Vec<CurvePoint>>,
    pub camera: Option<CameraArgs>,
    pub orbit: Option<OrbitArgs>,
    /// Scene time the world appears (default: end of the timeline so far).
    pub begin: Option<f64>,
    /// Seconds after `begin` that the time variable `t` runs for (default 8; it holds its last value afterwards).
    pub animate_for: Option<f64>,
}

#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DrawOn {
    /// Seconds the curve takes to draw (0.2 to 120).
    pub duration: f64,
    /// Seconds after the world appears (default 0.8).
    pub delay: Option<f64>,
}

#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ShadowIn {
    /// The wall is the plane axis = at: "x", "y" or "z" (z with `at` = z_min is the floor).
    pub axis: String,
    /// Position of the wall on that axis (default: the near end of the axis range, x_min / y_min / z_min).
    pub at: Option<f64>,
    /// Shadow colour (default: the curve colour, dimmed).
    pub color: Option<String>,
    /// Draw the translucent wall quad (default true).
    pub wall: Option<bool>,
}

#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CurvePoint {
    pub at: [Pos; 3],
    pub color: Option<String>,
    pub radius: Option<f64>,
    pub label: Option<String>,
    /// Also project the point onto every wall of `shadows` (a dot and a faint line to it). Default true.
    pub shadow: Option<bool>,
}

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("curve3d", "graph", 2, "A parametric space curve x(s, t), y(s, t), z(s, t) for s in `s_range` in the 3D world (same camera, backdrop, key light and `style` as world3d; `x`, `y`, `z` are expressions of s, of the time `t` in seconds and of scene variables, so the curve can move). `draw_on` {duration, delay} reveals the curve along s. `shadows` [{axis: x|y|z, at, color, wall}] project the curve onto wall planes as dimmer lines: the helix (cos s, sin s, s) casts cos on the y-wall and sin on the x-wall. `points` [{at: [x, y, z] (numbers or expressions of t), color, radius, label, shadow}] add moving dots whose shadows fall on the same walls. Camera: `camera` {azimuth, elevation, distance, fov, projection, target} plus `camera.keys` (keyframes {t, azimuth, elevation, distance, target, fov, ease: smooth|linear|in|out}, angles turn the short way) and `camera.drive` (expressions of scene variables), or `orbit`. Axes with ticks (`x_range` etc.), floor grid. The curve is drawn on top of the axes and walls. Returns data {curve, shadows, frames, objects, camera, start, end}.", Curve3dArgs, r#"{"x":"cos(s)","y":"sin(s)","z":"s/2","s_range":[0,12.566],"z_range":[0,7,1],"draw_on":{"duration":3},"shadows":[{"axis":"y","at":3},{"axis":"x","at":-3}],"camera":{"keys":[{"t":0,"azimuth":30},{"t":6,"azimuth":120}]}}"#, curve3d)]
}

/// The shadow of the world point `p` on the wall plane `axis` = `at` (axis 0, 1 or 2 for x, y, z): that coordinate is replaced.
pub fn wall_point(p: Vec3, axis: usize, at: f64) -> Vec3 {
    match axis {
        0 => Vec3::new(at, p.y, p.z),
        1 => Vec3::new(p.x, at, p.z),
        _ => Vec3::new(p.x, p.y, at),
    }
}

const AXIS: [&str; 3] = ["x", "y", "z"];

fn dim(c: Rgb) -> Rgb {
    [(c[0] as f64 * 0.55) as u8, (c[1] as f64 * 0.55) as u8, (c[2] as f64 * 0.55) as u8]
}

fn num(v: f64) -> String {
    if v < 0.0 {
        format!("({v})")
    } else {
        format!("{v}")
    }
}

fn curve3d(s: &mut Session, a: Curve3dArgs) -> Result<Outcome> {
    let base = a.id.clone().unwrap_or_else(|| "curve".into());
    let flat = style_flat(&a.style)?;
    let r = [range(&a.x_range, "x_range")?, range(&a.y_range, "y_range")?, range(&a.z_range, "z_range")?];
    let rect = rect_of(s, a.rect)?;
    let pal = s.palette().clone();
    let sr = a.s_range.unwrap_or([0.0, 1.0]);
    if !(sr.iter().all(|v| v.is_finite()) && sr[1] > sr[0]) {
        return Err("s_range must be [a, b] with b > a".into());
    }
    let start = a.begin.unwrap_or_else(|| super::physics::default_start(s.doc(), None));
    if !(start.is_finite() && start >= 0.0) {
        return Err("begin must be a time >= 0".into());
    }
    let mut cx = LiveCtx::new(s.scene(), start);
    set_until(&mut cx, start, a.animate_for)?;
    let ex = cx.parse(&a.x, &["s"], "x")?;
    let ey = cx.parse(&a.y, &["s"], "y")?;
    let ez = cx.parse(&a.z, &["s"], "z")?;
    let curve_src: [String; 3] = [to_src(&ex.simplify()), to_src(&ey.simplify()), to_src(&ez.simplify())];
    let ccol = col(&pal, &a.color, "#ffd166")?;
    let width = a.width.unwrap_or(4.0);
    if !(width.is_finite() && width > 0.0 && width <= 30.0) {
        return Err("width must be between 0 and 30 px".into());
    }
    if let Some(d) = &a.draw_on {
        if !(0.2..=120.0).contains(&d.duration) || d.delay.is_some_and(|x| !(x.is_finite() && x >= 0.0)) {
            return Err("draw_on.duration must be 0.2 to 120 seconds and delay >= 0".into());
        }
    }

    // camera
    let centre = Vec3::new((r[0][0] + r[0][1]) / 2.0, (r[1][0] + r[1][1]) / 2.0, (r[2][0] + r[2][1]) / 2.0);
    let radius = Vec3::new(r[0][1] - r[0][0], r[1][1] - r[1][0], r[2][1] - r[2][0]).len() / 2.0;
    let mut cam0 = camera_from_any(&a.camera, rect, centre, radius, 35.0, 24.0)?;
    if a.camera.as_ref().and_then(|c| c.distance).is_none() {
        let corners: Vec<Vec3> = (0..8).map(|k| Vec3::new(r[0][(k & 1) as usize], r[1][((k >> 1) & 1) as usize], r[2][((k >> 2) & 1) as usize])).collect();
        cam0.fit(&corners, 0.9);
    }

    // the static world: floor, axes, walls
    let mut sc = Scene3d::new(cam0.key_light(), flat);
    if a.floor.unwrap_or(!flat) {
        add_floor(&mut sc, r, r[2][0]);
    }
    if a.axes.unwrap_or(true) {
        add_axes(&mut sc, r, &a.axis_labels.clone().unwrap_or_default());
    }
    let mut walls: Vec<(usize, f64, Rgb)> = vec![];
    for (k, w) in a.shadows.iter().flatten().enumerate() {
        let axis = match w.axis.to_lowercase().as_str() {
            "x" => 0,
            "y" => 1,
            "z" => 2,
            o => return Err(ToolError(format!("shadows[{k}].axis `{o}` is not x, y or z"))),
        };
        let at = w.at.unwrap_or(r[axis][0]);
        if !at.is_finite() {
            return Err(ToolError(format!("shadows[{k}].at must be a number")));
        }
        let c = match &w.color {
            Some(_) => col(&pal, &w.color, "#ffd166")?,
            None => dim(ccol),
        };
        if w.wall.unwrap_or(true) {
            let o = [axis, (axis + 1) % 3, (axis + 2) % 3];
            let (u, v) = (o[1], o[2]);
            let pt = |a_: f64, b_: f64| {
                let mut p = [0.0; 3];
                p[axis] = at;
                p[u] = a_;
                p[v] = b_;
                Vec3::from_arr(p)
            };
            let mut m = Mesh::new(vec![Face::new(vec![pt(r[u][0], r[v][0]), pt(r[u][1], r[v][0]), pt(r[u][1], r[v][1]), pt(r[u][0], r[v][1])])], [0x6a, 0xa7, 0xff]);
            m.cull = Cull::None;
            m.opacity = 0.16;
            m.shadow = false;
            m.layer = 0;
            m.grid_color = [0xcf, 0xd8, 0xea];
            for t in tick_list(r[u]) {
                m.grid.push([pt(t, r[v][0]), pt(t, r[v][1])]);
            }
            for t in tick_list(r[v]) {
                m.grid.push([pt(r[u][0], t), pt(r[u][1], t)]);
            }
            sc.add_mesh(m);
        }
        walls.push((axis, at, c));
    }

    // moving points and their wall shadows
    for (k, p) in a.points.iter().flatten().enumerate() {
        let lp = live_pos(&p.at, &format!("points[{k}].at"), &cx)?;
        let pc = col(&pal, &p.color, "#ffffff")?;
        let radius = p.radius.unwrap_or(0.09).max(0.005);
        let put = |sc: &mut Scene3d, at: Vec3, e: [String; 3]| {
            sc.set_live(at, e);
        };
        let srcs = lp.expr.clone().unwrap_or([num(lp.at.x), num(lp.at.y), num(lp.at.z)]);
        put(&mut sc, lp.at, srcs.clone());
        sc.add_dot(Dot { pos: lp.at, radius, color: pc, shadow: false, bias: -0.02 });
        if let Some(t) = &p.label {
            let mut lb = Label::new(lp.at, t, [0xff, 0xff, 0xff]);
            lb.dx = 12.0;
            lb.dy = -14.0;
            lb.align = "left";
            lb.bias = -0.03;
            put(&mut sc, lp.at, srcs.clone());
            sc.add_label(lb);
        }
        if p.shadow.unwrap_or(true) {
            for (axis, at, wc) in &walls {
                let w = wall_point(lp.at, *axis, *at);
                let mut es = srcs.clone();
                es[*axis] = num(*at);
                put(&mut sc, w, es.clone());
                sc.add_dot(Dot { pos: w, radius: radius * 0.8, color: *wc, shadow: false, bias: -0.01 });
                let mut l = Polyline::new(vec![lp.at, w], dim(*wc), 1.2);
                l.opacity = 0.5;
                l.layer = 1;
                put(&mut sc, lp.at, srcs.clone());
                sc.add_polyline(l);
            }
        }
    }

    // draw-on tracker
    let draw = a.draw_on.as_ref().map(|d| (format!("{base}_draw"), d.duration, d.delay.unwrap_or(0.8)));
    let s_hi = match &draw {
        Some((tr, _, _)) => json!(format!("{}+{}*{tr}", num(sr[0]), num(sr[1] - sr[0]))),
        None => json!(sr[1]),
    };
    let plan = camera_plan(cam0, &a.camera, &a.orbit, &base, true, s.scene(), start)?;
    let nframes = plan_views(&plan);
    let chex = hex(ccol);
    let walls2 = walls.clone();
    let extra = move |rig: &RigPath, _cam: &Camera, gid: &str| -> Vec<Value> {
        let mut out = vec![];
        let mut one = |id: String, src: &[String; 3], color: Rgb, w: f64| {
            let (x, y, _) = rig.project_strs(src);
            out.push(json!({"id": id, "type": "parametric", "on": "canvas", "x": x, "y": format!("-({y})"), "s_range": [sr[0], s_hi.clone()], "color": hex(color), "width": w}));
        };
        for (k, (axis, at, wc)) in walls2.iter().enumerate() {
            let mut e = curve_src.clone();
            e[*axis] = num(*at);
            one(format!("{gid}_shadow{k}"), &e, *wc, (width * 0.6).max(1.5));
        }
        one(format!("{gid}_curve"), &curve_src, ccol, width);
        out
    };
    let (groups, count, end) = s.edit(|d| {
        super::physics::fresh_check(d, &base)?;
        if !flat {
            put_backdrop(d, &format!("{base}_bg"))?;
        }
        if let Some((tr, dur, delay)) = &draw {
            if d.scene.pointer(&format!("/trackers/{tr}")).is_some() {
                return Err(ToolError(format!("tracker `{tr}` already exists: use another id")));
            }
            d.trackers_mut().insert(tr.clone(), json!(0.0));
            let aid = super::physics::action_id(d, &format!("draw_{base}"));
            d.timeline_mut().push(json!({"id": aid, "action": "tween", "tracker": tr, "from": 0, "to": 1, "start": start + delay, "duration": dur, "ease": "linear"}));
        }
        emit_cam(d, &base, &sc, cam0, &plan, start, &cx, Some(&extra))
    })?;
    let mut out = Outcome::new(format!("curve `{base}`: {count} objects in {nframes} view(s), {} shadow wall(s)", walls.len()));
    out.created = groups.iter().cloned().chain((!flat).then(|| format!("{base}_bg"))).collect();
    out.data = json!({
        "curve": {"x": a.x, "y": a.y, "z": a.z, "s_range": sr, "color": chex}, "shadows": walls.iter().map(|(ax, at, _)| json!({"axis": AXIS[*ax], "at": at})).collect::<Vec<_>>(),
        "frames": groups.len(), "objects": count, "groups": groups,
        "camera": {"azimuth": cam0.azimuth_deg, "elevation": cam0.elevation_deg, "distance": cam0.distance},
        "start": start, "end": (end * 1000.0).round() / 1000.0,
    });
    Ok(out)
}

fn tick_list(r: [f64; 3]) -> Vec<f64> {
    let mut out = vec![];
    let mut k = (r[0] / r[2]).ceil();
    while k * r[2] <= r[1] + 1e-9 {
        out.push((k * r[2] * 1e6).round() / 1e6);
        k += 1.0;
    }
    out
}
