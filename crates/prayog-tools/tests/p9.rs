//! FTC end-to-end gap fixes: storyboard recap/title_card options, recipe beat caption, group delete,
//! autofix anchoring, sequential equation reveal.
use prayog_core::{frame, Item, Scene};
use prayog_tools::scene::{arr, find_object};
use prayog_tools::tools::output::cues;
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
fn has(s: &Session, id: &str) -> bool {
    find_object(s.scene(), id).is_some()
}
fn n_objects(s: &Session) -> usize {
    arr(s.scene(), "objects").len()
}

// ---------------------------------------------------------------- gap 1

#[test]
fn storyboard_recap_and_title_card_are_optional() {
    let beats = json!([{"caption": "Slope is rise over run.", "steps": [{"tool": "text_add", "args": {"id": "t1", "text": "m = dy/dx", "at": [640, 300]}}, {"tool": "anim_fade_in", "args": {"target": "t1"}}]}]);
    let mut s = all_on();
    run(&mut s, "lesson_storyboard", json!({"title": "T", "beats": beats}));
    assert!(has(&s, "recap_head") && has(&s, "card_title"), "defaults keep the card and the recap");

    let mut s = all_on();
    let o = run(&mut s, "lesson_storyboard", json!({"title": "T", "beats": beats, "recap": false}));
    assert!(!has(&s, "recap_head") && !has(&s, "recap_list") && has(&s, "card_title"));
    assert!(o.data["beats"].as_array().unwrap().iter().all(|b| b["kind"] != "recap"));

    let mut s = all_on();
    run(&mut s, "lesson_storyboard", json!({"title": "T", "beats": beats, "recap": false, "title_card": false}));
    assert!(!has(&s, "card_title") && !has(&s, "recap_head"));
    // the first beat starts at once
    let first = arr(s.scene(), "timeline").iter().filter_map(|a| a["start"].as_f64()).fold(f64::MAX, f64::min);
    assert!(first < 0.01, "first action at {first}");
    // more beats can follow
    run(&mut s, "timeline_beat", json!({"caption": "And then more."}));
    assert!(run(&mut s, "lint_scene", json!({})).data["issues"].as_array().unwrap().iter().all(|i| i["code"] != "never_revealed"));
}

// ---------------------------------------------------------------- gap 2

#[test]
fn deleting_a_group_deletes_its_children_in_one_undo_step() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({}));
    run(&mut s, "text_list", json!({"items": ["one", "two"], "at": [200, 200], "id": "ls"}));
    run(&mut s, "text_equation", json!({"parts": ["a", "=", "b"], "at": [600, 300], "id": "eq"}));
    run(&mut s, "text_add", json!({"id": "keep", "text": "stay", "at": [100, 100]}));
    let before = n_objects(&s);
    let o = run(&mut s, "object_delete", json!({"ids": ["ls", "eq"]}));
    for id in ["ls", "ls_i0", "ls_i1", "eq", "eq.p0", "eq.p1", "eq.p2"] {
        assert!(!has(&s, id), "{id} should be gone");
        assert!(o.data["deleted"].as_array().unwrap().iter().any(|d| d == id), "{id} reported: {}", o.data);
    }
    assert!(has(&s, "keep"));
    run(&mut s, "undo", json!({}));
    assert_eq!(n_objects(&s), before, "one undo restores the group and every child");
    assert!(has(&s, "ls_i1") && has(&s, "eq.p2"));
    // opt out
    let o = run(&mut s, "object_delete", json!({"ids": ["ls"], "keep_children": true}));
    assert!(has(&s, "ls_i0") && !has(&s, "ls"), "{}", o.summary);
}

// ---------------------------------------------------------------- gap 3

