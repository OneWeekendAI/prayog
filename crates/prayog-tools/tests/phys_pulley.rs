//! `phys_pulley`: closed forms, scene validity, lint, both looks, CAS agreement.
use prayog_core::Scene;
use prayog_tools::physics::pulley::{atwood_a, atwood_t, table_a, table_t};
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
    call(s, "phys_pulley", args).unwrap_or_else(|e| panic!("phys_pulley failed: {e}"))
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
fn equal_masses_do_not_accelerate_and_tension_is_the_weight() {
    near(atwood_a(2.0, 2.0, 9.81), 0.0);
    near(atwood_t(2.0, 2.0, 9.81), 2.0 * 9.81);
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"m1": 2, "m2": 2, "start": 0}));
    valid(&s);
    near(f(&o, "a"), 0.0);
    near(f(&o, "tension"), 2.0 * 9.81);
}

#[test]
fn massless_m2_limit_is_free_fall_with_no_tension() {
    near(atwood_a(3.0, 0.0, 9.81), 9.81);
    near(atwood_t(3.0, 0.0, 9.81), 0.0);
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"m1": 3, "m2": 1e-9, "start": 0}));
    assert!((f(&o, "a") - 9.81).abs() < 1e-6 && f(&o, "tension") < 1e-6);
}

#[test]
fn atwood_closed_forms() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"m1": 3, "m2": 1, "start": 0}));
    near(f(&o, "a"), 2.0 * 9.81 / 4.0);
    near(f(&o, "tension"), 2.0 * 3.0 * 1.0 * 9.81 / 4.0);
    // m1 lighter: m1 rises (negative a), magnitude and tension unchanged by the swap
    let mut s2 = session("2.5d");
    let o2 = run(&mut s2, json!({"m1": 1, "m2": 3, "start": 0}));
    near(f(&o2, "a"), -f(&o, "a"));
    near(f(&o2, "tension"), f(&o, "tension"));
}

#[test]
fn table_with_friction() {
    // a = (m2 - mu m1) g / (m1 + m2), T = m1 (a + mu g)
    let (m1, m2, mu, g) = (3.0, 2.0, 0.2, 9.81);
    let a = (m2 - mu * m1) * g / (m1 + m2);
    near(table_a(m1, m2, mu, g), a);
    near(table_t(m1, m2, mu, g), m1 * (a + mu * g));
    near(table_t(m1, m2, mu, g), m2 * (g - a));
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "table", "m1": 3, "m2": 2, "mu": 0.2, "start": 0}));
    valid(&s);
    near(f(&o, "a"), a);
    near(f(&o, "tension"), m1 * (a + mu * g));
    // frictionless: a = m2 g / (m1 + m2)
    near(table_a(3.0, 2.0, 0.0, 9.81), 2.0 * 9.81 / 5.0);
}

#[test]
fn table_sticks_when_friction_wins() {
    near(table_a(5.0, 1.0, 0.5, 9.81), 0.0);
    near(table_t(5.0, 1.0, 0.5, 9.81), 9.81); // at rest T = m2 g
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "table", "m1": 5, "m2": 1, "mu": 0.5, "start": 0}));
    valid(&s);
    near(f(&o, "a"), 0.0);
    near(f(&o, "tension"), 9.81);
}

#[test]
fn motion_stays_in_the_travel_limit() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"m1": 3, "m2": 1, "travel": 1.5, "start": 0}));
    assert!(f(&o, "distance") <= 1.5 + 1e-9);
    near(f(&o, "distance"), 0.5 * f(&o, "a_abs") * f(&o, "stop_time").powi(2));
}

#[test]
fn scenes_validate_lint_clean_in_both_looks() {
    for style in ["2.5d", "flat"] {
        for args in [
            json!({"start": 0}),
            json!({"m1": 1, "m2": 3, "start": 0, "fade_out": true}),
            json!({"m1": 2, "m2": 2, "start": 0}),
            json!({"mode": "table", "start": 0}),
            json!({"mode": "table", "m1": 3, "m2": 2, "mu": 0.2, "start": 0, "fade_out": true}),
            json!({"mode": "table", "m1": 5, "m2": 1, "mu": 0.5, "start": 0}),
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
        json!({"mode": "ramp"}),
        json!({"m1": 0}),
        json!({"m2": -1}),
        json!({"g": 0}),
        json!({"travel": 0}),
        json!({"mu": 0.3}),
        json!({"mode": "table", "mu": -0.1}),
        json!({"rect": [-1, 0, 5, 5]}),
        json!({"rect": [1, 1, 5, 5], "size": [1, 1]}),
        json!({"duration": 0}),
    ] {
        assert!(call(&mut s, "phys_pulley", bad.clone()).is_err(), "{bad}");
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
    let o = run(&mut s, json!({"m1": 3, "m2": 1, "start": 0}));
    near(num("(3-1)*9.81/(3+1)"), f(&o, "a"));
    near(num("2*3*1*9.81/(3+1)"), f(&o, "tension"));
    let mut s2 = session("2.5d");
    let o2 = run(&mut s2, json!({"mode": "table", "m1": 3, "m2": 2, "mu": 0.2, "start": 0}));
    near(num("(2*9.81-0.2*3*9.81)/(3+2)"), f(&o2, "a"));
    near(num("3*((2*9.81-0.2*3*9.81)/(3+2)+0.2*9.81)"), f(&o2, "tension"));
    // T = m2 (g - a) is the same number, from the hanging mass's side
    near(num("2*(9.81-(2*9.81-0.2*3*9.81)/(3+2))"), f(&o2, "tension"));
    let r = cas(json!({"op": "equivalent", "expr": "2*m1*m2*g/(m1+m2)", "other": "m1*(g-(m1-m2)*g/(m1+m2))"}));
    assert_eq!(r.data["equivalent"], json!(true));
}

#[test]
fn card_laid_figure_shows_no_world_axes_or_scale_bar() {
    for style in ["2.5d", "flat"] {
        let mut s = session(style);
        run(&mut s, json!({"m1": 3, "m2": 1, "start": 0}));
        let objs = s.scene()["objects"].as_array().unwrap().clone();
        assert!(!objs.iter().any(|o| o["id"].as_str().is_some_and(|i| i.starts_with("world_scale") || i == "world_xlab" || i == "world_ylab")), "{style}: scale bar or axis titles remain");
        let w = objs.iter().find(|o| o["id"] == "world").unwrap();
        assert_eq!(w["show_x_axis"], json!(false));
        assert_eq!(w["show_y_axis"], json!(false));
    }
}
