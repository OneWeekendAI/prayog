//! `chem_periodic` and `chem_config`: electron counts, known configurations (Fe, Cr, Cu and their ions), Hund's rule, the
//! element data (He ionisation energy, F and Cs/Fr electronegativity, table positions), errors, lint in both looks, the
//! registry count. `SHOWCASE=1` also renders every mode in both looks to projects/chemistry/showcase/ (gitignored).
use prayog_core::{frame_compiled, Compiled, Scene};
use prayog_tools::chemistry::{self as ch, config as cf, Prop, ELEMENTS};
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
fn cfg(sym: &str, charge: i32) -> String {
    cf::shorthand_string(&cf::ion(ch::find(sym).unwrap().z as u32, charge).unwrap())
}

#[test]
fn electron_count_is_z_minus_charge_for_all_118_and_their_ions() {
    for z in 1..=118u32 {
        assert_eq!(cf::electrons(&cf::ground(z).unwrap()), z, "ground state of Z = {z}");
        assert_eq!(ELEMENTS[z as usize - 1].z as u32, z);
        for charge in -3..=z.min(8) as i32 {
            let sh = cf::ion(z, charge).unwrap();
            assert_eq!(cf::electrons(&sh) as i32, z as i32 - charge, "Z = {z}, charge {charge}");
            for s in &sh {
                assert!(s.occ >= 1 && s.occ <= s.capacity(), "{z} {charge}: {} holds {}", s.label(), s.occ);
            }
        }
    }
    // a bare nucleus has no electrons; one more charge than Z is refused
    assert!(cf::ion(26, 26).unwrap().is_empty());
    assert!(cf::ion(26, 27).is_err());
    assert!(cf::ion(26, -5).is_err());
}

#[test]
fn known_configurations_and_ions() {
    assert_eq!(cfg("Fe", 0), "[Ar] 3d6 4s2");
    assert_eq!(cfg("Cr", 0), "[Ar] 3d5 4s1");
    assert_eq!(cfg("Cu", 0), "[Ar] 3d10 4s1");
    assert_eq!(cfg("Pd", 0), "[Kr] 4d10");
    assert_eq!(cfg("Ag", 0), "[Kr] 4d10 5s1");
    assert_eq!(cfg("Au", 0), "[Xe] 4f14 5d10 6s1");
    assert_eq!(cfg("U", 0), "[Rn] 5f3 6d1 7s2");
    assert_eq!(cfg("Na", 0), "[Ne] 3s1");
    assert_eq!(cfg("Ne", 0), "[He] 2s2 2p6");
    // transition-metal cations lose ns before (n-1)d
    assert_eq!(cfg("Fe", 2), "[Ar] 3d6");
    assert_eq!(cfg("Fe", 3), "[Ar] 3d5");
    assert_eq!(cfg("Zn", 2), "[Ar] 3d10");
    assert_eq!(cfg("Cu", 1), "[Ar] 3d10");
    assert_eq!(cfg("Cu", 2), "[Ar] 3d9");
    assert_eq!(cfg("Cr", 3), "[Ar] 3d3");
    assert_eq!(cfg("Mn", 2), "[Ar] 3d5");
    // p-block cations lose p first (inert pair), anions fill the next subshell
    assert_eq!(cfg("Sn", 2), "[Kr] 4d10 5s2");
    assert_eq!(cfg("Pb", 4), "[Xe] 4f14 5d10");
    assert_eq!(cfg("Cl", -1), "[Ne] 3s2 3p6");
    assert_eq!(cfg("O", -2), "[He] 2s2 2p6");
    assert_eq!(cfg("Ce", 3), "[Xe] 4f1");
    // full form
    assert_eq!(cf::full_string(&cf::ground(26).unwrap()), "1s2 2s2 2p6 3s2 3p6 3d6 4s2");
}

