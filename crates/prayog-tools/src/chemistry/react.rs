//! Reaction maths for P3: formula parsing and molar masses, equation balancing (integer linear algebra over exact
//! fractions), limiting reagent, ICE tables (exact quadratic), integrated rate laws, Arrhenius and the Maxwell-Boltzmann
//! energy distribution. Pure functions, no scene access.
use super::find;
use std::collections::BTreeMap;

pub const N_A: f64 = 6.022_140_76e23;
/// Gas constant in J/(mol K).
pub const R: f64 = 8.314_462_618;

pub type Counts = BTreeMap<String, u32>;

/// Atom counts of a formula such as `Ca(OH)2`, `Fe2O3` or `CuSO4.5H2O`. A state symbol `(s) (l) (g) (aq)` at the end is ignored.
pub fn parse_formula(f: &str) -> Result<Counts, String> {
    let f = strip_state(f.trim()).0;
    if f.is_empty() {
        return Err("empty formula".into());
    }
    let mut total = Counts::new();
    for part in f.split(['.', '\u{b7}', '*']) {
        let b: Vec<char> = part.chars().collect();
        let mut i = 0;
        let mut mult = 0u32;
        while i < b.len() && b[i].is_ascii_digit() {
            mult = mult * 10 + b[i].to_digit(10).unwrap();
            i += 1;
        }
        let mult = if i == 0 { 1 } else { mult };
        let (c, end) = group(&b, i, f)?;
        if end != b.len() {
            return Err(format!("unbalanced bracket in `{f}`"));
        }
        for (k, v) in c {
            *total.entry(k).or_insert(0) += v * mult;
        }
    }
    if total.is_empty() {
        return Err(format!("no atoms in `{f}`"));
    }
    Ok(total)
}

fn group(b: &[char], mut i: usize, whole: &str) -> Result<(Counts, usize), String> {
    let mut out = Counts::new();
    while i < b.len() {
        let ch = b[i];
        if ch == ')' || ch == ']' {
            break;
        }
        let (c, ni) = if ch == '(' || ch == '[' {
            let (c, e) = group(b, i + 1, whole)?;
            if e >= b.len() {
                return Err(format!("unclosed bracket in `{whole}`"));
            }
            (c, e + 1)
        } else if ch.is_ascii_uppercase() {
            let mut sym = ch.to_string();
            let mut j = i + 1;
            if j < b.len() && b[j].is_ascii_lowercase() {
                sym.push(b[j]);
                j += 1;
            }
            let sym = if find(&sym).is_some_and(|e| e.symbol == sym) {
                sym
            } else if sym.len() == 2 && find(&sym[..1]).is_some_and(|e| e.symbol == &sym[..1]) {
                j -= 1;
                sym[..1].to_string()
            } else {
                return Err(format!("unknown element `{sym}` in `{whole}`"));
            };
            let mut c = Counts::new();
            c.insert(sym, 1);
            (c, j)
        } else {
            return Err(format!("unexpected `{ch}` in formula `{whole}`"));
        };
        let mut j = ni;
        let mut n = 0u32;
        while j < b.len() && b[j].is_ascii_digit() {
            n = n * 10 + b[j].to_digit(10).unwrap();
            j += 1;
        }
        let n = if j == ni { 1 } else { n };
        if n == 0 {
            return Err(format!("a count of 0 in `{whole}`"));
        }
        for (k, v) in c {
            *out.entry(k).or_insert(0) += v * n;
        }
        i = j;
    }
    Ok((out, i))
}

/// Splits a trailing state symbol: `H2O(l)` gives `("H2O", Some("l"))`.
pub fn strip_state(s: &str) -> (&str, Option<&str>) {
    for st in ["(s)", "(l)", "(g)", "(aq)"] {
        if let Some(r) = s.strip_suffix(st) {
            return (r, Some(&st[1..st.len() - 1]));
        }
    }
    (s, None)
}

