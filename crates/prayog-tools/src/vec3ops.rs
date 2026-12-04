//! Pure closed-form 3D vector maths for `vector3d`: cross and dot products, angle, areas, the scalar triple product,
//! planes (n . x = d), line-plane, plane-plane and line-line (closest approach). No scene, no IR.
use crate::geom3d::Vec3;

const EPS: f64 = 1e-9;

/// Everything about the pair (a, b).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossInfo {
    pub cross: Vec3,
    /// |a x b| = area of the parallelogram spanned by a and b.
    pub magnitude: f64,
    pub dot: f64,
    /// Angle between a and b in degrees (None when one of them is the zero vector).
    pub angle_deg: Option<f64>,
    pub triangle_area: f64,
    /// a and b are parallel (or one is zero): the parallelogram is degenerate.
    pub parallel: bool,
}

pub fn cross_info(a: Vec3, b: Vec3) -> CrossInfo {
    let cross = a.cross(b);
    let magnitude = cross.len();
    let dot = a.dot(b);
    let (la, lb) = (a.len(), b.len());
    // atan2 of |a x b| and a . b is accurate for tiny and for near-180 degree angles, unlike acos
    let angle_deg = (la > 0.0 && lb > 0.0).then(|| magnitude.atan2(dot).to_degrees());
    CrossInfo { cross, magnitude, dot, angle_deg, triangle_area: magnitude / 2.0, parallel: magnitude <= EPS * la * lb || la == 0.0 || lb == 0.0 }
}

/// Scalar triple product a . (b x c): signed volume of the parallelepiped.
pub fn triple(a: Vec3, b: Vec3, c: Vec3) -> f64 {
    a.dot(b.cross(c))
}

/// The plane n . x = d (n need not be a unit vector, but must not be zero).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plane {
    pub n: Vec3,
    pub d: f64,
}

