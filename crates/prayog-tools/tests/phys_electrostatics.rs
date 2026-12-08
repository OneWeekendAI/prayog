//! `phys_electrostatics`: closed forms (V = kq/r, dipole midpoint and axis, superposition, E), the drawn equipotentials against the
//! formula, the data keys, errors, scene validity, lint in both looks and the CAS check of the dipole formula.
use prayog_core::Scene;
use prayog_tools::physics::electrostatics as es;
use prayog_tools::physics::field::{Charge, K};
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
    call(s, "phys_electrostatics", args.clone()).unwrap_or_else(|e| panic!("phys_electrostatics {args} failed: {e}"))
}
fn valid(s: &Session) {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-9 * (1.0 + b.abs()), "{a} vs {b}");
}
fn f(o: &Outcome, key: &str) -> f64 {
    o.data[key].as_f64().unwrap_or_else(|| panic!("data.{key} missing: {}", o.data))
}
fn ch(x: f64, y: f64, q_nc: f64) -> Charge {
    Charge { x, y, q: q_nc * 1e-9 }
}
fn num(v: &Value) -> f64 {
    v.as_f64().or_else(|| v.as_str().and_then(|t| t.parse().ok())).unwrap()
}
fn obj(s: &Session, id: &str) -> Value {
    s.scene()["objects"].as_array().unwrap().iter().find(|x| x["id"] == id).unwrap_or_else(|| panic!("no object {id}")).clone()
}

#[test]
fn single_charge_potential_is_kq_over_r() {
    let c = [ch(0.0, 0.0, 2.0)];
    // 2 nC at 3 m: 8.99e9 * 2e-9 / 3
    near(es::potential(&c, [3.0, 0.0]), 8.99e9 * 2e-9 / 3.0);
    near(es::potential(&c, [0.0, -3.0]), 5.993333333333333);
    near(es::potential(&c, [6.0, 0.0]), es::potential(&c, [3.0, 0.0]) / 2.0);
    // E = kq/r^2 pointing away
    let e = es::field(&c, [3.0, 0.0]);
    near(e[0], 8.99e9 * 2e-9 / 9.0);
    near(e[1], 0.0);
}

#[test]
fn dipole_midpoint_and_axis() {
    let d = es::preset("dipole", 2e-9, 4.0).unwrap();
    near(es::potential(&d, [0.0, 0.0]), 0.0);
    near(es::potential(&d, [0.0, 7.0]), 0.0);
    // on the axis at x = 5 m (+q at x = -2, -q at x = +2): kq (1/7 - 1/3)
    near(es::potential(&d, [5.0, 0.0]), 8.99e9 * 2e-9 * (1.0 / 7.0 - 1.0 / 3.0));
    // the field at the midpoint points from + to - : 2 k q / a^2 along +x
    let e = es::field(&d, [0.0, 0.0]);
    near(e[0], 2.0 * 8.99e9 * 2e-9 / 4.0);
    near(e[1], 0.0);
}

#[test]
fn superposition_is_the_sum_of_the_terms() {
    let cs = [ch(-2.0, 0.0, 2.0), ch(2.0, 0.0, 3.0), ch(0.0, 3.0, -4.0)];
    let p = [1.0, 1.0];
    let by_hand: f64 = cs.iter().map(|c| K * c.q / ((p[0] - c.x).hypot(p[1] - c.y))).sum();
    near(es::potential(&cs, p), by_hand);
    let t: f64 = es::terms(&cs, p).iter().map(|t| t.v).sum();
    near(t, by_hand);
    // linear in each charge: the field of two charges is the sum of the single-charge fields
    let e = es::field(&cs, p);
    let sum = cs.iter().fold([0.0, 0.0], |a, c| {
        let e1 = es::field(&[*c], p);
        [a[0] + e1[0], a[1] + e1[1]]
    });
    near(e[0], sum[0]);
    near(e[1], sum[1]);
}

