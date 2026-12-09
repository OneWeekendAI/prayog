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

fn orbit_escape(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "ground": false, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_orbit", json!({"mode": "escape", "r0": 2, "f": 1.0, "ghosts": true, "style": style, "start": 0, "hide_axes": true})).unwrap();
    s
}

fn orbit_twobody(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "ground": false, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_orbit", json!({"mode": "two_body", "a": 4, "e": 0.6, "m1": 3, "m2": 1, "style": style, "start": 0, "hide_axes": true})).unwrap();
    s
}

fn orbit_eccentric(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "ground": false, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_orbit", json!({"a": 6, "e": 0.95, "orbits": 1, "marks": true, "style": style, "start": 0, "hide_axes": true})).unwrap();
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

fn relative(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_relative", json!({"id": "rel", "v_boat": 4, "v_river": 3, "width": 100, "style": style, "start": 0})).unwrap();
    s
}

fn pulley(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_pulley", json!({"id": "pul", "m1": 3, "m2": 1, "style": style, "start": 0})).unwrap();
    s
}

fn pulley_table(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_pulley", json!({"id": "pul", "mode": "table", "m1": 3, "m2": 2, "mu": 0.2, "style": style, "start": 0})).unwrap();
    s
}

fn vcircle(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_vcircle", json!({"id": "vc", "m": 0.5, "R": 1, "v_bottom": 8, "style": style, "start": 0})).unwrap();
    s
}

fn work_spring(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_work", json!({"id": "wk", "mode": "force_path", "m": 2, "k": 6, "distance": 4, "style": style, "start": 0})).unwrap();
    s
}

fn work_power(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_work", json!({"id": "wk", "mode": "power", "m": 2, "F": 6, "t_end": 5, "style": style, "start": 0})).unwrap();
    s
}

fn cm_hero(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_cm", json!({"id": "cm", "masses": [{"m": 1, "x": 0, "y": 0, "vx": 2, "vy": 1.5}, {"m": 2, "x": 6, "y": 0.5, "vx": -1, "vy": 2}, {"m": 3, "x": 3, "y": 4.5, "vx": 1, "vy": -1}], "t_end": 3, "style": style, "start": 0})).unwrap();
    s
}

fn cm_explosion(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_cm", json!({"id": "cm", "masses": [{"m": 4, "x": 0, "y": 0, "vx": 3, "vy": 9}, {"m": 2, "x": 9, "y": 0, "vx": -2, "vy": 7}], "g_on": true, "t_end": 2.4, "explode_at": 1.0, "explode_body": 0, "explode_speed": 7, "explode_angle": 0, "explode_frac": 0.5, "style": style, "start": 0})).unwrap();
    s
}

fn collision2d(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_collision2d", json!({"id": "c2d", "m1": 2, "m2": 1, "v1": [3, 0.4], "b": 0.45, "e": 0.6, "style": style, "start": 0})).unwrap();
    s
}

fn collision2d_elastic(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_collision2d", json!({"id": "c2d", "m1": 1, "m2": 1, "r1": 0.5, "r2": 0.5, "v1": [4, 0], "b": 0.5, "e": 1, "style": style, "start": 0})).unwrap();
    s
}

fn angmom(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_angmom", json!({"id": "am", "mode": "skater", "m": 2, "i0": 1, "r1": 0.8, "r2": 0.2, "w1": 2, "style": style, "start": 0})).unwrap();
    s
}

fn angmom_inertia(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_angmom", json!({"id": "am", "mode": "inertia", "shape": "rod", "m": 3, "length": 2, "d": 0.5, "style": style, "start": 0})).unwrap();
    s
}

fn bernoulli_venturi(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_bernoulli", json!({"id": "bn", "mode": "venturi", "style": style, "start": 0})).unwrap();
    s
}

fn bernoulli_torricelli(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_bernoulli", json!({"id": "bn", "mode": "torricelli", "water_height": 1.0, "hole_height": 0.3, "style": style, "start": 0})).unwrap();
    s
}

fn bernoulli_stokes(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_bernoulli", json!({"id": "bn", "mode": "stokes", "style": style, "start": 0})).unwrap();
    s
}

fn heatengine_cycle(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_heatengine", json!({"id": "he", "mode": "cycle", "kind": "carnot", "style": style, "start": 0})).unwrap();
    s
}

fn heatengine_carnot(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_heatengine", json!({"id": "he", "mode": "carnot", "th": 600, "tc": 300, "style": style, "start": 0})).unwrap();
    s
}

fn heatengine_fridge(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_heatengine", json!({"id": "he", "mode": "refrigerator", "th": 300, "tc": 250, "style": style, "start": 0})).unwrap();
    s
}

fn kinetic_hero(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_kinetic", json!({"id": "kt", "style": style, "start": 0})).unwrap();
    s
}

fn kinetic_compress_hero(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_kinetic", json!({"id": "kt", "gas": "N2", "piston_compress": 3, "style": style, "start": 0})).unwrap();
    s
}

fn entropy_isothermal(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_entropy", json!({"id": "en", "mode": "process", "kind": "isothermal", "style": style, "start": 0})).unwrap();
    s
}

fn entropy_mixing(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_entropy", json!({"id": "en", "mode": "process", "kind": "mixing", "m1": 1, "t1": 350, "m2": 2, "t2": 290, "style": style, "start": 0})).unwrap();
    s
}

fn entropy_cycle(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_entropy", json!({"id": "en", "mode": "cycle", "kind": "carnot", "style": style, "start": 0})).unwrap();
    s
}

fn heat_conduction(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_heat", json!({"id": "ht", "mode": "conduction", "style": style, "start": 0})).unwrap();
    s
}

fn heat_slabs(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_heat", json!({"id": "ht", "mode": "conduction", "area": 10, "slabs": [{"k": 400, "l": 0.4}, {"k": 0.8, "l": 0.3}, {"k": 100, "l": 0.3}], "style": style, "start": 0})).unwrap();
    s
}

fn heat_calorimetry(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_heat", json!({"id": "ht", "mode": "calorimetry", "m1": 0.4, "t1": 250, "m2": 0.25, "t2": 20, "ice_g": 100, "t_ice": -10, "style": style, "start": 0})).unwrap();
    s
}

fn estatics_dipole(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_electrostatics", json!({"id": "es", "config": "dipole", "probe": [0, 1.6], "style": style, "start": 0})).unwrap();
    s
}

fn estatics_like(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_electrostatics", json!({"id": "es", "config": "like", "probe": [1, 1.6], "style": style, "start": 0})).unwrap();
    s
}

fn estatics_three(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_electrostatics", json!({"id": "es", "config": "three", "style": style, "start": 0})).unwrap();
    s
}

fn cap_scene(style: &str, args: serde_json::Value) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    let mut a = args;
    a["id"] = json!("cp");
    a["style"] = json!(style);
    a["start"] = json!(0);
    call(&mut s, "phys_capacitor", a).unwrap();
    s
}
fn cap_series(style: &str) -> Session {
    cap_scene(style, json!({"mode": "series", "c": [2, 3, 6], "v": 12}))
}
fn cap_parallel(style: &str) -> Session {
    cap_scene(style, json!({"mode": "parallel", "c": [2, 3, 6], "v": 12}))
}
fn cap_dielectric(style: &str) -> Session {
    cap_scene(style, json!({"mode": "dielectric", "k": 4, "inserted": 0.5, "fixed": "v"}))
}
fn cap_sharing(style: &str) -> Session {
    cap_scene(style, json!({"mode": "sharing", "c": [4, 2], "v": 12, "v2": 0}))
}

