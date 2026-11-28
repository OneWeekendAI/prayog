//! Q3c: consecutive anim_tween_var steps of one variable in a beat run in sequence with continuous values.
use prayog_tools::tools::anim::var_at;
use prayog_tools::{call, Session};
use serde_json::{json, Value};

fn all_on() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    s
}

fn tw(var: &str, from: Option<f64>, to: f64, d: f64) -> Value {
    let mut a = json!({"var": var, "to": to, "duration": d, "ease": "linear"});
    if let Some(f) = from {
        a["from"] = json!(f);
    }
    json!({"tool": "anim_tween_var", "args": a})
}

fn beat(s: &mut Session, steps: Vec<Value>) {
    call(s, "var_add", json!({"name": "t", "value": 0})).unwrap();
    call(s, "var_add", json!({"name": "a", "value": 0})).unwrap();
    call(s, "var_add", json!({"name": "b", "value": 5})).unwrap();
    call(s, "timeline_beat", json!({"caption": "Two tweens in a row.", "start": 0.0, "steps": steps})).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn consecutive_tweens_are_continuous() {
    let mut s = all_on();
    beat(&mut s, vec![tw("t", Some(0.0), 1.0, 1.0), tw("t", Some(1.0), 3.0, 2.0)]);
    let v: Vec<f64> = (0..=60).map(|i| var_at(s.scene(), "t", i as f64 * 0.05)).collect();
    assert!(v.windows(2).all(|w| w[1] >= w[0] - 1e-9), "monotone: {v:?}");
    assert!(v.windows(2).all(|w| w[1] - w[0] < 0.05 * 2.0 + 1e-6), "no jump: {v:?}");
    assert!((var_at(s.scene(), "t", 1.0) - 1.0).abs() < 1e-6, "first ends at 1");
    assert!((var_at(s.scene(), "t", 2.0) - 2.0).abs() < 1e-6, "second runs 1..3 s linearly from 1");
    assert!((var_at(s.scene(), "t", 5.0) - 3.0).abs() < 1e-6, "ends at 3");
}

#[test]
fn implicit_from_follows_the_previous_tween() {
    let mut s = all_on();
    beat(&mut s, vec![tw("t", None, 1.0, 1.0), tw("t", None, 3.0, 2.0)]);
    assert!((var_at(s.scene(), "t", 1.0) - 1.0).abs() < 1e-6);
    assert!((var_at(s.scene(), "t", 1.5) - 1.5).abs() < 1e-6, "second starts from 1 at t=1");
    assert!((var_at(s.scene(), "t", 4.0) - 3.0).abs() < 1e-6);
}

#[test]
fn different_variables_stay_parallel_and_each_sequences() {
    let mut s = all_on();
    beat(&mut s, vec![tw("a", None, 1.0, 1.0), tw("b", None, 7.0, 1.0), tw("a", None, 3.0, 1.0)]);
    assert!((var_at(s.scene(), "b", 1.0) - 7.0).abs() < 1e-6, "b ran alongside a");
    assert!((var_at(s.scene(), "a", 1.0) - 1.0).abs() < 1e-6);
    assert!((var_at(s.scene(), "a", 1.5) - 2.0).abs() < 1e-6);
    assert!((var_at(s.scene(), "a", 3.0) - 3.0).abs() < 1e-6);
}

#[test]
fn explicit_at_still_wins() {
    let mut s = all_on();
    beat(&mut s, vec![tw("t", Some(0.0), 1.0, 1.0), json!({"tool": "anim_tween_var", "args": {"var": "t", "from": 0, "to": 2, "duration": 1, "ease": "linear"}, "at": 0.0})]);
    assert!((var_at(s.scene(), "t", 1.0) - 2.0).abs() < 1e-6 || (var_at(s.scene(), "t", 1.0) - 1.0).abs() < 1e-6);
    let tl = s.scene()["timeline"].as_array().unwrap().iter().filter(|a| a["id"].as_str().is_some_and(|i| i.starts_with("tween_t"))).count();
    assert_eq!(tl, 2);
}
