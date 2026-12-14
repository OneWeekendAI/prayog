//! Shared drawing for the organic tools `chem_isomer` and `chem_functional`: a zigzag layout of an acyclic molecular graph, a
//! skeletal-formula pen (labels on heteroatoms, parallel lines for double and triple bonds, wedges and hashes) and condensed
//! labels for groups. Card pixels, y up.
use super::chem_card::*;
use super::chem_molecule::{ell, label_col, Pen};
use crate::chemistry::organic as og;
use crate::outcome::Result;

/// Condensed label of the group that hangs on `i` away from `from`: `OH`, `NH2`, `CH3`, `CH2CH3`, `COOH`.
pub(super) fn cond(g: &og::G, i: usize, from: usize) -> String {
    let mut s = g.el[i].clone();
    let h = g.h(i);
    if h > 0 {
        s.push('H');
        if h > 1 {
            s += &h.to_string();
        }
    }
    let mut kids: Vec<(usize, u8)> = g.nb(i).into_iter().filter(|x| x.0 != from).collect();
    kids.sort_by_key(|k| (size(g, k.0, i), if k.1 > 1 { 0 } else { 1 }));
    for (k, (j, _)) in kids.iter().enumerate() {
        let t = cond(g, *j, i);
        if k + 1 < kids.len() && size(g, *j, i) > 1 {
            s += &format!("({t})");
        } else {
            s += &t;
        }
    }
    s
}

fn size(g: &og::G, i: usize, from: usize) -> usize {
    1 + g.nb(i).iter().filter(|x| x.0 != from).map(|x| size(g, x.0, i)).sum::<usize>()
}

struct Lay<'a> {
    g: &'a og::G,
    pos: Vec<(f64, f64)>,
    seen: Vec<bool>,
    path: Vec<usize>,
}

impl Lay<'_> {
    fn go(&mut self, i: usize, back: Option<f64>, sign: f64) {
        self.seen[i] = true;
        let mut kids: Vec<usize> = self.g.nb(i).into_iter().map(|x| x.0).filter(|&j| !self.seen[j]).collect();
        let chain = self.path.iter().position(|&x| x == i).and_then(|k| self.path.get(k + 1)).copied();
        if let Some(c) = chain {
            if let Some(k) = kids.iter().position(|&x| x == c) {
                let c = kids.remove(k);
                kids.insert(0, c);
            }
        }
        let angles: Vec<f64> = match (back, kids.len()) {
            (_, 0) => vec![],
            (None, 1) => vec![30.0],
            (None, 2) => vec![30.0, 150.0],
            (None, 3) => vec![30.0, 150.0, 270.0],
            (None, _) => vec![0.0, 90.0, 180.0, 270.0],
            (Some(b), 1) => vec![b + 120.0 * sign],
            (Some(b), 2) => vec![b + 120.0 * sign, b - 120.0 * sign],
            (Some(b), _) => vec![b + 180.0, b + 90.0, b - 90.0],
        };
        for (k, j) in kids.into_iter().enumerate() {
            let a = angles.get(k).copied().unwrap_or(0.0);
            let (x, y) = self.pos[i];
            self.pos[j] = (x + a.to_radians().cos(), y + a.to_radians().sin());
            self.go(j, Some(a + 180.0), if back.is_none() { sign } else { -sign });
        }
    }
}

/// Zigzag layout (bond length 1, y up): the longest chain zigzags, branches leave at the free angles.
pub(super) fn layout(g: &og::G) -> Vec<(f64, f64)> {
    let path = og::longest_path(g);
    let mut l = Lay { g, pos: vec![(0.0, 0.0); g.n()], seen: vec![false; g.n()], path: path.clone() };
    l.go(path.first().copied().unwrap_or(0), None, 1.0);
    l.pos
}

#[derive(Clone)]
pub(super) struct Skel {
    pub el: Vec<String>,
    /// A typeset label that replaces the automatic one.
    pub lab: Vec<Option<String>>,
    pub h: Vec<usize>,
    pub xy: Vec<(f64, f64)>,
    pub bonds: Vec<(usize, usize, u8)>,
    /// `(from, to, kind)`: kind > 0 solid wedge widening toward `to`, kind < 0 hashed wedge. These bonds must also be in `bonds`.
    pub wedge: Vec<(usize, usize, i8)>,
    /// Bonds drawn in the highlight colour.
    pub hot: Vec<(usize, usize)>,
    /// Dashed lines (partial bonds of a transition state, or the bond about to form): drawn between the two atoms.
    pub dash: Vec<(usize, usize)>,
}

impl Skel {
    pub fn from_g(g: &og::G, pos: &[(f64, f64)]) -> Skel {
        Skel { el: g.el.clone(), lab: vec![None; g.n()], h: (0..g.n()).map(|i| g.h(i)).collect(), xy: pos.to_vec(), bonds: g.bonds.clone(), wedge: vec![], hot: vec![], dash: vec![] }
    }
    fn nbs(&self, i: usize) -> usize {
        self.bonds.iter().filter(|b| b.0 == i || b.1 == i).count()
    }
    pub fn label(&self, i: usize) -> Option<String> {
        if let Some(t) = &self.lab[i] {
            return Some(t.clone());
        }
        let a = &self.el[i];
        if a == "C" && self.nbs(i) > 0 {
            return None;
        }
        Some(format!("\\ce{{{a}{}}}", match self.h[i] {
            0 => String::new(),
            1 => "H".into(),
            n => format!("H{n}"),
        }))
    }
}

