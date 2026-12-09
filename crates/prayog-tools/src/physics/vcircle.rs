//! Pure maths for `phys_vcircle`: a mass `m` on a massless string of length `R` in a vertical circle. SI units.
//! `theta` is measured from the bottom. Energy: `v^2 = v_b^2 - 2 g R (1 - cos theta)`; tension `T = m v^2 / R + m g cos theta`.
//! Complete loop needs `v_b >= sqrt(5 g R)` (`v_top >= sqrt(g R)`); `v_b <= sqrt(2 g R)` only swings (pendulum);
//! in between the string goes slack at `cos theta = (2 - v_b^2 / (g R)) / 3` and the mass flies as a projectile.

pub const G: f64 = 9.81;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Regime {
    Loop,
    Slack,
    Pendulum,
}

/// Speed squared at angle `th` (rad from the bottom), by energy conservation.
pub fn v2(vb: f64, g: f64, r: f64, th: f64) -> f64 {
    vb * vb - 2.0 * g * r * (1.0 - th.cos())
}

/// String tension (N) at angle `th` while the string is taut.
pub fn tension(m: f64, vb: f64, g: f64, r: f64, th: f64) -> f64 {
    m * v2(vb, g, r, th) / r + m * g * th.cos()
}

pub fn t_bottom(m: f64, vb: f64, g: f64, r: f64) -> f64 {
    m * vb * vb / r + m * g
}

/// Tension at the top for the speed `vt` there (negative means the string cannot be taut: the mass never gets there).
pub fn t_top(m: f64, vt: f64, g: f64, r: f64) -> f64 {
    m * vt * vt / r - m * g
}

/// Speed squared at the top: `v_b^2 - 4 g R` (negative: the top is not reached).
pub fn v_top2(vb: f64, g: f64, r: f64) -> f64 {
    vb * vb - 4.0 * g * r
}

pub fn vb_from_vtop(vt: f64, g: f64, r: f64) -> f64 {
    (vt * vt + 4.0 * g * r).sqrt()
}

pub fn v_top_min(g: f64, r: f64) -> f64 {
    (g * r).sqrt()
}

pub fn v_bottom_min(g: f64, r: f64) -> f64 {
    (5.0 * g * r).sqrt()
}

pub fn regime(vb: f64, g: f64, r: f64) -> Regime {
    if vb >= v_bottom_min(g, r) * (1.0 - 1e-12) {
        Regime::Loop
    } else if vb <= (2.0 * g * r).sqrt() * (1.0 + 1e-12) {
        Regime::Pendulum
    } else {
        Regime::Slack
    }
}

/// Angle (rad, from the bottom) where T = 0 in the slack regime.
pub fn slack_angle(vb: f64, g: f64, r: f64) -> f64 {
    ((2.0 - vb * vb / (g * r)) / 3.0).clamp(-1.0, 1.0).acos()
}

/// Largest swing angle (rad) of the pendulum regime.
pub fn pendulum_amplitude(vb: f64, g: f64, r: f64) -> f64 {
    (1.0 - vb * vb / (2.0 * g * r)).clamp(-1.0, 1.0).acos()
}

fn deriv(g: f64, r: f64, th: f64, w: f64) -> (f64, f64) {
    (w, -(g / r) * th.sin())
}

fn rk4(g: f64, r: f64, th: f64, w: f64, h: f64) -> (f64, f64) {
    let (k1a, k1b) = deriv(g, r, th, w);
    let (k2a, k2b) = deriv(g, r, th + 0.5 * h * k1a, w + 0.5 * h * k1b);
    let (k3a, k3b) = deriv(g, r, th + 0.5 * h * k2a, w + 0.5 * h * k2b);
    let (k4a, k4b) = deriv(g, r, th + h * k3a, w + h * k3b);
    (th + h / 6.0 * (k1a + 2.0 * k2a + 2.0 * k3a + k4a), w + h / 6.0 * (k1b + 2.0 * k2b + 2.0 * k3b + k4b))
}

/// Integrate `theta'' = -(g/R) sin theta` (RK4) from the bottom with `omega = v_b / R` until the motion's natural end:
/// loop: theta = 2 pi; slack: theta = slack angle; pendulum: back at the bottom after one full period.
/// Returns `n + 1` samples `(t, theta)` at equal times, from t = 0 to the end time.
pub fn table(vb: f64, g: f64, r: f64, n: usize) -> Vec<(f64, f64)> {
    let reg = regime(vb, g, r);
    let target = match reg {
        Regime::Loop => 2.0 * std::f64::consts::PI,
        Regime::Slack => slack_angle(vb, g, r),
        Regime::Pendulum => 0.0,
    };
    // fine fixed-step pass to find the end time
    let h = 1e-4 * (r / g).sqrt();
    let (mut th, mut w, mut t) = (0.0_f64, vb / r, 0.0_f64);
    let mut fine = vec![(0.0, 0.0)];
    let mut left_zero = false;
    for _ in 0..20_000_000 {
        let (nth, nw) = rk4(g, r, th, w, h);
        let done = match reg {
            Regime::Loop | Regime::Slack => nth >= target,
            Regime::Pendulum => {
                if nth.abs() > 1e-9 {
                    left_zero = true;
                }
                left_zero && th > 0.0 && nth <= 0.0 && w < 0.0
            }
        };
        if done {
            // linear interpolation of the crossing time
            let f = if reg == Regime::Pendulum { th / (th - nth) } else { (target - th) / (nth - th) };
            fine.push((t + f * h, target));
            break;
        }
        th = nth;
        w = nw;
        t += h;
        fine.push((t, th));
    }
    let t_end = fine.last().map(|p| p.0).unwrap_or(0.0);
    let mut out = Vec::with_capacity(n + 1);
    let mut j = 0;
    for i in 0..=n {
        let ti = t_end * i as f64 / n as f64;
        while j + 1 < fine.len() - 1 && fine[j + 1].0 < ti {
            j += 1;
        }
        let (a, b) = (fine[j], fine[(j + 1).min(fine.len() - 1)]);
        let f = if b.0 > a.0 { ((ti - a.0) / (b.0 - a.0)).clamp(0.0, 1.0) } else { 0.0 };
        out.push((ti, a.1 + f * (b.1 - a.1)));
    }
    out
}

/// Projectile after the string goes slack: position (metres, pivot at the origin, y up) and velocity at the slack angle.
pub fn release_state(vb: f64, g: f64, r: f64) -> ((f64, f64), (f64, f64)) {
    let th = slack_angle(vb, g, r);
    let v = v2(vb, g, r, th).max(0.0).sqrt();
    ((r * th.sin(), -r * th.cos()), (v * th.cos(), v * th.sin()))
}

/// Time (s) the free flight takes to fall back to the level `y_stop` (m, pivot at the origin); the flight starts at the slack point.
pub fn flight_time(vb: f64, g: f64, r: f64, y_stop: f64) -> f64 {
    let ((_, y0), (_, vy)) = release_state(vb, g, r);
    // y0 + vy t - g t^2 / 2 = y_stop, the later root
    let disc = vy * vy + 2.0 * g * (y0 - y_stop);
    ((vy + disc.max(0.0).sqrt()) / g).max(0.0)
}
