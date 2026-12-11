//! Molecules for `chem_molecule`: a built-in library of 31 molecules and ions with atoms, bonds (order), lone pairs,
//! formal charges, an ideal-VSEPR 3D geometry and a 2D drawing layout, plus the maths on them: valence electrons,
//! formal charge, octets, VSEPR class and geometry names, bond angles, hybridisation, sigma and pi bonds, bond dipoles
//! and the net dipole, and resonance forms. Pure functions, no scene access.
//! 3D coordinates are in angstrom with chemistry axes: the unique axis of a geometry is `z` (axial atoms of a trigonal
//! bipyramid, the first vertex of a tetrahedron), planar molecules lie in the `xy` plane.
use super::find as find_element;

pub type V3 = [f64; 3];

#[derive(Debug, Clone)]
pub struct Atom {
    pub el: String,
    pub pos: V3,
    /// 2D layout for Lewis and displayed formulas (bond lengths about 1).
    pub xy: [f64; 2],
    pub lp: u8,
    pub fc: i8,
}

#[derive(Debug, Clone)]
pub struct Mol {
    pub key: String,
    pub name: String,
    /// `\ce` formula of the species.
    pub tex: String,
    pub charge: i8,
    pub atoms: Vec<Atom>,
    /// `(i, j, order)`.
    pub bonds: Vec<(usize, usize, u8)>,
    /// The atom whose VSEPR class and hybridisation are shown.
    pub center: usize,
    /// Measured bond angle where it differs from the ideal one (NH3 107, H2O 104.5).
    pub real_angle: Option<f64>,
    /// The central atom does not follow the octet rule on purpose (BF3, PCl5, SF6, XeF4, ClF3, SF4, BeCl2).
    pub exception: bool,
    /// Skeletal layout of the heavy atoms (organic molecules); zero for hydrogens.
    pub skel: Vec<[f64; 2]>,
    /// Condensed formula in TeX.
    pub condensed: String,
}

/// One resonance form: bond orders, lone pairs and formal charges (same atoms and geometry).
#[derive(Debug, Clone)]
pub struct Form {
    pub orders: Vec<u8>,
    pub lp: Vec<u8>,
    pub fc: Vec<i8>,
}

pub fn valence(sym: &str) -> Option<i32> {
    let g = find_element(sym)?.group? as i32;
    Some(if g <= 2 { g } else { g - 10 })
}

pub fn en(sym: &str) -> f64 {
    find_element(sym).and_then(|e| e.en).unwrap_or(0.0)
}

fn norm(v: V3) -> V3 {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-12);
    [v[0] / l, v[1] / l, v[2] / l]
}
pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn len(a: V3) -> f64 {
    dot(a, a).sqrt()
}
pub fn unit(a: V3) -> V3 {
    norm(a)
}
fn scale(a: V3, s: f64) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// Covalent bond length in angstrom from the two covalent radii (pm) and the bond order.
fn bond_len(a: &str, b: &str, order: u8) -> f64 {
    let r = |s: &str| match s {
        "H" => 31.0,
        "Be" => 96.0,
        "B" => 84.0,
        "C" => 76.0,
        "N" => 71.0,
        "O" => 66.0,
        "F" => 57.0,
        "P" => 107.0,
        "S" => 105.0,
        "Cl" => 102.0,
        "Xe" => 140.0,
        _ => 100.0,
    };
    let f = match order {
        1 => 1.0,
        2 => 0.9,
        _ => 0.85,
    };
    (r(a) + r(b)) * f / 100.0
}

/// Ideal directions of `n` electron domains.
pub fn domain_dirs(n: usize) -> Vec<V3> {
    let s3 = 3f64.sqrt() / 2.0;
    match n {
        2 => vec![[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0]],
        3 => vec![[1.0, 0.0, 0.0], [-0.5, s3, 0.0], [-0.5, -s3, 0.0]],
        4 => {
            vec![[0.0, 0.0, 1.0], norm([2.0 * 2f64.sqrt() / 3.0, 0.0, -1.0 / 3.0]), norm([-(2f64.sqrt()) / 3.0, 6f64.sqrt() / 3.0, -1.0 / 3.0]), norm([-(2f64.sqrt()) / 3.0, -(6f64.sqrt()) / 3.0, -1.0 / 3.0])]
        }
        5 => vec![[0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], [-0.5, s3, 0.0], [-0.5, -s3, 0.0]],
        6 => vec![[0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0]],
        _ => vec![[1.0, 0.0, 0.0]],
    }
}

