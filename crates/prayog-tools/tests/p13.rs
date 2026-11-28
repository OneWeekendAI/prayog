//! Pacing pass: no blank first frame (`blank_start`), dead time (`dead_time`), `append` storyboards,
//! hideable beat titles, one caption for repeated captions.
use prayog_core::{frame, Item, Scene};
use prayog_tools::scene::{action_kind, action_span, action_target, arr, find_object, obj_id};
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
fn codes(s: &mut Session) -> Vec<String> {
    run(s, "lint_scene", json!({})).data["issues"].as_array().unwrap().iter().map(|i| i["code"].as_str().unwrap().to_string()).collect()
}
fn visible_at(s: &Session, t: f64, min_opacity: f32) -> bool {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    frame(&sc, t).into_iter().any(|i| matches!(i, Item::Text { opacity, .. } if opacity >= min_opacity))
}
fn beat(caption: &str, steps: Value) -> Value {
    json!({"caption": caption, "steps": steps})
}
fn dot(id: &str) -> Value {
    json!({"tool": "shape_circle", "args": {"id": id, "center": [640, 300], "radius": 40}})
}
fn show(id: &str) -> Value {
    json!({"tool": "anim_fade_in", "args": {"target": id}})
}
fn hide(id: &str) -> Value {
    json!({"tool": "anim_fade_out", "args": {"target": id}})
}

// ---------------------------------------------------------------- 1. blank first frame

#[test]
fn storyboard_title_card_is_on_screen_at_t0() {
    let mut s = all_on();
    run(&mut s, "lesson_storyboard", json!({"title": "Slopes", "beats": [beat("Rise over run.", json!([dot("a"), show("a")]))]}));
    assert!(visible_at(&s, 0.0, 0.6), "title card must be visible at t=0");
    assert!(!codes(&mut s).contains(&"blank_start".to_string()));
}

#[test]
fn storyboard_without_card_starts_on_content() {
    let mut s = all_on();
    run(&mut s, "lesson_storyboard", json!({"title": "Slopes", "title_card": false, "recap": false, "beats": [beat("Rise over run.", json!([dot("a"), show("a")]))]}));
    assert!(visible_at(&s, 0.0, 0.6));
    assert!(!codes(&mut s).contains(&"blank_start".to_string()));
}

#[test]
fn lint_flags_a_blank_start_and_autofix_shows_the_first_reveal_at_t0() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({}));
    run(&mut s, "text_add", json!({"id": "a", "text": "Hello", "at": [640, 300]}));
    run(&mut s, "text_add", json!({"id": "b", "text": "World", "at": [640, 400]}));
    run(&mut s, "anim_fade_in", json!({"target": "a", "start": 0.5, "duration": 0.6}));
    run(&mut s, "anim_fade_in", json!({"target": "b", "start": 1.5, "duration": 0.6}));
    assert!(codes(&mut s).contains(&"blank_start".to_string()));
    let o = run(&mut s, "lesson_autofix", json!({}));
    assert!(o.data["fixed"].as_array().unwrap().iter().any(|f| f["code"] == "blank_start"), "{:?}", o.data);
    assert!(!codes(&mut s).contains(&"blank_start".to_string()));
    // the first reveal now starts at 0 (a fade that is on its way in is not a blank start)
    // the later reveal kept its place relative to the first one
    let tl = arr(s.scene(), "timeline");
    let start_of = |t: &str| tl.iter().filter(|a| action_target(a) == Some(t)).map(|a| action_span(a).0).fold(f64::MAX, f64::min);
    assert!(start_of("a") < 1e-9 && (start_of("b") - 1.0).abs() < 1e-6, "{} {}", start_of("a"), start_of("b"));
}

// ---------------------------------------------------------------- 2. dead time

fn gap_scene() -> Session {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({}));
    run(&mut s, "text_add", json!({"id": "a", "text": "One", "at": [640, 200]}));
    run(&mut s, "text_add", json!({"id": "b", "text": "Two", "at": [640, 400]}));
    run(&mut s, "anim_fade_in", json!({"target": "a", "start": 0.0, "duration": 0.0}));
    run(&mut s, "anim_fade_in", json!({"target": "b", "start": 6.0, "duration": 0.5}));
    run(&mut s, "anim_fade_out", json!({"target": "b", "start": 7.0, "duration": 0.5}));
    s
}

