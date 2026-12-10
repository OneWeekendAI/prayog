//! Chemistry P4 (`chem_acidbase`, `chem_solutions`): closed-form checks (pH of strong and weak acids, exact titration curves,
//! Henderson-Hasselbalch, freezing-point depression, dilution, Ksp), tool data, errors, lint in both looks and the registry.
//! `SHOWCASE=1` renders every mode in both looks to projects/chemistry/showcase/ (gitignored).
use prayog_core::{frame_compiled, Compiled, Scene};
use prayog_tools::chemistry::solution as so;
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

#[test]
fn strong_and_weak_acid_ph() {
    close(so::ph_of(so::strong_acid_h(0.1)), 1.00, 0.005, "0.1 M HCl");
    close(so::ph_of(so::weak_acid_h(0.1, 1.8e-5)), 2.87, 0.01, "0.1 M CH3COOH");
    // the exact answer agrees with the sqrt(Ka c) estimate to 0.01 here
    close(so::ph_of(so::weak_acid_h(0.1, 1.8e-5)), -(1.8e-6f64).sqrt().log10(), 0.01, "estimate");
    close(so::ionised_fraction(0.1, 1.8e-5) * 100.0, 1.33, 0.01, "% ionised");
    // water term: a 1e-8 M strong acid is just below 7, not 8
    close(so::ph_of(so::strong_acid_h(1e-8)), 6.98, 0.005, "dilute strong acid");
    let d = data("chem_acidbase", json!({"mode": "strength"}));
    close(d["ph_strong"].as_f64().unwrap(), 1.0, 0.005, "tool strong");
    close(d["ph_weak"].as_f64().unwrap(), 2.87, 0.01, "tool weak");
    let d = data("chem_acidbase", json!({"mode": "ph_scale", "h": 1e-3}));
    close(d["ph"].as_f64().unwrap(), 3.0, 1e-9, "pH from [H+]");
    close(d["ph"].as_f64().unwrap() + d["poh"].as_f64().unwrap(), 14.0, 1e-9, "pH + pOH");
    close(d["h"].as_f64().unwrap() * d["oh"].as_f64().unwrap(), 1e-14, 1e-20, "Kw");
}

#[test]
fn titration_curves_by_charge_balance() {
    // 25 mL of 0.1 M CH3COOH with 0.1 M NaOH
    let d = data("chem_acidbase", json!({"mode": "titration", "analyte": "weak_acid", "ka": 1.8e-5}));
    close(d["eq_volumes"][0].as_f64().unwrap(), 25.0, 1e-9, "equivalence volume");
    close(d["ph_eq"][0].as_f64().unwrap(), 8.72, 0.005, "pH at equivalence");
    close(d["half_eq"][0][0].as_f64().unwrap(), 12.5, 1e-9, "half-equivalence volume");
    close(d["half_eq"][0][1].as_f64().unwrap(), 4.74, 0.01, "half-equivalence pH = pKa");
    close(d["pkas"][0].as_f64().unwrap(), 4.745, 0.001, "pKa");
    close(d["ph_initial"].as_f64().unwrap(), 2.87, 0.01, "start");
    // strong-strong: pH 7.00 at equivalence, 1.00 at the start, 12.30 with 25 mL excess base
    let d = data("chem_acidbase", json!({"mode": "titration", "analyte": "strong_acid"}));
    close(d["ph_eq"][0].as_f64().unwrap(), 7.0, 1e-6, "strong-strong equivalence");
    close(d["ph_initial"].as_f64().unwrap(), 1.0, 0.005, "strong start");
    assert!(d["half_eq"].as_array().unwrap().is_empty() && d["buffer_regions"].as_array().unwrap().is_empty());
    let t = so::Titration { kind: so::Kind::StrongAcid, ca: 0.1, va: 25.0, ct: 0.1 };
    close(t.ph(50.0), 14.0 + (0.025f64 * 0.1 / 0.075).log10(), 1e-6, "excess base");
    // weak base with strong acid: NH3 equivalence is acidic (pH 5.28), half-equivalence pH = pKa of NH4+ = 9.25
    let d = data("chem_acidbase", json!({"mode": "titration", "analyte": "weak_base", "kb": 1.8e-5}));
    close(d["ph_eq"][0].as_f64().unwrap(), 5.28, 0.01, "weak base equivalence");
    close(d["half_eq"][0][1].as_f64().unwrap(), 9.26, 0.01, "NH4+ pKa");
    // diprotic: the half-equivalence points read pKa1 and pKa2 (well separated)
    let d = data("chem_acidbase", json!({"mode": "titration", "analyte": "diprotic", "ka": 1e-4, "ka2": 1e-9}));
    close(d["eq_volumes"][1].as_f64().unwrap(), 50.0, 1e-9, "second equivalence");
    close(d["half_eq"][0][1].as_f64().unwrap(), 4.0, 0.03, "pKa1");
    close(d["half_eq"][1][1].as_f64().unwrap(), 9.0, 0.03, "pKa2");
    // the curve rises monotonically
    let t = so::Titration { kind: so::Kind::WeakAcid(1.8e-5), ca: 0.1, va: 25.0, ct: 0.1 };
    let mut prev = -1.0;
    for k in 0..100 {
        let p = t.ph(k as f64 * 0.5);
        assert!(p > prev, "monotone at {k}");
        prev = p;
    }
    // indicators: phenolphthalein suits the weak-acid titration, methyl orange does not
    let d = data("chem_acidbase", json!({"mode": "titration", "indicator": "phenolphthalein"}));
    assert_eq!(d["indicator_ok"], true);
    let d = data("chem_acidbase", json!({"mode": "titration", "indicator": "methyl orange"}));
    assert_eq!(d["indicator_ok"], false);
}

