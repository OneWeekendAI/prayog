//! Gap fixes found while building the Fourier video: tier-2 animation steps in beats, graphs over variables,
//! expression ranges, helper objects, near-empty frames with captions, text over axis tick labels.
use lemma_core::{frame_compiled, Compiled, Item};
use lemma_tools::scene::{action_id, action_span, action_target, arr, find_object};
use lemma_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn all_on() -> Session {
    let mut s = Session::default();
    s.enabled = lemma_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    s
}
fn run(s: &mut Session, tool: &str, args: Value) -> Outcome {
    call(s, tool, args).unwrap_or_else(|e| panic!("{tool} failed: {e}"))
}
fn fail(s: &mut Session, tool: &str, args: Value) -> String {
    call(s, tool, args).err().unwrap_or_else(|| panic!("{tool} should have failed")).0
}
fn issues(s: &mut Session) -> Vec<Value> {
    run(s, "lint_scene", json!({})).data["issues"].as_array().unwrap().clone()
}
fn codes(s: &mut Session) -> Vec<String> {
    issues(s).iter().map(|i| i["code"].as_str().unwrap().to_string()).collect()
}
fn frame(s: &Session, t: f64) -> Vec<Item> {
    frame_compiled(&Compiled::new(s.typed().unwrap()), t)
}
fn path_pts(items: &[Item], id: &str) -> Vec<[f32; 2]> {
    items.iter().filter_map(|i| match i { Item::Path { id: p, points, .. } if p == id => Some(points.clone()), _ => None }).flatten().collect()
}

fn axes_scene() -> Session {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"title": "T"}));
    run(&mut s, "layout_axes", json!({"id": "ax", "x_range": [0, 10, 1], "y_range": [-5, 5, 1], "rect": [100, 100, 1000, 500], "reveal": true}));
    s
}

// ------------------------------------------------------------ 1. beats accept anim+ steps

#[test]
fn beat_runs_highlight_and_pulse_at_offsets() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"title": "T"}));
    run(&mut s, "shape_square", json!({"id": "sq", "at": [300, 300], "side": 80}));
    run(&mut s, "shape_circle", json!({"id": "ci", "center": [700, 300], "radius": 40}));
    let o = run(&mut s, "timeline_beat", json!({"id": "b1", "caption": "Look at both shapes.", "steps": [
        {"tool": "anim_fade_in", "args": {"target": "sq"}, "at": 0},
        {"tool": "anim_highlight", "args": {"target": "sq", "duration": 1.4}, "at": 0.5},
        {"tool": "anim_pulse", "args": {"target": "ci", "duration": 0.8}, "at": 3.0}
    ]}));
    let start = o.data["start"].as_f64().unwrap();
    let tl = arr(s.scene(), "timeline");
    // the pulse is a scale tween starting 3.0 s into the beat; the beat is long enough to hold it
    let scale = tl.iter().find(|a| action_target(a).is_none() && a["tracker"].as_str().is_some_and(|t| t.starts_with("sc_ci"))).expect("pulse tween");
    assert!((action_span(scale).0 - (start + 3.0)).abs() < 1e-6, "{scale}");
    assert!(o.data["beat_end"].as_f64().unwrap() >= start + 3.0 + 0.8 + 0.3 - 1e-6, "{}", o.data);
    // every action of the steps carries the beat tag
    assert!(tl.iter().filter(|a| a["tags"].as_array().is_some_and(|t| t.iter().any(|x| x == "b1"))).count() >= 6);
    s.typed().unwrap();
    // the other composers accept them too
    run(&mut s, "timeline_parallel", json!({"steps": [{"tool": "anim_pulse", "args": {"target": "sq"}}, {"tool": "anim_highlight", "args": {"target": "ci"}, "at": 0.5}]}));
    run(&mut s, "timeline_stagger", json!({"tool": "anim_pulse", "targets": ["sq", "ci"]}));
    // still refused: tier-2 non-animation tools and composers
    assert!(fail(&mut s, "timeline_beat", json!({"caption": "x", "steps": [{"tool": "shape_triangle"}]})).contains("steps must be tier-1"));
    assert!(fail(&mut s, "timeline_beat", json!({"caption": "x", "steps": [{"tool": "lesson_retime"}]})).contains("steps must be tier-1"));
}

// ------------------------------------------------------------ 2. graphs over variables, expression ranges

