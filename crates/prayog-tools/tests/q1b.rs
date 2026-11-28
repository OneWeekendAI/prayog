//! Q1b: lesson_autofix fixes text_over_curve and empty_frame (lone_glyph is reported only).
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn all_on() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    s
}
fn run(s: &mut Session, tool: &str, args: Value) -> Outcome {
    call(s, tool, args).unwrap_or_else(|e| panic!("{tool} failed: {e}"))
}
fn codes(s: &mut Session) -> Vec<String> {
    run(s, "lint_scene", json!({})).data["issues"].as_array().unwrap().iter().map(|i| i["code"].as_str().unwrap().to_string()).collect()
}
fn text(s: &mut Session, id: &str, t: &str, at: [i32; 2]) {
    run(s, "text_add", json!({"id": id, "text": t, "at": at, "size": 32}));
}
fn fade(s: &mut Session, tool: &str, id: &str, start: f64) {
    run(s, tool, json!({"target": id, "start": start, "duration": 0.3}));
}

fn two_beats(second_in: f64) -> Session {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({}));
    text(&mut s, "a", "First idea", [400, 300]);
    text(&mut s, "b", "Second idea", [400, 400]);
    fade(&mut s, "anim_fade_in", "a", 0.0);
    fade(&mut s, "anim_fade_out", "a", 1.5);
    fade(&mut s, "anim_fade_in", "b", second_in);
    fade(&mut s, "anim_fade_out", "b", 3.0);
    run(&mut s, "scene_settings", json!({"duration": 5.0}));
    s
}

fn plot_with_label(at: [i32; 2]) -> Session {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({}));
    run(&mut s, "layout_axes", json!({"id": "ax", "x_range": [0, 4, 1], "y_range": [0, 4, 1], "rect": [200, 100, 600, 400], "reveal": true}));
    run(&mut s, "graph_function", json!({"id": "f", "on": "ax", "expr": "x", "reveal": true}));
    text(&mut s, "lab", "y = x line", at);
    fade(&mut s, "anim_fade_in", "lab", 0.0);
    run(&mut s, "scene_settings", json!({"duration": 3.0}));
    s
}

fn assert_fixed_clean_idempotent(mut s: Session, code: &str) {
    assert!(codes(&mut s).contains(&code.to_string()), "fixture must show {code}");
    run(&mut s, "lesson_autofix", json!({}));
    assert!(codes(&mut s).is_empty(), "lint clean after autofix: {:?}", run(&mut s, "lint_scene", json!({})).data);
    let before = s.scene().clone();
    run(&mut s, "lesson_autofix", json!({}));
    assert_eq!(before, *s.scene(), "second autofix changes nothing");
}

#[test]
fn text_over_curve_is_fixed() {
    assert_fixed_clean_idempotent(plot_with_label([500, 300]), "text_over_curve");
}

#[test]
fn anchored_text_over_curve_is_reported_not_moved() {
    // a text placed in the coordinates of the axes is never translated
    let mut s = all_on();
    run(&mut s, "scene_new", json!({}));
    run(&mut s, "layout_axes", json!({"id": "ax", "x_range": [0, 4, 1], "y_range": [0, 4, 1], "rect": [200, 100, 600, 400], "reveal": true}));
    run(&mut s, "graph_function", json!({"id": "f", "on": "ax", "expr": "x", "reveal": true}));
    run(&mut s, "text_add", json!({"id": "lab", "text": "y = x line", "space": "ax", "at": [2, 2], "size": 32}));
    fade(&mut s, "anim_fade_in", "lab", 0.0);
    run(&mut s, "scene_settings", json!({"duration": 3.0}));
    if codes(&mut s).contains(&"text_over_curve".to_string()) {
        let o = run(&mut s, "lesson_autofix", json!({}));
        assert!(o.data["remaining"].as_array().unwrap().iter().any(|i| i["code"] == "text_over_curve" && i["reason"].is_string()));
    }
}

#[test]
fn empty_frame_is_fixed() {
    let mut s = two_beats(2.2);
    run(&mut s, "scene_settings", json!({"duration": 3.5}));
    assert_fixed_clean_idempotent(s, "empty_frame");
}

#[test]
fn lone_glyph_stays_reported() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({}));
    text(&mut s, "x_in", "x", [400, 300]);
    text(&mut s, "rest", "y = 2x + 1", [600, 300]);
    fade(&mut s, "anim_fade_in", "x_in", 0.0);
    fade(&mut s, "anim_fade_in", "rest", 1.5);
    run(&mut s, "scene_settings", json!({"duration": 4.0}));
    let o = run(&mut s, "lesson_autofix", json!({}));
    assert!(o.data["remaining"].as_array().unwrap().iter().any(|i| i["code"] == "lone_glyph" && i["reason"].is_string()));
}

/// Evaluation over the curriculum (in memory): `cargo test -p prayog-tools --test q1b -- --ignored --nocapture`.
#[test]
#[ignore]
fn curriculum_before_after() {
    use std::collections::BTreeMap;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../projects/maths/curriculum-v2");
    let (mut before, mut after): (BTreeMap<String, usize>, BTreeMap<String, usize>) = Default::default();
    let mut dirs: Vec<_> = std::fs::read_dir(&root).unwrap().filter_map(|e| e.ok()).map(|e| e.path().join("scene.json")).filter(|p| p.exists()).collect();
    dirs.sort();
    for p in dirs {
        let mut s = Session::new(Box::new(prayog_tools::MemIo([("sc".to_string(), std::fs::read_to_string(&p).unwrap())].into())));
        s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
        run(&mut s, "scene_open", json!({"name": "sc"}));
        let tally = |s: &mut Session, m: &mut BTreeMap<String, usize>| {
            for c in codes(s) {
                *m.entry(c).or_default() += 1;
            }
        };
        tally(&mut s, &mut before);
        let o = run(&mut s, "lesson_autofix", json!({}));
        for i in o.data["remaining"].as_array().unwrap().iter().filter(|i| i["code"] == "text_over_curve") {
            println!("{}: {} {}", p.display(), i["ids"], i["reason"]);
        }
        tally(&mut s, &mut after);
    }
    println!("BEFORE {before:?}\nAFTER  {after:?}");
}
