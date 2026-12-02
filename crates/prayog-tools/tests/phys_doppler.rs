//! `phys_doppler`: the Doppler formulas (source and observer moving), the drawn wavefronts being emitted from points
//! `vs / f0` apart, the readouts, the shock cone and the error paths.
use prayog_core::expr::Expr;
use prayog_core::Scene;
use prayog_tools::physics::doppler::doppler_freq;
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn session() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", json!({"x_min": 0, "x_max": 20, "y_min": -5, "y_max": 5, "start": 0})).unwrap();
    s
}
fn run(s: &mut Session, args: Value) -> Outcome {
    call(s, "phys_doppler", args).unwrap_or_else(|e| panic!("phys_doppler failed: {e}"))
}
fn valid(s: &Session) {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
}
fn obj<'a>(s: &'a Session, id: &str) -> Option<&'a Value> {
    s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == id)
}
fn eval(e: &Value, vars: &[(&str, f64)]) -> f64 {
    let src = e.as_str().map(str::to_string).unwrap_or_else(|| e.to_string());
    Expr::parse(&src).unwrap().eval(vars).unwrap()
}

#[test]
fn doppler_freq_known_values() {
    // source approaching: 440 * 340 / (340 - 34); receding: 440 * 340 / (340 + 34)
    assert!((doppler_freq(440.0, 340.0, 34.0, 0.0) - 440.0 * 340.0 / 306.0).abs() < 1e-9);
    assert!((doppler_freq(440.0, 340.0, 34.0, 0.0) - 488.888_888_888_9).abs() < 1e-6);
    assert!((doppler_freq(440.0, 340.0, -34.0, 0.0) - 400.0).abs() < 1e-9);
    // moving observer, still source: f0 (c + vo) / c
    assert!((doppler_freq(440.0, 340.0, 0.0, 17.0) - 462.0).abs() < 1e-9);
    assert!((doppler_freq(440.0, 340.0, 0.0, -17.0) - 418.0).abs() < 1e-9);
    // both moving
    assert!((doppler_freq(440.0, 340.0, 34.0, 17.0) - 440.0 * 357.0 / 306.0).abs() < 1e-9);
    // at rest nothing changes; no steady tone at or beyond Mach 1
    assert_eq!(doppler_freq(440.0, 340.0, 0.0, 0.0), 440.0);
    assert!(doppler_freq(440.0, 340.0, 340.0, 0.0).is_nan() && doppler_freq(440.0, 340.0, 400.0, 0.0).is_nan());
}

#[test]
fn tool_reports_the_front_and_behind_frequencies() {
    let mut s = session();
    let o = run(&mut s, json!({"f0": 440, "c": 340, "vs": 34, "start": 0}));
    assert!((o.data["f_front"].as_f64().unwrap() - 488.888889).abs() < 1e-5);
    assert!((o.data["f_behind"].as_f64().unwrap() - 400.0).abs() < 1e-9);
    assert!((o.data["mach"].as_f64().unwrap() - 0.1).abs() < 1e-9);
    // the readout texts are templates of the constant trackers and render the numbers
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    let end = o.data["end"].as_f64().unwrap();
    let items: Vec<Value> = prayog_core::frame(&sc, end).into_iter().map(|i| serde_json::to_value(i).unwrap()).collect();
    let text_of = |id: &str| items.iter().find(|i| i["id"] == id).map(|i| i.to_string()).unwrap_or_default();
    assert!(text_of("dop_read_front").contains("488.9 Hz"), "{}", text_of("dop_read_front"));
    assert!(text_of("dop_read_back").contains("400.0 Hz"), "{}", text_of("dop_read_back"));
    assert!(obj(&s, "dop_mach").is_none() && obj(&s, "dop_cone_up").is_none());
    // lint on a lighter picture (the 440 Hz one has 117 wavefronts and linting is slow in a debug build)
    let mut s = session();
    run(&mut s, json!({"f0": 80, "c": 340, "vs": 34, "start": 0}));
    let l = call(&mut s, "lint_scene", json!({})).unwrap();
    let iss = l.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
    assert!(!iss.iter().any(|i| i["code"] == "missing_units"), "{iss:#?}");
    valid(&s);
}

