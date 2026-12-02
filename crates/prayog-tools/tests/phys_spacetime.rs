//! `phys_spacetime`: Lorentz factor, boost, interval invariance, velocity addition, dilation and contraction numbers,
//! and the tool-level behaviour (lint clean, visible at t = 0, readouts with units).
use prayog_core::{frame, Scene};
use prayog_tools::physics::relativity::*;
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

// ---------------------------------------------------------------- (1) gamma

#[test]
fn gamma_at_0_6c_is_1_25() {
    assert!((lorentz_gamma(0.6) - 1.25).abs() < 1e-12, "{}", lorentz_gamma(0.6));
}

#[test]
fn gamma_at_0_8c_is_5_over_3_and_at_rest_is_1() {
    assert!((lorentz_gamma(0.8) - 5.0 / 3.0).abs() < 1e-12, "{}", lorentz_gamma(0.8));
    assert_eq!(lorentz_gamma(0.0), 1.0);
    assert!((lorentz_gamma(-0.6) - 1.25).abs() < 1e-12);
}

// ---------------------------------------------------------------- (2) interval

/// A small deterministic generator so the "random" events are the same every run.
fn lcg(seed: &mut u64) -> f64 {
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    ((*seed >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0
}

#[test]
fn interval_is_invariant_under_a_boost() {
    let mut seed = 12345u64;
    for _ in 0..500 {
        let (x, ct) = (20.0 * lcg(&mut seed), 20.0 * lcg(&mut seed));
        let beta = 0.98 * lcg(&mut seed);
        let (xp, ctp) = boost(x, ct, beta);
        let (i0, i1) = (interval(x, ct), interval(xp, ctp));
        assert!((i0 - i1).abs() < 1e-9, "beta {beta}: {i0} vs {i1}");
        // and the inverse boost returns the event
        let (xb, ctb) = boost_inverse(xp, ctp, beta);
        assert!((xb - x).abs() < 1e-9 && (ctb - ct).abs() < 1e-9);
    }
}

// ---------------------------------------------------------------- (3) composition

#[test]
fn half_c_plus_half_c_is_0_8_c() {
    assert!((add_velocities(0.5, 0.5) - 0.8).abs() < 1e-12, "{}", add_velocities(0.5, 0.5));
    // never reaches c
    assert!(add_velocities(0.99, 0.99) < 1.0);
    // two boosts equal one boost at the added velocity
    let (x, ct) = (1.3, 2.9);
    let (a, b) = boost(x, ct, 0.5);
    let (a, b) = boost(a, b, 0.5);
    let (c, d) = boost(x, ct, add_velocities(0.5, 0.5));
    assert!((a - c).abs() < 1e-12 && (b - d).abs() < 1e-12, "({a}, {b}) vs ({c}, {d})");
}

// ---------------------------------------------------------------- (4) dilation, contraction

#[test]
fn ten_seconds_of_proper_time_is_12_5_seconds_at_0_6c_and_one_metre_is_0_8_m() {
    assert!((dilated_time(10.0, 0.6) - 12.5).abs() < 1e-12, "{}", dilated_time(10.0, 0.6));
    assert!((contracted_length(1.0, 0.6) - 0.8).abs() < 1e-12, "{}", contracted_length(1.0, 0.6));
    // the moving clock's two events: proper interval equals tau
    let (x, ct) = (0.6 * 12.5, 12.5);
    assert!((-interval(x, ct)).sqrt() - 10.0 < 1e-12);
    // the tilt of the S' axes is atan(beta)
    assert!((tilt_deg(1.0) - 45.0).abs() < 1e-12);
}

#[test]
fn clip_line_stays_inside_the_square() {
    let (p, q) = clip_line((0.0, 0.0), (0.6, 1.0), 5.0).unwrap();
    assert!((p.1 + 5.0).abs() < 1e-12 && (q.1 - 5.0).abs() < 1e-12 && (q.0 - 3.0).abs() < 1e-12);
    assert!(clip_line((9.0, 0.0), (0.0, 1.0), 5.0).is_none());
    let (p, q) = clip_line((0.0, 0.0), (1.0, 1.0), 5.0).unwrap();
    assert!((q.0 - 5.0).abs() < 1e-12 && (p.0 + 5.0).abs() < 1e-12);
}

// ---------------------------------------------------------------- (5) scenes

fn session() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", json!({"x_min": 0, "x_max": 16, "y_min": 0, "y_max": 9, "ground": false, "start": 0})).unwrap();
    s
}
fn items(s: &Session, t: f64) -> Vec<Value> {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
    frame(&sc, t).into_iter().map(|i| serde_json::to_value(i).unwrap()).collect()
}
fn run(s: &mut Session, args: Value) -> Outcome {
    call(s, "phys_spacetime", args).unwrap_or_else(|e| panic!("phys_spacetime failed: {e}"))
}
fn lint_issues(s: &mut Session) -> Vec<Value> {
    let l = call(s, "lint_scene", json!({})).unwrap();
    l.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default()
}
fn visible(its: &[Value], id: &str) -> bool {
    its.iter().any(|i| i["id"].as_str() == Some(id) && i["opacity"].as_f64().unwrap_or(0.0) > 0.01)
}
fn text_of(its: &[Value], id: &str) -> String {
    its.iter().find(|i| i["id"].as_str() == Some(id)).and_then(|i| i["text"].as_str()).unwrap_or_default().to_string()
}

#[test]
fn every_mode_lints_clean_and_is_visible_at_t0() {
    let cases = [
        (json!({"id": "st", "mode": "frame", "beta": 0.6, "start": 0}), vec!["st_ax", "st_ay", "st_cone1", "st_cone2", "st_sct", "st_sx", "st_read", "st_gx0", "st_sct_lbl"]),
        (json!({"id": "st", "mode": "frame", "beta": -0.4, "show": ["grid", "cone", "axes", "frame_grid", "labels", "readout"], "start": 0}), vec!["st_fx1", "st_fy1", "st_sct"]),
        (json!({"id": "st", "mode": "events", "beta": 0.6, "start": 0}), vec!["st_ev0", "st_ev1", "st_evn0", "st_p1", "st_p2"]),
        (json!({"id": "st", "mode": "events", "beta": 0.8, "events": [{"x": 1, "ct": 3, "name": "P"}, {"x": 4, "ct": -2}, {"x": -3, "ct": -1}], "start": 0}), vec!["st_ev2", "st_evn0"]),
        (json!({"id": "st", "mode": "dilation", "beta": 0.6, "start": 0}), vec!["st_wl", "st_e1", "st_e2", "st_dot", "st_tlbl", "st_taulbl", "st_p1", "st_p2"]),
        (json!({"id": "st", "mode": "contraction", "beta": 0.6, "start": 0}), vec!["st_w1", "st_w2", "st_rod", "st_meas", "st_p3"]),
        (json!({"id": "st", "mode": "contraction", "beta": 0.9, "length": 2, "unit": "km", "start": 0}), vec!["st_w1", "st_w2", "st_meas"]),
    ];
    for (args, must) in cases {
        let mut s = session();
        run(&mut s, args.clone());
        let its = items(&s, 0.0);
        for id in must {
            assert!(visible(&its, id), "`{id}` invisible at t=0: {args}");
        }
        let iss = lint_issues(&mut s);
        assert!(iss.is_empty(), "{args}: {iss:#?}");
    }
}

#[test]
fn readouts_show_the_numbers_with_units() {
    let mut s = session();
    let o = run(&mut s, json!({"id": "st", "mode": "dilation", "beta": 0.6, "start": 0}));
    assert!((o.data["gamma"].as_f64().unwrap() - 1.25).abs() < 1e-12);
    assert!((o.data["coordinate_time_s"].as_f64().unwrap() - 12.5).abs() < 1e-9);
    let its = items(&s, 0.0);
    assert_eq!(text_of(&its, "st_read"), "beta = 0.6 c   gamma = 1.25");
    assert_eq!(text_of(&its, "st_tlbl"), "t = 12.5 s");
    assert_eq!(text_of(&its, "st_taulbl"), "tau = 10 s");
    let mut s = session();
    let o = run(&mut s, json!({"id": "st", "mode": "contraction", "start": 0}));
    assert!((o.data["contracted_length"].as_f64().unwrap() - 0.8).abs() < 1e-9);
    assert_eq!(text_of(&items(&s, 0.0), "st_p3"), "L = L0 / gamma = 0.8 m");
    let mut s = session();
    let o = run(&mut s, json!({"id": "st", "mode": "events", "events": [{"x": 3, "ct": 5}], "start": 0}));
    let e = &o.data["events"][0];
    assert!((e["x_prime"].as_f64().unwrap() - (-0.5 * 1.25 * 1.0 * 0.0 + 1.25 * (3.0 - 0.6 * 5.0))).abs() < 1e-9);
    assert!((e["interval"].as_f64().unwrap() - (9.0 - 25.0)).abs() < 1e-9);
}

#[test]
fn the_s_prime_axes_are_tilted_by_atan_beta() {
    let mut s = session();
    run(&mut s, json!({"id": "st", "mode": "frame", "beta": 0.6, "start": 0}));
    let its = items(&s, 0.0);
    let seg = |id: &str| -> (f64, f64) {
        let i = its.iter().find(|i| i["id"].as_str() == Some(id)).unwrap_or_else(|| panic!("no {id}"));
        let (a, b) = (&i["points"][0], &i["points"][1]);
        let f = |v: &Value, k: usize| v[k].as_f64().unwrap();
        (f(b, 0) - f(a, 0), f(b, 1) - f(a, 1))
    };
    // screen pixels: the ct' axis leans from vertical by atan(0.6) = 30.96 degrees; the x' axis from horizontal by the same
    let (dx, dy) = seg("st_sct");
    assert!(((dx / dy.abs()).atan().to_degrees() - 30.96).abs() < 0.05, "{dx} {dy}");
    let (dx, dy) = seg("st_sx");
    assert!(((dy.abs() / dx).atan().to_degrees() - 30.96).abs() < 0.05, "{dx} {dy}");
    // light lines are at 45 degrees on screen
    let (dx, dy) = seg("st_cone1");
    assert!((dx.abs() - dy.abs()).abs() < 0.5, "{dx} {dy}");
}

#[test]
fn dilation_dot_moves_and_fade_out_and_bad_input() {
    let mut s = session();
    let o = run(&mut s, json!({"id": "st", "mode": "dilation", "fade_out": true, "duration": 8, "start": 0}));
    assert!(o.data["fade_out_at"].as_f64().unwrap() > 6.0);
    let pos = |t: f64| -> (f64, f64) {
        let its = items(&s, t);
        let i = its.iter().find(|i| i["id"].as_str() == Some("st_dot")).unwrap();
        (i["c"][0].as_f64().unwrap(), i["c"][1].as_f64().unwrap())
    };
    let (a, b) = (pos(0.0), pos(5.0));
    assert!(a != b, "the clock dot must move: {a:?} {b:?}");
    for bad in [
        json!({"mode": "nope"}),
        json!({"beta": 1}),
        json!({"beta": -1.2}),
        json!({"mode": "frame", "events": [{"x": 1, "ct": 1}]}),
        json!({"mode": "events", "events": []}),
        json!({"mode": "events", "events": [{"x": 9, "ct": 1}], "extent": 5}),
        json!({"mode": "frame", "proper_time": 5}),
        json!({"mode": "frame", "length": 5}),
        json!({"mode": "dilation", "unit": "m"}),
        json!({"mode": "dilation", "proper_time": 0}),
        json!({"mode": "contraction", "unit": "parsec"}),
        json!({"show": ["wave"]}),
        json!({"size": 1, "rect": [0, 0, 5, 5]}),
        json!({"color": "nope"}),
        json!({"duration": 0}),
    ] {
        assert!(call(&mut session(), "phys_spacetime", bad.clone()).is_err(), "{bad}");
    }
}
