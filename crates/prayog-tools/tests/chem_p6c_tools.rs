//! Chemistry P6c part 2: the `chem_isomer` and `chem_functional` tools. Isomer counts and names shown, E/Z labels, the chiral star
//! and the R/S labels, staggered and eclipsed energies, the 14-row table, naming and the homologous series; errors, lint in both
//! looks, scene validity, text size. `SHOWCASE=1` renders every mode in both looks to projects/chemistry/showcase/ (gitignored).
use prayog_core::{frame_compiled, Compiled, Scene};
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
fn go(tool: &str, args: Value) -> (Session, Value) {
    let mut s = session("2.5d");
    let d = run(&mut s, tool, args).data;
    (s, d)
}
fn objs(s: &Session) -> Vec<Value> {
    s.scene()["objects"].as_array().unwrap().clone()
}
fn texts(s: &Session) -> Vec<String> {
    objs(s).iter().filter(|o| o["type"] == "text").filter_map(|o| o["text"].as_str().map(String::from)).collect()
}
fn num(v: &Value) -> f64 {
    v.as_f64().or_else(|| v.as_str().and_then(|x| x.parse().ok())).unwrap_or_else(|| panic!("not a number: {v}"))
}

#[test]
fn structural_isomer_counts_and_names_are_shown() {
    for (f, n, names) in [
        ("C4H10", 2, vec!["butane", "2-methylpropane"]),
        ("C5H12", 3, vec!["pentane", "2-methylbutane", "2,2-dimethylpropane"]),
        ("C6H14", 5, vec!["hexane", "2-methylpentane", "3-methylpentane", "2,2-dimethylbutane", "2,3-dimethylbutane"]),
        ("C3H8O", 3, vec!["propan-1-ol", "propan-2-ol", "methoxyethane"]),
        ("C2H6O", 2, vec!["ethanol", "methoxymethane"]),
    ] {
        let (s, d) = go("chem_isomer", json!({"mode": "structural", "formula": f}));
        assert_eq!(d["count"], n, "{f}");
        let shown = texts(&s);
        for nm in &names {
            assert!(shown.contains(&nm.to_string()), "{f}: {nm} not drawn in {shown:?}");
        }
        assert_eq!(d["names"].as_array().unwrap().len(), n);
    }
    let (_, d) = go("chem_isomer", json!({"formula": "C3H8O"}));
    let rel: Vec<&str> = d["isomers"].as_array().unwrap().iter().map(|x| x["relation"].as_str().unwrap()).collect();
    assert_eq!(rel, ["alcohol", "position isomer", "functional-group isomer"]);
}

#[test]
fn geometric_isomers_have_ez_labels_and_priorities() {
    let (s, d) = go("chem_isomer", json!({"mode": "geometric"}));
    let iso = d["isomers"].as_array().unwrap();
    assert_eq!((iso[0]["ez"].as_str(), iso[0]["cis_trans"].as_str()), (Some("Z"), Some("cis")));
    assert_eq!((iso[1]["ez"].as_str(), iso[1]["cis_trans"].as_str()), (Some("E"), Some("trans")));
    assert_eq!(iso[0]["name"], "(Z)-but-2-ene");
    assert_eq!(d["rotation_restricted"], true);
    let t = texts(&s);
    for want in ["(Z)", "(E)", "1", "2", "no rotation"] {
        assert!(t.iter().any(|x| x == want), "{want} missing in {t:?}");
    }
    assert_eq!(t.iter().filter(|x| *x == "1").count(), 4);
    let (_, d) = go("chem_isomer", json!({"mode": "geometric", "molecule": "1,2-dichloroethene"}));
    assert_eq!(d["isomers"][0]["name"], "(Z)-1,2-dichloroethene");
    assert_eq!(d["isomers"][1]["priority_1"], json!(["Cl", "Cl"]));
    let (_, d) = go("chem_isomer", json!({"mode": "geometric", "molecule": "1-bromo-2-chloroethene"}));
    assert_eq!(d["isomers"][0]["priority_1"], json!(["Br", "Cl"]));
}

