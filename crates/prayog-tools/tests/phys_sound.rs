//! `phys_sound`: closed forms (open f_n = n v / 2L, closed f_n = n v / 4L with odd n only, node and antinode counts and positions,
//! beta = 10 log10(I / I0), +3.01 dB for double intensity, -6.02 dB for double distance), data keys, errors, scene validity, lint
//! in both looks, no world scale behind the cards.
use prayog_core::Scene;
use prayog_tools::physics::sound::{antinodes, f_n, intensity_at, level_db, level_change, nodes, Pipe};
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
    call(s, "phys_sound", args).unwrap_or_else(|e| panic!("phys_sound failed: {e}"))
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
fn closed_form_pipe_frequencies() {
    near(f_n(Pipe::Open, 1, 0.5, 343.0), 343.0);
    near(f_n(Pipe::Open, 2, 0.5, 343.0), 686.0);
    near(f_n(Pipe::Closed, 1, 0.5, 343.0), 171.5);
    near(f_n(Pipe::Closed, 3, 0.5, 343.0), 514.5);
    let o = run(&mut session("2.5d"), json!({"kind": "open", "l": 0.5, "show": [1, 2, 3]}));
    let h = o.data["harmonics"].as_array().unwrap();
    for (row, n) in h.iter().zip([1.0, 2.0, 3.0]) {
        near(row["f_hz"].as_f64().unwrap(), n * 343.0 / (2.0 * 0.5));
    }
    let o = run(&mut session("2.5d"), json!({"kind": "closed", "l": 0.5, "v": 340, "show": [1, 3, 5]}));
    for (row, n) in o.data["harmonics"].as_array().unwrap().iter().zip([1.0, 3.0, 5.0]) {
        near(row["f_hz"].as_f64().unwrap(), n * 340.0 / (4.0 * 0.5));
    }
}

#[test]
fn closed_pipe_rejects_even_harmonics() {
    let mut s = session("2.5d");
    for args in [json!({"kind": "closed", "n": 2}), json!({"kind": "closed", "show": [1, 4]})] {
        let e = call(&mut s, "phys_sound", args.clone()).unwrap_err().to_string();
        assert!(e.contains("odd harmonics"), "{args}: {e}");
    }
    assert!(call(&mut s, "phys_sound", json!({"kind": "open", "n": 2})).is_ok());
}

#[test]
fn node_and_antinode_counts_in_data_and_drawing() {
    for (kind, n, nn, na) in [("open", 3u32, 3usize, 4usize), ("open", 1, 1, 2), ("closed", 3, 2, 2), ("closed", 5, 3, 3)] {
        let mut s = session("2.5d");
        let o = run(&mut s, json!({"kind": kind, "n": n, "l": 2}));
        let row = &o.data["harmonics"][0];
        assert_eq!(row["nodes_m"].as_array().unwrap().len(), nn, "{kind} {n}");
        assert_eq!(row["antinodes_m"].as_array().unwrap().len(), na, "{kind} {n}");
        let ids: Vec<String> = s.scene()["objects"].as_array().unwrap().iter().filter_map(|x| x["id"].as_str().map(String::from)).collect();
        let tag = format!("snd_h{n}_");
        assert_eq!(ids.iter().filter(|i| i.starts_with(&tag) && i.ends_with("_lbl") && i[tag.len()..].starts_with('n')).count(), nn);
        assert_eq!(ids.iter().filter(|i| i.starts_with(&tag) && i.ends_with("_lbl") && i[tag.len()..].starts_with('a')).count(), na);
    }
    // positions: closed n = 3, L = 3: nodes 0 and 2, antinodes 1 and 3; open n = 2, L = 1: nodes 0.25, 0.75, antinodes 0, 0.5, 1
    assert_eq!(nodes(Pipe::Closed, 3, 3.0), vec![0.0, 2.0]);
    assert_eq!(antinodes(Pipe::Closed, 3, 3.0), vec![1.0, 3.0]);
    assert_eq!(nodes(Pipe::Open, 2, 1.0), vec![0.25, 0.75]);
    assert_eq!(antinodes(Pipe::Open, 2, 1.0), vec![0.0, 0.5, 1.0]);
}

