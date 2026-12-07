//! `phys_rotation`: torque, rolling without slipping and the banked curve. Pure maths plus the geometry of the drawn scene.
use prayog_core::expr::Expr;
use prayog_core::Scene;
use prayog_tools::physics::rotation::{angular_accel, banked_angle, banked_speed, rod_inertia_end, roll_accel, rolling_residual, torque, Shape};
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn session() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", json!({"x_min": 0, "x_max": 16, "y_min": 0, "y_max": 9, "start": 0})).unwrap();
    s
}
fn run(s: &mut Session, args: Value) -> Outcome {
    call(s, "phys_rotation", args).unwrap_or_else(|e| panic!("phys_rotation failed: {e}"))
}
fn valid(s: &Session) {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
}
fn f(o: &Outcome, key: &str) -> f64 {
    o.data[key].as_f64().unwrap_or_else(|| panic!("data.{key} missing: {}", o.data))
}
fn obj<'a>(s: &'a Session, id: &str) -> &'a Value {
    s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == id).unwrap_or_else(|| panic!("no object {id}"))
}
/// Evaluate an expression field of an object with the tracker `tr` set to `t`.
fn ev(s: &Session, e: &Value, tr: &str, t: f64) -> f64 {
    let mut vars: Vec<(String, f64)> = s.scene()["trackers"].as_object().unwrap().iter().filter_map(|(k, v)| v.as_f64().map(|x| (k.clone(), x))).collect();
    vars.retain(|v| v.0 != tr);
    vars.push((tr.to_string(), t));
    let names: Vec<(&str, f64)> = vars.iter().map(|(k, v)| (k.as_str(), *v)).collect();
    let src = e.as_str().map(str::to_string).unwrap_or_else(|| e.to_string());
    Expr::parse(&src).unwrap().eval(&names).unwrap_or_else(|e| panic!("{src}: {e:?}"))
}
fn xy(s: &Session, id: &str, tr: &str, t: f64) -> (f64, f64) {
    let o = obj(s, id);
    (ev(s, &o["x"], tr, t), ev(s, &o["y"], tr, t))
}

#[test]
fn pure_maths() {
    assert!((torque(2.0, 10.0, 90.0) - 20.0).abs() < 1e-12);
    assert!((torque(2.0, 10.0, 30.0) - 10.0).abs() < 1e-12, "sin 30 deg is one half");
    assert!(torque(2.0, 10.0, 0.0).abs() < 1e-12);
    assert!((rod_inertia_end(3.0, 2.0) - 4.0).abs() < 1e-12 && (angular_accel(12.0, 4.0) - 3.0).abs() < 1e-12);
    let g = 9.81;
    let s30 = 0.5;
    assert!((roll_accel(Shape::Cylinder, 30.0, g) - 2.0 / 3.0 * g * s30).abs() < 1e-12);
    assert!((roll_accel(Shape::Sphere, 30.0, g) - 5.0 / 7.0 * g * s30).abs() < 1e-12);
    assert!((roll_accel(Shape::Hoop, 30.0, g) - 0.5 * g * s30).abs() < 1e-12);
    assert!((banked_angle(20.0, 100.0, 9.8) - (400.0f64 / 980.0).atan().to_degrees()).abs() < 1e-12);
    assert!((banked_angle(20.0, 100.0, 9.8) - 22.2).abs() < 0.05);
    assert!((banked_speed(banked_angle(20.0, 100.0, 9.8), 100.0, 9.8) - 20.0).abs() < 1e-9);
    assert!(rolling_residual(1.2, 4.0, 0.3).abs() < 1e-12 && rolling_residual(1.0, 4.0, 0.3).abs() > 0.1);
}