#[test]
fn henderson_hasselbalch_buffer() {
    close(so::henderson(4.76, 0.1, 0.1), 4.76, 1e-12, "equal amounts: pH = pKa");
    close(so::henderson(4.76, 1.0, 0.1), 5.76, 1e-12, "ratio 10");
    let d = data("chem_acidbase", json!({"mode": "buffer", "pka": 4.76, "acid_m": 0.1, "base_m": 0.1, "added": 0.01}));
    close(d["ph_buffer"].as_f64().unwrap(), 4.76, 1e-9, "buffer pH");
    close(d["ph_after"].as_f64().unwrap(), 4.76 + (0.09f64 / 0.11).log10(), 1e-9, "after 0.01 M HCl");
    close(d["ph_water_after"].as_f64().unwrap(), 2.0, 0.005, "water after 0.01 M HCl");
    let d = data("chem_acidbase", json!({"mode": "buffer", "added": -0.01}));
    close(d["ph_water_after"].as_f64().unwrap(), 12.0, 0.005, "water after base");
}

#[test]
fn colligative_dilution_and_ksp() {
    // 1 m NaCl: i = 2, delta Tf = 2 x 1.86 x 1 = 3.72 K, delta Tb = 1.024 K
    let d = data("chem_solutions", json!({"mode": "colligative", "solute": "NaCl", "molality": 1.0}));
    close(d["delta_tf"].as_f64().unwrap(), 3.72, 1e-9, "freezing depression");
    close(d["delta_tb"].as_f64().unwrap(), 1.024, 1e-9, "boiling elevation");
    close(d["tf"].as_f64().unwrap(), -3.72, 1e-9, "freezing point");
    // glucose (i = 1), 0.1 M at 25 C: 2.44 atm
    let d = data("chem_solutions", json!({"mode": "colligative", "solute": "glucose", "molality": 0.1, "temp_c": 25}));
    close(d["osmotic_atm"].as_f64().unwrap(), 0.1 * 0.082057 * 298.15, 1e-3, "osmotic pressure");
    // dilution: 1.000 M (29.22 g NaCl in 500 mL) to 0.25 M, 400 mL: V1 = 100 mL, water 300 mL
    let d = data("chem_solutions", json!({"mode": "concentration"}));
    close(d["molarity"].as_f64().unwrap(), 1.0, 1e-3, "molarity");
    close(d["v1_ml"].as_f64().unwrap(), 100.0, 0.05, "V1");
    close(d["water_ml"].as_f64().unwrap(), 300.0, 0.05, "water");
    close(d["mass_percent"].as_f64().unwrap(), 100.0 * 29.22 / 500.0, 1e-9, "mass %");
    close(d["ppm"].as_f64().unwrap(), 1e6 * 29.22 / 500.0, 1e-6, "ppm");
    let d = data("chem_solutions", json!({"mode": "concentration", "solute": "NaCl", "mass_g": 5.844, "volume_ml": 1000, "target_m": 0.05, "final_ml": 250}));
    close(d["v1_ml"].as_f64().unwrap(), 125.0, 0.01, "C1V1 = C2V2: 0.1 x V1 = 0.05 x 250");
    // AgCl: s = sqrt(Ksp) = 1.34e-5 M; with 0.1 M Cl- it is Ksp / 0.1 = 1.8e-9 M
    close(so::ksp_solubility(1.8e-10, 1, 1), 1.342e-5, 1e-8, "AgCl s");
    let d = data("chem_solutions", json!({"mode": "ksp", "salt": "AgCl", "common_m": 0.1}));
    close(d["solubility"].as_f64().unwrap(), 1.342e-5, 1e-8, "tool s");
    close(d["solubility_common"].as_f64().unwrap() / 1.8e-9, 1.0, 1e-3, "common-ion s");
    // Ag2CrO4: s = (Ksp / 4)^(1/3)
    close(so::ksp_solubility(1.1e-12, 2, 1) / (1.1e-12f64 / 4.0).cbrt(), 1.0, 1e-12, "Ag2CrO4");
    // Q against Ksp
    assert_eq!(data("chem_solutions", json!({"mode": "ksp", "cation_m": 1e-4, "anion_m": 1e-4}))["precipitate"], true);
    assert_eq!(data("chem_solutions", json!({"mode": "ksp", "cation_m": 1e-6, "anion_m": 1e-6}))["precipitate"], false);
    // solubility curves and crystallisation: 100 g KNO3 at 60 C cools to 20 C: 100 - 31.6 = 68.4 g crystallise
    let d = data("chem_solutions", json!({"mode": "solubility", "salt": "KNO3", "temperature": 60, "cool_to": 20, "mass": 100}));
    close(d["solubility_t2"].as_f64().unwrap(), 31.6, 1e-9, "KNO3 at 20 C");
    close(d["crystallises_g"].as_f64().unwrap(), 68.4, 1e-9, "crystals");
    assert_eq!(d["state"], "unsaturated");
}

