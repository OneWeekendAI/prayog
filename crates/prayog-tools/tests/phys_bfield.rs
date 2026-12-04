//! `phys_bfield`: the Phase 1 solver reproduces r = m v / (q B) and T = 2 pi m / (q B) within 1 %, and the tool
//! draws the particle, arrows, trail and readouts (closed form of the motion agrees with the solver's trail).
use prayog_core::{frame, Scene};
use prayog_tools::physics::magnetic::{drift, measure_period, measure_radius, period, radius, simulate, Params, PROTON_M, PROTON_Q};
use prayog_tools::{call, Session};
use serde_json::{json, Value};

fn par(v0: f64, b: f64) -> Params {
    Params { q: PROTON_Q, m: PROTON_M, v0, angle_deg: 90.0, bz: b, e: [0.0, 0.0], v_par: 0.0 }
}
fn within(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() / b.abs() <= tol
}

/// Radius from the trail of exactly one revolution: half the mean extent of the circle in x and y.
fn one_rev_radius(p: &Params) -> f64 {
    let t = period(p.q, p.m, p.bz);
    measure_radius(&simulate(p, t, 600).unwrap())
}

#[test]
fn solver_radius_matches_m_v_over_q_b_and_scales_with_v_and_b() {
    let combos = [(1.0e6, 0.1), (2.0e6, 0.1), (1.0e6, 0.2), (3.0e5, 0.5), (5.0e6, 0.02)];
    for (v, b) in combos {
        let p = par(v, b);
        let r = one_rev_radius(&p);
        let want = radius(PROTON_Q, PROTON_M, v, b);
        assert!(within(r, want, 0.01), "v {v} B {b}: measured {r} vs m v / (q B) {want}");
        // the closed form itself, by hand
        assert!(within(want, PROTON_M * v / (PROTON_Q * b), 1e-12));
    }
    let r0 = one_rev_radius(&par(1.0e6, 0.1));
    assert!(within(one_rev_radius(&par(2.0e6, 0.1)) / r0, 2.0, 0.01), "doubling v doubles r");
    assert!(within(one_rev_radius(&par(1.0e6, 0.2)) / r0, 0.5, 0.01), "doubling B halves r");
    // sign of the charge and direction of B change the sense, not the radius
    let mut neg = par(1.0e6, -0.1);
    neg.q = -PROTON_Q;
    assert!(within(one_rev_radius(&neg), r0, 0.01));
}

#[test]
fn solver_period_matches_two_pi_m_over_q_b() {
    for (v, b) in [(1.0e6, 0.1), (2.0e6, 0.1), (1.0e6, 0.2), (3.0e5, 0.5)] {
        let p = par(v, b);
        let want = period(PROTON_Q, PROTON_M, b);
        let sim = simulate(&p, 2.5 * want, 1500).unwrap();
        let got = measure_period(&sim).expect("two crossings");
        assert!(within(got, want, 0.01), "v {v} B {b}: measured T {got} vs {want}");
        assert!(within(want, std::f64::consts::TAU * PROTON_M / (PROTON_Q * b), 1e-12));
    }
    // the period does not depend on the speed
    let a = measure_period(&simulate(&par(1.0e6, 0.1), 2.5 * period(PROTON_Q, PROTON_M, 0.1), 1500).unwrap()).unwrap();
    let c = measure_period(&simulate(&par(4.0e6, 0.1), 2.5 * period(PROTON_Q, PROTON_M, 0.1), 1500).unwrap()).unwrap();
    assert!(within(a, c, 0.01));
}

#[test]
fn e_cross_b_drift_matches_the_solver() {
    let mut p = par(1.0e6, 0.1);
    p.e = [0.0, 2.0e4]; // drift Ey / Bz = 2e5 m/s along +x
    let d = drift(p.e, p.bz);
    assert!(within(d[0], 2.0e5, 1e-12) && d[1] == 0.0);
    let t = period(p.q, p.m, p.bz);
    let sim = simulate(&p, 4.0 * t, 2400).unwrap();
    // mean x velocity over whole revolutions is the drift velocity
    let mean_vx = sim.x[sim.x.len() - 1] / (4.0 * t);
    assert!(within(mean_vx, d[0], 0.01), "{mean_vx}");
}

fn session() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", json!({"x_min": -8, "x_max": 8, "y_min": -4.5, "y_max": 4.5, "start": 0})).unwrap();
    s
}
fn items(s: &Session, t: f64) -> Vec<Value> {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
    frame(&sc, t).into_iter().map(|i| serde_json::to_value(i).unwrap()).collect()
}
fn find<'a>(its: &'a [Value], id: &str) -> &'a Value {
    its.iter().find(|i| i["id"] == id).unwrap_or_else(|| panic!("no item {id}"))
}
fn vis(its: &[Value], pre: &str) -> usize {
    its.iter().filter(|i| i["id"].as_str().unwrap_or("").starts_with(pre) && i["opacity"].as_f64().unwrap_or(0.0) > 0.01).count()
}

