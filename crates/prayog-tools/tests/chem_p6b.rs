//! Chemistry P6b: the `chem_molecule` fixes (polarity from shape and lone pairs, default views, spin, `\ce` titles) and the new
//! `chem_orbital` and `chem_lattice` tools: closed forms (hydrogenic radial functions, node counts, angular normalisation, atoms per
//! cell, packing efficiency, coordination, NaCl density), tool data, errors, lint in both looks, scene validity and the registry.
//! `SHOWCASE=1` renders every mode in both looks to projects/chemistry/showcase/ (gitignored).
use prayog_core::{frame_compiled, Compiled, Scene};
use prayog_tools::chemistry::lattice as lt;
use prayog_tools::chemistry::molecule as mo;
use prayog_tools::chemistry::orbital as ob;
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
fn mol(k: &str) -> mo::Mol {
    mo::find(k).unwrap_or_else(|| panic!("no molecule {k}"))
}

// ------------------------------------------------------------------ chem_molecule fixes

#[test]
fn polarity_follows_the_shape_and_the_lone_pairs() {
    let polar = ["O3", "H2O", "NH3", "SF4", "ClF3", "HCN", "HCl", "H2S", "CH3OH"];
    let non_polar = ["CO2", "BF3", "CH4", "CCl4", "SF6", "XeF4", "PCl5", "BeCl2", "H2", "O2", "Cl2"];
    for k in polar {
        assert!(mo::is_polar(&mol(k)), "{k} is polar");
        let d = data("chem_molecule", json!({"mode": "polarity", "molecule": k}));
        assert_eq!(d["polar"], true, "tool {k}");
    }
    for k in non_polar {
        assert!(!mo::is_polar(&mol(k)), "{k} is non-polar");
        let d = data("chem_molecule", json!({"mode": "polarity", "molecule": k}));
        assert_eq!(d["polar"], false, "tool {k}");
    }
    // ozone: identical atoms, no polar bond by electronegativity, still polar because of the lone pair on the bent centre
    let o3 = mol("O3");
    close(mo::bond_dipoles(&o3).iter().map(|b| b.2).sum::<f64>(), 0.0, 1e-12, "no EN difference in O3");
    assert!(!mo::symmetric_shape(&o3, o3.center));
    let d = data("chem_molecule", json!({"mode": "polarity", "molecule": "O3"}));
    assert_eq!(d["dipole_from_lone_pair"], true);
    // the symmetric shapes with identical outer atoms cancel, the lopsided ones with a lone pair do not
    for (k, sym) in [("CO2", true), ("BF3", true), ("CH4", true), ("PCl5", true), ("SF6", true), ("XeF4", true), ("O3", false), ("H2O", false), ("NH3", false), ("SF4", false), ("ClF3", false)] {
        let m = mol(k);
        assert_eq!(mo::symmetric_shape(&m, m.center), sym, "{k}");
    }
    // a molecule whose dipole comes from the bonds keeps its electronegativity value (water)
    close(mo::len(mo::net_dipole(&mol("H2O"))), 2.0 * 1.24 * (109.4712f64 / 2.0).to_radians().cos(), 1e-6, "water net");
}

#[test]
fn default_views_show_the_shape() {
    // pyramids and bent molecules are seen from the side (small tilt), flat molecules from above
    for (k, lo, hi) in [("NH3", 8.0, 25.0), ("H3O+", 8.0, 25.0), ("H2O", 8.0, 25.0), ("H2S", 8.0, 25.0), ("O3", 8.0, 25.0), ("SF4", 15.0, 35.0), ("ClF3", 15.0, 35.0), ("BF3", 45.0, 70.0), ("CH4", 25.0, 40.0)] {
        let d = data("chem_molecule", json!({"mode": "vsepr", "molecule": k}));
        let p = d["pitch"].as_f64().unwrap();
        assert!(p >= lo && p <= hi, "{k}: pitch {p}");
    }
    // an explicit view is kept
    let d = data("chem_molecule", json!({"mode": "vsepr", "molecule": "NH3", "yaw": 70, "pitch": 35}));
    assert_eq!((d["yaw"].as_f64(), d["pitch"].as_f64()), (Some(70.0), Some(35.0)));
}

