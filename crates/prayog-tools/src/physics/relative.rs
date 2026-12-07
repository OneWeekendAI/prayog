//! Pure relative-motion maths for `phys_relative`: a boat crossing a river (two frames: the banks and the water) and
//! rain seen by a walker (two frames: the ground and the walker). SI units; angles in degrees.
//!
//! River axes: x runs downstream along the banks, y runs straight across. The boat heading `a` is measured from
//! straight across, positive toward upstream, so the boat's velocity relative to the water is
//! `(-v_boat sin a, v_boat cos a)` and the river carries it `(v_river, 0)`.

/// Everything about one crossing, in the ground (bank) frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crossing {
    /// Resultant velocity components (m/s): downstream and across.
    pub vx: f64,
    pub vy: f64,
    pub speed: f64,
    /// Resultant direction from straight across, positive downstream (deg).
    pub angle_across_deg: f64,
    /// Resultant direction from the bank, 0 = along the current, 90 = straight across (deg).
    pub angle_bank_deg: f64,
    /// Crossing time `w / (v_boat cos a)` (s).
    pub time: f64,
    /// Distance carried downstream (negative = upstream of the start) by the time the far bank is reached (m).
    pub drift: f64,
    /// Length of the path over the ground (m).
    pub path: f64,
}

/// Velocity of the boat relative to the water for heading `a_deg`: `(-v_boat sin a, v_boat cos a)`.
pub fn boat_rel_water(v_boat: f64, a_deg: f64) -> (f64, f64) {
    let a = a_deg.to_radians();
    (-v_boat * a.sin(), v_boat * a.cos())
}

/// Cross a river of width `w` at heading `a_deg` (needs `cos a > 0`).
pub fn cross(v_boat: f64, v_river: f64, w: f64, a_deg: f64) -> Crossing {
    let (bx, by) = boat_rel_water(v_boat, a_deg);
    let (vx, vy) = (v_river + bx, by);
    let time = w / by;
    Crossing { vx, vy, speed: vx.hypot(vy), angle_across_deg: vx.atan2(vy).to_degrees(), angle_bank_deg: vy.atan2(vx).to_degrees(), time, drift: vx * time, path: vx.hypot(vy) * time }
}

/// Heading with no drift (the shortest path, straight across the ground): `sin a = v_river / v_boat`.
/// `None` unless the boat is faster than the river.
pub fn zero_drift_angle_deg(v_boat: f64, v_river: f64) -> Option<f64> {
    (v_boat > v_river).then(|| (v_river / v_boat).asin().to_degrees())
}

/// Heading that minimises the drift: the zero-drift heading when `v_boat > v_river`, else `sin a = v_boat / v_river`.
pub fn min_drift_angle_deg(v_boat: f64, v_river: f64) -> f64 {
    if v_boat > v_river {
        (v_river / v_boat).asin().to_degrees()
    } else {
        (v_boat / v_river).asin().to_degrees()
    }
}

/// Least possible drift over a river of width `w`: 0 when `v_boat > v_river`, else `w sqrt(v_river^2 - v_boat^2) / v_boat`.
pub fn min_drift(v_boat: f64, v_river: f64, w: f64) -> f64 {
    if v_boat > v_river {
        0.0
    } else {
        w * (v_river * v_river - v_boat * v_boat).sqrt() / v_boat
    }
}

/// Fastest crossing: heading straight across, `t = w / v_boat`.
pub fn shortest_time(v_boat: f64, w: f64) -> f64 {
    w / v_boat
}

/// Rain seen by a walker: velocity of the rain relative to the walker is `(-v_walker, -v_rain)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rain {
    pub rel_vx: f64,
    pub rel_vy: f64,
    pub speed: f64,
    /// Angle of the apparent rain from the vertical (deg); it comes from the walker's front.
    pub angle_deg: f64,
    /// `tan(theta) = v_walker / v_rain`.
    pub tan_theta: f64,
}

pub fn rain(v_rain: f64, v_walker: f64) -> Rain {
    Rain { rel_vx: -v_walker, rel_vy: -v_rain, speed: v_rain.hypot(v_walker), angle_deg: v_walker.atan2(v_rain).to_degrees(), tan_theta: v_walker / v_rain }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn straight_across_drift_is_v_river_w_over_v_boat() {
        let c = cross(4.0, 3.0, 100.0, 0.0);
        assert!((c.time - 25.0).abs() < 1e-12 && (c.drift - 75.0).abs() < 1e-12);
        assert!((c.speed - 5.0).abs() < 1e-12 && (c.angle_across_deg - 3f64.atan2(4.0).to_degrees()).abs() < 1e-12);
    }

    #[test]
    fn zero_drift_heading_and_min_drift() {
        let a = zero_drift_angle_deg(5.0, 3.0).unwrap();
        assert!((a.to_radians().sin() - 0.6).abs() < 1e-12);
        assert!(cross(5.0, 3.0, 100.0, a).drift.abs() < 1e-9);
        assert!(zero_drift_angle_deg(3.0, 5.0).is_none());
        // slower boat: least drift w sqrt(vr^2 - vb^2) / vb, found by scanning headings
        let best = (0..8900).map(|k| cross(3.0, 5.0, 100.0, f64::from(k) * 0.01).drift).fold(f64::INFINITY, f64::min);
        assert!((best - min_drift(3.0, 5.0, 100.0)).abs() < 0.05, "{best}");
    }

    #[test]
    fn rain_angle() {
        let r = rain(4.0, 3.0);
        assert!((r.tan_theta - 0.75).abs() < 1e-12 && (r.speed - 5.0).abs() < 1e-12);
        assert!((r.angle_deg.to_radians().tan() - 0.75).abs() < 1e-12);
    }
}
