//! F5c: Taylor GAPS #4 (text-on-text overlap lint), #5 (beat ids), #6 (-0).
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

#[test]
fn gap4_text_math_and_text_value_side_by_side_overlap_is_linted() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({}));
    run(&mut s, "var_add", json!({"name": "err", "value": 0.5}));
    run(&mut s, "text_math", json!({"id": "a", "tex": "|R_n(x)| < 0.1", "at": [300, 300], "size": 32}));
    run(&mut s, "text_value", json!({"id": "b", "template": "for err = {err:.1f}", "at": [400, 300], "size": 32}));
    for id in ["a", "b"] {
        run(&mut s, "anim_fade_in", json!({"target": id, "start": 0.0, "duration": 0.5}));
    }
    let o = run(&mut s, "lint_scene", json!({}));
    let codes: Vec<String> = o.data["issues"].as_array().unwrap().iter().map(|i| i["code"].as_str().unwrap().to_string()).collect();
    assert!(codes.iter().any(|c| c == "text_overlap"), "{codes:?}");
}

#[test]
fn gap5_beat_ids_name_the_beat() {
    let mut s = all_on();
    let o = run(&mut s, "lesson_storyboard", json!({"title": "T", "beats": [
        {"id": "intro", "caption": "First idea here", "steps": [{"tool": "shape_circle", "args": {"id": "c1", "center": [400, 300], "radius": 40}}]},
        {"id": "second", "caption": "Second idea here"},
        {"caption": "Third idea here"}]}));
    assert_eq!(o.data["beats"][0]["id"], "intro");
    assert_eq!(o.data["beats"][1]["id"], "second");
    assert!(o.data["beats"][2]["id"].is_null());
    let l = run(&mut s, "timeline_list", json!({}));
    let txt = l.data.to_string();
    assert!(txt.contains("intro"), "{txt}");
    assert!(run(&mut s, "scene_summary", json!({})).data.to_string().contains("intro_caption") || txt.contains("intro_caption"));
}

#[test]
fn gap5_duplicate_or_bad_beat_id_is_rejected() {
    let mut s = all_on();
    let dup = call(&mut s, "lesson_storyboard", json!({"title": "T", "beats": [{"id": "x", "caption": "One"}, {"id": "x", "caption": "Two"}]}));
    assert!(dup.is_err());
    let bad = call(&mut s, "lesson_storyboard", json!({"title": "T", "beats": [{"id": "1 x", "caption": "One"}]}));
    assert!(bad.is_err());
}

#[test]
fn gap6_cas_evaluate_never_returns_negative_zero() {
    use prayog_tools::tools::{cas::run_cas, legacy::CasArgs};
    for e in ["-0*5", "0*-3", "-0", "-0*i"] {
        let a: CasArgs = serde_json::from_value(json!({"op": "evaluate", "expr": e})).unwrap();
        let o = run_cas(&a).unwrap_or_else(|m| panic!("{e}: {m}"));
        for k in ["value", "re", "im"] {
            if let Some(v) = o.data.get(k).and_then(Value::as_f64) {
                assert!(v.is_sign_positive(), "{e}: {k} = {v:?}");
            }
        }
        assert!(!o.text.contains("-0") || o.text.contains("-0."), "{e}: {}", o.text);
    }
}
