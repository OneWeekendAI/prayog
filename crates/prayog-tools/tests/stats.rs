//! scatter_fit and distribution: closed-form checks (hand-computed constants) through the tool interface.
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn all_on() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    run(&mut s, "scene_new", json!({}));
    s
}
fn run(s: &mut Session, tool: &str, args: Value) -> Outcome {
    call(s, tool, args).unwrap_or_else(|e| panic!("{tool} failed: {e}"))
}
fn has(s: &Session, id: &str) -> bool {
    s.scene()["objects"].as_array().unwrap().iter().any(|o| o["id"] == id)
}
fn num(v: &Value) -> f64 {
    v.as_f64().unwrap()
}
fn f(v: &Value) -> Vec<f64> {
    v.as_array().unwrap().iter().map(num).collect()
}

#[test]
fn fit_matches_hand_computation() {
    // (1,2),(2,3),(3,5),(4,4),(5,6): xbar 3, ybar 4, sxx 10, sxy 9, syy 10 -> slope 0.9, intercept 4 - 0.9*3 = 1.3, r = 9/10, r2 = 0.81
    // fitted values 2.2, 3.1, 4.0, 4.9, 5.8 -> residuals -0.2, -0.1, 1.0, -0.9, 0.2 (sum 0)
    let mut s = all_on();
    let o = run(&mut s, "scatter_fit", json!({"points": [[1, 2], [2, 3], [3, 5], [4, 4], [5, 6]], "id": "sf"}));
    let d = &o.data;
    assert!((num(&d["slope"]) - 0.9).abs() < 1e-9 && (num(&d["intercept"]) - 1.3).abs() < 1e-9);
    assert!((num(&d["r"]) - 0.9).abs() < 1e-9 && (num(&d["r2"]) - 0.81).abs() < 1e-9);
    for (g, w) in f(&d["residuals"]).iter().zip([-0.2, -0.1, 1.0, -0.9, 0.2]) {
        assert!((g - w).abs() < 1e-9, "{g} vs {w}");
    }
    assert!(num(&d["sum_residuals"]).abs() < 1e-9);
    assert!(d["label"].as_str().unwrap().contains("y = 0.90x + 1.30"), "{}", d["label"]);
    for id in ["sf_pt0", "sf_pt4", "sf_fit", "sf_res0", "sf_res4", "sf_label", "sf"] {
        assert!(has(&s, id), "{id}");
    }
}

#[test]
fn perfect_and_anti_lines() {
    let mut s = all_on();
    let o = run(&mut s, "scatter_fit", json!({"points": [[0, 1], [1, 3], [2, 5], [3, 7]], "id": "up"}));
    assert!((num(&o.data["r"]) - 1.0).abs() < 1e-12 && (num(&o.data["slope"]) - 2.0).abs() < 1e-12 && (num(&o.data["intercept"]) - 1.0).abs() < 1e-12);
    assert!(!has(&s, "up_res0"), "zero residuals draw no segment");
    let o = run(&mut s, "scatter_fit", json!({"points": [[0, 7], [1, 5], [2, 3], [3, 1]], "id": "dn", "residuals": false}));
    assert!((num(&o.data["r"]) + 1.0).abs() < 1e-12 && (num(&o.data["slope"]) + 2.0).abs() < 1e-12);
    assert!(!has(&s, "dn_res0"));
}

#[test]
fn quadratic_and_exponential() {
    let mut s = all_on();
    // y = x^2 - 2x + 3 exactly
    let o = run(&mut s, "scatter_fit", json!({"points": [[0, 3], [1, 2], [2, 3], [3, 6], [4, 11]], "fit": "quadratic", "id": "q"}));
    let c = f(&o.data["coefficients"]);
    assert!((c[0] - 1.0).abs() < 1e-9 && (c[1] + 2.0).abs() < 1e-9 && (c[2] - 3.0).abs() < 1e-9);
    assert!((num(&o.data["r2"]) - 1.0).abs() < 1e-9);
    // y = 2 e^(0.5 x): 2, 3.2974425, 5.4365637, 8.9633, ...
    let pts: Vec<Value> = (0..4).map(|x| json!([x, 2.0 * (0.5 * f64::from(x)).exp()])).collect();
    let o = run(&mut s, "scatter_fit", json!({"points": pts, "fit": "exponential", "id": "e"}));
    let c = f(&o.data["coefficients"]);
    assert!((c[0] - 2.0).abs() < 1e-9 && (c[1] - 0.5).abs() < 1e-9);
    assert!(call(&mut s, "scatter_fit", json!({"points": [[1, 1], [1, 2]]})).is_err());
}