#[test]
fn spin_turns_once_per_period() {
    for (mode, mol_) in [("vsepr", "NH3"), ("hybrid", "C2H4")] {
        let mut s = session("2.5d");
        let o = run(&mut s, "chem_molecule", json!({"id": "sp", "mode": mode, "molecule": mol_, "spin": true, "period": 8, "style": "2.5d", "start": 0}));
        assert_eq!(o.data["spin_period"], 8.0);
        let cp = Compiled::new(s.typed().unwrap());
        let (f0, f1, f4, f8) = (frame_compiled(&cp, 0.0), frame_compiled(&cp, 2.0), frame_compiled(&cp, 4.0), frame_compiled(&cp, 8.0));
        assert!(f0 != f1, "{mode}: t = period/4 differs from t = 0");
        assert!(f0 != f4, "{mode}: t = period/2 differs from t = 0");
        assert!(f1 != f4, "{mode}: a quarter turn differs from a half turn");
        // a full turn gives the same picture (compared through the rendered paths after rounding)
        let round = |dl: &Vec<prayog_core::Item>| format!("{:?}", dl).split(|c: char| !c.is_ascii_digit() && c != '.' && c != '-').filter_map(|x| x.parse::<f64>().ok()).map(|v| (v * 100.0).round() as i64).collect::<Vec<i64>>();
        assert_eq!(round(&f0), round(&f8), "{mode}: t = period equals t = 0");
        assert_ne!(round(&f0), round(&f1));
        // the scene stays on screen for at least one period
        assert!(s.typed().unwrap().duration >= 8.0, "{mode}: holds one period");
    }
    // without spin nothing moves
    let mut s = session("2.5d");
    run(&mut s, "chem_molecule", json!({"id": "st", "mode": "vsepr", "molecule": "NH3", "start": 0}));
    let cp = Compiled::new(s.typed().unwrap());
    assert!(frame_compiled(&cp, 2.0) == frame_compiled(&cp, 4.0));
    let mut s = session("2.5d");
    assert!(fail(&mut s, "chem_molecule", json!({"mode": "lewis", "molecule": "H2O", "spin": true})).contains("vsepr"));
    assert!(fail(&mut s, "chem_molecule", json!({"mode": "vsepr", "molecule": "H2O", "period": 4})).contains("spin"));
    assert!(fail(&mut s, "chem_molecule", json!({"mode": "vsepr", "gallery": true, "spin": true})).contains("gallery"));
    assert!(fail(&mut s, "chem_molecule", json!({"mode": "vsepr", "molecule": "H2O", "spin": true, "period": 0})).contains("period"));
}

#[test]
fn titles_and_readouts_use_ce_formulas() {
    let mut s = session("2.5d");
    run(&mut s, "chem_molecule", json!({"id": "m", "mode": "lewis", "molecule": "NO3-"}));
    let tex: Vec<String> = s.scene()["objects"].as_array().unwrap().iter().filter(|o| o["type"] == "math").filter_map(|o| o["tex"].as_str().map(String::from)).collect();
    assert!(tex.iter().any(|t| t.contains("Lewis structure") && t.contains("\\ce{NO3-}")), "{tex:?}");
    assert!(tex.iter().any(|t| t == "\\ce{NO3-}"), "readout formula: {tex:?}");
    let mut s = session("2.5d");
    run(&mut s, "chem_molecule", json!({"id": "m", "mode": "vsepr", "molecule": "CO2"}));
    let tex: Vec<String> = s.scene()["objects"].as_array().unwrap().iter().filter(|o| o["type"] == "math").filter_map(|o| o["tex"].as_str().map(String::from)).collect();
    assert!(tex.iter().any(|t| t.contains("VSEPR") && t.contains("\\ce{CO2}")), "{tex:?}");
}

// ------------------------------------------------------------------ orbital maths

#[test]
fn the_1s_radial_peak_is_at_the_bohr_radius() {
    let pk = ob::peaks(1, 0);
    assert_eq!(pk.len(), 1);
    close(pk[0], 1.0, 1e-6, "1s peak at a0");
    close(ob::prob(1, 0, 1.0), 4.0 * (-2.0f64).exp(), 1e-12, "P(a0) = 4 e^-2 / a0");
    // the mean radius is 1.5 a0, not the peak
    close(ob::mean_r(1, 0), 1.5, 1e-12, "<r>");
    let d = data("chem_orbital", json!({"mode": "radial", "orbital": "1s"}));
    close(d["orbitals"][0]["most_probable_r"].as_f64().unwrap(), 1.0, 1e-6, "tool 1s peak");
}

#[test]
fn the_2s_orbital_has_one_radial_node_at_two_bohr_radii() {
    let nodes = ob::radial_nodes(2, 0);
    assert_eq!(nodes.len(), 1);
    close(nodes[0], 2.0, 1e-6, "2s node");
    // 3s: roots of 2 r^2 - 18 r + 27 = 0, (9 -+ 3 sqrt 3) / 2
    let n3 = ob::radial_nodes(3, 0);
    assert_eq!(n3.len(), 2);
    close(n3[0], (9.0 - 3.0 * 3f64.sqrt()) / 2.0, 1e-6, "3s node 1");
    close(n3[1], (9.0 + 3.0 * 3f64.sqrt()) / 2.0, 1e-6, "3s node 2");
    // 3p: one node at 6 a0
    let p3 = ob::radial_nodes(3, 1);
    assert_eq!(p3.len(), 1);
    close(p3[0], 6.0, 1e-6, "3p node");
    let d = data("chem_orbital", json!({"mode": "radial"}));
    let by = |lab: &str| d["orbitals"].as_array().unwrap().iter().find(|o| o["label"] == lab).unwrap().clone();
    close(by("2s")["radial_nodes"][0].as_f64().unwrap(), 2.0, 1e-6, "tool 2s node");
    assert_eq!(d["orbitals"].as_array().unwrap().len(), 6);
}

