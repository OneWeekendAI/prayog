//! de Broglie matter waves for `phys_debroglie`: `lambda = h / p` for a particle and the standing wave on a Bohr orbit
//! (`n lambda = 2 pi r_n`). Pure functions, SI units throughout (metres, kilograms, seconds, joules).
use super::bohr;

/// Planck constant, J s (exact SI).
pub const H: f64 = 6.626_070_15e-34;
/// Reduced Planck constant, J s.
pub const HBAR: f64 = H / (2.0 * std::f64::consts::PI);
/// Elementary charge, C (exact SI); also joules per eV.
pub const E_CHARGE: f64 = 1.602_176_634e-19;
/// Speed of light, m/s.
pub const C: f64 = 299_792_458.0;
/// Electron mass, kg.
pub const M_ELECTRON: f64 = 9.109_383_701_5e-31;
/// Proton mass, kg.
pub const M_PROTON: f64 = 1.672_621_923_69e-27;
/// Neutron mass, kg.
pub const M_NEUTRON: f64 = 1.674_927_498_04e-27;
/// Alpha particle mass, kg.
pub const M_ALPHA: f64 = 6.644_657_335_7e-27;
/// Diameter of a hydrogen atom in its ground state, `2 a0`, in metres.
pub const ATOM_M: f64 = 2.0 * bohr::A0_ANGSTROM * 1e-10;

/// `(mass in kg, charge in units of e)` of a named particle.
pub fn particle(name: &str) -> Option<(f64, f64)> {
    match name {
        "electron" => Some((M_ELECTRON, 1.0)),
        "proton" => Some((M_PROTON, 1.0)),
        "neutron" => Some((M_NEUTRON, 0.0)),
        "alpha" => Some((M_ALPHA, 2.0)),
        _ => None,
    }
}
/// Momentum `p = m v`.
pub fn momentum(m: f64, v: f64) -> f64 {
    m * v
}
/// Momentum from kinetic energy (non-relativistic): `p = sqrt(2 m KE)`.
pub fn momentum_ke(m: f64, ke_j: f64) -> f64 {
    (2.0 * m * ke_j).sqrt()
}
/// de Broglie wavelength `lambda = h / p`.
pub fn wavelength(p: f64) -> f64 {
    H / p
}
/// Orbital speed of the electron on Bohr orbit `n` of hydrogen, m/s.
pub fn orbit_speed(n: u32) -> f64 {
    bohr::speed_ms(n, 1.0)
}
/// Orbit radius `r_n = n^2 a0` in metres.
pub fn orbit_radius_m(n: u32) -> f64 {
    bohr::radius_angstrom(n, 1.0) * 1e-10
}
/// Wavelength of the electron on orbit `n`: `h / (m v_n)`.
pub fn orbit_wavelength(n: u32) -> f64 {
    H / (M_ELECTRON * orbit_speed(n))
}
/// Orbit circumference `2 pi r_n` in metres.
pub fn orbit_circumference(n: u32) -> f64 {
    2.0 * std::f64::consts::PI * orbit_radius_m(n)
}
/// Angular momentum `m v_n r_n` of the electron on orbit `n` (equals `n hbar`).
pub fn orbit_angular_momentum(n: u32) -> f64 {
    M_ELECTRON * orbit_speed(n) * orbit_radius_m(n)
}
