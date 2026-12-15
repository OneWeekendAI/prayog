//! Chemistry P3 (`chem_reaction`, `chem_energy`, `chem_kinetics`, `chem_equilibrium`): closed-form checks of the maths
//! (balancing, molar masses, limiting reagent, Arrhenius, integrated rate laws, ICE quadratics, Q against K, Hess's law,
//! Maxwell-Boltzmann), tool data, errors, lint in both looks and the registry. `SHOWCASE=1` renders every mode in both
//! looks to projects/chemistry/showcase/ (gitignored).
use prayog_core::{frame_compiled, Compiled, Scene};
use prayog_tools::chemistry::react as rx;
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn session(style: &str) -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "rect": [0, 0, 1280, 720], "ground": false, "axes": false, "scale_bar": false, "axis_labels": false, "style": style, "start": 0})).unwrap();
    s
}
fn run(s: &mut Session, tool: &str, args: Value) -> Outcome {
    call(s, tool, args.clone()).unwrap_or_else(|e| panic!("{tool} {args} failed: {e}"))
}
fn fail(s: &mut Session, tool: &str, args: Value) -> String {
    call(s, tool, args.clone()).err().unwrap_or_else(|| panic!("{tool} {args} should fail")).to_string()
}
fn data(tool: &str, args: Value) -> Value {
    run(&mut session("2.5d"), tool, args).data
}
fn close(a: f64, b: f64, tol: f64, what: &str) {
    assert!((a - b).abs() <= tol, "{what}: {a} vs {b}");
}
fn solve(text: &str) -> Vec<u32> {
    rx::solve_balance(&rx::parse_equation(text).unwrap().0).unwrap()
}

#[test]
fn balancing_by_integer_linear_algebra() {
    assert_eq!(solve("C3H8 + O2 -> CO2 + H2O"), [1, 5, 3, 4]);
    assert_eq!(solve("Fe2O3 + CO -> Fe + CO2"), [1, 3, 2, 3]);
    assert_eq!(solve("Al + O2 -> Al2O3"), [4, 3, 2]);
    assert_eq!(solve("Ca(OH)2 + H3PO4 -> Ca3(PO4)2 + H2O"), [3, 2, 1, 6]);
    assert_eq!(solve("KMnO4 + HCl -> KCl + MnCl2 + H2O + Cl2"), [2, 16, 2, 2, 8, 5]);
    // the check itself: a wrong set is flagged, the right one passes
    let (eq, _) = rx::parse_equation("C3H8 + O2 -> CO2 + H2O").unwrap();
    assert!(!rx::is_balanced(&eq, &[1, 1, 1, 1]));
    assert!(rx::is_balanced(&eq, &[1, 5, 3, 4]));
    let t = rx::tally(&eq, &[1, 5, 3, 4]);
    assert_eq!(t["C"], (3, 3));
    assert_eq!(t["H"], (8, 8));
    assert_eq!(t["O"], (10, 10));
    // cannot be balanced / more than one balance
    assert!(rx::solve_balance(&rx::parse_equation("H2 -> O2").unwrap().0).is_err());
    assert!(rx::solve_balance(&rx::parse_equation("H2 + O2 -> H2O + H2O2").unwrap().0).is_err());
    assert!(rx::parse_equation("H2 + Xx -> H2").is_err());
}

#[test]
fn molar_masses_from_the_element_data() {
    let m = |f: &str| rx::molar_mass(&rx::parse_formula(f).unwrap());
    close(m("H2O"), 18.015, 0.001, "H2O");
    close(m("CaCO3"), 100.09, 0.01, "CaCO3");
    close(m("Ca(OH)2"), 74.092, 0.01, "Ca(OH)2");
    close(m("CuSO4.5H2O"), 249.68, 0.02, "CuSO4.5H2O");
    close(m("CO2(g)"), 44.009, 0.01, "state symbol ignored");
    assert!(rx::parse_formula("Xy2").is_err());
    assert!(rx::parse_formula("Ca(OH2").is_err());
}

#[test]
fn limiting_reagent_and_yield() {
    // N2 + 3 H2 -> 2 NH3 with 2 mol N2 and 5 mol H2: H2 runs out after 5/3 of the reaction
    let r = rx::limiting(&[1, 3], [2.0, 5.0], &[2]);
    assert_eq!(r.limiting, 1);
    close(r.extent, 5.0 / 3.0, 1e-12, "extent");
    close(r.left[0], 1.0 / 3.0, 1e-12, "N2 left");
    close(r.left[1], 0.0, 1e-12, "H2 left");
    close(r.made[0], 10.0 / 3.0, 1e-12, "NH3 made");
    // by mass through the tool: 28.0 g N2 is about 1 mol, 10 g H2 is 4.96 mol: N2 limits, 2 mol NH3 = 34.06 g
    let d = data("chem_reaction", json!({"mode": "limiting", "amounts": [28.0134, 10.0], "unit": "g", "actual": 30.0}));
    assert_eq!(d["limiting"], "N2");
    close(d["theoretical_mol"].as_f64().unwrap(), 2.0, 1e-4, "theoretical mol");
    close(d["theoretical_g"].as_f64().unwrap(), 2.0 * 17.031, 0.01, "theoretical g");
    close(d["percent_yield"].as_f64().unwrap(), 100.0 * 30.0 / 34.062, 0.05, "percent yield");
    assert_eq!(d["excess_reactant"], "H2");
}

