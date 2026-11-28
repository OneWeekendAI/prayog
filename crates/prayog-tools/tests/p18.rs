//! P18: diagram primitives: probability tree, number-line jumps, column addition.
use prayog_tools::scene::find_object;
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn all_on() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    run(&mut s, "scene_new", json!({"title": "T"}));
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

fn num(v: &Value) -> f64 {
    match v {
        Value::String(t) => t.parse().unwrap(),
        v => v.as_f64().unwrap(),
    }
}

/// Canvas position (y down) of a point object made on the canvas frame.
fn pt(s: &Session, id: &str) -> [f64; 2] {
    let o = obj(s, id);
    [num(&o["x"]), -num(&o["y"])]
}

fn text_of(s: &Session, id: &str) -> String {
    obj(s, id)["text"].as_str().unwrap().to_string()
}

fn tree(s: &mut Session, extra: Value) -> Outcome {
    let leaf = |l: &str, p: f64| json!({"label": l, "prob": p});
    let mut a = json!({
        "id": "t", "root_label": "Start", "at": [100, 100], "width": 600, "height": 300,
        "branches": [
            {"label": "H", "prob": 0.5, "children": [leaf("HH", 0.5), leaf("HT", 0.5)]},
            {"label": "T", "prob": 0.5, "children": [leaf("TH", 0.5), leaf("TT", 0.5)]}
        ]
    });
    for (k, v) in extra.as_object().unwrap() {
        a[k] = v.clone();
    }
    run(s, "diagram_tree", a)
}

#[test]
fn tree_positions_spread_evenly_without_overlap() {
    let mut s = all_on();
    let o = tree(&mut s, json!({}));
    s.typed().unwrap();
    let leaves = ["t_n1_1", "t_n1_2", "t_n2_1", "t_n2_2"].map(|i| pt(&s, i));
    for w in leaves.windows(2) {
        assert!((w[1][1] - w[0][1] - 100.0).abs() < 1e-6, "even gaps: {leaves:?}");
        assert!((w[0][0] - 700.0).abs() < 1e-6);
    }
    let (h, t) = (pt(&s, "t_n1"), pt(&s, "t_n2"));
    assert!(((h[1] - (leaves[0][1] + leaves[1][1]) / 2.0).abs()) < 1e-6, "parent centred on its children");
    assert!(h[1] < t[1] && (h[0] - 400.0).abs() < 1e-6);
    let root = pt(&s, "t_n0");
    assert!((root[0] - 100.0).abs() < 1e-6 && (root[1] - (h[1] + t[1]) / 2.0).abs() < 1e-6);
    // every part exists: edges, probability labels, node labels
    for id in ["t_e1", "t_e1_2", "t_p1", "t_p2_1", "t_t0", "t_t1_1"] {
        assert!(o.created.contains(&id.to_string()), "{id} not created: {:?}", o.created);
        obj(&s, id);
    }
    assert_eq!(text_of(&s, "t_t0"), "Start");
    assert_eq!(text_of(&s, "t_p2_1"), "0.5");
}

#[test]
fn tree_direction_down_swaps_axes_and_data_has_levels_and_paths() {
    let mut s = all_on();
    let o = tree(&mut s, json!({"direction": "down", "width": 600, "height": 200}));
    let (l1, l2) = (pt(&s, "t_n1_1"), pt(&s, "t_n2_2"));
    assert!((l1[1] - 300.0).abs() < 1e-6 && (l2[1] - 300.0).abs() < 1e-6, "leaves on the bottom row");
    assert!((l2[0] - l1[0] - 600.0).abs() < 1e-6, "outer leaves span the width");
    let levels = o.data["levels"].as_array().unwrap();
    assert_eq!(levels.len(), 3);
    assert_eq!(levels[2].as_array().unwrap().len(), 16, "level 2: 4 dots, 4 labels, 4 edges, 4 probs");
    assert_eq!(levels[0], json!(["t_n0", "t_t0"]));
    let p = &o.data["paths"]["1_2"];
    assert_eq!(p["nodes"], json!(["t_n0", "t_n1", "t_n1_2"]));
    assert_eq!(p["edges"], json!(["t_e1", "t_e1_2"]));
}

