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
