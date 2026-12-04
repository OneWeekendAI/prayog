//! Pure maths for the `phys_solve` tool: a custom-system solver driven by formula strings, and preset
//! ODE systems with closed-form companions. No scene access; everything is built on `rk4_step`/`integrate`.

use super::integrate;
use prayog_core::expr::Expr;

/// Rows of `(t, state)` as returned by `integrate`.
pub type Trace = Vec<(f64, Vec<f64>)>;

// ---------------------------------------------------------------------------------------------
// Custom system
// ---------------------------------------------------------------------------------------------

/// One body of a custom system (2D motion).
#[derive(Clone, Debug)]
pub struct BodySpec {
    pub id: String,
    pub mass: f64,
    pub pos: [f64; 2],
    pub vel: [f64; 2],
}

/// Force on a body as two formula strings.
#[derive(Clone, Debug)]
pub struct ForceSpec {
    pub body: String,
    pub fx: String,
    pub fy: String,
}

/// Result of a custom solve. State layout per row: `[x, y, vx, vy]` for each body in order.
#[derive(Clone, Debug)]
pub struct CustomSolution {
    pub rows: Trace,
    /// Max relative change of the energy expression over the run, when one was given.
    pub energy_drift: Option<f64>,
}

const RESERVED: [&str; 6] = ["t", "x", "y", "vx", "vy", "m"];

fn body_names(id: &str) -> [String; 4] {
    [format!("{id}_x"), format!("{id}_y"), format!("{id}_vx"), format!("{id}_vy")]
}

fn check_names(expr: &Expr, src: &str, allowed: &[String], what: &str) -> Result<(), String> {
    let mut used = Vec::new();
    expr.free_vars(&mut used);
    for v in used {
        if !allowed.contains(&v) {
            return Err(format!("{what}: unknown name `{v}` in `{src}`. Allowed names: {}", allowed.join(", ")));
        }
    }
    Ok(())
}

