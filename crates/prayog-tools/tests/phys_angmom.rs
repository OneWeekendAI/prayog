//! `phys_angmom`: skater (L = I w conserved, w2 = I1 w1 / I2, KE = L^2 / 2I rises with KE2/KE1 = I1/I2, the exact turning angle),
//! inertia (parallel axis: rod end = ML^2/3 = ML^2/12 + M (L/2)^2; perpendicular axis for the disc: Iz = 2 Ix), data keys, errors,
//! scene validity, lint in both looks, no world scale behind the cards, CAS agreement.
use prayog_core::expr::Expr;
use prayog_core::Scene;
use prayog_tools::physics::angmom::{half_extent, i_cm, inertia, ke_of, omega2, parallel, plate_axes, Shape, Skater};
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
    call(s, "phys_angmom", args).unwrap_or_else(|e| panic!("phys_angmom failed: {e}"))
}
fn valid(s: &Session) {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9 * (1.0 + b.abs()), "{a} vs {b}");
}
fn near_s(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-4 * (1.0 + b.abs()), "{a} vs {b}");
}
fn f(o: &Outcome, key: &str) -> f64 {
    o.data[key].as_f64().unwrap_or_else(|| panic!("data.{key} missing: {}", o.data))
}
fn sk(i0: f64) -> Skater {
    Skater { i0, m: 2.0, r1: 0.8, r2: 0.2, w1: 2.0, t1: 3.0, tp: 2.0, t3: 1.0 }
}

#[test]
fn angular_momentum_is_conserved_across_the_run() {
    for i0 in [1.0, 0.0, 3.5] {
        let s = sk(i0);
        let l = s.l();
        near(l, inertia(i0, 2.0, 0.8) * 2.0);
        for i in 0..=600 {
            let t = s.total() * i as f64 / 600.0;
            near(s.i_at(t) * s.omega_at(t), l);
        }
        // the angle's derivative is w: I(t) * dtheta/dt = L (central difference)
        for t in [0.5, 2.9, 3.4, 4.0, 4.7, 5.3, 5.9] {
            let h = 1e-5;
            let w = (s.angle_at(t + h) - s.angle_at(t - h)) / (2.0 * h);
            assert!((s.i_at(t) * w - l).abs() < 1e-5 * l.abs(), "t={t}: {}", s.i_at(t) * w);
        }
    }
}

#[test]
fn final_spin_and_energy_follow_the_closed_forms() {
    let (i0, m, r1, r2, w1) = (1.0, 2.0, 0.8, 0.2, 2.0);
    let (i1, i2) = (i0 + 2.0 * m * r1 * r1, i0 + 2.0 * m * r2 * r2);
    near(omega2(i1, w1, i2), i1 * w1 / i2);
    let s = sk(i0);
    near(s.omega_at(s.total()), i1 * w1 / i2);
    let (ke1, ke2) = (ke_of(s.l(), i1), ke_of(s.l(), i2));
    near(ke2 / ke1, i1 / i2);
    near(ke1, 0.5 * i1 * w1 * w1);
    near(ke2, 0.5 * i2 * s.omega2() * s.omega2());
    // the angle: constant w1 in the first hold, constant w2 in the last
    near(s.angle_at(3.0), 6.0);
    near(s.angle_at(6.0) - s.angle_at(5.0), s.omega2());
    // the pull's angle matches a numeric integral of w
    let n = 200000;
    let h = 2.0 / n as f64;
    let sum: f64 = (0..n).map(|i| s.omega_at(3.0 + (i as f64 + 0.5) * h) * h).sum();
    near_s(s.angle_at(5.0) - s.angle_at(3.0), sum);
    let o = run(&mut session("2.5d"), json!({"m": 2, "i0": 1, "r1": 0.8, "r2": 0.2, "w1": 2}));
    near(f(&o, "I1"), i1);
    near(f(&o, "I2"), i2);
    near(f(&o, "w2"), i1 * w1 / i2);
    near(f(&o, "L_before"), f(&o, "L_after"));
    near(f(&o, "ke_ratio"), i1 / i2);
    near(f(&o, "work"), ke2 - ke1);
    assert!(f(&o, "work") > 0.0);
}

