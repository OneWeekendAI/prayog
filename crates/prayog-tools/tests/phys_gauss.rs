//! `phys_gauss`: closed forms (flux = q_enc / eps0, E from symmetry, charge outside gives zero flux), data keys, errors,
//! scene validity, lint in both looks and the CAS check of the symmetry formulas.
use prayog_tools::physics::gauss as g;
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
    call(s, "phys_gauss", args.clone()).unwrap_or_else(|e| panic!("phys_gauss {args} failed: {e}"))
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
fn flux_is_q_over_eps0() {
    near(g::flux(1e-9), 1e-9 / 8.8541878128e-12);
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "point", "q": 2, "r": 1.5}));
    near(f(&o, "flux"), 2e-9 / 8.8541878128e-12);
    near(f(&o, "q_enc_nc"), 2.0);
    // the flux does not depend on the radius
    let mut s2 = session("2.5d");
    let o2 = run(&mut s2, json!({"mode": "point", "q": 2, "r": 4}));
    near(f(&o2, "flux"), f(&o, "flux"));
}

#[test]
fn point_field_from_symmetry_matches_coulomb() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "point", "q": 2, "r": 1.5}));
    let r = 1.5f64;
    near(f(&o, "area"), 4.0 * std::f64::consts::PI * r * r);
    // E (4π r^2) = Phi
    near(f(&o, "e") * f(&o, "area"), f(&o, "flux"));
    near(f(&o, "e"), 2e-9 / (4.0 * std::f64::consts::PI * 8.8541878128e-12 * r * r));
    // close to k q / r^2 with k = 8.99e9
    assert!((f(&o, "e") - 8.99e9 * 2e-9 / (r * r)).abs() / f(&o, "e") < 1e-3);
    assert_eq!(o.data["e_from_symmetry"], json!(true));
}

#[test]
fn line_and_sheet_closed_forms() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "line", "lambda": 1, "r": 1.5, "length": 2}));
    near(f(&o, "q_enc_nc"), 2.0);
    near(f(&o, "area"), 2.0 * std::f64::consts::PI * 1.5 * 2.0);
    near(f(&o, "e") * f(&o, "area"), f(&o, "flux"));
    near(f(&o, "e"), 1e-9 / (2.0 * std::f64::consts::PI * 8.8541878128e-12 * 1.5));
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "sheet", "sigma": 1, "area": 0.5, "thickness": 1.6}));
    near(f(&o, "q_enc_nc"), 0.5);
    near(f(&o, "area"), 1.0);
    near(f(&o, "e"), 1e-9 / (2.0 * 8.8541878128e-12));
    near(f(&o, "e") * f(&o, "area"), f(&o, "flux"));
}

#[test]
fn charge_outside_gives_zero_flux() {
    for args in [json!({"mode": "point", "q": 2, "r": 1.5, "offset": 3}), json!({"mode": "line", "lambda": 1, "r": 1.5, "offset": 2.5}), json!({"mode": "sheet", "sigma": 1, "thickness": 1.6, "offset": 2})] {
        let mut s = session("2.5d");
        let o = run(&mut s, args.clone());
        assert_eq!(f(&o, "flux"), 0.0, "{args}");
        assert_eq!(f(&o, "q_enc_nc"), 0.0, "{args}");
        assert_eq!(o.data["inside"], json!(false));
        assert!(texts(&s).iter().any(|t| t.contains("q_enc = 0")), "{args}: {:?}", texts(&s));
    }
    // inside but off centre: the flux is unchanged, no symmetry value is claimed
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "point", "q": 2, "r": 1.5, "offset": 0.5}));
    near(f(&o, "flux"), 2e-9 / 8.8541878128e-12);
    assert_eq!(o.data["e_from_symmetry"], json!(false));
    // pure functions agree
    assert_eq!(g::q_enc_point(1e-9, 2.0, 1.5), 0.0);
    assert_eq!(g::q_enc_line(1e-9, 2.0, 2.0, 1.5), 0.0);
    assert_eq!(g::q_enc_sheet(1e-9, 0.5, 1.0, 1.6), 0.0);
}

#[test]
fn negative_charge_reverses_the_flux() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "point", "q": -2, "r": 1.5}));
    assert!(f(&o, "flux") < 0.0 && f(&o, "e") < 0.0);
    near(f(&o, "e") * f(&o, "area"), f(&o, "flux"));
}

