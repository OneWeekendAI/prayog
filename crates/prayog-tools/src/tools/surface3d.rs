//! `surface3d` (toolset graph): z = f(x, y) from an expression as a lit, height-coloured mesh in the 3D world of
//! `geom3d` (same camera, navy backdrop, key light and `style` as world3d and solid3d). Optional wireframe, contour lines,
//! axes with labels, and at a point the two partial-derivative slice curves, their tangent lines and the tangent plane.
use super::camrig::{set_until, to_src, LiveCtx};
use super::world3d::{add_axes_at, add_floor, camera_plan, emit_cam, fit_labelled, nice_step_f, plan_views, put_backdrop, camera_from_any, rect_of, style_flat, CameraArgs, OrbitArgs};
use super::physics::reveal;
use crate::geom3d::*;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::session::Session;
use crate::surfaces::*;
use crate::tool;
use serde_json::{json, Value};

#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Surface3dArgs {
    /// Wanted id (default `surf`); objects `<id>_<k>`, group `<id>` (`<id>_f<j>` per orbit snapshot).
    pub id: Option<String>,
    /// "2.5d" (default: navy backdrop, key light, shading) or "flat".
    pub style: Option<String>,
    /// Canvas region [x, y, w, h] (default: the frame below a 60 px title strip).
    pub rect: Option<[f64; 4]>,
    /// z as an expression of x and y, e.g. "sin(x)*cos(y)" or "x^2 - y^2" (functions as in `cas`; `pi`, `e` known). It may also use `t` (seconds) and scene variables: the surface is then evaluated for every frame, e.g. a ripple tank "sin(3*sqrt((x-1)^2+y^2) - 4*t)". An animated surface keeps its colours and shading from the sampled time span (see `color_span`); `contours`, `point` and `colorbar` are not available with it.
    pub expr: String,
    /// Animated surfaces: seconds from the start sampled to colour the surface by its height envelope (max - min over time; default `animate_for`).
    pub color_span: Option<f64>,
    /// Seconds after `begin` that the time variable `t` runs for (default 8; it holds its last value afterwards).
    pub animate_for: Option<f64>,
    /// [xmin, xmax] (default [-3, 3]).
    pub x_range: Option<[f64; 2]>,
    /// [ymin, ymax] (default [-3, 3]).
    pub y_range: Option<[f64; 2]>,
    /// Cells per axis (default 40, 4 to 120; faces = resolution squared).
    pub resolution: Option<usize>,
    /// Colour by height: viridis (default) | plasma | coolwarm (blue to warm).
    pub colormap: Option<String>,
    /// Draw the grid lines on the surface (default false).
    pub wireframe: Option<bool>,
    /// Number of contour lines (level curves) drawn on the surface (default 0, up to 30).
    pub contours: Option<usize>,
    /// Axes with ticks and labels (default true) and the floor grid under the surface (default true in 2.5d).
    pub axes: Option<bool>,
    pub floor: Option<bool>,
    /// A colour bar at the right edge (a gradient strip with the min, mid and max z of the height colouring; default true).
    pub colorbar: Option<bool>,
    /// Text labels: the formula and the z range (default true).
    pub labels: Option<bool>,
    /// A point [x, y] on the surface: a dot, and with `partials` the slice curves y = y0 and x = x0 and the tangent lines of f_x and f_y.
    pub point: Option<[f64; 2]>,
    pub partials: Option<bool>,
    /// Also draw the tangent plane at `point`.
    pub tangent_plane: Option<bool>,
    pub camera: Option<CameraArgs>,
    pub orbit: Option<OrbitArgs>,
    /// Scene time the surface appears (default: end of the timeline so far).
    pub begin: Option<f64>,
}

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("surface3d", "graph", 2, "Surface z = f(x, y) from an expression (`expr`, variables x and y) over `x_range` x `y_range` as a depth-sorted mesh of `resolution`^2 quads in the 3D world (same camera, backdrop, key light, `style`, `orbit` as world3d / solid3d): colour map by height (`colormap` viridis|plasma|coolwarm), smooth Lambert shading from vertex normals, optional `wireframe`, `contours` (n level curves), `axes` with ticks and labels and a floor grid. Faces with a non-finite sample (1/0, sqrt of a negative, ...) are dropped, not drawn. `point` [x0, y0] adds a dot at (x0, y0, f); with `partials` it also shows the slice curves y = y0 (red) and x = x0 (green) and the tangent lines of the partial derivatives f_x, f_y (exact, symbolic); `tangent_plane` adds the tangent plane. `expr` may use `t` (seconds) and scene variables: the surface is then re-evaluated every frame (a ripple tank), coloured by its height envelope over `color_span` seconds; `camera.keys` / `camera.drive` keyframe the camera as in world3d. Returns data {z_min, z_max, samples, faces, dropped_faces, point:{x,y,z,fx,fy}, contour_levels, frames, objects, camera, start, end}.", Surface3dArgs, r#"{"expr":"sin(x)*cos(y)","x_range":[-3,3],"y_range":[-3,3],"contours":6}"#, surface3d)]
}

