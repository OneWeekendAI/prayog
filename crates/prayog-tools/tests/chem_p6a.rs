//! Chemistry P6a (`chem_molecule`): electron counts, formal charges, octets, VSEPR class and geometry, 3D angles, hybridisation,
//! sigma and pi bonds, polarity, resonance forms, tool data, errors, lint in both looks and the registry. `SHOWCASE=1` renders
//! every mode in both looks to projects/chemistry/showcase/ (gitignored).
use prayog_core::{frame_compiled, Compiled, Scene};
use prayog_tools::chemistry::molecule as mo;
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
    run(&mut session("2.5d"), "chem_molecule", args).data
}
fn close(a: f64, b: f64, tol: f64, what: &str) {
    assert!((a - b).abs() <= tol, "{what}: {a} vs {b}");
}
fn mol(k: &str) -> mo::Mol {
    mo::find(k).unwrap_or_else(|| panic!("no molecule {k}"))
}

#[test]
fn library_has_the_thirty_molecules() {
    let want = [
        "H2", "Cl2", "HCl", "H2O", "NH3", "CH4", "CO2", "O2", "N2", "BF3", "BeCl2", "PCl5", "SF6", "XeF4", "ClF3", "SF4", "H2S", "NH4+", "H3O+", "NO3-", "CO3^2-", "SO4^2-", "C2H4", "C2H2", "C2H6", "CH3OH", "CH3COOH",
        "C6H6", "HCN", "O3",
    ];
    for k in want {
        assert_eq!(mo::find(k).map(|m| m.key), Some(k.to_string()), "{k}");
    }
    assert_eq!(mo::library().len(), 31, "30 listed plus CCl4");
    // names and loose formulas find them too
    assert_eq!(mol("water").key, "H2O");
    assert_eq!(mol("CO32-").key, "CO3^2-");
    assert_eq!(mol("ethene").key, "C2H4");
    assert_eq!(mol("acetic acid").key, "CH3COOH");
}

#[test]
fn valence_electrons_and_formal_charges() {
    for m in mo::library() {
        let (exp, drawn) = mo::electrons(&m);
        let by_group: i32 = m.atoms.iter().map(|a| mo::valence(&a.el).unwrap()).sum::<i32>() - m.charge as i32;
        assert_eq!(exp, by_group, "{}", m.key);
        assert_eq!(drawn, exp, "{}: the drawn bonds and lone pairs hold {drawn} electrons, the atoms bring {exp}", m.key);
        let total: i32 = (0..m.atoms.len()).map(|i| mo::formal_charge(&m, i)).sum();
        assert_eq!(total, m.charge as i32, "{}: formal charges sum to the ion charge", m.key);
        for (i, a) in m.atoms.iter().enumerate() {
            assert_eq!(mo::formal_charge(&m, i), a.fc as i32, "{} atom {i} stored formal charge", m.key);
        }
    }
    // known values
    assert_eq!(mo::electrons(&mol("NO3-")).0, 24);
    assert_eq!(mo::electrons(&mol("CO3^2-")).0, 24);
    assert_eq!(mo::electrons(&mol("SO4^2-")).0, 32);
    assert_eq!(mo::electrons(&mol("NH4+")).0, 8);
    assert_eq!(mo::electrons(&mol("C6H6")).0, 30);
}

#[test]
fn octets_hold_except_the_listed() {
    let exceptions = ["BF3", "PCl5", "SF6", "XeF4", "ClF3", "SF4", "BeCl2"];
    for m in mo::library() {
        let bad: Vec<usize> = (0..m.atoms.len()).filter(|&i| !mo::octet_ok(&m, i)).collect();
        if exceptions.contains(&m.key.as_str()) {
            assert_eq!(bad, vec![m.center], "{}: only the central atom breaks the octet", m.key);
            assert!(m.exception, "{} is flagged", m.key);
        } else {
            assert!(bad.is_empty(), "{}: octet broken at atoms {bad:?}", m.key);
            assert!(!m.exception);
        }
    }
    assert_eq!(mo::shell(&mol("SF6"), 0), 12);
    assert_eq!(mo::shell(&mol("PCl5"), 0), 10);
    assert_eq!(mo::shell(&mol("BF3"), 0), 6);
    assert_eq!(mo::shell(&mol("BeCl2"), 0), 4);
}