#[test]
fn node_counts_are_n_minus_l_minus_one_radially_and_l_angularly() {
    for n in 1..=3u32 {
        for l in 0..n {
            assert_eq!(ob::radial_nodes(n, l).len() as u32, n - l - 1, "{n}{}", ob::letter(l));
            assert_eq!(ob::radial_node_count(n, l), n - l - 1);
            // the total number of nodes of any orbital is n - 1
            assert_eq!(ob::radial_node_count(n, l) + l, n - 1);
        }
    }
    for n in 1..=5u32 {
        let d = data("chem_orbital", json!({"mode": "quantum", "n": n}));
        let subs = d["subshells"].as_array().unwrap();
        assert_eq!(subs.len() as u32, n);
        let mut orbitals = 0;
        for (l, sh) in subs.iter().enumerate() {
            let l = l as u32;
            assert_eq!(sh["l"], l);
            assert_eq!(sh["ml"], json!(ob::ml_values(l)));
            assert_eq!(sh["orbitals"], 2 * l + 1);
            assert_eq!(sh["radial_nodes"], n - l - 1);
            assert_eq!(sh["angular_nodes"], l);
            orbitals += 2 * l + 1;
        }
        assert_eq!(orbitals, n * n);
        assert_eq!(d["orbitals_in_shell"], n * n);
        assert_eq!(d["electrons_in_shell"], 2 * n * n);
        assert_eq!(d["allowed_l"], json!((0..n).collect::<Vec<_>>()));
    }
    // m_l runs from -l to l
    assert_eq!(ob::ml_values(2), vec![-2, -1, 0, 1, 2]);
}

#[test]
fn radial_functions_are_normalised_and_have_the_known_mean_radius() {
    for (n, l) in [(1, 0), (2, 0), (2, 1), (3, 0), (3, 1), (3, 2)] {
        close(ob::integral(n, l, 120.0, 60000), 1.0, 1e-6, &format!("{n}{} normalisation", ob::letter(l)));
        // <r> = (3 n^2 - l (l + 1)) / 2 by numerical integration of r P(r)
        let h = 0.002;
        let mean: f64 = (0..60000).map(|i| (i as f64 + 0.5) * h * ob::prob(n, l, (i as f64 + 0.5) * h) * h).sum();
        close(mean, ob::mean_r(n, l), 1e-4, &format!("{n}{} <r>", ob::letter(l)));
    }
    // 2p peaks at 4 a0, 3d at 9 a0 (the maximum of r^(2n) e^(-2r/n) is at n^2 for l = n - 1)
    close(ob::peaks(2, 1)[0], 4.0, 1e-4, "2p peak");
    close(ob::peaks(3, 2)[0], 9.0, 1e-4, "3d peak");
    // 2s has two maxima, the outer one higher
    let p2 = ob::peaks(2, 0);
    assert_eq!(p2.len(), 2);
    assert!(ob::prob(2, 0, p2[1]) > ob::prob(2, 0, p2[0]));
}

#[test]
fn d_has_five_orbitals_p_three_s_one_and_the_angular_parts_are_normalised() {
    assert_eq!(ob::real_orbitals(0).len(), 1);
    assert_eq!(ob::real_orbitals(1).len(), 3);
    assert_eq!(ob::real_orbitals(2).len(), 5);
    for l in 0..3 {
        for nm in ob::real_orbitals(l) {
            close(ob::angular_norm(nm), 1.0, 2e-3, &format!("{nm} normalisation"));
        }
    }
    // orthogonal: px and py, dxy and dx2-y2
    let dot = |a: &str, b: &str| {
        let n = 20000;
        let ga = std::f64::consts::PI * (3.0 - 5f64.sqrt());
        (0..n)
            .map(|i| {
                let z = 1.0 - 2.0 * (i as f64 + 0.5) / n as f64;
                let r = (1.0 - z * z).sqrt();
                let (x, y) = (r * (ga * i as f64).cos(), r * (ga * i as f64).sin());
                ob::angular(a, x, y, z) * ob::angular(b, x, y, z)
            })
            .sum::<f64>()
            * 4.0
            * std::f64::consts::PI
            / n as f64
    };
    close(dot("px", "py"), 0.0, 2e-3, "px.py");
    close(dot("dxy", "dx2-y2"), 0.0, 2e-3, "dxy.dx2-y2");
    close(dot("dz2", "dxz"), 0.0, 2e-3, "dz2.dxz");
    // p orbitals change sign across their nodal plane
    assert!(ob::angular("pz", 0.0, 0.0, 1.0) > 0.0 && ob::angular("pz", 0.0, 0.0, -1.0) < 0.0);
    close(ob::angular("pz", 1.0, 0.0, 0.0), 0.0, 1e-12, "pz node");
    // the tool
    let d = data("chem_orbital", json!({"mode": "shapes", "orbital": "d"}));
    assert_eq!(d["count"], 5);
    assert_eq!(d["orbitals"], json!(["dz2", "dxz", "dyz", "dxy", "dx2-y2"]));
    assert_eq!((d["angular_nodes"].as_u64(), d["radial_nodes"].as_u64()), (Some(2), Some(0)));
    assert_eq!(data("chem_orbital", json!({"mode": "shapes", "orbital": "p"}))["count"], 3);
    let d = data("chem_orbital", json!({"mode": "shapes", "orbital": "s"}));
    assert_eq!((d["count"].as_u64(), d["angular_nodes"].as_u64()), (Some(1), Some(0)));
    // a bare p orbital with n = 3 has one radial node
    let d = data("chem_orbital", json!({"mode": "shapes", "orbital": "3pz"}));
    assert_eq!((d["radial_nodes"].as_u64(), d["angular_nodes"].as_u64(), d["count"].as_u64()), (Some(1), Some(1), Some(1)));
}

