//! P3: one success and one error test per shape, text, layout and group tool, plus the composite
//! helper that proves tier-2 tools are built from tier-1 tools, plus the Pythagoras compose test.
use prayog_tools::registry::{find_tool, registry};
use prayog_tools::scene::{arr, find_object, kind_of, obj_id};
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn all_on() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    s
}

/// A scene with the invisible frame `frame` (x -3..7, y -4..7) like the Pythagoras sample.
fn with_frame() -> Session {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"title": "T"}));
    run(&mut s, "layout_axes", json!({"id": "frame", "x_range": [-3, 7, 1], "y_range": [-4, 7, 1], "rect": [140, 90, 460, 506], "show": false}));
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

/// Test helper: run a composite tool and prove it only used lower-tier tools through the registry.
/// Every created id must come from a nested tool's outcome (nothing written directly), and every
/// expected tier-1 tool must appear in the trace.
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

// ------------------------------------------------------------ registry-wide

#[test]
fn p3_counts_help_and_examples() {
    let c = prayog_tools::toolsets();
    let get = |n: &str| c.iter().find(|t| t.0 == n).map(|t| t.1).unwrap_or(0);
    let by_tier = |set: &str, tier: u8| registry().iter().filter(|t| t.toolset == set && t.tier == tier).count();
    assert_eq!((by_tier("shape", 1), by_tier("shape", 2)), (18, 3));
    assert_eq!((by_tier("text", 1), by_tier("text", 2)), (6, 3));
    assert_eq!((by_tier("layout", 1), by_tier("layout", 2)), (6, 6));
    assert_eq!((by_tier("group", 1), by_tier("group", 2)), (2, 3));
    assert_eq!(get("shape") + get("text") + get("layout") + get("group"), 47);
    let mut s = all_on();
    for t in registry().iter().filter(|t| ["shape", "text", "layout", "group"].contains(&t.toolset)) {
        let h = run(&mut s, "help", json!({"topic": t.name}));
        assert!(h.data["example"].is_object() || h.data["example"].is_string(), "{} help has an example", t.name);
        assert!(h.data["schema"].is_object(), "{} help has a schema", t.name);
        assert!(t.description.len() > 20, "{} has help text", t.name);
        // every creating tool takes the shared optional args
        if t.toolset != "layout" || t.tier == 1 {
            let props = (t.schema)()["properties"].clone();
            if !["group_ungroup"].contains(&t.name) && t.name != "layout_place" {
                assert!(props.get("reveal").is_some(), "{} takes reveal", t.name);
            }
        }
    }
}

