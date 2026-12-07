//! Tier 2 `algebra_tiles` (toolset graph): the area model of factoring and multiplying. Mode "factor" draws the tiles of
//! x^2 + bx + c (one big x^2 square, x rectangles, unit squares; negative tiles in the contrasting colour `bad` with a
//! dashed outline) as a loose tray and, when the polynomial factors over the integers, slides them into the
//! (x + p)(x + q) rectangle with labelled sides. Mode "multiply" draws the four-part area model of (x + p)(x + q):
//! x^2, px, qx and pq. The factor search and tile bookkeeping are pure functions.
//! Built ONLY from tier-1 tools (`shape_rect`, `shape_polyline`, `text_add`, `group_create`, `anim_fade_in`, `anim_move`).
use super::build::*;
use super::linear::want_id;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::{call_nested, ToolDef};
use crate::scene::{action_span, arr};
use crate::session::Session;
use crate::tool;
use serde_json::{json, Value};

type P2 = [f64; 2];

// ---------------------------------------------------------------- pure algebra

/// Integer factors (p, q) of x^2 + bx + c = (x + p)(x + q), sorted ascending with p <= q (x^2 - x - 6 = (x - 3)(x + 2)
/// gives (-3, 2)), or None when it does not factor over the integers.
pub fn factor_pair(b: i64, c: i64) -> Option<(i64, i64)> {
    if c == 0 {
        return Some((b.min(0), b.max(0)));
    }
    let m = c.abs();
    (-m..=m).filter(|p| *p != 0 && c % p == 0).map(|p| (p, c / p)).filter(|(p, q)| p + q == b && p <= q).min()
}

fn term(coef: i64, var: &str, first: bool) -> String {
    if coef == 0 {
        return String::new();
    }
    let sign = if coef < 0 { "-" } else if first { "" } else { "+" };
    let mag = coef.abs();
    let body = if var.is_empty() {
        mag.to_string()
    } else if mag == 1 {
        var.to_string()
    } else {
        format!("{mag}{var}")
    };
    format!("{sign}{body}")
}

/// "x^2+5x+6", "x^2-x-6", "x^2+1".
pub fn poly_text(b: i64, c: i64) -> String {
    format!("x^2{}{}", term(b, "x", false), term(c, "", false))
}

/// "(x+2)(x+3)", "(x-3)(x+2)"; a zero factor drops out: x(x+3), x^2.
pub fn factored_text(p: i64, q: i64) -> String {
    let f = |k: i64| if k == 0 { "x".to_string() } else { format!("(x{}{})", if k < 0 { "-" } else { "+" }, k.abs()) };
    match (p, q) {
        (0, 0) => "x^2".into(),
        (0, k) | (k, 0) => format!("x{}", f(k)),
        _ => format!("{}{}", f(p), f(q)),
    }
}

fn side_text(k: i64) -> String {
    match k {
        0 => "x".into(),
        _ => format!("x {} {}", if k < 0 { "-" } else { "+" }, k.abs()),
    }
}

// ---------------------------------------------------------------- args

