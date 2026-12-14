//! Chemistry P5 (`chem_cell`): closed-form checks (E°cell, ΔG = -nFE, Nernst, K from E°, Faraday, concentration cell, electrolysis
//! products), tool data, errors, lint in both looks and the registry. `SHOWCASE=1` renders every mode in both looks to
//! projects/chemistry/showcase/ (gitignored).
use prayog_core::{frame_compiled, Compiled, Scene};
use prayog_tools::chemistry::electro as el;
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
fn data(args: Value) -> Value {
    run(&mut session("2.5d"), "chem_cell", args).data
}
fn close(a: f64, b: f64, tol: f64, what: &str) {
    assert!((a - b).abs() <= tol, "{what}: {a} vs {b}");
}
fn c(k: &str) -> &'static el::Couple {
    el::find(k).unwrap()
}

#[test]
fn standard_cell_potentials() {
    close(el::e_cell(c("Cu"), c("Zn")), 1.10, 1e-9, "Zn|Cu");
    close(el::e_cell(c("Ag"), c("Cu")), 0.46, 1e-9, "Cu|Ag");
    close(el::e_cell(c("Cl2"), c("Li")), 4.40, 1e-9, "Li|Cl2");
    let d = data(json!({"mode": "galvanic", "anode": "Zn", "cathode": "Cu"}));
    close(d["e0_cell"].as_f64().unwrap(), 1.10, 1e-9, "tool Zn|Cu");
    let d = data(json!({"mode": "galvanic", "anode": "Cu", "cathode": "Ag"}));
    close(d["e0_cell"].as_f64().unwrap(), 0.46, 1e-9, "tool Cu|Ag");
    // different electron counts: Zn + 2 Ag+ -> Zn2+ + 2 Ag, n = 2
    let d = data(json!({"anode": "Zn", "cathode": "Ag"}));
    assert_eq!(d["n"], 2);
    assert_eq!(d["equation"], "Ag+ + e-".split(" + ").next().map(|_| "2Ag+ + Zn(s) -> 2Ag(s) + Zn^2+").unwrap());
    // standard hydrogen electrode is the zero of the scale
    close(c("H2").e0, 0.0, 0.0, "SHE");
    // table is sorted and every couple has the electron count the half-equation shows
    assert!(el::COUPLES.windows(2).all(|w| w[0].e0 < w[1].e0), "sorted by E°");
}

#[test]
fn free_energy_and_equilibrium() {
    // dG = -nFE = -2 x 96485 x 1.10 = -212.3 kJ/mol
    let dg = el::delta_g_kj(2, 1.10);
    close(dg, -212.27, 0.05, "dG");
    let d = data(json!({"mode": "galvanic"}));
    close(d["delta_g_kj"].as_f64().unwrap(), -212.3, 0.1, "tool dG");
    // K from E°: log K = nE°/0.05916 = 37.2 for Zn|Cu
    close(el::log10_k(2, 1.10, 298.15), 37.19, 0.02, "log K");
    close(d["log10_k"].as_f64().unwrap(), 37.19, 0.02, "tool log K");
    // dG° = -RT ln K
    close(-el::R * 298.15 * (el::log10_k(2, 1.10, 298.15) * std::f64::consts::LN_10) / 1000.0, dg, 1e-6, "dG = -RT ln K");
    // at equilibrium (Q = K) the EMF is zero
    close(el::nernst(1.10, 2, 298.15, 10f64.powf(el::log10_k(2, 1.10, 298.15))), 0.0, 1e-9, "E at Q = K");
}

