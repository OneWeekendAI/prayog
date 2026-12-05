//! 2.5D default and `style: "flat"` opt-out of phys_wave, phys_wavefield, phys_fourier and phys_doppler.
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

fn clean(s: &mut Session) {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
    let lint = call(s, "lint_scene", json!({})).unwrap();
    let iss = lint.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
    assert!(iss.is_empty(), "{iss:#?}");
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
    clean(&mut s);
    let mut f = session(world.clone(), "2.5d");
    let mut a = args.clone();
    a["style"] = json!("flat");
    let of = call(&mut f, tool, a).unwrap();
    let mut w = session(world, "flat");
    call(&mut w, tool, args).unwrap();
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
fn wave_is_25d_by_default_and_flat_on_request() {
    let world = json!({"x_max": 16, "y_min": -4, "y_max": 4, "ground": false});
    let (_, d) = both(world.clone(), "phys_wave", json!({"mode": "travelling", "amplitude": 1, "wavelength": 4, "frequency": 0.5, "start": 0}), &["wave_plate", "wave_w1_glow", "wave_w1_shadow"], &["wave_particle"]);
    assert!((d["speed"].as_f64().unwrap() - 2.0).abs() < 1e-9, "v = f lambda unchanged");
    both(world.clone(), "phys_wave", json!({"mode": "standing", "amplitude": 1, "wavelength": 8, "frequency": 0.5, "start": 0}), &["wave_plate", "wave_w1_glow"], &["wave_n1", "wave_a1"]);
    both(world, "phys_wave", json!({"mode": "superposition", "amplitude": 1, "wavelength": 4, "frequency": 0.5, "start": 0}), &["wave_plate", "wave_sum_glow", "wave_sum_shadow"], &[]);
}

#[test]
fn wavefield_is_25d_by_default_and_flat_on_request() {
    let world = json!({"x_max": 16, "y_max": 9, "ground": false});
    let (s, d) = both(world, "phys_wavefield", json!({"mode": "slits", "n_slits": 2, "slit_width": 0.6, "slit_separation": 2.4, "wavelength": 0.9, "start": 0}), &[], &["wf_base", "wf_bar0"]);
    assert!(obj(&s, "wf_base")["style"]["extrude"].is_object(), "slab");
    assert!((d["fringe_spacing"].as_f64().unwrap() - d["wavelength"].as_f64().unwrap() * d["screen_distance"].as_f64().unwrap() / 2.4).abs() < 1e-3, "fringe spacing unchanged");
    both(json!({"x_max": 16, "y_max": 9, "ground": false}), "phys_wavefield", json!({"mode": "sources", "sources": [{"x": 6, "y": 4}, {"x": 10, "y": 4}], "start": 0}), &["wf_s0_halo"], &["wf_s0"]);
}

#[test]
fn fourier_is_25d_by_default_and_flat_on_request() {
    let world = json!({"x_max": 16, "y_max": 9, "ground": false});
    let (_, d) = both(world, "phys_fourier", json!({"wave": "square", "n": 9, "start": 0}), &["fs_plate", "fs_sum_glow", "fs_sum_shadow", "fs_h1_glow"], &[]);
    assert_eq!(d["n"], 9, "numerics unchanged");
}

#[test]
fn doppler_is_25d_by_default_and_flat_on_request() {
    let world = json!({"x_min": 0, "x_max": 300, "y_min": -60, "y_max": 60, "ground": false, "axes": false, "scale_bar": false});
    let (_, d) = both(world, "phys_doppler", json!({"f0": 2, "c": 100, "vs": 40, "start": 0}), &["dop_plate"], &["dop_source", "dop_obs_front"]);
    assert!((d["f_front"].as_f64().unwrap() - 2.0 * 100.0 / 60.0).abs() < 1e-4, "doppler shift unchanged");
}