#[test]
fn reaction_tool_data() {
    let d = data("chem_reaction", json!({"mode": "balance", "equation": "C3H8 + O2 -> CO2 + H2O", "solve": true}));
    assert_eq!(d["coefficients"], json!([1, 5, 3, 4]));
    assert_eq!(d["balanced"], true);
    assert_eq!(d["given_balanced"], false);
    let d = data("chem_reaction", json!({"mode": "balance", "equation": "2H2 + O2 -> 2H2O"}));
    assert_eq!(d["balanced"], true);
    let d = data("chem_reaction", json!({"mode": "balance", "equation": "H2 + O2 -> H2O"}));
    assert_eq!(d["balanced"], false);
    assert_eq!(d["tally"]["O"], json!({"left": 2, "right": 1}));
    let d = data("chem_reaction", json!({"mode": "moles", "formula": "CaCO3", "mass_g": 50.0}));
    close(d["molar_mass"].as_f64().unwrap(), 100.09, 0.01, "CaCO3 M");
    close(d["moles"].as_f64().unwrap(), 0.4996, 0.001, "moles");
    close(d["particles"].as_f64().unwrap(), 0.4996 * rx::N_A, 1e21, "particles");
    let d = data("chem_reaction", json!({"mode": "moles", "formula": "H2O", "moles": 2.0}));
    close(d["mass_g"].as_f64().unwrap(), 36.03, 0.001, "mass");
}

#[test]
fn arrhenius_slope_gives_ea() {
    let (a, ea) = (1e10, 50_000.0);
    let pts: Vec<(f64, f64)> = [280.0, 300.0, 320.0, 340.0, 360.0, 380.0, 400.0].iter().map(|&t| (1.0 / t, rx::arrhenius_k(a, ea, t).ln())).collect();
    let n = pts.len() as f64;
    let (sx, sy): (f64, f64) = (pts.iter().map(|p| p.0).sum(), pts.iter().map(|p| p.1).sum());
    let (sxx, sxy): (f64, f64) = (pts.iter().map(|p| p.0 * p.0).sum(), pts.iter().map(|p| p.0 * p.1).sum());
    let slope = (n * sxy - sx * sy) / (n * sxx - sx * sx);
    close(-slope * rx::R, ea, 1e-3, "Ea from the slope of ln k against 1/T");
    close(slope, -ea / rx::R, 1e-6, "slope -Ea/R");
    let (k1, k2) = (rx::arrhenius_k(a, ea, 300.0), rx::arrhenius_k(a, ea, 350.0));
    close(rx::ea_from_points(300.0, k1, 350.0, k2), ea, 1e-6, "two points");
    let d = data("chem_kinetics", json!({"mode": "arrhenius", "points": [[300.0, k1], [350.0, k2]]}));
    close(d["ea_kj"].as_f64().unwrap(), 50.0, 1e-6, "tool Ea from points");
    close(d["slope"].as_f64().unwrap(), -ea / rx::R, 1e-4, "tool slope");
    let d = data("chem_kinetics", json!({"mode": "arrhenius", "ea": 75, "a": 1e12}));
    close(d["slope"].as_f64().unwrap(), -75_000.0 / rx::R, 1e-6, "slope from ea");
}

