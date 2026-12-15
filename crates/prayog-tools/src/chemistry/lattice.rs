//! Crystal lattices for `chem_lattice`: unit cells of the cubic and hexagonal close-packed metals (atoms per cell by corner,
//! face, edge and body sharing, coordination number, packing efficiency), the ionic NaCl and CsCl structures, the density
//! rho = Z M / (N_A a^3) and the stacking of close-packed layers. Pure functions, no scene access.
use std::f64::consts::PI;

/// Avogadro constant (mol^-1, SI 2019).
pub const N_A: f64 = 6.022_140_76e23;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Sc,
    Bcc,
    Fcc,
    Hcp,
}

pub const KINDS: [Kind; 4] = [Kind::Sc, Kind::Bcc, Kind::Fcc, Kind::Hcp];

impl Kind {
    pub fn parse(s: &str) -> Option<Kind> {
        match s.trim().to_lowercase().replace([' ', '-', '_'], "").as_str() {
            "sc" | "simplecubic" | "primitive" | "cubic" => Some(Kind::Sc),
            "bcc" | "bodycentred" | "bodycentered" | "bodycenteredcubic" => Some(Kind::Bcc),
            "fcc" | "ccp" | "cubicclosepacked" | "facecentred" | "facecentered" | "facecenteredcubic" => Some(Kind::Fcc),
            "hcp" | "hexagonalclosepacked" | "hexagonal" => Some(Kind::Hcp),
            _ => None,
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Kind::Sc => "sc",
            Kind::Bcc => "bcc",
            Kind::Fcc => "fcc",
            Kind::Hcp => "hcp",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Kind::Sc => "simple cubic",
            Kind::Bcc => "body-centred cubic",
            Kind::Fcc => "face-centred cubic",
            Kind::Hcp => "hexagonal close-packed",
        }
    }
    /// Coordination number.
    pub fn coordination(self) -> u32 {
        match self {
            Kind::Sc => 6,
            Kind::Bcc => 8,
            Kind::Fcc | Kind::Hcp => 12,
        }
    }
    /// Packing efficiency as a fraction.
    pub fn packing(self) -> f64 {
        match self {
            Kind::Sc => PI / 6.0,
            Kind::Bcc => PI * 3f64.sqrt() / 8.0,
            Kind::Fcc | Kind::Hcp => PI / (3.0 * 2f64.sqrt()),
        }
    }
    /// Atomic radius in units of the cell edge a.
    pub fn radius_over_a(self) -> f64 {
        match self {
            Kind::Sc | Kind::Hcp => 0.5,
            Kind::Bcc => 3f64.sqrt() / 4.0,
            Kind::Fcc => 2f64.sqrt() / 4.0,
        }
    }
    /// The relation between the edge and the radius, as TeX.
    pub fn edge_tex(self) -> &'static str {
        match self {
            Kind::Sc => "a = 2r",
            Kind::Bcc => "a = \\frac{4r}{\\sqrt{3}}",
            Kind::Fcc => "a = 2\\sqrt{2}\\,r",
            Kind::Hcp => "a = 2r,\\ c = 1.633\\,a",
        }
    }
    /// Atoms of the cell as `(fractional position, share)` where the share is 1/8 (corner), 1/2 (face), 1/4 (edge), 1 (body);
    /// the hexagonal cell is a prism: positions are `(x, y, z)` in units of a, a, c with the corner share 1/6.
    pub fn atoms(self) -> Vec<([f64; 3], Site)> {
        let mut v = vec![];
        let corners = || (0..8).map(|i| [(i & 1) as f64, ((i >> 1) & 1) as f64, ((i >> 2) & 1) as f64]);
        match self {
            Kind::Sc | Kind::Bcc | Kind::Fcc => {
                for c in corners() {
                    v.push((c, Site::Corner));
                }
                if self == Kind::Bcc {
                    v.push(([0.5; 3], Site::Body));
                }
                if self == Kind::Fcc {
                    for ax in 0..3 {
                        for s in [0.0, 1.0] {
                            let mut p = [0.5; 3];
                            p[ax] = s;
                            v.push((p, Site::Face));
                        }
                    }
                }
            }
            Kind::Hcp => {
                for z in [0.0, 1.0] {
                    for k in 0..6 {
                        let a = (60.0 * k as f64).to_radians();
                        v.push(([a.cos(), a.sin(), z], Site::HexCorner));
                    }
                    v.push(([0.0, 0.0, z], Site::Face));
                }
                for k in 0..3 {
                    let a = (30.0 + 120.0 * k as f64).to_radians();
                    v.push(([a.cos() / 3f64.sqrt(), a.sin() / 3f64.sqrt(), 0.5], Site::Body));
                }
            }
        }
        v
    }
    /// Atoms per cell counted from the shares (1, 2, 4; 6 for the hexagonal prism).
    pub fn atoms_per_cell(self) -> f64 {
        self.atoms().iter().map(|(_, s)| s.share()).sum()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Site {
    Corner,
    HexCorner,
    Edge,
    Face,
    Body,
}

impl Site {
    /// The fraction of the atom inside the cell.
    pub fn share(self) -> f64 {
        match self {
            Site::Corner => 1.0 / 8.0,
            Site::HexCorner => 1.0 / 6.0,
            Site::Edge => 1.0 / 4.0,
            Site::Face => 0.5,
            Site::Body => 1.0,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Site::Corner => "corner",
            Site::HexCorner => "hex corner",
            Site::Edge => "edge",
            Site::Face => "face",
            Site::Body => "body",
        }
    }
}

/// Atom or ion positions of a cell with their share inside it.
pub type Sites = Vec<([f64; 3], Site)>;

/// Ionic structures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ionic {
    NaCl,
    CsCl,
}