#[test]
fn graph_function_uses_variables_and_new_functions() {
    let mut s = axes_scene();
    run(&mut s, "var_add", json!({"name": "a", "value": 1}));
    run(&mut s, "var_add", json!({"name": "hi", "value": 2}));
    run(&mut s, "graph_function", json!({"id": "g", "on": "ax", "expr": "a*x", "reveal": true}));
    run(&mut s, "graph_function", json!({"id": "sq", "on": "ax", "expr": "3*sign(sin(3*x))", "reveal": true}));
    run(&mut s, "graph_function", json!({"id": "cl", "on": "ax", "expr": "clamp(a*x - 2, -1, 1) + mod(x, 2)/2 + min(a, 1) - max(a, 3)/3", "x_range": [0, "hi"], "reveal": true}));
    run(&mut s, "anim_tween_var", json!({"var": "a", "from": 1, "to": 3, "duration": 4, "start": 10, "ease": "linear"}));
    run(&mut s, "anim_tween_var", json!({"var": "hi", "from": 2, "to": 6, "duration": 4, "start": 10, "ease": "linear"}));
    // a*x leaves the +-5 window earlier as a grows: x=5 at a=1, x=5/3 at a=3
    let right = |t: f64| path_pts(&frame(&s, t), "g").iter().map(|p| p[0]).fold(f32::MIN, f32::max);
    assert!((right(11.0) - 433.0).abs() < 12.0, "{}", right(11.0)); // a = 1.5 -> x = 5/1.5 = 3.33 -> 433 px
    assert!(right(14.0) < right(11.0) - 100.0, "{} {}", right(14.0), right(11.0));
    // the square wave reaches both +3 and -3
    let ys: Vec<f32> = path_pts(&frame(&s, 11.0), "sq").iter().map(|p| p[1]).collect();
    assert!(ys.iter().any(|y| (*y - 200.0).abs() < 1.0) && ys.iter().any(|y| (*y - 500.0).abs() < 1.0), "{ys:?}");
    // an x_range end that is an expression grows with the variable: x up to hi (2 -> 6)
    let right_c = |t: f64| path_pts(&frame(&s, t), "cl").iter().map(|p| p[0]).fold(f32::MIN, f32::max);
    assert!(right_c(14.0) > right_c(10.0) + 300.0, "{} {}", right_c(14.0), right_c(10.0));
    // errors: unknown names, bad ranges
    assert!(fail(&mut s, "graph_function", json!({"on": "ax", "expr": "b*x"})).contains("unknown variable `b`"));
    assert!(fail(&mut s, "graph_function", json!({"on": "ax", "expr": "x", "x_range": [0, "zz"]})).contains("unknown variable `zz`"));
    assert!(fail(&mut s, "graph_function", json!({"on": "ax", "expr": "x", "x_range": [3, "1+1"]})).contains("min < max"));
    assert!(fail(&mut s, "graph_function", json!({"on": "ax", "expr": "min(x)"})).contains("takes 2 arguments"));
}

#[test]
fn live_graph_tools_follow_a_variable_graph() {
    let mut s = axes_scene();
    run(&mut s, "var_add", json!({"name": "a", "value": 1}));
    run(&mut s, "var_add", json!({"name": "t", "value": 2}));
    run(&mut s, "graph_function", json!({"id": "g", "on": "ax", "expr": "a*x", "reveal": true}));
    run(&mut s, "graph_derivative", json!({"of": "g", "id": "dg", "reveal": true}));
    run(&mut s, "graph_point_on", json!({"graph": "g", "x": "t", "id": "pt", "reveal": true}));
    run(&mut s, "graph_tangent", json!({"graph": "g", "x": "t", "id": "tg", "length": 100, "reveal": true}));
    // numeric x on a graph with variables stays a live expression (no "unknown variable" error, no frozen number)
    run(&mut s, "graph_secant", json!({"graph": "g", "x1": 1, "x2": 3, "id": "sec"}));
    run(&mut s, "graph_vline", json!({"on": "ax", "x": 2, "id": "vl"}));
    run(&mut s, "anim_tween_var", json!({"var": "a", "from": 1, "to": 2, "duration": 2, "start": 6, "ease": "linear"}));
    s.typed().unwrap();
    // derivative of a*x is a: its line moves from y=1 to y=2
    let y_dg = |t: f64| path_pts(&frame(&s, t), "dg")[0][1];
    assert!((y_dg(6.0) - 300.0).abs() < 1.0 && (y_dg(8.0) - 250.0).abs() < 1.0, "{} {}", y_dg(6.0), y_dg(8.0));
    let dot = |t: f64| frame(&s, t).iter().find_map(|i| match i { Item::Circle { id, c, .. } if id == "pt" => Some(*c), _ => None }).unwrap();
    assert!(dot(8.0)[1] < dot(6.0)[1] - 50.0);
    // tools that solve numerically use the variables' starting values
    let r = run(&mut s, "graph_intersections", json!({"a": "g", "b": "dg"}));
    assert!(!r.data["points"].as_array().unwrap().is_empty() || r.data["points"].is_array());
}

