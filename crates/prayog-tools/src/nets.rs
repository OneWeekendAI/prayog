//! Nets (unfoldings) of solids with flat faces: cube, cuboid, prism, pyramid. A net is a spanning tree of faces
//! hinged along shared edges, rooted at the base. `NetPlan::pose(t)` rotates every face about its hinge by
//! `t` times the exterior dihedral angle, so `t = 0` is the folded solid and `t = 1` the flat
//! net (every vertex at the base height, so all faces are coplanar). Pure maths, no Session.
use crate::geom3d::*;
use crate::solids::*;
use std::f64::consts::{PI, TAU};

/// One face of the folded solid and how it hangs on the tree.
#[derive(Debug, Clone)]
pub struct NetFace {
    /// Vertices in the folded solid, wound counter-clockwise seen from outside.
    pub pts: Vec<Vec3>,
    /// Index of the parent face (None for the root, the base).
    pub parent: Option<usize>,
    /// The shared edge with the parent (folded coordinates).
    pub hinge: Option<(Vec3, Vec3)>,
    /// Exterior dihedral angle with the parent: the rotation that lays this face into the parent's plane.
    pub angle: f64,
    /// Rotation sign (+1 / -1) about `hinge.1 - hinge.0` that flattens the face.
    pub sign: f64,
}

#[derive(Debug, Clone)]
pub struct NetPlan {
    pub faces: Vec<NetFace>,
}

fn polygon(n: usize, r: f64, z: f64, o: Vec3) -> Vec<Vec3> {
    (0..n)
        .map(|k| {
            let a = PI / n as f64 + TAU * k as f64 / n as f64;
            o + Vec3::new(r * a.cos(), r * a.sin(), z)
        })
        .collect()
}

/// Rodrigues rotation of `p` about the line through `a` with unit direction `u` by `ang`.
fn rotate(p: Vec3, a: Vec3, u: Vec3, ang: f64) -> Vec3 {
    let v = p - a;
    let (c, s) = (ang.cos(), ang.sin());
    a + v * c + u.cross(v) * s + u * (u.dot(v) * (1.0 - c))
}

fn orient(pts: Vec<Vec3>, inside: Vec3) -> Vec<Vec3> {
    let f = Face::new(pts);
    if f.normal().dot(f.centroid() - inside) < 0.0 {
        let mut p = f.pts;
        p.reverse();
        p
    } else {
        f.pts
    }
}

/// Polygon area (planar, any orientation).
pub fn poly_area(pts: &[Vec3]) -> f64 {
    let mut s = Vec3::ZERO;
    for i in 0..pts.len() {
        s = s + pts[i].cross(pts[(i + 1) % pts.len()]);
    }
    s.len() / 2.0
}

/// The net plan of a solid with its bottom centre at `o`, or None for curved solids (cylinder, cone, sphere).
pub fn net_plan(k: &Dims, o: Vec3) -> Option<NetPlan> {
    // (faces in order: base first, sides, [top]); the top hangs on side 0 (index 1), every side on the base
    let mut polys: Vec<Vec<Vec3>> = vec![];
    let inside: Vec3;
    match k.kind {
        Kind::Cube | Kind::Cuboid => {
            let c = |x: f64, y: f64, z: f64| o + Vec3::new(x * k.w / 2.0, y * k.d / 2.0, z * k.h);
            inside = c(0.0, 0.0, 0.5);
            let b = [c(-1.0, -1.0, 0.0), c(1.0, -1.0, 0.0), c(1.0, 1.0, 0.0), c(-1.0, 1.0, 0.0)];
            let t = [c(-1.0, -1.0, 1.0), c(1.0, -1.0, 1.0), c(1.0, 1.0, 1.0), c(-1.0, 1.0, 1.0)];
            polys.push(b.to_vec());
            for i in 0..4 {
                let j = (i + 1) % 4;
                polys.push(vec![b[i], b[j], t[j], t[i]]);
            }
            polys.push(t.to_vec());
        }
        Kind::Prism => {
            let n = k.n.max(3);
            let (b, t) = (polygon(n, k.r, 0.0, o), polygon(n, k.r, k.h, o));
            inside = o + Vec3::new(0.0, 0.0, k.h / 2.0);
            polys.push(b.clone());
            for i in 0..n {
                let j = (i + 1) % n;
                polys.push(vec![b[i], b[j], t[j], t[i]]);
            }
            polys.push(t);
        }
        Kind::Pyramid => {
            let n = k.n.max(3);
            let b = polygon(n, k.r, 0.0, o);
            let apex = o + Vec3::new(0.0, 0.0, k.h);
            inside = o + Vec3::new(0.0, 0.0, k.h / 4.0);
            polys.push(b.clone());
            for i in 0..n {
                polys.push(vec![b[i], b[(i + 1) % n], apex]);
            }
        }
        _ => return None,
    }
    let last = polys.len() - 1;
    let has_top = !matches!(k.kind, Kind::Pyramid);
    let mut faces: Vec<NetFace> = vec![];
    for (i, p) in polys.into_iter().enumerate() {
        let pts = orient(p, inside);
        let parent = if i == 0 { None } else if has_top && i == last { Some(1) } else { Some(0) };
        let mut nf = NetFace { pts, parent, hinge: None, angle: 0.0, sign: 1.0 };
        if let Some(pi) = parent {
            let shared: Vec<Vec3> = nf.pts.iter().copied().filter(|v| faces[pi].pts.iter().any(|w| (*w - *v).len() < 1e-9)).collect();
            if shared.len() != 2 {
                return None;
            }
            let (np, nc) = (Face::new(faces[pi].pts.clone()).normal(), Face::new(nf.pts.clone()).normal());
            let u = (shared[1] - shared[0]).norm();
            nf.angle = nc.dot(np).clamp(-1.0, 1.0).acos();
            let r = rotate(nc, Vec3::ZERO, u, nf.angle);
            nf.sign = if r.dot(np) > 0.999999 { 1.0 } else { -1.0 };
            nf.hinge = Some((shared[0], shared[1]));
        }
        faces.push(nf);
    }
    Some(NetPlan { faces })
}

impl NetPlan {
    /// The faces at unfold progress `t` (0 folded, 1 flat), each as a wound polygon.
    pub fn pose(&self, t: f64) -> Vec<Vec<Vec3>> {
        self.faces
            .iter()
            .enumerate()
            .map(|(i, f)| {
                f.pts
                    .iter()
                    .map(|&p| {
                        // innermost rotation is the face's own hinge, then its parent's, up to the root's child
                        let mut q = p;
                        let mut cur = Some(i);
                        while let Some(c) = cur {
                            let fc = &self.faces[c];
                            if let Some((a, b)) = fc.hinge {
                                q = rotate(q, a, (b - a).norm(), fc.sign * fc.angle * t);
                            }
                            cur = fc.parent;
                        }
                        q
                    })
                    .collect()
            })
            .collect()
    }
    /// Sum of the face areas (invariant under folding).
    pub fn area(&self) -> f64 {
        self.faces.iter().map(|f| poly_area(&f.pts)).sum()
    }
}
