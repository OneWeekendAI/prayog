//! Q3e: lesson_autofix shrinks before moving, is time-aware, bounds its moves and keeps captions off curves.
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn all_on() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({"title": "Q3e"})).unwrap();
    s
}
fn run(s: &mut Session, tool: &str, args: Value) -> Outcome {
    call(s, tool, args).unwrap_or_else(|e| panic!("{tool} failed: {e}"))
}
fn codes(s: &mut Session) -> Vec<String> {
    run(s, "lint_scene", json!({})).data["issues"].as_array().unwrap().iter().map(|i| i["code"].as_str().unwrap().to_string()).collect()
}
fn obj(s: &Session, id: &str) -> Value {
    s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == id).unwrap().clone()
}
fn text(s: &mut Session, id: &str, t: &str, at: [i32; 2], size: i32) {
    run(s, "text_add", json!({"id": id, "text": t, "at": at, "size": size}));
    run(s, "anim_fade_in", json!({"target": id, "start": 0.0, "duration": 0.3}));
}
fn idempotent(s: &mut Session) {
    let before = s.scene().clone();
    run(s, "lesson_autofix", json!({}));
    assert_eq!(before, *s.scene(), "second autofix changes nothing");
}
fn shift(o: &Value) -> (f64, f64) {
    let t = &o["transform"]["translate"];
    let num = |v: &Value| v.as_f64().or_else(|| v.as_str().and_then(|x| x.parse().ok())).unwrap_or(0.0);
    (num(&t[0]), num(&t[1]))
}

#[test]
fn wide_text_shrinks_instead_of_wrapping_or_jumping() {
    let mut s = all_on();
    text(&mut s, "w", "The determinant of the matrix equals ad minus bc here", [900, 300], 44);
    assert!(codes(&mut s).contains(&"off_canvas".to_string()));
    run(&mut s, "lesson_autofix", json!({}));
    assert!(codes(&mut s).is_empty(), "{:?}", run(&mut s, "lint_scene", json!({})).data);
    let w = obj(&s, "w");
    let size = w["size"].as_f64().unwrap();
    assert!((0.7 * 44.0 - 0.01..44.0).contains(&size), "shrunk within the floor: {size}");
    assert!(w.get("max_width").is_none_or(|v| v.is_null()), "not wrapped: {w}");
    idempotent(&mut s);
}

#[test]
fn small_overshoot_is_a_minimal_nudge_without_shrinking() {
    let mut s = all_on();
    text(&mut s, "w", "A moderately long line of text", [1050, 300], 32);
    assert!(codes(&mut s).contains(&"off_canvas".to_string()));
    run(&mut s, "lesson_autofix", json!({}));
    assert!(codes(&mut s).is_empty());
    assert_eq!(obj(&s, "w")["size"].as_f64().unwrap(), 32.0);
    let (dx, dy) = shift(&obj(&s, "w"));
    assert!(dx < 0.0 && dx > -200.0 && dy == 0.0, "({dx},{dy})");
    idempotent(&mut s);
}

#[test]
fn moving_text_is_nudged_by_its_whole_motion() {
    let mut s = all_on();
    text(&mut s, "m", "Sliding label", [900, 300], 28);
    run(&mut s, "anim_move", json!({"target": "m", "by": [400, 0], "start": 0.5, "duration": 2.0}));
    run(&mut s, "scene_settings", json!({"duration": 4.0}));
    assert!(codes(&mut s).contains(&"off_canvas".to_string()));
    let o = run(&mut s, "lesson_autofix", json!({}));
    assert!(codes(&mut s).is_empty(), "{:?} {}", run(&mut s, "lint_scene", json!({})).data, o.data);
    idempotent(&mut s);
}

#[test]
fn overlap_picks_the_smallest_displacement() {
    let mut s = all_on();
    text(&mut s, "a", "II", [400, 300], 60);
    text(&mut s, "b", "II", [405, 300], 60);
    assert!(codes(&mut s).contains(&"text_overlap".to_string()));
    run(&mut s, "lesson_autofix", json!({}));
    assert!(codes(&mut s).is_empty());
    let moved: Vec<(f64, f64)> = ["a", "b"].iter().map(|i| shift(&obj(&s, i))).collect();
    let total: f64 = moved.iter().map(|(x, y)| x.abs() + y.abs()).sum();
    assert!(total < 60.0, "narrow glyphs separate sideways by a small step, got {moved:?}");
    idempotent(&mut s);
}

