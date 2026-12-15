//! Bonding types and intermolecular forces for `chem_bonding` and `chem_imf`: shell electron counts, ionic transfer, covalent
//! shared pairs, the four bonding-type rows, boiling-point data (noble gases, alkanes, group 14-17 hydrides) and the strength
//! ladder. Pure functions, no scene access.

/// Electrons per shell (2, 8, 8, 18...) of a neutral atom of atomic number `z` up to calcium, e.g. 17 -> [2, 8, 7].
pub fn shells(z: u32) -> Vec<u32> {
    let mut left = z;
    let mut v = vec![];
    for cap in [2u32, 8, 8, 2] {
        if left == 0 {
            break;
        }
        let k = left.min(cap);
        v.push(k);
        left -= k;
    }
    v
}

/// Shell text `2,8,1`.
pub fn shell_text(sh: &[u32]) -> String {
    sh.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")
}

/// Valence electrons of a main-group atom from its group (1, 2, 13 to 18).
pub fn valence(group: u8) -> u32 {
    match group {
        1 | 2 => group as u32,
        13..=18 => (group - 10) as u32,
        _ => 0,
    }
}

/// An ionic compound: `n_cat` cations losing `lost` electrons each, `n_an` anions gaining `gained` each.
#[derive(Debug, Clone, Copy)]
pub struct IonicComp {
    pub key: &'static str,
    pub name: &'static str,
    pub cation: &'static str,
    pub n_cat: u32,
    pub anion: &'static str,
    pub n_an: u32,
    /// Crystal structure type drawn: `rocksalt` or `fluorite`.
    pub structure: &'static str,
}

pub const IONIC: [IonicComp; 4] = [
    IonicComp { key: "NaCl", name: "sodium chloride", cation: "Na", n_cat: 1, anion: "Cl", n_an: 1, structure: "rocksalt" },
    IonicComp { key: "MgO", name: "magnesium oxide", cation: "Mg", n_cat: 1, anion: "O", n_an: 1, structure: "rocksalt" },
    IonicComp { key: "CaCl2", name: "calcium chloride", cation: "Ca", n_cat: 1, anion: "Cl", n_an: 2, structure: "fluorite" },
    IonicComp { key: "LiF", name: "lithium fluoride", cation: "Li", n_cat: 1, anion: "F", n_an: 1, structure: "rocksalt" },
];

pub fn ionic(s: &str) -> Option<&'static IonicComp> {
    let k = s.trim().to_lowercase();
    IONIC.iter().find(|c| c.key.to_lowercase() == k || c.name == k)
}

impl IonicComp {
    fn el(sym: &str) -> &'static super::Element {
        super::find(sym).expect("element")
    }
    /// Electrons the metal loses (its group number for groups 1 and 2).
    pub fn lost(&self) -> u32 {
        valence(Self::el(self.cation).group.unwrap_or(0))
    }
    /// Electrons each non-metal atom gains (8 minus its valence electrons).
    pub fn gained(&self) -> u32 {
        8 - valence(Self::el(self.anion).group.unwrap_or(0))
    }
    pub fn z_cat(&self) -> u32 {
        Self::el(self.cation).z as u32
    }
    pub fn z_an(&self) -> u32 {
        Self::el(self.anion).z as u32
    }
    /// Charge-balance check: total electrons given equal total electrons taken.
    pub fn balanced(&self) -> bool {
        self.n_cat * self.lost() == self.n_an * self.gained()
    }
}

/// A covalent molecule: a central atom bonded to outer atoms (or two atoms for a diatomic).
#[derive(Debug, Clone, Copy)]
pub struct Cov {
    pub key: &'static str,
    pub tex: &'static str,
    pub name: &'static str,
    pub central: &'static str,
    pub outer: &'static str,
    pub n_outer: u32,
    /// Bond order (shared pairs per bond).
    pub order: u32,
}

