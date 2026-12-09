//! Physics phase 3: label/axis clearance, no blank starts, waves, collisions, circular motion, orbits, recipes.
use prayog_core::{Compiled, Scene};
use prayog_tools::geometry::{placed_at, Placed, Rect};
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

const PI: f64 = std::f64::consts::PI;

fn all_on() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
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
    prayog_core::expr::Expr::parse(expr).unwrap().eval(vars).unwrap()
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

// ---------------------------------------------------------------- 3c collisions

fn coll_scene(args: Value) -> (Session, Outcome) {
    let mut s = all_on();
    run(&mut s, "phys_world", json!({"x_max": 16, "y_max": 4, "rect": [80.0, 150.0, 800.0, 200.0], "start": 0.0}));
    let o = run(&mut s, "phys_collision", args);
    valid(&s);
    (s, o)
}

#[test]
fn p3c_momentum_conserved_for_every_kind() {
    for args in [
        json!({"m1": 2, "v1": 3, "m2": 1, "v2": 0, "kind": "elastic"}),
        json!({"m1": 2, "v1": 3, "m2": 1, "v2": 0, "kind": "inelastic"}),
        json!({"m1": 3, "v1": 2.5, "m2": 1.5, "v2": -1, "kind": "restitution", "e": 0.6}),
        json!({"m1": 1, "v1": 2, "m2": 4, "v2": 0.5, "kind": "elastic"}),
    ] {
        let (_, o) = coll_scene(args.clone());
        let (m1, m2) = (args["m1"].as_f64().unwrap(), args["m2"].as_f64().unwrap());
        let (v1, v2) = (args["v1"].as_f64().unwrap(), args["v2"].as_f64().unwrap());
        close(num(&o, "p_before"), m1 * v1 + m2 * v2, 1e-9, "p before");
        close(num(&o, "p_after"), num(&o, "p_before"), 1e-9, &format!("momentum conserved {args}"));
        // and the motion drawn: velocities taken from the scene expressions before and after the collision
        let tr = o.data["time"].as_str().unwrap().to_string();
        let (va, vb) = (o.data["v1_expr"].as_str().unwrap(), o.data["v2_expr"].as_str().unwrap());
        for t in [0.2, 0.9, 1.4] {
            let p = m1 * eval_at(va, &[(&tr, t)]) + m2 * eval_at(vb, &[(&tr, t)]);
            close(p, m1 * v1 + m2 * v2, 1e-5, "momentum before");
        }
        for t in [1.6, 2.4, 3.2] {
            let p = m1 * eval_at(va, &[(&tr, t)]) + m2 * eval_at(vb, &[(&tr, t)]);
            close(p, m1 * v1 + m2 * v2, 1e-5, "momentum drawn after");
        }
        // the carts never overlap: A's right edge stays left of B's left edge until contact, and they separate or stick afterwards
        let (xa, xb) = (o.data["x1_expr"].as_str().unwrap(), o.data["x2_expr"].as_str().unwrap());
        let (h1, h2) = (0.7 * num(&o, "size1"), 0.7 * num(&o, "size2"));
        let mut t = 0.0;
        while t < 3.3 {
            let gap = eval_at(xb, &[(&tr, t)]) - eval_at(xa, &[(&tr, t)]) - h1 - h2;
            assert!(gap > -1e-3, "carts overlap at t={t}: gap {gap}");
            t += 0.05;
        }
    }
}

#[test]
fn p3c_kinetic_energy_conserved_only_when_elastic() {
    let (_, el) = coll_scene(json!({"m1": 2, "v1": 3, "m2": 1, "v2": 0, "kind": "elastic"}));
    close(num(&el, "ke_after"), num(&el, "ke_before"), 1e-9, "elastic KE");
    close(num(&el, "e_measured"), 1.0, 1e-9, "e = 1");
    // classic result: equal masses swap velocities
    let (_, sw) = coll_scene(json!({"m1": 1.5, "v1": 2, "m2": 1.5, "v2": 0, "kind": "elastic"}));
    close(num(&sw, "v1_after"), 0.0, 1e-9, "A stops");
    close(num(&sw, "v2_after"), 2.0, 1e-9, "B moves off at v");
    let (_, inel) = coll_scene(json!({"m1": 2, "v1": 3, "m2": 1, "v2": 0, "kind": "inelastic"}));
    assert!(num(&inel, "ke_after") < num(&inel, "ke_before") - 1.0, "KE lost");
    close(num(&inel, "v1_after"), 2.0, 1e-9, "common velocity p/(m1+m2)");
    close(num(&inel, "v2_after"), num(&inel, "v1_after"), 1e-12, "stick together");
    // KE lost = 1/2 mu (1 - e^2) dv^2
    let (_, r) = coll_scene(json!({"m1": 2, "v1": 3, "m2": 1, "v2": 0, "kind": "restitution", "e": 0.5}));
    let mu = 2.0 * 1.0 / 3.0;
    close(num(&r, "ke_lost"), 0.5 * mu * (1.0 - 0.25) * 9.0, 1e-9, "KE lost with e = 0.5");
    close(num(&r, "e_measured"), 0.5, 1e-9, "e measured");
    assert!(num(&r, "ke_after") < num(&r, "ke_before"));
}

