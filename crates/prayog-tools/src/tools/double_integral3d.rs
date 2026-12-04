//! `double_integral3d` (toolset graph): the volume under z = f(x, y) over a rectangle [a, b] x [c, d] as an n x m grid
//! of Riemann columns (midpoint, left or right sample) under a translucent copy of the surface, with the Riemann sum
//! read out against the exact value. With `animate` the grid refines: n grows to its final value.
use super::world3d::{add_axes_at, add_floor, camera_from, emit_views, fit_labelled, nice_step_f, put_backdrop, rect_of, style_flat, CameraArgs};
use crate::geom3d::*;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::riemann::*;
use crate::session::Session;
use crate::surfaces::*;
use crate::tool;
use serde_json::{json, Value};

#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DoubleIntegralArgs {
    /// Wanted id (default `dint`); group `<id>` (a still) or `<id>_f<j>` per refinement snapshot.
    pub id: Option<String>,
    /// "2.5d" (default) or "flat".
    pub style: Option<String>,
    /// Canvas region [x, y, w, h] (default: the frame below a 60 px title strip).
    pub rect: Option<[f64; 4]>,
    /// z as an expression of x and y, e.g. "x*y" or "4 - x^2 - y^2".
    pub expr: String,
    /// [a, b] (default [0, 2]).
    pub x_range: Option<[f64; 2]>,
    /// [c, d] (default [0, 2]).
    pub y_range: Option<[f64; 2]>,
    /// Columns along x (default 6, 1 to 40) and along y (default: the same as n).
    pub n: Option<usize>,
    pub m: Option<usize>,
    /// Sample point of each cell: midpoint (default) | left (lower-left corner) | right (upper-right corner).
    pub rule: Option<String>,
    /// Draw the translucent surface over the columns (default true).
    pub surface: Option<bool>,
    /// Colour the columns by height: viridis (default) | plasma | coolwarm.
    pub colormap: Option<String>,
    /// Axes with ticks (default true) and the floor grid (default true in 2.5d).
    pub axes: Option<bool>,
    pub floor: Option<bool>,
    /// Text: expression, rule, Riemann sum and exact value (default true).
    pub labels: Option<bool>,
    /// Refine the grid: snapshots with n (and m) growing to the final value. {duration (default 5 s), frames (default 8, 2 to 16)}.
    pub animate: Option<RefineAnim>,
    pub camera: Option<CameraArgs>,
    /// Scene time the picture appears (default: end of the timeline so far).
    pub begin: Option<f64>,
}

#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RefineAnim {
    pub duration: Option<f64>,
    pub frames: Option<usize>,
}

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("double_integral3d", "graph", 2, "Volume under z = f(x, y) over the rectangle `x_range` x `y_range` as an n x m grid of Riemann columns (`n`, `m`; `rule` midpoint | left | right picks the sample in each cell) under a translucent copy of the surface (`surface`), in the 3D world of surface3d (camera, backdrop, key light, `style`). The picture reads out the Riemann sum S = sum f(sample) dx dy against the exact value of the double integral (a reference integral by composite Gauss-Legendre, shown as an exact fraction when it is rational: x*y over [0,2]x[0,3] gives 9) and their difference. `animate` {duration, frames} refines the grid: n and m grow to the final value in snapshots, the sum approaching the integral. Returns data {expr, n, m, rule, riemann_sum, exact, exact_text, error, columns, steps:[{n, m, sum}], z_min, z_max, frames, objects, camera, start, end}.", DoubleIntegralArgs, r#"{"expr":"x*y","x_range":[0,2],"y_range":[0,3],"n":6}"#, double_integral3d)]
}

const WHITE: Rgb = [0xf2, 0xf5, 0xff];
const GREY: Rgb = [0xcf, 0xd8, 0xea];

