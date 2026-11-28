//! Q4a: anim_morph_math, the equation morph (one `morph` action; the engine matches the glyphs).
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
fn fail(s: &mut Session, tool: &str, args: Value) -> String {
    call(s, tool, args).err().unwrap_or_else(|| panic!("{tool} should have failed")).0
}
fn morphs(s: &Session) -> Vec<Value> {
    s.scene()["timeline"].as_array().unwrap().iter().filter(|a| a["action"] == "morph").cloned().collect()
}
fn scene_of(s: &Session) -> prayog_core::ir::Scene {
    prayog_core::ir::Scene::from_json(&s.scene().to_string()).unwrap()
}

#[test]
fn morphs_a_math_object_in_place_with_one_action() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"title": "m"}));
    run(&mut s, "text_math", json!({"id": "eq", "tex": "x+3=7", "at": [300, 360], "size": 80, "reveal": true}));
    let o = run(&mut s, "anim_morph_math", json!({"target": "eq", "to_tex": "x=7-3", "path": "arc", "map": {"3": "3"}}));
    assert!(o.summary.contains("morph"), "{}", o.summary);
    let m = morphs(&s);
    assert_eq!(m.len(), 1);
    assert_eq!((m[0]["target"].as_str(), m[0]["to_tex"].as_str(), m[0]["path"].as_str()), (Some("eq"), Some("x=7-3"), Some("arc")));
    assert_eq!(m[0]["duration"], 1.2);
    // the engine shows the new TeX afterwards
    let sc = scene_of(&s);
    let end = m[0]["start"].as_f64().unwrap() + 1.3;
    let dl = prayog_core::motion::frame(&sc, end);
    assert!(dl.iter().all(|i| matches!(i, prayog_core::display::Item::Shape { id, .. } if id == "eq")));
    assert_eq!(dl.len(), 5);
}

#[test]
fn morphs_into_another_math_object_and_chains() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"title": "m"}));
    run(&mut s, "text_math", json!({"id": "a", "tex": "2x+4=10", "at": [300, 300], "size": 70, "reveal": true}));
    run(&mut s, "text_math", json!({"id": "b", "tex": "2x=6", "at": [300, 450], "size": 70}));
    run(&mut s, "anim_morph_math", json!({"target": "a", "to": "b"}));
    run(&mut s, "anim_morph_math", json!({"target": "a", "to_tex": "x=3"}));
    let m = morphs(&s);
    assert_eq!(m.len(), 2);
    assert!(m[1]["start"].as_f64().unwrap() >= m[0]["start"].as_f64().unwrap() + 1.2 - 1e-6, "second morph starts after the first");
}

#[test]
fn errors_are_plain() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"title": "m"}));
    run(&mut s, "text_math", json!({"id": "eq", "tex": "x+3=7", "at": [300, 360], "size": 80, "reveal": true}));
    run(&mut s, "text_add", json!({"id": "t", "text": "hi", "at": [100, 100]}));
    assert!(fail(&mut s, "anim_morph_math", json!({"target": "eq"})).contains("exactly one"));
    assert!(fail(&mut s, "anim_morph_math", json!({"target": "eq", "to_tex": "x", "to": "t"})).contains("exactly one"));
    assert!(fail(&mut s, "anim_morph_math", json!({"target": "t", "to_tex": "x"})).contains("needs a math object"));
    assert!(fail(&mut s, "anim_morph_math", json!({"target": "eq", "to": "t"})).contains("another math object"));
    assert!(fail(&mut s, "anim_morph_math", json!({"target": "eq", "to_tex": "x=\\frac{"})).contains("to_tex"));
    assert!(fail(&mut s, "anim_morph_math", json!({"target": "eq", "to_tex": "x", "path": "zig"})).contains("line or arc"));
    assert!(fail(&mut s, "anim_morph_math", json!({"target": "eq", "to_tex": "x=7-3", "map": {"zzz": "x"}})).contains("matches nothing"));
    assert!(fail(&mut s, "anim_morph_math", json!({"target": "ghost", "to_tex": "x"})).contains("ghost"));
    assert!(morphs(&s).is_empty(), "failed calls leave no action behind");
    let o = run(&mut s, "anim_morph_math", json!({"target": "eq", "to_tex": "x+3=7"}));
    assert!(o.warnings.iter().any(|w| w.contains("nothing moves")), "{:?}", o.warnings);
}

#[test]
fn works_as_a_storyboard_step() {
    let mut s = all_on();
    run(&mut s, "lesson_storyboard", json!({"title": "T", "recap": false, "beats": [
        {"id": "alg", "caption": "Move the three across and flip its sign.", "steps": [
            {"tool": "text_math", "args": {"id": "eq", "tex": "x+3=7", "at": [300, 360], "size": 80, "reveal": true}},
            {"tool": "anim_morph_math", "args": {"target": "eq", "to_tex": "x=7-3", "path": "arc"}, "at": 2.0}
        ]}
    ]}));
    let m = morphs(&s);
    assert_eq!(m.len(), 1);
    assert!(m[0]["tags"].as_array().is_some_and(|t| t.iter().any(|x| x == "alg")), "{:?}", m[0]);
    let cap: Vec<f64> = s.scene()["timeline"].as_array().unwrap().iter().filter(|a| a["target"] == "alg_caption").map(|a| a["start"].as_f64().unwrap() + a["duration"].as_f64().unwrap()).collect();
    let end = m[0]["start"].as_f64().unwrap() + m[0]["duration"].as_f64().unwrap();
    assert!(end <= cap.iter().cloned().fold(0.0, f64::max) + 1e-6, "morph ends inside the beat");
    // retiming keeps the action valid
    run(&mut s, "lesson_retime", json!({"wpm": 60}));
    assert!(!morphs(&s).is_empty());
}

#[test]
fn layout_boxes_of_a_morphing_equation_cover_the_target_tex() {
    // a short start and a long end: the box must reach the end of the long one, before and after the morph is drawn
    let j = json!({"version":"0.1","duration":5,"objects":[{"id":"eq","type":"math","tex":"x","pos":[100,200],"size":64}],
        "timeline":[{"action":"morph","target":"eq","to_tex":"x+3=7-3+10","start":1,"duration":1}]});
    let b = prayog_tools::geometry::object_boxes(&j).unwrap();
    let wide = json!({"version":"0.1","duration":5,"objects":[{"id":"eq","type":"math","tex":"x+3=7-3+10","pos":[100,200],"size":64}],"timeline":[]});
    let w = prayog_tools::geometry::object_boxes(&wide).unwrap();
    assert!(b["eq"].x1 >= w["eq"].x1 - 0.5, "box ends at {} but the target TeX reaches {}", b["eq"].x1, w["eq"].x1);
    let sc = prayog_core::ir::Scene::from_json(&j.to_string()).unwrap();
    let m = prayog_core::math_bbox(&sc, "eq").unwrap();
    assert!(m[2] >= w["eq"].x1 as f32 - 0.5, "math_bbox ends at {}", m[2]);
}
