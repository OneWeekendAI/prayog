//! Tier 2 `inequality_region` (toolset graph): inequalities drawn two ways. Mode "line" solves inequalities in one
//! variable x on a number line (shaded segments, open/closed circles, solution intervals as data); mode "plane" shades
//! half-planes in x and y on existing axes, highlights the feasible region and, for linear constraints, returns its
//! vertices (exact: pairwise line intersections), area and the best vertex of an optional objective. Built ONLY from
//! tier-1 tools (`shape_segment`, `shape_point`, `shape_circle`, `shape_polygon`, `graph_implicit`, `text_add`,
//! `group_create`, `anim_draw`, `anim_fade_in`). The numerics are pure functions so other tools can reuse them.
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

// ---------------------------------------------------------------- pure numerics

fn clean(v: f64) -> f64 {
    let r = (v * 1e9).round() / 1e9;
    if r == 0.0 { 0.0 } else { r }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rel {
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
}

impl Rel {
    fn sym(self) -> &'static str {
        match self {
            Rel::Lt => "<",
            Rel::Le => "<=",
            Rel::Gt => ">",
            Rel::Ge => ">=",
            Rel::Eq => "=",
        }
    }
    fn strict(self) -> bool {
        matches!(self, Rel::Lt | Rel::Gt)
    }
}

/// One relation `g REL 0` with g = lhs - rhs.
#[derive(Clone)]
pub struct Atom {
    pub g: Expr,
    pub rel: Rel,
    /// "lhs - rhs" source text (variables not substituted).
    pub gsrc: String,
    /// The relation as written, e.g. "2*x+y <= 8".
    pub text: String,
}

/// A boolean combination of relations.
#[derive(Clone)]
pub enum F {
    Atom(Atom),
    And(Vec<F>),
    Or(Vec<F>),
}

fn atoms<'a>(f: &'a F, out: &mut Vec<&'a Atom>) {
    match f {
        F::Atom(a) => out.push(a),
        F::And(v) | F::Or(v) => v.iter().for_each(|x| atoms(x, out)),
    }
}

fn eval1(e: &Expr, x: f64) -> Option<f64> {
    e.eval(&[("x", x)]).ok().filter(|v| v.is_finite())
}

fn atom_truth(a: &Atom, x: f64, at_crit: bool) -> bool {
    let Some(g) = eval1(&a.g, x) else { return false };
    let tol = if at_crit { 1e-8 } else { 0.0 };
    if at_crit && g.abs() <= tol {
        return !a.rel.strict();
    }
    match a.rel {
        Rel::Lt => g < 0.0,
        Rel::Le => g <= 0.0,
        Rel::Gt => g > 0.0,
        Rel::Ge => g >= 0.0,
        Rel::Eq => at_crit && g.abs() <= tol,
    }
}

fn truth(f: &F, x: f64, at_crit: bool) -> bool {
    match f {
        F::Atom(a) => atom_truth(a, x, at_crit),
        F::And(v) => v.iter().all(|k| truth(k, x, at_crit)),
        F::Or(v) => v.iter().any(|k| truth(k, x, at_crit)),
    }
}

/// Sign changes (and exact zeros) of g on [-1000, 1000], refined by bisection.
pub fn roots(g: &Expr) -> Vec<f64> {
    let (lo, hi, cells) = (-1000.0, 1000.0, 40000usize);
    let h = (hi - lo) / cells as f64;
    let mut out = vec![];
    let mut prev: Option<(f64, f64)> = None;
    for i in 0..=cells {
        let x = if i == cells { hi } else { lo + h * i as f64 };
        let Some(v) = eval1(g, x) else {
            prev = None;
            continue;
        };
        if v == 0.0 {
            out.push(x);
        } else if let Some((px, pv)) = prev {
            if pv * v < 0.0 {
                let (mut a, mut b, mut fa) = (px, x, pv);
                for _ in 0..200 {
                    let m = 0.5 * (a + b);
                    let Some(fm) = eval1(g, m) else { break };
                    if fm == 0.0 {
                        a = m;
                        b = m;
                        break;
                    }
                    if fa * fm < 0.0 {
                        b = m;
                    } else {
                        a = m;
                        fa = fm;
                    }
                }
                out.push(0.5 * (a + b));
            }
        }
        prev = Some((x, v));
    }
    out
}

/// A solution interval on the real line; `lo`/`hi` are +-infinity when unbounded.
#[derive(Debug, Clone, PartialEq)]
pub struct Interval {
    pub lo: f64,
    pub hi: f64,
    pub lo_closed: bool,
    pub hi_closed: bool,
}

impl Interval {
    pub fn json(&self) -> Value {
        json!({
            "lo": if self.lo.is_finite() { json!(self.lo) } else { Value::Null },
            "hi": if self.hi.is_finite() { json!(self.hi) } else { Value::Null },
            "lo_closed": self.lo_closed,
            "hi_closed": self.hi_closed,
            "text": self.text(),
        })
    }
    pub fn text(&self) -> String {
        let end = |v: f64, neg: bool| if v.is_finite() { n(v) } else if neg { "-∞".into() } else { "∞".into() };
        if self.lo.is_finite() && self.lo == self.hi {
            return format!("{{{}}}", n(self.lo));
        }
        format!("{}{}, {}{}", if self.lo_closed { "[" } else { "(" }, end(self.lo, true), end(self.hi, false), if self.hi_closed { "]" } else { ")" })
    }
}

pub fn intervals_text(v: &[Interval]) -> String {
    if v.is_empty() {
        "∅".into()
    } else {
        v.iter().map(Interval::text).collect::<Vec<_>>().join(" ∪ ")
    }
}

/// The solution set of a formula in x as sorted disjoint intervals. Ends beyond +-1000 count as unbounded.
pub fn solve(f: &F) -> Vec<Interval> {
    let mut at = vec![];
    atoms(f, &mut at);
    let mut crit: Vec<f64> = at.iter().flat_map(|a| roots(&a.g)).map(clean).collect();
    crit.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    crit.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    let k = crit.len();
    // element 2j = open cell left of crit[j] (cell k is the last), element 2j+1 = the point crit[j]
    let mut el: Vec<bool> = vec![];
    for j in 0..=k {
        let probe = match (j == 0, j == k) {
            (true, true) => 0.0,
            (true, false) => crit[0] - 1.0,
            (false, true) => crit[k - 1] + 1.0,
            _ => 0.5 * (crit[j - 1] + crit[j]),
        };
        el.push(truth(f, probe, false));
        if j < k {
            el.push(truth(f, crit[j], true));
        }
    }
    let mut out = vec![];
    let mut i = 0;
    while i < el.len() {
        if !el[i] {
            i += 1;
            continue;
        }
        let a = i;
        while i + 1 < el.len() && el[i + 1] {
            i += 1;
        }
        let b = i;
        let (lo, lo_closed) = if a % 2 == 1 { (crit[(a - 1) / 2], true) } else if a == 0 { (f64::NEG_INFINITY, false) } else { (crit[a / 2 - 1], false) };
        let (hi, hi_closed) = if b % 2 == 1 { (crit[(b - 1) / 2], true) } else if b == 2 * k { (f64::INFINITY, false) } else { (crit[b / 2], false) };
        out.push(Interval { lo, hi, lo_closed, hi_closed });
        i += 1;
    }
    out
}