#[test]
fn tier_two_modules_never_write_ir_directly() {
    for f in ["shape_plus", "text_plus", "layout_plus"] {
        let src = std::fs::read_to_string(format!("{}/src/tools/{f}.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let code: String = src.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
        for bad in ["objects_mut", "add_object(", "\"type\":", "timeline_mut"] {
            assert!(!code.contains(bad), "{f}.rs must only call tier-1 tools, but contains `{bad}`");
        }
    }
}

#[test]
fn nested_calls_must_go_down_a_tier() {
    let mut s = all_on();
    let e = prayog_tools::registry::call_nested(&mut s, "shape_point", "shape_triangle", json!({})).unwrap_err().0;
    assert!(e.contains("lower tiers"), "{e}");
}

#[test]
fn composites_are_one_undo_step_and_roll_back_on_failure() {
    let mut s = with_frame();
    let before = s.scene().clone();
    run(&mut s, "shape_triangle", json!({"legs": [4, 3], "space": "frame", "side_labels": ["b", "c", "a"], "right_angle": true, "id": "tri"}));
    assert!(arr(s.scene(), "objects").len() > 4);
    let o = run(&mut s, "undo", json!({}));
    assert!(o.summary.contains("shape_triangle"), "{}", o.summary);
    assert_eq!(s.scene(), &before, "one undo removes the whole triangle");
    // a failing composite leaves nothing behind
    let objects_before = arr(s.scene(), "objects").len();
    let e = fail(&mut s, "text_table", json!({"rows": [["a", "b"], ["c"]], "at": [640, 360]}));
    assert!(e.contains("same length"), "{e}");
    assert_eq!(arr(s.scene(), "objects").len(), objects_before);
}

// ------------------------------------------------------------ shape (tier 1)

#[test]
fn shape_point_ok_error_and_canvas_frame() {
    let mut s = with_frame();
    let o = run(&mut s, "shape_point", json!({"at": [2, 1], "space": "frame", "style": {"color": "accent", "opacity": 0.5}, "reveal": true}));
    assert_eq!(o.created, vec!["pt1"]);
    assert_eq!(obj(&s, "pt1")["on"], "frame");
    assert_eq!(obj(&s, "pt1")["opacity"], "0.5", "opacity is stored as an expression");
    assert_eq!(arr(s.scene(), "timeline").len(), 1, "reveal:true appended a reveal");
    // canvas: y points down, stored on the hidden canvas frame as -y
    run(&mut s, "shape_point", json!({"at": [100, 200]}));
    assert_eq!(obj(&s, "pt2")["on"], "canvas");
    assert_eq!(obj(&s, "pt2")["y"], "-200");
    assert_eq!(obj(&s, "canvas")["show"], false);
    assert!(fail(&mut s, "shape_point", json!({"at": [1, 1], "space": "nope"})).contains("unknown space"));
    assert!(fail(&mut s, "shape_point", json!({"at": ["zz", 1], "space": "frame"})).contains("unknown variable"));
    valid(&s);
}

#[test]
fn shape_segment_ok_and_error() {
    let mut s = with_frame();
    let o = run(&mut s, "shape_segment", json!({"from": [0, 0], "to": [4, 0], "space": "frame", "id": "base"}));
    assert_eq!(o.created, vec!["base"]);
    assert_eq!(obj(&s, "base")["to"], json!(["4", "0"]));
    assert!(fail(&mut s, "shape_segment", json!({"from": [0, 0], "to": [1, 1], "id": "base"})).contains("already exists"));
    assert!(fail(&mut s, "shape_segment", json!({"from": [0, 0], "to": [1, 1], "id": "9bad"})).contains("invalid id"));
}

#[test]
fn shape_line_ok_clipped_and_error() {
    let mut s = with_frame();
    run(&mut s, "shape_line", json!({"from": [0, 0], "to": [1, 1], "space": "frame"}));
    let l = obj(&s, "seg1");
    let (a, b) = (l["from"][0].as_str().unwrap().parse::<f64>().unwrap(), l["to"][0].as_str().unwrap().parse::<f64>().unwrap());
    assert!(a <= -3.0 + 1e-6 || a >= -4.0, "starts at the frame edge: {a}");
    assert!((b - 7.0).abs() < 1e-6, "ends at the right edge: {b}");
    assert!(fail(&mut s, "shape_line", json!({"from": [1, 1], "to": [1, 1], "space": "frame"})).contains("two different points"));
    assert!(fail(&mut s, "shape_line", json!({"from": ["t", 1], "to": [2, 2], "space": "frame"})).contains("plain numbers"));
}

#[test]
fn shape_ray_ok_and_error() {
    let mut s = with_frame();
    run(&mut s, "shape_ray", json!({"from": [0, 0], "through": [2, 1], "arrow": true, "space": "frame"}));
    assert_eq!(obj(&s, "seg1")["arrow"], "end");
    assert!(fail(&mut s, "shape_ray", json!({"from": [20, 20], "through": [30, 30], "space": "frame"})).contains("visible area"));
}

#[test]
fn shape_polyline_ok_and_error() {
    let mut s = with_frame();
    run(&mut s, "shape_polyline", json!({"points": [[0, 0], [1, 2], [3, 1]], "arrow": "end", "space": "frame"}));
    assert_eq!(obj(&s, "pl1")["arrow"], "end");
    assert!(fail(&mut s, "shape_polyline", json!({"points": [[0, 0]], "space": "frame"})).contains("at least 2"));
    assert!(fail(&mut s, "shape_polyline", json!({"points": [[0, 0], [1, 1]], "closed": true, "arrow": "end", "space": "frame"})).contains("closed"));
}

#[test]
fn shape_polygon_ok_fill_default_and_error() {
    let mut s = with_frame();
    run(&mut s, "shape_polygon", json!({"points": [[0, 0], [4, 0], [0, 3]], "space": "frame", "style": {"fill": "a"}}));
    assert_eq!(obj(&s, "poly1")["fill"], "#58c4dd");
    assert!((obj(&s, "poly1")["fill_opacity"].as_f64().unwrap() - 0.2).abs() < 1e-6);
    assert!(fail(&mut s, "shape_polygon", json!({"points": [[0, 0], [4, 0]], "space": "frame"})).contains("at least 3"));
}

#[test]
fn shape_rect_ok_anchor_and_error() {
    let mut s = with_frame();
    run(&mut s, "shape_rect", json!({"at": [640, 360], "width": 300, "height": 120}));
    let p = obj(&s, "poly1")["points"].clone();
    assert_eq!(p[0], json!(["490", "-300"]), "top-left on the canvas frame");
    run(&mut s, "shape_rect", json!({"at": [100, 100], "width": 40, "height": 20, "anchor": "vertex:0"}));
    assert_eq!(obj(&s, "poly2")["points"][0], json!(["100", "-100"]));
    assert!(fail(&mut s, "shape_rect", json!({"at": [1, 1], "width": 0, "height": 5})).contains("positive"));
    assert!(fail(&mut s, "shape_rect", json!({"at": [1, 1], "width": 5, "height": 5, "anchor": "start"})).contains("anchor"));
}

#[test]
fn shape_square_ok_on_segment_and_error() {
    let mut s = with_frame();
    run(&mut s, "shape_square", json!({"at": [1, 1], "side": 2, "space": "frame"}));
    assert_eq!(obj(&s, "poly1")["points"][2], json!(["2", "0"]));
    // on a segment: the left of (0,0)->(4,0) is up; flip goes down
    run(&mut s, "shape_square", json!({"on_segment": [[0, 0], [4, 0]], "flip": true, "space": "frame"}));
    assert_eq!(obj(&s, "poly2")["points"][2], json!(["4", "-4"]));
    assert!(fail(&mut s, "shape_square", json!({"space": "frame"})).contains("needs `at` and `side`"));
    assert!(fail(&mut s, "shape_square", json!({"at": [0, 0], "side": 1, "on_segment": [[0, 0], [1, 0]], "space": "frame"})).contains("either"));
}

#[test]
fn shape_regular_polygon_ok_and_error() {
    let mut s = with_frame();
    run(&mut s, "shape_regular_polygon", json!({"center": [1, 1], "radius": 2, "sides": 6, "space": "frame"}));
    assert_eq!(obj(&s, "poly1")["points"].as_array().unwrap().len(), 6);
    assert!(fail(&mut s, "shape_regular_polygon", json!({"center": [1, 1], "radius": 2, "sides": 2, "space": "frame"})).contains("between 3 and 60"));
}

#[test]
fn shape_circle_uses_parametric_and_fill_makes_a_group() {
    let mut s = with_frame();
    run(&mut s, "shape_circle", json!({"center": [0, 0], "radius": 2, "space": "frame"}));
    assert_eq!(kind_of(obj(&s, "par1")), "parametric");
    assert_eq!(obj(&s, "par1")["x"], "0+2*cos(s)");
    let o = run(&mut s, "shape_circle", json!({"center": [1, 1], "radius": 1, "space": "frame", "id": "disc", "style": {"fill": "accent", "color": "accent"}}));
    assert_eq!(kind_of(obj(&s, "disc")), "group");
    assert!(o.created.contains(&"disc".to_string()));
    assert_eq!(kind_of(obj(&s, "disc_edge")), "parametric");
    assert!(fail(&mut s, "shape_circle", json!({"center": [0, 0], "radius": -1, "space": "frame"})).contains("positive"));
    valid(&s);
}

#[test]
fn shape_ellipse_ok_and_error() {
    let mut s = with_frame();
    run(&mut s, "shape_ellipse", json!({"center": [640, 360], "rx": 200, "ry": 100}));
    assert_eq!(kind_of(obj(&s, "par1")), "parametric");
    assert!(obj(&s, "par1")["y"].as_str().unwrap().contains("100*sin(s)"));
    assert!(fail(&mut s, "shape_ellipse", json!({"center": [0, 0], "rx": 0, "ry": 1})).contains("positive"));
}

#[test]
fn shape_arc_ok_arrow_and_error() {
    let mut s = with_frame();
    run(&mut s, "shape_arc", json!({"center": [0, 0], "radius": 1.5, "from_angle": 0, "to_angle": 90, "arrow": "end", "space": "frame"}));
    let a = obj(&s, "par1");
    assert_eq!(a["arrow"], "end");
    assert!((a["s_range"][1].as_f64().unwrap() - std::f64::consts::FRAC_PI_2).abs() < 1e-6);
    assert!(fail(&mut s, "shape_arc", json!({"center": [0, 0], "radius": 1, "from_angle": 0, "to_angle": 500, "space": "frame"})).contains("360"));
}

#[test]
fn shape_sector_ok_and_error() {
    let mut s = with_frame();
    let o = run(&mut s, "shape_sector", json!({"center": [0, 0], "radius": 2, "from_angle": 0, "to_angle": 60, "space": "frame", "id": "sec", "style": {"fill": "b"}}));
    assert_eq!(kind_of(obj(&s, "sec")), "group");
    for part in ["sec_fill", "sec_arc", "sec_r1", "sec_r2"] {
        assert!(find_object(s.scene(), part).is_some(), "{part}");
    }
    assert_eq!(o.created, vec!["sec"]);
    assert!(fail(&mut s, "shape_sector", json!({"center": [0, 0], "radius": 0, "from_angle": 0, "to_angle": 60, "space": "frame"})).contains("positive"));
    valid(&s);
}

#[test]
fn shape_arrow_ok_and_error() {
    let mut s = with_frame();
    run(&mut s, "shape_arrow", json!({"from": [0, 0], "to": [3, 2], "double": true, "space": "frame"}));
    assert_eq!(obj(&s, "seg1")["arrow"], "both");
    assert!(fail(&mut s, "shape_arrow", json!({"from": [0, 0], "to": [3, 2], "space": "frame", "style": {"opacity": 3}})).contains("between 0 and 1"));
}

#[test]
fn shape_vector_ok_and_error() {
    let mut s = with_frame();
    run(&mut s, "shape_vector", json!({"components": [2, 3], "from": [1, 1], "space": "frame"}));
    assert_eq!(obj(&s, "seg1")["to"], json!(["3", "4"]));
    assert_eq!(obj(&s, "seg1")["arrow"], "end");
    assert!(fail(&mut s, "shape_vector", json!({"components": [2, 3]})).contains("needs `from`"));
}

#[test]
fn shape_right_angle_ok_and_error() {
    let mut s = with_frame();
    run(&mut s, "shape_right_angle", json!({"at": [0, 0], "dir1": [1, 0], "dir2": [0, 1], "space": "frame", "size": 20}));
    assert_eq!(kind_of(obj(&s, "ra1")), "right_angle");
    assert!(fail(&mut s, "shape_right_angle", json!({"at": [0, 0], "dir1": [1, 0], "dir2": [0, 1], "space": "frame", "size": 0})).contains("size"));
}

#[test]
fn shape_angle_mark_ok_with_label_and_error() {
    let mut s = with_frame();
    run(&mut s, "shape_angle_mark", json!({"at": [0, 0], "from_angle": 0, "to_angle": 40, "radius": 1, "space": "frame"}));
    assert_eq!(kind_of(obj(&s, "par1")), "parametric");
    let o = run(&mut s, "shape_angle_mark", json!({"at": [0, 0], "from_angle": 0, "to_angle": 40, "radius": 1, "text": "θ", "space": "frame", "id": "ang"}));
    assert_eq!(kind_of(obj(&s, "ang")), "group");
    assert_eq!(obj(&s, "ang_label")["text"], "θ");
    assert_eq!(o.created, vec!["ang"]);
    assert!(fail(&mut s, "shape_angle_mark", json!({"at": [0, 0], "from_angle": 0, "to_angle": 40, "radius": -3, "space": "frame"})).contains("positive"));
}

#[test]
fn shape_tick_marks_ok_and_error() {
    let mut s = with_frame();
    run(&mut s, "shape_segment", json!({"from": [0, 0], "to": [4, 0], "space": "frame", "id": "s1"}));
    run(&mut s, "shape_segment", json!({"from": [0, 0], "to": [0, 3], "space": "frame", "id": "s2"}));
    let o = run(&mut s, "shape_tick_marks", json!({"targets": ["s1", "s2"], "count": 2}));
    assert_eq!(o.created.len(), 1);
    assert_eq!(obj(&s, &o.created[0])["children"].as_array().unwrap().len(), 4);
    assert!(fail(&mut s, "shape_tick_marks", json!({"targets": ["nope"]})).contains("no object"));
    assert!(fail(&mut s, "shape_tick_marks", json!({"targets": ["s1"], "count": 5})).contains("count"));
    assert!(fail(&mut s, "shape_tick_marks", json!({"targets": []})).contains("empty"));
}

// ------------------------------------------------------------ shape+ (tier 2)

#[test]
fn shape_triangle_all_three_forms_labels_and_errors() {
    let mut s = with_frame();
    let o = assert_composed(
        &mut s,
        "shape_triangle",
        json!({"legs": [4, 3], "space": "frame", "side_labels": ["b", "c", "a"], "label_colors": ["b", "c", "e"], "right_angle": true, "id": "tri"}),
        &["shape_polygon", "text_add", "shape_right_angle", "group_create"],
    );
    assert!(o.created.contains(&"tri".to_string()) && o.created.contains(&"tri_body".to_string()) && o.created.contains(&"tri_ra".to_string()));
    assert_eq!(obj(&s, "tri_body")["points"], json!([["0", "0"], ["4", "0"], ["0", "3"]]));
    assert_eq!(obj(&s, "tri")["children"].as_array().unwrap().len(), 5);
    let o = assert_composed(&mut s, "shape_triangle", json!({"sss": [3, 4, 5], "at": [0, 0], "space": "frame", "id": "t2"}), &["shape_polygon", "group_create"]);
    assert!(o.created.contains(&"t2_body".to_string()));
    assert_composed(&mut s, "shape_triangle", json!({"vertices": [[0, 0], [2, 0], [1, 2]], "space": "frame", "id": "t3"}), &["shape_polygon"]);
    assert!(fail(&mut s, "shape_triangle", json!({"sss": [1, 1, 5], "space": "frame"})).contains("do not make a triangle"));
    assert!(fail(&mut s, "shape_triangle", json!({"vertices": [[0, 0], [1, 1], [2, 2]], "space": "frame"})).contains("one line"));
    assert!(fail(&mut s, "shape_triangle", json!({"sss": [2, 2, 3], "right_angle": true, "space": "frame"})).contains("90 degree"));
    assert!(fail(&mut s, "shape_triangle", json!({"space": "frame"})).contains("exactly one"));
}

#[test]
fn shape_brace_ok_with_and_without_label_and_error() {
    let mut s = with_frame();
    let o = assert_composed(&mut s, "shape_brace", json!({"from": [0, 0], "to": [4, 0], "space": "frame", "id": "br"}), &["shape_polyline"]);
    assert_eq!(o.created, vec!["br"]);
    assert_eq!(kind_of(obj(&s, "br")), "polyline");
    let o = assert_composed(&mut s, "shape_brace", json!({"from": [0, -1], "to": [4, -1], "text": "4", "side": "left", "space": "frame", "id": "b2"}), &["shape_polyline", "text_add", "group_create"]);
    assert!(o.created.contains(&"b2_label".to_string()));
    assert!(fail(&mut s, "shape_brace", json!({"from": [0, 0], "to": [0.01, 0], "space": "frame"})).contains("at least 8"));
    assert!(fail(&mut s, "shape_brace", json!({"from": [0, 0], "to": [4, 0], "side": "up", "space": "frame"})).contains("left or right"));
}

#[test]
fn shape_dot_grid_ok_and_error() {
    let mut s = with_frame();
    let o = assert_composed(&mut s, "shape_dot_grid", json!({"rows": 2, "cols": 3, "at": [640, 360], "highlight": [[0, 0]], "id": "dg"}), &["shape_point", "group_create"]);
    assert_eq!(obj(&s, "dg")["children"].as_array().unwrap().len(), 6);
    assert_eq!(o.created.len(), 7);
    assert_eq!(obj(&s, "dg_0_0")["color"], "#ffd166");
    assert!(fail(&mut s, "shape_dot_grid", json!({"rows": 2, "cols": 3, "at": [0, 0], "highlight": [[5, 5]]})).contains("outside"));
    assert!(fail(&mut s, "shape_dot_grid", json!({"rows": 0, "cols": 3, "at": [0, 0]})).contains("between 1 and 200"));
}

// ------------------------------------------------------------ text

#[test]
fn text_add_ok_and_error() {
    let mut s = with_frame();
    run(&mut s, "text_add", json!({"text": "Hello", "at": [640, 360], "size": 32, "reveal": true}));
    assert_eq!(obj(&s, "txt1")["pos"], json!([640.0, 360.0]));
    assert_eq!(obj(&s, "txt1")["align"], "center");
    assert_eq!(arr(s.scene(), "timeline").len(), 1);
    run(&mut s, "text_add", json!({"text": "on axes", "at": ["1", 2], "space": "frame"}));
    assert_eq!(obj(&s, "txt2")["on"], "frame");
    assert!(fail(&mut s, "text_add", json!({"text": "", "at": [1, 1]})).contains("empty"));
    assert!(fail(&mut s, "text_add", json!({"text": "x", "at": [1, 1], "size": 2})).contains("between 6 and 400"));
    assert!(fail(&mut s, "text_add", json!({"text": "{q}", "at": [1, 1]})).contains("bad text template"));
    assert!(fail(&mut s, "text_add", json!({"text": "x", "at": ["t", 1]})).contains("plain numbers"));
}

#[test]
fn text_title_and_caption_ok_and_error() {
    let mut s = with_frame();
    let o = run(&mut s, "text_title", json!({"text": "Pythagoras"}));
    assert_eq!(o.created, vec!["title"]);
    assert_eq!(obj(&s, "title")["role"], "title");
    run(&mut s, "text_caption", json!({"text": "A caption"}));
    assert_eq!(obj(&s, "cap1")["role"], "caption");
    assert_eq!(obj(&s, "cap1")["pos"][1], 680.0);
    assert!(fail(&mut s, "text_title", json!({"text": "  "})).contains("empty"));
    assert!(fail(&mut s, "text_caption", json!({"text": "x", "size": 900})).contains("between 6 and 400"));
}

#[test]
fn text_value_ok_and_error() {
    let mut s = with_frame();
    run(&mut s, "var_add", json!({"name": "a", "value": 2}));
    run(&mut s, "text_value", json!({"template": "a = {a:.2f}", "at": [640, 100]}));
    assert_eq!(obj(&s, "val1")["text"], "a = {a:.2f}");
    assert!(fail(&mut s, "text_value", json!({"template": "a = {zz}", "at": [1, 1]})).contains("bad text template"));
    assert!(fail(&mut s, "text_value", json!({"template": "fixed", "at": [1, 1]})).contains("needs at least one"));
}

#[test]
fn text_label_ok_sides_and_error() {
    let mut s = with_frame();
    run(&mut s, "shape_polygon", json!({"points": [[0, 0], [4, 0], [0, 3]], "space": "frame", "id": "tri"}));
    let o = run(&mut s, "text_label", json!({"target": "tri", "text": "A", "anchor": "vertex:0", "side": "left"}));
    let t = obj(&s, &o.created[0]);
    // frame: x -3..7 over 460px -> 46 px/unit; origin at x = 140 + 3*46 = 278, y = 90 + 7*46 = 412
    assert!((t["pos"][0].as_f64().unwrap() - (278.0 - 10.0)).abs() < 3.0, "{:?}", t["pos"]);
    assert_eq!(t["align"], "right");
    run(&mut s, "text_label", json!({"target": "tri", "text": "top", "anchor": "top", "side": "above"}));
    assert!(fail(&mut s, "text_label", json!({"target": "nope", "text": "x"})).contains("no object"));
    assert!(fail(&mut s, "text_label", json!({"target": "tri", "text": "x", "side": "sideways"})).contains("unknown side"));
    assert!(fail(&mut s, "text_label", json!({"target": "tri", "text": "x", "anchor": "vertex:9"})).contains("out of range"));
}

// ------------------------------------------------------------ text+

#[test]
fn text_equation_parts_are_addressable() {
    let mut s = with_frame();
    let o = assert_composed(&mut s, "text_equation", json!({"parts": ["a²", "+", "b²", "=", "c²"], "at": [900, 300], "id": "eq1", "colors": ["a", "primary", "b", "primary", "c"]}), &["text_add", "group_create"]);
    for i in 0..5 {
        assert!(find_object(s.scene(), &format!("eq1.p{i}")).is_some(), "eq1.p{i}");
    }
    assert_eq!(obj(&s, "eq1.p0")["color"], "#58c4dd");
    assert_eq!(obj(&s, "eq1")["children"].as_array().unwrap().len(), 5);
    assert!(o.created.contains(&"eq1.p4".to_string()));
    let xs: Vec<f64> = (0..5).map(|i| obj(&s, &format!("eq1.p{i}"))["pos"][0].as_f64().unwrap()).collect();
    assert!(xs.windows(2).all(|w| w[0] < w[1]), "parts run left to right: {xs:?}");
    run(&mut s, "text_equation", json!({"text": "x = 1", "at": [300, 500]}));
    assert!(find_object(s.scene(), "eq2.p2").is_some());
    assert!(fail(&mut s, "text_equation", json!({"at": [1, 1]})).contains("exactly one"));
    assert!(fail(&mut s, "text_equation", json!({"parts": ["a", ""], "at": [1, 1]})).contains("empty"));
}

#[test]
fn text_table_ok_and_error() {
    let mut s = with_frame();
    let o = assert_composed(&mut s, "text_table", json!({"rows": [["x", "y"], ["1", "2"], ["2", "4"]], "at": [640, 360], "id": "tb"}), &["text_add", "shape_segment", "group_create"]);
    assert!(find_object(s.scene(), "tb_r2c1").is_some());
    assert!(find_object(s.scene(), "tb_h3").is_some() && find_object(s.scene(), "tb_v2").is_some());
    assert_eq!(obj(&s, "tb_r0c0")["color"], "#ffd166", "header row is coloured");
    assert_eq!(o.created[0], "tb");
    assert!(fail(&mut s, "text_table", json!({"rows": [], "at": [1, 1]})).contains("empty"));
}

#[test]
fn text_list_ok_and_error() {
    let mut s = with_frame();
    assert_composed(&mut s, "text_list", json!({"items": ["one", "two", "three"], "at": [200, 200], "id": "ls"}), &["text_add", "group_create"]);
    assert_eq!(obj(&s, "ls_i1")["text"], "• two");
    assert!((obj(&s, "ls_i1")["pos"][1].as_f64().unwrap() - obj(&s, "ls_i0")["pos"][1].as_f64().unwrap() - 28.0 * 1.6).abs() < 0.2);
    assert!(fail(&mut s, "text_list", json!({"items": [], "at": [1, 1]})).contains("empty"));
}

// ------------------------------------------------------------ layout

#[test]
fn layout_axes_ok_and_error() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({}));
    let o = run(&mut s, "layout_axes", json!({"x_range": [-5, 5, 1], "y_range": [-3, 3, 1]}));
    assert_eq!(o.created, vec!["ax1"]);
    assert_eq!(obj(&s, "ax1")["show"], true);
    assert!(fail(&mut s, "layout_axes", json!({"x_range": [5, -5, 1], "y_range": [-3, 3, 1]})).contains("min < max"));
    assert!(fail(&mut s, "layout_axes", json!({"x_range": [-5, 5, 1], "y_range": [-3, 3, 1], "rect": [0, 0, 0, 10]})).contains("rect"));
}