#[test]
fn vsepr_class_and_geometry() {
    let cases = [
        ("CH4", "AX4", "tetrahedral", "tetrahedral"),
        ("NH3", "AX3E", "tetrahedral", "trigonal pyramidal"),
        ("H2O", "AX2E2", "tetrahedral", "bent"),
        ("CO2", "AX2", "linear", "linear"),
        ("BF3", "AX3", "trigonal planar", "trigonal planar"),
        ("PCl5", "AX5", "trigonal bipyramidal", "trigonal bipyramidal"),
        ("SF6", "AX6", "octahedral", "octahedral"),
        ("XeF4", "AX4E2", "octahedral", "square planar"),
        ("ClF3", "AX3E2", "trigonal bipyramidal", "T-shaped"),
        ("SF4", "AX4E", "trigonal bipyramidal", "see-saw"),
        ("O3", "AX2E", "trigonal planar", "bent"),
        ("NH4+", "AX4", "tetrahedral", "tetrahedral"),
        ("H3O+", "AX3E", "tetrahedral", "trigonal pyramidal"),
        ("SO4^2-", "AX4", "tetrahedral", "tetrahedral"),
        ("NO3-", "AX3", "trigonal planar", "trigonal planar"),
        ("BeCl2", "AX2", "linear", "linear"),
        ("H2S", "AX2E2", "tetrahedral", "bent"),
    ];
    for (k, class, eg, mg) in cases {
        let m = mol(k);
        let sh = mo::shape(&m, m.center).unwrap();
        assert_eq!((sh.class.as_str(), sh.electron, sh.molecular), (class, eg, mg), "{k}");
        let d = data(json!({"mode": "vsepr", "molecule": k}));
        assert_eq!((d["class"].as_str(), d["electron_geometry"].as_str(), d["molecular_geometry"].as_str()), (Some(class), Some(eg), Some(mg)), "tool {k}");
        // the lone pairs fill exactly the free directions of the ideal frame
        let sn = sh.x + sh.e;
        assert_eq!(mo::lone_dirs(&m, m.center).len(), sh.e, "{k}: {sn} domains");
    }
}

#[test]
fn computed_3d_angles_match_the_ideal_ones() {
    let ideal = [
        ("CH4", vec![109.47]),
        ("CCl4", vec![109.47]),
        ("NH4+", vec![109.47]),
        ("SO4^2-", vec![109.47]),
        ("BF3", vec![120.0]),
        ("NO3-", vec![120.0]),
        ("CO3^2-", vec![120.0]),
        ("CO2", vec![180.0]),
        ("BeCl2", vec![180.0]),
        ("PCl5", vec![90.0, 120.0, 180.0]),
        ("SF6", vec![90.0, 180.0]),
        ("XeF4", vec![90.0, 180.0]),
        ("H2O", vec![109.47]),
        ("NH3", vec![109.47]),
        ("O3", vec![120.0]),
    ];
    for (k, want) in ideal {
        let m = mol(k);
        let got: Vec<f64> = mo::angles(&m, m.center).iter().map(|a| a.0).collect();
        assert_eq!(got.len(), want.len(), "{k}: {got:?}");
        for (g, w) in got.iter().zip(&want) {
            close(*g, *w, 0.5, &format!("{k} angle"));
        }
    }
    // measured values are the labels
    assert_eq!(mol("NH3").real_angle, Some(107.0));
    assert_eq!(mol("H2O").real_angle, Some(104.5));
    let d = data(json!({"mode": "vsepr", "molecule": "H2O"}));
    assert_eq!(d["bond_angle_labels"][0], "104.5°");
    let d = data(json!({"mode": "vsepr", "molecule": "NH3"}));
    assert_eq!(d["bond_angle_labels"][0], "107°");
    assert_eq!(data(json!({"mode": "vsepr", "molecule": "CH4"}))["bond_angle_labels"][0], "109.5°");
    assert_eq!(data(json!({"mode": "vsepr", "molecule": "BF3"}))["bond_angle_labels"][0], "120°");
    assert_eq!(data(json!({"mode": "vsepr", "molecule": "CO2"}))["bond_angle_labels"][0], "180°");
    assert_eq!(data(json!({"mode": "vsepr", "molecule": "SF6"}))["bond_angle_labels"][0], "90°");
    // organic skeletons: ethene H-C-C is 120 degrees
    let e = mol("C2H4");
    close(mo::angle(&e, 2, 0, 1), 120.0, 0.5, "H-C=C");
}

