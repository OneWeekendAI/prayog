//! `phys_entropy`: closed forms (isothermal n R ln(V2/V1), heating m c ln(T2/T1), melting m L/Tm, mixing > 0 and 0 for equal T,
//! Carnot and Otto areas in the T-S plane), the drawn geometry against the readouts, data keys, errors, scene validity,
//! lint in both looks, no world scale behind the cards.
use prayog_core::Scene;
use prayog_tools::physics::entropy as en;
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
    call(s, "phys_entropy", args).unwrap_or_else(|e| panic!("phys_entropy failed: {e}"))
}
fn valid(s: &Session) {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9 * (1.0 + b.abs()), "{a} vs {b}");
}
fn rel(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol * b.abs().max(1e-12), "{a} vs {b}");
}
fn f(o: &Outcome, key: &str) -> f64 {
    o.data[key].as_f64().unwrap_or_else(|| panic!("data.{key} missing: {}", o.data))
}
fn num(v: &Value) -> f64 {
    v.as_str().map(|t| t.parse::<f64>().unwrap()).or_else(|| v.as_f64()).unwrap()
}
fn pts(s: &Session, id: &str) -> Vec<(f64, f64)> {
    let ob = s.scene()["objects"].as_array().unwrap().iter().find(|x| x["id"] == id).unwrap_or_else(|| panic!("no object {id}")).clone();
    ob["points"].as_array().unwrap().iter().map(|p| (num(&p[0]), num(&p[1]))).collect()
}
/// World metres to (S, T) with the data map of a T-S graph.
fn to_st(o: &Outcome, p: (f64, f64)) -> (f64, f64) {
    let m = &o.data["map"];
    let g = |k: &str| m[k].as_f64().unwrap();
    (g("s_min") + (p.0 - g("x0")) / (g("x1") - g("x0")) * (g("s_max") - g("s_min")), g("t_min") + (p.1 - g("y0")) / (g("y1") - g("y0")) * (g("t_max") - g("t_min")))
}
fn shoelace(v: &[(f64, f64)]) -> f64 {
    en::enclosed_area(v)
}

#[test]
fn isothermal_numbers() {
    let o = run(&mut session("2.5d"), json!({"id": "en", "mode": "process", "kind": "isothermal", "n": 2, "v1": 1, "v2": 4, "t": 400}));
    near(f(&o, "ds"), 2.0 * en::R * 4f64.ln());
    near(f(&o, "q"), 400.0 * f(&o, "ds"));
    // default call works
    let d = run(&mut session("2.5d"), json!({"id": "en", "mode": "process"}));
    assert_eq!(d.data["kind"], "isothermal");
    near(f(&d, "ds"), en::R * 2f64.ln());
    let d2 = run(&mut session("2.5d"), json!({}));
    near(f(&d2, "ds"), en::R * 2f64.ln());
    // compression gives a negative dS and heat flowing out
    let c = run(&mut session("2.5d"), json!({"v1": 4, "v2": 1}));
    assert!(f(&c, "ds") < 0.0 && f(&c, "q") < 0.0);
}

#[test]
fn drawn_isothermal_line_has_the_width_ds_and_height_t() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"kind": "isothermal", "n": 1, "v1": 1, "v2": 3, "t": 350}));
    let v = pts(&s, "en_curve");
    let (a, b) = (to_st(&o, v[0]), to_st(&o, v[1]));
    assert!(a.0.abs() < 1e-3);
    rel(b.0, f(&o, "ds"), 1e-5);
    rel(a.1, 350.0, 1e-5);
    rel(b.1, 350.0, 1e-5);
    // shaded area under the line is Q = T dS
    let area = pts(&s, "en_area");
    let st: Vec<(f64, f64)> = area.iter().map(|&p| to_st(&o, p)).collect();
    rel(shoelace(&st).abs(), f(&o, "q"), 1e-5);
}

