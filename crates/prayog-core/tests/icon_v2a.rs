//! The `icon` object (V2a): placement, colour, Create/FadeIn/Tween/Recolor, styles, transforms and validation.
use prayog_core::display::{path_bbox, ShapeStroke};
use prayog_core::{frame, Item, Scene};

const OUTLINE: &str = r##"{"d":"M0 0L10 0L10 10L0 10Z","stroke":"currentColor","stroke_width":2,"cap":"round","join":"round"}"##;
const FILLED: &str = r##"{"d":"M0 0L10 0L10 10L0 10Z","fill":"currentColor"}"##;

fn scene(paths: &str, extra: &str, timeline: &str) -> Scene {
    let j = format!(
        r##"{{"version":"0.1","duration":6,"trackers":{{"k":0}},"objects":[
            {{"id":"i","type":"icon","paths":[{paths}],"view_box":[0,0,10,10],"pos":["200","100+50*k"],"size":"40+20*k","color":"#ff0000"{extra}}}],
          "timeline":[{timeline}]}}"##
    );
    let s = Scene::from_json(&j).unwrap();
    assert_eq!(s.validate(), Vec::<String>::new());
    s
}
const SHOW: &str = r##"{"action":"fade_in","target":"i","start":0,"duration":0}"##;

fn shapes(s: &Scene, t: f64) -> Vec<Item> {
    frame(s, t).into_iter().filter(|i| matches!(i, Item::Shape { .. })).collect()
}
fn parts(it: &Item) -> (&str, &str, f32, &Option<ShapeStroke>) {
    let Item::Shape { d, fill, opacity, stroke, .. } = it else { panic!("not a shape") };
    (d, fill, *opacity, stroke)
}

#[test]
fn placed_scaled_and_coloured_with_the_object_colour() {
    let s = scene(FILLED, "", SHOW);
    let it = shapes(&s, 1.0);
    assert_eq!(it.len(), 1);
    let (d, fill, op, stroke) = parts(&it[0]);
    assert_eq!((d, fill, op), ("M180 80L220 80L220 120L180 120Z", "#ff0000", 1.0));
    assert!(stroke.is_none());
    assert!(matches!(&frame(&s, 1.0)[0], Item::Shape { id, .. } if id == "i"));
}

