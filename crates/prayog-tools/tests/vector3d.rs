//! vector3d: closed-form vector maths (cross, dot, angle, areas, triple product, line-plane, plane-plane, line-line),
//! the tool's results, depth order and bad input.
use prayog_tools::geom3d::*;
use prayog_tools::vec3ops::*;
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
fn fail(s: &mut Session, args: Value) -> String {
    call(s, "vector3d", args).err().unwrap_or_else(|| panic!("vector3d should have failed")).0
}
fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}
fn near(a: Vec3, b: Vec3) -> bool {
    (a - b).len() < 1e-9
}

// ------------------------------------------------------------ cross product

#[test]
fn cross_magnitude_is_the_parallelogram_area() {
    let c = cross_info(v(3.0, 0.0, 0.0), v(1.0, 2.0, 0.0));
    assert_eq!(c.cross, v(0.0, 0.0, 6.0));
    assert_eq!(c.magnitude, 6.0);
    assert_eq!(c.triangle_area, 3.0);
    let c = cross_info(v(1.0, 2.0, 3.0), v(4.0, 5.0, 6.0));
    assert_eq!(c.cross, v(-3.0, 6.0, -3.0));
    assert!((c.magnitude - 54f64.sqrt()).abs() < 1e-12);
    assert_eq!(sqrt_text(54.0).as_deref(), Some("3√6"));
    assert_eq!(sqrt_text(36.0).as_deref(), Some("6"));
    assert_eq!(sqrt_text(5.0).as_deref(), Some("√5"));
    // Lagrange: |a x b|^2 = |a|^2 |b|^2 - (a . b)^2
    let (a, b) = (v(1.0, 2.0, 3.0), v(4.0, 5.0, 6.0));
    assert!((c.magnitude.powi(2) - (a.dot(a) * b.dot(b) - a.dot(b).powi(2))).abs() < 1e-9);
    assert_eq!(c.dot, 32.0);
}

#[test]
fn cross_is_perpendicular_and_anticommutative() {
    for (a, b) in [(v(1.0, 2.0, 3.0), v(4.0, 5.0, 6.0)), (v(-2.5, 0.3, 7.0), v(1.1, -4.0, 0.2)), (v(1.0, 0.0, 0.0), v(0.0, 1.0, 0.0))] {
        let c = a.cross(b);
        assert!(c.dot(a).abs() < 1e-9 && c.dot(b).abs() < 1e-9);
        assert!(near(b.cross(a), -c));
    }
    // right-handed: x cross y = z
    assert_eq!(v(1.0, 0.0, 0.0).cross(v(0.0, 1.0, 0.0)), Vec3::Z);
}

#[test]
fn angle_dot_and_parallel() {
    let c = cross_info(v(1.0, 0.0, 0.0), v(1.0, 1.0, 0.0));
    assert!((c.angle_deg.unwrap() - 45.0).abs() < 1e-9);
    assert!((cross_info(v(1.0, 0.0, 0.0), v(-1.0, 0.0, 0.0)).angle_deg.unwrap() - 180.0).abs() < 1e-9);
    let p = cross_info(v(1.0, 2.0, 3.0), v(2.0, 4.0, 6.0));
    assert!(p.parallel && p.magnitude == 0.0);
    let z = cross_info(Vec3::ZERO, v(1.0, 0.0, 0.0));
    assert!(z.parallel && z.angle_deg.is_none());
    // orthogonal vectors: a . b = 0, angle 90
    let o = cross_info(v(3.0, 4.0, 0.0), v(-4.0, 3.0, 0.0));
    assert_eq!(o.dot, 0.0);
    assert!((o.angle_deg.unwrap() - 90.0).abs() < 1e-9);
}