#[test]
fn hybridisation_and_pi_bonds() {
    for (k, h) in [("BeCl2", "sp"), ("CO2", "sp"), ("C2H2", "sp"), ("HCN", "sp"), ("BF3", "sp2"), ("C2H4", "sp2"), ("O3", "sp2"), ("CH4", "sp3"), ("NH3", "sp3"), ("H2O", "sp3"), ("PCl5", "sp3d"), ("SF4", "sp3d"), ("SF6", "sp3d2"), ("XeF4", "sp3d2")] {
        let d = data(json!({"mode": "hybrid", "molecule": k}));
        assert_eq!(d["hybridisation"], h, "{k}");
    }
    // pi bonds: one in C2H4, two in C2H2 and CO2, three... N2 has two, HCN two, C6H6 three, CH4 none
    for (k, pi, sigma) in [("C2H4", 1, 5), ("C2H2", 2, 3), ("CO2", 2, 2), ("HCN", 2, 2), ("C6H6", 3, 12), ("CH4", 0, 4), ("CH3COOH", 1, 7), ("NO3-", 1, 3)] {
        let m = mol(k);
        assert_eq!((mo::pi_bonds(&m), mo::sigma_bonds(&m)), (pi, sigma), "{k}");
    }
    let d = data(json!({"mode": "hybrid", "molecule": "C2H4"}));
    assert_eq!((d["sigma_bonds"].as_u64(), d["pi_bonds"].as_u64()), (Some(5), Some(1)));
    let d = data(json!({"mode": "hybrid", "molecule": "C2H2"}));
    assert_eq!((d["sigma_bonds"].as_u64(), d["pi_bonds"].as_u64()), (Some(3), Some(2)));
    // pi lobes stand perpendicular to the bond and to the plane
    let e = mol("C2H4");
    let ax = mo::pi_axes(&e, 0, 1);
    close(ax[0][2].abs(), 1.0, 1e-9, "pi lobe of ethene stands on the molecular plane");
    let a = mol("C2H2");
    let ax = mo::pi_axes(&a, 0, 1);
    close(mo::dot(ax[0], ax[1]), 0.0, 1e-9, "the two pi lobes of ethyne are perpendicular");
}

#[test]
fn polarity_verdicts() {
    for (k, polar) in [("CO2", false), ("H2O", true), ("CCl4", false), ("NH3", true), ("CH4", false), ("BF3", false), ("SF6", false), ("XeF4", false), ("PCl5", false), ("HCl", true), ("H2", false), ("O2", false), ("ClF3", true), ("SF4", true), ("H2S", true), ("CH3OH", true), ("C6H6", false), ("C2H4", false), ("HCN", true), ("CH3COOH", true)] {
        let m = mol(k);
        assert_eq!(mo::is_polar(&m), polar, "{k}: net {:?}", mo::net_dipole(&m));
        let d = data(json!({"mode": "polarity", "molecule": k}));
        assert_eq!(d["polar"], polar, "tool {k}");
    }
    // the electronegativity model sees only unlike bonds: O3 (really slightly polar) has none
    assert!(!mo::is_polar(&mol("O3")));
    // EN differences come from the element data (Pauling): O-H 3.44 - 2.20
    let dips = mo::bond_dipoles(&mol("H2O"));
    close(dips[0].2, 1.24, 1e-9, "O-H");
    assert_eq!(mol("H2O").atoms[dips[0].1].el, "O", "the arrow points to the more electronegative atom");
    close(mo::en("Cl") - mo::en("C"), 0.61, 1e-9, "C-Cl");
    close(mo::len(mo::net_dipole(&mol("CCl4"))), 0.0, 1e-9, "CCl4 cancels");
    // water: two O-H dipoles at 109.47 add up to 2 x 1.24 x cos(54.7)
    close(mo::len(mo::net_dipole(&mol("H2O"))), 2.0 * 1.24 * (109.4712f64 / 2.0).to_radians().cos(), 1e-6, "water net");
}

