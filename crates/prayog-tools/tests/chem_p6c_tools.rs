//! Chemistry P6c parts 2 and 3 (`chem_mechanism` at the end): the `chem_isomer` and `chem_functional` tools. Isomer counts and names shown, E/Z labels, the chiral star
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
    for m in MODES {
        v.push(("chem_mechanism", json!({"mode": m})));
    }
    v.push(("chem_mechanism", json!({"mode": "electrophilic_addition", "alkene": "propene"})));
    v.push(("chem_mechanism", json!({"mode": "sn1", "step": 2})));
    v
}

const MODES: [&str; 8] = ["sn2", "sn1", "e1", "e2", "electrophilic_addition", "nucleophilic_addition", "esterification", "radical_substitution"];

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
        let sub = args.as_object().unwrap().iter().filter(|(k, _)| *k != "mode").map(|(_, v)| v.as_str().map(String::from).unwrap_or_else(|| format!("step{v}")).replace([',', ' ', '(', ')'], "")).collect::<Vec<_>>().join("-");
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

// ------------------------------------------------------------------ chem_mechanism

fn per_step(d: &Value) -> Vec<usize> {
    d["arrows_per_step"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap() as usize).collect()
}

#[test]
fn arrows_per_step() {
    for (mode, want) in [("sn2", vec![2]), ("sn1", vec![1, 1]), ("e1", vec![1, 2]), ("e2", vec![3]), ("electrophilic_addition", vec![2, 1]), ("nucleophilic_addition", vec![2, 2]), ("esterification", vec![1, 2, 2, 2]), ("radical_substitution", vec![2, 2, 2, 2])] {
        let (_, d) = go("chem_mechanism", json!({"mode": mode}));
        assert_eq!(per_step(&d), want, "{mode}");
        assert_eq!(d["step_count"], want.len(), "{mode}");
    }
    // one step at a time
    let (_, d) = go("chem_mechanism", json!({"mode": "sn1", "step": 2}));
    assert_eq!(per_step(&d), vec![1]);
    assert_eq!(d["steps_shown"], json!([2]));
}

#[test]
fn arrow_heads_double_for_pairs_and_fish_hook_for_radicals() {
    let (_, d) = go("chem_mechanism", json!({"mode": "radical_substitution"}));
    let arrows = d["arrows"].as_array().unwrap();
    assert_eq!(arrows.len(), 8);
    assert!(arrows.iter().all(|a| a["head"] == "fish_hook" && a["electrons"] == 1), "radical steps use fish-hook arrows only");
    for m in ["sn2", "sn1", "e1", "e2", "electrophilic_addition", "nucleophilic_addition", "esterification"] {
        let (_, d) = go("chem_mechanism", json!({"mode": m}));
        assert!(d["arrows"].as_array().unwrap().iter().all(|a| a["head"] == "double"), "{m}");
    }
}

#[test]
fn markovnikov_product_and_carbocation() {
    let (s, d) = go("chem_mechanism", json!({"mode": "electrophilic_addition", "alkene": "propene"}));
    assert_eq!(d["product_name"], "2-bromopropane");
    assert_eq!(d["markovnikov"], true);
    assert_eq!(d["carbocation"], "secondary");
    assert!(texts(&s).iter().any(|t| t.contains("2-bromopropane")));
    let (_, d) = go("chem_mechanism", json!({"mode": "electrophilic_addition"}));
    assert_eq!(d["product_name"], "bromoethane");
}

#[test]
fn stereochemistry_is_noted() {
    let (s, d) = go("chem_mechanism", json!({"mode": "sn2"}));
    assert_eq!(d["inversion"], true);
    assert!(d["stereochemistry"].as_str().unwrap().contains("inversion"));
    assert!(texts(&s).iter().any(|t| t.contains("inverted")));
    let (s, d) = go("chem_mechanism", json!({"mode": "sn1"}));
    assert_eq!(d["racemic"], true);
    assert!(d["stereochemistry"].as_str().unwrap().contains("racemic"));
    assert!(texts(&s).iter().any(|t| t == "OH on wedge") && texts(&s).iter().any(|t| t == "OH on dash"));
}

/// Distance from `p` to the nearest point of any bond or dashed line (a polyline object named `<id>_l<n>`).
fn near_line(s: &Session, id: &str, p: (f64, f64)) -> f64 {
    let mut best = f64::MAX;
    for o in objs(s) {
        let oid = o["id"].as_str().unwrap_or("");
        let rest = oid.strip_prefix(&format!("{id}_l")).unwrap_or("");
        if rest.is_empty() || !rest.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let pts: Vec<(f64, f64)> = o["points"].as_array().map(|a| a.iter().map(|q| (num(&q[0]), num(&q[1]))).collect()).unwrap_or_default();
        for w in pts.windows(2) {
            let (a, b) = (w[0], w[1]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let l2 = (dx * dx + dy * dy).max(1e-12);
            let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2).clamp(0.0, 1.0);
            best = best.min((p.0 - (a.0 + t * dx)).hypot(p.1 - (a.1 + t * dy)));
        }
    }
    best
}

fn near_point(s: &Session, id: &str, prefix: &str, p: (f64, f64)) -> f64 {
    objs(s).iter().filter(|o| o["id"].as_str().is_some_and(|i| i.starts_with(&format!("{id}_{prefix}")))).map(|o| (num(&o["x"]) - p.0).hypot(num(&o["y"]) - p.1)).fold(f64::MAX, f64::min)
}

