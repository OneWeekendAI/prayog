//! `phys_heatengine`: closed forms (Carnot, Otto, rectangle eta; COP), W from the legs equal to the numerically integrated loop,
//! the drawn shaded area against the readout, data keys, errors, scene validity, lint in both looks, no world scale behind the cards.
use prayog_core::Scene;
use prayog_tools::physics::heatengine::{carnot_cycle, carnot_eta, cop_fridge, cop_heatpump, loop_integral, otto_eta, rectangle_eta};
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
    call(s, "phys_heatengine", args).unwrap_or_else(|e| panic!("phys_heatengine failed: {e}"))
}
fn valid(s: &Session) {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
}
fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol * (1.0 + b.abs()), "{a} vs {b}");
}
fn f(o: &Outcome, key: &str) -> f64 {
    o.data[key].as_f64().unwrap_or_else(|| panic!("data.{key} missing: {}", o.data))
}

#[test]
fn closed_form_efficiencies() {
    near(carnot_eta(600.0, 300.0), 0.5, 1e-12);
    near(carnot_eta(500.0, 400.0), 0.2, 1e-12);
    near(otto_eta(8.0, 1.4), 1.0 - 8f64.powf(-0.4), 1e-12);
    near(cop_fridge(300.0, 270.0), 9.0, 1e-12);
    near(cop_heatpump(300.0, 270.0), 10.0, 1e-12);
    // rectangle p = 2, r = 2, gamma = 5/3: W = 1 P1V1; Qh = 1.5 + 2.5*2 = 6.5 hmm: Cv = 1.5R, Cp = 2.5R -> Qh = 1.5 + 5 = 6.5? W/Qh = 1/6.5
    near(rectangle_eta(2.0, 2.0, 5.0 / 3.0), 1.0 / 6.5, 1e-12);
}

#[test]
fn carnot_cycle_legs_give_the_closed_form() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"id": "he", "mode": "cycle"}));
    near(f(&o, "eta"), 0.5, 1e-9);
    near(f(&o, "eta_closed_form"), 0.5, 1e-12);
    near(f(&o, "w"), f(&o, "qh") - f(&o, "qc"), 1e-12);
    near(f(&o, "qh"), 0.1 * 8.314462618 * 600.0 * 2f64.ln(), 1e-6);
    near(f(&o, "qc"), 0.1 * 8.314462618 * 300.0 * 2f64.ln(), 1e-6);
    near(f(&o, "w_loop_integral"), f(&o, "w"), 1e-4);
    // the adiabats exchange no heat
    let legs = o.data["legs"].as_array().unwrap();
    assert!(legs[1]["q"].as_f64().unwrap().abs() < 1e-6 && legs[3]["q"].as_f64().unwrap().abs() < 1e-6);
    // diatomic gas: same Carnot efficiency
    let o2 = run(&mut session("2.5d"), json!({"mode": "cycle", "kind": "carnot", "gamma": 1.4, "th": 500, "tc": 400}));
    near(f(&o2, "eta"), 0.2, 1e-9);
}

#[test]
fn otto_and_rectangle_match_their_formulas() {
    let o = run(&mut session("2.5d"), json!({"kind": "otto"}));
    near(f(&o, "eta"), 1.0 - 8f64.powf(-0.4), 1e-9);
    near(f(&o, "eta"), f(&o, "eta_closed_form"), 1e-9);
    near(f(&o, "w_loop_integral"), f(&o, "w"), 1e-4);
    let o = run(&mut session("2.5d"), json!({"kind": "otto", "ratio": 10, "gamma": 5.0 / 3.0, "th": 2000}));
    near(f(&o, "eta"), 1.0 - 10f64.powf(1.0 - 5.0 / 3.0), 1e-9);
    let o = run(&mut session("2.5d"), json!({"kind": "rectangle"}));
    near(f(&o, "eta"), f(&o, "eta_closed_form"), 1e-9);
    near(f(&o, "eta"), rectangle_eta(2.0, 2.0, 5.0 / 3.0), 1e-9);
    near(f(&o, "w_loop_integral"), f(&o, "w"), 1e-6);
    // W = (P2 - P1)(V2 - V1) in J with kPa and L
    let c = o.data["corners"].as_array().unwrap();
    let (p1, p2) = (c[0]["p_kpa"].as_f64().unwrap(), c[1]["p_kpa"].as_f64().unwrap());
    let (v1, v2) = (c[0]["v_l"].as_f64().unwrap(), c[2]["v_l"].as_f64().unwrap());
    near(f(&o, "w"), (p2 - p1) * (v2 - v1), 1e-9);
    let d = run(&mut session("2.5d"), json!({"kind": "rectangle", "gamma": 1.4, "ratio": 3, "th": 1800}));
    near(f(&d, "eta"), rectangle_eta(2.0, 3.0, 1.4), 1e-9);
}