#[test]
fn heating_curve_and_area() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"kind": "heating", "m": 2, "c": 900, "t1": 300, "t2": 450}));
    near(f(&o, "ds"), 2.0 * 900.0 * (450.0f64 / 300.0).ln());
    near(f(&o, "q"), 2.0 * 900.0 * 150.0);
    let v = pts(&s, "en_curve");
    let (a, b) = (to_st(&o, v[0]), *v.last().unwrap());
    let b = to_st(&o, b);
    rel(a.1, 300.0, 1e-5);
    rel(b.1, 450.0, 1e-5);
    rel(b.0, f(&o, "ds"), 1e-5);
    // every drawn point obeys S = m c ln(T/T1)
    for p in &v {
        let (sv, tv) = to_st(&o, *p);
        assert!((sv - 1800.0 * (tv / 300.0).ln()).abs() < 1e-4 * 1800.0, "{sv} {tv}");
    }
    // area under the curve is Q = m c dT (trapezoid on the polyline)
    let st: Vec<(f64, f64)> = pts(&s, "en_area").iter().map(|&p| to_st(&o, p)).collect();
    rel(shoelace(&st).abs(), f(&o, "q"), 2e-3);
}

#[test]
fn melting_numbers() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"kind": "melting", "m": 0.5}));
    near(f(&o, "ds"), 0.5 * 3.34e5 / 273.15);
    near(f(&o, "q"), 0.5 * 3.34e5);
    let v = pts(&s, "en_curve");
    rel(to_st(&o, v[1]).1, 273.15, 1e-5);
}

#[test]
fn mixing_is_positive_and_zero_for_equal_temperatures() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"kind": "mixing", "m1": 1, "t1": 350, "m2": 3, "t2": 290}));
    let tf = (350.0 + 3.0 * 290.0) / 4.0;
    near(f(&o, "t_final"), tf);
    near(f(&o, "ds_hot"), 4186.0 * (tf / 350.0).ln());
    near(f(&o, "ds_cold"), 3.0 * 4186.0 * (tf / 290.0).ln());
    assert!(f(&o, "ds_hot") < 0.0 && f(&o, "ds_cold") > 0.0);
    near(f(&o, "ds_total"), f(&o, "ds_hot") + f(&o, "ds_cold"));
    assert!(f(&o, "ds_total") > 0.0);
    let eq = run(&mut session("2.5d"), json!({"kind": "mixing", "m1": 2, "t1": 310, "m2": 5, "t2": 310}));
    near(f(&eq, "ds_total"), 0.0);
    near(f(&eq, "t_final"), 310.0);
    // drawn bars: height in J/K matches each readout
    let m = &o.data["map"];
    let (y0, y1, lo, hi) = (m["y0"].as_f64().unwrap(), m["y1"].as_f64().unwrap(), m["y_min"].as_f64().unwrap(), m["y_max"].as_f64().unwrap());
    for (k, key) in ["ds_hot", "ds_cold", "ds_total"].iter().enumerate() {
        let v = pts(&s, &format!("en_bar{k}"));
        let (ymin, ymax) = (v.iter().map(|p| p.1).fold(f64::MAX, f64::min), v.iter().map(|p| p.1).fold(f64::MIN, f64::max));
        let h = (ymax - ymin) / (y1 - y0) * (hi - lo);
        rel(h, f(&o, key).abs(), 1e-3);
        // sign: positive bars sit above the zero line
        let zero = y0 + (0.0 - lo) / (hi - lo) * (y1 - y0);
        if f(&o, key) >= 0.0 { assert!((ymin - zero).abs() < 1e-5) } else { assert!((ymax - zero).abs() < 1e-5) }
    }
}

#[test]
fn carnot_area_is_work_and_matches_the_closed_form() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "cycle", "th": 600, "tc": 300, "delta_s": 4}));
    assert_eq!(o.data["kind"], "carnot");
    near(f(&o, "qh"), 600.0 * 4.0);
    near(f(&o, "qc"), 300.0 * 4.0);
    near(f(&o, "w"), f(&o, "qh") - f(&o, "qc"));
    near(f(&o, "w"), 300.0 * 4.0);
    near(f(&o, "eta"), 1.0 - 300.0 / 600.0);
    let st: Vec<(f64, f64)> = pts(&s, "en_cycle").iter().map(|&p| to_st(&o, p)).collect();
    assert_eq!(st.len(), 4);
    rel(shoelace(&st), f(&o, "w"), 1e-5);
    // areas under the top and bottom edges: Qh and Qc
    let top: Vec<(f64, f64)> = pts(&s, "en_qh_area").iter().map(|&p| to_st(&o, p)).collect();
    let bot: Vec<(f64, f64)> = pts(&s, "en_qc_area").iter().map(|&p| to_st(&o, p)).collect();
    rel(shoelace(&top).abs(), f(&o, "qh"), 1e-5);
    rel(shoelace(&bot).abs(), f(&o, "qc"), 1e-5);
    // S is relative to the start: the first corner sits at S = 0
    assert!(st[0].0.abs() < 1e-3);
}

