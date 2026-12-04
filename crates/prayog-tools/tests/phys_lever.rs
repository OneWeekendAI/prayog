//! `phys_lever`: moments, tilt direction, mechanical advantage of lever / pulley / ramp, and the drawn beam.
use prayog_core::{frame, Scene};
use prayog_tools::physics::lever::{beam_angle_deg, lever_ma, moment, pulley_effort};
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
    call(s, "phys_lever", args).unwrap_or_else(|e| panic!("phys_lever failed: {e}"))
}
fn valid(s: &Session) {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
}
fn f(o: &Outcome, key: &str) -> f64 {
    o.data[key].as_f64().unwrap_or_else(|| panic!("data.{key} missing: {}", o.data))
}
fn text_at(s: &Session, t: f64, id: &str) -> String {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    for i in frame(&sc, t) {
        let v = serde_json::to_value(i).unwrap();
        if v["id"] == id {
            return v["text"].as_str().unwrap().to_string();
        }
    }
    panic!("no display item {id}");
}
/// Angle (degrees, counter-clockwise positive) of the drawn beam at time `t`, from its end points.
fn drawn_angle(s: &Session, t: f64, id: &str) -> f64 {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    for i in frame(&sc, t) {
        let v = serde_json::to_value(i).unwrap();
        if v["id"] == id {
            let p = |k: usize, j: usize| v["points"][k][j].as_f64().unwrap_or_else(|| panic!("{v}"));
            // screen y grows downward; flip it
            return (-(p(1, 1) - p(0, 1))).atan2(p(1, 0) - p(0, 0)).to_degrees();
        }
    }
    panic!("no display item {id}");
}
fn last_tween_to(s: &Session, tracker: &str) -> f64 {
    s.scene()["timeline"].as_array().unwrap().iter().rfind(|a| a["tracker"] == tracker).unwrap()["to"].as_f64().unwrap()
}

#[test]
fn equal_moments_balance_and_the_beam_is_level() {
    let mut s = session();
    let o = run(&mut s, json!({"id": "lev", "left": {"force": 20, "arm": 0.5}, "right": {"force": 10, "arm": 1.0}, "start": 0}));
    valid(&s);
    assert!((f(&o, "moment_left") - 10.0).abs() < 1e-12 && (f(&o, "moment_right") - 10.0).abs() < 1e-12);
    assert_eq!(o.data["balanced"], json!(true));
    assert_eq!(f(&o, "beam_angle_deg"), 0.0);
    assert_eq!(f(&o, "net_moment"), 0.0);
    assert_eq!(o.data["tilt"], "level");
    assert_eq!(last_tween_to(&s, "lev_ang"), 0.0, "the animation settles level");
    assert_eq!(text_at(&s, 0.0, "lev_moment_left"), "left: 20 N x 0.5 m = 10 N m");
    assert_eq!(text_at(&s, 0.0, "lev_moment_right"), "right: 10 N x 1 m = 10 N m");
    // after settling the drawn beam is level
    assert!(drawn_angle(&s, 6.0, "lev_beam").abs() < 1e-6);
}

#[test]
fn tilt_goes_toward_the_larger_moment() {
    // left moment 30 N m beats right 10 N m: left end down = counter-clockwise = positive angle
    let mut s = session();
    let o = run(&mut s, json!({"id": "lev", "left": {"force": 30, "arm": 1.0}, "right": {"force": 10, "arm": 1.0}, "start": 0}));
    valid(&s);
    assert_eq!(o.data["balanced"], json!(false));
    assert_eq!(o.data["tilt"], "left");
    assert!(f(&o, "beam_angle_deg") > 0.0 && f(&o, "net_moment") > 0.0);
    let a = drawn_angle(&s, 6.0, "lev_beam");
    assert!((a - f(&o, "beam_angle_deg")).abs() < 0.01 && a > 0.0, "drawn beam: left end down, got {a}");
    let mut s = session();
    let o = run(&mut s, json!({"id": "lev", "left": {"force": 5, "arm": 1.0}, "right": {"force": 10, "arm": 1.0}, "start": 0}));
    assert_eq!(o.data["tilt"], "right");
    assert!(f(&o, "beam_angle_deg") < 0.0 && f(&o, "net_moment") < 0.0);
    let a = drawn_angle(&s, 6.0, "lev_beam");
    assert!(a < 0.0, "drawn beam: right end down, got {a}");
    assert!(beam_angle_deg(2.0, 1.0, 10.0) > 0.0 && beam_angle_deg(1.0, 2.0, 10.0) < 0.0 && beam_angle_deg(3.0, 3.0, 10.0) == 0.0);
}