/// Integrate a custom system for `sim_time` physical seconds with RK4 step `step`.
pub fn solve_custom(
    bodies: &[BodySpec],
    forces: &[ForceSpec],
    params: &[(String, f64)],
    energy: Option<&str>,
    sim_time: f64,
    step: f64,
) -> Result<CustomSolution, String> {
    if bodies.is_empty() {
        return Err("need at least one body".into());
    }
    if !(sim_time > 0.0 && step > 0.0 && sim_time.is_finite() && step.is_finite()) {
        return Err("sim_time and step must be positive and finite".into());
    }
    let steps = (sim_time / step).ceil();
    if steps > 5.0e6 {
        return Err(format!("{steps} steps is too many (limit 5000000); raise `step` or lower `sim_time`"));
    }
    for (i, b) in bodies.iter().enumerate() {
        if !(b.mass > 0.0 && b.mass.is_finite()) {
            return Err(format!("body `{}`: mass must be positive", b.id));
        }
        if bodies[..i].iter().any(|o| o.id == b.id) {
            return Err(format!("duplicate body id `{}`", b.id));
        }
    }
    for (p, _) in params {
        if RESERVED.contains(&p.as_str()) {
            return Err(format!("param `{p}` clashes with a reserved name ({})", RESERVED.join(", ")));
        }
    }
    let mut allowed: Vec<String> = RESERVED.iter().map(|s| s.to_string()).collect();
    allowed.extend(params.iter().map(|(p, _)| p.clone()));
    for b in bodies {
        allowed.extend(body_names(&b.id));
    }
    // Compile forces: per body index, (fx, fy).
    let mut compiled: Vec<Option<(Expr, Expr)>> = vec![None; bodies.len()];
    for f in forces {
        let i = bodies
            .iter()
            .position(|b| b.id == f.body)
            .ok_or_else(|| format!("force names unknown body `{}`", f.body))?;
        if compiled[i].is_some() {
            return Err(format!("two force entries for body `{}`", f.body));
        }
        let fx = Expr::parse(&f.fx).map_err(|e| format!("force fx of `{}`: {e}", f.body))?;
        let fy = Expr::parse(&f.fy).map_err(|e| format!("force fy of `{}`: {e}", f.body))?;
        check_names(&fx, &f.fx, &allowed, &format!("force fx of `{}`", f.body))?;
        check_names(&fy, &f.fy, &allowed, &format!("force fy of `{}`", f.body))?;
        compiled[i] = Some((fx, fy));
    }
    let names: Vec<[String; 4]> = bodies.iter().map(|b| body_names(&b.id)).collect();
    let n = bodies.len();
    let energy_expr = match energy {
        Some(src) => {
            let e = Expr::parse(src).map_err(|e| format!("energy: {e}"))?;
            let mut al: Vec<String> = vec!["t".into()];
            al.extend(params.iter().map(|(p, _)| p.clone()));
            for (b, nm) in bodies.iter().zip(&names) {
                al.extend(nm.iter().cloned());
                al.push(format!("{}_m", b.id));
            }
            check_names(&e, src, &al, "energy")?;
            Some(e)
        }
        None => None,
    };
    let env = |t: f64, y: &[f64], own: Option<usize>| -> Vec<(&str, f64)> {
        let mut v: Vec<(&str, f64)> = vec![("t", t)];
        v.extend(params.iter().map(|(p, x)| (p.as_str(), *x)));
        for j in 0..n {
            for k in 0..4 {
                v.push((names[j][k].as_str(), y[4 * j + k]));
            }
        }
        if let Some(i) = own {
            // Own-body shorthand last so it wins on lookup (eval searches from the back).
            v.push(("m", bodies[i].mass));
            for (k, s) in ["x", "y", "vx", "vy"].iter().enumerate() {
                v.push((s, y[4 * i + k]));
            }
        }
        v
    };
    let rhs = |t: f64, y: &[f64]| -> Vec<f64> {
        let mut d = vec![0.0; 4 * n];
        for i in 0..n {
            d[4 * i] = y[4 * i + 2];
            d[4 * i + 1] = y[4 * i + 3];
            if let Some((fx, fy)) = &compiled[i] {
                let v = env(t, y, Some(i));
                d[4 * i + 2] = fx.eval(&v).unwrap_or(f64::NAN) / bodies[i].mass;
                d[4 * i + 3] = fy.eval(&v).unwrap_or(f64::NAN) / bodies[i].mass;
            }
        }
        d
    };
    let y0: Vec<f64> = bodies.iter().flat_map(|b| [b.pos[0], b.pos[1], b.vel[0], b.vel[1]]).collect();
    let rows = integrate(&rhs, &y0, 0.0, sim_time, steps as usize);
    if rows.iter().any(|r| r.1.iter().any(|v| !v.is_finite())) {
        return Err("the solution became non-finite (blew up or a formula divided by zero); try a smaller step".into());
    }
    let energy_drift = energy_expr.map(|e| {
        let val = |t: f64, y: &[f64]| -> f64 {
            let mut v = env(t, y, None);
            let ms: Vec<String> = bodies.iter().map(|b| format!("{}_m", b.id)).collect();
            for (s, b) in ms.iter().zip(bodies) {
                v.push((s.as_str(), b.mass));
            }
            e.eval(&v).unwrap_or(f64::NAN)
        };
        let e0 = val(rows[0].0, &rows[0].1);
        let scale = e0.abs().max(1e-12);
        rows.iter().map(|r| (val(r.0, &r.1) - e0).abs() / scale).fold(0.0, f64::max)
    });
    Ok(CustomSolution { rows, energy_drift })
}

// ---------------------------------------------------------------------------------------------
// Springs
// ---------------------------------------------------------------------------------------------

/// Mass on a spring with viscous damping: `m x'' + c x' + k x = F0 cos(w t)` (F0 = 0 when undriven).
#[derive(Clone, Debug)]
pub struct SpringParams {
    pub m: f64,
    pub k: f64,
    pub c: f64,
    pub x0: f64,
    pub v0: f64,
    pub f0: f64,
    pub w: f64,
}

impl Default for SpringParams {
    fn default() -> Self {
        SpringParams { m: 1.0, k: 4.0, c: 0.2, x0: 1.0, v0: 0.0, f0: 0.0, w: 1.0 }
    }
}

