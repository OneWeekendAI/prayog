//! Physics phase 5e: remaining eval gaps (R1 slide scale, R2 first frame, R3 durations, R4 size, R5 angle 0).
use lemma_core::{Compiled, Scene};
use lemma_tools::geometry::{placed_at, Placed, Rect};
use lemma_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn all_on() -> Session {
    let mut s = Session::default();
    s.enabled = lemma_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    run(&mut s, "scene_new", json!({}));
    s
}
fn run(s: &mut Session, tool: &str, args: Value) -> Outcome {
    call(s, tool, args).unwrap_or_else(|e| panic!("{tool} failed: {e}"))
}
fn scene(s: &Session) -> Scene {
    serde_json::from_value(s.scene().clone()).unwrap()
}
fn num(o: &Outcome, k: &str) -> f64 {
    o.data[k].as_f64().unwrap_or_else(|| panic!("no number `{k}` in {}", o.data))
}
fn placed(s: &Session, t: f64) -> Vec<Placed> {
    placed_at(&Compiled::new(scene(s)), t)
}
fn rect_of(p: &[Placed], id: &str) -> Option<(Rect, f32)> {
    p.iter().find(|x| x.id == id).map(|x| (x.rect, x.opacity))
}
fn centre(s: &Session, t: f64, id: &str) -> (f64, f64) {
    let p = placed(s, t);
    let (r, op) = rect_of(&p, id).unwrap_or_else(|| panic!("{id} missing at {t}"));
    assert!(op > 0.5, "{id} not visible at {t}");
    (((r.x0 + r.x1) / 2.0) as f64, ((r.y0 + r.y1) / 2.0) as f64)
}

// ---------------------------------------------------------------- R1

#[test]
fn r1_block_travel_on_screen_matches_the_slide_distance_in_the_world_scale() {
    for (angle, mu) in [(30.0, 0.2), (45.0, 0.2), (20.0, 0.0), (60.0, 0.1)] {
        let mut s = all_on();
        let o = run(&mut s, "recipe_inclined_plane", json!({"mass": 5, "angle": angle, "mu": mu, "id": "inc"}));
        let (t0, t1) = (num(&o, "slide_start"), num(&o, "motion_end"));
        let (a, b) = (centre(&s, t0 + 0.001, "inc_fbd_block"), centre(&s, t1 + 0.001, "inc_fbd_block"));
        let drawn = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        let (dist, ppm, len) = (num(&o, "distance"), num(&o, "px_per_m"), num(&o, "slope_length_m"));
        // drawn px = s * px/m, i.e. drawn / slope length (px) = s / L
        assert!((drawn / ppm - dist).abs() < 0.03 * dist.max(1.0), "{angle} deg: drawn {drawn} px = {} m, readout says {dist} m", drawn / ppm);
        assert!(dist <= len, "slide {dist} m is longer than the {len} m slope");
        // and it is a clearly visible move: more than 2 block lengths of 64 px
        assert!(drawn > 2.0 * ppm, "{angle} deg: block moves only {drawn} px");
        // the block is 1 m (64 px) wide; the slope is several block lengths long
        assert!(len >= 7.5 && len <= 12.0, "slope is {len} m long");
    }
}

#[test]
fn r1_flat_ground_push_also_slides_at_the_stated_scale() {
    let mut s = all_on();
    let o = run(&mut s, "phys_free_body", json!({"id": "fb", "mass": 5, "applied": 40, "mu": 0.3, "slide": 10, "start": 0.8}));
    let (t0, t1) = (num(&o, "slide_start"), num(&o, "slide_end"));
    let (a, b) = (centre(&s, t0 + 0.001, "fb_block"), centre(&s, t1 + 0.001, "fb_block"));
    let drawn = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
    let (dist, ppm) = (num(&o, "distance"), num(&o, "px_per_m"));
    assert!((drawn / ppm - dist).abs() < 0.03 * dist.max(1.0), "drawn {drawn} px = {} m, readout says {dist} m", drawn / ppm);
    assert!(drawn > 128.0 && b.0 > a.0, "block should move right: {a:?} -> {b:?}");
}

// ---------------------------------------------------------------- R5

fn lint_clean(s: &mut Session) {
    let o = run(s, "lint_scene", json!({}));
    let iss = o.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
    assert!(iss.is_empty(), "not lint clean: {iss:#?}");
}

