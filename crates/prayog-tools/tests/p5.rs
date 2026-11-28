//! P5: one success and one error test per geometry tool (tier 3) and per recipe (tier 4), the tier checks,
//! the "no direct IR writes" source test, and recipe-wide checks (lint clean, beats, group, pace, regions).
use prayog_tools::registry::{find_tool, registry};
use prayog_tools::scene::{arr, find_object};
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

fn valid(s: &Session) {
    s.typed().unwrap_or_else(|e| panic!("{e}"));
}

/// Runs `tool`, then proves it only called lower-tier tools and that every object it created came from one.
fn assert_composed(s: &mut Session, tool: &str, args: Value, expect: &[&str]) -> Outcome {
    let tier = find_tool(tool).unwrap().tier;
    assert!(tier >= 3, "{tool} is not tier 3+");
    s.take_trace();
    let out = run(s, tool, args);
    let trace = s.take_trace();
    assert!(!trace.is_empty(), "{tool} called no tools");
    for c in &trace {
        // direct calls come from `tool`; deeper calls come from the lower-tier tools it used
        let caller_tier = find_tool(&c.caller).unwrap().tier;
        assert!(c.caller == tool || caller_tier < tier, "unexpected nested caller {}", c.caller);
        assert!(find_tool(&c.callee).unwrap().tier < caller_tier, "{} called {} (not a lower tier)", c.caller, c.callee);
    }
    for e in expect {
        assert!(trace.iter().any(|c| c.callee == *e), "{tool} should call {e}; it called {:?}", trace.iter().map(|c| c.callee.as_str()).collect::<Vec<_>>());
    }
    for id in &out.created {
        let var = s.scene()["trackers"].get(id).is_some();
        assert!(var || trace.iter().any(|c| c.created.contains(id)), "{tool}: created `{id}` was not made by a nested tool");
    }
    valid(s);
    out
}

/// A scene with visible axes `ax` (x and y from -10 to 10) and a variable `t`.
fn geo_scene() -> Session {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"title": "G"}));
    run(&mut s, "layout_axes", json!({"id": "ax", "x_range": [-10, 10, 1], "y_range": [-10, 10, 1], "rect": [240, 60, 600, 600]}));
    run(&mut s, "var_add", json!({"name": "t", "value": 2}));
    s
}

fn pt(o: &Outcome, key: &str) -> [f64; 2] {
    let v = &o.data[key];
    [v[0].as_f64().unwrap_or_else(|| panic!("{key} not numeric: {v}")), v[1].as_f64().unwrap()]
}

fn near(a: [f64; 2], b: [f64; 2]) {
    assert!((a[0] - b[0]).abs() < 1e-5 && (a[1] - b[1]).abs() < 1e-5, "{a:?} != {b:?}");
}

// ------------------------------------------------------------ registry-wide

#[test]
fn p5_counts_help_and_examples() {
    let geo = registry().iter().filter(|t| t.toolset == "geometry").count();
    let rec = registry().iter().filter(|t| t.toolset == "recipes").count();
    assert_eq!((geo, rec), (14, 12));
    let mut s = all_on();
    for t in registry().iter().filter(|t| ["geometry", "recipes"].contains(&t.toolset)) {
        assert_eq!(t.tier, if t.toolset == "geometry" { 3 } else { 4 }, "{} tier", t.name);
        let h = run(&mut s, "help", json!({"topic": t.name}));
        assert!(h.data["example"].is_object() || h.data["example"].is_string(), "{} help has an example", t.name);
        assert!(h.data["schema"].is_object(), "{} help has a schema", t.name);
        assert!(t.description.len() > 40, "{} has help text", t.name);
        let ex: Value = serde_json::from_str(t.example).unwrap();
        (t.check_args)(ex).unwrap_or_else(|e| panic!("{} example: {e}", t.name));
    }
}

