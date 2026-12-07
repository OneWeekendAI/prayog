//! `phys_heat`: closed forms (Q/t = k A dT/L, R = L/(kA), series/parallel slabs, calorimetry with and without ice), the drawn graph
//! and colours against the readouts, data keys, errors, scene validity, lint in both looks, no world scale behind the cards.
use prayog_core::Scene;
use prayog_tools::physics::heat as ht;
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
    call(s, "phys_heat", args.clone()).unwrap_or_else(|e| panic!("phys_heat {args} failed: {e}"))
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
fn obj(s: &Session, id: &str) -> Value {
    s.scene()["objects"].as_array().unwrap().iter().find(|x| x["id"] == id).unwrap_or_else(|| panic!("no object {id}")).clone()
}
fn num(v: &Value) -> f64 {
    v.as_f64().or_else(|| v.as_str().and_then(|t| t.parse().ok())).unwrap()
}
fn pts(s: &Session, id: &str) -> Vec<(f64, f64)> {
    obj(s, id)["points"].as_array().unwrap().iter().map(|p| (num(&p[0]), num(&p[1]))).collect()
}
/// Graph values of the polyline `id`: (x, y) back from world metres through the map.
fn graph_vals(s: &Session, o: &Outcome, id: &str) -> Vec<(f64, f64)> {
    let g = &o.data["map"]["graph"];
    let (x0, y0, x1, y1) = (num(&g["x0"]), num(&g["y0"]), num(&g["x1"]), num(&g["y1"]));
    let (xr, yr) = ([num(&g["xr"][0]), num(&g["xr"][1])], [num(&g["yr"][0]), num(&g["yr"][1])]);
    pts(s, id).into_iter().map(|(x, y)| (xr[0] + (x - x0) / (x1 - x0) * (xr[1] - xr[0]), yr[0] + (y - y0) / (y1 - y0) * (yr[1] - yr[0]))).collect()
}
fn near_t(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() < tol, "{a} vs {b}");
}

#[test]
fn rod_closed_forms() {
    near(ht::rate(385.0, 4e-4, 100.0, 0.0, 1.0), 15.4);
    let o = run(&mut session("2.5d"), json!({"id": "ht", "mode": "conduction"}));
    near(f(&o, "q_rate"), 385.0 * 4e-4 * 100.0 / 1.0);
    near(f(&o, "resistance"), 1.0 / (385.0 * 4e-4));
    near(f(&o, "gradient"), -100.0);
    let o = run(&mut session("2.5d"), json!({"length": 2.5, "area": 10, "k": 50, "th": 90, "tc": 20}));
    near(f(&o, "q_rate"), 50.0 * 1e-3 * 70.0 / 2.5);
    near(f(&o, "gradient"), -28.0);
    near(f(&o, "resistance"), 2.5 / (50.0 * 1e-3));
    near(f(&o, "q_rate") * f(&o, "resistance"), 70.0);
}

#[test]
fn rod_graph_is_the_straight_line_and_colours_run_hot_to_cold() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"length": 2.0, "th": 80, "tc": 20}));
    let v = graph_vals(&s, &o, "ht_tx");
    assert_eq!(v.len(), 2);
    near_t(v[0].0, 0.0, 1e-6);
    near_t(v[0].1, 80.0, 1e-4);
    near_t(v[1].0, 2.0, 1e-6);
    near_t(v[1].1, 20.0, 1e-4);
    // the strips are coloured differently, first (hot) vs last (cold), and each mid colour differs from both
    let n = o.data["strips"].as_u64().unwrap();
    let col = |i: u64| obj(&s, &format!("ht_strip1_{i}"))["fill"].as_str().unwrap().to_string();
    let (a, b, m) = (col(0), col(n - 1), col(n / 2));
    assert!(a != b && m != a && m != b, "{a} {m} {b}");
    // hot end is redder than cold end (red channel decreases, blue increases along the rod)
    let ch = |c: &str, i: usize| u8::from_str_radix(&c[1 + 2 * i..3 + 2 * i], 16).unwrap() as i32;
    assert!(ch(&a, 0) > ch(&b, 0) && ch(&b, 2) > ch(&a, 2));
}

