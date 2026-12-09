//! `phys_biot`: closed forms (wire, loop centre and axis, solenoid, force between wires), the direction of dl x r_hat, the
//! numeric Biot-Savart sum against the closed forms, errors, lint in both looks and the cards.
use prayog_core::Scene;
use prayog_tools::physics::biot as bs;
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};
use std::f64::consts::PI;

fn session(style: &str) -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", json!({"x_min": 0, "x_max": 20, "y_min": 0, "y_max": 9, "style": style, "start": 0})).unwrap();
    s
}
fn run(s: &mut Session, args: Value) -> Outcome {
    call(s, "phys_biot", args.clone()).unwrap_or_else(|e| panic!("phys_biot {args} failed: {e}"))
}
fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol * (1.0 + b.abs()), "{a} vs {b}");
}
fn f(o: &Outcome, key: &str) -> f64 {
    o.data[key].as_f64().unwrap_or_else(|| panic!("data.{key} missing: {}", o.data))
}
fn vec3(o: &Outcome, key: &str) -> [f64; 3] {
    let a = o.data[key].as_array().unwrap_or_else(|| panic!("data.{key} missing"));
    [a[0].as_f64().unwrap(), a[1].as_f64().unwrap(), a[2].as_f64().unwrap()]
}
fn texts(s: &Session) -> Vec<String> {
    s.scene()["objects"].as_array().unwrap().iter().filter_map(|o| o["text"].as_str().map(String::from)).collect()
}

#[test]
fn wire_is_mu0_i_over_two_pi_r() {
    let o = run(&mut session("2.5d"), json!({"mode": "wire", "current": 10, "r": 0.05}));
    near(f(&o, "b"), 4.0e-5, 1e-8); // 2e-7 * 10 / 0.05
    near(f(&o, "b"), 1.256_637_062_12e-6 * 10.0 / (2.0 * PI * 0.05), 1e-12);
    near(f(&o, "b_2r"), f(&o, "b") / 2.0, 1e-12);
    near(f(&o, "b_3r"), f(&o, "b") / 3.0, 1e-12);
    // doubling the current doubles B; doubling r halves it
    let o2 = run(&mut session("2.5d"), json!({"current": 20, "r": 0.1}));
    near(f(&o2, "b"), f(&o, "b"), 1e-12);
}

#[test]
fn right_hand_rule_for_the_wire() {
    // current along +y: at +x the field points along -z, at +z along +x, at -x along +z
    let d = bs::wire_dir([1.0, 0.0, 0.0]);
    near(d[2], -1.0, 1e-12);
    let d = bs::wire_dir([0.0, 3.0, 2.0]);
    near(d[0], 1.0, 1e-12);
    let d = bs::wire_dir([-2.0, 0.0, 0.0]);
    near(d[2], 1.0, 1e-12);
}

#[test]
fn element_is_dl_cross_r_over_r_cubed() {
    // dl along +y at the origin, point on +x: dB along y x x = -z
    let db = bs::b_element(1.0, [0.0, 1e-3, 0.0], [0.1, 0.0, 0.0]);
    assert!(db[0].abs() < 1e-30 && db[1].abs() < 1e-30 && db[2] < 0.0);
    near(db[2].abs(), 1.256_637_062_12e-6 / (4.0 * PI) * 1e-3 / 0.01, 1e-9);
    // zero along the line of dl
    let z = bs::b_element(5.0, [0.0, 1e-3, 0.0], [0.0, 0.2, 0.0]);
    assert!(bs::len(z) < 1e-30);
    // inverse square
    let (a, b) = (bs::b_element(2.0, [0.0, 0.01, 0.0], [0.05, 0.0, 0.0]), bs::b_element(2.0, [0.0, 0.01, 0.0], [0.1, 0.0, 0.0]));
    near(bs::len(a) / bs::len(b), 4.0, 1e-12);
    // the tool: dB perpendicular to dl and to r, equal to the formula, direction = unit(dl x r)
    let dl = [0.0, 0.01, 0.0];
    let pt = [0.04, -0.03, 0.03];
    let o = run(&mut session("2.5d"), json!({"mode": "element", "current": 5, "dl": dl, "point": pt}));
    let (bv, dir) = (vec3(&o, "b_vec"), vec3(&o, "b_dir"));
    assert!(bs::dot(bv, dl).abs() < 1e-18 && bs::dot(bv, pt).abs() < 1e-18);
    let cr = bs::unit(bs::cross(dl, pt));
    for k in 0..3 {
        near(dir[k], cr[k], 1e-12);
    }
    let r = bs::len(pt);
    near(f(&o, "b"), 1.256_637_062_12e-6 * 5.0 * 0.01 * f(&o, "sin_theta") / (4.0 * PI * r * r), 1e-10);
    near(f(&o, "b"), bs::len(bv), 1e-12);
    // reversing the current reverses dB
    let o2 = run(&mut session("2.5d"), json!({"mode": "element", "current": 5, "dl": [0.0, -0.01, 0.0], "point": pt}));
    let b2 = vec3(&o2, "b_vec");
    for k in 0..3 {
        near(b2[k], -bv[k], 1e-12);
    }
}

