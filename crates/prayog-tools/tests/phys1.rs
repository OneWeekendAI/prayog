//! Physics phase 1: tool output is compared with closed forms (range, peak, periods, energy).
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
    let o = prayog_tools::scene::find_object(s.scene(), world).unwrap();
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
    let sets = prayog_tools::toolsets();
    assert!(sets.iter().any(|t| t.0 == "physics"), "physics toolset exists");
    let mut s = all_on();
    for t in prayog_tools::registry().iter().filter(|t| t.toolset == "physics") {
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
        assert!(prayog_tools::scene::find_object(s.scene(), id).is_some(), "{id}");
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
    assert!(prayog_tools::scene::find_object(s.scene(), "proj").is_none());
}

// ---------------------------------------------------------------- 1d spring and pendulum

#[test]
fn p1d_spring_period_and_motion_match_closed_form() {
    for (m, k, amp) in [(1.0f64, 4.0f64, 1.0f64), (0.5, 20.0, 0.6), (2.0, 3.0, 1.2)] {
        let mut s = all_on();
        world(&mut s, json!({"x_max": 12, "y_max": 4, "rect": [80.0, 80.0, 1100.0, 366.0]}));
        let o = run(&mut s, "phys_shm", json!({"mass": m, "k": k, "amplitude": amp, "id": "sp", "block_size": 0.8, "graph_rect": [80.0, 480.0, 1100.0, 200.0]}));
        valid(&s);
        let tp = 2.0 * std::f64::consts::PI * (m / k).sqrt();
        assert!((o.data["period"].as_f64().unwrap() - tp).abs() < 1e-5, "{} vs {tp}", o.data["period"]);
        assert!((o.data["max_speed"].as_f64().unwrap() - amp * (k / m).sqrt()).abs() < 1e-5);
        assert!((o.data["max_acceleration"].as_f64().unwrap() - amp * k / m).abs() < 1e-5);
        let (t0, slow) = (o.data["motion_starts"].as_f64().unwrap(), o.data["time_scale"].as_f64().unwrap());
        let xeq = o.data["x_eq"].as_f64().unwrap();
        let px = px_of(&s, "world");
        let bx = |phys: f64| -> f64 {
            let pts = path(&s, "sp_shape", t0 + phys * slow).expect("block drawn");
            let cx = pts.iter().map(|p| px.m(*p).0).sum::<f64>() / pts.len() as f64;
            cx - xeq
        };
        assert!((bx(0.0) - amp).abs() < 1e-3, "released at +A: {}", bx(0.0));
        assert!((bx(tp / 4.0)).abs() < 1e-3, "through equilibrium at T/4");
        assert!((bx(tp / 2.0) + amp).abs() < 1e-3, "-A at T/2");
        assert!((bx(tp) - amp).abs() < 1e-3, "back at +A after one period");
        // sample the whole run: the block never leaves [-A, A]
        let extreme = (0..=200).map(|i| bx(2.0 * tp * i as f64 / 200.0).abs()).fold(0.0, f64::max);
        assert!((extreme - amp).abs() < 1e-2, "{extreme}");
        // the spring spans wall to block face at every instant
        for phys in [0.0, tp / 3.0, tp / 2.0] {
            let sp = path(&s, "sp_spring", t0 + phys * slow).expect("spring drawn");
            let (first, last) = (px.m(sp[0]), px.m(*sp.last().unwrap()));
            assert!((first.0 - 0.4).abs() < 1e-3, "wall end {first:?}");
            assert!((last.0 - (xeq + bx(phys) - 0.4)).abs() < 1e-3, "block end {last:?}");
        }
        // the graph dot follows x(t): at T/2 it sits at -A on the graph axes
        let gpx = px_of(&s, "sp_graph");
        let dot = circle(&s, "sp_xt_dot", t0 + (tp / 2.0) * slow).expect("graph dot");
        let (gx, gy) = gpx.m(dot);
        assert!((gx - tp / 2.0).abs() < 1e-3 && (gy + amp).abs() < 1e-3, "{gx} {gy}");
    }
}

