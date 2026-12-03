//! `phys_maxwell`: the characteristic speeds against known values (N2 at 300 K: v_rms 517 m/s, v_p 422 m/s), the
//! normalised density peaking at v_p, and the tool-level behaviour (valid scene, dots stay in the box, readouts).
use prayog_core::{frame, Scene};
use prayog_tools::physics::maxwell::*;
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

const N2: f64 = 28.0134;

fn session() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", json!({"x_min": 0, "x_max": 16, "y_min": 0, "y_max": 9, "start": 0})).unwrap();
    s
}
fn run(s: &mut Session, args: Value) -> Outcome {
    call(s, "phys_maxwell", args).unwrap_or_else(|e| panic!("phys_maxwell failed: {e}"))
}
fn items(s: &Session, t: f64) -> Vec<Value> {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    frame(&sc, t).into_iter().map(|i| serde_json::to_value(i).unwrap()).collect()
}

#[test]
fn n2_at_300_k_has_the_textbook_speeds() {
    let (rms, p, mean) = (v_rms(300.0, N2), v_p(300.0, N2), v_mean(300.0, N2));
    assert!((rms - 517.0).abs() < 1.0, "v_rms {rms}");
    assert!((p - 422.0).abs() < 1.0, "v_p {p}");
    assert!((mean - 476.0).abs() < 1.0, "mean {mean}");
    // exact ratios: v_rms / v_p = sqrt(3/2), mean / v_p = 2 / sqrt(pi)
    assert!((rms / p - 1.5f64.sqrt()).abs() < 1e-12);
    assert!((mean / p - 2.0 / std::f64::consts::PI.sqrt()).abs() < 1e-12);
    // v ~ sqrt(T / m)
    assert!((v_rms(1200.0, N2) / rms - 2.0).abs() < 1e-12);
    assert!((v_rms(300.0, 4.0 * N2) / rms - 0.5).abs() < 1e-12);
}

#[test]
fn density_is_normalised_peaks_at_v_p_and_has_the_right_mean() {
    let (t, m) = (300.0, N2);
    let (dv, top) = (0.05, 6000.0);
    let k = (top / dv) as usize;
    let (mut area, mut mean, mut v2) = (0.0, 0.0, 0.0);
    let mut best = (0.0, 0.0);
    for i in 0..k {
        let v = (i as f64 + 0.5) * dv;
        let f = pdf(v, t, m);
        area += f * dv;
        mean += v * f * dv;
        v2 += v * v * f * dv;
        if f > best.1 {
            best = (v, f);
        }
    }
    assert!((area - 1.0).abs() < 1e-6, "{area}");
    assert!((mean - v_mean(t, m)).abs() < 0.01, "{mean}");
    assert!((v2.sqrt() - v_rms(t, m)).abs() < 0.01);
    assert!((best.0 - v_p(t, m)).abs() < 0.1, "{best:?}");
}

#[test]
fn tool_reports_the_speeds_and_draws_a_valid_scene() {
    let mut s = session();
    let o = run(&mut s, json!({"id": "mb", "temperature_k": 300, "mass": 28.0134, "n": 150, "seed": 3, "start": 0, "duration": 6}));
    let d = &o.data;
    assert!((d["v_rms"].as_f64().unwrap() - 517.0).abs() < 1.0);
    assert!((d["v_p"].as_f64().unwrap() - 422.0).abs() < 1.0);
    // the dots' own speeds follow the distribution (150 samples: a few percent)
    assert!((d["sample_v_rms"].as_f64().unwrap() / d["v_rms"].as_f64().unwrap() - 1.0).abs() < 0.12, "{d}");
    assert!((d["sample_v_mean"].as_f64().unwrap() / d["v_mean"].as_f64().unwrap() - 1.0).abs() < 0.12, "{d}");
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
    let l = call(&mut s, "lint_scene", json!({})).unwrap();
    let iss = l.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
    assert!(iss.is_empty(), "{iss:#?}");
    let texts: Vec<String> = items(&s, 0.5).iter().filter(|i| i["type"] == "text").map(|i| i["text"].as_str().unwrap_or("").to_string()).collect();
    assert!(texts.iter().any(|t| t == "v_rms = 517 m/s"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "v_p = 422 m/s"), "{texts:?}");
    assert!(texts.iter().any(|t| t.contains("T = 300 K") && t.contains("N = 150")), "{texts:?}");
    // the curve is drawn
    assert!(items(&s, 1.0).iter().any(|i| i["id"] == "mb_curve"), "curve item");
}

#[test]
fn dots_stay_inside_the_box_and_hotter_gas_moves_faster() {
    let mut s = session();
    run(&mut s, json!({"id": "g", "n": 100, "seed": 5, "start": 0, "duration": 8}));
    let bx = items(&s, 0.0).into_iter().find(|i| i["id"] == "g_box").unwrap();
    let pts: Vec<[f64; 2]> = bx["points"].as_array().unwrap().iter().map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()]).collect();
    let (x0, x1) = (pts.iter().map(|p| p[0]).fold(f64::MAX, f64::min), pts.iter().map(|p| p[0]).fold(f64::MIN, f64::max));
    let (y0, y1) = (pts.iter().map(|p| p[1]).fold(f64::MAX, f64::min), pts.iter().map(|p| p[1]).fold(f64::MIN, f64::max));
    for t in [0.0, 1.3, 4.1, 7.9] {
        let dots: Vec<Value> = items(&s, t).into_iter().filter(|i| i["type"] == "circle" && i["id"].as_str().unwrap_or("").starts_with("g_p")).collect();
        assert_eq!(dots.len(), 100);
        for i in dots {
            let (x, y) = (i["c"][0].as_f64().unwrap(), i["c"][1].as_f64().unwrap());
            assert!(x >= x0 - 0.5 && x <= x1 + 0.5 && y >= y0 - 0.5 && y <= y1 + 0.5, "t={t}: ({x}, {y}) outside {x0}..{x1}, {y0}..{y1}");
        }
    }
    let cold = run(&mut session(), json!({"temperature_k": 100, "start": 0}));
    let hot = run(&mut session(), json!({"temperature_k": 900, "start": 0}));
    assert!((hot.data["v_rms"].as_f64().unwrap() / cold.data["v_rms"].as_f64().unwrap() - 3.0).abs() < 1e-6);
}

#[test]
fn bad_inputs_are_rejected() {
    let mut s = session();
    for args in [json!({"temperature_k": 0}), json!({"temperature_k": -5}), json!({"mass": 0}), json!({"n": 5}), json!({"n": 500}), json!({"duration": 0})] {
        assert!(call(&mut s, "phys_maxwell", args.clone()).is_err(), "{args}");
    }
}
