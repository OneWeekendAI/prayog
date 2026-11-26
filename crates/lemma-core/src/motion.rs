//! Motion: `frame(scene, t)` is a pure function from IR + time to a display list.
use crate::display::{DisplayList, Item};
use crate::expr::Expr;
use crate::ir::Bound;
use crate::ir::{parse_hex_color, Arrow, Action, ActionKind, Kind, Object, Scene, Transform};
use crate::template;
use std::collections::HashMap;

const SAMPLES: usize = 200;

/// Tracker values at time `t`: initial value, then tweens in start order (latest started wins, held after end).
pub fn tracker_values(scene: &Scene, t: f64) -> Vec<(String, f64)> {
    scene
        .trackers
        .iter()
        .map(|(name, init)| {
            let mut v = *init;
            let mut best = f64::NEG_INFINITY;
            for a in &scene.timeline {
                if let ActionKind::Tween { tracker, from, to } = &a.kind {
                    if tracker == name && a.start <= t && a.start >= best {
                        best = a.start;
                        let p = progress(t, a.start, a.duration);
                        v = from + (to - from) * a.ease.apply(p);
                    }
                }
            }
            (name.clone(), v)
        })
        .collect()
}

fn progress(t: f64, start: f64, dur: f64) -> f64 {
    if dur <= 0.0 {
        if t >= start { 1.0 } else { 0.0 }
    } else {
        ((t - start) / dur).clamp(0.0, 1.0)
    }
}

fn is_stroke(k: &Kind) -> bool {
    matches!(
        k,
        Kind::Axes { .. }
            | Kind::Graph { .. }
            | Kind::DerivativeGraph { .. }
            | Kind::Trace { .. }
            | Kind::Tangent { .. }
            | Kind::Polygon { .. }
            | Kind::Segment { .. }
            | Kind::RightAngle { .. }
            | Kind::Group { .. }
            | Kind::Parametric { .. }
            | Kind::Polyline { .. }
            | Kind::Field { .. }
    )
}

fn has_actions(scene: &Scene, obj: &Object) -> bool {
    scene.timeline.iter().any(|a| match &a.kind {
        ActionKind::Create { target, .. } | ActionKind::FadeIn { target } | ActionKind::FadeOut { target } => *target == obj.id,
        _ => false,
    })
}

/// Reveal mode of the latest `create` action on a math object at `t` (default glyph by glyph).
fn create_mode(scene: &Scene, obj: &Object, t: f64) -> crate::math::Reveal {
    let mut best: Option<(&crate::ir::Action, &Option<String>)> = None;
    for a in &scene.timeline {
        if let ActionKind::Create { target, mode } = &a.kind {
            if *target == obj.id && a.start <= t && best.is_none_or(|b| a.start >= b.0.start) {
                best = Some((a, mode));
            }
        }
    }
    match best.and_then(|b| b.1.as_deref()) {
        Some("term") => crate::math::Reveal::Term,
        Some("fade") => crate::math::Reveal::Fade,
        _ => crate::math::Reveal::Glyph,
    }
}

/// (opacity, reveal) of an object at t from its own actions, or None while hidden.
fn visibility(scene: &Scene, obj: &Object, t: f64) -> Option<(f32, f64)> {
    let mut best: Option<&crate::ir::Action> = None;
    for a in &scene.timeline {
        let target = match &a.kind {
            ActionKind::Create { target, .. } | ActionKind::FadeIn { target } | ActionKind::FadeOut { target } => target,
            _ => continue,
        };
        if *target == obj.id && a.start <= t && best.is_none_or(|b| a.start >= b.start) {
            best = Some(a);
        }
    }
    let a = best?;
    let p = a.ease.apply(progress(t, a.start, a.duration));
    Some(match &a.kind {
        ActionKind::Create { .. } => {
            if is_stroke(&obj.kind) || matches!(obj.kind, Kind::Text { .. } | Kind::Math { .. }) {
                (1.0, p)
            } else {
                (p as f32, 1.0)
            }
        }
        ActionKind::FadeIn { .. } => (p as f32, 1.0),
        _ => ((1.0 - p) as f32, 1.0),
    })
}

struct Frame {
    rect: [f64; 4],
    xr: [f64; 3],
    yr: [f64; 3],
    /// Clip curves and areas to the rect (visible axes with `clip: true`).
    clip: bool,
}

impl Frame {
    /// The axes box in scene px: [x0, y0, x1, y1].
    fn box4(&self) -> [f32; 4] {
        [self.rect[0] as f32, self.rect[1] as f32, (self.rect[0] + self.rect[2]) as f32, (self.rect[1] + self.rect[3]) as f32]
    }

    fn map(&self, x: f64, y: f64) -> [f32; 2] {
        let px = self.rect[0] + (x - self.xr[0]) / (self.xr[1] - self.xr[0]) * self.rect[2];
        let py = self.rect[1] + self.rect[3] - (y - self.yr[0]) / (self.yr[1] - self.yr[0]) * self.rect[3];
        [px as f32, py as f32]
    }
}

fn frame_of(scene: &Scene, on: &str) -> Option<Frame> {
    match scene.object(on).map(|o| &o.kind) {
        Some(Kind::Axes { x_range, y_range, rect, show, clip, .. }) => Some(Frame { rect: *rect, xr: *x_range, yr: *y_range, clip: *clip && *show }),
        _ => None,
    }
}

/// Clip stroked segments to the axes box when the frame clips.
fn clip_segs(segs: Vec<Vec<[f32; 2]>>, fr: &Frame) -> Vec<Vec<[f32; 2]>> {
    if !fr.clip {
        return segs;
    }
    let bx = fr.box4();
    segs.into_iter().flat_map(|s| if crate::axes::all_inside(&s, bx) { vec![s] } else { crate::axes::clip_polyline(&s, bx) }).collect()
}

/// Sample `expr` over [a,b]; break into segments where y is non-finite. With a clipping frame the curve runs to the
/// edge of the axes box (and breaks across poles); without one, points outside the y range are dropped.
fn sample(expr: &Expr, a: f64, b: f64, n: usize, fr: &Frame, vars: &[(&str, f64)]) -> Vec<Vec<[f32; 2]>> {
    // trackers first, `x` last so it wins over a tracker of the same name
    let mut vs = vars.to_vec();
    vs.push(("x", 0.0));
    let xi = vs.len() - 1;
    let mut segs: Vec<Vec<[f32; 2]>> = Vec::new();
    let mut cur: Vec<[f32; 2]> = Vec::new();
    let (lo, hi) = (fr.yr[0], fr.yr[1]);
    for i in 0..=n {
        let x = a + (b - a) * (i as f64 / n as f64);
        vs[xi].1 = x;
        match expr.eval(&vs) {
            Ok(y) if y.is_finite() && ((fr.clip && y.abs() < 1e7) || (y >= lo && y <= hi)) => cur.push(fr.map(x, y)),
            _ => {
                if cur.len() >= 2 {
                    segs.push(std::mem::take(&mut cur));
                } else {
                    cur.clear();
                }
            }
        }
    }
    if cur.len() >= 2 {
        segs.push(cur);
    }
    clip_segs(segs, fr)
}

/// Sample a parametric curve over s in [s0,s1], broken at non-finite points and clipped to the frame.
fn sample_param(ex: &Expr, ey: &Expr, s0: f64, s1: f64, fr: &Frame, vars: &[(&str, f64)]) -> Vec<Vec<[f32; 2]>> {
    let mut vs = vars.to_vec();
    vs.push(("s", 0.0));
    let li = vs.len() - 1;
    let n = PARAM_SAMPLES;
    let mut segs: Vec<Vec<[f32; 2]>> = Vec::new();
    let mut cur: Vec<[f32; 2]> = Vec::new();
    for i in 0..=n {
        vs[li].1 = s0 + (s1 - s0) * (i as f64 / n as f64);
        match (ex.eval(&vs), ey.eval(&vs)) {
            (Ok(px), Ok(py)) if px.is_finite() && py.is_finite() => cur.push(fr.map(px, py)),
            _ => {
                if cur.len() >= 2 {
                    segs.push(std::mem::take(&mut cur));
                } else {
                    cur.clear();
                }
            }
        }
    }
    if cur.len() >= 2 {
        segs.push(cur);
    }
    clip_segs(segs, fr)
}

/// Evaluate an `[x_expr, y_expr]` pair and map it to scene px.
fn pt(ev: &dyn Fn(&str) -> Option<f64>, fr: &Frame, p: &[String; 2]) -> Option<[f32; 2]> {
    Some(fr.map(ev(&p[0])?, ev(&p[1])?))
}

fn seg_len(a: [f32; 2], b: [f32; 2]) -> f32 {
    ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt()
}

/// Keep the first `frac` of total arc length across all segments.
fn reveal(segs: Vec<Vec<[f32; 2]>>, frac: f64) -> Vec<Vec<[f32; 2]>> {
    if frac >= 1.0 {
        return segs;
    }
    if frac <= 0.0 {
        return Vec::new();
    }
    let total: f32 = segs.iter().map(|s| s.windows(2).map(|w| seg_len(w[0], w[1])).sum::<f32>()).sum();
    let mut left = total * frac as f32;
    let mut out = Vec::new();
    for s in segs {
        if left <= 0.0 {
            break;
        }
        let Some(&first) = s.first() else { continue };
        let mut part = vec![first];
        for w in s.windows(2) {
            let l = seg_len(w[0], w[1]);
            if l <= left {
                part.push(w[1]);
                left -= l;
            } else {
                let k = if l > 0.0 { left / l } else { 0.0 };
                part.push([w[0][0] + (w[1][0] - w[0][0]) * k, w[0][1] + (w[1][1] - w[0][1]) * k]);
                left = 0.0;
                break;
            }
        }
        if part.len() >= 2 {
            out.push(part);
        }
    }
    out
}

fn push_paths(out: &mut DisplayList, segs: Vec<Vec<[f32; 2]>>, color: &str, width: f32, opacity: f32) {
    for points in segs {
        out.push(Item::Path { id: String::new(), points, stroke: color.into(), width, opacity, closed: false, fill: None, fill_opacity: None, dash: None });
    }
}

/// A scene with every expression parsed (and derivatives built) once, at load.
/// Use this for repeated `frame_compiled` calls; `frame` compiles on each call.
#[derive(Debug, Clone)]
pub struct Compiled {
    pub scene: Scene,
    graphs: HashMap<String, Expr>,
    derivs: HashMap<String, Expr>,
    exprs: HashMap<String, Expr>,
    parent: HashMap<String, String>,
    /// Pre-reveal samples (scene px) of graphs, traces and parametrics that depend on no tracker.
    cache: HashMap<String, Vec<Vec<[f32; 2]>>>,
}

