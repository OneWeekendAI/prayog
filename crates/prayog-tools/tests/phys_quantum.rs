//! `phys_quantum`: particle-in-a-box energies and probability, exact rectangular-barrier transmission, the spreading
//! Gaussian packet, hydrogen transitions, and the tool-level behaviour (lint clean, visible at t = 0).
use prayog_core::{frame, Scene};
use prayog_tools::physics::quantum::*;
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn rel(a: f64, b: f64) -> f64 {
    (a - b).abs() / b.abs()
}

// ---------------------------------------------------------------- (1) box energies

#[test]
fn electron_in_one_nm_box_has_e1_of_0_376_ev_and_levels_scale_as_n_squared() {
    let e1 = box_energy_ev(1, 1.0, M_ELECTRON);
    assert!(rel(e1, 0.376) < 0.005, "{e1}");
    for k in 2..=8u32 {
        let en = box_energy_ev(k, 1.0, M_ELECTRON);
        assert!(rel(en, (k * k) as f64 * e1) < 1e-12, "{k}: {en}");
    }
    // 1/L^2 and 1/m scaling
    assert!(rel(box_energy_ev(1, 2.0, M_ELECTRON), e1 / 4.0) < 1e-12);
    assert!(rel(box_energy_ev(1, 1.0, 4.0 * M_ELECTRON), e1 / 4.0) < 1e-12);
}

// ---------------------------------------------------------------- (2) box probability

#[test]
fn box_probability_integrates_to_one_and_has_n_minus_one_interior_nodes() {
    let l = 1.7;
    let steps = 20_000usize;
    for k in 1..=6u32 {
        let h = l / steps as f64;
        let mut sum = 0.0;
        for i in 0..steps {
            sum += box_density(k, l, (i as f64 + 0.5) * h) * h;
        }
        assert!((sum - 1.0).abs() < 0.01, "n={k}: {sum}");
        // nodes: sign changes of psi strictly inside the well
        let mut nodes = 0;
        let mut prev = box_psi(k, l, 0.5 * h);
        for i in 1..steps {
            let v = box_psi(k, l, (i as f64 + 0.5) * h);
            if v * prev < 0.0 {
                nodes += 1;
            }
            prev = v;
        }
        assert_eq!(nodes, k as usize - 1, "n={k}");
        // zero at both walls
        assert!(box_psi(k, l, 0.0).abs() < 1e-12 && box_psi(k, l, l).abs() < 1e-9);
    }
}

// ---------------------------------------------------------------- (3) barrier

#[test]
fn kappa_for_one_ev_below_the_barrier_is_5_12_per_nm() {
    let kap = kappa_per_nm(1.0, M_ELECTRON);
    assert!(rel(kap, 5.12) < 0.01, "{kap}");
}

#[test]
fn barrier_transmission_matches_the_known_formula_and_the_thick_estimate() {
    for (e, v0, a) in [(0.6, 1.0, 0.5), (1.0, 2.0, 0.3), (0.2, 1.0, 1.0), (4.0, 5.0, 0.8)] {
        // the known closed form, written out here with the test's own constants
        let hbar = 1.054_571_817e-34;
        let kap = (2.0 * 9.109_383_701_5e-31 * (v0 - e) * 1.602_176_634e-19_f64).sqrt() / hbar * 1e-9;
        let sh = (kap * a).sinh();
        let want = 1.0 / (1.0 + v0 * v0 * sh * sh / (4.0 * e * (v0 - e)));
        let t = barrier_transmission(e, v0, a, M_ELECTRON);
        assert!(rel(t, want) < 1e-6, "{e} {v0} {a}: {t} vs {want}");
        assert!(t > 0.0 && t < 1.0, "{t}");
        // the matching-condition solution gives the same T, and T + R = 1
        let bw = barrier_wave(e, v0, a, M_ELECTRON);
        assert!(rel(bw.transmission(), want) < 1e-6, "{} vs {want}", bw.transmission());
        assert!((bw.transmission() + bw.reflection() - 1.0).abs() < 1e-9);
        // psi is continuous at both edges
        for x in [0.0, a] {
            let (lo, hi) = (bw.psi(x - 1e-9), bw.psi(x + 1e-9));
            assert!((lo[0] - hi[0]).abs() < 1e-5 && (lo[1] - hi[1]).abs() < 1e-5, "x = {x}: {lo:?} {hi:?}");
        }
    }
    // thick barrier: T ~ exp(-2 kappa a) to within a couple of orders of magnitude, and the prefactor form is close
    let (e, v0, a) = (0.5, 1.0, 2.0);
    let t = barrier_transmission(e, v0, a, M_ELECTRON);
    let crude = (-2.0 * kappa_per_nm(v0 - e, M_ELECTRON) * a).exp();
    assert!(t / crude > 0.1 && t / crude < 10.0, "{t} vs {crude}");
    assert!(rel(barrier_transmission_thick(e, v0, a, M_ELECTRON), t) < 0.01);
    // thicker barrier, smaller T
    assert!(barrier_transmission(e, v0, 1.0, M_ELECTRON) > barrier_transmission(e, v0, 1.5, M_ELECTRON));
}