#[test]
fn lint_reports_dead_time_with_its_interval() {
    let mut s = gap_scene();
    let issues = run(&mut s, "lint_scene", json!({})).data["issues"].clone();
    let dead: Vec<&Value> = issues.as_array().unwrap().iter().filter(|i| i["code"] == "dead_time").collect();
    assert_eq!(dead.len(), 1, "{issues}");
    let m = dead[0]["message"].as_str().unwrap();
    assert!(m.contains("0.2s to 6.0s"), "{m}");
}

#[test]
fn autofix_closes_dead_time_to_under_a_second() {
    let mut s = gap_scene();
    run(&mut s, "lesson_autofix", json!({}));
    assert!(!codes(&mut s).contains(&"dead_time".to_string()));
    let tl = arr(s.scene(), "timeline");
    let b_in = tl.iter().filter(|a| action_target(a) == Some("b") && action_kind(a) == "fade_in").map(|a| action_span(a).0).fold(f64::MAX, f64::min);
    assert!((b_in - 1.0).abs() < 1e-6, "b now appears at {b_in}");
}

#[test]
fn a_gap_inside_the_final_hold_is_not_dead_time_and_a_caption_being_read_is_not_a_gap() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({}));
    run(&mut s, "text_add", json!({"id": "a", "text": "One", "at": [640, 200]}));
    run(&mut s, "anim_fade_in", json!({"target": "a", "start": 0.0, "duration": 0.5}));
    // a caption read for 4 s with nothing else moving
    run(&mut s, "timeline_beat", json!({"caption": "This caption takes about four seconds to read out loud, slowly.", "start": 0.0}));
    run(&mut s, "scene_settings", json!({"duration": 7.0}));
    assert!(!codes(&mut s).contains(&"dead_time".to_string()), "{:?}", run(&mut s, "lint_scene", json!({})).data);
}

#[test]
fn retime_closes_the_gaps_it_leaves_between_beats() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({}));
    run(&mut s, "timeline_beat", json!({"caption": "Short one.", "start": 0.0}));
    run(&mut s, "timeline_beat", json!({"caption": "Short two.", "start": 12.0}));
    assert!(codes(&mut s).contains(&"dead_time".to_string()));
    run(&mut s, "lesson_retime", json!({"wpm": 130}));
    assert!(!codes(&mut s).contains(&"dead_time".to_string()), "{:?}", run(&mut s, "lint_scene", json!({})).data);
    assert!(s.scene()["duration"].as_f64().unwrap() < 9.0);
}

#[test]
fn slow_retime_pace_does_not_leave_dead_time_the_lint_still_sees() {
    // a slow pace used to stretch the hold after each caption's reading time; the lint reads at 15 chars/s, so it saw dead time
    let mut s = all_on();
    run(&mut s, "scene_new", json!({}));
    for (i, t) in [0.0, 6.0, 12.0, 18.0].iter().enumerate() {
        run(&mut s, "timeline_beat", json!({"caption": format!("Beat number {i} says a fairly long sentence here."), "start": t}));
    }
    run(&mut s, "lesson_retime", json!({"wpm": 60}));
    assert!(prayog_tools::tools::lint::dead_gaps(s.scene()).is_empty(), "{:?}", prayog_tools::tools::lint::dead_gaps(s.scene()));
    // captions still stay up for at least their reading time
    let sc = s.scene().clone();
    let tl = arr(&sc, "timeline");
    for o in arr(&sc, "objects").iter().filter(|o| o.get("role").and_then(Value::as_str) == Some("caption")) {
        let id = obj_id(o);
        let st = tl.iter().filter(|a| action_target(a) == Some(id) && action_kind(a) == "fade_in").map(|a| action_span(a).0).fold(f64::MAX, f64::min);
        let en = tl.iter().filter(|a| action_target(a) == Some(id) && action_kind(a) == "fade_out").map(|a| action_span(a).0).fold(0.0, f64::max);
        let need = o["text"].as_str().unwrap().chars().count() as f64 / 15.0;
        assert!(en - st >= need, "caption {id} shown {} s, needs {need}", en - st);
    }
}