#[test]
fn tool_reports_the_closed_forms() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"config": "dipole", "q": 2, "d": 4, "probe": [0, 0]}));
    assert!(f(&o, "v").abs() < 1e-9, "V at the midpoint: {}", f(&o, "v"));
    near(o.data["e"][0].as_f64().unwrap(), 2.0 * 8.99e9 * 2e-9 / 4.0);
    let o = run(&mut session("2.5d"), json!({"config": "dipole", "q": 2, "d": 4, "probe": [5, 0]}));
    near(f(&o, "v"), 8.99e9 * 2e-9 * (1.0 / 7.0 - 1.0 / 3.0));
    let o = run(&mut session("2.5d"), json!({"charges": [{"x": 0, "y": 0, "q": 5}], "probe": [2, 0]}));
    near(f(&o, "v"), 8.99e9 * 5e-9 / 2.0);
    near(f(&o, "e_mag"), 8.99e9 * 5e-9 / 4.0);
    let o = run(&mut session("2.5d"), json!({"config": "three", "probe": [0.5, 0.5]}));
    let terms = o.data["terms"].as_array().unwrap();
    assert_eq!(terms.len(), 3);
    let sum: f64 = terms.iter().map(|t| t["v"].as_f64().unwrap()).sum();
    near(f(&o, "v"), sum);
    // the three-charge set is neutral: +q, +q, -2q
    let qs: f64 = o.data["charges"].as_array().unwrap().iter().map(|c| c["q_nc"].as_f64().unwrap()).sum();
    near(qs, 0.0);
}

#[test]
fn drawn_equipotentials_sit_at_their_level() {
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"config": "dipole", "contours": 3, "probe": [0, 1.5]}));
    let v = &o.data["map"]["view"];
    let (x0, y0, x1, y1) = (num(&v["x0"]), num(&v["y0"]), num(&v["x1"]), num(&v["y1"]));
    let (xr, yr) = ([num(&v["xr"][0]), num(&v["xr"][1])], [num(&v["yr"][0]), num(&v["yr"][1])]);
    let d = es::preset("dipole", 2e-9, 4.0).unwrap();
    let levels: Vec<f64> = o.data["levels"].as_array().unwrap().iter().map(|l| l.as_f64().unwrap()).collect();
    assert_eq!(levels.len(), 7); // 3 + 3 + the zero line
    assert!(levels.contains(&0.0));
    let (mut checked, mut worst) = (0, 0.0f64);
    for (li, lv) in levels.iter().enumerate() {
        for k in 0..20 {
            let id = format!("es_eq{li}_{k}");
            if !s.scene()["objects"].as_array().unwrap().iter().any(|x| x["id"] == id.as_str()) {
                break;
            }
            for p in obj(&s, &id)["points"].as_array().unwrap() {
                let (wx, wy) = (num(&p[0]), num(&p[1]));
                let (mx, my) = (xr[0] + (wx - x0) / (x1 - x0) * (xr[1] - xr[0]), yr[0] + (wy - y0) / (y1 - y0) * (yr[1] - yr[0]));
                let vv = es::potential(&d, [mx, my]);
                // distance from the level in units of the local potential scale
                let scale = lv.abs().max(K * 2e-9 / 4.0);
                worst = worst.max((vv - lv).abs() / scale);
                checked += 1;
            }
        }
    }
    assert!(checked > 200, "only {checked} contour points");
    assert!(worst < 0.03, "contour points off their level by {worst} of the scale");
}

#[test]
fn contours_by_marching_squares_follow_the_level() {
    let c = [ch(0.0, 0.0, 1.0)];
    // V = const is a circle of radius k q / V
    let r = 2.0;
    let lv = K * 1e-9 / r;
    let cs = es::contours(&c, [-5.0, -5.0, 5.0, 5.0], lv, 100, 100);
    assert_eq!(cs.len(), 1);
    assert!(cs[0].closed);
    for p in &cs[0].pts {
        assert!((p[0].hypot(p[1]) - r).abs() < 0.01, "{p:?}");
    }
}

#[test]
fn errors_and_limits() {
    let mut s = session("2.5d");
    let e = |s: &mut Session, a: Value| call(s, "phys_electrostatics", a.clone()).err().unwrap_or_else(|| panic!("{a} should fail")).to_string();
    assert!(e(&mut s, json!({"config": "tripole"})).contains("unknown config"));
    assert!(e(&mut s, json!({"probe": [-2, 0]})).contains("charge"));
    assert!(e(&mut s, json!({"probe": [40, 0], "half_width": 5})).contains("outside the view"));
    assert!(e(&mut s, json!({"charges": []})).contains("1 to 4"));
    assert!(e(&mut s, json!({"charges": [{"x": 0, "y": 0, "q": 0}]})).contains("non-zero"));
    assert!(e(&mut s, json!({"charges": [{"x": 0, "y": 0, "q": 1}], "config": "like"})).contains("replaces"));
    assert!(e(&mut s, json!({"contours": 9})).contains("contours"));
    assert!(e(&mut s, json!({"q": -1})).contains("positive"));
}