#[test]
fn density_slice_dots_follow_the_orbital() {
    // pz: dots above and below the nodal plane in about equal number, with opposite signs
    let d = data("chem_orbital", json!({"mode": "density", "orbital": "2pz", "dots": 1000}));
    assert_eq!(d["plane"], "xz");
    let (p, n) = (d["dots_positive"].as_u64().unwrap() as f64, d["dots_negative"].as_u64().unwrap() as f64);
    assert_eq!((p + n) as u64, 1000);
    assert!((p - n).abs() / 1000.0 < 0.12, "{p} against {n}");
    // an s orbital has a single sign
    let d = data("chem_orbital", json!({"mode": "density", "orbital": "1s", "dots": 500}));
    assert_eq!(d["dots_negative"], 0);
    // dxy has no density in the xz plane: the default plane is the first one that has some
    let d = data("chem_orbital", json!({"mode": "density", "orbital": "3dxy"}));
    assert_eq!(d["plane"], "xy");
    // the scene has one point object per dot, and none lies where psi is zero
    let mut s = session("2.5d");
    run(&mut s, "chem_orbital", json!({"id": "dn", "mode": "density", "orbital": "2pz", "dots": 400, "start": 0}));
    let pts = s.scene()["objects"].as_array().unwrap().iter().filter(|o| o["type"] == "point" && o["id"].as_str().is_some_and(|i| i.starts_with("dn_d"))).count();
    assert!(pts >= 400, "{pts}");
    // wave function zero on the nodes
    close(ob::psi(2, 0, "s", 2.0, 0.0, 0.0), 0.0, 1e-12, "2s node");
    close(ob::psi(2, 1, "pz", 1.0, 0.0, 0.0), 0.0, 1e-12, "pz plane");
}

// ------------------------------------------------------------------ lattices

#[test]
fn atoms_per_cell_are_1_2_4_from_the_shares() {
    for (k, z) in [(lt::Kind::Sc, 1.0), (lt::Kind::Bcc, 2.0), (lt::Kind::Fcc, 4.0), (lt::Kind::Hcp, 6.0)] {
        close(k.atoms_per_cell(), z, 1e-12, k.key());
    }
    // from the explicit corner, face and body counts
    let count = |k: lt::Kind, s: lt::Site| k.atoms().iter().filter(|a| a.1 == s).count();
    assert_eq!((count(lt::Kind::Fcc, lt::Site::Corner), count(lt::Kind::Fcc, lt::Site::Face)), (8, 6));
    assert_eq!((count(lt::Kind::Bcc, lt::Site::Corner), count(lt::Kind::Bcc, lt::Site::Body)), (8, 1));
    assert_eq!(count(lt::Kind::Sc, lt::Site::Corner), 8);
    let d = data("chem_lattice", json!({"mode": "unit_cell", "structure": "fcc"}));
    assert_eq!(d["atoms_per_cell"], 4);
    assert_eq!(data("chem_lattice", json!({"mode": "unit_cell", "structure": "bcc"}))["atoms_per_cell"], 2);
    assert_eq!(data("chem_lattice", json!({"mode": "unit_cell", "structure": "sc"}))["atoms_per_cell"], 1);
    assert_eq!(data("chem_lattice", json!({"mode": "unit_cell", "structure": "hcp"}))["atoms_per_cell"], 6);
}

