//! `phys_particles`: gas dots never leave the box (elastic walls), the kinetic energy follows the temperature
//! in kelvin, the motion is a pure function of the seed, solid dots stay near their lattice sites.
use prayog_core::{frame, Scene};
use prayog_tools::physics::particles::{fold, phase_from_temperature, speed_factor, Phase};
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
    call(s, "phys_particles", args).unwrap_or_else(|e| panic!("phys_particles failed: {e}"))
}
fn valid(s: &Session) {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
}
fn items(s: &Session, t: f64) -> Vec<Value> {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    frame(&sc, t).into_iter().map(|i| serde_json::to_value(i).unwrap()).collect()
}
/// Screen centres of the dots `<id>_p<k>` at time t.
fn dots(s: &Session, id: &str, t: f64) -> Vec<[f64; 2]> {
    let pre = format!("{id}_p");
    let mut v: Vec<(usize, [f64; 2])> = items(s, t)
        .iter()
        .filter(|i| i["type"] == "circle" && i["id"].as_str().unwrap_or("").starts_with(&pre))
        .map(|i| (i["id"].as_str().unwrap()[pre.len()..].parse().unwrap(), [i["c"][0].as_f64().unwrap(), i["c"][1].as_f64().unwrap()]))
        .collect();
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}
/// Screen bounding box `[x0, y0, x1, y1]` (y down) of the box polygon.
fn box_px(s: &Session, id: &str) -> [f64; 4] {
    let its = items(s, 0.0);
    let b = its.iter().find(|i| i["id"] == format!("{id}_box")).expect("box item");
    let pts: Vec<[f64; 2]> = b["points"].as_array().unwrap().iter().map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()]).collect();
    let f = |k: usize, g: fn(f64, f64) -> f64, init: f64| pts.iter().map(|p| p[k]).fold(init, g);
    [f(0, f64::min, f64::MAX), f(1, f64::min, f64::MAX), f(0, f64::max, f64::MIN), f(1, f64::max, f64::MIN)]
}
fn arr4(v: &Value) -> [f64; 4] {
    let a = v.as_array().unwrap();
    [a[0].as_f64().unwrap(), a[1].as_f64().unwrap(), a[2].as_f64().unwrap(), a[3].as_f64().unwrap()]
}
/// World metres to screen pixels, from the world box `b` and its drawn pixel box `p`.
fn to_px(b: [f64; 4], p: [f64; 4], w: [f64; 2]) -> [f64; 2] {
    [p[0] + (w[0] - b[0]) / (b[2] - b[0]) * (p[2] - p[0]), p[3] - (w[1] - b[1]) / (b[3] - b[1]) * (p[3] - p[1])]
}
fn texts(s: &Session, t: f64) -> Vec<String> {
    items(s, t).iter().filter(|i| i["type"] == "text" && i["opacity"].as_f64().unwrap_or(1.0) > 0.5).map(|i| i["text"].as_str().unwrap_or("").to_string()).collect()
}

#[test]
fn pure_maths_phases_speed_and_fold() {
    assert_eq!(phase_from_temperature(-10.0), Phase::Solid);
    assert_eq!(phase_from_temperature(25.0), Phase::Liquid);
    assert_eq!(phase_from_temperature(99.0), Phase::Liquid);
    assert_eq!(phase_from_temperature(100.0), Phase::Gas);
    assert_eq!(phase_from_temperature(120.0), Phase::Gas);
    // kinetic energy ~ v^2 ~ T in kelvin
    let r = speed_factor(127.0).powi(2) / speed_factor(-73.15).powi(2);
    assert!((r - 400.15 / 200.0).abs() < 1e-9);
    // elastic reflection: never outside, bounces back
    for k in -50..50 {
        let u = k as f64 * 0.37;
        let f = fold(u, 1.0, 3.0);
        assert!((1.0..=3.0).contains(&f), "{u} -> {f}");
    }
    assert!((fold(3.5, 1.0, 3.0) - 2.5).abs() < 1e-12);
    assert!((fold(0.5, 1.0, 3.0) - 1.5).abs() < 1e-12);
}

