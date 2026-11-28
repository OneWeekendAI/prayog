//! Tests for the equation morph: matching, endpoints, arc, determinism, validation.
use crate::display::{path_bbox, Item};
use crate::ir::Scene;
use crate::morph::{plan, segments};
use crate::{frame, math};
use prayog_typeset::ShapeKind;
use std::collections::BTreeMap;

fn base(tex: &str) -> String {
    format!(r##"{{"id":"eq","type":"math","tex":{},"pos":[200,300],"size":64}}"##, serde_json::to_string(tex).unwrap())
}

/// Scene with one math object `eq` shown from t=0 and one morph action at t=1 lasting 2 s.
fn morph_scene(from: &str, extra: &str) -> Scene {
    let j = format!(
        r##"{{"version":"0.1","duration":5,"objects":[{}],"timeline":[{{"action":"fade_in","target":"eq","start":0,"duration":0}},{{"action":"morph","target":"eq",{extra},"start":1,"duration":2,"ease":"linear"}}]}}"##,
        base(from)
    );
    Scene::from_json(&j).unwrap_or_else(|e| panic!("{e}\n{j}"))
}

fn standalone(tex: &str) -> Vec<Item> {
    let j = format!(r##"{{"version":"0.1","duration":5,"objects":[{}],"timeline":[{{"action":"fade_in","target":"eq","start":0,"duration":0}}]}}"##, base(tex));
    frame(&Scene::from_json(&j).unwrap(), 0.0)
}

fn lay(tex: &str) -> std::rc::Rc<prayog_typeset::Layout> {
    math::layout(tex, true).unwrap()
}

fn ch(l: &prayog_typeset::Layout, i: usize) -> char {
    match &l.shapes[i].kind {
        ShapeKind::Glyph { ch, .. } => *ch,
        _ => '-',
    }
}

fn run(a: &str, b: &str, map: &[(&str, &str)]) -> crate::morph::Plan {
    let m: BTreeMap<String, String> = map.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    plan(&lay(a), &lay(b), 0.0, 0.0, &m).unwrap()
}

fn centre(it: &Item) -> [f32; 2] {
    let Item::Shape { d, .. } = it else { panic!("not a shape") };
    let b = path_bbox(d).unwrap();
    [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0]
}

#[test]
fn x_plus_3_equals_7_to_x_equals_7_minus_3() {
    let (a, b) = ("x+3=7", "x=7-3");
    let p = run(a, b, &[]);
    let (la, lb) = (lay(a), lay(b));
    assert_eq!(p.pairs.len(), 4, "{p:?}");
    for &(s, d) in &p.pairs {
        assert_eq!(ch(&la, s), ch(&lb, d));
    }
    assert_eq!(p.outs.iter().map(|&i| ch(&la, i)).collect::<String>(), "+");
    assert_eq!(p.ins.iter().map(|&i| ch(&lb, i)).collect::<String>(), "\u{2212}");
    // the 3 moves right, and with an arc it goes over the top of the straight path
    let line = morph_scene(a, r#""to_tex":"x=7-3","path":"line""#);
    let arc = morph_scene(a, r#""to_tex":"x=7-3","path":"arc""#);
    let three_s = p.pairs.iter().find(|&&(s, _)| ch(&la, s) == '3').unwrap().0;
    let node = la.shapes[three_s].node.0;
    let at = |s: &Scene, t: f64| {
        let dl = frame(s, t);
        centre(dl.iter().find(|i| matches!(i, Item::Shape { node: n, .. } if *n == node)).unwrap())
    };
    let (c0, c1, cl, ca) = (at(&line, 1.0), at(&line, 2.99), at(&line, 2.0), at(&arc, 2.0));
    assert!(c1[0] > c0[0] + 50.0, "3 moves to the right");
    assert!((cl[0] - ca[0]).abs() < 0.5, "same x at the midpoint");
    assert!(ca[1] < cl[1] - 10.0, "arc swings above the straight path: {ca:?} vs {cl:?}");
}

#[test]
fn binomial_square_expands() {
    let (a, b) = ("(a+b)^2", "a^2+2ab+b^2");
    let p = run(a, b, &[]);
    let (la, lb) = (lay(a), lay(b));
    assert!(p.pairs.len() >= 4, "{p:?}");
    for &(s, d) in &p.pairs {
        assert_eq!(ch(&la, s), ch(&lb, d));
    }
    // a, b, + and the exponent 2 are kept; the parentheses fade out, the new terms fade in
    let kept: String = p.pairs.iter().map(|&(s, _)| ch(&la, s)).collect();
    for c in ['a', 'b', '+', '2'] {
        assert!(kept.contains(c) || kept.contains(prayog_typeset::typeset(&c.to_string(), true).map(|l| ch(&l, 0)).unwrap()), "{c} kept: {kept}");
    }
    assert!(!p.outs.is_empty() && !p.ins.is_empty());
    assert_eq!(p.pairs.len() + p.outs.len(), la.shapes.len());
    assert_eq!(p.pairs.len() + p.ins.len(), lb.shapes.len());
}

#[test]
fn id_tags_decide_the_pairing() {
    // untagged: the first x goes to the first x; tagged: the \id{k} x goes to the \id{k} x
    let plain = run("x+x", "x+x", &[]);
    assert_eq!(plain.pairs, vec![(0, 0), (1, 1), (2, 2)]);
    let tagged = run(r"\id{k}{x}+x", r"x+\id{k}{x}", &[]);
    assert!(tagged.pairs.contains(&(0, 2)), "{tagged:?}");
    assert!(tagged.pairs.contains(&(2, 0)), "{tagged:?}");
    assert!(tagged.outs.is_empty() && tagged.ins.is_empty());
    // a tagged group whose content changed is matched inside itself
    let inner = run(r"\id{p}{a+b}=c", r"c=\id{p}{b+a}", &[]);
    assert!(inner.outs.is_empty() && inner.ins.is_empty(), "{inner:?}");
}

#[test]
fn map_overrides_force_matches() {
    let (a, b) = ("x+3=7", "x=7-3");
    let p = run(a, b, &[("+", "-")]);
    let (la, lb) = (lay(a), lay(b));
    let plus = p.pairs.iter().find(|&&(s, _)| ch(&la, s) == '+').expect("+ is mapped");
    assert_eq!(ch(&lb, plus.1), '\u{2212}');
    assert!(p.outs.is_empty() && p.ins.is_empty(), "{p:?}");
    // a TeX run of terms
    let q = run("x+3=7", "7=x+3", &[("x+3", "x+3")]);
    assert_eq!(q.pairs.len(), 5);
    assert!(plan(&lay(a), &lay(b), 0.0, 0.0, &BTreeMap::from([("nope".to_string(), "x".to_string())])).is_err());
}

#[test]
fn identical_tex_is_a_noop() {
    let s = morph_scene("x+3=7", r#""to_tex":"x+3=7""#);
    let (segs, errs) = segments(&s);
    assert!(errs.is_empty());
    assert!(segs["eq"][0].noop);
    let p = &segs["eq"][0].plan;
    assert!(p.outs.is_empty() && p.ins.is_empty() && p.pairs.len() == 5);
    let want = standalone("x+3=7");
    for t in [0.5, 1.0, 1.7, 3.0, 4.0] {
        assert_eq!(frame(&s, t), want, "t={t}");
    }
}

#[test]
fn endpoints_equal_standalone_renders() {
    for (a, b) in [("x+3=7", "x=7-3"), ("(a+b)^2", "a^2+2ab+b^2"), (r"\frac{1}{2}+x", r"x+\frac{1}{2}")] {
        let s = morph_scene(a, &format!(r#""to_tex":{},"path":"arc""#, serde_json::to_string(b).unwrap()));
        assert_eq!(frame(&s, 0.0), standalone(a), "{a}: t=0");
        assert_eq!(frame(&s, 1.0), standalone(a), "{a}: start");
        assert_eq!(frame(&s, 3.0), standalone(b), "{a}: end");
        assert_eq!(frame(&s, 4.5), standalone(b), "{a}: after");
        assert_ne!(frame(&s, 2.0), standalone(a));
        assert_ne!(frame(&s, 2.0), standalone(b));
    }
}

#[test]
fn morph_into_another_math_object_takes_its_placement() {
    let j = r##"{"version":"0.1","duration":5,"objects":[
        {"id":"eq","type":"math","tex":"x+3=7","pos":[100,200],"size":48,"color":"#ff0000"},
        {"id":"goal","type":"math","tex":"x=7-3","pos":[500,400],"size":80}],
      "timeline":[{"action":"fade_in","target":"eq","start":0,"duration":0},
        {"action":"morph","target":"eq","to":"goal","start":1,"duration":2}]}"##;
    let s = Scene::from_json(j).unwrap();
    assert!(s.validate().is_empty(), "{:?}", s.validate());
    let strip = |mut dl: Vec<Item>| {
        dl.iter_mut().for_each(|i| i.set_id(""));
        dl
    };
    let only_goal = Scene::from_json(&j.replace(r#"{"action":"fade_in","target":"eq","start":0,"duration":0},"#, r#"{"action":"fade_in","target":"goal","start":0,"duration":0},{"action":"fade_out","target":"eq","start":0,"duration":0},"#)).unwrap();
    // `goal` itself is never shown by the morph; `eq` ends exactly as `goal` would draw
    let end = strip(frame(&s, 3.5));
    let want = strip(frame(&only_goal, 3.5).into_iter().filter(|i| matches!(i, Item::Shape { id, .. } if id == "goal")).collect());
    // eq keeps its own colour override only when it has one; compare shape geometry
    let geo = |dl: &[Item]| dl.iter().map(|i| if let Item::Shape { d, .. } = i { d.clone() } else { String::new() }).collect::<Vec<_>>();
    assert_eq!(geo(&end), geo(&want));
    assert!(frame(&s, 0.5).iter().all(|i| matches!(i, Item::Shape { id, .. } if id == "eq")));
}

#[test]
fn chained_morphs_continue_from_the_previous_state() {
    let j = format!(
        r##"{{"version":"0.1","duration":9,"objects":[{}],"timeline":[{{"action":"fade_in","target":"eq","start":0,"duration":0}},
        {{"action":"morph","target":"eq","to_tex":"x+3=7","start":4,"duration":1}},
        {{"action":"morph","target":"eq","to_tex":"x=7-3","start":1,"duration":1}}]}}"##,
        base("2x+6=14")
    );
    // note: the order in the file is not the order in time
    let s = Scene::from_json(&j.replace("2x+6=14", "x+3=7").replace(r#""to_tex":"x+3=7","start":4"#, r#""to_tex":"x=7-3+1","start":4"#)).unwrap();
    assert!(s.validate().is_empty(), "{:?}", s.validate());
    let (segs, _) = segments(&s);
    let v = &segs["eq"];
    assert_eq!((v[0].from.tex.as_str(), v[0].to.tex.as_str()), ("x+3=7", "x=7-3"));
    assert_eq!((v[1].from.tex.as_str(), v[1].to.tex.as_str()), ("x=7-3", "x=7-3+1"));
    assert_eq!(frame(&s, 3.0), standalone("x=7-3"));
}

#[test]
fn no_nan_anywhere_and_deterministic() {
    for (a, b, extra) in [("x+3=7", "x=7-3", r#""path":"arc""#), ("(a+b)^2", "a^2+2ab+b^2", r#""path":"line""#), (r"\frac{a}{b}=\sqrt{c}", r"\sqrt{c}=\frac{a}{b}", r#""path":"arc""#), ("x", "x", r#""path":"arc""#)] {
        let s = morph_scene(a, &format!(r#""to_tex":{},{extra}"#, serde_json::to_string(b).unwrap()));
        let mut t = 0.0;
        while t <= 4.0 {
            let dl = frame(&s, t);
            assert!(!dl.is_empty());
            for it in &dl {
                let Item::Shape { d, opacity, .. } = it else { continue };
                assert!(!d.contains("NaN") && !d.contains("inf"), "{a}->{b} t={t}: {d}");
                assert!(opacity.is_finite() && *opacity >= 0.0 && *opacity <= 1.0);
            }
            assert_eq!(dl, frame(&s, t), "deterministic");
            t += 0.05;
        }
    }
    assert_eq!(run("(a+b)^2", "a^2+2ab+b^2", &[]), run("(a+b)^2", "a^2+2ab+b^2", &[]));
}

#[test]
fn simultaneous_midpoint_moves_matched_glyphs_and_fades_the_rest() {
    let s = morph_scene("x+3=7", r#""to_tex":"x=7-3","stage":false"#);
    let dl = frame(&s, 2.0);
    let ops: Vec<f32> = dl.iter().map(|i| if let Item::Shape { opacity, .. } = i { *opacity } else { 1.0 }).collect();
    // 4 matched at full opacity, the + and the new - both faint (the fades overlap a little)
    assert_eq!(dl.len(), 6);
    assert_eq!(ops.iter().filter(|o| **o == 1.0).count(), 4);
    assert!(ops.iter().filter(|o| **o < 1.0).all(|o| *o > 0.0 && *o < 0.5));
    assert_eq!(frame(&s, 1.3).len(), 5, "the + is still fading out, the - not in yet");
    assert_eq!(frame(&s, 2.6).len(), 5, "the + is gone, the - is fading in");
}

#[test]
fn staged_midpoint_has_only_the_travellers() {
    let s = morph_scene("x+3=7", r#""to_tex":"x=7-3""#);
    assert_eq!(frame(&s, 2.0).len(), 4, "leftovers gone, newcomers not yet there");
    assert_eq!(frame(&s, 1.2).len(), 5, "p=0.1: the + fades while the rest still stands");
    // nothing travels during the fade-out phase
    let start = standalone("x+3=7");
    let dl = frame(&s, 1.0 + 2.0 * 0.15);
    let pos = |dl: &[Item], n: u32| centre(dl.iter().find(|i| matches!(i, Item::Shape { node, .. } if *node == n)).unwrap());
    for it in dl.iter() {
        let Item::Shape { node, .. } = it else { continue };
        let (a, b) = (pos(&dl, *node), pos(&start, *node));
        assert!((a[0] - b[0]).abs() < 1.0 && (a[1] - b[1]).abs() < 1.0, "node {node} moved early");
    }
}

/// One drawn glyph of a morph frame.
struct G {
    bb: [f32; 4],
    op: f32,
}

/// Frame at progress `p` of the morph in `morph_scene` (start 1 s, 2 s long): travellers first, then leavers, then newcomers.
fn glyphs(s: &Scene, p: f64, pairs: usize) -> (Vec<G>, Vec<G>, Vec<G>) {
    let dl = frame(s, 1.0 + 2.0 * p);
    let mut gs: Vec<G> = dl
        .iter()
        .filter_map(|i| match i {
            Item::Shape { d, opacity, .. } => path_bbox(d).map(|bb| G { bb, op: *opacity }),
            _ => None,
        })
        .collect();
    let rest = gs.split_off(pairs);
    let (outs, ins) = if p < 0.3 { (rest, Vec::new()) } else { (Vec::new(), rest) };
    (gs, outs, ins)
}

fn area(b: &[f32; 4]) -> f32 {
    (b[2] - b[0]).max(0.0) * (b[3] - b[1]).max(0.0)
}

fn inter(a: &[f32; 4], b: &[f32; 4]) -> [f32; 4] {
    [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])]
}

/// Problems found in the frames of a morph: fraction-like stacking of a newcomer over a traveller, and glyphs piled on each other.
fn problems(from: &str, to: &str, extra: &str) -> Vec<String> {
    let s = morph_scene(from, &format!(r#""to_tex":{},{extra}"#, serde_json::to_string(to).unwrap()));
    let pairs = run(from, to, &[]).pairs.len();
    let em = 64.0;
    let mut bad = Vec::new();
    for k in 1..200 {
        let p = k as f64 / 200.0;
        let (mv, outs, ins) = glyphs(&s, p, pairs);
        // a fading-in glyph must not sit above/below a traveller like a fraction (shares > 50% of the width, closer than 0.5 em)
        for n in ins.iter().filter(|g| g.op > 0.05) {
            for m in &mv {
                let w = (n.bb[2].min(m.bb[2]) - n.bb[0].max(m.bb[0])).max(0.0);
                let narrow = (n.bb[2] - n.bb[0]).min(m.bb[2] - m.bb[0]).max(1e-3);
                let gap = (n.bb[1].max(m.bb[1]) - n.bb[3].min(m.bb[3])).max(0.0);
                if w / narrow > 0.5 && gap < 0.5 * em && w > 0.0 {
                    bad.push(format!("p={p}: newcomer stacked on a traveller (w {:.0}%, gap {gap:.0}px)", w / narrow * 100.0));
                }
            }
        }
        // no two visible glyphs piled on each other
        let all: Vec<&G> = mv.iter().chain(&outs).chain(&ins).filter(|g| g.op > 0.05).collect();
        for i in 0..all.len() {
            for j in i + 1..all.len() {
                let (a, b) = (all[i], all[j]);
                let ov = area(&inter(&a.bb, &b.bb));
                if ov > 0.3 * area(&a.bb).min(area(&b.bb)) {
                    bad.push(format!("p={p}: two glyphs overlap by {:.0}% of the smaller", ov / area(&a.bb).min(area(&b.bb)) * 100.0));
                }
            }
        }
    }
    bad
}

#[test]
fn staged_morph_has_no_stacked_or_piled_glyphs() {
    for (a, b, extra) in [
        ("x+3=7", "x=7-3", r#""path":"arc""#),
        ("(a+b)^2", "a^2+2ab+b^2", r#""path":"arc""#),
    ] {
        let bad = problems(a, b, extra);
        assert!(bad.is_empty(), "{a} -> {b} ({extra}): {} problems, first {:?}", bad.len(), bad.first());
    }
}

#[test]
fn the_checks_catch_the_simultaneous_morph() {
    // the old behaviour (everything at once) must trip them, or they prove nothing
    let a = problems("x+3=7", "x=7-3", r#""path":"arc","stage":false"#);
    let b = problems("(a+b)^2", "a^2+2ab+b^2", r#""path":"arc","stage":false"#);
    assert!(a.iter().any(|m| m.contains("stacked")), "x+3=7 simultaneous: {a:?}");
    assert!(b.iter().any(|m| m.contains("overlap")), "square simultaneous: {:?}", b.len());
}

#[test]
fn staged_arc_clears_the_formula_and_newcomers_wait_for_the_travellers() {
    let a = "x+3=7";
    let s = morph_scene(a, r#""to_tex":"x=7-3","path":"arc""#);
    let p = run(a, "x=7-3", &[]);
    let la = lay(a);
    let three = p.pairs.iter().position(|&(si, _)| ch(&la, si) == '3').unwrap();
    // the formula's top edge, from the standalone render
    let top = standalone(a).iter().filter_map(|i| if let Item::Shape { d, .. } = i { path_bbox(d) } else { None }).map(|b| b[1]).fold(f32::MAX, f32::min);
    let mut lowest = f32::MAX;
    let mut done_when_newcomer = Vec::new();
    for k in 1..400 {
        let pr = k as f64 / 400.0;
        let (mv, _, ins) = glyphs(&s, pr, p.pairs.len());
        lowest = lowest.min(mv[three].bb[3]);
        if ins.iter().any(|g| g.op > 0.0) {
            done_when_newcomer.push(pr);
        }
    }
    // at its peak the 3 sits clear above the formula (its bottom ~0.8 em over the top edge)
    assert!(lowest <= top - 0.7 * 64.0, "peak bottom {lowest} vs formula top {top}");
    // newcomers start only once the travellers are (nearly) there
    let first = done_when_newcomer[0];
    let (mv, _, _) = glyphs(&s, first, p.pairs.len());
    let end = glyphs(&s, 0.999, p.pairs.len()).0;
    let st = glyphs(&s, 0.001, p.pairs.len()).0;
    let frac = (mv[three].bb[0] - st[three].bb[0]) / (end[three].bb[0] - st[three].bb[0]);
    assert!(frac >= 0.85, "the 3 is only {frac:.2} of the way when the - starts to appear (p={first})");
    assert!(first >= 0.7, "newcomers in the last part only: {first}");
}

#[test]
fn validation_reports_bad_morphs() {
    let bad = |extra: &str| morph_scene("x+3=7", extra).validate();
    assert!(bad(r#""to_tex":"x=\\frac{""#).iter().any(|e| e.contains("to_tex")));
    assert!(bad(r#""path":"arc""#).iter().any(|e| e.contains("exactly one")));
    assert!(bad(r#""to_tex":"x","to":"eq""#).iter().any(|e| e.contains("exactly one")));
    assert!(bad(r#""to_tex":"x=7-3","path":"zigzag""#).iter().any(|e| e.contains("path")));
    assert!(bad(r#""to_tex":"x=7-3","map":{"q":"x"}"#).iter().any(|e| e.contains("matches nothing")));
    assert!(bad(r#""to":"ghost""#).iter().any(|e| e.contains("another math object")));
    assert!(bad(r#""to_tex":"x=7-3","map":{"3":"3"}"#).is_empty());
}
