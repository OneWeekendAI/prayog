//! Pure maths for `phys_collision2d`: an oblique collision of two frictionless discs with coefficient of restitution `e`. SI units.
//! At contact the unit normal `n` points along the line of centres (from disc 1 to disc 2); the tangent `t` is perpendicular to it.
//! Frictionless: the tangential components of both velocities are unchanged. The normal components follow the 1D rule
//! `v1n' = (m1 v1n + m2 v2n + m2 e (v2n - v1n)) / (m1 + m2)` and `v2n' = (m1 v1n + m2 v2n - m1 e (v2n - v1n)) / (m1 + m2)`.
//! Total momentum is conserved; the kinetic energy lost is `(1 - e^2) mu v_rel,n^2 / 2` with `mu = m1 m2 / (m1 + m2)` and
//! `v_rel,n = v1n - v2n`. With impact parameter `b` (distance between the centre of disc 2 and the line of the relative motion) and
//! contact distance `d = r1 + r2`, the normal makes the angle `asin(b/d)` with the relative velocity.

pub type V2 = [f64; 2];

pub fn dot(a: V2, b: V2) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
pub fn cross(a: V2, b: V2) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}
pub fn norm(a: V2) -> f64 {
    a[0].hypot(a[1])
}
pub fn sub(a: V2, b: V2) -> V2 {
    [a[0] - b[0], a[1] - b[1]]
}

/// `mu = m1 m2 / (m1 + m2)`.
pub fn reduced_mass(m1: f64, m2: f64) -> f64 {
    m1 * m2 / (m1 + m2)
}

/// Unit normal (from disc 1 to disc 2) at contact for impact parameter `b` (signed: positive when, seen from disc 2, disc 1
/// travels on the counter-clockwise side of disc 2's centre) and contact distance `d`. `None` when the discs miss (`|b| >= d`)
/// or do not move relative to each other.
pub fn normal_from_b(v1: V2, v2: V2, d: f64, b: f64) -> Option<V2> {
    let vr = sub(v1, v2);
    let s = norm(vr);
    if s < 1e-12 || b.abs() >= d {
        return None;
    }
    let u = [vr[0] / s, vr[1] / s];
    let up = [-u[1], u[0]];
    let a = (d * d - b * b).sqrt();
    // centre of 1 relative to centre of 2 at contact is -a u + b up; n = -rel / d
    Some([(a * u[0] - b * up[0]) / d, (a * u[1] - b * up[1]) / d])
}

/// From start positions `p1`, `p2`: the time `tc` of first contact and the normal there. `None` when the discs never touch
/// (miss), are already overlapping, or are moving apart.
pub fn contact_from_positions(p1: V2, p2: V2, v1: V2, v2: V2, d: f64) -> Option<(f64, V2)> {
    let rel = sub(p1, p2);
    let vr = sub(v1, v2);
    let (a, b, c) = (dot(vr, vr), 2.0 * dot(rel, vr), dot(rel, rel) - d * d);
    if a < 1e-18 || c <= 0.0 {
        return None;
    }
    let disc = b * b - 4.0 * a * c;
    if disc < 0.0 || b >= 0.0 {
        return None;
    }
    let tc = (-b - disc.sqrt()) / (2.0 * a);
    let r = [rel[0] + vr[0] * tc, rel[1] + vr[1] * tc];
    Some((tc, [-r[0] / d, -r[1] / d]))
}

/// Velocities after the collision: `(v1', v2')`. `n` is the unit normal from disc 1 to disc 2.
pub fn collide(m1: f64, m2: f64, v1: V2, v2: V2, n: V2, e: f64) -> (V2, V2) {
    let t = [-n[1], n[0]];
    let (v1n, v2n, v1t, v2t) = (dot(v1, n), dot(v2, n), dot(v1, t), dot(v2, t));
    let m = m1 + m2;
    let v1n2 = (m1 * v1n + m2 * v2n + m2 * e * (v2n - v1n)) / m;
    let v2n2 = (m1 * v1n + m2 * v2n - m1 * e * (v2n - v1n)) / m;
    ([v1n2 * n[0] + v1t * t[0], v1n2 * n[1] + v1t * t[1]], [v2n2 * n[0] + v2t * t[0], v2n2 * n[1] + v2t * t[1]])
}

pub fn ke(m: f64, v: V2) -> f64 {
    0.5 * m * dot(v, v)
}

pub fn momentum(m1: f64, m2: f64, v1: V2, v2: V2) -> V2 {
    [m1 * v1[0] + m2 * v2[0], m1 * v1[1] + m2 * v2[1]]
}

/// Closed form of the kinetic energy lost: `(1 - e^2) mu v_rel,n^2 / 2`.
pub fn ke_lost_closed(m1: f64, m2: f64, v1: V2, v2: V2, n: V2, e: f64) -> f64 {
    let vn = dot(sub(v1, v2), n);
    (1.0 - e * e) * reduced_mass(m1, m2) * vn * vn / 2.0
}

/// Signed angle in degrees (counter-clockwise positive) from `a` to `b`; `None` when either is (nearly) zero.
pub fn angle_deg(a: V2, b: V2) -> Option<f64> {
    if norm(a) < 1e-9 || norm(b) < 1e-9 {
        return None;
    }
    Some(cross(a, b).atan2(dot(a, b)).to_degrees())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_geometry() {
        // head on: normal along the relative velocity
        let n = normal_from_b([2.0, 0.0], [0.0, 0.0], 1.0, 0.0).unwrap();
        assert!((n[0] - 1.0).abs() < 1e-12 && n[1].abs() < 1e-12);
        // b = d/2: 30 degrees off the relative velocity
        let n = normal_from_b([2.0, 0.0], [0.0, 0.0], 1.0, 0.5).unwrap();
        assert!((n[0] - 0.75f64.sqrt()).abs() < 1e-12 && (n[1] + 0.5).abs() < 1e-12);
        assert!(normal_from_b([2.0, 0.0], [0.0, 0.0], 1.0, 1.0).is_none());
    }

    #[test]
    fn contact_time_matches_b() {
        let (tc, n) = contact_from_positions([-3.0, 0.5], [0.0, 0.0], [2.0, 0.0], [0.0, 0.0], 1.0).unwrap();
        let n_b = normal_from_b([2.0, 0.0], [0.0, 0.0], 1.0, 0.5).unwrap();
        assert!((tc - (3.0 - 0.75f64.sqrt()) / 2.0).abs() < 1e-12);
        assert!((n[0] - n_b[0]).abs() < 1e-12 && (n[1] - n_b[1]).abs() < 1e-12);
    }
}
