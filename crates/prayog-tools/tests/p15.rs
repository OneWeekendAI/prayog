//! TeX pass: inline `$math$` in text, template braces inside math, align_on continuation lines, term-wise write.
use prayog_core::display::path_bbox;
use prayog_core::{frame, Item, Scene};
use prayog_tools::tools::output::vtt;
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
fn fail(s: &mut Session, tool: &str, args: Value) -> String {
    call(s, tool, args).err().unwrap_or_else(|| panic!("{tool} should have failed")).0
}
/// Create a text-like object and make it visible from t = 0.
fn show(s: &mut Session, tool: &str, args: Value) {
    let id = args["id"].as_str().unwrap().to_string();
    run(s, tool, args);
    run(s, "anim_fade_in", json!({"target": id, "start": 0.0, "duration": 0.1}));
}
fn scene(s: &Session) -> Scene {
    serde_json::from_value(s.scene().clone()).unwrap()
}

/// (node, opacity, d) of the shapes drawn for object `id` at `t` (visible only).
fn shapes(s: &Session, id: &str, t: f64) -> Vec<(u32, f32, String)> {
    frame(&scene(s), t)
        .into_iter()
        .filter_map(|i| match i {
            Item::Shape { id: sid, node, opacity, d, .. } if sid == id && opacity > 0.0 => Some((node, opacity, d)),
            _ => None,
        })
        .collect()
}

fn texts(s: &Session, id: &str, t: f64) -> Vec<(String, [f32; 2])> {
    frame(&scene(s), t)
        .into_iter()
        .filter_map(|i| match i {
            Item::Text { id: sid, text, pos, .. } if sid == id => Some((text, pos)),
            _ => None,
        })
        .collect()
}

// ---------------------------------------------------------------- 1 and 2: inline math

#[test]
fn caption_math_renders_inline_on_the_text_baseline() {
    let mut s = all_on();
    show(&mut s, "text_caption", json!({"text": r"The sum is $\frac{n(n+1)}{2}$ for every n.", "id": "cap"}));
    assert!(scene(&s).validate().is_empty(), "{:?}", scene(&s).validate());
    let sh = shapes(&s, "cap", 9.0);
    assert!(sh.len() >= 8, "fraction glyphs and rule are shapes: {}", sh.len());
    let ts = texts(&s, "cap", 9.0);
    assert_eq!(ts.len(), 2, "text before and after the math: {ts:?}");
    assert!(ts[0].0.ends_with(' ') && ts[1].0.starts_with(' '), "{ts:?}");
    assert!(!ts.iter().any(|t| t.0.contains('$')), "dollars are not drawn: {ts:?}");
    // same baseline, and the second run starts to the right of the math
    assert_eq!(ts[0].1[1], ts[1].1[1]);
    let right = sh.iter().filter_map(|x| path_bbox(&x.2)).map(|b| b[2]).fold(f32::MIN, f32::max);
    let left = sh.iter().filter_map(|x| path_bbox(&x.2)).map(|b| b[0]).fold(f32::MAX, f32::min);
    assert!(left >= ts[0].1[0] + 20.0 && ts[1].1[0] >= right - 1.0, "math sits between the runs: {left} {right} {ts:?}");
    // the fraction reaches above the baseline and below it, the text size is shared
    let base = ts[0].1[1];
    let bb: Vec<[f32; 4]> = sh.iter().filter_map(|x| path_bbox(&x.2)).collect();
    assert!(bb.iter().any(|b| b[1] < base - 10.0) && bb.iter().any(|b| b[3] > base - 1.0));
}

#[test]
fn escaped_dollar_is_plain_text_and_bad_inline_math_is_an_error() {
    let mut s = all_on();
    show(&mut s, "text_caption", json!({"text": r"It costs \$5 today", "id": "c1"}));
    assert!(shapes(&s, "c1", 9.0).is_empty());
    assert!(scene(&s).validate().is_empty());
    show(&mut s, "text_add", json!({"text": r"area $\pi r^2$", "at": [100, 100], "size": 30, "id": "t1"}));
    assert!(!shapes(&s, "t1", 9.0).is_empty(), "text objects take inline math too");
    // wrapped text keeps a math segment on one line
    run(&mut s, "text_add", json!({"text": r"alpha beta gamma $a + b + c + d$ delta", "at": [10, 300], "size": 30, "max_width": 330, "id": "w"}));
    let lines = prayog_core::text::wrap(r"alpha beta gamma $a + b + c + d$ delta", 30.0, 330.0);
    assert!(lines.iter().any(|l| l.contains("$a + b + c + d$")), "{lines:?}");
    let e = fail(&mut s, "text_add", json!({"text": r"bad $\frac{a}{$ math", "at": [1, 1], "id": "bad"}));
    assert!(e.contains("math") || e.contains("position"), "{e}");
}

#[test]
fn braces_inside_math_are_not_a_template() {
    let mut s = all_on();
    // `{kt}` used to be read as a tracker expression and rejected
    show(&mut s, "text_caption", json!({"text": r"Growth is $e^{kt}$ here", "id": "cap"}));
    assert!(scene(&s).validate().is_empty(), "{:?}", scene(&s).validate());
    assert!(!shapes(&s, "cap", 9.0).is_empty());
    // real templates still work around it
    run(&mut s, "var_add", json!({"name": "a", "value": 2}));
    show(&mut s, "text_add", json!({"text": r"a = {a} and $x^{n}$", "at": [100, 100], "size": 30, "id": "t"}));
    assert!(texts(&s, "t", 9.0).iter().any(|t| t.0.contains("a = 2 and")), "{:?}", texts(&s, "t", 9.0));
}