fn rl_scene(style: &str, args: serde_json::Value) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    let mut a = args;
    a["id"] = json!("rl");
    a["style"] = json!(style);
    a["start"] = json!(0);
    call(&mut s, "phys_rl", a).unwrap();
    s
}
fn rl_growth(style: &str) -> Session {
    rl_scene(style, json!({"mode": "growth", "v": 12, "r": 10, "l": 0.5}))
}
fn rl_decay(style: &str) -> Session {
    rl_scene(style, json!({"mode": "decay", "v": 12, "r": 10, "l": 0.5}))
}

fn lc_scene(style: &str, args: serde_json::Value) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    let mut a = args;
    a["id"] = json!("lc");
    a["style"] = json!(style);
    a["start"] = json!(0);
    call(&mut s, "phys_lc", a).unwrap();
    s
}
fn lc_undamped(style: &str) -> Session {
    lc_scene(style, json!({"mode": "lc", "l": 0.1, "c": 1e-4, "v0": 10, "show_i": true}))
}
fn lc_damped(style: &str) -> Session {
    lc_scene(style, json!({"mode": "lcr", "l": 0.1, "c": 1e-4, "v0": 10, "r": 20, "t": 0.008}))
}
fn lc_over(style: &str) -> Session {
    lc_scene(style, json!({"mode": "lcr", "l": 0.1, "c": 1e-4, "v0": 10, "r": 150}))
}

fn pe_scene(style: &str, args: serde_json::Value) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    let mut a = args;
    a["id"] = json!("pe");
    a["style"] = json!(style);
    a["start"] = json!(0);
    call(&mut s, "phys_photoelectric", a).unwrap();
    s
}
fn pe_ke(style: &str) -> Session {
    pe_scene(style, json!({"mode": "ke", "wavelength_nm": 400, "phi_ev": 2.3}))
}
fn pe_below(style: &str) -> Session {
    pe_scene(style, json!({"mode": "ke", "wavelength_nm": 600, "metal": "na"}))
}
fn pe_graph(style: &str) -> Session {
    pe_scene(style, json!({"mode": "graph", "wavelength_nm": 400, "metal": "na", "metal2": "zn"}))
}
fn pe_iv(style: &str) -> Session {
    pe_scene(style, json!({"mode": "iv", "wavelength_nm": 400, "phi_ev": 2.3, "intensity": 2}))
}

fn bh_scene(style: &str, args: serde_json::Value) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    let mut a = args;
    a["id"] = json!("bh");
    a["style"] = json!(style);
    a["start"] = json!(0);
    call(&mut s, "phys_bohr", a).unwrap();
    s
}
fn bohr_orbits(style: &str) -> Session {
    bh_scene(style, json!({"mode": "orbits", "n": 2}))
}
fn bohr_levels(style: &str) -> Session {
    bh_scene(style, json!({"mode": "levels", "from": 3, "to": 2}))
}
fn bohr_absorb(style: &str) -> Session {
    bh_scene(style, json!({"mode": "levels", "from": 1, "to": 3}))
}
fn bohr_balmer(style: &str) -> Session {
    bh_scene(style, json!({"mode": "series", "series": "balmer"}))
}
fn bohr_lyman(style: &str) -> Session {
    bh_scene(style, json!({"mode": "series", "series": "lyman"}))
}
fn nu_scene(style: &str, args: serde_json::Value) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    let mut a = args;
    a["id"] = json!("nu");
    a["style"] = json!(style);
    a["start"] = json!(0);
    call(&mut s, "phys_nuclear", a).unwrap();
    s
}
fn nuc_decay(style: &str) -> Session {
    nu_scene(style, json!({"mode": "decay", "half_life": 10, "n0": 1000}))
}
fn nuc_chain(style: &str) -> Session {
    nu_scene(style, json!({"mode": "chain", "half_life": 10, "half_life2": 4}))
}
fn nuc_grid(style: &str) -> Session {
    nu_scene(style, json!({"mode": "grid", "n0": 200, "half_life": 10, "t": 10}))
}
fn em_scene(style: &str, args: serde_json::Value) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 20, "y_max": 9, "style": style, "start": 0})).unwrap();
    let mut a = args;
    a["id"] = json!("em");
    a["style"] = json!(style);
    a["start"] = json!(0);
    call(&mut s, "phys_emwave", a).unwrap();
    s
}
fn emwave_linear(style: &str) -> Session {
    em_scene(style, json!({"frequency": 1e8, "e0": 100}))
}
fn emwave_circular(style: &str) -> Session {
    em_scene(style, json!({"wavelength": 0.122, "e0": 20, "polarisation": "circular"}))
}
fn emwave_light(style: &str) -> Session {
    em_scene(style, json!({"wavelength": 550e-9, "e0": 1000}))
}
fn bs_scene(style: &str, args: serde_json::Value) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 20, "y_max": 9, "style": style, "start": 0})).unwrap();
    let mut a = args;
    a["id"] = json!("bs");
    a["style"] = json!(style);
    a["start"] = json!(0);
    call(&mut s, "phys_biot", a).unwrap();
    s
}
fn biot_wire(style: &str) -> Session {
    bs_scene(style, json!({"mode": "wire", "current": 10, "r": 0.05}))
}
fn biot_element(style: &str) -> Session {
    bs_scene(style, json!({"mode": "element"}))
}
fn biot_loop(style: &str) -> Session {
    bs_scene(style, json!({"mode": "loop", "current": 5, "radius": 0.05}))
}
fn biot_solenoid(style: &str) -> Session {
    bs_scene(style, json!({"mode": "solenoid"}))
}
fn biot_force(style: &str) -> Session {
    bs_scene(style, json!({"mode": "force"}))
}
fn ac_scene(style: &str, args: serde_json::Value) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    let mut a = args;
    a["id"] = json!("ac");
    a["style"] = json!(style);
    a["start"] = json!(0);
    call(&mut s, "phys_ac", a).unwrap();
    s
}
fn ac_phasor(style: &str) -> Session {
    ac_scene(style, json!({"mode": "phasor"}))
}
fn ac_impedance(style: &str) -> Session {
    ac_scene(style, json!({"mode": "impedance"}))
}
fn ac_resonance(style: &str) -> Session {
    ac_scene(style, json!({"mode": "resonance"}))
}
fn ac_transformer(style: &str) -> Session {
    ac_scene(style, json!({"mode": "transformer"}))
}
fn rel_scene(style: &str, args: serde_json::Value) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    let mut a = args;
    a["id"] = json!("rel");
    a["style"] = json!(style);
    a["start"] = json!(0);
    call(&mut s, "phys_relativity", a).unwrap();
    s
}
fn rel_lightclock(style: &str) -> Session {
    rel_scene(style, json!({"mode": "light_clock", "beta": 0.6}))
}
fn rel_contraction(style: &str) -> Session {
    rel_scene(style, json!({"mode": "contraction", "beta": 0.6}))
}
fn rel_gamma(style: &str) -> Session {
    rel_scene(style, json!({"mode": "gamma", "beta": 0.8}))
}
fn rel_addition(style: &str) -> Session {
    rel_scene(style, json!({"mode": "addition", "u": 0.8, "beta": 0.6}))
}
fn rel_energy(style: &str) -> Session {
    rel_scene(style, json!({"mode": "energy", "beta": 0.8}))
}
fn semi_scene(style: &str, args: serde_json::Value) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    let mut a = args;
    a["id"] = json!("semi");
    a["style"] = json!(style);
    a["start"] = json!(0);
    call(&mut s, "phys_semiconductor", a).unwrap();
    s
}
fn astro_scene(style: &str, args: serde_json::Value) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    let mut a = args;
    a["id"] = json!("astro");
    a["style"] = json!(style);
    a["start"] = json!(0);
    call(&mut s, "phys_astro", a).unwrap();
    s
}
fn astro_kepler(style: &str) -> Session {
    astro_scene(style, json!({"mode": "kepler3", "planet": "mars"}))
}
fn astro_parallax(style: &str) -> Session {
    astro_scene(style, json!({"mode": "parallax", "parallax": 0.25}))
}
fn astro_hr(style: &str) -> Session {
    astro_scene(style, json!({"mode": "hr"}))
}
fn astro_hubble(style: &str) -> Session {
    astro_scene(style, json!({"mode": "hubble", "distance": 300}))
}
fn astro_blackbody(style: &str) -> Session {
    astro_scene(style, json!({"mode": "blackbody"}))
}
fn semi_pn(style: &str) -> Session {
    semi_scene(style, json!({"mode": "pn", "bias": 0.4}))
}
fn semi_pn_reverse(style: &str) -> Session {
    semi_scene(style, json!({"mode": "pn", "bias": -5}))
}
fn semi_diode(style: &str) -> Session {
    semi_scene(style, json!({"mode": "diode_iv", "voltage": 0.7}))
}
fn semi_diode_zener(style: &str) -> Session {
    semi_scene(style, json!({"mode": "diode_iv", "breakdown": 5, "voltage": -5.03}))
}
fn semi_rect_half(style: &str) -> Session {
    semi_scene(style, json!({"mode": "rectifier", "kind": "half"}))
}
fn semi_rect_full(style: &str) -> Session {
    semi_scene(style, json!({"mode": "rectifier", "kind": "full"}))
}
fn semi_gate_xor(style: &str) -> Session {
    semi_scene(style, json!({"mode": "gates", "gate": "xor"}))
}
fn semi_gate_nand(style: &str) -> Session {
    semi_scene(style, json!({"mode": "gates", "gate": "nand"}))
}
fn semi_gates_all(style: &str) -> Session {
    semi_scene(style, json!({"mode": "gates", "gate": "all"}))
}
fn db_scene(style: &str, args: serde_json::Value) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    let mut a = args;
    a["id"] = json!("db");
    a["style"] = json!(style);
    a["start"] = json!(0);
    call(&mut s, "phys_debroglie", a).unwrap();
    s
}
fn debroglie_electron(style: &str) -> Session {
    db_scene(style, json!({"particle": "electron", "voltage_v": 100}))
}
fn debroglie_ball(style: &str) -> Session {
    db_scene(style, json!({"particle": "ball", "mass_kg": 0.15, "v_m_s": 40}))
}
fn debroglie_orbit(style: &str) -> Session {
    db_scene(style, json!({"mode": "orbit", "n": 3}))
}
fn un_scene(style: &str, args: serde_json::Value) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    let mut a = args;
    a["id"] = json!("un");
    a["style"] = json!(style);
    a["start"] = json!(0);
    call(&mut s, "phys_uncertainty", a).unwrap();
    s
}
fn uncertainty_electron(style: &str) -> Session {
    un_scene(style, json!({"particle": "electron", "dx": 1}))
}
fn uncertainty_tradeoff(style: &str) -> Session {
    un_scene(style, json!({"particle": "electron", "dx": 1, "dx2": 2}))
}
fn uncertainty_chirped(style: &str) -> Session {
    un_scene(style, json!({"particle": "electron", "dx": 1, "factor": 1.6}))
}