// ---------------------------------------------------------------- (4) packet

#[test]
fn packet_width_follows_the_formula_and_the_norm_is_conserved() {
    let s0 = 0.5;
    let hbar = 1.054_571_817e-34;
    for t_fs in [0.0, 2.0, 4.3, 10.0, 25.0] {
        let tau = hbar * t_fs * 1e-15 / (2.0 * M_ELECTRON * (s0 * 1e-9) * (s0 * 1e-9));
        let want = s0 * (1.0 + tau * tau).sqrt();
        let got = packet_sigma(s0, t_fs, M_ELECTRON);
        assert!(rel(got, want) < 1e-6, "{t_fs}: {got} vs {want}");
        // numerical integrals of the density: norm 1, and the measured standard deviation is sigma(t)
        let (x0, v) = (-3.0, 0.2);
        let (lo, hi, steps) = (x0 - 60.0, x0 + v * 25.0 + 60.0, 60_000usize);
        let h = (hi - lo) / steps as f64;
        let (mut norm, mut mean, mut m2) = (0.0, 0.0, 0.0);
        for i in 0..steps {
            let x = lo + (i as f64 + 0.5) * h;
            let p = packet_density(x, x0, v, s0, t_fs, M_ELECTRON) * h;
            norm += p;
            mean += x * p;
            m2 += x * x * p;
        }
        assert!((norm - 1.0).abs() < 1e-3, "{t_fs}: norm {norm}");
        assert!((mean - (x0 + v * t_fs)).abs() < 1e-3);
        assert!(rel((m2 - mean * mean).sqrt(), got) < 1e-3, "{t_fs}");
    }
    // width at t = 0 is sigma0 and at the spreading time is sqrt 2 sigma0
    assert!(rel(packet_sigma(s0, 0.0, M_ELECTRON), s0) < 1e-12);
    let ts = packet_time_scale_fs(s0, M_ELECTRON);
    assert!(rel(packet_sigma(s0, ts, M_ELECTRON), s0 * 2f64.sqrt()) < 1e-9);
}

// ---------------------------------------------------------------- (5) hydrogen

#[test]
fn hydrogen_three_to_two_is_1_89_ev_and_656_nm() {
    let de = hydrogen_photon_ev(3, 2);
    assert!(rel(de, 1.89) < 0.005, "{de}");
    let lam = photon_wavelength_nm(de);
    assert!(rel(lam, 656.0) < 0.01, "{lam}");
    assert!((hydrogen_energy(1) + 13.6).abs() < 1e-12);
    assert!(rel(hydrogen_energy(4), -13.6 / 16.0) < 1e-12);
    // absorption gives the same photon
    assert!((hydrogen_photon_ev(2, 3) - de).abs() < 1e-12);
}

// ---------------------------------------------------------------- (6) scenes

