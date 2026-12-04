//! `phys_field`: Coulomb E = kq/r^2, dipole V = 0 on the bisector, superposition, and the tool-level behaviour.
use prayog_core::{frame, Scene};
use prayog_tools::physics::field::{e_at, v_at, Charge, K};
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn rel(a: f64, b: f64) -> f64 {
    (a - b).abs() / b.abs()
}

#[test]
fn coulomb_point_charge_field_and_potential() {
    for (q, r) in [(1e-9, 1.0), (-3e-6, 0.37), (2.5e-12, 12.0)] {
        let c = [Charge { x: 0.0, y: 0.0, q }];
        let e = e_at(&c, [r * 0.6, r * 0.8]);
        let em = e[0].hypot(e[1]);
        assert!(rel(em, K * q.abs() / (r * r)) < 1e-9, "{em}");
        // direction: away from a positive charge, towards a negative one
        assert!(e[0] * q.signum() > 0.0 && e[1] * q.signum() > 0.0);
        assert!(rel(v_at(&c, [r * 0.6, r * 0.8]), K * q / r) < 1e-9);
    }
}

#[test]
fn dipole_potential_vanishes_on_the_perpendicular_bisector() {
    let c = [Charge { x: -1.0, y: 0.0, q: 5e-9 }, Charge { x: 1.0, y: 0.0, q: -5e-9 }];
    for y in [-3.0, -0.5, 0.0, 0.7, 4.0] {
        assert!(v_at(&c, [0.0, y]).abs() < 1e-9, "{y}");
    }
    assert!(v_at(&c, [-0.5, 0.0]) > 0.0 && v_at(&c, [0.5, 2.0]) < 0.0);
    // on the bisector E points along the axis from + to -, magnitude 2 k q d / r^3
    let e = e_at(&c, [0.0, 2.0]);
    let r = 5f64.sqrt();
    assert!(e[1].abs() < 1e-6 && e[0] > 0.0);
    assert!(rel(e[0], 2.0 * K * 5e-9 * 1.0 / (r * r * r)) < 1e-9);
}

#[test]
fn superposition_of_fields_and_potentials() {
    let a = Charge { x: 0.0, y: 0.0, q: 2e-9 };
    let b = Charge { x: 3.0, y: 1.0, q: -1e-9 };
    let c = Charge { x: -1.0, y: 2.0, q: 4e-9 };
    let p = [1.0, -1.0];
    let both = e_at(&[a, b, c], p);
    let sum: Vec<f64> = (0..2).map(|k| e_at(&[a], p)[k] + e_at(&[b], p)[k] + e_at(&[c], p)[k]).collect();
    assert!(rel(both[0], sum[0]) < 1e-12 && rel(both[1], sum[1]) < 1e-12);
    assert!(rel(v_at(&[a, b, c], p), v_at(&[a], p) + v_at(&[b], p) + v_at(&[c], p)) < 1e-12);
    // doubling every charge doubles E
    let d2 = e_at(&[Charge { q: 4e-9, ..a }, Charge { q: -2e-9, ..b }, Charge { q: 8e-9, ..c }], p);
    assert!(rel(d2[0], 2.0 * both[0]) < 1e-12);
}

fn session() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", json!({"x_min": -5, "x_max": 5, "y_min": -5, "y_max": 5, "start": 0})).unwrap();
    s
}
fn items(s: &Session, t: f64) -> Vec<Value> {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
    frame(&sc, t).into_iter().map(|i| serde_json::to_value(i).unwrap()).collect()
}
fn run(s: &mut Session, args: Value) -> Outcome {
    call(s, "phys_field", args).unwrap_or_else(|e| panic!("phys_field failed: {e}"))
}
fn dipole() -> Value {
    json!({"id": "dp", "charges": [{"x": -2, "y": 0, "q": 2}, {"x": 2, "y": 0, "q": -2}], "arrows": true, "lines": true, "potential": true, "contours": 2, "grid": 8, "potential_grid": 12, "lines_per_charge": 6, "probe": [0, 2], "start": 0})
}

