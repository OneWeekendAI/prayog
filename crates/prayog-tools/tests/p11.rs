//! M5 T3a: `text_math`, `text_equation` with tex lines and `align_on`, glyph-order writes, highlight/recolor by part.
use prayog_core::display::path_bbox;
use prayog_core::{frame, Item, Scene};
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn assert_valid(s: &Session) {
    let errs = scene(s).validate();
    assert!(errs.is_empty(), "{errs:?}");
}

fn all_on() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    run(&mut s, "scene_new", json!({}));
    s
}
fn run(s: &mut Session, tool: &str, args: Value) -> Outcome {
    call(s, tool, args).unwrap_or_else(|e| panic!("{tool} failed: {e}"))
}
fn fail(s: &mut Session, tool: &str, args: Value) -> String {
    call(s, tool, args).err().unwrap_or_else(|| panic!("{tool} should have failed")).0
}
fn scene(s: &Session) -> Scene {
    serde_json::from_value(s.scene().clone()).unwrap()
}

/// (node, fill, d) of the visible shapes drawn for object `id` at time `t`, in order.
fn shapes(s: &Session, id: &str, t: f64) -> Vec<(u32, String, String)> {
    frame(&scene(s), t)
        .into_iter()
        .filter_map(|i| match i {
            Item::Shape { id: sid, node, fill, d, opacity, .. } if sid == id && opacity > 0.0 => Some((node, fill, d)),
            _ => None,
        })
        .collect()
}

#[test]
fn text_math_creates_a_valid_object_and_renders_shapes() {
    let mut s = all_on();
    let o = run(&mut s, "text_math", json!({"id": "m", "tex": "\\frac{\\id{num}{a}+b}{c}=x^2", "at": [640, 360], "size": 60, "color": "primary", "node_colors": {"num": "#ff0000"}, "reveal": true}));
    assert_eq!(o.created, vec!["m".to_string()]);
    assert!(prayog_tools::scene::find_object(s.scene(), "m").is_some_and(|m| m["type"] == "math"));
    assert_valid(&s);
    let sh = shapes(&s, "m", 3.0);
    assert!(sh.len() >= 6, "{} shapes", sh.len());
    assert!(sh.iter().any(|x| x.1 == "#ff0000"), "node colour applied");
    // a part that does not exist in the formula is a tool error listing the labels
    let e = fail(&mut s, "text_math", json!({"tex": "a+b", "at": [10, 10], "node_colors": {"zz": "accent"}}));
    assert!(e.contains("zz") && e.contains("labels"), "{e}");
}

#[test]
fn bad_tex_is_a_helpful_error_with_the_position() {
    let mut s = all_on();
    let e = fail(&mut s, "text_math", json!({"tex": "\\frac{a}{", "at": [100, 100]}));
    assert!(e.contains("position"), "{e}");
    assert!(e.contains("\\frac{a}{"), "{e}");
    assert!(fail(&mut s, "text_math", json!({"tex": "  ", "at": [1, 1]})).contains("empty"));
    assert!(s.scene()["objects"].as_array().is_none_or(|o| o.is_empty()), "nothing was created");
}

/// Left ink x of the first top-level `=` shape of line `id`, drawn from `tex` (scene px).
fn eq_x(s: &Session, id: &str, tex: &str) -> f32 {
    let lay = prayog_core::math::layout(tex, true).unwrap();
    let idx = prayog_core::math::top_level_shape(&lay, '=').unwrap();
    path_bbox(&shapes(s, id, 9.0)[idx].2).unwrap()[0]
}

const LINES: [&str; 3] = ["A(x)=\\int_0^x f(t)\\,dt", "A'(x)=f(x)", "\\frac{d}{dx}A=f"];

