//! V1b: the 2.5D style through the tools (creators' `style`, `style_set`, `anim_style`, `anim_recolor prop`).
use prayog_tools::scene::find_object;
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn all_on() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    run(&mut s, "scene_new", json!({"title": "T"}));
    run(&mut s, "shape_polygon", json!({"id": "sq", "points": [[100, 100], [300, 100], [300, 250], [100, 250]], "space": "canvas", "style": {"fill": "a"}}));
    s
}
fn run(s: &mut Session, tool: &str, args: Value) -> Outcome {
    call(s, tool, args).unwrap_or_else(|e| panic!("{tool} failed: {e}"))
}
fn fail(s: &mut Session, tool: &str, args: Value) -> String {
    call(s, tool, args).err().unwrap_or_else(|| panic!("{tool} should have failed")).0
}
fn style(s: &Session, id: &str) -> Value {
    find_object(s.scene(), id).unwrap().get("style").cloned().unwrap_or(Value::Null)
}

#[test]
fn creators_accept_a_preset_string_or_an_object() {
    let mut s = all_on();
    run(&mut s, "shape_polygon", json!({"id": "p1", "points": [[0, 0], [50, 0], [50, 50]], "space": "canvas", "style": "raised"}));
    assert_eq!(style(&s, "p1"), json!({"preset": "raised"}));
    run(&mut s, "shape_polygon", json!({"id": "p2", "points": [[0, 0], [50, 0], [50, 50]], "space": "canvas", "style": {"fill": "b", "extrude": {"depth": 20}, "shadow": {"color": "accent"}}}));
    assert_eq!(style(&s, "p2"), json!({"extrude": {"depth": 20}, "shadow": {"color": "#ffd166"}}));
    s.typed().unwrap();
}

#[test]
fn style_set_merges_clears_and_explains_mistakes() {
    let mut s = all_on();
    run(&mut s, "style_set", json!({"ids": ["sq"], "style": "extruded"}));
    run(&mut s, "style_set", json!({"ids": ["sq"], "style": {"shadow": {"dy": 20}, "corner_radius": 8}}));
    assert_eq!(style(&s, "sq"), json!({"preset": "extruded", "shadow": {"dy": 20}, "corner_radius": 8}));
    run(&mut s, "style_set", json!({"ids": ["sq"], "style": {"shadow": null, "corner_radius": null}}));
    assert_eq!(style(&s, "sq"), json!({"preset": "extruded"}));
    run(&mut s, "style_set", json!({"ids": ["sq"], "style": "none"}));
    assert_eq!(style(&s, "sq"), Value::Null);
    // mistakes name the near match
    let e = fail(&mut s, "style_set", json!({"ids": ["sq"], "style": "extrudd"}));
    assert!(e.contains("did you mean `extruded`"), "{e}");
    let e = fail(&mut s, "style_set", json!({"ids": ["sq"], "style": {"shadow": {"blurr": 3}}}));
    assert!(e.contains("did you mean `blur`"), "{e}");
    let e = fail(&mut s, "style_set", json!({"ids": ["sq"], "style": {"shaddow": {}}}));
    assert!(e.contains("did you mean `shadow`"), "{e}");
    let e = fail(&mut s, "style_set", json!({"ids": ["sqq"], "style": "soft"}));
    assert!(e.contains("did you mean: sq"), "{e}");
    let e = fail(&mut s, "style_set", json!({"ids": ["sq"], "style": {"shadow": {"opacity": 3}}}));
    assert!(e.contains("between 0 and 1"), "{e}");
    s.typed().unwrap();
}

#[test]
fn style_set_warns_when_the_kind_cannot_show_it() {
    let mut s = all_on();
    run(&mut s, "shape_segment", json!({"id": "sg", "from": [0, 0], "to": [100, 100], "space": "canvas"}));
    let o = run(&mut s, "style_set", json!({"ids": ["sg"], "style": {"extrude": {"depth": 10}}}));
    assert!(o.warnings.iter().any(|w| w.contains("only shows a drop shadow")), "{:?}", o.warnings);
}

#[test]
fn animating_style_values_and_colours() {
    let mut s = all_on();
    run(&mut s, "style_set", json!({"ids": ["sq"], "style": {"preset": "raised", "border": {"color": "#112233"}}}));
    let o = run(&mut s, "anim_style", json!({"target": "sq", "prop": "shadow.dy", "to": 30, "duration": 1}));
    assert!(o.summary.contains("from 7 to 30"), "{}", o.summary);
    run(&mut s, "anim_recolor", json!({"target": "sq", "prop": "border", "to": "warn"}));
    let tl = s.scene()["timeline"].as_array().unwrap().clone();
    assert!(tl.iter().any(|a| a["action"] == "style_tween" && a["prop"] == "shadow.dy"));
    assert!(tl.iter().any(|a| a["action"] == "recolor" && a["prop"] == "border" && a["from"] == "#112233"));
    s.typed().unwrap();
    let e = fail(&mut s, "anim_style", json!({"target": "sq", "prop": "shadow.dyy", "to": 1}));
    assert!(e.contains("did you mean `shadow.dy`"), "{e}");
    let e = fail(&mut s, "anim_recolor", json!({"target": "sq", "prop": "shadow", "to": "warn", "from": "#zzz"}));
    assert!(e.contains("#zzz") || e.contains("colour"), "{e}");
}

#[test]
fn a_filled_circle_puts_its_2_5d_look_on_the_fill_not_the_outline() {
    let mut s = all_on();
    run(&mut s, "shape_circle", json!({"id": "c", "center": [400, 300], "radius": 50, "space": "canvas", "style": {"fill": "a", "gradient": {"kind": "radial", "stops": ["#ffffff", "#000000"]}, "extrude": {"depth": 12}}}));
    assert!(style(&s, "c_fill").get("gradient").is_some() && style(&s, "c_fill").get("extrude").is_some(), "{}", style(&s, "c_fill"));
    assert_eq!(style(&s, "c_edge"), Value::Null);
    s.typed().unwrap();
}
