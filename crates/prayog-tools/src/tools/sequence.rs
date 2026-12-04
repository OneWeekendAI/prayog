//! Tier 2 `sequence` (toolset graph): sequences on existing axes, in three modes. "cobweb" iterates x_{n+1} = f(x_n)
//! (curve, diagonal and the animated cobweb path), "staircase" plots terms a_n over n (explicit formula or
//! recurrence) with an optional limit line, epsilon band and the index N beyond which every term is inside the band,
//! and "partial_sums" draws growing bars S_1..S_N of a series. Built ONLY by calling tier-1 tools (`graph_function`,
//! `shape_polyline`, `shape_point`, `shape_polygon`, `shape_rect`, `shape_segment`,
//! `text_add`, `group_create`, `anim_draw`, `anim_fade_in`). The numerics are pure functions so other tools can reuse them.
use super::build::*;
use super::graph_field::axes_of;
use super::linear::{style_json, want_id};
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::{call_nested, ToolDef};
use crate::scene::{action_span, arr};
use crate::session::{Doc, Session};
use crate::tool;
use crate::types::check_expr;
use prayog_core::expr::Expr;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

// ---------------------------------------------------------------- pure numerics

fn clean(v: f64) -> f64 {
    let r = (v * 1e9).round() / 1e9;
    if r == 0.0 { 0.0 } else { r }
}

/// x_0, x_1, ..., x_steps of x_{n+1} = f(x_n). Stops early (shorter vector) when a term is undefined or not finite.
pub fn iterate(f: &dyn Fn(f64) -> Option<f64>, x0: f64, steps: usize) -> Vec<f64> {
    let mut v = vec![x0];
    for _ in 0..steps {
        match f(*v.last().unwrap_or(&x0)) {
            Some(y) if y.is_finite() => v.push(y),
            _ => break,
        }
    }
    v
}

/// Does the orbit settle? Iterates up to 20000 times; true with the limit when two successive terms agree to 1e-9
/// (relative to max(1, |x|)), false (no limit) for a periodic, chaotic, divergent or undefined orbit.
pub fn orbit_limit(f: &dyn Fn(f64) -> Option<f64>, x0: f64) -> Option<f64> {
    let mut x = x0;
    for _ in 0..20000 {
        let y = f(x).filter(|y| y.is_finite())?;
        if (y - x).abs() < 1e-9 * 1f64.max(y.abs()) {
            return Some(y);
        }
        x = y;
    }
    None
}

/// Roots of f(x) - x inside [lo, hi]: sign changes of a 4000-cell scan refined by bisection (poles are rejected),
/// plus exact zeros; sorted and deduplicated.
pub fn fixed_points(f: &dyn Fn(f64) -> Option<f64>, lo: f64, hi: f64) -> Vec<f64> {
    let g = |x: f64| f(x).map(|y| y - x).filter(|v| v.is_finite());
    let cells = 4000;
    let h = (hi - lo) / cells as f64;
    let mut roots: Vec<f64> = vec![];
    let mut prev: Option<(f64, f64)> = None;
    for i in 0..=cells {
        let x = if i == cells { hi } else { lo + h * i as f64 };
        let Some(v) = g(x) else {
            prev = None;
            continue;
        };
        if v == 0.0 {
            roots.push(x);
        } else if let Some((px, pv)) = prev {
            if pv * v < 0.0 {
                let (mut a, mut b, mut fa) = (px, x, pv);
                for _ in 0..200 {
                    let m = 0.5 * (a + b);
                    let Some(fm) = g(m) else { break };
                    if fa * fm <= 0.0 {
                        b = m;
                    } else {
                        a = m;
                        fa = fm;
                    }
                }
                let r = 0.5 * (a + b);
                if g(r).is_some_and(|v| v.abs() < 1e-6 * (1.0 + r.abs())) {
                    roots.push(r);
                }
            }
        }
        prev = Some((x, v));
    }
    roots.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    roots.dedup_by(|a, b| (*a - *b).abs() < 1e-7 * (1.0 + b.abs()));
    roots
}