#[test]
fn align_on_lines_up_the_equals_signs() {
    let mut s = all_on();
    // without align_on the lines are centred, so the signs differ
    run(&mut s, "text_equation", json!({"lines": LINES, "tex": true, "at": [640, 360], "id": "c", "reveal": true}));
    let xs: Vec<f32> = (0..3).map(|i| eq_x(&s, &format!("c.l{i}"), LINES[i])).collect();
    assert!((xs[0] - xs[1]).abs() > 5.0, "centred lines do not line up: {xs:?}");
    run(&mut s, "text_equation", json!({"lines": LINES, "tex": true, "align_on": "=", "at": [640, 360], "id": "e", "reveal": true}));
    let xs: Vec<f32> = (0..3).map(|i| eq_x(&s, &format!("e.l{i}"), LINES[i])).collect();
    assert!((xs[0] - xs[1]).abs() < 0.5 && (xs[1] - xs[2]).abs() < 0.5, "equals signs line up: {xs:?}");
    // the lines are stacked and the block is centred on `at`
    let ys: Vec<f64> = (0..3).map(|i| s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == format!("e.l{i}")).unwrap()["pos"][1].as_f64().unwrap()).collect();
    assert!(ys[0] < ys[1] && ys[1] < ys[2]);
    assert_eq!(prayog_tools::scene::find_object(s.scene(), "e").unwrap()["children"].as_array().unwrap().len(), 3);
    assert_valid(&s);
}

#[test]
fn align_on_errors_name_the_line() {
    let mut s = all_on();
    // a line without the token is a continuation line (see p15); an error only when no line has it
    let e = fail(&mut s, "text_equation", json!({"lines": ["a+b", "c+d"], "tex": true, "align_on": "=", "at": [1, 1]}));
    assert!(e.contains("no line"), "{e}");
    // an `=` inside a fraction is not top level
    let e = fail(&mut s, "text_equation", json!({"lines": ["\\frac{x=1}{2}", "\\frac{y=1}{2}"], "tex": true, "align_on": "=", "at": [1, 1]}));
    assert!(e.contains("top-level"), "{e}");
    let e = fail(&mut s, "text_equation", json!({"lines": ["a=b", "\\frac{x}{"], "tex": true, "at": [1, 1]}));
    assert!(e.contains("line 1") && e.contains("position"), "{e}");
    assert!(fail(&mut s, "text_equation", json!({"parts": ["a", "=", "b"], "tex": true, "at": [1, 1]})).contains("lines"));
    assert!(fail(&mut s, "text_equation", json!({"parts": ["a", "=", "b"], "align_on": "=", "at": [1, 1]})).contains("lines"));
}

#[test]
fn align_on_works_for_plain_text_lines() {
    let mut s = all_on();
    let lines = ["A(x) = integral", "A'(x) = f(x)", "F = ma"];
    run(&mut s, "text_equation", json!({"lines": lines, "align_on": "=", "at": [640, 360], "id": "p", "size": 36}));
    let xs: Vec<f64> = (0..3)
        .map(|i| {
            let o = prayog_tools::scene::find_object(s.scene(), &format!("p.l{i}")).unwrap();
            let b = lines[i].find('=').unwrap();
            o["pos"][0].as_f64().unwrap() + prayog_core::text::text_width(&lines[i][..b], 36.0) as f64
        })
        .collect();
    assert!((xs[0] - xs[1]).abs() < 0.5 && (xs[1] - xs[2]).abs() < 0.5, "{xs:?}");
    // the old parts form is unchanged
    run(&mut s, "text_equation", json!({"parts": ["a", "=", "b"], "at": [100, 100], "id": "old"}));
    assert!(prayog_tools::scene::find_object(s.scene(), "old.p2").is_some());
}

