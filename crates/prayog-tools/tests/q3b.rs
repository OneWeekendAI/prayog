//! Q3b: lesson_storyboard keeps pre-built objects and vars, shows them from t=0, persist beats, creator steps reveal.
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
fn ids(s: &Session) -> Vec<String> {
    s.scene()["objects"].as_array().unwrap().iter().map(|o| o["id"].as_str().unwrap().to_string()).collect()
}
fn acts(s: &Session, target: &str, kind: &str) -> Vec<Value> {
    s.scene()["timeline"].as_array().unwrap().iter().filter(|a| a["target"] == target && a["action"] == kind).cloned().collect()
}
fn opacity_at(s: &mut Session, id: &str, t: f64) -> f64 {
    let o = run(s, "object_inspect", json!({"id": id, "t": t}));
    if o.data["drawn"]["visible"] == true { 1.0 } else { 0.0 }
}
fn issues(s: &mut Session) -> Vec<String> {
    run(s, "lint_scene", json!({})).data["issues"].as_array().unwrap().iter().map(|i| i["code"].as_str().unwrap().to_string()).collect()
}

#[test]
fn prebuilt_objects_and_vars_survive_without_append() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"title": "x"}));
    run(&mut s, "var_add", json!({"name": "k", "value": 2}));
    run(&mut s, "shape_circle", json!({"id": "pre", "center": [640, 360], "radius": 60}));
    run(&mut s, "lesson_storyboard", json!({"title": "T", "recap": false, "beats": [{"caption": "A beat with some words in it."}]}));
    assert!(ids(&s).contains(&"pre".to_string()), "pre-built object was dropped");
    assert!(s.scene()["trackers"].get("k").is_some(), "var was dropped");
}

#[test]
fn empty_scene_still_gets_a_fresh_one() {
    let mut s = all_on();
    run(&mut s, "lesson_storyboard", json!({"title": "T", "recap": false, "beats": [{"caption": "Only words are shown here."}]}));
    assert_eq!(s.scene()["title"], "T");
}

#[test]
fn prebuilt_unrevealed_objects_show_from_the_start() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"title": "x"}));
    run(&mut s, "shape_circle", json!({"id": "pre", "center": [640, 360], "radius": 60}));
    run(&mut s, "shape_square", json!({"id": "quiet", "at": [300, 300], "side": 50}));
    run(&mut s, "shape_square", json!({"id": "later", "at": [900, 300], "side": 50}));
    run(&mut s, "lesson_storyboard", json!({"title": "T", "title_card": false, "recap": false, "keep_hidden": ["quiet"], "beats": [
        {"caption": "Now the square appears on the right.", "steps": [{"tool": "anim_fade_in", "args": {"target": "later"}}]}
    ]}));
    assert_eq!(acts(&s, "pre", "fade_in").len(), 1);
    assert_eq!(acts(&s, "pre", "fade_in")[0]["start"].as_f64().unwrap(), 0.0);
    assert_eq!(acts(&s, "later", "fade_in").len(), 1, "a revealed object is not revealed twice");
    assert!(acts(&s, "quiet", "fade_in").is_empty(), "keep_hidden object was shown");
    assert_eq!(opacity_at(&mut s, "pre", 0.0), 1.0);
    // the lint agrees: the opening frame is not blank
    assert!(!issues(&mut s).contains(&"blank_start".to_string()));
}

#[test]
fn reveal_existing_false_leaves_them_hidden() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"title": "x"}));
    run(&mut s, "shape_circle", json!({"id": "pre", "center": [640, 360], "radius": 60}));
    run(&mut s, "lesson_storyboard", json!({"title": "T", "recap": false, "reveal_existing": false, "beats": [{"caption": "Just some words to read."}]}));
    assert!(acts(&s, "pre", "fade_in").is_empty());
}

fn two_beats(persist: Value, recap: bool) -> Value {
    json!({"title": "T", "title_card": false, "recap": recap, "beats": [
        {"id": "a", "caption": "Draw the figure that stays on screen.", "persist": persist, "steps": [
            {"tool": "shape_circle", "args": {"id": "fig", "center": [640, 360], "radius": 80}}]},
        {"id": "b", "caption": "A second beat with only words in it."}
    ]})
}