#[test]
fn gas_particles_stay_inside_the_box_in_every_sampled_frame() {
    let mut s = session();
    let o = run(&mut s, json!({"id": "g", "temps": [120, 300, 600], "n": 120, "seed": 3, "start": 0, "duration": 9}));
    valid(&s);
    let px = box_px(&s, "g");
    let end = o.data["end"].as_f64().unwrap();
    let mut seen = 0;
    for k in 0..=90 {
        let t = end * k as f64 / 90.0;
        for c in dots(&s, "g", t) {
            assert!(c[0] >= px[0] && c[0] <= px[2] && c[1] >= px[1] && c[1] <= px[3], "dot {c:?} outside box {px:?} at t = {t}");
            seen += 1;
        }
    }
    assert_eq!(seen, 91 * 120);
    assert_eq!(o.data["n"], 120);
}

#[test]
fn gas_kinetic_energy_scales_with_temperature_in_kelvin() {
    let mut s = session();
    let temps = [120.0, 300.0, 600.0];
    let o = run(&mut s, json!({"id": "g", "temps": temps, "n": 150, "seed": 11, "start": 0, "duration": 9}));
    let (b, px) = (arr4(&o.data["box"]), box_px(&s, "g"));
    let scale = (px[2] - px[0]) / (b[2] - b[0]); // px per metre
    let kfs = o.data["keyframes"].as_array().unwrap();
    let mut ke = vec![];
    for k in kfs {
        assert_eq!(k["state"], "gas");
        let (hs, he) = (k["hold_start"].as_f64().unwrap(), k["hold_end"].as_f64().unwrap());
        let (mut acc, mut cnt) = (0.0, 0);
        for j in 0..8 {
            let t = hs + (he - hs) * (0.15 + 0.7 * j as f64 / 7.0);
            let dt = 0.002;
            let (p0, p1) = (dots(&s, "g", t), dots(&s, "g", t + dt));
            for (a, c) in p0.iter().zip(&p1) {
                let v2 = ((c[0] - a[0]).powi(2) + (c[1] - a[1]).powi(2)) / (scale * dt).powi(2);
                acc += 0.5 * v2;
                cnt += 1;
            }
        }
        ke.push(acc / cnt as f64);
    }
    for k in 1..3 {
        let want = (temps[k] + 273.15) / (temps[0] + 273.15);
        let got = ke[k] / ke[0];
        assert!((got / want - 1.0).abs() < 0.05, "KE ratio {got} vs T ratio {want}");
        // the returned numbers follow the same law
        let (d0, dk) = (o.data["mean_ke_by_keyframe"][0].as_f64().unwrap(), o.data["mean_ke_by_keyframe"][k].as_f64().unwrap());
        assert!((dk / d0 / want - 1.0).abs() < 1e-3);
        let (v0, vk) = (o.data["mean_speed_by_keyframe"][0].as_f64().unwrap(), o.data["mean_speed_by_keyframe"][k].as_f64().unwrap());
        assert!((vk / v0 - want.sqrt()).abs() < 1e-3 * want.sqrt());
    }
}

#[test]
fn same_seed_gives_identical_scenes_other_seed_differs() {
    let args = json!({"id": "g", "temps": [0, 25, 120], "n": 80, "seed": 5, "start": 0});
    let (mut a, mut b, mut c) = (session(), session(), session());
    run(&mut a, args.clone());
    run(&mut b, args.clone());
    let mut other = args.clone();
    other["seed"] = json!(6);
    run(&mut c, other);
    assert_eq!(a.scene(), b.scene());
    assert_ne!(a.scene(), c.scene());
    assert_eq!(dots(&a, "g", 4.5), dots(&b, "g", 4.5));
}

