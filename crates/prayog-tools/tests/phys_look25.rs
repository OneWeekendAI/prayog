//! Default 2.5D look of phys_world and phys_projectile; `style: "flat"` is the plain look without style data.
use prayog_tools::{call, Session};
use serde_json::{json, Value};

fn all_on() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    s
}

fn scene(world_style: Option<&str>, proj_style: Option<&str>) -> Session {
    let mut s = all_on();
    let mut w = json!({"x_max": 42, "y_max": 12, "start": 0});
    if let Some(st) = world_style {
        w["style"] = json!(st);
    }
    call(&mut s, "phys_world", w).unwrap();
    let mut p = json!({"speed": 20, "angle": 45, "start": 0});
    if let Some(st) = proj_style {
        p["style"] = json!(st);
    }
    call(&mut s, "phys_projectile", p).unwrap();
    s
}

fn objects(s: &Session) -> Vec<Value> {
    s.scene()["objects"].as_array().unwrap().clone()
}

fn obj(s: &Session, id: &str) -> Option<Value> {
    objects(s).into_iter().find(|o| o["id"] == id)
}

#[test]
fn default_has_style_data_on_ball_and_ground() {
    let s = scene(None, None);
    assert!(obj(&s, "proj").unwrap()["style"]["gradient"]["kind"] == "radial", "shaded ball");
    let gf = obj(&s, "world_ground_front").expect("ground slab");
    assert!(gf["style"]["gradient"].is_object() && gf["style"]["shadow"].is_object() && gf["style"]["highlight"].is_object());
    assert!(obj(&s, "proj_shadow").is_some(), "ground contact shadow");
    assert!(obj(&s, "proj_glow").is_some(), "glowing trail");
}

#[test]
fn flat_has_no_style_data() {
    let s = scene(Some("flat"), None);
    for o in objects(&s) {
        if o["id"] != "proj" {
            assert!(o.get("style").is_none(), "{}: flat world must not carry style", o["id"]);
        }
    }
    assert!(obj(&s, "world_ground_front").is_none() && obj(&s, "proj_shadow").is_none() && obj(&s, "proj_glow").is_none());
    let s = scene(None, Some("flat"));
    // flat is the previous output: the old default `raised` body preset, no extra objects
    assert_eq!(obj(&s, "proj").unwrap()["style"], json!({"preset": "raised", "gradient": {"kind": "radial", "stops": ["lighter:0.55", "darker:0.25"]}}));
    assert!(obj(&s, "proj_shadow").is_none());
}

#[test]
fn flat_equals_old_ir_and_tool_overrides_world() {
    // the old IR: the same scene with none of the 2.5D objects
    let flat = scene(Some("flat"), None);
    let ids: Vec<String> = objects(&flat).iter().map(|o| o["id"].as_str().unwrap().to_string()).collect();
    let old = ["world", "world_ground", "world_scale", "world_scale_lbl", "world_xlab", "world_ylab", "proj_shape", "proj", "proj_path", "proj_peak", "proj_peak_lbl", "proj_range", "proj_range_lbl"];
    assert_eq!(ids, old);
    let g = obj(&flat, "world_ground").unwrap();
    assert_eq!(g["color"], "#a1887f");
    assert_eq!(g["width"], 5.0);
    // per-tool override inherits the world's flat choice, and `2.5d` overrides it back on
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"style": "flat", "start": 0})).unwrap();
    call(&mut s, "phys_projectile", json!({"speed": 10, "angle": 45, "style": "2.5d", "start": 0})).unwrap();
    assert!(obj(&s, "proj").unwrap().get("style").is_some());
    assert!(call(&mut s, "phys_projectile", json!({"id": "q", "speed": 10, "angle": 45, "style": "wobbly"})).is_err());
}

fn spring_scene(style: Option<&str>) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 12, "y_max": 3, "start": 0})).unwrap();
    let mut a = json!({"mass": 1, "k": 4, "amplitude": 1.5, "start": 0, "graph": false});
    if let Some(st) = style {
        a["style"] = json!(st);
    }
    call(&mut s, "phys_shm", a).unwrap();
    s
}

