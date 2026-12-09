//! `phys_vcircle`: closed forms, regimes, scene validity, lint, both looks, CAS agreement.
use prayog_core::Scene;
use prayog_tools::physics::vcircle::{regime, slack_angle, t_bottom, t_top, table, tension, v2, v_bottom_min, v_top2, v_top_min, vb_from_vtop, Regime};
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

const G: f64 = 9.81;

fn session(style: &str) -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", json!({"x_min": 0, "x_max": 16, "y_min": 0, "y_max": 9, "style": style, "start": 0})).unwrap();
    s
}
fn run(s: &mut Session, args: Value) -> Outcome {
    call(s, "phys_vcircle", args).unwrap_or_else(|e| panic!("phys_vcircle failed: {e}"))
}
fn valid(s: &Session) {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
}
fn f(o: &Outcome, key: &str) -> f64 {
    o.data[key].as_f64().unwrap_or_else(|| panic!("data.{key} missing: {}", o.data))
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} vs {b}");
}

#[test]
fn minimum_top_speed_gives_zero_tension_at_the_top() {
    for (m, r) in [(0.5, 1.0), (2.0, 0.7), (1.0, 3.0)] {
        let vt = v_top_min(G, r);
        near(vt, (G * r).sqrt());
        near(t_top(m, vt, G, r), 0.0);
        // and the bottom speed sqrt(5 g R) gives exactly that top speed
        near(v_top2(v_bottom_min(G, r), G, r).sqrt(), vt);
        near(vb_from_vtop(vt, G, r), v_bottom_min(G, r));
        near(tension(m, v_bottom_min(G, r), G, r, std::f64::consts::PI), 0.0);
    }
}

#[test]
fn tension_at_bottom_and_energy_conservation() {
    let (m, r, vb) = (0.5, 1.2, 8.0);
    near(t_bottom(m, vb, G, r), m * vb * vb / r + m * G);
    near(tension(m, vb, G, r, 0.0), t_bottom(m, vb, G, r));
    for th in [0.0, 0.7, 1.9, 3.1] {
        let v = v2(vb, G, r, th).sqrt();
        // KE + PE (height measured from the bottom) is constant
        let e = 0.5 * m * v * v + m * G * r * (1.0 - f64::cos(th));
        near(e, 0.5 * m * vb * vb);
    }
}

#[test]
fn rk4_table_conserves_energy_and_ends_at_the_right_place() {
    let (r, vb) = (1.0, 8.0);
    let tab = table(vb, G, r, 72);
    assert_eq!(tab.len(), 73);
    near(tab[72].1, std::f64::consts::TAU);
    // time to go round by energy: integral of R dtheta / v, midpoint rule
    let k = 20000;
    let mut t = 0.0;
    for i in 0..k {
        let th = std::f64::consts::TAU * (i as f64 + 0.5) / k as f64;
        t += r * (std::f64::consts::TAU / k as f64) / v2(vb, G, r, th).sqrt();
    }
    assert!((tab[72].0 - t).abs() < 1e-3, "{} vs {t}", tab[72].0);
    // slack: the table stops at the slack angle
    let vs = 6.0;
    let ts = table(vs, G, r, 72);
    assert!((ts[72].1 - slack_angle(vs, G, r)).abs() < 1e-9);
}

#[test]
fn branches() {
    let r = 1.0;
    assert_eq!(regime(v_bottom_min(G, r), G, r), Regime::Loop);
    assert_eq!(regime(v_bottom_min(G, r) + 0.5, G, r), Regime::Loop);
    assert_eq!(regime(6.0, G, r), Regime::Slack);
    assert_eq!(regime((2.0 * G * r).sqrt(), G, r), Regime::Pendulum);
    assert_eq!(regime(3.0, G, r), Regime::Pendulum);
    // slack angle: T = 0 there
    let th = slack_angle(6.0, G, r);
    assert!(th > std::f64::consts::FRAC_PI_2 && th < std::f64::consts::PI);
    near(tension(1.0, 6.0, G, r, th), 0.0);

    let mut s = session("2.5d");
    let o = run(&mut s, json!({"R": 1, "v_bottom": 8, "start": 0}));
    valid(&s);
    assert_eq!(o.data["regime"], json!("loop"));
    near(f(&o, "T_top"), 0.5 * (64.0 - 4.0 * G) / 1.0 - 0.5 * G);
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"R": 1, "v_bottom": 6, "start": 0}));
    valid(&s);
    assert_eq!(o.data["regime"], json!("slack"));
    near(f(&o, "slack_angle"), ((2.0 - 36.0 / G) / 3.0f64).acos());
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"R": 1, "v_bottom": 3, "start": 0}));
    valid(&s);
    assert_eq!(o.data["regime"], json!("pendulum"));
    assert!(o.data["v_top"].is_null() && o.data["slack_angle"].is_null());
}

