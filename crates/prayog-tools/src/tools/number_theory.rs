//! Tier 2 `number_theory` (toolset graph): three pictures of whole numbers. "sieve" animates the Sieve of Eratosthenes
//! on a grid 1..n (each prime p up to sqrt(n) strikes its multiples from p^2, then the primes light up), "clock" is a
//! modular clock with addition hops or a times-table chord pattern, and "factor_tree" splits n into its smallest prime
//! factor and cofactor repeatedly (optionally beside a second tree, with gcd and lcm). The arithmetic (sieve,
//! factorize, gcd, lcm, modular add and multiply, the times table) is pure functions other tools can reuse.
//! Built ONLY from tier-1 tools (`shape_rect`, `shape_circle`, `shape_point`, `shape_segment`, `shape_polyline`,
//! `text_add`, `group_create`, `anim_fade_in`, `anim_draw`, `anim_recolor`).
use super::build::*;
use super::linear::want_id;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::{call_nested, ToolDef};
use crate::scene::{action_span, arr};
use crate::session::Session;
use crate::tool;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

// ---------------------------------------------------------------- pure arithmetic

/// All primes <= n by the Sieve of Eratosthenes.
pub fn sieve(n: u32) -> Vec<u32> {
    let n = n as usize;
    if n < 2 {
        return vec![];
    }
    let mut composite = vec![false; n + 1];
    let mut p = 2;
    while p * p <= n {
        if !composite[p] {
            let mut m = p * p;
            while m <= n {
                composite[m] = true;
                m += p;
            }
        }
        p += 1;
    }
    (2..=n).filter(|i| !composite[*i]).map(|i| i as u32).collect()
}

/// The sieve step by step: for every prime p with p*p <= n (in order) all multiples of p from p^2 up to n
/// (including ones an earlier prime already struck).
pub fn sieve_steps(n: u32) -> Vec<(u32, Vec<u32>)> {
    sieve(n).into_iter().take_while(|p| (*p as u64) * (*p as u64) <= n as u64).map(|p| (p, ((p * p)..=n).step_by(p as usize).collect())).collect()
}

/// Prime factors of n with multiplicity, ascending (empty for n < 2).
pub fn factorize(mut n: u64) -> Vec<u64> {
    let mut v = vec![];
    let mut p = 2;
    while p * p <= n {
        while n.is_multiple_of(p) {
            v.push(p);
            n /= p;
        }
        p += if p == 2 { 1 } else { 2 };
    }
    if n > 1 {
        v.push(n);
    }
    v
}

/// {prime: exponent} of a factor list.
pub fn exponents(factors: &[u64]) -> BTreeMap<u64, u32> {
    let mut m = BTreeMap::new();
    for p in factors {
        *m.entry(*p).or_insert(0) += 1;
    }
    m
}

pub fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

pub fn lcm(a: u64, b: u64) -> u64 {
    if a == 0 || b == 0 { 0 } else { a / gcd(a, b) * b }
}

/// a mod m in 0..m (also for negative a).
pub fn modulo(a: i64, m: u32) -> u32 {
    a.rem_euclid(m as i64) as u32
}

pub fn mod_add(a: i64, b: i64, m: u32) -> u32 {
    modulo(a.rem_euclid(m as i64) + b.rem_euclid(m as i64), m)
}

pub fn mod_mul(a: i64, b: i64, m: u32) -> u32 {
    modulo(a.rem_euclid(m as i64) * b.rem_euclid(m as i64), m)
}

/// The times-table map i -> k*i mod m for i = 0..m-1.
pub fn times_table(m: u32, k: i64) -> Vec<(u32, u32)> {
    (0..m).map(|i| (i, mod_mul(i as i64, k, m))).collect()
}

/// "360 = 2^3 * 3^2 * 5" (a prime reads "97 = 97").
pub fn equation(n: u64, ex: &BTreeMap<u64, u32>, latex: bool) -> String {
    let parts: Vec<String> = ex
        .iter()
        .map(|(p, e)| match (*e, latex) {
            (1, _) => p.to_string(),
            (e, true) => format!("{p}^{{{e}}}"),
            (e, false) => format!("{p}^{e}"),
        })
        .collect();
    format!("{n} = {}", parts.join(if latex { " \\cdot " } else { " * " }))
}