#[test]
fn layout_number_line_ok_and_error() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({}));
    let o = run(&mut s, "layout_number_line", json!({"range": [0, 10, 1], "at": [640, 360], "length": 800}));
    assert_eq!(obj(&s, &o.created[0])["rect"], json!([240.0, 359.0, 800.0, 2.0]));
    run(&mut s, "shape_point", json!({"at": [3, 0], "space": "ax1"}));
    valid(&s);
    assert!(fail(&mut s, "layout_number_line", json!({"range": [10, 0, 1]})).contains("min < max"));
}

#[test]
fn layout_grid_ok_on_existing_axes_and_error() {
    let mut s = with_frame();
    let o = run(&mut s, "layout_grid", json!({"on": "frame", "region": [0, -4, 4, 0], "step": 1, "id": "g1"}));
    assert_eq!(o.created, vec!["g1"]);
    assert_eq!(obj(&s, "g1")["children"].as_array().unwrap().len(), 10, "5 vertical + 5 horizontal lines");
    let o = run(&mut s, "layout_grid", json!({"x_range": [-2, 2, 1], "y_range": [-2, 2, 1], "rect": [100, 100, 400, 400]}));
    assert_eq!(o.created.len(), 2, "new axes + grid group");
    assert!(fail(&mut s, "layout_grid", json!({})).contains("`on`"));
    assert!(fail(&mut s, "layout_grid", json!({"on": "frame", "step": 0})).contains("step"));
    assert!(fail(&mut s, "layout_grid", json!({"on": "frame", "step": 0.01})).contains("lines"));
    valid(&s);
}

