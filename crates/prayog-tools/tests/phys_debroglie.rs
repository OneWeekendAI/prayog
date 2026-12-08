//! `phys_debroglie`: closed forms (electron at 100 V, the 0.15 kg ball, n lambda = 2 pi r_n, L = n hbar), errors, lint in both
//! looks and the CAS check of the formulas.
use prayog_tools::physics::debroglie as db;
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
    call(s, "phys_debroglie", args.clone()).unwrap_or_else(|e| panic!("phys_debroglie {args} failed: {e}"))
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
fn electron_100_volts_is_1_226_angstrom() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"particle": "electron", "voltage_v": 100}));
    near(f(&o, "wavelength_angstrom"), 1.226, 1e-3);
    // the textbook shortcut 12.27 / sqrt(V) agrees
    near(f(&o, "wavelength_angstrom"), f(&o, "wavelength_shortcut_angstrom"), 1e-3);
    near(f(&o, "ke_ev"), 100.0, 1e-12);
    near(f(&o, "p_kg_m_s"), (2.0 * 9.1093837015e-31 * 100.0 * 1.602176634e-19f64).sqrt(), 1e-12);
    near(f(&o, "wavelength_m"), 6.62607015e-34 / f(&o, "p_kg_m_s"), 1e-12);
    assert!(f(&o, "ratio_to_atom") > 1.0 && f(&o, "ratio_to_atom") < 1.3, "atomic size");
    assert!(o.data["verdict"].as_str().unwrap().contains("atomic size"));
    assert!(texts(&s).iter().any(|t| t.contains("1.23 A")), "{:?}", texts(&s));
    // the default (nothing given) is this same electron
    let o2 = run(&mut session("2.5d"), json!({}));
    near(f(&o2, "wavelength_m"), f(&o, "wavelength_m"), 1e-12);
    // speed and energy routes agree
    let v = f(&o, "speed_m_s");
    near(f(&run(&mut session("2.5d"), json!({"v_m_s": v})), "wavelength_m"), f(&o, "wavelength_m"), 1e-9);
    near(f(&run(&mut session("2.5d"), json!({"ke_ev": 100})), "wavelength_m"), f(&o, "wavelength_m"), 1e-9);
}

#[test]
fn ball_is_unobservable() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"particle": "ball", "mass_kg": 0.15, "v_m_s": 40}));
    near(f(&o, "wavelength_m"), 6.62607015e-34 / 6.0, 1e-12); // p = 6 kg m/s
    let l = f(&o, "wavelength_m");
    assert!(l > 1.0e-34 && l < 1.2e-34, "{l}");
    assert_eq!(o.data["verdict"], json!("unobservable"));
    assert!(f(&o, "ratio_to_atom") < 1e-23);
    assert!(texts(&s).iter().any(|t| t == "unobservable"));
    // heavier particles at the same energy have shorter waves
    let p = run(&mut session("2.5d"), json!({"particle": "proton", "ke_ev": 100}));
    let e = run(&mut session("2.5d"), json!({"particle": "electron", "ke_ev": 100}));
    near(f(&e, "wavelength_m") / f(&p, "wavelength_m"), (1.672621923690e-27f64 / 9.1093837015e-31).sqrt(), 1e-9);
    // an alpha through 100 V has q = 2e
    let al = run(&mut session("2.5d"), json!({"particle": "alpha", "voltage_v": 100}));
    near(f(&al, "ke_ev"), 200.0, 1e-12);
}

#[test]
fn orbit_standing_wave_n_lambda_is_circumference() {
    for n in 1..=5u32 {
        let mut s = session("2.5d");
        let o = run(&mut s, json!({"mode": "orbit", "n": n}));
        let r_n = f(&o, "r_n_m");
        near(r_n, (n * n) as f64 * 0.529177e-10, 1e-12);
        near(f(&o, "n_wavelength_m"), n as f64 * f(&o, "wavelength_m"), 1e-12);
        near(f(&o, "n_wavelength_m"), 2.0 * std::f64::consts::PI * r_n, 1e-4); // n lambda = 2 pi r_n
        near(f(&o, "circumference_m"), 2.0 * std::f64::consts::PI * r_n, 1e-12);
        // L = m v r = n hbar
        near(f(&o, "angular_momentum"), n as f64 * 1.054571817e-34, 1e-4);
        near(f(&o, "l_over_hbar"), n as f64, 1e-4);
        near(f(&o, "l_quantised"), n as f64 * db::HBAR, 1e-12);
    }
    // the first orbit holds exactly one wavelength: 3.325 A = 2 pi a0
    near(db::orbit_wavelength(1), 3.3249e-10, 1e-3);
}

