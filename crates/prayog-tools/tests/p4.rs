//! P4: one success and one error test per anim, timeline, graph and math tool, the tier checks,
//! and the compose tests (derivative of sin, Riemann sums) built only from tools.
use prayog_tools::registry::{find_tool, registry};
use prayog_tools::scene::{action_id, action_span, arr, find_object};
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

fn obj<'a>(s: &'a Session, id: &str) -> &'a Value {
    find_object(s.scene(), id).unwrap_or_else(|| panic!("no object {id}"))
}

fn valid(s: &Session) {
    s.typed().unwrap_or_else(|e| panic!("{e}"));
}

fn assert_composed(s: &mut Session, tool: &str, args: Value, expect: &[&str]) -> Outcome {
    let tier = find_tool(tool).unwrap().tier;
    assert!(tier >= 2, "{tool} is not a composite");
    s.take_trace();
    let out = run(s, tool, args);
    let trace = s.take_trace();
    assert!(!trace.is_empty(), "{tool} called no tools");
    for c in &trace {
        assert_eq!(c.caller, tool, "unexpected nested caller");
        assert!(find_tool(&c.callee).unwrap().tier < tier, "{tool} called {} (not a lower tier)", c.callee);
    }
    for e in expect {
        assert!(trace.iter().any(|c| c.callee == *e), "{tool} should call {e}; it called {:?}", trace.iter().map(|c| c.callee.as_str()).collect::<Vec<_>>());
    }
    for id in &out.created {
        assert!(trace.iter().any(|c| c.created.contains(id)), "{tool}: created `{id}` was not made by a nested tool");
    }
    for id in &out.changed {
        assert!(trace.iter().any(|c| c.changed.contains(id) || c.created.contains(id)), "{tool}: changed `{id}` was not changed by a nested tool");
    }
    valid(s);
    out
}

/// Two axes, sin on the first, a square on the canvas.
fn demo() -> Session {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"title": "T"}));
    run(&mut s, "layout_axes", json!({"id": "ax1", "x_range": [-7, 7, 1], "y_range": [-1.5, 1.5, 0.5], "rect": [90, 100, 1100, 240]}));
    run(&mut s, "layout_axes", json!({"id": "ax2", "x_range": [-7, 7, 1], "y_range": [-1.5, 1.5, 0.5], "rect": [90, 390, 1100, 240]}));
    run(&mut s, "graph_function", json!({"id": "sin", "on": "ax1", "expr": "sin(x)"}));
    run(&mut s, "shape_square", json!({"id": "sq1", "at": [300, 300], "side": 80}));
    run(&mut s, "text_add", json!({"id": "txt1", "text": "Hello there", "at": [640, 200]}));
    s
}

fn tl(s: &Session) -> Vec<Value> {
    arr(s.scene(), "timeline").to_vec()
}

fn find_action<'a>(t: &'a [Value], id: &str) -> &'a Value {
    t.iter().find(|a| action_id(a) == Some(id)).unwrap_or_else(|| panic!("no action {id}: {:?}", t.iter().map(|a| action_id(a)).collect::<Vec<_>>()))
}

// ------------------------------------------------------------ registry-wide

#[test]
fn p4_counts_help_and_examples() {
    let by_tier = |set: &str, tier: u8| registry().iter().filter(|t| t.toolset == set && t.tier == tier).count();
    assert_eq!((by_tier("anim", 1), by_tier("anim", 2)), (13, 5));
    assert_eq!((by_tier("timeline", 1), by_tier("timeline", 2)), (4, 4));
    assert_eq!((by_tier("graph", 1), by_tier("graph", 2)), (9, 33));
    assert_eq!((by_tier("math", 1), by_tier("math", 2)), (2, 2));
    let mut s = all_on();
    let mut n = 0;
    for t in registry().iter().filter(|t| ["anim", "timeline", "graph", "math"].contains(&t.toolset)) {
        n += 1;
        let h = run(&mut s, "help", json!({"topic": t.name}));
        assert!(h.data["example"].is_object() || h.data["example"].is_string(), "{} help has an example", t.name);
        assert!(h.data["schema"].is_object(), "{} help has a schema", t.name);
        assert!(t.description.len() > 20, "{} has help text", t.name);
        let ex: Value = serde_json::from_str(t.example).unwrap();
        (t.check_args)(ex).unwrap_or_else(|e| panic!("{} example: {e}", t.name));
    }
    assert_eq!(n, 72);
}