const WHITE: Rgb = [0xf2, 0xf5, 0xff];
const GREY: Rgb = [0xcf, 0xd8, 0xea];
const RED: Rgb = [0xff, 0x7a, 0x7a];
const GREEN: Rgb = [0x6f, 0xe0, 0x8f];

fn range2(r: Option<[f64; 2]>, name: &str) -> Result<[f64; 2]> {
    let r = r.unwrap_or([-3.0, 3.0]);
    if r.iter().all(|v| v.is_finite()) && r[1] > r[0] && r[1] - r[0] < 1e4 {
        Ok(r)
    } else {
        Err(ToolError(format!("{name} must be [min, max] with max > min")))
    }
}

fn surface3d(s: &mut Session, a: Surface3dArgs) -> Result<Outcome> {
    let base = a.id.clone().unwrap_or_else(|| "surf".into());
    let flat = style_flat(&a.style)?;
    let full_rect = rect_of(s, a.rect)?;
    let colorbar = a.colorbar.unwrap_or(true) && !a.expr.is_empty() && !surface_is_live(&a.expr);
    // the colour bar takes a strip off the right; the 3D view is fitted into the rest
    let rect = if colorbar && full_rect[2] > 420.0 { [full_rect[0], full_rect[1], full_rect[2] - 120.0, full_rect[3]] } else { full_rect };
    let xr = range2(a.x_range, "x_range")?;
    let yr = range2(a.y_range, "y_range")?;
    let n = a.resolution.unwrap_or(40);
    if !(4..=120).contains(&n) {
        return Err("resolution must be between 4 and 120".into());
    }
    let ncont = a.contours.unwrap_or(0);
    if ncont > 30 {
        return Err("contours must be at most 30".into());
    }
    let cmap = a.colormap.clone().unwrap_or_else(|| "viridis".into());
    if colormap(&cmap, 0.0).is_none() {
        return Err(ToolError(format!("unknown colormap `{cmap}` ({})", COLORMAPS.join(", "))));
    }
    let start = a.begin.unwrap_or_else(|| super::physics::default_start(s.doc(), None));
    if !(start.is_finite() && start >= 0.0) {
        return Err("begin must be a time >= 0".into());
    }
    let mut cx = LiveCtx::new(s.scene(), start);
    set_until(&mut cx, start, a.animate_for)?;
    let e = cx.parse(&a.expr, &["x", "y"], "expr")?;
    let live = {
        let mut fv = vec![];
        e.free_vars(&mut fv);
        fv.iter().any(|v| v != "x" && v != "y")
    };
    if live && (a.contours.unwrap_or(0) > 0 || a.point.is_some()) {
        return Err("contours and point are not available for an animated surface (z uses t or a variable)".into());
    }
    let map = |t: f64| colormap(&cmap, t).unwrap_or(WHITE);
    let (g, zmin, zmax, env) = if live {
        let span = a.color_span.unwrap_or(cx.until - start);
        if !(span.is_finite() && span > 0.0 && span <= 600.0) {
            return Err("color_span must be between 0 and 600 seconds".into());
        }
        let samples = 17;
        let mut g0 = Grid { n, x: xr, y: yr, z: vec![] };
        let cells = (n + 1) * (n + 1);
        let (mut lo, mut hi) = (vec![f64::INFINITY; cells], vec![f64::NEG_INFINITY; cells]);
        for k in 0..samples {
            let tk = start + span * k as f64 / (samples - 1) as f64;
            let ck = if k == 0 { None } else { Some(cx.at_time(s.scene(), tk)) };
            let ck = ck.as_ref().unwrap_or(&cx);
            for j in 0..=n {
                for i in 0..=n {
                    let z = ck.eval(&e, &[("x", g0.xi(i)), ("y", g0.yj(j))]);
                    let z = if z.is_finite() { z } else { f64::NAN };
                    if k == 0 {
                        g0.z.push(z);
                    }
                    if z.is_finite() {
                        let c = j * (n + 1) + i;
                        lo[c] = lo[c].min(z);
                        hi[c] = hi[c].max(z);
                    }
                }
            }
        }
        let zmin = lo.iter().cloned().fold(f64::INFINITY, f64::min);
        let zmax = hi.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        if !(zmin.is_finite() && zmax.is_finite()) {
            return Err(ToolError(format!("`{}` has no finite value on the range", a.expr)));
        }
        let env: Vec<f64> = lo.iter().zip(&hi).map(|(l, h)| if l.is_finite() { h - l } else { 0.0 }).collect();
        (g0, zmin, zmax, Some(env))
    } else {
        let g = sample(&e, xr, yr, n);
        let (zmin, zmax) = g.z_range().ok_or_else(|| ToolError(format!("`{}` has no finite value on the range", a.expr)))?;
        (g, zmin, zmax, None)
    };
    let (mut faces, dropped) = surface_faces(&g, &map, (zmin, zmax));
    if let Some(env) = &env {
        // colour by how high the point swings over the span (nodal lines stay dark), not by the height now
        let emax = env.iter().cloned().fold(1e-12, f64::max);
        for f in &mut faces {
            let idx = |p: Vec3| -> usize {
                let i = (((p.x - xr[0]) / (xr[1] - xr[0])) * n as f64).round() as usize;
                let j = (((p.y - yr[0]) / (yr[1] - yr[0])) * n as f64).round() as usize;
                j.min(n) * (n + 1) + i.min(n)
            };
            let m = f.pts.iter().map(|p| env[idx(*p)]).sum::<f64>() / f.pts.len() as f64;
            f.color = Some(map((m / emax).clamp(0.0, 1.0)));
        }
    }
    if faces.is_empty() {
        return Err("no face has four finite corners".into());
    }

    // axes ranges: nice steps, z from just below the lowest sample to just above the highest
    let (sx, sy) = (xr[1] - xr[0], yr[1] - yr[0]);
    let zs = (zmax - zmin).max(1e-9);
    let stz = nice_step_f(zs.max(sx.max(sy) * 0.15) * 1.6);
    let r = [[xr[0], xr[1], nice_step_f(sx)], [yr[0], yr[1], nice_step_f(sy)], [(zmin / stz).floor() * stz, (zmax / stz).ceil() * stz, stz]];
    let (zlo, zhi) = (r[2][0], r[2][1]);
    let centre = Vec3::new((xr[0] + xr[1]) / 2.0, (yr[0] + yr[1]) / 2.0, (zlo + zhi) / 2.0);
    let rad = Vec3::new(sx, sy, zhi - zlo).len() / 2.0;
    let mut cam0 = camera_from_any(&a.camera, rect, centre, rad, 35.0, 28.0)?;
    let labels = a.labels.unwrap_or(true);
    // the floor corner nearest the eye: the labels hang under it
    let toward = Vec3::new(cam0.azimuth_deg.to_radians().cos(), cam0.azimuth_deg.to_radians().sin(), 0.0);
    let near_c = Vec3::new(if toward.x >= 0.0 { xr[1] } else { xr[0] }, if toward.y >= 0.0 { yr[1] } else { yr[0] }, zlo);
    let far_c = Vec3::new(if toward.x >= 0.0 { xr[0] } else { xr[1] }, if toward.y >= 0.0 { yr[0] } else { yr[1] }, zlo);
    if a.camera.as_ref().and_then(|c| c.distance).is_none() {
        let mut pts = vec![];
        for (x, y) in [(xr[0], yr[0]), (xr[1], yr[0]), (xr[1], yr[1]), (xr[0], yr[1])] {
            pts.push(Vec3::new(x, y, zlo));
            pts.push(Vec3::new(x, y, zhi));
        }
        if a.axes.unwrap_or(true) {
            // room for the axis names past the ends
            let m = sx.max(sy) * 0.14;
            pts.push(Vec3::new(xr[1] + m, far_c.y, zlo));
            pts.push(Vec3::new(far_c.x, yr[1] + m, zlo));
            pts.push(Vec3::new(far_c.x, far_c.y, zhi + m));
        }
        fit_labelled(&mut cam0, &pts, near_c, if labels { 72.0 } else { 0.0 }, rect);
    }

    let mut sc = Scene3d::new(cam0.key_light(), flat);
    if a.floor.unwrap_or(!flat) {
        add_floor(&mut sc, r, zlo);
    }
    if a.axes.unwrap_or(true) {
        let first = sc.prims.len();
        add_axes_at(&mut sc, r, &[], far_c);
        // tick numbers and axis names never sit on the surface: they slide out of its outline
        for p in &mut sc.prims[first..] {
            if let Prim::Label(l) = p {
                l.avoid = true;
            }
        }
    }
    let mut m = Mesh::new(faces, [0x5a, 0xa0, 0xff]);
    m.cull = Cull::None;
    m.shadow = false;
    if a.wireframe.unwrap_or(false) {
        m.edge = Some(([0x0b, 0x12, 0x28], 0.8));
    }
    if live {
        // normals are those of the reference time: on a moving surface they would shade wrongly, so colour by the envelope only
        m.shaded = false;
        for j in 0..=n {
            for i in 0..=n {
                let z = g.at(i, j);
                if z.is_finite() {
                    let (x, y) = (g.xi(i), g.yj(j));
                    let ze = to_src(&e.subst(&[("x", x), ("y", y)]).simplify());
                    if ze.len() > 360 {
                        return Err("z is too long to animate (limit about 360 characters once x and y are numbers): simplify it".into());
                    }
                    let nn = |v: f64| if v < 0.0 { format!("({v})") } else { format!("{v}") };
                    sc.set_live(g.pt(i, j), [nn(x), nn(y), ze]);
                }
            }
        }
    }
    sc.add_mesh(m);

    let cell = sx.max(sy) / n as f64;
    let mut levels = vec![];
    for k in 0..ncont {
        let level = zmin + zs * (k + 1) as f64 / (ncont + 1) as f64;
        levels.push(level);
        for sg in contour_segments(&g, level) {
            // lift a hair so the line sits on top of the quads it crosses
            let mut l = Polyline::new(vec![sg[0], sg[1]], WHITE, 1.6);
            l.opacity = 0.85;
            l.bias = -cell * 1.5;
            sc.add_polyline(l);
        }
    }

    // a point with its partial derivatives
    let mut point = Value::Null;
    if let Some(p) = a.point {
        let (x0, y0) = (p[0], p[1]);
        if !(x0.is_finite() && y0.is_finite() && x0 >= xr[0] && x0 <= xr[1] && y0 >= yr[0] && y0 <= yr[1]) {
            return Err("point must be inside x_range and y_range".into());
        }
        let z0 = eval_xy(&e, x0, y0);
        if !z0.is_finite() {
            return Err("f is not finite at `point`".into());
        }
        let d = |v: &str| eval_xy(&e.derivative(v), x0, y0);
        let (fx, fy) = (d("x"), d("y"));
        let o = Vec3::new(x0, y0, z0);
        let bias = -cell * 3.0;
        let mut dot = Dot { pos: o, radius: 0.025 * sx.max(sy), color: WHITE, shadow: false, bias };
        dot.bias = bias * 2.0;
        sc.add_dot(dot);
        if a.partials.unwrap_or(false) {
            if !(fx.is_finite() && fy.is_finite()) {
                return Err("the partial derivatives are not finite at `point`".into());
            }
            let slice = |along_x: bool, c: Rgb, sc: &mut Scene3d| {
                let m = n * 3;
                let mut run: Vec<Vec3> = vec![];
                let flush = |run: &mut Vec<Vec3>, sc: &mut Scene3d| {
                    if run.len() > 1 {
                        let mut l = Polyline::new(std::mem::take(run), c, 2.6);
                        l.bias = bias;
                        sc.add_polyline(l);
                    }
                    run.clear();
                };
                for i in 0..=m {
                    let t = i as f64 / m as f64;
                    let (x, y) = if along_x { (xr[0] + sx * t, y0) } else { (x0, yr[0] + sy * t) };
                    let z = eval_xy(&e, x, y);
                    if z.is_finite() {
                        run.push(Vec3::new(x, y, z));
                    } else {
                        flush(&mut run, sc);
                    }
                }
                flush(&mut run, sc);
            };
            slice(true, RED, &mut sc);
            slice(false, GREEN, &mut sc);
            let len = sx.max(sy) * 0.22;
            let mut tx = Polyline::new(vec![o - Vec3::new(len, 0.0, fx * len), o + Vec3::new(len, 0.0, fx * len)], [0xff, 0xb0, 0xb0], 4.0);
            tx.bias = bias * 1.5;
            tx.arrow = true;
            sc.add_polyline(tx);
            let mut ty = Polyline::new(vec![o - Vec3::new(0.0, len, fy * len), o + Vec3::new(0.0, len, fy * len)], [0xb0, 0xff, 0xc8], 4.0);
            ty.bias = bias * 1.5;
            ty.arrow = true;
            sc.add_polyline(ty);
        }
        if a.tangent_plane.unwrap_or(false) {
            if !(fx.is_finite() && fy.is_finite()) {
                return Err("the partial derivatives are not finite at `point`".into());
            }
            let h = sx.max(sy) * 0.2;
            let k = 6;
            let at = |i: usize, j: usize| {
                let (dx, dy) = (-h + 2.0 * h * i as f64 / k as f64, -h + 2.0 * h * j as f64 / k as f64);
                Vec3::new(x0 + dx, y0 + dy, z0 + fx * dx + fy * dy)
            };
            let fs: Vec<Face> = (0..k).flat_map(|j| (0..k).map(move |i| (i, j))).map(|(i, j)| Face::new(vec![at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)])).collect();
            let mut pm = Mesh::new(fs, [0xff, 0xff, 0xff]);
            pm.cull = Cull::None;
            pm.opacity = 0.42;
            pm.shadow = false;
            pm.bias = bias;
            sc.add_mesh(pm);
        }
        point = json!({"x": x0, "y": y0, "z": z0, "fx": fx, "fy": fy});
    }
    if labels {
        let mut lines = vec![(format!("z = {}     (z from {} to {})", a.expr.trim(), tr(zmin), tr(zmax)), WHITE, 26.0)];
        if let (true, Some(fx), Some(fy)) = (a.partials.unwrap_or(false), point["fx"].as_f64(), point["fy"].as_f64()) {
            lines.push((format!("f_x = {}   f_y = {}   at ({}, {})", tr(fx), tr(fy), tr(point["x"].as_f64().unwrap_or(0.0)), tr(point["y"].as_f64().unwrap_or(0.0))), GREY, 20.0));
        }
        for (j, (t, c, size)) in lines.into_iter().enumerate() {
            let mut lb = Label::new(near_c, &t, c);
            lb.size = size;
            lb.dy = 34.0 + 30.0 * j as f64;
            lb.bias = -1000.0;
            sc.add_label(lb);
        }
    }

    let plan = camera_plan(cam0, &a.camera, &a.orbit, &base, live, s.scene(), start)?;
    let views = plan_views(&plan);
    if faces_total(n, views) > 60000 {
        return Err("too many objects (resolution^2 x orbit snapshots above 60000): lower `resolution` or the orbit length".into());
    }
    let nframes = views;
    let (groups, count, end) = s.edit(|d| {
        super::physics::fresh_check(d, &base)?;
        if !flat {
            put_backdrop(d, &format!("{base}_bg"))?;
        }
        let res = emit_cam(d, &base, &sc, cam0, &plan, start, &cx, None)?;
        if colorbar {
            put_colorbar(d, &base, full_rect, &cmap, (zmin, zmax), start);
        }
        Ok(res)
    })?;
    let mut out = Outcome::new(format!("surface `{base}`: z in [{zmin:.4}, {zmax:.4}], {count} objects in {nframes} view(s)"));
    out.created = groups.iter().cloned().chain((!flat).then(|| format!("{base}_bg"))).collect();
    out.data = json!({
        "expr": a.expr, "z_min": zmin, "z_max": zmax, "samples": g.z.len(), "faces": (n * n) - dropped, "dropped_faces": dropped,
        "resolution": n, "colormap": cmap, "x_range": xr, "y_range": yr, "point": point, "contour_levels": levels,
        "colorbar": if colorbar { json!({"min": zmin, "max": zmax, "mid": (zmin + zmax) / 2.0, "labels": [tr(zmin), tr((zmin + zmax) / 2.0), tr(zmax)], "id": format!("{base}_cbar")}) } else { Value::Null },
        "frames": nframes, "continuous": plan.is_some(), "animated": live, "objects": count, "groups": groups,
        "camera": {"azimuth": cam0.azimuth_deg, "elevation": cam0.elevation_deg, "distance": cam0.distance},
        "start": start, "end": (end * 1000.0).round() / 1000.0,
    });
    Ok(out)
}

