//! Solution chemistry for P4: pH of strong and weak acids, exact charge-balance titration curves (monoprotic and diprotic
//! acids, weak bases), buffers, indicators, solubility data, colligative properties and Ksp. Pure functions, no scene access.

/// Ion product of water at 25 degrees C.
pub const KW: f64 = 1e-14;
/// Water: boiling-point elevation and freezing-point depression constants in K kg/mol.
pub const KB_WATER: f64 = 0.512;
pub const KF_WATER: f64 = 1.86;
/// Gas constant in L atm/(mol K).
pub const R_ATM: f64 = 0.082_057_366;

/// Root of an increasing function `f` between `lo` and `hi` (both above 0), found by bisection on ln x.
pub fn root_log(f: impl Fn(f64) -> f64, lo: f64, hi: f64) -> f64 {
    let (mut a, mut b) = (lo.ln(), hi.ln());
    for _ in 0..200 {
        let m = 0.5 * (a + b);
        if f(m.exp()) < 0.0 {
            a = m;
        } else {
            b = m;
        }
    }
    (0.5 * (a + b)).exp()
}

pub fn ph_of(h: f64) -> f64 {
    -h.log10()
}

/// [H+] of a strong monoprotic acid of concentration `c`, with the water term (exact).
pub fn strong_acid_h(c: f64) -> f64 {
    0.5 * (c + (c * c + 4.0 * KW).sqrt())
}

/// [H+] of a weak monoprotic acid from the exact charge balance (no approximation).
pub fn weak_acid_h(c: f64, ka: f64) -> f64 {
    root_log(|h| h - KW / h - c * ka / (ka + h), 1e-16, 100.0)
}

/// Fraction of a weak acid that is ionised, [A-] / c.
pub fn ionised_fraction(c: f64, ka: f64) -> f64 {
    let h = weak_acid_h(c, ka);
    ka / (ka + h)
}

/// What is in the flask.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    StrongAcid,
    WeakAcid(f64),
    WeakBase(f64),
    Diprotic(f64, f64),
}

/// A titration: `ca` mol/L of analyte, `va` mL of it, titrant of `ct` mol/L (a strong base, or a strong acid for a weak base).
#[derive(Clone, Copy, Debug)]
pub struct Titration {
    pub kind: Kind,
    pub ca: f64,
    pub va: f64,
    pub ct: f64,
}

impl Titration {
    /// Titrant volume (mL) at the first equivalence point.
    pub fn eq_volume(&self) -> f64 {
        self.ca * self.va / self.ct
    }
    /// Number of equivalence points.
    pub fn stages(&self) -> usize {
        if matches!(self.kind, Kind::Diprotic(..)) {
            2
        } else {
            1
        }
    }
    /// Exact pH after `vt` mL of titrant, from the charge balance of all the ions (water included).
    pub fn ph(&self, vt: f64) -> f64 {
        let v = self.va + vt;
        let (c, t) = (self.ca * self.va / v, self.ct * vt / v);
        let h = match self.kind {
            Kind::StrongAcid => root_log(|h| h + t - KW / h - c, 1e-16, 100.0),
            Kind::WeakAcid(ka) => root_log(|h| h + t - KW / h - c * ka / (ka + h), 1e-16, 100.0),
            Kind::Diprotic(k1, k2) => root_log(|h| h + t - KW / h - c * (k1 * h + 2.0 * k1 * k2) / (h * h + k1 * h + k1 * k2), 1e-16, 100.0),
            Kind::WeakBase(kb) => {
                let ka = KW / kb;
                root_log(|h| h + c * h / (h + ka) - KW / h - t, 1e-16, 100.0)
            }
        };
        ph_of(h)
    }
    /// pKa that the half-equivalence points read: one per stage (the conjugate acid's for a weak base), none for a strong acid.
    pub fn pkas(&self) -> Vec<f64> {
        match self.kind {
            Kind::StrongAcid => vec![],
            Kind::WeakAcid(ka) => vec![-ka.log10()],
            Kind::WeakBase(kb) => vec![14.0 + kb.log10()],
            Kind::Diprotic(k1, k2) => vec![-k1.log10(), -k2.log10()],
        }
    }
    /// Buffer regions as titrant volume ranges (mL): base:acid ratios from 1:10 to 10:1 inside each stage.
    pub fn buffer_regions(&self) -> Vec<(f64, f64)> {
        if self.kind == Kind::StrongAcid {
            return vec![];
        }
        let e = self.eq_volume();
        (0..self.stages()).map(|s| (e * (s as f64 + 1.0 / 11.0), e * (s as f64 + 10.0 / 11.0))).collect()
    }
}

