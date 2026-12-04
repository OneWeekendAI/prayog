//! chart: closed-form checks (hand-computed constants) for bar, histogram, pie, box and variable-driven animation.
use prayog_core::expr::Expr;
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
fn pts(s: &Session, id: &str, vars: &[(&str, f64)]) -> Vec<[f64; 2]> {
    obj(s, id)["points"].as_array().unwrap().iter().map(|p| [ev(&p[0], vars), ev(&p[1], vars)]).collect()
}
fn f(v: &Value) -> Vec<f64> {
    v.as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect()
}

#[test]
fn bar_pixel_height_is_proportional_to_value() {
    let mut s = all_on();
    let o = run(&mut s, "chart", json!({"kind": "bar", "labels": ["a", "b", "c"], "values": [2, 4, 6], "id": "ch"}));
    let h: Vec<f64> = (0..3).map(|i| pts(&s, &format!("ch_bar{i}"), &[])[2][1]).collect();
    assert!((h[1] / h[0] - 2.0).abs() < 1e-6 && (h[2] / h[0] - 3.0).abs() < 1e-6, "{h:?}");
    // nice axis for max 6 is [0, 6]; px per unit = plot height / 6
    assert_eq!(o.data["y_range"], json!([0.0, 6.0]));
    let k = o.data["px_per_unit"].as_f64().unwrap();
    assert!((h[0] - 2.0 * k).abs() < 1e-6);
}

#[test]
fn histogram_counts_fixed_dataset() {
    let mut s = all_on();
    let o = run(&mut s, "chart", json!({"kind": "histogram", "values": [0, 1, 1.9, 2, 3, 4, 5, 6], "edges": [0, 2, 4, 6], "id": "h"}));
    assert_eq!(f(&o.data["counts"]), vec![3.0, 2.0, 3.0]); // [0,2): 0,1,1.9  [2,4): 2,3  [4,6]: 4,5,6
    let o2 = run(&mut s, "chart", json!({"kind": "histogram", "values": [1, 2, 2, 3, 3, 3, 4, 4, 5], "bins": 4, "id": "h2"}));
    // edges 1,2,3,4,5 -> [1,2) 1 ; [2,3) 2,2 ; [3,4) 3,3,3 ; [4,5] 4,4,5
    assert_eq!(f(&o2.data["edges"]), vec![1.0, 2.0, 3.0, 4.0, 5.0]);
    assert_eq!(f(&o2.data["counts"]), vec![1.0, 2.0, 3.0, 3.0]);
}

#[test]
fn box_quartiles_and_outliers() {
    let mut s = all_on();
    let o = run(&mut s, "chart", json!({"kind": "box", "series": [{"name": "A", "values": [1, 2, 3, 4, 5, 6, 7, 8, 9]}, {"name": "B", "values": [1, 2, 3, 4, 5, 6, 7, 8, 30]}], "id": "b"}));
    let a = &o.data["series"][0];
    assert_eq!((a["q1"].as_f64(), a["median"].as_f64(), a["q3"].as_f64()), (Some(2.5), Some(5.0), Some(7.5)));
    assert!(a["outliers"].as_array().unwrap().is_empty());
    // B: Q1 2.5, Q3 (6,7,8,30 -> 7.5); IQR 5; upper fence 15 -> 30 is an outlier, whisker to 8
    let b = &o.data["series"][1];
    assert_eq!(b["q3"].as_f64(), Some(7.5));
    assert_eq!(b["upper_fence"].as_f64(), Some(15.0));
    assert_eq!(f(&b["outliers"]), vec![30.0]);
    assert_eq!(b["whisker_high"].as_f64(), Some(8.0));
    obj(&s, "b_box0");
    obj(&s, "b_out1_0");
}

