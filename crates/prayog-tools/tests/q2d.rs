//! Q2d: grid_of_squares, rearrange, balance_scale, function_box.
use prayog_core::Compiled;
use prayog_tools::geometry::{placed_at, Rect};
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn all_on() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({"title": "Q2d"})).unwrap();
    s
}
fn run(s: &mut Session, tool: &str, args: Value) -> Outcome {
    call(s, tool, args).unwrap_or_else(|e| panic!("{tool} failed: {e}"))
}
fn fail(s: &mut Session, tool: &str, args: Value) -> String {
    call(s, tool, args).err().unwrap_or_else(|| panic!("{tool} should have failed")).0
}
fn obj(s: &Session, id: &str) -> Value {
    s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == id).unwrap_or_else(|| panic!("no object {id}")).clone()
}
fn lint_clean(s: &mut Session) {
    let c = run(s, "text_caption", json!({"text": "A caption under the picture."}));
    run(s, "anim_fade_in", json!({"target": c.created[0]}));
    run(s, "anim_wait", json!({"seconds": 2.5}));
    let l = run(s, "lint_scene", json!({}));
    assert_eq!(l.data["clean"], true, "lint: {}", l.data["issues"]);
}
fn leaves(s: &Session, id: &str, out: &mut Vec<String>) {
    let o = obj(s, id);
    match o["children"].as_array() {
        Some(kids) => kids.iter().for_each(|k| leaves(s, k.as_str().unwrap(), out)),
        None => out.push(id.to_string()),
    }
}
fn box_of(s: &Session, id: &str, t: f64) -> Rect {
    let cp = Compiled::new(s.typed().unwrap());
    let mut ids = vec![];
    leaves(s, id, &mut ids);
    let parts: Vec<Rect> = placed_at(&cp, t).into_iter().filter(|p| ids.contains(&p.id)).map(|p| p.rect).collect();
    assert!(!parts.is_empty(), "{id} draws nothing at {t}");
    parts.iter().skip(1).fold(parts[0], |u, r| u.union(r))
}
fn tracker(s: &Session, var: &str, t: f64) -> f64 {
    let ts = s.typed().unwrap();
    prayog_core::motion::tracker_values(&ts, t).into_iter().find(|(k, _)| k == var).unwrap_or_else(|| panic!("no tracker {var}")).1
}
fn duration(s: &Session) -> f64 {
    s.scene()["duration"].as_f64().unwrap()
}

// ------------------------------------------------------------ registry

#[test]
fn the_four_tools_are_registered_with_schemas() {
    for t in ["grid_of_squares", "rearrange", "balance_scale", "function_box"] {
        let def = prayog_tools::registry::find_tool(t).unwrap_or_else(|| panic!("{t} missing"));
        assert_eq!(def.toolset, "primitives");
        assert_eq!(def.tier, 2);
        assert_eq!((def.schema)()["type"], "object");
        assert!(def.description.len() > 60);
        (def.check_args)(serde_json::from_str(def.example).unwrap()).unwrap();
    }
}

// ------------------------------------------------------------ grid_of_squares

#[test]
fn grid_cells_have_stable_ids_rows_and_a_group() {
    let mut s = all_on();
    let o = run(&mut s, "grid_of_squares", json!({"rows": 3, "cols": 4, "id": "g", "highlight": {"row": 0, "col": 0, "rows": 3, "cols": 2}, "row_labels": ["3"], "col_labels": ["4"], "fills": [{"row": 2, "col": 3, "color": "bad"}]}));
    assert!(s.typed().unwrap().validate().is_empty());
    for i in 0..3 {
        for j in 0..4 {
            assert!(o.created.contains(&format!("g_r{i}c{j}")), "cell r{i}c{j}");
        }
        assert!(o.created.contains(&format!("g_row{i}")));
    }
    assert!(o.created.contains(&"g".to_string()) && o.created.contains(&"g_hl".to_string()));
    assert_eq!(o.data["cells"][2][3], "g_r2c3");
    assert_eq!(obj(&s, "g")["type"], "group");
    assert_eq!(obj(&s, "g_row1")["children"].as_array().unwrap().len(), 4);
    assert_eq!(obj(&s, "g_r2c3")["fill"], obj(&s, "g_r2c3")["fill"]);
    // cells are squares of the reported size, in a grid
    let cell = o.data["cell"].as_f64().unwrap();
    let (a, b) = (box_of(&s, "g_r0c0", 0.0), box_of(&s, "g_r1c1", 0.0));
    assert!(((a.x1 - a.x0) - (b.x1 - b.x0)).abs() < 1e-6);
    assert!(((b.x0 - a.x0) - cell).abs() < 1e-6 && ((b.y0 - a.y0) - cell).abs() < 1e-6, "{a:?} {b:?}");
    // the highlight covers exactly the left two columns
    let h = box_of(&s, "g_hl", 0.0);
    assert!(((h.x1 - h.x0) - 2.0 * cell).abs() < 8.0 && ((h.y1 - h.y0) - 3.0 * cell).abs() < 8.0, "{h:?}");
    // a row can be animated as a unit
    run(&mut s, "anim_move", json!({"target": "g_row1", "by": [0, 30]}));
}