/// The smallest index N >= `first` such that |a_n - limit| < eps for EVERY n >= N (strict inequality), judged on the
/// terms `first..=first+horizon-1` (`term(i)` is a_{first+i}). None when a term near the horizon is still outside.
pub fn n_eps_index(term: &mut dyn FnMut(usize) -> Option<f64>, first: i64, horizon: usize, limit: f64, eps: f64) -> Option<i64> {
    let mut last_bad: Option<usize> = None;
    for i in 0..horizon {
        match term(i) {
            Some(a) if (a - limit).abs() < eps => {}
            _ => last_bad = Some(i),
        }
    }
    match last_bad {
        None => Some(first),
        Some(i) if i + 1 >= horizon => None,
        Some(i) => Some(first + i as i64 + 1),
    }
}

/// How the terms look: arithmetic (constant difference d) or geometric (constant ratio r), judged numerically.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Progression {
    Arithmetic { d: f64 },
    Geometric { r: f64 },
}

pub fn progression(a: &[f64]) -> Option<Progression> {
    if a.len() < 3 {
        return None;
    }
    let scale = a.iter().fold(0.0f64, |m, v| m.max(v.abs())).max(1e-300);
    let d = a[1] - a[0];
    if a.windows(2).all(|w| ((w[1] - w[0]) - d).abs() <= 1e-9 * scale) {
        return Some(Progression::Arithmetic { d });
    }
    if a.iter().all(|v| v.abs() > 1e-300) {
        let r = a[1] / a[0];
        if a.windows(2).all(|w| (w[1] / w[0] - r).abs() <= 1e-9 * (1.0 + r.abs())) {
            return Some(Progression::Geometric { r });
        }
    }
    None
}

/// Sum of the first `n` terms by the closed form, first term `a1`.
pub fn closed_sum(p: Progression, a1: f64, n: usize) -> f64 {
    let nf = n as f64;
    match p {
        Progression::Arithmetic { d } => nf / 2.0 * (2.0 * a1 + (nf - 1.0) * d),
        Progression::Geometric { r } if (r - 1.0).abs() < 1e-12 => nf * a1,
        Progression::Geometric { r } => a1 * (1.0 - r.powf(nf)) / (1.0 - r),
    }
}

// ---------------------------------------------------------------- args

shape_args!(
    SequenceArgs {
        /// "cobweb" | "staircase" | "partial_sums".
        mode: String,
        /// The axes to draw on (made with layout_axes). For staircase / partial_sums the x axis is the index n.
        axes: String,
        /// cobweb: f(x) of x_{n+1} = f(x_n), an expression in `x` (scene variables allowed). staircase: the same f for a
        /// recurrence a_{n+1} = f(a_n) (give `a0`).
        f: Option<String>,
        /// cobweb: the starting value x_0 (must lie in the x range).
        x0: Option<f64>,
        /// staircase recurrence: the first term a_`start`.
        a0: Option<f64>,
        /// staircase explicit formula for a_n, or partial_sums term(n): an expression in `n` and `values`
        /// (e.g. "1/n", "a+d*n", "a*r^n", "1/2^n").
        formula: Option<String>,
        /// Named constants usable in `formula`, e.g. {"a": 3, "d": 2}.
        values: Option<BTreeMap<String, f64>>,
        /// cobweb: number of iterations drawn (default 12, 1..=200). Convergence is judged on a long silent run.
        steps: Option<u32>,
        /// staircase / partial_sums: the first index (default 1; 0 allowed).
        start: Option<i64>,
        /// staircase / partial_sums: how many terms (default: up to the right end of the axes; 1..=200).
        terms: Option<u32>,
        /// staircase: "points" (default) or "steps" (also draws the step line holding each term until the next).
        display: Option<String>,
        /// staircase / partial_sums: a horizontal limit line y = L (staircase: also needed for `eps`).
        limit: Option<f64>,
        /// staircase: an epsilon band L +- eps around `limit`; data.n_eps is the smallest N such that |a_n - L| < eps
        /// for every n >= N.
        eps: Option<f64>,
        /// partial_sums: write each partial sum above its bar (default false).
        value_labels: Option<bool>,
        /// Seconds per drawn step / bar / term (default 0.5 cobweb, 0.2 otherwise).
        step_time: Option<f64>,
        /// Scene time the animation starts (default: after everything so far).
        begin: Option<f64>,
    }
);

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("sequence", "graph", 2, "Sequences on existing axes, by `mode`. \"cobweb\": iterate x_{n+1} = f(x_n) from x0 for `steps` steps on axes: draws y = f(x), the diagonal y = x and the cobweb path (vertical to the curve, horizontal to the diagonal), animated step by step, and marks the fixed points. Returns data {orbit, fixed_points (numeric roots of f(x) - x in the axes range), converges, limit} (converges: the orbit settles to 1e-9 within 20000 iterations, judged beyond the drawn steps; limit null otherwise). \"staircase\": terms a_n as points (display \"steps\" adds the holding step line) over n, from an explicit `formula` in n or a recurrence `f` with `a0`; optional `limit` line, `eps` band and the index data.n_eps (smallest N with |a_n - L| < eps for all n >= N, strict, judged up to n = 100000; null when never). Returns terms, sums (cumulative), and for arithmetic / geometric terms data.progression, data.sum_n (closed form S_N of the plotted terms: AP N/2 (2a + (N-1)d), GP a (1-r^N)/(1-r)) and for |r| < 1 data.sum_inf. \"partial_sums\": bars for S_k of a series `formula` term(n), k = start..start+terms-1, optional limit line (e.g. the total), `value_labels`, returns data.sums; each bar grows smoothly from 0 to S_k in its own time slot, one after the other (height driven by a smoothstep of the variable <id>_g). Ids: <id>_f / <id>_diag / <id>_w<k> / <id>_x0 / <id>_fp<k> / <id>_lim (cobweb), <id>_pt<n> / <id>_step<n> / <id>_limit / <id>_band / <id>_neps / <id>_neps_t (staircase), <id>_bar<k> / <id>_val<k> / <id>_limit (partial_sums); the whole drawing is group <id>. Data and ids are in `data` / `created`.", SequenceArgs, r#"{"mode":"cobweb","axes":"ax1","f":"cos(x)","x0":1,"steps":12}"#, sequence)]
}

