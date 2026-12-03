//! matrix_grid / matrix_row_op and grid_transform det_area: closed-form checks (hand-computed constants).
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn all_on() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    run(&mut s, "scene_new", json!({}));
    s
}
fn run(s: &mut Session, tool: &str, args: Value) -> Outcome {
    call(s, tool, args).unwrap_or_else(|e| panic!("{tool} failed: {e}"))
}
fn err(s: &mut Session, tool: &str, args: Value) -> String {
    call(s, tool, args).err().unwrap_or_else(|| panic!("{tool} should fail")).0
}
fn has(s: &Session, id: &str) -> bool {
    s.scene()["objects"].as_array().unwrap().iter().any(|o| o["id"] == id)
}
fn mat(o: &Outcome) -> Vec<Vec<String>> {
    o.data["matrix"].as_array().unwrap().iter().map(|r| r.as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect()).collect()
}
fn rows(v: &[&[&str]]) -> Vec<Vec<String>> {
    v.iter().map(|r| r.iter().map(|x| x.to_string()).collect()).collect()
}
fn op(s: &mut Session, args: Value) -> Outcome {
    run(s, "matrix_row_op", args)
}

#[test]
fn grid_builds_tiles_brackets_bar() {
    let mut s = all_on();
    let o = run(&mut s, "matrix_grid", json!({"id": "m", "rows": [[1, 2, 3], [2, 5, 8]], "augment": 2, "highlight_rows": [2]}));
    assert_eq!(mat(&o), rows(&[&["1", "2", "3"], &["2", "5", "8"]]));
    for id in ["m_t1_1", "m_t2_3", "m_c2_3", "m_brl", "m_brr", "m_brlt", "m_brrb", "m_bar", "m"] {
        assert!(has(&s, id), "{id}");
    }
    // flat look: no preset on the tiles; default look: raised
    let preset = |s: &Session, id: &str| s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == id).unwrap()["style"]["preset"].clone();
    assert_eq!(preset(&s, "m_t1_1"), json!("raised"));
    run(&mut s, "matrix_grid", json!({"id": "f", "rows": [[1]], "style": "flat"}));
    assert!(preset(&s, "f_t1_1").is_null() || preset(&s, "f_t1_1") == json!("flat"));
    assert!(!has(&s, "f_bar"));
    // fractions and text are kept
    let o = run(&mut s, "matrix_grid", json!({"id": "q", "rows": [["1/2", -3], [0.25, "x"]]}));
    assert_eq!(mat(&o), rows(&[&["1/2", "-3"], &["1/4", "x"]]));
    assert!(err(&mut s, "matrix_grid", json!({"rows": [[1, 2], [3]]})).contains("same number"));
    assert!(err(&mut s, "matrix_grid", json!({"rows": [[1, 2]], "augment": 2})).contains("augment"));
    let msg = err(&mut s, "matrix_row_op", json!({"matrix": "q", "op": "scale", "i": 2, "k": 2}));
    assert!(msg.contains("not a number"), "{msg}");
}

#[test]
fn swap_scale_add_closed_forms() {
    let mut s = all_on();
    run(&mut s, "matrix_grid", json!({"id": "m", "rows": [[1, 2, 3], [2, 5, 8]], "augment": 2}));
    let o = op(&mut s, json!({"matrix": "m", "op": "add", "target": 2, "source": 1, "k": -2}));
    assert_eq!(mat(&o), rows(&[&["1", "2", "3"], &["0", "1", "2"]]));
    assert_eq!(o.data["label"], "R2 <- R2 - 2 R1");
    assert_eq!(o.data["changed"], json!([[2, 1], [2, 2], [2, 3]]));
    let o = op(&mut s, json!({"matrix": "m", "op": "swap", "i": 1, "j": 2}));
    assert_eq!(mat(&o), rows(&[&["0", "1", "2"], &["1", "2", "3"]]));
    assert_eq!(o.data["label"], "R1 <-> R2");
    let o = op(&mut s, json!({"matrix": "m", "op": "scale", "i": 2, "k": "1/2"}));
    assert_eq!(mat(&o), rows(&[&["0", "1", "2"], &["1/2", "1", "3/2"]]));
    assert_eq!(o.data["label"], "R2 <- 1/2 R2");
    let o = op(&mut s, json!({"matrix": "m", "op": "scale", "i": 2, "k": -1}));
    assert_eq!(o.data["label"], "R2 <- -R2");
    assert_eq!(mat(&o)[1], ["-1/2", "-1", "-3/2"]);
    let o = op(&mut s, json!({"matrix": "m", "op": "add", "target": 1, "source": 2, "k": "1/3"}));
    assert_eq!(o.data["label"], "R1 <- R1 + 1/3 R2");
    // 0 + (1/3)(-1/2) = -1/6 ; 1 + (1/3)(-1) = 2/3 ; 2 + (1/3)(-3/2) = 3/2
    assert_eq!(mat(&o)[0], ["-1/6", "2/3", "3/2"]);
    // timeline gained real actions, later ops start after earlier ones
    let tl = s.scene()["timeline"].as_array().unwrap().clone();
    let on = |kind: &str, target: &str| tl.iter().any(|a| a["action"] == kind && a["target"] == target);
    assert!(on("fade_in", "m_h1_2_1") && on("fade_out", "m_h1_2_1") && on("fade_in", "m_h1_1_1"), "target and source rows light up");
    assert!(on("fade_in", "m_op1") && on("fade_out", "m_c2_1") && on("fade_in", "m_c2_1_v1"), "label and cross-fade");
    assert!(has(&s, "m_op1") && has(&s, "m_c2_1_v1"));
    assert!(o.data["start"].as_f64().unwrap() > 5.0, "ops chain in time: {}", o.data["start"]);
}

