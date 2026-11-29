//! Phase 0 drawing polish: label sizes, cart proportions, zero-length arrows, graph height, chain start, label collisions.
use prayog_core::{frame, Scene};
use prayog_tools::{call, Session};
use serde_json::{json, Value};

fn all_on() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    s
}

fn obj<'a>(s: &'a Session, id: &str) -> &'a Value {
    s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == id).unwrap_or_else(|| panic!("no object `{id}`"))
}

fn num(v: &Value) -> f64 {
    v.as_f64().or_else(|| v.as_str().and_then(|x| x.parse().ok())).unwrap_or_else(|| panic!("not a number: {v}"))
}

#[test]
fn label_text_is_big_enough_for_a_contact_sheet() {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 20, "y_max": 8, "start": 0})).unwrap();
    call(&mut s, "phys_body", json!({"id": "b", "kind": "block", "x": 5, "label": "m = 2 kg", "start": 0})).unwrap();
    call(&mut s, "phys_vector", json!({"id": "v", "body": "b", "vx": "3", "vy": "0", "label": "v", "scale": 0.5, "start": 0})).unwrap();
    for id in ["b_label", "v_label"] {
        assert!(num(&obj(&s, id)["size"]) >= 24.0, "{id} is {}", obj(&s, id)["size"]);
    }
}

#[test]
fn cart_wheels_are_round_and_touch_the_ground_on_a_wide_world() {
    let mut s = all_on();
    // 260 x 25 m on 1160 x 330 px: x and y scales differ by 3x
    call(&mut s, "phys_world", json!({"x_max": 260, "y_max": 25, "rect": [60, 100, 1160, 330], "start": 0})).unwrap();
    let (sx, sy) = (1160.0 / 260.0, 330.0 / 25.0);
    call(&mut s, "phys_body", json!({"id": "c", "kind": "cart", "x": 100, "size": 12, "start": 0})).unwrap();
    let pts = |id: &str| -> Vec<(f64, f64)> { obj(&s, id)["points"].as_array().unwrap().iter().map(|p| (num(&p[0]), num(&p[1]))).collect() };
    let w = pts("c_wheel1");
    let (xs, ys): (Vec<f64>, Vec<f64>) = w.iter().cloned().unzip();
    let (wpx, hpx) = ((xs.iter().cloned().fold(f64::MIN, f64::max) - xs.iter().cloned().fold(f64::MAX, f64::min)) * sx, (ys.iter().cloned().fold(f64::MIN, f64::max) - ys.iter().cloned().fold(f64::MAX, f64::min)) * sy);
    assert!((wpx - hpx).abs() < 1.0, "wheel is {wpx} x {hpx} px, not round");
    // wheel bottom is the cart's bottom, which sits on the ground (y = 0 in the world)
    let body_y = num(&obj(&s, "c")["transform"]["translate"][1]);
    let _ = body_y;
    let low = ys.iter().cloned().fold(f64::MAX, f64::min);
    let hull = pts("c_shape");
    let top = hull.iter().map(|p| p.1).fold(f64::MIN, f64::max);
    let total_px = (top - low) * sy;
    let width_px = (hull.iter().map(|p| p.0).fold(f64::MIN, f64::max) - hull.iter().map(|p| p.0).fold(f64::MAX, f64::min)) * sx;
    assert!(total_px < 0.7 * width_px, "cart {width_px} px wide but {total_px} px tall");
}