#[test]
fn packing_efficiencies_and_coordination_numbers() {
    let pi = std::f64::consts::PI;
    close(lt::Kind::Sc.packing(), pi / 6.0, 1e-12, "sc");
    close(lt::Kind::Bcc.packing(), pi * 3f64.sqrt() / 8.0, 1e-12, "bcc");
    close(lt::Kind::Fcc.packing(), pi / (3.0 * 2f64.sqrt()), 1e-12, "fcc");
    close(lt::Kind::Hcp.packing(), lt::Kind::Fcc.packing(), 1e-12, "hcp = fcc");
    close(lt::Kind::Sc.packing() * 100.0, 52.4, 0.05, "52.4 %");
    close(lt::Kind::Bcc.packing() * 100.0, 68.0, 0.05, "68.0 %");
    close(lt::Kind::Fcc.packing() * 100.0, 74.0, 0.05, "74.0 %");
    // derived independently: atoms x sphere volume / cell volume with the touching radius
    for k in [lt::Kind::Sc, lt::Kind::Bcc, lt::Kind::Fcc] {
        let r = k.radius_over_a();
        close(k.atoms_per_cell() * 4.0 / 3.0 * pi * r.powi(3), k.packing(), 1e-12, &format!("{} from the touching radius", k.key()));
    }
    assert_eq!(lt::KINDS.map(|k| k.coordination()), [6, 8, 12, 12]);
    let d = data("chem_lattice", json!({"mode": "unit_cell", "structure": "all"}));
    let cells = d["cells"].as_array().unwrap();
    assert_eq!(cells.len(), 4);
    assert_eq!(cells.iter().map(|c| c["coordination"].as_u64().unwrap()).collect::<Vec<_>>(), vec![6, 8, 12, 12]);
    assert_eq!(cells.iter().map(|c| c["packing_percent"].as_f64().unwrap()).collect::<Vec<_>>(), vec![52.4, 68.0, 74.0, 74.0]);
    // coordination number by counting nearest neighbours in the lattice (cubic cells)
    let nn = |k: lt::Kind| -> usize {
        let mut pts: Vec<[f64; 3]> = vec![];
        for i in -1..=1 {
            for j in -1..=1 {
                for l in -1..=1 {
                    for (p, s) in k.atoms() {
                        if s == lt::Site::Corner || s == lt::Site::Face || s == lt::Site::Body || s == lt::Site::Edge {
                            let q = [p[0] + i as f64, p[1] + j as f64, p[2] + l as f64];
                            if !pts.iter().any(|x| (0..3).all(|a| (x[a] - q[a]).abs() < 1e-9)) {
                                pts.push(q);
                            }
                        }
                    }
                }
            }
        }
        let c = [0.0, 0.0, 0.0];
        let ds: Vec<f64> = pts.iter().map(|q| ((q[0] - c[0]).powi(2) + (q[1] - c[1]).powi(2) + (q[2] - c[2]).powi(2)).sqrt()).filter(|d| *d > 1e-9).collect();
        let m = ds.iter().cloned().fold(f64::MAX, f64::min);
        ds.iter().filter(|d| (**d - m).abs() < 1e-9).count()
    };
    assert_eq!((nn(lt::Kind::Sc), nn(lt::Kind::Bcc), nn(lt::Kind::Fcc)), (6, 8, 12));
}

#[test]
fn nacl_has_four_formula_units_and_the_density_is_2_16() {
    let (cat, an) = lt::Ionic::NaCl.ions();
    let share = |v: &Vec<([f64; 3], lt::Site)>| v.iter().map(|x| x.1.share()).sum::<f64>();
    close(share(&cat), 4.0, 1e-12, "Na+ per cell");
    close(share(&an), 4.0, 1e-12, "Cl- per cell");
    assert_eq!(lt::Ionic::NaCl.z(), 4);
    assert_eq!(lt::Ionic::CsCl.z(), 1);
    let (cs, cl) = lt::Ionic::CsCl.ions();
    close(share(&cs), 1.0, 1e-12, "Cs+");
    close(share(&cl), 1.0, 1e-12, "Cl- in CsCl");
    // rho = Z M / (N_A a^3) with a = 564 pm
    let rho = lt::density(4.0, 58.44, 564.0);
    close(rho, 2.164, 0.01, "NaCl density");
    assert!((rho - 2.16).abs() < 0.01);
    // inverse
    close(lt::edge_from_density(4.0, 58.44, rho), 564.0, 1e-6, "edge from density");
    let d = data("chem_lattice", json!({"mode": "density", "structure": "NaCl", "m": 58.44, "a": 564}));
    close(d["density_g_cm3"].as_f64().unwrap(), 2.16, 0.01, "tool density");
    assert_eq!(d["z"], 4.0);
    // the edge in cm (1 pm = 1e-10 cm) and the cell volume
    close(d["a_cm"].as_f64().unwrap() / 5.64e-8, 1.0, 1e-12, "a in cm");
    close(d["cell_volume_cm3"].as_f64().unwrap() / 1.794e-22, 1.0, 1e-3, "cell volume");
    // the worked example is the same
    let d = data("chem_lattice", json!({"mode": "density"}));
    close(d["density_g_cm3"].as_f64().unwrap(), 2.16, 0.01, "worked example");
    assert_eq!(d["worked_example"], true);
    // copper fcc 361 pm: 8.96 g/cm3
    close(data("chem_lattice", json!({"mode": "density", "structure": "fcc"}))["density_g_cm3"].as_f64().unwrap(), 8.97, 0.05, "Cu");
    // CsCl 412 pm: 3.99
    close(data("chem_lattice", json!({"mode": "density", "structure": "CsCl"}))["density_g_cm3"].as_f64().unwrap(), 3.99, 0.05, "CsCl");
}

