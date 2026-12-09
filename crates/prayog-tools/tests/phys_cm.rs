//! `phys_cm`: closed forms (CM position and velocity, midpoint of equal masses, linear motion, parabola under gravity, explosion
//! keeps the CM path) read back from the scene's CM marker, scene validity, lint in both looks, CAS agreement.
use prayog_core::expr::Expr;
use prayog_core::Scene;
use prayog_tools::physics::cm::{ballistic, cm_at, cm_pos, cm_vel, explode, momentum, Body};
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn session(style: &str) -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", json!({"x_min": 0, "x_max": 16, "y_min": 0, "y_max": 9, "style": style, "start": 0})).unwrap();
    s
}
fn run(s: &mut Session, args: Value) -> Outcome {
    call(s, "phys_cm", args).unwrap_or_else(|e| panic!("phys_cm failed: {e}"))
}
fn valid(s: &Session) {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
}
fn f(o: &Outcome, key: &str) -> f64 {
    o.data[key].as_f64().unwrap_or_else(|| panic!("data.{key} missing: {}", o.data))
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6 * (1.0 + b.abs()), "{a} vs {b}");
}
/// Looser: the scene stores its constants rounded.
fn near_s(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-4 * (1.0 + b.abs()), "{a} vs {b}");
}
fn b(m: f64, x: f64, y: f64, vx: f64, vy: f64) -> Body {
    Body { m, x, y, vx, vy }
}

/// The scene object `id`'s `x`/`y` expressions evaluated at physical time `t`, mapped back to metres.
fn at(s: &Session, o: &Outcome, id: &str, t: f64) -> (f64, f64) {
    let obj = s.scene()["objects"].as_array().unwrap().iter().find(|x| x["id"] == id).unwrap_or_else(|| panic!("no object {id}"));
    let tr = o.data["tracker"].as_str().unwrap();
    let ev = |k: &str| Expr::parse(obj[k].as_str().unwrap()).unwrap().eval(&[(tr, t)]).unwrap();
    let mp = &o.data["map"];
    let g = |k: &str| mp[k].as_f64().unwrap();
    ((ev("x") - g("ox")) / g("kx"), (ev("y") - g("oy")) / g("ky"))
}

const THREE: fn() -> Value = || json!([{"m": 1, "x": 0, "y": 0, "vx": 2, "vy": 1}, {"m": 2, "x": 6, "y": 0, "vx": -1, "vy": 2}, {"m": 3, "x": 2, "y": 4, "vx": 0, "vy": -1}]);

#[test]
fn cm_position_velocity_and_momentum_are_the_weighted_means() {
    let bs = [b(1.0, 0.0, 0.0, 2.0, 1.0), b(2.0, 6.0, 0.0, -1.0, 2.0), b(3.0, 2.0, 4.0, 0.0, -1.0)];
    let (x, y) = cm_pos(&bs);
    near(x, (0.0 + 12.0 + 6.0) / 6.0);
    near(y, 12.0 / 6.0);
    let (vx, vy) = cm_vel(&bs);
    near(vx, (2.0 - 2.0) / 6.0);
    near(vy, (1.0 + 4.0 - 3.0) / 6.0);
    let (px, py) = momentum(&bs);
    near(px, 6.0 * vx);
    near(py, 6.0 * vy);
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"masses": THREE(), "start": 0}));
    near(f(&o, "M"), 6.0);
    near(f(&o, "x_cm"), 3.0);
    near(f(&o, "y_cm"), 2.0);
    near(f(&o, "vx_cm"), 0.0);
    near(f(&o, "vy_cm"), 1.0 / 3.0);
    near(f(&o, "Py"), 2.0);
    near(f(&o, "P"), 2.0);
    // two bodies
    let o = run(&mut s, json!({"id": "c2", "masses": [{"m": 1, "x": 1, "y": 1}, {"m": 3, "x": 5, "y": 5}], "start": 0}));
    near(f(&o, "x_cm"), 4.0);
    near(f(&o, "y_cm"), 4.0);
}

#[test]
fn equal_masses_have_the_cm_at_the_midpoint() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"masses": [{"m": 2, "x": 1, "y": 2, "vx": 3, "vy": 0}, {"m": 2, "x": 7, "y": 6, "vx": -1, "vy": 4}], "start": 0}));
    near(f(&o, "x_cm"), 4.0);
    near(f(&o, "y_cm"), 4.0);
    near(f(&o, "vx_cm"), 1.0);
    near(f(&o, "vy_cm"), 2.0);
}

