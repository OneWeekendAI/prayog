//! Polarisation, closed forms for `phys_polarisation`. Angles in radians. An ideal polariser turns unpolarised light of
//! intensity `I0` into linearly polarised light of `I0 / 2`; polarised light of intensity `I` meeting a polariser whose axis
//! is at angle `theta` to its polarisation passes `I cos^2(theta)` (Malus's law). Brewster: unpolarised light meeting an
//! interface from index `n1` to `n2` at `theta_B = atan(n2 / n1)` reflects fully polarised (perpendicular to the plane of
//! incidence) because the reflected and refracted rays are 90 degrees apart (`theta_B + theta_r = 90`); the Fresnel
//! reflectances `Rs = rs^2`, `Rp = rp^2` give `Rp(theta_B) = 0`.

/// Malus's law: intensity after a polariser at angle `theta` to the light's polarisation.
pub fn malus(i_in: f64, theta: f64) -> f64 {
    i_in * theta.cos().powi(2)
}

/// Unpolarised light through the first ideal polariser: half is passed.
pub fn after_first(i0: f64) -> f64 {
    i0 / 2.0
}

/// Intensities after each polariser of a train whose transmission axes are at `axes` (absolute angles), for unpolarised `i0`.
pub fn train(i0: f64, axes: &[f64]) -> Vec<f64> {
    let mut out = Vec::with_capacity(axes.len());
    for (k, &a) in axes.iter().enumerate() {
        let prev = if k == 0 { after_first(i0) } else { malus(out[k - 1], a - axes[k - 1]) };
        out.push(prev);
    }
    out
}

/// Brewster's angle `atan(n2 / n1)` for light going from index `n1` into `n2`.
pub fn brewster(n1: f64, n2: f64) -> f64 {
    (n2 / n1).atan()
}

/// Refraction angle from Snell's law, or `None` beyond the critical angle.
pub fn refraction(n1: f64, n2: f64, theta_i: f64) -> Option<f64> {
    let s = n1 * theta_i.sin() / n2;
    (s.abs() <= 1.0).then(|| s.asin())
}

/// Fresnel amplitude reflection coefficients `(rs, rp)`, or `None` beyond the critical angle (total reflection).
pub fn fresnel_amp(n1: f64, n2: f64, theta_i: f64) -> Option<(f64, f64)> {
    let t = refraction(n1, n2, theta_i)?;
    let (ci, ct) = (theta_i.cos(), t.cos());
    Some(((n1 * ci - n2 * ct) / (n1 * ci + n2 * ct), (n2 * ci - n1 * ct) / (n2 * ci + n1 * ct)))
}

/// Reflectances `(Rs, Rp)`; both 1 beyond the critical angle.
pub fn reflectance(n1: f64, n2: f64, theta_i: f64) -> (f64, f64) {
    fresnel_amp(n1, n2, theta_i).map_or((1.0, 1.0), |(s, p)| (s * s, p * p))
}

#[cfg(test)]
mod tests {
    use super::*;
    const D: f64 = std::f64::consts::PI / 180.0;

    #[test]
    fn malus_values() {
        for (deg, want) in [(0.0, 1.0), (30.0, 0.75), (45.0, 0.5), (60.0, 0.25), (90.0, 0.0)] {
            assert!((malus(1.0, deg * D) - want).abs() < 1e-12, "{deg}");
        }
    }

    #[test]
    fn first_polariser_halves_and_three_give_an_eighth() {
        assert_eq!(after_first(8.0), 4.0);
        assert!(train(1.0, &[0.0, 90.0 * D])[1].abs() < 1e-12);
        let t = train(1.0, &[0.0, 45.0 * D, 90.0 * D]);
        assert!((t[0] - 0.5).abs() < 1e-12 && (t[1] - 0.25).abs() < 1e-12 && (t[2] - 0.125).abs() < 1e-12);
    }

    #[test]
    fn brewster_angles_and_right_angle() {
        assert!((brewster(1.0, 1.5) / D - 56.309_932_474).abs() < 1e-6);
        assert!((brewster(1.0, 1.33) / D - 53.06).abs() < 0.01, "water n = 1.33");
        assert!((brewster(1.0, 4.0 / 3.0) / D - 53.130_102).abs() < 1e-5);
        for (n1, n2) in [(1.0, 1.5), (1.0, 1.333), (1.5, 1.0), (1.2, 2.4)] {
            let tb = brewster(n1, n2);
            assert!((tb + refraction(n1, n2, tb).unwrap() - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
            assert!(fresnel_amp(n1, n2, tb).unwrap().1.abs() < 1e-12, "Rp = 0 at theta_B");
            assert!(reflectance(n1, n2, tb).0 > 0.0);
        }
    }

    #[test]
    fn fresnel_normal_incidence_and_grazing() {
        let (rs, rp) = reflectance(1.0, 1.5, 0.0);
        assert!((rs - 0.04).abs() < 1e-12 && (rp - 0.04).abs() < 1e-12);
        let (rs, rp) = reflectance(1.0, 1.5, 89.999 * D);
        assert!(rs > 0.99 && rp > 0.99);
        assert_eq!(reflectance(1.5, 1.0, 80.0 * D), (1.0, 1.0));
    }
}
