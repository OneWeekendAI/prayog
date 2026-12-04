//! Solids for `solid3d`: tessellation (outward wound faces, smooth shading normals on curved parts) and exact closed
//! forms for volume and surface area. Pure maths, no Session.
use crate::geom3d::*;
use std::f64::consts::{PI, TAU};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Cube,
    Cuboid,
    Prism,
    Cylinder,
    Cone,
    Sphere,
    Pyramid,
}

impl Kind {
    pub fn parse(s: &str) -> Option<Kind> {
        Some(match s.to_lowercase().as_str() {
            "cube" => Kind::Cube,
            "cuboid" | "box" => Kind::Cuboid,
            "prism" => Kind::Prism,
            "cylinder" => Kind::Cylinder,
            "cone" => Kind::Cone,
            "sphere" | "ball" => Kind::Sphere,
            "pyramid" => Kind::Pyramid,
            _ => return None,
        })
    }
    pub fn name(self) -> &'static str {
        match self {
            Kind::Cube => "Cube",
            Kind::Cuboid => "Cuboid",
            Kind::Prism => "Prism",
            Kind::Cylinder => "Cylinder",
            Kind::Cone => "Cone",
            Kind::Sphere => "Sphere",
            Kind::Pyramid => "Pyramid",
        }
    }
}

/// Dimensions. Cube: `w = d = h = side`. Cuboid: width (x), depth (y), height (z). Round and n-gon solids: `r` is the
/// radius (circumradius for n-gon bases), `h` the height, `n` the number of base sides.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dims {
    pub kind: Kind,
    pub w: f64,
    pub d: f64,
    pub h: f64,
    pub r: f64,
    pub n: usize,
}

/// A regular n-gon of circumradius `r`: area and perimeter.
pub fn ngon_area(n: usize, r: f64) -> f64 {
    n as f64 / 2.0 * r * r * (TAU / n as f64).sin()
}
pub fn ngon_perimeter(n: usize, r: f64) -> f64 {
    n as f64 * 2.0 * r * (PI / n as f64).sin()
}
pub fn ngon_apothem(n: usize, r: f64) -> f64 {
    r * (PI / n as f64).cos()
}

/// (volume, surface area) in exact closed form (evaluated in f64).
pub fn mensuration(k: &Dims) -> (f64, f64) {
    let (w, d, h, r, n) = (k.w, k.d, k.h, k.r, k.n);
    match k.kind {
        Kind::Cube => (w * w * w, 6.0 * w * w),
        Kind::Cuboid => (w * d * h, 2.0 * (w * d + w * h + d * h)),
        Kind::Prism => (ngon_area(n, r) * h, 2.0 * ngon_area(n, r) + ngon_perimeter(n, r) * h),
        Kind::Cylinder => (PI * r * r * h, 2.0 * PI * r * (r + h)),
        Kind::Cone => {
            let l = (r * r + h * h).sqrt();
            (PI * r * r * h / 3.0, PI * r * (r + l))
        }
        Kind::Sphere => (4.0 / 3.0 * PI * r * r * r, 4.0 * PI * r * r),
        Kind::Pyramid => {
            let slant = (h * h + ngon_apothem(n, r).powi(2)).sqrt();
            (ngon_area(n, r) * h / 3.0, ngon_area(n, r) + ngon_perimeter(n, r) * slant / 2.0)
        }
    }
}

/// Horizontal half extent (radius of the footprint's bounding circle) and height.
pub fn extent(k: &Dims) -> (f64, f64) {
    match k.kind {
        Kind::Cube | Kind::Cuboid => ((k.w * k.w + k.d * k.d).sqrt() / 2.0, k.h),
        Kind::Sphere => (k.r, 2.0 * k.r),
        _ => (k.r, k.h),
    }
}

/// Turn a face round if it points into the solid (`inside` is any interior point of a convex solid).
fn out(mut f: Face, inside: Vec3) -> Face {
    // drop repeated points (poles of a sphere) so triangles stay triangles
    let mut keep: Vec<usize> = vec![];
    for i in 0..f.pts.len() {
        if keep.last().is_none_or(|&j| (f.pts[j] - f.pts[i]).len() > 1e-12) {
            keep.push(i);
        }
    }
    while keep.len() > 1 && (f.pts[keep[0]] - f.pts[*keep.last().unwrap()]).len() <= 1e-12 {
        keep.pop();
    }
    if keep.len() != f.pts.len() {
        f.normals = f.normals.map(|n| keep.iter().map(|&i| n[i]).collect());
        f.pts = keep.iter().map(|&i| f.pts[i]).collect();
    }
    if f.normal().dot(f.centroid() - inside) < 0.0 {
        f.pts.reverse();
        if let Some(n) = f.normals.as_mut() {
            n.reverse();
        }
    }
    f
}

