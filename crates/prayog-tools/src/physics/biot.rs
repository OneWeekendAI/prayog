//! Magnetostatics for `phys_biot`: the Biot-Savart law for a current element, the long straight wire, the circular loop (on the
//! axis and at the centre), the solenoid and the force between parallel wires. Pure functions, SI units; vectors are `[x, y, z]`.
//! The loop lies in the plane x = 0 with its current counterclockwise about +x (so its field on the axis points along +x).
pub use super::emwave::MU0;
use std::f64::consts::{PI, TAU};

pub type V3 = [f64; 3];

pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn len(a: V3) -> f64 {
    dot(a, a).sqrt()
}
pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn scale(a: V3, k: f64) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
pub fn unit(a: V3) -> V3 {
    let l = len(a);
    if l < 1e-300 { [0.0; 3] } else { scale(a, 1.0 / l) }
}

/// Long straight wire: B = mu0 I / (2 pi r), tesla.
pub fn b_wire(i: f64, r: f64) -> f64 {
    MU0 * i / (TAU * r)
}
/// Direction of the field of a wire along +y with current in +y, at `p` (only x and z matter): y_hat x r_hat (right-hand rule).
pub fn wire_dir(p: V3) -> V3 {
    unit(cross([0.0, 1.0, 0.0], [p[0], 0.0, p[2]]))
}
/// Biot-Savart for one current element: dB = mu0 I dl x r / (4 pi |r|^3), `r` from the element to the field point.
pub fn b_element(i: f64, dl: V3, r: V3) -> V3 {
    let d = len(r);
    scale(cross(dl, r), MU0 * i / (4.0 * PI * d * d * d))
}
/// B on the axis of a loop of `n` turns, radius `rad`, at distance `x` from its plane.
pub fn b_loop_axis(i: f64, rad: f64, x: f64, n: f64) -> f64 {
    MU0 * n * i * rad * rad / (2.0 * (rad * rad + x * x).powf(1.5))
}
/// B at the centre of a loop of `n` turns: mu0 N I / (2 R).
pub fn b_loop_centre(i: f64, rad: f64, n: f64) -> f64 {
    MU0 * n * i / (2.0 * rad)
}
/// Field of a single circular loop (plane x = 0, current counterclockwise about +x) at `p`, summing `segs` current elements.
pub fn b_loop_numeric(i: f64, rad: f64, segs: usize, p: V3) -> V3 {
    let mut b = [0.0; 3];
    for k in 0..segs {
        let ph = TAU * (k as f64 + 0.5) / segs as f64;
        let pos = [0.0, rad * ph.cos(), rad * ph.sin()];
        let dl = scale([0.0, -ph.sin(), ph.cos()], rad * TAU / segs as f64);
        let db = b_element(i, dl, sub(p, pos));
        b = [b[0] + db[0], b[1] + db[1], b[2] + db[2]];
    }
    b
}
/// Inside a long solenoid: B = mu0 n I.
pub fn b_solenoid_inside(n: f64, i: f64) -> f64 {
    MU0 * n * i
}
/// On the axis of a finite solenoid (length `len`, radius `rad`, `n` turns per metre) at `x` from its centre.
pub fn b_solenoid_axis(n: f64, i: f64, len: f64, rad: f64, x: f64) -> f64 {
    let (a, b) = (x + len / 2.0, x - len / 2.0);
    0.5 * MU0 * n * i * (a / a.hypot(rad) - b / b.hypot(rad))
}
/// Force per unit length between two long parallel wires a distance `d` apart: mu0 I1 I2 / (2 pi d), newtons per metre
/// (positive = attraction for currents in the same direction).
pub fn force_per_length(i1: f64, i2: f64, d: f64) -> f64 {
    MU0 * i1 * i2 / (TAU * d)
}
/// Trace a field line of the single loop in the plane z = 0, from `(x0, y0)` along the field (`dir` = 1) or against it (-1),
/// with step `ds`, until it leaves |x| <= `xmax`, |y| <= `ymax` or after `max_steps`. Midpoint (RK2) steps on the unit field.
#[allow(clippy::too_many_arguments)]
pub fn trace_loop_line(i: f64, rad: f64, x0: f64, y0: f64, dir: f64, ds: f64, xmax: f64, ymax: f64, max_steps: usize) -> Vec<(f64, f64)> {
    let u = |x: f64, y: f64| -> (f64, f64) {
        let b = b_loop_numeric(i, rad, 72, [x, y, 0.0]);
        let l = b[0].hypot(b[1]).max(1e-300);
        (dir * b[0] / l, dir * b[1] / l)
    };
    let mut pts = vec![(x0, y0)];
    let (mut x, mut y) = (x0, y0);
    for _ in 0..max_steps {
        let k1 = u(x, y);
        let k2 = u(x + 0.5 * ds * k1.0, y + 0.5 * ds * k1.1);
        x += ds * k2.0;
        y += ds * k2.1;
        pts.push((x, y));
        if x.abs() > xmax || y.abs() > ymax {
            break;
        }
    }
    pts
}