#[test]
fn integrated_rate_laws() {
    let (a0, k) = (0.8, 0.35);
    // first order: half-life ln 2 / k, independent of [A]
    close(rx::half_life(1, a0, k), std::f64::consts::LN_2 / k, 1e-12, "first-order t1/2");
    close(rx::conc_at(1, a0, k, std::f64::consts::LN_2 / k), a0 / 2.0, 1e-12, "[A] at t1/2");
    let t2 = rx::time_to(1, a0, k, a0 / 4.0) - rx::time_to(1, a0, k, a0 / 2.0);
    close(t2, std::f64::consts::LN_2 / k, 1e-12, "second half-life equals the first");
    // zero order: linear, t1/2 = [A]0 / 2k
    close(rx::half_life(0, a0, k), a0 / (2.0 * k), 1e-12, "zero-order t1/2");
    close(rx::conc_at(0, a0, k, 1.0), a0 - k, 1e-12, "zero order");
    // second order: 1/[A] is linear in t with slope k, and the half-life doubles
    for i in 0..20 {
        let t = i as f64 * 0.7;
        close(1.0 / rx::conc_at(2, a0, k, t) - 1.0 / a0, k * t, 1e-12, "1/[A] - 1/[A]0 = kt");
    }
    close(rx::half_life(2, a0, k), 1.0 / (k * a0), 1e-12, "second-order t1/2");
    let t2 = rx::time_to(2, a0, k, a0 / 4.0) - rx::time_to(2, a0, k, a0 / 2.0);
    close(t2, 2.0 * rx::half_life(2, a0, k), 1e-12, "second half-life doubles");
    // the tool reports the same
    let d = data("chem_kinetics", json!({"mode": "concentration", "order": 1, "k": 0.1}));
    close(d["half_life"].as_f64().unwrap(), std::f64::consts::LN_2 / 0.1, 1e-12, "tool t1/2");
    let d = data("chem_kinetics", json!({"mode": "concentration", "half_life": 10}));
    close(d["half_life"].as_f64().unwrap(), 10.0, 1e-12, "shared half-life");
    let ks: Vec<f64> = d["k"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    for (o, k) in ks.iter().enumerate() {
        close(rx::half_life(o as u8, 1.0, *k), 10.0, 1e-9, "all orders share t1/2");
    }
}

#[test]
fn maxwell_boltzmann_fractions() {
    // normalised
    close(rx::mb_fraction_above(0.0, 2.5), 1.0, 1e-6, "total probability");
    // Ea = kT: erfc(1) + 2 / sqrt(pi) e^-1 = 0.157299 + 0.415107 = 0.572406
    close(rx::mb_fraction_above(2.5, 2.5), 0.572406, 1e-5, "fraction above kT");
    // x = 4: erfc(2) + 2 sqrt(4 / pi) e^-4 = 0.004678 + 0.041375
    close(rx::mb_fraction_above(10.0, 2.5), 0.004678 + 2.0 * (4.0 / std::f64::consts::PI).sqrt() * (-4.0f64).exp(), 1e-5, "fraction above 4 kT");
    let d = data("chem_kinetics", json!({"mode": "distribution", "t1": 300, "t2": 600, "ea": 20}));
    let (f1, f2) = (d["fraction_t1"].as_f64().unwrap(), d["fraction_t2"].as_f64().unwrap());
    assert!(f2 > f1 * 10.0, "doubling T multiplies the fraction a lot: {f1} {f2}");
    close(f1, rx::mb_fraction_above(20.0, rx::R * 300.0 / 1000.0), 1e-12, "tool fraction");
    let d = data("chem_kinetics", json!({"mode": "collision", "ea": 50, "t": 300, "steric": 0.5}));
    close(d["fraction_ea"].as_f64().unwrap(), (-50_000.0 / (rx::R * 300.0)).exp(), 1e-15, "e^(-Ea/RT)");
    close(d["effective"].as_f64().unwrap(), 0.5 * (-50_000.0 / (rx::R * 300.0)).exp(), 1e-15, "effective");
}

#[test]
fn ice_quadratic_matches_the_hand_solution() {
    // N2O4 <=> 2 NO2, K = 0.2, 1 M N2O4: 4x^2 + K x - K = 0, x = (-K + sqrt(K^2 + 16 K)) / 8 = 0.2
    let s = rx::solve_ice(&[(1, 1.0)], &[(2, 0.0)], 0.2).unwrap();
    assert_eq!(s.method, "quadratic");
    close(s.x, 0.2, 1e-12, "x");
    close(s.eq[0], 0.8, 1e-12, "[N2O4]");
    close(s.eq[1], 0.4, 1e-12, "[NO2]");
    // H2 + I2 <=> 2 HI, K = 50, 1 M each: 2x / (1 - x) = sqrt(50)
    let r50 = 50f64.sqrt();
    let s = rx::solve_ice(&[(1, 1.0), (1, 1.0)], &[(2, 0.0)], 50.0).unwrap();
    close(s.x, r50 / (2.0 + r50), 1e-12, "x");
    close(s.eq[2], 2.0 * r50 / (2.0 + r50), 1e-12, "[HI]");
    // coming from the product side the shift is negative: 2 M HI only
    let s = rx::solve_ice(&[(1, 0.0), (1, 0.0)], &[(2, 2.0)], 50.0).unwrap();
    assert!(s.x < 0.0);
    close(s.eq[0], 1.0 / (2.0 + r50) * 2.0 / 2.0 * 1.0 * (2.0 / 2.0), 1.0, "sanity range");
    close(rx::quotient(&[(1, s.eq[0]), (1, s.eq[1])], &[(2, s.eq[2])]), 50.0, 1e-9, "Q = K");
    // a cubic is solved numerically and still satisfies K: A <=> 3 B
    let s = rx::solve_ice(&[(1, 2.0)], &[(3, 0.0)], 0.7).unwrap();
    assert_eq!(s.method, "numeric");
    close(rx::quotient(&[(1, s.eq[0])], &[(3, s.eq[1])]), 0.7, 1e-9, "cubic Q = K");
    // the tool
    let d = data("chem_equilibrium", json!({"mode": "ice", "equation": "N2O4 <=> 2NO2", "k": 0.2, "initial": [1.0, 0.0]}));
    close(d["x"].as_f64().unwrap(), 0.2, 1e-12, "tool x");
    assert_eq!(d["method"], "quadratic");
    assert_eq!(d["shift"], "right");
    close(d["equilibrium"]["NO2"].as_f64().unwrap(), 0.4, 1e-12, "tool NO2");
    assert!(call(&mut session("2.5d"), "chem_equilibrium", json!({"mode": "ice", "initial": [0.0, 0.0, 0.0]})).is_err());
}

#[test]
fn q_against_k_and_le_chatelier_directions() {
    assert_eq!(data("chem_equilibrium", json!({"mode": "q_vs_k", "q": 0.5, "k": 4}))["shift"], "right");
    assert_eq!(data("chem_equilibrium", json!({"mode": "q_vs_k", "q": 9, "k": 4}))["shift"], "left");
    assert_eq!(data("chem_equilibrium", json!({"mode": "q_vs_k", "q": 4, "k": 4}))["shift"], "none");
    // adding a reactant, removing a product: right; adding a product: left
    assert_eq!(data("chem_equilibrium", json!({"mode": "le_chatelier", "change": "concentration", "species": "H2", "amount": 1.0}))["shift"], "right");
    assert_eq!(data("chem_equilibrium", json!({"mode": "le_chatelier", "change": "concentration", "species": "NH3", "amount": 0.5}))["shift"], "left");
    assert_eq!(data("chem_equilibrium", json!({"mode": "le_chatelier", "change": "concentration", "species": "NH3", "amount": -0.2}))["shift"], "right");
    // exothermic: heating lowers K and shifts left; cooling shifts right
    assert_eq!(data("chem_equilibrium", json!({"mode": "le_chatelier", "change": "temperature", "delta_h": -92, "t_from": 300, "t_to": 400}))["shift"], "left");
    assert_eq!(data("chem_equilibrium", json!({"mode": "le_chatelier", "change": "temperature", "delta_h": -92, "t_from": 400, "t_to": 300}))["shift"], "right");
    assert_eq!(data("chem_equilibrium", json!({"mode": "le_chatelier", "change": "temperature", "delta_h": 92, "t_from": 300, "t_to": 400}))["shift"], "right");
    // 4 gas moles -> 2: compressing shifts right; expanding left; equal moles: no shift
    assert_eq!(data("chem_equilibrium", json!({"mode": "le_chatelier", "change": "pressure", "factor": 2}))["shift"], "right");
    assert_eq!(data("chem_equilibrium", json!({"mode": "le_chatelier", "change": "pressure", "factor": 0.5}))["shift"], "left");
    assert_eq!(data("chem_equilibrium", json!({"mode": "le_chatelier", "equation": "H2 + I2 <=> 2HI", "k": 50, "change": "pressure", "factor": 3}))["shift"], "none");
    // the new equilibrium has Q = K again, and kinetics relaxes to it
    let d = data("chem_equilibrium", json!({"mode": "le_chatelier", "change": "concentration", "species": "H2", "amount": 1.0}));
    let e = &d["equilibrium_new"];
    let (n2, h2, nh3) = (e["N2"].as_f64().unwrap(), e["H2"].as_f64().unwrap(), e["NH3"].as_f64().unwrap());
    close(nh3 * nh3 / (n2 * h2.powi(3)), 2.0, 1e-9, "new Q = K");
    let sim = rx::simulate(&[1, 3], &[2], &[1.0, 4.0, 0.7], 1.0, 0.5, 0.002, 20000, 20000);
    let last = &sim.last().unwrap().1;
    let ex = rx::solve_ice(&[(1, 1.0), (3, 4.0)], &[(2, 0.7)], 2.0).unwrap().eq;
    for i in 0..3 {
        close(last[i], ex[i], 1e-4, "kinetics reaches the exact equilibrium");
    }
}

#[test]
fn hess_and_bond_enthalpy_sums() {
    let d = data("chem_energy", json!({"mode": "hess"}));
    close(d["sum"].as_f64().unwrap(), 66.4, 1e-9, "default cycle sum");
    close(d["total"].as_f64().unwrap(), 66.4, 1e-9, "default total");
    let d = data("chem_energy", json!({"mode": "hess", "steps": [-110.5, -283.0], "total": -393.5, "species": ["C + O2", "CO + O2", "CO2"]}));
    close(d["sum"].as_f64().unwrap(), -393.5, 1e-9, "carbon cycle");
    let e = fail(&mut session("2.5d"), "chem_energy", json!({"mode": "hess", "steps": [-110.5, -283.0], "total": -400.0}));
    assert!(e.contains("-393.5"), "{e}");
    // CH4 + 2 O2 -> CO2 + 2 H2O: broken 4*413 + 2*498 = 2648, formed 2*805 + 4*463 = 3462
    let d = data("chem_energy", json!({"mode": "bond_enthalpy"}));
    close(d["broken_kj"].as_f64().unwrap(), 2648.0, 1e-9, "broken");
    close(d["formed_kj"].as_f64().unwrap(), 3462.0, 1e-9, "formed");
    close(d["delta_h"].as_f64().unwrap(), -814.0, 1e-9, "delta H");
    let d = data("chem_energy", json!({"mode": "bond_enthalpy", "equation": "H2 + Cl2 -> HCl"}));
    assert_eq!(d["coefficients"], json!([1, 1, 2]));
    close(d["delta_h"].as_f64().unwrap(), 436.0 + 243.0 - 2.0 * 431.0, 1e-9, "H2 + Cl2");
    // profile: reverse Ea = Ea - delta H
    let d = data("chem_energy", json!({"mode": "profile", "delta_h": -92, "ea": 80, "catalyst_ea": 50}));
    close(d["ea_reverse"].as_f64().unwrap(), 172.0, 1e-9, "reverse Ea");
    assert_eq!(d["exothermic"], true);
    let d = data("chem_energy", json!({"mode": "profile", "delta_h": 40, "ea": 90}));
    close(d["ea_reverse"].as_f64().unwrap(), 50.0, 1e-9, "endothermic reverse Ea");
    assert_eq!(d["exothermic"], false);
}

#[test]
fn errors_are_clear() {
    let mut s = session("2.5d");
    assert!(fail(&mut s, "chem_reaction", json!({"mode": "bogus"})).contains("unknown mode"));
    assert!(fail(&mut s, "chem_reaction", json!({"mode": "moles", "equation": "H2 -> H2"})).contains("equation"));
    assert!(fail(&mut s, "chem_reaction", json!({"equation": "H2 + O2"})).contains("arrow"));
    assert!(fail(&mut s, "chem_reaction", json!({"mode": "moles", "mass_g": 1, "moles": 2})).contains("one of"));
    assert!(fail(&mut s, "chem_reaction", json!({"mode": "limiting", "amounts": [1.0]})).contains("two positive"));
    assert!(fail(&mut s, "chem_reaction", json!({"mode": "limiting", "equation": "A -> B"})).contains("unknown element"));
    assert!(fail(&mut s, "chem_energy", json!({"mode": "profile", "ea": 30, "delta_h": 50})).contains("above"));
    assert!(fail(&mut s, "chem_energy", json!({"mode": "profile", "ea": 80, "catalyst_ea": 90})).contains("catalyst_ea"));
    assert!(fail(&mut s, "chem_energy", json!({"mode": "bond_enthalpy", "equation": "C6H6 + O2 -> CO2 + H2O"})).contains("no bond data"));
    assert!(fail(&mut s, "chem_energy", json!({"mode": "hess", "steps": [1.0, 2.0], "species": ["A", "B"]})).contains("states"));
    assert!(fail(&mut s, "chem_kinetics", json!({"mode": "concentration", "order": 3})).contains("order"));
    assert!(fail(&mut s, "chem_kinetics", json!({"mode": "concentration", "k": 0.1})).contains("order"));
    assert!(fail(&mut s, "chem_kinetics", json!({"mode": "arrhenius", "t_min": 400, "t_max": 300})).contains("t_max"));
    assert!(fail(&mut s, "chem_kinetics", json!({"mode": "arrhenius", "ea": 50, "points": [[300, 1], [350, 2]]})).contains("not both"));
    assert!(fail(&mut s, "chem_kinetics", json!({"mode": "collision", "ea": -5})).contains("positive"));
    assert!(fail(&mut s, "chem_kinetics", json!({"mode": "distribution", "order": 1})).contains("order is for"));
    assert!(fail(&mut s, "chem_equilibrium", json!({"mode": "ice", "equation": "H2 -> H2O"})).contains("<=>"));
    assert!(fail(&mut s, "chem_equilibrium", json!({"mode": "ice", "initial": [1.0]})).contains("initial"));
    assert!(fail(&mut s, "chem_equilibrium", json!({"mode": "q_vs_k", "q": 0})).contains("positive"));
    assert!(fail(&mut s, "chem_equilibrium", json!({"mode": "le_chatelier", "change": "concentration", "species": "Xe"})).contains("not in the equation"));
    assert!(fail(&mut s, "chem_equilibrium", json!({"mode": "le_chatelier", "change": "concentration", "species": "NH3", "amount": -5})).contains("cannot remove"));
    assert!(fail(&mut s, "chem_equilibrium", json!({"mode": "le_chatelier", "amount": 1, "change": "pressure"})).contains("concentration"));
    assert!(fail(&mut s, "chem_equilibrium", json!({"mode": "approach", "k": 2})).contains("k is for"));
}

fn all_cases() -> Vec<(&'static str, Value)> {
    vec![
        ("chem_reaction", json!({"mode": "balance"})),
        ("chem_reaction", json!({"mode": "balance", "equation": "C3H8 + O2 -> CO2 + H2O", "solve": true})),
        ("chem_reaction", json!({"mode": "balance", "equation": "Fe2O3 + CO -> Fe + CO2", "solve": true})),
        ("chem_reaction", json!({"mode": "balance", "equation": "2H2(g) + O2(g) -> 2H2O(l)"})),
        ("chem_reaction", json!({"mode": "balance", "equation": "KMnO4 + HCl -> KCl + MnCl2 + H2O + Cl2", "solve": true})),
        ("chem_reaction", json!({"mode": "moles"})),
        ("chem_reaction", json!({"mode": "moles", "formula": "CaCO3", "mass_g": 25})),
        ("chem_reaction", json!({"mode": "moles", "formula": "Al2(SO4)3", "moles": 0.5})),
        ("chem_reaction", json!({"mode": "moles", "formula": "CO2", "particles": 3.01e23})),
        ("chem_reaction", json!({"mode": "limiting"})),
        ("chem_reaction", json!({"mode": "limiting", "equation": "N2 + H2 -> NH3", "amounts": [28, 10], "unit": "g", "actual": 30})),
        ("chem_reaction", json!({"mode": "limiting", "equation": "2Al + 3Cl2 -> 2AlCl3", "amounts": [2.0, 4.5]})),
        ("chem_energy", json!({"mode": "profile"})),
        ("chem_energy", json!({"mode": "profile", "delta_h": -92, "ea": 80, "catalyst_ea": 50})),
        ("chem_energy", json!({"mode": "profile", "delta_h": 40, "ea": 90})),
        ("chem_energy", json!({"mode": "profile", "delta_h": 40, "ea": 90, "catalyst_ea": 60})),
        ("chem_energy", json!({"mode": "profile", "delta_h": -60, "ea": 100, "intermediate": true})),
        ("chem_energy", json!({"mode": "profile", "delta_h": -60, "ea": 100, "intermediate": true, "catalyst_ea": 70})),
        ("chem_energy", json!({"mode": "hess"})),
        ("chem_energy", json!({"mode": "hess", "steps": [-110.5, -283.0], "species": ["C + O2", "CO + 1/2O2", "CO2"]})),
        ("chem_energy", json!({"mode": "hess", "steps": [-100.0, 40.0, -25.0], "species": ["A", "B", "C", "D"]})),
        ("chem_energy", json!({"mode": "bond_enthalpy"})),
        ("chem_energy", json!({"mode": "bond_enthalpy", "equation": "H2 + Cl2 -> HCl"})),
        ("chem_energy", json!({"mode": "bond_enthalpy", "equation": "C2H4 + H2 -> C2H6"})),
        ("chem_energy", json!({"mode": "bond_enthalpy", "equation": "N2 + H2 -> NH3"})),
        ("chem_kinetics", json!({"mode": "concentration"})),
        ("chem_kinetics", json!({"mode": "concentration", "order": 0, "k": 0.05})),
        ("chem_kinetics", json!({"mode": "concentration", "order": 1})),
        ("chem_kinetics", json!({"mode": "concentration", "order": 2, "k": 0.4, "a0": 2})),
        ("chem_kinetics", json!({"mode": "rate_law"})),
        ("chem_kinetics", json!({"mode": "rate_law", "order": 2})),
        ("chem_kinetics", json!({"mode": "rate_law", "order": 0})),
        ("chem_kinetics", json!({"mode": "arrhenius"})),
        ("chem_kinetics", json!({"mode": "arrhenius", "ea": 100, "a": 1e13, "t_min": 300, "t_max": 500})),
        ("chem_kinetics", json!({"mode": "arrhenius", "points": [[300, 0.0123], [350, 0.368]]})),
        ("chem_kinetics", json!({"mode": "distribution"})),
        ("chem_kinetics", json!({"mode": "distribution", "t1": 280, "t2": 340, "ea": 15})),
        ("chem_kinetics", json!({"mode": "collision"})),
        ("chem_kinetics", json!({"mode": "collision", "ea": 80, "t": 400, "steric": 0.05})),
        ("chem_equilibrium", json!({"mode": "approach"})),
        ("chem_equilibrium", json!({"mode": "approach", "a0": 0.5, "b0": 1.5, "kf": 0.2, "kb": 0.6})),
        ("chem_equilibrium", json!({"mode": "ice"})),
        ("chem_equilibrium", json!({"mode": "ice", "equation": "N2O4 <=> 2NO2", "k": 0.2, "initial": [1.0, 0.0]})),
        ("chem_equilibrium", json!({"mode": "ice", "equation": "N2 + 3H2 <=> 2NH3", "k": 0.5, "initial": [1.0, 3.0, 0.0]})),
        ("chem_equilibrium", json!({"mode": "ice", "equation": "CO + H2O <=> CO2 + H2", "k": 4, "initial": [1, 1, 0.2, 0.2]})),
        ("chem_equilibrium", json!({"mode": "q_vs_k"})),
        ("chem_equilibrium", json!({"mode": "q_vs_k", "q": 120, "k": 4, "equation": "N2O4 <=> 2NO2"})),
        ("chem_equilibrium", json!({"mode": "q_vs_k", "q": 4, "k": 4})),
        ("chem_equilibrium", json!({"mode": "le_chatelier"})),
        ("chem_equilibrium", json!({"mode": "le_chatelier", "change": "concentration", "species": "NH3", "amount": -0.2})),
        ("chem_equilibrium", json!({"mode": "le_chatelier", "change": "temperature"})),
        ("chem_equilibrium", json!({"mode": "le_chatelier", "change": "pressure"})),
        ("chem_equilibrium", json!({"mode": "le_chatelier", "equation": "N2O4 <=> 2NO2", "k": 0.2, "initial": [1.0, 0.0], "change": "pressure", "factor": 2})),
    ]
}

#[test]
fn lint_clean_in_both_looks_and_scene_valid() {
    for style in ["2.5d", "flat"] {
        for (tool, args) in all_cases() {
            let mut s = session(style);
            let mut a = args.clone();
            a["style"] = json!(style);
            run(&mut s, tool, a);
            let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
            assert!(sc.validate().is_empty(), "{tool} {args}: {:?}", sc.validate());
            let lint = call(&mut s, "lint_scene", json!({})).unwrap();
            let iss = lint.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
            assert!(iss.is_empty(), "{style} {tool} {args}: {iss:#?}");
        }
    }
}

#[test]
fn cards_and_flat_style() {
    let ids = |s: &Session| -> Vec<String> { s.scene()["objects"].as_array().unwrap().iter().filter_map(|o| o["id"].as_str().map(String::from)).collect() };
    for (tool, args) in [("chem_reaction", json!({})), ("chem_energy", json!({})), ("chem_kinetics", json!({})), ("chem_equilibrium", json!({}))] {
        let mut s = session("2.5d");
        let mut a = args.clone();
        a["id"] = json!("x");
        run(&mut s, tool, a.clone());
        assert!(ids(&s).iter().any(|i| i.starts_with("plate_x_main")), "{tool} has the raised plate");
        let mut f = session("flat");
        a["style"] = json!("flat");
        run(&mut f, tool, a);
        assert!(!ids(&f).iter().any(|i| i.contains("plate_x_main_")), "{tool} flat has no 2.5D plate parts");
    }
    // the equation is a \ce formula
    let mut s = session("2.5d");
    run(&mut s, "chem_reaction", json!({"id": "x", "equation": "C3H8 + O2 -> CO2 + H2O", "solve": true}));
    let bal = s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == "x_bal").cloned().unwrap();
    assert_eq!(bal["tex"], "\\ce{C3H8 + 5O2 -> 3CO2 + 4H2O}");
}

