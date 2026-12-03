//! Tier 2 `venn` (toolset graph): Venn diagrams of two or three sets A, B, C as overlapping circles, with an optional
//! universe rectangle, a shaded region given by a set expression such as "(A|B)-C", elements placed inside their own
//! region and per-region counts. The set algebra (expression parser, region membership, exclusive counts) and the
//! region outlines (exact circle arcs stitched into polygons) are pure functions. Built ONLY from tier-1 tools
//! (`shape_circle`, `shape_rect`, `shape_polygon`, `text_add`, `group_create`, `anim_fade_in`).
use super::build::*;
use super::linear::{style_json, want_id};
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::{call_nested, ToolDef};
use crate::scene::{action_span, arr};
use crate::session::Session;
use crate::tool;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::f64::consts::TAU;

type P2 = (f64, f64);

// ---------------------------------------------------------------- set expressions

/// A parsed set expression over the set names.
#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Set(char),
    Not(Box<Expr>),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Diff(Box<Expr>, Box<Expr>),
}

/// Evaluates `e` for something that is a member of exactly the sets `memb` says; `in_u` tells whether it lies in the
/// universe (a complement is taken inside the universe, so it is false outside it).
pub fn eval(e: &Expr, memb: &dyn Fn(char) -> bool, in_u: bool) -> bool {
    match e {
        Expr::Set(c) => memb(*c),
        Expr::Not(x) => in_u && !eval(x, memb, in_u),
        Expr::And(a, b) => eval(a, memb, in_u) && eval(b, memb, in_u),
        Expr::Or(a, b) => eval(a, memb, in_u) || eval(b, memb, in_u),
        Expr::Diff(a, b) => eval(a, memb, in_u) && !eval(b, memb, in_u),
    }
}

struct Parser<'a> {
    cs: Vec<char>,
    i: usize,
    names: &'a [char],
    src: &'a str,
}

impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.cs.get(self.i).copied()
    }
    fn or_expr(&mut self) -> Result<Expr> {
        let mut l = self.and_expr()?;
        while let Some(c) = self.peek() {
            self.i += 1;
            match c {
                '|' => l = Expr::Or(Box::new(l), Box::new(self.and_expr()?)),
                '-' => l = Expr::Diff(Box::new(l), Box::new(self.and_expr()?)),
                _ => {
                    self.i -= 1;
                    break;
                }
            }
        }
        Ok(l)
    }
    fn and_expr(&mut self) -> Result<Expr> {
        let mut l = self.unary()?;
        while self.peek() == Some('&') {
            self.i += 1;
            l = Expr::And(Box::new(l), Box::new(self.unary()?));
        }
        Ok(l)
    }
    fn unary(&mut self) -> Result<Expr> {
        if self.peek() == Some('!') {
            self.i += 1;
            return Ok(Expr::Not(Box::new(self.unary()?)));
        }
        let mut e = self.atom()?;
        while matches!(self.peek(), Some('\'') | Some('!')) {
            self.i += 1;
            e = Expr::Not(Box::new(e));
        }
        Ok(e)
    }
    fn atom(&mut self) -> Result<Expr> {
        match self.peek() {
            Some('(') => {
                self.i += 1;
                let e = self.or_expr()?;
                if self.peek() != Some(')') {
                    return Err(ToolError(format!("unbalanced parentheses in shade `{}`: a `(` is never closed", self.src)));
                }
                self.i += 1;
                Ok(e)
            }
            Some(c) if c.is_alphabetic() => {
                self.i += 1;
                if self.names.contains(&c) {
                    Ok(Expr::Set(c))
                } else {
                    Err(ToolError(format!("unknown set `{c}` in shade `{}` (the sets are {})", self.src, self.names.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(", "))))
                }
            }
            Some(')') => Err(ToolError(format!("unbalanced parentheses in shade `{}`: unexpected `)`", self.src))),
            Some(c) => Err(ToolError(format!("unexpected `{c}` in shade `{}` (use set names, | & - ' ! and parentheses)", self.src))),
            None => Err(ToolError(format!("shade `{}` ends too early (an operand is missing)", self.src))),
        }
    }
}