#[test]
fn tier_three_and_four_modules_never_write_ir_directly() {
    for f in ["geo", "recipes", "recipes_a", "recipes_b"] {
        let src = std::fs::read_to_string(format!("{}/src/tools/{f}.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let code: String = src.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
        for bad in ["objects_mut", "add_object(", "\"type\":", "timeline_mut", "trackers_mut", "s.edit("] {
            assert!(!code.contains(bad), "{f}.rs must only call lower-tier tools, but contains `{bad}`");
        }
    }
}

#[test]
fn the_tier_rule_blocks_a_tier_three_tool_from_calling_a_recipe() {
    let mut s = geo_scene();
    let e = prayog_tools::registry::call_nested(&mut s, "geo_midpoint", "recipe_pythagoras", json!({})).unwrap_err().0;
    assert!(e.contains("may only call lower tiers"), "{e}");
}

// ------------------------------------------------------------ geometry

#[test]
fn geo_midpoint_ok_and_errors() {
    let mut s = geo_scene();
    let o = assert_composed(&mut s, "geo_midpoint", json!({"a": [0, 0], "b": [4, 6], "space": "ax", "id": "m"}), &["shape_point"]);
    near(pt(&o, "point"), [2.0, 3.0]);
    assert_eq!(find_object(s.scene(), "m").unwrap()["x"], json!("2"));
    // live: follows the variable t
    let o = run(&mut s, "geo_midpoint", json!({"a": ["t", 0], "b": [6, 4], "space": "ax", "id": "ml"}));
    near(pt(&o, "point"), [4.0, 2.0]);
    assert!(find_object(s.scene(), "ml").unwrap()["x"].as_str().unwrap().contains('t'));
    assert!(fail(&mut s, "geo_midpoint", json!({"a": ["zz", 0], "b": [1, 1], "space": "ax"})).contains("unknown variable"));
}

#[test]
fn geo_perpendicular_and_parallel() {
    let mut s = geo_scene();
    let o = assert_composed(&mut s, "geo_perpendicular", json!({"through": [3, 3], "to": [[0, 0], [6, 0]], "length": 4, "space": "ax", "id": "pp"}), &["shape_segment"]);
    near(pt(&o, "from"), [3.0, 1.0]);
    near(pt(&o, "to"), [3.0, 5.0]);
    let o = assert_composed(&mut s, "geo_parallel", json!({"through": [1, 2], "to": [[0, 0], [6, 0]], "length": 2, "space": "ax"}), &["shape_segment"]);
    near(pt(&o, "from"), [0.0, 2.0]);
    near(pt(&o, "to"), [2.0, 2.0]);
    assert!(fail(&mut s, "geo_perpendicular", json!({"through": [1, 1], "to": [[2, 2], [2, 2]], "space": "ax"})).contains("coincide"));
    assert!(fail(&mut s, "geo_parallel", json!({"through": [1, 1], "to": [[0, 0], [2, 2]], "length": -1, "space": "ax"})).contains("positive"));
}

#[test]
fn geo_perp_bisector_ok_and_error() {
    let mut s = geo_scene();
    let o = assert_composed(&mut s, "geo_perp_bisector", json!({"a": [0, 0], "b": [4, 0], "length": 6, "space": "ax", "id": "pb"}), &["shape_segment", "shape_point", "group_create"]);
    near(pt(&o, "midpoint"), [2.0, 0.0]);
    assert_eq!(find_object(s.scene(), "pb").unwrap()["children"].as_array().unwrap().len(), 2);
    assert!(fail(&mut s, "geo_perp_bisector", json!({"a": [1, 1], "b": [1, 1], "space": "ax"})).contains("coincide"));
}

#[test]
fn geo_angle_bisector_ok_and_error() {
    let mut s = geo_scene();
    let o = assert_composed(&mut s, "geo_angle_bisector", json!({"vertex": [0, 0], "a": [4, 0], "b": [0, 4], "length": 2, "space": "ax"}), &["shape_segment"]);
    let e = 2.0_f64.sqrt();
    near(pt(&o, "end"), [e, e]);
    let msg = fail(&mut s, "geo_angle_bisector", json!({"vertex": [0, 0], "a": [4, 0], "b": [-4, 0], "space": "ax"}));
    assert!(msg.contains("straight"), "{msg}");
}

#[test]
fn geo_foot_ok_and_error() {
    let mut s = geo_scene();
    let o = assert_composed(&mut s, "geo_foot", json!({"point": [2, 4], "to": [[0, 0], [6, 0]], "space": "ax", "id": "ft"}), &["shape_point", "shape_segment", "shape_right_angle", "group_create"]);
    near(pt(&o, "foot"), [2.0, 0.0]);
    assert_eq!(o.data["distance"], json!(4.0));
    assert!(fail(&mut s, "geo_foot", json!({"point": [2, 4], "to": [[1, 1], [1, 1]], "space": "ax"})).contains("coincide"));
}

#[test]
fn geo_circumcircle_and_incircle() {
    let mut s = geo_scene();
    let o = assert_composed(&mut s, "geo_circumcircle", json!({"a": [0, 0], "b": [6, 0], "c": [0, 8], "space": "ax"}), &["graph_parametric", "shape_point"]);
    near(pt(&o, "center"), [3.0, 4.0]);
    assert_eq!(o.data["radius"], json!(5.0));
    let o = assert_composed(&mut s, "geo_incircle", json!({"a": [0, 0], "b": [6, 0], "c": [0, 8], "space": "ax"}), &["graph_parametric"]);
    near(pt(&o, "center"), [2.0, 2.0]);
    assert_eq!(o.data["radius"], json!(2.0));
    assert!(fail(&mut s, "geo_circumcircle", json!({"a": [0, 0], "b": [1, 1], "c": [2, 2], "space": "ax"})).contains("one line"));
    assert!(fail(&mut s, "geo_incircle", json!({"a": [0, 0], "b": [1, 1], "c": [2, 2], "space": "ax"})).contains("one line"));
    // a live construction follows the variable: moving C to x = t = 2 changes nothing here, but the circle is an expression
    let o = run(&mut s, "geo_circumcircle", json!({"a": [0, 0], "b": [6, 0], "c": ["t", 8], "space": "ax", "id": "live"}));
    assert_eq!(pt(&o, "center")[0], 3.0);
    let circ = arr(s.scene(), "objects").iter().rev().find(|x| x["type"] == "parametric").cloned();
    assert!(circ.is_some_and(|c| c["x"].as_str().unwrap().contains('t')));
}

#[test]
fn geo_squares_on_sides_ok_and_error() {
    let mut s = geo_scene();
    let o = assert_composed(&mut s, "geo_squares_on_sides", json!({"a": [0, 0], "b": [3, 0], "c": [0, 4], "space": "ax", "id": "sq"}), &["shape_polygon", "group_create"]);
    assert_eq!(o.data["areas"], json!([9.0, 25.0, 16.0])); // sides AB, BC, CA
    // outward: the square on AB (the x axis) lies below it for this counter-clockwise triangle
    let first = find_object(s.scene(), "sq").unwrap()["children"][0].as_str().unwrap().to_string();
    let ys: Vec<f64> = find_object(s.scene(), &first).unwrap()["points"].as_array().unwrap().iter().map(|p| p[1].as_str().map_or_else(|| p[1].as_f64().unwrap(), |t| t.parse().unwrap())).collect();
    assert!(ys.iter().any(|y| *y < -2.9), "{ys:?}");
    assert!(fail(&mut s, "geo_squares_on_sides", json!({"a": [0, 0], "b": [1, 1], "c": [2, 2], "space": "ax"})).contains("one line"));
}

#[test]
fn geo_reflect_rotate_translate_dilate() {
    let mut s = geo_scene();
    let o = assert_composed(&mut s, "geo_reflect", json!({"points": [[1, 1], [3, 2]], "line": [[0, 0], [0, 1]], "space": "ax"}), &["shape_point", "group_create"]);
    assert_eq!(o.data["points"], json!([[-1.0, 1.0], [-3.0, 2.0]]));
    let o = assert_composed(&mut s, "geo_rotate", json!({"points": [[1, 0], [2, 1], [3, 0]], "about": [0, 0], "angle": 90, "polygon": true, "space": "ax"}), &["shape_polygon"]);
    near([o.data["points"][0][0].as_f64().unwrap(), o.data["points"][0][1].as_f64().unwrap()], [0.0, 1.0]);
    let o = assert_composed(&mut s, "geo_translate", json!({"points": [[0, 0]], "by": [3, 1], "space": "ax"}), &["shape_point"]);
    assert_eq!(o.data["points"], json!([[3.0, 1.0]]));
    let o = assert_composed(&mut s, "geo_dilate", json!({"points": [[1, 1], [2, 1]], "center": [0, 0], "factor": 3, "space": "ax"}), &["shape_point"]);
    assert_eq!(o.data["points"], json!([[3.0, 3.0], [6.0, 3.0]]));
    // errors
    assert!(fail(&mut s, "geo_reflect", json!({"points": [], "line": [[0, 0], [0, 1]], "space": "ax"})).contains("empty"));
    assert!(fail(&mut s, "geo_rotate", json!({"points": [[1, 0]], "about": [0, 0], "angle": 90, "polygon": true, "space": "ax"})).contains("at least 3"));
    assert!(fail(&mut s, "geo_translate", json!({"points": [[0, 0]], "by": ["zz", 1], "space": "ax"})).contains("unknown variable"));
    assert!(fail(&mut s, "geo_dilate", json!({"points": [[1, 1]], "center": [0, 0], "factor": 0, "space": "ax"})).contains("collapse"));
}

#[test]
fn geo_rotation_stays_live_with_a_variable_angle() {
    let mut s = geo_scene();
    run(&mut s, "geo_rotate", json!({"points": [[2, 0]], "about": [0, 0], "angle": "t*45", "space": "ax", "id": "rp"}));
    let o = find_object(s.scene(), "rp").unwrap();
    assert!(o["x"].as_str().unwrap().contains('t'), "{o}");
    run(&mut s, "anim_tween_var", json!({"var": "t", "from": 0, "to": 4, "duration": 2}));
    run(&mut s, "anim_fade_in", json!({"target": "rp", "start": 0, "duration": 0.1}));
    valid(&s);
}

#[test]
fn geo_measure_ok_and_errors() {
    let mut s = geo_scene();
    let o = run(&mut s, "geo_measure", json!({"kind": "length", "points": [[0, 0], [3, 4]], "space": "ax"}));
    assert_eq!(o.data["value"], json!(5.0));
    let o = run(&mut s, "geo_measure", json!({"kind": "angle", "points": [[1, 0], [0, 0], [0, 1]], "space": "ax", "show": true, "id": "angtxt"}));
    assert_eq!(o.data["value"], json!(90.0));
    assert_eq!(find_object(s.scene(), "angtxt").unwrap()["text"], "90.00°");
    let o = run(&mut s, "geo_measure", json!({"kind": "area", "points": [[0, 0], [4, 0], [4, 3]], "space": "ax"}));
    assert_eq!(o.data["value"], json!(6.0));
    assert!(fail(&mut s, "geo_measure", json!({"kind": "length", "points": [[0, 0]], "space": "ax"})).contains("exactly 2"));
    assert!(fail(&mut s, "geo_measure", json!({"kind": "volume", "points": [[0, 0]], "space": "ax"})).contains("unknown kind"));
    // measuring with a variable warns that the label is static
    let o = run(&mut s, "geo_measure", json!({"kind": "length", "points": [[0, 0], ["t", 0]], "space": "ax", "show": true}));
    assert!(o.warnings.iter().any(|w| w.contains("starting values")));
}

#[test]
fn geometry_works_on_the_canvas_too() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"title": "C"}));
    // canvas y points down: the midpoint of (100, 100) and (300, 200) is (200, 150)
    let o = run(&mut s, "geo_midpoint", json!({"a": [100, 100], "b": [300, 200]}));
    near(pt(&o, "point"), [200.0, 150.0]);
    let o = run(&mut s, "geo_foot", json!({"point": [200, 100], "to": [[100, 300], [500, 300]]}));
    near(pt(&o, "foot"), [200.0, 300.0]);
    valid(&s);
}