// ---------------------------------------------------------------- helpers

struct Maker<'a> {
    ids: Vec<String>,
    caller: &'a str,
}
impl Maker<'_> {
    fn make(&mut self, s: &mut Session, tool: &str, id: String, mut args: Value) -> Result<()> {
        args["id"] = json!(id);
        call_nested(s, self.caller, tool, args)?;
        self.ids.push(id);
        Ok(())
    }
    fn anim(&self, s: &mut Session, tool: &str, target: &str, start: f64, dur: f64) -> Result<()> {
        call_nested(s, self.caller, tool, json!({"target": target, "start": (start * 1000.0).round() / 1000.0, "duration": (dur * 1000.0).round() / 1000.0}))?;
        Ok(())
    }
}

fn timeline_end_of(scene: &Value) -> f64 {
    arr(scene, "timeline").iter().map(|a| action_span(a).1).fold(0.0, f64::max)
}

/// An expression in one variable `var`, with the scene's variables (and `values`) substituted.
fn one_var(d: &Doc, src: &str, var: &str, values: &BTreeMap<String, f64>) -> Result<Expr> {
    let mut vs = vars(d);
    vs.push(var.to_string());
    vs.extend(values.keys().cloned());
    check_expr(src, &vs)?;
    let mut vals: Vec<(String, f64)> = d.scene.get("trackers").and_then(Value::as_object).map(|m| m.iter().filter_map(|(k, v)| v.as_f64().map(|x| (k.clone(), x))).collect()).unwrap_or_default();
    vals.retain(|(k, _)| !values.contains_key(k));
    vals.extend(values.iter().map(|(k, v)| (k.clone(), *v)));
    let refs: Vec<(&str, f64)> = vals.iter().map(|(k, v)| (k.as_str(), *v)).collect();
    Ok(Expr::parse(src).map_err(ToolError)?.subst(&refs))
}

fn ev(e: &Expr, var: &str, v: f64) -> Option<f64> {
    e.eval(&[(var, v)]).ok().filter(|r| r.is_finite())
}

fn inside(v: f64, r: [f64; 2]) -> bool {
    v >= r[0] - 1e-9 * (r[1] - r[0]).abs() && v <= r[1] + 1e-9 * (r[1] - r[0]).abs()
}

