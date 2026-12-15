//! Chemistry P6c (part): spin depth order, d-orbital orientation, and the organic maths (isomer counts, IUPAC names, chirality, R/S,
//! cis/trans, Markovnikov, conformer energies, functional groups, series).
use prayog_tools::chemistry::orbital as ob;
use prayog_tools::chemistry::organic as og;
use prayog_tools::{call, Session};
use serde_json::{json, Value};

fn nm(s: &str) -> String {
    og::iupac(&og::parse(s).unwrap()).unwrap().name
}

#[test]
fn d_orbitals_point_the_right_way() {
    let s2 = 0.5f64.sqrt();
    let a = |n: &str, x: f64, y: f64, z: f64| ob::angular(n, x, y, z).abs();
    let top = |n: &str| (0..720).map(|i| { let t = (i as f64 * 0.5).to_radians(); a(n, t.cos(), t.sin(), 0.0).max(a(n, t.cos(), 0.0, t.sin())) }).fold(0.0, f64::max);
    assert!((a("dxy", s2, s2, 0.0) - top("dxy")).abs() < 1e-6 && a("dxy", 1.0, 0.0, 0.0) < 1e-12);
    assert!((a("dx2-y2", 1.0, 0.0, 0.0) - top("dx2-y2")).abs() < 1e-6 && a("dx2-y2", s2, s2, 0.0) < 1e-12);
    assert!((a("dz2", 0.0, 0.0, 1.0) - top("dz2")).abs() < 1e-6);
    assert!(a("dz2", 0.0, 0.0, 1.0) > a("dz2", 1.0, 0.0, 0.0));
    assert!((a("px", 1.0, 0.0, 0.0) - top("px")).abs() < 1e-6 && a("px", 0.0, 1.0, 0.0) < 1e-12);
}

#[test]
fn isomer_counts() {
    for (f, n) in [("C4H10", 2), ("C5H12", 3), ("C6H14", 5), ("C3H8O", 3), ("C2H6O", 2)] {
        assert_eq!(og::isomers(f).unwrap().len(), n, "{f}");
    }
    let c3: Vec<String> = og::isomers("C3H8O").unwrap().iter().map(|i| format!("{}:{}", i.class, i.name)).collect();
    assert_eq!(c3, ["alcohol:propan-1-ol", "alcohol:propan-2-ol", "ether:methoxyethane"]);
}

#[test]
fn iupac_names() {
    for (s, n) in [("CC(C)CC", "2-methylbutane"), ("CC(C)(C)C", "2,2-dimethylpropane"), ("CCC(C)CCC", "3-methylhexane"), ("C=CCC", "but-1-ene"), ("CC(O)C", "propan-2-ol"), ("CC(Cl)C(C)CC", "2-chloro-3-methylpentane"), ("CCO", "ethanol"), ("CCCl", "chloroethane")] {
        assert_eq!(nm(s), n);
    }
}

#[test]
fn stereo() {
    let bu = og::parse("CC(O)CC").unwrap();
    assert_eq!(og::chiral_centres(&bu), vec![1]);
    assert!(og::chiral_centres(&og::parse("CC(O)C").unwrap()).is_empty());
    let ord = og::cip_order(&bu, 1);
    assert_eq!(ord.iter().map(|x| x.map(|i| bu.el[i].clone()).unwrap_or("H".into())).collect::<Vec<_>>(), ["O", "C", "C", "H"]);
    assert_eq!(ord[1], Some(3), "ethyl outranks methyl");
    let p = [[0.0, 1.0, 0.33], [0.87, -0.5, 0.33], [-0.87, -0.5, 0.33], [0.0, 0.0, -1.0]];
    assert_eq!(og::rs_from_positions(p), 'R');
    assert_eq!(og::rs_from_positions([p[0], p[2], p[1], p[3]]), 'S');
    let z = og::double_bonds(&og::parse("C/C=C\\C").unwrap());
    assert_eq!((z[0].cis_trans(), z[0].ez()), ("cis", 'Z'));
    let e = og::double_bonds(&og::parse("C/C=C/C").unwrap());
    assert_eq!((e[0].cis_trans(), e[0].ez()), ("trans", 'E'));
    assert_eq!(og::double_bonds(&og::parse("Cl/C=C\\Cl").unwrap())[0].ez(), 'Z');
    assert!(og::double_bonds(&og::parse("C=CC").unwrap()).is_empty());
}

#[test]
fn markovnikov_and_energies() {
    let g = og::markovnikov(&og::parse("C=CC").unwrap(), "Br").unwrap();
    assert_eq!(og::iupac(&g).unwrap().name, "2-bromopropane");
    let min = (0..=120).map(|d| d as f64).min_by(|a, b| og::ethane_energy(*a).partial_cmp(&og::ethane_energy(*b)).unwrap()).unwrap();
    assert_eq!(min, 60.0);
    assert!((og::ethane_energy(0.0) - 12.1).abs() < 1e-9);
    assert!(og::butane_energy(180.0).abs() < 1e-3 && (og::butane_energy(0.0) - 19.0).abs() < 1e-3);
    assert!(og::butane_energy(60.0) < og::butane_energy(120.0));
    assert_eq!(og::GROUPS.len(), 14);
    assert_eq!(og::series_formula("alkane", 4), Some((4, 10, 0)));
}

#[test]
fn spin_depth_order_changes_over_the_turn() {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    call(&mut s, "phys_world", json!({"x_max": 16, "y_max": 9, "rect": [0, 0, 1280, 720], "ground": false, "axes": false, "scale_bar": false, "axis_labels": false, "start": 0})).unwrap();
    call(&mut s, "chem_molecule", json!({"id": "sp", "mode": "vsepr", "molecule": "CH4", "spin": true, "period": 8, "start": 0})).unwrap();
    let objs = s.scene()["objects"].as_array().unwrap().clone();
    let balls: Vec<&Value> = objs.iter().filter(|o| o["id"].as_str().is_some_and(|i| i.ends_with("_ball"))).collect();
    let tau = std::f64::consts::TAU;
    let slice = |lo: f64| -> Vec<String> {
        let key = format!("-{lo:.7})");
        balls.iter().filter(|o| o["opacity"].as_str().is_some_and(|e| e.contains(&key))).map(|o| o["points"][0].to_string()).fold(vec![], |mut v: Vec<String>, x| { if !v.contains(&x) { v.push(x); } v })
    };
    let (s0, s6) = (slice(0.0), slice(tau * 6.0 / 12.0));
    assert_eq!(s0.len(), 5);
    assert_eq!(s6.len(), 5);
    assert_ne!(s0, s6, "the order drawn at half a turn differs from the order at the start");
}