#[test]
fn only_the_known_exceptions_break_the_aufbau_order() {
    // Cr Cu Nb Mo Ru Rh Pd Ag La Ce Gd Pt Au Ac Th Pa U Np Cm
    assert_eq!(cf::exceptions(), vec![24, 29, 41, 42, 44, 45, 46, 47, 57, 58, 64, 78, 79, 89, 90, 91, 92, 93, 96]);
    // the pure filling puts 24 electrons as 3d4 4s2, the real Cr is 3d5 4s1
    assert_eq!(cf::full_string(&cf::aufbau(24)), "1s2 2s2 2p6 3s2 3p6 3d4 4s2");
    // the filling order itself
    let order: Vec<String> = cf::madelung_order().iter().take(8).map(|&(n, l)| format!("{n}{}", cf::letter(l))).collect();
    assert_eq!(order, ["1s", "2s", "2p", "3s", "3p", "4s", "3d", "4p"]);
}

#[test]
fn hund_and_pauli() {
    let n = cf::ground(7).unwrap();
    let p = n.iter().find(|s| s.n == 2 && s.l == 1).unwrap();
    assert_eq!(cf::boxes(p.l, p.occ), vec![(true, false); 3], "N 2p: three parallel singles");
    assert_eq!(cf::unpaired(&n), 3);
    assert_eq!(cf::unpaired(&cf::ground(8).unwrap()), 2);
    assert_eq!(cf::unpaired(&cf::ground(26).unwrap()), 4);
    assert_eq!(cf::unpaired(&cf::ground(24).unwrap()), 6);
    assert_eq!(cf::unpaired(&cf::ground(10).unwrap()), 0);
    assert_eq!(cf::unpaired(&cf::ion(26, 3).unwrap()), 5);
    for z in 1..=118 {
        for s in cf::ground(z).unwrap() {
            let b = cf::boxes(s.l, s.occ);
            assert_eq!(b.len(), (2 * s.l + 1) as usize);
            let up = b.iter().filter(|x| x.0).count();
            let down = b.iter().filter(|x| x.1).count();
            assert_eq!(up + down, s.occ as usize, "Z = {z} {}", s.label());
            // Hund: no orbital is doubly occupied while another is empty
            if b.iter().any(|x| x.1) {
                assert!(b.iter().all(|x| x.0), "Z = {z} {}: pairing before every orbital has one", s.label());
            }
            // Pauli: a down arrow needs an up arrow in the same orbital
            assert!(b.iter().all(|x| !x.1 || x.0));
        }
    }
}

#[test]
fn quantum_numbers_of_the_last_electron() {
    let fe = cf::ground(26).unwrap();
    let last = cf::last_subshell(&fe).unwrap();
    assert_eq!((last.n, last.l, last.occ), (3, 2, 6));
    let q = cf::quantum_numbers(last.l, last.occ);
    assert_eq!(q.len(), 6);
    assert_eq!(*q.last().unwrap(), (-2, -0.5));
    assert_eq!(q[0], (-2, 0.5));
    // Na: 3s1 gives (0, +1/2); the 2p of Ne ends at ml = +1, ms = -1/2
    let na = cf::last_subshell(&cf::ground(11).unwrap()).unwrap();
    assert_eq!((na.n, na.l), (3, 0));
    assert_eq!(cf::quantum_numbers(1, 6).last().copied(), Some((1, -0.5)));
}

#[test]
fn element_data_extremes() {
    let he = ch::find("He").unwrap();
    near(he.ie_kj.unwrap(), 2372.3, 1e-3);
    let top = ELEMENTS.iter().filter_map(|e| e.ie_kj.map(|v| (e.symbol, v))).fold(("", 0.0), |m, x| if x.1 > m.1 { x } else { m });
    assert_eq!(top.0, "He", "He has the highest first ionisation energy");
    let en = |s: &str| ch::find(s).unwrap().en;
    assert_eq!(en("F"), Some(3.98));
    assert_eq!(en("He"), None);
    assert_eq!(en("Ne"), None);
    let mut ens: Vec<(f64, &str)> = ELEMENTS.iter().filter_map(|e| e.en.map(|v| (v, e.symbol))).collect();
    ens.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    assert_eq!(ens[0].1, "Fr");
    assert_eq!(ens[1].1, "Cs");
    assert_eq!(ens.last().unwrap().1, "F");
    // radius grows down a group and shrinks along a period (van der Waals radii in pm)
    let r = |s: &str| ch::find(s).unwrap().radius_pm.unwrap();
    assert!(r("Li") < r("Na") && r("Na") < r("K") && r("K") < r("Rb") && r("Rb") < r("Cs"));
    assert!(r("Na") > r("Mg"));
    // mass increases with Z (except the known inversions Ar/K, Co/Ni, Te/I)
    let inversions = ELEMENTS.windows(2).filter(|w| w[1].weight < w[0].weight).map(|w| w[1].z).collect::<Vec<_>>();
    assert_eq!(inversions, vec![19, 28, 53, 91, 93, 95, 97, 108]);
    near(ch::find("iron").unwrap().weight, 55.84, 1e-3);
    near(ch::find("26").unwrap().weight, 55.84, 1e-3);
    assert_eq!(ch::find("fe").unwrap().z, 26);
    assert!(ch::find("Xx").is_none());
    assert_eq!(Prop::Ie.range().0.round(), 376.0);
}

fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol * (1.0 + b.abs()), "{a} vs {b}");
}

#[test]
fn table_positions_are_consistent() {
    let pos = |s: &str| ch::table_pos(ch::find(s).unwrap());
    assert_eq!(pos("H"), (1, 1));
    assert_eq!(pos("He"), (18, 1));
    assert_eq!(pos("Fe"), (8, 4));
    assert_eq!(pos("Zn"), (12, 4));
    assert_eq!(pos("Ga"), (13, 4));
    assert_eq!(pos("Cs"), (1, 6));
    // IUPAC 2021: group 3 is Sc, Y, Lu, Lr; the f-block rows are La-Yb and Ac-No under columns 3 to 16
    assert_eq!(pos("Sc"), (3, 4));
    assert_eq!(pos("Y"), (3, 5));
    assert_eq!(pos("Lu"), (3, 6));
    assert_eq!(pos("Lr"), (3, 7));
    assert_eq!(pos("La"), (3, 8));
    assert_eq!(pos("Yb"), (16, 8));
    assert_eq!(pos("Ac"), (3, 9));
    assert_eq!(pos("No"), (16, 9));
    assert_eq!(ch::find("Og").unwrap().group, Some(18));
    assert_eq!(ch::find("Fe").unwrap().group, Some(8));
    assert_eq!(ch::find("Fe").unwrap().period, 4);
    assert_eq!(ch::find("Fe").unwrap().block, 'd');
    assert_eq!(ch::find("La").unwrap().block, 'f');
    let mut seen = std::collections::HashSet::new();
    for e in ELEMENTS.iter() {
        let p = ch::table_pos(e);
        assert!((1..=18).contains(&p.0) && (1..=9).contains(&p.1), "{} at {p:?}", e.symbol);
        assert!(seen.insert(p), "{} shares a cell {p:?}", e.symbol);
        // the period of an element is the n of its outermost shell
        let top = cf::ground(e.z as u32).unwrap().iter().map(|s| s.n).max().unwrap();
        if e.symbol != "Pd" {
            assert_eq!(top, e.period, "{}", e.symbol);
        }
    }
    assert_eq!(seen.len(), 118);
    // block counts: s 14 (incl. He), p 36, d 40 (with Lu and Lr), f 28
    let count = |b: char| ELEMENTS.iter().filter(|e| e.block == b).count();
    assert_eq!((count('s'), count('p'), count('d'), count('f')), (14, 36, 40, 28));
}

