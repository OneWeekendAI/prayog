//! sequence (cobweb / staircase / partial_sums): closed-form checks through the tool interface.
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn setup(xr: Value, yr: Value) -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    run(&mut s, "scene_new", json!({}));
    run(&mut s, "layout_axes", json!({"id": "ax", "x_range": xr, "y_range": yr, "rect": [200, 60, 600, 500]}));
    s
}
fn run(s: &mut Session, tool: &str, args: Value) -> Outcome {
    call(s, tool, args).unwrap_or_else(|e| panic!("{tool} failed: {e}"))
}
fn seq(xr: Value, yr: Value, args: Value) -> (Outcome, Session) {
    let mut s = setup(xr, yr);
    let mut a = json!({"axes": "ax", "id": "q"});
    for (k, v) in args.as_object().unwrap() {
        a[k] = v.clone();
    }
    let o = run(&mut s, "sequence", a);
    (o, s)
}
fn f(v: &Value) -> f64 {
    v.as_f64().unwrap()
}
fn has(s: &Session, id: &str) -> bool {
    s.scene()["objects"].as_array().unwrap().iter().any(|o| o["id"] == id)
}

#[test]
fn cobweb_cos_converges_to_dottie() {
    let (o, s) = seq(json!([0, 1.5, 0.5]), json!([0, 1.5, 0.5]), json!({"mode": "cobweb", "f": "cos(x)", "x0": 1, "steps": 60}));
    let d = &o.data;
    assert_eq!(d["converges"], true);
    assert!((f(&d["limit"]) - 0.7390851332).abs() < 1e-6);
    let orbit = d["orbit"].as_array().unwrap();
    assert_eq!(orbit.len(), 61);
    assert!((f(orbit.last().unwrap()) - 0.7390851332).abs() < 1e-6);
    let fp = d["fixed_points"].as_array().unwrap();
    assert!(fp.iter().any(|p| (f(p) - 0.7390851332).abs() < 1e-6), "{fp:?}");
    assert_eq!(fp.len(), 1);
    for id in ["q_f", "q_diag", "q_w1", "q_w60", "q_fp1", "q"] {
        assert!(has(&s, id), "missing {id}");
    }
}

#[test]
fn cobweb_linear_limit_two() {
    let (o, _) = seq(json!([0, 4, 1]), json!([0, 4, 1]), json!({"mode": "cobweb", "f": "x/2+1", "x0": 0, "steps": 10}));
    assert_eq!(o.data["converges"], true);
    assert!((f(&o.data["limit"]) - 2.0).abs() < 1e-6);
    let fp = o.data["fixed_points"].as_array().unwrap();
    assert_eq!(fp.len(), 1);
    assert!((f(&fp[0]) - 2.0).abs() < 1e-6);
    // x_1 = 1, x_2 = 1.5
    assert!((f(&o.data["orbit"][2]) - 1.5).abs() < 1e-12);
}

#[test]
fn cobweb_logistic_period_two_does_not_converge() {
    let (o, _) = seq(json!([0, 1, 0.25]), json!([0, 1, 0.25]), json!({"mode": "cobweb", "f": "3.2*x*(1-x)", "x0": 0.3, "steps": 40}));
    assert_eq!(o.data["converges"], false);
    assert!(o.data["limit"].is_null());
    // fixed points 0 and 1 - 1/3.2
    let fp: Vec<f64> = o.data["fixed_points"].as_array().unwrap().iter().map(f).collect();
    assert!(fp.iter().any(|p| p.abs() < 1e-6) && fp.iter().any(|p| (p - 0.6875).abs() < 1e-6), "{fp:?}");
    // the tail alternates between ~0.5130445 and ~0.7994555
    let orbit = o.data["orbit"].as_array().unwrap();
    let (a, b) = (f(&orbit[39]), f(&orbit[40]));
    let (lo, hi) = (a.min(b), a.max(b));
    assert!((lo - 0.5130445).abs() < 1e-5 && (hi - 0.7994555).abs() < 1e-5, "{a} {b}");
}

#[test]
fn staircase_one_over_n_eps_index() {
    let (o, s) = seq(json!([0, 20, 5]), json!([0, 1, 0.25]), json!({"mode": "staircase", "formula": "1/n", "limit": 0, "eps": 0.1, "terms": 20}));
    // 1/10 = 0.1 is NOT strictly inside; 1/11 and everything later is
    assert_eq!(o.data["n_eps"], 11);
    assert!(has(&s, "q_band") && has(&s, "q_neps") && has(&s, "q_pt1"));
    let (o2, _) = seq(json!([0, 20, 5]), json!([0, 1, 0.25]), json!({"mode": "staircase", "formula": "1/n", "limit": 0, "eps": 0.05, "terms": 20}));
    assert_eq!(o2.data["n_eps"], 21);
}

#[test]
fn staircase_geometric_two_halves_power() {
    let (o, _) = seq(json!([0, 12, 2]), json!([0, 2, 0.5]), json!({"mode": "staircase", "formula": "2*(1/2)^n", "start": 0, "terms": 10, "limit": 0, "eps": 0.01}));
    let t = o.data["terms"].as_array().unwrap();
    assert!((f(&t[3]) - 0.25).abs() < 1e-12);
    assert_eq!(o.data["progression"]["kind"], "geometric");
    assert!((f(&o.data["progression"]["r"]) - 0.5).abs() < 1e-12);
    assert!((f(&o.data["sum_inf"]) - 4.0).abs() < 1e-9);
    // 2 (1/2)^n < 0.01  <=>  n >= 8
    assert_eq!(o.data["n_eps"], 8);
}

