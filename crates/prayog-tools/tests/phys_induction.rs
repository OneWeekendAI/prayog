//! `phys_induction`: V_C(tau) = 0.632120 V0, the LC period is 2 pi sqrt(L C), emf = -N dPhi/dt against a numeric
//! derivative of the flux, and the tool draws loop, rc and lc scenes that are visible at t = 0.
use prayog_core::{frame, Scene};
use prayog_tools::tools::physics_induction::*;
use prayog_tools::{call, Session};
use serde_json::{json, Value};

#[test]
fn rc_voltage_at_tau_is_632120_of_v0() {
    for (v0, r, c) in [(9.0, 1000.0, 1e-3), (5.0, 47e3, 2.2e-6), (12.0, 10.0, 1e-4)] {
        let tau = r * c;
        assert!((rc_voltage(v0, r, c, tau) - 0.632120 * v0).abs() < 1e-6 * v0, "{v0} {r} {c}");
        assert!((rc_discharge(v0, r, c, tau) - 0.367879 * v0).abs() < 1e-6 * v0);
        assert!(rc_voltage(v0, r, c, 0.0).abs() < 1e-12);
        assert!((rc_voltage(v0, r, c, 20.0 * tau) - v0).abs() < 1e-6);
    }
}

#[test]
fn lc_period_is_two_pi_sqrt_lc_and_charge_repeats() {
    for (l, c) in [(0.01, 1e-6), (1.0, 1e-3), (2e-3, 4.7e-8)] {
        let t = lc_period(l, c);
        assert_eq!(t, std::f64::consts::TAU * (l * c).sqrt());
        assert!((lc_omega(l, c) * t - std::f64::consts::TAU).abs() < 1e-12);
        let q = 3e-6;
        assert!((lc_charge(q, l, c, t) - q).abs() < 1e-18);
        assert!(lc_charge(q, l, c, t / 4.0).abs() < 1e-15 * q.max(1.0));
        let (ue, ub) = lc_energies(q, l, c, 0.37 * t);
        assert!((ue + ub - q * q / (2.0 * c)).abs() < 1e-12 * q * q / c);
    }
}

