//! Photoelectric effect for `phys_photoelectric`: photon energy, the maximum kinetic energy `KE = hf - phi`, the stopping
//! potential, the threshold frequency and the shape of the photocurrent curve. Pure functions; SI units unless the name
//! says eV, nm or V.

/// Planck constant, J s (exact).
pub const H: f64 = 6.626_070_15e-34;
/// Elementary charge, C (exact).
pub const E: f64 = 1.602_176_634e-19;
/// Speed of light, m/s (exact).
pub const C: f64 = 299_792_458.0;
/// `h c` in eV nm.
pub const HC_EV_NM: f64 = 1239.84198;

/// Frequency in Hz of light of wavelength `nm`.
pub fn freq_of_wavelength(nm: f64) -> f64 {
    C / (nm * 1e-9)
}
/// Wavelength in nm of light of frequency `f` Hz.
pub fn wavelength_of_freq(f: f64) -> f64 {
    C / f * 1e9
}
/// Photon energy `h f` in eV.
pub fn photon_ev(f: f64) -> f64 {
    H * f / E
}
/// Photon energy `h c / lambda` in eV.
pub fn photon_ev_nm(nm: f64) -> f64 {
    HC_EV_NM / nm
}
/// Maximum kinetic energy in eV: `hf - phi`, or `None` below threshold (no emission).
pub fn ke_max_ev(photon_ev: f64, phi_ev: f64) -> Option<f64> {
    if photon_ev > phi_ev { Some(photon_ev - phi_ev) } else { None }
}
/// Threshold frequency `f0 = phi / h` in Hz.
pub fn threshold_hz(phi_ev: f64) -> f64 {
    phi_ev * E / H
}
/// Threshold wavelength `h c / phi` in nm.
pub fn threshold_nm(phi_ev: f64) -> f64 {
    HC_EV_NM / phi_ev
}
/// Stopping potential in volts: `V0 = KE_max / e` (numerically the KE in eV).
pub fn stopping_v(ke_ev: f64) -> f64 {
    ke_ev
}
/// Slope of the `V0` (or KE in J) against `f` line: `h / e` in V s.
pub fn slope_v_s() -> f64 {
    H / E
}
/// `KE_max` line value in eV at frequency `f`: `h f / e - phi` (negative below threshold: the line, not the physics).
pub fn line_ev(f: f64, phi_ev: f64) -> f64 {
    photon_ev(f) - phi_ev
}
/// Work function in eV of a named metal (lower case).
pub fn work_function(metal: &str) -> Option<f64> {
    Some(match metal {
        "cs" | "cesium" | "caesium" => 2.1,
        "k" | "potassium" => 2.2,
        "na" | "sodium" => 2.3,
        "ca" | "calcium" => 2.9,
        "zn" | "zinc" => 4.3,
        "cu" | "copper" => 4.7,
        "pt" | "platinum" => 5.65,
        _ => return None,
    })
}
/// Schematic photocurrent against the applied voltage, as a fraction of the saturation current: zero up to `-v0`, then a
/// smooth rise `u (2 - u)` over `v0 + v_sat` volts, flat after.
pub fn current_fraction(v: f64, v0: f64, v_sat: f64) -> f64 {
    let u = ((v + v0) / (v0 + v_sat)).clamp(0.0, 1.0);
    u * (2.0 - u)
}
