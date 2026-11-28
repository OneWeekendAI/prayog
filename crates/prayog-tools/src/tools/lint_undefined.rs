//! `undefined_region` lint: where a plotted formula is NaN, infinite or has a pole inside its drawn range.
use super::lint::Issue;
use crate::scene::{action_target, arr, is_reveal};
use prayog_core::expr::Expr;
use prayog_core::ir::{Bound, Kind};
use prayog_core::motion::tracker_values;
use serde_json::Value;

/// Samples per curve and scene time.
const SAMPLES: usize = 1500;
/// Pole rule (deterministic): two neighbouring finite samples of opposite sign that both exceed this magnitude
/// have a pole between them. `sign`, `step` and `floor` jump by at most a few units, and `sinc` is finite at 0,
/// so none of them trips it; 1/x and tan sampled at 1500 points have neighbours of several hundred.
const POLE_MIN: f64 = 100.0;
/// A finite sample beyond this magnitude counts as undefined (e.g. 1/x^2 landing next to 0).
const BLOWUP: f64 = 1e8;
/// A one-sided spike (no sign flip, e.g. 1/x^2): larger than SPIKE_MIN and 3x both neighbours.
const SPIKE_MIN: f64 = 1e3;
/// At most this many scene times are sampled per object (thinned evenly from `sample_times`).
const MAX_TIMES: usize = 24;
/// Intervals listed per object.
const MAX_LISTED: usize = 3;

type Iv = (f64, f64, bool, bool); // (lo, hi, lo is the range start, hi is the range end)

fn bound_at(b: &Bound, vars: &[(&str, f64)]) -> Option<f64> {
    match b {
        Bound::Num(n) => Some(*n),
        Bound::Expr(s) => Expr::parse(s).ok()?.eval(vars).ok(),
    }
    .filter(|v| v.is_finite())
}

fn bad_intervals(a: f64, b: f64, f: &mut dyn FnMut(f64) -> Vec<Option<f64>>) -> Vec<Iv> {
    let n = SAMPLES;
    let xs: Vec<f64> = (0..=n).map(|i| a + (b - a) * i as f64 / n as f64).collect();
    let vals: Vec<Vec<Option<f64>>> = xs.iter().map(|&x| f(x)).collect();
    let step = (b - a) / n as f64;
    let mag = |i: usize| vals[i].iter().flatten().fold(0.0_f64, |m, v| m.max(v.abs()));
    let bad: Vec<bool> = (0..=n).map(|i| vals[i].iter().any(|v| v.is_none()) || mag(i) > BLOWUP).collect();
    let mut out: Vec<Iv> = vec![];
    let mut i = 0;
    while i <= n {
        if bad[i] {
            let j0 = i;
            while i <= n && bad[i] {
                i += 1;
            }
            // a removable hole (0/0 such as sin(x)/x at 0): one bad sample whose neighbours agree
            if i - j0 == 1 && j0 > 0 && i <= n && vals[j0 - 1].iter().zip(&vals[i]).all(|(p, q)| matches!((p, q), (Some(p), Some(q)) if p.abs().max(q.abs()) < POLE_MIN && (p - q).abs() <= 0.05 * p.abs().max(q.abs()).max(1.0))) {
                continue;
            }
            let (lo, clo) = if j0 == 0 { (a, true) } else { (xs[j0 - 1], false) };
            let (hi, chi) = if i > n { (b, true) } else { (xs[i], false) };
            out.push((lo, hi, clo, chi));
        } else {
            i += 1;
        }
    }
    for i in 0..n {
        if bad[i] || bad[i + 1] {
            continue;
        }
        let flip = vals[i].iter().zip(&vals[i + 1]).any(|(p, q)| matches!((p, q), (Some(p), Some(q)) if p * q < 0.0 && p.abs() > POLE_MIN && q.abs() > POLE_MIN));
        if flip {
            out.push((xs[i], xs[i + 1], false, false));
        }
        if i > 0 && !bad[i - 1] && mag(i) > SPIKE_MIN && mag(i) > 3.0 * mag(i - 1) && mag(i) > 3.0 * mag(i + 1) {
            out.push((xs[i] - step, xs[i] + step, false, false));
        }
    }
    out
}

fn num(v: f64) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" || s.is_empty() {
        "0".into()
    } else {
        s.into()
    }
}

