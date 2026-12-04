//! riemann / double_integral3d: closed-form integrals, exact midpoint sums on linear f, convergence, the tool.
use prayog_tools::riemann::*;
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * b.abs().max(1.0)
}

#[test]
fn xy_over_2_by_3_is_nine() {
    let f = |x: f64, y: f64| x * y;
    assert!(close(integral(&f, [0.0, 2.0], [0.0, 3.0]), 9.0));
    assert_eq!(rational_text(9.0), Some("9".into()));
    // x^2 + y^2 over [0,1]^2 = 2/3
    let g = |x: f64, y: f64| x * x + y * y;
    assert!(close(integral(&g, [0.0, 1.0], [0.0, 1.0]), 2.0 / 3.0));
    assert_eq!(rational_text(2.0 / 3.0), Some("2/3".into()));
    // sin x cos y over [0, pi] x [0, pi/2] = 2 * 1
    let h = |x: f64, y: f64| x.sin() * y.cos();
    assert!(close(integral(&h, [0.0, std::f64::consts::PI], [0.0, std::f64::consts::FRAC_PI_2]), 2.0));
}

#[test]
fn midpoint_sum_of_a_linear_function_is_exact_on_any_grid() {
    // f = x + y over [0,2] x [0,3]: integral = 3 * 2 + 2 * 4.5 = 15
    let f = |x: f64, y: f64| x + y;
    for (n, m) in [(1, 1), (2, 3), (4, 4), (5, 7)] {
        let s = riemann_sum(&f, [0.0, 2.0], [0.0, 3.0], n, m, Rule::Midpoint);
        assert!(close(s, 15.0), "{n}x{m}: {s}");
    }
}

#[test]
fn left_and_right_sums_of_x_plus_y_have_the_known_offsets() {
    // left: sum = 15 - (dx/2 + dy/2) * area, right: 15 + the same, with area 6
    let f = |x: f64, y: f64| x + y;
    let (n, m) = (4, 6);
    let (dx, dy) = (2.0 / n as f64, 3.0 / m as f64);
    let l = riemann_sum(&f, [0.0, 2.0], [0.0, 3.0], n, m, Rule::Left);
    let r = riemann_sum(&f, [0.0, 2.0], [0.0, 3.0], n, m, Rule::Right);
    assert!(close(l, 15.0 - (dx + dy) / 2.0 * 6.0), "{l}");
    assert!(close(r, 15.0 + (dx + dy) / 2.0 * 6.0), "{r}");
}

#[test]
fn midpoint_sum_of_xy_on_a_grid_matches_the_hand_value() {
    // 2 x 3 grid over [0,2] x [0,3]: x samples 0.5, 1.5; y samples 0.5, 1.5, 2.5; sum(x) sum(y) dA = 2 * 4.5 * 1 = 9 (exact: rule is separable and linear in each)
    let f = |x: f64, y: f64| x * y;
    assert!(close(riemann_sum(&f, [0.0, 2.0], [0.0, 3.0], 2, 3, Rule::Midpoint), 9.0));
    // 1 x 1: f(1, 1.5) * 6 = 9 as well; left rule with 1 x 1 is f(0,0) = 0
    assert!(close(riemann_sum(&f, [0.0, 2.0], [0.0, 3.0], 1, 1, Rule::Left), 0.0));
    assert!(close(riemann_sum(&f, [0.0, 2.0], [0.0, 3.0], 1, 1, Rule::Right), 36.0)); // f(2, 3) * 6
}

