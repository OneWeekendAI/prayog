//! Chemistry toolset: `chem_kinetics`. Five modes on reaction rates: `concentration` (integrated rate laws of order 0, 1, 2 with
//! half-lives), `rate_law` (rate against concentration), `arrhenius` (k against T and ln k against 1/T), `distribution`
//! (Maxwell-Boltzmann energies at two temperatures with Ea) and `collision` (effective and ineffective collisions).
use super::chem_card::*;
use super::chem_plot::*;
use super::chem_reaction::sig;
use super::physics_gauss::{fin, Card, Ctx};
use crate::chemistry::react as rx;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("chem_kinetics", "chemistry", 2, "Reaction rates, `mode` concentration | rate_law | arrhenius | distribution | collision. `concentration` (default): [A] against t from the integrated rate law, zero order [A]0 - kt, first order [A]0 e^(-kt), second order [A]0 / (1 + k [A]0 t); without `order` all three orders on one plot with `half_life` (default 10 s) and `a0` (default 1 M) chosen so they share the first half-life; with `order` 0, 1 or 2 one curve for `k` (default 0.1 in the units of that order) beside the linearised plot ([A], ln [A] or 1/[A] against t, a straight line) with the successive halvings marked and the half-lives t1/2 = [A]0/2k, ln 2 / k, 1 / (k [A]0). `rate_law`: rate = k [A]^n against [A] for the three orders (equal at [A] = `a_max`, default 1 M, where the rate is `rate`, default 1 M/s) or one `order` with the rate at [A] and 2 [A] marked (x1, x2, x4). `arrhenius`: k = A e^(-Ea/RT) against T and ln k against 1000/T, a straight line of slope -Ea/R; `ea` kJ/mol (default 50), `a` s^-1 (default 1e10), `t_min` and `t_max` K (default 280 and 400), or `points` [[T1, k1], [T2, k2]] to get Ea and A from two measurements. `distribution`: the Maxwell-Boltzmann distribution of molecular kinetic energy f(E) = 2 sqrt(E/pi) (kT)^(-3/2) e^(-E/kT) at `t1` and `t2` K (default 300 and 600) with the line at `ea` kJ/mol (default 20) and the fraction above it shaded and read out (numerical integral). `collision`: three collisions of X-Y with Z side by side, too little energy, wrong orientation and an effective one, for `ea` kJ/mol (default 50), `t` K (default 300) and orientation factor `steric` (default 0.3); readouts give the fraction with enough energy e^(-Ea/RT) and the effective fraction. Needs a big drawing area (at least 900 by 520 px; the default 16 by 9 m world is too small): make the world fill the canvas with phys_world rect [0, 0, 1280, 720], ground false, axes false, scale_bar false, axis_labels false. Static layout, revealed over 0.8 s and held `hold` seconds (default 5); 2.5D card look by default, `style: \"flat\"` opts out. Refuses an unknown mode, an order other than 0, 1, 2, non-positive rates, temperatures or energies and an option used in a mode that does not take it. Returns the mode and per mode: half_life, orders (concentration); rate_ratio (rate_law); ea_kj, a, k_min, k_max, slope (arrhenius); fraction_t1, fraction_t2 (distribution); fraction_ea, effective (collision).", KineticsArgs, r#"{"id":"kn","mode":"concentration","order":1,"k":0.1}"#, chem_kinetics)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KineticsArgs {
    /// Id prefix (default `kn`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `concentration` (default), `rate_law`, `arrhenius`, `distribution` or `collision`.
    pub mode: Option<String>,
    /// Reaction order 0, 1 or 2 (concentration, rate_law; default: all three).
    pub order: Option<u8>,
    /// Rate constant (concentration with an order; default 0.1).
    pub k: Option<f64>,
    /// Initial concentration in mol/L (concentration; default 1).
    pub a0: Option<f64>,
    /// First half-life in s shared by the three orders (concentration without an order; default 10).
    pub half_life: Option<f64>,
    /// Concentration at which the rates agree, in mol/L (rate_law; default 1).
    pub a_max: Option<f64>,
    /// The rate at `a_max` in mol/(L s) (rate_law; default 1).
    pub rate: Option<f64>,
    /// Activation energy in kJ/mol (arrhenius, distribution, collision).
    pub ea: Option<f64>,
    /// Pre-exponential factor in 1/s (arrhenius; default 1e10).
    pub a: Option<f64>,
    /// Lowest temperature in K (arrhenius; default 280).
    pub t_min: Option<f64>,
    /// Highest temperature in K (arrhenius; default 400).
    pub t_max: Option<f64>,
    /// Two measurements `[[T1, k1], [T2, k2]]` giving Ea and A (arrhenius).
    pub points: Option<Vec<[f64; 2]>>,
    /// Lower temperature in K (distribution; default 300).
    pub t1: Option<f64>,
    /// Higher temperature in K (distribution; default 600).
    pub t2: Option<f64>,
    /// Temperature in K (collision; default 300).
    pub t: Option<f64>,
    /// Orientation (steric) factor 0 to 1 (collision; default 0.3).
    pub steric: Option<f64>,
    /// Drawing area `[x_min, y_min, x_max, y_max]` in world metres (default: inset in the world).
    pub rect: Option<[f64; 4]>,
    /// Drawing area `[width, height]` in metres, centred in the world (instead of `rect`).
    pub size: Option<[f64; 2]>,
    /// Look: `2.5d` (default; inherits the world's `style`) or `flat`.
    pub style: Option<String>,
    /// Fade every object this tool created out over 0.45 s after the hold (default false).
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline).
    pub start: Option<f64>,
    /// Seconds the finished picture stays after it appears (default 5).
    pub hold: Option<f64>,
}