#[test]
fn resonance_form_counts() {
    for (k, n) in [("NO3-", 3), ("CO3^2-", 3), ("O3", 2), ("C6H6", 2), ("H2O", 1), ("CH4", 1)] {
        let m = mol(k);
        let fs = mo::forms(&m);
        assert_eq!(fs.len(), n, "{k}");
        // every form is a valid Lewis structure of the same species
        for f in &fs {
            let mm = mo::with_form(&m, f);
            let (e, d) = mo::electrons(&mm);
            assert_eq!(e, d, "{k} form electron count");
            let total: i32 = (0..mm.atoms.len()).map(|i| mo::formal_charge(&mm, i)).sum();
            assert_eq!(total, m.charge as i32, "{k} form charge");
            for i in 0..mm.atoms.len() {
                assert_eq!(mo::formal_charge(&mm, i), mm.atoms[i].fc as i32, "{k} form formal charge of atom {i}");
            }
            assert!((0..mm.atoms.len()).all(|i| mo::octet_ok(&mm, i)), "{k} form octets");
        }
        let d = data(json!({"mode": "lewis", "molecule": k}));
        assert_eq!(d["resonance_forms"], n, "tool {k}");
    }
    // the forms differ: the double bond sits on a different O
    let m = mol("NO3-");
    let fs = mo::forms(&m);
    let dbl: Vec<usize> = fs.iter().map(|f| f.orders.iter().position(|&o| o == 2).unwrap()).collect();
    assert_eq!(dbl, vec![0, 1, 2]);
}

#[test]
fn custom_molecule_and_data() {
    // formaldehyde: C=O with two H, planar
    let d = data(json!({"mode": "vsepr", "atoms": [{"el": "C", "x": 0, "y": 0}, {"el": "O", "x": 1.2, "y": 0}, {"el": "H", "x": -0.55, "y": 0.95}, {"el": "H", "x": -0.55, "y": -0.95}], "bonds": [[0, 1, 2], [0, 2, 1], [0, 3, 1]]}));
    assert_eq!(d["class"], "AX3");
    assert_eq!(d["valence_electrons"], 12);
    assert_eq!(d["molecule"], "CH2O");
    let d = data(json!({"mode": "lewis", "molecule": "NO3-"}));
    assert_eq!(d["valence_electrons"], 24);
    assert_eq!(d["bonding_pairs"], 4);
    assert_eq!(d["lone_pairs"], 8);
    assert_eq!(d["octet_exceptions"], json!([]));
    let d = data(json!({"mode": "lewis", "molecule": "SF6"}));
    assert_eq!(d["octet_exceptions"], json!(["S"]));
    let d = data(json!({"mode": "skeletal", "molecule": "CH3COOH", "condensed": true, "structural": true}));
    assert_eq!((d["heavy_atoms"].as_u64(), d["hydrogens"].as_u64()), (Some(4), Some(4)));
}