shape_args!(
    AlgebraTilesArgs {
        /// "factor" (default): tiles of x^2 + bx + c arranged into a rectangle; "multiply": the area model of (x + p)(x + q).
        mode: Option<String>,
        /// factor: the integer coefficients of x^2 + b x + c.
        b: Option<i64>,
        c: Option<i64>,
        /// multiply: the integers p and q of (x + p)(x + q) (negative allowed; at most 12 in size).
        p: Option<i64>,
        q: Option<i64>,
        /// multiply: the value of x for the cell areas returned in data (default 1).
        x_value: Option<f64>,
        /// Canvas region [x, y, w, h] the drawing uses (default [40, 130, 1200, 540]).
        rect: Option<[f64; 4]>,
        /// factor: start with the loose tray and slide the tiles into the rectangle (default true); false places them
        /// straight into the rectangle.
        animate: Option<bool>,
        /// Scene time the animation starts (default: after everything so far).
        begin: Option<f64>,
    }
);

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("algebra_tiles", "graph", 2, "Algebra tiles, the area model of factoring. Mode \"factor\" (default): the tiles of x^2 + b x + c (integers b, c; one big x^2 square, |b| x rectangles, |c| unit squares; negative tiles are drawn in the contrasting colour `bad` with a dashed outline) lie in a loose tray, then slide into the (x + p)(x + q) rectangle with brace labels on the sides (when p and q have opposite signs the rectangle also needs zero pairs of +x and -x tiles). Returns data {expanded: \"x^2+5x+6\", factors: [p, q] sorted ascending with p <= q (x^2-x-6 gives [-3, 2]) or null when it does not factor over the integers, factored: \"(x+2)(x+3)\", tiles: {x2, x, units} (signed counts of the polynomial), pile: tiles actually drawn, zero_pairs}. Mode \"multiply\": the four-part area model of (x + p)(x + q): cells x^2, qx, px, pq (sized by |p|, |q|, negative cells in `bad`), column and row labels, and data {expanded, factored, cells:[{label, id, area}] at x = x_value, sum}. Ids: <id>_s (x^2 tile), <id>_x1.. (x tiles), <id>_u1.. (unit tiles), <id>_top / <id>_left (braces, factor mode) with <id>_top_t / <id>_left_t, <id>_col1_t.. / <id>_row1_t.. (multiply labels), <id>_eq (equation), <id>_c1..c4 (multiply cells: x^2, px, qx, pq) with labels <id>_c<k>_t; the whole drawing is group <id>.", AlgebraTilesArgs, r#"{"mode":"factor","b":5,"c":6}"#, algebra_tiles)]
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
    fn mv(&self, s: &mut Session, target: &str, to: P2, start: f64, dur: f64) -> Result<()> {
        call_nested(s, self.caller, "anim_move", json!({"target": target, "to": [to[0], to[1]], "start": (start * 1000.0).round() / 1000.0, "duration": (dur * 1000.0).round() / 1000.0}))?;
        Ok(())
    }
}

fn timeline_end_of(scene: &Value) -> f64 {
    arr(scene, "timeline").iter().map(|a| action_span(a).1).fold(0.0, f64::max)
}

fn finish(s: &mut Session, mk: Maker, c: &Common, base: &str, summary: String, data: Value) -> Result<Outcome> {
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

/// The x tile is this many unit lengths long (not an integer, so an x tile never looks like a row of units).
const X_LEN: f64 = 2.6;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Sq,
    X,
    U,
}

struct Tile {
    kind: Kind,
    neg: bool,
    w: f64,
    h: f64,
    /// centre in the finished rectangle
    to: P2,
}

fn tile_style(kind: Kind, neg: bool) -> Value {
    if neg {
        json!({"color": "bad", "fill": "bad", "fill_opacity": 0.5, "width": 2.5, "dash": "dashed"})
    } else {
        let col = match kind {
            Kind::Sq => "a",
            Kind::X => "good",
            Kind::U => "accent",
        };
        json!({"color": col, "fill": col, "fill_opacity": 0.75, "width": 2.5})
    }
}

/// The tiles of the box (x + p)(x + q) with its top-left corner at (bx, by), unit length u.
fn box_tiles(p: i64, q: i64, bx: f64, by: f64, u: f64) -> Vec<Tile> {
    let xl = X_LEN * u;
    let mut v = vec![Tile { kind: Kind::Sq, neg: false, w: xl, h: xl, to: [bx + xl / 2.0, by + xl / 2.0] }];
    for i in 0..p.abs() {
        v.push(Tile { kind: Kind::X, neg: p < 0, w: u, h: xl, to: [bx + xl + (i as f64 + 0.5) * u, by + xl / 2.0] });
    }
    for j in 0..q.abs() {
        v.push(Tile { kind: Kind::X, neg: q < 0, w: xl, h: u, to: [bx + xl / 2.0, by + xl + (j as f64 + 0.5) * u] });
    }
    for i in 0..p.abs() {
        for j in 0..q.abs() {
            v.push(Tile { kind: Kind::U, neg: p * q < 0, w: u, h: u, to: [bx + xl + (i as f64 + 0.5) * u, by + xl + (j as f64 + 0.5) * u] });
        }
    }
    v
}

/// The tiles of the polynomial itself (no rectangle): x^2 + bx + c.
fn poly_tiles(b: i64, c: i64, u: f64) -> Vec<Tile> {
    let xl = X_LEN * u;
    let mut v = vec![Tile { kind: Kind::Sq, neg: false, w: xl, h: xl, to: [0.0, 0.0] }];
    for _ in 0..b.abs() {
        v.push(Tile { kind: Kind::X, neg: b < 0, w: xl, h: u, to: [0.0, 0.0] });
    }
    for _ in 0..c.abs() {
        v.push(Tile { kind: Kind::U, neg: c < 0, w: u, h: u, to: [0.0, 0.0] });
    }
    v
}