impl SpringParams {
    /// Defaults for the driven preset: unit drive at `w = 1.5`, starting at rest.
    pub fn driven_default() -> Self {
        SpringParams { x0: 0.0, f0: 1.0, w: 1.5, ..Self::default() }
    }
    pub fn omega0(&self) -> f64 {
        (self.k / self.m).sqrt()
    }
    pub fn zeta(&self) -> f64 {
        self.c / (2.0 * (self.k * self.m).sqrt())
    }
    /// Damped angular frequency (0 when over-damped).
    pub fn omega_d(&self) -> f64 {
        let z = self.zeta();
        if z < 1.0 { self.omega0() * (1.0 - z * z).sqrt() } else { 0.0 }
    }
    /// Amplitude decay rate `zeta * omega0` (= c / 2m).
    pub fn decay_rate(&self) -> f64 {
        self.zeta() * self.omega0()
    }
    pub fn quality(&self) -> f64 {
        if self.c > 0.0 { 1.0 / (2.0 * self.zeta()) } else { f64::INFINITY }
    }
    /// Closed-form steady amplitude `F0 / sqrt((k - m w^2)^2 + (c w)^2)` at drive frequency `w`.
    pub fn steady_amplitude_at(&self, w: f64) -> f64 {
        self.f0 / ((self.k - self.m * w * w).powi(2) + (self.c * w).powi(2)).sqrt()
    }
    pub fn steady_amplitude(&self) -> f64 {
        self.steady_amplitude_at(self.w)
    }
    /// Drive frequency of maximum displacement amplitude, `w0 sqrt(1 - 2 zeta^2)`; None if there is no peak.
    pub fn resonance_freq(&self) -> Option<f64> {
        let z2 = 2.0 * self.zeta().powi(2);
        if z2 < 1.0 { Some(self.omega0() * (1.0 - z2).sqrt()) } else { None }
    }
}

fn spring_rhs(p: &SpringParams) -> impl Fn(f64, &[f64]) -> Vec<f64> + '_ {
    move |t, y| vec![y[1], (p.f0 * (p.w * t).cos() - p.c * y[1] - p.k * y[0]) / p.m]
}

/// Free damped spring. Rows are `(t, [x, v])`.
pub fn damped_spring(p: &SpringParams, sim_time: f64, step: f64) -> Trace {
    let steps = (sim_time / step).ceil() as usize;
    integrate(&spring_rhs(p), &[p.x0, p.v0], 0.0, sim_time, steps)
}

/// Result of a driven-spring run.
#[derive(Clone, Debug)]
pub struct DrivenResult {
    pub rows: Trace,
    pub omega0: f64,
    pub zeta: f64,
    pub q: f64,
    pub resonance_freq: Option<f64>,
    pub steady_closed: f64,
    pub steady_measured: f64,
}

/// Amplitude after the transient has died (e^-15) measured as the max |x| over the final 3 drive periods.
pub fn measure_steady_amplitude(p: &SpringParams, w: f64) -> f64 {
    let q = SpringParams { w, x0: 0.0, v0: 0.0, ..p.clone() };
    let period = std::f64::consts::TAU / w;
    let transient = if q.decay_rate() > 0.0 { 15.0 / q.decay_rate() } else { 50.0 * period };
    let window = 3.0 * period;
    let total = transient + window;
    let h = (period / 400.0).min(0.01 * std::f64::consts::TAU / q.omega0());
    let rows = integrate(&spring_rhs(&q), &[0.0, 0.0], 0.0, total, (total / h).ceil() as usize);
    rows.iter().filter(|r| r.0 >= transient).map(|r| r.1[0].abs()).fold(0.0, f64::max)
}

/// Driven spring over `sim_time` plus closed-form and measured steady amplitudes.
pub fn driven_spring(p: &SpringParams, sim_time: f64, step: f64) -> DrivenResult {
    let steps = (sim_time / step).ceil() as usize;
    let rows = integrate(&spring_rhs(p), &[p.x0, p.v0], 0.0, sim_time, steps);
    DrivenResult {
        rows,
        omega0: p.omega0(),
        zeta: p.zeta(),
        q: p.quality(),
        resonance_freq: p.resonance_freq(),
        steady_closed: p.steady_amplitude(),
        steady_measured: measure_steady_amplitude(p, p.w),
    }
}