#[test]
fn errors_are_clear() {
    let mut s = session("2.5d");
    assert!(fail(&mut s, "chem_molecule", json!({"mode": "bogus"})).contains("unknown mode"));
    assert!(fail(&mut s, "chem_molecule", json!({"molecule": "XYZ3"})).contains("unknown molecule"));
    assert!(fail(&mut s, "chem_molecule", json!({"molecule": "H2O", "atoms": [{"el": "H", "x": 0, "y": 0}]})).contains("not both"));
    assert!(fail(&mut s, "chem_molecule", json!({"mode": "lewis", "molecule": "H2O", "resonance": true})).contains("no resonance"));
    assert!(fail(&mut s, "chem_molecule", json!({"mode": "skeletal", "molecule": "H2O"})).contains("organic"));
    assert!(fail(&mut s, "chem_molecule", json!({"mode": "skeletal", "molecule": "CO2"})).contains("organic"));
    assert!(fail(&mut s, "chem_molecule", json!({"mode": "vsepr", "molecule": "CH4", "resonance": true})).contains("lewis"));
    assert!(fail(&mut s, "chem_molecule", json!({"mode": "lewis", "molecule": "CH4", "yaw": 10})).contains("vsepr"));
    assert!(fail(&mut s, "chem_molecule", json!({"mode": "lewis", "gallery": true})).contains("vsepr"));
    assert!(fail(&mut s, "chem_molecule", json!({"mode": "vsepr", "gallery": true, "molecule": "CH4"})).contains("gallery"));
    assert!(fail(&mut s, "chem_molecule", json!({"mode": "hybrid", "molecule": "N2"})).contains("at least two"));
    assert!(fail(&mut s, "chem_molecule", json!({"mode": "vsepr", "molecule": "CH4", "pitch": 95})).contains("pitch"));
    assert!(fail(&mut s, "chem_molecule", json!({"molecule": "CH4", "center": 9})).contains("center"));
    assert!(fail(&mut s, "chem_molecule", json!({"atoms": [{"el": "Qq", "x": 0, "y": 0}]})).contains("unknown element"));
    assert!(fail(&mut s, "chem_molecule", json!({"atoms": [{"el": "H", "x": 0, "y": 0}], "bonds": [[0, 3, 1]]})).contains("bond"));
    assert!(fail(&mut s, "chem_molecule", json!({"atoms": [{"el": "H", "x": 0, "y": 0}], "charge": 2})).contains("charge"));
}

fn all_cases() -> Vec<Value> {
    let mut v = vec![];
    for m in ["H2", "HCl", "H2O", "NH3", "CH4", "CO2", "O2", "N2", "BF3", "BeCl2", "PCl5", "SF6", "XeF4", "ClF3", "SF4", "H2S", "NH4+", "H3O+", "NO3-", "CO3^2-", "SO4^2-", "C2H4", "C2H2", "C2H6", "CH3OH", "CH3COOH", "C6H6", "HCN", "O3", "CCl4", "Cl2"] {
        v.push(json!({"mode": "lewis", "molecule": m}));
    }
    for m in ["NO3-", "CO3^2-", "O3", "C6H6"] {
        v.push(json!({"mode": "lewis", "molecule": m, "resonance": true}));
    }
    for m in ["C2H4", "C2H2", "C2H6", "CH3OH", "CH3COOH", "C6H6", "CH4", "HCN"] {
        v.push(json!({"mode": "skeletal", "molecule": m, "condensed": true, "structural": true}));
    }
    v.push(json!({"mode": "skeletal", "molecule": "CH3COOH"}));
    for m in ["H2", "HCl", "H2O", "NH3", "CH4", "CO2", "BF3", "BeCl2", "PCl5", "SF6", "XeF4", "ClF3", "SF4", "H2S", "NH4+", "NO3-", "SO4^2-", "C2H4", "C2H2", "C6H6", "CH3COOH", "O3"] {
        v.push(json!({"mode": "vsepr", "molecule": m}));
    }
    v.push(json!({"mode": "vsepr", "gallery": true}));
    v.push(json!({"mode": "vsepr", "molecule": "NH3", "yaw": 70, "pitch": 35}));
    for m in ["CH4", "NH3", "H2O", "BF3", "BeCl2", "CO2", "C2H4", "C2H2", "PCl5", "SF6", "XeF4", "HCN", "CH3COOH"] {
        v.push(json!({"mode": "hybrid", "molecule": m}));
    }
    for m in ["CO2", "H2O", "CCl4", "NH3", "HCl", "BF3", "CH3OH", "PCl5", "SF4", "H2", "C6H6", "CH4"] {
        v.push(json!({"mode": "polarity", "molecule": m}));
    }
    v
}

