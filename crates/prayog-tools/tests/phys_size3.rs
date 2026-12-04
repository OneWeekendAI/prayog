//! Phase 3 tools: the main picture fills at least half of the world rect (width or height) with a large `size`.
use prayog_core::{frame, Scene};
use prayog_tools::{call, Session};
use serde_json::{json, Value};

fn session() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    s
}

/// Share (width, height) of the world rect covered by the union, over time, of the drawn items whose id passes `pick`.
fn share(s: &Session, world: &str, pick: &dyn Fn(&str) -> bool) -> (f64, f64) {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
    let w = s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == world).unwrap().clone();
    let r: Vec<f64> = w["rect"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    let end = s.scene()["timeline"].as_array().unwrap().iter().filter_map(|a| Some(a["start"].as_f64()? + a["duration"].as_f64().unwrap_or(0.0))).fold(0.0, f64::max);
    let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for k in 0..=40 {
        for i in frame(&sc, end * k as f64 / 40.0) {
            let v = serde_json::to_value(&i).unwrap();
            if !pick(v["id"].as_str().unwrap_or("")) || v["opacity"].as_f64().unwrap_or(1.0) < 0.05 {
                continue;
            }
            let Some(pts) = v["points"].as_array() else { continue };
            for p in pts {
                let (x, y) = (p[0].as_f64().unwrap(), p[1].as_f64().unwrap());
                x0 = x0.min(x);
                x1 = x1.max(x);
                y0 = y0.min(y);
                y1 = y1.max(y);
            }
        }
    }
    assert!(x1 > x0 || y1 > y0, "the main picture was never drawn");
    ((x1 - x0) / r[2], (y1 - y0) / r[3])
}

fn run(world: Value, tool: &str, args: Value, pick: &dyn Fn(&str) -> bool) -> (f64, f64) {
    let mut s = session();
    call(&mut s, "phys_world", world).unwrap();
    call(&mut s, tool, args).unwrap_or_else(|e| panic!("{tool}: {e:?}"));
    share(&s, "world", pick)
}
fn w16() -> Value {
    json!({"x_min": -8, "x_max": 8, "y_min": -4.5, "y_max": 4.5, "start": 0})
}

const BIG: f64 = 2.5;

fn covers((w, h): (f64, f64)) -> bool {
    w >= 0.5 || h >= 0.5
}

#[test]
fn rotation_rolling_incline_fills_the_world_with_a_large_size() {
    let sh = run(w16(), "phys_rotation", json!({"id": "x", "mode": "rolling", "size": BIG, "start": 0}), &|id| id == "x_incline");
    assert!(covers(sh), "incline covers only {sh:?}");
}

#[test]
fn rotation_torque_rod_fills_the_world_with_a_large_size() {
    let sh = run(w16(), "phys_rotation", json!({"id": "x", "mode": "torque", "size": BIG, "start": 0}), &|id| id == "x_rod");
    assert!(covers(sh), "rod covers only {sh:?}");
}

#[test]
fn rotation_banked_road_and_track_fill_the_world_with_a_large_size() {
    let sh = run(w16(), "phys_rotation", json!({"id": "x", "mode": "banked", "size": BIG, "start": 0}), &|id| id == "x_road" || id == "x_track");
    assert!(covers(sh), "road and track cover only {sh:?}");
    // the road alone, without the top view, must grow with size too
    let big = run(w16(), "phys_rotation", json!({"id": "x", "mode": "banked", "topview": false, "size": BIG, "start": 0}), &|id| id == "x_road");
    let small = run(w16(), "phys_rotation", json!({"id": "x", "mode": "banked", "topview": false, "size": 0.5, "start": 0}), &|id| id == "x_road");
    assert!(covers(big) && big.0 > 1.5 * small.0, "road {big:?} vs {small:?}");
}

#[test]
fn rotation_size_is_validated() {
    let mut s = session();
    call(&mut s, "phys_world", w16()).unwrap();
    assert!(call(&mut s, "phys_rotation", json!({"size": 3, "start": 0})).is_err());
    assert!(call(&mut s, "phys_rotation", json!({"size": 0.1, "start": 0})).is_err());
}