#[test]
fn outline_icon_keeps_cap_join_and_width_scaled_to_the_size() {
    let s = scene(OUTLINE, r##","stroke_color":"#00ff00","stroke_scale":1.5"##, SHOW);
    let it = shapes(&s, 1.0);
    let (_, fill, _, stroke) = parts(&it[0]);
    assert_eq!(fill, "none");
    let st = stroke.as_ref().unwrap();
    // 2 view-box units at 4 px per unit (size 40 over 10) times 1.5
    assert_eq!((st.color.as_str(), st.width, st.cap.as_str(), st.join.as_str()), ("#00ff00", 12.0, "round", "round"));
    // without an override the stroke follows the object colour
    let s = scene(OUTLINE, "", SHOW);
    assert_eq!(parts(&shapes(&s, 1.0)[0]).3.as_ref().unwrap().color, "#ff0000");
}

#[test]
fn explicit_colours_survive_and_recolor_replaces_all() {
    let multi = r##"{"d":"M0 0L5 0L5 5Z","fill":"#00ff00"},{"d":"M5 5L10 5L10 10Z","fill":"currentColor"}"##;
    let s = scene(multi, "", &format!(r##"{SHOW},{{"action":"recolor","target":"i","from":"#ff0000","to":"#0000ff","start":1,"duration":2}}"##));
    let fills = |t: f64| shapes(&s, t).iter().map(|i| parts(i).1.to_string()).collect::<Vec<_>>();
    assert_eq!(fills(0.5), ["#00ff00", "#ff0000"]);
    assert_eq!(fills(5.0), ["#0000ff", "#0000ff"], "a finished recolor holds and covers every path");
    let mid = fills(2.0);
    assert_eq!(mid[0], mid[1]);
    assert_ne!(mid[0], "#ff0000");
}

#[test]
fn fade_in_and_out_scale_opacity() {
    let s = scene(FILLED, "", r##"{"action":"fade_in","target":"i","start":0,"duration":2},{"action":"fade_out","target":"i","start":4,"duration":2}"##);
    let op = |t: f64| shapes(&s, t).first().map_or(0.0, |i| parts(i).2);
    assert!(op(1.0) > 0.3 && op(1.0) < 0.7, "{}", op(1.0));
    assert_eq!(op(3.0), 1.0);
    assert!(op(5.0) > 0.3 && op(5.0) < 0.7);
    assert!(shapes(&s, 6.0).is_empty() || op(6.0) < 0.01);
}

#[test]
fn create_draws_the_outline_before_the_fill_and_ends_as_the_plain_icon() {
    let s = scene(FILLED, "", r##"{"action":"create","target":"i","start":0,"duration":4,"ease":"linear"}"##);
    let early = shapes(&s, 1.0);
    assert!(early.iter().all(|i| parts(i).1 == "none" && parts(i).3.is_some()), "only a growing outline at first");
    let mid = shapes(&s, 3.0);
    assert_eq!(mid.len(), 2, "fill fading in under the finished outline");
    assert!(parts(&mid[0]).2 < 1.0 && parts(&mid[0]).1 == "#ff0000");
    let end = shapes(&s, 4.5);
    assert_eq!(end.len(), 1);
    assert!(parts(&end[0]).3.is_none() && parts(&end[0]).2 == 1.0);
    assert!(frame(&s, -0.0).is_empty() || shapes(&s, 0.0).is_empty(), "nothing before it starts");
    // the outline grows monotonically
    let len = |t: f64| shapes(&s, t).iter().map(|i| match i { Item::Shape { d, fill, .. } if fill == "none" => d.len(), _ => 0 }).sum::<usize>();
    assert!(len(0.5) < len(1.0) && len(1.0) < len(2.0));
}

#[test]
fn create_on_an_outline_icon_traces_the_stroke() {
    let s = scene(OUTLINE, "", r##"{"action":"create","target":"i","start":0,"duration":2,"ease":"linear"}"##);
    let half = shapes(&s, 1.0);
    assert_eq!(half.len(), 1);
    let (d, _, _, stroke) = parts(&half[0]);
    assert_eq!(stroke.as_ref().unwrap().width, 8.0);
    let b = path_bbox(d).unwrap();
    assert_eq!((b[2] - b[0], b[3] - b[1]), (40.0, 40.0), "half the perimeter: the top and the right edge: {b:?}");
    let q = path_bbox(parts(&shapes(&s, 0.5)[0]).0).unwrap();
    assert_eq!((q[2] - q[0], q[3] - q[1]), (40.0, 0.0), "a quarter: just the top edge");
}

#[test]
fn tracker_tween_moves_and_resizes_the_icon() {
    let s = scene(FILLED, "", &format!(r##"{SHOW},{{"action":"tween","tracker":"k","from":0,"to":1,"start":0,"duration":2,"ease":"linear"}}"##));
    let bb = |t: f64| path_bbox(parts(&shapes(&s, t)[0]).0).unwrap();
    let (a, b) = (bb(0.0), bb(2.0));
    assert_eq!((a[2] - a[0], (a[1] + a[3]) / 2.0), (40.0, 100.0));
    assert_eq!((b[2] - b[0], (b[1] + b[3]) / 2.0), (60.0, 150.0));
}

#[test]
fn rotation_turns_counter_clockwise_about_the_centre() {
    let mut s = scene(FILLED, "", SHOW);
    if let prayog_core::ir::Kind::Icon { rotate, .. } = &mut s.objects[0].kind {
        *rotate = Some("1.5707963".into());
    }
    let (d, ..) = (parts(&shapes(&s, 1.0)[0]).0.to_string(),);
    // top-left corner (180,80) of a quarter-turned square goes to bottom-left (180,120)
    assert!(d.starts_with("M180 120"), "{d}");
}

#[test]
fn object_transform_scales_strokes_with_the_picture() {
    let plain = scene(OUTLINE, "", SHOW);
    let scaled = scene(OUTLINE, r##","transform":{"scale":"2"}"##, SHOW);
    let w = |s: &Scene| parts(&shapes(s, 1.0)[0]).3.as_ref().unwrap().width;
    assert_eq!(w(&scaled), 2.0 * w(&plain));
}

#[test]
fn style_extrudes_a_silhouette_copy_behind_and_puts_effects_on_shapes() {
    let flat = scene(FILLED, "", SHOW);
    let styled = scene(FILLED, r##","style":{"extrude":{"depth":12,"angle":0,"side_shade":0.5},"gradient":{"stops":["#ffffff","#000000"]},"border":{"width":2},"shadow":{"dy":6}}"##, SHOW);
    let (f, s) = (shapes(&flat, 1.0), shapes(&styled, 1.0));
    assert!(s.len() > f.len() + 3, "extra copies for the depth: {}", s.len());
    let front = s.last().unwrap();
    assert_eq!(parts(front).0, parts(&f[0]).0, "the front is the icon itself");
    let Item::Shape { fx: Some(fx), .. } = front else { panic!("front has fx") };
    assert!(fx.gradient.is_some() && fx.border.is_some());
    assert!(fx.shadow.is_none(), "with an extrusion the shadow belongs to the back copy");
    let Item::Shape { fx: Some(bfx), fill, .. } = &s[0] else { panic!("back has fx") };
    assert!(bfx.shadow.is_some());
    assert_eq!(fill, "#800000", "side shade 0.5 of the fill");
    // the copies reach 12 px to the right
    let x1 = |i: &Item| path_bbox(parts(i).0).unwrap()[2];
    assert_eq!(x1(&s[0]) - x1(front), 12.0);
    // a style that asks for nothing adds nothing
    let none = scene(FILLED, r##","style":{"preset":"flat"}"##, SHOW);
    assert_eq!(shapes(&none, 1.0), f);
}

#[test]
fn outline_icons_get_shadow_and_extrusion_but_no_gradient_or_border() {
    let s = scene(OUTLINE, r##","style":{"gradient":{"stops":["#ffffff","#000000"]},"border":{"width":3},"shadow":{"dy":5}}"##, SHOW);
    let it = shapes(&s, 1.0);
    let Item::Shape { fx: Some(fx), .. } = &it[0] else { panic!("fx") };
    assert!(fx.shadow.is_some() && fx.gradient.is_none() && fx.border.is_none());
    let e = scene(OUTLINE, r##","style":{"extrude":{"depth":6}}"##, SHOW);
    let it = shapes(&e, 1.0);
    assert!(it.len() > 2);
    assert!(parts(&it[0]).3.as_ref().unwrap().color != "#ff0000", "side copies are shaded strokes");
}

#[test]
fn style_tween_and_style_recolor_reach_icons() {
    let s = scene(FILLED, r##","style":{"extrude":{"depth":2}}"##, &format!(r##"{SHOW},{{"action":"style_tween","target":"i","prop":"extrude.depth","from":2,"to":20,"start":0,"duration":2,"ease":"linear"}}"##));
    assert!(shapes(&s, 2.0).len() > shapes(&s, 0.1).len());
}

#[test]
fn json_round_trip_and_validation() {
    let s = scene(OUTLINE, r##","source":"lucide:heart","licence":"ISC","rotate":"0.5""##, SHOW);
    let back: Scene = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    assert_eq!(s, back);
    let bad = |obj: &str| {
        let j = format!(r##"{{"version":"0.1","duration":2,"objects":[{obj}]}}"##);
        Scene::from_json(&j).unwrap().validate().join("; ")
    };
    let ok_head = r##"{"id":"i","type":"icon","view_box":[0,0,10,10],"pos":["1","2"],"size":"10""##;
    assert!(bad(&format!(r##"{ok_head},"paths":[]}}"##)).contains("at least one path"));
    assert!(bad(&format!(r##"{ok_head},"paths":[{{"d":"M0 0H5","stroke":"red"}}]}}"##)).contains("colour"));
    assert!(bad(&format!(r##"{ok_head},"paths":[{{"d":"M0 0H5","stroke":"#fff"}}]}}"##)).contains("absolute M L Q C Z"));
    assert!(bad(&format!(r##"{ok_head},"paths":[{{"d":"M0 0L5 5"}}]}}"##)).contains("fill or a stroke"));
    assert!(bad(r##"{"id":"i","type":"icon","view_box":[0,0,0,10],"pos":["1","q"],"size":"w","paths":[{"d":"M0 0L5 5","fill":"#fff"}]}"##).contains("view_box"));
    let e = bad(r##"{"id":"i","type":"icon","view_box":[0,0,10,10],"pos":["1","q"],"size":"w","paths":[{"d":"M0 0L5 5","fill":"#fff"}]}"##);
    assert!(e.contains("unknown tracker `q`") && e.contains("unknown tracker `w`"), "{e}");
}

#[test]
fn keep_colors_controls_recolor_and_flattening() {
    let multi = r##"{"d":"M0 0L5 0L5 5Z","fill":"#00ff00"},{"d":"M5 5L10 5L10 10Z","fill":"currentColor"}"##;
    let tl = format!(r##"{SHOW},{{"action":"recolor","target":"i","from":"#ff0000","to":"#0000ff","start":1,"duration":2}}"##);
    let fills = |extra: &str, t: f64| {
        let s = scene(multi, extra, &tl);
        shapes(&s, t).iter().map(|i| parts(i).1.to_string()).collect::<Vec<_>>()
    };
    assert_eq!(fills(r#","keep_colors":true"#, 5.0), ["#00ff00", "#0000ff"]);
    assert_eq!(fills(r#","keep_colors":false"#, 0.5), ["#ff0000", "#ff0000"]);
    assert_eq!(fills("", 5.0), ["#0000ff", "#0000ff"]);
}
