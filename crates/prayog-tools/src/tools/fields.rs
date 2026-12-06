//! Tier 2 `vector_field` and `phase_portrait` (toolset graph): 2D vector fields F = (P, Q) with streamlines and
//! divergence / curl hints, and autonomous planar ODEs x' = f, y' = g with trajectories, nullclines and classified
//! equilibria. Built ONLY by calling tier-1 tools (`shape_arrow`, `shape_polyline`, `shape_point`, `text_add`,
//! `group_create`). The numerics are plain pure functions (`streamline`, `div_curl`, `jacobian`, `find_equilibria`,
//! `classify`, `arrow_grid`) so other tools (physics) can reuse them.
use super::build::*;
use super::graph_field::{axes_of, numeric, xy_expr};
use super::linear::{style_json, want_id};
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::{call_nested, ToolDef};
use crate::scene::{find_object, kind_of};
use crate::session::Session;
use crate::tool;
use serde_json::{json, Map, Value};

// ---------------------------------------------------------------- pure numerics

/// A planar vector field; None where it is undefined.
pub type VecF<'a> = &'a dyn Fn(f64, f64) -> Option<[f64; 2]>;

/// Divergence and curl (scalar z component) of `f` at (x, y) by central differences.
pub fn div_curl(f: VecF, x: f64, y: f64) -> Option<(f64, f64)> {
    let h = 1e-5 * 1f64.max(x.abs()).max(y.abs());
    let (xp, xm, yp, ym) = (f(x + h, y)?, f(x - h, y)?, f(x, y + h)?, f(x, y - h)?);
    let (dpdx, dqdx) = ((xp[0] - xm[0]) / (2.0 * h), (xp[1] - xm[1]) / (2.0 * h));
    let (dpdy, dqdy) = ((yp[0] - ym[0]) / (2.0 * h), (yp[1] - ym[1]) / (2.0 * h));
    Some((dpdx + dqdy, dqdx - dpdy))
}

/// The Jacobian [[dP/dx, dP/dy], [dQ/dx, dQ/dy]] at (x, y) by central differences.
pub fn jacobian(f: VecF, x: f64, y: f64) -> Option<[[f64; 2]; 2]> {
    let h = 1e-5 * 1f64.max(x.abs()).max(y.abs());
    let (xp, xm, yp, ym) = (f(x + h, y)?, f(x - h, y)?, f(x, y + h)?, f(x, y - h)?);
    Some([
        [(xp[0] - xm[0]) / (2.0 * h), (yp[0] - ym[0]) / (2.0 * h)],
        [(xp[1] - xm[1]) / (2.0 * h), (yp[1] - ym[1]) / (2.0 * h)],
    ])
}

fn inside(p: [f64; 2], xr: [f64; 2], yr: [f64; 2]) -> bool {
    p[0] >= xr[0] && p[0] <= xr[1] && p[1] >= yr[0] && p[1] <= yr[1]
}

/// One RK4 step of the unit-speed direction field F/|F| (so `h` is arc length). None where F is undefined or zero.
fn rk4_unit(f: VecF, p: [f64; 2], h: f64) -> Option<[f64; 2]> {
    let u = |q: [f64; 2]| -> Option<[f64; 2]> {
        let v = f(q[0], q[1])?;
        let m = v[0].hypot(v[1]);
        (m.is_finite() && m > 1e-12).then(|| [v[0] / m, v[1] / m])
    };
    let k1 = u(p)?;
    let k2 = u([p[0] + h / 2.0 * k1[0], p[1] + h / 2.0 * k1[1]])?;
    let k3 = u([p[0] + h / 2.0 * k2[0], p[1] + h / 2.0 * k2[1]])?;
    let k4 = u([p[0] + h * k3[0], p[1] + h * k3[1]])?;
    Some([p[0] + h / 6.0 * (k1[0] + 2.0 * k2[0] + 2.0 * k3[0] + k4[0]), p[1] + h / 6.0 * (k1[1] + 2.0 * k2[1] + 2.0 * k3[1] + k4[1])])
}

