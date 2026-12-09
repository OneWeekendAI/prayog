//! `phys_semiconductor`: the diode equation, VT = kT/q, the p-n junction widths, rectifier output and period, every gate's
//! truth table, errors, lint in both looks and the cards.
use prayog_core::Scene;
use prayog_tools::physics::semiconductor as sc;
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn session(style: &str) -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", json!({"x_min": 0, "x_max": 20, "y_min": 0, "y_max": 9, "style": style, "start": 0})).unwrap();
    s
}
fn run(s: &mut Session, args: Value) -> Outcome {
    call(s, "phys_semiconductor", args.clone()).unwrap_or_else(|e| panic!("phys_semiconductor {args} failed: {e}"))
}
fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol * (1.0 + b.abs()), "{a} vs {b}");
}
fn f(o: &Outcome, key: &str) -> f64 {
    o.data[key].as_f64().unwrap_or_else(|| panic!("data.{key} missing: {}", o.data))
}
fn texts(s: &Session) -> Vec<String> {
    s.scene()["objects"].as_array().unwrap().iter().filter_map(|o| o["text"].as_str().map(String::from)).collect()
}

#[test]
fn thermal_voltage_and_diode_equation() {
    // VT = kT/q = 25.85 mV at 300 K
    near(sc::thermal_voltage(300.0), 0.025852, 1e-3);
    let vt = sc::thermal_voltage(300.0);
    // I = Is (e^(V/VT) - 1): zero at 0 V, -Is far in reverse, Is e^(V/VT) in forward
    near(sc::diode_current(1e-14, 1.0, vt, 0.0), 0.0, 1e-12);
    near(sc::diode_current(1e-14, 1.0, vt, -1.0), -1e-14, 1e-9);
    near(sc::diode_current(1e-14, 1.0, vt, 0.7), 1e-14 * (0.7 / vt).exp(), 1e-12);
    near(sc::diode_current(1e-14, 2.0, vt, 0.7), 1e-14 * ((0.7 / (2.0 * vt)).exp() - 1.0), 1e-12);
    // the knee: Si about 0.7 V and Ge about 0.3 V at 10 mA, and the inverse round-trips
    let k = sc::voltage_at(1e-14, 1.0, vt, 1e-2);
    assert!((0.69..0.73).contains(&k), "{k}");
    near(sc::diode_current(1e-14, 1.0, vt, k), 1e-2, 1e-9);
    let kg = sc::voltage_at(1e-7, 1.0, vt, 1e-2);
    assert!((0.28..0.32).contains(&kg), "{kg}");
    let o = run(&mut session("2.5d"), json!({"mode": "diode_iv", "voltage": 0.6, "temperature": 300}));
    near(f(&o, "vt_v"), vt, 1e-12);
    near(f(&o, "i_a"), 1e-14 * ((0.6 / vt).exp() - 1.0), 1e-9);
    near(f(&o, "is_a"), 1e-14, 1e-12);
    // hotter: VT scales with T
    let hot = run(&mut session("2.5d"), json!({"mode": "diode_iv", "temperature": 400, "voltage": 0.5}));
    near(f(&hot, "vt_v"), 400.0 * 1.380649e-23 / 1.602176634e-19, 1e-9);
    // reverse current is -Is and breakdown conducts hard
    let rev = run(&mut session("2.5d"), json!({"mode": "diode_iv", "voltage": -1}));
    near(f(&rev, "i_a"), -1e-14, 1e-6);
    let z = run(&mut session("2.5d"), json!({"mode": "diode_iv", "breakdown": 5, "voltage": -5.5}));
    assert!(f(&z, "i_a") < -1e-6, "{}", f(&z, "i_a"));
}

