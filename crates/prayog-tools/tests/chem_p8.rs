//! Chemistry P8 (polish): a lint that no readout text in any chemistry tool holds a plain-text formula, the "°C" sign, and the
//! automatic electrode swap in `chem_cell`.
use prayog_tools::{call, Session};
use serde_json::{json, Value};

fn session(style: &str) -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "rect": [0, 0, 1280, 720], "ground": false, "axes": false, "scale_bar": false, "axis_labels": false, "style": style, "start": 0})).unwrap();
    s
}

fn texts(s: &Session) -> Vec<String> {
    s.scene()["objects"].as_array().unwrap().iter().filter(|o| o["type"] == "text").filter_map(|o| o["text"].as_str().map(String::from)).collect()
}

/// Words that look like a formula to the lint but are not: reaction-type names and the like.
const WORDS: [&str; 19] = ["SN1", "SN2", "E1", "E2", "E1cB", "3D", "2D", "1D", "AB2", "AB3", "AB4", "AB5", "AB6", "AX2E2", "V1", "V2", "R1", "R2", "R3"];

/// Why `text` holds a formula that should have been typeset with `\ce`, if it does: an element symbol directly followed by a
/// digit (KNO3, CH2CH3), a mass number before a symbol (13C, 35Cl+), or a bare ion (H+, Na+).
fn bare_formula(text: &str) -> Option<String> {
    for raw in text.split(|c: char| c.is_whitespace() || c == '/' || c == '=' || c == ',' || c == ';') {
        let w = raw.trim_matches(|c: char| "()[]{}.:'\"".contains(c));
        if w.is_empty() || WORDS.contains(&w) {
            continue;
        }
        let ch: Vec<char> = w.chars().collect();
        let mut i = 0;
        while i < ch.len() {
            if ch[i].is_ascii_uppercase() {
                let mut j = i + 1;
                if j < ch.len() && ch[j].is_ascii_lowercase() {
                    j += 1;
                }
                if j < ch.len() && (ch[j].is_ascii_digit() || (ch[j] == '+' && j + 1 == ch.len() && (i == 0 || !ch[i - 1].is_ascii_alphabetic()))) {
                    return Some(format!("{w:?} in {text:?}"));
                }
                if i > 0 && ch[i - 1].is_ascii_digit() && (i == 1 || !ch[i - 2].is_ascii_alphabetic()) && j > i && ch.iter().take(i).all(|c| c.is_ascii_digit()) && j - i <= 2 {
                    return Some(format!("{w:?} in {text:?}"));
                }
            }
            i += 1;
        }
    }
    None
}

/// Maths written as plain text: a caret ("x^2") or a bare subscript-zero symbol ("Q0", "K0", "[A]0"); these are typeset instead.
fn plain_maths(text: &str) -> Option<String> {
    if text.contains('^') {
        return Some(format!("caret in {text:?}"));
    }
    for raw in text.split(|c: char| c.is_whitespace() || c == '=' || c == ',' || c == ';' || c == ':') {
        let w = raw.trim_matches(|c: char| "()".contains(c));
        let ch: Vec<char> = w.chars().collect();
        if (ch.len() == 2 && ch[0].is_ascii_uppercase() && ch[1] == '0') || w.ends_with("]0") {
            return Some(format!("{w:?} in {text:?}"));
        }
    }
    None
}

/// A temperature written with a bare "C" (25 C, 100 C) instead of "°C". Coulombs ("Q = 965 C") are allowed after "=".
fn bare_celsius(text: &str) -> Option<String> {
    let w: Vec<&str> = text.split_whitespace().collect();
    for i in 1..w.len() {
        let unit = w[i].trim_matches(|c: char| ",.:;)".contains(c));
        if unit == "C" && w[i - 1].trim_start_matches('-').chars().next().is_some_and(|c| c.is_ascii_digit()) && !text.contains("Q = ") {
            return Some(format!("bare C in {text:?}"));
        }
    }
    None
}

