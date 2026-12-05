//! 2.5D default and `style: "flat"` opt-out of phys_collision, phys_circular and phys_orbit.
use prayog_core::Scene;
use prayog_tools::{call, Session};
use serde_json::{json, Value};

fn session(style: &str) -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", json!({"x_max": 20, "y_max": 8, "style": style, "start": 0})).unwrap();
    s
}

fn has(s: &Session, id: &str) -> bool {
    s.scene()["objects"].as_array().unwrap().iter().any(|o| o["id"] == id)
}

fn obj<'a>(s: &'a Session, id: &str) -> &'a Value {
    s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == id).unwrap_or_else(|| panic!("no object `{id}`"))
}

fn clean(s: &mut Session) {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
    let lint = call(s, "lint_scene", json!({})).unwrap();
    let iss = lint.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
    assert!(iss.is_empty(), "{iss:#?}");
}

#[test]
fn collision_is_25d_by_default_and_flat_on_request() {
    let mut s = session("2.5d");
    let args = json!({"m1": 2, "v1": 3, "m2": 1, "v2": 0, "start": 0});
    let o = call(&mut s, "phys_collision", args.clone()).unwrap();
    assert!(has(&s, "coll_a_shadow") && has(&s, "coll_b_shadow"), "contact shadows");
    assert!(obj(&s, "coll_a")["style"]["gradient"].is_object(), "lit cart");
    assert!((o.data["v2_after"].as_f64().unwrap() - 4.0).abs() < 1e-9, "numerics unchanged");
    clean(&mut s);
    // flat: per-tool override on a 2.5D world
    let mut f = session("2.5d");
    let mut a = args.clone();
    a["style"] = json!("flat");
    call(&mut f, "phys_collision", a).unwrap();
    assert!(!has(&f, "coll_a_shadow") && !has(&f, "coll_b_shadow"));
    assert!(obj(&f, "coll_a")["style"].get("gradient").is_none());
    // flat inherited from a flat world
    let mut f = session("flat");
    call(&mut f, "phys_collision", args).unwrap();
    assert!(!has(&f, "coll_a_shadow"));
}

#[test]
fn circular_is_25d_by_default_and_flat_on_request() {
    let mut s = session("2.5d");
    let o = call(&mut s, "phys_circular", json!({"radius": 2, "period": 2, "centre": [10, 4], "start": 0})).unwrap();
    for id in ["circ_track_glow", "circ_floor_ring", "circ_shadow", "circ_lit", "circ_spec"] {
        assert!(has(&s, id), "{id}");
    }
    assert!((o.data["speed"].as_f64().unwrap() - 2.0 * std::f64::consts::PI * 2.0 / 2.0).abs() < 1e-5);
    clean(&mut s);
    let mut f = session("2.5d");
    call(&mut f, "phys_circular", json!({"radius": 2, "period": 2, "centre": [10, 4], "start": 0, "style": "flat"})).unwrap();
    for id in ["circ_track_glow", "circ_floor_ring", "circ_shadow", "circ_lit"] {
        assert!(!has(&f, id), "{id}");
    }
}

#[test]
fn orbit_is_25d_by_default_and_flat_on_request() {
    let mut s = session("2.5d");
    let args = json!({"a": 3, "e": 0.5, "orbits": 1, "wedges": 2, "start": 0});
    let o = call(&mut s, "phys_orbit", args.clone()).unwrap();
    for id in ["orbit_plane", "orbit_sun_glow", "orbit_path_glow", "orbit_trail_glow", "orbit_lit", "orbit_spec"] {
        assert!(has(&s, id), "{id}");
    }
    assert!(obj(&s, "orbit_sun")["style"]["gradient"].is_object());
    assert!((o.data["period"].as_f64().unwrap() - 3f64.powf(1.5)).abs() < 1e-2, "numerics unchanged");
    clean(&mut s);
    let mut f = session("2.5d");
    let mut a = args;
    a["style"] = json!("flat");
    call(&mut f, "phys_orbit", a).unwrap();
    for id in ["orbit_plane", "orbit_sun_glow", "orbit_path_glow", "orbit_trail_glow", "orbit_lit"] {
        assert!(!has(&f, id), "{id}");
    }
    assert!(obj(&f, "orbit_sun").get("style").is_none());
}

fn world(s: &mut Session, style: &str) {
    call(s, "phys_world", json!({"x_min": 0, "x_max": 16, "y_min": 0, "y_max": 9, "style": style, "start": 0})).unwrap();
}