fn gauss_point(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_gauss", json!({"id": "gs", "mode": "point", "q": 2, "r": 1.5, "style": style, "start": 0})).unwrap();
    s
}

fn gauss_line(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_gauss", json!({"id": "gs", "mode": "line", "lambda": 1, "r": 1.2, "length": 2, "style": style, "start": 0})).unwrap();
    s
}

fn gauss_sheet(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_gauss", json!({"id": "gs", "mode": "sheet", "sigma": 1, "area": 0.5, "thickness": 1.6, "style": style, "start": 0})).unwrap();
    s
}

fn gauss_outside(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_gauss", json!({"id": "gs", "mode": "point", "q": 2, "r": 1.2, "offset": 2.6, "style": style, "start": 0})).unwrap();
    s
}

fn beats(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_beats", json!({"id": "bt", "f1": 10, "f2": 12, "amp": 1, "style": style, "start": 0})).unwrap();
    s
}

fn beats_close(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_beats", json!({"id": "bt", "f1": 10, "f2": 11, "amp": 1, "style": style, "start": 0})).unwrap();
    s
}

fn sound_pipe(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_sound", json!({"id": "snd", "mode": "pipe", "kind": "open", "l": 0.5, "show": [1, 2, 3], "style": style, "start": 0})).unwrap();
    s
}

fn sound_closed(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_sound", json!({"id": "snd", "mode": "pipe", "kind": "closed", "l": 0.5, "show": [1, 3, 5], "style": style, "start": 0})).unwrap();
    s
}

fn prism(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_prism", json!({"id": "pr", "mode": "min_deviation", "apex_deg": 60, "n": 1.5, "style": style, "start": 0})).unwrap();
    s
}

fn prism_single(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_prism", json!({"id": "pr", "mode": "single", "apex_deg": 60, "n": 1.5, "incidence_deg": 40, "style": style, "start": 0})).unwrap();
    s
}

fn prism_dispersion(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_prism", json!({"id": "pr", "mode": "dispersion", "apex_deg": 60, "glass": "flint", "incidence_deg": 55, "style": style, "start": 0})).unwrap();
    s
}

fn sound_db(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_sound", json!({"id": "snd", "mode": "intensity", "intensity_w_m2": 1e-6, "r": 1, "r2": 4, "style": style, "start": 0})).unwrap();
    s
}

fn waveoptics_ydse(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_waveoptics", json!({"id": "wo", "mode": "ydse", "wavelength_nm": 550, "slit_separation_mm": 0.5, "screen_distance_m": 2, "style": style, "start": 0})).unwrap();
    s
}

fn waveoptics_slit(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_waveoptics", json!({"id": "wo", "mode": "single_slit", "wavelength_nm": 633, "slit_width_mm": 0.1, "screen_distance_m": 2, "style": style, "start": 0})).unwrap();
    s
}

fn vcircle_slack(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_vcircle", json!({"id": "vc", "m": 0.5, "R": 1, "v_bottom": 6.5, "style": style, "start": 0})).unwrap();
    s
}

fn relative_rain(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_relative", json!({"id": "rel", "mode": "rain", "v_rain": 4, "v_walker": 3, "style": style, "start": 0})).unwrap();
    s
}

fn rotation(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_rotation", json!({"mode": "rolling", "shape": "cylinder", "angle": 22, "length": 5, "radius": 0.6, "style": style, "start": 0})).unwrap();
    s
}