impl Compiled {
    /// Lenient: expressions that fail to parse are skipped (their objects don't draw).
    /// Run `scene.validate()` first to report errors.
    pub fn new(scene: Scene) -> Compiled {
        let mut graphs = HashMap::new();
        let mut derivs = HashMap::new();
        let mut exprs = HashMap::new();
        let add = |s: &str, exprs: &mut HashMap<String, Expr>| {
            if let Ok(e) = Expr::parse(s) {
                exprs.insert(s.to_string(), e);
            }
        };
        for o in &scene.objects {
            if let Some(op) = &o.opacity {
                add(op, &mut exprs);
            }
            if let Some(tf) = &o.transform {
                tf.translate.iter().chain(tf.origin.iter()).flatten().for_each(|e| add(e, &mut exprs));
                tf.rotate.iter().chain(tf.scale.iter()).for_each(|e| add(e, &mut exprs));
            }
            match &o.kind {
                Kind::Graph { x_range, .. } | Kind::DerivativeGraph { x_range, .. } => {
                    for b in x_range.iter().flatten() {
                        if let Bound::Expr(src) = b {
                            add(src, &mut exprs);
                        }
                    }
                    if let Ok(e) = scene.graph_expr(&o.id) {
                        derivs.insert(o.id.clone(), e.derivative("x"));
                        graphs.insert(o.id.clone(), e);
                    }
                }
                Kind::Point { x, y, .. } => {
                    add(x, &mut exprs);
                    if let Some(y) = y {
                        add(y, &mut exprs);
                    }
                }
                Kind::Tangent { x, .. } => add(x, &mut exprs),
                Kind::Text { at, text, .. } => {
                    at.iter().flatten().for_each(|e| add(e, &mut exprs));
                    template::exprs(text).iter().for_each(|e| add(e, &mut exprs));
                }
                Kind::Math { at, .. } => at.iter().flatten().for_each(|e| add(e, &mut exprs)),
                Kind::Polygon { points, .. } => points.iter().flatten().for_each(|e| add(e, &mut exprs)),
                Kind::Segment { from, to, .. } => from.iter().chain(to).for_each(|e| add(e, &mut exprs)),
                Kind::Parametric { x, y, s_range, .. } => {
                    add(x, &mut exprs);
                    add(y, &mut exprs);
                    for b in s_range {
                        if let Bound::Expr(src) = b {
                            add(src, &mut exprs);
                        }
                    }
                }
                Kind::Polyline { points, .. } => points.iter().flatten().for_each(|e| add(e, &mut exprs)),
                Kind::Field { expr, .. } => add(expr, &mut exprs),
                Kind::RightAngle { at, dir1, dir2, .. } => at.iter().chain(dir1).chain(dir2).for_each(|e| add(e, &mut exprs)),
                Kind::Trace { x_from, x_to, .. } => {
                    add(x_from, &mut exprs);
                    add(x_to, &mut exprs);
                }
                _ => {}
            }
        }
        let parent = scene.group_parents();
        let mut cp = Compiled { scene, graphs, derivs, exprs, parent, cache: HashMap::new() };
        cp.cache = cp.static_samples();
        cp
    }

    /// Same scene with the static-sample cache off: every frame resamples (reference path).
    pub fn uncached(scene: Scene) -> Compiled {
        let mut cp = Compiled::new(scene);
        cp.cache.clear();
        cp
    }

    /// Sample once every graph/trace/parametric whose expressions and bounds use no tracker.
    /// Axes frames are constants in the IR, so the samples (already mapped to px) never change.
    fn static_samples(&self) -> HashMap<String, Vec<Vec<[f32; 2]>>> {
        let mut out = HashMap::new();
        let scene = &self.scene;
        let trackers: Vec<&str> = scene.trackers.keys().map(|k| k.as_str()).collect();
        let uses = |e: &Expr, skip: &str| {
            let mut v = Vec::new();
            e.free_vars(&mut v);
            v.iter().any(|n| n != skip && trackers.contains(&n.as_str()))
        };
        let bound_static = |b: &Bound| match b {
            Bound::Num(_) => true,
            Bound::Expr(s) => self.exprs.get(s).is_some_and(|e| !uses(e, "")),
        };
        let cx = Cx { cp: self, vars: Vec::new(), t: 0.0 };
        for o in &scene.objects {
            match &o.kind {
                Kind::Graph { on, x_range, .. } | Kind::DerivativeGraph { on, x_range, .. } => {
                    let (Some(fr), Some(e)) = (frame_of(scene, on), self.graph(&o.id)) else { continue };
                    if uses(e, "x") || !x_range.iter().flatten().all(bound_static) {
                        continue;
                    }
                    let (a, b) = match x_range {
                        Some(r) => {
                            let (Some(a), Some(b)) = (cx.bound(&r[0]), cx.bound(&r[1])) else { continue };
                            (a, b)
                        }
                        None => (fr.xr[0], fr.xr[1]),
                    };
                    if a.partial_cmp(&b) == Some(std::cmp::Ordering::Less) {
                        out.insert(o.id.clone(), sample(e, a, b, SAMPLES, &fr, &[]));
                    }
                }
                Kind::Trace { on, graph, x_from, x_to } => {
                    let (Some(fr), Some(g)) = (frame_of(scene, on), self.graph(graph)) else { continue };
                    let (Some(ef), Some(et)) = (self.exprs.get(x_from), self.exprs.get(x_to)) else { continue };
                    if uses(g, "x") || uses(ef, "") || uses(et, "") {
                        continue;
                    }
                    let (Some(a), Some(b)) = (cx.ev(x_from), cx.ev(x_to)) else { continue };
                    let (a, b) = (a.max(fr.xr[0]), b.min(fr.xr[1]));
                    if b <= a {
                        continue;
                    }
                    let n = ((SAMPLES as f64 * (b - a) / (fr.xr[1] - fr.xr[0])).ceil() as usize).max(2);
                    out.insert(o.id.clone(), sample(g, a, b, n, &fr, &[]));
                }
                Kind::Parametric { on, x, y, s_range, .. } => {
                    let Some(fr) = frame_of(scene, on) else { continue };
                    let (Some(ex), Some(ey)) = (self.exprs.get(x), self.exprs.get(y)) else { continue };
                    if uses(ex, "s") || uses(ey, "s") || !s_range.iter().all(bound_static) {
                        continue;
                    }
                    let (Some(s0), Some(s1)) = (cx.bound(&s_range[0]), cx.bound(&s_range[1])) else { continue };
                    if s0.partial_cmp(&s1) == Some(std::cmp::Ordering::Less) {
                        out.insert(o.id.clone(), sample_param(ex, ey, s0, s1, &fr, &[]));
                    }
                }
                _ => {}
            }
        }
        out
    }

    pub fn graph(&self, id: &str) -> Option<&Expr> {
        self.graphs.get(id)
    }
}

/// The display list for time `t`. Pure: no state, deterministic.
/// Compiles the scene each call; prefer `Compiled` + `frame_compiled` in loops.
pub fn frame(scene: &Scene, t: f64) -> DisplayList {
    frame_compiled(&Compiled::new(scene.clone()), t)
}


const PARAM_SAMPLES: usize = 400;

/// Push stroked segments plus arrowheads. Heads are fill-only triangles sized by the stroke width.
fn push_arrowed(out: &mut DisplayList, mut segs: Vec<Vec<[f32; 2]>>, color: &str, width: f32, opacity: f32, arrow: Option<Arrow>) {
    let mode = arrow.unwrap_or(Arrow::None);
    // degenerate input (empty / single-point / non-finite segments) draws nothing
    segs.retain(|s| s.len() >= 2 && s.iter().all(|p| p[0].is_finite() && p[1].is_finite()));
    if mode == Arrow::None || segs.is_empty() {
        return push_paths(out, segs, color, width, opacity);
    }
    let hl = (width * 5.0).max(6.0);
    let hw = hl * 0.42;
    let total: f32 = segs.iter().map(|s| s.windows(2).map(|w| seg_len(w[0], w[1])).sum::<f32>()).sum();
    if !total.is_finite() || total <= 0.0 {
        return;
    }
    // heads grow in with the stroke
    let k = (total / (2.0 * hl)).min(1.0);
    let (hl, hw) = (hl * k, hw * k);
    let mut heads: Vec<Vec<[f32; 2]>> = Vec::new();
    let mut head = |tip: [f32; 2], from: [f32; 2]| {
        let (dx, dy) = (tip[0] - from[0], tip[1] - from[1]);
        let n = (dx * dx + dy * dy).sqrt();
        if n <= 1e-6 {
            return;
        }
        let (ux, uy) = (dx / n, dy / n);
        let base = [tip[0] - ux * hl, tip[1] - uy * hl];
        heads.push(vec![tip, [base[0] - uy * hw, base[1] + ux * hw], [base[0] + uy * hw, base[1] - ux * hw]]);
    };
    // point `d` of arc length back from the end of `pts`
    let back = |pts: &[[f32; 2]], d: f32| -> [f32; 2] {
        let mut left = d;
        for w in pts.windows(2).rev() {
            let l = seg_len(w[0], w[1]);
            if l >= left {
                let k = if l > 0.0 { left / l } else { 0.0 };
                return [w[1][0] + (w[0][0] - w[1][0]) * k, w[1][1] + (w[0][1] - w[1][1]) * k];
            }
            left -= l;
        }
        pts[0]
    };
    let trim = hl * 0.8;
    let last = segs.len() - 1;
    {
        let s = &segs[last];
        let tip = *s.last().unwrap();
        head(tip, back(s, hl));
    }
    if mode == Arrow::Both {
        let mut r = segs[0].clone();
        r.reverse();
        let tip = r[r.len() - 1];
        head(tip, back(&r, hl));
    }
    // shorten the stroke so it does not poke through the heads
    let shorten = |pts: &mut Vec<[f32; 2]>| {
        let l: f32 = pts.windows(2).map(|w| seg_len(w[0], w[1])).sum();
        if l > trim * 2.0 + 1.0 {
            let np = back(pts, trim);
            let mut left = trim;
            while pts.len() > 1 {
                let n = pts.len();
                let sl = seg_len(pts[n - 2], pts[n - 1]);
                if sl <= left {
                    left -= sl;
                    pts.pop();
                } else {
                    break;
                }
            }
            let n = pts.len();
            pts[n - 1] = np;
        }
    };
    shorten(&mut segs[last]);
    if mode == Arrow::Both {
        segs[0].reverse();
        shorten(&mut segs[0]);
        segs[0].reverse();
    }
    push_paths(out, segs, color, width, opacity);
    for h in heads {
        out.push(Item::Path { id: String::new(), points: h, stroke: color.into(), width: 0.0, opacity, closed: true, fill: Some(color.into()), fill_opacity: Some(opacity), dash: None });
    }
}

