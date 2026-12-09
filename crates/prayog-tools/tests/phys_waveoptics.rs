//! `phys_waveoptics`: closed forms (fringe width, fringe and minimum positions, intensity at the centre and at the first minimum),
//! the drawn curve against the physics, data keys, errors (including a slit narrower than the wavelength), object budget,
//! scene validity and lint in both looks, no world scale behind the cards.
use prayog_core::Scene;
use prayog_tools::physics::waveoptics as wo;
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
    call(s, "phys_waveoptics", args).unwrap_or_else(|e| panic!("phys_waveoptics failed: {e}"))
}
fn valid(s: &Session) {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
}
fn rel(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol * b.abs().max(1e-30), "{a} vs {b}");
}
fn num(o: &Outcome, key: &str) -> f64 {
    o.data[key].as_f64().unwrap_or_else(|| panic!("data.{key} missing: {}", o.data))
}

#[test]
fn ydse_numbers_match_closed_forms() {
    let o = run(&mut session("2.5d"), json!({"mode": "ydse", "wavelength_nm": 550, "slit_separation_mm": 0.5, "screen_distance_m": 2}));
    rel(num(&o, "fringe_width_m"), 2.2e-3, 1e-12);
    let b = o.data["bright_fringes"].as_array().unwrap();
    assert_eq!(b.len(), 9);
    for e in b {
        rel(e["y_m"].as_f64().unwrap() + 1e-30, e["m"].as_f64().unwrap() * 2.2e-3 + 1e-30, 1e-9);
    }
    let dk = o.data["dark_fringes"].as_array().unwrap();
    assert!(dk.iter().any(|e| e["m"] == 0 && (e["y_m"].as_f64().unwrap() - 1.1e-3).abs() < 1e-12));
    assert!(dk.iter().any(|e| e["m"] == -1 && (e["y_m"].as_f64().unwrap() + 1.1e-3).abs() < 1e-12));
    // changing lambda, d, D scales beta as lambda D / d
    let o2 = run(&mut session("2.5d"), json!({"wavelength_nm": 440, "slit_separation_mm": 0.2, "screen_distance_m": 1.5}));
    rel(num(&o2, "fringe_width_m"), 440e-9 * 1.5 / 0.2e-3, 1e-12);
}

#[test]
fn single_slit_numbers_match_closed_forms() {
    let o = run(&mut session("2.5d"), json!({"mode": "single_slit", "wavelength_nm": 500, "slit_width_mm": 0.1, "screen_distance_m": 2, "orders": 3}));
    rel(num(&o, "central_width_m"), 0.02, 1e-12);
    let mins = o.data["minima"].as_array().unwrap();
    assert_eq!(mins.len(), 6);
    for e in mins {
        let m = e["m"].as_f64().unwrap();
        let want = m * 0.01;
        assert!((e["y_m"].as_f64().unwrap() - want).abs() / want.abs() < 5e-4, "{e}");
    }
}

#[test]
fn intensity_at_centre_and_minimum() {
    for (lam, d, a) in [(550e-9, 0.5e-3, 0.08e-3), (400e-9, 0.3e-3, 0.05e-3)] {
        assert!((wo::ydse_intensity_sin(1.0, lam, d, 0.0) - 1.0).abs() < 1e-12);
        assert!((wo::single_slit_intensity_sin(1.0, lam, a, 0.0) - 1.0).abs() < 1e-12);
        assert!(wo::single_slit_intensity_sin(1.0, lam, a, lam / a) < 1e-20);
        assert!(wo::ydse_intensity_sin(1.0, lam, d, lam / (2.0 * d)) < 1e-20);
    }
}

#[test]
fn drawn_curve_follows_the_physics() {
    for args in [json!({"mode": "ydse"}), json!({"mode": "ydse", "slit_width_mm": 0.1}), json!({"mode": "single_slit", "slit_width_mm": 0.08, "wavelength_nm": 620})] {
        let mut s = session("2.5d");
        let o = run(&mut s, args.clone());
        let g = &o.data["map"]["graph_card"];
        let (x0, x1, by, hp, half) = (g["x0"].as_f64().unwrap(), g["x1"].as_f64().unwrap(), g["base_y"].as_f64().unwrap(), g["height_px"].as_f64().unwrap(), g["half_m"].as_f64().unwrap());
        let sy = o.data["map"]["sy"].as_f64().unwrap();
        let lam = num(&o, "wavelength_m");
        let dd = num(&o, "screen_distance_m");
        let objs = s.scene()["objects"].as_array().unwrap().clone();
        let ob = objs.iter().find(|x| x["id"] == "wo_curve").unwrap();
        let get = |p: &Value, k: usize| p[k].as_str().map(|t| t.parse::<f64>().unwrap()).or_else(|| p[k].as_f64()).unwrap();
        for p in ob["points"].as_array().unwrap().iter().step_by(9) {
            let y = (get(p, 0) - x0) / (x1 - x0) * 2.0 * half - half;
            let i = (get(p, 1) - by) * sy / hp;
            let want = if args["mode"] == "ydse" {
                let d = 0.5e-3;
                match args.get("slit_width_mm").and_then(Value::as_f64) {
                    Some(a) => wo::ydse_envelope_intensity_sin(1.0, lam, d, a * 1e-3, y / dd),
                    None => wo::ydse_intensity_sin(1.0, lam, d, y / dd),
                }
            } else {
                wo::single_slit_intensity_sin(1.0, lam, 0.08e-3, wo::sin_of(y, dd))
            };
            assert!((i - want).abs() < 1e-4, "{args}: y = {y}: {i} vs {want}");
        }
    }
}

