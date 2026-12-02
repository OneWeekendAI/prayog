//! `phys_circuit`: Ohm's law in the returned data, in the drawn readout and in the dot-speed tracker; series and
//! parallel totals; junction currents; an open switch gives 0 A and no moving dots.
use prayog_core::{frame, Scene};
use prayog_tools::physics::circuit::{parallel_r, series_r};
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
    call(s, "phys_circuit", args).unwrap_or_else(|e| panic!("phys_circuit failed: {e}"))
}
fn valid(s: &Session) {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
}
fn f(o: &Outcome, key: &str) -> f64 {
    o.data[key].as_f64().unwrap_or_else(|| panic!("data.{key} missing: {}", o.data))
}
/// Text shown at t = 0 for display item `id`.
fn shown(s: &Session, id: &str) -> String {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    for i in frame(&sc, 0.0) {
        let v = serde_json::to_value(i).unwrap();
        if v["id"] == id {
            return v["text"].as_str().unwrap().to_string();
        }
    }
    panic!("no display item {id}");
}
/// The number in "I = 1.5 A".
fn number_in(text: &str) -> f64 {
    text.split('=').nth(1).unwrap().split_whitespace().next().unwrap().parse().unwrap()
}
/// Current a charge tracker implies: the end value of its tween over the tween's duration.
fn tracker_current(s: &Session, tracker: &str) -> f64 {
    let a = s.scene()["timeline"].as_array().unwrap().iter().rfind(|a| a["tracker"] == tracker).unwrap_or_else(|| panic!("no tween for {tracker}"));
    a["to"].as_f64().unwrap() / a["duration"].as_f64().unwrap()
}
fn count(s: &Session, prefix: &str) -> usize {
    s.scene()["objects"].as_array().unwrap().iter().filter(|o| o["id"].as_str().unwrap_or("").starts_with(prefix)).count()
}

#[test]
fn ohms_law_in_data_readout_and_dot_speed() {
    // exact decimals, so the text is exact too
    for (v, r) in [(9.0, 6.0), (12.0, 4.0), (5.0, 8.0), (1.5, 2.0), (24.0, 3.0), (7.0, 0.5)] {
        let mut s = session();
        let o = run(&mut s, json!({"id": "circ", "layout": "single", "v": v, "resistors": [r], "start": 0}));
        valid(&s);
        let want = v / r;
        assert!((f(&o, "i_total") - want).abs() < 1e-9, "data I for {v} V, {r} Ohm");
        assert!((number_in(&shown(&s, "circ_i")) - want).abs() < 1e-9, "readout I for {v} V, {r} Ohm");
        assert!((tracker_current(&s, "circ_q") - want).abs() < 1e-9, "dot speed tracker for {v} V, {r} Ohm");
        assert!((number_in(&shown(&s, "circ_v")) - v).abs() < 1e-9);
    }
    // awkward ratio: data and tracker to 1e-9, the readout rounded to 3 decimals
    let mut s = session();
    let o = run(&mut s, json!({"id": "circ", "v": 10.0, "resistors": [3.0], "start": 0}));
    assert!((f(&o, "i_total") - 10.0 / 3.0).abs() < 1e-9);
    assert!((tracker_current(&s, "circ_q") - 10.0 / 3.0).abs() < 1e-9);
    assert!((number_in(&shown(&s, "circ_i")) - 10.0 / 3.0).abs() < 5e-4);
}

#[test]
fn series_and_parallel_totals() {
    assert!((series_r(&[6.0, 3.0]) - 9.0).abs() < 1e-12);
    assert!((parallel_r(&[6.0, 3.0]) - 2.0).abs() < 1e-12);
    let mut s = session();
    let o = run(&mut s, json!({"id": "ser", "layout": "series", "v": 18, "resistors": [6, 3], "start": 0}));
    assert!((f(&o, "r_total") - 9.0).abs() < 1e-9);
    assert!((f(&o, "i_total") - 2.0).abs() < 1e-9);
    assert!(o.data["branch_currents"].as_array().unwrap().iter().all(|i| (i.as_f64().unwrap() - 2.0).abs() < 1e-9), "same current through both");
    assert_eq!(shown(&s, "ser_r"), "R = 9 Ohm");
    let mut s = session();
    let o = run(&mut s, json!({"id": "par", "layout": "parallel", "v": 18, "resistors": [6, 3], "start": 0}));
    valid(&s);
    assert!((f(&o, "r_total") - 2.0).abs() < 1e-9);
    assert!((f(&o, "i_total") - 9.0).abs() < 1e-9);
    let br: Vec<f64> = o.data["branch_currents"].as_array().unwrap().iter().map(|i| i.as_f64().unwrap()).collect();
    assert!((br[0] - 3.0).abs() < 1e-9 && (br[1] - 6.0).abs() < 1e-9, "{br:?}");
    assert!((tracker_current(&s, "par_q1") - 3.0).abs() < 1e-9 && (tracker_current(&s, "par_q2") - 6.0).abs() < 1e-9);
    assert!((tracker_current(&s, "par_q") - 9.0).abs() < 1e-9);
    assert_eq!(shown(&s, "par_i1"), "I1 = 3 A");
    assert_eq!(shown(&s, "par_i2"), "I2 = 6 A");
}