#[test]
fn errors_and_limits() {
    let mut s = session("2.5d");
    let e = |s: &mut Session, a: Value| call(s, "phys_debroglie", a.clone()).err().unwrap_or_else(|| panic!("{a} should fail")).to_string();
    assert!(e(&mut s, json!({"mode": "star"})).contains("unknown mode"));
    assert!(e(&mut s, json!({"mode": "orbit", "n": 0})).contains("whole number from 1"));
    assert!(e(&mut s, json!({"mode": "orbit", "n": 2.5})).contains("whole number"));
    assert!(e(&mut s, json!({"mode": "orbit", "n": -1})).contains("n must"));
    assert!(e(&mut s, json!({"mode": "orbit", "n": 21})).contains("n must"));
    assert!(e(&mut s, json!({"particle": "muon", "v_m_s": 1000})).contains("unknown particle"));
    assert!(e(&mut s, json!({"particle": "ball", "v_m_s": 3})).contains("mass_kg"));
    assert!(e(&mut s, json!({"particle": "ball", "mass_kg": 0.1})).contains("v_m_s"));
    assert!(e(&mut s, json!({"particle": "ball", "mass_kg": -1, "v_m_s": 3})).contains("positive"));
    assert!(e(&mut s, json!({"particle": "electron", "mass_kg": 1, "v_m_s": 3})).contains("only for `ball`"));
    assert!(e(&mut s, json!({"v_m_s": 1e6, "voltage_v": 100})).contains("only one"));
    assert!(e(&mut s, json!({"particle": "neutron", "voltage_v": 100})).contains("no charge"));
    assert!(e(&mut s, json!({"particle": "proton"})).contains("give one of"));
    assert!(e(&mut s, json!({"v_m_s": 0})).contains("positive"));
    assert!(e(&mut s, json!({"v_m_s": 2e8})).contains("0.3 c"));
}

#[test]
fn cas_confirms_the_formulas() {
    let cas = |v: Value| -> Value {
        let a: prayog_tools::tools::legacy::CasArgs = serde_json::from_value(v).unwrap();
        prayog_tools::tools::cas::run_cas(&a).unwrap().data
    };
    // KE = p^2 / 2m so p = sqrt(2 m KE): lambda = h / sqrt(2 m KE)
    let o = cas(json!({"op": "equivalent", "expr": "h/sqrt(2*m*K)", "other": "h/sqrt(2*K*m)"}));
    assert_eq!(o["equivalent"], json!(true), "{o}");
    // Bohr quantisation: n lambda = 2 pi r with lambda = h/(m v) gives m v r = n h / 2 pi
    let o = cas(json!({"op": "equivalent", "expr": "(2*pi*r)*m*v/(2*pi)", "other": "m*v*r"}));
    assert_eq!(o["equivalent"], json!(true), "{o}");
    // the check can fail
    let o = cas(json!({"op": "equivalent", "expr": "h/sqrt(2*m*K)", "other": "h/sqrt(m*K)"}));
    assert_eq!(o["equivalent"], json!(false), "{o}");
    near(db::wavelength(db::momentum(0.15, 40.0)), 1.1043e-34, 1e-3);
}

#[test]
fn lint_clean_in_both_looks_and_scene_valid() {
    for style in ["2.5d", "flat"] {
        for args in [
            json!({}),
            json!({"particle": "electron", "voltage_v": 10000}),
            json!({"particle": "electron", "ke_ev": 1}),
            json!({"particle": "proton", "ke_ev": 1000}),
            json!({"particle": "neutron", "v_m_s": 2200}),
            json!({"particle": "neutron", "v_m_s": 3}),
            json!({"particle": "alpha", "voltage_v": 5}),
            json!({"particle": "ball", "mass_kg": 0.15, "v_m_s": 40}),
            json!({"particle": "ball", "mass_kg": 1e-9, "v_m_s": 1e-3}),
            json!({"mode": "orbit"}),
            json!({"mode": "orbit", "n": 1}),
            json!({"mode": "orbit", "n": 5}),
            json!({"mode": "orbit", "n": 20}),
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
    assert!(ids(&a).iter().any(|i| i.starts_with("plate_db_picture")));
    assert!(!ids(&fl).iter().any(|i| i.contains("plate_db_picture_")));
    assert!(prayog_tools::find_tool("phys_debroglie").is_some());
}