fn rolling(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_rotation", json!({"mode": "rolling", "shapes": ["sphere", "disc", "hoop"], "angle": 40, "length": 3, "radius": 0.45, "size": 1.3, "friction": true, "style": style, "start": 0})).unwrap();
    s
}

fn rolling_slip(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_rotation", json!({"mode": "rolling", "shape": "cylinder", "angle": 30, "length": 5, "radius": 0.5, "mu": 0.1, "style": style, "start": 0})).unwrap();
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
    // a proton's radius is 0.104 m, so the world is 0.64 m by 0.36 m and the scale is 1: the axes, the circle and the readout are all in metres
    call(&mut s, "phys_world", json!({"x_max": 0.64, "y_max": 0.36, "ground": false, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_bfield", json!({"id": "bf", "b_dir": "out", "periods": 2, "scale": 1, "style": style, "start": 0})).unwrap();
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

fn lens_diverging(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_min": -40, "x_max": 40, "y_min": -22.5, "y_max": 22.5, "ground": false, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_lens", json!({"id": "lens", "kind": "lens", "f": -10, "u": -30, "object_height": 2.5, "style": style, "start": 0})).unwrap();
    s
}

// ---------------------------------------------------------------- maths (M1): plots. `style` is "flat" or "2.5d" (the default look: no style given)

/// `args` with the plot look switched off for `flat` (the colour etc. is kept).
fn pl(style: &str, mut args: serde_json::Value) -> serde_json::Value {
    if style == "flat" {
        let mut st = match args.get("style") {
            Some(serde_json::Value::Object(m)) => m.clone(),
            _ => Default::default(),
        };
        st.insert("preset".into(), json!("flat"));
        args["style"] = serde_json::Value::Object(st);
    }
    args["reveal"] = json!(true);
    args
}

fn m_axes(s: &mut Session, x: [f64; 3], y: [f64; 3]) {
    call(s, "layout_axes", json!({"id": "ax", "x_range": x, "y_range": y, "rect": [190, 80, 900, 540], "reveal": true})).unwrap();
}

fn graph_trig(style: &str) -> Session {
    let mut s = all_on();
    m_axes(&mut s, [-6.0, 6.0, 2.0], [-2.0, 2.0, 1.0]);
    call(&mut s, "graph_function", pl(style, json!({"on": "ax", "expr": "sin(x)", "id": "f", "style": {"color": "primary", "width": 5}}))).unwrap();
    call(&mut s, "graph_function", pl(style, json!({"on": "ax", "expr": "cos(x)/2", "id": "g", "style": {"color": "warn", "width": 5}}))).unwrap();
    call(&mut s, "graph_derivative", pl(style, json!({"of": "f", "id": "df", "style": {"color": "accent", "dash": "dashed"}}))).unwrap();
    call(&mut s, "graph_point_on", pl(style, json!({"graph": "f", "x": 1.0, "id": "p"}))).unwrap();
    call(&mut s, "graph_tangent", pl(style, json!({"graph": "f", "x": 1.0, "id": "t", "length": 260, "style": {"color": "good"}}))).unwrap();
    s
}

fn graph_calculus(style: &str) -> Session {
    let mut s = all_on();
    m_axes(&mut s, [-1.0, 5.0, 1.0], [-1.0, 4.0, 1.0]);
    call(&mut s, "graph_function", pl(style, json!({"on": "ax", "expr": "x^2/4 + 0.5", "id": "f", "style": {"color": "primary", "width": 5}}))).unwrap();
    call(&mut s, "graph_riemann", pl(style, json!({"graph": "f", "from": 0, "to": 4, "n": 8, "id": "rs"}))).unwrap();
    call(&mut s, "graph_secant", pl(style, json!({"graph": "f", "x1": 1, "x2": 3, "id": "sec", "style": {"color": "warn", "width": 4}}))).unwrap();
    call(&mut s, "graph_vline", pl(style, json!({"on": "ax", "x": 4, "id": "vl"}))).unwrap();
    call(&mut s, "graph_slope_triangle", pl(style, json!({"graph": "f", "x": 1, "dx": 1, "id": "tri"}))).unwrap();
    s
}

fn graph_area_polar(style: &str) -> Session {
    let mut s = all_on();
    m_axes(&mut s, [-3.0, 3.0, 1.0], [-2.0, 2.0, 1.0]);
    call(&mut s, "graph_function", pl(style, json!({"on": "ax", "expr": "x/2", "id": "l", "style": {"color": "warn", "width": 4}}))).unwrap();
    call(&mut s, "graph_function", pl(style, json!({"on": "ax", "expr": "sin(x)", "id": "f", "style": {"color": "primary", "width": 5}}))).unwrap();
    call(&mut s, "graph_area", pl(style, json!({"graph": "f", "other": "l", "from": 0, "to": 1.9, "id": "ar", "style": {"color": "accent"}}))).unwrap();
    call(&mut s, "graph_polar", pl(style, json!({"on": "ax", "r": "1 + cos(theta)", "id": "pc", "style": {"color": "good", "width": 4}}))).unwrap();
    call(&mut s, "graph_intersections", pl(style, json!({"a": "f", "b": "l", "id": "ix"}))).unwrap();
    s
}

fn slope_field(style: &str) -> Session {
    let mut s = all_on();
    m_axes(&mut s, [-4.0, 4.0, 1.0], [-3.0, 3.0, 1.0]);
    call(&mut s, "graph_slope_field", pl(style, json!({"axes": "ax", "dy": "x - y", "id": "sf", "solution": {"x0": -3, "y0": 2}, "style": {"color": "primary"}}))).unwrap();
    s
}

fn contour(style: &str) -> Session {
    let mut s = all_on();
    m_axes(&mut s, [-3.0, 3.0, 1.0], [-3.0, 3.0, 1.0]);
    call(&mut s, "graph_contour", pl(style, json!({"axes": "ax", "f": "x^2 + y^2/2", "levels": [1, 2, 4, 6, 8], "labels": true, "gradient_arrows": {"at": [[1, 1], [-2, 0.5]]}, "id": "ct", "style": {"color": "accent"}}))).unwrap();
    s
}

fn implicit(style: &str) -> Session {
    let mut s = all_on();
    m_axes(&mut s, [-4.0, 4.0, 1.0], [-3.0, 3.0, 1.0]);
    call(&mut s, "graph_implicit", pl(style, json!({"axes": "ax", "eq": "x^2/4 + y^2 = 1", "id": "e1", "style": {"color": "primary", "width": 5}}))).unwrap();
    call(&mut s, "graph_implicit", pl(style, json!({"axes": "ax", "eq": "x^2 + y^2 = 4", "id": "e2", "style": {"color": "warn", "width": 5}}))).unwrap();
    s
}

fn vector_field(style: &str) -> Session {
    let mut s = all_on();
    m_axes(&mut s, [-3.0, 3.0, 1.0], [-3.0, 3.0, 1.0]);
    call(&mut s, "vector_field", pl(style, json!({"axes": "ax", "p": "-y", "q": "x + 0.3*y", "id": "vf", "density": 11, "color_by_magnitude": true, "seeds": [[1, 0], [0, -2]], "probe": [[1.5, 1.5]], "hints": ["div", "curl"]}))).unwrap();
    s
}

fn phase_portrait(style: &str) -> Session {
    let mut s = all_on();
    m_axes(&mut s, [-3.0, 3.0, 1.0], [-3.0, 3.0, 1.0]);
    call(&mut s, "phase_portrait", pl(style, json!({"axes": "ax", "f": "y", "g": "x - x^3 - 0.4*y", "id": "pp", "seeds": [[0.4, 0.2], [-0.5, 1.5], [2, 0], [-2, -1.5]], "backward": true, "arrows": 12}))).unwrap();
    s
}

fn maths_scenes() -> Vec<(&'static str, Build)> {
    vec![("graph_trig", graph_trig), ("graph_calculus", graph_calculus), ("graph_area_polar", graph_area_polar), ("graph_slope_field", slope_field), ("graph_contour", contour), ("graph_implicit", implicit), ("vector_field", vector_field), ("phase_portrait", phase_portrait)]
}

// ---------------------------------------------------------------- maths (M2): charts, stats, conic, inequality, argand, venn

fn chart_bar(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "chart", pl(style, json!({"kind": "bar", "labels": ["Mon", "Tue", "Wed", "Thu", "Fri"], "values": [3, 5, 2, 6, 4], "title": "Sales per day", "x_label": "day", "y_label": "units", "id": "ch"}))).unwrap();
    s
}

fn chart_hist(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "chart", pl(style, json!({"kind": "histogram", "values": [1, 2, 2, 3, 3, 3, 4, 4, 5, 5, 5, 5, 6, 7, 8, 9], "bins": 5, "title": "Marks", "id": "ch"}))).unwrap();
    s
}

fn chart_pie(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "chart", pl(style, json!({"kind": "pie", "labels": ["A", "B", "C", "D"], "values": [40, 30, 20, 10], "title": "Share", "id": "ch"}))).unwrap();
    s
}