#[test]
fn narrow_slit_is_handled_gracefully() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "single_slit", "wavelength_nm": 600, "slit_width_mm": 0.0004}));
    assert_eq!(o.data["no_minima"], true);
    assert!(o.data["minima"].as_array().unwrap().is_empty());
    assert!(o.data["central_width_m"].as_f64().unwrap().is_finite());
    valid(&s);
    let lint = call(&mut s, "lint_scene", json!({})).unwrap();
    assert!(lint.data.get("issues").and_then(Value::as_array).is_none_or(|i| i.is_empty()), "{:?}", lint.data);
}

#[test]
fn bad_input_is_refused() {
    let mut s = session("2.5d");
    let e = call(&mut s, "phys_waveoptics", json!({"slit_separation_mm": 0.0004, "wavelength_nm": 600})).unwrap_err().to_string();
    assert!(e.contains("must exceed the wavelength"), "{e}");
    for args in [
        json!({"mode": "grating"}),
        json!({"wavelength_nm": 300}),
        json!({"wavelength_nm": 900}),
        json!({"screen_distance_m": 0}),
        json!({"slit_separation_mm": 0}),
        json!({"slit_width_mm": 0}),
        json!({"slit_width_mm": 0.6}),
        json!({"orders": 0}),
        json!({"orders": 7}),
        json!({"mode": "single_slit", "orders": 6}),
        json!({"mode": "single_slit", "slit_separation_mm": 0.5}),
        json!({"slit_separation_mm": 0.002}),
        json!({"rect": [1, 1, 3, 3]}),
        json!({"rect": [1, 1, 12, 8], "size": [5, 5]}),
        json!({"style": "bumpy"}),
        json!({"bogus": 1}),
    ] {
        assert!(call(&mut s, "phys_waveoptics", args.clone()).is_err(), "{args}");
    }
}

#[test]
fn object_budget_and_lint_in_both_looks() {
    for style in ["2.5d", "flat"] {
        for args in [
            json!({"mode": "ydse"}),
            json!({"mode": "ydse", "wavelength_nm": 450, "slit_separation_mm": 0.3, "orders": 6}),
            json!({"mode": "ydse", "slit_width_mm": 0.1, "wavelength_nm": 700}),
            json!({"mode": "single_slit"}),
            json!({"mode": "single_slit", "wavelength_nm": 633, "slit_width_mm": 0.02, "orders": 5}),
            json!({"mode": "single_slit", "slit_width_mm": 0.0007}),
            json!({"mode": "ydse", "fade_out": true}),
        ] {
            let mut s = session(style);
            let mut a = args.clone();
            a["style"] = json!(style);
            let o = run(&mut s, a);
            valid(&s);
            assert!(o.created.len() < 260, "{} objects", o.created.len());
            let lint = call(&mut s, "lint_scene", json!({})).unwrap();
            let iss = lint.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
            assert!(iss.is_empty(), "{style} {args}: {iss:#?}");
            let ids: Vec<String> = s.scene()["objects"].as_array().unwrap().iter().filter_map(|o| o["id"].as_str().map(String::from)).collect();
            assert!(!ids.iter().any(|i| i.starts_with("world_ft_") || i.starts_with("world_scale")), "{style}: world scale shown");
        }
    }
}

#[test]
fn flat_has_no_plate_and_2_5d_has() {
    let ids = |s: &Session| -> Vec<String> { s.scene()["objects"].as_array().unwrap().iter().filter_map(|o| o["id"].as_str().map(String::from)).collect() };
    let mut a = session("2.5d");
    run(&mut a, json!({}));
    let mut fl = session("flat");
    run(&mut fl, json!({"style": "flat"}));
    assert!(ids(&a).iter().any(|i| i.starts_with("plate_wo_graph")));
    assert!(!ids(&fl).iter().any(|i| i.contains("plate_wo_graph_")));
}
