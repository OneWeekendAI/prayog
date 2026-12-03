//! `phys_fourier`: the series coefficients and partial sums against the analytic values (square b_n = 4A/(n pi) for odd n),
//! convergence to the exact wave, and the tool-level behaviour (valid scene, the graph expression matches the maths).
use prayog_core::expr::Expr;
use prayog_core::{frame, Scene};
use prayog_tools::physics::fourier::*;
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};
use std::f64::consts::PI;

fn session() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", json!({"x_min": 0, "x_max": 16, "y_min": 0, "y_max": 9, "start": 0})).unwrap();
    s
}
fn run(s: &mut Session, args: Value) -> Outcome {
    call(s, "phys_fourier", args).unwrap_or_else(|e| panic!("phys_fourier failed: {e}"))
}
fn texts(s: &Session, t: f64) -> Vec<String> {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    frame(&sc, t).into_iter().map(|i| serde_json::to_value(i).unwrap()).filter(|i| i["type"] == "text" && i["opacity"].as_f64().unwrap_or(1.0) > 0.5).map(|i| i["text"].as_str().unwrap_or("").to_string()).collect()
}

#[test]
fn square_coefficients_are_4_over_n_pi_for_odd_n_and_zero_for_even() {
    for n in [1usize, 3, 5, 7, 21] {
        let want = 4.0 / (n as f64 * PI);
        assert!((coefficient(Wave::Square, n, 1.0) - want).abs() < 1e-12, "b_{n}");
        assert!((coefficient(Wave::Square, n, 2.5) - 2.5 * want).abs() < 1e-12, "b_{n} with A = 2.5");
    }
    for n in [2usize, 4, 10] {
        assert_eq!(coefficient(Wave::Square, n, 1.0), 0.0);
    }
    // sawtooth 2A(-1)^(n+1)/(n pi); triangle 8A(-1)^((n-1)/2)/(n^2 pi^2), odd n only
    assert!((coefficient(Wave::Sawtooth, 1, 1.0) - 2.0 / PI).abs() < 1e-12);
    assert!((coefficient(Wave::Sawtooth, 2, 1.0) + 1.0 / PI).abs() < 1e-12);
    assert!((coefficient(Wave::Triangle, 1, 1.0) - 8.0 / (PI * PI)).abs() < 1e-12);
    assert!((coefficient(Wave::Triangle, 3, 1.0) + 8.0 / (9.0 * PI * PI)).abs() < 1e-12);
    assert_eq!(coefficient(Wave::Triangle, 2, 1.0), 0.0);
}

#[test]
fn partial_sums_match_the_analytic_series_and_converge() {
    // at theta = pi/2 the square wave series is (4/pi)(1 - 1/3 + 1/5 - ...): N = 1 gives 4/pi, N = 3 gives (4/pi)(1 - 1/3)
    assert!((partial_sum(Wave::Square, 1, 1.0, PI / 2.0) - 4.0 / PI).abs() < 1e-12);
    assert!((partial_sum(Wave::Square, 3, 1.0, PI / 2.0) - 4.0 / PI * (2.0 / 3.0)).abs() < 1e-12);
    // the series converges to the exact wave, away from the jumps
    for (w, theta) in [(Wave::Square, 1.0), (Wave::Square, 2.5), (Wave::Sawtooth, 1.0), (Wave::Sawtooth, -2.0), (Wave::Triangle, 0.7), (Wave::Triangle, 2.0)] {
        let err = |n| (partial_sum(w, n, 1.7, theta) - exact(w, 1.7, theta)).abs();
        assert!(err(2000) < 2e-3, "{w:?} {theta}: {}", err(2000));
        assert!(err(2000) < err(10) + 1e-12, "{w:?} {theta} should improve with N");
    }
    // Gibbs: the 49-harmonic square wave overshoots the plateau by about 9 percent of the jump (1.179 A)
    let peak = (1..4000).map(|i| partial_sum(Wave::Square, 49, 1.0, i as f64 * 0.001)).fold(f64::MIN, f64::max);
    assert!((peak - 1.179).abs() < 0.01, "{peak}");
}