/// Parses a set expression over `names`: `|` union, `&` intersection, `-` difference (`&` binds tighter than `|` and
/// `-`, which are equal and left-associative), complement `'` after or `!` before (or after) an operand, parentheses.
pub fn parse_expr(src: &str, names: &[char]) -> Result<Expr> {
    let cs: Vec<char> = src
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '\u{222a}' => '|',
            '\u{2229}' => '&',
            '\u{2216}' | '\\' | '\u{2212}' => '-',
            '\u{2032}' | '\u{2019}' => '\'',
            c => c,
        })
        .collect();
    if cs.is_empty() {
        return Err("shade is empty (write e.g. \"A&B\" or \"(A|B)-C\")".into());
    }
    let mut p = Parser { cs, i: 0, names, src };
    let e = p.or_expr()?;
    match p.peek() {
        None => Ok(e),
        Some(')') => Err(ToolError(format!("unbalanced parentheses in shade `{src}`: unexpected `)`"))),
        Some(c) => Err(ToolError(format!("unexpected `{c}` in shade `{src}` (use set names, | & - ' ! and parentheses)"))),
    }
}

// ---------------------------------------------------------------- set data

/// The canonical text of one element: numbers (also strings that read as numbers) in plain form, other strings trimmed.
pub fn element_key(v: &Value) -> Result<String> {
    match v {
        Value::Number(x) => x.as_f64().filter(|f| f.is_finite()).map(n).ok_or_else(|| ToolError(format!("element {v} is not a finite number"))),
        Value::String(s) => {
            let t = s.trim();
            if t.is_empty() {
                return Err("an element is an empty string".into());
            }
            Ok(as_num(t).map(n).unwrap_or_else(|| t.to_string()))
        }
        _ => Err(ToolError(format!("element {v} must be a number or a string"))),
    }
}

fn element_json(k: &str) -> Value {
    match as_num(k) {
        Some(f) if n(f) == k => {
            if f.fract() == 0.0 && f.abs() < 1e15 {
                json!(f as i64)
            } else {
                json!(f)
            }
        }
        _ => json!(k),
    }
}

fn sort_elements(v: &mut [String]) {
    v.sort_by(|a, b| match (as_num(a), as_num(b)) {
        (Some(x), Some(y)) => x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => a.cmp(b),
    });
}

/// The exclusive region key of an element: the sorted names of the sets containing it ("" when in none).
pub fn region_key(sets: &BTreeMap<char, Vec<String>>, el: &str) -> String {
    sets.iter().filter(|(_, v)| v.iter().any(|x| x == el)).map(|(c, _)| *c).collect()
}

/// Every non-empty region key of `names` ("A", "B", "AB" ... in a fixed order: by size, then alphabetically).
pub fn all_keys(names: &[char]) -> Vec<String> {
    let k = names.len();
    let mut keys: Vec<String> = (1..(1u32 << k)).map(|m| (0..k).filter(|b| m >> b & 1 == 1).map(|b| names[b]).collect()).collect();
    keys.sort_by(|a, b| a.len().cmp(&b.len()).then(a.cmp(b)));
    keys
}

/// The result of the set algebra, independent of any drawing.
#[derive(Debug, Clone)]
pub struct Algebra {
    /// Elements of the universe in a stable order.
    pub universe: Vec<String>,
    /// Elements per exclusive region key (non-empty keys only; "" for outside all sets).
    pub regions: BTreeMap<String, Vec<String>>,
    pub union_size: usize,
    pub intersection_size: usize,
    pub shaded: Vec<String>,
}

