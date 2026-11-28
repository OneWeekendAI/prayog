//! CAS pass: constants without vars, variable inference, repeated derivatives, inverse trig, complex numbers,
//! expand and solve, structured `equivalent`, erf.
use prayog_tools::tools::cas::{run_cas, CasOut};
use prayog_tools::tools::legacy::CasArgs;
use serde_json::{json, Value};

fn cas(args: Value) -> Result<CasOut, String> {
    let a: CasArgs = serde_json::from_value(args).expect("args");
    run_cas(&a)
}
fn text(args: Value) -> String {
    cas(args.clone()).unwrap_or_else(|e| panic!("{args}: {e}")).text
}
fn num(args: Value) -> f64 {
    let t = text(args.clone());
    t.parse().unwrap_or_else(|_| panic!("{args} gave `{t}`"))
}
fn eval_at(src: &str, x: f64) -> f64 {
    num(json!({"op": "evaluate", "expr": src, "vars": {"x": x}}))
}

// ---- 1. constants need no vars
#[test]
fn evaluate_constant_without_vars() {
    assert!((num(json!({"op": "evaluate", "expr": "4^3/6 - 4^2 + 4"})) - (64.0 / 6.0 - 12.0)).abs() < 1e-12);
    assert!((num(json!({"op": "evaluate", "expr": "sqrt(2)*sqrt(2)"})) - 2.0).abs() < 1e-12);
    // a real unknown is still an error, and says how to fix it
    let e = cas(json!({"op": "evaluate", "expr": "x + 1"})).err().unwrap();
    assert!(e.contains("x"), "{e}");
}

// ---- 2. variable inference
#[test]
fn derivative_infers_the_single_variable() {
    assert_eq!(text(json!({"op": "derivative", "expr": "sin(u)"})), "cos(u)");
    assert_eq!(text(json!({"op": "derivative", "expr": "t^2"})), "2*t");
    assert_eq!(text(json!({"op": "derivative", "expr": "sin(x)"})), "cos(x)");
    let e = cas(json!({"op": "derivative", "expr": "a*t"})).err().unwrap();
    assert!(e.contains("ambiguous") && e.contains("var"), "{e}");
    assert_eq!(text(json!({"op": "derivative", "expr": "a*t", "var": "t"})), "a");
}

// ---- 3. repeated derivatives stay finite
#[test]
fn eighth_derivative_of_x7_over_factorial_is_zero() {
    let mut e = "x^7/5040".to_string();
    for k in 1..=8 {
        e = text(json!({"op": "derivative", "expr": e}));
        assert!(!e.contains("NaN") && !e.contains("inf"), "after {k}: {e}");
        if k == 7 {
            assert!((eval_at(&e, 0.3) - 1.0).abs() < 1e-9, "7th derivative should be 1, got {e}");
        }
    }
    assert_eq!(e, "0");
    // the factorial form parses too
    let mut e = "x^7/7!".to_string();
    for _ in 0..8 {
        e = text(json!({"op": "derivative", "expr": e}));
    }
    assert_eq!(e, "0");
    // constants fold, and a zero coefficient kills a power
    assert_eq!(text(json!({"op": "simplify", "expr": "0*x^3 + 2*3"})), "6");
    assert!((eval_at("5!/(2!*3!)", 0.0) - 10.0).abs() < 1e-12);
}