#[test]
fn gauss_jordan_reaches_2_3_minus1() {
    // 2x + y - z = 8 ; -3x - y + 2z = -11 ; -2x + y + 2z = -3  ->  (2, 3, -1)
    let mut s = all_on();
    run(&mut s, "matrix_grid", json!({"id": "g", "rows": [[2, 1, -1, 8], [-3, -1, 2, -11], [-2, 1, 2, -3]], "augment": 3}));
    let ops = [
        json!({"op": "scale", "i": 1, "k": "1/2"}),
        json!({"op": "add", "target": 2, "source": 1, "k": 3}),
        json!({"op": "add", "target": 3, "source": 1, "k": 2}),
        json!({"op": "scale", "i": 2, "k": 2}),
        json!({"op": "add", "target": 1, "source": 2, "k": "-1/2"}),
        json!({"op": "add", "target": 3, "source": 2, "k": -2}),
        json!({"op": "scale", "i": 3, "k": -1}),
        json!({"op": "add", "target": 1, "source": 3, "k": 1}),
        json!({"op": "add", "target": 2, "source": 3, "k": -1}),
    ];
    let mut last = None;
    for (n, mut a) in ops.into_iter().enumerate() {
        a["matrix"] = json!("g");
        let o = op(&mut s, a);
        if n == 3 {
            // after R2 <- 2 R2 : [[1,1/2,-1/2,4],[0,1,1,2],[0,2,1,5]]
            assert_eq!(mat(&o), rows(&[&["1", "1/2", "-1/2", "4"], &["0", "1", "1", "2"], &["0", "2", "1", "5"]]));
            assert_eq!(o.data["reduced"], false);
        }
        last = Some(o);
    }
    let o = last.unwrap();
    assert_eq!(mat(&o), rows(&[&["1", "0", "0", "2"], &["0", "1", "0", "3"], &["0", "0", "1", "-1"]]));
    assert_eq!(o.data["reduced"], true);
    assert_eq!(o.data["solution"], json!(["2", "3", "-1"]));
    assert_eq!(o.data["inconsistent"], false);
}