/// The integral curve of `f` through `seed`, by RK4 with arc-length step `step`, at most `max_steps` steps, in direction
/// `dir` (+1 along the field, -1 against it). Starts with the seed; stops at the axes boundary (the last point is on
/// it), at a point where the field vanishes or is undefined.
pub fn streamline(f: VecF, seed: [f64; 2], dir: f64, step: f64, max_steps: usize, xr: [f64; 2], yr: [f64; 2]) -> Vec<[f64; 2]> {
    let mut pts = vec![seed];
    let mut p = seed;
    for _ in 0..max_steps {
        let Some(q) = rk4_unit(f, p, step * dir) else { break };
        if !(q[0].is_finite() && q[1].is_finite()) {
            break;
        }
        if !inside(q, xr, yr) {
            // clip to the boundary along the step
            let mut t = 1.0f64;
            for (k, r) in [(0, xr), (1, yr)] {
                let d = q[k] - p[k];
                if q[k] < r[0] && d != 0.0 {
                    t = t.min((r[0] - p[k]) / d);
                }
                if q[k] > r[1] && d != 0.0 {
                    t = t.min((r[1] - p[k]) / d);
                }
            }
            pts.push([(p[0] + t * (q[0] - p[0])).clamp(xr[0], xr[1]), (p[1] + t * (q[1] - p[1])).clamp(yr[0], yr[1])]);
            break;
        }
        pts.push(q);
        p = q;
    }
    pts
}

/// A trajectory through `seed`: backward part (reversed) then forward part; ends in the forward direction.
pub fn trajectory(f: VecF, seed: [f64; 2], backward: bool, step: f64, max_steps: usize, xr: [f64; 2], yr: [f64; 2]) -> Vec<[f64; 2]> {
    let fwd = streamline(f, seed, 1.0, step, max_steps, xr, yr);
    if !backward {
        return fwd;
    }
    let mut back = streamline(f, seed, -1.0, step, max_steps, xr, yr);
    back.reverse();
    back.pop();
    back.extend(fwd);
    back
}

/// An equilibrium of x' = f(x, y), y' = g(x, y) with its linearisation.
#[derive(Debug, Clone)]
pub struct Equilibrium {
    pub x: f64,
    pub y: f64,
    pub kind: &'static str,
    pub trace: f64,
    pub det: f64,
}

/// saddle | centre | stable/unstable node | stable/unstable spiral | degenerate, from the Jacobian trace and determinant.
pub fn classify(trace: f64, det: f64) -> &'static str {
    if det.abs() < 1e-9 {
        "degenerate"
    } else if det < 0.0 {
        "saddle"
    } else if trace.abs() < 1e-6 * (1.0 + det) {
        "centre"
    } else if trace * trace - 4.0 * det >= 0.0 {
        if trace < 0.0 { "stable node" } else { "unstable node" }
    } else if trace < 0.0 {
        "stable spiral"
    } else {
        "unstable spiral"
    }
}

fn clean(v: f64) -> f64 {
    let r = (v * 1e9).round() / 1e9;
    if r == 0.0 { 0.0 } else { r }
}

/// Zeros of `f` inside the axes: Newton's method from a grid of starting points, deduplicated, classified.
pub fn find_equilibria(f: VecF, xr: [f64; 2], yr: [f64; 2]) -> Vec<Equilibrium> {
    let (sx, sy) = (xr[1] - xr[0], yr[1] - yr[0]);
    let tol = 1e-6 * sx.max(sy);
    let mut found: Vec<[f64; 2]> = vec![];
    let n = 12;
    for j in 0..n {
        for i in 0..n {
            let mut p = [xr[0] + sx * (i as f64 + 0.5 + 0.013) / n as f64, yr[0] + sy * (j as f64 + 0.5 + 0.027) / n as f64];
            let mut ok = false;
            for _ in 0..60 {
                let (Some(v), Some(jm)) = (f(p[0], p[1]), jacobian(f, p[0], p[1])) else { break };
                if v[0].hypot(v[1]) < 1e-11 {
                    ok = true;
                    break;
                }
                let det = jm[0][0] * jm[1][1] - jm[0][1] * jm[1][0];
                if det.abs() < 1e-14 {
                    break;
                }
                let dx = -(jm[1][1] * v[0] - jm[0][1] * v[1]) / det;
                let dy = -(-jm[1][0] * v[0] + jm[0][0] * v[1]) / det;
                p = [p[0] + dx, p[1] + dy];
                if !(p[0].is_finite() && p[1].is_finite()) || p[0].abs() > 1e6 || p[1].abs() > 1e6 {
                    break;
                }
            }
            let pad = 1e-9 * sx.max(sy);
            if ok && p[0] >= xr[0] - pad && p[0] <= xr[1] + pad && p[1] >= yr[0] - pad && p[1] <= yr[1] + pad && !found.iter().any(|q| (q[0] - p[0]).hypot(q[1] - p[1]) < tol) {
                found.push(p);
            }
        }
    }
    found.sort_by(|a, b| a[0].partial_cmp(&b[0]).unwrap().then(a[1].partial_cmp(&b[1]).unwrap()));
    found.truncate(40);
    found
        .into_iter()
        .filter_map(|p| {
            let jm = jacobian(f, p[0], p[1])?;
            let (tr, det) = (clean(jm[0][0] + jm[1][1]), clean(jm[0][0] * jm[1][1] - jm[0][1] * jm[1][0]));
            Some(Equilibrium { x: clean(p[0]), y: clean(p[1]), kind: classify(tr, det), trace: tr, det })
        })
        .collect()
}

