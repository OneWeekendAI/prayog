//! `phys_fluid`: hydrostatic pressure P = rho g h, Archimedes (floaters settle at rho_obj/rho_fluid, sinkers
//! feel F_b = rho g V), the drawn block really settles at the submerged fraction, lint clean.
use prayog_core::{frame, Scene};
use prayog_tools::physics::fluid::{buoyancy, pressure_pa};
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn session() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", json!({"x_min": 0, "x_max": 16, "y_min": 0, "y_max": 9, "start": 0})).unwrap();
    s
}
fn run(s: &mut Session, args: Value) -> Outcome {
    call(s, "phys_fluid", args).unwrap_or_else(|e| panic!("phys_fluid failed: {e}"))
}
fn num(o: &Outcome, k: &str) -> f64 {
    o.data[k].as_f64().unwrap_or_else(|| panic!("no number `{k}` in {}", o.data))
}
fn close(a: f64, b: f64, tol: f64, what: &str) {
    assert!((a - b).abs() <= tol * b.abs().max(1.0), "{what}: {a} vs {b}");
}
fn issues(s: &mut Session) -> Vec<Value> {
    let o = call(s, "lint_scene", json!({})).unwrap();
    o.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default()
}
fn items(s: &Session, t: f64) -> Vec<Value> {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
    frame(&sc, t).into_iter().map(|i| serde_json::to_value(i).unwrap()).collect()
}
/// Screen y (down) of the item with this id, mean of its points or its centre.
fn ys(its: &[Value], id: &str) -> Vec<f64> {
    let it = its.iter().find(|i| i["id"] == id).unwrap_or_else(|| panic!("no item {id}"));
    it["points"].as_array().map(|p| p.iter().map(|q| q[1].as_f64().unwrap()).collect()).unwrap_or_default()
}

#[test]
fn pressure_is_rho_g_h() {
    let mut s = session();
    let o = run(&mut s, json!({"depths": [0.5, 1.0, 2.0, 3.7], "level": 4.0, "density": 1000}));
    let want = [4.9, 9.8, 19.6, 36.26];
    let got: Vec<f64> = o.data["pressures_kpa"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() < 1e-9, "{g} vs {w}");
    }
    // another fluid: mercury at 0.76 m is one atmosphere
    let mut s = session();
    let o = run(&mut s, json!({"depths": [0.76], "level": 1.0, "density": 13600, "atmosphere": true}));
    close(o.data["gauge_kpa"][0].as_f64().unwrap(), 13600.0 * 9.8 * 0.76 / 1000.0, 1e-9, "gauge");
    close(o.data["pressures_kpa"][0].as_f64().unwrap(), 13600.0 * 9.8 * 0.76 / 1000.0 + 101.325, 1e-9, "absolute");
    assert!((pressure_pa(1000.0, 9.8, 2.0) - 19600.0).abs() < 1e-9);
    assert!(s.scene().to_string().contains("P = P0 + rho g h"), "label");
    assert!(issues(&mut s).is_empty(), "{:?}", issues(&mut s));
}

#[test]
fn pressure_label_and_growing_arrows() {
    let mut s = session();
    let o = run(&mut s, json!({"start": 0}));
    assert!(s.scene().to_string().contains("P = rho g h = 19.6 kPa"));
    let late = items(&s, o.data["motion_end"].as_f64().unwrap() + 0.1);
    let len = |id: &str| -> f64 {
        let it = late.iter().find(|i| i["id"] == id).unwrap_or_else(|| panic!("no {id}"));
        let (a, b) = (&it["points"][0], &it["points"][1]);
        ((b[0].as_f64().unwrap() - a[0].as_f64().unwrap()).powi(2) + (b[1].as_f64().unwrap() - a[1].as_f64().unwrap()).powi(2)).sqrt()
    };
    let ls: Vec<f64> = (0..4).map(|j| len(&format!("fl_arrow{j}"))).collect();
    assert!(ls.windows(2).all(|w| w[1] > w[0]), "{ls:?}");
    // equal depth steps give equal length steps (the arrowhead shortens a shaft by the same amount, except on the shortest arrow)
    let steps: Vec<f64> = ls[1..].windows(2).map(|w| w[1] - w[0]).collect();
    assert!(steps.iter().all(|d| (d - steps[0]).abs() < 1e-3), "{steps:?}");
    assert!(issues(&mut s).is_empty(), "{:?}", issues(&mut s));
}