#[test]
fn wavefront_centres_are_spaced_by_vs_times_the_emission_period() {
    for (f0, c, vs) in [(440.0, 340.0, 34.0), (200.0, 340.0, 100.0), (300.0, 340.0, 612.0)] {
        let mut s = session();
        let o = run(&mut s, json!({"f0": f0, "c": c, "vs": vs, "start": 0}));
        let t_emit = 1.0 / f0;
        let n = o.data["wavefronts"].as_array().unwrap().len();
        assert!(n >= 4, "{n} wavefronts");
        // recover each centre from the drawn parametric circle: at T = te the radius is 0, so x(te, s) is the centre
        let mut cs = vec![];
        for k in 0..n {
            let w = obj(&s, &format!("dop_w{k}")).unwrap_or_else(|| panic!("no wavefront {k}"));
            let te = k as f64 * t_emit;
            // (cos = 0 at pi/2 and sin = 0 at 0 hide the sub-micron radius left by rounding te in the expression)
            cs.push([eval(&w["x"], &[("dop_t", te), ("s", std::f64::consts::FRAC_PI_2)]), eval(&w["y"], &[("dop_t", te), ("s", 0.0)])]);
            // radius c (T - te): half a period later the circle has radius c * T_emit / 2 about that centre
            let vars2 = [("dop_t", te + t_emit / 2.0), ("s", 0.0)];
            assert!((eval(&w["x"], &vars2) - cs[k][0] - c * t_emit / 2.0).abs() < 1e-3);
        }
        for k in 1..n {
            assert!((cs[k][0] - cs[k - 1][0] - vs * t_emit).abs() < 1e-5, "f0 {f0} vs {vs}: centres {k} apart by {}", cs[k][0] - cs[k - 1][0]);
            assert!((cs[k][1] - cs[0][1]).abs() < 1e-9);
        }
        // the moving source sits on the last emission point's line: x = x0 + vs T
        let src = obj(&s, "dop_source").unwrap();
        let x_at = |t: f64| eval(&src["x"], &[("dop_t", t)]);
        assert!(((x_at(1.0) - x_at(0.0)) - vs).abs() < 1e-5);
        assert!((x_at(0.0) - cs[0][0]).abs() < 1e-5, "wavefront 0 leaves the source's start");
        valid(&s);
    }
}

#[test]
fn supersonic_draws_the_shock_cone_and_mach_caption() {
    let mut s = session();
    let o = run(&mut s, json!({"f0": 300, "c": 340, "vs": 680, "start": 0}));
    assert_eq!(o.data["supersonic"], true);
    assert!((o.data["mach"].as_f64().unwrap() - 2.0).abs() < 1e-9);
    assert!(o.data["f_front"].is_null());
    assert!((o.data["f_behind"].as_f64().unwrap() - 300.0 * 340.0 / 1020.0).abs() < 1e-5);
    assert!(obj(&s, "dop_mach").unwrap()["text"].as_str().unwrap().starts_with("Mach {2:.2f}"));
    // the cone's half angle is asin(c / vs) = 30 degrees
    let up = obj(&s, "dop_cone_up").unwrap();
    let vars = [("dop_t", 0.0)];
    let (a, b) = ([eval(&up["from"][0], &vars), eval(&up["from"][1], &vars)], [eval(&up["to"][0], &vars), eval(&up["to"][1], &vars)]);
    let ang = ((b[1] - a[1]).abs()).atan2((a[0] - b[0]).abs()).to_degrees();
    assert!((ang - 30.0).abs() < 1e-4, "{ang}");
    assert!(obj(&s, "dop_cone_down").is_some());
    valid(&s);
    // no cone on request; vs = c has the caption but no front frequency; near-sonic stays a normal picture
    let mut s = session();
    run(&mut s, json!({"vs": 400, "cone": false, "start": 0}));
    assert!(obj(&s, "dop_cone_up").is_none() && obj(&s, "dop_mach").is_some());
    let mut s = session();
    let o = run(&mut s, json!({"vs": 340, "f0": 100, "start": 0}));
    assert!(o.data["f_front"].is_null() && obj(&s, "dop_mach").is_some());
    let mut s = session();
    let o = run(&mut s, json!({"vs": 320, "f0": 100, "start": 0}));
    assert!((o.data["f_front"].as_f64().unwrap() - 100.0 * 340.0 / 20.0).abs() < 1e-6 && obj(&s, "dop_mach").is_none());
    valid(&s);
}

#[test]
fn bad_input_errors() {
    let mut s = session();
    for args in [json!({"f0": 0}), json!({"c": -1}), json!({"vs": -5}), json!({"size": 0.9}), json!({"duration": 0}), json!({"y": 50}), json!({"f0": 5000})] {
        assert!(call(&mut s, "phys_doppler", args.clone()).is_err(), "{args}");
    }
    assert!(call(&mut s, "phys_doppler", json!({"world": "nope"})).is_err());
    assert!(obj(&s, "dop_source").is_none(), "nothing half-built is left behind");
    // at rest: circles only, centred on one point
    let mut s = session();
    let o = run(&mut s, json!({"vs": 0, "f0": 50, "start": 0}));
    let xs: Vec<f64> = o.data["wavefronts"].as_array().unwrap().iter().map(|w| w["centre"][0].as_f64().unwrap()).collect();
    assert!(xs.windows(2).all(|p| (p[1] - p[0]).abs() < 1e-9));
}

#[test]
fn labels_and_readouts_stay_clear_of_the_wavefronts() {
    // subsonic (f0 = 440 Hz, the default picture) and supersonic (vs = 1.5 c): no tool text may sit on a wavefront
    for args in [json!({"f0": 440, "c": 340, "vs": 34, "start": 0}), json!({"f0": 100, "c": 340, "vs": 510, "start": 0})] {
        let mut s = session();
        run(&mut s, args.clone());
        let l = call(&mut s, "lint_scene", json!({})).unwrap();
        let iss = l.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
        let bad: Vec<&Value> = iss.iter().filter(|i| i["code"] == "text_over_curve").collect();
        assert!(bad.is_empty(), "{args}: {bad:#?}");
    }
}