/// The colour bar: a vertical strip of the colour map (top = max z) at the right edge of `rect` with min / mid / max
/// labels, as a group `<base>_cbar` of stacked rectangles, ticks and texts, revealed with the surface.
fn put_colorbar(d: &mut crate::session::Doc, base: &str, rect: [f64; 4], cmap: &str, z: (f64, f64), start: f64) {
    let gid = format!("{base}_cbar");
    let (x0, w) = (rect[0] + rect[2] - 70.0, 22.0);
    let (y0, y1) = (rect[1] + rect[3] * 0.2, rect[1] + rect[3] * 0.8);
    let strips = 48;
    let pt = |x: f64, y: f64| json!([format!("{}", (x * 100.0).round() / 100.0), format!("{}", -((y * 100.0).round() / 100.0))]);
    let mut ids: Vec<String> = vec![];
    let mut objs: Vec<Value> = vec![];
    for k in 0..strips {
        let t = 1.0 - (k as f64 + 0.5) / strips as f64;
        let c = hex(colormap(cmap, t).unwrap_or(WHITE));
        let (ya, yb) = (y0 + (y1 - y0) * k as f64 / strips as f64, y0 + (y1 - y0) * (k as f64 + 1.0) / strips as f64 + 0.6);
        let id = format!("{gid}_s{k}");
        objs.push(json!({"id": id, "type": "polygon", "on": "canvas", "closed": true, "color": c, "width": 0, "fill": c, "fill_opacity": 1.0, "points": [pt(x0, ya), pt(x0 + w, ya), pt(x0 + w, yb), pt(x0, yb)]}));
        ids.push(id);
    }
    let frame = format!("{gid}_frame");
    objs.push(json!({"id": frame, "type": "polygon", "on": "canvas", "closed": true, "color": "#cfd8ea", "width": 1.2, "fill": "#000000", "fill_opacity": 0.0, "points": [pt(x0, y0), pt(x0 + w, y0), pt(x0 + w, y1), pt(x0, y1)]}));
    ids.push(frame);
    let mid = (z.0 + z.1) / 2.0;
    for (name, v, y) in [("max", z.1, y0), ("mid", mid, (y0 + y1) / 2.0), ("min", z.0, y1)] {
        let tick = format!("{gid}_tick_{name}");
        objs.push(json!({"id": tick, "type": "segment", "on": "canvas", "from": pt(x0 + w, y), "to": pt(x0 + w + 6.0, y), "color": "#cfd8ea", "width": 1.5}));
        let id = format!("{gid}_{name}");
        objs.push(json!({"id": id, "type": "text", "text": tr(v), "pos": [x0 + w + 12.0, y + 6.0], "size": 18, "align": "left", "color": "#cfd8ea"}));
        ids.push(tick);
        ids.push(id);
    }
    let title = format!("{gid}_title");
    objs.push(json!({"id": title, "type": "text", "text": "z", "pos": [x0 + w / 2.0, y0 - 14.0], "size": 22, "align": "center", "color": "#f2f5ff"}));
    ids.push(title);
    d.objects_mut().extend(objs);
    d.objects_mut().push(json!({"id": gid, "label": "Colour bar", "type": "group", "children": ids}));
    reveal(d, &gid, start, 0.8, true);
}

fn surface_is_live(src: &str) -> bool {
    prayog_core::expr::Expr::parse(src).map(|e| {
        let mut fv = vec![];
        e.free_vars(&mut fv);
        fv.iter().any(|v| v != "x" && v != "y")
    }).unwrap_or(false)
}

fn faces_total(n: usize, views: usize) -> usize {
    n * n * views
}

fn tr(v: f64) -> String {
    let t = format!("{:.2}", v);
    t.trim_end_matches('0').trim_end_matches('.').to_string()
}