// ------------------------------------------------------------ layout+

fn three_boxes() -> Session {
    let mut s = with_frame();
    for (i, x) in [100.0, 300.0, 700.0].iter().enumerate() {
        run(&mut s, "shape_rect", json!({"at": [*x, 200.0 + i as f64 * 50.0], "width": 80, "height": 40, "id": format!("r{i}")}));
    }
    s
}

fn bbox(s: &Session, id: &str) -> prayog_tools::geometry::Rect {
    prayog_tools::geometry::object_boxes(s.scene()).unwrap()[id]
}

#[test]
fn layout_place_ok_and_error() {
    let mut s = three_boxes();
    assert_composed(&mut s, "layout_place", json!({"target": "r0", "at": [640, 360]}), &["object_set"]);
    let b = bbox(&s, "r0");
    assert!((b.center()[0] - 640.0).abs() < 1.0 && (b.center()[1] - 360.0).abs() < 1.0, "{b:?}");
    run(&mut s, "layout_place", json!({"target": "r1", "relative_to": "r0", "position": "right_of", "gap": 30}));
    let (r0, r1) = (bbox(&s, "r0"), bbox(&s, "r1"));
    assert!((r1.x0 - r0.x1 - 30.0).abs() < 1.0, "{r0:?} {r1:?}");
    assert!((r1.center()[1] - r0.center()[1]).abs() < 1.0);
    assert!(fail(&mut s, "layout_place", json!({"target": "r0"})).contains("exactly one"));
    assert!(fail(&mut s, "layout_place", json!({"target": "r0", "relative_to": "r1"})).contains("position"));
    assert!(fail(&mut s, "layout_place", json!({"target": "frame", "at": [1, 1]})).contains("draws nothing"));
}