/// A half-plane `a x + b y + c <= 0` (`<` when strict).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Half {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub strict: bool,
}

/// Sutherland-Hodgman: the polygon clipped to `a x + b y + c <= 0` (closed; strictness only matters for drawing).
pub fn clip(poly: &[[f64; 2]], h: &Half) -> Vec<[f64; 2]> {
    let f = |p: &[f64; 2]| h.a * p[0] + h.b * p[1] + h.c;
    let mut out = vec![];
    for i in 0..poly.len() {
        let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
        let (fp, fq) = (f(&p), f(&q));
        let (pin, qin) = (fp <= 0.0, fq <= 0.0);
        if pin {
            out.push(p);
        }
        if pin != qin {
            let t = fp / (fp - fq);
            out.push([p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])]);
        }
    }
    out
}

pub fn rect_poly(xr: [f64; 2], yr: [f64; 2]) -> Vec<[f64; 2]> {
    vec![[xr[0], yr[0]], [xr[1], yr[0]], [xr[1], yr[1]], [xr[0], yr[1]]]
}

fn dedup_poly(mut p: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    let same = |a: &[f64; 2], b: &[f64; 2]| (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9;
    p.dedup_by(|a, b| same(a, b));
    while p.len() > 1 && same(&p[0], &p[p.len() - 1]) {
        p.pop();
    }
    // drop collinear vertices
    let mut changed = true;
    while changed && p.len() > 2 {
        changed = false;
        for i in 0..p.len() {
            let (a, b, c) = (p[(i + p.len() - 1) % p.len()], p[i], p[(i + 1) % p.len()]);
            let cross = (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]);
            let scale = ((b[0] - a[0]).hypot(b[1] - a[1]) * (c[0] - b[0]).hypot(c[1] - b[1])).max(1e-300);
            if cross.abs() <= 1e-9 * scale {
                p.remove(i);
                changed = true;
                break;
            }
        }
    }
    p
}

/// Polygon after clipping `rect` by every half-plane.
pub fn feasible_polygon(rect: &[[f64; 2]], hs: &[Half]) -> Vec<[f64; 2]> {
    let mut p = rect.to_vec();
    for h in hs {
        if p.is_empty() {
            break;
        }
        p = clip(&p, h);
    }
    dedup_poly(p)
}

pub fn shoelace(p: &[[f64; 2]]) -> f64 {
    if p.len() < 3 {
        return 0.0;
    }
    let mut s = 0.0;
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        s += a[0] * b[1] - b[0] * a[1];
    }
    s / 2.0
}

/// The finite vertices of the intersection of half-planes: every pairwise line intersection that satisfies all of
/// them, ordered counter-clockwise starting from the lowest (then leftmost) one, coordinates rounded to 1e-9.
pub fn vertices(hs: &[Half]) -> Vec<[f64; 2]> {
    let mut pts: Vec<[f64; 2]> = vec![];
    for i in 0..hs.len() {
        for j in i + 1..hs.len() {
            let (p, q) = (&hs[i], &hs[j]);
            let det = p.a * q.b - q.a * p.b;
            if det.abs() < 1e-12 * (p.a.hypot(p.b) * q.a.hypot(q.b)).max(1e-300) {
                continue;
            }
            let x = (-p.c * q.b + q.c * p.b) / det;
            let y = (-p.a * q.c + q.a * p.c) / det;
            let ok = hs.iter().all(|h| h.a * x + h.b * y + h.c <= 1e-9 * (1.0 + h.a.hypot(h.b) * (x.abs() + y.abs() + 1.0)));
            if ok {
                pts.push([clean(x), clean(y)]);
            }
        }
    }
    pts.dedup_by(|a, b| a == b);
    let mut uniq: Vec<[f64; 2]> = vec![];
    for p in pts {
        if !uniq.iter().any(|u| (u[0] - p[0]).abs() < 1e-9 && (u[1] - p[1]).abs() < 1e-9) {
            uniq.push(p);
        }
    }
    if uniq.len() < 3 {
        return uniq;
    }
    let (cx, cy) = (uniq.iter().map(|p| p[0]).sum::<f64>() / uniq.len() as f64, uniq.iter().map(|p| p[1]).sum::<f64>() / uniq.len() as f64);
    uniq.sort_by(|a, b| (a[1] - cy).atan2(a[0] - cx).partial_cmp(&(b[1] - cy).atan2(b[0] - cx)).unwrap_or(std::cmp::Ordering::Equal));
    let start = (0..uniq.len())
        .min_by(|&i, &j| (uniq[i][1], uniq[i][0]).partial_cmp(&(uniq[j][1], uniq[j][0])).unwrap_or(std::cmp::Ordering::Equal))
        .unwrap_or(0);
    uniq.rotate_left(start);
    uniq
}

/// Does the feasible set reach beyond a huge box (unbounded)? Empty sets are bounded.
pub fn is_unbounded(hs: &[Half]) -> bool {
    let big = 1e5;
    let p = feasible_polygon(&rect_poly([-big, big], [-big, big]), hs);
    p.iter().any(|v| v[0].abs() > big / 2.0 || v[1].abs() > big / 2.0)
}

