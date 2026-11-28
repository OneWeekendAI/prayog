//! Tier 2 math, built ONLY by calling tier-1 tools: `math_roots` and `math_extrema` (optionally marking the points).
use super::build::*;
use super::graph::on_of;
use super::math::{ev, expr_of, find_roots, range_for};
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::{call_nested, ToolDef};
use crate::session::Session;
use crate::tool;
use serde_json::{json, Value};

shape_args!(
    MathRootsArgs {
        /// An expression in x, or the id of a graph in the scene.
        of: String,
        /// Search interval (default: the graph's axes, else [-10, 10]).
        x_range: Option<[f64; 2]>,
        /// Mark each root with a point on the graph's axes (default false; needs a graph id or `on`).
        mark: Option<bool>,
        /// Axes to mark on when `of` is an expression.
        on: Option<String>,
    }
);
shape_args!(
    MathExtremaArgs {
        of: String,
        x_range: Option<[f64; 2]>,
        mark: Option<bool>,
        on: Option<String>,
    }
);

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!("math_roots", "math", 2, "Numeric roots of an expression or graph on an interval; optionally mark them on the axes.", MathRootsArgs, r#"{"of":"x^2-2","x_range":[-3,3]}"#, math_roots),
        tool!("math_extrema", "math", 2, "Local maxima and minima (where the derivative changes sign) on an interval; optionally mark them.", MathExtremaArgs, r#"{"of":"sin(x)","x_range":[-7,7]}"#, math_extrema),
    ]
}

fn r6(v: f64) -> f64 {
    let v = (v * 1e6).round() / 1e6;
    if v == 0.0 { 0.0 } else { v }
}

fn mark_points(s: &mut Session, caller: &str, a_on: &Option<String>, of: &str, c: &Common, pts: &[(f64, f64)]) -> Result<Outcome> {
    let on = match a_on {
        Some(o) => o.clone(),
        None => on_of(s.scene(), of).map_err(|_| ToolError("marking needs a graph id for `of`, or an axes id in `on`".into()))?,
    };
    let mut out = Outcome::default();
    for (i, p) in pts.iter().enumerate() {
        let mut args = json!({"at": [r6(p.0), r6(p.1)], "space": on, "style": c.style});
        if let Some(b) = &c.id {
            args["id"] = json!(if pts.len() == 1 { b.clone() } else { format!("{b}{}", i + 1) });
        }
        if let Some(g) = &c.group {
            args["group"] = json!(g);
        }
        if let Some(r) = c.reveal {
            args["reveal"] = json!(r);
        }
        let o = call_nested(s, caller, "shape_point", args)?;
        out.created.extend(o.created);
        out.warnings.extend(o.warnings);
    }
    Ok(out)
}

fn math_roots(s: &mut Session, a: MathRootsArgs) -> Result<Outcome> {
    let e = expr_of(s.scene(), &a.of)?;
    let r = range_for(s.scene(), &a.of, a.x_range)?;
    let roots = find_roots(&|x| ev(&e, x), r[0], r[1]);
    let pts: Vec<(f64, f64)> = roots.iter().map(|t| (t.0, 0.0)).collect();
    let c = a.common();
    s.batch("math_roots", |s| {
        let mut out = if a.mark == Some(true) && !pts.is_empty() { mark_points(s, "math_roots", &a.on, &a.of, &c, &pts)? } else { Outcome::default() };
        out.summary = if pts.is_empty() { format!("no roots of {} in [{}, {}]", a.of, r[0], r[1]) } else { format!("{} root(s): x = {}", pts.len(), pts.iter().map(|p| r6(p.0).to_string()).collect::<Vec<_>>().join(", ")) };
        out.data = json!({"roots": pts.iter().map(|p| r6(p.0)).collect::<Vec<_>>()});
        Ok(out)
    })
}

fn math_extrema(s: &mut Session, a: MathExtremaArgs) -> Result<Outcome> {
    let e = expr_of(s.scene(), &a.of)?;
    let de = e.derivative("x").simplify();
    let r = range_for(s.scene(), &a.of, a.x_range)?;
    let crit = find_roots(&|x| ev(&de, x), r[0], r[1]);
    let mut rows: Vec<Value> = vec![];
    let mut pts = vec![];
    for (x, before, after) in crit {
        let kind = if before > 0.0 && after < 0.0 { "max" } else if before < 0.0 && after > 0.0 { "min" } else { continue };
        let Some(y) = ev(&e, x) else { continue };
        rows.push(json!({"kind": kind, "x": r6(x), "y": r6(y)}));
        pts.push((x, y));
    }
    let c = a.common();
    s.batch("math_extrema", |s| {
        let mut out = if a.mark == Some(true) && !pts.is_empty() { mark_points(s, "math_extrema", &a.on, &a.of, &c, &pts)? } else { Outcome::default() };
        out.summary = if rows.is_empty() { format!("no local extrema of {} in [{}, {}]", a.of, r[0], r[1]) } else { format!("{} extremum/extrema: {}", rows.len(), rows.iter().map(|v| format!("{} at ({}, {})", v["kind"].as_str().unwrap_or(""), v["x"], v["y"])).collect::<Vec<_>>().join("; ")) };
        out.data = json!({"extrema": rows});
        Ok(out)
    })
}
