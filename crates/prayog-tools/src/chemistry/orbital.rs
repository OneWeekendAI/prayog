//! Hydrogen-like orbitals for `chem_orbital`: exact radial functions R_nl(r) for n = 1 to 3 (atomic units, r in Bohr radii a0),
//! the radial probability distribution P(r) = r^2 R^2, its nodes and maxima, the real angular functions of the s, p and d
//! orbitals, and the quantum-number bookkeeping (allowed l and ml, radial and angular nodes). Pure functions, no scene access.
use std::f64::consts::PI;

/// Radial function R_nl(r) of hydrogen (Z = 1), r in a0, normalised so that the integral of r^2 R^2 dr is 1. n = 1 to 3.
pub fn radial(n: u32, l: u32, r: f64) -> f64 {
    let s6 = 6f64.sqrt();
    match (n, l) {
        (1, 0) => 2.0 * (-r).exp(),
        (2, 0) => (2.0 - r) * (-r / 2.0).exp() / (2.0 * 2f64.sqrt()),
        (2, 1) => r * (-r / 2.0).exp() / (2.0 * s6),
        (3, 0) => 2.0 / (81.0 * 3f64.sqrt()) * (27.0 - 18.0 * r + 2.0 * r * r) * (-r / 3.0).exp(),
        (3, 1) => 8.0 / (27.0 * s6) * r * (1.0 - r / 6.0) * (-r / 3.0).exp(),
        (3, 2) => 4.0 / (81.0 * 30f64.sqrt()) * r * r * (-r / 3.0).exp(),
        _ => 0.0,
    }
}

/// Radial probability density P(r) = r^2 R_nl(r)^2 (per a0).
pub fn prob(n: u32, l: u32, r: f64) -> f64 {
    r * r * radial(n, l, r).powi(2)
}

/// Radial nodes (r > 0 where R changes sign), by bisection on a fine scan; in a0.
pub fn radial_nodes(n: u32, l: u32) -> Vec<f64> {
    let (mut out, top, h) = (vec![], 4.0 * (n * n) as f64 + 10.0, 0.001);
    let mut r = h;
    let mut prev = radial(n, l, r);
    while r < top {
        let nx = r + h;
        let cur = radial(n, l, nx);
        if prev * cur < 0.0 {
            let (mut a, mut b) = (r, nx);
            for _ in 0..60 {
                let m = 0.5 * (a + b);
                if radial(n, l, a) * radial(n, l, m) <= 0.0 {
                    b = m;
                } else {
                    a = m;
                }
            }
            out.push(0.5 * (a + b));
        }
        prev = cur;
        r = nx;
    }
    out
}

/// Local maxima of P(r), in a0 (the last is the main peak for s orbitals), refined by golden-section search.
pub fn peaks(n: u32, l: u32) -> Vec<f64> {
    let (mut out, top, h) = (vec![], 4.0 * (n * n) as f64 + 10.0, 0.002);
    let mut r = h;
    while r < top {
        let (p0, p1, p2) = (prob(n, l, r - h), prob(n, l, r), prob(n, l, r + h));
        if p1 > p0 && p1 >= p2 && p1 > 1e-9 {
            let (mut a, mut b) = (r - h, r + h);
            let g = (5f64.sqrt() - 1.0) / 2.0;
            for _ in 0..80 {
                let (c, d) = (b - g * (b - a), a + g * (b - a));
                if prob(n, l, c) > prob(n, l, d) {
                    b = d;
                } else {
                    a = c;
                }
            }
            out.push(0.5 * (a + b));
        }
        r += h;
    }
    out
}

/// Expectation value of r: a0 (3 n^2 - l (l + 1)) / 2.
pub fn mean_r(n: u32, l: u32) -> f64 {
    (3.0 * (n * n) as f64 - (l * (l + 1)) as f64) / 2.0
}

