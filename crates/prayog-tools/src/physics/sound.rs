//! Sound, closed forms for `phys_sound`: resonances of an air column and sound level.
//!
//! Open-open pipe (both ends open): `f_n = n v / (2 L)`, `n = 1, 2, 3, ...`. Closed-open pipe (one end closed): `f_n = n v / (4 L)`,
//! `n = 1, 3, 5, ...`. The displacement is zero (node N) at a closed end and largest (antinode A) at an open end.
//! Sound level `beta = 10 log10(I / I0)` dB with `I0 = 1e-12 W/m^2`; a point source gives `I ∝ 1 / r^2`.
use std::f64::consts::PI;

/// Threshold of hearing `I0` in W/m^2.
pub const I0: f64 = 1e-12;

/// Kind of air column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pipe {
    /// Open at both ends.
    Open,
    /// Closed at one end, open at the other.
    Closed,
}

/// Is `n` an allowed harmonic number for the pipe: any `n >= 1` for open-open, odd `n` for closed-open.
pub fn harmonic_ok(kind: Pipe, n: u32) -> bool {
    n >= 1 && (kind == Pipe::Open || n % 2 == 1)
}
/// Frequency of harmonic `n` in Hz (`n v / (2 L)` open, `n v / (4 L)` closed).
pub fn f_n(kind: Pipe, n: u32, l: f64, v: f64) -> f64 {
    let d = if kind == Pipe::Open { 2.0 } else { 4.0 };
    n as f64 * v / (d * l)
}
/// Wavelength of harmonic `n`: `v / f_n`.
pub fn wavelength(kind: Pipe, n: u32, l: f64) -> f64 {
    let d = if kind == Pipe::Open { 2.0 } else { 4.0 };
    d * l / n as f64
}
/// Displacement nodes along the tube, measured from the closed end (closed-open) or the left end (open-open), in metres.
/// Open-open: `(k + 1/2) L / n`, `k = 0..n-1` (n nodes). Closed-open: `2 k L / n`, `k = 0..(n-1)/2` (`(n+1)/2` nodes, one at the closed end).
pub fn nodes(kind: Pipe, n: u32, l: f64) -> Vec<f64> {
    match kind {
        Pipe::Open => (0..n).map(|k| (k as f64 + 0.5) * l / n as f64).collect(),
        Pipe::Closed => (0..=(n - 1) / 2).map(|k| 2.0 * k as f64 * l / n as f64).collect(),
    }
}
/// Displacement antinodes, same origin. Open-open: `k L / n`, `k = 0..n` (n + 1, both ends). Closed-open: `(2 k + 1) L / n`,
/// `k = 0..(n-1)/2` (`(n+1)/2`, one at the open end).
pub fn antinodes(kind: Pipe, n: u32, l: f64) -> Vec<f64> {
    match kind {
        Pipe::Open => (0..=n).map(|k| k as f64 * l / n as f64).collect(),
        Pipe::Closed => (0..=(n - 1) / 2).map(|k| (2 * k + 1) as f64 * l / n as f64).collect(),
    }
}
/// Normalised displacement amplitude `s(x)` of the standing wave (peak 1) at `x` metres from the left end.
pub fn displacement(kind: Pipe, n: u32, l: f64, x: f64) -> f64 {
    match kind {
        Pipe::Open => (n as f64 * PI * x / l).cos(),
        Pipe::Closed => (n as f64 * PI * x / (2.0 * l)).sin(),
    }
}
/// End correction of an open end, `0.6 r` for a tube of radius `r`.
pub fn end_correction(r: f64) -> f64 {
    0.6 * r
}

/// Sound level in dB for intensity `i` in W/m^2: `10 log10(i / I0)`.
pub fn level_db(i: f64) -> f64 {
    10.0 * (i / I0).log10()
}
/// Intensity in W/m^2 for a level in dB: `I0 10^(beta/10)`.
pub fn intensity(db: f64) -> f64 {
    I0 * 10f64.powf(db / 10.0)
}
/// Intensity at distance `r2` given `i1` at `r1` (point source, inverse square): `i1 (r1/r2)^2`.
pub fn intensity_at(i1: f64, r1: f64, r2: f64) -> f64 {
    i1 * (r1 / r2) * (r1 / r2)
}
/// Level change (dB) moving from `r1` to `r2`: `-20 log10(r2 / r1)`.
pub fn level_change(r1: f64, r2: f64) -> f64 {
    -20.0 * (r2 / r1).log10()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9 * (1.0 + b.abs()), "{a} vs {b}");
    }

    #[test]
    fn open_and_closed_frequencies() {
        near(f_n(Pipe::Open, 1, 0.5, 343.0), 343.0);
        near(f_n(Pipe::Open, 3, 0.5, 343.0), 1029.0);
        near(f_n(Pipe::Closed, 1, 0.5, 343.0), 171.5);
        near(f_n(Pipe::Closed, 5, 0.5, 343.0), 857.5);
        near(wavelength(Pipe::Open, 2, 1.0), 1.0);
        near(wavelength(Pipe::Closed, 3, 1.0), 4.0 / 3.0);
        assert!(harmonic_ok(Pipe::Open, 2) && !harmonic_ok(Pipe::Closed, 2) && harmonic_ok(Pipe::Closed, 3) && !harmonic_ok(Pipe::Open, 0));
    }

    #[test]
    fn node_and_antinode_counts_and_positions() {
        for n in 1..=8 {
            assert_eq!(nodes(Pipe::Open, n, 2.0).len(), n as usize);
            assert_eq!(antinodes(Pipe::Open, n, 2.0).len(), n as usize + 1);
        }
        for n in [1u32, 3, 5, 7] {
            assert_eq!(nodes(Pipe::Closed, n, 2.0).len(), (n as usize).div_ceil(2));
            assert_eq!(antinodes(Pipe::Closed, n, 2.0).len(), (n as usize).div_ceil(2));
            near(nodes(Pipe::Closed, n, 2.0)[0], 0.0);
            near(*antinodes(Pipe::Closed, n, 2.0).last().unwrap(), 2.0);
        }
        // displacement vanishes at every node and is +-1 at every antinode
        for (k, n) in [(Pipe::Open, 3u32), (Pipe::Closed, 5)] {
            for x in nodes(k, n, 1.7) {
                near(displacement(k, n, 1.7, x), 0.0);
            }
            for x in antinodes(k, n, 1.7) {
                near(displacement(k, n, 1.7, x).abs(), 1.0);
            }
        }
        near(nodes(Pipe::Closed, 3, 3.0)[1], 2.0);
    }

    #[test]
    fn decibels_and_inverse_square() {
        near(level_db(1e-6), 60.0);
        near(level_db(1e-12), 0.0);
        near(intensity(60.0), 1e-6);
        near(level_db(2e-6) - level_db(1e-6), 10.0 * 2f64.log10());
        assert!((level_db(2e-6) - level_db(1e-6) - 3.0103).abs() < 1e-4);
        assert!((level_change(1.0, 2.0) + 6.0206).abs() < 1e-4);
        near(intensity_at(1e-6, 1.0, 2.0), 0.25e-6);
        near(level_db(intensity_at(1e-6, 1.0, 10.0)), 40.0);
        near(end_correction(0.05), 0.03);
    }
}
