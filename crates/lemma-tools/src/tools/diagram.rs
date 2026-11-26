//! Diagram primitives: probability / decision trees, number-line jumps, column addition and subtraction.
//! Every part is its own object with a documented id, so steps can reveal a level or a column at a time.
use super::build::*;
use super::shape::{mk_point, mk_polyline, mk_segment, ArrowArg};
use super::text::{check_template, text_fields};
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::scene::{find_object, kind_of};
use crate::session::{Doc, Session};
use crate::tool;
use crate::types::{Color, Coord, Palette, StyleArgs};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// A branch probability: a number (0.5) or text ("1/2", "$\\frac12$").
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum ProbArg {
    Num(f64),
    Text(String),
}

/// One node below the root, reached by a branch.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Branch {
    /// Text at the node the branch leads to (TeX allowed between `$...$`). May be empty.
    pub label: String,
    /// Written on the branch into this node: a number or text such as "3/5".
    pub prob: Option<ProbArg>,
    /// Sub-branches (omit for a leaf).
    pub children: Option<Vec<Branch>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum TreeDir {
    Right,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Above,
    Below,
}

shape_args!(
    /// Tree diagram.
    TreeArgs {
        /// Text at the root (omit for none).
        root_label: Option<String>,
        /// The first-level branches; each may carry `children`, nested as deep as needed (at most 8 levels, 200 nodes).
        branches: Vec<Branch>,
        /// Canvas position [x, y] of the root (right) or of the top-left corner of the tree box.
        at: [f64; 2],
        /// Width of the tree box (root to the last level, or across the leaves when direction is down).
        width: f64,
        /// Height of the tree box.
        height: f64,
        /// right (default; levels left to right) | down (levels top to bottom).
        direction: Option<TreeDir>,
        /// Label font size (default from the scene audience).
        label_size: Option<f32>,
        /// true: write the product of the branch probabilities after each leaf label as "= p" (needs a prob on every branch; numbers or fractions like "3/5").
        leaf_products: Option<bool>,
    }
);

/// A hop on a number line. (`label` here is the text at the apex, so there is no separate friendly name.)
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct JumpArgs {
    /// Wanted id of the arc (default `jump1`, ...); the label gets `<id>_label`.
    pub id: Option<String>,
    /// Id of a layout_number_line.
    pub line: String,
    /// Start value.
    pub from: f64,
    /// End value (the arrowhead is here). Smaller than `from` jumps left.
    pub to: f64,
    /// Text at the apex (TeX allowed between `$...$`), for example "+20".
    pub label: Option<String>,
    /// above (default) | below the line.
    pub side: Option<Side>,
    /// Arc height in scene units (default: half the jump length, at most 120).
    pub height: Option<f64>,
    /// Label font size (default from the scene audience).
    pub label_size: Option<f32>,
    /// color, width, opacity, dash for the arc and its label.
    pub style: Option<StyleArgs>,
    /// Id of an existing group to add the arc and label to.
    pub group: Option<String>,
    /// true: also append default reveals at the end of the timeline.
    pub reveal: Option<bool>,
}
impl JumpArgs {
    fn common(&self) -> Common {
        Common { id: self.id.clone(), label: None, style: self.style.clone(), group: self.group.clone(), reveal: self.reveal }
    }
}