#[test]
fn persist_keeps_a_beats_objects_on_screen() {
    let mut s = all_on();
    run(&mut s, "lesson_storyboard", two_beats(json!(true), false));
    assert!(acts(&s, "fig", "fade_out").is_empty(), "persisted figure was faded out");
    let end = s.scene()["duration"].as_f64().unwrap();
    assert_eq!(opacity_at(&mut s, "fig", end - 0.01), 1.0, "final frame lost the figure");
}

#[test]
fn without_persist_the_beat_fades_its_objects() {
    let mut s = all_on();
    run(&mut s, "lesson_storyboard", two_beats(json!(false), false));
    assert_eq!(acts(&s, "fig", "fade_out").len(), 1);
}

#[test]
fn storyboard_level_persist_is_the_default_and_a_beat_can_override() {
    let mut s = all_on();
    let mut a = two_beats(json!(false), false);
    a["persist"] = json!(true);
    a["beats"][0].as_object_mut().unwrap().remove("persist");
    run(&mut s, "lesson_storyboard", a);
    assert!(acts(&s, "fig", "fade_out").is_empty());
    let mut s = all_on();
    let mut a = two_beats(json!(false), false);
    a["persist"] = json!(true);
    run(&mut s, "lesson_storyboard", a);
    assert_eq!(acts(&s, "fig", "fade_out").len(), 1);
}

#[test]
fn persisted_objects_clear_before_a_recap() {
    let mut s = all_on();
    run(&mut s, "lesson_storyboard", two_beats(json!(true), true));
    assert_eq!(acts(&s, "fig", "fade_out").len(), 1);
    let rec = s.scene()["timeline"].as_array().unwrap().iter().filter(|a| a["target"] == "recap_head").map(|a| a["start"].as_f64().unwrap()).fold(f64::MAX, f64::min);
    assert!(acts(&s, "fig", "fade_out")[0]["start"].as_f64().unwrap() <= rec);
}

#[test]
fn creator_steps_reveal_by_default_and_can_opt_out() {
    let mut s = all_on();
    run(&mut s, "lesson_storyboard", json!({"title": "T", "title_card": false, "recap": false, "beats": [
        {"id": "a", "caption": "A box and a ghost and a later one.", "steps": [
            {"tool": "shape_rect", "args": {"id": "r1", "at": [300, 300], "width": 100, "height": 60}},
            {"tool": "shape_rect", "args": {"id": "r2", "at": [500, 300], "width": 100, "height": 60, "reveal": false}},
            {"tool": "shape_rect", "args": {"id": "r3", "at": [700, 300], "width": 100, "height": 60}, "at": 0.5},
            {"tool": "anim_draw", "args": {"target": "r3"}, "at": 1.0}
        ]}
    ]}));
    let shown = |s: &Session, id: &str| s.scene()["timeline"].as_array().unwrap().iter().filter(|a| a["target"] == id && (a["action"] == "create" || a["action"] == "fade_in")).count();
    assert_eq!(shown(&s, "r1"), 1);
    assert_eq!(shown(&s, "r2"), 0);
    assert_eq!(shown(&s, "r3"), 1, "an explicit reveal step replaces the automatic one");
}

/// A storyboard the way an older project built it (append dance gone): still sensible.
#[test]
fn an_existing_style_lesson_still_builds_cleanly() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"title": "x"}));
    run(&mut s, "layout_axes", json!({"id": "ax", "x_range": [-3, 3, 1], "y_range": [-3, 3, 1], "rect": [340, 160, 600, 400]}));
    run(&mut s, "lesson_storyboard", json!({"title": "Pre-built axes", "beats": [
        {"id": "one", "caption": "The axes were built before the call.", "steps": [
            {"tool": "graph_function", "args": {"id": "g", "on": "ax", "expr": "x^2"}}]},
        {"id": "two", "caption": "A second beat that only talks."}
    ]}));
    assert!(ids(&s).contains(&"ax".to_string()));
    let l = issues(&mut s);
    assert!(!l.contains(&"blank_start".to_string()) && !l.contains(&"never_revealed".to_string()), "{l:?}");
}
