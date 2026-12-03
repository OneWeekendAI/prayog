//! inequality_region: closed-form checks (hand-computed constants) through the tool interface.
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn setup() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    run(&mut s, "scene_new", json!({}));
    run(&mut s, "layout_axes", json!({"id": "ax", "x_range": [-1, 7, 1], "y_range": [-1, 7, 1], "rect": [200, 60, 560, 560]}));
    s
}
fn run(s: &mut Session, tool: &str, args: Value) -> Outcome {
    call(s, tool, args).unwrap_or_else(|e| panic!("{tool} failed: {e}"))
}
fn f(v: &Value) -> f64 {
    v.as_f64().unwrap()
}
fn obj<'a>(s: &'a Session, id: &str) -> &'a Value {
    s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == id).unwrap_or_else(|| panic!("no object {id}"))
}
fn line(constraints: Value, extra: Value) -> Outcome {
    let mut s = setup();
    let mut a = json!({"mode": "line", "constraints": constraints, "id": "n"});
    for (k, v) in extra.as_object().unwrap() {
        a[k] = v.clone();
    }
    run(&mut s, "inequality_region", a)
}
fn iv(o: &Outcome) -> Vec<(Option<f64>, Option<f64>, bool, bool)> {
    o.data["intervals"].as_array().unwrap().iter().map(|i| (i["lo"].as_f64(), i["hi"].as_f64(), i["lo_closed"].as_bool().unwrap(), i["hi_closed"].as_bool().unwrap())).collect()
}

#[test]
fn lp_vertices_area_and_best() {
    // maximise 3x + 2y s.t. x + y <= 4, x + 3y <= 6, x >= 0, y >= 0:
    // vertices (0,0) (4,0) (3,1) (0,2); shoelace: (0 + 4 + 6 + 0) / 2 = 5; values 0, 12, 11, 4 -> best (4,0) = 12
    let mut s = setup();
    let o = run(&mut s, "inequality_region", json!({"mode": "plane", "axes": "ax", "id": "lp", "constraints": ["x+y<=4", "x+3*y<=6", "x>=0", "y>=0"], "objective": "3*x+2*y"}));
    let d = &o.data;
    let v: Vec<(f64, f64)> = d["vertices"].as_array().unwrap().iter().map(|p| (f(&p[0]), f(&p[1]))).collect();
    assert_eq!(v, vec![(0.0, 0.0), (4.0, 0.0), (3.0, 1.0), (0.0, 2.0)]);
    assert_eq!(f(&d["area"]), 5.0);
    assert_eq!(d["bounded"], true);
    let ob = &d["objective"];
    assert_eq!((f(&ob["best"][0]), f(&ob["best"][1]), f(&ob["value"])), (4.0, 0.0, 12.0));
    let vals: Vec<f64> = ob["values"].as_array().unwrap().iter().map(f).collect();
    assert_eq!(vals, vec![0.0, 12.0, 11.0, 4.0]);
    // minimise picks the origin
    let o = run(&mut s, "inequality_region", json!({"mode": "plane", "axes": "ax", "id": "lp2", "constraints": ["x+y<=4", "x+3*y<=6", "x>=0", "y>=0"], "objective": "3*x+2*y", "goal": "min"}));
    assert_eq!((f(&o.data["objective"]["value"]), f(&o.data["objective"]["best"][0])), (0.0, 0.0));
    for id in ["lp_region", "lp_c0", "lp_c0_line", "lp_c3_line", "lp_v0", "lp_vl3", "lp_iso", "lp_obj", "lp"] {
        obj(&s, id);
    }
}

#[test]
fn strict_boundaries_are_dashed_and_closed_solid() {
    let mut s = setup();
    run(&mut s, "inequality_region", json!({"mode": "plane", "axes": "ax", "id": "h", "constraints": ["x+y<4", "x>=1"]}));
    let dashed = |id: &str| obj(&s, id).get("dash").is_some_and(|d| !d.is_null());
    assert!(dashed("h_c0_line"), "strict < is dashed");
    assert!(!dashed("h_c1_line"), "closed >= is solid");
}

#[test]
fn clipping_gives_a_triangle_and_flags_unbounded() {
    let mut s = setup();
    let o = run(&mut s, "inequality_region", json!({"mode": "plane", "axes": "ax", "id": "t", "constraints": ["x>=0", "y>=0", "x/4+y/3<=1"]}));
    assert_eq!(f(&o.data["area"]), 6.0);
    let o = run(&mut s, "inequality_region", json!({"mode": "plane", "axes": "ax", "id": "u", "constraints": ["x>=0", "y>=0", "x+y>=2"]}));
    assert_eq!(o.data["bounded"], false);
    assert!(o.data["area"].is_null());
    let o = run(&mut s, "inequality_region", json!({"mode": "plane", "axes": "ax", "id": "e", "constraints": ["x>=3", "x<=1"]}));
    assert_eq!(o.data["empty"], true);
    assert_eq!(f(&o.data["area"]), 0.0);
}