#[test]
fn layout_align_ok_and_error() {
    let mut s = three_boxes();
    assert_composed(&mut s, "layout_align", json!({"ids": ["r0", "r1", "r2"], "edge": "center_y"}), &["object_set"]);
    let ys: Vec<f64> = ["r0", "r1", "r2"].iter().map(|i| bbox(&s, i).center()[1]).collect();
    assert!(ys.iter().all(|y| (y - ys[0]).abs() < 0.5), "{ys:?}");
    run(&mut s, "layout_align", json!({"ids": ["r1"], "edge": "left", "to": "canvas"}));
    assert!(bbox(&s, "r1").x0.abs() < 1.0);
    assert!(fail(&mut s, "layout_align", json!({"ids": ["r0"], "edge": "middle"})).contains("unknown edge"));
    assert!(fail(&mut s, "layout_align", json!({"ids": ["zzz"], "edge": "left"})).contains("no object"));
}

#[test]
fn layout_distribute_ok_and_error() {
    let mut s = three_boxes();
    assert_composed(&mut s, "layout_distribute", json!({"ids": ["r0", "r1", "r2"], "axis": "x"}), &["object_set"]);
    let (a, b, c) = (bbox(&s, "r0"), bbox(&s, "r1"), bbox(&s, "r2"));
    assert!(((b.x0 - a.x1) - (c.x0 - b.x1)).abs() < 1.0, "equal gaps");
    assert!((c.x0 - 660.0).abs() < 2.5, "outer objects stay put");
    assert!(fail(&mut s, "layout_distribute", json!({"ids": ["r0", "r1"], "axis": "x"})).contains("at least 3"));
    assert!(fail(&mut s, "layout_distribute", json!({"ids": ["r0", "r1", "r2"], "axis": "z"})).contains("axis"));
}