#[test]
fn p1d_spring_errors() {
    let mut s = all_on();
    world(&mut s, json!({"x_max": 12, "y_max": 4, "rect": [80.0, 80.0, 1100.0, 366.0]}));
    assert!(fail(&mut s, "phys_shm", json!({"mass": 1, "k": 4, "amplitude": 1, "x_eq": 1.0})).contains("hit the wall"));
    assert!(fail(&mut s, "phys_shm", json!({"mass": 0, "k": 4, "amplitude": 1})).contains("mass"));
    let mut tall = all_on();
    world(&mut tall, json!({"x_max": 12, "y_max": 8, "rect": [80.0, 80.0, 800.0, 530.0]}));
    assert!(fail(&mut tall, "phys_shm", json!({"mass": 1, "k": 4, "amplitude": 1})).contains("graph"), "no room below a full-height world");
}

fn pendulum_theta(s: &Session, id: &str, pivot: [f64; 2], t: f64) -> f64 {
    let px = px_of(s, "world");
    let c = circle(s, &format!("{id}_shape"), t).expect("bob drawn");
    let (x, y) = px.m(c);
    (x - pivot[0]).atan2(pivot[1] - y)
}

#[test]
fn p1d_pendulum_small_angle_closed_form() {
    let g = 9.81f64;
    let mut s = all_on();
    world(&mut s, json!({"x_max": 8, "y_max": 4, "x_min": -8}));
    let l = 1.5f64;
    let o = run(&mut s, "phys_pendulum", json!({"length": l, "angle": 5, "id": "pd", "periods": 2}));
    valid(&s);
    let t_small = 2.0 * std::f64::consts::PI * (l / g).sqrt();
    assert_eq!(o.data["mode"], json!("small"));
    assert!((o.data["period"].as_f64().unwrap() - t_small).abs() < 1e-5);
    assert!((o.data["period_small_angle"].as_f64().unwrap() - t_small).abs() < 1e-5);
    let (t0, slow) = (o.data["swing_starts"].as_f64().unwrap(), o.data["time_scale"].as_f64().unwrap());
    let pivot = [0.0, 3.7];
    let th0 = 5.0f64.to_radians();
    for (phys, want) in [(0.0, th0), (t_small / 4.0, 0.0), (t_small / 2.0, -th0), (t_small, th0)] {
        let th = pendulum_theta(&s, "pd", pivot, t0 + phys * slow);
        assert!((th - want).abs() < 2e-3, "theta at {phys}: {th} vs {want}");
    }
    // the rod always has length L
    let px = px_of(&s, "world");
    let rod = arrow_pts(&s, "pd_rod", t0 + 0.37);
    let (a, b) = (px.m(rod[0]), px.m(*rod.last().unwrap()));
    assert!(((a.0 - b.0).hypot(a.1 - b.1) - l).abs() < 1e-3);
    // too long for the world is refused
    assert!(fail(&mut s, "phys_pendulum", json!({"length": 9, "angle": 10, "id": "p2"})).contains("below the world"));
    assert!(fail(&mut s, "phys_pendulum", json!({"length": 1, "angle": 0, "id": "p3"})).contains("angle"));
}