/// `(w, measured steady amplitude)` for each drive frequency.
pub fn response_curve(p: &SpringParams, freqs: &[f64]) -> Vec<(f64, f64)> {
    freqs.iter().map(|&w| (w, measure_steady_amplitude(p, w))).collect()
}

// ---------------------------------------------------------------------------------------------
// Double pendulum
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct DoublePendulumParams {
    pub l1: f64,
    pub l2: f64,
    pub m1: f64,
    pub m2: f64,
    pub g: f64,
    /// Release angles from the downward vertical, radians.
    pub th1: f64,
    pub th2: f64,
}

impl Default for DoublePendulumParams {
    fn default() -> Self {
        DoublePendulumParams { l1: 1.0, l2: 1.0, m1: 1.0, m2: 1.0, g: 9.81, th1: 2.0, th2: 2.0 }
    }
}

impl DoublePendulumParams {
    /// Total energy for state `[th1, th2, w1, w2]` (potential zero at the pivot).
    pub fn energy(&self, s: &[f64]) -> f64 {
        let (a, b, w1, w2) = (s[0], s[1], s[2], s[3]);
        let kin = 0.5 * (self.m1 + self.m2) * self.l1 * self.l1 * w1 * w1
            + 0.5 * self.m2 * self.l2 * self.l2 * w2 * w2
            + self.m2 * self.l1 * self.l2 * w1 * w2 * (a - b).cos();
        let pot = -(self.m1 + self.m2) * self.g * self.l1 * a.cos() - self.m2 * self.g * self.l2 * b.cos();
        kin + pot
    }
}

/// Double pendulum, rows `(t, [th1, th2, w1, w2])`, and the max relative energy drift.
pub fn double_pendulum(p: &DoublePendulumParams, sim_time: f64, step: f64) -> (Trace, f64) {
    let rhs = |_t: f64, s: &[f64]| -> Vec<f64> {
        let (a, b, w1, w2) = (s[0], s[1], s[2], s[3]);
        let d = a - b;
        let den = 2.0 * p.m1 + p.m2 - p.m2 * (2.0 * d).cos();
        let a1 = (-p.g * (2.0 * p.m1 + p.m2) * a.sin()
            - p.m2 * p.g * (a - 2.0 * b).sin()
            - 2.0 * d.sin() * p.m2 * (w2 * w2 * p.l2 + w1 * w1 * p.l1 * d.cos()))
            / (p.l1 * den);
        let a2 = (2.0 * d.sin()
            * (w1 * w1 * p.l1 * (p.m1 + p.m2) + p.g * (p.m1 + p.m2) * a.cos() + w2 * w2 * p.l2 * p.m2 * d.cos()))
            / (p.l2 * den);
        vec![w1, w2, a1, a2]
    };
    let steps = (sim_time / step).ceil() as usize;
    let rows = integrate(&rhs, &[p.th1, p.th2, 0.0, 0.0], 0.0, sim_time, steps);
    let e0 = p.energy(&rows[0].1);
    let drift = rows.iter().map(|r| (p.energy(&r.1) - e0).abs()).fold(0.0, f64::max) / e0.abs().max(1e-12);
    (rows, drift)
}

// ---------------------------------------------------------------------------------------------
// Coupled masses
// ---------------------------------------------------------------------------------------------

/// wall - k1 - m1 - k2 - m2 - k3 - wall, with viscous damping `c` on each mass.
#[derive(Clone, Debug)]
pub struct CoupledParams {
    pub m1: f64,
    pub m2: f64,
    pub k1: f64,
    pub k2: f64,
    pub k3: f64,
    pub c: f64,
    pub x1: f64,
    pub x2: f64,
    pub v1: f64,
    pub v2: f64,
}

impl Default for CoupledParams {
    fn default() -> Self {
        CoupledParams { m1: 1.0, m2: 1.0, k1: 4.0, k2: 1.0, k3: 4.0, c: 0.0, x1: 1.0, x2: 0.0, v1: 0.0, v2: 0.0 }
    }
}

