//! `phys_orbit` gravitation modes: vis-viva, escape speed, hyperbola v_inf, e = 0.97 Kepler accuracy, two-body CM / momentum /
//! a1:a2 ratio, defaults unchanged, error cases, scenes validate and lint clean in both looks.
use prayog_core::Scene;
use prayog_tools::physics::gravity as g;
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};
use std::f64::consts::PI;

fn session(style: &str) -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", json!({"x_min": 0, "x_max": 16, "y_min": 0, "y_max": 9, "ground": false, "style": style, "start": 0})).unwrap();
    s
}
fn run(args: Value) -> Outcome {
    call(&mut session("2.5d"), "phys_orbit", args.clone()).unwrap_or_else(|e| panic!("{args}: {e}"))
}
fn f(o: &Outcome, key: &str) -> f64 {
    o.data[key].as_f64().unwrap_or_else(|| panic!("data.{key} missing: {}", o.data))
}
fn rel(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol * b.abs().max(1e-12), "{a} vs {b}");
}

#[test]
fn vis_viva_gives_both_apsis_speeds_and_conserves_l() {
    let (gm, a, e) = (4.0 * PI * PI, 3.0, 0.6);
    let (rp, ra) = g::peri_aph(a, e);
    rel(rp, 1.2, 1e-12);
    rel(ra, 4.8, 1e-12);
    let (vp, va) = g::peri_aph_speeds(a, e, gm);
    rel(vp * vp, gm * (2.0 / rp - 1.0 / a), 1e-12);
    rel(vp * rp, va * ra, 1e-12);
    // circular orbit: vis-viva at r = a is v_circ
    rel(g::vis_viva(gm, 2.0, 2.0), g::v_circ(gm, 2.0), 1e-12);
    let o = run(json!({"a": 3, "e": 0.6, "start": 0}));
    rel(f(&o, "speed_perihelion"), vp, 1e-5);
    rel(f(&o, "l_peri"), f(&o, "l_aph"), 1e-5);
    rel(f(&o, "t2_over_a3"), f(&o, "kepler_constant"), 1e-3);
}

#[test]
fn escape_speed_ratio_energy_sign_and_orbit_type() {
    let (gm, r0) = (4.0 * PI * PI, 2.0);
    rel(g::v_esc(gm, r0), (2.0 * gm / r0).sqrt(), 1e-12);
    rel(g::v_esc(gm, r0) / g::v_circ(gm, r0), 2f64.sqrt(), 1e-12);
    for (fr, kind, sign) in [(0.8, "ellipse", -1.0), (1.0, "parabola", 0.0), (1.3, "hyperbola", 1.0)] {
        let o = run(json!({"mode": "escape", "r0": r0, "f": fr, "start": 0}));
        assert_eq!(o.data["orbit_type"], kind, "f = {fr}");
        let (ve, vc) = (f(&o, "v_esc"), f(&o, "v_circ"));
        rel(ve, g::v_esc(gm, r0), 1e-5);
        rel(vc, g::v_circ(gm, r0), 1e-5);
        rel(f(&o, "ratio_vesc_vcirc"), 2f64.sqrt(), 1e-5);
        let e = f(&o, "energy");
        assert!((e - (0.5 * (fr * ve).powi(2) - gm / r0)).abs() < 1e-5 * gm / r0, "E {e}");
        assert_eq!(f(&o, "energy_sign"), sign);
    }
    assert_eq!(run(json!({"mode": "escape", "f": 1.0 / 2f64.sqrt(), "start": 0})).data["orbit_type"], "circle");
}

#[test]
fn hyperbola_v_inf_is_sqrt_v2_minus_vesc2() {
    let (gm, r0, fr) = (4.0 * PI * PI, 2.0, 1.5);
    let o = run(json!({"mode": "escape", "r0": r0, "f": fr, "start": 0}));
    let ve = g::v_esc(gm, r0);
    let v = fr * ve;
    rel(f(&o, "v_inf"), (v * v - ve * ve).sqrt(), 1e-5);
    // energy at infinity: v_inf^2 / 2 = E
    rel(0.5 * f(&o, "v_inf").powi(2), f(&o, "energy"), 1e-4);
    // given as an absolute `v` it agrees
    let o2 = run(json!({"mode": "escape", "r0": r0, "v": v, "start": 0}));
    rel(f(&o2, "v_inf"), f(&o, "v_inf"), 1e-6);
    assert_eq!(run(json!({"mode": "escape", "f": 0.7, "start": 0})).data["v_inf"], 0.0);
}