#[test]
fn errors_and_limits() {
    let mut s = session("2.5d");
    let e = |s: &mut Session, a: Value| call(s, "phys_gauss", a.clone()).err().unwrap_or_else(|| panic!("{a} should fail")).to_string();
    assert!(e(&mut s, json!({"mode": "torus"})).contains("unknown mode"));
    assert!(e(&mut s, json!({"q": 0})).contains("zero"));
    assert!(e(&mut s, json!({"r": 0.05})).contains("between"));
    assert!(e(&mut s, json!({"mode": "point", "r": 1.5, "offset": 1.5})).contains("on the surface"));
    assert!(e(&mut s, json!({"mode": "line", "length": -1})).contains("length"));
}

#[test]
fn readout_text_shows_the_formulas_and_values() {
    let mut s = session("2.5d");
    run(&mut s, json!({"mode": "point", "q": 2, "r": 1.5}));
    let t = texts(&s);
    assert!(t.iter().any(|x| x.contains("Phi = q_enc / eps0")), "{t:?}");
    assert!(t.iter().any(|x| x.contains("Phi = E (4π r^2)")), "{t:?}");
    let mut s = session("2.5d");
    run(&mut s, json!({"mode": "line"}));
    assert!(texts(&s).iter().any(|x| x.contains("Phi = E (2π r L)")));
    let mut s = session("2.5d");
    run(&mut s, json!({"mode": "sheet"}));
    assert!(texts(&s).iter().any(|x| x.contains("Phi = E (2 A)")));
}

#[test]
fn cas_confirms_the_symmetry_formulas() {
    let cas = |v: Value| -> Value {
        let a: prayog_tools::tools::legacy::CasArgs = serde_json::from_value(v).unwrap();
        prayog_tools::tools::cas::run_cas(&a).unwrap().data
    };
    // Gauss: E (4π r^2) = q / eps0  gives  E = q / (4 pi eps0 r^2)
    let o = cas(json!({"op": "equivalent", "expr": "(q/e0)/(4*pi*r^2)", "other": "q/(4*pi*e0*r^2)"}));
    assert_eq!(o["equivalent"], json!(true), "{o}");
    // cylinder: E (2π r L) = lambda L / eps0
    let o = cas(json!({"op": "equivalent", "expr": "(l*L/e0)/(2*pi*r*L)", "other": "l/(2*pi*e0*r)"}));
    assert_eq!(o["equivalent"], json!(true), "{o}");
    // pillbox: E (2 A) = sigma A / eps0
    let o = cas(json!({"op": "equivalent", "expr": "(s*A/e0)/(2*A)", "other": "s/(2*e0)"}));
    assert_eq!(o["equivalent"], json!(true), "{o}");
    // the check can fail
    let o = cas(json!({"op": "equivalent", "expr": "(s*A/e0)/(2*A)", "other": "s/(e0)"}));
    assert_eq!(o["equivalent"], json!(false), "{o}");
    // numeric: the tool's E against the formula
    let v = cas(json!({"op": "evaluate", "expr": "q/(4*pi*e0*r^2)", "vars": {"q": 2e-9, "e0": 8.8541878128e-12, "r": 1.5}}));
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "point", "q": 2, "r": 1.5}));
    near(f(&o, "e"), v["value"].as_f64().unwrap());
}

#[test]
fn lint_clean_in_both_looks_and_scene_valid() {
    for style in ["2.5d", "flat"] {
        for args in [
            json!({}),
            json!({"mode": "point", "q": -3, "r": 1}),
            json!({"mode": "point", "offset": 3}),
            json!({"mode": "point", "offset": 0.6}),
            json!({"mode": "line"}),
            json!({"mode": "line", "lambda": -2, "offset": 2.5}),
            json!({"mode": "sheet"}),
            json!({"mode": "sheet", "sigma": -1, "offset": 1.8}),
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
            let ids: Vec<String> = s.scene()["objects"].as_array().unwrap().iter().filter_map(|o| o["id"].as_str().map(String::from)).collect();
            assert!(!ids.iter().any(|i| i.starts_with("world_ft_") || i.starts_with("world_scale")), "{style}: world scale shown");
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
    assert!(ids(&a).iter().any(|i| i.starts_with("plate_gs_picture")));
    assert!(!ids(&fl).iter().any(|i| i.contains("plate_gs_picture_")));
    assert!(prayog_tools::find_tool("phys_gauss").is_some());
}
