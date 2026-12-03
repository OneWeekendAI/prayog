//! Tier 2 `argand` (toolset graph): complex numbers on existing axes (the Argand plane), in three modes. "points" plots
//! complex numbers with labels, optional vectors and modulus / argument marks, "multiply" shows a * b as a rotation by
//! arg b and a scaling by |b| of the vector a, and "roots" draws the n-th roots of a complex number on a circle with
//! their regular polygon. Built ONLY by calling tier-1 tools (`shape_point`, `shape_vector`, `shape_segment`,
//! `shape_arc`, `shape_circle`, `shape_polygon`, `text_add`, `group_create`, `anim_draw`, `anim_fade_in`,
//! `anim_rotate`, `anim_scale`). The numerics are pure functions so other tools can reuse them.
use super::build::*;
use super::graph_field::axes_of;
use super::linear::{style_json, want_id};
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::{call_nested, ToolDef};
use crate::scene::{action_span, arr, find_object};
use crate::session::Session;
use crate::tool;
use serde_json::{json, Map, Value};
use std::f64::consts::{PI, TAU};

// ---------------------------------------------------------------- pure numerics

/// Rounds away floating-point noise (1e-12) and turns -0.0 into 0.0.
pub fn clean(v: f64) -> f64 {
    let r = (v * 1e12).round() / 1e12;
    if r == 0.0 { 0.0 } else { r }
}

/// Parses "3+4i", "-2i", "i", "1.5-2.5i", "4", "3 + 4i" (also "j" for i and a unicode minus).
pub fn parse_complex_str(src: &str) -> Result<(f64, f64)> {
    let bad = || ToolError(format!("`{src}` is not a complex number (write e.g. \"3+4i\", \"-2i\", \"1.5-i\" or \"4\")"));
    let t: String = src.chars().filter(|c| !c.is_whitespace()).map(|c| if c == '\u{2212}' { '-' } else { c }).collect();
    if t.is_empty() {
        return Err(bad());
    }
    // split into signed terms; a sign right after an exponent marker belongs to the number
    let cs: Vec<char> = t.chars().collect();
    let mut terms: Vec<String> = vec![];
    let mut cur = String::new();
    for (i, &c) in cs.iter().enumerate() {
        let exp_sign = i >= 2 && (cs[i - 1] == 'e' || cs[i - 1] == 'E') && cs[i - 2].is_ascii_digit();
        if (c == '+' || c == '-') && i > 0 && !exp_sign {
            terms.push(std::mem::take(&mut cur));
        }
        cur.push(c);
    }
    terms.push(cur);
    let (mut re, mut im) = (None::<f64>, None::<f64>);
    for term in terms {
        if let Some(body) = term.strip_suffix(['i', 'j']) {
            let k = match body {
                "" | "+" => 1.0,
                "-" => -1.0,
                b => b.parse::<f64>().map_err(|_| bad())?,
            };
            if im.replace(k).is_some() || !k.is_finite() {
                return Err(bad());
            }
        } else {
            let v = term.parse::<f64>().map_err(|_| bad())?;
            if re.replace(v).is_some() || !v.is_finite() {
                return Err(bad());
            }
        }
    }
    Ok((re.unwrap_or(0.0), im.unwrap_or(0.0)))
}

/// A complex number given as `[re, im]`, a bare real number, or a string such as "3+4i".
pub fn parse_complex(v: &Value) -> Result<(f64, f64)> {
    match v {
        Value::String(s) => parse_complex_str(s),
        Value::Number(x) => Ok((x.as_f64().filter(|f| f.is_finite()).ok_or("complex number is not finite")?, 0.0)),
        Value::Array(p) if p.len() == 2 => match (p[0].as_f64(), p[1].as_f64()) {
            (Some(a), Some(b)) if a.is_finite() && b.is_finite() => Ok((a, b)),
            _ => Err(ToolError(format!("{v} is not a [re, im] pair of finite numbers"))),
        },
        _ => Err(ToolError(format!("{v} is not a complex number (use [re, im] or a string like \"3+4i\")"))),
    }
}

