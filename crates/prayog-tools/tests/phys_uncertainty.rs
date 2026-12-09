//! `phys_uncertainty`: closed forms (Dp = hbar / 2 Dx, Dx Dp = hbar / 2), a discrete-FT check, errors, lint in both looks
//! and the CAS check of the formulas.
use prayog_core::Scene;
use prayog_tools::physics::uncertainty as un;
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

const HBAR: f64 = 1.054_571_817e-34;

fn session(style: &str) -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", json!({"x_min": 0, "x_max": 16, "y_min": 0, "y_max": 9, "style": style, "start": 0})).unwrap();
    s
}
fn run(s: &mut Session, args: Value) -> Outcome {
    call(s, "phys_uncertainty", args.clone()).unwrap_or_else(|e| panic!("phys_uncertainty {args} failed: {e}"))
}
fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol * b.abs(), "{a} vs {b}");
}
fn f(o: &Outcome, key: &str) -> f64 {
    o.data[key].as_f64().unwrap_or_else(|| panic!("data.{key} missing: {}", o.data))
}
fn texts(s: &Session) -> Vec<String> {
    s.scene()["objects"].as_array().unwrap().iter().filter_map(|o| o["text"].as_str().map(String::from)).collect()
}

#[test]
fn minimum_packet_product_is_hbar_over_2() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"particle": "electron", "dx": 1, "unit": "angstrom"}));
    near(f(&o, "dp_kg_m_s"), HBAR / (2.0 * 1e-10), 1e-9);
    near(f(&o, "dp_kg_m_s"), 5.273e-25, 1e-3);
    near(f(&o, "product_j_s"), HBAR / 2.0, 1e-9);
    near(f(&o, "product_over_hbar_half"), 1.0, 1e-9);
    near(f(&o, "dv_m_s"), 5.7883e5, 1e-3);
    assert_eq!(o.data["state"], json!("minimum"));
    assert!(texts(&s).iter().any(|t| t.contains("minimum uncertainty")), "{:?}", texts(&s));
    assert!(texts(&s).iter().any(|t| t.contains("5.27e-25")));
    // nm and angstrom agree; halving Dx doubles Dp, the product stays put
    let n1 = run(&mut session("2.5d"), json!({"dx": 0.1, "unit": "nm"}));
    near(f(&n1, "dp_kg_m_s"), f(&o, "dp_kg_m_s"), 1e-9);
    let h = run(&mut session("2.5d"), json!({"dx": 0.5}));
    near(f(&h, "dp_kg_m_s"), 2.0 * f(&o, "dp_kg_m_s"), 1e-9);
    near(f(&h, "product_j_s"), f(&o, "product_j_s"), 1e-9);
    // a heavier particle has the same Dp and a smaller velocity spread
    let p = run(&mut session("2.5d"), json!({"particle": "proton", "dx": 1}));
    near(f(&p, "dp_kg_m_s"), f(&o, "dp_kg_m_s"), 1e-9);
    near(f(&o, "dv_m_s") / f(&p, "dv_m_s"), 1.672621923690e-27 / 9.1093837015e-31, 1e-9);
}

#[test]
fn chirped_packet_and_second_packet_show_the_inequality() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"dx": 1, "factor": 1.5, "dx2": 2}));
    near(f(&o, "product_over_hbar_half"), 1.5, 1e-9);
    assert!(f(&o, "product_j_s") > f(&o, "hbar_over_2"));
    assert_eq!(o.data["state"], json!("chirped"));
    near(f(&o, "dp2_kg_m_s"), f(&o, "dp_kg_m_s") / 2.0, 1e-9);
    near(f(&o, "product2_j_s"), f(&o, "product_j_s"), 1e-9);
    assert!(texts(&s).iter().any(|t| t.contains("dashed")));
    // the closed forms
    near(un::product_factor(un::curvature_for_factor(1.5)), 1.5, 1e-12);
    assert!(un::sigma_p(1e-10, 0.7) * 1e-10 > HBAR / 2.0);
}

#[test]
fn discrete_fourier_transform_gives_hbar_over_2() {
    // hbar = 1, sx = 1: the DFT of the sampled Gaussian has sp = 1/2, so sx sp = 1/2 = hbar / 2
    let (sx, sp) = un::numeric_spreads(0.0, 512, 16.0);
    near(sx, 1.0, 1e-3);
    near(sp, 0.5, 1e-3);
    near(sx * sp, 0.5, 1e-3);
    // a phase-curved packet: sx sp = sqrt(1 + b^2) / 2, always above 1/2
    for b in [0.5, 1.0, 2.0] {
        let (sx, sp) = un::numeric_spreads(b, 512, 16.0);
        near(sx * sp, (1.0 + b * b).sqrt() / 2.0, 2e-3);
        assert!(sx * sp > 0.5);
    }
}

#[test]
fn errors_and_limits() {
    let mut s = session("2.5d");
    let e = |s: &mut Session, a: Value| call(s, "phys_uncertainty", a.clone()).err().unwrap_or_else(|| panic!("{a} should fail")).to_string();
    assert!(e(&mut s, json!({"dx": 0})).contains("positive"));
    assert!(e(&mut s, json!({"dx": -1})).contains("positive"));
    assert!(e(&mut s, json!({"particle": "muon"})).contains("unknown particle"));
    assert!(e(&mut s, json!({"unit": "parsec"})).contains("unknown unit"));
    assert!(e(&mut s, json!({"factor": 0.5})).contains("at least 1"));
    assert!(e(&mut s, json!({"dx": 1, "dx2": 50})).contains("factor 10"));
    assert!(e(&mut s, json!({"dx": 0.001})).contains("0.3 c"));
}

#[test]
fn cas_confirms_the_formulas() {
    let cas = |v: Value| -> Value {
        let a: prayog_tools::tools::legacy::CasArgs = serde_json::from_value(v).unwrap();
        prayog_tools::tools::cas::run_cas(&a).unwrap().data
    };
    // Dp = hbar / (2 Dx) gives Dx Dp = hbar / 2
    let o = cas(json!({"op": "equivalent", "expr": "s*(h/(2*s))", "other": "h/2"}));
    assert_eq!(o["equivalent"], json!(true), "{o}");
    // the chirped packet: sx sp = (hbar / 2) sqrt(1 + b^2)
    let o = cas(json!({"op": "equivalent", "expr": "s*(h*sqrt(1+b^2)/(2*s))", "other": "h*sqrt(1+b^2)/2"}));
    assert_eq!(o["equivalent"], json!(true), "{o}");
    // the check can fail
    let o = cas(json!({"op": "equivalent", "expr": "s*(h/(2*s))", "other": "h"}));
    assert_eq!(o["equivalent"], json!(false), "{o}");
}

#[test]
fn lint_clean_in_both_looks_and_scene_valid() {
    for style in ["2.5d", "flat"] {
        for args in [
            json!({}),
            json!({"dx": 0.5, "unit": "nm"}),
            json!({"dx": 1, "factor": 2}),
            json!({"dx": 1, "dx2": 2}),
            json!({"dx": 1, "dx2": 0.5, "factor": 1.4}),
            json!({"particle": "proton", "dx": 1}),
            json!({"particle": "alpha", "dx": 0.05, "unit": "nm"}),
            json!({"particle": "neutron", "dx": 3}),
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
    assert!(ids(&a).iter().any(|i| i.starts_with("plate_un_picture")));
    assert!(!ids(&fl).iter().any(|i| i.contains("plate_un_picture_")));
    assert!(prayog_tools::find_tool("phys_uncertainty").is_some());
}