/// Exclusive regions, union / intersection sizes and the elements selected by `expr` (complements are taken in the
/// universe `universe`, which defaults to the union of the sets).
pub fn compute(sets: &BTreeMap<char, Vec<String>>, universe: Option<&[String]>, expr: Option<&Expr>) -> Algebra {
    let mut uni: Vec<String> = vec![];
    for v in sets.values() {
        for e in v {
            if !uni.contains(e) {
                uni.push(e.clone());
            }
        }
    }
    let union_size = uni.len();
    if let Some(u) = universe {
        for e in u {
            if !uni.contains(e) {
                uni.push(e.clone());
            }
        }
    }
    sort_elements(&mut uni);
    let mut regions: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for e in &uni {
        regions.entry(region_key(sets, e)).or_default().push(e.clone());
    }
    let intersection_size = uni.iter().filter(|e| sets.values().all(|v| v.contains(e))).count();
    let shaded = match expr {
        Some(x) => uni.iter().filter(|e| eval(x, &|c| sets.get(&c).is_some_and(|v| v.contains(e)), true)).cloned().collect(),
        None => vec![],
    };
    Algebra { universe: uni, regions, union_size, intersection_size, shaded }
}

// ---------------------------------------------------------------- region geometry (pure)

#[derive(Debug, Clone, Copy)]
pub struct Circ {
    pub c: P2,
    pub r: f64,
}

fn dist(a: P2, b: P2) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// Bit mask of the circles that contain `p`.
pub fn point_mask(circs: &[Circ], p: P2) -> u32 {
    circs.iter().enumerate().filter(|(_, c)| dist(p, c.c) < c.r).fold(0, |m, (i, _)| m | 1 << i)
}

/// Boundary loops of the region "inside exactly the circles in `mask`" (the outer boundary of the union for mask 0):
/// the exact circle arcs between circle-circle intersections, sampled and stitched end to end.
pub fn region_loops(circs: &[Circ], mask: u32) -> Vec<Vec<P2>> {
    let mut arcs: Vec<Vec<P2>> = vec![];
    for (i, ci) in circs.iter().enumerate() {
        let mut angs: Vec<f64> = vec![];
        for (m, cm) in circs.iter().enumerate() {
            if m == i {
                continue;
            }
            let d = dist(ci.c, cm.c);
            if d < 1e-9 {
                continue;
            }
            let a = (d * d + ci.r * ci.r - cm.r * cm.r) / (2.0 * d);
            let h2 = ci.r * ci.r - a * a;
            if h2 <= 1e-9 {
                continue;
            }
            let phi = (cm.c.1 - ci.c.1).atan2(cm.c.0 - ci.c.0);
            let off = (a / ci.r).clamp(-1.0, 1.0).acos();
            for t in [phi + off, phi - off] {
                angs.push(t.rem_euclid(TAU));
            }
        }
        angs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let spans: Vec<(f64, f64)> = if angs.is_empty() {
            vec![(0.0, TAU)]
        } else {
            (0..angs.len()).map(|k| (angs[k], if k + 1 < angs.len() { angs[k + 1] } else { angs[0] + TAU })).collect()
        };
        for (a0, a1) in spans {
            if a1 - a0 < 1e-9 {
                continue;
            }
            let mid = (a0 + a1) / 2.0;
            let mp = (ci.c.0 + ci.r * mid.cos(), ci.c.1 + ci.r * mid.sin());
            let ok = circs.iter().enumerate().filter(|(m, _)| *m != i).all(|(m, cm)| (dist(mp, cm.c) < cm.r) == (mask >> m & 1 == 1));
            if ok {
                let k = (((a1 - a0) / TAU * 160.0).ceil() as usize).max(6);
                arcs.push((0..=k).map(|j| {
                    let t = a0 + (a1 - a0) * j as f64 / k as f64;
                    (ci.c.0 + ci.r * t.cos(), ci.c.1 + ci.r * t.sin())
                }).collect());
            }
        }
    }
    let near = |a: P2, b: P2| dist(a, b) < 1e-6;
    let mut loops = vec![];
    while !arcs.is_empty() {
        let mut chain = arcs.remove(0);
        loop {
            let (first, last) = (chain[0], *chain.last().unwrap());
            if near(first, last) && chain.len() > 2 {
                chain.pop();
                break;
            }
            let Some(k) = arcs.iter().position(|a| near(a[0], last) || near(*a.last().unwrap(), last)) else {
                break;
            };
            let mut a = arcs.remove(k);
            if !near(a[0], last) {
                a.reverse();
            }
            chain.extend(a.into_iter().skip(1));
        }
        loops.push(chain);
    }
    loops
}

