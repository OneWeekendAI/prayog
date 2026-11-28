//! Q1: lints for empty frames mid-fade, lone glyphs and text over curves.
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

#[test]
fn empty_frame_between_beats_is_flagged() {
    let mut s = two_beats(2.2);
    assert!(codes(&mut s).contains(&"empty_frame".to_string()));
    let o = run(&mut s, "lint_scene", json!({}));
    let msg = o.data["issues"].as_array().unwrap().iter().find(|i| i["code"] == "empty_frame").unwrap()["message"].as_str().unwrap().to_string();
    assert!(msg.contains("overlap"), "message gives a fix: {msg}");
}

#[test]
fn overlapping_fades_leave_no_empty_frame() {
    let mut s = two_beats(1.5);
    assert!(!codes(&mut s).contains(&"empty_frame".to_string()));
}

#[test]
fn blank_start_and_end_are_not_empty_frames() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({}));
    text(&mut s, "a", "Only idea", [400, 300]);
    fade(&mut s, "anim_fade_in", "a", 1.0);
    fade(&mut s, "anim_fade_out", "a", 2.0);
    run(&mut s, "scene_settings", json!({"duration": 5.0}));
    assert!(!codes(&mut s).contains(&"empty_frame".to_string()));
}

#[test]
fn a_single_character_alone_on_screen_is_a_lone_glyph() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({}));
    text(&mut s, "x_in", "x", [400, 300]);
    text(&mut s, "rest", "y = 2x + 1", [600, 300]);
    fade(&mut s, "anim_fade_in", "x_in", 0.0);
    fade(&mut s, "anim_fade_in", "rest", 1.5);
    run(&mut s, "scene_settings", json!({"duration": 4.0}));
    let o = run(&mut s, "lint_scene", json!({}));
    let hit = o.data["issues"].as_array().unwrap().iter().find(|i| i["code"] == "lone_glyph").expect("lone_glyph reported").clone();
    assert_eq!(hit["ids"], json!(["x_in"]));
}

#[test]
fn a_point_label_beside_its_figure_is_not_a_lone_glyph() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({}));
    text(&mut s, "pa", "A", [400, 300]);
    text(&mut s, "rest", "Triangle ABC", [600, 300]);
    fade(&mut s, "anim_fade_in", "pa", 0.0);
    fade(&mut s, "anim_fade_in", "rest", 0.0);
    run(&mut s, "scene_settings", json!({"duration": 4.0}));
    assert!(!codes(&mut s).contains(&"lone_glyph".to_string()));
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

#[test]
fn text_on_a_graph_is_flagged() {
    // the line y = x runs through (500, 300), the middle of the axes rect (the label is centred)
    let mut s = plot_with_label([500, 300]);
    let o = run(&mut s, "lint_scene", json!({}));
    let hit = o.data["issues"].as_array().unwrap().iter().find(|i| i["code"] == "text_over_curve").unwrap_or_else(|| panic!("no hit: {:?}", o.data)).clone();
    assert_eq!(hit["ids"], json!(["lab", "f"]));
    assert!(hit["message"].as_str().unwrap().contains("move the text"));
}

#[test]
fn text_clear_of_the_graph_passes() {
    let mut s = plot_with_label([900, 650]);
    assert!(!codes(&mut s).contains(&"text_over_curve".to_string()));
}