#[test]
fn tool_builds_visible_frame_zero_and_the_requested_lines() {
    let mut s = session();
    let o = run(&mut s, dipole());
    let d = o.data.clone();
    assert_eq!(d["lines_per_source"], json!([6, 6]));
    let n = o.created.len();
    assert!(n < 400 && n > 40, "{n}");
    let its = items(&s, 0.0);
    let vis = |pre: &str| its.iter().filter(|i| i["id"].as_str().unwrap_or("").starts_with(pre) && i["opacity"].as_f64().unwrap_or(0.0) > 0.01).count();
    assert_eq!(vis("dp_ln0_"), 6, "lines of charge 0 visible at t=0");
    assert_eq!(vis("dp_ln1_"), 6);
    assert!(vis("dp_a") >= 40 && vis("dp_v") >= 100, "arrows and potential cells visible at t=0");
    assert_eq!(vis("dp_c"), 6, "two charges: circle, sign and nC label each");
    // probe readouts in N/C and V, V = 0 on the bisector
    let texts: Vec<String> = its.iter().filter(|i| i["type"] == "text").map(|i| i["text"].as_str().unwrap_or("").to_string()).collect();
    assert!(texts.iter().any(|t| t.starts_with("E = ") && t.contains("N/C")), "{texts:?}");
    assert!(texts.iter().any(|t| t == "V = 0 V"), "{texts:?}");
    assert!(d["probe"]["v_volts"].as_f64().unwrap().abs() < 1e-6);
    // E at (0,2) m of a 2 nC dipole at +-2 m: 2 k q d / r^3
    let want = 2.0 * K * 2e-9 * 2.0 / 8f64.powf(1.5);
    assert!(rel(d["probe"]["e_n_per_c"].as_f64().unwrap(), want) < 1e-9);
}

#[test]
fn scale_changes_units_and_duration_fade_work() {
    let mut s = session();
    let o = run(&mut s, json!({"id": "f", "charges": [{"x": 0, "y": 0, "q": 1}], "scale": 0.5, "probe": [2, 0], "arrows": false, "lines": true, "lines_per_charge": 3, "duration": 3, "fade_out": true, "start": 0}));
    // r = 1 m, q = 1 nC
    assert!(rel(o.data["probe"]["e_n_per_c"].as_f64().unwrap(), K * 1e-9) < 1e-9);
    assert_eq!(o.data["end"], json!(3.0));
    assert!(o.data["fade_out_at"].as_f64().unwrap() > 2.0);
    assert!(call(&mut session(), "phys_field", json!({"charges": [{"x": 0, "y": 0, "q": 1}], "duration": 0})).is_err());
    assert!(call(&mut session(), "phys_field", json!({"charges": [{"x": 0, "y": 0, "q": 1}], "probe": [0, 0]})).is_err());
}

#[test]
fn magnetic_wire_and_magnet() {
    let mut s = session();
    let o = run(&mut s, json!({"id": "mg", "wires": [{"x": -2, "y": 0, "i": 5}], "magnets": [{"x": 2, "y": 0}], "lines": true, "lines_per_charge": 4, "grid": 8, "start": 0}));
    assert_eq!(o.data["field"], "B");
    assert!(o.created.len() < 400);
    // 5 A wire alone, probe 1 m away: mu0 I / (2 pi r) = 1e-6 T, circling anticlockwise (up on the right of the wire)
    let mut s2 = session();
    let o = run(&mut s2, json!({"id": "w", "wires": [{"x": -2, "y": 0, "i": 5}], "lines": true, "lines_per_charge": 3, "probe": [-1, 0], "start": 0}));
    assert!(rel(o.data["probe"]["b_t"].as_f64().unwrap(), 1e-6) < 1e-9);
    assert!((o.data["probe"]["direction_deg"].as_f64().unwrap() - 90.0).abs() < 1e-6);
    assert_eq!(o.data["lines_per_source"], json!([3]));
}