#[test]
fn optical_marks_the_chiral_centre_and_labels_r_and_s() {
    let (s, d) = go("chem_isomer", json!({"mode": "optical"}));
    assert_eq!(d["chiral_centres"], 1);
    assert_eq!(d["chiral_centre"], 1);
    assert_eq!(d["enantiomers"][0]["rs"], "R");
    assert_eq!(d["enantiomers"][0]["name"], "(R)-butan-2-ol");
    assert_eq!(d["enantiomers"][1]["name"], "(S)-butan-2-ol");
    assert_eq!(d["priorities"], json!(["OH", "CH2CH3", "CH3", "H"]));
    let t = texts(&s);
    assert!(t.iter().any(|x| x == "(R)") && t.iter().any(|x| x == "(S)"));
    // four stars (two models, two wedge drawings), the two in the 3D models sit on the grey centre ball
    let all = objs(&s);
    let stars: Vec<&Value> = all.iter().filter(|o| o["id"].as_str().is_some_and(|i| i.contains("_star"))).collect();
    assert_eq!(stars.len(), 4);
    let balls: Vec<(f64, f64, String)> = all
        .iter()
        .filter(|o| o["id"].as_str().is_some_and(|i| i.ends_with("_ball")))
        .map(|o| {
            let pts = o["points"].as_array().unwrap();
            let (x, y) = (pts.iter().map(|p| num(&p[0])).sum::<f64>() / pts.len() as f64, pts.iter().map(|p| num(&p[1])).sum::<f64>() / pts.len() as f64);
            (x, y, o["fill"].as_str().unwrap().to_string())
        })
        .collect();
    assert_eq!(balls.len(), 10);
    for st in stars.iter().filter(|o| o["id"].as_str().unwrap().ends_with("star1") || o["id"].as_str().unwrap().ends_with("star2")) {
        let (sx, sy) = (num(&st["at"][0]), num(&st["at"][1]));
        let near = balls.iter().min_by(|a, b| ((a.0 - sx).hypot(a.1 - sy)).partial_cmp(&((b.0 - sx).hypot(b.1 - sy))).unwrap()).unwrap();
        assert_eq!(near.2, "#6b7078", "the star sits on a carbon ball");
        assert!((near.0 - sx).hypot(near.1 - sy) < 0.9, "star within 0.9 m of the centre ball");
        let around = balls.iter().filter(|b| (b.0 - near.0).hypot(b.1 - near.1) < 2.6).count();
        assert!(around >= 5, "the marked carbon has four neighbours ({around})");
    }
    for (m, p) in [("alanine", "NH2"), ("lactic acid", "COOH")] {
        let (_, d) = go("chem_isomer", json!({"mode": "optical", "molecule": m}));
        assert_eq!(d["enantiomers"][0]["rs"], "R", "{m}");
        assert_eq!(d["enantiomers"][1]["rs"], "S", "{m}");
        assert!(d["priorities"].as_array().unwrap().iter().any(|x| x == p), "{m}: {p}");
    }
    let (_, d) = go("chem_isomer", json!({"mode": "optical", "molecule": "alanine"}));
    assert_eq!(d["priorities"], json!(["NH2", "COOH", "CH3", "H"]));
}

#[test]
fn conformers_staggered_minimum_at_60_and_energies() {
    let (s, d) = go("chem_isomer", json!({"mode": "conformers"}));
    assert_eq!(d["staggered_min_deg"], 60.0);
    assert_eq!(d["energies"][0]["form"], "staggered");
    assert_eq!(d["energies"][0]["kj_mol"], 0.0);
    assert_eq!(d["energies"][1]["kj_mol"], 12.1);
    assert_eq!(d["barrier_kj_mol"], 12.1);
    assert!(texts(&s).iter().any(|x| x.starts_with("staggered, 60")));
    let (_, d) = go("chem_isomer", json!({"mode": "conformers", "molecule": "butane"}));
    assert_eq!(d["staggered_min_deg"], 180.0);
    assert_eq!(d["energies"][1]["kj_mol"], 19.0);
    assert_eq!(d["gauche_kj_mol"], 3.8);
    let (s, d) = go("chem_isomer", json!({"mode": "conformers", "molecule": "cyclohexane"}));
    assert_eq!((d["axial"].as_u64(), d["equatorial"].as_u64()), (Some(6), Some(6)));
    let balls = objs(&s).iter().filter(|o| o["id"].as_str().is_some_and(|i| i.ends_with("_ball"))).count();
    assert_eq!(balls, 2 * 18, "two chairs of 6 C and 12 H");
}

