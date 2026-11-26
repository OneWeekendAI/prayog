//! Axes helpers: tick positions and labels (decimal, integer, multiples of pi) and clipping to the axes box.
use crate::template;
use std::f64::consts::PI;

/// How tick labels are written once `auto` is resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TickMode {
    Decimal,
    Int,
    Pi,
}

fn near(v: f64, tol: f64) -> bool {
    (v - v.round()).abs() <= tol
}

/// Both ends of the range are multiples of pi/2 (and not both zero).
pub fn is_pi_range(r: [f64; 3]) -> bool {
    near(r[0] / (PI / 2.0), 1e-4) && near(r[1] / (PI / 2.0), 1e-4) && r[1] > r[0]
}

/// Resolve `tick_format` for one axis range.
pub fn mode(format: Option<&str>, r: [f64; 3]) -> TickMode {
    match format.unwrap_or("auto") {
        "pi" => TickMode::Pi,
        "int" => TickMode::Int,
        "decimal" => TickMode::Decimal,
        _ if is_pi_range(r) => TickMode::Pi,
        _ => TickMode::Decimal,
    }
}

/// Tick positions along `r` for the mode: the range's own step, or in pi mode a multiple of pi/2 or pi.
pub fn ticks(r: [f64; 3], m: TickMode) -> Vec<f64> {
    let step = match m {
        TickMode::Pi => {
            let q = r[2] / (PI / 2.0);
            if q >= 1.0 - 1e-6 && near(q, 1e-4) {
                r[2]
            } else if (r[1] - r[0]) / (PI / 2.0) > 12.5 {
                PI
            } else {
                PI / 2.0
            }
        }
        _ => r[2],
    };
    let k0 = (r[0] / step - 1e-9).ceil() as i64;
    let k1 = (r[1] / step + 1e-9).floor() as i64;
    let all = (k0..=k1).map(|k| k as f64 * step);
    match m {
        TickMode::Int => all.filter(|v| near(*v, 1e-9)).collect(),
        _ => all.collect(),
    }
}

fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 { a.abs() } else { gcd(b, a % b) }
}

/// TeX-like label of a multiple of pi: `0`, `π`, `−2π`, `π/2`, `−3π/2`.
pub fn pi_label(v: f64) -> String {
    let ratio = v / PI;
    for d in [1i64, 2, 3, 4, 6, 8] {
        let n = ratio * d as f64;
        if near(n, 1e-6) {
            let n = n.round() as i64;
            if n == 0 {
                return "0".into();
            }
            let g = gcd(n, d);
            let (n, d) = (n / g, d / g);
            let sign = if n < 0 { "−" } else { "" };
            let top = match n.abs() {
                1 => "π".to_string(),
                k => format!("{k}π"),
            };
            return if d == 1 { format!("{sign}{top}") } else { format!("{sign}{top}/{d}") };
        }
    }
    template::fmt_default(v)
}

/// The label for tick value `v`.
pub fn label(v: f64, m: TickMode) -> String {
    match m {
        TickMode::Pi => pi_label(v),
        TickMode::Int => format!("{}", v.round() as i64),
        TickMode::Decimal => template::fmt_default(v),
    }
}

/// Clip to the axes box `[x0, y0, x1, y1]` (scene px).
pub type Box4 = [f32; 4];

fn inside(p: [f32; 2], b: Box4) -> bool {
    p[0] >= b[0] && p[0] <= b[2] && p[1] >= b[1] && p[1] <= b[3]
}

/// Liang-Barsky: the part of segment `a`-`b` inside `bx`, if any.
fn clip_segment(a: [f32; 2], b: [f32; 2], bx: Box4) -> Option<([f32; 2], [f32; 2])> {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for (p, q) in [(-dx, a[0] - bx[0]), (dx, bx[2] - a[0]), (-dy, a[1] - bx[1]), (dy, bx[3] - a[1])] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                if r > t1 {
                    return None;
                }
                t0 = t0.max(r);
            } else {
                if r < t0 {
                    return None;
                }
                t1 = t1.min(r);
            }
        }
    }
    Some(([a[0] + t0 * dx, a[1] + t0 * dy], [a[0] + t1 * dx, a[1] + t1 * dy]))
}

