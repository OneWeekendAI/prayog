//! `phys_coupled` (4d-1): normal-mode frequencies, double-pendulum energy conservation, sensitive dependence, and the
//! tool-level behaviour (lint clean, visible at t = 0, registered).
use prayog_core::{frame, Scene};
use prayog_tools::physics::solver::*;
use prayog_tools::physics::upward_zero_crossings;
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn session() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", json!({"x_min": 0, "x_max": 16, "y_min": 0, "y_max": 9, "ground": false, "start": 0})).unwrap();
    s
}
fn run(s: &mut Session, args: Value) -> Outcome {
    call(s, "phys_coupled", args).unwrap_or_else(|e| panic!("phys_coupled failed: {e}"))
}
fn items(s: &Session, t: f64) -> Vec<Value> {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
    frame(&sc, t).into_iter().map(|i| serde_json::to_value(i).unwrap()).collect()
}
fn visible(its: &[Value], id: &str) -> bool {
    its.iter().any(|i| i["id"].as_str() == Some(id) && i["opacity"].as_f64().unwrap_or(0.0) > 0.01)
}
fn f(o: &Outcome, key: &str) -> f64 {
    o.data[key].as_f64().unwrap_or_else(|| panic!("data.{key} missing: {}", o.data))
}

/// Angular frequency from the upward zero crossings of x1(t) of the solver's output.
fn measured_omega(k: f64, m: f64, x1: f64, x2: f64) -> f64 {
    let p = CoupledParams { m1: m, m2: m, k1: k, k2: k, k3: k, c: 0.0, x1, x2, v1: 0.0, v2: 0.0 };
    let rows = coupled_masses(&p, 40.0, 0.001);
    let x: Vec<(f64, f64)> = rows.iter().map(|r| (r.0, r.1[0])).collect();
    let cr = upward_zero_crossings(&x);
    assert!(cr.len() >= 5, "too few crossings: {}", cr.len());
    std::f64::consts::TAU * (cr.len() - 1) as f64 / (cr[cr.len() - 1] - cr[0])
}

// ---------------------------------------------------------------- (1) normal modes

#[test]
fn in_phase_start_oscillates_at_sqrt_k_over_m_and_anti_phase_at_sqrt_3k_over_m() {
    for (k, m) in [(4.0, 1.0), (10.0, 2.5), (1.0, 0.3)] {
        let w1 = measured_omega(k, m, 1.0, 1.0);
        let w2 = measured_omega(k, m, 1.0, -1.0);
        assert!((w1 / (k / m).sqrt() - 1.0).abs() < 0.02, "k {k} m {m}: in phase {w1}");
        assert!((w2 / (3.0 * k / m).sqrt() - 1.0).abs() < 0.02, "k {k} m {m}: anti-phase {w2}");
    }
}

#[test]
fn the_tool_reports_the_same_frequencies() {
    let mut s = session();
    let o = run(&mut s, json!({"id": "a", "start_mode": "in_phase", "k": 4, "m": 1, "duration": 20, "start": 0}));
    assert!((f(&o, "omega1") - 2.0).abs() < 1e-5 && (f(&o, "omega2") - 12f64.sqrt()).abs() < 1e-5);
    assert!((f(&o, "measured_omega") / 2.0 - 1.0).abs() < 0.02, "{}", f(&o, "measured_omega"));
    let o = run(&mut s, json!({"id": "b", "start_mode": "anti_phase", "k": 4, "m": 1, "duration": 20, "start": 0, "show_graph": false}));
    assert!((f(&o, "measured_omega") / 12f64.sqrt() - 1.0).abs() < 0.02, "{}", f(&o, "measured_omega"));
}

// ---------------------------------------------------------------- (2) energy

/// Total energy from Cartesian velocities, independent of the solver's own `energy`.
fn cart_energy(p: &DoublePendulumParams, s: &[f64]) -> f64 {
    let (a, b, w1, w2) = (s[0], s[1], s[2], s[3]);
    let v1sq = (p.l1 * w1).powi(2);
    let v2sq = v1sq + (p.l2 * w2).powi(2) + 2.0 * p.l1 * p.l2 * w1 * w2 * (a - b).cos();
    0.5 * p.m1 * v1sq + 0.5 * p.m2 * v2sq - p.m1 * p.g * p.l1 * a.cos() - p.m2 * p.g * (p.l1 * a.cos() + p.l2 * b.cos())
}