impl CoupledParams {
    /// Normal-mode angular frequencies `(low, high)` of the undamped system (eigenvalues of M^-1 K).
    pub fn mode_freqs(&self) -> (f64, f64) {
        let (a, b) = ((self.k1 + self.k2) / self.m1, -self.k2 / self.m1);
        let (c, d) = (-self.k2 / self.m2, (self.k2 + self.k3) / self.m2);
        let half_tr = 0.5 * (a + d);
        let disc = (half_tr * half_tr - (a * d - b * c)).max(0.0).sqrt();
        ((half_tr - disc).max(0.0).sqrt(), (half_tr + disc).sqrt())
    }
}

/// Coupled masses, rows `(t, [x1, x2, v1, v2])`.
pub fn coupled_masses(p: &CoupledParams, sim_time: f64, step: f64) -> Trace {
    let rhs = |_t: f64, s: &[f64]| -> Vec<f64> {
        let a1 = (-p.k1 * s[0] - p.k2 * (s[0] - s[1]) - p.c * s[2]) / p.m1;
        let a2 = (-p.k3 * s[1] - p.k2 * (s[1] - s[0]) - p.c * s[3]) / p.m2;
        vec![s[2], s[3], a1, a2]
    };
    let steps = (sim_time / step).ceil() as usize;
    integrate(&rhs, &[p.x1, p.x2, p.v1, p.v2], 0.0, sim_time, steps)
}

// ---------------------------------------------------------------------------------------------
// Drag projectile
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DragModel {
    None,
    /// Force `-c v`.
    Linear,
    /// Force `-c |v| v`.
    Quadratic,
}

#[derive(Clone, Debug)]
pub struct ProjectileParams {
    pub v0: f64,
    pub angle_deg: f64,
    pub g: f64,
    pub m: f64,
    pub c: f64,
    pub model: DragModel,
}

impl Default for ProjectileParams {
    fn default() -> Self {
        ProjectileParams { v0: 30.0, angle_deg: 45.0, g: 9.81, m: 1.0, c: 0.02, model: DragModel::Quadratic }
    }
}

#[derive(Clone, Debug)]
pub struct ProjectileResult {
    /// Rows `(t, [x, y, vx, vy])` up to landing (last row is the interpolated landing point).
    pub rows: Trace,
    pub range: f64,
    pub peak_height: f64,
    pub flight_time: f64,
}

impl ProjectileParams {
    /// Vacuum closed form `(range, peak height, flight time)`.
    pub fn vacuum(&self) -> (f64, f64, f64) {
        let a = self.angle_deg.to_radians();
        let (vx, vy) = (self.v0 * a.cos(), self.v0 * a.sin());
        (2.0 * vx * vy / self.g, vy * vy / (2.0 * self.g), 2.0 * vy / self.g)
    }
}

