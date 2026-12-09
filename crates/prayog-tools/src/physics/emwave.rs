//! Plane electromagnetic wave for `phys_emwave`: the vacuum constants, the field of a plane wave travelling along +x and the
//! relations c = E0/B0, c = f lambda, I = 1/2 c eps0 E0^2. Pure functions, SI units. The wave is `E` along y and `B` along z
//! (linear) or both rotating about x (circular); `theta = k x - w t`.

/// Speed of light in vacuum, m/s (exact).
pub const C: f64 = 299_792_458.0;
/// Vacuum permittivity, F/m.
pub const EPS0: f64 = 8.854_187_812_8e-12;
/// Vacuum permeability, H/m.
pub const MU0: f64 = 1.256_637_062_12e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pol {
    Linear,
    Circular,
}

/// Wavelength lambda = c / f, m.
pub fn wavelength(f: f64) -> f64 {
    C / f
}
/// Frequency f = c / lambda, Hz.
pub fn frequency(lambda: f64) -> f64 {
    C / lambda
}
/// Magnetic amplitude B0 = E0 / c, T.
pub fn b0(e0: f64) -> f64 {
    e0 / C
}
/// Wave number k = 2 pi / lambda, rad/m.
pub fn wave_number(lambda: f64) -> f64 {
    std::f64::consts::TAU / lambda
}
/// Angular frequency w = 2 pi f, rad/s.
pub fn omega(f: f64) -> f64 {
    std::f64::consts::TAU * f
}
/// Time-averaged intensity of a linearly polarised wave, I = 1/2 c eps0 E0^2, W/m^2.
pub fn intensity_linear(e0: f64) -> f64 {
    0.5 * C * EPS0 * e0 * e0
}
/// Intensity of the wave of polarisation `pol` whose electric field has amplitude (circular: constant magnitude) `e0`.
/// A circular wave is two perpendicular linear waves of amplitude e0 a quarter period apart, so it carries twice as much.
pub fn intensity(pol: Pol, e0: f64) -> f64 {
    match pol {
        Pol::Linear => intensity_linear(e0),
        Pol::Circular => 2.0 * intensity_linear(e0),
    }
}
/// Name of the band of the electromagnetic spectrum a wavelength (m) falls in.
pub fn band(lambda: f64) -> &'static str {
    match lambda {
        l if l >= 1.0 => "radio",
        l if l >= 1e-3 => "microwave",
        l if l >= 7.5e-7 => "infrared",
        l if l >= 3.8e-7 => "visible",
        l if l >= 1e-8 => "ultraviolet",
        l if l >= 1e-11 => "X-ray",
        _ => "gamma",
    }
}

/// `component = s sin(theta) + c cos(theta)` for the y and z parts of E / E0 and of B / B0.
pub type Coef = [(f64, f64); 2];
/// The unit fields as coefficients: (E / E0, B / B0), each as [y, z] with (sin, cos) coefficients.
pub fn unit_coeffs(pol: Pol) -> (Coef, Coef) {
    match pol {
        // E = E0 sin(theta) y, B = B0 sin(theta) z
        Pol::Linear => ([(1.0, 0.0), (0.0, 0.0)], [(0.0, 0.0), (1.0, 0.0)]),
        // E = E0 (sin y + cos z), B = x_hat x E / c = B0 (-cos y + sin z)
        Pol::Circular => ([(1.0, 0.0), (0.0, 1.0)], [(0.0, -1.0), (1.0, 0.0)]),
    }
}
/// Fields at position `x` (m) and time `t` (s) as 3-vectors (E in V/m, B in T), wave number `k`, angular frequency `w`.
pub fn fields(pol: Pol, e0: f64, k: f64, w: f64, x: f64, t: f64) -> ([f64; 3], [f64; 3]) {
    let th = k * x - w * t;
    let (s, c) = (th.sin(), th.cos());
    let (ec, bc) = unit_coeffs(pol);
    let ev = |q: (f64, f64)| e0 * (q.0 * s + q.1 * c);
    let bv = |q: (f64, f64)| b0(e0) * (q.0 * s + q.1 * c);
    ([0.0, ev(ec[0]), ev(ec[1])], [0.0, bv(bc[0]), bv(bc[1])])
}