fn chart_box(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "chart", pl(style, json!({"kind": "box", "series": [{"name": "A", "values": [1, 2, 3, 4, 5, 6, 7, 30]}, {"name": "B", "values": [3, 4, 4, 5, 6, 6, 8]}], "title": "Spread", "id": "ch"}))).unwrap();
    s
}

fn chart_scatter(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "chart", pl(style, json!({"kind": "scatter", "points": [[1, 2], [2, 3], [3, 5], [4, 4], [5, 7]], "title": "Points", "x_label": "x", "y_label": "y", "id": "ch"}))).unwrap();
    s
}

fn scatter_fit(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "scatter_fit", pl(style, json!({"points": [[1, 2], [2, 3], [3, 5], [4, 4], [5, 6], [6, 8]], "residuals": true, "id": "fit", "title": "Study time vs score"}))).unwrap();
    s
}

fn dist_normal(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "distribution", pl(style, json!({"kind": "normal", "mu": 0, "sigma": 1, "a": -1, "b": 1, "id": "dist"}))).unwrap();
    s
}

fn dist_binomial(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "distribution", pl(style, json!({"kind": "binomial", "n": 10, "p": 0.4, "a": 3, "b": 5, "id": "dist"}))).unwrap();
    s
}

fn conic_ellipse(style: &str) -> Session {
    let mut s = all_on();
    m_axes(&mut s, [-7.0, 7.0, 1.0], [-4.0, 4.0, 1.0]);
    call(&mut s, "conic", pl(style, json!({"axes": "ax", "kind": "ellipse", "a": 5, "b": 3, "t": 1, "id": "cn"}))).unwrap();
    s
}

fn conic_hyperbola(style: &str) -> Session {
    let mut s = all_on();
    m_axes(&mut s, [-8.0, 8.0, 2.0], [-5.0, 5.0, 1.0]);
    call(&mut s, "conic", pl(style, json!({"axes": "ax", "kind": "hyperbola", "a": 3, "b": 2, "t": 1, "id": "cn"}))).unwrap();
    s
}

fn conic_ecc(style: &str) -> Session {
    let mut s = all_on();
    m_axes(&mut s, [-6.0, 6.0, 1.0], [-4.0, 4.0, 1.0]);
    call(&mut s, "conic", pl(style, json!({"mode": "eccentricity", "axes": "ax", "e0": 0.5, "e1": 0.5, "id": "cn"}))).unwrap();
    s
}

fn inequality_plane(style: &str) -> Session {
    let mut s = all_on();
    m_axes(&mut s, [-1.0, 8.0, 1.0], [-1.0, 8.0, 1.0]);
    call(&mut s, "inequality_region", pl(style, json!({"mode": "plane", "axes": "ax", "constraints": ["x+y<=7", "x>=1", "y>=1", "y<=2*x+1"], "objective": "3*x+2*y", "goal": "max", "id": "iq"}))).unwrap();
    s
}

fn inequality_line(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "inequality_region", pl(style, json!({"mode": "line", "constraints": ["x>3", "-2<=x", "x<7"], "id": "iq"}))).unwrap();
    s
}

fn argand_roots(style: &str) -> Session {
    let mut s = all_on();
    m_axes(&mut s, [-3.0, 3.0, 1.0], [-2.0, 2.0, 1.0]);
    call(&mut s, "argand", pl(style, json!({"mode": "roots", "axes": "ax", "n": 6, "id": "ag"}))).unwrap();
    s
}

fn argand_mul(style: &str) -> Session {
    let mut s = all_on();
    m_axes(&mut s, [-4.0, 4.0, 1.0], [-1.0, 5.0, 1.0]);
    call(&mut s, "argand", pl(style, json!({"mode": "multiply", "axes": "ax", "a": "2+i", "b": "1+i", "id": "ag"}))).unwrap();
    s
}

fn venn3(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "venn", pl(style, json!({"sets": {"A": [1, 2, 3, 4, 5], "B": [4, 5, 6, 7], "C": [5, 7, 8, 9]}, "shade": "(A|B)-C", "title": "Sets", "id": "vn"}))).unwrap();
    s
}

fn venn2(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "venn", pl(style, json!({"sets": {"A": [1, 2, 3, 4], "B": [3, 4, 5]}, "universe": [1, 2, 3, 4, 5, 6, 7], "shade": "A&B", "id": "vn"}))).unwrap();
    s
}

fn maths_scenes2() -> Vec<(&'static str, Build)> {
    vec![("chart_bar", chart_bar), ("chart_hist", chart_hist), ("chart_pie", chart_pie), ("chart_box", chart_box), ("chart_scatter", chart_scatter), ("scatter_fit_25", scatter_fit), ("dist_normal", dist_normal), ("dist_binomial", dist_binomial), ("conic_ellipse", conic_ellipse), ("conic_hyperbola", conic_hyperbola), ("conic_ecc", conic_ecc), ("inequality_plane", inequality_plane), ("inequality_line", inequality_line), ("argand_roots", argand_roots), ("argand_mul", argand_mul), ("venn3", venn3), ("venn2", venn2)]
}

// ---------------------------------------------------------------- maths (M3): counting, traces, mappings, tiles, sequences, grid maps

fn sieve(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "number_theory", pl(style, json!({"mode": "sieve", "n": 60, "cols": 10, "id": "nt"}))).unwrap();
    s
}

fn comb_tree(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "combinatorics", pl(style, json!({"mode": "tree", "levels": [3, 2, 2], "id": "cb"}))).unwrap();
    s
}

fn algo_sort(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "algo_trace", pl(style, json!({"algorithm": "bubble_sort", "array": [5, 2, 8, 1, 9, 3], "id": "al"}))).unwrap();
    s
}

