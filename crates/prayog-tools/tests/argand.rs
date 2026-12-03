//! argand: closed-form checks through the tool interface.
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};
use std::f64::consts::PI;

fn setup() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    run(&mut s, "scene_new", json!({}));
    run(&mut s, "layout_axes", json!({"id": "ax", "x_range": [-4, 4, 1], "y_range": [-4, 4, 1], "rect": [200, 60, 600, 600]}));
    s
}
fn run(s: &mut Session, tool: &str, args: Value) -> Outcome {
    call(s, tool, args).unwrap_or_else(|e| panic!("{tool} failed: {e}"))
}
fn argand(s: &mut Session, mut args: Value) -> Outcome {
    args["axes"] = json!("ax");
    run(s, "argand", args)
}
fn fail(s: &mut Session, args: Value) -> String {
    call(s, "argand", args).err().expect("should fail").to_string()
}
fn f(v: &Value) -> f64 {
    v.as_f64().unwrap()
}
fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} vs {b}");
}
fn has(s: &Session, id: &str) -> bool {
    s.scene()["objects"].as_array().unwrap().iter().any(|o| o["id"] == id)
}
fn prod(s: &mut Session, a: Value, b: Value) -> Outcome {
    argand(s, json!({"mode": "multiply", "a": a, "b": b}))
}

#[test]
fn roots_of_unity_n6() {
    let mut s = setup();
    let o = argand(&mut s, json!({"mode": "roots", "n": 6, "id": "r"}));
    let (rs, an) = (o.data["roots"].as_array().unwrap(), o.data["angles"].as_array().unwrap());
    assert_eq!(rs.len(), 6);
    let (mut sr, mut si, mut pr, mut pi) = (0.0, 0.0, 1.0, 0.0);
    for (z, t) in rs.iter().zip(an) {
        let (re, im) = (f(&z[0]), f(&z[1]));
        close(re.hypot(im), 1.0);
        close(im.atan2(re), f(t));
        sr += re;
        si += im;
        (pr, pi) = (pr * re - pi * im, pr * im + pi * re);
    }
    // angles are the multiples of pi/3, sorted ascending
    let mut want: Vec<f64> = (0..6).map(|k| if k <= 3 { k as f64 * PI / 3.0 } else { (k as f64 - 6.0) * PI / 3.0 }).collect();
    want.sort_by(|a, b| a.partial_cmp(b).unwrap());
    for (t, w) in an.iter().zip(&want) {
        close(f(t), *w);
    }
    close(sr, 0.0);
    close(si, 0.0);
    // product of the roots = (-1)^(n+1) * of = -1
    close(pr, -1.0);
    close(pi, 0.0);
    for id in ["r", "r_circle", "r_poly", "r_s0", "r_s5", "r_r3", "r_l5"] {
        assert!(has(&s, id), "{id}");
    }
}

#[test]
fn roots_of_minus_eight_n3() {
    let mut s = setup();
    let o = argand(&mut s, json!({"mode": "roots", "n": 3, "of": "-8"}));
    let an = o.data["angles"].as_array().unwrap();
    for (t, w) in an.iter().zip([-PI / 3.0, PI / 3.0, PI]) {
        close(f(t), w);
    }
    for z in o.data["roots"].as_array().unwrap() {
        close(f(&z[0]).hypot(f(&z[1])), 2.0);
    }
    // product = (-1)^4 * (-8) = -8 ; the sorted root (2*cis(pi)) is -2
    close(f(&o.data["roots"][2][0]), -2.0);
    close(f(&o.data["roots"][2][1]), 0.0);
}

#[test]
fn roots_n2_and_complex_of() {
    let mut s = setup();
    let o = argand(&mut s, json!({"mode": "roots", "n": 2, "of": [0, 4]}));
    // sqrt(4i) = +-sqrt(2)(1+i)
    let r = o.data["roots"].as_array().unwrap();
    close(f(&r[1][0]), 2f64.sqrt());
    close(f(&r[1][1]), 2f64.sqrt());
    close(f(&r[0][0]), -(2f64.sqrt()));
}

#[test]
fn multiply_closed_forms() {
    let mut s = setup();
    let o = prod(&mut s, json!("1+i"), json!("1-i"));
    close(f(&o.data["product"][0]), 2.0);
    close(f(&o.data["product"][1]), 0.0);
    close(f(&o.data["arg"]), 0.0);
    close(f(&o.data["modulus"]), 2.0);
    let mut s = setup();
    let o = prod(&mut s, json!("3+4i"), json!([2, -1]));
    close(f(&o.data["product"][0]), 10.0);
    close(f(&o.data["product"][1]), 5.0);
    close(f(&o.data["modulus"]), 5.0 * 5f64.sqrt());
    close(f(&o.data["arg"]), (4f64).atan2(3.0) + (-1f64).atan2(2.0));
    for id in ["argand1_a", "argand1_b", "argand1_p", "argand1_w", "argand1_arc"] {
        assert!(has(&s, id), "{id}");
    }
    assert!(!has(&s, "argand1_unit"), "|b| != 1: no unit circle");
}