/// Launch from the origin until the ground (y = 0) is reached again, with step `step`.
pub fn drag_projectile(p: &ProjectileParams, step: f64) -> ProjectileResult {
    let a = p.angle_deg.to_radians();
    let rhs = |_t: f64, s: &[f64]| -> Vec<f64> {
        let sp = (s[2] * s[2] + s[3] * s[3]).sqrt();
        let k = match p.model {
            DragModel::None => 0.0,
            DragModel::Linear => p.c / p.m,
            DragModel::Quadratic => p.c * sp / p.m,
        };
        vec![s[2], s[3], -k * s[2], -p.g - k * s[3]]
    };
    let mut y = vec![0.0, 0.0, p.v0 * a.cos(), p.v0 * a.sin()];
    let mut rows: Trace = vec![(0.0, y.clone())];
    let mut peak = 0.0f64;
    // Drag only shortens the flight, so the vacuum time bounds it; the cap guards odd inputs.
    let cap = (2.0 * p.v0.abs() / p.g.max(1e-9) * 1.05 / step).ceil() as usize + 10;
    for i in 0..cap {
        let t = i as f64 * step;
        let next = super::rk4_step(&rhs, t, &y, step);
        if next[1] <= 0.0 && y[1] > 0.0 || (i > 0 && next[1] <= 0.0) {
            let u = if y[1] != next[1] { y[1] / (y[1] - next[1]) } else { 1.0 };
            let land: Vec<f64> = y.iter().zip(&next).map(|(a, b)| a + (b - a) * u).collect();
            let tl = t + u * step;
            rows.push((tl, land.clone()));
            return ProjectileResult { rows, range: land[0], peak_height: peak, flight_time: tl };
        }
        y = next;
        peak = peak.max(y[1]);
        rows.push((t + step, y.clone()));
    }
    let (t, last) = rows.last().cloned().unwrap_or((0.0, y));
    ProjectileResult { rows, range: last[0], peak_height: peak, flight_time: t }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::upward_zero_crossings;
    use std::f64::consts::{PI, TAU};

    #[test]
    fn damped_decay_envelope_matches_closed_form() {
        let p = SpringParams { m: 1.0, k: 25.0, c: 0.8, x0: 1.0, v0: 0.0, ..Default::default() };
        let tr = damped_spring(&p, 10.0, 0.001);
        let td = TAU / p.omega_d();
        // Successive positive peaks one damped period apart: ratio is exp(-zeta*w0*Td).
        let xs: Vec<(f64, f64)> = tr.iter().map(|r| (r.0, r.1[0])).collect();
        let peaks: Vec<(f64, f64)> =
            xs.windows(3).filter(|w| w[1].1 > w[0].1 && w[1].1 >= w[2].1 && w[1].1 > 0.0).map(|w| w[1]).collect();
        assert!(peaks.len() >= 3, "{peaks:?}");
        for w in peaks.windows(2) {
            assert!((w[1].0 - w[0].0 - td).abs() < 0.01, "period {}", w[1].0 - w[0].0);
            let ratio = w[1].1 / w[0].1;
            let want = (-p.zeta() * p.omega0() * td).exp();
            assert!((ratio / want - 1.0).abs() < 0.01, "ratio {ratio} want {want}");
        }
    }

    #[test]
    fn driven_resonance_peak_and_amplitudes_match_closed_form() {
        let p = SpringParams { m: 1.0, k: 4.0, c: 0.8, x0: 0.0, v0: 0.0, f0: 1.0, w: 1.0 }; // zeta 0.2
        let freqs: Vec<f64> = (0..=60).map(|i| 1.4 + i as f64 * 0.01).collect(); // 1.4..2.0
        let curve = response_curve(&p, &freqs);
        for &(w, a) in &curve {
            let want = p.steady_amplitude_at(w);
            assert!((a / want - 1.0).abs() < 0.02, "w {w}: measured {a} closed {want}");
        }
        let peak = curve.iter().cloned().fold((0.0, 0.0), |b, c| if c.1 > b.1 { c } else { b });
        let want = p.resonance_freq().unwrap();
        assert!((peak.0 / want - 1.0).abs() < 0.02, "peak {} want {want}", peak.0);
        let r = driven_spring(&SpringParams { w: 1.7, ..p.clone() }, 5.0, 0.001);
        assert!((r.steady_measured / r.steady_closed - 1.0).abs() < 0.02);
        assert!((r.q - 2.5).abs() < 1e-12);
    }

    #[test]
    fn undamped_spring_and_double_pendulum_conserve_energy() {
        let p = SpringParams { c: 0.0, ..Default::default() };
        let tr = damped_spring(&p, 60.0, 0.001);
        let e = |s: &[f64]| 0.5 * p.m * s[1] * s[1] + 0.5 * p.k * s[0] * s[0];
        let e0 = e(&tr[0].1);
        let drift = tr.iter().map(|r| (e(&r.1) - e0).abs()).fold(0.0, f64::max) / e0;
        assert!(drift < 1e-3, "spring drift {drift}");

        let dp = DoublePendulumParams { th1: 0.1, th2: 0.05, ..Default::default() };
        let (rows, drift) = double_pendulum(&dp, 30.0, 0.001);
        assert!(drift < 1e-3, "pendulum drift {drift}");
        // The motion is real, not frozen at rest.
        assert!(rows.iter().any(|r| r.1[0] < -0.05));
    }

    #[test]
    fn coupled_masses_oscillate_at_normal_mode_frequencies() {
        let p = CoupledParams { x1: 1.0, x2: 1.0, ..Default::default() };
        let (lo, hi) = p.mode_freqs();
        assert!((lo - 2.0).abs() < 1e-12);
        assert!((hi - (p.k1 + 2.0 * p.k2).sqrt()).abs() < 1e-12);
        let period_of = |x2: f64| {
            let q = CoupledParams { x2, ..p.clone() };
            let tr = coupled_masses(&q, 60.0, 0.001);
            let xs: Vec<(f64, f64)> = tr.iter().map(|r| (r.0, r.1[0])).collect();
            let z = upward_zero_crossings(&xs);
            assert!(z.len() > 10, "{}", z.len());
            (z[z.len() - 1] - z[0]) / (z.len() - 1) as f64
        };
        let f_in = TAU / period_of(1.0);
        assert!((f_in / lo - 1.0).abs() < 0.01, "in-phase {f_in} vs {lo}");
        let f_out = TAU / period_of(-1.0);
        assert!((f_out / hi - 1.0).abs() < 0.01, "anti-phase {f_out} vs {hi}");
    }

    #[test]
    fn drag_free_projectile_matches_vacuum_and_drag_shortens_range() {
        let base = ProjectileParams { model: DragModel::None, c: 0.0, ..Default::default() };
        let (r, h, t) = base.vacuum();
        let res = drag_projectile(&base, 0.001);
        assert!((res.range / r - 1.0).abs() < 1e-4, "{} vs {r}", res.range);
        assert!((res.peak_height / h - 1.0).abs() < 1e-3);
        assert!((res.flight_time / t - 1.0).abs() < 1e-4);
        // c = 0 with a drag model is the same as no drag.
        let q0 = drag_projectile(&ProjectileParams { model: DragModel::Quadratic, c: 0.0, ..base.clone() }, 0.001);
        assert!((q0.range - res.range).abs() < 1e-9);
        let quad = drag_projectile(&ProjectileParams { model: DragModel::Quadratic, c: 0.05, ..base.clone() }, 0.001);
        let lin = drag_projectile(&ProjectileParams { model: DragModel::Linear, c: 0.2, ..base.clone() }, 0.001);
        assert!(quad.range < 0.95 * res.range, "{} vs {}", quad.range, res.range);
        assert!(lin.range < 0.95 * res.range);
        assert!(quad.peak_height < res.peak_height && quad.flight_time < t);
    }

    #[test]
    fn custom_solver_reproduces_spring_and_validates_names() {
        let bodies = [BodySpec { id: "a".into(), mass: 1.0, pos: [1.0, 0.0], vel: [0.0, 0.0] }];
        let forces = [ForceSpec { body: "a".into(), fx: "-k*x - c*vx".into(), fy: "0".into() }];
        let params = [("k".to_string(), 4.0), ("c".to_string(), 0.0)];
        let s = solve_custom(&bodies, &forces, &params, Some("0.5*a_vx^2*a_m + 0.5*k*a_x^2"), 2.0 * PI, 0.001).unwrap();
        let end = &s.rows.last().unwrap().1;
        assert!((end[0] - (2.0 * 2.0 * PI).cos()).abs() < 1e-6, "{}", end[0]);
        assert!(s.energy_drift.unwrap() < 1e-6);
        let bad = [ForceSpec { body: "a".into(), fx: "-kk*x".into(), fy: "0".into() }];
        let err = solve_custom(&bodies, &bad, &params, None, 1.0, 0.01).unwrap_err();
        assert!(err.contains("kk") && err.contains("Allowed names") && err.contains("a_vx"), "{err}");
        // Two coupled bodies reference each other.
        let two = [
            BodySpec { id: "p".into(), mass: 1.0, pos: [1.0, 0.0], vel: [0.0, 0.0] },
            BodySpec { id: "q".into(), mass: 1.0, pos: [0.0, 0.0], vel: [0.0, 0.0] },
        ];
        let f2 = [
            ForceSpec { body: "p".into(), fx: "-k*(x - q_x)".into(), fy: "0".into() },
            ForceSpec { body: "q".into(), fx: "-k*(x - p_x)".into(), fy: "0".into() },
        ];
        let s2 = solve_custom(&two, &f2, &params, None, 1.0, 0.001).unwrap();
        let e = &s2.rows.last().unwrap().1;
        assert!((e[0] + e[4] - 1.0).abs() < 1e-9, "centre of mass moves");
    }
}
