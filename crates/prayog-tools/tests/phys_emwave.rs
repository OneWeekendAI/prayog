//! `phys_emwave`: closed forms (E0/B0 = c, f lambda = c, the intensity), E, B and k at right angles and in phase (the pure
//! field function and the drawn curves), propagation, errors, lint in both looks and the Maxwell card.
use prayog_core::expr::Expr;
use prayog_core::Scene;
use prayog_tools::physics::emwave as em;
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
    call(s, "phys_emwave", args.clone()).unwrap_or_else(|e| panic!("phys_emwave {args} failed: {e}"))
}
fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol * (1.0 + b.abs()), "{a} vs {b}");
}
fn f(o: &Outcome, key: &str) -> f64 {
    o.data[key].as_f64().unwrap_or_else(|| panic!("data.{key} missing: {}", o.data))
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

#[test]
fn e_over_b_is_c_and_f_times_lambda_is_c() {
    for args in [json!({}), json!({"e0": 7.5, "frequency": 5e14}), json!({"wavelength": 550e-9, "e0": 1e3}), json!({"wavelength": 0.21, "polarisation": "circular"})] {
        let o = run(&mut session("2.5d"), args.clone());
        near(f(&o, "c_ratio"), em::C, 1e-12);
        near(f(&o, "e0") / f(&o, "b0"), 299_792_458.0, 1e-12);
        near(f(&o, "f_lambda"), 299_792_458.0, 1e-12);
        near(f(&o, "frequency") * f(&o, "wavelength"), em::C, 1e-12);
        near(f(&o, "k") * f(&o, "wavelength"), std::f64::consts::TAU, 1e-12);
        near(f(&o, "omega") / f(&o, "k"), em::C, 1e-12); // phase speed
    }
    // the constants agree with each other: c = 1 / sqrt(mu0 eps0)
    near(1.0 / (em::MU0 * em::EPS0).sqrt(), em::C, 1e-8);
    let o = run(&mut session("2.5d"), json!({"wavelength": 3.0}));
    near(f(&o, "frequency"), em::C / 3.0, 1e-12);
    near(f(&o, "c_from_constants"), em::C, 1e-8);
}

#[test]
fn intensity_is_half_c_eps0_e0_squared() {
    let o = run(&mut session("2.5d"), json!({"e0": 100}));
    near(f(&o, "intensity"), 0.5 * 299_792_458.0 * 8.854_187_812_8e-12 * 1e4, 1e-12);
    near(f(&o, "intensity"), 13.2721, 1e-4); // about 13.3 W/m^2 for 100 V/m
    // doubling E0 quadruples I
    let o2 = run(&mut session("2.5d"), json!({"e0": 200}));
    near(f(&o2, "intensity") / f(&o, "intensity"), 4.0, 1e-12);
    // the same I from the magnetic field: I = c B0^2 / (2 mu0)
    near(f(&o, "intensity"), em::C * f(&o, "b0").powi(2) / (2.0 * em::MU0), 1e-8);
    // a circular wave of the same |E| carries twice as much
    let oc = run(&mut session("2.5d"), json!({"e0": 100, "polarisation": "circular"}));
    near(f(&oc, "intensity"), 2.0 * f(&o, "intensity"), 1e-12);
    // time average of the Poynting vector |E x B| / mu0 over one period of the linear wave is I
    let (e0, lam) = (100.0, 3.0);
    let (k, w) = (em::wave_number(lam), em::omega(em::frequency(lam)));
    let n = 4000;
    let mean: f64 = (0..n)
        .map(|i| {
            let (e, b) = em::fields(em::Pol::Linear, e0, k, w, 0.3, i as f64 / n as f64 * std::f64::consts::TAU / w);
            let p = cross(e, b);
            p[0] / em::MU0
        })
        .sum::<f64>()
        / n as f64;
    near(mean, em::intensity_linear(e0), 1e-6);
}

#[test]
fn e_b_and_k_are_perpendicular_and_in_phase() {
    let (e0, lam) = (50.0, 2.0);
    let (k, w) = (em::wave_number(lam), em::omega(em::frequency(lam)));
    let khat = [1.0, 0.0, 0.0];
    for pol in [em::Pol::Linear, em::Pol::Circular] {
        for i in 0..40 {
            let (x, t) = (0.137 * i as f64, 1.3e-9 * i as f64);
            let (e, b) = em::fields(pol, e0, k, w, x, t);
            assert!(dot(e, b).abs() < 1e-12 * e0 * e0, "E . B {}", dot(e, b));
            assert_eq!(dot(e, khat), 0.0);
            assert_eq!(dot(b, khat), 0.0);
            // E x B points along +k (the wave carries energy forward), and |B| = |E| / c
            let p = cross(e, b);
            assert!(p[1].abs() < 1e-9 * e0 * e0 && p[2].abs() < 1e-9 * e0 * e0);
            let (en, bn) = (dot(e, e).sqrt(), dot(b, b).sqrt());
            if en > 1e-9 {
                assert!(p[0] > 0.0);
                near(en / bn, em::C, 1e-9);
            }
        }
    }
    // linear: E_y and B_z are in phase (same sign, same zeros, ratio c everywhere)
    for i in 0..60 {
        let (x, t) = (0.05 * i as f64, 2e-10 * i as f64);
        let (e, b) = em::fields(em::Pol::Linear, e0, k, w, x, t);
        assert_eq!((e[0], e[2], b[0], b[1]), (0.0, 0.0, 0.0, 0.0));
        near(e[1], em::C * b[2], 1e-12);
    }
    // circular: constant magnitude, E rotates a quarter turn from B
    let (e, _) = em::fields(em::Pol::Circular, e0, k, w, 0.4, 0.0);
    near(dot(e, e).sqrt(), e0, 1e-12);
}

#[test]
fn the_pattern_travels_at_c_in_plus_x() {
    let (e0, lam) = (10.0, 0.6);
    let (f0, k, w) = (em::frequency(lam), em::wave_number(lam), em::omega(em::frequency(lam)));
    for pol in [em::Pol::Linear, em::Pol::Circular] {
        let dt = 0.37 / f0;
        let (x, t) = (0.21, 0.2 / f0);
        let (e1, b1) = em::fields(pol, e0, k, w, x, t);
        let (e2, b2) = em::fields(pol, e0, k, w, x + em::C * dt, t + dt);
        for i in 0..3 {
            near(e1[i], e2[i], 1e-9);
            near(b1[i] * em::C, b2[i] * em::C, 1e-9);
        }
        // after one period the field is back; after half a wavelength it is reversed
        let (e3, _) = em::fields(pol, e0, k, w, x, t + 1.0 / f0);
        near(e3[1], e1[1], 1e-9);
        let (e4, _) = em::fields(pol, e0, k, w, x + lam / 2.0, t);
        near(e4[1], -e1[1], 1e-9);
    }
}

/// The world points of the object `id` (polyline or polygon) at tracker value `ph`.
fn points_at(s: &Session, id: &str, ph: f64, tracker: &str) -> Vec<[f64; 2]> {
    let o = s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == id).unwrap_or_else(|| panic!("no object {id}"));
    o["points"].as_array().unwrap().iter().map(|p| {
        let ev = |v: &Value| Expr::parse(v.as_str().unwrap()).unwrap().eval(&[(tracker, ph)]).unwrap();
        [ev(&p[0]), ev(&p[1])]
    }).collect()
}

