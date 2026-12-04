//! function_map and algebra_tiles: closed-form checks through the tool interface.
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn setup() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    run(&mut s, "scene_new", json!({}));
    s
}
fn run(s: &mut Session, tool: &str, args: Value) -> Outcome {
    call(s, tool, args).unwrap_or_else(|e| panic!("{tool} failed: {e}"))
}
/// A number that the scene stores as a number or as a string.
fn f(v: &Value) -> f64 {
    v.as_f64().or_else(|| v.as_str().and_then(|t| t.parse().ok())).unwrap()
}
/// Width and height of a polygon tile (its bounding box).
fn size(o: &Value) -> f64 {
    let p: Vec<(f64, f64)> = o["points"].as_array().unwrap().iter().map(|q| (f(&q[0]), f(&q[1]))).collect();
    let (xs, ys): (Vec<f64>, Vec<f64>) = p.into_iter().unzip();
    let span = |v: &[f64]| v.iter().cloned().fold(f64::MIN, f64::max) - v.iter().cloned().fold(f64::MAX, f64::min);
    span(&xs) * span(&ys)
}
fn has(s: &Session, id: &str) -> bool {
    s.scene()["objects"].as_array().unwrap().iter().any(|o| o["id"] == id)
}
fn equivalent(_s: &mut Session, a: &str, b: &str) -> bool {
    use prayog_tools::tools::{cas::run_cas, legacy::CasArgs};
    let args = CasArgs { op: "equivalent".into(), expr: a.into(), var: None, other: Some(b.into()), vars: None, lo: None, hi: None };
    run_cas(&args).map(|o| o.data["equivalent"] == true).unwrap_or(false)
}

#[test]
fn composition_values_and_composite() {
    let mut s = setup();
    let o = run(&mut s, "function_map", json!({"mode": "composition", "f": "2*x+3", "g": "x^2", "values": [1, 2], "id": "c"}));
    let v = o.data["values"].as_array().unwrap();
    assert_eq!((f(&v[0]["fx"]), f(&v[0]["gfx"])), (5.0, 25.0));
    assert_eq!((f(&v[1]["fx"]), f(&v[1]["gfx"])), (7.0, 49.0));
    let comp = o.data["composite"].as_str().unwrap().to_string();
    assert!(equivalent(&mut s, &comp, "(2*x+3)^2"), "composite {comp}");
    assert!(!equivalent(&mut s, &comp, "(2*x+4)^2"), "the equivalence check can fail");
    for id in ["c", "c_o1", "c_o2", "c_o3", "c_d1_1", "c_d3_2", "c_a1_1", "c_a2_2", "c_composite"] {
        assert!(has(&s, id), "{id}");
    }
}

#[test]
fn composition_merges_equal_images() {
    // f = x^2 sends -1 and 1 to the same point of Y
    let mut s = setup();
    let o = run(&mut s, "function_map", json!({"f": "x^2", "g": "x+1", "values": [-1, 1, 2], "id": "m"}));
    assert_eq!(f(&o.data["values"][0]["gfx"]), 2.0);
    assert!(has(&s, "m_d2_2") && !has(&s, "m_d2_3"), "Y column has two dots: 1 and 4");
    assert!(call(&mut s, "function_map", json!({"f": "x", "g": "ln(x)", "values": [-1]})).is_err());
}

fn inverse(args: Value) -> (Outcome, Session) {
    let mut s = setup();
    run(&mut s, "layout_axes", json!({"id": "ax", "x_range": [-10, 10, 2], "y_range": [-10, 10, 2], "rect": [100, 100, 560, 560]}));
    let mut a = json!({"mode": "inverse", "axes": "ax", "id": "iv"});
    for (k, v) in args.as_object().unwrap() {
        a[k] = v.clone();
    }
    let o = run(&mut s, "function_map", a);
    (o, s)
}

