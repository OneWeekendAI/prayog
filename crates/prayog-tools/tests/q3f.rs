//! Q3f: `check_geometry` verifies drawn facts against the computed frames.
use prayog_tools::{call, Session};
use serde_json::{json, Value};

fn session_with(scene: Value) -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    let mut doc = s.doc().clone();
    doc.scene = scene;
    doc.auto_duration = false;
    s.replace(doc).unwrap();
    s
}

fn v3(name: &str) -> Value {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../projects/maths/curriculum-v3").join(name).join("scene.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn run(s: &mut Session, checks: Value) -> Value {
    call(s, "check_geometry", json!({"checks": checks, "store": false})).unwrap().data
}

fn passed(d: &Value) -> bool {
    d["pass"].as_bool().unwrap()
}

fn msg(d: &Value) -> String {
    d["results"].as_array().unwrap().iter().map(|r| r["message"].as_str().unwrap().to_string()).collect::<Vec<_>>().join(" | ")
}

/// A tiny scene: axes, an arrow along y = x, a dot at (1, 2), text in red, and a fading dot.
fn tiny() -> Value {
    json!({
        "version": "0.1", "title": "t", "duration": 6.0, "background": "#0f1117", "viewport": {"w": 1280, "h": 720},
        "trackers": {},
        "palette": {},
        "objects": [
            {"id": "ax", "type": "axes", "x_range": [-4, 4, 1], "y_range": [-4, 4, 1], "rect": [100, 100, 400, 400]},
            {"id": "ar", "type": "segment", "on": "ax", "from": ["0", "0"], "to": ["2", "2"], "arrow": "end", "color": "#83e377", "width": 4},
            {"id": "ar2", "type": "segment", "on": "ax", "from": ["0", "0"], "to": ["3", "1"], "arrow": "end", "color": "#58c4dd", "width": 4},
            {"id": "pt", "type": "point", "on": "ax", "x": "1", "y": "2", "radius": 6, "color": "#ff0000"},
            {"id": "off", "type": "point", "on": "ax", "x": "1", "y": "-9", "radius": 6, "color": "#ff0000"},
            {"id": "seg", "type": "segment", "on": "ax", "from": ["0", "0"], "to": ["-2", "-2"], "color": "#83e377", "width": 4},
            {"id": "seg_long", "type": "segment", "on": "ax", "from": ["0", "0"], "to": ["-4", "-4"], "color": "#83e377", "width": 4},
            {"id": "d1", "type": "point", "on": "ax", "x": "0", "y": "1", "radius": 4},
            {"id": "d2", "type": "point", "on": "ax", "x": "1", "y": "1", "radius": 4},
            {"id": "d3", "type": "point", "on": "ax", "x": "2", "y": "1", "radius": 4},
            {"id": "m", "type": "math", "tex": "x = \\color{#ff0000}{3} + 1", "on": "ax", "at": ["2", "3"], "size": 40}
        ],
        "timeline": [
            {"id": "b1_ax", "action": "fade_in", "target": "ax", "start": 0.0, "duration": 0.2, "tags": ["b1"]},
            {"id": "b1_ar", "action": "fade_in", "target": "ar", "start": 0.0, "duration": 0.2, "tags": ["b1"]},
            {"id": "b1_ar2", "action": "fade_in", "target": "ar2", "start": 0.0, "duration": 0.2, "tags": ["b1"]},
            {"id": "b1_pt", "action": "fade_in", "target": "pt", "start": 0.0, "duration": 0.2, "tags": ["b1"]},
            {"id": "b1_off", "action": "fade_in", "target": "off", "start": 0.0, "duration": 0.2, "tags": ["b1"]},
            {"id": "b1_seg", "action": "fade_in", "target": "seg", "start": 0.0, "duration": 0.2, "tags": ["b1"]},
            {"id": "b1_segl", "action": "fade_in", "target": "seg_long", "start": 0.0, "duration": 0.2, "tags": ["b1"]},
            {"id": "b1_d1", "action": "fade_in", "target": "d1", "start": 0.0, "duration": 0.2, "tags": ["b1"]},
            {"id": "b1_d2", "action": "fade_in", "target": "d2", "start": 0.0, "duration": 0.2, "tags": ["b1"]},
            {"id": "b1_m", "action": "fade_in", "target": "m", "start": 0.0, "duration": 0.2, "tags": ["b1"]},
            {"id": "b2_d3", "action": "fade_in", "target": "d3", "start": 3.0, "duration": 0.2, "tags": ["b2"]},
            {"id": "b3_out", "action": "fade_out", "target": "d1", "start": 4.0, "duration": 0.2, "tags": ["b3"]},
            {"id": "b3_out2", "action": "fade_out", "target": "d2", "start": 4.5, "duration": 0.2, "tags": ["b3"]}
        ]
    })
}

fn tiny_session() -> Session {
    session_with(tiny())
}

#[test]
fn on_line_pass_and_fail() {
    let mut s = tiny_session();
    let d = run(&mut s, json!([{"kind": "on_line", "object": "ar", "space": "ax", "p": [0, 0], "q": [1, 1]}, {"kind": "on_line", "object": "pt", "space": "ax", "expr": "2*x"}]));
    assert!(passed(&d), "{d}");
    let d = run(&mut s, json!([{"kind": "on_line", "object": "ar2", "space": "ax", "p": [0, 0], "q": [1, 1]}]));
    assert!(!passed(&d), "{d}");
    assert!(msg(&d).contains("off the line"), "{}", msg(&d));
    // any of several lines
    let d = run(&mut s, json!([{"kind": "on_line", "object": "ar2", "space": "ax", "lines": [[[0, 0], [1, 1]], [[0, 0], [3, 1]]]}]));
    assert!(passed(&d), "{d}");
}

#[test]
fn parallel_pass_and_fail_with_sign() {
    let mut s = tiny_session();
    assert!(passed(&run(&mut s, json!([{"kind": "parallel", "object": "ar", "space": "ax", "vector": [1, 1]}]))));
    // opposite direction fails unless sign_agnostic
    assert!(!passed(&run(&mut s, json!([{"kind": "parallel", "object": "ar", "space": "ax", "vector": [-1, -1]}]))));
    assert!(passed(&run(&mut s, json!([{"kind": "parallel", "object": "ar", "space": "ax", "vector": [-1, -1], "sign_agnostic": true}]))));
    let d = run(&mut s, json!([{"kind": "parallel", "object": "ar2", "space": "ax", "vector": [1, 1], "tol": 5}]));
    assert!(!passed(&d), "{d}");
    // 22.5 degrees off is caught, a 1 degree tolerance passes a near-parallel vector
    assert!(passed(&run(&mut s, json!([{"kind": "parallel", "object": "ar", "space": "ax", "vector": [1, 1.01]}]))));
}

#[test]
fn at_pass_and_fail() {
    let mut s = tiny_session();
    assert!(passed(&run(&mut s, json!([{"kind": "at", "object": "pt", "space": "ax", "point": [1, 2]}, {"kind": "at", "object": "ar", "space": "ax", "point": [2, 2]}]))));
    let d = run(&mut s, json!([{"kind": "at", "object": "pt", "space": "ax", "point": [1, 2.5]}]));
    assert!(!passed(&d), "{d}");
}

#[test]
fn in_view_pass_and_fail_for_a_clipped_dot() {
    let mut s = tiny_session();
    assert!(passed(&run(&mut s, json!([{"kind": "in_view", "object": "pt", "within": "ax"}]))));
    let d = run(&mut s, json!([{"kind": "in_view", "object": "off", "within": "ax"}]));
    assert!(!passed(&d), "{d}");
    assert!(msg(&d).contains("not drawn"), "{}", msg(&d));
    // a dot faded out is not in view
    assert!(!passed(&run(&mut s, json!([{"kind": "in_view", "object": "d1", "within": "ax", "at": 5.0}]))));
}

#[test]
fn visible_count_pass_and_fail() {
    let mut s = tiny_session();
    assert!(passed(&run(&mut s, json!([{"kind": "visible_count", "prefix": "d", "of_type": "point", "n": 2, "at": 1.0}, {"kind": "visible_count", "prefix": "d", "of_type": "point", "n": 3, "at": 3.5}, {"kind": "visible_count", "prefix": "d", "of_type": "point", "n": 1, "at": 5.0}]))));
    let d = run(&mut s, json!([{"kind": "visible_count", "prefix": "d", "of_type": "point", "n": 3, "at": 1.0}]));
    assert!(!passed(&d), "{d}");
    assert!(msg(&d).contains("expected 3"), "{}", msg(&d));
}

#[test]
fn visible_during_pass_and_fail() {
    let mut s = tiny_session();
    assert!(passed(&run(&mut s, json!([{"kind": "visible_during", "object": "pt", "t0": 0.5, "t1": 5.0}, {"kind": "visible_during", "object": "d3", "beat": "b3"}]))));
    // d3 appears at 3 s, so it is not visible during beat b1... no beat b1 spans 0-0.2; use an explicit span
    let d = run(&mut s, json!([{"kind": "visible_during", "object": "d3", "t0": 1.0, "t1": 5.0}]));
    assert!(!passed(&d), "{d}");
    assert!(msg(&d).contains("not visible at"), "{}", msg(&d));
    // d1 is gone in beat b3 (4.0 to 4.7)
    assert!(!passed(&run(&mut s, json!([{"kind": "visible_during", "object": "d1", "beat": "b3", "grace": 0.0}]))));
}

#[test]
fn color_of_pass_and_fail_and_tex() {
    let mut s = tiny_session();
    let d = run(&mut s, json!([{"kind": "color_of", "object": "ar", "color": "#83e377"}, {"kind": "color_of", "object": "pt", "color": "#f00"}, {"kind": "color_of", "object": "pt", "tex": "m"}]));
    assert!(passed(&d), "{}", msg(&d));
    let d = run(&mut s, json!([{"kind": "color_of", "object": "ar2", "color": "good"}]));
    assert!(!passed(&d), "{d}");
    // palette role resolves
    let d = run(&mut s, json!([{"kind": "color_of", "object": "pt", "color": "bad"}]));
    assert!(!passed(&d) && msg(&d).contains("#ef5350"), "role `bad` resolves to its hex: {}", msg(&d));
    // the dot is red, the TeX of `m` uses red for the 3 only: a green arrow is not a colour of the TeX
    let d = run(&mut s, json!([{"kind": "color_of", "object": "ar", "tex": "m"}]));
    assert!(!passed(&d), "{d}");
    assert!(msg(&d).contains("TeX of `m`"), "{}", msg(&d));
}

#[test]
fn length_ratio_pass_and_fail() {
    let mut s = tiny_session();
    assert!(passed(&run(&mut s, json!([{"kind": "length_ratio", "object": "seg_long", "other": "seg", "ratio": 2.0}]))));
    let d = run(&mut s, json!([{"kind": "length_ratio", "object": "seg_long", "other": "seg", "ratio": 1.0}]));
    assert!(!passed(&d), "{d}");
    assert!(msg(&d).contains("expected 1"), "{}", msg(&d));
}

#[test]
fn bad_input_is_a_failed_check_not_a_crash() {
    let mut s = tiny_session();
    let d = run(&mut s, json!([{"kind": "wobble", "object": "ar"}, {"kind": "on_line", "object": "nope", "p": [0, 0], "q": [1, 1]}]));
    assert!(!passed(&d));
    assert!(msg(&d).contains("unknown kind") && msg(&d).contains("does not exist"), "{}", msg(&d));
    assert!(call(&mut s, "check_geometry", json!({"checks": []})).is_err());
}

#[test]
fn stored_checks_rerun_in_lint_scene() {
    let mut s = tiny_session();
    let o = call(&mut s, "check_geometry", json!({"checks": [{"kind": "on_line", "object": "ar2", "space": "ax", "p": [0, 0], "q": [1, 1]}]})).unwrap();
    assert!(!passed(&o.data));
    assert_eq!(s.scene()["checks"].as_array().unwrap().len(), 1);
    let l = call(&mut s, "lint_scene", json!({})).unwrap();
    let issues = l.data["issues"].as_array().unwrap();
    assert!(issues.iter().any(|i| i["code"] == "geometry_check" && i["severity"] == "error"), "{issues:?}");
    // fix the drawing and the same stored check passes
    let mut doc = s.doc().clone();
    for o in doc.scene["objects"].as_array_mut().unwrap() {
        if o["id"] == "ar2" {
            o["to"] = json!(["2", "2"]);
        }
    }
    s.replace(doc).unwrap();
    let l = call(&mut s, "lint_scene", json!({})).unwrap();
    assert!(!l.data["issues"].as_array().unwrap().iter().any(|i| i["code"] == "geometry_check"));
    // replace: true swaps the list
    call(&mut s, "check_geometry", json!({"checks": [{"kind": "at", "object": "pt", "space": "ax", "point": [1, 2]}], "replace": true})).unwrap();
    assert_eq!(s.scene()["checks"].as_array().unwrap().len(), 1);
    // a scene with stored checks still parses and keeps them
    let typed = s.typed().unwrap();
    assert_eq!(typed.checks.len(), 1);
}

// ------------------------------------------------------------------ regression: the curriculum-v3 audit errors

fn objects_mut(scene: &mut Value) -> &mut Vec<Value> {
    scene["objects"].as_array_mut().unwrap()
}

/// u02: the "two directions stay on their own line" beat pulses the eigen-arrows ar0, ar6, ar8, ar14 (current scene);
/// the audit found it pulsing ar7 / ar15 (off-line) instead.
fn u02_checks() -> Value {
    json!([
        {"kind": "on_line", "changing_in": "beat3", "space": "ax", "lines": [[[0, 0], [1, 0]], [[0, 0], [1, -1]]], "label": "pulsed arrows lie on an eigen-line"},
        {"kind": "parallel", "object": "ar6", "space": "ax", "vector": [1, -1], "sign_agnostic": true}
    ])
}

fn u02_old() -> Value {
    let mut sc = v3("u02");
    for a in sc["timeline"].as_array_mut().unwrap() {
        match a.get("tracker").and_then(Value::as_str) {
            Some("sc_ar6") => a["tracker"] = json!("sc_ar7"),
            Some("sc_ar14") => a["tracker"] = json!("sc_ar15"),
            _ => {}
        }
    }
    sc["trackers"]["sc_ar7"] = json!(1.0);
    sc["trackers"]["sc_ar15"] = json!(1.0);
    for o in objects_mut(&mut sc) {
        if o["id"] == "ar7" || o["id"] == "ar15" {
            let t = if o["id"] == "ar7" { "sc_ar7" } else { "sc_ar15" };
            o["transform"] = json!({"scale": t});
        }
    }
    sc
}

#[test]
fn v3_u02_pulse_regression() {
    let mut s = session_with(v3("u02"));
    let d = run(&mut s, u02_checks());
    assert!(passed(&d), "{}", msg(&d));
    let mut s = session_with(u02_old());
    let d = run(&mut s, u02_checks());
    assert!(!passed(&d), "old u02 should fail");
    assert!(msg(&d).contains("ar7") || msg(&d).contains("ar15"), "{}", msg(&d));
}

/// s07: the 1000-person crowd: the audit found 999 dots (the cell at row 10, col 0 had no permanent dot).
fn s07_checks() -> Value {
    json!([{"kind": "visible_count", "objects": ["crowd", "gIP", "gIN", "gHP"], "of_type": "point", "at": "beat:B5", "n": 1000}])
}

#[test]
fn v3_s07_count_regression() {
    let mut s = session_with(v3("s07"));
    let d = run(&mut s, s07_checks());
    assert!(passed(&d), "{}", msg(&d));
    let mut old = v3("s07");
    for o in objects_mut(&mut old) {
        if o["id"] == "crowd" {
            o["children"].as_array_mut().unwrap().retain(|c| c != "w7");
        }
    }
    let mut s = session_with(old);
    let d = run(&mut s, s07_checks());
    assert!(!passed(&d), "old s07 should fail");
    assert!(msg(&d).contains("999"), "{}", msg(&d));
}

/// h01: the squeeze dots must all be on the plot when they appear; the audit found cos x below the y-range (u started at 2.5).
fn h01_checks() -> Value {
    json!([{"kind": "in_view", "objects": ["p_top", "p_mid", "p_bot"], "within": "ax2"}])
}

#[test]
fn v3_h01_in_view_regression() {
    let mut s = session_with(v3("h01"));
    let d = run(&mut s, h01_checks());
    assert!(passed(&d), "{}", msg(&d));
    let mut old = v3("h01");
    old["trackers"]["u"] = json!(2.5);
    for a in old["timeline"].as_array_mut().unwrap() {
        if a.get("tracker") == Some(&json!("u")) && a["from"] == json!(1.8) {
            a["from"] = json!(2.5);
        }
    }
    let mut s = session_with(old);
    let d = run(&mut s, h01_checks());
    assert!(!passed(&d), "old h01 should fail");
    assert!(msg(&d).contains("p_bot"), "{}", msg(&d));
}

/// s04: the "Rewind. The orange leg is cosine." beat needs the orange leg `wid` on screen.
fn s04_checks() -> Value {
    json!([{"kind": "visible_during", "object": "wid", "beat": "beat3"}])
}

#[test]
fn v3_s04_visible_during_regression() {
    let mut s = session_with(v3("s04"));
    let d = run(&mut s, s04_checks());
    assert!(passed(&d), "{}", msg(&d));
    let mut old = v3("s04");
    for a in old["timeline"].as_array_mut().unwrap() {
        if a["id"] == "fadein_wid_2" {
            a["start"] = json!(21.77);
        }
    }
    let mut s = session_with(old);
    let d = run(&mut s, s04_checks());
    assert!(!passed(&d), "old s04 should fail");
    assert!(msg(&d).contains("wid"), "{}", msg(&d));
}

#[test]
fn v3_scenes_without_checks_are_unchanged_by_the_new_field() {
    let sc = v3("u02");
    assert!(sc.get("checks").is_none());
    let typed: prayog_core::ir::Scene = serde_json::from_value(sc.clone()).unwrap();
    assert!(typed.checks.is_empty());
    let back = serde_json::to_value(&typed).unwrap();
    assert!(back.get("checks").is_none(), "an empty list is not written");
}
