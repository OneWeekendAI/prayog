//! `phys_photoelectric`: closed forms (hf, KE_max, V0, threshold, slope h/e), no-emission readout, errors, lint in both looks
//! and the CAS check of the formulas.
use prayog_tools::physics::photoelectric as pe;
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
    call(s, "phys_photoelectric", args.clone()).unwrap_or_else(|e| panic!("phys_photoelectric {args} failed: {e}"))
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
fn ke_max_closed_form() {
    let mut s = session("2.5d");
    // 400 nm: hf = 1239.84198 / 400 = 3.09960 eV; phi 2.3 -> KE 0.7996 eV (0.8 eV)
    let o = run(&mut s, json!({"mode": "ke", "wavelength_nm": 400, "phi_ev": 2.3}));
    near(f(&o, "photon_ev"), 1239.84198 / 400.0, 1e-9);
    near(f(&o, "ke_max_ev"), 1239.84198 / 400.0 - 2.3, 1e-9);
    assert!((f(&o, "ke_max_ev") - 0.8).abs() < 1e-3);
    near(f(&o, "stopping_v"), f(&o, "ke_max_ev"), 1e-12);
    near(f(&o, "ke_max_j"), f(&o, "ke_max_ev") * 1.602176634e-19, 1e-12);
    assert_eq!(o.data["emits"], json!(true));
    assert!(texts(&s).iter().any(|t| t.contains("= 0.8 eV")), "{:?}", texts(&s));
    // the hf from the frequency agrees with the wavelength route
    near(pe::photon_ev(pe::freq_of_wavelength(400.0)), 1239.84198 / 400.0, 1e-7); // hc is rounded to 9 digits
    // default phi is sodium, 2.3 eV; metals by name
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"wavelength_nm": 400}));
    near(f(&o, "phi_ev"), 2.3, 1e-12);
    let o = run(&mut session("2.5d"), json!({"wavelength_nm": 250, "metal": "Zn"}));
    near(f(&o, "phi_ev"), 4.3, 1e-12);
    // f_hz route
    let o = run(&mut session("2.5d"), json!({"f_hz": 1e15, "phi_ev": 2.3}));
    near(f(&o, "ke_max_ev"), 6.62607015e-34 * 1e15 / 1.602176634e-19 - 2.3, 1e-9);
}

#[test]
fn threshold_and_no_emission() {
    // f0 = phi / h; lambda0 = hc / phi
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"wavelength_nm": 600, "phi_ev": 2.3}));
    near(f(&o, "f0_hz"), 2.3 * 1.602176634e-19 / 6.62607015e-34, 1e-9);
    near(f(&o, "lambda0_nm"), 1239.84198 / 2.3, 1e-9);
    assert_eq!(o.data["emits"], json!(false));
    near(f(&o, "ke_max_ev"), 0.0, 1e-12);
    near(f(&o, "stopping_v"), 0.0, 1e-12);
    assert!(texts(&s).iter().any(|t| t.contains("no emission")), "{:?}", texts(&s));
    // exactly at threshold: no emission, no error
    let o = run(&mut session("flat"), json!({"wavelength_nm": 1239.84198 / 2.3, "phi_ev": 2.3, "style": "flat"}));
    near(f(&o, "ke_max_ev"), 0.0, 1e-12);
    // just above: emission
    let o = run(&mut session("2.5d"), json!({"wavelength_nm": 1239.84198 / 2.3 - 5.0, "phi_ev": 2.3}));
    assert_eq!(o.data["emits"], json!(true));
}

