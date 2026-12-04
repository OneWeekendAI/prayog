//! Pure maths for `surface3d` and `revolve3d`: sampling z = f(x, y) on a grid, colour maps, contour segments, the mesh of a
//! surface of revolution, and the volume integral (Simpson plus an exact polynomial form). No Session, no IR.
use crate::geom3d::*;
use prayog_core::expr::Expr;

// ------------------------------------------------------------------ colour maps

const VIRIDIS: [Rgb; 7] = [[68, 1, 84], [70, 50, 126], [54, 92, 141], [39, 127, 142], [31, 161, 135], [74, 193, 109], [253, 231, 37]];
const PLASMA: [Rgb; 7] = [[13, 8, 135], [84, 2, 163], [139, 10, 165], [185, 50, 137], [219, 92, 104], [244, 136, 73], [240, 249, 33]];
const COOLWARM: [Rgb; 7] = [[59, 76, 192], [105, 142, 236], [162, 195, 252], [221, 221, 221], [247, 177, 148], [226, 112, 91], [180, 4, 38]];

pub const COLORMAPS: [&str; 3] = ["viridis", "plasma", "coolwarm"];

/// Colour of `t` (clamped to 0..1) in the named map; None for an unknown name.
pub fn colormap(name: &str, t: f64) -> Option<Rgb> {
    let stops: &[Rgb; 7] = match name.to_lowercase().as_str() {
        "viridis" => &VIRIDIS,
        "plasma" => &PLASMA,
        "coolwarm" | "blue-warm" => &COOLWARM,
        _ => return None,
    };
    let t = if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 } * 6.0;
    let i = (t.floor() as usize).min(5);
    let f = t - i as f64;
    let m = |k: usize| (stops[i][k] as f64 + (stops[i + 1][k] as f64 - stops[i][k] as f64) * f).round() as u8;
    Some([m(0), m(1), m(2)])
}

// ------------------------------------------------------------------ surface z = f(x, y)

/// Samples of z on a regular grid: `n` cells per axis, `n + 1` points, index `j * (n + 1) + i` (i along x, j along y).
/// Non-finite samples are NaN.
#[derive(Debug, Clone)]
pub struct Grid {
    pub n: usize,
    pub x: [f64; 2],
    pub y: [f64; 2],
    pub z: Vec<f64>,
}

impl Grid {
    pub fn xi(&self, i: usize) -> f64 {
        self.x[0] + (self.x[1] - self.x[0]) * i as f64 / self.n as f64
    }
    pub fn yj(&self, j: usize) -> f64 {
        self.y[0] + (self.y[1] - self.y[0]) * j as f64 / self.n as f64
    }
    pub fn at(&self, i: usize, j: usize) -> f64 {
        self.z[j * (self.n + 1) + i]
    }
    pub fn pt(&self, i: usize, j: usize) -> Vec3 {
        Vec3::new(self.xi(i), self.yj(j), self.at(i, j))
    }
    /// (min, max) of the finite samples.
    pub fn z_range(&self) -> Option<(f64, f64)> {
        let mut r: Option<(f64, f64)> = None;
        for z in self.z.iter().filter(|z| z.is_finite()) {
            r = Some(r.map_or((*z, *z), |(a, b)| (a.min(*z), b.max(*z))));
        }
        r
    }
}

/// Parse `src` as an expression of x and y only.
pub fn parse_xy(src: &str) -> Result<Expr, String> {
    let e = Expr::parse(src)?;
    let mut vars = vec![];
    e.free_vars(&mut vars);
    if let Some(v) = vars.iter().find(|v| *v != "x" && *v != "y") {
        return Err(format!("unknown variable `{v}` (use x and y)"));
    }
    Ok(e)
}

/// z at one point; NaN where the expression is undefined or not finite.
pub fn eval_xy(e: &Expr, x: f64, y: f64) -> f64 {
    match e.eval(&[("x", x), ("y", y)]) {
        Ok(z) if z.is_finite() => z,
        _ => f64::NAN,
    }
}