#[test]
fn series_slabs_interface_temperatures_and_equal_heat_current() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"th": 100, "tc": 0, "area": 10, "slabs": [{"k": 400, "l": 0.4}, {"k": 40, "l": 0.3}, {"k": 100, "l": 0.3}]}));
    let r: f64 = 0.4 / (400.0 * 1e-3) + 0.3 / (40.0 * 1e-3) + 0.3 / (100.0 * 1e-3);
    near(f(&o, "resistance"), r);
    let q = 100.0 / r;
    near(f(&o, "q_rate"), q);
    let it = o.data["interface_temps"].as_array().unwrap();
    near(it[0].as_f64().unwrap(), 100.0 - q * 0.4 / (400.0 * 1e-3));
    near(it[1].as_f64().unwrap(), 100.0 - q * (0.4 / (400.0 * 1e-3) + 0.3 / (40.0 * 1e-3)));
    for sl in o.data["slabs"].as_array().unwrap() {
        near(sl["q_rate"].as_f64().unwrap(), q);
    }
    // the drawn graph has a kink at each interface
    let v = graph_vals(&s, &o, "ht_tx");
    assert_eq!(v.len(), 4);
    near_t(v[1].0, 0.4, 1e-6);
    near_t(v[1].1, it[0].as_f64().unwrap(), 1e-4);
    near_t(v[2].0, 0.7, 1e-6);
    near_t(v[2].1, it[1].as_f64().unwrap(), 1e-4);
    near_t(v[3].1, 0.0, 1e-4);
    // different slopes: the poor conductor (slab 2) falls steepest
    let sl = |i: usize| (v[i + 1].1 - v[i].1) / (v[i + 1].0 - v[i].0);
    assert!(sl(1) < sl(0) && sl(1) < sl(2));
    // the common length is the sum
    near(f(&o, "length"), 1.0);
}

#[test]
fn parallel_slabs_add_and_show_shares() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"arrangement": "parallel", "length": 0.5, "th": 100, "tc": 0, "slabs": [{"k": 400, "area": 2}, {"k": 50, "area": 4}, {"k": 10, "area": 4}]}));
    let q: Vec<f64> = vec![400.0 * 2e-4 * 200.0, 50.0 * 4e-4 * 200.0, 10.0 * 4e-4 * 200.0];
    let tot: f64 = q.iter().sum();
    near(f(&o, "q_rate"), tot);
    let sl = o.data["slabs"].as_array().unwrap();
    for (i, x) in sl.iter().enumerate() {
        near(x["q_rate"].as_f64().unwrap(), q[i]);
        near(x["share"].as_f64().unwrap(), q[i] / tot);
    }
    near(sl.iter().map(|x| x["share"].as_f64().unwrap()).sum::<f64>(), 1.0);
    near(f(&o, "resistance"), 100.0 / tot);
    // every slab has the same straight T-x line: the graph is a single line from Th to Tc
    let v = graph_vals(&s, &o, "ht_tx");
    assert_eq!(v.len(), 2);
    near_t(v[1].1, 0.0, 1e-4);
}

#[test]
fn kelvin_unit_defaults_and_labels() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"unit": "K"}));
    near(f(&o, "th"), 373.15);
    near(f(&o, "tc"), 273.15);
    near(f(&o, "q_rate"), 385.0 * 4e-4 * 100.0);
    let v = graph_vals(&s, &o, "ht_tx");
    near_t(v[0].1, 373.15, 1e-3);
    assert!(obj(&s, "ht_ylab")["text"].as_str().unwrap().contains("(K)"));
}

