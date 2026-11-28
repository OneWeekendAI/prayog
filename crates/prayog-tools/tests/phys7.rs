//! Review-fix regression tests (bugs B1-B6, gaps G1-G8, nits).
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn all_on() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    s
}
fn run(s: &mut Session, tool: &str, args: Value) -> Outcome {
    call(s, tool, args).unwrap_or_else(|e| panic!("{tool} failed: {e}"))
}
fn fail(s: &mut Session, tool: &str, args: Value) -> String {
    match call(s, tool, args) {
        Ok(_) => panic!("{tool} should have failed"),
        Err(e) => e.to_string(),
    }
}
fn num(o: &Outcome, k: &str) -> f64 {
    o.data[k].as_f64().unwrap_or_else(|| panic!("no number `{k}` in {}", o.data))
}
fn objects(s: &Session) -> Vec<Value> {
    s.scene()["objects"].as_array().cloned().unwrap_or_default()
}
fn obj(s: &Session, id: &str) -> Value {
    objects(s).into_iter().find(|o| o["id"] == id).unwrap_or_else(|| panic!("no object {id}"))
}

// ---- B1
#[test]
fn b1_pendulum_over_90_degrees_checks_bounds() {
    let mut s = all_on();
    run(&mut s, "phys_world", json!({"x_min": -2.8, "x_max": 2.8, "y_min": 0, "y_max": 8}));
    let e = fail(&mut s, "phys_pendulum", json!({"length": 3, "angle": 120}));
    assert!(e.contains("outside") || e.contains("above"), "{e}");
    // default world: the bob starts above the world top unless the pivot is lowered
    let mut s = all_on();
    run(&mut s, "phys_world", json!({"x_min": -4, "x_max": 4, "y_min": 0, "y_max": 8}));
    let r = call(&mut s, "phys_pendulum", json!({"length": 3, "angle": 120}));
    match r {
        Err(e) => assert!(e.to_string().contains("above") || e.to_string().contains("outside"), "{e}"),
        Ok(o) => assert!(num(&o, "pivot_y") + 3.0 * (-(120f64.to_radians().cos())) <= 8.0 + 1e-9),
    }
}

// ---- B2
#[test]
fn b2_pendulum_long_run_large_angle_is_fully_simulated() {
    let mut s = all_on();
    run(&mut s, "phys_world", json!({"x_min": -3, "x_max": 3, "y_min": 0, "y_max": 4}));
    let o = run(&mut s, "phys_pendulum", json!({"length": 1.5, "angle": 170, "periods": 10, "id": "pp"}));
    let (t0, slow, end) = (num(&o, "swing_starts"), num(&o, "time_scale"), num(&o, "end"));
    let want = t0 + 10.0 * num(&o, "period") * slow;
    assert!((end - want).abs() < 1e-2 * want, "end {end} vs {want}");
    // the last theta tween must reach the end
    let tl = s.scene()["timeline"].to_string();
    assert!(tl.contains("pp_th"));
    let mut last = 0.0f64;
    for a in s.scene()["timeline"].as_array().unwrap() {
        if a["tracker"] == "pp_th" {
            last = last.max(a["start"].as_f64().unwrap_or(0.0) + a["duration"].as_f64().unwrap_or(0.0));
        }
    }
    assert!(last >= end - 0.05, "theta tweens stop at {last} but end is {end}");
}

// ---- B3
#[test]
fn b3_orbit_under_one_period_reports_true_period() {
    let mut s = all_on();
    run(&mut s, "phys_world", json!({"x_min": -6, "x_max": 6, "y_min": -4, "y_max": 4}));
    let o = run(&mut s, "phys_orbit", json!({"a": 3, "e": 0.5, "orbits": 0.5}));
    assert!((num(&o, "period") - num(&o, "period_kepler")).abs() < 0.01, "{} vs {}", num(&o, "period"), num(&o, "period_kepler"));
    assert!((num(&o, "t2_over_a3") - 1.0).abs() < 0.01);
    let mut s = all_on();
    run(&mut s, "phys_world", json!({"x_min": -6, "x_max": 6, "y_min": -4, "y_max": 4}));
    let o = run(&mut s, "phys_orbit", json!({"a": 3, "e": 0.5, "orbits": 0.01}));
    assert!(o.data["end"].as_f64().is_some_and(f64::is_finite));
}

// ---- B4
#[test]
fn b4_pendulum_ke_expr_uses_existing_trackers() {
    let mut s = all_on();
    run(&mut s, "phys_world", json!({"x_min": -3, "x_max": 3, "y_min": 0, "y_max": 4}));
    let o = run(&mut s, "phys_pendulum", json!({"length": 1.5, "angle": 30, "id": "pd"}));
    let ke = o.data["ke_expr"].as_str().unwrap().to_string();
    let trackers = s.scene()["trackers"].as_object().cloned().unwrap_or_default();
    for name in ["pd_om", "pd_th", "pd_t"] {
        if ke.contains(name) {
            assert!(trackers.contains_key(name), "ke_expr `{ke}` references missing tracker {name}");
        }
    }
}

// ---- B5
#[test]
fn b5_orbit_velocity_arrow_is_velocity_colour() {
    let mut s = all_on();
    run(&mut s, "phys_world", json!({"x_min": -6, "x_max": 6, "y_min": -4, "y_max": 4}));
    run(&mut s, "phys_orbit", json!({"id": "o", "a": 3, "e": 0.5, "velocity_arrow": true}));
    assert_eq!(obj(&s, "o_v_arrow")["color"], json!("#58c4dd"));
}