#[test]
fn inverse_of_cube_reflects_the_sample_point() {
    let (o, s) = inverse(json!({"f": "x^3", "a": 2, "domain": [-2.2, 2.2]}));
    let d = &o.data;
    assert_eq!((f(&d["point"]["a"]), f(&d["point"]["b"])), (2.0, 8.0));
    assert_eq!((f(&d["point"]["reflected"][0]), f(&d["point"]["reflected"][1])), (8.0, 2.0));
    assert_eq!(d["one_to_one"], true);
    let sm = d["inverse_samples"].as_array().unwrap();
    assert_eq!(sm.len(), 9);
    for p in sm {
        let (y, x) = (f(&p["y"]), f(&p["x"]));
        assert!((x.powi(3) - y).abs() < 1e-9, "f(f^-1({y})) = {}", x.powi(3));
    }
    for id in ["iv_f", "iv_mirror", "iv_p", "iv_q", "iv_link", "iv_inv"] {
        assert!(has(&s, id), "{id}");
    }
    // the reflected curve is the swapped polyline of y = x^3 (clipped to the axes)
    let obj = |id: &str| s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == id).unwrap().clone();
    let (fo, io) = (obj("iv_f"), obj("iv_inv"));
    let pts = |o: &Value| -> Vec<(f64, f64)> { o["points"].as_array().unwrap().iter().map(|p| (f(&p[0]), f(&p[1]))).collect() };
    let fp = pts(&fo);
    assert!(fp.iter().all(|(x, y)| (y - x.powi(3)).abs() < 1e-6 * y.abs().max(1.0)));
    let ip = pts(&io);
    assert!(ip.iter().all(|(x, y)| (x - y.powi(3)).abs() < 1e-6 * x.abs().max(1.0)), "inverse points are (f(t), t)");
}

#[test]
fn horizontal_line_test() {
    let (sq, _) = inverse(json!({"f": "x^2", "domain": [-2, 2]}));
    assert_eq!(sq.data["one_to_one"], false);
    assert!(sq.data["inverse_samples"].as_array().unwrap().is_empty());
    let (ex, _) = inverse(json!({"f": "exp(x)", "domain": [-2, 2]}));
    assert_eq!(ex.data["one_to_one"], true);
    assert_eq!(ex.data["increasing"], true);
    let (dec, _) = inverse(json!({"f": "-x/2", "domain": [-4, 4]}));
    assert_eq!(dec.data["increasing"], false);
    for p in dec.data["inverse_samples"].as_array().unwrap() {
        assert!((-f(&p["x"]) / 2.0 - f(&p["y"])).abs() < 1e-9);
    }
}

#[test]
fn inverse_own_axes_and_mapping() {
    let mut s = setup();
    let o = run(&mut s, "function_map", json!({"mode": "inverse", "f": "x^3", "id": "w", "view": [-10, 10], "a": 2, "mapping": true, "values": [1, 2]}));
    assert!(has(&s, "w_axes") && has(&s, "w_ma1") && has(&s, "w_mb2"), "own axes and mapping arrows");
    assert_eq!(f(&o.data["mapping"][1]["fx"]), 8.0);
    assert!(o.warnings.is_empty(), "{:?}", o.warnings);
    // a non-square axes frame warns
    let mut s = setup();
    run(&mut s, "layout_axes", json!({"id": "ax", "x_range": [-5, 5, 1], "y_range": [-5, 5, 1], "rect": [100, 100, 800, 400]}));
    let o = run(&mut s, "function_map", json!({"mode": "inverse", "f": "x", "axes": "ax"}));
    assert!(o.warnings.iter().any(|w| w.contains("equal-scaled")));
}

#[test]
fn rejects_bad_input() {
    let mut s = setup();
    assert!(call(&mut s, "function_map", json!({"f": "x"})).is_err(), "composition needs g and values");
    assert!(call(&mut s, "function_map", json!({"mode": "inverse", "f": "y+1"})).is_err());
    assert!(call(&mut s, "function_map", json!({"mode": "nope", "f": "x"})).is_err());
}

// ---------------------------------------------------------------- algebra_tiles

fn tiles(args: Value) -> (Outcome, Session) {
    let mut s = setup();
    let mut a = json!({"id": "t"});
    for (k, v) in args.as_object().unwrap() {
        a[k] = v.clone();
    }
    let o = run(&mut s, "algebra_tiles", a);
    (o, s)
}
fn count_prefix(s: &Session, pre: &str) -> usize {
    s.scene()["objects"].as_array().unwrap().iter().filter(|o| o["id"].as_str().is_some_and(|i| i.starts_with(pre) && !i.ends_with("_t"))).count()
}