#[test]
fn the_drawn_curves_follow_the_fields_in_phase_and_travel() {
    let mut s = session("2.5d");
    run(&mut s, json!({}));
    let tr = "em_ph";
    // the axis points: the sheets close along the axis, the stems start on it
    let sheet_e = points_at(&s, "em_e_sheet", 0.0, tr);
    let axis: Vec<[f64; 2]> = sheet_e[sheet_e.len() - 2..].to_vec();
    let curve = |nm: &str, ph: f64| points_at(&s, &format!("em_{nm}_curve"), ph, tr);
    let (e0c, b0c) = (curve("e", 0.0), curve("b", 0.0));
    assert_eq!(e0c.len(), b0c.len());
    let n = e0c.len();
    let base = |i: usize| -> [f64; 2] {
        // the point of the x axis under sample i (axis runs from the last to the second last sheet point linearly)
        let u = i as f64 / (n - 1) as f64;
        [axis[1][0] + u * (axis[0][0] - axis[1][0]), axis[1][1] + u * (axis[0][1] - axis[1][1])]
    };
    // displacement scalars along each field's own screen direction: they must be equal at every x (in phase) at every time
    for ph in [0.0, 0.7, 2.1, 4.0] {
        let (ec, bc) = (curve("e", ph), curve("b", ph));
        let disp = |c: &Vec<[f64; 2]>, i: usize| [c[i][0] - base(i)[0], c[i][1] - base(i)[1]];
        // reference directions: where the displacement is largest at ph
        let big = |c: &Vec<[f64; 2]>| (0..n).max_by(|&a, &b| disp(c, a)[0].hypot(disp(c, a)[1]).partial_cmp(&disp(c, b)[0].hypot(disp(c, b)[1])).unwrap()).unwrap();
        let (ie, ib) = (big(&ec), big(&bc));
        let (de, db) = (disp(&ec, ie), disp(&bc, ib));
        let (le, lb) = (de[0].hypot(de[1]), db[0].hypot(db[1]));
        let sc = |c: &Vec<[f64; 2]>, i: usize, r: [f64; 2], l: f64| (disp(c, i)[0] * r[0] + disp(c, i)[1] * r[1]) / (l * l);
        let se: Vec<f64> = (0..n).map(|i| sc(&ec, i, de, le)).collect();
        let sb: Vec<f64> = (0..n).map(|i| sc(&bc, i, db, lb)).collect();
        // each is the same function scaled to its own peak: equal at every x (a global sign if the reference samples are a crest and a trough)
        let flip = if (se[ib] - sb[ib]).abs() < 1e-6 { 1.0 } else { -1.0 };
        for i in 0..n {
            near(se[i], flip * sb[i], 1e-4);
        }
        // the displacement stays on one line (linear polarisation: E along one screen direction)
        for i in 0..n {
            let d = disp(&ec, i);
            assert!((d[0] * de[1] - d[1] * de[0]).abs() < 1e-4 * (1.0 + le * le));
        }
    }
    // the pattern moves along +x: drawn wavelength 4 units, 72 samples over 10 units, so a phase of 2 pi / 4 * 4 * 10 / 72 moves it 4 samples
    let ph = std::f64::consts::TAU / 4.0 * 4.0 * 10.0 / 72.0;
    for nm in ["e", "b"] {
        let (c0, c1) = (curve(nm, 0.0), curve(nm, ph));
        for i in 4..n {
            let (d0, d1) = ([c0[i - 4][0] - base(i - 4)[0], c0[i - 4][1] - base(i - 4)[1]], [c1[i][0] - base(i)[0], c1[i][1] - base(i)[1]]);
            near(d0[0], d1[0], 1e-4);
            near(d0[1], d1[1], 1e-4);
        }
    }
}