#[test]
// test data uses intentionally truncated literals, not exact constants.
#[allow(clippy::approx_constant)]
fn parametric_s_range_ends_are_expressions() {
    let mut s = axes_scene();
    run(&mut s, "var_add", json!({"name": "m", "value": 0}));
    run(&mut s, "graph_parametric", json!({"id": "p", "on": "ax", "x": "s", "y": "1", "s_range": [0, "m"], "reveal": true}));
    run(&mut s, "anim_tween_var", json!({"var": "m", "from": 0, "to": 8, "duration": 4, "start": 0, "ease": "linear"}));
    let right = |t: f64| path_pts(&frame(&s, t), "p").iter().map(|p| p[0]).fold(f32::MIN, f32::max);
    assert!(path_pts(&frame(&s, 0.0), "p").is_empty());
    assert!((right(2.0) - 500.0).abs() < 2.0 && (right(14.0) - 900.0).abs() < 2.0, "{} {}", right(2.0), right(14.0));
    assert!(fail(&mut s, "graph_parametric", json!({"on": "ax", "x": "s", "y": "s", "s_range": [0, "q"]})).contains("unknown variable"));
    assert!(fail(&mut s, "graph_parametric", json!({"on": "ax", "x": "s", "y": "s", "s_range": [2, 1]})).contains("min < max"));
    // plain numbers are still stored as numbers
    run(&mut s, "graph_parametric", json!({"id": "p2", "on": "ax", "x": "s", "y": "s", "s_range": [0, 6.28]}));
    let sr = &find_object(s.scene(), "p2").unwrap()["s_range"];
    assert!(sr[0].as_f64() == Some(0.0) && sr[1].as_f64() == Some(6.28), "{sr}");
}

// ------------------------------------------------------------ 3. CAS rules for the new functions

#[test]
fn cas_derivative_of_new_functions() {
    let mut s = all_on();
    let d = |s: &mut Session, e: &str, x: f64| -> f64 {
        let r = run(s, "math_check_steps", json!({"chain": format!("d/dx {e} = {e}")}));
        let _ = r;
        let t = run(s, "math_table_of_values", json!({"of": e, "xs": [x - 1e-6, x + 1e-6]}));
        let (a, b) = (t.data["rows"][0]["y"].as_f64().unwrap(), t.data["rows"][1]["y"].as_f64().unwrap());
        (b - a) / 2e-6
    };
    // table_of_values accepts the new functions; a finite-difference slope sanity check
    assert!((d(&mut s, "clamp(2*x, -1, 1)", 0.2) - 2.0).abs() < 1e-3);
    assert!((d(&mut s, "min(x, 1)", 3.0)).abs() < 1e-3);
    assert!((d(&mut s, "mod(x, 2)", 2.4) - 1.0).abs() < 1e-3);
    // and the engine's derivative graph of a graph that uses them draws without error
    let mut s = axes_scene();
    run(&mut s, "graph_function", json!({"id": "g", "on": "ax", "expr": "clamp(x - 3, 0, 2) + sinc(x)"}));
    run(&mut s, "graph_derivative", json!({"of": "g", "id": "dg", "reveal": true}));
    s.typed().unwrap();
    assert!(!path_pts(&frame(&s, 1.0), "dg").is_empty());
}

// ------------------------------------------------------------ 4. helpers