/// One arrow of a sampled field, in math coordinates.
#[derive(Debug, Clone)]
pub struct ArrowSeg {
    pub from: [f64; 2],
    pub to: [f64; 2],
    pub mag: f64,
}

/// Arrows on a `cols`-wide grid (rows follow the aspect of `rect_px`), centred on the cell centres. `normalize`: every
/// arrow has the same length; otherwise length is proportional to |F| (the longest fills 85% of a cell). Directions are
/// those seen on screen (`rect_px` = [w, h] of the axes box). Also returns the largest |F|.
pub fn arrow_grid(f: VecF, xr: [f64; 2], yr: [f64; 2], rect_px: [f64; 2], cols: usize, normalize: bool, scale: f64) -> (Vec<ArrowSeg>, f64) {
    let cols = cols.max(2);
    let rows = ((cols as f64 * rect_px[1] / rect_px[0]).round() as usize).clamp(2, 40);
    let (sx, sy) = (rect_px[0] / (xr[1] - xr[0]), rect_px[1] / (yr[1] - yr[0]));
    let cell = (rect_px[0] / cols as f64).min(rect_px[1] / rows as f64);
    let mut raw = vec![];
    for j in 0..rows {
        for i in 0..cols {
            let c = [xr[0] + (i as f64 + 0.5) * (xr[1] - xr[0]) / cols as f64, yr[0] + (j as f64 + 0.5) * (yr[1] - yr[0]) / rows as f64];
            if let Some(v) = f(c[0], c[1]).filter(|v| v[0].is_finite() && v[1].is_finite()) {
                raw.push((c, v, v[0].hypot(v[1])));
            }
        }
    }
    let maxm = raw.iter().map(|r| r.2).fold(0.0, f64::max);
    let mut out = vec![];
    for (c, v, m) in raw {
        if m < 1e-12 || maxm <= 0.0 {
            continue;
        }
        let len_px = if normalize { 0.75 * cell } else { 0.85 * cell * m / maxm } * scale;
        if len_px < 4.0 {
            continue;
        }
        let (ux, uy) = (v[0] * sx, v[1] * sy);
        let k = ux.hypot(uy);
        let (dx, dy) = (ux / k * len_px / sx, uy / k * len_px / sy);
        out.push(ArrowSeg { from: [c[0] - dx / 2.0, c[1] - dy / 2.0], to: [c[0] + dx / 2.0, c[1] + dy / 2.0], mag: m });
    }
    (out, maxm)
}

// ---------------------------------------------------------------- args

shape_args!(
    VectorFieldArgs {
        /// The axes to draw on.
        axes: String,
        /// P(x, y): the x component, an expression in `x`, `y` and variables.
        p: String,
        /// Q(x, y): the y component.
        q: String,
        /// Arrows across the axes (default 12, 0..=30; 0 draws no arrow grid, e.g. streamlines only); rows follow the aspect ratio.
        density: Option<u32>,
        /// true: all arrows the same length (direction only). Default false: length proportional to |F|.
        normalize: Option<bool>,
        /// Multiplier on the arrow length (default 1).
        scale: Option<f64>,
        /// true: colour each arrow from blue (small |F|) to orange (large |F|).
        color_by_magnitude: Option<bool>,
        /// Streamline seeds `[x, y]` (inside the axes): each is integrated (RK4) and clipped to the axes, with an arrowhead.
        seeds: Option<Vec<[f64; 2]>>,
        /// Maximum RK4 steps per streamline (default 400, 1..=3000).
        steps: Option<u32>,
        /// Arc length of one step in axes units (default 1/250 of the axes diagonal).
        step: Option<f64>,
        /// true: also integrate backwards from each seed.
        backward: Option<bool>,
        /// "div" and/or "curl": numeric divergence / curl (central differences) at the `probe` points, marked and labelled.
        hints: Option<Vec<String>>,
        /// Points `[x, y]` where the hints are evaluated.
        probe: Option<Vec<[f64; 2]>>,
    }
);

