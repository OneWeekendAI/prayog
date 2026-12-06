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

fn collision(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 4, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_collision", json!({"m1": 2, "v1": 3, "m2": 1, "v2": 0, "kind": "elastic", "style": style, "start": 0, "bars": false})).unwrap();
    s
}

fn circular(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 10, "y_max": 7, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_circular", json!({"radius": 2.4, "period": 2, "centre": [5, 3.6], "style": style, "start": 0, "hide_axes": true})).unwrap();
    s
}

fn orbit(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_min": -6, "x_max": 6, "y_min": -4, "y_max": 4, "ground": false, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_orbit", json!({"a": 4, "e": 0.5, "orbits": 1, "wedges": 2, "style": style, "start": 0, "hide_axes": true})).unwrap();
    s
}

fn free_body(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_free_body", json!({"mass": 2, "angle": 30, "mu": 0.2, "components": true, "size": 90, "style": style, "start": 0})).unwrap();
    s
}

fn energy_bars(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_energy_bars", json!({"id": "eb", "ke": "12", "pe": "8", "e_max": 25, "extra": [{"label": "Heat", "value": "3"}], "rect": [380, 110, 520, 380], "style": style, "start": 0})).unwrap();
    s
}

fn lever(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_lever", json!({"id": "lev", "left": {"force": 30, "arm": 0.5}, "right": {"force": 10, "arm": 1.5}, "style": style, "start": 0})).unwrap();
    s
}

fn rotation(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_rotation", json!({"mode": "rolling", "shape": "cylinder", "angle": 22, "length": 5, "radius": 0.6, "style": style, "start": 0})).unwrap();
    s
}

fn rotation_torque(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_rotation", json!({"mode": "torque", "force": 20, "arm": 0.8, "angle": 70, "style": style, "start": 0})).unwrap();
    s
}

fn solve(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 14, "y_max": 4.5, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_solve", json!({"preset": "damped_spring", "id": "sol", "m": 1, "k": 6, "c": 0.5, "x0": 1.6, "duration": 8, "graph": false, "style": style, "start": 0})).unwrap();
    s
}

fn coupled(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "ground": false, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_coupled", json!({"id": "cm", "mode": "modes", "start_mode": "anti_phase", "style": style, "start": 0})).unwrap();
    s
}

fn wave(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_min": -4, "y_max": 4, "ground": false, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_wave", json!({"mode": "travelling", "amplitude": 1, "wavelength": 4, "frequency": 0.5, "style": style, "start": 0})).unwrap();
    s
}

fn wave_standing(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_min": -4, "y_max": 4, "ground": false, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_wave", json!({"mode": "standing", "amplitude": 1, "wavelength": 8, "frequency": 0.5, "style": style, "start": 0})).unwrap();
    s
}

fn wavefield(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "ground": false, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_wavefield", json!({"mode": "slits", "n_slits": 2, "slit_width": 0.6, "slit_separation": 2.4, "wavelength": 0.9, "style": style, "start": 0})).unwrap();
    s
}

fn fourier(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "ground": false, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_fourier", json!({"wave": "square", "n": 9, "style": style, "start": 0})).unwrap();
    s
}

fn doppler(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_min": 0, "x_max": 300, "y_min": -60, "y_max": 60, "ground": false, "axes": false, "scale_bar": false, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_doppler", json!({"f0": 2, "c": 100, "vs": 40, "size": 0.45, "duration": 8, "style": style, "start": 0})).unwrap();
    s
}

fn bfield(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "ground": false, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_bfield", json!({"id": "bf", "b_dir": "out", "periods": 2, "style": style, "start": 0})).unwrap();
    s
}

fn induction(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "ground": false, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_induction", json!({"id": "ind", "mode": "loop", "motion": "pull_out", "style": style, "start": 0})).unwrap();
    s
}

fn field(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_min": -5, "x_max": 5, "y_min": -5, "y_max": 5, "ground": false, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_field", json!({"id": "fld", "charges": [{"x": -2, "y": 0, "q": 2}, {"x": 2, "y": 0, "q": -2}], "lines": true, "lines_per_charge": 6, "arrows": false, "probe": [0, 2], "style": style, "start": 0})).unwrap();
    s
}

fn maxwell(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "ground": false, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_maxwell", json!({"id": "mb", "style": style, "start": 0})).unwrap();
    s
}

fn gas(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "ground": false, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_gas", json!({"id": "gas", "process": "isothermal", "v1": 10, "v2": 20, "n": 2, "t": 300, "style": style, "start": 0})).unwrap();
    s
}