#[test]
fn lint_clean_in_both_looks_and_scene_valid() {
    for style in ["2.5d", "flat"] {
        for args in all_cases() {
            let mut s = session(style);
            let mut a = args.clone();
            a["style"] = json!(style);
            run(&mut s, "chem_molecule", a);
            let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
            assert!(sc.validate().is_empty(), "{args}: {:?}", sc.validate());
            let lint = call(&mut s, "lint_scene", json!({})).unwrap();
            let iss = lint.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
            assert!(iss.is_empty(), "{style} {args}: {iss:#?}");
        }
    }
}

#[test]
fn cards_flat_style_and_text_size() {
    let objs = |s: &Session| -> Vec<Value> { s.scene()["objects"].as_array().unwrap().clone() };
    let mut s = session("2.5d");
    run(&mut s, "chem_molecule", json!({"id": "x", "mode": "vsepr", "molecule": "CH4"}));
    assert!(objs(&s).iter().any(|o| o["id"].as_str().is_some_and(|i| i.starts_with("plate_x_main"))), "raised plate");
    // balls are shaded spheres in the 2.5D look
    assert!(objs(&s).iter().any(|o| o["id"].as_str().is_some_and(|i| i.ends_with("_ball")) && o["style"]["gradient"].is_object()), "shaded balls");
    let mut f = session("flat");
    run(&mut f, "chem_molecule", json!({"id": "x", "mode": "vsepr", "molecule": "CH4", "style": "flat"}));
    assert!(!objs(&f).iter().any(|o| o["id"].as_str().is_some_and(|i| i.contains("plate_x_main_"))), "flat has no 2.5D plate parts");
    assert!(!objs(&f).iter().any(|o| o["id"].as_str().is_some_and(|i| i.ends_with("_ball") && o.get("style").is_some())), "flat balls are plain");
    // four H balls and one C ball
    assert_eq!(objs(&s).iter().filter(|o| o["id"].as_str().is_some_and(|i| i.ends_with("_ball"))).count(), 5);
    for sc in [&s, &f] {
        for o in objs(sc) {
            if let Some(size) = o["size"].as_f64() {
                if o["type"] == "text" || o["type"] == "math" {
                    assert!(size >= 20.0, "{}: size {size}", o["id"]);
                }
            }
        }
    }
    // Lewis lone pairs: water has 2 pairs on O (4 dots), the formal charges of NH4+ are circled
    let mut w = session("2.5d");
    run(&mut w, "chem_molecule", json!({"id": "w", "mode": "lewis", "molecule": "H2O"}));
    assert_eq!(objs(&w).iter().filter(|o| o["id"].as_str().is_some_and(|i| i.starts_with("w_d"))).count(), 4);
    let mut n = session("2.5d");
    run(&mut n, "chem_molecule", json!({"id": "n", "mode": "lewis", "molecule": "NH4+"}));
    let texts: Vec<String> = objs(&n).iter().filter(|o| o["type"] == "text").filter_map(|o| o["text"].as_str().map(String::from)).collect();
    assert!(texts.iter().any(|t| t == "+"), "{texts:?}");
}

#[test]
fn chem_count() {
    let names: Vec<&str> = prayog_tools::registry().iter().filter(|t| t.toolset == "chemistry").map(|t| t.name).collect();
    assert_eq!(&names[9..], ["chem_molecule"]);
    assert_eq!(prayog_tools::toolsets().iter().find(|t| t.0 == "chemistry").map(|t| t.1), Some(10));
    assert_eq!(prayog_tools::registry().len(), 290);
}

