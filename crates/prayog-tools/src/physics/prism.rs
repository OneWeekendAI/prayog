//! Prism, closed forms for `phys_prism`. Angles in radians, wavelengths in nm. A ray meets the first face at incidence `i1`
//! (from the face normal) and refracts with Snell's law `sin i1 = n sin r1`; inside the prism of apex angle `A` the angles
//! at the two faces add up to `r1 + r2 = A`; at the second face `sin e = n sin r2` (no emergent ray when `n sin r2 > 1`:
//! total internal reflection). The deviation from the original direction is `delta = i1 + e - A`. It is smallest for the
//! symmetric passage `i1 = e`, `r1 = r2 = A/2`: `delta_min = 2 asin(n sin(A/2)) - A`, so `n = sin((A + delta_min)/2) / sin(A/2)`.
//! Dispersion uses Cauchy's law `n(lambda) = B + C / lambda^2` (lambda in micrometres; defaults for crown glass).

/// Cauchy coefficient B of crown glass (about BK7).
pub const CROWN_B: f64 = 1.5046;
/// Cauchy coefficient C of crown glass, in um^2.
pub const CROWN_C: f64 = 0.00420;
/// Cauchy coefficients of a dense flint glass (stronger dispersion).
pub const FLINT_B: f64 = 1.6700;
/// Cauchy coefficient C of the dense flint glass, in um^2.
pub const FLINT_C: f64 = 0.01150;

/// Cauchy's refractive index `B + C / lambda^2` with `lambda` in nm and `c` in um^2.
pub fn cauchy(b: f64, c: f64, lam_nm: f64) -> f64 {
    let um = lam_nm / 1000.0;
    b + c / (um * um)
}

/// The angles of a ray through the prism.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Passage {
    /// Refraction angle at the first face.
    pub r1: f64,
    /// Incidence angle on the second face, `A - r1`.
    pub r2: f64,
    /// Emergent angle, `asin(n sin r2)`.
    pub e: f64,
    /// Deviation `i1 + e - A`.
    pub delta: f64,
}

/// Inside the prism: `(r1, r2, n sin r2)` for incidence `i1`; `n sin r2 > 1` means total internal reflection at face 2.
pub fn inside(a: f64, n: f64, i1: f64) -> (f64, f64, f64) {
    let r1 = (i1.sin() / n).asin();
    let r2 = a - r1;
    (r1, r2, n * r2.sin())
}

/// The full passage, or `None` when the ray is totally internally reflected at the second face.
pub fn pass(a: f64, n: f64, i1: f64) -> Option<Passage> {
    let (r1, r2, s) = inside(a, n, i1);
    (s.abs() <= 1.0).then(|| {
        let e = s.asin();
        Passage { r1, r2, e, delta: i1 + e - a }
    })
}

/// Deviation `i1 + e - A`, or `None` for total internal reflection.
pub fn deviation(a: f64, n: f64, i1: f64) -> Option<f64> {
    pass(a, n, i1).map(|p| p.delta)
}

/// Minimum deviation `2 asin(n sin(A/2)) - A`, or `None` when `n sin(A/2) > 1` (no ray emerges at any incidence).
pub fn min_deviation(a: f64, n: f64) -> Option<f64> {
    let x = n * (a / 2.0).sin();
    (x <= 1.0).then(|| 2.0 * x.asin() - a)
}

/// Incidence angle of the minimum deviation, `(A + delta_min) / 2`.
pub fn min_incidence(a: f64, delta_min: f64) -> f64 {
    (a + delta_min) / 2.0
}

/// Refractive index from the apex angle and the measured minimum deviation, `sin((A + dm)/2) / sin(A/2)`.
pub fn n_from_min(a: f64, delta_min: f64) -> f64 {
    ((a + delta_min) / 2.0).sin() / (a / 2.0).sin()
}

/// Smallest incidence angle (can be negative: the ray then arrives from the other side of the normal) at which a ray still
/// emerges, `asin(n sin(A - asin(1/n)))`; `None` when no incidence works (`A > 2 asin(1/n)`).
pub fn first_emergent_incidence(a: f64, n: f64) -> Option<f64> {
    let crit = (1.0 / n).asin();
    let s = n * (a - crit).sin();
    (a <= 2.0 * crit && s.abs() <= 1.0).then(|| s.asin())
}