#[test]
fn torque_tool_matches_the_formula_and_the_rod_turns_by_half_alpha_t_squared() {
    let mut s = session();
    let o = run(&mut s, json!({"id": "tq", "mode": "torque", "force": 20, "arm": 0.6, "angle": 30, "mass": 2, "length": 1, "start": 0}));
    valid(&s);
    assert!((f(&o, "tau") - 0.6 * 20.0 * 0.5).abs() < 1e-9, "tau = r F sin 30 = 6 N m");
    let i = 2.0 / 3.0;
    assert!((f(&o, "inertia") - i).abs() < 1e-9 && (f(&o, "alpha") - 6.0 / i).abs() < 1e-9);
    assert!((f(&o, "lever_arm") - 0.3).abs() < 1e-9);
    // the drawn rod: angle at the end of the motion from its end points is alpha T^2 / 2
    let tt = f(&o, "physical_time");
    let rod = obj(&s, "tq_rod");
    let (fx, fy) = (ev(&s, &rod["from"][0], "tq_t", tt), ev(&s, &rod["from"][1], "tq_t", tt));
    let (ex, ey) = (ev(&s, &rod["to"][0], "tq_t", tt), ev(&s, &rod["to"][1], "tq_t", tt));
    let ang = (ey - fy).atan2(ex - fx);
    assert!((ang - 0.5 * f(&o, "alpha") * tt * tt).abs() < 1e-4, "rod angle {ang}");
    assert!((f(&o, "angle_end_deg") - 60.0).abs() < 1e-3, "default time: 60 degrees");
    // at t = 0 the rod is along +x
    let (ex0, ey0) = (ev(&s, &rod["to"][0], "tq_t", 0.0), ev(&s, &rod["to"][1], "tq_t", 0.0));
    assert!((ey0 - fy).abs() < 1e-9 && ex0 > fx);
}

#[test]
fn rolling_on_flat_marker_advances_two_pi_r_per_turn_and_stops_at_the_cusp() {
    let mut s = session();
    let r = 0.3;
    let o = run(&mut s, json!({"id": "rl", "mode": "rolling", "angle": 0, "speed": 2, "radius": r, "revolutions": 2, "start": 0}));
    valid(&s);
    let k = f(&o, "scale");
    let t_rev = f(&o, "revolution_time");
    let (x0, y0) = xy(&s, "rl_marker", "rl_t", 0.0);
    let (x1, y1) = xy(&s, "rl_marker", "rl_t", t_rev);
    let adv = (x1 - x0) / k;
    assert!((adv - std::f64::consts::TAU * r).abs() < 0.005 * std::f64::consts::TAU * r, "advance per revolution {adv} m");
    assert!((y1 - y0).abs() < 1e-3, "back at the lowest point");
    // the marker starts (and ends a turn) on the ground: its velocity there is zero (cycloid cusp)
    let h = 1e-4;
    let (xa, ya) = xy(&s, "rl_marker", "rl_t", t_rev - h);
    let (xb, yb) = xy(&s, "rl_marker", "rl_t", t_rev + h);
    let vm = ((xb - xa).powi(2) + (yb - ya).powi(2)).sqrt() / (2.0 * h);
    let vc = k * 2.0;
    assert!(vm < 0.01 * vc, "marker speed at the cusp {vm} vs centre {vc}");
    // half a turn later the marker is at the top moving at twice the centre speed
    let (xt0, yt0) = xy(&s, "rl_marker", "rl_t", 0.5 * t_rev - h);
    let (xt1, yt1) = xy(&s, "rl_marker", "rl_t", 0.5 * t_rev + h);
    let vt = ((xt1 - xt0).powi(2) + (yt1 - yt0).powi(2)).sqrt() / (2.0 * h);
    assert!((vt / vc - 2.0).abs() < 0.01, "top speed ratio {}", vt / vc);
    // the contact point never moves
    assert!(o.created.iter().any(|c| c == "rl_contact"));
}

#[test]
fn rolling_marker_angle_follows_x_equals_r_phi() {
    let mut s = session();
    let r = 0.3;
    let o = run(&mut s, json!({"id": "rl", "mode": "rolling", "angle": 0, "speed": 2, "radius": r, "start": 0}));
    let k = f(&o, "scale");
    let (c0, _) = xy(&s, "rl_centre", "rl_t", 0.0);
    for t in [0.05, 0.1, 0.2, 0.3] {
        let (cx, cy) = xy(&s, "rl_centre", "rl_t", t);
        let (mx, my) = xy(&s, "rl_marker", "rl_t", t);
        let psi = (-(mx - cx)).atan2(-(my - cy)); // marker below the centre at psi = 0
        let phi = (cx - c0) / (k * r);
        assert!((psi - phi).abs() < 1e-3, "t {t}: marker turned {psi} rad, centre moved R phi with phi = {phi}");
    }
}

