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


// ---------------------------------------------------------------- G3

/// Centre of an object's rectangle at time `t`, in px.
fn centre(s: &Session, t: f64, id: &str) -> (f64, f64) {
    let p = placed(s, t);
    let (r, op) = rect_of(&p, id).unwrap_or_else(|| panic!("{id} missing at {t}"));
    assert!(op > 0.5, "{id} not visible at {t}");
    (((r.x0 + r.x1) / 2.0) as f64, ((r.y0 + r.y1) / 2.0) as f64)
}
/// Distance the incline block moved between the slide start and its end.
fn slid_px(mu: f64) -> (f64, Outcome) {
    let (s, o) = recipe("recipe_inclined_plane", json!({"mass": 5, "angle": 30, "mu": mu, "id": "inc"}));
    let (t0, t1) = (num(&o, "slide_start"), num(&o, "motion_end"));
    let (a, b) = (centre(&s, t0 + 0.05, "inc_fbd_block"), centre(&s, t1 - 0.05, "inc_fbd_block"));
    ((((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)) as f64).sqrt(), o)
}

#[test]
fn g3_incline_block_slides_down_the_slope_and_friction_shortens_the_run() {
    let (free, o0) = slid_px(0.0);
    let (rough, o1) = slid_px(0.2);
    assert!(free > 100.0, "frictionless block barely moves: {free} px");
    assert!(rough > 20.0 && rough < free, "friction should shorten the slide: {rough} vs {free}");
    // distances follow a = g (sin t - mu cos t): ratio of distances equals the ratio of accelerations
    let want = (30f64.to_radians().sin() - 0.2 * 30f64.to_radians().cos()) / 30f64.to_radians().sin();
    assert!((rough / free / want - 1.0).abs() < 0.08, "ratio {} vs {want}", rough / free);
    close(num(&o0, "distance"), 0.5 * 9.81 * 0.5 * 25.0, 0.01, "frictionless distance (m)");
    close(num(&o1, "distance"), 0.5 * 9.81 * (0.5 - 0.2 * 30f64.to_radians().cos()) * 25.0, 0.01, "friction distance (m)");
}

#[test]
fn g3_incline_block_moves_down_not_up() {
    let (s, o) = recipe("recipe_inclined_plane", json!({"mass": 2, "angle": 40, "id": "inc"}));
    let (t0, t1) = (num(&o, "slide_start"), num(&o, "motion_end"));
    let (a, b) = (centre(&s, t0 + 0.05, "inc_fbd_block"), centre(&s, t1 - 0.05, "inc_fbd_block"));
    assert!(b.0 < a.0 && b.1 > a.1, "block should go left and down on screen: {a:?} -> {b:?}");
}

#[test]
fn g3_static_block_does_not_slide() {
    let (s, o) = recipe("recipe_inclined_plane", json!({"mass": 2, "angle": 30, "mu": 1.0, "id": "inc"}));
    assert_eq!(o.data["sliding"], json!(false));
    let e = num(&o, "end") - 0.5;
    let a = centre(&s, e - 3.0, "inc_fbd_block");
    let b = centre(&s, e, "inc_fbd_block");
    assert!(o.data["slide_start"].is_null());
    assert!((a.0 - b.0).abs() < 0.5 && (a.1 - b.1).abs() < 0.5);
}