#[test]
fn otto_cycle_from_first_principles() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"mode": "cycle", "kind": "otto", "n": 1, "r": 8, "t1": 300, "t3": 1500}));
    let t = en::otto_temps(300.0, 8.0, 1500.0);
    near(f(&o, "qh"), 2.5 * en::R * (t[2] - t[1]));
    near(f(&o, "qc"), 2.5 * en::R * (t[3] - t[0]));
    near(f(&o, "w"), f(&o, "qh") - f(&o, "qc"));
    near(f(&o, "eta"), 1.0 - 8f64.powf(-0.4));
    let st: Vec<(f64, f64)> = pts(&s, "en_cycle").iter().map(|&p| to_st(&o, p)).collect();
    rel(shoelace(&st), f(&o, "w"), 2e-3);
}

#[test]
fn data_keys_are_present() {
    let o = run(&mut session("2.5d"), json!({"kind": "mixing"}));
    for k in ["mode", "kind", "ds_total", "ds_parts", "t_final", "map", "start", "end"] {
        assert!(o.data.get(k).is_some_and(|v| !v.is_null()), "data.{k} missing: {}", o.data);
    }
    let c = run(&mut session("2.5d"), json!({"mode": "cycle"}));
    for k in ["qh", "qc", "w", "eta", "eta_carnot", "map", "start", "end"] {
        assert!(c.data.get(k).is_some_and(|v| !v.is_null()), "data.{k} missing: {}", c.data);
    }
}

#[test]
fn bad_input_is_refused() {
    let mut s = session("2.5d");
    for args in [
        json!({"v2": 0}),
        json!({"v1": -1}),
        json!({"t": -5}),
        json!({"t": 0}),
        json!({"n": 0}),
        json!({"v2": 100}),
        json!({"kind": "heating", "t1": -10}),
        json!({"kind": "heating", "m": 0}),
        json!({"kind": "melting", "tm": -1}),
        json!({"kind": "melting", "l": 0}),
        json!({"kind": "mixing", "t2": -3}),
        json!({"kind": "mixing", "m1": 0}),
        json!({"kind": "bogus"}),
        json!({"mode": "nope"}),
        json!({"mode": "cycle", "th": 300, "tc": 300}),
        json!({"mode": "cycle", "th": 300, "tc": 500}),
        json!({"mode": "cycle", "tc": -1}),
        json!({"mode": "cycle", "delta_s": 0}),
        json!({"mode": "cycle", "kind": "otto", "r": 1}),
        json!({"mode": "cycle", "kind": "otto", "t3": 400}),
        json!({"mode": "cycle", "kind": "heating"}),
        json!({"rect": [1, 1, 3, 3]}),
        json!({"rect": [1, 1, 12, 8], "size": [5, 5]}),
        json!({"style": "bumpy"}),
        json!({"bogus": 1}),
    ] {
        assert!(call(&mut s, "phys_entropy", args.clone()).is_err(), "{args}");
    }
}

#[test]
fn scenes_validate_lint_clean_in_both_looks() {
    for style in ["2.5d", "flat"] {
        for args in [
            json!({"mode": "process", "kind": "isothermal"}),
            json!({"kind": "isothermal", "v1": 4, "v2": 1}),
            json!({"kind": "heating"}),
            json!({"kind": "heating", "t1": 400, "t2": 300}),
            json!({"kind": "melting"}),
            json!({"kind": "mixing"}),
            json!({"kind": "mixing", "m1": 1, "t1": 300, "m2": 2, "t2": 300}),
            json!({"mode": "cycle"}),
            json!({"mode": "cycle", "kind": "otto"}),
            json!({"mode": "cycle", "kind": "carnot", "fade_out": true}),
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
    assert!(ids(&a).iter().any(|i| i.starts_with("plate_en_graph")));
    assert!(!ids(&fl).iter().any(|i| i.contains("plate_en_graph_")));
}
