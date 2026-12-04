//! world3d / geom3d: projection maths, painter's depth order, shading and the tool through its interface.
use prayog_tools::geom3d::*;
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn cam(proj: Projection) -> Camera {
    Camera {
        target: Vec3::ZERO,
        distance: 10.0,
        azimuth_deg: 0.0,
        elevation_deg: 0.0,
        fov_deg: 90.0,
        projection: proj,
        viewport: Viewport { cx: 640.0, cy: 360.0, w: 1280.0, h: 720.0 },
    }
}
fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn orthographic_projection_known_pixel() {
    // camera on +x looking at the origin: world +y is screen right, +z is up; fov 90 at distance 10 gives 36 px/unit
    let c = cam(Projection::Orthographic);
    let p = c.project(Vec3::new(-5.0, 2.0, 1.0));
    assert!(close(p.x, 640.0 + 72.0) && close(p.y, 360.0 - 36.0), "{p:?}");
    assert!(close(p.depth, 15.0));
}

#[test]
fn perspective_projection_known_pixel() {
    let c = cam(Projection::Perspective);
    // the target plane keeps its scale (36 px/unit)
    let p = c.project(Vec3::new(0.0, 1.0, 0.0));
    assert!(close(p.x, 676.0) && close(p.y, 360.0), "{p:?}");
    // 5 units behind the target: depth 15, focal 360: 360 * 2 / 15 = 48 px to the right
    let q = c.project(Vec3::new(-5.0, 2.0, 0.0));
    assert!(close(q.x, 640.0 + 48.0) && close(q.y, 360.0) && close(q.depth, 15.0), "{q:?}");
}

#[test]
fn azimuth_turns_the_view() {
    let mut c = cam(Projection::Orthographic);
    c.azimuth_deg = 90.0; // eye on +y: world +x is now screen left
    let p = c.project(Vec3::new(1.0, 0.0, 0.0));
    assert!(close(p.x, 640.0 - 36.0), "{p:?}");
}

fn quad(x: f64, color: Rgb) -> Mesh {
    let f = Face::new(vec![Vec3::new(x, -1.0, -1.0), Vec3::new(x, 1.0, -1.0), Vec3::new(x, 1.0, 1.0), Vec3::new(x, -1.0, 1.0)]);
    let mut m = Mesh::new(vec![f], color);
    m.cull = Cull::None;
    m
}

#[test]
fn nearer_face_is_drawn_after_the_farther_one() {
    let mut sc = Scene3d::new(Vec3::new(0.0, 0.0, 1.0), true);
    // added near first, far second: the sort, not the insertion order, decides
    sc.add_mesh(quad(3.0, [255, 0, 0]));
    sc.add_mesh(quad(-3.0, [0, 0, 255]));
    let items = sc.render(&cam(Projection::Perspective));
    let fills: Vec<Rgb> = items.iter().filter_map(|i| if let Draw::Polygon { fill, .. } = &i.draw { Some(*fill) } else { None }).collect();
    assert_eq!(fills, vec![[0, 0, 255], [255, 0, 0]], "far (blue) first, near (red) last");
    assert!(items[0].depth > items[1].depth);
}

#[test]
fn back_faces_are_culled_and_lambert_follows_the_light() {
    let mut sc = Scene3d::new(Vec3::new(1.0, 0.0, 0.0), false);
    // normal +x (counter-clockwise seen from +x) faces the eye
    let mut m = quad(0.0, [200, 200, 200]);
    m.cull = Cull::Back;
    sc.add_mesh(m.clone());
    let lit = sc.render(&cam(Projection::Orthographic));
    assert_eq!(lit.len(), 1);
    let mut c2 = cam(Projection::Orthographic);
    c2.azimuth_deg = 180.0; // the eye is now behind the face
    assert!(sc.render(&c2).is_empty(), "back face culled");
    // light along the normal is brighter than light from the side
    let bright = if let Draw::Polygon { fill, .. } = &lit[0].draw { fill[0] } else { 0 };
    let mut side = Scene3d::new(Vec3::new(0.0, 1.0, 0.0), false);
    side.add_mesh(m);
    let dark = if let Draw::Polygon { fill, .. } = &side.render(&cam(Projection::Orthographic))[0].draw { fill[0] } else { 0 };
    assert!(bright > dark, "{bright} vs {dark}");
}

