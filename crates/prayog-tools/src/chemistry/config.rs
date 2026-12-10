//! Electron configurations of atoms and ions: ground states from the element table, the pure aufbau (Madelung) filling,
//! ions (cations lose the highest n first, then the highest l; anions fill the next free subshell), noble-gas shorthand,
//! Hund's-rule orbital boxes and quantum numbers.
use super::{element, ELEMENTS};

/// One subshell: principal quantum number `n`, azimuthal `l` (0 s, 1 p, 2 d, 3 f) and its electron count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shell {
    pub n: u8,
    pub l: u8,
    pub occ: u8,
}

impl Shell {
    pub fn capacity(&self) -> u8 {
        2 * (2 * self.l + 1)
    }
    pub fn orbitals(&self) -> u8 {
        2 * self.l + 1
    }
    pub fn label(&self) -> String {
        format!("{}{}", self.n, letter(self.l))
    }
}

pub fn letter(l: u8) -> char {
    ['s', 'p', 'd', 'f'][l as usize % 4]
}

/// The subshells in the order they fill: increasing n + l, ties by lower n.
pub fn madelung_order() -> Vec<(u8, u8)> {
    let mut v: Vec<(u8, u8)> = (1..=8u8).flat_map(|n| (0..4u8).filter(move |&l| l < n).map(move |l| (n, l))).collect();
    v.sort_by_key(|&(n, l)| (n + l, n));
    v
}

/// Rank of a subshell in the filling order (0 = 1s).
pub fn rank(n: u8, l: u8) -> usize {
    madelung_order().iter().position(|&(a, b)| a == n && b == l).unwrap_or(usize::MAX)
}

/// The pure aufbau filling of `electrons` electrons (no exceptions), sorted by (n, l).
pub fn aufbau(electrons: u32) -> Vec<Shell> {
    let mut left = electrons;
    let mut out = vec![];
    for (n, l) in madelung_order() {
        if left == 0 {
            break;
        }
        let cap = 2 * (2 * l as u32 + 1);
        let k = left.min(cap);
        out.push(Shell { n, l, occ: k as u8 });
        left -= k;
    }
    sort(&mut out);
    out
}

fn sort(v: &mut [Shell]) {
    v.sort_by_key(|s| (s.n, s.l));
}

fn parse(config: &str) -> Vec<Shell> {
    let mut v: Vec<Shell> = config
        .split_whitespace()
        .map(|t| {
            let b = t.as_bytes();
            let l = "spdf".find(b[1] as char).unwrap() as u8;
            Shell { n: b[0] - b'0', l, occ: t[2..].parse().unwrap() }
        })
        .collect();
    sort(&mut v);
    v
}

/// The experimental ground-state configuration of element `z`, sorted by (n, l). `None` outside 1..=118.
pub fn ground(z: u32) -> Option<Vec<Shell>> {
    element(z).map(|e| parse(e.config))
}

/// Configuration of the ion with `charge` (positive = cation) of element `z`.
pub fn ion(z: u32, charge: i32) -> Result<Vec<Shell>, String> {
    let mut sh = ground(z).ok_or_else(|| format!("atomic number {z} is out of range (1 to 118)"))?;
    if charge > z as i32 {
        return Err(format!("charge {charge} removes more electrons than the {z} the atom has"));
    }
    if charge < -4 {
        return Err("charge must be -4 or more (anions beyond 4- do not occur)".into());
    }
    for _ in 0..charge.max(0) {
        // outermost shell first (highest n), within it the highest l: ns before (n-1)d for transition metals
        let i = (0..sh.len()).filter(|&i| sh[i].occ > 0).max_by_key(|&i| (sh[i].n, sh[i].l)).unwrap();
        sh[i].occ -= 1;
    }
    for _ in 0..(-charge).max(0) {
        // the next subshell in filling order that is not full
        let (n, l) = madelung_order().into_iter().find(|&(n, l)| sh.iter().find(|s| s.n == n && s.l == l).map_or(0, |s| s.occ) < 2 * (2 * l + 1)).unwrap();
        match sh.iter_mut().find(|s| s.n == n && s.l == l) {
            Some(s) => s.occ += 1,
            None => sh.push(Shell { n, l, occ: 1 }),
        }
    }
    sh.retain(|s| s.occ > 0);
    sort(&mut sh);
    Ok(sh)
}

