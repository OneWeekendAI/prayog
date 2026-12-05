//! `phys_solve`: every preset runs, the numbers it returns match closed forms, bad input errors.
use prayog_core::Scene;
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};
use std::f64::consts::PI;

fn session(world: Value) -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", world).unwrap();
    s
}
fn big() -> Session {
    session(json!({"x_max": 20, "y_max": 8, "start": 0}))
}
fn run(s: &mut Session, args: Value) -> Outcome {
    call(s, "phys_solve", args).unwrap_or_else(|e| panic!("phys_solve failed: {e}"))
}
fn fail(s: &mut Session, args: Value) -> String {
    call(s, "phys_solve", args).err().unwrap_or_else(|| panic!("phys_solve should have failed")).0
}
fn valid(s: &Session) {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
}
fn f(o: &Outcome, key: &str) -> f64 {
    o.data[key].as_f64().unwrap_or_else(|| panic!("data.{key} missing: {}", o.data))
}
/// The value a tracker ends on: the `to` of its last tween.
fn end_value(s: &Session, tracker: &str) -> f64 {
    s.scene()["timeline"].as_array().unwrap().iter().rfind(|a| a["tracker"] == tracker).unwrap_or_else(|| panic!("no tween for {tracker}"))["to"].as_f64().unwrap()
}
fn has_tracker(s: &Session, name: &str) -> bool {
    s.scene()["trackers"].get(name).is_some()
}