#[test]
fn nonlinear_constraints_shade_on_a_grid() {
    let mut s = setup();
    let o = run(&mut s, "inequality_region", json!({"mode": "plane", "axes": "ax", "id": "c", "constraints": ["x^2+y^2<=9", "x>=0", "y>=0"]}));
    assert_eq!(o.data["linear"], false);
    assert!(o.data["vertices"].is_null());
    // quarter disc of radius 3: 9 pi / 4 = 7.0686; grid estimate within 3 %
    assert!((f(&o.data["area_approx"]) - 9.0 * std::f64::consts::PI / 4.0).abs() < 0.2, "{}", o.data["area_approx"]);
    obj(&s, "c_c0_line");
}

#[test]
fn line_intersection_of_chain_and_abs() {
    // -2 <= x < 5 and |x - 1| < 2 (i.e. -1 < x < 3) -> (-1, 3)
    let o = line(json!(["-2<=x<5", "|x-1|<2"]), json!({}));
    let v = iv(&o);
    assert_eq!(v.len(), 1);
    let (lo, hi, lc, hc) = v[0];
    assert!((lo.unwrap() + 1.0).abs() < 1e-9 && (hi.unwrap() - 3.0).abs() < 1e-9, "{v:?}");
    assert!(!lc && !hc);
    assert_eq!(o.data["text"], "(-1, 3)");
    // each constraint alone
    let c0 = &o.data["constraints"][0]["intervals"][0];
    assert_eq!((f(&c0["lo"]), f(&c0["hi"]), c0["lo_closed"].as_bool(), c0["hi_closed"].as_bool()), (-2.0, 5.0, Some(true), Some(false)));
}

#[test]
fn line_union_with_open_and_closed_ends() {
    // x > 3 or x <= -1 -> (-inf, -1] U (3, inf)
    for input in [json!(["x>3 or x<=-1"]), json!(["x>3", "x<=-1"])] {
        let extra = if input.as_array().unwrap().len() == 2 { json!({"combine": "union"}) } else { json!({}) };
        let o = line(input, extra);
        let v = iv(&o);
        assert_eq!(v.len(), 2, "{v:?}");
        assert_eq!((v[0].0, v[0].2, v[0].3), (None, false, true));
        assert!((v[0].1.unwrap() + 1.0).abs() < 1e-9);
        assert!((v[1].0.unwrap() - 3.0).abs() < 1e-9 && v[1].1.is_none());
        assert_eq!((v[1].2, v[1].3), (false, false));
        assert_eq!(o.data["text"], "(-∞, -1] ∪ (3, ∞)");
    }
}

#[test]
fn line_quadratic_and_empty_and_drawn_circles() {
    let o = line(json!(["x^2<4"]), json!({}));
    let v = iv(&o);
    assert!((v[0].0.unwrap() + 2.0).abs() < 1e-9 && (v[0].1.unwrap() - 2.0).abs() < 1e-9);
    let o = line(json!(["x>3", "x<1"]), json!({}));
    assert_eq!(o.data["empty"], true);
    assert_eq!(o.data["text"], "∅");
    // circles: x < 1 open, x >= 1 ... closed
    let mut s = setup();
    run(&mut s, "inequality_region", json!({"mode": "line", "constraints": ["-2<=x<5"], "id": "r"}));
    let kind = |id: &str| obj(&s, id)["type"].as_str().unwrap().to_string();
    assert_eq!(kind("r_r0_dot0_0"), "point", "closed end -2");
    assert_ne!(kind("r_r0_dot0_1"), "point", "open end 5 is a ring");
}

#[test]
fn argument_errors() {
    let mut s = setup();
    for (args, needle) in [
        (json!({"mode": "plane", "constraints": ["x>1"]}), "axes"),
        (json!({"mode": "plane", "axes": "ax", "constraints": ["x=1"]}), "< <= > >="),
        (json!({"mode": "line", "constraints": ["x"]}), "not an inequality"),
        (json!({"mode": "line", "constraints": ["x>1"], "axes": "ax"}), "plane"),
        (json!({"mode": "bogus", "constraints": ["x>1"]}), "unknown mode"),
    ] {
        let e = call(&mut s, "inequality_region", args).err().unwrap().to_string();
        assert!(e.contains(needle), "{e} vs {needle}");
    }
}