/// The line `a x + b y + c = 0` clipped to a rectangle: two end points, or None when it misses it.
pub fn line_in_rect(h: &Half, xr: [f64; 2], yr: [f64; 2]) -> Option<([f64; 2], [f64; 2])> {
    let nn = h.a * h.a + h.b * h.b;
    if nn < 1e-24 {
        return None;
    }
    let q = [-h.a * h.c / nn, -h.b * h.c / nn];
    let d = [-h.b, h.a];
    let (mut t0, mut t1) = (f64::NEG_INFINITY, f64::INFINITY);
    for (qi, di, lo, hi) in [(q[0], d[0], xr[0], xr[1]), (q[1], d[1], yr[0], yr[1])] {
        if di.abs() < 1e-15 {
            if qi < lo - 1e-12 || qi > hi + 1e-12 {
                return None;
            }
        } else {
            let (a, b) = ((lo - qi) / di, (hi - qi) / di);
            t0 = t0.max(a.min(b));
            t1 = t1.min(a.max(b));
        }
    }
    if t1 - t0 < 1e-12 {
        return None;
    }
    Some(([q[0] + t0 * d[0], q[1] + t0 * d[1]], [q[0] + t1 * d[0], q[1] + t1 * d[1]]))
}

/// A and b, c with g(x, y) = a x + b y + c when g is affine (checked at 7 spread points), else None.
pub fn affine_form(g: &dyn Fn(f64, f64) -> Option<f64>) -> Option<[f64; 3]> {
    let c = g(0.0, 0.0)?;
    let a = g(1.0, 0.0)? - c;
    let b = g(0.0, 1.0)? - c;
    for (x, y) in [(3.0, -2.0), (-5.5, 4.25), (17.0, 9.0), (-23.0, -31.0), (0.37, 0.91), (100.0, -80.0), (-1.5, 2.5)] {
        let v = g(x, y)?;
        if (v - (a * x + b * y + c)).abs() > 1e-9 * (1.0 + v.abs()) {
            return None;
        }
    }
    let r = |v: f64| (v * 1e12).round() / 1e12;
    Some([r(a), r(b), r(c)])
}

// ---------------------------------------------------------------- parsing

fn expr_with(d: &Doc, src: &str, extra: &[&str]) -> Result<Expr> {
    let mut vs = vars(d);
    vs.extend(extra.iter().map(|s| s.to_string()));
    check_expr(src, &vs)?;
    let vals: Vec<(String, f64)> = d.scene.get("trackers").and_then(Value::as_object).map(|m| m.iter().filter_map(|(k, v)| v.as_f64().map(|x| (k.clone(), x))).collect()).unwrap_or_default();
    let refs: Vec<(&str, f64)> = vals.iter().map(|(k, v)| (k.as_str(), *v)).collect();
    Ok(Expr::parse(src).map_err(ToolError)?.subst(&refs))
}

/// |u| bars become abs(u).
fn bars_to_abs(s: &str) -> Result<String> {
    if !s.matches('|').count().is_multiple_of(2) {
        return Err(ToolError(format!("unbalanced | in `{s}`")));
    }
    let mut out = String::new();
    let mut open = false;
    for ch in s.chars() {
        if ch == '|' {
            out.push_str(if open { ")" } else { "abs(" });
            open = !open;
        } else {
            out.push(ch);
        }
    }
    Ok(out)
}

/// "a <= b < c" -> pieces ["a", "b", "c"] and relations.
fn split_rel(s: &str) -> Result<(Vec<String>, Vec<Rel>)> {
    let s = s.replace('≤', "<=").replace('≥', ">=").replace("==", "=").replace("=<", "<=").replace("=>", ">=");
    let cs: Vec<char> = s.chars().collect();
    let (mut pieces, mut rels, mut cur) = (vec![], vec![], String::new());
    let mut i = 0;
    while i < cs.len() {
        let ch = cs[i];
        let next_eq = cs.get(i + 1) == Some(&'=');
        let rel = match ch {
            '<' | '>' => {
                let r = match (ch, next_eq) {
                    ('<', true) => Rel::Le,
                    ('<', false) => Rel::Lt,
                    ('>', true) => Rel::Ge,
                    _ => Rel::Gt,
                };
                if next_eq {
                    i += 1;
                }
                Some(r)
            }
            '=' => Some(Rel::Eq),
            _ => None,
        };
        match rel {
            Some(r) => {
                pieces.push(std::mem::take(&mut cur));
                rels.push(r);
            }
            None => cur.push(ch),
        }
        i += 1;
    }
    pieces.push(cur);
    if rels.is_empty() || pieces.iter().any(|p| p.trim().is_empty()) {
        return Err(ToolError(format!("`{}` is not an inequality (write e.g. \"x > 3\", \"-2 <= x < 5\", \"|x-1| < 2\")", s.trim())));
    }
    Ok((pieces.iter().map(|p| p.trim().to_string()).collect(), rels))
}

/// A chain "a <= b < c" as relations "a <= b" and "b < c".
pub fn parse_chain(d: &Doc, s: &str, extra: &[&str]) -> Result<Vec<Atom>> {
    let (pieces, rels) = split_rel(&bars_to_abs(s)?)?;
    let mut out = vec![];
    for (k, r) in rels.iter().enumerate() {
        let (l, rr) = (&pieces[k], &pieces[k + 1]);
        let gsrc = format!("({l})-({rr})");
        out.push(Atom { g: expr_with(d, &gsrc, extra)?, rel: *r, gsrc, text: format!("{l} {} {rr}", r.sym()) });
    }
    Ok(out)
}

/// A one-variable formula: "or" joins alternatives, "and" intersects, chains like "-2 <= x < 5" are allowed.
pub fn parse_formula(d: &Doc, s: &str) -> Result<F> {
    let mut alts = vec![];
    for part in s.split(" or ") {
        let mut conj = vec![];
        for piece in part.split(" and ") {
            for a in parse_chain(d, piece, &["x"])? {
                conj.push(F::Atom(a));
            }
        }
        alts.push(F::And(conj));
    }
    Ok(F::Or(alts))
}

/// "3*x+2*y" -> "3x+2y" (the multiplication sign between a number and a letter is dropped, others become a dot).
fn pretty_expr(s: &str) -> String {
    let cs: Vec<char> = s.chars().collect();
    let mut out = String::new();
    for (i, ch) in cs.iter().enumerate() {
        if *ch == '*' {
            let prev = cs[..i].iter().rev().find(|c| !c.is_whitespace());
            let next = cs[i + 1..].iter().find(|c| !c.is_whitespace());
            if prev.is_some_and(|c| c.is_ascii_digit()) && next.is_some_and(|c| c.is_alphabetic()) {
                continue;
            }
            out.push('·');
        } else {
            out.push(*ch);
        }
    }
    out
}

fn pretty(s: &str) -> String {
    s.replace("<=", "≤").replace(">=", "≥").replace('*', "·")
}

// ---------------------------------------------------------------- args