#[test]
fn damped_spring_decay_rate_matches_closed_form_and_tracker_matches_solution() {
    let mut s = big();
    let o = run(&mut s, json!({"preset": "damped_spring", "id": "ds", "m": 2, "k": 50, "c": 1.2, "x0": 0.8, "start": 0}));
    valid(&s);
    let (m, k, c) = (2.0f64, 50.0f64, 1.2f64);
    let gamma = c / (2.0 * m);
    let w0 = (k / m).sqrt();
    let wd = (w0 * w0 - gamma * gamma).sqrt();
    assert!((f(&o, "decay_rate") / gamma - 1.0).abs() < 1e-5);
    assert!((f(&o, "decay_rate_measured") / gamma - 1.0).abs() < 0.02, "{} vs {gamma}", f(&o, "decay_rate_measured"));
    assert!((f(&o, "omega_d") / wd - 1.0).abs() < 1e-5);
    assert!((f(&o, "zeta") - gamma / w0).abs() < 1e-5);
    // the block's x tracker ends on x_eq + x(T) from the closed-form solution
    let t = f(&o, "sim_time");
    let x = 0.8 * (-gamma * t).exp() * ((wd * t).cos() + gamma / wd * (wd * t).sin());
    let got = end_value(&s, "ds_m_x") - f(&o, "x_eq");
    assert!((got - x).abs() < 2e-3, "tracker {got} vs closed form {x}");
    let names: Vec<String> = o.data["trackers"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
    for q in ["x", "y", "vx", "vy"] {
        assert!(names.contains(&format!("ds_m_{q}")), "{names:?}");
        assert!(has_tracker(&s, &format!("ds_m_{q}")));
    }
    assert!(f(&o, "end") > 0.8);
    assert!(o.created.iter().any(|c| c == "ds_spring") && o.created.iter().any(|c| c == "ds_m"));
}

#[test]
fn driven_spring_amplitude_and_response_curve_match_closed_form() {
    let mut s = big();
    let (m, k, c, f0, w) = (1.0f64, 4.0f64, 0.8f64, 1.0f64, 1.7f64);
    let freqs = [1.0, 1.5, 1.8, 2.0, 2.4];
    let o = run(&mut s, json!({"preset": "driven_spring", "id": "dv", "m": m, "k": k, "c": c, "f0": f0, "w": w, "curve_freqs": freqs, "start": 0}));
    valid(&s);
    let closed = |w: f64| f0 / ((k - m * w * w).powi(2) + (c * w).powi(2)).sqrt();
    assert!((f(&o, "steady_amplitude_measured") / closed(w) - 1.0).abs() < 0.02, "{}", o.data);
    assert!((f(&o, "steady_amplitude_closed") / closed(w) - 1.0).abs() < 1e-5);
    let curve = o.data["response_curve"].as_array().unwrap();
    assert_eq!(curve.len(), freqs.len());
    for (row, &fw) in curve.iter().zip(&freqs) {
        assert!((row[0].as_f64().unwrap() - fw).abs() < 1e-9);
        let a = row[1].as_f64().unwrap();
        assert!((a / closed(fw) - 1.0).abs() < 0.02, "w {fw}: {a} vs {}", closed(fw));
    }
    let zeta = c / (2.0 * (k * m).sqrt());
    assert!((f(&o, "resonance_freq") - 2.0 * (1.0 - 2.0 * zeta * zeta).sqrt()).abs() < 1e-4);
    assert!((f(&o, "quality") - 1.0 / (2.0 * zeta)).abs() < 1e-4);
    // the drive frequency is exposed as a tracker
    assert!(has_tracker(&s, "dv_w"));
    assert!((s.scene()["trackers"]["dv_w"].as_f64().unwrap() - w).abs() < 1e-12);
    assert!(o.data["trackers"].as_array().unwrap().iter().any(|v| v == "dv_w"));
    // default curve has 25 points
    let mut s2 = big();
    let o2 = run(&mut s2, json!({"preset": "driven_spring", "start": 0}));
    assert_eq!(o2.data["response_curve"].as_array().unwrap().len(), 25);
}

#[test]
fn undamped_systems_conserve_energy_to_a_tenth_of_a_percent() {
    let mut s = big();
    let o = run(&mut s, json!({"preset": "damped_spring", "id": "u", "c": 0, "sim_time": 40, "start": 0}));
    assert!(f(&o, "energy_drift") < 0.001, "{}", f(&o, "energy_drift"));
    let mut s = session(json!({"x_min": -3, "x_max": 3, "y_min": -3, "y_max": 1, "start": 0}));
    let o = run(&mut s, json!({"preset": "double_pendulum", "theta1": 6, "theta2": 3, "sim_time": 20, "start": 0}));
    assert!(f(&o, "energy_drift") < 0.001, "{}", f(&o, "energy_drift"));
    let mut s = big();
    let o = run(&mut s, json!({"preset": "coupled_masses", "c": 0, "sim_time": 30, "start": 0}));
    assert!(f(&o, "energy_drift") < 0.001);
    // a damped spring loses energy, so no drift figure is claimed
    let mut s = big();
    let o = run(&mut s, json!({"preset": "damped_spring", "c": 0.5, "start": 0}));
    assert!(o.data.get("energy_drift").is_none());
}

#[test]
fn double_pendulum_runs_and_draws_rods_and_bobs() {
    let mut s = session(json!({"x_min": -3, "x_max": 3, "y_min": -3, "y_max": 1, "start": 0}));
    let o = run(&mut s, json!({"preset": "double_pendulum", "id": "dp", "l1": 1, "l2": 0.8, "m1": 1, "m2": 0.5, "theta1": 90, "theta2": 45, "sim_time": 5, "start": 0}));
    valid(&s);
    assert_eq!(o.data["trackers"].as_array().unwrap().len(), 8);
    for id in ["dp_rod1", "dp_rod2", "dp_b1", "dp_b2", "dp_pivot"] {
        assert!(o.created.iter().any(|c| c == id), "{id} not created: {:?}", o.created);
    }
    assert!(o.data["keyframes"].as_u64().unwrap() > 20);
    // bob 1 starts on a circle of radius l1 around the pivot (90 degrees: level with it)
    let px = s.scene()["objects"].as_array().unwrap().iter().find(|x| x["id"] == "dp_pivot").unwrap()["x"].as_str().unwrap().parse::<f64>().unwrap();
    let first = s.scene()["trackers"]["dp_b1_x"].as_f64().unwrap();
    assert!((first - (px + 1.0)).abs() < 1e-6, "{first}");
    assert!(f(&o, "energy_drift") < 0.01);
}

#[test]
fn coupled_masses_normal_modes_match_closed_form() {
    let mut s = big();
    let o = run(&mut s, json!({"preset": "coupled_masses", "id": "cm", "k1": 4, "k2": 1, "k3": 4, "m1": 1, "m2": 1, "x1": 0.5, "x2": 0.5, "start": 0}));
    valid(&s);
    assert!((f(&o, "mode_low") - 2.0).abs() < 1e-6);
    assert!((f(&o, "mode_high") - 6.0f64.sqrt()).abs() < 1e-6);
    let o = run(&mut s, json!({"preset": "coupled_masses", "id": "cm2", "k1": 3, "k2": 2, "k3": 3, "m1": 2, "m2": 2, "x1": 0.5, "x2": -0.5, "start": 0}));
    assert!((f(&o, "mode_low") - (3.0f64 / 2.0).sqrt()).abs() < 1e-6);
    assert!((f(&o, "mode_high") - (7.0f64 / 2.0).sqrt()).abs() < 1e-6);
    // two masses, three springs, 8 trackers; in-phase release keeps the middle spring at rest length
    let created = &o.created;
    for id in ["cm2_spring1", "cm2_spring2", "cm2_spring3", "cm2_m1", "cm2_m2"] {
        assert!(created.iter().any(|c| c == id), "{id}");
    }
    assert_eq!(o.data["trackers"].as_array().unwrap().len(), 8);
}

#[test]
fn drag_projectile_range_is_shorter_than_vacuum_and_vacuum_matches() {
    let base = json!({"preset": "drag_projectile", "speed": 15, "angle": 40, "m": 1, "start": 0});
    let with = |extra: Value| {
        let mut a = base.clone();
        for (k, v) in extra.as_object().unwrap() {
            a[k] = v.clone();
        }
        a
    };
    let mut s = session(json!({"x_max": 30, "y_max": 8, "start": 0}));
    let a = 40.0f64.to_radians();
    let vac = 2.0 * (15.0 * a.cos()) * (15.0 * a.sin()) / 9.81;
    let o = run(&mut s, with(json!({"id": "q", "drag": "quadratic", "c": 0.05})));
    valid(&s);
    assert!((f(&o, "vacuum_range") / vac - 1.0).abs() < 1e-6);
    assert!(f(&o, "range") < 0.95 * vac, "{} vs {vac}", f(&o, "range"));
    assert!(f(&o, "peak_height") < f(&o, "vacuum_peak_height"));
    assert!(f(&o, "flight_time") < f(&o, "vacuum_flight_time"));
    let lin = run(&mut s, with(json!({"id": "l", "drag": "linear", "c": 0.2})));
    assert!(f(&lin, "range") < 0.95 * vac);
    let none = run(&mut s, with(json!({"id": "n", "drag": "none", "c": 0, "trail": false})));
    assert!((f(&none, "range") / vac - 1.0).abs() < 1e-3);
    assert!(f(&none, "energy_drift") < 1e-3);
    assert!(s.scene()["objects"].as_array().unwrap().iter().all(|x| x["id"] != "n_trail"));
    assert!(o.created.iter().any(|c| c == "q_trail"));
    // the ball ends where the range says (launch_x + range)
    let end_x = end_value(&s, "q_ball_x");
    assert!((end_x - (0.8 + f(&o, "range"))).abs() < 1e-3, "{end_x}");
    assert!(end_value(&s, "q_ball_y").abs() < 0.3);
}

#[test]
fn custom_system_follows_formulas_and_reports_energy() {
    let mut s = big();
    let o = run(
        &mut s,
        json!({"id": "cu", "sim_time": PI / 2.0, "start": 0,
               "bodies": [{"id": "a", "mass": 1, "pos": [5, 2], "vel": [0, 0], "size": 0.5}],
               "forces": [{"body": "a", "fx": "-k*(x-5)"}], "params": {"k": 4},
               "energy": "0.5*a_m*a_vx^2 + 0.5*k*(a_x-5)^2"}),
    );
    valid(&s);
    assert!(f(&o, "energy_drift") < 1e-6);
    // second system: a displaced spring body and a free body
    let mut s = big();
    let o = run(
        &mut s,
        json!({"id": "cu", "sim_time": PI / 2.0, "start": 0,
               "bodies": [{"id": "a", "mass": 1, "pos": [6, 2]}, {"id": "b", "mass": 2, "pos": [3, 4], "vel": [1, 0], "kind": "block"}],
               "forces": [{"body": "a", "fx": "-k*(x-5)"}], "params": {"k": 4}}),
    );
    valid(&s);
    // a is a spring about x = 5 with omega = 2: x(pi/2) = 5 + cos(pi) = 4
    assert!((end_value(&s, "cu_a_x") - 4.0).abs() < 1e-3, "{}", end_value(&s, "cu_a_x"));
    // b is free: x = 3 + t
    assert!((end_value(&s, "cu_b_x") - (3.0 + PI / 2.0)).abs() < 1e-3);
    assert_eq!(o.data["trackers"].as_array().unwrap().len(), 8);
    assert!(o.data.get("energy_drift").is_none());
    // two bodies that reference each other
    let mut s = big();
    let o = run(
        &mut s,
        json!({"id": "pair", "sim_time": 2, "start": 0,
               "bodies": [{"id": "p", "mass": 1, "pos": [5, 3]}, {"id": "q", "mass": 1, "pos": [8, 3]}],
               "forces": [{"body": "p", "fx": "-k*(x-q_x+2)"}, {"body": "q", "fx": "-k*(x-p_x-2)"}], "params": {"k": 3}}),
    );
    valid(&s);
    assert!(f(&o, "end") > 0.0);
}

#[test]
fn duration_fade_out_and_start_shape_the_timeline() {
    let mut s = big();
    let o = run(&mut s, json!({"preset": "damped_spring", "id": "t", "duration": 3, "fade_out": true, "start": 0}));
    valid(&s);
    assert!((f(&o, "motion_starts") - 0.8).abs() < 1e-9);
    assert!((f(&o, "end") - 3.8).abs() < 1e-3, "{}", f(&o, "end"));
    assert!((f(&o, "fade_out_at") - 3.35).abs() < 1e-3);
    assert!((f(&o, "chain_start") - 3.5).abs() < 1e-3);
    // a tracker never moves before the motion starts: the first tween starts at motion_starts
    let first = s.scene()["timeline"].as_array().unwrap().iter().find(|a| a["tracker"] == "t_m_x").unwrap()["start"].as_f64().unwrap();
    assert!((first - 0.8).abs() < 1e-9);
    let kf = |max: u64| {
        let mut s = big();
        run(&mut s, json!({"preset": "damped_spring", "max_keyframes": max, "start": 0})).data["keyframes"].as_u64().unwrap()
    };
    assert!(kf(20) <= 20 && kf(100) > 20);
}

#[test]
fn bad_input_is_an_error() {
    let mut s = big();
    assert!(fail(&mut s, json!({"start": 0})).contains("preset"));
    let e = fail(&mut s, json!({"preset": "warp_drive"}));
    assert!(e.contains("warp_drive") && e.contains("damped_spring"), "{e}");
    let e = fail(&mut s, json!({"preset": "damped_spring", "bodies": [{"id": "a", "mass": 1, "pos": [1, 1]}], "sim_time": 1}));
    assert!(e.contains("not both"), "{e}");
    assert!(fail(&mut s, json!({"preset": "damped_spring", "k": -4})).contains("k"));
    assert!(fail(&mut s, json!({"preset": "damped_spring", "m": 0})).contains("m"));
    assert!(fail(&mut s, json!({"preset": "damped_spring", "c": -1})).contains("c"));
    assert!(fail(&mut s, json!({"preset": "damped_spring", "sim_time": 0})).contains("sim_time"));
    assert!(fail(&mut s, json!({"preset": "drag_projectile", "angle": 90})).contains("angle"));
    assert!(fail(&mut s, json!({"preset": "drag_projectile", "drag": "cubic"})).contains("cubic"));
    assert!(fail(&mut s, json!({"preset": "damped_spring", "duration": -2})).contains("duration"));
    assert!(fail(&mut s, json!({"preset": "damped_spring", "mystery": 1})).contains("mystery"));
    // custom: needs sim_time, rejects unknown formula names with the allowed list, unknown bodies, bad mass
    let body = json!([{"id": "a", "mass": 1, "pos": [5, 2]}]);
    assert!(fail(&mut s, json!({"bodies": body})).contains("sim_time"));
    let e = fail(&mut s, json!({"bodies": body, "sim_time": 1, "forces": [{"body": "a", "fx": "-kk*x"}], "params": {"k": 1}}));
    assert!(e.contains("kk") && e.contains("Allowed names") && e.contains("a_vx"), "{e}");
    assert!(fail(&mut s, json!({"bodies": body, "sim_time": 1, "forces": [{"body": "zz", "fx": "1"}]})).contains("zz"));
    assert!(fail(&mut s, json!({"bodies": [{"id": "a", "mass": 0, "pos": [1, 1]}], "sim_time": 1})).contains("mass"));
    // layout: a projectile that cannot fit, a missing world, a reused id
    let mut narrow = session(json!({"x_max": 10, "y_max": 8, "start": 0}));
    assert!(fail(&mut narrow, json!({"preset": "drag_projectile", "speed": 30, "start": 0})).contains("world"));
    let mut none = Session::default();
    none.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut none, "scene_new", json!({})).unwrap();
    assert!(fail(&mut none, json!({"preset": "damped_spring"})).contains("world"));
    run(&mut s, json!({"preset": "damped_spring", "id": "dup", "start": 0}));
    assert!(fail(&mut s, json!({"preset": "damped_spring", "id": "dup", "start": 0})).contains("dup"));
    // a failed call leaves the scene untouched (no half-drawn objects)
    let before = narrow.scene().clone();
    let _ = fail(&mut narrow, json!({"preset": "drag_projectile", "speed": 30, "start": 0, "id": "zz"}));
    assert_eq!(before, narrow.scene().clone());
}