#[test]
fn floaters_submerge_by_density_ratio() {
    let mut s = session();
    let o = run(&mut s, json!({"mode": "buoyancy", "blocks": [{"density": 600, "volume": 0.002}]}));
    close(num(&o, "submerged_fraction"), 0.6, 1e-9, "wood 600 in water");
    assert_eq!(o.data["floats"], json!(true));
    // equilibrium: buoyant force equals the weight
    close(num(&o, "buoyant_force_n"), 600.0 * 0.002 * 9.8, 1e-9, "F_b");
    close(num(&o, "buoyant_force_n"), num(&o, "weight_n"), 1e-9, "F_b = W");
    let b = buoyancy(1000.0, 250.0, 0.01, 9.8);
    assert!(b.floats);
    close(b.fraction, 0.25, 1e-12, "ice-like 250");
    close(b.buoyant_n, b.weight_n, 1e-12, "balance");
    assert!(issues(&mut s).is_empty(), "{:?}", issues(&mut s));
}

#[test]
fn sinkers_feel_full_buoyancy() {
    let mut s = session();
    let o = run(&mut s, json!({"mode": "buoyancy", "blocks": [{"density": 2700, "volume": 0.003}]}));
    assert_eq!(o.data["floats"], json!(false));
    close(num(&o, "submerged_fraction"), 1.0, 1e-12, "fully submerged");
    close(num(&o, "buoyant_force_n"), 1000.0 * 9.8 * 0.003, 1e-9, "F_b = rho g V");
    assert!(num(&o, "weight_n") > num(&o, "buoyant_force_n"));
    // the drawn block ends on the tank floor
    let end = o.data["motion_end"].as_f64().unwrap();
    let its = items(&s, end + 0.1);
    let tank = ys(&its, "fl_tank");
    let floor = tank.iter().cloned().fold(f64::MIN, f64::max);
    let blk = its.iter().find(|i| i["id"] == "fl_block0_shape").expect("block");
    let by = blk["points"].as_array().unwrap().iter().map(|p| p[1].as_f64().unwrap()).fold(f64::MIN, f64::max);
    assert!((by - floor).abs() < 1.5, "block bottom {by} vs floor {floor}");
}

#[test]
fn drawn_floater_settles_at_the_fraction() {
    let mut s = session();
    let o = run(&mut s, json!({"mode": "buoyancy", "blocks": [{"density": 600, "volume": 0.002}], "start": 0}));
    let end = o.data["motion_end"].as_f64().unwrap();
    let its = items(&s, end + 0.1);
    let water = ys(&its, "fl_water");
    let surface = water.iter().cloned().fold(f64::MAX, f64::min);
    let blk = its.iter().find(|i| i["id"] == "fl_block0_shape").expect("block");
    let p = blk["points"].as_array().unwrap();
    let (top, bot) = (p.iter().map(|q| q[1].as_f64().unwrap()).fold(f64::MAX, f64::min), p.iter().map(|q| q[1].as_f64().unwrap()).fold(f64::MIN, f64::max));
    let frac = (bot - surface) / (bot - top);
    assert!((frac - 0.6).abs() < 0.01, "drawn submerged fraction {frac}");
    // at t = 0 the block is above the surface
    let its0 = items(&s, 0.0);
    let blk0 = its0.iter().find(|i| i["id"] == "fl_block0_shape").unwrap();
    let bot0 = blk0["points"].as_array().unwrap().iter().map(|q| q[1].as_f64().unwrap()).fold(f64::MIN, f64::max);
    assert!(bot0 < surface, "block starts above the water");
}

#[test]
fn rise_and_validation() {
    let mut s = session();
    let o = run(&mut s, json!({"mode": "buoyancy", "rise": true, "tank_area": 0.1, "blocks": [{"density": 500, "volume": 0.002}]}));
    close(num(&o, "level_rise_m"), 0.5 * 0.002 / 0.1, 1e-9, "displaced volume / area");
    for bad in [json!({"mode": "x"}), json!({"depths": [5.0]}), json!({"depths": [0.0]}), json!({"mode": "buoyancy", "blocks": []}), json!({"mode": "buoyancy", "blocks": [{"density": 1}, {"density": 2}, {"density": 3}]}), json!({"density": -1}), json!({"rect": [0, 0, 99, 99]})] {
        let mut s = session();
        assert!(call(&mut s, "phys_fluid", bad.clone()).is_err(), "{bad}");
    }
    let mut s = session();
    run(&mut s, json!({"mode": "buoyancy", "blocks": [{"density": 600}, {"density": 1500, "volume": 0.004}] , "fade_out": true}));
    assert!(issues(&mut s).is_empty(), "{:?}", issues(&mut s));
}
