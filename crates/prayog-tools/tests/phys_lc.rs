//! `phys_lc`: closed forms (undamped, under, critical, over), energy conservation, regime selection, errors,
//! scene validity, lint in both looks and the CAS check.
use prayog_core::Scene;
use prayog_tools::physics::lc;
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
    call(s, "phys_lc", args.clone()).unwrap_or_else(|e| panic!("phys_lc {args} failed: {e}"))
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-9 * (1.0 + b.abs()), "{a} vs {b}");
}
fn f(o: &Outcome, key: &str) -> f64 {
    o.data[key].as_f64().unwrap_or_else(|| panic!("data.{key} missing: {}", o.data))
}
fn texts(s: &Session) -> Vec<String> {
    s.scene()["objects"].as_array().unwrap().iter().filter_map(|o| o["text"].as_str().map(String::from)).collect()
}

#[test]
fn undamped_closed_forms_and_energy_conserved() {
    // L = 0.1 H, C = 100 uF: w0 = sqrt(1e5) = 316.2 rad/s; q0 = 1 mC
    let w0 = 1.0 / (0.1f64 * 1e-4).sqrt();
    for t in [0.0, 0.0007, 0.002, 0.00497, 0.01, 0.019] {
        let o = run(&mut session("2.5d"), json!({"mode": "lc", "l": 0.1, "c": 1e-4, "v0": 10, "t": t}));
        near(f(&o, "omega0"), w0);
        near(f(&o, "q"), 1e-3 * (w0 * t).cos());
        near(f(&o, "i"), -1e-3 * w0 * (w0 * t).sin());
        // total energy is constant = q0^2 / 2C = 5 mJ
        near(f(&o, "u_total"), 5e-3);
        near(f(&o, "u_c") + f(&o, "u_l"), f(&o, "u0"));
        near(f(&o, "u_lost"), 0.0);
        assert_eq!(o.data["regime"], json!("undamped"));
    }
    let o = run(&mut session("2.5d"), json!({}));
    near(f(&o, "f"), w0 / std::f64::consts::TAU);
    near(f(&o, "period"), std::f64::consts::TAU / w0);
    // default marker T/8: both stores hold half the energy
    near(f(&o, "t"), f(&o, "period") / 8.0);
    near(f(&o, "u_c"), 2.5e-3);
    near(f(&o, "u_l"), 2.5e-3);
    // q0 wins over v0
    let o = run(&mut session("2.5d"), json!({"q0": 2e-3, "v0": 99, "t": 0}));
    near(f(&o, "q"), 2e-3);
    near(f(&o, "u_c"), 2e-3 * 2e-3 / 2e-4);
}

#[test]
fn damped_closed_forms_and_regimes() {
    // L = 0.1, C = 1e-4: Rc = 2 sqrt(L/C) = 2 sqrt(1000) = 63.2456
    let rc = 2.0 * 1000.0f64.sqrt();
    near(lc::r_crit(0.1, 1e-4), rc);
    assert_eq!(lc::regime(0.1, 1e-4, 20.0), lc::Regime::Under);
    assert_eq!(lc::regime(0.1, 1e-4, rc), lc::Regime::Critical);
    assert_eq!(lc::regime(0.1, 1e-4, 200.0), lc::Regime::Over);
    let q0 = 1e-3;
    // underdamped
    let o = run(&mut session("2.5d"), json!({"mode": "lcr", "r": 20, "t": 0.004}));
    assert_eq!(o.data["regime"], json!("under"));
    let (a, w0) = (100.0, 1e5f64.sqrt());
    let wd = (w0 * w0 - a * a).sqrt();
    near(f(&o, "alpha"), a);
    near(f(&o, "omega_d"), wd);
    let t = 0.004;
    near(f(&o, "q"), q0 * (-a * t).exp() * ((wd * t).cos() + a / wd * (wd * t).sin()));
    // critical: q = q0 (1 + a t) e^(-a t) with a = w0
    let o = run(&mut session("2.5d"), json!({"mode": "lcr", "r": rc, "t": 0.004}));
    assert_eq!(o.data["regime"], json!("critical"));
    near(f(&o, "q"), q0 * (1.0 + w0 * t) * (-w0 * t).exp());
    near(f(&o, "i"), -q0 * w0 * w0 * t * (-w0 * t).exp());
    // over: R = 200, a = 1000, b = sqrt(a^2 - w0^2)
    let o = run(&mut session("2.5d"), json!({"mode": "lcr", "r": 200, "t": 0.004}));
    assert_eq!(o.data["regime"], json!("over"));
    let (a, b) = (1000.0f64, (1e6f64 - 1e5).sqrt());
    near(f(&o, "q"), q0 * (-a * t).exp() * ((b * t).cosh() + a / b * (b * t).sinh()));
    // damped: energy is lost, never gained; total + lost = U0
    assert!(f(&o, "u_lost") > 0.0);
    near(f(&o, "u_total") + f(&o, "u_lost"), f(&o, "u0"));
    // r = 0 in lcr reduces to the undamped form
    let o = run(&mut session("2.5d"), json!({"mode": "lcr", "r": 0, "t": 0.002}));
    near(f(&o, "q"), q0 * (w0 * 0.002).cos());
    near(f(&o, "u_lost"), 0.0);
    // default R is below critical
    let o = run(&mut session("2.5d"), json!({"mode": "lcr"}));
    assert_eq!(o.data["regime"], json!("under"));
}