#[test]
fn p1d_pendulum_rk4_period_energy_and_large_angle() {
    let g = 9.81f64;
    let l = 1.5f64;
    let t_small = 2.0 * std::f64::consts::PI * (l / g).sqrt();
    let mut s = all_on();
    world(&mut s, json!({"x_max": 8, "y_max": 4, "x_min": -8}));
    // 5 degrees: RK4 period within 0.5% of the small-angle formula; energy drift < 0.1% over 10 periods
    let o = run(&mut s, "phys_pendulum", json!({"length": l, "angle": 5, "mode": "rk4", "id": "p5", "periods": 10}));
    valid(&s);
    assert_eq!(o.data["mode"], json!("rk4"));
    let t5 = o.data["period"].as_f64().unwrap();
    assert!(((t5 - t_small) / t_small).abs() < 0.005, "rk4 period {t5} vs {t_small}");
    assert!(o.data["energy_drift"].as_f64().unwrap() < 1e-3, "drift {}", o.data["energy_drift"]);
    assert!(o.data["keyframes"].as_u64().unwrap() <= 400, "within the keyframe budget");
    // the drawn bob follows the RK4 motion: back at the release angle after one period, at the bottom a quarter in
    let (t0, slow) = (o.data["swing_starts"].as_f64().unwrap(), o.data["time_scale"].as_f64().unwrap());
    let pivot = [0.0, 3.7];
    let th0 = 5.0f64.to_radians();
    assert!((pendulum_theta(&s, "p5", pivot, t0 + t5 * slow) - th0).abs() < 4e-3);
    assert!(pendulum_theta(&s, "p5", pivot, t0 + t5 / 4.0 * slow).abs() < 5e-3);
    // 60 degrees: the true period is longer than small-angle by ~7.3% (K(k) series: 1.0732)
    let mut s2 = all_on();
    world(&mut s2, json!({"x_max": 8, "y_max": 4, "x_min": -8}));
    let o2 = run(&mut s2, "phys_pendulum", json!({"length": l, "angle": 60, "id": "p60", "periods": 2}));
    assert_eq!(o2.data["mode"], json!("rk4"), "auto picks rk4 for large angles");
    let ratio = o2.data["period"].as_f64().unwrap() / t_small;
    assert!((ratio - 1.0732).abs() < 0.003, "ratio {ratio}");
    assert!(o2.data["energy_drift"].as_f64().unwrap() < 1e-3);
    // a small release angle in auto mode uses the closed form
    let mut s3 = all_on();
    world(&mut s3, json!({"x_max": 8, "y_max": 4, "x_min": -8}));
    assert_eq!(run(&mut s3, "phys_pendulum", json!({"length": l, "angle": 8})).data["mode"], json!("small"));
}

#[test]
fn p1d_pendulum_energy_bars_total_is_constant() {
    let mut s = all_on();
    world(&mut s, json!({"x_max": 8, "y_max": 4, "x_min": -8, "rect": [60.0, 80.0, 800.0, 400.0]}));
    let o = run(&mut s, "phys_pendulum", json!({"length": 1.5, "angle": 40, "id": "pe", "periods": 2, "energy_bars": true, "bars_rect": [900.0, 120.0, 300.0, 340.0], "mass": 2.0}));
    valid(&s);
    let (t0, slow) = (o.data["swing_starts"].as_f64().unwrap(), o.data["time_scale"].as_f64().unwrap());
    let top = |id: &str, t: f64| -> f64 {
        let p = path(&s, id, t).unwrap_or_else(|| panic!("{id} drawn at {t}"));
        p.iter().map(|q| -(q[1] as f64)).fold(f64::MIN, f64::max)
    };
    let base = |t: f64| -> f64 { path(&s, "pe_bars_ke", t).unwrap().iter().map(|q| -(q[1] as f64)).fold(f64::MAX, f64::min) };
    let t_end = o.data["period"].as_f64().unwrap();
    let mut totals = vec![];
    for i in 0..=24 {
        let t = t0 + t_end * 1.5 * i as f64 / 24.0 * slow;
        let (ke, pe, tot) = (top("pe_bars_ke", t) - base(t), top("pe_bars_pe", t) - base(t), top("pe_bars_tot", t) - base(t));
        assert!((ke + pe - tot).abs() < 1.5, "ke {ke} + pe {pe} = total {tot}");
        totals.push(tot);
    }
    let (lo, hi) = (totals.iter().cloned().fold(f64::MAX, f64::min), totals.iter().cloned().fold(f64::MIN, f64::max));
    assert!((hi - lo) / hi < 0.03, "total energy bar stays put: {lo}..{hi}");
    // at release all the energy is potential; a quarter period later it is all kinetic
    let (pe0, ke0) = (top("pe_bars_pe", t0) - base(t0), top("pe_bars_ke", t0) - base(t0));
    assert!(ke0 < 2.0 && pe0 > 0.8 * hi, "{ke0} {pe0}");
    let tq = t0 + o.data["period"].as_f64().unwrap() / 4.0 * slow;
    assert!(top("pe_bars_pe", tq) - base(tq) < 0.03 * hi && top("pe_bars_ke", tq) - base(tq) > 0.95 * hi);
    // E0 = m g L (1 - cos th0)
    let e0 = 2.0 * 9.81 * 1.5 * (1.0 - 40.0f64.to_radians().cos());
    assert!((o.data["total_energy"].as_f64().unwrap() - e0).abs() < 1e-4);
}

