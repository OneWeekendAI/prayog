//! FTC minor gap fixes: no-outline fills (5), Riemann counter in sync with its list (8), tangent slope triangle (11).
use prayog_core::{frame, Item, Scene};
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn all_on() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    s
}
fn run(s: &mut Session, tool: &str, args: Value) -> Outcome {
    call(s, tool, args).unwrap_or_else(|e| panic!("{tool} failed: {e}"))
}
fn scene(s: &Session) -> Scene {
    serde_json::from_value(s.scene().clone()).unwrap()
}

// ---------------------------------------------------------------- gap 5

#[test]
fn graph_area_can_fill_without_an_outline() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({}));
    run(&mut s, "layout_axes", json!({"id": "ax", "x_range": [0, 4, 1], "y_range": [0, 4, 1], "rect": [200, 100, 600, 400], "reveal": true}));
    run(&mut s, "graph_function", json!({"id": "f", "on": "ax", "expr": "x", "reveal": true}));
    run(&mut s, "graph_area", json!({"id": "ar", "graph": "f", "from": 0, "to": 3, "style": {"width": 0}, "reveal": true}));
    let sc = scene(&s);
    let items = frame(&sc, 4.0);
    let filled = items.iter().filter(|i| matches!(i, Item::Path { fill: Some(_), .. })).count();
    assert!(filled > 0, "the fill is drawn");
    let closed_stroked = items.iter().filter(|i| matches!(i, Item::Path { closed: true, width, .. } if *width > 0.0)).count();
    assert_eq!(closed_stroked, 0, "no closed outline path around the area");
    // negative widths are still rejected
    assert!(call(&mut s, "style_set", json!({"ids": ["ar"], "style": {"width": -1}})).is_err());
}

// ---------------------------------------------------------------- gap 8

#[test]
fn riemann_counter_follows_the_list_not_the_tween() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({}));
    run(&mut s, "recipe_riemann_convergence", json!({}));
    let sc = scene(&s);
    let dur = s.scene()["duration"].as_f64().unwrap();
    let mut checked = 0;
    let mut t = 0.0;
    while t < dur {
        let items = frame(&sc, t);
        let mut label: Option<u32> = None;
        let mut rows: Vec<u32> = vec![];
        for i in &items {
            if let Item::Text { text, opacity, .. } = i {
                if *opacity <= 0.0 {
                    continue;
                }
                if let Some(rest) = text.strip_prefix("n = ") {
                    let num: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
                    let v: u32 = num.parse().unwrap();
                    if text.ends_with("rectangles") {
                        label = Some(v);
                    } else if text.contains("sum") {
                        rows.push(v);
                    }
                }
            }
        }
        if let (Some(l), Some(m)) = (label, rows.iter().max()) {
            assert_eq!(l, *m, "t={t}: counter says {l} but the list has reached {m}");
            checked += 1;
        }
        t += 0.1;
    }
    assert!(checked > 20, "the check ran on {checked} frames");
}

// ---------------------------------------------------------------- gap 11

#[test]
fn tangent_triangle_follows_the_tangent_as_x_moves() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({}));
    run(&mut s, "var_add", json!({"name": "X", "value": 1.0}));
    run(&mut s, "layout_axes", json!({"id": "ax", "x_range": [0, 6, 1], "y_range": [0, 40, 10], "rect": [200, 100, 600, 400], "reveal": true}));
    run(&mut s, "graph_function", json!({"id": "f", "on": "ax", "expr": "x^2", "reveal": true}));
    run(&mut s, "graph_tangent_triangle", json!({"id": "tt", "graph": "f", "x": "X", "run": 1, "labels": true, "reveal": true}));
    run(&mut s, "anim_tween_var", json!({"var": "X", "from": 1, "to": 3, "start": 6, "duration": 2, "ease": "linear"}));
    let sc = scene(&s);
    for (t, x) in [(5.5, 1.0), (7.0, 2.0), (8.5, 3.0)] {
        let items = frame(&sc, t);
        let tri = items
            .iter()
            .find_map(|i| match i {
                Item::Path { points, closed: true, fill: None, width, .. } if *width > 0.0 && points.len() == 3 => Some(points.clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("triangle drawn at t={t}"));
        let (px, py) = (600.0 / 6.0, 400.0 / 40.0);
        let run_px = (tri[1][0] - tri[0][0]) as f64;
        let rise_px = (tri[0][1] - tri[2][1]) as f64;
        assert!((run_px - px).abs() < 0.5, "run is one x unit at t={t}: {run_px}");
        assert!(((rise_px / py) / (run_px / px) - 2.0 * x).abs() < 0.01, "slope {} at X={x}", (rise_px / py) / (run_px / px));
    }
    let texts: Vec<String> = frame(&sc, 8.5).into_iter().filter_map(|i| if let Item::Text { text, .. } = i { Some(text) } else { None }).collect();
    assert!(texts.iter().any(|t| t.starts_with("run = ")) && texts.iter().any(|t| t.starts_with("rise = ")), "{texts:?}");
    assert!(texts.iter().any(|t| t == "rise = 6.00"), "{texts:?}");
}
