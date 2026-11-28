//! M5 T3b: lint and autofix measure `math` objects by their real typeset box.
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
fn codes(s: &mut Session) -> Vec<(String, Vec<String>)> {
    let l = run(s, "lint_scene", json!({})).data;
    l["issues"].as_array().unwrap().iter().map(|i| (i["code"].as_str().unwrap().to_string(), i["ids"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect())).collect()
}

#[test]
fn off_canvas_math_is_reported_and_autofix_pulls_it_back() {
    let mut s = all_on();
    run(&mut s, "text_math", json!({"id": "m", "tex": "\\int_0^1 x^2\\,dx = \\frac{1}{3}", "at": [1200, 360], "size": 60, "align": "left"}));
    run(&mut s, "anim_fade_in", json!({"target": "m", "start": 0.0}));
    let c = codes(&mut s);
    assert!(c.iter().any(|(k, ids)| k == "off_canvas" && ids == &vec!["m".to_string()]), "{c:?}");
    let o = run(&mut s, "lesson_autofix", json!({}));
    assert_eq!(o.data["clean"], json!(true), "{}", o.data);
    assert!(codes(&mut s).is_empty());
}

#[test]
fn math_inside_the_canvas_is_clean() {
    let mut s = all_on();
    run(&mut s, "text_math", json!({"id": "m", "tex": "\\frac{a+b}{c}", "at": [640, 360], "size": 60, "align": "center"}));
    run(&mut s, "anim_fade_in", json!({"target": "m", "start": 0.0}));
    assert!(codes(&mut s).is_empty());
}

#[test]
fn math_overlapping_text_is_reported_and_separated() {
    let mut s = all_on();
    run(&mut s, "text_math", json!({"id": "m", "tex": "\\frac{x^2+1}{x-1}", "at": [640, 360], "size": 80, "align": "center"}));
    run(&mut s, "text_add", json!({"id": "t", "text": "overlapping label", "at": [600, 360], "size": 30}));
    run(&mut s, "anim_fade_in", json!({"target": "m", "start": 0.0}));
    run(&mut s, "anim_fade_in", json!({"target": "t", "start": 0.0}));
    let c = codes(&mut s);
    assert!(c.iter().any(|(k, ids)| k == "text_overlap" && ids.contains(&"m".to_string()) && ids.contains(&"t".to_string())), "{c:?}");
    let o = run(&mut s, "lesson_autofix", json!({}));
    assert_eq!(o.data["clean"], json!(true), "{}", o.data);
}

#[test]
fn clear_math_and_text_are_not_flagged() {
    let mut s = all_on();
    run(&mut s, "text_math", json!({"id": "m", "tex": "e^{i\\pi}+1=0", "at": [640, 360], "size": 70, "align": "center"}));
    run(&mut s, "text_add", json!({"id": "t", "text": "Euler", "at": [640, 120], "size": 30, "align": "center"}));
    run(&mut s, "anim_fade_in", json!({"target": "m", "start": 0.0}));
    run(&mut s, "anim_fade_in", json!({"target": "t", "start": 0.0}));
    assert!(codes(&mut s).is_empty());
}
