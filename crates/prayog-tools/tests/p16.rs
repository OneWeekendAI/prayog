//! Field graphs: slope field (1), solution curve (2), contour (3), implicit curve (4), gradient arrows (5), errors (6).
use prayog_core::{frame, Item, Scene};
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

const RECT: [f64; 4] = [100.0, 80.0, 900.0, 500.0];

fn all_on() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    s
}
fn run(s: &mut Session, tool: &str, args: Value) -> Outcome {
    call(s, tool, args).unwrap_or_else(|e| panic!("{tool} failed: {e}"))
}
fn fail(s: &mut Session, tool: &str, args: Value) -> String {
    match call(s, tool, args) {
        Ok(o) => panic!("{tool} should have failed, got: {}", o.summary),
        Err(e) => e.to_string(),
    }
}
fn setup(xr: [f64; 3], yr: [f64; 3]) -> Session {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"duration": 6}));
    run(&mut s, "layout_axes", json!({"id": "ax", "x_range": xr, "y_range": yr, "rect": RECT}));
    s
}
fn scene(s: &Session) -> Scene {
    serde_json::from_value(s.scene().clone()).unwrap()
}
/// Paths of object `id` at the end of the scene, mapped back to math coordinates.
fn paths(s: &Session, id: &str, xr: [f64; 3], yr: [f64; 3]) -> Vec<Vec<[f64; 2]>> {
    let back = |p: [f32; 2]| {
        [xr[0] + (p[0] as f64 - RECT[0]) / RECT[2] * (xr[1] - xr[0]), yr[0] + (RECT[1] + RECT[3] - p[1] as f64) / RECT[3] * (yr[1] - yr[0])]
    };
    frame(&scene(s), 5.9)
        .into_iter()
        .filter_map(|i| match i {
            Item::Path { id: pid, points, width, opacity, fill: None, .. } if pid == id && width > 0.0 && opacity > 0.0 => Some(points.into_iter().map(back).collect()),
            _ => None,
        })
        .collect()
}
fn objects_of_type(s: &Session, ty: &str) -> usize {
    s.scene()["objects"].as_array().unwrap().iter().filter(|o| o["type"] == ty).count()
}

#[test]
fn slope_field_segments_match_dy() {
    let (xr, yr) = ([-3.0, 3.0, 1.0], [-3.0, 3.0, 1.0]);
    let mut s = setup(xr, yr);
    run(&mut s, "var_add", json!({"name": "k", "value": 0.5}));
    run(&mut s, "graph_slope_field", json!({"id": "sf", "axes": "ax", "dy": "k*y", "reveal": true}));
    assert_eq!(objects_of_type(&s, "field"), 1, "one object, not dozens");
    let segs = paths(&s, "sf", xr, yr);
    assert!(segs.len() > 60, "{} segments", segs.len());
    let mut checked = 0;
    for p in &segs {
        assert_eq!(p.len(), 2);
        let (dx, dy) = (p[1][0] - p[0][0], p[1][1] - p[0][1]);
        let ymid = (p[0][1] + p[1][1]) / 2.0;
        assert!(dx > 0.0, "segments run left to right");
        assert!((dy / dx - 0.5 * ymid).abs() < 2e-3 * (1.0 + (0.5 * ymid).abs()), "slope {} vs {} at y = {ymid}", dy / dx, 0.5 * ymid);
        if ymid.abs() > 0.5 {
            checked += 1;
        }
    }
    assert!(checked > 20);
}

#[test]
fn solution_curve_matches_exponential() {
    let (xr, yr) = ([-2.0, 2.0, 1.0], [-1.0, 8.0, 1.0]);
    let mut s = setup(xr, yr);
    run(&mut s, "var_add", json!({"name": "k", "value": 1}));
    run(&mut s, "graph_slope_field", json!({"id": "sf", "axes": "ax", "dy": "k*y", "solution": {"x0": 0, "y0": 1}, "reveal": true}));
    let curve = paths(&s, "sf", xr, yr).into_iter().filter(|p| p.len() > 50).max_by_key(|p| p.len()).expect("solution curve");
    assert!(curve.iter().any(|p| p[0] > 1.9) && curve.iter().any(|p| p[0] < -1.9), "curve spans the axes");
    for p in &curve {
        let want = p[0].exp();
        assert!((p[1] - want).abs() <= 0.01 * want, "y({}) = {} vs e^x = {want}", p[0], p[1]);
    }
}

#[test]
fn contour_of_circle_level_one() {
    let (xr, yr) = ([-2.0, 2.0, 1.0], [-2.0, 2.0, 1.0]);
    let mut s = setup(xr, yr);
    run(&mut s, "graph_contour", json!({"id": "ct", "axes": "ax", "f": "x^2+y^2", "levels": [1], "reveal": true}));
    let ps = paths(&s, "ct", xr, yr);
    assert!(!ps.is_empty());
    let pts: Vec<_> = ps.iter().flatten().collect();
    assert!(pts.len() > 100);
    for p in &pts {
        let r = (p[0] * p[0] + p[1] * p[1]).sqrt();
        assert!((r - 1.0).abs() < 0.01, "r = {r}");
    }
    // the whole circle is there
    for (qx, qy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
        assert!(pts.iter().any(|p| (p[0] - qx).abs() < 0.05 && (p[1] - qy).abs() < 0.05), "missing ({qx}, {qy})");
    }
}

