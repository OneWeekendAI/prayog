//! Angular momentum and moments of inertia, closed forms for `phys_angmom`.
//!
//! Skater: two masses `m` at radius `r` on a platform with fixed moment `i0`: `I = i0 + 2 m r^2`, `L = I w` conserved. The radius is
//! piecewise linear: held at `r1` for `t1`, pulled to `r2` linearly over `tp`, then held. The turning angle is the exact integral of
//! `w = L / I(r(t))` (an arctangent, or `-1 / (2 m r)` when `i0 = 0`).
//! Inertia: rod, disc, ring, solid sphere and rectangle, the parallel-axis theorem `I = Icm + M d^2` and, for flat plates, the
//! perpendicular-axis theorem `Iz = Ix + Iy`.

/// Moment of inertia of the platform plus two masses `m` at radius `r`.
pub fn inertia(i0: f64, m: f64, r: f64) -> f64 {
    i0 + 2.0 * m * r * r
}
/// Angular momentum `I w`.
pub fn l_of(i: f64, w: f64) -> f64 {
    i * w
}
/// Kinetic energy `L^2 / (2 I)`.
pub fn ke_of(l: f64, i: f64) -> f64 {
    l * l / (2.0 * i)
}
/// Final angular speed when `L` is conserved: `w2 = I1 w1 / I2`.
pub fn omega2(i1: f64, w1: f64, i2: f64) -> f64 {
    i1 * w1 / i2
}

/// The skater's radius schedule.
#[derive(Debug, Clone, Copy)]
pub struct Skater {
    pub i0: f64,
    pub m: f64,
    pub r1: f64,
    pub r2: f64,
    pub w1: f64,
    /// Hold time at `r1` before the pull.
    pub t1: f64,
    /// Pull duration.
    pub tp: f64,
    /// Hold time at `r2` after the pull.
    pub t3: f64,
}

impl Skater {
    pub fn total(&self) -> f64 {
        self.t1 + self.tp + self.t3
    }
    pub fn l(&self) -> f64 {
        l_of(inertia(self.i0, self.m, self.r1), self.w1)
    }
    pub fn radius(&self, t: f64) -> f64 {
        self.r1 + (self.r2 - self.r1) * ((t - self.t1) / self.tp).clamp(0.0, 1.0)
    }
    pub fn i_at(&self, t: f64) -> f64 {
        inertia(self.i0, self.m, self.radius(t))
    }
    /// Angular speed from `L / I`, so `I w = L` holds by construction; the test compares with the angle's derivative.
    pub fn omega_at(&self, t: f64) -> f64 {
        self.l() / self.i_at(t)
    }
    pub fn ke_at(&self, t: f64) -> f64 {
        ke_of(self.l(), self.i_at(t))
    }
    /// Antiderivative of `1 / I(r)` in `r`.
    fn prim(&self, r: f64) -> f64 {
        if self.i0 > 0.0 {
            (r * (2.0 * self.m / self.i0).sqrt()).atan() / (2.0 * self.m * self.i0).sqrt()
        } else {
            -1.0 / (2.0 * self.m * r)
        }
    }
    /// Turning angle in closed form.
    pub fn angle_at(&self, t: f64) -> f64 {
        let s = (self.r2 - self.r1) / self.tp;
        let u = (t - self.t1).clamp(0.0, self.tp);
        let pull = self.l() * (self.prim(self.r1 + s * u) - self.prim(self.r1)) / s;
        self.w1 * t.min(self.t1) + pull + self.omega2() * (t - self.t1 - self.tp).max(0.0)
    }
    pub fn omega2(&self) -> f64 {
        omega2(inertia(self.i0, self.m, self.r1), self.w1, inertia(self.i0, self.m, self.r2))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Rod,
    Disc,
    Ring,
    Sphere,
    Rectangle,
}

impl Shape {
    pub fn parse(s: &str) -> Option<Shape> {
        Some(match s {
            "rod" => Shape::Rod,
            "disc" => Shape::Disc,
            "ring" => Shape::Ring,
            "sphere" => Shape::Sphere,
            "rectangle" => Shape::Rectangle,
            _ => return None,
        })
    }
    pub fn is_plate(self) -> bool {
        matches!(self, Shape::Disc | Shape::Ring | Shape::Rectangle)
    }
}

/// `I` about the axis through the centre of mass (perpendicular to the rod, or to the plate): rod `M L^2 / 12`, disc `M R^2 / 2`,
/// ring `M R^2`, solid sphere `2 M R^2 / 5` (any axis), rectangle `M (a^2 + b^2) / 12`. `a` is the length or radius, `b` the second side.
pub fn i_cm(shape: Shape, m: f64, a: f64, b: f64) -> f64 {
    match shape {
        Shape::Rod => m * a * a / 12.0,
        Shape::Disc => m * a * a / 2.0,
        Shape::Ring => m * a * a,
        Shape::Sphere => 0.4 * m * a * a,
        Shape::Rectangle => m * (a * a + b * b) / 12.0,
    }
}
/// Parallel-axis theorem.
pub fn parallel(icm: f64, m: f64, d: f64) -> f64 {
    icm + m * d * d
}
/// Distance from the centre to the edge along the offset direction (rod end, rim, side).
pub fn half_extent(shape: Shape, a: f64) -> f64 {
    match shape {
        Shape::Rod | Shape::Rectangle => a / 2.0,
        _ => a,
    }
}
/// `(Ix, Iy, Iz)` of a flat plate through its centre (x along `a`): `Iz = Ix + Iy`.
pub fn plate_axes(shape: Shape, m: f64, a: f64, b: f64) -> Option<(f64, f64, f64)> {
    match shape {
        Shape::Disc => Some((m * a * a / 4.0, m * a * a / 4.0, m * a * a / 2.0)),
        Shape::Ring => Some((m * a * a / 2.0, m * a * a / 2.0, m * a * a)),
        Shape::Rectangle => Some((m * b * b / 12.0, m * a * a / 12.0, m * (a * a + b * b) / 12.0)),
        _ => None,
    }
}
