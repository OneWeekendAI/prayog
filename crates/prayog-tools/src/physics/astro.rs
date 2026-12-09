//! Astronomy helpers for `phys_astro`. Pure functions, SI except where the name says otherwise.
pub const C: f64 = 299_792_458.0;
pub const H_PLANCK: f64 = 6.626_070_15e-34;
pub const K_B: f64 = 1.380_649e-23;
pub const SIGMA: f64 = 5.670_374_419e-8;
/// Wien displacement constant in m K.
pub const WIEN_B: f64 = 2.897_771_955e-3;
pub const R_SUN_M: f64 = 6.957e8;
pub const L_SUN_W: f64 = 3.828e26;
pub const T_SUN: f64 = 5772.0;
/// Light years in one parsec.
pub const LY_PER_PC: f64 = 3.261_563_8;

/// The planets: name, semi-major axis in AU, period in years.
pub const PLANETS: [(&str, f64, f64); 8] = [
    ("Mercury", 0.3871, 0.2408),
    ("Venus", 0.7233, 0.6152),
    ("Earth", 1.0, 1.0),
    ("Mars", 1.5237, 1.8808),
    ("Jupiter", 5.2026, 11.862),
    ("Saturn", 9.5549, 29.457),
    ("Uranus", 19.218, 84.011),
    ("Neptune", 30.110, 164.79),
];

/// T^2 / a^3 (years squared per AU cubed).
pub fn kepler_ratio(a_au: f64, t_yr: f64) -> f64 {
    t_yr * t_yr / (a_au * a_au * a_au)
}
/// Stellar distance in parsecs from a parallax in arcseconds.
pub fn parallax_distance_pc(p_arcsec: f64) -> f64 {
    1.0 / p_arcsec
}
/// Planck spectral radiance B_lambda in W per m^2 per sr per m.
pub fn planck(lambda_m: f64, t: f64) -> f64 {
    let x = H_PLANCK * C / (lambda_m * K_B * t);
    2.0 * H_PLANCK * C * C / lambda_m.powi(5) / x.exp_m1()
}
/// Wien peak wavelength in metres.
pub fn wien_peak_m(t: f64) -> f64 {
    WIEN_B / t
}
/// Power radiated per unit area, sigma T^4, in W/m^2.
pub fn stefan_flux(t: f64) -> f64 {
    SIGMA * t.powi(4)
}
/// L = 4 pi R^2 sigma T^4 in watts (R in metres).
pub fn luminosity_w(r_m: f64, t: f64) -> f64 {
    4.0 * std::f64::consts::PI * r_m * r_m * stefan_flux(t)
}
/// Redshift z = (observed - rest) / rest.
pub fn redshift(rest: f64, observed: f64) -> f64 {
    (observed - rest) / rest
}
/// Hubble's law v = H0 d (km/s, with H0 in km/s/Mpc and d in Mpc).
pub fn hubble_velocity(h0: f64, d_mpc: f64) -> f64 {
    h0 * d_mpc
}
/// Relativistic Doppler redshift for recession speed fraction beta.
pub fn z_relativistic(beta: f64) -> f64 {
    ((1.0 + beta) / (1.0 - beta)).sqrt() - 1.0
}
/// Main-sequence luminosity (solar units) at temperature T, interpolated log-log through a table.
pub fn main_sequence_l(t: f64) -> f64 {
    const TB: [(f64, f64); 8] = [(2800.0, 1.5e-3), (3500.0, 0.02), (4500.0, 0.25), (5778.0, 1.0), (7500.0, 6.0), (10000.0, 50.0), (20000.0, 2.0e4), (40000.0, 3.0e5)];
    interp_loglog(&TB, t)
}
fn interp_loglog(tb: &[(f64, f64)], t: f64) -> f64 {
    let t = t.clamp(tb[0].0, tb[tb.len() - 1].0);
    for w in tb.windows(2) {
        if t <= w[1].0 {
            let f = (t.ln() - w[0].0.ln()) / (w[1].0.ln() - w[0].0.ln());
            return (w[0].1.ln() + f * (w[1].1.ln() - w[0].1.ln())).exp();
        }
    }
    tb[tb.len() - 1].1
}
/// Radius in solar radii from luminosity and temperature in solar units.
pub fn radius_solar(l_sun: f64, t: f64) -> f64 {
    l_sun.sqrt() * (T_SUN / t).powi(2)
}