// ---------------------------------------------------------------- 1e free-body diagram and energy bars

/// Length in px of the arrow drawn for `id`, and its direction in frame coordinates (y up).
fn arrow_vec(s: &Session, id: &str, t: f64) -> (f64, [f64; 2]) {
    let a = arrow_pts(s, id, t);
    assert!(!a.is_empty(), "{id} drawn at {t}");
    let (ta, ti) = arrow_ends(&a);
    let (dx, dy) = ((ti[0] - ta[0]) as f64, -(ti[1] - ta[1]) as f64);
    let l = dx.hypot(dy);
    (l, [dx / l, dy / l])
}

#[test]
fn p1e_free_body_flat_plane_balances() {
    let mut s = all_on();
    let o = run(&mut s, "phys_free_body", json!({"mass": 2, "id": "fb"}));
    valid(&s);
    let g = 9.81;
    assert!((o.data["weight"].as_f64().unwrap() - 2.0 * g).abs() < 1e-5);
    assert!((o.data["normal"].as_f64().unwrap() - 2.0 * g).abs() < 1e-5, "N = mg on a flat plane");
    assert_eq!(o.data["sliding"], json!(false));
    assert!(o.data["net_force"].as_f64().unwrap().abs() < 1e-9);
    let end = o.data["end"].as_f64().unwrap();
    // weight points down, normal up, equal lengths; no friction arrow, no net arrow
    let (lw, dw) = arrow_vec(&s, "fb_w", end);
    let (ln, dn) = arrow_vec(&s, "fb_n", end);
    assert!(dw[1] < -0.999 && dn[1] > 0.999 && (lw - ln).abs() < 1.0, "{dw:?} {dn:?} {lw} {ln}");
    assert!(arrow_pts(&s, "fb_f", end).is_empty() && arrow_pts(&s, "fb_net", end).is_empty());
    assert_eq!(text_of(&s, "fb_w_lbl", end).as_deref(), Some("mg = 19.62 N"));
    assert!(text_of(&s, "fb_net_lbl", end).unwrap().contains("equilibrium"));
}