/// One node of a factor tree: the splitting spine runs down and to the right, each prime leaf hangs to its left.
#[derive(Debug, Clone, PartialEq)]
pub struct TNode {
    pub value: u64,
    pub level: usize,
    /// Horizontal slot (leaves of the spine node at slot i sit at i - 1, its cofactor at i + 1).
    pub slot: i32,
    pub prime: bool,
    pub parent: Option<usize>,
}

/// The factor tree of n >= 2: a composite node splits into its smallest prime factor (a leaf) and the cofactor.
pub fn factor_tree(n: u64) -> Vec<TNode> {
    let mut nodes = vec![TNode { value: n, level: 0, slot: 0, prime: factorize(n).len() == 1, parent: None }];
    let mut cur = 0;
    while !nodes[cur].prime {
        let v = nodes[cur].value;
        let p = factorize(v)[0];
        let (level, slot) = (nodes[cur].level + 1, nodes[cur].slot);
        nodes.push(TNode { value: p, level, slot: slot - 1, prime: true, parent: Some(cur) });
        let co = v / p;
        nodes.push(TNode { value: co, level, slot: slot + 1, prime: factorize(co).len() == 1, parent: Some(cur) });
        cur = nodes.len() - 1;
    }
    nodes
}

// ---------------------------------------------------------------- args

shape_args!(
    NumberTheoryArgs {
        /// "sieve" | "clock" | "factor_tree".
        mode: String,
        /// sieve: the grid holds 1..n (2..=400). factor_tree: the number to factor (2..=100000).
        n: Option<u32>,
        /// sieve: grid columns (default 10, 1..=40).
        cols: Option<u32>,
        /// clock: the modulus (2..=24).
        m: Option<u32>,
        /// clock: [a, b] shows a + b hopping round the clock and landing on (a + b) mod m (|b| <= 100).
        add: Option<[i64; 2]>,
        /// clock: k draws the times-table chords i -> k*i mod m for every i.
        times: Option<i64>,
        /// factor_tree: a second number whose tree is drawn side by side; adds gcd and lcm.
        with: Option<u32>,
        /// Canvas region [x, y, w, h] the drawing uses (default [40, 130, 1200, 540]).
        rect: Option<[f64; 4]>,
        /// Seconds per animation step (default 0.8 sieve step, 0.5 tree level, 0.5 clock hop, 0.1 chord).
        step_time: Option<f64>,
        /// Scene time the animation starts (default: after everything so far).
        begin: Option<f64>,
    }
);

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("number_theory", "graph", 2, "Number theory pictures, by `mode`. \"sieve\": the numbers 1..n (n 2..=400) in a grid (`cols`, default 10); for each prime p up to sqrt(n), in order, p flashes and its multiples from p^2 fade to a struck colour, then all primes light up and a caption reads \"<count> primes up to <n>\". Returns data {primes, count, steps:[{p, struck:[multiples of p from p^2, including ones already struck]}]}. \"clock\": a modular clock with points 0..m-1 on a circle (m 2..=24, 0 at the top, clockwise); `add` [a, b] hops b steps round from a and lands on (a + b) mod m, `times` k draws the chords i -> k*i mod m for all i (the times-table / cardioid pattern). Returns data {m, residues:[0..m-1], result (a + b mod m, null otherwise), chords:[[i, k*i mod m]] for times}. \"factor_tree\": n (2..=100000) splits into its smallest prime factor (highlighted leaf) and the cofactor repeatedly, with the final line \"n = 2^a * 3^b ...\"; `with` m draws m's tree beside it and adds gcd / lcm. Returns data {factors (primes with multiplicity, ascending), exponents {p: e}, equation, gcd, lcm (with only), with:{factors, exponents, equation}}. Ids: <id>_c<k> (cell text) / <id>_b<k> (prime highlight) / <id>_cap (sieve); <id>_pt<i> / <id>_lb<i> / <id>_ring / <id>_hop<k> / <id>_start / <id>_result / <id>_ch<i> / <id>_cap (clock); <id>_n<k> / <id>_p<k> / <id>_e<k> / <id>_eq (factor tree, second tree <id>_w_n<k> ...) and <id>_gl; the whole drawing is group <id>.", NumberTheoryArgs, r#"{"mode":"sieve","n":100}"#, number_theory)]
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
        call_nested(s, self.caller, tool, json!({"target": target, "start": r3(start), "duration": r3(dur)}))?;
        Ok(())
    }
    fn recolor(&self, s: &mut Session, target: &str, to: &str, start: f64, dur: f64) -> Result<()> {
        call_nested(s, self.caller, "anim_recolor", json!({"target": target, "to": to, "start": r3(start), "duration": r3(dur)}))?;
        Ok(())
    }
}

