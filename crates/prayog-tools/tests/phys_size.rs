//! 0c: the main picture of every recipe fills >= 50% of the frame width or height by default; `size` scales it.
use prayog_core::{frame, Scene};
use prayog_tools::{call, Session};
use serde_json::{json, Value};

fn all_on() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    s
}

fn recipes() -> Vec<(&'static str, Value)> {
    vec![
        ("recipe_projectile_range", json!({"speed":20,"angle":45})),
        ("recipe_shm_spring", json!({"mass":1,"k":4,"amplitude":1})),
        ("recipe_pendulum_period", json!({"length":2,"angle":30})),
        ("recipe_inclined_plane", json!({"mass":2,"angle":30,"mu":0.2})),
        ("recipe_newton_second_law", json!({"mass":2,"force":10})),
        ("recipe_momentum_collision", json!({"m1":2,"v1":3,"m2":1,"v2":0,"kind":"elastic"})),
        ("recipe_circular_motion", json!({"radius":2,"period":2,"mass":1})),
        ("recipe_wave_superposition", json!({"amplitude":1,"wavelength":4,"frequency":0.5})),
        ("recipe_standing_wave", json!({"amplitude":1,"wavelength":4,"frequency":0.5})),
        ("recipe_elastic_collision", json!({"m1":2,"v1":3,"m2":1,"v2":0})),
        ("recipe_kepler_orbit", json!({"a":3,"e":0.5})),
        ("recipe_energy_conservation", json!({"mass":1,"height":5})),
    ]
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| v.as_str().unwrap().parse().unwrap())
}

/// Share (width, height) of the frame taken by the recipe's main picture: the world rect, or, where the picture is a
/// single drawn thing inside a larger world, that thing (circle path, orbit ellipse, pendulum rod, the blocks' spread).
fn share(tool: &str, mut args: Value, size: Option<f64>) -> (f64, f64) {
    let mut s = all_on();
    args["id"] = json!("r");
    if let Some(z) = size {
        args["size"] = json!(z);
    }
    call(&mut s, tool, args).unwrap_or_else(|e| panic!("{tool}: {e:?}"));
    let objs = s.scene()["objects"].as_array().unwrap().clone();
    let (vw, vh) = (s.scene().pointer("/viewport/w").and_then(Value::as_f64).unwrap_or(1280.0), s.scene().pointer("/viewport/h").and_then(Value::as_f64).unwrap_or(720.0));
    if tool == "recipe_inclined_plane" {
        // no world: the slope polygon is drawn at 1 unit = 1 px
        let pl = objs.iter().find(|o| o["id"] == "r_fbd_plane").expect("slope");
        let pts: Vec<(f64, f64)> = pl["points"].as_array().unwrap().iter().map(|p| (num(&p[0]), num(&p[1]))).collect();
        let ext = |f: fn(&(f64, f64)) -> f64| pts.iter().map(f).fold(f64::MIN, f64::max) - pts.iter().map(f).fold(f64::MAX, f64::min);
        return (ext(|p| p.0) / vw, ext(|p| p.1) / vh);
    }
    let w = objs.iter().find(|o| o["id"] == "r_world").unwrap_or_else(|| panic!("{tool}: no world")).clone();
    let r = w["rect"].as_array().unwrap();
    let world = (r[2].as_f64().unwrap() / vw, r[3].as_f64().unwrap() / vh);
    // the single drawn thing, from the display list (union over time of the matching items)
    let pick: Option<fn(&str) -> bool> = match tool {
        "recipe_circular_motion" => Some(|id| id == "r_path"),
        "recipe_kepler_orbit" => Some(|id| id.ends_with("_path")),
        "recipe_pendulum_period" => Some(|id| id.ends_with("_rod")),
        _ => None,
    };
    let Some(pick) = pick else { return world };
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    let end = s.scene()["timeline"].as_array().unwrap().iter().filter_map(|a| Some(a["start"].as_f64()? + a["duration"].as_f64().unwrap_or(0.0))).fold(0.0, f64::max);
    let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for k in 0..=60 {
        for i in frame(&sc, end * k as f64 / 60.0) {
            let v = serde_json::to_value(&i).unwrap();
            if !pick(v["id"].as_str().unwrap_or("")) || v["opacity"].as_f64().unwrap_or(1.0) < 0.05 || v["type"] != "path" {
                continue;
            }
            for p in v["points"].as_array().unwrap() {
                let (x, y) = (p[0].as_f64().unwrap(), p[1].as_f64().unwrap());
                x0 = x0.min(x);
                x1 = x1.max(x);
                y0 = y0.min(y);
                y1 = y1.max(y);
            }
        }
    }
    assert!(x1 > x0, "{tool}: the main picture was never drawn");
    // a rod is a line, its length is the picture: use its longest side
    ((x1 - x0) / vw, (y1 - y0) / vh)
}

#[test]
fn every_recipe_fills_half_the_frame_by_default() {
    let mut small = vec![];
    for (tool, args) in recipes() {
        let (w, h) = share(tool, args, None);
        if w < 0.5 - 1e-9 && h < 0.5 - 1e-9 {
            small.push(format!("{tool}: {:.0}% x {:.0}%", w * 100.0, h * 100.0));
        }
    }
    assert!(small.is_empty(), "too small: {small:?}");
}

#[test]
fn larger_size_gives_a_larger_picture() {
    let mut bad = vec![];
    for (tool, args) in recipes() {
        let a = share(tool, args.clone(), Some(0.5));
        let b = share(tool, args.clone(), Some(0.95));
        // the incline's slope is capped at 12 m by the slide checks, so size cannot grow it
        if tool != "recipe_inclined_plane" && !(b.0.max(b.1) > a.0.max(a.1) * 1.01) {
            bad.push(format!("{tool}: size 0.5 -> {:.2}x{:.2}, 0.95 -> {:.2}x{:.2}", a.0, a.1, b.0, b.1));
        }
        if !(a.0 >= 0.5 - 0.01 || a.1 >= 0.5 - 0.01) {
            bad.push(format!("{tool}: size 0.5 gives under half: {:.2}x{:.2}", a.0, a.1));
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}
