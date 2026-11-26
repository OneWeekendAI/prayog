//! Physics phase 2: label clearance, recipes, physics lint, the lesson prompt's tool names.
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
        let poly = lemma_core::frame_compiled(&cp, t).into_iter().find_map(|i| match i {
            lemma_core::Item::Path { id, points, opacity, .. } if id == body && opacity > 0.5 => Some(points),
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
        assert!(rect_of(&before, id).map_or(true, |(_, o)| o < 0.01), "{id} visible before landing");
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
