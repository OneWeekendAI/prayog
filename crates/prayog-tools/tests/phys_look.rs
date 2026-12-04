//! Phase 0 look + overlay: projectile colour/label overlays, phys_free_fall, 2.5D body style, live readouts.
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
    frame(&sc, t).into_iter().map(|i| serde_json::to_value(i).unwrap()).collect()
}

fn obj<'a>(s: &'a Session, id: &str) -> &'a Value {
    s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == id).unwrap_or_else(|| panic!("no object `{id}`"))
}

fn valid(s: &Session) {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
}

// ------------------------------------------------------------------ 0d overlay

#[test]
fn three_coloured_projectile_runs_share_one_world() {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 30, "y_max": 12, "start": 0})).unwrap();
    let runs = [("p30", 30.0, "#ff6b6b"), ("p45", 45.0, "#4ecdc4"), ("p60", 60.0, "#ffe66d")];
    for (id, ang, col) in runs {
        let o = call(&mut s, "phys_projectile", json!({"id": id, "speed": 15, "angle": ang, "color": col, "label": format!("{ang} deg"), "start": 0, "markers": false})).unwrap();
        assert!(o.data["range"].as_f64().unwrap() > 1.0, "{id}: per-run data");
        assert_eq!(o.data["id"], id);
    }
    let cols: Vec<String> = runs.iter().map(|r| obj(&s, &format!("{}_path", r.0))["color"].as_str().unwrap().to_string()).collect();
    assert_eq!(cols, ["#ff6b6b", "#4ecdc4", "#ffe66d"], "trail colours");
    // ball shape and the label carry the run colour too
    for (id, _, col) in runs {
        assert_eq!(obj(&s, &format!("{id}_shape"))["color"], col, "{id} ball colour");
        assert_eq!(obj(&s, &format!("{id}_label"))["color"], col, "{id} run label colour");
    }
    // one world, and all three runs are on screen at the end
    assert_eq!(s.scene()["objects"].as_array().unwrap().iter().filter(|o| o["id"] == "world").count(), 1);
    let its = items(&s, 30.0);
    for (id, _, _) in runs {
        assert!(its.iter().any(|i| i["id"].as_str().unwrap_or("").starts_with(id) && i["opacity"].as_f64().unwrap_or(0.0) > 0.01), "{id} missing from the final frame");
    }
    valid(&s);
}

#[test]
fn projectile_markers_take_the_run_colour() {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 30, "y_max": 12, "start": 0})).unwrap();
    call(&mut s, "phys_projectile", json!({"id": "a", "speed": 15, "angle": 45, "color": "#ff6b6b", "start": 0})).unwrap();
    for id in ["a_peak", "a_range", "a_peak_lbl", "a_range_lbl"] {
        assert_eq!(obj(&s, id)["color"], "#ff6b6b", "{id}");
    }
    assert!(call(&mut s, "phys_projectile", json!({"id": "b", "speed": 15, "angle": 45, "color": "nonsense"})).is_err());
}

// ------------------------------------------------------------------ 0e free fall

#[test]
fn free_fall_matches_the_closed_form() {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 6, "y_max": 22, "start": 0})).unwrap();
    let o = call(&mut s, "phys_free_fall", json!({"id": "ff", "height": 20, "g": 9.81, "start": 0, "velocity": true})).unwrap();
    let g = 9.81f64;
    let t = (2.0 * 20.0 / g).sqrt();
    assert!((o.data["fall_time"].as_f64().unwrap() - t).abs() < 1e-4, "{:?}", o.data);
    assert!((o.data["impact_speed"].as_f64().unwrap() - (2.0 * g * 20.0).sqrt()).abs() < 1e-4);
    // ghost dots every 0.5 s sit at y = h - g t^2 / 2
    let y05 = 20.0 - 0.5 * g * 0.25;
    let dot = obj(&s, "ff_mark1");
    let y: f64 = dot["y"].as_str().map(|v| v.parse().unwrap()).or(dot["y"].as_f64()).unwrap();
    assert!((y - y05).abs() < 1e-3, "ghost at 0.5 s: {y} vs {y05}");
    let lab = obj(&s, "ff_mark1_lbl")["text"].as_str().unwrap().to_string();
    assert!(lab.contains("0.5 s"), "{lab}");
    assert_eq!(o.data["time"], "ff_t");
    // thrown up: v0 = 10 from 5 m
    let o2 = call(&mut s, "phys_free_fall", json!({"id": "up", "height": 5, "v0": 10, "g": 9.81, "start": 0, "x": 3})).unwrap();
    let t2 = (10.0 + (100.0f64 + 2.0 * g * 5.0).sqrt()) / g;
    assert!((o2.data["fall_time"].as_f64().unwrap() - t2).abs() < 1e-4);
    assert!((o2.data["impact_speed"].as_f64().unwrap() - (100.0f64 + 2.0 * g * 5.0).sqrt()).abs() < 1e-4);
    valid(&s);
}

