//! Pure maths for `phys_cm`: centre of mass of point masses and its motion. SI units.
//! `M = sum m`, `x_cm = sum m x / M`, `v_cm = sum m v / M`, `P = M v_cm`. Internal forces cancel in pairs, so only the external force
//! moves the CM: `a_cm = F_ext / M`. With no external force `v_cm` is constant; under gravity `a_cm = g` downward and the CM follows
//! `x = x0 + v t`, `y = y0 + vy t - g t^2 / 2` whatever the bodies do among themselves.
//! A body that splits (internal explosion) into two fragments with momentum conserved leaves the CM untouched.

pub const G: f64 = 9.81;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Body {
    pub m: f64,
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
}

pub fn total_mass(b: &[Body]) -> f64 {
    b.iter().map(|b| b.m).sum()
}

/// `(x_cm, y_cm)` = `sum m r / M`.
pub fn cm_pos(b: &[Body]) -> (f64, f64) {
    let mt = total_mass(b);
    (b.iter().map(|b| b.m * b.x).sum::<f64>() / mt, b.iter().map(|b| b.m * b.y).sum::<f64>() / mt)
}

/// `(vx_cm, vy_cm)` = `sum m v / M`.
pub fn cm_vel(b: &[Body]) -> (f64, f64) {
    let mt = total_mass(b);
    (b.iter().map(|b| b.m * b.vx).sum::<f64>() / mt, b.iter().map(|b| b.m * b.vy).sum::<f64>() / mt)
}

/// Total momentum `(sum m vx, sum m vy)`.
pub fn momentum(b: &[Body]) -> (f64, f64) {
    (b.iter().map(|b| b.m * b.vx).sum(), b.iter().map(|b| b.m * b.vy).sum())
}

/// Position of a ballistic body after `t` under downward acceleration `g` (0 for none).
pub fn ballistic(b: &Body, g: f64, t: f64) -> (f64, f64) {
    (b.x + b.vx * t, b.y + b.vy * t - 0.5 * g * t * t)
}

/// Velocity of a ballistic body after `t`.
pub fn ballistic_v(b: &Body, g: f64, t: f64) -> (f64, f64) {
    (b.vx, b.vy - g * t)
}

/// Closed form of the CM position at time `t`: `r_cm(0) + v_cm t - (0, g t^2 / 2)`.
pub fn cm_at(b: &[Body], g: f64, t: f64) -> (f64, f64) {
    let (x, y) = cm_pos(b);
    let (vx, vy) = cm_vel(b);
    (x + vx * t, y + vy * t - 0.5 * g * t * t)
}

/// Split `shell` into two fragments of mass `frac * m` and `(1 - frac) * m` that fly apart with relative speed `u` along the unit
/// direction `(dx, dy)`, momentum conserved: `v_a = v + (1 - frac) u d`, `v_b = v - frac u d`.
pub fn explode(shell: &Body, frac: f64, u: f64, dx: f64, dy: f64) -> (Body, Body) {
    let a = Body { m: frac * shell.m, x: shell.x, y: shell.y, vx: shell.vx + (1.0 - frac) * u * dx, vy: shell.vy + (1.0 - frac) * u * dy };
    let b = Body { m: (1.0 - frac) * shell.m, x: shell.x, y: shell.y, vx: shell.vx - frac * u * dx, vy: shell.vy - frac * u * dy };
    (a, b)
}
