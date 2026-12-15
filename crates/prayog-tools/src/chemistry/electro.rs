//! Electrochemistry for P5: standard reduction potentials, E°cell, the Nernst equation, equilibrium constants, free energy,
//! Faraday's laws and the products of electrolysis. Pure functions, no scene access.

/// Faraday constant in C/mol.
pub const F: f64 = 96_485.332_12;
/// Gas constant in J/(mol K).
pub const R: f64 = 8.314_462_618;
/// Molar volume of an ideal gas at 25 °C and 1 atm, in L/mol.
pub const VM_25C: f64 = 24.465;

/// A redox couple `ox + n e- -> red` with its standard reduction potential at 25 °C, 1 M and 1 atm.
pub struct Couple {
    pub key: &'static str,
    pub name: &'static str,
    /// Left side of the reduction half-equation, `\ce` source: `Zn^2+ + 2e-`.
    pub ox_side: &'static str,
    /// Right side of the reduction half-equation: `Zn(s)`.
    pub red_side: &'static str,
    pub n: u32,
    pub e0: f64,
    /// Aqueous ions of the oxidised form in the half-equation (0 for a solid or gas) and of the reduced form.
    pub ox_aq: u32,
    pub red_aq: u32,
    /// The electrode: the metal itself, or `Pt` (inert) for gases and ion-ion couples.
    pub electrode: &'static str,
    /// Salt in solution (a label), rod colour and solution colour.
    pub salt: &'static str,
    pub rod: &'static str,
    pub soln: &'static str,
    /// Oxidised ion as plain text (`Zn2+`) for matching names.
    pub ion: &'static str,
    /// The metal reacts with water: the textbook value is a thought experiment.
    pub reactive: bool,
}

macro_rules! couple {
    ($key:expr, $name:expr, $ox:expr, $red:expr, $n:expr, $e0:expr, $oa:expr, $ra:expr, $el:expr, $salt:expr, $rod:expr, $soln:expr, $ion:expr, $re:expr) => {
        Couple { key: $key, name: $name, ox_side: $ox, red_side: $red, n: $n, e0: $e0, ox_aq: $oa, red_aq: $ra, electrode: $el, salt: $salt, rod: $rod, soln: $soln, ion: $ion, reactive: $re }
    };
}

const PALE: &str = "#3b5878";
const SILVER: &str = "#cfd8dc";

