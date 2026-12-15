//! Spectra for `chem_spectra`: hydrogen lines from the Rydberg formula, emission lines of He, Na and Hg, wavelength to colour,
//! infrared bands, mass-spectrum peaks with isotope patterns and 1H NMR signals with n + 1 splitting. Pure functions.

/// Rydberg constant of hydrogen (reduced-mass corrected) in 1/m.
pub const R_H: f64 = 1.096_775_83e7;

/// Vacuum wavelength in nm of the line n2 -> n1 of hydrogen.
pub fn h_vacuum_nm(n1: u32, n2: u32) -> f64 {
    1e9 / (R_H * (1.0 / (n1 * n1) as f64 - 1.0 / (n2 * n2) as f64))
}

/// Wavelength in standard air (nm) from the vacuum value (Edlen's refractive index): the convention of line tables.
pub fn to_air_nm(vac: f64) -> f64 {
    if vac < 200.0 {
        return vac;
    }
    let s2 = (1e3 / vac).powi(2);
    let n = 1.0 + 8.34254e-5 + 2.406147e-2 / (130.0 - s2) + 1.5998e-4 / (38.9 - s2);
    vac / n
}

/// Balmer line n -> 2 in air (nm).
pub fn balmer_air_nm(n: u32) -> f64 {
    to_air_nm(h_vacuum_nm(2, n))
}

/// Approximate display colour of a wavelength in nm (`#rrggbb`).
pub fn wavelength_rgb(nm: f64) -> String {
    let (r, g, b) = match nm {
        w if w < 380.0 => (0.4, 0.0, 0.6),
        w if w < 440.0 => ((440.0 - w) / 60.0, 0.0, 1.0),
        w if w < 490.0 => (0.0, (w - 440.0) / 50.0, 1.0),
        w if w < 510.0 => (0.0, 1.0, (510.0 - w) / 20.0),
        w if w < 580.0 => ((w - 510.0) / 70.0, 1.0, 0.0),
        w if w < 645.0 => (1.0, (645.0 - w) / 65.0, 0.0),
        w if w <= 750.0 => (1.0, 0.0, 0.0),
        _ => (0.5, 0.0, 0.0),
    };
    let f = if nm < 420.0 {
        0.35 + 0.65 * (nm - 380.0).max(0.0) / 40.0
    } else if nm > 700.0 {
        0.35 + 0.65 * (750.0 - nm).max(0.0) / 50.0
    } else {
        1.0
    };
    let c = |x: f64| ((x * f).powf(0.8) * 255.0).round().clamp(0.0, 255.0) as u8;
    format!("#{:02x}{:02x}{:02x}", c(r), c(g), c(b))
}

/// Visible emission lines (air wavelengths in nm) of the elements shown.
pub fn emission_lines(sym: &str) -> Option<Vec<f64>> {
    match sym {
        "H" => Some((3..=7).map(balmer_air_nm).collect()),
        "He" => Some(vec![447.1, 471.3, 492.2, 501.6, 587.6, 667.8]),
        "Na" => Some(vec![498.3, 568.8, 589.0, 589.6, 615.4]),
        "Hg" => Some(vec![404.7, 435.8, 546.1, 577.0, 579.1]),
        _ => None,
    }
}

// ------------------------------------------------------------------ infrared

/// An infrared band: bond, wavenumber range (1/cm), centre, depth in percent transmittance, and whether it is broad.
#[derive(Debug, Clone, Copy)]
pub struct Band {
    pub bond: &'static str,
    pub lo: f64,
    pub hi: f64,
    pub centre: f64,
    pub depth: f64,
    pub broad: bool,
}

pub struct IrMol {
    pub key: &'static str,
    pub name: &'static str,
    pub tex: &'static str,
    pub bands: &'static [Band],
}

const fn b(bond: &'static str, lo: f64, hi: f64, centre: f64, depth: f64, broad: bool) -> Band {
    Band { bond, lo, hi, centre, depth, broad }
}