#[test]
fn tool_results_match_the_maths() {
    let mut s = session("2.5d");
    let o = run(&mut s, "chem_config", json!({"element": "Fe", "charge": 2, "mode": "boxes"}));
    assert_eq!(o.data["shorthand"], "[Ar] 3d6");
    assert_eq!(o.data["electrons"], 24);
    assert_eq!(o.data["unpaired"], 4);
    assert_eq!(o.data["orbitals"]["3d"], json!([[1, 1], [1, 0], [1, 0], [1, 0], [1, 0]]));
    let mut s = session("2.5d");
    let o = run(&mut s, "chem_config", json!({"element": 24, "mode": "quantum"}));
    assert_eq!(o.data["subshell"], "3d");
    assert_eq!(o.data["last_electron"], json!({"n": 3, "l": 2, "ml": 2, "ms": 0.5}));
    assert_eq!(o.data["rows"].as_array().unwrap().len(), 5);
    let mut s = session("2.5d");
    let o = run(&mut s, "chem_config", json!({"element": "nitrogen", "mode": "quantum", "subshell": "2p"}));
    assert_eq!(o.data["rows"].as_array().unwrap().len(), 3);
    let mut s = session("2.5d");
    let o = run(&mut s, "chem_config", json!({"mode": "aufbau"}));
    assert_eq!(o.data["order"].as_array().unwrap().len(), 19);
    assert_eq!(o.data["order"][5], "4s");
    assert_eq!(o.data["order"][6], "3d");
    let mut s = session("2.5d");
    let o = run(&mut s, "chem_periodic", json!({"highlight": ["Fe", "Cu", 8]}));
    assert_eq!(o.data["positions"]["Fe"], json!([8, 4]));
    assert_eq!(o.data["positions"]["Cu"], json!([11, 4]));
    assert_eq!(o.data["positions"]["O"], json!([16, 2]));
    let mut s = session("2.5d");
    let o = run(&mut s, "chem_periodic", json!({"mode": "trend", "property": "ie"}));
    assert_eq!(o.data["max"]["symbol"], "He");
    assert_eq!(o.data["min"]["symbol"], "Cs");
    let mut s = session("2.5d");
    let o = run(&mut s, "chem_periodic", json!({"mode": "trend_graph", "property": "en", "z_from": 1, "z_to": 86}));
    assert_eq!(o.data["max"]["symbol"], "F");
    let mut s = session("2.5d");
    let o = run(&mut s, "chem_periodic", json!({"mode": "element", "element": "Cu"}));
    assert_eq!(o.data["shorthand"], "[Ar] 3d10 4s1");
    assert_eq!(o.data["group"], 11);
    assert_eq!(o.data["block"], "d");
}

#[test]
fn errors_are_clear() {
    let mut s = session("2.5d");
    assert!(fail(&mut s, "chem_periodic", json!({"mode": "nope"})).contains("unknown mode"));
    assert!(fail(&mut s, "chem_periodic", json!({"color_by": "mass"})).contains("unknown color_by"));
    assert!(fail(&mut s, "chem_periodic", json!({"mode": "trend", "property": "density"})).contains("unknown property"));
    assert!(fail(&mut s, "chem_periodic", json!({"mode": "element", "element": "Xx"})).contains("unknown element"));
    assert!(fail(&mut s, "chem_periodic", json!({"mode": "element", "element": 119})).contains("unknown element"));
    assert!(fail(&mut s, "chem_periodic", json!({"highlight": ["Qq"]})).contains("unknown element"));
    assert!(fail(&mut s, "chem_periodic", json!({"mode": "trend_graph", "z_to": 200})).contains("z_to"));
    assert!(fail(&mut s, "chem_periodic", json!({"mode": "trend_graph", "z_from": 30, "z_to": 32})).contains("at least 5"));
    assert!(fail(&mut s, "chem_periodic", json!({"mode": "trend_graph", "property": "radius", "z_from": 105, "z_to": 118})).contains("no van der Waals radius data"));
    assert!(fail(&mut s, "chem_periodic", json!({"mode": "trend", "highlight": ["Fe"]})).contains("`table` only"));
    assert!(fail(&mut s, "chem_periodic", json!({"mode": "table", "property": "ie"})).contains("`trend` or `trend_graph` only"));
    assert!(fail(&mut s, "chem_periodic", json!({"size": [3, 2]})).contains("too small"));
    let mut small = Session::default();
    small.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut small, "scene_new", json!({})).unwrap();
    call(&mut small, "phys_world", json!({"x_max": 16, "y_max": 9, "start": 0})).unwrap();
    assert!(fail(&mut small, "chem_periodic", json!({})).contains("too small"));
    assert!(fail(&mut s, "chem_config", json!({"mode": "nope"})).contains("unknown mode"));
    assert!(fail(&mut s, "chem_config", json!({"element": "Fe", "charge": 27})).contains("charge"));
    assert!(fail(&mut s, "chem_config", json!({"element": "Fe", "charge": -5})).contains("charge"));
    assert!(fail(&mut s, "chem_config", json!({"mode": "quantum", "subshell": "4f"})).contains("no electrons in 4f"));
    assert!(fail(&mut s, "chem_config", json!({"mode": "quantum", "subshell": "3f"})).contains("unknown subshell"));
    assert!(fail(&mut s, "chem_config", json!({"mode": "config", "subshell": "3d"})).contains("`quantum` only"));
    assert!(fail(&mut s, "chem_config", json!({"mode": "quantum", "core": true})).contains("`boxes` only"));
    assert!(fail(&mut s, "chem_config", json!({"mode": "aufbau", "charge": 1})).contains("`config`"));
    assert!(fail(&mut s, "chem_config", json!({"element": "H", "charge": 1})).contains("no electrons"));
    assert!(fail(&mut s, "chem_config", json!({"element": "nope"})).contains("unknown element"));
}