#[test]
fn emf_is_minus_n_dphi_dt_for_the_flux_functions() {
    let (nn, h) = (50.0, 1e-7);
    // linear ramp
    for (phi0, rate) in [(0.0, 0.3), (1e-3, -2.5)] {
        for t in [0.1, 0.7, 2.0] {
            let num = (flux_ramp(phi0, rate, t + h) - flux_ramp(phi0, rate, t - h)) / (2.0 * h);
            assert!((emf_ramp(nn, rate) + nn * num).abs() < 1e-6, "ramp");
        }
    }
    // pulled loop: inside the straddling zone only
    let (sb, b, lh, lw, vs) = (1.0, 0.5, 0.15, 0.2, 2.0);
    for xl in [-0.15, -0.1, -0.03] {
        let num = (flux_pull(sb, b, lh, lw, xl + vs * h) - flux_pull(sb, b, lh, lw, xl - vs * h)) / (2.0 * h);
        assert!((emf_pull(nn, sb, b, lh, lw, xl, vs) + nn * num).abs() < 1e-6, "pull {xl}");
    }
    // magnet along its axis
    let (pm, a, v) = (2e-3, 0.06, 1.0);
    for z in [-0.2, -0.05, 0.03, 0.15] {
        let num = (magnet_flux(pm, a, z + v * h) - magnet_flux(pm, a, z - v * h)) / (2.0 * h);
        assert!((emf_magnet(nn, pm, a, z, v) + nn * num).abs() < 1e-6, "magnet {z}");
    }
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
fn texts(its: &[Value]) -> Vec<String> {
    its.iter().filter(|i| i["type"] == "text").map(|i| i["text"].as_str().unwrap_or("").to_string()).collect()
}
fn vis(its: &[Value], pre: &str) -> usize {
    its.iter().filter(|i| i["id"].as_str().unwrap_or("").starts_with(pre) && i["opacity"].as_f64().unwrap_or(0.0) > 0.01).count()
}
fn num_after(t: &str, key: &str) -> f64 {
    t.split(key).nth(1).unwrap().split_whitespace().next().unwrap().parse().unwrap()
}

#[test]
fn loop_modes_draw_at_t0_and_readouts_follow_faraday() {
    for motion in ["pull_out", "push_in", "magnet"] {
        for b_dir in ["out", "in"] {
            let mut s = session();
            let o = call(&mut s, "phys_induction", json!({"id": "ind", "mode": "loop", "motion": motion, "b_dir": b_dir, "start": 0})).unwrap();
            let its = items(&s, 0.0);
            for pre in ["ind_loop", "ind_phi", "ind_emf", "ind_cap0", "ind_g1_axes"] {
                assert!(vis(&its, pre) >= 1, "{motion}: {pre} invisible at t=0");
            }
            let (t0, end) = (o.data["motion_starts"].as_f64().unwrap(), o.data["motion_end"].as_f64().unwrap());
            // peak emf from the live readout agrees with the data
            let peak = o.data["emf_peak_v"].as_f64().unwrap();
            let mut best = 0.0f64;
            for k in 0..=200 {
                let tx = texts(&items(&s, t0 + (end - t0) * k as f64 / 200.0));
                let e = tx.iter().find(|t| t.starts_with("emf = -N dPhi/dt = ")).unwrap();
                let unit_v = if e.ends_with(" mV") { 1e-3 } else { 1.0 };
                best = best.max(num_after(e, "dPhi/dt = ").abs() * unit_v);
            }
            assert!((best - peak).abs() / peak < 0.02, "{motion}: live peak {best} vs {peak}");
            assert!(o.data["phases"].as_array().unwrap().iter().any(|p| p["current"] != "none"));
        }
    }
}

#[test]
fn lenz_direction_flips_with_the_field_and_the_motion() {
    let dir = |motion: &str, b_dir: &str| -> String {
        let mut s = session();
        let o = call(&mut s, "phys_induction", json!({"id": "ind", "motion": motion, "b_dir": b_dir, "start": 0})).unwrap();
        o.data["phases"].as_array().unwrap().iter().find(|p| p["current"] != "none").unwrap()["current"].as_str().unwrap().to_string()
    };
    assert_eq!(dir("pull_out", "out"), "counter-clockwise");
    assert_eq!(dir("pull_out", "in"), "clockwise");
    assert_eq!(dir("push_in", "out"), "clockwise");
    assert_eq!(dir("push_in", "in"), "counter-clockwise");
    assert_eq!(dir("magnet", "out"), "counter-clockwise"); // approaching first
}

#[test]
fn rc_and_lc_scenes() {
    let mut s = session();
    let o = call(&mut s, "phys_induction", json!({"id": "rc", "mode": "rc", "r": 2000, "c": 0.0005, "v0": 10, "start": 0})).unwrap();
    assert!((o.data["tau_s"].as_f64().unwrap() - 1.0).abs() < 1e-12);
    assert!((o.data["v_at_tau_v"].as_f64().unwrap() - 6.32120).abs() < 1e-4);
    let its = items(&s, 0.0);
    for pre in ["rc_res", "rc_bar", "rc_g1_axes", "rc_tau"] {
        assert!(vis(&its, pre) >= 1, "{pre}");
    }
    assert!(texts(&its).iter().any(|t| t == "tau = R C = 1 s"), "{:?}", texts(&its));
    let end = o.data["motion_end"].as_f64().unwrap();
    let tx = texts(&items(&s, end + 0.1));
    let vc = tx.iter().find(|t| t.starts_with("V_C = ") && t.ends_with(" V") && t.len() > 6).unwrap();
    assert!((num_after(vc, "V_C = ") - 10.0 * (1.0 - (-5.0f64).exp())).abs() < 0.02, "{vc}");
    let mut s = session();
    let o = call(&mut s, "phys_induction", json!({"id": "dc", "mode": "rc", "discharge": true, "start": 0})).unwrap();
    assert!((o.data["v_at_tau_fraction"].as_f64().unwrap() - 0.367879).abs() < 1e-5);
    let mut s = session();
    let o = call(&mut s, "phys_induction", json!({"id": "lc", "mode": "lc", "start": 0})).unwrap();
    assert_eq!(o.data["period_s"].as_f64().unwrap(), lc_period(0.01, 1e-6));
    let its = items(&s, 0.0);
    for pre in ["lc_coil", "lc_ue", "lc_ub", "lc_g1_axes"] {
        assert!(vis(&its, pre) >= 1, "{pre}");
    }
    assert!(texts(&its).iter().any(|t| t.starts_with("f = 1 / (2 pi sqrt(L C)) = ") && t.contains(" Hz, T = ") && t.ends_with(" s")));
}

#[test]
fn errors_duration_and_fade_out() {
    for bad in [json!({"mode": "x"}), json!({"b": 0}), json!({"turns": 0}), json!({"motion": "spin"}), json!({"b_dir": "up"}), json!({"duration": 0}), json!({"mode": "rc", "span": 50}), json!({"mode": "lc", "l": -1})] {
        assert!(call(&mut session(), "phys_induction", bad.clone()).is_err(), "{bad}");
    }
    let mut s = session();
    let o = call(&mut s, "phys_induction", json!({"id": "f", "start": 0, "duration": 4, "fade_out": true, "graphs": false, "size": [6, 3]})).unwrap();
    let (st, end) = (o.data["motion_starts"].as_f64().unwrap(), o.data["motion_end"].as_f64().unwrap());
    assert!((end - st - 4.0).abs() < 1e-2);
    assert!(o.data["fade_out_at"].as_f64().unwrap() > st);
}
