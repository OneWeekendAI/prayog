//! `phys_prism`: the numbers against the closed forms (n = 1.5, A = 60, i1 = 40), minimum deviation against the numeric
//! minimum, violet above red, total internal reflection, error cases, the drawn graph and fan against the physics, object
//! budget, scene validity and lint in both looks, no world scale behind the cards.
use prayog_core::Scene;
use prayog_tools::physics::prism as pr;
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
    call(s, "phys_prism", args).unwrap_or_else(|e| panic!("phys_prism failed: {e}"))
}
fn valid(s: &Session) {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
}
fn num(o: &Outcome, key: &str) -> f64 {
    o.data[key].as_f64().unwrap_or_else(|| panic!("data.{key} missing: {}", o.data))
}
fn close(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} vs {b}");
}

#[test]
fn single_numbers_n_1_5_a_60_i_40() {
    let o = run(&mut session("2.5d"), json!({"mode": "single", "apex_deg": 60, "n": 1.5, "incidence_deg": 40}));
    close(num(&o, "r1_deg"), 25.373_993_939, 1e-6);
    close(num(&o, "r2_deg"), 34.626_006_061, 1e-6);
    close(num(&o, "e_deg"), 58.465_561_165, 1e-6);
    close(num(&o, "deviation_deg"), 38.465_561_165, 1e-6);
    assert_eq!(o.data["emergent"], true);
    // the angles obey the relations
    close(num(&o, "r1_deg") + num(&o, "r2_deg"), 60.0, 1e-9);
    close(num(&o, "deviation_deg"), 40.0 + num(&o, "e_deg") - 60.0, 1e-9);
}

#[test]
fn min_deviation_matches_formula_and_numeric_minimum() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "min_deviation", "apex_deg": 60, "n": 1.5}));
    close(num(&o, "min_deviation_deg"), 37.180_755_781, 1e-6);
    close(num(&o, "min_incidence_deg"), 48.590_377_891, 1e-6);
    close(num(&o, "n_from_min"), 1.5, 1e-12);
    let (a, n) = (60f64.to_radians(), 1.5);
    let numeric = (0..=90_000).filter_map(|k| pr::deviation(a, n, (0.001 * k as f64).to_radians())).fold(f64::MAX, f64::min).to_degrees();
    close(numeric, num(&o, "min_deviation_deg"), 1e-6);
    // the drawn curve's lowest point is the marked minimum
    let g = &o.data["map"]["graph"];
    let (x0, x1, y0, y1) = (g["x0"].as_f64().unwrap(), g["x1"].as_f64().unwrap(), g["y0"].as_f64().unwrap(), g["y1"].as_f64().unwrap());
    let (xl, xh, yl, yh) = (g["x_lo_deg"].as_f64().unwrap(), g["x_hi_deg"].as_f64().unwrap(), g["y_lo_deg"].as_f64().unwrap(), g["y_hi_deg"].as_f64().unwrap());
    let objs = s.scene()["objects"].as_array().unwrap().clone();
    let curve = objs.iter().find(|x| x["id"] == "pr_g_curve").unwrap();
    let get = |p: &Value, k: usize| p[k].as_str().map(|t| t.parse::<f64>().unwrap()).or_else(|| p[k].as_f64()).unwrap();
    let mut low = (f64::MAX, 0.0);
    for p in curve["points"].as_array().unwrap() {
        let (xd, yd) = (xl + (get(p, 0) - x0) / (x1 - x0) * (xh - xl), yl + (get(p, 1) - y0) / (y1 - y0) * (yh - yl));
        // every drawn point is on the physics curve
        // (a point within the rounding of the total-internal-reflection threshold has no deviation)
        if let Some(dv) = pr::deviation(a, n, xd.to_radians()) {
            close(yd, dv.to_degrees(), 0.05);
        }
        if yd < low.0 {
            low = (yd, xd);
        }
    }
    close(low.0, num(&o, "min_deviation_deg"), 0.05);
    close(low.1, num(&o, "min_incidence_deg"), 2.0);
    valid(&s);
}

