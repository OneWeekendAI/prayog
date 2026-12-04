//! `revolve3d` (toolset graph): the solid of revolution of y = f(x) on [a, b] about the x-axis (discs) or the y-axis
//! (shells), as a lit closed mesh with end caps, the generating curve and a representative disc (or shell) highlighted, and
//! the volume computed two ways (Simpson on the integrand and, where it is a rational polynomial, exactly through `cas`).
use super::legacy::CasArgs;
use super::world3d::{add_axes, add_floor, camera_from, fit_labelled, emit_views, nice_step_f, put_backdrop, rect_of, style_flat, CameraArgs};
use crate::geom3d::*;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::session::Session;
use crate::surfaces::*;
use crate::tool;
use crate::types::Color;
use serde_json::json;

#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Revolve3dArgs {
    /// Wanted id (default `rev`); objects `<id>_<k>`, group `<id>` (`<id>_f<j>` per sweep snapshot).
    pub id: Option<String>,
    /// "2.5d" (default) or "flat".
    pub style: Option<String>,
    /// Canvas region [x, y, w, h] (default: the frame below a 60 px title strip).
    pub rect: Option<[f64; 4]>,
    /// f(x), e.g. "sqrt(x)" (functions as in `cas`; `pi`, `e` known).
    pub expr: String,
    /// Interval [a, b] of x (a < b).
    pub x_range: [f64; 2],
    /// Washer mode: the inner curve g(x). The region between the outer `expr` (f) and `inner` (g) is revolved about the x-axis, V = pi * integral (f^2 - g^2) dx (needs axis x and 0 <= g <= f on the interval).
    pub inner: Option<String>,
    /// Axis of revolution: "x" (default, disc method, V = pi * integral f^2) or "y" (shell method, V = 2 pi * integral x f; needs 0 <= a and f >= 0; drawn standing, the axis of revolution is the vertical one).
    pub axis: Option<String>,
    /// Sweep angle in radians, 0.05 to 2 pi (default 2 pi). Less than 2 pi cuts a wedge out so the inside shows.
    pub sweep: Option<f64>,
    /// Animate the sweep from 0 to `sweep` in `frames` snapshots over `duration` seconds: {duration, frames}.
    pub animate: Option<AnimateArgs>,
    /// Cells along the curve (default 40, 8 to 120) and round the axis for a full turn (default 48, 12 to 96).
    pub resolution: Option<usize>,
    pub segments: Option<usize>,
    /// Highlight the generating curve and a representative disc (shell for axis y) at x = `disc_at` (default the middle; `highlight` false hides both).
    pub highlight: Option<bool>,
    pub disc_at: Option<f64>,
    pub color: Option<String>,
    /// Axes and floor grid (defaults true; the floor only in 2.5d) and the text labels (volume, method), default true.
    pub axes: Option<bool>,
    pub floor: Option<bool>,
    pub labels: Option<bool>,
    pub camera: Option<CameraArgs>,
    /// Scene time the solid appears (default: end of the timeline so far).
    pub begin: Option<f64>,
}

#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AnimateArgs {
    /// Seconds for the sweep (0.5 to 30).
    pub duration: f64,
    /// Snapshots (2 to 24, default 12).
    pub frames: Option<usize>,
}

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("revolve3d", "graph", 2, "Solid of revolution: rotate y = f(x) on `x_range` [a, b] about the x-axis (disc method) or the y-axis (`axis`: \"y\", shell method) through `sweep` radians (default 2 pi; less shows a cut wedge). Same 3D world as solid3d (camera, navy backdrop, key light, soft shadow, `style`): smooth shaded closed mesh with end caps, the generating curve and a translucent representative disc (shell) at `disc_at` highlighted in gold, axes and floor. `animate` {duration, frames} builds the sweep as growing snapshots. The volume is computed numerically (Simpson, 2000 panels, on pi f^2 or 2 pi x f) and exactly when the integrand is a polynomial with rational coefficients (checked through the `cas` evaluator), and written on the picture (\"V = pi int y^2 dx = 8π ≈ 25.13\"): sqrt(x) on [0,4] gives 8π; x on [0,1] gives π/3; sqrt(r^2-x^2) on [-r,r] gives 4πr^3/3. `inner` g(x) switches to the washer method (axis x, 0 <= g <= f): the region between f and g is revolved, V = π∫(f² − g²) dx, e.g. f = 2, g = 1 on [0, 3] gives 9π; method washer. Returns data {volume, volume_exact, volume_text, method, cas_check, r_max, frames, objects, camera, start, end}.", Revolve3dArgs, r#"{"expr":"sqrt(x)","x_range":[0,4],"sweep":4.71}"#, revolve3d)]
}

