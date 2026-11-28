//! P20: scene_save / scene_open by repo-relative path; no stray sample copies.
use prayog_tools::io::DirIo;
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn tmp(tag: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("prayog-p20-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let d = base.join("root");
    std::fs::create_dir_all(d.join("web/src/scenes")).unwrap();
    d
}

fn sess(root: &Path, title: &str) -> Session {
    let mut s = Session::new(Box::new(DirIo(root.to_path_buf())));
    run(&mut s, "scene_new", json!({"title": title}));
    s
}

fn run(s: &mut Session, tool: &str, args: Value) -> Outcome {
    call(s, tool, args).unwrap_or_else(|e| panic!("{tool} failed: {e}"))
}
fn fail(s: &mut Session, tool: &str, args: Value) -> String {
    call(s, tool, args).err().unwrap_or_else(|| panic!("{tool} should have failed")).0
}

#[test]
fn path_write_creates_parents_and_returns_absolute() {
    let r = tmp("w");
    let mut s = sess(&r, "T");
    let o = run(&mut s, "scene_save", json!({"path": "projects/a/b/s.json"}));
    let p = r.join("projects/a/b/s.json");
    assert!(p.is_file());
    assert_eq!(o.data["path"].as_str().unwrap(), p.display().to_string());
    assert!(std::path::Path::new(o.data["path"].as_str().unwrap()).is_absolute());
    let _ = std::fs::remove_dir_all(r.parent().unwrap());
}

#[test]
fn bad_paths_rejected() {
    let r = tmp("bad");
    let mut s = sess(&r, "T");
    for p in ["../x.json", "a/../../x.json", "/etc/x.json", "a/b.txt", "", "a//b.json", "C:/x.json"] {
        let e = fail(&mut s, "scene_save", json!({"path": p}));
        assert!(e.contains("invalid path"), "{p}: {e}");
    }
    assert!(fail(&mut s, "scene_open", json!({"path": "../x.json"})).contains("invalid path"));
    assert!(!r.parent().unwrap().join("x.json").exists());
    let _ = std::fs::remove_dir_all(r.parent().unwrap());
}

#[test]
fn default_location_is_projects_title_slug() {
    let r = tmp("def");
    let mut s = sess(&r, "Chain Rule: Intro!");
    run(&mut s, "scene_save", json!({}));
    assert!(r.join("projects/chain-rule-intro/scene.json").is_file());
    let _ = std::fs::remove_dir_all(r.parent().unwrap());
}

#[test]
fn no_stray_sample_without_as_sample() {
    let r = tmp("stray");
    let mut s = sess(&r, "Lesson");
    run(&mut s, "scene_save", json!({"name": "lesson"}));
    run(&mut s, "scene_save", json!({}));
    assert_eq!(std::fs::read_dir(r.join("web/src/scenes")).unwrap().count(), 0);
    let o = run(&mut s, "scene_save", json!({"name": "demo", "as_sample": true}));
    assert!(r.join("web/src/scenes/demo.json").is_file());
    assert!(o.summary.contains("SAMPLES"));
    let _ = std::fs::remove_dir_all(r.parent().unwrap());
}

#[test]
fn open_by_path_round_trips() {
    let r = tmp("rt");
    let mut s = sess(&r, "Round Trip");
    run(&mut s, "scene_save", json!({"path": "projects/rt/scene.json"}));
    let mut s2 = Session::new(Box::new(DirIo(r.clone())));
    run(&mut s2, "scene_open", json!({"path": "projects/rt/scene.json"}));
    assert_eq!(s2.scene()["title"], "Round Trip");
    assert!(fail(&mut s2, "scene_open", json!({"path": "projects/none/scene.json"})).contains("cannot read"));
    let _ = std::fs::remove_dir_all(r.parent().unwrap());
}