#[test]
fn p3c_collision_is_lint_clean_and_rejects_bad_input() {
    for (kind, bars) in [("elastic", false), ("inelastic", false), ("elastic", true), ("restitution", true)] {
        let mut s = all_on();
        let rect = if bars { json!([80.0, 150.0, 560.0, 210.0]) } else { json!([80.0, 150.0, 800.0, 200.0]) };
        run(&mut s, "phys_world", json!({"x_max": 16.0, "y_max": if bars { 6.0 } else { 4.0 }, "rect": rect, "start": 0.0}));
        run(&mut s, "phys_collision", json!({"m1": 2, "v1": 3, "m2": 1, "kind": kind, "e": 0.5, "bars": bars}));
        valid(&s);
        let iss = issues(&mut s);
        assert!(iss.is_empty(), "{kind}: {iss:#?}");
    }
    let mut s = all_on();
    run(&mut s, "phys_world", json!({"x_max": 16, "y_max": 4, "rect": [80.0, 150.0, 800.0, 200.0]}));
    assert!(call(&mut s, "phys_collision", json!({"m1": 1, "v1": 1, "m2": 1, "v2": 2})).is_err(), "A slower than B");
    assert!(call(&mut s, "phys_collision", json!({"m1": 1, "v1": 3, "m2": 1, "kind": "restitution"})).is_err(), "needs e");
    assert!(call(&mut s, "phys_collision", json!({"m1": 1, "v1": 3, "m2": 1, "kind": "restitution", "e": 1.5})).is_err());
    assert!(call(&mut s, "phys_collision", json!({"m1": 1, "v1": 30, "m2": 1})).is_err(), "leaves the world");
}

// ---------------------------------------------------------------- 3d circular motion

#[test]
fn p3d_centripetal_acceleration_is_v_squared_over_r() {
    for (r, t) in [(2.0, 2.0), (1.5, 0.8), (3.0, 5.0)] {
        let mut s = all_on();
        run(&mut s, "phys_world", json!({"x_max": 10, "x_min": -10, "y_min": -5, "y_max": 5, "ground": false, "scale_bar": false, "start": 0.0}));
        let o = run(&mut s, "phys_circular", json!({"radius": r, "period": t, "mass": 2, "hide_axes": true}));
        valid(&s);
        let v = num(&o, "speed");
        close(v, 2.0 * PI * r / t, 1e-5, "v = 2 pi r / T");
        close(num(&o, "centripetal_acceleration"), v * v / r, 1e-5, "a = v^2/r");
        close(num(&o, "centripetal_force"), 2.0 * v * v / r, 1e-5, "F = m a");
        // the drawn vectors: |v| and |a| from the scene expressions, v perpendicular to a, a pointing at the centre
        let ph = o.data["phi"].as_str().unwrap();
        for p in [0.0, 0.7, 2.1, 4.0] {
            let vars = [(ph, p)];
            let g = |k: &str| eval_at(o.data[k].as_str().unwrap(), &vars);
            close(g("vx_expr").hypot(g("vy_expr")), v, 1e-5, "|v| drawn");
            close(g("ax_expr").hypot(g("ay_expr")), v * v / r, 1e-5, "|a| drawn");
            assert!((g("vx_expr") * g("ax_expr") + g("vy_expr") * g("ay_expr")).abs() < 1e-6, "v perpendicular to a");
            // acceleration points from the body to the centre (0, 0)
            let (x, y) = (g("x_expr"), g("y_expr"));
            assert!((g("ax_expr") * y - g("ay_expr") * x).abs() < 1e-6 && g("ax_expr") * x + g("ay_expr") * y < 0.0, "a points inward");
        }
        // velocity is the time derivative of the drawn position (phi = 2 pi t / T)
        let w = 2.0 * PI / t;
        let pos = |tt: f64| (eval_at(o.data["x_expr"].as_str().unwrap(), &[(ph, w * tt)]), eval_at(o.data["y_expr"].as_str().unwrap(), &[(ph, w * tt)]));
        let (h, t1) = (1e-5, 0.37);
        let (pa, pb) = (pos(t1 - h), pos(t1 + h));
        let (dx, dy) = ((pb.0 - pa.0) / (2.0 * h), (pb.1 - pa.1) / (2.0 * h));
        close(dx, eval_at(o.data["vx_expr"].as_str().unwrap(), &[(ph, w * t1)]), 1e-4, "dx/dt = vx");
        close(dy, eval_at(o.data["vy_expr"].as_str().unwrap(), &[(ph, w * t1)]), 1e-4, "dy/dt = vy");
        // period: one revolution takes T = 2 pi r / v
        close(num(&o, "period"), 2.0 * PI * r / v, 1e-5, "T = 2 pi r / v");
        let iss = issues(&mut s);
        assert!(iss.is_empty(), "{iss:#?}");
    }
}