fn polygon(n: usize, r: f64, z: f64, o: Vec3) -> Vec<Vec3> {
    (0..n)
        .map(|k| {
            let a = PI / n as f64 + TAU * k as f64 / n as f64;
            o + Vec3::new(r * a.cos(), r * a.sin(), z)
        })
        .collect()
}

/// Faces of the solid with its bottom centre at `o`. `seg` = segments round curved parts (rings = 3 * seg / 4 for the sphere).
pub fn tessellate(k: &Dims, o: Vec3, seg: usize) -> Vec<Face> {
    let seg = seg.max(6);
    let mut faces = vec![];
    let (w, d, h, r, n) = (k.w, k.d, k.h, k.r, k.n.max(3));
    match k.kind {
        Kind::Cube | Kind::Cuboid => {
            let c = |x: f64, y: f64, z: f64| o + Vec3::new(x * w / 2.0, y * d / 2.0, z * h);
            let inside = c(0.0, 0.0, 0.5);
            let q = |p: [[f64; 3]; 4]| out(Face::new(p.iter().map(|v| c(v[0], v[1], v[2])).collect()), inside);
            faces.push(q([[-1.0, -1.0, 0.0], [-1.0, 1.0, 0.0], [1.0, 1.0, 0.0], [1.0, -1.0, 0.0]]));
            faces.push(q([[-1.0, -1.0, 1.0], [1.0, -1.0, 1.0], [1.0, 1.0, 1.0], [-1.0, 1.0, 1.0]]));
            faces.push(q([[-1.0, -1.0, 0.0], [1.0, -1.0, 0.0], [1.0, -1.0, 1.0], [-1.0, -1.0, 1.0]]));
            faces.push(q([[-1.0, 1.0, 0.0], [-1.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, 0.0]]));
            faces.push(q([[-1.0, -1.0, 0.0], [-1.0, -1.0, 1.0], [-1.0, 1.0, 1.0], [-1.0, 1.0, 0.0]]));
            faces.push(q([[1.0, -1.0, 0.0], [1.0, 1.0, 0.0], [1.0, 1.0, 1.0], [1.0, -1.0, 1.0]]));
        }
        Kind::Prism => {
            let (b, t) = (polygon(n, r, 0.0, o), polygon(n, r, h, o));
            let inside = o + Vec3::new(0.0, 0.0, h / 2.0);
            faces.push(out(Face::new(b.clone()), inside));
            faces.push(out(Face::new(t.clone()), inside));
            for i in 0..n {
                let j = (i + 1) % n;
                faces.push(out(Face::new(vec![b[i], b[j], t[j], t[i]]), inside));
            }
        }
        Kind::Pyramid => {
            let b = polygon(n, r, 0.0, o);
            let apex = o + Vec3::new(0.0, 0.0, h);
            let inside = o + Vec3::new(0.0, 0.0, h / 4.0);
            faces.push(out(Face::new(b.clone()), inside));
            for i in 0..n {
                faces.push(out(Face::new(vec![b[i], b[(i + 1) % n], apex]), inside));
            }
        }
        Kind::Cylinder => {
            let ring = |z: f64| -> Vec<Vec3> { (0..seg).map(|k| o + Vec3::new(r * (TAU * k as f64 / seg as f64).cos(), r * (TAU * k as f64 / seg as f64).sin(), z)).collect() };
            let (b, t) = (ring(0.0), ring(h));
            let inside = o + Vec3::new(0.0, 0.0, h / 2.0);
            faces.push(out(Face::new(b.clone()), inside));
            faces.push(out(Face::new(t.clone()), inside));
            for i in 0..seg {
                let j = (i + 1) % seg;
                let nn = |k: usize| Vec3::new((TAU * k as f64 / seg as f64).cos(), (TAU * k as f64 / seg as f64).sin(), 0.0);
                let mut f = out(Face::new(vec![b[i], b[j], t[j], t[i]]).with_normals(vec![nn(i), nn(j), nn(j), nn(i)]), inside);
                f.outline = false;
                faces.push(f);
            }
        }
        Kind::Cone => {
            let b: Vec<Vec3> = (0..seg).map(|k| o + Vec3::new(r * (TAU * k as f64 / seg as f64).cos(), r * (TAU * k as f64 / seg as f64).sin(), 0.0)).collect();
            let apex = o + Vec3::new(0.0, 0.0, h);
            let inside = o + Vec3::new(0.0, 0.0, h / 4.0);
            faces.push(out(Face::new(b.clone()), inside));
            let nn = |a: f64| Vec3::new(h * a.cos(), h * a.sin(), r).norm();
            for i in 0..seg {
                let j = (i + 1) % seg;
                let (a0, a1) = (TAU * i as f64 / seg as f64, TAU * (i + 1) as f64 / seg as f64);
                let mut f = out(Face::new(vec![b[i], b[j], apex]).with_normals(vec![nn(a0), nn(a1), nn((a0 + a1) / 2.0)]), inside);
                f.outline = false;
                faces.push(f);
            }
        }
        Kind::Sphere => {
            let lat = (seg * 3 / 4).max(4);
            let c = o + Vec3::new(0.0, 0.0, r);
            let dir = |i: usize, j: usize| {
                let (th, ph) = (PI * i as f64 / lat as f64, TAU * j as f64 / seg as f64);
                Vec3::new(th.sin() * ph.cos(), th.sin() * ph.sin(), th.cos())
            };
            for i in 0..lat {
                for j in 0..seg {
                    let ds = [dir(i, j), dir(i, j + 1), dir(i + 1, j + 1), dir(i + 1, j)];
                    let mut f = out(Face::new(ds.iter().map(|v| c + *v * r).collect()).with_normals(ds.to_vec()), c);
                    f.outline = false;
                    faces.push(f);
                }
            }
        }
    }
    faces
}

