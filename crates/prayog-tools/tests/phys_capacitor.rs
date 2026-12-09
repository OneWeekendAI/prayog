//! `phys_capacitor`: closed forms (series, parallel, dielectric, energy, charge sharing), errors, scene validity, lint in both
//! looks and the CAS check of the formulas.
use prayog_tools::physics::capacitor as cp;
use prayog_tools::{call, Outcome, Session};
use prayog_core::Scene;
use serde_json::{json, Value};

fn session(style: &str) -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", json!({"x_min": 0, "x_max": 16, "y_min": 0, "y_max": 9, "style": style, "start": 0})).unwrap();
    s
}
fn run(s: &mut Session, args: Value) -> Outcome {
    call(s, "phys_capacitor", args.clone()).unwrap_or_else(|e| panic!("phys_capacitor {args} failed: {e}"))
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
fn series_and_parallel_equivalent() {
    let mut s = session("2.5d");
    // 1/C = 1/2 + 1/3 + 1/6 = 1  ->  1 uF
    let o = run(&mut s, json!({"mode": "series", "c": [2, 3, 6], "v": 12}));
    near(f(&o, "c_eq"), 1e-6);
    near(f(&o, "q_total"), 12e-6);
    near(f(&o, "u"), 0.5 * 1e-6 * 144.0);
    let v: Vec<f64> = o.data["v_each"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
    near(v[0], 6.0);
    near(v[1], 4.0);
    near(v[2], 2.0);
    near(v.iter().sum::<f64>(), 12.0);
    assert!(texts(&s).iter().any(|t| t.contains("C_eq = 1 µF")), "{:?}", texts(&s));
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "parallel", "c": [2, 3, 6], "v": 12}));
    near(f(&o, "c_eq"), 11e-6);
    near(f(&o, "q_total"), 132e-6);
    near(f(&o, "u"), 0.5 * 11e-6 * 144.0);
    assert!(texts(&s).iter().any(|t| t.contains("C_eq = 11 µF")));
    near(cp::series(&[4e-6, 4e-6]), 2e-6);
    near(cp::parallel(&[4e-6, 4e-6]), 8e-6);
}

#[test]
fn dielectric_slab_formula() {
    let mut s = session("2.5d");
    // 100 cm^2, 1 mm: C0 = eps0 * 0.01 / 0.001
    let o = run(&mut s, json!({"mode": "dielectric", "k": 4, "inserted": 1}));
    near(f(&o, "c0"), 8.8541878128e-12 * 0.01 / 0.001);
    near(f(&o, "c"), 4.0 * f(&o, "c0"));
    // battery on: V fixed, Q grows by K
    near(f(&o, "q_after"), 4.0 * f(&o, "q_before"));
    near(f(&o, "v_after"), 12.0);
    near(f(&o, "u_after"), 4.0 * f(&o, "u_before"));
    // half in: C = C0 (1 + f (K-1)) = 2.5 C0
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "dielectric", "k": 4, "inserted": 0.5}));
    near(f(&o, "ratio"), 2.5);
    // battery off: Q fixed, V falls by the same factor, U falls
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "dielectric", "k": 4, "inserted": 0.5, "fixed": "q"}));
    near(f(&o, "q_after"), f(&o, "q_before"));
    near(f(&o, "v_after"), 12.0 / 2.5);
    near(f(&o, "u_after"), f(&o, "u_before") / 2.5);
    // no slab: nothing changes
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "dielectric", "inserted": 0}));
    near(f(&o, "ratio"), 1.0);
}

