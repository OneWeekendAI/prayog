//! `phys_nuclear`: closed forms (half-life ratio, N at one half-life, the Bateman daughter peak, activity), the deterministic
//! random grid, errors, lint in both looks and the CAS check of the formulas.
use prayog_core::Scene;
use prayog_tools::physics::nuclear as nu;
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn session(style: &str) -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", json!({"x_min": 0, "x_max": 16, "y_min": 0, "y_max": 9, "style": style, "start": 0})).unwrap();
    s
}
fn run(s: &mut Session, args: Value) -> Outcome {
    call(s, "phys_nuclear", args.clone()).unwrap_or_else(|e| panic!("phys_nuclear {args} failed: {e}"))
}
fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol * (1.0 + b.abs()), "{a} vs {b}");
}
fn f(o: &Outcome, key: &str) -> f64 {
    o.data[key].as_f64().unwrap_or_else(|| panic!("data.{key} missing: {}", o.data))
}
fn texts(s: &Session) -> Vec<String> {
    s.scene()["objects"].as_array().unwrap().iter().filter_map(|o| o["text"].as_str().map(String::from)).collect()
}

#[test]
fn half_life_ratio_and_n_at_one_half_life() {
    // T = ln2 / lambda: lambda is inversely proportional to T, so lambda(T) / lambda(2T) = 2
    let a = run(&mut session("2.5d"), json!({"half_life": 10}));
    let b = run(&mut session("2.5d"), json!({"half_life": 20}));
    near(f(&a, "lambda") / f(&b, "lambda"), 2.0, 1e-12);
    near(f(&a, "lambda"), std::f64::consts::LN_2 / 10.0, 1e-12);
    // giving lambda gives the same half-life back
    let c = run(&mut session("2.5d"), json!({"lambda": std::f64::consts::LN_2 / 10.0}));
    near(f(&c, "half_life"), 10.0, 1e-12);
    // N(T) = N0 / 2, N(2T) = N0 / 4
    near(f(&a, "n_half"), 500.0, 1e-12);
    let v = a.data["n_at_half_lives"].as_array().unwrap();
    for (k, x) in v.iter().enumerate() {
        near(x.as_f64().unwrap(), 1000.0 / 2f64.powi(k as i32), 1e-12);
    }
    // an arbitrary time follows N0 e^(-lambda t)
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"half_life": 4, "n0": 800, "t": 6}));
    near(f(&o, "n_t"), 800.0 * (-std::f64::consts::LN_2 / 4.0 * 6.0).exp(), 1e-12);
    assert!(texts(&s).iter().any(|t| t.contains("T = 4 s")), "{:?}", texts(&s));
}

#[test]
fn activity_is_lambda_n() {
    let o = run(&mut session("2.5d"), json!({"half_life": 10, "n0": 1000, "t": 10}));
    let lam = std::f64::consts::LN_2 / 10.0;
    near(f(&o, "activity_0"), lam * 1000.0, 1e-12);
    near(f(&o, "activity_t"), lam * 500.0, 1e-12); // at t = T the activity has halved too
    near(f(&o, "activity_t") / f(&o, "activity_0"), 0.5, 1e-12);
}

#[test]
fn bateman_daughter_peak() {
    let (l1, l2) = (std::f64::consts::LN_2 / 10.0, std::f64::consts::LN_2 / 4.0);
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "chain", "half_life": 10, "half_life2": 4}));
    let tp = (l1 / l2).ln() / (l1 - l2);
    near(f(&o, "peak_t"), tp, 1e-12);
    near(f(&o, "n2_peak"), 1000.0 * l1 / (l2 - l1) * ((-l1 * tp).exp() - (-l2 * tp).exp()), 1e-12);
    // the peak is a maximum: the daughter is lower just before and just after
    let n2 = |t: f64| nu::bateman_n2(1000.0, l1, l2, t);
    assert!(n2(tp) > n2(tp - 0.5) && n2(tp) > n2(tp + 0.5));
    // zero slope there: dN2/dt = l1 N1 - l2 N2 = 0, so the two activities are equal
    near(f(&o, "activity_1_peak"), f(&o, "activity_2_peak"), 1e-9);
    // N2 starts at 0 and the parent follows the plain exponential
    near(nu::bateman_n2(1000.0, l1, l2, 0.0), 0.0, 1e-12);
    // equal constants: the limit t e^(-l t) peaks at 1 / l
    near(nu::peak_time(l1, l1), 1.0 / l1, 1e-12);
    near(nu::bateman_n2(1000.0, l1, l1 * (1.0 + 1e-12), 1.0 / l1), 1000.0 / std::f64::consts::E, 1e-6);
    assert!(texts(&s).iter().any(|t| t.contains("t_peak")));
}