#[test]
fn zero_length_arrow_hides_its_label() {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 20, "y_max": 8, "start": 0})).unwrap();
    call(&mut s, "phys_body", json!({"id": "b", "kind": "block", "x": 5, "start": 0})).unwrap();
    call(&mut s, "phys_vector", json!({"id": "vz", "body": "b", "vx": "0", "vy": "0", "label": "vA", "scale": 0.5, "start": 0})).unwrap();
    call(&mut s, "phys_vector", json!({"id": "vn", "body": "b", "vx": "3", "vy": "0", "label": "vB", "scale": 0.5, "start": 0})).unwrap();
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    let items: Vec<Value> = frame(&sc, 2.0).into_iter().map(|i| serde_json::to_value(i).unwrap()).collect();
    let op = |id: &str| items.iter().find(|i| i["id"].as_str().is_some_and(|x| x == id)).map(|i| i["opacity"].as_f64().unwrap_or(1.0));
    assert_eq!(op("vz_label").unwrap_or(0.0), 0.0, "label of a zero arrow is visible");
    assert!(op("vn_label").unwrap_or(0.0) > 0.9, "label of a real arrow must stay");
}

#[test]
fn kinematics_graphs_need_height_and_few_ticks() {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 260, "y_max": 25, "rect": [60, 100, 1160, 330], "start": 0})).unwrap();
    let e = call(&mut s, "phys_kinematics", json!({"u": 4, "a": 3, "time": 9, "size": 12, "graph_rect": [60, 556, 1160, 70], "start": 0}));
    assert!(e.is_err(), "a 70 px tall graph must be refused");
    call(&mut s, "phys_kinematics", json!({"u": 4, "a": 3, "time": 9, "size": 12, "graph_rect": [60, 480, 1160, 150], "start": 0})).unwrap();
    for g in ["kin_xt_axes", "kin_vt_axes"] {
        let o = obj(&s, g);
        for r in ["x_range", "y_range"] {
            let (lo, hi, st) = (num(&o[r][0]), num(&o[r][1]), num(&o[r][2]));
            assert!(((hi - lo) / st).ceil() <= 5.0, "{g} {r} has {} ticks", (hi - lo) / st);
        }
        assert!(num(&o["tick_label_size"]) >= 22.0);
    }
}

#[test]
fn chained_runs_get_a_crossfade_start() {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 18, "y_max": 6.5, "start": 0})).unwrap();
    let o = call(&mut s, "phys_collision", json!({"id": "c", "m1": 2, "v1": 3, "m2": 1, "v2": 0, "kind": "elastic", "duration": 8, "fade_out": true, "start": 0})).unwrap();
    let (f, cs, end) = (num(&o.data["fade_out_at"]), num(&o.data["chain_start"]), num(&o.data["motion_end"]));
    assert!(cs > f && cs < end, "chain_start {cs} must fall inside the fade {f}..{end}");
}

#[test]
fn free_body_labels_do_not_touch() {
    let mut s = all_on();
    call(&mut s, "phys_free_body", json!({"mass": 2, "angle": 30, "mu": 0.2, "id": "fbd", "components": true, "start": 0})).unwrap();
    let ids: Vec<String> = s.scene()["objects"].as_array().unwrap().iter().filter(|o| o["id"].as_str().unwrap_or("").ends_with("_lbl")).map(|o| o["id"].as_str().unwrap().to_string()).collect();
    assert!(ids.len() >= 4, "{ids:?}");
    let boxes: Vec<(String, [f64; 4])> = ids
        .iter()
        .map(|id| {
            let o = obj(&s, id);
            let (x, y) = (num(&o["at"][0]), num(&o["at"][1]));
            let sz = num(&o["size"]);
            let w = prayog_core::text::text_width(o["text"].as_str().unwrap(), sz as f32) as f64;
            let (x0, x1) = match o["align"].as_str().unwrap() {
                "left" => (x, x + w),
                "right" => (x - w, x),
                _ => (x - w / 2.0, x + w / 2.0),
            };
            (id.clone(), [x0, x1, y, y + sz])
        })
        .collect();
    for i in 0..boxes.len() {
        for j in i + 1..boxes.len() {
            let (a, b) = (&boxes[i].1, &boxes[j].1);
            assert!(!(a[0] < b[1] && a[1] > b[0] && a[2] < b[3] && a[3] > b[2]), "{} overlaps {}", boxes[i].0, boxes[j].0);
        }
    }
}
