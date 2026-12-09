//! RL circuit for `phys_rl`: current growth and decay through a resistor and an inductor, the time constant
//! `tau = L/R`, the inductor voltage `V_L = L di/dt` and the stored energy `U = 1/2 L i^2`. Pure functions, SI units
//! (volts, ohms, henries, amperes, seconds, joules).

/// Time constant `tau = L / R`.
pub fn tau(l: f64, r: f64) -> f64 {
    l / r
}
/// Growth after the switch closes at `t = 0` (i = 0 then): `i = (V/R)(1 - e^(-t/tau))`.
pub fn growth(v: f64, r: f64, l: f64, t: f64) -> f64 {
    v / r * (1.0 - (-t / tau(l, r)).exp())
}
/// Decay from `i0` once the source is shorted out at `t = 0`: `i = I0 e^(-t/tau)`.
pub fn decay(i0: f64, r: f64, l: f64, t: f64) -> f64 {
    i0 * (-t / tau(l, r)).exp()
}
/// Growth rate `di/dt = (V/L) e^(-t/tau)`.
pub fn didt_growth(v: f64, r: f64, l: f64, t: f64) -> f64 {
    v / l * (-t / tau(l, r)).exp()
}
/// Decay rate `di/dt = -(I0/tau) e^(-t/tau)`.
pub fn didt_decay(i0: f64, r: f64, l: f64, t: f64) -> f64 {
    -i0 / tau(l, r) * (-t / tau(l, r)).exp()
}
/// Inductor voltage `V_L = L di/dt`.
pub fn v_l(l: f64, didt: f64) -> f64 {
    l * didt
}
/// Stored energy `U = 1/2 L i^2`.
pub fn energy(l: f64, i: f64) -> f64 {
    0.5 * l * i * i
}