fn session() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", json!({"x_min": 0, "x_max": 16, "y_min": 0, "y_max": 9, "ground": false, "start": 0})).unwrap();
    s
}
fn items(s: &Session, t: f64) -> Vec<Value> {
    let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
    assert!(sc.validate().is_empty(), "{:?}", sc.validate());
    frame(&sc, t).into_iter().map(|i| serde_json::to_value(i).unwrap()).collect()
}
fn run(s: &mut Session, args: Value) -> Outcome {
    call(s, "phys_quantum", args).unwrap_or_else(|e| panic!("phys_quantum failed: {e}"))
}
fn lint_issues(s: &mut Session) -> Vec<Value> {
    let l = call(s, "lint_scene", json!({})).unwrap();
    l.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default()
}
fn visible(its: &[Value], id: &str) -> bool {
    its.iter().any(|i| i["id"].as_str() == Some(id) && i["opacity"].as_f64().unwrap_or(0.0) > 0.01)
}

#[test]
fn every_mode_lints_clean_and_is_visible_at_t0() {
    let cases = [
        (json!({"id": "q", "mode": "box", "width": 1, "n_levels": 4, "show": ["levels", "labels", "density", "psi", "readout"], "start": 0}), vec!["q_lv1", "q_lv4", "q_lbl1", "q_d1", "q_d4", "q_f2", "q_read", "q_wall_l"]),
        (json!({"id": "q", "mode": "box", "n_levels": 8, "start": 0}), vec!["q_lv8", "q_d8"]),
        (json!({"id": "q", "mode": "barrier", "v0": 1, "energy": 0.6, "barrier_width": 0.5, "start": 0}), vec!["q_barrier", "q_pot", "q_wl", "q_wm", "q_wr", "q_read", "q_e_line", "q_v_lbl"]),
        (json!({"id": "q", "mode": "packet", "sigma0": 0.5, "start": 0}), vec!["q_now", "q_ghost", "q_s_lo", "q_read", "q_axis"]),
        (json!({"id": "q", "mode": "hydrogen", "n_from": 3, "n_to": 2, "start": 0}), vec!["q_lv1", "q_lbl2", "q_arrow", "q_dot", "q_read", "q_cont"]),
        (json!({"id": "q", "mode": "hydrogen", "n_from": 2, "n_to": 6, "n_levels": 6, "start": 0}), vec!["q_arrow", "q_lv6"]),
    ];
    for (args, must) in cases {
        let mut s = session();
        run(&mut s, args.clone());
        let its = items(&s, 0.0);
        for id in must {
            assert!(visible(&its, id), "`{id}` invisible at t=0: {args}");
        }
        let iss = lint_issues(&mut s);
        assert!(iss.is_empty(), "{args}: {iss:#?}");
    }
}

#[test]
fn box_curves_build_up_and_barrier_wave_oscillates() {
    let mut s = session();
    run(&mut s, json!({"id": "q", "mode": "box", "n_levels": 3, "duration": 8, "start": 0}));
    let ys = |t: f64| -> Vec<f64> {
        items(&s, t).iter().filter(|i| i["id"].as_str() == Some("q_d2")).flat_map(|i| i["points"].as_array().cloned().unwrap_or_default()).filter_map(|p| p[1].as_f64()).collect()
    };
    let spread = |v: &[f64]| v.iter().cloned().fold(f64::MIN, f64::max) - v.iter().cloned().fold(f64::MAX, f64::min);
    let (a, b) = (ys(0.0), ys(7.0));
    if !a.is_empty() && !b.is_empty() {
        assert!(spread(&b) > spread(&a) + 1.0, "curve must rise from its level line: {} then {}", spread(&a), spread(&b));
    }
    let mut s2 = session();
    run(&mut s2, json!({"id": "q", "mode": "barrier", "duration": 8, "start": 0}));
    let snap = |t: f64| -> Vec<f64> { items(&s2, t).iter().filter(|i| i["id"].as_str() == Some("q_wl")).flat_map(|i| i["points"].as_array().cloned().unwrap_or_default()).filter_map(|p| p[1].as_f64()).collect() };
    let (p1, p2) = (snap(3.0), snap(3.3));
    assert!(!p1.is_empty());
    assert!(p1.iter().zip(&p2).any(|(x, y)| (x - y).abs() > 1.0), "the wave must move");
}

