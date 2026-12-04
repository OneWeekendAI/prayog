//! conic: closed-form checks (a=5 b=3, a=3 b=4, y^2 = 8x, polar form) through the tool interface.
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn setup() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    run(&mut s, "scene_new", json!({}));
    run(&mut s, "layout_axes", json!({"id": "ax", "x_range": [-10, 10, 2], "y_range": [-8, 8, 2], "rect": [200, 60, 640, 512]}));
    s
}
fn run(s: &mut Session, tool: &str, args: Value) -> Outcome {
    call(s, tool, args).unwrap_or_else(|e| panic!("{tool} failed: {e}"))
}
fn f(v: &Value) -> f64 {
    v.as_f64().unwrap()
}
fn has(s: &Session, id: &str) -> bool {
    s.scene()["objects"].as_array().unwrap().iter().any(|o| o["id"] == id)
}
fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}
fn conic(args: Value) -> (Outcome, Session) {
    let mut s = setup();
    let mut a = json!({"axes": "ax", "id": "k"});
    for (k, v) in args.as_object().unwrap() {
        a[k] = v.clone();
    }
    let o = run(&mut s, "conic", a);
    (o, s)
}

#[test]
fn ellipse_5_3() {
    // c = sqrt(25 - 9) = 4, e = 4/5, foci (+-4, 0), directrices x = +-a/e = +-6.25, latus rectum 2 b^2 / a = 3.6
    let (o, s) = conic(json!({"kind": "ellipse", "a": 5, "b": 3, "t": 1}));
    let d = &o.data;
    assert!(close(f(&d["c"]), 4.0) && close(f(&d["e"]), 0.8));
    let foci: Vec<f64> = d["foci"].as_array().unwrap().iter().map(|p| f(&p[0])).collect();
    assert!(close(foci[0], 4.0) && close(foci[1], -4.0));
    assert!(d["foci"].as_array().unwrap().iter().all(|p| close(f(&p[1]), 0.0)));
    let dx: Vec<f64> = d["directrices"].as_array().unwrap().iter().map(|l| f(&l["x"])).collect();
    assert!(close(dx[0], 6.25) && close(dx[1], -6.25), "{dx:?}");
    assert!(close(f(&d["latus_rectum"]), 3.6));
    // the sampled point at t = 1: d1 + d2 = 2a = 10 (also checked from the point's own coordinates)
    let p = &d["point"];
    assert!((f(&p["d1"]) + f(&p["d2"]) - 10.0).abs() < 1e-9 && (f(&p["sum"]) - 10.0).abs() < 1e-9);
    let (px, py) = (f(&p["at"][0]), f(&p["at"][1]));
    assert!(close(px, 5.0 * 1f64.cos()) && close(py, 3.0 * 1f64.sin()));
    let d1 = ((px - 4.0).powi(2) + py * py).sqrt();
    assert!((d1 - f(&p["d1"])).abs() < 1e-8);
    assert!(close(f(&p["ratio"]), 0.8), "focus distance / directrix distance = e");
    for id in ["k_curve", "k_f1", "k_f2", "k_dir1", "k_dir2", "k_pt", "k_d1", "k_d2", "k_d1_t", "k"] {
        assert!(has(&s, id), "{id}");
    }
}

#[test]
fn hyperbola_3_4() {
    // c = sqrt(9 + 16) = 5, e = 5/3, |d1 - d2| = 2a = 6, directrices x = +-a/e = +-1.8, asymptotes slope +-4/3
    let (o, s) = conic(json!({"kind": "hyperbola", "a": 3, "b": 4, "t": 0.8}));
    let d = &o.data;
    assert!(close(f(&d["c"]), 5.0) && (f(&d["e"]) - 5.0 / 3.0).abs() < 1e-9);
    assert!((f(&d["point"]["difference"]) - 6.0).abs() < 1e-9);
    assert!((f(&d["directrices"][0]["x"]) - 1.8).abs() < 1e-9);
    let dir = &d["asymptotes"][0]["direction"];
    assert!((f(&dir[1]) / f(&dir[0]) - 4.0 / 3.0).abs() < 1e-9);
    // the other branch
    let (o2, _) = conic(json!({"kind": "hyperbola", "a": 3, "b": 4, "t": 0.8, "branch": -1}));
    assert!(f(&o2.data["point"]["at"][0]) < 0.0 && (f(&o2.data["point"]["difference"]) - 6.0).abs() < 1e-9);
    assert!(has(&s, "k_asym1") && has(&s, "k_asym2") && has(&s, "k_curve1") && has(&s, "k_curve2"));
}

#[test]
fn parabola_y2_8x() {
    // y^2 = 8x: 4p = 8, p = 2, focus (2, 0), directrix x = -2; at t = 1.5: P = (4.5, 6); PF = 6.5 = distance to x = -2
    let (o, _) = conic(json!({"kind": "parabola", "p": 2, "t": 1.5}));
    let d = &o.data;
    assert!(close(f(&d["foci"][0][0]), 2.0) && close(f(&d["directrices"][0]["x"]), -2.0));
    assert!(close(f(&d["latus_rectum"]), 8.0));
    let p = &d["point"];
    assert!(close(f(&p["at"][0]), 4.5) && close(f(&p["at"][1]), 6.0));
    assert!((f(&p["focus_distance"]) - 6.5).abs() < 1e-9 && (f(&p["directrix_distance"]) - 6.5).abs() < 1e-9);
    // the same parabola from its focus point
    let (o2, _) = conic(json!({"kind": "parabola", "focus": [2, 0], "t": 1.5}));
    assert!(close(f(&o2.data["p"]), 2.0) && close(f(&o2.data["point"]["at"][0]), 4.5));
}