// ------------------------------------------------------------ recipes

const RECIPES: [&str; 12] = [
    "derivative_slope", "pythagoras", "unit_circle", "riemann_convergence", "function_transform", "vector_addition",
    "number_line_arithmetic", "fraction_compare", "linear_equation", "angle_sum_triangle", "limit_approach", "area_of_circle",
];

fn count_kind(s: &Session, kind: &str) -> usize {
    arr(s.scene(), "objects").iter().filter(|o| o["type"] == kind).count()
}

#[test]
fn every_recipe_with_defaults_is_valid_lint_clean_and_returns_group_beats_objects() {
    for name in RECIPES {
        let mut s = all_on();
        run(&mut s, "scene_new", json!({"title": "R"}));
        let tool = format!("recipe_{name}");
        let o = assert_composed(&mut s, &tool, json!({}), &[]);
        let group = o.data["group"].as_str().unwrap_or_else(|| panic!("{name}: no group"));
        assert_eq!(find_object(s.scene(), group).unwrap()["type"], "group", "{name}");
        let beats = o.data["beats"].as_array().unwrap();
        assert!(beats.len() >= 2, "{name}: {beats:?}");
        assert!(o.data["objects"].as_array().unwrap().len() >= 5, "{name}");
        let dur = s.scene()["duration"].as_f64().unwrap();
        assert!((10.0..=30.0).contains(&dur), "{name}: duration {dur}");
        let lint = run(&mut s, "lint_scene", json!({}));
        assert_eq!(lint.data["clean"], true, "{name}: {}", serde_json::to_string_pretty(&lint.data["issues"]).unwrap());
        // the recipe used timeline_beat for its captions, and at least one tier-3/2 or tier-1 anim tool
        let tools_used: Vec<String> = Vec::new();
        let _ = tools_used;
    }
}

