//! Gravitation closed forms for `phys_orbit`: vis-viva, escape and circular speed, conic orbits from a tangential launch,
//! Kepler's laws, the two-body split about the centre of mass. Pure functions, no scene access.
use super::rk4_step;

pub const TAU: f64 = std::f64::consts::TAU;

/// Vis-viva: speed at distance r on an orbit of semi-major axis a (a < 0 for a hyperbola, a = inf for a parabola).
pub fn vis_viva(gm: f64, r: f64, a: f64) -> f64 {
    (gm * (2.0 / r - 1.0 / a)).sqrt()
}
pub fn v_circ(gm: f64, r: f64) -> f64 {
    (gm / r).sqrt()
}
pub fn v_esc(gm: f64, r: f64) -> f64 {
    (2.0 * gm / r).sqrt()
}
/// Specific orbital energy v^2/2 - GM/r.
pub fn specific_energy(gm: f64, r: f64, v: f64) -> f64 {
    0.5 * v * v - gm / r
}
/// Speed at infinity of an unbound orbit, 0 for v <= v_esc.
pub fn v_inf(gm: f64, r: f64, v: f64) -> f64 {
    (v * v - v_esc(gm, r).powi(2)).max(0.0).sqrt()
}
/// Kepler's third law: T = 2 pi sqrt(a^3 / GM).
pub fn period(a: f64, gm: f64) -> f64 {
    TAU * (a * a * a / gm).sqrt()
}
/// (perihelion, aphelion) distances.
pub fn peri_aph(a: f64, e: f64) -> (f64, f64) {
    (a * (1.0 - e), a * (1.0 + e))
}
/// (v_p, v_a) from vis-viva.
pub fn peri_aph_speeds(a: f64, e: f64, gm: f64) -> (f64, f64) {
    let (rp, ra) = peri_aph(a, e);
    (vis_viva(gm, rp, a), vis_viva(gm, ra, a))
}

/// Orbit class of a tangential launch at speed v from radius r0 (relative tolerance on v = v_esc).
pub fn orbit_kind(gm: f64, r0: f64, v: f64) -> &'static str {
    let (ve, vc) = (v_esc(gm, r0), v_circ(gm, r0));
    if (v - ve).abs() <= 1e-9 * ve {
        "parabola"
    } else if v > ve {
        "hyperbola"
    } else if (v - vc).abs() <= 1e-9 * vc {
        "circle"
    } else {
        "ellipse"
    }
}

/// Conic of a tangential launch from (r0, 0) with velocity (0, v): `r(theta) = p / (1 + k cos theta)`, theta = 0 at launch.
/// k = r0 v^2 / GM - 1 is signed (k < 0: the launch is the far point). Returns (p, k).
pub fn launch_conic(gm: f64, r0: f64, v: f64) -> (f64, f64) {
    let h = r0 * v;
    (h * h / gm, r0 * v * v / gm - 1.0)
}
pub fn conic_r(p: f64, k: f64, th: f64) -> f64 {
    p / (1.0 + k * th.cos())
}
/// Largest |theta| for which the conic stays within radius `rmax` (pi for a closed orbit that fits).
pub fn theta_limit(p: f64, k: f64, rmax: f64) -> f64 {
    if k.abs() < 1.0 && p / (1.0 - k.abs()) <= rmax {
        return std::f64::consts::PI;
    }
    if k.abs() < 1e-12 {
        return std::f64::consts::PI;
    }
    ((p / rmax - 1.0) / k).clamp(-1.0, 1.0).acos()
}

/// RK4 trace of the launch about the central mass: (time, theta unwrapped) until radius > rmax or one period has elapsed.
pub fn launch_trace(gm: f64, r0: f64, v: f64, rmax: f64) -> Vec<(f64, f64)> {
    let (p, k) = launch_conic(gm, r0, v);
    let rp = p / (1.0 + k.abs());
    let h = 0.004 * (rp * rp * rp / gm).sqrt();
    let t_max = if k.abs() < 1.0 { period(p / (1.0 - k * k), gm) * 1.001 } else { f64::INFINITY };
    let f = |_: f64, y: &[f64]| {
        let r3 = (y[0] * y[0] + y[1] * y[1]).powf(1.5);
        vec![y[2], y[3], -gm * y[0] / r3, -gm * y[1] / r3]
    };
    let (mut y, mut t, mut th_prev, mut turns) = (vec![r0, 0.0, 0.0, v], 0.0, 0.0f64, 0.0f64);
    let mut out = vec![(0.0, 0.0)];
    for _ in 0..2_000_000 {
        y = rk4_step(&f, t, &y, h);
        t += h;
        let raw = y[1].atan2(y[0]);
        let mut th = raw + turns;
        if th < th_prev - std::f64::consts::PI {
            turns += TAU;
            th += TAU;
        }
        th_prev = th;
        out.push((t, th));
        if y[0].hypot(y[1]) > rmax || t > t_max {
            break;
        }
    }
    out
}

/// Kepler's equation M = E - e sin E solved for E (Newton).
pub fn kepler_e(m: f64, e: f64) -> f64 {
    let mut x = if e > 0.8 { std::f64::consts::PI * m.signum() } else { m };
    for _ in 0..60 {
        let d = (x - e * x.sin() - m) / (1.0 - e * x.cos());
        x -= d;
        if d.abs() < 1e-14 {
            break;
        }
    }
    x
}

/// Positions of the two bodies about their centre of mass for the relative vector `r`.
pub fn split_positions(m1: f64, m2: f64, r: [f64; 2]) -> ([f64; 2], [f64; 2]) {
    let m = m1 + m2;
    ([m2 / m * r[0], m2 / m * r[1]], [-m1 / m * r[0], -m1 / m * r[1]])
}
/// (a1, a2): semi-major axes of the two orbits about the CM, M1 a1 = M2 a2, a1 + a2 = a.
pub fn semi_axes(m1: f64, m2: f64, a: f64) -> (f64, f64) {
    (m2 / (m1 + m2) * a, m1 / (m1 + m2) * a)
}
/// Two-body period T = 2 pi sqrt(a^3 / (G (M1 + M2))).
pub fn two_body_period(a: f64, g: f64, m1: f64, m2: f64) -> f64 {
    period(a, g * (m1 + m2))
}
/// Relative position and velocity at eccentric anomaly E (focus at origin, perihelion on +x), n = mean motion.
pub fn rel_state(a: f64, e: f64, n: f64, ea: f64) -> ([f64; 2], [f64; 2]) {
    let b = a * (1.0 - e * e).sqrt();
    let den = 1.0 - e * ea.cos();
    ([a * (ea.cos() - e), b * ea.sin()], [-a * n * ea.sin() / den, b * n * ea.cos() / den])
}