const WHITE: Rgb = [0xf2, 0xf5, 0xff];
const GREY: Rgb = [0xcf, 0xd8, 0xea];
const GOLD: Rgb = [0xff, 0xd1, 0x66];

fn trim(x: f64) -> String {
    let s = format!("{:.2}", x);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn cas_eval(expr: &str, x: f64) -> Option<f64> {
    let vars: std::collections::BTreeMap<String, f64> = [("x".to_string(), x)].into_iter().collect();
    let a = CasArgs { op: "evaluate".into(), expr: expr.into(), var: None, other: None, vars: Some(vars), lo: None, hi: None };
    super::cas::run_cas(&a).ok()?.data["value"].as_f64()
}

/// The result of the volume computation.
pub struct Volume {
    pub numeric: f64,
    pub exact: Option<f64>,
    pub text: Option<String>,
    pub cas_ok: Option<bool>,
    pub label: String,
}

/// Volume of the solid of revolution by Simpson on the integrand, plus the exact form where the integrand is a rational polynomial.
pub fn volume(e: &prayog_core::expr::Expr, a: f64, b: f64, axis: Axis) -> Result<Volume> {
    let eval = |x: f64| e.eval(&[("x", x)]).unwrap_or(f64::NAN);
    let g = move |x: f64| match axis {
        Axis::X => eval(x) * eval(x),
        Axis::Y => x * eval(x),
    };
    let (coef, sym) = if axis == Axis::X { (1.0, "V = π∫ y² dx") } else { (2.0, "V = 2π∫ x·y dx") };
    volume_core(&g, coef, sym, a, b)
}

/// Washer method: the region between the outer curve `f` and the inner curve `g` revolved about the x-axis,
/// V = pi * integral (f^2 - g^2) dx.
pub fn washer_volume(f: &prayog_core::expr::Expr, g: &prayog_core::expr::Expr, a: f64, b: f64) -> Result<Volume> {
    let ev = |e: &prayog_core::expr::Expr, x: f64| e.eval(&[("x", x)]).unwrap_or(f64::NAN);
    let h = move |x: f64| ev(f, x) * ev(f, x) - ev(g, x) * ev(g, x);
    volume_core(&h, 1.0, "V = π∫ (R² − r²) dx", a, b)
}

fn volume_core(g: &dyn Fn(f64) -> f64, coef: f64, sym: &str, a: f64, b: f64) -> Result<Volume> {
    let numeric = coef * std::f64::consts::PI * simpson(g, a, b, 2000);
    if !numeric.is_finite() {
        return Err("f is not finite on the interval".into());
    }
    let (mut exact, mut text, mut cas_ok) = (None, None, None);
    if let Some(c) = poly_coeffs(g, a, b) {
        let integral = poly_integral(&c, a, b);
        let anti = antiderivative(&c);
        cas_ok = match (cas_eval(&anti, b), cas_eval(&anti, a)) {
            (Some(hi), Some(lo)) => Some((hi - lo - integral).abs() <= 1e-9 * integral.abs().max(1.0)),
            _ => None,
        };
        let v = coef * integral * std::f64::consts::PI;
        if (v - numeric).abs() > 1e-6 * v.abs().max(1.0) {
            return Err(ToolError(format!("exact volume {v} and Simpson {numeric} disagree")));
        }
        if cas_ok == Some(false) {
            return Err("the exact integral disagrees with the cas evaluator".into());
        }
        text = crate::solids::pi_text(coef * integral);
        exact = Some(v);
    }
    let label = match (&text, exact.unwrap_or(numeric)) {
        (Some(t), v) => format!("{sym} = {t} ≈ {}", trim(v)),
        (None, v) => format!("{sym} ≈ {}", trim(v)),
    };
    Ok(Volume { numeric, exact, text, cas_ok, label })
}

fn revolve3d(s: &mut Session, a: Revolve3dArgs) -> Result<Outcome> {
    let base = a.id.clone().unwrap_or_else(|| "rev".into());
    let flat = style_flat(&a.style)?;
    let rect = rect_of(s, a.rect)?;
    let [xa, xb] = a.x_range;
    if !(xa.is_finite() && xb.is_finite() && xb > xa && xb - xa < 1e4) {
        return Err("x_range must be [a, b] with b > a".into());
    }
    let axis = match a.axis.as_deref().map(str::to_lowercase).as_deref() {
        None | Some("x") => Axis::X,
        Some("y") => Axis::Y,
        Some(o) => return Err(ToolError(format!("unknown axis `{o}` (x or y)"))),
    };
    let sweep = a.sweep.unwrap_or(std::f64::consts::TAU);
    if !(0.05..=std::f64::consts::TAU + 1e-9).contains(&sweep) {
        return Err("sweep must be between 0.05 and 2π radians".into());
    }
    let nx = a.resolution.unwrap_or(40);
    let seg = a.segments.unwrap_or(48);
    if !(8..=120).contains(&nx) || !(12..=96).contains(&seg) {
        return Err("resolution must be 8 to 120 and segments 12 to 96".into());
    }
    let e = prayog_core::expr::Expr::parse(&a.expr).map_err(ToolError)?;
    let mut vars = vec![];
    e.free_vars(&mut vars);
    if let Some(v) = vars.iter().find(|v| *v != "x") {
        return Err(ToolError(format!("unknown variable `{v}` (use x)")));
    }
    let prof = profile(&e, xa, xb, nx).map_err(ToolError)?;
    if axis == Axis::Y {
        if xa < 0.0 {
            return Err("axis y (shell method) needs x_range with a >= 0".into());
        }
        if prof.iter().any(|(_, y)| *y < 0.0) {
            return Err("axis y (shell method) needs f(x) >= 0".into());
        }
    }
    let inner = match &a.inner {
        None => None,
        Some(src) => {
            if axis != Axis::X {
                return Err("`inner` (washer mode) needs axis x".into());
            }
            let g = prayog_core::expr::Expr::parse(src).map_err(ToolError)?;
            let mut gv = vec![];
            g.free_vars(&mut gv);
            if let Some(v) = gv.iter().find(|v| *v != "x") {
                return Err(ToolError(format!("unknown variable `{v}` in inner (use x)")));
            }
            let gp = profile(&g, xa, xb, nx).map_err(ToolError)?;
            let ok = (0..=2000).all(|i| {
                let x = xa + (xb - xa) * i as f64 / 2000.0;
                let (fv, gv) = (e.eval(&[("x", x)]).unwrap_or(f64::NAN), g.eval(&[("x", x)]).unwrap_or(f64::NAN));
                gv >= -1e-9 && gv <= fv + 1e-9
            });
            if !ok {
                return Err("inner (washer mode) needs 0 <= g(x) <= f(x) on the whole interval".into());
            }
            Some((g, gp))
        }
    };
    let rmax = prof.iter().map(|(_, y)| y.abs()).fold(0.0, f64::max);
    if rmax < 1e-12 && axis == Axis::X {
        return Err("f is zero on the whole interval: nothing to revolve".into());
    }
    let vol = match &inner {
        Some((g, _)) => washer_volume(&e, g, xa, xb)?,
        None => volume(&e, xa, xb, axis)?,
    };
    let pal = s.palette().clone();
    let colour = {
        let hexs = Color(a.color.clone().unwrap_or_else(|| "#5aa0ff".into())).resolve(&pal)?;
        parse_rgb(&hexs).ok_or_else(|| ToolError(format!("bad colour `{hexs}`")))?
    };
    let x0 = a.disc_at.unwrap_or((xa + xb) / 2.0);
    if !(x0.is_finite() && x0 >= xa && x0 <= xb) {
        return Err("disc_at must lie inside x_range".into());
    }
    let f0 = e.eval(&[("x", x0)]).map_err(ToolError)?;
    if !f0.is_finite() {
        return Err("f is not finite at disc_at".into());
    }

    // world bounds, axes and floor
    let hmax = prof.iter().map(|(_, y)| *y).fold(0.0, f64::max);
    let (r, lo, hi) = match axis {
        Axis::X => {
            let (sx, sr) = (xb.max(0.0) - xa.min(0.0), rmax);
            let (stx, str_) = (nice_step_f(sx), nice_step_f(2.0 * sr));
            let rr = ((rmax * 1.15) / str_).ceil() * str_;
            (
                [[(xa.min(0.0) / stx).floor() * stx, (xb.max(0.0) / stx).ceil() * stx, stx], [-rr, rr, str_], [-rr, rr, str_]],
                Vec3::new(xa, -rmax, -rmax),
                Vec3::new(xb, rmax, rmax),
            )
        }
        Axis::Y => {
            let bx = xb;
            let (stx, sth) = (nice_step_f(2.0 * bx), nice_step_f(hmax));
            let hh = (hmax * 1.1 / sth).ceil() * sth;
            let rr = (bx * 1.15 / stx).ceil() * stx;
            ([[-rr, rr, stx], [-rr, rr, stx], [0.0, hh, sth]], Vec3::new(-bx, -bx, 0.0), Vec3::new(bx, bx, hmax))
        }
    };
    let centre = Vec3::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0, (lo.z + hi.z) / 2.0);
    let rad = (hi - lo).len() / 2.0;
    let mut cam0 = camera_from(&a.camera, rect, centre, rad, 28.0, 20.0)?;
    let labels = a.labels.unwrap_or(true);
    let floor_on = a.floor.unwrap_or(!flat);
    let zfloor = r[2][0];
    let toward = Vec3::new(cam0.azimuth_deg.to_radians().cos(), cam0.azimuth_deg.to_radians().sin(), 0.0);
    let near_c = Vec3::new(if toward.x >= 0.0 { r[0][1] } else { r[0][0] }, if toward.y >= 0.0 { r[1][1] } else { r[1][0] }, zfloor);
    if a.camera.as_ref().and_then(|c| c.distance).is_none() {
        let mut pts = vec![];
        for (x, y, z) in [(lo.x, lo.y, lo.z), (hi.x, lo.y, lo.z), (hi.x, hi.y, lo.z), (lo.x, hi.y, lo.z), (lo.x, lo.y, hi.z), (hi.x, lo.y, hi.z), (hi.x, hi.y, hi.z), (lo.x, hi.y, hi.z)] {
            pts.push(Vec3::new(x, y, z));
        }
        if floor_on {
            for (i, j) in [(0, 1), (1, 1), (1, 0), (0, 0)] {
                pts.push(Vec3::new(r[0][i], r[1][j], zfloor));
            }
        }
        fit_labelled(&mut cam0, &pts, near_c, if labels { 72.0 } else { 0.0 }, rect);
    }

    let nt_for = |sw: f64| ((seg as f64 * sw / std::f64::consts::TAU).ceil() as usize).max(4);
    let highlight = a.highlight.unwrap_or(true);
    let rh = rho_h(axis, &prof);
    let build = |sw: f64| -> Scene3d {
        let mut sc = Scene3d::new(cam0.key_light(), flat);
        if floor_on {
            add_floor(&mut sc, r, zfloor);
        } else if !flat {
            sc.floor_z = Some(zfloor);
        }
        if a.axes.unwrap_or(true) {
            let names: Vec<String> = if axis == Axis::Y { vec!["x".into(), "z".into(), "y".into()] } else { vec![] };
            add_axes(&mut sc, r, &names);
        }
        let nt = nt_for(sw);
        let mut m = Mesh::new(
            match &inner {
                Some((_, gp)) => washer_faces(&prof, gp, sw, nt),
                None => revolve_faces(axis, &prof, sw, nt),
            },
            colour,
        );
        m.cull = Cull::Back;
        sc.add_mesh(m);
        if highlight {
            // one polygon for the disc (no seams under the translucent fill); shells are a ring of quads
            let faces = match axis {
                Axis::X if inner.is_some() => {
                    let g0 = inner.as_ref().map_or(0.0, |(g, _)| g.eval(&[("x", x0)]).unwrap_or(0.0).abs());
                    ribbon(axis, &[(g0, x0), (f0.abs(), x0)], 0.0, sw, nt, (0.0, 1.0), false)
                }
                Axis::X => {
                    let mut pts = vec![axis.map(0.0, x0, 0.0)];
                    pts.extend((0..=nt).map(|k| axis.map(f0.abs(), x0, sw * k as f64 / nt as f64)));
                    let mut f = Face::new(pts);
                    f.outline = false;
                    vec![f]
                }
                Axis::Y => ribbon(axis, &[(x0, 0.0), (x0, f0)], 0.0, sw, nt, (1.0, 0.0), false),
            };
            let mut hm = Mesh::new(faces, GOLD);
            hm.cull = Cull::None;
            hm.opacity = 0.62;
            hm.shadow = false;
            hm.bias = -500.0;
            sc.add_mesh(hm);
            let mut c = Polyline::new(rh.iter().map(|(rho, h)| axis.map(*rho, *h, 0.0)).collect(), GOLD, 4.0);
            c.bias = -0.15 * rad;
            sc.add_polyline(c);
            if let Some((_, gp)) = &inner {
                let mut c = Polyline::new(rho_h(axis, gp).iter().map(|(rho, h)| axis.map(*rho, *h, 0.0)).collect(), [0xff, 0x9f, 0x6b], 4.0);
                c.bias = -0.15 * rad;
                sc.add_polyline(c);
            }
        }
        if labels {
            let anchor = near_c;
            let (name, detail) = match axis {
                Axis::X if inner.is_some() => {
                    let g0 = inner.as_ref().map_or(0.0, |(g, _)| g.eval(&[("x", x0)]).unwrap_or(0.0));
                    ("Washer method", format!("washer at x = {}: outer R = {}, inner r = {}", trim(x0), trim(f0.abs()), trim(g0.abs())))
                }
                Axis::X => ("Disc method", format!("disc at x = {}: radius f = {}", trim(x0), trim(f0.abs()))),
                Axis::Y => ("Shell method", format!("shell at x = {}: height f = {}", trim(x0), trim(f0))),
            };
            for (j, (t, c, size)) in [(vol.label.clone(), WHITE, 24.0), (format!("{name}, {detail}"), GREY, 19.0)].into_iter().enumerate() {
                let mut lb = Label::new(anchor, &t, c);
                lb.size = size;
                lb.dy = 34.0 + 30.0 * j as f64;
                lb.bias = -1000.0;
                sc.add_label(lb);
            }
        }
        sc
    };

    let start = a.begin.unwrap_or_else(|| super::physics::default_start(s.doc(), None));
    if !(start.is_finite() && start >= 0.0) {
        return Err("begin must be a time >= 0".into());
    }
    let (scenes, fps, delay): (Vec<Scene3d>, f64, f64) = match &a.animate {
        None => (vec![build(sweep)], 10.0, 0.0),
        Some(an) => {
            let n = an.frames.unwrap_or(12);
            if !(0.5..=30.0).contains(&an.duration) || !(2..=24).contains(&n) {
                return Err("animate: duration 0.5 to 30 seconds and frames 2 to 24".into());
            }
            if n * nx * nt_for(sweep) > 80000 {
                return Err("too many objects for the animation: lower `frames`, `resolution` or `segments`".into());
            }
            ((0..n).map(|j| build(sweep * (j + 1) as f64 / n as f64)).collect(), (n as f64 - 1.0) / an.duration, 0.6)
        }
    };
    let views: Vec<(&Scene3d, &Camera)> = scenes.iter().map(|sc| (sc, &cam0)).collect();
    let nframes = views.len();
    let (groups, count, end) = s.edit(|d| {
        super::physics::fresh_check(d, &base)?;
        if !flat {
            put_backdrop(d, &format!("{base}_bg"))?;
        }
        emit_views(d, &base, &views, start, start + delay, fps)
    })?;
    let mut out = Outcome::new(format!("revolve `{base}`: {}, {count} objects in {nframes} view(s)", vol.label));
    out.created = groups.iter().cloned().chain((!flat).then(|| format!("{base}_bg"))).collect();
    out.data = json!({
        "expr": a.expr, "axis": if axis == Axis::X { "x" } else { "y" }, "method": if inner.is_some() { "washer" } else if axis == Axis::X { "disc" } else { "shell" }, "inner": a.inner,
        "volume": vol.exact.unwrap_or(vol.numeric), "volume_numeric": vol.numeric, "volume_exact": vol.exact, "volume_text": vol.text,
        "cas_check": vol.cas_ok, "label": vol.label, "sweep": sweep, "r_max": rmax,
        "frames": nframes, "objects": count, "groups": groups,
        "camera": {"azimuth": cam0.azimuth_deg, "elevation": cam0.elevation_deg, "distance": cam0.distance},
        "start": start, "end": (end * 1000.0).round() / 1000.0,
    });
    Ok(out)
}