fn r3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

fn timeline_end_of(scene: &Value) -> f64 {
    arr(scene, "timeline").iter().map(|a| action_span(a).1).fold(0.0, f64::max)
}

fn finish(s: &mut Session, mk: Maker, c: &Common, base: &str, summary: String, data: Value, warnings: Vec<String>) -> Result<Outcome> {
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
    out.warnings.extend(warnings);
    Ok(out)
}

fn text(at: [f64; 2], t: &str, size: f64, align: &str, color: &str) -> Value {
    json!({"text": t, "at": at, "size": r3(size), "align": align, "style": {"color": color}})
}

fn check_rect(r: [f64; 4]) -> Result<()> {
    if r.iter().all(|v| v.is_finite()) && r[2] > 400.0 && r[3] > 300.0 {
        Ok(())
    } else {
        Err(ToolError(format!("rect {r:?} must be [x, y, w, h] with w > 400 and h > 300")))
    }
}

fn only(a: &NumberTheoryArgs, allowed: &[&str]) -> Result<()> {
    let given = [("n", a.n.is_some()), ("cols", a.cols.is_some()), ("m", a.m.is_some()), ("add", a.add.is_some()), ("times", a.times.is_some()), ("with", a.with.is_some())];
    for (k, g) in given {
        if g && !allowed.contains(&k) {
            return Err(ToolError(format!("`{k}` is not used by mode \"{}\"", a.mode)));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- entry

fn number_theory(s: &mut Session, a: NumberTheoryArgs) -> Result<Outcome> {
    if !matches!(a.mode.as_str(), "sieve" | "clock" | "factor_tree") {
        return Err(ToolError(format!("unknown mode `{}` (sieve, clock or factor_tree)", a.mode)));
    }
    if a.step_time.is_some_and(|t| !(t.is_finite() && (0.02..=10.0).contains(&t))) {
        return Err("step_time must be between 0.02 and 10 seconds".into());
    }
    if let Some(t) = a.begin.filter(|t| !(t.is_finite() && *t >= 0.0)) {
        return Err(ToolError(format!("begin {t} must be a time >= 0")));
    }
    let r = a.rect.unwrap_or([40.0, 130.0, 1200.0, 540.0]);
    check_rect(r)?;
    match a.mode.as_str() {
        "sieve" => {
            only(&a, &["n", "cols"])?;
            sieve_mode(s, a, r)
        }
        "clock" => {
            only(&a, &["m", "add", "times"])?;
            clock_mode(s, a, r)
        }
        _ => {
            only(&a, &["n", "with"])?;
            tree_mode(s, a, r)
        }
    }
}

fn t_begin(s: &Session, a: &NumberTheoryArgs) -> f64 {
    a.begin.unwrap_or_else(|| (timeline_end_of(s.scene()) * 100.0).round() / 100.0)
}

// ---------------------------------------------------------------- sieve

fn sieve_mode(s: &mut Session, a: NumberTheoryArgs, r: [f64; 4]) -> Result<Outcome> {
    let n = a.n.ok_or("sieve needs `n`, the largest number of the grid")?;
    if !(2..=400).contains(&n) {
        return Err(ToolError(format!("n = {n} must be between 2 and 400")));
    }
    let cols = a.cols.unwrap_or(10);
    if !(1..=40).contains(&cols) {
        return Err("cols must be between 1 and 40".into());
    }
    let com = a.common();
    let base = want_id(s, &com, "sieve")?;
    let t0 = t_begin(s, &a);
    let dt = a.step_time.unwrap_or(0.8);
    let primes = sieve(n);
    let steps = sieve_steps(n);
    let rows = n.div_ceil(cols) as f64;
    let colsf = cols as f64;
    let cap_h = 50.0;
    let cell = (r[2] / colsf).min((r[3] - cap_h) / rows).min(70.0);
    let mut warns = vec![];
    if cell < 22.0 {
        warns.push(format!("cells are only {:.0} px wide; use more `cols` or a larger rect to make the numbers readable", cell));
    }
    let size = (cell * 0.5).clamp(8.0, 30.0);
    let (gw, gx, gy) = (colsf * cell, r[0] + (r[2] - colsf * cell) / 2.0, r[1]);
    let centre = |k: u32| -> [f64; 2] {
        let (row, col) = ((k - 1) / cols, (k - 1) % cols);
        [r3(gx + (col as f64 + 0.5) * cell), r3(gy + (row as f64 + 0.5) * cell)]
    };
    let is_prime = |k: u32| primes.binary_search(&k).is_ok();
    let t_cells = t0 + 0.6;
    let mut struck = vec![false; n as usize + 1];
    let out = s.batch("number_theory", |s| {
        let mut mk = Maker { ids: vec![], caller: "number_theory" };
        for k in 1..=n {
            if is_prime(k) {
                mk.make(s, "shape_rect", format!("{base}_b{k}"), json!({"at": centre(k), "width": r3(cell * 0.9), "height": r3(cell * 0.9), "anchor": "center", "style": {"color": "good", "fill": "good", "fill_opacity": 0.28, "width": 1.5}}))?;
            }
        }
        for k in 1..=n {
            mk.make(s, "text_add", format!("{base}_c{k}"), text([centre(k)[0], r3(centre(k)[1] + size * 0.3)], &k.to_string(), size, "center", "primary"))?;
            mk.anim(s, "anim_fade_in", &format!("{base}_c{k}"), t0, 0.5)?;
        }
        mk.recolor(s, &format!("{base}_c1"), "muted", t_cells, 0.4)?;
        struck[1] = true;
        for (i, (p, multiples)) in steps.iter().enumerate() {
            let ts = t_cells + i as f64 * dt;
            mk.recolor(s, &format!("{base}_c{p}"), "warn", ts, dt * 0.3)?;
            for m in multiples {
                if !struck[*m as usize] {
                    struck[*m as usize] = true;
                    mk.recolor(s, &format!("{base}_c{m}"), "muted", ts + dt * 0.3, dt * 0.5)?;
                }
            }
        }
        let tf = t_cells + steps.len() as f64 * dt + 0.2;
        for p in &primes {
            mk.recolor(s, &format!("{base}_c{p}"), "good", tf, 0.5)?;
            mk.anim(s, "anim_fade_in", &format!("{base}_b{p}"), tf, 0.5)?;
        }
        let cap = format!("{} primes up to {n}", primes.len());
        mk.make(s, "text_add", format!("{base}_cap"), text([r3(gx + gw / 2.0), r3(gy + rows * cell + 30.0)], &cap, 28.0, "center", "good"))?;
        mk.anim(s, "anim_fade_in", &format!("{base}_cap"), tf + 0.3, 0.5)?;
        let data = json!({
            "primes": primes,
            "count": primes.len(),
            "steps": steps.iter().map(|(p, m)| json!({"p": p, "struck": m})).collect::<Vec<_>>(),
            "start": t0,
            "end": r3(tf + 1.0),
        });
        finish(s, mk, &com, &base, format!("sieve of 1..{n}: {} primes, {} step(s)", primes.len(), steps.len()), data, warns)
    })?;
    Ok(out)
}

// ---------------------------------------------------------------- clock

fn clock_mode(s: &mut Session, a: NumberTheoryArgs, r: [f64; 4]) -> Result<Outcome> {
    let m = a.m.ok_or("clock needs `m`, the modulus (2..=24)")?;
    if !(2..=24).contains(&m) {
        return Err(ToolError(format!("m = {m} must be between 2 and 24")));
    }
    if a.add.is_some() && a.times.is_some() {
        return Err("give `add` or `times`, not both".into());
    }
    if let Some([x, y]) = a.add {
        if x.abs() > 10_000 || y.abs() > 100 {
            return Err("add: |a| must be at most 10000 and |b| at most 100 hops".into());
        }
    }
    if a.times.is_some_and(|k| k.abs() > 10_000) {
        return Err("times: |k| must be at most 10000".into());
    }
    let com = a.common();
    let base = want_id(s, &com, "clock")?;
    let t0 = t_begin(s, &a);
    let mf = m as f64;
    let cap_h = 56.0;
    let (cx, cy) = (r[0] + r[2] / 2.0, r[1] + (r[3] - cap_h) / 2.0);
    let rad = (r[2].min(r[3] - cap_h) / 2.0 - 46.0).max(60.0);
    let pos = |i: f64, rr: f64| -> [f64; 2] {
        let th = (-90.0 + 360.0 * i / mf).to_radians();
        [r3(cx + rr * th.cos()), r3(cy + rr * th.sin())]
    };
    let size = if m > 16 { 24.0 } else { 30.0 };
    let residues: Vec<u32> = (0..m).collect();
    let mut result: Option<u32> = None;
    let mut chords: Vec<(u32, u32)> = vec![];
    let out = s.batch("number_theory", |s| {
        let mut mk = Maker { ids: vec![], caller: "number_theory" };
        mk.make(s, "shape_circle", format!("{base}_ring"), json!({"center": [r3(cx), r3(cy)], "radius": r3(rad), "style": {"color": "muted", "width": 2.5}}))?;
        mk.anim(s, "anim_draw", &format!("{base}_ring"), t0, 0.6)?;
        for i in 0..m {
            mk.make(s, "shape_point", format!("{base}_pt{i}"), json!({"at": pos(i as f64, rad), "radius": 6, "style": {"color": "primary"}}))?;
            mk.make(s, "text_add", format!("{base}_lb{i}"), text(pos(i as f64, rad + 30.0), &i.to_string(), size, "center", "primary"))?;
            mk.anim(s, "anim_fade_in", &format!("{base}_pt{i}"), t0 + 0.3, 0.4)?;
            mk.anim(s, "anim_fade_in", &format!("{base}_lb{i}"), t0 + 0.3, 0.4)?;
        }
        let mut t = t0 + 0.9;
        let mut cap = format!("clock mod {m}");
        if let Some([x, y]) = a.add {
            let dt = a.step_time.unwrap_or(0.5);
            let start = modulo(x, m);
            mk.make(s, "shape_point", format!("{base}_start"), json!({"at": pos(start as f64, rad), "radius": 11, "style": {"color": "a"}}))?;
            mk.anim(s, "anim_fade_in", &format!("{base}_start"), t, 0.4)?;
            t += 0.5;
            let dir = if y >= 0 { 1.0 } else { -1.0 };
            for h in 0..y.unsigned_abs() {
                let from = start as f64 + dir * h as f64;
                let pts: Vec<[f64; 2]> = (0..=12).map(|j| pos(from + dir * j as f64 / 12.0, rad)).collect();
                mk.make(s, "shape_polyline", format!("{base}_hop{}", h + 1), json!({"points": pts, "style": {"color": "warn", "width": 5}}))?;
                mk.anim(s, "anim_draw", &format!("{base}_hop{}", h + 1), t, dt * 0.9)?;
                t += dt;
            }
            let res = mod_add(x, y, m);
            result = Some(res);
            mk.make(s, "shape_point", format!("{base}_result"), json!({"at": pos(res as f64, rad), "radius": 12, "style": {"color": "good"}}))?;
            mk.anim(s, "anim_fade_in", &format!("{base}_result"), t, 0.4)?;
            t += 0.5;
            cap = format!("{x} + {y} = {} ≡ {res} (mod {m})", x + y);
        } else if let Some(k) = a.times {
            let dt = a.step_time.unwrap_or(0.1);
            chords = times_table(m, k);
            for (i, j) in &chords {
                if i == j {
                    continue;
                }
                let id = format!("{base}_ch{i}");
                mk.make(s, "shape_segment", id.clone(), json!({"from": pos(*i as f64, rad), "to": pos(*j as f64, rad), "style": {"color": "accent", "width": 2, "opacity": 0.8}}))?;
                mk.anim(s, "anim_draw", &id, t, (dt * 2.0).max(0.2))?;
                t += dt;
            }
            t += 0.3;
            cap = format!("times table {k} mod {m}:  i → {k}·i mod {m}");
        }
        mk.make(s, "text_add", format!("{base}_cap"), text([r3(cx), r3(r[1] + r[3] - 22.0)], &cap, 28.0, "center", "accent"))?;
        mk.anim(s, "anim_fade_in", &format!("{base}_cap"), t, 0.5)?;
        let data = json!({
            "m": m,
            "residues": residues,
            "result": result,
            "chords": chords.iter().map(|(i, j)| json!([i, j])).collect::<Vec<_>>(),
            "start": t0,
            "end": r3(t + 0.8),
        });
        finish(s, mk, &com, &base, format!("modular clock mod {m}"), data, vec![])
    })?;
    Ok(out)
}

// ---------------------------------------------------------------- factor tree

/// Draws one tree inside `reg` = [x, y, w, h]; returns the time the last level has appeared.
#[allow(clippy::too_many_arguments)]
fn draw_tree(mk: &mut Maker, s: &mut Session, prefix: &str, nodes: &[TNode], reg: [f64; 4], t0: f64, dt: f64) -> Result<f64> {
    let (smin, smax) = (nodes.iter().map(|n| n.slot).min().unwrap_or(0), nodes.iter().map(|n| n.slot).max().unwrap_or(0));
    let levels = nodes.iter().map(|n| n.level).max().unwrap_or(0) + 1;
    let dx = if smax > smin { 70.0f64.min((reg[2] - 60.0) / (smax - smin) as f64) } else { 0.0 };
    let dy = if levels > 1 { 70.0f64.min((reg[3] - 40.0) / (levels - 1) as f64) } else { 0.0 };
    let digits = nodes.iter().map(|n| n.value.to_string().len()).max().unwrap_or(1) as f64;
    let size = 30.0f64.min(dy * 0.6).min(if dx > 0.0 { 2.0 * dx * 0.9 / (digits * 0.6) } else { 30.0 }).max(10.0);
    let mid = (smin + smax) as f64 / 2.0;
    let at = |n: &TNode| -> [f64; 2] { [r3(reg[0] + reg[2] / 2.0 + (n.slot as f64 - mid) * dx), r3(reg[1] + 22.0 + n.level as f64 * dy)] };
    let hh = size * 0.62;
    for (k, nd) in nodes.iter().enumerate() {
        let p = at(nd);
        let ts = t0 + nd.level as f64 * dt;
        if let Some(pi) = nd.parent {
            let q = at(&nodes[pi]);
            let id = format!("{prefix}e{k}");
            mk.make(s, "shape_segment", id.clone(), json!({"from": [q[0], r3(q[1] + hh)], "to": [p[0], r3(p[1] - hh)], "style": {"color": "muted", "width": 2}}))?;
            mk.anim(s, "anim_draw", &id, ts - dt * 0.6, dt * 0.6)?;
        }
        if nd.prime {
            let w = nd.value.to_string().len() as f64 * size * 0.62 + size * 0.8;
            let id = format!("{prefix}p{k}");
            mk.make(s, "shape_rect", id.clone(), json!({"at": p, "width": r3(w), "height": r3(size * 1.3), "anchor": "center", "style": {"color": "good", "fill": "good", "fill_opacity": 0.25, "width": 2}}))?;
            mk.anim(s, "anim_fade_in", &id, ts, dt * 0.5)?;
        }
        let id = format!("{prefix}n{k}");
        mk.make(s, "text_add", id.clone(), text([p[0], r3(p[1] + size * 0.3)], &nd.value.to_string(), size, "center", if nd.prime { "good" } else { "primary" }))?;
        mk.anim(s, "anim_fade_in", &id, ts, dt * 0.5)?;
    }
    Ok(t0 + (levels - 1) as f64 * dt + dt * 0.5)
}

fn tree_info(n: u64) -> (Vec<u64>, BTreeMap<u64, u32>, String, Value) {
    let f = factorize(n);
    let ex = exponents(&f);
    let eq = equation(n, &ex, false);
    let exj: Map<String, Value> = ex.iter().map(|(p, e)| (p.to_string(), json!(e))).collect();
    let info = json!({"n": n, "factors": f, "exponents": exj, "equation": eq});
    (f, ex, eq, info)
}

fn tree_mode(s: &mut Session, a: NumberTheoryArgs, r: [f64; 4]) -> Result<Outcome> {
    let n = a.n.ok_or("factor_tree needs `n`, the number to factor")?;
    if !(2..=100_000).contains(&n) {
        return Err(ToolError(format!("n = {n} must be between 2 and 100000")));
    }
    if let Some(w) = a.with.filter(|w| !(2..=100_000).contains(w)) {
        return Err(ToolError(format!("with = {w} must be between 2 and 100000")));
    }
    let com = a.common();
    let base = want_id(s, &com, "ftree")?;
    let t0 = t_begin(s, &a);
    let dt = a.step_time.unwrap_or(0.5);
    let (n64, w64) = (n as u64, a.with.map(|w| w as u64));
    let (_, ex, eq, mut info) = tree_info(n64);
    let latex = |n: u64, e: &BTreeMap<u64, u32>| format!("${}$", equation(n, e, true));
    let foot = 100.0;
    let out = s.batch("number_theory", |s| {
        let mut mk = Maker { ids: vec![], caller: "number_theory" };
        let mut data = Map::new();
        let mut end;
        match w64 {
            None => {
                let nodes = factor_tree(n64);
                end = draw_tree(&mut mk, s, &format!("{base}_"), &nodes, [r[0], r[1], r[2], r[3] - foot], t0, dt)?;
                mk.make(s, "text_add", format!("{base}_eq"), text([r3(r[0] + r[2] / 2.0), r3(r[1] + r[3] - 40.0)], &latex(n64, &ex), 34.0, "center", "accent"))?;
                mk.anim(s, "anim_fade_in", &format!("{base}_eq"), end + 0.2, 0.5)?;
            }
            Some(w) => {
                let (_, ex2, _, info2) = tree_info(w);
                let half = r[2] / 2.0;
                end = draw_tree(&mut mk, s, &format!("{base}_"), &factor_tree(n64), [r[0], r[1], half - 10.0, r[3] - foot], t0, dt)?;
                let e2 = draw_tree(&mut mk, s, &format!("{base}_w_"), &factor_tree(w), [r[0] + half + 10.0, r[1], half - 10.0, r[3] - foot], t0, dt)?;
                end = end.max(e2);
                mk.make(s, "text_add", format!("{base}_eq"), text([r3(r[0] + half / 2.0), r3(r[1] + r[3] - 62.0)], &latex(n64, &ex), 30.0, "center", "accent"))?;
                mk.make(s, "text_add", format!("{base}_w_eq"), text([r3(r[0] + half * 1.5), r3(r[1] + r[3] - 62.0)], &latex(w, &ex2), 30.0, "center", "accent"))?;
                let (g, l) = (gcd(n64, w), lcm(n64, w));
                mk.make(s, "text_add", format!("{base}_gl"), text([r3(r[0] + r[2] / 2.0), r3(r[1] + r[3] - 18.0)], &format!("gcd({n}, {w}) = {g}     lcm({n}, {w}) = {l}"), 28.0, "center", "good"))?;
                for id in ["eq", "w_eq"] {
                    mk.anim(s, "anim_fade_in", &format!("{base}_{id}"), end + 0.2, 0.5)?;
                }
                mk.anim(s, "anim_fade_in", &format!("{base}_gl"), end + 0.8, 0.5)?;
                data.insert("gcd".into(), json!(g));
                data.insert("lcm".into(), json!(l));
                data.insert("with".into(), info2);
                end += 0.6;
            }
        }
        if let Some(o) = info.as_object_mut() {
            data.extend(std::mem::take(o));
        }
        data.insert("start".into(), json!(t0));
        data.insert("end".into(), json!(r3(end + 1.0)));
        finish(s, mk, &com, &base, format!("factor tree: {eq}"), Value::Object(data), vec![])
    })?;
    Ok(out)
}