pub fn electrons(sh: &[Shell]) -> u32 {
    sh.iter().map(|s| s.occ as u32).sum()
}

/// `1s2 2s2 2p6 ...` in (n, l) order.
pub fn full_string(sh: &[Shell]) -> String {
    sh.iter().map(|s| format!("{}{}", s.label(), s.occ)).collect::<Vec<_>>().join(" ")
}

const NOBLE: [(&str, u32); 6] = [("He", 2), ("Ne", 10), ("Ar", 18), ("Kr", 36), ("Xe", 54), ("Rn", 86)];

/// The largest noble-gas core contained in the configuration: its symbol, and the subshells that remain.
pub fn shorthand(sh: &[Shell]) -> (Option<&'static str>, Vec<Shell>) {
    for &(sym, z) in NOBLE.iter().rev() {
        let core = aufbau(z);
        let inside = core.iter().all(|c| sh.iter().any(|s| s.n == c.n && s.l == c.l && s.occ == c.occ));
        if inside && electrons(sh) > z {
            let rest: Vec<Shell> = sh.iter().copied().filter(|s| !core.iter().any(|c| c.n == s.n && c.l == s.l)).collect();
            return (Some(sym), rest);
        }
    }
    (None, sh.to_vec())
}

pub fn shorthand_string(sh: &[Shell]) -> String {
    let (core, rest) = shorthand(sh);
    match core {
        Some(c) if rest.is_empty() => format!("[{c}]"),
        Some(c) => format!("[{c}] {}", full_string(&rest)),
        None => full_string(sh),
    }
}

/// Spin orientation of each orbital's electrons in a subshell, following Hund's rule (every orbital gets one up arrow
/// before any gets a second, down arrow) and Pauli (at most one up and one down). One `(up, down)` pair per orbital.
pub fn boxes(l: u8, occ: u8) -> Vec<(bool, bool)> {
    let orbs = (2 * l + 1) as usize;
    let occ = occ as usize;
    (0..orbs).map(|i| (i < occ.min(orbs), i + orbs < occ)).collect()
}

pub fn unpaired(sh: &[Shell]) -> u32 {
    sh.iter().map(|s| boxes(s.l, s.occ).iter().filter(|b| b.0 != b.1).count() as u32).sum()
}

/// The subshell the last electron went into (the latest in filling order that holds electrons).
pub fn last_subshell(sh: &[Shell]) -> Option<Shell> {
    sh.iter().copied().filter(|s| s.occ > 0).max_by_key(|s| rank(s.n, s.l))
}

/// Quantum numbers `(ml, ms)` of the electrons of a subshell in the order they are added (ms = +1/2 first).
pub fn quantum_numbers(l: u8, occ: u8) -> Vec<(i32, f64)> {
    let ml: Vec<i32> = (-(l as i32)..=l as i32).collect();
    (0..occ as usize).map(|k| (ml[k % ml.len()], if k < ml.len() { 0.5 } else { -0.5 })).collect()
}

/// Electrons per principal shell (K, L, M, ...).
pub fn per_shell(sh: &[Shell]) -> Vec<u32> {
    let top = sh.iter().map(|s| s.n).max().unwrap_or(0);
    (1..=top).map(|n| sh.iter().filter(|s| s.n == n).map(|s| s.occ as u32).sum()).collect()
}

/// Elements whose ground state differs from the pure aufbau filling.
pub fn exceptions() -> Vec<u8> {
    ELEMENTS.iter().filter(|e| ground(e.z as u32).unwrap() != aufbau(e.z as u32)).map(|e| e.z).collect()
}
