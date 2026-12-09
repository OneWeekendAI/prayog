//! `phys_ac`: closed forms (reactances, Z, phi sign, power, f0, Q, bandwidth), the phasor geometry, the transformer, errors,
//! lint in both looks and the cards.
use prayog_core::Scene;
use prayog_tools::physics::ac;
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};
use std::f64::consts::{PI, TAU};

fn session(style: &str) -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", json!({"x_min": 0, "x_max": 20, "y_min": 0, "y_max": 9, "style": style, "start": 0})).unwrap();
    s
}
fn run(s: &mut Session, args: Value) -> Outcome {
    call(s, "phys_ac", args.clone()).unwrap_or_else(|e| panic!("phys_ac {args} failed: {e}"))
}
fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol * (1.0 + b.abs()), "{a} vs {b}");
}
fn f(o: &Outcome, key: &str) -> f64 {
    o.data[key].as_f64().unwrap_or_else(|| panic!("data.{key} missing: {}", o.data))
}
fn xy(o: &Outcome, key: &str) -> [f64; 2] {
    let a = o.data["phasors"][key].as_array().unwrap_or_else(|| panic!("phasors.{key} missing"));
    [a[0].as_f64().unwrap(), a[1].as_f64().unwrap()]
}
fn texts(s: &Session) -> Vec<String> {
    s.scene()["objects"].as_array().unwrap().iter().filter_map(|o| o["text"].as_str().map(String::from)).collect()
}

#[test]
fn impedance_closed_forms() {
    // R = 20, L = 0.1 H, C = 50 uF, V = 100 V, f = 100 Hz
    let o = run(&mut session("2.5d"), json!({"mode": "impedance"}));
    let w = TAU * 100.0;
    near(f(&o, "x_l"), w * 0.1, 1e-12);
    near(f(&o, "x_c"), 1.0 / (w * 5e-5), 1e-12);
    let z = (400.0f64 + (w * 0.1 - 1.0 / (w * 5e-5)).powi(2)).sqrt();
    near(f(&o, "z"), z, 1e-12);
    near(f(&o, "i_rms"), 100.0 / z, 1e-12);
    near(f(&o, "power_factor"), 20.0 / z, 1e-12);
    near(f(&o, "power"), 100.0 * (100.0 / z) * (20.0 / z), 1e-12); // V I cos(phi) = I^2 R
    near(f(&o, "power"), (100.0 / z).powi(2) * 20.0, 1e-12);
    near(f(&o, "i_peak"), f(&o, "i_rms") * 2f64.sqrt(), 1e-12);
}

#[test]
fn phase_sign_leading_lagging_and_resonance_zero() {
    let ind = run(&mut session("2.5d"), json!({"f": 200})); // above f0 = 71 Hz: inductive
    assert!(f(&ind, "phi") > 0.0 && ind.data["leading"] == "voltage leads");
    near(f(&ind, "phi"), ((f(&ind, "x_l") - f(&ind, "x_c")) / 20.0).atan(), 1e-12);
    let cap = run(&mut session("2.5d"), json!({"f": 30})); // below f0: capacitive
    assert!(f(&cap, "phi") < 0.0 && cap.data["leading"] == "voltage lags");
    let f0 = 1.0 / (TAU * (0.1f64 * 5e-5).sqrt());
    let res = run(&mut session("2.5d"), json!({"f": f0}));
    assert!(f(&res, "phi").abs() < 1e-9 && f(&res, "z") < 20.0 + 1e-9);
    near(f(&res, "i_rms"), 100.0 / 20.0, 1e-9);
    near(f(&res, "power_factor"), 1.0, 1e-9);
}

#[test]
fn resonance_f0_q_bandwidth() {
    let o = run(&mut session("2.5d"), json!({"mode": "resonance"}));
    let f0 = 1.0 / (TAU * (0.1f64 * 5e-5).sqrt());
    near(f(&o, "f0"), f0, 1e-12);
    near(f(&o, "q"), (0.1f64 / 5e-5).sqrt() / 20.0, 1e-12);
    near(f(&o, "bandwidth"), f0 / f(&o, "q"), 1e-12);
    near(f(&o, "bandwidth"), 20.0 / (TAU * 0.1), 1e-12); // R / 2 pi L
    near(f(&o, "f_high") - f(&o, "f_low"), f(&o, "bandwidth"), 1e-9);
    // the half-power points really carry I_max / sqrt 2, and the product of the two is f0^2
    for key in ["f_low", "f_high"] {
        near(ac::i_at(100.0, 20.0, 0.1, 5e-5, f(&o, key)), 5.0 / 2f64.sqrt(), 1e-9);
    }
    near(f(&o, "f_low") * f(&o, "f_high"), f0 * f0, 1e-9);
    // three curves: r/2, r, 2r; a smaller R gives a larger Q and a taller, narrower peak
    let cv = o.data["curves"].as_array().unwrap();
    assert_eq!(cv.len(), 3);
    let q = |k: usize| cv[k]["q"].as_f64().unwrap();
    assert!(q(1) > q(0) && q(0) > q(2)); // curves are r, r/2, 2r
    near(q(1), 2.0 * f(&o, "q"), 1e-12);
    near(q(2), 0.5 * f(&o, "q"), 1e-12);
    let two = run(&mut session("2.5d"), json!({"mode": "resonance", "r_extra": [5]}));
    assert_eq!(two.data["curves"].as_array().unwrap().len(), 2);
}

