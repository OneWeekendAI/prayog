//! Pure maths for `phys_maxwell`: the Maxwell-Boltzmann speed distribution of an ideal gas.
//! `m` is the particle mass in unified atomic mass units (numerically the molar mass in g/mol), `t` the temperature in K.

/// Boltzmann constant, J/K (exact SI value).
pub const K_B: f64 = 1.380_649e-23;
/// Unified atomic mass unit in kg.
pub const U_KG: f64 = 1.660_539_066_60e-27;

fn kt_over_m(t: f64, m_u: f64) -> f64 {
    K_B * t / (m_u * U_KG)
}

/// Root-mean-square speed sqrt(3kT/m), m/s.
pub fn v_rms(t: f64, m_u: f64) -> f64 {
    (3.0 * kt_over_m(t, m_u)).sqrt()
}

/// Most probable speed sqrt(2kT/m), m/s.
pub fn v_p(t: f64, m_u: f64) -> f64 {
    (2.0 * kt_over_m(t, m_u)).sqrt()
}

/// Mean speed sqrt(8kT/(pi m)), m/s.
pub fn v_mean(t: f64, m_u: f64) -> f64 {
    (8.0 * kt_over_m(t, m_u) / std::f64::consts::PI).sqrt()
}

/// Probability density of the speed, f(v) = 4 pi (m / 2 pi k T)^(3/2) v^2 exp(-m v^2 / 2kT), per m/s.
pub fn pdf(v: f64, t: f64, m_u: f64) -> f64 {
    let a = 1.0 / (2.0 * kt_over_m(t, m_u)); // m / 2kT
    4.0 * std::f64::consts::PI * (a / std::f64::consts::PI).powf(1.5) * v * v * (-a * v * v).exp()
}
