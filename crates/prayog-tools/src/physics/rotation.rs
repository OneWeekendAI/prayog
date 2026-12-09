//! Pure rotation maths for `phys_rotation`: torque, angular acceleration, rolling without slipping and the
//! frictionless banked curve. SI units; angles in degrees unless a name says radians.

/// Torque of a force `force` (N) applied at distance `arm` (m) from the pivot with angle `theta_deg` between the
/// lever arm and the force: `tau = r F sin(theta)` in N m.
pub fn torque(arm: f64, force: f64, theta_deg: f64) -> f64 {
    arm * force * theta_deg.to_radians().sin()
}

/// Moment of inertia of a uniform rod of mass `m` and length `l` about one end: `m l^2 / 3`.
pub fn rod_inertia_end(m: f64, l: f64) -> f64 {
    m * l * l / 3.0
}

/// Angular acceleration `alpha = tau / I` in rad/s^2.
pub fn angular_accel(tau: f64, inertia: f64) -> f64 {
    tau / inertia
}

/// Rolling bodies, by the constant `k = I / (m R^2)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    /// Solid disc or cylinder, `k = 1/2`.
    Cylinder,
    /// Thin hoop or ring, `k = 1`.
    Hoop,
    /// Solid sphere, `k = 2/5`.
    Sphere,
}

impl Shape {
    pub fn from_name(s: &str) -> Option<Shape> {
        match s {
            "disc" | "disk" | "cylinder" => Some(Shape::Cylinder),
            "hoop" | "ring" => Some(Shape::Hoop),
            "sphere" => Some(Shape::Sphere),
            _ => None,
        }
    }
    /// `I / (m R^2)`.
    pub fn k(self) -> f64 {
        match self {
            Shape::Cylinder => 0.5,
            Shape::Hoop => 1.0,
            Shape::Sphere => 0.4,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Shape::Cylinder => "solid cylinder",
            Shape::Hoop => "hoop",
            Shape::Sphere => "solid sphere",
        }
    }
    /// The moment of inertia as the textbooks write it.
    pub fn k_text(self) -> &'static str {
        match self {
            Shape::Cylinder => "(1/2) m R^2",
            Shape::Hoop => "m R^2",
            Shape::Sphere => "(2/5) m R^2",
        }
    }
}

/// Acceleration of the centre of a body rolling without slipping down an incline of `theta_deg`:
/// `a = g sin(theta) / (1 + k)` with `k = I / (m R^2)`, in m/s^2.
pub fn roll_accel(shape: Shape, theta_deg: f64, g: f64) -> f64 {
    g * theta_deg.to_radians().sin() / (1.0 + shape.k())
}

/// Static friction on a body rolling without slipping down an incline of `theta_deg`:
/// `f = m g sin(theta) k / (1 + k)` (newtons, up the slope).
pub fn roll_friction(shape: Shape, mass: f64, theta_deg: f64, g: f64) -> f64 {
    let k = shape.k();
    mass * g * theta_deg.to_radians().sin() * k / (1.0 + k)
}

/// Least coefficient of friction that keeps the body rolling without slipping: `mu_min = k / (1 + k) tan(theta)`.
pub fn mu_min(shape: Shape, theta_deg: f64) -> f64 {
    let k = shape.k();
    k / (1.0 + k) * theta_deg.to_radians().tan()
}

/// Acceleration of a slipping body (kinetic friction `mu N`): `a = g (sin(theta) - mu cos(theta))`.
pub fn slip_accel(mu: f64, theta_deg: f64, g: f64) -> f64 {
    let t = theta_deg.to_radians();
    g * (t.sin() - mu * t.cos())
}

/// Angular acceleration of a slipping body: `alpha = mu m g cos(theta) R / I`, with `I = k m R^2`.
pub fn slip_alpha(shape: Shape, mu: f64, mass: f64, theta_deg: f64, g: f64, r: f64) -> f64 {
    mu * mass * g * theta_deg.to_radians().cos() * r / (shape.k() * mass * r * r)
}

/// Time from rest to cover `s` metres at constant acceleration `a`: `t = sqrt(2 s / a)`.
pub fn race_time(s: f64, a: f64) -> f64 {
    (2.0 * s / a).sqrt()
}

/// How far `v = omega R` is from holding: `v - omega R` (m/s). Zero when the body rolls without slipping.
pub fn rolling_residual(v: f64, omega: f64, r: f64) -> f64 {
    v - omega * r
}

/// Ideal (friction-free) banking angle in degrees for speed `v` (m/s) on a curve of radius `r` (m): `tan(theta) = v^2 / (r g)`.
pub fn banked_angle(v: f64, r: f64, g: f64) -> f64 {
    (v * v / (r * g)).atan().to_degrees()
}

/// Ideal speed in m/s on a curve of radius `r` banked at `theta_deg`: `v = sqrt(r g tan(theta))`.
pub fn banked_speed(theta_deg: f64, r: f64, g: f64) -> f64 {
    (r * g * theta_deg.to_radians().tan()).sqrt()
}