/// Molar mass in g/mol from the standard atomic weights.
pub fn molar_mass(c: &Counts) -> f64 {
    c.iter().map(|(s, n)| find(s).map_or(0.0, |e| e.weight) * *n as f64).sum()
}

/// One species of an equation.
#[derive(Debug, Clone)]
pub struct Species {
    /// The coefficient written in the text, if any.
    pub given: Option<u32>,
    /// The formula without coefficient (state symbol kept).
    pub formula: String,
    pub counts: Counts,
}

#[derive(Debug, Clone)]
pub struct Equation {
    pub left: Vec<Species>,
    pub right: Vec<Species>,
}

impl Equation {
    pub fn species(&self) -> impl Iterator<Item = &Species> {
        self.left.iter().chain(self.right.iter())
    }
    /// The coefficients as written (1 where none).
    pub fn given_coefs(&self) -> Vec<u32> {
        self.species().map(|s| s.given.unwrap_or(1)).collect()
    }
    /// `\ce{...}` source with the given coefficients.
    pub fn ce(&self, coefs: &[u32], arrow: &str) -> String {
        let side = |sp: &[Species], off: usize| sp.iter().enumerate().map(|(i, s)| format!("{}{}", if coefs[off + i] == 1 { String::new() } else { coefs[off + i].to_string() }, s.formula)).collect::<Vec<_>>().join(" + ");
        format!("\\ce{{{} {arrow} {}}}", side(&self.left, 0), side(&self.right, self.left.len()))
    }
}

/// Parse `2H2 + O2 -> 2H2O`. The arrow is `->`, `\u{2192}`, `=`, `<=>` or `\u{21cc}`; returns the equation and whether it was an equilibrium arrow.
pub fn parse_equation(s: &str) -> Result<(Equation, bool), String> {
    let mut found = None;
    for (a, eq) in [("<=>", true), ("\u{21cc}", true), ("->", false), ("\u{2192}", false), ("=", false)] {
        if let Some(p) = s.find(a) {
            found = Some((p, a, eq));
            break;
        }
    }
    let (p, a, eq) = found.ok_or_else(|| format!("no arrow in `{s}` (use ->, <=> or =)"))?;
    let side = |t: &str| -> Result<Vec<Species>, String> {
        let mut v = vec![];
        for raw in t.split('+') {
            let raw = raw.trim();
            if raw.is_empty() {
                return Err(format!("an empty species in `{s}`"));
            }
            let digits = raw.chars().take_while(|c| c.is_ascii_digit()).count();
            let (given, formula) = if digits > 0 && digits < raw.len() { (raw[..digits].parse::<u32>().ok(), raw[digits..].trim()) } else { (None, raw) };
            if given == Some(0) {
                return Err(format!("a coefficient of 0 in `{s}`"));
            }
            v.push(Species { given, formula: formula.to_string(), counts: parse_formula(formula)? });
        }
        Ok(v)
    };
    let (l, r) = (side(&s[..p])?, side(&s[p + a.len()..])?);
    Ok((Equation { left: l, right: r }, eq))
}

/// Atoms of each element `(left, right)` for the given coefficients.
pub fn tally(eq: &Equation, coefs: &[u32]) -> BTreeMap<String, (u64, u64)> {
    let mut m: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    let nl = eq.left.len();
    for (i, s) in eq.species().enumerate() {
        for (el, n) in &s.counts {
            let e = m.entry(el.clone()).or_insert((0, 0));
            let v = *n as u64 * coefs[i] as u64;
            if i < nl {
                e.0 += v;
            } else {
                e.1 += v;
            }
        }
    }
    m
}

pub fn is_balanced(eq: &Equation, coefs: &[u32]) -> bool {
    tally(eq, coefs).values().all(|(a, b)| a == b)
}