/// Standard reduction potentials in volts (CRC values, rounded to 0.01 V), lowest first.
pub const COUPLES: [Couple; 20] = [
    couple!("Li", "lithium", "Li+ + e-", "Li(s)", 1, -3.04, 1, 0, "Li", "LiCl", SILVER, PALE, "Li+", true),
    couple!("K", "potassium", "K+ + e-", "K(s)", 1, -2.93, 1, 0, "K", "KCl", SILVER, PALE, "K+", true),
    couple!("Ca", "calcium", "Ca^2+ + 2e-", "Ca(s)", 2, -2.87, 1, 0, "Ca", "CaCl2", SILVER, PALE, "Ca2+", true),
    couple!("Na", "sodium", "Na+ + e-", "Na(s)", 1, -2.71, 1, 0, "Na", "NaCl", SILVER, PALE, "Na+", true),
    couple!("Mg", "magnesium", "Mg^2+ + 2e-", "Mg(s)", 2, -2.37, 1, 0, "Mg", "MgSO4", SILVER, PALE, "Mg2+", false),
    couple!("Al", "aluminium", "Al^3+ + 3e-", "Al(s)", 3, -1.66, 1, 0, "Al", "Al2(SO4)3", SILVER, PALE, "Al3+", false),
    couple!("Zn", "zinc", "Zn^2+ + 2e-", "Zn(s)", 2, -0.76, 1, 0, "Zn", "ZnSO4", "#b0bec5", PALE, "Zn2+", false),
    couple!("Fe", "iron", "Fe^2+ + 2e-", "Fe(s)", 2, -0.44, 1, 0, "Fe", "FeSO4", "#78909c", "#4f7a4a", "Fe2+", false),
    couple!("Ni", "nickel", "Ni^2+ + 2e-", "Ni(s)", 2, -0.26, 1, 0, "Ni", "NiSO4", "#90a4ae", "#2e7d57", "Ni2+", false),
    couple!("Sn", "tin", "Sn^2+ + 2e-", "Sn(s)", 2, -0.14, 1, 0, "Sn", "SnSO4", SILVER, PALE, "Sn2+", false),
    couple!("Pb", "lead", "Pb^2+ + 2e-", "Pb(s)", 2, -0.13, 1, 0, "Pb", "Pb(NO3)2", "#607d8b", PALE, "Pb2+", false),
    couple!("H2", "hydrogen", "2H+ + 2e-", "H2(g)", 2, 0.0, 2, 0, "Pt", "HCl", "#455a64", PALE, "H+", false),
    couple!("Cu", "copper", "Cu^2+ + 2e-", "Cu(s)", 2, 0.34, 1, 0, "Cu", "CuSO4", "#d2691e", "#1e6fc0", "Cu2+", false),
    couple!("I2", "iodine", "I2(s) + 2e-", "2I-", 2, 0.54, 0, 2, "Pt", "KI", "#455a64", "#6a4a8a", "I-", false),
    couple!("Fe3", "iron(III)", "Fe^3+ + e-", "Fe^2+", 1, 0.77, 1, 1, "Pt", "FeCl3", "#455a64", "#b08a2e", "Fe3+", false),
    couple!("Ag", "silver", "Ag+ + e-", "Ag(s)", 1, 0.80, 1, 0, "Ag", "AgNO3", "#e0e0e0", PALE, "Ag+", false),
    couple!("Br2", "bromine", "Br2(l) + 2e-", "2Br-", 2, 1.07, 0, 2, "Pt", "KBr", "#455a64", "#a85a2a", "Br-", false),
    couple!("Cl2", "chlorine", "Cl2(g) + 2e-", "2Cl-", 2, 1.36, 0, 2, "Pt", "KCl", "#455a64", PALE, "Cl-", false),
    couple!("Au", "gold", "Au^3+ + 3e-", "Au(s)", 3, 1.50, 1, 0, "Au", "AuCl3", "#ffd54f", "#b8a030", "Au3+", false),
    couple!("F2", "fluorine", "F2(g) + 2e-", "2F-", 2, 2.87, 0, 2, "Pt", "KF", "#455a64", PALE, "F-", false),
];

/// Find a couple by key (`Zn`), element name (`zinc`) or ion (`Zn2+`, `Fe3+`, `H+`, `Cl-`), any case.
pub fn find(q: &str) -> Option<&'static Couple> {
    let q = q.trim().replace(['^', '{', '}'], "");
    let q = q.split('/').next().unwrap_or("").trim().to_string();
    COUPLES.iter().find(|c| c.key.eq_ignore_ascii_case(&q) || c.name.eq_ignore_ascii_case(&q) || c.ion.eq_ignore_ascii_case(&q))
}

pub fn names() -> String {
    COUPLES.iter().map(|c| c.key).collect::<Vec<_>>().join(", ")
}

/// E°cell = E°cathode - E°anode.
pub fn e_cell(cathode: &Couple, anode: &Couple) -> f64 {
    cathode.e0 - anode.e0
}

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

/// Electrons transferred in the balanced cell reaction: the least common multiple of the two half-cell electron counts.
pub fn n_total(cathode: &Couple, anode: &Couple) -> u32 {
    cathode.n / gcd(cathode.n, anode.n) * anode.n
}

/// ΔG = -nFE in kJ/mol of reaction.
pub fn delta_g_kj(n: u32, e: f64) -> f64 {
    -(n as f64) * F * e / 1000.0
}

/// RT/(nF) in volts.
pub fn rt_nf(n: u32, t: f64) -> f64 {
    R * t / (n as f64 * F)
}

/// E = E° - (RT/nF) ln Q.
pub fn nernst(e0: f64, n: u32, t: f64, q: f64) -> f64 {
    e0 - rt_nf(n, t) * q.ln()
}

/// log10 K = nFE°/(RT ln 10).
pub fn log10_k(n: u32, e0: f64, t: f64) -> f64 {
    n as f64 * F * e0 / (R * t * std::f64::consts::LN_10)
}

