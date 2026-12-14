//! Chemistry toolset: `chem_mechanism`. Eight reaction mechanisms drawn with skeletal and structural formulas and curved
//! electron-pushing arrows: `sn2`, `sn1`, `e1`, `e2`, `electrophilic_addition`, `nucleophilic_addition`, `esterification` and
//! `radical_substitution`. Arrows are smooth Bezier curves that start on a lone pair, a single electron or the middle of a bond and
//! end on an atom or the middle of a bond (existing, or the dashed one that is about to form); a pair of electrons has a full
//! double-barbed head, a single electron a fish-hook (half) head. The Markovnikov product comes from `crate::chemistry::organic`.
use super::chem_card::*;
use super::chem_molecule::{ell, Pen};
use super::chem_plot::*;
use super::chem_skel::*;
use super::physics_gauss::{fin, Card};
use crate::chemistry::organic as og;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::session::Session;
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("chem_mechanism", "chemistry", 2, "Reaction mechanisms with curved-arrow electron pushing, `mode` sn2 | sn1 | e1 | e2 | electrophilic_addition | nucleophilic_addition | esterification | radical_substitution. `sn2` (default): HO- + CH3Br, backside attack, the five-coordinate transition state in brackets with a double-dagger, inversion of configuration (2 arrows, 1 step). `sn1`: tertiary bromoalkane, step 1 the leaving group departs (1 arrow) to a planar carbocation, step 2 the nucleophile attacks from either face (1 arrow): a racemic mixture of two mirror-image products. `e1`: carbocation then base removes a beta hydrogen (1 + 2 arrows). `e2`: one step, base, C-H, C-C and C-Br arrows (3), H and Br anti-periplanar. `electrophilic_addition`: HBr + `alkene` ethene (default) or propene: step 1 the pi bond attacks H (2 arrows), step 2 Br- attacks the carbocation (1 arrow); propene follows Markovnikov (the more stable secondary carbocation, product 2-bromopropane). `nucleophilic_addition`: CN- + ethanal to the hydroxynitrile (2 + 2 arrows). `esterification`: acid-catalysed ethanoic acid + ethanol, four key steps. `radical_substitution`: CH4 + Cl2: initiation with UV, two propagation steps, termination, with fish-hook arrows (single electrons) only. Pairs of electrons get a double-barbed arrowhead, single electrons a fish-hook head; delta+ and delta- on polar bonds; charges typeset with \\ce. Steps are laid out in rows with `step 1/2` labels; `step` shows one step only (large), `animate: true` reveals the steps one after the other (`step_time` seconds each). 2.5D card look and `style: \"flat\"`. Returns the steps, the arrows of every step (kind, start and end in world metres), the stereochemistry, the Markovnikov product and the carbocation classes as `data`.", MechArgs, r#"{"id":"mech","mode":"sn2"}"#, chem_mechanism)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MechArgs {
    /// Id prefix (default `mech`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `sn2` (default), `sn1`, `e1`, `e2`, `electrophilic_addition`, `nucleophilic_addition`, `esterification` or `radical_substitution`.
    pub mode: Option<String>,
    /// electrophilic_addition: `ethene` (default) or `propene` (Markovnikov).
    pub alkene: Option<String>,
    /// Show this step only (1-based), large.
    pub step: Option<usize>,
    /// Reveal the steps one after the other (default false: everything appears together).
    pub animate: Option<bool>,
    /// animate: seconds per step (default 3).
    pub step_time: Option<f64>,
    /// Drawing area `[x_min, y_min, x_max, y_max]` in world metres (default: inset in the world).
    pub rect: Option<[f64; 4]>,
    /// Drawing area `[width, height]` in metres, centred in the world (instead of `rect`).
    pub size: Option<[f64; 2]>,
    /// Look: `2.5d` (default; inherits the world's `style`) or `flat`.
    pub style: Option<String>,
    /// Fade every object this tool created out over 0.45 s after the hold (default false).
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline).
    pub start: Option<f64>,
    /// Seconds the finished picture stays after it appears (default 5).
    pub hold: Option<f64>,
}

const AMBER: &str = "#ffd166";
const CYAN: &str = "#4dd0e1";
const INK: &str = "#e8eaed";
const SIZE: f64 = 22.0;

// ------------------------------------------------------------------ model

#[derive(Clone, Copy)]
struct Lp {
    atom: usize,
    ang: f64,
    /// 2 = lone pair, 1 = single electron (radical).
    n: u8,
}

#[derive(Clone)]
struct Mo {
    sk: Skel,
    lps: Vec<Lp>,
    /// `(atom, angle, plus)`: a delta+ or delta- label.
    deltas: Vec<(usize, f64, bool)>,
    /// Transition state: the text after the closing bracket.
    bracket: Option<String>,
    under: Option<String>,
}

fn sk(atoms: &[(&str, &str, f64, f64)], bonds: &[(usize, usize, u8)]) -> Skel {
    Skel {
        el: atoms.iter().map(|a| a.0.to_string()).collect(),
        lab: atoms.iter().map(|a| if a.1.is_empty() { None } else { Some(format!("\\ce{{{}}}", a.1)) }).collect(),
        h: vec![0; atoms.len()],
        xy: atoms.iter().map(|a| (a.2, a.3)).collect(),
        bonds: bonds.to_vec(),
        wedge: vec![],
        hot: vec![],
        dash: vec![],
    }
}

fn mo(s: Skel) -> Mo {
    Mo { sk: s, lps: vec![], deltas: vec![], bracket: None, under: None }
}

impl Mo {
    fn lp(mut self, atom: usize, ang: f64, n: u8) -> Mo {
        self.lps.push(Lp { atom, ang, n });
        self
    }
    fn delta(mut self, atom: usize, ang: f64, plus: bool) -> Mo {
        self.deltas.push((atom, ang, plus));
        self
    }
    fn wedge(mut self, from: usize, to: usize, kind: i8) -> Mo {
        self.sk.wedge.push((from, to, kind));
        self
    }
    fn dash(mut self, a: usize, b: usize) -> Mo {
        self.sk.dash.push((a, b));
        self
    }
    fn ts(mut self, sup: &str) -> Mo {
        self.bracket = Some(sup.to_string());
        self
    }
    fn under(mut self, t: &str) -> Mo {
        self.under = Some(t.to_string());
        self
    }
}

#[allow(clippy::large_enum_variant)]
enum It {
    M(Mo),
    Plus,
    Go(String),
    /// New line of this step.
    Br,
}

#[derive(Clone, Copy)]
enum Pt {
    /// `(item, lone pair index)`
    Lp(usize, usize),
    /// `(item, atom i, atom j)`: the middle of that bond or dashed line.
    Bond(usize, usize, usize),
    /// `(item, atom)`
    Atom(usize, usize),
}

struct Arr {
    from: Pt,
    to: Pt,
    pair: bool,
    /// The curve bulges this way.
    up: (f64, f64),
    /// Extra clearance (px) between the arrow head and the label it points at.
    gap: f64,
    /// How far (px) the curve bulges; 0 picks it from the arrow length.
    mag: f64,
}