#[test]
fn factor_x2_5x_6() {
    let (o, s) = tiles(json!({"b": 5, "c": 6}));
    let d = &o.data;
    assert_eq!(d["factors"], json!([2, 3]));
    assert_eq!(d["expanded"], "x^2+5x+6");
    assert_eq!(d["factored"], "(x+2)(x+3)");
    assert_eq!(d["tiles"], json!({"x2": 1, "x": 5, "units": 6}));
    assert_eq!(d["zero_pairs"], 0);
    assert!(has(&s, "t_s"));
    assert_eq!(count_prefix(&s, "t_x"), 5);
    assert_eq!(count_prefix(&s, "t_u"), 6);
    assert!(has(&s, "t_top") && has(&s, "t_left") && has(&s, "t_eq") && has(&s, "t"));
    // the tiles end in a rectangle: total tile area = (x + 2)(x + 3) with x = 2.6 u
    let u = f(&d["unit_px"]);
    let xl = 2.6 * u;
    let area: f64 = s.scene()["objects"].as_array().unwrap().iter().filter(|o| o["id"].as_str().is_some_and(|i| i == "t_s" || i.starts_with("t_x") || i.starts_with("t_u"))).map(size).sum();
    assert!((area - (xl + 2.0 * u) * (xl + 3.0 * u)).abs() < 1e-6, "{area}");
}

#[test]
fn factor_with_negatives_and_unfactorable() {
    let (o, _) = tiles(json!({"b": -1, "c": -6}));
    assert_eq!(o.data["factors"], json!([-3, 2]), "sorted ascending");
    assert_eq!(o.data["factored"], "(x-3)(x+2)");
    assert_eq!(o.data["expanded"], "x^2-x-6");
    assert_eq!(o.data["tiles"], json!({"x2": 1, "x": -1, "units": -6}));
    assert_eq!(o.data["zero_pairs"], 2);
    assert_eq!(o.data["pile"]["unit_negative"], 6);
    let (o, s) = tiles(json!({"b": 0, "c": 1}));
    assert!(o.data["factors"].is_null());
    assert_eq!(o.data["expanded"], "x^2+1");
    assert!(!has(&s, "t_top"));
    let (o, _) = tiles(json!({"b": -4, "c": 4}));
    assert_eq!(o.data["factors"], json!([-2, -2]));
    let (o, _) = tiles(json!({"b": 3, "c": 0}));
    assert_eq!(o.data["factors"], json!([0, 3]));
    assert_eq!(o.data["factored"], "x(x+3)");
}

#[test]
fn multiply_area_model() {
    let (o, s) = tiles(json!({"mode": "multiply", "p": 2, "q": 3}));
    let d = &o.data;
    assert_eq!(d["expanded"], "x^2+5x+6");
    let areas: Vec<f64> = d["cells"].as_array().unwrap().iter().map(|c| f(&c["area"])).collect();
    assert_eq!(areas, vec![1.0, 3.0, 2.0, 6.0], "x^2, qx, px, pq at x = 1");
    assert_eq!(f(&d["sum"]), 12.0);
    assert_eq!(f(&d["product"]), 12.0);
    for k in 1..=4 {
        assert!(has(&s, &format!("t_c{k}")) && has(&s, &format!("t_c{k}_t")));
    }
    let (o, _) = tiles(json!({"mode": "multiply", "p": -2, "q": 3, "x_value": 4}));
    assert_eq!(o.data["expanded"], "x^2+x-6");
    assert_eq!(f(&o.data["sum"]), (4.0 - 2.0) * (4.0 + 3.0));
}

#[test]
fn tiles_reject_bad_input() {
    let mut s = setup();
    assert!(call(&mut s, "algebra_tiles", json!({"b": 5})).is_err());
    assert!(call(&mut s, "algebra_tiles", json!({"mode": "multiply", "p": 20, "q": 1})).is_err());
    assert!(call(&mut s, "algebra_tiles", json!({"b": 1, "c": 1, "p": 2})).is_err());
}