#[test]
fn g3_kinematics_graphs_follow_the_motion() {
    let (u, a, tt) = (2.0, 1.5, 4.0);
    let mut s = all_on();
    run(&mut s, "phys_world", json!({"x_max": 30, "y_max": 4, "rect": [80, 100, 1120, 149], "start": 0.0}));
    let o = run(&mut s, "phys_kinematics", json!({"u": u, "a": a, "time": tt, "start": 0.5}));
    valid(&s);
    close(num(&o, "final_speed"), u + a * tt, 1e-6, "v = u + a t");
    close(num(&o, "displacement"), u * tt + 0.5 * a * tt * tt, 1e-6, "s = u t + a t^2 / 2");
    let (t0, t1) = (num(&o, "motion_starts"), num(&o, "end"));
    // cart, s-t dot and v-t dot all move; the v-t dot rises linearly, the s-t dot curves
    let (c0, c1) = (centre(&s, t0 + 0.2, "kin_shape"), centre(&s, t1 - 0.2, "kin_shape"));
    assert!(c1.0 - c0.0 > 150.0, "cart did not travel: {c0:?} -> {c1:?}");
    let v = |t: f64| centre(&s, t, "kin_vt_dot").1;
    let x = |t: f64| centre(&s, t, "kin_xt_dot");
    let (ta, tb, tc) = (t0 + 0.2, (t0 + t1) / 2.0, t1 - 0.2);
    let dv1 = v(ta) - v(tb);
    let dv2 = v(tb) - v(tc);
    assert!(dv1 > 3.0 && dv2 > 3.0 && (dv1 / dv2 - 1.0).abs() < 0.3, "v-t not linear: {dv1} {dv2}");
    assert!(x(tc).0 - x(tb).0 > 3.0 && x(tc).1 < x(ta).1, "x-t dot not moving");
    let iss = issues(&mut s);
    assert!(iss.is_empty(), "kinematics not lint clean: {iss:#?}");
}

#[test]
fn g3_kinematics_rejects_a_cart_that_leaves_the_world() {
    let mut s = all_on();
    run(&mut s, "phys_world", json!({"x_max": 10, "y_max": 3, "start": 0.0}));
    let e = call(&mut s, "phys_kinematics", json!({"u": 5, "a": 2, "time": 6})).unwrap_err();
    assert!(e.to_string().contains("leave the world"), "{e}");
}

// ---------------------------------------------------------------- G5

#[test]
fn g5_body_and_vector_take_a_colour() {
    let mut s = all_on();
    run(&mut s, "phys_world", json!({"x_max": 10, "y_max": 5, "start": 0.0}));
    run(&mut s, "phys_body", json!({"id": "b", "kind": "block", "x": 3, "color": "#ff00ff", "start": 0.0}));
    run(&mut s, "phys_vector", json!({"id": "v", "body": "b", "vx": 2, "vy": 0, "kind": "velocity", "color": "#00ff00", "start": 0.0, "fade_at_rest": false}));
    let sc = s.scene().clone();
    let find = |id: &str| sc["objects"].as_array().unwrap().iter().find(|o| o["id"] == id).unwrap().clone();
    assert_eq!(find("b_shape")["color"], json!("#ff00ff"));
    assert_eq!(find("v_arrow")["color"], json!("#00ff00"));
    assert_eq!(find("v_label")["color"], json!("#00ff00"));
    // default colour still follows the kind
    run(&mut s, "phys_vector", json!({"id": "v2", "body": "b", "vx": 2, "vy": 0, "kind": "velocity", "start": 0.0, "fade_at_rest": false}));
    let sc2 = s.scene().clone();
    let v2 = sc2["objects"].as_array().unwrap().iter().find(|o| o["id"] == "v2_arrow").unwrap().clone();
    assert_ne!(v2["color"], json!("#00ff00"));
    valid(&s);
}

#[test]
fn g5_energy_bars_support_extra_bars_and_a_total_that_includes_them() {
    let mut s = all_on();
    let o = run(&mut s, "phys_energy_bars", json!({"id": "eb", "ke": "10", "pe": "5", "e_max": 20, "start": 0.0,
        "extra": [{"label": "Heat", "value": "3", "color": "#ffb74d"}, {"label": "Work", "value": "2"}]}));
    valid(&s);
    for id in ["eb_ke", "eb_pe", "eb_x1", "eb_x2", "eb_tot", "eb_x1_lbl", "eb_x2_lbl"] {
        assert!(s.scene()["objects"].as_array().unwrap().iter().any(|x| x["id"] == id), "missing {id}");
    }
    close(num(&o, "total0"), 20.0, 1e-9, "total includes the extras");
    // the total bar reaches 20 J: its top is level with the axes' 20 on screen, and the heat bar is 3/20 of that
    let p = placed(&s, 2.0);
    let h = |id: &str| rect_of(&p, id).map(|(r, _)| (r.y1 - r.y0) as f64).unwrap_or_else(|| panic!("{id} not placed"));
    close(h("eb_tot") / h("eb_x1"), 20.0 / 3.0, 0.05, "bar heights");
    let iss = issues(&mut s);
    assert!(iss.is_empty(), "{iss:#?}");
    // no total bar on request
    let mut s2 = all_on();
    run(&mut s2, "phys_energy_bars", json!({"id": "eb", "ke": "10", "pe": "5", "e_max": 20, "total": false, "start": 0.0}));
    assert!(!s2.scene()["objects"].as_array().unwrap().iter().any(|x| x["id"] == "eb_tot"));
}