pub fn sample(e: &Expr, x: [f64; 2], y: [f64; 2], n: usize) -> Grid {
    let mut g = Grid { n, x, y, z: vec![] };
    for j in 0..=n {
        for i in 0..=n {
            let z = eval_xy(e, g.xi(i), g.yj(j));
            g.z.push(z);
        }
    }
    g
}

/// The quads of the surface (counter-clockwise from above, so the normal points up) with a colour from the height and
/// smooth vertex normals from central differences. Quads with a non-finite corner are dropped. Returns (faces, dropped).
pub fn surface_faces(g: &Grid, map: &dyn Fn(f64) -> Rgb, zr: (f64, f64)) -> (Vec<Face>, usize) {
    let n = g.n;
    let span = (zr.1 - zr.0).max(1e-12);
    let normal = |i: usize, j: usize| -> Option<Vec3> {
        let (i0, i1, j0, j1) = (i.saturating_sub(1), (i + 1).min(n), j.saturating_sub(1), (j + 1).min(n));
        let (a, b, c, d) = (g.at(i0, j), g.at(i1, j), g.at(i, j0), g.at(i, j1));
        if ![a, b, c, d].iter().all(|v| v.is_finite()) {
            return None;
        }
        let fx = (b - a) / (g.xi(i1) - g.xi(i0));
        let fy = (d - c) / (g.yj(j1) - g.yj(j0));
        Some(Vec3::new(-fx, -fy, 1.0).norm())
    };
    let (mut faces, mut dropped) = (vec![], 0);
    for j in 0..n {
        for i in 0..n {
            let ids = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
            if !ids.iter().all(|(a, b)| g.at(*a, *b).is_finite()) {
                dropped += 1;
                continue;
            }
            let mean = ids.iter().map(|(a, b)| g.at(*a, *b)).sum::<f64>() / 4.0;
            let mut f = Face::new(ids.iter().map(|(a, b)| g.pt(*a, *b)).collect());
            f.outline = true;
            f.color = Some(map((mean - zr.0) / span));
            let ns: Vec<Option<Vec3>> = ids.iter().map(|(a, b)| normal(*a, *b)).collect();
            if ns.iter().all(|v| v.is_some()) {
                f = f.with_normals(ns.into_iter().flatten().collect());
            }
            faces.push(f);
        }
    }
    (faces, dropped)
}

/// Segments of the level curve z = `level` (marching squares on each cell; cells with a non-finite corner are skipped).
pub fn contour_segments(g: &Grid, level: f64) -> Vec<[Vec3; 2]> {
    let mut out = vec![];
    for j in 0..g.n {
        for i in 0..g.n {
            let c = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
            let v: Vec<f64> = c.iter().map(|(a, b)| g.at(*a, *b)).collect();
            if !v.iter().all(|z| z.is_finite()) {
                continue;
            }
            let mut hits = vec![];
            for k in 0..4 {
                let (p, q) = (v[k] - level, v[(k + 1) % 4] - level);
                if (p < 0.0) != (q < 0.0) {
                    let t = p / (p - q);
                    let (a, b) = (g.pt(c[k].0, c[k].1), g.pt(c[(k + 1) % 4].0, c[(k + 1) % 4].1));
                    hits.push(Vec3::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, level));
                }
            }
            if hits.len() == 2 || hits.len() == 4 {
                for s in hits.chunks(2) {
                    out.push([s[0], s[1]]);
                }
            }
        }
    }
    out
}

// ------------------------------------------------------------------ surfaces of revolution

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    /// Rotate about the x-axis: discs (washers); the solid lies along world x.
    X,
    /// Rotate about the y-axis: cylindrical shells; drawn standing, the axis of revolution is world z and the height is f(x).
    Y,
}

impl Axis {
    /// World position of the profile point (rho = distance from the axis, h = along the axis) at angle `th`.
    pub fn map(self, rho: f64, h: f64, th: f64) -> Vec3 {
        match self {
            Axis::X => Vec3::new(h, rho * th.cos(), rho * th.sin()),
            Axis::Y => Vec3::new(rho * th.cos(), rho * th.sin(), h),
        }
    }
    /// A direction given in profile coordinates (d_rho, d_h) at angle `th`.
    pub fn dir(self, drho: f64, dh: f64, th: f64) -> Vec3 {
        self.map(drho, dh, th)
    }
    /// Unit direction of increasing angle at `th`.
    pub fn tangent(self, th: f64) -> Vec3 {
        match self {
            Axis::X => Vec3::new(0.0, -th.sin(), th.cos()),
            Axis::Y => Vec3::new(-th.sin(), th.cos(), 0.0),
        }
    }
}