#[test]
fn cm_moves_in_a_straight_line_at_constant_v_without_gravity() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"masses": THREE(), "t_end": 4, "start": 0}));
    for t in [0.0, 1.0, 2.5, 4.0] {
        let (x, y) = at(&s, &o, "cm_cm", t);
        near_s(x, 3.0 + 0.0 * t);
        near_s(y, 2.0 + t / 3.0);
    }
    near_s(f(&o, "x_cm_end"), 3.0);
    near_s(f(&o, "y_cm_end"), 2.0 + 4.0 / 3.0);
    near_s(f(&o, "vy_cm_end"), 1.0 / 3.0);
    // the bodies themselves scatter, but sum m r / M of the drawn bodies is the CM marker
    let pcs = o.data["pieces"].as_array().unwrap();
    for t in [0.7, 3.1] {
        let (mut sx, mut sy) = (0.0, 0.0);
        for p in pcs {
            let (x, y) = at(&s, &o, p["object"].as_str().unwrap(), t);
            sx += p["m"].as_f64().unwrap() * x;
            sy += p["m"].as_f64().unwrap() * y;
        }
        let (cx, cy) = at(&s, &o, "cm_cm", t);
        near_s(sx / 6.0, cx);
        near_s(sy / 6.0, cy);
    }
}

#[test]
fn cm_follows_a_parabola_under_gravity() {
    let g = 9.81;
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"masses": THREE(), "g_on": true, "t_end": 2, "start": 0}));
    near_s(f(&o, "a_cm"), g);
    for t in [0.0, 0.5, 1.3, 2.0] {
        let (x, y) = at(&s, &o, "cm_cm", t);
        near_s(x, 3.0);
        near_s(y, 2.0 + t / 3.0 - 0.5 * g * t * t);
    }
    near_s(f(&o, "y_cm_end"), 2.0 + 2.0 / 3.0 - 0.5 * g * 4.0);
    near_s(f(&o, "vy_cm_end"), 1.0 / 3.0 - g * 2.0);
    // each drawn body is its own parabola; their weighted mean is the CM parabola
    let bs = [b(1.0, 0.0, 0.0, 2.0, 1.0), b(2.0, 6.0, 0.0, -1.0, 2.0), b(3.0, 2.0, 4.0, 0.0, -1.0)];
    let (x, y) = cm_at(&bs, g, 1.3);
    let (mut sx, mut sy) = (0.0, 0.0);
    for q in &bs {
        let (px, py) = ballistic(q, g, 1.3);
        sx += q.m * px / 6.0;
        sy += q.m * py / 6.0;
    }
    near_s(x, sx);
    near_s(y, sy);
}

#[test]
fn explosion_conserves_momentum_and_keeps_the_cm_on_the_original_parabola() {
    let shell = b(4.0, 1.0, 2.0, 3.0, 5.0);
    let (fa, fb) = explode(&shell, 0.25, 6.0, 0.6, 0.8);
    near_s(fa.m + fb.m, 4.0);
    near_s(fa.m * fa.vx + fb.m * fb.vx, 4.0 * 3.0);
    near_s(fa.m * fa.vy + fb.m * fb.vy, 4.0 * 5.0);
    near_s(((fa.vx - fb.vx).powi(2) + (fa.vy - fb.vy).powi(2)).sqrt(), 6.0);
    let g = 9.81;
    for g_on in [false, true] {
        let gg = if g_on { g } else { 0.0 };
        let mut s = session("2.5d");
        let o = run(&mut s, json!({"masses": [{"m": 4, "x": 1, "y": 1, "vx": 3, "vy": 6}, {"m": 2, "x": 9, "y": 1, "vx": -2, "vy": 3}],
            "g_on": g_on, "t_end": 3, "explode_at": 1.2, "explode_body": 0, "explode_speed": 5, "explode_angle": 30, "explode_frac": 0.4, "start": 0}));
        assert_eq!(o.data["exploded"], json!(true));
        let orig = [b(4.0, 1.0, 1.0, 3.0, 6.0), b(2.0, 9.0, 1.0, -2.0, 3.0)];
        let pcs = o.data["pieces"].as_array().unwrap();
        assert_eq!(pcs.len(), 4, "shell, 2 fragments, the other body");
        for t in [0.3, 1.0, 1.2, 1.5, 2.2, 3.0] {
            let (cx, cy) = at(&s, &o, "cm_cm", t);
            let (wx, wy) = cm_at(&orig, gg, t);
            near_s(cx, wx);
            near_s(cy, wy);
            // the drawn pieces alive at t (shell before the split, fragments after) average to the same point
            let (mut sx, mut sy, mut mm) = (0.0, 0.0, 0.0);
            for p in pcs {
                let (tf, tt) = (p["t_from"].as_f64().unwrap(), p["t_to"].as_f64().unwrap());
                let alive = if tf > 0.0 { t >= tf } else { t < tt || tt >= 3.0 - 1e-9 };
                if !alive {
                    continue;
                }
                let (x, y) = at(&s, &o, p["object"].as_str().unwrap(), t);
                let m = p["m"].as_f64().unwrap();
                sx += m * x;
                sy += m * y;
                mm += m;
            }
            near_s(mm, 6.0);
            near_s(sx / mm, wx);
            near_s(sy / mm, wy);
        }
        near_s(f(&o, "vx_cm_end"), (4.0 * 3.0 + 2.0 * -2.0) / 6.0);
    }
}