#[test]
fn binomial_pmf_closed_form() {
    let mut s = all_on();
    let o = run(&mut s, "distribution", json!({"kind": "binomial", "n": 4, "p": 0.5, "id": "b"}));
    let pmf = f(&o.data["pmf"]);
    for (g, w) in pmf.iter().zip([1.0, 4.0, 6.0, 4.0, 1.0]) {
        assert!((g - w / 16.0).abs() < 1e-12);
    }
    // bar heights proportional to the pmf (1 : 4 : 6)
    let h = |k: usize| s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == format!("b_bar{k}")).unwrap()["points"][2][1].clone();
    let h = |k: usize| match h(k) { Value::String(t) => t.parse::<f64>().unwrap(), v => v.as_f64().unwrap() };
    assert!((h(1) / h(0) - 4.0).abs() < 1e-6 && (h(2) / h(0) - 6.0).abs() < 1e-6);
    // C(10,3) 0.3^3 0.7^7 = 120 * 0.027 * 0.0823543 = 0.266827932
    let o = run(&mut s, "distribution", json!({"kind": "binomial", "n": 10, "p": 0.3, "a": 2, "b": 4, "id": "c"}));
    let pmf = f(&o.data["pmf"]);
    assert!((pmf[3] - 0.266827932).abs() < 1e-9);
    assert!((pmf.iter().sum::<f64>() - 1.0).abs() < 1e-12);
    // P(2..4) = 0.233474441 + 0.266827932 + 0.200120949
    assert!((num(&o.data["probability"]) - 0.700423322).abs() < 1e-8, "{}", o.data["probability"]);
    assert!(has(&s, "c_curve") && has(&s, "c_prob"));
}

#[test]
fn normal_probability_and_markers() {
    let mut s = all_on();
    let o = run(&mut s, "distribution", json!({"kind": "normal", "a": -1, "b": 1, "id": "n"}));
    assert!((num(&o.data["probability"]) - 0.6826894921).abs() < 1e-9);
    for id in ["n_curve", "n_shade", "n_mu", "n_sigp1", "n_sigm3", "n_prob"] {
        assert!(has(&s, id), "{id}");
    }
    let o = run(&mut s, "distribution", json!({"kind": "normal", "mu": 100, "sigma": 15, "b": 100, "id": "iq"}));
    assert!((num(&o.data["probability"]) - 0.5).abs() < 1e-12);
    assert!(call(&mut s, "distribution", json!({"kind": "normal", "sigma": 0})).is_err());
}

#[test]
fn live_fit_label_follows_a_moving_point() {
    use prayog_core::expr::Expr;
    let mut s = all_on();
    run(&mut s, "var_add", json!({"name": "m", "value": 0}));
    // points (1,2),(2,3),(3,5),(4,4),(5,6+m): at m = 0 slope 0.9 (sxx 10, sxy 9); at m = 5 the last y is 11,
    // ybar 5, sxy = (-2)(2-5)+(-1)(3-5)+0+(1)(4-5)+(2)(11-5) = 6+2-1+12 = 19 -> slope 1.9, intercept 5 - 5.7 = -0.7
    let o = run(&mut s, "scatter_fit", json!({"points": [[1, 2], [2, 3], [3, 5], [4, 4], [5, "6+m"]], "y_range": [0, 12], "id": "lf"}));
    assert!((num(&o.data["slope"]) - 0.9).abs() < 1e-9);
    let tpl = s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == "lf_label").unwrap().clone();
    let tpl = tpl.to_string();
    // collect the {expr:.2f} parts of the template and evaluate them at a variable value
    let text_at = |m: f64| -> Vec<f64> {
        let t = tpl.split("\"template\":\"").nth(1).or_else(|| tpl.split("\"text\":\"").nth(1)).expect("template").to_string();
        let t = t.split('"').next().unwrap().to_string();
        let mut out = vec![];
        let mut rest = t.as_str();
        while let Some(i) = rest.find('{') {
            let j = rest[i..].find(":.2f}").expect("spec") + i;
            out.push(Expr::parse(&rest[i + 1..j]).unwrap().eval(&[("m", m)]).unwrap());
            rest = &rest[j + 5..];
        }
        out
    };
    let before = text_at(0.0);
    assert!((before[0] - 0.9).abs() < 1e-9 && (before[1] - 1.3).abs() < 1e-9 && (before[2] - 0.9).abs() < 1e-9, "{before:?}");
    let after = text_at(5.0);
    assert!((after[0] - 1.9).abs() < 1e-9, "{after:?}");
    // intercept 5 - 1.9 * 3 = -0.7 (shown as its own number, so the sign is always right)
    assert!((after[1] + 0.7).abs() < 1e-9, "{after:?}");
    assert!(before != after);
    // the points follow too
    obj_exists(&s, "lf_pt4");
}

fn obj_exists(s: &Session, id: &str) {
    assert!(has(s, id), "{id}");
}