fn signed_area(l: &[P2]) -> f64 {
    (0..l.len()).map(|i| {
        let (a, b) = (l[i], l[(i + 1) % l.len()]);
        a.0 * b.1 - b.0 * a.1
    }).sum::<f64>() / 2.0
}

// ---------------------------------------------------------------- args

shape_args!(
    VennArgs {
        /// The sets, by name: {"A": [1, 2, 3], "B": [3, 4]}; two or three of the names A, B, C; elements are numbers or
        /// strings; no set may be empty.
        sets: BTreeMap<String, Vec<Value>>,
        /// Optional universe: a list of elements. Draws the rectangle U; elements in no set are listed in it.
        universe: Option<Vec<Value>>,
        /// Shaded region as a set expression over the set names: | union, & intersection, - difference, ' or ! complement
        /// (inside the universe, or inside the union of the sets when there is no universe), parentheses.
        shade: Option<String>,
        /// Print the number of elements of each region (default false).
        show_counts: Option<bool>,
        /// Write the elements into their regions (default true unless show_counts is on).
        show_elements: Option<bool>,
        /// A title above the diagram.
        title: Option<String>,
        /// Canvas region [x, y, w, h] the diagram is centred in (default [240, 100, 800, 540]).
        rect: Option<[f64; 4]>,
        /// Scene time the shaded region fades in (default 1.4 s after the circles start).
        begin: Option<f64>,
    }
);

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("venn", "graph", 2, "Venn diagram of two or three sets (`sets`: {\"A\": [..], \"B\": [..], \"C\": [..]}, elements numbers or strings) as overlapping circles with labels, centred in `rect` (default [240, 100, 800, 540]; optional `title`). `universe` (a list) adds the rectangle U and lists the elements that are in no set. `shade` is a set expression over the set names: `|` union, `&` intersection, `-` difference, `'` or `!` complement (inside the universe, or the union of the sets when there is none), parentheses; `&` binds tighter than `|` and `-`: \"A&B\", \"(A|B)-C\", \"A'\". The shaded region is computed per Venn region (4 regions for 2 sets, 8 for 3) and drawn as exact filled polygons under the circle outlines. Elements are written into their own region (`show_elements`, default on unless `show_counts`); `show_counts: true` prints the element count of every region. The circles fade in, then the shading fades in at `begin`. Returns data {regions: {\"A\": n, \"AB\": n, ...} exclusive counts (every non-empty key), outside (elements in the universe but in no set), universe_size, union_size, intersection_size (elements in all sets), set_sizes, shaded_count, shaded_elements (null without `shade`), shaded_regions (region keys, \"outside\" included when shaded)}. Ids: <id>_c<S> circles, <id>_l<S> set labels, <id>_u / <id>_ut (universe rectangle and its label), <id>_sh_<KEY> shading (KEY like AB, or out), <id>_e<k> elements, <id>_n_<KEY> counts, <id>_title; the whole drawing is group <id>.", VennArgs, r#"{"sets":{"A":[1,2,3,4],"B":[3,4,5]},"shade":"A&B"}"#, venn)]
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
    fn fade(&self, s: &mut Session, target: &str, start: f64, dur: f64) -> Result<()> {
        call_nested(s, self.caller, "anim_fade_in", json!({"target": target, "start": (start * 1000.0).round() / 1000.0, "duration": (dur * 1000.0).round() / 1000.0}))?;
        Ok(())
    }
}