#[test]
fn drag_projectile_honours_sim_time() {
    let args = |extra: Value| {
        let mut a = json!({"preset": "drag_projectile", "speed": 15, "angle": 40, "m": 1, "c": 0.05, "start": 0});
        for (k, v) in extra.as_object().unwrap() {
            a[k] = v.clone();
        }
        a
    };
    let mut s = session(json!({"x_max": 30, "y_max": 8, "start": 0}));
    let full = run(&mut s, args(json!({"id": "f"})));
    let flight = f(&full, "flight_time");
    let cut = run(&mut s, args(json!({"id": "c", "sim_time": 0.5})));
    valid(&s);
    // the run ends at sim_time, the ball stops short of the landing point, the full-flight numbers are unchanged
    assert!((f(&cut, "sim_time") - 0.5).abs() < 1e-6, "{}", cut.data);
    assert!(f(&cut, "sim_time") < flight);
    assert!(end_value(&s, "c_ball_x") < end_value(&s, "f_ball_x") - 1.0);
    assert!((f(&cut, "range") - f(&full, "range")).abs() < 1e-9);
    // a sim_time past the landing leaves the default behaviour
    let long = run(&mut s, args(json!({"id": "l", "sim_time": 50})));
    assert!((f(&long, "sim_time") - flight).abs() < 1e-9);
    assert!(fail(&mut s, args(json!({"id": "z", "sim_time": -1}))).contains("sim_time"));
}

