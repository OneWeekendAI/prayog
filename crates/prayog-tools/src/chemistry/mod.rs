//! Chemistry data and maths for the `chemistry` toolset: the 118 elements (`elements`), electron configurations of atoms
//! and ions (`config`) and the periodic-table geometry. Pure functions, no scene access.
pub mod bonding;
pub mod config;
pub mod electro;
pub mod elements;
pub mod lattice;
pub mod molecule;
pub mod orbital;
pub mod organic;
pub mod phase;
pub mod react;
pub mod solution;
pub mod spectra;

pub use elements::ELEMENTS;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    AlkaliMetal,
    AlkalineEarth,
    TransitionMetal,
    PostTransition,
    Metalloid,
    Nonmetal,
    Halogen,
    NobleGas,
    Lanthanide,
    Actinide,
}

impl Category {
    pub const ALL: [Category; 10] = [
        Category::AlkaliMetal,
        Category::AlkalineEarth,
        Category::TransitionMetal,
        Category::PostTransition,
        Category::Metalloid,
        Category::Nonmetal,
        Category::Halogen,
        Category::NobleGas,
        Category::Lanthanide,
        Category::Actinide,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Category::AlkaliMetal => "Alkali metal",
            Category::AlkalineEarth => "Alkaline earth",
            Category::TransitionMetal => "Transition metal",
            Category::PostTransition => "Post-transition",
            Category::Metalloid => "Metalloid",
            Category::Nonmetal => "Nonmetal",
            Category::Halogen => "Halogen",
            Category::NobleGas => "Noble gas",
            Category::Lanthanide => "Lanthanide",
            Category::Actinide => "Actinide",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Element {
    pub z: u8,
    pub symbol: &'static str,
    pub name: &'static str,
    /// Standard atomic weight in u.
    pub weight: f64,
    /// IUPAC group 1 to 18; `None` for the f-block rows (La-Yb, Ac-No).
    pub group: Option<u8>,
    pub period: u8,
    /// `'s'`, `'p'`, `'d'` or `'f'`.
    pub block: char,
    pub category: Category,
    /// Ground-state occupancies in filling order, e.g. `"1s2 2s2 2p6"`.
    pub config: &'static str,
    /// Pauling electronegativity.
    pub en: Option<f64>,
    /// Van der Waals radius in pm.
    pub radius_pm: Option<f64>,
    /// First ionisation energy in kJ/mol.
    pub ie_kj: Option<f64>,
}

pub fn element(z: u32) -> Option<&'static Element> {
    ELEMENTS.get((z as usize).checked_sub(1)?)
}

/// Find an element by symbol, name (any case) or atomic number written as text.
pub fn find(q: &str) -> Option<&'static Element> {
    let q = q.trim();
    if let Ok(z) = q.parse::<u32>() {
        return element(z);
    }
    ELEMENTS.iter().find(|e| e.symbol.eq_ignore_ascii_case(q) || e.name.eq_ignore_ascii_case(q))
}

/// The properties a trend can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prop {
    Radius,
    Ie,
    En,
    Mass,
}

impl Prop {
    pub fn parse(s: &str) -> Option<Prop> {
        match s.to_lowercase().as_str() {
            "radius" => Some(Prop::Radius),
            "ie" => Some(Prop::Ie),
            "en" => Some(Prop::En),
            "mass" => Some(Prop::Mass),
            _ => None,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Prop::Radius => "van der Waals radius",
            Prop::Ie => "first ionisation energy",
            Prop::En => "electronegativity (Pauling)",
            Prop::Mass => "atomic weight",
        }
    }
    pub fn unit(self) -> &'static str {
        match self {
            Prop::Radius => "pm",
            Prop::Ie => "kJ/mol",
            Prop::En => "",
            Prop::Mass => "u",
        }
    }
    pub fn value(self, e: &Element) -> Option<f64> {
        match self {
            Prop::Radius => e.radius_pm,
            Prop::Ie => e.ie_kj,
            Prop::En => e.en,
            Prop::Mass => Some(e.weight),
        }
    }
    /// The value as it is written in a table cell.
    pub fn show(self, v: f64) -> String {
        match self {
            Prop::Radius | Prop::Ie => format!("{v:.0}"),
            Prop::En => format!("{v:.2}"),
            Prop::Mass => {
                if v >= 100.0 {
                    format!("{v:.0}")
                } else if v >= 10.0 {
                    format!("{v:.1}")
                } else {
                    format!("{v:.2}")
                }
            }
        }
    }
    /// Smallest and largest value over all elements.
    pub fn range(self) -> (f64, f64) {
        ELEMENTS.iter().filter_map(|e| self.value(e)).fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)))
    }
}

/// Position of an element in the 18-column table: `(column 1..=18, row 1..=9)`. Rows 1-7 are the periods; the f-block
/// sits below them in row 8 (La-Yb) and row 9 (Ac-No), under columns 3 to 16. Group 3 holds Sc, Y, Lu and Lr (IUPAC 2021).
pub fn table_pos(e: &Element) -> (u8, u8) {
    match e.group {
        Some(g) => (g, e.period),
        None => {
            let first = if e.period == 6 { 57 } else { 89 };
            (3 + (e.z - first), e.period + 2)
        }
    }
}