#[test]
fn loop_centre_and_axis() {
    let o = run(&mut session("2.5d"), json!({"mode": "loop", "current": 5, "radius": 0.05, "turns": 1, "x": 0.12}));
    near(f(&o, "b_centre"), 1.256_637_062_12e-6 * 5.0 / (2.0 * 0.05), 1e-12);
    near(f(&o, "b_axis"), 1.256_637_062_12e-6 * 5.0 * 0.05f64.powi(2) / (2.0 * (0.05f64.powi(2) + 0.12f64.powi(2)).powf(1.5)), 1e-12);
    // x = 0 gives the centre value; N turns multiply
    let o0 = run(&mut session("2.5d"), json!({"mode": "loop", "current": 5, "radius": 0.05, "turns": 10, "x": 0}));
    near(f(&o0, "b_axis"), f(&o0, "b_centre"), 1e-12);
    near(f(&o0, "b_centre"), 10.0 * f(&o, "b_centre"), 1e-12);
    // far away B falls as 1/x^3
    near(bs::b_loop_axis(1.0, 0.01, 2.0, 1.0) / bs::b_loop_axis(1.0, 0.01, 4.0, 1.0), 8.0, 1e-3);
    // the numeric Biot-Savart sum over the loop agrees with the closed forms
    let sum_c = bs::b_loop_numeric(5.0, 0.05, 720, [0.0, 0.0, 0.0]);
    near(sum_c[0], f(&o, "b_centre"), 1e-6);
    assert!(sum_c[1].abs() < 1e-12 && sum_c[2].abs() < 1e-12);
    let sum_x = bs::b_loop_numeric(5.0, 0.05, 720, [0.12, 0.0, 0.0]);
    near(sum_x[0], f(&o, "b_axis"), 1e-6);
}

#[test]
fn solenoid_inside_and_ends() {
    let o = run(&mut session("2.5d"), json!({"mode": "solenoid", "turns_per_m": 1000, "current": 2, "length": 0.5, "radius": 0.04}));
    near(f(&o, "b_inside"), 1.256_637_062_12e-6 * 1000.0 * 2.0, 1e-12);
    near(f(&o, "b_inside"), 2.513_274e-3, 1e-6);
    // a long thin coil: the middle matches mu0 n I and an end is about half
    near(f(&o, "b_middle") / f(&o, "b_inside"), 0.25 / 0.25f64.hypot(0.04), 1e-9); // finite length: slightly under mu0 n I
    assert!((f(&o, "b_end") / f(&o, "b_inside") - 0.5).abs() < 0.02);
    let long = bs::b_solenoid_axis(1000.0, 2.0, 50.0, 0.01, 0.0);
    near(long, bs::b_solenoid_inside(1000.0, 2.0), 1e-6);
    near(bs::b_solenoid_axis(1000.0, 2.0, 50.0, 0.01, 25.0) / long, 0.5, 1e-3);
}

#[test]
fn force_between_wires() {
    let o = run(&mut session("2.5d"), json!({"mode": "force", "current": 10, "current2": 10, "distance": 0.1}));
    near(f(&o, "force_per_length"), 2.0e-4, 1e-8); // the old definition of the ampere: 2e-7 * 1 * 1 / 1 per amp^2
    assert_eq!(o.data["attractive"], json!(true));
    near(f(&o, "b1_at_wire2"), 2.0e-5, 1e-8);
    let r = run(&mut session("2.5d"), json!({"mode": "force", "current": 10, "current2": -10, "distance": 0.1}));
    assert_eq!(r.data["attractive"], json!(false));
    near(f(&r, "force_per_length"), 2.0e-4, 1e-8);
    near(bs::force_per_length(1.0, 1.0, 1.0), 2.0e-7, 1e-8);
}