#[test]
fn double_pendulum_conserves_energy_within_half_a_percent() {
    let p = DoublePendulumParams { th1: 2.0, th2: 2.0 + 0.001, ..Default::default() };
    let (rows, _) = double_pendulum(&p, 20.0, 0.001);
    let e0 = cart_energy(&p, &rows[0].1);
    let worst = rows.iter().map(|r| (cart_energy(&p, &r.1) - e0).abs()).fold(0.0, f64::max) / e0.abs();
    assert!(worst < 0.005, "drift {worst}");
    let mut s = session();
    let o = run(&mut s, json!({"id": "dp", "mode": "double_pendulum", "duration": 10, "start": 0}));
    assert!(f(&o, "energy_drift") < 0.005, "{}", f(&o, "energy_drift"));
    let txt = items(&s, 0.0).iter().find(|i| i["id"] == "dp_r2").and_then(|i| i["text"].as_str().map(String::from)).unwrap();
    assert!(txt.starts_with("energy conserved"), "{txt}");
}

// ---------------------------------------------------------------- (3) sensitive dependence

fn diff_series(th: f64, delta: f64, sim: f64) -> Vec<f64> {
    let a = DoublePendulumParams { th1: th, th2: th, ..Default::default() };
    let b = DoublePendulumParams { th1: th + delta, ..a.clone() };
    let (ra, _) = double_pendulum(&a, sim, 0.001);
    let (rb, _) = double_pendulum(&b, sim, 0.001);
    ra.iter().zip(&rb).map(|(x, y)| (x.1[0] - y.1[0]).abs()).collect()
}

#[test]
fn a_one_millirad_difference_grows_over_100x_at_large_angle_and_stays_small_at_small_angle() {
    let big = diff_series(2.0, 1e-3, 15.0);
    let max_big = big.iter().cloned().fold(0.0, f64::max);
    assert!(max_big > 100.0 * 1e-3, "large angle: difference only reached {max_big}");
    let small = diff_series(0.1, 1e-3, 15.0);
    let max_small = small.iter().cloned().fold(0.0, f64::max);
    assert!(max_small < 5.0 * 1e-3, "small angle: difference reached {max_small}");
    // the same through the tool
    let mut s = session();
    let o = run(&mut s, json!({"id": "big", "mode": "double_pendulum", "duration": 15, "start": 0}));
    assert!(f(&o, "divergence_ratio") > 100.0 && o.data["diverged"] == true);
    let o = run(&mut s, json!({"id": "sm", "mode": "double_pendulum", "theta1": 5.7, "theta2": 5.7, "duration": 15, "start": 0, "show_graph": false}));
    assert!(f(&o, "divergence_ratio") < 5.0 && o.data["diverged"] == false, "{}", f(&o, "divergence_ratio"));
}

// ---------------------------------------------------------------- (4) scenes

#[test]
fn every_mode_lints_clean_and_is_visible_at_t0() {
    let cases = [
        (json!({"id": "cm", "mode": "modes", "start": 0}), vec!["cm_m1_shape", "cm_m2_shape", "cm_spring1", "cm_spring2", "cm_spring3", "cm_g1", "cm_g2", "cm_r1", "cm_r2", "cm_wall_l"]),
        (json!({"id": "cm", "mode": "modes", "start_mode": "anti_phase", "k": 9, "m": 2, "start": 0}), vec!["cm_m1_shape", "cm_g2_dot"]),
        (json!({"id": "cm", "mode": "modes", "start_mode": "beat", "amp": 0.5, "show_graph": false, "start": 0}), vec!["cm_m2_shape", "cm_r3"]),
        (json!({"id": "cp", "mode": "double_pendulum", "start": 0}), vec!["cp_a1_shape", "cp_a2_shape", "cp_b1_shape", "cp_b2_shape", "cp_ra1", "cp_rb2", "cp_g", "cp_r2", "cp_g_dot"]),
        (json!({"id": "cp", "mode": "double_pendulum", "graph_scale": "linear", "theta1": 20, "theta2": 10, "show_graph": true, "start": 0}), vec!["cp_g", "cp_a2_shape"]),
        (json!({"id": "cp", "mode": "double_pendulum", "show_graph": false, "size": 0.8, "start": 0}), vec!["cp_b2_shape"]),
    ];
    for (args, must) in cases {
        let mut s = session();
        run(&mut s, args.clone());
        let its = items(&s, 0.0);
        for id in must {
            assert!(visible(&its, id), "`{id}` invisible at t=0: {args}");
        }
        let l = call(&mut s, "lint_scene", json!({})).unwrap();
        let iss = l.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
        assert!(iss.is_empty(), "{args}: {iss:#?}");
    }
}