#[test]
fn overlap_beyond_the_bound_is_reported_not_moved() {
    let mut s = all_on();
    text(&mut s, "a", "ABCDEFG", [640, 300], 130);
    text(&mut s, "b", "ABCDEFG", [640, 310], 130);
    let o = run(&mut s, "lesson_autofix", json!({}));
    assert!(o.data["remaining"].as_array().unwrap().iter().any(|i| i["code"] == "text_overlap" && i["reason"].as_str().is_some_and(|r| r.contains("15%"))), "{}", o.data);
    assert!(obj(&s, "a").get("transform").is_none() && obj(&s, "b").get("transform").is_none(), "nothing moved");
}

#[test]
fn texts_never_on_screen_together_are_left_alone() {
    let mut s = all_on();
    run(&mut s, "text_add", json!({"id": "early", "text": "Early idea", "at": [400, 300], "size": 32}));
    run(&mut s, "text_add", json!({"id": "late", "text": "Late idea", "at": [410, 305], "size": 32}));
    run(&mut s, "anim_fade_in", json!({"target": "early", "start": 0.0, "duration": 0.3}));
    run(&mut s, "anim_fade_out", json!({"target": "early", "start": 1.5, "duration": 0.3}));
    run(&mut s, "anim_fade_in", json!({"target": "late", "start": 3.0, "duration": 0.3}));
    run(&mut s, "scene_settings", json!({"duration": 5.0}));
    assert!(!codes(&mut s).contains(&"text_overlap".to_string()));
    run(&mut s, "lesson_autofix", json!({}));
    assert!(obj(&s, "late").get("transform").is_none() && obj(&s, "early").get("transform").is_none());
}

fn plot() -> Session {
    let mut s = all_on();
    run(&mut s, "layout_axes", json!({"id": "ax", "x_range": [0, 4, 1], "y_range": [0, 4, 1], "rect": [200, 100, 600, 400], "reveal": true}));
    run(&mut s, "graph_function", json!({"id": "f", "on": "ax", "expr": "x", "reveal": true}));
    s
}

#[test]
fn caption_over_curve_moves_to_the_other_band() {
    let mut s = plot();
    text(&mut s, "cap", "Wide caption lying over the whole plotted line of the graph here", [640, 160], 32);
    run(&mut s, "object_set", json!({"id": "cap", "fields": {"role": "caption"}}));
    run(&mut s, "scene_settings", json!({"duration": 4.0}));
    assert!(codes(&mut s).contains(&"text_over_curve".to_string()), "{:?}", codes(&mut s));
    run(&mut s, "lesson_autofix", json!({}));
    assert!(!codes(&mut s).contains(&"text_over_curve".to_string()), "{:?}", run(&mut s, "lint_scene", json!({})).data);
    assert!(shift(&obj(&s, "cap")).1 > 250.0, "moved to the bottom band: {}", obj(&s, "cap"));
    idempotent(&mut s);
}

#[test]
fn caption_over_curve_shrinks_the_axes_when_no_band_is_free() {
    let mut s = plot();
    text(&mut s, "cap", "Wide caption lying over the whole plotted line of the graph here", [640, 130], 32);
    run(&mut s, "object_set", json!({"id": "cap", "fields": {"role": "caption"}}));
    text(&mut s, "blk1", "Blocker text across the top of the frame, very wide", [640, 55], 80);
    text(&mut s, "blk2", "Blocker text across the bottom of the frame, very wide indeed here", [640, 590], 32);
    run(&mut s, "scene_settings", json!({"duration": 4.0}));
    assert!(codes(&mut s).contains(&"text_over_curve".to_string()), "{:?}", codes(&mut s));
    let o = run(&mut s, "lesson_autofix", json!({}));
    assert!(!codes(&mut s).contains(&"text_over_curve".to_string()), "{} / {:?}", o.data, run(&mut s, "lint_scene", json!({})).data);
    assert!(obj(&s, "ax")["rect"][3].as_f64().unwrap() < 400.0, "axes shrunk: {}", obj(&s, "ax"));
    idempotent(&mut s);
}
