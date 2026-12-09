//! Simulation helpers for the `physics` toolset: a fixed-step RK4 integrator and a sampler that turns
//! a simulated trace into keyframes within a point budget. Pure functions, no scene access.

pub mod angmom;
pub mod bernoulli;
pub mod beats;
pub mod electrostatics;
pub mod gauss;
pub mod capacitor;
pub mod ac;
pub mod lc;
pub mod rl;
pub mod bohr;
pub mod nuclear;
pub mod emwave;
pub mod biot;
pub mod debroglie;
pub mod uncertainty;
pub mod photoelectric;
pub mod entropy;
pub mod heat;
pub mod heatengine;
pub mod kinetic;
pub mod sound;
pub mod waveoptics;
pub mod circuit;
pub mod cm;
pub mod collision2d;
pub mod field;
pub mod fourier;
pub mod gravity;
pub mod doppler;
pub mod fluid;
pub mod lens;
pub mod lever;
pub mod polarisation;
pub mod prism;
pub mod pulley;
pub mod vcircle;
pub mod work;
pub mod relative;
pub mod magnetic;
pub mod maxwell;
pub mod particles;
pub mod quantum;
pub mod rays;
pub mod relativity;
pub mod semiconductor;
pub mod astro;
pub mod rotation;
pub mod sky;
pub mod solver;
pub mod wavefield;

/// One classical Runge-Kutta 4 step of `y' = f(t, y)`.
pub fn rk4_step(f: &dyn Fn(f64, &[f64]) -> Vec<f64>, t: f64, y: &[f64], h: f64) -> Vec<f64> {
    let add = |a: &[f64], b: &[f64], k: f64| -> Vec<f64> { a.iter().zip(b).map(|(x, d)| x + k * d).collect() };
    let k1 = f(t, y);
    let k2 = f(t + h / 2.0, &add(y, &k1, h / 2.0));
    let k3 = f(t + h / 2.0, &add(y, &k2, h / 2.0));
    let k4 = f(t + h, &add(y, &k3, h));
    (0..y.len()).map(|i| y[i] + h / 6.0 * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i])).collect()
}

/// A simulated trace: `(t, state)` rows, evenly spaced, including both ends.
pub fn integrate(f: &dyn Fn(f64, &[f64]) -> Vec<f64>, y0: &[f64], t0: f64, t1: f64, steps: usize) -> Vec<(f64, Vec<f64>)> {
    let steps = steps.max(1);
    let h = (t1 - t0) / steps as f64;
    let mut out = Vec::with_capacity(steps + 1);
    let mut y = y0.to_vec();
    out.push((t0, y.clone()));
    for i in 0..steps {
        y = rk4_step(f, t0 + i as f64 * h, &y, h);
        out.push((t0 + (i + 1) as f64 * h, y.clone()));
    }
    out
}

/// Linear interpolation of `(t, v)` rows (sorted by t) at `t`; clamps outside the trace.
pub fn interp(trace: &[(f64, f64)], t: f64) -> f64 {
    if trace.is_empty() {
        return 0.0;
    }
    if t <= trace[0].0 {
        return trace[0].1;
    }
    let last = trace[trace.len() - 1];
    if t >= last.0 {
        return last.1;
    }
    let i = trace.partition_point(|r| r.0 <= t).max(1);
    let (a, b) = (trace[i - 1], trace[i]);
    let u = if b.0 > a.0 { (t - a.0) / (b.0 - a.0) } else { 0.0 };
    a.1 + (b.1 - a.1) * u
}

/// Resample a trace to at most `budget` keyframes (>= 2) evenly spaced in time, keeping both ends.
/// Returns the trace unchanged when it is already within budget.
pub fn sample_trace(trace: &[(f64, f64)], budget: usize) -> Vec<(f64, f64)> {
    let budget = budget.max(2);
    if trace.len() <= budget {
        return trace.to_vec();
    }
    let (t0, t1) = (trace[0].0, trace[trace.len() - 1].0);
    (0..budget)
        .map(|i| {
            let t = t0 + (t1 - t0) * i as f64 / (budget - 1) as f64;
            (t, interp(trace, t))
        })
        .collect()
}

/// Times where the trace crosses zero going upwards (linear interpolation between samples).
pub fn upward_zero_crossings(trace: &[(f64, f64)]) -> Vec<f64> {
    trace
        .windows(2)
        .filter(|w| w[0].1 < 0.0 && w[1].1 >= 0.0)
        .map(|w| w[0].0 + (w[1].0 - w[0].0) * (-w[0].1) / (w[1].1 - w[0].1))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rk4_integrates_exponential_decay() {
        let tr = integrate(&|_, y| vec![-y[0]], &[1.0], 0.0, 2.0, 200);
        let end = tr.last().unwrap();
        assert!((end.1[0] - (-2.0f64).exp()).abs() < 1e-9, "{}", end.1[0]);
        assert_eq!(tr.len(), 201);
    }

    #[test]
    fn rk4_harmonic_oscillator_keeps_energy() {
        let tr = integrate(&|_, y| vec![y[1], -y[0]], &[1.0, 0.0], 0.0, 20.0 * std::f64::consts::PI, 4000);
        let e = |y: &[f64]| 0.5 * (y[0] * y[0] + y[1] * y[1]);
        let drift = (e(&tr.last().unwrap().1) - e(&tr[0].1)).abs() / e(&tr[0].1);
        assert!(drift < 1e-9, "{drift}");
    }

    #[test]
    fn sampler_respects_budget_and_ends() {
        let tr: Vec<(f64, f64)> = (0..=1000).map(|i| (i as f64 * 0.01, (i as f64 * 0.01).sin())).collect();
        let s = sample_trace(&tr, 50);
        assert_eq!(s.len(), 50);
        assert_eq!(s[0], tr[0]);
        assert!((s[49].0 - 10.0).abs() < 1e-12);
        assert!((s[25].1 - s[25].0.sin()).abs() < 1e-3);
        assert_eq!(sample_trace(&tr[..10], 50).len(), 10);
    }

    #[test]
    fn interp_clamps_and_interpolates() {
        let tr = [(0.0, 0.0), (1.0, 2.0)];
        assert_eq!(interp(&tr, -1.0), 0.0);
        assert_eq!(interp(&tr, 0.25), 0.5);
        assert_eq!(interp(&tr, 5.0), 2.0);
    }

    #[test]
    fn zero_crossings_found() {
        let tr: Vec<(f64, f64)> = (0..=400).map(|i| (i as f64 * 0.05, (i as f64 * 0.05 * std::f64::consts::PI).sin())).collect();
        let z = upward_zero_crossings(&tr);
        assert!(z.len() >= 9, "{z:?}");
        assert!((z[1] - z[0] - 2.0).abs() < 1e-3);
    }
}
