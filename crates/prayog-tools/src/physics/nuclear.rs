//! Radioactive decay for `phys_nuclear`: the exponential law, half-life, activity, the two-step Bateman chain and a
//! deterministic random decay of a grid of nuclei. Pure functions; `lambda` is a decay constant in 1/time, times in any one unit.

/// Half-life `T = ln 2 / lambda`.
pub fn half_life(lambda: f64) -> f64 {
    std::f64::consts::LN_2 / lambda
}
/// Decay constant `lambda = ln 2 / T`.
pub fn lambda_of_half_life(t_half: f64) -> f64 {
    std::f64::consts::LN_2 / t_half
}
/// Undecayed nuclei `N(t) = N0 e^(-lambda t)`.
pub fn n_at(n0: f64, lambda: f64, t: f64) -> f64 {
    n0 * (-lambda * t).exp()
}
/// Activity `A = lambda N`.
pub fn activity(lambda: f64, n: f64) -> f64 {
    lambda * n
}
/// Daughter population of the chain parent (`l1`) -> daughter (`l2`) -> stable, starting with `n0` parents:
/// `N2 = N0 l1 / (l2 - l1) (e^(-l1 t) - e^(-l2 t))` (the limit `N0 l t e^(-l t)` when the constants are equal).
pub fn bateman_n2(n0: f64, l1: f64, l2: f64, t: f64) -> f64 {
    if ((l2 - l1) / l1).abs() < 1e-9 {
        n0 * l1 * t * (-l1 * t).exp()
    } else {
        n0 * l1 / (l2 - l1) * ((-l1 * t).exp() - (-l2 * t).exp())
    }
}
/// Time at which the daughter peaks: `t = ln(l1 / l2) / (l1 - l2)` (`1 / l` for equal constants).
pub fn peak_time(l1: f64, l2: f64) -> f64 {
    if ((l1 - l2) / l1).abs() < 1e-9 {
        1.0 / l1
    } else {
        (l1 / l2).ln() / (l1 - l2)
    }
}
/// splitmix64 step.
fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}
/// Decay time of nucleus `i` for a given `seed`: exponentially distributed with rate `lambda` (inverse-CDF sampling).
pub fn decay_time(seed: u64, i: usize, lambda: f64) -> f64 {
    let u = ((mix(seed ^ mix(i as u64 + 1)) >> 11) as f64 + 0.5) / (1u64 << 53) as f64;
    -u.ln() / lambda
}
/// Number of the `n` nuclei still undecayed at time `t`.
pub fn survivors(seed: u64, n: usize, lambda: f64, t: f64) -> usize {
    (0..n).filter(|&i| decay_time(seed, i, lambda) > t).count()
}