#[test]
fn pie_angles_sum_to_360_and_match_proportions() {
    let mut s = all_on();
    let o = run(&mut s, "chart", json!({"kind": "pie", "labels": ["x", "y", "z"], "values": [1, 1, 2], "id": "p"}));
    assert_eq!(f(&o.data["percentages"]), vec![25.0, 25.0, 50.0]);
    let ang = f(&o.data["angles_deg"]);
    assert!((ang.iter().sum::<f64>() - 360.0).abs() < 1e-9);
    assert_eq!(ang, vec![90.0, 90.0, 180.0]);
    // geometry: wedge 2 spans from the bottom (-90 deg) sweeping clockwise to the top: first ring point after the centre
    // is at angle 90 - 180 = -90 deg (straight below the centre), the last at 90 - 360 = -270 = 90 deg (straight above)
    let w = pts(&s, "p_wedge2", &[]);
    let c = w[0];
    let (first, last) = (w[1], w[w.len() - 1]);
    assert!((first[0] - c[0]).abs() < 1e-3 && first[1] < c[1]);
    assert!((last[0] - c[0]).abs() < 1e-3 && last[1] > c[1]);
}

#[test]
fn variable_driven_values_animate() {
    let mut s = all_on();
    run(&mut s, "var_add", json!({"name": "a", "value": 2}));
    run(&mut s, "chart", json!({"kind": "bar", "labels": ["a", "b"], "values": ["a", 4], "y_range": [0, 8], "id": "ch"}));
    let h = |a: f64| pts(&s, "ch_bar0", &[("a", a)])[2][1];
    assert!((h(4.0) / h(2.0) - 2.0).abs() < 1e-9);
    run(&mut s, "chart", json!({"kind": "pie", "labels": ["p", "q"], "values": ["a", 2], "id": "pp"}));
    // a = 2 -> half; a = 6 -> 75 percent: sweep of wedge 0 is 270 degrees
    let w = pts(&s, "pp_wedge0", &[("a", 6.0)]);
    let (c, p1, p2) = (w[0], w[1], w[w.len() - 1]);
    let ang = |p: [f64; 2]| (p[1] - c[1]).atan2(p[0] - c[0]).to_degrees();
    let sweep = (ang(p1) - ang(p2)).rem_euclid(360.0);
    assert!((sweep - 270.0).abs() < 1e-6, "{sweep}");
}

#[test]
fn scatter_and_dot_points_have_ids() {
    let mut s = all_on();
    run(&mut s, "chart", json!({"kind": "scatter", "points": [[1, 2], [3, 4], [5, 3]], "style": "flat", "id": "sc"}));
    run(&mut s, "chart", json!({"kind": "dot", "points": [[1, 2], [2, 4]], "id": "dt"}));
    obj(&s, "sc_pt2");
    obj(&s, "dt_pt1");
    obj(&s, "dt_stem0");
    assert!(call(&mut s, "chart", json!({"kind": "bar", "labels": ["a"], "values": [1, 2]})).is_err());
}

fn seg_ends(s: &Session, id: &str) -> ([f64; 2], [f64; 2]) {
    let o = obj(s, id);
    let g = |k: &str| {
        let p = o.get(k).unwrap_or_else(|| panic!("{id} has no {k}: {o}"));
        [ev(&p[0], &[]), ev(&p[1], &[])]
    };
    (g("from"), g("to"))
}

#[test]
fn histogram_raw_data_with_edges_and_bins_count() {
    let mut s = all_on();
    // data 1..10, edges 1,4,7,10: [1,4) 1,2,3 ; [4,7) 4,5,6 ; [7,10] 7,8,9,10
    let d: Vec<u32> = (1..=10).collect();
    let o = run(&mut s, "chart", json!({"kind": "histogram", "data": d, "bins": [1, 4, 7, 10], "id": "h"}));
    assert_eq!(f(&o.data["counts"]), vec![3.0, 3.0, 4.0]);
    // bins as a count: 3 equal bins over [1, 10] have the same edges
    let o = run(&mut s, "chart", json!({"kind": "histogram", "data": d, "bins": 3, "id": "h3"}));
    assert_eq!(f(&o.data["edges"]), vec![1.0, 4.0, 7.0, 10.0]);
    assert_eq!(f(&o.data["counts"]), vec![3.0, 3.0, 4.0]);
    // the old plain-number input still works
    let o = run(&mut s, "chart", json!({"kind": "histogram", "values": d, "edges": [1, 4, 7, 10], "id": "h4"}));
    assert_eq!(f(&o.data["counts"]), vec![3.0, 3.0, 4.0]);
}