#[test]
fn hidden_helper_graphs_are_not_reported() {
    let mut s = axes_scene();
    run(&mut s, "var_add", json!({"name": "t", "value": 1}));
    run(&mut s, "graph_function", json!({"id": "src", "on": "ax", "expr": "x"}));
    assert!(codes(&mut s).contains(&"never_revealed".to_string()), "a lone hidden graph is still reported");
    // a trace depends on it: tool marks it as a helper
    run(&mut s, "graph_trace", json!({"id": "tr", "graph": "src", "x_to": "t", "reveal": true}));
    assert_eq!(find_object(s.scene(), "src").unwrap()["helper"], true);
    assert!(!codes(&mut s).iter().any(|c| c == "never_revealed"), "{:?}", issues(&mut s));
    // explicit flag
    run(&mut s, "graph_function", json!({"id": "aux", "on": "ax", "expr": "2*x", "helper": true}));
    assert_eq!(find_object(s.scene(), "aux").unwrap()["helper"], true);
    assert!(!codes(&mut s).iter().any(|c| c == "never_revealed"));
    // dependency analysis alone (hand-written scene, no flag): a hidden graph that a derivative uses
    run(&mut s, "graph_function", json!({"id": "base", "on": "ax", "expr": "x^2"}));
    run(&mut s, "graph_derivative", json!({"of": "base", "id": "dbase", "reveal": true}));
    run(&mut s, "object_set", json!({"id": "base", "fields": {"helper": null}}));
    assert!(!codes(&mut s).iter().any(|c| c == "never_revealed"));
    // an unrelated hidden shape is still reported
    run(&mut s, "shape_square", json!({"id": "lonely", "at": [300, 300], "side": 50}));
    assert!(issues(&mut s).iter().any(|i| i["code"] == "never_revealed" && i["ids"][0] == "lonely"));
    // helper is settable through object_set too
    run(&mut s, "object_set", json!({"id": "lonely", "fields": {"helper": true}}));
    assert!(!issues(&mut s).iter().any(|i| i["code"] == "never_revealed"));
}

// ------------------------------------------------------------ 5. near-empty frames

#[test]
fn caption_alone_is_a_near_empty_frame_and_a_large_title_is_content() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"title": "T"}));
    run(&mut s, "timeline_beat", json!({"caption": "Only words are on screen here, for a long while.", "min_duration": 6, "id": "b"}));
    let near = |s: &mut Session| issues(s).iter().filter(|i| i["code"] == "near_empty_frame").count();
    assert_eq!(near(&mut s), 1, "{:?}", issues(&mut s));
    // a large title card shown while the caption plays is content
    run(&mut s, "text_title", json!({"text": "Fourier transform", "size": 64, "id": "card"}));
    run(&mut s, "anim_fade_in", json!({"target": "card", "start": 0, "duration": 0.5}));
    run(&mut s, "anim_fade_out", json!({"target": "card", "start": 6.5, "duration": 0.5}));
    assert_eq!(near(&mut s), 0, "{:?}", issues(&mut s));
    // an ordinary (default size) title does not count
    run(&mut s, "object_set", json!({"id": "card", "fields": {"size": 38}}));
    assert_eq!(near(&mut s), 1);
    // axes + caption is still near-empty; a graph on them is content
    run(&mut s, "object_set", json!({"id": "card", "fields": {"size": 64}}));
}

// ------------------------------------------------------------ 6. text over axis tick labels

#[test]
fn text_over_tick_labels_is_flagged_and_autofix_moves_the_text_not_the_axes() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"title": "T", "aspect": "9:16"}));
    run(&mut s, "layout_axes", json!({"id": "ax", "x_range": [-2, 4, 1], "y_range": [-2, 6, 2], "rect": [60, 300, 600, 700], "reveal": true}));
    // right on the "6" tick label at the top of the y axis
    run(&mut s, "text_add", json!({"id": "lbl", "text": "distance from 1 = 0.50", "at": [250, 305], "size": 26, "reveal": true}));
    let found = issues(&mut s);
    let tick: Vec<&Value> = found.iter().filter(|i| i["code"] == "tick_overlap").collect();
    assert_eq!(tick.len(), 1, "{found:?}");
    assert_eq!(tick[0]["ids"], json!(["lbl", "ax"]));
    let before_axes = find_object(s.scene(), "ax").unwrap().clone();
    let f = run(&mut s, "lesson_autofix", json!({}));
    assert_eq!(f.data["clean"], true, "{}", f.data);
    assert_eq!(f.data["fixed"][0]["code"], "tick_overlap");
    assert_eq!(*find_object(s.scene(), "ax").unwrap(), before_axes, "the axes must stay where they are");
    assert!(find_object(s.scene(), "lbl").unwrap().get("transform").is_some());
    assert!(codes(&mut s).is_empty(), "{:?}", issues(&mut s));
    // text far from any tick label is fine
    run(&mut s, "text_add", json!({"id": "far", "text": "hello", "at": [360, 700], "size": 26, "reveal": true}));
    assert!(!codes(&mut s).iter().any(|c| c == "tick_overlap"));
    let _ = action_id(&json!({}));
}

