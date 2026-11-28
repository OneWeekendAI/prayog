//! Layout pass: audience sizes (1), pi ticks (2), axis hiding and clipping (3), composition lint and fix (4),
//! autofix keeps labels attached (5).
use prayog_core::{frame, Item, Scene};
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};
use std::f64::consts::PI;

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
fn texts(s: &Session, t: f64) -> Vec<(String, f32)> {
    frame(&scene(s), t)
        .into_iter()
        .filter_map(|i| match i {
            Item::Text { text, size, opacity, .. } if opacity > 0.0 => Some((text, size)),
            _ => None,
        })
        .collect()
}
fn lint(s: &mut Session) -> Vec<(String, Vec<String>)> {
    let o = run(s, "lint_scene", json!({}));
    o.data["issues"].as_array().unwrap().iter().map(|i| (i["code"].as_str().unwrap().to_string(), i["ids"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect())).collect()
}
fn has(issues: &[(String, Vec<String>)], code: &str) -> bool {
    issues.iter().any(|(c, _)| c == code)
}
fn object(s: &Session, id: &str) -> Value {
    s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == id).cloned().unwrap_or_else(|| panic!("no object {id}"))
}

// ---------------------------------------------------------------- 1. audience

#[test]
fn audience_scales_default_sizes() {
    for (aud, caption, value, tick) in [("primary", 38.0, 40.0, 32.0), ("secondary", 28.0, 30.0, 24.0), ("university", 24.0, 26.0, 22.0)] {
        let mut s = all_on();
        run(&mut s, "scene_new", json!({"audience": aud, "duration": 8}));
        run(&mut s, "text_caption", json!({"id": "cap", "text": "Hello", "reveal": true}));
        run(&mut s, "var_add", json!({"name": "a", "value": 1}));
        run(&mut s, "text_value", json!({"id": "val", "template": "a = {a:.1f}", "at": [640, 300], "reveal": true}));
        run(&mut s, "layout_axes", json!({"id": "ax", "x_range": [0, 4, 1], "y_range": [0, 4, 1], "reveal": true}));
        assert_eq!(object(&s, "cap")["size"], json!(caption), "{aud} caption");
        assert_eq!(object(&s, "val")["size"], json!(value), "{aud} value");
        let sizes: Vec<f32> = texts(&s, 7.0).into_iter().filter(|(t, _)| t == "1" || t == "2").map(|(_, z)| z).collect();
        assert!(!sizes.is_empty() && sizes.iter().all(|z| *z == tick as f32), "{aud} tick labels {sizes:?}");
    }
}

#[test]
fn tick_label_size_is_settable_and_defaults_are_readable_at_720p() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"duration": 8}));
    run(&mut s, "layout_axes", json!({"id": "ax", "x_range": [0, 4, 1], "y_range": [0, 4, 1], "tick_label_size": 31, "reveal": true}));
    assert!(texts(&s, 7.0).iter().filter(|(t, _)| t == "3").all(|(_, z)| *z == 31.0));
    let mut d = all_on();
    run(&mut d, "scene_new", json!({"duration": 8}));
    run(&mut d, "layout_axes", json!({"id": "ax", "x_range": [0, 4, 1], "y_range": [0, 4, 1], "reveal": true}));
    assert!(texts(&d, 7.0).iter().filter(|(t, _)| t == "3").all(|(_, z)| *z >= 24.0), "the default tick size was raised above 20");
    assert!(call(&mut d, "layout_axes", json!({"x_range": [0, 4, 1], "y_range": [0, 4, 1], "tick_label_size": 2})).is_err());
    assert!(call(&mut d, "layout_axes", json!({"x_range": [0, 4, 1], "y_range": [0, 4, 1], "tick_format": "roman"})).is_err());
    assert!(call(&mut d, "scene_settings", json!({"audience": "toddler"})).is_err());
}

