//! `phys_relativity`: gamma, time dilation, length contraction, velocity addition (never above c), energies, errors, lint in
//! both looks and the cards.
use prayog_core::Scene;
use prayog_tools::physics::relativity as rel;
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn session(style: &str) -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", json!({"x_min": 0, "x_max": 20, "y_min": 0, "y_max": 9, "style": style, "start": 0})).unwrap();
    s
}
fn run(s: &mut Session, args: Value) -> Outcome {
    call(s, "phys_relativity", args.clone()).unwrap_or_else(|e| panic!("phys_relativity {args} failed: {e}"))
}
fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol * (1.0 + b.abs()), "{a} vs {b}");
}
fn f(o: &Outcome, key: &str) -> f64 {
    o.data[key].as_f64().unwrap_or_else(|| panic!("data.{key} missing: {}", o.data))
}
fn texts(s: &Session) -> Vec<String> {
    s.scene()["objects"].as_array().unwrap().iter().filter_map(|o| o["text"].as_str().map(String::from)).collect()
}

#[test]
fn gamma_landmarks() {
    near(f(&run(&mut session("2.5d"), json!({"mode": "gamma", "beta": 0.6})), "gamma"), 1.25, 1e-12);
    near(f(&run(&mut session("2.5d"), json!({"mode": "gamma", "beta": 0.8})), "gamma"), 5.0 / 3.0, 1e-12);
    near(f(&run(&mut session("2.5d"), json!({"mode": "gamma", "beta": 0.0})), "gamma"), 1.0, 1e-12);
    near(rel::lorentz_gamma(0.99), 7.0888, 1e-4);
    let o = run(&mut session("2.5d"), json!({"mode": "gamma", "beta": 0.8}));
    near(f(&o, "rate"), 0.6, 1e-12);
}

#[test]
fn light_clock_dilation_and_triangle() {
    // 1 ns rest tick: L = c dt0 / 2 = 14.99 cm; at 0.6c the tick is 1.25 ns
    let o = run(&mut session("2.5d"), json!({"mode": "light_clock", "beta": 0.6, "tick": 1}));
    near(f(&o, "dt_ns"), 1.25, 1e-12);
    near(f(&o, "dt0_ns"), 1.0, 1e-12);
    near(f(&o, "clock_length_m"), 299_792_458.0 * 1e-9 / 2.0, 1e-12);
    // the zig-zag: (c dt / 2)^2 = (c dt0 / 2)^2 + (v dt / 2)^2, i.e. the half run is beta gamma L and run = 2 beta gamma L
    let (l, run_m) = (f(&o, "clock_length_m"), f(&o, "run_m"));
    near(run_m, 2.0 * 0.6 * 1.25 * l, 1e-12);
    let hyp = 1.25 * l; // c dt / 2
    near(hyp * hyp, l * l + (run_m / 2.0).powi(2), 1e-12);
    // 0.8c, 3 ns: dt = 5 ns
    let o = run(&mut session("2.5d"), json!({"mode": "light_clock", "beta": 0.8, "tick": 3}));
    near(f(&o, "dt_ns"), 5.0, 1e-12);
}

#[test]
fn contraction_numbers() {
    let o = run(&mut session("2.5d"), json!({"mode": "contraction", "beta": 0.6, "length": 100}));
    near(f(&o, "l_m"), 80.0, 1e-12);
    near(f(&o, "shortening_m"), 20.0, 1e-12);
    let o = run(&mut session("2.5d"), json!({"mode": "contraction", "beta": 0.8, "length": 50}));
    near(f(&o, "l_m"), 30.0, 1e-12);
    // L0 = gamma L, so dilation and contraction use the same factor
    near(f(&o, "length_m"), f(&o, "gamma") * f(&o, "l_m"), 1e-12);
}

#[test]
fn velocity_addition_never_exceeds_c() {
    let o = run(&mut session("2.5d"), json!({"mode": "addition", "u": 0.8, "beta": 0.6}));
    near(f(&o, "u_prime"), 1.4 / 1.48, 1e-12);
    near(f(&o, "galilean"), 1.4, 1e-12);
    // light stays light, and no pair of sub-light speeds reaches c
    near(rel::add_velocities(1.0, 0.7), 1.0, 1e-12);
    for i in 0..=100 {
        for j in 0..=100 {
            let (u, v) = (0.999 * i as f64 / 100.0, 0.999 * j as f64 / 100.0);
            assert!(rel::add_velocities(u, v) < 1.0, "{u} {v}");
        }
    }
    let hi = run(&mut session("2.5d"), json!({"mode": "addition", "u": 0.999, "beta": 0.999}));
    assert!(f(&hi, "u_prime") < 1.0);
}