#[test]
fn solid_particles_stay_near_their_lattice_sites() {
    let mut s = session();
    let o = run(&mut s, json!({"id": "sol", "state": "solid", "n": 100, "start": 0, "duration": 6}));
    valid(&s);
    assert_eq!(o.data["state"], "solid");
    let (b, px) = (arr4(&o.data["box"]), box_px(&s, "sol"));
    let scale = (px[2] - px[0]) / (b[2] - b[0]);
    let d_sol = o.data["lattice_spacing_solid"].as_f64().unwrap();
    let sites: Vec<[f64; 2]> = o.data["sites_solid"].as_array().unwrap().iter().map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()]).collect();
    let mut max_r: f64 = 0.0;
    let mut moved = 0.0f64;
    let first = dots(&s, "sol", 0.0);
    for k in 0..=40 {
        let t = 6.0 * k as f64 / 40.0;
        let ds = dots(&s, "sol", t);
        for ((c, site), c0) in ds.iter().zip(&sites).zip(&first) {
            let sp = to_px(b, px, *site);
            max_r = max_r.max((c[0] - sp[0]).hypot(c[1] - sp[1]) / scale);
            moved = moved.max((c[0] - c0[0]).hypot(c[1] - c0[1]));
        }
    }
    assert!(max_r <= 0.2 * d_sol, "solid dot strayed {max_r} m, spacing {d_sol} m");
    assert!(moved > 0.5, "solid dots should jiggle, moved only {moved} px");
}

#[test]
fn temperature_keyframes_change_state_colour_and_readout() {
    let mut s = session();
    let o = run(&mut s, json!({"id": "m", "temps": [0, 25, 120], "start": 0, "duration": 9}));
    valid(&s);
    let st: Vec<&str> = o.data["states"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
    assert_eq!(st, ["solid", "liquid", "gas"]);
    let sp = o.data["mean_speed_by_keyframe"].as_array().unwrap();
    assert!(sp[0].as_f64().unwrap() < sp[1].as_f64().unwrap() && sp[1].as_f64().unwrap() < sp[2].as_f64().unwrap());
    assert!(texts(&s, 0.0).contains(&"T = 0 C".to_string()), "{:?}", texts(&s, 0.0));
    assert!(texts(&s, 0.0).contains(&"state: solid".to_string()));
    assert!(texts(&s, 4.5).contains(&"T = 25 C".to_string()), "{:?}", texts(&s, 4.5));
    assert!(texts(&s, 4.5).contains(&"state: liquid".to_string()));
    assert!(texts(&s, 8.5).contains(&"T = 120 C".to_string()));
    // cold dots are bluer than hot dots
    let col = |t: f64| items(&s, t).iter().find(|i| i["id"] == "m_p0").unwrap()["fill"].as_str().unwrap().to_string();
    let (c_cold, c_hot) = (col(0.0), col(8.8));
    assert_ne!(c_cold, c_hot);
    let rgb = |c: &str| (i64::from_str_radix(&c[1..3], 16).unwrap(), i64::from_str_radix(&c[5..7], 16).unwrap());
    assert!(rgb(&c_cold).0 < rgb(&c_hot).0 || rgb(&c_cold).1 > rgb(&c_hot).1);
    assert!(rgb(&c_hot).0 > rgb(&c_cold).0);
    // lint clean (units on every number)
    let l = call(&mut s, "lint_scene", json!({})).unwrap();
    let iss = l.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
    assert!(iss.is_empty(), "{iss:#?}");
}

#[test]
fn wall_x_options_fade_out_and_errors() {
    let mut s = session();
    let o = run(&mut s, json!({"id": "p", "state": "gas", "rect": [1, 1, 9, 6], "wall_x": 5, "fade_out": true, "start": 0}));
    valid(&s);
    assert_eq!(o.data["box"][2].as_f64().unwrap(), 5.0);
    let px = box_px(&s, "p");
    for k in 0..=30 {
        for c in dots(&s, "p", 0.2 * k as f64) {
            assert!(c[0] <= px[2] && c[0] >= px[0]);
        }
    }
    assert!(o.data["fade_out_at"].is_number());
    let mut s = session();
    assert!(call(&mut s, "phys_particles", json!({"state": "plasma"})).is_err());
    assert!(call(&mut s, "phys_particles", json!({"state": "gas", "temperature": 5})).is_err());
    assert!(call(&mut s, "phys_particles", json!({"temperature": -300})).is_err());
    assert!(call(&mut s, "phys_particles", json!({"n": 5})).is_err());
    assert!(call(&mut s, "phys_particles", json!({"rect": [1, 1, 9, 6], "size": [2, 2]})).is_err());
}
