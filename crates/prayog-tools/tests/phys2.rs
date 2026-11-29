//! Physics phase 2: label clearance, recipes, physics lint, the lesson prompt's tool names.
use prayog_core::{Compiled, Scene};
use prayog_tools::geometry::{placed_at, Placed, Rect};
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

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
fn rect_of(p: &[Placed], id: &str) -> Option<(Rect, f32)> {
    p.iter().find(|x| x.id == id).map(|x| (x.rect, x.opacity))
}
/// Worst overlap area (px^2) between the visible `label` and the visible `body` shape over the whole timeline.
fn worst_overlap(s: &Session, labels: &[&str], body: &str) -> f64 {
    let sc = scene(s);
    let cp = Compiled::new(sc.clone());
    let mut worst = 0.0f64;
    let mut t = 0.0;
    while t <= sc.duration {
        let p = placed_at(&cp, t);
        if let Some((b, bo)) = rect_of(&p, body) {
            for l in labels {
                if let Some((r, lo)) = rect_of(&p, l) {
                    if bo > 0.5 && lo > 0.5 {
                        worst = worst.max(b.intersection_area(&r));
                    }
                }
            }
        }
        t += 0.1;
    }
    worst
}

/// As `worst_overlap` but against the real outline of a (possibly tilted) polygon: grid points of the label box that lie inside it.
fn poly_overlap(s: &Session, labels: &[&str], body: &str) -> f64 {
    let sc = scene(s);
    let cp = Compiled::new(sc.clone());
    let inside = |poly: &[[f32; 2]], x: f64, y: f64| {
        let mut c = false;
        for i in 0..poly.len() {
            let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
            if (a[1] as f64 > y) != (b[1] as f64 > y) && x < (b[0] - a[0]) as f64 * (y - a[1] as f64) / (b[1] - a[1]) as f64 + a[0] as f64 {
                c = !c;
            }
        }
        c
    };
    let mut worst = 0.0f64;
    let mut t = 0.0;
    while t <= sc.duration {
        let poly = prayog_core::frame_compiled(&cp, t).into_iter().find_map(|i| match i {
            prayog_core::Item::Path { id, points, opacity, .. } if id == body && opacity > 0.5 => Some(points),
            _ => None,
        });
        let p = placed_at(&cp, t);
        if let Some(poly) = poly {
            for l in labels {
                if let Some((r, lo)) = rect_of(&p, l) {
                    if lo > 0.5 {
                        let (mut area, mut y) = (0.0, r.y0);
                        while y < r.y1 {
                            let mut x = r.x0;
                            while x < r.x1 {
                                if inside(&poly, x, y) {
                                    area += 4.0;
                                }
                                x += 2.0;
                            }
                            y += 2.0;
                        }
                        worst = worst.max(area);
                    }
                }
            }
        }
        t += 0.1;
    }
    worst
}

#[test]
fn p2a_projectile_vector_labels_clear_of_the_ball() {
    let mut s = all_on();
    run(&mut s, "phys_world", json!({"x_max": 46, "y_max": 12, "start": 0.2}));
    let p = run(&mut s, "phys_projectile", json!({"id": "ball", "speed": 20, "angle": 45, "time_scale": 3.0, "size": 0.9, "show_components": true, "start": 0.9}));
    let (fs, end) = (p.data["flight_starts"].as_f64().unwrap(), p.data["end"].as_f64().unwrap());
    run(&mut s, "phys_vector", json!({"id": "gravity", "body": "ball", "vx": 0, "vy": -9.81, "label": "mg", "scale": 0.1, "start": fs, "until": end - 0.8}));
    valid(&s);
    let w = worst_overlap(&s, &["gravity_label", "ball_v_label"], "ball_shape");
    assert!(w < 1.0, "a vector label overlaps the ball by {w} px^2");
    // range marker and label only appear at landing
    let sc = scene(&s);
    let cp = Compiled::new(sc);
    for id in ["ball_range", "ball_range_lbl"] {
        let before = placed_at(&cp, end - 0.2);
        assert!(rect_of(&before, id).is_none_or(|(_, o)| o < 0.01), "{id} visible before landing");
        let after = placed_at(&cp, end + 0.6);
        assert!(rect_of(&after, id).is_some_and(|(_, o)| o > 0.9), "{id} not visible after landing");
    }
}

