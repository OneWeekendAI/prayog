//! `\ce{..}` chemistry typesetting through the `text_math` tool.
//! Set `SHOWCASE=1` to also write projects/chemistry/showcase/ce.png (gitignored).
use prayog_core::{frame_compiled, Compiled};
use prayog_tools::{call, Session};
use serde_json::json;

fn all_on() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    s
}

const EQUATIONS: [&str; 5] = [
    "\\ce{2H2 + O2 -> 2H2O}",
    "\\ce{CH3COOH <=> CH3COO^- + H^+}",
    "\\ce{Ca(OH)2(aq) + SO4^2-(aq) ->[heat][catalyst] CaSO4*2H2O(s)}",
    "\\ce{^{238}_{92}U -> ^{234}_{90}Th + ^{4}_{2}He}",
    "\\ce{Cu^2+ + 2e^- <=>[\\text{slow}] Cu(s)}",
];

#[test]
fn ce_renders_through_text_math() {
    let mut s = all_on();
    for (i, tex) in EQUATIONS.iter().enumerate() {
        let id = format!("eq{i}");
        call(&mut s, "text_math", json!({"id": id, "tex": tex, "at": [640, 90 + 135 * i], "size": 52}))
            .unwrap_or_else(|e| panic!("text_math {tex}: {e}"));
        call(&mut s, "anim_fade_in", json!({"target": id, "start": 0, "duration": 0.1})).unwrap();
    }
    assert!(call(&mut s, "text_math", json!({"tex": "\\ce{A ->[x}", "at": [640, 360]})).is_err());
    let cp = Compiled::new(s.typed().unwrap());
    if std::env::var("SHOWCASE").is_ok() {
        let dl = frame_compiled(&cp, 1.0);
        let img = prayog_raster::render(&dl, cp.scene.viewport.w, cp.scene.viewport.h, &cp.scene.background, 1400).unwrap();
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../projects/chemistry/showcase");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("ce.png"), prayog_raster::encode_png(&img).unwrap()).unwrap();
    }
}