fn timeline_end_of(scene: &Value) -> f64 {
    arr(scene, "timeline").iter().map(|a| action_span(a).1).fold(0.0, f64::max)
}

fn pj(p: P2) -> Value {
    json!([(p.0 * 100.0).round() / 100.0, (p.1 * 100.0).round() / 100.0])
}

fn set_color(c: char) -> &'static str {
    match c {
        'A' => "a",
        'B' => "b",
        _ => "c",
    }
}

fn key_id(key: &str) -> String {
    if key.is_empty() { "out".into() } else { key.to_string() }
}

/// Circle layout for the names inside the drawing area `[x, y, w, h]` (`margin` kept free around the circles).
fn layout(k: usize, area: [f64; 4], margin: f64) -> Vec<Circ> {
    let (cx, cy) = (area[0] + area[2] / 2.0, area[1] + area[3] / 2.0);
    let (iw, ih) = ((area[2] - 2.0 * margin).max(60.0), (area[3] - 2.0 * margin).max(60.0));
    if k == 2 {
        let r = (iw / 3.1).min(ih / 2.0);
        let d = 1.1 * r;
        vec![Circ { c: (cx - d / 2.0, cy), r }, Circ { c: (cx + d / 2.0, cy), r }]
    } else {
        let hh = 0.866_025_403_784_438_6;
        let r = (iw / 3.0).min(ih / (2.0 + hh));
        let d = r;
        let oy = cy - hh * d / 2.0;
        vec![Circ { c: (cx - d / 2.0, oy), r }, Circ { c: (cx + d / 2.0, oy), r }, Circ { c: (cx, oy + hh * d), r }]
    }
}

// ---------------------------------------------------------------- entry