pub fn undefined_regions(scene: &prayog_core::Scene, raw: &Value, times: &[f64]) -> Vec<Issue> {
    let mut issues = vec![];
    let thinned: Vec<f64> = if times.len() > MAX_TIMES { (0..MAX_TIMES).map(|i| times[i * (times.len() - 1) / (MAX_TIMES - 1)]).collect() } else { times.to_vec() };
    let revealed = |id: &str| arr(raw, "timeline").iter().any(|a| action_target(a) == Some(id) && is_reveal(a));
    for o in &scene.objects {
        // a helper that is never revealed is never drawn
        if o.helper == Some(true) && !revealed(&o.id) {
            continue;
        }
        let (label, var, on): (String, &str, &str) = match &o.kind {
            Kind::Graph { on, expr, .. } => (format!("y={expr}"), "x", on),
            Kind::DerivativeGraph { on, of, .. } => (format!("derivative of `{of}`"), "x", on),
            Kind::Parametric { on, x, y, .. } => (format!("({x}, {y})"), "s", on),
            _ => continue,
        };
        let Some(Kind::Axes { x_range: axr, .. }) = scene.object(on).map(|p| &p.kind) else { continue };
        let graph_e = if var == "x" { scene.graph_expr(&o.id).ok() } else { None };
        let par = match &o.kind {
            Kind::Parametric { x, y, .. } => Expr::parse(x).ok().zip(Expr::parse(y).ok()),
            _ => None,
        };
        if graph_e.is_none() && par.is_none() {
            continue;
        }
        let mut found: Vec<Iv> = vec![];
        for &t in &thinned {
            let tv = tracker_values(scene, t);
            let mut vars: Vec<(&str, f64)> = tv.iter().map(|(k, v)| (k.as_str(), *v)).collect();
            let range = match &o.kind {
                Kind::Graph { x_range, .. } | Kind::DerivativeGraph { x_range, .. } => match x_range {
                    Some(r) => bound_at(&r[0], &vars).zip(bound_at(&r[1], &vars)),
                    None => Some((axr[0], axr[1])),
                },
                Kind::Parametric { s_range, .. } => bound_at(&s_range[0], &vars).zip(bound_at(&s_range[1], &vars)),
                _ => None,
            };
            let Some((a, b)) = range.filter(|(a, b)| a < b) else { continue };
            vars.push((var, 0.0));
            let li = vars.len() - 1;
            let fin = |r: Result<f64, String>| r.ok().filter(|y| y.is_finite());
            let mut f = |v: f64| -> Vec<Option<f64>> {
                vars[li].1 = v;
                match (&graph_e, &par) {
                    (Some(e), _) => vec![fin(e.eval(&vars))],
                    (None, Some((ex, ey))) => vec![fin(ex.eval(&vars)), fin(ey.eval(&vars))],
                    _ => vec![],
                }
            };
            found.extend(bad_intervals(a, b, &mut f));
        }
        if found.is_empty() {
            continue;
        }
        found.sort_by(|p, q| p.0.total_cmp(&q.0));
        let mut merged: Vec<Iv> = vec![];
        for iv in found {
            match merged.last_mut() {
                Some(m) if iv.0 <= m.1 + 1e-9 => {
                    if iv.1 > m.1 {
                        m.1 = iv.1;
                        m.3 = iv.3;
                    }
                }
                _ => merged.push(iv),
            }
        }
        let parts: Vec<String> = merged
            .iter()
            .take(MAX_LISTED)
            .map(|&(lo, hi, clo, chi)| {
                // a hole narrower than ~1% of the plotted span reads as a point
                let span = 0.01 * lo.abs().max(hi.abs()).max(1.0);
                if !clo && !chi && hi - lo < span.max(0.03) {
                    format!("near {var}={}", num((lo + hi) / 2.0))
                } else {
                    format!("on {}{}, {}{}", if clo { '[' } else { '(' }, num(lo), num(hi), if chi { ']' } else { ')' })
                }
            })
            .collect();
        let more = if merged.len() > MAX_LISTED { format!(" (and {} more)", merged.len() - MAX_LISTED) } else { String::new() };
        issues.push(Issue {
            severity: "warning",
            code: "undefined_region",
            ids: vec![o.id.clone()],
            message: format!("`{}` ({label}) is undefined {}{more}: narrow {var}_range or change the formula", o.id, parts.join("; ")),
        });
    }
    issues
}
