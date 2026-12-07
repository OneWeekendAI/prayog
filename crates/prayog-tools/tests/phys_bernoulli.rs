//! `phys_bernoulli`: closed forms for the three modes, the drawn geometry against the readouts (manometer heights, jet parabola,
//! force arrows, v-t curve), data keys, errors, scene validity, lint in both looks, no world scale behind the cards.
use prayog_core::Scene;
use prayog_tools::physics::bernoulli as bn;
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
    call(s, "phys_bernoulli", args).unwrap_or_else(|e| panic!("phys_bernoulli failed: {e}"))
}
fn valid(s: &Session) {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9 * (1.0 + b.abs()), "{a} vs {b}");
}
fn near_t(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() < tol, "{a} vs {b}");
}
fn f(o: &Outcome, key: &str) -> f64 {
    o.data[key].as_f64().unwrap_or_else(|| panic!("data.{key} missing: {}", o.data))
}
fn num(v: &Value) -> f64 {
    v.as_str().map(|t| t.parse::<f64>().unwrap()).or_else(|| v.as_f64()).unwrap()
}
fn obj(s: &Session, id: &str) -> Value {
    s.scene()["objects"].as_array().unwrap().iter().find(|x| x["id"] == id).unwrap_or_else(|| panic!("{id}")).clone()
}
fn pts(s: &Session, id: &str) -> Vec<(f64, f64)> {
    obj(s, id)["points"].as_array().unwrap().iter().map(|p| (num(&p[0]), num(&p[1]))).collect()
}

#[test]
fn venturi_closed_form() {
    // r1 = 0.05, r2 = 0.025, v1 = 2: v2 = 8, dP = 0.5 * 1000 * (64 - 4) = 30 kPa, dh = 30000 / (1000 * 9.81)
    let o = run(&mut session("2.5d"), json!({"id": "bn", "mode": "venturi"}));
    near(f(&o, "v1"), 2.0);
    near(f(&o, "v2"), 8.0);
    near(f(&o, "pressure_drop"), 30000.0);
    near(f(&o, "height_difference"), 30000.0 / 9810.0);
    near(f(&o, "flow_rate"), std::f64::consts::PI * 0.0025 * 2.0);
    // flow rate instead of speed; areas instead of radii
    let q = 0.01;
    let o = run(&mut session("2.5d"), json!({"mode": "venturi", "a1": 0.005, "a2": 0.001, "flow_rate": q, "rho": 800}));
    near(f(&o, "v1"), 2.0);
    near(f(&o, "v2"), 10.0);
    near(f(&o, "pressure_drop"), 0.5 * 800.0 * (100.0 - 4.0));
    near(bn::pressure_drop(1000.0, 2.0, 8.0), 30000.0);
}

#[test]
fn venturi_manometer_heights_match_the_readout() {
    for args in [json!({"mode": "venturi"}), json!({"mode": "venturi", "r1": 0.04, "r2": 0.015, "v1": 1.0, "rho": 900, "g": 9.0}), json!({"mode": "venturi", "inlet_gauge_pressure": 90000})] {
        let mut s = session("2.5d");
        let o = run(&mut s, args.clone());
        let m = &o.data["map"]["figure"];
        let (kh, sy) = (m["col_px_per_m"].as_f64().unwrap(), o.data["map"]["sy"].as_f64().unwrap());
        let (y1, y2, ax) = (m["col1_top_y"].as_f64().unwrap(), m["col2_top_y"].as_f64().unwrap(), m["pipe_axis_y"].as_f64().unwrap());
        // drawn difference in metres of liquid == dP / (rho g) == the readout
        near_t((y1 - y2) * sy / kh, f(&o, "height_difference"), 1e-6);
        near_t((y1 - ax) * sy / kh, o.data["column1_height"].as_f64().unwrap(), 1e-6);
        // the drawn liquid polygons end at those levels
        let col2 = pts(&s, "bn_col2_liq");
        near_t(col2.iter().map(|p| p.1).fold(f64::MIN, f64::max), y2, 1e-6);
        // the faster throat has the longer arrow, in the speed ratio
        let (ai, at) = (m["arrow_in_px"].as_f64().unwrap(), m["arrow_throat_px"].as_f64().unwrap());
        near_t(at / ai, f(&o, "v2") / f(&o, "v1"), 1e-6 * (at / ai));
        assert!(y1 > y2, "the column over the slow, high-pressure section stands higher");
        // streamline arrow on the centre line really has that length
        let a = obj(&s, "bn_arrow_th");
        let (x0, x1) = (num(&a["from"][0]), num(&a["to"][0]));
        near_t((x1 - x0) * o.data["map"]["sx"].as_f64().unwrap(), at, 1e-3);
    }
}