#[test]
fn launch_conic_matches_energy_and_angular_momentum() {
    let (gm, r0) = (4.0 * PI * PI, 2.0);
    for fr in [0.6, 0.9, 1.0, 1.4] {
        let v = fr * g::v_esc(gm, r0);
        let (p, k) = g::launch_conic(gm, r0, v);
        rel(g::conic_r(p, k, 0.0), r0, 1e-12);
        // E = GM (e^2 - 1) / (2 p)
        rel(g::specific_energy(gm, r0, v), gm * (k * k - 1.0) / (2.0 * p), 1e-9);
    }
    // the RK4 trace of the bound launch closes after a period
    let v = 0.8 * g::v_esc(gm, r0);
    let tr = g::launch_trace(gm, r0, v, 50.0);
    let (p, k) = g::launch_conic(gm, r0, v);
    let t_end = tr.last().unwrap().0;
    rel(t_end, g::period(p / (1.0 - k * k), gm), 2e-3);
}

#[test]
fn two_body_momentum_zero_cm_fixed_and_axis_ratio() {
    let o = run(json!({"mode": "two_body", "a": 4, "e": 0.6, "m1": 3, "m2": 1, "start": 0}));
    rel(f(&o, "a1") + f(&o, "a2"), 4.0, 1e-6);
    rel(f(&o, "a1") / f(&o, "a2"), 1.0 / 3.0, 1e-5);
    rel(f(&o, "m1_a1"), f(&o, "m2_a2"), 1e-5);
    assert_eq!(f(&o, "vcm"), 0.0);
    assert!(f(&o, "max_momentum") < 1e-12, "{}", f(&o, "max_momentum"));
    assert!(f(&o, "max_cm_offset") < 1e-12);
    // period uses the total mass: T = 2 pi sqrt(a^3 / (G (M1 + M2)))
    let gg: f64 = 2.5;
    let o = run(json!({"mode": "two_body", "a": 3, "e": 0.3, "m1": 3, "m2": 1, "g": gg, "start": 0}));
    rel(f(&o, "period"), 2.0 * PI * (27.0 / (gg * 4.0)).sqrt(), 1e-6);
    // the scene's CM stays at the marker: M1 r1 + M2 r2 = 0 for any E, evaluated from the stored expressions
    let mut s = session("2.5d");
    let o = call(&mut s, "phys_orbit", json!({"mode": "two_body", "a": 4, "e": 0.6, "m1": 3, "m2": 1, "start": 0})).unwrap();
    let cm = o.data["cm"].as_array().unwrap();
    let (cx, cy) = (cm[0].as_f64().unwrap(), cm[1].as_f64().unwrap());
    for ev in [0.4, 1.7, 3.0, 5.2] {
        let get = |k: &str| prayog_core::expr::Expr::parse(o.data[k].as_str().unwrap()).unwrap().eval(&[("orbit_E", ev)]).unwrap();
        let (mx, my) = ((3.0 * (get("x1_expr") - cx) + (get("x2_expr") - cx)) / 4.0, (3.0 * (get("y1_expr") - cy) + (get("y2_expr") - cy)) / 4.0);
        assert!(mx.abs() < 1e-9 && my.abs() < 1e-9, "{mx} {my}");
    }
    let sc = s.scene()["objects"].as_array().unwrap().iter().find(|x| x["id"] == "orbit_cm").unwrap().clone();
    assert!((sc["x"].as_str().unwrap().parse::<f64>().unwrap() - cx).abs() < 1e-5);
}

#[test]
fn e_097_period_and_energy_are_accurate() {
    let (a, e) = (3.0, 0.97);
    let o = run(json!({"a": a, "e": e, "orbits": 1, "start": 0}));
    let t = 2.0 * PI * (a * a * a / (4.0 * PI * PI)).sqrt();
    rel(f(&o, "period"), t, 1e-3);
    assert!(f(&o, "energy_drift") < 1e-4, "drift {}", f(&o, "energy_drift"));
    assert!(f(&o, "angular_momentum_drift") < 1e-6);
    rel(f(&o, "perihelion"), a * 0.03, 1e-9);
    rel(f(&o, "speed_aphelion") * f(&o, "aphelion"), f(&o, "speed_perihelion") * f(&o, "perihelion"), 1e-5);
}

#[test]
fn defaults_unchanged_kepler() {
    let o = run(json!({"a": 3, "e": 0.5, "orbits": 1, "start": 0}));
    assert_eq!(o.data["mode"], "kepler");
    rel(f(&o, "period"), 3f64.powf(1.5), 1e-3);
    assert!(f(&o, "energy_drift") < 1e-6);
    let explicit = run(json!({"mode": "kepler", "a": 3, "e": 0.5, "orbits": 1, "start": 0}));
    assert_eq!(o.data["period"], explicit.data["period"]);
    assert_eq!(o.data["keyframes"], explicit.data["keyframes"]);
}

