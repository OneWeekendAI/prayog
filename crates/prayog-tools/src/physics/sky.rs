//! Pure maths for `phys_sky`: Moon phases from the Sun-Earth-Moon elongation, the Sun's latitude (declination) over the
//! year for Earth's tilted axis, daylight hours and local solar time. Degrees in, degrees out. No scene access.

/// Earth's axial tilt (obliquity) in degrees.
pub const TILT_DEG: f64 = 23.44;

/// Fraction of the Moon's disc that is lit as seen from Earth, for an elongation (angle Sun-Earth-Moon as seen from Earth's
/// orbit position, measured as the Moon's lead over the Sun) of `elong_deg`: `(1 - cos e) / 2`. 0 at new moon, 0.5 at the
/// quarters, 1 at full moon.
pub fn lit_fraction(elong_deg: f64) -> f64 {
    (1.0 - elong_deg.to_radians().cos()) / 2.0
}

/// The elongation wrapped to `[0, 360)`.
pub fn wrap_deg(deg: f64) -> f64 {
    deg.rem_euclid(360.0)
}

/// The eight phase names, in order of increasing elongation, starting with the new moon.
pub const PHASE_NAMES: [&str; 8] = ["New Moon", "Waxing Crescent", "First Quarter", "Waxing Gibbous", "Full Moon", "Waning Gibbous", "Last Quarter", "Waning Crescent"];

/// Phase name for an elongation: each of the eight phases covers 45 degrees centred on 0, 45, 90, ... degrees.
pub fn phase_name(elong_deg: f64) -> &'static str {
    let e = wrap_deg(elong_deg);
    PHASE_NAMES[(((e + 22.5) / 45.0).floor() as usize) % 8]
}

/// Latitude of the subsolar point (the Sun's declination) in degrees when Earth is `orbit_deg` degrees past the March equinox
/// on its orbit: `23.44 sin(orbit)`. +23.44 at the June solstice (90), 0 at the equinoxes (0, 180), -23.44 in December (270).
pub fn subsolar_lat_deg(orbit_deg: f64) -> f64 {
    TILT_DEG * orbit_deg.to_radians().sin()
}

/// Hours of daylight at latitude `lat_deg` when the Sun's declination is `decl_deg` (polar day 24, polar night 0).
pub fn daylight_hours(lat_deg: f64, decl_deg: f64) -> f64 {
    let x = -lat_deg.to_radians().tan() * decl_deg.to_radians().tan();
    if x >= 1.0 {
        0.0
    } else if x <= -1.0 {
        24.0
    } else {
        24.0 / std::f64::consts::PI * x.acos()
    }
}

/// Sun's elevation above the horizon at local noon, degrees: `90 - |lat - decl|`.
pub fn noon_elevation_deg(lat_deg: f64, decl_deg: f64) -> f64 {
    90.0 - (lat_deg - decl_deg).abs()
}

/// Local solar time in hours (0 to 24) of an observer whose angle (counter-clockwise from the +x axis, seen from above the north
/// pole, Sun on the -x side) is `obs_deg`: noon when the observer faces the Sun (180 degrees).
pub fn local_solar_hours(obs_deg: f64) -> f64 {
    (12.0 + (obs_deg - 180.0) / 15.0).rem_euclid(24.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fractions() {
        assert!(lit_fraction(0.0).abs() < 1e-12);
        assert!((lit_fraction(90.0) - 0.5).abs() < 1e-12);
        assert!((lit_fraction(180.0) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn names_and_noon() {
        assert_eq!(phase_name(359.0), "New Moon");
        assert_eq!(phase_name(90.0), "First Quarter");
        assert!((local_solar_hours(180.0) - 12.0).abs() < 1e-12);
        assert!((daylight_hours(0.0, 20.0) - 12.0).abs() < 1e-9);
    }
}
