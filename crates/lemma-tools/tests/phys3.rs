//! Physics phase 3: label/axis clearance, no blank starts, waves, collisions, circular motion, orbits, recipes.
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

// ---------------------------------------------------------------- 3a

#[test]
fn p3a_body_label_clear_of_the_y_axis() {
    let mut s = all_on();
    run(&mut s, "phys_world", json!({"x_max": 10, "y_max": 6}));
    run(&mut s, "phys_body", json!({"id": "blk", "kind": "block", "x": 0, "size": 1.0, "label": "m = 2 kg", "start": 0.2}));
    let sc = scene(&s);
    let cp = Compiled::new(sc);
    let p = placed_at(&cp, 1.5);
    let (lab, _) = rect_of(&p, "blk_label").expect("label placed");
    let world = s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == "world").unwrap().clone();
    let ax = world["rect"][0].as_f64().unwrap();
    assert!(lab.x0 > ax || lab.x1 < ax, "label {:?} straddles the y axis at x = {ax}", (lab.x0, lab.x1));
}

#[test]
fn p3a_moving_body_label_clear_of_the_y_axis_when_it_passes() {
    // a body that starts at x = 0.3 and moves right: the label must never straddle the axis
    let mut s = all_on();
    run(&mut s, "phys_world", json!({"x_max": 10, "y_max": 6, "start": 0.2}));
    run(&mut s, "var_add", json!({"name": "t", "value": 0}));
    run(&mut s, "phys_body", json!({"id": "cart", "kind": "cart", "x": "0.3+2*t", "label": "m = 2 kg", "start": 0.4}));
    run(&mut s, "anim_tween_var", json!({"var": "t", "from": 0, "to": 4, "start": 1.0, "duration": 3, "ease": "linear"}));
    let cp = Compiled::new(scene(&s));
    let ax = s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == "world").unwrap()["rect"][0].as_f64().unwrap();
    let mut t = 0.9;
    while t < 4.0 {
        let p = placed_at(&cp, t);
        if let Some((l, o)) = rect_of(&p, "cart_label") {
            if o > 0.5 {
                assert!(l.x0 > ax - 0.5 || l.x1 < ax + 0.5, "t={t}: label {:?} straddles axis {ax}", (l.x0, l.x1));
            }
        }
        t += 0.1;
    }
}

#[test]
fn p3a_recipes_are_not_blank_at_half_a_second() {
    for (tool, args) in [
        ("recipe_projectile_range", json!({"speed": 20, "angle": 45})),
        ("recipe_shm_spring", json!({"mass": 1, "k": 4, "amplitude": 1})),
        ("recipe_pendulum_period", json!({"length": 2, "angle": 30})),
        ("recipe_inclined_plane", json!({"mass": 2, "angle": 30, "mu": 0.2})),
        ("recipe_newton_second_law", json!({"mass": 2, "force": 10})),
        ("recipe_momentum_collision", json!({"m1": 2, "v1": 3, "m2": 1})),
        ("recipe_circular_motion", json!({"radius": 2, "period": 2})),
        ("recipe_energy_conservation", json!({"mass": 1, "height": 5})),
    ] {
        let mut s = all_on();
        run(&mut s, tool, args);
        // the title, the world axes and more must already be on screen
        let n = visible_at(&s, 0.5);
        assert!(n >= 2, "{tool}: only {n} visible item(s) at 0.5 s");
    }
}

// ---------------------------------------------------------------- 3b waves

fn eval_at(expr: &str, vars: &[(&str, f64)]) -> f64 {
    lemma_core::expr::Expr::parse(expr).unwrap().eval(vars).unwrap()
}
fn wave_scene(args: Value) -> (Session, Outcome) {
    let mut s = all_on();
    run(&mut s, "phys_world", json!({"x_max": 12, "y_min": -4, "y_max": 4, "ground": false, "start": 0.0}));
    let o = run(&mut s, "phys_wave", args);
    valid(&s);
    (s, o)
}

#[test]
fn p3b_travelling_wave_v_equals_f_lambda() {
    for (a, lam, f) in [(1.0, 4.0, 0.5), (0.8, 3.0, 1.0), (1.5, 6.0, 0.25)] {
        let (_, o) = wave_scene(json!({"mode": "travelling", "amplitude": a, "wavelength": lam, "frequency": f}));
        close(num(&o, "speed"), f * lam, 1e-9, "v = f lambda");
        close(num(&o, "period"), 1.0 / f, 1e-9, "T = 1/f");
        close(num(&o, "wave_number"), 2.0 * PI / lam, 1e-5, "k");
        // the crest really moves at v: y(x, t) = y(x - v dt, t - dt)... crest of sin(kx - wt) at x = (pi/2 + w t)/k
        let tr = o.data["time"].as_str().unwrap().to_string();
        let ye = o.data["y_expr"].as_str().unwrap().to_string();
        let (t1, t2) = (0.3, 0.8);
        let xc = |t: f64| (PI / 2.0 + 2.0 * PI * f * t) / (2.0 * PI / lam);
        close(eval_at(&ye, &[("x", xc(t1)), (&tr, t1)]), a, 1e-5, "crest height");
        close((xc(t2) - xc(t1)) / (t2 - t1), f * lam, 1e-9, "crest speed");
        close(eval_at(&ye, &[("x", xc(t2)), (&tr, t2)]), a, 1e-5, "crest height later");
    }
}

