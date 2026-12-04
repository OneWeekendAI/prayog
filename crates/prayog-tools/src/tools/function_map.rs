//! Tier 2 `function_map` (toolset graph): functions as mappings, in two modes. "composition" draws three columns of
//! ovals (X, Y = f(X), Z = g(Y)) with a dot per input value and arrows x -> f(x) -> g(f(x)), plus the composite
//! g(f(x)) simplified by the CAS. "inverse" plots y = f(x), the mirror line y = x (dashed), the reflection of the graph
//! in that line (the sampled points swapped, i.e. the inverse relation), a sample point (a, b) with its reflection
//! (b, a) joined by a segment perpendicular to the mirror, a horizontal-line test (`one_to_one`, strictly monotone on
//! the sampled domain) and numeric inverse samples; optionally a mapping diagram x -> f(x) -> back.
//! Built ONLY from tier-1 tools (`layout_axes`, `shape_polyline`, `shape_segment`, `shape_point`, `shape_ellipse`,
//! `shape_arrow`, `text_add`, `group_create`, `anim_draw`, `anim_fade_in`). The numerics are pure functions.
use super::build::*;
use super::cas::run_cas;
use super::conic::trace;
use super::graph_field::axes_of;
use super::legacy::CasArgs;
use super::linear::{style_json, want_id};
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::{call_nested, ToolDef};
use crate::scene::{action_span, arr};
use crate::session::Session;
use crate::tool;
use prayog_core::expr::Expr;
use serde_json::{json, Map, Value};

type P2 = [f64; 2];

// ---------------------------------------------------------------- pure numerics

fn clean(v: f64) -> f64 {
    let r = (v * 1e9).round() / 1e9;
    if r == 0.0 { 0.0 } else { r }
}

fn parse_fx(src: &str, what: &str) -> Result<Expr> {
    let e = Expr::parse(src).map_err(|m| ToolError(format!("{what} `{src}`: {m}")))?;
    let mut fv = Vec::new();
    e.free_vars(&mut fv);
    if let Some(o) = fv.iter().find(|v| v.as_str() != "x") {
        return Err(ToolError(format!("{what} `{src}` uses `{o}`; it must be an expression in x only")));
    }
    Ok(e)
}

fn ev(e: &Expr, x: f64) -> Option<f64> {
    e.eval(&[("x", x)]).ok().filter(|v| v.is_finite())
}