#[test]
fn decibel_closed_forms() {
    near(level_db(1e-6), 60.0);
    assert!((level_db(2e-6) - level_db(1e-6) - 3.0103).abs() < 1e-4);
    assert!((level_change(1.0, 2.0) + 6.0206).abs() < 1e-4);
    near(level_db(intensity_at(1e-6, 1.0, 10.0)), 40.0);
    let o = run(&mut session("2.5d"), json!({"mode": "intensity", "intensity_w_m2": 1e-6, "r": 1, "r2": 2}));
    near(f(&o, "level1_db"), 60.0);
    near(f(&o, "level_change_db"), -20.0 * 2f64.log10());
    near(f(&o, "i2"), 0.25e-6);
    assert!((f(&o, "level2_db") - 53.9794).abs() < 1e-3);
    let o = run(&mut session("2.5d"), json!({"mode": "intensity", "level_db": 80, "r": 2, "r2": 20}));
    near(f(&o, "i1"), 1e-4);
    near(f(&o, "level2_db"), 60.0);
}

#[test]
fn data_keys_are_present() {
    let o = run(&mut session("2.5d"), json!({}));
    for k in ["kind", "l", "v", "harmonics", "tube_x", "map", "start", "end"] {
        assert!(o.data.get(k).is_some_and(|v| !v.is_null()), "data.{k} missing: {}", o.data);
    }
    let o = run(&mut session("2.5d"), json!({"mode": "intensity"}));
    for k in ["r1", "r2", "i1", "i2", "level1_db", "level2_db", "level_change_db", "map", "start", "end"] {
        assert!(o.data.get(k).is_some_and(|v| !v.is_null()), "data.{k} missing: {}", o.data);
    }
}

#[test]
fn bad_input_is_refused() {
    let mut s = session("2.5d");
    for args in [
        json!({"mode": "echo"}),
        json!({"kind": "half"}),
        json!({"l": 0}),
        json!({"v": -1}),
        json!({"n": 0}),
        json!({"n": 13}),
        json!({"n": 2, "show": [1]}),
        json!({"show": []}),
        json!({"show": [1, 2, 3, 4]}),
        json!({"mode": "intensity", "intensity_w_m2": 1e-6, "level_db": 60}),
        json!({"mode": "intensity", "intensity_w_m2": 1e-13}),
        json!({"mode": "intensity", "intensity_w_m2": -1}),
        json!({"mode": "intensity", "level_db": 250}),
        json!({"mode": "intensity", "r": 0}),
        json!({"mode": "intensity", "r": 1, "r2": 1.1}),
        json!({"mode": "intensity", "kind": "open"}),
        json!({"kind": "open", "r": 1}),
        json!({"rect": [1, 1, 3, 3]}),
        json!({"rect": [1, 1, 12, 8], "size": [5, 5]}),
        json!({"style": "bumpy"}),
        json!({"bogus": 1}),
    ] {
        assert!(call(&mut s, "phys_sound", args.clone()).is_err(), "{args}");
    }
}

#[test]
fn scenes_validate_lint_clean_in_both_looks() {
    for style in ["2.5d", "flat"] {
        for args in [
            json!({}),
            json!({"kind": "open", "show": [1, 2, 3], "l": 0.5}),
            json!({"kind": "closed", "show": [1, 3, 5]}),
            json!({"kind": "closed", "n": 7, "l": 2.5, "v": 340}),
            json!({"kind": "open", "n": 12, "fade_out": true}),
            json!({"mode": "intensity"}),
            json!({"mode": "intensity", "level_db": 85, "r": 3, "r2": 24}),
            json!({"mode": "intensity", "intensity_w_m2": 1e-3, "r": 10, "r2": 2, "fade_out": true}),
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
    assert!(ids(&a).iter().any(|i| i.starts_with("plate_snd_card")));
    assert!(!ids(&fl).iter().any(|i| i.contains("plate_snd_card_")));
}
