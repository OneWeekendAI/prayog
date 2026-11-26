//! Physics phase 1: tool output is compared with closed forms (range, peak, periods, energy).
use lemma_core::{frame, Item, Scene};
use lemma_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn all_on() -> Session {
    let mut s = Session::default();
    s.enabled = lemma_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    run(&mut s, "scene_new", json!({}));
    s
}
fn run(s: &mut Session, tool: &str, args: Value) -> Outcome {
    call(s, tool, args).unwrap_or_else(|e| panic!("{tool} failed: {e}"))
}
fn fail(s: &mut Session, tool: &str, args: Value) -> String {
    call(s, tool, args).err().unwrap_or_else(|| panic!("{tool} should have failed")).0
}
fn scene(s: &Session) -> Scene {
    serde_json::from_value(s.scene().clone()).unwrap()
}
fn valid(s: &Session) {
    let sc = scene(s);
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
}
/// Centre of the circle drawn for object `id` at `t`.
fn circle(s: &Session, id: &str, t: f64) -> Option<[f32; 2]> {
    frame(&scene(s), t).into_iter().find_map(|i| match i {
        Item::Circle { id: cid, c, opacity, .. } if cid == id && opacity > 0.0 => Some(c),
        _ => None,
    })
}
fn path(s: &Session, id: &str, t: f64) -> Option<Vec<[f32; 2]>> {
    frame(&scene(s), t).into_iter().find_map(|i| match i {
        Item::Path { id: pid, points, opacity, .. } if pid == id && opacity > 0.0 => Some(points),
        _ => None,
    })
}
/// Every point of every path drawn for `id` (an arrow is a shaft plus a head), first path's first point leading.
fn arrow_pts(s: &Session, id: &str, t: f64) -> Vec<[f32; 2]> {
    frame(&scene(s), t)
        .into_iter()
        .filter_map(|i| match i {
            Item::Path { id: pid, points, opacity, .. } if pid == id && opacity > 0.0 => Some(points),
            _ => None,
        })
        .flatten()
        .collect()
}
fn text_of(s: &Session, id: &str, t: f64) -> Option<String> {
    frame(&scene(s), t).into_iter().find_map(|i| match i {
        Item::Text { id: tid, text, .. } if tid == id => Some(text),
        _ => None,
    })
}
/// Tail (first point) and tip (the point farthest from it) of an arrow path.
fn arrow_ends(pts: &[[f32; 2]]) -> ([f32; 2], [f32; 2]) {
    let t = pts[0];
    let d = |p: &[f32; 2]| ((p[0] - t[0]).powi(2) + (p[1] - t[1]).powi(2)) as f64;
    let tip = pts.iter().copied().fold(t, |b, p| if d(&p) > d(&b) { p } else { b });
    (t, tip)
}
/// World metres to scene px for a world made with the given rect/ranges.
struct Px {
    ox: f64,
    oy: f64,
    sx: f64,
    sy: f64,
}
fn px_of(s: &Session, world: &str) -> Px {
    let o = lemma_tools::scene::find_object(s.scene(), world).unwrap();
    let r: Vec<f64> = o["rect"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    let xr: Vec<f64> = o["x_range"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    let yr: Vec<f64> = o["y_range"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    let (sx, sy) = (r[2] / (xr[1] - xr[0]), r[3] / (yr[1] - yr[0]));
    Px { ox: r[0] - xr[0] * sx, oy: r[1] + r[3] + yr[0] * sy, sx, sy }
}
impl Px {
    fn m(&self, p: [f32; 2]) -> (f64, f64) {
        ((p[0] as f64 - self.ox) / self.sx, (self.oy - p[1] as f64) / self.sy)
    }
}

// ---------------------------------------------------------------- 1a scaffold

#[test]
fn p1a_toolset_registered_with_examples() {
    let sets = lemma_tools::toolsets();
    assert!(sets.iter().any(|t| t.0 == "physics"), "physics toolset exists");
    let mut s = all_on();
    for t in lemma_tools::registry().iter().filter(|t| t.toolset == "physics") {
        assert!(t.tier == 1 || t.tier == 2, "{} tier", t.name);
        let ex: Value = serde_json::from_str(t.example).unwrap_or_else(|e| panic!("{} example json: {e}", t.name));
        (t.check_args)(ex).unwrap_or_else(|e| panic!("{} example args: {e}", t.name));
        let h = run(&mut s, "help", json!({"topic": t.name}));
        assert!(h.data["example"].is_object());
    }
}

#[test]
fn p1a_physics_off_until_enabled() {
    let mut s = Session::default();
    run(&mut s, "scene_new", json!({}));
    let e = fail(&mut s, "phys_world", json!({}));
    assert!(e.contains("physics"), "{e}");
}

// ---------------------------------------------------------------- 1b world, body, vector

#[test]
fn p1b_world_axes_ground_scale_and_g() {
    let mut s = all_on();
    let o = run(&mut s, "phys_world", json!({"x_max": 20, "y_max": 8, "g": 9.81}));
    valid(&s);
    assert_eq!(s.scene()["trackers"]["g"], json!(9.81));
    let px = px_of(&s, "world");
    assert!((px.sx - px.sy).abs() < 1e-6, "equal scale: {} {}", px.sx, px.sy);
    assert_eq!(o.data["px_per_m"][0], o.data["px_per_m"][1]);
    for id in ["world_ground", "world_scale", "world_scale_lbl", "world_xlab", "world_ylab"] {
        assert!(lemma_tools::scene::find_object(s.scene(), id).is_some(), "{id}");
    }
    assert_eq!(text_of(&s, "world_xlab", 3.0).as_deref(), Some("x (m)"));
    // the ground line sits at y = 0 and spans the x range
    let g = path(&s, "world_ground", 3.0).expect("ground drawn");
    let (a, b) = (px.m(g[0]), px.m(*g.last().unwrap()));
    assert!(a.1.abs() < 1e-3 && b.1.abs() < 1e-3 && (b.0 - a.0 - 20.0).abs() < 1e-3, "{a:?} {b:?}");
    // a second world with the same id is refused; bad ranges too
    assert!(fail(&mut s, "phys_world", json!({})).contains("already exists"));
    assert!(fail(&mut s, "phys_world", json!({"id": "w2", "x_max": -1})).contains("above"));
}

#[test]
fn p1b_body_follows_expression_and_vector_follows_body() {
    let mut s = all_on();
    run(&mut s, "phys_world", json!({"x_max": 20, "y_max": 10}));
    run(&mut s, "var_add", json!({"name": "t", "value": 0}));
    run(&mut s, "phys_body", json!({"id": "ball", "kind": "ball", "x": "2*t", "y": "1+t", "label": "m = 1 kg", "start": 1.0}));
    run(&mut s, "phys_vector", json!({"id": "v1", "body": "ball", "vx": "2", "vy": "1", "kind": "velocity", "label": "v", "scale": 1.0, "components": true, "start": 1.0}));
    run(&mut s, "anim_tween_var", json!({"var": "t", "from": 0, "to": 4, "start": 2.0, "duration": 4.0, "ease": "linear"}));
    valid(&s);
    let px = px_of(&s, "world");
    let p0 = px.m(circle(&s, "ball_shape", 2.0).expect("ball visible"));
    let p1 = px.m(circle(&s, "ball_shape", 4.0).unwrap());
    assert!((p0.0 - 0.0).abs() < 1e-3 && (p0.1 - 1.0).abs() < 1e-3, "{p0:?}");
    assert!((p1.0 - 4.0).abs() < 1e-3 && (p1.1 - 3.0).abs() < 1e-3, "t=2 -> (4,3): {p1:?}");
    // the arrow starts on the ball and is 2 m right, 1 m up
    let a = arrow_pts(&s, "v1_arrow", 4.0);
    assert!(!a.is_empty());
    let (ta, ti) = arrow_ends(&a);
    let (tail, tip) = (px.m(ta), px.m(ti));
    assert!((tail.0 - p1.0).abs() < 1e-3 && (tail.1 - p1.1).abs() < 1e-3, "tail on ball {tail:?}");
    assert!((tip.0 - tail.0 - 2.0).abs() < 1e-3 && (tip.1 - tail.1 - 1.0).abs() < 1e-3, "{tip:?}");
    assert!(path(&s, "v1_x", 4.0).is_some() && path(&s, "v1_y", 4.0).is_some(), "components drawn");
    assert_eq!(text_of(&s, "v1_label", 4.0).as_deref(), Some("v"));
    assert_eq!(text_of(&s, "ball_label", 4.0).as_deref(), Some("m = 1 kg"));
}

#[test]
fn p1b_vector_length_from_expression_and_errors() {
    let mut s = all_on();
    run(&mut s, "phys_world", json!({}));
    run(&mut s, "phys_body", json!({"id": "blk", "kind": "block", "x": 5, "start": 0.5}));
    let o = run(&mut s, "phys_vector", json!({"id": "f", "body": "blk", "vx": 3, "vy": 4, "scale": 0.2, "label": "F = 5 N", "start": 0.5}));
    assert_eq!(o.data["magnitude_at_start"], json!(5.0));
    assert_eq!(o.data["length_m_at_start"], json!(1.0));
    let px = px_of(&s, "world");
    let a = arrow_pts(&s, "f_arrow", 3.0);
    let (ta, ti) = arrow_ends(&a);
    let len = (((ti[0] - ta[0]) as f64).powi(2) + ((ti[1] - ta[1]) as f64).powi(2)).sqrt() / px.sx;
    assert!((len - 1.0).abs() < 1e-3, "{len}");
    // block resting on the ground: centre at half its height
    let poly = path(&s, "blk_shape", 3.0).expect("block drawn");
    let ys: Vec<f64> = poly.iter().map(|p| px.m(*p).1).collect();
    let (lo, hi) = (ys.iter().cloned().fold(f64::MAX, f64::min), ys.iter().cloned().fold(f64::MIN, f64::max));
    assert!(lo.abs() < 1e-3 && (hi - 0.36).abs() < 1e-3, "{lo} {hi}");
    assert!(fail(&mut s, "phys_vector", json!({"id": "x", "vx": 1, "vy": 1})).contains("body"));
    assert!(fail(&mut s, "phys_vector", json!({"id": "y", "body": "nope", "vx": 1, "vy": 1})).contains("unknown body"));
    assert!(fail(&mut s, "phys_vector", json!({"id": "z", "body": "blk", "vx": "q", "vy": 1})).contains("unknown variable"));
    assert!(fail(&mut s, "phys_body", json!({"id": "w", "kind": "sphere"})).contains("unknown body kind"));
}

// ---------------------------------------------------------------- 1c projectile

fn world(s: &mut Session, args: Value) {
    run(s, "phys_world", args);
}

#[test]
fn p1c_projectile_matches_closed_forms() {
    let g = 9.81f64;
    for (v, ang) in [(20.0f64, 45.0f64), (15.0, 30.0), (25.0, 60.0), (12.0, 80.0)] {
        let mut s = all_on();
        world(&mut s, json!({"x_max": 60, "y_max": 30}));
        let o = run(&mut s, "phys_projectile", json!({"speed": v, "angle": ang, "id": "p"}));
        valid(&s);
        let th = ang.to_radians();
        let (r, h, t) = (v * v * (2.0 * th).sin() / g, v * v * th.sin().powi(2) / (2.0 * g), 2.0 * v * th.sin() / g);
        let rel = |a: f64, b: f64| (a - b).abs() / b;
        assert!(rel(o.data["range"].as_f64().unwrap(), r) < 1e-4, "range {} vs {r}", o.data["range"]);
        assert!(rel(o.data["peak_height"].as_f64().unwrap(), h) < 1e-4, "peak {} vs {h}", o.data["peak_height"]);
        assert!(rel(o.data["flight_time"].as_f64().unwrap(), t) < 1e-4, "T {} vs {t}", o.data["flight_time"]);
        // the drawn ball really lands at the range, on the ground
        let px = px_of(&s, "world");
        let end = o.data["end"].as_f64().unwrap();
        let land = px.m(circle(&s, "p_shape", end + 0.5).expect("ball visible after landing (holds its last position)"));
        assert!((land.0 - r).abs() < 0.02 && land.1.abs() < 0.02, "lands at {land:?}, range {r}");
        // the highest point of the drawn flight is the peak
        let t0 = o.data["flight_starts"].as_f64().unwrap();
        let ymax = (0..=400).map(|i| px.m(circle(&s, "p_shape", t0 + (end - t0) * i as f64 / 400.0).unwrap()).1).fold(f64::MIN, f64::max);
        assert!((ymax - h).abs() < 0.03 * h.max(1.0), "ymax {ymax} vs {h}");
        // before launch the ball sits at the launch point; frames are pure
        let p0 = px.m(circle(&s, "p_shape", t0).unwrap());
        assert!(p0.0.abs() < 1e-3 && p0.1.abs() < 1e-3, "{p0:?}");
        assert_eq!(frame(&scene(&s), t0 + 0.7), frame(&scene(&s), t0 + 0.7));
    }
}

#[test]
fn p1c_projectile_from_height_and_slow_motion() {
    let g = 9.81f64;
    let mut s = all_on();
    world(&mut s, json!({"x_max": 40, "y_max": 25}));
    let (v, ang, h) = (10.0f64, 30.0f64, 12.0f64);
    let o = run(&mut s, "phys_projectile", json!({"speed": v, "angle": ang, "height": h, "x0": 2, "time_scale": 2.0, "id": "p", "markers": true, "show_components": true}));
    valid(&s);
    let th = ang.to_radians();
    let (vy, vx) = (v * th.sin(), v * th.cos());
    let t = (vy + (vy * vy + 2.0 * g * h).sqrt()) / g;
    assert!((o.data["flight_time"].as_f64().unwrap() - t).abs() < 1e-4);
    assert!((o.data["range"].as_f64().unwrap() - vx * t).abs() < 1e-4);
    assert!((o.data["peak_height"].as_f64().unwrap() - (h + vy * vy / (2.0 * g))).abs() < 1e-4);
    // slow motion doubles the playback time
    let t0 = o.data["flight_starts"].as_f64().unwrap();
    assert!((o.data["end"].as_f64().unwrap() - (t0 + 2.0 * t)).abs() < 1e-2);
    let px = px_of(&s, "world");
    let mid = px.m(circle(&s, "p_shape", t0 + t).unwrap()); // playback t after launch = physical t/2 at half speed
    assert!((mid.0 - (2.0 + vx * t / 2.0)).abs() < 0.02, "{mid:?}");
    // the velocity arrow at launch has the launch components; markers and labels exist
    let arr = arrow_pts(&s, "p_v_arrow", t0);
    let (ta, ti) = arrow_ends(&arr);
    let k = 0.12 * 40.0 / v;
    let (dx, dy) = ((ti[0] - ta[0]) as f64 / px.sx, -(ti[1] - ta[1]) as f64 / px.sy);
    assert!((dx - vx * k).abs() < 0.02 && (dy - vy * k).abs() < 0.02, "{dx} {dy} vs {} {}", vx * k, vy * k);
    assert!(text_of(&s, "p_peak_lbl", o.data["end"].as_f64().unwrap() + 1.0).unwrap().starts_with("H = "));
    assert!(text_of(&s, "p_range_lbl", o.data["end"].as_f64().unwrap() + 1.0).unwrap().starts_with("R = "));
}

#[test]
fn p1c_projectile_errors() {
    let mut s = all_on();
    assert!(fail(&mut s, "phys_projectile", json!({"speed": 10, "angle": 30})).contains("unknown world"));
    world(&mut s, json!({}));
    assert!(fail(&mut s, "phys_projectile", json!({"speed": -1, "angle": 30})).contains("speed"));
    assert!(fail(&mut s, "phys_projectile", json!({"speed": 10, "angle": 120})).contains("angle"));
    assert!(fail(&mut s, "phys_projectile", json!({"speed": 10, "angle": 0})).contains("no flight"));
    // a failed call leaves the scene unchanged
    assert!(lemma_tools::scene::find_object(s.scene(), "proj").is_none());
}