fn lerp_color(from: &str, to: &str, p: f64) -> String {
    match (parse_hex_color(from), parse_hex_color(to)) {
        (Some(a), Some(b)) => {
            let c = |i: usize| (a[i] as f64 + (b[i] as f64 - a[i] as f64) * p).round().clamp(0.0, 255.0) as u8;
            format!("#{:02x}{:02x}{:02x}", c(0), c(1), c(2))
        }
        _ => (if p >= 1.0 { to } else { from }).to_string(),
    }
}

/// Scene-space similarity transform about `o`: scale, rotate, then translate.
struct Xf {
    o: [f32; 2],
    tr: [f32; 2],
    cos: f32,
    sin: f32,
    k: f32,
    /// rotation as drawn (clockwise radians on screen)
    ang: f32,
}

impl Xf {
    fn map(&self, p: [f32; 2]) -> [f32; 2] {
        let (dx, dy) = ((p[0] - self.o[0]) * self.k, (p[1] - self.o[1]) * self.k);
        [self.o[0] + self.cos * dx - self.sin * dy + self.tr[0], self.o[1] + self.sin * dx + self.cos * dy + self.tr[1]]
    }
    fn item(&self, it: &mut Item) {
        match it {
            Item::Path { points, .. } => points.iter_mut().for_each(|p| *p = self.map(*p)),
            Item::Circle { c, r, .. } => {
                *c = self.map(*c);
                *r *= self.k;
            }
            Item::Shape { d, .. } => *d = crate::display::map_path(d, |p| self.map(p)),
            Item::Text { pos, size, rotate, .. } => {
                *pos = self.map(*pos);
                *size *= self.k;
                *rotate += self.ang;
            }
        }
    }
}

/// Rough bounding box [x0, y0, x1, y1] of display items (text width is estimated).
fn bbox(items: &[Item]) -> Option<[f32; 4]> {
    let mut b: Option<[f32; 4]> = None;
    let mut add = |x: f32, y: f32| {
        b = Some(match b {
            None => [x, y, x, y],
            Some(v) => [v[0].min(x), v[1].min(y), v[2].max(x), v[3].max(y)],
        });
    };
    for it in items {
        match it {
            Item::Path { points, .. } => points.iter().for_each(|p| add(p[0], p[1])),
            Item::Circle { c, r, .. } => {
                add(c[0] - r, c[1] - r);
                add(c[0] + r, c[1] + r);
            }
            Item::Shape { d, .. } => {
                if let Some(v) = crate::display::path_bbox(d) {
                    add(v[0], v[1]);
                    add(v[2], v[3]);
                }
            }
            Item::Text { pos, text, size, align, .. } => {
                let w = crate::text::text_width(text, *size);
                let x0 = match align.as_str() {
                    "center" => pos[0] - w / 2.0,
                    "right" => pos[0] - w,
                    _ => pos[0],
                };
                add(x0, pos[1] - size * 0.8);
                add(x0 + w, pos[1] + size * 0.2);
            }
        }
    }
    b
}

struct Cx<'a> {
    cp: &'a Compiled,
    vars: Vec<(&'a str, f64)>,
    t: f64,
}