#[test]
fn anim_write_reveals_glyphs_in_reading_order() {
    let mut s = all_on();
    run(&mut s, "text_math", json!({"id": "m", "tex": "a+b=\\frac{c}{d}", "at": [640, 360], "size": 60}));
    let o = run(&mut s, "anim_write", json!({"target": "m", "start": 0, "duration": 2, "mode": "glyph"}));
    assert_eq!(o.data["end"], 2.0);
    let full = shapes(&s, "m", 3.0);
    let mid = shapes(&s, "m", 1.0);
    assert!(!mid.is_empty() && mid.len() < full.len(), "{} of {}", mid.len(), full.len());
    assert_eq!(&full[..mid.len()], &mid[..], "the shown shapes are a prefix in reading order");
    assert!(shapes(&s, "m", 0.0).len() < mid.len());
    // the default duration grows with the number of glyphs and anim_draw does the same
    let mut s2 = all_on();
    run(&mut s2, "text_math", json!({"id": "short", "tex": "x", "at": [1, 1]}));
    run(&mut s2, "text_math", json!({"id": "long", "tex": "\\sum_{i=1}^{n} \\frac{i^2+3i+1}{i+2}=\\frac{n(n+1)(2n+1)}{6}", "at": [1, 1]}));
    let a = run(&mut s2, "anim_write", json!({"target": "short", "start": 0}));
    let b = run(&mut s2, "anim_draw", json!({"target": "long", "start": 0}));
    assert!(b.data["end"].as_f64().unwrap() > a.data["end"].as_f64().unwrap());
    // a non-text, non-math target still errors helpfully
    run(&mut s2, "shape_rect", json!({"id": "r", "at": [10, 10], "width": 5, "height": 5}));
    assert!(fail(&mut s2, "anim_write", json!({"target": "r"})).contains("math object"));
}

#[test]
fn equation_group_of_math_lines_is_written_line_by_line() {
    let mut s = all_on();
    run(&mut s, "text_equation", json!({"lines": ["a=b", "c=d"], "tex": true, "align_on": "=", "at": [640, 360], "id": "g"}));
    run(&mut s, "anim_write", json!({"target": "g", "start": 0, "duration": 4}));
    let (l0_full, l1_full) = (shapes(&s, "g.l0", 5.0).len(), shapes(&s, "g.l1", 5.0).len());
    assert!(l0_full > 0 && l1_full > 0);
    // early: the first line is part way, the second has not started
    let (a, b) = (shapes(&s, "g.l0", 1.0).len(), shapes(&s, "g.l1", 1.0).len());
    assert!(a > 0 && a < l0_full && b == 0, "{a}/{l0_full} {b}/{l1_full}");
    // later: the first line is complete, the second part way
    let (a, b) = (shapes(&s, "g.l0", 2.9).len(), shapes(&s, "g.l1", 2.9).len());
    assert!(a == l0_full && b > 0 && b < l1_full, "{a}/{l0_full} {b}/{l1_full}");
}

const HL: &str = "\\id{a}{x}+\\id{b}{y}=\\id{c}{\\frac{z}{2}}";

fn part_nodes(parts: &[&str]) -> std::collections::HashSet<u32> {
    let lay = prayog_core::math::layout(HL, true).unwrap();
    let p: Vec<String> = parts.iter().map(|s| s.to_string()).collect();
    prayog_core::math::resolve_parts(&lay, &p).into_iter().map(|n| n.0).collect()
}

fn hl_scene() -> Session {
    let mut s = all_on();
    run(&mut s, "text_math", json!({"id": "m", "tex": HL, "at": [640, 360], "size": 60, "color": "#ffffff", "reveal": true}));
    s
}

#[test]
fn highlight_parts_colours_only_those_nodes_and_reverts() {
    let mut s = hl_scene();
    let o = run(&mut s, "anim_highlight", json!({"target": "m", "parts": ["c"], "color": "#ff0000", "start": 2, "duration": 1.2}));
    assert!(!o.created.is_empty());
    let in_c = part_nodes(&["c"]);
    assert!(in_c.len() >= 3, "the part has descendants");
    let base = "#ffffff";
    let mid = shapes(&s, "m", 2.6);
    assert!(mid.iter().any(|x| in_c.contains(&x.0)));
    for (node, fill, _) in &mid {
        if in_c.contains(node) {
            assert_eq!(fill, "#ff0000", "node {node} in the part is highlighted");
        } else {
            assert_eq!(fill, base, "node {node} outside the part keeps its colour");
        }
    }
    // before the action and after it reverts, nothing is highlighted
    for t in [1.5, 4.0, 8.0] {
        assert!(shapes(&s, "m", t).iter().all(|x| x.1 == base), "t={t}");
    }
    // the flash fades in: halfway through its first 0.25 s the colour is between the two
    let part = shapes(&s, "m", 2.125);
    let f = part.iter().find(|x| in_c.contains(&x.0)).unwrap();
    assert!(f.1 != base && f.1 != "#ff0000", "{}", f.1);
    assert_valid(&s);
}

