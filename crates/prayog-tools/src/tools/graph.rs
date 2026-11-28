//! Tier 1 graph objects: function, parametric, derivative, point_on, tangent, trace (one engine object each),
//! plus helpers the tier-2 graph tools share.
use super::build::*;
use super::shape::ArrowArg;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::scene::{find_object, kind_of};
use crate::session::{Doc, Session};
use crate::tool;
use crate::types::{check_expr, Coord};
use prayog_core::expr::Expr;
use serde_json::{json, Value};

shape_args!(
    /// y = f(x) on axes.
    GraphFunctionArgs {
        /// The axes to draw on.
        on: String,
        /// Expression in `x` and variables, e.g. "sin(x)", "x^2 - 2*x" or "a*sin(k*x)" with variables a and k
        /// (re-evaluated every frame, so tweening a or k animates the curve). Functions: sin cos tan exp ln sqrt abs
        /// sign step floor ceil sinc asin acos atan atan2(y,x) erf min(a,b) max(a,b) clamp(x,lo,hi) mod(a,b); constants pi and e.
        expr: String,
        /// Draw only this x interval (default: the whole axes). Each end is a number or an expression over variables.
        x_range: Option<[Coord; 2]>,
        /// true: an intentional helper that is never shown (for example a source for graph_trace); lint ignores it.
        helper: Option<bool>,
    }
);
shape_args!(
    GraphParametricArgs {
        on: String,
        /// x(s): expression in `s` (and variables).
        x: String,
        /// y(s).
        y: String,
        /// Interval of the parameter `s`, e.g. [0, 6.283]. Each end is a number or an expression over variables
        /// (["0", "t"] draws a curve that grows as t grows).
        s_range: [Coord; 2],
        /// none | end | both.
        arrow: Option<ArrowArg>,
    }
);
shape_args!(
    GraphDerivativeArgs {
        /// The graph (or derivative_graph) to differentiate.
        of: String,
        /// Axes to draw on (default: the same as `of`).
        on: Option<String>,
        /// Draw only this x interval; each end a number or an expression over variables.
        x_range: Option<[Coord; 2]>,
        /// true: an intentional helper that is never shown; lint ignores it.
        helper: Option<bool>,
    }
);
shape_args!(
    GraphPointOnArgs {
        /// The graph the point sits on.
        graph: String,
        /// Its x: a number or an expression over variables, e.g. "t".
        x: Coord,
        /// Dot radius (default 6).
        radius: Option<f32>,
    }
);
shape_args!(
    GraphTangentArgs {
        graph: String,
        /// Where it touches: a number or an expression over variables.
        x: Coord,
        /// Drawn length in scene units (default 220).
        length: Option<f64>,
    }
);
shape_args!(
    GraphTraceArgs {
        /// The graph (often a derivative_graph) to trace.
        graph: String,
        /// Start x (default: the left end of the axes).
        x_from: Option<Coord>,
        /// End x: a number or a variable expression (growing it draws the curve).
        x_to: Coord,
    }
);

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!("graph_function", "graph", 1, "Plot y = f(x) on axes. The formula may use variables (var_add) besides x and is re-evaluated every frame, so tweening a variable animates the curve; x_range ends may be expressions too.", GraphFunctionArgs, r#"{"on":"ax1","expr":"sin(x)","id":"sin","style":{"color":"a"},"reveal":true}"#, graph_function),
        tool!("graph_parametric", "graph", 1, "Plot a curve (x(s), y(s)) for s in a range; x and y may use variables, and so may the ends of s_range (a growing range draws the curve over time).", GraphParametricArgs, r#"{"on":"ax1","x":"cos(s)","y":"sin(s)","s_range":[0,6.283]}"#, graph_parametric),
        tool!("graph_derivative", "graph", 1, "The derivative of a graph, computed by the CAS and drawn live.", GraphDerivativeArgs, r#"{"of":"sin","on":"ax2","id":"dsin"}"#, graph_derivative),
        tool!("graph_point_on", "graph", 1, "A dot on a graph at x (a number or a variable expression, so it can move).", GraphPointOnArgs, r#"{"graph":"sin","x":"t","style":{"color":"accent"}}"#, graph_point_on),
        tool!("graph_tangent", "graph", 1, "The tangent line to a graph at x (number or variable expression).", GraphTangentArgs, r#"{"graph":"sin","x":"t","length":220}"#, graph_tangent),
        tool!("graph_trace", "graph", 1, "A curve drawn along a graph from x_from to x_to; when x_to is a variable that grows, the curve is traced out.", GraphTraceArgs, r#"{"graph":"dsin","x_to":"t"}"#, graph_trace),
    ]
}

// ---------------------------------------------------------------- shared helpers (also used by graph_plus)

/// A JSON number when `s` is one, else the expression string (what `Coord` reads).
pub fn cj(s: &str) -> Value {
    match as_num(s) {
        Some(v) => json!(v),
        None => json!(s),
    }
}

/// `a + f*(b-a)` as text, folded for numbers.
pub fn lerp_s(a: &str, b: &str, f: f64) -> String {
    match (as_num(a), as_num(b)) {
        (Some(x), Some(y)) => n(x + (y - x) * f),
        _ => format!("({a})+({})*(({b})-({a}))", n(f)),
    }
}

/// f(xs) as text: a number when `xs` is one, else the expression with `x` replaced.
pub fn fval(expr: &str, xs: &str) -> Result<String> {
    match as_num(xs) {
        Some(v) => {
            let e = Expr::parse(expr).map_err(ToolError)?;
            let mut fv = vec![];
            e.free_vars(&mut fv);
            if fv.iter().any(|f| f != "x") {
                // the graph uses variables: keep the value live instead of folding it to a number
                return Ok(crate::scene::subst_ident(expr, "x", &n(v)));
            }
            let y = e.eval(&[("x", v)]).map_err(ToolError)?;
            if y.is_finite() { Ok(n(y)) } else { Err(ToolError(format!("the function is not defined at x = {v}"))) }
        }
        None => Ok(crate::scene::subst_ident(expr, "x", xs)),
    }
}

/// The text of a graph or derivative_graph (in `x`), from the CAS.
pub fn graph_text(scene: &Value, id: &str) -> Result<String> {
    let t = crate::session::check_scene(scene).map_err(|e| ToolError(format!("scene is invalid:\n- {}", e.join("\n- "))))?;
    match t.object(id).map(|o| &o.kind) {
        Some(prayog_core::ir::Kind::Graph { .. } | prayog_core::ir::Kind::DerivativeGraph { .. }) => Ok(t.graph_expr(id).map_err(ToolError)?.simplify().to_string()),
        Some(_) => Err(ToolError(format!("`{id}` is a {}, not a graph or derivative_graph (see graph_function)", kind_of(find_object(scene, id).unwrap_or(&Value::Null))))),
        None => Err(ToolError(format!("no graph `{id}` (see object_find kind=graph)"))),
    }
}

/// The axes id a graph-like object is drawn on.
pub fn on_of(scene: &Value, id: &str) -> Result<String> {
    find_object(scene, id).and_then(|o| o.get("on")).and_then(Value::as_str).map(String::from).ok_or_else(|| ToolError(format!("`{id}` has no axes (is it a graph?)")))
}

/// [x0, x1] or [y0, y1] of an axes object.
pub fn axes_range(scene: &Value, axes: &str, key: &str) -> Result<[f64; 2]> {
    let o = find_object(scene, axes).ok_or_else(|| ToolError(format!("no axes `{axes}`")))?;
    let r = o.get(key).and_then(Value::as_array).ok_or_else(|| ToolError(format!("`{axes}` is not axes")))?;
    Ok([r.first().and_then(Value::as_f64).unwrap_or(0.0), r.get(1).and_then(Value::as_f64).unwrap_or(1.0)])
}

fn must_axes(d: &Doc, id: &str) -> Result<()> {
    match find_object(&d.scene, id) {
        Some(o) if kind_of(o) == "axes" => Ok(()),
        Some(o) => Err(ToolError(format!("`{id}` is a {}, not axes (make axes with layout_axes)", kind_of(o)))),
        None => Err(ToolError(format!("no axes `{id}` (make axes with layout_axes)"))),
    }
}

fn must_graph(d: &Doc, id: &str) -> Result<String> {
    match find_object(&d.scene, id) {
        Some(o) if matches!(kind_of(o), "graph" | "derivative_graph") => Ok(o.get("on").and_then(Value::as_str).unwrap_or("").to_string()),
        Some(o) => Err(ToolError(format!("`{id}` is a {}, not a graph (graph_function or graph_derivative make one)", kind_of(o)))),
        None => Err(ToolError(format!("no graph `{id}` (see object_find kind=graph)"))),
    }
}

/// A graph formula: `x` plus the scene's variables. Returns the trimmed text.
fn graph_expr_ok(src: &str, d: &Doc) -> Result<String> {
    let mut vs = vars(d);
    vs.push("x".into());
    check_expr(src, &vs)
}

/// A range given as two numbers or expressions over variables, checked (and ordered when both are fixed).
fn range_pair(r: &[Coord; 2], d: &Doc, what: &str) -> Result<Value> {
    let vs = vars(d);
    let (a, b) = (r[0].to_expr(&vs)?, r[1].to_expr(&vs)?);
    let fixed = |s: &str| Expr::parse(s).ok().and_then(|e| e.eval(&[]).ok());
    if let (Some(x), Some(y)) = (fixed(&a), fixed(&b)) {
        if !(x.is_finite() && y.is_finite() && x < y) {
            return Err(ToolError(format!("{what} must be [min, max] with min < max")));
        }
    }
    Ok(json!([cj(&a), cj(&b)]))
}

/// Mark `id` as a helper (an intentional hidden source object).
pub fn mark_helper(d: &mut Doc, id: &str) {
    if let Some(o) = crate::scene::find_object_mut(&mut d.scene, id).and_then(Value::as_object_mut) {
        o.insert("helper".into(), json!(true));
    }
}

fn made(d: &mut Doc, s_pal: &crate::types::Palette, c: &Common, prefix: &str, fields: Value, what: String) -> Result<Outcome> {
    let mut w = vec![];
    let id = add_object(d, s_pal, c, prefix, fields, &mut w, false)?;
    Ok(done(format!("{what} `{id}`"), vec![id], w))
}

// ---------------------------------------------------------------- tools

fn graph_function(s: &mut Session, a: GraphFunctionArgs) -> Result<Outcome> {
    let (c, pal) = (a.common(), s.palette().clone());
    s.edit(|d| {
        must_axes(d, &a.on)?;
        let expr = graph_expr_ok(&a.expr, d)?;
        let mut f = json!({"type": "graph", "on": a.on, "expr": expr});
        if let Some(r) = &a.x_range {
            f["x_range"] = range_pair(r, d, "x_range")?;
        }
        if a.helper == Some(true) {
            f["helper"] = json!(true);
        }
        made(d, &pal, &c, "gr", f, format!("graph y = {}", expr))
    })
}

fn graph_parametric(s: &mut Session, a: GraphParametricArgs) -> Result<Outcome> {
    let (c, pal) = (a.common(), s.palette().clone());
    s.edit(|d| {
        must_axes(d, &a.on)?;
        let s_range = range_pair(&a.s_range, d, "s_range")?;
        let mut vs = vars(d);
        vs.push("s".into());
        let (x, y) = (check_expr(&a.x, &vs)?, check_expr(&a.y, &vs)?);
        let mut f = json!({"type": "parametric", "on": a.on, "x": x, "y": y, "s_range": s_range});
        if let Some(ar) = a.arrow.map(|x| x.value()).filter(|v| !v.is_null()) {
            f["arrow"] = ar;
        }
        made(d, &pal, &c, "par", f, "parametric curve".into())
    })
}

fn graph_derivative(s: &mut Session, a: GraphDerivativeArgs) -> Result<Outcome> {
    let (c, pal) = (a.common(), s.palette().clone());
    s.edit(|d| {
        let from_on = must_graph(d, &a.of)?;
        let on = a.on.clone().unwrap_or(from_on);
        must_axes(d, &on)?;
        let mut f = json!({"type": "derivative_graph", "on": on, "of": a.of});
        if let Some(r) = &a.x_range {
            f["x_range"] = range_pair(r, d, "x_range")?;
        }
        if a.helper == Some(true) {
            f["helper"] = json!(true);
        }
        made(d, &pal, &c, "dg", f, format!("derivative of `{}`", a.of))
    })
}

fn graph_point_on(s: &mut Session, a: GraphPointOnArgs) -> Result<Outcome> {
    let (c, pal) = (a.common(), s.palette().clone());
    s.edit(|d| {
        let on = must_graph(d, &a.graph)?;
        let x = a.x.to_expr(&vars(d))?;
        let mut f = json!({"type": "point", "on": on, "graph": a.graph, "x": x});
        if let Some(r) = a.radius {
            f["radius"] = json!(r);
        }
        made(d, &pal, &c, "pt", f, format!("point on `{}`", a.graph))
    })
}

fn graph_tangent(s: &mut Session, a: GraphTangentArgs) -> Result<Outcome> {
    let len = a.length.unwrap_or(220.0);
    if !(len.is_finite() && len > 0.0) {
        return Err(ToolError(format!("length {len} must be > 0")));
    }
    let (c, pal) = (a.common(), s.palette().clone());
    s.edit(|d| {
        let on = must_graph(d, &a.graph)?;
        let x = a.x.to_expr(&vars(d))?;
        made(d, &pal, &c, "tan", json!({"type": "tangent", "on": on, "graph": a.graph, "x": x, "length": len}), format!("tangent to `{}`", a.graph))
    })
}

fn graph_trace(s: &mut Session, a: GraphTraceArgs) -> Result<Outcome> {
    let (c, pal) = (a.common(), s.palette().clone());
    s.edit(|d| {
        let on = must_graph(d, &a.graph)?;
        let vs = vars(d);
        let x_to = a.x_to.to_expr(&vs)?;
        let x_from = match &a.x_from {
            Some(x) => x.to_expr(&vs)?,
            None => n(axes_range(&d.scene, &on, "x_range")?[0]),
        };
        // the source graph of a trace is usually a hidden helper: tell lint so
        let hidden = !crate::scene::arr(&d.scene, "timeline").iter().any(|t| crate::scene::action_target(t) == Some(a.graph.as_str()) && crate::scene::is_reveal(t));
        if hidden {
            mark_helper(d, &a.graph);
        }
        made(d, &pal, &c, "tr", json!({"type": "trace", "on": on, "graph": a.graph, "x_from": x_from, "x_to": x_to}), format!("trace of `{}`", a.graph))
    })
}
