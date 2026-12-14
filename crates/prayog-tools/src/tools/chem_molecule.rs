//! Chemistry toolset: `chem_molecule`. Five modes on a built-in library of molecules and ions (or custom atoms and bonds):
//! `lewis`, `skeletal`, `vsepr` (3D ball-and-stick), `hybrid` and `polarity`. The maths lives in `crate::chemistry::molecule`.
//! The 3D pictures use a small CPU projection (rotate about the vertical axis, tilt, orthographic) and the painter's algorithm.
use super::chem_acidbase::pos;
use super::chem_card::*;
use super::chem_plot::*;
use super::physics::{action_id, ensure_tracker};
use super::physics_gauss::{fin, Card, Ctx};
use super::physics_look::{auto_look, set_style};
use crate::chemistry::molecule as mo;
use crate::chemistry::molecule::{Mol, V3};
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("chem_molecule", "chemistry", 2, "Molecular structure, `mode` lewis | skeletal | vsepr | hybrid | polarity, for a `molecule` of the built-in library (H2, Cl2, HCl, H2O, NH3, CH4, CO2, O2, N2, BF3, BeCl2, PCl5, SF6, XeF4, ClF3, SF4, H2S, NH4+, H3O+, NO3-, CO3^2-, SO4^2-, C2H4, C2H2, C2H6, CH3OH, CH3COOH, C6H6, HCN, O3, CCl4; formula or name) or custom `atoms` and `bonds`. `lewis` (default): the Lewis structure with bonding pairs as lines, lone pairs as dot pairs placed away from the bonds, formal charges circled, and brackets with the overall charge for ions; the readouts check the valence-electron count (sum of group electrons minus the charge) and the octet rule (BF3, BeCl2, PCl5, SF6, XeF4, ClF3 and SF4 are the listed exceptions); `resonance: true` draws every resonance form joined by double-headed arrows (NO3-, CO3^2-, O3, C6H6). `skeletal`: the line-angle formula of an organic molecule (carbons implicit, heteroatoms labelled with their hydrogens, double and triple bonds as parallel lines, benzene as a hexagon with inner lines); `condensed: true` and `structural: true` add the condensed formula and the full displayed formula side by side. `vsepr`: a 3D ball-and-stick model in CPK colours (C grey, H white, O red, N blue, Cl green, F light green, S yellow, P orange, B pink, Xe cyan) turned by `yaw` and `pitch` degrees, lone pairs as lobes, the bond angles on arcs (109.5°, 107°, 104.5°, 120°, 180°, 90°), the AXnEm class and the electron and molecular geometry names; `gallery: true` shows the five electron geometries (linear, trigonal planar, tetrahedral, trigonal bipyramidal, octahedral) instead. `hybrid`: the hybridisation of the central atom (sp, sp2, sp3, sp3d, sp3d2) with the hybrid orbital lobes in 3D, the lone pairs, and the sigma and pi bonds (pi lobes of C2H4 one pair, C2H2 two). `polarity`: a dipole arrow on every bond from the electronegativity difference (Pauling values of the element data) and the net dipole of the 3D shape with the polar or non-polar verdict (CO2 and CCl4 non-polar, H2O and NH3 polar). 2.5D card look and `style: \"flat\"`. Returns the class, geometries, angles, hybridisation, sigma and pi counts, bond dipoles and the polar verdict as `data`.", MolArgs, r#"{"id":"mol","mode":"vsepr","molecule":"NH3"}"#, chem_molecule)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CustomAtom {
    /// Element symbol, e.g. `C`.
    pub el: String,
    /// Position in angstrom (the 2D drawing uses `x` and `y`).
    pub x: f64,
    pub y: f64,
    pub z: Option<f64>,
    /// Lone pairs (default: fill the octet; none for H).
    pub lp: Option<u8>,
    /// Formal charge (default: computed from the lone pairs and bonds).
    pub fc: Option<i8>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MolArgs {
    /// Id prefix (default `mol`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `lewis` (default), `skeletal`, `vsepr`, `hybrid` or `polarity`.
    pub mode: Option<String>,
    /// Library molecule by formula or name, e.g. `NH3`, `CO3^2-`, `ethene` (default H2O).
    pub molecule: Option<String>,
    /// Custom molecule: the atoms (use instead of `molecule`).
    pub atoms: Option<Vec<CustomAtom>>,
    /// Custom molecule: bonds as `[i, j, order]` over the atom list (0-based).
    pub bonds: Option<Vec<[usize; 3]>>,
    /// Custom molecule: overall charge (default: the sum of the formal charges).
    pub charge: Option<i8>,
    /// Custom molecule: its display name.
    pub name: Option<String>,
    /// The atom (index) whose class, hybridisation and angles are shown (default: the library's, or the atom with most bonds).
    pub center: Option<usize>,
    /// Draw every resonance form (lewis only).
    pub resonance: Option<bool>,
    /// Add the condensed formula (skeletal only).
    pub condensed: Option<bool>,
    /// Add the full displayed formula (skeletal only).
    pub structural: Option<bool>,
    /// Show the five electron geometries (vsepr only; leave `molecule` out).
    pub gallery: Option<bool>,
    /// Slow spin about the vertical axis (vsepr and hybrid, one molecule): one turn every `period` seconds.
    pub spin: Option<bool>,
    /// Seconds per turn when `spin` is on (default 8; the picture holds at least one period).
    pub period: Option<f64>,
    /// Turn about the vertical axis in degrees (vsepr, hybrid, polarity; default 25, or the shape's own).
    pub yaw: Option<f64>,
    /// Tilt in degrees, looking down from above (vsepr, hybrid, polarity; the default shows each shape's 3D form: about 12 for bent, 14 for pyramidal, 20 to 36 for the others, 55 for flat molecules).
    pub pitch: Option<f64>,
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

// ------------------------------------------------------------------ colours and small helpers

pub(super) fn cpk(sym: &str) -> &'static str {
    match sym {
        "H" => "#f4f4f4",
        "C" => "#6b7078",
        "O" => "#ff3b30",
        "N" => "#3d5afe",
        "Cl" => "#27c93f",
        "F" => "#a4e65a",
        "S" => "#ffe033",
        "P" => "#ff8c1a",
        "B" => "#ffb0c8",
        "Xe" => "#33d0e6",
        "Be" => "#b6f03c",
        "H_ax" => "#4dd0e1",
        "H_eq" => "#ffd166",
        "H_x" => "#ff7eb6",
        _ => "#c77dff",
    }
}

/// Text colour of an element label on the dark panel.
pub(super) fn label_col(sym: &str) -> &'static str {
    match sym {
        "C" | "H" => "#e8eaed",
        "O" => "#ff6b61",
        "N" => "#7f95ff",
        _ => cpk(sym),
    }
}

fn ball_r(sym: &str) -> f64 {
    match sym {
        "H" | "H_ax" | "H_eq" | "H_x" => 0.28,
        "C" => 0.40,
        "N" => 0.38,
        "O" => 0.36,
        "F" => 0.33,
        "B" => 0.38,
        "Be" => 0.40,
        "Cl" | "S" | "P" => 0.50,
        "Xe" => 0.60,
        _ => 0.45,
    }
}

fn adiff(a: f64, b: f64) -> f64 {
    ((a - b + 540.0).rem_euclid(360.0) - 180.0).abs()
}

fn charge_text(ch: i32) -> String {
    let s = if ch > 0 { "+" } else { "-" };
    if ch.abs() == 1 {
        s.to_string()
    } else {
        format!("{}{s}", ch.abs())
    }
}

/// Radius of the ellipse of half sizes `(rx, ry)` in direction `deg`.
pub(super) fn ell(rx: f64, ry: f64, deg: f64) -> f64 {
    let (c, s) = (deg.to_radians().cos(), deg.to_radians().sin());
    1.0 / ((c / rx).powi(2) + (s / ry).powi(2)).sqrt()
}

/// A card title with the formula typeset: `\text{Lewis structure: }\ce{NO3-}`.
fn ttl(prefix: &str, m: &Mol) -> String {
    format!("\\text{{{prefix}: }}{}", m.tex)
}

/// The formula row (typeset) and the name row of the readouts.
fn head(m: &Mol, extra: &str) -> Vec<(String, &'static str)> {
    vec![(m.tex.clone(), TXT), (format!("{}{extra}", m.name), TXT)]
}

/// A pen on one card: unique ids, the reveal time and the look.
pub(super) struct Pen<'a> {
    pub(super) c: &'a mut Ctx,
    pub(super) d: &'a mut Doc,
    pub(super) cd: Card,
    pub(super) t: f64,
    pub(super) k: usize,
    pub(super) look: bool,
}

impl Pen<'_> {
    pub(super) fn nm(&mut self, tag: &str) -> String {
        self.k += 1;
        format!("{tag}{}", self.k)
    }
    pub(super) fn txt(&mut self, text: &str, x: f64, y: f64, size: f64, col: &str, align: &str) -> Result<()> {
        let n = self.nm("t");
        txt(self.c, self.d, &self.cd, &n, text, x, y, size, col, align, self.t)
    }
    pub(super) fn math(&mut self, tex: &str, x: f64, y: f64, size: f64, col: &str, align: &str) -> Result<f64> {
        let n = self.nm("m");
        math(self.c, self.d, &self.cd, &n, tex, x, y, size, col, align, self.t)
    }
    pub(super) fn line(&mut self, pts: &[(f64, f64)], col: &str, w: f64) -> Result<()> {
        let n = self.nm("l");
        line(self.c, self.d, &self.cd, &n, pts, col, w, false, self.t)
    }
    pub(super) fn dot(&mut self, x: f64, y: f64, r: f64, col: &str) -> Result<()> {
        let n = self.nm("d");
        dot(self.c, self.d, &self.cd, &n, x, y, r, col, self.t)
    }
    pub(super) fn poly(&mut self, pts: &[(f64, f64)], fill: &str, op: f64, edge: &str, w: f64) -> Result<()> {
        let n = self.nm("p");
        area(self.c, self.d, &self.cd, &n, pts, fill, op, edge, w, self.t)
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn circle(&mut self, x: f64, y: f64, r: f64, fill: &str, op: f64, edge: &str, w: f64) -> Result<()> {
        let pts: Vec<(f64, f64)> = (0..24).map(|i| (x + r * (i as f64 * std::f64::consts::TAU / 24.0).cos(), y + r * (i as f64 * std::f64::consts::TAU / 24.0).sin())).collect();
        self.poly(&pts, fill, op, edge, w)
    }
    pub(super) fn arrow(&mut self, a: (f64, f64), b: (f64, f64), col: &str) -> Result<()> {
        let n = self.nm("a");
        arrow(self.c, self.d, &self.cd, &n, a, b, col, self.t)
    }
    /// A shaded ball: a sphere in the 2.5D look, a plain disc when flat.
    pub(super) fn ball(&mut self, x: f64, y: f64, r: f64, sym: &str) -> Result<()> {
        self.ball_col(x, y, r, cpk(sym))
    }
    /// A shaded ball of any colour.
    pub(super) fn ball_col(&mut self, x: f64, y: f64, r: f64, col: &str) -> Result<()> {
        let n = self.nm("a") + "_ball";
        let pts: Vec<(f64, f64)> = (0..32).map(|i| (x + r * (i as f64 * std::f64::consts::TAU / 32.0).cos(), y + r * (i as f64 * std::f64::consts::TAU / 32.0).sin())).collect();
        let edge = if self.look { col } else { "#e8eaed" };
        area(self.c, self.d, &self.cd, &n, &pts, col, 1.0, edge, if self.look { 1.0 } else { 1.5 }, self.t)
    }
    /// A label on a dark chip, centre at `(x, y)`.
    pub(super) fn chip(&mut self, text: &str, x: f64, y: f64, size: f64, col: &str) -> Result<()> {
        let w = tw(text, size) + 14.0;
        self.poly(&[(x - w / 2.0, y - 17.0), (x + w / 2.0, y - 17.0), (x + w / 2.0, y + 17.0), (x - w / 2.0, y + 17.0)], C_BG, 0.88, "#00000000", 0.0)?;
        self.txt(text, x, y, size, col, "center")
    }
}