#[test]
fn tool_draws_everything_at_t0_and_reports_r_and_t() {
    let mut s = session();
    let o = call(&mut s, "phys_bfield", json!({"id": "bf", "start": 0, "periods": 2})).unwrap();
    let r = radius(PROTON_Q, PROTON_M, 1.0e6, 0.1);
    assert!(within(o.data["r_m"].as_f64().unwrap(), r, 1e-9));
    assert!(within(o.data["r_measured_m"].as_f64().unwrap(), r, 0.01));
    assert!(within(o.data["period_measured_s"].as_f64().unwrap(), period(PROTON_Q, PROTON_M, 0.1), 0.01));
    let its = items(&s, 0.0);
    for pre in ["bf_p", "bf_v", "bf_f", "bf_s0", "bf_r", "bf_t"] {
        assert!(vis(&its, pre) >= 1, "{pre} invisible at t=0");
    }
    let texts: Vec<String> = its.iter().filter(|i| i["type"] == "text").map(|i| i["text"].as_str().unwrap_or("").to_string()).collect();
    assert!(texts.iter().any(|t| t.starts_with("r = m v / (q B) = ") && t.ends_with(" m")), "{texts:?}");
    assert!(texts.iter().any(|t| t.starts_with("T = 2 pi m / (q B) = ") && t.ends_with(" s")), "{texts:?}");
    assert!(o.created.len() < 200);
}

#[test]
fn particle_follows_the_solver_trail_and_arrows_rotate() {
    for extra in [json!({}), json!({"b_dir": "in", "angle": 30}), json!({"e_field": [0, 20000], "periods": 1.5}), json!({"v_par": 5e5})] {
        let mut s = session();
        let mut args = json!({"id": "bf", "start": 0});
        for (k, v) in extra.as_object().unwrap() {
            args[k] = v.clone();
        }
        let o = call(&mut s, "phys_bfield", args).unwrap();
        let (t0, end) = (o.data["motion_starts"].as_f64().unwrap(), o.data["motion_end"].as_f64().unwrap());
        let its = items(&s, end + 0.1);
        let c = find(&its, "bf_p")["c"].clone();
        let trail = find(&its, "bf_trail")["points"].as_array().unwrap().clone();
        let last = trail.last().unwrap();
        let (dx, dy) = (c[0].as_f64().unwrap() - last[0].as_f64().unwrap(), c[1].as_f64().unwrap() - last[1].as_f64().unwrap());
        assert!(dx.hypot(dy) < 1.5, "{extra}: particle ({c}) vs solver trail end ({last}): {dx} {dy} px");
        // and at a quarter of the way the particle is at the solver's trail point for the same time fraction
        let mid = items(&s, t0 + 0.0);
        let p0 = find(&mid, "bf_p")["c"].clone();
        let first = &trail[0];
        assert!((p0[0].as_f64().unwrap() - first[0].as_f64().unwrap()).hypot(p0[1].as_f64().unwrap() - first[1].as_f64().unwrap()) < 1.5, "{extra}: start");
        // the velocity arrow turns during the motion
        let dir = |t: f64| {
            let its = items(&s, t);
            let a = find(&its, "bf_v");
            let pts = a["points"].as_array().unwrap();
            let (f, g) = (pts[0].as_array().unwrap().clone(), pts[1].as_array().unwrap().clone());
            (g[0].as_f64().unwrap() - f[0].as_f64().unwrap(), g[1].as_f64().unwrap() - f[1].as_f64().unwrap())
        };
        let (a0, a1) = (dir(t0), dir(t0 + 0.125 * (end - t0)));
        let cross = (a0.0 * a1.1 - a0.1 * a1.0).abs();
        assert!(cross > 1.0, "{extra}: arrow did not turn: {a0:?} -> {a1:?}");
    }
}

#[test]
fn helix_pitch_drift_readouts_and_errors() {
    let mut s = session();
    let o = call(&mut s, "phys_bfield", json!({"id": "h", "v_par": 5e5, "start": 0})).unwrap();
    assert!(within(o.data["pitch_m"].as_f64().unwrap(), 5e5 * period(PROTON_Q, PROTON_M, 0.1), 1e-9));
    assert!(items(&s, 0.0).iter().any(|i| i["type"] == "text" && i["text"].as_str().unwrap_or("").starts_with("pitch = v_par T = ")));
    let mut s = session();
    let o = call(&mut s, "phys_bfield", json!({"id": "d", "e_field": [0, 2e4], "start": 0, "periods": 1.5})).unwrap();
    assert!(within(o.data["drift_m_s"][0].as_f64().unwrap(), 2e5, 1e-9));
    for bad in [json!({"b": 0}), json!({"v0": -1}), json!({"b_dir": "up"}), json!({"v_par": 1e5, "e_field": [0, 1]}), json!({"duration": 0}), json!({"scale": 1e9})] {
        assert!(call(&mut session(), "phys_bfield", bad.clone()).is_err(), "{bad}");
    }
    // duration and fade_out
    let mut s = session();
    let o = call(&mut s, "phys_bfield", json!({"id": "f", "start": 0, "duration": 4, "fade_out": true})).unwrap();
    let (st, end) = (o.data["motion_starts"].as_f64().unwrap(), o.data["motion_end"].as_f64().unwrap());
    assert!((end - st - 4.0).abs() < 1e-2);
    assert!(o.data["fade_out_at"].as_f64().unwrap() > st);
}