#[test]
fn triple_product_is_the_parallelepiped_volume() {
    assert_eq!(triple(v(2.0, 0.0, 0.0), v(0.0, 3.0, 0.0), v(0.0, 0.0, 4.0)), 24.0);
    assert_eq!(triple(v(0.0, 3.0, 0.0), v(2.0, 0.0, 0.0), v(0.0, 0.0, 4.0)), -24.0); // swapping two flips the sign
    assert_eq!(triple(v(1.0, 2.0, 3.0), v(4.0, 5.0, 6.0), v(7.0, 8.0, 10.0)), -3.0);
    // coplanar vectors: volume 0
    assert_eq!(triple(v(1.0, 2.0, 3.0), v(4.0, 5.0, 6.0), v(5.0, 7.0, 9.0)), 0.0);
}

// ------------------------------------------------------------ planes and lines

#[test]
fn line_meets_plane() {
    let pl = Plane::from_coeffs(1.0, 1.0, 1.0, 6.0).unwrap();
    match line_plane(Vec3::ZERO, v(1.0, 1.0, 1.0), &pl) {
        LinePlane::Point { t, p } => assert!(near(p, v(2.0, 2.0, 2.0)) && (t - 2.0).abs() < 1e-12),
        o => panic!("{o:?}"),
    }
    let floor = Plane::from_point_normal(Vec3::ZERO, Vec3::Z).unwrap();
    match line_plane(v(1.0, 1.0, 1.0), v(0.0, 0.0, -1.0), &floor) {
        LinePlane::Point { p, .. } => assert!(near(p, v(1.0, 1.0, 0.0))),
        o => panic!("{o:?}"),
    }
    // the same plane from a point + normal and from two spanning directions
    let a = Plane::from_point_normal(v(2.0, 2.0, 2.0), v(1.0, 1.0, 1.0)).unwrap();
    let b = Plane::from_span(v(6.0, 0.0, 0.0), v(-1.0, 1.0, 0.0), v(-1.0, 0.0, 1.0)).unwrap();
    assert!((a.d - 6.0).abs() < 1e-12 && (b.d - 6.0).abs() < 1e-12 && near(a.n.cross(b.n), Vec3::ZERO));
}

#[test]
fn parallel_and_in_plane() {
    let pl = Plane::from_coeffs(1.0, 1.0, 1.0, 6.0).unwrap();
    // direction (1,-1,0) is perpendicular to n: the line never leaves its level
    assert_eq!(line_plane(Vec3::ZERO, v(1.0, -1.0, 0.0), &pl), LinePlane::Parallel);
    assert_eq!(line_plane(v(6.0, 0.0, 0.0), v(1.0, -1.0, 0.0), &pl), LinePlane::InPlane);
    assert_eq!(line_plane(v(1.0, 2.0, 3.0), v(1.0, 1.0, -2.0), &pl), LinePlane::InPlane);
    assert!(Plane::from_coeffs(0.0, 0.0, 0.0, 1.0).is_none());
    assert!(Plane::from_span(Vec3::ZERO, v(1.0, 2.0, 3.0), v(2.0, 4.0, 6.0)).is_none());
}

#[test]
fn distance_and_projection() {
    let pl = Plane::from_coeffs(1.0, 1.0, 1.0, 6.0).unwrap();
    assert!((pl.signed_distance(Vec3::ZERO) + 6.0 / 3f64.sqrt()).abs() < 1e-12);
    assert!(near(pl.project(Vec3::ZERO), v(2.0, 2.0, 2.0)));
    let z = Plane::from_coeffs(0.0, 0.0, 2.0, 4.0).unwrap(); // z = 2
    assert!((z.signed_distance(v(5.0, 5.0, 7.0)) - 5.0).abs() < 1e-12);
    assert!(near(z.foot_of_origin(), v(0.0, 0.0, 2.0)));
}