#[test]
fn storyboard_beats_hand_over_within_a_third_of_a_second() {
    let mut s = all_on();
    run(&mut s, "lesson_storyboard", json!({"title": "T", "recap": false, "beats": [
        beat("First idea here.", json!([dot("a"), show("a")])),
        beat("Second idea here.", json!([dot("b"), show("b")])),
        beat("Third idea here.", json!([dot("c"), show("c")])),
    ]}));
    let sc = s.scene().clone();
    let tl = arr(&sc, "timeline");
    let mut caps: Vec<(f64, f64)> = vec![]; // (fade in start, fade out end)
    for o in arr(&sc, "objects").iter().filter(|o| o.get("role").and_then(Value::as_str) == Some("caption")) {
        let id = obj_id(o);
        let inn = tl.iter().filter(|a| action_target(a) == Some(id) && action_kind(a) == "fade_in").map(|a| action_span(a).0).fold(f64::MAX, f64::min);
        let out = tl.iter().filter(|a| action_target(a) == Some(id) && action_kind(a) == "fade_out").map(|a| action_span(a).1).fold(0.0, f64::max);
        caps.push((inn, out));
    }
    caps.sort_by(|x, y| x.0.total_cmp(&y.0));
    assert_eq!(caps.len(), 3);
    for w in caps.windows(2) {
        assert!(w[1].0 - w[0].1 <= 0.3 + 1e-9, "empty caption gap {:.2}s", w[1].0 - w[0].1);
    }
    assert!(!codes(&mut s).contains(&"dead_time".to_string()));
}

// ---------------------------------------------------------------- 3. append

#[test]
fn storyboard_keeps_existing_objects_by_default() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({}));
    run(&mut s, "text_add", json!({"id": "mark", "text": "old", "at": [100, 100]}));
    run(&mut s, "lesson_storyboard", json!({"title": "T", "beats": [beat("Hi there.", json!([]))]}));
    // Q3b: the old behaviour (reset unless append) is gone; pre-built objects stay
    assert!(has(&s, "mark"));
}

#[test]
fn append_adds_after_the_current_end_and_beats_use_earlier_objects() {
    let mut s = all_on();
    run(&mut s, "lesson_storyboard", json!({"title": "Part one", "recap": false, "beats": [beat("Here is a dot.", json!([dot("keep"), show("keep")]))]}));
    let end_before = run(&mut s, "timeline_list", json!({})).data["end"].as_f64().unwrap();
    let n_before = arr(s.scene(), "objects").len();
    let o = run(&mut s, "lesson_storyboard", json!({"title": "Part two", "append": true, "beats": [
        // uses an object made BEFORE this call, and makes one for the next beat
        beat("Now the dot goes away.", json!([hide("keep"), dot("new1"), show("new1")])),
        // uses an object made by the earlier beat of THIS call
        beat("And the new one goes too.", json!([hide("new1")])),
    ]}));
    assert!(has(&s, "keep") && has(&s, "card_title") && has(&s, "new1"));
    assert!(arr(s.scene(), "objects").len() > n_before);
    assert!(!has(&s, "recap_head"), "append defaults to no recap");
    let b = o.data["beats"].as_array().unwrap();
    assert!(b[0]["start"].as_f64().unwrap() >= end_before - 1e-6, "{:?}", b[0]);
    assert!(b[1]["start"].as_f64().unwrap() >= b[0]["end"].as_f64().unwrap() - 1e-6);
    // a second append works too (ids stay unique) and `start` is honoured
    let o = run(&mut s, "lesson_storyboard", json!({"title": "Part three", "append": true, "start": 40.0, "beats": [beat("A last thought here.", json!([]))]}));
    assert!((o.data["beats"][0]["start"].as_f64().unwrap() - 40.0).abs() < 1e-6);
    assert!(!codes(&mut s).contains(&"never_revealed".to_string()));
}