type Fr = (i128, i128);
fn gcd(a: i128, b: i128) -> i128 {
    if b == 0 {
        a.abs()
    } else {
        gcd(b, a % b)
    }
}
fn fr(n: i128, d: i128) -> Fr {
    let g = gcd(n, d).max(1);
    let s = if d < 0 { -1 } else { 1 };
    (s * n / g, s * d / g)
}
fn fsub(a: Fr, b: Fr) -> Fr {
    fr(a.0 * b.1 - b.0 * a.1, a.1 * b.1)
}
fn fmul(a: Fr, b: Fr) -> Fr {
    fr(a.0 * b.0, a.1 * b.1)
}
fn fdiv(a: Fr, b: Fr) -> Fr {
    fr(a.0 * b.1, a.1 * b.0)
}

/// The smallest positive integer coefficients that balance the equation (null space of the element matrix over exact fractions).
pub fn solve_balance(eq: &Equation) -> Result<Vec<u32>, String> {
    let n = eq.left.len() + eq.right.len();
    let els: Vec<String> = tally(eq, &vec![1; n]).keys().cloned().collect();
    let nl = eq.left.len();
    let mut m: Vec<Vec<Fr>> = els
        .iter()
        .map(|el| eq.species().enumerate().map(|(i, s)| fr(*s.counts.get(el).unwrap_or(&0) as i128 * if i < nl { 1 } else { -1 }, 1)).collect())
        .collect();
    let (mut r, mut piv) = (0usize, vec![]);
    for c in 0..n {
        let Some(p) = (r..m.len()).find(|&i| m[i][c].0 != 0) else { continue };
        m.swap(r, p);
        let pv = m[r][c];
        for x in m[r].iter_mut() {
            *x = fdiv(*x, pv);
        }
        for i in 0..m.len() {
            if i != r && m[i][c].0 != 0 {
                let f = m[i][c];
                for j in 0..n {
                    let t = fmul(f, m[r][j]);
                    m[i][j] = fsub(m[i][j], t);
                }
            }
        }
        piv.push(c);
        r += 1;
    }
    if n - piv.len() != 1 {
        return Err(if piv.len() == n { "no non-zero coefficients balance this equation (a species is missing or misspelt)".into() } else { "the equation has more than one independent balance (it mixes several reactions): split it".into() });
    }
    let free = (0..n).find(|c| !piv.contains(c)).unwrap();
    let mut v: Vec<Fr> = vec![fr(0, 1); n];
    v[free] = fr(1, 1);
    for (row, &c) in piv.iter().enumerate() {
        v[c] = fr(-m[row][free].0, m[row][free].1);
    }
    let lcm = v.iter().fold(1i128, |a, x| a / gcd(a, x.1) * x.1);
    let mut ints: Vec<i128> = v.iter().map(|x| x.0 * (lcm / x.1)).collect();
    let g = ints.iter().fold(0, |a, &x| gcd(a, x)).max(1);
    ints.iter_mut().for_each(|x| *x /= g);
    if ints.iter().all(|&x| x < 0) {
        ints.iter_mut().for_each(|x| *x = -*x);
    }
    if ints.iter().any(|&x| x <= 0) {
        return Err("no balance with every coefficient positive (the species cannot make each other)".into());
    }
    Ok(ints.iter().map(|&x| x as u32).collect())
}

/// Limiting-reagent result for two reactants.
#[derive(Debug, Clone)]
pub struct Limiting {
    /// Index (0 or 1) of the limiting reactant.
    pub limiting: usize,
    /// Extent of reaction in units of the equation.
    pub extent: f64,
    /// Moles left of each reactant.
    pub left: [f64; 2],
    /// Moles of each product made (theoretical).
    pub made: Vec<f64>,
}

