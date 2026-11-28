use prayog_core::ir::{Scene, MAX_DURATION};
use std::path::Path;

fn base(duration: &str, w: &str, h: &str) -> String {
    format!(r##"{{"version":"0.1","duration":{duration},"viewport":{{"w":{w},"h":{h}}},"background":"#000","objects":[],"timeline":[]}}"##)
}

fn errs(j: &str) -> Vec<String> {
    Scene::from_json(j).map(|s| s.validate()).unwrap_or_else(|e| vec![e])
}

#[test]
fn ok_baseline() {
    assert!(errs(&base("10", "1600", "900")).is_empty(), "{:?}", errs(&base("10", "1600", "900")));
}

#[test]
fn over_limit_rejected() {
    assert!(!errs(&base(&format!("{}", MAX_DURATION + 1.0), "1600", "900")).is_empty());
    assert!(!errs(&base("1e300", "1600", "900")).is_empty());
    assert!(!errs(&base("10", "100000", "100")).is_empty());
    assert!(!errs(&base("10", "100", "100000")).is_empty());
    assert!(!errs(&base("10", "1e39", "1")).is_empty());
}

fn walk(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, out);
        } else if p.file_name().is_some_and(|n| n == "scene.json") {
            out.push(p);
        }
    }
}

#[test]
fn all_project_scenes_validate() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../projects");
    let mut files = Vec::new();
    walk(&root, &mut files);
    assert!(files.len() > 10);
    for f in files {
        let s = Scene::from_json(&std::fs::read_to_string(&f).unwrap()).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        let e = s.validate();
        assert!(e.is_empty(), "{}: {e:?}", f.display());
    }
}