#[test]
fn field_lines_of_the_loop_point_along_the_axis_inside() {
    let line = bs::trace_loop_line(1.0, 1.0, 0.0, 0.4, 1.0, 0.04, 2.5, 2.1, 500);
    assert!(line[1].0 > line[0].0, "the line leaves the loop plane along +x");
    assert!(line.len() > 50);
}

#[test]
fn errors_and_limits() {
    let mut s = session("2.5d");
    let e = |s: &mut Session, a: Value| call(s, "phys_biot", a.clone()).err().unwrap_or_else(|| panic!("{a} should fail")).to_string();
    assert!(e(&mut s, json!({"mode": "magnet"})).contains("unknown mode"));
    assert!(e(&mut s, json!({"current": 0})).contains("current must be positive"));
    assert!(e(&mut s, json!({"current": -3})).contains("current must be positive"));
    assert!(e(&mut s, json!({"r": 0})).contains("r must be positive"));
    assert!(e(&mut s, json!({"r": 1e-9})).contains("at least"));
    assert!(e(&mut s, json!({"mode": "element", "dl": [0, 0, 0]})).contains("dl must not be zero"));
    assert!(e(&mut s, json!({"mode": "element", "point": [0, 0, 0]})).contains("r = 0"));
    assert!(e(&mut s, json!({"mode": "loop", "radius": -1})).contains("radius must be positive"));
    assert!(e(&mut s, json!({"mode": "force", "distance": 0})).contains("distance must be positive"));
    assert!(e(&mut s, json!({"mode": "force", "current2": 0})).contains("current2"));
    assert!(e(&mut s, json!({"mode": "solenoid", "length": 0})).contains("length must be positive"));
    assert!(e(&mut s, json!({"hold": 0})).contains("hold must be positive"));
    assert!(e(&mut s, json!({"size": [6, 3]})).contains("too small"));
    assert!(e(&mut s, json!({"rect": [0, 0, 8, 4], "size": [6, 3]})).contains("not both"));
}

#[test]
fn lint_clean_in_both_looks_and_scene_valid() {
    for style in ["2.5d", "flat"] {
        for args in [
            json!({"mode": "wire"}),
            json!({"mode": "wire", "current": 100, "r": 0.2}),
            json!({"mode": "element"}),
            json!({"mode": "element", "dl": [0.02, 0, 0], "point": [0, 0.05, 0]}),
            json!({"mode": "loop"}),
            json!({"mode": "loop", "turns": 50, "radius": 0.1, "x": 0.3, "current": 2}),
            json!({"mode": "loop", "x": 0}),
            json!({"mode": "solenoid"}),
            json!({"mode": "solenoid", "turns_per_m": 5000, "current": 0.5, "length": 0.2}),
            json!({"mode": "force"}),
            json!({"mode": "force", "current": 3, "current2": -7, "distance": 0.02}),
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
        }
    }
}

#[test]
fn cards_readouts_and_registration() {
    let mut s = session("2.5d");
    run(&mut s, json!({"mode": "wire"}));
    let t = texts(&s);
    assert!(t.iter().any(|x| x.contains("μ0 I / 2π r = 40 µT")), "{t:?}");
    let maths: Vec<String> = s.scene()["objects"].as_array().unwrap().iter().filter(|o| o["type"] == "math").map(|o| o["tex"].as_str().unwrap().to_string()).collect();
    assert!(maths.iter().any(|m| m.contains("frac{\\mu_0 I}{2\\pi r}")), "{maths:?}");
    let ids = |s: &Session| -> Vec<String> { s.scene()["objects"].as_array().unwrap().iter().filter_map(|o| o["id"].as_str().map(String::from)).collect() };
    let mut fl = session("flat");
    run(&mut fl, json!({"style": "flat"}));
    assert!(ids(&s).iter().any(|i| i.starts_with("plate_bs_picture")));
    assert!(!ids(&fl).iter().any(|i| i.contains("plate_bs_picture_")));
    assert!(prayog_tools::find_tool("phys_biot").is_some());
}