#[test]
fn packet_density_widens_over_time() {
    let mut s = session();
    let o = run(&mut s, json!({"id": "q", "mode": "packet", "duration": 8, "start": 0}));
    assert!(rel(o.data["width_growth"].as_f64().unwrap(), 10f64.sqrt()) < 1e-6);
    let peak = |t: f64| -> f64 {
        let its = items(&s, t);
        let v: Vec<f64> = its.iter().filter(|i| i["id"].as_str() == Some("q_now")).flat_map(|i| i["points"].as_array().cloned().unwrap_or_default()).filter_map(|p| p[1].as_f64()).collect();
        v.iter().cloned().fold(f64::MIN, f64::max) - v.iter().cloned().fold(f64::MAX, f64::min)
    };
    let (p0, p1) = (peak(0.9), peak(8.0));
    if p0 > 0.0 {
        assert!(p1 < 0.6 * p0, "peak must fall as the packet spreads: {p0} -> {p1}");
    }
}

#[test]
fn tool_reports_numbers_and_bad_input_errors() {
    let mut s = session();
    let o = run(&mut s, json!({"id": "q", "mode": "box", "n_levels": 3, "fade_out": true, "duration": 5, "start": 0}));
    assert!(rel(o.data["e1_ev"].as_f64().unwrap(), 0.376) < 0.005);
    assert!(o.data["fade_out_at"].as_f64().unwrap() > 3.0);
    let mut s = session();
    let o = run(&mut s, json!({"id": "q", "mode": "barrier", "start": 0}));
    let t = o.data["transmission"].as_f64().unwrap();
    assert!(t > 0.0 && t < 1.0);
    let mut s = session();
    let o = run(&mut s, json!({"id": "q", "mode": "hydrogen", "start": 0}));
    assert!(rel(o.data["photon_ev"].as_f64().unwrap(), 1.89) < 0.005);
    assert!(rel(o.data["wavelength_nm"].as_f64().unwrap(), 656.0) < 0.01);
    for bad in [
        json!({"mode": "nope"}),
        json!({"mode": "box", "show": ["wave"]}),
        json!({"mode": "box", "n_levels": 9}),
        json!({"mode": "box", "levels": [5], "n_levels": 3}),
        json!({"mode": "box", "v0": 1}),
        json!({"mode": "barrier", "energy": 2, "v0": 1}),
        json!({"mode": "barrier", "width": 1}),
        json!({"mode": "packet", "sigma0": 0}),
        json!({"mode": "hydrogen", "n_from": 2, "n_to": 2}),
        json!({"mode": "hydrogen", "mass": 2}),
        json!({"size": 1, "rect": [0, 0, 5, 5]}),
        json!({"color": "nope"}),
        json!({"duration": 0}),
    ] {
        assert!(call(&mut session(), "phys_quantum", bad.clone()).is_err(), "{bad}");
    }
}

/// The transition label of a short arrow (3 -> 2, the Balmer red line) used to sit at the arrow's midpoint, between two
/// crowded level lines, so a line struck through the text. It now sits below both levels.
#[test]
fn short_transition_label_is_not_struck_by_a_level_line() {
    let mut s = session();
    run(&mut s, json!({"id": "q", "mode": "hydrogen", "n_from": 3, "n_to": 2, "start": 0}));
    let num = |v: &Value| -> f64 { prayog_core::expr::Expr::parse(&v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string())).unwrap().eval(&[]).unwrap() };
    let find = |id: &str| s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == id).unwrap_or_else(|| panic!("no {id}")).clone();
    let lbl_y = num(&find("q_arrow_lbl")["at"][1]);
    let (y3, y2) = (num(&find("q_lv3")["from"][1]), num(&find("q_lv2")["from"][1]));
    assert!(lbl_y < y3.min(y2), "label y {lbl_y} must be below both levels ({y3}, {y2}), not between them");
}