#[test]
fn mechanical_advantage_is_the_arm_ratio() {
    for (la, ra) in [(0.5, 1.0), (1.0, 3.0), (2.0, 0.5), (0.4, 1.2)] {
        let mut s = session();
        let o = run(&mut s, json!({"left": {"force": 12, "arm": la}, "right": {"arm": ra}, "start": 0}));
        assert!((f(&o, "ma") - ra / la).abs() < 1e-9, "MA for arms {la} and {ra}");
        // omitted right force: the balancing effort, and balanced is true
        assert!((f(&o, "effort") - 12.0 * la / ra).abs() < 1e-9);
        assert_eq!(o.data["balanced"], json!(true));
        // effort x MA = load
        assert!((f(&o, "effort") * f(&o, "ma") - 12.0).abs() < 1e-9);
    }
    assert!((lever_ma(1.0, 0.5) - 2.0).abs() < 1e-12 && (moment(20.0, 0.5) - 10.0).abs() < 1e-12);
}

#[test]
fn pulley_effort_is_load_over_segments() {
    for (kind, n) in [("fixed", 1u32), ("movable", 2), ("movable", 3), ("movable", 4)] {
        let mut s = session();
        let o = run(&mut s, json!({"id": "pul", "mode": "pulley", "kind": kind, "segments": n, "load": 120, "lift": 1.5, "start": 0}));
        valid(&s);
        assert!((f(&o, "effort") - 120.0 / f64::from(n)).abs() < 1e-9, "{kind} {n}");
        assert!((f(&o, "ma") - f64::from(n)).abs() < 1e-9);
        assert!((f(&o, "rope_distance") - 1.5 * f64::from(n)).abs() < 1e-9, "rope pulled is n x lift");
        assert_eq!(text_at(&s, 0.0, "pul_rope_lbl"), format!("rope pulled = {n} x 1.5 m = {} m", 1.5 * f64::from(n)));
    }
    assert!((pulley_effort(100.0, 4) - 25.0).abs() < 1e-12);
}

#[test]
fn ramp_ma_is_length_over_height() {
    let mut s = session();
    let o = run(&mut s, json!({"id": "rmp", "mode": "ramp", "load": 100, "length": 5, "height": 2, "start": 0}));
    valid(&s);
    assert!((f(&o, "ma") - 2.5).abs() < 1e-12 && (f(&o, "effort") - 40.0).abs() < 1e-9);
}

#[test]
fn lint_clean_and_bad_input_errors() {
    for args in [json!({"mode": "lever", "start": 0}), json!({"mode": "pulley", "kind": "movable", "start": 0}), json!({"mode": "ramp", "start": 0, "fade_out": true})] {
        let mut s = session();
        run(&mut s, args.clone());
        valid(&s);
        let lint = call(&mut s, "lint_scene", json!({})).unwrap();
        let iss = lint.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
        assert!(iss.is_empty(), "{args}: {iss:#?}");
    }
    let mut s = session();
    for bad in [
        json!({"mode": "seesaw"}),
        json!({"left": {"force": 5}}),
        json!({"left": {"force": -5, "arm": 1}}),
        json!({"left": {"arm": 1}}),
        json!({"mode": "pulley", "kind": "fixed", "segments": 2}),
        json!({"mode": "pulley", "kind": "movable", "segments": 1}),
        json!({"mode": "pulley", "segments": 9}),
        json!({"mode": "ramp", "length": 2, "height": 3}),
        json!({"rect": [-1, 0, 5, 5]}),
        json!({"rect": [1, 1, 5, 5], "size": [1, 1]}),
        json!({"duration": 0}),
    ] {
        assert!(call(&mut s, "phys_lever", bad.clone()).is_err(), "{bad}");
    }
}