fn pj(x: f64, y: f64) -> Value {
    json!([x, y])
}

fn user_with(user: &Map<String, Value>, color: &str, width: f64) -> Map<String, Value> {
    let mut st = user.clone();
    st.entry("color").or_insert(json!(color));
    st.entry("width").or_insert(json!(width));
    st
}

fn finish(s: &mut Session, mk: Maker, c: &Common, base: &str, summary: String, data: Value) -> Result<Outcome> {
    if mk.ids.is_empty() {
        return Err("nothing to draw".into());
    }
    let mut g = json!({"ids": mk.ids, "id": base});
    if let Some(l) = &c.label {
        g["label"] = json!(l);
    }
    if let Some(gr) = &c.group {
        g["group"] = json!(gr);
    }
    if let Some(rv) = c.reveal {
        g["reveal"] = json!(rv);
    }
    let o = call_nested(s, mk.caller, "group_create", g)?;
    let mut out = Outcome::new(format!("{summary} as group `{base}`")).created(o.created);
    out.data = data;
    Ok(out)
}

// ---------------------------------------------------------------- entry

fn sequence(s: &mut Session, a: SequenceArgs) -> Result<Outcome> {
    if !matches!(a.mode.as_str(), "cobweb" | "staircase" | "partial_sums") {
        return Err(ToolError(format!("unknown mode `{}` (cobweb, staircase or partial_sums)", a.mode)));
    }
    if a.step_time.is_some_and(|t| !(t.is_finite() && (0.02..=10.0).contains(&t))) {
        return Err("step_time must be between 0.02 and 10 seconds".into());
    }
    if let Some(t) = a.begin.filter(|t| !(t.is_finite() && *t >= 0.0)) {
        return Err(ToolError(format!("begin {t} must be a time >= 0")));
    }
    if a.terms.is_some_and(|k| !(1..=200).contains(&k)) {
        return Err("terms must be between 1 and 200".into());
    }
    if let Some(d) = &a.display {
        if d != "points" && d != "steps" {
            return Err(ToolError(format!("unknown display `{d}` (points or steps)")));
        }
    }
    for v in a.values.iter().flat_map(|m| m.values()) {
        if !v.is_finite() {
            return Err("values must be finite numbers".into());
        }
    }
    match a.mode.as_str() {
        "cobweb" => cobweb(s, a),
        "staircase" => staircase(s, a),
        _ => partial_sums(s, a),
    }
}

fn t_begin(s: &Session, a: &SequenceArgs) -> f64 {
    a.begin.unwrap_or_else(|| (timeline_end_of(s.scene()) * 100.0).round() / 100.0)
}

// ---------------------------------------------------------------- cobweb

