//! Tier 2 `network` (toolset graph): a general node/edge primitive with automatic layout. The layouts (`layout_circular`,
//! deterministic `layout_force`), the edge geometry (`edge_segments`: `order` 1-3 parallel lines for bonds) and the
//! drawing (`draw_graph`, driven by `NodeSpec`/`EdgeSpec`) are public so other tools (chemistry: atoms and bonds) can
//! reuse them. The graph algorithms (degrees, components, has_cycle, Dijkstra, Kruskal MST, BFS) are pure functions
//! on index lists. Built ONLY from tier-1 tools (`shape_circle`, `shape_segment`, `shape_arrow`, `text_add`,
//! `group_create`, `anim_draw`, `anim_fade_in`).
use super::build::*;
use super::linear::want_id;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::{call_nested, ToolDef};
use crate::scene::{action_span, arr};
use crate::session::Session;
use crate::tool;
use serde_json::{json, Map, Value};
use std::f64::consts::TAU;

pub type P2 = (f64, f64);

// ---------------------------------------------------------------- specs

/// One node: its id (unique), the label drawn inside it, a colour role (or hex), a radius in pixels and an optional
/// fixed position (the "manual" layout).
#[derive(Debug, Clone, PartialEq)]
pub struct NodeSpec {
    pub id: String,
    pub label: String,
    pub color: String,
    pub r: f64,
    pub at: Option<P2>,
}

/// One edge between node indices; `order` 1-3 draws that many parallel lines (single/double/triple bond).
#[derive(Debug, Clone, PartialEq)]
pub struct EdgeSpec {
    pub from: usize,
    pub to: usize,
    pub weight: Option<f64>,
    pub order: u8,
    pub color: Option<String>,
    pub dashed: bool,
}

/// One step of a highlight, drawn in colour role `good`, one after the other.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// Edge index; `from` is the node the stroke starts at (so a path is drawn in walking direction).
    Edge { edge: usize, from: usize },
    Node(usize),
}

/// Options for `draw_graph`.
#[derive(Debug, Clone)]
pub struct DrawOpts {
    pub directed: bool,
    pub show_weights: bool,
    pub t0: f64,
    pub t_highlight: f64,
    pub steps: Vec<Step>,
    pub caller: String,
    /// true: plain flat nodes (no shadow / 2.5D look); false: nodes get a raised look with a soft drop shadow.
    pub flat: bool,
}

// ---------------------------------------------------------------- pure algorithms

/// Degree of every node (an edge counts once at each end; a self-loop counts twice).
pub fn degrees(n: usize, edges: &[(usize, usize)]) -> Vec<usize> {
    let mut d = vec![0; n];
    for &(a, b) in edges {
        d[a] += 1;
        d[b] += 1;
    }
    d
}

fn find(p: &mut [usize], x: usize) -> usize {
    let mut r = x;
    while p[r] != r {
        r = p[r];
    }
    let mut c = x;
    while p[c] != r {
        let nx = p[c];
        p[c] = r;
        c = nx;
    }
    r
}

/// Number of connected components (edge directions ignored).
pub fn components(n: usize, edges: &[(usize, usize)]) -> usize {
    let mut p: Vec<usize> = (0..n).collect();
    let mut c = n;
    for &(a, b) in edges {
        let (ra, rb) = (find(&mut p, a), find(&mut p, b));
        if ra != rb {
            p[ra] = rb;
            c -= 1;
        }
    }
    c
}

/// Whether the graph has a cycle: undirected (a repeated edge or self-loop counts) or, with `directed`, a directed one.
pub fn has_cycle(n: usize, edges: &[(usize, usize)], directed: bool) -> bool {
    if !directed {
        let mut p: Vec<usize> = (0..n).collect();
        for &(a, b) in edges {
            let (ra, rb) = (find(&mut p, a), find(&mut p, b));
            if ra == rb {
                return true;
            }
            p[ra] = rb;
        }
        return false;
    }
    // Kahn: the nodes left after peeling sources lie on or behind a cycle
    let mut indeg = vec![0; n];
    for &(_, b) in edges {
        indeg[b] += 1;
    }
    let mut stack: Vec<usize> = (0..n).filter(|&i| indeg[i] == 0).collect();
    let mut seen = 0;
    while let Some(u) = stack.pop() {
        seen += 1;
        for &(a, b) in edges {
            if a == u {
                indeg[b] -= 1;
                if indeg[b] == 0 {
                    stack.push(b);
                }
            }
        }
    }
    seen < n
}