fn trim(x: f64) -> String {
    let s = format!("{:.4}", x);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn range2(r: Option<[f64; 2]>, name: &str) -> Result<[f64; 2]> {
    let r = r.unwrap_or([0.0, 2.0]);
    if r.iter().all(|v| v.is_finite()) && r[1] > r[0] && r[1] - r[0] < 1e4 {
        Ok(r)
    } else {
        Err(ToolError(format!("{name} must be [min, max] with max > min")))
    }
}

/// The 6 faces of the box [x0,x1] x [y0,y1] x [0,h] wound outward.
fn column(x: [f64; 2], y: [f64; 2], h: f64) -> Vec<Face> {
    let inside = Vec3::new((x[0] + x[1]) / 2.0, (y[0] + y[1]) / 2.0, h / 2.0);
    let p = |i: usize, j: usize, k: usize| Vec3::new(x[i], y[j], if k == 0 { 0.0 } else { h });
    let quads = [
        [p(0, 0, 0), p(0, 1, 0), p(1, 1, 0), p(1, 0, 0)],
        [p(0, 0, 1), p(1, 0, 1), p(1, 1, 1), p(0, 1, 1)],
        [p(0, 0, 0), p(1, 0, 0), p(1, 0, 1), p(0, 0, 1)],
        [p(0, 1, 0), p(0, 1, 1), p(1, 1, 1), p(1, 1, 0)],
        [p(0, 0, 0), p(0, 0, 1), p(0, 1, 1), p(0, 1, 0)],
        [p(1, 0, 0), p(1, 1, 0), p(1, 1, 1), p(1, 0, 1)],
    ];
    quads
        .into_iter()
        .map(|q| {
            let mut f = Face::new(q.to_vec());
            if f.normal().dot(f.centroid() - inside) < 0.0 {
                f.pts.reverse();
            }
            f
        })
        .collect()
}

fn double_integral3d(s: &mut Session, a: DoubleIntegralArgs) -> Result<Outcome> {
    let base = a.id.clone().unwrap_or_else(|| "dint".into());
    let flat = style_flat(&a.style)?;
    let rect = rect_of(s, a.rect)?;
    let xr = range2(a.x_range, "x_range")?;
    let yr = range2(a.y_range, "y_range")?;
    let n = a.n.unwrap_or(6);
    let m = a.m.unwrap_or(n);
    if !(1..=40).contains(&n) || !(1..=40).contains(&m) {
        return Err("n and m must be between 1 and 40".into());
    }
    let rule_s = a.rule.clone().unwrap_or_else(|| "midpoint".into());
    let rule = Rule::parse(&rule_s).ok_or_else(|| ToolError(format!("unknown rule `{rule_s}` (midpoint, left or right)")))?;
    let cmap = a.colormap.clone().unwrap_or_else(|| "viridis".into());
    if colormap(&cmap, 0.0).is_none() {
        return Err(ToolError(format!("unknown colormap `{cmap}` ({})", COLORMAPS.join(", "))));
    }
    let e = parse_xy(&a.expr).map_err(ToolError)?;
    let f = |x: f64, y: f64| eval_xy(&e, x, y);
    let res = 24usize;
    let g = sample(&e, xr, yr, res);
    if g.z.iter().any(|z| !z.is_finite()) {
        return Err(ToolError(format!("`{}` is not finite everywhere on the rectangle", a.expr)));
    }
    let exact = integral(&f, xr, yr);
    if !exact.is_finite() {
        return Err("the integral is not finite".into());
    }
    let exact_text = rational_text(exact);

    // refinement steps
    let steps: Vec<(usize, usize)> = match &a.animate {
        None => vec![(n, m)],
        Some(an) => {
            let (dur, frames) = (an.duration.unwrap_or(5.0), an.frames.unwrap_or(8));
            if !(0.5..=30.0).contains(&dur) || !(2..=16).contains(&frames) {
                return Err("animate: duration 0.5 to 30 seconds and frames 2 to 16".into());
            }
            let mut v: Vec<(usize, usize)> = vec![];
            for j in 0..frames {
                let u = (j + 1) as f64 / frames as f64;
                // geometric growth from 1 to n
                let nj = (n as f64).powf(u).round().max(1.0) as usize;
                let mj = (m as f64).powf(u).round().max(1.0) as usize;
                if v.last() != Some(&(nj, mj)) {
                    v.push((nj, mj));
                }
            }
            if v.len() < 2 && (n > 1 || m > 1) {
                v.insert(0, (1, 1));
            }
            v
        }
    };
    let total_cols: usize = steps.iter().map(|(a, b)| a * b).sum();
    if total_cols * 5 + steps.len() * res * res > 80000 {
        return Err("too many objects: lower n, m or the animation frames".into());
    }
    let sums: Vec<f64> = steps.iter().map(|(nj, mj)| riemann_sum(&f, xr, yr, *nj, *mj, rule)).collect();

    // z extent: surface, column heights at every step (rule samples), and the floor
    let (mut zmin, mut zmax) = g.z_range().unwrap_or((0.0, 1.0));
    for (nj, mj) in &steps {
        for j in 0..*mj {
            for i in 0..*nj {
                let z = f(sample_at(xr[0], xr[1], *nj, i, rule), sample_at(yr[0], yr[1], *mj, j, rule));
                if !z.is_finite() {
                    return Err("f is not finite at a sample point".into());
                }
                zmin = zmin.min(z);
                zmax = zmax.max(z);
            }
        }
    }
    zmin = zmin.min(0.0);
    zmax = zmax.max(0.0);
    let (sx, sy) = (xr[1] - xr[0], yr[1] - yr[0]);
    let stz = nice_step_f((zmax - zmin).max(sx.max(sy) * 0.15) * 1.6);
    let r = [[xr[0], xr[1], nice_step_f(sx)], [yr[0], yr[1], nice_step_f(sy)], [(zmin / stz).floor() * stz, (zmax / stz).ceil() * stz, stz]];
    let (zlo, zhi) = (r[2][0], r[2][1]);
    let centre = Vec3::new((xr[0] + xr[1]) / 2.0, (yr[0] + yr[1]) / 2.0, (zlo + zhi) / 2.0);
    let rad = Vec3::new(sx, sy, zhi - zlo).len() / 2.0;
    let mut cam0 = camera_from(&a.camera, rect, centre, rad, 35.0, 30.0)?;
    let labels = a.labels.unwrap_or(true);
    let toward = Vec3::new(cam0.azimuth_deg.to_radians().cos(), cam0.azimuth_deg.to_radians().sin(), 0.0);
    let near_c = Vec3::new(if toward.x >= 0.0 { xr[1] } else { xr[0] }, if toward.y >= 0.0 { yr[1] } else { yr[0] }, zlo.min(0.0));
    let far_c = Vec3::new(if toward.x >= 0.0 { xr[0] } else { xr[1] }, if toward.y >= 0.0 { yr[0] } else { yr[1] }, zlo.min(0.0));
    if a.camera.as_ref().and_then(|c| c.distance).is_none() {
        let mut pts = vec![];
        for (x, y) in [(xr[0], yr[0]), (xr[1], yr[0]), (xr[1], yr[1]), (xr[0], yr[1])] {
            pts.push(Vec3::new(x, y, zlo));
            pts.push(Vec3::new(x, y, zhi));
        }
        if a.axes.unwrap_or(true) {
            let mg = sx.max(sy) * 0.14;
            pts.push(Vec3::new(xr[1] + mg, far_c.y, zlo));
            pts.push(Vec3::new(far_c.x, yr[1] + mg, zlo));
            pts.push(Vec3::new(far_c.x, far_c.y, zhi + mg));
        }
        fit_labelled(&mut cam0, &pts, near_c, if labels { 72.0 } else { 0.0 }, rect);
    }

    let zspan = (zmax - zmin).max(1e-12);
    let show_surface = a.surface.unwrap_or(true);
    let build = |k: usize| -> Scene3d {
        let (nj, mj) = steps[k];
        let mut sc = Scene3d::new(cam0.key_light(), flat);
        if a.floor.unwrap_or(!flat) {
            add_floor(&mut sc, r, zlo);
        } else if !flat {
            sc.floor_z = Some(zlo);
        }
        if a.axes.unwrap_or(true) {
            let first = sc.prims.len();
            add_axes_at(&mut sc, r, &[], far_c);
            for p in &mut sc.prims[first..] {
                if let Prim::Label(l) = p {
                    l.avoid = true;
                }
            }
        }
        for j in 0..mj {
            let yy = [yr[0] + sy * j as f64 / mj as f64, yr[0] + sy * (j + 1) as f64 / mj as f64];
            for i in 0..nj {
                let xx = [xr[0] + sx * i as f64 / nj as f64, xr[0] + sx * (i + 1) as f64 / nj as f64];
                let h = f(sample_at(xr[0], xr[1], nj, i, rule), sample_at(yr[0], yr[1], mj, j, rule));
                if h.abs() < 1e-12 {
                    continue;
                }
                let c = colormap(&cmap, ((h - zmin) / zspan).clamp(0.0, 1.0)).unwrap_or(WHITE);
                let mut mesh = Mesh::new(column(xx, yy, h), c);
                mesh.compact = true;
                mesh.shadow = false;
                mesh.edge = Some(([0x0b, 0x12, 0x28], 0.9));
                sc.add_mesh(mesh);
            }
        }
        if show_surface {
            let (faces, _) = surface_faces(&g, &|_| [0xf2, 0xf5, 0xff], (zmin, zmax));
            let mut sm = Mesh::new(faces, [0xf2, 0xf5, 0xff]);
            sm.cull = Cull::None;
            sm.shadow = false;
            sm.opacity = 0.32;
            sm.bias = -500.0;
            sc.add_mesh(sm);
        }
        if labels {
            let err = sums[k] - exact;
            let ex = exact_text.clone().unwrap_or_else(|| format!("≈ {}", trim(exact)));
            let lines = [
                (format!("z = {}   over [{}, {}] × [{}, {}]", a.expr.trim(), trim(xr[0]), trim(xr[1]), trim(yr[0]), trim(yr[1])), WHITE, 24.0),
                (format!("{nj} × {mj} {} rule: sum = {}   exact ∬ f dA = {}   error {}", rule.name(), trim(sums[k]), ex, trim(err)), GREY, 20.0),
            ];
            for (jj, (t, c, size)) in lines.into_iter().enumerate() {
                let mut lb = Label::new(near_c, &t, c);
                lb.size = size;
                lb.dy = 34.0 + 30.0 * jj as f64;
                lb.bias = -1000.0;
                sc.add_label(lb);
            }
        }
        sc
    };
    let scenes: Vec<Scene3d> = (0..steps.len()).map(build).collect();
    let views: Vec<(&Scene3d, &Camera)> = scenes.iter().map(|sc| (sc, &cam0)).collect();
    let start = a.begin.unwrap_or_else(|| super::physics::default_start(s.doc(), None));
    if !(start.is_finite() && start >= 0.0) {
        return Err("begin must be a time >= 0".into());
    }
    let (fps, delay) = match &a.animate {
        None => (10.0, 0.0),
        Some(an) => ((steps.len() as f64 - 1.0).max(1.0) / an.duration.unwrap_or(5.0), 0.8),
    };
    let nframes = views.len();
    let (groups, count, end) = s.edit(|d| {
        super::physics::fresh_check(d, &base)?;
        if !flat {
            put_backdrop(d, &format!("{base}_bg"))?;
        }
        emit_views(d, &base, &views, start, start + delay, fps)
    })?;
    let last = steps.len() - 1;
    let (nf, mf) = steps[last];
    let mut out = Outcome::new(format!("double integral `{base}`: {nf} x {mf} {} sum {} vs exact {}, {count} objects in {nframes} view(s)", rule.name(), trim(sums[last]), exact_text.clone().unwrap_or_else(|| trim(exact))));
    out.created = groups.iter().cloned().chain((!flat).then(|| format!("{base}_bg"))).collect();
    out.data = json!({
        "expr": a.expr, "n": nf, "m": mf, "rule": rule.name(), "riemann_sum": sums[last], "exact": exact, "exact_text": exact_text,
        "error": sums[last] - exact, "columns": nf * mf, "x_range": xr, "y_range": yr, "z_min": zmin, "z_max": zmax,
        "steps": steps.iter().zip(&sums).map(|((a, b), s)| json!({"n": a, "m": b, "sum": s})).collect::<Vec<Value>>(),
        "frames": nframes, "objects": count, "groups": groups,
        "camera": {"azimuth": cam0.azimuth_deg, "elevation": cam0.elevation_deg, "distance": cam0.distance},
        "start": start, "end": (end * 1000.0).round() / 1000.0,
    });
    Ok(out)
}