impl Cx<'_> {
    fn ev(&self, s: &str) -> Option<f64> {
        self.cp.exprs.get(s).and_then(|e| e.eval(&self.vars).ok()).filter(|v| v.is_finite())
    }

    /// The trackers plus `x` (which wins over a tracker of the same name).
    fn with_x(&self, x: f64) -> Vec<(&str, f64)> {
        let mut v = self.vars.clone();
        v.push(("x", x));
        v
    }

    /// A range end: a number, or an expression over the trackers at this time.
    fn bound(&self, b: &Bound) -> Option<f64> {
        match b {
            Bound::Num(n) => Some(*n).filter(|v| v.is_finite()),
            Bound::Expr(s) => self.ev(s),
        }
    }

    /// (opacity, reveal) including everything inherited from enclosing groups; None while hidden.
    /// Objects without actions are hidden, except inside a group and groups themselves (pass-through).
    fn vis(&self, obj: &Object, depth: u32) -> Option<(f32, f64)> {
        let scene = &self.cp.scene;
        let pid = self.cp.parent.get(&obj.id);
        let own = if has_actions(scene, obj) {
            visibility(scene, obj, self.t)?
        } else if pid.is_some() || matches!(obj.kind, Kind::Group { .. }) {
            (1.0, 1.0)
        } else {
            return None;
        };
        let Some(pid) = pid else { return Some(own) };
        if depth > 32 {
            return None;
        }
        let (pop, prv) = self.vis(scene.object(pid)?, depth + 1)?;
        let (oc, rc) = own;
        Some(if is_stroke(&obj.kind) || matches!(obj.kind, Kind::Text { .. } | Kind::Math { .. }) {
            (oc * pop, rc * prv)
        } else {
            (oc * pop * prv as f32, rc)
        })
    }

    /// Active recolor for `obj` or the nearest enclosing group that has one.
    fn recolor(&self, obj: &Object, depth: u32) -> Option<String> {
        let mut best: Option<&Action> = None;
        for a in &self.cp.scene.timeline {
            if let ActionKind::Recolor { target, parts, .. } = &a.kind {
                if *target == obj.id && parts.as_ref().is_none_or(|p| p.is_empty()) && a.start <= self.t && best.is_none_or(|b| a.start >= b.start) {
                    best = Some(a);
                }
            }
        }
        if let Some(a) = best {
            if let ActionKind::Recolor { from, to, .. } = &a.kind {
                return Some(lerp_color(from, to, a.ease.apply(progress(self.t, a.start, a.duration))));
            }
        }
        if depth > 32 {
            return None;
        }
        let parent = self.cp.scene.object(self.cp.parent.get(&obj.id)?)?;
        self.recolor(parent, depth + 1)
    }

    /// Per-node colour overrides from started `recolor` actions with `parts` on a math object
    /// (later starts win; each holds after its end).
    fn part_colours(&self, obj: &Object, lay: &lemma_typeset::Layout) -> std::collections::HashMap<lemma_typeset::NodeId, String> {
        let mut acts: Vec<&Action> = self
            .cp
            .scene
            .timeline
            .iter()
            .filter(|a| a.start <= self.t && matches!(&a.kind, ActionKind::Recolor { target, parts: Some(p), .. } if *target == obj.id && !p.is_empty()))
            .collect();
        acts.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap_or(std::cmp::Ordering::Equal));
        let mut m = std::collections::HashMap::new();
        for a in acts {
            if let ActionKind::Recolor { from, to, parts: Some(parts), .. } = &a.kind {
                let c = lerp_color(from, to, a.ease.apply(progress(self.t, a.start, a.duration)));
                for id in crate::math::resolve_parts(lay, parts) {
                    m.insert(id, c.clone());
                }
            }
        }
        m
    }

    /// The object's own items, before its transform. Groups gather their children's final items.
    fn local(&self, obj: &Object, full: bool, depth: u32) -> Vec<Item> {
        if depth > 32 {
            return Vec::new();
        }
        if let Kind::Group { children } = &obj.kind {
            let mut out = Vec::new();
            for c in children {
                if let Some(co) = self.cp.scene.object(c) {
                    out.extend(self.world(co, full, depth + 1));
                }
            }
            return out;
        }
        let (op, rv) = if full {
            (1.0, 1.0)
        } else {
            match self.vis(obj, 0) {
                Some(v) => v,
                None => return Vec::new(),
            }
        };
        let mut items = self.gen(obj, op, rv);
        for it in &mut items {
            it.set_id(&obj.id);
        }
        items
    }

    /// Items with the object's own dash, opacity and transform applied. `full` ignores visibility
    /// and reveal (used to find a stable bounding box).
    fn world(&self, obj: &Object, full: bool, depth: u32) -> Vec<Item> {
        let mut items = self.local(obj, full, depth);
        if obj.dash.is_none() && obj.opacity.is_none() && obj.transform.is_none() {
            return items;
        }
        if let Some(d) = obj.dash {
            for it in &mut items {
                if let Item::Path { width, dash, .. } = it {
                    if *width > 0.0 && dash.is_none() {
                        *dash = Some(d);
                    }
                }
            }
        }
        if let Some(oe) = &obj.opacity {
            let k = self.ev(oe).unwrap_or(1.0).clamp(0.0, 1.0) as f32;
            for it in &mut items {
                match it {
                    Item::Path { opacity, fill_opacity, .. } => {
                        *opacity *= k;
                        if let Some(f) = fill_opacity {
                            *f *= k;
                        }
                    }
                    Item::Circle { opacity, .. } | Item::Text { opacity, .. } | Item::Shape { opacity, .. } => *opacity *= k,
                }
            }
        }
        if let Some(tf) = &obj.transform {
            if let Some(xf) = self.xf(tf, obj, &items, full, depth) {
                items.iter_mut().for_each(|it| xf.item(it));
            }
        }
        items
    }

    fn xf(&self, tf: &Transform, obj: &Object, items: &[Item], full: bool, depth: u32) -> Option<Xf> {
        let num = |e: &Option<String>, d: f64| e.as_deref().and_then(|s| self.ev(s)).unwrap_or(d);
        let pair = |p: &Option<[String; 2]>| -> Option<[f32; 2]> {
            let p = p.as_ref()?;
            Some([self.ev(&p[0])? as f32, self.ev(&p[1])? as f32])
        };
        let tr = pair(&tf.translate).unwrap_or([0.0, 0.0]);
        let rot = num(&tf.rotate, 0.0);
        let k = num(&tf.scale, 1.0) as f32;
        if tr == [0.0, 0.0] && rot == 0.0 && k == 1.0 {
            return None;
        }
        let o = match pair(&tf.origin) {
            Some(o) => o,
            None => {
                let b = if full { bbox(items) } else { bbox(&self.local(obj, true, depth)) }?;
                [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0]
            }
        };
        // positive `rotate` is counter-clockwise on screen (y is down), like maths
        let ang = -rot as f32;
        Some(Xf { o, tr, cos: ang.cos(), sin: ang.sin(), k, ang })
    }

    /// Untransformed items for one object at (opacity, reveal).
    fn gen(&self, obj: &Object, op: f32, rv: f64) -> Vec<Item> {
        let cp = self.cp;
        let scene = &cp.scene;
        let ev = |s: &str| self.ev(s);
        let mut out: DisplayList = Vec::new();
        let rc = self.recolor(obj, 0);
        let col = |d: &str| rc.clone().or_else(|| obj.color.clone()).unwrap_or_else(|| d.to_string());
        let wid = |d: f32| obj.width.unwrap_or(d);
        match &obj.kind {
            Kind::Axes { show: false, .. } => {}
            Kind::Axes { x_range, y_range, rect, tick_label_size, tick_format, show_x_axis, show_y_axis, .. } => {
                let fr = Frame { rect: *rect, xr: *x_range, yr: *y_range, clip: false };
                let c = col("#8b93a1");
                let ay = 0.0f64.clamp(y_range[0], y_range[1]);
                let ax = 0.0f64.clamp(x_range[0], x_range[1]);
                let mut lines = vec![];
                if *show_x_axis {
                    lines.push(vec![fr.map(x_range[0], ay), fr.map(x_range[1], ay)]);
                }
                if *show_y_axis {
                    lines.push(vec![fr.map(ax, y_range[0]), fr.map(ax, y_range[1])]);
                }
                push_paths(&mut out, reveal(lines, rv), &c, wid(2.0), op);
                if rv > 0.0 {
                    let o2 = op * rv as f32;
                    let ts = tick_label_size.unwrap_or_else(|| crate::audience::sizes(scene.audience.as_deref()).tick);
                    let fmt = tick_format.as_deref();
                    if *show_x_axis {
                        let m = crate::axes::mode(fmt, *x_range);
                        for x in crate::axes::ticks(*x_range, m) {
                            let p = fr.map(x, ay);
                            out.push(Item::Path { id: String::new(),
                                points: vec![[p[0], p[1] - 5.0], [p[0], p[1] + 5.0]],
                                stroke: c.clone(), width: 1.5, opacity: o2, closed: false, fill: None, fill_opacity: None, dash: None,
                            });
                            out.push(Item::Text { id: String::new(),
                                pos: [p[0], p[1] + 10.0 + ts * 0.9], text: crate::axes::label(x, m), size: ts,
                                color: c.clone(), align: "center".into(), opacity: o2, rotate: 0.0, shown: None,
                            });
                        }
                    }
                    if *show_y_axis {
                        let m = crate::axes::mode(fmt, *y_range);
                        for y in crate::axes::ticks(*y_range, m) {
                            let p = fr.map(ax, y);
                            out.push(Item::Path { id: String::new(),
                                points: vec![[p[0] - 5.0, p[1]], [p[0] + 5.0, p[1]]],
                                stroke: c.clone(), width: 1.5, opacity: o2, closed: false, fill: None, fill_opacity: None, dash: None,
                            });
                            if y.abs() > 1e-9 {
                                out.push(Item::Text { id: String::new(),
                                    pos: [p[0] - 12.0, p[1] + ts * 0.35], text: crate::axes::label(y, m), size: ts,
                                    color: c.clone(), align: "right".into(), opacity: o2, rotate: 0.0, shown: None,
                                });
                            }
                        }
                    }
                }
            }
            Kind::Graph { on, x_range, .. } | Kind::DerivativeGraph { on, x_range, .. } => {
                let (Some(fr), Some(e)) = (frame_of(scene, on), cp.graph(&obj.id)) else { return out };
                if let Some(c) = cp.cache.get(&obj.id) {
                    let d = if matches!(obj.kind, Kind::Graph { .. }) { "#58c4dd" } else { "#ff8a65" };
                    push_paths(&mut out, reveal(c.clone(), rv), &col(d), wid(3.0), op);
                    return out;
                }
                let (a, b) = match x_range {
                    Some(r) => {
                        let (Some(a), Some(b)) = (self.bound(&r[0]), self.bound(&r[1])) else { return out };
                        (a, b)
                    }
                    None => (fr.xr[0], fr.xr[1]),
                };
                if a.partial_cmp(&b) != Some(std::cmp::Ordering::Less) {
                    return out;
                }
                let d = if matches!(obj.kind, Kind::Graph { .. }) { "#58c4dd" } else { "#ff8a65" };
                push_paths(&mut out, reveal(sample(e, a, b, SAMPLES, &fr, &self.vars), rv), &col(d), wid(3.0), op);
            }
            Kind::Point { on, graph, x, y, radius } => {
                let Some(fr) = frame_of(scene, on) else { return out };
                let Some(px) = ev(x) else { return out };
                let py = match (graph, y) {
                    (Some(g), _) => cp.graph(g).and_then(|e| e.eval(&self.with_x(px)).ok()),
                    (None, Some(y)) => ev(y),
                    _ => None,
                };
                let Some(py) = py.filter(|v| v.is_finite() && *v >= fr.yr[0] && *v <= fr.yr[1]) else { return out };
                out.push(Item::Circle { id: String::new(), c: fr.map(px, py), r: radius.unwrap_or(6.0), fill: col("#ffd166"), opacity: op });
            }
            Kind::Tangent { on, graph, x, length } => {
                let Some(fr) = frame_of(scene, on) else { return out };
                let (Some(x0), Some(g), Some(dg)) = (ev(x), cp.graph(graph), cp.derivs.get(graph)) else { return out };
                let vx = self.with_x(x0);
                let (Ok(y0), Ok(m)) = (g.eval(&vx), dg.eval(&vx)) else { return out };
                if !y0.is_finite() || !m.is_finite() {
                    return out;
                }
                let c = fr.map(x0, y0);
                let sx = fr.rect[2] / (fr.xr[1] - fr.xr[0]);
                let sy = fr.rect[3] / (fr.yr[1] - fr.yr[0]);
                let (dx, dy) = (sx, -m * sy);
                let n = (dx * dx + dy * dy).sqrt();
                let (ux, uy) = ((dx / n * length / 2.0) as f32, (dy / n * length / 2.0) as f32);
                let line = vec![vec![[c[0] - ux, c[1] - uy], [c[0] + ux, c[1] + uy]]];
                push_paths(&mut out, reveal(line, rv), &col("#ffd166"), wid(2.5), op);
            }
            Kind::Trace { on, graph, x_from, x_to } => {
                let (Some(fr), Some(g)) = (frame_of(scene, on), cp.graph(graph)) else { return out };
                let (Some(a), Some(b)) = (ev(x_from), ev(x_to)) else { return out };
                let (a, b) = (a.max(fr.xr[0]), b.min(fr.xr[1]));
                if b <= a {
                    return out;
                }
                let n = ((SAMPLES as f64 * (b - a) / (fr.xr[1] - fr.xr[0])).ceil() as usize).max(2);
                let segs = match cp.cache.get(&obj.id) {
                    Some(c) => c.clone(),
                    None => sample(g, a, b, n, &fr, &self.vars),
                };
                push_paths(&mut out, reveal(segs, rv), &col("#ff8a65"), wid(3.0), op);
            }
            Kind::Polygon { on, points, fill, fill_opacity, closed, clip } => {
                let Some(fr) = frame_of(scene, on) else { return out };
                let Some(pts) = points.iter().map(|p| pt(&ev, &fr, p)).collect::<Option<Vec<_>>>() else { return out };
                if pts.len() < 2 {
                    return out;
                }
                let stroke = col("#e8eaed");
                let bx = fr.box4();
                let clipped = *clip && fr.clip && !crate::axes::all_inside(&pts, bx);
                if let (Some(f), true) = (fill, rv > 0.0) {
                    // Fill fades in alongside the outline; it is a fill-only path (width 0).
                    let fo = fill_opacity.unwrap_or(1.0).clamp(0.0, 1.0) * op * rv as f32;
                    let fp = if clipped { crate::axes::clip_polygon(&pts, bx) } else { pts.clone() };
                    if fp.len() >= 3 {
                        out.push(Item::Path { id: String::new(), points: fp, stroke: stroke.clone(), width: 0.0,
                            opacity: op, closed: true, fill: Some(f.clone()), fill_opacity: Some(fo), dash: None });
                    }
                }
                let mut ring = pts;
                if *closed {
                    ring.push(ring[0]);
                }
                if clipped {
                    push_paths(&mut out, reveal(crate::axes::clip_polyline(&ring, bx), rv), &stroke, wid(3.0), op);
                } else if rv >= 1.0 && *closed {
                    ring.pop();
                    out.push(Item::Path { id: String::new(), points: ring, stroke, width: wid(3.0), opacity: op, closed: true, fill: None, fill_opacity: None, dash: None });
                } else {
                    push_paths(&mut out, reveal(vec![ring], rv), &stroke, wid(3.0), op);
                }
            }
            Kind::Segment { on, from, to, arrow } => {
                let Some(fr) = frame_of(scene, on) else { return out };
                let (Some(a), Some(b)) = (pt(&ev, &fr, from), pt(&ev, &fr, to)) else { return out };
                push_arrowed(&mut out, reveal(vec![vec![a, b]], rv), &col("#e8eaed"), wid(3.0), op, *arrow);
            }
            Kind::Group { .. } => {}
            Kind::Parametric { on, x, y, s_range, arrow } => {
                let Some(fr) = frame_of(scene, on) else { return out };
                let (Some(ex), Some(ey)) = (cp.exprs.get(x), cp.exprs.get(y)) else { return out };
                let (Some(s0), Some(s1)) = (self.bound(&s_range[0]), self.bound(&s_range[1])) else { return out };
                if s0.partial_cmp(&s1) != Some(std::cmp::Ordering::Less) {
                    return out;
                }
                let segs = match cp.cache.get(&obj.id) {
                    Some(c) => c.clone(),
                    None => sample_param(ex, ey, s0, s1, &fr, &self.vars),
                };
                push_arrowed(&mut out, reveal(segs, rv), &col("#58c4dd"), wid(3.0), op, *arrow);
            }
            Kind::Polyline { on, points, closed, arrow } => {
                let fr = match on {
                    Some(on) => match frame_of(scene, on) {
                        Some(f) => Some(f),
                        None => return out,
                    },
                    None => None,
                };
                let map = |p: &[String; 2]| match &fr {
                    Some(fr) => pt(&ev, fr, p),
                    None => Some([ev(&p[0])? as f32, ev(&p[1])? as f32]),
                };
                let Some(mut ring) = points.iter().map(map).collect::<Option<Vec<_>>>() else { return out };
                if ring.len() < 2 {
                    return out;
                }
                let stroke = col("#e8eaed");
                if *closed {
                    if rv >= 1.0 {
                        out.push(Item::Path { id: String::new(), points: ring, stroke, width: wid(3.0), opacity: op, closed: true, fill: None, fill_opacity: None, dash: None });
                    } else {
                        ring.push(ring[0]);
                        push_paths(&mut out, reveal(vec![ring], rv), &stroke, wid(3.0), op);
                    }
                } else {
                    push_arrowed(&mut out, reveal(vec![ring], rv), &stroke, wid(3.0), op, *arrow);
                }
            }
            Kind::Field { on, mode, expr, levels, density, length, solution, gradient_at } => {
                let Some(fr) = frame_of(scene, on) else { return out };
                let Some(e) = cp.exprs.get(expr) else { return out };
                let mut vs = self.vars.clone();
                vs.push(("x", 0.0));
                vs.push(("y", 0.0));
                let (xi, yi) = (vs.len() - 2, vs.len() - 1);
                let cell = std::cell::RefCell::new(vs);
                let f = |x: f64, y: f64| -> Option<f64> {
                    let mut v = cell.borrow_mut();
                    v[xi].1 = x;
                    v[yi].1 = y;
                    e.eval(&v).ok().filter(|r| r.is_finite())
                };
                let to_px = |segs: Vec<Vec<[f64; 2]>>| -> Vec<Vec<[f32; 2]>> { segs.into_iter().map(|s| s.into_iter().map(|p| fr.map(p[0], p[1])).collect()).collect() };
                let (xr, yr) = ([fr.xr[0], fr.xr[1]], [fr.yr[0], fr.yr[1]]);
                if mode == "slope" {
                    let segs = crate::field::slope_segments(&f, xr, yr, [fr.rect[2], fr.rect[3]], density.unwrap_or(15) as usize, *length);
                    push_paths(&mut out, reveal(clip_segs(to_px(segs), &fr), rv), &col("#58c4dd"), wid(2.0), op);
                    if let Some(p) = solution {
                        let curve = crate::field::solution_curve(&f, xr, yr, p[0], p[1]);
                        if curve.len() >= 2 {
                            let segs = clip_segs(to_px(vec![curve]), &fr);
                            let c = obj.color.clone().unwrap_or_else(|| "#ffd166".to_string());
                            push_paths(&mut out, reveal(segs, rv), &c, wid(3.5), op);
                        }
                    }
                } else {
                    let n = density.unwrap_or(120) as usize;
                    let vals = crate::field::grid(&f, xr, yr, n);
                    let mut segs = vec![];
                    for l in levels {
                        segs.extend(crate::field::contour_lines(&vals, xr, yr, n, *l));
                    }
                    push_paths(&mut out, reveal(clip_segs(to_px(segs), &fr), rv), &col("#58c4dd"), wid(2.5), op);
                    let mut arrows = vec![];
                    for p in gradient_at {
                        let Some(g) = crate::field::gradient(&f, p[0], p[1], xr, yr) else { continue };
                        let (sx, sy) = (fr.rect[2] / (xr[1] - xr[0]), fr.rect[3] / (yr[1] - yr[0]));
                        let (dx, dy) = (g[0] * sx, -g[1] * sy);
                        let k = (dx * dx + dy * dy).sqrt();
                        if k < 1e-12 {
                            continue;
                        }
                        let a = fr.map(p[0], p[1]);
                        let len = 46.0;
                        arrows.push(vec![a, [a[0] + (dx / k * len) as f32, a[1] + (dy / k * len) as f32]]);
                    }
                    let c = obj.color.clone().unwrap_or_else(|| "#ffd166".to_string());
                    // one call per arrow: each gets its own head
                    for a in arrows {
                        push_arrowed(&mut out, reveal(vec![a], rv), &c, wid(2.5), op, Some(Arrow::End));
                    }
                }
            }
            Kind::RightAngle { on, at, dir1, dir2, size } => {
                let Some(fr) = frame_of(scene, on) else { return out };
                let (Some(v), Some(d1), Some(d2)) = (pt(&ev, &fr, at), pt(&ev, &fr, dir1), pt(&ev, &fr, dir2)) else { return out };
                // Directions are vectors in math space; map them through the axes scale, then normalise in px.
                let o = fr.map(0.0, 0.0);
                let unit = |d: [f32; 2]| {
                    let (dx, dy) = (d[0] - o[0], d[1] - o[1]);
                    let n = (dx * dx + dy * dy).sqrt();
                    if n > 0.0 { Some([dx / n * size, dy / n * size]) } else { None }
                };
                let (Some(u1), Some(u2)) = (unit(d1), unit(d2)) else { return out };
                let line = vec![vec![
                    [v[0] + u1[0], v[1] + u1[1]],
                    [v[0] + u1[0] + u2[0], v[1] + u1[1] + u2[1]],
                    [v[0] + u2[0], v[1] + u2[1]],
                ]];
                push_paths(&mut out, reveal(line, rv), &col("#e8eaed"), wid(2.0), op);
            }
            Kind::Math { tex, pos, size, align, on, at, display, node_colors } => {
                let p = match (on, at) {
                    (Some(on), Some(at)) => {
                        let Some(fr) = frame_of(scene, on) else { return out };
                        let Some(p) = pt(&ev, &fr, at) else { return out };
                        p
                    }
                    _ => [pos[0] as f32, pos[1] as f32],
                };
                let Ok(lay) = crate::math::layout(tex, *display) else { return out };
                let place = crate::math::Place { anchor: p, size: *size, align: align.as_deref().unwrap_or("left") };
                let empty = std::collections::BTreeMap::new();
                let over = self.part_colours(obj, &lay);
                out.extend(crate::math::items(&lay, &place, &col("#e8eaed"), node_colors.as_ref().unwrap_or(&empty), &over, op, rv, create_mode(&self.cp.scene, obj, self.t)));
            }
            Kind::Text { text, pos, size, align, on, at, max_width, .. } => {
                let p = match (on, at) {
                    (Some(on), Some(at)) => {
                        let Some(fr) = frame_of(scene, on) else { return out };
                        let Some(p) = pt(&ev, &fr, at) else { return out };
                        p
                    }
                    _ => [pos[0] as f32, pos[1] as f32],
                };
                let shown_text = template::render(text, &ev);
                let n = shown_text.chars().count();
                let shown = if rv >= 1.0 {
                    None
                } else {
                    let k = (n as f64 * rv).floor() as u32;
                    if k == 0 {
                        return out;
                    }
                    Some(k)
                };
                let align = align.clone().unwrap_or_else(|| "left".into());
                let rich_text = shown_text.contains('$');
                let line = |text: String, y: f32, shown: Option<u32>| -> Vec<Item> {
                    if rich_text {
                        return crate::rich::line_items(&text, [p[0], y], *size, &col("#e8eaed"), &align, op, shown.map(|k| k as usize));
                    }
                    vec![Item::Text {
                        id: String::new(), pos: [p[0], y], text, size: *size, color: col("#e8eaed"), align: align.clone(), opacity: op, rotate: 0.0, shown,
                    }]
                };
                match max_width.filter(|w| *w > 0.0) {
                    None if !shown_text.contains('\n') => out.extend(line(shown_text, p[1], shown)),
                    mw => {
                        // wrapped: one item per line; `shown` counts characters of the whole text
                        let lh = *size * crate::text::LINE_HEIGHT;
                        let lines = crate::text::wrap_offsets(&shown_text, *size, mw.unwrap_or(f32::MAX));
                        for (i, (txt, off)) in lines.into_iter().enumerate() {
                            let n = txt.chars().count();
                            let sh = match shown {
                                None => None,
                                Some(k) => {
                                    let k = k as usize;
                                    if k <= off {
                                        continue;
                                    }
                                    (k - off < n).then_some((k - off) as u32)
                                }
                            };
                            if n > 0 {
                                out.extend(line(txt, p[1] + lh * i as f32, sh));
                            }
                        }
                    }
                }
            }
        }

        out
    }
}