/// Shortest path src -> dst by weight (Dijkstra; edges without a weight count 1, so an unweighted graph gives the
/// fewest-edges path). Returns the node path and its length, `None` when dst is unreachable. Weights must be >= 0.
/// Ties are broken deterministically (lowest index first).
pub fn shortest_path(n: usize, edges: &[(usize, usize, f64)], directed: bool, src: usize, dst: usize) -> Option<(Vec<usize>, f64)> {
    let mut dist = vec![f64::INFINITY; n];
    let mut prev: Vec<Option<usize>> = vec![None; n];
    let mut done = vec![false; n];
    dist[src] = 0.0;
    loop {
        let mut u = None;
        for i in 0..n {
            if !done[i] && dist[i].is_finite() && u.is_none_or(|j: usize| dist[i] < dist[j]) {
                u = Some(i);
            }
        }
        let Some(u) = u else { break };
        done[u] = true;
        if u == dst {
            break;
        }
        for &(a, b, w) in edges {
            let v = if a == u { b } else if !directed && b == u { a } else { continue };
            if dist[u] + w < dist[v] - 1e-12 {
                dist[v] = dist[u] + w;
                prev[v] = Some(u);
            }
        }
    }
    if !dist[dst].is_finite() {
        return None;
    }
    let mut path = vec![dst];
    while let Some(p) = prev[*path.last().unwrap()] {
        path.push(p);
    }
    path.reverse();
    Some((path, dist[dst]))
}

/// Minimum spanning forest by Kruskal: the chosen edge indices (in the order they were taken) and the total weight.
pub fn mst(n: usize, edges: &[(usize, usize, f64)]) -> (Vec<usize>, f64) {
    let mut order: Vec<usize> = (0..edges.len()).collect();
    order.sort_by(|&i, &j| edges[i].2.partial_cmp(&edges[j].2).unwrap_or(std::cmp::Ordering::Equal));
    let mut p: Vec<usize> = (0..n).collect();
    let (mut chosen, mut total) = (vec![], 0.0);
    for i in order {
        let (a, b, w) = edges[i];
        let (ra, rb) = (find(&mut p, a), find(&mut p, b));
        if ra != rb {
            p[ra] = rb;
            chosen.push(i);
            total += w;
        }
    }
    (chosen, total)
}

/// Breadth-first visit order from `start` (neighbours in node-index order; only reachable nodes).
pub fn bfs_order(n: usize, edges: &[(usize, usize)], directed: bool, start: usize) -> Vec<usize> {
    let mut adj: Vec<Vec<usize>> = vec![vec![]; n];
    for &(a, b) in edges {
        adj[a].push(b);
        if !directed {
            adj[b].push(a);
        }
    }
    for l in &mut adj {
        l.sort_unstable();
        l.dedup();
    }
    let mut seen = vec![false; n];
    seen[start] = true;
    let mut out = vec![];
    let mut q = std::collections::VecDeque::from([start]);
    while let Some(u) = q.pop_front() {
        out.push(u);
        for &v in &adj[u] {
            if !seen[v] {
                seen[v] = true;
                q.push_back(v);
            }
        }
    }
    out
}

// ---------------------------------------------------------------- layouts

/// Nodes equally spaced on a circle (first at the top, then clockwise on screen), centred in `rect` = [x, y, w, h]
/// with `margin` pixels kept free. A single node sits in the centre.
pub fn layout_circular(n: usize, rect: [f64; 4], margin: f64) -> Vec<P2> {
    let (cx, cy) = (rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0);
    if n == 1 {
        return vec![(cx, cy)];
    }
    let r = ((rect[2].min(rect[3])) / 2.0 - margin).max(10.0);
    (0..n).map(|i| {
        let a = -TAU / 4.0 + TAU * i as f64 / n as f64;
        (cx + r * a.cos(), cy + r * a.sin())
    }).collect()
}

/// Deterministic Fruchterman-Reingold: starts from the circular layout, runs `iters` fixed steps with a linearly
/// cooling temperature (no randomness), then scales the result uniformly to fill `rect` less `margin` and centres it.
pub fn layout_force(n: usize, edges: &[(usize, usize)], rect: [f64; 4], margin: f64, iters: usize) -> Vec<P2> {
    let mut pos = layout_circular(n, rect, margin);
    if n < 2 {
        return pos;
    }
    let (w, h) = (rect[2], rect[3]);
    let k = (w * h / n as f64).sqrt();
    let t0 = w.min(h) / 8.0;
    for it in 0..iters {
        let temp = t0 * (1.0 - it as f64 / iters as f64) + 0.01;
        let mut disp = vec![(0.0, 0.0); n];
        for i in 0..n {
            for j in 0..n {
                if i == j {
                    continue;
                }
                let (mut dx, mut dy) = (pos[i].0 - pos[j].0, pos[i].1 - pos[j].1);
                let mut d = dx.hypot(dy);
                if d < 1e-9 {
                    dx = 1e-3 * (i as f64 - j as f64);
                    dy = 1e-3;
                    d = dx.hypot(dy);
                }
                let f = k * k / d;
                disp[i].0 += dx / d * f;
                disp[i].1 += dy / d * f;
            }
        }
        for &(a, b) in edges {
            if a == b {
                continue;
            }
            let (dx, dy) = (pos[a].0 - pos[b].0, pos[a].1 - pos[b].1);
            let d = dx.hypot(dy).max(1e-9);
            let f = d * d / k;
            disp[a].0 -= dx / d * f;
            disp[a].1 -= dy / d * f;
            disp[b].0 += dx / d * f;
            disp[b].1 += dy / d * f;
        }
        for i in 0..n {
            let d = disp[i].0.hypot(disp[i].1).max(1e-9);
            let s = d.min(temp) / d;
            pos[i].0 += disp[i].0 * s;
            pos[i].1 += disp[i].1 * s;
        }
    }
    fit_into(&pos, rect, margin)
}