#[test]
fn plane_plane_line() {
    let a = Plane::from_coeffs(1.0, 0.0, 0.0, 1.0).unwrap();
    let b = Plane::from_coeffs(0.0, 1.0, 0.0, 2.0).unwrap();
    match plane_plane(&a, &b) {
        PlanePlane::Line { point, dir } => {
            assert!(near(point, v(1.0, 2.0, 0.0)));
            assert!(near(dir.norm(), Vec3::Z));
        }
        o => panic!("{o:?}"),
    }
    // a skew pair: the line lies in both planes
    let p1 = Plane::from_coeffs(1.0, 1.0, 1.0, 6.0).unwrap();
    let p2 = Plane::from_coeffs(1.0, -1.0, 2.0, 3.0).unwrap();
    if let PlanePlane::Line { point, dir } = plane_plane(&p1, &p2) {
        for t in [-2.0, 0.0, 3.5] {
            let q = point + dir * t;
            assert!(p1.signed_distance(q).abs() < 1e-9 && p2.signed_distance(q).abs() < 1e-9);
        }
    } else {
        panic!()
    }
    assert_eq!(plane_plane(&a, &Plane::from_coeffs(2.0, 0.0, 0.0, 6.0).unwrap()), PlanePlane::Parallel);
    assert_eq!(plane_plane(&a, &Plane::from_coeffs(2.0, 0.0, 0.0, 2.0).unwrap()), PlanePlane::Coincident);
}

#[test]
fn line_line_cases() {
    // x-axis against the line through (0,1,1) along y: skew, distance 1 (the z-offset)
    match line_line(Vec3::ZERO, v(1.0, 0.0, 0.0), v(0.0, 0.0, 1.0), v(0.0, 1.0, 0.0)) {
        LineLine::Skew { p, q, distance, .. } => assert!(near(p, Vec3::ZERO) && near(q, v(0.0, 0.0, 1.0)) && (distance - 1.0).abs() < 1e-12),
        o => panic!("{o:?}"),
    }
    match line_line(Vec3::ZERO, v(1.0, 1.0, 0.0), v(0.0, 2.0, 0.0), v(1.0, -1.0, 0.0)) {
        LineLine::Intersect { p, .. } => assert!(near(p, v(1.0, 1.0, 0.0))),
        o => panic!("{o:?}"),
    }
    match line_line(Vec3::ZERO, v(1.0, 0.0, 0.0), v(0.0, 3.0, 4.0), v(2.0, 0.0, 0.0)) {
        LineLine::Parallel { distance, .. } => assert!((distance - 5.0).abs() < 1e-12),
        o => panic!("{o:?}"),
    }
}

#[test]
fn texts() {
    assert_eq!(plane_text(&Plane::from_coeffs(1.0, 1.0, 1.0, 6.0).unwrap()), "x + y + z = 6");
    assert_eq!(plane_text(&Plane::from_coeffs(2.0, -1.0, 0.0, 3.0).unwrap()), "2x - y = 3");
    assert_eq!(vec_text(v(-3.0, 6.0, -0.0)), "(-3, 6, 0)");
}

// ------------------------------------------------------------ the tool

fn f(o: &Outcome, key: &str) -> f64 {
    o.data[key].as_f64().unwrap_or_else(|| panic!("no {key} in {}", o.data))
}

#[test]
fn tool_cross_results() {
    let mut s = setup();
    let o = run(&mut s, "vector3d", json!({"mode": "cross", "a": [3, 0, 0], "b": [1, 2, 0], "angle": true, "dot": true, "triangle": true}));
    assert_eq!(o.data["cross"], json!([0.0, 0.0, 6.0]));
    assert_eq!((f(&o, "magnitude"), f(&o, "area"), f(&o, "dot"), f(&o, "triangle_area")), (6.0, 6.0, 3.0, 3.0));
    assert!((f(&o, "angle_deg") - 63.43494882292201).abs() < 1e-9);
    assert_eq!(o.data["cas_check"], json!(true));
    assert_eq!((&o.data["perpendicular_to_a"], &o.data["perpendicular_to_b"]), (&json!(true), &json!(true)));
    s.typed().unwrap();
    let o = run(&mut s, "vector3d", json!({"id": "w2", "mode": "cross", "a": [1, 2, 3], "b": [4, 5, 6], "c": [7, 8, 10], "origin": [1, 1, 1]}));
    assert!((f(&o, "magnitude") - 54f64.sqrt()).abs() < 1e-12);
    assert_eq!(o.data["magnitude_text"], json!("3√6"));
    assert_eq!((f(&o, "triple"), f(&o, "volume")), (-3.0, 3.0));
    assert_eq!(o.data["cas_check_triple"], json!(true));
    s.typed().unwrap();
}