fn cobweb(s: &mut Session, a: SequenceArgs) -> Result<Outcome> {
    let fsrc = a.f.clone().ok_or("cobweb needs `f`, e.g. \"cos(x)\"")?;
    let x0 = a.x0.ok_or("cobweb needs `x0`, the starting value")?;
    let steps = a.steps.unwrap_or(12);
    if !(1..=200).contains(&steps) {
        return Err("steps must be between 1 and 200".into());
    }
    if a.values.is_some() {
        return Err("`values` is only for staircase / partial_sums; use scene variables (var_add) in cobweb".into());
    }
    let c = a.common();
    let base = want_id(s, &c, "cobweb")?;
    let (xr, yr) = axes_of(s.doc(), &a.axes)?;
    if !x0.is_finite() || !inside(x0, xr) {
        return Err(ToolError(format!("x0 = {} is outside the axes x range {}..{}", n(x0), n(xr[0]), n(xr[1]))));
    }
    let fe = one_var(s.doc(), &fsrc, "x", &BTreeMap::new())?;
    let f = |x: f64| ev(&fe, "x", x);
    let orbit = iterate(&f, x0, steps as usize);
    let fps = fixed_points(&f, xr[0], xr[1]);
    let limit = orbit_limit(&f, x0).map(clean);
    let user = style_json(&a.style);
    let dt = a.step_time.unwrap_or(0.5);
    let t0 = t_begin(s, &a);
    let base_y = if inside(0.0, yr) { 0.0 } else { yr[0] };
    s.batch("sequence", |s| {
        let mut mk = Maker { ids: vec![], caller: "sequence" };
        mk.make(s, "graph_function", format!("{base}_f"), json!({"on": a.axes, "expr": fsrc.trim(), "style": {"color": "primary", "width": 3}}))?;
        mk.make(s, "graph_function", format!("{base}_diag"), json!({"on": a.axes, "expr": "x", "style": {"color": "muted", "width": 2, "dash": "dashed"}}))?;
        mk.anim(s, "anim_draw", &format!("{base}_f"), t0, 0.8)?;
        mk.anim(s, "anim_draw", &format!("{base}_diag"), t0, 0.8)?;
        mk.make(s, "shape_point", format!("{base}_x0"), json!({"at": pj(x0, base_y), "space": a.axes, "radius": 6, "style": {"color": "warn"}}))?;
        mk.anim(s, "anim_fade_in", &format!("{base}_x0"), t0 + 0.9, 0.3)?;
        let mut drawn = 0usize;
        for k in 0..orbit.len().saturating_sub(1) {
            let (xk, xn) = (orbit[k], orbit[k + 1]);
            let start = if k == 0 { pj(xk, base_y) } else { pj(xk, xk) };
            // stop once the path leaves the axes
            if !(inside(xn, xr) && inside(xn, yr) && inside(xk, xr)) {
                break;
            }
            let id = format!("{base}_w{}", k + 1);
            mk.make(s, "shape_polyline", id.clone(), json!({"points": [start, pj(xk, xn), pj(xn, xn)], "space": a.axes, "style": user_with(&user, "accent", 2.5)}))?;
            mk.anim(s, "anim_draw", &id, t0 + 1.0 + k as f64 * dt, dt * 0.9)?;
            drawn += 1;
        }
        let end = t0 + 1.0 + drawn as f64 * dt;
        for (k, p) in fps.iter().enumerate() {
            let id = format!("{base}_fp{}", k + 1);
            mk.make(s, "shape_point", id.clone(), json!({"at": pj(*p, *p), "space": a.axes, "radius": 7, "style": {"color": "good"}}))?;
            mk.anim(s, "anim_fade_in", &id, end, 0.4)?;
        }
        if let Some(l) = limit.filter(|l| inside(*l, xr) && inside(*l, yr)) {
            let id = format!("{base}_lim");
            // top-left corner of the axes: clear of the curve and the diagonal
            let (lx, ly) = (xr[0] + (xr[1] - xr[0]) * 0.03, yr[1] - (yr[1] - yr[0]) * 0.08);
            mk.make(s, "text_add", id.clone(), json!({"text": format!("x* ≈ {}", n(l)), "at": pj(lx, ly), "space": a.axes, "size": 22, "align": "left", "style": {"color": "good"}}))?;
            mk.anim(s, "anim_fade_in", &id, end, 0.4)?;
        }
        let summary = format!("cobweb of x -> {} from {}: {} step(s) drawn, {} fixed point(s), {}", fsrc.trim(), n(x0), drawn, fps.len(), if limit.is_some() { "converges" } else { "does not converge" });
        let data = json!({"orbit": orbit, "fixed_points": fps.iter().map(|p| clean(*p)).collect::<Vec<_>>(), "converges": limit.is_some(), "limit": limit, "start": t0, "end": end + 0.4});
        finish(s, mk, &c, &base, summary, data)
    })
}

// ---------------------------------------------------------------- terms (staircase / partial_sums)

struct Terms {
    first: i64,
    vals: Vec<f64>,
}

fn n_terms(a: &SequenceArgs, xr: [f64; 2], first: i64) -> usize {
    a.terms.map(|k| k as usize).unwrap_or_else(|| ((xr[1].floor() as i64 - first + 1).max(1) as usize).min(200))
}

fn first_index(a: &SequenceArgs) -> Result<i64> {
    let first = a.start.unwrap_or(1);
    if !(0..=1_000_000).contains(&first) {
        return Err("start must be between 0 and 1000000".into());
    }
    Ok(first)
}

// ---------------------------------------------------------------- staircase

