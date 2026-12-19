//! Chemistry P7 (remaining topics): `chem_bonding`, `chem_imf`, `chem_phase` and `chem_spectra`. Phase-diagram values and
//! slopes, the CO2 sublimation at 1 atm, the H-alpha line from the Rydberg formula, the water boiling-point anomaly, the
//! 35Cl/37Cl 3:1 pattern, ethanol NMR (3:2:1, triplet/quartet/singlet), the IR carbonyl band, ionic electron transfer; lint in
//! both looks, scene validity, text size, counts. `SHOWCASE=1` renders every mode in both looks to projects/chemistry/showcase/.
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
fn f(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("not a number: {v}"))
}

fn cases() -> Vec<(&'static str, Value)> {
    let mut v: Vec<(&'static str, Value)> = vec![];
    for c in ["NaCl", "MgO", "CaCl2", "LiF"] {
        v.push(("chem_bonding", json!({"mode": "ionic", "compound": c})));
    }
    for m in ["H2", "Cl2", "H2O", "NH3", "CH4", "O2", "N2"] {
        v.push(("chem_bonding", json!({"mode": "covalent", "molecule": m})));
    }
    for m in ["Na", "Mg", "Al"] {
        v.push(("chem_bonding", json!({"mode": "metallic", "metal": m})));
    }
    v.push(("chem_bonding", json!({"mode": "metallic", "animate": true})));
    v.push(("chem_bonding", json!({"mode": "compare"})));
    for sr in ["noble", "alkanes"] {
        v.push(("chem_imf", json!({"mode": "london", "series": sr})));
    }
    v.push(("chem_imf", json!({"mode": "dipole"})));
    for m in ["water", "HF", "NH3"] {
        v.push(("chem_imf", json!({"mode": "hbond", "molecule": m})));
    }
    v.push(("chem_imf", json!({"mode": "compare"})));
    for sb in ["water", "co2"] {
        v.push(("chem_phase", json!({"mode": "diagram", "substance": sb})));
        v.push(("chem_phase", json!({"mode": "path", "substance": sb})));
        v.push(("chem_phase", json!({"mode": "heating_curve", "substance": sb})));
    }
    for e in ["H", "He", "Na", "Hg", "all"] {
        v.push(("chem_spectra", json!({"mode": "emission", "element": e})));
    }
    for m in ["ethanol", "ethanoic acid", "propanone", "ethylamine"] {
        v.push(("chem_spectra", json!({"mode": "ir", "molecule": m})));
    }
    for m in ["ethanol", "propanone", "chloromethane"] {
        v.push(("chem_spectra", json!({"mode": "mass", "molecule": m})));
    }
    for m in ["ethanol", "ethyl ethanoate", "propanone"] {
        v.push(("chem_spectra", json!({"mode": "nmr", "molecule": m})));
    }
    v.push(("chem_phase", json!({"mode": "diagram", "substance": "water", "t_c": 100, "p_bar": 0.01})));
    v.push(("chem_phase", json!({"mode": "path", "substance": "water", "path": "isothermal"})));
    v.push(("chem_phase", json!({"mode": "path", "substance": "co2", "path": "isothermal", "animate": true})));
    v
}

#[test]
fn lint_clean_in_both_looks_scene_valid_and_text_size() {
    let mut bad: Vec<String> = vec![];
    for style in ["2.5d", "flat"] {
        for (tool, args) in cases() {
            let mut s = session(style);
            let mut a = args.clone();
            a["style"] = json!(style);
            run(&mut s, tool, a);
            let sc: Scene = serde_json::from_value(s.scene().clone()).unwrap();
            if !sc.validate().is_empty() {
                bad.push(format!("{style} {tool} {args}: invalid {:?}", sc.validate()));
            }
            let lint = call(&mut s, "lint_scene", json!({})).unwrap();
            let iss = lint.data.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
            for i in &iss {
                bad.push(format!("{style} {tool} {args}: {}", i["message"]));
            }
            for o in objs(&s) {
                if let Some(size) = o["size"].as_f64() {
                    if (o["type"] == "text" || o["type"] == "math") && size < 20.0 {
                        bad.push(format!("{tool} {args}: {}: size {size}", o["id"]));
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} problems:\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn showcase_images() {
    if std::env::var("SHOWCASE").is_err() {
        return;
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../projects/chemistry/showcase");
    std::fs::create_dir_all(&dir).unwrap();
    let only = std::env::var("SHOWCASE_ONLY").ok();
    for (tool, args) in cases() {
        let name = format!("{}-{}", tool.trim_start_matches("chem_"), args["mode"].as_str().unwrap());
        let sub = args.as_object().unwrap().iter().filter(|(k, _)| *k != "mode").map(|(_, v)| v.as_str().map(String::from).unwrap_or_else(|| format!("{v}")).replace([',', ' ', '(', ')', '.', '-'], "")).collect::<Vec<_>>().join("-");
        let name = if sub.is_empty() { name } else { format!("{name}-{sub}") };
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
            std::fs::write(dir.join(format!("p7-{name}{suffix}.png")), prayog_raster::encode_png(&img).unwrap()).unwrap();
        }
    }
}

// ------------------------------------------------------------------ P7 content tests

fn pos(o: &Value, k: &str) -> f64 {
    o[k].as_str().map(|x| x.parse::<f64>().unwrap()).or_else(|| o[k].as_f64()).unwrap_or_else(|| panic!("{o}"))
}

/// Expected world position of (T in deg C, P in Pa) from the plot axes in the data.
fn expect_xy(d: &Value, t_c: f64, p_pa: f64) -> (f64, f64) {
    let pl = &d["plot"];
    let (x0, y0, x1, y1) = (f(&pl["x0"]), f(&pl["y0"]), f(&pl["x1"]), f(&pl["y1"]));
    let (t0, t1, l0, l1) = (f(&pl["t_min_c"]), f(&pl["t_max_c"]), f(&pl["log_p_min"]), f(&pl["log_p_max"]));
    (x0 + (t_c - t0) / (t1 - t0) * (x1 - x0), y0 + (p_pa.log10() - l0) / (l1 - l0) * (y1 - y0))
}

fn marker(s: &Session, name: &str) -> (f64, f64) {
    let o = objs(s).into_iter().find(|o| o["id"] == name).unwrap_or_else(|| panic!("no object {name}"));
    (pos(&o, "x"), pos(&o, "y"))
}

#[test]
fn water_triple_and_critical_points_are_at_the_right_values_and_places() {
    let (s, d) = go("chem_phase", json!({"mode": "diagram", "substance": "water"}));
    assert!((f(&d["triple_point"]["t_c"]) - 0.01).abs() < 0.005 && (f(&d["triple_point"]["p_pa"]) - 611.657).abs() < 1e-6);
    assert!((f(&d["critical_point"]["t_c"]) - 374.0).abs() < 0.1 && (f(&d["critical_point"]["p_pa"]) - 22.064e6).abs() < 1e4);
    for (name, key) in [("phase_triple_pt", "triple_point"), ("phase_critical_pt", "critical_point")] {
        let (ex, ey) = expect_xy(&d, f(&d[key]["t_c"]), f(&d[key]["p_pa"]));
        let (x, y) = marker(&s, name);
        assert!((x - ex).abs() < 1e-3 && (y - ey).abs() < 1e-3, "{name}: ({x}, {y}) against ({ex}, {ey})");
    }
    let t = texts(&s);
    assert!(t.iter().any(|x| x == "0.01 °C, 611.657 Pa"), "{t:?}");
    assert!(t.iter().any(|x| x == "374 °C, 22.06 MPa"), "{t:?}");
    let (_, c) = go("chem_phase", json!({"mode": "diagram", "substance": "co2"}));
    assert!((f(&c["triple_point"]["t_c"]) + 56.6).abs() < 0.06 && (f(&c["triple_point"]["p_pa"]) / 1e5 - 5.18).abs() < 0.01);
    assert!((f(&c["critical_point"]["t_c"]) - 31.0).abs() < 0.1 && (f(&c["critical_point"]["p_pa"]) / 1e5 - 73.8).abs() < 0.1);
}

#[test]
fn co2_sublimes_at_1_atm_and_water_melts_and_boils() {
    let (_, c) = go("chem_phase", json!({"mode": "diagram", "substance": "co2"}));
    assert_eq!(c["sublimes_at_1_atm"], true);
    assert_eq!(c["phases_at_1_atm"], json!(["solid", "gas"]));
    assert!(f(&c["triple_point"]["p_pa"]) > 101_325.0, "CO2 triple point is above 1 atm");
    let (_, w) = go("chem_phase", json!({"mode": "diagram", "substance": "water"}));
    assert_eq!(w["sublimes_at_1_atm"], false);
    assert_eq!(w["phases_at_1_atm"], json!(["solid", "liquid", "gas"]));
    // the path along 1 atm crosses solid -> gas for CO2 and names it
    let (_, p) = go("chem_phase", json!({"mode": "path", "substance": "co2"}));
    assert_eq!(p["phases"], json!(["solid", "gas"]));
    assert_eq!(p["transitions"][0]["name"], "sublimation");
    assert!((f(&p["transitions"][0]["t_c"]) + 78.5).abs() < 0.3, "{}", p["transitions"][0]);
    assert_eq!(p["sublimes"], true);
}

#[test]
fn water_solid_liquid_slope_is_negative_and_co2s_positive() {
    let (_, w) = go("chem_phase", json!({"mode": "diagram", "substance": "water"}));
    assert_eq!(w["melting_slope_sign"], -1);
    assert!(f(&w["melting_slope_pa_per_k"]) < 0.0);
    let (_, c) = go("chem_phase", json!({"mode": "diagram", "substance": "co2"}));
    assert_eq!(c["melting_slope_sign"], 1);
    // the drawn melting curve leans left for water: its highest point is left of the triple point
    let (s, d) = go("chem_phase", json!({"mode": "diagram", "substance": "water", "true_scale": true}));
    assert_eq!(d["melting_curve_exaggeration"], 1.0);
    let tx = marker(&s, "phase_triple_pt").0;
    let curve = objs(&s).into_iter().find(|o| o["type"] == "polyline" && o["color"] == "#4d9bff").expect("melting curve");
    let pts = curve["points"].as_array().unwrap();
    let last_x: f64 = pts[pts.len() - 1][0].as_str().unwrap().parse().unwrap();
    assert!(last_x < tx - 1e-4, "water's melting curve runs left as the pressure rises: {last_x} against {tx}");
    let (s, _) = go("chem_phase", json!({"mode": "diagram", "substance": "co2"}));
    let tx = marker(&s, "phase_triple_pt").0;
    let curve = objs(&s).into_iter().find(|o| o["type"] == "polyline" && o["color"] == "#4d9bff").unwrap();
    let pts = curve["points"].as_array().unwrap();
    assert!(pts[pts.len() - 1][0].as_str().unwrap().parse::<f64>().unwrap() > tx + 1e-4);
}

#[test]
fn phase_paths_heating_curve_and_state() {
    let (_, w) = go("chem_phase", json!({"mode": "path"}));
    let tr = w["transitions"].as_array().unwrap();
    assert_eq!((tr[0]["name"].as_str(), tr[1]["name"].as_str()), (Some("melting"), Some("boiling")));
    assert!(f(&tr[0]["t_c"]).abs() < 0.5 && (f(&tr[1]["t_c"]) - 100.0).abs() < 0.5);
    let (_, c) = go("chem_phase", json!({"mode": "path", "substance": "co2", "path": "isothermal"}));
    assert_eq!(c["phases"], json!(["gas", "liquid"]));
    assert!((f(&c["transitions"][0]["p_bar"]) - 64.0).abs() < 4.0, "CO2 condenses near 64 bar at 25 deg C: {}", c["transitions"][0]);
    let (_, d) = go("chem_phase", json!({"mode": "diagram", "substance": "water", "t_c": 25, "p_bar": 1.01325}));
    assert_eq!(d["state"]["phase"], "liquid");
    let (_, d) = go("chem_phase", json!({"mode": "diagram", "substance": "water", "t_c": 400, "p_bar": 300}));
    assert_eq!(d["state"]["phase"], "supercritical fluid");
    let (_, h) = go("chem_phase", json!({"mode": "heating_curve"}));
    assert!((f(&h["total_heat_kj_per_g"]) - 3.135).abs() < 0.01, "{}", h["total_heat_kj_per_g"]);
    assert_eq!(h["segments"].as_array().unwrap().len(), 5);
    let (_, hc) = go("chem_phase", json!({"mode": "heating_curve", "substance": "co2"}));
    assert_eq!(hc["liquid_phase_present"], false);
    // animation moves a point with a tracker
    let (s, _) = go("chem_phase", json!({"mode": "path", "animate": true}));
    assert!(s.scene()["trackers"].as_object().unwrap().contains_key("phase_path"));
}

#[test]
fn hydrogen_lines_come_from_the_rydberg_formula() {
    let (s, d) = go("chem_spectra", json!({"mode": "emission", "element": "H"}));
    assert!((f(&d["h_alpha_nm"]) - 656.3).abs() < 0.5, "H-alpha {}", d["h_alpha_nm"]);
    for (n, want) in [(3, 656.3), (4, 486.1), (5, 434.0), (6, 410.2)] {
        let h = &d["hydrogen"][n - 3];
        assert!((f(&h["wavelength_air_nm"]) - want).abs() < 0.5, "n={n}: {h}");
        // the vacuum value follows the formula exactly
        let rh = f(&d["rydberg_constant_per_m"]);
        let vac = 1e9 / (rh * (0.25 - 1.0 / (n * n) as f64));
        assert!((f(&h["wavelength_vacuum_nm"]) - vac).abs() < 1e-9);
    }
    assert!(texts(&s).iter().any(|t| t.contains("656.3")));
    let (_, na) = go("chem_spectra", json!({"mode": "emission", "element": "Na"}));
    let l = na["elements"][0]["lines_nm"].as_array().unwrap();
    assert!(l.iter().any(|x| f(x) == 589.0) && l.iter().any(|x| f(x) == 589.6));
}

#[test]
fn ir_carbonyl_band_of_propanone_and_other_bands() {
    let (_, d) = go("chem_spectra", json!({"mode": "ir", "molecule": "propanone"}));
    let c = f(&d["carbonyl_band_cm1"]);
    assert!((1680.0..=1750.0).contains(&c), "C=O at {c}");
    let co = d["bands"].as_array().unwrap().iter().find(|b| b["bond"] == "C=O").unwrap();
    assert_eq!(co["range_cm1"], json!([1680.0, 1750.0]));
    assert!(f(&co["transmittance_min"]) < 40.0, "a clear dip");
    assert!(d["bands"].as_array().unwrap().iter().all(|b| b["bond"] != "O-H"), "no O-H in propanone");
    let (_, e) = go("chem_spectra", json!({"mode": "ir", "molecule": "ethanol"}));
    let oh = e["bands"].as_array().unwrap().iter().find(|b| b["bond"] == "O-H").unwrap();
    assert_eq!(oh["range_cm1"], json!([3200.0, 3550.0]));
    assert_eq!(oh["broad"], true);
    assert!(e["bands"].as_array().unwrap().iter().all(|b| b["bond"] != "C=O"));
    let (_, a) = go("chem_spectra", json!({"mode": "ir", "molecule": "ethylamine"}));
    assert!(a["bands"].as_array().unwrap().iter().any(|b| b["bond"] == "N-H"));
}

#[test]
fn chlorine_isotope_pattern_is_three_to_one() {
    let (s, d) = go("chem_spectra", json!({"mode": "mass", "molecule": "chloromethane"}));
    let p = &d["isotope_pattern"];
    assert_eq!((p["m_mz"].as_u64(), p["m_plus_2_mz"].as_u64()), (Some(50), Some(52)));
    let r = f(&p["ratio_m_to_m_plus_2"]);
    assert!((2.8..=3.3).contains(&r), "M : M+2 = {r}");
    assert_eq!(d["base_peak_mz"], 50);
    let t = texts(&s);
    assert!(t.iter().any(|x| x == "50") && t.iter().any(|x| x == "52"));
    // M+1 from 13C is about 1.1 % of M for one carbon
    assert!((f(&d["m_plus_1_percent_of_m"]) - 1.1).abs() < 0.1);
    let (_, e) = go("chem_spectra", json!({"mode": "mass", "molecule": "ethanol"}));
    assert_eq!((e["molecular_ion_mz"].as_u64(), e["base_peak_mz"].as_u64()), (Some(46), Some(31)));
    assert!(e["isotope_pattern"].is_null());
    let (_, a) = go("chem_spectra", json!({"mode": "mass", "molecule": "propanone"}));
    assert_eq!(a["base_peak_mz"], 43);
}

#[test]
fn ethanol_nmr_has_three_signals_with_3_2_1_and_the_right_splitting() {
    let (s, d) = go("chem_spectra", json!({"mode": "nmr", "molecule": "ethanol"}));
    assert_eq!(d["signal_count"], 3);
    let sg = d["signals"].as_array().unwrap();
    let by = |m: &str| sg.iter().find(|x| x["multiplicity"] == m).unwrap_or_else(|| panic!("no {m}: {sg:?}"));
    assert_eq!((by("triplet")["integration"].as_u64(), by("quartet")["integration"].as_u64(), by("singlet")["integration"].as_u64()), (Some(3), Some(2), Some(1)));
    assert_eq!(by("triplet")["line_intensities"], json!([1, 2, 1]));
    assert_eq!(by("quartet")["line_intensities"], json!([1, 3, 3, 1]));
    assert_eq!(by("triplet")["group"], "CH3");
    assert_eq!(by("quartet")["group"], "CH2");
    assert_eq!(d["tms_ppm"], 0);
    assert_eq!(d["scale_ppm"], json!([12, 0]));
    assert!(texts(&s).iter().any(|t| t == "TMS"));
    let (_, ee) = go("chem_spectra", json!({"mode": "nmr", "molecule": "ethyl ethanoate"}));
    assert_eq!(ee["integration_ratio"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap()).collect::<Vec<_>>(), [3, 3, 2]);
    let (_, a) = go("chem_spectra", json!({"mode": "nmr", "molecule": "propanone"}));
    assert_eq!(a["signal_count"], 1);
    assert_eq!(a["signals"][0]["multiplicity"], "singlet");
}

#[test]
fn water_boiling_point_anomaly_is_in_the_hydride_data() {
    let (_, d) = go("chem_imf", json!({"mode": "hbond", "molecule": "water"}));
    let g = d["hydrides"].as_array().unwrap();
    let g16 = g.iter().find(|x| x["group"] == 16).unwrap();
    let bp = |g: &Value, f_: &str| f(&g["boiling_points_c"].as_array().unwrap().iter().find(|x| x["formula"] == f_).unwrap()["boiling_point_c"]);
    assert_eq!(bp(g16, "H2O"), 100.0);
    assert!(bp(g16, "H2O") > bp(g16, "H2S") + 100.0, "H2O boils far above H2S");
    assert_eq!(g16["anomalous"], true);
    assert!(f(&d["anomaly_k"]) > 150.0, "{}", d["anomaly_k"]);
    for grp in [15, 17] {
        assert_eq!(g.iter().find(|x| x["group"] == grp).unwrap()["anomalous"], true, "group {grp}");
    }
    assert_eq!(g.iter().find(|x| x["group"] == 14).unwrap()["anomalous"], false, "CH4 follows the trend");
    assert_eq!(d["bond_angle_deg"], 180);
    for m in ["HF", "NH3"] {
        let (_, h) = go("chem_imf", json!({"mode": "hbond", "molecule": m}));
        assert!(f(&h["anomaly_k"]) > 40.0, "{m}");
    }
}

#[test]
fn london_dipole_and_ladder_data() {
    for sr in ["noble", "alkanes"] {
        let (_, d) = go("chem_imf", json!({"mode": "london", "series": sr}));
        assert_eq!(d["boiling_point_rises_with_electrons"], true, "{sr}");
    }
    let (_, d) = go("chem_imf", json!({"mode": "dipole"}));
    assert!((f(&d["boiling_point_difference_k"]) - 56.5).abs() < 0.1);
    assert_eq!(d["same_molar_mass"], 58);
    let (s, l) = go("chem_imf", json!({"mode": "compare"}));
    assert_eq!(l["strength_increases"], true);
    let lad = l["ladder"].as_array().unwrap();
    assert_eq!((f(&lad[0]["low_kj_mol"]), f(&lad[0]["high_kj_mol"])), (0.05, 40.0));
    assert!(texts(&s).iter().any(|t| t == "hydrogen bond"));
}

#[test]
fn ionic_electron_transfer_na_loses_1_and_mg_loses_2() {
    let (_, na) = go("chem_bonding", json!({"mode": "ionic", "compound": "NaCl"}));
    assert_eq!((na["electrons_lost"].as_u64(), na["cation"]["charge"].as_i64(), na["anion"]["charge"].as_i64()), (Some(1), Some(1), Some(-1)));
    assert_eq!(na["cation"]["shells_before"], "2,8,1");
    assert_eq!(na["cation"]["shells_after"], "2,8");
    assert_eq!(na["anion"]["shells_after"], "2,8,8");
    let (s, mg) = go("chem_bonding", json!({"mode": "ionic", "compound": "MgO"}));
    assert_eq!((mg["electrons_lost"].as_u64(), mg["anion"]["electrons_gained"].as_u64(), mg["cation"]["charge"].as_i64()), (Some(2), Some(2), Some(2)));
    assert_eq!(mg["electrons_transferred"], 2);
    // MgO: one arrow, labelled with 2 electrons
    assert!(texts(&s).iter().any(|t| t.starts_with("2 e")), "{:?}", texts(&s));
    let (s, ca) = go("chem_bonding", json!({"mode": "ionic", "compound": "CaCl2"}));
    assert_eq!((ca["electrons_lost"].as_u64(), ca["electrons_gained_per_anion"].as_u64(), ca["electrons_transferred"].as_u64()), (Some(2), Some(1), Some(2)));
    assert_eq!(ca["ratio"], "1:2");
    assert_eq!(texts(&s).iter().filter(|t| t.starts_with("1 e")).count(), 2, "one arrow to each chlorine");
    for c in ["NaCl", "MgO", "CaCl2", "LiF"] {
        let (_, d) = go("chem_bonding", json!({"mode": "ionic", "compound": c}));
        assert_eq!(d["charge_balanced"], true, "{c}");
    }
}

#[test]
fn covalent_pairs_shells_and_metallic_sea() {
    for (m, order, pairs, lone_c, bonds) in [("H2", 1, 1, 0, 1), ("Cl2", 1, 1, 3, 1), ("H2O", 1, 2, 2, 2), ("NH3", 1, 3, 1, 3), ("CH4", 1, 4, 0, 4), ("O2", 2, 2, 2, 1), ("N2", 3, 3, 1, 1)] {
        let (_, d) = go("chem_bonding", json!({"mode": "covalent", "molecule": m}));
        assert_eq!((d["bond_order"].as_u64(), d["shared_pairs"].as_u64(), d["central_lone_pairs"].as_u64(), d["bonds"].as_u64()), (Some(order), Some(pairs), Some(lone_c), Some(bonds)), "{m}");
        assert_eq!(d["full_shells"], true, "{m}");
        // electrons: 2 per shared pair + 2 per lone pair account for every valence electron
        assert_eq!(f(&d["valence_electrons"]), 2.0 * (f(&d["shared_pairs"]) + f(&d["lone_pairs"])), "{m}");
    }
    let (s, d) = go("chem_bonding", json!({"mode": "covalent", "molecule": "O2"}));
    assert_eq!(d["bond_type"], "double");
    assert!(texts(&s).iter().any(|t| t.contains("2 shared pairs")));
    let (s, d) = go("chem_bonding", json!({"mode": "metallic", "metal": "Mg"}));
    assert_eq!((d["cation_charge"].as_u64(), d["electrons_drawn"].as_u64(), d["cations_drawn"].as_u64()), (Some(2), Some(30), Some(15)));
    let dots = objs(&s).iter().filter(|o| o["label"] == "marker dot").count();
    assert_eq!(dots, 30);
    let (s, d) = go("chem_bonding", json!({"mode": "metallic", "animate": true}));
    assert_eq!(d["animate"], true);
    assert!(s.scene()["trackers"].as_object().unwrap().contains_key("bond_drift"));
    let (_, c) = go("chem_bonding", json!({"mode": "compare"}));
    assert_eq!(c["types"].as_array().unwrap().len(), 4);
    assert_eq!(c["types"][0]["conducts_solid"], false);
    assert_eq!(c["types"][0]["conducts_molten"], true);
    assert_eq!(c["types"][3]["conducts_solid"], true);
    assert_eq!(c["graphite"]["conducts"], true);
    assert_eq!(c["diamond"]["conducts"], false);
}

#[test]
fn p7_errors_are_clear() {
    let mut s = session("2.5d");
    for t in ["chem_bonding", "chem_imf", "chem_phase", "chem_spectra"] {
        assert!(fail(&mut s, t, json!({"mode": "bogus"})).contains("unknown mode"), "{t}");
    }
    assert!(fail(&mut s, "chem_bonding", json!({"mode": "ionic", "compound": "XeF"})).contains("unknown compound"));
    assert!(fail(&mut s, "chem_bonding", json!({"mode": "covalent", "compound": "NaCl"})).contains("ionic"));
    assert!(fail(&mut s, "chem_bonding", json!({"mode": "metallic", "metal": "Au"})).contains("unknown metal"));
    assert!(fail(&mut s, "chem_bonding", json!({"mode": "covalent", "molecule": "SF6"})).contains("unknown molecule"));
    assert!(fail(&mut s, "chem_imf", json!({"mode": "london", "series": "x"})).contains("unknown series"));
    assert!(fail(&mut s, "chem_imf", json!({"mode": "dipole", "molecule": "water"})).contains("hbond"));
    assert!(fail(&mut s, "chem_imf", json!({"mode": "hbond", "molecule": "HCl"})).contains("unknown molecule"));
    assert!(fail(&mut s, "chem_phase", json!({"mode": "diagram", "substance": "iron"})).contains("unknown substance"));
    assert!(fail(&mut s, "chem_phase", json!({"mode": "heating_curve", "path": "isobaric"})).contains("path"));
    assert!(fail(&mut s, "chem_phase", json!({"mode": "path", "path": "isobaric", "t_c": 5})).contains("isothermal"));
    assert!(fail(&mut s, "chem_phase", json!({"mode": "diagram", "p_bar": -1})).contains("positive"));
    assert!(fail(&mut s, "chem_phase", json!({"mode": "heating_curve", "from": 50, "to": 20})).contains("above"));
    assert!(fail(&mut s, "chem_spectra", json!({"mode": "emission", "element": "Fe"})).contains("unknown element"));
    assert!(fail(&mut s, "chem_spectra", json!({"mode": "ir", "molecule": "benzene"})).contains("unknown molecule"));
    assert!(fail(&mut s, "chem_spectra", json!({"mode": "mass", "element": "H"})).contains("emission"));
    assert!(fail(&mut s, "chem_spectra", json!({"mode": "emission", "molecule": "ethanol"})).contains("ir"));
}

#[test]
fn raised_cards_in_2_5d_and_none_when_flat() {
    for (tool, args) in [("chem_bonding", json!({"mode": "compare"})), ("chem_phase", json!({"mode": "diagram"})), ("chem_spectra", json!({"mode": "nmr"})), ("chem_imf", json!({"mode": "compare"}))] {
        let mut s = session("2.5d");
        let mut a = args.clone();
        a["id"] = json!("x");
        run(&mut s, tool, a.clone());
        assert!(objs(&s).iter().any(|o| o["id"].as_str().is_some_and(|i| i.starts_with("plate_x_main"))), "{tool}");
        let mut fl = session("flat");
        a["style"] = json!("flat");
        run(&mut fl, tool, a);
        assert!(!objs(&fl).iter().any(|o| o["id"].as_str().is_some_and(|i| i.contains("plate_x_main_"))), "{tool}");
    }
}

#[test]
fn counts() {
    assert_eq!(prayog_tools::registry().len(), 300);
    assert_eq!(prayog_tools::toolsets().iter().find(|t| t.0 == "chemistry").map(|t| t.1), Some(19));
    for t in ["chem_bonding", "chem_imf", "chem_phase", "chem_spectra"] {
        assert!(prayog_tools::registry().iter().any(|d| d.name == t && d.toolset == "chemistry"), "{t}");
    }
}