/// Shelf packing of the tiles into a tray whose top-left corner is (x, y) and width w; returns the centres.
fn tray(tiles: &[Tile], x: f64, y: f64, w: f64) -> Vec<P2> {
    let gap = 10.0;
    let (mut cx, mut cy, mut row_h) = (x, y, 0.0f64);
    let mut out = vec![];
    for t in tiles {
        if cx > x && cx + t.w > x + w {
            cx = x;
            cy += row_h + gap;
            row_h = 0.0;
        }
        out.push([cx + t.w / 2.0, cy + t.h / 2.0]);
        cx += t.w + gap;
        row_h = row_h.max(t.h);
    }
    out
}

fn count_text(x2: i64, xs: i64, us: i64) -> String {
    let part = |k: i64, what: &str| match k {
        0 => None,
        k if k < 0 => Some(format!("{} negative {what}", -k)),
        k => Some(format!("{k} {what}")),
    };
    [part(x2, "x² tile"), part(xs, if xs.abs() == 1 { "x tile" } else { "x tiles" }), part(us, if us.abs() == 1 { "unit tile" } else { "unit tiles" })].into_iter().flatten().collect::<Vec<_>>().join(", ")
}

fn check_rect(r: [f64; 4]) -> Result<()> {
    if r.iter().all(|v| v.is_finite()) && r[2] > 400.0 && r[3] > 300.0 {
        Ok(())
    } else {
        Err(ToolError(format!("rect {r:?} must be [x, y, w, h] with w > 400 and h > 300")))
    }
}

// ---------------------------------------------------------------- entry

fn algebra_tiles(s: &mut Session, a: AlgebraTilesArgs) -> Result<Outcome> {
    if let Some(t) = a.begin.filter(|t| !(t.is_finite() && *t >= 0.0)) {
        return Err(ToolError(format!("begin {t} must be a time >= 0")));
    }
    match a.mode.as_deref().unwrap_or("factor") {
        "factor" => factor(s, a),
        "multiply" => multiply(s, a),
        m => Err(ToolError(format!("unknown mode `{m}` (factor or multiply)"))),
    }
}

fn t_begin(s: &Session, a: &AlgebraTilesArgs) -> f64 {
    a.begin.unwrap_or_else(|| (timeline_end_of(s.scene()) * 100.0).round() / 100.0)
}

/// A curly brace as a canvas polyline from `a` to `b`, the tip pointing along the unit normal `nrm` by `depth`.
fn brace_points(a: P2, b: P2, nrm: P2, depth: f64) -> Vec<P2> {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = dx.hypot(dy);
    let t = [dx / len, dy / len];
    let r = (len / 4.0).min(depth * 1.2).max(3.0);
    let d = depth / 2.0;
    let steps = 8;
    let mut prof: Vec<P2> = vec![];
    for i in 0..=steps {
        let w = i as f64 / steps as f64;
        prof.push([w * r, d * (w * std::f64::consts::FRAC_PI_2).sin()]);
    }
    let mid = len / 2.0;
    for i in 1..=steps {
        let w = i as f64 / steps as f64;
        prof.push([mid - r + w * r, d + d * (1.0 - (w * std::f64::consts::FRAC_PI_2).cos())]);
    }
    let half = prof.clone();
    for p in half.iter().rev().skip(1) {
        prof.push([len - p[0], p[1]]);
    }
    prof.iter().map(|[u, v]| [a[0] + t[0] * u + nrm[0] * v, a[1] + t[1] * u + nrm[1] * v]).collect()
}