pub const COVALENT: [Cov; 7] = [
    Cov { key: "H2", tex: "\\ce{H2}", name: "hydrogen", central: "H", outer: "H", n_outer: 1, order: 1 },
    Cov { key: "Cl2", tex: "\\ce{Cl2}", name: "chlorine", central: "Cl", outer: "Cl", n_outer: 1, order: 1 },
    Cov { key: "H2O", tex: "\\ce{H2O}", name: "water", central: "O", outer: "H", n_outer: 2, order: 1 },
    Cov { key: "NH3", tex: "\\ce{NH3}", name: "ammonia", central: "N", outer: "H", n_outer: 3, order: 1 },
    Cov { key: "CH4", tex: "\\ce{CH4}", name: "methane", central: "C", outer: "H", n_outer: 4, order: 1 },
    Cov { key: "O2", tex: "\\ce{O2}", name: "oxygen", central: "O", outer: "O", n_outer: 1, order: 2 },
    Cov { key: "N2", tex: "\\ce{N2}", name: "nitrogen", central: "N", outer: "N", n_outer: 1, order: 3 },
];

pub fn covalent(s: &str) -> Option<&'static Cov> {
    let k = s.trim().to_lowercase();
    COVALENT.iter().find(|c| c.key.to_lowercase() == k || c.name == k)
}

impl Cov {
    fn val(sym: &str) -> u32 {
        valence(super::find(sym).and_then(|e| e.group).unwrap_or(0)).max(if sym == "H" { 1 } else { 0 })
    }
    /// Outer-shell electrons wanted: 2 for hydrogen, 8 otherwise.
    pub fn target(sym: &str) -> u32 {
        if sym == "H" {
            2
        } else {
            8
        }
    }
    /// Shared pairs (bonds counted by order).
    pub fn shared_pairs(&self) -> u32 {
        self.n_outer * self.order
    }
    /// Lone pairs on the central atom.
    pub fn central_lone_pairs(&self) -> u32 {
        (Self::val(self.central) - self.shared_pairs()) / 2
    }
    /// Lone pairs on each outer atom.
    pub fn outer_lone_pairs(&self) -> u32 {
        (Self::val(self.outer) - self.order) / 2
    }
    /// Outer-shell electrons of the central atom after sharing (own electrons plus those it receives).
    pub fn central_shell(&self) -> u32 {
        2 * self.central_lone_pairs() + 2 * self.shared_pairs()
    }
    pub fn outer_shell(&self) -> u32 {
        2 * self.outer_lone_pairs() + 2 * self.order
    }
    pub fn total_valence(&self) -> u32 {
        Self::val(self.central) + self.n_outer * Self::val(self.outer)
    }
    pub fn bond_name(&self) -> &'static str {
        ["", "single", "double", "triple"][self.order as usize]
    }
}

/// The four bonding types of the comparison table.
pub struct BondType {
    pub name: &'static str,
    pub example: &'static str,
    pub mp: &'static str,
    pub mp_c: f64,
    pub solid: bool,
    pub molten: bool,
    pub aqueous: Option<bool>,
    pub solubility: &'static str,
}

pub const TYPES: [BondType; 4] = [
    BondType { name: "Ionic", example: "NaCl", mp: "801 °C", mp_c: 801.0, solid: false, molten: true, aqueous: Some(true), solubility: "yes" },
    BondType { name: "Simple molecular", example: "I2", mp: "114 °C", mp_c: 114.0, solid: false, molten: false, aqueous: Some(false), solubility: "no" },
    BondType { name: "Giant covalent", example: "diamond", mp: "3550 °C", mp_c: 3550.0, solid: false, molten: false, aqueous: Some(false), solubility: "no" },
    BondType { name: "Metallic", example: "Cu", mp: "1085 °C", mp_c: 1085.0, solid: true, molten: true, aqueous: None, solubility: "no" },
];

/// Metals for the metallic picture: symbol, delocalised electrons per atom, melting point in deg C.
pub const METALS: [(&str, u32, f64); 3] = [("Na", 1, 98.0), ("Mg", 2, 650.0), ("Al", 3, 660.0)];