/// Uniformly scales and centres `pos` so its bounding box fills `rect` less `margin`.
pub fn fit_into(pos: &[P2], rect: [f64; 4], margin: f64) -> Vec<P2> {
    let (x0, x1) = pos.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.0), a.1.max(p.0)));
    let (y0, y1) = pos.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.1), a.1.max(p.1)));
    let (iw, ih) = ((rect[2] - 2.0 * margin).max(1.0), (rect[3] - 2.0 * margin).max(1.0));
    let (bw, bh) = ((x1 - x0).max(1e-9), (y1 - y0).max(1e-9));
    let s = (iw / bw).min(ih / bh);
    let (cx, cy) = (rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0);
    pos.iter().map(|p| (cx + (p.0 - (x0 + x1) / 2.0) * s, cy + (p.1 - (y0 + y1) / 2.0) * s)).collect()
}

// ---------------------------------------------------------------- edge geometry

/// The drawn segments of an edge between circles (`pa`, radius `ra`) and (`pb`, `rb`): `order` parallel lines `gap`
/// pixels apart, each trimmed to the circle outlines (plus `pad`), all pointing from a to b.
pub fn edge_segments(pa: P2, ra: f64, pb: P2, rb: f64, order: u8, gap: f64, pad: f64) -> Vec<(P2, P2)> {
    let (dx, dy) = (pb.0 - pa.0, pb.1 - pa.1);
    let len = dx.hypot(dy).max(1e-9);
    let (ux, uy) = (dx / len, dy / len);
    let (nx, ny) = (-uy, ux);
    (0..order).map(|i| {
        let off = (i as f64 - (order as f64 - 1.0) / 2.0) * gap;
        let ta = ((ra + pad).powi(2) - off * off).max(0.0).sqrt();
        let tb = ((rb + pad).powi(2) - off * off).max(0.0).sqrt();
        ((pa.0 + nx * off + ux * ta, pa.1 + ny * off + uy * ta), (pb.0 + nx * off - ux * tb, pb.1 + ny * off - uy * tb))
    }).collect()
}

fn rj(p: P2) -> Value {
    json!([(p.0 * 100.0).round() / 100.0, (p.1 * 100.0).round() / 100.0])
}
fn rt(t: f64) -> f64 {
    (t * 1000.0).round() / 1000.0
}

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
        call_nested(s, self.caller, tool, json!({"target": target, "start": rt(start), "duration": rt(dur)}))?;
        Ok(())
    }
}

/// The loop drawn for a self-loop edge on the node at `p` (radius `r`): a circle of radius `lr` that touches the node
/// and leaves it at `dir` (a unit vector), as a polyline starting and ending on the node's rim (the end stops a few
/// pixels short for the arrowhead when `pad` > 0). Returns (points, label position).
pub fn loop_shape(p: P2, r: f64, dir: P2, pad: f64) -> (Vec<P2>, P2) {
    let lr = (0.75 * r).max(16.0);
    let d = r + 0.4 * lr;
    let centre = (p.0 + dir.0 * d, p.1 + dir.1 * d);
    let back = (p.1 - centre.1).atan2(p.0 - centre.0);
    let alpha = ((lr * lr + d * d - r * r) / (2.0 * lr * d)).clamp(-1.0, 1.0).acos();
    let (a0, a1) = (back + alpha, back + std::f64::consts::TAU - alpha - pad / lr);
    let pts: Vec<P2> = (0..=40).map(|k| {
        let a = a0 + (a1 - a0) * k as f64 / 40.0;
        (centre.0 + lr * a.cos(), centre.1 + lr * a.sin())
    }).collect();
    (pts, (centre.0 + dir.0 * (lr + 14.0), centre.1 + dir.1 * (lr + 14.0)))
}

/// Outward direction (unit) for the `k`-th self-loop on node `i`: away from the centroid of the nodes (up when alone),
/// turned by 70 degrees per further loop on the same node.
fn loop_dir(pos: &[P2], i: usize, k: usize) -> P2 {
    let (cx, cy) = (pos.iter().map(|p| p.0).sum::<f64>() / pos.len() as f64, pos.iter().map(|p| p.1).sum::<f64>() / pos.len() as f64);
    let (dx, dy) = (pos[i].0 - cx, pos[i].1 - cy);
    let l = dx.hypot(dy);
    let (ux, uy) = if l < 1e-6 { (0.0, -1.0) } else { (dx / l, dy / l) };
    let t = k as f64 * 70f64.to_radians();
    (ux * t.cos() - uy * t.sin(), ux * t.sin() + uy * t.cos())
}

