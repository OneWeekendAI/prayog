//! `phys_relative`: river-boat and rain-on-walker relative motion, closed forms, scene validity, lint, both looks.
use prayog_core::Scene;
use prayog_tools::physics::relative::{cross, min_drift, rain, zero_drift_angle_deg};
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
    call(s, "phys_relative", args).unwrap_or_else(|e| panic!("phys_relative failed: {e}"))
}
fn valid(s: &Session) {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
}
fn f(o: &Outcome, key: &str) -> f64 {
    o.data[key].as_f64().unwrap_or_else(|| panic!("data.{key} missing: {}", o.data))
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} vs {b}");
}

#[test]
fn heading_straight_across_gives_drift_v_river_w_over_v_boat() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"id": "rel", "v_boat": 4, "v_river": 3, "width": 100, "start": 0}));
    valid(&s);
    near(f(&o, "crossing_time"), 100.0 / 4.0);
    near(f(&o, "drift"), 3.0 * 100.0 / 4.0);
    near(f(&o, "resultant_vx"), 3.0);
    near(f(&o, "resultant_vy"), 4.0);
    near(f(&o, "speed"), 5.0);
    near(f(&o, "angle_deg"), (3.0f64).atan2(4.0).to_degrees());
    near(f(&o, "shortest_time"), 25.0);
    // the pure module agrees
    let c = cross(4.0, 3.0, 100.0, 0.0);
    near(c.drift, o.data["drift"].as_f64().unwrap());
}

#[test]
fn upstream_heading_has_sin_a_v_river_over_v_boat_and_no_drift() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"v_boat": 5, "v_river": 3, "width": 80, "heading": "upstream", "start": 0}));
    valid(&s);
    near(f(&o, "heading_deg").to_radians().sin(), 3.0 / 5.0);
    assert!(f(&o, "drift").abs() < 1e-9);
    near(f(&o, "crossing_time"), 80.0 / (5.0 * f(&o, "heading_deg").to_radians().cos()));
    near(f(&o, "crossing_time"), 80.0 / 4.0);
    near(f(&o, "zero_drift_angle_deg"), zero_drift_angle_deg(5.0, 3.0).unwrap());
    // an explicit angle matches
    let mut s2 = session("2.5d");
    let o2 = run(&mut s2, json!({"v_boat": 5, "v_river": 3, "width": 80, "angle": 36.86989764584402, "start": 0}));
    assert!(f(&o2, "drift").abs() < 1e-6);
    // slower than the river: no zero-drift heading, least drift w sqrt(vr^2 - vb^2) / vb
    let mut s3 = session("2.5d");
    assert!(call(&mut s3, "phys_relative", json!({"v_boat": 3, "v_river": 5, "heading": "upstream"})).is_err());
    let o3 = run(&mut s3, json!({"v_boat": 3, "v_river": 5, "width": 60, "start": 0}));
    near(f(&o3, "min_drift"), min_drift(3.0, 5.0, 60.0));
    near(f(&o3, "min_drift"), 60.0 * 4.0 / 3.0);
}

#[test]
fn rain_apparent_angle_is_atan_v_walker_over_v_rain() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "rain", "v_rain": 4, "v_walker": 3, "start": 0}));
    valid(&s);
    near(f(&o, "tan_theta"), 0.75);
    near(f(&o, "apparent_angle_deg"), (0.75f64).atan().to_degrees());
    near(f(&o, "apparent_speed"), 5.0);
    near(f(&o, "resultant_vx"), -3.0);
    near(f(&o, "resultant_vy"), -4.0);
    near(rain(4.0, 3.0).tan_theta, 0.75);
}

#[test]
fn scenes_validate_lint_clean_in_both_looks() {
    for style in ["2.5d", "flat"] {
        for args in [
            json!({"start": 0}),
            json!({"v_boat": 5, "v_river": 3, "heading": "upstream", "start": 0}),
            json!({"v_boat": 3, "v_river": 5, "start": 0, "fade_out": true}),
            json!({"v_river": 0, "start": 0}),
            json!({"mode": "rain", "start": 0}),
            json!({"mode": "rain", "v_rain": 2, "v_walker": 6, "start": 0, "fade_out": true}),
        ] {
            let mut s = session(style);
            let mut a = args.clone();
            a["style"] = json!(style);
            run(&mut s, a);
            valid(&s);
            let lint = call(&mut s, "lint_scene", json!({})).unwrap();
            let iss = lint.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
            assert!(iss.is_empty(), "{style} {args}: {iss:#?}");
        }
    }
}

#[test]
fn flat_has_no_plate_and_2_5d_has() {
    let ids = |s: &Session| -> Vec<String> { s.scene()["objects"].as_array().unwrap().iter().filter_map(|o| o["id"].as_str().map(String::from)).collect() };
    let mut a = session("2.5d");
    run(&mut a, json!({"start": 0}));
    assert!(ids(&a).iter().any(|i| i.starts_with("plate_rel_g")));
    let mut b = session("2.5d");
    run(&mut b, json!({"start": 0, "style": "flat"}));
    assert!(ids(&b).iter().all(|i| !i.contains("_shadow") && !i.contains("_side")));
    assert!(b.scene()["objects"].as_array().unwrap().iter().all(|o| o.get("style").is_none() || o["id"] == "world" || o["id"].as_str().is_some_and(|i| !i.starts_with("rel_"))));
}

#[test]
fn bad_input_errors() {
    let mut s = session("2.5d");
    for bad in [
        json!({"mode": "tide"}),
        json!({"v_boat": 0}),
        json!({"v_boat": -2}),
        json!({"v_river": -1}),
        json!({"width": 0}),
        json!({"heading": "sideways"}),
        json!({"heading": "across", "angle": 10}),
        json!({"angle": 90}),
        json!({"mode": "rain", "v_rain": 0}),
        json!({"mode": "rain", "v_walker": 0}),
        json!({"rect": [-1, 0, 5, 5]}),
        json!({"rect": [1, 1, 5, 5], "size": [1, 1]}),
        json!({"duration": 0}),
    ] {
        assert!(call(&mut s, "phys_relative", bad.clone()).is_err(), "{bad}");
    }
}

/// The CAS agrees with the tool's numbers: drift = v_river w / v_boat, and drift = (v_river - v_boat sin a) w / (v_boat cos a).
#[test]
fn cas_agrees_with_the_readouts() {
    use prayog_tools::tools::cas::run_cas;
    use prayog_tools::tools::legacy::CasArgs;
    let cas = |args: Value| {
        let a: CasArgs = serde_json::from_value(args.clone()).expect("args");
        run_cas(&a).unwrap_or_else(|e| panic!("{args}: {e}"))
    };
    let num = |expr: &str| -> f64 { cas(json!({"op": "evaluate", "expr": expr})).text.parse().unwrap_or_else(|_| panic!("{expr}")) };
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"v_boat": 4, "v_river": 3, "width": 100, "start": 0}));
    near(num("3*100/4"), f(&o, "drift"));
    near(num("(3-4*sin(0))*100/(4*cos(0))"), f(&o, "drift"));
    near(num("atan(3/4)*180/pi"), f(&o, "angle_deg"));
    let r = cas(json!({"op": "equivalent", "expr": "cos(atan(v/u))^2", "other": "u^2/(u^2+v^2)"}));
    assert_eq!(r.data["equivalent"], json!(true));
}
