//! Capacitors for `phys_capacitor`: series and parallel combinations, the parallel-plate capacitance with a dielectric
//! slab (partly or fully inserted), the stored energy and charge sharing between two capacitors. Pure functions, SI units
//! (farads, volts, coulombs, joules, metres).

/// Permittivity of free space, F/m.
pub const EPS0: f64 = 8.854_187_812_8e-12;

/// Series combination: `1/C = sum 1/C_i`.
pub fn series(c: &[f64]) -> f64 {
    1.0 / c.iter().map(|x| 1.0 / x).sum::<f64>()
}
/// Parallel combination: `C = sum C_i`.
pub fn parallel(c: &[f64]) -> f64 {
    c.iter().sum()
}
/// Parallel plates with a dielectric of constant `k` filling the whole gap: `C = k eps0 A / d`.
pub fn plate(k: f64, area: f64, d: f64) -> f64 {
    k * EPS0 * area / d
}
/// Slab of constant `k` slid in over the fraction `f` (0..1) of the plate area: two capacitors in parallel,
/// `C = eps0 A / d (f k + 1 - f)`.
pub fn plate_partial(k: f64, f: f64, area: f64, d: f64) -> f64 {
    EPS0 * area / d * (f * k + 1.0 - f)
}
/// Stored energy `U = 1/2 C V^2`.
pub fn energy(c: f64, v: f64) -> f64 {
    0.5 * c * v * v
}
/// Common voltage after two capacitors (charged to signed `v1`, `v2`) are joined: `V = (C1 V1 + C2 V2) / (C1 + C2)`.
pub fn shared_voltage(c1: f64, v1: f64, c2: f64, v2: f64) -> f64 {
    (c1 * v1 + c2 * v2) / (c1 + c2)
}
/// Energy lost when the two are joined: `C1 C2 / (2 (C1 + C2)) (V1 - V2)^2`.
pub fn sharing_loss(c1: f64, v1: f64, c2: f64, v2: f64) -> f64 {
    c1 * c2 / (2.0 * (c1 + c2)) * (v1 - v2) * (v1 - v2)
}