/// Volume enclosed by a closed, outward-wound mesh (divergence theorem over fan triangles).
pub fn mesh_volume(faces: &[Face]) -> f64 {
    let mut v = 0.0;
    for f in faces {
        for i in 1..f.pts.len().saturating_sub(1) {
            v += f.pts[0].dot(f.pts[i].cross(f.pts[i + 1])) / 6.0;
        }
    }
    v
}

pub fn mesh_area(faces: &[Face]) -> f64 {
    let mut a = 0.0;
    for f in faces {
        for i in 1..f.pts.len().saturating_sub(1) {
            a += (f.pts[i] - f.pts[0]).cross(f.pts[i + 1] - f.pts[0]).len() / 2.0;
        }
    }
    a
}

// ------------------------------------------------------------------ text of the closed forms

fn trim(x: f64) -> String {
    let s = format!("{:.2}", x);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// `c`·π as text when `c` is a small rational ("16π", "32π/3", "π"), else None.
pub fn pi_text(c: f64) -> Option<String> {
    for q in 1..=24u32 {
        let p = c * q as f64;
        if (p - p.round()).abs() < 1e-9 * p.abs().max(1.0) && p.round() >= 1.0 {
            let (p, q) = (p.round() as u64, q as u64);
            let g = gcd(p, q);
            let (p, q) = (p / g, q / g);
            let num = if p == 1 { "π".to_string() } else { format!("{p}π") };
            return Some(if q == 1 { num } else { format!("{num}/{q}") });
        }
    }
    None
}
fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

fn is_int(x: f64) -> bool {
    (x - x.round()).abs() < 1e-9 * x.abs().max(1.0)
}

/// "V = 16π ≈ 50.27" style text. `exact` is the symbolic part when there is one.
fn with_value(sym: &str, val: f64, exact: Option<String>) -> String {
    match exact {
        Some(e) => format!("{sym} = {e} ≈ {}", trim(val)),
        None if is_int(val) => format!("{sym} = {}", val.round() as i64),
        None => format!("{sym} ≈ {}", trim(val)),
    }
}

/// (volume text, surface area text), exact where a closed symbolic form is cheap.
pub fn mensuration_text(k: &Dims) -> (String, String) {
    let (v, s) = mensuration(k);
    let pi_round = matches!(k.kind, Kind::Cylinder | Kind::Cone | Kind::Sphere);
    if pi_round {
        let ve = pi_text(v / PI).filter(|t| !is_int(v) || t.contains('π'));
        let mut se = pi_text(s / PI);
        if se.is_none() && k.kind == Kind::Cone {
            // pi * (r^2 + r * sqrt(m)) for a whole-number radius and r^2 + h^2 = m a whole number
            let m = k.r * k.r + k.h * k.h;
            if is_int(k.r) && is_int(m) && !is_int(m.sqrt()) {
                se = Some(format!("π({} + {}√{})", (k.r * k.r).round() as i64, k.r.round() as i64, m.round() as i64));
            }
        }
        (with_value("V", v, ve), with_value("S", s, se))
    } else {
        (with_value("V", v, None), with_value("S", s, None))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pi_text_forms() {
        assert_eq!(pi_text(16.0).unwrap(), "16π");
        assert_eq!(pi_text(1.0).unwrap(), "π");
        assert_eq!(pi_text(32.0 / 3.0).unwrap(), "32π/3");
        assert!(pi_text(0.123456).is_none());
    }
}
