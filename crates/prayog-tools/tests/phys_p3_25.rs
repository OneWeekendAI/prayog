//! 2.5D default and `style: "flat"` opt-out of phys_bfield, phys_induction, phys_field, phys_maxwell, phys_gas, phys_fluid and phys_particles.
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
fn bfield_is_25d_by_default_and_flat_on_request() {
    let world = json!({"x_max": 16, "y_max": 9, "ground": false});
    let (_, d) = both(world, "phys_bfield", json!({"id": "bf", "periods": 2, "start": 0}), &["bf_plate"], &["bf_p", "bf_trail"]);
    assert!((d["r_m"].as_f64().unwrap() - 1.67262192e-27 * 1e6 / (1.602176634e-19 * 0.1)).abs() < 1e-6, "radius unchanged");
}

#[test]
fn induction_is_25d_by_default_and_flat_on_request() {
    let world = json!({"x_max": 16, "y_max": 9, "ground": false});
    let (_, d) = both(world.clone(), "phys_induction", json!({"id": "ind", "mode": "loop", "start": 0}), &["plate_ind", "ind_g1_phi_glow"], &["ind_loop", "ind_g1_phi_dot"]);
    assert!(d["emf_peak_v"].as_f64().unwrap() > 0.0, "emf unchanged");
    both(world.clone(), "phys_induction", json!({"id": "ind", "mode": "rc", "start": 0}), &["plate_ind"], &["ind_res"]);
    both(world, "phys_induction", json!({"id": "ind", "mode": "lc", "start": 0}), &["plate_ind"], &["ind_coil"]);
}

#[test]
fn field_is_25d_by_default_and_flat_on_request() {
    let world = json!({"x_min": -5, "x_max": 5, "y_min": -5, "y_max": 5, "ground": false});
    let (_, d) = both(world.clone(), "phys_field", json!({"id": "fld", "charges": [{"x": -2, "y": 0, "q": 2}, {"x": 2, "y": 0, "q": -2}], "lines": true, "lines_per_charge": 4, "grid": 6, "probe": [0, 2], "start": 0}), &["fld_plate"], &["fld_c0", "fld_ln0_0", "fld_probe"]);
    assert_eq!(d["lines_per_source"], json!([4, 4]), "lines unchanged");
    both(world, "phys_field", json!({"id": "fld", "wires": [{"x": -2, "y": 0, "i": 5}], "magnets": [{"x": 2, "y": 0}], "lines": true, "lines_per_charge": 3, "start": 0}), &["fld_plate"], &["fld_m0n", "fld_w0"]);
}

#[test]
fn maxwell_is_25d_by_default_and_flat_on_request() {
    let world = json!({"x_max": 16, "y_max": 9, "ground": false});
    let (_, d) = both(world, "phys_maxwell", json!({"id": "mb", "start": 0}), &["plate_mb", "mb_curve_glow", "mb_curve_shadow"], &["mb_box", "mb_p0"]);
    assert!(d["v_rms"].as_f64().unwrap() > d["v_p"].as_f64().unwrap(), "v_rms > v_p unchanged");
}

#[test]
fn gas_is_25d_by_default_and_flat_on_request() {
    let world = json!({"x_max": 16, "y_max": 9, "ground": false});
    both(world.clone(), "phys_gas", json!({"id": "gas", "process": "isothermal", "v1": 10, "v2": 20, "n": 2, "t": 300, "start": 0}), &["gas_plate"], &["gas_piston", "gas_p0", "gas_pv_dot", "gas_pv_seg0"]);
    both(world, "phys_gas", json!({"id": "gas", "process": "cycle", "cycle": "carnot", "start": 0}), &["gas_plate"], &["gas_piston"]);
}

#[test]
fn fluid_is_25d_by_default_and_flat_on_request() {
    let world = json!({"x_max": 16, "y_max": 9, "ground": false});
    let (s, d) = both(world.clone(), "phys_fluid", json!({"id": "fl", "mode": "pressure", "start": 0}), &["fl_plate"], &["fl_water", "fl_tank", "fl_mark0"]);
    assert!(obj(&s, "fl_water")["style"]["gradient"].is_object(), "depth gradient");
    assert!((d["gauge_kpa"][0].as_f64().unwrap() - 1000.0 * 9.8 * 0.5 / 1000.0).abs() < 1e-9, "P = rho g h unchanged");
    let (_, b) = both(world, "phys_fluid", json!({"id": "fl", "mode": "buoyancy", "start": 0}), &["fl_plate"], &["fl_block0_shape"]);
    assert!((b["submerged_fraction"].as_f64().unwrap() - 0.6).abs() < 1e-9, "Archimedes unchanged");
}

#[test]
fn particles_is_25d_by_default_and_flat_on_request() {
    let world = json!({"x_max": 16, "y_max": 9, "ground": false});
    both(world, "phys_particles", json!({"id": "part", "state": "gas", "start": 0}), &["part_plate"], &["part_box", "part_p0"]);
}