fn fluid(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "ground": false, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_fluid", json!({"id": "fl", "mode": "buoyancy", "style": style, "start": 0})).unwrap();
    s
}

fn particles(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "ground": false, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_particles", json!({"id": "part", "state": "liquid", "style": style, "start": 0})).unwrap();
    s
}

fn quantum_box(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "ground": false, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_quantum", json!({"id": "q", "mode": "box", "style": style, "start": 0})).unwrap();
    s
}

fn quantum_barrier(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "ground": false, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_quantum", json!({"id": "q", "mode": "barrier", "style": style, "start": 0})).unwrap();
    s
}

fn quantum_packet(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "ground": false, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_quantum", json!({"id": "q", "mode": "packet", "style": style, "start": 0})).unwrap();
    s
}

fn quantum_hydrogen(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "ground": false, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_quantum", json!({"id": "q", "mode": "hydrogen", "style": style, "start": 0})).unwrap();
    s
}

fn spacetime_frame(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "ground": false, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_spacetime", json!({"id": "st", "mode": "frame", "beta": 0.6, "style": style, "start": 0})).unwrap();
    s
}

fn spacetime_dilation(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "ground": false, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_spacetime", json!({"id": "st", "mode": "dilation", "beta": 0.6, "style": style, "start": 0})).unwrap();
    s
}

fn sky_day_night(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "ground": false, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_sky", json!({"id": "sky", "mode": "day_night", "style": style, "start": 0})).unwrap();
    s
}

fn sky_seasons(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "ground": false, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_sky", json!({"id": "sky", "mode": "seasons", "style": style, "start": 0})).unwrap();
    s
}

fn sky_phases(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "ground": false, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_sky", json!({"id": "sky", "mode": "phases", "style": style, "start": 0})).unwrap();
    s
}

fn rays_refraction(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_min": -8, "x_max": 8, "y_min": -4.5, "y_max": 4.5, "ground": false, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_rays", json!({"id": "rays", "mode": "refraction", "n1": 1, "n2": 1.5, "angle": 40, "style": style, "start": 0})).unwrap();
    s
}

fn rays_mirror(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_min": -8, "x_max": 8, "y_min": -4.5, "y_max": 4.5, "ground": false, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_rays", json!({"id": "rays", "mode": "mirror", "angle": 35, "style": style, "start": 0})).unwrap();
    s
}

fn rays_shadow(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_min": -8, "x_max": 8, "y_min": -4.5, "y_max": 4.5, "ground": false, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_rays", json!({"id": "rays", "mode": "shadow", "style": style, "start": 0})).unwrap();
    s
}

fn lens_convex(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_min": -40, "x_max": 40, "y_min": -22.5, "y_max": 22.5, "ground": false, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_lens", json!({"id": "lens", "kind": "lens", "f": 10, "u": -30, "style": style, "start": 0})).unwrap();
    s
}

fn lens_mirror(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_min": -40, "x_max": 40, "y_min": -22.5, "y_max": 22.5, "ground": false, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_lens", json!({"id": "lens", "kind": "mirror", "f": 10, "u": -30, "style": style, "start": 0})).unwrap();
    s
}

fn scenes() -> Vec<(&'static str, Build)> {
    vec![("projectile", projectile), ("spring", spring), ("circuit", circuit), ("circuit-bulb", circuit_bulb), ("collision", collision), ("circular", circular), ("orbit", orbit), ("free-body", free_body), ("energy-bars", energy_bars), ("lever", lever), ("rotation", rotation), ("rotation-torque", rotation_torque), ("solve", solve), ("coupled", coupled), ("wave", wave), ("wave-standing", wave_standing), ("wavefield", wavefield), ("fourier", fourier), ("doppler", doppler), ("bfield", bfield), ("induction", induction), ("field", field), ("maxwell", maxwell), ("gas", gas), ("fluid", fluid), ("particles", particles), ("quantum-box", quantum_box), ("quantum-barrier", quantum_barrier), ("quantum-packet", quantum_packet), ("quantum-hydrogen", quantum_hydrogen), ("spacetime-frame", spacetime_frame), ("spacetime-dilation", spacetime_dilation), ("sky-day-night", sky_day_night), ("sky-seasons", sky_seasons), ("sky-phases", sky_phases), ("rays-refraction", rays_refraction), ("rays-mirror", rays_mirror), ("rays-shadow", rays_shadow), ("lens-convex", lens_convex), ("lens-mirror", lens_mirror)]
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
    let only = std::env::var("SHOWCASE_ONLY").ok();
    for (name, build) in scenes() {
        if only.as_ref().is_some_and(|o| !o.split(',').any(|x| x == name)) {
            continue;
        }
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