#[test]
fn showcase_images() {
    if std::env::var("SHOWCASE").is_err() {
        return;
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../projects/chemistry/showcase");
    std::fs::create_dir_all(&dir).unwrap();
    let only = std::env::var("SHOWCASE_ONLY").ok();
    let shots: Vec<(String, Value)> = vec![
        ("mol-lewis-h2o", json!({"mode": "lewis", "molecule": "H2O"})),
        ("mol-lewis-nh4", json!({"mode": "lewis", "molecule": "NH4+"})),
        ("mol-lewis-co2", json!({"mode": "lewis", "molecule": "CO2"})),
        ("mol-lewis-so4", json!({"mode": "lewis", "molecule": "SO4^2-"})),
        ("mol-lewis-sf6", json!({"mode": "lewis", "molecule": "SF6"})),
        ("mol-lewis-clf3", json!({"mode": "lewis", "molecule": "ClF3"})),
        ("mol-lewis-ch3cooh", json!({"mode": "lewis", "molecule": "CH3COOH"})),
        ("mol-res-no3", json!({"mode": "lewis", "molecule": "NO3-", "resonance": true})),
        ("mol-res-o3", json!({"mode": "lewis", "molecule": "O3", "resonance": true})),
        ("mol-res-c6h6", json!({"mode": "lewis", "molecule": "C6H6", "resonance": true})),
        ("mol-skel-acetic", json!({"mode": "skeletal", "molecule": "CH3COOH", "condensed": true, "structural": true})),
        ("mol-skel-benzene", json!({"mode": "skeletal", "molecule": "C6H6", "condensed": true, "structural": true})),
        ("mol-skel-ethene", json!({"mode": "skeletal", "molecule": "C2H4"})),
        ("mol-skel-methanol", json!({"mode": "skeletal", "molecule": "CH3OH", "condensed": true})),
        ("mol-vsepr-ch4", json!({"mode": "vsepr", "molecule": "CH4"})),
        ("mol-vsepr-nh3", json!({"mode": "vsepr", "molecule": "NH3"})),
        ("mol-vsepr-h2o", json!({"mode": "vsepr", "molecule": "H2O"})),
        ("mol-vsepr-pcl5", json!({"mode": "vsepr", "molecule": "PCl5"})),
        ("mol-vsepr-sf6", json!({"mode": "vsepr", "molecule": "SF6"})),
        ("mol-vsepr-xef4", json!({"mode": "vsepr", "molecule": "XeF4"})),
        ("mol-vsepr-clf3", json!({"mode": "vsepr", "molecule": "ClF3"})),
        ("mol-vsepr-sf4", json!({"mode": "vsepr", "molecule": "SF4"})),
        ("mol-vsepr-bf3", json!({"mode": "vsepr", "molecule": "BF3"})),
        ("mol-vsepr-co2", json!({"mode": "vsepr", "molecule": "CO2"})),
        ("mol-vsepr-gallery", json!({"mode": "vsepr", "gallery": true})),
        ("mol-hyb-ch4", json!({"mode": "hybrid", "molecule": "CH4"})),
        ("mol-hyb-c2h4", json!({"mode": "hybrid", "molecule": "C2H4"})),
        ("mol-hyb-c2h2", json!({"mode": "hybrid", "molecule": "C2H2"})),
        ("mol-hyb-nh3", json!({"mode": "hybrid", "molecule": "NH3"})),
        ("mol-hyb-pcl5", json!({"mode": "hybrid", "molecule": "PCl5"})),
        ("mol-pol-co2", json!({"mode": "polarity", "molecule": "CO2"})),
        ("mol-pol-h2o", json!({"mode": "polarity", "molecule": "H2O"})),
        ("mol-pol-ccl4", json!({"mode": "polarity", "molecule": "CCl4"})),
        ("mol-pol-nh3", json!({"mode": "polarity", "molecule": "NH3"})),
    ]
    .into_iter()
    .map(|(a, b)| (a.to_string(), b))
    .collect();
    for (name, args) in shots {
        if only.as_ref().is_some_and(|o| !o.split(',').any(|x| x == name)) {
            continue;
        }
        for (suffix, style) in [("", "2.5d"), ("-flat", "flat")] {
            let mut s = session(style);
            let mut a = args.clone();
            a["style"] = json!(style);
            a["start"] = json!(0);
            run(&mut s, "chem_molecule", a);
            let cp = Compiled::new(s.typed().unwrap());
            let dl = frame_compiled(&cp, cp.scene.duration);
            let img = prayog_raster::render(&dl, cp.scene.viewport.w, cp.scene.viewport.h, &cp.scene.background, 1800).unwrap();
            std::fs::write(dir.join(format!("{name}{suffix}.png")), prayog_raster::encode_png(&img).unwrap()).unwrap();
        }
    }
}