fn algo_search(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "algo_trace", pl(style, json!({"algorithm": "binary_search", "array": [1, 3, 5, 7, 9, 11, 13], "target": 9, "id": "al"}))).unwrap();
    s
}

fn seq_cobweb(style: &str) -> Session {
    let mut s = all_on();
    m_axes(&mut s, [0.0, 1.5, 0.5], [0.0, 1.5, 0.5]);
    call(&mut s, "sequence", pl(style, json!({"mode": "cobweb", "axes": "ax", "f": "cos(x)", "x0": 0.3, "steps": 8, "id": "sq"}))).unwrap();
    s
}

fn seq_partial(style: &str) -> Session {
    let mut s = all_on();
    m_axes(&mut s, [0.0, 10.0, 1.0], [0.0, 2.0, 0.5]);
    call(&mut s, "sequence", pl(style, json!({"mode": "partial_sums", "axes": "ax", "formula": "1/2^n", "terms": 8, "limit": 1.0, "id": "sq"}))).unwrap();
    s
}

fn fn_map(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "function_map", pl(style, json!({"mode": "composition", "f": "2*x+1", "g": "x^2", "values": [1, 2, 3], "id": "fm"}))).unwrap();
    s
}

fn tiles(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "algebra_tiles", pl(style, json!({"mode": "factor", "b": 5, "c": 6, "id": "at"}))).unwrap();
    s
}

fn grid_map(style: &str) -> Session {
    let mut s = all_on();
    m_axes(&mut s, [-4.0, 4.0, 1.0], [-3.0, 3.0, 1.0]);
    call(&mut s, "grid_transform", pl(style, json!({"axes": "ax", "matrix": [[1, 1], [0, 1]], "id": "gt"}))).unwrap();
    s
}

fn maths_scenes3() -> Vec<(&'static str, Build)> {
    vec![("sieve", sieve), ("comb_tree", comb_tree), ("algo_sort", algo_sort), ("algo_search", algo_search), ("seq_cobweb", seq_cobweb), ("seq_partial", seq_partial), ("fn_map", fn_map), ("tiles_25", tiles), ("grid_map", grid_map)]
}

// ---------------------------------------------------------------- maths (M4): geometry constructions

fn geo_axes(s: &mut Session) {
    m_axes(s, [-1.0, 9.0, 1.0], [-1.0, 7.0, 1.0]);
}

fn geo_circles(style: &str) -> Session {
    let mut s = all_on();
    geo_axes(&mut s);
    let t = json!({"a": [1, 1], "b": [8, 1], "c": [3, 6], "space": "ax"});
    call(&mut s, "shape_polygon", pl(style, json!({"points": [[1, 1], [8, 1], [3, 6]], "space": "ax", "id": "tri", "style": {"color": "primary", "width": 4}}))).unwrap();
    let mut a = t.clone();
    a["id"] = json!("cc");
    call(&mut s, "geo_circumcircle", pl(style, a)).unwrap();
    let mut b = t;
    b["id"] = json!("ic");
    call(&mut s, "geo_incircle", pl(style, b)).unwrap();
    s
}

fn geo_pythagoras(style: &str) -> Session {
    let mut s = all_on();
    m_axes(&mut s, [-5.0, 9.0, 1.0], [-1.0, 11.0, 1.0]);
    call(&mut s, "geo_squares_on_sides", pl(style, json!({"a": [0, 3], "b": [4, 3], "c": [0, 6], "space": "ax", "id": "sq"}))).unwrap();
    s
}

fn geo_construct(style: &str) -> Session {
    let mut s = all_on();
    geo_axes(&mut s);
    call(&mut s, "shape_segment", pl(style, json!({"from": [1, 1], "to": [8, 3], "space": "ax", "id": "ab", "style": {"color": "primary", "width": 4}}))).unwrap();
    call(&mut s, "geo_perp_bisector", pl(style, json!({"a": [1, 1], "b": [8, 3], "length": 5, "space": "ax", "id": "pb"}))).unwrap();
    call(&mut s, "geo_foot", pl(style, json!({"point": [3, 6], "to": [[1, 1], [8, 3]], "space": "ax", "id": "ft"}))).unwrap();
    call(&mut s, "geo_parallel", pl(style, json!({"through": [5, 6], "to": [[1, 1], [8, 3]], "length": 5, "space": "ax", "id": "pl"}))).unwrap();
    call(&mut s, "geo_angle_bisector", pl(style, json!({"vertex": [1, 1], "a": [8, 3], "b": [3, 6], "space": "ax", "id": "ab2"}))).unwrap();
    s
}

fn geo_moves(style: &str) -> Session {
    let mut s = all_on();
    m_axes(&mut s, [-6.0, 6.0, 1.0], [-1.0, 7.0, 1.0]);
    call(&mut s, "shape_polygon", pl(style, json!({"points": [[1, 1], [4, 1], [2, 4]], "space": "ax", "id": "tri", "style": {"color": "primary", "width": 4}}))).unwrap();
    call(&mut s, "geo_reflect", pl(style, json!({"points": [[1, 1], [4, 1], [2, 4]], "line": [[0, 0], [0, 1]], "polygon": true, "space": "ax", "id": "rf"}))).unwrap();
    call(&mut s, "geo_rotate", pl(style, json!({"points": [[1, 1], [4, 1], [2, 4]], "about": [0, 0], "angle": 90, "polygon": true, "space": "ax", "id": "rt"}))).unwrap();
    s
}

fn maths_scenes4() -> Vec<(&'static str, Build)> {
    vec![("geo_circles", geo_circles), ("geo_pythagoras", geo_pythagoras), ("geo_construct", geo_construct), ("geo_moves", geo_moves)]
}

fn diag_tree(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "diagram_tree", pl(style, json!({"root_label": "Start", "branches": [{"label": "Rain", "prob": "0.3", "children": [{"label": "Late", "prob": "0.6"}, {"label": "On time", "prob": "0.4"}]}, {"label": "Dry", "prob": "0.7", "children": [{"label": "Late", "prob": "0.1"}, {"label": "On time", "prob": "0.9"}]}], "at": [160, 140], "width": 760, "height": 440, "id": "tr"}))).unwrap();
    s
}

fn diag_jump(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "layout_number_line", json!({"id": "nl", "range": [30, 90, 10], "at": [640, 420], "length": 1000, "reveal": true})).unwrap();
    call(&mut s, "number_line_jump", pl(style, json!({"line": "nl", "from": 38, "to": 58, "label": "+20", "id": "j1"}))).unwrap();
    call(&mut s, "number_line_jump", pl(style, json!({"line": "nl", "from": 58, "to": 73, "label": "+15", "id": "j2"}))).unwrap();
    s
}

fn diag_columns(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "layout_columns_addition", pl(style, json!({"a": 478, "b": 256, "op": "+", "at": [640, 360], "id": "col"}))).unwrap();
    s
}

fn prim_grid(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "grid_of_squares", pl(style, json!({"rows": 3, "cols": 5, "at": [640, 360], "highlight": {"row": 0, "col": 0, "rows": 3, "cols": 2}, "row_labels": ["3"], "col_labels": ["5"], "id": "gr"}))).unwrap();
    s
}

fn prim_scale(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "balance_scale", pl(style, json!({"left": ["x", 2], "right": [7], "id": "sc"}))).unwrap();
    s
}