// ---- 4. inverse trig
#[test]
fn inverse_trig_evaluates_and_differentiates() {
    let pi = std::f64::consts::PI;
    assert!((num(json!({"op": "evaluate", "expr": "asin(1)"})) - pi / 2.0).abs() < 1e-12);
    assert!((num(json!({"op": "evaluate", "expr": "arccos(0)"})) - pi / 2.0).abs() < 1e-12);
    assert!((num(json!({"op": "evaluate", "expr": "arctan(1)"})) - pi / 4.0).abs() < 1e-12);
    assert!((num(json!({"op": "evaluate", "expr": "atan2(1, -1)"})) - 3.0 * pi / 4.0).abs() < 1e-12);
    for f in ["asin(x)", "acos(x)", "atan(x)", "atan(2*x)", "asin(x^2)"] {
        let d = text(json!({"op": "derivative", "expr": f}));
        let x = 0.4;
        let h = 1e-6;
        let num_d = (eval_at(f, x + h) - eval_at(f, x - h)) / (2.0 * h);
        assert!((eval_at(&d, x) - num_d).abs() < 1e-6, "{f}: {d}");
    }
    // atan2 in each argument
    let f = "atan2(x, 2 + x^2)";
    let d = text(json!({"op": "derivative", "expr": f}));
    let h = 1e-6;
    let n = (eval_at(f, 0.7 + h) - eval_at(f, 0.7 - h)) / (2.0 * h);
    assert!((eval_at(&d, 0.7) - n).abs() < 1e-6, "{d}");
}