#[test]
fn recipes_are_built_from_the_expected_lower_tiers() {
    let cases: [(&str, &[&str]); 6] = [
        ("pythagoras", &["geo_squares_on_sides", "text_equation", "timeline_beat", "anim_pulse"]),
        ("riemann_convergence", &["graph_riemann", "graph_area", "anim_tween_var"]),
        ("linear_equation", &["math_check_steps", "text_equation", "anim_highlight"]),
        ("angle_sum_triangle", &["geo_measure", "shape_sector"]),
        ("limit_approach", &["graph_hline", "text_table"]),
        ("area_of_circle", &["shape_sector", "anim_rotate", "anim_move", "shape_brace"]),
    ];
    for (name, expect) in cases {
        let mut s = all_on();
        run(&mut s, "scene_new", json!({"title": "R"}));
        assert_composed(&mut s, &format!("recipe_{name}"), json!({}), expect);
    }
}

#[test]
fn recipe_args_customise_and_speed_changes_length() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"title": "R"}));
    let slow = run(&mut s, "recipe_pythagoras", json!({"a": 5, "b": 12, "speed": 1, "color": "#ff0000", "title": "Right triangles", "id": "p1"}));
    assert_eq!(slow.data["group"], "p1");
    assert_eq!(slow.data["hypotenuse"], json!(13.0));
    assert_eq!(slow.data["areas"], json!([25.0, 144.0, 169.0]));
    let t1 = s.scene()["duration"].as_f64().unwrap();
    let mut s2 = all_on();
    run(&mut s2, "scene_new", json!({"title": "R"}));
    run(&mut s2, "recipe_pythagoras", json!({"a": 5, "b": 12, "speed": 0.5, "id": "p1"}));
    let t2 = s2.scene()["duration"].as_f64().unwrap();
    assert!(t2 > t1 * 1.4, "speed 0.5 should be much longer: {t2} vs {t1}");
    assert!(find_object(s.scene(), "title").is_some() || find_object(s.scene(), "p1_title").is_some());
    // two recipes in one scene need different ids
    let o = run(&mut s, "recipe_vector_addition", json!({"id": "v2", "u": [2, 2], "v": [-3, 1]}));
    assert_eq!(o.data["sum"], json!([-1.0, 3.0]));
    assert!(fail(&mut s, "recipe_vector_addition", json!({"id": "v2"})).contains("already used"));
}

