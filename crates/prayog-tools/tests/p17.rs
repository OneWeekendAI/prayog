//! Linear-algebra primitives: grid_transform (matrix morph, eigen lines) and ui_slider.
use prayog_core::expr::Expr;
use prayog_core::{frame, Item, Scene};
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
fn scene(s: &Session) -> Scene {
    serde_json::from_value(s.scene().clone()).unwrap()
}
fn axes(s: &mut Session) {
    run(s, "layout_axes", json!({"id": "ax", "x_range": [-4, 4, 1], "y_range": [-4, 4, 1], "rect": [200, 60, 480, 480]}));
}
fn obj(s: &Session, id: &str) -> Value {
    s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == id).unwrap_or_else(|| panic!("no object {id}")).clone()
}
fn ev(e: &Value, vars: &[(&str, f64)]) -> f64 {
    match e {
        Value::Number(n) => n.as_f64().unwrap(),
        Value::String(t) => Expr::parse(t).unwrap().eval(vars).unwrap_or_else(|e| panic!("eval {t}: {e}")),
        o => panic!("not an expression: {o}"),
    }
}
/// Point of a parametric object at parameter `sv`.
fn par_at(s: &Session, id: &str, sv: f64, t: Option<f64>) -> [f64; 2] {
    let o = obj(s, id);
    let mut vars = vec![("s", sv)];
    if let Some(t) = t {
        vars.push(("t", t));
    }
    [ev(&o["x"], &vars), ev(&o["y"], &vars)]
}
fn close(a: [f64; 2], b: [f64; 2]) {
    assert!((a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9, "{a:?} != {b:?}");
}

#[test]
fn grid_line_endpoints_map_through_the_matrix() {
    let mut s = all_on();
    axes(&mut s);
    run(&mut s, "grid_transform", json!({"axes": "ax", "matrix": [[1, 1], [0, 2]], "range": 2, "id": "g"}));
    assert!(scene(&s).validate().is_empty(), "{:?}", scene(&s).validate());
    // y = 1 is line index 3 (k = i - range); its ends (-2,1) and (2,1) map to (-1,2) and (3,2)
    close(par_at(&s, "g_h3", -2.0, None), [-1.0, 2.0]);
    close(par_at(&s, "g_h3", 2.0, None), [3.0, 2.0]);
    // x = 1 runs (1,-2) to (1,2): maps to (-1,-4) and (3,4)
    close(par_at(&s, "g_v3", -2.0, None), [-1.0, -4.0]);
    close(par_at(&s, "g_v3", 2.0, None), [3.0, 4.0]);
    // the original grid is the identity
    close(par_at(&s, "g_o_h3", 2.0, None), [2.0, 1.0]);
}

#[test]
fn halfway_through_the_morph_the_grid_is_halfway() {
    let mut s = all_on();
    axes(&mut s);
    run(&mut s, "var_add", json!({"name": "t", "value": 0.5}));
    run(&mut s, "grid_transform", json!({"axes": "ax", "matrix": [[1, 1], [0, 2]], "range": 2, "t": "t", "id": "g"}));
    // I + 0.5 (A - I) = [[1, .5], [0, 1.5]]; (2, 1) -> (2.5, 1.5)
    close(par_at(&s, "g_h3", 2.0, Some(0.5)), [2.5, 1.5]);
    close(par_at(&s, "g_h3", 2.0, Some(0.0)), [2.0, 1.0]);
    close(par_at(&s, "g_h3", 2.0, Some(1.0)), [3.0, 2.0]);
}

fn shoelace(p: &[[f64; 2]]) -> f64 {
    let n = p.len();
    (0..n).map(|i| p[i][0] * p[(i + 1) % n][1] - p[(i + 1) % n][0] * p[i][1]).sum::<f64>() / 2.0
}

#[test]
fn unit_square_image_has_area_abs_det() {
    for (m, det) in [(json!([[1, 1], [0, 2]]), 2.0), (json!([[2, 1], [1, 3]]), 5.0), (json!([[0, -1], [1, 0]]), 1.0), (json!([[1, 2], [3, 1]]), -5.0)] {
        let mut s = all_on();
        axes(&mut s);
        run(&mut s, "grid_transform", json!({"axes": "ax", "matrix": m, "range": 2, "id": "g"}));
        let o = obj(&s, "g_square");
        let pts: Vec<[f64; 2]> = o["points"].as_array().unwrap().iter().map(|p| [ev(&p[0], &[]), ev(&p[1], &[])]).collect();
        assert_eq!(pts.len(), 4);
        assert!((shoelace(&pts).abs() - f64::abs(det)).abs() < 1e-9, "{m}: {pts:?}");
    }
}

#[test]
fn eigen_lines_of_symmetric_matrix_are_y_equals_x_and_minus_x() {
    let mut s = all_on();
    axes(&mut s);
    let o = run(&mut s, "grid_transform", json!({"axes": "ax", "matrix": [[2, 1], [1, 2]], "range": 2, "eigen_lines": true, "id": "g"}));
    assert_eq!(o.data["eigenvalues"], json!([3.0, 1.0]));
    let mut slopes = vec![];
    for id in ["g_eig1", "g_eig2"] {
        let (p, q) = (par_at(&s, id, 1.0, None), par_at(&s, id, -1.0, None));
        close([p[0] + q[0], p[1] + q[1]], [0.0, 0.0]); // through the origin
        assert!(p[0].abs() > 0.1);
        slopes.push((p[1] / p[0]).round());
    }
    slopes.sort_by(f64::total_cmp);
    assert_eq!(slopes, vec![-1.0, 1.0]);
}

#[test]
fn rotation_has_no_real_eigen_lines_and_says_so() {
    let mut s = all_on();
    axes(&mut s);
    let o = run(&mut s, "grid_transform", json!({"axes": "ax", "matrix": [[0, -1], [1, 0]], "range": 2, "eigen_lines": true, "id": "g"}));
    assert!(o.warnings.iter().any(|w| w.contains("no real eigen")), "{:?}", o.warnings);
}

fn slider_knob_x(value: f64) -> f64 {
    let mut s = all_on();
    run(&mut s, "var_add", json!({"name": "k", "value": value}));
    run(&mut s, "ui_slider", json!({"var": "k", "min": 0, "max": 10, "at": [100, 600], "width": 400, "id": "sl"}));
    run(&mut s, "anim_fade_in", json!({"target": "sl", "start": 0.0, "duration": 0.1}));
    assert!(scene(&s).validate().is_empty(), "{:?}", scene(&s).validate());
    let knob = frame(&scene(&s), 9.0)
        .into_iter()
        .filter_map(|i| match i {
            Item::Circle { id, c, opacity, .. } if id == "sl_knob" && opacity > 0.0 => Some(c),
            _ => None,
        })
        .next()
        .expect("knob drawn");
    f64::from(knob[0])
}

#[test]
fn slider_knob_follows_the_tracker_linearly() {
    let (a, b, c) = (slider_knob_x(0.0), slider_knob_x(2.5), slider_knob_x(10.0));
    assert!((a - 100.0).abs() < 1.0 && (b - 200.0).abs() < 1.0 && (c - 500.0).abs() < 1.0, "{a} {b} {c}");
}

#[test]
fn slider_rejects_unknown_var_and_bad_range() {
    let mut s = all_on();
    let e = call(&mut s, "ui_slider", json!({"var": "nope", "min": 0, "max": 1, "at": [0, 0], "width": 100})).expect_err("fails").0;
    assert!(e.contains("nope"), "{e}");
    run(&mut s, "var_add", json!({"name": "k", "value": 0.0}));
    assert!(call(&mut s, "ui_slider", json!({"var": "k", "min": 1, "max": 1, "at": [0, 0], "width": 100})).is_err());
}

#[test]
fn interactive_slider_registers_a_player_control() {
    let mut s = all_on();
    run(&mut s, "var_add", json!({"name": "k", "value": 1}));
    run(&mut s, "ui_slider", json!({"var": "k", "min": 0, "max": 10, "at": [100, 600], "width": 400, "id": "sl", "interactive": true, "step": 0.5, "beat": "beat2"}));
    let iv = scene(&s).interactive.clone();
    assert_eq!(iv.len(), 1);
    assert_eq!((iv[0].var.as_str(), iv[0].min, iv[0].max, iv[0].step), ("k", 0.0, 10.0, Some(0.5)));
    assert_eq!(iv[0].beat.as_deref(), Some("beat2"));
    // a second call for the same variable replaces the entry; a plain slider adds none
    run(&mut s, "ui_slider", json!({"var": "k", "min": 0, "max": 5, "at": [100, 500], "width": 400, "id": "sl2", "interactive": true}));
    assert_eq!(scene(&s).interactive.len(), 1);
    assert_eq!(scene(&s).interactive[0].max, 5.0);
    assert!(scene(&s).validate().is_empty());
    let mut p = all_on();
    run(&mut p, "var_add", json!({"name": "k", "value": 1}));
    run(&mut p, "ui_slider", json!({"var": "k", "min": 0, "max": 10, "at": [100, 600], "width": 400}));
    assert!(scene(&p).interactive.is_empty());
    assert!(call(&mut s, "ui_slider", json!({"var": "k", "min": 0, "max": 1, "at": [0, 0], "width": 10, "interactive": true, "step": -1})).is_err());
}

#[test]
fn ui_quiz_adds_a_question_and_validate_rejects_bad_ones() {
    let mut s = all_on();
    let ok = json!({"question": "Which falls first?", "choices": ["heavy", "light", "both"], "answer": 2, "beat": 1.0, "explain": "g is the same."});
    run(&mut s, "ui_quiz", ok.clone());
    let q = &scene(&s).quiz;
    assert_eq!((q.len(), q[0].id.as_str(), q[0].answer, q[0].choices.len()), (1, "quiz1", 2, 3));
    assert_eq!(q[0].explain.as_deref(), Some("g is the same."));
    assert!(scene(&s).validate().is_empty(), "{:?}", scene(&s).validate());
    // same id replaces; no quiz means the key is absent from the JSON
    run(&mut s, "ui_quiz", json!({"id": "quiz1", "question": "Q", "choices": ["a", "b"], "answer": 0, "beat": 0.5}));
    assert_eq!(scene(&s).quiz.len(), 1);
    assert!(all_on().scene().get("quiz").is_none());
    // tool-level rejections
    assert!(call(&mut s, "ui_quiz", json!({"question": "Q", "choices": ["a"], "answer": 0, "beat": 0})).is_err());
    assert!(call(&mut s, "ui_quiz", json!({"question": "Q", "choices": ["a", "b"], "answer": 2, "beat": 0})).is_err());
    // validate / lint catch hand-edited scenes: answer out of range, one choice, beat past the duration
    let mut bad = scene(&s);
    bad.quiz[0].answer = 5;
    assert!(bad.validate().iter().any(|e| e.contains("out of range")), "{:?}", bad.validate());
    bad.quiz[0].answer = 0;
    bad.quiz[0].choices.truncate(1);
    assert!(bad.validate().iter().any(|e| e.contains("at least 2")));
    bad.quiz[0].choices = vec!["a".into(), "b".into()];
    bad.quiz[0].beat = bad.duration + 1.0;
    assert!(bad.validate().iter().any(|e| e.contains("duration")));
    // an edit that would leave a bad quiz in the session is rejected outright
    let e = s.edit(|d| {
        d.scene["quiz"][0]["answer"] = json!(9);
        Ok(())
    });
    assert!(e.unwrap_err().to_string().contains("quiz"));
}