#[test]
fn text_too_small_for_audience_is_linted_and_fixed() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"audience": "primary", "duration": 8}));
    run(&mut s, "text_add", json!({"id": "t", "text": "small", "at": [640, 300], "size": 22, "reveal": true}));
    let l = lint(&mut s);
    assert!(l.contains(&("text_too_small_for_audience".to_string(), vec!["t".to_string()])), "{l:?}");
    assert!(!has(&l, "tiny_text"), "22 is not tiny for anyone");
    let o = run(&mut s, "lesson_autofix", json!({}));
    assert!(o.data["fixed"].as_array().unwrap().iter().any(|f| f["code"] == "text_too_small_for_audience"), "{:?}", o.data);
    assert_eq!(object(&s, "t")["size"], json!(26.0));
    // the same text is fine for a university audience
    run(&mut s, "scene_settings", json!({"audience": "university"}));
    run(&mut s, "object_set", json!({"id": "t", "fields": {"size": 22}}));
    assert!(!has(&lint(&mut s), "text_too_small_for_audience"));
    // explicit small tick labels are reported too
    run(&mut s, "layout_axes", json!({"id": "ax", "x_range": [0, 4, 1], "y_range": [0, 4, 1], "tick_label_size": 12, "reveal": true}));
    assert!(lint(&mut s).contains(&("text_too_small_for_audience".to_string(), vec!["ax".to_string()])));
}

// ---------------------------------------------------------------- 2. pi ticks

fn pi_scene(format: Option<&str>, x: [f64; 3]) -> Session {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"duration": 8}));
    let mut a = json!({"id": "ax", "x_range": x, "y_range": [-1, 1, 0.5], "reveal": true});
    if let Some(f) = format {
        a["tick_format"] = json!(f);
    }
    run(&mut s, "layout_axes", a);
    s
}

#[test]
fn auto_ticks_are_multiples_of_pi_for_pi_ranges() {
    let s = pi_scene(None, [-2.0 * PI, 2.0 * PI, 1.0]);
    let labels: Vec<String> = texts(&s, 7.0).into_iter().map(|(t, _)| t).collect();
    for want in ["−2π", "−3π/2", "−π", "−π/2", "0", "π/2", "π", "3π/2", "2π"] {
        assert!(labels.iter().any(|l| l == want), "missing {want} in {labels:?}");
    }
    // plain ranges stay decimal
    let d = pi_scene(None, [0.0, 10.0, 1.0]);
    let l: Vec<String> = texts(&d, 7.0).into_iter().map(|(t, _)| t).collect();
    assert!(l.iter().any(|t| t == "10") && !l.iter().any(|t| t.contains('π')), "{l:?}");
    // decimal switches it off; pi forces it on a range that is not a multiple of pi/2
    let dec: Vec<String> = texts(&pi_scene(Some("decimal"), [-2.0 * PI, 2.0 * PI, 1.0]), 7.0).into_iter().map(|(t, _)| t).collect();
    assert!(!dec.iter().any(|t| t.contains('π')) && dec.iter().any(|t| t == "3"), "{dec:?}");
    let forced: Vec<String> = texts(&pi_scene(Some("pi"), [0.0, 7.0, 1.0]), 7.0).into_iter().map(|(t, _)| t).collect();
    assert!(forced.iter().any(|t| t == "2π"), "{forced:?}");
    // int labels whole numbers only
    let ints: Vec<String> = texts(&pi_scene(Some("int"), [0.0, 2.0, 0.5]), 7.0).into_iter().map(|(t, _)| t).collect();
    assert!(ints.iter().any(|t| t == "1") && !ints.iter().any(|t| t == "0.5" || t == "1.5"), "{ints:?}");
}

// ---------------------------------------------------------------- 3. hide one axis, clipping