// ------------------------------------------------------------------ intermolecular forces

/// Noble gases: symbol, electrons, boiling point in deg C.
pub const NOBLE: [(&str, u32, f64); 6] = [("He", 2, -268.9), ("Ne", 10, -246.1), ("Ar", 18, -185.8), ("Kr", 36, -153.4), ("Xe", 54, -108.1), ("Rn", 86, -61.7)];

/// Straight-chain alkanes C1 to C8: formula, electrons (8n + 2), boiling point in deg C.
pub const ALKANES: [(&str, u32, f64); 8] = [("CH4", 10, -161.5), ("C2H6", 18, -88.6), ("C3H8", 26, -42.1), ("C4H10", 34, -0.5), ("C5H12", 42, 36.1), ("C6H14", 50, 68.7), ("C7H16", 58, 98.4), ("C8H18", 66, 125.7)];

/// Hydrides of groups 14 to 17, periods 2 to 5: group, formulas and boiling points in deg C.
pub const HYDRIDES: [(u8, [(&str, f64); 4]); 4] = [
    (14, [("CH4", -161.5), ("SiH4", -111.9), ("GeH4", -88.5), ("SnH4", -52.0)]),
    (15, [("NH3", -33.3), ("PH3", -87.7), ("AsH3", -62.5), ("SbH3", -17.0)]),
    (16, [("H2O", 100.0), ("H2S", -60.3), ("H2Se", -41.3), ("H2Te", -2.0)]),
    (17, [("HF", 19.5), ("HCl", -85.0), ("HBr", -66.8), ("HI", -35.4)]),
];

/// Linear extrapolation of the period 3 to 5 boiling points back to period 2: the boiling point the trend would predict.
pub fn extrapolated_bp(group: u8) -> f64 {
    let row = HYDRIDES.iter().find(|h| h.0 == group).map(|h| h.1).unwrap_or(HYDRIDES[0].1);
    let (xs, ys): (Vec<f64>, Vec<f64>) = (1..4).map(|i| (i as f64 + 2.0, row[i].1)).unzip();
    let (mx, my) = (xs.iter().sum::<f64>() / 3.0, ys.iter().sum::<f64>() / 3.0);
    let b = xs.iter().zip(&ys).map(|(x, y)| (x - mx) * (y - my)).sum::<f64>() / xs.iter().map(|x| (x - mx).powi(2)).sum::<f64>();
    my + b * (2.0 - mx)
}

/// Strength ladder: name, low and high kJ/mol, typical value, example, is it an intermolecular force.
pub struct Force {
    pub name: &'static str,
    pub lo: f64,
    pub hi: f64,
    pub typical: f64,
    pub example: &'static str,
    pub imf: bool,
}

pub const LADDER: [Force; 6] = [
    Force { name: "London (dispersion)", lo: 0.05, hi: 40.0, typical: 1.0, example: "Ar ... Ar about 1", imf: true },
    Force { name: "dipole-dipole", lo: 5.0, hi: 25.0, typical: 10.0, example: "HCl ... HCl about 3 to 10", imf: true },
    Force { name: "hydrogen bond", lo: 10.0, hi: 40.0, typical: 20.0, example: "H2O ... H2O about 21", imf: true },
    Force { name: "ion-dipole", lo: 40.0, hi: 600.0, typical: 100.0, example: "Na+ in water about 400", imf: true },
    Force { name: "covalent bond", lo: 150.0, hi: 1100.0, typical: 400.0, example: "C-H 413, O-H 463", imf: false },
    Force { name: "ionic lattice", lo: 600.0, hi: 4000.0, typical: 790.0, example: "NaCl 787, MgO 3791", imf: false },
];

/// Same molar mass (58): butane against propanone, boiling points and dipole moments.
pub const SAME_MASS: [(&str, &str, f64, f64); 2] = [("butane", "C4H10", -0.5, 0.05), ("propanone", "C3H6O", 56.0, 2.88)];
