//! V1b: circle extrusion hull, group style inheritance, animated style values.
use prayog_core::display::{DisplayList, Item};
use prayog_core::ir::Scene;
use prayog_core::motion::frame;

fn scene(extra_objs: &str, timeline: &str) -> Scene {
    let j = format!(
        r##"{{"version":"0.1","duration":4,"viewport":{{"w":400,"h":300}},"objects":[
        {{"id":"ax","type":"axes","x_range":[0,400,100],"y_range":[0,300,100],"rect":[0,0,400,300],"show":false}}
        {extra_objs}],"timeline":[{timeline}]}}"##
    );
    let s = Scene::from_json(&j).unwrap();
    assert!(s.validate().is_empty(), "{:?}", s.validate());
    s
}
const FADE: &str = r#"{"action":"fade_in","target":"X","start":0,"duration":0.1}"#;
fn poly(id: &str, style: &str) -> String {
    format!(
        r##",{{"id":"{id}","type":"polygon","on":"ax","points":[["100","100"],["200","100"],["200","200"],["100","200"]],"fill":"#58c4dd","closed":true,"color":"#58c4dd"{style}}}"##
    )
}
fn shadows(dl: &DisplayList) -> Vec<f32> {
    dl.iter().filter_map(|i| if let Item::Path { fx: Some(f), .. } = i { f.shadow.as_ref().map(|s| s.dy) } else { None }).collect()
}

#[test]
fn extruded_circle_is_a_hull_not_a_second_circle() {
    let s = scene(
        r##",{"id":"p","type":"point","on":"ax","x":"200","y":"150","radius":40,"color":"#ffd166","style":{"preset":"extruded"}}"##,
        &FADE.replace("X", "p"),
    );
    let dl = frame(&s, 1.0);
    let circles = dl.iter().filter(|i| matches!(i, Item::Circle { .. })).count();
    assert_eq!(circles, 1, "only the front face is a circle: {dl:?}");
    let hull = dl.iter().find_map(|i| match i {
        Item::Path { points, closed: true, fill: Some(_), .. } if points.len() > 20 => Some(points.clone()),
        _ => None,
    });
    let hull = hull.expect("a hull path");
    // all hull points lie within one radius of the segment from the front to the back centre
    let c = [200.0f32, 150.0];
    let b = [c[0] + 16.0 * 0.70710677, c[1] - 16.0 * 0.70710677];
    for p in hull {
        let (dx, dy) = (b[0] - c[0], b[1] - c[1]);
        let t = (((p[0] - c[0]) * dx + (p[1] - c[1]) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        let d = ((p[0] - (c[0] + t * dx)).powi(2) + (p[1] - (c[1] + t * dy)).powi(2)).sqrt();
        assert!((d - 40.0).abs() < 0.5 || d < 40.0, "hull point off the swept shape: {d}");
    }
}

#[test]
fn group_style_applies_to_children_without_style_only() {
    let objs = format!(
        "{}{}{}",
        poly("a", ""),
        poly("b", r#","style":{"shadow":{"dy":3,"opacity":0.5}}"#),
        r##",{"id":"g","type":"group","children":["a","b"],"style":{"shadow":{"dy":9,"opacity":0.5}}}"##
    );
    let s = scene(&objs, &FADE.replace("X", "g"));
    let mut d = shadows(&frame(&s, 1.0));
    d.sort_by(|x, y| x.partial_cmp(y).unwrap());
    assert_eq!(d, vec![3.0, 9.0], "child b keeps its own, a inherits the group's");
}

#[test]
fn style_tween_and_recolor_are_deterministic_and_validated() {
    let tl = format!(
        "{},{},{}",
        FADE.replace("X", "a"),
        r#"{"action":"style_tween","target":"a","prop":"shadow.dy","from":0,"to":10,"start":0,"duration":2,"ease":"linear"}"#,
        r##"{"action":"recolor","target":"a","prop":"shadow","from":"#000000","to":"#ff0000","start":0,"duration":2,"ease":"linear"}"##
    );
    let s = scene(&poly("a", r#","style":{"preset":"soft"}"#), &tl);
    let at = |t| frame(&s, t);
    assert_eq!(shadows(&at(1.0)), vec![5.0]);
    assert_eq!(shadows(&at(1.0)), shadows(&at(1.0)));
    assert_eq!(shadows(&at(3.0)), vec![10.0], "held after the end");
    let col = |dl: &DisplayList| dl.iter().find_map(|i| if let Item::Path { fx: Some(f), .. } = i { f.shadow.as_ref().map(|s| s.color.clone()) } else { None }).unwrap();
    assert_eq!(col(&at(1.0)), "#800000");
    // an object with no style at all can still be tweened
    let s2 = scene(&poly("a", ""), &tl.replace("\"preset\":\"soft\"", ""));
    assert_eq!(shadows(&frame(&s2, 1.0)), vec![5.0]);
    // bad prop is rejected
    let bad = Scene::from_json(
        r#"{"version":"0.1","duration":1,"objects":[{"id":"t","type":"text","text":"x","pos":[1,1],"size":20}],"timeline":[{"action":"style_tween","target":"t","prop":"nope","from":0,"to":1,"start":0,"duration":1}]}"#,
    )
    .unwrap();
    assert!(bad.validate().iter().any(|e| e.contains("style_tween prop")));
}