fn setup() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    run(&mut s, "scene_new", json!({}));
    s
}
fn run(s: &mut Session, tool: &str, args: Value) -> Outcome {
    call(s, tool, args).unwrap_or_else(|e| panic!("{tool} failed: {e}"))
}
fn objs(s: &Session) -> Vec<Value> {
    s.scene()["objects"].as_array().unwrap().clone()
}

#[test]
fn tool_writes_depth_ordered_objects() {
    let mut s = setup();
    let o = run(
        &mut s,
        "world3d",
        json!({"id": "w", "begin": 0, "camera": {"azimuth": 0, "elevation": 0, "projection": "orthographic", "fov": 90, "distance": 10, "target": [0, 0, 0]},
            "axes": false, "floor": false,
            "points": [{"at": [-2, 0, 0], "color": "#ff0000"}, {"at": [2, 0, 0], "color": "#00ff00"}]}),
    );
    assert_eq!(o.data["frames"], 1);
    let all = objs(&s);
    let pos = |col: &str| all.iter().position(|v| v["fill"] == col).unwrap_or_else(|| panic!("{col} missing"));
    assert!(pos("#ff0000") < pos("#00ff00"), "far red ball before near green ball");
    assert!(all.iter().any(|v| v["id"] == "w" && v["type"] == "group"));
}

#[test]
fn axes_planes_and_labels_exist() {
    let mut s = setup();
    run(&mut s, "world3d", json!({"id": "w", "begin": 0, "planes": [{"normal": [0, 0, 1], "label": "plane"}], "arrows": [{"from": [0, 0, 0], "to": [1, 1, 1], "label": "v"}], "points": [{"at": [1, 2, 3], "label": "P"}]}));
    let all = objs(&s);
    let texts: Vec<String> = all.iter().filter(|v| v["type"] == "text").map(|v| v["text"].as_str().unwrap().to_string()).collect();
    for want in ["x", "y", "z", "plane", "v", "P", "-3", "3"] {
        assert!(texts.iter().any(|t| t == want), "{want} in {texts:?}");
    }
}

#[test]
fn flat_has_no_backdrop_or_shadows_and_25d_does() {
    let mut a = setup();
    run(&mut a, "world3d", json!({"id": "w", "begin": 0, "points": [{"at": [0, 0, 1]}]}));
    assert_eq!(a.scene()["background"], "#070c1a");
    assert!(objs(&a).iter().any(|v| v["id"] == "w_bg"));
    assert!(objs(&a).iter().any(|v| v["style"]["shadow"].is_object()), "soft shadow");
    let mut f = setup();
    let bg = f.scene()["background"].clone();
    run(&mut f, "world3d", json!({"id": "w", "begin": 0, "style": "flat", "points": [{"at": [0, 0, 1]}]}));
    assert_eq!(f.scene()["background"], bg);
    assert!(!objs(&f).iter().any(|v| v["id"] == "w_bg" || v["style"]["shadow"].is_object()));
}

fn scene_of(s: &Session) -> prayog_core::Scene {
    serde_json::from_value(s.scene().clone()).unwrap()
}

/// Centres of the ball polygons (20 corners) drawn at time t.
fn ball_centres(s: &Session, t: f64) -> Vec<[f64; 2]> {
    prayog_core::frame(&scene_of(s), t)
        .iter()
        .filter_map(|i| match i {
            prayog_core::Item::Path { points, closed: true, fill: Some(_), opacity, .. } if points.len() == 20 && *opacity > 0.01 => {
                let n = points.len() as f64;
                Some([points.iter().map(|p| p[0] as f64).sum::<f64>() / n, points.iter().map(|p| p[1] as f64).sum::<f64>() / n])
            }
            _ => None,
        })
        .collect()
}