#[test]
fn inconsistent_zero_rows_and_errors() {
    let mut s = all_on();
    // x + y = 1 ; x + y = 3  ->  R2 - R1 gives 0 0 | 2
    run(&mut s, "matrix_grid", json!({"id": "b", "rows": [[1, 1, 1], [1, 1, 3]], "augment": 2}));
    let o = op(&mut s, json!({"matrix": "b", "op": "add", "target": 2, "source": 1, "k": -1}));
    assert_eq!(mat(&o), rows(&[&["1", "1", "1"], &["0", "0", "2"]]));
    assert_eq!(o.data["inconsistent"], true);
    assert_eq!(o.data["zero_rows"], json!([2]));
    assert!(o.data.get("solution").is_none());
    // dependent: x + y = 1 ; 2x + 2y = 2 -> zero row, consistent
    run(&mut s, "matrix_grid", json!({"id": "d", "rows": [[1, 1, 1], [2, 2, 2]], "augment": 2}));
    let o = op(&mut s, json!({"matrix": "d", "op": "add", "target": 2, "source": 1, "k": -2}));
    assert_eq!(o.data["zero_rows"], json!([2]));
    assert_eq!(o.data["inconsistent"], false);
    assert!(o.data.get("solution").is_none());
    // clean errors, and a failed op leaves the stored matrix alone
    for (args, want) in [
        (json!({"op": "scale", "i": 1, "k": 0}), "by 0"),
        (json!({"op": "add", "target": 1, "source": 1, "k": 2}), "different"),
        (json!({"op": "add", "target": 1, "source": 2, "k": 0}), "must not be 0"),
        (json!({"op": "swap", "i": 1, "j": 1}), "different"),
        (json!({"op": "swap", "i": 1, "j": 7}), "outside"),
        (json!({"op": "scale", "i": 1}), "needs `k`"),
        (json!({"op": "scale", "i": 1, "k": "1/0"}), "not a number"),
        (json!({"op": "rotate"}), "unknown op"),
    ] {
        let mut a = args;
        a["matrix"] = json!("d");
        let m = err(&mut s, "matrix_row_op", a);
        assert!(m.contains(want), "{m} should contain {want}");
    }
    assert!(err(&mut s, "matrix_row_op", json!({"matrix": "nope", "op": "swap", "i": 1, "j": 2})).contains("unknown"));
    assert!(err(&mut s, "matrix_row_op", json!({"matrix": "d_t1_1", "op": "swap", "i": 1, "j": 2})).contains("not a matrix_grid"));
    let o = op(&mut s, json!({"matrix": "d", "op": "swap", "i": 1, "j": 2}));
    assert_eq!(mat(&o), rows(&[&["0", "0", "0"], &["1", "1", "1"]]));
}

// ---- grid_transform det_area

fn pt(v: &Value) -> f64 {
    match v {
        Value::String(t) => t.parse().unwrap(),
        v => v.as_f64().unwrap(),
    }
}
fn shoelace(s: &Session, id: &str) -> f64 {
    let o = s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == id).unwrap().clone();
    let p: Vec<(f64, f64)> = o["points"].as_array().unwrap().iter().map(|q| (pt(&q[0]), pt(&q[1]))).collect();
    (0..p.len()).map(|i| p[i].0 * p[(i + 1) % p.len()].1 - p[(i + 1) % p.len()].0 * p[i].1).sum::<f64>() / 2.0
}

#[test]
fn det_area_is_the_signed_shoelace_area() {
    for (m, det) in [(json!([[2, 0], [0, 3]]), 6.0), (json!([[1, 1], [0, 1]]), 1.0), (json!([[0, 1], [1, 0]]), -1.0), (json!([[1, 2], [2, 4]]), 0.0)] {
        let mut s = all_on();
        run(&mut s, "layout_axes", json!({"id": "ax", "x_range": [-5, 5, 1], "y_range": [-5, 5, 1]}));
        let o = run(&mut s, "grid_transform", json!({"axes": "ax", "matrix": m, "id": "g", "det_area": true, "range": 2}));
        assert!((o.data["det"].as_f64().unwrap() - det).abs() < 1e-9, "{m}: {}", o.data["det"]);
        let area = shoelace(&s, "g_square");
        assert!((area - det).abs() < 1e-9, "{m}: shoelace {area} vs {det}");
        assert!((area.abs() - det.abs()).abs() < 1e-9);
        assert!(has(&s, "g_det"));
        let col = s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == "g_square").unwrap()["color"].clone();
        let want = s.palette()[if det < 0.0 { "warn" } else { "accent" }].clone();
        assert_eq!(col, json!(want), "orientation tint for {m}");
        assert_eq!(o.data["orientation"], if det < 0.0 { "flipped" } else if det == 0.0 { "collapsed" } else { "preserved" });
    }
}

#[test]
fn det_label_follows_the_variable_and_default_is_off() {
    let mut s = all_on();
    run(&mut s, "layout_axes", json!({"id": "ax", "x_range": [-5, 5, 1], "y_range": [-5, 5, 1]}));
    run(&mut s, "var_add", json!({"name": "k", "value": 3}));
    let o = run(&mut s, "grid_transform", json!({"axes": "ax", "matrix": [["k", 0], [0, 2]], "id": "h", "det_area": true, "range": 2}));
    assert!((o.data["det"].as_f64().unwrap() - 6.0).abs() < 1e-9);
    let t = s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == "h_det").unwrap().clone();
    assert!(t["text"].as_str().unwrap().contains("det = {"), "{t}");
    let o = run(&mut s, "grid_transform", json!({"axes": "ax", "matrix": [[1, 0], [0, 1]], "id": "p", "range": 2}));
    assert!(!has(&s, "p_det") && o.data.get("det").is_none());
}