#[test]
fn p3b_travelling_particle_moves_only_vertically() {
    let (s, o) = wave_scene(json!({"mode": "travelling", "amplitude": 1, "wavelength": 4, "frequency": 0.5, "particle": 5.0}));
    let obj = s.scene()["objects"].as_array().unwrap().iter().find(|x| x["id"] == "wave_particle").unwrap().clone();
    assert_eq!(obj["x"], "5", "the particle's x is fixed");
    assert!(obj["y"].as_str().unwrap().contains(o.data["time"].as_str().unwrap()), "y follows the time tracker");
    close(num(&o, "particle_max_speed"), 2.0 * PI * 0.5 * 1.0, 1e-5, "max particle speed A w");
}

#[test]
fn p3b_standing_wave_node_spacing_is_half_a_wavelength() {
    for lam in [4.0, 3.0, 2.4] {
        let (_, o) = wave_scene(json!({"mode": "standing", "amplitude": 0.7, "wavelength": lam, "frequency": 0.5}));
        let ye = o.data["y_expr"].as_str().unwrap().to_string();
        let tr = o.data["time"].as_str().unwrap().to_string();
        close(num(&o, "node_spacing"), lam / 2.0, 1e-9, "reported spacing");
        // locate the zeros of y(x, t=0) numerically
        let mut zeros = vec![];
        let (mut prev, dx) = (eval_at(&ye, &[("x", 0.0), (&tr, 0.0)]), 0.001);
        for i in 1..=12000 {
            let x = i as f64 * dx;
            let y = eval_at(&ye, &[("x", x), (&tr, 0.0)]);
            if prev.signum() != y.signum() && prev != 0.0 {
                zeros.push(x - dx / 2.0);
            }
            prev = y;
        }
        assert!(zeros.len() >= 3, "{zeros:?}");
        for w in zeros.windows(2) {
            assert!((w[1] - w[0] - lam / 2.0).abs() < 0.01, "node spacing {} vs {}", w[1] - w[0], lam / 2.0);
        }
        // reported nodes are zeros at every time
        for x in o.data["nodes"].as_array().unwrap() {
            for t in [0.0, 0.37, 1.1] {
                assert!(eval_at(&ye, &[("x", x.as_f64().unwrap()), (&tr, t)]).abs() < 1e-4, "node {x} not still at t={t}");
            }
        }
        // antinodes reach 2A at some time
        for x in o.data["antinodes"].as_array().unwrap() {
            let y = eval_at(&ye, &[("x", x.as_f64().unwrap()), (&tr, 0.0)]).abs();
            close(y, 1.4, 1e-4, "antinode amplitude 2A");
        }
    }
}

#[test]
fn p3b_superposition_is_the_sum_and_all_modes_lint_clean() {
    let (s, o) = wave_scene(json!({"mode": "superposition", "amplitude": 0.8, "wavelength": 4, "frequency": 0.5, "amplitude2": 0.6, "wavelength2": 3, "frequency2": 0.5}));
    let tr = o.data["time"].as_str().unwrap().to_string();
    let find = |id: &str| s.scene()["objects"].as_array().unwrap().iter().find(|x| x["id"] == id).unwrap()["expr"].as_str().unwrap().to_string();
    let (e1, e2, es) = (find("wave_w1"), find("wave_w2"), find("wave_sum"));
    for (x, t) in [(0.4, 0.1), (3.3, 0.9), (7.7, 1.6)] {
        let v = [("x", x), (tr.as_str(), t)];
        close(eval_at(&es, &v), eval_at(&e1, &v) + eval_at(&e2, &v), 1e-9, "sum");
    }
    close(num(&o, "speed2"), 1.5, 1e-9, "v2");
    for args in [
        json!({"mode": "travelling", "amplitude": 1, "wavelength": 4, "frequency": 0.5}),
        json!({"mode": "standing", "amplitude": 1, "wavelength": 4, "frequency": 0.5}),
        json!({"mode": "superposition", "amplitude": 1, "wavelength": 4, "frequency": 0.5}),
    ] {
        let (mut s, _) = wave_scene(args.clone());
        let iss = issues(&mut s);
        assert!(iss.is_empty(), "{args}: {iss:#?}");
    }
}

#[test]
fn p3b_wave_rejects_a_world_that_is_too_short() {
    let mut s = all_on();
    run(&mut s, "phys_world", json!({"x_max": 12, "y_max": 3}));
    assert!(call(&mut s, "phys_wave", json!({"amplitude": 1, "wavelength": 4, "frequency": 0.5})).is_err());
    assert!(call(&mut s, "phys_wave", json!({"amplitude": 1, "wavelength": 4, "frequency": 0, "mode": "travelling"})).is_err());
}