#[test]
fn junction_width_follows_bias() {
    let w = |b: f64| f(&run(&mut session("2.5d"), json!({"mode": "pn", "bias": b})), "w_um");
    let (wf, w0, wr) = (w(0.4), w(0.0), w(-5.0));
    assert!(wf < w0 && w0 < wr, "{wf} {w0} {wr}");
    // W ~ sqrt(V0 - V): the ratio of widths is the root of the ratio of barriers
    let vbi = f(&run(&mut session("2.5d"), json!({"mode": "pn"})), "vbi_v");
    assert!((0.6..0.8).contains(&vbi), "{vbi}");
    near(wr / w0, ((vbi + 5.0) / vbi).sqrt(), 1e-9);
    near(w0, 0.42, 0.05);
    let ge = f(&run(&mut session("2.5d"), json!({"mode": "pn", "material": "ge"})), "vbi_v");
    assert!(ge < vbi);
    let o = run(&mut session("2.5d"), json!({"mode": "pn", "bias": 0.3}));
    assert_eq!(o.data["regime"], "forward");
    near(f(&o, "e_max_kv_per_cm"), 2.0 * (vbi - 0.3) / (f(&o, "w_um") * 1e-4) / 1e3, 1e-9);
}

#[test]
fn rectifier_is_non_negative_with_the_right_period() {
    for full in [false, true] {
        for k in 0..400 {
            let v = 5.0 * (2.0 * std::f64::consts::PI * k as f64 / 400.0).sin();
            assert!(sc::rectify(v, full, 0.7) >= 0.0);
        }
    }
    // half-wave blocks the negative half, bridge folds it up (two drops)
    near(sc::rectify(-3.0, false, 0.7), 0.0, 1e-12);
    near(sc::rectify(3.0, false, 0.7), 2.3, 1e-12);
    near(sc::rectify(-3.0, true, 0.7), 1.6, 1e-12);
    let h = run(&mut session("2.5d"), json!({"mode": "rectifier", "kind": "half", "vpeak": 5, "frequency": 50}));
    near(f(&h, "period_ms"), 20.0, 1e-12);
    near(f(&h, "output_period_ms"), 20.0, 1e-12);
    near(f(&h, "out_peak_v"), 4.3, 1e-12);
    let fu = run(&mut session("2.5d"), json!({"mode": "rectifier", "kind": "full", "vpeak": 5, "frequency": 50}));
    near(f(&fu, "output_period_ms"), 10.0, 1e-12);
    near(f(&fu, "out_peak_v"), 3.6, 1e-12);
    // ideal averages: Vp/pi and 2 Vp/pi
    let hi = run(&mut session("2.5d"), json!({"mode": "rectifier", "kind": "half", "drop": 0}));
    near(f(&hi, "vdc_v"), 5.0 / std::f64::consts::PI, 1e-3);
    let fi = run(&mut session("2.5d"), json!({"mode": "rectifier", "kind": "full", "drop": 0}));
    near(f(&fi, "vdc_v"), 10.0 / std::f64::consts::PI, 1e-3);
}

#[test]
fn every_gate_truth_table() {
    let tables: [(&str, [u8; 4]); 6] = [("and", [0, 0, 0, 1]), ("or", [0, 1, 1, 1]), ("not", [1, 1, 0, 0]), ("nand", [1, 1, 1, 0]), ("nor", [1, 0, 0, 0]), ("xor", [0, 1, 1, 0])];
    for (g, want) in tables {
        // rows in the order A B = 00, 01, 10, 11 (not ignores B)
        for (k, w) in want.iter().enumerate() {
            let (a, b) = ((k / 2) % 2 == 1, k % 2 == 1);
            assert_eq!(sc::gate(g, a, b), Some(*w == 1), "{g} {a} {b}");
        }
        let o = run(&mut session("2.5d"), json!({"mode": "gates", "gate": g}));
        assert_eq!(o.data["truth_table"][g], json!(want), "{g}");
    }
    assert_eq!(sc::gate("nope", true, true), None);
    let all = run(&mut session("2.5d"), json!({"mode": "gates", "gate": "all"}));
    assert_eq!(all.data["truth_table"].as_object().unwrap().len(), 6);
}