/// Braces (polylines) over the top and down the left side of the box with labels at their tips.
#[allow(clippy::too_many_arguments)]
fn braces(mk: &mut Maker, s: &mut Session, base: &str, bx: f64, by: f64, w: f64, h: f64, top: &str, left: &str, t: f64) -> Result<()> {
    let depth = 18.0;
    let tp = brace_points([bx, by - 14.0], [bx + w, by - 14.0], [0.0, -1.0], depth);
    mk.make(s, "shape_polyline", format!("{base}_top"), json!({"points": tp, "style": {"color": "primary", "width": 2.5}}))?;
    mk.anim(s, "anim_draw", &format!("{base}_top"), t, 0.7)?;
    mk.make(s, "text_add", format!("{base}_top_t"), json!({"text": top, "at": [bx + w / 2.0, by - 14.0 - depth - 28.0], "size": 28, "style": {"color": "primary"}}))?;
    mk.anim(s, "anim_fade_in", &format!("{base}_top_t"), t + 0.4, 0.5)?;
    let lp = brace_points([bx - 14.0, by], [bx - 14.0, by + h], [-1.0, 0.0], depth);
    mk.make(s, "shape_polyline", format!("{base}_left"), json!({"points": lp, "style": {"color": "primary", "width": 2.5}}))?;
    mk.anim(s, "anim_draw", &format!("{base}_left"), t, 0.7)?;
    mk.make(s, "text_add", format!("{base}_left_t"), json!({"text": left, "at": [bx - 14.0 - depth - 14.0, by + h / 2.0], "size": 28, "align": "right", "style": {"color": "primary"}}))?;
    mk.anim(s, "anim_fade_in", &format!("{base}_left_t"), t + 0.4, 0.5)?;
    Ok(())
}

// ---------------------------------------------------------------- factor