shape_args!(
    PhasePortraitArgs {
        /// The axes to draw on.
        axes: String,
        /// x' = f(x, y): an expression in `x`, `y` and variables.
        f: String,
        /// y' = g(x, y).
        g: String,
        /// Trajectory start points `[x, y]` (inside the axes), integrated (RK4, arc-length steps) and clipped, with an arrowhead.
        seeds: Option<Vec<[f64; 2]>>,
        /// Also integrate backwards in time from each seed (default false).
        backward: Option<bool>,
        /// Maximum RK4 steps per trajectory (default 600, 1..=3000).
        steps: Option<u32>,
        /// Arc length of one step in axes units (default 1/250 of the axes diagonal).
        step: Option<f64>,
        /// Draw the nullclines f = 0 and g = 0 (default true).
        nullclines: Option<bool>,
        /// Mark the equilibria with dots (default true; they are always returned in `data`).
        equilibria: Option<bool>,
        /// Label each equilibrium with its type (default true).
        labels: Option<bool>,
        /// Faint normalised direction arrows in the background: arrows across the axes (0..=30, default none).
        arrows: Option<u32>,
        /// Grid cells per axis for the nullcline contours (default 160, 20..=400).
        density: Option<u32>,
    }
);

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!("vector_field", "graph", 2, "A 2D vector field F = (P(x,y), Q(x,y)) on existing axes: arrows on a grid (density; length proportional to |F| or normalize:true; color_by_magnitude), streamlines from `seeds` (RK4, clipped to the axes, arrowhead; backward:true also goes back) and hints:[\"div\",\"curl\"] at `probe` points (central differences, marked and labelled). P, Q may use variables. Ids: <id>_a<k> arrows, <id>_s<k> streamlines, <id>_p<k> / <id>_h<k> probe marker / label; the whole field is group <id>. Returns streamlines, probes [{x,y,div,curl}] and max_magnitude in `data`.", VectorFieldArgs, r#"{"axes":"ax1","p":"-y","q":"x","seeds":[[1,0]],"hints":["div","curl"],"probe":[[1,1]]}"#, vector_field),
        tool!("phase_portrait", "graph", 2, "Phase portrait of the autonomous system x' = f(x,y), y' = g(x,y) on existing axes: trajectories from `seeds` (RK4, forward, backward optional, clipped), nullclines f=0 and g=0 (distinct colours), equilibria found numerically (Newton from a grid, deduplicated) drawn as dots, labelled and classified (saddle / centre / stable|unstable node / stable|unstable spiral) from the Jacobian trace and determinant, optional faint direction `arrows`. Ids: <id>_t<k> trajectories, <id>_nf<k> / <id>_ng<k> nullclines, <id>_e<k> / <id>_el<k> equilibrium dot / label, <id>_a<k> arrows; the whole portrait is group <id>. Returns equilibria [{x,y,type,trace,det}] in `data`.", PhasePortraitArgs, r#"{"axes":"ax1","f":"y","g":"x - x^3","seeds":[[0.5,0.5]]}"#, phase_portrait),
    ]
}

// ---------------------------------------------------------------- shared drawing

fn rect_of(s: &Session, axes: &str) -> Result<[f64; 2]> {
    let o = find_object(s.scene(), axes).ok_or_else(|| ToolError(format!("no axes `{axes}`")))?;
    if kind_of(o) != "axes" {
        return Err(ToolError(format!("`{axes}` is not axes")));
    }
    let r = o.get("rect").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_f64).collect::<Vec<_>>()).unwrap_or_default();
    Ok(if r.len() == 4 && r[2] > 0.0 && r[3] > 0.0 { [r[2], r[3]] } else { [600.0, 600.0] })
}

fn hex_lerp(t: f64) -> String {
    let (a, b) = ([0x58u8, 0xc4, 0xdd], [0xff, 0x8c, 0x42]);
    let c = |i: usize| (a[i] as f64 + (b[i] as f64 - a[i] as f64) * t.clamp(0.0, 1.0)).round() as u8;
    format!("#{:02x}{:02x}{:02x}", c(0), c(1), c(2))
}