/// Draws the graph (nodes at `pos`, edges, optional weight labels) and animates it; returns the created ids (in the
/// order made) and the time the last animation ends. Ids: `<base>_n<i>` nodes, `<base>_t<i>` labels, `<base>_e<j>`
/// (and `_e<j>_2`, `_e<j>_3` for further bond lines) edges, `<base>_w<j>` weights, `<base>_h<k>` highlight strokes.
pub fn draw_graph(s: &mut Session, base: &str, nodes: &[NodeSpec], pos: &[P2], edges: &[EdgeSpec], o: &DrawOpts) -> Result<(Vec<String>, f64)> {
    let mut mk = Maker { ids: vec![], caller: &o.caller };
    let mut end = o.t0;
    let (gap, pad) = (9.0, if o.directed { 3.0 } else { 0.0 });
    let tool = if o.directed { "shape_arrow" } else { "shape_segment" };
    let mut loops_at = vec![0usize; nodes.len()];
    let mut loop_of: Vec<Option<(Vec<P2>, P2)>> = vec![None; edges.len()];
    for (j, e) in edges.iter().enumerate() {
        if e.from == e.to {
            let k = loops_at[e.from];
            loops_at[e.from] += 1;
            loop_of[j] = Some(loop_shape(pos[e.from], nodes[e.from].r, loop_dir(pos, e.from, k), if o.directed { 5.0 } else { 0.0 }));
        }
    }
    for (j, e) in edges.iter().enumerate() {
        let col = e.color.clone().unwrap_or_else(|| "muted".into());
        let mut style = json!({"color": col, "width": 3});
        if e.dashed {
            style["dash"] = json!("dashed");
        }
        if let Some((pts, _)) = &loop_of[j] {
            let id = format!("{}_e{}", base, j + 1);
            let mut args = json!({"points": pts.iter().map(|p| rj(*p)).collect::<Vec<_>>(), "style": style});
            if o.directed {
                args["arrow"] = json!("end");
            }
            mk.make(s, "shape_polyline", id.clone(), args)?;
            mk.anim(s, "anim_draw", &id, o.t0 + 0.05 * (j % 8) as f64, 0.6)?;
            end = end.max(o.t0 + 0.65);
            continue;
        }
        let segs = edge_segments(pos[e.from], nodes[e.from].r, pos[e.to], nodes[e.to].r, e.order, gap, pad);
        for (m, (p, q)) in segs.iter().enumerate() {
            let id = if m == 0 { format!("{}_e{}", base, j + 1) } else { format!("{}_e{}_{}", base, j + 1, m + 1) };
            mk.make(s, tool, id.clone(), json!({"from": rj(*p), "to": rj(*q), "style": style}))?;
            mk.anim(s, "anim_draw", &id, o.t0 + 0.05 * (j % 8) as f64, 0.6)?;
        }
        end = end.max(o.t0 + 0.65);
    }
    for (i, nd) in nodes.iter().enumerate() {
        let id = format!("{}_n{}", base, i + 1);
        let mut nst = json!({"color": nd.color, "fill": nd.color, "fill_opacity": 0.25, "width": 3.5});
        if !o.flat {
            nst["preset"] = json!("raised");
            nst["shadow"] = json!({"dx": 0, "dy": 7, "blur": 12, "opacity": 0.5});
        }
        mk.make(s, "shape_circle", id.clone(), json!({"center": rj(pos[i]), "radius": nd.r, "style": nst}))?;
        mk.anim(s, "anim_fade_in", &id, o.t0, 0.5)?;
        let tid = format!("{}_t{}", base, i + 1);
        mk.make(s, "text_add", tid.clone(), json!({"text": nd.label, "at": rj((pos[i].0, pos[i].1 + 0.02 * nd.r)), "size": (nd.r * 0.95).clamp(14.0, 30.0), "align": "center", "style": {"color": "primary"}}))?;
        mk.anim(s, "anim_fade_in", &tid, o.t0, 0.5)?;
        end = end.max(o.t0 + 0.5);
    }
    if o.show_weights {
        for (j, e) in edges.iter().enumerate() {
            let Some(w) = e.weight else { continue };
            if let Some((_, lp)) = &loop_of[j] {
                let id = format!("{}_w{}", base, j + 1);
                mk.make(s, "text_add", id.clone(), json!({"text": n(w), "at": rj(*lp), "size": 20, "align": "center", "style": {"color": "accent"}}))?;
                mk.anim(s, "anim_fade_in", &id, o.t0 + 0.4, 0.5)?;
                end = end.max(o.t0 + 0.9);
                continue;
            }
            let (a, b) = (pos[e.from], pos[e.to]);
            let len = (b.0 - a.0).hypot(b.1 - a.1).max(1e-9);
            let (mut nx, mut ny) = (-(b.1 - a.1) / len, (b.0 - a.0) / len);
            if ny > 0.0 || (ny == 0.0 && nx < 0.0) {
                nx = -nx;
                ny = -ny;
            }
            let off = 17.0 + (e.order as f64 - 1.0) * gap / 2.0;
            let id = format!("{}_w{}", base, j + 1);
            mk.make(s, "text_add", id.clone(), json!({"text": n(w), "at": rj(((a.0 + b.0) / 2.0 + nx * off, (a.1 + b.1) / 2.0 + ny * off)), "size": 20, "align": "center", "style": {"color": "accent"}}))?;
            mk.anim(s, "anim_fade_in", &id, o.t0 + 0.4, 0.5)?;
            end = end.max(o.t0 + 0.9);
        }
    }
    let mut t = o.t_highlight;
    for (k, st) in o.steps.iter().enumerate() {
        match st {
            Step::Edge { edge, from } => {
                let e = &edges[*edge];
                if let Some((pts, _)) = &loop_of[*edge] {
                    let id = format!("{}_h{}", base, k + 1);
                    let mut args = json!({"points": pts.iter().map(|p| rj(*p)).collect::<Vec<_>>(), "style": {"color": "good", "width": 6}});
                    if o.directed {
                        args["arrow"] = json!("end");
                    }
                    mk.make(s, "shape_polyline", id.clone(), args)?;
                    mk.anim(s, "anim_draw", &id, t, 0.45)?;
                    end = end.max(t + 0.5);
                    t += 0.5;
                    continue;
                }
                let (a, b) = if *from == e.from { (e.from, e.to) } else { (e.to, e.from) };
                let segs = edge_segments(pos[a], nodes[a].r, pos[b], nodes[b].r, e.order, gap, pad);
                for (m, (p, q)) in segs.iter().enumerate() {
                    let id = if m == 0 { format!("{}_h{}", base, k + 1) } else { format!("{}_h{}_{}", base, k + 1, m + 1) };
                    let tl = if o.directed && a != e.from { "shape_segment" } else { tool };
                    mk.make(s, tl, id.clone(), json!({"from": rj(*p), "to": rj(*q), "style": {"color": "good", "width": 6}}))?;
                    mk.anim(s, "anim_draw", &id, t, 0.45)?;
                }
            }
            Step::Node(i) => {
                let id = format!("{}_h{}", base, k + 1);
                mk.make(s, "shape_circle", id.clone(), json!({"center": rj(pos[*i]), "radius": nodes[*i].r + 6.0, "style": {"color": "good", "width": 5}}))?;
                mk.anim(s, "anim_fade_in", &id, t, 0.4)?;
            }
        }
        end = end.max(t + 0.5);
        t += 0.5;
    }
    Ok((mk.ids, end))
}