#[test]
fn bad_input_is_refused() {
    let mut s = session("2.5d");
    let two = json!([{"m": 1, "x": 0}, {"m": 1, "x": 2}]);
    let seven: Vec<Value> = (0..7).map(|i| json!({"m": 1, "x": i})).collect();
    for args in [
        json!({"masses": [{"m": 1}]}),
        json!({"masses": seven}),
        json!({"masses": [{"m": 0}, {"m": 1}]}),
        json!({"masses": [{"m": -1}, {"m": 1}]}),
        json!({"masses": two.clone(), "g": 9.81}),
        json!({"masses": two.clone(), "explode_speed": 3}),
        json!({"masses": two.clone(), "explode_at": 9, "t_end": 4}),
        json!({"masses": two.clone(), "explode_at": 1, "explode_body": 2}),
        json!({"masses": two.clone(), "explode_at": 1, "explode_frac": 1}),
        json!({"masses": two.clone(), "t_end": 0}),
    ] {
        assert!(call(&mut s, "phys_cm", args.clone()).is_err(), "{args}");
    }
}

#[test]
fn scenes_validate_lint_clean_in_both_looks() {
    for style in ["2.5d", "flat"] {
        for args in [
            json!({"masses": THREE(), "start": 0}),
            json!({"masses": [{"m": 1, "x": 0, "y": 0, "vx": 2, "vy": 4}, {"m": 2, "x": 7, "y": 0, "vx": -1, "vy": 6}, {"m": 3, "x": 3.5, "y": 3, "vx": 0, "vy": 1}], "g_on": true, "t_end": 2, "start": 0, "fade_out": true}),
            json!({"masses": [{"m": 1, "x": 0, "y": 0, "vx": 3, "vy": 0}, {"m": 1, "x": 6, "y": 2, "vx": -3, "vy": 0}], "start": 0}),
            json!({"masses": [{"m": 3, "x": 0, "y": 0, "vx": 2, "vy": 5}, {"m": 1, "x": 5, "y": 2, "vx": 0, "vy": 0}], "g_on": true, "explode_at": 0.8, "start": 0}),
            json!({"masses": THREE(), "explode_at": 2, "explode_body": 2, "explode_angle": 0, "start": 0}),
        ] {
            let mut s = session(style);
            let mut a = args.clone();
            a["style"] = json!(style);
            run(&mut s, a);
            valid(&s);
            let lint = call(&mut s, "lint_scene", json!({})).unwrap();
            let iss = lint.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
            assert!(iss.is_empty(), "{style} {args}: {iss:#?}");
        }
    }
}

#[test]
fn flat_has_no_plate_and_2_5d_has() {
    let ids = |s: &Session| -> Vec<String> { s.scene()["objects"].as_array().unwrap().iter().filter_map(|o| o["id"].as_str().map(String::from)).collect() };
    let mut a = session("2.5d");
    run(&mut a, json!({"masses": THREE(), "start": 0}));
    let mut bs = session("flat");
    run(&mut bs, json!({"masses": THREE(), "style": "flat", "start": 0}));
    assert!(ids(&a).iter().any(|i| i.starts_with("plate_cm_arena")));
    assert!(!ids(&bs).iter().any(|i| i.contains("plate_cm_arena_")));
    assert!(bs.scene()["objects"].as_array().unwrap().iter().all(|o| o.get("style").is_none() || o["id"] == "world" || o["id"].as_str().is_some_and(|i| !i.starts_with("cm_"))));
}

/// The CAS agrees with the tool's numbers.
#[test]
fn cas_agrees_with_the_readouts() {
    use prayog_tools::tools::cas::run_cas;
    use prayog_tools::tools::legacy::CasArgs;
    let cas = |args: Value| {
        let a: CasArgs = serde_json::from_value(args.clone()).expect("args");
        run_cas(&a).unwrap_or_else(|e| panic!("{args}: {e}"))
    };
    let num = |expr: &str| -> f64 { cas(json!({"op": "evaluate", "expr": expr})).text.parse().unwrap_or_else(|_| panic!("{expr}")) };
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"masses": THREE(), "start": 0}));
    near(num("(1*0+2*6+3*2)/(1+2+3)"), f(&o, "x_cm"));
    near(num("(1*0+2*0+3*4)/(1+2+3)"), f(&o, "y_cm"));
    near(num("(1*1+2*2+3*(-1))/(1+2+3)"), f(&o, "vy_cm"));
    near(num("6*((1*1+2*2+3*(-1))/6)"), f(&o, "Py"));
    let r = cas(json!({"op": "equivalent", "expr": "y0 + v*t - g*t^2/2", "other": "(2*y0 + 2*v*t - g*t^2)/2"}));
    assert_eq!(r.data["equivalent"], json!(true));
}