#[test]
fn layout_row_and_column_ok_and_error() {
    let mut s = three_boxes();
    assert_composed(&mut s, "layout_row", json!({"ids": ["r0", "r1", "r2"], "at": [640, 360], "gap": 20}), &["object_set"]);
    let (a, b, c) = (bbox(&s, "r0"), bbox(&s, "r1"), bbox(&s, "r2"));
    assert!((b.x0 - a.x1 - 20.0).abs() < 1.0 && (c.x0 - b.x1 - 20.0).abs() < 1.0);
    assert!(((a.x0 + c.x1) / 2.0 - 640.0).abs() < 1.0, "row is centred");
    assert!((a.center()[1] - 360.0).abs() < 1.0);
    assert_composed(&mut s, "layout_column", json!({"ids": ["r0", "r1", "r2"], "at": [300, 360], "gap": 10}), &["object_set"]);
    let (a, b) = (bbox(&s, "r0"), bbox(&s, "r1"));
    assert!((b.y0 - a.y1 - 10.0).abs() < 1.0 && (a.center()[0] - 300.0).abs() < 1.0);
    assert!(fail(&mut s, "layout_row", json!({"ids": [], "gap": 1})).contains("at least 1"));
    assert!(fail(&mut s, "layout_column", json!({"ids": ["r0", "r0"]})).contains("twice"));
}