/// Samples (x, f(x)) of the generating curve at `n + 1` points; error text for a non-finite value.
pub fn profile(e: &Expr, a: f64, b: f64, n: usize) -> Result<Vec<(f64, f64)>, String> {
    (0..=n)
        .map(|i| {
            let x = if i == n { b } else { a + (b - a) * i as f64 / n as f64 };
            match e.eval(&[("x", x)]) {
                Ok(y) if y.is_finite() => Ok((x, y)),
                Ok(_) => Err(format!("f({x}) is not finite")),
                Err(m) => Err(m),
            }
        })
        .collect()
}

/// The generating curve in (rho, h) profile coordinates.
pub fn rho_h(axis: Axis, prof: &[(f64, f64)]) -> Vec<(f64, f64)> {
    match axis {
        Axis::X => prof.iter().map(|(x, y)| (y.abs(), *x)).collect(),
        Axis::Y => prof.iter().map(|(x, y)| (*x, *y)).collect(),
    }
}

fn orient(mut f: Face, outward: Vec3) -> Face {
    if f.normal().dot(outward) < 0.0 {
        f.pts.reverse();
        if let Some(n) = f.normals.as_mut() {
            n.reverse();
        }
    }
    f
}

/// Revolve a profile polyline about the axis over `th0..th1` in `nt` steps. `hint` is the outward direction in profile
/// coordinates (d_rho, d_h); faces are wound to match. `smooth`: per-vertex normals from the polyline slope (curve only).
pub fn ribbon(axis: Axis, poly: &[(f64, f64)], th0: f64, th1: f64, nt: usize, hint: (f64, f64), smooth: bool) -> Vec<Face> {
    let mut out = vec![];
    // outward normal in the profile plane at each vertex (rotate the tangent; sign from the hint)
    let normals: Vec<(f64, f64)> = (0..poly.len())
        .map(|i| {
            let (p, q) = (poly[i.saturating_sub(1)], poly[(i + 1).min(poly.len() - 1)]);
            let (dr, dh) = (q.0 - p.0, q.1 - p.1);
            let l = dr.hypot(dh).max(1e-12);
            let n = (dh / l, -dr / l);
            if n.0 * hint.0 + n.1 * hint.1 < 0.0 {
                (-n.0, -n.1)
            } else {
                n
            }
        })
        .collect();
    for s in 0..poly.len().saturating_sub(1) {
        let (p, q) = (poly[s], poly[s + 1]);
        if p.0 < 1e-12 && q.0 < 1e-12 {
            continue;
        }
        for k in 0..nt {
            let (ta, tb) = (th0 + (th1 - th0) * k as f64 / nt as f64, th0 + (th1 - th0) * (k + 1) as f64 / nt as f64);
            let mut corners = vec![(p, ta, s), (q, ta, s + 1), (q, tb, s + 1), (p, tb, s)];
            // an apex on the axis makes a triangle
            if p.0 < 1e-12 {
                corners.remove(3);
            } else if q.0 < 1e-12 {
                corners.remove(2);
            }
            let mut f = Face::new(corners.iter().map(|(c, t, _)| axis.map(c.0, c.1, *t)).collect());
            f.outline = false;
            if smooth {
                let ns: Vec<Vec3> = corners.iter().map(|(_, t, i)| axis.dir(normals[*i].0, normals[*i].1, *t).norm()).collect();
                f = f.with_normals(ns);
            }
            let mid = (ta + tb) / 2.0;
            out.push(orient(f, axis.dir(hint.0, hint.1, mid)));
        }
    }
    out
}

fn subdivide(p: (f64, f64), q: (f64, f64), k: usize) -> Vec<(f64, f64)> {
    (0..=k).map(|i| (p.0 + (q.0 - p.0) * i as f64 / k as f64, p.1 + (q.1 - p.1) * i as f64 / k as f64)).collect()
}