/// An acid-base indicator.
pub struct Indicator {
    pub name: &'static str,
    pub lo: f64,
    pub hi: f64,
    pub acid: &'static str,
    pub base: &'static str,
    pub acid_colour: &'static str,
    pub base_colour: &'static str,
}

pub const INDICATORS: [Indicator; 5] = [
    Indicator { name: "methyl orange", lo: 3.1, hi: 4.4, acid: "#ef5350", base: "#ffd54f", acid_colour: "red", base_colour: "yellow" },
    Indicator { name: "methyl red", lo: 4.4, hi: 6.2, acid: "#e53935", base: "#fff176", acid_colour: "red", base_colour: "yellow" },
    Indicator { name: "litmus", lo: 5.0, hi: 8.0, acid: "#ef5350", base: "#5c6bc0", acid_colour: "red", base_colour: "blue" },
    Indicator { name: "bromothymol blue", lo: 6.0, hi: 7.6, acid: "#ffd54f", base: "#42a5f5", acid_colour: "yellow", base_colour: "blue" },
    Indicator { name: "phenolphthalein", lo: 8.2, hi: 10.0, acid: "#cfd8dc", base: "#ec407a", acid_colour: "colourless", base_colour: "pink" },
];

pub fn find_indicator(name: &str) -> Option<&'static Indicator> {
    let k = name.trim().to_lowercase().replace(['_', '-'], " ");
    INDICATORS.iter().find(|i| i.name == k)
}

/// Henderson-Hasselbalch: pH = pKa + log10([base] / [acid]).
pub fn henderson(pka: f64, base: f64, acid: f64) -> f64 {
    pka + (base / acid).log10()
}

/// Buffer concentrations after adding `added` mol/L of strong acid (positive) or strong base (negative): `(acid, base)`.
pub fn buffer_after(acid: f64, base: f64, added: f64) -> Option<(f64, f64)> {
    let (a, b) = (acid + added, base - added);
    if a > 0.0 && b > 0.0 {
        Some((a, b))
    } else {
        None
    }
}

/// pH of pure water after adding `added` mol/L of strong acid (positive) or strong base (negative), exact.
pub fn water_after(added: f64) -> f64 {
    if added >= 0.0 {
        ph_of(strong_acid_h(added))
    } else {
        14.0 - ph_of(strong_acid_h(-added))
    }
}

/// A salt of the solubility data set: g per 100 g of water at 0, 10, ... 100 degrees C (rounded textbook values).
pub struct Salt {
    pub name: &'static str,
    pub tex: &'static str,
    pub data: [f64; 11],
}

pub const SALTS: [Salt; 7] = [
    Salt { name: "KNO3", tex: "\\ce{KNO3}", data: [13.3, 20.9, 31.6, 45.8, 63.9, 85.5, 110.0, 138.0, 169.0, 202.0, 246.0] },
    Salt { name: "NaNO3", tex: "\\ce{NaNO3}", data: [73.0, 80.0, 88.0, 96.0, 104.0, 114.0, 124.0, 136.0, 148.0, 161.0, 175.0] },
    Salt { name: "NaCl", tex: "\\ce{NaCl}", data: [35.7, 35.8, 36.0, 36.3, 36.6, 37.0, 37.3, 37.8, 38.4, 39.0, 39.8] },
    Salt { name: "KCl", tex: "\\ce{KCl}", data: [28.0, 31.2, 34.0, 37.0, 40.0, 42.6, 45.5, 48.6, 51.1, 54.0, 56.7] },
    Salt { name: "NH4Cl", tex: "\\ce{NH4Cl}", data: [29.4, 33.3, 37.2, 41.4, 45.8, 50.4, 55.3, 60.2, 65.6, 71.3, 77.3] },
    Salt { name: "KClO3", tex: "\\ce{KClO3}", data: [3.3, 5.0, 7.3, 10.1, 13.9, 19.0, 24.5, 31.0, 38.5, 47.0, 56.3] },
    Salt { name: "Ce2(SO4)3", tex: "\\ce{Ce2(SO4)3}", data: [21.4, 14.4, 9.4, 6.3, 4.0, 3.0, 2.2, 1.8, 1.4, 1.2, 1.0] },
];

pub fn find_salt(name: &str) -> Option<&'static Salt> {
    let k = name.trim().to_lowercase();
    SALTS.iter().find(|s| s.name.to_lowercase() == k)
}

/// Solubility in g per 100 g of water at `t` degrees C (linear between the 10-degree points; 0 to 100 only).
pub fn solubility(s: &Salt, t: f64) -> f64 {
    let t = t.clamp(0.0, 100.0);
    let i = ((t / 10.0).floor() as usize).min(9);
    let f = (t - 10.0 * i as f64) / 10.0;
    s.data[i] * (1.0 - f) + s.data[i + 1] * f
}

