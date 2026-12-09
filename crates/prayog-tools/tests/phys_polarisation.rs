//! `phys_polarisation`: Malus values (0, 30, 45, 60, 90 degrees), I0/2 after the first polariser, three polarisers give I0/8
//! (crossed pair gives 0), Brewster tan(theta_B) = n2/n1 (56.31 for glass, 53.13 for n = 4/3), theta_B + theta_r = 90,
//! Rp(theta_B) = 0, error cases, scene validity, lint in both looks, no world scale, CAS agreement.
use prayog_core::Scene;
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
    call(s, "phys_polarisation", args).unwrap_or_else(|e| panic!("phys_polarisation failed: {e}"))
}
fn f(o: &Outcome, key: &str) -> f64 {
    o.data[key].as_f64().unwrap_or_else(|| panic!("data.{key} missing: {}", o.data))
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9 * (1.0 + b.abs()), "{a} vs {b}");
}

#[test]
fn malus_values_and_half_after_the_first_polariser() {
    for (deg, want) in [(0.0, 1.0), (30.0, 0.75), (45.0, 0.5), (60.0, 0.25), (90.0, 0.0)] {
        let o = run(&mut session("2.5d"), json!({"mode": "malus", "theta_deg": deg}));
        near(f(&o, "i1_over_i0"), 0.5);
        near(f(&o, "i_last_over_i0"), 0.5 * want);
    }
}

#[test]
fn three_polarisers_give_an_eighth_and_crossed_two_give_nothing() {
    let o = run(&mut session("2.5d"), json!({"mode": "third"}));
    let v: Vec<f64> = o.data["intensities_over_i0"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
    near(v[0], 0.5);
    near(v[1], 0.25);
    near(v[2], 0.125);
    let o = run(&mut session("2.5d"), json!({"mode": "third", "angles": [0, 90]}));
    assert!(f(&o, "i_last_over_i0").abs() < 1e-12);
    let o = run(&mut session("2.5d"), json!({"mode": "third", "angles": [10, 100, 10]}));
    near(f(&o, "i_last_over_i0"), 0.5 * 0.0 + 0.0);
}

#[test]
fn brewster_angle_right_angle_and_rp_zero() {
    let o = run(&mut session("2.5d"), json!({"mode": "brewster"}));
    assert!((f(&o, "brewster_deg") - 56.309_932).abs() < 1e-5);
    near(f(&o, "brewster_deg") + f(&o, "refraction_deg"), 90.0);
    assert!(f(&o, "rp_at_brewster").abs() < 1e-12 && f(&o, "rs_at_brewster") > 0.1);
    let o = run(&mut session("2.5d"), json!({"mode": "brewster", "n2": 1.3333333333}));
    assert!((f(&o, "brewster_deg") - 53.13).abs() < 1e-3);
    let o = run(&mut session("2.5d"), json!({"mode": "brewster", "n1": 1.5, "n2": 1.0}));
    near(f(&o, "brewster_deg") + f(&o, "refraction_deg"), 90.0);
}

#[test]
fn errors() {
    let mut s = session("2.5d");
    for args in [
        json!({"mode": "x"}),
        json!({"theta_deg": -1}),
        json!({"theta_deg": 181}),
        json!({"theta_deg": 30, "n2": 1.5}),
        json!({"mode": "malus", "angles": [0, 45]}),
        json!({"mode": "third", "theta_deg": 30}),
        json!({"mode": "third", "angles": [0]}),
        json!({"mode": "third", "angles": [0, 1, 2, 3]}),
        json!({"mode": "third", "angles": [0, 400]}),
        json!({"mode": "brewster", "n2": 0.5}),
        json!({"mode": "brewster", "n1": 4}),
        json!({"mode": "brewster", "theta_deg": 20}),
        json!({"size": [4, 3]}),
        json!({"rect": [0, 0, 1, 1], "size": [8, 5]}),
    ] {
        assert!(call(&mut s, "phys_polarisation", args.clone()).is_err(), "{args}");
    }
}

#[test]
fn scenes_validate_lint_clean_in_both_looks() {
    for style in ["2.5d", "flat"] {
        for args in [
            json!({"mode": "malus"}),
            json!({"mode": "malus", "theta_deg": 90, "fade_out": true}),
            json!({"mode": "malus", "theta_deg": 0}),
            json!({"mode": "third"}),
            json!({"mode": "third", "angles": [20, 80]}),
            json!({"mode": "third", "angles": [0, 30, 60]}),
            json!({"mode": "brewster"}),
            json!({"mode": "brewster", "n1": 1.5, "n2": 1.0}),
            json!({"mode": "brewster", "n1": 1.0, "n2": 1.0}),
        ] {
            let mut s = session(style);
            let mut a = args.clone();
            a["style"] = json!(style);
            run(&mut s, a);
            let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
            assert!(sc.validate().is_empty(), "{:?}", sc.validate());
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
    assert!(ids(&a).iter().any(|i| i.starts_with("plate_pl_fig")));
    assert!(!ids(&fl).iter().any(|i| i.contains("plate_pl_fig_")));
}

#[test]
fn cas_agrees_with_the_readouts() {
    use prayog_tools::tools::cas::run_cas;
    use prayog_tools::tools::legacy::CasArgs;
    let cas = |args: Value| {
        let a: CasArgs = serde_json::from_value(args.clone()).expect("args");
        run_cas(&a).unwrap_or_else(|e| panic!("{args}: {e}"))
    };
    let num = |expr: &str| -> f64 { cas(json!({"op": "evaluate", "expr": expr})).text.parse().unwrap_or_else(|_| panic!("{expr}")) };
    let o = run(&mut session("2.5d"), json!({"mode": "malus", "theta_deg": 30}));
    assert!((num("0.5*cos(30*pi/180)^2") - f(&o, "i_last_over_i0")).abs() < 1e-6);
    let o = run(&mut session("2.5d"), json!({"mode": "brewster"}));
    assert!((num("atan(1.5)*180/pi") - f(&o, "brewster_deg")).abs() < 1e-6);
    let r = cas(json!({"op": "equivalent", "expr": "1/2*cos(x)^2*cos(pi/2-x)^2", "other": "sin(2*x)^2/8"}));
    assert_eq!(r.data["equivalent"], json!(true));
}
