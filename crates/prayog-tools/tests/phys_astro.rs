//! `phys_astro`: Kepler's third law for the real planets, parallax d = 1/p, the Wien peak and Stefan's law, Hubble's law and
//! the redshift, the HR classification, errors, lint in both looks and the cards.
use prayog_core::Scene;
use prayog_tools::physics::astro as ast;
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn session(style: &str) -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", json!({"x_min": 0, "x_max": 20, "y_min": 0, "y_max": 9, "style": style, "start": 0})).unwrap();
    s
}
fn run(s: &mut Session, args: Value) -> Outcome {
    call(s, "phys_astro", args.clone()).unwrap_or_else(|e| panic!("phys_astro {args} failed: {e}"))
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
fn kepler_third_law_holds_for_the_real_planets() {
    for p in ast::PLANETS {
        near(ast::kepler_ratio(p.1, p.2), 1.0, 0.01);
    }
    let o = run(&mut session("2.5d"), json!({"mode": "kepler3", "planet": "mars"}));
    assert_eq!(o.data["planet"], "Mars");
    near(f(&o, "a_au"), 1.5237, 1e-9);
    near(f(&o, "ratio"), 1.881_f64.powi(2) / 1.5237_f64.powi(3), 1e-3);
    assert!(f(&o, "max_deviation") < 0.01);
    assert_eq!(o.data["ratios"].as_array().unwrap().len(), 8);
}

#[test]
fn parallax_distance_is_the_inverse() {
    near(ast::parallax_distance_pc(0.25), 4.0, 1e-12);
    let o = run(&mut session("2.5d"), json!({"mode": "parallax", "parallax": 0.1}));
    near(f(&o, "distance_pc"), 10.0, 1e-12);
    near(f(&o, "distance_ly"), 32.615_638, 1e-6);
    let o = run(&mut session("2.5d"), json!({"mode": "parallax", "parallax": 0.768}));
    near(f(&o, "distance_pc"), 1.302, 1e-3);
}

#[test]
fn wien_peak_and_stefan_law() {
    // the Sun, 5778 K: lambda_max = 2.898e-3 / 5778 = 501.5 nm
    near(ast::wien_peak_m(5778.0) * 1e9, 501.5, 1e-3);
    let o = run(&mut session("2.5d"), json!({"mode": "blackbody", "temperatures": [5778, 4000]}));
    let pk = o.data["peak_nm"].as_array().unwrap();
    near(pk[0].as_f64().unwrap(), 501.5, 1e-3);
    near(pk[1].as_f64().unwrap(), 724.4, 1e-3);
    // the Planck curve really peaks at the Wien wavelength
    let t = 5778.0;
    let lp = ast::wien_peak_m(t);
    assert!(ast::planck(lp, t) > ast::planck(lp * 0.97, t) && ast::planck(lp, t) > ast::planck(lp * 1.03, t));
    // sigma T^4 doubles in temperature = sixteen times; the Sun's flux is 63.2 MW/m2
    near(ast::stefan_flux(2.0 * t) / ast::stefan_flux(t), 16.0, 1e-12);
    near(ast::stefan_flux(5772.0) / 1e6, 62.9, 5e-3);
    let fl = o.data["flux_w_m2"].as_array().unwrap();
    near(fl[0].as_f64().unwrap(), 5.670_374_419e-8 * 5778f64.powi(4), 1e-9);
    // L = 4 pi R^2 sigma T^4: the Sun is one solar luminosity, a star of twice the radius four times
    near(ast::luminosity_w(ast::R_SUN_M, 5772.0) / ast::L_SUN_W, 1.0, 5e-3);
    let o2 = run(&mut session("2.5d"), json!({"mode": "blackbody", "temperatures": [5772], "radius": 2}));
    near(o2.data["luminosity_lsun"][0].as_f64().unwrap(), 4.0, 5e-3);
}

#[test]
fn hubble_law_and_redshift() {
    let o = run(&mut session("2.5d"), json!({"mode": "hubble", "h0": 70, "distance": 100}));
    near(f(&o, "velocity_km_s"), 7000.0, 1e-12);
    // small z: v = c z
    near(f(&o, "z"), 7000.0 / 299_792.458, 1e-9);
    near(f(&o, "z_relativistic"), f(&o, "z"), 0.02);
    near(f(&o, "observed_nm"), 656.3 * (1.0 + f(&o, "z")), 1e-9);
    near(f(&o, "delta_nm"), 656.3 * f(&o, "z"), 1e-9);
    near(f(&o, "hubble_time_gyr"), 977.8 / 70.0, 1e-9);
    // z = (observed - rest) / rest round-trips
    near(ast::redshift(656.3, 656.3 * 1.05), 0.05, 1e-12);
    near(ast::z_relativistic(0.001), 0.001, 1e-3);
    // too far: v above 0.3 c
    let e = call(&mut session("2.5d"), "phys_astro", json!({"mode": "hubble", "distance": 2000}));
    assert!(e.is_err());
}

#[test]
fn hr_classification() {
    let sun = run(&mut session("2.5d"), json!({"mode": "hr"}));
    assert_eq!(sun.data["spectral_class"], "G");
    assert_eq!(sun.data["region"], "main sequence");
    near(f(&sun, "radius_rsun"), 1.0, 5e-3);
    let bet = run(&mut session("2.5d"), json!({"mode": "hr", "temperature": 3500, "luminosity": 126000}));
    assert_eq!(bet.data["region"], "supergiant");
    assert_eq!(bet.data["spectral_class"], "M");
    let wd = run(&mut session("2.5d"), json!({"mode": "hr", "temperature": 25200, "luminosity": 0.056}));
    assert_eq!(wd.data["region"], "white dwarf");
    let gi = run(&mut session("2.5d"), json!({"mode": "hr", "temperature": 3900, "luminosity": 440}));
    assert_eq!(gi.data["region"], "giant");
}

#[test]
fn errors_name_the_fix() {
    let bad = |args: Value| -> String {
        match call(&mut session("2.5d"), "phys_astro", args.clone()) {
            Ok(_) => panic!("{args} should be refused"),
            Err(e) => e.to_string(),
        }
    };
    assert!(bad(json!({"mode": "comet"})).contains("unknown mode"));
    assert!(bad(json!({"planet": "pluto"})).contains("unknown planet"));
    assert!(bad(json!({"mode": "parallax", "parallax": 5})).contains("parallax"));
    assert!(bad(json!({"mode": "hubble", "planet": "mars"})).contains("only"));
    assert!(bad(json!({"mode": "blackbody", "temperatures": [5000, 6000, 7000, 8000]})).contains("one to three"));
    assert!(bad(json!({"mode": "hr", "temperature": 100})).contains("temperature"));
}

#[test]
fn lint_clean_in_both_looks_and_scene_valid() {
    for style in ["2.5d", "flat"] {
        for args in [
            json!({"mode": "kepler3"}),
            json!({"mode": "kepler3", "planet": "neptune"}),
            json!({"mode": "kepler3", "planet": "mercury"}),
            json!({"mode": "parallax"}),
            json!({"mode": "parallax", "parallax": 0.01}),
            json!({"mode": "parallax", "parallax": 0.77}),
            json!({"mode": "hr"}),
            json!({"mode": "hr", "temperature": 3500, "luminosity": 126000}),
            json!({"mode": "hr", "temperature": 25200, "luminosity": 0.056}),
            json!({"mode": "hubble"}),
            json!({"mode": "hubble", "h0": 100, "distance": 800, "wavelength": 393.4}),
            json!({"mode": "hubble", "distance": 10}),
            json!({"mode": "blackbody"}),
            json!({"mode": "blackbody", "temperatures": [3000, 9000]}),
            json!({"mode": "blackbody", "temperatures": [5778]}),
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
fn cards_readouts_and_registration() {
    let mut s = session("2.5d");
    run(&mut s, json!({"mode": "kepler3"}));
    let t = texts(&s);
    assert!(t.iter().any(|x| x.contains("T² / a³")), "{t:?}");
    let ids = |s: &Session| -> Vec<String> { s.scene()["objects"].as_array().unwrap().iter().filter_map(|o| o["id"].as_str().map(String::from)).collect() };
    let mut h = session("2.5d");
    run(&mut h, json!({"mode": "hubble"}));
    assert!(texts(&h).iter().any(|x| x.contains("v = H0 d")), "{:?}", texts(&h));
    let mut fl = session("flat");
    run(&mut fl, json!({"style": "flat"}));
    assert!(ids(&s).iter().any(|i| i.starts_with("plate_astro_main")));
    assert!(!ids(&fl).iter().any(|i| i.contains("plate_astro_main_")));
    assert!(prayog_tools::find_tool("phys_astro").is_some());
}