/// (modulus, argument in (-pi, pi]); the argument of 0 is 0.
pub fn modulus_arg(re: f64, im: f64) -> (f64, f64) {
    let m = re.hypot(im);
    if m == 0.0 {
        return (0.0, 0.0);
    }
    // a tiny imaginary part of a negative real (-0.0 included) must not flip the argument to -pi
    let im = if im.abs() < 1e-14 * m { 0.0 } else { im };
    (m, im.atan2(re))
}

pub fn cmul(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}

/// Brings an angle into (-pi, pi].
pub fn wrap_angle(t: f64) -> f64 {
    let mut a = t % TAU;
    if a > PI + 1e-12 {
        a -= TAU;
    }
    if a <= -PI + 1e-12 {
        a += TAU;
    }
    a
}

/// The n roots of `of` in order k = 0..n-1 (the principal root first, then counter-clockwise).
pub fn nth_roots(of: (f64, f64), n: usize) -> Vec<(f64, f64)> {
    let (m, th) = modulus_arg(of.0, of.1);
    let r = m.powf(1.0 / n as f64);
    (0..n)
        .map(|k| {
            let t = (th + TAU * k as f64) / n as f64;
            (r * t.cos(), r * t.sin())
        })
        .collect()
}

/// An angle as a multiple of pi when it is a simple fraction ("pi/3" style with the glyph), else a decimal.
pub fn angle_text(t: f64) -> String {
    if t.abs() < 1e-9 {
        return "0".into();
    }
    for q in 1..=12i64 {
        let p = (t / PI * q as f64).round();
        if p != 0.0 && (t - p * PI / q as f64).abs() < 1e-9 {
            let p = p as i64;
            let sign = if p < 0 { "\u{2212}" } else { "" };
            let pa = p.abs();
            let top = if pa == 1 { "\u{3c0}".to_string() } else { format!("{pa}\u{3c0}") };
            return if q == 1 { format!("{sign}{top}") } else { format!("{sign}{top}/{q}") };
        }
    }
    n(t)
}

/// "3+4i", "3-4i", "4i", "-i", "2".
pub fn complex_text(re: f64, im: f64) -> String {
    let (re, im) = (clean(re), clean(im));
    let coef = |v: f64| if v.abs() == 1.0 { "i".to_string() } else { format!("{}i", n(v.abs())) };
    match (re == 0.0, im == 0.0) {
        (_, true) => n(re),
        (true, false) => format!("{}{}", if im < 0.0 { "\u{2212}" } else { "" }, coef(im)),
        (false, false) => format!("{}{}{}", n(re).replace('-', "\u{2212}"), if im < 0.0 { "\u{2212}" } else { "+" }, coef(im)),
    }
}

// ---------------------------------------------------------------- args