#[test]
fn functional_table_has_14_rows() {
    let (s, d) = go("chem_functional", json!({"mode": "table"}));
    assert_eq!(d["count"], 14);
    assert_eq!(d["groups"].as_array().unwrap().len(), 14);
    let t = texts(&s);
    for g in ["alkane", "alkene", "alkyne", "haloalkane", "alcohol", "ether", "aldehyde", "ketone", "carboxylic acid", "ester", "amine", "amide", "nitrile", "arene"] {
        assert_eq!(t.iter().filter(|x| *x == g).count(), 1, "{g}");
    }
    for sfx in ["-ane", "-ol", "-oic acid", "-nitrile"] {
        assert!(t.iter().any(|x| x == sfx), "{sfx}");
    }
    let maths = objs(&s).iter().filter(|o| o["type"] == "math" && o["tex"].as_str().is_some_and(|x| x.starts_with("\\mathrm{"))).count();
    assert_eq!(maths, 14, "a general formula per row");
}

#[test]
fn naming_draws_and_numbers_the_main_chain() {
    let (s, d) = go("chem_functional", json!({"mode": "name", "name": "2-methylbutane"}));
    assert_eq!(d["iupac_name"], "2-methylbutane");
    assert_eq!(d["chain_length"], 4);
    assert_eq!(d["substituents"][0], json!({"locant": 2, "name": "methyl"}));
    let t = texts(&s);
    for k in ["1", "2", "3", "4"] {
        assert!(t.iter().any(|x| x == k), "locant {k}");
    }
    assert!(t.iter().any(|x| x == "2-methylbutane"));
    let (_, d) = go("chem_functional", json!({"mode": "name", "smiles": "CC(C)CC(O)C"}));
    assert_eq!(d["iupac_name"], "4-methylpentan-2-ol");
    assert_eq!(d["chain_length"], 5);
    let (_, d) = go("chem_functional", json!({"mode": "name", "name": "propan-2-ol"}));
    assert_eq!(d["formula"], "C3H8O");
    let (_, d) = go("chem_functional", json!({"mode": "name", "name": "chloroethane"}));
    assert_eq!(d["iupac_name"], "chloroethane");
    let (_, d) = go("chem_functional", json!({"mode": "name", "name": "ethanoic acid"}));
    assert_eq!(d["name"], "ethanoic acid");
}

#[test]
fn homologous_series_trend() {
    let (_, d) = go("chem_functional", json!({"mode": "homologous"}));
    assert_eq!(d["general_formula"], "\\mathrm{C_nH_{2n+2}}");
    assert_eq!(d["rising"], true);
    assert_eq!(d["boiling_points_c"].as_array().unwrap().len(), 10);
    assert_eq!(d["formulas"][3], "C4H10");
    assert_eq!(d["names"][3], "butane");
    for k in ["alkene", "alkyne", "alcohol"] {
        let (_, d) = go("chem_functional", json!({"mode": "homologous", "series": k}));
        assert_eq!(d["rising"], true, "{k}");
    }
    let (_, d) = go("chem_functional", json!({"mode": "homologous", "series": "alcohol"}));
    assert_eq!(d["formulas"][1], "C2H6O");
}

#[test]
fn errors_are_clear() {
    let mut s = session("2.5d");
    assert!(fail(&mut s, "chem_isomer", json!({"mode": "bogus"})).contains("unknown mode"));
    assert!(fail(&mut s, "chem_isomer", json!({"mode": "structural", "formula": "C8H18"})).contains("at most 6"));
    assert!(fail(&mut s, "chem_isomer", json!({"mode": "structural", "formula": "XYZ"})).len() > 5);
    assert!(fail(&mut s, "chem_isomer", json!({"mode": "structural", "molecule": "x"})).contains("formula"));
    assert!(fail(&mut s, "chem_isomer", json!({"mode": "geometric", "formula": "C4H10"})).contains("structural"));
    assert!(fail(&mut s, "chem_isomer", json!({"mode": "geometric", "molecule": "propane"})).contains("unknown molecule"));
    assert!(fail(&mut s, "chem_isomer", json!({"mode": "optical", "molecule": "CC(O)C"})).contains("0 chiral"));
    assert!(fail(&mut s, "chem_isomer", json!({"mode": "conformers", "molecule": "x"})).contains("unknown molecule"));
    assert!(fail(&mut s, "chem_isomer", json!({"mode": "geometric", "yaw": 3})).contains("yaw"));
    assert!(fail(&mut s, "chem_functional", json!({"mode": "bogus"})).contains("unknown mode"));
    assert!(fail(&mut s, "chem_functional", json!({"mode": "name", "name": "zzz"})).contains("unknown name"));
    assert!(fail(&mut s, "chem_functional", json!({"mode": "table", "name": "x"})).contains("mode `name`"));
    assert!(fail(&mut s, "chem_functional", json!({"mode": "homologous", "series": "x"})).contains("unknown series"));
    assert!(fail(&mut s, "chem_functional", json!({"mode": "name", "name": "ethane", "smiles": "CC"})).contains("not both"));
}