#[test]
fn trails_fade_and_motion_follows_the_solver() {
    let mut s = session();
    let o = run(&mut s, json!({"id": "cp", "mode": "double_pendulum", "duration": 6, "fade_out": true, "start": 0}));
    assert!(o.data["trail_segments"].as_u64().unwrap() > 100);
    assert!(f(&o, "fade_out_at") > 5.0);
    // a trail segment is hidden at t = 0, shown just after it is laid down and gone a couple of seconds later
    let at = |t: f64| items(&s, t).iter().find(|i| i["id"] == "cp_ta10").map_or(0.0, |i| i["opacity"].as_f64().unwrap_or(0.0));
    assert!(at(0.0) < 0.01 && at(2.0) > 0.2 && at(4.5) < 0.05, "{} {} {}", at(0.0), at(2.0), at(4.5));
    // mass dots move
    let pos = |t: f64| -> Vec<f64> { items(&s, t).iter().find(|i| i["id"] == "cp_a2_shape").map(|i| i["c"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect()).unwrap_or_default() };
    assert!(pos(0.0) != pos(3.0));
}

#[test]
fn bad_input_is_rejected() {
    for bad in [
        json!({"mode": "nope"}),
        json!({"mode": "modes", "delta": 0.1}),
        json!({"mode": "double_pendulum", "k": 3}),
        json!({"start_mode": "sideways"}),
        json!({"k": 0}),
        json!({"mode": "double_pendulum", "delta": 0}),
        json!({"mode": "double_pendulum", "graph_scale": "sqrt"}),
        json!({"size": 1, "rect": [0, 0, 5, 5]}),
        json!({"duration": 0}),
        json!({"color": "nope"}),
    ] {
        assert!(call(&mut session(), "phys_coupled", bad.clone()).is_err(), "{bad}");
    }
}

fn has(s: &Session, id: &str) -> bool {
    s.scene()["objects"].as_array().unwrap().iter().any(|o| o["id"] == id)
}

#[test]
fn coupled_is_25d_by_default_and_flat_on_request() {
    for (args, only25) in [
        (json!({"id": "cm", "mode": "modes", "show_graph": false, "start": 0}), vec!["cm_floor_box_top", "cm_wall_l_slab_front", "cm_wall_r_slab_shadow", "cm_spring1_core", "cm_m1_box_front", "cm_m2_shadow"]),
        (json!({"id": "cp", "mode": "double_pendulum", "show_graph": false, "start": 0}), vec!["cp_a1_lit", "cp_b2_spec", "cp_hub_lit"]),
    ] {
        let mut s = session();
        let o = run(&mut s, args.clone());
        for id in &only25 {
            assert!(has(&s, id), "{id}");
        }
        let _ = items(&s, 0.0);
        let lint = call(&mut s, "lint_scene", json!({})).unwrap();
        let iss = lint.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
        assert!(iss.is_empty(), "{iss:#?}");
        let mut a = args.clone();
        a["style"] = json!("flat");
        let mut f = session();
        let of = run(&mut f, a);
        for id in &only25 {
            assert!(!has(&f, id), "{id} in flat");
        }
        assert_eq!(o.data["end"], of.data["end"], "timing unchanged");
        // flat inherited from a flat world
        let mut w = Session::default();
        w.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
        call(&mut w, "scene_new", json!({})).unwrap();
        call(&mut w, "phys_world", json!({"x_min": 0, "x_max": 16, "y_min": 0, "y_max": 9, "ground": false, "style": "flat", "start": 0})).unwrap();
        run(&mut w, args);
        assert!(!has(&w, only25[0]));
    }
}
