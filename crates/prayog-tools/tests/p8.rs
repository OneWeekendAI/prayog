//! `undefined_region` lint (GAPS #9): NaN, infinite or pole regions inside a plotted range.
use prayog_tools::{call, MemIo, Outcome, Session};
use serde_json::{json, Value};

fn run(s: &mut Session, tool: &str, args: Value) -> Outcome {
    call(s, tool, args).unwrap_or_else(|e| panic!("{tool} failed: {e}"))
}
fn scene() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    run(&mut s, "scene_new", json!({"title": "T"}));
    run(&mut s, "layout_axes", json!({"id": "ax", "x_range": [-4, 6, 1], "y_range": [-5, 5, 1], "rect": [100, 100, 1000, 500], "reveal": true}));
    s
}
fn undefined(s: &mut Session) -> Vec<String> {
    run(s, "lint_scene", json!({})).data["issues"].as_array().unwrap().iter().filter(|i| i["code"] == "undefined_region").map(|i| i["message"].as_str().unwrap().to_string()).collect()
}
fn graph(s: &mut Session, expr: &str, range: Value) {
    run(s, "graph_function", json!({"on": "ax", "expr": expr, "x_range": range, "reveal": true}));
}

#[test]
fn one_over_x_warns_near_zero() {
    let mut s = scene();
    graph(&mut s, "1/x", json!([-3, 3]));
    let m = undefined(&mut s);
    assert_eq!(m.len(), 1, "{m:?}");
    assert!(m[0].contains("1/x") && m[0].contains("near x=0"), "{m:?}");
}

#[test]
fn sqrt_warns_on_negative_half() {
    let mut s = scene();
    graph(&mut s, "sqrt(x)", json!([-3, 3]));
    let m = undefined(&mut s);
    assert_eq!(m.len(), 1, "{m:?}");
    assert!(m[0].contains("on [-3, 0)"), "{m:?}");
}

#[test]
fn tan_warns_near_both_poles() {
    let mut s = scene();
    graph(&mut s, "tan(x)", json!([-2, 2]));
    let m = undefined(&mut s);
    assert_eq!(m.len(), 1, "{m:?}");
    assert!(m[0].contains("near x=-1.57") && m[0].contains("near x=1.57"), "{m:?}");
}

#[test]
fn defined_formulas_stay_clean() {
    for (expr, range) in [("ln(x)", json!([0.1, 5])), ("sinc(x)", json!([-3, 3])), ("sign(sin(x))", json!([-3, 3])), ("step(x)", json!([-3, 3])), ("floor(x)", json!([-3, 3])), ("sin(x)/x + 1", json!([0.5, 5])), ("1/(x*x+1)", json!([-3, 3]))] {
        let mut s = scene();
        graph(&mut s, expr, range);
        let m = undefined(&mut s);
        assert!(m.is_empty(), "{expr}: {m:?}");
    }
}

#[test]
fn double_pole_without_sign_change_warns() {
    let mut s = scene();
    graph(&mut s, "1/(x*x)", json!([-3, 3]));
    assert_eq!(undefined(&mut s).len(), 1);
}

#[test]
// test data uses intentionally truncated literals, not exact constants.
#[allow(clippy::approx_constant)]
fn parametric_with_undefined_part_warns() {
    let mut s = scene();
    run(&mut s, "graph_parametric", json!({"on": "ax", "x": "s", "y": "sqrt(s)", "s_range": [-2, 2], "reveal": true}));
    let m = undefined(&mut s);
    assert_eq!(m.len(), 1, "{m:?}");
    assert!(m[0].contains("on [-2, 0)"), "{m:?}");
    // fully defined curve: clean
    let mut c = scene();
    run(&mut c, "graph_parametric", json!({"on": "ax", "x": "cos(s)", "y": "sin(s)", "s_range": [0, 6.28], "reveal": true}));
    assert!(undefined(&mut c).is_empty());
}

#[test]
fn tracker_driven_range_is_checked_at_scene_times() {
    let mut s = scene();
    run(&mut s, "var_add", json!({"name": "k", "value": 0.5}));
    graph(&mut s, "1/(x-2)", json!([0, "k"]));
    assert!(undefined(&mut s).is_empty(), "k stays below the pole");
    run(&mut s, "anim_tween_var", json!({"var": "k", "from": 0.5, "to": 4, "duration": 2, "start": 0}));
    let m = undefined(&mut s);
    assert_eq!(m.len(), 1, "{m:?}");
    assert!(m[0].contains("near x=2"), "{m:?}");
}

#[test]
fn autofix_leaves_it_with_a_reason() {
    let mut s = scene();
    graph(&mut s, "1/x", json!([-3, 3]));
    let o = run(&mut s, "lesson_autofix", json!({}));
    let rem = o.data["remaining"].as_array().unwrap();
    let it = rem.iter().find(|i| i["code"] == "undefined_region").expect("remains");
    assert!(it["reason"].as_str().unwrap().contains("narrow x_range"), "{it}");
}

#[test]
fn shipped_scenes_have_no_undefined_regions() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let mut files = vec![format!("{root}/projects/maths/fourier/scene.json")];
    for e in std::fs::read_dir(format!("{root}/web/src/scenes")).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "json") {
            files.push(p.to_string_lossy().into_owned());
        }
    }
    assert!(files.len() >= 5, "{files:?}");
    for f in files {
        let mut io = MemIo::default();
        io.0.insert("sc".into(), std::fs::read_to_string(&f).unwrap());
        let mut s = Session::new(Box::new(io));
        s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
        run(&mut s, "scene_open", json!({"name": "sc"}));
        let m = undefined(&mut s);
        assert!(m.is_empty(), "{f}: {m:?}");
    }
}