#[test]
fn tool_graph_expression_equals_the_partial_sum() {
    let mut s = session();
    let o = run(&mut s, json!({"id": "fs", "wave": "square", "n": 7, "amplitude": 1.5, "start": 0}));
    let d = &o.data;
    assert_eq!(d["n"], 7);
    let cs = d["coefficients"].as_array().unwrap();
    assert_eq!(cs.len(), 7);
    assert!((cs[0]["b"].as_f64().unwrap() - 4.0 * 1.5 / PI).abs() < 1e-5);
    assert_eq!(cs[1]["b"].as_f64().unwrap(), 0.0);
    assert!((cs[2]["b"].as_f64().unwrap() - 4.0 * 1.5 / (3.0 * PI)).abs() < 1e-5);
    let (xc, period, yc, sc) = (d["centre_x"].as_f64().unwrap(), d["period"].as_f64().unwrap(), d["y_centre"].as_f64().unwrap(), d["y_scale"].as_f64().unwrap());
    let e = Expr::parse(d["sum_expr"].as_str().unwrap()).unwrap();
    for frac in [0.05, 0.25, 0.4, 0.6, 0.9] {
        let x = xc + frac * period;
        let theta = 2.0 * PI * frac;
        let got = e.eval(&[("x", x), ("fs_k", 7.0)]).unwrap();
        let want = yc + sc * partial_sum(Wave::Square, 7, 1.5, theta);
        assert!((got - want).abs() < 1e-5, "{frac}: {got} vs {want}");
    }
    // before the build-up reaches the later harmonics only the first one is in the sum
    let got1 = e.eval(&[("x", xc + period / 4.0), ("fs_k", 1.0)]).unwrap();
    assert!((got1 - (yc + sc * 4.0 * 1.5 / PI)).abs() < 1e-5);
    assert!((d["partial_sum_quarter"].as_f64().unwrap() - partial_sum(Wave::Square, 7, 1.5, PI / 2.0)).abs() < 1e-5);
    // the exact wave expression gives the plateau at a quarter period
    let ex = Expr::parse(d["exact_expr"].as_str().unwrap()).unwrap().eval(&[("x", xc + period / 4.0)]).unwrap();
    assert!((ex - (yc + sc * 1.5)).abs() < 1e-5);
}

#[test]
fn scene_is_valid_shows_the_readout_and_every_wave_works() {
    for (wave, id) in [("square", "a"), ("sawtooth", "b"), ("triangle", "c")] {
        let mut s = session();
        let o = run(&mut s, json!({"id": id, "wave": wave, "n": 9, "start": 0, "duration": 4}));
        let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
        assert!(sc.validate().is_empty(), "{wave}: {:?}", sc.validate());
        assert!(!o.created.is_empty());
        let l = call(&mut s, "lint_scene", json!({})).unwrap();
        let iss = l.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
        assert!(iss.is_empty(), "{wave}: {iss:#?}");
        let t0 = texts(&s, 0.0);
        assert!(t0.iter().any(|t| t == "N = 1 harmonics"), "{t0:?}");
        let t_end = texts(&s, 4.5);
        assert!(t_end.iter().any(|t| t == "N = 9 harmonics"), "{t_end:?}");
        assert!(t_end.iter().any(|t| t.contains("amplitude A = 1")), "{t_end:?}");
    }
}

#[test]
fn bad_inputs_are_rejected() {
    let mut s = session();
    for args in [json!({"wave": "noise"}), json!({"n": 0}), json!({"n": 51}), json!({"amplitude": -1}), json!({"periods": 9})] {
        assert!(call(&mut s, "phys_fourier", args.clone()).is_err(), "{args}");
    }
}