impl Ionic {
    pub fn parse(s: &str) -> Option<Ionic> {
        match s.trim().to_lowercase().replace([' ', '-', '_'], "").as_str() {
            "nacl" | "rocksalt" | "sodiumchloride" => Some(Ionic::NaCl),
            "cscl" | "caesiumchloride" | "cesiumchloride" => Some(Ionic::CsCl),
            _ => None,
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Ionic::NaCl => "NaCl",
            Ionic::CsCl => "CsCl",
        }
    }
    /// Formula units per cell.
    pub fn z(self) -> u32 {
        match self {
            Ionic::NaCl => 4,
            Ionic::CsCl => 1,
        }
    }
    /// Coordination number of each ion.
    pub fn coordination(self) -> u32 {
        match self {
            Ionic::NaCl => 6,
            Ionic::CsCl => 8,
        }
    }
    /// Molar mass in g/mol.
    pub fn molar_mass(self) -> f64 {
        match self {
            Ionic::NaCl => 22.990 + 35.45,
            Ionic::CsCl => 132.905 + 35.45,
        }
    }
    /// Cell edge in pm (measured).
    pub fn edge_pm(self) -> f64 {
        match self {
            Ionic::NaCl => 564.0,
            Ionic::CsCl => 412.0,
        }
    }
    /// Ionic radii (cation, anion) in pm (Shannon, coordination 6 for NaCl and 8 for CsCl).
    pub fn radii(self) -> (f64, f64) {
        match self {
            Ionic::NaCl => (102.0, 181.0),
            Ionic::CsCl => (174.0, 181.0),
        }
    }
    /// Cation and anion positions in the cell (fractions of a): `(position, share)`.
    /// NaCl: Cl- on the fcc sites, Na+ on the edge centres and the body centre. CsCl: Cl- on the corners, Cs+ in the middle.
    pub fn ions(self) -> (Sites, Sites) {
        match self {
            Ionic::NaCl => {
                let an = Kind::Fcc.atoms();
                let mut cat = vec![([0.5; 3], Site::Body)];
                for ax in 0..3 {
                    for (a, b) in [(0.0, 0.0), (0.0, 1.0), (1.0, 0.0), (1.0, 1.0)] {
                        let mut p = [0.0; 3];
                        p[ax] = 0.5;
                        p[(ax + 1) % 3] = a;
                        p[(ax + 2) % 3] = b;
                        cat.push((p, Site::Edge));
                    }
                }
                (cat, an)
            }
            Ionic::CsCl => (vec![([0.5; 3], Site::Body)], Kind::Sc.atoms()),
        }
    }
}

/// Density in g/cm^3 of a crystal with `z` formula units of molar mass `m` (g/mol) per cubic cell of edge `a_pm` (pm).
pub fn density(z: f64, m: f64, a_pm: f64) -> f64 {
    let a_cm = a_pm * 1e-10;
    z * m / (N_A * a_cm.powi(3))
}

/// The edge in pm that gives the density `rho` (g/cm^3).
pub fn edge_from_density(z: f64, m: f64, rho: f64) -> f64 {
    (z * m / (N_A * rho)).cbrt() * 1e10
}

/// Stacking letters of `n` close-packed layers: `hcp` repeats AB, `ccp` repeats ABC.
pub fn stacking(ccp: bool, n: usize) -> String {
    let seq = if ccp { "ABC" } else { "AB" };
    (0..n).map(|i| seq.chars().nth(i % seq.len()).unwrap()).collect()
}
