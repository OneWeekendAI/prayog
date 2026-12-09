//! `phys_work`: closed forms (constant force, spring, work-energy, power), scene validity, lint in both looks, CAS agreement.
use prayog_core::Scene;
use prayog_tools::physics::work::{ke, p_avg_const_force, p_inst_const_force, simpson, speed_from_work, table, v_const_force, v_const_power, work_const, work_spring, x_const_power};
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
    call(s, "phys_work", args).unwrap_or_else(|e| panic!("phys_work failed: {e}"))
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

#[test]
fn constant_force_work_is_f_d_cos_phi() {
    near(work_const(10.0, 3.0, 0.0), 30.0);
    near(work_const(10.0, 3.0, 60.0), 15.0);
    near(work_const(10.0, 3.0, 90.0), 0.0);
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"F": 10, "distance": 3, "angle": 60, "m": 2, "start": 0}));
    near(f(&o, "W"), 15.0);
    near(f(&o, "W_closed"), 15.0);
}

#[test]
fn spring_work_is_k_x2_over_2_and_matches_the_numerical_integral() {
    for (k, x) in [(6.0, 4.0), (2.5, 1.2)] {
        near(simpson(&|u| k * u, 0.0, x, 40), work_spring(k, x));
    }
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"k": 6, "distance": 4, "m": 2, "start": 0}));
    near(f(&o, "W"), 48.0);
    near(f(&o, "W_closed"), 48.0);
    // a user formula for the same spring gives the same work
    let mut s2 = session("2.5d");
    let o2 = run(&mut s2, json!({"force": "6*x", "distance": 4, "m": 2, "start": 0}));
    near(f(&o2, "W"), 48.0);
    // and a non-polynomial one: integral of 3 sin(x) over 0..pi is 6
    let mut s3 = session("2.5d");
    let o3 = run(&mut s3, json!({"force": "3*sin(x)+0.001", "distance": std::f64::consts::PI, "m": 2, "start": 0}));
    assert!((f(&o3, "W") - (6.0 + 0.001 * std::f64::consts::PI)).abs() < 1e-6, "{}", f(&o3, "W"));
}

#[test]
fn work_energy_theorem_gives_the_speed() {
    near(speed_from_work(48.0, 2.0), 48f64.sqrt());
    near(ke(2.0, speed_from_work(48.0, 2.0)), 48.0);
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"k": 6, "distance": 4, "m": 2, "start": 0}));
    near(f(&o, "KE"), f(&o, "W_net"));
    near(f(&o, "v"), (2.0 * f(&o, "W") / 2.0).sqrt());
    // friction: W_net = W - mu m g d
    let o = run(&mut s, json!({"id": "w2", "F": 10, "distance": 3, "mu": 0.2, "m": 2, "start": 0}));
    near(f(&o, "W_friction"), 0.2 * 2.0 * 9.81 * 3.0);
    near(f(&o, "KE"), 30.0 - 0.2 * 2.0 * 9.81 * 3.0);
    near(f(&o, "v"), (2.0 * f(&o, "KE") / 2.0).sqrt());
}

#[test]
fn table_time_matches_constant_acceleration() {
    // F = 6 N, m = 2 kg: a = 3, x = 4 m at t = sqrt(2 x / a)
    let rows = table(&|_| 6.0, 0.0, 2.0, 4.0, 60);
    let last = rows[rows.len() - 1];
    assert!((last.t - (2.0f64 * 4.0 / 3.0).sqrt()).abs() < 1e-9, "{}", last.t);
    near(last.w, 24.0);
}

#[test]
fn power_is_f_v_and_average_is_half_for_constant_force() {
    let (fo, m, t) = (6.0, 2.0, 5.0);
    near(p_inst_const_force(fo, m, t), fo * v_const_force(fo, m, t));
    near(p_avg_const_force(fo, m, t), p_inst_const_force(fo, m, t) / 2.0);
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "power", "F": fo, "m": m, "t_end": t, "start": 0}));
    near(f(&o, "P_inst"), fo * f(&o, "v"));
    near(f(&o, "P_avg"), f(&o, "P_inst") / 2.0);
    near(f(&o, "P_inst"), fo * fo * t / m);
    near(f(&o, "P_avg"), fo * fo * t / (2.0 * m));
    near(f(&o, "P_avg"), f(&o, "W") / t);
}

#[test]
fn constant_power_speed_and_work() {
    let (p, m, t) = (30.0, 2.0, 4.0);
    near(v_const_power(p, m, t), (2.0 * p * t / m).sqrt());
    // substitute u = s^2 to remove the square-root singularity at 0: x = integral of 2 s v(s^2) ds
    near(x_const_power(p, m, t), simpson(&|s| 2.0 * s * v_const_power(p, m, s * s), 0.0, t.sqrt(), 40));
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "power", "P": p, "m": m, "t_end": t, "start": 0}));
    near(f(&o, "v"), (2.0 * p * t / m).sqrt());
    near(f(&o, "W"), p * t);
    near(f(&o, "KE"), p * t);
    near(f(&o, "P_avg"), p);
    near(f(&o, "P_inst"), p);
}

#[test]
fn bad_input_is_refused() {
    let mut s = session("2.5d");
    for args in [
        json!({"F": 5, "k": 2}),
        json!({"force": "3*y"}),
        json!({"F": 5, "mu": 0.8, "m": 2}),
        json!({"mode": "power", "F": 2, "P": 3}),
        json!({"mode": "power", "mu": 0.1}),
        json!({"mode": "wibble"}),
        json!({"F": 5, "angle": 30, "mu": 0.1}),
    ] {
        assert!(call(&mut s, "phys_work", args.clone()).is_err(), "{args}");
    }
}

#[test]
fn scenes_validate_lint_clean_in_both_looks() {
    for style in ["2.5d", "flat"] {
        for args in [
            json!({"start": 0}),
            json!({"k": 6, "distance": 4, "mu": 0.0, "start": 0, "fade_out": true}),
            json!({"F": 12, "distance": 3, "mu": 0.25, "m": 3, "start": 0}),
            json!({"force": "3+0.5*x^2", "distance": 3, "angle": 30, "start": 0}),
            json!({"force": "5*sin(x)+1", "distance": 3, "start": 0}),
            json!({"mode": "power", "F": 6, "start": 0}),
            json!({"mode": "power", "P": 30, "m": 2, "t_end": 4, "start": 0}),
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
    let o = run(&mut s, json!({"k": 6, "distance": 4, "m": 2, "start": 0}));
    near(num("6*4^2/2"), f(&o, "W"));
    near(num("sqrt(2*48/2)"), f(&o, "v"));
    let o = run(&mut s, json!({"id": "w2", "mode": "power", "F": 6, "m": 2, "t_end": 5, "start": 0}));
    near(num("6^2*5/2"), f(&o, "P_inst"));
    near(num("6^2*5/(2*2)"), f(&o, "P_avg"));
    let r = cas(json!({"op": "equivalent", "expr": "F^2*t/(2*m)", "other": "(F^2*t/m)/2"}));
    assert_eq!(r.data["equivalent"], json!(true));
}