#[test]
fn charge_sharing_loss_matches_closed_form() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "sharing", "c": [4, 2], "v": 12, "v2": 0}));
    near(f(&o, "q_total"), 48e-6);
    near(f(&o, "v_final"), 8.0);
    near(f(&o, "q1_after"), 32e-6);
    near(f(&o, "q2_after"), 16e-6);
    near(f(&o, "u_before"), 0.5 * 4e-6 * 144.0);
    near(f(&o, "u_after"), 0.5 * 6e-6 * 64.0);
    // lost = U_before - U_after = C1 C2 / (2 (C1 + C2)) (V1 - V2)^2 = 4*2/(12) * 144 uJ = 96 uJ
    near(f(&o, "energy_lost"), 96e-6);
    near(f(&o, "energy_lost"), f(&o, "loss_closed_form"));
    assert!(f(&o, "energy_lost") > 0.0);
    // like plates joined, two charged capacitors, one reversed
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "sharing", "c": [3, 5], "v": 10, "v2": -4}));
    near(f(&o, "v_final"), (30.0 - 20.0) / 8.0);
    near(f(&o, "energy_lost"), f(&o, "loss_closed_form"));
    near(cp::sharing_loss(3e-6, 10.0, 5e-6, -4.0), 3e-6 * 5e-6 / (2.0 * 8e-6) * 196.0);
    // equal voltages lose nothing
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "sharing", "c": [3, 5], "v": 7, "v2": 7}));
    near(f(&o, "energy_lost"), 0.0);
}

#[test]
fn errors_and_limits() {
    let mut s = session("2.5d");
    let e = |s: &mut Session, a: Value| call(s, "phys_capacitor", a.clone()).err().unwrap_or_else(|| panic!("{a} should fail")).to_string();
    assert!(e(&mut s, json!({"mode": "star"})).contains("unknown mode"));
    assert!(e(&mut s, json!({"c": [2]})).contains("2 to 4"));
    assert!(e(&mut s, json!({"c": [2, -1]})).contains("positive"));
    assert!(e(&mut s, json!({"v": 0})).contains("zero"));
    assert!(e(&mut s, json!({"mode": "sharing", "c": [1, 2, 3]})).contains("exactly 2"));
    assert!(e(&mut s, json!({"mode": "dielectric", "k": 0.5})).contains("at least 1"));
    assert!(e(&mut s, json!({"mode": "dielectric", "inserted": 1.5})).contains("between 0 and 1"));
    assert!(e(&mut s, json!({"mode": "dielectric", "fixed": "x"})).contains("fixed"));
}

#[test]
fn cas_confirms_the_formulas() {
    let cas = |v: Value| -> Value {
        let a: prayog_tools::tools::legacy::CasArgs = serde_json::from_value(v).unwrap();
        prayog_tools::tools::cas::run_cas(&a).unwrap().data
    };
    // U before - U after = C1 C2 (V1-V2)^2 / (2 (C1+C2)) for the sharing result V = (C1 V1 + C2 V2)/(C1+C2)
    let o = cas(json!({"op": "equivalent", "expr": "a*x^2/2 + b*y^2/2 - (a+b)*((a*x+b*y)/(a+b))^2/2", "other": "a*b*(x-y)^2/(2*(a+b))"}));
    assert_eq!(o["equivalent"], json!(true), "{o}");
    // series of two: 1/(1/a + 1/b) = a b / (a + b)
    let o = cas(json!({"op": "equivalent", "expr": "1/(1/a+1/b)", "other": "a*b/(a+b)"}));
    assert_eq!(o["equivalent"], json!(true), "{o}");
    // the check can fail
    let o = cas(json!({"op": "equivalent", "expr": "1/(1/a+1/b)", "other": "a+b"}));
    assert_eq!(o["equivalent"], json!(false), "{o}");
}

#[test]
fn lint_clean_in_both_looks_and_scene_valid() {
    for style in ["2.5d", "flat"] {
        for args in [
            json!({}),
            json!({"mode": "series", "c": [10, 10], "v": -6}),
            json!({"mode": "series", "c": [1, 2, 3, 4]}),
            json!({"mode": "parallel"}),
            json!({"mode": "parallel", "c": [1, 2, 3, 4], "v": 5}),
            json!({"mode": "dielectric"}),
            json!({"mode": "dielectric", "inserted": 0.3, "fixed": "q"}),
            json!({"mode": "dielectric", "inserted": 0}),
            json!({"mode": "sharing"}),
            json!({"mode": "sharing", "c": [1, 9], "v": 5, "v2": -5}),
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
    assert!(ids(&a).iter().any(|i| i.starts_with("plate_cp_picture")));
    assert!(!ids(&fl).iter().any(|i| i.contains("plate_cp_picture_")));
    assert!(prayog_tools::find_tool("phys_capacitor").is_some());
}
