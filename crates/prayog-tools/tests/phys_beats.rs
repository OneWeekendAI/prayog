//! `phys_beats`: closed forms (f_beat = |f1 - f2|, beat period, f_avg, the envelope 2A|cos(pi (f1 - f2) t)|, sum peak 2A),
//! the drawn traces against the physics, data keys, errors, scene validity, lint in both looks, no world scale behind the cards.
use prayog_core::Scene;
use prayog_tools::physics::beats::{beat_period, envelope, f_avg, f_beat, sum, wave};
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
    call(s, "phys_beats", args).unwrap_or_else(|e| panic!("phys_beats failed: {e}"))
}
fn valid(s: &Session) {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9 * (1.0 + b.abs()), "{a} vs {b}");
}
fn f(o: &Outcome, key: &str) -> f64 {
    o.data[key].as_f64().unwrap_or_else(|| panic!("data.{key} missing: {}", o.data))
}

#[test]
fn closed_form_beat_numbers() {
    near(f_beat(10.0, 12.0), 2.0);
    near(f_beat(12.0, 10.0), 2.0);
    near(beat_period(10.0, 11.0), 1.0);
    near(f_avg(10.0, 11.0), 10.5);
    let o = run(&mut session("2.5d"), json!({"f1": 44, "f2": 48, "amp": 1.5}));
    near(f(&o, "f_beat"), 4.0);
    near(f(&o, "beat_period"), 0.25);
    near(f(&o, "f_avg"), 46.0);
    near(f(&o, "peak_amplitude"), 3.0);
    near(f(&o, "window"), 0.5);
}

#[test]
fn envelope_at_known_times_and_sum_peak() {
    // f1 = 10, f2 = 12, A = 1.5: envelope 3 at t = 0, 0.5; 0 at 0.25
    near(envelope(1.5, 10.0, 12.0, 0.0), 3.0);
    near(envelope(1.5, 10.0, 12.0, 0.25), 0.0);
    near(envelope(1.5, 10.0, 12.0, 0.125), 3.0 * (std::f64::consts::PI / 4.0).cos());
    near(envelope(2.0, 10.5, 12.0, 0.1), 4.0 * (0.15 * std::f64::consts::PI).cos());
    near(wave(1.5, 10.0, 0.0) + wave(1.5, 12.0, 0.0), 3.0);
    let mut peak = 0.0f64;
    for i in 0..=8000 {
        let t = 1.0 * i as f64 / 8000.0;
        peak = peak.max(sum(1.5, 10.0, 12.0, t).abs());
    }
    assert!((peak - 3.0).abs() < 1e-3, "{peak}");
    let o = run(&mut session("2.5d"), json!({"f1": 10, "f2": 12, "amp": 1.5}));
    assert!((f(&o, "sum_max_sampled") - 3.0).abs() < 0.05, "{}", f(&o, "sum_max_sampled"));
    assert!(f(&o, "sum_max_sampled") <= 3.0 + 1e-12);
}

#[test]
fn drawn_sum_and_envelope_follow_the_physics() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"f1": 10, "f2": 11, "amp": 1}));
    let m = &o.data["map"]["trace_card"];
    let (x0, x1, ap) = (m["x0"].as_f64().unwrap(), m["x1"].as_f64().unwrap(), m["amp_px"].as_f64().unwrap());
    let sy = o.data["map"]["sy"].as_f64().unwrap();
    let c3 = m["centres_y"][2].as_f64().unwrap();
    let tw = f(&o, "window");
    let objs = s.scene()["objects"].as_array().unwrap().clone();
    let pts = |id: &str| -> Vec<(f64, f64)> {
        let ob = objs.iter().find(|x| x["id"] == id).unwrap_or_else(|| panic!("{id}"));
        ob["points"].as_array().unwrap().iter().map(|p| {
            let g = |k: usize| p[k].as_str().map(|t| t.parse::<f64>().unwrap()).or_else(|| p[k].as_f64()).unwrap();
            (g(0), g(1))
        }).collect()
    };
    for (xp, yp) in pts("bt_sum").into_iter().step_by(7) {
        let t = (xp - x0) / (x1 - x0) * tw;
        near_t(((yp - c3) * sy) / ap, sum(1.0, 10.0, 11.0, t));
    }
    for (xp, yp) in pts("bt_env_up").into_iter().step_by(7) {
        let t = (xp - x0) / (x1 - x0) * tw;
        near_t(((yp - c3) * sy) / ap, envelope(1.0, 10.0, 11.0, t));
    }
}
fn near_t(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-4, "{a} vs {b}");
}

#[test]
fn data_keys_are_present() {
    let o = run(&mut session("2.5d"), json!({}));
    for k in ["f1", "f2", "amp", "f_beat", "beat_period", "f_avg", "peak_amplitude", "sum_max_sampled", "window", "tracker", "map", "start", "end"] {
        assert!(o.data.get(k).is_some_and(|v| !v.is_null()), "data.{k} missing: {}", o.data);
    }
    let st = run(&mut session("2.5d"), json!({"animate": false}));
    assert!(st.data.get("tracker").is_none());
}

#[test]
fn bad_input_is_refused() {
    let mut s = session("2.5d");
    let eq = call(&mut s, "phys_beats", json!({"f1": 10, "f2": 10})).unwrap_err().to_string();
    assert!(eq.contains("must differ") && eq.contains("no beats"), "{eq}");
    for args in [
        json!({"f1": 0}),
        json!({"f2": -3}),
        json!({"amp": 0}),
        json!({"amp": -1}),
        json!({"duration": 0}),
        json!({"f1": 10, "f2": 11, "duration": 0.5}),
        json!({"f1": 400, "f2": 401, "duration": 1}),
        json!({"sweep_time": 0}),
        json!({"rect": [1, 1, 3, 3]}),
        json!({"rect": [1, 1, 12, 8], "size": [5, 5]}),
        json!({"style": "bumpy"}),
        json!({"bogus": 1}),
    ] {
        assert!(call(&mut s, "phys_beats", args.clone()).is_err(), "{args}");
    }
}

#[test]
fn scenes_validate_lint_clean_in_both_looks() {
    for style in ["2.5d", "flat"] {
        for args in [
            json!({}),
            json!({"f1": 10, "f2": 11}),
            json!({"f1": 44, "f2": 48, "amp": 0.5}),
            json!({"f1": 5, "f2": 3, "duration": 3, "animate": false}),
            json!({"f1": 10, "f2": 12, "fade_out": true}),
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
    assert!(ids(&a).iter().any(|i| i.starts_with("plate_bt_traces")));
    assert!(!ids(&fl).iter().any(|i| i.contains("plate_bt_traces_")));
}