fn prim_box(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "function_box", pl(style, json!({"expression": "2*x+1", "inputs": ["3", "5"], "id": "fb"}))).unwrap();
    s
}

fn math_roots_marks(style: &str) -> Session {
    let mut s = all_on();
    m_axes(&mut s, [-4.0, 4.0, 1.0], [-3.0, 6.0, 1.0]);
    call(&mut s, "graph_function", pl(style, json!({"on": "ax", "expr": "x^3-3*x", "id": "f", "style": {"color": "primary", "width": 5}}))).unwrap();
    call(&mut s, "math_roots", pl(style, json!({"of": "f", "mark": true, "x_range": [-3, 3]}))).unwrap();
    call(&mut s, "math_extrema", pl(style, json!({"of": "f", "mark": true, "x_range": [-3, 3]}))).unwrap();
    s
}

/// Like `pl` for recipes, which have no `reveal` (they script their own timeline).
fn plr(style: &str, args: serde_json::Value) -> serde_json::Value {
    let mut a = pl(style, args);
    a.as_object_mut().unwrap().remove("reveal");
    a
}

fn rc_derivative(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "recipe_derivative_slope", plr(style, json!({"f": "sin(x)", "x_range": [-6.3, 6.3]}))).unwrap();
    s
}
fn rc_pythagoras(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "recipe_pythagoras", plr(style, json!({"a": 3, "b": 4}))).unwrap();
    s
}
fn rc_unit_circle(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "recipe_unit_circle", plr(style, json!({"pause_at": 45}))).unwrap();
    s
}
fn rc_riemann(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "recipe_riemann_convergence", plr(style, json!({"f": "0.5*x^2+1", "interval": [0, 3]}))).unwrap();
    s
}
fn rc_transform(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "recipe_function_transform", plr(style, json!({"f": "x^2", "x_range": [-4, 4], "c": 2, "d": 1}))).unwrap();
    s
}
fn rc_vector(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "recipe_vector_addition", plr(style, json!({"u": [3, 1], "v": [1, 3]}))).unwrap();
    s
}
fn rc_numline(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "recipe_number_line_arithmetic", plr(style, json!({"a": 3, "b": 4, "op": "+"}))).unwrap();
    s
}
fn rc_fraction(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "recipe_fraction_compare", plr(style, json!({"fractions": [[3, 4], [2, 3]], "kind": "bars"}))).unwrap();
    s
}
fn rc_angle(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "recipe_angle_sum_triangle", plr(style, json!({"alpha": 50, "beta": 60}))).unwrap();
    s
}
fn rc_limit(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "recipe_limit_approach", plr(style, json!({"f": "(x^2-1)/(x-1)", "a": 1}))).unwrap();
    s
}
fn rc_circle(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "recipe_area_of_circle", plr(style, json!({"slices": 16}))).unwrap();
    s
}

fn maths_scenes5() -> Vec<(&'static str, Build)> {
    vec![("diag_tree", diag_tree), ("diag_jump", diag_jump), ("diag_columns", diag_columns), ("prim_grid", prim_grid), ("prim_scale", prim_scale), ("prim_box", prim_box), ("math_marks", math_roots_marks), ("rc_derivative", rc_derivative), ("rc_pythagoras", rc_pythagoras), ("rc_unit_circle", rc_unit_circle), ("rc_riemann", rc_riemann), ("rc_transform", rc_transform), ("rc_vector", rc_vector), ("rc_numline", rc_numline), ("rc_fraction", rc_fraction), ("rc_angle", rc_angle), ("rc_limit", rc_limit), ("rc_circle", rc_circle)]
}