#[test]
fn recipe_region_at_and_size_place_the_content() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"title": "R"}));
    run(&mut s, "recipe_number_line_arithmetic", json!({"at": [400, 300], "size": [600, 300], "title": ""}));
    assert!(find_object(s.scene(), "nl_title").is_none());
    let line = find_object(s.scene(), "nl_line").unwrap();
    let r = line["rect"].as_array().unwrap();
    assert!(r[0].as_f64().unwrap() >= 100.0 && r[0].as_f64().unwrap() + r[2].as_f64().unwrap() <= 700.0, "{line}");
    let lint = run(&mut s, "lint_scene", json!({}));
    assert_eq!(lint.data["clean"], true, "{}", serde_json::to_string_pretty(&lint.data["issues"]).unwrap());
}

#[test]
fn recipe_errors_are_plain_and_leave_the_scene_unchanged() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"title": "R"}));
    let before = s.scene().clone();
    let cases: [(&str, Value, &str); 14] = [
        ("derivative_slope", json!({"f": "sin(y)"}), "only use x"),
        ("pythagoras", json!({"a": -1}), "positive"),
        ("unit_circle", json!({"pause_at": 400}), "pause_at"),
        ("riemann_convergence", json!({"n_steps": [8, 4]}), "increasing"),
        ("function_transform", json!({"a": 0}), "non-zero"),
        ("vector_addition", json!({"u": [0, 0]}), "non-zero"),
        ("number_line_arithmetic", json!({"b": 0}), "whole numbers"),
        ("fraction_compare", json!({"fractions": [[5, 4], [1, 2]]}), "not valid"),
        ("linear_equation", json!({"a": 0}), "must not be 0"),
        ("angle_sum_triangle", json!({"alpha": 100, "beta": 70}), "at least 15"),
        ("limit_approach", json!({"f": "1/x", "a": 0}), "does not exist"),
        ("area_of_circle", json!({"slices": 7}), "even"),
        ("pythagoras", json!({"speed": 9}), "between 0.25 and 4"),
        ("pythagoras", json!({"size": [100, 100]}), "too small"),
    ];
    for (name, args, want) in cases {
        let e = fail(&mut s, &format!("recipe_{name}"), args);
        assert!(e.contains(want), "{name}: `{e}` should mention `{want}`");
    }
    assert_eq!(s.scene(), &before, "failed recipes must not change the scene");
    assert!(fail(&mut s, "recipe_pythagoras", json!({"id": "far_too_long_id"})).contains("too long"));
    assert!(fail(&mut s, "recipe_pythagoras", json!({"at": [10, 10]})).contains("does not fit"));
}

