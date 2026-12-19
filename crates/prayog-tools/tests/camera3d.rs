//! Keyframed camera, time-driven 3D geometry and wall shadows: closed-form checks against the displayed frames.
use prayog_tools::geom3d::*;
use prayog_tools::tools::camrig::{CamKeyIn, CamState, CamTrack};
use prayog_tools::tools::curve3d::wall_point;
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
fn scene_of(s: &Session) -> prayog_core::Scene {
    serde_json::from_value(s.scene().clone()).unwrap()
}
fn base_cam(proj: Projection) -> Camera {
    Camera { target: Vec3::ZERO, distance: 10.0, azimuth_deg: 20.0, elevation_deg: 10.0, fov_deg: 35.0, projection: proj, viewport: Viewport { cx: 640.0, cy: 390.0, w: 1280.0, h: 660.0 } }
}
fn key(t: f64) -> CamKeyIn {
    CamKeyIn { t, ..Default::default() }
}
/// Centres of the 20-corner ball polygons shown at time t.
fn balls(s: &Session, t: f64) -> Vec<[f64; 2]> {
    prayog_core::frame(&scene_of(s), t)
        .iter()
        .filter_map(|i| match i {
            prayog_core::Item::Path { points, closed: true, fill: Some(_), opacity, .. } if points.len() == 20 && *opacity > 0.01 => {
                let n = 20.0;
                Some([points.iter().map(|p| p[0] as f64).sum::<f64>() / n, points.iter().map(|p| p[1] as f64).sum::<f64>() / n])
            }
            _ => None,
        })
        .collect()
}

#[test]
fn camera_at_a_key_time_is_the_key_exactly() {
    let start = CamState::of(&base_cam(Projection::Orthographic));
    let keys = vec![
        CamKeyIn { t: 1.0, azimuth: Some(50.0), elevation: Some(30.0), distance: Some(12.0), target: Some([1.0, 2.0, 0.5]), fov: Some(40.0), ..key(1.0) },
        CamKeyIn { t: 3.5, azimuth: Some(140.0), distance: Some(7.0), ..key(3.5) },
    ];
    let tr = CamTrack::build(start, &keys).unwrap();
    for k in &tr.keys {
        assert_eq!(tr.state_at(k.t), k.s);
    }
    // omitted fields inherit from the previous key
    assert_eq!(tr.keys[1].s.el, 30.0);
    assert_eq!(tr.keys[1].s.fov, 40.0);
    // held before the first and after the last key
    assert_eq!(tr.state_at(0.0), tr.keys[0].s);
    assert_eq!(tr.state_at(99.0), tr.keys[1].s);
}

#[test]
fn mid_segment_matches_the_easing_formula() {
    let start = CamState { az: 0.0, el: 0.0, dist: 10.0, target: Vec3::ZERO, fov: 35.0 };
    for (name, f) in [("linear", 0.25), ("smooth", 4.0 * 0.25f64.powi(3)), ("in", 0.25f64.powi(3)), ("out", 1.0 - 0.75f64.powi(3))] {
        let keys = [CamKeyIn { azimuth: Some(0.0), ..key(0.0) }, CamKeyIn { azimuth: Some(80.0), distance: Some(20.0), ease: Some(name.into()), ..key(4.0) }];
        let tr = CamTrack::build(start, &keys).unwrap();
        let s = tr.state_at(1.0);
        assert!((s.az - 80.0 * f).abs() < 1e-12, "{name}: az {} want {}", s.az, 80.0 * f);
        assert!((s.dist - (10.0 + 10.0 * f)).abs() < 1e-12, "{name}: dist");
    }
}

#[test]
fn angles_turn_the_short_way() {
    let start = CamState { az: 350.0, el: 20.0, dist: 10.0, target: Vec3::ZERO, fov: 35.0 };
    let tr = CamTrack::build(start, &[CamKeyIn { azimuth: Some(350.0), ..key(0.0) }, CamKeyIn { azimuth: Some(10.0), ease: Some("linear".into()), ..key(2.0) }]).unwrap();
    assert!((tr.state_at(1.0).az - 360.0).abs() < 1e-12, "midpoint is 360 = 0 degrees");
    for i in 0..=100 {
        let a = tr.state_at(2.0 * i as f64 / 100.0).az;
        assert!((350.0..=370.0).contains(&a), "{a}");
    }
    assert!((tr.keys[1].s.az - 370.0).abs() < 1e-12);
    // and the other way: 10 -> 350 goes down through 0
    let s2 = CamState { az: 10.0, ..start };
    let tr = CamTrack::build(s2, &[CamKeyIn { azimuth: Some(350.0), ..key(1.0) }]).unwrap();
    assert!((tr.keys[0].s.az + 10.0).abs() < 1e-12);
}