fn pt(p: [f64; 2]) -> Value {
    json!([n(p[0]), n(p[1])].iter().map(|t| t.parse::<f64>().unwrap_or(0.0)).collect::<Vec<_>>())
}

/// Calls a tier-1 tool with the wanted id and records it in `ids`.
struct Maker<'a> {
    caller: &'a str,
    ids: Vec<String>,
}
impl Maker<'_> {
    fn make(&mut self, s: &mut Session, tool: &str, id: String, mut args: Value) -> Result<()> {
        args["id"] = json!(id);
        call_nested(s, self.caller, tool, args)?;
        self.ids.push(id);
        Ok(())
    }
}

fn check_points(name: &str, v: &Option<Vec<[f64; 2]>>, xr: [f64; 2], yr: [f64; 2]) -> Result<()> {
    for p in v.iter().flatten() {
        if !inside(*p, xr, yr) {
            return Err(ToolError(format!("{name} point ({}, {}) is outside the axes (x {}..{}, y {}..{})", n(p[0]), n(p[1]), n(xr[0]), n(xr[1]), n(yr[0]), n(yr[1]))));
        }
    }
    Ok(())
}

fn step_of(step: Option<f64>, xr: [f64; 2], yr: [f64; 2]) -> Result<f64> {
    let diag = (xr[1] - xr[0]).hypot(yr[1] - yr[0]);
    match step {
        Some(h) if !(h.is_finite() && h > 0.0) => Err("step must be a positive number".into()),
        Some(h) => Ok(h),
        None => Ok(diag / 250.0),
    }
}

type ScalarRef<'a> = &'a dyn Fn(f64, f64) -> Option<f64>;
type Scalar = Box<dyn Fn(f64, f64) -> Option<f64>>;

fn pair(a: &str, b: &str, d: &crate::session::Doc) -> Result<(Scalar, Scalar, String, String)> {
    let (ea, eb) = (xy_expr(a, d)?, xy_expr(b, d)?);
    let (fa, fb) = (numeric(d, &ea)?, numeric(d, &eb)?);
    Ok((Box::new(fa), Box::new(fb), ea, eb))
}

// mirrors the drawing parameters.
#[allow(clippy::too_many_arguments)]
fn emit_arrows(s: &mut Session, mk: &mut Maker, base: &str, axes: &str, segs: &[ArrowSeg], maxm: f64, mag: bool, user: &Map<String, Value>, dflt: (&str, f64, f64)) -> Result<()> {
    for (k, a) in segs.iter().enumerate() {
        let mut st = user.clone();
        st.entry("width").or_insert(json!(dflt.1));
        st.entry("opacity").or_insert(json!(dflt.2));
        if mag {
            st.insert("color".into(), json!(hex_lerp(a.mag / maxm)));
        } else {
            st.entry("color").or_insert(json!(dflt.0));
        }
        mk.make(s, "shape_arrow", format!("{base}_a{}", k + 1), json!({"from": pt(a.from), "to": pt(a.to), "space": axes, "style": st}))?;
    }
    Ok(())
}

fn finish(s: &mut Session, mk: Maker, c: &Common, base: &str, summary: String, data: Value) -> Result<Outcome> {
    if mk.ids.is_empty() {
        return Err("nothing to draw: give density > 0, seeds or probe points".into());
    }
    let mut g = json!({"ids": mk.ids, "id": base});
    if let Some(l) = &c.label {
        g["label"] = json!(l);
    }
    if let Some(gr) = &c.group {
        g["group"] = json!(gr);
    }
    if let Some(rv) = c.reveal {
        g["reveal"] = json!(rv);
    }
    let o = call_nested(s, mk.caller, "group_create", g)?;
    let mut out = Outcome::new(format!("{summary} as group `{base}`")).created(o.created);
    out.data = data;
    Ok(out)
}

// ---------------------------------------------------------------- vector_field

