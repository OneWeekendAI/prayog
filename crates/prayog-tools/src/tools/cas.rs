//! The `cas` tool: derivative, simplify, evaluate, equivalent, expand, solve. Pure functions so the
//! MCP host and the tests share one implementation.
use super::legacy::CasArgs;
use prayog_core::expr::complex::C;
use prayog_core::expr::poly::Poly;
use prayog_core::expr::Expr;
use serde_json::{json, Value};

/// Text summary plus structured data.
pub struct CasOut {
    pub text: String,
    pub data: Value,
}

fn plain(t: String) -> CasOut {
    CasOut { data: json!({"result": t}), text: t }
}

/// The variable to work in: the given one, else the only free symbol, else `x` when present.
fn infer_var(e: &Expr, given: &Option<String>) -> Result<String, String> {
    if let Some(v) = given {
        return Ok(v.clone());
    }
    let mut fv = Vec::new();
    e.free_vars(&mut fv);
    if e.uses_complex() && fv.len() > 1 {
        fv.retain(|v| v != "i");
    }
    match fv.len() {
        0 => Ok("x".into()),
        1 => Ok(fv.remove(0)),
        _ if fv.iter().any(|v| v == "x") => Ok("x".into()),
        _ => Err(format!("ambiguous variable: the expression has the symbols {}; give `var`", fv.join(", "))),
    }
}

fn evaluate(e: &Expr, vars: &Option<std::collections::BTreeMap<String, f64>>) -> Result<CasOut, String> {
    let b: Vec<(&str, f64)> = vars.iter().flatten().map(|(k, v)| (k.as_str(), *v)).collect();
    let bound = e.subst(&b);
    if bound.uses_complex() {
        let z = bound.eval_complex(&[])?;
        let z = C { re: z.re + 0.0, im: z.im + 0.0 }; // -0 becomes 0
        let t = z.to_string();
        return Ok(CasOut { data: json!({"result": t, "re": z.re, "im": z.im}), text: t });
    }
    let v = bound.eval(&[]).map_err(|m| {
        if vars.is_none() {
            format!("{m}; give its value in `vars`, e.g. {{\"x\": 1.5}}")
        } else {
            m
        }
    })?;
    let v = v + 0.0; // -0 becomes 0
    Ok(CasOut { data: json!({"result": v.to_string(), "value": v}), text: v.to_string() })
}

fn equivalent(e: &Expr, o: &Expr, var: &Option<String>) -> Result<CasOut, String> {
    let complex = e.uses_complex() || o.uses_complex();
    let mut names = Vec::new();
    e.free_vars(&mut names);
    o.free_vars(&mut names);
    if complex {
        names.retain(|n| n != "i");
    }
    if names.is_empty() {
        names.push(var.clone().unwrap_or_else(|| "x".into()));
    }
    let mut s: u64 = 0x2545F4914F6CDD1D;
    let mut rnd = || {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((s >> 11) as f64 / (1u64 << 53) as f64) * 6.0 - 3.0
    };
    let (mut tested, mut worst) = (0u64, 0.0f64);
    for _ in 0..60 {
        let vals: Vec<(String, f64)> = names.iter().map(|n| (n.clone(), rnd())).collect();
        let (x, y) = if complex {
            let b: Vec<(&str, C)> = vals.iter().map(|(k, v)| (k.as_str(), C::real(*v))).collect();
            let (Ok(x), Ok(y)) = (e.eval_complex(&b), o.eval_complex(&b)) else { continue };
            if !x.is_finite() || !y.is_finite() {
                continue;
            }
            (x, y)
        } else {
            let b: Vec<(&str, f64)> = vals.iter().map(|(k, v)| (k.as_str(), *v)).collect();
            let (Ok(x), Ok(y)) = (e.eval(&b), o.eval(&b)) else { continue };
            if !x.is_finite() || !y.is_finite() {
                continue;
            }
            (C::real(x), C::real(y))
        };
        tested += 1;
        let diff = C::new(x.re - y.re, x.im - y.im).abs();
        let err = diff / (1.0 + x.abs().max(y.abs()));
        worst = worst.max(err);
        if err > 1e-9 {
            let at: serde_json::Map<String, Value> = vals.iter().map(|(k, v)| (k.clone(), json!(v))).collect();
            return Ok(CasOut {
                text: format!("NOT equivalent: at {:?} lhs={x} rhs={y}", vals),
                data: json!({"equivalent": false, "points": tested, "counterexample": {"at": at, "lhs": x.to_string(), "rhs": y.to_string()}}),
            });
        }
        if tested >= 20 {
            break;
        }
    }
    if tested < 5 {
        return Err(format!("only {tested} usable sample points (expressions undefined on the sampled range)"));
    }
    Ok(CasOut {
        text: format!("equivalent at {tested} random points (max relative error {worst:.1e})"),
        data: json!({"equivalent": true, "points": tested, "max_error": worst, "complex": complex}),
    })
}