/// Clip a polyline to the box: the pieces that lie inside (a piece ends where the line leaves the box).
/// A jump from one outside side to the opposite one (a pole) is not joined.
pub fn clip_polyline(pts: &[[f32; 2]], bx: Box4) -> Vec<Vec<[f32; 2]>> {
    let mut out: Vec<Vec<[f32; 2]>> = vec![];
    let mut cur: Vec<[f32; 2]> = vec![];
    let side = |p: [f32; 2]| -> i8 { if p[1] < bx[1] { -1 } else if p[1] > bx[3] { 1 } else { 0 } };
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let pole = side(a) != 0 && side(b) == -side(a);
        let seg = if pole { None } else { clip_segment(a, b, bx) };
        match seg {
            Some((c, d)) => {
                if cur.last().is_none_or(|l| (l[0] - c[0]).abs() > 1e-3 || (l[1] - c[1]).abs() > 1e-3) {
                    if cur.len() >= 2 {
                        out.push(std::mem::take(&mut cur));
                    } else {
                        cur.clear();
                    }
                    cur.push(c);
                }
                cur.push(d);
            }
            None => {
                if cur.len() >= 2 {
                    out.push(std::mem::take(&mut cur));
                } else {
                    cur.clear();
                }
            }
        }
    }
    if cur.len() >= 2 {
        out.push(cur);
    }
    out
}

/// Sutherland-Hodgman: clip a polygon to the box.
pub fn clip_polygon(pts: &[[f32; 2]], bx: Box4) -> Vec<[f32; 2]> {
    let mut poly = pts.to_vec();
    // (axis, keep >= value) edges
    for (axis, val, keep_ge) in [(0usize, bx[0], true), (0, bx[2], false), (1, bx[1], true), (1, bx[3], false)] {
        if poly.is_empty() {
            break;
        }
        let ok = |p: [f32; 2]| if keep_ge { p[axis] >= val } else { p[axis] <= val };
        let cut = |a: [f32; 2], b: [f32; 2]| -> [f32; 2] {
            let t = (val - a[axis]) / (b[axis] - a[axis]);
            let mut r = [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])];
            r[axis] = val;
            r
        };
        let mut next = Vec::with_capacity(poly.len() + 4);
        for i in 0..poly.len() {
            let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
            match (ok(a), ok(b)) {
                (true, true) => next.push(b),
                (true, false) => next.push(cut(a, b)),
                (false, true) => {
                    next.push(cut(a, b));
                    next.push(b);
                }
                (false, false) => {}
            }
        }
        poly = next;
    }
    poly
}

/// True when every point is inside the box.
pub fn all_inside(pts: &[[f32; 2]], bx: Box4) -> bool {
    pts.iter().all(|p| inside(*p, bx))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pi_labels() {
        assert_eq!(pi_label(-2.0 * PI), "−2π");
        assert_eq!(pi_label(-1.5 * PI), "−3π/2");
        assert_eq!(pi_label(PI / 2.0), "π/2");
        assert_eq!(pi_label(PI), "π");
        assert_eq!(pi_label(0.0), "0");
    }

    #[test]
    fn auto_mode() {
        assert_eq!(mode(None, [-2.0 * PI, 2.0 * PI, 1.0]), TickMode::Pi);
        assert_eq!(mode(None, [-5.0, 5.0, 1.0]), TickMode::Decimal);
        assert_eq!(mode(Some("decimal"), [-2.0 * PI, 2.0 * PI, 1.0]), TickMode::Decimal);
        let t = ticks([-2.0 * PI, 2.0 * PI, 1.0], TickMode::Pi);
        assert_eq!(t.len(), 9);
    }

    #[test]
    fn clipping() {
        let bx = [0.0, 0.0, 10.0, 10.0];
        let l = clip_polyline(&[[-5.0, 5.0], [15.0, 5.0]], bx);
        assert_eq!(l, vec![vec![[0.0, 5.0], [10.0, 5.0]]]);
        let p = clip_polygon(&[[-5.0, -5.0], [15.0, -5.0], [15.0, 15.0], [-5.0, 15.0]], bx);
        assert_eq!(p.len(), 4);
        assert!(all_inside(&p, bx));
    }
}