#[test]
fn graph_slope_is_h_over_e_and_iv_stops_at_v0() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "graph", "wavelength_nm": 400, "metal": "na", "metal2": "zn"}));
    near(f(&o, "slope_v_s"), 6.62607015e-34 / 1.602176634e-19, 1e-12);
    near(f(&o, "slope_v_s"), 4.135667696e-15, 1e-9);
    near(f(&o, "intercept_ev"), -2.3, 1e-12);
    near(f(&o, "f0_2_hz"), 4.3 * 1.602176634e-19 / 6.62607015e-34, 1e-9);
    // two points on the line give the slope back
    let (f1, f2) = (8e14, 12e14);
    near((pe::line_ev(f2, 2.3) - pe::line_ev(f1, 2.3)) / (f2 - f1), pe::slope_v_s(), 1e-9);
    // iv: both intensities stop at the same V0; the current is zero at and below -V0 and saturates above
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "iv", "wavelength_nm": 400, "phi_ev": 2.3, "intensity": 2}));
    near(f(&o, "stopping_v"), 1239.84198 / 400.0 - 2.3, 1e-9);
    near(f(&o, "isat_ratio"), 2.0, 1e-12);
    near(pe::current_fraction(-0.8, 0.8, 1.0), 0.0, 1e-12);
    near(pe::current_fraction(-2.0, 0.8, 1.0), 0.0, 1e-12);
    near(pe::current_fraction(5.0, 0.8, 1.0), 1.0, 1e-12);
}

#[test]
fn errors_and_limits() {
    let mut s = session("2.5d");
    let e = |s: &mut Session, a: Value| call(s, "phys_photoelectric", a.clone()).err().unwrap_or_else(|| panic!("{a} should fail")).to_string();
    assert!(e(&mut s, json!({"mode": "star"})).contains("unknown mode"));
    assert!(e(&mut s, json!({"wavelength_nm": -5})).contains("wavelength_nm"));
    assert!(e(&mut s, json!({"f_hz": 0})).contains("f_hz"));
    assert!(e(&mut s, json!({"wavelength_nm": 400, "f_hz": 7e14})).contains("not both"));
    assert!(e(&mut s, json!({"phi_ev": 0})).contains("phi_ev"));
    assert!(e(&mut s, json!({"metal": "unobtainium"})).contains("unknown metal"));
    assert!(e(&mut s, json!({"mode": "iv", "intensity": 0})).contains("intensity"));
}

#[test]
fn cas_confirms_the_formulas() {
    let cas = |v: Value| -> Value {
        let a: prayog_tools::tools::legacy::CasArgs = serde_json::from_value(v).unwrap();
        prayog_tools::tools::cas::run_cas(&a).unwrap().data
    };
    // V0 = KE_max / e = (h f - phi) / e, with phi in joules
    let o = cas(json!({"op": "equivalent", "expr": "(h*f - p)/e", "other": "h*f/e - p/e"}));
    assert_eq!(o["equivalent"], json!(true), "{o}");
    // the slope of KE_max against f is h, whatever phi is
    let o = cas(json!({"op": "equivalent", "expr": "((h*f2 - p) - (h*f1 - p))/(f2 - f1)", "other": "h"}));
    assert_eq!(o["equivalent"], json!(true), "{o}");
    // the threshold: KE_max = 0 at f0 = p / h
    let o = cas(json!({"op": "equivalent", "expr": "h*(p/h) - p", "other": "0"}));
    assert_eq!(o["equivalent"], json!(true), "{o}");
    // the check can fail
    let o = cas(json!({"op": "equivalent", "expr": "((h*f2 - p) - (h*f1 - p))/(f2 - f1)", "other": "h*f1"}));
    assert_eq!(o["equivalent"], json!(false), "{o}");
}

#[test]
fn lint_clean_in_both_looks_and_scene_valid() {
    for style in ["2.5d", "flat"] {
        for args in [
            json!({}),
            json!({"wavelength_nm": 250, "metal": "zn"}),
            json!({"wavelength_nm": 700}),
            json!({"f_hz": 9e14, "phi_ev": 5.65}),
            json!({"mode": "graph"}),
            json!({"mode": "graph", "metal": "cs", "metal2": "pt", "wavelength_nm": 200}),
            json!({"mode": "graph", "wavelength_nm": 800}),
            json!({"mode": "graph", "phi2_ev": 3.5, "f_hz": 1.2e15}),
            json!({"mode": "iv"}),
            json!({"mode": "iv", "intensity": 0.5, "wavelength_nm": 300}),
            json!({"mode": "iv", "wavelength_nm": 800}),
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
    assert!(ids(&a).iter().any(|i| i.starts_with("plate_pe_picture")));
    assert!(!ids(&fl).iter().any(|i| i.contains("plate_pe_picture_")));
    assert!(prayog_tools::find_tool("phys_photoelectric").is_some());
}