pub(super) struct Drawn {
    /// Screen position (card px) of every atom.
    pub pos: Vec<(f64, f64)>,
    /// Middle of the visible part of every bond and dashed line `(i, j, point)`.
    pub mids: Vec<(usize, usize, (f64, f64))>,
    /// Half width and half height of the label of every atom (0 when it has none).
    pub half: Vec<(f64, f64)>,
}

const INK: &str = "#e8eaed";
const HOT: &str = "#4dd0e1";

/// Draws `s` fitted into `rect` (card px) with labels of `size`.
pub(super) fn draw_skel(p: &mut Pen, s: &Skel, rect: [f64; 4], size: f64, pad: f64, umax: f64) -> Result<Drawn> {
    let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for q in &s.xy {
        x0 = x0.min(q.0);
        x1 = x1.max(q.0);
        y0 = y0.min(q.1);
        y1 = y1.max(q.1);
    }
    let (aw, ah) = (rect[2] - rect[0] - 2.0 * pad, rect[3] - rect[1] - 2.0 * pad);
    let u = (aw / (x1 - x0).max(0.5)).min(ah / (y1 - y0).max(0.5)).min(umax);
    let (xc, yc) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let (cx, cy) = ((rect[0] + rect[2]) / 2.0, (rect[1] + rect[3]) / 2.0);
    let sp: Vec<(f64, f64)> = s.xy.iter().map(|q| (cx + (q.0 - xc) * u, cy + (q.1 - yc) * u)).collect();
    let lw = if size < 26.0 { 2.5 } else { 3.0 };
    let dbl = (0.16 * size).max(3.5);
    let labels: Vec<Option<String>> = (0..s.el.len()).map(|i| s.label(i)).collect();
    let mut mids = vec![];
    let all: Vec<(usize, usize, u8)> = s.bonds.iter().copied().chain(s.dash.iter().map(|d| (d.0, d.1, 0u8))).collect();
    for &(i, j, ord) in &all {
        let (a, b) = (sp[i], sp[j]);
        let d = (b.0 - a.0).hypot(b.1 - a.1).max(1e-6);
        let (ux, uy) = ((b.0 - a.0) / d, (b.1 - a.1) / d);
        let gap = |k: usize, dir: (f64, f64)| -> f64 {
            match &labels[k] {
                Some(t) => ell(math_width(t, size) / 2.0 + 6.0, 0.4 * size + 4.0, dir.1.atan2(dir.0).to_degrees()),
                None => 0.0,
            }
        };
        let (g0, g1) = (gap(i, (ux, uy)), gap(j, (-ux, -uy)));
        let (p0, p1) = ((a.0 + ux * g0, a.1 + uy * g0), (b.0 - ux * g1, b.1 - uy * g1));
        mids.push((i, j, ((p0.0 + p1.0) / 2.0, (p0.1 + p1.1) / 2.0)));
        let col = if s.hot.contains(&(i, j)) || s.hot.contains(&(j, i)) { HOT } else { INK };
        if ord == 0 {
            let n = p.nm("l");
            line(p.c, p.d, &p.cd, &n, &[p0, p1], col, lw, true, p.t)?;
            continue;
        }
        if let Some(&(f, _, kind)) = s.wedge.iter().find(|w| (w.0 == i && w.1 == j) || (w.0 == j && w.1 == i)) {
            let (q0, q1) = if f == i { (p0, p1) } else { (p1, p0) };
            let (dx, dy) = (q1.0 - q0.0, q1.1 - q0.1);
            let l = dx.hypot(dy).max(1e-6);
            let (nx, ny) = (-dy / l, dx / l);
            if kind > 0 {
                p.poly(&[q0, (q1.0 + nx * 7.0, q1.1 + ny * 7.0), (q1.0 - nx * 7.0, q1.1 - ny * 7.0)], col, 1.0, col, 1.0)?;
            } else {
                for k in 1..=6 {
                    let t = k as f64 / 7.0;
                    let c = (q0.0 + dx * t, q0.1 + dy * t);
                    let hw = 1.0 + 6.0 * t;
                    p.line(&[(c.0 - nx * hw, c.1 - ny * hw), (c.0 + nx * hw, c.1 + ny * hw)], col, 2.5)?;
                }
            }
            continue;
        }
        let offs: Vec<f64> = match ord {
            1 => vec![0.0],
            2 => vec![-dbl, dbl],
            _ => vec![-2.0 * dbl, 0.0, 2.0 * dbl],
        };
        for off in offs {
            p.line(&[(p0.0 - uy * off, p0.1 + ux * off), (p1.0 - uy * off, p1.1 + ux * off)], col, lw)?;
        }
    }
    for i in 0..s.el.len() {
        if let Some(t) = &labels[i] {
            p.math(t, sp[i].0, sp[i].1, size, label_col(&s.el[i]), "center")?;
        }
    }
    let half: Vec<(f64, f64)> = labels.iter().map(|l| l.as_ref().map(|t| (math_width(t, size) / 2.0, 0.4 * size)).unwrap_or((0.0, 0.0))).collect();
    Ok(Drawn { pos: sp, mids, half })
}