/// The closed solid: curved side, end caps (X: discs at a and b; Y: the bottom and the walls at x = b and x = a),
/// and for a partial sweep the two flat cut faces. Outward wound, so `Cull::Back` is right.
pub fn revolve_faces(axis: Axis, prof: &[(f64, f64)], sweep: f64, nt: usize) -> Vec<Face> {
    let rh = rho_h(axis, prof);
    let mut faces = ribbon(axis, &rh, 0.0, sweep, nt, if axis == Axis::X { (1.0, 0.0) } else { (0.0, 1.0) }, true);
    let (first, last) = (rh[0], rh[rh.len() - 1]);
    let k = 8;
    match axis {
        Axis::X => {
            faces.extend(ribbon(axis, &subdivide((0.0, first.1), first, k), 0.0, sweep, nt, (0.0, -1.0), false));
            faces.extend(ribbon(axis, &subdivide(last, (0.0, last.1), k), 0.0, sweep, nt, (0.0, 1.0), false));
        }
        Axis::Y => {
            faces.extend(ribbon(axis, &subdivide((first.0, 0.0), (last.0, 0.0), k * 2), 0.0, sweep, nt, (0.0, -1.0), false));
            faces.extend(ribbon(axis, &subdivide((last.0, 0.0), last, k), 0.0, sweep, nt, (1.0, 0.0), false));
            if first.0 > 1e-12 {
                faces.extend(ribbon(axis, &subdivide(first, (first.0, 0.0), k), 0.0, sweep, nt, (-1.0, 0.0), false));
            }
        }
    }
    if sweep < std::f64::consts::TAU - 1e-9 {
        for (th, sign) in [(0.0, -1.0), (sweep, 1.0)] {
            for w in rh.windows(2) {
                let pts: Vec<Vec3> = match axis {
                    Axis::X => vec![axis.map(0.0, w[0].1, th), axis.map(w[0].0, w[0].1, th), axis.map(w[1].0, w[1].1, th), axis.map(0.0, w[1].1, th)],
                    Axis::Y => vec![axis.map(w[0].0, 0.0, th), axis.map(w[1].0, 0.0, th), axis.map(w[1].0, w[1].1, th), axis.map(w[0].0, w[0].1, th)],
                };
                let mut f = Face::new(pts);
                f.outline = false;
                faces.push(orient(f, axis.tangent(th) * sign));
            }
        }
    }
    faces
}

/// The closed washer solid about the x-axis: the region between outer profile `outer` and inner profile `inner`
/// (both y = f(x), same x samples) revolved over `sweep`: outer skin, inner skin (facing the axis), the two annular
/// end caps and, for a partial sweep, the two cut faces. Outward wound.
pub fn washer_faces(outer: &[(f64, f64)], inner: &[(f64, f64)], sweep: f64, nt: usize) -> Vec<Face> {
    let (ro, ri) = (rho_h(Axis::X, outer), rho_h(Axis::X, inner));
    let mut faces = ribbon(Axis::X, &ro, 0.0, sweep, nt, (1.0, 0.0), true);
    faces.extend(ribbon(Axis::X, &ri, 0.0, sweep, nt, (-1.0, 0.0), true));
    let (fo, lo) = (ro[0], ro[ro.len() - 1]);
    let (fi, li) = (ri[0], ri[ri.len() - 1]);
    faces.extend(ribbon(Axis::X, &subdivide(fi, fo, 8), 0.0, sweep, nt, (0.0, -1.0), false));
    faces.extend(ribbon(Axis::X, &subdivide(lo, li, 8), 0.0, sweep, nt, (0.0, 1.0), false));
    if sweep < std::f64::consts::TAU - 1e-9 {
        for (th, sign) in [(0.0, -1.0), (sweep, 1.0)] {
            for (wo, wi) in ro.windows(2).zip(ri.windows(2)) {
                let pts = vec![Axis::X.map(wi[0].0, wi[0].1, th), Axis::X.map(wo[0].0, wo[0].1, th), Axis::X.map(wo[1].0, wo[1].1, th), Axis::X.map(wi[1].0, wi[1].1, th)];
                let mut f = Face::new(pts);
                f.outline = false;
                faces.push(orient(f, Axis::X.tangent(th) * sign));
            }
        }
    }
    faces
}