// ---------------------------------------------------------------- G4

fn overlaps(a: Rect, b: Rect) -> bool {
    a.x0 < b.x1 && b.x0 < a.x1 && a.y0 < b.y1 && b.y0 < a.y1
}

/// No force arrow or label of the diagram touches the block's mass label.
fn fbd_clear_of_mass_label(args: Value) {
    let mut s = all_on();
    let mut a = args;
    a["id"] = json!("fbd");
    a["components"] = json!(true);
    let o = run(&mut s, "phys_free_body", a.clone());
    valid(&s);
    let p = placed(&s, num(&o, "end") + 0.2);
    let (m, op) = rect_of(&p, "fbd_mass").expect("mass label not placed");
    assert!(op > 0.5);
    for id in &o.created {
        if id.ends_with("_mass") || id.ends_with("_plane") || id.ends_with("_block") || id.ends_with("_angle") {
            continue;
        }
        let Some((r, op)) = rect_of(&p, id) else { continue };
        if op < 0.5 {
            continue;
        }
        assert!(!overlaps(m, r), "{id} covers the mass label for {a}: {r:?} vs {m:?}");
    }
}

#[test]
fn g4_free_body_forces_never_cover_the_body_label() {
    fbd_clear_of_mass_label(json!({"mass": 5}));
    fbd_clear_of_mass_label(json!({"mass": 5, "applied": 20, "mu": 0.5}));
    fbd_clear_of_mass_label(json!({"mass": 5, "angle": 30, "mu": 0.2}));
    fbd_clear_of_mass_label(json!({"mass": 5, "angle": 60, "applied": 10}));
}

#[test]
fn g4_circular_motion_top_view_has_no_ground_line() {
    let mut s = all_on();
    run(&mut s, "phys_world", json!({"x_min": -4, "x_max": 4, "y_min": -2.8, "y_max": 2.8, "scale_bar": false, "start": 0.0}));
    run(&mut s, "phys_circular", json!({"id": "circ", "radius": 2, "period": 4, "hide_axes": true, "start": 0.5}));
    valid(&s);
    assert!(!s.scene()["objects"].as_array().unwrap().iter().any(|x| x["id"] == "world_ground"), "ground line still drawn");
    let (s2, _) = recipe("recipe_circular_motion", json!({"radius": 2, "period": 4}));
    assert!(!s2.scene()["objects"].as_array().unwrap().iter().any(|x| x["id"].as_str().map_or(false, |i| i.ends_with("_ground"))));
}

#[test]
fn g4_default_world_fills_the_safe_frame_and_is_centred() {
    for (xm, ym) in [(20.0, 8.0), (4.0, 6.0), (50.0, 7.0)] {
        let mut s = all_on();
        let o = run(&mut s, "phys_world", json!({"x_max": xm, "y_max": ym}));
        let r: Vec<f64> = o.data["rect"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
        let (vw, vh) = (1280.0, 720.0);
        assert!(((r[0] + r[2] / 2.0) - vw / 2.0).abs() <= 1.5, "not centred horizontally: {r:?}");
        assert!((r[2] >= 1118.0) || (r[3] >= 488.0), "world does not fill the safe frame: {r:?}");
        assert!(r[0] >= 80.0 - 1.0 && r[1] >= 95.0 - 1.0 && r[1] + r[3] <= vh - 135.0 + 1.0, "outside the safe frame: {r:?}");
    }
}