#[test]
fn p3d_circular_rejects_a_circle_outside_the_world() {
    let mut s = all_on();
    run(&mut s, "phys_world", json!({"x_max": 4, "y_max": 4}));
    assert!(call(&mut s, "phys_circular", json!({"radius": 3, "period": 2})).is_err());
}

// ---------------------------------------------------------------- 3e orbits

fn orbit_scene(args: Value) -> (Session, Outcome) {
    let mut s = all_on();
    run(&mut s, "phys_world", json!({"x_min": -8, "x_max": 8, "y_min": -5, "y_max": 5, "ground": false, "scale_bar": false, "start": 0.0}));
    let o = run(&mut s, "phys_orbit", args);
    valid(&s);
    (s, o)
}

#[test]
fn p3e_energy_drift_below_a_tenth_of_a_percent_over_three_orbits() {
    for (a, e) in [(3.0, 0.0), (3.0, 0.3), (3.5, 0.6), (2.5, 0.8)] {
        let (_, o) = orbit_scene(json!({"a": a, "e": e, "orbits": 3}));
        let drift = num(&o, "energy_drift");
        assert!(drift < 1e-3, "a={a} e={e}: energy drift {drift}");
        assert!(num(&o, "angular_momentum_drift") < 1e-3);
        assert!(num(&o, "max_ellipse_error") < 1e-3, "the RK4 path is the ellipse");
        // vis-viva at perihelion and aphelion
        let gm = num(&o, "gm");
        close(0.5 * num(&o, "speed_perihelion").powi(2) - gm / num(&o, "perihelion"), -gm / (2.0 * a), 1e-6, "vis-viva peri");
        close(0.5 * num(&o, "speed_aphelion").powi(2) - gm / num(&o, "aphelion"), -gm / (2.0 * a), 1e-6, "vis-viva aph");
    }
}

#[test]
fn p3e_kepler_third_law_t_squared_over_a_cubed() {
    let mut ratios = vec![];
    for (a, e) in [(1.0, 0.1), (2.0, 0.4), (3.0, 0.2), (3.9, 0.3)] {
        let (_, o) = orbit_scene(json!({"a": a, "e": e, "orbits": 1}));
        let r = num(&o, "t2_over_a3");
        close(r, 4.0 * PI * PI / num(&o, "gm"), 0.01, &format!("T^2/a^3 at a={a}"));
        close(num(&o, "period"), num(&o, "period_kepler"), 0.01, "T vs 2 pi sqrt(a^3/GM)");
        ratios.push(r);
    }
    let (lo, hi) = (ratios.iter().cloned().fold(f64::MAX, f64::min), ratios.iter().cloned().fold(f64::MIN, f64::max));
    assert!(hi / lo < 1.01, "T^2/a^3 not constant: {ratios:?}");
    // a different central mass changes the constant, not the law
    let (_, o) = orbit_scene(json!({"a": 3, "e": 0.2, "orbits": 1, "gm": 100}));
    close(num(&o, "t2_over_a3"), 4.0 * PI * PI / 100.0, 0.01, "GM = 100");
}