fn staircase(s: &mut Session, a: SequenceArgs) -> Result<Outcome> {
    if a.eps.is_some() && a.limit.is_none() {
        return Err("eps needs `limit` (the band is limit +- eps)".into());
    }
    if let Some(e) = a.eps {
        if !(e.is_finite() && e > 0.0) {
            return Err("eps must be a positive number".into());
        }
    }
    if a.limit.is_some_and(|l| !l.is_finite()) {
        return Err("limit must be a finite number".into());
    }
    let values = a.values.clone().unwrap_or_default();
    let first = first_index(&a)?;
    let c = a.common();
    let base = want_id(s, &c, "seq")?;
    let (xr, yr) = axes_of(s.doc(), &a.axes)?;
    let count = n_terms(&a, xr, first);
    // a_n as a function of the position i (index first + i)
    enum Gen {
        Formula(Expr),
        Recur(Expr, f64),
    }
    let gen = match (&a.formula, &a.f) {
        (Some(_), Some(_)) => return Err("give either `formula` (explicit) or `f` with `a0` (recurrence), not both".into()),
        (Some(fm), None) => Gen::Formula(one_var(s.doc(), fm, "n", &values)?),
        (None, Some(fr)) => Gen::Recur(one_var(s.doc(), fr, "x", &values)?, a.a0.ok_or("a recurrence needs `a0`, the first term")?),
        (None, None) => return Err("staircase needs `formula` (in n) or `f` with `a0`".into()),
    };
    let make_terms = |len: usize| -> Vec<Option<f64>> {
        match &gen {
            Gen::Formula(e) => (0..len).map(|i| ev(e, "n", (first + i as i64) as f64)).collect(),
            Gen::Recur(e, a0) => {
                let mut v = Vec::with_capacity(len);
                let mut cur = Some(*a0).filter(|x| x.is_finite());
                for _ in 0..len {
                    v.push(cur);
                    cur = cur.and_then(|x| ev(e, "x", x));
                }
                v
            }
        }
    };
    let all = make_terms(count);
    if all.iter().any(Option::is_none) {
        return Err("a term is undefined or not finite; adjust `start` / `terms` or the formula".into());
    }
    let tv: Vec<f64> = all.iter().map(|v| v.unwrap_or(0.0)).collect();
    let terms = Terms { first, vals: tv };
    let mut sums = vec![];
    let mut acc = 0.0;
    for v in &terms.vals {
        acc += v;
        sums.push(acc);
    }
    let prog = progression(&terms.vals);
    let n_eps = match (a.limit, a.eps) {
        (Some(l), Some(e)) => {
            const H: usize = 100_000;
            let long = make_terms(H);
            n_eps_index(&mut |i| long[i], first, H, l, e)
        }
        _ => None,
    };
    let user = style_json(&a.style);
    let dt = a.step_time.unwrap_or(0.2);
    let t0 = t_begin(s, &a);
    let steps_line = a.display.as_deref() == Some("steps");
    let mut warns = vec![];
    if a.eps.is_some() && n_eps.is_none() {
        warns.push("the terms never settle inside the band (within 100000 terms): n_eps is null".to_string());
    }
    let mut out = s.batch("sequence", |s| {
        let mut mk = Maker { ids: vec![], caller: "sequence" };
        let mut shown = 0usize;
        if let Some(l) = a.limit.filter(|l| inside(*l, yr)) {
            mk.make(s, "shape_segment", format!("{base}_limit"), json!({"from": pj(xr[0], l), "to": pj(xr[1], l), "space": a.axes, "style": {"color": "good", "width": 2, "dash": "dashed"}}))?;
            mk.anim(s, "anim_draw", &format!("{base}_limit"), t0, 0.6)?;
        }
        if let (Some(l), Some(e)) = (a.limit, a.eps) {
            let (lo, hi) = ((l - e).max(yr[0]), (l + e).min(yr[1]));
            if hi > lo {
                mk.make(s, "shape_polygon", format!("{base}_band"), json!({"points": [pj(xr[0], lo), pj(xr[1], lo), pj(xr[1], hi), pj(xr[0], hi)], "space": a.axes, "style": {"color": "good", "fill": "good", "fill_opacity": 0.15, "width": 1, "opacity": 0.8}}))?;
                mk.anim(s, "anim_fade_in", &format!("{base}_band"), t0 + 0.3, 0.6)?;
            }
        }
        let t1 = t0 + 0.8;
        for (i, v) in terms.vals.iter().enumerate() {
            let nn = terms.first + i as i64;
            let x = nn as f64;
            let at = t1 + i as f64 * dt;
            if !(inside(x, xr) && inside(*v, yr)) {
                continue;
            }
            if steps_line && i + 1 < terms.vals.len() && inside(x + 1.0, xr) {
                let nv = terms.vals[i + 1];
                let id = format!("{base}_step{nn}");
                let mut pts = vec![pj(x, *v), pj(x + 1.0, *v)];
                if inside(nv, yr) {
                    pts.push(pj(x + 1.0, nv));
                }
                mk.make(s, "shape_polyline", id.clone(), json!({"points": pts, "space": a.axes, "style": user_with(&user, "muted", 2.0)}))?;
                mk.anim(s, "anim_draw", &id, at, dt)?;
            }
            let id = format!("{base}_pt{nn}");
            mk.make(s, "shape_point", id.clone(), json!({"at": pj(x, *v), "space": a.axes, "radius": 5, "style": {"color": user.get("color").cloned().unwrap_or(json!("primary"))}}))?;
            mk.anim(s, "anim_fade_in", &id, at, dt.min(0.4))?;
            shown += 1;
        }
        let end = t1 + terms.vals.len() as f64 * dt;
        if let Some(nv) = n_eps.filter(|k| inside(*k as f64, xr)) {
            let x = nv as f64;
            mk.make(s, "shape_segment", format!("{base}_neps"), json!({"from": pj(x, yr[0]), "to": pj(x, yr[1]), "space": a.axes, "style": {"color": "warn", "width": 2, "dash": "dashed"}}))?;
            mk.anim(s, "anim_draw", &format!("{base}_neps"), end, 0.5)?;
            let pad = (yr[1] - yr[0]) * 0.06;
            mk.make(s, "text_add", format!("{base}_neps_t"), json!({"text": format!("N = {nv}"), "at": pj(x + (xr[1] - xr[0]) * 0.01, yr[1] - pad), "space": a.axes, "size": 22, "align": "left", "style": {"color": "warn"}}))?;
            mk.anim(s, "anim_fade_in", &format!("{base}_neps_t"), end, 0.4)?;
        }
        let nt = terms.vals.len();
        let mut data = json!({
            "terms": terms.vals,
            "indices": (0..nt).map(|i| terms.first + i as i64).collect::<Vec<_>>(),
            "sums": sums,
            "n_eps": n_eps,
            "progression": Value::Null,
            "sum_n": Value::Null,
            "sum_inf": Value::Null,
            "start": t0,
            "end": end + 0.5,
        });
        match prog {
            Some(p @ Progression::Arithmetic { d }) => {
                data["progression"] = json!({"kind": "arithmetic", "a": terms.vals[0], "d": d});
                data["sum_n"] = json!(closed_sum(p, terms.vals[0], nt));
            }
            Some(p @ Progression::Geometric { r }) => {
                data["progression"] = json!({"kind": "geometric", "a": terms.vals[0], "r": r});
                data["sum_n"] = json!(closed_sum(p, terms.vals[0], nt));
                if r.abs() < 1.0 {
                    data["sum_inf"] = json!(terms.vals[0] / (1.0 - r));
                }
            }
            None => {}
        }
        let summary = format!("{shown} of {nt} term(s) plotted{}", n_eps.map(|k| format!(", n_eps = {k}")).unwrap_or_default());
        finish(s, mk, &c, &base, summary, data)
    })?;
    out.warnings.extend(warns);
    Ok(out)
}