/// Scene bounding box `[x0, y0, x1, y1]` (px, ink) of a math object when fully shown, with its
/// transform applied, at the initial tracker values. `None` if `id` is not a placeable math
/// object. Used by the linter.
pub fn math_bbox(scene: &Scene, id: &str) -> Option<[f32; 4]> {
    let obj = scene.object(id)?;
    if !matches!(obj.kind, Kind::Math { .. }) {
        return None;
    }
    let cp = Compiled::new(scene.clone());
    let tv = tracker_values(&cp.scene, 0.0);
    let cx = Cx { cp: &cp, vars: tv.iter().map(|(k, v)| (k.as_str(), *v)).collect(), t: 0.0 };
    let items = cx.world(obj, true, 0);
    bbox(&items)
}

pub fn frame_compiled(cp: &Compiled, t: f64) -> DisplayList {
    let tv = tracker_values(&cp.scene, t);
    let cx = Cx { cp, vars: tv.iter().map(|(k, v)| (k.as_str(), *v)).collect(), t };
    let mut out: DisplayList = Vec::new();
    for obj in &cp.scene.objects {
        if cp.parent.contains_key(&obj.id) {
            continue; // drawn by its group
        }
        out.extend(cx.world(obj, false, 0));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrowed_degenerate_paths_do_not_panic() {
        let nan = f32::NAN;
        let cases: Vec<Vec<Vec<[f32; 2]>>> = vec![
            vec![],
            vec![vec![]],
            vec![vec![[0.0, 0.0], [10.0, 0.0]], vec![]],
            vec![vec![], vec![[0.0, 0.0], [10.0, 0.0]]],
            vec![vec![[1.0, 1.0]]],
            vec![vec![[1.0, 1.0], [1.0, 1.0]]],
            vec![vec![[nan, 0.0], [10.0, 0.0]]],
            vec![vec![[0.0, 0.0], [nan, nan]]],
            vec![vec![[0.0, 0.0], [f32::INFINITY, 0.0]]],
        ];
        for segs in cases {
            for a in [Arrow::None, Arrow::End, Arrow::Both] {
                let mut out = DisplayList::new();
                push_arrowed(&mut out, segs.clone(), "#fff", 3.0, 1.0, Some(a));
                let _ = reveal(segs.clone(), 0.5);
            }
        }
    }

    #[test]
    fn degenerate_arrow_scenes_render_a_frame() {
        let pts = [
            "[]",
            r#"[["1","1"]]"#,
            r#"[["1","1"],["1","1"]]"#,
            r#"[["0","0"],["0/0","1"]]"#,
        ];
        for p in pts {
            for arrow in ["end", "both"] {
                let j = format!(r##"{{"version":"0.1","title":"t","duration":1,
                  "objects":[{{"id":"l","type":"polyline","points":{p},"arrow":"{arrow}"}},
                             {{"id":"s","type":"segment","from":["0","0"],"to":["0","0"],"arrow":"{arrow}"}}],
                  "timeline":[{{"action":"create","target":"l","start":0,"duration":1}},
                              {{"action":"create","target":"s","start":0,"duration":1}}]}}"##);
            if let Ok(s) = Scene::from_json(&j) {
                    for t in [0.0, 0.5, 1.0] {
                        let _ = frame(&s, t);
                    }
                }
            }
        }
    }

    const CACHE_SCENE: &str = r##"{
      "version":"0.1","title":"t","duration":4,"trackers":{"a":1.0},
      "objects":[
        {"id":"ax","type":"axes","x_range":[-3,3,1],"y_range":[-2,2,1],"rect":[100,100,600,400]},
        {"id":"gs","type":"graph","on":"ax","expr":"sin(x)"},
        {"id":"gd","type":"graph","on":"ax","expr":"a*cos(x)"},
        {"id":"ps","type":"parametric","on":"ax","x":"cos(s)","y":"sin(s)","s_range":[0,6.2]},
        {"id":"pd","type":"parametric","on":"ax","x":"a*cos(s)","y":"sin(s)","s_range":[0,6.2]},
        {"id":"tr","type":"trace","on":"ax","graph":"gs","x_from":"-1","x_to":"2"}
      ],
      "timeline":[
        {"action":"create","target":"gs","start":0,"duration":2},
        {"action":"create","target":"gd","start":0,"duration":2},
        {"action":"create","target":"ps","start":0.5,"duration":2},
        {"action":"create","target":"pd","start":0.5,"duration":2},
        {"action":"create","target":"tr","start":1,"duration":2},
        {"action":"tween","tracker":"a","from":1,"to":2.5,"start":0,"duration":4}
      ]}"##;

    #[test]
    fn static_graph_cache_matches_uncached_frames() {
        let sc = scene(CACHE_SCENE);
        let cached = Compiled::new(sc.clone());
        let plain = Compiled::uncached(sc);
        assert!(cached.cache.contains_key("gs") && cached.cache.contains_key("ps") && cached.cache.contains_key("tr"));
        assert!(!cached.cache.contains_key("gd") && !cached.cache.contains_key("pd"));
        assert!(plain.cache.is_empty());
        for i in 0..=40 {
            let t = i as f64 * 0.1; // covers mid-reveal frames of every create
            assert_eq!(frame_compiled(&cached, t), frame_compiled(&plain, t), "t={t}");
        }
    }

    /// Timing, not a test: `cargo test -p lemma-core --release bench_static_cache -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn bench_static_cache() {
        for name in ["ftc", "taylor"] {
            let path = format!("{}/../../projects/{name}/scene.json", env!("CARGO_MANIFEST_DIR"));
            let sc = scene(&std::fs::read_to_string(path).unwrap());
            let n = (sc.duration * 30.0) as usize;
            for (label, cp) in [("uncached", Compiled::uncached(sc.clone())), ("cached", Compiled::new(sc.clone()))] {
                let t0 = std::time::Instant::now();
                for i in 0..=n {
                    std::hint::black_box(frame_compiled(&cp, i as f64 / 30.0));
                }
                eprintln!("{name} {label}: {} frames in {:?} (cached graphs: {})", n + 1, t0.elapsed(), cp.cache.len());
            }
        }
    }

    fn scene(json: &str) -> Scene {
        Scene::from_json(json).unwrap()
    }

    const S: &str = r##"{
      "version":"0.1","title":"t","duration":4,
      "objects":[
        {"id":"ax","type":"axes","x_range":[-3,3,1],"y_range":[-2,2,1],"rect":[100,100,600,400]},
        {"id":"g","type":"graph","on":"ax","expr":"sin(x)"},
        {"id":"p","type":"point","on":"ax","graph":"g","x":"a"}
      ],
      "trackers":{"a":-3},
      "timeline":[
        {"action":"create","target":"ax","start":0,"duration":1,"ease":"linear"},
        {"action":"create","target":"g","start":1,"duration":2,"ease":"linear"},
        {"action":"fade_in","target":"p","start":1,"duration":1},
        {"action":"tween","tracker":"a","from":-3,"to":3,"start":1,"duration":2,"ease":"linear"},
        {"action":"tween","tracker":"a","from":3,"to":0,"start":3,"duration":1,"ease":"linear"}
      ]}"##;

    fn graph_len(dl: &DisplayList) -> f32 {
        // the graph is the item with the graph colour
        dl.iter()
            .filter_map(|i| match i {
                Item::Path { points, stroke, .. } if stroke == "#58c4dd" => {
                    Some(points.windows(2).map(|w| seg_len(w[0], w[1])).sum::<f32>())
                }
                _ => None,
            })
            .sum()
    }

    #[test]
    fn hidden_until_action() {
        let s = scene(S);
        assert!(s.validate().is_empty());
        let dl = frame(&s, 0.0);
        assert!(!dl.iter().any(|i| matches!(i, Item::Circle { .. })));
        assert_eq!(graph_len(&dl), 0.0);
    }

    #[test]
    fn deterministic() {
        let s = scene(S);
        for t in [0.0, 0.7, 1.5, 3.9, 10.0] {
            assert_eq!(frame(&s, t), frame(&s, t));
        }
    }

    #[test]
    fn tween_easing_endpoints() {
        let s = scene(S);
        let a = |t| tracker_values(&s, t)[0].1;
        assert_eq!(a(0.0), -3.0); // initial before any tween
        assert!((a(1.0) + 3.0).abs() < 1e-12);
        assert!((a(2.0)).abs() < 1e-12); // linear midpoint
        assert!((a(3.0) - 3.0).abs() < 1e-12); // second tween wins from its start
        assert!((a(4.0)).abs() < 1e-12);
        assert!((a(99.0)).abs() < 1e-12); // held after end
        // smooth easing endpoints and midpoint
        use crate::ir::Ease;
        assert_eq!(Ease::Smooth.apply(0.0), 0.0);
        assert_eq!(Ease::Smooth.apply(1.0), 1.0);
        assert!((Ease::Smooth.apply(0.5) - 0.5).abs() < 1e-12);
    }

    #[test]
    fn create_reveal_progress() {
        let s = scene(S);
        let full = graph_len(&frame(&s, 3.0));
        assert!(full > 0.0);
        assert_eq!(graph_len(&frame(&s, 1.0)), 0.0);
        let half = graph_len(&frame(&s, 2.0));
        assert!((half / full - 0.5).abs() < 1e-3, "{half} vs {full}");
        assert!((graph_len(&frame(&s, 4.0)) - full).abs() < 1e-3);
    }

    const SHAPES: &str = r##"{
      "version":"0.1","duration":4,
      "objects":[
        {"id":"fr","type":"axes","x_range":[0,10,1],"y_range":[0,10,1],"rect":[0,0,1000,1000],"show":false},
        {"id":"sq","type":"polygon","on":"fr","points":[["a","a"],["a+2","a"],["a+2","a+2"],["a","a+2"]],"fill":"#ff0000","fill_opacity":0.5,"closed":true},
        {"id":"sg","type":"segment","on":"fr","from":["a","1"],"to":["a+3","1"]},
        {"id":"ra","type":"right_angle","on":"fr","at":["a","1"],"dir1":["1","0"],"dir2":["0","1"],"size":20},
        {"id":"tx","type":"text","text":"hi","on":"fr","at":["a","5"],"size":20}
      ],
      "trackers":{"a":1},
      "timeline":[
        {"action":"create","target":"sq","start":0,"duration":2,"ease":"linear"},
        {"action":"create","target":"sg","start":0,"duration":2,"ease":"linear"},
        {"action":"create","target":"ra","start":0,"duration":2,"ease":"linear"},
        {"action":"fade_in","target":"tx","start":0,"duration":0.001},
        {"action":"tween","tracker":"a","from":1,"to":3,"start":2,"duration":2,"ease":"linear"}
      ]}"##;

    fn paths<'a>(dl: &'a DisplayList, id: &str) -> Vec<&'a Item> {
        dl.iter().filter(|i| matches!(i, Item::Path { id: x, .. } if x == id)).collect()
    }
    fn outline_len(dl: &DisplayList, id: &str) -> f32 {
        paths(dl, id)
            .iter()
            .filter_map(|i| match i {
                Item::Path { points, width, closed, .. } if *width > 0.0 => {
                    let mut l: f32 = points.windows(2).map(|w| seg_len(w[0], w[1])).sum();
                    if *closed {
                        l += seg_len(points[points.len() - 1], points[0]);
                    }
                    Some(l)
                }
                _ => None,
            })
            .sum()
    }
    fn fill_of(dl: &DisplayList, id: &str) -> Option<(f32, String)> {
        paths(dl, id).iter().find_map(|i| match i {
            Item::Path { fill: Some(f), fill_opacity, opacity, .. } => Some((fill_opacity.unwrap_or(*opacity), f.clone())),
            _ => None,
        })
    }

    #[test]
    fn shapes_validate_and_hidden_axes_draw_nothing() {
        let s = scene(SHAPES);
        assert!(s.validate().is_empty(), "{:?}", s.validate());
        let dl = frame(&s, 0.0);
        assert!(!dl.iter().any(|i| matches!(i, Item::Path { .. })), "nothing drawn at t=0: {dl:?}");
        // `fr` has no create action and show:false, so nothing from it even at the end
        assert!(frame(&s, 4.0).iter().all(|i| matches!(i, Item::Path { id, .. } | Item::Text { id, .. } if id != "fr")));
        let mut bad = scene(SHAPES);
        if let Kind::Polygon { points, .. } = &mut bad.objects[1].kind {
            points[0][0] = "nope+1".into();
        }
        assert!(bad.validate().iter().any(|e| e.contains("nope")));
    }

    #[test]
    fn polygon_reveal_and_fill_fade() {
        let s = scene(SHAPES);
        // perimeter of a 2x2 square on a 1000px / 10 unit frame = 800 px
        let full = outline_len(&frame(&s, 2.0), "sq");
        assert!((full - 800.0).abs() < 0.5, "{full}");
        assert_eq!(outline_len(&frame(&s, 0.0), "sq"), 0.0);
        let half = outline_len(&frame(&s, 1.0), "sq");
        assert!((half - 400.0).abs() < 0.5, "{half}");
        // fill fades with progress, scaled by fill_opacity
        let (fo, col) = fill_of(&frame(&s, 1.0), "sq").unwrap();
        assert!((fo - 0.25).abs() < 1e-4 && col == "#ff0000", "{fo}");
        let (fo, _) = fill_of(&frame(&s, 2.0), "sq").unwrap();
        assert!((fo - 0.5).abs() < 1e-4);
        assert!(fill_of(&frame(&s, 0.0), "sq").is_none());
        // finished outline is a closed path
        assert!(paths(&frame(&s, 2.0), "sq").iter().any(|i| matches!(i, Item::Path { closed: true, width, .. } if *width > 0.0)));
    }

    fn first_point(dl: &DisplayList, id: &str) -> [f32; 2] {
        match paths(dl, id)[0] {
            Item::Path { points, .. } => points[0],
            _ => unreachable!(),
        }
    }

    #[test]
    fn tracker_driven_points_move_shapes_and_text() {
        let s = scene(SHAPES);
        let (p2, p4) = (frame(&s, 2.0), frame(&s, 4.0));
        // a: 1 -> 3 means +2 units = +200 px in x and -200 px in y (y is flipped)
        for id in ["sq", "sg", "ra"] {
            let (a, b) = (first_point(&p2, id), first_point(&p4, id));
            if id == "sq" {
                assert!((b[0] - a[0] - 200.0).abs() < 0.5 && (a[1] - b[1] - 200.0).abs() < 0.5, "{id} {a:?} {b:?}");
            } else {
                assert!((b[0] - a[0] - 200.0).abs() < 0.5 && (a[1] - b[1]).abs() < 0.5, "{id} {a:?} {b:?}");
            }
        }
        let tx = |dl: &DisplayList| dl.iter().find_map(|i| match i { Item::Text { pos, .. } => Some(*pos), _ => None }).unwrap();
        assert!((tx(&p4)[0] - tx(&p2)[0] - 200.0).abs() < 0.5);
        // determinism with trackers
        assert_eq!(frame(&s, 3.3), frame(&s, 3.3));
    }

    #[test]
    fn segment_and_right_angle_geometry() {
        let s = scene(SHAPES);
        let dl = frame(&s, 2.0);
        match paths(&dl, "sg")[0] {
            Item::Path { points, .. } => {
                assert_eq!(points.len(), 2);
                assert!((seg_len(points[0], points[1]) - 300.0).abs() < 0.5);
            }
            _ => unreachable!(),
        }
        // segment draws progressively
        assert!((outline_len(&frame(&s, 1.0), "sg") - 150.0).abs() < 0.5);
        // right angle: corner at (1,1) -> (100,900); arms go right and up by 20 px
        match paths(&dl, "ra")[0] {
            Item::Path { points, .. } => {
                assert_eq!(points.len(), 3);
                let v = [100.0f32, 900.0];
                assert!((points[0][0] - (v[0] + 20.0)).abs() < 0.01 && (points[0][1] - v[1]).abs() < 0.01);
                assert!((points[1][0] - (v[0] + 20.0)).abs() < 0.01 && (points[1][1] - (v[1] - 20.0)).abs() < 0.01);
                assert!((points[2][0] - v[0]).abs() < 0.01 && (points[2][1] - (v[1] - 20.0)).abs() < 0.01);
            }
            _ => unreachable!(),
        }
    }

    #[test]
    fn validate_catches_unknown_id() {
        let mut s = scene(S);
        s.timeline.push(crate::ir::Action {
            kind: ActionKind::FadeIn { target: "nope".into() },
            start: 0.0,
            duration: 1.0,
            ease: Default::default(),
        });
        let errs = s.validate();
        assert!(errs.iter().any(|e| e.contains("nope")), "{errs:?}");
        let mut s = scene(S);
        if let Kind::Graph { on, .. } = &mut s.objects[1].kind {
            *on = "missing".into();
        }
        assert!(s.validate().iter().any(|e| e.contains("missing")));
        let mut s = scene(S);
        if let Kind::Graph { expr, .. } = &mut s.objects[1].kind {
            *expr = "sin(".into();
        }
        assert!(!s.validate().is_empty());
    }

    const ENG: &str = r##"{
      "version":"0.1","duration":5,
      "objects":[
        {"id":"fr","type":"axes","x_range":[0,10,1],"y_range":[0,10,1],"rect":[0,0,1000,1000],"show":false},
        {"id":"sg","type":"segment","on":"fr","from":["1","1"],"to":["3","1"],"width":4,"arrow":"end","dash":[10,5]},
        {"id":"pa","type":"parametric","on":"fr","x":"5+2*cos(s)","y":"5+2*sin(s)","s_range":[0,6.2832]},
        {"id":"pl","type":"polyline","points":[["100","100"],["200","100"],["200","200"]],"closed":false},
        {"id":"dot","type":"point","on":"fr","x":"1","y":"1"},
        {"id":"tx","type":"text","text":"a = {a:.2f}","pos":[50,50],"size":20},
        {"id":"gr","type":"group","children":["dot","pl"],"transform":{"translate":["a*10","0"],"origin":["0","0"]},"opacity":"0.5"},
        {"id":"rt","type":"segment","on":"fr","from":["2","5"],"to":["4","5"],"transform":{"rotate":"pi/2"}}
      ],
      "trackers":{"a":0},
      "timeline":[
        {"action":"create","target":"sg","start":0,"duration":2,"ease":"linear"},
        {"action":"create","target":"pa","start":0,"duration":2,"ease":"linear"},
        {"action":"create","target":"tx","start":0,"duration":2,"ease":"linear"},
        {"action":"fade_in","target":"gr","start":0,"duration":2,"ease":"linear"},
        {"action":"create","target":"rt","start":0,"duration":0,"ease":"linear"},
        {"action":"tween","tracker":"a","from":0,"to":4,"start":0,"duration":4,"ease":"linear"},
        {"action":"recolor","target":"sg","from":"#000000","to":"#ffffff","start":0,"duration":2,"ease":"linear"}
      ]}"##;

    fn heads(dl: &DisplayList, id: &str) -> usize {
        paths(dl, id).iter().filter(|i| matches!(i, Item::Path { width, fill: Some(_), .. } if *width == 0.0)).count()
    }

    #[test]
    fn engine_features_validate() {
        let s = scene(ENG);
        assert!(s.validate().is_empty(), "{:?}", s.validate());
        for t in [0.0, 0.5, 1.3, 5.0] {
            assert_eq!(frame(&s, t), frame(&s, t));
        }
    }

    #[test]
    fn arrow_dash_and_recolor() {
        let s = scene(ENG);
        let dl = frame(&s, 1.0);
        assert_eq!(heads(&dl, "sg"), 1);
        assert_eq!(heads(&frame(&s, 0.0), "sg"), 0);
        let stroke = paths(&dl, "sg").into_iter().find_map(|i| match i {
            Item::Path { width, stroke, dash, .. } if *width > 0.0 => Some((stroke.clone(), *dash)),
            _ => None,
        });
        let (col, dash) = stroke.unwrap();
        assert_eq!(dash, Some([10.0, 5.0]));
        assert_eq!(col, "#808080");
        // arrowhead scales with stroke width
        let size = |w: f32| {
            let mut sc = scene(ENG);
            sc.objects[1].width = Some(w);
            match paths(&frame(&sc, 2.0), "sg").into_iter().find(|i| matches!(i, Item::Path { width, .. } if *width == 0.0)) {
                Some(Item::Path { points, .. }) => seg_len(points[0], points[1]),
                _ => panic!("no head"),
            }
        };
        assert!(size(8.0) > size(4.0) * 1.8);
    }

    #[test]
    fn parametric_reveals_by_arc_length() {
        let s = scene(ENG);
        let full = outline_len(&frame(&s, 2.0), "pa");
        assert!((full - 2.0 * std::f32::consts::PI * 200.0).abs() < 5.0, "{full}");
        assert!((outline_len(&frame(&s, 1.0), "pa") / full - 0.5).abs() < 0.01);
    }

    #[test]
    fn group_transform_opacity_and_typewriter() {
        let s = scene(ENG);
        let at = |t: f64| frame(&s, t);
        // group translate = a*10 px; at t=2, a=2 -> +20 px. Children are faded by the group (fade 1.0) and opacity 0.5
        let (p0, p2) = (first_point(&at(0.0001), "pl"), first_point(&at(2.0), "pl"));
        assert!((p2[0] - p0[0] - 20.0).abs() < 0.1, "{p0:?} {p2:?}");
        let op = |dl: &DisplayList| paths(dl, "pl").iter().find_map(|i| if let Item::Path { opacity, .. } = i { Some(*opacity) } else { None }).unwrap();
        assert!((op(&at(2.0)) - 0.5).abs() < 1e-4);
        assert!((op(&at(1.0)) - 0.25).abs() < 1e-3);
        // a group member is invisible until its group fades in
        assert_eq!(op(&at(0.0)), 0.0);
        // text template + typewriter
        let tx = |t: f64| at(t).into_iter().find_map(|i| match i { Item::Text { id, text, shown, .. } if id == "tx" => Some((text, shown)), _ => None });
        assert_eq!(tx(2.0).unwrap(), ("a = 2.00".to_string(), None));
        let (t1, sh) = tx(1.0).unwrap();
        assert_eq!(t1, "a = 1.00");
        assert_eq!(sh, Some(4));
        assert!(tx(0.0).is_none());
    }

    #[test]
    fn rotation_about_bbox_centre() {
        let s = scene(ENG);
        // segment (2,5)-(4,5) -> (200,500)-(400,500), centre (300,500); rotate pi/2 CCW on screen
        match paths(&frame(&s, 1.0), "rt")[0] {
            Item::Path { points, .. } => {
                assert!((points[0][0] - 300.0).abs() < 0.01 && (points[0][1] - 600.0).abs() < 0.01, "{points:?}");
                assert!((points[1][0] - 300.0).abs() < 0.01 && (points[1][1] - 400.0).abs() < 0.01, "{points:?}");
            }
            _ => unreachable!(),
        }
    }

    #[test]
    fn group_validation() {
        let mut s = scene(ENG);
        s.objects.push(crate::ir::Object {
            id: "g2".into(), label: None, color: None, width: None, dash: None, opacity: None, transform: None, helper: None, anchored_to: None,
            kind: Kind::Group { children: vec!["dot".into()] },
        });
        assert!(s.validate().iter().any(|e| e.contains("more than one group")), "{:?}", s.validate());
        let mut s = scene(ENG);
        s.objects[6].kind = Kind::Group { children: vec!["gr".into()] };
        assert!(s.validate().iter().any(|e| e.contains("itself")));
        let mut s = scene(ENG);
        s.objects[2].opacity = Some("zz".into());
        assert!(s.validate().iter().any(|e| e.contains("zz")));
        let mut s = scene(ENG);
        if let ActionKind::Recolor { to, .. } = &mut s.timeline[6].kind {
            *to = "red".into();
        }
        assert!(s.validate().iter().any(|e| e.contains("hex")));
    }

    /// The fixture shared with `web/src/wrap.test.ts` (same lines and baselines in the browser build).
    pub const WRAP_FIXTURE: &str = r##"{"version":"0.1","duration":2,"viewport":{"w":720,"h":1280},"objects":[
      {"id":"w","type":"text","text":"The slope of the tangent line changes as the point moves along the curve","pos":[360,100],"size":28,"align":"center","max_width":300}],
      "timeline":[{"action":"fade_in","target":"w","start":0,"duration":0}]}"##;

    #[test]
    fn wrapped_text_is_one_item_per_line() {
        let dl = frame(&scene(WRAP_FIXTURE), 1.0);
        let lines: Vec<(String, f32, f32)> = dl.iter().filter_map(|i| match i { Item::Text { text, pos, .. } => Some((text.clone(), pos[0], pos[1])), _ => None }).collect();
        assert_eq!(lines.len(), 4, "{lines:?}");
        assert_eq!(lines[0].0, "The slope of the");
        for (k, (t, x, y)) in lines.iter().enumerate() {
            assert!(crate::text::text_width(t, 28.0) <= 300.0 + 0.01, "{t}");
            assert_eq!(*x, 360.0);
            assert!((y - (100.0 + 35.0 * k as f32)).abs() < 1e-3, "line {k} at {y}");
        }
        assert_eq!(lines.iter().map(|l| l.0.as_str()).collect::<Vec<_>>().join(" "), "The slope of the tangent line changes as the point moves along the curve");
    }

    #[test]
    fn typewriter_counts_characters_across_lines() {
        let mut v: serde_json::Value = serde_json::from_str(WRAP_FIXTURE).unwrap();
        v["timeline"] = serde_json::json!([{"action":"create","target":"w","start":0,"duration":2,"ease":"linear"}]);
        let s = scene(&v.to_string());
        let shown = |t: f64| frame(&s, t).iter().filter_map(|i| match i { Item::Text { text, shown, .. } => Some((text.clone(), *shown)), _ => None }).collect::<Vec<_>>();
        // 72 chars; at t=1 half are shown: the first lines complete, a later one partial, the rest absent
        let v = shown(1.0);
        assert!(v.len() >= 2 && v.len() < 4, "{v:?}");
        assert_eq!(v[0].1, None);
        assert!(v.last().unwrap().1.is_some());
    }

    // ---- graphs over trackers, expression ranges ----
    const VARS: &str = r##"{
      "version":"0.1","duration":5,"trackers":{"a":1,"hi":2,"len":0},
      "objects":[
        {"id":"ax","type":"axes","x_range":[0,10,1],"y_range":[-5,5,1],"rect":[0,0,1000,1000],"show":false},
        {"id":"g","type":"graph","on":"ax","expr":"a*x"},
        {"id":"gr","type":"graph","on":"ax","expr":"x","x_range":[0,"hi"]},
        {"id":"d","type":"derivative_graph","on":"ax","of":"g"},
        {"id":"pt","type":"point","on":"ax","graph":"g","x":"2"},
        {"id":"tg","type":"tangent","on":"ax","graph":"g","x":"2","length":100},
        {"id":"pa","type":"parametric","on":"ax","x":"s","y":"1","s_range":[0,"len"]},
        {"id":"tr","type":"trace","on":"ax","graph":"g","x_from":"0","x_to":"hi"}
      ],
      "timeline":[
        {"action":"fade_in","target":"g","start":0,"duration":0},
        {"action":"fade_in","target":"gr","start":0,"duration":0},
        {"action":"fade_in","target":"d","start":0,"duration":0},
        {"action":"fade_in","target":"pt","start":0,"duration":0},
        {"action":"fade_in","target":"tg","start":0,"duration":0},
        {"action":"fade_in","target":"pa","start":0,"duration":0},
        {"action":"fade_in","target":"tr","start":0,"duration":0},
        {"action":"tween","tracker":"a","from":1,"to":3,"start":0,"duration":4,"ease":"linear"},
        {"action":"tween","tracker":"len","from":0,"to":8,"start":0,"duration":4,"ease":"linear"}
      ]}"##;

    fn path_pts(dl: &DisplayList, id: &str) -> Vec<[f32; 2]> {
        dl.iter().filter_map(|i| match i { Item::Path { id: pid, points, .. } if pid == id => Some(points.clone()), _ => None }).flatten().collect()
    }

    #[test]
    fn graph_with_variable_is_reevaluated_per_frame() {
        let s = scene(VARS);
        assert!(s.validate().is_empty(), "{:?}", s.validate());
        // a*x at the right end of the x range (x = 10): y = 10*a, drawn only while within [-5, 5]
        let at = |t: f64| path_pts(&frame(&s, t), "g");
        let y_end = |pts: &[[f32; 2]]| pts.last().map(|p| p[1]);
        let (p0, p2) = (at(0.0), at(2.0));
        // t=0: a=1, y(x) = x is on screen for x <= 5 -> last x px = 500; t=2: a=2 -> x <= 2.5 -> 250
        assert!((p0.last().unwrap()[0] - 500.0).abs() < 8.0, "{:?}", p0.last());
        assert!((p2.last().unwrap()[0] - 250.0).abs() < 8.0, "{:?}", p2.last());
        assert_ne!(y_end(&p0), None);
        // the point on the graph follows: x = 2, y = a*2
        let dot = |t: f64| frame(&s, t).iter().find_map(|i| match i { Item::Circle { c, .. } => Some(*c), _ => None }).unwrap();
        assert!((dot(0.0)[1] - (500.0 - 2.0 * 100.0)).abs() < 0.1, "{:?}", dot(0.0));
        assert!((dot(2.0)[1] - (500.0 - 4.0 * 100.0)).abs() < 0.1, "{:?}", dot(2.0));
        // the derivative graph is the constant a
        let d = path_pts(&frame(&s, 2.0), "d");
        assert!(d.iter().all(|p| (p[1] - 300.0).abs() < 0.1), "{:?}", &d[..2]);
        // the tangent slope follows too (steeper at t=2)
        let slope = |t: f64| { let p = path_pts(&frame(&s, t), "tg"); (p[0][1] - p[1][1]) / (p[1][0] - p[0][0]) };
        assert!((slope(0.0) - 1.0).abs() < 1e-3 && (slope(2.0) - 2.0).abs() < 1e-3, "{} {}", slope(0.0), slope(2.0));
    }

    #[test]
    fn graph_x_range_is_an_expression() {
        let s = scene(VARS);
        let right = |t: f64| path_pts(&frame(&s, t), "gr").iter().map(|p| p[0]).fold(f32::MIN, f32::max);
        assert!((right(0.0) - 200.0).abs() < 1.0, "{}", right(0.0)); // hi = 2 -> x up to 2 -> 200 px
        let mut s2 = s.clone();
        s2.trackers.insert("hi".into(), 4.0);
        let right6 = path_pts(&frame(&s2, 0.0), "gr").iter().map(|p| p[0]).fold(f32::MIN, f32::max);
        assert!((right6 - 400.0).abs() < 1.0, "{right6}");
        // the trace follows the same variable
        let tr = path_pts(&frame(&s2, 0.0), "tr").iter().map(|p| p[0]).fold(f32::MIN, f32::max);
        assert!(tr > 0.0);
    }

    #[test]
    fn parametric_s_range_is_an_expression() {
        let s = scene(VARS);
        let width = |t: f64| { let p = path_pts(&frame(&s, t), "pa"); p.iter().map(|q| q[0]).fold(f32::MIN, f32::max) };
        assert!(path_pts(&frame(&s, 0.0), "pa").is_empty(), "empty range draws nothing");
        assert!((width(2.0) - 400.0).abs() < 1.0, "{}", width(2.0)); // len = 4 -> x to 4 -> 400 px
        assert!((width(4.0) - 800.0).abs() < 1.0, "{}", width(4.0));
    }

    #[test]
    fn range_and_graph_validation() {
        let mut v: serde_json::Value = serde_json::from_str(VARS).unwrap();
        v["objects"][1]["expr"] = "a*x + nope".into();
        assert!(scene(&v.to_string()).validate().iter().any(|e| e.contains("nope")));
        let mut v: serde_json::Value = serde_json::from_str(VARS).unwrap();
        v["objects"][2]["x_range"] = serde_json::json!([0, "zz"]);
        assert!(scene(&v.to_string()).validate().iter().any(|e| e.contains("zz")));
        let mut v: serde_json::Value = serde_json::from_str(VARS).unwrap();
        v["objects"][2]["x_range"] = serde_json::json!([5, 1]);
        assert!(scene(&v.to_string()).validate().iter().any(|e| e.contains("min < max")));
        let mut v: serde_json::Value = serde_json::from_str(VARS).unwrap();
        v["objects"][6]["s_range"] = serde_json::json!(["2*pi", "pi"]);
        assert!(scene(&v.to_string()).validate().iter().any(|e| e.contains("min < max")));
        // numbers stay numbers through a round trip
        let s = scene(VARS);
        let back = serde_json::to_value(&s).unwrap();
        assert_eq!(back["objects"][2]["x_range"], serde_json::json!([0.0, "hi"]));
    }

    #[test]
    fn square_wave_from_sign_and_sin() {
        let mut v: serde_json::Value = serde_json::from_str(VARS).unwrap();
        v["objects"][1]["expr"] = "sign(sin(x))*min(a, 2)".into();
        let s = scene(&v.to_string());
        assert!(s.validate().is_empty(), "{:?}", s.validate());
        let p = path_pts(&frame(&s, 0.0), "g");
        assert!(p.iter().any(|q| (q[1] - 400.0).abs() < 0.1) && p.iter().any(|q| (q[1] - 600.0).abs() < 0.1));
    }
}