#[test]
fn p3e_equal_areas_in_equal_times_and_fast_at_perihelion() {
    let (s, o) = orbit_scene(json!({"a": 3.5, "e": 0.6, "orbits": 1, "wedges": 3}));
    let areas: Vec<f64> = o.data["wedge_areas"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    assert_eq!(areas.len(), 3);
    for w in &areas {
        close(*w, areas[0], 0.01, "equal areas");
    }
    // the analytic sector area (polyline wedge slightly under-counts the arc): total area / period * dt
    let (a, e) = (3.5f64, 0.6f64);
    let (b, t, dt) = (a * (1.0 - e * e).sqrt(), num(&o, "period"), num(&o, "wedge_duration"));
    close(areas[0], PI * a * b * dt / t, 0.01, "areal velocity = pi a b / T");
    // equal steps of E take longer at aphelion: the keyframe durations follow (1 - e cos E)
    let tl = s.scene()["timeline"].as_array().unwrap().clone();
    let tw: Vec<f64> = tl.iter().filter(|x| x["tracker"] == "orbit_E").map(|x| x["duration"].as_f64().unwrap()).collect();
    let (first, mid) = (tw[0], tw[tw.len() / 2]);
    close(mid / first, (1.0 + e) / (1.0 - e), 0.05, "slow at aphelion, fast at perihelion");
}

#[test]
fn p3e_orbit_lint_clean_and_input_checks() {
    let mut s = all_on();
    run(&mut s, "phys_world", json!({"x_min": -8, "x_max": 8, "y_min": -5, "y_max": 5, "ground": false, "scale_bar": false, "start": 0.0}));
    run(&mut s, "phys_orbit", json!({"a": 3.5, "e": 0.5, "orbits": 2, "wedges": 2}));
    let iss = issues(&mut s);
    assert!(iss.is_empty(), "{iss:#?}");
    assert!(call(&mut s, "phys_orbit", json!({"id": "o2", "a": 9, "e": 0.1})).is_err(), "does not fit");
    assert!(call(&mut s, "phys_orbit", json!({"id": "o3", "a": 3, "e": 1.0})).is_err(), "unbound");
    assert!(call(&mut s, "phys_orbit", json!({"id": "o4", "a": 3, "e": 0.2, "wedges": 9})).is_err());
    // phase 3 added exactly four tools to the physics toolset
    let names: Vec<&str> = prayog_tools::registry().iter().filter(|t| t.toolset == "physics").map(|t| t.name).collect();
    for want in ["phys_wave", "phys_collision", "phys_circular", "phys_orbit"] {
        assert!(names.contains(&want), "{want}");
    }
    // 12 after phase 3, plus phys_kinematics (phase 5d, G3) and phys_free_fall (phase 0e)
    assert!(names.contains(&"phys_kinematics"));
    // plus phys_solve (N1, phase 1c)
    assert!(names.contains(&"phys_solve"));
    // plus phys_rays (N2)
    assert!(names.contains(&"phys_rays"));
    // plus phys_circuit (N4)
    assert!(names.contains(&"phys_circuit"));
    // plus phys_particles (N3)
    assert!(names.contains(&"phys_particles"));
    // plus phys_fluid (N10)
    assert!(names.contains(&"phys_fluid"));
    // plus phys_lever (N9)
    assert!(names.contains(&"phys_lever"));
    // plus phys_sky (N8)
    assert!(names.contains(&"phys_sky"));
    // plus phys_field (N6)
    assert!(names.contains(&"phys_field"));
    // plus phys_lens and phys_doppler (3e), phys_rotation (3f)
    assert!(names.contains(&"phys_rotation"));
    assert!(names.contains(&"phys_lens") && names.contains(&"phys_doppler"));
    // plus phys_bfield (N7)
    assert!(names.contains(&"phys_bfield"));
    // plus phys_induction (3c)
    assert!(names.contains(&"phys_induction"));
    // plus phys_gas (3d)
    assert!(names.contains(&"phys_gas"));
    assert!(names.contains(&"phys_wavefield"));
    assert!(names.contains(&"phys_quantum"));
    assert!(names.contains(&"phys_spacetime"));
    // plus phys_coupled (4d-1)
    assert!(names.contains(&"phys_coupled"));
    // plus phys_fourier and phys_maxwell
    assert!(names.contains(&"phys_fourier") && names.contains(&"phys_maxwell"));
    // plus F1: phys_relative, phys_pulley, phys_vcircle, phys_work, phys_cm
    // plus phys_collision2d, phys_angmom
    // plus F3: phys_beats, phys_waveoptics, phys_sound, phys_prism, phys_polarisation
    // plus F4: phys_bernoulli, phys_heatengine, phys_kinetic, phys_entropy, phys_heat
    // plus F5: phys_electrostatics, phys_gauss, phys_capacitor, phys_rl, phys_lc
    // plus F6: phys_photoelectric, phys_bohr, phys_debroglie, phys_uncertainty, phys_nuclear
    // plus F5 (EM waves): phys_emwave, phys_biot, phys_ac
    assert!(names.contains(&"phys_photoelectric"));
    assert!(names.contains(&"phys_bohr"));
    assert!(names.contains(&"phys_debroglie"));
    assert!(names.contains(&"phys_uncertainty"));
    assert!(names.contains(&"phys_nuclear"));
    assert!(names.contains(&"phys_emwave"));
    assert!(names.contains(&"phys_biot"));
    assert!(names.contains(&"phys_ac"));
    // plus special relativity: phys_relativity
    assert!(names.contains(&"phys_relativity"));
    // plus astronomy: phys_astro; semiconductors and logic: phys_semiconductor
    assert!(names.contains(&"phys_semiconductor"));
    assert!(names.contains(&"phys_astro"));
    assert_eq!(names.len(), 67);
}

// ---------------------------------------------------------------- 3f recipes

#[test]
fn p3f_wave_recipes_lint_clean_with_key_numbers() {
    let (_, o) = recipe("recipe_wave_superposition", json!({"amplitude": 1, "wavelength": 4, "frequency": 0.5}));
    close(num(&o, "speed1"), 2.0, 1e-9, "v1");
    close(num(&o, "speed2"), 1.5, 1e-9, "v2");
    close(num(&o, "max_sum_amplitude"), 2.0, 1e-9, "max sum");
    let (_, o) = recipe("recipe_standing_wave", json!({"amplitude": 1, "wavelength": 4, "frequency": 0.5}));
    close(num(&o, "speed"), 2.0, 1e-9, "v");
    close(num(&o, "node_spacing"), 2.0, 1e-9, "node spacing");
    recipe("recipe_standing_wave", json!({"amplitude": 0.6, "wavelength": 2.5, "frequency": 2, "captions": false}));
}

#[test]
fn p3f_elastic_collision_recipe_conserves_p_and_ke() {
    for (m1, v1, m2, v2) in [(2.0, 3.0, 1.0, 0.0), (1.0, 4.0, 3.0, 0.0), (1.5, 2.0, 1.5, -1.0)] {
        let (_, o) = recipe("recipe_elastic_collision", json!({"m1": m1, "v1": v1, "m2": m2, "v2": v2}));
        close(num(&o, "p_after"), num(&o, "p_before"), 1e-6, "p");
        close(num(&o, "ke_after"), num(&o, "ke_before"), 1e-6, "KE");
        close(m1 * num(&o, "v1_after") + m2 * num(&o, "v2_after"), m1 * v1 + m2 * v2, 1e-6, "p from velocities");
    }
}

#[test]
fn p3f_kepler_recipe_numbers() {
    let (_, o) = recipe("recipe_kepler_orbit", json!({"a": 3, "e": 0.5}));
    close(num(&o, "period"), 2.0 * PI * (27.0f64 / (4.0 * PI * PI)).sqrt(), 0.01, "T");
    close(num(&o, "t2_over_a3"), 1.0, 0.01, "T^2/a^3 = 1 for GM = 4 pi^2");
    assert!(num(&o, "energy_drift") < 1e-3);
    let w = o.data["wedge_areas"].as_array().unwrap();
    assert_eq!(w.len(), 3);
    recipe("recipe_kepler_orbit", json!({"a": 2, "e": 0.0, "wedges": 0, "orbits": 1}));
}

#[test]
fn p3f_recipes_usable_in_a_storyboard() {
    let mut s = all_on();
    let beats = json!([
        {"caption": "Two waves meet and add.", "recipe": {"name": "wave_superposition", "args": {"amplitude": 1, "wavelength": 4, "frequency": 0.5}}},
        {"caption": "A planet follows an ellipse.", "recipe": {"name": "kepler_orbit", "args": {"a": 3, "e": 0.4}}}
    ]);
    run(&mut s, "lesson_storyboard", json!({"title": "Waves and orbits", "beats": beats, "pace": 1.2}));
    valid(&s);
    let ids: Vec<String> = s.scene()["objects"].as_array().unwrap().iter().filter_map(|o| o["id"].as_str().map(String::from)).collect();
    assert!(ids.iter().any(|i| i.ends_with("_w_sum")) && ids.iter().any(|i| i.ends_with("_p_trail")), "{ids:?}");
}

#[test]
fn p3f_new_recipes_not_blank_at_half_a_second() {
    for (tool, args) in [
        ("recipe_wave_superposition", json!({"amplitude": 1, "wavelength": 4, "frequency": 0.5})),
        ("recipe_standing_wave", json!({"amplitude": 1, "wavelength": 4, "frequency": 0.5})),
        ("recipe_elastic_collision", json!({"m1": 2, "v1": 3, "m2": 1})),
        ("recipe_kepler_orbit", json!({"a": 3, "e": 0.5})),
    ] {
        let mut s = all_on();
        run(&mut s, tool, args);
        let n = visible_at(&s, 0.5);
        assert!(n >= 2, "{tool}: only {n} visible item(s) at 0.5 s");
    }
}