fn pos(v: f64, what: &str) -> Result<f64> {
    if v.is_finite() && v > 0.0 {
        Ok(v)
    } else {
        Err(ToolError(format!("{what} must be a positive number")))
    }
}

#[allow(clippy::needless_late_init)]
fn chem_kinetics(s: &mut Session, a: KineticsArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "kn".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let hold = fin(a.hold.unwrap_or(5.0), "hold")?;
    if hold <= 0.0 {
        return Err(ToolError("hold must be positive".into()));
    }
    let mode = a.mode.clone().unwrap_or_else(|| "concentration".into()).to_lowercase();
    let modes = ["concentration", "rate_law", "arrhenius", "distribution", "collision"];
    if !modes.contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (`concentration`, `rate_law`, `arrhenius`, `distribution` or `collision`)")));
    }
    let only = |given: bool, name: &str, ms: &[&str]| -> Result<()> {
        if given && !ms.contains(&mode.as_str()) {
            return Err(ToolError(format!("{name} is for mode {} only", ms.iter().map(|m| format!("`{m}`")).collect::<Vec<_>>().join(" or "))));
        }
        Ok(())
    };
    only(a.order.is_some(), "order", &["concentration", "rate_law"])?;
    only(a.k.is_some() || a.a0.is_some() || a.half_life.is_some(), "k, a0 and half_life", &["concentration"])?;
    only(a.a_max.is_some() || a.rate.is_some(), "a_max and rate", &["rate_law"])?;
    only(a.ea.is_some(), "ea", &["arrhenius", "distribution", "collision"])?;
    only(a.a.is_some() || a.t_min.is_some() || a.t_max.is_some() || a.points.is_some(), "a, t_min, t_max and points", &["arrhenius"])?;
    only(a.t1.is_some() || a.t2.is_some(), "t1 and t2", &["distribution"])?;
    only(a.t.is_some() || a.steric.is_some(), "t and steric", &["collision"])?;
    if let Some(o) = a.order {
        if o > 2 {
            return Err(ToolError("order is 0, 1 or 2".into()));
        }
    }
    if a.half_life.is_some() && a.order.is_some() {
        return Err(ToolError("half_life is for the three-order plot; with an `order` give `k`".into()));
    }
    if a.k.is_some() && a.order.is_none() && mode == "concentration" {
        return Err(ToolError("k needs an `order`; without one give `half_life`".into()));
    }
    let cm = Common { wid: &wid, hold, rect: a.rect, size: a.size, style: &a.style, start: a.start };
    let fade = a.fade_out.unwrap_or(false);
    let mut data = json!({"mode": mode});
    let created;
    let summary;
    match mode.as_str() {
        "concentration" => {
            let a0 = pos(a.a0.unwrap_or(1.0), "a0")?;
            let names = ["zero order", "first order", "second order"];
            match a.order {
                None => {
                    let th = pos(a.half_life.unwrap_or(10.0), "half_life")?;
                    let ks = [a0 / (2.0 * th), std::f64::consts::LN_2 / th, 1.0 / (a0 * th)];
                    data["half_life"] = json!(th);
                    data["k"] = json!(ks);
                    let lines: Vec<(String, &str)> = vec![
                        (format!("$t_{{1/2}}$ = {} s, all three", sig(th, 4)), C_DOWN),
                        (format!("$k_0$ = {} M/s", sig(ks[0], 4)), PAL[0]),
                        (format!("$k_1$ = {} 1/s", sig(ks[1], 4)), PAL[1]),
                        (format!("$k_2$ = {} 1/(M s)", sig(ks[2], 4)), PAL[2]),
                        ("zero: straight line down".into(), C_DIM),
                        ("first: constant half-life".into(), C_DIM),
                        ("second: half-life doubles".into(), C_DIM),
                    ];
                    created = draw(s, &cm, &id, &wid, "Concentration against time", &lines, fade, &mut data, |c, d, l, _r, t| {
                        let tmax = 4.0 * th;
                        let pl = Plot { x0: 84.0, y0: 100.0, x1: l.w() - 34.0, y1: l.h() - 130.0, xr: (0.0, tmax), yr: (0.0, a0 * 1.05) };
                        let (xt, _) = ticks(tmax, 5.0);
                        let (yt, _) = ticks(a0, 4.0);
                        axes(c, d, l, "ca", &pl, "time t (s)", "concentration [A] (M)", &xt, &yt, t)?;
                        for o in 0..3u8 {
                            let pts = sample(|x| rx::conc_at(o, a0, ks[o as usize], x), 0.0, tmax, 80);
                            curve(c, d, l, &format!("c{o}"), &pl, &pts, PAL[o as usize], 4.0, false, t)?;
                        }
                        half_marker(c, d, l, &pl, "h", th, a0 / 2.0, "t_{1/2}", t)?;
                        legend(c, d, l, "lg", &[(names[0], PAL[0]), (names[1], PAL[1]), (names[2], PAL[2])], pl.x1 - 220.0, pl.y1 - 10.0, t)
                    })?;
                    summary = format!("Rate laws `{id}`: three orders share t1/2 = {} s", sig(th, 4));
                }
                Some(o) => {
                    let k = pos(a.k.unwrap_or(0.1), "k")?;
                    let th = rx::half_life(o, a0, k);
                    let tmax = match o {
                        0 => a0 / k,
                        1 => 4.0 * th,
                        _ => 7.0 * th,
                    };
                    let marks: Vec<f64> = (1..=3).map(|i| a0 / 2f64.powi(i)).filter(|&cv| rx::time_to(o, a0, k, cv) <= tmax * 1.0001).collect();
                    let times: Vec<f64> = marks.iter().map(|&cv| rx::time_to(o, a0, k, cv)).collect();
                    data["order"] = json!(o);
                    data["half_life"] = json!(th);
                    data["halvings_at"] = json!(times);
                    let kunit = ["M/s", "1/s", "1/(M s)"][o as usize];
                    let mut lines: Vec<(String, &str)> = vec![
                        (format!("{}, k = {} {kunit}", names[o as usize], sig(k, 4)), C_DOWN),
                        (format!("first half-life {} s", sig(th, 4)), C_UP),
                    ];
                    for w in 1..times.len() {
                        lines.push((format!("half-life {}: {} s", w + 1, sig(times[w] - times[w - 1], 4)), C_UP));
                    }
                    lines.push((["$[A] = [A]_0 - kt$", "$[A] = [A]_0 e^{-kt}$", "$1/[A] = 1/[A]_0 + kt$"][o as usize].into(), GREEN));
                    lines.push((["$t_{1/2} = [A]_0 / 2k$", "$t_{1/2} = \\ln 2 / k$", "$t_{1/2} = 1 / (k [A]_0)$"][o as usize].into(), GREEN));
                    lines.push((["half-life shrinks as [A] falls", "half-life does not depend on [A]", "half-life doubles each time"][o as usize].into(), C_DIM));
                    created = draw(s, &cm, &id, &wid, "Concentration against time", &lines, fade, &mut data, |c, d, l, _r, t| {
                        let y1 = l.h() - 130.0;
                        let pa = Plot { x0: 84.0, y0: 100.0, x1: 84.0 + (l.w() - 56.0 - 150.0) / 2.0, y1, xr: (0.0, tmax), yr: (0.0, a0 * 1.05) };
                        let (xt, _) = ticks(tmax, 4.0);
                        let (yt, _) = ticks(a0, 4.0);
                        axes(c, d, l, "ca", &pa, "time t (s)", "[A] (M)", &xt, &yt, t)?;
                        curve(c, d, l, "cv", &pa, &sample(|x| rx::conc_at(o, a0, k, x), 0.0, tmax, 80), PAL[o as usize], 4.0, false, t)?;
                        for (i, (&cv, &tt)) in marks.iter().zip(times.iter()).enumerate() {
                            half_marker(c, d, l, &pa, &format!("h{i}"), tt, cv, if i == 0 { "t_{1/2}" } else { "" }, t)?;
                        }
                        // the linearised plot
                        let lin = |cv: f64| match o {
                            0 => cv,
                            1 => cv.ln(),
                            _ => 1.0 / cv,
                        };
                        let cend = rx::conc_at(o, a0, k, tmax).max(a0 * 1e-3);
                        let (ya, yb) = (lin(a0).min(lin(cend)), lin(a0).max(lin(cend)));
                        let pad = (yb - ya) * 0.06;
                        let pb = Plot { x0: pa.x1 + 150.0, y0: 100.0, x1: l.w() - 34.0, y1, xr: (0.0, tmax), yr: (ya - pad, yb + pad) };
                        axes(c, d, l, "cb", &pb, "time t (s)", ["[A] (M)", "ln [A]", "1 / [A] (1/M)"][o as usize], &xt, &ticks_range(ya - pad, yb + pad, 4.0), t)?;
                        let tend = if o == 0 { a0 / k } else { tmax };
                        curve(c, d, l, "lin", &pb, &[(0.0, lin(a0)), (tend, lin(rx::conc_at(o, a0, k, tend).max(a0 * 1e-3)))], PAL[o as usize], 4.0, false, t)?;
                        txt(c, d, l, "slope", ["slope = $-k$", "slope = $-k$", "slope = $+k$"][o as usize], pb.x1 - 4.0, pb.y1 - 18.0, 20.0, TXT, "right", t)?;
                        txt(c, d, l, "straight", "a straight line", pb.x1 - 4.0, pb.y1 - 46.0, 20.0, C_DIM, "right", t)
                    })?;
                    summary = format!("Rate law `{id}`: order {o}, t1/2 = {} s", sig(th, 4));
                }
            }
        }
        "rate_law" => {
            let amax = pos(a.a_max.unwrap_or(1.0), "a_max")?;
            let r0 = pos(a.rate.unwrap_or(1.0), "rate")?;
            let names = ["zero order", "first order", "second order"];
            let rate = |o: u8, x: f64| r0 * (x / amax).powi(o as i32);
            let mut lines: Vec<(String, &str)> = vec![("$\\text{rate} = k[A]^n$".into(), C_DOWN), (format!("equal at [A] = {} M", sig(amax, 4)), C_DIM)];
            if let Some(o) = a.order {
                data["order"] = json!(o);
                data["rate_ratio"] = json!(2f64.powi(o as i32));
                lines.push((format!("{}: doubling [A]", names[o as usize]), TXT));
                lines.push((format!("multiplies the rate by {}", 2i32.pow(o as u32)), GREEN));
                lines.push((["rate independent of [A]", "rate proportional to [A]", "rate proportional to [A] squared"][o as usize].into(), C_DIM));
            } else {
                data["rate_ratio"] = json!([1, 2, 4]);
                lines.push(("doubling [A] gives rate $\\times 1$, $\\times 2$, $\\times 4$".into(), TXT));
                lines.push(("zero: flat; first: line;".into(), C_DIM));
                lines.push(("second: parabola".into(), C_DIM));
            }
            created = draw(s, &cm, &id, &wid, "Rate against concentration", &lines, fade, &mut data, |c, d, l, _r, t| {
                let pl = Plot { x0: 84.0, y0: 100.0, x1: l.w() - 34.0, y1: l.h() - 130.0, xr: (0.0, amax), yr: (0.0, r0 * 1.08) };
                axes(c, d, l, "ra", &pl, "concentration [A] (M)", "rate (M/s)", &ticks_range(0.0, amax, 5.0), &ticks_range(0.0, r0 * 1.0001, 4.0), t)?;
                for o in 0..3u8 {
                    if a.order.is_some_and(|x| x != o) {
                        continue;
                    }
                    curve(c, d, l, &format!("r{o}"), &pl, &sample(|x| rate(o, x), 0.0, amax, 60), PAL[o as usize], 4.0, false, t)?;
                }
                if let Some(o) = a.order {
                    for (i, f) in [0.3, 0.6].into_iter().enumerate() {
                        let (x, y) = (amax * f, rate(o, amax * f));
                        let (px, py) = pl.px(x, y);
                        line(c, d, l, &format!("mx{i}"), &[(px, pl.y0), (px, py)], C_DIM, 1.5, true, t)?;
                        line(c, d, l, &format!("my{i}"), &[(pl.x0, py), (px, py)], C_DIM, 1.5, true, t)?;
                        dot(c, d, l, &format!("md{i}"), px, py, 7.0, C_DOWN, t)?;
                        txt(c, d, l, &format!("ml{i}"), &format!("[A] = {}: rate {}", sig(x, 3), sig(y, 3)), px + 12.0, (py - 22.0).max(pl.y0 + 24.0), 20.0, C_DOWN, "left", t)?;
                    }
                    txt(c, d, l, "dbl", &format!("2 $\\times$ [A]: rate $\\times$ {}", 2i32.pow(o as u32)), pl.x0 + 14.0, pl.y1 - 10.0, 24.0, GREEN, "left", t)?;
                } else {
                    legend(c, d, l, "lg", &[(names[0], PAL[0]), (names[1], PAL[1]), (names[2], PAL[2])], pl.x0 + 30.0, pl.y1 - 10.0, t)?;
                }
                Ok(())
            })?;
            summary = format!("Rate law `{id}`: rate against [A]");
        }
        "arrhenius" => {
            let (tmin, tmax) = (pos(a.t_min.unwrap_or(280.0), "t_min")?, pos(a.t_max.unwrap_or(400.0), "t_max")?);
            if tmax <= tmin {
                return Err(ToolError("t_max must be above t_min".into()));
            }
            let (ea_j, pre) = match &a.points {
                Some(p) => {
                    if a.ea.is_some() || a.a.is_some() {
                        return Err(ToolError("give `points` or `ea` and `a`, not both".into()));
                    }
                    if p.len() != 2 || p.iter().any(|q| !(q[0] > 0.0 && q[1] > 0.0 && q[0].is_finite() && q[1].is_finite())) || p[0][0] == p[1][0] {
                        return Err(ToolError("`points` is two [T, k] pairs with different positive temperatures".into()));
                    }
                    let ea = rx::ea_from_points(p[0][0], p[0][1], p[1][0], p[1][1]);
                    (ea, p[0][1] * (ea / (rx::R * p[0][0])).exp())
                }
                None => (pos(a.ea.unwrap_or(50.0), "ea")? * 1000.0, pos(a.a.unwrap_or(1e10), "a")?),
            };
            let (tlo, thi) = match &a.points {
                Some(p) => (a.t_min.unwrap_or(p[0][0].min(p[1][0]) * 0.92), a.t_max.unwrap_or(p[0][0].max(p[1][0]) * 1.08)),
                None => (tmin, tmax),
            };
            if ea_j <= 0.0 || !ea_j.is_finite() {
                return Err(ToolError("the two measurements give a non-positive activation energy (k must rise with T)".into()));
            }
            let k = |tt: f64| rx::arrhenius_k(pre, ea_j, tt);
            let (kmin, kmax) = (k(tlo), k(thi));
            let slope = -ea_j / rx::R;
            data["ea_kj"] = json!(ea_j / 1000.0);
            data["a"] = json!(pre);
            data["k_min"] = json!(kmin);
            data["k_max"] = json!(kmax);
            data["slope"] = json!(slope);
            let lines: Vec<(String, &str)> = vec![
                (format!("$E_a$ = {} kJ/mol", sig(ea_j / 1000.0, 4)), C_DOWN),
                (format!("A = {:.3e} 1/s", pre), C_UP),
                (format!("k({}) = {:.3e}", sig(tlo, 4), kmin), TXT),
                (format!("k({}) = {:.3e}", sig(thi, 4), kmax), TXT),
                (format!("k rises x {} over the range", sig(kmax / kmin, 3)), GREEN),
                ("$\\ln k = \\ln A - (E_a/R)(1/T)$".into(), GREEN),
                (format!("slope = $-E_a/R$ = {} K", sig(slope, 4)), GREEN),
                ("steeper line: larger $E_a$".into(), C_DIM),
            ];
            created = draw(s, &cm, &id, &wid, "Arrhenius equation", &lines, fade, &mut data, |c, d, l, _r, t| {
                let y1 = l.h() - 130.0;
                let half = (l.w() - 56.0 - 190.0) / 2.0;
                let pa = Plot { x0: 100.0, y0: 100.0, x1: 100.0 + half, y1, xr: (tlo, thi), yr: (0.0, kmax * 1.05) };
                axes(c, d, l, "aa", &pa, "temperature T (K)", "rate constant k (1/s)", &ticks_range(tlo, thi, 3.0), &ticks_range(0.0, kmax * 1.0001, 4.0), t)?;
                curve(c, d, l, "kc", &pa, &sample(k, tlo, thi, 60), PAL[0], 4.0, false, t)?;
                let (xa, xb) = (1000.0 / thi, 1000.0 / tlo);
                let (ya, yb) = (k(thi).ln(), k(tlo).ln());
                let pad = (ya - yb).abs() * 0.08;
                let pb = Plot { x0: pa.x1 + 140.0, y0: 100.0, x1: l.w() - 34.0, y1, xr: (xa, xb), yr: (yb - pad, ya + pad) };
                axes(c, d, l, "ab", &pb, "1000 / T (1/K)", "ln k", &ticks_range(xa, xb, 3.0), &ticks_range(yb - pad, ya + pad, 4.0), t)?;
                curve(c, d, l, "lk", &pb, &[(xa, ya), (xb, yb)], PAL[1], 4.0, false, t)?;
                for (i, (x, y)) in [(xa, ya), (xb, yb)].into_iter().enumerate() {
                    let (px, py) = pb.px(x, y);
                    dot(c, d, l, &format!("pt{i}"), px, py, 7.0, C_DOWN, t)?;
                }
                let (p1, p2) = (pb.px(xa, ya), pb.px(xb, yb));
                line(c, d, l, "run", &[p1, (p2.0, p1.1)], C_DIM, 1.5, true, t)?;
                line(c, d, l, "rise", &[(p2.0, p1.1), p2], C_DIM, 1.5, true, t)?;
                txt(c, d, l, "sl", &format!("slope = $-E_a/R$ = {} K", sig(slope, 4)), pb.x0 + 14.0, pb.y0 + 30.0, 20.0, TXT, "left", t)
            })?;
            summary = format!("Arrhenius `{id}`: Ea = {} kJ/mol", sig(ea_j / 1000.0, 4));
        }
        "distribution" => {
            let (t1, t2) = (pos(a.t1.unwrap_or(300.0), "t1")?, pos(a.t2.unwrap_or(600.0), "t2")?);
            let (t1, t2) = (t1.min(t2), t1.max(t2));
            if (t2 - t1).abs() < 1.0 {
                return Err(ToolError("t1 and t2 must differ by at least 1 K".into()));
            }
            let ea = pos(a.ea.unwrap_or(20.0), "ea")?;
            let (kt1, kt2) = (rx::R * t1 / 1000.0, rx::R * t2 / 1000.0);
            let (f1, f2) = (rx::mb_fraction_above(ea, kt1), rx::mb_fraction_above(ea, kt2));
            data["fraction_t1"] = json!(f1);
            data["fraction_t2"] = json!(f2);
            data["ea_kj"] = json!(ea);
            let lines: Vec<(String, &str)> = vec![
                (format!("$E_a$ = {} kJ/mol", sig(ea, 4)), C_DOWN),
                (format!("{} K: kT = {} kJ/mol", sig(t1, 4), sig(kt1, 3)), PAL[0]),
                (format!("   above $E_a$: {} %", sig(f1 * 100.0, 3)), PAL[0]),
                (format!("{} K: kT = {} kJ/mol", sig(t2, 4), sig(kt2, 3)), PAL[2]),
                (format!("   above $E_a$: {} %", sig(f2 * 100.0, 3)), PAL[2]),
                (format!("{} times more can react", sig(f2 / f1, 3)), GREEN),
                ("area under each curve = 1".into(), C_DIM),
                ("hotter: peak lower, tail longer".into(), C_DIM),
            ];
            created = draw(s, &cm, &id, &wid, "Maxwell-Boltzmann energies", &lines, fade, &mut data, |c, d, l, _r, t| {
                let emax = (ea * 1.9).max(9.0 * kt2);
                let ymax = [kt1, kt2].iter().map(|&kt| (1..400).map(|i| rx::mb_energy(emax * i as f64 / 400.0, kt)).fold(0.0, f64::max)).fold(0.0, f64::max);
                let pl = Plot { x0: 40.0, y0: 100.0, x1: l.w() - 34.0, y1: l.h() - 130.0, xr: (0.0, emax), yr: (0.0, ymax * 1.12) };
                axes(c, d, l, "da", &pl, "kinetic energy E (kJ/mol)", "fraction of molecules per kJ/mol", &ticks_range(0.0, emax, 6.0), &[], t)?;
                for (i, (kt, col)) in [(kt1, PAL[0]), (kt2, PAL[2])].into_iter().enumerate() {
                    let tail = sample(|e| rx::mb_energy(e, kt), ea, emax, 60);
                    let mut poly_pts: Vec<(f64, f64)> = vec![pl.px(ea, 0.0)];
                    poly_pts.extend(tail.iter().map(|q| pl.px(q.0, q.1)));
                    poly_pts.push(pl.px(emax, 0.0));
                    area(c, d, l, &format!("sh{i}"), &poly_pts, col, 0.8, "#00000000", 0.0, t)?;
                    curve(c, d, l, &format!("mb{i}"), &pl, &sample(|e| rx::mb_energy(e, kt), 0.0, emax, 360), col, 4.0, false, t)?;
                }
                let (ex, _) = pl.px(ea, 0.0);
                line(c, d, l, "ea", &[(ex, pl.y0), (ex, pl.y1)], C_DOWN, 3.0, true, t)?;
                txt(c, d, l, "eat", &format!("$E_a$ = {} kJ/mol", sig(ea, 4)), ex + 10.0, pl.y1 - 6.0, 20.0, C_DOWN, "left", t)?;
                legend(c, d, l, "lg", &[(&format!("{} K", sig(t1, 4)), PAL[0]), (&format!("{} K", sig(t2, 4)), PAL[2])], pl.x1 - 130.0, pl.y1 - 60.0, t)
            })?;
            summary = format!("Energy distribution `{id}`: {} % above Ea at {} K, {} % at {} K", sig(f1 * 100.0, 3), sig(t1, 4), sig(f2 * 100.0, 3), sig(t2, 4));
        }
        _ => {
            let ea = pos(a.ea.unwrap_or(50.0), "ea")?;
            let tk = pos(a.t.unwrap_or(300.0), "t")?;
            let p = a.steric.unwrap_or(0.3);
            if !(p.is_finite() && p > 0.0 && p <= 1.0) {
                return Err(ToolError("steric is above 0 and at most 1".into()));
            }
            let fe = (-ea * 1000.0 / (rx::R * tk)).exp();
            let eff = fe * p;
            data["fraction_ea"] = json!(fe);
            data["effective"] = json!(eff);
            let lines: Vec<(String, &str)> = vec![
                (format!("$E_a$ = {} kJ/mol at {} K", sig(ea, 4), sig(tk, 4)), C_DOWN),
                (format!("enough energy: {:.3e}", fe), C_UP),
                (format!("right orientation: {}", sig(p, 3)), C_UP),
                (format!("effective: {:.3e}", eff), GREEN),
                (format!("about 1 in {:.3e} collisions", 1.0 / eff), GREEN),
                ("both conditions are needed".into(), C_DIM),
            ];
            created = draw(s, &cm, &id, &wid, "Effective collisions", &lines, fade, &mut data, |c, d, l, _r, t| collision(c, d, l, t))?;
            summary = format!("Collisions `{id}`: effective fraction {:.2e}", eff);
        }
    }
    Ok(Outcome::new(summary).created(created).data(data))
}