#[test]
fn induction_loop_picture_fills_the_world_and_grows_with_size() {
    let pick = |id: &str| id == "x_region" || id == "x_loop";
    let big = run(w16(), "phys_induction", json!({"id": "x", "size": BIG, "start": 0}), &pick);
    let small = run(w16(), "phys_induction", json!({"id": "x", "size": 0.4, "start": 0}), &pick);
    assert!(covers(big), "loop picture covers only {big:?}");
    assert!(big.0 > 1.3 * small.0, "size must enlarge the picture: {big:?} vs {small:?}");
    // the graphs stay clear: the picture ends left of the graph column (64% of the world width)
    let mut s = session();
    call(&mut s, "phys_world", w16()).unwrap();
    call(&mut s, "phys_induction", json!({"id": "x", "size": BIG, "start": 0})).unwrap();
    let ax = s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == "x_g1_axes").unwrap().clone();
    let gx = ax["rect"][0].as_f64().unwrap();
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    let end = 8.0;
    for k in 0..=20 {
        for i in frame(&sc, end * k as f64 / 20.0) {
            let v = serde_json::to_value(&i).unwrap();
            if pick(v["id"].as_str().unwrap_or("")) {
                for p in v["points"].as_array().unwrap() {
                    assert!(p[0].as_f64().unwrap() < gx, "{} runs into the graphs", v["id"]);
                }
            }
        }
    }
}

#[test]
fn induction_magnet_picture_fills_the_world_with_a_large_size() {
    let sh = run(w16(), "phys_induction", json!({"id": "x", "motion": "magnet", "size": BIG, "start": 0}), &|id| id == "x_loop" || id.starts_with("x_mag_") && id.len() == 7);
    assert!(covers(sh), "magnet picture covers only {sh:?}");
}

#[test]
fn gas_cylinder_and_pv_diagram_fill_the_world_with_a_large_size() {
    let box_ids = ["x_top", "x_bottom", "x_wall", "x_piston"];
    let big = run(w16(), "phys_gas", json!({"id": "x", "process": "isothermal", "size": BIG, "start": 0}), &|id| box_ids.contains(&id));
    let small = run(w16(), "phys_gas", json!({"id": "x", "process": "isothermal", "size": 0.5, "start": 0}), &|id| box_ids.contains(&id));
    assert!(covers(big), "cylinder covers only {big:?}");
    assert!(big.0 > 1.3 * small.0, "size must enlarge the cylinder: {big:?} vs {small:?}");
    let mut s = session();
    call(&mut s, "phys_world", w16()).unwrap();
    call(&mut s, "phys_gas", json!({"id": "x", "process": "isothermal", "size": BIG, "start": 0})).unwrap();
    let o = s.scene()["objects"].as_array().unwrap().clone();
    let pv = o.iter().find(|o| o["id"] == "x_pv_axes").unwrap()["rect"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect::<Vec<_>>();
    let wr = o.iter().find(|o| o["id"] == "world").unwrap()["rect"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect::<Vec<_>>();
    assert!(pv[3] / wr[3] >= 0.5, "PV diagram covers {:.0}% of the world height", 100.0 * pv[3] / wr[3]);
    assert!(pv[0] >= wr[0] + 0.58 * wr[2], "the PV diagram must stay clear of the cylinder");
}

#[test]
fn lens_picture_span_the_world_width() {
    let w = json!({"x_min": -50, "x_max": 50, "y_min": -30, "y_max": 30, "start": 0});
    {
        let kind = "lens";
        let sh = run(w.clone(), "phys_lens", json!({"id": "x", "kind": kind, "f": 10, "u": -30, "size": 0.95, "start": 0}), &|id| id.starts_with("x_ray") || id == "x_object" || id == "x_image" || id == "x_elem");
        assert!(sh.0 >= 0.6, "{kind}: the picture spans only {:.0}% of the world width", 100.0 * sh.0);
    }
}