#[test]
fn keys_validate() {
    let start = CamState::of(&base_cam(Projection::Perspective));
    assert!(CamTrack::build(start, &[key(2.0), key(2.0)]).is_err(), "times must increase");
    assert!(CamTrack::build(start, &[CamKeyIn { elevation: Some(95.0), ..key(1.0) }]).is_err());
    assert!(CamTrack::build(start, &[CamKeyIn { ease: Some("bounce".into()), ..key(1.0) }]).is_err());
}

#[test]
fn displayed_camera_follows_the_keys() {
    for proj in ["perspective", "orthographic"] {
        let mut s = setup();
        let keys = json!([
            {"t": 1, "azimuth": 20, "elevation": 10, "distance": 12},
            {"t": 3, "azimuth": 100, "elevation": 40, "distance": 8, "target": [0.5, 0, 0.3], "ease": "out"},
            {"t": 5, "azimuth": 400, "fov": 50, "ease": "linear"}
        ]);
        run(&mut s, "world3d", json!({"id": "w", "begin": 0, "style": "flat", "axes": false, "floor": false, "points": [{"at": [1.5, -0.5, 1.0], "radius": 0.05}],
            "camera": {"azimuth": 20, "elevation": 10, "distance": 12, "fov": 35, "projection": proj, "target": [0, 0, 0], "keys": keys}}));
        let p = if proj == "perspective" { Projection::Perspective } else { Projection::Orthographic };
        let base = Camera { distance: 12.0, projection: p, ..base_cam(p) };
        let ks: Vec<CamKeyIn> = serde_json::from_value(keys).unwrap();
        let tr = CamTrack::build(CamState::of(&base), &ks).unwrap();
        let pt = Vec3::new(1.5, -0.5, 1.0);
        let mut moved = 0.0;
        let mut last: Option<[f64; 2]> = None;
        for t in [0.0, 1.0, 1.5, 2.0, 3.0, 3.7, 4.0, 5.0, 6.0] {
            let c = balls(&s, t);
            assert!(!c.is_empty(), "{proj} t={t}: a slice shows");
            let want = tr.state_at(t).apply(&base).project(pt);
            assert!((c[0][0] - want.x).abs() < 0.02 && (c[0][1] - want.y).abs() < 0.02, "{proj} t={t}: got {:?} want ({}, {})", c[0], want.x, want.y);
            if let Some(l) = last {
                moved += ((c[0][0] - l[0]).powi(2) + (c[0][1] - l[1]).powi(2)).sqrt();
            }
            last = Some(c[0]);
        }
        assert!(moved > 30.0, "the picture moves: {moved}");
    }
}

#[test]
fn camera_drive_follows_a_scene_variable() {
    let mut s = setup();
    run(&mut s, "var_add", json!({"name": "spin", "value": 0}));
    run(&mut s, "world3d", json!({"id": "w", "begin": 0, "style": "flat", "axes": false, "floor": false, "points": [{"at": [1.5, -0.5, 1.0], "radius": 0.05}],
        "camera": {"azimuth": 20, "elevation": 10, "distance": 12, "projection": "orthographic", "target": [0, 0, 0], "drive": {"azimuth": "20 + 90*spin"}}}));
    run(&mut s, "anim_tween_var", json!({"var": "spin", "from": 0, "to": 1, "start": 1, "duration": 2, "ease": "linear"}));
    let base = Camera { distance: 12.0, ..base_cam(Projection::Orthographic) };
    for (t, az) in [(0.5, 20.0), (2.0, 65.0), (3.5, 110.0)] {
        let c = balls(&s, t);
        let want = Camera { azimuth_deg: az, ..base }.project(Vec3::new(1.5, -0.5, 1.0));
        assert!((c[0][0] - want.x).abs() < 0.02 && (c[0][1] - want.y).abs() < 0.02, "t={t}: {:?} vs ({}, {})", c[0], want.x, want.y);
    }
}