shape_args!(
    InequalityRegionArgs {
        /// "line" (inequalities in x on a number line) or "plane" (half-planes in x and y on existing axes).
        mode: String,
        /// The inequalities as strings: "x > 3", "-2 <= x < 5", "|x-1| < 2" (line; "or" / "and" inside a string allowed) or
        /// "2*x + y <= 8", "x >= 0", "x^2 + y^2 < 9" (plane; any expression in x and y, scene variables allowed).
        constraints: Vec<String>,
        /// line: "intersect" (default, all constraints must hold) or "union" (any).
        combine: Option<String>,
        /// plane: the axes to draw on (made with layout_axes).
        axes: Option<String>,
        /// line: the drawn interval [lo, hi] (default: fitted around the endpoints).
        range: Option<[f64; 2]>,
        /// line: canvas position of the centre of the first number line (default [700, 300]).
        at: Option<[f64; 2]>,
        /// line: length of the number line in scene units (default 820).
        length: Option<f64>,
        /// line: vertical distance between the lines (default 80).
        row_gap: Option<f64>,
        /// line: tick spacing (default: chosen from the range).
        tick: Option<f64>,
        /// plane: an objective in x and y, e.g. "3*x+2*y"; data.objective gets the best vertex and value (linear constraints).
        objective: Option<String>,
        /// plane: "max" (default) or "min" for the objective.
        goal: Option<String>,
        /// Reveal the constraints one at a time (default false: everything fades in together).
        animate: Option<bool>,
        /// plane: label the feasible vertices with their coordinates (default true).
        labels: Option<bool>,
        /// Scene time the animation starts (default: after everything so far).
        begin: Option<f64>,
    }
);

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("inequality_region", "graph", 2, "Inequalities, by `mode`. \"line\": solve inequalities in x and draw them on a number line, one row per constraint (x>3, -2<=x<5, |x-1|<2, \"x>3 or x<=-1\"), shaded segments with open (strict) / closed (<=, >=) circles, arrows for unbounded ends, plus a highlighted solution row when there are several (combine \"intersect\" default or \"union\"). Returns data {intervals:[{lo,hi,lo_closed,hi_closed,text}] (null = infinite end), text, constraints:[{text,intervals}], range}. \"plane\": half-planes on existing `axes` from strings like \"2*x+y<=8\", \"x>=0\" (any expression in x, y): each gets a boundary (solid for <= >=, dashed for < >) and a faint shading (exact polygon clipping for linear constraints, a grid for nonlinear ones), and the feasible region (all constraints) is highlighted. For linear constraints returns data {vertices (finite, counter-clockwise from the lowest), area (null when unbounded), bounded, empty}; `objective` (with goal max/min) adds data.objective {best, value, values, ties} and marks the best vertex with the objective's iso-line. `animate:true` reveals the constraints one at a time. Ids: <id>_r<k>_dots / <id>_r<k> ... (line), <id>_c<k> / <id>_c<k>_line / <id>_region / <id>_v<k> / <id>_vl<k> / <id>_best / <id>_obj / <id>_iso (plane); the whole drawing is group <id>. Data and ids are in `data` / `created`.", InequalityRegionArgs, r#"{"mode":"plane","axes":"ax1","constraints":["x+y<=4","x>=0","y>=0"],"objective":"3*x+2*y"}"#, inequality_region)]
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

fn pj(p: [f64; 2]) -> Value {
    json!([p[0], p[1]])
}

fn user_color(user: &Map<String, Value>, dflt: &str) -> Value {
    user.get("color").cloned().unwrap_or(json!(dflt))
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

const COLORS: [&str; 5] = ["a", "c", "d", "f", "e"];

// ---------------------------------------------------------------- entry

fn inequality_region(s: &mut Session, a: InequalityRegionArgs) -> Result<Outcome> {
    if !matches!(a.mode.as_str(), "line" | "plane") {
        return Err(ToolError(format!("unknown mode `{}` (line or plane)", a.mode)));
    }
    if a.constraints.is_empty() || a.constraints.len() > 12 {
        return Err("give 1 to 12 constraints".into());
    }
    if let Some(t) = a.begin.filter(|t| !(t.is_finite() && *t >= 0.0)) {
        return Err(ToolError(format!("begin {t} must be a time >= 0")));
    }
    match a.mode.as_str() {
        "line" => line_mode(s, a),
        _ => plane_mode(s, a),
    }
}

fn t_begin(s: &Session, a: &InequalityRegionArgs) -> f64 {
    a.begin.unwrap_or_else(|| (timeline_end_of(s.scene()) * 100.0).round() / 100.0)
}

// ---------------------------------------------------------------- line

fn nice_tick(span: f64) -> f64 {
    for t in [1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0] {
        if span / t <= 14.0 {
            return t;
        }
    }
    1000.0
}

fn line_mode(s: &mut Session, a: InequalityRegionArgs) -> Result<Outcome> {
    for bad in [("axes", a.axes.is_some()), ("objective", a.objective.is_some()), ("goal", a.goal.is_some())] {
        if bad.1 {
            return Err(ToolError(format!("`{}` is only for mode \"plane\"", bad.0)));
        }
    }
    let combine = a.combine.clone().unwrap_or_else(|| "intersect".into());
    if combine != "intersect" && combine != "union" {
        return Err(ToolError(format!("unknown combine `{combine}` (intersect or union)")));
    }
    let c = a.common();
    let base = want_id(s, &c, "ineq")?;
    let fs: Vec<F> = a.constraints.iter().map(|t| parse_formula(s.doc(), t)).collect::<Result<_>>()?;
    let each: Vec<Vec<Interval>> = fs.iter().map(solve).collect();
    let total = if fs.len() == 1 { fs[0].clone() } else if combine == "union" { F::Or(fs.clone()) } else { F::And(fs.clone()) };
    let sol = if fs.len() == 1 { each[0].clone() } else { solve(&total) };
    // drawn range
    let (lo, hi) = match a.range {
        Some([l, h]) => {
            if !(l.is_finite() && h.is_finite() && l < h) {
                return Err("range must be [lo, hi] with lo < hi".into());
            }
            (l, h)
        }
        None => {
            let ends: Vec<f64> = each.iter().chain(std::iter::once(&sol)).flatten().flat_map(|i| [i.lo, i.hi]).filter(|v| v.is_finite()).collect();
            if ends.is_empty() {
                (-5.0, 5.0)
            } else {
                let (mut l, mut h) = (ends.iter().cloned().fold(f64::INFINITY, f64::min).floor() - 2.0, ends.iter().cloned().fold(f64::NEG_INFINITY, f64::max).ceil() + 2.0);
                if h - l < 8.0 {
                    let m = ((l + h) / 2.0).round();
                    l = m - 4.0;
                    h = m + 4.0;
                }
                (l, h)
            }
        }
    };
    let len = a.length.unwrap_or(820.0);
    let gap = a.row_gap.unwrap_or(80.0);
    if !(len.is_finite() && (100.0..=2000.0).contains(&len)) || !(gap.is_finite() && (30.0..=400.0).contains(&gap)) {
        return Err("length must be 100..2000 and row_gap 30..400".into());
    }
    let at = a.at.unwrap_or([700.0, 300.0]);
    let tick = a.tick.unwrap_or_else(|| nice_tick(hi - lo));
    if !(tick.is_finite() && tick > 0.0) || (hi - lo) / tick > 60.0 {
        return Err("tick must be positive and give at most 60 ticks".into());
    }
    let (x0, x1) = (at[0] - len / 2.0, at[0] + len / 2.0);
    let px = |v: f64| x0 + (v - lo) / (hi - lo) * len;
    let bg = s.scene().get("background").and_then(Value::as_str).unwrap_or("#0f1115").to_string();
    let user = style_json(&a.style);
    let dt = 0.7;
    let t0 = t_begin(s, &a);
    // rows: each constraint, then the solution row when there are several
    let mut rows: Vec<(String, &Vec<Interval>, Value)> = a.constraints.iter().zip(&each).enumerate().map(|(i, (t, iv))| (pretty(t.trim()), iv, json!(COLORS[i % COLORS.len()]))).collect();
    if fs.len() > 1 {
        let name = if combine == "union" { "union".to_string() } else { "solution".to_string() };
        rows.push((name, &sol, user_color(&user, "good")));
    }
    let mut warns = vec![];
    let out = s.batch("inequality_region", |s| {
        let mut mk = Maker { ids: vec![], caller: "inequality_region" };
        let last = rows.len() - 1;
        for (ri, (name, ivs, col)) in rows.iter().enumerate() {
            let y = at[1] + gap * ri as f64;
            let at_t = t0 + ri as f64 * dt;
            let mut row_ids: Vec<(String, bool)> = vec![];
            let mut add = |mk: &mut Maker, s: &mut Session, tool: &str, id: String, args: Value, draw: bool| -> Result<()> {
                mk.make(s, tool, id.clone(), args)?;
                row_ids.push((id, draw));
                Ok(())
            };
            let rid = format!("{base}_r{ri}");
            add(&mut mk, s, "shape_segment", format!("{rid}_base"), json!({"from": [x0, y], "to": [x1, y], "style": {"color": "muted", "width": 3}}), true)?;
            let mut v = (lo / tick).ceil() * tick;
            let mut k = 0;
            while v <= hi + 1e-9 {
                let x = px(v);
                add(&mut mk, s, "shape_segment", format!("{rid}_tk{k}"), json!({"from": [x, y - 7.0], "to": [x, y + 7.0], "style": {"color": "muted", "width": 2}}), true)?;
                if ri == last {
                    add(&mut mk, s, "text_add", format!("{rid}_tl{k}"), json!({"text": n(clean(v)), "at": [x, y + 34.0], "size": 20, "style": {"color": "muted"}}), false)?;
                }
                v += tick;
                k += 1;
            }
            for (ii, iv) in ivs.iter().enumerate() {
                let (l, h) = (iv.lo.max(lo), iv.hi.min(hi));
                if iv.lo.is_finite() && iv.lo == iv.hi {
                    // a single point
                } else if h > l {
                    add(&mut mk, s, "shape_segment", format!("{rid}_seg{ii}"), json!({"from": [px(l), y], "to": [px(h), y], "style": {"color": col, "width": 12, "opacity": 0.85}}), true)?;
                }
                for (end, v, closed, left) in [(0, iv.lo, iv.lo_closed, true), (1, iv.hi, iv.hi_closed, false)] {
                    if !v.is_finite() || v < lo - 1e-9 || v > hi + 1e-9 {
                        // unbounded (or beyond the drawn range) ends get an arrow head at the line end
                        let edge = if left { x0 } else { x1 };
                        let d = if left { -1.0 } else { 1.0 };
                        let inside = if left { iv.hi > lo } else { iv.lo < hi };
                        if inside && (!v.is_finite() || (left && v < lo) || (!left && v > hi)) {
                            add(&mut mk, s, "shape_polygon", format!("{rid}_ar{ii}_{end}"), json!({"points": [[edge + d * 16.0, y], [edge, y - 11.0], [edge, y + 11.0]], "style": {"color": col, "fill": col, "fill_opacity": 0.85, "width": 1}}), false)?;
                            if v.is_finite() {
                                warns.push(format!("an endpoint ({}) lies beyond the drawn range; widen `range`", n(v)));
                            }
                        }
                        continue;
                    }
                    let id = format!("{rid}_dot{ii}_{end}");
                    if closed {
                        add(&mut mk, s, "shape_point", id, json!({"at": [px(v), y], "radius": 9, "style": {"color": col}}), false)?;
                    } else {
                        add(&mut mk, s, "shape_circle", id, json!({"center": [px(v), y], "radius": 8.5, "style": {"color": col, "width": 3.5, "fill": bg, "fill_opacity": 1}}), false)?;
                    }
                }
            }
            add(&mut mk, s, "text_add", format!("{rid}_label"), json!({"text": name, "at": [x0 - 26.0, y + 8.0], "size": 26, "align": "right", "style": {"color": col}}), false)?;
            for (id, draw) in &row_ids {
                if *draw {
                    mk.anim(s, "anim_draw", id, at_t, 0.5)?;
                } else {
                    mk.anim(s, "anim_fade_in", id, at_t + 0.1, 0.4)?;
                }
            }
        }
        let end = t0 + rows.len() as f64 * dt + 0.2;
        let summary = format!("{} constraint(s) on a number line, solution {}", a.constraints.len(), intervals_text(&sol));
        let data = json!({
            "intervals": sol.iter().map(Interval::json).collect::<Vec<_>>(),
            "text": intervals_text(&sol),
            "empty": sol.is_empty(),
            "constraints": a.constraints.iter().zip(&each).map(|(t, iv)| json!({"text": t.trim(), "intervals": iv.iter().map(Interval::json).collect::<Vec<_>>()})).collect::<Vec<_>>(),
            "range": [lo, hi],
            "start": t0,
            "end": end,
        });
        finish(s, mk, &c, &base, summary, data)
    })?;
    let mut out = out;
    out.warnings.extend(warns);
    Ok(out)
}

// ---------------------------------------------------------------- plane

type Summary = (Option<Vec<[f64; 2]>>, Option<f64>, bool, bool, Option<f64>);

struct Con {
    text: String,
    gsrc: String,
    g: Expr,
    rel: Rel,
    half: Option<Half>,
}

fn grid_rects(truth: &dyn Fn(f64, f64) -> bool, xr: [f64; 2], yr: [f64; 2], nx: usize, ny: usize) -> Vec<[f64; 4]> {
    let (dx, dy) = ((xr[1] - xr[0]) / nx as f64, (yr[1] - yr[0]) / ny as f64);
    // runs per row, merged with identical runs of the row below
    let mut open: Vec<(usize, usize, usize)> = vec![]; // (x start, x end, row start)
    let mut out = vec![];
    for j in 0..=ny {
        let mut runs: Vec<(usize, usize)> = vec![];
        if j < ny {
            let y = yr[0] + dy * (j as f64 + 0.5);
            let mut i = 0;
            while i < nx {
                if truth(xr[0] + dx * (i as f64 + 0.5), y) {
                    let st = i;
                    while i < nx && truth(xr[0] + dx * (i as f64 + 0.5), y) {
                        i += 1;
                    }
                    runs.push((st, i));
                } else {
                    i += 1;
                }
            }
        }
        let mut next = vec![];
        for (st, en, j0) in open.drain(..) {
            if runs.contains(&(st, en)) {
                next.push((st, en, j0));
            } else {
                out.push([xr[0] + dx * st as f64, yr[0] + dy * j0 as f64, xr[0] + dx * en as f64, yr[0] + dy * j as f64]);
            }
        }
        for (st, en) in runs {
            if !next.iter().any(|(s2, e2, _)| *s2 == st && *e2 == en) {
                next.push((st, en, j));
            }
        }
        open = next;
    }
    out
}

fn plane_mode(s: &mut Session, a: InequalityRegionArgs) -> Result<Outcome> {
    for bad in [("combine", a.combine.is_some()), ("range", a.range.is_some()), ("at", a.at.is_some()), ("length", a.length.is_some()), ("row_gap", a.row_gap.is_some()), ("tick", a.tick.is_some())] {
        if bad.1 {
            return Err(ToolError(format!("`{}` is only for mode \"line\"", bad.0)));
        }
    }
    let axes = a.axes.clone().ok_or("plane mode needs `axes` (made with layout_axes)")?;
    let goal = a.goal.clone().unwrap_or_else(|| "max".into());
    if goal != "max" && goal != "min" {
        return Err(ToolError(format!("unknown goal `{goal}` (max or min)")));
    }
    let c = a.common();
    let base = want_id(s, &c, "ineq")?;
    let (xr, yr) = axes_of(s.doc(), &axes)?;
    // constraints (chains expand to several)
    let mut cons: Vec<Con> = vec![];
    for t in &a.constraints {
        for at in parse_chain(s.doc(), t, &["x", "y"])? {
            if at.rel == Rel::Eq {
                return Err(ToolError(format!("`{}`: use < <= > >= in plane mode (an equation is a line: use graph_implicit)", at.text)));
            }
            let ex = at.g.clone();
            let g = move |x: f64, y: f64| ex.eval(&[("x", x), ("y", y)]).ok().filter(|v| v.is_finite());
            let half = affine_form(&g).map(|[ca, cb, cc]| {
                if matches!(at.rel, Rel::Lt | Rel::Le) {
                    Half { a: ca, b: cb, c: cc, strict: at.rel.strict() }
                } else {
                    Half { a: -ca, b: -cb, c: -cc, strict: at.rel.strict() }
                }
            });
            if let Some(h) = &half {
                if h.a == 0.0 && h.b == 0.0 {
                    return Err(ToolError(format!("`{}` does not involve x or y", at.text)));
                }
            }
            cons.push(Con { text: at.text.clone(), gsrc: at.gsrc.clone(), g: at.g.clone(), rel: at.rel, half });
        }
    }
    if cons.len() > 12 {
        return Err("at most 12 relations in total".into());
    }
    let all_linear = cons.iter().all(|k| k.half.is_some());
    let halves: Vec<Half> = cons.iter().filter_map(|k| k.half).collect();
    let truth_all = |x: f64, y: f64| {
        cons.iter().all(|k| match k.g.eval(&[("x", x), ("y", y)]) {
            Ok(v) if v.is_finite() => match k.rel {
                Rel::Lt => v < 0.0,
                Rel::Le => v <= 0.0,
                Rel::Gt => v > 0.0,
                Rel::Ge => v >= 0.0,
                Rel::Eq => false,
            },
            _ => false,
        })
    };
    let rect = rect_poly(xr, yr);
    let region_view = if all_linear { feasible_polygon(&rect, &halves) } else { vec![] };
    let (verts, area, bounded, empty, grid_area): Summary = if all_linear {
        let unb = is_unbounded(&halves);
        let big = feasible_polygon(&rect_poly([-1e5, 1e5], [-1e5, 1e5]), &halves);
        let v = vertices(&halves);
        let empty = big.is_empty();
        let v = if v.is_empty() && !unb { big.iter().map(|p| [clean(p[0]), clean(p[1])]).collect() } else { v };
        let ar = if unb || empty { None } else { Some(clean(shoelace(&v))) };
        (Some(v), if empty { Some(0.0) } else { ar }, !unb, empty, None)
    } else {
        let rs = grid_rects(&truth_all, xr, yr, 120, 120);
        let ga: f64 = rs.iter().map(|r| (r[2] - r[0]) * (r[3] - r[1])).sum();
        (None, None, true, rs.is_empty(), Some(ga))
    };
    // objective
    let mut obj_data = Value::Null;
    let mut best: Option<([f64; 2], f64)> = None;
    let mut warns: Vec<String> = vec![];
    if let Some(src) = &a.objective {
        let oe = expr_with(s.doc(), src, &["x", "y"])?;
        let of = |x: f64, y: f64| oe.eval(&[("x", x), ("y", y)]).ok().filter(|v| v.is_finite());
        match &verts {
            None => warns.push("objective needs linear constraints; skipped".into()),
            Some(vs) if vs.is_empty() => warns.push(if empty { "the feasible region is empty: no objective".into() } else { "no finite vertex: no objective".into() }),
            Some(vs) => {
                let vals: Vec<f64> = vs.iter().map(|p| of(p[0], p[1]).map(clean).ok_or_else(|| ToolError(format!("objective is undefined at ({}, {})", n(p[0]), n(p[1]))))).collect::<Result<_>>()?;
                let pick = |a: &f64, b: &f64| if goal == "max" { a.partial_cmp(b) } else { b.partial_cmp(a) }.unwrap_or(std::cmp::Ordering::Equal);
                let bi = (0..vals.len()).max_by(|&i, &j| pick(&vals[i], &vals[j]).then(j.cmp(&i))).unwrap_or(0);
                let ties: Vec<[f64; 2]> = (0..vs.len()).filter(|&i| (vals[i] - vals[bi]).abs() < 1e-9).map(|i| vs[i]).collect();
                best = Some((vs[bi], vals[bi]));
                if !bounded {
                    warns.push("the region is unbounded: the best FINITE vertex is reported; the objective may be unbounded".into());
                }
                obj_data = json!({"expr": src.trim(), "goal": goal, "best": vs[bi], "value": vals[bi], "values": vals, "ties": ties});
            }
        }
    }
    if all_linear && !bounded {
        warns.push("the feasible region is unbounded; the drawing is cut at the axes".into());
    }
    if empty {
        warns.push("the feasible region is empty".into());
    }
    if let Some(vs) = &verts {
        if vs.iter().any(|p| p[0] < xr[0] - 1e-9 || p[0] > xr[1] + 1e-9 || p[1] < yr[0] - 1e-9 || p[1] > yr[1] + 1e-9) {
            warns.push("some vertices lie outside the axes range".into());
        }
    }
    let user = style_json(&a.style);
    let animate = a.animate == Some(true);
    let t0 = t_begin(s, &a);
    let step = 0.9;
    let want_labels = a.labels != Some(false);
    let (xs, ys) = (xr[1] - xr[0], yr[1] - yr[0]);
    let out = s.batch("inequality_region", |s| {
        let mut mk = Maker { ids: vec![], caller: "inequality_region" };
        let mut when = t0;
        let multi_fill_col = |i: usize| COLORS[i % COLORS.len()];
        for (i, k) in cons.iter().enumerate() {
            let col = multi_fill_col(i);
            let at_t = if animate { t0 + i as f64 * step } else { t0 };
            let line_id = format!("{base}_c{i}_line");
            let dash = if k.rel.strict() { json!("dashed") } else { json!("solid") };
            let mut fills: Vec<String> = vec![];
            match &k.half {
                Some(h) => {
                    let poly = dedup_poly(clip(&rect, h));
                    if poly.len() >= 3 {
                        let id = format!("{base}_c{i}");
                        mk.make(s, "shape_polygon", id.clone(), json!({"points": poly.iter().map(|p| pj(*p)).collect::<Vec<_>>(), "space": axes, "style": {"color": col, "fill": col, "fill_opacity": 0.08, "width": 0}}))?;
                        fills.push(id);
                    }
                    if let Some((p, q)) = line_in_rect(h, xr, yr) {
                        mk.make(s, "shape_segment", line_id.clone(), json!({"from": pj(p), "to": pj(q), "space": axes, "style": {"color": col, "width": 3, "dash": dash}}))?;
                        fills.push(line_id.clone());
                    }
                }
                None => {
                    let one = |x: f64, y: f64| match k.g.eval(&[("x", x), ("y", y)]) {
                        Ok(v) if v.is_finite() => match k.rel {
                            Rel::Lt => v < 0.0,
                            Rel::Le => v <= 0.0,
                            Rel::Gt => v > 0.0,
                            _ => v >= 0.0,
                        },
                        _ => false,
                    };
                    for (m, r) in grid_rects(&one, xr, yr, 60, 60).iter().enumerate() {
                        let id = format!("{base}_c{i}_g{m}");
                        mk.make(s, "shape_polygon", id.clone(), json!({"points": [[r[0], r[1]], [r[2], r[1]], [r[2], r[3]], [r[0], r[3]]], "space": axes, "style": {"color": col, "fill": col, "fill_opacity": 0.08, "width": 0}}))?;
                        fills.push(id);
                    }
                    mk.make(s, "graph_implicit", line_id.clone(), json!({"axes": axes, "eq": format!("{} = 0", k.gsrc), "style": {"color": col, "width": 3, "dash": dash}}))?;
                    fills.push(line_id.clone());
                }
            }
            for id in &fills {
                if *id == line_id && k.half.is_some() {
                    mk.anim(s, "anim_draw", id, at_t, 0.6)?;
                } else {
                    mk.anim(s, "anim_fade_in", id, at_t, 0.6)?;
                }
            }
            when = at_t + 0.7;
        }
        // the feasible region, highlighted
        let reg_col = user_color(&user, "good");
        let mut reg_ids: Vec<String> = vec![];
        if all_linear {
            if region_view.len() >= 3 {
                let id = format!("{base}_region");
                mk.make(s, "shape_polygon", id.clone(), json!({"points": region_view.iter().map(|p| pj(*p)).collect::<Vec<_>>(), "space": axes, "style": {"color": reg_col, "fill": reg_col, "fill_opacity": 0.42, "width": 0}}))?;
                reg_ids.push(id);
            }
        } else {
            for (m, r) in grid_rects(&truth_all, xr, yr, 120, 120).iter().enumerate() {
                let id = format!("{base}_region{m}");
                mk.make(s, "shape_polygon", id.clone(), json!({"points": [[r[0], r[1]], [r[2], r[1]], [r[2], r[3]], [r[0], r[3]]], "space": axes, "style": {"color": reg_col, "fill": reg_col, "fill_opacity": 0.42, "width": 0}}))?;
                reg_ids.push(id);
            }
        }
        for id in &reg_ids {
            mk.anim(s, "anim_fade_in", id, when, 0.7)?;
        }
        when += 0.8;
        // vertices, labels, objective
        if let Some(vs) = &verts {
            let n_v = vs.len().max(1) as f64;
            let cen = [vs.iter().map(|p| p[0]).sum::<f64>() / n_v, vs.iter().map(|p| p[1]).sum::<f64>() / n_v];
            for (k, p) in vs.iter().enumerate() {
                let is_best = best.is_some_and(|(b, _)| b == *p);
                let id = format!("{base}_v{k}");
                mk.make(s, "shape_point", id.clone(), json!({"at": pj(*p), "space": axes, "radius": if is_best { 8 } else { 6 }, "style": {"color": if is_best { "warn" } else { "primary" }}}))?;
                mk.anim(s, "anim_fade_in", &id, when, 0.4)?;
                if want_labels {
                    let (mut dx, mut dy) = ((p[0] - cen[0]) / xs, (p[1] - cen[1]) / ys);
                    let m = dx.hypot(dy);
                    if m < 1e-9 {
                        dx = 0.0;
                        dy = 1.0;
                    } else {
                        dx /= m;
                        dy /= m;
                    }
                    // never below the vertex: the tick labels of the x axis live there
                    if dy < 0.45 {
                        dy = 0.45;
                        let r = dx.hypot(dy);
                        dx /= r;
                        dy /= r;
                    }
                    let (lx, ly) = (p[0] + dx * xs * 0.065, p[1] + dy * ys * 0.06);
                    let lid = format!("{base}_vl{k}");
                    mk.make(s, "text_add", lid.clone(), json!({"text": format!("({}, {})", n(p[0]), n(p[1])), "at": [lx, ly], "space": axes, "size": 22, "style": {"color": if is_best { "warn" } else { "primary" }}}))?;
                    mk.anim(s, "anim_fade_in", &lid, when, 0.4)?;
                }
            }
        }
        if let (Some((bp, bv)), Some(src)) = (best, &a.objective) {
            // the iso-line of a linear objective through the best vertex; the label sits at its upper end
            let oe = expr_with(s.doc(), src, &["x", "y"])?;
            let of = |x: f64, y: f64| oe.eval(&[("x", x), ("y", y)]).ok().filter(|v| v.is_finite());
            let mut anchor = ([xr[0] + xs * 0.03, yr[1] - ys * 0.07], "left");
            if let Some([oa, ob, _]) = affine_form(&of) {
                let h = Half { a: oa, b: ob, c: -(oa * bp[0] + ob * bp[1]), strict: false };
                if let Some((p, q)) = line_in_rect(&h, xr, yr) {
                    let id = format!("{base}_iso");
                    mk.make(s, "shape_segment", id.clone(), json!({"from": pj(p), "to": pj(q), "space": axes, "style": {"color": "warn", "width": 2.5, "dash": "dashed"}}))?;
                    mk.anim(s, "anim_draw", &id, when + 0.3, 0.6)?;
                    let top = if p[1] >= q[1] { p } else { q };
                    let (lx, ly) = (top[0] + xs * 0.015, (top[1] - ys * 0.05).max(yr[0] + ys * 0.05));
                    if lx < xr[1] - xs * 0.25 {
                        anchor = ([lx, ly], "left");
                    }
                }
            }
            let id = format!("{base}_obj");
            let txt = format!("{} {} = {}", goal, pretty_expr(src.trim()), n(bv));
            // keep the label off every boundary and the iso-line: try the usual places and take the one that crosses the fewest lines
            let mut segs: Vec<([f64; 2], [f64; 2])> = cons.iter().filter_map(|k| k.half.as_ref().and_then(|h| line_in_rect(h, xr, yr))).collect();
            if let Some([oa, ob, _]) = affine_form(&of) {
                if let Some(q) = line_in_rect(&Half { a: oa, b: ob, c: -(oa * bp[0] + ob * bp[1]), strict: false }, xr, yr) {
                    segs.push(q);
                }
            }
            let rect_px = crate::scene::find_object(&s.doc().scene, &axes).map(|o| arr(o, "rect").iter().filter_map(Value::as_f64).collect::<Vec<_>>()).filter(|r| r.len() == 4);
            let (ux, uy) = rect_px.map(|r| (xs / r[2].max(1.0), ys / r[3].max(1.0))).unwrap_or((xs / 700.0, ys / 450.0));
            let (tw, th) = (0.6 * 24.0 * txt.chars().count() as f64 * ux, 30.0 * uy);
            let crossings = |at: [f64; 2], al: &str| -> usize {
                let (l, r) = if al == "right" { (at[0] - tw, at[0]) } else { (at[0], at[0] + tw) };
                let inside = |p: [f64; 2]| p[0] >= l && p[0] <= r && (p[1] - at[1]).abs() <= th / 2.0;
                let off = l < xr[0] || r > xr[1] || at[1] + th / 2.0 > yr[1] || at[1] - th / 2.0 < yr[0];
                let hits = segs.iter().filter(|(p, q)| (0..=80).any(|i| { let t = i as f64 / 80.0; inside([p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]) })).count();
                hits + if off { 100 } else { 0 }
            };
            let cands: Vec<([f64; 2], &str)> = vec![
                (anchor.0, anchor.1),
                ([xr[0] + xs * 0.03, yr[1] - ys * 0.07], "left"),
                ([xr[1] - xs * 0.03, yr[1] - ys * 0.07], "right"),
                ([xr[1] - xs * 0.03, yr[0] + ys * 0.07], "right"),
                ([xr[0] + xs * 0.03, yr[0] + ys * 0.07], "left"),
                ([xr[0] + xs * 0.35, yr[1] - ys * 0.07], "left"),
                ([xr[0] + xs * 0.35, yr[0] + ys * 0.07], "left"),
            ];
            let mut best_c = cands[0];
            let mut best_n = crossings(cands[0].0, cands[0].1);
            for c in cands.iter().skip(1) {
                if best_n == 0 {
                    break;
                }
                let k = crossings(c.0, c.1);
                if k < best_n {
                    best_n = k;
                    best_c = *c;
                }
            }
            anchor = (best_c.0, best_c.1);
            mk.make(s, "text_add", id.clone(), json!({"text": txt, "at": anchor.0, "space": axes, "size": 24, "align": anchor.1, "style": {"color": "warn"}}))?;
            mk.anim(s, "anim_fade_in", &id, when + 0.3, 0.5)?;
            when += 0.8;
        }
        let end = when + 0.6;
        let summary = format!("{} constraint(s) on `{axes}`, feasible region {}", cons.len(), if empty { "empty".to_string() } else { area.map(|v| format!("area {}", n(v))).unwrap_or_else(|| "unbounded or nonlinear".into()) });
        let data = json!({
            "constraints": cons.iter().map(|k| json!({"text": k.text, "linear": k.half.is_some(), "strict": k.rel.strict(), "dashed": k.rel.strict()})).collect::<Vec<_>>(),
            "linear": all_linear,
            "vertices": verts,
            "area": area,
            "area_approx": grid_area,
            "bounded": bounded,
            "empty": empty,
            "objective": obj_data,
            "start": t0,
            "end": end,
        });
        finish(s, mk, &c, &base, summary, data)
    })?;
    let mut out = out;
    out.warnings.extend(warns);
    Ok(out)
}