#[test]
fn torricelli_closed_form_and_drawn_jet() {
    near(bn::efflux_speed(9.81, 0.7), (2.0f64 * 9.81 * 0.7).sqrt());
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "torricelli", "water_height": 1.0, "hole_height": 0.3}));
    near(f(&o, "depth"), 0.7);
    near(f(&o, "speed"), (2.0f64 * 9.81 * 0.7).sqrt());
    near(f(&o, "range"), 2.0 * (0.7f64 * 0.3).sqrt());
    near(f(&o, "best_range"), 1.0);
    let m = &o.data["map"]["figure"];
    let (k, sx, sy) = (m["px_per_m"].as_f64().unwrap(), o.data["map"]["sx"].as_f64().unwrap(), o.data["map"]["sy"].as_f64().unwrap());
    let (wall, floor, hole) = (m["wall_x"].as_f64().unwrap(), m["floor_y"].as_f64().unwrap(), m["hole_y"].as_f64().unwrap());
    near_t((hole - floor) * sy / k, 0.3, 1e-6);
    near_t((m["surface_y"].as_f64().unwrap() - hole) * sy / k, 0.7, 1e-6);
    let jet = pts(&s, "bn_jet");
    // every drawn point follows y(x) = y0 - g x^2 / (2 v^2); it ends on the floor at the range
    for (x, y) in &jet {
        let xm = (x - wall) * sx / k;
        let ym = (y - floor) * sy / k;
        near_t(ym, 0.3 - 9.81 * xm * xm / (2.0 * f(&o, "speed").powi(2)), 1e-6);
    }
    let last = jet.last().unwrap();
    near_t((last.0 - wall) * sx / k, f(&o, "range"), 1e-6);
    near_t(last.1, floor, 1e-5);
    // symmetric holes (y and H - y) have the same range; the mid-height hole is the best
    let a = run(&mut session("2.5d"), json!({"mode": "torricelli", "hole_height": 0.2}));
    let b = run(&mut session("2.5d"), json!({"mode": "torricelli", "hole_height": 0.8}));
    near(f(&a, "range"), f(&b, "range"));
    let mid = run(&mut session("2.5d"), json!({"mode": "torricelli", "hole_height": 0.5}));
    near(f(&mid, "range"), 1.0);
    assert!(f(&mid, "range") > f(&a, "range"));
}

#[test]
fn stokes_closed_form_and_drawn_graph() {
    let (r, rs, rf, eta, g) = (0.005, 2500.0, 1260.0, 1.4, 9.81);
    let vt = 2.0 * r * r * (rs - rf) * g / (9.0 * eta);
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "stokes"}));
    near(f(&o, "terminal_velocity"), vt);
    near(f(&o, "tau"), 2.0 * rs * r * r / (9.0 * eta));
    // at terminal speed the drag balances weight minus buoyancy
    near(bn::drag(eta, r, vt), f(&o, "weight") - f(&o, "buoyancy"));
    near(f(&o, "reynolds"), rf * vt * 2.0 * r / eta);
    assert!(o.data["added_mass_ignored"].as_bool().unwrap());
    // the drawn v(t) curve follows v_t (1 - exp(-t/tau)) and its final point sits near the dashed v_t line
    let m = &o.data["map"]["figure"];
    let (x0, kx, ky, ay) = (m["graph_x0"].as_f64().unwrap(), m["graph_px_per_s"].as_f64().unwrap(), m["graph_px_per_mps"].as_f64().unwrap(), m["graph_axis_y"].as_f64().unwrap());
    let sx = o.data["map"]["sx"].as_f64().unwrap();
    let sy = o.data["map"]["sy"].as_f64().unwrap();
    let tau = f(&o, "tau");
    for (x, y) in pts(&s, "bn_vt_curve").into_iter().step_by(9) {
        let t = (x - x0) * sx / kx;
        near_t((y - ay) * sy / ky, bn::velocity(vt, tau, t), 1e-6);
    }
    let line = obj(&s, "bn_vt_line");
    near_t((num(&line["from"][1]) - ay) * sy / ky, vt, 1e-6);
    // force arrows: weight longest, buoyancy W * rho_f/rho_s, final drag W - B
    let (w, b, d) = (m["weight_px"].as_f64().unwrap(), m["buoyancy_px"].as_f64().unwrap(), m["drag_px_final"].as_f64().unwrap());
    near_t(b / w, rf / rs, 1e-9);
    near_t(d, w - b, 1e-9);
    // a still picture draws the arrows and ball at the end of the window (drag arrow = W - B)
    let mut st = session("2.5d");
    let o2 = run(&mut st, json!({"mode": "stokes", "animate": false}));
    assert!(o2.data.get("tracker").is_none());
    let da = obj(&st, "bn_f_d");
    let len = ((num(&da["to"][1]) - num(&da["from"][1])) * sy).abs();
    near_t(len, o2.data["map"]["figure"]["drag_px_final"].as_f64().unwrap(), 1e-3);
    // heavier fluid-relative sphere falls faster; quadratic in radius
    let a = run(&mut session("2.5d"), json!({"mode": "stokes", "radius": 0.002}));
    near(f(&o, "terminal_velocity") / f(&a, "terminal_velocity"), 6.25);
}