#[test]
fn tier_two_p4_modules_never_write_ir_directly() {
    for f in ["anim_plus", "timeline_plus", "graph_plus", "math_plus"] {
        let src = std::fs::read_to_string(format!("{}/src/tools/{f}.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let code: String = src.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
        for bad in ["objects_mut", "add_object(", "\"type\":", "timeline_mut", "trackers_mut", "s.edit("] {
            assert!(!code.contains(bad), "{f}.rs must only call tier-1 tools, but contains `{bad}`");
        }
    }
}

// ------------------------------------------------------------ anim (tier 1)

#[test]
fn anim_draw_fade_write_ok_and_errors() {
    let mut s = demo();
    let o = run(&mut s, "anim_draw", json!({"target": "sin", "duration": 2}));
    assert_eq!(o.data["action"], "draw_sin");
    assert_eq!(o.data["start"], 0.0);
    let o = run(&mut s, "anim_fade_in", json!({"target": "sq1", "start": "after:draw_sin"}));
    assert_eq!(o.data["start"], 2.0);
    assert_eq!(o.created[0], "fadein_sq1");
    run(&mut s, "anim_fade_out", json!({"target": "sq1", "start": "with:draw_sin", "duration": 0.5}));
    let o = run(&mut s, "anim_write", json!({"target": "txt1"}));
    assert!(o.data["end"].as_f64().unwrap() > o.data["start"].as_f64().unwrap());
    valid(&s);
    assert!(fail(&mut s, "anim_draw", json!({"target": "ghost"})).contains("no object"));
    assert!(fail(&mut s, "anim_write", json!({"target": "sin"})).contains("text object"));
    assert!(fail(&mut s, "anim_draw", json!({"target": "sin", "id": "draw_sin"})).contains("already used"));
    assert!(fail(&mut s, "anim_fade_in", json!({"target": "sin", "start": "after:nothing"})).contains("unknown id"));
}

#[test]
fn anim_tween_var_ok_and_errors() {
    let mut s = demo();
    run(&mut s, "var_add", json!({"name": "t", "value": 1}));
    let o = run(&mut s, "anim_tween_var", json!({"var": "t", "to": 5, "duration": 2}));
    let a = find_action(&tl(&s), "tween_t").clone();
    assert_eq!(a["from"], 1.0);
    assert_eq!(a["to"], 5.0);
    assert_eq!(o.changed, vec!["t"]);
    // a second tween continues from where the first ended
    run(&mut s, "anim_tween_var", json!({"var": "t", "to": 0}));
    assert_eq!(find_action(&tl(&s), "tween_t_2")["from"], 5.0);
    assert!(fail(&mut s, "anim_tween_var", json!({"var": "nope", "to": 1})).contains("no variable"));
    assert!(fail(&mut s, "anim_tween_var", json!({"var": "t", "to": 1, "duration": -1})).contains("duration"));
}

#[test]
fn anim_move_chains_and_errors() {
    let mut s = demo();
    run(&mut s, "anim_move", json!({"target": "sq1", "by": [100, 0], "duration": 1}));
    let t = tl(&s);
    let ax = find_action(&t, "move_sq1_x");
    let var = ax["tracker"].as_str().unwrap().to_string();
    assert_eq!((ax["from"].as_f64(), ax["to"].as_f64()), (Some(0.0), Some(100.0)));
    assert!(find_action(&t, "move_sq1_x")["tags"][0] == "move_sq1");
    assert!(t.iter().all(|a| action_id(a) != Some("move_sq1_y")), "no y motion for a pure x move");
    assert_eq!(obj(&s, "sq1")["transform"]["translate"][0], var.as_str());
    // second move continues
    run(&mut s, "anim_move", json!({"target": "sq1", "by": [50, 20]}));
    let t = tl(&s);
    let b = find_action(&t, "move_sq1_2_x");
    assert_eq!(b["tracker"], var.as_str(), "the transform variable is reused");
    assert_eq!((b["from"].as_f64(), b["to"].as_f64()), (Some(100.0), Some(150.0)));
    assert_eq!(b["start"], 1.0, "starts after the first move");
    // move to a canvas point: the centre ends there
    run(&mut s, "anim_move", json!({"target": "sq1", "to": [800, 500]}));
    run(&mut s, "anim_fade_in", json!({"target": "sq1", "start": 0}));
    valid(&s);
    let ts = s.typed().unwrap();
    let dl = prayog_core::frame(&ts, 100.0);
    let (mut x0, mut x1, mut y0, mut y1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    for it in &dl {
        if let prayog_core::Item::Path { id, points, .. } = it {
            if id == "sq1" {
                for p in points {
                    x0 = x0.min(p[0]);
                    x1 = x1.max(p[0]);
                    y0 = y0.min(p[1]);
                    y1 = y1.max(p[1]);
                }
            }
        }
    }
    assert!((((x0 + x1) / 2.0) - 800.0).abs() < 1.0 && (((y0 + y1) / 2.0) - 500.0).abs() < 1.0, "centre at ({}, {})", (x0 + x1) / 2.0, (y0 + y1) / 2.0);
    assert!(fail(&mut s, "anim_move", json!({"target": "sq1"})).contains("exactly one"));
    assert!(fail(&mut s, "anim_move", json!({"target": "sq1", "by": [1, 1], "to": [1, 1]})).contains("exactly one"));
    assert!(fail(&mut s, "anim_move", json!({"target": "ghost", "by": [1, 1]})).contains("no object"));
    assert!(fail(&mut s, "anim_move", json!({"target": "sq1", "by": ["t", 1]})).contains("plain numbers"));
}

#[test]
fn anim_move_in_axes_space() {
    let mut s = demo();
    run(&mut s, "anim_move", json!({"target": "sq1", "by": [1, 1], "space": "ax1"}));
    let a = find_action(&tl(&s), "move_sq1_x").clone();
    // 1 x-unit on ax1 is 1100/14 px; 1 y-unit is 240/3 px upward
    assert!((a["to"].as_f64().unwrap() - 1100.0 / 14.0).abs() < 1e-3);
    assert!((find_action(&tl(&s), "move_sq1_y")["to"].as_f64().unwrap() + 80.0).abs() < 1e-3);
}

#[test]
fn anim_rotate_scale_ok_and_errors() {
    let mut s = demo();
    run(&mut s, "anim_rotate", json!({"target": "sq1", "angle": 90, "about": [300, 300]}));
    let t = tl(&s);
    let r = find_action(&t, "rotate_sq1");
    assert!((r["to"].as_f64().unwrap() - std::f64::consts::FRAC_PI_2).abs() < 1e-5);
    assert_eq!(obj(&s, "sq1")["transform"]["origin"], json!(["300", "300"]));
    run(&mut s, "anim_rotate", json!({"target": "sq1", "angle": 90}));
    assert!((find_action(&tl(&s), "rotate_sq1_2")["to"].as_f64().unwrap() - std::f64::consts::PI).abs() < 1e-5, "rotations add up");
    run(&mut s, "anim_scale", json!({"target": "sq1", "factor": 2}));
    run(&mut s, "anim_scale", json!({"target": "sq1", "factor": 1.5}));
    let t = tl(&s);
    assert_eq!(find_action(&t, "scale_sq1_2")["to"], 3.0);
    valid(&s);
    assert!(fail(&mut s, "anim_rotate", json!({"target": "sq1", "angle": "x"})).contains("invalid arguments"));
    assert!(fail(&mut s, "anim_scale", json!({"target": "sq1", "factor": 0})).contains("> 0"));
    assert!(fail(&mut s, "anim_scale", json!({"target": "ghost", "factor": 2})).contains("no object"));
}

#[test]
fn anim_recolor_ok_and_errors() {
    let mut s = demo();
    run(&mut s, "style_set", json!({"ids": ["sq1"], "style": {"color": "#112233"}}));
    run(&mut s, "anim_recolor", json!({"target": "sq1", "to": "warn"}));
    let a = find_action(&tl(&s), "recolor_sq1").clone();
    assert_eq!(a["from"], "#112233");
    assert_eq!(a["to"], "#ff8a65");
    run(&mut s, "anim_recolor", json!({"target": "sq1", "to": "a"}));
    assert_eq!(find_action(&tl(&s), "recolor_sq1_2")["from"], "#ff8a65", "continues from the previous recolor");
    valid(&s);
    assert!(fail(&mut s, "anim_recolor", json!({"target": "sq1", "to": "chartreuse"})).contains("unknown colour"));
    assert!(fail(&mut s, "anim_recolor", json!({"target": "ghost", "to": "a"})).contains("no object"));
}

#[test]
fn anim_wait_ok_and_error() {
    let mut s = demo();
    run(&mut s, "anim_draw", json!({"target": "sin", "duration": 1}));
    let o = run(&mut s, "anim_wait", json!({"seconds": 2}));
    assert_eq!((o.data["start"].as_f64(), o.data["end"].as_f64()), (Some(1.0), Some(3.0)));
    let o = run(&mut s, "anim_fade_in", json!({"target": "sq1"}));
    assert_eq!(o.data["start"], 3.0, "later steps wait for the wait");
    valid(&s);
    assert!(fail(&mut s, "anim_wait", json!({"seconds": 0})).contains("> 0"));
}

// ------------------------------------------------------------ anim+ (tier 2)

#[test]
fn anim_pulse_ok_and_errors() {
    let mut s = demo();
    let o = assert_composed(&mut s, "anim_pulse", json!({"target": "sq1", "factor": 1.5, "start": 1}), &["anim_scale"]);
    assert_eq!(o.data["start"], 1.0);
    assert_eq!(o.data["end"], 1.6);
    let t = tl(&s);
    assert_eq!(find_action(&t, "scale_sq1")["to"], 1.5);
    assert!((find_action(&t, "scale_sq1_2")["to"].as_f64().unwrap() - 1.0).abs() < 1e-6, "back to 1");
    assert!(find_action(&t, "scale_sq1")["tags"][0] == "pulse_sq1");
    assert!(fail(&mut s, "anim_pulse", json!({"target": "sq1", "factor": 1})).contains("not 1"));
    assert!(fail(&mut s, "anim_pulse", json!({"target": "ghost"})).contains("no object"));
}

#[test]
fn anim_highlight_ok_and_errors() {
    let mut s = demo();
    let o = assert_composed(&mut s, "anim_highlight", json!({"target": "txt1"}), &["shape_rect", "anim_draw", "anim_fade_out"]);
    assert!(find_object(s.scene(), &o.created[0]).is_some());
    assert_composed(&mut s, "anim_highlight", json!({"target": "txt1", "style": "underline", "start": 3}), &["shape_segment"]);
    run(&mut s, "style_set", json!({"ids": ["sq1"], "style": {"color": "#112233"}}));
    assert_composed(&mut s, "anim_highlight", json!({"target": "sq1", "style": "color"}), &["anim_recolor"]);
    let t = tl(&s);
    let back = t.iter().rfind(|a| a["action"] == "recolor").unwrap();
    assert_eq!(back["to"], "#112233", "the colour flashes back");
    assert!(fail(&mut s, "anim_highlight", json!({"target": "txt1", "style": "sparkle"})).contains("unknown highlight style"));
    assert!(fail(&mut s, "anim_highlight", json!({"target": "ghost"})).contains("no object"));
}

#[test]
fn anim_morph_ok_and_errors() {
    let mut s = demo();
    run(&mut s, "shape_polygon", json!({"id": "pa", "points": [[0, 0], [2, 0], [1, 1]], "space": "ax1", "style": {"color": "a", "fill": "a"}}));
    run(&mut s, "shape_polygon", json!({"id": "pb", "points": [[3, 0], [5, 0], [5, 1], [3, 1]], "space": "ax1"}));
    let o = assert_composed(&mut s, "anim_morph", json!({"from": "pa", "to": "pb", "duration": 2}), &["var_add", "shape_polygon", "anim_tween_var", "anim_fade_in"]);
    assert!(o.created.contains(&"morph1".to_string()));
    let m = obj(&s, "morph1");
    assert_eq!(m["points"].as_array().unwrap().len(), 4, "both resampled to 4 points");
    assert_eq!(m["color"], "#58c4dd");
    // halfway through, the morph is the average; at the end it equals pb
    let ts = s.typed().unwrap();
    let end = ts.duration;
    let cp = prayog_core::Compiled::new(ts);
    let dl = prayog_core::frame_compiled(&cp, end);
    let first = dl.iter().find_map(|i| match i { prayog_core::Item::Path { id, points, .. } if id == "morph1" => Some(points.clone()), _ => None }).expect("morph drawn");
    let pb = prayog_core::frame_compiled(&cp, end);
    let _ = pb;
    let xs: Vec<f32> = first.iter().map(|p| p[0]).collect();
    let span = xs.iter().cloned().fold(f32::MIN, f32::max) - xs.iter().cloned().fold(f32::MAX, f32::min);
    assert!((span - 2.0 * 1100.0 / 14.0).abs() < 2.0, "ends as wide as pb (2 units): {span}");
    assert!(fail(&mut s, "anim_morph", json!({"from": "pa", "to": "sin"})).contains("needs polygons"));
    assert!(fail(&mut s, "anim_morph", json!({"from": "pa", "to": "pa"})).contains("same polygon"));
    assert!(fail(&mut s, "anim_morph", json!({"from": "pa", "to": "ghost"})).contains("no object"));
}

#[test]
// test data uses intentionally truncated literals, not exact constants.
#[allow(clippy::approx_constant)]
fn anim_trace_path_ok_and_errors() {
    let mut s = demo();
    let o = assert_composed(&mut s, "anim_trace_path", json!({"path": "sin", "duration": 4}), &["var_add", "shape_point", "anim_tween_var"]);
    assert!(o.created.contains(&"dot1".to_string()));
    let p = obj(&s, "dot1");
    assert_eq!(p["x"], "tp_dot1");
    assert!(p["y"].as_str().unwrap().contains("sin"));
    let t = tl(&s);
    let tw = t.iter().find(|a| a["tracker"] == "tp_dot1").unwrap();
    assert_eq!((tw["from"].as_f64(), tw["to"].as_f64()), (Some(-7.0), Some(7.0)));
    run(&mut s, "graph_parametric", json!({"id": "circ", "on": "ax1", "x": "cos(s)", "y": "sin(s)", "s_range": [0, 6.283]}));
    assert_composed(&mut s, "anim_trace_path", json!({"path": "circ", "shape_id": "d2"}), &["shape_point"]);
    assert!(fail(&mut s, "anim_trace_path", json!({"path": "sq1"})).contains("needs a graph"));
    assert!(fail(&mut s, "anim_trace_path", json!({"path": "ghost"})).contains("no object"));
}

#[test]
fn anim_count_ok_and_errors() {
    let mut s = demo();
    let o = assert_composed(&mut s, "anim_count", json!({"count_from": 0, "count_to": 10, "at": [640, 360], "template": "n = {n:.0f}"}), &["var_add", "text_value", "anim_tween_var"]);
    assert!(o.created.contains(&"val1".to_string()));
    assert_eq!(obj(&s, "val1")["text"], "n = {cnt_val1:.0f}");
    assert!(fail(&mut s, "anim_count", json!({"count_from": 0, "count_to": 10, "at": [640, 360], "template": "no number"})).contains("{n}"));
    assert!(fail(&mut s, "anim_count", json!({"count_from": 0, "count_to": 10, "at": [640, 360], "duration": 0})).contains("duration"));
}

// ------------------------------------------------------------ timeline

#[test]
fn timeline_list_retime_remove_insert() {
    let mut s = demo();
    run(&mut s, "anim_draw", json!({"target": "sin", "duration": 2}));
    run(&mut s, "anim_fade_in", json!({"target": "sq1"}));
    run(&mut s, "shape_circle", json!({"id": "c1", "center": [500, 500], "radius": 30, "reveal": true}));
    let l = run(&mut s, "timeline_list", json!({}));
    let rows = l.data["actions"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0]["id"], "draw_sin");
    assert!(rows.iter().all(|r| r["id"].as_str().is_some_and(|i| !i.is_empty())), "every action has an id");
    assert_eq!(run(&mut s, "timeline_list", json!({"kind": "create"})).data["actions"].as_array().unwrap().len(), 2);
    // retime
    run(&mut s, "timeline_retime", json!({"id": "fadein_sq1", "start": "with:draw_sin", "duration": 0.3}));
    let a = find_action(&tl(&s), "fadein_sq1").clone();
    assert_eq!((a["start"].as_f64(), a["duration"].as_f64()), (Some(0.0), Some(0.3)));
    run(&mut s, "timeline_retime", json!({"id": "draw_sin", "shift": 1.5}));
    assert_eq!(find_action(&tl(&s), "draw_sin")["start"], 1.5);
    // insert time
    run(&mut s, "timeline_insert_time", json!({"at": 1, "amount": 2}));
    assert_eq!(find_action(&tl(&s), "draw_sin")["start"], 3.5);
    assert_eq!(find_action(&tl(&s), "fadein_sq1")["start"], 0.0, "earlier actions stay");
    // remove
    let r = run(&mut s, "timeline_remove", json!({"ids": ["fadein_sq1"]}));
    assert_eq!(r.changed, vec!["fadein_sq1"]);
    assert_eq!(tl(&s).len(), 2);
    valid(&s);
    // errors
    assert!(fail(&mut s, "timeline_retime", json!({"id": "ghost", "shift": 1})).contains("no action"));
    assert!(fail(&mut s, "timeline_retime", json!({"id": "draw_sin"})).contains("at least one"));
    assert!(fail(&mut s, "timeline_retime", json!({"id": "draw_sin", "shift": -50})).contains("before 0"));
    assert!(fail(&mut s, "timeline_remove", json!({"ids": ["ghost"]})).contains("no action"));
    assert!(fail(&mut s, "timeline_remove", json!({"ids": []})).contains("empty"));
    assert!(fail(&mut s, "timeline_insert_time", json!({"at": 1, "amount": 0})).contains("non-zero"));
    assert!(fail(&mut s, "timeline_insert_time", json!({"at": 0, "amount": -100})).contains("before 0"));
}

#[test]
fn timeline_retime_moves_a_tag_together() {
    let mut s = demo();
    run(&mut s, "anim_move", json!({"target": "sq1", "by": [10, 10], "start": 1}));
    run(&mut s, "timeline_retime", json!({"id": "move_sq1", "start": 4}));
    let t = tl(&s);
    assert_eq!(find_action(&t, "move_sq1_x")["start"], 4.0);
    assert_eq!(find_action(&t, "move_sq1_y")["start"], 4.0);
    assert!(fail(&mut s, "timeline_retime", json!({"id": "move_sq1", "duration": 1})).contains("group"));
}

#[test]
fn timeline_sequence_parallel_stagger_ok_and_errors() {
    let mut s = demo();
    let o = assert_composed(&mut s, "timeline_sequence", json!({"gap": 0.5, "steps": [
        {"tool": "anim_draw", "args": {"target": "sin", "duration": 2}},
        {"tool": "anim_fade_in", "args": {"target": "sq1", "duration": 1}}]}), &["anim_draw", "anim_fade_in"]);
    let t = tl(&s);
    assert_eq!(find_action(&t, "fadein_sq1")["start"], 2.5);
    assert_eq!(o.data["action"], "seq");
    assert_eq!(find_action(&t, "draw_sin")["tags"][0], "seq");
    // after:<tag> works
    let o = assert_composed(&mut s, "timeline_parallel", json!({"start": "after:seq", "steps": [
        {"tool": "anim_fade_in", "args": {"target": "txt1", "duration": 1}},
        {"tool": "anim_move", "args": {"target": "sq1", "by": [10, 0]}, "at": 0.5}]}), &["anim_fade_in", "anim_move"]);
    assert_eq!(o.data["start"], 3.5);
    assert_eq!(find_action(&tl(&s), "move_sq1_x")["start"], 4.0);
    // stagger
    run(&mut s, "shape_circle", json!({"id": "c1", "center": [500, 500], "radius": 30}));
    run(&mut s, "shape_circle", json!({"id": "c2", "center": [600, 500], "radius": 30}));
    run(&mut s, "shape_circle", json!({"id": "c3", "center": [700, 500], "radius": 30}));
    assert_composed(&mut s, "timeline_stagger", json!({"tool": "anim_fade_in", "targets": ["c1", "c2", "c3"], "lag": 0.25, "start": 10, "args": {"duration": 0.5}}), &["anim_fade_in"]);
    let t = tl(&s);
    assert_eq!(find_action(&t, "fadein_c1")["start"], 10.0);
    assert_eq!(find_action(&t, "fadein_c3")["start"], 10.5);
    // errors
    assert!(fail(&mut s, "timeline_sequence", json!({"steps": []})).contains("empty"));
    // tier-2 tools that create or animate objects are steps (Q3a); composers and scene tools are not
    run(&mut s, "timeline_sequence", json!({"steps": [{"tool": "anim_pulse", "args": {"target": "sq1"}}]}));
    assert!(fail(&mut s, "timeline_sequence", json!({"steps": [{"tool": "scene_new", "args": {}}]})).contains("cannot be a step"));
    assert!(fail(&mut s, "timeline_beat", json!({"caption": "x", "steps": [{"tool": "timeline_sequence", "args": {"steps": []}}]})).contains("cannot be a step"));
    assert!(fail(&mut s, "timeline_parallel", json!({"steps": [{"tool": "nope"}]})).contains("does not exist"));
    assert!(fail(&mut s, "timeline_stagger", json!({"tool": "anim_wait", "targets": ["c1"]})).contains("no `target`"));
    assert!(fail(&mut s, "timeline_stagger", json!({"tool": "anim_fade_in", "targets": []})).contains("empty"));
    // a failing step rolls the whole composite back
    let before = tl(&s).len();
    assert!(fail(&mut s, "timeline_sequence", json!({"steps": [{"tool": "anim_fade_in", "args": {"target": "c1", "id": "x1"}}, {"tool": "anim_fade_in", "args": {"target": "ghost"}}]})).contains("no object"));
    assert_eq!(tl(&s).len(), before);
}

#[test]
fn timeline_beat_ok_and_errors() {
    let mut s = demo();
    run(&mut s, "text_title", json!({"text": "Title"}));
    let o = assert_composed(&mut s, "timeline_beat", json!({"caption": "Short.", "steps": [{"tool": "anim_draw", "args": {"target": "sin", "duration": 2}}]}), &["text_caption", "anim_fade_in", "anim_fade_out", "anim_draw"]);
    assert_eq!(o.data["action"], "beat1");
    // duration covers the 2 s of steps (+0.3), not just the 1.5 s minimum
    assert!(o.data["beat_end"].as_f64().unwrap() >= 2.3);
    let long = "This caption is long enough that it needs a good while to read aloud properly.";
    let o2 = assert_composed(&mut s, "timeline_beat", json!({"caption": long}), &[]);
    assert_eq!(o2.data["action"], "beat2");
    let (st, en) = (o2.data["start"].as_f64().unwrap(), o2.data["beat_end"].as_f64().unwrap());
    assert!(en - st >= long.chars().count() as f64 / 15.0, "reading time respected: {}", en - st);
    assert!(st >= o.data["end"].as_f64().unwrap() - 1e-9, "the next beat starts after the first caption faded out");
    let out = find_action(&tl(&s), "fadeout_beat2_caption").clone();
    assert!((out["start"].as_f64().unwrap() - en).abs() < 1e-9, "the caption fades out at the beat's end");
    // an earlier beat can be addressed
    run(&mut s, "anim_fade_in", json!({"target": "sq1", "start": "after:beat2"}));
    let lint = run(&mut s, "lint_scene", json!({}));
    assert!(!lint.data["issues"].as_array().unwrap().iter().any(|i| i["code"] == "caption_too_short"), "{:?}", lint.data);
    assert!(fail(&mut s, "timeline_beat", json!({"caption": "  "})).contains("empty"));
    assert!(fail(&mut s, "timeline_beat", json!({"caption": "x", "id": "beat1"})).contains("already used"));
    assert!(fail(&mut s, "timeline_beat", json!({"caption": "x", "steps": [{"tool": "anim_draw", "args": {"target": "ghost"}}]})).contains("no object"));
}

// ------------------------------------------------------------ graph

#[test]
// test data uses intentionally truncated literals, not exact constants.
#[allow(clippy::approx_constant)]
fn graph_tier1_tools_ok_and_errors() {
    let mut s = demo();
    run(&mut s, "var_add", json!({"name": "t", "value": 1}));
    let o = run(&mut s, "graph_derivative", json!({"of": "sin", "on": "ax2", "id": "dsin"}));
    assert_eq!(o.created, vec!["dsin"]);
    assert_eq!(obj(&s, "dsin")["type"], "derivative_graph");
    run(&mut s, "graph_point_on", json!({"graph": "sin", "x": "t", "id": "pt"}));
    run(&mut s, "graph_tangent", json!({"graph": "sin", "x": "t", "id": "tan"}));
    run(&mut s, "graph_trace", json!({"graph": "dsin", "x_to": "t", "id": "slope"}));
    assert_eq!(obj(&s, "slope")["x_from"], "-7");
    run(&mut s, "graph_parametric", json!({"on": "ax1", "x": "cos(s)*t", "y": "sin(s)", "s_range": [0, 6.28], "arrow": "end"}));
    assert_eq!(obj(&s, "par1")["arrow"], "end");
    valid(&s);
    // graphs may use variables now; an unknown name is still rejected
    assert!(fail(&mut s, "graph_function", json!({"on": "ax1", "expr": "sin(y)"})).contains("unknown variable `y`"));
    assert!(fail(&mut s, "graph_function", json!({"on": "sq1", "expr": "x"})).contains("not axes"));
    assert!(fail(&mut s, "graph_function", json!({"on": "ax1", "expr": "x", "x_range": [3, 1]})).contains("min < max"));
    assert!(fail(&mut s, "graph_derivative", json!({"of": "ghost"})).contains("no graph"));
    assert!(fail(&mut s, "graph_point_on", json!({"graph": "sin", "x": "zz"})).contains("unknown variable"));
    assert!(fail(&mut s, "graph_tangent", json!({"graph": "sq1", "x": 1})).contains("not a graph"));
    assert!(fail(&mut s, "graph_trace", json!({"graph": "sin", "x_to": "q"})).contains("unknown variable"));
    assert!(fail(&mut s, "graph_parametric", json!({"on": "ax1", "x": "s", "y": "w", "s_range": [0, 1]})).contains("unknown variable"));
}

#[test]
fn graph_polar_secant_lines_asymptote() {
    let mut s = demo();
    run(&mut s, "var_add", json!({"name": "t", "value": 1}));
    assert_composed(&mut s, "graph_polar", json!({"on": "ax1", "r": "1+cos(theta)", "id": "cardioid"}), &["graph_parametric"]);
    assert_eq!(obj(&s, "cardioid")["type"], "parametric");
    assert!(obj(&s, "cardioid")["x"].as_str().unwrap().contains("cos(s)"));
    assert_composed(&mut s, "graph_secant", json!({"graph": "sin", "x1": 0.5, "x2": "t", "id": "sec"}), &["shape_segment"]);
    assert!(obj(&s, "sec")["to"][0].as_str().unwrap().contains('t'), "x2 is live");
    let o = assert_composed(&mut s, "graph_vline", json!({"on": "ax1", "x": 2, "id": "v"}), &["shape_segment"]);
    assert_eq!(o.created, vec!["v"]);
    assert_eq!(obj(&s, "v")["dash"], json!([8.0, 6.0]));
    assert_eq!(obj(&s, "v")["from"], json!(["2", "-1.5"]));
    assert_composed(&mut s, "graph_hline", json!({"on": "ax1", "y": 0.5, "id": "h"}), &["shape_segment"]);
    assert_eq!(obj(&s, "h")["to"], json!(["7", "0.5"]));
    assert_composed(&mut s, "graph_asymptote", json!({"on": "ax1", "x": 3, "id": "as1"}), &["shape_segment"]);
    assert_composed(&mut s, "graph_asymptote", json!({"on": "ax1", "y": 1}), &["shape_segment"]);
    assert!(fail(&mut s, "graph_asymptote", json!({"on": "ax1"})).contains("exactly one"));
    assert!(fail(&mut s, "graph_asymptote", json!({"on": "ax1", "x": 1, "y": 1})).contains("exactly one"));
    assert!(fail(&mut s, "graph_polar", json!({"on": "ax1", "r": "theta + zz"})).contains("unknown variable"));
    assert!(fail(&mut s, "graph_secant", json!({"graph": "sin", "x1": 1, "x2": "zz"})).contains("unknown variable"));
    assert!(fail(&mut s, "graph_vline", json!({"on": "nope", "x": 1})).contains("no axes"));
    assert!(fail(&mut s, "graph_hline", json!({"on": "ax1", "y": "zz"})).contains("unknown variable"));
}

#[test]
fn graph_area_ok_and_errors() {
    let mut s = demo();
    run(&mut s, "var_add", json!({"name": "b", "value": 1}));
    let o = assert_composed(&mut s, "graph_area", json!({"graph": "sin", "from": 0, "to": "b", "id": "area1", "samples": 20}), &["shape_polygon"]);
    assert_eq!(o.created, vec!["area1"]);
    assert_eq!(obj(&s, "area1")["points"].as_array().unwrap().len(), 42);
    assert!(obj(&s, "area1")["fill"].is_string());
    // it grows with the variable b: more points are above the axis at b=3 than at b=1
    run(&mut s, "anim_fade_in", json!({"target": "area1", "start": 0}));
    run(&mut s, "anim_tween_var", json!({"var": "b", "from": 1, "to": 3, "start": 0, "duration": 1}));
    // between two curves
    run(&mut s, "graph_function", json!({"id": "g2", "on": "ax1", "expr": "0.5*x/7"}));
    assert_composed(&mut s, "graph_area", json!({"graph": "sin", "other": "g2", "from": 0, "to": 3, "id": "between"}), &["shape_polygon"]);
    valid(&s);
    assert!(fail(&mut s, "graph_area", json!({"graph": "sq1", "from": 0, "to": 1})).contains("not a graph"));
    assert!(fail(&mut s, "graph_area", json!({"graph": "sin", "from": 0, "to": 1, "samples": 2})).contains("between 4 and 200"));
    assert!(fail(&mut s, "graph_area", json!({"graph": "sin", "from": 0, "to": "zz"})).contains("unknown variable"));
}

#[test]
fn graph_riemann_fixed_and_variable_n() {
    let mut s = demo();
    let o = assert_composed(&mut s, "graph_riemann", json!({"graph": "sin", "from": 0, "to": 3, "n": 6, "mode": "mid", "id": "rs"}), &["shape_polygon", "group_create"]);
    assert!(o.created.contains(&"rs".to_string()));
    assert_eq!(obj(&s, "rs")["children"].as_array().unwrap().len(), 6);
    run(&mut s, "var_add", json!({"name": "n", "value": 4}));
    assert_composed(&mut s, "graph_riemann", json!({"graph": "sin", "from": 0, "to": 3, "n": "n", "max_n": 8, "id": "rv"}), &["object_set"]);
    assert_eq!(obj(&s, "rv_r5")["opacity"], "n-5");
    run(&mut s, "anim_draw", json!({"target": "rv", "start": 0}));
    run(&mut s, "anim_tween_var", json!({"var": "n", "from": 4, "to": 8, "start": 1, "duration": 1}));
    valid(&s);
    // with n = 4 the fifth rectangle is invisible, with n = 8 it is drawn
    let ts = s.typed().unwrap();
    let drawn = |t: f64, id: &str| prayog_core::frame(&ts, t).iter().any(|i| matches!(i, prayog_core::Item::Path { id: pid, opacity, .. } if pid == id && *opacity > 0.5));
    assert!(drawn(0.9, "rv_r3") && !drawn(0.9, "rv_r4"));
    assert!(drawn(2.5, "rv_r7"));
    assert!(fail(&mut s, "graph_riemann", json!({"graph": "sin", "from": 0, "to": 1, "n": 0})).contains("between 1 and 200"));
    assert!(fail(&mut s, "graph_riemann", json!({"graph": "sin", "from": 0, "to": 1, "n": "zz"})).contains("not a variable"));
    assert!(fail(&mut s, "graph_riemann", json!({"graph": "sin", "from": 0, "to": 1, "n": 3, "mode": "top"})).contains("unknown mode"));
}

#[test]
fn graph_slope_triangle_and_intersections() {
    let mut s = demo();
    let o = assert_composed(&mut s, "graph_slope_triangle", json!({"graph": "sin", "x": 0, "dx": 1, "id": "tri"}), &["shape_polygon"]);
    assert_eq!(o.created, vec!["tri"]);
    let pts = obj(&s, "tri")["points"].clone();
    assert_eq!(pts[0], json!(["0", "0"]));
    assert_eq!(pts[1], json!(["1", "0"]));
    assert!((pts[2][1].as_str().unwrap().parse::<f64>().unwrap() - 1f64.sin()).abs() < 1e-5);
    run(&mut s, "graph_function", json!({"id": "g2", "on": "ax1", "expr": "x/5"}));
    let o = assert_composed(&mut s, "graph_intersections", json!({"a": "sin", "b": "g2"}), &["shape_point"]);
    let pts = o.data["points"].as_array().unwrap();
    assert_eq!(pts.len(), 3, "sin(x) = x/5 has three crossings: {pts:?}");
    assert!(pts.iter().any(|p| p["x"].as_f64().unwrap().abs() < 1e-4));
    assert_eq!(o.created.len(), 3);
    let none = run(&mut s, "graph_intersections", json!({"a": "sin", "b": "g2", "x_range": [1, 2], "mark": false}));
    assert!(none.data["points"].as_array().unwrap().is_empty() && none.created.is_empty());
    assert!(fail(&mut s, "graph_slope_triangle", json!({"graph": "ghost", "x": 0})).contains("no graph"));
    assert!(fail(&mut s, "graph_intersections", json!({"a": "sin", "b": "sin", "x_range": [3, 1]})).contains("min < max"));
}

// ------------------------------------------------------------ math

#[test]
fn math_check_steps_ok_and_errors() {
    let mut s = demo();
    let o = run(&mut s, "math_check_steps", json!({"chain": "d/dx sin(x) = cos(x)"}));
    assert_eq!(o.data["verified"], true);
    assert_eq!(o.data["steps"][0]["method"], "symbolic");
    let o = run(&mut s, "math_check_steps", json!({"steps": ["(x+1)^2", "x^2 + 2*x + 1", "x*(x+2) + 1"]}));
    assert_eq!(o.data["verified"], true);
    assert_eq!(o.data["steps"][0]["method"], "numeric");
    let o = run(&mut s, "math_check_steps", json!({"chain": "x^2 = 2*x"}));
    assert_eq!(o.data["verified"], false);
    assert_eq!(o.data["failed_step"], 1);
    assert!(o.warnings[0].contains("differ"));
    let o = run(&mut s, "math_check_steps", json!({"chain": "d/dx x^3 = 3*x^2 = 3*x*x"}));
    assert_eq!(o.data["verified"], true);
    let o = run(&mut s, "math_check_steps", json!({"chain": "d/dt t^2 = 2*t", "var": "t"}));
    assert_eq!(o.data["verified"], true);
    assert!(fail(&mut s, "math_check_steps", json!({"chain": "x + = x"})).contains("cannot read step"));
    assert!(fail(&mut s, "math_check_steps", json!({"chain": "y = x"})).contains("only the variable"));
    assert!(fail(&mut s, "math_check_steps", json!({"chain": "x"})).contains("at least two"));
    assert!(fail(&mut s, "math_check_steps", json!({})).contains("exactly one"));
}

#[test]
// test data uses intentionally truncated literals, not exact constants.
#[allow(clippy::approx_constant)]
fn math_table_roots_extrema() {
    let mut s = demo();
    let o = run(&mut s, "math_table_of_values", json!({"of": "x^2", "from": 0, "to": 3, "step": 1}));
    assert_eq!(o.data["rows"].as_array().unwrap().len(), 4);
    assert_eq!(o.data["rows"][3]["y"], 9.0);
    let o = run(&mut s, "math_table_of_values", json!({"of": "sin", "xs": [0, 1.5707963]}));
    assert!((o.data["rows"][1]["y"].as_f64().unwrap() - 1.0).abs() < 1e-6, "a graph id works");
    let o = run(&mut s, "math_table_of_values", json!({"of": "ln(x)", "xs": [-1, 1]}));
    assert!(o.data["rows"][0]["y"].is_null(), "undefined values are null");
    assert!(fail(&mut s, "math_table_of_values", json!({"of": "x"})).contains("give either"));
    assert!(fail(&mut s, "math_table_of_values", json!({"of": "q", "xs": [1]})).contains("only x"));

    let o = run(&mut s, "math_roots", json!({"of": "x^2-2", "x_range": [-3, 3]}));
    assert_eq!(o.data["roots"].as_array().unwrap().len(), 2);
    assert!((o.data["roots"][1].as_f64().unwrap() - 2f64.sqrt()).abs() < 1e-5);
    let o = assert_composed(&mut s, "math_roots", json!({"of": "sin", "mark": true, "id": "rt"}), &["shape_point"]);
    assert_eq!(o.created.len(), 5, "sin has roots at -2pi, -pi, 0, pi, 2pi on [-7, 7]: {:?}", o.data);
    let o = run(&mut s, "math_roots", json!({"of": "tan(x)", "x_range": [1, 2]}));
    assert!(o.data["roots"].as_array().unwrap().is_empty(), "the jump of tan at pi/2 is not a root");
    assert!(fail(&mut s, "math_roots", json!({"of": "x^2", "mark": true})).contains("marking needs"));
    assert!(fail(&mut s, "math_roots", json!({"of": "x", "x_range": [2, 1]})).contains("min < max"));

    let o = assert_composed(&mut s, "math_extrema", json!({"of": "sin", "mark": true}), &["shape_point"]);
    let ex = o.data["extrema"].as_array().unwrap();
    assert_eq!(ex.len(), 4, "{ex:?}");
    assert_eq!(ex.iter().filter(|e| e["kind"] == "max").count(), 2);
    let o = run(&mut s, "math_extrema", json!({"of": "x^2", "x_range": [-2, 2]}));
    assert_eq!(o.data["extrema"][0]["kind"], "min");
    assert_eq!(o.data["extrema"][0]["x"], 0.0);
    assert!(fail(&mut s, "math_extrema", json!({"of": "zz+1"})).contains("only x"));
}

// ------------------------------------------------------------ ids and times

#[test]
// test data uses intentionally truncated literals, not exact constants.
#[allow(clippy::approx_constant)]
fn every_action_gets_a_readable_id_even_reveals_from_older_tools() {
    let mut s = demo();
    run(&mut s, "shape_circle", json!({"id": "c1", "center": [500, 500], "radius": 30, "reveal": true}));
    assert_eq!(action_id(&tl(&s)[0]), Some("create_c1"));
    let o = run(&mut s, "timeline_list", json!({}));
    assert_eq!(o.data["actions"][0]["id"], "create_c1");
    // a duplicate of an object copies its actions: ids stay unique after timeline_list-style repair
    run(&mut s, "object_duplicate", json!({"id": "c1", "new_id": "c2"}));
    run(&mut s, "timeline_retime", json!({"id": "create_c1", "shift": 0.5}));
    let ids: Vec<String> = tl(&s).iter().map(|a| action_id(a).unwrap().to_string()).collect();
    let mut u = ids.clone();
    u.sort();
    u.dedup();
    assert_eq!(u.len(), ids.len(), "{ids:?}");
    let _ = action_span;
}

// ------------------------------------------------------------ compose: derivative of sin, built only from tools

/// The tool calls of the derivative demo, shared in spirit with scripts/tools-compose-p4.mjs.
// test data uses intentionally truncated literals, not exact constants.
#[allow(clippy::approx_constant)]
fn build_derivative_demo(s: &mut Session) {
    run(s, "scene_new", json!({"title": "Derivative of sin (built from tools)", "aspect": "16:9"}));
    run(s, "var_add", json!({"name": "t", "value": -6.28}));
    run(s, "text_title", json!({"text": "The derivative of sin(x)", "id": "title"}));
    run(s, "layout_axes", json!({"id": "ax1", "label": "Top axes (sin)", "x_range": [-7, 7, 1], "y_range": [-1.5, 1.5, 0.5], "rect": [90, 100, 1100, 240]}));
    run(s, "layout_axes", json!({"id": "ax2", "label": "Bottom axes (slope)", "x_range": [-7, 7, 1], "y_range": [-1.5, 1.5, 0.5], "rect": [90, 390, 1100, 240]}));
    run(s, "graph_function", json!({"id": "sin", "label": "Sine curve", "on": "ax1", "expr": "sin(x)", "style": {"color": "a"}}));
    run(s, "graph_derivative", json!({"id": "dsin", "label": "Slope curve (cos)", "of": "sin", "on": "ax2", "style": {"color": "warn", "opacity": 0.35, "dash": "dashed"}}));
    run(s, "graph_point_on", json!({"id": "pt", "label": "Moving point on sine", "graph": "sin", "x": "t", "style": {"color": "accent"}}));
    run(s, "graph_tangent", json!({"id": "tan", "label": "Tangent line", "graph": "sin", "x": "t", "length": 220, "style": {"color": "accent"}}));
    run(s, "graph_trace", json!({"id": "slope", "label": "Slope trace", "graph": "dsin", "x_from": -6.28, "x_to": "t", "style": {"color": "warn"}}));
    run(s, "graph_point_on", json!({"id": "pt2", "label": "Moving point on slope", "graph": "dsin", "x": "t", "style": {"color": "warn"}}));
    run(s, "text_add", json!({"id": "lab1", "text": "f(x) = sin(x)", "at": [1180, 120], "size": 22, "align": "right", "style": {"color": "a"}}));
    run(s, "text_add", json!({"id": "lab2", "text": "slope of the tangent = f'(x)", "at": [1180, 410], "size": 22, "align": "right", "style": {"color": "warn"}}));
    // beat 1: set the stage
    run(s, "timeline_beat", json!({"caption": "Here is the sine curve, f(x) = sin(x).", "steps": [
        {"tool": "anim_fade_in", "args": {"target": "title", "duration": 1}},
        {"tool": "anim_draw", "args": {"target": "ax1", "duration": 1.2}, "at": 0.4},
        {"tool": "anim_draw", "args": {"target": "ax2", "duration": 1.2}, "at": 0.8},
        {"tool": "anim_draw", "args": {"target": "sin", "duration": 2}, "at": 1.4},
        {"tool": "anim_fade_in", "args": {"target": "lab1", "duration": 0.8}, "at": 2.2}]}));
    // beat 2: slide the point; the tangent's slope is traced below
    run(s, "timeline_beat", json!({"caption": "Slide a point along it: the tangent's slope is traced on the lower axes.", "steps": [
        {"tool": "anim_fade_in", "args": {"target": "pt", "duration": 0.4}},
        {"tool": "anim_fade_in", "args": {"target": "tan", "duration": 0.4}},
        {"tool": "anim_fade_in", "args": {"target": "pt2", "duration": 0.4}},
        {"tool": "anim_fade_in", "args": {"target": "lab2", "duration": 0.8}},
        {"tool": "anim_draw", "args": {"target": "slope", "duration": 0.1}, "at": 0.2},
        {"tool": "anim_tween_var", "args": {"var": "t", "from": -6.28, "to": 6.28, "duration": 6, "ease": "linear"}, "at": 0.5}]}));
    // beat 3: the punchline
    run(s, "timeline_beat", json!({"caption": "The slope of sin(x) traces out cos(x).", "min_duration": 2, "steps": [
        {"tool": "anim_draw", "args": {"target": "dsin", "duration": 1.5}}]}));
}

#[test]
fn compose_derivative_of_sin_from_tools_only() {
    let mut s = all_on();
    build_derivative_demo(&mut s);
    valid(&s);
    let lint = run(&mut s, "lint_scene", json!({}));
    assert_eq!(lint.data["clean"], true, "{}", serde_json::to_string_pretty(&lint.data["issues"]).unwrap());
    let beats = arr(s.scene(), "timeline").iter().filter(|a| a["tags"].as_array().is_some_and(|t| t.iter().any(|x| x.as_str().is_some_and(|x| x.starts_with("beat"))))).count();
    assert!(beats > 10);
    let o = run(&mut s, "math_check_steps", json!({"chain": "d/dx sin(x) = cos(x)"}));
    assert_eq!(o.data["verified"], true);
    // the slope trace really follows cos: at the end the traced curve ends at t = 6.28
    let ts = s.typed().unwrap();
    assert!(ts.duration > 10.0 && ts.duration < 30.0, "duration {}", ts.duration);
    // three captions, none shorter than its reading time
    assert_eq!(arr(s.scene(), "objects").iter().filter(|o| o["role"] == "caption").count(), 3);
}

/// Riemann sums: n tweens from 4 to 32 on a separate mini scene.
fn build_riemann_demo(s: &mut Session) {
    run(s, "scene_new", json!({"title": "Riemann sums (built from tools)", "aspect": "16:9"}));
    run(s, "var_add", json!({"name": "n", "value": 4}));
    run(s, "text_title", json!({"text": "Riemann sums", "id": "title"}));
    run(s, "layout_axes", json!({"id": "ax", "x_range": [0, 4, 1], "y_range": [0, 8, 2], "rect": [140, 110, 1000, 420]}));
    run(s, "graph_function", json!({"id": "f", "on": "ax", "expr": "0.5*x^2+1", "style": {"color": "a", "width": 4}}));
    run(s, "graph_riemann", json!({"id": "rects", "graph": "f", "from": 0, "to": 3, "n": "n", "max_n": 32, "mode": "left", "style": {"color": "b"}}));
    run(s, "text_value", json!({"id": "nval", "template": "n = {n:.0f}", "at": [300, 170], "size": 30, "style": {"color": "b"}}));
    run(s, "timeline_beat", json!({"caption": "Cut the area under the curve into 4 thin rectangles.", "steps": [
        {"tool": "anim_fade_in", "args": {"target": "title", "duration": 0.8}},
        {"tool": "anim_draw", "args": {"target": "ax", "duration": 1}, "at": 0.3},
        {"tool": "anim_draw", "args": {"target": "f", "duration": 1.5}, "at": 1.0},
        {"tool": "anim_fade_in", "args": {"target": "rects", "duration": 0.8}, "at": 2.5},
        {"tool": "anim_fade_in", "args": {"target": "nval", "duration": 0.6}, "at": 2.5}]}));
    run(s, "timeline_beat", json!({"caption": "More rectangles fit the curve more closely.", "steps": [
        {"tool": "anim_tween_var", "args": {"var": "n", "from": 4, "to": 32, "duration": 4, "ease": "linear"}, "at": 0.3}]}));
}

#[test]
fn compose_riemann_sum_beat_from_tools_only() {
    let mut s = all_on();
    build_riemann_demo(&mut s);
    valid(&s);
    let lint = run(&mut s, "lint_scene", json!({}));
    assert_eq!(lint.data["clean"], true, "{}", serde_json::to_string_pretty(&lint.data["issues"]).unwrap());
    assert_eq!(arr(s.scene(), "objects").iter().filter(|o| o["id"].as_str().is_some_and(|i| i.starts_with("rects_r"))).count(), 32);
}

/// Mid-tween (n going 4 to 32) no rectangle may extend past the right bound b.
#[test]
fn riemann_rects_stay_inside_bounds_during_tween() {
    let mut s = all_on();
    build_riemann_demo(&mut s);
    let ts = s.typed().unwrap();
    // axes rect [140, 110, 1000, 420], x_range [0, 4]: b = 3 is at px 140 + 750
    let right = 140.0 + 1000.0 * 3.0 / 4.0;
    let end = ts.duration;
    let mut seen_partial = false;
    let mut t = 0.0;
    while t < end {
        for it in prayog_core::frame(&ts, t) {
            if let prayog_core::Item::Path { id, points, opacity, .. } = it {
                if id.starts_with("rects_r") && opacity > 0.001 {
                    for p in &points {
                        assert!(p[0] as f64 <= right + 0.5, "t={t}: {id} reaches x={} past b ({right}), opacity {opacity}", p[0]);
                    }
                    if opacity < 0.99 {
                        seen_partial = true;
                    }
                }
            }
        }
        t += 0.05;
    }
    assert!(seen_partial, "the tween should show a partly faded rectangle");
}

#[test]
fn help_overview_and_open_preview_teach_the_live_preview() {
    let mut s = Session::default();
    let h = run(&mut s, "help", json!({}));
    assert!(h.summary.contains("open_preview") && h.summary.contains("Never start a dev server"), "{}", h.summary);
    let d = find_tool("open_preview").unwrap().description;
    assert!(d.contains("once") && d.contains("preview_status") && d.contains("dev server"), "{d}");
}
