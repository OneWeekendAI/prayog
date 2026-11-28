//! Q2b: inline caption math at text size, `\color{role}` in TeX, number_line_jump label_size for TeX labels.
use prayog_core::display::Item;
use prayog_tools::{call, Session};
use serde_json::{json, Value};

fn all_on() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    run(&mut s, "scene_new", json!({"title": "T"}));
    s
}

fn run(s: &mut Session, tool: &str, args: Value) {
    call(s, tool, args).unwrap_or_else(|e| panic!("{tool} failed: {e}"));
}

fn items(s: &Session) -> Vec<Item> {
    let scene = s.typed().unwrap();
    prayog_core::motion::frame(&scene, 1e6)
}

/// Ink box of an SVG path made of absolute M/L/Q/C/Z commands.
fn path_box(d: &str) -> [f32; 4] {
    let nums: Vec<f32> = d.replace(|c: char| c.is_ascii_alphabetic(), " ").split_whitespace().filter_map(|t| t.parse().ok()).collect();
    let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for p in nums.chunks(2) {
        b = [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])];
    }
    b
}

fn shape_boxes(it: &[Item]) -> Vec<(String, [f32; 4])> {
    it.iter().filter_map(|i| if let Item::Shape { d, fill, .. } = i { Some((fill.clone(), path_box(d))) } else { None }).collect()
}

#[test]
fn inline_math_x_height_matches_the_caption_text() {
    let mut s = all_on();
    let size = 40.0;
    run(&mut s, "text_add", json!({"id": "t", "text": "$x$", "at": [200, 300], "size": size, "align": "left", "reveal": true}));
    let b = shape_boxes(&items(&s));
    assert_eq!(b.len(), 1);
    let h = b[0].1[3] - b[0].1[1];
    // DejaVu Sans x-height is 0.547 em
    let want = 0.547 * size;
    assert!((h - want).abs() < 0.04 * want, "inline x is {h}px tall, caption x-height is {want}px");
    // same baseline as the text: the glyph sits on y = 300
    assert!((b[0].1[3] - 300.0).abs() < 1.0, "baseline {}", b[0].1[3]);
}

#[test]
fn color_role_in_tex_uses_the_theme_colour() {
    let mut s = all_on();
    run(&mut s, "text_math", json!({"id": "m", "tex": "a+\\color{accent}{b}+\\color{#ff0000}{c}+\\color{blue}{d}", "at": [400, 300], "size": 60, "reveal": true}));
    let fills: Vec<String> = shape_boxes(&items(&s)).into_iter().map(|b| b.0).collect();
    assert!(fills.contains(&"#ffd166".to_string()), "accent missing: {fills:?}");
    assert!(fills.contains(&"#ff0000".to_string()), "hex missing: {fills:?}");
    assert!(fills.contains(&"#0000ff".to_string()), "named missing: {fills:?}");
    assert!(fills.iter().all(|f| f.starts_with('#')), "unresolved colour: {fills:?}");
}

#[test]
fn jump_label_size_scales_tex_labels() {
    let height = |size: f64| {
        let mut s = all_on();
        run(&mut s, "layout_number_line", json!({"id": "nl", "range": [0, 20, 1], "at": [640, 400], "length": 800}));
        run(&mut s, "number_line_jump", json!({"line": "nl", "from": 2, "to": 12, "label": "$\\frac{1}{2}$", "label_size": size, "reveal": true}));
        let b = shape_boxes(&items(&s));
        let b = b.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |a, (_, x)| [a[0].min(x[0]), a[1].min(x[1]), a[2].max(x[2]), a[3].max(x[3])]);
        (b[3] - b[1]) as f64
    };
    let (small, big) = (height(20.0), height(60.0));
    assert!(small > 0.0 && big > 2.5 * small, "label_size 20 -> {small}px, 60 -> {big}px");
    for l in ["$+20$", "x $+20$ y", "+20"] {
        let mut s = all_on();
        run(&mut s, "layout_number_line", json!({"id": "nl", "range": [0, 20, 1], "at": [640, 400], "length": 800}));
        run(&mut s, "number_line_jump", json!({"line": "nl", "from": 2, "to": 12, "label": l, "label_size": 60, "side": "below", "reveal": true}));
        let o = prayog_tools::scene::find_object(s.scene(), "jump1_label").unwrap();
        assert_eq!(o["size"], json!(60.0), "{l}: {o}");
    }
}

#[test]
fn color_role_in_tex_follows_the_scene_palette() {
    let fills = |custom: bool| {
        let mut s = all_on();
        if custom {
            run(&mut s, "palette_set", json!({"roles": {"accent": "#123456"}}));
        }
        run(&mut s, "text_math", json!({"id": "m", "tex": "a+\\color{accent}{b}+\\color{warn}{c}", "at": [400, 300], "size": 60, "reveal": true}));
        run(&mut s, "text_add", json!({"id": "t", "text": "x $\\color{accent}{y}$", "at": [200, 500], "size": 30, "reveal": true}));
        shape_boxes(&items(&s)).into_iter().map(|b| b.0).collect::<Vec<_>>()
    };
    let custom = fills(true);
    assert!(custom.contains(&"#123456".to_string()), "custom accent missing: {custom:?}");
    assert!(!custom.contains(&"#ffd166".to_string()), "default accent leaked: {custom:?}");
    assert!(custom.contains(&"#ff8a65".to_string()), "fallback role warn missing: {custom:?}");
    let def = fills(false);
    assert!(def.contains(&"#ffd166".to_string()) && !def.contains(&"#123456".to_string()), "{def:?}");
}