#[test]
fn tree_path_products_at_leaves() {
    let mut s = all_on();
    let a = json!({
        "id": "u", "at": [100, 100], "width": 400, "height": 200, "leaf_products": true,
        "branches": [
            {"label": "R", "prob": "3/5", "children": [{"label": "R", "prob": "2/4"}, {"label": "B", "prob": "2/4"}]},
            {"label": "B", "prob": "2/5", "children": [{"label": "R", "prob": "3/4"}, {"label": "B", "prob": "1/4"}]}
        ]
    });
    run(&mut s, "diagram_tree", a);
    assert_eq!(text_of(&s, "u_x1_1"), "= 0.3");
    assert_eq!(text_of(&s, "u_x2_1"), "= 0.3");
    assert_eq!(text_of(&s, "u_x2_2"), "= 0.1");
}

#[test]
fn tree_errors() {
    let mut s = all_on();
    let m = fail(&mut s, "diagram_tree", json!({"at": [0, 0], "width": 300, "height": 200, "branches": []}));
    assert!(m.contains("branches"), "{m}");
    let m = fail(&mut s, "diagram_tree", json!({"at": [0, 0], "width": 300, "height": 200, "direction": "left", "branches": [{"label": "a"}]}));
    assert!(!m.is_empty());
}

fn line(s: &mut Session) {
    run(s, "layout_number_line", json!({"id": "nl", "range": [0, 20, 1], "at": [640, 400], "length": 800, "tick_label_size": 30}));
}

#[test]
fn number_line_gets_tick_label_size() {
    let mut s = all_on();
    line(&mut s);
    assert_eq!(obj(&s, "nl")["tick_label_size"], json!(30.0));
}

fn arc_points(s: &Session, id: &str) -> Vec<[f64; 2]> {
    obj(s, id)["points"].as_array().unwrap().iter().map(|p| [num(&p[0]), -num(&p[1])]).collect()
}

#[test]
fn jump_arrowhead_points_forward_along_tangent_and_ends_on_the_line() {
    let mut s = all_on();
    line(&mut s);
    // x(v) = 240 + v * 40, line at y = 400
    for (id, from, to, side) in [("j1", 3.0, 10.0, "above"), ("j2", 12.0, 5.0, "above"), ("j3", 2.0, 6.0, "below")] {
        run(&mut s, "number_line_jump", json!({"id": id, "line": "nl", "from": from, "to": to, "label": "+7", "side": side}));
        s.typed().unwrap();
        let o = obj(&s, id);
        assert_eq!(o["arrow"], json!("end"), "arrowhead at the destination");
        let p = arc_points(&s, id);
        let (a, b) = (p[0], *p.last().unwrap());
        assert!((a[0] - (240.0 + from * 40.0)).abs() < 1e-6 && (a[1] - 400.0).abs() < 1e-6, "start on the line: {a:?}");
        assert!((b[0] - (240.0 + to * 40.0)).abs() < 1e-6 && (b[1] - 400.0).abs() < 1e-6, "end on the line: {b:?}");
        // the final stretch must head toward the destination: horizontally the way the jump goes, vertically onto the line
        let prev = p[p.len() - 2];
        let (dx, dy) = (b[0] - prev[0], b[1] - prev[1]);
        assert!(dx * (to - from) > 0.0, "{id}: arrow points backwards horizontally ({dx})");
        let onto = if side == "above" { dy > 0.0 } else { dy < 0.0 };
        assert!(onto, "{id}: arrow must come down onto the line, dy = {dy}");
        // apex height on the requested side
        let apex = p.iter().map(|q| q[1]).fold(400.0_f64, |m, y| if side == "above" { m.min(y) } else { m.max(y) });
        assert!((apex - 400.0).abs() > 10.0);
        // label at the apex
        let l = obj(&s, &format!("{id}_label"));
        assert_eq!(l["text"], json!("+7"));
        let lx = num(&l["pos"][0]);
        assert!((lx - (240.0 + (from + to) * 20.0)).abs() < 1e-6, "label centred over the jump");
    }
}

#[test]
fn jump_errors() {
    let mut s = all_on();
    line(&mut s);
    let m = fail(&mut s, "number_line_jump", json!({"line": "nl", "from": 3, "to": 30}));
    assert!(m.contains("range"), "{m}");
    let m = fail(&mut s, "number_line_jump", json!({"line": "nope", "from": 3, "to": 4}));
    assert!(m.contains("nope"), "{m}");
    let m = fail(&mut s, "number_line_jump", json!({"line": "nl", "from": 3, "to": 3}));
    assert!(!m.is_empty());
}

