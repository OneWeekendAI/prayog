//! Pure Doppler-effect maths for `phys_doppler`.

/// Observed frequency for a source of frequency `f0` in a medium where waves travel at `c`.
/// `vs` is the source's speed component towards the observer (positive when approaching, negative when receding),
/// `vo` the observer's speed component towards the source (positive when approaching): `f' = f0 (c + vo) / (c - vs)`.
/// A source straight ahead of a stationary observer gives `f0 c / (c - vs)`, behind it `f0 c / (c + vs)` (pass `-vs`).
/// At `vs >= c` there is no steady tone (the shock front passes instead) and the result is NaN.
pub fn doppler_freq(f0: f64, c: f64, vs: f64, vo: f64) -> f64 {
    if c - vs <= 0.0 {
        return f64::NAN;
    }
    f0 * (c + vo) / (c - vs)
}
