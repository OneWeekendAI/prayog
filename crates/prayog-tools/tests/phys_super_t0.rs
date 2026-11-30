//! Superposition: the sum curve and the key are on screen at t = 0, and the key labels keep a gap.
use prayog_core::{frame, Scene};
use prayog_tools::{call, Session};
use serde_json::{json, Value};

fn build() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", json!({"id": "w", "x_max": 12, "y_min": -3, "y_max": 3, "start": 0})).unwrap();
    call(&mut s, "phys_wave", json!({"id": "bt", "world": "w", "mode": "superposition", "amplitude": 1, "wavelength": 4, "frequency": 0.75, "wavelength2": 2.4, "frequency2": 1.25, "start": 0})).unwrap();
    s
}

#[test]
fn sum_and_key_visible_at_t0() {
    let s = build();
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    let items: Vec<Value> = frame(&sc, 0.0).into_iter().map(|i| serde_json::to_value(i).unwrap()).collect();
    for id in ["bt_sum", "bt_key1", "bt_key2", "bt_key3"] {
        assert!(items.iter().any(|i| i["id"].as_str() == Some(id) && i["opacity"].as_f64().unwrap_or(0.0) > 0.01), "{id} invisible at t=0");
    }
}

#[test]
fn key_labels_keep_a_gap() {
    let s = build();
    let x = |id: &str| -> f64 {
        let o = s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == id).unwrap().clone();
        o["at"][0].as_str().unwrap().parse().unwrap()
    };
    // x spacing (m) between the right edges of the "second wave" and "first wave" labels, default 8 m-per-... world: spacing must exceed 2.15 m
    assert!(x("bt_key2") - x("bt_key1") > 2.15, "key labels too close: {}", x("bt_key2") - x("bt_key1"));
}

#[test]
fn orbit_picture_visible_at_t0() {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", json!({"id": "w", "x_max": 12, "y_max": 4.4, "start": 0})).unwrap();
    call(&mut s, "phys_orbit", json!({"id": "o", "world": "w", "a": 2, "e": 0.6, "sun": [5.7, 2.2], "hide_axes": true, "start": 0})).unwrap();
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    let items: Vec<Value> = frame(&sc, 0.0).into_iter().map(|i| serde_json::to_value(i).unwrap()).collect();
    for id in ["o_path", "o_peri", "o_info"] {
        assert!(items.iter().any(|i| i["id"].as_str() == Some(id) && i["opacity"].as_f64().unwrap_or(0.0) > 0.01), "{id} invisible at t=0");
    }
}