#[test]
fn box_raw_data_inclusive_quartiles() {
    let mut s = all_on();
    // Tukey hinges of 1..9: lower half 1..5 (median 3), median 5, upper half 5..9 (median 7)
    let o = run(&mut s, "chart", json!({"kind": "box", "data": [1, 2, 3, 4, 5, 6, 7, 8, 9], "quartile_method": "inclusive", "id": "b"}));
    let a = &o.data["series"][0];
    assert_eq!((a["q1"].as_f64(), a["median"].as_f64(), a["q3"].as_f64()), (Some(3.0), Some(5.0), Some(7.0)));
    // 30 is beyond Q3 + 1.5 IQR = 7 + 6 = 13
    let o = run(&mut s, "chart", json!({"kind": "box", "data": [1, 2, 3, 4, 5, 6, 7, 8, 9, 30], "quartile_method": "inclusive", "id": "b2"}));
    let a = &o.data["series"][0];
    assert_eq!(f(&a["outliers"]), vec![30.0]);
    // default stays median-of-halves
    let o = run(&mut s, "chart", json!({"kind": "box", "data": [1, 2, 3, 4, 5, 6, 7, 8, 9], "id": "b3"}));
    assert_eq!(o.data["series"][0]["q1"].as_f64(), Some(2.5));
}

#[test]
fn error_bar_endpoints_are_value_plus_minus_err() {
    let mut s = all_on();
    let o = run(&mut s, "chart", json!({"kind": "bar", "labels": ["a", "b"], "values": [4, 6], "err": [1, [2, 0.5]], "y_range": [0, 10], "id": "eb"}));
    let k = o.data["px_per_unit"].as_f64().unwrap();
    let (a, b) = seg_ends(&s, "eb_err0");
    assert!((a[1] - 3.0 * k).abs() < 1e-6 && (b[1] - 5.0 * k).abs() < 1e-6, "{a:?} {b:?}");
    let (a, b) = seg_ends(&s, "eb_err1");
    assert!((a[1] - 4.0 * k).abs() < 1e-6 && (b[1] - 6.5 * k).abs() < 1e-6, "{a:?} {b:?}");
    obj(&s, "eb_errlo0");
    obj(&s, "eb_errhi1");
    assert_eq!(f(&o.data["err"][1]), vec![4.0, 6.5]);
    // scatter: y range 0..10 fixed, so ky = ph / 10 and the segment spans 5 +/- 1.5
    let o = run(&mut s, "chart", json!({"kind": "scatter", "points": [[1, 5], [2, 7]], "err": [1.5, 1.0], "y_range": [0, 10], "id": "es"}));
    let _ = &o;
    let ky = {
        let (a, b) = seg_ends(&s, "es_err0");
        (b[1] - a[1]) / 3.0
    };
    let (a, _) = seg_ends(&s, "es_err0");
    assert!((a[1] - 3.5 * ky).abs() < 1e-6);
    let (a, b) = seg_ends(&s, "es_err1");
    assert!(((b[1] - a[1]) / 2.0 - ky).abs() < 1e-6 && (a[1] - 6.0 * ky).abs() < 1e-6);
    // wrong length is an error
    assert!(call(&mut s, "chart", json!({"kind": "dot", "points": [[1, 1]], "err": [1, 2]})).is_err());
}