// ---- 5. complex numbers
#[test]
fn complex_arithmetic_and_functions() {
    assert_eq!(text(json!({"op": "evaluate", "expr": "(1+2*i)*(3-i)"})), "5+5i");
    assert_eq!(text(json!({"op": "evaluate", "expr": "i^2"})), "-1");
    assert_eq!(text(json!({"op": "evaluate", "expr": "(3+4*i)/(1-2*i)"})), "-1+2i");
    assert!((num(json!({"op": "evaluate", "expr": "abs(3+4*i)"})) - 5.0).abs() < 1e-12);
    assert!((num(json!({"op": "evaluate", "expr": "re(3+4*i)"})) - 3.0).abs() < 1e-12);
    assert!((num(json!({"op": "evaluate", "expr": "im(3+4*i)"})) - 4.0).abs() < 1e-12);
    assert!((num(json!({"op": "evaluate", "expr": "arg(i)"})) - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
    assert_eq!(text(json!({"op": "evaluate", "expr": "conj(3+4*i)"})), "3-4i");
    // Euler: e^(i pi) = -1
    assert!((num(json!({"op": "evaluate", "expr": "re(exp(i*pi))"})) + 1.0).abs() < 1e-12);
    assert!(num(json!({"op": "evaluate", "expr": "im(exp(i*pi))"})).abs() < 1e-12);
    assert!((num(json!({"op": "evaluate", "expr": "abs(e^(i*1.234))"})) - 1.0).abs() < 1e-12);
    // i as a bound variable stays a number
    assert_eq!(text(json!({"op": "evaluate", "expr": "i + 1", "vars": {"i": 4.0}})), "5");
    // equivalence over complex values
    let eq = |a: &str, b: &str| cas(json!({"op": "equivalent", "expr": a, "other": b})).unwrap().data["equivalent"].as_bool().unwrap();
    assert!(eq("exp(i*x)", "cos(x) + i*sin(x)"));
    assert!(!eq("exp(i*x)", "cos(x) + 2*i*sin(x)"));
    assert!(eq("(x+i)*(x-i)", "x^2 + 1"));
    assert!(!eq("exp(i*x)", "cos(x)"));
}

// ---- 6. expand and solve
#[test]
fn expand_polynomials() {
    assert_eq!(text(json!({"op": "expand", "expr": "(a+b)^3"})), "a^3 + 3*a^2*b + 3*a*b^2 + b^3");
    assert_eq!(text(json!({"op": "expand", "expr": "(x-1)*(x+1)"})), "x^2 - 1");
    assert_eq!(text(json!({"op": "expand", "expr": "(x+1)^2 - (x-1)^2"})), "4*x");
    let r = text(json!({"op": "expand", "expr": "(2*x+3)^2 + sin(x)*(x+1)"}));
    assert!(r.contains("4*x^2 + 12*x + 9"), "{r}");
    // the result is equivalent to the input
    let eq = cas(json!({"op": "equivalent", "expr": "(2*x+3)^2 + sin(x)*(x+1)", "other": r})).unwrap();
    assert_eq!(eq.data["equivalent"], json!(true));
}

fn roots(args: Value) -> Vec<f64> {
    let o = cas(args.clone()).unwrap_or_else(|e| panic!("{args}: {e}"));
    o.data["roots"].as_array().unwrap_or_else(|| panic!("{}", o.data)).iter().map(|v| v.as_f64().unwrap()).collect()
}

#[test]
fn solve_linear_quadratic_and_numeric() {
    assert_eq!(roots(json!({"op": "solve", "expr": "2*x + 3 = 7"})), vec![2.0]);
    assert_eq!(roots(json!({"op": "solve", "expr": "x^2 - 5*x + 6 = 0"})), vec![2.0, 3.0]);
    assert_eq!(roots(json!({"op": "solve", "expr": "x^2 - 5*x + 6"})), vec![2.0, 3.0]);
    let r = roots(json!({"op": "solve", "expr": "x^2 = 2"}));
    assert!((r[0] + 2f64.sqrt()).abs() < 1e-12 && (r[1] - 2f64.sqrt()).abs() < 1e-12, "{r:?}");
    let r = roots(json!({"op": "solve", "expr": "cos(x) = x", "lo": 0, "hi": 1}));
    assert_eq!(r.len(), 1);
    assert!((r[0] - 0.7390851332151607).abs() < 1e-9, "{r:?}");
    let r = roots(json!({"op": "solve", "expr": "sin(t)", "var": "t", "lo": 0.5, "hi": 7}));
    assert_eq!(r.len(), 2, "{r:?}");
    // cubic goes numeric on the interval
    let r = roots(json!({"op": "solve", "expr": "x^3 - x", "lo": -2, "hi": 2}));
    assert_eq!(r.len(), 3, "{r:?}");
    // no real roots reported, complex roots listed
    let o = cas(json!({"op": "solve", "expr": "x^2 + 1 = 0"})).unwrap();
    assert_eq!(o.data["roots"], json!([]));
    assert_eq!(o.data["complex_roots"].as_array().unwrap().len(), 2, "{}", o.data);
    assert!(text(json!({"op": "solve", "expr": "x^2 + 1 = 0"})).contains("i"));
}

// ---- 7. structured equivalent
#[test]
fn equivalent_returns_structured_data() {
    let o = cas(json!({"op": "equivalent", "expr": "(x+1)^2", "other": "x^2+2*x+1"})).unwrap();
    assert_eq!(o.data["equivalent"], json!(true));
    assert!(o.data["points"].as_u64().unwrap() >= 5);
    assert!(o.text.starts_with("equivalent"), "{}", o.text);
    let o = cas(json!({"op": "equivalent", "expr": "(x+1)^2", "other": "x^2+1"})).unwrap();
    assert_eq!(o.data["equivalent"], json!(false));
    assert!(o.data["counterexample"].is_object(), "{}", o.data);
    assert!(o.text.starts_with("NOT equivalent"), "{}", o.text);
}

// ---- 8. erf
#[test]
fn erf_evaluates_and_differentiates() {
    assert!((eval_at("erf(x)", 0.5) - 0.5204998778130465).abs() < 1e-12);
    assert!((eval_at("erf(x)", 2.0) - 0.9953222650189527).abs() < 1e-12);
    assert!((eval_at("erf(x)", -1.0) + 0.8427007929497149).abs() < 1e-12);
    assert!((eval_at("erf(x)", 0.0)).abs() < 1e-15);
    let d = text(json!({"op": "derivative", "expr": "erf(x)"}));
    let want = 2.0 / std::f64::consts::PI.sqrt() * (-0.49f64).exp();
    assert!((eval_at(&d, 0.7) - want).abs() < 1e-12, "{d}");
}