/// Reaction quotient of the cell reaction for `m_cath` and `m_an` mol/L of the aqueous species of each half-cell (solids and
/// gases have activity 1): products over reactants, each raised to its coefficient in the reaction balanced for `n` electrons.
pub fn quotient(cathode: &Couple, anode: &Couple, m_cath: f64, m_an: f64) -> f64 {
    let n = n_total(cathode, anode) as f64;
    let (kc, ka) = (n / cathode.n as f64, n / anode.n as f64);
    // cathode: ox -> red (red is a product); anode: red -> ox (ox is a product)
    m_cath.powf(kc * cathode.red_aq as f64) * m_an.powf(ka * anode.ox_aq as f64) / (m_cath.powf(kc * cathode.ox_aq as f64) * m_an.powf(ka * anode.red_aq as f64))
}

/// EMF of a concentration cell (same couple both sides): E = (RT/nF) ln(c_cathode / c_anode); the cathode is the more concentrated.
pub fn concentration_emf(n: u32, t: f64, c_cathode: f64, c_anode: f64) -> f64 {
    rt_nf(n, t) * (c_cathode / c_anode).ln()
}

/// Charge in C from a current in A and a time in s.
pub fn charge(i: f64, t: f64) -> f64 {
    i * t
}

/// Faraday's first law: m = (Q/F)(M/n), in g.
pub fn faraday_mass(q: f64, molar_mass: f64, n: f64) -> f64 {
    q / F * molar_mass / n
}

/// One product of an electrode in electrolysis.
pub struct Product {
    /// Formula as written in the readouts (`Cu`, `Cl2`).
    pub formula: &'static str,
    /// Electrons exchanged per formula unit formed.
    pub n: f64,
    pub gas: bool,
    /// The half-equation, `\ce` source.
    pub half: String,
    pub what: &'static str,
}

pub struct Electrolyte {
    pub formula: &'static str,
    /// `\ce` source of the salt.
    pub tex: &'static str,
    /// Metal cation (a key of `COUPLES`, or `H2` for an acid) and its charge.
    pub cation: &'static str,
    /// Anion kind: `Cl`, `Br`, `I`, `SO4`, `NO3`, `OH`, `O`.
    pub anion: &'static str,
}

pub const ELECTROLYTES: [Electrolyte; 12] = [
    Electrolyte { formula: "NaCl", tex: "NaCl", cation: "Na", anion: "Cl" },
    Electrolyte { formula: "KBr", tex: "KBr", cation: "K", anion: "Br" },
    Electrolyte { formula: "KI", tex: "KI", cation: "K", anion: "I" },
    Electrolyte { formula: "MgCl2", tex: "MgCl2", cation: "Mg", anion: "Cl" },
    Electrolyte { formula: "PbBr2", tex: "PbBr2", cation: "Pb", anion: "Br" },
    Electrolyte { formula: "CuCl2", tex: "CuCl2", cation: "Cu", anion: "Cl" },
    Electrolyte { formula: "CuSO4", tex: "CuSO4", cation: "Cu", anion: "SO4" },
    Electrolyte { formula: "AgNO3", tex: "AgNO3", cation: "Ag", anion: "NO3" },
    Electrolyte { formula: "ZnSO4", tex: "ZnSO4", cation: "Zn", anion: "SO4" },
    Electrolyte { formula: "Na2SO4", tex: "Na2SO4", cation: "Na", anion: "SO4" },
    Electrolyte { formula: "H2SO4", tex: "H2SO4", cation: "H2", anion: "SO4" },
    Electrolyte { formula: "Al2O3", tex: "Al2O3", cation: "Al", anion: "O" },
];

pub fn find_electrolyte(q: &str) -> Option<&'static Electrolyte> {
    ELECTROLYTES.iter().find(|e| e.formula.eq_ignore_ascii_case(q.trim()))
}

pub fn electrolyte_names() -> String {
    ELECTROLYTES.iter().map(|e| e.formula).collect::<Vec<_>>().join(", ")
}

/// Standard potential of water reduced in base, 2 H2O + 2 e- -> H2 + 2 OH-, at pH 14.
pub const E_WATER_RED: f64 = -0.83;