shape_args!(
    ArgandArgs {
        /// "points" | "multiply" | "roots".
        mode: String,
        /// The axes to draw on (made with layout_axes); x is the real axis, y the imaginary axis. Give the axes the
        /// same pixel scale in x and y so that rotations look like rotations.
        axes: String,
        /// points: complex numbers, each `[re, im]` or a string like "3+4i" (1..=40).
        points: Option<Vec<Value>>,
        /// points: also draw a vector from the origin to each point (default false).
        vectors: Option<bool>,
        /// points: mark the modulus and argument of each point (arc at the origin plus labels; default false).
        polar: Option<bool>,
        /// multiply: the first factor, `[re, im]` or "3+4i" (non-zero).
        a: Option<Value>,
        /// multiply: the second factor (non-zero).
        b: Option<Value>,
        /// roots: how many roots, 2..=16.
        n: Option<u32>,
        /// roots: the number whose n-th roots are drawn, `[re, im]` or "-8" (non-zero; default 1).
        of: Option<Value>,
        /// Seconds per revealed step (default 0.4 points / roots, 1.6 for the multiply rotation).
        step_time: Option<f64>,
        /// Scene time the animation starts (default: after everything so far).
        begin: Option<f64>,
    }
);

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("argand", "graph", 2, "Complex numbers on existing axes (real axis x, imaginary axis y), by `mode`. \"points\": `points` (each [re, im] or a string like \"3+4i\") as dots with labels; `vectors: true` adds arrows from the origin, `polar: true` adds a modulus label and an argument arc with its angle for each point. Returns data {points: [{re, im, modulus, arg}]} (arg in (-pi, pi]). \"multiply\": `a`, `b` complex: draws a, b and the product p = a*b; a copy of the vector a then rotates by arg b (the arc shows the angle) and scales by |b| onto p; when |b| = 1 the unit circle is drawn as reference. Returns data {product: [re, im], modulus, arg}. \"roots\": the `n` (2..16) n-th roots of `of` (complex, default 1) on the circle of radius |of|^(1/n), the regular polygon joining them, spokes from the origin and angle labels, revealed one by one. Returns data {roots: [[re, im], ...] sorted by argument, angles (matching, in (-pi, pi]), radius}. Ids: <id>_p<k> / <id>_t<k> / <id>_v<k> / <id>_arc<k> / <id>_m<k> / <id>_th<k> (points), <id>_a / <id>_b / <id>_p / <id>_w / <id>_arc / <id>_unit and *_t labels (multiply), <id>_circle / <id>_poly / <id>_s<k> / <id>_r<k> / <id>_l<k> (roots); the whole drawing is group <id>. Use axes with equal x and y pixel scale.", ArgandArgs, r#"{"mode":"roots","axes":"ax1","n":6}"#, argand)]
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

fn pj(x: f64, y: f64) -> Value {
    json!([x, y])
}

fn inside(v: f64, r: [f64; 2]) -> bool {
    let e = 1e-9 * (r[1] - r[0]).abs();
    v >= r[0] - e && v <= r[1] + e
}

/// Where a label for the point (x, y) goes: up and to the right of it, flipped to the left near the right edge.
fn label_pos(x: f64, y: f64, xr: [f64; 2], yr: [f64; 2]) -> (Value, &'static str) {
    let (dx, mut dy) = ((xr[1] - xr[0]) * 0.02, (yr[1] - yr[0]) * 0.05);
    if y < 0.0 {
        dy = -dy;
    }
    if x > xr[0] + (xr[1] - xr[0]) * 0.8 {
        (pj(x - dx, y + dy), "right")
    } else {
        (pj(x + dx, y + dy), "left")
    }
}

fn user_color(user: &Map<String, Value>, default: &str) -> Value {
    user.get("color").cloned().unwrap_or(json!(default))
}

fn deg_text(t: f64) -> String {
    format!("{}\u{b0}", n((t.to_degrees() * 10.0).round() / 10.0).replace('-', "\u{2212}"))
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

fn timeline_end_of(scene: &Value) -> f64 {
    arr(scene, "timeline").iter().map(|a| action_span(a).1).fold(0.0, f64::max)
}

/// y data units per x data unit that look equally long on screen (1 when the axes have the same pixel scale).
fn aspect(s: &Session, axes: &str, xr: [f64; 2], yr: [f64; 2]) -> f64 {
    let rect: Vec<f64> = find_object(s.scene(), axes).and_then(|o| o.get("rect")).and_then(Value::as_array).map(|r| r.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
    if rect.len() < 4 || rect[2] <= 0.0 || rect[3] <= 0.0 || xr[1] <= xr[0] || yr[1] <= yr[0] {
        return 1.0;
    }
    (rect[2] / (xr[1] - xr[0])) / (rect[3] / (yr[1] - yr[0]))
}

fn outside_warning(pts: &[(f64, f64)], xr: [f64; 2], yr: [f64; 2]) -> Option<String> {
    let k = pts.iter().filter(|p| !(inside(p.0, xr) && inside(p.1, yr))).count();
    (k > 0).then(|| format!("{k} point(s) lie outside the axes range and are cut off; widen x_range / y_range"))
}

// ---------------------------------------------------------------- entry

fn argand(s: &mut Session, a: ArgandArgs) -> Result<Outcome> {
    if !matches!(a.mode.as_str(), "points" | "multiply" | "roots") {
        return Err(ToolError(format!("unknown mode `{}` (points, multiply or roots)", a.mode)));
    }
    if a.step_time.is_some_and(|t| !(t.is_finite() && (0.02..=10.0).contains(&t))) {
        return Err("step_time must be between 0.02 and 10 seconds".into());
    }
    if let Some(t) = a.begin.filter(|t| !(t.is_finite() && *t >= 0.0)) {
        return Err(ToolError(format!("begin {t} must be a time >= 0")));
    }
    axes_of(s.doc(), &a.axes)?;
    match a.mode.as_str() {
        "points" => points(s, a),
        "multiply" => multiply(s, a),
        _ => roots(s, a),
    }
}

fn t_begin(s: &Session, a: &ArgandArgs) -> f64 {
    a.begin.unwrap_or_else(|| (timeline_end_of(s.scene()) * 100.0).round() / 100.0)
}

// ---------------------------------------------------------------- points

const CYCLE: [&str; 6] = ["a", "b", "c", "accent", "warn", "d"];

fn points(s: &mut Session, a: ArgandArgs) -> Result<Outcome> {
    let list = a.points.clone().ok_or("points mode needs `points`, e.g. [\"3+4i\", [-2, 1]]")?;
    if !(1..=40).contains(&list.len()) {
        return Err("points must hold between 1 and 40 complex numbers".into());
    }
    let zs: Vec<(f64, f64)> = list.iter().map(parse_complex).collect::<Result<_>>()?;
    let c = a.common();
    let base = want_id(s, &c, "argand")?;
    let (xr, yr) = axes_of(s.doc(), &a.axes)?;
    let user = style_json(&a.style);
    let (vectors, polar) = (a.vectors == Some(true), a.polar == Some(true));
    let dt = a.step_time.unwrap_or(0.4);
    let t0 = t_begin(s, &a);
    let warn = outside_warning(&zs, xr, yr);
    let (xs, ys) = (xr[1] - xr[0], yr[1] - yr[0]);
    let k_asp = aspect(s, &a.axes, xr, yr);
    let mut out = s.batch("argand", |s| {
        let mut mk = Maker { ids: vec![], caller: "argand" };
        let mut recs = vec![];
        for (k, &(re, im)) in zs.iter().enumerate() {
            let (m, th) = modulus_arg(re, im);
            recs.push(json!({"re": clean(re), "im": clean(im), "modulus": clean(m), "arg": clean(th)}));
            let col = user_color(&user, CYCLE[k % CYCLE.len()]);
            let at = t0 + k as f64 * dt;
            let kk = k + 1;
            if vectors && m > 1e-12 {
                let id = format!("{base}_v{kk}");
                mk.make(s, "shape_vector", id.clone(), json!({"components": pj(re, im), "space": a.axes, "style": {"color": col, "width": 3}}))?;
                mk.anim(s, "anim_draw", &id, at, dt * 0.9)?;
            }
            let id = format!("{base}_p{kk}");
            mk.make(s, "shape_point", id.clone(), json!({"at": pj(re, im), "space": a.axes, "radius": 7, "style": {"color": col}}))?;
            mk.anim(s, "anim_fade_in", &id, at, dt.min(0.4))?;
            let (lp, al) = label_pos(re, im, xr, yr);
            let id = format!("{base}_t{kk}");
            mk.make(s, "text_add", id.clone(), json!({"text": complex_text(re, im), "at": lp, "space": a.axes, "size": 24, "align": al, "style": {"color": col}}))?;
            mk.anim(s, "anim_fade_in", &id, at, dt.min(0.4))?;
            if polar && m > 1e-12 {
                // |z| beside the middle of the vector (clockwise side), arg as an arc at the origin
                let (ux, uy) = (th.cos(), th.sin());
                let id = format!("{base}_m{kk}");
                mk.make(s, "text_add", id.clone(), json!({"text": format!("|z|={}", n(clean(m))), "at": pj(re * 0.5 + uy * xs * 0.05, im * 0.5 - ux * ys * 0.07), "space": a.axes, "size": 20, "align": "center", "style": {"color": col}}))?;
                mk.anim(s, "anim_fade_in", &id, at + dt * 0.5, dt.min(0.4))?;
                if th.abs() > 1e-9 {
                    let ra = (m * 0.3).min(xs * 0.12);
                    let (lo, hi) = if th > 0.0 { (0.0, th) } else { (th, 0.0) };
                    let id = format!("{base}_arc{kk}");
                    mk.make(s, "shape_arc", id.clone(), json!({"center": pj(0.0, 0.0), "radius": ra, "from_angle": lo.to_degrees(), "to_angle": hi.to_degrees(), "space": a.axes, "style": {"color": col, "width": 2.5}}))?;
                    mk.anim(s, "anim_draw", &id, at + dt * 0.5, dt)?;
                    let (mid, rl) = (th / 2.0, ra + xs * 0.07);
                    let id = format!("{base}_th{kk}");
                    mk.make(s, "text_add", id.clone(), json!({"text": format!("\u{3b8}={}", deg_text(th)), "at": pj(rl * mid.cos(), rl * mid.sin() * k_asp), "space": a.axes, "size": 20, "align": "center", "style": {"color": col}}))?;
                    mk.anim(s, "anim_fade_in", &id, at + dt * 0.5, dt.min(0.4))?;
                }
            }
        }
        let end = t0 + zs.len() as f64 * dt + 0.4;
        let summary = format!("{} complex point(s) plotted", zs.len());
        finish(s, mk, &c, &base, summary, json!({"points": recs, "start": t0, "end": end}))
    })?;
    out.warnings.extend(warn);
    Ok(out)
}

// ---------------------------------------------------------------- multiply

fn multiply(s: &mut Session, a: ArgandArgs) -> Result<Outcome> {
    let za = parse_complex(a.a.as_ref().ok_or("multiply needs `a`, e.g. \"3+4i\"")?)?;
    let zb = parse_complex(a.b.as_ref().ok_or("multiply needs `b`, e.g. \"2-i\"")?)?;
    let (ma, ta) = modulus_arg(za.0, za.1);
    let (mb, tb) = modulus_arg(zb.0, zb.1);
    if ma < 1e-12 || mb < 1e-12 {
        return Err("a and b must be non-zero (the rotation and scaling are undefined for 0)".into());
    }
    let p = cmul(za, zb);
    let (mp, tp) = modulus_arg(p.0, p.1);
    let c = a.common();
    let base = want_id(s, &c, "argand")?;
    let (xr, yr) = axes_of(s.doc(), &a.axes)?;
    let user = style_json(&a.style);
    let t0 = t_begin(s, &a);
    let rot = a.step_time.unwrap_or(1.6);
    let warn = outside_warning(&[za, zb, p], xr, yr);
    let unit = (mb - 1.0).abs() < 1e-9;
    let xs = xr[1] - xr[0];
    let k_asp = aspect(s, &a.axes, xr, yr);
    let mut warn = warn;
    if (k_asp - 1.0).abs() > 0.02 {
        warn.get_or_insert_with(String::new).push_str("The axes have different x and y pixel scales: the rotation will look sheared; make the rect proportional to the ranges.");
    }
    let mut out = s.batch("argand", |s| {
        let mut mk = Maker { ids: vec![], caller: "argand" };
        let mut t = t0;
        if unit {
            mk.make(s, "shape_circle", format!("{base}_unit"), json!({"center": pj(0.0, 0.0), "radius": 1, "space": a.axes, "style": {"color": "muted", "width": 1.5, "dash": "dashed"}}))?;
            mk.anim(s, "anim_draw", &format!("{base}_unit"), t, 0.8)?;
        }
        let ca = user_color(&user, "a");
        mk.make(s, "shape_vector", format!("{base}_a"), json!({"components": pj(za.0, za.1), "space": a.axes, "style": {"color": ca, "width": 3}}))?;
        mk.anim(s, "anim_draw", &format!("{base}_a"), t, 0.7)?;
        let (lp, al) = label_pos(za.0, za.1, xr, yr);
        mk.make(s, "text_add", format!("{base}_a_t"), json!({"text": format!("a = {}", complex_text(za.0, za.1)), "at": lp, "space": a.axes, "size": 24, "align": al, "style": {"color": ca}}))?;
        mk.anim(s, "anim_fade_in", &format!("{base}_a_t"), t, 0.5)?;
        t += 0.8;
        mk.make(s, "shape_vector", format!("{base}_b"), json!({"components": pj(zb.0, zb.1), "space": a.axes, "style": {"color": "b", "width": 3}}))?;
        mk.anim(s, "anim_draw", &format!("{base}_b"), t, 0.7)?;
        let (lp, al) = label_pos(zb.0, zb.1, xr, yr);
        mk.make(s, "text_add", format!("{base}_b_t"), json!({"text": format!("b = {}", complex_text(zb.0, zb.1)), "at": lp, "space": a.axes, "size": 24, "align": al, "style": {"color": "b"}}))?;
        mk.anim(s, "anim_fade_in", &format!("{base}_b_t"), t, 0.5)?;
        t += 0.9;
        // the moving copy of a: rotates by arg b and scales by |b| about the origin, landing on p
        mk.make(s, "shape_vector", format!("{base}_w"), json!({"components": pj(za.0, za.1), "space": a.axes, "style": {"color": "c", "width": 3, "dash": "dashed"}}))?;
        mk.anim(s, "anim_fade_in", &format!("{base}_w"), t, 0.3)?;
        t += 0.4;
        let w = format!("{base}_w");
        if tb.abs() > 1e-9 {
            call_nested(s, "argand", "anim_rotate", json!({"target": w, "angle": tb.to_degrees(), "about": pj(0.0, 0.0), "space": a.axes, "start": t, "duration": rot}))?;
        }
        if !unit {
            call_nested(s, "argand", "anim_scale", json!({"target": w, "factor": mb, "about": pj(0.0, 0.0), "space": a.axes, "start": t, "duration": rot}))?;
        }
        if tb.abs() > 1e-9 {
            let ra = 0.35 * ma.min(mp);
            // from arg a to arg a + arg b (arg b is in (-pi, pi], so the arc is at most half a turn)
            let (lo, hi) = if tb > 0.0 { (ta, ta + tb) } else { (ta + tb, ta) };
            mk.make(s, "shape_arc", format!("{base}_arc"), json!({"center": pj(0.0, 0.0), "radius": ra, "from_angle": lo.to_degrees(), "to_angle": hi.to_degrees(), "space": a.axes, "style": {"color": "c", "width": 3}}))?;
            mk.anim(s, "anim_draw", &format!("{base}_arc"), t, rot)?;
            let (mid, rl) = (ta + tb / 2.0, ra + xs * 0.09);
            mk.make(s, "text_add", format!("{base}_arc_t"), json!({"text": format!("arg b = {}", deg_text(tb)), "at": pj(rl * mid.cos(), rl * mid.sin() * k_asp), "space": a.axes, "size": 20, "align": "center", "style": {"color": "c"}}))?;
            mk.anim(s, "anim_fade_in", &format!("{base}_arc_t"), t + rot, 0.5)?;
        }
        t += rot + 0.1;
        mk.make(s, "shape_vector", format!("{base}_p"), json!({"components": pj(p.0, p.1), "space": a.axes, "style": {"color": "c", "width": 4}}))?;
        mk.anim(s, "anim_fade_in", &format!("{base}_p"), t, 0.4)?;
        let (lp, al) = label_pos(p.0, p.1, xr, yr);
        mk.make(s, "text_add", format!("{base}_p_t"), json!({"text": format!("ab = {}", complex_text(p.0, p.1)), "at": lp, "space": a.axes, "size": 26, "align": al, "style": {"color": "c"}}))?;
        mk.anim(s, "anim_fade_in", &format!("{base}_p_t"), t, 0.5)?;
        let summary = format!("({}) * ({}) = {}", complex_text(za.0, za.1), complex_text(zb.0, zb.1), complex_text(p.0, p.1));
        let data = json!({"product": [clean(p.0), clean(p.1)], "modulus": clean(mp), "arg": clean(tp), "start": t0, "end": t + 0.6});
        finish(s, mk, &c, &base, summary, data)
    })?;
    out.warnings.extend(warn);
    Ok(out)
}

// ---------------------------------------------------------------- roots

fn roots(s: &mut Session, a: ArgandArgs) -> Result<Outcome> {
    let nn = a.n.ok_or("roots needs `n`, the number of roots (2..16)")?;
    if !(2..=16).contains(&nn) {
        return Err(ToolError(format!("n = {nn} must be between 2 and 16")));
    }
    let of = match &a.of {
        Some(v) => parse_complex(v)?,
        None => (1.0, 0.0),
    };
    let (mo, _) = modulus_arg(of.0, of.1);
    if mo < 1e-12 {
        return Err("`of` must be non-zero (every root of 0 is 0)".into());
    }
    let n_us = nn as usize;
    let c = a.common();
    let base = want_id(s, &c, "roots")?;
    let (xr, yr) = axes_of(s.doc(), &a.axes)?;
    let user = style_json(&a.style);
    let zs = nth_roots(of, n_us);
    let radius = mo.powf(1.0 / nn as f64);
    let dt = a.step_time.unwrap_or(0.4);
    let t0 = t_begin(s, &a);
    let mut warn = outside_warning(&zs, xr, yr);
    if warn.is_none() && !(inside(-radius * 1.2, xr) && inside(radius * 1.2, xr) && inside(-radius * 1.2, yr) && inside(radius * 1.2, yr)) {
        warn = Some("the angle labels may be cut off; widen the axes ranges to about 1.3 x the radius".into());
    }
    let (xs, ys) = (xr[1] - xr[0], yr[1] - yr[0]);
    let col = user_color(&user, "a");
    let mut out = s.batch("argand", |s| {
        let mut mk = Maker { ids: vec![], caller: "argand" };
        mk.make(s, "shape_circle", format!("{base}_circle"), json!({"center": pj(0.0, 0.0), "radius": radius, "space": a.axes, "style": {"color": "muted", "width": 1.5, "dash": "dashed"}}))?;
        mk.anim(s, "anim_draw", &format!("{base}_circle"), t0, 0.8)?;
        let t1 = t0 + 0.9;
        for (k, &(re, im)) in zs.iter().enumerate() {
            let at = t1 + k as f64 * dt;
            let th = wrap_angle(im.atan2(re));
            let id = format!("{base}_s{k}");
            mk.make(s, "shape_segment", id.clone(), json!({"from": pj(0.0, 0.0), "to": pj(re, im), "space": a.axes, "style": {"color": "muted", "width": 2}}))?;
            mk.anim(s, "anim_draw", &id, at, dt * 0.9)?;
            let id = format!("{base}_r{k}");
            mk.make(s, "shape_point", id.clone(), json!({"at": pj(re, im), "space": a.axes, "radius": 8, "style": {"color": col}}))?;
            mk.anim(s, "anim_fade_in", &id, at, dt.min(0.4))?;
            let (ux, uy) = (th.cos(), th.sin());
            let al = if ux > 0.3 { "left" } else if ux < -0.3 { "right" } else { "center" };
            let (px, py) = (xs * 0.035, ys * 0.06);
            let id = format!("{base}_l{k}");
            mk.make(s, "text_add", id.clone(), json!({"text": angle_text(th), "at": pj(re + ux * px, im + uy * py), "space": a.axes, "size": 24, "align": al, "style": {"color": "accent"}}))?;
            mk.anim(s, "anim_fade_in", &id, at, dt.min(0.4))?;
        }
        let end = t1 + zs.len() as f64 * dt;
        let poly_pts: Vec<Value> = zs.iter().map(|z| pj(z.0, z.1)).collect();
        if n_us >= 3 {
            mk.make(s, "shape_polygon", format!("{base}_poly"), json!({"points": poly_pts, "space": a.axes, "style": {"color": "good", "fill": "good", "fill_opacity": 0.12, "width": 3}}))?;
        } else {
            mk.make(s, "shape_segment", format!("{base}_poly"), json!({"from": poly_pts[0], "to": poly_pts[1], "space": a.axes, "style": {"color": "good", "width": 3}}))?;
        }
        mk.anim(s, "anim_draw", &format!("{base}_poly"), end, 0.8)?;
        // sorted by argument in (-pi, pi]
        let mut rs: Vec<(f64, f64, f64)> = zs.iter().map(|z| (wrap_angle(z.1.atan2(z.0)), z.0, z.1)).collect();
        rs.sort_by(|p, q| p.0.partial_cmp(&q.0).unwrap_or(std::cmp::Ordering::Equal));
        let data = json!({
            "roots": rs.iter().map(|r| json!([clean(r.1), clean(r.2)])).collect::<Vec<_>>(),
            "angles": rs.iter().map(|r| clean(r.0)).collect::<Vec<_>>(),
            "radius": clean(radius),
            "start": t0,
            "end": end + 1.2,
        });
        let summary = format!("{n_us} roots of {} on a circle of radius {}", complex_text(of.0, of.1), n(radius));
        finish(s, mk, &c, &base, summary, data)
    })?;
    out.warnings.extend(warn);
    Ok(out)
}