#[test]
fn ionic_coordination_numbers_come_from_the_geometry() {
    let d = data("chem_lattice", json!({"mode": "ionic", "structure": "NaCl"}));
    assert_eq!((d["coordination_number"].as_u64(), d["formula_units"].as_u64()), (Some(6), Some(4)));
    close(d["nearest_distance_over_a"].as_f64().unwrap(), 0.5, 1e-12, "Na-Cl is a/2");
    assert_eq!((d["cations_per_cell"].as_u64(), d["anions_per_cell"].as_u64()), (Some(4), Some(4)));
    let d = data("chem_lattice", json!({"mode": "ionic", "structure": "CsCl"}));
    assert_eq!((d["coordination_number"].as_u64(), d["formula_units"].as_u64()), (Some(8), Some(1)));
    close(d["nearest_distance_over_a"].as_f64().unwrap(), 3f64.sqrt() / 2.0, 1e-12, "Cs-Cl is a sqrt(3)/2");
    // the radius-ratio rule agrees with the structures
    assert_eq!(data("chem_lattice", json!({"mode": "ionic", "structure": "NaCl"}))["coordination_from_radius_ratio"], 6);
    assert_eq!(d["coordination_from_radius_ratio"], 8);
    // the stacking
    assert_eq!(lt::stacking(false, 6), "ABABAB");
    assert_eq!(lt::stacking(true, 7), "ABCABCA");
    let d = data("chem_lattice", json!({"mode": "packing", "layers": 6}));
    assert_eq!((d["hcp_sequence"].as_str(), d["ccp_sequence"].as_str()), (Some("ABABAB"), Some("ABCABC")));
    assert_eq!(d["coordination"], 12);
}

#[test]
fn errors_are_clear() {
    let mut s = session("2.5d");
    assert!(fail(&mut s, "chem_orbital", json!({"mode": "bogus"})).contains("unknown mode"));
    assert!(fail(&mut s, "chem_orbital", json!({"mode": "shapes", "orbital": "f9"})).contains("unknown orbital"));
    assert!(fail(&mut s, "chem_orbital", json!({"mode": "shapes", "orbital": "1p"})).contains("not allowed"));
    assert!(fail(&mut s, "chem_orbital", json!({"mode": "radial", "orbital": "4s"})).contains("n up to 3"));
    assert!(fail(&mut s, "chem_orbital", json!({"mode": "radial", "orbital": "2d"})).contains("unknown subshell"));
    assert!(fail(&mut s, "chem_orbital", json!({"mode": "quantum", "n": 9})).contains("1 to 5"));
    assert!(fail(&mut s, "chem_orbital", json!({"mode": "shapes", "n": 3})).contains("quantum"));
    assert!(fail(&mut s, "chem_orbital", json!({"mode": "density", "orbital": "2pz", "plane": "ab"})).contains("plane"));
    assert!(fail(&mut s, "chem_orbital", json!({"mode": "density", "orbital": "2pz", "dots": 5})).contains("dots"));
    assert!(fail(&mut s, "chem_orbital", json!({"mode": "radial", "orbital": "1s", "yaw": 3})).contains("shapes"));
    assert!(fail(&mut s, "chem_lattice", json!({"mode": "bogus"})).contains("unknown mode"));
    assert!(fail(&mut s, "chem_lattice", json!({"mode": "unit_cell", "structure": "zz"})).contains("unknown structure"));
    assert!(fail(&mut s, "chem_lattice", json!({"mode": "ionic", "structure": "fcc"})).contains("NaCl or CsCl"));
    assert!(fail(&mut s, "chem_lattice", json!({"mode": "density", "structure": "hcp"})).contains("unknown structure"));
    assert!(fail(&mut s, "chem_lattice", json!({"mode": "density", "a": -3})).contains("positive"));
    assert!(fail(&mut s, "chem_lattice", json!({"mode": "packing", "layers": 2})).contains("layers"));
    assert!(fail(&mut s, "chem_lattice", json!({"mode": "unit_cell", "a": 300})).contains("density"));
}

// ------------------------------------------------------------------ scenes