// ------------------------------------------------------------------ Lewis and displayed formulas

struct LewisOpts {
    size: f64,
    /// Lone pairs and formal charges (a Lewis structure) or bonds only (a displayed formula).
    dots: bool,
    brackets: bool,
}

/// Places `nlp` lone pairs and an optional formal charge on the circle round an atom, away from the bonds (and each other).
/// Returns the lone pair angles and the charge angle (degrees).
fn place(occupied: &[f64], nlp: usize, fc: bool, pen: &dyn Fn(f64) -> f64) -> (Vec<f64>, Option<f64>) {
    let cands: Vec<f64> = (0..24).map(|k| 15.0 * k as f64).collect();
    let mut best: (f64, f64, Vec<f64>, Option<f64>) = (-1.0, -1.0, vec![], None);
    let n = cands.len();
    let mut idx: Vec<usize> = (0..nlp).collect();
    if nlp > n {
        return (vec![], None);
    }
    loop {
        let lps: Vec<f64> = idx.iter().map(|&i| cands[i]).collect();
        let fcs: Vec<Option<f64>> = if fc { cands.iter().map(|&a| Some(a)).collect() } else { vec![None] };
        for f in fcs {
            let mut items = lps.clone();
            if let Some(a) = f {
                items.push(a);
            }
            let mut mind = 360.0f64;
            let mut sum = 0.0;
            for (i, a) in items.iter().enumerate() {
                let mut nearest = 360.0f64;
                for o in occupied.iter().chain(items.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, v)| v)) {
                    nearest = nearest.min(adiff(*a, *o));
                }
                mind = mind.min(nearest);
                sum += nearest;
            }
            let pref = f.map(|a| -adiff(a, 45.0) * 1e-3 + pen(a)).unwrap_or(0.0);
            let score = mind * 1000.0 + sum + pref;
            if score > best.0 + 1e-9 {
                best = (score, mind, lps.clone(), f);
            }
        }
        // next combination
        let mut i = nlp;
        loop {
            if i == 0 {
                return (best.2, best.3);
            }
            i -= 1;
            if idx[i] != i + n - nlp {
                break;
            }
            if i == 0 && idx[0] == n - nlp {
                return (best.2, best.3);
            }
        }
        idx[i] += 1;
        for j in i + 1..nlp {
            idx[j] = idx[j - 1] + 1;
        }
        if nlp == 0 {
            return (best.2, best.3);
        }
    }
}