#[test]
fn error_cases() {
    let mut s = session("2.5d");
    for args in [
        json!({"mode": "escape", "v": 0}),
        json!({"mode": "escape", "v": -1}),
        json!({"mode": "escape", "f": 0}),
        json!({"mode": "escape"}),
        json!({"mode": "escape", "f": 1, "v": 3}),
        json!({"mode": "two_body", "a": 4, "e": 0.5, "m1": 0, "m2": 1}),
        json!({"mode": "two_body", "a": 4, "e": 0.5, "m1": 1, "m2": -2}),
        json!({"mode": "two_body", "a": 4, "e": 1.0, "m1": 1, "m2": 1}),
        json!({"mode": "two_body", "a": 4, "e": 0.5, "m1": 1}),
        json!({"a": 3, "e": 1.0}),
        json!({"a": 3, "e": 0.98}),
        json!({"e": 0.5}),
        json!({"mode": "warp", "a": 3, "e": 0.5}),
    ] {
        assert!(call(&mut s, "phys_orbit", args.clone()).is_err(), "{args}");
    }
}

#[test]
fn scenes_validate_lint_clean_in_both_looks() {
    for style in ["2.5d", "flat"] {
        for args in [
            json!({"a": 4, "e": 0.5, "orbits": 1, "wedges": 2, "start": 0, "hide_axes": true}),
            json!({"a": 4, "e": 0.95, "orbits": 1, "start": 0, "hide_axes": true, "marks": true}),
            json!({"mode": "escape", "f": 1.0, "ghosts": true, "start": 0, "hide_axes": true}),
            json!({"mode": "escape", "f": 0.7, "start": 0, "hide_axes": true}),
            json!({"mode": "escape", "f": 1.5, "start": 0, "hide_axes": true, "fade_out": true}),
            json!({"mode": "two_body", "a": 4, "e": 0.6, "m1": 3, "m2": 1, "start": 0, "hide_axes": true}),
        ] {
            let mut s = session(style);
            let mut a = args.clone();
            a["style"] = json!(style);
            call(&mut s, "phys_orbit", a).unwrap_or_else(|e| panic!("{style} {args}: {e}"));
            let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
            assert!(sc.validate().is_empty(), "{:?}", sc.validate());
            let lint = call(&mut s, "lint_scene", json!({})).unwrap();
            let iss = lint.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
            assert!(iss.is_empty(), "{style} {args}: {iss:#?}");
        }
    }
}

#[test]
fn text_anchors_stay_inside_the_world_rect() {
    for args in [
        json!({"a": 6, "e": 0.95, "orbits": 1, "marks": true, "start": 0, "hide_axes": true}),
        json!({"a": 4, "e": 0.5, "start": 0, "hide_axes": true}),
        json!({"mode": "escape", "f": 1.0, "ghosts": true, "start": 0, "hide_axes": true}),
        json!({"mode": "two_body", "a": 4, "e": 0.6, "m1": 3, "m2": 1, "start": 0, "hide_axes": true}),
    ] {
        let mut s = session("2.5d");
        call(&mut s, "phys_orbit", args.clone()).unwrap();
        for o in s.scene()["objects"].as_array().unwrap() {
            if o["type"] != "text" || o["on"] != "world" || !o["id"].as_str().unwrap().starts_with("orbit") {
                continue;
            }
            let at: Vec<f64> = o["at"].as_array().unwrap().iter().filter_map(|v| v.as_str().map_or_else(|| v.as_f64(), |t| t.parse().ok())).collect();
            if at.len() < 2 {
                continue; // follows a tracker (a moving label)
            }
            assert!(at[0] > 0.0 && at[0] < 16.0 && at[1] > 0.0 && at[1] < 9.0, "{} at {at:?} in {args}", o["id"]);
            // the label's extent too (centre / left / right alignment, ~0.6 em per char at size px, ~100 px per metre is a floor)
            let wpx = o["text"].as_str().unwrap().chars().count() as f64 * 0.6 * o["size"].as_f64().unwrap() / 100.0;
            let (lo, hi) = match o["align"].as_str().unwrap() { "left" => (at[0], at[0] + wpx), "right" => (at[0] - wpx, at[0]), _ => (at[0] - wpx / 2.0, at[0] + wpx / 2.0) };
            assert!(lo >= 0.0 && hi <= 16.0, "{} spans {lo}..{hi} in {args}", o["id"]);
        }
    }
}