// ---------------------------------------------------------------- partial sums

fn partial_sums(s: &mut Session, a: SequenceArgs) -> Result<Outcome> {
    let fm = a.formula.clone().ok_or("partial_sums needs `formula`, the term as an expression in n")?;
    if a.limit.is_some_and(|l| !l.is_finite()) {
        return Err("limit must be a finite number".into());
    }
    let values = a.values.clone().unwrap_or_default();
    let first = first_index(&a)?;
    let c = a.common();
    let base = want_id(s, &c, "ps")?;
    let (xr, yr) = axes_of(s.doc(), &a.axes)?;
    let count = n_terms(&a, xr, first);
    let e = one_var(s.doc(), &fm, "n", &values)?;
    let mut sums = vec![];
    let mut acc = 0.0;
    for i in 0..count {
        acc += ev(&e, "n", (first + i as i64) as f64).ok_or_else(|| ToolError(format!("term n = {} is undefined or not finite", first + i as i64)))?;
        sums.push(acc);
    }
    let user = style_json(&a.style);
    let dt = a.step_time.unwrap_or(0.2);
    let t0 = t_begin(s, &a);
    let labels = a.value_labels == Some(true);
    let mut warns = vec![];
    let out = s.batch("sequence", |s| {
        let mut mk = Maker { ids: vec![], caller: "sequence" };
        if let Some(l) = a.limit.filter(|l| inside(*l, yr)) {
            mk.make(s, "shape_segment", format!("{base}_limit"), json!({"from": pj(xr[0], l), "to": pj(xr[1], l), "space": a.axes, "style": {"color": "good", "width": 2, "dash": "dashed"}}))?;
            mk.anim(s, "anim_draw", &format!("{base}_limit"), t0, 0.6)?;
        }
        let t1 = t0 + 0.6;
        let gv = format!("{base}_g");
        call_nested(s, "sequence", "var_add", json!({"name": gv, "value": 0}))?;
        call_nested(s, "sequence", "anim_tween_var", json!({"var": gv, "from": 0, "to": sums.len(), "start": (t1 * 1000.0).round() / 1000.0, "duration": ((sums.len() as f64 * dt) * 1000.0).round() / 1000.0, "ease": "linear"}))?;
        let mut clipped = 0;
        for (i, sv) in sums.iter().enumerate() {
            let k = first + i as i64;
            let x = k as f64;
            if !inside(x, xr) {
                continue;
            }
            let top = sv.clamp(yr[0], yr[1]);
            if (top - sv).abs() > 1e-12 {
                clipped += 1;
            }
            let h = top.abs();
            if h < 1e-12 {
                continue;
            }
            let mut st = user_with(&user, "primary", 2.0);
            st.entry("fill").or_insert(json!("primary"));
            st.entry("fill_opacity").or_insert(json!(0.65));
            let id = format!("{base}_bar{k}");
            // the bar's height follows the growth variable: smoothstep of (g - i) clamped to [0, 1], so each bar
            // rises continuously (eased) from 0 to S_k during its own slot
            let u = format!("min(1,max(0,{gv}-{i}))");
            let hy = format!("{}*({u}^2*(3-2*{u}))", n(top));
            let (xl, xrr) = (x - 0.35, x + 0.35);
            mk.make(s, "shape_polygon", id.clone(), json!({"points": [pj(xl, 0.0), pj(xrr, 0.0), json!([xrr, hy.clone()]), json!([xl, hy])], "space": a.axes, "style": st}))?;
            mk.anim(s, "anim_fade_in", &id, t1 + i as f64 * dt, 0.05)?;
            if labels {
                let lid = format!("{base}_val{k}");
                let pad = (yr[1] - yr[0]) * 0.045;
                let ly = if top >= 0.0 { top + pad } else { top - pad };
                mk.make(s, "text_add", lid.clone(), json!({"text": n(clean(*sv)), "at": pj(x, ly), "space": a.axes, "size": 18, "align": "center", "style": {"color": "muted"}}))?;
                mk.anim(s, "anim_fade_in", &lid, t1 + (i + 1) as f64 * dt, dt.min(0.5))?;
            }
        }
        if clipped > 0 {
            warns.push(format!("{clipped} bar(s) exceed the y range and are cut off; widen y_range"));
        }
        let end = t1 + sums.len() as f64 * dt;
        let summary = format!("{} partial sum bar(s), S = {}", sums.len(), n(*sums.last().unwrap_or(&0.0)));
        let data = json!({"sums": sums, "indices": (0..sums.len()).map(|i| first + i as i64).collect::<Vec<_>>(), "start": t0, "end": end + 0.3});
        finish(s, mk, &c, &base, summary, data)
    })?;
    let mut out = out;
    out.warnings.extend(warns);
    Ok(out)
}
