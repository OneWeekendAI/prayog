//! `surface3d` (toolset graph): z = f(x, y) from an expression as a lit, height-coloured mesh in the 3D world of
//! `geom3d` (same camera, navy backdrop, key light and `style` as world3d and solid3d). Optional wireframe, contour lines,
//! axes with labels, and at a point the two partial-derivative slice curves, their tangent lines and the tangent plane.
use super::world3d::{add_axes_at, add_floor, fit_labelled, emit_frames, nice_step_f, orbit_cams, put_backdrop, camera_from, rect_of, style_flat, CameraArgs, OrbitArgs};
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
    /// z as an expression of x and y, e.g. "sin(x)*cos(y)" or "x^2 - y^2" (functions as in `cas`; `pi`, `e` known).
    pub expr: String,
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
    vec![tool!("surface3d", "graph", 2, "Surface z = f(x, y) from an expression (`expr`, variables x and y) over `x_range` x `y_range` as a depth-sorted mesh of `resolution`^2 quads in the 3D world (same camera, backdrop, key light, `style`, `orbit` as world3d / solid3d): colour map by height (`colormap` viridis|plasma|coolwarm), smooth Lambert shading from vertex normals, optional `wireframe`, `contours` (n level curves), `axes` with ticks and labels and a floor grid. Faces with a non-finite sample (1/0, sqrt of a negative, ...) are dropped, not drawn. `point` [x0, y0] adds a dot at (x0, y0, f); with `partials` it also shows the slice curves y = y0 (red) and x = x0 (green) and the tangent lines of the partial derivatives f_x, f_y (exact, symbolic); `tangent_plane` adds the tangent plane. Returns data {z_min, z_max, samples, faces, dropped_faces, point:{x,y,z,fx,fy}, contour_levels, frames, objects, camera, start, end}.", Surface3dArgs, r#"{"expr":"sin(x)*cos(y)","x_range":[-3,3],"y_range":[-3,3],"contours":6}"#, surface3d)]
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
    let rect = rect_of(s, a.rect)?;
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
    let e = parse_xy(&a.expr).map_err(ToolError)?;
    let g = sample(&e, xr, yr, n);
    let (zmin, zmax) = g.z_range().ok_or_else(|| ToolError(format!("`{}` has no finite value on the range", a.expr)))?;
    let map = |t: f64| colormap(&cmap, t).unwrap_or(WHITE);
    let (faces, dropped) = surface_faces(&g, &map, (zmin, zmax));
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
    let mut cam0 = camera_from(&a.camera, rect, centre, rad, 35.0, 28.0)?;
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

    let (cams, fps, delay) = orbit_cams(cam0, &a.orbit)?;
    if faces_total(n, cams.len()) > 60000 {
        return Err("too many objects (resolution^2 x orbit snapshots above 60000): lower `resolution` or the orbit length".into());
    }
    let start = a.begin.unwrap_or_else(|| super::physics::default_start(s.doc(), None));
    if !(start.is_finite() && start >= 0.0) {
        return Err("begin must be a time >= 0".into());
    }
    let nframes = cams.len();
    let (groups, count, end) = s.edit(|d| {
        super::physics::fresh_check(d, &base)?;
        if !flat {
            put_backdrop(d, &format!("{base}_bg"))?;
        }
        emit_frames(d, &base, &sc, &cams, start, start + delay, fps)
    })?;
    let mut out = Outcome::new(format!("surface `{base}`: z in [{zmin:.4}, {zmax:.4}], {count} objects in {nframes} view(s)"));
    out.created = groups.iter().cloned().chain((!flat).then(|| format!("{base}_bg"))).collect();
    out.data = json!({
        "expr": a.expr, "z_min": zmin, "z_max": zmax, "samples": g.z.len(), "faces": (n * n) - dropped, "dropped_faces": dropped,
        "resolution": n, "colormap": cmap, "x_range": xr, "y_range": yr, "point": point, "contour_levels": levels,
        "frames": nframes, "objects": count, "groups": groups,
        "camera": {"azimuth": cams[0].azimuth_deg, "elevation": cams[0].elevation_deg, "distance": cams[0].distance},
        "start": start, "end": (end * 1000.0).round() / 1000.0,
    });
    Ok(out)
}

fn faces_total(n: usize, views: usize) -> usize {
    n * n * views
}

fn tr(v: f64) -> String {
    let t = format!("{:.2}", v);
    t.trim_end_matches('0').trim_end_matches('.').to_string()
}
