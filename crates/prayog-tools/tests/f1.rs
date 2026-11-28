//! F1: lesson_storyboard steps follow timeline_beat's rule (tier 1 or anim_* tier 2).
use prayog_tools::{call, Session};
use serde_json::{json, Value};

fn all_on() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    s
}

fn lesson(step_tool: &str, args: Value) -> Value {
    json!({"title": "T", "beats": [{"caption": "A dot, then a pulse.", "steps": [
        {"tool": "shape_circle", "args": {"id": "d", "center": [400, 300], "radius": 20, "reveal": true}},
        {"tool": step_tool, "args": args}
    ]}]})
}

#[test]
fn storyboard_accepts_tier2_anim_step() {
    let mut s = all_on();
    call(&mut s, "lesson_storyboard", lesson("anim_pulse", json!({"target": "d"}))).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn storyboard_rejects_tier3_and_lesson_steps() {
    for t in ["recipe_pythagoras", "lesson_autofix"] {
        let mut s = all_on();
        let e = call(&mut s, "lesson_storyboard", lesson(t, json!({}))).err().unwrap_or_else(|| panic!("{t} should fail")).0;
        assert!(e.contains("cannot be a step"), "{t}: {e}");
    }
}