#[test]
fn spring_default_is_shaded_with_wall_depth_and_shadow() {
    let s = spring_scene(None);
    assert!(obj(&s, "spring").unwrap()["style"]["gradient"].is_object(), "shaded block");
    assert!(obj(&s, "spring_shadow").is_some(), "contact shadow");
    assert!(obj(&s, "spring_wall").unwrap()["style"]["gradient"].is_object(), "wall with depth");
    assert!(obj(&s, "spring_wall_h0").is_some(), "wall hatching");
    assert!(obj(&s, "spring_spring").unwrap()["style"]["shadow"].is_object());
    assert!(obj(&s, "spring_spring_hi").is_some() && obj(&s, "spring_spring_core").is_some(), "coil highlight");
}

#[test]
fn spring_flat_is_the_old_ir() {
    let s = spring_scene(Some("flat"));
    let ids: Vec<String> = objects(&s).iter().map(|o| o["id"].as_str().unwrap().to_string()).collect();
    for extra in ["spring_shadow", "spring_wall_h0", "spring_spring_hi", "spring_spring_core"] {
        assert!(!ids.contains(&extra.to_string()), "{extra} in flat");
    }
    assert_eq!(obj(&s, "spring_wall").unwrap()["type"], "segment");
    assert_eq!(obj(&s, "spring_wall").unwrap()["width"], 6.0);
    assert!(obj(&s, "spring_spring").unwrap().get("style").is_none());
    assert_eq!(obj(&s, "spring_spring").unwrap()["width"], 3);
    // the block keeps the old default `raised` preset
    assert_eq!(obj(&s, "spring").unwrap()["style"], json!({"preset": "raised"}));
    // a flat world is inherited
    let mut w = all_on();
    call(&mut w, "phys_world", json!({"x_max": 12, "y_max": 3, "style": "flat", "start": 0})).unwrap();
    call(&mut w, "phys_shm", json!({"mass": 1, "k": 4, "amplitude": 1.5, "start": 0, "graph": false})).unwrap();
    assert!(obj(&w, "spring_shadow").is_none());
}

fn circuit_scene(style: Option<&str>) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 14, "y_max": 8, "start": 0})).unwrap();
    let mut a = json!({"layout": "series", "resistors": [4, 5], "bulb": true, "rated_power": 8, "start": 0});
    if let Some(st) = style {
        a["style"] = json!(st);
    }
    call(&mut s, "phys_circuit", a).unwrap();
    s
}

#[test]
fn circuit_default_is_styled() {
    let s = circuit_scene(None);
    assert!(obj(&s, "circ_board").unwrap()["style"]["extrude"].is_object(), "board with depth");
    assert!(obj(&s, "circ_batt_body").unwrap()["style"]["gradient"].is_object(), "shaded battery");
    assert!(obj(&s, "circ_r1_body").is_some(), "resistor block");
    assert_eq!(obj(&s, "circ_bulb").unwrap()["style"]["gradient"]["kind"], "radial");
    assert!(obj(&s, "circ_glow").unwrap()["style"]["shadow"]["blur"].as_f64().unwrap() > 10.0, "glow halo");
    assert!(obj(&s, "circ_wire0").unwrap()["style"]["shadow"].is_object() && obj(&s, "circ_wire0_hi").is_some(), "copper wires");
    assert!(obj(&s, "circ_dot0_0").unwrap()["style"]["gradient"].is_object(), "highlighted charge dots");
}

#[test]
fn circuit_flat_is_the_old_ir() {
    let s = circuit_scene(Some("flat"));
    for o in objects(&s) {
        let id = o["id"].as_str().unwrap();
        // the (default 2.5D) world's own ground slab is not the circuit's
        if !id.starts_with("circ_") {
            continue;
        }
        assert!(o.get("style").is_none(), "{id}: flat must not carry style");
        assert!(!["_board", "_body", "_cap", "_hi"].iter().any(|x| id.ends_with(x)), "{id} is 2.5D only");
    }
    assert_eq!(obj(&s, "circ_wire0").unwrap()["color"], "#c9ced6");
    assert_eq!(obj(&s, "circ_r1").unwrap()["color"], "#ff8a65");
    assert_eq!(obj(&s, "circ_batt_plus").unwrap()["color"], "#ffd166");
    // a flat world is inherited
    let mut w = all_on();
    call(&mut w, "phys_world", json!({"x_max": 14, "y_max": 8, "style": "flat", "start": 0})).unwrap();
    call(&mut w, "phys_circuit", json!({"start": 0})).unwrap();
    assert!(obj(&w, "circ_board").is_none());
    assert!(call(&mut w, "phys_circuit", json!({"id": "q", "style": "wobbly"})).is_err());
}