#[test]
fn lint_catches_plain_formulas() {
    for bad in ["KNO3", "[N2O4] rises", "CH3+", "35Cl+ 37Cl+", "13C", "H+ adds", "CH2CH3"] {
        assert!(bare_formula(bad).is_some(), "{bad}");
    }
    for bad in ["-46 x^2 + 100 x - 50 = 0", "Q0 = 0.5", "K0 = 3", "[A]0 - kt", "rate = k [A]^n"] {
        assert!(plain_maths(bad).is_some(), "{bad}");
    }
    assert!(plain_maths("x = 0.5 M (quadratic)").is_none());
    for ok in ["SN2 step", "pH 7", "E° = 1.10 V", "3D model", "step 2: the base takes H", "boiling point (°C)", "25 °C", "n = 2"] {
        assert!(bare_formula(ok).is_none(), "{ok}: {:?}", bare_formula(ok));
    }
}

fn cases() -> Vec<(&'static str, Value)> {
    let modes: [(&str, &[&str]); 19] = [
        ("chem_acidbase", &["ph_scale", "strength", "titration", "buffer", "indicator"]),
        ("chem_bonding", &["ionic", "covalent", "metallic", "compare"]),
        ("chem_cell", &["galvanic", "series", "nernst", "electrolysis", "concentration_cell"]),
        ("chem_config", &["config", "boxes", "aufbau", "energy", "quantum"]),
        ("chem_energy", &["profile", "hess", "bond_enthalpy"]),
        ("chem_equilibrium", &["approach", "ice", "q_vs_k", "le_chatelier"]),
        ("chem_functional", &["table", "name", "homologous"]),
        ("chem_imf", &["london", "dipole", "hbond", "compare"]),
        ("chem_isomer", &["structural", "geometric", "optical", "conformers"]),
        ("chem_kinetics", &["concentration", "rate_law", "arrhenius", "distribution", "collision"]),
        ("chem_lattice", &["unit_cell", "ionic", "density", "packing"]),
        ("chem_mechanism", &["sn2", "sn1", "e1", "e2", "electrophilic_addition", "nucleophilic_addition", "esterification", "radical_substitution"]),
        ("chem_molecule", &["lewis", "vsepr", "hybrid", "polarity"]),
        ("chem_orbital", &["shapes", "radial", "density", "quantum"]),
        ("chem_periodic", &["table", "trend", "trend_graph", "element"]),
        ("chem_phase", &["diagram", "path", "heating_curve"]),
        ("chem_reaction", &["balance", "moles", "limiting"]),
        ("chem_solutions", &["solubility", "concentration", "colligative", "ksp"]),
        ("chem_spectra", &["emission", "ir", "mass", "nmr"]),
    ];
    let mut v = vec![];
    for (t, ms) in modes {
        for m in ms {
            v.push((t, json!({"mode": m})));
        }
    }
    for m in ["C2H4", "C2H2", "C2H6", "CH3OH", "CH3COOH", "C6H6", "HCN"] {
        v.push(("chem_molecule", json!({"mode": "skeletal", "molecule": m})));
    }
    for c in ["NaCl", "MgO", "CaCl2", "LiF"] {
        v.push(("chem_bonding", json!({"mode": "ionic", "compound": c})));
    }
    for e in ["NaCl", "KBr", "KI", "MgCl2", "PbBr2", "CuCl2", "CuSO4", "AgNO3", "ZnSO4", "Na2SO4", "H2SO4"] {
        v.push(("chem_cell", json!({"mode": "electrolysis", "electrolyte": e})));
    }
    v.push(("chem_cell", json!({"mode": "electrolysis", "electrolyte": "NaCl", "molten": true})));
    for (md, ms) in [("ir", ["ethanol", "ethanoic acid", "propanone", "ethylamine"].as_slice()), ("mass", ["ethanol", "propanone", "chloromethane"].as_slice()), ("nmr", ["ethanol", "ethyl ethanoate", "propanone"].as_slice())] {
        for m in ms {
            v.push(("chem_spectra", json!({"mode": md, "molecule": m})));
        }
    }
    for e in ["He", "Na", "Hg", "all"] {
        v.push(("chem_spectra", json!({"mode": "emission", "element": e})));
    }
    for sb in ["water", "co2"] {
        for md in ["diagram", "path", "heating_curve"] {
            v.push(("chem_phase", json!({"mode": md, "substance": sb})));
        }
    }
    for m in ["water", "HF", "NH3"] {
        v.push(("chem_imf", json!({"mode": "hbond", "molecule": m})));
    }
    for sr in ["noble", "alkanes"] {
        v.push(("chem_imf", json!({"mode": "london", "series": sr})));
    }
    v
}