#[test]
fn the_drawn_masses_follow_the_physics() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"m": 2, "i0": 1, "r1": 0.8, "r2": 0.2, "w1": 2}));
    let tr = o.data["tracker"].as_str().unwrap().to_string();
    let mp = &o.data["map"];
    let g = |k: &str| mp[k].as_f64().unwrap();
    let obj = s.scene()["objects"].as_array().unwrap().iter().find(|x| x["id"] == "am_m1").cloned().unwrap();
    let at = |t: f64| -> (f64, f64) {
        let ev = |k: &str| Expr::parse(obj[k].as_str().unwrap()).unwrap().eval(&[(tr.as_str(), t)]).unwrap();
        (((ev("x") - g("cx")) * g("sx")) / g("k_px_per_m"), ((ev("y") - g("cy")) * g("sy")) / g("k_px_per_m"))
    };
    let k = Skater { i0: 1.0, m: 2.0, r1: 0.8, r2: 0.2, w1: 2.0, t1: f(&o, "t_hold1"), tp: f(&o, "t_pull"), t3: f(&o, "t_hold2") };
    for t in [0.0, 1.0, 3.0, 3.7, 4.4, 5.0, 5.6, f(&o, "t_end")] {
        let (x, y) = at(t);
        near_s((x * x + y * y).sqrt(), k.radius(t));
        let ang = k.angle_at(t);
        near_s(x, k.radius(t) * ang.cos());
        near_s(y, k.radius(t) * ang.sin());
    }
    near_s(f(&o, "angle_end"), k.angle_at(f(&o, "t_end")));
}

#[test]
fn parallel_axis_theorem_for_the_rod() {
    let (m, l) = (3.0, 2.0);
    let icm = i_cm(Shape::Rod, m, l, 0.0);
    near(icm, m * l * l / 12.0);
    near(parallel(icm, m, l / 2.0), m * l * l / 3.0);
    near(parallel(icm, m, l / 2.0), m * l * l / 12.0 + m * (l / 2.0) * (l / 2.0));
    near(half_extent(Shape::Rod, l), 1.0);
    let o = run(&mut session("2.5d"), json!({"mode": "inertia", "shape": "rod", "m": 3, "length": 2, "d": 0.5}));
    near(f(&o, "i_cm"), 1.0);
    near(f(&o, "i_d"), 1.0 + 3.0 * 0.25);
    near(f(&o, "i_end"), 4.0);
    near(f(&o, "i_end"), 3.0 * 4.0 / 3.0);
    assert_eq!(o.data["parallel_ok"], json!(true));
    // default d is the end
    let e = run(&mut session("2.5d"), json!({"mode": "inertia", "m": 3, "length": 2}));
    near(f(&e, "i_d"), 4.0);
    // other bodies about the centre
    near(i_cm(Shape::Disc, 2.0, 0.5, 0.0), 0.25);
    near(i_cm(Shape::Ring, 2.0, 0.5, 0.0), 0.5);
    near(i_cm(Shape::Sphere, 2.0, 0.5, 0.0), 0.2);
    near(i_cm(Shape::Rectangle, 12.0, 2.0, 1.0), 5.0);
}

#[test]
fn perpendicular_axis_theorem_for_flat_plates() {
    let (ix, iy, iz) = plate_axes(Shape::Disc, 4.0, 0.5, 0.0).unwrap();
    near(iz, ix + iy);
    near(iz, 2.0 * ix);
    near(iz, i_cm(Shape::Disc, 4.0, 0.5, 0.0));
    let (ix, iy, iz) = plate_axes(Shape::Rectangle, 6.0, 2.0, 1.0).unwrap();
    near(iz, ix + iy);
    near(iz, i_cm(Shape::Rectangle, 6.0, 2.0, 1.0));
    let (ix, iy, iz) = plate_axes(Shape::Ring, 1.0, 1.0, 0.0).unwrap();
    near(iz, ix + iy);
    assert!(plate_axes(Shape::Sphere, 1.0, 1.0, 0.0).is_none());
    assert!(plate_axes(Shape::Rod, 1.0, 1.0, 0.0).is_none());
    let o = run(&mut session("2.5d"), json!({"mode": "inertia", "shape": "disc", "m": 4, "radius": 0.5}));
    near(f(&o, "iz"), 2.0 * f(&o, "ix"));
    near(f(&o, "iz"), f(&o, "ix") + f(&o, "iy"));
    assert_eq!(o.data["perpendicular_ok"], json!(true));
    // off for the sphere, and when asked not to
    let sph = run(&mut session("2.5d"), json!({"mode": "inertia", "shape": "sphere", "m": 4, "radius": 0.5}));
    assert!(sph.data.get("iz").is_none());
    let off = run(&mut session("2.5d"), json!({"mode": "inertia", "shape": "disc", "m": 4, "radius": 0.5, "perpendicular": false}));
    assert!(off.data.get("iz").is_none());
}

#[test]
fn data_keys_are_present() {
    let o = run(&mut session("2.5d"), json!({}));
    for k in ["mode", "m", "i0", "r1", "r2", "w1", "w2", "I1", "I2", "L", "ke1", "ke2", "ke_ratio", "inertia_ratio", "work", "t_end", "tracker", "map", "start", "end"] {
        assert!(o.data.get(k).is_some_and(|v| !v.is_null()), "data.{k} missing: {}", o.data);
    }
    let o = run(&mut session("2.5d"), json!({"mode": "inertia", "shape": "rectangle"}));
    for k in ["shape", "i_cm", "i_d", "i_edge", "d", "ix", "iy", "iz", "tracker", "map", "start", "end"] {
        assert!(o.data.get(k).is_some_and(|v| !v.is_null()), "data.{k} missing: {}", o.data);
    }
}