#[test]
fn sums_converge_as_n_grows() {
    let f = |x: f64, y: f64| (x * y).sin() + x * x;
    let (xr, yr) = ([0.0, 2.0], [0.0, 1.5]);
    let exact = integral(&f, xr, yr);
    for rule in [Rule::Midpoint, Rule::Left, Rule::Right] {
        let mut prev = f64::MAX;
        for n in [2usize, 4, 8, 16, 32, 64] {
            let err = (riemann_sum(&f, xr, yr, n, n, rule) - exact).abs();
            assert!(err < prev, "{rule:?} n={n}: {err} !< {prev}");
            prev = err;
        }
        assert!(prev < if rule == Rule::Midpoint { 1e-3 } else { 0.2 }, "{rule:?} final error {prev}");
    }
    // left and right converge as 1 / n: doubling n halves the error
    let le = |n: usize| (riemann_sum(&f, xr, yr, n, n, Rule::Left) - exact).abs();
    assert!((le(32) / le(64) - 2.0).abs() < 0.3, "ratio {}", le(32) / le(64));
    // midpoint converges as 1 / n^2: halving the cell size quarters the error
    let e1 = (riemann_sum(&f, xr, yr, 10, 10, Rule::Midpoint) - exact).abs();
    let e2 = (riemann_sum(&f, xr, yr, 20, 20, Rule::Midpoint) - exact).abs();
    assert!((e1 / e2 - 4.0).abs() < 0.5, "ratio {}", e1 / e2);
}

fn setup() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    s
}
fn run(s: &mut Session, tool: &str, args: Value) -> Outcome {
    call(s, tool, args).unwrap_or_else(|e| panic!("{tool} failed: {e}"))
}

#[test]
fn tool_reads_out_sum_and_exact_value() {
    let mut s = setup();
    let o = run(&mut s, "double_integral3d", json!({"expr": "x*y", "x_range": [0, 2], "y_range": [0, 3], "n": 6, "m": 9}));
    assert!(close(o.data["exact"].as_f64().unwrap(), 9.0));
    assert_eq!(o.data["exact_text"], "9");
    assert_eq!(o.data["columns"], 54);
    assert!(close(o.data["riemann_sum"].as_f64().unwrap(), 9.0)); // midpoint of x*y is exact on a separable linear grid
    let o = run(&mut s, "double_integral3d", json!({"id": "l", "expr": "x+y", "x_range": [0, 2], "y_range": [0, 3], "n": 4, "m": 4, "rule": "left"}));
    let (dx, dy) = (0.5, 0.75);
    assert!(close(o.data["riemann_sum"].as_f64().unwrap(), 15.0 - (dx + dy) / 2.0 * 6.0));
    assert!(o.data["error"].as_f64().unwrap() < 0.0);
}

#[test]
fn tool_animation_refines_towards_the_integral() {
    let mut s = setup();
    let o = run(&mut s, "double_integral3d", json!({"expr": "x^2 + y^2", "x_range": [0, 1], "y_range": [0, 1], "n": 12, "rule": "left", "animate": {"duration": 3, "frames": 6}}));
    let steps = o.data["steps"].as_array().unwrap();
    assert!(steps.len() >= 4, "{steps:?}");
    let exact = 2.0 / 3.0;
    let errs: Vec<f64> = steps.iter().map(|s| (s["sum"].as_f64().unwrap() - exact).abs()).collect();
    assert!(errs.windows(2).all(|w| w[1] < w[0]), "{errs:?}");
    let ns: Vec<u64> = steps.iter().map(|s| s["n"].as_u64().unwrap()).collect();
    assert!(ns.windows(2).all(|w| w[1] > w[0]) && *ns.last().unwrap() == 12, "{ns:?}");
    assert_eq!(o.data["frames"].as_u64().unwrap() as usize, steps.len());
}

#[test]
fn tool_rejects_bad_input() {
    let mut s = setup();
    assert!(call(&mut s, "double_integral3d", json!({"expr": "x*y", "n": 0})).is_err());
    assert!(call(&mut s, "double_integral3d", json!({"expr": "x*y", "n": 99})).is_err());
    assert!(call(&mut s, "double_integral3d", json!({"expr": "x*y", "rule": "trapezoid"})).is_err());
    assert!(call(&mut s, "double_integral3d", json!({"expr": "1/(x-1)", "x_range": [0, 2]})).is_err());
    assert!(call(&mut s, "double_integral3d", json!({"expr": "x*y", "x_range": [2, 0]})).is_err());
}