#[test]
fn stokes_animation_tracker_tracks_the_closed_form() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "stokes"}));
    assert_eq!(o.data["tracker"], "bn_s");
    let tw = &s.scene()["timeline"].as_array().unwrap().iter().find(|a| a["tracker"] == "bn_s").unwrap().clone();
    near_t(tw["to"].as_f64().unwrap(), f(&o, "window") / f(&o, "tau"), 1e-4);
    assert!(f(&o, "motion_end") > 8.0);
}

#[test]
fn data_keys_are_present() {
    for (mode, keys) in [
        ("venturi", vec!["v1", "v2", "pressure_drop", "height_difference", "flow_rate", "map", "start", "end"]),
        ("torricelli", vec!["speed", "range", "depth", "best_range", "map", "start", "end"]),
        ("stokes", vec!["terminal_velocity", "tau", "reynolds", "weight", "buoyancy", "tracker", "map", "start", "end"]),
    ] {
        let o = run(&mut session("2.5d"), json!({"mode": mode}));
        for k in keys {
            assert!(o.data.get(k).is_some_and(|v| !v.is_null()), "{mode}: data.{k} missing: {}", o.data);
        }
    }
    // the documented minimal call works
    run(&mut session("2.5d"), json!({"id": "bn", "mode": "venturi"}));
    run(&mut session("2.5d"), json!({}));
}

#[test]
fn bad_input_is_refused() {
    let mut s = session("2.5d");
    let light = call(&mut s, "phys_bernoulli", json!({"mode": "stokes", "rho_s": 800, "rho_f": 1000})).unwrap_err().to_string();
    assert!(light.contains("rise") && light.contains("not denser"), "{light}");
    assert!(call(&mut s, "phys_bernoulli", json!({"mode": "stokes", "rho_s": 1000, "rho_f": 1000})).is_err());
    for args in [
        json!({"mode": "nope"}),
        json!({"mode": "venturi", "r1": 0.02, "r2": 0.03}),
        json!({"mode": "venturi", "r1": 0.05, "r2": 0.001}),
        json!({"mode": "venturi", "r1": 0.05, "r2": 0.012}),
        json!({"mode": "venturi", "r1": 0.05, "a1": 0.01}),
        json!({"mode": "venturi", "v1": 2, "flow_rate": 0.01}),
        json!({"mode": "venturi", "v1": 0}),
        json!({"mode": "venturi", "rho": -1}),
        json!({"mode": "venturi", "inlet_gauge_pressure": 100}),
        json!({"mode": "torricelli", "hole_height": 1.5}),
        json!({"mode": "torricelli", "hole_height": 0}),
        json!({"mode": "torricelli", "water_height": -1}),
        json!({"mode": "stokes", "eta": 0}),
        json!({"mode": "stokes", "radius": -1}),
        json!({"mode": "stokes", "duration": 100}),
        json!({"mode": "stokes", "sweep_time": 0}),
        json!({"rect": [1, 1, 3, 3]}),
        json!({"rect": [1, 1, 12, 8], "size": [5, 5]}),
        json!({"style": "bumpy"}),
        json!({"bogus": 1}),
    ] {
        assert!(call(&mut s, "phys_bernoulli", args.clone()).is_err(), "{args}");
    }
}

#[test]
fn scenes_validate_lint_clean_in_both_looks() {
    for style in ["2.5d", "flat"] {
        for args in [
            json!({"mode": "venturi"}),
            json!({"mode": "venturi", "r1": 0.04, "r2": 0.015, "flow_rate": 0.01}),
            json!({"mode": "torricelli"}),
            json!({"mode": "torricelli", "hole_height": 0.5}),
            json!({"mode": "torricelli", "water_height": 2.0, "hole_height": 1.5}),
            json!({"mode": "stokes"}),
            json!({"mode": "stokes", "animate": false}),
            json!({"mode": "stokes", "radius": 0.001, "eta": 5, "fade_out": true}),
        ] {
            let mut s = session(style);
            let mut a = args.clone();
            a["style"] = json!(style);
            run(&mut s, a);
            valid(&s);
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
    assert!(ids(&a).iter().any(|i| i.starts_with("plate_bn_figure")));
    assert!(!ids(&fl).iter().any(|i| i.contains("plate_bn_figure_")));
}