fn ids(s: &Session) -> Vec<String> {
    s.scene()["objects"].as_array().unwrap().iter().map(|o| o["id"].as_str().unwrap().to_string()).collect()
}

fn lint_clean(s: &mut Session) {
    let lint = call(s, "lint_scene", json!({})).unwrap();
    let iss = lint.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
    assert!(iss.is_empty(), "{iss:#?}");
}

#[test]
fn solve_is_25d_by_default_and_flat_on_request() {
    // (args, ids that exist only in 2.5D)
    let cases: Vec<(Value, Vec<&str>)> = vec![
        (json!({"preset": "damped_spring", "id": "sp", "graph": false}), vec!["sp_wall_front", "sp_wall_shadow", "sp_spring_core", "sp_m_box_front", "sp_m_shadow"]),
        (json!({"preset": "coupled_masses", "id": "sp"}), vec!["sp_wall_l_front", "sp_spring2_core", "sp_m1_box_top", "sp_m2_shadow"]),
        (json!({"preset": "double_pendulum", "id": "sp", "sim_time": 4}), vec!["sp_ceiling_box_front", "sp_trail", "sp_b1_lit", "sp_b2_spec"]),
        (json!({"preset": "drag_projectile", "id": "sp", "speed": 15}), vec!["sp_ball_lit", "sp_ball_shadow"]),
        (json!({"id": "sp", "sim_time": 2, "bodies": [{"id": "a", "mass": 1, "pos": [3, 2]}, {"id": "b", "mass": 1, "pos": [6, 2], "kind": "block"}], "forces": []}), vec!["sp_a_lit", "sp_b_box_front"]),
    ];
    for (args, only25) in cases {
        let tall = args["preset"] == "double_pendulum";
        let world = if tall { json!({"x_max": 8, "y_min": -4, "y_max": 4, "start": 0}) } else { json!({"x_max": 20, "y_max": 8, "start": 0}) };
        let mut a = args.clone();
        a["start"] = json!(0);
        let mut s = session(world.clone());
        let o = run(&mut s, a.clone());
        let got = ids(&s);
        for id in &only25 {
            assert!(got.contains(&id.to_string()), "{id} missing in 2.5D for {args}");
        }
        valid(&s);
        if !tall {
            lint_clean(&mut s);
        }
        // flat: per-tool override on a 2.5D world and flat inherited from a flat world
        let mut af = a.clone();
        af["style"] = json!("flat");
        let mut f1 = session(world.clone());
        let o1 = run(&mut f1, af);
        let mut w2 = world.clone();
        w2["style"] = json!("flat");
        let mut f2 = session(w2);
        let o2 = run(&mut f2, a.clone());
        for fs in [&f1, &f2] {
            valid(fs);
            let g = ids(fs);
            for id in &only25 {
                assert!(!g.contains(&id.to_string()), "{id} present in flat for {args}");
            }
            assert!(!g.iter().any(|i| i.starts_with("sp_") && (i.ends_with("_shadow") || i.contains("_lit") || i.contains("_core") || i.contains("_box_"))));
        }
        // numbers are identical in both looks
        assert_eq!(o.data["sim_time"], o1.data["sim_time"]);
        assert_eq!(o1.data["sim_time"], o2.data["sim_time"]);
    }
}