#[test]
fn multiply_i_squared_and_unit_circle() {
    let mut s = setup();
    let o = prod(&mut s, json!("2i"), json!("2i"));
    close(f(&o.data["product"][0]), -4.0);
    close(f(&o.data["product"][1]), 0.0);
    close(f(&o.data["arg"]), PI); // (-pi, pi]: never -pi
    let mut s = setup();
    let o = prod(&mut s, json!("2+i"), json!("i"));
    close(f(&o.data["product"][0]), -1.0);
    close(f(&o.data["product"][1]), 2.0);
    assert!(has(&s, "argand1_unit"), "|b| = 1: unit circle");
    // arg wraps: arg a + arg b = 3pi/4 + 3pi/4 -> -pi/2
    let mut s = setup();
    let o = prod(&mut s, json!("-1+i"), json!("-1+i"));
    close(f(&o.data["arg"]), -PI / 2.0);
}

#[test]
fn points_modulus_and_arg() {
    let mut s = setup();
    let o = argand(&mut s, json!({"mode": "points", "points": ["3+4i", [-2, 0], "-i"], "vectors": true, "polar": true, "id": "p"}));
    let p = o.data["points"].as_array().unwrap();
    close(f(&p[0]["re"]), 3.0);
    close(f(&p[0]["im"]), 4.0);
    close(f(&p[0]["modulus"]), 5.0);
    close(f(&p[0]["arg"]), 4f64.atan2(3.0));
    close(f(&p[1]["arg"]), PI);
    close(f(&p[2]["modulus"]), 1.0);
    close(f(&p[2]["arg"]), -PI / 2.0);
    for id in ["p_p1", "p_t1", "p_v1", "p_m1", "p_arc1", "p_th1", "p_p3", "p_arc3"] {
        assert!(has(&s, id), "{id}");
    }
    let plain = argand(&mut s, json!({"mode": "points", "points": ["1+i"], "id": "q"}));
    assert!(!has(&s, "q_v1") && !has(&s, "q_arc1"), "no vectors / polar unless asked");
    assert_eq!(plain.data["points"].as_array().unwrap().len(), 1);
}

#[test]
fn complex_string_forms() {
    use prayog_tools::tools::argand::parse_complex_str as p;
    assert_eq!(p("3+4i").unwrap(), (3.0, 4.0));
    assert_eq!(p(" 3 - 4i ").unwrap(), (3.0, -4.0));
    assert_eq!(p("-2i").unwrap(), (0.0, -2.0));
    assert_eq!(p("i").unwrap(), (0.0, 1.0));
    assert_eq!(p("1.5-i").unwrap(), (1.5, -1.0));
    assert_eq!(p("4").unwrap(), (4.0, 0.0));
    assert_eq!(p("2e1+1e-1i").unwrap(), (20.0, 0.1));
    for bad in ["", "abc", "3+4", "2i3", "1+2i+3i", "i+i", "3++4i"] {
        assert!(p(bad).is_err(), "{bad}");
    }
}

#[test]
fn argument_of_negative_reals_is_pi_not_minus_pi() {
    use prayog_tools::tools::argand::modulus_arg;
    close(modulus_arg(-4.0, -0.0).1, PI);
    close(modulus_arg(-4.0, -1e-17).1, PI);
    close(modulus_arg(0.0, 0.0).1, 0.0);
    close(modulus_arg(3.0, 4.0).0, 5.0);
}

#[test]
fn errors() {
    let mut s = setup();
    assert!(fail(&mut s, json!({"mode": "roots", "axes": "ax", "n": 1})).contains("between 2 and 16"));
    assert!(fail(&mut s, json!({"mode": "roots", "axes": "ax", "n": 17})).contains("between 2 and 16"));
    assert!(fail(&mut s, json!({"mode": "roots", "axes": "ax"})).contains("needs `n`"));
    assert!(fail(&mut s, json!({"mode": "roots", "axes": "ax", "n": 3, "of": 0})).contains("non-zero"));
    assert!(fail(&mut s, json!({"mode": "points", "axes": "ax", "points": ["3+*4i"]})).contains("not a complex number"));
    assert!(fail(&mut s, json!({"mode": "multiply", "axes": "ax", "a": "1+i", "b": "oops"})).contains("not a complex number"));
    assert!(fail(&mut s, json!({"mode": "multiply", "axes": "ax", "a": "0", "b": "1"})).contains("non-zero"));
    assert!(fail(&mut s, json!({"mode": "roots", "axes": "nope", "n": 3})).contains("no axes"));
    assert!(fail(&mut s, json!({"mode": "spin", "axes": "ax"})).contains("unknown mode"));
}