pub fn limiting(react: &[u32], moles: [f64; 2], prod: &[u32]) -> Limiting {
    let ext = [moles[0] / react[0] as f64, moles[1] / react[1] as f64];
    let li = if ext[1] < ext[0] { 1 } else { 0 };
    let extent = ext[li];
    Limiting { limiting: li, extent, left: [moles[0] - react[0] as f64 * extent, moles[1] - react[1] as f64 * extent], made: prod.iter().map(|&c| c as f64 * extent).collect() }
}

/// An equilibrium solved from initial concentrations.
#[derive(Debug, Clone)]
pub struct Ice {
    /// Extent change `x`: each species changes by its coefficient times `x` (reactants down, products up).
    pub x: f64,
    /// Equilibrium concentrations, reactants then products.
    pub eq: Vec<f64>,
    /// `quadratic`, `linear` or `numeric`.
    pub method: &'static str,
    /// Polynomial `[a, b, c]` of `a x^2 + b x + c = 0` when the equation is a quadratic.
    pub quad: Option<[f64; 3]>,
    /// Reaction quotient before any change.
    pub q0: f64,
}

fn pmul(p: &[f64], q: &[f64]) -> Vec<f64> {
    let mut o = vec![0.0; p.len() + q.len() - 1];
    for (i, a) in p.iter().enumerate() {
        for (j, b) in q.iter().enumerate() {
            o[i + j] += a * b;
        }
    }
    o
}

/// Reaction quotient of the concentrations (`reactants`, `products`, each `(coefficient, concentration)`).
pub fn quotient(react: &[(u32, f64)], prod: &[(u32, f64)]) -> f64 {
    let num: f64 = prod.iter().map(|&(c, v)| v.powi(c as i32)).product();
    let den: f64 = react.iter().map(|&(c, v)| v.powi(c as i32)).product();
    num / den
}

/// Solve `K = prod [P]^c / prod [R]^a` for the shift `x` (reactants lose `a x`, products gain `c x`; x may be negative). The
/// polynomial `prod (p0 + c x)^c - K prod (r0 - a x)^a` is solved in closed form when it is linear or quadratic, otherwise by bisection.
pub fn solve_ice(react: &[(u32, f64)], prod: &[(u32, f64)], k: f64) -> Result<Ice, String> {
    if !(k.is_finite() && k > 0.0) {
        return Err("K must be positive".into());
    }
    if react.iter().chain(prod).any(|&(_, v)| !v.is_finite() || v < 0.0) {
        return Err("concentrations must be zero or positive".into());
    }
    let lo = prod.iter().map(|&(c, v)| -v / c as f64).fold(f64::MIN, f64::max);
    let hi = react.iter().map(|&(c, v)| v / c as f64).fold(f64::MAX, f64::min);
    if hi - lo < 1e-15 {
        return Err("nothing can react: a reactant and a product are both absent".into());
    }
    let mut poly_p = vec![1.0];
    for &(c, v) in prod {
        for _ in 0..c {
            poly_p = pmul(&poly_p, &[v, c as f64]);
        }
    }
    let mut poly_r = vec![1.0];
    for &(c, v) in react {
        for _ in 0..c {
            poly_r = pmul(&poly_r, &[v, -(c as f64)]);
        }
    }
    let n = poly_p.len().max(poly_r.len());
    let mut p: Vec<f64> = (0..n).map(|i| poly_p.get(i).copied().unwrap_or(0.0) - k * poly_r.get(i).copied().unwrap_or(0.0)).collect();
    let scale = p.iter().fold(0.0f64, |a, b| a.max(b.abs())).max(1e-300);
    while p.len() > 1 && p[p.len() - 1].abs() < 1e-14 * scale {
        p.pop();
    }
    let ev = |x: f64| p.iter().rev().fold(0.0, |a, c| a * x + c);
    let (x, method, quad) = match p.len() {
        2 => (-p[0] / p[1], "linear", None),
        3 => {
            let (a, b, c) = (p[2], p[1], p[0]);
            let disc = (b * b - 4.0 * a * c).max(0.0).sqrt();
            let qq = -0.5 * (b + b.signum() * disc);
            let (r1, r2) = (qq / a, if qq != 0.0 { c / qq } else { -b / (2.0 * a) });
            let ok = |x: f64| x >= lo - 1e-12 * (1.0 + lo.abs()) && x <= hi + 1e-12 * (1.0 + hi.abs());
            let x = if ok(r1) { r1 } else if ok(r2) { r2 } else { return Err("no physical root (internal)".into()) };
            (x, "quadratic", Some([a, b, c]))
        }
        _ => {
            let (mut a, mut b) = (lo, hi);
            for _ in 0..200 {
                let mid = 0.5 * (a + b);
                if ev(mid) < 0.0 {
                    a = mid;
                } else {
                    b = mid;
                }
            }
            (0.5 * (a + b), "numeric", None)
        }
    };
    let x = x.clamp(lo, hi);
    let eq: Vec<f64> = react.iter().map(|&(c, v)| (v - c as f64 * x).max(0.0)).chain(prod.iter().map(|&(c, v)| (v + c as f64 * x).max(0.0))).collect();
    Ok(Ice { x, eq, method, quad, q0: quotient(react, prod) })
}

