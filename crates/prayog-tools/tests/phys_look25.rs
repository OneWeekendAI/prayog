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
        assert!(o.get("style").is_none(), "{}: flat world must not carry style", o["id"]);
    }
    assert!(obj(&s, "world_ground_front").is_none() && obj(&s, "proj_shadow").is_none() && obj(&s, "proj_glow").is_none());
    let s = scene(None, Some("flat"));
    assert!(obj(&s, "proj").unwrap().get("style").is_none());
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