#[test]
fn contour_count_and_labels() {
    let (xr, yr) = ([-2.0, 2.0, 1.0], [-2.0, 2.0, 1.0]);
    let mut s = setup(xr, yr);
    let o = run(&mut s, "graph_contour", json!({"id": "ct", "axes": "ax", "f": "x^2+y^2", "count": 3, "labels": true}));
    assert!(o.created.len() >= 2, "labels were created: {:?}", o.created);
    assert_eq!(objects_of_type(&s, "field"), 1);
    assert!(s.scene()["objects"].as_array().unwrap().iter().any(|o| o["id"] == "ct_l0" && o["type"] == "text"));
}

#[test]
fn implicit_ellipse() {
    let (xr, yr) = ([-3.0, 3.0, 1.0], [-2.0, 2.0, 1.0]);
    let mut s = setup(xr, yr);
    run(&mut s, "graph_implicit", json!({"id": "el", "axes": "ax", "eq": "x^2/4 + y^2 = 1", "reveal": true}));
    let pts: Vec<[f64; 2]> = paths(&s, "el", xr, yr).into_iter().flatten().collect();
    assert!(pts.len() > 100);
    for p in &pts {
        let g = (p[0] * p[0] / 4.0 + p[1] * p[1]).sqrt();
        assert!((g - 1.0).abs() < 0.01, "g = {g} at {p:?}");
    }
    assert!(pts.iter().any(|p| (p[0] - 2.0).abs() < 0.05) && pts.iter().any(|p| (p[1] - 1.0).abs() < 0.02));
}

#[test]
fn gradient_arrow_is_perpendicular_to_the_contour() {
    // a non-square axes scale: the arrow must still be perpendicular in math coordinates
    let (xr, yr) = ([-3.0, 3.0, 1.0], [-2.0, 2.0, 1.0]);
    let mut s = setup(xr, yr);
    let at = [[1.0, 0.0], [0.6, 0.8]];
    run(&mut s, "graph_contour", json!({"id": "ct", "axes": "ax", "f": "x^2+y^2", "levels": [1], "gradient_arrows": {"at": at}, "reveal": true}));
    let ps = paths(&s, "ct", xr, yr);
    for a in at {
        let shaft = ps.iter().find(|p| p.len() == 2 && (p[0][0] - a[0]).abs() < 0.01 && (p[0][1] - a[1]).abs() < 0.01).unwrap_or_else(|| panic!("no arrow at {a:?}"));
        let (ax, ay) = (shaft[1][0] - shaft[0][0], shaft[1][1] - shaft[0][1]);
        // tangent of the circle through `a`
        let (tx, ty) = (-a[1], a[0]);
        let dot = (ax * tx + ay * ty) / ((ax * ax + ay * ay).sqrt() * (tx * tx + ty * ty).sqrt());
        assert!(dot.abs() < 1e-3, "dot = {dot} at {a:?}");
        // it points outward (up the gradient)
        assert!(ax * a[0] + ay * a[1] > 0.0);
    }
}

#[test]
fn errors_are_clear() {
    let mut s = setup([-2.0, 2.0, 1.0], [-2.0, 2.0, 1.0]);
    assert!(fail(&mut s, "graph_implicit", json!({"axes": "ax", "eq": "x^2 + y^2"})).contains("lhs = rhs"));
    assert!(fail(&mut s, "graph_slope_field", json!({"axes": "nope", "dy": "x"})).contains("no axes"));
    assert!(fail(&mut s, "graph_slope_field", json!({"axes": "ax", "dy": "x + zz"})).contains("zz"));
    assert!(fail(&mut s, "graph_contour", json!({"axes": "ax", "f": "x*y", "levels": [1], "count": 3})).contains("not both"));
    assert!(fail(&mut s, "graph_contour", json!({"axes": "ax", "f": "x*y", "density": 5})).contains("density"));
}

#[test]
fn scene_serialises_and_validates() {
    let (xr, yr) = ([-2.0, 2.0, 1.0], [-2.0, 2.0, 1.0]);
    let mut s = setup(xr, yr);
    run(&mut s, "graph_slope_field", json!({"id": "sf", "axes": "ax", "dy": "x - y", "solution": {"x0": 0, "y0": 1}}));
    run(&mut s, "graph_contour", json!({"id": "ct", "axes": "ax", "f": "x*y", "levels": [-1, 1]}));
    let sc = scene(&s);
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
    let back: Scene = serde_json::from_value(serde_json::to_value(&sc).unwrap()).unwrap();
    assert_eq!(back, sc);
}