#[test]
fn energies() {
    // electron at 0.8c: gamma = 5/3, E = 0.8517 MeV, KE = 2/3 * 0.511 = 0.3407 MeV, Newtonian 0.32 * 0.511
    let o = run(&mut session("2.5d"), json!({"mode": "energy", "beta": 0.8}));
    near(f(&o, "e_mev"), 5.0 / 3.0 * 0.511, 1e-12);
    near(f(&o, "ke_mev"), 2.0 / 3.0 * 0.511, 1e-12);
    near(f(&o, "ke_classical_mev"), 0.32 * 0.511, 1e-12);
    assert!(f(&o, "ke_mev") > f(&o, "ke_classical_mev"));
    // slow: the two agree
    let slow = run(&mut session("2.5d"), json!({"mode": "energy", "beta": 0.01}));
    near(f(&slow, "ke_mev") / f(&slow, "ke_classical_mev"), 1.0, 1e-3);
}

#[test]
fn errors_are_clear() {
    let e = |s: &mut Session, a: Value| call(s, "phys_relativity", a.clone()).err().unwrap_or_else(|| panic!("{a} should fail")).to_string();
    let mut s = session("2.5d");
    assert!(e(&mut s, json!({"mode": "nope"})).contains("unknown mode"));
    assert!(e(&mut s, json!({"beta": 1.0})).contains("beta"));
    assert!(e(&mut s, json!({"beta": -0.1})).contains("beta"));
    assert!(e(&mut s, json!({"mode": "addition", "u": 1.2})).contains("u must"));
    assert!(e(&mut s, json!({"tick": 0})).contains("tick"));
    assert!(e(&mut s, json!({"mode": "gamma", "tick": 1})).contains("light_clock"));
    assert!(e(&mut s, json!({"mode": "gamma", "length": 1})).contains("contraction"));
    assert!(e(&mut s, json!({"mode": "gamma", "u": 0.5})).contains("addition"));
    assert!(e(&mut s, json!({"mode": "gamma", "mass_mev": 1})).contains("energy"));
    assert!(e(&mut s, json!({"size": [3, 2]})).contains("too small"));
}

#[test]
fn lint_clean_in_both_looks_and_scene_valid() {
    for style in ["2.5d", "flat"] {
        for args in [
            json!({"mode": "light_clock"}),
            json!({"mode": "light_clock", "beta": 0.9, "tick": 2}),
            json!({"mode": "light_clock", "beta": 0.1}),
            json!({"mode": "contraction"}),
            json!({"mode": "contraction", "beta": 0.95, "length": 2.5}),
            json!({"mode": "gamma"}),
            json!({"mode": "gamma", "beta": 0.99}),
            json!({"mode": "gamma", "beta": 0.0}),
            json!({"mode": "addition"}),
            json!({"mode": "addition", "u": 0.2, "beta": 0.3}),
            json!({"mode": "energy"}),
            json!({"mode": "energy", "beta": 0.95, "mass_mev": 938.3}),
        ] {
            let mut s = session(style);
            let mut a = args.clone();
            a["style"] = json!(style);
            run(&mut s, a);
            let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
            assert!(sc.validate().is_empty(), "{:?}", sc.validate());
            let lint = call(&mut s, "lint_scene", json!({})).unwrap();
            let iss = lint.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
            assert!(iss.is_empty(), "{style} {args}: {iss:#?}");
        }
    }
}

#[test]
fn cards_readouts_and_registration() {
    let mut s = session("2.5d");
    run(&mut s, json!({"mode": "light_clock", "beta": 0.6}));
    let t = texts(&s);
    assert!(t.iter().any(|x| x.contains("Δt = γΔt0 = 1.25 ns")), "{t:?}");
    assert!(t.iter().any(|x| x.contains("γ = 1.25")), "{t:?}");
    let ids = |s: &Session| -> Vec<String> { s.scene()["objects"].as_array().unwrap().iter().filter_map(|o| o["id"].as_str().map(String::from)).collect() };
    let mut c = session("2.5d");
    run(&mut c, json!({"mode": "contraction", "beta": 0.6}));
    assert!(texts(&c).iter().any(|x| x.contains("L = L0/γ = 80 m")), "{:?}", texts(&c));
    let mut fl = session("flat");
    run(&mut fl, json!({"style": "flat"}));
    assert!(ids(&s).iter().any(|i| i.starts_with("plate_rel_main")));
    assert!(!ids(&fl).iter().any(|i| i.contains("plate_rel_main_")));
    assert!(prayog_tools::find_tool("phys_relativity").is_some());
}
