//! Scalar wave field of point sources, slits (Huygens) and plane waves, for the `phys_wavefield` picture.
//!
//! Everything is a phasor: the displacement at a point is `Re[(re + i im) e^{-i w t}] = re cos(wt) + im sin(wt)`, so a
//! point's amplitude is `hypot(re, im)` and its time-averaged intensity is `amplitude^2 / 2`. Lengths are in any one
//! unit (the picture's world units); `lambda` is the wavelength in that unit.
use std::f64::consts::{PI, TAU};

/// A phasor `re + i im`.
pub type Phasor = [f64; 2];

/// A point source: position, amplitude and initial phase (radians).
#[derive(Debug, Clone, Copy)]
pub struct PointSource {
    pub x: f64,
    pub y: f64,
    pub amp: f64,
    pub phase: f64,
}

/// Distances below `lambda / 4` are treated as `lambda / 4`, which keeps the 1/sqrt(r) decay finite at a source.
pub fn r_floor(lambda: f64) -> f64 {
    0.25 * lambda
}

/// Superposition of equal-frequency point sources at `p`. Each contributes `amp e^{i (k r + phase)}`, times
/// `1/sqrt(r / lambda)` (a 2-D cylindrical wave, relative to unit amplitude at one wavelength) when `decay` is set.
pub fn sources_phasor(src: &[PointSource], lambda: f64, decay: bool, p: [f64; 2]) -> Phasor {
    let k = TAU / lambda;
    let mut acc = [0.0, 0.0];
    for s in src {
        let r = (p[0] - s.x).hypot(p[1] - s.y);
        let a = if decay { s.amp / (r.max(r_floor(lambda)) / lambda).sqrt() } else { s.amp };
        let th = k * r + s.phase;
        acc[0] += a * th.cos();
        acc[1] += a * th.sin();
    }
    acc
}

/// A travelling plane wave of amplitude `amp` going in direction `angle` (radians from +x): phasor `amp e^{i k n.p}`.
pub fn plane_phasor(amp: f64, lambda: f64, angle: f64, p: [f64; 2]) -> Phasor {
    let th = TAU / lambda * (p[0] * angle.cos() + p[1] * angle.sin());
    [amp * th.cos(), amp * th.sin()]
}

/// A barrier at `x = x0` with slits (`centres` are y positions, each `width` wide) lit by a unit plane wave from the left.
#[derive(Debug, Clone)]
pub struct SlitSetup {
    pub x0: f64,
    pub centres: Vec<f64>,
    pub width: f64,
    pub lambda: f64,
}

/// Centres of `n` slits `separation` apart (centre to centre), symmetric about `y_mid`.
pub fn slit_centres(n: usize, separation: f64, y_mid: f64) -> Vec<f64> {
    (0..n).map(|j| y_mid + (j as f64 - (n as f64 - 1.0) / 2.0) * separation).collect()
}

/// Huygens points per slit: about six per wavelength across the opening, 8 to 64.
pub fn huygens_points(width: f64, lambda: f64) -> usize {
    ((width / (lambda / 6.0)).ceil() as usize).clamp(8, 64)
}

/// The field at `p` behind (or in front of) the slits. Left of the barrier it is the incident unit plane wave.
/// Right of it, the sum over every slit of Huygens cylindrical wavelets `e^{i k r} / sqrt(lambda r)` across the
/// opening (weight `dy` each, Fresnel-Kirchhoff factor `e^{-i pi/4}`), so a wide opening carries the plane wave on
/// with amplitude about 1. A point on the barrier line itself is zero.
pub fn slit_phasor(s: &SlitSetup, p: [f64; 2]) -> Phasor {
    if p[0] < s.x0 {
        return plane_phasor(1.0, s.lambda, 0.0, [p[0] - s.x0, p[1]]);
    }
    let k = TAU / s.lambda;
    let m = huygens_points(s.width, s.lambda);
    let dy = s.width / m as f64;
    let mut acc = [0.0, 0.0];
    for c in &s.centres {
        for i in 0..m {
            let ys = c - s.width / 2.0 + (i as f64 + 0.5) * dy;
            let r = (p[0] - s.x0).hypot(p[1] - ys).max(r_floor(s.lambda) * 0.5);
            let a = dy / (s.lambda * r).sqrt();
            let th = k * r;
            acc[0] += a * th.cos();
            acc[1] += a * th.sin();
        }
    }
    let (c, sn) = ((-PI / 4.0).cos(), (-PI / 4.0).sin());
    [acc[0] * c - acc[1] * sn, acc[0] * sn + acc[1] * c]
}

/// Amplitude of a phasor.
pub fn amplitude(p: Phasor) -> f64 {
    p[0].hypot(p[1])
}

/// Time-averaged intensity of a phasor: `amplitude^2 / 2`.
pub fn intensity(p: Phasor) -> f64 {
    0.5 * (p[0] * p[0] + p[1] * p[1])
}

/// Displacement at wave phase `theta = w t`: `re cos(theta) + im sin(theta)`.
pub fn displacement(p: Phasor, theta: f64) -> f64 {
    p[0] * theta.cos() + p[1] * theta.sin()
}

/// Positions of the local maxima of a sampled curve `(position, value)` (sorted by position), each refined by a
/// parabola through its neighbours. Ends are never maxima.
pub fn fringe_positions(samples: &[(f64, f64)]) -> Vec<f64> {
    let mut out = vec![];
    for w in samples.windows(3) {
        let (a, b, c) = (w[0], w[1], w[2]);
        if b.1 > a.1 && b.1 >= c.1 {
            let den = a.1 - 2.0 * b.1 + c.1;
            let off = if den.abs() > 1e-300 { 0.5 * (a.1 - c.1) / den } else { 0.0 };
            out.push(b.0 + off.clamp(-1.0, 1.0) * (c.0 - a.0) / 2.0);
        }
    }
    out
}

/// Intensity along the vertical line `x = screen_x`, `n` samples from `y0` to `y1`.
pub fn screen_intensity(s: &SlitSetup, screen_x: f64, y0: f64, y1: f64, n: usize) -> Vec<(f64, f64)> {
    let n = n.max(2);
    (0..n)
        .map(|i| {
            let y = y0 + (y1 - y0) * i as f64 / (n - 1) as f64;
            (y, intensity(slit_phasor(s, [screen_x, y])))
        })
        .collect()
}

/// Bright fringe positions (y) of the slits on a screen at `screen_x`, found numerically.
pub fn slit_fringe_positions(s: &SlitSetup, screen_x: f64, y0: f64, y1: f64, n: usize) -> Vec<f64> {
    fringe_positions(&screen_intensity(s, screen_x, y0, y1, n))
}

/// Far-field fringe spacing of a double slit: `lambda L / d`.
pub fn fringe_spacing(lambda: f64, screen_distance: f64, separation: f64) -> f64 {
    lambda * screen_distance / separation
}