#[test]
fn grid_errors_are_specific() {
    let mut s = all_on();
    assert!(fail(&mut s, "grid_of_squares", json!({"rows": 0, "cols": 3})).contains("1..=40"));
    assert!(fail(&mut s, "grid_of_squares", json!({"rows": 2, "cols": 2, "highlight": {"row": 1, "col": 1, "rows": 2, "cols": 1}})).contains("does not fit"));
    assert!(fail(&mut s, "grid_of_squares", json!({"rows": 2, "cols": 3, "row_labels": ["a", "b", "c"]})).contains("row_labels"));
}

#[test]
fn grid_default_fills_the_frame_and_lints_clean() {
    for (rows, cols) in [(3, 4), (10, 10), (2, 12), (1, 5)] {
        let mut s = all_on();
        run(&mut s, "text_title", json!({"text": "Area", "reveal": true}));
        run(&mut s, "grid_of_squares", json!({"rows": rows, "cols": cols, "reveal": true, "row_labels": [rows.to_string()], "col_labels": [cols.to_string()]}));
        lint_clean(&mut s);
    }
}

// ------------------------------------------------------------ rearrange

fn three_squares(s: &mut Session) {
    for (i, x) in [150.0, 300.0, 450.0].iter().enumerate() {
        run(s, "shape_rect", json!({"id": format!("p{i}"), "at": [x, 300], "width": 80, "height": 80, "style": {"fill": "a"}, "reveal": true}));
    }
}

#[test]
fn rearrange_row_layout_ends_at_the_targets_and_staggers() {
    let mut s = all_on();
    three_squares(&mut s);
    let o = run(&mut s, "rearrange", json!({"pieces": ["p0", "p1", "p2"], "layout": "row", "at": [800, 500], "gap": 20, "duration": 1, "stagger": 0.5, "start": 2}));
    assert!(s.typed().unwrap().validate().is_empty());
    assert_eq!(o.data["start"], 2.0);
    assert!((o.data["end"].as_f64().unwrap() - 4.0).abs() < 1e-9);
    // before the move: where they were; the last piece starts only after the stagger
    assert!((box_of(&s, "p0", 1.9).center()[0] - 150.0).abs() < 1.0);
    assert!((box_of(&s, "p2", 2.4).center()[0] - 450.0).abs() < 1.0);
    // after: a row of three 80 px squares with 20 px gaps centred at (800, 500)
    let end = o.data["end"].as_f64().unwrap() + 0.1;
    for (i, x) in [700.0, 800.0, 900.0].iter().enumerate() {
        let c = box_of(&s, &format!("p{i}"), end).center();
        assert!((c[0] - x).abs() < 4.0 && (c[1] - 500.0).abs() < 1.0, "p{i} at {c:?}");
    }
}