#[test]
fn calorimetry_without_ice_matches_closed_form() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "calorimetry", "m1": 0.5, "c1": 385, "t1": 200, "m2": 0.3, "c2": 4186, "t2": 20}));
    let tf = (0.5 * 385.0 * 200.0 + 0.3 * 4186.0 * 20.0) / (0.5 * 385.0 + 0.3 * 4186.0);
    near(f(&o, "t_final"), tf);
    near(f(&o, "q_lost"), 0.5 * 385.0 * (200.0 - tf));
    near(f(&o, "q_gained"), 0.3 * 4186.0 * (tf - 20.0));
    near(f(&o, "q_lost"), f(&o, "q_gained"));
    // the two curves meet at (Q, Tf)
    let hot = graph_vals(&s, &o, "ht_hot");
    let cold = graph_vals(&s, &o, "ht_cold");
    near_t(hot[0].1, 200.0, 1e-3);
    near_t(cold[0].1, 20.0, 1e-3);
    near_t(hot[1].0, f(&o, "q_lost"), 0.5);
    near_t(cold[1].0, f(&o, "q_gained"), 0.5);
    near_t(hot[1].1, tf, 1e-3);
    near_t(cold[1].1, tf, 1e-3);
}

#[test]
fn calorimetry_with_ice_all_melts_and_has_a_plateau() {
    let mut s = session("2.5d");
    let args = json!({"mode": "calorimetry", "m1": 0.4, "c1": 385, "t1": 250, "m2": 0.25, "c2": 4186, "t2": 20, "ice_g": 100, "t_ice": -10});
    let o = run(&mut s, args);
    let (qh, ql) = (0.4 * 385.0 * 250.0, 0.25 * 4186.0 * 20.0);
    let q_warm = 0.1 * 2100.0 * 10.0;
    let tf = (qh + ql - q_warm - 0.1 * 334_000.0) / (0.4 * 385.0 + 0.25 * 4186.0 + 0.1 * 4186.0);
    near(f(&o, "t_final"), tf);
    near(f(&o, "melted_kg"), 0.1);
    assert_eq!(o.data["all_melted"], json!(true));
    near(f(&o, "q_lost"), f(&o, "q_gained"));
    assert!(f(&o, "balance").abs() < 1e-6);
    // the heating curve: (0, -10) -> (Qw, 0) -> plateau of length m Lf at 0 degC -> (.., Tf)
    let v = graph_vals(&s, &o, "ht_cold");
    assert_eq!(v.len(), 4);
    near_t(v[0].1, -10.0, 1e-3);
    near_t(v[1].0, q_warm, 1e-2);
    near_t(v[1].1, 0.0, 1e-3);
    near_t(v[2].1, 0.0, 1e-3);
    near_t(v[2].0 - v[1].0, 0.1 * 334_000.0, 1e-1);
    near_t(v[3].1, tf, 1e-3);
}

#[test]
fn calorimetry_partial_melt_stays_at_zero() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "calorimetry", "m1": 0.2, "c1": 385, "t1": 150, "m2": 0.1, "c2": 4186, "t2": 20, "ice_g": 300}));
    near(f(&o, "t_final"), 0.0);
    let avail = 0.2 * 385.0 * 150.0 + 0.1 * 4186.0 * 20.0;
    near(f(&o, "melted_kg"), avail / 334_000.0);
    assert!(f(&o, "melted_kg") < 0.3 && f(&o, "ice_left_kg") > 0.0);
    near(f(&o, "melted_kg") + f(&o, "ice_left_kg"), 0.3);
    assert_eq!(o.data["all_melted"], json!(false));
    near(f(&o, "q_lost"), f(&o, "q_gained"));
    // the drawn plateau ends where the melted mass says
    let v = graph_vals(&s, &o, "ht_cold");
    assert_eq!(v.len(), 2);
    near_t(v[1].0 - v[0].0, f(&o, "melted_kg") * 334_000.0, 1e-1);
    // ice cubes are drawn after the mixing
    assert!(s.scene()["objects"].as_array().unwrap().iter().any(|x| x["id"] == "ht_a_ice0"));
}

#[test]
fn data_keys_are_present() {
    let o = run(&mut session("2.5d"), json!({"id": "ht", "mode": "conduction"}));
    for k in ["q_rate", "gradient", "resistance", "th", "tc", "length", "area_m2", "slabs", "map", "start", "end"] {
        assert!(o.data.get(k).is_some_and(|v| !v.is_null()), "data.{k} missing: {}", o.data);
    }
    let o = run(&mut session("2.5d"), json!({"mode": "calorimetry", "ice_g": 50}));
    for k in ["t_final", "q_lost", "q_gained", "melted_kg", "ice_left_kg", "balance", "curve", "map", "start", "end"] {
        assert!(o.data.get(k).is_some_and(|v| !v.is_null()), "data.{k} missing: {}", o.data);
    }
}