// ---------------------------------------------------------------- args

#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NetworkArgs {
        /// Wanted id (letters, digits, `_`); generated when absent.
        pub id: Option<String>,
        /// Friendly name shown in the UI.
        pub label: Option<String>,
        /// "2.5d" (default: raised nodes with a soft drop shadow) or "flat" (plain nodes, no shadow).
        pub style: Option<String>,
        /// Id of an existing group to add the result to.
        pub group: Option<String>,
        /// true: also append a default reveal (create) at the end of the timeline.
        pub reveal: Option<bool>,
        /// Nodes: ids/labels (strings) or objects {id, label?, color?, r?, at?} (at = pixel position for layout "manual").
        nodes: Vec<Value>,
        /// Edges: [from, to], [from, to, weight] or objects {from, to, weight?, order?, color?, dashed?} (order 1-3 draws parallel lines).
        edges: Option<Vec<Value>>,
        /// Draw arrowheads (default false).
        directed: Option<bool>,
        /// "circular" (default) | "force" (deterministic Fruchterman-Reingold) | "manual" (nodes carry `at`).
        layout: Option<String>,
        /// Area [x, y, w, h] in pixels the layout fills (default [160, 100, 960, 540]).
        rect: Option<[f64; 4]>,
        /// Highlight in colour role good: {path: [ids], edges: [[a, b]], nodes: [ids], shortest: [src, dst]}.
        highlight: Option<Value>,
        /// Highlight the minimum spanning tree (Kruskal).
        mst: Option<bool>,
        /// Return the breadth-first visit order from this node.
        bfs: Option<String>,
        /// Write the edge weights (default true when any edge has one).
        show_weights: Option<bool>,
        /// Scene time the highlight starts (default 1.2 s after the graph starts).
        begin: Option<f64>,
}
impl NetworkArgs {
    pub fn common(&self) -> Common {
        Common { id: self.id.clone(), label: self.label.clone(), style: None, group: self.group.clone(), reveal: self.reveal }
    }
}

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("network", "graph", 2, "A general node/edge graph with automatic layout, in pixel coordinates (`rect`, default [160, 100, 960, 540]; at most 40 nodes). `nodes`: ids (strings) or {id, label?, color?, r?, at?} (colour role or hex, radius in pixels); `edges`: [from, to], [from, to, weight] or {from, to, weight?, order?, color?, dashed?}; `order` 1-3 draws a single/double/triple line (bonds). `directed` adds arrowheads. `layout`: \"circular\" (default, equal spacing), \"force\" (Fruchterman-Reingold from the circular start with fixed iterations: deterministic, never random) or \"manual\" (every node has `at`). `highlight` is drawn in colour `good`, stroke by stroke after `begin`: {path: [ids]}, {edges: [[a, b]], nodes: [ids]} or {shortest: [src, dst]} (Dijkstra by weight, fewest edges when unweighted); `mst: true` highlights the minimum spanning tree. `show_weights` writes the weights beside the edges. A self-loop edge [a, a] is drawn as a loop on the node (with an arrowhead when `directed`, and its weight label outside it). `style`: \"2.5d\" (default: raised nodes with a soft drop shadow) or \"flat\" (plain nodes, no shadow). Returns data {nodes, edges, degrees: {id: deg}, components, has_cycle, positions: {id: [x, y]}, shortest: {path, length} (with highlight.shortest), mst: {edges, total_weight} (with mst), bfs: [ids] (with bfs), start, end}. Ids: <id>_n<i> nodes, <id>_t<i> labels, <id>_e<j> edges (<id>_e<j>_2.. further bond lines), <id>_w<j> weights, <id>_h<k> highlight strokes; the whole drawing is group <id>.", NetworkArgs, r#"{"nodes":["a","b","c"],"edges":[["a","b",2],["b","c",3],["a","c",7]],"layout":"force","highlight":{"shortest":["a","c"]}}"#, network)]
}