#[test]
fn tool_line_plane_results() {
    let mut s = setup();
    let o = run(&mut s, "vector3d", json!({"mode": "line_plane", "plane": {"coeffs": [1, 1, 1, 6]}, "line": {"point": [0, 0, 0], "direction": [1, 1, 1]}, "point": [0, 0, 0]}));
    assert_eq!(o.data["result"], json!("point"));
    assert_eq!(o.data["intersection"], json!([2.0, 2.0, 2.0]));
    assert_eq!(o.data["cas_check"], json!(true));
    assert!((f(&o, "distance") - 6.0 / 3f64.sqrt()).abs() < 1e-9);
    s.typed().unwrap();
    let o = run(&mut s, "vector3d", json!({"id": "p2", "mode": "line_plane", "plane": {"normal": [0, 0, 1]}, "line": {"point": [1, 1, 1], "direction": [0, 0, -1]}}));
    assert_eq!(o.data["intersection"], json!([1.0, 1.0, 0.0]));
    let o = run(&mut s, "vector3d", json!({"id": "p3", "mode": "line_plane", "plane": {"a": [1, 0, 0], "b": [0, 1, 0], "point": [0, 0, 1]}, "line": {"point": [0, 0, 0], "direction": [1, 0, 0]}}));
    assert_eq!(o.data["result"], json!("parallel"));
    let o = run(&mut s, "vector3d", json!({"id": "p4", "mode": "line_plane", "plane": {"normal": [0, 0, 1], "point": [0, 0, 1]}, "line": {"point": [3, 4, 1], "direction": [1, 2, 0]}}));
    assert_eq!(o.data["result"], json!("in_plane"));
    assert!(o.data["intersection"].is_null());
    s.typed().unwrap();
}

#[test]
fn tool_plane_plane_and_line_line() {
    let mut s = setup();
    let o = run(&mut s, "vector3d", json!({"mode": "plane_plane", "plane": {"coeffs": [1, 0, 0, 1]}, "plane2": {"coeffs": [0, 1, 0, 2]}}));
    assert_eq!((o.data["result"].as_str(), &o.data["point"]), (Some("line"), &json!([1.0, 2.0, 0.0])));
    let o = run(&mut s, "vector3d", json!({"id": "pp", "mode": "plane_plane", "plane": {"coeffs": [0, 0, 1, 0]}, "plane2": {"coeffs": [0, 0, 1, 3]}}));
    assert_eq!(o.data["result"], json!("parallel"));
    let o = run(&mut s, "vector3d", json!({"id": "ll", "mode": "line_line", "line": {"point": [0, 0, 0], "direction": [1, 0, 0]}, "line2": {"point": [0, 0, 1], "direction": [0, 1, 0]}}));
    assert_eq!((o.data["result"].as_str(), f(&o, "distance")), (Some("skew"), 1.0));
    assert_eq!(o.data["cas_check"], json!(true));
    s.typed().unwrap();
}

#[test]
fn tool_flat_style_and_orbit() {
    let mut s = setup();
    let o = run(&mut s, "vector3d", json!({"mode": "cross", "a": [1, 0, 0], "b": [0, 1, 0], "style": "flat"}));
    assert!(o.data["objects"].as_u64().unwrap() > 10);
    let o = run(&mut s, "vector3d", json!({"id": "orb", "mode": "cross", "a": [1, 0, 0], "b": [0, 1, 0], "orbit": {"azimuth_to": 120, "duration": 1, "fps": 4}}));
    assert_eq!(o.data["frames"], json!(5));
    s.typed().unwrap();
}

