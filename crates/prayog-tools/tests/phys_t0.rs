//! Every phys_* tool started at t = 0 must be visibly on screen at t = 0 (no invisible first frame).
use prayog_core::{frame, Scene};
use prayog_tools::{call, Session};
use serde_json::{json, Value};

fn all_on() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    s
}

type Case = (&'static str, &'static str, Value, Vec<(&'static str, Value)>, Value);

/// (tool, id prefix of its own objects, world args, extra setup calls, tool args)
fn cases() -> Vec<Case> {
    let big = json!({"x_max": 20, "y_max": 8, "start": 0});
    let sq = json!({"x_min": -5, "x_max": 5, "y_min": -5, "y_max": 5, "start": 0});
    let wave_w = json!({"x_max": 8, "y_min": -2, "y_max": 2, "start": 0});
    vec![
        ("phys_world", "world", json!(null), vec![], json!(null)),
        ("phys_body", "ball", big.clone(), vec![], json!({"id": "ball", "x": 2, "y": 1, "label": "m", "start": 0})),
        (
            "phys_vector",
            "vec1",
            big.clone(),
            vec![("phys_body", json!({"id": "ball", "x": 2, "y": 1, "start": 0}))],
            json!({"id": "vec1", "body": "ball", "vx": 3, "vy": 2, "start": 0}),
        ),
        ("phys_projectile", "proj", big.clone(), vec![], json!({"id": "proj", "speed": 12, "angle": 45, "height": 0, "start": 0})),
        ("phys_free_fall", "ff", json!({"x_max": 6, "y_max": 22, "start": 0}), vec![], json!({"id": "ff", "height": 20, "start": 0})),
        ("phys_kinematics", "kin", json!({"x_max": 20, "y_max": 4, "rect": [100, 100, 1080, 216], "start": 0}), vec![], json!({"id": "kin", "u": 1, "a": 1, "time": 3, "start": 0})),
        ("phys_shm", "spring", json!({"x_max": 20, "y_max": 4, "rect": [100, 100, 1080, 216], "start": 0}), vec![], json!({"id": "spring", "mass": 1, "k": 4, "amplitude": 1, "start": 0})),
        (
            "phys_pendulum",
            "pend",
            json!({"x_min": -3, "x_max": 3, "y_min": 0, "y_max": 4, "start": 0}),
            vec![],
            json!({"id": "pend", "length": 1.5, "angle": 30, "periods": 1, "start": 0}),
        ),
        ("phys_solve", "sol", big.clone(), vec![], json!({"id": "sol", "preset": "damped_spring", "start": 0})),
        (
            "phys_solve",
            "dp",
            json!({"x_min": -3, "x_max": 3, "y_min": -3, "y_max": 1, "start": 0}),
            vec![],
            json!({"id": "dp", "preset": "double_pendulum", "sim_time": 2, "start": 0}),
        ),
        ("phys_free_body", "fbd", big.clone(), vec![], json!({"id": "fbd", "mass": 2, "angle": 30, "mu": 0.2, "start": 0})),
        (
            "phys_energy_bars",
            "eb",
            big.clone(),
            vec![("var_add", json!({"name": "y", "value": 1}))],
            json!({"id": "eb", "mass": 1, "speed": "sqrt(2*9.81*(2-y))", "height": "y", "e_max": 25, "start": 0}),
        ),
        ("phys_collision", "coll", big.clone(), vec![], json!({"id": "coll", "m1": 2, "v1": 3, "m2": 1, "v2": 0, "kind": "elastic", "start": 0})),
        ("phys_circular", "circ", sq.clone(), vec![], json!({"id": "circ", "radius": 2, "period": 2, "mass": 1, "start": 0})),
        ("phys_orbit", "orbit", sq.clone(), vec![], json!({"id": "orbit", "a": 3, "e": 0.5, "orbits": 1, "start": 0})),
        ("phys_rays", "rays", sq.clone(), vec![], json!({"id": "rays", "mode": "refraction", "n1": 1, "n2": 1.5, "angle": 30, "start": 0})),
        ("phys_rays", "mir", sq.clone(), vec![], json!({"id": "mir", "mode": "mirror", "angle": 30, "start": 0})),
        ("phys_rays", "shd", sq.clone(), vec![], json!({"id": "shd", "mode": "shadow", "start": 0})),
        ("phys_circuit", "circ", sq.clone(), vec![], json!({"id": "circ", "layout": "single", "v": 9, "resistors": [6], "start": 0})),
        ("phys_circuit", "par", sq.clone(), vec![], json!({"id": "par", "layout": "parallel", "v": 9, "resistors": [6, 3], "bulb": true, "start": 0})),
        ("phys_lever", "lev", sq.clone(), vec![], json!({"id": "lev", "mode": "lever", "start": 0})),
        ("phys_lever", "pul", sq.clone(), vec![], json!({"id": "pul", "mode": "pulley", "kind": "movable", "start": 0})),
        ("phys_particles", "gas", sq.clone(), vec![], json!({"id": "gas", "state": "gas", "start": 0})),
        ("phys_particles", "mlt", sq.clone(), vec![], json!({"id": "mlt", "temps": [0, 25, 120], "start": 0})),
        ("phys_fluid", "fp", sq.clone(), vec![], json!({"id": "fp", "mode": "pressure", "start": 0})),
        ("phys_fluid", "fb", sq.clone(), vec![], json!({"id": "fb", "mode": "buoyancy", "start": 0})),
        ("phys_field", "fld", sq.clone(), vec![], json!({"id": "fld", "charges": [{"x": -2, "y": 0, "q": 2}, {"x": 2, "y": 0, "q": -2}], "lines": true, "start": 0})),
        ("phys_wavefield", "wf", sq.clone(), vec![], json!({"id": "wf", "mode": "slits", "grid": [24, 24], "start": 0})),
        ("phys_quantum", "qb", sq.clone(), vec![], json!({"id": "qb", "mode": "box", "start": 0})),
        ("phys_quantum", "qt", sq.clone(), vec![], json!({"id": "qt", "mode": "barrier", "start": 0})),
        ("phys_quantum", "qp", sq.clone(), vec![], json!({"id": "qp", "mode": "packet", "start": 0})),
        ("phys_quantum", "qh", sq.clone(), vec![], json!({"id": "qh", "mode": "hydrogen", "start": 0})),
        ("phys_spacetime", "stf", sq.clone(), vec![], json!({"id": "stf", "mode": "frame", "start": 0})),
        ("phys_spacetime", "ste", sq.clone(), vec![], json!({"id": "ste", "mode": "events", "start": 0})),
        ("phys_spacetime", "std", sq.clone(), vec![], json!({"id": "std", "mode": "dilation", "start": 0})),
        ("phys_spacetime", "stc", sq.clone(), vec![], json!({"id": "stc", "mode": "contraction", "start": 0})),
        ("phys_coupled", "cm", json!({"x_min": 0, "x_max": 16, "y_min": 0, "y_max": 9, "start": 0}), vec![], json!({"id": "cm", "mode": "modes", "start": 0})),
        ("phys_coupled", "cp", json!({"x_min": 0, "x_max": 16, "y_min": 0, "y_max": 9, "start": 0}), vec![], json!({"id": "cp", "mode": "double_pendulum", "start": 0})),
        ("phys_fourier", "fs", json!({"x_min": 0, "x_max": 16, "y_min": 0, "y_max": 9, "start": 0}), vec![], json!({"id": "fs", "wave": "square", "n": 5, "start": 0})),
        ("phys_maxwell", "mb", sq.clone(), vec![], json!({"id": "mb", "start": 0})),
        ("phys_bfield", "bf", json!({"x_min": -8, "x_max": 8, "y_min": -4.5, "y_max": 4.5, "start": 0}), vec![], json!({"id": "bf", "start": 0})),
        ("phys_induction", "ind", json!({"x_min": -8, "x_max": 8, "y_min": -4.5, "y_max": 4.5, "start": 0}), vec![], json!({"id": "ind", "mode": "loop", "start": 0})),
        ("phys_induction", "indm", json!({"x_min": -8, "x_max": 8, "y_min": -4.5, "y_max": 4.5, "start": 0}), vec![], json!({"id": "indm", "mode": "loop", "motion": "magnet", "start": 0})),
        ("phys_induction", "rc", json!({"x_min": -8, "x_max": 8, "y_min": -4.5, "y_max": 4.5, "start": 0}), vec![], json!({"id": "rc", "mode": "rc", "start": 0})),
        ("phys_induction", "lc", json!({"x_min": -8, "x_max": 8, "y_min": -4.5, "y_max": 4.5, "start": 0}), vec![], json!({"id": "lc", "mode": "lc", "start": 0})),
        ("phys_gas", "gas", json!({"x_min": -8, "x_max": 8, "y_min": -4.5, "y_max": 4.5, "start": 0}), vec![], json!({"id": "gas", "process": "isothermal", "start": 0})),
        ("phys_gas", "cyc", json!({"x_min": -8, "x_max": 8, "y_min": -4.5, "y_max": 4.5, "start": 0}), vec![], json!({"id": "cyc", "process": "cycle", "start": 0})),
        ("phys_sky", "dn", sq.clone(), vec![], json!({"id": "dn", "mode": "day_night", "start": 0})),
        ("phys_sky", "sea", sq.clone(), vec![], json!({"id": "sea", "mode": "seasons", "start": 0})),
        ("phys_sky", "ph", sq.clone(), vec![], json!({"id": "ph", "mode": "phases", "eclipse": true, "start": 0})),
        ("phys_lens", "lens", json!({"x_min": -45, "x_max": 45, "y_min": -20, "y_max": 20, "start": 0}), vec![], json!({"id": "lens", "f": 10, "u": -30, "start": 0})),
        ("phys_lens", "mlens", json!({"x_min": -45, "x_max": 45, "y_min": -20, "y_max": 20, "start": 0}), vec![], json!({"id": "mlens", "kind": "mirror", "f": 10, "sweep": [-40, -30], "start": 0})),
        ("phys_doppler", "dop", json!({"x_min": 0, "x_max": 20, "y_min": -5, "y_max": 5, "start": 0}), vec![], json!({"id": "dop", "f0": 100, "c": 340, "vs": 34, "start": 0})),
        ("phys_rotation", "tq", json!({"x_min": 0, "x_max": 16, "y_min": 0, "y_max": 9, "start": 0}), vec![], json!({"id": "tq", "mode": "torque", "start": 0})),
        ("phys_rotation", "rl", json!({"x_min": 0, "x_max": 16, "y_min": 0, "y_max": 9, "start": 0}), vec![], json!({"id": "rl", "mode": "rolling", "start": 0})),
        ("phys_rotation", "bk", json!({"x_min": 0, "x_max": 16, "y_min": 0, "y_max": 9, "start": 0}), vec![], json!({"id": "bk", "mode": "banked", "start": 0})),
        (
            "phys_wave",
            "wave",
            wave_w,
            vec![],
            json!({"id": "wave", "mode": "travelling", "amplitude": 1, "wavelength": 4, "frequency": 0.5, "start": 0}),
        ),
    ]
}

#[test]
fn every_phys_tool_is_visible_at_t0() {
    let mut failures = vec![];
    let cs = cases();
    assert_eq!(cs.len(), 57, "phys_fourier and phys_maxwell plus phys_coupled modes and double_pendulum plus all 17 phys tools plus phys_lever lever and pulley, plus two phys_solve presets and two extra phys_rays modes plus the series/parallel phys_circuit layouts plus three phys_sky modes plus phys_field plus phys_wavefield plus four phys_quantum modes plus four phys_spacetime modes plus phys_bfield plus four phys_induction scenes plus two phys_gas scenes plus phys_lens (lens and mirror) and phys_doppler plus three phys_rotation modes");
    for (tool, prefix, wargs, setup, args) in cs {
        let mut s = all_on();
        call(&mut s, "text_title", json!({"id": "title", "text": "T"})).unwrap();
        if tool == "phys_world" {
            if let Err(e) = call(&mut s, "phys_world", json!({"start": 0})) {
                failures.push(format!("{tool}: {e}"));
                continue;
            }
        } else {
            let r = call(&mut s, "phys_world", wargs).and_then(|_| {
                for (t, a) in setup {
                    call(&mut s, t, a)?;
                }
                call(&mut s, tool, args)
            });
            if let Err(e) = r {
                failures.push(format!("{tool}: setup failed: {e}"));
                continue;
            }
        }
        let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
        let items: Vec<Value> = frame(&sc, 0.0).into_iter().map(|i| serde_json::to_value(i).unwrap()).collect();
        let vis = |pred: &dyn Fn(&str) -> bool| {
            items.iter().any(|i| {
                let id = i["id"].as_str().unwrap_or("");
                i["opacity"].as_f64().unwrap_or(0.0) > 0.01 && id != "title" && pred(id)
            })
        };
        if tool == "phys_world" {
            for need in ["world", "world_ground"] {
                if !vis(&|id| id == need) {
                    failures.push(format!("{tool}: `{need}` invisible at t=0"));
                }
            }
        } else {
            if !vis(&|id| id.starts_with(prefix)) {
                failures.push(format!("{tool}: no visible `{prefix}*` item at t=0"));
            }
            // pictorial 2.5D scenes (a circuit, a spring) hide the world's axes on purpose: nothing of it is drawn
            let axes_off = s.scene()["objects"].as_array().unwrap().iter().any(|o| o["id"] == "world" && o["show_x_axis"] == json!(false) && o["show_y_axis"] == json!(false));
            if !axes_off && !vis(&|id| id == "world") {
                failures.push(format!("{tool}: world axes invisible at t=0"));
            }
        }
    }
    assert!(failures.is_empty(), "invisible at t=0:\n{}", failures.join("\n"));
}
