//! Q2a: writing wide TeX never leaves a lone glyph on screen; short TeX is still written glyph by glyph.
use prayog_core::ir::{ActionKind, Scene};
use prayog_core::motion::frame;
use std::path::{Path, PathBuf};

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, out);
        } else if p.file_name().is_some_and(|n| n == "scene.json") {
            out.push(p);
        }
    }
}

/// Frames (0.05 s steps inside a write) where a wide math object (over 6 shapes) shows exactly one visible shape.
fn lone_frames(s: &Scene) -> usize {
    let mut total = 0;
    for a in s.timeline.iter().filter(|a| matches!(a.kind, ActionKind::Create { .. })) {
        let ActionKind::Create { target, .. } = &a.kind else { continue };
        let end = frame(s, a.start + a.duration + 0.01);
        let full = end.iter().filter(|it| matches!(it, prayog_core::display::Item::Shape { id, .. } if id == target)).count();
        if full <= prayog_core::math::AUTO_GLYPHS {
            continue;
        }
        let mut t = a.start;
        while t < a.start + a.duration {
            let n = frame(s, t)
                .iter()
                .filter(|it| matches!(it, prayog_core::display::Item::Shape { id, opacity, .. } if id == target && *opacity > 0.02))
                .count();
            if n == 1 {
                total += 1;
            }
            t += 0.05;
        }
    }
    total
}

fn with_mode(s: &Scene, mode: &str) -> Scene {
    let mut s = s.clone();
    for a in s.timeline.iter_mut() {
        if let ActionKind::Create { mode: m, .. } = &mut a.kind {
            *m = Some(mode.into());
        }
    }
    s
}

#[test]
fn curriculum_v2_lone_fragments() {
    let mut files = Vec::new();
    walk(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../projects/maths/curriculum-v2"), &mut files);
    let (mut before, mut after) = (0, 0);
    for f in files {
        let Ok(s) = Scene::from_json(&std::fs::read_to_string(&f).unwrap()) else { continue };
        before += lone_frames(&with_mode(&s, "glyph"));
        after += lone_frames(&s);
    }
    eprintln!("lone fragment frames: glyph {before}, auto {after}");
    assert!(after == 0, "auto should have fewer lone frames: {before} -> {after}");
}

fn one_write(tex: &str, mode: Option<&str>) -> Scene {
    let m = mode.map_or(String::new(), |m| format!(r#","mode":"{m}""#));
    let j = format!(
        r##"{{"version":"0.1","duration":3.0,"background":"#000","viewport":{{"w":1280.0,"h":720.0}},"objects":[{{"id":"q","type":"math","align":"center","pos":[640.0,300.0],"size":64.0,"tex":{tex:?},"display":true}}],
        "timeline":[{{"id":"w","action":"create","target":"q","start":0.0,"duration":2.0,"ease":"linear"{m}}}]}}"##
    );
    Scene::from_json(&j).unwrap()
}

/// Visible-shape counts of `q` at 0.05 s steps through the write.
fn counts(s: &Scene) -> Vec<usize> {
    (0..40)
        .map(|i| frame(s, i as f64 * 0.05).iter().filter(|it| matches!(it, prayog_core::display::Item::Shape { id, opacity, .. } if id == "q" && *opacity > 0.02)).count())
        .collect()
}

#[test]
fn wide_tex_write_never_shows_a_lone_glyph() {
    let tex = r"\left(x+1\right)\left(x-2\right)=x^2-x-2";
    for mode in [None, Some("auto"), Some("term"), Some("fade")] {
        let c = counts(&one_write(tex, mode));
        assert!(c.iter().all(|&n| n != 1), "{mode:?}: {c:?}");
        assert_eq!(*c.last().unwrap(), c.iter().copied().max().unwrap());
    }
}

#[test]
fn short_tex_is_still_written_glyph_by_glyph() {
    let a = counts(&one_write("y=mx", None));
    let g = counts(&one_write("y=mx", Some("glyph")));
    assert_eq!(a, g);
    assert!(a.contains(&1));
}