struct Step {
    title: String,
    items: Vec<It>,
    arrows: Vec<Arr>,
}

fn ar(from: Pt, to: Pt, pair: bool, up: (f64, f64)) -> Arr {
    Arr { from, to, pair, up, gap: 0.0, mag: 0.0 }
}

/// An arrow whose head stops `gap` px further from the label it points at.
fn arg(from: Pt, to: Pt, pair: bool, up: (f64, f64), gap: f64) -> Arr {
    Arr { from, to, pair, up, gap, mag: 0.0 }
}

/// An arrow with `gap` clearance at the head and a fixed bulge of `mag` px.
fn argm(from: Pt, to: Pt, pair: bool, up: (f64, f64), gap: f64, mag: f64) -> Arr {
    Arr { from, to, pair, up, gap, mag }
}
const UP: (f64, f64) = (0.0, 1.0);
const DOWN: (f64, f64) = (0.0, -1.0);

struct Mech {
    name: String,
    steps: Vec<Step>,
    lines: Vec<(String, &'static str)>,
    data: Value,
}

// ------------------------------------------------------------------ building blocks

fn hydroxide() -> Mo {
    mo(sk(&[("O", "HO-", 0.0, 0.0)], &[])).lp(0, 0.0, 2)
}

fn bromide() -> Mo {
    mo(sk(&[("Br", "Br-", 0.0, 0.0)], &[]))
}

fn water() -> Mo {
    mo(sk(&[("O", "H2O", 0.0, 0.0)], &[]))
}

/// A tetrahedral carbon `C` with four groups, drawn with a wedge and a dash. Group 0 is in the plane at the top.
fn tetra(c_label: &str, groups: &[(&str, &str, f64, f64, i8)]) -> Mo {
    let mut atoms = vec![("C", c_label, 0.0, 0.0)];
    let mut bonds = vec![];
    for (k, g) in groups.iter().enumerate() {
        atoms.push((g.0, g.1, g.2, g.3));
        bonds.push((0, k + 1, 1u8));
    }
    let mut m = mo(sk(&atoms, &bonds));
    for (k, g) in groups.iter().enumerate() {
        if g.4 != 0 {
            m = m.wedge(0, k + 1, g.4);
        }
    }
    m
}

fn sn2() -> Mech {
    let nu = hydroxide();
    let sub = tetra("C", &[("Br", "Br", 1.5, 0.0, 0), ("H", "H", -0.3, 1.0, 0), ("H", "H", -0.8, -0.55, 1), ("H", "H", -0.1, -1.0, -1)]).delta(0, 40.0, true).delta(1, 60.0, false);
    let ts = tetra("C", &[("O", "HO", -1.6, 0.0, 0), ("Br", "Br", 1.6, 0.0, 0), ("H", "H", 0.0, 1.0, 0), ("H", "H", -0.55, -0.65, 1), ("H", "H", 0.55, -0.65, -1)]).dash(0, 1).dash(0, 2).delta(1, 90.0, false).delta(2, 90.0, false).ts("\u{2021}");
    let prod = tetra("C", &[("O", "HO", -1.3, 0.0, 0), ("H", "H", 0.3, 1.0, 0), ("H", "H", 0.8, -0.55, 1), ("H", "H", 0.1, -1.0, -1)]);
    let steps = vec![Step {
        title: "backside attack, one concerted step".into(),
        items: vec![It::M(nu), It::Plus, It::M(sub), It::Go(String::new()), It::M(ts), It::Br, It::Go(String::new()), It::M(prod.under("inverted (umbrella)")), It::Plus, It::M(bromide())],
        arrows: vec![ar(Pt::Lp(0, 0), Pt::Atom(2, 0), true, UP), ar(Pt::Bond(2, 0, 1), Pt::Atom(2, 1), true, UP)],
    }];
    Mech {
        name: "SN2 substitution".into(),
        steps,
        lines: vec![
            ("\\ce{HO- + CH3Br}".into(), TXT),
            ("\\ce{-> CH3OH + Br-}".into(), TXT),
            ("one step, 2 arrows".into(), AMBER),
            ("the nucleophile attacks from the side opposite the leaving group (backside)".into(), CYAN),
            ("five-coordinate transition state in brackets with the dagger".into(), C_DIM),
            ("inversion of configuration (Walden inversion)".into(), GREEN),
        ],
        data: json!({"stereochemistry": "inversion of configuration (Walden inversion)", "inversion": true, "rate": "rate = k [substrate][nucleophile]"}),
    }
}

fn sn1() -> Mech {
    let sub = tetra("C", &[("Br", "Br", 1.6, 0.0, 0), ("C", "R1", -0.8, 0.9, 0), ("C", "R2", -0.95, -0.4, 1), ("C", "R3", -0.1, -1.0, -1)]).delta(0, 40.0, true).delta(1, 60.0, false);
    let cation = {
        let g = [("C", "R1", 0.0, 1.2), ("C", "R2", -1.05, -0.6), ("C", "R3", 1.05, -0.6)];
        let mut atoms = vec![("C", "C+", 0.0, 0.0)];
        atoms.extend(g.iter().map(|x| (x.0, x.1, x.2, x.3)));
        mo(sk(&atoms, &[(0, 1, 1), (0, 2, 1), (0, 3, 1)])).under("planar carbocation")
    };
    let prod = |s: i8| {
        tetra("C", &[("O", "OH", 1.6, 0.3, s), ("C", "R1", 0.0, 1.4, 0), ("C", "R2", -1.4, -0.4, 0), ("C", "R3", 0.5, -1.4, 0)])
    };
    let step1 = Step {
        title: "the leaving group departs (slow)".into(),
        items: vec![It::M(sub), It::Go("slow".into()), It::M(cation.clone()), It::Plus, It::M(bromide())],
        arrows: vec![ar(Pt::Bond(0, 0, 1), Pt::Atom(0, 1), true, UP)],
    };
    let step2 = Step {
        title: "the nucleophile attacks, either face".into(),
        items: vec![It::M(hydroxide()), It::Plus, It::M(cation), It::Go("either face".into()), It::M(prod(1).under("OH on wedge")), It::Plus, It::M(prod(-1).under("OH on dash"))],
        arrows: vec![ar(Pt::Lp(0, 0), Pt::Atom(2, 0), true, UP)],
    };
    Mech {
        name: "SN1 substitution".into(),
        steps: vec![step1, step2],
        lines: vec![
            ("\\ce{R3C-Br -> R3C+ + Br-}".into(), TXT),
            ("\\ce{R3C+ + HO- -> R3C-OH}".into(), TXT),
            ("2 steps: 1 arrow + 1 arrow".into(), AMBER),
            ("planar carbocation: attack from either face".into(), CYAN),
            ("two mirror-image products 50:50: racemic mixture".into(), GREEN),
            ("R1, R2, R3 all different: the carbon is a stereocentre".into(), C_DIM),
            ("rate = k [substrate]".into(), C_DIM),
        ],
        data: json!({"stereochemistry": "racemic mixture (50:50 of the two enantiomers)", "racemic": true, "rate": "rate = k [substrate]", "intermediate": "planar carbocation"}),
    }
}

fn e1() -> Mech {
    let sub = tetra("C", &[("Br", "Br", 1.6, 0.0, 0), ("C", "CH3", -0.8, 0.9, 0), ("C", "CH3", -0.95, -0.4, 1), ("C", "CH3", -0.1, -1.0, -1)]).delta(0, 40.0, true).delta(1, 60.0, false);
    let cation1 = mo(sk(&[("C", "C+", 0.0, 0.0), ("C", "CH3", 0.0, 1.2), ("C", "CH3", -1.05, -0.6), ("C", "CH3", 1.05, -0.6)], &[(0, 1, 1), (0, 2, 1), (0, 3, 1)])).under("planar");
    // atoms: 0 C+, 1 CH3, 2 CH3, 3 CH2 (beta), 4 H on the beta carbon
    let cation2 = mo(sk(&[("C", "C+", 0.0, 0.0), ("C", "CH3", -1.2, -0.5), ("C", "CH3", 1.2, -0.5), ("C", "H2C", 0.0, 1.5), ("H", "H", 1.5, 1.5)], &[(0, 1, 1), (0, 2, 1), (0, 3, 1), (3, 4, 1)]));
    let alkene = mo(sk(&[("C", "", 0.0, 0.0), ("C", "CH3", -1.0, -0.6), ("C", "CH3", 1.0, -0.6), ("C", "CH2", 0.0, 1.3)], &[(0, 1, 1), (0, 2, 1), (0, 3, 2)]));
    let step1 = Step {
        title: "the leaving group departs (slow)".into(),
        items: vec![It::M(sub), It::Go("slow".into()), It::M(cation1), It::Plus, It::M(bromide())],
        arrows: vec![ar(Pt::Bond(0, 0, 1), Pt::Atom(0, 1), true, UP)],
    };
    let step2 = Step {
        title: "a base removes a beta hydrogen".into(),
        items: vec![It::M(cation2), It::Plus, It::M(hydroxide().lp(0, 180.0, 0)), It::Go(String::new()), It::M(alkene), It::Plus, It::M(water())],
        arrows: vec![ar(Pt::Lp(2, 0), Pt::Atom(0, 4), true, UP), ar(Pt::Bond(0, 3, 4), Pt::Bond(0, 0, 3), true, (-1.0, 0.0))],
    };
    // the base's lone pair must face the hydrogen (left): replace its first marker
    let mut steps = vec![step1, step2];
    if let It::M(m) = &mut steps[1].items[2] {
        m.lps.clear();
        m.lps.push(Lp { atom: 0, ang: 180.0, n: 2 });
    }
    Mech {
        name: "E1 elimination".into(),
        steps,
        lines: vec![
            ("\\ce{(CH3)3C-Br}".into(), TXT),
            ("\\ce{-> (CH3)2C=CH2 + HBr}".into(), TXT),
            ("2 steps: 1 arrow + 2 arrows".into(), AMBER),
            ("step 1 is the same slow ionisation as SN1".into(), CYAN),
            ("step 2: the base takes H, the C-H electrons form the C=C".into(), GREEN),
            ("rate = k [substrate]".into(), C_DIM),
        ],
        data: json!({"rate": "rate = k [substrate]", "intermediate": "carbocation", "product": "2-methylpropene"}),
    }
}

fn e2() -> Mech {
    // atoms: 0 CH2 (beta), 1 CH2 (alpha), 2 H on beta, 3 Br on alpha
    let sub = mo(sk(&[("C", "H2C", 0.0, 0.0), ("C", "CH2", 1.3, 0.0), ("H", "H", 0.0, 1.3), ("Br", "Br", 1.3, -1.9)], &[(0, 1, 1), (0, 2, 1), (1, 3, 1)])).delta(1, 30.0, true).delta(3, 0.0, false).under("anti-periplanar");
    let alkene = mo(sk(&[("C", "CH2", 0.0, 0.0), ("C", "CH2", 1.2, 0.0)], &[(0, 1, 2)]));
    let step = Step {
        title: "one concerted step: base, C-H, C-C, C-Br".into(),
        items: vec![It::M(hydroxide()), It::Plus, It::M(sub), It::Br, It::Go(String::new()), It::M(alkene), It::Plus, It::M(water()), It::Plus, It::M(bromide())],
        arrows: vec![ar(Pt::Lp(0, 0), Pt::Atom(2, 2), true, UP), ar(Pt::Bond(2, 0, 2), Pt::Bond(2, 0, 1), true, UP), ar(Pt::Bond(2, 1, 3), Pt::Atom(2, 3), true, (1.0, 0.0))],
    };
    Mech {
        name: "E2 elimination".into(),
        steps: vec![step],
        lines: vec![
            ("\\ce{CH3CH2Br + HO-}".into(), TXT),
            ("\\ce{-> CH2=CH2 + H2O + Br-}".into(), TXT),
            ("one step, 3 arrows".into(), AMBER),
            ("the H and the leaving group must be anti-periplanar (180 degrees)".into(), CYAN),
            ("rate = k [substrate][base]".into(), C_DIM),
        ],
        data: json!({"anti_periplanar": true, "rate": "rate = k [substrate][base]", "product": "ethene"}),
    }
}

fn electrophilic(alkene: &str) -> Result<Mech> {
    let prop = match alkene {
        "ethene" | "ethylene" => false,
        "propene" | "propylene" => true,
        _ => return Err(ToolError(format!("unknown alkene `{alkene}` (`ethene` or `propene`)"))),
    };
    let smiles = if prop { "C=CC" } else { "C=C" };
    let g = og::parse(smiles).map_err(ToolError)?;
    let prod = og::markovnikov(&g, "Br").map_err(ToolError)?;
    let pname = og::iupac(&prod).map_err(ToolError)?.name;
    // carbocation classes: the carbon that would carry the + if H went to the other carbon
    let db = g.bonds.iter().find(|b| b.2 == 2).copied().ok_or_else(|| ToolError("internal: no C=C".into()))?;
    let class_name = |c: usize| ["methyl", "primary", "secondary", "tertiary"][og::carbon_class(&g, c).min(3)];
    let (ca, cb) = (class_name(db.0), class_name(db.1));
    let best = if og::carbon_class(&g, db.0) >= og::carbon_class(&g, db.1) { ca } else { cb };
    // atoms of the alkene: 0 CH2, 1 CH(+) side
    let alk = if prop {
        mo(sk(&[("C", "H2C", 0.0, 0.0), ("C", "", 1.0, 0.55), ("C", "CH3", 2.0, 0.0)], &[(0, 1, 2), (1, 2, 1)]))
    } else {
        mo(sk(&[("C", "H2C", 0.0, 0.0), ("C", "CH2", 1.2, 0.0)], &[(0, 1, 2)]))
    };
    let hbr = mo(sk(&[("Br", "Br", 0.0, 0.0), ("H", "H", 2.2, 0.0)], &[(0, 1, 1)])).delta(1, 270.0, true).delta(0, 270.0, false);
    let cat = if prop {
        mo(sk(&[("C", "CH+", 0.0, 0.0), ("C", "CH3", -1.0, -0.6), ("C", "CH3", 1.0, -0.6)], &[(0, 1, 1), (0, 2, 1)])).under("secondary: more stable")
    } else {
        mo(sk(&[("C", "CH2+", 0.0, 0.0), ("C", "CH3", 1.3, 0.0)], &[(0, 1, 1)])).under("carbocation")
    };
    let product = if prop {
        mo(sk(&[("C", "CH", 0.0, 0.0), ("C", "CH3", -1.0, -0.6), ("C", "CH3", 1.0, -0.6), ("Br", "Br", 0.0, 1.3)], &[(0, 1, 1), (0, 2, 1), (0, 3, 1)]))
    } else {
        mo(sk(&[("Br", "Br", 0.0, 0.0), ("C", "CH2", 1.3, 0.0), ("C", "CH3", 2.3, 0.6)], &[(0, 1, 1), (1, 2, 1)]))
    };
    let step1 = Step {
        title: "the pi bond attacks H+ of HBr".into(),
        items: vec![It::M(hbr), It::Plus, It::M(alk), It::Go(String::new()), It::M(cat.clone()), It::Plus, It::M(bromide())],
        arrows: vec![ar(Pt::Bond(2, 0, 1), Pt::Atom(0, 1), true, UP), arg(Pt::Bond(0, 0, 1), Pt::Atom(0, 0), true, UP, 14.0)],
    };
    let step2 = Step {
        title: "bromide attacks the carbocation".into(),
        items: vec![It::M(bromide().lp(0, 0.0, 2)), It::Plus, It::M(cat), It::Go(String::new()), It::M(product.under(&pname))],
        arrows: vec![ar(Pt::Lp(0, 0), Pt::Atom(2, 0), true, UP)],
    };
    let mut lines: Vec<(String, &'static str)> = vec![
        (if prop { "\\ce{CH3CH=CH2 + HBr}" } else { "\\ce{CH2=CH2 + HBr}" }.to_string(), TXT),
        (if prop { "\\ce{-> CH3CHBrCH3}" } else { "\\ce{-> CH3CH2Br}" }.to_string(), TXT),
        ("2 steps: 2 arrows + 1 arrow".into(), AMBER),
        (format!("product: {pname}"), GREEN),
    ];
    if prop {
        lines.push(("Markovnikov: H adds to the carbon with more H".into(), CYAN));
        lines.push(("the more stable secondary carbocation forms (not primary)".into(), CYAN));
    } else {
        lines.push(("both carbons are alike: one product".into(), CYAN));
    }
    Ok(Mech {
        name: format!("Electrophilic addition of HBr to {}", if prop { "propene" } else { "ethene" }),
        steps: vec![step1, step2],
        lines,
        data: json!({"alkene": if prop { "propene" } else { "ethene" }, "product_name": pname, "markovnikov": prop, "carbocation": best, "carbocation_classes": [ca, cb], "stability": "tertiary > secondary > primary"}),
    })
}

fn cyanide(lone: bool) -> Mo {
    let m = mo(sk(&[("N", "N", 0.0, 0.0), ("C", "C-", 1.3, 0.0)], &[(0, 1, 3)]));
    if lone {
        m.lp(1, 0.0, 2)
    } else {
        m
    }
}

fn nucleophilic() -> Mech {
    // ethanal: 0 C, 1 O, 2 CH3
    let ethanal = mo(sk(&[("C", "CH", 0.0, 0.0), ("O", "O", 0.0, 1.3), ("C", "CH3", 1.6, -0.7)], &[(0, 1, 2), (0, 2, 1)])).delta(0, 40.0, true).delta(1, 40.0, false);
    // alkoxide / hydroxynitrile: 0 C, 1 O, 2 CH3, 3 nitrile C, 4 N
    let adduct = |o: &str| mo(sk(&[("C", "CH", 0.0, 0.0), ("O", o, 0.0, 1.3), ("C", "CH3", 1.6, -0.7), ("C", "", -1.0, -0.65), ("N", "N", -2.0, -1.3)], &[(0, 1, 1), (0, 2, 1), (0, 3, 1), (3, 4, 3)]));
    let alkoxide = adduct("O-").lp(1, 0.0, 2);
    let hcn = mo(sk(&[("H", "H", 0.0, 0.0), ("C", "C", 1.7, 0.0), ("N", "N", 3.1, 0.0)], &[(0, 1, 1), (1, 2, 3)])).delta(0, 90.0, true);
    let step1 = Step {
        title: "cyanide attacks the C of C=O".into(),
        items: vec![It::M(cyanide(true)), It::Plus, It::M(ethanal), It::Go(String::new()), It::M(alkoxide.clone())],
        arrows: vec![ar(Pt::Lp(0, 0), Pt::Atom(2, 0), true, UP), ar(Pt::Bond(2, 0, 1), Pt::Atom(2, 1), true, (1.0, 0.0))],
    };
    let step2 = Step {
        title: "the alkoxide takes H+ from HCN".into(),
        items: vec![It::M(alkoxide), It::Plus, It::M(hcn), It::Br, It::Go(String::new()), It::M(adduct("OH").under("2-hydroxypropanenitrile")), It::Plus, It::M(cyanide(false))],
        arrows: vec![ar(Pt::Lp(0, 0), Pt::Atom(2, 0), true, UP), ar(Pt::Bond(2, 0, 1), Pt::Atom(2, 1), true, UP)],
    };
    Mech {
        name: "Nucleophilic addition to ethanal".into(),
        steps: vec![step1, step2],
        lines: vec![
            ("\\ce{CH3CHO + HCN}".into(), TXT),
            ("\\ce{-> CH3CH(OH)CN}".into(), TXT),
            ("2 steps: 2 arrows + 2 arrows".into(), AMBER),
            ("C=O is polar: carbon delta+ is attacked by the nucleophile".into(), CYAN),
            ("product: 2-hydroxypropanenitrile (a hydroxynitrile)".into(), GREEN),
            ("cyanide is regenerated: it is a catalyst".into(), C_DIM),
        ],
        data: json!({"product_name": "2-hydroxypropanenitrile", "product_class": "hydroxynitrile"}),
    }
}

fn esterification() -> Mech {
    // acid: 0 C, 1 CH3, 2 O (=), 3 OH
    let acid = |o: &str| mo(sk(&[("C", "", 0.0, 0.0), ("C", "CH3", -1.0, -0.6), ("O", o, 0.0, 1.2), ("O", "OH", 1.0, -0.6)], &[(0, 1, 1), (0, 2, 2), (0, 3, 1)]));
    let ethanol = mo(sk(&[("C", "CH3", 0.0, 0.0), ("C", "", 1.3, 0.45), ("O", "HO", 2.6, 0.0)], &[(0, 1, 1), (1, 2, 1)])).lp(2, 0.0, 2);
    let proton = mo(sk(&[("H", "H+", 0.0, 0.0)], &[]));
    // tetrahedral intermediates: 0 C, 1 CH3, 2 OH up, 3 OH down, 4 O+ right, 5 C2H5, 6 H
    let tet = mo(sk(&[("C", "", 0.0, 0.0), ("C", "CH3", -1.5, 0.0), ("O", "OH", 0.0, 1.1), ("O", "OH", 0.0, -1.1), ("O", "O+", 1.8, 0.0), ("C", "C2H5", 3.2, 0.7), ("H", "H", 3.0, -0.7)], &[(0, 1, 1), (0, 2, 1), (0, 3, 1), (0, 4, 1), (4, 5, 1), (4, 6, 1)]));
    // the same intermediate drawn wide for step 3: the ethyl group up and the H low right, so the two arrows have clear space
    let tet3 = mo(sk(&[("C", "", 0.0, 0.0), ("C", "CH3", -1.5, 0.0), ("O", "OH", 0.0, 1.1), ("O", "OH", 0.0, -1.3), ("O", "O+", 2.4, 0.0), ("C", "C2H5", 2.7, 1.6), ("H", "H", 3.9, -1.1)], &[(0, 1, 1), (0, 2, 1), (0, 3, 1), (0, 4, 1), (4, 5, 1), (4, 6, 1)]));
    // after the proton transfer: 0 C, 1 CH3, 2 OH up, 3 OH2+ down, 4 OC2H5 right
    let tet2 = mo(sk(&[("C", "", 0.0, 0.0), ("C", "CH3", -1.5, 0.0), ("O", "OH", 0.0, 1.1), ("O", "OH2+", 0.0, -1.1), ("O", "OC2H5", 2.1, 0.0)], &[(0, 1, 1), (0, 2, 1), (0, 3, 1), (0, 4, 1)]));
    // the same intermediate with the two O further from the carbon, so that the two arrows of step 4 have room
    let tet2w = mo(sk(&[("C", "", 0.0, 0.0), ("C", "CH3", -1.5, 0.0), ("O", "OH", 0.0, 1.6), ("O", "OH2+", 0.0, -1.6), ("O", "OC2H5", 3.4, 0.0)], &[(0, 1, 1), (0, 2, 1), (0, 3, 1), (0, 4, 1)]));
    let pester = mo(sk(&[("C", "", 0.0, 0.0), ("C", "CH3", -1.5, 0.0), ("O", "OH+", 0.0, 1.1), ("O", "OC2H5", 2.1, 0.0)], &[(0, 1, 1), (0, 2, 2), (0, 3, 1)]));
    let steps = vec![
        Step {
            title: "protonation".into(),
            items: vec![It::M(acid("O").lp(2, 0.0, 2).delta(0, 30.0, true)), It::Plus, It::M(proton), It::Go(String::new()), It::M(acid("OH+"))],
            arrows: vec![ar(Pt::Lp(0, 0), Pt::Atom(2, 0), true, UP)],
        },
        Step {
            title: "attack".into(),
            items: vec![It::M(ethanol), It::Plus, It::M(acid("OH+")), It::Go(String::new()), It::M(tet.clone())],
            arrows: vec![ar(Pt::Lp(0, 0), Pt::Atom(2, 0), true, UP), arg(Pt::Bond(2, 0, 2), Pt::Atom(2, 2), true, (1.0, 0.0), 8.0)],
        },
        Step {
            title: "proton transfer".into(),
            items: vec![It::M(tet3.lp(3, 0.0, 2)), It::Go(String::new()), It::M(tet2.clone())],
            arrows: vec![argm(Pt::Lp(0, 0), Pt::Atom(0, 6), true, DOWN, 6.0, 14.0), argm(Pt::Bond(0, 4, 6), Pt::Atom(0, 4), true, (1.0, 0.0), 14.0, 30.0)],
        },
        Step {
            title: "water leaves".into(),
            items: vec![It::M(tet2w.lp(2, 0.0, 2)), It::Go(String::new()), It::M(pester), It::Plus, It::M(water())],
            arrows: vec![argm(Pt::Lp(0, 0), Pt::Bond(0, 0, 2), true, (1.0, 0.0), 0.0, 26.0), argm(Pt::Bond(0, 0, 3), Pt::Atom(0, 3), true, (1.0, 0.0), 10.0, 24.0)],
        },
    ];
    Mech {
        name: "Acid-catalysed esterification".into(),
        steps,
        lines: vec![
            ("\\ce{CH3COOH + C2H5OH}".into(), TXT),
            ("\\ce{<=> CH3COOC2H5 + H2O}".into(), TXT),
            ("4 key steps, H+ catalyst".into(), AMBER),
            ("protonation makes the C=O carbon more delta+".into(), CYAN),
            ("then -H+ gives ethyl ethanoate and regenerates H+".into(), GREEN),
            ("every step is reversible".into(), C_DIM),
        ],
        data: json!({"product_name": "ethyl ethanoate", "catalyst": "H+", "reversible": true}),
    }
}

fn radical() -> Mech {
    let cl2 = mo(sk(&[("Cl", "Cl", 0.0, 0.0), ("Cl", "Cl", 1.8, 0.0)], &[(0, 1, 1)]));
    let cl_r = |ang: f64| mo(sk(&[("Cl", "Cl", 0.0, 0.0)], &[])).lp(0, ang, 1);
    let ch4 = mo(sk(&[("H", "H", 0.0, 0.0), ("C", "CH3", 1.6, 0.0)], &[(0, 1, 1)]));
    let hcl = mo(sk(&[("H", "H", 0.0, 0.0), ("Cl", "Cl", 1.4, 0.0)], &[(0, 1, 1)]));
    let ch3_r = |ang: f64| mo(sk(&[("C", "CH3", 0.0, 0.0)], &[])).lp(0, ang, 1);
    let ch3cl = mo(sk(&[("C", "CH3", 0.0, 0.0), ("Cl", "Cl", 1.5, 0.0)], &[(0, 1, 1)]));
    let pair = mo(sk(&[("C", "CH3", 0.0, 0.0), ("Cl", "Cl", 3.0, 0.0)], &[]).clone()).dash(0, 1).lp(0, 0.0, 1).lp(1, 180.0, 1);
    let steps = vec![
        Step {
            title: "initiation: UV splits Cl-Cl".into(),
            items: vec![It::M(cl2.clone()), It::Go("UV".into()), It::M(cl_r(90.0)), It::Plus, It::M(cl_r(90.0))],
            arrows: vec![ar(Pt::Bond(0, 0, 1), Pt::Atom(0, 0), false, UP), ar(Pt::Bond(0, 0, 1), Pt::Atom(0, 1), false, UP)],
        },
        Step {
            title: "propagation 1: Cl takes H".into(),
            items: vec![It::M(cl_r(0.0)), It::Plus, It::M(ch4), It::Go(String::new()), It::M(hcl), It::Plus, It::M(ch3_r(90.0))],
            arrows: vec![ar(Pt::Lp(0, 0), Pt::Atom(2, 0), false, UP), ar(Pt::Bond(2, 0, 1), Pt::Atom(2, 1), false, DOWN)],
        },
        Step {
            title: "propagation 2: CH3 takes Cl".into(),
            items: vec![It::M(ch3_r(0.0)), It::Plus, It::M(cl2), It::Go(String::new()), It::M(ch3cl.clone()), It::Plus, It::M(cl_r(90.0))],
            arrows: vec![ar(Pt::Lp(0, 0), Pt::Atom(2, 0), false, UP), ar(Pt::Bond(2, 0, 1), Pt::Atom(2, 1), false, UP)],
        },
        Step {
            title: "termination: two radicals combine".into(),
            items: vec![It::M(pair), It::Go(String::new()), It::M(ch3cl)],
            arrows: vec![ar(Pt::Lp(0, 0), Pt::Bond(0, 0, 1), false, UP), ar(Pt::Lp(0, 1), Pt::Bond(0, 0, 1), false, DOWN)],
        },
    ];
    Mech {
        name: "Free-radical substitution".into(),
        steps,
        lines: vec![
            ("\\ce{CH4 + Cl2}".into(), TXT),
            ("\\ce{-> CH3Cl + HCl}".into(), TXT),
            ("initiation, 2 propagation steps, termination".into(), AMBER),
            ("fish-hook arrows: one electron each".into(), CYAN),
            ("propagation regenerates a radical: a chain reaction".into(), GREEN),
            ("termination also: Cl + Cl, CH3 + CH3".into(), C_DIM),
        ],
        data: json!({"product_name": "chloromethane", "chain_reaction": true}),
    }
}

// ------------------------------------------------------------------ drawing

struct Placed {
    dr: Drawn,
    mk: Vec<(f64, f64)>,
}

fn rot(v: (f64, f64), deg: f64) -> (f64, f64) {
    let (c, s) = (deg.to_radians().cos(), deg.to_radians().sin());
    (v.0 * c - v.1 * s, v.0 * s + v.1 * c)
}

fn bez(p: [(f64, f64); 4], n: usize) -> Vec<(f64, f64)> {
    (0..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            let u = 1.0 - t;
            let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
            (w[0] * p[0].0 + w[1] * p[1].0 + w[2] * p[2].0 + w[3] * p[3].0, w[0] * p[0].1 + w[1] * p[1].1 + w[2] * p[2].1 + w[3] * p[3].1)
        })
        .collect()
}

