//! Pure maths for `phys_work`: work, kinetic energy and power. SI units.
//! Work-energy theorem: `W_net = KE = m v^2 / 2`, so `v = sqrt(2 W / m)`. Constant force: `W = F d cos(phi)`; spring force `F = k x`:
//! `W = k x^2 / 2`. From rest under a constant force `F`: `v = F t / m`, `P = F v = F^2 t / m`, `P_avg = W / t = F^2 t / (2 m)`.
//! Constant power `P`: `W = P t`, `v = sqrt(2 P t / m)`.

pub const G: f64 = 9.81;

/// Work of a constant force `f` over a displacement `d`, the force at `phi_deg` degrees to the displacement.
pub fn work_const(f: f64, d: f64, phi_deg: f64) -> f64 {
    f * d * phi_deg.to_radians().cos()
}

/// Work of the spring force `k x` from 0 to `x`.
pub fn work_spring(k: f64, x: f64) -> f64 {
    0.5 * k * x * x
}

/// Speed from the net work done on a body of mass `m` starting at rest.
pub fn speed_from_work(w: f64, m: f64) -> f64 {
    (2.0 * w.max(0.0) / m).sqrt()
}

pub fn ke(m: f64, v: f64) -> f64 {
    0.5 * m * v * v
}

/// Speed after `t` from rest under a constant force.
pub fn v_const_force(f: f64, m: f64, t: f64) -> f64 {
    f * t / m
}

/// Instantaneous power `F v = F^2 t / m` of a constant force from rest.
pub fn p_inst_const_force(f: f64, m: f64, t: f64) -> f64 {
    f * f * t / m
}

/// Average power `W / t = F^2 t / (2 m)` of a constant force from rest.
pub fn p_avg_const_force(f: f64, m: f64, t: f64) -> f64 {
    f * f * t / (2.0 * m)
}

/// Speed after `t` from rest under constant power `p`.
pub fn v_const_power(p: f64, m: f64, t: f64) -> f64 {
    (2.0 * p * t / m).sqrt()
}

/// Distance after `t` from rest under constant power: the integral of `sqrt(2 P t / m)`.
pub fn x_const_power(p: f64, m: f64, t: f64) -> f64 {
    (2.0 * p / m).sqrt() * (2.0 / 3.0) * t * t.sqrt()
}

/// Simpson's rule for `f` on `[a, b]` with `n` (made even) panels.
pub fn simpson(f: &dyn Fn(f64) -> f64, a: f64, b: f64, n: usize) -> f64 {
    let n = n.max(2).div_ceil(2) * 2;
    let h = (b - a) / n as f64;
    let mut s = f(a) + f(b);
    for i in 1..n {
        s += f(a + h * i as f64) * if i % 2 == 1 { 4.0 } else { 2.0 };
    }
    s * h / 3.0
}

/// One row of the motion table of a block pushed by `F(x)` against a constant friction force `fr`.
#[derive(Debug, Clone, Copy)]
pub struct Row {
    pub x: f64,
    /// Work of the applied force, from 0 to x.
    pub w: f64,
    /// Kinetic energy `W - fr x`.
    pub ke: f64,
    pub v: f64,
    pub t: f64,
}

/// Motion table at `n + 1` evenly spaced `x` from 0 to `x_end`, the block starting at rest. `t` uses the mean speed of each step.
pub fn table(f: &dyn Fn(f64) -> f64, fr: f64, m: f64, x_end: f64, n: usize) -> Vec<Row> {
    let h = x_end / n as f64;
    let mut rows = vec![Row { x: 0.0, w: 0.0, ke: 0.0, v: 0.0, t: 0.0 }];
    for i in 1..=n {
        let (x0, x1) = ((i - 1) as f64 * h, i as f64 * h);
        let p = rows[i - 1];
        let w = p.w + simpson(f, x0, x1, 8);
        let k = w - fr * x1;
        let v = speed_from_work(k, m);
        let dt = if p.v + v > 0.0 { 2.0 * h / (p.v + v) } else { 0.0 };
        rows.push(Row { x: x1, w, ke: k.max(0.0), v, t: p.t + dt });
    }
    rows
}

/// First `x` in `(0, x_end]` where the kinetic energy has fallen back to zero (the block stops), if any.
pub fn stop_x(f: &dyn Fn(f64) -> f64, fr: f64, x_end: f64) -> Option<f64> {
    let n = 400;
    let h = x_end / n as f64;
    let (mut w, mut prev) = (0.0, 0.0);
    for i in 1..=n {
        w += simpson(f, (i - 1) as f64 * h, i as f64 * h, 2);
        let k = w - fr * i as f64 * h;
        if k <= 1e-12 && i > 1 {
            let x0 = (i - 1) as f64 * h;
            return Some(if prev > 0.0 { x0 + h * prev / (prev - k) } else { x0 });
        }
        prev = k;
    }
    None
}
