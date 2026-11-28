//! Tests for the `math` object: shapes, reveal, colours, placement, validation.
use crate::display::{parse_path, path_bbox, PathSeg};
use crate::ir::Scene;
use crate::{frame, Item};

const M: &str = r##"{
  "version":"0.1","duration":4,
  "objects":[
    {"id":"m","type":"math","tex":"\\frac{\\id{num}{a}+b}{c}=x^2","pos":[100,200],"size":40,"color":"#ffffff",
     "node_colors":{"num":"#ff0000"}}
  ],
  "timeline":[{"action":"create","target":"m","start":0,"duration":2,"ease":"linear"}]}"##;

type Sh<'a> = (&'a str, u32, &'a str, &'a str, f32);

fn shapes(dl: &[Item]) -> Vec<Sh<'_>> {
    dl.iter()
        .filter_map(|i| match i {
            Item::Shape { id, node, d, fill, opacity, .. } => Some((id.as_str(), *node, d.as_str(), fill.as_str(), *opacity)),
            _ => None,
        })
        .collect()
}

fn ink(dl: &[Item]) -> [f32; 4] {
    dl.iter()
        .filter_map(|i| if let Item::Shape { d, .. } = i { path_bbox(d) } else { None })
        .fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |a, v| [a[0].min(v[0]), a[1].min(v[1]), a[2].max(v[2]), a[3].max(v[3])])
}

#[test]
fn emits_shapes_with_ids_and_node_ids() {
    let s = Scene::from_json(M).unwrap();
    let dl = frame(&s, 3.0);
    let sh = shapes(&dl);
    assert!(sh.len() >= 6, "{}", sh.len());
    assert!(sh.iter().all(|x| x.0 == "m" && x.4 == 1.0));
    assert!(sh.iter().all(|x| parse_path(x.2).is_some_and(|p| !p.is_empty())));
    assert!(sh.iter().any(|x| x.3 == "#ff0000"), "labelled node coloured");
    assert!(sh.iter().any(|x| x.3 == "#ffffff"), "others use the object colour");
    let ids: std::collections::BTreeSet<u32> = sh.iter().map(|x| x.1).collect();
    assert!(ids.len() >= 4, "distinct node ids: {ids:?}");
    // baseline-left anchor: ink starts near x = 100 and straddles y = 200
    let b = ink(&dl);
    assert!(b[0] >= 95.0 && b[0] < 110.0, "{b:?}");
    assert!(b[1] < 200.0 && b[3] > 200.0, "{b:?}");
}

#[test]
fn reveal_half_shows_about_half_in_order() {
    let s = Scene::from_json(&M.replace(r#""create""#, r#""create","mode":"glyph""#)).unwrap();
    let all = frame(&s, 3.0);
    let half = frame(&s, 1.0);
    let (n, h) = (shapes(&all).len(), shapes(&half).len());
    assert_eq!(h, n.div_ceil(2), "ceil(n * 0.5) of {n}");
    assert_eq!(shapes(&all)[..h], shapes(&half)[..], "reveal is a prefix in glyph order");
    assert!(shapes(&frame(&s, 0.0)).is_empty());
    assert_eq!(shapes(&frame(&s, 0.02)).len(), 1, "any progress shows the first shape");
}

#[test]
fn fade_align_and_validation() {
    let j = M.replace(r#""create""#, r#""fade_in""#).replace(r#""size":40,"#, r#""size":40,"align":"right","#);
    let s = Scene::from_json(&j).unwrap();
    let dl = frame(&s, 1.0);
    assert!(shapes(&dl).iter().all(|x| (x.4 - 0.5).abs() < 1e-6));
    let b = ink(&dl);
    assert!(b[2] <= 101.0 && b[2] > 90.0, "right edge sits at the anchor: {b:?}");
    let bad = M.replace(r"\\frac{\\id{num}{a}+b}{c}=x^2", r"\\frac{a");
    let errs = Scene::from_json(&bad).unwrap().validate();
    assert!(errs.iter().any(|e| e.contains("math `m`") && e.contains("position")), "{errs:?}");
    assert!(Scene::from_json(M).unwrap().validate().is_empty());
}

#[test]
fn bbox_helper_and_path_parser() {
    let s = Scene::from_json(M).unwrap();
    let b = crate::math_bbox(&s, "m").expect("bbox");
    assert!(b[0] >= 95.0 && b[2] > b[0] + 40.0 && b[1] < 200.0 && b[3] > 200.0, "{b:?}");
    assert!(crate::math_bbox(&s, "nope").is_none());
    let p = parse_path("M1 2L3.5 -4Q1 1 2 2C0 0 1 1 2 2Z").unwrap();
    assert_eq!(p.len(), 5);
    assert_eq!(p[4], PathSeg::Close);
    assert!(parse_path("M1 2A3").is_none());
}

#[test]
fn transform_moves_shapes() {
    let j = M.replace(r#""color":"#, r#""transform":{"translate":["50","0"]},"color":"#);
    let a = crate::math_bbox(&Scene::from_json(M).unwrap(), "m").unwrap();
    let b = crate::math_bbox(&Scene::from_json(&j).unwrap(), "m").unwrap();
    assert!((b[0] - a[0] - 50.0).abs() < 0.1, "{a:?} {b:?}");
}

fn shapes_owned(dl: &[Item]) -> Vec<(u32, String)> {
    shapes(dl).into_iter().map(|x| (x.1, x.3.to_string())).collect()
}

#[test]
fn recolor_with_parts_colours_only_the_named_nodes_over_time() {
    let j = M.replace(
        r#""timeline":["#,
        r##""timeline":[{"action":"recolor","target":"m","from":"#ffffff","to":"#00ff00","parts":["num"],"start":2,"duration":1,"ease":"linear"},"##,
    );
    let s = Scene::from_json(&j).unwrap();
    assert!(s.validate().is_empty(), "{:?}", s.validate());
    let lay = crate::math::layout("\\frac{\\id{num}{a}+b}{c}=x^2", true).unwrap();
    let num: std::collections::HashSet<u32> = crate::math::resolve_parts(&lay, &["num".to_string()]).into_iter().map(|n| n.0).collect();
    let at = |t: f64| shapes_owned(&frame(&s, t));
    // before the action the node colour from node_colors (red) is untouched
    assert!(at(1.5).iter().any(|x| num.contains(&x.0) && x.1 == "#ff0000"));
    // at the end the part is green and the rest keeps the object colour
    for (node, fill) in at(3.5) {
        assert_eq!(fill, if num.contains(&node) { "#00ff00" } else { "#ffffff" });
    }
    // an empty `parts` list recolours the whole object's base colour (node colours stay)
    let j2 = j.replace(r#""parts":["num"]"#, r#""parts":[]"#);
    let s2 = Scene::from_json(&j2).unwrap();
    assert!(shapes_owned(&frame(&s2, 3.5)).iter().all(|x| x.1 == "#00ff00" || x.1 == "#ff0000"));
    assert!(shapes_owned(&frame(&s2, 3.5)).iter().any(|x| x.1 == "#00ff00"));
}