fn world(cd: &Card, q: (f64, f64)) -> [f64; 2] {
    [cd.r[0] + q.0 / cd.sx, cd.r[1] + q.1 / cd.sy]
}

fn kind_of(p: Pt, ms: &[&Mo]) -> &'static str {
    match p {
        Pt::Lp(i, k) => {
            let _ = i;
            let _ = k;
            "lone_pair"
        }
        Pt::Bond(..) => "bond",
        Pt::Atom(..) => {
            let _ = ms;
            "atom"
        }
    }
}

/// Draws one arrow; returns its record for `data`.
#[allow(clippy::too_many_arguments)]
fn draw_arrow(p: &mut Pen, a: &Arr, items: &[Option<Placed>], mols: &[Option<&Mo>], step: usize, t: f64, l: f64) -> Result<Value> {
    let get = |i: usize| items.get(i).and_then(|x| x.as_ref()).ok_or_else(|| ToolError("internal: arrow on a missing molecule".into()));
    let from = match a.from {
        Pt::Lp(i, k) => *get(i)?.mk.get(k).ok_or_else(|| ToolError("internal: lone pair".into()))?,
        Pt::Bond(i, x, y) => bond_mid(get(i)?, x, y)?,
        Pt::Atom(..) => return Err(ToolError("internal: an arrow cannot start on an atom".into())),
    };
    let (end0, atom) = match a.to {
        Pt::Atom(i, k) => (get(i)?.dr.pos[k], Some((i, k))),
        Pt::Bond(i, x, y) => (bond_mid(get(i)?, x, y)?, None),
        Pt::Lp(..) => return Err(ToolError("internal: an arrow cannot end on a lone pair".into())),
    };
    let (dx, dy) = (end0.0 - from.0, end0.1 - from.1);
    let len = dx.hypot(dy).max(1.0);
    let nrm = (-dy / len, dx / len);
    let mag = if a.mag > 0.0 { a.mag } else { (0.3 * len).clamp(16.0, 56.0f64.min(0.9 * l)) };
    let sign = if nrm.0 * a.up.0 + nrm.1 * a.up.1 >= 0.0 { 1.0 } else { -1.0 };
    let off = (nrm.0 * mag * sign, nrm.1 * mag * sign);
    let c1 = (from.0 + dx * 0.25 + off.0, from.1 + dy * 0.25 + off.1);
    let c2 = (from.0 + dx * 0.75 + off.0, from.1 + dy * 0.75 + off.1);
    let tip = match atom {
        Some((i, k)) => {
            let c = get(i)?.dr.pos[k];
            let (vx, vy) = (c2.0 - c.0, c2.1 - c.1);
            let l = vx.hypot(vy).max(1e-6);
            let (hw, hh) = get(i)?.dr.half[k];
            let r = if hw > 0.0 { ell(hw + 7.0, hh + 5.0, vy.atan2(vx).to_degrees()) } else { 9.0 };
            (c.0 + vx / l * (r + 5.0 + a.gap), c.1 + vy / l * (r + 5.0 + a.gap))
        }
        None => end0,
    };
    let pts = bez([from, c1, c2, tip], 30);
    let name = p.nm("arrow");
    line(p.c, p.d, &p.cd, &name, &pts, AMBER, 3.2, false, t)?;
    let (tx, ty) = (tip.0 - c2.0, tip.1 - c2.1);
    let tl = tx.hypot(ty).max(1e-6);
    let back = (-tx / tl, -ty / tl);
    let hl = (0.45 * len).clamp(10.0, 16.0);
    let (b1, b2) = (rot(back, 28.0), rot(back, -28.0));
    let (p1, p2) = ((tip.0 + b1.0 * hl, tip.1 + b1.1 * hl), (tip.0 + b2.0 * hl, tip.1 + b2.1 * hl));
    let head = if a.pair {
        vec![p1, tip, p2]
    } else {
        // fish-hook: only the barb on the outer (bulging) side
        let side = |q: (f64, f64)| (q.0 - tip.0) * off.0 + (q.1 - tip.1) * off.1;
        vec![if side(p1) >= side(p2) { p1 } else { p2 }, tip]
    };
    line(p.c, p.d, &p.cd, &format!("{name}_h"), &head, AMBER, 3.2, false, t)?;
    let ms: Vec<&Mo> = mols.iter().flatten().copied().collect();
    Ok(json!({
        "step": step + 1,
        "head": if a.pair { "double" } else { "fish_hook" },
        "electrons": if a.pair { 2 } else { 1 },
        "from": {"kind": if !a.pair && matches!(a.from, Pt::Lp(..)) { "electron" } else { kind_of(a.from, &ms) }, "world": world(&p.cd, from)},
        "to": {"kind": kind_of(a.to, &ms), "world": world(&p.cd, tip)},
    }))
}