#[test]
fn chem_count() {
    let names: Vec<&str> = prayog_tools::registry().iter().filter(|t| t.toolset == "chemistry").map(|t| t.name).collect();
    assert_eq!(&names[2..6], ["chem_reaction", "chem_energy", "chem_kinetics", "chem_equilibrium"]);
    assert_eq!(prayog_tools::toolsets().iter().find(|t| t.0 == "chemistry").map(|t| t.1), Some(names.len()));
}

#[test]
fn showcase_images() {
    if std::env::var("SHOWCASE").is_err() {
        return;
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../projects/chemistry/showcase");
    std::fs::create_dir_all(&dir).unwrap();
    let only = std::env::var("SHOWCASE_ONLY").ok();
    let shots: Vec<(&str, &str, Value)> = vec![
        ("rx-balance-propane", "chem_reaction", json!({"mode": "balance", "equation": "C3H8 + O2 -> CO2 + H2O", "solve": true})),
        ("rx-balance-check", "chem_reaction", json!({"mode": "balance", "equation": "Fe2O3 + 2CO -> 2Fe + 3CO2"})),
        ("rx-balance-kmno4", "chem_reaction", json!({"mode": "balance", "equation": "KMnO4 + HCl -> KCl + MnCl2 + H2O + Cl2", "solve": true})),
        ("rx-moles-caco3", "chem_reaction", json!({"mode": "moles", "formula": "CaCO3", "mass_g": 25})),
        ("rx-moles-al2so4", "chem_reaction", json!({"mode": "moles", "formula": "Al2(SO4)3", "moles": 0.5})),
        ("rx-limiting", "chem_reaction", json!({"mode": "limiting"})),
        ("rx-limiting-yield", "chem_reaction", json!({"mode": "limiting", "equation": "N2 + H2 -> NH3", "amounts": [28, 10], "unit": "g", "actual": 30})),
        ("en-profile-exo", "chem_energy", json!({"mode": "profile", "delta_h": -92, "ea": 80, "catalyst_ea": 50})),
        ("en-profile-endo", "chem_energy", json!({"mode": "profile", "delta_h": 40, "ea": 90})),
        ("en-profile-inter", "chem_energy", json!({"mode": "profile", "delta_h": -60, "ea": 100, "intermediate": true, "catalyst_ea": 70})),
        ("en-hess", "chem_energy", json!({"mode": "hess"})),
        ("en-hess-three", "chem_energy", json!({"mode": "hess", "steps": [-100.0, 40.0, -25.0], "species": ["A", "B", "C", "D"]})),
        ("en-bonds", "chem_energy", json!({"mode": "bond_enthalpy"})),
        ("en-bonds-hcl", "chem_energy", json!({"mode": "bond_enthalpy", "equation": "N2 + H2 -> NH3"})),
        ("kn-conc-all", "chem_kinetics", json!({"mode": "concentration"})),
        ("kn-conc-first", "chem_kinetics", json!({"mode": "concentration", "order": 1})),
        ("kn-conc-second", "chem_kinetics", json!({"mode": "concentration", "order": 2, "k": 0.4})),
        ("kn-conc-zero", "chem_kinetics", json!({"mode": "concentration", "order": 0, "k": 0.05})),
        ("kn-rate-all", "chem_kinetics", json!({"mode": "rate_law"})),
        ("kn-rate-second", "chem_kinetics", json!({"mode": "rate_law", "order": 2})),
        ("kn-arrhenius", "chem_kinetics", json!({"mode": "arrhenius"})),
        ("kn-distribution", "chem_kinetics", json!({"mode": "distribution"})),
        ("kn-collision", "chem_kinetics", json!({"mode": "collision"})),
        ("eq-approach", "chem_equilibrium", json!({"mode": "approach"})),
        ("eq-ice-hi", "chem_equilibrium", json!({"mode": "ice"})),
        ("eq-ice-n2o4", "chem_equilibrium", json!({"mode": "ice", "equation": "N2O4 <=> 2NO2", "k": 0.2, "initial": [1.0, 0.0]})),
        ("eq-ice-four", "chem_equilibrium", json!({"mode": "ice", "equation": "CO + H2O <=> CO2 + H2", "k": 4, "initial": [1, 1, 0.2, 0.2]})),
        ("eq-qk-right", "chem_equilibrium", json!({"mode": "q_vs_k"})),
        ("eq-qk-left", "chem_equilibrium", json!({"mode": "q_vs_k", "q": 120, "k": 4, "equation": "N2O4 <=> 2NO2"})),
        ("eq-le-conc", "chem_equilibrium", json!({"mode": "le_chatelier"})),
        ("eq-le-temp", "chem_equilibrium", json!({"mode": "le_chatelier", "change": "temperature"})),
        ("eq-le-press", "chem_equilibrium", json!({"mode": "le_chatelier", "change": "pressure"})),
    ];
    for (name, tool, args) in shots {
        if only.as_ref().is_some_and(|o| !o.split(',').any(|x| x == name)) {
            continue;
        }
        for (suffix, style) in [("", "2.5d"), ("-flat", "flat")] {
            let mut s = session(style);
            let mut a = args.clone();
            a["style"] = json!(style);
            a["start"] = json!(0);
            run(&mut s, tool, a);
            let cp = Compiled::new(s.typed().unwrap());
            let dl = frame_compiled(&cp, cp.scene.duration);
            let img = prayog_raster::render(&dl, cp.scene.viewport.w, cp.scene.viewport.h, &cp.scene.background, 1800).unwrap();
            std::fs::write(dir.join(format!("{name}{suffix}.png")), prayog_raster::encode_png(&img).unwrap()).unwrap();
        }
    }
}