// ------------------------------------------------------------------ volume

/// Composite Simpson rule with `n` (made even) panels.
pub fn simpson(g: &dyn Fn(f64) -> f64, a: f64, b: f64, n: usize) -> f64 {
    let n = n.max(2).div_ceil(2) * 2;
    let h = (b - a) / n as f64;
    let mut s = g(a) + g(b);
    for i in 1..n {
        s += g(a + h * i as f64) * if i % 2 == 1 { 4.0 } else { 2.0 };
    }
    s * h / 3.0
}

/// If `g` is a polynomial of degree <= 6 with rational coefficients (denominator <= 360) on [a, b], its coefficients
/// c_0..c_d. Fitted at Chebyshev nodes, rounded, then verified against `g` at seven other points to 1e-9.
pub fn poly_coeffs(g: &dyn Fn(f64) -> f64, a: f64, b: f64) -> Option<Vec<(i64, i64)>> {
    for d in 0..=6usize {
        let m = d + 1;
        let xs: Vec<f64> = (0..m).map(|k| (a + b) / 2.0 + (b - a) / 2.0 * (std::f64::consts::PI * (2 * k + 1) as f64 / (2 * m) as f64).cos()).collect();
        let ys: Vec<f64> = xs.iter().map(|x| g(*x)).collect();
        if !ys.iter().all(|y| y.is_finite()) {
            return None;
        }
        // solve the Vandermonde system by Gaussian elimination with partial pivoting
        let mut aug: Vec<Vec<f64>> = (0..m).map(|r| (0..m).map(|c| xs[r].powi(c as i32)).chain(std::iter::once(ys[r])).collect()).collect();
        let mut ok = true;
        for col in 0..m {
            let piv = (col..m).max_by(|p, q| aug[*p][col].abs().partial_cmp(&aug[*q][col].abs()).unwrap())?;
            if aug[piv][col].abs() < 1e-14 {
                ok = false;
                break;
            }
            aug.swap(col, piv);
            for r in 0..m {
                if r != col {
                    let f = aug[r][col] / aug[col][col];
                    for c in col..=m {
                        let v = aug[col][c];
                        aug[r][c] -= f * v;
                    }
                }
            }
        }
        if !ok {
            continue;
        }
        let coef: Vec<f64> = (0..m).map(|r| aug[r][m] / aug[r][r]).collect();
        let mut rat = vec![];
        for c in &coef {
            let q = (1..=360i64).find(|q| (c * *q as f64 - (c * *q as f64).round()).abs() < 1e-6)?;
            rat.push(((c * q as f64).round() as i64, q));
        }
        let eval = |x: f64| rat.iter().enumerate().map(|(k, (p, q))| *p as f64 / *q as f64 * x.powi(k as i32)).sum::<f64>();
        let good = [0.07, 0.23, 0.41, 0.5, 0.59, 0.77, 0.93].iter().all(|t| {
            let x = a + (b - a) * t;
            (eval(x) - g(x)).abs() <= 1e-9 * g(x).abs().max(1.0)
        });
        if good {
            while rat.len() > 1 && rat.last().map(|(p, _)| *p == 0).unwrap_or(false) {
                rat.pop();
            }
            return Some(rat);
        }
    }
    None
}

/// Antiderivative of the polynomial as an expression string in x, e.g. "1*x^1/1 + 3/2*x^2/2".
pub fn antiderivative(c: &[(i64, i64)]) -> String {
    c.iter().enumerate().map(|(k, (p, q))| format!("({p}/{q})*x^{}/{}", k + 1, k + 1)).collect::<Vec<_>>().join("+")
}

/// The integral of the polynomial over [a, b] (exact coefficients, evaluated in f64).
pub fn poly_integral(c: &[(i64, i64)], a: f64, b: f64) -> f64 {
    c.iter().enumerate().map(|(k, (p, q))| *p as f64 / *q as f64 * (b.powi(k as i32 + 1) - a.powi(k as i32 + 1)) / (k as f64 + 1.0)).sum()
}