fn lewis(p: &mut Pen, m: &Mol, rect: [f64; 4], o: &LewisOpts) -> Result<()> {
    let xy: Vec<[f64; 2]> = m.atoms.iter().map(|a| a.xy).collect();
    let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for q in &xy {
        x0 = x0.min(q[0]);
        x1 = x1.max(q[0]);
        y0 = y0.min(q[1]);
        y1 = y1.max(q[1]);
    }
    let pad = if o.dots { 52.0 } else { 34.0 } + if o.brackets && m.charge != 0 { 28.0 } else { 0.0 };
    let (aw, ah) = (rect[2] - rect[0] - 2.0 * pad, rect[3] - rect[1] - 2.0 * pad);
    let u = (aw / (x1 - x0).max(0.6)).min(ah / (y1 - y0).max(0.6)).min(110.0);
    let (xc, yc) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let (cx, cy) = ((rect[0] + rect[2]) / 2.0, (rect[1] + rect[3]) / 2.0);
    let sp: Vec<(f64, f64)> = xy.iter().map(|q| (cx + (q[0] - xc) * u, cy + (q[1] - yc) * u)).collect();
    let s = o.size;
    let half = |sym: &str| (tw(sym, s) / 2.0, 0.36 * s);
    let rad = |i: usize, deg: f64, extra: f64| {
        let (hx, hy) = half(&m.atoms[i].el);
        ell(hx + extra, hy + extra, deg)
    };
    let ang = |a: usize, b: usize| (sp[b].1 - sp[a].1).atan2(sp[b].0 - sp[a].0).to_degrees();
    let (mut bx0, mut bx1, mut by0, mut by1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    let mut grow = |x: f64, y: f64| {
        bx0 = bx0.min(x);
        bx1 = bx1.max(x);
        by0 = by0.min(y);
        by1 = by1.max(y);
    };
    // bonds
    for &(i, j, ord) in &m.bonds {
        let (a, b) = (ang(i, j), ang(j, i));
        let (ri, rj) = (rad(i, a, 5.0), rad(j, b, 5.0));
        let d = ((sp[j].0 - sp[i].0).hypot(sp[j].1 - sp[i].1)).max(1e-6);
        let (ux, uy) = ((sp[j].0 - sp[i].0) / d, (sp[j].1 - sp[i].1) / d);
        let (p0, p1) = ((sp[i].0 + ux * ri, sp[i].1 + uy * ri), (sp[j].0 - ux * rj, sp[j].1 - uy * rj));
        let offs: &[f64] = match ord {
            1 => &[0.0],
            2 => &[-5.0, 5.0],
            _ => &[-9.0, 0.0, 9.0],
        };
        for off in offs {
            let (nx, ny) = (-uy * off, ux * off);
            p.line(&[(p0.0 + nx, p0.1 + ny), (p1.0 + nx, p1.1 + ny)], "#e8eaed", 3.0)?;
        }
    }
    let mut obst: Vec<(f64, f64, f64)> = sp.iter().map(|q| (q.0, q.1, 20.0)).collect();
    for &(i, j, _) in &m.bonds {
        let n = ((sp[j].0 - sp[i].0).hypot(sp[j].1 - sp[i].1) / 12.0).ceil().max(1.0) as usize;
        for k in 0..=n {
            let t = k as f64 / n as f64;
            obst.push((sp[i].0 + (sp[j].0 - sp[i].0) * t, sp[i].1 + (sp[j].1 - sp[i].1) * t, 3.0));
        }
    }
    for (i, a) in m.atoms.iter().enumerate() {
        p.txt(&a.el, sp[i].0, sp[i].1, s, "#ffffff", "center")?;
        let (hx, hy) = half(&a.el);
        grow(sp[i].0 - hx, sp[i].1 - hy);
        grow(sp[i].0 + hx, sp[i].1 + hy);
        if !o.dots {
            continue;
        }
        let occ: Vec<f64> = mo::neighbours(m, i).iter().map(|&j| ang(i, j)).collect();
        let fc = mo::formal_charge(m, i);
        let rr_i = if charge_text(fc).len() > 1 { 19.0 } else { 15.0 };
        let pen = |th: f64| -> f64 {
            let r = rad(i, th, 11.0) + 24.0;
            let c = (sp[i].0 + r * th.to_radians().cos(), sp[i].1 + r * th.to_radians().sin());
            let worst = obst.iter().map(|o| o.2 + rr_i + 4.0 - (c.0 - o.0).hypot(c.1 - o.1)).fold(0.0f64, f64::max);
            -worst * 2000.0
        };
        let (lps, fa) = place(&occ, a.lp as usize, fc != 0, &pen);
        for th in lps {
            let r = rad(i, th, 11.0);
            let (c, sn) = (th.to_radians().cos(), th.to_radians().sin());
            for sgn in [-1.0, 1.0] {
                let (x, y) = (sp[i].0 + r * c - sgn * 5.5 * sn, sp[i].1 + r * sn + sgn * 5.5 * c);
                p.dot(x, y, 3.6, "#ffd166")?;
                obst.push((x, y, 4.0));
                grow(x, y);
            }
        }
        if let (Some(th), true) = (fa, fc != 0) {
            let r = rad(i, th, 11.0) + 24.0;
            let (x, y) = (sp[i].0 + r * th.to_radians().cos(), sp[i].1 + r * th.to_radians().sin());
            let txt_c = charge_text(fc);
            let rr = if txt_c.len() > 1 { 19.0 } else { 15.0 };
            p.circle(x, y, rr, C_BG, 1.0, if fc > 0 { C_UP } else { RED }, 2.0)?;
            p.txt(&txt_c, x, y, 20.0, if fc > 0 { C_UP } else { RED }, "center")?;
            obst.push((x, y, rr));
            grow(x - rr, y - rr);
            grow(x + rr, y + rr);
        }
    }
    if o.brackets && m.charge != 0 {
        let (l, r, b, t) = (bx0 - 14.0, bx1 + 14.0, by0 - 12.0, by1 + 12.0);
        p.line(&[(l + 12.0, b), (l, b), (l, t), (l + 12.0, t)], "#e8eaed", 3.0)?;
        p.line(&[(r - 12.0, b), (r, b), (r, t), (r - 12.0, t)], "#e8eaed", 3.0)?;
        p.txt(&charge_text(m.charge as i32), r + 8.0, t - 4.0, 26.0, "#ffffff", "left")?;
    }
    Ok(())
}

// ------------------------------------------------------------------ skeletal

fn heavy(m: &Mol) -> Vec<usize> {
    (0..m.atoms.len()).filter(|&i| m.atoms[i].el != "H").collect()
}

fn h_count(m: &Mol, i: usize) -> usize {
    mo::neighbours(m, i).iter().filter(|&&j| m.atoms[j].el == "H").count()
}

/// Is the bond `(a, b)` in a ring of heavy atoms?
fn in_ring(m: &Mol, a: usize, b: usize) -> bool {
    let mut seen = vec![false; m.atoms.len()];
    let mut stack = vec![a];
    seen[a] = true;
    while let Some(x) = stack.pop() {
        for y in mo::neighbours(m, x) {
            if m.atoms[y].el == "H" || (x == a && y == b) || (x == b && y == a) || seen[y] {
                continue;
            }
            if y == b {
                return true;
            }
            seen[y] = true;
            stack.push(y);
        }
    }
    false
}

fn skeletal(p: &mut Pen, m: &Mol, rect: [f64; 4]) -> Result<()> {
    let hv = heavy(m);
    let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for &i in &hv {
        let q = m.skel[i];
        x0 = x0.min(q[0]);
        x1 = x1.max(q[0]);
        y0 = y0.min(q[1]);
        y1 = y1.max(q[1]);
    }
    let pad = 52.0;
    let (aw, ah) = (rect[2] - rect[0] - 2.0 * pad, rect[3] - rect[1] - 2.0 * pad - 30.0);
    let u = (aw / (x1 - x0).max(0.6)).min(ah / (y1 - y0).max(0.6)).min(120.0);
    let (xc, yc) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let (cx, cy) = ((rect[0] + rect[2]) / 2.0, (rect[1] + rect[3]) / 2.0 + 14.0);
    let sp = |i: usize| (cx + (m.skel[i][0] - xc) * u, cy + (m.skel[i][1] - yc) * u);
    let size = 32.0;
    // atoms with a label: heteroatoms, and a carbon with no heavy neighbour
    let heavy_nb = |i: usize| mo::neighbours(m, i).into_iter().filter(|&j| m.atoms[j].el != "H").count();
    let label = |i: usize| -> Option<String> {
        let a = &m.atoms[i].el;
        if a == "C" && heavy_nb(i) > 0 {
            return None;
        }
        let h = h_count(m, i);
        Some(format!("\\ce{{{a}{}}}", match h {
            0 => String::new(),
            1 => "H".into(),
            n => format!("H{n}"),
        }))
    };
    let centroid = (cx, cy);
    for &(i, j, ord) in &m.bonds {
        if m.atoms[i].el == "H" || m.atoms[j].el == "H" {
            continue;
        }
        let (a, b) = (sp(i), sp(j));
        let d = (b.0 - a.0).hypot(b.1 - a.1).max(1e-6);
        let (ux, uy) = ((b.0 - a.0) / d, (b.1 - a.1) / d);
        let gap = |k: usize, dir: (f64, f64)| -> f64 {
            match label(k) {
                Some(t) => {
                    let w = math_width(&t, size) / 2.0 + 6.0;
                    ell(w, 0.4 * size + 4.0, dir.1.atan2(dir.0).to_degrees())
                }
                None => 0.0,
            }
        };
        let (g0, g1) = (gap(i, (ux, uy)), gap(j, (-ux, -uy)));
        let (p0, p1) = ((a.0 + ux * g0, a.1 + uy * g0), (b.0 - ux * g1, b.1 - uy * g1));
        let ring = ord == 2 && in_ring(m, i, j);
        if ring {
            p.line(&[p0, p1], "#e8eaed", 3.0)?;
            // inner line toward the ring centre, shortened
            let mid = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
            let (mut nx, mut ny) = (-uy, ux);
            if (centroid.0 - mid.0) * nx + (centroid.1 - mid.1) * ny < 0.0 {
                nx = -nx;
                ny = -ny;
            }
            let (s0, s1) = (0.16 * d, 0.84 * d);
            p.line(&[(a.0 + ux * s0 + nx * 11.0, a.1 + uy * s0 + ny * 11.0), (a.0 + ux * s1 + nx * 11.0, a.1 + uy * s1 + ny * 11.0)], "#e8eaed", 3.0)?;
            continue;
        }
        let offs: &[f64] = match ord {
            1 => &[0.0],
            2 => &[-5.0, 5.0],
            _ => &[-9.0, 0.0, 9.0],
        };
        for off in offs {
            p.line(&[(p0.0 - uy * off, p0.1 + ux * off), (p1.0 - uy * off, p1.1 + ux * off)], "#e8eaed", 3.0)?;
        }
    }
    for &i in &hv {
        if let Some(t) = label(i) {
            let q = sp(i);
            p.math(&t, q.0, q.1, size, label_col(&m.atoms[i].el), "center")?;
        }
    }
    Ok(())
}

// ------------------------------------------------------------------ 3D view

#[derive(Clone)]
struct View {
    cx: f64,
    cy: f64,
    sc: f64,
    yaw: f64,
    pitch: f64,
    o: V3,
    /// Rows of the rotation that stands the molecule up for its default view (identity for the plain view).
    rot: [V3; 3],
    /// Name of the tracker that turns the picture about the vertical axis (radians), when it spins.
    spin: Option<String>,
}

const IDENT: [V3; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

impl View {
    /// The point `v` rotated into the view frame (z up).
    fn r(&self, v: V3) -> V3 {
        let w = [v[0] - self.o[0], v[1] - self.o[1], v[2] - self.o[2]];
        [mo::dot(self.rot[0], w), mo::dot(self.rot[1], w), mo::dot(self.rot[2], w)]
    }
    /// Screen x, y (card px) and depth (larger is nearer the viewer).
    fn p(&self, v: V3) -> (f64, f64, f64) {
        let [x, y, z] = self.r(v);
        let (cy, sy) = (self.yaw.cos(), self.yaw.sin());
        let (x1, y1) = (x * cy - y * sy, x * sy + y * cy);
        let (cp, sp) = (self.pitch.cos(), self.pitch.sin());
        (self.cx + x1 * self.sc, self.cy + (y1 * sp + z * cp) * self.sc, -y1 * cp + z * sp)
    }
}

/// A view that fits the points `pts` (with their radii, angstrom) in `rect`.
fn fit(pts: &[(V3, f64)], rect: [f64; 4], yaw: f64, pitch: f64, rot: [V3; 3]) -> View {
    let mut v = View { cx: 0.0, cy: 0.0, sc: 1.0, yaw: yaw.to_radians(), pitch: pitch.to_radians(), o: [0.0; 3], rot, spin: None };
    let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for (q, r) in pts {
        let s = v.p(*q);
        x0 = x0.min(s.0 - r);
        x1 = x1.max(s.0 + r);
        y0 = y0.min(s.1 - r);
        y1 = y1.max(s.1 + r);
    }
    let sc = ((rect[2] - rect[0]) / (x1 - x0).max(0.1)).min((rect[3] - rect[1]) / (y1 - y0).max(0.1)).min(200.0);
    v.sc = sc;
    v.cx = (rect[0] + rect[2]) / 2.0 - (x0 + x1) / 2.0 * sc;
    v.cy = (rect[1] + rect[3]) / 2.0 - (y0 + y1) / 2.0 * sc;
    v
}

/// A point in the yaw-turned view frame: `(a, b, z)` so that the screen position at spin angle `th` is
/// `x = cx + sc (a cos th - b sin th)`, `y = cy + sc (sin(pitch) (b cos th + a sin th) + cos(pitch) z)`.
type M3 = (f64, f64, f64);

impl View {
    fn m(&self, v: V3) -> M3 {
        let [x, y, z] = self.r(v);
        let (c, s) = (self.yaw.cos(), self.yaw.sin());
        (x * c - y * s, x * s + y * c, z)
    }
    /// World-coordinate expressions of the point `m` (plus a card pixel offset) as a function of the spin tracker `tr` (radians).
    fn ex(&self, cd: &Card, m: M3, off: (f64, f64), tr: &str) -> [String; 2] {
        let (sp, cp) = (self.pitch.sin(), self.pitch.cos());
        let term = |a: f64, f: &str| -> String {
            if a.abs() < 1e-12 {
                String::new()
            } else {
                format!("+({:.7})*{f}({tr})", a)
            }
        };
        let x = format!("{:.7}{}{}", cd.r[0] + (self.cx + off.0) / cd.sx, term(self.sc * m.0 / cd.sx, "cos"), term(-self.sc * m.1 / cd.sx, "sin"));
        let y = format!("{:.7}{}{}", cd.r[1] + (self.cy + off.1 + self.sc * cp * m.2) / cd.sy, term(self.sc * sp * m.1 / cd.sy, "cos"), term(self.sc * sp * m.0 / cd.sy, "sin"));
        [x, y]
    }
}

#[derive(Clone)]
enum Prim {
    Ball { x: f64, y: f64, r: f64, sym: String, m: M3 },
    Stick { a: (f64, f64), b: (f64, f64), ord: u8, a3: V3, b3: V3 },
    /// `m` holds the vertices as view-frame points when the picture spins (empty otherwise).
    Poly { pts: Vec<(f64, f64)>, fill: String, op: f64, m: Vec<M3> },
}

struct Model {
    prims: Vec<(f64, Prim)>,
}

impl Model {
    fn new() -> Model {
        Model { prims: vec![] }
    }
    /// Balls and sticks of the molecule; `rs` scales the ball radii.
    fn ball_stick(&mut self, m: &Mol, v: &View, rs: f64) {
        for a in &m.atoms {
            let s = v.p(a.pos);
            self.prims.push((s.2, Prim::Ball { x: s.0, y: s.1, r: ball_r(&a.el) * rs * v.sc, sym: a.el.clone(), m: v.m(a.pos) }));
        }
        for &(i, j, ord) in &m.bonds {
            let (pa, pb) = (m.atoms[i].pos, m.atoms[j].pos);
            let d = mo::unit(mo::sub(pb, pa));
            let (ta, tb) = (0.8 * ball_r(&m.atoms[i].el) * rs, 0.8 * ball_r(&m.atoms[j].el) * rs);
            let q0 = [pa[0] + d[0] * ta, pa[1] + d[1] * ta, pa[2] + d[2] * ta];
            let q1 = [pb[0] - d[0] * tb, pb[1] - d[1] * tb, pb[2] - d[2] * tb];
            let (s0, s1) = (v.p(q0), v.p(q1));
            self.prims.push(((s0.2 + s1.2) / 2.0, Prim::Stick { a: (s0.0, s0.1), b: (s1.0, s1.1), ord, a3: q0, b3: q1 }));
        }
    }
    /// A translucent teardrop lobe from `o` along `dir`. A spinning picture draws two crossed teardrops in 3D instead,
    /// so that the lobe keeps its volume from every side.
    #[allow(clippy::too_many_arguments)]
    fn lobe(&mut self, v: &View, o: V3, dir: V3, length: f64, width: f64, fill: &str, op: f64) {
        if v.spin.is_some() {
            let r = if mo::cross(dir, [0.0, 0.0, 1.0]).iter().map(|x| x.abs()).fold(0.0, f64::max) > 0.2 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
            let s1 = mo::unit(mo::cross(dir, r));
            let s2 = mo::unit(mo::cross(dir, s1));
            let steps = 12;
            for side in [s1, s2] {
                let (mut up, mut dn) = (vec![], vec![]);
                for k in 0..=steps {
                    let t = k as f64 / steps as f64;
                    let w = width * (std::f64::consts::PI * t.powf(1.4)).sin();
                    let c = [o[0] + dir[0] * length * t, o[1] + dir[1] * length * t, o[2] + dir[2] * length * t];
                    up.push([c[0] + side[0] * w, c[1] + side[1] * w, c[2] + side[2] * w]);
                    dn.push([c[0] - side[0] * w, c[1] - side[1] * w, c[2] - side[2] * w]);
                }
                dn.reverse();
                up.extend(dn);
                let pts: Vec<(f64, f64)> = up.iter().map(|q| (v.p(*q).0, v.p(*q).1)).collect();
                let depth = v.p([o[0] + dir[0] * length / 2.0, o[1] + dir[1] * length / 2.0, o[2] + dir[2] * length / 2.0]).2;
                self.prims.push((depth, Prim::Poly { pts, fill: fill.into(), op: op * 0.8, m: up.iter().map(|q| v.m(*q)).collect() }));
            }
            return;
        }
        let b = v.p(o);
        let tip = v.p([o[0] + dir[0] * length, o[1] + dir[1] * length, o[2] + dir[2] * length]);
        let (mut ax, mut ay) = (tip.0 - b.0, tip.1 - b.1);
        let min = 0.4 * length * v.sc;
        let l = ax.hypot(ay);
        if l < min {
            if l < 1e-6 {
                ax = 0.0;
                ay = 1.0;
            } else {
                ax /= l;
                ay /= l;
            }
            ax *= min;
            ay *= min;
        }
        let l = ax.hypot(ay);
        let (ux, uy) = (ax / l, ay / l);
        let (nx, ny) = (-uy, ux);
        let steps = 12;
        let mut up = vec![];
        let mut dn = vec![];
        for k in 0..=steps {
            let s = k as f64 / steps as f64;
            let w = width * v.sc * (std::f64::consts::PI * s.powf(1.4)).sin();
            let (px, py) = (b.0 + ux * l * s, b.1 + uy * l * s);
            up.push((px + nx * w, py + ny * w));
            dn.push((px - nx * w, py - ny * w));
        }
        dn.reverse();
        up.extend(dn);
        let depth = (b.2 + tip.2) / 2.0;
        self.prims.push((depth, Prim::Poly { pts: up, fill: fill.into(), op, m: vec![] }));
    }
    fn emit(mut self, p: &mut Pen, v: &View) -> Result<()> {
        let Some(t) = v.spin.clone() else {
            self.prims.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
            for (_, pr) in self.prims {
                emit_one(p, v, pr)?;
            }
            return Ok(());
        };
        // A spinning picture draws the whole model once per slice of the turn, each slice sorted back to front for its own
        // middle angle and visible only while the spin angle is inside it, so the depth order is right all the way round.
        let tau = std::f64::consts::TAU;
        for seg in 0..SPIN_SLICES {
            let (lo, hi) = (tau * seg as f64 / SPIN_SLICES as f64, tau * (seg + 1) as f64 / SPIN_SLICES as f64);
            let mid = 0.5 * (lo + hi);
            let mut order: Vec<(f64, usize)> = self.prims.iter().enumerate().map(|(i, (_, pr))| (pr.depth_at(v, mid), i)).collect();
            order.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
            let opx = format!("step(mod({t},{tau:.7})-{lo:.7})*(1-step(mod({t},{tau:.7})-{hi:.7}))");
            for (_, i) in order {
                let before = p.c.created.len();
                emit_one(p, v, self.prims[i].1.clone())?;
                let ids: Vec<String> = p.c.created[before..].to_vec();
                for id in ids {
                    if let Some(o) = p.d.objects_mut().iter_mut().find(|o| o["id"] == id.as_str()) {
                        o["opacity"] = json!(opx);
                    }
                }
            }
        }
        Ok(())
    }
}

/// Number of slices of a full spin turn, each with its own back-to-front order.
pub(super) const SPIN_SLICES: usize = 12;

impl Prim {
    /// Depth (larger is nearer the viewer) when the picture is turned by `th` radians about the vertical axis.
    fn depth_at(&self, v: &View, th: f64) -> f64 {
        let (cp, sp) = (v.pitch.cos(), v.pitch.sin());
        let d = |m: M3| -(m.0 * th.sin() + m.1 * th.cos()) * cp + m.2 * sp;
        match self {
            Prim::Ball { m, .. } => d(*m),
            Prim::Stick { a3, b3, .. } => 0.5 * (d(v.m(*a3)) + d(v.m(*b3))),
            Prim::Poly { m, .. } if !m.is_empty() => m.iter().map(|q| d(*q)).sum::<f64>() / m.len() as f64,
            Prim::Poly { .. } => 0.0,
        }
    }
}

/// Draws one primitive (animated with the spin tracker when the view spins).
fn emit_one(p: &mut Pen, v: &View, pr: Prim) -> Result<()> {
    let tr = v.spin.clone();
    {
        {
            match pr {
                Prim::Ball { x, y, r, sym, m } => match &tr {
                    None => p.ball(x, y, r, &sym)?,
                    Some(t) => {
                        let n = p.nm("a") + "_ball";
                        let col = cpk(&sym);
                        let pts: Vec<[String; 2]> = (0..32)
                            .map(|i| {
                                let a = i as f64 * std::f64::consts::TAU / 32.0;
                                v.ex(&p.cd, m, (r * a.cos(), r * a.sin()), t)
                            })
                            .collect();
                        let edge = if p.look { col } else { "#e8eaed" };
                        let id = format!("{}_{n}", p.c.id);
                        p.c.add(p.d, json!({"id": id, "label": "tile", "type": "polygon", "on": p.c.wid, "closed": true, "color": edge, "width": if p.look { 1.0 } else { 1.5 }, "fill": col, "fill_opacity": 1.0, "points": pts}), false, p.t)?;
                    }
                },
                Prim::Stick { a, b, ord, a3, b3 } => {
                    let d = (b.0 - a.0).hypot(b.1 - a.1).max(1e-6);
                    let (ux, uy) = ((b.0 - a.0) / d, (b.1 - a.1) / d);
                    let (offs, w): (&[f64], f64) = match ord {
                        1 => (&[0.0], 9.0),
                        2 => (&[-6.0, 6.0], 5.0),
                        _ => (&[-9.0, 0.0, 9.0], 4.5),
                    };
                    let bd = mo::unit(mo::sub(b3, a3));
                    let r = if mo::cross(bd, [0.0, 0.0, 1.0]).iter().map(|x| x.abs()).fold(0.0, f64::max) > 0.2 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
                    let side = mo::unit(mo::cross(bd, r));
                    for off in offs {
                        let n = p.nm("s");
                        let pts: Vec<[String; 2]> = match &tr {
                            None => vec![p.cd.pt(a.0 - uy * off, a.1 + ux * off), p.cd.pt(b.0 - uy * off, b.1 + ux * off)],
                            Some(t) => {
                                let sh = |q: V3| v.ex(&p.cd, v.m([q[0] + side[0] * off / v.sc, q[1] + side[1] * off / v.sc, q[2] + side[2] * off / v.sc]), (0.0, 0.0), t);
                                vec![sh(a3), sh(b3)]
                            }
                        };
                        let id = p.c.line(p.d, &n, "bond", pts, "#c9d0dc", w, false, None, p.t)?;
                        if p.look {
                            set_style(p.d, &id, json!({"shadow": {"dx": 0, "dy": 2, "blur": 4, "color": "#000000", "opacity": 0.5}}));
                        }
                    }
                }
                Prim::Poly { pts, fill, op, m } => match &tr {
                    Some(t) if !m.is_empty() => {
                        let n = p.nm("p");
                        let ex: Vec<[String; 2]> = m.iter().map(|q| v.ex(&p.cd, *q, (0.0, 0.0), t)).collect();
                        let id = format!("{}_{n}", p.c.id);
                        p.c.add(p.d, json!({"id": id, "label": "tile", "type": "polygon", "on": p.c.wid, "closed": true, "color": fill, "width": 1.5, "fill": fill, "fill_opacity": op, "points": ex}), false, p.t)?;
                    }
                    _ => p.poly(&pts, &fill, op, &fill, 1.5)?,
                },
            }
        }
    }
    Ok(())
}

/// One ball of a free-standing 3D picture (view frame: x right, y away from the viewer, z up; radius in angstrom).
pub(super) struct Ball3 {
    pub pos: V3,
    pub sym: String,
    pub r: f64,
}

/// Balls and sticks `(i, j, order)` plus an optional translucent plane (its corners), fitted into `rect` and drawn back to front.
/// Returns the screen position of every ball and the scale (card px per angstrom).
#[allow(clippy::too_many_arguments)]
pub(super) fn draw3d(p: &mut Pen, balls: &[Ball3], sticks: &[(usize, usize, u8)], plane: &[V3], rect: [f64; 4], yaw: f64, pitch: f64) -> Result<(Vec<(f64, f64)>, f64)> {
    let mut pts: Vec<(V3, f64)> = balls.iter().map(|b| (b.pos, b.r)).collect();
    pts.extend(plane.iter().map(|q| (*q, 0.0)));
    let v = fit(&pts, rect, yaw, pitch, IDENT);
    let mut md = Model::new();
    for b in balls {
        let s = v.p(b.pos);
        md.prims.push((s.2, Prim::Ball { x: s.0, y: s.1, r: b.r * v.sc, sym: b.sym.clone(), m: v.m(b.pos) }));
    }
    for &(i, j, ord) in sticks {
        let (pa, pb) = (balls[i].pos, balls[j].pos);
        let d = mo::unit(mo::sub(pb, pa));
        let (ta, tb) = (0.8 * balls[i].r, 0.8 * balls[j].r);
        let q0 = [pa[0] + d[0] * ta, pa[1] + d[1] * ta, pa[2] + d[2] * ta];
        let q1 = [pb[0] - d[0] * tb, pb[1] - d[1] * tb, pb[2] - d[2] * tb];
        let (s0, s1) = (v.p(q0), v.p(q1));
        md.prims.push(((s0.2 + s1.2) / 2.0, Prim::Stick { a: (s0.0, s0.1), b: (s1.0, s1.1), ord, a3: q0, b3: q1 }));
    }
    if !plane.is_empty() {
        let sp: Vec<(f64, f64, f64)> = plane.iter().map(|q| v.p(*q)).collect();
        let depth = sp.iter().map(|q| q.2).sum::<f64>() / sp.len() as f64;
        md.prims.push((depth, Prim::Poly { pts: sp.iter().map(|q| (q.0, q.1)).collect(), fill: "#9fb0c8".into(), op: 0.16, m: vec![] }));
    }
    md.emit(p, &v)?;
    Ok((balls.iter().map(|b| { let s = v.p(b.pos); (s.0, s.1) }).collect(), v.sc))
}

fn model_points(m: &Mol, extra: f64) -> Vec<(V3, f64)> {
    let mut v: Vec<(V3, f64)> = m.atoms.iter().map(|a| (a.pos, ball_r(&a.el))).collect();
    if extra > 0.0 {
        // lobes reach beyond the centre atom
        let c = m.atoms[m.center].pos;
        for d in mo::lone_dirs(m, m.center) {
            v.push(([c[0] + d[0] * extra, c[1] + d[1] * extra, c[2] + d[2] * extra], 0.3));
        }
        for j in mo::neighbours(m, m.center) {
            let d = mo::unit(mo::sub(m.atoms[j].pos, c));
            v.push(([c[0] + d[0] * extra, c[1] + d[1] * extra, c[2] + d[2] * extra], 0.3));
        }
        for &(i, j, ord) in &m.bonds {
            if ord > 1 && (i == m.center || j == m.center) {
                for &k in &[i, j] {
                    for ax in mo::pi_axes(m, i, j).iter().take(ord as usize - 1) {
                        let c = m.atoms[k].pos;
                        for s in [-1.0, 1.0] {
                            v.push(([c[0] + s * ax[0] * extra, c[1] + s * ax[1] * extra, c[2] + s * ax[2] * extra], 0.3));
                        }
                    }
                }
            }
        }
    }
    v
}

fn flat_mol(m: &Mol) -> bool {
    m.atoms.iter().all(|a| a.pos[2].abs() < 1e-6)
}

fn linear_mol(m: &Mol) -> bool {
    m.atoms.iter().all(|a| a.pos[1].abs() < 1e-6 && a.pos[2].abs() < 1e-6)
}

fn angle_text(m: &Mol, deg: f64) -> String {
    let near = |a: f64, b: f64| (a - b).abs() < 0.6;
    if let Some(r) = m.real_angle {
        if near(deg, 109.47) || near(deg, 120.0) {
            return format!("{}°", num(r, 1));
        }
    }
    format!("{}°", num((deg * 2.0).round() / 2.0, 1))
}

/// Angle arcs and chips at the centre atom, drawn over the model.
fn angle_marks(p: &mut Pen, m: &Mol, v: &View, c: usize, max: usize) -> Result<()> {
    let mut list = mo::angles(m, c);
    if list.len() > 1 {
        list.retain(|a| (a.0 - 180.0).abs() > 0.5);
    }
    list.truncate(max);
    let o = m.atoms[c].pos;
    let mut labels: Vec<(f64, f64, String)> = vec![];
    let nb = mo::neighbours(m, c);
    for (deg, i0, j0) in list {
        // of the bond pairs with this angle, draw the one whose sector shows biggest on screen (not edge-on, not hidden)
        let sector = |i: usize, j: usize| -> f64 {
            let (a, b) = (mo::unit(mo::sub(m.atoms[i].pos, o)), mo::unit(mo::sub(m.atoms[j].pos, o)));
            let w = deg.to_radians();
            if w.sin().abs() < 1e-6 {
                return 0.0;
            }
            let mut pts = vec![v.p(o)];
            for k in 0..=8 {
                let t = k as f64 / 8.0;
                let (s1, s2) = (((1.0 - t) * w).sin() / w.sin(), (t * w).sin() / w.sin());
                pts.push(v.p([o[0] + a[0] * s1 + b[0] * s2, o[1] + a[1] * s1 + b[1] * s2, o[2] + a[2] * s1 + b[2] * s2]));
            }
            let mut area = 0.0;
            for k in 0..pts.len() {
                let (p0, p1) = (pts[k], pts[(k + 1) % pts.len()]);
                area += p0.0 * p1.1 - p1.0 * p0.1;
            }
            area.abs() / 2.0
        };
        let (mut i, mut j, mut best) = (i0, j0, sector(i0, j0));
        for (x, &p) in nb.iter().enumerate() {
            for &q in nb.iter().skip(x + 1) {
                if (mo::angle(m, p, c, q) - deg).abs() < 0.3 {
                    let sc = sector(p, q);
                    if sc > best + 1e-9 {
                        (i, j, best) = (p, q, sc);
                    }
                }
            }
        }
        let (a, b) = (mo::unit(mo::sub(m.atoms[i].pos, o)), mo::unit(mo::sub(m.atoms[j].pos, o)));
        let r = if deg > 170.0 { 0.0 } else { 0.62 };
        if r > 0.0 {
            let w = deg.to_radians();
            let pts: Vec<(f64, f64)> = (0..=16)
                .map(|k| {
                    let t = k as f64 / 16.0;
                    // spherical interpolation
                    let s = ((1.0 - t) * w).sin() / w.sin();
                    let s2 = (t * w).sin() / w.sin();
                    let q = [o[0] + r * (a[0] * s + b[0] * s2), o[1] + r * (a[1] * s + b[1] * s2), o[2] + r * (a[2] * s + b[2] * s2)];
                    let sp = v.p(q);
                    (sp.0, sp.1)
                })
                .collect();
            p.line(&pts, C_DOWN, 3.0)?;
        }
        let bis = mo::unit([a[0] + b[0], a[1] + b[1], a[2] + b[2]]);
        let bis = if mo::len([a[0] + b[0], a[1] + b[1], a[2] + b[2]]) < 1e-6 { mo::unit(mo::cross(a, [0.0, 0.0, 1.0])) } else { bis };
        let rl = if deg > 170.0 { 0.95 } else { 1.05 };
        let q = v.p([o[0] + bis[0] * rl, o[1] + bis[1] * rl, o[2] + bis[2] * rl]);
        let c0 = v.p(o);
        // screen segments of the bonds at the centre and the labels placed so far
        let segs: Vec<((f64, f64), (f64, f64))> = mo::neighbours(m, c).iter().map(|&j| {
            let q = v.p(m.atoms[j].pos);
            ((c0.0, c0.1), (q.0, q.1))
        }).collect();
        let dist_seg = |pt: (f64, f64), s: &((f64, f64), (f64, f64))| -> f64 {
            let (ax, ay) = (s.1 .0 - s.0 .0, s.1 .1 - s.0 .1);
            let l2 = (ax * ax + ay * ay).max(1e-9);
            let t = (((pt.0 - s.0 .0) * ax + (pt.1 - s.0 .1) * ay) / l2).clamp(0.0, 1.0);
            (pt.0 - (s.0 .0 + t * ax)).hypot(pt.1 - (s.0 .1 + t * ay))
        };
        let score = |pt: (f64, f64), labels: &Vec<(f64, f64, String)>| -> f64 {
            let mut sc = segs.iter().map(|s| dist_seg(pt, s)).fold(f64::MAX, f64::min);
            for l in labels {
                sc = sc.min(((pt.0 - l.0).abs() - 30.0).max((pt.1 - l.1).abs() - 14.0) + 20.0);
            }
            sc.min((pt.0 - c0.0).hypot(pt.1 - c0.1) - 40.0 + 24.0)
        };
        let mut best = (q.0, q.1);
        let mut best_s = score(best, &labels);
        if best_s < 36.0 {
            for r in [90.0, 120.0] {
                for k in 0..16 {
                    let th = (k as f64 * 22.5).to_radians();
                    let cand = (c0.0 + r * th.cos(), c0.1 + r * th.sin());
                    let sc = score(cand, &labels) - r * 0.05;
                    if sc > best_s {
                        best_s = sc;
                        best = cand;
                    }
                }
            }
        }
        labels.push((best.0, best.1, angle_text(m, deg)));
    }
    for (x, y, t) in labels {
        p.chip(&t, x, y, 22.0, C_DOWN)?;
    }
    Ok(())
}

fn legend(p: &mut Pen, m: &Mol, x0: f64, y: f64) -> Result<()> {
    let mut seen: Vec<&str> = vec![];
    for a in &m.atoms {
        if !seen.contains(&a.el.as_str()) {
            seen.push(&a.el);
        }
    }
    let mut x = x0;
    for s in seen {
        p.circle(x + 10.0, y, 10.0, cpk(s), 1.0, "#e8eaed", 1.5)?;
        p.txt(s, x + 28.0, y, 22.0, "#e8eaed", "left")?;
        x += 40.0 + tw(s, 22.0);
    }
    Ok(())
}

/// The default look at a molecule: yaw, pitch (degrees) and the rotation that stands it up so that its 3D shape shows at a glance:
/// bent molecules face the viewer with the apex up, pyramids stand on their base seen side-on, planar ones are tilted toward the viewer.
fn default_view(m: &Mol, yaw: Option<f64>, pitch: Option<f64>) -> (f64, f64, [V3; 3]) {
    let c = m.center;
    let nb = mo::neighbours(m, c);
    let dir = |j: usize| mo::unit(mo::sub(m.atoms[j].pos, m.atoms[c].pos));
    let basis = |up: V3, face: V3| -> [V3; 3] {
        let z = mo::unit(up);
        let f = mo::sub(face, [z[0] * mo::dot(face, z), z[1] * mo::dot(face, z), z[2] * mo::dot(face, z)]);
        let y = mo::unit([-f[0], -f[1], -f[2]]);
        [mo::cross(y, z), y, z]
    };
    let (e, x) = (m.atoms[c].lp as usize, nb.len());
    let (dy, dp, rot) = if linear_mol(m) {
        (25.0, 15.0, IDENT)
    } else if x == 2 && e > 0 && e < 3 {
        let (b1, b2) = (dir(nb[0]), dir(nb[1]));
        let n = mo::cross(b1, b2);
        if mo::len(n) < 1e-6 {
            (25.0, 20.0, IDENT)
        } else {
            let up = [-(b1[0] + b2[0]), -(b1[1] + b2[1]), -(b1[2] + b2[2])];
            // two lone pairs stand out of the molecular plane: turn it to show them on both sides
            if e == 2 {
                (50.0, 18.0, basis(up, n))
            } else {
                (22.0, 12.0, basis(up, n))
            }
        }
    } else if x == 3 && e == 1 {
        let s = nb.iter().fold([0.0; 3], |a, &j| [a[0] + dir(j)[0], a[1] + dir(j)[1], a[2] + dir(j)[2]]);
        (30.0, 14.0, basis([-s[0], -s[1], -s[2]], dir(nb[0])))
    } else if matches!((x, e), (4, 1) | (3, 2) | (5, 1)) {
        // the lone pairs lie in the equatorial plane: turn it so they point sideways, not at the viewer
        (if (x, e) == (4, 1) { 75.0 } else { 55.0 }, 25.0, IDENT)
    } else if (x, e) == (5, 0) {
        // the axial atom behind an equatorial one hides it at the plain angle: turn the equator open
        (50.0, 25.0, IDENT)
    } else if flat_mol(m) {
        (25.0, 55.0, IDENT)
    } else if m.atoms.len() >= 6 {
        (25.0, 36.0, IDENT)
    } else {
        (25.0, 30.0, IDENT)
    };
    (yaw.unwrap_or(dy), pitch.unwrap_or(dp), rot)
}

fn vsepr_pic(p: &mut Pen, m: &Mol, view: (f64, f64, [V3; 3]), spin: Option<&str>, w: f64, h: f64) -> Result<()> {
    let rect = [50.0, 70.0, w - 50.0, h - 90.0];
    let mut v = fit(&model_points(m, 0.85), rect, view.0, view.1, view.2);
    v.spin = spin.map(String::from);
    let mut md = Model::new();
    let c = m.center;
    let o = m.atoms[c].pos;
    for d in mo::lone_dirs(m, c) {
        md.lobe(&v, o, d, 0.85, 0.27, "#ffd166", 0.5);
    }
    md.ball_stick(m, &v, 0.62);
    md.emit(p, &v)?;
    if spin.is_none() {
        angle_marks(p, m, &v, c, 2)?;
    }
    legend(p, m, 28.0, 40.0)
}

// ------------------------------------------------------------------ the tool

/// The spin clock: a tracker (radians) that turns once every `period` seconds from the reveal on, for the whole hold.
fn spin_clock(d: &mut Doc, tr: &str, start: f64, hold: f64, period: f64) -> Result<()> {
    ensure_tracker(d, tr, 0.0)?;
    let dur = 0.8 + hold;
    let aid = action_id(d, &format!("{tr}_turn"));
    d.timeline_mut().push(json!({"id": aid, "action": "tween", "tracker": tr, "from": 0.0, "to": std::f64::consts::TAU * dur / period, "start": start, "duration": dur, "ease": "linear"}));
    Ok(())
}

fn build_custom(a: &MolArgs) -> Result<Mol> {
    let atoms = a.atoms.as_ref().ok_or_else(|| ToolError("give `molecule` or `atoms` and `bonds`".into()))?;
    let bonds = a.bonds.clone().unwrap_or_default();
    if atoms.is_empty() || atoms.len() > 40 {
        return Err(ToolError("a custom molecule has 1 to 40 atoms".into()));
    }
    let mut out = Mol { key: a.name.clone().unwrap_or_else(|| "custom".into()), name: a.name.clone().unwrap_or_else(|| "custom".into()), tex: String::new(), charge: 0, atoms: vec![], bonds: vec![], center: 0, real_angle: None, exception: false, skel: vec![], condensed: String::new() };
    for b in &bonds {
        if b[0] >= atoms.len() || b[1] >= atoms.len() || b[0] == b[1] || !(1..=3).contains(&b[2]) {
            return Err(ToolError(format!("bond {:?} must be [i, j, order] with two different atoms of the list and order 1 to 3", b)));
        }
        out.bonds.push((b[0], b[1], b[2] as u8));
    }
    for at in atoms {
        if mo::valence(&at.el).is_none() {
            return Err(ToolError(format!("unknown element `{}`", at.el)));
        }
        let (x, y, z) = (fin(at.x, "x")?, fin(at.y, "y")?, fin(at.z.unwrap_or(0.0), "z")?);
        out.atoms.push(mo::Atom { el: at.el.clone(), pos: [x, y, z], xy: [x, y], lp: 0, fc: 0 });
        out.skel.push([x, y]);
    }
    for (i, at) in atoms.iter().enumerate() {
        let bs = mo::bond_sum(&out, i);
        let lp = at.lp.unwrap_or(if at.el == "H" { 0 } else { ((8 - 2 * bs).max(0) / 2) as u8 });
        out.atoms[i].lp = lp;
        out.atoms[i].fc = at.fc.unwrap_or(0);
        if at.fc.is_none() {
            out.atoms[i].fc = mo::formal_charge(&out, i) as i8;
        }
    }
    let total: i32 = out.atoms.iter().map(|a| a.fc as i32).sum();
    if let Some(c) = a.charge {
        if c as i32 != total {
            return Err(ToolError(format!("charge {c} does not match the formal charges (they sum to {total})")));
        }
    }
    out.charge = total as i8;
    out.center = (0..atoms.len()).max_by_key(|&i| (mo::neighbours(&out, i).len(), atoms.len() - i)).unwrap_or(0);
    // formula
    let mut counts: Vec<(String, usize)> = vec![];
    for at in atoms {
        match counts.iter_mut().find(|c| c.0 == at.el) {
            Some(c) => c.1 += 1,
            None => counts.push((at.el.clone(), 1)),
        }
    }
    counts.sort_by_key(|c| (if c.0 == "C" { 0 } else if c.0 == "H" { 1 } else { 2 }, c.0.clone()));
    let f: String = counts.iter().map(|c| if c.1 > 1 { format!("{}{}", c.0, c.1) } else { c.0.clone() }).collect();
    out.key = f.clone();
    out.tex = format!("\\ce{{{f}{}}}", if total == 0 { String::new() } else { charge_text(total).replace('2', "^2").replace('3', "^3") });
    out.condensed = format!("\\mathrm{{{f}}}");
    Ok(out)
}

fn molecule(a: &MolArgs) -> Result<Mol> {
    let mut m = match (&a.molecule, &a.atoms) {
        (Some(_), Some(_)) => return Err(ToolError("give `molecule` or `atoms`, not both".into())),
        (Some(q), None) => mo::find(q).ok_or_else(|| ToolError(format!("unknown molecule `{q}` ({}): or give custom `atoms` and `bonds`", mo::names())))?,
        (None, Some(_)) => build_custom(a)?,
        (None, None) => mo::find("H2O").unwrap(),
    };
    if let Some(c) = a.center {
        if c >= m.atoms.len() {
            return Err(ToolError(format!("center {c} is not an atom (0 to {})", m.atoms.len() - 1)));
        }
        m.center = c;
    }
    Ok(m)
}

fn shape_of(m: &Mol) -> Result<mo::Shape> {
    mo::shape(m, m.center).ok_or_else(|| ToolError(format!("atom {} ({}) has an electron-domain count outside the VSEPR table", m.center, m.atoms[m.center].el)))
}

/// Scaffold like `draw` with a chosen card split.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw2<F>(s: &mut Session, frac: f64, cm: &Common, id: &str, wid: &str, ttl: &str, lines: &[(String, &str)], fade: bool, data: &mut serde_json::Value, body: F) -> Result<Vec<String>>
where
    F: FnOnce(&mut Ctx, &mut Doc, &Card, f64, bool) -> Result<()>,
{
    let mut created = vec![];
    s.edit(|d| {
        let (su, mut c, l, _r) = frame(d, cm, id, wid, ttl, lines, frac)?;
        body(&mut c, d, &l, su.start, su.look)?;
        if su.look {
            auto_look(d, &c.created, &["_ball"]);
        }
        created = finish(d, &c, &su, fade, data);
        Ok(())
    })?;
    Ok(created)
}

fn chem_molecule(s: &mut Session, a: MolArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "mol".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let hold = fin(a.hold.unwrap_or(5.0), "hold")?;
    if hold <= 0.0 {
        return Err(ToolError("hold must be positive".into()));
    }
    let mode = a.mode.clone().unwrap_or_else(|| "lewis".into()).to_lowercase();
    if !["lewis", "skeletal", "vsepr", "hybrid", "polarity"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (`lewis`, `skeletal`, `vsepr`, `hybrid` or `polarity`)")));
    }
    let only = |given: bool, name: &str, ms: &[&str]| -> Result<()> {
        if given && !ms.contains(&mode.as_str()) {
            return Err(ToolError(format!("{name} is for mode {} only", ms.iter().map(|m| format!("`{m}`")).collect::<Vec<_>>().join(" or "))));
        }
        Ok(())
    };
    only(a.resonance.is_some(), "resonance", &["lewis"])?;
    only(a.condensed.is_some() || a.structural.is_some(), "condensed and structural", &["skeletal"])?;
    only(a.gallery.is_some(), "gallery", &["vsepr"])?;
    only(a.yaw.is_some() || a.pitch.is_some(), "yaw and pitch", &["vsepr", "hybrid", "polarity"])?;
    only(a.spin.is_some() || a.period.is_some(), "spin and period", &["vsepr", "hybrid"])?;
    let spin = a.spin.unwrap_or(false);
    if a.period.is_some() && !spin {
        return Err(ToolError("period is for `spin: true`".into()));
    }
    if spin && a.gallery.unwrap_or(false) {
        return Err(ToolError("spin turns one molecule: leave `gallery` out".into()));
    }
    let period = fin(a.period.unwrap_or(8.0), "period")?;
    if spin && !(0.5..=120.0).contains(&period) {
        return Err(ToolError("period must be between 0.5 and 120 seconds".into()));
    }
    // a spinning picture holds for at least one full turn
    let hold = if spin { hold.max(period) } else { hold };
    for (v, what) in [(a.yaw, "yaw"), (a.pitch, "pitch")] {
        if let Some(x) = v {
            fin(x, what)?;
        }
    }
    if let Some(pt) = a.pitch {
        if !(-89.0..=89.0).contains(&pt) {
            return Err(ToolError("pitch must be between -89 and 89 degrees".into()));
        }
    }
    let cm = Common { wid: &wid, hold, rect: a.rect, size: a.size, style: &a.style, start: a.start };
    let fade = a.fade_out.unwrap_or(false);
    let _ = pos;
    let mut data = json!({"mode": mode});
    let spin_tr: Option<String> = if spin { Some(format!("{id}_spin")) } else { None };
    if spin {
        data["spin_period"] = json!(period);
        data["spin_tracker"] = json!(format!("{id}_spin"));
    }
    let created;
    let summary;

    if a.gallery.unwrap_or(false) {
        if a.molecule.is_some() || a.atoms.is_some() {
            return Err(ToolError("gallery shows the five electron geometries: leave `molecule` and `atoms` out".into()));
        }
        let five = ["BeCl2", "BF3", "CH4", "PCl5", "SF6"];
        let names = ["linear", "trigonal planar", "tetrahedral", "trigonal bipyramidal", "octahedral"];
        let doms = [2, 3, 4, 5, 6];
        let angs = ["180°", "120°", "109.5°", "90°, 120°", "90°"];
        let (yaw, pitch) = (a.yaw.unwrap_or(25.0), a.pitch.unwrap_or(30.0));
        data["geometries"] = json!(names);
        let lines: Vec<(String, &str)> = (0..5).map(|i| (format!("{} domains: {} ({})", doms[i], names[i], angs[i]), [C_UP, C_DOWN, GREEN, RED, TXT][i])).collect();
        created = draw2(s, 0.30, &cm, &id, &wid, "Electron geometries", &lines, fade, &mut data, |c, d, l, t, look| {
            let mut p = Pen { c, d, cd: *l, t, k: 0, look };
            let (w, h) = (l.w(), l.h());
            // three cells on the top row, two below
            let cells = [(0.0, 0), (1.0, 0), (2.0, 0), (0.5, 1), (1.5, 1)];
            let (cw, ch) = ((w - 28.0) / 3.0, (h - 80.0) / 2.0);
            for (k, (cx, row)) in cells.iter().enumerate() {
                let m = mo::find(five[k]).unwrap();
                let x0 = 14.0 + cx * cw;
                let y0 = 14.0 + (1 - row) as f64 * ch;
                let rect = [x0 + 10.0, y0 + 64.0, x0 + cw - 10.0, y0 + ch - 6.0];
                let v = fit(&model_points(&m, 0.0), rect, yaw, pitch, IDENT);
                let mut md = Model::new();
                md.ball_stick(&m, &v, 0.62);
                md.emit(&mut p, &v)?;
                p.txt(names[k], x0 + cw / 2.0, y0 + 40.0, 22.0, "#e8eaed", "center")?;
                p.txt(angs[k], x0 + cw / 2.0, y0 + 14.0, 20.0, C_DOWN, "center")?;
            }
            Ok(())
        })?;
        summary = format!("Gallery `{id}`: the five electron geometries");
        return Ok(Outcome::new(summary).created(created).data(data));
    }

    let m = molecule(&a)?;
    let (ve, vd) = mo::electrons(&m);
    data["molecule"] = json!(m.key);
    data["name"] = json!(m.name);
    data["charge"] = json!(m.charge);
    data["valence_electrons"] = json!(ve);
    match mode.as_str() {
        "lewis" => {
            let res = a.resonance.unwrap_or(false);
            let fm = mo::forms(&m);
            data["resonance_forms"] = json!(fm.len());
            if res && fm.len() < 2 {
                return Err(ToolError(format!("{} has no resonance forms: try NO3-, CO3^2-, O3 or C6H6", m.key)));
            }
            let bonding: i32 = m.bonds.iter().map(|b| b.2 as i32).sum();
            let lone: i32 = m.atoms.iter().map(|x| x.lp as i32).sum();
            let fcs: Vec<i32> = (0..m.atoms.len()).map(|i| mo::formal_charge(&m, i)).collect();
            let odd: Vec<usize> = (0..m.atoms.len()).filter(|&i| !mo::octet_ok(&m, i)).collect();
            data["bonding_pairs"] = json!(bonding);
            data["lone_pairs"] = json!(lone);
            data["electrons_drawn"] = json!(vd);
            data["formal_charges"] = json!(fcs);
            data["octet_exceptions"] = json!(odd.iter().map(|&i| m.atoms[i].el.clone()).collect::<Vec<_>>());
            let mut lines: Vec<(String, &str)> = head(&m, "");
            lines.extend([
                (format!("valence electrons: {ve}"), C_DOWN),
                (format!("bonding pairs: {bonding}"), C_UP),
                (format!("lone pairs: {lone}"), C_DOWN),
                (format!("{ve} = 2 x {bonding} + 2 x {lone}"), C_DIM),
            ]);
            let shown: Vec<String> = (0..m.atoms.len()).filter(|&i| fcs[i] != 0).map(|i| format!("{} {}", m.atoms[i].el, charge_text(fcs[i]))).collect();
            lines.push((if shown.is_empty() { "all formal charges 0".into() } else { format!("formal charges: {}", shown.join(", ")) }, GREEN));
            if odd.is_empty() {
                lines.push(("every atom has its octet (H: 2)".into(), GREEN));
            } else {
                lines.push((format!("{} has {} electrons: octet exception", m.atoms[odd[0]].el, mo::shell(&m, odd[0])), RED));
            }
            if fm.len() > 1 {
                lines.push((format!("{} resonance forms", fm.len()), C_UP));
            }
            let size = if res { 30.0 } else { 38.0 };
            created = draw2(s, if res { 0.24 } else { 0.30 }, &cm, &id, &wid, &ttl("Lewis structure", &m), &lines, fade, &mut data, |c, d, l, t, look| {
                let mut p = Pen { c, d, cd: *l, t, k: 0, look };
                let (w, h) = (l.w(), l.h());
                if res {
                    let n = fm.len() as f64;
                    let gap = 56.0;
                    let cw = (w - 28.0 - gap * (n - 1.0)) / n;
                    for (k, f) in fm.iter().enumerate() {
                        let mm = mo::with_form(&m, f);
                        let x0 = 14.0 + k as f64 * (cw + gap);
                        lewis(&mut p, &mm, [x0, 60.0, x0 + cw, h - 80.0], &LewisOpts { size, dots: true, brackets: true })?;
                        if k + 1 < fm.len() {
                            p.txt("↔", x0 + cw + gap / 2.0, h / 2.0 - 10.0, 40.0, C_DOWN, "center")?;
                        }
                    }
                } else {
                    lewis(&mut p, &m, [20.0, 40.0, w - 20.0, h - 70.0], &LewisOpts { size, dots: true, brackets: true })?;
                }
                Ok(())
            })?;
            summary = format!("Lewis `{id}`: {} with {ve} valence electrons{}", m.key, if res { format!(", {} resonance forms", fm.len()) } else { String::new() });
        }
        "skeletal" => {
            if m.skel.is_empty() {
                return Err(ToolError(format!("skeletal is for organic molecules: {} has no line-angle layout (try C2H4, C2H2, C2H6, CH3OH, CH3COOH, C6H6, HCN or custom atoms with carbon)", m.key)));
            }
            if !m.atoms.iter().any(|x| x.el == "C") {
                return Err(ToolError("skeletal is for organic molecules: the molecule needs a carbon atom".into()));
            }
            let (cond, strc) = (a.condensed.unwrap_or(false), a.structural.unwrap_or(false));
            let np = 1 + cond as usize + strc as usize;
            data["condensed"] = json!(cond);
            data["structural"] = json!(strc);
            let hv = heavy(&m);
            data["heavy_atoms"] = json!(hv.len());
            data["hydrogens"] = json!(m.atoms.len() - hv.len());
            let mut lines: Vec<(String, &str)> = head(&m, "");
            lines.extend([
                (format!("{} heavy atoms, {} H", hv.len(), m.atoms.len() - hv.len()), C_DOWN),
                ("each corner and end is a carbon".into(), C_UP),
                ("hydrogens on carbon are implicit".into(), C_UP),
                (format!("{} sigma bonds, {} pi", mo::sigma_bonds(&m), mo::pi_bonds(&m)), GREEN),
            ]);
            let cond_tex = m.condensed.clone();
            created = draw2(s, 0.30, &cm, &id, &wid, &ttl("Skeletal formula", &m), &lines, fade, &mut data, |c, d, l, t, look| {
                let mut p = Pen { c, d, cd: *l, t, k: 0, look };
                let (w, h) = (l.w(), l.h());
                let pw = (w - 28.0) / np as f64;
                let mut k = 0;
                let rect = |k: usize| [14.0 + k as f64 * pw, 40.0, 14.0 + (k + 1) as f64 * pw, h - 70.0];
                skeletal(&mut p, &m, rect(k))?;
                p.txt("skeletal", 14.0 + pw * (k as f64 + 0.5), 52.0, 20.0, C_DIM, "center")?;
                k += 1;
                if cond {
                    let r = rect(k);
                    p.math(&cond_tex, (r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0 + 14.0, 44.0, "#ffffff", "center")?;
                    p.txt("condensed", 14.0 + pw * (k as f64 + 0.5), 52.0, 20.0, C_DIM, "center")?;
                    k += 1;
                }
                if strc {
                    let r = rect(k);
                    lewis(&mut p, &m, [r[0], r[1] + 20.0, r[2], r[3]], &LewisOpts { size: 28.0, dots: false, brackets: false })?;
                    p.txt("structural", 14.0 + pw * (k as f64 + 0.5), 52.0, 20.0, C_DIM, "center")?;
                }
                Ok(())
            })?;
            summary = format!("Skeletal `{id}`: {}", m.name);
        }
        "vsepr" | "hybrid" | "polarity" => {
            let sh = shape_of(&m)?;
            let view = default_view(&m, a.yaw, a.pitch);
            let (yaw, pitch) = (view.0, view.1);
            let c = m.center;
            let angs = mo::angles(&m, c);
            let cel = m.atoms[c].el.clone();
            data["center"] = json!(c);
            data["class"] = json!(sh.class);
            data["bonding_domains"] = json!(sh.x);
            data["lone_pairs_on_center"] = json!(sh.e);
            data["electron_geometry"] = json!(sh.electron);
            data["molecular_geometry"] = json!(sh.molecular);
            data["angles"] = json!(angs.iter().map(|x| x.0).collect::<Vec<_>>());
            data["bond_angle_labels"] = json!(angs.iter().map(|x| angle_text(&m, x.0)).collect::<Vec<_>>());
            data["yaw"] = json!(yaw);
            data["pitch"] = json!(pitch);
            if mode == "vsepr" {
                let mut lines: Vec<(String, &str)> = head(&m, &format!(", centre {cel}"));
                lines.extend([
                    (format!("class {}", sh.class), C_DOWN),
                    (format!("{} bonding + {} lone: {} domains", sh.x, sh.e, sh.x + sh.e), TXT),
                    (format!("electron geometry: {}", sh.electron), C_UP),
                    (format!("molecular geometry: {}", sh.molecular), GREEN),
                    (format!("ideal angle: {}", sh.ideal), C_DIM),
                ]);
                if let Some(r) = m.real_angle {
                    lines.push((format!("measured: {}°, lone pairs squeeze the bonds", num(r, 1)), C_DOWN));
                } else if sh.e > 0 {
                    lines.push(("lone pairs squeeze the bonds closer".into(), C_DOWN));
                }
                created = draw2(s, 0.30, &cm, &id, &wid, &ttl("VSEPR", &m), &lines, fade, &mut data, |c, d, l, t, look| {
                    if let Some(tr) = &spin_tr {
                        spin_clock(d, tr, t, hold, period)?;
                    }
                    let mut p = Pen { c, d, cd: *l, t, k: 0, look };
                    let (w, h) = (l.w(), l.h());
                    vsepr_pic(&mut p, &m, view, spin_tr.as_deref(), w, h)?;
                    p.txt(&sh.class, w - 28.0, h - 42.0, 34.0, C_DOWN, "right")?;
                    p.txt(sh.molecular, w - 28.0, h - 78.0, 22.0, "#e8eaed", "right")?;
                    Ok(())
                })?;
                summary = format!("VSEPR `{id}`: {} is {}, {}", m.key, sh.class, sh.molecular);
            } else if mode == "hybrid" {
                if sh.x < 2 {
                    return Err(ToolError(format!("hybridisation needs a central atom with at least two bonded atoms: {} has none", m.key)));
                }
                let (sg, pi) = (mo::sigma_bonds(&m), mo::pi_bonds(&m));
                data["hybridisation"] = json!(sh.hybrid);
                data["sigma_bonds"] = json!(sg);
                data["pi_bonds"] = json!(pi);
                let multi: Vec<String> = m
                    .bonds
                    .iter()
                    .filter(|b| b.2 > 1)
                    .map(|b| format!("{}{}{}: 1 sigma + {} pi", m.atoms[b.0].el, if b.2 == 2 { "=" } else { "#" }, m.atoms[b.1].el, b.2 - 1))
                    .collect();
                data["multiple_bonds"] = json!(multi);
                let mut lines: Vec<(String, &str)> = head(&m, &format!(", centre {cel}"));
                lines.extend([
                    (format!("{} bonded atoms + {} lone pair{}", sh.x, sh.e, if sh.e == 1 { "" } else { "s" }), TXT),
                    (format!("{} domains: {}", sh.x + sh.e, sh.hybrid), C_DOWN),
                    (format!("{} hybrid orbitals ({})", sh.x + sh.e, sh.electron), C_UP),
                    (format!("{sg} sigma, {pi} pi bonds"), GREEN),
                ]);
                for t in &multi {
                    lines.push((t.clone(), C_DIM));
                }
                created = draw2(s, 0.30, &cm, &id, &wid, &format!("\\text{{Hybridisation {} on {cel}: }}{}", sh.hybrid, m.tex), &lines, fade, &mut data, |c, d, l, t, look| {
                    if let Some(tr) = &spin_tr {
                        spin_clock(d, tr, t, hold, period)?;
                    }
                    let mut p = Pen { c, d, cd: *l, t, k: 0, look };
                    let (w, h) = (l.w(), l.h());
                    let rect = [50.0, 70.0, w - 50.0, h - 90.0];
                    let mut v = fit(&model_points(&m, 1.15), rect, view.0, view.1, view.2);
                    v.spin = spin_tr.clone();
                    let mut md = Model::new();
                    let mut atoms_lobed = vec![c_idx(&m)];
                    for b in &m.bonds {
                        if b.2 > 1 && (b.0 == m.center || b.1 == m.center) {
                            let other = if b.0 == m.center { b.1 } else { b.0 };
                            if m.atoms[other].lp == 0 && !atoms_lobed.contains(&other) {
                                atoms_lobed.push(other);
                            }
                        }
                    }
                    for &k in &atoms_lobed {
                        let o = m.atoms[k].pos;
                        let mut dirs: Vec<V3> = mo::neighbours(&m, k).iter().map(|&j| mo::unit(mo::sub(m.atoms[j].pos, o))).collect();
                        let lps = mo::lone_dirs(&m, k);
                        for dv in &dirs {
                            md.lobe(&v, o, *dv, 1.05, 0.30, "#4dd0e1", 0.5);
                            md.lobe(&v, o, [-dv[0], -dv[1], -dv[2]], 0.32, 0.14, "#4dd0e1", 0.3);
                        }
                        for dv in lps.iter() {
                            md.lobe(&v, o, *dv, 1.05, 0.30, "#ffd166", 0.5);
                        }
                        dirs.clear();
                    }
                    // pi lobes: p orbitals above and below each multiple bond, on both atoms
                    for &(i, j, ord) in &m.bonds {
                        if ord > 1 && atoms_lobed.contains(&i) | atoms_lobed.contains(&j) {
                            for ax in mo::pi_axes(&m, i, j).iter().take(ord as usize - 1) {
                                for &k in &[i, j] {
                                    for sgn in [-1.0, 1.0] {
                                        md.lobe(&v, m.atoms[k].pos, [sgn * ax[0], sgn * ax[1], sgn * ax[2]], 0.9, 0.27, "#c77dff", 0.55);
                                    }
                                }
                            }
                        }
                    }
                    md.ball_stick(&m, &v, 0.55);
                    md.emit(&mut p, &v)?;
                    // legend
                    let mut x = 28.0;
                    for (txt_, col) in [("sigma (sp lobes)", "#4dd0e1"), ("lone pair", "#ffd166"), ("pi (p lobes)", "#c77dff")] {
                        if txt_.starts_with("pi") && pi == 0 {
                            continue;
                        }
                        if txt_ == "lone pair" && sh.e == 0 {
                            continue;
                        }
                        p.circle(x + 10.0, 40.0, 10.0, col, 0.7, col, 1.5)?;
                        p.txt(txt_, x + 28.0, 40.0, 20.0, "#e8eaed", "left")?;
                        x += 56.0 + tw(txt_, 20.0);
                    }
                    p.txt(sh.hybrid, w - 28.0, h - 42.0, 38.0, C_DOWN, "right")?;
                    Ok(())
                })?;
                summary = format!("Hybridisation `{id}`: {} on {cel} is {}, {sg} sigma and {pi} pi", m.key, sh.hybrid);
            } else {
                let dips = mo::bond_dipoles(&m);
                let net = mo::net_dipole(&m);
                let nl = mo::len(net);
                let polar = mo::is_polar(&m);
                data["net_dipole_en"] = json!(nl);
                data["polar"] = json!(polar);
                data["bond_dipoles"] = json!(dips.iter().map(|&(i, j, dl)| json!({"from": m.atoms[i].el, "to": m.atoms[j].el, "delta_en": (dl * 100.0).round() / 100.0})).collect::<Vec<_>>());
                let mut lines: Vec<(String, &str)> = head(&m, &format!(", {}", sh.molecular));
                let mut seen: Vec<String> = vec![];
                for &(i, j, dl) in &dips {
                    let key = format!("{}-{}", m.atoms[i].el, m.atoms[j].el);
                    if !seen.contains(&key) {
                        seen.push(key.clone());
                        lines.push((format!("{key}: {} - {} = {}", num(mo::en(&m.atoms[j].el), 2), num(mo::en(&m.atoms[i].el), 2), num(dl, 2)), C_DOWN));
                    }
                }
                if polar && mo::len(mo::bond_dipoles(&m).iter().fold([0.0; 3], |s2, &(i, j, dl)| [s2[0] + mo::unit(mo::sub(m.atoms[j].pos, m.atoms[i].pos))[0] * dl, s2[1] + mo::unit(mo::sub(m.atoms[j].pos, m.atoms[i].pos))[1] * dl, s2[2] + mo::unit(mo::sub(m.atoms[j].pos, m.atoms[i].pos))[2] * dl])) < 0.05 {
                    lines.push((format!("the bonds are non-polar, but the lone pair on {cel} makes the shape lopsided"), C_DOWN));
                    data["dipole_from_lone_pair"] = json!(true);
                }
                lines.push((format!("net dipole {}", if polar { num(nl, 2) } else { "= 0".into() }), if polar { RED } else { GREEN }));
                lines.push((if polar { format!("polar: the {} shape does not cancel", sh.molecular) } else { "non-polar: the dipoles cancel".into() }, if polar { RED } else { GREEN }));
                created = draw2(s, 0.30, &cm, &id, &wid, &ttl("Polarity", &m), &lines, fade, &mut data, |c, d, l, t, look| {
                    let mut p = Pen { c, d, cd: *l, t, k: 0, look };
                    let (w, h) = (l.w(), l.h());
                    let rect = [50.0, 70.0, w - 260.0, h - 90.0];
                    let v = fit(&model_points(&m, 0.0), rect, view.0, view.1, view.2);
                    let mut md = Model::new();
                    md.ball_stick(&m, &v, 0.62);
                    md.emit(&mut p, &v)?;
                    for &(i, j, _) in &dips {
                        let (a, b) = (v.p(m.atoms[i].pos), v.p(m.atoms[j].pos));
                        let dl = (b.0 - a.0).hypot(b.1 - a.1);
                        if dl < 30.0 {
                            continue;
                        }
                        let (f0, f1) = (0.30, 0.78);
                        p.arrow((a.0 + (b.0 - a.0) * f0, a.1 + (b.1 - a.1) * f0), (a.0 + (b.0 - a.0) * f1, a.1 + (b.1 - a.1) * f1), C_DOWN)?;
                    }
                    // delta signs on the ends of the polar bonds, one label per atom
                    let mut done: Vec<usize> = vec![];
                    for &(i, j, dl) in &dips {
                        if dl < 0.4 {
                            continue;
                        }
                        for (k, sign) in [(i, "δ+"), (j, "δ-")] {
                            if done.contains(&k) {
                                continue;
                            }
                            done.push(k);
                            let q = v.p(m.atoms[k].pos);
                            let r = ball_r(&m.atoms[k].el) * 0.62 * v.sc;
                            p.chip(sign, q.0 + r + 26.0, q.1 + r + 8.0, 22.0, if sign == "δ+" { C_UP } else { RED })?;
                        }
                    }
                    // the net dipole beside the model
                    let (ox, oy) = (w - 120.0, h / 2.0 - 10.0);
                    p.txt(if polar { "net dipole" } else { "net dipole = 0" }, ox, oy + 90.0, 22.0, if polar { RED } else { GREEN }, "center")?;
                    if polar {
                        let vv = View { o: [0.0; 3], cx: 0.0, cy: 0.0, sc: 1.0, ..v.clone() };
                        let sv = vv.p(net);
                        let k = 90.0 / nl.max(1e-9);
                        let (dx, dy) = (sv.0 * k, sv.1 * k);
                        let (dx, dy) = if dx.hypot(dy) < 30.0 { (0.0, 60.0) } else { (dx, dy) };
                        p.arrow((ox - dx / 2.0, oy - dy / 2.0), (ox + dx / 2.0, oy + dy / 2.0), RED)?;
                    } else {
                        p.circle(ox, oy, 18.0, C_BG, 1.0, GREEN, 3.0)?;
                        p.txt("0", ox, oy, 22.0, GREEN, "center")?;
                    }
                    legend(&mut p, &m, 28.0, 40.0)?;
                    p.txt(if polar { "polar" } else { "non-polar" }, w - 28.0, h - 42.0, 34.0, if polar { RED } else { GREEN }, "right")?;
                    Ok(())
                })?;
                summary = format!("Polarity `{id}`: {} is {}", m.key, if polar { "polar" } else { "non-polar" });
            }
        }
        _ => unreachable!(),
    }
    Ok(Outcome::new(summary).created(created).data(data))
}

fn c_idx(m: &Mol) -> usize {
    m.center
}