#[test]
fn recipe_beat_keeps_its_caption() {
    let cap = "The signed area settles at one point five.";
    let mut s = all_on();
    run(
        &mut s,
        "lesson_storyboard",
        json!({"title": "T", "beats": [
            {"caption": cap, "title": "Area", "recipe": {"name": "riemann_convergence", "args": {"f": "0.5*x^2-2*x+1", "interval": [1, 4], "n_steps": [4, 8]}}}
        ]}),
    );
    let texts: Vec<String> = cues(s.scene()).into_iter().map(|c| c.2).collect();
    assert!(texts.iter().any(|t| t.contains(cap)), "beat caption is a WebVTT cue: {texts:?}");
    let cap_obj = arr(s.scene(), "objects").iter().find(|o| o["text"] == cap).expect("caption object").clone();
    assert_eq!(cap_obj["role"], "caption");
    let lint = run(&mut s, "lint_scene", json!({})).data;
    assert!(lint["issues"].as_array().unwrap().iter().all(|i| i["code"] != "near_empty_frame"), "{lint}");
}

// ---------------------------------------------------------------- gap 4

#[test]
fn autofix_does_not_move_variable_driven_polygons() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({}));
    run(&mut s, "var_add", json!({"name": "X", "value": 3.5}));
    run(&mut s, "layout_axes", json!({"id": "ax", "x_range": [0, 4, 1], "y_range": [0, 4, 1], "rect": [700, 100, 560, 400], "reveal": true}));
    run(&mut s, "shape_polygon", json!({"id": "tri", "points": [["X", "1"], ["X + 1.5", "1"], ["X + 1.5", "2"]], "space": "ax", "reveal": true}));
    let before = find_object(s.scene(), "tri").unwrap().clone();
    let lint = run(&mut s, "lint_scene", json!({})).data;
    assert!(lint["issues"].as_array().unwrap().iter().any(|i| i["code"] == "off_canvas" && i["ids"][0] == "tri"), "precondition: {lint}");
    let o = run(&mut s, "lesson_autofix", json!({}));
    assert_eq!(find_object(s.scene(), "tri").unwrap(), &before, "polygon untouched");
    let rem = o.data["remaining"].as_array().unwrap();
    let it = rem.iter().find(|i| i["ids"][0] == "tri").unwrap_or_else(|| panic!("tri remains: {}", o.data));
    assert!(it["reason"].as_str().unwrap().contains("variable"), "{it}");
}

// ---------------------------------------------------------------- gap 6

fn shown_texts(sc: &Scene, t: f64, prefix: &str) -> Vec<(String, Option<u32>)> {
    frame(sc, t)
        .into_iter()
        .filter_map(|i| match i {
            Item::Text { id, text, shown, opacity, .. } if id.starts_with(prefix) && opacity > 0.0 => Some((text, shown)),
            _ => None,
        })
        .collect()
}

#[test]
fn equation_draw_reveals_parts_left_to_right() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({}));
    run(&mut s, "text_equation", json!({"parts": ["A(x)", "=", "integral", "f(t) dt"], "at": [640, 300], "id": "eq"}));
    run(&mut s, "anim_draw", json!({"target": "eq", "start": 0, "duration": 4}));
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    let mut max_parts = 0;
    for k in 1..40 {
        let t = 4.0 * k as f64 / 40.0;
        let v = shown_texts(&sc, t, "eq.");
        // a clean prefix: every part but the last one visible is complete, later parts are not drawn at all
        for (i, (text, shown)) in v.iter().enumerate() {
            if i + 1 < v.len() {
                assert!(shown.is_none_or(|n| n as usize >= text.chars().count()), "t={t}: part {i} `{text}` still typing while a later part shows: {v:?}");
            }
        }
        max_parts = max_parts.max(v.len());
    }
    assert_eq!(max_parts, 4, "all parts are shown by the end");
    let end = shown_texts(&sc, 4.5, "eq.");
    assert_eq!(end.len(), 4);
    assert!(end.iter().all(|(t, sh)| sh.is_none_or(|n| n as usize >= t.chars().count())), "{end:?}");
    // a later fade-out of the group still works
    run(&mut s, "anim_fade_out", json!({"target": "eq", "start": 6}));
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert_eq!(shown_texts(&sc, 5.0, "eq.").len(), 4);
    assert!(shown_texts(&sc, 7.0, "eq.").is_empty());
    assert!(run(&mut s, "lint_scene", json!({})).data["issues"].as_array().unwrap().iter().all(|i| i["code"] != "never_revealed"));
}