fn venn(s: &mut Session, a: VennArgs) -> Result<Outcome> {
    // sets
    if !(2..=3).contains(&a.sets.len()) {
        return Err(ToolError(format!("venn draws 2 or 3 sets, got {}", a.sets.len())));
    }
    let mut sets: BTreeMap<char, Vec<String>> = BTreeMap::new();
    for (name, els) in &a.sets {
        let mut cs = name.chars();
        let c = match (cs.next(), cs.next()) {
            (Some(c @ ('A' | 'B' | 'C')), None) => c,
            _ => return Err(ToolError(format!("unknown set name `{name}` (the sets are called A, B and C)"))),
        };
        if els.is_empty() {
            return Err(ToolError(format!("set {c} is empty (give every set at least one element)")));
        }
        let mut v: Vec<String> = vec![];
        for e in els {
            let k = element_key(e)?;
            if !v.contains(&k) {
                v.push(k);
            }
        }
        sets.insert(c, v);
    }
    let names: Vec<char> = sets.keys().copied().collect();
    let universe: Option<Vec<String>> = match &a.universe {
        Some(u) => {
            let mut v: Vec<String> = vec![];
            for e in u {
                let k = element_key(e)?;
                if !v.contains(&k) {
                    v.push(k);
                }
            }
            Some(v)
        }
        None => None,
    };
    let expr = match &a.shade {
        Some(x) => Some(parse_expr(x, &names)?),
        None => None,
    };
    if a.begin.is_some_and(|t| !(t.is_finite() && t >= 0.0)) {
        return Err("begin must be a time >= 0".into());
    }
    let rect = a.rect.unwrap_or([240.0, 100.0, 800.0, 540.0]);
    if !(rect.iter().all(|v| v.is_finite()) && rect[2] > 300.0 && rect[3] > 250.0) {
        return Err(ToolError(format!("rect {rect:?} must be [x, y, w, h] with w > 300 and h > 250")));
    }
    let mut warns: Vec<String> = vec![];
    let alg = compute(&sets, universe.as_deref(), expr.as_ref());
    if let Some(u) = &universe {
        let missing = alg.universe.len() - u.len();
        if missing > 0 {
            warns.push(format!("{missing} element(s) of the sets were not in `universe`; they were added to it"));
        }
    }
    let has_u = universe.is_some();
    let show_counts = a.show_counts == Some(true);
    let show_elements = a.show_elements.unwrap_or(!show_counts);

    // layout
    let c = a.common();
    let base = want_id(s, &c, "venn")?;
    let user = style_json(&a.style);
    let top = if a.title.is_some() { 46.0 } else { 0.0 };
    let area = [rect[0], rect[1] + top, rect[2], rect[3] - top];
    let circs = layout(names.len(), area, if has_u { 62.0 } else { 56.0 });
    let label_dirs: Vec<P2> = if names.len() == 2 { vec![(-0.72, -0.69), (0.72, -0.69)] } else { vec![(-0.8, -0.6), (0.8, -0.6), (0.0, 1.0)] };
    let label_pos: Vec<P2> = circs.iter().zip(&label_dirs).map(|(c, d)| (c.c.0 + d.0 * (c.r + 36.0), c.c.1 + d.1 * (c.r + 36.0))).collect();
    // obstacles for element placement: set labels and the U label
    let mut obstacles: Vec<(P2, f64)> = label_pos.iter().map(|p| (*p, 26.0)).collect();
    obstacles.push(((area[0] + 26.0, area[1] + 28.0), 28.0));
    let rect_pts = [(area[0], area[1]), (area[0] + area[2], area[1]), (area[0] + area[2], area[1] + area[3]), (area[0], area[1] + area[3])];

    let key_of_mask = |m: u32| -> String { names.iter().enumerate().filter(|(i, _)| m >> i & 1 == 1).map(|(_, c)| *c).collect() };
    let in_rect = |p: P2| p.0 > area[0] && p.0 < area[0] + area[2] && p.1 > area[1] && p.1 < area[1] + area[3];
    let clearance = |p: P2| -> f64 {
        let mut c = circs.iter().map(|ci| (dist(p, ci.c) - ci.r).abs()).fold(f64::MAX, f64::min);
        if has_u {
            c = c.min(p.0 - area[0]).min(area[0] + area[2] - p.0).min(p.1 - area[1]).min(area[1] + area[3] - p.1);
        }
        for (o, rad) in &obstacles {
            c = c.min(dist(p, *o) - rad);
        }
        c
    };
    let region_ok = |p: P2, mask: u32| point_mask(&circs, p) == mask && (mask != 0 || (has_u && in_rect(p)));
    // the "pole" of every region: the roomiest point of it
    let mut poles: BTreeMap<u32, P2> = BTreeMap::new();
    {
        let (x0, y0) = (area[0], area[1]);
        let steps = (area[2] / 4.0) as i32;
        let stepy = (area[3] / 4.0) as i32;
        let mut best: BTreeMap<u32, f64> = BTreeMap::new();
        for ix in 0..=steps {
            for iy in 0..=stepy {
                let p = (x0 + ix as f64 * 4.0, y0 + iy as f64 * 4.0);
                let m = point_mask(&circs, p);
                if m == 0 && !(has_u && in_rect(p)) {
                    continue;
                }
                let cl = clearance(p);
                if best.get(&m).is_none_or(|b| cl > *b + 1e-9) {
                    best.insert(m, cl);
                    poles.insert(m, p);
                }
            }
        }
    }

    // which regions are shaded
    let mut shaded_masks: Vec<u32> = vec![];
    if let Some(x) = &expr {
        for m in 0..(1u32 << names.len()) {
            if m == 0 && !has_u {
                continue;
            }
            if eval(x, &|c| names.iter().position(|n| *n == c).is_some_and(|i| m >> i & 1 == 1), true) {
                shaded_masks.push(m);
            }
        }
        if shaded_masks.is_empty() {
            warns.push("the shade expression selects no region (nothing is shaded)".into());
        }
    }

    let t0 = (timeline_end_of(s.scene()) * 100.0).round() / 100.0;
    let t_shade = a.begin.unwrap_or(t0 + 1.4);
    let shade_col = user.get("color").cloned().unwrap_or(json!("accent"));
    let shade_op = user.get("fill_opacity").cloned().unwrap_or(json!(0.5));
    let mut out = s.batch("venn", |s| {
        let mut mk = Maker { ids: vec![], caller: "venn" };
        // universe rectangle first (below everything)
        if has_u {
            mk.make(s, "shape_rect", format!("{base}_u"), json!({"at": [area[0], area[1]], "width": area[2], "height": area[3], "anchor": "vertex:0", "style": {"color": "muted", "width": 2}}))?;
            mk.fade(s, &format!("{base}_u"), t0, 0.6)?;
        }
        // shading under the outlines
        for &m in &shaded_masks {
            let key = key_of_mask(m);
            let loops = region_loops(&circs, m);
            for (li, lp) in loops.iter().enumerate() {
                let mut pts: Vec<P2> = vec![];
                if m == 0 {
                    // keyhole: the rectangle with the union cut out (opposite winding, zero-width bridge)
                    let mut l = lp.clone();
                    if signed_area(&l) > 0.0 {
                        l.reverse();
                    }
                    pts.extend(rect_pts);
                    pts.push(rect_pts[0]);
                    pts.extend(l.iter().copied());
                    pts.push(l[0]);
                    pts.push(rect_pts[0]);
                } else {
                    pts = lp.clone();
                }
                let id = if li == 0 { format!("{base}_sh_{}", key_id(&key)) } else { format!("{base}_sh_{}{}", key_id(&key), li + 1) };
                mk.make(s, "shape_polygon", id.clone(), json!({"points": pts.iter().map(|p| pj(*p)).collect::<Vec<_>>(), "style": {"color": shade_col, "fill": shade_col, "fill_opacity": shade_op, "width": 0}}))?;
                mk.fade(s, &id, t_shade, 0.8)?;
            }
        }
        // circles and labels
        for (i, nm) in names.iter().enumerate() {
            let col = json!(set_color(*nm));
            let id = format!("{base}_c{nm}");
            mk.make(s, "shape_circle", id.clone(), json!({"center": pj(circs[i].c), "radius": (circs[i].r * 100.0).round() / 100.0, "style": {"color": col, "width": 3.5}}))?;
            mk.fade(s, &id, t0 + 0.2 * i as f64, 0.6)?;
            let id = format!("{base}_l{nm}");
            mk.make(s, "text_add", id.clone(), json!({"text": nm.to_string(), "at": pj(label_pos[i]), "size": 32, "align": "center", "style": {"color": col}}))?;
            mk.fade(s, &id, t0 + 0.2 * i as f64, 0.6)?;
        }
        if has_u {
            mk.make(s, "text_add", format!("{base}_ut"), json!({"text": "U", "at": pj((area[0] + 26.0, area[1] + 28.0)), "size": 28, "align": "center", "style": {"color": "muted"}}))?;
            mk.fade(s, &format!("{base}_ut"), t0, 0.6)?;
        }
        if let Some(t) = &a.title {
            mk.make(s, "text_add", format!("{base}_title"), json!({"text": t, "at": pj((rect[0] + rect[2] / 2.0, rect[1] + 22.0)), "size": 34, "align": "center", "style": {"color": "primary"}}))?;
            mk.fade(s, &format!("{base}_title"), t0, 0.6)?;
        }
        // counts and elements
        let t_el = t0 + 0.8;
        let mut ecount = 0;
        for m in 0..(1u32 << names.len()) {
            if m == 0 && !has_u {
                continue;
            }
            let key = key_of_mask(m);
            let els = alg.regions.get(&key).cloned().unwrap_or_default();
            let Some(&pole) = poles.get(&m) else {
                continue;
            };
            if show_counts {
                let id = format!("{base}_n_{}", key_id(&key));
                let col = if els.is_empty() { "muted" } else { "primary" };
                mk.make(s, "text_add", id.clone(), json!({"text": els.len().to_string(), "at": pj(pole), "size": 34, "align": "center", "style": {"color": col}}))?;
                mk.fade(s, &id, t_el, 0.6)?;
            }
            if show_elements && !els.is_empty() {
                let maxlen = els.iter().map(|e| e.chars().count()).max().unwrap_or(1) as f64;
                let mut placed: Vec<P2> = vec![];
                let mut size = 24.0;
                for sc in [1.0, 0.8, 0.65] {
                    size = 24.0 * sc;
                    let (cw, ch) = ((0.62 * size * maxlen + 14.0 * sc).max(26.0 * sc), 1.25 * size);
                    let mut cands: Vec<(f64, P2)> = vec![];
                    for j in -14i32..=14 {
                        for i in -14i32..=14 {
                            let off = if j.rem_euclid(2) == 1 { cw / 2.0 } else { 0.0 };
                            let p = (pole.0 + i as f64 * cw + off, pole.1 + j as f64 * ch);
                            if region_ok(p, m) && clearance(p) >= (0.32 * cw).max(8.0) {
                                cands.push((dist(p, pole), p));
                            }
                        }
                    }
                    cands.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap_or(std::cmp::Ordering::Equal));
                    placed = cands.into_iter().map(|c| c.1).collect();
                    if placed.len() >= els.len() {
                        break;
                    }
                }
                if placed.len() < els.len() {
                    warns.push(format!("region {} holds {} elements but only {} fit; the rest are not drawn (use show_counts)", if key.is_empty() { "outside".to_string() } else { key.clone() }, els.len(), placed.len()));
                }
                placed.truncate(els.len());
                // reading order: top to bottom, left to right
                placed.sort_by(|p, q| ((p.1 / 4.0).round(), p.0).partial_cmp(&((q.1 / 4.0).round(), q.0)).unwrap_or(std::cmp::Ordering::Equal));
                for (e, p) in els.iter().zip(&placed) {
                    ecount += 1;
                    let id = format!("{base}_e{ecount}");
                    mk.make(s, "text_add", id.clone(), json!({"text": e, "at": pj((p.0, p.1 + 0.02 * size)), "size": (size * 10.0).round() / 10.0, "align": "center", "style": {"color": "primary"}}))?;
                    mk.fade(s, &id, t_el, 0.6)?;
                }
            }
        }
        let end = (t_shade + 0.8).max(t_el + 0.6);
        let reg_json: serde_json::Map<String, Value> = all_keys(&names).into_iter().map(|k| (k.clone(), json!(alg.regions.get(&k).map_or(0, Vec::len)))).collect();
        let shaded_keys: Vec<String> = shaded_masks.iter().map(|&m| if m == 0 { "outside".to_string() } else { key_of_mask(m) }).collect();
        let data = json!({
            "regions": reg_json,
            "outside": alg.regions.get("").map_or(0, Vec::len),
            "universe_size": alg.universe.len(),
            "union_size": alg.union_size,
            "intersection_size": alg.intersection_size,
            "set_sizes": names.iter().map(|c| (c.to_string(), json!(sets[c].len()))).collect::<serde_json::Map<_, _>>(),
            "shaded_count": if expr.is_some() { json!(alg.shaded.len()) } else { Value::Null },
            "shaded_elements": if expr.is_some() { json!(alg.shaded.iter().map(|e| element_json(e)).collect::<Vec<_>>()) } else { Value::Null },
            "shaded_regions": shaded_keys,
            "start": t0,
            "end": end,
        });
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
        let o = call_nested(s, "venn", "group_create", g)?;
        let mut out = Outcome::new(format!("Venn diagram of {} sets (union {}, common {}) as group `{base}`", names.len(), alg.union_size, alg.intersection_size)).created(o.created);
        out.data = data;
        Ok(out)
    })?;
    out.warnings.extend(warns);
    Ok(out)
}