#[test]
fn highlight_restores_a_part_that_had_its_own_colour() {
    let mut s = all_on();
    run(&mut s, "text_math", json!({"id": "m", "tex": HL, "at": [640, 360], "size": 60, "color": "#ffffff", "node_colors": {"a": "#00ff00"}, "reveal": true}));
    run(&mut s, "anim_highlight", json!({"target": "m", "parts": ["a", "b"], "color": "#ff0000", "start": 2, "duration": 1.2}));
    let (na, nb) = (part_nodes(&["a"]), part_nodes(&["b"]));
    let end = shapes(&s, "m", 6.0);
    assert!(end.iter().filter(|x| na.contains(&x.0)).all(|x| x.1 == "#00ff00"), "a goes back to green");
    assert!(end.iter().filter(|x| nb.contains(&x.0)).all(|x| x.1 == "#ffffff"), "b goes back to white");
    let mid = shapes(&s, "m", 2.6);
    assert!(mid.iter().filter(|x| na.contains(&x.0) || nb.contains(&x.0)).all(|x| x.1 == "#ff0000"));
}

#[test]
fn recolor_parts_holds_and_unknown_parts_list_the_labels() {
    let mut s = hl_scene();
    run(&mut s, "anim_recolor", json!({"target": "m", "parts": ["a", "2"], "to": "#00ff00", "start": 2, "duration": 0.5}).clone());
    let _ = &mut s;
    let e = fail(&mut s, "anim_recolor", json!({"target": "m", "parts": ["nope"], "to": "accent"}));
    assert!(e.contains("nope") && e.contains("a, b, c"), "{e}");
    let e = fail(&mut s, "anim_highlight", json!({"target": "m", "parts": ["nope"]}));
    assert!(e.contains("available labels") && e.contains("a, b, c"), "{e}");
    assert!(fail(&mut s, "anim_highlight", json!({"target": "m", "parts": ["a"], "style": "box"})).contains("style"));
    run(&mut s, "shape_rect", json!({"id": "r", "at": [10, 10], "width": 5, "height": 5}));
    assert!(fail(&mut s, "anim_recolor", json!({"target": "r", "parts": ["a"], "to": "accent"})).contains("math"));
    // the part colour stays after the recolor; the rest of the formula is untouched
    let in_a = part_nodes(&["a"]);
    let end = shapes(&s, "m", 6.0);
    assert!(end.iter().filter(|x| in_a.contains(&x.0)).all(|x| x.1 == "#00ff00"));
    assert!(end.iter().filter(|x| !in_a.contains(&x.0) && !part_nodes(&["2"]).contains(&x.0)).all(|x| x.1 == "#ffffff"));
    // a recolor of the whole object still works next to part recolors
    run(&mut s, "anim_recolor", json!({"target": "m", "to": "#0000ff", "start": 4, "duration": 0.1}));
    let end = shapes(&s, "m", 6.0);
    let in_2 = part_nodes(&["2"]);
    assert!(end.iter().filter(|x| !in_a.contains(&x.0) && !in_2.contains(&x.0)).all(|x| x.1 == "#0000ff"));
    assert_valid(&s);
}

#[test]
fn highlight_parts_can_be_a_beat_step() {
    let mut s = hl_scene();
    run(&mut s, "timeline_beat", json!({"caption": "Look at the numerator", "steps": [{"tool": "anim_highlight", "args": {"target": "m", "parts": ["c"]}}]}));
    assert_valid(&s);
    assert!(s.scene()["timeline"].as_array().unwrap().iter().any(|a| a["action"] == "recolor" && a["parts"] == json!(["c"])));
}
