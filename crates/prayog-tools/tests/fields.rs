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
fn find(e: &[Value], x: f64, y: f64) -> &Value {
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

#[test]
fn showcase_vector_field_label_clear_and_trajectory_inside_panel() {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    run(&mut s, "scene_new", json!({}));
    run(&mut s, "layout_axes", json!({"id": "ax", "x_range": [-3, 3, 1], "y_range": [-3, 3, 1], "rect": [240, 100, 1120, 675]}));
    let o = run(&mut s, "vector_field", json!({"axes": "ax", "p": "-y", "q": "x + 0.3*y", "id": "vf", "density": 11, "seeds": [[1, 0], [0, -2]], "probe": [[1.5, 1.5]], "hints": ["div", "curl"]}));
    assert!(!o.data["streamlines"].as_array().unwrap().is_empty());
    // the drawn polylines (scene objects), not the clipped data
    let lines: Vec<Vec<[f64; 2]>> = s.scene()["objects"].as_array().unwrap().iter().filter(|o| o["id"].as_str().is_some_and(|i| i.starts_with("vf_s"))).map(|o| o["points"].as_array().unwrap().iter().map(|p| [numv(&p[0]), numv(&p[1])]).collect()).collect();
    assert!(!lines.is_empty());
    // (a) strictly inside the panel: a stroke and arrowhead on the border would poke out of it
    let m = 0.005 * 6.0;
    for l in &lines {
        for p in l {
            assert!(p[0] >= -3.0 + m - 1e-9 && p[0] <= 3.0 - m + 1e-9 && p[1] >= -3.0 + m - 1e-9 && p[1] <= 3.0 - m + 1e-9, "trajectory point {p:?} touches/leaves the panel");
        }
    }
    // (b) label bbox (data units; 22px text, ~0.6em per char, 1120x675 px over 6x6 units) vs the polyline
    let t = s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == "vf_h1").expect("label").clone();
    let at = t.get("at").or_else(|| t.get("pos")).and_then(Value::as_array).expect("label position");
    let (ax, ay) = (numv(&at[0]), numv(&at[1]));
    let txt = t["text"].as_str().unwrap();
    let align = t.get("align").and_then(Value::as_str).unwrap_or("center");
    let (ux, uy) = (6.0 / 1120.0, 6.0 / 675.0);
    let (w, h) = (txt.chars().count() as f64 * 0.6 * 22.0 * ux, 22.0 * uy);
    let (x0, x1) = match align {
        "left" => (ax, ax + w),
        "right" => (ax - w, ax),
        _ => (ax - w / 2.0, ax + w / 2.0),
    };
    let (y0, y1) = (ay - h / 2.0, ay + h / 2.0);
    for l in &lines {
        for w2 in l.windows(2) {
            for k in 0..=20 {
                let u = k as f64 / 20.0;
                let (px, py) = (w2[0][0] + u * (w2[1][0] - w2[0][0]), w2[0][1] + u * (w2[1][1] - w2[0][1]));
                assert!(!(px >= x0 && px <= x1 && py >= y0 && py <= y1), "label bbox [{x0},{x1}]x[{y0},{y1}] crosses the trajectory at ({px},{py})");
            }
        }
    }
}

fn numv(v: &Value) -> f64 {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok())).unwrap_or_else(|| panic!("not a number: {v}"))
}
