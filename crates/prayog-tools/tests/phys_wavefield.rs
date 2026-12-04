//! `phys_wavefield`: double-slit fringe spacing lambda L / d, symmetry and central maximum, two-source
//! constructive / destructive interference, and the tool-level behaviour (lint clean, visible at t = 0).
use prayog_core::{frame, Scene};
use prayog_tools::physics::wavefield::*;
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn double_slit(lambda: f64, d: f64, a: f64) -> SlitSetup {
    SlitSetup { x0: 0.0, centres: slit_centres(2, d, 0.0), width: a, lambda }
}

#[test]
fn double_slit_fringe_spacing_is_lambda_l_over_d() {
    // far field: slits 40 apart and 2 wide, lambda 1, screen 4000 away -> spacing 100
    let (lam, d, l) = (1.0, 40.0, 4000.0);
    let s = double_slit(lam, d, 2.0);
    let max = fringe_positions(&screen_intensity(&s, l, -620.0, 620.0, 2481));
    assert!(max.len() >= 11, "{max:?}");
    let want = fringe_spacing(lam, l, d);
    assert!((want - 100.0).abs() < 1e-9);
    for w in max.windows(2) {
        let sp = w[1] - w[0];
        assert!((sp - want).abs() / want < 0.03, "spacing {sp} vs {want}: {max:?}");
    }
    // a different geometry: lambda 0.5, d 20, L 3000 -> 75
    let s = double_slit(0.5, 20.0, 0.4);
    let max = fringe_positions(&screen_intensity(&s, 3000.0, -300.0, 300.0, 2401));
    let sp = (max[max.len() - 1] - max[0]) / (max.len() - 1) as f64;
    assert!((sp - 75.0).abs() / 75.0 < 0.03, "{sp}");
}

#[test]
fn central_maximum_beats_first_minimum_and_pattern_is_symmetric() {
    let (lam, d, l) = (1.0, 10.0, 1000.0);
    let s = double_slit(lam, d, 1.0);
    let at = |y: f64| intensity(slit_phasor(&s, [l, y]));
    // first minimum at y = lambda L / (2 d) = 50
    let first_min = at(50.0);
    assert!(at(0.0) > 20.0 * first_min, "{} vs {first_min}", at(0.0));
    let max = fringe_positions(&screen_intensity(&s, l, -450.0, 450.0, 1801));
    assert!(max.iter().any(|y| y.abs() < 1.0), "central fringe on the axis: {max:?}");
    for y in [3.0, 17.0, 50.0, 133.0, 260.0] {
        let (p, m) = (at(y), at(-y));
        assert!((p - m).abs() <= 1e-9 * p.max(m), "{y}: {p} vs {m}");
    }
    // a single slit: bright centre, first diffraction minimum at lambda L / a
    let one = SlitSetup { x0: 0.0, centres: slit_centres(1, 0.0, 0.0), width: 10.0, lambda: 1.0 };
    let (c, mn) = (intensity(slit_phasor(&one, [1000.0, 0.0])), intensity(slit_phasor(&one, [1000.0, 100.0])));
    assert!(c > 50.0 * mn, "{c} vs {mn}");
}

#[test]
fn two_in_phase_sources_add_on_the_bisector_and_cancel_at_half_a_wavelength() {
    let lam = 2.0;
    let one = [PointSource { x: -3.0, y: 0.0, amp: 1.0, phase: 0.0 }];
    let two = [one[0], PointSource { x: 3.0, y: 0.0, amp: 1.0, phase: 0.0 }];
    // perpendicular bisector x = 0: equal paths, so the amplitude is twice a single source's (no decay)
    for y in [0.0, 1.7, 5.0, 11.0] {
        let a1 = amplitude(sources_phasor(&one, lam, false, [0.0, y]));
        let a2 = amplitude(sources_phasor(&two, lam, false, [0.0, y]));
        assert!((a2 - 2.0 * a1).abs() < 1e-9, "{y}: {a2} vs {a1}");
        // with decay the two equal paths still double the single-source amplitude
        let d1 = amplitude(sources_phasor(&one, lam, true, [0.0, y]));
        let d2 = amplitude(sources_phasor(&two, lam, true, [0.0, y]));
        assert!((d2 - 2.0 * d1).abs() < 1e-9);
    }
    // on the axis beyond both sources at x = 3 + r: path difference 6 = 3 lambda -> still constructive; shift the
    // point so the difference is lambda / 2: sources 2.5 apart is not what we have, so use a closer pair
    let pair = [PointSource { x: 0.0, y: 0.0, amp: 1.0, phase: 0.0 }, PointSource { x: lam / 2.0, y: 0.0, amp: 1.0, phase: 0.0 }];
    let beyond = amplitude(sources_phasor(&pair, lam, false, [20.0, 0.0]));
    assert!(beyond < 1e-9, "path difference lambda/2 on the axis must cancel: {beyond}");
    // 180 degrees out of phase swaps the two cases
    let anti = [PointSource { phase: std::f64::consts::PI, ..one[0] }, PointSource { x: 3.0, y: 0.0, amp: 1.0, phase: 0.0 }];
    assert!(amplitude(sources_phasor(&anti, lam, false, [0.0, 4.0])) < 1e-9);
}

