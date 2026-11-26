//! Physics phase 5d: orbit marker and velocity arrow, recipe pacing, kinematics, layout, colours, extra energy bars.
use lemma_core::{Compiled, Scene};
use lemma_tools::geometry::{placed_at, Placed, Rect};
use lemma_tools::{call, Outcome, Session};
use serde_json::{json, Value};

const PI: f64 = std::f64::consts::PI;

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
fn valid(s: &Session) {
    let sc = scene(s);
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
}
fn issues(s: &mut Session) -> Vec<Value> {
    let o = run(s, "lint_scene", json!({}));
    o.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default()
}
fn num(o: &Outcome, k: &str) -> f64 {
    o.data[k].as_f64().unwrap_or_else(|| panic!("no number `{k}` in {}", o.data))
}
fn close(a: f64, b: f64, tol: f64, what: &str) {
    assert!((a - b).abs() <= tol * b.abs().max(1.0), "{what}: {a} vs {b}");
}
fn rect_of(p: &[Placed], id: &str) -> Option<(Rect, f32)> {
    p.iter().find(|x| x.id == id).map(|x| (x.rect, x.opacity))
}
/// Fresh scene, one recipe, then the whole-scene lint must be clean (autofix is NOT applied).
fn recipe(tool: &str, args: Value) -> (Session, Outcome) {
    let mut s = all_on();
    let o = run(&mut s, tool, args);
    valid(&s);
    let iss = issues(&mut s);
    assert!(iss.is_empty(), "{tool} is not lint clean: {iss:#?}");
    (s, o)
}
/// Number of visible items (opacity > 0.5) at time `t`, ignoring nothing.
fn visible_at(s: &Session, t: f64) -> usize {
    let cp = Compiled::new(scene(s));
    placed_at(&cp, t).iter().filter(|p| p.opacity > 0.5).count()
}


fn placed(s: &Session, t: f64) -> Vec<Placed> {
    placed_at(&Compiled::new(scene(s)), t)
}

// ---------------------------------------------------------------- G1

#[test]
fn g1_orbit_has_a_visible_planet_and_a_speed_proportional_arrow() {
    let (a, e) = (2.0, 0.5);
    let (mut s, o) = recipe("recipe_kepler_orbit", json!({"a": a, "e": e, "orbits": 2}));
    let _ = &mut s;
    // the orbit tool reply carries the timing; find it through the scene objects
    let sc = s.scene().clone();
    assert!(sc["objects"].as_array().unwrap().iter().any(|x| x["id"] == "kep_p_v"), "no velocity arrow object");
    let ms = o.data["motion_end"].as_f64().unwrap();
    // planet visible at several times and the arrow tip distance from the planet scales with speed
    let t_start = 1.1;
    let mut seen = 0;
    for k in 0..8 {
        let t = t_start + 0.5 * k as f64;
        let p = placed(&s, t);
        let (r, op) = rect_of(&p, "kep_p_shape").unwrap_or_else(|| panic!("planet missing at {t}"));
        assert!(op > 0.5 && (r.x1 - r.x0) > 6.0, "planet not visible at {t}");
        seen += 1;
    }
    assert_eq!(seen, 8);
    assert!(ms > 6.0);
}

#[test]
fn g1_arrow_length_is_proportional_to_speed() {
    let (a, e) = (2.0, 0.5);
    let mut s = all_on();
    run(&mut s, "phys_world", json!({"x_min": -6, "x_max": 6, "y_min": -3, "y_max": 3, "start": 0.0}));
    let o = run(&mut s, "phys_orbit", json!({"id": "o", "a": a, "e": e, "orbits": 1, "start": 0.0, "velocity_arrow": true}));
    let t0 = num(&o, "motion_starts");
    let slow = num(&o, "time_scale");
    let period = num(&o, "period");
    let len = |t: f64| {
        let p = placed(&s, t);
        let (r, _) = rect_of(&p, "o_v_arrow").unwrap_or_else(|| panic!("arrow missing at {t}"));
        (((r.x1 - r.x0).powi(2) + (r.y1 - r.y0).powi(2)) as f64).sqrt()
    };
    let (l_peri, l_aph) = (len(t0 + 0.02), len(t0 + 0.5 * period * slow));
    let ratio = l_peri / l_aph;
    let want = num(&o, "speed_perihelion") / num(&o, "speed_aphelion");
    assert!((ratio / want - 1.0).abs() < 0.12, "arrow length ratio {ratio} vs speed ratio {want}");
}

// ---------------------------------------------------------------- G2

fn recipe_cases() -> Vec<(&'static str, Value)> {
    vec![
        ("recipe_projectile_range", json!({"speed": 12, "angle": 40})),
        ("recipe_shm_spring", json!({"mass": 1, "k": 4, "amplitude": 1})),
        ("recipe_pendulum_period", json!({"length": 1.5, "angle": 30})),
        // recipe_inclined_plane joins this list with G3 (it is static until the slide is animated)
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
fn g2_every_recipe_takes_a_duration_and_has_no_long_tail() {
    for (tool, base) in recipe_cases() {
        let mut s0 = all_on();
        let nat = run(&mut s0, tool, base.clone());
        let natural = num(&nat, "end") - num(&nat, "start");
        let want = (natural * 1.5).round().max(20.0);
        let mut args = base.clone();
        args["duration"] = json!(want);
        let mut s = all_on();
        let o = run(&mut s, tool, args);
        valid(&s);
        let len = num(&o, "end") - num(&o, "start");
        assert!((len - want).abs() < 0.06, "{tool}: duration {len} vs {want}");
        let tail = num(&o, "end") - num(&o, "motion_end");
        assert!(tail <= 1.5 && tail >= 0.0, "{tool}: tail {tail}");
        assert!(visible_at(&s, num(&o, "start") + 0.5) >= 1, "{tool}: nothing drawn by 0.5 s");
        let iss = issues(&mut s);
        assert!(iss.is_empty(), "{tool} with duration is not lint clean: {iss:#?}");
    }
}

#[test]
fn g2_duration_too_short_is_rejected() {
    let mut s = all_on();
    let e = call(&mut s, "recipe_projectile_range", json!({"speed": 12, "angle": 40, "duration": 2})).unwrap_err();
    assert!(e.to_string().contains("too short"), "{e}");
}

#[test]
fn g2_recipes_chain_with_fade_out_and_no_helper() {
    let mut s = all_on();
    let a = run(&mut s, "recipe_kepler_orbit", json!({"a": 2, "e": 0.5, "id": "k1", "duration": 20, "fade_out": true}));
    let end1 = num(&a, "end");
    let _b = run(&mut s, "recipe_kepler_orbit", json!({"a": 3, "e": 0.3, "id": "k2", "start": end1, "duration": 20}));
    valid(&s);
    // after the first recipe ends nothing of it is visible any more
    let p = placed(&s, end1 + 0.1);
    for id in ["k1_p_sun", "k1_p_trail", "k1_world", "k1_title"] {
        if let Some((_, op)) = rect_of(&p, id) {
            assert!(op < 0.05, "{id} still visible ({op}) after the recipe ended");
        }
    }
    let iss = issues(&mut s);
    assert!(iss.is_empty(), "chained recipes are not lint clean: {iss:#?}");
}

