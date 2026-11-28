//! Q3e: lint -> autofix -> lint over the curriculum-v3 scenes, in memory (no file is written). Prints move counts.
//! Run: cargo test -p prayog-tools --test q3e_v3 -- --ignored --nocapture
use prayog_tools::{call, Session};
use serde_json::{json, Value};

#[test]
#[ignore]
fn v3_autofix_metrics() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../projects/maths/curriculum-v3");
    let (mut moves, mut shrinks, mut max_d, mut issues_before, mut issues_after, mut n) = (0, 0, 0.0f64, 0, 0, 0);
    let mut dirs: Vec<_> = std::fs::read_dir(&root).unwrap().flatten().map(|e| e.path()).filter(|p| p.join("scene.json").exists()).collect();
    dirs.sort();
    for d in dirs {
        let scene: Value = serde_json::from_str(&std::fs::read_to_string(d.join("scene.json")).unwrap()).unwrap();
        let mut s = Session::default();
        s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
        call(&mut s, "scene_new", json!({})).unwrap();
        let mut doc = s.doc().clone();
        doc.scene = scene;
        doc.auto_duration = false;
        s.replace(doc).unwrap();
        let count = |s: &mut Session| call(s, "lint_scene", json!({})).map(|o| o.data["issues"].as_array().map_or(0, |a| a.len())).unwrap_or(0);
        let b = count(&mut s);
        let Ok(o) = call(&mut s, "lesson_autofix", json!({})) else { continue };
        let a = count(&mut s);
        n += 1;
        issues_before += b;
        issues_after += a;
        let mut sc_max = 0.0f64;
        for f in o.data["fixed"].as_array().unwrap() {
            let w = f["what"].as_str().unwrap_or("");
            if w.contains("moved") {
                moves += 1;
                if let Some(p) = w.find("by (") {
                    let nums: Vec<f64> = w[p + 4..].split(')').next().unwrap_or("").split(',').filter_map(|x| x.trim().parse().ok()).collect();
                    let m = nums.iter().fold(0.0f64, |a, x| a.max(x.abs()));
                    sc_max = sc_max.max(m);
                }
            }
            if w.contains("shrunk") {
                shrinks += 1;
            }
        }
        max_d = max_d.max(sc_max);
        println!("V3 {} issues {b}->{a} max_move {sc_max:.0}", d.file_name().unwrap().to_string_lossy());
    }
    println!("V3TOTAL scenes {n} issues {issues_before}->{issues_after} moves {moves} shrinks {shrinks} max_displacement {max_d:.0}");
}