/// Mass-action kinetics `d xi / dt = kf prod [R]^a - kb prod [P]^c` integrated with RK4 from the concentrations `c0` (reactants then
/// products, with `react.len()` reactants); returns `(t, concentrations)` samples, `steps` of size `dt` with every `every`-th kept.
#[allow(clippy::too_many_arguments)]
pub fn simulate(coefs_r: &[u32], coefs_p: &[u32], c0: &[f64], kf: f64, kb: f64, dt: f64, steps: usize, every: usize) -> Vec<(f64, Vec<f64>)> {
    let nr = coefs_r.len();
    let conc = |xi: f64| -> Vec<f64> { c0.iter().enumerate().map(|(i, v)| (if i < nr { v - coefs_r[i] as f64 * xi } else { v + coefs_p[i - nr] as f64 * xi }).max(0.0)).collect() };
    let rate = |xi: f64| -> f64 {
        let c = conc(xi);
        let f: f64 = (0..nr).map(|i| c[i].powi(coefs_r[i] as i32)).product();
        let b: f64 = (0..coefs_p.len()).map(|i| c[nr + i].powi(coefs_p[i] as i32)).product();
        kf * f - kb * b
    };
    let mut xi = 0.0;
    let mut out = vec![(0.0, conc(0.0))];
    for s in 1..=steps {
        let (k1, k2) = (rate(xi), rate(xi + 0.5 * dt * rate(xi)));
        let k3 = rate(xi + 0.5 * dt * k2);
        let k4 = rate(xi + dt * k3);
        xi += dt * (k1 + 2.0 * k2 + 2.0 * k3 + k4) / 6.0;
        if s % every == 0 {
            out.push((s as f64 * dt, conc(xi)));
        }
    }
    out
}

/// Concentration at time `t` for an integrated rate law of order 0, 1 or 2.
pub fn conc_at(order: u8, a0: f64, k: f64, t: f64) -> f64 {
    match order {
        0 => (a0 - k * t).max(0.0),
        1 => a0 * (-k * t).exp(),
        _ => a0 / (1.0 + k * a0 * t),
    }
}

/// First half-life.
pub fn half_life(order: u8, a0: f64, k: f64) -> f64 {
    match order {
        0 => a0 / (2.0 * k),
        1 => std::f64::consts::LN_2 / k,
        _ => 1.0 / (k * a0),
    }
}

/// Time at which the concentration has fallen to `c` (0 < c <= a0).
pub fn time_to(order: u8, a0: f64, k: f64, c: f64) -> f64 {
    match order {
        0 => (a0 - c) / k,
        1 => (a0 / c).ln() / k,
        _ => (1.0 / c - 1.0 / a0) / k,
    }
}

