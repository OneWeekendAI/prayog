//! Phase 5 additive tool tweaks: axis-free world, maxwell size, spacetime size clamp, rays hold.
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

fn has(s: &Session, id: &str) -> bool {
    s.scene()["objects"].as_array().unwrap().iter().any(|o| o["id"] == id)
}

fn rect(s: &Session, id: &str) -> Vec<f64> {
    obj(s, id)["rect"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect()
}

#[test]
fn world_axes_false_hides_axes_and_labels_but_default_is_unchanged() {
    let mut s = all_on();
    // the default 2.5D world moves its x tick labels to the floor's front edge; the flat world keeps the axis' own
    call(&mut s, "phys_world", json!({"start": 0, "style": "flat"})).unwrap();
    assert!(obj(&s, "world").get("show_x_axis").is_none());
    assert!(has(&s, "world_xlab"));
    let mut f = all_on();
    call(&mut f, "phys_world", json!({"start": 0, "axes": false})).unwrap();
    assert_eq!(obj(&f, "world")["show_x_axis"], json!(false));
    assert_eq!(obj(&f, "world")["show_y_axis"], json!(false));
    assert!(!has(&f, "world_xlab") && !has(&f, "world_ylab"));
    // lint stays on for this world but does not demand axis units
    let out = call(&mut f, "lint_scene", json!({})).unwrap();
    assert!(!format!("{:?}", out).contains("missing_units"), "{:?}", out);
}

#[test]
fn axis_free_world_still_lints_unitless_values() {
    let mut f = all_on();
    call(&mut f, "phys_world", json!({"start": 0, "axes": false})).unwrap();
    call(&mut f, "phys_body", json!({"id": "b", "kind": "block", "x": 5, "label": "mass 2", "start": 0})).unwrap();
    let out = call(&mut f, "lint_scene", json!({})).unwrap();
    assert!(format!("{:?}", out).contains("missing_units"), "{:?}", out);
}

#[test]
fn maxwell_size_scales_the_picture() {
    let mut a = all_on();
    call(&mut a, "phys_world", json!({"x_max": 20, "y_max": 12, "start": 0})).unwrap();
    call(&mut a, "phys_maxwell", json!({"n": 10, "start": 0})).unwrap();
    let mut b = all_on();
    call(&mut b, "phys_world", json!({"x_max": 20, "y_max": 12, "start": 0})).unwrap();
    call(&mut b, "phys_maxwell", json!({"n": 10, "start": 0, "size": 1.3})).unwrap();
    assert!(rect(&b, "mb_axes")[3] > rect(&a, "mb_axes")[3] + 1.0, "{:?} vs {:?}", rect(&b, "mb_axes"), rect(&a, "mb_axes"));
}

#[test]
fn spacetime_accepts_size_above_2_5() {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_min": -20, "x_max": 20, "y_min": -12, "y_max": 12, "start": 0})).unwrap();
    call(&mut s, "phys_spacetime", json!({"beta": 0.6, "size": 3.5, "start": 0})).unwrap();
    let mut t = all_on();
    call(&mut t, "phys_world", json!({"x_min": -20, "x_max": 20, "y_min": -12, "y_max": 12, "start": 0})).unwrap();
    assert!(call(&mut t, "phys_spacetime", json!({"beta": 0.6, "size": 4.5, "start": 0})).is_err());
}

#[test]
fn rays_hold_extends_the_end_time() {
    let run = |hold: Option<f64>| {
        let mut s = all_on();
        call(&mut s, "phys_world", json!({"start": 0})).unwrap();
        let mut args = json!({"mode": "shadow", "start": 1, "fade_out": true});
        if let Some(h) = hold {
            args["hold"] = json!(h);
        }
        let out = call(&mut s, "phys_rays", args).unwrap();
        (out.data["end"].as_f64().unwrap(), out.data["fade_out_at"].as_f64().unwrap())
    };
    let (e0, f0) = run(None);
    let (e1, f1) = run(Some(2.0));
    assert!((e1 - e0 - 2.0).abs() < 1e-9 && (f1 - f0 - 2.0).abs() < 1e-9, "{e0} {e1} {f0} {f1}");
}