#[test]
fn rotation_keeps_the_distances() {
    let (o, _) = conic(json!({"kind": "ellipse", "a": 5, "b": 3, "t": 2, "rotation": 30, "centre": [1, 1]}));
    let p = &o.data["point"];
    assert!((f(&p["d1"]) + f(&p["d2"]) - 10.0).abs() < 1e-9);
    let (s30, c30) = (0.5f64, 3f64.sqrt() / 2.0);
    let f1 = &o.data["foci"][0];
    assert!(close(f(&f1[0]), 1.0 + 4.0 * c30) && close(f(&f1[1]), 1.0 + 4.0 * s30));
    assert!(o.data["directrices"][0].get("x").is_none(), "rotated directrix has no axis-aligned x");
}

#[test]
fn eccentricity_polar_form() {
    // r = l / (1 + e cos th), e = 0.5, l = 3: perihelion l / (1 + e) = 2, aphelion l / (1 - e) = 6, a = 4, c = 2
    let mut s = setup();
    let o = run(&mut s, "conic", json!({"mode": "eccentricity", "axes": "ax", "id": "q", "e0": 0.5, "e1": 1.5, "l": 3}));
    let st = &o.data["states"][0];
    assert!(close(f(&st["perihelion"]), 2.0) && close(f(&st["aphelion"]), 6.0));
    assert!(close(f(&st["a"]), 4.0) && close(f(&st["c"]), 2.0) && st["kind"] == "ellipse");
    assert!(close(f(&st["foci"][1][0]), -4.0));
    assert!(close(f(&st["directrices"][0]), 6.0), "x = l / e");
    let h = &o.data["states"][1];
    assert!(h["kind"] == "hyperbola" && close(f(&h["a"]), 3.0 / 1.25) && close(f(&h["latus_rectum"]), 6.0));
    // the curve is variable-driven and a tween runs the variable
    assert!(has(&s, "q_curve") && has(&s, "q_dir") && has(&s, "q_e_t") && has(&s, "q_eval"));
    let tl = s.scene()["timeline"].as_array().unwrap();
    assert!(tl.iter().any(|a| a.to_string().contains("q_e")), "a tween drives q_e");
    // parabola and circle special values
    let o = run(&mut s, "conic", json!({"mode": "eccentricity", "axes": "ax", "id": "w", "e0": 1.0, "l": 3}));
    let p = &o.data["states"][0];
    assert!(p["kind"] == "parabola" && close(f(&p["p"]), 1.5) && close(f(&p["directrices"][0]), 3.0));
    let o = run(&mut s, "conic", json!({"mode": "eccentricity", "axes": "ax", "id": "z", "e0": 0.0, "l": 3}));
    assert!(o.data["states"][0]["kind"] == "circle" && close(f(&o.data["states"][0]["a"]), 3.0));
}

#[test]
fn argument_errors() {
    let mut s = setup();
    for (args, needle) in [
        (json!({"axes": "ax"}), "kind"),
        (json!({"axes": "ax", "kind": "ellipse", "a": 5}), "`a` and `b`"),
        (json!({"axes": "ax", "kind": "parabola"}), "`p`"),
        (json!({"axes": "ax", "kind": "ellipse", "a": 5, "b": -1}), "a > 0"),
        (json!({"axes": "ax", "kind": "ellipse", "a": 5, "b": 3, "e0": 1}), "eccentricity"),
        (json!({"axes": "ax", "mode": "eccentricity", "e0": 11}), "between 0 and 10"),
        (json!({"axes": "ax", "mode": "eccentricity", "e0": 0.5, "e1": 5, "angle": 150}), "infinity"),
    ] {
        let e = call(&mut s, "conic", args).err().unwrap().to_string();
        assert!(e.contains(needle), "{e} vs {needle}");
    }
}

#[test]
fn eccentricity_morph_eases_in_and_out() {
    let mut s = setup();
    let o = run(&mut s, "conic", json!({"mode": "eccentricity", "axes": "ax", "id": "q", "e0": 0.2, "e1": 1.8, "l": 3, "duration": 4}));
    let end = f(&o.data["end"]) - 0.3;
    let (t0, t1) = (end - 4.0, end);
    let e = |t: f64| prayog_tools::tools::anim::var_at(s.scene(), "q_e", t);
    assert!(close(e(t0), 0.2) && close(e(t1), 1.8), "endpoints exact");
    let lin = |u: f64| 0.2 + 1.6 * u;
    let q = e(t0 + 1.0);
    assert!((q - lin(0.25)).abs() > 0.02, "quarter time {q} must differ from the linear {}", lin(0.25));
    assert!(q < lin(0.25), "ease-in: slower than linear at the start");
    let mut prev = e(t0);
    for k in 1..=40 {
        let v = e(t0 + 4.0 * k as f64 / 40.0);
        assert!(v >= prev - 1e-12, "monotone");
        prev = v;
    }
    assert!(close(e(t0 + 2.0), 1.0), "midpoint stays at the middle value");
}