pub static IR: [IrMol; 4] = [
    IrMol { key: "ethanol", name: "ethanol", tex: "\\ce{CH3CH2OH}", bands: &[b("O-H", 3200.0, 3550.0, 3350.0, 65.0, true), b("C-H", 2850.0, 3000.0, 2950.0, 40.0, false), b("C-O", 1000.0, 1300.0, 1050.0, 60.0, false)] },
    IrMol { key: "ethanoic acid", name: "ethanoic acid", tex: "\\ce{CH3COOH}", bands: &[b("O-H", 2500.0, 3300.0, 2900.0, 70.0, true), b("C-H", 2850.0, 3000.0, 2980.0, 20.0, false), b("C=O", 1680.0, 1750.0, 1710.0, 75.0, false), b("C-O", 1000.0, 1300.0, 1280.0, 50.0, false)] },
    IrMol { key: "propanone", name: "propanone", tex: "\\ce{CH3COCH3}", bands: &[b("C-H", 2850.0, 3000.0, 2970.0, 30.0, false), b("C=O", 1680.0, 1750.0, 1715.0, 80.0, false), b("C-H", 1350.0, 1470.0, 1360.0, 35.0, false)] },
    IrMol { key: "ethylamine", name: "ethylamine", tex: "\\ce{CH3CH2NH2}", bands: &[b("N-H", 3300.0, 3500.0, 3370.0, 35.0, false), b("N-H", 3300.0, 3500.0, 3290.0, 30.0, false), b("C-H", 2850.0, 3000.0, 2960.0, 45.0, false), b("C-N", 1020.0, 1220.0, 1070.0, 40.0, false)] },
];

pub fn ir(s: &str) -> Option<&'static IrMol> {
    let k = s.trim().to_lowercase();
    IR.iter().find(|m| m.key == k || m.key.replace(' ', "") == k.replace(' ', "") || (k == "acetone" && m.key == "propanone") || (k == "acetic acid" && m.key == "ethanoic acid"))
}

/// Transmittance in percent at wavenumber `nu`: a baseline of 96 with a Lorentzian dip per band.
pub fn transmittance(m: &IrMol, nu: f64) -> f64 {
    let mut t = 96.0;
    for bd in m.bands {
        let w = if bd.broad { (bd.hi - bd.lo) / 3.0 } else { (bd.hi - bd.lo).min(160.0) / 6.0 + 4.0 };
        let x = (nu - bd.centre) / w;
        t -= bd.depth / (1.0 + x * x);
    }
    t.max(2.0)
}

// ------------------------------------------------------------------ mass spectra

pub struct Peak {
    pub mz: u32,
    pub rel: f64,
    pub label: &'static str,
}

pub struct MsMol {
    pub key: &'static str,
    pub name: &'static str,
    pub tex: &'static str,
    pub m: u32,
    pub n_c: u32,
    pub n_h: u32,
    pub peaks: &'static [Peak],
}

const fn pk(mz: u32, rel: f64, label: &'static str) -> Peak {
    Peak { mz, rel, label }
}

/// Natural abundances of 35Cl and 37Cl in percent.
pub const CL35: f64 = 75.78;
pub const CL37: f64 = 24.22;

pub static MS: [MsMol; 3] = [
    MsMol { key: "ethanol", name: "ethanol", tex: "\\ce{CH3CH2OH}", m: 46, n_c: 2, n_h: 6, peaks: &[pk(15, 6.0, "CH3+"), pk(27, 22.0, "C2H3+"), pk(29, 24.0, "C2H5+"), pk(31, 100.0, "CH2OH+"), pk(45, 52.0, "M-H"), pk(46, 22.0, "M+")] },
    MsMol { key: "propanone", name: "propanone", tex: "\\ce{CH3COCH3}", m: 58, n_c: 3, n_h: 6, peaks: &[pk(15, 24.0, "CH3+"), pk(42, 5.0, "C2H2O+"), pk(43, 100.0, "CH3CO+"), pk(58, 28.0, "M+")] },
    MsMol { key: "chloromethane", name: "chloromethane", tex: "\\ce{CH3Cl}", m: 50, n_c: 1, n_h: 3, peaks: &[pk(15, 80.0, "CH3+"), pk(35, 8.0, "35Cl+"), pk(37, 2.6, "37Cl+"), pk(50, 100.0, "M+ (35Cl)"), pk(52, 100.0 * CL37 / CL35, "M+2 (37Cl)")] },
];

