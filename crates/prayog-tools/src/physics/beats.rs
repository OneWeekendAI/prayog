//! Beats, closed forms for `phys_beats`: two waves `y1 = A cos(2 pi f1 t)` and `y2 = A cos(2 pi f2 t)` at one point. By
//! `cos a + cos b = 2 cos((a - b)/2) cos((a + b)/2)` the sum is `2 A cos(pi (f1 - f2) t) cos(2 pi f_avg t)`: a carrier at
//! `f_avg = (f1 + f2)/2` inside the envelope `2 A |cos(pi (f1 - f2) t)|`, which repeats at `f_beat = |f1 - f2|`.
use std::f64::consts::PI;

/// Beat frequency `|f1 - f2|`.
pub fn f_beat(f1: f64, f2: f64) -> f64 {
    (f1 - f2).abs()
}
/// Beat period `1 / f_beat` (infinite for equal frequencies).
pub fn beat_period(f1: f64, f2: f64) -> f64 {
    1.0 / f_beat(f1, f2)
}
/// Mean frequency of the carrier `(f1 + f2) / 2`.
pub fn f_avg(f1: f64, f2: f64) -> f64 {
    0.5 * (f1 + f2)
}
/// One wave `A cos(2 pi f t)`.
pub fn wave(a: f64, f: f64, t: f64) -> f64 {
    a * (2.0 * PI * f * t).cos()
}
/// Superposition `y1 + y2`.
pub fn sum(a: f64, f1: f64, f2: f64, t: f64) -> f64 {
    wave(a, f1, t) + wave(a, f2, t)
}
/// Envelope `2 A |cos(pi (f1 - f2) t)|`.
pub fn envelope(a: f64, f1: f64, f2: f64, t: f64) -> f64 {
    2.0 * a * (PI * (f1 - f2) * t).cos().abs()
}
/// The sum written as signed envelope times carrier: `2 A cos(pi (f1 - f2) t) cos(2 pi f_avg t)` (equal to [`sum`]).
pub fn sum_product_form(a: f64, f1: f64, f2: f64, t: f64) -> f64 {
    2.0 * a * (PI * (f1 - f2) * t).cos() * (2.0 * PI * f_avg(f1, f2) * t).cos()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9 * (1.0 + b.abs()), "{a} vs {b}");
    }

    #[test]
    fn beat_frequency_period_and_mean() {
        near(f_beat(10.0, 12.0), 2.0);
        near(f_beat(12.0, 10.0), 2.0);
        near(beat_period(440.0, 444.0), 0.25);
        near(f_avg(10.0, 11.0), 10.5);
    }

    #[test]
    fn envelope_values_at_known_times() {
        // f1 = 10, f2 = 12: envelope peaks (2A) at t = 0 and 1/2, zero at 1/4 and 3/4
        near(envelope(1.5, 10.0, 12.0, 0.0), 3.0);
        near(envelope(1.5, 10.0, 12.0, 0.5), 3.0);
        near(envelope(1.5, 10.0, 12.0, 0.25), 0.0);
        near(envelope(1.5, 10.0, 12.0, 0.75), 0.0);
        // non-integer frequencies: f_beat = 1.5, so 2A cos(pi 1.5 0.1) = 2A cos(0.15 pi)
        near(envelope(2.0, 10.5, 12.0, 0.1), 4.0 * (0.15 * PI).cos());
        near(envelope(2.0, 12.0, 10.5, 0.1), 4.0 * (0.15 * PI).cos());
        // the envelope repeats with the beat period
        near(envelope(1.0, 10.0, 11.0, 0.3), envelope(1.0, 10.0, 11.0, 1.3));
    }

    #[test]
    fn sum_is_the_product_form_and_stays_in_the_envelope() {
        let (a, f1, f2) = (2.0, 10.0, 11.0);
        let mut peak = 0.0f64;
        for i in 0..=4000 {
            let t = 2.0 * i as f64 / 4000.0;
            near(sum(a, f1, f2, t), sum_product_form(a, f1, f2, t));
            assert!(sum(a, f1, f2, t).abs() <= envelope(a, f1, f2, t) + 1e-12);
            peak = peak.max(sum(a, f1, f2, t).abs());
        }
        assert!((peak - 2.0 * a).abs() < 1e-3, "{peak}");
    }
}