/// What forms at each electrode `(cathode, anode)`. Molten: the ions themselves are discharged. Aqueous: a cation more
/// difficult to reduce than water (E° below -0.83 V) leaves H2 instead, and a halide is oxidised in preference to water
/// (overpotential) while any other anion leaves O2.
pub fn electrolysis(e: &Electrolyte, molten: bool) -> Result<(Product, Product), String> {
    let couple = find(e.cation).ok_or("unknown cation")?;
    if molten && !["Cl", "Br", "O"].contains(&e.anion) {
        return Err(format!("{} decomposes before it melts: electrolyse it in water", e.formula));
    }
    if !molten && e.anion == "O" {
        return Err(format!("{} does not dissolve in water: use `molten`", e.formula));
    }
    let h2 = |half: &str| Product { formula: "H2", n: 2.0, gas: true, half: half.into(), what: "hydrogen gas" };
    let cat = if couple.key == "H2" {
        h2("2H+ + 2e- -> H2(g)")
    } else if molten || couple.e0 > E_WATER_RED {
        let state = if molten && couple.e0 < 0.0 { "l" } else { "s" };
        Product { formula: couple.key, n: couple.n as f64, gas: false, half: format!("{} -> {}({state})", couple.ox_side, couple.key), what: "metal" }
    } else {
        h2("2H2O(l) + 2e- -> H2(g) + 2OH-(aq)")
    };
    let an = match e.anion {
        "Cl" => Product { formula: "Cl2", n: 2.0, gas: true, half: "2Cl- -> Cl2(g) + 2e-".into(), what: "chlorine gas" },
        "Br" => Product { formula: "Br2", n: 2.0, gas: false, half: if molten { "2Br- -> Br2(g) + 2e-".into() } else { "2Br- -> Br2(aq) + 2e-".into() }, what: "bromine" },
        "I" => Product { formula: "I2", n: 2.0, gas: false, half: "2I- -> I2(s) + 2e-".into(), what: "iodine" },
        "O" => Product { formula: "O2", n: 4.0, gas: true, half: "2O^2- -> O2(g) + 4e-".into(), what: "oxygen gas" },
        _ => Product { formula: "O2", n: 4.0, gas: true, half: "2H2O(l) -> O2(g) + 4H+ + 4e-".into(), what: "oxygen gas" },
    };
    Ok((cat, an))
}

/// The oxidised side of a half-equation without its electrons: `Zn^2+ + 2e-` gives `Zn^2+`.
pub fn ox_species(c: &Couple) -> &'static str {
    c.ox_side.rsplit_once(" + ").map(|x| x.0).unwrap_or(c.ox_side)
}

/// `term` multiplied by `k`: `2H+` x 2 is `4H+`, `Zn^2+` x 1 stays, `Zn^2+` x 2 is `2Zn^2+`.
pub fn mul(term: &str, k: u32) -> String {
    let digits: String = term.chars().take_while(|d| d.is_ascii_digit()).collect();
    let d: u32 = digits.parse().unwrap_or(1);
    let rest = &term[digits.len()..];
    if d * k == 1 {
        rest.to_string()
    } else {
        format!("{}{rest}", d * k)
    }
}

/// The half-equation as it runs in the cell: a reduction at the cathode, an oxidation at the anode.
pub fn half_equation(c: &Couple, anode: bool) -> String {
    if anode {
        format!("{} -> {} + {}e-", c.red_side, ox_species(c), if c.n == 1 { String::new() } else { c.n.to_string() })
    } else {
        format!("{} -> {}", c.ox_side, c.red_side)
    }
}

/// The balanced cell reaction, electrons cancelled.
pub fn overall_equation(cathode: &Couple, anode: &Couple) -> String {
    let n = n_total(cathode, anode);
    let (kc, ka) = (n / cathode.n, n / anode.n);
    format!("{} + {} -> {} + {}", mul(ox_species(cathode), kc), mul(anode.red_side, ka), mul(cathode.red_side, kc), mul(ox_species(anode), ka))
}

/// Moles of product formed by charge `q` (C): q / (F n).
pub fn moles_of(p: &Product, q: f64) -> f64 {
    q / (F * p.n)
}

/// Gas volume in L at 25 °C and 1 atm for `mol` moles.
pub fn gas_volume_l(mol: f64) -> f64 {
    mol * VM_25C
}
