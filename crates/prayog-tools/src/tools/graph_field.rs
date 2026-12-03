//! Tier 1 field graphs: slope field, contour lines, implicit curve. Each is ONE engine object (`field`).
use super::build::*;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::scene::{find_object, kind_of};
use crate::session::{Doc, Session};
use crate::tool;
use crate::types::check_expr;
use prayog_core::expr::Expr;
use serde::Deserialize;
use serde_json::{json, Value};

/// A point the solution curve passes through.
#[derive(Debug, Clone, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SolutionPoint {
    pub x0: f64,
    pub y0: f64,
}
/// Where to draw gradient arrows.
#[derive(Debug, Clone, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GradientArrows {
    /// Points `[x, y]` (plain numbers) where an arrow along the gradient of f starts.
    pub at: Vec<[f64; 2]>,
}

shape_args!(
    GraphSlopeFieldArgs {
        /// The axes to draw on.
        axes: String,
        /// dy/dx as an expression in `x`, `y` and variables, e.g. "k*y" or "x - y" (variables are re-evaluated every frame).
        dy: String,
        /// Segments across the axes (default 15, 2..=60); rows follow the aspect ratio.
        density: Option<u32>,
        /// Segment length in scene units (default 70% of the grid spacing).
        length: Option<f64>,
        /// Also draw the solution curve through (x0, y0), integrated numerically (RK4) and clipped to the axes.
        solution: Option<SolutionPoint>,
    }
);
shape_args!(
    GraphContourArgs {
        axes: String,
        /// f(x, y): an expression in `x`, `y` and variables.
        f: String,
        /// The values of f to draw a contour line at.
        levels: Option<Vec<f64>>,
        /// Instead of `levels`: how many evenly spaced levels between the minimum and maximum of f on the axes (1..=30, default 7).
        count: Option<u32>,
        /// Grid cells per axis for the marching squares (default 120, 20..=400).
        density: Option<u32>,
        /// true: label each contour with its level (text objects `<id>_l0`, `<id>_l1` ...).
        labels: Option<bool>,
        /// Arrows along the gradient of f (perpendicular to the contours) at these points.
        gradient_arrows: Option<GradientArrows>,
    }
);
shape_args!(
    GraphImplicitArgs {
        axes: String,
        /// An equation in `x` and `y`, e.g. "x^2/4 + y^2 = 1".
        eq: String,
        /// Grid cells per axis (default 200, 20..=400).
        density: Option<u32>,
    }
);

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!("graph_slope_field", "graph", 1, "A slope (direction) field of y' = dy(x, y): short segments on a grid inside the axes, as ONE object. dy may use variables. Optional solution:{x0,y0} adds the solution curve through that point (RK4, clipped to the axes).", GraphSlopeFieldArgs, r#"{"axes":"ax1","dy":"x - y","solution":{"x0":0,"y0":1}}"#, graph_slope_field),
        tool!("graph_contour", "graph", 1, "Contour lines of f(x, y) (marching squares, clipped to the axes) at given levels or a count of levels, as ONE object. labels:true adds level labels; gradient_arrows:{at:[[x,y],..]} draws the gradient of f (perpendicular to the contours).", GraphContourArgs, r#"{"axes":"ax1","f":"x^2+y^2","levels":[1,4,9],"gradient_arrows":{"at":[[1,0]]}}"#, graph_contour),
        tool!("graph_implicit", "graph", 1, "An implicit curve \"lhs = rhs\" in x and y (one contour level), e.g. \"x^2/4 + y^2 = 1\", clipped to the axes.", GraphImplicitArgs, r#"{"axes":"ax1","eq":"x^2/4 + y^2 = 1"}"#, graph_implicit),
    ]
}

pub(super) fn axes_of(d: &Doc, id: &str) -> Result<([f64; 2], [f64; 2])> {
    match find_object(&d.scene, id) {
        Some(o) if kind_of(o) == "axes" => {
            let r = |k: &str| {
                let a = o.get(k).and_then(Value::as_array).cloned().unwrap_or_default();
                [a.first().and_then(Value::as_f64).unwrap_or(0.0), a.get(1).and_then(Value::as_f64).unwrap_or(1.0)]
            };
            Ok((r("x_range"), r("y_range")))
        }
        Some(o) => Err(ToolError(format!("`{id}` is a {}, not axes (make axes with layout_axes)", kind_of(o)))),
        None => Err(ToolError(format!("no axes `{id}` (make axes with layout_axes)"))),
    }
}

pub(super) fn xy_expr(src: &str, d: &Doc) -> Result<String> {
    let mut vs = vars(d);
    vs.push("x".into());
    vs.push("y".into());
    check_expr(src, &vs)
}

fn in_range(v: Option<u32>, lo: u32, hi: u32, name: &str) -> Result<()> {
    match v {
        Some(k) if !(lo..=hi).contains(&k) => Err(ToolError(format!("{name} {k} must be between {lo} and {hi}"))),
        _ => Ok(()),
    }
}

/// `f` as a numeric function with the scene's variables at their starting values.
pub(super) fn numeric(d: &Doc, src: &str) -> Result<impl Fn(f64, f64) -> Option<f64>> {
    let vals: Vec<(String, f64)> = d.scene.get("trackers").and_then(Value::as_object).map(|m| m.iter().filter_map(|(k, v)| v.as_f64().map(|x| (k.clone(), x))).collect()).unwrap_or_default();
    let refs: Vec<(&str, f64)> = vals.iter().map(|(k, v)| (k.as_str(), *v)).collect();
    let e = Expr::parse(src).map_err(ToolError)?.subst(&refs);
    Ok(move |x: f64, y: f64| e.eval(&[("x", x), ("y", y)]).ok().filter(|v| v.is_finite()))
}

fn style_fix(c: &mut Common) {
    // fills make no sense here; the object ignores them (apply_style warns), so drop silently
    if let Some(st) = &mut c.style {
        st.fill = None;
        st.fill_opacity = None;
    }
}

fn graph_slope_field(s: &mut Session, a: GraphSlopeFieldArgs) -> Result<Outcome> {
    in_range(a.density, 2, 60, "density")?;
    if a.length.is_some_and(|l| !(l.is_finite() && l > 0.0)) {
        return Err("length must be a positive number".into());
    }
    let (mut c, pal) = (a.common(), s.palette().clone());
    style_fix(&mut c);
    s.edit(|d| {
        axes_of(d, &a.axes)?;
        let dy = xy_expr(&a.dy, d)?;
        let mut f = json!({"type": "field", "on": a.axes, "mode": "slope", "expr": dy});
        if let Some(k) = a.density {
            f["density"] = json!(k);
        }
        if let Some(l) = a.length {
            f["length"] = json!(l);
        }
        let mut what = format!("slope field y' = {dy}");
        if let Some(p) = &a.solution {
            if !(p.x0.is_finite() && p.y0.is_finite()) {
                return Err(ToolError("solution x0 and y0 must be finite numbers".into()));
            }
            f["solution"] = json!([p.x0, p.y0]);
            what.push_str(&format!(" with the solution through ({}, {})", n(p.x0), n(p.y0)));
        }
        let mut w = vec![];
        let id = add_object(d, &pal, &c, "sf", f, &mut w, false)?;
        Ok(done(format!("{what} `{id}`"), vec![id], w))
    })
}

/// Evenly spaced levels strictly between the minimum and maximum of f over the axes.
fn auto_levels(f: &dyn Fn(f64, f64) -> Option<f64>, xr: [f64; 2], yr: [f64; 2], count: u32) -> Result<Vec<f64>> {
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for j in 0..=60 {
        for i in 0..=60 {
            if let Some(v) = f(xr[0] + (xr[1] - xr[0]) * i as f64 / 60.0, yr[0] + (yr[1] - yr[0]) * j as f64 / 60.0) {
                lo = lo.min(v);
                hi = hi.max(v);
            }
        }
    }
    if !(lo.is_finite() && hi.is_finite() && hi > lo) {
        return Err("f is constant or undefined on these axes, so no levels can be chosen; pass `levels`".into());
    }
    Ok((1..=count).map(|k| lo + (hi - lo) * k as f64 / (count + 1) as f64).map(|v| (v * 1e4).round() / 1e4).collect())
}

// mirrors the union of the contour and implicit tool parameters.
#[allow(clippy::too_many_arguments)]
fn contour_object(s: &mut Session, axes: &str, fsrc: &str, levels: Option<Vec<f64>>, count: Option<u32>, density: Option<u32>, mut c: Common, labels: bool, grad: Option<&GradientArrows>, what: &str) -> Result<Outcome> {
    in_range(density, 20, 400, "density")?;
    in_range(count, 1, 30, "count")?;
    style_fix(&mut c);
    let pal = s.palette().clone();
    s.edit(|d| {
        let (xr, yr) = axes_of(d, axes)?;
        let expr = xy_expr(fsrc, d)?;
        let num = numeric(d, &expr)?;
        let levels = match (levels, count) {
            (Some(_), Some(_)) => return Err("give `levels` or `count`, not both".into()),
            (Some(l), None) if l.is_empty() || l.iter().any(|v| !v.is_finite()) => return Err("levels must be a non-empty list of finite numbers".into()),
            (Some(l), None) => l,
            (None, k) => auto_levels(&num, xr, yr, k.unwrap_or(7))?,
        };
        if let Some(g) = grad {
            if g.at.iter().flatten().any(|v| !v.is_finite()) {
                return Err("gradient_arrows.at must be finite numbers".into());
            }
        }
        let mut f = json!({"type": "field", "on": axes, "mode": "contour", "expr": expr, "levels": levels});
        if let Some(k) = density {
            f["density"] = json!(k);
        }
        if let Some(g) = grad {
            f["gradient_at"] = json!(g.at);
        }
        let mut w = vec![];
        let id = add_object(d, &pal, &c, "ct", f, &mut w, false)?;
        let mut created = vec![id.clone()];
        if labels {
            let cells = density.unwrap_or(120) as usize;
            let vals = prayog_core::field::grid(&num, xr, yr, cells);
            for (k, l) in levels.iter().enumerate() {
                let lines = prayog_core::field::contour_lines(&vals, xr, yr, cells, *l);
                let Some(best) = lines.iter().max_by_key(|p| p.len()).filter(|p| p.len() >= 2) else { continue };
                let p = best[best.len() / 2];
                let lc = Common { id: Some(part_id(d, &id, &format!("l{k}"))), reveal: c.reveal, ..Default::default() };
                let t = json!({"type": "text", "text": n(*l), "on": axes, "at": [n(p[0]), n(p[1])], "size": 20, "align": "center"});
                created.push(add_object(d, &pal, &lc, "lbl", t, &mut w, false)?);
            }
        }
        Ok(done(format!("{what} `{id}` with {} level(s): {}", levels.len(), levels.iter().map(|v| n(*v)).collect::<Vec<_>>().join(", ")), created, w))
    })
}

fn graph_contour(s: &mut Session, a: GraphContourArgs) -> Result<Outcome> {
    let c = a.common();
    contour_object(s, &a.axes, &a.f, a.levels.clone(), a.count, a.density, c, a.labels == Some(true), a.gradient_arrows.as_ref(), &format!("contours of {}", a.f.trim()))
}

fn graph_implicit(s: &mut Session, a: GraphImplicitArgs) -> Result<Outcome> {
    let parts: Vec<&str> = a.eq.split('=').collect();
    if parts.len() != 2 || parts[0].trim().is_empty() || parts[1].trim().is_empty() {
        return Err("eq must look like \"lhs = rhs\" (exactly one =)".into());
    }
    let f = format!("({})-({})", parts[0].trim(), parts[1].trim());
    let c = a.common();
    contour_object(s, &a.axes, &f, Some(vec![0.0]), None, Some(a.density.unwrap_or(200)), c, false, None, &format!("implicit curve {}", a.eq.trim()))
}