#[test]
fn free_fall_options() {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 6, "y_max": 22, "start": 0})).unwrap();
    let o = call(&mut s, "phys_free_fall", json!({"id": "ff", "height": 20, "duration": 4, "fade_out": true, "color": "#ff6b6b", "mark_every": 1, "size": 0.6, "start": 0})).unwrap();
    let (end, st) = (o.data["end"].as_f64().unwrap(), o.data["fall_starts"].as_f64().unwrap());
    assert!((end - st - 4.0).abs() < 1e-2);
    assert!(o.data["fade_out_at"].as_f64().is_some());
    assert_eq!(obj(&s, "ff_shape")["color"], "#ff6b6b");
    assert!(call(&mut s, "phys_free_fall", json!({"id": "bad", "height": -1})).is_err());
}

// ------------------------------------------------------------------ 0g style

#[test]
fn bodies_carry_a_25d_style_by_default_and_it_can_be_overridden() {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 20, "y_max": 8, "start": 0})).unwrap();
    for (id, kind) in [("b1", "ball"), ("b2", "block"), ("b3", "cart")] {
        call(&mut s, "phys_body", json!({"id": id, "kind": kind, "x": 2, "start": 0})).unwrap();
        assert!(obj(&s, id)["style"]["preset"].is_string(), "{kind}: group style {:?}", obj(&s, id)["style"]);
    }
    // the ball is shaded with a radial gradient
    assert_eq!(obj(&s, "b1")["style"]["gradient"]["kind"], "radial");
    // the cart reads as a cart: two wheels, dark, below the body
    let w1 = obj(&s, "b3_wheel1");
    assert_ne!(w1["color"], obj(&s, "b3_shape")["color"], "wheels are not the body colour");
    // the fx reaches the drawn items
    let its = items(&s, 1.0);
    assert!(its.iter().any(|i| i["id"] == "b1_shape" && !i["fx"].is_null()), "ball has fx");
    assert!(its.iter().any(|i| i["id"] == "b2_shape" && !i["fx"].is_null()), "block has fx");
    // overrides
    call(&mut s, "phys_body", json!({"id": "b4", "x": 4, "style": "none", "start": 0})).unwrap();
    assert!(obj(&s, "b4").get("style").is_none());
    call(&mut s, "phys_body", json!({"id": "b5", "kind": "block", "x": 6, "style": "glass", "start": 0})).unwrap();
    assert_eq!(obj(&s, "b5")["style"]["preset"], "glass");
    assert!(call(&mut s, "phys_body", json!({"id": "b6", "style": "wobbly"})).is_err());
    valid(&s);
}

#[test]
fn spring_block_and_tool_bodies_are_styled() {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 20, "y_max": 4, "rect": [100, 100, 1080, 216], "start": 0})).unwrap();
    call(&mut s, "phys_shm", json!({"id": "sp", "mass": 1, "k": 4, "amplitude": 1, "start": 0})).unwrap();
    assert!(obj(&s, "sp_box_front")["style"]["gradient"].is_object(), "the block is a lit solid (front, top and side faces)");
    valid(&s);
}

// ------------------------------------------------------------------ 0g readout