/// Layout angles (degrees) of the ligands in the 2D drawing by ligand count and lone pairs on the centre.
fn layout_angles(n: usize, lp: u8) -> Vec<f64> {
    match (n, lp) {
        (1, _) => vec![0.0],
        (2, 0) => vec![180.0, 0.0],
        (2, _) => vec![210.0, 330.0],
        (3, 0) => vec![90.0, 210.0, 330.0],
        (3, _) => vec![180.0, 0.0, 270.0],
        (4, _) => vec![0.0, 90.0, 180.0, 270.0],
        (5, _) => vec![90.0, 270.0, 180.0, 30.0, 330.0],
        _ => vec![90.0, 270.0, 150.0, 30.0, 210.0, 330.0],
    }
}

type Lig = (&'static str, u8, i8, u8);

/// A molecule with one central atom: ligands go on the domain directions `idx` of `ndom` domains.
#[allow(clippy::too_many_arguments)]
fn cen(key: &str, name: &str, tex: &str, charge: i8, c: (&str, u8, i8), ligs: &[Lig], ndom: usize, idx: &[usize]) -> Mol {
    let dirs = domain_dirs(ndom);
    let ang = layout_angles(ligs.len(), c.1);
    let mut atoms = vec![Atom { el: c.0.into(), pos: [0.0; 3], xy: [0.0, 0.0], lp: c.1, fc: c.2 }];
    let mut bonds = vec![];
    for (k, l) in ligs.iter().enumerate() {
        let d = dirs[idx[k]];
        let bl = bond_len(c.0, l.0, l.3);
        let a = ang[k].to_radians();
        atoms.push(Atom { el: l.0.into(), pos: scale(d, bl), xy: [a.cos(), a.sin()], lp: l.1, fc: l.2 });
        bonds.push((0, k + 1, l.3));
    }
    Mol { key: key.into(), name: name.into(), tex: tex.into(), charge, atoms, bonds, center: 0, real_angle: None, exception: false, skel: vec![], condensed: String::new() }
}

impl Mol {
    fn angle(mut self, a: f64) -> Mol {
        self.real_angle = Some(a);
        self
    }
    fn exc(mut self) -> Mol {
        self.exception = true;
        self
    }
}

fn at(el: &str, pos: V3, xy: [f64; 2], lp: u8, fc: i8) -> Atom {
    Atom { el: el.into(), pos, xy, lp, fc }
}

/// Three substituents at 109.47 degrees around the x axis of a carbon at `x0` (`sgn` = side), staggered by `phase` degrees.
fn methyl(x0: f64, sgn: f64, phase: f64, bl: f64) -> Vec<V3> {
    (0..3)
        .map(|k| {
            let a = (phase + 120.0 * k as f64).to_radians();
            let along = bl * (70.5288f64).to_radians().cos();
            let rad = bl * (70.5288f64).to_radians().sin();
            [x0 + sgn * along, rad * a.cos(), rad * a.sin()]
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn organic(key: &str, name: &str, tex: &str, cond: &str, atoms: Vec<Atom>, bonds: Vec<(usize, usize, u8)>, center: usize, skel: Vec<[f64; 2]>) -> Mol {
    Mol { key: key.into(), name: name.into(), tex: tex.into(), charge: 0, atoms, bonds, center, real_angle: None, exception: false, skel, condensed: cond.into() }
}

/// The library, in a fixed order.
#[allow(clippy::vec_init_then_push)]
pub fn library() -> Vec<Mol> {
    let o2 = |lp, fc, ord| ("O", lp, fc, ord);
    let f = ("F", 3u8, 0i8, 1u8);
    let cl = ("Cl", 3u8, 0i8, 1u8);
    let h = ("H", 0u8, 0i8, 1u8);
    let mut v: Vec<Mol> = vec![];
    v.push(cen("H2", "hydrogen", "\\ce{H2}", 0, ("H", 0, 0), &[h], 2, &[0]));
    v.push(cen("Cl2", "chlorine", "\\ce{Cl2}", 0, ("Cl", 3, 0), &[cl], 2, &[0]));
    v.push(cen("HCl", "hydrogen chloride", "\\ce{HCl}", 0, ("Cl", 3, 0), &[h], 2, &[0]));
    v.push(cen("H2O", "water", "\\ce{H2O}", 0, ("O", 2, 0), &[h, h], 4, &[2, 3]).angle(104.5));
    v.push(cen("NH3", "ammonia", "\\ce{NH3}", 0, ("N", 1, 0), &[h, h, h], 4, &[1, 2, 3]).angle(107.0));
    let mut ch4 = cen("CH4", "methane", "\\ce{CH4}", 0, ("C", 0, 0), &[h, h, h, h], 4, &[0, 1, 2, 3]);
    ch4.skel = vec![[0.0; 2]; 5];
    ch4.condensed = "\\mathrm{CH_4}".into();
    v.push(ch4);
    v.push(cen("CO2", "carbon dioxide", "\\ce{CO2}", 0, ("C", 0, 0), &[o2(2, 0, 2), o2(2, 0, 2)], 2, &[0, 1]));
    v.push(cen("O2", "oxygen", "\\ce{O2}", 0, ("O", 2, 0), &[o2(2, 0, 2)], 2, &[0]));
    v.push(cen("N2", "nitrogen", "\\ce{N2}", 0, ("N", 1, 0), &[("N", 1, 0, 3)], 2, &[0]));
    v.push(cen("BF3", "boron trifluoride", "\\ce{BF3}", 0, ("B", 0, 0), &[f, f, f], 3, &[0, 1, 2]).exc());
    v.push(cen("BeCl2", "beryllium chloride", "\\ce{BeCl2}", 0, ("Be", 0, 0), &[cl, cl], 2, &[0, 1]).exc());
    v.push(cen("PCl5", "phosphorus pentachloride", "\\ce{PCl5}", 0, ("P", 0, 0), &[cl, cl, cl, cl, cl], 5, &[0, 1, 2, 3, 4]).exc());
    v.push(cen("SF6", "sulfur hexafluoride", "\\ce{SF6}", 0, ("S", 0, 0), &[f, f, f, f, f, f], 6, &[0, 1, 2, 3, 4, 5]).exc());
    v.push(cen("XeF4", "xenon tetrafluoride", "\\ce{XeF4}", 0, ("Xe", 2, 0), &[f, f, f, f], 6, &[2, 3, 4, 5]).exc());
    v.push(cen("ClF3", "chlorine trifluoride", "\\ce{ClF3}", 0, ("Cl", 2, 0), &[f, f, f], 5, &[0, 1, 2]).exc());
    v.push(cen("SF4", "sulfur tetrafluoride", "\\ce{SF4}", 0, ("S", 1, 0), &[f, f, f, f], 5, &[0, 1, 2, 3]).exc());
    v.push(cen("H2S", "hydrogen sulfide", "\\ce{H2S}", 0, ("S", 2, 0), &[h, h], 4, &[2, 3]).angle(92.0));
    v.push(cen("NH4+", "ammonium", "\\ce{NH4+}", 1, ("N", 0, 1), &[h, h, h, h], 4, &[0, 1, 2, 3]));
    v.push(cen("H3O+", "hydronium", "\\ce{H3O+}", 1, ("O", 1, 1), &[h, h, h], 4, &[1, 2, 3]).angle(113.0));
    let om = ("O", 3u8, -1i8, 1u8);
    v.push(cen("NO3-", "nitrate", "\\ce{NO3-}", -1, ("N", 0, 1), &[o2(2, 0, 2), om, om], 3, &[0, 1, 2]));
    v.push(cen("CO3^2-", "carbonate", "\\ce{CO3^2-}", -2, ("C", 0, 0), &[o2(2, 0, 2), om, om], 3, &[0, 1, 2]));
    v.push(cen("SO4^2-", "sulfate", "\\ce{SO4^2-}", -2, ("S", 0, 2), &[om, om, om, om], 4, &[0, 1, 2, 3]));
    v.push(cen("O3", "ozone", "\\ce{O3}", 0, ("O", 1, 1), &[o2(2, 0, 2), ("O", 3, -1, 1)], 3, &[1, 2]).angle(116.8));
    v.push(cen("CCl4", "carbon tetrachloride", "\\ce{CCl4}", 0, ("C", 0, 0), &[cl, cl, cl, cl], 4, &[0, 1, 2, 3]));

    // ethene: planar, 120 degrees
    {
        let (cx, ch) = (0.667, 1.087);
        let hp = |sx: f64, sy: f64, x0: f64| [x0 + sx * ch * 0.5, sy * ch * 0.866, 0.0];
        let pos = [[-cx, 0.0, 0.0], [cx, 0.0, 0.0], hp(-1.0, 1.0, -cx), hp(-1.0, -1.0, -cx), hp(1.0, 1.0, cx), hp(1.0, -1.0, cx)];
        let atoms = pos.iter().enumerate().map(|(i, p)| at(if i < 2 { "C" } else { "H" }, *p, [p[0], p[1]], 0, 0)).collect();
        v.push(organic("C2H4", "ethene", "\\ce{C2H4}", "\\mathrm{CH_2 = CH_2}", atoms, vec![(0, 1, 2), (0, 2, 1), (0, 3, 1), (1, 4, 1), (1, 5, 1)], 0, vec![[0.0, 0.0], [1.0, 0.0], [0.0; 2], [0.0; 2], [0.0; 2], [0.0; 2]]));
    }
    // ethyne: linear
    {
        let pos = [[-0.6, 0.0, 0.0], [0.6, 0.0, 0.0], [-1.66, 0.0, 0.0], [1.66, 0.0, 0.0]];
        let atoms = pos.iter().enumerate().map(|(i, p)| at(if i < 2 { "C" } else { "H" }, *p, [p[0] * 0.9, 0.0], 0, 0)).collect();
        v.push(organic("C2H2", "ethyne", "\\ce{C2H2}", "\\mathrm{HC \\equiv CH}", atoms, vec![(0, 1, 3), (0, 2, 1), (1, 3, 1)], 0, vec![[0.0, 0.0], [1.0, 0.0], [0.0; 2], [0.0; 2]]));
    }
    // ethane: staggered
    {
        let h0 = methyl(-0.77, -1.0, 90.0, 1.09);
        let h1 = methyl(0.77, 1.0, 150.0, 1.09);
        let mut atoms = vec![at("C", [-0.77, 0.0, 0.0], [-0.5, 0.0], 0, 0), at("C", [0.77, 0.0, 0.0], [0.5, 0.0], 0, 0)];
        let mut bonds = vec![(0, 1, 1)];
        // layout: ends left and right, one H above and one below each carbon
        let l0 = [[-0.5, 1.0], [-0.5, -1.0], [-1.5, 0.0]];
        let l1 = [[0.5, 1.0], [0.5, -1.0], [1.5, 0.0]];
        for (k, p) in h0.iter().enumerate() {
            atoms.push(at("H", *p, l0[k], 0, 0));
            bonds.push((0, atoms.len() - 1, 1));
        }
        for (k, p) in h1.iter().enumerate() {
            atoms.push(at("H", *p, l1[k], 0, 0));
            bonds.push((1, atoms.len() - 1, 1));
        }
        let mut sk = vec![[0.0, 0.0], [1.0, 0.0]];
        sk.extend([[0.0; 2]; 6]);
        v.push(organic("C2H6", "ethane", "\\ce{C2H6}", "\\mathrm{CH_3CH_3}", atoms, bonds, 0, sk));
    }
    // methanol
    {
        let hs = methyl(0.0, -1.0, 90.0, 1.09);
        let ob = 1.43;
        let oh = [ob + 0.96 * 0.3338, 0.0, -0.96 * 0.9426];
        let mut atoms = vec![at("C", [0.0; 3], [0.0, 0.0], 0, 0), at("O", [ob, 0.0, 0.0], [1.0, 0.0], 2, 0), at("H", oh, [2.0, 0.0], 0, 0)];
        let l = [[0.0, 1.0], [0.0, -1.0], [-1.0, 0.0]];
        let mut bonds = vec![(0, 1, 1), (1, 2, 1)];
        for (k, p) in hs.iter().enumerate() {
            atoms.push(at("H", *p, l[k], 0, 0));
            bonds.push((0, atoms.len() - 1, 1));
        }
        let sk = vec![[0.0, 0.0], [0.87, 0.5], [0.0; 2], [0.0; 2], [0.0; 2], [0.0; 2]];
        v.push(organic("CH3OH", "methanol", "\\ce{CH4O}", "\\mathrm{CH_3OH}", atoms, bonds, 0, sk));
    }
    // acetic acid: planar CO2H group
    {
        let hs = methyl(0.0, -1.0, 90.0, 1.09);
        let c2 = [1.52, 0.0, 0.0];
        let od = add(c2, [1.21 * 0.5, 1.21 * 0.866, 0.0]);
        let oh = add(c2, [1.36 * 0.5, -1.36 * 0.866, 0.0]);
        let hh = add(oh, [0.96 * 0.98, 0.96 * 0.19, 0.0]);
        let mut atoms = vec![
            at("C", [0.0; 3], [0.0, 0.0], 0, 0),
            at("C", c2, [1.0, 0.0], 0, 0),
            at("O", od, [1.0, 1.0], 2, 0),
            at("O", oh, [1.0, -1.0], 2, 0),
            at("H", hh, [2.0, -1.0], 0, 0),
        ];
        let l = [[0.0, 1.0], [0.0, -1.0], [-1.0, 0.0]];
        let mut bonds = vec![(0, 1, 1), (1, 2, 2), (1, 3, 1), (3, 4, 1)];
        for (k, p) in hs.iter().enumerate() {
            atoms.push(at("H", *p, l[k], 0, 0));
            bonds.push((0, atoms.len() - 1, 1));
        }
        let sk = vec![[0.0, 0.0], [0.87, 0.5], [0.87, 1.5], [1.73, 0.0], [0.0; 2], [0.0; 2], [0.0; 2], [0.0; 2]];
        v.push(organic("CH3COOH", "ethanoic acid", "\\ce{C2H4O2}", "\\mathrm{CH_3COOH}", atoms, bonds, 1, sk));
    }
    // benzene
    {
        let mut atoms = vec![];
        let mut sk = vec![];
        for k in 0..6 {
            let a = (60.0 * k as f64).to_radians();
            atoms.push(at("C", [1.40 * a.cos(), 1.40 * a.sin(), 0.0], [a.cos(), a.sin()], 0, 0));
            sk.push([a.cos(), a.sin()]);
        }
        for k in 0..6 {
            let a = (60.0 * k as f64).to_radians();
            atoms.push(at("H", [2.48 * a.cos(), 2.48 * a.sin(), 0.0], [2.0 * a.cos(), 2.0 * a.sin()], 0, 0));
            sk.push([0.0; 2]);
        }
        let mut bonds: Vec<(usize, usize, u8)> = (0..6).map(|k| (k, (k + 1) % 6, if k % 2 == 0 { 2 } else { 1 })).collect();
        bonds.extend((0..6).map(|k| (k, 6 + k, 1)));
        v.push(organic("C6H6", "benzene", "\\ce{C6H6}", "\\mathrm{C_6H_6}", atoms, bonds, 0, sk));
    }
    // hydrogen cyanide
    {
        let atoms = vec![at("C", [0.0; 3], [0.0, 0.0], 0, 0), at("H", [-1.065, 0.0, 0.0], [-1.0, 0.0], 0, 0), at("N", [1.156, 0.0, 0.0], [1.0, 0.0], 1, 0)];
        v.push(organic("HCN", "hydrogen cyanide", "\\ce{HCN}", "\\mathrm{HCN}", atoms, vec![(0, 1, 1), (0, 2, 3)], 0, vec![[0.0, 0.0], [0.0; 2], [1.0, 0.0]]));
    }
    v
}

fn squash(s: &str) -> String {
    s.chars().filter(|c| !matches!(c, '^' | '{' | '}' | '_' | ' ' | '$' | '\\')).collect::<String>().to_lowercase()
}

/// Find a library molecule by formula or name (`co3^2-`, `CO32-`, `water`, `ethene`, `acetic acid`).
pub fn find(q: &str) -> Option<Mol> {
    let k = squash(q);
    let alias = match k.as_str() {
        "ethylene" => "c2h4",
        "acetylene" => "c2h2",
        "aceticacid" | "acid" => "ch3cooh",
        "methyl alcohol" | "methylalcohol" => "ch3oh",
        "co3 2-" => "co32-",
        other => other,
    };
    library().into_iter().find(|m| squash(&m.key) == alias || squash(&m.name) == alias)
}

pub fn names() -> String {
    library().iter().map(|m| m.key.clone()).collect::<Vec<_>>().join(", ")
}

// ------------------------------------------------------------------ electrons, charges, octets

/// `(expected, drawn)` electron counts: sum of group electrons minus the charge, and 2 x bond orders + 2 x lone pairs.
pub fn electrons(m: &Mol) -> (i32, i32) {
    let exp: i32 = m.atoms.iter().map(|a| valence(&a.el).unwrap_or(0)).sum::<i32>() - m.charge as i32;
    let drawn: i32 = 2 * m.bonds.iter().map(|b| b.2 as i32).sum::<i32>() + 2 * m.atoms.iter().map(|a| a.lp as i32).sum::<i32>();
    (exp, drawn)
}

pub fn bond_sum(m: &Mol, i: usize) -> i32 {
    m.bonds.iter().filter(|b| b.0 == i || b.1 == i).map(|b| b.2 as i32).sum()
}

pub fn neighbours(m: &Mol, i: usize) -> Vec<usize> {
    m.bonds.iter().filter_map(|b| if b.0 == i { Some(b.1) } else if b.1 == i { Some(b.0) } else { None }).collect()
}

/// Formal charge = valence electrons - lone-pair electrons - bonds.
pub fn formal_charge(m: &Mol, i: usize) -> i32 {
    valence(&m.atoms[i].el).unwrap_or(0) - 2 * m.atoms[i].lp as i32 - bond_sum(m, i)
}

/// Electrons in the shell of atom `i` (shared pairs count in full).
pub fn shell(m: &Mol, i: usize) -> i32 {
    2 * m.atoms[i].lp as i32 + 2 * bond_sum(m, i)
}

pub fn octet_ok(m: &Mol, i: usize) -> bool {
    shell(m, i) == if m.atoms[i].el == "H" { 2 } else { 8 }
}

// ------------------------------------------------------------------ VSEPR

#[derive(Debug, Clone, PartialEq)]
pub struct Shape {
    pub class: String,
    pub x: usize,
    pub e: usize,
    pub electron: &'static str,
    pub molecular: &'static str,
    pub hybrid: &'static str,
    pub ideal: &'static str,
}

/// VSEPR class and geometry names of atom `c`.
pub fn shape(m: &Mol, c: usize) -> Option<Shape> {
    let x = neighbours(m, c).len();
    let e = m.atoms[c].lp as usize;
    let sn = x + e;
    let (electron, molecular, ideal) = match (x, e) {
        (1, _) => ("linear", "linear", "180°"),
        (2, 0) => ("linear", "linear", "180°"),
        (3, 0) => ("trigonal planar", "trigonal planar", "120°"),
        (2, 1) => ("trigonal planar", "bent", "120°"),
        (4, 0) => ("tetrahedral", "tetrahedral", "109.5°"),
        (3, 1) => ("tetrahedral", "trigonal pyramidal", "109.5°"),
        (2, 2) => ("tetrahedral", "bent", "109.5°"),
        (5, 0) => ("trigonal bipyramidal", "trigonal bipyramidal", "90°, 120°"),
        (4, 1) => ("trigonal bipyramidal", "see-saw", "90°, 120°"),
        (3, 2) => ("trigonal bipyramidal", "T-shaped", "90°"),
        (2, 3) => ("trigonal bipyramidal", "linear", "180°"),
        (6, 0) => ("octahedral", "octahedral", "90°"),
        (5, 1) => ("octahedral", "square pyramidal", "90°"),
        (4, 2) => ("octahedral", "square planar", "90°"),
        _ => return None,
    };
    let hybrid = match sn {
        0..=2 => "sp",
        3 => "sp2",
        4 => "sp3",
        5 => "sp3d",
        _ => "sp3d2",
    };
    let class = format!("AX{}{}", if x > 1 { x.to_string() } else { String::new() }, match e {
        0 => String::new(),
        1 => "E".into(),
        n => format!("E{n}"),
    });
    Some(Shape { class, x, e, electron, molecular, hybrid, ideal })
}

/// Angle in degrees at `c` between neighbours `i` and `j`.
pub fn angle(m: &Mol, i: usize, c: usize, j: usize) -> f64 {
    let a = unit(sub(m.atoms[i].pos, m.atoms[c].pos));
    let b = unit(sub(m.atoms[j].pos, m.atoms[c].pos));
    dot(a, b).clamp(-1.0, 1.0).acos().to_degrees()
}

/// Distinct neighbour-neighbour angles at `c` (rounded to 0.1 degree) with the first pair that has each.
pub fn angles(m: &Mol, c: usize) -> Vec<(f64, usize, usize)> {
    let nb = neighbours(m, c);
    let mut out: Vec<(f64, usize, usize)> = vec![];
    for (a, &i) in nb.iter().enumerate() {
        for &j in nb.iter().skip(a + 1) {
            let t = (angle(m, i, c, j) * 10.0).round() / 10.0;
            if !out.iter().any(|o| (o.0 - t).abs() < 0.2) {
                out.push((t, i, j));
            }
        }
    }
    out.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    out
}

/// Directions of the lone pairs of atom `c`: the electron-domain directions that carry no bond.
pub fn lone_dirs(m: &Mol, c: usize) -> Vec<V3> {
    let nb = neighbours(m, c);
    let e = m.atoms[c].lp as usize;
    if e == 0 {
        return vec![];
    }
    let sn = nb.len() + e;
    let dirs = domain_dirs(sn);
    let used: Vec<V3> = nb.iter().map(|&j| unit(sub(m.atoms[j].pos, m.atoms[c].pos))).collect();
    let mut free: Vec<V3> = dirs.into_iter().filter(|d| !used.iter().any(|u| dot(*u, *d) > 0.97)).collect();
    if free.len() < e {
        // a ligand set not on the ideal frame: use the direction opposite to the bonds
        let s = used.iter().fold([0.0; 3], |a, u| add(a, *u));
        free = vec![unit(scale(s, -1.0)); e];
    }
    free.truncate(e);
    free
}

// ------------------------------------------------------------------ sigma, pi, hybridisation

pub fn sigma_bonds(m: &Mol) -> usize {
    m.bonds.len()
}
pub fn pi_bonds(m: &Mol) -> usize {
    m.bonds.iter().map(|b| b.2 as usize - 1).sum()
}

/// Unit vectors perpendicular to the bond `(a, b)` for its pi lobes (one per extra bond order).
pub fn pi_axes(m: &Mol, a: usize, b: usize) -> Vec<V3> {
    let ax = unit(sub(m.atoms[b].pos, m.atoms[a].pos));
    let mut refv: Option<V3> = None;
    for &e in [a, b].iter() {
        for j in neighbours(m, e) {
            if j != a && j != b {
                let d = unit(sub(m.atoms[j].pos, m.atoms[e].pos));
                if len(cross(ax, d)) > 0.2 {
                    refv = Some(d);
                }
            }
        }
    }
    // a lobe stands on the plane of the substituents; a linear molecule gets z (or y)
    let p1 = match refv {
        Some(r) => unit(cross(ax, r)),
        None => {
            let z = [0.0, 0.0, 1.0];
            if len(cross(ax, z)) > 0.2 {
                unit(cross(ax, cross(z, ax)))
            } else {
                unit(cross(ax, cross([0.0, 1.0, 0.0], ax)))
            }
        }
    };
    let p2 = unit(cross(ax, p1));
    vec![p1, p2]
}

// ------------------------------------------------------------------ polarity

/// `(i, j, delta)` for each bond: the dipole points from `i` (less electronegative, delta+) to `j` (delta-).
pub fn bond_dipoles(m: &Mol) -> Vec<(usize, usize, f64)> {
    m.bonds
        .iter()
        .map(|&(i, j, _)| {
            let (ei, ej) = (en(&m.atoms[i].el), en(&m.atoms[j].el));
            if ei <= ej {
                (i, j, ej - ei)
            } else {
                (j, i, ei - ej)
            }
        })
        .collect()
}

/// Is the shape of the central atom one of the symmetric ones (AX2, AX3, AX4, AX5, AX6, AX4E2, AX2E3, diatomic)? With identical
/// outer atoms their bond dipoles cancel. The others (bent, trigonal pyramidal, see-saw, T-shaped, square pyramidal) never cancel.
pub fn symmetric_shape(m: &Mol, c: usize) -> bool {
    let x = neighbours(m, c).len();
    let e = m.atoms[c].lp as usize;
    matches!((x, e), (0 | 1, _) | (2, 0) | (3, 0) | (4, 0) | (5, 0) | (6, 0) | (4, 2) | (2, 3))
}

/// The shape-based part of the polarity: a lone pair on the central atom in a non-symmetric shape gives a dipole even when
/// every bond is non-polar (ozone, about 0.5 D). Points from the centre toward the ligands, a fixed 0.3 in electronegativity
/// units (a qualitative estimate); zero for the symmetric shapes and for a centre without a lone pair.
fn lone_pair_dipole(m: &Mol) -> V3 {
    let c = m.center;
    if m.atoms[c].lp == 0 || symmetric_shape(m, c) {
        return [0.0; 3];
    }
    let s = neighbours(m, c).iter().fold([0.0; 3], |a, &j| add(a, unit(sub(m.atoms[j].pos, m.atoms[c].pos))));
    if len(s) < 1e-9 {
        return [0.0; 3];
    }
    scale(unit(s), 0.3)
}

/// Vector sum of the bond dipoles (in electronegativity units). When the bond dipoles cancel (identical atoms, like ozone)
/// the lone-pair term of the shape decides (see `lone_pair_dipole`).
pub fn net_dipole(m: &Mol) -> V3 {
    let bonds = bond_dipoles(m).iter().fold([0.0; 3], |s, &(i, j, d)| add(s, scale(unit(sub(m.atoms[j].pos, m.atoms[i].pos)), d)));
    if len(bonds) > 0.05 {
        bonds
    } else {
        add(bonds, lone_pair_dipole(m))
    }
}

pub fn is_polar(m: &Mol) -> bool {
    len(net_dipole(m)) > 0.05
}

// ------------------------------------------------------------------ resonance

/// All resonance forms (a single form for molecules without resonance).
pub fn forms(m: &Mol) -> Vec<Form> {
    let base = Form { orders: m.bonds.iter().map(|b| b.2).collect(), lp: m.atoms.iter().map(|a| a.lp).collect(), fc: m.atoms.iter().map(|a| a.fc).collect() };
    match m.key.as_str() {
        // central atom with three terminal O: the double bond sits on each in turn
        "NO3-" | "CO3^2-" => (1..=3)
            .map(|k| {
                let mut f = base.clone();
                for t in 1..=3 {
                    let dbl = t == k;
                    f.orders[t - 1] = if dbl { 2 } else { 1 };
                    f.lp[t] = if dbl { 2 } else { 3 };
                    f.fc[t] = if dbl { 0 } else { -1 };
                }
                f
            })
            .collect(),
        "O3" => (1..=2)
            .map(|k| {
                let mut f = base.clone();
                for t in 1..=2 {
                    let dbl = t == k;
                    f.orders[t - 1] = if dbl { 2 } else { 1 };
                    f.lp[t] = if dbl { 2 } else { 3 };
                    f.fc[t] = if dbl { 0 } else { -1 };
                }
                f
            })
            .collect(),
        "C6H6" => (0..2)
            .map(|k| {
                let mut f = base.clone();
                for (b, o) in f.orders.iter_mut().enumerate().take(6) {
                    *o = if (b + k) % 2 == 0 { 2 } else { 1 };
                }
                f
            })
            .collect(),
        _ => vec![base],
    }
}

/// A copy of `m` with the bonds, lone pairs and charges of `f`.
pub fn with_form(m: &Mol, f: &Form) -> Mol {
    let mut o = m.clone();
    for (b, ord) in o.bonds.iter_mut().zip(&f.orders) {
        b.2 = *ord;
    }
    for (k, a) in o.atoms.iter_mut().enumerate() {
        a.lp = f.lp[k];
        a.fc = f.fc[k];
    }
    o
}