impl Plane {
    pub fn from_point_normal(p: Vec3, n: Vec3) -> Option<Plane> {
        (n.len() > 0.0 && n.len().is_finite()).then(|| Plane { n, d: n.dot(p) })
    }
    /// Plane through `p` spanned by directions a and b (normal a x b); None when they are parallel.
    pub fn from_span(p: Vec3, a: Vec3, b: Vec3) -> Option<Plane> {
        let n = a.cross(b);
        (n.len() > EPS * a.len() * b.len() && n.len() > 0.0).then(|| Plane { n, d: n.dot(p) })
    }
    /// a x + b y + c z = d.
    pub fn from_coeffs(a: f64, b: f64, c: f64, d: f64) -> Option<Plane> {
        Plane::from_point_normal(Vec3::ZERO, Vec3::new(a, b, c)).map(|p| Plane { d, ..p })
    }
    /// The point of the plane nearest the origin.
    pub fn foot_of_origin(&self) -> Vec3 {
        self.n * (self.d / self.n.dot(self.n))
    }
    /// Signed distance from `p` to the plane (positive on the side n points to).
    pub fn signed_distance(&self, p: Vec3) -> f64 {
        (self.n.dot(p) - self.d) / self.n.len()
    }
    /// The point of the plane nearest `p`.
    pub fn project(&self, p: Vec3) -> Vec3 {
        p - self.n * ((self.n.dot(p) - self.d) / self.n.dot(self.n))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LinePlane {
    /// The line meets the plane once: parameter t and the point p0 + t v.
    Point { t: f64, p: Vec3 },
    /// Parallel and apart.
    Parallel,
    /// The line lies in the plane.
    InPlane,
}

/// Intersect the line p0 + t v with a plane.
pub fn line_plane(p0: Vec3, v: Vec3, pl: &Plane) -> LinePlane {
    let denom = pl.n.dot(v);
    let off = pl.d - pl.n.dot(p0);
    let scale = pl.n.len() * v.len();
    if denom.abs() <= EPS * scale {
        let near = off.abs() <= EPS * (pl.n.len() * p0.len()).max(pl.d.abs()).max(1.0);
        return if near { LinePlane::InPlane } else { LinePlane::Parallel };
    }
    let t = off / denom;
    LinePlane::Point { t, p: p0 + v * t }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlanePlane {
    /// The planes meet in the line `point + t dir` (dir = n1 x n2, `point` the nearest to the origin).
    Line { point: Vec3, dir: Vec3 },
    Parallel,
    Coincident,
}

pub fn plane_plane(a: &Plane, b: &Plane) -> PlanePlane {
    let u = a.n.cross(b.n);
    if u.len() <= EPS * a.n.len() * b.n.len() {
        // normals parallel: same plane iff the signed offsets agree
        let k = a.n.dot(b.n) / a.n.dot(a.n);
        return if (b.d - k * a.d).abs() <= EPS * b.d.abs().max(a.d.abs() * k.abs()).max(1.0) { PlanePlane::Coincident } else { PlanePlane::Parallel };
    }
    let point = (b.n.cross(u) * a.d + u.cross(a.n) * b.d) * (1.0 / u.dot(u));
    PlanePlane::Line { point, dir: u }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LineLine {
    /// The lines cross in one point.
    Intersect { p: Vec3, s: f64, t: f64 },
    /// Skew: nearest points p on line 1 and q on line 2 (parameters s, t) and the distance |p q|.
    Skew { p: Vec3, q: Vec3, s: f64, t: f64, distance: f64 },
    /// Parallel (or the same line, distance 0): nearest points for s = 0 on line 1.
    Parallel { p: Vec3, q: Vec3, t: f64, distance: f64 },
}

/// Closest approach of the lines p1 + s d1 and p2 + t d2.
pub fn line_line(p1: Vec3, d1: Vec3, p2: Vec3, d2: Vec3) -> LineLine {
    let w = p1 - p2;
    let (a, b, c) = (d1.dot(d1), d1.dot(d2), d2.dot(d2));
    let (d, e) = (d1.dot(w), d2.dot(w));
    let den = a * c - b * b;
    if den <= EPS * a * c {
        let t = e / c;
        let q = p2 + d2 * t;
        return LineLine::Parallel { p: p1, q, t, distance: (p1 - q).len() };
    }
    let s = (b * e - c * d) / den;
    let t = (a * e - b * d) / den;
    let (p, q) = (p1 + d1 * s, p2 + d2 * t);
    let distance = (p - q).len();
    if distance <= EPS * (1.0 + p1.len().max(p2.len())) {
        LineLine::Intersect { p: (p + q) * 0.5, s, t }
    } else {
        LineLine::Skew { p, q, s, t, distance }
    }
}

/// "3√6" style text of sqrt(m2) when m2 is a whole number, else None. Perfect squares give the integer.
pub fn sqrt_text(m2: f64) -> Option<String> {
    if !(m2.is_finite() && m2 >= 0.0 && (m2 - m2.round()).abs() < 1e-9 && m2 < 1e12) {
        return None;
    }
    let n = m2.round() as u64;
    if n == 0 {
        return Some("0".into());
    }
    let (mut out, mut rest, mut f) = (1u64, n, 2u64);
    while f * f <= rest {
        while rest % (f * f) == 0 {
            out *= f;
            rest /= f * f;
        }
        f += 1;
    }
    Some(match (out, rest) {
        (k, 1) => format!("{k}"),
        (1, r) => format!("√{r}"),
        (k, r) => format!("{k}√{r}"),
    })
}

/// A number for labels: up to 3 decimals, no trailing zeros, no "-0".
pub fn num(x: f64) -> String {
    let r = (x * 1000.0).round() / 1000.0;
    let r = if r == 0.0 { 0.0 } else { r };
    format!("{r}")
}

pub fn vec_text(v: Vec3) -> String {
    format!("({}, {}, {})", num(v.x), num(v.y), num(v.z))
}

/// "x + y + z = 6" style equation of a plane (coefficients scaled to integers when the normal is rational-looking).
pub fn plane_text(p: &Plane) -> String {
    let mut s = String::new();
    for (c, name) in [(p.n.x, "x"), (p.n.y, "y"), (p.n.z, "z")] {
        if c.abs() < 1e-12 {
            continue;
        }
        let mag = if (c.abs() - 1.0).abs() < 1e-12 { String::new() } else { num(c.abs()) };
        if s.is_empty() {
            s.push_str(&format!("{}{mag}{name}", if c < 0.0 { "-" } else { "" }));
        } else {
            s.push_str(&format!(" {} {mag}{name}", if c < 0.0 { "-" } else { "+" }));
        }
    }
    format!("{s} = {}", num(p.d))
}