fn all_cases() -> Vec<(&'static str, Value)> {
    let mut v: Vec<(&'static str, Value)> = vec![];
    for o in ["s", "p", "d", "pz", "dz2", "dx2-y2", "3dxy", "2px"] {
        v.push(("chem_orbital", json!({"mode": "shapes", "orbital": o})));
    }
    v.push(("chem_orbital", json!({"mode": "radial"})));
    v.push(("chem_orbital", json!({"mode": "radial", "orbital": "3s"})));
    v.push(("chem_orbital", json!({"mode": "radial", "orbitals": ["1s", "2p"]})));
    for o in ["1s", "2s", "2pz", "3dz2", "3dxy"] {
        v.push(("chem_orbital", json!({"mode": "density", "orbital": o})));
    }
    v.push(("chem_orbital", json!({"mode": "density", "orbital": "3pz", "plot": "heat"})));
    for n in [1, 3, 4, 5] {
        v.push(("chem_orbital", json!({"mode": "quantum", "n": n})));
    }
    for st in ["sc", "bcc", "fcc", "hcp", "all"] {
        v.push(("chem_lattice", json!({"mode": "unit_cell", "structure": st})));
    }
    for st in ["NaCl", "CsCl"] {
        v.push(("chem_lattice", json!({"mode": "ionic", "structure": st})));
    }
    for st in ["NaCl", "fcc", "bcc", "CsCl", "sc"] {
        v.push(("chem_lattice", json!({"mode": "density", "structure": st})));
    }
    v.push(("chem_lattice", json!({"mode": "packing"})));
    v.push(("chem_lattice", json!({"mode": "packing", "layers": 8})));
    v.push(("chem_molecule", json!({"mode": "vsepr", "molecule": "NH3", "spin": true})));
    v.push(("chem_molecule", json!({"mode": "hybrid", "molecule": "CH4", "spin": true, "period": 5})));
    v.push(("chem_molecule", json!({"mode": "vsepr", "molecule": "O3"})));
    v.push(("chem_molecule", json!({"mode": "polarity", "molecule": "O3"})));
    v.push(("chem_molecule", json!({"mode": "lewis", "molecule": "SO4^2-"})));
    v.push(("chem_molecule", json!({"mode": "skeletal", "molecule": "CH3COOH", "condensed": true})));
    v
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
fn cards_flat_style_and_text_size() {
    for (tool, args) in [("chem_orbital", json!({"mode": "shapes", "orbital": "p"})), ("chem_orbital", json!({"mode": "radial"})), ("chem_orbital", json!({"mode": "quantum"})), ("chem_lattice", json!({"mode": "unit_cell", "structure": "all"})), ("chem_lattice", json!({"mode": "density"})), ("chem_lattice", json!({"mode": "packing"}))] {
        let objs = |s: &Session| -> Vec<Value> { s.scene()["objects"].as_array().unwrap().clone() };
        let mut s = session("2.5d");
        let mut a = args.clone();
        a["id"] = json!("x");
        run(&mut s, tool, a.clone());
        assert!(objs(&s).iter().any(|o| o["id"].as_str().is_some_and(|i| i.starts_with("plate_x_main"))), "{tool} {args}: raised plate");
        let mut f = session("flat");
        a["style"] = json!("flat");
        run(&mut f, tool, a);
        assert!(!objs(&f).iter().any(|o| o["id"].as_str().is_some_and(|i| i.contains("plate_x_main_"))), "{tool} {args}: flat has no 2.5D plate parts");
        for sc in [&s, &f] {
            for o in objs(sc) {
                if let Some(size) = o["size"].as_f64() {
                    if o["type"] == "text" || o["type"] == "math" {
                        assert!(size >= 20.0, "{tool} {args}: {}: size {size}", o["id"]);
                    }
                }
            }
        }
    }
    // shaded balls in the 2.5D look: the FCC cell has 14 atoms drawn (8 corners, 6 faces)
    let mut s = session("2.5d");
    run(&mut s, "chem_lattice", json!({"id": "f", "mode": "unit_cell", "structure": "fcc"}));
    let balls = s.scene()["objects"].as_array().unwrap().iter().filter(|o| o["id"].as_str().is_some_and(|i| i.ends_with("_ball") && i.starts_with("f_"))).count();
    assert_eq!(balls, 14);
}

#[test]
fn chem_count() {
    let names: Vec<&str> = prayog_tools::registry().iter().filter(|t| t.toolset == "chemistry").map(|t| t.name).collect();
    assert_eq!(&names[9..], ["chem_molecule", "chem_orbital", "chem_lattice", "chem_isomer", "chem_functional", "chem_mechanism", "chem_bonding", "chem_imf", "chem_phase", "chem_spectra"]);
    assert_eq!(prayog_tools::toolsets().iter().find(|t| t.0 == "chemistry").map(|t| t.1), Some(19));
    assert_eq!(prayog_tools::registry().len(), 300);
}

#[test]
fn showcase_images() {
    if std::env::var("SHOWCASE").is_err() {
        return;
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../projects/chemistry/showcase");
    std::fs::create_dir_all(&dir).unwrap();
    let only = std::env::var("SHOWCASE_ONLY").ok();
    let shots: Vec<(String, &str, Value)> = vec![
        ("orb-shapes-s", "chem_orbital", json!({"mode": "shapes", "orbital": "s"})),
        ("orb-shapes-p", "chem_orbital", json!({"mode": "shapes", "orbital": "p"})),
        ("orb-shapes-d", "chem_orbital", json!({"mode": "shapes", "orbital": "d"})),
        ("orb-shapes-pz", "chem_orbital", json!({"mode": "shapes", "orbital": "pz"})),
        ("orb-shapes-dx2y2", "chem_orbital", json!({"mode": "shapes", "orbital": "dx2-y2"})),
        ("orb-radial-all", "chem_orbital", json!({"mode": "radial"})),
        ("orb-radial-1s", "chem_orbital", json!({"mode": "radial", "orbital": "1s"})),
        ("orb-radial-3s", "chem_orbital", json!({"mode": "radial", "orbital": "3s"})),
        ("orb-density-2pz", "chem_orbital", json!({"mode": "density", "orbital": "2pz"})),
        ("orb-density-3dz2", "chem_orbital", json!({"mode": "density", "orbital": "3dz2"})),
        ("orb-density-2s", "chem_orbital", json!({"mode": "density", "orbital": "2s"})),
        ("orb-density-heat", "chem_orbital", json!({"mode": "density", "orbital": "3pz", "plot": "heat"})),
        ("orb-quantum-3", "chem_orbital", json!({"mode": "quantum", "n": 3})),
        ("orb-quantum-4", "chem_orbital", json!({"mode": "quantum", "n": 4})),
        ("lat-cell-all", "chem_lattice", json!({"mode": "unit_cell", "structure": "all"})),
        ("lat-cell-fcc", "chem_lattice", json!({"mode": "unit_cell", "structure": "fcc"})),
        ("lat-cell-bcc", "chem_lattice", json!({"mode": "unit_cell", "structure": "bcc"})),
        ("lat-cell-hcp", "chem_lattice", json!({"mode": "unit_cell", "structure": "hcp"})),
        ("lat-ionic-nacl", "chem_lattice", json!({"mode": "ionic", "structure": "NaCl"})),
        ("lat-ionic-cscl", "chem_lattice", json!({"mode": "ionic", "structure": "CsCl"})),
        ("lat-density-nacl", "chem_lattice", json!({"mode": "density"})),
        ("lat-density-cu", "chem_lattice", json!({"mode": "density", "structure": "fcc"})),
        ("lat-packing", "chem_lattice", json!({"mode": "packing"})),
        ("mol-vsepr-nh3", "chem_molecule", json!({"mode": "vsepr", "molecule": "NH3"})),
        ("mol-vsepr-h2o", "chem_molecule", json!({"mode": "vsepr", "molecule": "H2O"})),
        ("mol-vsepr-ch4", "chem_molecule", json!({"mode": "vsepr", "molecule": "CH4"})),
        ("mol-vsepr-pcl5", "chem_molecule", json!({"mode": "vsepr", "molecule": "PCl5"})),
        ("mol-vsepr-sf6", "chem_molecule", json!({"mode": "vsepr", "molecule": "SF6"})),
        ("mol-vsepr-xef4", "chem_molecule", json!({"mode": "vsepr", "molecule": "XeF4"})),
        ("mol-vsepr-clf3", "chem_molecule", json!({"mode": "vsepr", "molecule": "ClF3"})),
        ("mol-vsepr-sf4", "chem_molecule", json!({"mode": "vsepr", "molecule": "SF4"})),
        ("mol-vsepr-bf3", "chem_molecule", json!({"mode": "vsepr", "molecule": "BF3"})),
        ("mol-vsepr-co2", "chem_molecule", json!({"mode": "vsepr", "molecule": "CO2"})),
        ("mol-vsepr-o3", "chem_molecule", json!({"mode": "vsepr", "molecule": "O3"})),
        ("mol-vsepr-gallery", "chem_molecule", json!({"mode": "vsepr", "gallery": true})),
        ("mol-hyb-nh3", "chem_molecule", json!({"mode": "hybrid", "molecule": "NH3"})),
        ("mol-hyb-c2h4", "chem_molecule", json!({"mode": "hybrid", "molecule": "C2H4"})),
        ("mol-pol-o3", "chem_molecule", json!({"mode": "polarity", "molecule": "O3"})),
        ("mol-lewis-no3", "chem_molecule", json!({"mode": "lewis", "molecule": "NO3-"})),
    ]
    .into_iter()
    .map(|(a, t, b)| (a.to_string(), t, b))
    .collect();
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