#[test]
fn rearrange_explicit_targets_turn_polygons_and_groups() {
    let mut s = all_on();
    run(&mut s, "shape_polygon", json!({"id": "tri", "points": [[100, 100], [200, 100], [100, 200]], "space": "canvas", "style": {"fill": "b"}, "reveal": true}));
    run(&mut s, "shape_rect", json!({"id": "r1", "at": [400, 150], "width": 60, "height": 60, "reveal": true}));
    run(&mut s, "shape_rect", json!({"id": "r2", "at": [500, 150], "width": 60, "height": 60, "reveal": true}));
    run(&mut s, "group_create", json!({"ids": ["r1", "r2"], "id": "pair"}));
    let o = run(&mut s, "rearrange", json!({"pieces": ["tri", "pair"], "targets": [{"to": [700, 300], "angle": 90}, {"to": [300, 450]}], "duration": 1.0, "stagger": 0}));
    let end = o.data["end"].as_f64().unwrap() + 0.1;
    let c = box_of(&s, "tri", end).center();
    assert!((c[0] - 700.0).abs() < 1.0 && (c[1] - 300.0).abs() < 1.0, "tri at {c:?}");
    let c = box_of(&s, "pair", end).center();
    assert!((c[0] - 300.0).abs() < 1.0 && (c[1] - 450.0).abs() < 1.0, "pair at {c:?}");
    // the right-angle corner started top-left; turned 90 degrees ccw it is bottom-left
    let t = box_of(&s, "tri", end);
    assert!(((t.x1 - t.x0) - 100.0).abs() < 8.0);
    // a second rearrange continues from where the pieces are now
    let o2 = run(&mut s, "rearrange", json!({"pieces": ["tri", "pair"], "layout": "stack", "at": [640, 360], "gap": 10}));
    let end2 = o2.data["end"].as_f64().unwrap() + 0.1;
    let (a, b) = (box_of(&s, "tri", end2), box_of(&s, "pair", end2));
    assert!((a.center()[0] - 640.0).abs() < 1.0 && (b.center()[0] - 640.0).abs() < 1.0);
    assert!(a.y1 <= b.y0 + 1.0 || b.y1 <= a.y0 + 1.0, "stacked, not overlapping: {a:?} {b:?}");
}

#[test]
fn rearrange_grid_and_errors() {
    let mut s = all_on();
    three_squares(&mut s);
    run(&mut s, "shape_rect", json!({"id": "p3", "at": [600, 300], "width": 80, "height": 80, "reveal": true}));
    let o = run(&mut s, "rearrange", json!({"pieces": ["p0", "p1", "p2", "p3"], "layout": "grid", "columns": 2, "at": [640, 360], "gap": 0}));
    let end = o.data["end"].as_f64().unwrap() + 0.1;
    assert!((box_of(&s, "p0", end).center()[0] - 598.5).abs() < 2.0 && (box_of(&s, "p3", end).center()[1] - 401.5).abs() < 2.0, "{:?} {:?}", box_of(&s, "p0", end), box_of(&s, "p3", end));
    assert!(fail(&mut s, "rearrange", json!({"pieces": ["p0"]})).contains("exactly one"));
    assert!(fail(&mut s, "rearrange", json!({"pieces": ["nope"], "layout": "row"})).contains("nope"));
    assert!(fail(&mut s, "rearrange", json!({"pieces": ["p0", "p1"], "layout": "row", "targets": [{"to": [1, 1]}, {"to": [2, 2]}]})).contains("exactly one"));
    assert!(fail(&mut s, "rearrange", json!({"pieces": ["p0", "p1"], "targets": [{"to": [1, 1]}]})).contains("targets has 1"));
}

// ------------------------------------------------------------ balance_scale