#[test]
fn grid_is_deterministic_and_close_to_the_expected_fraction() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "grid", "n0": 400, "half_life": 10, "t": 10, "seed": 3}));
    let o2 = run(&mut session("2.5d"), json!({"mode": "grid", "n0": 400, "half_life": 10, "t": 10, "seed": 3}));
    assert_eq!(o.data["alive"], o2.data["alive"], "same seed, same picture");
    near(f(&o, "expected_fraction"), 0.5, 1e-12);
    let alive = f(&o, "alive");
    near(f(&o, "observed_fraction"), alive / 400.0, 1e-12);
    assert!((f(&o, "observed_fraction") - 0.5).abs() < 0.1, "{}", f(&o, "observed_fraction")); // five sigma is 0.125
    // another seed gives another sample, a later time fewer survivors
    let o3 = run(&mut session("2.5d"), json!({"mode": "grid", "n0": 400, "half_life": 10, "t": 10, "seed": 4}));
    assert_ne!(o.data["alive"], o3.data["alive"]);
    let o4 = run(&mut session("2.5d"), json!({"mode": "grid", "n0": 400, "half_life": 10, "t": 30, "seed": 3}));
    assert!(f(&o4, "alive") < alive);
    // survivors counted from the decay times themselves
    let lam = std::f64::consts::LN_2 / 10.0;
    assert_eq!(alive as usize, (0..400).filter(|&i| nu::decay_time(3, i, lam) > 10.0).count());
    // the number of lit discs in the scene is the survivor count
    let lit = s.scene()["objects"].as_array().unwrap().iter().filter(|x| x["id"].as_str().is_some_and(|i| i.starts_with("nu_a") && i[4..].chars().all(|c| c.is_ascii_digit()))).count();
    assert_eq!(lit, alive as usize);
}

#[test]
fn errors_and_limits() {
    let mut s = session("2.5d");
    let e = |s: &mut Session, a: Value| call(s, "phys_nuclear", a.clone()).err().unwrap_or_else(|| panic!("{a} should fail")).to_string();
    assert!(e(&mut s, json!({"mode": "star"})).contains("unknown mode"));
    assert!(e(&mut s, json!({"half_life": 0})).contains("half_life must be positive"));
    assert!(e(&mut s, json!({"half_life": -3})).contains("half_life must be positive"));
    assert!(e(&mut s, json!({"lambda": 0})).contains("lambda must be positive"));
    assert!(e(&mut s, json!({"half_life": 5, "lambda": 0.1})).contains("not both"));
    assert!(e(&mut s, json!({"n0": 0})).contains("n0 must be positive"));
    assert!(e(&mut s, json!({"t": -1})).contains("t must be positive"));
    assert!(e(&mut s, json!({"t": 1000})).contains("past the drawn range"));
    assert!(e(&mut s, json!({"half_life2": 3})).contains("chain"));
    assert!(e(&mut s, json!({"mode": "chain", "half_life2": 0})).contains("half_life2 must be positive"));
    assert!(e(&mut s, json!({"mode": "grid", "n0": 2})).contains("4 to 400"));
    assert!(e(&mut s, json!({"mode": "grid", "n0": 1000})).contains("4 to 400"));
    assert!(e(&mut s, json!({"mode": "grid", "n0": 10.5})).contains("whole number"));
    assert!(e(&mut s, json!({"mode": "grid", "seed": -1})).contains("seed"));
    assert!(e(&mut s, json!({"unit": ""})).contains("unit"));
}

#[test]
fn cas_confirms_the_formulas() {
    let cas = |v: Value| -> Value {
        let a: prayog_tools::tools::legacy::CasArgs = serde_json::from_value(v).unwrap();
        prayog_tools::tools::cas::run_cas(&a).unwrap().data
    };
    // N(T) = N0 e^(-ln2) = N0/2
    let o = cas(json!({"op": "equivalent", "expr": "N*exp(-ln(2))", "other": "N/2"}));
    assert_eq!(o["equivalent"], json!(true), "{o}");
    // the activity A = lambda N: dN/dt = -lambda N0 e^(-lambda t) = -lambda N
    let o = cas(json!({"op": "equivalent", "expr": "-L*N*exp(-L*t)", "other": "-L*(N*exp(-L*t))"}));
    assert_eq!(o["equivalent"], json!(true), "{o}");
    // the check can fail
    let o = cas(json!({"op": "equivalent", "expr": "N*exp(-ln(2))", "other": "N/3"}));
    assert_eq!(o["equivalent"], json!(false), "{o}");
}

#[test]
fn lint_clean_in_both_looks_and_scene_valid() {
    for style in ["2.5d", "flat"] {
        for args in [
            json!({}),
            json!({"half_life": 3, "n0": 50, "t": 7, "unit": "min"}),
            json!({"lambda": 0.5, "t": 2}),
            json!({"mode": "chain"}),
            json!({"mode": "chain", "half_life": 3, "half_life2": 30}),
            json!({"mode": "chain", "half_life": 5, "half_life2": 5}),
            json!({"mode": "grid"}),
            json!({"mode": "grid", "n0": 4}),
            json!({"mode": "grid", "n0": 400, "t": 25}),
        ] {
            let mut s = session(style);
            let mut a = args.clone();
            a["style"] = json!(style);
            run(&mut s, a);
            let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
            assert!(sc.validate().is_empty(), "{:?}", sc.validate());
            let lint = call(&mut s, "lint_scene", json!({})).unwrap();
            let iss = lint.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
            assert!(iss.is_empty(), "{style} {args}: {iss:#?}");
        }
    }
}

#[test]
fn flat_has_no_plate_and_the_tool_is_registered() {
    let ids = |s: &Session| -> Vec<String> { s.scene()["objects"].as_array().unwrap().iter().filter_map(|o| o["id"].as_str().map(String::from)).collect() };
    let mut a = session("2.5d");
    run(&mut a, json!({}));
    let mut fl = session("flat");
    run(&mut fl, json!({"style": "flat"}));
    assert!(ids(&a).iter().any(|i| i.starts_with("plate_nu_picture")));
    assert!(!ids(&fl).iter().any(|i| i.contains("plate_nu_picture_")));
    assert!(prayog_tools::find_tool("phys_nuclear").is_some());
}