#[test]
fn one_axis_can_be_hidden() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"duration": 8}));
    run(&mut s, "layout_axes", json!({"id": "ax", "x_range": [0, 4, 1], "y_range": [0, 40, 10], "show_y_axis": false, "reveal": true}));
    let l: Vec<String> = texts(&s, 7.0).into_iter().map(|(t, _)| t).collect();
    assert!(l.iter().any(|t| t == "3") && !l.iter().any(|t| t == "30"), "{l:?}");
    let sc = scene(&s);
    let lines = frame(&sc, 7.0).iter().filter(|i| matches!(i, Item::Path { width, .. } if *width >= 2.0)).count();
    assert_eq!(lines, 1, "only the x axis line is drawn");
    let mut t = all_on();
    run(&mut t, "scene_new", json!({"duration": 8}));
    run(&mut t, "layout_axes", json!({"id": "ax", "x_range": [0, 4, 1], "y_range": [0, 40, 10], "show_x_axis": false, "reveal": true}));
    let l: Vec<String> = texts(&t, 7.0).into_iter().map(|(t, _)| t).collect();
    assert!(l.iter().any(|t| t == "30") && !l.iter().any(|t| t == "3"), "{l:?}");
}

fn clip_scene(clip: Option<bool>) -> Session {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"duration": 8}));
    let mut a = json!({"id": "ax", "x_range": [-3, 3, 1], "y_range": [-1, 1, 1], "rect": [200, 100, 600, 400], "reveal": true});
    if let Some(c) = clip {
        a["clip"] = json!(c);
    }
    run(&mut s, "layout_axes", a);
    run(&mut s, "graph_function", json!({"id": "g", "on": "ax", "expr": "10*x", "reveal": true}));
    run(&mut s, "graph_function", json!({"id": "h", "on": "ax", "expr": "-10*x", "reveal": true}));
    run(&mut s, "graph_area", json!({"id": "ar", "graph": "g", "other": "h", "from": -2, "to": 2, "reveal": true}));
    run(&mut s, "graph_parametric", json!({"id": "pa", "on": "ax", "x": "3*cos(s)", "y": "3*sin(s)", "s_range": [0, std::f64::consts::TAU], "reveal": true}));
    s
}
fn points_of(s: &Session, id: &str) -> Vec<[f32; 2]> {
    frame(&scene(s), 7.0).into_iter().filter_map(|i| match i { Item::Path { id: pid, points, .. } if pid == id => Some(points), _ => None }).flatten().collect()
}

#[test]
fn graphs_areas_and_parametrics_are_clipped_to_the_axes_box() {
    let s = clip_scene(None);
    for id in ["g", "h", "ar", "pa"] {
        let pts = points_of(&s, id);
        assert!(!pts.is_empty(), "{id} draws");
        for p in &pts {
            assert!(p[0] >= 199.99 && p[0] <= 800.01 && p[1] >= 99.99 && p[1] <= 500.01, "{id} leaves the box at {p:?}");
        }
    }
    // the curve runs right to the edge of the box
    let top = points_of(&s, "g").iter().map(|p| p[1]).fold(f32::MAX, f32::min);
    assert!((top - 100.0).abs() < 0.01, "g reaches the top edge, got {top}");
    // clip: false is the old behaviour (points outside the y range are dropped, so the curve stops short of the edge)
    let u = clip_scene(Some(false));
    let top_u = points_of(&u, "g").iter().map(|p| p[1]).fold(f32::MAX, f32::min);
    assert!(top_u > 100.5, "unclipped curve stops before the edge, got {top_u}");
    let out = points_of(&u, "pa").iter().any(|p| p[1] < 99.0 || p[1] > 501.0 || p[0] < 199.0 || p[0] > 801.0);
    assert!(out, "an unclipped parametric curve leaves the box");
}

#[test]
fn invisible_frames_never_clip() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"duration": 8}));
    run(&mut s, "layout_axes", json!({"id": "fr", "x_range": [0, 4, 1], "y_range": [0, 4, 1], "rect": [200, 100, 400, 400], "show": false}));
    run(&mut s, "graph_parametric", json!({"id": "pa", "on": "fr", "x": "6*cos(s)", "y": "6*sin(s)+2", "s_range": [0, std::f64::consts::TAU], "reveal": true}));
    assert!(points_of(&s, "pa").iter().any(|p| p[0] < 199.0 || p[0] > 601.0));
}

// ---------------------------------------------------------------- 4. composition lint and fix