#[test]
fn p2a_short_vectors_still_clear_of_a_big_block() {
    let mut s = all_on();
    run(&mut s, "phys_world", json!({"x_max": 10, "y_max": 6}));
    run(&mut s, "phys_body", json!({"id": "blk", "kind": "block", "x": 5, "y": 1.5, "size": 1.6}));
    // tiny arrows in all four directions: the labels must stay outside the block
    for (id, vx, vy) in [("a", 0.0, -0.3), ("b", 0.0, 0.3), ("c", 0.3, 0.0), ("d", -0.3, 0.0)] {
        run(&mut s, "phys_vector", json!({"id": id, "body": "blk", "vx": vx, "vy": vy, "label": "mg", "scale": 1.0, "start": 1.0}));
    }
    let w = worst_overlap(&s, &["a_label", "b_label", "c_label", "d_label"], "blk_shape");
    assert!(w < 1.0, "label overlaps block by {w} px^2");
}

#[test]
fn p2a_free_body_labels_clear_of_the_block() {
    for (m, ang, mu, fa) in [(2.0, 30.0, 0.2, 0.0), (2.0, 0.0, 0.3, 3.0), (5.0, 20.0, 0.9, 0.0), (1.0, 45.0, 0.0, 4.0)] {
        let mut s = all_on();
        run(&mut s, "phys_free_body", json!({"id": "fbd", "mass": m, "angle": ang, "mu": mu, "applied": fa, "components": ang > 0.0}));
        let labels: Vec<String> = ["w", "n", "fa", "f"].iter().map(|k| format!("fbd_{k}_lbl")).collect();
        let l: Vec<&str> = labels.iter().map(String::as_str).collect();
        let w = poly_overlap(&s, &l, "fbd_block");
        assert!(w < 1.0, "m={m} ang={ang} mu={mu} fa={fa}: label overlaps block by {w} px^2");
    }
}

#[test]
fn p2a_sample_lesson_range_caption_after_landing() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../projects/physics/projectile/scene.json");
    let v: Value = serde_json::from_str(&std::fs::read_to_string(root).unwrap()).unwrap();
    let tl = v["timeline"].as_array().unwrap();
    let land = tl.iter().filter(|a| a["tracker"] == "ball_t").map(|a| a["start"].as_f64().unwrap() + a["duration"].as_f64().unwrap()).fold(0.0, f64::max);
    let c4 = tl.iter().find(|a| a["target"] == "c4" && a["action"] == "fade_in").expect("c4 fade in");
    assert!(c4["start"].as_f64().unwrap() >= land - 0.3, "range caption c4 starts at {} before landing {land}", c4["start"]);
}

// ---------------------------------------------------------------- 2b recipes