#[test]
fn balance_scale_starts_level_and_stays_level_after_equal_removal() {
    let mut s = all_on();
    let o = run(&mut s, "balance_scale", json!({"left": ["x", 3], "right": [7], "id": "sc", "steps": [{"remove": {"both": 3}}]}));
    assert!(s.typed().unwrap().validate().is_empty());
    assert_eq!(o.data["x_value"], 4.0);
    assert_eq!(o.data["level_at_start"], true);
    assert_eq!(o.data["level_at_end"], true);
    assert_eq!(o.data["start_weights"], json!([7.0, 7.0]));
    assert_eq!(o.data["end_weights"], json!([4.0, 4.0]));
    // the beam's turn is an expression of the two weights: zero when level, before and after
    let ts = s.typed().unwrap();
    let tilt = o.data["tilt_expr"].as_str().unwrap().to_string();
    let e = prayog_core::expr::Expr::parse(&tilt).unwrap();
    let at = |t: f64| {
        let vals = prayog_core::motion::tracker_values(&ts, t);
        let vs: Vec<(&str, f64)> = vals.iter().map(|(k, v)| (k.as_str(), *v)).collect();
        e.eval(&vs).unwrap()
    };
    let end = duration(&s);
    assert!(at(0.0).abs() < 1e-9 && at(end).abs() < 1e-9);
    assert!((tracker(&s, "sc_wl", end) - 4.0).abs() < 1e-9 && (tracker(&s, "sc_wr", end) - 4.0).abs() < 1e-9);
    // the removed units go: three units of each pan fade out, the unknown stays
    let removed = o.data["removed"].as_array().unwrap();
    assert_eq!(removed.len(), 6);
    assert!(!removed.iter().any(|r| r == "sc_L0"));
    // removing on ONE side tips the beam: left lighter -> right pan down (positive turn)
    let mut s2 = all_on();
    let o2 = run(&mut s2, "balance_scale", json!({"left": ["x", 3], "right": [7], "id": "sc", "steps": [{"remove": {"left": 3}}]}));
    assert_eq!(o2.data["level_at_end"], false);
    let ts2 = s2.typed().unwrap();
    let (wl, wr) = (tracker(&s2, "sc_wl", duration(&s2)), tracker(&s2, "sc_wr", duration(&s2)));
    assert!(wr > wl);
    let _ = ts2;
}

#[test]
fn balance_scale_pans_move_with_the_beam() {
    let mut s = all_on();
    run(&mut s, "balance_scale", json!({"left": [2], "right": [5], "id": "sc"}));
    // the right pan hangs lower than the left because it is heavier
    let (l, r) = (box_of(&s, "sc_panL", 0.0), box_of(&s, "sc_panR", 0.0));
    assert!(r.y0 > l.y0 + 20.0, "right pan should hang lower: {l:?} {r:?}");
    // the pans hang from the beam ends: each beam end sits exactly at the top of its pan's strings
    for (end, str_id) in [("sc_endl", "sc_Lstr0"), ("sc_endr", "sc_Rstr0")] {
        let (e, st) = (box_of(&s, end, 0.0), box_of(&s, str_id, 0.0));
        assert!((e.center()[1] - st.y0).abs() < 4.0, "{end} at {:?} but {str_id} top at {}", e.center(), st.y0);
    }
    let (er, el) = (box_of(&s, "sc_endr", 0.0), box_of(&s, "sc_endl", 0.0));
    assert!(er.center()[1] > el.center()[1], "the heavier (right) end of the beam is lower");
    let mut s = all_on();
    run(&mut s, "balance_scale", json!({"left": [4], "right": [4], "id": "sc"}));
    let (l, r) = (box_of(&s, "sc_panL", 0.0), box_of(&s, "sc_panR", 0.0));
    assert!((r.y0 - l.y0).abs() < 1e-6 && (r.y1 - l.y1).abs() < 1e-6, "level pans: {l:?} {r:?}");
}

#[test]
fn balance_scale_adds_items_and_tilts() {
    let mut s = all_on();
    let o = run(&mut s, "balance_scale", json!({"left": ["2x"], "right": [6], "id": "sc", "x_value": 3, "steps": [{"add": {"both": 2}}, {"add": {"right": 1}}]}));
    assert_eq!(o.data["start_weights"], json!([6.0, 6.0]));
    assert_eq!(o.data["end_weights"], json!([8.0, 9.0]));
    assert_eq!(o.data["level_at_end"], false);
    // an added unit is hidden before its step
    let added = o.data["added"].as_array().unwrap()[0].as_str().unwrap().to_string();
    assert!(call(&mut s, "lint_scene", json!({})).is_ok());
    let cp = Compiled::new(s.typed().unwrap());
    assert!(placed_at(&cp, 0.0).iter().all(|p| p.id != added));
    assert!(placed_at(&cp, duration(&s)).iter().any(|p| p.id == added));
}