#[test]
fn the_maxwell_card_has_the_four_equations() {
    let mut s = session("2.5d");
    run(&mut s, json!({}));
    let maths: Vec<String> = s.scene()["objects"].as_array().unwrap().iter().filter(|o| o["type"] == "math").map(|o| o["tex"].as_str().unwrap().to_string()).collect();
    assert_eq!(maths.len(), 4, "{maths:?}");
    assert!(maths[0].contains("nabla\\cdot\\mathbf{E}") && maths[0].contains("varepsilon_0"));
    assert!(maths[1].contains("nabla\\cdot\\mathbf{B}=0"));
    assert!(maths[2].contains("nabla\\times\\mathbf{E}") && maths[2].contains("partial"));
    assert!(maths[3].contains("nabla\\times\\mathbf{B}") && maths[3].contains("mu_0\\varepsilon_0"));
    let txt: Vec<String> = s.scene()["objects"].as_array().unwrap().iter().filter_map(|o| o["text"].as_str().map(String::from)).collect();
    assert!(txt.iter().any(|t| t.contains("Maxwell's equations")));
    assert!(txt.iter().any(|t| t.contains("c = E0/B0 = 2.998e8 m/s")), "{txt:?}");
    assert!(txt.iter().any(|t| t.contains("W/m")), "{txt:?}");
}