#[test]
fn orbit_is_a_continuous_function_of_time() {
    for proj in ["perspective", "orthographic"] {
        let mut s = setup();
        let o = run(
            &mut s,
            "world3d",
            json!({"id": "w", "begin": 0, "style": "flat", "axes": false, "floor": false, "orbit": {"azimuth_to": 110, "elevation_to": 40, "duration": 2, "delay": 0.5},
                "camera": {"azimuth": 20, "elevation": 10, "distance": 12, "fov": 35, "projection": proj, "target": [0, 0, 0]}, "points": [{"at": [1.5, -0.5, 1.0], "radius": 0.05}]}),
        );
        assert_eq!(o.data["continuous"], true);
        let cam0 = Camera { target: Vec3::ZERO, distance: 12.0, azimuth_deg: 20.0, elevation_deg: 10.0, fov_deg: 35.0, projection: if proj == "perspective" { Projection::Perspective } else { Projection::Orthographic }, viewport: Viewport { cx: 640.0, cy: 390.0, w: 1280.0, h: 660.0 } };
        let path = OrbitPath { cam0, az1: 110.0, el1: 40.0, tracker: String::new() };
        let p = Vec3::new(1.5, -0.5, 1.0);
        // the tween is eased in-out cubic: t = 0.5 + 2 * p. closed form at p = 0.5 (mid), 0.25, 0.75 and the held ends
        let ease = |q: f64| if q < 0.5 { 4.0 * q * q * q } else { 1.0 - (2.0 - 2.0 * q).powi(3) / 2.0 };
        let mid = path.at(0.5);
        assert!((mid.azimuth_deg - 65.0).abs() < 1e-9 && (mid.elevation_deg - 25.0).abs() < 1e-9, "closed-form midpoint of the sweep");
        let mut last: Option<[f64; 2]> = None;
        let mut moved = 0.0;
        for (t, q) in [(0.1, 0.0), (0.7, 0.1), (1.0, 0.25), (1.31, 0.405), (1.5, 0.5), (1.72, 0.61), (2.0, 0.75), (2.4, 0.95), (3.4, 1.0)] {
            let c = ball_centres(&s, t);
            assert_eq!(c.len(), 1, "exactly one slice shows at t={t}: {c:?}");
            let want = path.at(ease(q)).project(p);
            assert!((c[0][0] - want.x).abs() < 0.6 && (c[0][1] - want.y).abs() < 0.6, "{proj} t={t}: got {:?} want ({}, {})", c[0], want.x, want.y);
            if let Some(l) = last {
                moved += ((c[0][0] - l[0]).powi(2) + (c[0][1] - l[1]).powi(2)).sqrt();
            }
            last = Some(c[0]);
        }
        assert!(moved > 50.0, "the ball travels across the frame: {moved}");
        // two close times give close pictures (no jumps): sample finely through the whole sweep
        let mut prev = ball_centres(&s, 0.5)[0];
        for k in 1..=100 {
            let c = ball_centres(&s, 0.5 + 2.0 * k as f64 / 100.0)[0];
            assert!(((c[0] - prev[0]).powi(2) + (c[1] - prev[1]).powi(2)).sqrt() < 40.0, "jump at step {k}: {prev:?} -> {c:?}");
            prev = c;
        }
    }
}

#[test]
fn orbit_validates_and_keeps_one_tracker() {
    let mut s = setup();
    let e = call(&mut s, "world3d", json!({"id": "w2", "orbit": {"azimuth_to": 90, "duration": 60}})).unwrap_err().to_string();
    assert!(e.contains("duration"), "{e}");
    run(&mut s, "world3d", json!({"id": "w", "begin": 0, "orbit": {"azimuth_to": 100, "duration": 2}, "axes": false, "points": [{"at": [1, 0, 0]}]}));
    let tl = s.scene()["timeline"].as_array().unwrap().clone();
    let tw: Vec<&Value> = tl.iter().filter(|a| a["action"] == "tween").collect();
    assert_eq!(tw.len(), 1);
    assert_eq!((tw[0]["from"].as_f64(), tw[0]["to"].as_f64(), tw[0]["duration"].as_f64(), tw[0]["start"].as_f64()), (Some(0.0), Some(1.0), Some(2.0), Some(0.8)));
}

#[test]
fn bad_input_is_rejected() {
    let mut s = setup();
    for (args, needle) in [
        (json!({"x_range": [3, 1]}), "x_range"),
        (json!({"style": "glossy"}), "style"),
        (json!({"camera": {"projection": "fisheye"}}), "projection"),
        (json!({"planes": [{"normal": [0, 0, 0]}]}), "zero"),
        (json!({"lines": [{"from": [0, 0, 0]}]}), "lines[0]"),
    ] {
        let e = call(&mut s, "world3d", args).unwrap_err().to_string();
        assert!(e.contains(needle), "{e}");
    }
    run(&mut s, "world3d", json!({"id": "a", "begin": 0}));
    assert!(call(&mut s, "world3d", json!({"id": "a"})).is_err(), "id reuse");
}