#[test]
fn junction_currents_sum_to_the_total() {
    for (v, r1, r2) in [(9.0, 6.0, 3.0), (12.0, 5.0, 20.0), (3.3, 1.0, 1.0)] {
        let mut s = session();
        let o = run(&mut s, json!({"layout": "parallel", "v": v, "resistors": [r1, r2], "start": 0}));
        let js = o.data["junctions"].as_array().unwrap();
        assert_eq!(js.len(), 2);
        for j in js {
            assert!((j["in"].as_f64().unwrap() - j["out"].as_f64().unwrap()).abs() < 1e-9, "{j}");
            assert!((j["in"].as_f64().unwrap() - f(&o, "i_total")).abs() < 1e-9 || (j["in"].as_f64().unwrap() - (v / r1 + v / r2)).abs() < 1e-9);
        }
        let sum: f64 = o.data["branch_currents"].as_array().unwrap().iter().map(|i| i.as_f64().unwrap()).sum();
        assert!((sum - f(&o, "i_total")).abs() < 1e-9);
    }
    let mut s = session();
    assert_eq!(run(&mut s, json!({"layout": "series", "start": 0})).data["junctions"], json!([]));
}

#[test]
fn open_switch_means_zero_current_and_no_moving_dots() {
    let mut s = session();
    let o = run(&mut s, json!({"id": "circ", "layout": "parallel", "v": 9, "switch_closed": false, "start": 0}));
    valid(&s);
    assert_eq!(f(&o, "i_total"), 0.0);
    assert!(o.data["branch_currents"].as_array().unwrap().iter().all(|i| i.as_f64().unwrap() == 0.0));
    assert_eq!(shown(&s, "circ_i"), "I = 0 A");
    assert_eq!(count(&s, "circ_dot"), 0, "no dots without current");
    assert!(s.scene()["timeline"].as_array().unwrap().iter().all(|a| a["tracker"] != "circ_q"), "no charge flows");
    // closing later: starts at 0 A, then I = V / R
    let mut s = session();
    let o = run(&mut s, json!({"id": "circ", "layout": "single", "v": 12, "resistors": [4], "switch_at": 2.5, "start": 0}));
    valid(&s);
    assert_eq!(shown(&s, "circ_i"), "I = 0 A");
    assert!((f(&o, "i_total") - 3.0).abs() < 1e-9);
    assert!(count(&s, "circ_dot") > 0);
    let tw = s.scene()["timeline"].as_array().unwrap().iter().find(|a| a["tracker"] == "circ_q").unwrap().clone();
    assert!((tw["start"].as_f64().unwrap() - 2.5).abs() < 1e-9, "dots start moving when the switch closes");
}

#[test]
fn bulb_glow_scales_with_power_and_layouts_lint_clean() {
    let mut glow = vec![];
    for v in [3.0, 6.0] {
        let mut s = session();
        let o = run(&mut s, json!({"id": "circ", "layout": "series", "v": v, "resistors": [6, 3], "bulb": true, "rated_power": 20, "start": 0}));
        valid(&s);
        let p = o.data["powers"][1].as_f64().unwrap();
        assert!((p - (v / 9.0f64).powi(2) * 3.0).abs() < 1e-9);
        glow.push(f(&o, "bulb_brightness"));
        let lint = call(&mut s, "lint_scene", json!({})).unwrap();
        let iss = lint.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
        assert!(iss.is_empty(), "{iss:#?}");
    }
    assert!(glow[1] > glow[0] * 3.9 && glow[1] < glow[0] * 4.1, "power x4 gives glow x4 below saturation: {glow:?}");
}

#[test]
fn bad_input_errors() {
    let mut s = session();
    for bad in [json!({"layout": "ring"}), json!({"v": -1}), json!({"resistors": [0]}), json!({"layout": "parallel", "resistors": [1, 2, 3]}), json!({"layout": "series", "resistors": [1]}), json!({"rect": [-1, 0, 5, 5]}), json!({"rect": [1, 1, 2, 2], "size": [1, 1]})] {
        assert!(call(&mut s, "phys_circuit", bad.clone()).is_err(), "{bad}");
    }
}
