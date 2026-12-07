//! Pure pulley maths for `phys_pulley`: a massless, frictionless pulley and an inextensible rope. SI units.
//! Atwood: `a = (m1 - m2) g / (m1 + m2)` (positive = m1 goes down), `T = 2 m1 m2 g / (m1 + m2)`.
//! Table: m1 on a table (kinetic friction `mu`) pulled by hanging m2: `a = (m2 - mu m1) g / (m1 + m2)`, clamped at 0.

pub const G: f64 = 9.81;

/// Atwood acceleration of m1 downward (m/s^2); negative when m1 rises.
pub fn atwood_a(m1: f64, m2: f64, g: f64) -> f64 {
    (m1 - m2) * g / (m1 + m2)
}

/// Atwood rope tension (N).
pub fn atwood_t(m1: f64, m2: f64, g: f64) -> f64 {
    2.0 * m1 * m2 * g / (m1 + m2)
}

/// Table acceleration (m/s^2), clamped at 0 (friction cannot pull m1 backwards).
pub fn table_a(m1: f64, m2: f64, mu: f64, g: f64) -> f64 {
    ((m2 - mu * m1) * g / (m1 + m2)).max(0.0)
}

/// Table rope tension (N): `m1 (a + mu g)` while moving, which equals `m2 (g - a)`; at rest (a = 0) it is `m2 g`.
pub fn table_t(m1: f64, m2: f64, mu: f64, g: f64) -> f64 {
    let a = table_a(m1, m2, mu, g);
    if a > 0.0 {
        m1 * (a + mu * g)
    } else {
        m2 * g
    }
}

/// Distance fallen after `t` seconds from rest at constant acceleration `a`.
pub fn dist(a: f64, t: f64) -> f64 {
    0.5 * a * t * t
}
