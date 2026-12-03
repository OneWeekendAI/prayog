//! vector_field / phase_portrait: closed-form checks through the tool interface.
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn setup() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    run(&mut s, "scene_new", json!({}));
    run(&mut s, "layout_axes", json!({"id": "ax", "x_range": [-2, 2, 1], "y_range": [-2, 2, 1], "rect": [200, 60, 600, 600]}));
    s
}
fn run(s: &mut Session, tool: &str, args: Value) -> Outcome {
    call(s, tool, args).unwrap_or_else(|e| panic!("{tool} failed: {e}"))
}
fn probe(p: &str, q: &str, at: [f64; 2]) -> (f64, f64) {
    let mut s = setup();
    let o = run(&mut s, "vector_field", json!({"axes": "ax", "p": p, "q": q, "density": 0, "hints": ["div", "curl"], "probe": [at]}));
    let pr = &o.data["probes"][0];
    (pr["div"].as_f64().unwrap(), pr["curl"].as_f64().unwrap())
}
fn eqs(f: &str, g: &str, extra: Value) -> (Vec<Value>, Outcome, Session) {
    let mut s = setup();
    let mut a = json!({"axes": "ax", "f": f, "g": g});
    for (k, v) in extra.as_object().unwrap() {
        a[k] = v.clone();
    }
    let o = run(&mut s, "phase_portrait", a);
    (o.data["equilibria"].as_array().unwrap().clone(), o, s)
}
fn near(v: &Value, x: f64) -> bool {
    (v.as_f64().unwrap() - x).abs() < 1e-6
}
fn find<'a>(e: &'a [Value], x: f64, y: f64) -> &'a Value {
    e.iter().find(|q| near(&q["x"], x) && near(&q["y"], y)).unwrap_or_else(|| panic!("no equilibrium at ({x},{y}) in {e:?}"))
}
fn has(s: &Session, id: &str) -> bool {
    s.scene()["objects"].as_array().unwrap().iter().any(|o| o["id"] == id)
}

#[test]
fn rotation_field_div0_curl2() {
    for at in [[0.3, -0.7], [1.2, 0.4]] {
        let (d, c) = probe("-y", "x", at);
        assert!(d.abs() < 1e-6, "div {d}");
        assert!((c - 2.0).abs() < 1e-6, "curl {c}");
    }
}

#[test]
fn radial_field_div2_curl0() {
    let (d, c) = probe("x", "y", [-0.9, 1.1]);
    assert!((d - 2.0).abs() < 1e-6, "div {d}");
    assert!(c.abs() < 1e-6, "curl {c}");
}

#[test]
fn streamline_stays_on_circle_quarter_turn() {
    let mut s = setup();
    let o = run(&mut s, "vector_field", json!({"axes": "ax", "p": "-y", "q": "x", "density": 0, "seeds": [[1, 0]], "step": 0.01, "steps": 157}));
    let line = o.data["streamlines"][0].as_array().unwrap();
    assert_eq!(line.len(), 158);
    for p in line {
        let r = p[0].as_f64().unwrap().hypot(p[1].as_f64().unwrap());
        assert!((r - 1.0).abs() < 1e-3, "r {r}");
    }
    let end = line.last().unwrap();
    assert!(end[0].as_f64().unwrap().abs() < 0.01 && (end[1].as_f64().unwrap() - 1.0).abs() < 0.01, "end {end}");
    assert!(has(&s, "vf1_s1") || o.created.iter().any(|c| c.contains("_s1")));
}

#[test]
fn streamline_clips_to_axes_and_arrows_are_drawn() {
    let mut s = setup();
    let o = run(&mut s, "vector_field", json!({"id": "f", "axes": "ax", "p": "1", "q": "0", "density": 5, "seeds": [[0, 0]], "normalize": true, "color_by_magnitude": true}));
    let end = o.data["streamlines"][0].as_array().unwrap().last().unwrap().clone();
    assert!((end[0].as_f64().unwrap() - 2.0).abs() < 1e-9, "{end}");
    assert!(has(&s, "f_a1") && has(&s, "f_s1") && has(&s, "f"));
    let msg = call(&mut s, "vector_field", json!({"axes": "ax", "p": "x", "q": "y", "seeds": [[5, 5]]})).err().unwrap().0;
    assert!(msg.contains("outside"), "{msg}");
}

#[test]
fn centre_at_origin() {
    let (e, _, _) = eqs("y", "-x", json!({}));
    assert_eq!(e.len(), 1);
    let q = find(&e, 0.0, 0.0);
    assert_eq!(q["type"], "centre");
    assert!(near(&q["trace"], 0.0) && near(&q["det"], 1.0));
}

#[test]
fn double_well_three_equilibria() {
    let (e, o, s) = eqs("y", "x - x^3", json!({"seeds": [[0.5, 0.5], [-1.5, 0.2]], "backward": true}));
    assert_eq!(e.len(), 3, "{e:?}");
    let z = find(&e, 0.0, 0.0);
    assert_eq!(z["type"], "saddle");
    assert!(near(&z["trace"], 0.0) && near(&z["det"], -1.0));
    for x in [1.0, -1.0] {
        let q = find(&e, x, 0.0);
        assert_eq!(q["type"], "centre");
        assert!(near(&q["trace"], 0.0) && near(&q["det"], 2.0), "{q}");
    }
    assert_eq!(o.data["trajectories"], 2);
    assert!(has(&s, "pp1_e1") && has(&s, "pp1_el3") && has(&s, "pp1_t2"));
}

#[test]
fn stable_node_and_nullclines() {
    let (e, o, s) = eqs("-x", "-2*y", json!({"id": "pp", "seeds": [[1, 1]]}));
    assert_eq!(e.len(), 1);
    let q = find(&e, 0.0, 0.0);
    assert_eq!(q["type"], "stable node");
    assert!(near(&q["trace"], -3.0) && near(&q["det"], 2.0));
    // x' = 0 is the line x = 0 (one vertical contour), y' = 0 the line y = 0
    assert_eq!(o.data["nullclines"], json!({"f": 1, "g": 1}));
    let pts = |id: &str| s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == id).unwrap().clone();
    let (nf, ng) = (pts("pp_nf1"), pts("pp_ng1"));
    let txt = |o: &Value| o.to_string();
    assert!(txt(&nf).contains("\"type\":\"polyline\"") || txt(&nf).contains("polyline") || txt(&nf).contains("points"), "{nf}");
    assert_ne!(nf["color"], ng["color"], "{nf} {ng}");
}

#[test]
fn spiral_and_unstable_classification() {
    let (e, _, _) = eqs("-x + y", "-x - y", json!({}));
    assert_eq!(find(&e, 0.0, 0.0)["type"], "stable spiral");
    let (e, _, _) = eqs("x", "y", json!({}));
    assert_eq!(find(&e, 0.0, 0.0)["type"], "unstable node");
}