fn bond_mid(pl: &Placed, x: usize, y: usize) -> Result<(f64, f64)> {
    pl.dr.mids.iter().find(|m| (m.0 == x && m.1 == y) || (m.0 == y && m.1 == x)).map(|m| m.2).ok_or_else(|| ToolError(format!("internal: no bond {x}-{y}")))
}

fn extent(m: &Mo) -> ((f64, f64), (f64, f64)) {
    let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for q in &m.sk.xy {
        x0 = x0.min(q.0);
        x1 = x1.max(q.0);
        y0 = y0.min(q.1);
        y1 = y1.max(q.1);
    }
    ((x0, x1), (y0, y1))
}

fn split_lines(items: &[It]) -> Vec<(usize, usize)> {
    let mut out = vec![];
    let mut s = 0;
    for (i, it) in items.iter().enumerate() {
        if matches!(it, It::Br) {
            out.push((s, i));
            s = i + 1;
        }
    }
    out.push((s, items.len()));
    out
}

fn item_w(it: &It, l: f64) -> f64 {
    match it {
        It::M(m) => {
            let ((x0, x1), _) = extent(m);
            let mut w = (x1 - x0).max(0.5) * l + 46.0 + if m.lps.is_empty() { 0.0 } else { 26.0 };
            if m.bracket.is_some() {
                w += 44.0;
            }
            if let Some(u) = &m.under {
                w = w.max(tw(u, 20.0) + 10.0);
            }
            w
        }
        It::Plus => 30.0,
        It::Go(t) => (tw(t, 20.0) + 24.0).max(76.0),
        It::Br => 0.0,
    }
}

