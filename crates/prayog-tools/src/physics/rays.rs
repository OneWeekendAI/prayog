//! Pure ray-optics maths for `phys_rays`: Snell's law, the critical angle, plane-mirror reflection and the
//! similar-triangle shadow. Angles are in degrees, measured from the surface normal.

/// Refraction angle r (degrees) from `n1 sin i = n2 sin r`; `None` for total internal reflection.
pub fn snell(n1: f64, n2: f64, i_deg: f64) -> Option<f64> {
    let s = n1 * i_deg.to_radians().sin() / n2;
    if s.abs() > 1.0 {
        None
    } else {
        Some(s.asin().to_degrees())
    }
}

/// Critical angle `asin(n2 / n1)` in degrees; only exists when light goes from the denser to the rarer medium.
pub fn critical_angle(n1: f64, n2: f64) -> Option<f64> {
    if n1 > n2 {
        Some((n2 / n1).asin().to_degrees())
    } else {
        None
    }
}

/// Angle of reflection for a plane mirror: equal to the angle of incidence.
pub fn reflect_angle(i_deg: f64) -> f64 {
    i_deg
}

/// Mirror image of a point in the horizontal mirror line `y = mirror_y`.
pub fn mirror_image(p: [f64; 2], mirror_y: f64) -> [f64; 2] {
    [p[0], 2.0 * mirror_y - p[1]]
}

/// Shadow cast on a screen by a block, from a point source. The source is at `sx`, the block's near face at
/// `bx` spans `[b0, b1]` in y, the screen is at `scx`; the grazing rays give similar triangles.
/// Returns `(shadow_y0, shadow_y1)` on the screen.
pub fn shadow_span(sx: f64, sy: f64, bx: f64, b0: f64, b1: f64, scx: f64) -> (f64, f64) {
    let k = (scx - sx) / (bx - sx);
    (sy + (b0 - sy) * k, sy + (b1 - sy) * k)
}
