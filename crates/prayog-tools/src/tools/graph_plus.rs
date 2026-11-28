//! Tier 2 graph tools, built ONLY by calling tier-1 tools through the registry:
//! polar, secant, vline, hline, area, riemann, slope_triangle, intersections, asymptote.
use super::build::*;
use super::graph::{axes_range, cj, fval, graph_text, lerp_s, on_of};
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::{call_nested, ToolDef};
use crate::scene::find_object;
use crate::session::Session;
use crate::tool;
use crate::types::{Coord, StyleArgs};
use prayog_core::expr::Expr;
use serde::Deserialize;
use serde_json::{json, Map, Value};

shape_args!(
    GraphPolarArgs {
        on: String,
        /// r as an expression in `theta` (and variables), e.g. "1 + cos(theta)".
        r: String,
        /// [min, max] angle in radians (default [0, 2*pi]).
        theta_range: Option<[f64; 2]>,
    }
);
shape_args!(
    GraphSecantArgs {
        graph: String,
        /// The two x values (numbers or variable expressions).
        x1: Coord,
        x2: Coord,
        /// How far the line continues past each point, as a fraction of the gap (default 0.4).
        extend: Option<f64>,
    }
);
shape_args!(
    GraphVlineArgs {
        on: String,
        /// x of the line (number or variable expression).
        x: Coord,
        /// [y0, y1] extent (default: the whole axes height).
        y_range: Option<[f64; 2]>,
    }
);
shape_args!(
    GraphHlineArgs {
        on: String,
        y: Coord,
        /// [x0, x1] extent (default: the whole axes width).
        x_range: Option<[f64; 2]>,
    }
);
shape_args!(
    GraphAsymptoteArgs {
        on: String,
        /// A vertical asymptote x = value.
        x: Option<f64>,
        /// Or a horizontal asymptote y = value.
        y: Option<f64>,
    }
);
shape_args!(
    GraphAreaArgs {
        /// The upper curve.
        graph: String,
        /// The lower curve (default: the x-axis).
        other: Option<String>,
        /// Bounds: numbers or variable expressions (so the area can grow).
        from: Coord,
        to: Coord,
        /// Sample points along the curve (default 60, 4..=200).
        samples: Option<u32>,
    }
);
/// n as a count, or the name of a variable.
#[derive(Debug, Clone, Deserialize, schemars::JsonSchema)]
#[serde(untagged)]
pub enum CountArg {
    Fixed(u32),
    Var(String),
}
shape_args!(
    GraphRiemannArgs {
        graph: String,
        from: Coord,
        to: Coord,
        /// Number of rectangles, or the name of a variable (then it can be tweened; keep it between 1 and max_n).
        n: CountArg,
        /// With a variable n: how many rectangles to build (default 32). Rectangles beyond n fade out.
        max_n: Option<u32>,
        /// left (default) | right | mid: where each rectangle's height is sampled.
        mode: Option<String>,
    }
);
shape_args!(
    GraphSlopeTriangleArgs {
        graph: String,
        /// Where the triangle starts (number or variable expression).
        x: Coord,
        /// Its width (default 1; number or variable expression).
        dx: Option<Coord>,
    }
);
shape_args!(
    GraphTangentTriangleArgs {
        graph: String,
        /// Where the tangent touches the graph (number or variable expression; the triangle follows when it moves).
        x: Coord,
        /// Horizontal leg along the tangent (default 1; number or variable expression).
        run: Option<Coord>,
        /// true: add live "run = ..." and "rise = ..." labels (ids `<id>_run`, `<id>_rise`).
        labels: Option<bool>,
    }
);
shape_args!(
    GraphIntersectionsArgs {
        /// Two graphs (or derivative graphs) on the same axes.
        a: String,
        b: String,
        /// Search this x interval (default: the axes width).
        x_range: Option<[f64; 2]>,
        /// Mark each intersection with a point (default true).
        mark: Option<bool>,
    }
);

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!("graph_polar", "graph", 2, "A polar curve r(theta), drawn as a parametric curve.", GraphPolarArgs, r#"{"on":"ax1","r":"1+cos(theta)"}"#, graph_polar),
        tool!("graph_secant", "graph", 2, "The line through two points of a graph (x values may be variables, so it can slide toward a tangent).", GraphSecantArgs, r#"{"graph":"sin","x1":0.5,"x2":"t"}"#, graph_secant),
        tool!("graph_vline", "graph", 2, "A dashed vertical line at x on axes.", GraphVlineArgs, r#"{"on":"ax1","x":2}"#, graph_vline),
        tool!("graph_hline", "graph", 2, "A dashed horizontal line at y on axes.", GraphHlineArgs, r#"{"on":"ax1","y":1}"#, graph_hline),
        tool!("graph_area", "graph", 2, "A filled area under a curve, or between two curves, from a to b (bounds may be variables).", GraphAreaArgs, r#"{"graph":"f","from":0,"to":"b"}"#, graph_area),
        tool!("graph_riemann", "graph", 2, "Riemann rectangles under a graph: n fixed, or a variable n that can be tweened (left, right or mid sums).", GraphRiemannArgs, r#"{"graph":"f","from":0,"to":3,"n":8,"mode":"mid"}"#, graph_riemann),
        tool!("graph_slope_triangle", "graph", 2, "The rise-over-run triangle on a graph starting at x with width dx.", GraphSlopeTriangleArgs, r#"{"graph":"sin","x":"t","dx":0.5}"#, graph_slope_triangle),
        tool!("graph_tangent_triangle", "graph", 2, "Slope triangle along the TANGENT of a graph at x (run dx, rise = f'(x)*dx), attached: it follows when x is a variable. labels:true adds live run/rise readouts.", GraphTangentTriangleArgs, r#"{"graph":"f","x":"X","run":0.5,"labels":true}"#, graph_tangent_triangle),
        tool!("graph_intersections", "graph", 2, "Find where two graphs cross (numeric) and mark the points. Returns the coordinates.", GraphIntersectionsArgs, r#"{"a":"f","b":"g"}"#, graph_intersections),
        tool!("graph_asymptote", "graph", 2, "A dashed asymptote: vertical at x or horizontal at y.", GraphAsymptoteArgs, r#"{"on":"ax1","x":0}"#, graph_asymptote),
    ]
}

fn style_json(st: &Option<StyleArgs>) -> Map<String, Value> {
    match st.as_ref().map(serde_json::to_value) {
        Some(Ok(Value::Object(m))) => m.into_iter().filter(|(_, v)| !v.is_null()).collect(),
        _ => Map::new(),
    }
}

fn pass(c: &Common, tool_args: &mut Value) {
    if let Some(i) = &c.id {
        tool_args["id"] = json!(i);
    }
    if let Some(l) = &c.label {
        tool_args["label"] = json!(l);
    }
    if let Some(g) = &c.group {
        tool_args["group"] = json!(g);
    }
    if let Some(r) = c.reveal {
        tool_args["reveal"] = json!(r);
    }
}

fn wrap(caller: &str, summary: String, o: Outcome) -> Outcome {
    let _ = caller;
    Outcome::new(summary).created(o.created).changed(o.changed).warnings(o.warnings).data(o.data)
}

fn graph_polar(s: &mut Session, a: GraphPolarArgs) -> Result<Outcome> {
    let r = crate::scene::subst_ident(&a.r, "theta", "s");
    let range = a.theta_range.unwrap_or([0.0, std::f64::consts::TAU]);
    let c = a.common();
    let mut args = json!({"on": a.on, "x": format!("({r})*cos(s)"), "y": format!("({r})*sin(s)"), "s_range": range, "style": a.style});
    pass(&c, &mut args);
    let o = call_nested(s, "graph_polar", "graph_parametric", args)?;
    Ok(wrap("graph_polar", format!("polar curve r = {}", a.r.trim()), o))
}

fn dashed(st: &Option<StyleArgs>, default_color: &str) -> Value {
    let mut m = style_json(st);
    m.entry("dash").or_insert(json!("dashed"));
    m.entry("color").or_insert(json!(default_color));
    Value::Object(m)
}

fn graph_secant(s: &mut Session, a: GraphSecantArgs) -> Result<Outcome> {
    let text = graph_text(s.scene(), &a.graph)?;
    let on = on_of(s.scene(), &a.graph)?;
    let vs = crate::scene::var_names(s.scene());
    let (x1, x2) = (a.x1.to_expr(&vs)?, a.x2.to_expr(&vs)?);
    let (y1, y2) = (fval(&text, &x1)?, fval(&text, &x2)?);
    let e = a.extend.unwrap_or(0.4);
    let pt = |k: f64| json!([cj(&lerp_s(&x1, &x2, k)), cj(&lerp_s(&y1, &y2, k))]);
    let c = a.common();
    let mut args = json!({"from": pt(-e), "to": pt(1.0 + e), "space": on, "style": a.style});
    pass(&c, &mut args);
    let o = call_nested(s, "graph_secant", "shape_segment", args)?;
    Ok(wrap("graph_secant", format!("secant of `{}` between x = {x1} and {x2}", a.graph), o))
}

fn graph_vline(s: &mut Session, a: GraphVlineArgs) -> Result<Outcome> {
    let vs = crate::scene::var_names(s.scene());
    let x = a.x.to_expr(&vs)?;
    let r = match a.y_range {
        Some(r) => r,
        None => axes_range(s.scene(), &a.on, "y_range")?,
    };
    let c = a.common();
    let mut args = json!({"from": [cj(&x), r[0]], "to": [cj(&x), r[1]], "space": a.on, "style": dashed(&a.style, "muted")});
    pass(&c, &mut args);
    let o = call_nested(s, "graph_vline", "shape_segment", args)?;
    Ok(wrap("graph_vline", format!("vertical line x = {x}"), o))
}

fn graph_hline(s: &mut Session, a: GraphHlineArgs) -> Result<Outcome> {
    let vs = crate::scene::var_names(s.scene());
    let y = a.y.to_expr(&vs)?;
    let r = match a.x_range {
        Some(r) => r,
        None => axes_range(s.scene(), &a.on, "x_range")?,
    };
    let c = a.common();
    let mut args = json!({"from": [r[0], cj(&y)], "to": [r[1], cj(&y)], "space": a.on, "style": dashed(&a.style, "muted")});
    pass(&c, &mut args);
    let o = call_nested(s, "graph_hline", "shape_segment", args)?;
    Ok(wrap("graph_hline", format!("horizontal line y = {y}"), o))
}

fn graph_asymptote(s: &mut Session, a: GraphAsymptoteArgs) -> Result<Outcome> {
    let (xr, yr) = (axes_range(s.scene(), &a.on, "x_range")?, axes_range(s.scene(), &a.on, "y_range")?);
    let (from, to, what) = match (a.x, a.y) {
        (Some(x), None) => (json!([x, yr[0]]), json!([x, yr[1]]), format!("x = {}", n(x))),
        (None, Some(y)) => (json!([xr[0], y]), json!([xr[1], y]), format!("y = {}", n(y))),
        _ => return Err("give exactly one of `x` (vertical asymptote) or `y` (horizontal)".into()),
    };
    let c = a.common();
    let mut args = json!({"from": from, "to": to, "space": a.on, "style": dashed(&a.style, "warn")});
    pass(&c, &mut args);
    let o = call_nested(s, "graph_asymptote", "shape_segment", args)?;
    Ok(wrap("graph_asymptote", format!("asymptote {what}"), o))
}

fn graph_area(s: &mut Session, a: GraphAreaArgs) -> Result<Outcome> {
    let samples = a.samples.unwrap_or(60);
    if !(4..=200).contains(&samples) {
        return Err(ToolError(format!("samples {samples} must be between 4 and 200")));
    }
    let top = graph_text(s.scene(), &a.graph)?;
    let on = on_of(s.scene(), &a.graph)?;
    let bottom = match &a.other {
        Some(o) => {
            if on_of(s.scene(), o)? != on {
                return Err(ToolError(format!("`{}` and `{o}` are on different axes", a.graph)));
            }
            Some(graph_text(s.scene(), o)?)
        }
        None => None,
    };
    let vs = crate::scene::var_names(s.scene());
    let (lo, hi) = (a.from.to_expr(&vs)?, a.to.to_expr(&vs)?);
    let xs: Vec<String> = (0..=samples).map(|k| lerp_s(&lo, &hi, k as f64 / samples as f64)).collect();
    let mut pts: Vec<Value> = vec![];
    for x in &xs {
        pts.push(json!([cj(x), cj(&fval(&top, x)?)]));
    }
    for x in xs.iter().rev() {
        let y = match &bottom {
            Some(b) => fval(b, x)?,
            None => "0".to_string(),
        };
        pts.push(json!([cj(x), cj(&y)]));
    }
    let mut st = style_json(&a.style);
    let col = st.get("color").cloned().unwrap_or(json!("a"));
    st.entry("fill").or_insert(col.clone());
    st.entry("fill_opacity").or_insert(json!(0.3));
    st.entry("color").or_insert(col);
    st.entry("width").or_insert(json!(1.5));
    let c = a.common();
    let mut args = json!({"points": pts, "space": on, "style": st});
    pass(&c, &mut args);
    let o = call_nested(s, "graph_area", "shape_polygon", args)?;
    // the area stops at the edge of the axes box (the axes' `clip` switches this off for the whole axes)
    if let Some(id) = o.created.first() {
        nested_set(s, "graph_area", id, json!({"clip": true}))?;
    }
    Ok(wrap("graph_area", format!("area under `{}` from {lo} to {hi}", a.graph), o))
}

fn graph_riemann(s: &mut Session, a: GraphRiemannArgs) -> Result<Outcome> {
    let mode = a.mode.clone().unwrap_or_else(|| "left".into());
    let f = match mode.as_str() {
        "left" => 0.0,
        "mid" => 0.5,
        "right" => 1.0,
        o => return Err(ToolError(format!("unknown mode `{o}` (left, right or mid)"))),
    };
    let text = graph_text(s.scene(), &a.graph)?;
    let on = on_of(s.scene(), &a.graph)?;
    let vs = crate::scene::var_names(s.scene());
    let (lo, hi) = (a.from.to_expr(&vs)?, a.to.to_expr(&vs)?);
    let (count, nvar) = match &a.n {
        CountArg::Fixed(k) if (1..=200).contains(k) => (*k, None),
        CountArg::Fixed(k) => return Err(ToolError(format!("n = {k} must be between 1 and 200"))),
        CountArg::Var(v) => {
            if !vs.contains(v) {
                return Err(ToolError(format!("`{v}` is not a variable (known: {}); add it with var_add or give n as a number", vs.join(", "))));
            }
            let m = a.max_n.unwrap_or(32);
            if !(1..=200).contains(&m) {
                return Err(ToolError(format!("max_n {m} must be between 1 and 200")));
            }
            (m, Some(v.clone()))
        }
    };
    let mut st = style_json(&a.style);
    let col = st.get("color").cloned().unwrap_or(json!("b"));
    st.entry("fill").or_insert(col.clone());
    st.entry("fill_opacity").or_insert(json!(0.35));
    st.entry("color").or_insert(col);
    st.entry("width").or_insert(json!(1.5));
    let c = a.common();
    let gid = want_id_for(s, &c)?;
    s.batch("graph_riemann", |s| {
        let mut ids = vec![];
        let mut acc = Outcome::default();
        for i in 0..count {
            // x = lo + (i + k) * (hi - lo) / n
            let at = |k: f64| -> String {
                match (&nvar, as_num(&lo), as_num(&hi)) {
                    (None, Some(l), Some(h)) => n(l + (i as f64 + k) * (h - l) / count as f64),
                    (None, _, _) => format!("({lo})+({})*(({hi})-({lo}))/{count}", n(i as f64 + k)),
                    (Some(v), _, _) => format!("({lo})+({})*(({hi})-({lo}))/{v}", n(i as f64 + k)),
                }
            };
            // With a variable n, rectangle i = floor(n) is only partly inside [a, b]: clamp x to `hi`
            // (min(u, h) = (u + h - |u - h|) / 2) so no rectangle ever pokes past the right bound.
            let clamp = |u: String| -> String {
                if nvar.is_none() { u } else { format!("(({u})+({hi})-abs(({u})-({hi})))/2") }
            };
            let (xl, xr, xs) = (clamp(at(0.0)), clamp(at(1.0)), clamp(at(f)));
            let y = fval(&text, &xs)?;
            let rid = format!("{gid}_r{i}");
            let o = call_nested(s, "graph_riemann", "shape_polygon", json!({"id": rid, "points": [[cj(&xl), 0], [cj(&xl), cj(&y)], [cj(&xr), cj(&y)], [cj(&xr), 0]], "space": on, "style": st}))?;
            acc.warnings.extend(o.warnings.clone());
            acc.created.extend(o.created.clone());
            if let Some(v) = &nvar {
                call_nested(s, "graph_riemann", "object_set", json!({"id": rid, "fields": {"opacity": format!("{v}-{i}")}}))?;
            }
            ids.push(rid);
        }
        let mut g = json!({"ids": ids});
        pass(&Common { id: Some(gid.clone()), ..c.clone() }, &mut g);
        let o = call_nested(s, "graph_riemann", "group_create", g)?;
        acc.created.extend(o.created);
        acc.summary = format!("{mode} Riemann sum of `{}` with {} rectangles as group `{gid}`", a.graph, nvar.as_ref().map_or(count.to_string(), |v| format!("n = {v} (up to {count})")));
        Ok(acc)
    })
}

fn want_id_for(s: &Session, c: &Common) -> Result<String> {
    match &c.id {
        Some(i) => {
            crate::types::check_id(i)?;
            if find_object(s.scene(), i).is_some() {
                return Err(ToolError(format!("id `{i}` already exists (pick another, or object_delete it first)")));
            }
            Ok(i.clone())
        }
        None => Ok(crate::scene::fresh_id(s.scene(), "riemann")),
    }
}

fn graph_slope_triangle(s: &mut Session, a: GraphSlopeTriangleArgs) -> Result<Outcome> {
    let text = graph_text(s.scene(), &a.graph)?;
    let on = on_of(s.scene(), &a.graph)?;
    let vs = crate::scene::var_names(s.scene());
    let x0 = a.x.to_expr(&vs)?;
    let dx = match &a.dx {
        Some(d) => d.to_expr(&vs)?,
        None => "1".into(),
    };
    let x1 = match (as_num(&x0), as_num(&dx)) {
        (Some(p), Some(q)) => n(p + q),
        _ => format!("({x0})+({dx})"),
    };
    let (y0, y1) = (fval(&text, &x0)?, fval(&text, &x1)?);
    let mut st = style_json(&a.style);
    st.entry("color").or_insert(json!("warn"));
    st.entry("fill").or_insert(json!("warn"));
    st.entry("fill_opacity").or_insert(json!(0.25));
    let c = a.common();
    let mut args = json!({"points": [[cj(&x0), cj(&y0)], [cj(&x1), cj(&y0)], [cj(&x1), cj(&y1)]], "space": on, "style": st});
    pass(&c, &mut args);
    let o = call_nested(s, "graph_slope_triangle", "shape_polygon", args)?;
    Ok(wrap("graph_slope_triangle", format!("slope triangle on `{}` at x = {x0}", a.graph), o))
}

fn graph_tangent_triangle(s: &mut Session, a: GraphTangentTriangleArgs) -> Result<Outcome> {
    let text = graph_text(s.scene(), &a.graph)?;
    let on = on_of(s.scene(), &a.graph)?;
    let vs = crate::scene::var_names(s.scene());
    let x0 = a.x.to_expr(&vs)?;
    let run = match &a.run {
        Some(d) => d.to_expr(&vs)?,
        None => "1".into(),
    };
    let dtext = Expr::parse(&text).map_err(ToolError)?.derivative("x").simplify().to_string();
    let x1 = match (as_num(&x0), as_num(&run)) {
        (Some(p), Some(q)) => n(p + q),
        _ => format!("({x0})+({run})"),
    };
    let y0 = fval(&text, &x0)?;
    let slope = fval(&dtext, &x0)?;
    let rise = match (as_num(&slope), as_num(&run)) {
        (Some(p), Some(q)) => n(p * q),
        _ => format!("({slope})*({run})"),
    };
    let y1 = match as_num(&y0).zip(as_num(&rise)) {
        Some((p, q)) => n(p + q),
        None => format!("({y0})+({rise})"),
    };
    let mut st = style_json(&a.style);
    st.entry("color").or_insert(json!("warn"));
    st.entry("fill").or_insert(json!("warn"));
    st.entry("fill_opacity").or_insert(json!(0.25));
    let c = a.common();
    let base = c.id.clone().unwrap_or_else(|| crate::scene::fresh_id(s.scene(), "tantri"));
    let mut args = json!({"points": [[cj(&x0), cj(&y0)], [cj(&x1), cj(&y0)], [cj(&x1), cj(&y1)]], "space": on, "style": st});
    pass(&c, &mut args);
    args["id"] = json!(base);
    let mut o = call_nested(s, "graph_tangent_triangle", "shape_polygon", args)?;
    if a.labels == Some(true) {
        let xr = axes_range(s.scene(), &on, "x_range")?;
        let yr = axes_range(s.scene(), &on, "y_range")?;
        let (dxu, dyu) = ((xr[1] - xr[0]) * 0.02, (yr[1] - yr[0]) * 0.06);
        let col = st.get("color").cloned().unwrap_or(json!("warn"));
        let mid = format!("(({x0})+({x1}))/2");
        let specs = [
            ("run", format!("run = {{{run}:.2f}}"), [mid, format!("({y0})-{}", n(dyu))], "center"),
            ("rise", format!("rise = {{{rise}:.2f}}"), [format!("({x1})+{}", n(dxu)), format!("({y0})+({rise})/2")], "left"),
        ];
        for (k, template, at, align) in specs {
            let lo = call_nested(s, "graph_tangent_triangle", "text_value", json!({"id": format!("{base}_{k}"), "template": template, "at": at, "space": on, "size": 22, "align": align, "style": {"color": col}, "reveal": c.reveal}))?;
            o = Outcome::new(o.summary.clone()).created([o.created, lo.created].concat()).changed(o.changed).warnings(o.warnings).data(o.data);
        }
    }
    Ok(wrap("graph_tangent_triangle", format!("tangent slope triangle on `{}` at x = {x0}", a.graph), o))
}

fn graph_intersections(s: &mut Session, a: GraphIntersectionsArgs) -> Result<Outcome> {
    let (ta, tb) = (graph_text(s.scene(), &a.a)?, graph_text(s.scene(), &a.b)?);
    let on = on_of(s.scene(), &a.a)?;
    if on_of(s.scene(), &a.b)? != on {
        return Err(ToolError(format!("`{}` and `{}` are on different axes", a.a, a.b)));
    }
    let r = match a.x_range {
        Some(r) if r[0] < r[1] => r,
        Some(_) => return Err("x_range must be [min, max] with min < max".into()),
        None => axes_range(s.scene(), &on, "x_range")?,
    };
    // graphs that use variables are intersected at the variables' starting values
    let vals: Vec<(String, f64)> = s.scene().get("trackers").and_then(Value::as_object).map(|m| m.iter().filter_map(|(k, v)| v.as_f64().map(|x| (k.clone(), x))).collect()).unwrap_or_default();
    let refs: Vec<(&str, f64)> = vals.iter().map(|(k, v)| (k.as_str(), *v)).collect();
    let (fa, fb) = (Expr::parse(&ta).map_err(ToolError)?.subst(&refs), Expr::parse(&tb).map_err(ToolError)?.subst(&refs));
    let diff = |x: f64| -> Option<f64> { Some(fa.eval(&[("x", x)]).ok()? - fb.eval(&[("x", x)]).ok()?).filter(|v| v.is_finite()) };
    let steps = 800;
    let mut roots: Vec<f64> = vec![];
    let mut prev: Option<(f64, f64)> = None;
    for k in 0..=steps {
        let x = r[0] + (r[1] - r[0]) * k as f64 / steps as f64;
        let Some(v) = diff(x) else {
            prev = None;
            continue;
        };
        if v == 0.0 {
            roots.push(x);
        } else if let Some((px, pv)) = prev {
            if pv * v < 0.0 {
                let (mut lo, mut hi) = (px, x);
                for _ in 0..60 {
                    let m = (lo + hi) / 2.0;
                    match diff(m) {
                        Some(mv) if mv * pv > 0.0 => lo = m,
                        _ => hi = m,
                    }
                }
                roots.push((lo + hi) / 2.0);
            }
        }
        prev = Some((x, v));
    }
    roots.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    let pts: Vec<(f64, f64)> = roots.iter().map(|&x| (x, fa.eval(&[("x", x)]).unwrap_or(0.0))).collect();
    let data = json!({"points": pts.iter().map(|p| json!({"x": r6(p.0), "y": r6(p.1)})).collect::<Vec<_>>()});
    let mark = a.mark != Some(false) && a.reveal != Some(false);
    let c = a.common();
    s.batch("graph_intersections", |s| {
        let mut out = Outcome::default();
        if mark {
            for (i, p) in pts.iter().enumerate() {
                let mut args = json!({"at": [r6(p.0), r6(p.1)], "space": on, "style": a.style});
                pass(&Common { id: c.id.as_ref().map(|b| if pts.len() == 1 { b.clone() } else { format!("{b}{}", i + 1) }), label: c.label.clone(), group: c.group.clone(), ..Default::default() }, &mut args);
                if c.reveal == Some(true) {
                    args["reveal"] = json!(true);
                }
                let o = call_nested(s, "graph_intersections", "shape_point", args)?;
                out.created.extend(o.created);
                out.warnings.extend(o.warnings);
            }
        }
        out.summary = if pts.is_empty() { format!("`{}` and `{}` do not cross in [{}, {}]", a.a, a.b, r[0], r[1]) } else { format!("{} intersection(s): {}", pts.len(), pts.iter().map(|p| format!("({}, {})", r6(p.0), r6(p.1))).collect::<Vec<_>>().join(", ")) };
        out.data = data;
        Ok(out)
    })
}

fn r6(v: f64) -> f64 {
    let v = (v * 1e6).round() / 1e6;
    if v == 0.0 { 0.0 } else { v }
}
