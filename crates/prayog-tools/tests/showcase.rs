//! Renders flat (before) and 2.5D (after) contact sheets of the pilot physics tools.
//! Run: `SHOWCASE=1 cargo test -p prayog-tools --test showcase -- --ignored --nocapture`
//! Output: projects/physics/showcase/<scene>-before.png (flat) and <scene>-after.png (2.5D). Add a scene by pushing to `scenes()`.
use prayog_core::{frame_compiled, Compiled};
use prayog_tools::{call, Session};
use serde_json::json;

type Build = fn(&str) -> Session;

fn all_on() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    s
}

fn projectile(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 42, "y_max": 12, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_projectile", json!({"speed": 20, "angle": 45, "style": style, "start": 0, "show_components": true})).unwrap();
    s
}

fn spring(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 6.8, "y_max": 1.8, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_shm", json!({"mass": 1, "k": 4, "amplitude": 1.5, "style": style, "start": 0, "graph": false})).unwrap();
    s
}

fn circuit(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 14, "y_max": 8, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_circuit", json!({"layout": "parallel", "v": 9, "resistors": [6, 3], "style": style, "start": 0})).unwrap();
    s
}

fn circuit_bulb(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 14, "y_max": 8, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_circuit", json!({"layout": "series", "v": 9, "resistors": [4, 5], "bulb": true, "rated_power": 8, "style": style, "start": 0})).unwrap();
    s
}

fn scenes() -> Vec<(&'static str, Build)> {
    vec![("projectile", projectile), ("spring", spring), ("circuit", circuit), ("circuit-bulb", circuit_bulb)]
}

fn sheet(s: &Session, frames: u32, width: u32) -> Vec<u8> {
    let cp = Compiled::new(s.typed().unwrap());
    let cols = 3u32;
    let tile_w = (width - 8 * (cols + 1)) / cols;
    let tiles: Vec<_> = (0..frames)
        .map(|i| {
            let t = cp.scene.duration * i as f64 / (frames - 1) as f64;
            let dl = frame_compiled(&cp, t);
            (format!("t = {t:.2} s"), prayog_raster::render(&dl, cp.scene.viewport.w, cp.scene.viewport.h, &cp.scene.background, tile_w).unwrap())
        })
        .collect();
    prayog_raster::encode_png(&prayog_raster::contact_sheet(&tiles, cols, &cp.scene.background).unwrap()).unwrap()
}

/// One large frame of `s` at time `t` (seconds), `width` px wide, written to `out` as PNG. Reusable for any tool's scene.
pub fn hero(s: &Session, t: f64, width: u32, out: &std::path::Path) {
    let cp = Compiled::new(s.typed().unwrap());
    let dl = frame_compiled(&cp, t);
    let img = prayog_raster::render(&dl, cp.scene.viewport.w, cp.scene.viewport.h, &cp.scene.background, width).unwrap();
    std::fs::write(out, prayog_raster::encode_png(&img).unwrap()).unwrap();
}

#[test]
#[ignore = "writes PNGs; run with SHOWCASE=1"]
fn render_showcase() {
    if std::env::var("SHOWCASE").is_err() {
        return;
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../projects/physics/showcase");
    std::fs::create_dir_all(&dir).unwrap();
    for (name, build) in scenes() {
        for (suffix, style) in [("before", "flat"), ("after", "2.5d")] {
            std::fs::write(dir.join(format!("{name}-{suffix}.png")), sheet(&build(style), 6, 1500)).unwrap();
        }
        // the hero frame: one large picture at the best moment (the end of the scene, everything shown)
        let s = build("2.5d");
        let dur = Compiled::new(s.typed().unwrap()).scene.duration;
        hero(&s, dur * 0.62, 1600, &dir.join(format!("{name}-hero.png")));
        if name == "spring" {
            hero(&s, dur * 0.62, 1600, &dir.join("shm-hero.png"));
        }
    }
}
