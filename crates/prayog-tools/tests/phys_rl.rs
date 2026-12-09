//! `phys_rl`: closed forms (growth, decay, tau, V_L, energy), errors, scene validity, lint in both looks and the CAS check.
use prayog_core::Scene;
use prayog_tools::physics::rl;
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
    call(s, "phys_rl", args.clone()).unwrap_or_else(|e| panic!("phys_rl {args} failed: {e}"))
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
fn growth_closed_forms() {
    let mut s = session("2.5d");
    // V = 12, R = 10, L = 0.5: tau = 50 ms, I = 1.2 A
    let o = run(&mut s, json!({"v": 12, "r": 10, "l": 0.5, "t": 0.05}));
    near(f(&o, "tau"), 0.05);
    let e1 = (-1.0f64).exp();
    near(f(&o, "i"), 1.2 * (1.0 - e1));
    near(f(&o, "i_tau"), 1.2 * 0.632_120_558_828_557_7);
    near(f(&o, "tau_fraction"), 0.632_120_558_828_557_7);
    // V_L = L di/dt = V e^(-t/tau) and V_L + V_R = V
    near(f(&o, "v_l"), 12.0 * e1);
    near(f(&o, "v_l") + f(&o, "v_r"), 12.0);
    near(f(&o, "u"), 0.5 * 0.5 * f(&o, "i") * f(&o, "i"));
    // t = 0: no current yet, the whole emf is across the inductor
    let o = run(&mut session("2.5d"), json!({"t": 0}));
    near(f(&o, "i"), 0.0);
    near(f(&o, "v_l"), 12.0);
    near(f(&o, "u"), 0.0);
    // default marker is 2 tau
    let o = run(&mut session("2.5d"), json!({}));
    near(f(&o, "t"), 0.1);
    near(f(&o, "i"), 1.2 * (1.0 - (-2.0f64).exp()));
    // the helper agrees with the closed form
    near(rl::growth(12.0, 10.0, 0.5, 0.05), 1.2 * (1.0 - e1));
    near(rl::tau(0.5, 10.0), 0.05);
    near(rl::energy(2.0, 3.0), 9.0);
}

#[test]
fn decay_closed_forms() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "decay", "v": 12, "r": 10, "l": 0.5, "t": 0.05}));
    let e1 = (-1.0f64).exp();
    near(f(&o, "i"), 1.2 * e1);
    near(f(&o, "i_tau"), 1.2 * 0.367_879_441_171_442_3);
    near(f(&o, "tau_fraction"), 0.367_879_441_171_442_3);
    // V_L = L di/dt = -I0 R e^(-t/tau), V_L + V_R = 0
    near(f(&o, "v_l"), -12.0 * e1);
    near(f(&o, "v_l") + f(&o, "v_r"), 0.0);
    near(f(&o, "u"), 0.5 * 0.5 * (1.2 * e1) * (1.2 * e1));
    // explicit starting current
    let o = run(&mut session("2.5d"), json!({"mode": "decay", "i0": 3, "r": 4, "l": 2, "t": 0}));
    near(f(&o, "i"), 3.0);
    near(f(&o, "u"), 0.5 * 2.0 * 9.0);
    near(f(&o, "v_l"), -12.0);
}

#[test]
fn readouts_and_labels_on_the_scene() {
    let mut s = session("2.5d");
    run(&mut s, json!({"t": 0.05}));
    let tx = texts(&s);
    assert!(tx.iter().any(|t| t.contains("tau = L/R = 50 ms")), "{tx:?}");
    assert!(tx.iter().any(|t| t == "63.2%"), "{tx:?}");
    assert!(tx.iter().any(|t| t.contains("U = 1/2 L i^2")), "{tx:?}");
    let mut s = session("2.5d");
    run(&mut s, json!({"mode": "decay"}));
    assert!(texts(&s).iter().any(|t| t == "36.8%"));
}

#[test]
fn errors_and_limits() {
    let mut s = session("2.5d");
    let e = |s: &mut Session, a: Value| call(s, "phys_rl", a.clone()).err().unwrap_or_else(|| panic!("{a} should fail")).to_string();
    assert!(e(&mut s, json!({"mode": "star"})).contains("unknown mode"));
    assert!(e(&mut s, json!({"r": 0})).contains("positive"));
    assert!(e(&mut s, json!({"l": -1})).contains("positive"));
    assert!(e(&mut s, json!({"v": 0})).contains("zero"));
    assert!(e(&mut s, json!({"t": -1})).contains("negative"));
    assert!(e(&mut s, json!({"t": 5})).contains("10 tau"));
    assert!(e(&mut s, json!({"mode": "decay", "v": 0})).contains("zero"));
}

#[test]
fn cas_confirms_the_formulas() {
    let cas = |v: Value| -> Value {
        let a: prayog_tools::tools::legacy::CasArgs = serde_json::from_value(v).unwrap();
        prayog_tools::tools::cas::run_cas(&a).unwrap().data
    };
    let d = |e: &str| cas(json!({"op": "derivative", "expr": e, "var": "t"}))["result"].as_str().unwrap().to_string();
    // growth: V_L = L di/dt = V e^(-t/tau) with tau = L/R
    let dg = d("(V/R)*(1-exp(-t*R/L))");
    let o = cas(json!({"op": "equivalent", "expr": format!("L*({dg})"), "other": "V*exp(-t*R/L)", "var": "t"}));
    assert_eq!(o["equivalent"], json!(true), "{o}");
    // decay: V_L = -I0 R e^(-t/tau)
    let dd = d("I0*exp(-t*R/L)");
    let o = cas(json!({"op": "equivalent", "expr": format!("L*({dd})"), "other": "-I0*R*exp(-t*R/L)", "var": "t"}));
    assert_eq!(o["equivalent"], json!(true), "{o}");
    // the check can fail
    let o = cas(json!({"op": "equivalent", "expr": format!("L*({dg})"), "other": "V*exp(-t*L/R)", "var": "t"}));
    assert_eq!(o["equivalent"], json!(false), "{o}");
}

#[test]
fn lint_clean_in_both_looks_and_scene_valid() {
    for style in ["2.5d", "flat"] {
        for args in [
            json!({}),
            json!({"mode": "decay"}),
            json!({"t": 0}),
            json!({"t": 0.25}),
            json!({"mode": "decay", "t": 0.5}),
            json!({"v": -6, "r": 100, "l": 0.01}),
            json!({"mode": "decay", "i0": 2, "r": 1000, "l": 2}),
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
    assert!(ids(&a).iter().any(|i| i.starts_with("plate_rl_circuit")));
    assert!(!ids(&fl).iter().any(|i| i.contains("plate_rl_circuit_")));
    assert!(prayog_tools::find_tool("phys_rl").is_some());
}