#[test]
fn carnot_mode_and_refrigerator_numbers() {
    let o = run(&mut session("2.5d"), json!({"mode": "carnot", "th": 500, "tc": 400, "heat": 2000}));
    near(f(&o, "eta"), 0.2, 1e-9);
    near(f(&o, "qh"), 2000.0, 1e-9);
    near(f(&o, "w"), 400.0, 1e-9);
    near(f(&o, "qc"), 1600.0, 1e-9);
    let o = run(&mut session("2.5d"), json!({"mode": "refrigerator", "th": 300, "tc": 270, "heat": 900}));
    near(f(&o, "cop"), 9.0, 1e-9);
    near(f(&o, "cop_closed_form"), 9.0, 1e-12);
    near(f(&o, "cop_heatpump"), 10.0, 1e-9);
    near(f(&o, "qc"), 900.0, 1e-9);
    near(f(&o, "w"), 100.0, 1e-8);
    near(f(&o, "qh"), 1000.0, 1e-8);
    assert_eq!(o.data["clockwise"], json!(false));
    // the reversed loop integral of the cycle is negative (counter-clockwise)
    let c = carnot_cycle(0.1, 5.0 / 3.0, 600.0, 300.0, 2.0, 1e-3);
    assert!(loop_integral(&c.loop_points()) > 0.0);
    assert!(loop_integral(&c.reversed().loop_points()) < 0.0);
}

fn pts(s: &Session, id: &str) -> Vec<(f64, f64)> {
    let objs = s.scene()["objects"].as_array().unwrap();
    let ob = objs.iter().find(|x| x["id"] == id).unwrap_or_else(|| panic!("{id}"));
    ob["points"].as_array().unwrap().iter().map(|p| {
        let g = |k: usize| p[k].as_str().map(|t| t.parse::<f64>().unwrap()).or_else(|| p[k].as_f64()).unwrap();
        (g(0), g(1))
    }).collect()
}

#[test]
fn shaded_area_equals_the_work() {
    for (style, args) in [("2.5d", json!({"mode": "cycle"})), ("flat", json!({"kind": "otto", "style": "flat"})), ("2.5d", json!({"kind": "rectangle"})), ("2.5d", json!({"mode": "refrigerator"}))] {
        let mut s = session(style);
        let o = run(&mut s, args.clone());
        let m = &o.data["map"]["pv"];
        let (wl, wk) = (m["world_per_l"].as_f64().unwrap(), m["world_per_kpa"].as_f64().unwrap());
        let p = pts(&s, "he_area");
        let mut a2 = 0.0;
        for i in 0..p.len() {
            let (u, v) = (p[i], p[(i + 1) % p.len()]);
            a2 += u.0 * v.1 - v.0 * u.1;
        }
        let area_j = (a2 / 2.0).abs() / (wl * wk); // kPa * L = J
        near(area_j, f(&o, "w"), 2e-3);
        // corners of the drawn legs sit at P V = n R T
        let (ox, oy) = (m["origin_world"][0].as_f64().unwrap(), m["origin_world"][1].as_f64().unwrap());
        for c in o.data["corners"].as_array().unwrap() {
            let (pk, vl, tk) = (c["p_kpa"].as_f64().unwrap(), c["v_l"].as_f64().unwrap(), c["t_k"].as_f64().unwrap());
            near(pk * vl, f(&o, "n_mol") * 8.314462618 * tk, 1e-9);
            let _ = (ox, oy);
        }
    }
}