/// `lhs = rhs` (or a bare expression meaning `= 0`) as one expression that is zero at the solutions.
fn equation(src: &str) -> Result<Expr, String> {
    let parts: Vec<&str> = src.split('=').collect();
    match parts.as_slice() {
        [one] => Expr::parse(one),
        [l, r] => {
            let (l, r) = (Expr::parse(l)?, Expr::parse(r)?);
            Ok(Expr::Sub(Box::new(l), Box::new(r)))
        }
        _ => Err("an equation has one `=`".into()),
    }
}

fn fmt_roots(var: &str, real: &[f64], complex: &[C]) -> String {
    let mut parts: Vec<String> = real.iter().map(|r| format!("{var} = {r}")).collect();
    parts.extend(complex.iter().map(|z| format!("{var} = {z}")));
    if parts.is_empty() {
        "no roots found".into()
    } else {
        parts.join(", ")
    }
}

fn solve(a: &CasArgs) -> Result<CasOut, String> {
    let f = equation(&a.expr)?.simplify();
    let var = infer_var(&f, &a.var)?;
    let mut others = Vec::new();
    f.free_vars(&mut others);
    if let Some(o) = others.iter().find(|n| **n != var) {
        return Err(format!("the equation also contains `{o}`; solve needs a single unknown (or substitute a value for `{o}`)"));
    }
    // exact: polynomials up to degree 2
    if let Some(mut c) = Poly::from_expr(&f).coeffs_in(&var) {
        while c.last() == Some(&0.0) {
            c.pop();
        }
        let exact = |real: Vec<f64>, complex: Vec<C>| {
            let text = fmt_roots(&var, &real, &complex);
            let cj: Vec<Value> = complex.iter().map(|z| json!({"re": z.re, "im": z.im})).collect();
            Ok(CasOut { text, data: json!({"var": var, "roots": real, "complex_roots": cj, "method": "exact"}) })
        };
        match c.len() {
            0 => return Err("the equation is true for every value (0 = 0)".into()),
            1 => return exact(vec![], vec![]),
            2 => return exact(vec![-c[0] / c[1]], vec![]),
            3 => {
                let (q0, q1, q2) = (c[0], c[1], c[2]);
                let d = q1 * q1 - 4.0 * q2 * q0;
                if d < 0.0 {
                    let (re, im) = (-q1 / (2.0 * q2), (-d).sqrt() / (2.0 * q2).abs());
                    return exact(vec![], vec![C::new(re, -im), C::new(re, im)]);
                }
                let q = -(q1 + if q1 < 0.0 { -d.sqrt() } else { d.sqrt() }) / 2.0;
                let mut r = if q == 0.0 { vec![0.0] } else { vec![q / q2, q0 / q] };
                r.sort_by(|x, y| x.total_cmp(y));
                r.dedup();
                return exact(r, vec![]);
            }
            _ => {}
        }
    }
    let (lo, hi) = (a.lo.unwrap_or(-10.0), a.hi.unwrap_or(10.0));
    if lo.partial_cmp(&hi) != Some(std::cmp::Ordering::Less) {
        return Err("`lo` must be below `hi`".into());
    }
    let g = |x: f64| f.eval(&[(var.as_str(), x)]).ok().filter(|v| v.is_finite());
    let roots: Vec<f64> = super::math::find_roots(&g, lo, hi).into_iter().map(|r| r.0).collect();
    let text = if roots.is_empty() { format!("no roots of the equation in [{lo}, {hi}]") } else { fmt_roots(&var, &roots, &[]) };
    Ok(CasOut { text, data: json!({"var": var, "roots": roots, "complex_roots": [], "method": "numeric", "interval": [lo, hi]}) })
}

pub fn run_cas(a: &CasArgs) -> Result<CasOut, String> {
    if a.op == "solve" {
        return solve(a);
    }
    let e = Expr::parse(&a.expr)?;
    match a.op.as_str() {
        "derivative" => {
            let var = infer_var(&e, &a.var)?;
            Ok(plain(e.derivative(&var).to_string()))
        }
        "simplify" => Ok(plain(e.simplify().to_string())),
        "expand" => Ok(plain(Poly::from_expr(&e).render())),
        "evaluate" => evaluate(&e, &a.vars),
        "equivalent" => {
            let o = Expr::parse(a.other.as_deref().ok_or("equivalent needs `other`")?)?;
            equivalent(&e, &o, &a.var)
        }
        other => Err(format!("unknown op `{other}` (derivative | simplify | evaluate | equivalent | expand | solve)")),
    }
}