/// All 4-corner polygon vertices shown at time t.
fn quad_vertices(s: &Session, t: f64) -> Vec<[f64; 2]> {
    prayog_core::frame(&scene_of(s), t)
        .iter()
        .flat_map(|i| match i {
            prayog_core::Item::Path { points, closed: true, fill: Some(_), opacity, .. } if points.len() == 4 && *opacity > 0.01 => points.iter().map(|p| [p[0] as f64, p[1] as f64]).collect::<Vec<_>>(),
            _ => vec![],
        })
        .collect()
}

#[test]
fn surface_z_is_the_formula_at_x_y_t() {
    let mut s = setup();
    run(&mut s, "surface3d", json!({"id": "f", "begin": 0, "style": "flat", "axes": false, "floor": false, "labels": false, "colorbar": false, "resolution": 4,
        "expr": "0.5*sin(2*x + 3*t) + y/4", "x_range": [-2, 2], "y_range": [-2, 2],
        "camera": {"azimuth": 30, "elevation": 35, "distance": 14, "fov": 35, "projection": "perspective", "target": [0, 0, 0]}}));
    let cam = Camera { target: Vec3::ZERO, distance: 14.0, azimuth_deg: 30.0, elevation_deg: 35.0, fov_deg: 35.0, projection: Projection::Perspective, viewport: Viewport { cx: 640.0, cy: 390.0, w: 1280.0, h: 660.0 } };
    for t in [0.0, 0.37, 1.0, 2.5] {
        let shown = quad_vertices(&s, t);
        assert!(shown.len() >= 16, "faces shown at t={t}: {}", shown.len());
        for j in 0..=4 {
            for i in 0..=4 {
                let (x, y) = (-2.0 + i as f64, -2.0 + j as f64);
                let z = 0.5 * (2.0 * x + 3.0 * t).sin() + y / 4.0;
                let w = cam.project(Vec3::new(x, y, z));
                assert!(shown.iter().any(|v| (v[0] - w.x).abs() < 0.03 && (v[1] - w.y).abs() < 0.03), "t={t} vertex ({x},{y}): z={z} projects to ({}, {}) not drawn", w.x, w.y);
            }
        }
    }
    // and the surface really changes with time
    assert_ne!(format!("{:?}", quad_vertices(&s, 0.0)), format!("{:?}", quad_vertices(&s, 0.5)));
}

fn paths_with(s: &Session, t: f64, id_part: &str) -> Vec<Vec<[f64; 2]>> {
    prayog_core::frame(&scene_of(s), t)
        .iter()
        .filter_map(|i| match i {
            prayog_core::Item::Path { id, points, .. } if id.contains(id_part) => Some(points.iter().map(|p| [p[0] as f64, p[1] as f64]).collect()),
            _ => None,
        })
        .collect()
}

#[test]
fn curve3d_point_at_s_and_t_is_exact() {
    let mut s = setup();
    run(&mut s, "curve3d", json!({"id": "c", "begin": 0, "style": "flat", "axes": false, "floor": false, "x": "cos(s)*(1 + t/4)", "y": "sin(s) + 0.1*t", "z": "s/3 - t/10", "s_range": [0, 6],
        "camera": {"azimuth": 40, "elevation": 25, "distance": 15, "fov": 35, "projection": "perspective", "target": [0, 0, 1]}}));
    let cam = Camera { target: Vec3::new(0.0, 0.0, 1.0), distance: 15.0, azimuth_deg: 40.0, elevation_deg: 25.0, fov_deg: 35.0, projection: Projection::Perspective, viewport: Viewport { cx: 640.0, cy: 390.0, w: 1280.0, h: 660.0 } };
    for t in [0.0, 1.3, 4.0] {
        let p = paths_with(&s, t, "curve");
        assert_eq!(p.len(), 1, "one curve path at t={t}");
        let pts = &p[0];
        let n = pts.len() - 1;
        for k in [0, n / 7, n / 2, n - 3, n] {
            let sv = 6.0 * k as f64 / n as f64;
            let w = cam.project(Vec3::new(sv.cos() * (1.0 + t / 4.0), sv.sin() + 0.1 * t, sv / 3.0 - t / 10.0));
            assert!((pts[k][0] - w.x).abs() < 0.03 && (pts[k][1] - w.y).abs() < 0.03, "t={t} s={sv}: {:?} vs ({}, {})", pts[k], w.x, w.y);
        }
    }
}