#[test]
fn vtt_renders_math_as_readable_text() {
    let mut s = all_on();
    run(&mut s, "text_caption", json!({"text": r"The total is $\frac{n(n+1)}{2}$ and $P(A\mid B)$.", "id": "cap"}));
    run(&mut s, "anim_fade_in", json!({"target": "cap", "start": 0.0, "duration": 0.5}));
    let v = vtt(s.scene());
    assert!(v.contains("The total is n(n+1)/2 and P(A|B)."), "{v}");
    assert!(!v.contains('$') && !v.contains("frac"), "{v}");
}

// ---------------------------------------------------------------- 4: align_on continuation lines

/// Left ink x of the first shape of line `id`.
fn left_x(s: &Session, id: &str) -> f32 {
    path_bbox(&shapes(s, id, 9.0)[0].2).unwrap()[0]
}

#[test]
fn align_on_continuation_lines_start_after_the_token() {
    let mut s = all_on();
    let lines = ["x^2 - 1 = a + b", "{}+ c + d", "= e"];
    run(&mut s, "text_equation", json!({"lines": lines, "tex": true, "align_on": "=", "at": [640, 360], "id": "e"}));
    assert!(scene(&s).validate().is_empty());
    // the two `=` sign lines share one x for the sign
    let eq0 = prayog_core::math::layout(lines[0], true).unwrap();
    let i0 = prayog_core::math::top_level_shape(&eq0, '=').unwrap();
    let sign0 = path_bbox(&shapes(&s, "e.l0", 9.0)[i0].2).unwrap()[0];
    let eq2 = prayog_core::math::layout(lines[2], true).unwrap();
    let i2 = prayog_core::math::top_level_shape(&eq2, '=').unwrap();
    let sign2 = path_bbox(&shapes(&s, "e.l2", 9.0)[i2].2).unwrap()[0];
    assert!((sign0 - sign2).abs() < 0.5, "{sign0} {sign2}");
    // the continuation line starts right of the sign, at the column of the right-hand side
    let rhs0 = path_bbox(&shapes(&s, "e.l0", 9.0)[i0 + 1].2).unwrap()[0];
    let cont = left_x(&s, "e.l1");
    assert!(cont > sign0 + 5.0, "continuation sits after the token: {cont} vs {sign0}");
    assert!((cont - rhs0).abs() < 25.0, "and near the first line's right-hand side: {cont} vs {rhs0}");
    // plain-text lines work the same way
    run(&mut s, "text_equation", json!({"lines": ["a = b", "continued"], "align_on": "=", "at": [640, 360], "id": "p"}));
    assert!(scene(&s).validate().is_empty());
    // no line at all with the token is still an error
    let e = fail(&mut s, "text_equation", json!({"lines": ["a+b", "c+d"], "tex": true, "align_on": "=", "at": [1, 1]}));
    assert!(e.contains("top-level"), "{e}");
}

// ---------------------------------------------------------------- 5: term-wise write

#[test]
fn write_reveals_whole_terms_by_default_and_glyphs_on_request() {
    let tex = r"\frac{a+b}{c}+x^2=\text{two words}";
    let mut s = all_on();
    run(&mut s, "text_math", json!({"id": "m", "tex": tex, "at": [640, 360], "size": 60}));
    let lay = prayog_core::math::layout(tex, true).unwrap();
    let groups = prayog_core::math::term_groups(&lay);
    let mut starts: Vec<usize> = (0..groups.len()).filter(|&i| i == 0 || groups[i] != groups[i - 1]).collect();
    starts.push(groups.len());
    let boundaries: Vec<usize> = starts.clone();
    assert!(boundaries.len() >= 6, "fraction, +, x^2, =, two, words: {boundaries:?}");
    // the whole fraction is one term: a+b over c is 5 glyphs and a rule
    assert!(boundaries[1] >= 5, "{boundaries:?}");

    run(&mut s, "anim_write", json!({"target": "m", "start": 0, "duration": 4}));
    let counts: Vec<usize> = (0..=40).map(|i| shapes(&s, "m", i as f64 * 0.1).len()).collect();
    for c in &counts {
        assert!(boundaries.contains(c) || *c == 0, "frame shows {c} shapes, not at a term boundary {boundaries:?}");
    }
    assert!(counts.windows(2).all(|w| w[0] <= w[1]));
    assert_eq!(*counts.last().unwrap(), lay.shapes.len());

    // glyph mode shows partial terms
    run(&mut s, "text_math", json!({"id": "g", "tex": tex, "at": [640, 360], "size": 60}));
    run(&mut s, "anim_write", json!({"target": "g", "start": 0, "duration": 4, "mode": "glyph"}));
    let gc: Vec<usize> = (0..=40).map(|i| shapes(&s, "g", i as f64 * 0.1).len()).collect();
    assert!(gc.iter().any(|c| !boundaries.contains(c) && *c != 0), "glyph mode passes through partial terms: {gc:?}");

    // fade mode: all terms present early on, partly transparent
    run(&mut s, "text_math", json!({"id": "f", "tex": tex, "at": [640, 360], "size": 60}));
    run(&mut s, "anim_write", json!({"target": "f", "start": 0, "duration": 4, "mode": "fade"}));
    let mid = shapes(&s, "f", 1.7);
    assert!(mid.iter().any(|x| x.1 < 0.99 && x.1 > 0.0), "a term is mid fade: {:?}", mid.iter().map(|x| x.1).collect::<Vec<_>>());
    assert!(shapes(&s, "f", 5.0).iter().all(|x| x.1 > 0.999));

    let e = fail(&mut s, "anim_write", json!({"target": "m", "mode": "sparkle"}));
    assert!(e.contains("mode"), "{e}");
}
