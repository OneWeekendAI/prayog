//! Bohr model for `phys_bohr`: hydrogen-like orbits, energy levels and spectral series. Pure functions; `z` is the nuclear
//! charge number, `n` the principal quantum number, lengths in angstrom (or units of a0), energies in eV, wavelengths in nm.

/// Bohr radius in angstrom.
pub const A0_ANGSTROM: f64 = 0.529177;
/// Rydberg energy in eV (ground-state binding energy of hydrogen).
pub const RY_EV: f64 = 13.605693;
/// `h c` in eV nm.
pub const HC_EV_NM: f64 = 1239.84198;
/// Rydberg constant in 1/m.
pub const R_INF: f64 = 1.0973731568e7;
/// Speed of the electron in the first Bohr orbit of hydrogen, m/s (`alpha c`).
pub const V1_MS: f64 = 2.18769126e6;

/// `n^2` as a float (no integer overflow).
fn sq(n: u32) -> f64 {
    (n as f64) * (n as f64)
}

/// Orbit radius `r_n = n^2 a0 / Z` in angstrom.
pub fn radius_angstrom(n: u32, z: f64) -> f64 {
    sq(n) * A0_ANGSTROM / z
}
/// Orbit radius in units of `a0`.
pub fn radius_a0(n: u32, z: f64) -> f64 {
    sq(n) / z
}
/// Level energy `E_n = -13.6 Z^2 / n^2` in eV.
pub fn energy_ev(n: u32, z: f64) -> f64 {
    -RY_EV * z * z / sq(n)
}
/// Orbital speed `v_n = Z v_1 / n` in m/s.
pub fn speed_ms(n: u32, z: f64) -> f64 {
    V1_MS * z / n as f64
}
/// Wavenumber `1/lambda = R Z^2 (1/nf^2 - 1/ni^2)` in 1/m for a transition between `a` and `b` (always positive).
pub fn wavenumber(a: u32, b: u32, z: f64) -> f64 {
    let (lo, hi) = (a.min(b) as f64, a.max(b) as f64);
    R_INF * z * z * (1.0 / (lo * lo) - 1.0 / (hi * hi))
}
/// Wavelength in nm of the line between levels `a` and `b` (Rydberg formula, vacuum).
pub fn wavelength_nm(a: u32, b: u32, z: f64) -> f64 {
    1e9 / wavenumber(a, b, z)
}
/// Photon energy in eV of the line between `a` and `b`: `|E_a - E_b|`.
pub fn delta_ev(a: u32, b: u32, z: f64) -> f64 {
    (energy_ev(a, z) - energy_ev(b, z)).abs()
}
/// Series limit wavelength in nm (`ni -> infinity`) of the series ending on `nf`.
pub fn limit_nm(nf: u32, z: f64) -> f64 {
    1e9 / (R_INF * z * z / sq(nf))
}
/// `nf` of a named series (`lyman`, `balmer`, `paschen`).
pub fn series_nf(name: &str) -> Option<u32> {
    match name {
        "lyman" => Some(1),
        "balmer" => Some(2),
        "paschen" => Some(3),
        _ => None,
    }
}
/// Region of a wavelength: `UV` below 380 nm, `visible` to 750 nm, else `IR`.
pub fn region(nm: f64) -> &'static str {
    if nm < 380.0 {
        "UV"
    } else if nm <= 750.0 {
        "visible"
    } else {
        "IR"
    }
}