fn texts(s: &Session, t: f64) -> Vec<(String, String)> {
    items(s, t).into_iter().filter(|i| i["text"].is_string()).map(|i| (i["id"].as_str().unwrap_or("").to_string(), i["text"].as_str().unwrap().to_string())).collect()
}

fn check_readout(s: &Session, id: &str, tracker: &str, t_a: f64, t_b: f64) {
    let o = obj(s, id);
    assert_eq!(o["type"], "text");
    assert!(o["text"].as_str().unwrap().contains(tracker) || o["text"].as_str().unwrap().contains('{'), "{o}");
    assert!(o["text"].as_str().unwrap().contains(tracker), "template must reference the tracker `{tracker}`: {o}");
    let (a, b) = (texts(s, t_a), texts(s, t_b));
    let ta = a.iter().find(|x| x.0 == id).unwrap_or_else(|| panic!("`{id}` not drawn at {t_a}: {a:?}"));
    let tb = b.iter().find(|x| x.0 == id).unwrap_or_else(|| panic!("`{id}` not drawn at {t_b}"));
    assert_ne!(ta.1, tb.1, "readout `{id}` did not change between {t_a} s and {t_b} s");
    assert!(!ta.1.contains('{'), "unresolved template: {}", ta.1);
}

#[test]
fn readout_changes_with_time_on_all_four_tools() {
    // projectile
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 30, "y_max": 12, "start": 0})).unwrap();
    call(&mut s, "phys_projectile", json!({"id": "proj", "speed": 15, "angle": 45, "start": 0, "readout": true})).unwrap();
    check_readout(&s, "proj_readout", "proj_t", 1.2, 2.2);
    valid(&s);
    // custom template with named placeholders
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 30, "y_max": 12, "start": 0})).unwrap();
    call(&mut s, "phys_projectile", json!({"id": "proj", "speed": 15, "angle": 45, "start": 0, "readout": "v = {v:.1f} m/s"})).unwrap();
    check_readout(&s, "proj_readout", "proj_t", 1.2, 2.2);
    let a = texts(&s, 1.2).into_iter().find(|x| x.0 == "proj_readout").unwrap().1;
    assert!(a.starts_with("v = ") && a.ends_with(" m/s"), "{a}");
    // kinematics
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 20, "y_max": 4, "rect": [100, 100, 1080, 216], "start": 0})).unwrap();
    call(&mut s, "phys_kinematics", json!({"id": "kin", "u": 1, "a": 1, "time": 3, "start": 0, "readout": true})).unwrap();
    check_readout(&s, "kin_readout", "kin_t", 1.5, 2.5);
    valid(&s);
    // shm
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 20, "y_max": 4, "rect": [100, 100, 1080, 216], "start": 0})).unwrap();
    call(&mut s, "phys_shm", json!({"id": "spring", "mass": 1, "k": 4, "amplitude": 1, "start": 0, "readout": true})).unwrap();
    check_readout(&s, "spring_readout", "spring_t", 1.5, 2.1);
    valid(&s);
    // free fall
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 6, "y_max": 22, "start": 0})).unwrap();
    call(&mut s, "phys_free_fall", json!({"id": "ff", "height": 20, "start": 0, "readout": true})).unwrap();
    check_readout(&s, "ff_readout", "ff_t", 1.2, 2.0);
    valid(&s);
}

#[test]
fn readout_is_off_by_default_and_rejects_unknown_placeholders() {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 30, "y_max": 12, "start": 0})).unwrap();
    call(&mut s, "phys_projectile", json!({"id": "proj", "speed": 15, "angle": 45, "start": 0})).unwrap();
    assert!(!s.scene()["objects"].as_array().unwrap().iter().any(|o| o["id"] == "proj_readout"));
    assert!(call(&mut s, "phys_projectile", json!({"id": "p2", "speed": 15, "angle": 45, "readout": "z = {zzz:.1f}"})).is_err());
    assert!(call(&mut s, "phys_projectile", json!({"id": "p3", "speed": 15, "angle": 45, "readout": false})).is_ok());
}

