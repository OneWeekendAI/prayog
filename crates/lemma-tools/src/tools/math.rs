//! Tier 1 math: `math_check_steps` (CAS-verified equality chains) and `math_table_of_values`.
//! Also the numeric helpers `math_plus` shares (expressions of graphs, root finding).
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::scene::{find_object, kind_of};
use crate::session::Session;
use crate::tool;
use lemma_core::expr::Expr;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckStepsArgs {
    /// The chain as a list of expressions that should all be equal, e.g. ["(x+1)^2", "x^2+2*x+1"].
    /// A step may start with `d/dx` to mean the derivative, e.g. "d/dx sin(x)".
    pub steps: Option<Vec<String>>,
    /// Or the whole chain in one string with `=` between the steps: "d/dx sin(x) = cos(x)".
    pub chain: Option<String>,
    /// The variable (default x).
    pub var: Option<String>,
    /// Interval for the numeric spot checks (default [-3, 3]).
    pub range: Option<[f64; 2]>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TableArgs {
    /// An expression in x, or the id of a graph in the scene.
    pub of: String,
    /// Explicit x values.
    pub xs: Option<Vec<f64>>,
    /// Or a range: from, to and step.
    pub from: Option<f64>,
    pub to: Option<f64>,
    pub step: Option<f64>,
}

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!("math_check_steps", "math", 1, "Verify a chain of equal expressions with the CAS (symbolic match), falling back to numeric spot checks. `d/dx` steps are differentiated.", CheckStepsArgs, r#"{"chain":"d/dx sin(x) = cos(x)"}"#, math_check_steps),
        tool!("math_table_of_values", "math", 1, "Values of an expression or graph at chosen x values (returned as data; use text_table to show them).", TableArgs, r#"{"of":"x^2","xs":[0,1,2,3]}"#, math_table_of_values),
    ]
}

/// A step's expression; `d/dx ...` becomes the derivative.
fn side(src: &str, var: &str) -> Result<Expr> {
    let t = src.trim();
    let prefix = format!("d/d{var}");
    let (body, diff) = match t.strip_prefix(&prefix) {
        Some(rest) if !rest.is_empty() => (rest.trim(), true),
        _ => (t, false),
    };
    let e = Expr::parse(body).map_err(|e| ToolError(format!("cannot read step `{src}`: {e}")))?;
    let mut fv = vec![];
    e.free_vars(&mut fv);
    if let Some(v) = fv.iter().find(|v| *v != var) {
        return Err(ToolError(format!("step `{src}` uses `{v}`; only the variable `{var}` is allowed (pick another with `var`)")));
    }
    Ok(if diff { e.derivative(var).simplify() } else { e.simplify() })
}

fn math_check_steps(_: &mut Session, a: CheckStepsArgs) -> Result<Outcome> {
    let steps: Vec<String> = match (&a.steps, &a.chain) {
        (Some(s), None) => s.clone(),
        (None, Some(c)) => c.split('=').map(|p| p.trim().to_string()).collect(),
        _ => return Err("give exactly one of `steps` (a list) or `chain` (one string with `=`)".into()),
    };
    if steps.len() < 2 || steps.iter().any(|s| s.is_empty()) {
        return Err("a chain needs at least two non-empty expressions".into());
    }
    let var = a.var.clone().unwrap_or_else(|| "x".into());
    let range = a.range.unwrap_or([-3.0, 3.0]);
    if range[0].partial_cmp(&range[1]) != Some(std::cmp::Ordering::Less) {
        return Err("range must be [min, max] with min < max".into());
    }
    let exprs: Vec<Expr> = steps.iter().map(|s| side(s, &var)).collect::<Result<_>>()?;
    let mut rows = vec![];
    let mut failed: Option<usize> = None;
    for i in 0..exprs.len() - 1 {
        let (p, q) = (&exprs[i], &exprs[i + 1]);
        let (method, ok, note) = if p.to_string() == q.to_string() {
            ("symbolic", true, String::new())
        } else {
            let mut valid = 0;
            let mut bad: Option<(f64, f64, f64)> = None;
            // a grid over the range, plus a few points on the positive side (for ln, sqrt ...)
            let xs: Vec<f64> = (0..=40).map(|k| range[0] + (range[1] - range[0]) * (k as f64 + 0.37) / 41.0).chain((1..=10).map(|k| k as f64 * 0.31)).collect();
            for x in xs {
                if let (Ok(u), Ok(v)) = (p.eval(&[(var.as_str(), x)]), q.eval(&[(var.as_str(), x)])) {
                    if u.is_finite() && v.is_finite() {
                        valid += 1;
                        if (u - v).abs() > 1e-8 * (1.0 + u.abs() + v.abs()) && bad.is_none() {
                            bad = Some((x, u, v));
                        }
                    }
                }
            }
            match bad {
                Some((x, u, v)) => ("numeric", false, format!("differ at {var} = {x:.4}: {u:.6} vs {v:.6}")),
                None if valid >= 8 => ("numeric", true, format!("{valid} sample points agree")),
                None => ("numeric", false, format!("only {valid} sample points are defined; widen `range`")),
            }
        };
        if !ok && failed.is_none() {
            failed = Some(i);
        }
        rows.push(json!({"from": steps[i], "to": steps[i + 1], "ok": ok, "method": method, "note": note}));
    }
    let verified = failed.is_none();
    let summary = match failed {
        None => format!("verified: {}", steps.join(" = ")),
        Some(i) => format!("NOT verified: step {} (`{}` = `{}`) fails", i + 1, steps[i], steps[i + 1]),
    };
    let warns = failed.map(|i| vec![format!("{}", rows[i]["note"].as_str().unwrap_or(""))]).unwrap_or_default();
    Ok(Outcome::new(summary).warnings(warns).data(json!({"verified": verified, "steps": rows, "failed_step": failed.map(|i| i + 1)})))
}

/// The expression of `of`: a graph id in the scene, or an expression in x.
pub fn expr_of(scene: &Value, of: &str) -> Result<Expr> {
    if find_object(scene, of).is_some_and(|o| matches!(kind_of(o), "graph" | "derivative_graph")) {
        let t = super::graph::graph_text(scene, of)?;
        // a graph that uses variables is solved at the variables' starting values
        let vals: Vec<(String, f64)> = scene.get("trackers").and_then(Value::as_object).map(|m| m.iter().filter_map(|(k, v)| v.as_f64().map(|x| (k.clone(), x))).collect()).unwrap_or_default();
        let refs: Vec<(&str, f64)> = vals.iter().map(|(k, v)| (k.as_str(), *v)).collect();
        return Ok(Expr::parse(&t).map_err(ToolError)?.subst(&refs));
    }
    let e = Expr::parse(of).map_err(|e| ToolError(format!("`{of}` is neither a graph id nor an expression in x: {e}")))?;
    let mut fv = vec![];
    e.free_vars(&mut fv);
    match fv.iter().find(|v| *v != "x") {
        Some(v) => Err(ToolError(format!("`{of}` uses `{v}`; only x is allowed"))),
        None => Ok(e),
    }
}

pub fn ev(e: &Expr, x: f64) -> Option<f64> {
    e.eval(&[("x", x)]).ok().filter(|v| v.is_finite())
}

/// Sign-change roots of `f` on [lo, hi] (plus exact zeros), refined by bisection. Also the sign before and after each.
pub fn find_roots(f: &dyn Fn(f64) -> Option<f64>, lo: f64, hi: f64) -> Vec<(f64, f64, f64)> {
    let steps = 2000;
    let mut out: Vec<(f64, f64, f64)> = vec![];
    let mut prev: Option<(f64, f64)> = None;
    for k in 0..=steps {
        let x = lo + (hi - lo) * k as f64 / steps as f64;
        let Some(v) = f(x) else {
            prev = None;
            continue;
        };
        if v == 0.0 {
            let h = (hi - lo) / steps as f64 / 2.0;
            out.push((x, f(x - h).unwrap_or(0.0), f(x + h).unwrap_or(0.0)));
        } else if let Some((px, pv)) = prev {
            if pv * v < 0.0 {
                let (mut a, mut b) = (px, x);
                for _ in 0..60 {
                    let m = (a + b) / 2.0;
                    match f(m) {
                        Some(mv) if mv * pv > 0.0 => a = m,
                        _ => b = m,
                    }
                }
                let r = (a + b) / 2.0;
                // a jump (like tan at pi/2) is not a root
                if f(r).is_some_and(|fr| fr.abs() < 1e-4 * (1.0 + pv.abs() + v.abs())) {
                    out.push((r, pv, v));
                }
            }
        }
        prev = Some((x, v));
    }
    out.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-7);
    out
}

