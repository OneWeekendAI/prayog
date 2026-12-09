//! Series RLC circuit on an AC source for `phys_ac`: reactances, impedance, phase angle, rms current, power factor, average
//! power, resonance (`f0`, `Q`, bandwidth) and the ideal transformer. Pure functions, SI units (ohms, henries, farads, hertz,
//! volts, amperes, watts, radians). Phase `phi > 0` means the voltage leads the current (inductive, `XL > XC`).
use std::f64::consts::TAU;

/// Inductive reactance `XL = w L`.
pub fn x_l(w: f64, l: f64) -> f64 {
    w * l
}
/// Capacitive reactance `XC = 1 / (w C)`.
pub fn x_c(w: f64, c: f64) -> f64 {
    1.0 / (w * c)
}
/// Impedance magnitude `Z = sqrt(R^2 + (XL - XC)^2)`.
pub fn z(r: f64, xl: f64, xc: f64) -> f64 {
    r.hypot(xl - xc)
}
/// Phase angle of the voltage ahead of the current, `phi = atan((XL - XC) / R)` (rad).
pub fn phi(r: f64, xl: f64, xc: f64) -> f64 {
    (xl - xc).atan2(r)
}
/// rms current `V_rms / Z`.
pub fn i_rms(v_rms: f64, z: f64) -> f64 {
    v_rms / z
}
/// Power factor `cos(phi) = R / Z`.
pub fn power_factor(r: f64, z: f64) -> f64 {
    r / z
}
/// Average power `P = V_rms I_rms cos(phi)`.
pub fn power(v_rms: f64, i_rms: f64, phi: f64) -> f64 {
    v_rms * i_rms * phi.cos()
}
/// Resonant frequency `f0 = 1 / (2 pi sqrt(LC))` (Hz).
pub fn f0(l: f64, c: f64) -> f64 {
    1.0 / (TAU * (l * c).sqrt())
}
/// Quality factor `Q = (1/R) sqrt(L/C)`.
pub fn q_factor(r: f64, l: f64, c: f64) -> f64 {
    (l / c).sqrt() / r
}
/// Half-power bandwidth `f0 / Q = R / (2 pi L)` (Hz).
pub fn bandwidth(r: f64, l: f64) -> f64 {
    r / (TAU * l)
}
/// rms current at the frequency `f` (Hz).
pub fn i_at(v_rms: f64, r: f64, l: f64, c: f64, f: f64) -> f64 {
    let w = TAU * f;
    i_rms(v_rms, z(r, x_l(w, l), x_c(w, c)))
}
/// The three voltage phasors (rms) across R, L and C for the current `i` and the frequency `w`: `(V_R, V_L, V_C)`.
pub fn phasor_volts(i: f64, r: f64, xl: f64, xc: f64) -> (f64, f64, f64) {
    (i * r, i * xl, i * xc)
}
/// Ideal transformer secondary voltage `Vs = Vp Ns / Np`.
pub fn v_secondary(vp: f64, np: f64, ns: f64) -> f64 {
    vp * ns / np
}
/// The two half-power frequencies around resonance: `f0 (sqrt(1 + 1/4Q^2) -+ 1/2Q)`; their difference is exactly `f0 / Q`.
pub fn half_power(f0: f64, q: f64) -> (f64, f64) {
    let a = (1.0 + 1.0 / (4.0 * q * q)).sqrt();
    (f0 * (a - 0.5 / q), f0 * (a + 0.5 / q))
}