// ---------------------------------------------------------------- parsing

fn id_of(v: &Value) -> Result<String> {
    match v {
        Value::String(s) if !s.is_empty() => Ok(s.clone()),
        Value::Number(x) => Ok(x.to_string()),
        _ => Err(ToolError(format!("a node id must be a non-empty string or number, got {v}"))),
    }
}

fn point_of(v: &Value, what: &str) -> Result<P2> {
    match v.as_array().map(|a| a.iter().map(Value::as_f64).collect::<Vec<_>>()).as_deref() {
        Some([Some(x), Some(y)]) if x.is_finite() && y.is_finite() => Ok((*x, *y)),
        _ => Err(ToolError(format!("{what} must be [x, y], got {v}"))),
    }
}

fn parse_nodes(raw: &[Value]) -> Result<Vec<NodeSpec>> {
    let mut out: Vec<NodeSpec> = vec![];
    for v in raw {
        let nd = if let Value::Object(m) = v {
            let id = id_of(m.get("id").ok_or_else(|| ToolError(format!("node object {v} needs an `id`")))?)?;
            let r = match m.get("r") {
                None | Some(Value::Null) => 24.0,
                Some(x) => x.as_f64().filter(|r| r.is_finite() && (4.0..=120.0).contains(r)).ok_or_else(|| ToolError(format!("node `{id}`: r must be a number from 4 to 120")))?,
            };
            let at = match m.get("at") {
                None | Some(Value::Null) => None,
                Some(p) => Some(point_of(p, &format!("node `{id}` at"))?),
            };
            let label = match m.get("label") {
                None | Some(Value::Null) => id.clone(),
                Some(Value::String(s)) => s.clone(),
                Some(x) => x.to_string(),
            };
            let color = m.get("color").and_then(Value::as_str).unwrap_or("a").to_string();
            for k in m.keys() {
                if !["id", "label", "color", "r", "at"].contains(&k.as_str()) {
                    return Err(ToolError(format!("node `{id}`: unknown field `{k}` (id, label, color, r, at)")));
                }
            }
            NodeSpec { id, label, color, r, at }
        } else {
            let id = id_of(v)?;
            NodeSpec { label: id.clone(), id, color: "a".into(), r: 24.0, at: None }
        };
        if out.iter().any(|o| o.id == nd.id) {
            return Err(ToolError(format!("duplicate node id `{}`", nd.id)));
        }
        out.push(nd);
    }
    Ok(out)
}

fn parse_edges(raw: &[Value], nodes: &[NodeSpec]) -> Result<Vec<EdgeSpec>> {
    let idx = |v: &Value| -> Result<usize> {
        let id = id_of(v)?;
        nodes.iter().position(|n| n.id == id).ok_or_else(|| ToolError(format!("edge to unknown node `{id}` (nodes: {})", nodes.iter().map(|n| n.id.as_str()).collect::<Vec<_>>().join(", "))))
    };
    let weight = |v: &Value| -> Result<f64> { v.as_f64().filter(|w| w.is_finite()).ok_or_else(|| ToolError(format!("edge weight must be a number, got {v}"))) };
    let mut out = vec![];
    for v in raw {
        let e = match v {
            Value::Array(a) if a.len() == 2 || a.len() == 3 => {
                let (from, to) = (idx(&a[0])?, idx(&a[1])?);
                let w = if a.len() == 3 { Some(weight(&a[2])?) } else { None };
                EdgeSpec { from, to, weight: w, order: 1, color: None, dashed: false }
            }
            Value::Object(m) => {
                for k in m.keys() {
                    if !["from", "to", "weight", "order", "color", "dashed"].contains(&k.as_str()) {
                        return Err(ToolError(format!("edge {v}: unknown field `{k}` (from, to, weight, order, color, dashed)")));
                    }
                }
                let get = |k: &str| m.get(k).filter(|x| !x.is_null());
                let (from, to) = (idx(get("from").ok_or_else(|| ToolError(format!("edge {v} needs `from`")))?)?, idx(get("to").ok_or_else(|| ToolError(format!("edge {v} needs `to`")))?)?);
                let order = match get("order") {
                    None => 1,
                    Some(x) => x.as_u64().filter(|o| (1..=3).contains(o)).ok_or_else(|| ToolError(format!("edge order must be 1, 2 or 3, got {x}")))? as u8,
                };
                EdgeSpec {
                    from,
                    to,
                    weight: get("weight").map(weight).transpose()?,
                    order,
                    color: get("color").and_then(Value::as_str).map(String::from),
                    dashed: get("dashed").and_then(Value::as_bool).unwrap_or(false),
                }
            }
            _ => return Err(ToolError(format!("an edge is [from, to], [from, to, weight] or an object, got {v}"))),
        };
        out.push(e);
    }
    Ok(out)
}