#[test]
fn r5_projectile_range_accepts_angle_zero_with_a_height() {
    let mut s = all_on();
    let o = run(&mut s, "recipe_projectile_range", json!({"speed": 12, "angle": 0, "height": 20, "id": "pr"}));
    let flight = (2.0f64 * 20.0 / 9.81).sqrt();
    assert!((num(&o, "flight_time") - flight).abs() < 1e-3 * flight, "flight {}", num(&o, "flight_time"));
    assert!((num(&o, "range") - 12.0 * flight).abs() < 1e-2, "range {}", num(&o, "range"));
    assert!((num(&o, "peak_height") - 20.0).abs() < 1e-6);
    assert!(scene(&s).validate().is_empty());
    lint_clean(&mut s);
}

#[test]
fn r5_angle_zero_from_the_ground_is_a_clear_error() {
    for h in [json!(null), json!(0)] {
        let mut s = all_on();
        let args = if h.is_null() { json!({"speed": 12, "angle": 0}) } else { json!({"speed": 12, "angle": 0, "height": h}) };
        let e = call(&mut s, "recipe_projectile_range", args).err().expect("must fail").to_string();
        assert!(e.contains("height"), "unhelpful error: {e}");
    }
    let mut s = all_on();
    assert!(call(&mut s, "recipe_projectile_range", json!({"speed": 12, "angle": 90})).is_err());
    assert!(call(&mut s, "recipe_projectile_range", json!({"speed": 12, "angle": -5, "height": 3})).is_err());
}

// ---------------------------------------------------------------- R3

fn world(s: &mut Session, args: Value) {
    run(s, "phys_world", args);
}

#[test]
fn r3_phys_wave_duration_sets_the_motion_length() {
    for d in [4.0, 9.0, 20.0] {
        let mut s = all_on();
        world(&mut s, json!({"x_max": 12, "y_min": -3, "y_max": 3, "ground": false}));
        let o = run(&mut s, "phys_wave", json!({"amplitude": 1, "wavelength": 4, "frequency": 0.5, "periods": 2, "duration": d}));
        let len = num(&o, "end") - num(&o, "motion_starts");
        assert!((len - d).abs() < 0.01, "motion lasts {len} s, wanted {d}");
    }
    let mut s = all_on();
    world(&mut s, json!({"x_max": 12, "y_min": -3, "y_max": 3, "ground": false}));
    assert!(call(&mut s, "phys_wave", json!({"amplitude": 1, "wavelength": 4, "frequency": 0.5, "duration": 5, "time_scale": 2})).is_err());
}

#[test]
fn r3_phys_collision_duration_sets_the_motion_length() {
    for d in [3.0, 6.0, 12.0] {
        let mut s = all_on();
        world(&mut s, json!({"x_max": 20}));
        let o = run(&mut s, "phys_collision", json!({"m1": 2, "v1": 3, "m2": 1, "v2": 0, "kind": "elastic", "duration": d}));
        let len = num(&o, "end") - num(&o, "motion_starts");
        assert!((len - d).abs() < 0.01, "motion lasts {len} s, wanted {d}");
    }
    let mut s = all_on();
    world(&mut s, json!({"x_max": 20}));
    assert!(call(&mut s, "phys_collision", json!({"m1": 2, "v1": 3, "m2": 1, "duration": 5, "time_scale": 2})).is_err());
}

#[test]
fn r3_standing_wave_recipe_fills_a_fixed_length_with_motion_not_crawling() {
    for d in [20.0, 30.0, 45.0] {
        let mut s = all_on();
        let o = run(&mut s, "recipe_standing_wave", json!({"amplitude": 1, "wavelength": 4, "frequency": 0.5, "duration": d}));
        let len = num(&o, "end") - num(&o, "start");
        assert!((len - d).abs() < 0.06, "length {len} vs {d}");
        let tail = num(&o, "end") - num(&o, "motion_end");
        assert!(tail >= 0.0 && tail <= 1.5, "dead tail {tail}");
        let f = o.data["time_scale_factor"].as_f64().unwrap_or(1.0);
        assert!(f <= 1.3, "motion is slowed x{f} to fill {d} s (crawling)");
    }
}

// ---------------------------------------------------------------- R2