// ---- B6
#[test]
fn b6_spring_recipe_large_amplitude() {
    let mut s = all_on();
    run(&mut s, "recipe_shm_spring", json!({"mass": 1, "k": 4, "amplitude": 20}));
}

fn px_len(s: &Session, id: &str) -> f64 {
    // arrow segments in the free-body frame are in pixels: from/to expressions are plain numbers
    let o = obj(s, id);
    let f = |k: &str, i: usize| {
        let v = &o[k][i];
        v.as_f64().or_else(|| v.as_str().and_then(|t| t.parse().ok())).unwrap_or(0.0)
    };
    ((f("to", 0) - f("from", 0)).powi(2) + (f("to", 1) - f("from", 1)).powi(2)).sqrt()
}

// ---- G1
#[test]
fn g1_standing_wave_fundamental_fits_half_wavelength() {
    let mut s = all_on();
    run(&mut s, "phys_world", json!({"x_min": 0, "x_max": 2, "y_min": -2, "y_max": 2}));
    let o = run(&mut s, "phys_wave", json!({"mode": "standing", "wavelength": 4, "frequency": 1, "amplitude": 0.5}));
    assert_eq!(o.data["nodes"].as_array().unwrap().len(), 2);
    // travelling still needs a full wavelength
    let mut s = all_on();
    run(&mut s, "phys_world", json!({"x_min": 0, "x_max": 2, "y_min": -2, "y_max": 2}));
    fail(&mut s, "phys_wave", json!({"wavelength": 4, "frequency": 1, "amplitude": 0.5}));
}

// ---- G2
#[test]
fn g2_energy_bars_can_go_negative() {
    let mut s = all_on();
    run(&mut s, "phys_world", json!({}));
    run(&mut s, "phys_energy_bars", json!({"id": "eb", "ke": "5", "pe": "-8", "e_max": 10, "e_min": -10, "total": false}));
    let ax = obj(&s, "eb");
    assert_eq!(ax["y_range"][0].as_f64(), Some(-10.0));
    assert!(obj(&s, "eb_pe")["points"].to_string().contains("-10"), "negative bars are clamped at e_min, not 0");
    assert!(!obj(&s, "eb_pe")["points"].to_string().contains("max(0,"));
    // default stays clamped at zero
    let mut s = all_on();
    run(&mut s, "phys_world", json!({}));
    run(&mut s, "phys_energy_bars", json!({"id": "eb", "ke": "5", "pe": "2", "e_max": 10}));
    assert_eq!(obj(&s, "eb")["y_range"][0].as_f64(), Some(0.0));
}

// ---- G3 + N1 + N2
#[test]
fn g3_free_body_arrows_stay_in_frame() {
    let mut s = all_on();
    let o = run(&mut s, "phys_free_body", json!({"mass": 1, "applied": 100, "id": "f"}));
    for id in ["f_w", "f_n", "f_fa", "f_net"] {
        let l = px_len(&s, id);
        assert!(l <= 360.0, "{id} is {l} px long");
    }
    // N1: flat ground says right/left
    assert_eq!(o.data["direction"], json!("right"));
    // N2: normal and applied forces are force-coloured (orange), not velocity/acceleration colours
    assert_ne!(obj(&s, "f_n")["color"], json!("#58c4dd"));
    assert_ne!(obj(&s, "f_fa")["color"], json!("#81c784"));
}

// ---- G4
#[test]
fn g4_projectile_must_fit_world() {
    let mut s = all_on();
    run(&mut s, "phys_world", json!({}));
    let e = fail(&mut s, "phys_projectile", json!({"speed": 20, "angle": 45}));
    assert!(e.contains("leave the world"), "{e}");
}

// ---- G6
#[test]
fn g6_lint_dimensionless_symbols_and_scientific_notation() {
    use prayog_tools::tools::lint_physics::unitless_numbers;
    for ok in ["e = 0.8", "μk = 0.3", "μ_s = 0.5", "e_A = 0.9", "6.67e-11 N"] {
        assert!(unitless_numbers(ok).is_empty(), "{ok}: {:?}", unitless_numbers(ok));
    }
    assert_eq!(unitless_numbers("v = 4"), ["4"]);
}

// ---- G8
#[test]
fn g8_circular_keeps_ground_for_earlier_beats() {
    let mut s = all_on();
    run(&mut s, "phys_world", json!({"x_max": 20, "y_max": 10}));
    run(&mut s, "phys_projectile", json!({"speed": 10, "angle": 45, "id": "pr"}));
    run(&mut s, "phys_circular", json!({"id": "c", "radius": 2, "period": 2, "mass": 1, "centre": [10, 5]}));
    assert!(objects(&s).iter().any(|o| o["id"] == "world_ground"), "ground still exists for the projectile beat");
    assert!(s.scene()["timeline"].to_string().contains("fade_out"), "ground fades out when the circle begins");
    // alone, the ground is still dropped
    let mut s = all_on();
    run(&mut s, "phys_world", json!({"x_max": 20, "y_max": 10}));
    run(&mut s, "phys_circular", json!({"id": "c", "radius": 2, "period": 2, "mass": 1, "centre": [10, 5]}));
    assert!(!objects(&s).iter().any(|o| o["id"] == "world_ground"));
}

// ---- N5/N6
#[test]
fn n6_energy_bars_reject_negative_mass() {
    let mut s = all_on();
    run(&mut s, "phys_world", json!({}));
    fail(&mut s, "phys_energy_bars", json!({"ke": "3", "mass": -1, "height": "2", "e_max": 10}));
}
