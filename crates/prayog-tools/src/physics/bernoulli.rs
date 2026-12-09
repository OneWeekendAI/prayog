//! Bernoulli and friends, closed forms for `phys_bernoulli`.
//! Venturi: continuity `A1 v1 = A2 v2`, Bernoulli `P1 + rho v1^2/2 = P2 + rho v2^2/2`, so `P1 - P2 = rho (v2^2 - v1^2)/2` and two
//! manometer columns differ by `h = (P1 - P2)/(rho g)`. Torricelli: `v = sqrt(2 g d)` at depth `d`; a hole at height `y = H - d`
//! above the floor throws a jet that lands at `x = v t_fall = 2 sqrt(d y)`. Stokes: drag `6 pi eta r v`, terminal speed
//! `2 r^2 (rho_s - rho_f) g / (9 eta)`, `v(t) = v_t (1 - exp(-t/tau))`, `tau = m / (6 pi eta r)` (added mass ignored).
use std::f64::consts::PI;

/// Circle area `pi r^2`.
pub fn area(r: f64) -> f64 {
    PI * r * r
}
/// Continuity: the speed `v2 = v1 A1 / A2`.
pub fn continuity_v2(v1: f64, a1: f64, a2: f64) -> f64 {
    v1 * a1 / a2
}
/// Pressure drop `P1 - P2 = rho (v2^2 - v1^2) / 2` (positive when the flow speeds up).
pub fn pressure_drop(rho: f64, v1: f64, v2: f64) -> f64 {
    0.5 * rho * (v2 * v2 - v1 * v1)
}
/// Manometer height difference `dP / (rho g)`.
pub fn column_height(dp: f64, rho: f64, g: f64) -> f64 {
    dp / (rho * g)
}
/// Torricelli efflux speed `sqrt(2 g d)` at depth `d` below the free surface.
pub fn efflux_speed(g: f64, d: f64) -> f64 {
    (2.0 * g * d).sqrt()
}
/// Time for the jet to fall `y` metres to the floor.
pub fn fall_time(g: f64, y: f64) -> f64 {
    (2.0 * y / g).sqrt()
}
/// Horizontal range of the jet from a hole at depth `d` and height `y` above the floor: `2 sqrt(d y)`.
pub fn jet_range(d: f64, y: f64) -> f64 {
    2.0 * (d * y).sqrt()
}
/// Jet height above the floor at horizontal distance `x`: `y - g x^2 / (2 v^2) = y - x^2 / (4 d)`.
pub fn jet_height(d: f64, y: f64, x: f64) -> f64 {
    y - x * x / (4.0 * d)
}
/// Sphere volume.
pub fn sphere_volume(r: f64) -> f64 {
    4.0 / 3.0 * PI * r * r * r
}
/// Terminal velocity (downward positive) `2 r^2 (rho_s - rho_f) g / (9 eta)`; negative when the sphere rises.
pub fn terminal_velocity(r: f64, rho_s: f64, rho_f: f64, eta: f64, g: f64) -> f64 {
    2.0 * r * r * (rho_s - rho_f) * g / (9.0 * eta)
}
/// Relaxation time `tau = m / (6 pi eta r) = 2 rho_s r^2 / (9 eta)`.
pub fn tau(r: f64, rho_s: f64, eta: f64) -> f64 {
    rho_s * sphere_volume(r) / (6.0 * PI * eta * r)
}
/// `v(t) = v_t (1 - exp(-t/tau))`.
pub fn velocity(vt: f64, tau: f64, t: f64) -> f64 {
    vt * (1.0 - (-t / tau).exp())
}
/// Distance fallen `v_t (t - tau (1 - exp(-t/tau)))`.
pub fn distance(vt: f64, tau: f64, t: f64) -> f64 {
    vt * (t - tau * (1.0 - (-t / tau).exp()))
}
/// Drag `6 pi eta r v`.
pub fn drag(eta: f64, r: f64, v: f64) -> f64 {
    6.0 * PI * eta * r * v
}
/// Reynolds number `rho_f |v| 2 r / eta` (Stokes drag needs this well below 1).
pub fn reynolds(rho_f: f64, v: f64, r: f64, eta: f64) -> f64 {
    rho_f * v.abs() * 2.0 * r / eta
}

#[cfg(test)]
mod tests {
    use super::*;
    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9 * (1.0 + b.abs()), "{a} vs {b}");
    }
    #[test]
    fn venturi_numbers() {
        near(continuity_v2(2.0, 4.0, 1.0), 8.0);
        near(pressure_drop(1000.0, 2.0, 8.0), 30000.0);
        near(column_height(9810.0, 1000.0, 9.81), 1.0);
    }
    #[test]
    fn torricelli_numbers() {
        near(efflux_speed(9.81, 0.5), 9.81f64.sqrt());
        near(jet_range(0.5, 0.5), 1.0);
        near(jet_range(0.2, 0.8), 0.8);
        // symmetric about mid height, best at mid height (range = H)
        near(jet_range(0.3, 0.7), jet_range(0.7, 0.3));
        near(jet_height(0.5, 0.5, jet_range(0.5, 0.5)), 0.0);
        // range = v * fall time
        near(efflux_speed(9.81, 0.3) * fall_time(9.81, 0.7), jet_range(0.3, 0.7));
    }
    #[test]
    fn stokes_numbers() {
        // r = 1 mm, rho_s = 2500, rho_f = 1000, eta = 1 Pa s: 2e-6*1500*9.81/9
        near(terminal_velocity(1e-3, 2500.0, 1000.0, 1.0, 9.81), 2e-6 * 1500.0 * 9.81 / 9.0);
        assert!(terminal_velocity(1e-3, 500.0, 1000.0, 1.0, 9.81) < 0.0);
        near(tau(1e-3, 2500.0, 1.0), 2.0 * 2500.0 * 1e-6 / 9.0);
        let (vt, ta) = (0.1, 0.02);
        near(velocity(vt, ta, 0.0), 0.0);
        near(velocity(vt, ta, ta), vt * (1.0 - (-1.0f64).exp()));
        // at terminal speed drag = weight - buoyancy
        let (r, rs, rf, eta, g) = (1e-3, 2500.0, 1000.0, 1.0, 9.81);
        let v = terminal_velocity(r, rs, rf, eta, g);
        near(drag(eta, r, v), (rs - rf) * sphere_volume(r) * g);
        // distance is the integral of velocity
        let n = 20000;
        let mut s = 0.0;
        for i in 0..n {
            s += velocity(vt, ta, (i as f64 + 0.5) * 0.1 / n as f64) * 0.1 / n as f64;
        }
        assert!((s - distance(vt, ta, 0.1)).abs() < 1e-9);
    }
}