// ------------------------------------------------------------ depth order

#[test]
fn nearer_arrow_draws_after_the_parallelogram_behind_it() {
    // the sheet lies in z = 0 and the a x b arrow stands up from it: seen from above-front the arrow's upper half is nearer
    // than the sheet's far corner. Compare the render order: items are drawn first to last, far before near.
    let cam = Camera { target: v(1.0, 1.0, 1.0), distance: 14.0, azimuth_deg: 30.0, elevation_deg: 25.0, fov_deg: 35.0, projection: Projection::Perspective, viewport: Viewport { cx: 640.0, cy: 360.0, w: 1280.0, h: 660.0 } };
    let mut sc = Scene3d::new(cam.key_light(), false);
    // far sheet and a near arrow
    let mut far = Mesh::new(vec![Face::new(vec![v(-3.0, -3.0, 0.0), v(-1.0, -3.0, 0.0), v(-1.0, -1.0, 0.0), v(-3.0, -1.0, 0.0)])], [90, 160, 255]);
    far.cull = Cull::None;
    sc.add_mesh(far);
    let mut arrow = Polyline::new(vec![v(2.0, 2.0, 0.0), v(2.0, 2.0, 2.0)], [120, 220, 160], 4.0);
    arrow.arrow = true;
    sc.add_polyline(arrow);
    let items = sc.render(&cam);
    let pos = |pred: &dyn Fn(&Draw) -> bool| items.iter().position(|i| pred(&i.draw)).unwrap();
    let poly = pos(&|d| matches!(d, Draw::Polygon { .. }));
    let seg = pos(&|d| matches!(d, Draw::Segment { .. }));
    assert!(cam.project(v(2.0, 2.0, 1.0)).depth < cam.project(v(-2.0, -2.0, 0.0)).depth, "arrow should be nearer");
    assert!(poly < seg, "far sheet first, near arrow after");
}

// ------------------------------------------------------------ bad input

#[test]
fn bad_input() {
    let mut s = setup();
    assert!(fail(&mut s, json!({"mode": "dot"})).contains("unknown mode"));
    assert!(fail(&mut s, json!({"mode": "cross", "a": [1, 2, 3]})).contains("`b` is required"));
    assert!(fail(&mut s, json!({"mode": "cross", "a": [1, 2, 3], "b": [1, 1, 1e30]})).contains("finite"));
    assert!(fail(&mut s, json!({"mode": "line_plane", "plane": {"normal": [0, 0, 0]}, "line": {"point": [0, 0, 0], "direction": [1, 0, 0]}})).contains("not a plane"));
    assert!(fail(&mut s, json!({"mode": "line_plane", "plane": {"normal": [0, 0, 1], "coeffs": [0, 0, 1, 2]}, "line": {"point": [0, 0, 0], "direction": [1, 0, 0]}})).contains("exactly one"));
    assert!(fail(&mut s, json!({"mode": "line_plane", "plane": {"normal": [0, 0, 1]}, "line": {"point": [0, 0, 0], "direction": [0, 0, 0]}})).contains("zero vector"));
    assert!(fail(&mut s, json!({"mode": "line_line", "line": {"point": [0, 0, 0], "direction": [1, 0, 0]}})).contains("`line2` is required"));
    assert!(fail(&mut s, json!({"mode": "cross", "a": [1, 0, 0], "b": [0, 1, 0], "style": "neon"})).contains("unknown style"));
    assert!(fail(&mut s, json!({"mode": "cross", "a": [1, 0, 0], "b": [0, 1, 0], "extra": 1})).contains("extra"));
    assert!(fail(&mut s, json!({"mode": "cross", "a": [1, 0, 0], "b": [0, 1, 0], "rect": [0, 0, 10, 10]})).contains("rect"));
}
