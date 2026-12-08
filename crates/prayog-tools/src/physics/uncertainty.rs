//! Heisenberg uncertainty for `phys_uncertainty`: a Gaussian wave packet `psi(x) ~ exp(-(1 - i b) x^2 / (4 sx^2))`.
//! `|psi|^2` has standard deviation `sx` for every `b`; its Fourier transform has `sp = hbar sqrt(1 + b^2) / (2 sx)`, so
//! `sx sp = (hbar / 2) sqrt(1 + b^2) >= hbar / 2`, with equality for `b = 0` (the minimum-uncertainty packet).
//! Pure functions, SI units (metres, kg m/s) unless a name says otherwise.
pub use super::debroglie::{HBAR, M_ALPHA, M_ELECTRON, M_NEUTRON, M_PROTON};

/// Spread of the momentum density of a Gaussian packet of position spread `sx` (m) and phase curvature `b`: kg m/s.
pub fn sigma_p(sx: f64, b: f64) -> f64 {
    HBAR * (1.0 + b * b).sqrt() / (2.0 * sx)
}
/// Product `sx sp / (hbar / 2) = sqrt(1 + b^2)`.
pub fn product_factor(b: f64) -> f64 {
    (1.0 + b * b).sqrt()
}
/// Phase curvature `b` that gives `sx sp = factor * hbar / 2` (`factor >= 1`).
pub fn curvature_for_factor(factor: f64) -> f64 {
    (factor * factor - 1.0).max(0.0).sqrt()
}
/// Normalised `|psi|^2` of spread `s` at `x` (same units as `s`).
pub fn density(x: f64, s: f64) -> f64 {
    (-x * x / (2.0 * s * s)).exp() / (s * (2.0 * std::f64::consts::PI).sqrt())
}

/// Numerical check with a discrete Fourier transform, in units hbar = 1 and `sx = 1`: samples `psi(x)` of the packet with
/// curvature `b` on `n` points over `+-half` , transforms it, and returns `(sx, sp)` computed as the standard deviations of
/// `|psi|^2` and `|phi(k)|^2` (hbar = 1, so `p = k`). Expect `sx sp = sqrt(1 + b^2) / 2`.
pub fn numeric_spreads(b: f64, n: usize, half: f64) -> (f64, f64) {
    let dx = 2.0 * half / n as f64;
    let xs: Vec<f64> = (0..n).map(|i| -half + dx * i as f64).collect();
    let psi: Vec<(f64, f64)> = xs.iter().map(|&x| {
        let a = (-x * x / 4.0).exp();
        let ph = b * x * x / 4.0;
        (a * ph.cos(), a * ph.sin())
    }).collect();
    let sx = std_dev(&xs, &psi.iter().map(|c| c.0 * c.0 + c.1 * c.1).collect::<Vec<_>>());
    // direct DFT: phi(k_j) = sum psi(x_i) exp(-i k_j x_i), k_j = 2 pi (j - n/2) / (n dx)
    let dk = 2.0 * std::f64::consts::PI / (n as f64 * dx);
    let ks: Vec<f64> = (0..n).map(|j| dk * (j as f64 - n as f64 / 2.0)).collect();
    let phi2: Vec<f64> = ks.iter().map(|&k| {
        let (mut re, mut im) = (0.0, 0.0);
        for (x, c) in xs.iter().zip(&psi) {
            let (s, co) = (k * x).sin_cos();
            re += c.0 * co + c.1 * s;
            im += c.1 * co - c.0 * s;
        }
        re * re + im * im
    }).collect();
    (sx, std_dev(&ks, &phi2))
}
fn std_dev(x: &[f64], w: &[f64]) -> f64 {
    let tot: f64 = w.iter().sum();
    let mean: f64 = x.iter().zip(w).map(|(a, b)| a * b).sum::<f64>() / tot;
    (x.iter().zip(w).map(|(a, b)| (a - mean).powi(2) * b).sum::<f64>() / tot).sqrt()
}