/// Arrhenius rate constant `k = A exp(-Ea / (R T))` with `ea_j` in J/mol.
pub fn arrhenius_k(a: f64, ea_j: f64, t: f64) -> f64 {
    a * (-ea_j / (R * t)).exp()
}

/// Activation energy in J/mol from two measurements `(T1, k1)` and `(T2, k2)`: `ln(k2/k1) = -Ea/R (1/T2 - 1/T1)`.
pub fn ea_from_points(t1: f64, k1: f64, t2: f64, k2: f64) -> f64 {
    -R * (k2 / k1).ln() / (1.0 / t2 - 1.0 / t1)
}

/// Maxwell-Boltzmann distribution of molecular kinetic energy: `f(E) = 2 sqrt(E / pi) (kT)^(-3/2) exp(-E / kT)`, with `e` and
/// `kt` in the same unit (here kJ/mol, `kt` = R T / 1000).
pub fn mb_energy(e: f64, kt: f64) -> f64 {
    2.0 * (e / std::f64::consts::PI).sqrt() * kt.powf(-1.5) * (-e / kt).exp()
}

/// Fraction of molecules with energy above `ea`: Simpson integration of the distribution out to 60 kT, in the variable
/// `u = sqrt(E)` (which removes the square-root singularity at E = 0).
pub fn mb_fraction_above(ea: f64, kt: f64) -> f64 {
    let (a, b) = (ea.sqrt(), (ea + 60.0 * kt).max(60.0 * kt).sqrt());
    let g = |u: f64| mb_energy(u * u, kt) * 2.0 * u;
    let n = 4000;
    let h = (b - a) / n as f64;
    let mut s = g(a) + g(b);
    for i in 1..n {
        s += g(a + i as f64 * h) * if i % 2 == 1 { 4.0 } else { 2.0 };
    }
    s * h / 3.0
}

/// Bond enthalpies in kJ/mol (typical average values).
pub const BONDS: [(&str, f64); 18] = [
    ("H-H", 436.0), ("C-H", 413.0), ("O-H", 463.0), ("O=O", 498.0), ("C=O", 805.0), ("N#N", 945.0), ("N-H", 391.0), ("Cl-Cl", 243.0),
    ("H-Cl", 431.0), ("C-C", 347.0), ("C=C", 614.0), ("C#C", 839.0), ("H-F", 567.0), ("F-F", 158.0), ("Br-Br", 193.0), ("H-Br", 366.0),
    ("C-O", 358.0), ("I-I", 151.0),
];

/// The bonds of each supported molecule.
pub const MOLECULES: [(&str, &[(&str, u32)]); 17] = [
    ("H2", &[("H-H", 1)]), ("O2", &[("O=O", 1)]), ("N2", &[("N#N", 1)]), ("Cl2", &[("Cl-Cl", 1)]), ("F2", &[("F-F", 1)]),
    ("Br2", &[("Br-Br", 1)]), ("I2", &[("I-I", 1)]), ("HCl", &[("H-Cl", 1)]), ("HF", &[("H-F", 1)]), ("HBr", &[("H-Br", 1)]),
    ("CH4", &[("C-H", 4)]), ("H2O", &[("O-H", 2)]), ("CO2", &[("C=O", 2)]), ("NH3", &[("N-H", 3)]),
    ("C2H4", &[("C=C", 1), ("C-H", 4)]), ("C2H6", &[("C-C", 1), ("C-H", 6)]), ("CH3OH", &[("C-H", 3), ("C-O", 1), ("O-H", 1)]),
];

pub fn bond_energy(b: &str) -> Option<f64> {
    BONDS.iter().find(|x| x.0 == b).map(|x| x.1)
}

pub fn molecule_bonds(f: &str) -> Option<&'static [(&'static str, u32)]> {
    MOLECULES.iter().find(|m| m.0 == strip_state(f).0).map(|m| m.1)
}