#[test]
fn cas_confirms_the_dipole_axis_formula() {
    let cas = |v: Value| -> Value {
        let a: prayog_tools::tools::legacy::CasArgs = serde_json::from_value(v).unwrap();
        prayog_tools::tools::cas::run_cas(&a).unwrap().data
    };
    // V on the axis of a dipole (+q at x = -a, -q at x = +a is the mirror image) is 2 k q a / (x^2 - a^2) for charges at +-a
    let o = cas(json!({"op": "equivalent", "expr": "k*q*(1/(x-a)-1/(x+a))", "other": "2*k*q*a/(x^2-a^2)"}));
    assert_eq!(o["equivalent"], json!(true), "{o}");
    // and it is not some other expression (the check can fail)
    let o = cas(json!({"op": "equivalent", "expr": "k*q*(1/(x-a)-1/(x+a))", "other": "k*q*a/(x^2-a^2)"}));
    assert_eq!(o["equivalent"], json!(false), "{o}");
    // the field is minus the gradient of V = k q / x: d/dx (k q / x) = -k q / x^2
    let o = cas(json!({"op": "derivative", "expr": "k*q/x", "var": "x"}));
    let r = o["result"].as_str().unwrap().to_string();
    let o = cas(json!({"op": "equivalent", "expr": r, "other": "-k*q/x^2"}));
    assert_eq!(o["equivalent"], json!(true), "{o}");
    // numeric: the dipole formula at x = 5, a = 2, q = 2 nC against the tool's V
    let v = cas(json!({"op": "evaluate", "expr": "k*q*(1/(x-a)-1/(x+a))", "vars": {"k": 8.99e9, "q": 2e-9, "x": 5.0, "a": -2.0}}));
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"config": "dipole", "q": 2, "d": 4, "probe": [5, 0]}));
    near(f(&o, "v"), v["value"].as_f64().unwrap());
}

#[test]
fn lint_clean_in_both_looks_and_no_world_scale() {
    for style in ["2.5d", "flat"] {
        for args in [
            json!({}),
            json!({"config": "like"}),
            json!({"config": "three"}),
            json!({"config": "dipole", "probe": [0, 0]}),
            json!({"charges": [{"x": -3, "y": 1, "q": -3}, {"x": 2, "y": 2, "q": 1}, {"x": 1, "y": -2, "q": 2}], "probe": [-1, -1]}),
            json!({"config": "like", "contours": 0}),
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
fn flat_has_no_plate_and_the_tool_is_in_the_physics_toolset() {
    let ids = |s: &Session| -> Vec<String> { s.scene()["objects"].as_array().unwrap().iter().filter_map(|o| o["id"].as_str().map(String::from)).collect() };
    let mut a = session("2.5d");
    run(&mut a, json!({}));
    let mut fl = session("flat");
    run(&mut fl, json!({"style": "flat"}));
    assert!(ids(&a).iter().any(|i| i.starts_with("plate_es_picture")));
    assert!(!ids(&fl).iter().any(|i| i.contains("plate_es_picture_")));
    assert!(prayog_tools::toolsets().iter().any(|t| t.0 == "physics"));
    assert!(prayog_tools::find_tool("phys_electrostatics").is_some());
}

#[test]
fn charge_and_probe_labels_clear_of_field_lines_and_the_zero_line() {
    // the probe in the dipole sits on the dashed V = 0 line: its label must not be centred on that line (x of the probe)
    let mut s = session("2.5d");
    let o = run(&mut s, json!({"config": "dipole", "probe": [0, 1.6]}));
    let v = &o.data["map"]["view"];
    let (x0, x1) = (v["x0"].as_f64().unwrap(), v["x1"].as_f64().unwrap());
    let xr = o.data["map"]["view"]["xr"].as_array().unwrap();
    let (xa, xb) = (xr[0].as_f64().unwrap(), xr[1].as_f64().unwrap());
    let probe_x = x0 + (0.0 - xa) / (xb - xa) * (x1 - x0);
    let lbl = obj(&s, "es_p_lbl");
    let lx = num(&lbl["at"][0]);
    let sx = o.data["map"]["sx"].as_f64().unwrap();
    // the zero line is vertical at the probe's x: at least 10 px (a text half-width) away
    assert!((lx - probe_x).abs() * sx >= 10.0, "P label {} px from the V = 0 line", (lx - probe_x).abs() * sx);
}
