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

#[test]
fn orbit_makes_snapshots_that_follow_one_another() {
    let mut s = setup();
    let o = run(&mut s, "world3d", json!({"id": "w", "begin": 0, "orbit": {"azimuth_to": 100, "duration": 2, "fps": 5}, "axes": false, "points": [{"at": [1, 0, 0]}]}));
    assert_eq!(o.data["frames"], 11);
    let tl = s.scene()["timeline"].as_array().unwrap().clone();
    let at = |act: &str, id: &str| tl.iter().find(|a| a["action"] == act && a["target"] == id).map(|a| a["start"].as_f64().unwrap());
    assert!((at("fade_in", "w_f3").unwrap() - (0.8 + 2.0 / 5.0)).abs() < 1e-6);
    assert_eq!(at("fade_out", "w_f2"), at("fade_in", "w_f3"));
    assert!(at("fade_out", "w_f10").is_none(), "the last view stays");
    let too_long = call(&mut s, "world3d", json!({"id": "w2", "orbit": {"azimuth_to": 90, "duration": 30, "fps": 10}})).unwrap_err().to_string();
    assert!(too_long.contains("90"), "{too_long}");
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