fn num(o: &Outcome, k: &str) -> f64 {
    o.data[k].as_f64().unwrap_or_else(|| panic!("no number `{k}` in {}", o.data))
}
fn close(a: f64, b: f64, tol: f64, what: &str) {
    assert!((a - b).abs() <= tol * b.abs().max(1.0), "{what}: {a} vs {b}");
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

#[test]
fn p2b_projectile_range() {
    let (_, o) = recipe("recipe_projectile_range", json!({"speed": 20, "angle": 45}));
    let (v, a, g) = (20.0f64, 45f64.to_radians(), 9.81);
    close(num(&o, "range"), v * v * (2.0 * a).sin() / g, 1e-6, "range");
    close(num(&o, "peak_height"), v * v * a.sin().powi(2) / (2.0 * g), 1e-6, "peak");
    close(num(&o, "flight_time"), 2.0 * v * a.sin() / g, 1e-6, "flight");
    recipe("recipe_projectile_range", json!({"speed": 12, "angle": 60, "height": 3, "g": 3.71, "captions": false}));
}

#[test]
fn p2b_shm_spring() {
    let (_, o) = recipe("recipe_shm_spring", json!({"mass": 1, "k": 4, "amplitude": 1}));
    close(num(&o, "period"), 2.0 * PI * (1.0f64 / 4.0).sqrt(), 1e-6, "T");
    close(num(&o, "max_speed"), 2.0, 1e-6, "vmax");
    let (_, o) = recipe("recipe_shm_spring", json!({"mass": 0.5, "k": 20, "amplitude": 0.6, "periods": 4}));
    close(num(&o, "period"), 2.0 * PI * (0.5f64 / 20.0).sqrt(), 1e-6, "T2");
}
const PI: f64 = std::f64::consts::PI;

#[test]
fn p2b_pendulum_period() {
    let (_, o) = recipe("recipe_pendulum_period", json!({"length": 2, "angle": 30}));
    close(num(&o, "period_small_angle"), 2.0 * PI * (2.0f64 / 9.81).sqrt(), 1e-6, "T0");
    let (p, p0) = (num(&o, "period"), num(&o, "period_small_angle"));
    // true period at 30 degrees is about 1.7% above the small-angle value
    assert!(p > p0 * 1.01 && p < p0 * 1.03, "{p} vs {p0}");
    let (_, o) = recipe("recipe_pendulum_period", json!({"length": 1, "angle": 5}));
    close(num(&o, "period"), num(&o, "period_small_angle"), 0.005, "T 5 deg");
}

#[test]
fn p2b_inclined_plane() {
    let (_, o) = recipe("recipe_inclined_plane", json!({"mass": 2, "angle": 30, "mu": 0.2}));
    let (th, g) = (30f64.to_radians(), 9.81);
    close(num(&o, "acceleration").abs(), g * (th.sin() - 0.2 * th.cos()), 1e-6, "a");
    close(num(&o, "normal"), 2.0 * g * th.cos(), 1e-6, "N");
    recipe("recipe_inclined_plane", json!({"mass": 1, "angle": 40}));
}

#[test]
fn p2b_newton_second_law() {
    let (_, o) = recipe("recipe_newton_second_law", json!({"mass": 2, "force": 10}));
    close(num(&o, "acceleration"), 5.0, 1e-9, "a");
    close(num(&o, "velocity"), 10.0, 1e-9, "v");
    close(num(&o, "distance"), 10.0, 1e-9, "s");
    // the force is removed (its arrow fades) before the block stops: the block keeps moving after the arrows are gone
    let (s2, o) = recipe("recipe_newton_second_law", json!({"mass": 2, "force": 10}));
    let (off, end) = (num(&o, "force_removed"), num(&o, "motion_end"));
    assert!(end > off + 1.0, "block must coast after the force is removed: {off} .. {end}");
    let sc = s2.scene();
    let tl = sc["timeline"].as_array().unwrap();
    let fade_end = |t: &str| tl.iter().filter(|a| a["target"] == t && a["action"] == "fade_out").map(|a| a["start"].as_f64().unwrap()).fold(f64::MAX, f64::min);
    assert!(fade_end("n2_force") <= off + 0.01, "F arrow outlives the push");
    assert!(fade_end("n2_acc") <= off + 0.01, "a arrow outlives the push");
    assert!(o.data["end"].as_f64().unwrap() - end <= 1.5, "tail too long: end {} motion_end {end}", o.data["end"]);
    let (_, o) = recipe("recipe_newton_second_law", json!({"mass": 4, "force": 20, "mu": 0.25, "time": 2}));
    close(num(&o, "net_force"), 20.0 - 0.25 * 4.0 * 9.81, 1e-9, "Fnet");
    let mut s = all_on();
    let e = call(&mut s, "recipe_newton_second_law", json!({"mass": 4, "force": 5, "mu": 0.5})).unwrap_err();
    assert!(e.0.contains("friction"), "{}", e.0);
}

#[test]
fn p2b_momentum_collision() {
    let (_, o) = recipe("recipe_momentum_collision", json!({"m1": 2, "v1": 3, "m2": 1, "v2": 0, "kind": "elastic"}));
    close(num(&o, "p_before"), num(&o, "p_after"), 1e-9, "p");
    close(num(&o, "ke_before"), num(&o, "ke_after"), 1e-9, "KE elastic");
    close(num(&o, "v1_after"), 1.0, 1e-9, "u1");
    close(num(&o, "v2_after"), 4.0, 1e-9, "u2");
    let (_, o) = recipe("recipe_momentum_collision", json!({"m1": 2, "v1": 3, "m2": 1, "v2": 0, "kind": "inelastic"}));
    close(num(&o, "p_before"), num(&o, "p_after"), 1e-9, "p inel");
    close(num(&o, "v1_after"), 2.0, 1e-9, "u");
    assert!(num(&o, "ke_after") < num(&o, "ke_before"));
}

#[test]
fn p2b_circular_motion() {
    let (_, o) = recipe("recipe_circular_motion", json!({"radius": 2, "period": 2, "mass": 1.5}));
    let v = 2.0 * PI * 2.0 / 2.0;
    close(num(&o, "speed"), v, 1e-6, "v");
    close(num(&o, "centripetal_acceleration"), v * v / 2.0, 1e-6, "ac");
    close(num(&o, "centripetal_force"), 1.5 * v * v / 2.0, 1e-6, "Fc");
}

#[test]
fn p2b_energy_conservation() {
    let (_, o) = recipe("recipe_energy_conservation", json!({"mass": 1, "height": 5}));
    close(num(&o, "total_energy"), 9.81 * 5.0, 1e-6, "E");
    close(num(&o, "impact_speed"), (2.0f64 * 9.81 * 5.0).sqrt(), 1e-6, "v");
    close(num(&o, "ke_impact"), num(&o, "total_energy"), 1e-6, "KE at ground = E");
    let (_, o) = recipe("recipe_energy_conservation", json!({"mass": 0.5, "height": 2, "v0": 4}));
    close(num(&o, "total_energy"), 0.5 * 9.81 * 2.0 + 0.25 * 16.0, 1e-6, "E thrown");
}

// ---------------------------------------------------------------- 2d physics lint

fn codes(s: &mut Session) -> Vec<String> {
    issues(s).iter().map(|i| i["code"].as_str().unwrap().to_string()).collect()
}
fn has(s: &mut Session, code: &str) -> bool {
    codes(s).iter().any(|c| c == code)
}
fn caption(s: &mut Session, id: &str, text: &str) {
    run(s, "text_caption", json!({"id": id, "text": text}));
    run(s, "anim_fade_in", json!({"target": id, "start": 0.2, "duration": 0.4}));
}
fn world_scene(extra: Value) -> Session {
    let mut s = all_on();
    let mut a = json!({"x_max": 10, "y_max": 5, "start": 0.0});
    for (k, v) in extra.as_object().unwrap() {
        a[k] = v.clone();
    }
    run(&mut s, "phys_world", a);
    s
}

#[test]
fn p2d_missing_units_axes() {
    let mut ok = world_scene(json!({}));
    assert!(!has(&mut ok, "missing_units"), "{:?}", issues(&mut ok));
    let mut bad = world_scene(json!({"axis_labels": false}));
    let iss = issues(&mut bad);
    let m = iss.iter().find(|i| i["code"] == "missing_units").unwrap_or_else(|| panic!("no missing_units in {iss:?}"));
    assert!(m["message"].as_str().unwrap().contains("unit label"), "{m}");
}

#[test]
fn p2d_missing_units_hidden_y_axis() {
    // a world without a y axis needs only the x unit label
    let mut ok = world_scene(json!({"y_axis": false}));
    assert!(!has(&mut ok, "missing_units"), "{:?}", issues(&mut ok));
    let mut bad = world_scene(json!({"y_axis": false, "axis_labels": false}));
    assert!(has(&mut bad, "missing_units"));
}

#[test]
fn p2d_missing_units_values() {
    let mut ok = world_scene(json!({}));
    caption(&mut ok, "c", "The ball moves 12 m at 9.8 m/s, so T = 2π√(L/g) = 2 s.");
    assert!(!has(&mut ok, "missing_units"), "{:?}", issues(&mut ok));
    // captions are prose and not checked, even with bare numbers
    caption(&mut ok, "c2", "The ball moves 12 far, 9.8 each second.");
    assert!(!has(&mut ok, "missing_units"), "{:?}", issues(&mut ok));
    // value labels are checked
    let mut bad = world_scene(json!({}));
    run(&mut bad, "text_add", json!({"id": "c", "text": "The ball moves 12 far, 9.8 each second.", "at": [640, 300]}));
    run(&mut bad, "anim_fade_in", json!({"target": "c", "start": 0.2, "duration": 0.4}));
    let iss = issues(&mut bad);
    let m = iss.iter().find(|i| i["code"] == "missing_units").unwrap_or_else(|| panic!("no missing_units in {iss:?}"));
    assert_eq!(m["ids"], json!(["c"]));
    assert!(m["message"].as_str().unwrap().contains("`12`") && m["message"].as_str().unwrap().contains("`9.8`"), "{m}");
    // a scene with no physics objects is left alone
    let mut plain = all_on();
    caption(&mut plain, "c", "There are 12 apples.");
    assert!(!has(&mut plain, "missing_units"));
}

#[test]
fn p2d_unlabelled_vector() {
    let mut ok = world_scene(json!({}));
    run(&mut ok, "phys_body", json!({"id": "b", "kind": "block", "x": 5, "y": 1, "start": 0.0}));
    run(&mut ok, "phys_vector", json!({"id": "f", "body": "b", "vx": 4, "vy": 0, "label": "F = 4 N", "scale": 0.3, "start": 0.2}));
    assert!(!has(&mut ok, "unlabelled_vector"), "{:?}", issues(&mut ok));
    // a bare arrow on the world
    let mut bad = world_scene(json!({}));
    bad.edit(|d| {
        d.objects_mut().push(json!({"id": "raw", "type": "segment", "on": "world", "from": ["1", "1"], "to": ["3", "2"], "color": "#ff8a65", "width": 4, "arrow": "end"}));
        Ok(())
    })
    .unwrap();
    run(&mut bad, "anim_fade_in", json!({"target": "raw", "start": 0.2, "duration": 0.4}));
    let iss = issues(&mut bad);
    let m = iss.iter().find(|i| i["code"] == "unlabelled_vector").unwrap_or_else(|| panic!("no unlabelled_vector in {iss:?}"));
    assert_eq!(m["ids"], json!(["raw"]));
    // the same arrow with a label next to it is fine
    bad.edit(|d| {
        d.objects_mut().push(json!({"id": "raw_lbl", "type": "text", "text": "F = 3 N", "pos": [0, 0], "size": 22, "align": "left", "on": "world", "at": ["3.2", "2"], "color": "#ff8a65"}));
        Ok(())
    })
    .unwrap();
    run(&mut bad, "anim_fade_in", json!({"target": "raw_lbl", "start": 0.2, "duration": 0.4}));
    assert!(!has(&mut bad, "unlabelled_vector"), "{:?}", issues(&mut bad));
}

#[test]
fn p2d_body_off_world() {
    // stays inside the whole time
    let mut ok = world_scene(json!({}));
    run(&mut ok, "var_add", json!({"name": "t", "value": 0}));
    run(&mut ok, "phys_body", json!({"id": "b", "x": "1+0.8*t", "y": 1, "start": 0.0}));
    run(&mut ok, "anim_tween_var", json!({"var": "t", "from": 0, "to": 10, "duration": 4, "start": 0.5}));
    assert!(!has(&mut ok, "body_off_world"), "{:?}", issues(&mut ok));
    // runs off the right edge (x reaches 13 m in a 10 m world)
    let mut bad = world_scene(json!({}));
    run(&mut bad, "var_add", json!({"name": "t", "value": 0}));
    run(&mut bad, "phys_body", json!({"id": "b", "x": "1+1.2*t", "y": 1, "start": 0.0}));
    run(&mut bad, "anim_tween_var", json!({"var": "t", "from": 0, "to": 10, "duration": 4, "start": 0.5}));
    let iss = issues(&mut bad);
    let m = iss.iter().find(|i| i["code"] == "body_off_world").unwrap_or_else(|| panic!("no body_off_world in {iss:?}"));
    assert_eq!(m["ids"], json!(["b", "world"]));
    assert!(m["message"].as_str().unwrap().contains("right edge"), "{m}");
}

#[test]
fn p2f_storyboard_uses_physics_recipes() {
    let mut s = all_on();
    let beats = json!([
        {"caption": "A push gives the block an acceleration.", "recipe": {"name": "newton_second_law", "args": {"mass": 2, "force": 10}}},
        {"caption": "A ball flies in an arc.", "recipe": {"name": "recipe_projectile_range", "args": {"speed": 20, "angle": 45}}}
    ]);
    run(&mut s, "lesson_storyboard", json!({"title": "Forces and flight", "beats": beats, "pace": 1.2}));
    valid(&s);
    let ids: Vec<String> = s.scene()["objects"].as_array().unwrap().iter().filter_map(|o| o["id"].as_str().map(String::from)).collect();
    assert!(ids.iter().any(|i| i.ends_with("_blk")) && ids.iter().any(|i| i.ends_with("_ball")), "{ids:?}");
    let iss: Vec<Value> = issues(&mut s).into_iter().filter(|i| i["severity"] == "error" || i["code"] == "missing_units").collect();
    assert!(iss.is_empty(), "{iss:#?}");
    // an unknown name lists both sets
    let e = call(&mut all_on(), "lesson_storyboard", json!({"title": "x", "beats": [{"caption": "c.", "recipe": {"name": "nope"}}]})).unwrap_err();
    assert!(e.0.contains("newton_second_law"), "{}", e.0);
}