fn cases() -> Vec<(&'static str, Value)> {
    let mut v: Vec<(&'static str, Value)> = vec![];
    for f in ["C4H10", "C5H12", "C6H14", "C3H8O", "C2H6O"] {
        v.push(("chem_isomer", json!({"mode": "structural", "formula": f})));
    }
    for m in ["but-2-ene", "1,2-dichloroethene", "1-bromo-2-chloroethene"] {
        v.push(("chem_isomer", json!({"mode": "geometric", "molecule": m})));
    }
    for m in ["2-butanol", "alanine", "lactic acid"] {
        v.push(("chem_isomer", json!({"mode": "optical", "molecule": m})));
    }
    for m in ["ethane", "butane", "cyclohexane"] {
        v.push(("chem_isomer", json!({"mode": "conformers", "molecule": m})));
    }
    v.push(("chem_functional", json!({"mode": "table"})));
    for n in ["2-methylbutane", "propan-2-ol", "ethanoic acid", "2,2-dimethylbutane", "but-1-ene"] {
        v.push(("chem_functional", json!({"mode": "name", "name": n})));
    }
    v.push(("chem_functional", json!({"mode": "name", "smiles": "CC(C)CC(O)C"})));
    for k in ["alkane", "alkene", "alkyne", "alcohol"] {
        v.push(("chem_functional", json!({"mode": "homologous", "series": k})));
    }
    v
}

#[test]
fn lint_clean_in_both_looks_scene_valid_and_text_size() {
    for style in ["2.5d", "flat"] {
        for (tool, args) in cases() {
            let mut s = session(style);
            let mut a = args.clone();
            a["style"] = json!(style);
            run(&mut s, tool, a);
            let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
            assert!(sc.validate().is_empty(), "{tool} {args}: {:?}", sc.validate());
            let lint = call(&mut s, "lint_scene", json!({})).unwrap();
            let iss = lint.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
            assert!(iss.is_empty(), "{style} {tool} {args}: {iss:#?}");
            for o in objs(&s) {
                if let Some(size) = o["size"].as_f64() {
                    if o["type"] == "text" || o["type"] == "math" {
                        assert!(size >= 20.0, "{tool} {args}: {}: size {size}", o["id"]);
                    }
                }
            }
        }
    }
}

#[test]
fn raised_cards_in_2_5d_and_none_when_flat() {
    for (tool, args) in [("chem_isomer", json!({"mode": "optical"})), ("chem_functional", json!({"mode": "table"}))] {
        let mut s = session("2.5d");
        let mut a = args.clone();
        a["id"] = json!("x");
        run(&mut s, tool, a.clone());
        assert!(objs(&s).iter().any(|o| o["id"].as_str().is_some_and(|i| i.starts_with("plate_x_main"))));
        let mut f = session("flat");
        a["style"] = json!("flat");
        run(&mut f, tool, a);
        assert!(!objs(&f).iter().any(|o| o["id"].as_str().is_some_and(|i| i.contains("plate_x_main_"))));
    }
}

#[test]
fn showcase_images() {
    if std::env::var("SHOWCASE").is_err() {
        return;
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../projects/chemistry/showcase");
    std::fs::create_dir_all(&dir).unwrap();
    let only = std::env::var("SHOWCASE_ONLY").ok();
    for (k, (tool, args)) in cases().into_iter().enumerate() {
        let name = format!("{}-{}", tool.trim_start_matches("chem_"), args["mode"].as_str().unwrap());
        let sub = args.as_object().unwrap().iter().filter(|(k, _)| *k != "mode").map(|(_, v)| v.as_str().unwrap_or("").replace([',', ' ', '(', ')'], "")).collect::<Vec<_>>().join("-");
        let name = if sub.is_empty() { name } else { format!("{name}-{sub}") };
        let _ = k;
        if only.as_ref().is_some_and(|o| !o.split(',').any(|x| name.contains(x))) {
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
            std::fs::write(dir.join(format!("p6c-{name}{suffix}.png")), prayog_raster::encode_png(&img).unwrap()).unwrap();
        }
    }
}