#[test]
fn phasor_geometry() {
    let o = run(&mut session("2.5d"), json!({"mode": "phasor", "wt_deg": 40}));
    let (r, l, c) = (xy(&o, "v_r"), xy(&o, "v_l"), xy(&o, "v_c"));
    let v = xy(&o, "v");
    let dot = |a: [f64; 2], b: [f64; 2]| a[0] * b[0] + a[1] * b[1];
    let cross = |a: [f64; 2], b: [f64; 2]| a[0] * b[1] - a[1] * b[0];
    // V_L is 90 degrees ahead of V_R, V_C 90 degrees behind
    assert!(dot(r, l).abs() < 1e-9 * f(&o, "v_r") * f(&o, "v_l") && cross(r, l) > 0.0);
    assert!(dot(r, c).abs() < 1e-9 * f(&o, "v_r") * f(&o, "v_c") && cross(r, c) < 0.0);
    // V_R is along the current at wt, the resultant is the vector sum and has magnitude I Z
    near(r[1].atan2(r[0]), 40f64.to_radians(), 1e-12);
    near(v[0], r[0] + l[0] + c[0], 1e-12);
    near(v[1], r[1] + l[1] + c[1], 1e-12);
    near(v[0].hypot(v[1]), f(&o, "i_rms") * f(&o, "z"), 1e-9);
    near(v[0].hypot(v[1]), 100.0, 1e-9); // the source rms voltage
    // V leads V_R by phi
    near(v[1].atan2(v[0]) - r[1].atan2(r[0]), f(&o, "phi"), 1e-9);
    near(f(&o, "v_l") / f(&o, "v_c"), f(&o, "x_l") / f(&o, "x_c"), 1e-12);
    assert!(f(&o, "phi") > 0.0 && f(&o, "phi") < PI / 2.0);
}

#[test]
fn transformer_is_the_turns_ratio() {
    let o = run(&mut session("2.5d"), json!({"mode": "transformer", "v_rms": 120, "np": 100, "ns": 400, "r": 20}));
    near(f(&o, "v_s"), 480.0, 1e-12);
    near(f(&o, "ratio"), 4.0, 1e-12);
    near(f(&o, "i_s"), 24.0, 1e-12);
    near(f(&o, "i_p"), 96.0, 1e-12); // Ip / Is = Ns / Np
    near(f(&o, "v_s") * f(&o, "i_s"), 120.0 * f(&o, "i_p"), 1e-12); // ideal: power in = power out
    let down = run(&mut session("2.5d"), json!({"mode": "transformer", "np": 500, "ns": 50}));
    near(f(&down, "v_s"), 10.0, 1e-12);
}

#[test]
fn errors_are_clear() {
    let e = |s: &mut Session, a: Value| call(s, "phys_ac", a.clone()).err().unwrap_or_else(|| panic!("{a} should fail")).to_string();
    let mut s = session("2.5d");
    assert!(e(&mut s, json!({"mode": "nope"})).contains("unknown mode"));
    for bad in [json!({"r": 0}), json!({"l": -1}), json!({"c": 0}), json!({"v_rms": 0}), json!({"f": 0})] {
        e(&mut s, bad);
    }
    assert!(e(&mut s, json!({"mode": "resonance", "r_extra": [1, 2, 3]})).contains("at most two"));
    assert!(e(&mut s, json!({"mode": "impedance", "r_extra": [1]})).contains("resonance"));
    assert!(e(&mut s, json!({"mode": "impedance", "wt_deg": 10})).contains("phasor"));
    assert!(e(&mut s, json!({"np": 10})).contains("transformer"));
    assert!(e(&mut s, json!({"size": [3, 2]})).contains("too small"));
}

#[test]
fn lint_clean_in_both_looks_and_scene_valid() {
    for style in ["2.5d", "flat"] {
        for args in [
            json!({"mode": "phasor"}),
            json!({"mode": "phasor", "f": 30, "wt_deg": 120}),
            json!({"mode": "phasor", "f": 71.2, "wt_deg": 0}),
            json!({"mode": "impedance"}),
            json!({"mode": "impedance", "f": 20, "r": 200}),
            json!({"mode": "resonance"}),
            json!({"mode": "resonance", "r": 5, "r_extra": [20], "f": 500}),
            json!({"mode": "transformer"}),
            json!({"mode": "transformer", "np": 500, "ns": 50, "f": 50}),
        ] {
            let mut s = session(style);
            let mut a = args.clone();
            a["style"] = json!(style);
            run(&mut s, a);
            let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
            assert!(sc.validate().is_empty(), "{:?}", sc.validate());
            let lint = call(&mut s, "lint_scene", json!({})).unwrap();
            let iss = lint.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
            assert!(iss.is_empty(), "{style} {args}: {iss:#?}");
        }
    }
}

#[test]
fn cards_readouts_and_registration() {
    let mut s = session("2.5d");
    run(&mut s, json!({"mode": "impedance"}));
    let t = texts(&s);
    assert!(t.iter().any(|x| x.contains("XL = ωL = 62.8 Ω")), "{t:?}");
    assert!(t.iter().any(|x| x.contains("R = 20 Ω")) && t.iter().any(|x| x.contains("L = 100 mH")) && t.iter().any(|x| x.contains("C = 50 µF")), "{t:?}");
    let ids = |s: &Session| -> Vec<String> { s.scene()["objects"].as_array().unwrap().iter().filter_map(|o| o["id"].as_str().map(String::from)).collect() };
    let mut fl = session("flat");
    run(&mut fl, json!({"style": "flat"}));
    assert!(ids(&s).iter().any(|i| i.starts_with("plate_ac_circuit")));
    assert!(!ids(&fl).iter().any(|i| i.contains("plate_ac_circuit_")));
    assert!(prayog_tools::find_tool("phys_ac").is_some());
}