#[test]
fn free_body_is_25d_by_default_and_flat_on_request() {
    let mut s = session("2.5d");
    let args = json!({"mass": 2, "angle": 30, "mu": 0.2, "id": "fbd", "start": 0});
    let o = call(&mut s, "phys_free_body", args.clone()).unwrap();
    for id in ["fbd_block_shadow", "fbd_block_back", "fbd_w_glow", "fbd_n_glow"] {
        assert!(has(&s, id), "{id}");
    }
    assert!(obj(&s, "fbd_block")["style"]["gradient"].is_object(), "lit block");
    assert!(obj(&s, "fbd_plane")["style"]["gradient"].is_object(), "lit surface");
    assert!((o.data["weight"].as_f64().unwrap() - 2.0 * 9.81).abs() < 1e-9, "numerics unchanged");
    clean(&mut s);
    let mut f = session("2.5d");
    let mut a = args.clone();
    a["style"] = json!("flat");
    call(&mut f, "phys_free_body", a).unwrap();
    assert!(!has(&f, "fbd_block_shadow") && !has(&f, "fbd_block_back") && !has(&f, "fbd_w_glow"));
    assert!(obj(&f, "fbd_block").get("style").is_none() && obj(&f, "fbd_plane").get("style").is_none());
    let mut f = session("flat");
    call(&mut f, "phys_free_body", args).unwrap();
    assert!(!has(&f, "fbd_block_shadow"));
}

#[test]
fn energy_bars_are_25d_by_default_and_flat_on_request() {
    let mut s = session("2.5d");
    let args = json!({"id": "eb", "ke": "10", "pe": "5", "e_max": 20, "start": 0});
    let o = call(&mut s, "phys_energy_bars", args.clone()).unwrap();
    for id in ["eb_ke_shadow", "eb_ke_side", "eb_ke_cap", "eb_tot_side"] {
        assert!(has(&s, id), "{id}");
    }
    assert!(obj(&s, "eb_ke")["style"]["gradient"].is_object());
    assert!((o.data["total0"].as_f64().unwrap() - 15.0).abs() < 1e-9);
    clean(&mut s);
    let mut f = session("2.5d");
    let mut a = args.clone();
    a["style"] = json!("flat");
    call(&mut f, "phys_energy_bars", a).unwrap();
    assert!(!has(&f, "eb_ke_shadow") && !has(&f, "eb_ke_side") && !has(&f, "eb_ke_cap"));
    assert!(obj(&f, "eb_ke").get("style").is_none());
    let mut f = session("flat");
    call(&mut f, "phys_energy_bars", args).unwrap();
    assert!(!has(&f, "eb_ke_side"));
}

#[test]
fn lever_is_25d_by_default_and_flat_on_request() {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    world(&mut s, "2.5d");
    let args = json!({"id": "lev", "left": {"force": 20, "arm": 0.5}, "right": {"force": 10, "arm": 1.0}, "start": 0});
    let o = call(&mut s, "phys_lever", args.clone()).unwrap();
    for id in ["lev_beam_top", "lev_beam_end", "lev_pivot_shadow", "lev_pivot_side", "lev_load_block", "lev_effort_block"] {
        assert!(has(&s, id), "{id}");
    }
    assert_eq!(obj(&s, "lev_beam")["type"], "polygon", "extruded plank");
    assert!(obj(&s, "lev_beam")["style"]["gradient"].is_object());
    assert_eq!(o.data["balanced"], json!(true), "numerics unchanged");
    clean(&mut s);
    let mut f = Session::default();
    f.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut f, "scene_new", json!({})).unwrap();
    world(&mut f, "2.5d");
    let mut a = args.clone();
    a["style"] = json!("flat");
    call(&mut f, "phys_lever", a).unwrap();
    assert!(!has(&f, "lev_beam_top") && !has(&f, "lev_pivot_shadow") && !has(&f, "lev_load_block"));
    assert_eq!(obj(&f, "lev_beam")["type"], "segment");
    assert!(obj(&f, "lev_pivot").get("style").is_none());
    let mut f = Session::default();
    f.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut f, "scene_new", json!({})).unwrap();
    world(&mut f, "flat");
    call(&mut f, "phys_lever", args).unwrap();
    assert!(!has(&f, "lev_beam_top"));
}
