//! Motion: `frame(scene, t)` is a pure function from IR + time to a display list.
use crate::display::{DisplayList, Item};
use crate::expr::Expr;
use crate::ir::{ActionKind, Kind, Object, Scene};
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
    )
}

/// (opacity, reveal) of an object at t, or None while hidden.
fn visibility(scene: &Scene, obj: &Object, t: f64) -> Option<(f32, f64)> {
    let mut best: Option<&crate::ir::Action> = None;
    for a in &scene.timeline {
        let target = match &a.kind {
            ActionKind::Create { target } | ActionKind::FadeIn { target } | ActionKind::FadeOut { target } => target,
            _ => continue,
        };
        if *target == obj.id && a.start <= t && best.map_or(true, |b| a.start >= b.start) {
            best = Some(a);
        }
    }
    let a = best?;
    let p = a.ease.apply(progress(t, a.start, a.duration));
    Some(match &a.kind {
        ActionKind::Create { .. } => {
            if is_stroke(&obj.kind) {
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
}

impl Frame {
    fn map(&self, x: f64, y: f64) -> [f32; 2] {
        let px = self.rect[0] + (x - self.xr[0]) / (self.xr[1] - self.xr[0]) * self.rect[2];
        let py = self.rect[1] + self.rect[3] - (y - self.yr[0]) / (self.yr[1] - self.yr[0]) * self.rect[3];
        [px as f32, py as f32]
    }
}

fn frame_of(scene: &Scene, on: &str) -> Option<Frame> {
    match scene.object(on).map(|o| &o.kind) {
        Some(Kind::Axes { x_range, y_range, rect }) => Some(Frame { rect: *rect, xr: *x_range, yr: *y_range }),
        _ => None,
    }
}

/// Sample `expr` over [a,b]; break into segments where y is non-finite or outside the y range.
fn sample(expr: &Expr, a: f64, b: f64, n: usize, fr: &Frame) -> Vec<Vec<[f32; 2]>> {
    let mut segs: Vec<Vec<[f32; 2]>> = Vec::new();
    let mut cur: Vec<[f32; 2]> = Vec::new();
    let (lo, hi) = (fr.yr[0], fr.yr[1]);
    for i in 0..=n {
        let x = a + (b - a) * (i as f64 / n as f64);
        match expr.eval(&[("x", x)]) {
            Ok(y) if y.is_finite() && y >= lo && y <= hi => cur.push(fr.map(x, y)),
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
    segs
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
        let mut part = vec![s[0]];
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
        out.push(Item::Path { id: String::new(), points, stroke: color.into(), width, opacity, closed: false, fill: None });
    }
}

fn fmt_num(v: f64) -> String {
    let s = format!("{:.4}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" || s.is_empty() { "0".into() } else { s.into() }
}

fn ticks(r: [f64; 3]) -> Vec<f64> {
    let k0 = (r[0] / r[2] - 1e-9).ceil() as i64;
    let k1 = (r[1] / r[2] + 1e-9).floor() as i64;
    (k0..=k1).map(|k| k as f64 * r[2]).collect()
}

/// A scene with every expression parsed (and derivatives built) once, at load.
/// Use this for repeated `frame_compiled` calls; `frame` compiles on each call.
#[derive(Debug, Clone)]
pub struct Compiled {
    pub scene: Scene,
    graphs: HashMap<String, Expr>,
    derivs: HashMap<String, Expr>,
    exprs: HashMap<String, Expr>,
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
            match &o.kind {
                Kind::Graph { .. } | Kind::DerivativeGraph { .. } => {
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
                Kind::Trace { x_from, x_to, .. } => {
                    add(x_from, &mut exprs);
                    add(x_to, &mut exprs);
                }
                _ => {}
            }
        }
        Compiled { scene, graphs, derivs, exprs }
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

pub fn frame_compiled(cp: &Compiled, t: f64) -> DisplayList {
    let scene = &cp.scene;
    let tv = tracker_values(scene, t);
    let vars: Vec<(&str, f64)> = tv.iter().map(|(k, v)| (k.as_str(), *v)).collect();
    let mut out: DisplayList = Vec::new();
    let ev = |s: &str| cp.exprs.get(s).and_then(|e| e.eval(&vars).ok()).filter(|v| v.is_finite());

    let (mut mark, mut prev) = (0usize, "");
    for obj in &scene.objects {
        for it in &mut out[mark..] {
            it.set_id(prev);
        }
        mark = out.len();
        prev = obj.id.as_str();
        let Some((op, rv)) = visibility(scene, obj, t) else { continue };
        let col = |d: &str| obj.color.clone().unwrap_or_else(|| d.to_string());
        let wid = |d: f32| obj.width.unwrap_or(d);
        match &obj.kind {
            Kind::Axes { x_range, y_range, rect } => {
                let fr = Frame { rect: *rect, xr: *x_range, yr: *y_range };
                let c = col("#8b93a1");
                let ay = 0.0f64.clamp(y_range[0], y_range[1]);
                let ax = 0.0f64.clamp(x_range[0], x_range[1]);
                let lines = vec![
                    vec![fr.map(x_range[0], ay), fr.map(x_range[1], ay)],
                    vec![fr.map(ax, y_range[0]), fr.map(ax, y_range[1])],
                ];
                push_paths(&mut out, reveal(lines, rv), &c, wid(2.0), op);
                if rv > 0.0 {
                    let o2 = op * rv as f32;
                    for x in ticks(*x_range) {
                        let p = fr.map(x, ay);
                        out.push(Item::Path { id: String::new(),
                            points: vec![[p[0], p[1] - 5.0], [p[0], p[1] + 5.0]],
                            stroke: c.clone(), width: 1.5, opacity: o2, closed: false, fill: None,
                        });
                        out.push(Item::Text { id: String::new(),
                            pos: [p[0], p[1] + 28.0], text: fmt_num(x), size: 20.0,
                            color: c.clone(), align: "center".into(), opacity: o2,
                        });
                    }
                    for y in ticks(*y_range) {
                        let p = fr.map(ax, y);
                        out.push(Item::Path { id: String::new(),
                            points: vec![[p[0] - 5.0, p[1]], [p[0] + 5.0, p[1]]],
                            stroke: c.clone(), width: 1.5, opacity: o2, closed: false, fill: None,
                        });
                        if y.abs() > 1e-9 {
                            out.push(Item::Text { id: String::new(),
                                pos: [p[0] - 12.0, p[1] + 7.0], text: fmt_num(y), size: 20.0,
                                color: c.clone(), align: "right".into(), opacity: o2,
                            });
                        }
                    }
                }
            }
            Kind::Graph { on, x_range, .. } | Kind::DerivativeGraph { on, x_range, .. } => {
                let (Some(fr), Some(e)) = (frame_of(scene, on), cp.graph(&obj.id)) else { continue };
                let (a, b) = x_range.map(|r| (r[0], r[1])).unwrap_or((fr.xr[0], fr.xr[1]));
                let d = if matches!(obj.kind, Kind::Graph { .. }) { "#58c4dd" } else { "#ff8a65" };
                push_paths(&mut out, reveal(sample(e, a, b, SAMPLES, &fr), rv), &col(d), wid(3.0), op);
            }
            Kind::Point { on, graph, x, y, radius } => {
                let Some(fr) = frame_of(scene, on) else { continue };
                let Some(px) = ev(x) else { continue };
                let py = match (graph, y) {
                    (Some(g), _) => cp.graph(g).and_then(|e| e.eval(&[("x", px)]).ok()),
                    (None, Some(y)) => ev(y),
                    _ => None,
                };
                let Some(py) = py.filter(|v| v.is_finite() && *v >= fr.yr[0] && *v <= fr.yr[1]) else { continue };
                out.push(Item::Circle { id: String::new(), c: fr.map(px, py), r: radius.unwrap_or(6.0), fill: col("#ffd166"), opacity: op });
            }
            Kind::Tangent { on, graph, x, length } => {
                let Some(fr) = frame_of(scene, on) else { continue };
                let (Some(x0), Some(g), Some(dg)) = (ev(x), cp.graph(graph), cp.derivs.get(graph)) else { continue };
                let (Ok(y0), Ok(m)) = (g.eval(&[("x", x0)]), dg.eval(&[("x", x0)])) else { continue };
                if !y0.is_finite() || !m.is_finite() {
                    continue;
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
                let (Some(fr), Some(g)) = (frame_of(scene, on), cp.graph(graph)) else { continue };
                let (Some(a), Some(b)) = (ev(x_from), ev(x_to)) else { continue };
                let (a, b) = (a.max(fr.xr[0]), b.min(fr.xr[1]));
                if b <= a {
                    continue;
                }
                let n = ((SAMPLES as f64 * (b - a) / (fr.xr[1] - fr.xr[0])).ceil() as usize).max(2);
                push_paths(&mut out, reveal(sample(g, a, b, n, &fr), rv), &col("#ff8a65"), wid(3.0), op);
            }
            Kind::Text { text, pos, size, align } => {
                out.push(Item::Text { id: String::new(),
                    pos: [pos[0] as f32, pos[1] as f32], text: text.clone(), size: *size,
                    color: col("#e8eaed"), align: align.clone().unwrap_or_else(|| "left".into()), opacity: op,
                });
            }
        }
    }
    for it in &mut out[mark..] {
        it.set_id(prev);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