#[test]
fn dispersion_violet_above_red() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "dispersion", "apex_deg": 60, "incidence_deg": 50}));
    let cols = o.data["colours"].as_array().unwrap();
    assert_eq!(cols.len(), 7);
    let d: Vec<f64> = cols.iter().map(|c| c["deviation_deg"].as_f64().unwrap()).collect();
    let n: Vec<f64> = cols.iter().map(|c| c["n"].as_f64().unwrap()).collect();
    for k in 1..7 {
        assert!(d[k - 1] > d[k], "{d:?}");
        assert!(n[k - 1] > n[k], "{n:?}");
    }
    close(n[0], pr::cauchy(pr::CROWN_B, pr::CROWN_C, 400.0), 1e-12);
    close(num(&o, "spread_deg"), d[0] - d[6], 1e-9);
    // each colour's number is the closed form at its own index
    for c in cols {
        let want = pr::deviation(60f64.to_radians(), c["n"].as_f64().unwrap(), 50f64.to_radians()).unwrap().to_degrees();
        close(c["deviation_deg"].as_f64().unwrap(), want, 1e-9);
    }
    // the drawn fan: the violet ray ends lower on the screen than the red one
    let objs = s.scene()["objects"].as_array().unwrap().clone();
    let end_y = |id: &str| {
        let o = objs.iter().find(|x| x["id"] == id).unwrap();
        o["to"][1].as_str().map(|t| t.parse::<f64>().unwrap()).or_else(|| o["to"][1].as_f64()).unwrap()
    };
    assert!(end_y("pr_out0") < end_y("pr_out6"));
    valid(&s);
}

#[test]
fn total_internal_reflection_is_a_readout_not_an_error() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "single", "apex_deg": 60, "n": 1.5, "incidence_deg": 10}));
    assert_eq!(o.data["emergent"], false);
    assert!(o.data["deviation_deg"].is_null() && o.data["e_deg"].is_null());
    assert!(num(&o, "sin_e") > 1.0);
    assert!(o.summary.contains("no emergent ray"), "{}", o.summary);
    let objs = s.scene()["objects"].as_array().unwrap().clone();
    assert!(objs.iter().any(|x| x["id"] == "pr_refl") && !objs.iter().any(|x| x["id"] == "pr_out"));
    assert!(objs.iter().any(|x| x["text"].as_str().is_some_and(|t| t.contains("no emergent ray"))));
    valid(&s);
    let lint = call(&mut s, "lint_scene", json!({})).unwrap();
    assert!(lint.data.get("issues").and_then(Value::as_array).is_none_or(|i| i.is_empty()), "{:?}", lint.data);
    // dispersion where only some colours escape: still drawn, the others marked
    let o = run(&mut session("2.5d"), json!({"mode": "dispersion", "glass": "flint", "incidence_deg": 44}));
    let cols = o.data["colours"].as_array().unwrap();
    assert!(cols.iter().any(|c| c["emergent"] == false) && cols.iter().any(|c| c["emergent"] == true), "{cols:?}");
}

#[test]
fn bad_input_is_refused() {
    let mut s = session("2.5d");
    for args in [
        json!({"mode": "grating"}),
        json!({"apex_deg": 5}),
        json!({"apex_deg": 85}),
        json!({"n": 1.0}),
        json!({"n": 3.5}),
        json!({"incidence_deg": 0}),
        json!({"incidence_deg": 90}),
        json!({"mode": "min_deviation", "incidence_deg": 40}),
        json!({"mode": "dispersion", "n": 1.5}),
        json!({"mode": "dispersion", "wavelength_nm": 550}),
        json!({"n": 1.5, "wavelength_nm": 550}),
        json!({"wavelength_nm": 900}),
        json!({"glass": "ruby"}),
        json!({"cauchy_b": 1.5}),
        json!({"cauchy_b": 1.5, "cauchy_c": 0.01, "glass": "flint"}),
        json!({"mode": "min_deviation", "apex_deg": 80, "n": 2.0}),
        json!({"mode": "dispersion", "apex_deg": 80, "incidence_deg": 5}),
        json!({"rect": [1, 1, 3, 3]}),
        json!({"rect": [1, 1, 12, 8], "size": [5, 5]}),
        json!({"style": "bumpy"}),
        json!({"bogus": 1}),
    ] {
        assert!(call(&mut s, "phys_prism", args.clone()).is_err(), "{args}");
    }
}

#[test]
fn object_budget_and_lint_in_both_looks() {
    for style in ["2.5d", "flat"] {
        for args in [
            json!({"mode": "single"}),
            json!({"mode": "single", "apex_deg": 45, "n": 1.62, "incidence_deg": 70}),
            json!({"mode": "single", "apex_deg": 30, "wavelength_nm": 450, "glass": "flint", "incidence_deg": 15}),
            json!({"mode": "min_deviation"}),
            json!({"mode": "min_deviation", "apex_deg": 40, "n": 1.33}),
            json!({"mode": "dispersion"}),
            json!({"mode": "dispersion", "glass": "flint", "incidence_deg": 55, "apex_deg": 50}),
            json!({"mode": "dispersion", "cauchy_b": 1.6, "cauchy_c": 0.02, "fade_out": true}),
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
    assert!(ids(&a).iter().any(|i| i.starts_with("plate_pr_ray")));
    assert!(!ids(&fl).iter().any(|i| i.contains("plate_pr_ray_")));
}