/// Critical angle of the glass-to-air face, `asin(1/n)`.
pub fn critical_angle(n: f64) -> f64 {
    (1.0 / n).asin()
}

#[cfg(test)]
mod tests {
    use super::*;
    const D: f64 = std::f64::consts::PI / 180.0;

    #[test]
    fn n_1_5_a_60_i_40_exact() {
        let p = pass(60.0 * D, 1.5, 40.0 * D).unwrap();
        assert!((p.r1 / D - 25.373_993_939).abs() < 1e-6, "{}", p.r1 / D);
        assert!((p.r2 / D - 34.626_006_061).abs() < 1e-6);
        assert!((p.e / D - 58.465_561_165).abs() < 1e-6);
        assert!((p.delta / D - 38.465_561_165).abs() < 1e-6);
        assert!((p.r1 + p.r2 - 60.0 * D).abs() < 1e-12);
    }

    #[test]
    fn minimum_deviation_formula_is_the_numeric_minimum() {
        for (a, n) in [(60.0, 1.5), (45.0, 1.62), (30.0, 1.33), (72.0, 1.45)] {
            let (a, dm) = (a * D, min_deviation(a * D, n).unwrap());
            let lo = first_emergent_incidence(a, n).unwrap().max(0.0) + 1e-9;
            let (mut best, mut arg) = (f64::MAX, 0.0);
            let steps = 200_000;
            for k in 0..=steps {
                let i = lo + (std::f64::consts::FRAC_PI_2 - lo) * k as f64 / steps as f64;
                if let Some(d) = deviation(a, n, i) {
                    if d < best {
                        (best, arg) = (d, i);
                    }
                }
            }
            assert!((best - dm).abs() < 1e-9, "A {} n {n}: {best} vs {dm}", a / D);
            assert!((arg - min_incidence(a, dm)).abs() < 1e-3, "argmin {} vs {}", arg / D, min_incidence(a, dm) / D);
            assert!((n_from_min(a, dm) - n).abs() < 1e-12);
            // the symmetric passage
            let p = pass(a, n, min_incidence(a, dm)).unwrap();
            assert!((p.e - min_incidence(a, dm)).abs() < 1e-12 && (p.r1 - p.r2).abs() < 1e-12 && (p.r1 - a / 2.0).abs() < 1e-12);
        }
        assert!((min_deviation(60.0 * D, 1.5).unwrap() / D - 37.180_755_781).abs() < 1e-6);
    }

    #[test]
    fn violet_deviates_more_than_red() {
        for (b, c) in [(CROWN_B, CROWN_C), (FLINT_B, FLINT_C)] {
            let (nv, nr) = (cauchy(b, c, 400.0), cauchy(b, c, 700.0));
            assert!(nv > nr);
            let (dv, dr) = (deviation(60.0 * D, nv, 55.0 * D).unwrap(), deviation(60.0 * D, nr, 55.0 * D).unwrap());
            assert!(dv > dr, "{dv} vs {dr}");
        }
        assert!((cauchy(CROWN_B, CROWN_C, 589.0) - 1.516_706_5).abs() < 1e-6);
    }

    #[test]
    fn total_internal_reflection() {
        // n = 1.5, A = 60: n sin(r2) = 1.2 > 1 at i1 = 10 degrees
        let (_, _, s) = inside(60.0 * D, 1.5, 10.0 * D);
        assert!(s > 1.0 && pass(60.0 * D, 1.5, 10.0 * D).is_none());
        // the threshold: just below it no ray, just above it a ray at grazing emergence
        let g = first_emergent_incidence(60.0 * D, 1.5).unwrap();
        assert!((g / D - 27.9).abs() < 0.1, "{}", g / D);
        assert!(deviation(60.0 * D, 1.5, g - 1e-4).is_none() && deviation(60.0 * D, 1.5, g + 1e-4).is_some());
        let e = pass(60.0 * D, 1.5, g + 1e-9).unwrap().e;
        assert!((e - std::f64::consts::FRAC_PI_2).abs() < 1e-3);
        // a prism too wide for the glass never lets a ray out: A > 2 asin(1/n)
        assert!(first_emergent_incidence(100.0 * D, 1.4).is_none() && min_deviation(100.0 * D, 1.4).is_none());
        assert!((critical_angle(1.5) / D - 41.810_3).abs() < 1e-3);
    }
}