/// Integral of P(r) from 0 to `top` (trapezoid, `steps` panels).
pub fn integral(n: u32, l: u32, top: f64, steps: usize) -> f64 {
    let h = top / steps as f64;
    (0..=steps).map(|i| prob(n, l, i as f64 * h) * if i == 0 || i == steps { 0.5 } else { 1.0 }).sum::<f64>() * h
}

/// Quantum numbers of a subshell label `"2p"`: `(n, l)`.
pub fn parse_nl(s: &str) -> Option<(u32, u32)> {
    let s = s.trim().to_lowercase();
    let (d, rest) = s.split_at(s.find(|c: char| !c.is_ascii_digit())?);
    let n: u32 = d.parse().ok()?;
    let l = match rest.chars().next()? {
        's' => 0,
        'p' => 1,
        'd' => 2,
        'f' => 3,
        _ => return None,
    };
    if n == 0 || l >= n {
        return None;
    }
    Some((n, l))
}

pub fn letter(l: u32) -> char {
    ['s', 'p', 'd', 'f', 'g'][l.min(4) as usize]
}

/// Radial nodes of an (n, l) orbital: n - l - 1.
pub fn radial_node_count(n: u32, l: u32) -> u32 {
    n - l - 1
}

/// The allowed magnetic quantum numbers of l: -l ..= l.
pub fn ml_values(l: u32) -> Vec<i32> {
    (-(l as i32)..=l as i32).collect()
}

/// Names of the real orbitals of a subshell.
pub fn real_orbitals(l: u32) -> Vec<&'static str> {
    match l {
        0 => vec!["s"],
        1 => vec!["px", "py", "pz"],
        2 => vec!["dz2", "dxz", "dyz", "dxy", "dx2-y2"],
        _ => vec![],
    }
}

/// Real angular function of the direction `(x, y, z)` (a unit vector), normalised over the sphere (the integral of f^2 over
/// the solid angle is 1).
pub fn angular(name: &str, x: f64, y: f64, z: f64) -> f64 {
    match name {
        "s" => 0.5 / PI.sqrt(),
        "px" => (3.0 / (4.0 * PI)).sqrt() * x,
        "py" => (3.0 / (4.0 * PI)).sqrt() * y,
        "pz" => (3.0 / (4.0 * PI)).sqrt() * z,
        "dz2" => (5.0 / (16.0 * PI)).sqrt() * (3.0 * z * z - 1.0),
        "dxz" => (15.0 / (4.0 * PI)).sqrt() * x * z,
        "dyz" => (15.0 / (4.0 * PI)).sqrt() * y * z,
        "dxy" => (15.0 / (4.0 * PI)).sqrt() * x * y,
        "dx2-y2" => (15.0 / (16.0 * PI)).sqrt() * (x * x - y * y),
        _ => 0.0,
    }
}

/// Wave function psi = R_nl(r) f(direction) at the point `(x, y, z)` (a0) of the real orbital `name` (e.g. `"pz"`).
pub fn psi(n: u32, l: u32, name: &str, x: f64, y: f64, z: f64) -> f64 {
    let r = (x * x + y * y + z * z).sqrt();
    if r < 1e-12 {
        return if l == 0 { radial(n, l, 0.0) * angular(name, 0.0, 0.0, 1.0) } else { 0.0 };
    }
    radial(n, l, r) * angular(name, x / r, y / r, z / r)
}

/// The integral of f^2 over the sphere by a Fibonacci grid (should be 1).
pub fn angular_norm(name: &str) -> f64 {
    let n = 20000;
    let ga = PI * (3.0 - 5f64.sqrt());
    let mut s = 0.0;
    for i in 0..n {
        let z = 1.0 - 2.0 * (i as f64 + 0.5) / n as f64;
        let rr = (1.0 - z * z).sqrt();
        let (x, y) = (rr * (ga * i as f64).cos(), rr * (ga * i as f64).sin());
        s += angular(name, x, y, z).powi(2);
    }
    s * 4.0 * PI / n as f64
}