pub fn ms(s: &str) -> Option<&'static MsMol> {
    let k = s.trim().to_lowercase();
    MS.iter().find(|m| m.key == k || (k == "acetone" && m.key == "propanone") || (k == "methyl chloride" && m.key == "chloromethane"))
}

impl MsMol {
    /// Height of the M+1 peak (13C and 2H) as a percentage of the M peak.
    pub fn m1_percent(&self) -> f64 {
        self.n_c as f64 * 1.08 + self.n_h as f64 * 0.0115
    }
    /// All peaks with the computed M+1 added (relative heights, base peak 100).
    pub fn all_peaks(&self) -> Vec<(u32, f64, String)> {
        let mut v: Vec<(u32, f64, String)> = self.peaks.iter().map(|p| (p.mz, p.rel, p.label.to_string())).collect();
        let mh = self.peaks.iter().find(|p| p.mz == self.m).map(|p| p.rel).unwrap_or(100.0);
        v.push((self.m + 1, mh * self.m1_percent() / 100.0, "M+1 (13C)".into()));
        v.sort_by_key(|p| p.0);
        v
    }
}

// ------------------------------------------------------------------ proton NMR

pub struct Signal {
    pub shift: f64,
    pub group: &'static str,
    /// Protons on the neighbouring carbons (n in the n + 1 rule).
    pub neighbours: u32,
    pub protons: u32,
}

pub struct NmrMol {
    pub key: &'static str,
    pub name: &'static str,
    pub tex: &'static str,
    pub signals: &'static [Signal],
}

const fn sg(shift: f64, group: &'static str, neighbours: u32, protons: u32) -> Signal {
    Signal { shift, group, neighbours, protons }
}

pub static NMR: [NmrMol; 3] = [
    NmrMol { key: "ethanol", name: "ethanol", tex: "\\ce{CH3CH2OH}", signals: &[sg(1.2, "CH3", 2, 3), sg(2.6, "OH", 0, 1), sg(3.7, "CH2", 3, 2)] },
    NmrMol { key: "ethyl ethanoate", name: "ethyl ethanoate", tex: "\\ce{CH3COOCH2CH3}", signals: &[sg(1.25, "CH3 (ethyl)", 2, 3), sg(2.05, "CH3CO", 0, 3), sg(4.12, "OCH2", 3, 2)] },
    NmrMol { key: "propanone", name: "propanone", tex: "\\ce{CH3COCH3}", signals: &[sg(2.1, "2 x CH3", 0, 6)] },
];

pub fn nmr(s: &str) -> Option<&'static NmrMol> {
    let k = s.trim().to_lowercase();
    NMR.iter().find(|m| m.key == k || (k == "acetone" && m.key == "propanone") || (k == "ethyl acetate" && m.key == "ethyl ethanoate"))
}

pub fn multiplicity(n: u32) -> &'static str {
    match n {
        0 => "singlet",
        1 => "doublet",
        2 => "triplet",
        3 => "quartet",
        4 => "quintet",
        _ => "multiplet",
    }
}

/// Binomial line intensities of an n + 1 multiplet (Pascal's triangle row n).
pub fn pascal(n: u32) -> Vec<u32> {
    let mut row = vec![1u32];
    for _ in 0..n {
        let mut next = vec![1u32];
        next.extend(row.windows(2).map(|w| w[0] + w[1]));
        next.push(1);
        row = next;
    }
    row
}
