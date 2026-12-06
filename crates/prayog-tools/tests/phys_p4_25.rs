//! 2.5D default and `style: "flat"` opt-out of phys_quantum, phys_spacetime, phys_sky, phys_rays and phys_lens.
use prayog_core::Scene;
use prayog_tools::{call, Session};
use serde_json::{json, Value};

fn session(world: Value, style: &str) -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    let mut w = world;
    w["style"] = json!(style);
    w["start"] = json!(0);
    call(&mut s, "phys_world", w).unwrap();
    s
}

fn has(s: &Session, id: &str) -> bool {
    s.scene()["objects"].as_array().unwrap().iter().any(|o| o["id"] == id)
}

fn obj<'a>(s: &'a Session, id: &str) -> &'a Value {
    s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == id).unwrap_or_else(|| panic!("no object `{id}`"))
}

/// Lint issues of the scene as "code ids" strings (pre-existing tool warnings included).
fn lint(s: &mut Session) -> Vec<String> {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
    let lint = call(s, "lint_scene", json!({})).unwrap();
    let iss = lint.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
    iss.iter().map(|i| format!("{} {}", i["code"], i["ids"])).collect()
}

/// Run `tool` with `args` three ways: 2.5D world, per-tool flat on a 2.5D world, flat world. `only25` ids must be present in the
/// first and absent in the other two; `checks` run on the 2.5D session and the result.
fn both(world: Value, tool: &str, args: Value, only25: &[&str], styled: &[&str]) -> (Session, Value) {
    let mut s = session(world.clone(), "2.5d");
    let o = call(&mut s, tool, args.clone()).unwrap();
    for id in only25 {
        assert!(has(&s, id), "{id} missing in 2.5D");
    }
    for id in styled {
        assert!(obj(&s, id)["style"].is_object(), "{id} has no style in 2.5D");
    }
    let l25 = lint(&mut s);
    let mut f = session(world.clone(), "2.5d");
    let mut a = args.clone();
    a["style"] = json!("flat");
    let of = call(&mut f, tool, a).unwrap();
    let mut w = session(world, "flat");
    call(&mut w, tool, args).unwrap();
    // the 2.5D look adds no lint issue the flat picture does not have
    let lf = lint(&mut f);
    for i in &l25 {
        assert!(lf.contains(i), "new lint issue in 2.5D: {i}");
    }
    for g in [&f, &w] {
        for id in only25 {
            assert!(!has(g, id), "{id} present in flat");
        }
        for id in styled {
            assert!(obj(g, id).get("style").is_none(), "{id} styled in flat");
        }
    }
    assert_eq!(o.data["end"], of.data["end"], "timing unchanged");
    (s, o.data)
}

#[test]
fn quantum_is_25d_by_default_and_flat_on_request() {
    let world = json!({"x_max": 16, "y_max": 9, "ground": false});
    let (_, d) = both(world.clone(), "phys_quantum", json!({"id": "q", "mode": "box", "start": 0}), &["plate_q"], &["q_wall_l", "q_d1"]);
    assert!((d["e1_ev"].as_f64().unwrap() - 0.376).abs() < 1e-3, "E1 = h^2 / 8 m L^2 unchanged");
    let (_, b) = both(world.clone(), "phys_quantum", json!({"id": "q", "mode": "barrier", "start": 0}), &["plate_q"], &["q_wr", "q_pot"]);
    assert!((b["transmission"].as_f64().unwrap() - 0.14).abs() < 0.005, "tunnelling T unchanged");
    both(world.clone(), "phys_quantum", json!({"id": "q", "mode": "packet", "start": 0}), &["plate_q"], &["q_now"]);
    both(world, "phys_quantum", json!({"id": "q", "mode": "hydrogen", "start": 0}), &["plate_q"], &["q_dot"]);
}

#[test]
fn spacetime_is_25d_by_default_and_flat_on_request() {
    let world = json!({"x_max": 16, "y_max": 9, "ground": false});
    let (_, d) = both(world.clone(), "phys_spacetime", json!({"id": "st", "mode": "dilation", "beta": 0.6, "start": 0}), &["plate_st"], &["st_dot"]);
    assert!((d["gamma"].as_f64().unwrap() - 1.25).abs() < 1e-9, "gamma unchanged");
    both(world, "phys_spacetime", json!({"id": "st", "mode": "frame", "beta": 0.6, "start": 0}), &["plate_st"], &[]);
}

#[test]
fn sky_is_25d_by_default_and_flat_on_request() {
    let world = json!({"x_max": 16, "y_max": 9, "ground": false});
    for mode in ["day_night", "seasons", "phases"] {
        let (s, _) = both(world.clone(), "phys_sky", json!({"id": "sky", "mode": mode, "start": 0}), &["plate_sky"], &[]);
        let any_style = s.scene()["objects"].as_array().unwrap().iter().any(|o| o["id"].as_str().is_some_and(|i| i.starts_with("sky_")) && o["style"].is_object());
        assert!(any_style, "{mode}: nothing styled in 2.5D");
    }
}

#[test]
fn rays_is_25d_by_default_and_flat_on_request() {
    let world = json!({"x_min": -8, "x_max": 8, "y_min": -4.5, "y_max": 4.5, "ground": false});
    let (_, d) = both(world.clone(), "phys_rays", json!({"id": "rays", "mode": "refraction", "n1": 1, "n2": 1.5, "angle": 40, "start": 0}), &["plate_rays"], &["rays_inc"]);
    assert!((d["r"].as_f64().unwrap() - (40f64.to_radians().sin() / 1.5).asin().to_degrees()).abs() < 1e-6, "Snell unchanged");
    both(world.clone(), "phys_rays", json!({"id": "rays", "mode": "shadow", "start": 0}), &["plate_rays"], &["rays_source"]);
    both(world, "phys_rays", json!({"id": "rays", "mode": "mirror", "angle": 35, "start": 0}), &["plate_rays"], &["rays_object"]);
}

#[test]
fn lens_is_25d_by_default_and_flat_on_request() {
    let world = json!({"x_min": -40, "x_max": 40, "y_min": -22.5, "y_max": 22.5, "ground": false});
    let (_, d) = both(world.clone(), "phys_lens", json!({"id": "lens", "kind": "lens", "f": 10, "u": -30, "start": 0}), &["plate_lens"], &["lens_elem"]);
    assert!((d["v"].as_f64().unwrap() - 15.0).abs() < 1e-9, "1/v - 1/u = 1/f unchanged");
    both(world, "phys_lens", json!({"id": "lens", "kind": "mirror", "f": 10, "u": -30, "start": 0}), &["plate_lens"], &["lens_elem"]);
}