fn timeline_end_of(scene: &Value) -> f64 {
    arr(scene, "timeline").iter().map(|a| action_span(a).1).fold(0.0, f64::max)
}

// ---------------------------------------------------------------- entry

fn network(s: &mut Session, a: NetworkArgs) -> Result<Outcome> {
    let nodes = parse_nodes(&a.nodes)?;
    if nodes.is_empty() {
        return Err("network needs at least one node".into());
    }
    if nodes.len() > 40 {
        return Err(ToolError(format!("{} nodes: network draws at most 40", nodes.len())));
    }
    let edges = parse_edges(a.edges.as_deref().unwrap_or(&[]), &nodes)?;
    if edges.len() > 400 {
        return Err("at most 400 edges".into());
    }
    let directed = a.directed == Some(true);
    let layout = a.layout.clone().unwrap_or_else(|| "circular".into());
    if !["circular", "force", "manual"].contains(&layout.as_str()) {
        return Err(ToolError(format!("unknown layout `{layout}` (circular, force or manual)")));
    }
    if a.begin.is_some_and(|t| !(t.is_finite() && t >= 0.0)) {
        return Err("begin must be a time >= 0".into());
    }
    let rect = a.rect.unwrap_or([160.0, 100.0, 960.0, 540.0]);
    if !(rect.iter().all(|v| v.is_finite()) && rect[2] > 120.0 && rect[3] > 120.0) {
        return Err(ToolError(format!("rect {rect:?} must be [x, y, w, h] with w and h > 120")));
    }
    let n_nodes = nodes.len();
    let pairs: Vec<(usize, usize)> = edges.iter().map(|e| (e.from, e.to)).collect();
    let rmax = nodes.iter().map(|n| n.r).fold(0.0, f64::max);
    let margin = rmax + 16.0;
    let pos: Vec<P2> = match layout.as_str() {
        "circular" => layout_circular(n_nodes, rect, margin),
        "force" => layout_force(n_nodes, &pairs, rect, margin, 300),
        _ => {
            let mut v = vec![];
            for nd in &nodes {
                v.push(nd.at.ok_or_else(|| ToolError(format!("layout manual: node `{}` has no `at` [x, y]", nd.id)))?);
            }
            v
        }
    };
    let find_node = |v: &Value| -> Result<usize> {
        let id = id_of(v)?;
        nodes.iter().position(|n| n.id == id).ok_or_else(|| ToolError(format!("unknown node `{id}` (nodes: {})", nodes.iter().map(|n| n.id.as_str()).collect::<Vec<_>>().join(", "))))
    };
    let edge_between = |x: usize, y: usize| -> Option<usize> { edges.iter().position(|e| (e.from == x && e.to == y) || (!directed && e.from == y && e.to == x)) };
    let weighted: Vec<(usize, usize, f64)> = edges.iter().map(|e| (e.from, e.to, e.weight.unwrap_or(1.0))).collect();
    if let Some(e) = weighted.iter().find(|e| e.2 < 0.0) {
        if a.mst == Some(true) || a.highlight.as_ref().is_some_and(|h| h.get("shortest").is_some()) {
            return Err(ToolError(format!("negative weight {} (shortest and mst need weights >= 0 / finite)", e.2)));
        }
    }

    // highlight steps
    let mut steps: Vec<Step> = vec![];
    let mut warns: Vec<String> = vec![];
    let mut shortest_json = Value::Null;
    let mut mst_json = Value::Null;
    if let Some(h) = &a.highlight {
        let Some(hm) = h.as_object() else { return Err("highlight must be an object {path, edges, nodes, shortest}".into()) };
        for k in hm.keys() {
            if !["path", "edges", "nodes", "shortest"].contains(&k.as_str()) {
                return Err(ToolError(format!("unknown highlight field `{k}` (path, edges, nodes, shortest)")));
            }
        }
        let walk = |ids: &[usize], steps: &mut Vec<Step>| -> Result<()> {
            for (k, w) in ids.windows(2).enumerate() {
                let e = edge_between(w[0], w[1]).ok_or_else(|| ToolError(format!("highlight path: no edge from `{}` to `{}`", nodes[w[0]].id, nodes[w[1]].id)))?;
                if k == 0 {
                    steps.push(Step::Node(w[0]));
                }
                steps.push(Step::Edge { edge: e, from: w[0] });
                steps.push(Step::Node(w[1]));
            }
            Ok(())
        };
        if let Some(p) = hm.get("path") {
            let ids: Vec<usize> = p.as_array().ok_or("highlight.path must be a list of node ids")?.iter().map(&find_node).collect::<Result<_>>()?;
            if ids.len() == 1 {
                steps.push(Step::Node(ids[0]));
            }
            walk(&ids, &mut steps)?;
        }
        if let Some(es) = hm.get("edges") {
            for e in es.as_array().ok_or("highlight.edges must be a list of [a, b]")? {
                let pr = e.as_array().filter(|a| a.len() == 2).ok_or_else(|| ToolError(format!("highlight edge must be [a, b], got {e}")))?;
                let (x, y) = (find_node(&pr[0])?, find_node(&pr[1])?);
                let ei = edge_between(x, y).ok_or_else(|| ToolError(format!("highlight: no edge between `{}` and `{}`", nodes[x].id, nodes[y].id)))?;
                steps.push(Step::Edge { edge: ei, from: x });
            }
        }
        if let Some(ns) = hm.get("nodes") {
            for v in ns.as_array().ok_or("highlight.nodes must be a list of node ids")? {
                steps.push(Step::Node(find_node(v)?));
            }
        }
        if let Some(sp) = hm.get("shortest") {
            let pr = sp.as_array().filter(|a| a.len() == 2).ok_or("highlight.shortest must be [src, dst]")?;
            let (x, y) = (find_node(&pr[0])?, find_node(&pr[1])?);
            match shortest_path(n_nodes, &weighted, directed, x, y) {
                Some((path, len)) => {
                    walk(&path, &mut steps)?;
                    if path.len() == 1 {
                        steps.push(Step::Node(x));
                    }
                    shortest_json = json!({"path": path.iter().map(|&i| nodes[i].id.clone()).collect::<Vec<_>>(), "length": (len * 1e9).round() / 1e9});
                }
                None => warns.push(format!("no path from `{}` to `{}`", nodes[x].id, nodes[y].id)),
            }
        }
    }
    if a.mst == Some(true) {
        let (chosen, total) = mst(n_nodes, &weighted);
        for &i in &chosen {
            steps.push(Step::Edge { edge: i, from: edges[i].from });
        }
        mst_json = json!({"edges": chosen.iter().map(|&i| json!([nodes[edges[i].from].id, nodes[edges[i].to].id])).collect::<Vec<_>>(), "total_weight": (total * 1e9).round() / 1e9});
    }
    let bfs_json = match &a.bfs {
        Some(id) => {
            let st = find_node(&json!(id))?;
            json!(bfs_order(n_nodes, &pairs, directed, st).into_iter().map(|i| nodes[i].id.clone()).collect::<Vec<_>>())
        }
        None => Value::Null,
    };

    let c = a.common();
    let base = want_id(s, &c, "network")?;
    let flat = match a.style.as_deref().map(str::to_lowercase).as_deref() {
        None | Some("2.5d") | Some("25d") => false,
        Some("flat") => true,
        Some(o) => return Err(ToolError(format!("unknown style `{o}` (`2.5d` (default) or `flat`)"))),
    };
    let t0 = (timeline_end_of(s.scene()) * 100.0).round() / 100.0;
    let show_weights = a.show_weights.unwrap_or(edges.iter().any(|e| e.weight.is_some()));
    let opts = DrawOpts { directed, show_weights, t0, t_highlight: a.begin.unwrap_or(t0 + 1.4), steps, caller: "network".into(), flat };
    let deg = degrees(n_nodes, &pairs);
    let mut out = s.batch("network", |s| {
        let (ids, end) = draw_graph(s, &base, &nodes, &pos, &edges, &opts)?;
        let mut positions = Map::new();
        let mut dm = Map::new();
        for (i, nd) in nodes.iter().enumerate() {
            positions.insert(nd.id.clone(), rj(pos[i]));
            dm.insert(nd.id.clone(), json!(deg[i]));
        }
        let data = json!({
            "nodes": n_nodes, "edges": edges.len(), "degrees": dm, "components": components(n_nodes, &pairs),
            "has_cycle": has_cycle(n_nodes, &pairs, directed), "positions": positions,
            "shortest": shortest_json, "mst": mst_json, "bfs": bfs_json, "start": t0, "end": end,
        });
        let mut g = json!({"ids": ids, "id": base});
        if let Some(l) = &c.label {
            g["label"] = json!(l);
        }
        if let Some(gr) = &c.group {
            g["group"] = json!(gr);
        }
        if let Some(rv) = c.reveal {
            g["reveal"] = json!(rv);
        }
        let o = call_nested(s, "network", "group_create", g)?;
        let mut out = Outcome::new(format!("Network of {n_nodes} nodes and {} edges ({layout} layout) as group `{base}`", edges.len())).created(o.created);
        out.data = data;
        Ok(out)
    })?;
    out.warnings.extend(warns);
    Ok(out)
}