/// x interval for `of`: the argument, else the axes of a graph, else [-10, 10].
pub fn range_for(scene: &Value, of: &str, given: Option<[f64; 2]>) -> Result<[f64; 2]> {
    if let Some(r) = given {
        if !(r[0].is_finite() && r[1].is_finite() && r[0] < r[1]) {
            return Err("x_range must be [min, max] with min < max".into());
        }
        return Ok(r);
    }
    if let Ok(on) = super::graph::on_of(scene, of) {
        return super::graph::axes_range(scene, &on, "x_range");
    }
    Ok([-10.0, 10.0])
}

fn math_table_of_values(s: &mut Session, a: TableArgs) -> Result<Outcome> {
    let e = expr_of(s.scene(), &a.of)?;
    let xs: Vec<f64> = match (&a.xs, a.from, a.to, a.step) {
        (Some(x), None, None, None) => x.clone(),
        (None, Some(f), Some(t), Some(st)) if st > 0.0 && t >= f && f.is_finite() && t.is_finite() => {
            let k = ((t - f) / st + 1e-9).floor() as usize;
            if k > 200 {
                return Err(ToolError(format!("that is {} rows; the limit is 200 (raise step)", k + 1)));
            }
            (0..=k).map(|i| f + st * i as f64).collect()
        }
        _ => return Err("give either `xs`, or `from`, `to` and a positive `step` (from <= to)".into()),
    };
    if xs.is_empty() || xs.len() > 200 || xs.iter().any(|x| !x.is_finite()) {
        return Err("xs must hold 1 to 200 finite numbers".into());
    }
    let rows: Vec<Value> = xs.iter().map(|&x| json!({"x": x, "y": ev(&e, x).map(|y| (y * 1e9).round() / 1e9)})).collect();
    Ok(Outcome::new(format!("{} value(s) of {}", rows.len(), a.of)).data(json!({"rows": rows})))
}
