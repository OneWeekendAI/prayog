//! Pure maths for `phys_field`: electric field and potential of point charges (SI), the magnetic field of poles
//! (bar-magnet ends) and long straight wires, and an RK4 field-line tracer. No scene access. Positions are in
//! metres, charges in coulombs, currents in amperes.

/// Coulomb constant, N m^2 / C^2.
pub const K: f64 = 8.99e9;
/// mu0 / (4 pi), T m / A (magnetic pole strengths are in A m).
pub const MU0_4PI: f64 = 1.0e-7;

/// A point charge (or magnetic pole) at `(x, y)` metres with signed strength `q`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Charge {
    pub x: f64,
    pub y: f64,
    pub q: f64,
}

/// A long straight wire along z through `(x, y)`; `i` > 0 points out of the screen (B circles anticlockwise).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wire {
    pub x: f64,
    pub y: f64,
    pub i: f64,
}

/// Field of inverse-square sources with coupling `k`: `sum k q r_hat / r^2`.
pub fn field_of(poles: &[Charge], k: f64, p: [f64; 2]) -> [f64; 2] {
    let mut f = [0.0, 0.0];
    for c in poles {
        let (dx, dy) = (p[0] - c.x, p[1] - c.y);
        let r2 = dx * dx + dy * dy;
        if r2 <= 0.0 {
            continue;
        }
        let r = r2.sqrt();
        let s = k * c.q / (r2 * r);
        f[0] += s * dx;
        f[1] += s * dy;
    }
    f
}

/// Electric field (N/C) at `p` of point charges, `E = sum k q / r^2` along the line from each charge.
pub fn e_at(charges: &[Charge], p: [f64; 2]) -> [f64; 2] {
    field_of(charges, K, p)
}

/// Electric potential (V) at `p`: `V = sum k q / r` (zero at infinity). A point exactly on a charge is skipped.
pub fn v_at(charges: &[Charge], p: [f64; 2]) -> f64 {
    charges
        .iter()
        .map(|c| {
            let r = (p[0] - c.x).hypot(p[1] - c.y);
            if r > 0.0 {
                K * c.q / r
            } else {
                0.0
            }
        })
        .sum()
}

/// Magnetic field (T) at `p` of poles (pole-pair model of a bar magnet) and long wires:
/// poles `mu0/(4 pi) g / r^2`, wires `mu0 I / (2 pi r)` along the anticlockwise tangent for `i` > 0.
pub fn b_at(poles: &[Charge], wires: &[Wire], p: [f64; 2]) -> [f64; 2] {
    let mut b = field_of(poles, MU0_4PI, p);
    for w in wires {
        let (dx, dy) = (p[0] - w.x, p[1] - w.y);
        let r2 = dx * dx + dy * dy;
        if r2 <= 0.0 {
            continue;
        }
        let s = 2.0 * MU0_4PI * w.i / r2;
        b[0] += -s * dy;
        b[1] += s * dx;
    }
    b
}

/// Length of a 2D vector.
pub fn mag(v: [f64; 2]) -> f64 {
    v[0].hypot(v[1])
}

/// Trace a field line from `start` with RK4 on the unit field direction (`sign` = +1 along the field, -1 against it)
/// with arc-length step `ds`. Stops after `max_steps`, when the point leaves `bounds = [x0, y0, x1, y1]` (the last
/// point is clipped to the edge), within `stop_r` of any `sinks` point (that point is appended), or, when
/// `close_loops`, on coming back to the start (the start is appended).
#[allow(clippy::too_many_arguments)]
pub fn trace_line(dir: &dyn Fn([f64; 2]) -> [f64; 2], start: [f64; 2], sign: f64, ds: f64, max_steps: usize, bounds: [f64; 4], sinks: &[[f64; 2]], stop_r: f64, close_loops: bool) -> Vec<[f64; 2]> {
    let unit = |p: [f64; 2]| -> [f64; 2] {
        let f = dir(p);
        let m = mag(f);
        if m > 0.0 && m.is_finite() {
            [sign * f[0] / m, sign * f[1] / m]
        } else {
            [0.0, 0.0]
        }
    };
    let inside = |p: [f64; 2]| p[0] >= bounds[0] && p[0] <= bounds[2] && p[1] >= bounds[1] && p[1] <= bounds[3];
    let mut pts = vec![start];
    let mut p = start;
    for step in 0..max_steps {
        let k1 = unit(p);
        let k2 = unit([p[0] + 0.5 * ds * k1[0], p[1] + 0.5 * ds * k1[1]]);
        let k3 = unit([p[0] + 0.5 * ds * k2[0], p[1] + 0.5 * ds * k2[1]]);
        let k4 = unit([p[0] + ds * k3[0], p[1] + ds * k3[1]]);
        let q = [p[0] + ds / 6.0 * (k1[0] + 2.0 * k2[0] + 2.0 * k3[0] + k4[0]), p[1] + ds / 6.0 * (k1[1] + 2.0 * k2[1] + 2.0 * k3[1] + k4[1])];
        if !(q[0].is_finite() && q[1].is_finite()) {
            break;
        }
        if !inside(q) {
            // clip the step to the boundary
            let mut t = 1.0f64;
            for (a, lo, hi) in [(0usize, bounds[0], bounds[2]), (1, bounds[1], bounds[3])] {
                let d = q[a] - p[a];
                if q[a] < lo && d != 0.0 {
                    t = t.min((lo - p[a]) / d);
                }
                if q[a] > hi && d != 0.0 {
                    t = t.min((hi - p[a]) / d);
                }
            }
            pts.push([p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])]);
            break;
        }
        if let Some(s) = sinks.iter().find(|s| (q[0] - s[0]).hypot(q[1] - s[1]) < stop_r) {
            pts.push(*s);
            break;
        }
        pts.push(q);
        p = q;
        if close_loops && step > 8 && (p[0] - start[0]).hypot(p[1] - start[1]) < 0.9 * ds {
            pts.push(start);
            break;
        }
    }
    pts
}

/// Polyline length.
pub fn path_len(pts: &[[f64; 2]]) -> f64 {
    pts.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum()
}

/// Point at arc length `s` along a polyline, and the unit direction there.
pub fn point_at(pts: &[[f64; 2]], s: f64) -> ([f64; 2], [f64; 2]) {
    let mut acc = 0.0;
    for w in pts.windows(2) {
        let l = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        if l > 0.0 && acc + l >= s {
            let u = (s - acc) / l;
            return ([w[0][0] + u * (w[1][0] - w[0][0]), w[0][1] + u * (w[1][1] - w[0][1])], [(w[1][0] - w[0][0]) / l, (w[1][1] - w[0][1]) / l]);
        }
        acc += l;
    }
    (pts[pts.len() - 1], [1.0, 0.0])
}