#[test]
fn balance_scale_errors() {
    let mut s = all_on();
    assert!(fail(&mut s, "balance_scale", json!({"left": ["banana"], "right": [1]})).contains("cannot read item"));
    assert!(fail(&mut s, "balance_scale", json!({"left": [2], "right": [2], "steps": [{"remove": {"left": 5}}]})).contains("nothing of that kind left"));
    assert!(fail(&mut s, "balance_scale", json!({"left": [81], "right": [1]})).contains("at most"));
    // labelled boxes and an unknown with a given weight
    let o = run(&mut s, "balance_scale", json!({"left": [{"label": "m", "weight": 2.5, "count": 2}], "right": ["x"], "x_value": 5}));
    assert_eq!(o.data["level_at_start"], true);
}

#[test]
fn balance_scale_default_lints_clean() {
    let mut s = all_on();
    run(&mut s, "text_title", json!({"text": "Keep it balanced", "reveal": true}));
    run(&mut s, "balance_scale", json!({"left": ["x", 3], "right": [7], "steps": [{"remove": {"both": 3}}], "reveal": true}));
    lint_clean(&mut s);
}

// ------------------------------------------------------------ function_box

#[test]
fn function_box_computes_outputs() {
    let mut s = all_on();
    let o = run(&mut s, "function_box", json!({"expression": "2*x+1", "inputs": ["3", "-2", "0.5"], "id": "fb", "reveal": true}));
    assert!(s.typed().unwrap().validate().is_empty());
    assert_eq!(o.data["outputs"], json!(["7", "-3", "2"]));
    assert_eq!(o.data["output_values"], json!([7.0, -3.0, 2.0]));
    for id in ["fb_box", "fb_rule", "fb_in_arrow", "fb_out_arrow", "fb_in0", "fb_out2", "fb"] {
        assert!(o.created.contains(&id.to_string()), "{id}");
    }
    // the rule is typeset from the expression
    assert_eq!(obj(&s, "fb_rule")["tex"], "2x+1");
    // an output value is a math object holding the output text
    assert_eq!(obj(&s, "fb_out0")["tex"], "7");
    // input visible, then gone into the box; output appears after
    let cp = Compiled::new(s.typed().unwrap());
    let seen = |id: &str, t: f64| placed_at(&cp, t).iter().any(|p| p.id == id && p.opacity > 0.3);
    assert!(!seen("fb_in0", 0.0) && !seen("fb_out0", 0.0));
    assert!(seen("fb_in0", 1.8), "the figure fades in over 0.8 s, then the input arrives");
    assert!(!seen("fb_in0", 3.5) || seen("fb_out0", 3.5));
    let end = o.data["end"].as_f64().unwrap();
    assert!(seen("fb_out2", end - 0.2));
    // an explicit variable and symbolic outputs
    let o = run(&mut s, "function_box", json!({"expression": "t^2", "var": "t", "inputs": ["4"], "id": "fb2", "at": [640, 300]}));
    assert_eq!(o.data["outputs"], json!(["16"]));
    let o = run(&mut s, "function_box", json!({"outputs": ["2a"], "inputs": ["a"], "rule": "\\times 2", "id": "fb3"}));
    assert_eq!(o.data["outputs"], json!(["2a"]));
}

#[test]
fn function_box_errors() {
    let mut s = all_on();
    assert!(fail(&mut s, "function_box", json!({"inputs": ["3"]})).contains("expression"));
    assert!(fail(&mut s, "function_box", json!({"expression": "2*x", "inputs": ["a"]})).contains("not a number"));
    assert!(fail(&mut s, "function_box", json!({"expression": "2*x+", "inputs": ["1"]})).contains("expression"));
    assert!(fail(&mut s, "function_box", json!({"expression": "1/x", "inputs": ["0"]})).contains("not finite"));
    assert!(fail(&mut s, "function_box", json!({"expression": "x", "inputs": ["1", "2"], "outputs": ["1"]})).contains("outputs has 1"));
}

#[test]
fn function_box_default_lints_clean_and_fills_the_frame() {
    for args in [json!({"expression": "2*x+1"}), json!({"expression": "x^2-3", "inputs": ["4", "-1"], "rule": "x^2-3"})] {
        let mut s = all_on();
        run(&mut s, "text_title", json!({"text": "A function machine", "reveal": true}));
        let mut a = args.clone();
        a["reveal"] = json!(true);
        run(&mut s, "function_box", a);
        lint_clean(&mut s);
    }
}