#[test]
fn errors_are_clear() {
    let mut s = session("2.5d");
    assert!(fail(&mut s, "chem_acidbase", json!({"mode": "bogus"})).contains("unknown mode"));
    assert!(fail(&mut s, "chem_acidbase", json!({"mode": "ph_scale", "ph": 15})).contains("0 to 14"));
    assert!(fail(&mut s, "chem_acidbase", json!({"mode": "ph_scale", "ph": 3, "h": 0.1})).contains("not both"));
    assert!(fail(&mut s, "chem_acidbase", json!({"mode": "strength", "conc": -1})).contains("positive"));
    assert!(fail(&mut s, "chem_acidbase", json!({"mode": "titration", "analyte": "weird"})).contains("unknown analyte"));
    assert!(fail(&mut s, "chem_acidbase", json!({"mode": "titration", "indicator": "tea"})).contains("unknown indicator"));
    assert!(fail(&mut s, "chem_acidbase", json!({"mode": "titration", "analyte": "strong_acid", "ka": 1e-5})).contains("ka is for"));
    assert!(fail(&mut s, "chem_acidbase", json!({"mode": "titration", "analyte": "diprotic", "ka": 1e-5, "ka2": 1e-3})).contains("smaller"));
    assert!(fail(&mut s, "chem_acidbase", json!({"mode": "buffer", "added": 0.5})).contains("capacity"));
    assert!(fail(&mut s, "chem_acidbase", json!({"mode": "buffer", "volume": 5})).contains("titration"));
    assert!(fail(&mut s, "chem_acidbase", json!({"mode": "indicator", "indicators": ["tea"]})).contains("unknown indicator"));
    assert!(fail(&mut s, "chem_solutions", json!({"mode": "solubility", "salts": ["XYZ"]})).contains("unknown salt"));
    assert!(fail(&mut s, "chem_solutions", json!({"mode": "solubility", "cool_to": 120})).contains("0 and 100"));
    assert!(fail(&mut s, "chem_solutions", json!({"mode": "concentration", "target_m": 5})).contains("diluting"));
    assert!(fail(&mut s, "chem_solutions", json!({"mode": "colligative", "solute": "Xyz"})).contains("van 't Hoff"));
    assert!(fail(&mut s, "chem_solutions", json!({"mode": "ksp", "salt": "NaCl"})).contains("unknown salt"));
    assert!(fail(&mut s, "chem_solutions", json!({"mode": "ksp", "common_ion": "cation"})).contains("common_m"));
    assert!(fail(&mut s, "chem_solutions", json!({"mode": "ksp", "molality": 1})).contains("colligative"));
}