#[test]
fn rolling_incline_reports_the_shape_acceleration() {
    for (shape, kk) in [("cylinder", 0.5), ("disc", 0.5), ("hoop", 1.0), ("sphere", 0.4)] {
        let mut s = session();
        let o = run(&mut s, json!({"id": "rl", "mode": "rolling", "shape": shape, "angle": 30, "g": 9.81, "energy": true, "start": 0}));
        valid(&s);
        assert!((f(&o, "a") - 9.81 * 0.5 / (1.0 + kk)).abs() < 1e-9, "{shape}");
        assert!((f(&o, "k") - kk).abs() < 1e-12);
        assert!((f(&o, "omega_end") * 0.3 - f(&o, "v_end")).abs() < 1e-9);
        assert!((f(&o, "ke_trans_fraction") + f(&o, "ke_rot_fraction") - 1.0).abs() < 1e-12);
    }
}

#[test]
fn banked_curve_numbers() {
    let mut s = session();
    let o = run(&mut s, json!({"id": "bk", "mode": "banked", "speed": 20, "radius": 100, "g": 9.8, "mass": 1000, "start": 0}));
    valid(&s);
    assert!((f(&o, "theta_deg") - 22.2).abs() < 0.05);
    assert!((f(&o, "v_ideal") - 20.0).abs() < 1e-9 && o.data["matched"] == json!(true));
    assert!((f(&o, "tan_theta") - 400.0 / 980.0).abs() < 1e-9);
    assert!((f(&o, "f_net") - 1000.0 * 400.0 / 100.0).abs() < 1e-6, "m v^2 / r = 4000 N");
    assert!((f(&o, "normal") - 9800.0 / f(&o, "theta_deg").to_radians().cos()).abs() < 1e-6);
    let mut s = session();
    let o = run(&mut s, json!({"id": "bk", "mode": "banked", "angle": 15, "radius": 80, "topview": false, "start": 0}));
    assert!((f(&o, "v_ideal") - (80.0 * 9.81 * 15f64.to_radians().tan()).sqrt()).abs() < 1e-9);
    let mut s = session();
    let o = run(&mut s, json!({"id": "bk", "mode": "banked", "angle": 15, "speed": 30, "start": 0}));
    assert_eq!(o.data["matched"], json!(false));
}

#[test]
fn lint_clean_and_bad_input_errors() {
    for args in [
        json!({"mode": "torque", "start": 0}),
        json!({"mode": "rolling", "shape": "hoop", "energy": true, "start": 0, "fade_out": true}),
        json!({"mode": "rolling", "angle": 0, "start": 0}),
        json!({"mode": "banked", "start": 0}),
    ] {
        let mut s = session();
        run(&mut s, args.clone());
        valid(&s);
        let lint = call(&mut s, "lint_scene", json!({})).unwrap();
        let iss = lint.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
        assert!(iss.is_empty(), "{args}: {iss:#?}");
    }
    let mut s = session();
    for bad in [
        json!({"mode": "spin"}),
        json!({"mode": "torque", "angle": 200}),
        json!({"mode": "torque", "arm": 2, "length": 1}),
        json!({"mode": "torque", "force": -1}),
        json!({"mode": "rolling", "shape": "cube"}),
        json!({"mode": "rolling", "angle": 85}),
        json!({"mode": "rolling", "length": 1}),
        json!({"mode": "banked", "angle": 80}),
        json!({"duration": 0}),
        json!({"size": 3}),
    ] {
        assert!(call(&mut s, "phys_rotation", bad.clone()).is_err(), "{bad}");
    }
}

#[test]
fn rolling_at_offsets_the_whole_drawing_and_default_is_unchanged() {
    let mut a = session();
    run(&mut a, json!({"id": "r", "mode": "rolling", "shape": "hoop", "angle": 30, "size": 1.2, "start": 0}));
    let mut b = session();
    run(&mut b, json!({"id": "r", "mode": "rolling", "shape": "hoop", "angle": 30, "size": 1.2, "start": 0, "at": [0, 0]}));
    assert_eq!(a.scene()["objects"], b.scene()["objects"]);
    let mut c = session();
    run(&mut c, json!({"id": "r", "mode": "rolling", "shape": "hoop", "angle": 30, "size": 1.2, "start": 0, "at": [1.5, -2.0]}));
    valid(&c);
    for id in ["r_centre", "r_contact"] {
        let (x0, y0) = xy(&a, id, "r_t", 0.7);
        let (x1, y1) = xy(&c, id, "r_t", 0.7);
        assert!((x1 - x0 - 1.5).abs() < 1e-9 && (y1 - y0 + 2.0).abs() < 1e-9, "{id}: {x0},{y0} -> {x1},{y1}");
    }
    let (ya, yc) = (obj(&a, "r_info")["at"][1].clone(), obj(&c, "r_info")["at"][1].clone());
    let (ya, yc) = (ev(&a, &ya, "r_t", 0.0), ev(&c, &yc, "r_t", 0.0));
    assert!((yc - ya + 2.0).abs() < 1e-9);
}