fn item_h(it: &It, l: f64) -> f64 {
    match it {
        It::M(m) => {
            let (_, (y0, y1)) = extent(m);
            (y1 - y0) * l + 44.0 + if m.under.is_some() { 30.0 } else { 0.0 }
        }
        _ => 0.0,
    }
}

/// Draws one step into `rect` (card px); returns the arrow records.
#[allow(clippy::too_many_arguments)]
fn draw_step(p: &mut Pen, st: &Step, k: usize, n: usize, rect: [f64; 4], t0: f64, anim: bool, data_arrows: &mut Vec<Value>) -> Result<f64> {
    let (x0, y0, x1, y1) = (rect[0], rect[1], rect[2], rect[3]);
    p.t = t0;
    p.txt(&format!("step {}/{}: {}", k + 1, n, st.title), x0 + 10.0, y1 - 14.0, SIZE, AMBER, "left")?;
    let lines = split_lines(&st.items);
    let area_h = (y1 - y0 - 34.0) / lines.len() as f64;
    let avail = x1 - x0 - 20.0;
    let mut l = 70.0;
    while l > 24.0 {
        let ok = lines.iter().all(|&(a, b)| {
            let w: f64 = st.items[a..b].iter().map(|i| item_w(i, l)).sum::<f64>() + 10.0 * (b - a) as f64;
            let h = st.items[a..b].iter().map(|i| item_h(i, l)).fold(0.0, f64::max);
            w <= avail && h <= area_h
        });
        if ok {
            break;
        }
        l -= 2.0;
    }
    // reveal times: reactants, then the arrows, then the products
    let (t_arrow, t_prod) = if anim { (t0 + 1.0, t0 + 2.0) } else { (t0, t0) };
    let first_go = st.items.iter().position(|i| matches!(i, It::Go(_))).unwrap_or(st.items.len());
    let mut placed: Vec<Option<Placed>> = (0..st.items.len()).map(|_| None).collect();
    for (li, &(a, b)) in lines.iter().enumerate() {
        let cy = y1 - 34.0 - area_h * (li as f64 + 0.5);
        let w: f64 = st.items[a..b].iter().map(|i| item_w(i, l)).sum::<f64>() + 10.0 * (b - a - 1).max(1) as f64;
        let mut x = (x0 + x1) / 2.0 - w / 2.0;
        for idx in a..b {
            let it = &st.items[idx];
            let iw = item_w(it, l);
            let cx = x + iw / 2.0;
            x += iw + 10.0;
            p.t = if idx > first_go { t_prod } else { t0 };
            match it {
                It::M(m) => {
                    let ((ax0, ax1), (ay0, ay1)) = extent(m);
                    let ww = (ax1 - ax0).max(0.5) * l;
                    let cym = cy + if m.under.is_some() { 12.0 } else { 0.0 };
                    let dr = draw_skel(p, &m.sk, [cx - ww / 2.0, cym - 300.0, cx + ww / 2.0, cym + 300.0], SIZE, 0.0, l)?;
                    let mut mk = vec![];
                    for lp in &m.lps {
                        let (hw, hh) = dr.half[lp.atom];
                        let rr = if hw > 0.0 { ell(hw + 12.0, hh + 9.0, lp.ang) } else { 13.0 };
                        let a = lp.ang.to_radians();
                        let c = (dr.pos[lp.atom].0 + a.cos() * rr, dr.pos[lp.atom].1 + a.sin() * rr);
                        let nm = p.nm(if lp.n == 2 { "lp" } else { "e" });
                        if lp.n == 2 {
                            let pp = (-a.sin() * 4.5, a.cos() * 4.5);
                            dot(p.c, p.d, &p.cd, &format!("{nm}a"), c.0 + pp.0, c.1 + pp.1, 3.0, CYAN, p.t)?;
                            dot(p.c, p.d, &p.cd, &format!("{nm}b"), c.0 - pp.0, c.1 - pp.1, 3.0, CYAN, p.t)?;
                        } else if lp.n == 1 {
                            dot(p.c, p.d, &p.cd, &nm, c.0, c.1, 3.6, CYAN, p.t)?;
                        }
                        mk.push(c);
                    }
                    for &(at, ang, plus) in &m.deltas {
                        let (hw, hh) = dr.half[at];
                        let rr = if hw > 0.0 { ell(hw + 6.0, hh + 6.0, ang) } else { 12.0 } + 18.0;
                        let a = ang.to_radians();
                        p.math(if plus { "\\delta^{+}" } else { "\\delta^{-}" }, dr.pos[at].0 + a.cos() * rr, dr.pos[at].1 + a.sin() * rr, 20.0, if plus { "#ff9e80" } else { "#82b1ff" }, "center")?;
                    }
                    if let Some(sup) = &m.bracket {
                        let (mut bx0, mut bx1, mut by0, mut by1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
                        for (i, q) in dr.pos.iter().enumerate() {
                            bx0 = bx0.min(q.0 - dr.half[i].0);
                            bx1 = bx1.max(q.0 + dr.half[i].0);
                            by0 = by0.min(q.1 - 14.0);
                            by1 = by1.max(q.1 + 14.0);
                        }
                        let (bx0, bx1, by0, by1) = (bx0 - 18.0, bx1 + 18.0, by0 - 18.0, by1 + 26.0);
                        p.line(&[(bx0 + 9.0, by1), (bx0, by1), (bx0, by0), (bx0 + 9.0, by0)], INK, 2.5)?;
                        p.line(&[(bx1 - 9.0, by1), (bx1, by1), (bx1, by0), (bx1 - 9.0, by0)], INK, 2.5)?;
                        p.txt(sup, bx1 + 6.0, by1 - 4.0, 26.0, INK, "left")?;
                        p.txt("\u{2212}", bx1 + 24.0, by1 - 2.0, 22.0, INK, "left")?;
                    }
                    if let Some(u) = &m.under {
                        let low = dr.pos.iter().map(|q| q.1).fold(f64::MAX, f64::min);
                        let _ = (ay0, ay1);
                        p.txt(u, cx, (low - 36.0).max(y0 + 12.0), 20.0, C_DIM, "center")?;
                    }
                    placed[idx] = Some(Placed { dr, mk });
                }
                It::Plus => {
                    p.txt("+", cx, cy, 30.0, INK, "center")?;
                }
                It::Go(lab) => {
                    p.line(&[(cx - 30.0, cy), (cx + 28.0, cy)], INK, 3.0)?;
                    p.line(&[(cx + 16.0, cy + 9.0), (cx + 30.0, cy), (cx + 16.0, cy - 9.0)], INK, 3.0)?;
                    if !lab.is_empty() {
                        p.txt(lab, cx, cy + 26.0, 20.0, C_DIM, "center")?;
                    }
                }
                It::Br => {}
            }
        }
    }
    let mols: Vec<Option<&Mo>> = st.items.iter().map(|i| if let It::M(m) = i { Some(m) } else { None }).collect();
    p.t = t_arrow;
    for a in &st.arrows {
        data_arrows.push(draw_arrow(p, a, &placed, &mols, k, t_arrow, l)?);
    }
    Ok(if anim { 2.0 } else { 0.0 })
}

fn chem_mechanism(s: &mut Session, a: MechArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "mech".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let hold = fin(a.hold.unwrap_or(5.0), "hold")?;
    if hold <= 0.0 {
        return Err(ToolError("hold must be positive".into()));
    }
    let mode = a.mode.clone().unwrap_or_else(|| "sn2".into()).to_lowercase();
    if a.alkene.is_some() && mode != "electrophilic_addition" {
        return Err(ToolError("alkene is for mode `electrophilic_addition` only".into()));
    }
    let mech = match mode.as_str() {
        "sn2" => sn2(),
        "sn1" => sn1(),
        "e1" => e1(),
        "e2" => e2(),
        "electrophilic_addition" => electrophilic(&a.alkene.clone().unwrap_or_else(|| "ethene".into()).to_lowercase())?,
        "nucleophilic_addition" => nucleophilic(),
        "esterification" => esterification(),
        "radical_substitution" => radical(),
        _ => return Err(ToolError(format!("unknown mode `{mode}` (`sn2`, `sn1`, `e1`, `e2`, `electrophilic_addition`, `nucleophilic_addition`, `esterification` or `radical_substitution`)"))),
    };
    let n = mech.steps.len();
    if let Some(k) = a.step {
        if k < 1 || k > n {
            return Err(ToolError(format!("step must be 1 to {n} for mode `{mode}`")));
        }
    }
    let step_time = fin(a.step_time.unwrap_or(3.0), "step_time")?;
    if !(0.5..=60.0).contains(&step_time) {
        return Err(ToolError("step_time must be between 0.5 and 60 seconds".into()));
    }
    let anim = a.animate.unwrap_or(false);
    let cm = Common { wid: &wid, hold, rect: a.rect, size: a.size, style: &a.style, start: a.start };
    let shown: Vec<usize> = match a.step {
        Some(k) => vec![k - 1],
        None => (0..n).collect(),
    };
    let mut data = json!({"mode": mode, "name": mech.name, "step_count": n, "steps_shown": shown.iter().map(|k| k + 1).collect::<Vec<_>>(), "animate": anim});
    if let Value::Object(m) = &mech.data {
        for (k, v) in m {
            data[k] = v.clone();
        }
    }
    let mut recs: Vec<Value> = vec![];
    let mut created = vec![];
    let ttl = format!("Mechanism: {}", mech.name);
    s.edit(|d| {
        let (mut su, mut c, l, _r) = frame(d, &cm, &id, &wid, &ttl, &mech.lines, 0.28)?;
        let mut p = Pen { c: &mut c, d, cd: l, t: su.start, k: 0, look: su.look };
        let (w, h) = (l.w(), l.h());
        let rows = shown.len();
        let area_h = h - 72.0 - 12.0;
        // the esterification steps differ a lot in height: the tall ones (3 and 4) get more of it
        let wts: Vec<f64> = shown.iter().map(|&k| if mode == "esterification" && rows > 1 { [3.4, 3.9, 4.4, 4.6][k.min(3)] } else { 1.0 }).collect();
        let wsum: f64 = wts.iter().sum();
        let mut extra = 0.0;
        let mut ytop = h - 72.0;
        for (r, &k) in shown.iter().enumerate() {
            let rh = area_h * wts[r] / wsum;
            let y1 = ytop;
            ytop -= rh;
            let t0 = su.start + if anim { r as f64 * step_time } else { 0.0 };
            if r > 0 {
                let ly = y1 + 2.0;
                p.t = su.start;
                p.line(&[(24.0, ly), (w - 24.0, ly)], "#26324d", 1.5)?;
            }
            let mut arrows = vec![];
            let e = draw_step(&mut p, &mech.steps[k], k, n, [14.0, y1 - rh, w - 14.0, y1], t0, anim, &mut arrows)?;
            extra = (r as f64) * if anim { step_time } else { 0.0 } + e;
            recs.extend(arrows);
        }
        su.t_end += extra;
        created = finish(d, &c, &su, a.fade_out.unwrap_or(false), &mut data);
        Ok(())
    })?;
    let per: Vec<usize> = shown.iter().map(|k| recs.iter().filter(|r| r["step"] == json!(k + 1)).count()).collect();
    data["arrows"] = json!(recs);
    data["arrows_per_step"] = json!(per);
    Ok(Outcome::new(format!("Mechanism `{id}`: {} ({n} step{})", mech.name, if n == 1 { "" } else { "s" })).created(created).data(data))
}