/// A dot on the curve with dashed drops to both axes and an optional `\tex` label.
#[allow(clippy::too_many_arguments)]
fn half_marker(c: &mut Ctx, d: &mut Doc, l: &Card, pl: &Plot, n: &str, x: f64, y: f64, label: &str, t: f64) -> Result<()> {
    let (px, py) = pl.px(x, y);
    line(c, d, l, &format!("{n}v"), &[(px, pl.y0), (px, py)], C_DIM, 1.5, true, t)?;
    line(c, d, l, &format!("{n}h"), &[(pl.x0, py), (px, py)], C_DIM, 1.5, true, t)?;
    dot(c, d, l, &format!("{n}d"), px, py, 7.0, C_DOWN, t)?;
    if !label.is_empty() {
        math(c, d, l, &format!("{n}l"), label, px + 12.0, py + 22.0, 26.0, C_DOWN, "left", t)?;
    }
    Ok(())
}

/// Three collisions of X-Y with Z.
fn collision(c: &mut Ctx, d: &mut Doc, l: &Card, t: f64) -> Result<()> {
    let gap = 18.0;
    let pw = (l.w() - 56.0 - 2.0 * gap) / 3.0;
    let cases = [("too little energy", "E below $E_a$", 1), ("wrong orientation", "Z hits X, not Y", 2), ("effective collision", "E above $E_a$, Z hits Y", 3)];
    let (yb, ya) = (l.h() - 250.0, l.h() - 420.0);
    for (i, (ttl, why, kind)) in cases.into_iter().enumerate() {
        let x0 = 28.0 + i as f64 * (pw + gap);
        let cx = x0 + pw / 2.0 - 8.0;
        poly(c, d, l, &format!("pn{i}"), x0, 60.0, x0 + pw, l.h() - 96.0, "#10192f", 1.0, "#26324d", 1.5, t)?;
        txt(c, d, l, &format!("pt{i}"), ttl, x0 + pw / 2.0, l.h() - 120.0, 21.0, TXT, "center", t)?;
        txt(c, d, l, &format!("pb{i}"), "before", x0 + 10.0, yb + 56.0, 20.0, C_DIM, "left", t)?;
        txt(c, d, l, &format!("pa{i}"), "after", x0 + 10.0, ya + 56.0, 20.0, C_DIM, "left", t)?;
        let atom = |c: &mut Ctx, d: &mut Doc, n: &str, x: f64, y: f64, r: f64, col: &str, ch: &str| -> Result<()> {
            disc(c, d, l, n, x, y, r, col, t)?;
            txt(c, d, l, &format!("{n}t"), ch, x, y, 22.0, "#0b1224", "center", t)
        };
        // before
        let (zx, dirx, len) = match kind {
            1 => (cx + 74.0, -1.0, 16.0),
            2 => (cx - 74.0, 1.0, 36.0),
            _ => (cx + 74.0, -1.0, 36.0),
        };
        line(c, d, l, &format!("bd{i}"), &[(cx - 22.0, yb), (cx + 22.0, yb)], "#ffffff", 5.0, false, t)?;
        atom(c, d, &format!("x{i}"), cx - 22.0, yb, 22.0, PAL[0], "X")?;
        atom(c, d, &format!("y{i}"), cx + 22.0, yb, 22.0, PAL[3], "Y")?;
        atom(c, d, &format!("z{i}"), zx, yb, 18.0, PAL[1], "Z")?;
        arrow(c, d, l, &format!("v{i}"), (zx, yb + 38.0), (zx + dirx * len, yb + 38.0), C_DOWN, t)?;
        // after
        if kind == 3 {
            atom(c, d, &format!("xa{i}"), cx - 62.0, ya, 22.0, PAL[0], "X")?;
            arrow(c, d, l, &format!("va{i}"), (cx - 62.0, ya + 38.0), (cx - 62.0 - 30.0, ya + 38.0), C_DOWN, t)?;
            line(c, d, l, &format!("bda{i}"), &[(cx + 4.0, ya), (cx + 44.0, ya)], "#ffffff", 5.0, false, t)?;
            atom(c, d, &format!("ya{i}"), cx + 4.0, ya, 22.0, PAL[3], "Y")?;
            atom(c, d, &format!("za{i}"), cx + 48.0, ya, 18.0, PAL[1], "Z")?;
        } else {
            line(c, d, l, &format!("bda{i}"), &[(cx - 22.0, ya), (cx + 22.0, ya)], "#ffffff", 5.0, false, t)?;
            atom(c, d, &format!("xa{i}"), cx - 22.0, ya, 22.0, PAL[0], "X")?;
            atom(c, d, &format!("ya{i}"), cx + 22.0, ya, 22.0, PAL[3], "Y")?;
            let (zx2, dx) = if kind == 1 { (cx + 74.0, 1.0) } else { (cx - 74.0, -1.0) };
            atom(c, d, &format!("za{i}"), zx2, ya, 18.0, PAL[1], "Z")?;
            arrow(c, d, l, &format!("va{i}"), (zx2, ya + 38.0), (zx2 + dx * 24.0, ya + 38.0), C_DOWN, t)?;
        }
        txt(c, d, l, &format!("vd{i}"), if kind == 3 { "X + YZ" } else { "no reaction" }, x0 + pw / 2.0, ya - 74.0, 24.0, if kind == 3 { GREEN } else { RED }, "center", t)?;
        txt(c, d, l, &format!("why{i}"), why, x0 + pw / 2.0, 100.0, 20.0, C_DIM, "center", t)?;
    }
    math(c, d, l, "law", "\\text{rate} \\propto Z\\, p\\, e^{-E_a/RT}", l.w() / 2.0, 34.0, 28.0, C_DOWN, "center", t).map(|_| ())
}