#[test]
fn data_keys_are_present() {
    let o = run(&mut session("2.5d"), json!({"id": "he", "mode": "cycle"}));
    for k in ["mode", "kind", "gamma", "th", "tc", "qh", "qc", "w", "eta", "eta_closed_form", "w_loop_integral", "corners", "legs", "map", "start", "end"] {
        assert!(o.data.get(k).is_some_and(|v| !v.is_null()), "data.{k} missing: {}", o.data);
    }
    let r = run(&mut session("2.5d"), json!({"mode": "refrigerator"}));
    for k in ["cop", "cop_closed_form", "cop_heatpump", "cop_heatpump_closed_form", "qh", "qc", "w"] {
        assert!(r.data.get(k).is_some_and(|v| !v.is_null()), "data.{k} missing: {}", r.data);
    }
}

#[test]
fn bad_input_is_refused() {
    let mut s = session("2.5d");
    let e = call(&mut s, "phys_heatengine", json!({"mode": "carnot", "th": 300, "tc": 300})).unwrap_err().to_string();
    assert!(e.contains("Tc must be lower than Th"), "{e}");
    let e = call(&mut s, "phys_heatengine", json!({"mode": "refrigerator", "th": 300, "tc": 400})).unwrap_err().to_string();
    assert!(e.contains("Tc must be lower than Th"), "{e}");
    let e = call(&mut s, "phys_heatengine", json!({"th": 300, "tc": -5})).unwrap_err().to_string();
    assert!(e.contains("positive kelvin"), "{e}");
    let e = call(&mut s, "phys_heatengine", json!({"kind": "brayton"})).unwrap_err().to_string();
    assert!(e.contains("brayton"), "{e}");
    for args in [
        json!({"mode": "bogus"}),
        json!({"kind": "diesel"}),
        json!({"gamma": 1.0}),
        json!({"gamma": 3}),
        json!({"ratio": 1}),
        json!({"th": 0}),
        json!({"kind": "otto", "th": 500}),
        json!({"kind": "rectangle", "th": 500, "ratio": 2}),
        json!({"heat": 100}),
        json!({"mode": "carnot", "kind": "otto"}),
        json!({"mode": "carnot", "gamma": 1.4}),
        json!({"mode": "refrigerator", "n_mol": 1}),
        json!({"v_min": 0}),
        json!({"n_mol": -1}),
        json!({"mode": "carnot", "heat": 0}),
        json!({"rect": [1, 1, 3, 3]}),
        json!({"rect": [1, 1, 12, 8], "size": [5, 5]}),
        json!({"style": "bumpy"}),
        json!({"bogus": 1}),
    ] {
        assert!(call(&mut s, "phys_heatengine", args.clone()).is_err(), "{args}");
    }
}

#[test]
fn scenes_validate_lint_clean_in_both_looks() {
    for style in ["2.5d", "flat"] {
        for args in [
            json!({"mode": "cycle"}),
            json!({"mode": "cycle", "kind": "otto"}),
            json!({"mode": "cycle", "kind": "rectangle", "gamma": 1.4}),
            json!({"mode": "carnot"}),
            json!({"mode": "carnot", "th": 400, "tc": 360, "heat": 500}),
            json!({"mode": "carnot", "th": 400, "tc": 50}),
            json!({"mode": "refrigerator"}),
            json!({"mode": "refrigerator", "th": 300, "tc": 270, "fade_out": true}),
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
    assert!(ids(&a).iter().any(|i| i.starts_with("plate_he_pv")));
    assert!(!ids(&fl).iter().any(|i| i.contains("plate_he_pv_")));
}