fn factor(s: &mut Session, a: AlgebraTilesArgs) -> Result<Outcome> {
    for bad in [("p", a.p.is_some()), ("q", a.q.is_some()), ("x_value", a.x_value.is_some())] {
        if bad.1 {
            return Err(ToolError(format!("`{}` is only for mode \"multiply\"", bad.0)));
        }
    }
    let (b, c0) = (a.b.ok_or("factor needs `b` (x^2 + bx + c)")?, a.c.ok_or("factor needs `c` (x^2 + bx + c)")?);
    if b.abs() > 30 || c0.abs() > 60 {
        return Err("|b| must be at most 30 and |c| at most 60 (the tiles would not fit)".into());
    }
    let factors = factor_pair(b, c0);
    let r = a.rect.unwrap_or([40.0, 130.0, 1200.0, 540.0]);
    check_rect(r)?;
    let com = a.common();
    let base = want_id(s, &com, "tiles")?;
    let t0 = t_begin(s, &a);
    let animate = a.animate != Some(false);
    let (pw, gap) = (r[2] * 0.33, 40.0);
    // unit length: the box must fit its panel, the tray its panel
    let (bw_avail, bh_avail) = (r[2] - pw - gap - 120.0, r[3] - 190.0);
    let mut u = 52.0f64;
    if let Some((p, q)) = factors {
        u = u.min(bw_avail / (X_LEN + p.abs() as f64)).min(bh_avail / (X_LEN + q.abs() as f64));
    }
    let (mut bx, mut by) = (0.0, 0.0);
    let (mut bw, mut bh) = (0.0, 0.0);
    let tiles_drawn: Vec<Tile> = match factors {
        Some((p, q)) => {
            bw = (X_LEN + p.abs() as f64) * u;
            bh = (X_LEN + q.abs() as f64) * u;
            bx = (r[0] + r[2] / 2.0 + 40.0 - bw / 2.0).max(r[0] + pw + gap + 100.0);
            by = r[1] + 70.0 + (bh_avail - bh) / 2.0;
            box_tiles(p, q, bx, by, u)
        }
        None => poly_tiles(b, c0, u),
    };
    if tiles_drawn.len() > 130 {
        return Err(ToolError(format!("{} tiles are too many to draw", tiles_drawn.len())));
    }
    // shrink the unit when the tray overflows its panel
    // the loose tray sits just left of the box, inside the panel the look draws around the drawing (the tiles start there, so
    // they never slide in from outside it): as narrow as fits the region, hugging the box
    let mut pile = tray(&tiles_drawn, r[0], r[1] + 20.0, pw);
    if factors.is_some() {
        for frac in [0.25, 0.33] {
            pile = tray(&tiles_drawn, r[0], r[1] + 20.0, r[2] * frac);
            let bottom = pile.iter().zip(&tiles_drawn).map(|(c, t)| c[1] + t.h / 2.0).fold(0.0, f64::max);
            if bottom <= r[1] + r[3] {
                break;
            }
        }
        let used = pile.iter().zip(&tiles_drawn).map(|(c, t)| c[0] + t.w / 2.0).fold(r[0], f64::max) - r[0];
        let dx = (bx - 70.0 - used - r[0]).max(0.0);
        for c in pile.iter_mut() {
            c[0] += dx;
        }
    }
    let overflow = pile.iter().zip(&tiles_drawn).map(|(c, t)| c[1] + t.h / 2.0).fold(0.0, f64::max) - (r[1] + r[3]);
    let mut warns = vec![];
    if overflow > 0.0 {
        warns.push("the tray is taller than the drawing region; tiles may run off the canvas (use a smaller polynomial or rect)".to_string());
    }
    let (mut n_sq, mut n_xp, mut n_xn, mut n_up, mut n_un) = (0, 0, 0, 0, 0);
    for t in &tiles_drawn {
        match (t.kind, t.neg) {
            (Kind::Sq, _) => n_sq += 1,
            (Kind::X, false) => n_xp += 1,
            (Kind::X, true) => n_xn += 1,
            (Kind::U, false) => n_up += 1,
            (Kind::U, true) => n_un += 1,
        }
    }
    let zero_pairs = match factors {
        Some((p, q)) if p * q < 0 => p.abs().min(q.abs()),
        _ => 0,
    };
    let expanded = poly_text(b, c0);
    let out = s.batch("algebra_tiles", |s| {
        let mut mk = Maker { ids: vec![], caller: "algebra_tiles" };
        let (mut ns, mut nx, mut nu) = (0, 0, 0);
        let mut t = t0;
        let mut names = vec![];
        for (i, tl) in tiles_drawn.iter().enumerate() {
            let id = match tl.kind {
                Kind::Sq => {
                    ns += 1;
                    format!("{base}_s")
                }
                Kind::X => {
                    nx += 1;
                    format!("{base}_x{nx}")
                }
                Kind::U => {
                    nu += 1;
                    format!("{base}_u{nu}")
                }
            };
            let at = if animate || factors.is_none() { pile[i] } else { tl.to };
            mk.make(s, "shape_rect", id.clone(), json!({"at": at, "width": tl.w, "height": tl.h, "anchor": "center", "style": tile_style(tl.kind, tl.neg)}))?;
            mk.anim(s, "anim_fade_in", &id, t + 0.06 * i as f64, 0.4)?;
            names.push(id);
        }
        debug_assert!(ns == 1);
        t += 0.06 * tiles_drawn.len() as f64 + 0.6;
        // the tray caption
        let cap = count_text(1, b, c0);
        let (cap_at, cap_al) = match factors {
            Some(_) => ([bx + bw / 2.0, by + bh + 100.0], "center"),
            None => ([r[0], pile.iter().zip(&tiles_drawn).map(|(c, tl)| c[1] + tl.h / 2.0).fold(r[1], f64::max) + 36.0], "left"),
        };
        mk.make(s, "text_add", format!("{base}_count_t"), json!({"text": cap, "at": cap_at, "size": 24, "align": cap_al, "style": {"color": "muted"}}))?;
        mk.anim(s, "anim_fade_in", &format!("{base}_count_t"), t0 + 0.3, 0.5)?;
        match factors {
            Some((p, q)) => {
                if animate {
                    t += 0.4;
                    for (i, tl) in tiles_drawn.iter().enumerate() {
                        mk.mv(s, &names[i], tl.to, t + 0.07 * i as f64, 1.1)?;
                    }
                    t += 0.07 * tiles_drawn.len() as f64 + 1.3;
                }
                braces(&mut mk, s, &base, bx, by, bw, bh, &side_text(p), &side_text(q), t)?;
                let ft = format!("{} = {}", expanded, factored_text(p, q));
                mk.make(s, "text_add", format!("{base}_eq"), json!({"text": format!("${}$", ft.replace(' ', "")), "at": [bx + bw / 2.0, by + bh + 52.0], "size": 34, "style": {"color": "accent"}}))?;
                mk.anim(s, "anim_fade_in", &format!("{base}_eq"), t + 0.6, 0.6)?;
                if zero_pairs > 0 {
                    mk.make(s, "text_add", format!("{base}_zp_t"), json!({"text": format!("{zero_pairs} zero pair(s) of +x and -x tiles added"), "at": [bx + bw / 2.0, by + bh + 136.0], "size": 22, "style": {"color": "muted"}}))?;
                    mk.anim(s, "anim_fade_in", &format!("{base}_zp_t"), t + 0.9, 0.5)?;
                }
                t += 1.4;
            }
            None => {
                let msg = format!("${}$ cannot be arranged into a rectangle: no integer factors (b² - 4c = {})", poly_text(b, c0), b * b - 4 * c0);
                mk.make(s, "text_add", format!("{base}_eq"), json!({"text": msg, "at": [r[0] + pw + gap, r[1] + r[3] / 2.0], "size": 28, "align": "left", "style": {"color": "bad"}}))?;
                mk.anim(s, "anim_fade_in", &format!("{base}_eq"), t, 0.6)?;
                t += 0.8;
            }
        }
        let data = json!({
            "mode": "factor",
            "expanded": expanded,
            "factors": factors.map(|(p, q)| json!([p, q])).unwrap_or(Value::Null),
            "factored": factors.map(|(p, q)| factored_text(p, q)),
            "tiles": {"x2": 1, "x": b, "units": c0},
            "pile": {"x2": n_sq, "x_positive": n_xp, "x_negative": n_xn, "unit_positive": n_up, "unit_negative": n_un},
            "zero_pairs": zero_pairs,
            "discriminant": b * b - 4 * c0,
            "unit_px": u,
            "start": t0,
            "end": t + 0.3,
        });
        let summary = match factors {
            Some((p, q)) => format!("{expanded} = {}", factored_text(p, q)),
            None => format!("{expanded} (no integer factors)"),
        };
        finish(s, mk, &com, &base, summary, data)
    })?;
    let mut out = out;
    out.warnings.extend(warns);
    Ok(out)
}