#[test]
fn solution_obeys_the_circuit_equation_and_initial_conditions() {
    // L q'' + R q' + q / C = 0, q(0) = q0, q'(0) = 0 in all three regimes (central differences)
    let (l, c, q0) = (0.1f64, 1e-4f64, 1e-3f64);
    for r in [0.0, 20.0, 2.0 * (l / c).sqrt(), 200.0] {
        near(lc::charge(l, c, r, q0, 0.0), q0);
        assert!(lc::current(l, c, r, q0, 0.0).abs() < 1e-12);
        let (t, h) = (0.003, 1e-7);
        let qf = |x: f64| lc::charge(l, c, r, q0, x);
        let qdd = (qf(t + h) - 2.0 * qf(t) + qf(t - h)) / (h * h);
        let qd = (qf(t + h) - qf(t - h)) / (2.0 * h);
        let resid = l * qdd + r * qd + qf(t) / c;
        assert!(resid.abs() < 1e-3 * (l * qdd.abs() + qf(t).abs() / c + 1e-9), "r={r}: residual {resid}");
        // the stated current is dq/dt
        assert!((lc::current(l, c, r, q0, t) - qd).abs() < 1e-6 * (1.0 + qd.abs()), "r={r}");
    }
}

#[test]
fn readouts_and_labels_on_the_scene() {
    let mut s = session("2.5d");
    run(&mut s, json!({}));
    let tx = texts(&s);
    assert!(tx.iter().any(|t| t.contains("ω0 = 1/sqrt(LC) = 316")), "{tx:?}");
    assert!(tx.iter().any(|t| t.starts_with("f = 50.3 Hz")), "{tx:?}");
    assert!(tx.iter().any(|t| t == "undamped (R = 0)"), "{tx:?}");
    assert!(tx.iter().any(|t| t == "U_C") && tx.iter().any(|t| t == "U_L") && tx.iter().any(|t| t == "total"));
    let mut s = session("2.5d");
    run(&mut s, json!({"mode": "lcr", "r": 200}));
    let tx = texts(&s);
    assert!(tx.iter().any(|t| t.starts_with("overdamped, R > Rc")), "{tx:?}");
    assert!(tx.iter().any(|t| t == "lost"));
}

#[test]
fn errors_and_limits() {
    let mut s = session("2.5d");
    let e = |s: &mut Session, a: Value| call(s, "phys_lc", a.clone()).err().unwrap_or_else(|| panic!("{a} should fail")).to_string();
    assert!(e(&mut s, json!({"mode": "star"})).contains("unknown mode"));
    assert!(e(&mut s, json!({"l": 0})).contains("positive"));
    assert!(e(&mut s, json!({"c": -1})).contains("positive"));
    assert!(e(&mut s, json!({"mode": "lcr", "r": -5})).contains("negative"));
    assert!(e(&mut s, json!({"r": 5})).contains("lcr"));
    assert!(e(&mut s, json!({"v0": 0})).contains("zero"));
    assert!(e(&mut s, json!({"t": -1})).contains("negative"));
    assert!(e(&mut s, json!({"t": 5})).contains("span"));
}

#[test]
fn cas_confirms_the_formulas() {
    let cas = |v: Value| -> Value {
        let a: prayog_tools::tools::legacy::CasArgs = serde_json::from_value(v).unwrap();
        prayog_tools::tools::cas::run_cas(&a).unwrap().data
    };
    let d = |e: &str| cas(json!({"op": "derivative", "expr": e, "var": "t"}))["result"].as_str().unwrap().to_string();
    // undamped: i = dq/dt = -q0 w sin(w t)
    let o = cas(json!({"op": "equivalent", "expr": d("Q*cos(w*t)"), "other": "-Q*w*sin(w*t)", "var": "t"}));
    assert_eq!(o["equivalent"], json!(true), "{o}");
    // critical: q = Q (1 + a t) e^(-a t) has i = -Q a^2 t e^(-a t)
    let o = cas(json!({"op": "equivalent", "expr": d("Q*(1+a*t)*exp(-a*t)"), "other": "-Q*a^2*t*exp(-a*t)", "var": "t"}));
    assert_eq!(o["equivalent"], json!(true), "{o}");
    // underdamped with w^2 = w0^2 - a^2: i = -Q (w0^2 / w) e^(-a t) sin(w t) (w0^2 written as w^2 + a^2)
    let o = cas(json!({"op": "equivalent", "expr": d("Q*exp(-a*t)*(cos(w*t)+a/w*sin(w*t))"), "other": "-Q*(w^2+a^2)/w*exp(-a*t)*sin(w*t)", "var": "t"}));
    assert_eq!(o["equivalent"], json!(true), "{o}");
    // the check can fail
    let o = cas(json!({"op": "equivalent", "expr": d("Q*cos(w*t)"), "other": "Q*w*sin(w*t)", "var": "t"}));
    assert_eq!(o["equivalent"], json!(false), "{o}");
}

#[test]
fn lint_clean_in_both_looks_and_scene_valid() {
    for style in ["2.5d", "flat"] {
        for args in [
            json!({}),
            json!({"show_i": true}),
            json!({"t": 0}),
            json!({"t": 0.0199}),
            json!({"mode": "lcr"}),
            json!({"mode": "lcr", "show_i": true, "r": 8}),
            json!({"mode": "lcr", "r": 63.245553203367585}),
            json!({"mode": "lcr", "r": 200, "t": 0.001}),
            json!({"mode": "lcr", "r": 0}),
            json!({"l": 2e-3, "c": 2e-7, "v0": -5}),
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
    assert!(ids(&a).iter().any(|i| i.starts_with("plate_lc_circuit")));
    assert!(!ids(&fl).iter().any(|i| i.contains("plate_lc_circuit_")));
    assert!(prayog_tools::find_tool("phys_lc").is_some());
}