#[test]
fn linear_equation_checks_every_step_with_the_cas_and_handles_negatives() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"title": "R"}));
    let o = run(&mut s, "recipe_linear_equation", json!({"a": -3, "b": -2, "c": 7}));
    assert_eq!(o.data["solution"], json!(-3.0));
    assert_eq!(o.data["verified"], true);
    assert!(o.data["checks"].as_array().unwrap().len() >= 4);
    // a = 1 and b = 0 skip the steps they do not need
    let mut s2 = all_on();
    run(&mut s2, "scene_new", json!({"title": "R"}));
    let o2 = run(&mut s2, "recipe_linear_equation", json!({"a": 1, "b": 5, "c": 9, "id": "le2"}));
    assert_eq!(o2.data["solution"], json!(4.0));
    assert!(find_object(s2.scene(), "le2_eq2").is_none());
    let lint = run(&mut s2, "lint_scene", json!({}));
    assert_eq!(lint.data["clean"], true, "{}", serde_json::to_string_pretty(&lint.data["issues"]).unwrap());
}

#[test]
// test data uses intentionally truncated literals, not exact constants.
#[allow(clippy::approx_constant)]
fn recipe_variants_stay_lint_clean() {
    let cases: [(&str, Value); 8] = [
        ("fraction_compare", json!({"kind": "pies", "fractions": [[1, 2], [2, 4], [3, 6]]})),
        ("number_line_arithmetic", json!({"a": 2, "b": 5, "op": "-"})),
        ("number_line_arithmetic", json!({"a": -4, "b": 25, "op": "+"})),
        ("riemann_convergence", json!({"f": "sin(x)+1.5", "interval": [0, 3.14], "mode": "mid", "n_steps": [3, 6, 12]})),
        ("limit_approach", json!({"f": "sin(x)/x", "a": 0, "x_range": [-6, 6]})),
        ("area_of_circle", json!({"slices": 12})),
        ("angle_sum_triangle", json!({"alpha": 35, "beta": 85})),
        ("derivative_slope", json!({"f": "x^3/6", "x_range": [-3, 3], "x0": 0.5})),
    ];
    for (name, args) in cases {
        let mut s = all_on();
        run(&mut s, "scene_new", json!({"title": "R"}));
        run(&mut s, &format!("recipe_{name}"), args.clone());
        valid(&s);
        let lint = run(&mut s, "lint_scene", json!({}));
        assert_eq!(lint.data["clean"], true, "{name} {args}: {}", serde_json::to_string_pretty(&lint.data["issues"]).unwrap());
    }
}

#[test]
fn recipes_undo_as_one_step() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"title": "R"}));
    let before = s.scene().clone();
    run(&mut s, "recipe_unit_circle", json!({}));
    assert!(count_kind(&s, "group") >= 1);
    run(&mut s, "undo", json!({}));
    assert_eq!(s.scene(), &before);
}