fn near_label(s: &Session, p: (f64, f64)) -> f64 {
    objs(s).iter().filter(|o| o["type"] == "math").map(|o| (num(&o["at"][0]) - p.0).hypot(num(&o["at"][1]) - p.1)).fold(f64::MAX, f64::min)
}

#[test]
fn every_arrow_starts_on_a_lone_pair_or_bond_and_ends_on_an_atom_or_bond() {
    let mut checked = 0;
    for (mode, extra) in [("sn2", json!({})), ("sn1", json!({})), ("e1", json!({})), ("e2", json!({})), ("electrophilic_addition", json!({})), ("electrophilic_addition", json!({"alkene": "propene"})), ("nucleophilic_addition", json!({})), ("esterification", json!({})), ("radical_substitution", json!({}))] {
        let mut a = json!({"mode": mode, "id": "m"});
        for (k, v) in extra.as_object().unwrap() {
            a[k] = v.clone();
        }
        let mut s = session("2.5d");
        let d = run(&mut s, "chem_mechanism", a).data;
        let curves: Vec<Value> = objs(&s).into_iter().filter(|o| o["id"].as_str().is_some_and(|i| i.starts_with("m_arrow") && !i.ends_with("_h"))).collect();
        let arrows = d["arrows"].as_array().unwrap();
        assert_eq!(curves.len(), arrows.len(), "{mode}: one curve per arrow");
        for (c, a) in curves.iter().zip(arrows) {
            let pts: Vec<(f64, f64)> = c["points"].as_array().unwrap().iter().map(|q| (num(&q[0]), num(&q[1]))).collect();
            assert!(pts.len() > 20, "{mode}: a smooth curve, not a segment");
            let (f, t) = ((num(&a["from"]["world"][0]), num(&a["from"]["world"][1])), (num(&a["to"]["world"][0]), num(&a["to"]["world"][1])));
            assert!((pts[0].0 - f.0).hypot(pts[0].1 - f.1) < 0.01, "{mode}: curve starts at the recorded start");
            let last = pts[pts.len() - 1];
            assert!((last.0 - t.0).hypot(last.1 - t.1) < 0.01, "{mode}: curve ends at the recorded end");
            // start: on a lone pair / electron marker, or on a bond (within 5 px = 0.07 m)
            let ok_from = match a["from"]["kind"].as_str().unwrap() {
                "lone_pair" => near_point(&s, "m", "lp", f) < 0.07,
                "electron" => near_point(&s, "m", "e", f) < 0.07,
                "bond" => near_line(&s, "m", f) < 0.07,
                k => panic!("{mode}: arrow starts on {k}"),
            };
            assert!(ok_from, "{mode}: arrow start {f:?} is not on a lone pair or bond ({})", a["from"]["kind"]);
            let ok_to = match a["to"]["kind"].as_str().unwrap() {
                "bond" => near_line(&s, "m", t) < 0.07,
                "atom" => near_label(&s, t) < 0.9 || near_line(&s, "m", t) < 0.9,
                k => panic!("{mode}: arrow ends on {k}"),
            };
            assert!(ok_to, "{mode}: arrow end {t:?} is not on an atom or bond");
            checked += 1;
        }
    }
    assert_eq!(checked, 2 + 2 + 3 + 3 + 3 + 3 + 4 + 7 + 8);
}

#[test]
fn mechanism_errors_and_options() {
    let mut s = session("2.5d");
    assert!(fail(&mut s, "chem_mechanism", json!({"mode": "bogus"})).contains("unknown mode"));
    assert!(fail(&mut s, "chem_mechanism", json!({"mode": "sn2", "step": 2})).contains("step must be 1 to 1"));
    assert!(fail(&mut s, "chem_mechanism", json!({"mode": "sn2", "alkene": "propene"})).contains("electrophilic_addition"));
    assert!(fail(&mut s, "chem_mechanism", json!({"mode": "electrophilic_addition", "alkene": "x"})).contains("unknown alkene"));
    assert!(fail(&mut s, "chem_mechanism", json!({"mode": "sn1", "step_time": 0})).contains("step_time"));
}

#[test]
fn animation_reveals_steps_in_sequence() {
    let (s1, d1) = go("chem_mechanism", json!({"mode": "esterification"}));
    let (s2, d2) = go("chem_mechanism", json!({"mode": "esterification", "animate": true, "step_time": 4}));
    let t1 = d1["end"].as_f64().unwrap();
    let t2 = d2["end"].as_f64().unwrap();
    assert!(t2 > t1 + 11.0, "three more steps of 4 s: {t1} {t2}");
    let starts = |s: &Session| -> std::collections::BTreeSet<i64> { s.scene()["timeline"].as_array().unwrap().iter().filter(|a| a["target"].as_str().is_some_and(|t| t.contains("_arrow") && !t.ends_with("_h"))).map(|a| (a["start"].as_f64().unwrap() * 100.0).round() as i64).collect() };
    assert_eq!(starts(&s1).len(), 1);
    assert_eq!(starts(&s2).len(), 4, "the arrows of the four steps appear at four different times");
}

#[test]
fn counts() {
    assert_eq!(prayog_tools::registry().len(), 300);
    assert_eq!(prayog_tools::toolsets().iter().find(|t| t.0 == "chemistry").map(|t| t.1), Some(19));
}