/// Cuts a trajectory where it first reaches the outer 0.5% band of the axes (last point interpolated onto the band's
/// edge) so the stroke and arrowhead stay inside the panel instead of sitting on its border.
fn inset_trajectory(pts: Vec<[f64; 2]>, xr: [f64; 2], yr: [f64; 2]) -> Vec<[f64; 2]> {
    let (mx, my) = ((xr[1] - xr[0]) * 0.005, (yr[1] - yr[0]) * 0.005);
    let (bx, by) = ([xr[0] + mx, xr[1] - mx], [yr[0] + my, yr[1] - my]);
    let mut out: Vec<[f64; 2]> = vec![];
    for q in pts {
        if let Some(p) = out.last().copied() {
            if !inside(q, bx, by) {
                let mut t = 1.0f64;
                for (k, r) in [(0, bx), (1, by)] {
                    let d = q[k] - p[k];
                    if d != 0.0 && q[k] < r[0] {
                        t = t.min((r[0] - p[k]) / d);
                    }
                    if d != 0.0 && q[k] > r[1] {
                        t = t.min((r[1] - p[k]) / d);
                    }
                }
                out.push([p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])]);
                break;
            }
        } else if !inside(q, bx, by) {
            break;
        }
        out.push(q);
    }
    out
}

/// Label position for a probe: tries above, below, right, left of the probe (then farther out) and takes the first
/// whose estimated text box stays inside the axes and touches no streamline; else the one with fewest samples hit.
fn label_spot(text: &str, p: [f64; 2], lines: &[Value], xr: [f64; 2], yr: [f64; 2], rect: [f64; 2]) -> ([f64; 2], &'static str) {
    let (ux, uy) = ((xr[1] - xr[0]) / rect[0], (yr[1] - yr[0]) / rect[1]);
    let (w, h) = (text.chars().count() as f64 * 0.6 * 22.0 * ux, 22.0 * uy);
    let pts: Vec<Vec<[f64; 2]>> = lines.iter().map(|l| l.as_array().map(|a| a.iter().filter_map(|q| Some([q[0].as_f64()?, q[1].as_f64()?])).collect()).unwrap_or_default()).collect();
    let hits = |x0: f64, x1: f64, y0: f64, y1: f64| -> usize {
        let mut n = 0;
        for l in &pts {
            for s in l.windows(2) {
                for k in 0..=20 {
                    let u = k as f64 / 20.0;
                    let (px, py) = (s[0][0] + u * (s[1][0] - s[0][0]), s[0][1] + u * (s[1][1] - s[0][1]));
                    if px >= x0 - ux * 4.0 && px <= x1 + ux * 4.0 && py >= y0 - uy * 4.0 && py <= y1 + uy * 4.0 {
                        n += 1;
                    }
                }
            }
        }
        n
    };
    let gap = 14.0;
    let mut best: Option<(usize, [f64; 2], &'static str)> = None;
    for far in [1.0, 2.0, 3.0] {
        let (gx, gy) = (gap * far * ux, gap * far * uy);
        let cands: [([f64; 2], &'static str); 4] = [
            ([p[0], p[1] + gy + h / 2.0], "center"),
            ([p[0], p[1] - gy - h / 2.0], "center"),
            ([p[0] + gx, p[1]], "left"),
            ([p[0] - gx, p[1]], "right"),
        ];
        for (at, al) in cands {
            let (x0, x1) = match al {
                "left" => (at[0], at[0] + w),
                "right" => (at[0] - w, at[0]),
                _ => (at[0] - w / 2.0, at[0] + w / 2.0),
            };
            let (y0, y1) = (at[1] - h / 2.0, at[1] + h / 2.0);
            if x0 < xr[0] || x1 > xr[1] || y0 < yr[0] || y1 > yr[1] {
                continue;
            }
            let n = hits(x0, x1, y0, y1);
            if n == 0 {
                return (at, al);
            }
            if best.is_none_or(|b| n < b.0) {
                best = Some((n, at, al));
            }
        }
    }
    best.map(|b| (b.1, b.2)).unwrap_or(([p[0], p[1] + (yr[1] - yr[0]) * 0.06], "center"))
}

fn vector_field(s: &mut Session, a: VectorFieldArgs) -> Result<Outcome> {
    let cols = a.density.unwrap_or(12);
    if cols > 30 {
        return Err("density must be between 0 and 30".into());
    }
    let steps = a.steps.unwrap_or(400);
    if !(1..=3000).contains(&steps) {
        return Err("steps must be between 1 and 3000".into());
    }
    if a.scale.is_some_and(|k| !(k.is_finite() && k > 0.0)) {
        return Err("scale must be a positive number".into());
    }
    for p in a.seeds.iter().chain(a.probe.iter()).flatten().flatten() {
        if !p.is_finite() {
            return Err("seeds and probe points must be finite numbers".into());
        }
    }
    let hints = a.hints.clone().unwrap_or_default();
    if let Some(h) = hints.iter().find(|h| *h != "div" && *h != "curl") {
        return Err(ToolError(format!("unknown hint `{h}` (use \"div\" and/or \"curl\")")));
    }
    if !hints.is_empty() && a.probe.as_ref().is_none_or(|p| p.is_empty()) {
        return Err("hints need `probe` points".into());
    }
    let c = a.common();
    let base = want_id(s, &c, "vf")?;
    let (xr, yr) = axes_of(s.doc(), &a.axes)?;
    check_points("seed", &a.seeds, xr, yr)?;
    check_points("probe", &a.probe, xr, yr)?;
    let rect = rect_of(s, &a.axes)?;
    let (pf, qf, pe, qe) = pair(&a.p, &a.q, s.doc())?;
    let f = move |x: f64, y: f64| Some([pf(x, y)?, qf(x, y)?]);
    let step = step_of(a.step, xr, yr)?;
    let user = style_json(&a.style);
    let mag = a.color_by_magnitude == Some(true);
    s.batch("vector_field", |s| {
        let mut mk = Maker { caller: "vector_field", ids: vec![] };
        let mut maxm = 0.0;
        let mut n_arrows = 0;
        if cols > 0 {
            let (segs, m) = arrow_grid(&f, xr, yr, rect, cols as usize, a.normalize == Some(true), a.scale.unwrap_or(1.0));
            maxm = m;
            n_arrows = segs.len();
            emit_arrows(s, &mut mk, &base, &a.axes, &segs, m, mag, &user, ("muted", 2.0, 0.9))?;
        }
        let mut lines = vec![];
        let mut drawn_lines = vec![];
        for (k, sd) in a.seeds.iter().flatten().enumerate() {
            let pts = trajectory(&f, *sd, a.backward == Some(true), step, steps as usize, xr, yr);
            if pts.len() < 2 {
                continue;
            }
            // `data` keeps the full clipped streamline; the drawn stroke stops just inside the panel edge
            let drawn = inset_trajectory(pts.clone(), xr, yr);
            drawn_lines.push(json!(drawn));
            let mut st = Map::new();
            st.insert("color".into(), json!("accent"));
            st.insert("width".into(), json!(3));
            mk.make(s, "shape_polyline", format!("{base}_s{}", k + 1), json!({"points": drawn.iter().map(|p| json!([p[0], p[1]])).collect::<Vec<_>>(), "arrow": "end", "space": a.axes, "style": st}))?;
            lines.push(json!(pts));
        }
        let mut probes = vec![];
        for (k, p) in a.probe.iter().flatten().enumerate() {
            let (dv, cu) = div_curl(&f, p[0], p[1]).ok_or_else(|| ToolError(format!("the field is undefined near probe ({}, {})", n(p[0]), n(p[1]))))?;
            let (dv, cu) = (clean(dv), clean(cu));
            probes.push(json!({"x": p[0], "y": p[1], "div": dv, "curl": cu}));
            mk.make(s, "shape_point", format!("{base}_p{}", k + 1), json!({"at": pt(*p), "space": a.axes, "radius": 6, "style": {"color": "warn"}}))?;
            if !hints.is_empty() {
                let mut parts = vec![];
                if hints.iter().any(|h| h == "div") {
                    parts.push(format!("div = {}", n(dv)));
                }
                if hints.iter().any(|h| h == "curl") {
                    parts.push(format!("curl = {}", n(cu)));
                }
                let text = parts.join(", ");
                let (at, align) = label_spot(&text, *p, &drawn_lines, xr, yr, rect);
                mk.make(s, "text_add", format!("{base}_h{}", k + 1), json!({"text": text, "at": at, "space": a.axes, "size": 22, "align": align, "style": {"color": "warn"}}))?;
            }
        }
        let summary = format!("vector field F = ({pe}, {qe}): {n_arrows} arrow(s), {} streamline(s), {} probe(s)", lines.len(), probes.len());
        finish(s, mk, &c, &base, summary, json!({"arrows": n_arrows, "streamlines": lines, "probes": probes, "max_magnitude": maxm}))
    })
}

// ---------------------------------------------------------------- phase_portrait

fn phase_portrait(s: &mut Session, a: PhasePortraitArgs) -> Result<Outcome> {
    let steps = a.steps.unwrap_or(600);
    if !(1..=3000).contains(&steps) {
        return Err("steps must be between 1 and 3000".into());
    }
    if a.arrows.is_some_and(|k| k > 30) {
        return Err("arrows must be between 0 and 30".into());
    }
    let dens = a.density.unwrap_or(160);
    if !(20..=400).contains(&dens) {
        return Err("density must be between 20 and 400".into());
    }
    for p in a.seeds.iter().flatten().flatten() {
        if !p.is_finite() {
            return Err("seeds must be finite numbers".into());
        }
    }
    let c = a.common();
    let base = want_id(s, &c, "pp")?;
    let (xr, yr) = axes_of(s.doc(), &a.axes)?;
    check_points("seed", &a.seeds, xr, yr)?;
    let rect = rect_of(s, &a.axes)?;
    let (ff, gf, fe, ge) = pair(&a.f, &a.g, s.doc())?;
    let field = move |x: f64, y: f64| Some([ff(x, y)?, gf(x, y)?]);
    let step = step_of(a.step, xr, yr)?;
    let user = style_json(&a.style);
    let eqs = find_equilibria(&field, xr, yr);
    s.batch("phase_portrait", |s| {
        let mut mk = Maker { caller: "phase_portrait", ids: vec![] };
        if let Some(k) = a.arrows.filter(|k| *k > 0) {
            let (segs, m) = arrow_grid(&field, xr, yr, rect, k as usize, true, 0.8);
            let mut faint = Map::new();
            faint.insert("color".into(), json!("muted"));
            emit_arrows(s, &mut mk, &base, &a.axes, &segs, m, false, &faint, ("muted", 1.5, 0.45))?;
        }
        let mut null_counts = [0usize; 2];
        if a.nullclines != Some(false) {
            let cells = dens as usize;
            // each nullcline is a contour of one component at level 0
            let (ff2, gf2) = (|x: f64, y: f64| field(x, y).map(|v| v[0]), |x: f64, y: f64| field(x, y).map(|v| v[1]));
            let fns: [(ScalarRef, &str, &str); 2] = [(&ff2, "nf", "a"), (&gf2, "ng", "warn")];
            for (idx, (comp, tag, col)) in fns.into_iter().enumerate() {
                let vals = prayog_core::field::grid(comp, xr, yr, cells);
                for (k, line) in prayog_core::field::contour_lines(&vals, xr, yr, cells, 0.0).iter().enumerate() {
                    if line.len() < 2 {
                        continue;
                    }
                    mk.make(s, "shape_polyline", format!("{base}_{tag}{}", k + 1), json!({"points": line.iter().map(|p| json!([p[0], p[1]])).collect::<Vec<_>>(), "space": a.axes, "style": {"color": col, "width": 2.5, "dash": "dashed"}}))?;
                    null_counts[idx] += 1;
                }
            }
        }
        let mut trajs = 0;
        for (k, sd) in a.seeds.iter().flatten().enumerate() {
            let pts = trajectory(&field, *sd, a.backward == Some(true), step, steps as usize, xr, yr);
            if pts.len() < 2 {
                continue;
            }
            let mut st = user.clone();
            st.entry("color").or_insert(json!("primary"));
            st.entry("width").or_insert(json!(3));
            mk.make(s, "shape_polyline", format!("{base}_t{}", k + 1), json!({"points": pts.iter().map(|p| json!([p[0], p[1]])).collect::<Vec<_>>(), "arrow": "end", "space": a.axes, "style": st}))?;
            trajs += 1;
        }
        if a.equilibria != Some(false) {
            for (k, e) in eqs.iter().enumerate() {
                mk.make(s, "shape_point", format!("{base}_e{}", k + 1), json!({"at": [e.x, e.y], "space": a.axes, "radius": 7, "style": {"color": "accent"}}))?;
                if a.labels != Some(false) {
                    mk.make(s, "text_add", format!("{base}_el{}", k + 1), json!({"text": e.kind, "at": [e.x, e.y + (yr[1] - yr[0]) * 0.07], "space": a.axes, "size": 22, "align": "center", "style": {"color": "accent"}}))?;
                }
            }
        }
        let summary = format!("phase portrait x' = {fe}, y' = {ge}: {} equilibri(a), {trajs} trajectori(es)", eqs.len());
        let data = json!({
            "equilibria": eqs.iter().map(|e| json!({"x": e.x, "y": e.y, "type": e.kind, "trace": e.trace, "det": e.det})).collect::<Vec<_>>(),
            "nullclines": {"f": null_counts[0], "g": null_counts[1]},
            "trajectories": trajs,
        });
        finish(s, mk, &c, &base, summary, data)
    })
}