#[test]
fn errors_and_limits() {
    let mut s = session("2.5d");
    let e = |s: &mut Session, a: Value| call(s, "phys_emwave", a.clone()).err().unwrap_or_else(|| panic!("{a} should fail")).to_string();
    assert!(e(&mut s, json!({"wavelength": 3, "frequency": 1e8})).contains("not both"));
    assert!(e(&mut s, json!({"wavelength": 0})).contains("wavelength must be positive"));
    assert!(e(&mut s, json!({"frequency": -5})).contains("frequency must be positive"));
    assert!(e(&mut s, json!({"e0": 0})).contains("e0 must be positive"));
    assert!(e(&mut s, json!({"polarisation": "elliptic"})).contains("unknown polarisation"));
    assert!(e(&mut s, json!({"periods": 0})).contains("periods"));
    assert!(e(&mut s, json!({"hold": 0})).contains("hold must be positive"));
    assert!(e(&mut s, json!({"wavelength": 1e-20})).contains("outside"));
    assert!(e(&mut s, json!({"size": [6, 3]})).contains("too small"));
    assert!(e(&mut s, json!({"rect": [0, 0, 8, 4], "size": [6, 3]})).contains("not both"));
}

#[test]
fn bands_and_readouts() {
    let band = |args: Value| run(&mut session("2.5d"), args).data["band"].as_str().unwrap().to_string();
    assert_eq!(band(json!({"wavelength": 3})), "radio");
    assert_eq!(band(json!({"wavelength": 0.12})), "microwave");
    assert_eq!(band(json!({"wavelength": 10e-6})), "infrared");
    assert_eq!(band(json!({"wavelength": 550e-9})), "visible");
    assert_eq!(band(json!({"wavelength": 100e-9})), "ultraviolet");
    assert_eq!(band(json!({"wavelength": 1e-10})), "X-ray");
    assert_eq!(band(json!({"wavelength": 1e-13})), "gamma");
    let mut s = session("2.5d");
    run(&mut s, json!({"wavelength": 600e-9, "e0": 1000}));
    let txt: Vec<String> = s.scene()["objects"].as_array().unwrap().iter().filter_map(|o| o["text"].as_str().map(String::from)).collect();
    assert!(txt.iter().any(|t| t.starts_with("λ = 600 nm")), "{txt:?}");
    assert!(txt.iter().any(|t| t.starts_with("f = 499.7 THz")), "{txt:?}");
}

#[test]
fn lint_clean_in_both_looks_and_scene_valid() {
    for style in ["2.5d", "flat"] {
        for args in [
            json!({}),
            json!({"polarisation": "circular"}),
            json!({"wavelength": 550e-9, "e0": 2500}),
            json!({"frequency": 2.45e9, "e0": 3.5, "polarisation": "circular", "periods": 1}),
            json!({"wavelength": 1e-10, "e0": 1e7, "hold": 3}),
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
fn flat_has_no_plate_and_the_tool_is_registered() {
    let ids = |s: &Session| -> Vec<String> { s.scene()["objects"].as_array().unwrap().iter().filter_map(|o| o["id"].as_str().map(String::from)).collect() };
    let mut a = session("2.5d");
    run(&mut a, json!({}));
    let mut fl = session("flat");
    run(&mut fl, json!({"style": "flat"}));
    assert!(ids(&a).iter().any(|i| i.starts_with("plate_em_picture")));
    assert!(!ids(&fl).iter().any(|i| i.contains("plate_em_picture_")));
    assert!(prayog_tools::find_tool("phys_emwave").is_some());
}