#[test]
fn staircase_recurrence_matches_explicit() {
    let (o, _) = seq(json!([0, 10, 1]), json!([0, 3, 1]), json!({"mode": "staircase", "f": "x/2+1", "a0": 0, "start": 0, "terms": 10, "limit": 2, "eps": 0.01}));
    let t = o.data["terms"].as_array().unwrap();
    assert!((f(&t[3]) - 1.75).abs() < 1e-12);
    // 2 - a_n = 2^(1-n) < 0.01  <=>  n >= 8
    assert_eq!(o.data["n_eps"], 8);
}

#[test]
fn arithmetic_progression_sum() {
    let (o, _) = seq(json!([0, 10, 1]), json!([0, 25, 5]), json!({"mode": "staircase", "formula": "a+d*n", "values": {"a": 3, "d": 2}, "start": 0, "terms": 10}));
    assert_eq!(o.data["progression"]["kind"], "arithmetic");
    assert!((f(&o.data["sum_n"]) - 120.0).abs() < 1e-9);
    assert!((f(&o.data["sums"][9]) - 120.0).abs() < 1e-9);
}

#[test]
fn geometric_progression_sum() {
    let (o, _) = seq(json!([0, 10, 1]), json!([0, 2, 0.5]), json!({"mode": "staircase", "formula": "a*r^n", "values": {"a": 1, "r": 0.5}, "start": 0, "terms": 5}));
    assert_eq!(o.data["progression"]["kind"], "geometric");
    assert!((f(&o.data["sum_n"]) - 1.9375).abs() < 1e-12);
    let (o2, _) = seq(json!([0, 40, 5]), json!([0, 2, 0.5]), json!({"mode": "staircase", "formula": "a*r^n", "values": {"a": 1, "r": 0.5}, "start": 0, "terms": 40}));
    assert!((f(&o2.data["sums"][39]) - 2.0).abs() < 1e-9);
    assert!((f(&o2.data["sum_inf"]) - 2.0).abs() < 1e-12);
}

#[test]
fn partial_sums_of_halves() {
    let (o, s) = seq(json!([0, 11, 1]), json!([0, 1.2, 0.2]), json!({"mode": "partial_sums", "formula": "1/2^n", "terms": 10, "limit": 1}));
    let sums = o.data["sums"].as_array().unwrap();
    assert_eq!(sums.len(), 10);
    assert!((f(&sums[9]) - (1.0 - 2f64.powi(-10))).abs() < 1e-12);
    assert!((f(&sums[0]) - 0.5).abs() < 1e-12);
    for id in ["q_bar1", "q_bar10", "q_limit"] {
        assert!(has(&s, id), "missing {id}");
    }
    // bar 3 has height S_3 = 0.875 in axes units
    let bar = s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == "q_bar3").unwrap().clone();
    assert!(bar.to_string().contains("0.875"), "{bar}");
}

#[test]
fn bad_input_errors() {
    let mut s = setup(json!([0, 2, 1]), json!([0, 2, 1]));
    for args in [
        json!({"mode": "cobweb", "axes": "ax", "f": "cos(x)", "x0": 5}),
        json!({"mode": "cobweb", "axes": "ax", "f": "cos(x)"}),
        json!({"mode": "staircase", "axes": "ax", "formula": "1/n", "eps": 0.1}),
        json!({"mode": "spiral", "axes": "ax"}),
    ] {
        assert!(call(&mut s, "sequence", args.clone()).is_err(), "{args}");
    }
}

/// Height of the bar `id` (top edge y of its polygon) at time `t`, evaluating its expression with the tracker values.
fn bar_height(s: &Session, id: &str, t: f64) -> f64 {
    let o = s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == id).unwrap().clone();
    let pts = o["points"].as_array().unwrap_or_else(|| panic!("no points on {o}"));
    let src = pts[2][1].as_str().map(String::from).unwrap_or_else(|| pts[2][1].to_string());
    let e = prayog_core::expr::Expr::parse(&src).unwrap();
    let vars: Vec<(String, f64)> = s.scene()["trackers"].as_object().unwrap().keys().map(|k| (k.clone(), prayog_tools::tools::anim::var_at(s.scene(), k, t))).collect();
    let refs: Vec<(&str, f64)> = vars.iter().map(|(k, v)| (k.as_str(), *v)).collect();
    e.eval(&refs).unwrap()
}

#[test]
fn partial_sum_bars_grow_smoothly_through_their_slot() {
    let (o, s) = seq(json!([0, 11, 1]), json!([0, 1.2, 0.2]), json!({"mode": "partial_sums", "formula": "1/2^n", "terms": 10, "step_time": 0.5}));
    let start = f(&o.data["start"]) + 0.6;
    let sums = o.data["sums"].as_array().unwrap();
    // bar 3 (index 2) owns the slot [start + 1.0, start + 1.5]
    let (a, b) = (start + 1.0, start + 1.5);
    let full = f(&sums[2]);
    assert!(bar_height(&s, "q_bar3", a - 0.01).abs() < 1e-9, "nothing before the slot");
    let mid = bar_height(&s, "q_bar3", (a + b) / 2.0);
    assert!(mid > 0.05 * full && mid < 0.95 * full, "mid-slot height {mid} must be between 0 and {full}");
    let q1 = bar_height(&s, "q_bar3", a + 0.125);
    assert!(q1 > 0.0 && q1 < mid, "monotone growth");
    assert!((bar_height(&s, "q_bar3", b + 0.01) - full).abs() < 1e-5, "final height = S_3");
    let last = bar_height(&s, "q_bar10", f(&o.data["end"]));
    assert!((last - f(&sums[9])).abs() < 1e-5, "last bar final = S_10: {last}");
    // a later bar has not started while bar 3 grows
    assert!(bar_height(&s, "q_bar6", (a + b) / 2.0).abs() < 1e-9);
}