#[test]
fn helix_shadows_are_cos_and_sin() {
    // pure projection
    for th in [0.0, 0.7, 2.0, 4.1, 5.9] {
        let p = Vec3::new(f64::cos(th), f64::sin(th), th);
        let y_wall = wall_point(p, 1, 3.0);
        let x_wall = wall_point(p, 0, -3.0);
        assert_eq!((y_wall.x, y_wall.y, y_wall.z), (f64::cos(th), 3.0, th));
        assert_eq!((x_wall.x, x_wall.y, x_wall.z), (-3.0, f64::sin(th), th));
    }
    // displayed: from -y (azimuth 270) the screen x of the y-wall shadow is cos(theta); from +x (azimuth 0) the x-wall shadow's is sin
    for (az, axis, at, want_x) in [(270.0, "y", 3.0, (|th: f64| th.cos()) as fn(f64) -> f64), (0.0, "x", -3.0, (|th: f64| th.sin()) as fn(f64) -> f64)] {
        let mut s = setup();
        let o = run(&mut s, "curve3d", json!({"id": "h", "begin": 0, "style": "flat", "axes": false, "floor": false, "x": "cos(s)", "y": "sin(s)", "z": "s/2", "s_range": [0, 12],
            "shadows": [{"axis": axis, "at": at, "wall": false}],
            "camera": {"azimuth": az, "elevation": 0, "distance": 20, "fov": 30, "projection": "orthographic", "target": [0, 0, 3]}}));
        assert_eq!(o.data["shadows"][0]["axis"], axis);
        let scale = Camera { target: Vec3::ZERO, distance: 20.0, azimuth_deg: az, elevation_deg: 0.0, fov_deg: 30.0, projection: Projection::Orthographic, viewport: Viewport { cx: 640.0, cy: 390.0, w: 1280.0, h: 660.0 } }.scale();
        let p = paths_with(&s, 1.0, "shadow0");
        assert_eq!(p.len(), 1);
        let n = p[0].len() - 1;
        for k in [0, n / 5, n / 2, n * 4 / 5, n] {
            let th = 12.0 * k as f64 / n as f64;
            let sx = (p[0][k][0] - 640.0) / scale;
            assert!((sx - want_x(th)).abs() < 1e-3, "{axis}-wall: theta={th} screen x {sx} want {}", want_x(th));
            let sz = (390.0 - p[0][k][1]) / scale; // height above the target (z = 3)
            assert!((sz - (th / 2.0 - 3.0)).abs() < 1e-3, "height {sz}");
        }
    }
}

#[test]
fn same_scene_same_t_same_display_list() {
    let mut s = setup();
    run(&mut s, "var_add", json!({"name": "k", "value": 1}));
    run(&mut s, "surface3d", json!({"id": "f", "begin": 0, "resolution": 8, "expr": "sin(k*x + 2*t)*cos(y)", "camera": {"keys": [{"t": 0, "azimuth": 20}, {"t": 4, "azimuth": 120, "elevation": 40}]}}));
    run(&mut s, "curve3d", json!({"id": "c", "begin": 0, "x": "cos(s)", "y": "sin(s)", "z": "s/4", "s_range": [0, 6], "draw_on": {"duration": 2},
        "shadows": [{"axis": "y"}], "points": [{"at": ["cos(t)", "sin(t)", "t/4"], "label": "P"}], "orbit": {"azimuth_to": 90, "duration": 3}}));
    for t in [0.0, 0.9, 2.2, 5.0] {
        let a = serde_json::to_string(&prayog_core::frame(&scene_of(&s), t)).unwrap();
        let b = serde_json::to_string(&prayog_core::frame(&scene_of(&s), t)).unwrap();
        assert_eq!(a, b);
        assert!(a.len() > 1000);
    }
}

#[test]
fn unknown_variable_and_conflicts_are_rejected() {
    let mut s = setup();
    let e = call(&mut s, "surface3d", json!({"expr": "sin(x)*zz"})).unwrap_err().to_string();
    assert!(e.contains("zz"), "{e}");
    let e = call(&mut s, "world3d", json!({"camera": {"keys": [{"t": 1}]}, "orbit": {"azimuth_to": 90, "duration": 2}})).unwrap_err().to_string();
    assert!(e.contains("either"), "{e}");
    let e = call(&mut s, "vector3d", json!({"mode": "cross", "a": [3, 0, 0], "b": [1, 2, 0], "camera": {"keys": [{"t": 1}]}})).unwrap_err().to_string();
    assert!(e.contains("static camera"), "{e}");
}