#[test]
fn bad_input_is_refused() {
    let mut s = session("2.5d");
    let e = call(&mut s, "phys_heat", json!({"th": 20, "tc": 50})).unwrap_err().to_string();
    assert!(e.contains("hotter"), "{e}");
    for args in [
        json!({"th": 50, "tc": 50}),
        json!({"length": 0}),
        json!({"length": -1}),
        json!({"area": 0}),
        json!({"k": -5}),
        json!({"unit": "F"}),
        json!({"unit": "K", "th": 300, "tc": -3}),
        json!({"arrangement": "series"}),
        json!({"slabs": [{"k": 10}]}),
        json!({"slabs": [{"k": 10}, {"k": 20}, {"k": 30}, {"k": 40}]}),
        json!({"slabs": [{"k": 0}, {"k": 20}]}),
        json!({"slabs": [{"k": 10, "l": 0.9}, {"k": 20, "l": 0.05}]}),
        json!({"slabs": [{"k": 10, "l": 0.5}, {"k": 20, "l": 0.5}], "length": 2}),
        json!({"arrangement": "parallel", "slabs": [{"k": 10, "l": 0.5}, {"k": 20}]}),
        json!({"arrangement": "diagonal", "slabs": [{"k": 10}, {"k": 20}]}),
        json!({"m1": 1}),
        json!({"mode": "boil"}),
        json!({"mode": "calorimetry", "length": 1}),
        json!({"mode": "calorimetry", "m1": 0}),
        json!({"mode": "calorimetry", "m2": -1}),
        json!({"mode": "calorimetry", "c1": 0}),
        json!({"mode": "calorimetry", "t1": 20, "t2": 20}),
        json!({"mode": "calorimetry", "t1": 10, "t2": 50}),
        json!({"mode": "calorimetry", "t2": -5}),
        json!({"mode": "calorimetry", "ice_g": -1}),
        json!({"mode": "calorimetry", "ice_g": 10, "t_ice": 5}),
        json!({"mode": "calorimetry", "t_ice": -5}),
        json!({"mode": "calorimetry", "m1": 0.01, "t1": 30, "m2": 0.01, "t2": 5, "ice_g": 500, "t_ice": -30}),
        json!({"rect": [1, 1, 3, 3]}),
        json!({"rect": [1, 1, 12, 8], "size": [5, 5]}),
        json!({"style": "bumpy"}),
        json!({"hold": 0}),
        json!({"bogus": 1}),
    ] {
        assert!(call(&mut s, "phys_heat", args.clone()).is_err(), "{args}");
    }
}

#[test]
fn scenes_validate_lint_clean_in_both_looks() {
    for style in ["2.5d", "flat"] {
        for args in [
            json!({}),
            json!({"unit": "K", "length": 0.3, "k": 0.6}),
            json!({"slabs": [{"k": 400, "l": 0.5}, {"k": 0.04, "l": 0.5}]}),
            json!({"slabs": [{"k": 400, "l": 0.4, "name": "copper"}, {"k": 40, "l": 0.3}, {"k": 100, "l": 0.3}], "fade_out": true}),
            json!({"arrangement": "parallel", "slabs": [{"k": 400, "area": 2}, {"k": 50, "area": 4}]}),
            json!({"arrangement": "parallel", "slabs": [{"k": 400}, {"k": 50}, {"k": 5}]}),
            json!({"mode": "calorimetry"}),
            json!({"mode": "calorimetry", "ice_g": 100, "t_ice": -10, "m1": 0.4, "t1": 250, "m2": 0.25}),
            json!({"mode": "calorimetry", "ice_g": 300, "m1": 0.2, "t1": 150, "m2": 0.1}),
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
    assert!(ids(&a).iter().any(|i| i.starts_with("plate_ht_graph")));
    assert!(!ids(&fl).iter().any(|i| i.contains("plate_ht_graph_")));
    assert!(ids(&a).iter().any(|i| i.contains("rod1_hi")) && !ids(&fl).iter().any(|i| i.contains("rod1_hi")));
}
