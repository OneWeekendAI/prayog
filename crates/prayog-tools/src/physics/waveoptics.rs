//! Wave optics, closed forms for `phys_waveoptics`. Lengths in metres, angles in radians, `sin_t` is `sin(theta)`.
//! Double slit (slit separation `d`, screen distance `D`, wavelength `lam`): bright fringes at `d sin(theta) = m lam`, i.e.
//! `y_m = m lam D / d` (small angles), dark ones at `(m + 1/2) lam D / d`, fringe width `beta = lam D / d`,
//! `I = I0 cos^2(pi d y / (lam D))`. Single slit (width `a`): minima at `a sin(theta) = m lam` (m = 1, 2, ...), central maximum
//! of width `2 lam D / a`, `I = I0 (sin(alpha)/alpha)^2` with `alpha = pi a sin(theta) / lam`. Grating: `d sin(theta) = m lam`.
use std::f64::consts::PI;

/// Fringe width `lam D / d` (spacing of neighbouring bright fringes, small angles).
pub fn fringe_width(lam: f64, big_d: f64, d: f64) -> f64 {
    lam * big_d / d
}
/// Position of the m-th bright fringe `m lam D / d` (m = 0 is the centre).
pub fn bright_y(m: f64, lam: f64, big_d: f64, d: f64) -> f64 {
    m * fringe_width(lam, big_d, d)
}
/// Position of the m-th dark fringe `(m + 1/2) lam D / d`, m = 0, 1, ... on the positive side (m = -1 is the mirror of m = 0).
pub fn dark_y(m: f64, lam: f64, big_d: f64, d: f64) -> f64 {
    (m + 0.5) * fringe_width(lam, big_d, d)
}
/// Double-slit intensity `I0 cos^2(pi d sin(theta) / lam)` for point sources (two thin slits).
pub fn ydse_intensity_sin(i0: f64, lam: f64, d: f64, sin_t: f64) -> f64 {
    i0 * (PI * d * sin_t / lam).cos().powi(2)
}
/// `sin(alpha)/alpha` (1 at 0).
pub fn sinc(alpha: f64) -> f64 {
    if alpha.abs() < 1e-8 {
        1.0 - alpha * alpha / 6.0
    } else {
        alpha.sin() / alpha
    }
}
/// Single-slit intensity `I0 (sin(alpha)/alpha)^2`, `alpha = pi a sin(theta) / lam`.
pub fn single_slit_intensity_sin(i0: f64, lam: f64, a: f64, sin_t: f64) -> f64 {
    i0 * sinc(PI * a * sin_t / lam).powi(2)
}
/// Double slit with finite slit width `a`: the cos^2 fringes under the single-slit envelope.
pub fn ydse_envelope_intensity_sin(i0: f64, lam: f64, d: f64, a: f64, sin_t: f64) -> f64 {
    single_slit_intensity_sin(ydse_intensity_sin(i0, lam, d, sin_t), lam, a, sin_t)
}
/// `sin(theta)` of the point `y` on a screen at distance `D` (exact geometry).
pub fn sin_of(y: f64, big_d: f64) -> f64 {
    y / y.hypot(big_d)
}
/// `sin(theta_m) = m lam / a` of the m-th single-slit minimum, or `None` when it would exceed 1 (slit narrower than the
/// wavelength has no minima at all).
pub fn minimum_sin(m: u32, lam: f64, a: f64) -> Option<f64> {
    let s = m as f64 * lam / a;
    (s < 1.0).then_some(s)
}
/// Screen position of the m-th single-slit minimum, exact `D tan(theta_m)` (`m lam D / a` for small angles); `None` when
/// `m lam / a >= 1`.
pub fn minimum_y(m: u32, lam: f64, big_d: f64, a: f64) -> Option<f64> {
    minimum_sin(m, lam, a).map(|s| big_d * s / (1.0 - s * s).sqrt())
}
/// Width of the central maximum, small angles: `2 lam D / a`.
pub fn central_width(lam: f64, big_d: f64, a: f64) -> f64 {
    2.0 * lam * big_d / a
}
/// Grating: `sin(theta_m) = m lam / d`, or `None` when the order does not exist (`|m lam / d| > 1`).
pub fn grating_sin(m: i32, lam: f64, d: f64) -> Option<f64> {
    let s = m as f64 * lam / d;
    (s.abs() <= 1.0).then_some(s)
}
/// Highest grating order that exists: `floor(d / lam)`.
pub fn max_order(lam: f64, d: f64) -> u32 {
    (d / lam + 1e-9).floor() as u32
}
/// Approximate sRGB colour (`#rrggbb`) of a visible wavelength in nm (380 to 780; outside this range the nearest end, dimmed).
pub fn wavelength_rgb(nm: f64) -> [f64; 3] {
    let w = nm;
    let (r, g, b) = if w < 440.0 {
        ((440.0 - w) / 60.0, 0.0, 1.0)
    } else if w < 490.0 {
        (0.0, (w - 440.0) / 50.0, 1.0)
    } else if w < 510.0 {
        (0.0, 1.0, (510.0 - w) / 20.0)
    } else if w < 580.0 {
        ((w - 510.0) / 70.0, 1.0, 0.0)
    } else if w < 645.0 {
        (1.0, (645.0 - w) / 65.0, 0.0)
    } else {
        (1.0, 0.0, 0.0)
    };
    let f = if w < 420.0 { 0.3 + 0.7 * (w - 380.0).max(0.0) / 40.0 } else if w > 700.0 { 0.3 + 0.7 * (780.0 - w).max(0.0) / 80.0 } else { 1.0 };
    let gam = |c: f64| (c.clamp(0.0, 1.0) * f).powf(0.8);
    [gam(r), gam(g), gam(b)]
}
/// Hex colour of the wavelength, blended `k` (0 to 1) from a dark background `bg` to full colour.
pub fn hex_at(rgb: [f64; 3], bg: [f64; 3], k: f64) -> String {
    let c = |i: usize| ((bg[i] + (rgb[i] - bg[i]) * k.clamp(0.0, 1.0)) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", c(0), c(1), c(2))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9 * (1.0 + b.abs()), "{a} vs {b}");
    }

    #[test]
    fn ydse_fringe_width_and_positions() {
        // 550 nm, D = 2 m, d = 0.5 mm: beta = 2.2 mm
        near(fringe_width(550e-9, 2.0, 0.5e-3), 2.2e-3);
        near(bright_y(3.0, 550e-9, 2.0, 0.5e-3), 6.6e-3);
        near(bright_y(-2.0, 550e-9, 2.0, 0.5e-3), -4.4e-3);
        near(dark_y(0.0, 550e-9, 2.0, 0.5e-3), 1.1e-3);
        near(dark_y(-1.0, 550e-9, 2.0, 0.5e-3), -1.1e-3);
    }

    #[test]
    fn ydse_intensity_peaks_and_zeros() {
        let (lam, dd, d) = (600e-9, 1.0, 0.3e-3);
        let b = fringe_width(lam, dd, d);
        let sn = |y: f64| y / dd; // small angle
        near(ydse_intensity_sin(2.0, lam, d, 0.0), 2.0);
        near(ydse_intensity_sin(1.0, lam, d, sn(b)), 1.0);
        assert!(ydse_intensity_sin(1.0, lam, d, sn(0.5 * b)) < 1e-12);
        assert!(ydse_intensity_sin(1.0, lam, d, sn(1.5 * b)) < 1e-12);
        near(ydse_intensity_sin(1.0, lam, d, sn(0.25 * b)), 0.5);
    }

    #[test]
    fn single_slit_minima_and_centre() {
        near(single_slit_intensity_sin(3.0, 500e-9, 1e-4, 0.0), 3.0);
        // first minimum: a sin(theta) = lam
        assert!(single_slit_intensity_sin(1.0, 500e-9, 1e-4, 500e-9 / 1e-4) < 1e-20);
        assert!(single_slit_intensity_sin(1.0, 500e-9, 1e-4, 2.0 * 500e-9 / 1e-4) < 1e-20);
        near(central_width(500e-9, 2.0, 1e-4), 0.02);
        // exact minimum position approaches m lam D / a for small angles
        let y = minimum_y(2, 500e-9, 2.0, 1e-4).unwrap();
        assert!((y - 0.02).abs() / 0.02 < 1e-4, "{y}");
        // secondary maximum near alpha = 1.43 pi is about 4.7 percent
        let s = 1.4303 * 500e-9 / 1e-4;
        assert!((single_slit_intensity_sin(1.0, 500e-9, 1e-4, s) - 0.0472).abs() < 5e-4);
    }

    #[test]
    fn narrow_slit_has_no_minima() {
        // a < lam: m lam / a > 1 for every m, the pattern has no zero
        assert!(minimum_sin(1, 600e-9, 400e-9).is_none());
        assert!(minimum_y(1, 600e-9, 1.0, 400e-9).is_none());
        assert!(minimum_sin(1, 600e-9, 601e-9).is_some());
        // intensity stays finite and positive up to grazing angles
        for k in 0..100 {
            let i = single_slit_intensity_sin(1.0, 600e-9, 400e-9, k as f64 / 100.0);
            assert!(i.is_finite() && i > 0.0 && i <= 1.0, "{i}");
        }
    }

    #[test]
    fn envelope_modulates_fringes() {
        let (lam, d, a) = (500e-9, 1e-4, 2e-5);
        // fringe max at sin = lam / d falls under the single-slit envelope
        let s = lam / d;
        near(ydse_envelope_intensity_sin(1.0, lam, d, a, s), single_slit_intensity_sin(1.0, lam, a, s));
        // envelope zero removes the fringe (d = 5 a: order 5 missing)
        assert!(ydse_envelope_intensity_sin(1.0, lam, d, a, 5.0 * lam / d) < 1e-20);
    }

    #[test]
    fn grating_orders() {
        near(grating_sin(2, 500e-9, 2e-6).unwrap(), 0.5);
        assert!(grating_sin(5, 500e-9, 2e-6).is_none());
        assert_eq!(max_order(500e-9, 2e-6), 4);
    }

    #[test]
    fn colours_follow_the_spectrum() {
        let c = |nm: f64| wavelength_rgb(nm);
        assert!(c(650.0)[0] > 0.9 && c(650.0)[2] < 0.05);
        assert!(c(550.0)[1] > 0.9);
        assert!(c(460.0)[2] > 0.9 && c(460.0)[0] < 0.05);
        assert_eq!(hex_at([1.0, 0.0, 0.0], [0.0, 0.0, 0.0], 1.0), "#ff0000");
        assert_eq!(hex_at([1.0, 0.0, 0.0], [0.0, 0.0, 0.0], 0.0), "#000000");
    }
}