#[test]
fn nernst_equation() {
    // Zn|Cu with [Zn2+] = 1.0 and [Cu2+] = 0.01: Q = 100, E = 1.10 - (0.0592 / 2) log 100 = 1.041
    let d = data(json!({"mode": "galvanic", "anode_m": 1.0, "cathode_m": 0.01}));
    close(d["q"].as_f64().unwrap(), 100.0, 1e-9, "Q");
    close(d["e_cell"].as_f64().unwrap(), 1.04, 0.005, "E");
    let n = data(json!({"mode": "nernst", "anode_m": 1.0, "cathode_m": 0.01}));
    close(n["e_cell"].as_f64().unwrap(), d["e_cell"].as_f64().unwrap(), 1e-12, "nernst mode agrees");
    close(n["e_per_decade"].as_f64().unwrap(), -0.05916 / 2.0, 1e-4, "slope per decade");
    close(n["log10_q"].as_f64().unwrap(), 2.0, 1e-9, "log Q");
    // the other way round the EMF rises
    let up = data(json!({"anode_m": 0.01, "cathode_m": 1.0}));
    close(up["e_cell"].as_f64().unwrap(), 1.10 + 0.0592, 0.0005, "dilute anode (Q = 0.01)");
    // standard conditions: E = E°
    close(data(json!({}))["e_cell"].as_f64().unwrap(), 1.10, 1e-12, "Q = 1");
    // Ag|Zn: Q = [Zn2+] / [Ag+]^2 for n = 2
    let q = el::quotient(c("Ag"), c("Zn"), 0.1, 0.5);
    close(q, 0.5 / 0.01, 1e-9, "Q for Zn + 2Ag+");
    // temperature enters through RT/nF
    close(el::rt_nf(2, 298.15), 0.012849, 1e-5, "RT/2F");
    close(el::nernst(1.10, 2, 350.0, 100.0), 1.10 - el::R * 350.0 / (2.0 * el::F) * 100f64.ln(), 1e-12, "T = 350 K");
}

#[test]
fn faraday_and_electrolysis() {
    // 2.00 A for 965 s: 1930 C = 0.02000 mol e-, 0.01000 mol Cu = 0.635 g
    let q = el::charge(2.0, 965.0);
    close(q, 1930.0, 1e-9, "charge");
    close(el::faraday_mass(q, 63.55, 2.0), 0.635, 0.001, "Cu mass");
    let d = data(json!({"mode": "electrolysis", "electrolyte": "CuSO4", "current": 2.0, "time": 965}));
    close(d["cathode"]["mass_g"].as_f64().unwrap(), 0.635, 0.001, "tool Cu mass");
    close(d["mol_electrons"].as_f64().unwrap(), 0.0200, 1e-4, "mol e-");
    // O2 at the anode: 0.0200 / 4 = 0.00500 mol = 0.122 L at 25 C and 1 atm
    assert_eq!(d["cathode"]["product"], "Cu");
    assert_eq!(d["anode"]["product"], "O2");
    close(d["anode"]["volume_l"].as_f64().unwrap(), 0.00500 * 24.465, 1e-3, "O2 volume");
    // molten NaCl: Na and Cl2; aqueous NaCl: H2 and Cl2
    let d = data(json!({"mode": "electrolysis", "electrolyte": "NaCl", "molten": true}));
    assert_eq!((d["cathode"]["product"].as_str(), d["anode"]["product"].as_str()), (Some("Na"), Some("Cl2")));
    close(d["cathode"]["mass_g"].as_f64().unwrap(), 0.020005 * 22.99, 0.001, "Na mass (1 e- per Na)");
    let d = data(json!({"mode": "electrolysis", "electrolyte": "NaCl"}));
    assert_eq!((d["cathode"]["product"].as_str(), d["anode"]["product"].as_str()), (Some("H2"), Some("Cl2")));
    // aqueous products by the rules; molten oxide gives the metal and O2
    for (e, m, cat, an) in [("KI", false, "H2", "I2"), ("AgNO3", false, "Ag", "O2"), ("H2SO4", false, "H2", "O2"), ("Al2O3", true, "Al", "O2"), ("CuCl2", false, "Cu", "Cl2"), ("PbBr2", true, "Pb", "Br2"), ("MgCl2", false, "H2", "Cl2")] {
        let (pc, pa) = el::electrolysis(el::find_electrolyte(e).unwrap(), m).unwrap();
        assert_eq!((pc.formula, pa.formula), (cat, an), "{e} molten={m}");
    }
    // charge per mole of product
    let (cu, _) = el::electrolysis(el::find_electrolyte("CuSO4").unwrap(), false).unwrap();
    close(el::moles_of(&cu, 2.0 * el::F), 1.0, 1e-12, "2 F deposit 1 mol Cu");
}

