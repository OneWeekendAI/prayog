//! Electrostatics of point charges for `phys_electrostatics`: potential by superposition `V = sum k q_i / r_i` (zero at infinity),
//! field `E = sum k q_i r_hat / r_i^2`, the preset charge sets (dipole, two like charges, three charges), equipotential levels and
//! equipotential lines by marching squares chained into polylines. Pure functions. Positions in metres, charges in coulombs.
use super::field::{e_at, Charge, K};
use std::collections::{HashMap, VecDeque};

/// One charge's share of the potential at the probe: its distance `r` (m) and `V_i = k q / r` (V).
#[derive(Clone, Copy, Debug)]
pub struct Term {
    pub r: f64,
    pub v: f64,
}

/// Distance from `c` to `p`.
pub fn dist(c: &Charge, p: [f64; 2]) -> f64 {
    (p[0] - c.x).hypot(p[1] - c.y)
}

/// `V = k q / r` of one charge.
pub fn v_single(c: &Charge, p: [f64; 2]) -> f64 {
    K * c.q / dist(c, p)
}

/// The per-charge terms at `p` (all charges, none may sit on `p`).
pub fn terms(charges: &[Charge], p: [f64; 2]) -> Vec<Term> {
    charges.iter().map(|c| Term { r: dist(c, p), v: v_single(c, p) }).collect()
}

/// Superposed potential: the sum of the single-charge terms.
pub fn potential(charges: &[Charge], p: [f64; 2]) -> f64 {
    charges.iter().map(|c| v_single(c, p)).sum()
}

/// Superposed field vector (N/C).
pub fn field(charges: &[Charge], p: [f64; 2]) -> [f64; 2] {
    e_at(charges, p)
}

/// Potential for contouring: like `potential` but a point closer than 2 cm to a charge is treated as 2 cm away (no infinity).
fn v_soft(charges: &[Charge], p: [f64; 2]) -> f64 {
    charges.iter().map(|c| K * c.q / dist(c, p).max(0.02)).sum()
}

/// Preset charge sets, `q` in coulombs (magnitude), `d` the spacing in metres. `dipole`: +q and -q on the x axis, d apart;
/// `like`: +q and +q, d apart; `three`: +q, +q and -2q (neutral overall) in a triangle of width d.
pub fn preset(kind: &str, q: f64, d: f64) -> Option<Vec<Charge>> {
    let c = |x: f64, y: f64, q: f64| Charge { x, y, q };
    match kind {
        "dipole" => Some(vec![c(-d / 2.0, 0.0, q), c(d / 2.0, 0.0, -q)]),
        "like" => Some(vec![c(-d / 2.0, 0.0, q), c(d / 2.0, 0.0, q)]),
        "three" => Some(vec![c(-d / 2.0, -0.3 * d, q), c(d / 2.0, -0.3 * d, q), c(0.0, 0.45 * d, -2.0 * q)]),
        _ => None,
    }
}