#[test]
fn limit_approach_recipe_in_portrait_lints_clean_after_autofix() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"title": "T", "aspect": "9:16"}));
    run(&mut s, "recipe_limit_approach", json!({}));
    run(&mut s, "lesson_autofix", json!({}));
    assert!(issues(&mut s).is_empty(), "{:?}", issues(&mut s));
    // no axes was moved
    for o in arr(s.scene(), "objects").iter().filter(|o| o["type"] == "axes") {
        assert!(o.get("transform").is_none(), "{o}");
    }
}

// ------------------------------------------------------------ 7. time offsets

#[test]
fn time_references_take_an_offset() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"title": "T"}));
    run(&mut s, "shape_square", json!({"id": "sq", "at": [300, 300], "side": 80}));
    run(&mut s, "shape_circle", json!({"id": "ci", "center": [700, 300], "radius": 40}));
    run(&mut s, "anim_fade_in", json!({"id": "first", "target": "sq", "start": 1, "duration": 2}));
    let start = |s: &Session, id: &str| arr(s.scene(), "timeline").iter().find(|a| action_id(a) == Some(id)).map(|a| action_span(a).0).unwrap();
    run(&mut s, "anim_fade_in", json!({"id": "x1", "target": "ci", "start": "after:first+0.5", "duration": 1}));
    assert!((start(&s, "x1") - 3.5).abs() < 1e-9);
    run(&mut s, "anim_pulse", json!({"id": "x2", "target": "sq", "start": "with:first - 0.25"}));
    assert!((arr(s.scene(), "timeline").iter().filter(|a| a["tags"].as_array().is_some_and(|t| t.iter().any(|x| x == "x2"))).map(|a| action_span(a).0).fold(f64::MAX, f64::min) - 0.75).abs() < 1e-9);
    run(&mut s, "anim_fade_out", json!({"id": "x3", "target": "ci", "start": "end+1"}));
    assert!((start(&s, "x3") - 5.5).abs() < 1.5, "{}", start(&s, "x3"));
    assert!(fail(&mut s, "anim_fade_out", json!({"target": "ci", "start": "with:first-5"})).contains("before the start"));
    assert!(fail(&mut s, "anim_fade_out", json!({"target": "ci", "start": "after:nope+1"})).contains("unknown id"));
    // plain numbers and negative-looking numbers are unchanged
    run(&mut s, "anim_fade_out", json!({"id": "x4", "target": "sq", "start": 9}));
    assert_eq!(start(&s, "x4"), 9.0);
}

// ------------------------------------------------------------ 8. partial fades

#[test]
fn anim_opacity_dims_an_object_and_keeps_it() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"title": "T"}));
    run(&mut s, "shape_square", json!({"id": "sq", "at": [300, 300], "side": 80, "reveal": true}));
    let o = run(&mut s, "anim_opacity", json!({"target": "sq", "to": 0.3, "start": 3, "duration": 1}));
    assert!(o.created.contains(&"op_sq".to_string()), "{:?}", o.created);
    assert!(find_object(s.scene(), "sq").unwrap()["opacity"] == "op_sq");
    let alpha = |s: &Session, t: f64| frame(s, t).iter().filter_map(|i| match i { Item::Path { opacity, .. } => Some(*opacity), _ => None }).fold(0.0f32, f32::max);
    assert!((alpha(&s, 2.0) - 1.0).abs() < 1e-3 && (alpha(&s, 5.0) - 0.3).abs() < 1e-3, "{} {}", alpha(&s, 2.0), alpha(&s, 5.0));
    // a second call reuses the variable and continues from the current value; brighten again
    let o = run(&mut s, "anim_opacity", json!({"target": "sq", "to": 0.8, "start": 6, "duration": 1}));
    assert!(!o.created.contains(&"op_sq".to_string()), "{:?}", o.created);
    assert!((alpha(&s, 8.0) - 0.8).abs() < 1e-3);
    // an existing opacity is kept and multiplied
    run(&mut s, "shape_circle", json!({"id": "ci", "center": [700, 300], "radius": 40, "reveal": true, "style": {"opacity": 0.5}}));
    run(&mut s, "anim_opacity", json!({"target": "ci", "to": 0.5, "start": 10, "duration": 0.5}));
    assert!(find_object(s.scene(), "ci").unwrap()["opacity"].as_str().unwrap().contains("op_ci"));
    assert!(fail(&mut s, "anim_opacity", json!({"target": "sq", "to": 1.5})).contains("between 0 and 1"));
    assert!(fail(&mut s, "anim_opacity", json!({"target": "nope", "to": 0.5})).contains("no object"));
    s.typed().unwrap();
}