#[test]
fn rolling_readouts_false_drops_only_the_header_texts() {
    let mut a = session();
    run(&mut a, json!({"id": "r", "mode": "rolling", "angle": 20, "start": 0}));
    let mut b = session();
    run(&mut b, json!({"id": "r", "mode": "rolling", "angle": 20, "start": 0, "readouts": false}));
    valid(&b);
    let ids = |s: &Session| -> Vec<String> { s.scene()["objects"].as_array().unwrap().iter().map(|o| o["id"].as_str().unwrap().to_string()).collect() };
    let (ia, ib) = (ids(&a), ids(&b));
    for gone in ["r_info", "r_accel", "r_live"] {
        assert!(ia.contains(&gone.to_string()) && !ib.contains(&gone.to_string()), "{gone}");
    }
    assert_eq!(ia.len(), ib.len() + 3);
}

fn has(s: &Session, id: &str) -> bool {
    s.scene()["objects"].as_array().unwrap().iter().any(|o| o["id"] == id)
}

fn lint_ok(s: &mut Session) {
    let lint = call(s, "lint_scene", json!({})).unwrap();
    let iss = lint.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
    assert!(iss.is_empty(), "{iss:#?}");
}

#[test]
fn rotation_is_25d_by_default_and_flat_on_request() {
    // torque: extruded rod, hub, angular arrow
    let mut s = session();
    let o = run(&mut s, json!({"id": "t", "mode": "torque", "start": 0}));
    for id in ["t_rod_d1", "t_rod_d4", "t_rod_hi", "t_hub_lit", "t_turn", "t_turn_head", "t_pivot_shadow"] {
        assert!(has(&s, id), "{id}");
    }
    assert!(obj(&s, "t_pivot")["style"]["gradient"].is_object());
    assert!((f(&o, "tau") - 12.0).abs() < 1e-9, "numerics unchanged");
    valid(&s);
    lint_ok(&mut s);
    // rolling on an incline: thickness, contact shadow, lit body
    let mut r = session();
    run(&mut r, json!({"id": "r", "mode": "rolling", "shape": "cylinder", "angle": 25, "start": 0}));
    for id in ["r_body_d1", "r_body_d5", "r_shadow", "r_incline_d1", "r_omega_arc"] {
        assert!(has(&r, id), "{id}");
    }
    assert!(obj(&r, "r_body")["style"]["gradient"].is_object());
    valid(&r);
    lint_ok(&mut r);
    // banked
    let mut b = session();
    run(&mut b, json!({"id": "b", "mode": "banked", "angle": 20, "start": 0}));
    assert!(has(&b, "b_car_d1") && has(&b, "b_road_d1") && has(&b, "b_track_edge"));
    valid(&b);
    // flat: none of it, on a 2.5D world
    for args in [json!({"id": "t", "mode": "torque"}), json!({"id": "t", "mode": "rolling", "angle": 25}), json!({"id": "t", "mode": "banked"})] {
        let mut f = session();
        let mut a = args.clone();
        a["style"] = json!("flat");
        a["start"] = json!(0);
        run(&mut f, a);
        let all = f.scene()["objects"].as_array().unwrap().iter().map(|o| o["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        for id in all.iter().filter(|i| i.starts_with("t_")) {
            assert!(!id.contains("_d1") && !id.contains("_hub") && !id.contains("_turn") && !id.contains("_shadow") && !id.contains("_hi") && !id.contains("_arc") && !id.contains("_edge"), "{id}");
        }
        for o in f.scene()["objects"].as_array().unwrap() {
            if o["id"].as_str().unwrap().starts_with("t_") {
                assert!(o.get("style").is_none(), "{}", o["id"]);
            }
        }
    }
    // flat inherited from a flat world
    let mut w = Session::default();
    w.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut w, "scene_new", json!({})).unwrap();
    call(&mut w, "phys_world", json!({"x_min": 0, "x_max": 16, "y_min": 0, "y_max": 9, "style": "flat", "start": 0})).unwrap();
    run(&mut w, json!({"id": "t", "mode": "torque", "start": 0}));
    assert!(!has(&w, "t_rod_d1"));
}