#[test]
fn no_readout_in_any_chemistry_tool_has_a_plain_text_formula() {
    let mut bad: Vec<String> = vec![];
    for (tool, args) in cases() {
        let mut s = session("2.5d");
        let mut a = args.clone();
        a["style"] = json!("2.5d");
        if let Err(e) = call(&mut s, tool, a) {
            bad.push(format!("{tool} {args}: error {e}"));
            continue;
        }
        for t in texts(&s) {
            if let Some(w) = bare_formula(&t) {
                bad.push(format!("{tool} {args}: {w}"));
            }
            // maths typesetting is swept so far in the equilibrium, kinetics and mechanism tools
            if let Some(w) = plain_maths(&t).filter(|_| ["chem_equilibrium", "chem_kinetics", "chem_mechanism"].contains(&tool)) {
                bad.push(format!("{tool} {args}: {w}"));
            }
            if let Some(w) = bare_celsius(&t) {
                bad.push(format!("{tool} {args}: {w}"));
            }
        }
    }
    bad.sort();
    bad.dedup();
    assert!(bad.is_empty(), "{} plain-text formulas:\n{}", bad.len(), bad.join("\n"));
}

fn data(tool: &str, args: Value) -> (Session, Value) {
    let mut s = session("2.5d");
    let d = call(&mut s, tool, args.clone()).unwrap_or_else(|e| panic!("{tool} {args}: {e}")).data;
    (s, d)
}

#[test]
fn cell_swaps_electrodes_when_the_cathode_has_the_lower_potential() {
    for mode in ["galvanic", "nernst", "series"] {
        let (s, d) = data("chem_cell", json!({"mode": mode, "anode": "Cu", "cathode": "Zn"}));
        assert_eq!(d["swapped"], true, "{mode}");
        assert_eq!(d["anode"], "Zn", "{mode}");
        assert_eq!(d["cathode"], "Cu", "{mode}");
        assert!((d["e0_cell"].as_f64().unwrap() - 1.10).abs() < 0.01, "{mode}: {}", d["e0_cell"]);
        assert!(texts(&s).iter().any(|t| t == "swapped so E°cell > 0"), "{mode}: {:?}", texts(&s));
        let (s2, d2) = data("chem_cell", json!({"mode": mode, "anode": "Zn", "cathode": "Cu"}));
        assert_eq!(d2["swapped"], false);
        assert!(!texts(&s2).iter().any(|t| t.contains("swapped")));
    }
    // concentrations follow the electrodes they were given for
    let (_, a) = data("chem_cell", json!({"anode": "Cu", "cathode": "Zn", "anode_m": 1, "cathode_m": 0.01}));
    let (_, b) = data("chem_cell", json!({"anode": "Zn", "cathode": "Cu", "anode_m": 0.01, "cathode_m": 1}));
    assert!((a["e_cell"].as_f64().unwrap() - b["e_cell"].as_f64().unwrap()).abs() < 1e-12);
    // two electrodes with the same E° still make no cell
    let mut s = session("2.5d");
    assert!(call(&mut s, "chem_cell", json!({"anode": "Cu", "cathode": "Cu"})).unwrap_err().to_string().contains("not spontaneous"));
}