fn all_cases() -> Vec<(&'static str, Value)> {
    vec![
        ("chem_periodic", json!({"mode": "table"})),
        ("chem_periodic", json!({"mode": "table", "color_by": "category"})),
        ("chem_periodic", json!({"mode": "table", "highlight": ["Fe", "Cu", "Au"], "color_by": "category"})),
        ("chem_periodic", json!({"mode": "trend", "property": "radius"})),
        ("chem_periodic", json!({"mode": "trend", "property": "ie"})),
        ("chem_periodic", json!({"mode": "trend", "property": "en"})),
        ("chem_periodic", json!({"mode": "trend", "property": "mass"})),
        ("chem_periodic", json!({"mode": "trend_graph"})),
        ("chem_periodic", json!({"mode": "trend_graph", "property": "radius", "z_from": 1, "z_to": 36})),
        ("chem_periodic", json!({"mode": "trend_graph", "property": "en", "z_from": 3, "z_to": 20})),
        ("chem_periodic", json!({"mode": "trend_graph", "property": "mass", "z_from": 1, "z_to": 118})),
        ("chem_periodic", json!({"mode": "trend_graph", "property": "ie", "z_from": 1, "z_to": 86})),
        ("chem_periodic", json!({"mode": "element"})),
        ("chem_periodic", json!({"mode": "element", "element": "He"})),
        ("chem_periodic", json!({"mode": "element", "element": "Oganesson"})),
        ("chem_periodic", json!({"mode": "element", "element": 57})),
        ("chem_config", json!({"mode": "config"})),
        ("chem_config", json!({"mode": "config", "element": "Og"})),
        ("chem_config", json!({"mode": "config", "element": "H"})),
        ("chem_config", json!({"mode": "config", "element": "Fe", "charge": 3})),
        ("chem_config", json!({"mode": "config", "element": "Cl", "charge": -1})),
        ("chem_config", json!({"mode": "boxes", "element": "N"})),
        ("chem_config", json!({"mode": "boxes", "element": "Fe", "charge": 2})),
        ("chem_config", json!({"mode": "boxes", "element": "Cr"})),
        ("chem_config", json!({"mode": "boxes", "element": "Fe", "core": true})),
        ("chem_config", json!({"mode": "boxes", "element": "Og"})),
        ("chem_config", json!({"mode": "boxes", "element": "U"})),
        ("chem_config", json!({"mode": "boxes", "element": "Ne", "core": true})),
        ("chem_config", json!({"mode": "aufbau"})),
        ("chem_config", json!({"mode": "aufbau", "element": "Fe"})),
        ("chem_config", json!({"mode": "aufbau", "element": "Pd"})),
        ("chem_config", json!({"mode": "aufbau", "element": "H"})),
        ("chem_config", json!({"mode": "energy", "element": "Fe"})),
        ("chem_config", json!({"mode": "energy", "element": "C"})),
        ("chem_config", json!({"mode": "energy", "element": "Og"})),
        ("chem_config", json!({"mode": "energy", "element": "Fe", "charge": 2})),
        ("chem_config", json!({"mode": "energy", "element": "H"})),
        ("chem_config", json!({"mode": "quantum"})),
        ("chem_config", json!({"mode": "quantum", "element": "Gd", "subshell": "4f"})),
        ("chem_config", json!({"mode": "quantum", "element": "Na", "subshell": "2p"})),
        ("chem_config", json!({"mode": "quantum", "element": "Fe", "charge": 3})),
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
fn cards_and_registration() {
    let ids = |s: &Session| -> Vec<String> { s.scene()["objects"].as_array().unwrap().iter().filter_map(|o| o["id"].as_str().map(String::from)).collect() };
    let mut s = session("2.5d");
    run(&mut s, "chem_periodic", json!({"id": "pt"}));
    assert!(ids(&s).iter().any(|i| i.starts_with("plate_pt_main")));
    // 118 tiles and 118 symbols
    assert_eq!(ids(&s).iter().filter(|i| i.starts_with("pt_c") && i[4..].parse::<u32>().is_ok()).count(), 118);
    let mut f = session("flat");
    run(&mut f, "chem_periodic", json!({"id": "pt", "style": "flat"}));
    assert!(!ids(&f).iter().any(|i| i.contains("plate_pt_main_")));
    // the ion shows as a \ce formula
    let mut c = session("2.5d");
    run(&mut c, "chem_config", json!({"id": "cf", "element": "Fe", "charge": 3}));
    let badge = c.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == "cf_badge").cloned().unwrap();
    assert_eq!(badge["tex"], "\\ce{Fe^3+}");
    // the species of an anion
    let mut c = session("2.5d");
    run(&mut c, "chem_config", json!({"id": "cf", "element": "O", "charge": -2}));
    let badge = c.scene()["objects"].as_array().unwrap().iter().find(|o| o["id"] == "cf_badge").cloned().unwrap();
    assert_eq!(badge["tex"], "\\ce{O^2-}");
}

#[test]
fn chem_count() {
    let names: Vec<&str> = prayog_tools::registry().iter().filter(|t| t.toolset == "chemistry").map(|t| t.name).collect();
    assert_eq!(&names[..2], ["chem_periodic", "chem_config"]);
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
        ("periodic-table-block", "chem_periodic", json!({"mode": "table"})),
        ("periodic-table-category", "chem_periodic", json!({"mode": "table", "color_by": "category", "highlight": ["Fe", "Cu", "Au"]})),
        ("periodic-trend-ie", "chem_periodic", json!({"mode": "trend", "property": "ie"})),
        ("periodic-trend-radius", "chem_periodic", json!({"mode": "trend", "property": "radius"})),
        ("periodic-trend-en", "chem_periodic", json!({"mode": "trend", "property": "en"})),
        ("periodic-trend-mass", "chem_periodic", json!({"mode": "trend", "property": "mass"})),
        ("periodic-graph-ie", "chem_periodic", json!({"mode": "trend_graph", "property": "ie"})),
        ("periodic-graph-radius", "chem_periodic", json!({"mode": "trend_graph", "property": "radius", "z_to": 86})),
        ("periodic-graph-mass", "chem_periodic", json!({"mode": "trend_graph", "property": "mass", "z_to": 36})),
        ("periodic-element", "chem_periodic", json!({"mode": "element", "element": "Fe"})),
        ("config-fe3", "chem_config", json!({"mode": "config", "element": "Fe", "charge": 3})),
        ("config-og", "chem_config", json!({"mode": "config", "element": "Og"})),
        ("boxes-fe2", "chem_config", json!({"mode": "boxes", "element": "Fe", "charge": 2})),
        ("boxes-n", "chem_config", json!({"mode": "boxes", "element": "N"})),
        ("boxes-u", "chem_config", json!({"mode": "boxes", "element": "U"})),
        ("aufbau-fe", "chem_config", json!({"mode": "aufbau", "element": "Fe"})),
        ("aufbau-plain", "chem_config", json!({"mode": "aufbau"})),
        ("energy-fe", "chem_config", json!({"mode": "energy", "element": "Fe"})),
        ("energy-og", "chem_config", json!({"mode": "energy", "element": "Og"})),
        ("quantum-fe", "chem_config", json!({"mode": "quantum", "element": "Fe"})),
        ("quantum-gd", "chem_config", json!({"mode": "quantum", "element": "Gd", "subshell": "4f"})),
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
