//! Pure maths for `phys_fourier`: sine-series coefficients of the square, sawtooth and triangle waves of amplitude `a`
//! and period 2 pi, partial sums, and the exact waves. f(theta) = sum_n b_n sin(n theta); no scene access.
use std::f64::consts::PI;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wave {
    Square,
    Sawtooth,
    Triangle,
}

impl Wave {
    pub fn parse(s: &str) -> Option<Wave> {
        match s {
            "square" => Some(Wave::Square),
            "sawtooth" => Some(Wave::Sawtooth),
            "triangle" => Some(Wave::Triangle),
            _ => None,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Wave::Square => "square",
            Wave::Sawtooth => "sawtooth",
            Wave::Triangle => "triangle",
        }
    }
}

/// Coefficient b_n of sin(n theta) for amplitude `a`: square 4a/(n pi) for odd n; sawtooth 2a(-1)^(n+1)/(n pi);
/// triangle 8a(-1)^((n-1)/2)/(n^2 pi^2) for odd n. Zero for the missing (even) harmonics.
pub fn coefficient(w: Wave, n: usize, a: f64) -> f64 {
    if n == 0 {
        return 0.0;
    }
    let nf = n as f64;
    match w {
        Wave::Square if n % 2 == 1 => 4.0 * a / (nf * PI),
        Wave::Sawtooth => 2.0 * a * if n % 2 == 1 { 1.0 } else { -1.0 } / (nf * PI),
        Wave::Triangle if n % 2 == 1 => 8.0 * a * if (n / 2).is_multiple_of(2) { 1.0 } else { -1.0 } / (nf * nf * PI * PI),
        _ => 0.0,
    }
}

/// Partial sum of the harmonics 1..=`nmax` at phase `theta`.
pub fn partial_sum(w: Wave, nmax: usize, a: f64, theta: f64) -> f64 {
    (1..=nmax).map(|n| coefficient(w, n, a) * (n as f64 * theta).sin()).sum()
}

/// The exact wave at `theta` (period 2 pi): square +-a, sawtooth rising from -a to a, triangle peaking at a.
pub fn exact(w: Wave, a: f64, theta: f64) -> f64 {
    match w {
        Wave::Square => {
            let s = theta.sin();
            if s > 0.0 {
                a
            } else if s < 0.0 {
                -a
            } else {
                0.0
            }
        }
        Wave::Sawtooth => a * ((theta + PI).rem_euclid(2.0 * PI) / PI - 1.0),
        Wave::Triangle => a * 2.0 / PI * theta.sin().asin(),
    }
}

/// Harmonic numbers up to `nmax` whose coefficient is not zero.
pub fn harmonics(w: Wave, nmax: usize) -> Vec<usize> {
    (1..=nmax).filter(|n| coefficient(w, *n, 1.0) != 0.0).collect()
}
