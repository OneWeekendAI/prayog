//! Q2c: the five fixed-layout recipes (angle sum, circle area, Pythagoras, limit, derivative slope) fill the frame,
//! keep their captions clear of the content, and lint clean with default and variant arguments.
use prayog_core::Compiled;
use prayog_tools::geometry::{placed_at, Rect};
use prayog_tools::scene::find_object;
use prayog_tools::{call, Session};
use serde_json::{json, Value};

fn all_on() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    s
}

fn cases() -> Vec<(&'static str, Value)> {
    vec![
        ("angle_sum_triangle", json!({})),
        ("angle_sum_triangle", json!({"alpha": 35, "beta": 85})),
        ("angle_sum_triangle", json!({"alpha": 30, "beta": 40})),
        ("area_of_circle", json!({})),
        ("area_of_circle", json!({"slices": 12})),
        ("area_of_circle", json!({"slices": 24})),
        ("pythagoras", json!({})),
        ("pythagoras", json!({"a": 5, "b": 12})),
        ("pythagoras", json!({"a": 2, "b": 3})),
        ("limit_approach", json!({})),
        ("limit_approach", json!({"f": "sin(x)/x", "a": 0, "x_range": [-6, 6]})),
        ("limit_approach", json!({"f": "(x^2-4)/(x-2)", "a": 2})),
        ("derivative_slope", json!({})),
        ("derivative_slope", json!({"f": "x^3/6", "x_range": [-3, 3], "x0": 0.5})),
        ("derivative_slope", json!({"f": "x^2", "x_range": [-3, 3]})),
    ]
}

fn build(name: &str, args: &Value) -> Session {
    let mut s = all_on();
    call(&mut s, "scene_new", json!({"title": "R"})).unwrap();
    call(&mut s, &format!("recipe_{name}"), args.clone()).unwrap_or_else(|e| panic!("{name} {args}: {e}"));
    s
}

fn is_chrome(scene: &Value, id: &str) -> bool {
    find_object(scene, id).is_some_and(|o| o["type"] == "text" && matches!(o["role"].as_str(), Some("caption") | Some("title")))
}

/// Share of the safe area (canvas inset 5% each side) covered by the bounding box of everything drawn except
/// captions and the title, at time `t`.
fn fill_at(cp: &Compiled, scene: &Value, t: f64) -> f64 {
    let (vw, vh) = (scene["viewport"]["w"].as_f64().unwrap(), scene["viewport"]["h"].as_f64().unwrap());
    let mut r: Option<Rect> = None;
    for p in placed_at(cp, t).iter().filter(|p| p.opacity > 0.05 && !p.id.is_empty() && !is_chrome(scene, &p.id)) {
        r = Some(r.map_or(p.rect, |u| u.union(&p.rect)));
    }
    r.map_or(0.0, |r| r.area() / (0.9 * vw * 0.9 * vh))
}

fn key_frame_fill(s: &Session) -> (f64, f64) {
    let cp = Compiled::new(s.typed().unwrap());
    let scene = s.scene();
    let dur = scene["duration"].as_f64().unwrap();
    let mut best: f64 = 0.0;
    let mut t = 1.0;
    while t < dur {
        best = best.max(fill_at(&cp, scene, t));
        t += 0.5;
    }
    (best, fill_at(&cp, scene, dur - 1.0))
}

/// Every case is built once; all three checks run on it and every failure is reported.
#[test]
fn recipes_fill_the_frame_keep_captions_clear_and_lint_clean() {
    let only = std::env::var("Q2C_ONLY").unwrap_or_default();
    let mut bad: Vec<String> = vec![];
    for (name, args) in cases() {
        if !only.is_empty() && !only.contains(name) {
            continue;
        }
        let mut s = build(name, &args);
        // fill: best frame and the last frame before the end hold
        let (best, end) = key_frame_fill(&s);
        println!("FILL {name} {args}: best {best:.2} end {end:.2}");
        if best < 0.6 || end < 0.6 {
            bad.push(format!("{name} {args}: content fills {best:.2} (best frame) / {end:.2} (end) of the safe area, need 0.6"));
        }
        // captions clear of the content at every sampled time
        let cp = Compiled::new(s.typed().unwrap());
        let scene = s.scene().clone();
        let dur = scene["duration"].as_f64().unwrap();
        let mut t = 0.0;
        'times: while t < dur {
            let placed = placed_at(&cp, t);
            for c in placed.iter().filter(|p| p.opacity > 0.05 && find_object(&scene, &p.id).is_some_and(|o| o["role"] == "caption")) {
                for p in placed.iter().filter(|p| p.opacity > 0.05 && !p.id.is_empty() && p.id != c.id && !is_chrome(&scene, &p.id)) {
                    if c.rect.intersection_area(&p.rect) > 0.0 {
                        bad.push(format!("{name} {args} at {t:.1}s: caption {:?} overlaps `{}` {:?}", c.rect, p.id, p.rect));
                        break 'times;
                    }
                }
            }
            t += 0.25;
        }
        // the whole-scene lint (composition, dead time, empty frame, lone glyph, text over curve ...) is clean
        let lint = call(&mut s, "lint_scene", json!({})).unwrap();
        if lint.data["clean"] != true {
            bad.push(format!("{name} {args}: lint {}", lint.data["issues"]));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
