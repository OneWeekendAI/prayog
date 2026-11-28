//! Golden digests of frames for every project scene. Regenerate with GOLDEN_UPDATE=1.
use prayog_core::ir::Scene;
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

fn fnv(h: &mut u64, bytes: &[u8]) {
    for b in bytes {
        *h ^= *b as u64;
        *h = h.wrapping_mul(0x100000001b3);
    }
}

#[test]
fn golden_frames() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../projects");
    let mut files = Vec::new();
    walk(&root, &mut files);
    files.sort();
    let mut out = String::new();
    for f in files {
        let Ok(s) = Scene::from_json(&std::fs::read_to_string(&f).unwrap()) else { continue };
        if !s.validate().is_empty() {
            continue;
        }
        let mut h: u64 = 0xcbf29ce484222325;
        let n = 10;
        for i in 0..n {
            let t = s.duration * (i as f64) / ((n - 1) as f64);
            let dl = prayog_core::motion::frame(&s, t);
            fnv(&mut h, format!("{dl:?}").as_bytes());
        }
        let rel = f.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
        out.push_str(&format!("{rel} {h:016x}\n"));
    }
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden_frames.txt");
    if std::env::var("GOLDEN_UPDATE").is_ok() {
        std::fs::write(&path, &out).unwrap();
    }
    let want = std::fs::read_to_string(&path).expect("golden_frames.txt missing; run with GOLDEN_UPDATE=1");
    assert_eq!(out, want, "frame digests changed");
}