// ------------------------------------------------------------------ 0g icons

fn has(s: &Session, id: &str) -> bool {
    s.scene()["objects"].as_array().unwrap().iter().any(|o| o["id"] == id)
}

fn shm_world() -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 20, "y_max": 4, "rect": [100, 100, 1080, 216], "start": 0})).unwrap();
    s
}

#[test]
fn spring_end_body_has_a_hook_and_the_others_do_not() {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 20, "y_max": 8, "start": 0})).unwrap();
    call(&mut s, "phys_body", json!({"id": "se", "kind": "spring_end", "x": 4, "start": 0})).unwrap();
    call(&mut s, "phys_body", json!({"id": "bl", "kind": "block", "x": 8, "start": 0})).unwrap();
    assert_eq!(obj(&s, "se_hook")["type"], "polyline");
    assert!(obj(&s, "se")["children"].as_array().unwrap().iter().any(|c| c == "se_hook"));
    assert!(obj(&s, "se")["style"]["preset"].is_string(), "styled like the other bodies");
    assert!(!has(&s, "bl_hook"));
    assert!(call(&mut s, "phys_body", json!({"id": "x", "kind": "spoon"})).is_err());
    valid(&s);
}

#[test]
fn shm_body_icon() {
    let mut a = shm_world();
    call(&mut a, "phys_shm", json!({"id": "a", "mass": 1, "k": 4, "amplitude": 1, "start": 0})).unwrap();
    assert!(!has(&a, "a_hook"), "default unchanged");
    assert_eq!(obj(&a, "a")["label"], "block a");
    let mut b = shm_world();
    call(&mut b, "phys_shm", json!({"id": "a", "body": "spring_end", "mass": 1, "k": 4, "amplitude": 1, "start": 0})).unwrap();
    assert_eq!(obj(&b, "a_hook")["type"], "polyline");
    assert_eq!(obj(&b, "a")["label"], "spring_end a");
    assert_ne!(obj(&a, "a_spring")["points"], obj(&b, "a_spring")["points"], "spring ends at the hook tip");
    valid(&b);
    let mut c = shm_world();
    call(&mut c, "phys_shm", json!({"id": "a", "body": "cart", "mass": 1, "k": 4, "amplitude": 1, "start": 0})).unwrap();
    assert!(has(&c, "a_wheel1"));
    assert!(call(&mut c, "phys_shm", json!({"id": "b", "body": "spoon", "mass": 1, "k": 4, "amplitude": 1})).is_err());
    valid(&c);
}

#[test]
fn projectile_free_fall_and_kinematics_body_icon() {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 30, "y_max": 12, "start": 0})).unwrap();
    call(&mut s, "phys_projectile", json!({"id": "p", "speed": 15, "angle": 45, "start": 0})).unwrap();
    assert_eq!(obj(&s, "p")["label"], "ball p");
    call(&mut s, "phys_projectile", json!({"id": "q", "speed": 15, "angle": 45, "body": "cart", "start": 0})).unwrap();
    assert!(has(&s, "q_wheel2"));
    assert!(call(&mut s, "phys_projectile", json!({"id": "r", "speed": 15, "angle": 45, "body": "spring_end"})).is_err());
    call(&mut s, "phys_free_fall", json!({"id": "ff", "height": 10, "body": "block", "start": 0})).unwrap();
    assert_eq!(obj(&s, "ff")["label"], "block ff");
    valid(&s);
    let mut s = shm_world();
    call(&mut s, "phys_kinematics", json!({"id": "k1", "u": 1, "a": 1, "time": 3, "start": 0})).unwrap();
    assert_eq!(obj(&s, "k1")["label"], "cart k1");
    call(&mut s, "phys_kinematics", json!({"id": "k2", "u": 1, "a": 1, "time": 3, "body": "ball", "start": 0})).unwrap();
    assert_eq!(obj(&s, "k2")["label"], "ball k2");
    assert_eq!(obj(&s, "k2")["style"]["gradient"]["kind"], "radial");
    valid(&s);
}