/// `g` with every free `x` replaced by `(f)`.
pub fn substitute_x(g: &str, f: &str) -> String {
    let cs: Vec<char> = g.chars().collect();
    let (mut out, mut i) = (String::new(), 0);
    while i < cs.len() {
        let c = cs[i];
        if c.is_alphabetic() || c == '_' {
            let st = i;
            while i < cs.len() && (cs[i].is_alphanumeric() || cs[i] == '_') {
                i += 1;
            }
            let w: String = cs[st..i].iter().collect();
            if w == "x" {
                out.push_str(&format!("({f})"));
            } else {
                out.push_str(&w);
            }
        } else if c.is_ascii_digit() || c == '.' {
            let st = i;
            while i < cs.len() && (cs[i].is_alphanumeric() || cs[i] == '.') {
                i += 1;
            }
            out.extend(cs[st..i].iter());
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

/// Strictly monotone on the sample points (the horizontal-line test on the sampled domain): `Some(true)` increasing,
/// `Some(false)` decreasing, `None` when it is not one-to-one there.
pub fn monotone(f: &dyn Fn(f64) -> Option<f64>, lo: f64, hi: f64, n: usize) -> Option<bool> {
    let ys: Vec<f64> = (0..=n).filter_map(|i| f(lo + (hi - lo) * i as f64 / n as f64)).collect();
    if ys.len() < 3 {
        return None;
    }
    let (mut up, mut down) = (true, true);
    for w in ys.windows(2) {
        up &= w[1] > w[0];
        down &= w[1] < w[0];
    }
    if up {
        Some(true)
    } else if down {
        Some(false)
    } else {
        None
    }
}

/// x in [lo, hi] with f(x) = y for a monotone f, by bisection.
pub fn invert(f: &dyn Fn(f64) -> Option<f64>, lo: f64, hi: f64, y: f64, increasing: bool) -> Option<f64> {
    let (mut a, mut b) = (lo, hi);
    for _ in 0..200 {
        let m = 0.5 * (a + b);
        let v = f(m)?;
        if (v < y) == increasing {
            a = m;
        } else {
            b = m;
        }
        if (b - a).abs() <= f64::EPSILON * m.abs().max(1.0) {
            break;
        }
    }
    Some(0.5 * (a + b))
}

fn nice_step(span: f64) -> f64 {
    let raw = span / 10.0;
    let p = 10f64.powf(raw.log10().floor());
    [1.0, 2.0, 5.0, 10.0].iter().map(|m| m * p).find(|s| *s >= raw).unwrap_or(10.0 * p)
}

fn n2(v: f64) -> String {
    n((v * 100.0).round() / 100.0)
}

// ---------------------------------------------------------------- args

shape_args!(
    FunctionMapArgs {
        /// "composition" (default) or "inverse".
        mode: Option<String>,
        /// The function f as an expression in x, e.g. "2*x+3".
        f: String,
        /// composition: the outer function g as an expression in x (g(f(x)) is drawn).
        g: Option<String>,
        /// composition: the input values x (1 to 8). inverse with `mapping`: the values drawn in the mapping diagram.
        values: Option<Vec<f64>>,
        /// Canvas rectangle [x, y, w, h] of the column diagram (composition default [90, 150, 1100, 400]; inverse
        /// mapping default the right part of the canvas [770, 170, 440, 400]).
        rect: Option<[f64; 4]>,
        /// inverse: existing axes to draw on. Omitted: own square axes `<id>_axes` are created.
        axes: Option<String>,
        /// inverse, own axes: [lo, hi] of both axes (default [-5, 5]).
        view: Option<[f64; 2]>,
        /// inverse, own axes: canvas rect (default a square on the left when `mapping`, else centred).
        axes_rect: Option<[f64; 4]>,
        /// inverse: the sampled domain [lo, hi] of f (default the axes' x range).
        domain: Option<[f64; 2]>,
        /// inverse: the sample point x = a; draws (a, f(a)) and its reflection (f(a), a).
        a: Option<f64>,
        /// inverse: also draw the mapping diagram x -> f(x) and back (f^-1) for `values` (default [a]).
        mapping: Option<bool>,
        /// inverse: write the legend (default true).
        legend: Option<bool>,
        /// Scene time the animation starts (default: after everything so far).
        begin: Option<f64>,
    }
);

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("function_map", "graph", 2, "Functions as mappings, by `mode`. \"composition\": f and g as expressions in x and a list of input `values`: three columns of ovals (X, Y = f(X), Z = g(Y)) with a dot per value and arrows x -> f(x) -> g(f(x)), the composite drawn as one long arrow; returns data {values:[{x, fx, gfx}], composite (g(f(x)) simplified by the CAS), composite_unsimplified}. \"inverse\": plots y = f(x) on existing `axes` (or creates its own square axes), the dashed mirror line y = x, the reflection of the graph in y = x (the inverse, the sampled points swapped), and for `a` the point (a, f(a)) with its reflection (f(a), a) joined by a segment perpendicular to the mirror; `mapping: true` adds the arrow diagram x -> f(x) -> back for `values`. Returns data {one_to_one (horizontal-line test: f strictly monotone on the sampled `domain`), increasing, point:{a, b, reflected}, inverse_samples:[{y, x}] with f(x) = y (only when one-to-one), mapping:[{x, fx}]}. Ids: <id>_f, <id>_inv (<id>_inv1 / 2 for pieces), <id>_mirror, <id>_p, <id>_q, <id>_link, <id>_mid, <id>_axes (own axes), <id>_o1..3 / <id>_d<k>_<j> / <id>_a<k> / <id>_composite (diagrams); the whole drawing is group <id>.", FunctionMapArgs, r#"{"mode":"composition","f":"2*x+3","g":"x^2","values":[1,2]}"#, function_map)]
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

fn pj(p: P2) -> Value {
    json!([clean(p[0]), clean(p[1])])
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

fn same(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0)
}

/// The unique values of each column (first-appearance order) and, per input row, the index in each column.
fn columns(rows: &[Vec<f64>]) -> (Vec<Vec<f64>>, Vec<Vec<usize>>) {
    let ncol = rows.first().map_or(0, Vec::len);
    let mut uniq: Vec<Vec<f64>> = vec![vec![]; ncol];
    let mut idx: Vec<Vec<usize>> = vec![vec![]; rows.len()];
    for (ri, row) in rows.iter().enumerate() {
        for (ci, v) in row.iter().enumerate() {
            let k = match uniq[ci].iter().position(|u| same(*u, *v)) {
                Some(k) => k,
                None => {
                    uniq[ci].push(*v);
                    uniq[ci].len() - 1
                }
            };
            idx[ri].push(k);
        }
    }
    (uniq, idx)
}

struct Diagram {
    /// dot centres per column, per unique value
    dots: Vec<Vec<P2>>,
}

/// Ovals with titles, dots and value labels in canvas space. Returns the dot positions.
#[allow(clippy::too_many_arguments)]
fn draw_columns(mk: &mut Maker, s: &mut Session, base: &str, r: [f64; 4], titles: &[String], uniq: &[Vec<f64>], colours: &[&str], t0: f64) -> Result<Diagram> {
    let nc = uniq.len();
    let slot = r[2] / nc as f64;
    let rx = slot * (if nc == 2 { 0.3 } else { 0.34 });
    let mut dots = vec![];
    for (ci, vals) in uniq.iter().enumerate() {
        let cx = r[0] + slot * (ci as f64 + 0.5);
        let col = colours[ci % colours.len()];
        let oid = format!("{base}_o{}", ci + 1);
        mk.make(s, "shape_ellipse", oid.clone(), json!({"center": [cx, r[1] + r[3] / 2.0], "rx": rx, "ry": r[3] / 2.0, "style": {"color": col, "width": 3, "fill": col, "fill_opacity": 0.08}}))?;
        mk.anim(s, "anim_draw", &oid, t0 + 0.5 * ci as f64, 0.8)?;
        let tid = format!("{base}_o{}_t", ci + 1);
        mk.make(s, "text_add", tid.clone(), json!({"text": titles[ci], "at": [cx, r[1] - 26.0], "size": 30, "style": {"color": col}}))?;
        mk.anim(s, "anim_fade_in", &tid, t0 + 0.5 * ci as f64, 0.6)?;
        let m = vals.len();
        let mut col_dots = vec![];
        for (k, v) in vals.iter().enumerate() {
            let y = r[1] + r[3] * (k as f64 + 0.5) / m as f64;
            let did = format!("{base}_d{}_{}", ci + 1, k + 1);
            mk.make(s, "shape_point", did.clone(), json!({"at": [cx, y], "radius": 7, "style": {"color": col}}))?;
            mk.anim(s, "anim_fade_in", &did, t0 + 0.5 * ci as f64 + 0.3, 0.4)?;
            let lid = format!("{did}_t");
            mk.make(s, "text_add", lid.clone(), json!({"text": n2(*v), "at": [cx, y - 28.0], "size": 26, "style": {"color": col}}))?;
            mk.anim(s, "anim_fade_in", &lid, t0 + 0.5 * ci as f64 + 0.3, 0.4)?;
            col_dots.push([cx, y]);
        }
        dots.push(col_dots);
    }
    Ok(Diagram { dots })
}

fn shorten(a: P2, b: P2, by: f64) -> (P2, P2) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l = dx.hypot(dy).max(1e-9);
    let (ux, uy) = (dx / l, dy / l);
    ([a[0] + ux * by, a[1] + uy * by], [b[0] - ux * by, b[1] - uy * by])
}

// ---------------------------------------------------------------- entry

fn function_map(s: &mut Session, a: FunctionMapArgs) -> Result<Outcome> {
    if let Some(t) = a.begin.filter(|t| !(t.is_finite() && *t >= 0.0)) {
        return Err(ToolError(format!("begin {t} must be a time >= 0")));
    }
    match a.mode.as_deref().unwrap_or("composition") {
        "composition" => composition(s, a),
        "inverse" => inverse(s, a),
        m => Err(ToolError(format!("unknown mode `{m}` (composition or inverse)"))),
    }
}

fn t_begin(s: &Session, a: &FunctionMapArgs) -> f64 {
    a.begin.unwrap_or_else(|| (timeline_end_of(s.scene()) * 100.0).round() / 100.0)
}

fn check_rect(r: [f64; 4]) -> Result<()> {
    if r.iter().all(|v| v.is_finite()) && r[2] > 50.0 && r[3] > 50.0 {
        Ok(())
    } else {
        Err(ToolError(format!("rect {r:?} must be [x, y, w, h] with w, h > 50")))
    }
}

// ---------------------------------------------------------------- composition

fn composition(s: &mut Session, a: FunctionMapArgs) -> Result<Outcome> {
    for bad in [("axes", a.axes.is_some()), ("view", a.view.is_some()), ("axes_rect", a.axes_rect.is_some()), ("domain", a.domain.is_some()), ("a", a.a.is_some()), ("mapping", a.mapping.is_some()), ("legend", a.legend.is_some())] {
        if bad.1 {
            return Err(ToolError(format!("`{}` is only for mode \"inverse\"", bad.0)));
        }
    }
    let gsrc = a.g.clone().ok_or("composition needs `g` (the outer function)")?;
    let values = a.values.clone().ok_or("composition needs `values` (the inputs x)")?;
    if values.is_empty() || values.len() > 8 || values.iter().any(|v| !v.is_finite()) {
        return Err("`values` must be 1 to 8 finite numbers".into());
    }
    let (fe, ge) = (parse_fx(&a.f, "f")?, parse_fx(&gsrc, "g")?);
    let mut rows = vec![];
    let mut vals_json = vec![];
    for x in &values {
        let fx = ev(&fe, *x).ok_or_else(|| ToolError(format!("f is undefined at x = {}", n(*x))))?;
        let gfx = ev(&ge, fx).ok_or_else(|| ToolError(format!("g is undefined at f(x) = {} (x = {})", n(fx), n(*x))))?;
        vals_json.push(json!({"x": clean(*x), "fx": clean(fx), "gfx": clean(gfx)}));
        rows.push(vec![*x, fx, gfx]);
    }
    let comp_src = substitute_x(&gsrc, &a.f);
    let composite = run_cas(&CasArgs { op: "simplify".into(), expr: comp_src.clone(), var: None, other: None, vars: None, lo: None, hi: None }).map(|o| o.text).unwrap_or_else(|_| comp_src.clone());
    let r = a.rect.unwrap_or([90.0, 150.0, 1100.0, 400.0]);
    check_rect(r)?;
    let c = a.common();
    let base = want_id(s, &c, "fmap")?;
    let t0 = t_begin(s, &a);
    let (uniq, idx) = columns(&rows);
    let titles = ["X".to_string(), "Y".to_string(), "Z".to_string()];
    let out = s.batch("function_map", |s| {
        let mut mk = Maker { ids: vec![], caller: "function_map" };
        let dg = draw_columns(&mut mk, s, &base, r, &titles, &uniq, &["a", "c", "good"], t0)?;
        let mut t = t0 + 1.8;
        let mut seen: Vec<(usize, usize, usize)> = vec![];
        for (ri, row_idx) in idx.iter().enumerate() {
            for col in 0..2 {
                let key = (col, row_idx[col], row_idx[col + 1]);
                if seen.contains(&key) {
                    continue;
                }
                seen.push(key);
                let (p, q) = shorten(dg.dots[col][row_idx[col]], dg.dots[col + 1][row_idx[col + 1]], 12.0);
                let id = format!("{base}_a{}_{}", col + 1, ri + 1);
                mk.make(s, "shape_arrow", id.clone(), json!({"from": p, "to": q, "style": {"color": if col == 0 { "a" } else { "good" }, "width": 3}}))?;
                mk.anim(s, "anim_draw", &id, t + 0.4 * ri as f64 + 0.4 * (values.len() * col) as f64 + 0.3 * col as f64, 0.5)?;
            }
        }
        t += 0.8 * values.len() as f64 + 1.2;
        // function names between the columns
        let slot = r[2] / 3.0;
        for (k, (nm, col)) in [(format!("f(x) = {}", a.f), "a"), (format!("g(x) = {gsrc}"), "good")].into_iter().enumerate() {
            let id = format!("{base}_fn{}", k + 1);
            mk.make(s, "text_add", id.clone(), json!({"text": nm, "at": [r[0] + slot * (k as f64 + 1.0), r[1] + r[3] + 22.0], "size": 26, "style": {"color": col}}))?;
            mk.anim(s, "anim_fade_in", &id, t0 + 1.2 + 0.9 * k as f64, 0.5)?;
        }
        // the composite as one long arrow below
        let yb = r[1] + r[3] + 76.0;
        let (p, q) = ([r[0] + slot * 0.5, yb], [r[0] + slot * 2.5, yb]);
        mk.make(s, "shape_arrow", format!("{base}_composite"), json!({"from": p, "to": q, "style": {"color": "accent", "width": 3.5}}))?;
        mk.anim(s, "anim_draw", &format!("{base}_composite"), t, 0.8)?;
        mk.make(s, "text_add", format!("{base}_composite_t"), json!({"text": format!("g(f(x)) = {composite}"), "at": [r[0] + slot * 1.5, yb + 34.0], "size": 30, "style": {"color": "accent"}}))?;
        mk.anim(s, "anim_fade_in", &format!("{base}_composite_t"), t + 0.4, 0.6)?;
        let data = json!({"mode": "composition", "values": vals_json, "composite": composite, "composite_unsimplified": comp_src, "start": t0, "end": t + 1.2});
        finish(s, mk, &c, &base, format!("composition g(f(x)) for {} values", values.len()), data)
    })?;
    Ok(out)
}

// ---------------------------------------------------------------- inverse

fn inverse(s: &mut Session, a: FunctionMapArgs) -> Result<Outcome> {
    if a.g.is_some() {
        return Err("`g` is only for mode \"composition\"".into());
    }
    let fe = parse_fx(&a.f, "f")?;
    let c = a.common();
    let base = want_id(s, &c, "fmap")?;
    let own = a.axes.is_none();
    let mapping = a.mapping == Some(true);
    if !own && (a.view.is_some() || a.axes_rect.is_some()) {
        return Err("`view` and `axes_rect` are for own axes; with `axes` the axes decide".into());
    }
    let axes_id = a.axes.clone().unwrap_or_else(|| format!("{base}_axes"));
    let view = a.view.unwrap_or([-5.0, 5.0]);
    if !(view[0].is_finite() && view[1].is_finite() && view[0] < view[1]) {
        return Err("view must be [lo, hi] with lo < hi".into());
    }
    let (xr, yr) = if own { (view, view) } else { axes_of(s.doc(), &axes_id)? };
    let dom = a.domain.unwrap_or(xr);
    if !(dom[0].is_finite() && dom[1].is_finite() && dom[0] < dom[1]) {
        return Err("domain must be [lo, hi] with lo < hi".into());
    }
    let fx = |x: f64| ev(&fe, x);
    let mono = monotone(&fx, dom[0], dom[1], 800);
    let one_to_one = mono.is_some();
    let mut warns = vec![];
    // the sample point
    let pt = match a.a {
        Some(av) => {
            let b = fx(av).ok_or_else(|| ToolError(format!("f is undefined at a = {}", n(av))))?;
            Some((av, b))
        }
        None => None,
    };
    let inside = |p: P2| p[0] >= xr[0] && p[0] <= xr[1] && p[1] >= yr[0] && p[1] <= yr[1];
    let pt_ok = pt.is_some_and(|(p, q)| inside([p, q]) && inside([q, p]));
    if pt.is_some() && !pt_ok {
        warns.push("the sample point or its reflection lies outside the axes range; it is not drawn".to_string());
    }
    // inverse samples
    let mut inv_samples = vec![];
    if let Some(inc) = mono {
        let (y0, y1) = (fx(dom[0]).unwrap_or(0.0), fx(dom[1]).unwrap_or(0.0));
        let (ylo, yhi) = if inc { (y0, y1) } else { (y1, y0) };
        for k in 0..9 {
            let y = ylo + (yhi - ylo) * k as f64 / 8.0;
            if let Some(x) = invert(&fx, dom[0], dom[1], y, inc) {
                inv_samples.push(json!({"y": y, "x": x}));
            }
        }
    }
    // mapping diagram values
    let map_vals: Vec<f64> = if mapping {
        let v = a.values.clone().or_else(|| pt.map(|(p, _)| vec![p])).ok_or("mapping needs `values` (or `a`)")?;
        if v.is_empty() || v.len() > 6 || v.iter().any(|x| !x.is_finite()) {
            return Err("`values` must be 1 to 6 finite numbers".into());
        }
        v
    } else {
        if a.values.is_some() {
            return Err("`values` is for composition, or for inverse with `mapping: true`".into());
        }
        vec![]
    };
    let mut map_rows = vec![];
    let mut map_json = vec![];
    for x in &map_vals {
        let y = fx(*x).ok_or_else(|| ToolError(format!("f is undefined at x = {}", n(*x))))?;
        map_rows.push(vec![*x, y]);
        map_json.push(json!({"x": clean(*x), "fx": clean(y)}));
    }
    let user = style_json(&a.style);
    let t0 = t_begin(s, &a);
    let axes_rect = a.axes_rect.unwrap_or(if mapping { [70.0, 130.0, 560.0, 560.0] } else { [360.0, 110.0, 560.0, 560.0] });
    check_rect(axes_rect)?;
    let out = s.batch("function_map", |s| {
        let mut mk = Maker { ids: vec![], caller: "function_map" };
        let mut created_axes = false;
        if own {
            let st = nice_step(view[1] - view[0]);
            call_nested(s, "function_map", "layout_axes", json!({"id": axes_id, "x_range": [view[0], view[1], st], "y_range": [view[0], view[1], st], "rect": axes_rect, "reveal": true}))?;
            created_axes = true;
        }
        let rc: [f64; 4] = crate::scene::find_object(s.scene(), &axes_id)
            .and_then(|o| o.get("rect"))
            .and_then(Value::as_array)
            .and_then(|r| if r.len() == 4 { Some([r[0].as_f64()?, r[1].as_f64()?, r[2].as_f64()?, r[3].as_f64()?]) } else { None })
            .ok_or("the axes have no rect")?;
        let (xs, ys) = (xr[1] - xr[0], yr[1] - yr[0]);
        let aspect = (rc[2] / xs) / (rc[3] / ys);
        if (aspect - 1.0).abs() > 0.03 {
            warns.push(format!("the axes are not equal-scaled (x unit / y unit = {aspect:.2}), so the reflection will not look like a mirror image; use equal ranges on a square rect"));
        }
        let mut t = t0 + if created_axes { 0.8 } else { 0.0 };
        // the mirror line y = x
        let (lo, hi) = (xr[0].max(yr[0]), xr[1].min(yr[1]));
        if lo < hi {
            let id = format!("{base}_mirror");
            mk.make(s, "shape_segment", id.clone(), json!({"from": [lo, lo], "to": [hi, hi], "space": axes_id, "style": {"color": "muted", "width": 2.5, "dash": "dashed"}}))?;
            mk.anim(s, "anim_draw", &id, t, 0.8)?;
        }
        // y = f(x)
        let mut st = Map::new();
        st.insert("color".into(), user.get("color").cloned().unwrap_or(json!("a")));
        st.insert("width".into(), user.get("width").cloned().unwrap_or(json!(4)));
        let pieces = trace(&|x| fx(x).map_or([f64::NAN; 2], |y| [x, y]), dom[0], dom[1], 800, xr, yr);
        let np = pieces.len();
        if np == 0 {
            return Err(ToolError("f does not pass through the axes range on the domain".into()));
        }
        for (k, pc) in pieces.iter().enumerate() {
            let id = if np == 1 { format!("{base}_f") } else { format!("{base}_f{}", k + 1) };
            mk.make(s, "shape_polyline", id.clone(), json!({"points": pc.iter().map(|p| pj(*p)).collect::<Vec<_>>(), "space": axes_id, "style": st}))?;
            mk.anim(s, "anim_draw", &id, t + 0.4, 1.2)?;
        }
        t += 1.8;
        // the reflection: sampled points swapped
        let mut st2 = st.clone();
        st2.insert("color".into(), json!("c"));
        let rp = trace(&|x| fx(x).map_or([f64::NAN; 2], |y| [y, x]), dom[0], dom[1], 800, xr, yr);
        let nr = rp.len();
        for (k, pc) in rp.iter().enumerate() {
            let id = if nr == 1 { format!("{base}_inv") } else { format!("{base}_inv{}", k + 1) };
            mk.make(s, "shape_polyline", id.clone(), json!({"points": pc.iter().map(|p| pj(*p)).collect::<Vec<_>>(), "space": axes_id, "style": st2}))?;
            mk.anim(s, "anim_draw", &id, t, 1.4)?;
        }
        t += 1.6;
        // the sample point and its reflection
        if let (Some((pa, pb)), true) = (pt, pt_ok) {
            let seg = format!("{base}_link");
            mk.make(s, "shape_segment", seg.clone(), json!({"from": [pa, pb], "to": [pb, pa], "space": axes_id, "style": {"color": "accent", "width": 2.5, "dash": "dotted"}}))?;
            mk.anim(s, "anim_draw", &seg, t, 0.8)?;
            if (pa - pb).abs() > 1e-9 {
                let mid = format!("{base}_mid");
                mk.make(s, "shape_point", mid.clone(), json!({"at": [(pa + pb) / 2.0, (pa + pb) / 2.0], "space": axes_id, "radius": 4, "style": {"color": "muted"}}))?;
                mk.anim(s, "anim_fade_in", &mid, t + 0.5, 0.3)?;
            }
            for (id, p, col, lab) in [("p", [pa, pb], "a", format!("({}, {})", n2(pa), n2(pb))), ("q", [pb, pa], "c", format!("({}, {})", n2(pb), n2(pa)))] {
                let pid = format!("{base}_{id}");
                mk.make(s, "shape_point", pid.clone(), json!({"at": pj(p), "space": axes_id, "radius": 8, "style": {"color": col}}))?;
                mk.anim(s, "anim_fade_in", &pid, t + 0.3, 0.4)?;
                // above the mirror: up and to the right of the point; below it: under the point (clear of the segment and curves)
                let (at, al) = if p[1] >= p[0] { ([p[0] + 0.025 * xs, p[1] + 0.03 * ys], "left") } else { ([p[0], p[1] - 0.07 * ys], "center") };
                let lid = format!("{pid}_t");
                mk.make(s, "text_add", lid.clone(), json!({"text": lab, "at": at, "space": axes_id, "size": 26, "align": al, "style": {"color": col}}))?;
                mk.anim(s, "anim_fade_in", &lid, t + 0.3, 0.4)?;
            }
            t += 1.0;
        }
        if a.legend != Some(false) {
            let items = [(format!("y = {}", a.f), "a"), ("y = f⁻¹(x)".to_string(), "c"), ("y = x".to_string(), "muted")];
            for (k, (txt, col)) in items.iter().enumerate() {
                let id = format!("{base}_leg{}", k + 1);
                mk.make(s, "text_add", id.clone(), json!({"text": txt, "at": [xr[0] + xs * 0.03, yr[1] - ys * (0.05 + 0.06 * k as f64)], "space": axes_id, "size": 24, "align": "left", "style": {"color": col}}))?;
                mk.anim(s, "anim_fade_in", &id, t0 + 0.5 + 0.2 * k as f64, 0.4)?;
            }
        }
        // the mapping diagram x -> f(x) -> back
        if mapping {
            let r = a.rect.unwrap_or([770.0, 190.0, 440.0, 380.0]);
            check_rect(r)?;
            let (uniq, idx) = columns(&map_rows);
            let titles = ["X".to_string(), "Y".to_string()];
            let tm = t0 + 0.3;
            let dg = draw_columns(&mut mk, s, &format!("{base}_m"), r, &titles, &uniq, &["a", "c"], tm)?;
            let mut tt = t + 0.2;
            let mut seen = vec![];
            for (ri, ix) in idx.iter().enumerate() {
                if seen.contains(&(ix[0], ix[1])) {
                    continue;
                }
                seen.push((ix[0], ix[1]));
                let (p, q) = shorten(dg.dots[0][ix[0]], dg.dots[1][ix[1]], 12.0);
                let off = 9.0;
                let id = format!("{base}_ma{}", ri + 1);
                mk.make(s, "shape_arrow", id.clone(), json!({"from": [p[0], p[1] - off], "to": [q[0], q[1] - off], "style": {"color": "a", "width": 3}}))?;
                mk.anim(s, "anim_draw", &id, tt, 0.6)?;
                let bid = format!("{base}_mb{}", ri + 1);
                mk.make(s, "shape_arrow", bid.clone(), json!({"from": [q[0], q[1] + off], "to": [p[0], p[1] + off], "style": {"color": "c", "width": 3, "dash": "dashed"}}))?;
                mk.anim(s, "anim_draw", &bid, tt + 0.6, 0.6)?;
                tt += 1.2;
            }
            let slot = r[2] / 2.0;
            for (k, (txt, col)) in [("f", "a"), ("f⁻¹ (back)", "c")].iter().enumerate() {
                let id = format!("{base}_mfn{}", k + 1);
                mk.make(s, "text_add", id.clone(), json!({"text": txt, "at": [r[0] + slot, r[1] + r[3] + 30.0 + 34.0 * k as f64], "size": 26, "style": {"color": col}}))?;
                mk.anim(s, "anim_fade_in", &id, tm + 1.4 + 0.6 * k as f64, 0.5)?;
            }
            t = tt + 0.4;
        }
        let summary = format!("y = {} with its reflection in y = x ({})", a.f, if one_to_one { "one-to-one" } else { "not one-to-one" });
        let data = json!({
            "mode": "inverse",
            "domain": dom,
            "one_to_one": one_to_one,
            "increasing": mono,
            "point": pt.map(|(p, q)| json!({"a": clean(p), "b": clean(q), "reflected": [clean(q), clean(p)]})),
            "inverse_samples": inv_samples,
            "mapping": map_json,
            "axes": axes_id,
            "start": t0,
            "end": t + 0.5,
        });
        finish(s, mk, &c, &base, summary, data)
    })?;
    let mut out = out;
    out.warnings.extend(warns);
    Ok(out)
}