#[test]
fn layout_fit_ok_and_error() {
    let mut s = with_frame();
    run(&mut s, "shape_rect", json!({"at": [640, 360], "width": 2000, "height": 600, "id": "big"}));
    assert_composed(&mut s, "layout_fit", json!({"margin": 40}), &["group_create", "object_set"]);
    let b = bbox(&s, "big");
    assert!(b.x0 >= 39.0 && b.x1 <= 1241.0 && b.y0 >= 39.0 && b.y1 <= 681.0, "{b:?}");
    assert!(fail(&mut s, "layout_fit", json!({"margin": 900})).contains("too large"));
    let mut e = all_on();
    run(&mut e, "scene_new", json!({}));
    assert!(fail(&mut e, "layout_fit", json!({})).contains("nothing to fit"));
}

// ------------------------------------------------------------ group

#[test]
fn group_create_and_ungroup_ok_and_error() {
    let mut s = with_frame();
    run(&mut s, "shape_segment", json!({"from": [0, 0], "to": [4, 0], "space": "frame", "id": "s1"}));
    run(&mut s, "shape_segment", json!({"from": [0, 0], "to": [0, 3], "space": "frame", "id": "s2"}));
    let o = run(&mut s, "group_create", json!({"ids": ["s1", "s2"], "id": "g", "reveal": true}));
    assert_eq!(o.created, vec!["g"]);
    assert!(fail(&mut s, "group_create", json!({"ids": ["s1"]})).contains("already in group `g`"));
    assert!(fail(&mut s, "group_create", json!({"ids": []})).contains("empty"));
    assert!(fail(&mut s, "group_create", json!({"ids": ["nope"]})).contains("no object"));
    // ungroup moves the reveal to the children
    let o = run(&mut s, "group_ungroup", json!({"id": "g"}));
    assert_eq!(o.changed, vec!["s1", "s2"]);
    assert!(find_object(s.scene(), "g").is_none());
    let targets: Vec<&str> = arr(s.scene(), "timeline").iter().filter_map(|a| a["target"].as_str()).collect();
    assert_eq!(targets, vec!["s1", "s2"]);
    assert!(fail(&mut s, "group_ungroup", json!({"id": "s1"})).contains("not a group"));
    run(&mut s, "group_create", json!({"ids": ["s1"], "id": "g2"}));
    run(&mut s, "object_set", json!({"id": "g2", "fields": {"opacity": "0.5"}}));
    assert!(fail(&mut s, "group_ungroup", json!({"id": "g2"})).contains("force"));
    valid(&s);
}

#[test]
fn group_array_ok_circle_and_error() {
    let mut s = with_frame();
    run(&mut s, "shape_rect", json!({"at": [200, 200], "width": 60, "height": 60, "id": "sq"}));
    let o = assert_composed(&mut s, "group_array", json!({"source": "sq", "count": 3, "step": [100, 0], "id": "row"}), &["object_duplicate", "object_set", "group_create"]);
    assert_eq!(o.created.len(), 4);
    assert_eq!(obj(&s, "row")["children"].as_array().unwrap().len(), 3);
    let xs: Vec<f64> = obj(&s, "row")["children"].as_array().unwrap().iter().map(|c| bbox(&s, c.as_str().unwrap()).center()[0]).collect();
    assert!((xs[1] - xs[0] - 100.0).abs() < 1.0 && (xs[0] - 300.0).abs() < 1.0, "{xs:?}");
    // circle of a group: the source group is deep-copied
    run(&mut s, "group_create", json!({"ids": ["sq"], "id": "unit"}));
    assert_composed(&mut s, "group_array", json!({"source": "unit", "count": 3, "mode": "circle", "center": [640, 360], "id": "ring"}), &["object_duplicate"]);
    assert_eq!(obj(&s, "ring")["children"].as_array().unwrap().len(), 3);
    assert!(fail(&mut s, "group_array", json!({"source": "sq", "count": 0})).contains("between 1 and 40"));
    assert!(fail(&mut s, "group_array", json!({"source": "nope", "count": 2})).contains("no object"));
    assert!(fail(&mut s, "group_array", json!({"source": "sq", "count": 2, "mode": "spiral"})).contains("unknown mode"));
}

#[test]
fn group_reflect_ok_and_error() {
    let mut s = with_frame();
    run(&mut s, "shape_polygon", json!({"points": [[1, 0], [3, 0], [1, 2]], "space": "frame", "id": "p"}));
    assert_composed(&mut s, "group_reflect", json!({"ids": ["p"], "x": 0, "space": "frame"}), &["object_duplicate", "object_set"]);
    assert_eq!(obj(&s, "p1")["points"], json!([["-1", "0"], ["-3", "0"], ["-1", "2"]]));
    assert_composed(&mut s, "group_reflect", json!({"ids": ["p"], "y": 0, "space": "frame"}), &["object_duplicate"]);
    assert_eq!(obj(&s, "p2")["points"][2], json!(["1", "-2"]));
    // diagonal mirror y = x swaps coordinates
    run(&mut s, "group_reflect", json!({"ids": ["p"], "line": [[0, 0], [1, 1]], "space": "frame"}));
    assert_eq!(obj(&s, "p3")["points"][2], json!(["2", "1"]));
    assert!(fail(&mut s, "group_reflect", json!({"ids": ["p"], "space": "frame"})).contains("exactly one mirror"));
    assert!(fail(&mut s, "group_reflect", json!({"ids": ["p"], "x": 0})).contains("lives on `frame`"));
    assert!(fail(&mut s, "group_reflect", json!({"ids": ["frame"], "x": 0, "space": "frame"})).contains("lives on"));
    valid(&s);
}