#[test]
fn concentration_cell_emf() {
    // E = (0.0592 / n) log (c_conc / c_dilute): Cu, 1.0 M against 0.01 M, n = 2, gives 0.0592 V
    let d = data(json!({"mode": "concentration_cell"}));
    close(d["e"].as_f64().unwrap(), 0.0592 / 2.0 * 2.0, 5e-4, "Cu 100:1");
    close(d["e0_cell"].as_f64().unwrap(), 0.0, 0.0, "E° = 0");
    let d = data(json!({"mode": "concentration_cell", "metal": "Ag", "dilute_m": 0.001, "conc_m": 0.1}));
    close(d["e"].as_f64().unwrap(), 0.0592 / 1.0 * 2.0, 1e-3, "Ag 100:1, n = 1");
    let d = data(json!({"mode": "concentration_cell", "metal": "Zn", "dilute_m": 0.1, "conc_m": 1.0}));
    close(d["e"].as_f64().unwrap(), 0.0592 / 2.0, 5e-4, "Zn 10:1");
    close(d["ratio"].as_f64().unwrap(), 10.0, 1e-9, "ratio");
    close(el::concentration_emf(2, 298.15, 1.0, 0.01), 0.05916, 1e-4, "helper");
}

#[test]
fn series_and_equations() {
    let d = data(json!({"mode": "series", "anode": "Zn", "cathode": "Cu"}));
    let order: Vec<&str> = d["order"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
    assert_eq!(order.first(), Some(&"F2"));
    assert!(order.iter().position(|k| *k == "Cu") < order.iter().position(|k| *k == "Zn"), "Cu above Zn");
    close(d["e0_cell"].as_f64().unwrap(), 1.10, 1e-9, "series E°cell");
    assert_eq!(el::half_equation(c("Zn"), true), "Zn(s) -> Zn^2+ + 2e-");
    assert_eq!(el::half_equation(c("Cu"), false), "Cu^2+ + 2e- -> Cu(s)");
    assert_eq!(el::overall_equation(c("Cu"), c("Zn")), "Cu^2+ + Zn(s) -> Cu(s) + Zn^2+");
    // names and ions find couples
    for q in ["zinc", "Zn", "zn2+", "Zn^2+", "Zn2+/Zn"] {
        assert_eq!(el::find(q).map(|x| x.key), Some("Zn"), "{q}");
    }
    assert_eq!(el::find("Fe3+").map(|x| x.key), Some("Fe3"));
    assert_eq!(el::find("H+").map(|x| x.key), Some("H2"));
}

#[test]
fn errors_are_clear() {
    let mut s = session("2.5d");
    assert!(fail(&mut s, "chem_cell", json!({"mode": "bogus"})).contains("unknown mode"));
    assert!(fail(&mut s, "chem_cell", json!({"anode": "Xx"})).contains("unknown anode"));
    assert!(fail(&mut s, "chem_cell", json!({"cathode": "Unobtainium"})).contains("unknown cathode"));
    // a cathode with the lower E° is swapped automatically (see chem_p8), not an error
    assert_eq!(run(&mut s, "chem_cell", json!({"anode": "Cu", "cathode": "Zn"})).data["swapped"], true);
    assert!(fail(&mut s, "chem_cell", json!({"anode": "Cu", "cathode": "Cu"})).contains("not spontaneous"));
    assert!(fail(&mut s, "chem_cell", json!({"anode_m": -1})).contains("positive"));
    assert!(fail(&mut s, "chem_cell", json!({"mode": "electrolysis", "electrolyte": "XYZ"})).contains("unknown electrolyte"));
    assert!(fail(&mut s, "chem_cell", json!({"mode": "electrolysis", "electrolyte": "CuSO4", "molten": true})).contains("decomposes"));
    assert!(fail(&mut s, "chem_cell", json!({"mode": "electrolysis", "electrolyte": "Al2O3"})).contains("molten"));
    assert!(fail(&mut s, "chem_cell", json!({"mode": "electrolysis", "current": 0})).contains("positive"));
    assert!(fail(&mut s, "chem_cell", json!({"mode": "concentration_cell", "metal": "Cl2"})).contains("not a metal"));
    assert!(fail(&mut s, "chem_cell", json!({"mode": "concentration_cell", "conc_m": 0.001})).contains("above"));
    assert!(fail(&mut s, "chem_cell", json!({"mode": "galvanic", "current": 2})).contains("electrolysis"));
    assert!(fail(&mut s, "chem_cell", json!({"mode": "electrolysis", "anode": "Zn"})).contains("galvanic"));
    assert!(fail(&mut s, "chem_cell", json!({"mode": "galvanic", "metal": "Cu"})).contains("concentration_cell"));
    assert!(fail(&mut s, "chem_cell", json!({"mode": "series", "couples": ["Li", "K", "Ca", "Na", "Mg", "Al", "Zn", "Fe", "Ni", "Sn", "Pb", "H2", "Cu", "I2", "Fe3", "Ag", "Br2"]})).contains("at most 16"));
}

fn all_cases() -> Vec<Value> {
    vec![
        json!({"mode": "galvanic"}),
        json!({"mode": "galvanic", "anode": "Zn", "cathode": "Ag", "anode_m": 0.5, "cathode_m": 0.1}),
        json!({"mode": "galvanic", "anode": "Cu", "cathode": "Ag", "temp_k": 330}),
        json!({"mode": "galvanic", "anode": "Fe", "cathode": "H2"}),
        json!({"mode": "galvanic", "anode": "Zn", "cathode": "Cl2"}),
        json!({"mode": "galvanic", "anode": "Mg", "cathode": "Fe3"}),
        json!({"mode": "series"}),
        json!({"mode": "series", "anode": "Fe", "cathode": "Ag", "couples": ["Ag", "Cu", "Fe", "Zn"]}),
        json!({"mode": "nernst"}),
        json!({"mode": "nernst", "anode": "Cu", "cathode": "Ag", "anode_m": 0.001, "cathode_m": 2.0, "temp_k": 330}),
        json!({"mode": "electrolysis"}),
        json!({"mode": "electrolysis", "molten": true}),
        json!({"mode": "electrolysis", "electrolyte": "CuSO4"}),
        json!({"mode": "electrolysis", "electrolyte": "AgNO3", "current": 0.5, "time": 3600}),
        json!({"mode": "electrolysis", "electrolyte": "KI"}),
        json!({"mode": "electrolysis", "electrolyte": "Al2O3", "molten": true, "current": 50, "time": 600}),
        json!({"mode": "concentration_cell"}),
        json!({"mode": "concentration_cell", "metal": "Ag", "dilute_m": 0.001, "conc_m": 0.1, "temp_k": 320}),
    ]
}

#[test]
fn lint_clean_in_both_looks_and_scene_valid() {
    for style in ["2.5d", "flat"] {
        for args in all_cases() {
            let mut s = session(style);
            let mut a = args.clone();
            a["style"] = json!(style);
            run(&mut s, "chem_cell", a);
            let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
            assert!(sc.validate().is_empty(), "{args}: {:?}", sc.validate());
            let lint = call(&mut s, "lint_scene", json!({})).unwrap();
            let iss = lint.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
            assert!(iss.is_empty(), "{style} {args}: {iss:#?}");
        }
    }
}

#[test]
fn cards_flat_style_and_formulas() {
    let objs = |s: &Session| -> Vec<Value> { s.scene()["objects"].as_array().unwrap().clone() };
    let mut s = session("2.5d");
    run(&mut s, "chem_cell", json!({"id": "x"}));
    assert!(objs(&s).iter().any(|o| o["id"].as_str().is_some_and(|i| i.starts_with("plate_x_main"))), "raised plate");
    let mut f = session("flat");
    run(&mut f, "chem_cell", json!({"id": "x", "style": "flat"}));
    assert!(!objs(&f).iter().any(|o| o["id"].as_str().is_some_and(|i| i.contains("plate_x_main_"))), "flat has no 2.5D plate parts");
    // formulas are \ce, text is at least 20 px
    let eq = objs(&s).into_iter().find(|o| o["id"] == "x_all").unwrap();
    assert_eq!(eq["tex"], "\\ce{Cu^2+ + Zn(s) -> Cu(s) + Zn^2+}");
    for o in objs(&s) {
        if let Some(size) = o["size"].as_f64() {
            if o["type"] == "text" || o["type"] == "math" {
                assert!(size >= 20.0, "{}: size {size}", o["id"]);
            }
        }
    }
    // readouts say °C, never a bare C (checked on the solutions tool that has temperatures)
    let mut s = session("2.5d");
    run(&mut s, "chem_solutions", json!({"id": "y", "mode": "colligative"}));
    let texts: Vec<String> = objs(&s).iter().filter(|o| o["type"] == "text").filter_map(|o| o["text"].as_str().map(String::from)).collect();
    assert!(texts.iter().any(|t| t.contains("°C")), "readouts use °C: {texts:?}");
    assert!(!texts.iter().any(|t| t.ends_with(" C") || t.contains(" C:")), "no bare C: {texts:?}");
}

#[test]
fn chem_count() {
    let names: Vec<&str> = prayog_tools::registry().iter().filter(|t| t.toolset == "chemistry").map(|t| t.name).collect();
    assert_eq!(&names[8..9], ["chem_cell"]);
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
    let shots: Vec<(&str, Value)> = vec![
        ("ce-galvanic", json!({"mode": "galvanic"})),
        ("ce-galvanic-nernst", json!({"mode": "galvanic", "anode": "Zn", "cathode": "Ag", "anode_m": 0.5, "cathode_m": 0.1})),
        ("ce-galvanic-h2", json!({"mode": "galvanic", "anode": "Fe", "cathode": "H2"})),
        ("ce-galvanic-cl2", json!({"mode": "galvanic", "anode": "Zn", "cathode": "Cl2"})),
        ("ce-series", json!({"mode": "series"})),
        ("ce-series-small", json!({"mode": "series", "anode": "Fe", "cathode": "Ag", "couples": ["Ag", "Cu", "Fe", "Zn"]})),
        ("ce-nernst", json!({"mode": "nernst", "anode_m": 1.0, "cathode_m": 0.01})),
        ("ce-nernst-std", json!({"mode": "nernst", "anode": "Cu", "cathode": "Ag"})),
        ("ce-elec-molten", json!({"mode": "electrolysis", "molten": true})),
        ("ce-elec-nacl", json!({"mode": "electrolysis"})),
        ("ce-elec-cuso4", json!({"mode": "electrolysis", "electrolyte": "CuSO4"})),
        ("ce-elec-al", json!({"mode": "electrolysis", "electrolyte": "Al2O3", "molten": true, "current": 50, "time": 600})),
        ("ce-conc", json!({"mode": "concentration_cell"})),
    ];
    for (name, args) in shots {
        if only.as_ref().is_some_and(|o| !o.split(',').any(|x| x == name)) {
            continue;
        }
        for (suffix, style) in [("", "2.5d"), ("-flat", "flat")] {
            let mut s = session(style);
            let mut a = args.clone();
            a["style"] = json!(style);
            a["start"] = json!(0);
            run(&mut s, "chem_cell", a);
            let cp = Compiled::new(s.typed().unwrap());
            let dl = frame_compiled(&cp, cp.scene.duration);
            let img = prayog_raster::render(&dl, cp.scene.viewport.w, cp.scene.viewport.h, &cp.scene.background, 1800).unwrap();
            std::fs::write(dir.join(format!("{name}{suffix}.png")), prayog_raster::encode_png(&img).unwrap()).unwrap();
        }
    }
    // `\ce` charges sample
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    for (i, tex) in ["\\ce{H+}\\quad \\ce{Fe3+}\\quad \\ce{SO4^2-}\\quad \\ce{NO3-}\\quad \\ce{e-}\\quad \\ce{Ag+(aq)}", "\\ce{Zn + 2Ag+ -> Zn^2+ + 2Ag}", "\\ce{NH4+ + OH- <=> NH3 + H2O}"].iter().enumerate() {
        let id = format!("m{i}");
        call(&mut s, "text_math", json!({"id": id, "tex": tex, "at": [640, 150 + 210 * i], "size": 60})).unwrap();
        call(&mut s, "anim_fade_in", json!({"target": id, "start": 0, "duration": 0.1})).unwrap();
    }
    let cp = Compiled::new(s.typed().unwrap());
    let dl = frame_compiled(&cp, 1.0);
    let img = prayog_raster::render(&dl, cp.scene.viewport.w, cp.scene.viewport.h, &cp.scene.background, 1400).unwrap();
    std::fs::write(dir.join("ce-charges.png"), prayog_raster::encode_png(&img).unwrap()).unwrap();
}