#[test]
fn p1e_free_body_incline_matches_closed_forms() {
    let g = 9.81f64;
    let (m, ang, mu) = (3.0f64, 30.0f64, 0.2f64);
    let mut s = all_on();
    let o = run(&mut s, "phys_free_body", json!({"mass": m, "angle": ang, "mu": mu, "id": "fb", "components": true}));
    valid(&s);
    let al = ang.to_radians();
    let (w, nrm, f) = (m * g, m * g * al.cos(), mu * m * g * al.cos());
    let net = w * al.sin() - f;
    let d = &o.data;
    assert!((d["normal"].as_f64().unwrap() - nrm).abs() < 1e-5);
    assert!((d["friction"].as_f64().unwrap() - f).abs() < 1e-5);
    assert!((d["net_force"].as_f64().unwrap() - net).abs() < 1e-5);
    assert!((d["acceleration"].as_f64().unwrap().abs() - g * (al.sin() - mu * al.cos())).abs() < 1e-5, "a = g(sin - mu cos)");
    assert_eq!(d["sliding"], json!(true));
    assert_eq!(d["direction"], json!("down the slope"));
    let end = d["end"].as_f64().unwrap();
    // arrows: lengths proportional to the forces, directions perpendicular/parallel to the incline
    let k = d["px_per_newton"].as_f64().unwrap();
    let (lw, dw) = arrow_vec(&s, "fb_w", end);
    let (ln, dn) = arrow_vec(&s, "fb_n", end);
    let (lf, df) = arrow_vec(&s, "fb_f", end);
    let (lt, dt) = arrow_vec(&s, "fb_net", end);
    for (l, want, name) in [(lw, w, "weight"), (ln, nrm, "normal"), (lf, f, "friction"), (lt, net, "net")] {
        assert!((l / k - want).abs() < 0.15, "{name}: {} N vs {want}", l / k);
    }
    let up = [al.cos(), al.sin()];
    let normal_dir = [-al.sin(), al.cos()];
    let dot = |a: [f64; 2], b: [f64; 2]| a[0] * b[0] + a[1] * b[1];
    assert!(dot(dn, normal_dir) > 0.999, "normal is perpendicular to the plane");
    assert!(dot(df, up) > 0.999, "friction acts up the slope");
    assert!(dot(dt, up) < -0.999, "net force points down the slope");
    assert!(dw[1] < -0.999);
    // net = W + N + f as vectors
    let sum = [lw * dw[0] + ln * dn[0] + lf * df[0], lw * dw[1] + ln * dn[1] + lf * df[1]];
    assert!((sum[0] - lt * dt[0]).abs() < 1.0 && (sum[1] - lt * dt[1]).abs() < 1.0, "vector sum {sum:?} vs net {}", lt);
    assert!(arrow_pts(&s, "fb_wpar", end).len() > 1 && arrow_pts(&s, "fb_wperp", end).len() > 1, "weight components drawn");
    assert_eq!(text_of(&s, "fb_angle", end).as_deref(), Some("30 deg"));
}

#[test]
fn p1e_free_body_static_friction_and_applied_force() {
    let g = 9.81f64;
    let mut s = all_on();
    // mu = 0.8 > tan(30) = 0.577: the block stays put, friction = mg sin(theta)
    let o = run(&mut s, "phys_free_body", json!({"mass": 2, "angle": 30, "mu": 0.8, "id": "fb"}));
    let f = 2.0 * g * 30f64.to_radians().sin();
    assert_eq!(o.data["sliding"], json!(false));
    assert!((o.data["friction"].as_f64().unwrap() - f).abs() < 1e-5, "static friction = mg sin");
    assert!(o.data["acceleration"].as_f64().unwrap().abs() < 1e-9);
    // pull up the slope with F: the block accelerates up if F exceeds mg sin + mu mg cos
    let mut s2 = all_on();
    let (m, mu, fa) = (2.0f64, 0.1f64, 20.0f64);
    let o2 = run(&mut s2, "phys_free_body", json!({"mass": m, "angle": 20, "mu": mu, "applied": fa, "id": "fb"}));
    let al = 20f64.to_radians();
    let a = (fa - m * g * al.sin() - mu * m * g * al.cos()) / m;
    assert!((o2.data["acceleration"].as_f64().unwrap() - a).abs() < 1e-5, "{} vs {a}", o2.data["acceleration"]);
    assert_eq!(o2.data["direction"], json!("up the slope"));
    let end = o2.data["end"].as_f64().unwrap();
    let (_, df) = arrow_vec(&s2, "fb_f", end);
    assert!(df[0] < 0.0, "friction opposes the upward motion (points down the slope)");
    assert!(arrow_pts(&s2, "fb_fa", end).len() > 1);
    // errors
    assert!(fail(&mut s2, "phys_free_body", json!({"mass": 1, "angle": 95, "id": "x"})).contains("angle"));
    assert!(fail(&mut s2, "phys_free_body", json!({"mass": 1, "mu": -1, "id": "y"})).contains("mu"));
}