/// `SHOWCASE=1`: renders the images this phase changed (2.5D look) to `SHOWCASE_DIR` (default projects/chemistry/showcase).
#[test]
fn showcase_images() {
    if std::env::var("SHOWCASE").is_err() {
        return;
    }
    let dir = std::env::var("SHOWCASE_DIR").map(std::path::PathBuf::from).unwrap_or_else(|_| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../projects/chemistry/showcase"));
    std::fs::create_dir_all(&dir).unwrap();
    let only = std::env::var("SHOWCASE_ONLY").ok();
    let list: Vec<(&str, &str, Value)> = vec![
        ("mech-hbr-ethene", "chem_mechanism", json!({"mode": "electrophilic_addition"})),
        ("mech-hbr-propene", "chem_mechanism", json!({"mode": "electrophilic_addition", "alkene": "propene"})),
        ("mech-ester", "chem_mechanism", json!({"mode": "esterification"})),
        ("mech-sn1", "chem_mechanism", json!({"mode": "sn1"})),
        ("mech-radical", "chem_mechanism", json!({"mode": "radical_substitution"})),
        ("cell-swapped", "chem_cell", json!({"mode": "galvanic", "anode": "Cu", "cathode": "Zn"})),
        ("cell-conc", "chem_cell", json!({"mode": "concentration_cell"})),
        ("cell-electro", "chem_cell", json!({"mode": "electrolysis", "electrolyte": "CuSO4"})),
        ("spectra-mass", "chem_spectra", json!({"mode": "mass", "molecule": "chloromethane"})),
        ("spectra-mass-ethanol", "chem_spectra", json!({"mode": "mass", "molecule": "ethanol"})),
        ("spectra-nmr", "chem_spectra", json!({"mode": "nmr", "molecule": "ethyl ethanoate"})),
        ("acidbase-ph", "chem_acidbase", json!({"mode": "ph_scale"})),
        ("acidbase-strength", "chem_acidbase", json!({"mode": "strength"})),
        ("bonding-mgo", "chem_bonding", json!({"mode": "ionic", "compound": "MgO"})),
        ("imf-alkanes", "chem_imf", json!({"mode": "london", "series": "alkanes"})),
        ("imf-hbond", "chem_imf", json!({"mode": "hbond"})),
        ("eq-ice", "chem_equilibrium", json!({"mode": "ice"})),
        ("eq-le", "chem_equilibrium", json!({"mode": "le_chatelier"})),
        ("rx-limiting", "chem_reaction", json!({"mode": "limiting"})),
        ("sol-solubility", "chem_solutions", json!({"mode": "solubility"})),
        ("sol-conc", "chem_solutions", json!({"mode": "concentration"})),
        ("iso-optical", "chem_isomer", json!({"mode": "optical"})),
        ("fg-table", "chem_functional", json!({"mode": "table"})),
        ("lattice-ionic", "chem_lattice", json!({"mode": "ionic"})),
        ("phase-both", "chem_phase", json!({"mode": "diagram", "substance": "both"})),
    ];
    for (name, tool, args) in list {
        if only.as_ref().is_some_and(|o| !o.split(',').any(|x| name.contains(x))) {
            continue;
        }
        let style = std::env::var("SHOWCASE_STYLE").unwrap_or_else(|_| "2.5d".into());
        let mut s = session(&style);
        let mut a = args.clone();
        a["style"] = json!(style);
        a["start"] = json!(0);
        if let Err(e) = call(&mut s, tool, a) {
            eprintln!("showcase {name}: {e}");
            continue;
        }
        let cp = prayog_core::Compiled::new(s.typed().unwrap());
        let dl = prayog_core::frame_compiled(&cp, cp.scene.duration);
        let img = prayog_raster::render(&dl, cp.scene.viewport.w, cp.scene.viewport.h, &cp.scene.background, 1800).unwrap();
        std::fs::write(dir.join(format!("p8-{name}{}.png", if style == "2.5d" { String::new() } else { format!("-{style}") })), prayog_raster::encode_png(&img).unwrap()).unwrap();
    }
}