#[test]
fn plane_wave_has_unit_amplitude_and_travels_at_lambda_over_period() {
    let p = plane_phasor(1.0, 2.0, 0.0, [0.7, 3.0]);
    assert!((amplitude(p) - 1.0).abs() < 1e-12);
    // crest at x = 0 at t = 0 moves to x = lambda/4 when wt = pi/2 (displacement = cos(kx - wt))
    let at = |x: f64, th: f64| displacement(plane_phasor(1.0, 2.0, 0.0, [x, 0.0]), th).abs();
    assert!(at(0.0, 0.0) > 0.999 && at(0.5, std::f64::consts::FRAC_PI_2) > 0.999);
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
fn run(s: &mut Session, args: Value) -> Outcome {
    call(s, "phys_wavefield", args).unwrap_or_else(|e| panic!("phys_wavefield failed: {e}"))
}
fn lint_issues(s: &mut Session) -> Vec<Value> {
    let l = call(s, "lint_scene", json!({})).unwrap();
    l.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default()
}
fn cell_opacity_at(s: &Session, t: f64) -> Vec<f64> {
    items(s, t).iter().filter(|i| i["id"].as_str().unwrap_or("").starts_with("wf_c") && i["id"] != "wf_cells").map(|i| i["opacity"].as_f64().unwrap_or(0.0)).collect()
}

#[test]
fn every_mode_lints_clean_and_is_visible_at_t0() {
    let cases = [
        json!({"id": "wf", "mode": "slits", "n_slits": 2, "slit_width": 0.4, "slit_separation": 2, "wavelength": 0.6, "grid": [24, 16], "start": 0}),
        json!({"id": "wf", "mode": "sources", "sources": [{"x": -1, "y": 0}, {"x": 1, "y": 0, "phase": 90}], "decay": true, "grid": [24, 16], "start": 0}),
        json!({"id": "wf", "mode": "plane", "angle": 30, "grid": [24, 16], "start": 0}),
        json!({"id": "wf", "mode": "slits", "intensity": true, "grid": [24, 16], "start": 0}),
    ];
    for args in cases {
        let mut s = session();
        let o = run(&mut s, args.clone());
        assert!(o.created.len() > 380, "{}", o.created.len());
        let its = items(&s, 0.0);
        // a polygon yields a fill path and an outline path, both carrying its id
        let ids = |vis_only: bool| -> std::collections::HashSet<String> {
            its.iter().filter(|i| i["id"].as_str().unwrap_or("").starts_with("wf_c") && i["id"] != "wf_cells" && (!vis_only || i["opacity"].as_f64().unwrap_or(0.0) > 0.01)).map(|i| i["id"].as_str().unwrap().to_string()).collect()
        };
        assert_eq!(ids(false).len(), 24 * 16, "{args}");
        assert!(ids(true).len() > 320, "cells visible at t=0 (a few sit at the negative extreme, opacity 0 over the negative base): {args}");
        let iss = lint_issues(&mut s);
        assert!(iss.is_empty(), "{args}: {iss:#?}");
    }
}

#[test]
fn default_grid_is_sixty_columns_and_the_pattern_animates() {
    let mut s = session();
    let o = run(&mut s, json!({"id": "wf", "mode": "plane", "wavelength": 4, "duration": 4, "start": 0}));
    assert_eq!(o.data["grid"][0], json!(60));
    assert!(o.data["n_cells"].as_u64().unwrap() <= 4800);
    let (a, b) = (cell_opacity_at(&s, 1.0), cell_opacity_at(&s, 1.4));
    assert!(a.iter().zip(&b).any(|(p, q)| (p - q).abs() > 0.05), "the colours must change with time");
    // a plane wave: every cell swings across the whole colour range over a period
    let tmax = a.iter().cloned().fold(0.0, f64::max);
    assert!(tmax > 0.0 && tmax <= 1.0 + 1e-9);
    // static intensity map: nothing changes with time
    let mut s2 = session();
    run(&mut s2, json!({"id": "wf", "mode": "slits", "intensity": true, "grid": [30, 20], "start": 0}));
    assert_eq!(cell_opacity_at(&s2, 1.5), cell_opacity_at(&s2, 4.0));
}

#[test]
fn slits_report_theory_fringes_and_bad_input_errors() {
    let mut s = session();
    let o = run(&mut s, json!({"id": "wf", "mode": "slits", "n_slits": 2, "slit_width": 0.3, "slit_separation": 1.5, "wavelength": 0.5, "grid": [30, 20], "duration": 3, "fade_out": true, "start": 0}));
    let sp = o.data["fringe_spacing"].as_f64().unwrap();
    let l = o.data["screen_distance"].as_f64().unwrap();
    assert!((sp - 0.5 * l / 1.5).abs() < 1e-5);
    assert!(o.data["fringe_positions"].as_array().unwrap().len() >= 3);
    assert!(o.data["fade_out_at"].as_f64().unwrap() > 2.0);
    for bad in [
        json!({"mode": "nope"}),
        json!({"mode": "slits", "n_slits": 7}),
        json!({"mode": "slits", "slit_width": 2, "slit_separation": 1}),
        json!({"mode": "plane", "sources": [{"x": 0, "y": 0}]}),
        json!({"mode": "sources", "sources": []}),
        json!({"mode": "sources", "sources": [{"x": 99, "y": 0}]}),
        json!({"grid": [500, 500]}),
        json!({"color": "red"}),
        json!({"intensity": true, "time_range": [0, 1]}),
        json!({"duration": 0}),
    ] {
        assert!(call(&mut session(), "phys_wavefield", bad.clone()).is_err(), "{bad}");
    }
}