fn small_axes_scene(rect: Value) -> Session {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"duration": 8}));
    run(&mut s, "layout_axes", json!({"id": "ax", "x_range": [-3, 3, 1], "y_range": [-1, 5, 1], "rect": rect, "reveal": true}));
    run(&mut s, "graph_function", json!({"id": "g", "on": "ax", "expr": "x^2/2", "reveal": true}));
    run(&mut s, "graph_point_on", json!({"id": "pt", "graph": "g", "x": "1.5", "reveal": true}));
    s
}

#[test]
fn small_content_is_linted_and_the_axes_are_enlarged() {
    let mut s = small_axes_scene(json!([540, 280, 200, 160]));
    let l = lint(&mut s);
    assert!(l.contains(&("small_content".to_string(), vec!["ax".to_string()])), "{l:?}");
    let o = run(&mut s, "lesson_autofix", json!({}));
    assert!(o.data["fixed"].as_array().unwrap().iter().any(|f| f["code"] == "small_content"), "{:?}", o.data);
    let rect: Vec<f64> = object(&s, "ax")["rect"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    assert!(rect[2] > 400.0 && rect[3] > 320.0, "axes enlarged: {rect:?}");
    assert!((rect[0] + rect[2] / 2.0 - 640.0).abs() < 40.0, "and centred: {rect:?}");
    assert!(!has(&lint(&mut s), "small_content"));
    // the graph and the point stay on the axes
    assert_eq!(object(&s, "g")["on"], "ax");
    assert_eq!(object(&s, "pt")["on"], "ax");
}

#[test]
fn off_centre_content_is_linted_and_recentred() {
    let mut s = small_axes_scene(json!([20, 60, 560, 600]));
    let l = lint(&mut s);
    assert!(l.contains(&("off_centre".to_string(), vec!["ax".to_string()])), "{l:?}");
    assert!(!has(&l, "small_content"), "{l:?}");
    run(&mut s, "lesson_autofix", json!({}));
    let rect: Vec<f64> = object(&s, "ax")["rect"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    assert!(rect[0] > 250.0, "moved right: {rect:?}");
    assert!(!has(&lint(&mut s), "off_centre"));
    // content that fills the frame, or only sits slightly aside, is fine
    let mut ok = small_axes_scene(json!([100, 90, 1000, 540]));
    let l = lint(&mut ok);
    assert!(!has(&l, "small_content") && !has(&l, "off_centre"), "{l:?}");
}

#[test]
fn recentring_moves_a_free_group_beside_the_axes_and_reports_what_cannot_follow() {
    // a free group over the picture moves with it when only recentring
    let mut s = small_axes_scene(json!([20, 60, 560, 600]));
    run(&mut s, "shape_rect", json!({"id": "box", "at": [300, 300], "width": 60, "height": 40, "anchor": "center", "reveal": true}));
    let before = object(&s, "box");
    run(&mut s, "lesson_autofix", json!({}));
    assert_ne!(object(&s, "box"), before, "the free shape moved with the axes");
    assert!(!has(&lint(&mut s), "off_centre"));
    // when enlarging, a canvas shape over the picture would not follow, so it is reported and nothing changes
    let mut t = small_axes_scene(json!([540, 280, 200, 160]));
    run(&mut t, "shape_rect", json!({"id": "box", "at": [640, 360], "width": 40, "height": 40, "anchor": "center", "reveal": true}));
    let ax = object(&t, "ax");
    let o = run(&mut t, "lesson_autofix", json!({}));
    assert_eq!(object(&t, "ax"), ax, "{:?}", o.data);
    let rem = o.data["remaining"].as_array().unwrap();
    assert!(rem.iter().any(|r| r["code"] == "small_content" && r["reason"].as_str().is_some_and(|w| w.contains("box"))), "{:?}", o.data);
}

#[test]
fn a_short_small_moment_is_not_reported() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"duration": 8}));
    run(&mut s, "layout_axes", json!({"id": "ax", "x_range": [-3, 3, 1], "y_range": [-1, 5, 1], "rect": [540, 280, 200, 160]}));
    run(&mut s, "anim_fade_in", json!({"target": "ax", "start": 1.0, "duration": 0.5}));
    run(&mut s, "anim_fade_out", json!({"target": "ax", "start": 3.0, "duration": 0.5}));
    let l = lint(&mut s);
    assert!(!has(&l, "small_content"), "2 s is not enough: {l:?}");
}

