//! `phys_bohr`: closed forms (r_n, E_n, v_n, Rydberg lines H-alpha and Lyman-alpha), emission and absorption, series, errors,
//! lint in both looks and the CAS check of the formulas.
use prayog_tools::physics::bohr as bh;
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
    call(s, "phys_bohr", args.clone()).unwrap_or_else(|e| panic!("phys_bohr {args} failed: {e}"))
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
fn orbits_closed_forms() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "orbits", "n": 2}));
    near(f(&o, "r_n_a0"), 4.0, 1e-12); // r_2 = 4 a0
    near(f(&o, "r_n_angstrom"), 4.0 * 0.529177, 1e-12);
    near(f(&o, "e_n_ev"), -13.605693 / 4.0, 1e-12);
    assert!((f(&o, "e_n_ev") + 3.4).abs() < 0.005, "E_2 = -3.4 eV");
    near(f(&o, "v_n_ms"), 2.18769126e6 / 2.0, 1e-9);
    assert!(texts(&s).iter().any(|t| t.contains("-3.4 eV")), "{:?}", texts(&s));
    // Z scales r by 1/Z, E by Z^2, v by Z
    let o = run(&mut session("2.5d"), json!({"n": 3, "z": 2}));
    near(f(&o, "r_n_a0"), 9.0 / 2.0, 1e-12);
    near(f(&o, "e_n_ev"), -13.605693 * 4.0 / 9.0, 1e-12);
    near(f(&o, "v_n_ms"), 2.18769126e6 * 2.0 / 3.0, 1e-9);
    // the default is hydrogen, n = 2
    let o = run(&mut session("2.5d"), json!({}));
    near(f(&o, "z"), 1.0, 1e-12);
    near(f(&o, "n"), 2.0, 1e-12);
}

#[test]
fn rydberg_lines_h_alpha_and_lyman_alpha() {
    // H-alpha: 1/L = R (1/4 - 1/9) -> 656.1 nm (vacuum 656.47 in the full-precision value with reduced mass)
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "levels", "from": 3, "to": 2}));
    let lam = f(&o, "wavelength_nm");
    near(lam, 1e9 / (1.0973731568e7 * (1.0 / 4.0 - 1.0 / 9.0)), 1e-12);
    assert!((lam - 656.1).abs() < 0.05, "{lam}");
    near(f(&o, "delta_ev"), 13.605693 * (1.0 / 4.0 - 1.0 / 9.0), 1e-12);
    near(f(&o, "wavelength_hc_nm"), lam, 1e-4); // hc / dE agrees with the Rydberg formula
    assert_eq!(o.data["kind"], json!("emission"));
    assert_eq!(o.data["region"], json!("visible"));
    // Lyman-alpha 121.5 nm, UV
    let o = run(&mut session("2.5d"), json!({"mode": "levels", "from": 2, "to": 1}));
    let lam = f(&o, "wavelength_nm");
    near(lam, 1e9 / (1.0973731568e7 * 0.75), 1e-12);
    assert!((lam - 121.5).abs() < 0.1, "{lam}");
    assert_eq!(o.data["region"], json!("UV"));
    // He+ (Z = 2): 4 times the energy, a quarter of the wavelength
    let o = run(&mut session("2.5d"), json!({"mode": "levels", "from": 2, "to": 1, "z": 2}));
    near(f(&o, "wavelength_nm"), 1e9 / (1.0973731568e7 * 3.0), 1e-12);
}

#[test]
fn absorption_mirrors_emission() {
    let e = run(&mut session("2.5d"), json!({"mode": "levels", "from": 3, "to": 1}));
    let mut s = session("2.5d");
    let a = run(&mut s, json!({"mode": "levels", "from": 1, "to": 3}));
    assert_eq!(e.data["kind"], json!("emission"));
    assert_eq!(a.data["kind"], json!("absorption"));
    near(f(&a, "delta_ev"), f(&e, "delta_ev"), 1e-12);
    near(f(&a, "wavelength_nm"), f(&e, "wavelength_nm"), 1e-12);
    near(f(&a, "delta_ev"), 13.605693 * (1.0 - 1.0 / 9.0), 1e-12);
    assert!(texts(&s).iter().any(|t| t.contains("absorption")), "{:?}", texts(&s));
    // no transition: just the levels
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "levels"}));
    assert!(o.data.get("delta_ev").is_none());
    assert!(texts(&s).iter().any(|t| t.contains("-13.6 eV")), "{:?}", texts(&s));
}