shape_args!(
    /// Column addition or subtraction.
    ColumnsArgs {
        /// First number (whole, 0 or more).
        a: u64,
        /// Second number (whole, 0 or more).
        b: u64,
        /// "+" or "-".
        op: String,
        /// Canvas centre [x, y] of the layout.
        at: [f64; 2],
        /// Digit size in scene units (default 56).
        size: Option<f32>,
    }
);

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!("diagram_tree", "layout", 1, "A probability or decision tree from nested branches {label, prob?, children?}: dots, branch lines, probability labels on the branches, node and leaf labels (TeX between $...$). Leaves are spread evenly across the box and parents sit centred on their children. Ids from the group `<id>` (default tree1), path = 1-based child indices joined by `_`, root = `0`: dot `<id>_n<path>` (root `<id>_n0`), label `<id>_t<path>`, branch into the node `<id>_e<path>`, its probability `<id>_p<path>`, leaf product `<id>_x<path>` (leaf_products). The reply data lists `levels` (ids per depth, for revealing level by level) and `paths` (for each node `nodes` and `edges` along the way from the root, for highlighting a path).", TreeArgs, r#"{"id":"coin","root_label":"Start","at":[160,140],"width":640,"height":400,"branches":[{"label":"H","prob":"1/2","children":[{"label":"HH","prob":"1/2"},{"label":"HT","prob":"1/2"}]},{"label":"T","prob":"1/2"}],"leaf_products":true}"#, diagram_tree),
        tool!("number_line_jump", "layout", 1, "A hop on a number line: an arc from one value to another with a tangent-aligned arrowhead at the destination (arrow end, so anim_draw draws it start to end) and an optional label at the apex. Ids: the arc `<id>` (default jump1, a polyline on the canvas) and the label `<id>_label`. The line must come from layout_number_line; both values must lie in its range.", JumpArgs, r#"{"line":"nl","from":38,"to":58,"label":"+20","side":"above"}"#, number_line_jump),
        tool!("layout_columns_addition", "layout", 1, "Column addition or subtraction of whole numbers with aligned digits, carry or borrow marks and a result row, one text object each. Ids from `<id>` (default col1); k counts columns from the right (0 = ones): digits `<id>_a<k>`, `<id>_b<k>`, result `<id>_r<k>`, operator `<id>_op`, rule `<id>_rule`. Addition: carry `<id>_c<k>` (the 1 over column k, from column k-1). Subtraction: borrowed ten `<id>_c<k>` (a small 1 before the top digit of column k) and the lent-from digit `<id>_l<k>` (the top digit minus one, small, above column k). The reply data `columns` lists the ids per column from the ones, so steps can reveal column by column.", ColumnsArgs, r#"{"a":27,"b":15,"op":"+","at":[640,360],"size":60}"#, layout_columns_addition),
    ]
}

// ---------------------------------------------------------------- shared helpers

#[allow(clippy::too_many_arguments)]
fn mk_text(d: &mut Doc, pal: &Palette, pc: &Common, id: String, text: &str, x: f64, y: f64, size: f32, align: &str, w: &mut Vec<String>) -> Result<String> {
    check_template(d, text)?;
    let at = [Coord::Num(x), Coord::Num(y)];
    let f = text_fields(d, None, &at, text, size, align, None, None)?;
    let mut c = pc.clone();
    c.id = Some(id);
    add_object(d, pal, &c, "txt", f, w, true)
}

/// Rough text width for placing neighbours (math between dollars counts as plain characters).
fn est_width(t: &str, size: f64) -> f64 {
    t.chars().filter(|c| *c != '$').count() as f64 * size * 0.58
}

fn with_color(c: &Common, role: &str) -> Common {
    let mut o = c.clone();
    let st = o.style.get_or_insert_with(StyleArgs::default);
    st.color.get_or_insert(Color(role.into()));
    o
}

// ---------------------------------------------------------------- diagram_tree

struct Node {
    path: Vec<usize>,
    label: String,
    prob: Option<ProbArg>,
    depth: usize,
    parent: Option<usize>,
    kids: Vec<usize>,
    cross: f64,
}

fn flatten(nodes: &mut Vec<Node>, b: &Branch, path: Vec<usize>, parent: usize) -> Result<()> {
    let depth = path.len();
    if depth > 8 {
        return Err(ToolError("a tree has at most 8 levels".into()));
    }
    if nodes.len() >= 200 {
        return Err(ToolError("a tree has at most 200 nodes".into()));
    }
    let idx = nodes.len();
    nodes.push(Node { path: path.clone(), label: b.label.clone(), prob: b.prob.clone(), depth, parent: Some(parent), kids: vec![], cross: 0.0 });
    nodes[parent].kids.push(idx);
    for (i, k) in b.children.iter().flatten().enumerate() {
        let mut p = path.clone();
        p.push(i + 1);
        flatten(nodes, k, p, idx)?;
    }
    Ok(())
}

fn assign_cross(nodes: &mut [Node], i: usize, next: &mut usize, leaves: usize) {
    let kids = nodes[i].kids.clone();
    if kids.is_empty() {
        nodes[i].cross = if leaves <= 1 { 0.5 } else { *next as f64 / (leaves - 1) as f64 };
        *next += 1;
        return;
    }
    for &k in &kids {
        assign_cross(nodes, k, next, leaves);
    }
    nodes[i].cross = (nodes[kids[0]].cross + nodes[*kids.last().unwrap()].cross) / 2.0;
}

fn tid(gid: &str, kind: &str, path: &[usize]) -> String {
    if path.is_empty() {
        format!("{gid}_{kind}0")
    } else {
        format!("{gid}_{kind}{}", path.iter().map(|p| p.to_string()).collect::<Vec<_>>().join("_"))
    }
}

fn prob_value(p: &ProbArg) -> Option<f64> {
    match p {
        ProbArg::Num(v) => Some(*v),
        ProbArg::Text(t) => {
            let t = t.trim();
            match t.split_once('/') {
                Some((a, b)) => {
                    let (a, b) = (a.trim().parse::<f64>().ok()?, b.trim().parse::<f64>().ok()?);
                    (b != 0.0).then_some(a / b)
                }
                None => t.parse().ok(),
            }
        }
    }
}

fn prob_text(p: &ProbArg) -> String {
    match p {
        ProbArg::Num(v) => fmt_num_short(*v),
        ProbArg::Text(t) => t.clone(),
    }
}

fn fmt_num_short(v: f64) -> String {
    let r = (v * 10000.0).round() / 10000.0;
    crate::types::fmt_num(r)
}

fn diagram_tree(s: &mut Session, a: TreeArgs) -> Result<Outcome> {
    if a.branches.is_empty() {
        return Err(ToolError("branches is empty: give at least one branch {label, prob?, children?}".into()));
    }
    if !(a.width.is_finite() && a.height.is_finite() && a.width > 10.0 && a.height > 10.0 && a.at.iter().all(|v| v.is_finite())) {
        return Err(ToolError("width and height must be > 10 and at must be finite".into()));
    }
    let down = a.direction == Some(TreeDir::Down);
    let (c, pal, mut w) = (a.common(), s.palette().clone(), vec![]);
    let products = a.leaf_products == Some(true);
    let mut nodes = vec![Node { path: vec![], label: a.root_label.clone().unwrap_or_default(), prob: None, depth: 0, parent: None, kids: vec![], cross: 0.0 }];
    for (i, b) in a.branches.iter().enumerate() {
        flatten(&mut nodes, b, vec![i + 1], 0)?;
    }
    let leaves = nodes.iter().filter(|n| n.kids.is_empty()).count();
    assign_cross(&mut nodes, 0, &mut 0, leaves);
    let max_depth = nodes.iter().map(|n| n.depth).max().unwrap_or(1).max(1);
    // products of branch probabilities along each path
    let mut prod = vec![1.0_f64; nodes.len()];
    if products {
        for i in 1..nodes.len() {
            let p = nodes[i].prob.as_ref().and_then(prob_value).ok_or_else(|| ToolError(format!("leaf_products needs a numeric prob on every branch; the branch at path {:?} has none (use numbers or fractions like \"3/5\")", nodes[i].path)))?;
            prod[i] = prod[nodes[i].parent.unwrap()] * p;
        }
    }
    let (gid, data, created, warn) = s.edit(|d| {
        let gid = want_id(d, &c, "tree")?;
        let size = a.label_size.unwrap_or_else(|| super::text::audience_sizes(&d.scene).caption);
        let sz = size as f64;
        let fr = frame_for(d, None)?;
        let pos = |n: &Node| -> [f64; 2] {
            let along = n.depth as f64 / max_depth as f64;
            if down { [a.at[0] + n.cross * a.width, a.at[1] + along * a.height] } else { [a.at[0] + along * a.width, a.at[1] + n.cross * a.height] }
        };
        let pc = part_common(&c, false);
        let mut kids: Vec<String> = vec![];
        let mut levels: Vec<Vec<String>> = vec![vec![]; max_depth + 1];
        let mut per_node: Vec<Vec<String>> = vec![vec![]; nodes.len()];
        let mut warn = vec![];
        let spacing = if leaves > 1 { (if down { a.width } else { a.height }) / (leaves - 1) as f64 } else { f64::INFINITY };
        if spacing < sz * 1.2 {
            warn.push(format!("leaves are {spacing:.0} units apart but labels are {sz:.0} high: give the tree more {}", if down { "width" } else { "height" }));
        }
        // lines first (drawn underneath), then dots, then texts
        let mut edge_ids = vec![];
        for (i, n) in nodes.iter().enumerate().skip(1) {
            let (p, q) = (pos(&nodes[n.parent.unwrap()]), pos(n));
            let mut ec = pc.clone();
            ec.id = Some(tid(&gid, "e", &n.path));
            let id = mk_segment(d, &pal, &ec, &fr.on, &fr.strs([p[0], -p[1]]), &fr.strs([q[0], -q[1]]), ArrowArg::None, &mut w, true)?;
            kids.push(id.clone());
            levels[n.depth].push(id.clone());
            per_node[i].push(id.clone());
            edge_ids.push(id);
        }
        for (i, n) in nodes.iter().enumerate() {
            let q = pos(n);
            let mut dc = pc.clone();
            dc.id = Some(tid(&gid, "n", &n.path));
            let id = mk_point(d, &pal, &dc, &fr.on, &fr.strs([q[0], -q[1]]), Some(6.0), &mut w, true)?;
            kids.push(id.clone());
            levels[n.depth].push(id.clone());
            per_node[i].insert(0, id);
        }
        for (i, n) in nodes.iter().enumerate() {
            let q = pos(n);
            let leaf = n.kids.is_empty();
            if !n.label.trim().is_empty() {
                // root: before the dot; leaf: past it; inner nodes: above (right) or beside (down)
                let (x, y, al) = match (down, i == 0, leaf) {
                    (false, true, _) => (q[0] - 16.0, q[1] + sz * 0.35, "right"),
                    (false, false, true) => (q[0] + 16.0, q[1] + sz * 0.35, "left"),
                    (false, false, false) => {
                        // on the side away from the incoming branch
                        let par_y = n.parent.map(|p| pos(&nodes[p])[1]).unwrap_or(q[1]);
                        if q[1] > par_y + 1e-9 { (q[0] - 10.0, q[1] + 14.0 + sz * 0.7, "right") } else { (q[0] - 10.0, q[1] - 14.0, "right") }
                    }
                    (true, true, _) => (q[0], q[1] - 18.0, "center"),
                    (true, false, true) => (q[0], q[1] + 20.0 + sz * 0.8, "center"),
                    (true, false, false) => (q[0] + 16.0, q[1] + sz * 0.35, "left"),
                };
                let id = mk_text(d, &pal, &pc, tid(&gid, "t", &n.path), &n.label, x, y, size, al, &mut w)?;
                kids.push(id.clone());
                levels[n.depth].push(id.clone());
                per_node[i].push(id);
            }
            if let (Some(p), Some(par)) = (&n.prob, n.parent) {
                let pp = pos(&nodes[par]);
                let (mx, my) = ((pp[0] + q[0]) / 2.0, (pp[1] + q[1]) / 2.0);
                let outward = if (if down { q[0] - pp[0] } else { q[1] - pp[1] }) > 1e-9 { 1.0 } else { -1.0 };
                let txt = prob_text(p);
                let (x, y, al) = if down {
                    (mx + outward * 12.0, my + sz * 0.35, if outward > 0.0 { "left" } else { "right" })
                } else {
                    (mx, if outward > 0.0 { my + sz + 4.0 } else { my - 12.0 }, "center")
                };
                let id = mk_text(d, &pal, &with_color(&pc, "accent"), tid(&gid, "p", &n.path), &txt, x, y, size * 0.85, al, &mut w)?;
                kids.push(id.clone());
                levels[n.depth].push(id.clone());
                per_node[i].push(id);
            }
            if products && leaf && i > 0 {
                let (x, y, al) = if down {
                    (q[0], q[1] + 20.0 + sz * 0.8 + sz * 1.1, "center")
                } else {
                    (q[0] + 16.0 + est_width(&n.label, sz) + 20.0, q[1] + sz * 0.35, "left")
                };
                let id = mk_text(d, &pal, &with_color(&pc, "good"), tid(&gid, "x", &n.path), &format!("= {}", fmt_num_short(prod[i])), x, y, size, al, &mut w)?;
                kids.push(id.clone());
                levels[n.depth].push(id.clone());
                per_node[i].push(id);
            }
        }
        // for highlighting: ids along the way from the root to each node
        let mut paths = BTreeMap::new();
        for (i, n) in nodes.iter().enumerate().skip(1) {
            let mut chain = vec![i];
            while let Some(p) = nodes[*chain.last().unwrap()].parent {
                chain.push(p);
            }
            chain.reverse();
            let ns: Vec<String> = chain.iter().map(|k| tid(&gid, "n", &nodes[*k].path)).collect();
            let es: Vec<String> = chain.iter().skip(1).map(|k| tid(&gid, "e", &nodes[*k].path)).collect();
            paths.insert(n.path.iter().map(|p| p.to_string()).collect::<Vec<_>>().join("_"), json!({"nodes": ns, "edges": es}));
        }
        let data = json!({"levels": levels, "paths": paths});
        let mut created = vec![gid.clone()];
        created.extend(kids.clone());
        let gid = finish_group(d, &c, "tree", kids, &mut w, gid)?;
        Ok((gid, data, created, warn))
    })?;
    w.extend(warn);
    Ok(done(format!("tree `{gid}`: {} nodes in {} levels (ids <id>_n/t/e/p<path>; see data.levels and data.paths)", nodes.len(), max_depth + 1), created, w).data(data))
}

// ---------------------------------------------------------------- number_line_jump

fn f(v: &Value) -> f64 {
    v.as_f64().or_else(|| v.as_str().and_then(|t| t.parse().ok())).unwrap_or(0.0)
}

fn number_line_jump(s: &mut Session, a: JumpArgs) -> Result<Outcome> {
    if !(a.from.is_finite() && a.to.is_finite()) || a.from == a.to {
        return Err(ToolError(format!("from and to must be different numbers, got {} and {}", a.from, a.to)));
    }
    let (c, pal, mut w) = (a.common(), s.palette().clone(), vec![]);
    let above = a.side != Some(Side::Below);
    let ids = s.edit(|d| {
        let o = find_object(&d.scene, &a.line).ok_or_else(|| ToolError(format!("unknown line `{}` (make one with layout_number_line)", a.line)))?;
        if kind_of(o) != "axes" {
            return Err(ToolError(format!("`{}` is a {}, not a number line", a.line, kind_of(o))));
        }
        let xr: Vec<f64> = o.get("x_range").and_then(Value::as_array).map(|v| v.iter().map(f).collect()).unwrap_or_default();
        let rect: Vec<f64> = o.get("rect").and_then(Value::as_array).map(|v| v.iter().map(f).collect()).unwrap_or_default();
        if xr.len() < 2 || rect.len() < 4 {
            return Err(ToolError(format!("`{}` has no range or rect", a.line)));
        }
        if a.from < xr[0] || a.from > xr[1] || a.to < xr[0] || a.to > xr[1] {
            return Err(ToolError(format!("from {} and to {} must lie in the line's range [{}, {}]", a.from, a.to, xr[0], xr[1])));
        }
        let px = |v: f64| rect[0] + (v - xr[0]) / (xr[1] - xr[0]) * rect[2];
        let y0 = rect[1] + rect[3] / 2.0;
        let (x0, x1) = (px(a.from), px(a.to));
        let h = a.height.unwrap_or(((x1 - x0).abs() / 2.0).min(120.0));
        if !(h.is_finite() && h > 0.0) {
            return Err(ToolError(format!("height {h} must be > 0")));
        }
        let up = if above { -1.0 } else { 1.0 };
        let fr = frame_for(d, None)?;
        // half an ellipse from `from` to `to`: x runs from x0 to x1, the arc leaves the line upward and comes down onto it
        let pts: Vec<[String; 2]> = (0..=48)
            .map(|i| {
                let t = std::f64::consts::PI * i as f64 / 48.0;
                let (x, y) = (x0 + (x1 - x0) * (1.0 - t.cos()) / 2.0, y0 + up * h * t.sin());
                fr.strs([x, -y])
            })
            .collect();
        let gid = want_id(d, &c, "jump")?;
        let mut ac = c.clone();
        ac.id = Some(gid.clone());
        ac.reveal = None;
        ac.group = None;
        let mut w2 = vec![];
        let aid = mk_polyline(d, &pal, &ac, &fr.on, &pts, false, ArrowArg::End, &mut w2, true)?;
        let mut out = vec![aid.clone()];
        if let Some(l) = &a.label {
            let size = a.label_size.unwrap_or_else(|| super::text::audience_sizes(&d.scene).caption);
            let apex = y0 + up * h;
            let y = if above { apex - 12.0 } else { apex + 12.0 + size as f64 * 0.75 };
            let mut lc = part_common(&c, false);
            lc.group = None;
            let lid = mk_text(d, &pal, &lc, format!("{aid}_label"), l, (x0 + x1) / 2.0, y, size, "center", &mut w2)?;
            out.push(lid);
        }
        if let Some(g) = &c.group {
            for id in &out {
                join_group(d, g, id)?;
            }
        }
        if c.reveal == Some(true) {
            for id in &out {
                push_reveal(d, id);
            }
        }
        w.extend(w2);
        Ok(out)
    })?;
    Ok(done(format!("jump `{}` from {} to {}{}", ids[0], a.from, a.to, if ids.len() > 1 { format!(" with label `{}`", ids[1]) } else { String::new() }), ids, w))
}

// ---------------------------------------------------------------- layout_columns_addition

fn digits(v: u64) -> Vec<u8> {
    // least significant first
    v.to_string().bytes().rev().map(|b| b - b'0').collect()
}

fn layout_columns_addition(s: &mut Session, a: ColumnsArgs) -> Result<Outcome> {
    let sub = match a.op.as_str() {
        "+" => false,
        "-" | "−" => true,
        o => return Err(ToolError(format!("op must be \"+\" or \"-\", got `{o}`"))),
    };
    if sub && a.a < a.b {
        return Err(ToolError(format!("{} - {} would be negative: put the larger number first", a.a, a.b)));
    }
    if !a.at.iter().all(|v| v.is_finite()) {
        return Err(ToolError("at must be finite".into()));
    }
    let size = a.size.unwrap_or(56.0);
    if !(size.is_finite() && (10.0..=300.0).contains(&size)) {
        return Err(ToolError(format!("size {size} must be between 10 and 300")));
    }
    if a.a > 999_999_999_999 || a.b > 999_999_999_999 {
        return Err(ToolError("numbers are limited to 12 digits".into()));
    }
    let res = if sub { a.a - a.b } else { a.a + a.b };
    let (da, db, dr) = (digits(a.a), digits(a.b), digits(res));
    let n = da.len().max(db.len()).max(dr.len());
    // marks per column
    let mut carry = vec![0u8; n + 1]; // addition: carry into column k
    let mut borrowed = vec![false; n]; // subtraction: column k borrows a ten
    let mut lent = vec![None::<u8>; n]; // subtraction: the shrunken top digit of a lending column
    if !sub {
        let mut cin = 0;
        for k in 0..n {
            let t = da.get(k).copied().unwrap_or(0) + db.get(k).copied().unwrap_or(0) + cin;
            cin = t / 10;
            carry[k + 1] = cin;
        }
    } else {
        let mut bin = 0u8;
        for k in 0..n {
            let top = da.get(k).copied().unwrap_or(0) as i16 - bin as i16;
            let low = db.get(k).copied().unwrap_or(0) as i16;
            if bin == 1 {
                lent[k] = Some(top.rem_euclid(10).max(0) as u8);
                if top < 0 {
                    lent[k] = Some((top + 10) as u8);
                }
            }
            let bo = top < low;
            borrowed[k] = bo;
            bin = bo as u8;
        }
    }
    let (c, pal, mut w) = (a.common(), s.palette().clone(), vec![]);
    let (gid, columns, created) = s.edit(|d| {
        let gid = want_id(d, &c, "col")?;
        let pc = part_common(&c, false);
        let sz = size as f64;
        let (cw, step) = (sz * 0.72, sz * 1.25);
        let m = n + 1; // one more column on the left for the operator
        let xk = |k: usize| a.at[0] + ((m as f64 - 1.0) / 2.0 - k as f64) * cw;
        let (ya, yb) = (a.at[1] - step * 0.5 + sz * 0.35, a.at[1] + step * 0.5 + sz * 0.35);
        let (yr, yrule, yc) = (yb + step * 1.05, yb + sz * 0.3, if sub { ya - sz * 1.7 } else { ya - step * 0.8 });
        let small = size * 0.55;
        let mut kids = vec![];
        let mut cols: Vec<Vec<String>> = vec![vec![]; n];
        let put = |d: &mut Doc, w: &mut Vec<String>, id: String, text: String, x: f64, y: f64, sz: f32, col: Option<(usize, &str)>, c2: &Common, kids: &mut Vec<String>, cols: &mut Vec<Vec<String>>, k: usize| -> Result<()> {
            let c3 = match col {
                Some((_, role)) => with_color(c2, role),
                None => c2.clone(),
            };
            let id = mk_text(d, &pal, &c3, id, &text, x, y, sz, "center", w)?;
            kids.push(id.clone());
            if k < n {
                cols[k].push(id);
            }
            Ok(())
        };
        for k in 0..n {
            if !sub && k > 0 && carry[k] == 1 && (k < da.len() || k < db.len()) {
                put(d, &mut w, format!("{gid}_c{k}"), "1".into(), xk(k), yc, small, Some((k, "accent")), &pc, &mut kids, &mut cols, k)?;
            }
            if sub {
                if let Some(v) = lent[k] {
                    put(d, &mut w, format!("{gid}_l{k}"), v.to_string(), xk(k), yc, small, Some((k, "accent")), &pc, &mut kids, &mut cols, k)?;
                }
                if borrowed[k] {
                    put(d, &mut w, format!("{gid}_c{k}"), "1".into(), xk(k) - cw * 0.3, ya - sz * 0.8, small, Some((k, "accent")), &pc, &mut kids, &mut cols, k)?;
                }
            }
            if k < da.len() {
                put(d, &mut w, format!("{gid}_a{k}"), da[k].to_string(), xk(k), ya, size, None, &pc, &mut kids, &mut cols, k)?;
            }
            if k < db.len() {
                put(d, &mut w, format!("{gid}_b{k}"), db[k].to_string(), xk(k), yb, size, None, &pc, &mut kids, &mut cols, k)?;
            }
        }
        put(d, &mut w, format!("{gid}_op"), if sub { "−".into() } else { "+".into() }, xk(n), yb, size, None, &pc, &mut kids, &mut cols, n)?;
        // rule across all columns
        let fr = frame_for(d, None)?;
        let (l, r) = (xk(n) - cw * 0.5, xk(0) + cw * 0.5);
        let mut rc = pc.clone();
        rc.id = Some(format!("{gid}_rule"));
        let rid = mk_segment(d, &pal, &rc, &fr.on, &fr.strs([l, -yrule]), &fr.strs([r, -yrule]), ArrowArg::None, &mut w, true)?;
        kids.push(rid);
        for (k, v) in dr.iter().enumerate() {
            put(d, &mut w, format!("{gid}_r{k}"), v.to_string(), xk(k), yr, size, Some((k, "good")), &pc, &mut kids, &mut cols, k)?;
        }
        // column order: marks, top, bottom, result
        let order = |id: &String| -> u8 {
            let t = id.rsplit('_').next().unwrap_or("");
            match t.chars().next() {
                Some('c') | Some('l') => 0,
                Some('a') => 1,
                Some('b') => 2,
                _ => 3,
            }
        };
        for col in cols.iter_mut() {
            col.sort_by_key(order);
        }
        let mut created = vec![gid.clone()];
        created.extend(kids.clone());
        let gid = finish_group(d, &c, "col", kids, &mut w, gid)?;
        Ok((gid, cols, created))
    })?;
    Ok(done(format!("{} {} {} = {res} as columns `{gid}` (ids <id>_a/b/r<k> from the right, _c<k> marks, _op, _rule; data.columns lists each column)", a.a, if sub { "-" } else { "+" }, a.b), created, w).data(json!({"columns": columns})))
}