// ---------------------------------------------------------------- multiply

fn multiply(s: &mut Session, a: AlgebraTilesArgs) -> Result<Outcome> {
    for bad in [("b", a.b.is_some()), ("c", a.c.is_some()), ("animate", a.animate.is_some())] {
        if bad.1 {
            return Err(ToolError(format!("`{}` is only for mode \"factor\"", bad.0)));
        }
    }
    let (p, q) = (a.p.ok_or("multiply needs `p` ((x + p)(x + q))")?, a.q.ok_or("multiply needs `q` ((x + p)(x + q))")?);
    if p.abs() > 12 || q.abs() > 12 {
        return Err("|p| and |q| must be at most 12".into());
    }
    let xv = a.x_value.unwrap_or(1.0);
    if !xv.is_finite() {
        return Err("x_value must be finite".into());
    }
    let r = a.rect.unwrap_or([40.0, 130.0, 1200.0, 540.0]);
    check_rect(r)?;
    let com = a.common();
    let base = want_id(s, &com, "tiles")?;
    let t0 = t_begin(s, &a);
    let u = 70.0f64.min((r[2] - 200.0) / (X_LEN + p.abs() as f64)).min((r[3] - 190.0) / (X_LEN + q.abs() as f64));
    let xl = X_LEN * u;
    let (bw, bh) = (xl + p.abs() as f64 * u, xl + q.abs() as f64 * u);
    let bx = r[0] + (r[2] - bw) / 2.0 + 40.0;
    let by = r[1] + 80.0 + (r[3] - 190.0 - bh) / 2.0;
    let pf = p as f64;
    let qf = q as f64;
    // (id suffix, label text for data, display text, col, row, w, h, area at x, neg)
    struct Cell {
        k: usize,
        label: &'static str,
        text: String,
        rect: [f64; 4],
        area: f64,
        neg: bool,
        col: &'static str,
    }
    let mut cells = vec![
        Cell { k: 1, label: "x^2", text: "$x^2$".into(), rect: [bx, by, xl, xl], area: xv * xv, neg: false, col: "a" },
        Cell { k: 2, label: "px", text: format!("${}x$", p), rect: [bx + xl, by, p.abs() as f64 * u, xl], area: pf * xv, neg: p < 0, col: "good" },
        Cell { k: 3, label: "qx", text: format!("${}x$", q), rect: [bx, by + xl, xl, q.abs() as f64 * u], area: qf * xv, neg: q < 0, col: "good" },
        Cell { k: 4, label: "pq", text: format!("${}$", p * q), rect: [bx + xl, by + xl, p.abs() as f64 * u, q.abs() as f64 * u], area: pf * qf, neg: p * q < 0, col: "accent" },
    ];
    cells.retain(|c| c.rect[2] > 0.0 && c.rect[3] > 0.0);
    let expanded = poly_text(p + q, p * q);
    let factored = factored_text(p, q);
    let out = s.batch("algebra_tiles", |s| {
        let mut mk = Maker { ids: vec![], caller: "algebra_tiles" };
        let mut t = t0;
        for cell in &cells {
            let id = format!("{base}_c{}", cell.k);
            let st = if cell.neg { json!({"color": "bad", "fill": "bad", "fill_opacity": 0.45, "width": 3, "dash": "dashed"}) } else { json!({"color": cell.col, "fill": cell.col, "fill_opacity": 0.55, "width": 3}) };
            mk.make(s, "shape_rect", id.clone(), json!({"at": [cell.rect[0], cell.rect[1]], "width": cell.rect[2], "height": cell.rect[3], "anchor": "vertex:0", "style": st}))?;
            mk.anim(s, "anim_fade_in", &id, t, 0.6)?;
            let tid = format!("{id}_t");
            mk.make(s, "text_add", tid.clone(), json!({"text": cell.text, "at": [cell.rect[0] + cell.rect[2] / 2.0, cell.rect[1] + cell.rect[3] / 2.0], "size": 34, "style": {"color": "primary"}}))?;
            mk.anim(s, "anim_fade_in", &tid, t + 0.3, 0.5)?;
            t += 0.8;
        }
        // side labels per column and row
        let top_lbl = [("x", bx + xl / 2.0), (&*format!("{p}"), bx + xl + p.abs() as f64 * u / 2.0)];
        for (k, (txt, x)) in top_lbl.iter().enumerate() {
            if k == 1 && p == 0 {
                continue;
            }
            let id = format!("{base}_col{}_t", k + 1);
            mk.make(s, "text_add", id.clone(), json!({"text": txt, "at": [x, by - 28.0], "size": 30, "style": {"color": "primary"}}))?;
            mk.anim(s, "anim_fade_in", &id, t0, 0.5)?;
        }
        let left_lbl = [("x", by + xl / 2.0), (&*format!("{q}"), by + xl + q.abs() as f64 * u / 2.0)];
        for (k, (txt, y)) in left_lbl.iter().enumerate() {
            if k == 1 && q == 0 {
                continue;
            }
            let id = format!("{base}_row{}_t", k + 1);
            mk.make(s, "text_add", id.clone(), json!({"text": txt, "at": [bx - 24.0, y], "size": 30, "align": "right", "style": {"color": "primary"}}))?;
            mk.anim(s, "anim_fade_in", &id, t0, 0.5)?;
        }
        let eq = format!("$(x{}{})(x{}{})={}$", if p < 0 { "-" } else { "+" }, p.abs(), if q < 0 { "-" } else { "+" }, q.abs(), expanded.replace(' ', ""));
        let eq = if p == 0 || q == 0 { format!("${}={}$", factored, expanded) } else { eq };
        mk.make(s, "text_add", format!("{base}_eq"), json!({"text": eq, "at": [bx + bw / 2.0, by + bh + 56.0], "size": 34, "style": {"color": "accent"}}))?;
        mk.anim(s, "anim_fade_in", &format!("{base}_eq"), t, 0.6)?;
        t += 0.9;
        let order = ["x^2", "qx", "px", "pq"];
        let area_of = |label: &str| cells.iter().find(|c| c.label == label).map_or(0.0, |c| c.area);
        let mut area_json = vec![];
        for l in order {
            let (term, id) = match l {
                "x^2" => ("x^2".to_string(), format!("{base}_c1")),
                "px" => (format!("{p}x"), format!("{base}_c2")),
                "qx" => (format!("{q}x"), format!("{base}_c3")),
                _ => (format!("{}", p * q), format!("{base}_c4")),
            };
            area_json.push(json!({"label": l, "term": term, "id": id, "area": area_of(l)}));
        }
        let sum: f64 = area_json.iter().map(|c| c["area"].as_f64().unwrap_or(0.0)).sum();
        let data = json!({
            "mode": "multiply",
            "expanded": expanded,
            "factored": factored,
            "p": p, "q": q,
            "x_value": xv,
            "cells": area_json,
            "sum": sum,
            "product": (xv + pf) * (xv + qf),
            "start": t0,
            "end": t + 0.3,
        });
        finish(s, mk, &com, &base, format!("({}) x ({}) = {expanded}", side_text(p), side_text(q)), data)
    })?;
    Ok(out)
}
