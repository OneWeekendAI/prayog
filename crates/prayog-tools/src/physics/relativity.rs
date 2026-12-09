//! Special-relativity helpers for `phys_spacetime`. Pure functions. Velocities are fractions of c (`beta`), so with
//! c = 1 an event is `(x, ct)` in one common length unit (light-seconds, metres, ...).
use std::f64::consts::PI;

/// Lorentz factor `gamma = 1 / sqrt(1 - beta^2)` for a speed `beta` (fraction of c, |beta| < 1).
pub fn lorentz_gamma(beta: f64) -> f64 {
    1.0 / (1.0 - beta * beta).sqrt()
}

/// Boost of an event `(x, ct)` from frame S into the frame S' that moves at `beta` along +x:
/// `x' = gamma (x - beta ct)`, `ct' = gamma (ct - beta x)`.
pub fn boost(x: f64, ct: f64, beta: f64) -> (f64, f64) {
    let g = lorentz_gamma(beta);
    (g * (x - beta * ct), g * (ct - beta * x))
}

/// The inverse boost: S' coordinates back to S.
pub fn boost_inverse(xp: f64, ctp: f64, beta: f64) -> (f64, f64) {
    boost(xp, ctp, -beta)
}

/// Relativistic velocity addition `(u + v) / (1 + u v)` (both fractions of c).
pub fn add_velocities(u: f64, v: f64) -> f64 {
    (u + v) / (1.0 + u * v)
}

/// The spacetime interval `x^2 - (ct)^2` (the same in every inertial frame).
pub fn interval(x: f64, ct: f64) -> f64 {
    x * x - ct * ct
}

/// Coordinate time in S between two events that are `tau` of proper time apart on a clock moving at `beta`: `gamma tau`.
pub fn dilated_time(tau: f64, beta: f64) -> f64 {
    lorentz_gamma(beta) * tau
}

/// Length in S of a rod of proper length `l0` moving at `beta` along its length: `l0 / gamma`.
pub fn contracted_length(l0: f64, beta: f64) -> f64 {
    l0 / lorentz_gamma(beta)
}

/// Horizontal distance a light clock moving at `beta` covers in one of its own ticks `dt` (coordinate time), in units where
/// the clock is `l` long and light-time `c dt0 = 2 l`: `beta * gamma * 2 l`.
pub fn light_clock_run(l: f64, beta: f64) -> f64 {
    2.0 * beta * lorentz_gamma(beta) * l
}

/// Kinetic energy `(gamma - 1) m c^2` as a multiple of `m c^2`.
pub fn kinetic_rel(beta: f64) -> f64 {
    lorentz_gamma(beta) - 1.0
}

/// The Newtonian kinetic energy `1/2 m v^2` as a multiple of `m c^2`.
pub fn kinetic_classical(beta: f64) -> f64 {
    0.5 * beta * beta
}

/// Tilt of the S' axes from the S axes in degrees: `atan(beta)`.
pub fn tilt_deg(beta: f64) -> f64 {
    beta.atan() * 180.0 / PI
}

/// Part of the line `p + t d` inside the square `|x| <= e, |y| <= e` (Liang-Barsky), as two end points; `None` if it misses.
pub fn clip_line(p: (f64, f64), d: (f64, f64), e: f64) -> Option<((f64, f64), (f64, f64))> {
    let (mut t0, mut t1) = (f64::NEG_INFINITY, f64::INFINITY);
    for (pc, dc) in [(p.0, d.0), (p.1, d.1)] {
        if dc.abs() < 1e-15 {
            if pc.abs() > e + 1e-12 {
                return None;
            }
        } else {
            let (a, b) = ((-e - pc) / dc, (e - pc) / dc);
            t0 = t0.max(a.min(b));
            t1 = t1.min(a.max(b));
        }
    }
    if t1 - t0 <= 1e-12 {
        return None;
    }
    Some(((p.0 + t0 * d.0, p.1 + t0 * d.1), (p.0 + t1 * d.0, p.1 + t1 * d.1)))
}