#[test]
fn errors_are_clear() {
    let e = |s: &mut Session, a: Value| call(s, "phys_semiconductor", a.clone()).err().unwrap_or_else(|| panic!("{a} should fail")).to_string();
    let mut s = session("2.5d");
    assert!(e(&mut s, json!({"mode": "nope"})).contains("unknown mode"));
    assert!(e(&mut s, json!({"material": "gaas"})).contains("unknown material"));
    assert!(e(&mut s, json!({"mode": "gates", "gate": "maybe"})).contains("unknown gate"));
    assert!(e(&mut s, json!({"mode": "rectifier", "kind": "third"})).contains("unknown kind"));
    assert!(e(&mut s, json!({"bias": 0.69})).contains("built-in"));
    assert!(e(&mut s, json!({"bias": -11})).contains("bias"));
    assert!(e(&mut s, json!({"mode": "diode_iv", "voltage": 3})).contains("voltage"));
    assert!(e(&mut s, json!({"mode": "rectifier", "vpeak": 0.5})).contains("diode drop"));
    assert!(e(&mut s, json!({"mode": "gates", "bias": 0.1})).contains("`pn` only"));
    assert!(e(&mut s, json!({"mode": "pn", "gate": "and"})).contains("`gates` only"));
    assert!(e(&mut s, json!({"mode": "pn", "kind": "full"})).contains("`rectifier` only"));
    assert!(e(&mut s, json!({"mode": "pn", "breakdown": 5})).contains("`diode_iv` only"));
    assert!(e(&mut s, json!({"size": [3, 2]})).contains("too small"));
}

#[test]
fn lint_clean_in_both_looks_and_scene_valid() {
    for style in ["2.5d", "flat"] {
        for args in [
            json!({"mode": "pn"}),
            json!({"mode": "pn", "bias": 0.5}),
            json!({"mode": "pn", "bias": -8}),
            json!({"mode": "pn", "material": "ge", "bias": 0.2}),
            json!({"mode": "diode_iv"}),
            json!({"mode": "diode_iv", "material": "ge"}),
            json!({"mode": "diode_iv", "breakdown": 5, "voltage": -5.3}),
            json!({"mode": "diode_iv", "voltage": -1}),
            json!({"mode": "diode_iv", "voltage": 0.3}),
            json!({"mode": "rectifier"}),
            json!({"mode": "rectifier", "kind": "full"}),
            json!({"mode": "rectifier", "kind": "full", "vpeak": 12, "frequency": 60, "drop": 0}),
            json!({"mode": "gates"}),
            json!({"mode": "gates", "gate": "or"}),
            json!({"mode": "gates", "gate": "not"}),
            json!({"mode": "gates", "gate": "nand"}),
            json!({"mode": "gates", "gate": "nor"}),
            json!({"mode": "gates", "gate": "xor"}),
            json!({"mode": "gates", "gate": "all"}),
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
    run(&mut s, json!({"mode": "pn", "bias": 0.4}));
    let t = texts(&s);
    assert!(t.iter().any(|x| x.contains("forward bias")), "{t:?}");
    assert!(t.iter().any(|x| x.contains("depletion W")), "{t:?}");
    let ids = |s: &Session| -> Vec<String> { s.scene()["objects"].as_array().unwrap().iter().filter_map(|o| o["id"].as_str().map(String::from)).collect() };
    let mut g = session("2.5d");
    run(&mut g, json!({"mode": "gates", "gate": "xor"}));
    assert!(texts(&g).iter().any(|x| x.contains("XOR gate")), "{:?}", texts(&g));
    let mut fl = session("flat");
    run(&mut fl, json!({"style": "flat"}));
    assert!(ids(&s).iter().any(|i| i.starts_with("plate_semi_main")));
    assert!(!ids(&fl).iter().any(|i| i.contains("plate_semi_main_")));
    assert!(prayog_tools::find_tool("phys_semiconductor").is_some());
}