// ---------------------------------------------------------------- 5. labels stay attached

fn two_bars() -> Session {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"duration": 8}));
    run(&mut s, "scene_settings", json!({"audience": "university"}));
    run(&mut s, "shape_rect", json!({"id": "bar", "at": [400, 400], "width": 100, "height": 200, "anchor": "center", "reveal": true}));
    run(&mut s, "text_label", json!({"id": "lab", "target": "bar", "text": "Bar A", "side": "above", "anchor": "top", "reveal": true}));
    s
}

#[test]
fn autofix_moves_the_free_text_not_the_attached_label() {
    let mut s = two_bars();
    // free text that sits on the label
    run(&mut s, "text_add", json!({"id": "note", "text": "Free note", "at": [400, 285], "size": 26, "reveal": true}));
    assert_eq!(object(&s, "lab")["anchored_to"], "bar");
    let before = object(&s, "lab");
    let l = lint(&mut s);
    assert!(l.iter().any(|(c, ids)| c == "text_overlap" && ids.contains(&"lab".to_string()) && ids.contains(&"note".to_string())), "{l:?} {before} {}", object(&s, "bar"));
    let o = run(&mut s, "lesson_autofix", json!({}));
    let after = object(&s, "lab");
    assert_eq!(before, after, "the attached label did not change at all: {:?}", o.data);
    assert!(object(&s, "note").get("transform").is_some(), "the free text moved: {:?}", o.data);
    assert!(!has(&lint(&mut s), "text_overlap"));
}

#[test]
fn two_attached_labels_that_collide_are_reported_not_moved() {
    let mut s = two_bars();
    run(&mut s, "shape_rect", json!({"id": "bar2", "at": [420, 400], "width": 100, "height": 200, "anchor": "center", "reveal": true}));
    run(&mut s, "text_label", json!({"id": "lab2", "target": "bar2", "text": "Bar B", "side": "above", "anchor": "top", "reveal": true}));
    let (b1, b2) = (object(&s, "lab"), object(&s, "lab2"));
    let o = run(&mut s, "lesson_autofix", json!({}));
    assert_eq!(object(&s, "lab"), b1);
    assert_eq!(object(&s, "lab2"), b2);
    let rem = o.data["remaining"].as_array().unwrap();
    let r = rem.iter().find(|r| r["code"] == "text_overlap").unwrap_or_else(|| panic!("text_overlap stays in remaining: {:?}", o.data));
    assert!(r["reason"].as_str().unwrap().contains("attached"), "{r}");
}

#[test]
fn text_placed_on_axes_is_never_translated() {
    let mut s = all_on();
    run(&mut s, "scene_new", json!({"duration": 8}));
    run(&mut s, "scene_settings", json!({"audience": "university"}));
    run(&mut s, "layout_axes", json!({"id": "ax", "x_range": [0, 4, 1], "y_range": [0, 4, 1], "rect": [200, 100, 800, 500], "reveal": true}));
    run(&mut s, "text_add", json!({"id": "onax", "text": "on the axes", "at": [2, 2], "space": "ax", "size": 26, "reveal": true}));
    run(&mut s, "text_add", json!({"id": "onax2", "text": "also here", "at": [2.1, 2], "space": "ax", "size": 26, "reveal": true}));
    let (a, b) = (object(&s, "onax"), object(&s, "onax2"));
    let o = run(&mut s, "lesson_autofix", json!({}));
    assert_eq!(object(&s, "onax"), a, "{:?}", o.data);
    assert_eq!(object(&s, "onax2"), b);
    assert!(o.data["remaining"].as_array().unwrap().iter().any(|r| r["code"] == "text_overlap"));
}