fn recipe_cases() -> Vec<(&'static str, Value)> {
    vec![
        ("recipe_projectile_range", json!({"speed": 12, "angle": 40})),
        ("recipe_shm_spring", json!({"mass": 1, "k": 4, "amplitude": 1})),
        ("recipe_pendulum_period", json!({"length": 1.5, "angle": 30})),
        ("recipe_inclined_plane", json!({"mass": 5, "angle": 30, "mu": 0.2})),
        ("recipe_newton_second_law", json!({"mass": 2, "force": 10})),
        ("recipe_momentum_collision", json!({"m1": 2, "v1": 3, "m2": 1, "v2": 0})),
        ("recipe_circular_motion", json!({"radius": 2, "period": 4})),
        ("recipe_energy_conservation", json!({"mass": 1, "height": 5})),
        ("recipe_wave_superposition", json!({"amplitude": 1, "wavelength": 4, "frequency": 0.5})),
        ("recipe_standing_wave", json!({"amplitude": 1, "wavelength": 4, "frequency": 0.5})),
        ("recipe_elastic_collision", json!({"m1": 2, "v1": 3, "m2": 1, "v2": 0})),
        ("recipe_kepler_orbit", json!({"a": 3, "e": 0.5})),
    ]
}

#[test]
fn r2_every_recipe_has_more_than_the_title_on_screen_at_t0() {
    for (tool, base) in recipe_cases() {
        let mut s = all_on();
        let o = run(&mut s, tool, base.clone());
        let t0 = num(&o, "start");
        assert!(t0 < 1e-9);
        let vis: Vec<String> = placed(&s, t0).iter().filter(|p| p.opacity > 0.5).map(|p| p.id.clone()).collect();
        let beyond: Vec<&String> = vis.iter().filter(|id| !id.ends_with("_title")).collect();
        assert!(!beyond.is_empty(), "{tool}: blank first frame (visible at t=0: {vis:?})");
    }
}

#[test]
fn r2_a_second_recipe_does_not_show_its_world_before_it_starts() {
    let mut s = all_on();
    let a = run(&mut s, "recipe_pendulum_period", json!({"length": 1.5, "angle": 30, "id": "a", "fade_out": true}));
    let end = num(&a, "end");
    let b = run(&mut s, "recipe_standing_wave", json!({"amplitude": 1, "wavelength": 4, "frequency": 0.5, "id": "b"}));
    let t0 = num(&b, "start");
    assert!((t0 - end).abs() < 0.2);
    let early: Vec<String> = placed(&s, t0 - 1.0).iter().filter(|p| p.opacity > 0.1 && p.id.starts_with("b_")).map(|p| p.id.clone()).collect();
    assert!(early.is_empty(), "recipe b visible before it starts: {early:?}");
    let at: Vec<String> = placed(&s, t0 + 0.05).iter().filter(|p| p.opacity > 0.5 && p.id.starts_with("b_") && !p.id.ends_with("_title")).map(|p| p.id.clone()).collect();
    assert!(!at.is_empty(), "recipe b has only its title at its start");
}

// ---------------------------------------------------------------- R4

fn lint_codes(s: &mut Session) -> Vec<String> {
    let o = run(s, "lint_scene", json!({}));
    o.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default().iter().map(|i| i.to_string()).collect()
}

#[test]
fn r4_every_recipe_world_fills_the_frame_and_lints_clean() {
    for (tool, base) in recipe_cases() {
        let mut s = all_on();
        let o = run(&mut s, tool, base.clone());
        let w = o.data["world"].as_str().unwrap().to_string();
        let sc = s.scene().clone();
        let obj = sc["objects"].as_array().unwrap().iter().find(|x| x["id"] == w.as_str());
        let Some(obj) = obj else { eprintln!("{tool}: no world object"); continue };
        let r: Vec<f64> = obj["rect"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
        eprintln!("{tool}: world rect {r:?}");
        assert!(r[2] >= 0.5 * 1280.0 || r[3] >= 0.5 * 720.0, "{tool}: main visual is small: {r:?}");
        let iss = lint_codes(&mut s);
        assert!(iss.is_empty(), "{tool}: lint {iss:?}");
    }
}

#[test]
fn r4_incline_and_free_body_diagram_fill_the_frame_at_every_angle() {
    for angle in [5.0, 20.0, 30.0, 45.0, 60.0, 75.0] {
        let mut s = all_on();
        let o = run(&mut s, "recipe_inclined_plane", json!({"mass": 5, "angle": angle, "mu": 0.0, "id": "inc"}));
        let mid = num(&o, "slide_start") + 0.5;
        let p = placed(&s, mid);
        let (r, _) = rect_of(&p, "inc_fbd_plane").unwrap_or_else(|| panic!("no plane at {mid}"));
        let (w, h) = ((r.x1 - r.x0) as f64, (r.y1 - r.y0) as f64);
        assert!(w >= 640.0 || h >= 360.0, "{angle} deg: slope is only {w} x {h} px");
        assert!(r.x0 >= 0.0 && r.x1 <= 1280.0 && r.y0 >= 60.0 && r.y1 <= 660.0, "{angle} deg: slope leaves the safe frame: {r:?}");
    }
}