fn digit(s: &Session, id: &str) -> (String, f64) {
    let o = obj(s, id);
    (o["text"].as_str().unwrap().to_string(), num(&o["pos"][0]))
}

#[test]
fn columns_addition_27_plus_15() {
    let mut s = all_on();
    let o = run(&mut s, "layout_columns_addition", json!({"id": "c", "a": 27, "b": 15, "op": "+", "at": [640, 360], "size": 60}));
    s.typed().unwrap();
    // digits right-aligned: ones share x, tens share x
    let (a0, a1, b0, b1, r0, r1) = ("c_a0", "c_a1", "c_b0", "c_b1", "c_r0", "c_r1");
    let x = |id: &str| digit(&s, id).1;
    assert_eq!(digit(&s, a0).0, "7");
    assert_eq!(digit(&s, a1).0, "2");
    assert_eq!(digit(&s, b0).0, "5");
    assert_eq!(digit(&s, b1).0, "1");
    assert!((x(a0) - x(b0)).abs() < 1e-9 && (x(a0) - x(r0)).abs() < 1e-9, "ones column aligned");
    assert!((x(a1) - x(b1)).abs() < 1e-9 && (x(a1) - x(r1)).abs() < 1e-9, "tens column aligned");
    assert!(x(a1) < x(a0), "tens left of ones");
    // result 42
    assert_eq!(digit(&s, r1).0, "4");
    assert_eq!(digit(&s, r0).0, "2");
    // carry from ones into tens: a separate object over the tens column
    assert_eq!(text_of(&s, "c_c1"), "1");
    assert!((x("c_c1") - x(a1)).abs() < 1e-9, "carry sits over the tens column");
    assert_eq!(text_of(&s, "c_op"), "+");
    obj(&s, "c_rule");
    for id in ["c_c1", "c_r0", "c_r1", "c_a0", "c_op", "c_rule"] {
        assert!(o.created.contains(&id.to_string()), "{id}");
    }
    let cols = o.data["columns"].as_array().unwrap();
    assert_eq!(cols[0], json!(["c_a0", "c_b0", "c_r0"]));
    assert_eq!(cols[1], json!(["c_c1", "c_a1", "c_b1", "c_r1"]));
}

#[test]
fn columns_no_carry_when_none_and_growing_result() {
    let mut s = all_on();
    run(&mut s, "layout_columns_addition", json!({"id": "d", "a": 12, "b": 7, "op": "+", "at": [640, 360]}));
    assert!(find_object(s.scene(), "d_c1").is_none(), "12 + 7 has no carry");
    run(&mut s, "layout_columns_addition", json!({"id": "e", "a": 99, "b": 1, "op": "+", "at": [640, 360]}));
    assert_eq!(text_of(&s, "e_r2"), "1");
    assert_eq!(text_of(&s, "e_r1"), "0");
    assert_eq!(text_of(&s, "e_r0"), "0");
    assert_eq!(text_of(&s, "e_c1"), "1");
}

#[test]
fn columns_subtraction_with_borrow() {
    let mut s = all_on();
    run(&mut s, "layout_columns_addition", json!({"id": "s", "a": 52, "b": 17, "op": "-", "at": [640, 360]}));
    assert_eq!(text_of(&s, "s_r1"), "3");
    assert_eq!(text_of(&s, "s_r0"), "5");
    assert_eq!(text_of(&s, "s_op"), "−");
    assert_eq!(text_of(&s, "s_c0"), "1", "a ten is borrowed into the ones column");
    assert_eq!(text_of(&s, "s_l1"), "4", "the tens digit shrinks to 4");
    let m = fail(&mut s, "layout_columns_addition", json!({"a": 5, "b": 17, "op": "-", "at": [640, 360]}));
    assert!(m.contains("negative") || m.contains("smaller"), "{m}");
    let m = fail(&mut s, "layout_columns_addition", json!({"a": 5, "b": 17, "op": "*", "at": [640, 360]}));
    assert!(m.contains("op"), "{m}");
}