fn scenes() -> Vec<(&'static str, Build)> {
    vec![("projectile", projectile), ("waveoptics-ydse", waveoptics_ydse), ("waveoptics-slit", waveoptics_slit), ("spring", spring), ("circuit", circuit), ("circuit-bulb", circuit_bulb), ("collision", collision), ("circular", circular), ("orbit", orbit), ("orbit-escape", orbit_escape), ("orbit-twobody", orbit_twobody), ("orbit-eccentric", orbit_eccentric), ("free-body", free_body), ("energy-bars", energy_bars), ("lever", lever), ("relative", relative), ("relative-rain", relative_rain), ("pulley", pulley), ("pulley-table", pulley_table), ("vcircle", vcircle), ("vcircle-slack", vcircle_slack), ("work", work_spring), ("work-power", work_power), ("cm", cm_hero), ("cm-explosion", cm_explosion), ("collision2d", collision2d), ("collision2d-elastic", collision2d_elastic), ("angmom", angmom), ("angmom-inertia", angmom_inertia), ("bernoulli-venturi", bernoulli_venturi), ("bernoulli-torricelli", bernoulli_torricelli), ("bernoulli-stokes", bernoulli_stokes), ("heatengine-cycle", heatengine_cycle), ("heatengine-carnot", heatengine_carnot), ("heatengine-fridge", heatengine_fridge), ("kinetic", kinetic_hero), ("kinetic-compress", kinetic_compress_hero), ("entropy-isothermal", entropy_isothermal), ("entropy-mixing", entropy_mixing), ("entropy-cycle", entropy_cycle), ("heat-conduction", heat_conduction), ("heat-slabs", heat_slabs), ("heat-calorimetry", heat_calorimetry), ("estatics-dipole", estatics_dipole), ("estatics-like", estatics_like), ("estatics-three", estatics_three), ("cap-series", cap_series), ("cap-parallel", cap_parallel), ("cap-dielectric", cap_dielectric), ("cap-sharing", cap_sharing), ("rl-growth", rl_growth), ("rl-decay", rl_decay), ("lc-undamped", lc_undamped), ("lc-damped", lc_damped), ("lc-over", lc_over), ("gauss-point", gauss_point), ("gauss-line", gauss_line), ("gauss-sheet", gauss_sheet), ("gauss-outside", gauss_outside), ("beats", beats), ("beats-close", beats_close), ("sound-pipe", sound_pipe), ("sound-closed", sound_closed), ("sound-db", sound_db), ("prism", prism), ("prism-single", prism_single), ("prism-dispersion", prism_dispersion), ("polarisation", polarisation), ("polarisation-three", polarisation_three), ("polarisation-brewster", polarisation_brewster), ("rotation", rotation), ("rotation-torque", rotation_torque), ("rolling", rolling), ("rolling-slip", rolling_slip), ("solve", solve), ("coupled", coupled), ("wave", wave), ("wave-standing", wave_standing), ("wavefield", wavefield), ("fourier", fourier), ("doppler", doppler), ("bfield", bfield), ("induction", induction), ("field", field), ("maxwell", maxwell), ("gas", gas), ("fluid", fluid), ("particles", particles), ("quantum-box", quantum_box), ("quantum-barrier", quantum_barrier), ("quantum-packet", quantum_packet), ("quantum-hydrogen", quantum_hydrogen), ("spacetime-frame", spacetime_frame), ("spacetime-dilation", spacetime_dilation), ("sky-day-night", sky_day_night), ("sky-seasons", sky_seasons), ("sky-phases", sky_phases), ("rays-refraction", rays_refraction), ("rays-mirror", rays_mirror), ("rays-shadow", rays_shadow), ("lens-convex", lens_convex), ("lens-mirror", lens_mirror), ("lens-diverging", lens_diverging), ("pe-ke", pe_ke), ("pe-below", pe_below), ("pe-graph", pe_graph), ("pe-iv", pe_iv), ("bohr-orbits", bohr_orbits), ("bohr-levels", bohr_levels), ("bohr-absorb", bohr_absorb), ("bohr-balmer", bohr_balmer), ("bohr-lyman", bohr_lyman), ("nuc-decay", nuc_decay), ("nuc-chain", nuc_chain), ("nuc-grid", nuc_grid), ("emwave-linear", emwave_linear), ("emwave-circular", emwave_circular), ("emwave-light", emwave_light), ("biot-wire", biot_wire), ("biot-element", biot_element), ("biot-loop", biot_loop), ("biot-solenoid", biot_solenoid), ("biot-force", biot_force), ("ac-phasor", ac_phasor), ("ac-impedance", ac_impedance), ("ac-resonance", ac_resonance), ("ac-transformer", ac_transformer), ("rel-lightclock", rel_lightclock), ("rel-contraction", rel_contraction), ("rel-gamma", rel_gamma), ("rel-addition", rel_addition), ("rel-energy", rel_energy), ("semi-pn", semi_pn), ("semi-pn-reverse", semi_pn_reverse), ("semi-diode", semi_diode), ("semi-diode-zener", semi_diode_zener), ("semi-rect-half", semi_rect_half), ("semi-rect-full", semi_rect_full), ("semi-gate-xor", semi_gate_xor), ("semi-gate-nand", semi_gate_nand), ("semi-gates-all", semi_gates_all), ("debroglie-electron", debroglie_electron), ("debroglie-ball", debroglie_ball), ("debroglie-orbit", debroglie_orbit), ("uncertainty-electron", uncertainty_electron), ("uncertainty-tradeoff", uncertainty_tradeoff), ("uncertainty-chirped", uncertainty_chirped), ("astro-kepler", astro_kepler), ("astro-parallax", astro_parallax), ("astro-hr", astro_hr), ("astro-hubble", astro_hubble), ("astro-blackbody", astro_blackbody)]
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

fn polarisation(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_polarisation", json!({"id": "pl", "mode": "malus", "theta_deg": 30, "style": style, "start": 0})).unwrap();
    s
}

fn polarisation_three(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_polarisation", json!({"id": "pl", "mode": "third", "angles": [0, 45, 90], "style": style, "start": 0})).unwrap();
    s
}

fn polarisation_brewster(style: &str) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "style": style, "start": 0})).unwrap();
    call(&mut s, "phys_polarisation", json!({"id": "pl", "mode": "brewster", "n2": 1.5, "style": style, "start": 0})).unwrap();
    s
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
        // the lens figures build slowly (rays, then the image): their picture is complete only at the very end
        let at = if name.starts_with("lens-") || name.starts_with("cm") || name.starts_with("collision2d") || name.starts_with("angmom") || name.starts_with("waveoptics") || name.starts_with("sound") || name.starts_with("bernoulli") || name.starts_with("heatengine") || name.starts_with("heat-") || name.starts_with("estatics") || name.starts_with("gauss") || name.starts_with("cap-") || name.starts_with("lc-") || name.starts_with("kinetic") || name.starts_with("entropy") || name.starts_with("prism") || name.starts_with("polarisation") || name.starts_with("pe-") || name.starts_with("bohr") || name.starts_with("nuc") || name.starts_with("debroglie") || name.starts_with("uncertainty") { dur } else { dur * 0.62 };
        hero(&s, at, 1600, &dir.join(format!("{name}-hero.png")));
        if name == "spring" {
            hero(&s, dur * 0.62, 1600, &dir.join("shm-hero.png"));
        }
    }
    // maths plots: projects/maths/showcase/<name>.png (2.5D, the default) and <name>-flat.png (style "flat"), one large frame each
    let mdir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../projects/maths/showcase");
    std::fs::create_dir_all(&mdir).unwrap();
    for (name, build) in maths_scenes().into_iter().chain(maths_scenes2()).chain(maths_scenes3()).chain(maths_scenes4()).chain(maths_scenes5()) {
        if only.as_ref().is_some_and(|o| !o.split(',').any(|x| x == name)) {
            continue;
        }
        for (suffix, style) in [("", "2.5d"), ("-flat", "flat")] {
            let s = build(style);
            let dur = Compiled::new(s.typed().unwrap()).scene.duration;
            // recipes fade out at the end: look at the middle of their story
            let at = if name.starts_with("rc_") { dur * 0.6 } else { dur };
            hero(&s, at, 1600, &mdir.join(format!("{name}{suffix}.png")));
        }
    }
}

/// Depth-first search of the scene JSON for the object with this id.
fn find_obj<'a>(v: &'a serde_json::Value, id: &str) -> Option<&'a serde_json::Value> {
    match v {
        serde_json::Value::Object(m) => {
            if m.get("id").and_then(|x| x.as_str()) == Some(id) {
                return Some(v);
            }
            m.values().find_map(|c| find_obj(c, id))
        }
        serde_json::Value::Array(a) => a.iter().find_map(|c| find_obj(c, id)),
        _ => None,
    }
}

/// A scene number, which may be stored as a string.
fn num(v: &serde_json::Value) -> f64 {
    v.as_f64().or_else(|| v.as_str().and_then(|t| t.parse().ok())).unwrap()
}

/// Parse the tool's `sci` text ("0.104" or "1.04 x 10^-7").
fn parse_sci(t: &str) -> f64 {
    match t.split_once(" x 10^") {
        Some((m, e)) => m.trim().parse::<f64>().unwrap() * 10f64.powf(e.trim().parse::<f64>().unwrap()),
        None => t.trim().parse().unwrap(),
    }
}

/// The B-field hero: the circle drawn on the (metre) axes has the radius the readout states, r = m v / (q B).
#[test]
fn bfield_hero_drawn_radius_matches_readout_and_closed_form() {
    for style in ["2.5d", "flat"] {
        let s = bfield(style);
        let sc = s.scene();
        // closed form from the scene parameters: proton, v = 1e6 m/s, B = 0.1 T
        let want = 1.67262192e-27 * 1.0e6 / (1.602176634e-19 * 0.1);
        let pts = find_obj(sc, "bf_trail").expect("trail")["points"].as_array().unwrap().clone();
        let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
        for p in &pts {
            for k in 0..2 {
                let v = num(&p[k]);
                lo[k] = lo[k].min(v);
                hi[k] = hi[k].max(v);
            }
        }
        let drawn = ((hi[0] - lo[0]) + (hi[1] - lo[1])) / 4.0; // axis units (the world axes are in metres)
        assert!((drawn - want).abs() / want < 0.02, "{style}: drawn radius {drawn} axis units vs m v/(qB) = {want} m");
        let txt = find_obj(sc, "bf_r").expect("readout")["text"].as_str().unwrap().to_string();
        let shown = parse_sci(txt.strip_prefix("r = m v / (q B) = ").unwrap().strip_suffix(" m").unwrap());
        assert!((shown - drawn).abs() / drawn < 0.02, "{style}: readout {shown} m vs drawn {drawn}");
        // the world axes span the path: the x axis runs in metres, so the circle is not tiny or huge against it
        let xr = find_obj(sc, "world").expect("world")["x_range"].as_array().unwrap().clone();
        let span = num(&xr[1]) - num(&xr[0]);
        assert!(span < 12.0 * want && span > 3.0 * want, "{style}: axis span {span} m for a circle of r = {want} m");
    }
}