/// Equipotential levels (V) for the charges: `n` levels per sign present, `|V| = k q_ref / rho_j` with
/// `rho_j = 0.8 h / 1.7^j` (`h` the view half-width in metres, `q_ref` the largest |q|), plus 0 when both signs are present.
/// Sorted ascending.
pub fn levels(charges: &[Charge], h: f64, n: usize) -> Vec<f64> {
    let qref = charges.iter().map(|c| c.q.abs()).fold(0.0, f64::max);
    let pos = charges.iter().any(|c| c.q > 0.0);
    let neg = charges.iter().any(|c| c.q < 0.0);
    let mut v = vec![];
    for j in 0..n {
        let mag = K * qref / (0.8 * h / 1.7f64.powi(j as i32));
        if pos {
            v.push(mag);
        }
        if neg {
            v.push(-mag);
        }
    }
    if pos && neg {
        v.push(0.0);
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v
}

/// One equipotential line: points in metres and whether it closes on itself.
#[derive(Clone, Debug)]
pub struct Contour {
    pub pts: Vec<[f64; 2]>,
    pub closed: bool,
}

/// Equipotential lines `V = level` inside `bounds = [x0, y0, x1, y1]` by marching squares on an `nx` by `ny` cell grid, the
/// segments chained into polylines (linear interpolation along the cell edges).
pub fn contours(charges: &[Charge], bounds: [f64; 4], level: f64, nx: usize, ny: usize) -> Vec<Contour> {
    let dx = (bounds[2] - bounds[0]) / nx as f64;
    let dy = (bounds[3] - bounds[1]) / ny as f64;
    let at = |i: usize, j: usize| [bounds[0] + i as f64 * dx, bounds[1] + j as f64 * dy];
    let val: Vec<f64> = (0..=ny).flat_map(|j| (0..=nx).map(move |i| (i, j))).map(|(i, j)| v_soft(charges, at(i, j)) - level).collect();
    let g = |i: usize, j: usize| val[j * (nx + 1) + i];
    // edge key: (horizontal 0 / vertical 1, i, j); horizontal edge (i,j)-(i+1,j), vertical edge (i,j)-(i,j+1)
    type Key = (u8, usize, usize);
    let cross = |k: Key| -> [f64; 2] {
        let (a, b) = if k.0 == 0 { ((k.1, k.2), (k.1 + 1, k.2)) } else { ((k.1, k.2), (k.1, k.2 + 1)) };
        let (va, vb) = (g(a.0, a.1), g(b.0, b.1));
        let t = if (va - vb).abs() > 0.0 { (va / (va - vb)).clamp(0.0, 1.0) } else { 0.5 };
        let (pa, pb) = (at(a.0, a.1), at(b.0, b.1));
        [pa[0] + t * (pb[0] - pa[0]), pa[1] + t * (pb[1] - pa[1])]
    };
    let mut segs: Vec<(Key, Key)> = vec![];
    for j in 0..ny {
        for i in 0..nx {
            let c = [g(i, j) >= 0.0, g(i + 1, j) >= 0.0, g(i + 1, j + 1) >= 0.0, g(i, j + 1) >= 0.0];
            let (bot, right, top, left) = ((0u8, i, j), (1u8, i + 1, j), (0u8, i, j + 1), (1u8, i, j));
            let edges = [(c[0] != c[1], bot), (c[1] != c[2], right), (c[2] != c[3], top), (c[3] != c[0], left)];
            let hit: Vec<Key> = edges.iter().filter(|e| e.0).map(|e| e.1).collect();
            match hit.len() {
                2 => segs.push((hit[0], hit[1])),
                4 => {
                    let centre = (g(i, j) + g(i + 1, j) + g(i + 1, j + 1) + g(i, j + 1)) / 4.0 >= 0.0;
                    if centre == c[0] {
                        segs.push((bot, right));
                        segs.push((top, left));
                    } else {
                        segs.push((bot, left));
                        segs.push((top, right));
                    }
                }
                _ => {}
            }
        }
    }
    let mut at_key: HashMap<Key, Vec<usize>> = HashMap::new();
    for (s, sg) in segs.iter().enumerate() {
        at_key.entry(sg.0).or_default().push(s);
        at_key.entry(sg.1).or_default().push(s);
    }
    let mut used = vec![false; segs.len()];
    let mut out = vec![];
    for s0 in 0..segs.len() {
        if used[s0] {
            continue;
        }
        used[s0] = true;
        let mut chain: VecDeque<Key> = VecDeque::from([segs[s0].0, segs[s0].1]);
        for front in [false, true] {
            loop {
                let end = if front { chain[0] } else { chain[chain.len() - 1] };
                let next = at_key.get(&end).and_then(|v| v.iter().copied().find(|&s| !used[s]));
                let Some(s) = next else { break };
                used[s] = true;
                let other = if segs[s].0 == end { segs[s].1 } else { segs[s].0 };
                if front {
                    chain.push_front(other);
                } else {
                    chain.push_back(other);
                }
            }
        }
        let closed = chain.len() > 3 && chain[0] == chain[chain.len() - 1];
        let pts: Vec<[f64; 2]> = chain.iter().map(|k| cross(*k)).collect();
        if pts.len() >= 3 {
            out.push(Contour { pts, closed });
        }
    }
    out
}