// ---------------------------------------------------------------- 4. titles

#[test]
fn beat_titles_can_be_hidden_and_nothing_says_intro() {
    let mut s = all_on();
    run(&mut s, "lesson_storyboard", json!({"title": "T", "recap": false, "beats": [
        {"caption": "Shown by default.", "steps": [dot("a"), show("a")]},
        {"caption": "Hidden here.", "title": false, "steps": [dot("b"), show("b")]},
        {"caption": "Own words.", "title": "My heading", "steps": [dot("c"), show("c")]},
    ]}));
    assert!(has(&s, "l1_title") && !has(&s, "l2_title") && has(&s, "l3_title"));
    assert_eq!(find_object(s.scene(), "l3_title").unwrap()["text"], "My heading");
    for o in arr(s.scene(), "objects") {
        assert!(!o.get("text").and_then(Value::as_str).is_some_and(|t| t.contains("Intro")), "{o}");
    }
}

#[test]
fn show_titles_false_hides_every_default_heading_but_not_an_explicit_one() {
    let mut s = all_on();
    run(&mut s, "lesson_storyboard", json!({"title": "T", "recap": false, "show_titles": false, "beats": [
        {"caption": "No heading.", "steps": [dot("a"), show("a")]},
        {"caption": "Words only.", "steps": []},
        {"caption": "Explicit one.", "title": "Kept", "steps": [dot("b"), show("b")]},
        {"caption": "Slope of a curve.", "recipe": {"name": "derivative_slope"}},
    ]}));
    assert!(!has(&s, "l1_title") && !has(&s, "l2_title") && has(&s, "l3_title"));
    // the recipe beat got no heading either: no text equals its caption except the caption itself
    let n = arr(s.scene(), "objects").iter().filter(|o| o.get("role").and_then(Value::as_str) != Some("caption") && o.get("text").and_then(Value::as_str).is_some_and(|t| t.trim_end_matches('.') == "Slope of a curve")).count();
    assert_eq!(n, 0, "recipe heading shown");
}

// ---------------------------------------------------------------- 5. repeated captions

#[test]
fn the_same_caption_in_consecutive_beats_stays_on_screen() {
    let mut s = all_on();
    run(&mut s, "lesson_storyboard", json!({"title": "T", "recap": false, "beats": [
        beat("Watch the dot closely.", json!([dot("a"), show("a")])),
        beat("Watch the dot closely.", json!([hide("a"), dot("b"), show("b")])),
        beat("Something else now.", json!([hide("b")])),
    ]}));
    let sc = s.scene().clone();
    let tl = arr(&sc, "timeline");
    let caps: Vec<&Value> = arr(&sc, "objects").iter().filter(|o| o["text"] == "Watch the dot closely.").collect();
    assert_eq!(caps.len(), 1, "one caption object for both beats");
    let id = obj_id(caps[0]);
    let acts: Vec<&Value> = tl.iter().filter(|a| action_target(a) == Some(id)).collect();
    assert_eq!(acts.iter().filter(|a| action_kind(a) == "fade_in").count(), 1);
    assert_eq!(acts.iter().filter(|a| action_kind(a) == "fade_out").count(), 1);
    // it stays until the second beat is over: past the start of the third caption's beat minus the fade
    let out = acts.iter().find(|a| action_kind(a) == "fade_out").map(|a| action_span(a).0).unwrap();
    let third = arr(&sc, "objects").iter().find(|o| o["text"] == "Something else now.").map(obj_id).unwrap();
    let third_in = tl.iter().find(|a| action_target(a) == Some(third) && action_kind(a) == "fade_in").map(|a| action_span(a).0).unwrap();
    assert!(third_in - out <= 0.5 + 1e-9 && out > 4.0, "fade out at {out}, next caption at {third_in}");
    let c = codes(&mut s);
    assert!(!c.contains(&"caption_too_short".to_string()) && !c.contains(&"text_overlap".to_string()), "{c:?}");
}
