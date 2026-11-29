//! Phase 0 polish: visible cart wheels, `y_axis:false`, collision readout and bars column, free-body `size`.
use prayog_core::{frame, Scene};
use prayog_tools::{call, Session};
use serde_json::{json, Value};

fn all_on() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    s
}

fn items(s: &Session, t: f64) -> Vec<Value> {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    frame(&sc, t).iter().map(|i| serde_json::to_value(i).unwrap()).collect()
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| v.as_str().unwrap().parse().unwrap())
}

#[test]
fn cart_wheels_are_drawn_on_the_ground() {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 10, "y_max": 4, "start": 0})).unwrap();
    call(&mut s, "phys_body", json!({"id": "k", "kind": "cart", "size": 2, "x": 4, "start": 0})).unwrap();
    let its = items(&s, 2.0);
    let wheels: Vec<&Value> = its.iter().filter(|i| i["id"].as_str().is_some_and(|d| d.starts_with("k_wheel")) && i["opacity"].as_f64().unwrap_or(1.0) > 0.5).collect();
    assert!(!wheels.is_empty(), "no wheel is drawn (points below the world's y_min are culled)");
    // the lowest wheel point touches the ground line (y = 0 m)
    let ground = its.iter().find(|i| i["id"] == "world_ground").unwrap();
    let gy = num(&ground["points"][0][1]);
    let low = wheels.iter().flat_map(|w| w["points"].as_array().unwrap().iter().map(|p| p[1].as_f64().unwrap())).fold(f64::MIN, f64::max);
    assert!((low - gy).abs() < 3.0, "wheel bottom {low} vs ground {gy}");
}

#[test]
fn world_can_hide_the_y_axis() {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"id": "w", "x_max": 10, "y_axis": false})).unwrap();
    let objs = s.scene()["objects"].as_array().unwrap().clone();
    assert_eq!(objs.iter().find(|o| o["id"] == "w").unwrap()["show_y_axis"], json!(false));
    assert!(!objs.iter().any(|o| o["id"] == "w_ylab"), "the y label stays");
    let mut s2 = all_on();
    call(&mut s2, "phys_world", json!({"id": "w", "x_max": 10})).unwrap();
    assert!(s2.scene()["objects"].as_array().unwrap().iter().any(|o| o["id"] == "w_ylab"));
}

#[test]
fn collision_readout_and_bars_column() {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 14, "y_max": 5, "rect": [40, 150, 700, 250], "start": 0})).unwrap();
    let out = call(&mut s, "phys_collision", json!({"id": "c", "m1": 2, "v1": 3, "m2": 1, "kind": "inelastic", "readout": true, "start": 0})).unwrap();
    assert!(out.created.iter().any(|c| c == "c_readout"), "no live readout");
    let objs = s.scene()["objects"].as_array().unwrap().clone();
    let ro = objs.iter().find(|o| o["id"] == "c_readout").unwrap();
    assert!(ro["text"].as_str().unwrap().contains("c_t"), "readout is not live: {ro}");
    // the bar panels start clear of the world's right end (rect x + w = 740)
    let bars = objs.iter().find(|o| o["id"] == "c_p").unwrap();
    assert!(num(&bars["rect"][0]) >= 740.0 + 100.0, "bars overlap the world's end label: {}", bars["rect"]);
}

#[test]
fn free_body_size_scales_the_block() {
    let side = |size: Option<f64>| -> f64 {
        let mut s = all_on();
        let mut a = json!({"id": "f", "mass": 5, "mu": 0.3, "applied": 40, "slide": 3});
        if let Some(z) = size {
            a["size"] = json!(z);
        }
        call(&mut s, "phys_free_body", a).unwrap();
        let b = s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == "f_block").unwrap().clone();
        let xs: Vec<f64> = b["points"].as_array().unwrap().iter().map(|p| num(&json!(p[0].as_str().unwrap().split('+').next().unwrap()))).collect();
        xs.iter().cloned().fold(f64::MIN, f64::max) - xs.iter().cloned().fold(f64::MAX, f64::min)
    };
    let (d, big) = (side(None), side(Some(128.0)));
    assert!((d - 64.0).abs() < 0.5, "default block {d}");
    assert!((big - 128.0).abs() < 0.5, "size 128 gives {big}");
    let mut s = all_on();
    assert!(call(&mut s, "phys_free_body", json!({"mass": 1, "size": 5})).is_err(), "size 5 px must be refused");
}

#[test]
fn free_body_instant_shows_everything_from_the_first_frame() {
    let vis = |instant: bool| -> usize {
        let mut s = all_on();
        let mut a = json!({"id": "f", "mass": 5, "mu": 0.3, "applied": 40, "start": 0, "duration": 6});
        if instant {
            a["instant"] = json!(true);
        }
        call(&mut s, "phys_free_body", a).unwrap();
        items(&s, 0.3).iter().filter(|i| i["id"].as_str().is_some_and(|d| d.starts_with("f_")) && i["opacity"].as_f64().unwrap_or(1.0) > 0.5).count()
    };
    assert!(vis(true) >= 8, "instant diagram has {} visible parts at 0.3 s", vis(true));
    assert!(vis(false) < vis(true), "staged diagram should still be building up at 0.3 s");
}