#[test]
fn series_limits_regions_and_lines() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "series", "series": "balmer"}));
    let ls = o.data["lines"].as_array().unwrap();
    assert_eq!(ls.len(), 5);
    near(ls[0]["wavelength_nm"].as_f64().unwrap(), 1e9 / (1.0973731568e7 * (0.25 - 1.0 / 9.0)), 1e-12);
    assert!((ls[0]["wavelength_nm"].as_f64().unwrap() - 656.1).abs() < 0.05);
    assert_eq!(ls[0]["ni"], json!(3));
    near(f(&o, "limit_nm"), 4.0e9 / 1.0973731568e7, 1e-12); // 364.6 nm
    assert_eq!(o.data["region"], json!("visible"));
    assert_eq!(o.data["limit_region"], json!("UV"));
    // wavelengths fall towards the limit
    let w: Vec<f64> = ls.iter().map(|l| l["wavelength_nm"].as_f64().unwrap()).collect();
    assert!(w.windows(2).all(|p| p[1] < p[0]) && w[4] > f(&o, "limit_nm"));
    let o = run(&mut session("2.5d"), json!({"mode": "series", "series": "lyman", "lines": 3}));
    assert_eq!(o.data["lines"].as_array().unwrap().len(), 3);
    assert_eq!(o.data["region"], json!("UV"));
    near(f(&o, "limit_nm"), 1e9 / 1.0973731568e7, 1e-12); // 91.13 nm
    let o = run(&mut session("2.5d"), json!({"mode": "series", "series": "paschen"}));
    assert_eq!(o.data["region"], json!("IR"));
    near(o.data["lines"][0]["wavelength_nm"].as_f64().unwrap(), 1e9 / (1.0973731568e7 * (1.0 / 9.0 - 1.0 / 16.0)), 1e-12);
}

#[test]
fn errors_and_limits() {
    let mut s = session("2.5d");
    let e = |s: &mut Session, a: Value| call(s, "phys_bohr", a.clone()).err().unwrap_or_else(|| panic!("{a} should fail")).to_string();
    assert!(e(&mut s, json!({"mode": "star"})).contains("unknown mode"));
    assert!(e(&mut s, json!({"n": 0})).contains("n must be a whole number of 1 or more"));
    assert!(e(&mut s, json!({"n": -2})).contains("n must be"));
    assert!(e(&mut s, json!({"n": 6})).contains("1 to 5"));
    assert!(e(&mut s, json!({"n": 2.5})).contains("whole number"));
    assert!(e(&mut s, json!({"z": 0})).contains("z must"));
    assert!(e(&mut s, json!({"z": 1.5})).contains("z must"));
    assert!(e(&mut s, json!({"mode": "levels", "from": 2, "to": 2})).contains("two different levels"));
    assert!(e(&mut s, json!({"mode": "levels", "from": 0, "to": 2})).contains("from = 0"));
    assert!(e(&mut s, json!({"mode": "levels", "from": 3, "to": -1})).contains("to = -1"));
    assert!(e(&mut s, json!({"mode": "levels", "from": 3})).contains("both"));
    assert!(e(&mut s, json!({"mode": "series", "series": "brackett"})).contains("unknown series"));
    assert!(e(&mut s, json!({"mode": "series", "lines": 0})).contains("lines"));
}

#[test]
fn cas_confirms_the_formulas() {
    let cas = |v: Value| -> Value {
        let a: prayog_tools::tools::legacy::CasArgs = serde_json::from_value(v).unwrap();
        prayog_tools::tools::cas::run_cas(&a).unwrap().data
    };
    // r_2 = 4 a0 for Z = 1
    let o = cas(json!({"op": "equivalent", "expr": "2^2*a/1", "other": "4*a"}));
    assert_eq!(o["equivalent"], json!(true), "{o}");
    // E_n = -Ry Z^2 / n^2: the 3 -> 2 gap is Ry Z^2 (1/4 - 1/9) = 5 Ry Z^2 / 36
    let o = cas(json!({"op": "equivalent", "expr": "-R*Z^2/9 - (-R*Z^2/4)", "other": "5*R*Z^2/36"}));
    assert_eq!(o["equivalent"], json!(true), "{o}");
    // the check can fail
    let o = cas(json!({"op": "equivalent", "expr": "-R*Z^2/9 - (-R*Z^2/4)", "other": "R*Z^2/36"}));
    assert_eq!(o["equivalent"], json!(false), "{o}");
    // and the pure functions
    near(bh::radius_a0(2, 1.0), 4.0, 1e-12);
}

#[test]
fn lint_clean_in_both_looks_and_scene_valid() {
    for style in ["2.5d", "flat"] {
        for args in [
            json!({}),
            json!({"n": 1}),
            json!({"n": 5, "z": 3}),
            json!({"mode": "levels"}),
            json!({"mode": "levels", "from": 3, "to": 2}),
            json!({"mode": "levels", "from": 1, "to": 3}),
            json!({"mode": "levels", "from": 6, "to": 5}),
            json!({"mode": "levels", "from": 2, "to": 12, "z": 2}),
            json!({"mode": "levels", "from": 30, "to": 4, "z": 92}),
            json!({"mode": "series"}),
            json!({"mode": "series", "series": "lyman"}),
            json!({"mode": "series", "series": "paschen", "lines": 8}),
            json!({"mode": "series", "series": "lyman", "lines": 8, "z": 2}),
            json!({"mode": "series", "series": "balmer", "lines": 1}),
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
    assert!(ids(&a).iter().any(|i| i.starts_with("plate_bh_picture")));
    assert!(!ids(&fl).iter().any(|i| i.contains("plate_bh_picture_")));
    assert!(prayog_tools::find_tool("phys_bohr").is_some());
}