#[test]
fn minimum_speed_inputs_agree_through_the_tool() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"m": 2, "R": 0.8, "v_bottom": (5.0 * G * 0.8f64).sqrt(), "start": 0}));
    near(f(&o, "v_top"), (G * 0.8f64).sqrt());
    assert!(f(&o, "T_top").abs() < 1e-9);
    assert_eq!(o.data["regime"], json!("loop"));
    near(f(&o, "T_bottom"), 6.0 * 2.0 * G); // T_bottom = 6 m g at the minimum
    let mut s2 = session("2.5d");
    let o2 = run(&mut s2, json!({"m": 2, "R": 0.8, "v_top": (G * 0.8f64).sqrt(), "start": 0}));
    near(f(&o2, "v_bottom"), f(&o, "v_bottom"));
    assert!(f(&o2, "T_top").abs() < 1e-9);
}

#[test]
fn scenes_validate_lint_clean_in_both_looks() {
    for style in ["2.5d", "flat"] {
        for args in [
            json!({"start": 0}),
            json!({"v_bottom": 6, "start": 0, "fade_out": true}),
            json!({"v_bottom": 3, "start": 0}),
            json!({"R": 1.5, "m": 2, "v_top": 5, "start": 0}),
            json!({"v_bottom": 7.0, "start": 0}),
            json!({"m": 0.5, "R": 1, "v_bottom": 8, "start": 0}),
            json!({"m": 0.5, "R": 1, "v_bottom": 6.5, "start": 0}),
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
fn bad_input_errors() {
    let mut s = session("2.5d");
    for bad in [
        json!({"m": 0}),
        json!({"R": -1}),
        json!({"g": 0}),
        json!({"v_bottom": 0}),
        json!({"v_top": -1}),
        json!({"v_bottom": 8, "v_top": 4}),
        json!({"rect": [-1, 0, 5, 5]}),
        json!({"rect": [1, 1, 5, 5], "size": [1, 1]}),
        json!({"duration": 0}),
    ] {
        assert!(call(&mut s, "phys_vcircle", bad.clone()).is_err(), "{bad}");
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
    let o = run(&mut s, json!({"m": 0.5, "R": 1, "v_bottom": 8, "start": 0}));
    near(num("0.5*8^2/1+0.5*9.81"), f(&o, "T_bottom"));
    near(num("sqrt(8^2-4*9.81*1)"), f(&o, "v_top"));
    near(num("0.5*(8^2-4*9.81*1)/1-0.5*9.81"), f(&o, "T_top"));
    near(num("sqrt(9.81*1)"), f(&o, "v_top_min"));
    near(num("sqrt(5*9.81*1)"), f(&o, "v_bottom_min"));
    let mut s2 = session("2.5d");
    let o2 = run(&mut s2, json!({"R": 1, "v_bottom": 6, "start": 0}));
    near(num("acos((2-6^2/(9.81*1))/3)"), f(&o2, "slack_angle"));
    // T = 0 at the slack angle: T/m = v^2/R + g cos(th) with v^2 = vb^2 - 2 g R (1 - cos th)
    let r = cas(json!({"op": "equivalent", "expr": "(v^2 - 2*g*R*(1-c))/R + g*c", "other": "v^2/R + g*(3*c-2)"}));
    assert_eq!(r.data["equivalent"], json!(true));
}