/// Particles per formula unit of common solutes (van 't Hoff factor, complete dissociation).
pub fn van_t_hoff(name: &str) -> Option<f64> {
    const T: [(&str, f64); 15] = [
        ("NaCl", 2.0),
        ("KCl", 2.0),
        ("KNO3", 2.0),
        ("NaOH", 2.0),
        ("CaCl2", 3.0),
        ("MgCl2", 3.0),
        ("Na2SO4", 3.0),
        ("K2SO4", 3.0),
        ("AlCl3", 4.0),
        ("Al2(SO4)3", 5.0),
        ("C6H12O6", 1.0),
        ("C12H22O11", 1.0),
        ("CO(NH2)2", 1.0),
        ("glucose", 1.0),
        ("urea", 1.0),
    ];
    let k = name.trim().to_lowercase();
    T.iter().find(|x| x.0.to_lowercase() == k).map(|x| x.1)
}

/// Boiling-point elevation or freezing-point depression: delta T = i K m.
pub fn delta_t(i: f64, k: f64, m: f64) -> f64 {
    i * k * m
}

/// Osmotic pressure in atm: pi = i M R T.
pub fn osmotic_atm(i: f64, molarity: f64, t_k: f64) -> f64 {
    i * molarity * R_ATM * t_k
}

/// Vapour pressure of water in atm at `t_c` (Clausius-Clapeyron from the normal boiling point, dH 40.66 kJ/mol).
pub fn vapour_atm(t_c: f64) -> f64 {
    (-40_660.0 / crate::chemistry::react::R * (1.0 / (t_c + 273.15) - 1.0 / 373.15)).exp()
}

/// A sparingly soluble salt `M_m X_n`: formula, the two ions as \ce text, their counts and Ksp at 25 degrees C.
pub struct KspSalt {
    pub name: &'static str,
    pub cation: &'static str,
    pub anion: &'static str,
    pub m: u32,
    pub n: u32,
    pub ksp: f64,
}

pub const KSP_SALTS: [KspSalt; 10] = [
    KspSalt { name: "AgCl", cation: "Ag+", anion: "Cl-", m: 1, n: 1, ksp: 1.8e-10 },
    KspSalt { name: "AgBr", cation: "Ag+", anion: "Br-", m: 1, n: 1, ksp: 5.0e-13 },
    KspSalt { name: "AgI", cation: "Ag+", anion: "I-", m: 1, n: 1, ksp: 8.5e-17 },
    KspSalt { name: "BaSO4", cation: "Ba^2+", anion: "SO4^2-", m: 1, n: 1, ksp: 1.1e-10 },
    KspSalt { name: "CaCO3", cation: "Ca^2+", anion: "CO3^2-", m: 1, n: 1, ksp: 3.4e-9 },
    KspSalt { name: "PbSO4", cation: "Pb^2+", anion: "SO4^2-", m: 1, n: 1, ksp: 1.6e-8 },
    KspSalt { name: "CaF2", cation: "Ca^2+", anion: "F-", m: 1, n: 2, ksp: 3.9e-11 },
    KspSalt { name: "PbI2", cation: "Pb^2+", anion: "I-", m: 1, n: 2, ksp: 8.5e-9 },
    KspSalt { name: "Mg(OH)2", cation: "Mg^2+", anion: "OH-", m: 1, n: 2, ksp: 5.6e-12 },
    KspSalt { name: "Ag2CrO4", cation: "Ag+", anion: "CrO4^2-", m: 2, n: 1, ksp: 1.1e-12 },
];

pub fn find_ksp_salt(name: &str) -> Option<&'static KspSalt> {
    let k = name.trim().to_lowercase();
    KSP_SALTS.iter().find(|s| s.name.to_lowercase() == k)
}

/// Molar solubility of `M_m X_n` in pure water: s = (Ksp / (m^m n^n))^(1 / (m + n)).
pub fn ksp_solubility(ksp: f64, m: u32, n: u32) -> f64 {
    (ksp / ((m as f64).powi(m as i32) * (n as f64).powi(n as i32))).powf(1.0 / (m + n) as f64)
}

/// Molar solubility when the solution already holds `cat` mol/L of the cation or `an` mol/L of the anion: solves
/// Ksp = (m s + cat)^m (n s + an)^n exactly.
pub fn ksp_common(ksp: f64, m: u32, n: u32, cat: f64, an: f64) -> f64 {
    root_log(|s| m as f64 * (m as f64 * s + cat).ln() + n as f64 * (n as f64 * s + an).ln() - ksp.ln(), 1e-40, 100.0)
}

/// Ion product Q = [cation]^m [anion]^n.
pub fn ion_product(cat: f64, an: f64, m: u32, n: u32) -> f64 {
    cat.powi(m as i32) * an.powi(n as i32)
}