#[test]
fn p1e_energy_bars_follow_a_falling_ball() {
    let g = 9.81f64;
    let mut s = all_on();
    world(&mut s, json!({"x_max": 10, "y_max": 10, "rect": [60.0, 100.0, 560.0, 560.0]}));
    // free fall from 8 m: y = 8 - 4.905 t^2, v = 9.81 t
    run(&mut s, "var_add", json!({"name": "t", "value": 0}));
    run(&mut s, "phys_body", json!({"id": "ball", "x": 2, "y": "8-4.905*t^2", "start": 0.5}));
    run(&mut s, "anim_tween_var", json!({"var": "t", "from": 0, "to": 1.2, "start": 1.0, "duration": 1.2, "ease": "linear"}));
    let o = run(&mut s, "phys_energy_bars", json!({"id": "eb", "mass": 1.0, "speed": "9.81*t", "height": "8-4.905*t^2", "start": 0.5, "rect": [700.0, 120.0, 300.0, 400.0]}));
    valid(&s);
    assert!((o.data["total0"].as_f64().unwrap() - g * 8.0).abs() < 1e-4, "E0 = mgh");
    let hgt = |id: &str, t: f64| -> f64 {
        let p = path(&s, id, t).unwrap_or_else(|| panic!("{id} at {t}"));
        let ys: Vec<f64> = p.iter().map(|q| q[1] as f64).collect();
        ys.iter().cloned().fold(f64::MIN, f64::max) - ys.iter().cloned().fold(f64::MAX, f64::min)
    };
    let px = {
        let a = prayog_tools::scene::find_object(s.scene(), "eb").unwrap();
        let (r, y) = (a["rect"][3].as_f64().unwrap(), a["y_range"][1].as_f64().unwrap());
        r / y
    };
    let e_total = g * 8.0;
    let mut tot = vec![];
    for i in 0..=10 {
        let t = 1.0 + 1.2 * i as f64 / 10.0;
        let tt = 1.2 * i as f64 / 10.0;
        let (ke, pe, total) = (hgt("eb_ke", t) / px, hgt("eb_pe", t) / px, hgt("eb_tot", t) / px);
        let (ke_w, pe_w) = (0.5 * (g * tt).powi(2), g * (8.0 - 4.905 * tt * tt));
        assert!((ke - ke_w).abs() < 0.3 && (pe - pe_w).abs() < 0.3, "t={tt}: ke {ke} vs {ke_w}, pe {pe} vs {pe_w}");
        tot.push(total);
    }
    assert!(tot.iter().all(|t| (t - e_total).abs() < 0.5), "conserved: {tot:?}");
    assert!(fail(&mut s, "phys_energy_bars", json!({"id": "bad", "mass": 1.0})).contains("speed"));
    assert!(fail(&mut s, "phys_energy_bars", json!({"id": "e2", "ke": "t", "pe": "zz", "e_max": 5})).contains("unknown variable"));
}

#[test]
fn p1e_physics_toolset_has_the_eight_phase1_tools() {
    let names: Vec<&str> = prayog_tools::registry().iter().filter(|t| t.toolset == "physics").map(|t| t.name).collect();
    for want in ["phys_world", "phys_body", "phys_vector", "phys_projectile", "phys_shm", "phys_pendulum", "phys_free_body", "phys_energy_bars"] {
        assert!(names.contains(&want), "{want} registered");
    }
    // phase 3 adds phys_wave, phys_collision, phys_circular, phys_orbit: phys3.rs pins the exact total
    assert!(names.len() >= 8);
}