fn all_cases() -> Vec<(&'static str, Value)> {
    vec![
        ("chem_acidbase", json!({"mode": "ph_scale"})),
        ("chem_acidbase", json!({"mode": "ph_scale", "ph": 11.2, "substances": false})),
        ("chem_acidbase", json!({"mode": "ph_scale", "h": 2e-8})),
        ("chem_acidbase", json!({"mode": "strength"})),
        ("chem_acidbase", json!({"mode": "strength", "conc": 0.01, "ka": 1e-3})),
        ("chem_acidbase", json!({"mode": "titration"})),
        ("chem_acidbase", json!({"mode": "titration", "analyte": "weak_acid", "indicator": "phenolphthalein", "apparatus": true})),
        ("chem_acidbase", json!({"mode": "titration", "analyte": "strong_acid", "indicator": "bromothymol blue", "apparatus": true, "volume": 20})),
        ("chem_acidbase", json!({"mode": "titration", "analyte": "strong_acid", "indicator": "methyl orange"})),
        ("chem_acidbase", json!({"mode": "titration", "analyte": "weak_base", "indicator": "methyl red"})),
        ("chem_acidbase", json!({"mode": "titration", "analyte": "weak_base", "apparatus": true})),
        ("chem_acidbase", json!({"mode": "titration", "analyte": "diprotic", "ka": 1e-4, "ka2": 1e-9})),
        ("chem_acidbase", json!({"mode": "buffer"})),
        ("chem_acidbase", json!({"mode": "buffer", "pka": 9.25, "acid_m": 0.2, "base_m": 0.1, "added": -0.03})),
        ("chem_acidbase", json!({"mode": "indicator"})),
        ("chem_acidbase", json!({"mode": "indicator", "ph": 6.8, "indicators": ["litmus", "bromothymol blue"]})),
        ("chem_solutions", json!({"mode": "solubility"})),
        ("chem_solutions", json!({"mode": "solubility", "salt": "NaCl", "temperature": 90, "cool_to": 10, "mass": 40})),
        ("chem_solutions", json!({"mode": "solubility", "salts": ["KNO3", "Ce2(SO4)3"], "temperature": 50, "cool_to": 50})),
        ("chem_solutions", json!({"mode": "concentration"})),
        ("chem_solutions", json!({"mode": "concentration", "solute": "C6H12O6", "mass_g": 18, "volume_ml": 250, "density": 1.02, "target_m": 0.1, "final_ml": 1000})),
        ("chem_solutions", json!({"mode": "colligative"})),
        ("chem_solutions", json!({"mode": "colligative", "solute": "glucose", "molality": 0.5, "molarity": 0.48, "temp_c": 37})),
        ("chem_solutions", json!({"mode": "colligative", "solute": "CaCl2", "molality": 3})),
        ("chem_solutions", json!({"mode": "ksp"})),
        ("chem_solutions", json!({"mode": "ksp", "salt": "AgCl", "common_m": 0.1, "cation_m": 1e-5, "anion_m": 1e-6})),
        ("chem_solutions", json!({"mode": "ksp", "salt": "CaF2", "common_m": 0.01, "common_ion": "cation"})),
        ("chem_solutions", json!({"mode": "ksp", "ksp": 2e-14, "ions": [2, 1], "salt": "M2X"})),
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
    for (tool, args) in [("chem_acidbase", json!({})), ("chem_solutions", json!({}))] {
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
    // formulas are \ce
    let mut s = session("2.5d");
    run(&mut s, "chem_solutions", json!({"id": "x", "mode": "ksp"}));
    let eq = s.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == "x_eq").cloned().unwrap();
    assert_eq!(eq["tex"], "\\ce{AgCl(s) <=> Ag+ + Cl-}");
}

#[test]
fn chem_count() {
    let names: Vec<&str> = prayog_tools::registry().iter().filter(|t| t.toolset == "chemistry").map(|t| t.name).collect();
    assert_eq!(&names[6..8], ["chem_acidbase", "chem_solutions"]);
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
        ("en-profile-exo", "chem_energy", json!({"mode": "profile", "delta_h": -92, "ea": 80, "catalyst_ea": 50})),
        ("en-profile-endo", "chem_energy", json!({"mode": "profile", "delta_h": 40, "ea": 90, "catalyst_ea": 60})),
        ("en-profile-inter", "chem_energy", json!({"mode": "profile", "delta_h": -60, "ea": 100, "intermediate": true, "catalyst_ea": 70})),
        ("en-profile-plain", "chem_energy", json!({"mode": "profile"})),
        ("ab-scale", "chem_acidbase", json!({"mode": "ph_scale"})),
        ("ab-scale-basic", "chem_acidbase", json!({"mode": "ph_scale", "ph": 11.2})),
        ("ab-strength", "chem_acidbase", json!({"mode": "strength"})),
        ("ab-titr-weak", "chem_acidbase", json!({"mode": "titration", "analyte": "weak_acid", "indicator": "phenolphthalein", "apparatus": true})),
        ("ab-titr-strong", "chem_acidbase", json!({"mode": "titration", "analyte": "strong_acid", "indicator": "bromothymol blue"})),
        ("ab-titr-base", "chem_acidbase", json!({"mode": "titration", "analyte": "weak_base", "indicator": "methyl red"})),
        ("ab-titr-dip", "chem_acidbase", json!({"mode": "titration", "analyte": "diprotic", "ka": 1e-4, "ka2": 1e-9})),
        ("ab-buffer", "chem_acidbase", json!({"mode": "buffer"})),
        ("ab-indicator", "chem_acidbase", json!({"mode": "indicator", "ph": 6.8})),
        ("so-solubility", "chem_solutions", json!({"mode": "solubility", "salt": "KNO3", "temperature": 80, "cool_to": 20})),
        ("so-solubility-nacl", "chem_solutions", json!({"mode": "solubility", "salt": "NaCl", "temperature": 90, "cool_to": 10, "mass": 40})),
        ("so-conc", "chem_solutions", json!({"mode": "concentration"})),
        ("so-colligative", "chem_solutions", json!({"mode": "colligative"})),
        ("so-colligative-cacl2", "chem_solutions", json!({"mode": "colligative", "solute": "CaCl2", "molality": 2})),
        ("so-ksp", "chem_solutions", json!({"mode": "ksp", "common_m": 0.1})),
        ("so-ksp-caf2", "chem_solutions", json!({"mode": "ksp", "salt": "CaF2", "cation_m": 1e-4, "anion_m": 1e-4})),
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