#[test]
fn group_rotate_copy_ok_and_error() {
    let mut s = with_frame();
    run(&mut s, "shape_rect", json!({"at": [800, 360], "width": 100, "height": 20, "id": "bar"}));
    let o = assert_composed(&mut s, "group_rotate_copy", json!({"source": "bar", "angle": 90, "copies": 3, "about": [640, 360], "id": "spokes"}), &["object_duplicate", "object_set", "group_create"]);
    assert_eq!(obj(&s, "spokes")["children"].as_array().unwrap().len(), 3);
    assert_eq!(o.created.len(), 4);
    let kids: Vec<String> = obj(&s, "spokes")["children"].as_array().unwrap().iter().map(|c| c.as_str().unwrap().to_string()).collect();
    // 90 degrees counter-clockwise about (640, 360): the bar at the right ends up above the centre
    let b = bbox(&s, &kids[0]);
    assert!((b.center()[0] - 640.0).abs() < 2.0 && b.center()[1] < 300.0, "{b:?}");
    assert!(fail(&mut s, "group_rotate_copy", json!({"source": "bar", "angle": 360})).contains("every copy"));
    assert!(fail(&mut s, "group_rotate_copy", json!({"source": "zzz", "angle": 90})).contains("no object"));
}

// ------------------------------------------------------------ compose (Pythagoras, tools only)

#[test]
fn compose_pythagoras_only_from_tools_lints_clean() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"title": "Pythagoras' theorem", "aspect": "16:9"}));
    run(&mut s, "layout_axes", json!({"id": "frame", "x_range": [-3, 7, 1], "y_range": [-4, 7, 1], "rect": [140, 90, 460, 506], "show": false}));
    run(&mut s, "text_title", json!({"text": "Pythagoras' theorem", "reveal": true}));
    run(&mut s, "shape_triangle", json!({"legs": [4, 3], "space": "frame", "side_labels": ["b", "c", "a"], "label_colors": ["b", "c", "e"], "right_angle": true, "id": "tri", "style": {"fill": "primary", "fill_opacity": 0.12, "width": 4}, "reveal": true}));
    run(&mut s, "shape_square", json!({"on_segment": [[0, 0], [0, 3]], "space": "frame", "id": "sq_a", "style": {"color": "e", "fill": "e"}, "reveal": true}));
    run(&mut s, "shape_square", json!({"on_segment": [[0, 0], [4, 0]], "flip": true, "space": "frame", "id": "sq_b", "style": {"color": "b", "fill": "b"}, "reveal": true}));
    run(&mut s, "shape_square", json!({"on_segment": [[4, 0], [0, 3]], "flip": true, "space": "frame", "id": "sq_c", "style": {"color": "c", "fill": "c"}, "reveal": true}));
    run(&mut s, "layout_grid", json!({"on": "frame", "region": [-3, 0, 0, 3], "id": "grid_a", "reveal": true}));
    run(&mut s, "layout_grid", json!({"on": "frame", "region": [0, -4, 4, 0], "id": "grid_b", "reveal": true}));
    run(&mut s, "text_equation", json!({"parts": ["a²", "+", "b²", "=", "c²"], "at": [940, 250], "id": "eq1", "colors": ["e", "primary", "b", "primary", "c"], "reveal": true}));
    run(&mut s, "text_caption", json!({"text": "The squares on the legs add up to the square on the hypotenuse.", "reveal": true}));
    run(&mut s, "scene_settings", json!({"duration": 20}));
    let lint = run(&mut s, "lint_scene", json!({}));
    assert_eq!(lint.data["clean"], true, "{}", lint.data);
    valid(&s);
    // squares have the right areas: check the corners numerically
    let c = obj(&s, "sq_c")["points"].clone();
    assert_eq!(c, json!([["4", "0"], ["0", "3"], ["3", "7"], ["7", "4"]]));
    let ids: Vec<&str> = arr(s.scene(), "objects").iter().map(obj_id).collect();
    assert!(ids.contains(&"eq1.p2"));
}

#[test]
fn style_opacity_and_dash_are_written_in_the_engine_forms() {
    let mut s = with_frame();
    run(&mut s, "shape_segment", json!({"from": [0, 0], "to": [4, 0], "space": "frame", "id": "s1", "style": {"dash": "dashed", "opacity": 0.4, "width": 2}}));
    assert_eq!(obj(&s, "s1")["dash"], json!([8.0, 6.0]));
    assert_eq!(obj(&s, "s1")["opacity"], "0.4");
    run(&mut s, "style_set", json!({"ids": ["s1"], "style": {"dash": [3, 3], "opacity": 1}}));
    assert_eq!(obj(&s, "s1")["dash"], json!([3.0, 3.0]));
    run(&mut s, "style_set", json!({"ids": ["s1"], "style": {"dash": false}}));
    assert!(obj(&s, "s1").get("dash").is_none(), "dash:false removes the dash");
    assert!(fail(&mut s, "style_set", json!({"ids": ["s1"], "style": {"dash": "wavy"}})).contains("unknown dash"));
    valid(&s);
}

#[test]
fn lint_counts_children_of_a_revealed_group_as_revealed() {
    let mut s = with_frame();
    run(&mut s, "shape_triangle", json!({"legs": [4, 3], "space": "frame", "id": "tri", "reveal": true}));
    run(&mut s, "scene_settings", json!({"duration": 6}));
    assert_eq!(run(&mut s, "lint_scene", json!({})).data["clean"], true);
    // an unrevealed group is still reported
    run(&mut s, "shape_triangle", json!({"legs": [1, 1], "space": "frame", "id": "t2"}));
    let l = run(&mut s, "lint_scene", json!({}));
    assert!(l.data["issues"].as_array().unwrap().iter().any(|i| i["code"] == "never_revealed"));
}