#[test]
fn bad_input_is_refused() {
    let mut s = session("2.5d");
    for args in [
        json!({"mode": "spin"}),
        json!({"m": 0}),
        json!({"m": -1}),
        json!({"r1": 0}),
        json!({"r2": -1}),
        json!({"r1": 0.5, "r2": 0.5}),
        json!({"w1": 0}),
        json!({"i0": -1}),
        json!({"pull_time": 0}),
        json!({"duration": 0}),
        json!({"shape": "rod"}),
        json!({"d": 0.1}),
        json!({"mode": "inertia", "i0": 1}),
        json!({"mode": "inertia", "w1": 1}),
        json!({"mode": "inertia", "shape": "cube"}),
        json!({"mode": "inertia", "length": 0}),
        json!({"mode": "inertia", "radius": -1}),
        json!({"mode": "inertia", "shape": "rod", "perpendicular": true}),
        json!({"mode": "inertia", "shape": "disc", "d": 50}),
        json!({"rect": [1, 1, 3, 3]}),
        json!({"rect": [1, 1, 8, 8], "size": [5, 5]}),
        json!({"style": "bumpy"}),
        json!({"bogus": 1}),
    ] {
        assert!(call(&mut s, "phys_angmom", args.clone()).is_err(), "{args}");
    }
}

#[test]
fn scenes_validate_lint_clean_in_both_looks() {
    for style in ["2.5d", "flat"] {
        for args in [
            json!({"mode": "skater"}),
            json!({"mode": "skater", "m": 1, "i0": 0, "r1": 0.5, "r2": 1.0, "w1": -1.5, "fade_out": true}),
            json!({"mode": "inertia"}),
            json!({"mode": "inertia", "shape": "rod", "m": 3, "length": 2, "d": 0.5}),
            json!({"mode": "inertia", "shape": "disc", "radius": 0.5}),
            json!({"mode": "inertia", "shape": "ring", "radius": 0.5, "d": 0.2}),
            json!({"mode": "inertia", "shape": "sphere", "radius": 0.5}),
            json!({"mode": "inertia", "shape": "rectangle", "length": 2, "width": 1, "d": 0.4}),
        ] {
            let mut s = session(style);
            let mut a = args.clone();
            a["style"] = json!(style);
            run(&mut s, a);
            valid(&s);
            let lint = call(&mut s, "lint_scene", json!({})).unwrap();
            let iss = lint.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
            assert!(iss.is_empty(), "{style} {args}: {iss:#?}");
            let ids: Vec<String> = s.scene()["objects"].as_array().unwrap().iter().filter_map(|o| o["id"].as_str().map(String::from)).collect();
            assert!(!ids.iter().any(|i| i.starts_with("world_ft_") || i.starts_with("world_scale")), "{style}: world scale shown");
        }
    }
}

#[test]
fn flat_has_no_plate_and_2_5d_has() {
    let ids = |s: &Session| -> Vec<String> { s.scene()["objects"].as_array().unwrap().iter().filter_map(|o| o["id"].as_str().map(String::from)).collect() };
    let mut a = session("2.5d");
    run(&mut a, json!({}));
    let mut fl = session("flat");
    run(&mut fl, json!({"style": "flat"}));
    assert!(ids(&a).iter().any(|i| i.starts_with("plate_am_arena")));
    assert!(!ids(&fl).iter().any(|i| i.contains("plate_am_arena_")));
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
    let o = run(&mut session("2.5d"), json!({"m": 2, "i0": 1, "r1": 0.8, "r2": 0.2, "w1": 2}));
    near_s(num("(1+2*2*0.8^2)*2/(1+2*2*0.2^2)"), f(&o, "w2"));
    near_s(num("(1+2*2*0.8^2)*2"), f(&o, "L"));
    near_s(num("((1+2*2*0.8^2)*2)^2/(2*(1+2*2*0.2^2))"), f(&o, "ke2"));
    let r = cas(json!({"op": "equivalent", "expr": "m*L^2/12 + m*(L/2)^2", "other": "m*L^2/3"}));
    assert_eq!(r.data["equivalent"], json!(true));
    let r = cas(json!({"op": "equivalent", "expr": "(I1*w1)^2/(2*I2)/((I1*w1)^2/(2*I1))", "other": "I1/I2"}));
    assert_eq!(r.data["equivalent"], json!(true));
    let i = run(&mut session("2.5d"), json!({"mode": "inertia", "shape": "rod", "m": 3, "length": 2, "d": 0.5}));
    near_s(num("3*2^2/12+3*0.5^2"), f(&i, "i_d"));
}
