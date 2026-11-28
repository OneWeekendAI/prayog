//! Tier 2 teaching primitives, built ONLY by calling tier-1 tools through the registry:
//! `grid_of_squares` (rows x cols unit squares: multiplication as area), `rearrange` (cut pieces glide to new
//! places), `balance_scale` (two pans whose beam tilts by the weight difference) and `function_box`
//! (a value goes in, the rule works on it, the result comes out).
use super::anim::{anim_args, composite_tag, r3, tag_actions_from, var_at, var_init, Acc as AnimAcc};
use super::build::*;
use super::linear::{style_json, want_id, Acc};
use crate::geometry::{object_boxes, Rect};
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::{call_nested, ToolDef};
use crate::scene::{arr, find_object, require_object};
use crate::session::Session;
use crate::tool;
use crate::types::Color;
use prayog_core::expr::Expr;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

// ---------------------------------------------------------------- arguments

/// A sub-rectangle of cells.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HighlightArg {
    /// Top-left cell row (0 = top).
    pub row: u32,
    /// Top-left cell column (0 = left).
    pub col: u32,
    /// How many rows it spans.
    pub rows: u32,
    /// How many columns it spans.
    pub cols: u32,
}

/// One cell's own fill.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CellFillArg {
    pub row: u32,
    pub col: u32,
    /// Palette role or hex.
    pub color: Color,
    /// Fill opacity 0..1 (default 0.6).
    pub opacity: Option<f32>,
}

shape_args!(
    GridOfSquaresArgs {
        /// Number of rows (1..=40).
        rows: u32,
        /// Number of columns (1..=40; rows x cols at most 600).
        cols: u32,
        /// Centre of the grid on the canvas [x, y] (default the middle of the frame).
        at: Option<[f64; 2]>,
        /// Side of one cell in scene units (default: fits about 880 x 430, at most 150).
        cell: Option<f64>,
        /// Space between cells (default 0: cells share their borders).
        gap: Option<f64>,
        /// A sub-rectangle of cells to emphasise: stronger fill plus a thick outline `<id>_hl`.
        highlight: Option<HighlightArg>,
        /// Colour of the highlight (default accent).
        highlight_color: Option<Color>,
        /// Individual cells with their own fill.
        fills: Option<Vec<CellFillArg>>,
        /// Text to the left of each row: one per row, or one single label centred against all rows (TeX between `$...$`).
        row_labels: Option<Vec<String>>,
        /// Text above each column: one per column, or one single label centred over all columns.
        col_labels: Option<Vec<String>>,
        /// Put the cells of each row in a group `<id>_row<i>` (default true), so a whole row can be targeted at once.
        row_groups: Option<bool>,
    }
);

/// Where one piece goes.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PieceTarget {
    /// Where the piece's centre ends up on the canvas [x, y].
    pub to: [f64; 2],
    /// Degrees to turn it, counter-clockwise on screen (default 0).
    pub angle: Option<f64>,
}

anim_args!(
    RearrangeArgs {
        /// The objects to move: shapes, polygons, text, groups.
        pieces: Vec<String>,
        /// Explicit targets, one per piece (same order).
        targets: Option<Vec<PieceTarget>>,
        /// Or a layout preset: "row" (left to right), "stack" (top to bottom) or "grid".
        layout: Option<String>,
        /// Layout: centre of the arranged block on the canvas (default: where the pieces are now, as one block).
        at: Option<[f64; 2]>,
        /// Layout: space between pieces (default 12).
        gap: Option<f64>,
        /// Layout "grid": columns (default the square root of the count, rounded up).
        columns: Option<u32>,
        /// Layout: also turn every piece by this many degrees, counter-clockwise (default 0).
        angle: Option<f64>,
        /// Seconds between the start of one piece and the next (default 0.15).
        stagger: Option<f64>,
    }
);

/// One thing on a pan. A number is that many unit weights; "x" or "2x" is unknown boxes; the full form is a labelled box of known weight.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum ItemArg {
    /// This many unit weights (each of weight 1).
    Count(u32),
    /// "x" (one unknown box), "3x" (three), or "5" (five unit weights). The unknown's name is `unknown`.
    Text(String),
    /// A labelled box with its own weight.
    Full(FullItem),
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FullItem {
    /// TeX label on the box.
    pub label: String,
    /// Its weight.
    pub weight: f64,
    /// How many of them (default 1).
    pub count: Option<u32>,
}

/// Items for the left pan, the right pan, or `both` (the same on both: the equal-operation story).
#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SideItems {
    pub left: Option<ItemArg>,
    pub right: Option<ItemArg>,
    /// Shorthand for the same on both pans.
    pub both: Option<ItemArg>,
}

/// One animated step: take things off and/or put things on, then hold.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ScaleStep {
    /// Items to remove (the latest ones of that kind go first).
    pub remove: Option<SideItems>,
    /// Items to add (they appear on the next free spot of the pan).
    pub add: Option<SideItems>,
    /// Split one pan into equal groups: its items glide into `into` separate clusters (the divide step of 3x = 12). The count on that pan must divide evenly. Runs after `remove` and `add` of the same step; later removals keep the clusters.
    pub group: Option<GroupSpec>,
    /// Seconds the items take to leave or arrive and the beam to settle (default 1).
    pub duration: Option<f64>,
}

/// Split a pan into equal groups.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GroupSpec {
    /// "left" or "right".
    pub side: String,
    /// Number of equal groups (2 or more); the items on that pan must divide evenly.
    pub into: u32,
}

/// One machine of a chain.
#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChainLink {
    /// The rule as an expression of `var` (default "x"), e.g. "x+3".
    pub expression: Option<String>,
    /// The variable's name in the expression (default "x").
    pub var: Option<String>,
    /// TeX shown on the box (default: the expression typeset).
    pub rule: Option<String>,
    /// Explicit TeX outputs of this machine (one per input), instead of evaluating the expression.
    pub outputs: Option<Vec<String>>,
}

shape_args!(
    BalanceScaleArgs {
        /// What sits on the left pan, e.g. ["x", 3] for x + 3 (the unknown box and three unit weights).
        left: Vec<ItemArg>,
        /// What sits on the right pan, e.g. [7].
        right: Vec<ItemArg>,
        /// The weight of the unknown "x" box (default: solved so that the scale is level at the start; 1 if it cannot be).
        x_value: Option<f64>,
        /// Label of the unknown box (default "x").
        unknown: Option<String>,
        /// The pivot of the beam on the canvas [x, y] (default: centred, about [640, 215]).
        at: Option<[f64; 2]>,
        /// Size multiplier (default 1 = the default size, which fills about 85% of the frame width; items and labels scale with it).
        scale: Option<f64>,
        /// Overall width of the figure in pixels (overrides `scale`).
        width: Option<f64>,
        /// When the figure appears and its animation starts (seconds or a reference like "after:b1"; default: the end of the timeline). The figure is hidden until `reveal: true` shows it at this time, or you fade the group `<id>` in yourself.
        start: Option<crate::types::Time>,
        /// Animated operations in order; the beam follows the weight difference as items come and go.
        steps: Option<Vec<ScaleStep>>,
        /// Seconds to rest before each step and after the last (default 0.9).
        hold: Option<f64>,
    }
);

shape_args!(
    FunctionBoxArgs {
        /// The rule as an expression of `var`, e.g. "2*x+1". Used to compute the outputs.
        expression: Option<String>,
        /// The input variable's name in the expression (default "x").
        var: Option<String>,
        /// Input values as TeX, one run through the machine after another (default ["3"]). Numbers are evaluated.
        inputs: Option<Vec<String>>,
        /// Explicit TeX outputs (one per input), instead of evaluating the expression.
        outputs: Option<Vec<String>>,
        /// TeX shown on the box (default: the expression typeset), e.g. "\\times 2 + 1".
        rule: Option<String>,
        /// Centre of the machine on the canvas [x, y] (default [640, 340]).
        at: Option<[f64; 2]>,
        /// Size multiplier (default 1 = the default size, which fills the frame width; the box, rule text and values scale with it).
        scale: Option<f64>,
        /// Overall width of the figure in pixels (overrides `scale`).
        width: Option<f64>,
        /// When the figure appears and its animation starts (seconds or a reference like "after:b1"; default: the end of the timeline). The figure is hidden until `reveal: true` shows it at this time, or you fade the group `<id>` in yourself.
        start: Option<crate::types::Time>,
        /// Machines in series: every input goes through each in turn, the output of one is the input of the next. Replaces `expression`, `rule`, `var` and `outputs` (which describe a single machine).
        chain: Option<Vec<ChainLink>>,
        /// Id of an earlier function_box: this machine is built below it, and by default its inputs are that machine's outputs.
        after: Option<String>,
        /// Leave every output on the arrow (default false: an output fades when the next input enters).
        keep_outputs: Option<bool>,
        /// Animate the inputs going in and the outputs coming out (default true).
        animate: Option<bool>,
        /// Seconds to rest on each result (default 1).
        hold: Option<f64>,
    }
);

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!("grid_of_squares", "primitives", 2, "A rows x cols grid of unit squares (multiplication as area, arrays, fractions of a whole). Cells are `<id>_r<i>c<j>` (0-based), each row is a group `<id>_row<i>`, the whole is group `<id>`; optional highlighted sub-rectangle `<id>_hl`, per-cell fills and row/column labels. Returns the ids as `data.cells` (a rows x cols matrix) so later animations can target any cell or row. Sized to fill the frame by default.", GridOfSquaresArgs, r#"{"rows":3,"cols":4,"highlight":{"row":0,"col":0,"rows":3,"cols":2},"row_labels":["3"],"col_labels":["4"],"id":"area"}"#, grid_of_squares),
        tool!("rearrange", "primitives", 2, "Animate existing pieces (shapes, polygons, text, groups) to new places: explicit `targets` (centre + optional turn each) or a `layout` preset (row, stack, grid) centred at `at`, with a stagger between pieces. Built from anim_move and anim_rotate, so it continues from where the pieces are now. Use it to cut a shape into pieces and re-lay them (area, Pythagoras, angle sums).", RearrangeArgs, r#"{"pieces":["tri1","tri2","tri3"],"layout":"row","stagger":0.2}"#, rearrange),
        tool!("balance_scale", "primitives", 2, "A two-pan balance scale. `left` and `right` hold unit weights (numbers), unknown boxes (\"x\", \"2x\") or labelled boxes {label, weight}; the beam tilts toward the heavier side by an expression of two weight variables `<id>_wl`, `<id>_wr`, so it follows any tween of them. `steps` animate removing or adding items (use `both` for equal operations: remove 3 from both sides and the beam stays level). Items are `<id>_L<k>` and `<id>_R<k>`. A step can also `group` a pan into n equal clusters (divide step). `scale` / `width` size it (default fills the frame); a pan takes up to 80 items (packed and shrunk to fit, re-packed after removals); the beam tilts visibly even for a difference of one. The figure is hidden until `reveal: true` (at `start`, default the end of the timeline) or until you fade the group in. Returns the weights and final balance in data.", BalanceScaleArgs, r#"{"left":["x",3],"right":[7],"steps":[{"remove":{"both":3}}],"id":"scale"}"#, balance_scale),
        tool!("function_box", "primitives", 2, "A function machine: a box with the rule on it, an input arrow and an output arrow. Each input (TeX) slides in and fades into the box, the box pulses, and the output (computed from `expression` with the evaluator, or given in `outputs`) emerges and slides out. `chain` puts several machines in series (the output of one is the input of the next), `after` builds below an earlier machine and takes its outputs as inputs; an output fades when the next input enters unless `keep_outputs`; `scale` / `width` resize it (default fills the frame); hidden until `reveal: true` (at `start`) or until you fade the group in. Returns the outputs in data. Parts: `<id>_box`, `<id>_rule`, `<id>_in_arrow`, `<id>_out_arrow`, values `<id>_in<k>`, `<id>_out<k>`.", FunctionBoxArgs, r#"{"expression":"2*x+1","inputs":["3"],"id":"machine"}"#, function_box),
    ]
}

// ---------------------------------------------------------------- shared helpers

fn viewport(s: &Session) -> (f64, f64) {
    crate::tools::text::canvas_size(s.doc())
}

fn make_group(acc: &mut Acc, s: &mut Session, id: &str, ids: Vec<String>, c: Option<&Common>) -> Result<()> {
    let mut g = json!({"ids": ids, "id": id});
    if let Some(c) = c {
        if let Some(l) = &c.label {
            g["label"] = json!(l);
        }
        if let Some(gr) = &c.group {
            g["group"] = json!(gr);
        }
        if let Some(rv) = c.reveal {
            g["reveal"] = json!(rv);
        }
    }
    let o = call_nested(s, acc.caller, "group_create", g)?;
    acc.out.created.extend(o.created);
    Ok(())
}

/// Run one nested animation tool; returns its (start, end).
fn anim(acc: &mut Acc, s: &mut Session, tool: &str, args: Value) -> Result<(f64, f64)> {
    let o = call_nested(s, acc.caller, tool, args)?;
    let st = o.data.get("start").and_then(Value::as_f64).unwrap_or(0.0);
    let en = o.data.get("end").and_then(Value::as_f64).unwrap_or(st);
    acc.out.warnings.extend(o.warnings);
    acc.out.created.extend(o.created);
    Ok((st, en))
}

fn color_of(st: &serde_json::Map<String, Value>, key: &str, default: &str) -> Value {
    st.get(key).cloned().unwrap_or_else(|| json!(default))
}

fn text_size(s: &Session, k: f64) -> f64 {
    f64::from((prayog_core::audience::sizes(s.scene().get("audience").and_then(Value::as_str)).value as f64 * k) as f32).round()
}

// ---------------------------------------------------------------- grid_of_squares

fn grid_of_squares(s: &mut Session, a: GridOfSquaresArgs) -> Result<Outcome> {
    let (rows, cols) = (a.rows as usize, a.cols as usize);
    if !(1..=40).contains(&rows) || !(1..=40).contains(&cols) || rows * cols > 600 {
        return Err(ToolError(format!("rows and cols must be 1..=40 with at most 600 cells, got {rows} x {cols}")));
    }
    let (vw, vh) = viewport(s);
    let cell = a.cell.unwrap_or_else(|| (880.0 / cols as f64).min(430.0 / rows as f64).clamp(6.0, 150.0).floor());
    if !(cell.is_finite() && cell >= 4.0) {
        return Err(ToolError(format!("cell {cell} must be at least 4")));
    }
    let gap = a.gap.unwrap_or(0.0);
    if !(gap.is_finite() && gap >= 0.0 && gap < cell / 2.0) {
        return Err(ToolError(format!("gap {gap} must be between 0 and half the cell ({})", n(cell / 2.0))));
    }
    if let Some(h) = &a.highlight {
        if h.rows == 0 || h.cols == 0 || (h.row + h.rows) as usize > rows || (h.col + h.cols) as usize > cols {
            return Err(ToolError(format!("highlight {}x{} at row {}, col {} does not fit in the {rows} x {cols} grid", h.rows, h.cols, h.row, h.col)));
        }
    }
    for f in a.fills.iter().flatten() {
        if f.row as usize >= rows || f.col as usize >= cols {
            return Err(ToolError(format!("fill at row {}, col {} is outside the {rows} x {cols} grid", f.row, f.col)));
        }
    }
    for (name, v, k) in [("row_labels", &a.row_labels, rows), ("col_labels", &a.col_labels, cols)] {
        if let Some(l) = v {
            if l.len() != k && l.len() != 1 {
                return Err(ToolError(format!("{name} needs {k} labels (one per {}) or a single one, got {}", if name == "row_labels" { "row" } else { "column" }, l.len())));
            }
        }
    }
    let c = a.common();
    let base = want_id(s, &c, "grid")?;
    let [cx, cy] = a.at.unwrap_or([vw / 2.0, vh / 2.0]);
    let (x0, y0) = (cx - cols as f64 * cell / 2.0, cy - rows as f64 * cell / 2.0);
    let side = cell - gap;
    let mut st = style_json(&c.style);
    let col = color_of(&st, "color", "a");
    let line_w = st.remove("width").unwrap_or(json!(2));
    let fill = st.remove("fill").unwrap_or_else(|| col.clone());
    let fill_op = st.remove("fill_opacity").unwrap_or(json!(0.22));
    let hl_col = a.highlight_color.as_ref().map(|c| json!(c.0)).unwrap_or(json!("accent"));
    let in_hl = |i: usize, j: usize| a.highlight.as_ref().is_some_and(|h| i >= h.row as usize && i < (h.row + h.rows) as usize && j >= h.col as usize && j < (h.col + h.cols) as usize);
    let lab = text_size(s, 0.95);
    let row_groups = a.row_groups != Some(false);

    s.batch("grid_of_squares", |s| {
        let mut acc = Acc::new("grid_of_squares");
        let mut matrix: Vec<Vec<String>> = vec![];
        let mut top: Vec<String> = vec![];
        let mut row_ids: Vec<String> = vec![];
        for i in 0..rows {
            let mut ids = vec![];
            for j in 0..cols {
                let id = format!("{base}_r{i}c{j}");
                let own = a.fills.iter().flatten().find(|f| f.row as usize == i && f.col as usize == j);
                let style = if let Some(f) = own {
                    json!({"color": col, "width": line_w, "fill": f.color.0, "fill_opacity": f.opacity.unwrap_or(0.6)})
                } else if in_hl(i, j) {
                    json!({"color": col, "width": line_w, "fill": hl_col, "fill_opacity": 0.55})
                } else {
                    json!({"color": col, "width": line_w, "fill": fill, "fill_opacity": fill_op})
                };
                acc.make(s, "shape_rect", id.clone(), json!({"at": [x0 + (j as f64 + 0.5) * cell, y0 + (i as f64 + 0.5) * cell], "width": side, "height": side, "style": style}))?;
                ids.push(id);
            }
            if row_groups {
                let rid = format!("{base}_row{i}");
                make_group(&mut acc, s, &rid, ids.clone(), None)?;
                top.push(rid.clone());
                row_ids.push(rid);
            } else {
                top.extend(ids.iter().cloned());
            }
            matrix.push(ids);
        }
        if let Some(h) = &a.highlight {
            let (hw, hh) = (h.cols as f64 * cell, h.rows as f64 * cell);
            let hid = format!("{base}_hl");
            acc.make(s, "shape_rect", hid.clone(), json!({"at": [x0 + h.col as f64 * cell + hw / 2.0, y0 + h.row as f64 * cell + hh / 2.0], "width": hw, "height": hh, "style": {"color": hl_col, "width": 5}}))?;
            top.push(hid);
        }
        let text_style = json!({"color": "primary"});
        if let Some(l) = &a.row_labels {
            for (i, t) in l.iter().enumerate() {
                let y = if l.len() == 1 { cy } else { y0 + (i as f64 + 0.5) * cell };
                let id = format!("{base}_rowlab{i}");
                acc.make(s, "text_add", id.clone(), json!({"text": t, "at": [x0 - 20.0, y + lab * 0.35], "size": lab, "align": "right", "style": text_style}))?;
                top.push(id);
            }
        }
        if let Some(l) = &a.col_labels {
            for (j, t) in l.iter().enumerate() {
                let x = if l.len() == 1 { cx } else { x0 + (j as f64 + 0.5) * cell };
                let id = format!("{base}_collab{j}");
                acc.make(s, "text_add", id.clone(), json!({"text": t, "at": [x, y0 - 18.0], "size": lab, "align": "center", "style": text_style}))?;
                top.push(id);
            }
        }
        make_group(&mut acc, s, &base, top, Some(&c))?;
        acc.out.summary = format!("{rows} x {cols} grid of squares as group `{base}` (cells `{base}_r<i>c<j>`)");
        acc.out.data = json!({"group": base, "rows": rows, "cols": cols, "cell": cell, "origin": [x0, y0], "cells": matrix, "row_groups": if row_groups { json!(row_ids) } else { Value::Null }, "highlight": a.highlight.as_ref().map(|_| format!("{base}_hl"))});
        Ok(acc.out)
    })
}

// ---------------------------------------------------------------- rearrange

/// How far the object's centre has moved at time `t`, from its translate variables.
fn shift_of(scene: &Value, id: &str, t: f64) -> [f64; 2] {
    let tr = find_object(scene, id).and_then(|o| o.get("transform")).and_then(|t| t.get("translate")).and_then(Value::as_array);
    match tr {
        Some(a) if a.len() == 2 => [0, 1].map(|i| a[i].as_str().map_or(0.0, |v| var_at(scene, v, t) - var_init(scene, v))),
        _ => [0.0, 0.0],
    }
}

/// Size of a box after turning it by `deg` (the box around the turned box).
fn turned(w: f64, h: f64, deg: f64) -> [f64; 2] {
    let r = deg.to_radians();
    let (c, s) = (r.cos().abs(), r.sin().abs());
    let eps = |v: f64| if v < 1e-9 { 0.0 } else { v };
    [w * eps(c) + h * eps(s), w * eps(s) + h * eps(c)]
}

fn rearrange(s: &mut Session, a: RearrangeArgs) -> Result<Outcome> {
    if a.pieces.is_empty() {
        return Err("pieces is empty".into());
    }
    for (i, p) in a.pieces.iter().enumerate() {
        if a.pieces[..i].contains(p) {
            return Err(ToolError(format!("piece `{p}` is listed twice")));
        }
        require_object(s.scene(), p)?;
    }
    if a.targets.is_some() == a.layout.is_some() {
        return Err("give exactly one of `targets` (a place per piece) or `layout` (\"row\", \"stack\" or \"grid\")".into());
    }
    let stagger = a.stagger.unwrap_or(0.15);
    if !(stagger.is_finite() && stagger >= 0.0) {
        return Err(ToolError(format!("stagger {stagger} must be seconds >= 0")));
    }
    let gap = a.gap.unwrap_or(12.0);
    let tm = a.timing(s.doc(), 1.0)?;
    let boxes = object_boxes(s.scene())?;
    // where every piece is when the move starts: (current box, size)
    let mut now: Vec<Rect> = vec![];
    for p in &a.pieces {
        let b = boxes.get(p).ok_or_else(|| ToolError(format!("`{p}` draws nothing, so it cannot be placed")))?;
        let d = shift_of(s.scene(), p, tm.start);
        now.push(Rect { x0: b.x0 + d[0], y0: b.y0 + d[1], x1: b.x1 + d[0], y1: b.y1 + d[1] });
    }
    let n_p = a.pieces.len();
    let plan: Vec<([f64; 2], f64)> = if let Some(t) = &a.targets {
        if t.len() != n_p {
            return Err(ToolError(format!("targets has {} entries for {n_p} pieces", t.len())));
        }
        t.iter().map(|t| (t.to, t.angle.unwrap_or(0.0))).collect()
    } else {
        let layout = a.layout.as_deref().unwrap_or("");
        let turn = a.angle.unwrap_or(0.0);
        let sz: Vec<[f64; 2]> = now.iter().map(|r| turned(r.x1 - r.x0, r.y1 - r.y0, turn)).collect();
        let union = now.iter().skip(1).fold(now[0], |u, r| u.union(r));
        let at = a.at.unwrap_or_else(|| union.center());
        let (cols, rows) = match layout {
            "row" => (n_p, 1),
            "stack" => (1, n_p),
            "grid" => {
                let c = a.columns.map_or_else(|| (n_p as f64).sqrt().ceil() as usize, |c| c as usize).clamp(1, n_p);
                (c, n_p.div_ceil(c))
            }
            other => return Err(ToolError(format!("unknown layout `{other}` (use \"row\", \"stack\" or \"grid\")"))),
        };
        let mut colw = vec![0.0f64; cols];
        let mut rowh = vec![0.0f64; rows];
        for (k, z) in sz.iter().enumerate() {
            colw[k % cols] = colw[k % cols].max(z[0]);
            rowh[k / cols] = rowh[k / cols].max(z[1]);
        }
        let (tw, th) = (colw.iter().sum::<f64>() + gap * (cols - 1) as f64, rowh.iter().sum::<f64>() + gap * (rows - 1) as f64);
        let (mut colx, mut rowy) = (vec![0.0; cols], vec![0.0; rows]);
        let mut x = at[0] - tw / 2.0;
        for c in 0..cols {
            colx[c] = x + colw[c] / 2.0;
            x += colw[c] + gap;
        }
        let mut y = at[1] - th / 2.0;
        for r in 0..rows {
            rowy[r] = y + rowh[r] / 2.0;
            y += rowh[r] + gap;
        }
        (0..n_p).map(|k| ([colx[k % cols], rowy[k / cols]], turn)).collect()
    };
    s.batch("rearrange", |s| {
        let tag = composite_tag(s.scene(), &a.id, "rearrange")?;
        let from = arr(s.scene(), "timeline").len();
        let mut acc = AnimAcc::default();
        for (i, p) in a.pieces.iter().enumerate() {
            let st = r3(tm.start + i as f64 * stagger);
            let (to, angle) = plan[i];
            let o = call_nested(s, "rearrange", "anim_move", json!({"target": p, "to": to, "space": "canvas", "start": st, "duration": tm.duration, "ease": tm.ease}))?;
            acc.add(&o);
            if angle.abs() > 1e-9 {
                let o = call_nested(s, "rearrange", "anim_rotate", json!({"target": p, "angle": angle, "start": st, "duration": tm.duration, "ease": tm.ease}))?;
                acc.add(&o);
            }
        }
        tag_actions_from(s, from, &tag)?;
        let end = r3(tm.start + (n_p - 1) as f64 * stagger + tm.duration);
        let mut o = acc.outcome(format!("{n_p} pieces rearranged ({}) from {}s to {end}s", a.layout.as_deref().unwrap_or("explicit targets"), tm.start), &tag);
        o.data = json!({"action": tag, "start": tm.start, "end": end, "pieces": a.pieces.iter().zip(&plan).map(|(p, (to, ang))| json!({"id": p, "to": [r3(to[0]), r3(to[1])], "angle": ang})).collect::<Vec<_>>()});
        o.changed = a.pieces.clone();
        Ok(o)
    })
}

// ---------------------------------------------------------------- balance_scale

#[derive(Debug, Clone, PartialEq)]
enum Kind {
    Unit,
    Unknown,
    Boxed(String),
}

#[derive(Debug, Clone)]
struct Tok {
    kind: Kind,
    weight: f64,
}

/// The tokens an item stands for (the unknown's weight is filled in later).
fn expand(it: &ItemArg, unknown: &str) -> Result<Vec<Tok>> {
    let unit = || Tok { kind: Kind::Unit, weight: 1.0 };
    let unk = || Tok { kind: Kind::Unknown, weight: f64::NAN };
    Ok(match it {
        ItemArg::Count(k) => (0..*k).map(|_| unit()).collect(),
        ItemArg::Text(t) => {
            let t = t.trim();
            if let Ok(k) = t.parse::<u32>() {
                (0..k).map(|_| unit()).collect()
            } else if let Some(pre) = t.strip_suffix(unknown) {
                let k = if pre.is_empty() { 1 } else { pre.parse::<u32>().map_err(|_| ToolError(format!("cannot read item `{t}`: use a count (\"3\"), the unknown (\"{unknown}\", \"2{unknown}\") or {{label, weight}}")))? };
                (0..k).map(|_| unk()).collect()
            } else {
                return Err(ToolError(format!("cannot read item `{t}`: use a count (\"3\"), the unknown (\"{unknown}\", \"2{unknown}\") or {{label, weight}}")));
            }
        }
        ItemArg::Full(f) => {
            if !f.weight.is_finite() || f.weight < 0.0 {
                return Err(ToolError(format!("weight {} must be a number >= 0", f.weight)));
            }
            (0..f.count.unwrap_or(1)).map(|_| Tok { kind: Kind::Boxed(f.label.clone()), weight: f.weight }).collect()
        }
    })
}

fn expand_all(items: &[ItemArg], unknown: &str) -> Result<Vec<Tok>> {
    let mut v = vec![];
    for it in items {
        v.extend(expand(it, unknown)?);
    }
    Ok(v)
}

/// A step operation planned in advance: (side 0 left / 1 right, token index, add?).
#[derive(Debug, Clone)]
struct Op {
    side: usize,
    idx: usize,
    add: bool,
}

const BEAM_L: f64 = 300.0;
const HANG: f64 = 190.0;
const PAN_W: f64 = 130.0;
const SLOT: f64 = 50.0;
const MAX_ITEMS: usize = 80;
const DEFAULT_SCALE: f64 = 1.25;
/// Figure width at scale 1: the two pans at the beam ends.
const FIG_W: f64 = 2.0 * (BEAM_L + PAN_W + 8.0);

/// How many items fit in each row of a pan with item pitch `p` (rows widen toward the dish, because the strings meet at the beam).
fn row_caps(k: f64, p: f64) -> Vec<usize> {
    let mut caps = vec![];
    loop {
        let top = 4.0 * k + (caps.len() + 1) as f64 * p;
        let cap = (260.0 * k * (1.0 - top / (1.2 * HANG * k)) / p).floor();
        if cap < 1.0 || caps.len() >= 40 {
            return caps;
        }
        caps.push(cap as usize);
    }
}

/// The pitch (distance between item centres) so that `n` items fit one pan, and every planned grouping fits too.
fn pack_pitch(k: f64, n: usize, groups: &[(usize, usize)]) -> Option<f64> {
    let (wp, hp) = (236.0 * k, 150.0 * k);
    let mut p = SLOT * k;
    while p >= 12.0 * k {
        let mut ok = row_caps(k, p).iter().sum::<usize>() >= n;
        let rows = (hp / p).floor().max(1.0);
        for &(m, into) in groups {
            let cc = ((wp / into as f64 - 0.25 * p) / p).floor();
            ok &= cc >= 1.0 && (((m / into) as f64) / cc).ceil() <= rows;
        }
        if ok {
            return Some(p);
        }
        p -= 0.5 * k;
    }
    None
}

/// Where items sit on one pan.
struct Pack {
    p: f64,
    wp: f64,
    caps: Vec<usize>,
    cx: [f64; 2],
    floor_y: f64,
}

impl Pack {
    /// Slot centres of the present tokens of `side`: flat rows (centred), or clusters when any token has a group.
    fn slots(&self, side: usize, present: &[bool], cl: &[Option<usize>], cols_c: usize) -> Vec<Option<[f64; 2]>> {
        let mut out = vec![None; present.len()];
        let cx = self.cx[side];
        let mut put = |members: &[usize], centre: f64, caps: &[usize]| {
            let (mut i, mut row) = (0, 0);
            while i < members.len() {
                let cap = caps.get(row).or(caps.last()).copied().unwrap_or(1).max(1);
                let cnt = cap.min(members.len() - i);
                for c in 0..cnt {
                    out[members[i + c]] = Some([centre - (cnt as f64 - 1.0) * self.p / 2.0 + c as f64 * self.p, self.floor_y - 0.5 * self.p - row as f64 * self.p]);
                }
                i += cnt;
                row += 1;
            }
        };
        if cl.iter().any(Option::is_some) {
            let mut ids: Vec<usize> = (0..present.len()).filter(|&i| present[i]).filter_map(|i| cl[i]).collect();
            ids.sort_unstable();
            ids.dedup();
            for (cr, cid) in ids.iter().enumerate() {
                let members: Vec<usize> = (0..present.len()).filter(|&i| present[i] && cl[i] == Some(*cid)).collect();
                put(&members, cx - self.wp / 2.0 + (cr as f64 + 0.5) * self.wp / ids.len() as f64, &[cols_c]);
            }
        } else {
            let members: Vec<usize> = (0..present.len()).filter(|&i| present[i]).collect();
            put(&members, cx, &self.caps);
        }
        out
    }
}

/// A step planned in advance.
struct StepPlan {
    ops: Vec<Op>,
    group: Option<(usize, usize)>,
    dur: f64,
}

/// Run one nested animation tool at the cursor (unless it names its own start) and move the cursor to its end.
fn seq(acc: &mut Acc, s: &mut Session, cur: &mut f64, tool: &str, mut args: Value) -> Result<(f64, f64)> {
    if args.get("start").is_none() {
        args["start"] = json!(r3(*cur));
    }
    let (st, en) = anim(acc, s, tool, args)?;
    if en > *cur {
        *cur = en;
    }
    Ok((st, en))
}

/// The time a figure appears: `start`, or the end of the timeline.
fn figure_start(s: &Session, t: &Option<crate::types::Time>) -> Result<f64> {
    match t {
        Some(t) => Ok(r3(t.resolve(s.scene())?)),
        None => Ok(r3(crate::tools::build::timeline_end(s.doc()))),
    }
}

/// Fade the figure `base` in at the cursor (reveal: true), or keep it hidden until something reveals it.
fn reveal_figure(acc: &mut Acc, s: &mut Session, base: &str, reveal: Option<bool>, cur: &mut f64) -> Result<()> {
    if reveal == Some(true) {
        seq(acc, s, cur, "anim_fade_in", json!({"target": base, "duration": 0.8}))?;
    } else {
        anim(acc, s, "anim_fade_out", json!({"target": base, "start": 0, "duration": 0}))?;
    }
    Ok(())
}

fn side_of(name: &str) -> Result<usize> {
    match name {
        "left" => Ok(0),
        "right" => Ok(1),
        o => Err(ToolError(format!("group side `{o}`: use \"left\" or \"right\""))),
    }
}

fn balance_scale(s: &mut Session, a: BalanceScaleArgs) -> Result<Outcome> {
    let unknown = a.unknown.clone().unwrap_or_else(|| "x".into());
    if unknown.trim().is_empty() || unknown.chars().any(|c| c.is_ascii_digit()) {
        return Err("unknown must be a short label without digits, like \"x\"".into());
    }
    let mut sides: [Vec<Tok>; 2] = [expand_all(&a.left, &unknown)?, expand_all(&a.right, &unknown)?];
    let initial = [sides[0].len(), sides[1].len()];
    // the unknown's weight: given, or solved so the scale starts level
    let xs = |side: &Vec<Tok>, upto: usize| side.iter().take(upto).filter(|t| t.kind == Kind::Unknown).count() as f64;
    let us = |side: &Vec<Tok>, upto: usize| side.iter().take(upto).filter(|t| t.kind != Kind::Unknown).map(|t| t.weight).sum::<f64>();
    let x = match a.x_value {
        Some(v) if v.is_finite() && v >= 0.0 => v,
        Some(v) => return Err(ToolError(format!("x_value {v} must be a number >= 0"))),
        None => {
            let (dx, du) = (xs(&sides[0], initial[0]) - xs(&sides[1], initial[1]), us(&sides[1], initial[1]) - us(&sides[0], initial[0]));
            let v = if dx.abs() > 1e-12 { du / dx } else { f64::NAN };
            if v.is_finite() && v > 0.0 { v } else { 1.0 }
        }
    };
    // plan the steps: which tokens go on and off, in order
    let mut present: [Vec<bool>; 2] = [vec![true; initial[0]], vec![true; initial[1]]];
    let mut plan: Vec<StepPlan> = vec![];
    let mut peak = initial;
    let mut grouping: [Vec<(usize, usize)>; 2] = [vec![], vec![]];
    let mut grouped = [false; 2];
    for (si, step) in a.steps.iter().flatten().enumerate() {
        let dur = step.duration.unwrap_or(1.0);
        if !(dur.is_finite() && dur > 0.0) {
            return Err(ToolError(format!("step {si}: duration {dur} must be > 0")));
        }
        let mut ops = vec![];
        for (add, group) in [(false, &step.remove), (true, &step.add)] {
            let Some(g) = group else { continue };
            for side in 0..2 {
                let mut items: Vec<&ItemArg> = vec![];
                for it in [if side == 0 { &g.left } else { &g.right }, &g.both].into_iter().flatten() {
                    items.push(it);
                }
                for it in items {
                    for tok in expand(it, &unknown)? {
                        if add {
                            if grouped[side] {
                                return Err(ToolError(format!("step {si}: the {} pan is split into groups, nothing can be added to it", if side == 0 { "left" } else { "right" })));
                            }
                            sides[side].push(tok);
                            present[side].push(true);
                            ops.push(Op { side, idx: sides[side].len() - 1, add: true });
                            peak[side] = peak[side].max(present[side].iter().filter(|p| **p).count());
                        } else {
                            let found = (0..sides[side].len()).rev().find(|&k| present[side][k] && sides[side][k].kind == tok.kind && (tok.weight.is_nan() || (sides[side][k].weight - tok.weight).abs() < 1e-9 || tok.kind == Kind::Unit));
                            let k = found.ok_or_else(|| ToolError(format!("step {si}: nothing of that kind left on the {} pan to remove", if side == 0 { "left" } else { "right" })))?;
                            present[side][k] = false;
                            ops.push(Op { side, idx: k, add: false });
                        }
                    }
                }
            }
        }
        let mut group = None;
        if let Some(g) = &step.group {
            let side = side_of(&g.side)?;
            let (into, m) = (g.into as usize, present[side].iter().filter(|p| **p).count());
            if into < 2 || m == 0 || m % into != 0 {
                return Err(ToolError(format!("step {si}: cannot split {m} items on the {} pan into {into} equal groups", g.side)));
            }
            grouping[side].push((m, into));
            grouped[side] = true;
            group = Some((side, into));
        }
        plan.push(StepPlan { ops, group, dur });
    }
    for (i, p) in peak.iter().enumerate() {
        if *p > MAX_ITEMS {
            return Err(ToolError(format!("the {} pan would hold {p} items; at most {MAX_ITEMS}", if i == 0 { "left" } else { "right" })));
        }
    }
    for side in sides.iter_mut() {
        for t in side.iter_mut().filter(|t| t.kind == Kind::Unknown) {
            t.weight = x;
        }
    }
    let hold = a.hold.unwrap_or(0.9);
    if !(hold.is_finite() && hold >= 0.0) {
        return Err(ToolError(format!("hold {hold} must be seconds >= 0")));
    }
    let k = match (a.width, a.scale) {
        (Some(w), _) if w.is_finite() && w > 0.0 => w / FIG_W,
        (Some(w), _) => return Err(ToolError(format!("width {w} must be a number of pixels > 0"))),
        (None, Some(sc)) if sc.is_finite() && sc > 0.0 => DEFAULT_SCALE * sc,
        (None, Some(sc)) => return Err(ToolError(format!("scale {sc} must be a number > 0"))),
        (None, None) => DEFAULT_SCALE,
    };
    let k = k.clamp(0.2, 3.0);
    let c = a.common();
    let base = want_id(s, &c, "scale")?;
    let (wl, wr) = (format!("{base}_wl"), format!("{base}_wr"));
    let init_w = [0, 1].map(|k| sides[k].iter().take(initial[k]).map(|t| t.weight).sum::<f64>());
    // beam turn (the sign convention of the transform is counter-clockwise on screen, so the beam gets minus this): the heavier side goes down; even a difference of one unit turns it about 11 degrees, saturating at about 15
    let tilt = format!("{}*atan(2.5*(({wr})-({wl})))", n(0.26 * 2.0 / std::f64::consts::PI));
    let (vw, vh) = viewport(s);
    let [px, py] = a.at.unwrap_or([vw / 2.0, (vh * 0.54 - 145.0 * k).max(60.0)]);
    let (beam_l, hang, pan_w) = (BEAM_L * k, HANG * k, PAN_W * k);
    let dish_top = py + hang;
    // the item pitch, shared by both pans so they look alike
    let most = peak[0].max(peak[1]).max(1);
    let all_groups: Vec<(usize, usize)> = grouping.iter().flatten().copied().collect();
    let p = pack_pitch(k, most, &all_groups).ok_or_else(|| ToolError(format!("{most} items (in the groups asked for) do not fit a pan: use fewer items or fewer groups")))?;
    let pk = Pack { p, wp: 236.0 * k, caps: row_caps(k, p), cx: [px - beam_l, px + beam_l], floor_y: dish_top - 4.0 * k };
    // simulate the layout: where every token starts, and which tokens shift after each step
    let mut pres: [Vec<bool>; 2] = [vec![true; initial[0]], vec![true; initial[1]]];
    let mut clus: [Vec<Option<usize>>; 2] = [vec![None; initial[0]], vec![None; initial[1]]];
    let mut cols_c = [1usize; 2];
    let mut cur_pos: [Vec<[f64; 2]>; 2] = [vec![[0.0; 2]; initial[0]], vec![[0.0; 2]; initial[1]]];
    for side in 0..2 {
        for (i, sl) in pk.slots(side, &pres[side], &clus[side], cols_c[side]).into_iter().enumerate() {
            cur_pos[side][i] = sl.unwrap_or([0.0; 2]);
        }
    }
    let mut init_pos = cur_pos.clone();
    let mut moves: Vec<Vec<(usize, usize, [f64; 2])>> = vec![];
    for sp in &plan {
        let mut mv = vec![];
        let mut fresh: Vec<(usize, usize)> = vec![];
        for op in &sp.ops {
            if op.add {
                pres[op.side].push(true);
                clus[op.side].push(None);
                cur_pos[op.side].push([0.0; 2]);
                init_pos[op.side].push([0.0; 2]);
                fresh.push((op.side, op.idx));
            } else {
                pres[op.side][op.idx] = false;
            }
        }
        if let Some((side, into)) = sp.group {
            let m = pres[side].iter().filter(|p| **p).count();
            let per = m / into;
            let mut i = 0;
            for t in 0..pres[side].len() {
                if pres[side][t] {
                    clus[side][t] = Some(i / per);
                    i += 1;
                }
            }
            cols_c[side] = (((pk.wp / into as f64 - 0.25 * p) / p).floor() as usize).max(1);
        }
        for side in 0..2 {
            for (t, sl) in pk.slots(side, &pres[side], &clus[side], cols_c[side]).into_iter().enumerate() {
                let Some(np) = sl else { continue };
                if fresh.contains(&(side, t)) {
                    init_pos[side][t] = np;
                    cur_pos[side][t] = np;
                } else if (np[0] - cur_pos[side][t][0]).abs() > 0.5 || (np[1] - cur_pos[side][t][1]).abs() > 0.5 {
                    mv.push((side, t, np));
                    cur_pos[side][t] = np;
                }
            }
        }
        moves.push(mv);
    }
    let lab = (0.7 * p).round();
    let half = (0.46 * p).round();

    s.batch("balance_scale", |s| {
        let mut acc = Acc::new("balance_scale");
        let mut cur = figure_start(s, &a.start)?;
        for (v, w) in [(&wl, init_w[0]), (&wr, init_w[1])] {
            let o = call_nested(s, "balance_scale", "var_add", json!({"name": v, "value": w}))?;
            acc.out.created.extend(o.created);
        }
        // stand
        let base_y = dish_top + (28.0 + 82.0) * k;
        let (hb, tp) = (120.0 * k, 80.0 * k);
        acc.make(s, "shape_polygon", format!("{base}_base"), json!({"points": [[px - hb, base_y], [px + hb, base_y], [px + tp, base_y - 30.0 * k], [px - tp, base_y - 30.0 * k]], "style": {"color": "muted", "width": 3, "fill": "muted", "fill_opacity": 0.35}}))?;
        acc.make(s, "shape_polygon", format!("{base}_pillar"), json!({"points": [[px - 9.0 * k, py], [px + 9.0 * k, py], [px + 9.0 * k, base_y - 30.0 * k], [px - 9.0 * k, base_y - 30.0 * k]], "style": {"color": "muted", "width": 3, "fill": "muted", "fill_opacity": 0.35}}))?;
        // beam with its two end knobs: one group that turns about the pivot
        let (bx, bt) = (beam_l + 14.0 * k, 9.0 * k);
        acc.make(s, "shape_polygon", format!("{base}_bar"), json!({"points": [[px - bx, py - bt], [px + bx, py - bt], [px + bx, py + bt], [px - bx, py + bt]], "style": {"color": "accent", "width": 3, "fill": "accent", "fill_opacity": 0.55}}))?;
        let mut beam = vec![format!("{base}_bar")];
        for (nm, sx) in [("endl", -1.0), ("endr", 1.0)] {
            acc.make(s, "shape_point", format!("{base}_{nm}"), json!({"at": [px + sx * beam_l, py], "radius": 9.0 * k, "style": {"color": "accent"}}))?;
            beam.push(format!("{base}_{nm}"));
        }
        make_group(&mut acc, s, &format!("{base}_beam"), beam, None)?;
        // pans: strings, dish and their contents; they hang from the beam ends and stay level
        let mut pans = vec![];
        let mut tok_ids: [Vec<String>; 2] = [vec![], vec![]];
        // a token that is taken off needs its own reveal, or it would stay hidden until its fade-out
        let removed_at: std::collections::HashSet<(usize, usize)> = plan.iter().flat_map(|sp| sp.ops.iter().filter(|o| !o.add).map(|o| (o.side, o.idx))).collect();
        let added_at: std::collections::HashSet<(usize, usize)> = plan.iter().flat_map(|sp| sp.ops.iter().filter(|o| o.add).map(|o| (o.side, o.idx))).collect();
        let mut own_reveal: Vec<String> = vec![];
        for side in 0..2 {
            let (tag, cxp) = if side == 0 { ("L", px - beam_l) } else { ("R", px + beam_l) };
            let mut parts = vec![];
            for (kk, sx) in [-1.0, 1.0].iter().enumerate() {
                let id = format!("{base}_{tag}str{kk}");
                acc.make(s, "shape_segment", id.clone(), json!({"from": [cxp, py], "to": [cxp + sx * pan_w, dish_top], "style": {"color": "muted", "width": 2.5}}))?;
                parts.push(id);
            }
            let dish = format!("{base}_{tag}dish");
            acc.make(s, "shape_polygon", dish.clone(), json!({"points": [[cxp - pan_w - 8.0 * k, dish_top], [cxp + pan_w + 8.0 * k, dish_top], [cxp + pan_w * 0.7, dish_top + 28.0 * k], [cxp - pan_w * 0.7, dish_top + 28.0 * k]], "style": {"color": "a", "width": 3, "fill": "a", "fill_opacity": 0.3}}))?;
            parts.push(dish);
            for (kk, t) in sides[side].iter().enumerate() {
                let [sx, sy] = init_pos[side][kk];
                let id = format!("{base}_{tag}{kk}");
                match &t.kind {
                    Kind::Unit => {
                        acc.make(s, "shape_point", id.clone(), json!({"at": [sx, sy], "radius": (0.4 * p).round(), "style": {"color": "warn"}}))?;
                    }
                    Kind::Unknown | Kind::Boxed(_) => {
                        let (label, colr) = match &t.kind {
                            Kind::Boxed(l) => (l.clone(), "c"),
                            _ => (unknown.clone(), "good"),
                        };
                        acc.make(s, "shape_rect", format!("{id}_b"), json!({"at": [sx, sy], "width": 2.0 * half, "height": 2.0 * half, "style": {"color": colr, "width": 3, "fill": colr, "fill_opacity": 0.4}}))?;
                        acc.make(s, "text_math", format!("{id}_t"), json!({"tex": label, "at": [sx, sy], "size": lab, "style": {"color": "primary"}}))?;
                        make_group(&mut acc, s, &id, vec![format!("{id}_b"), format!("{id}_t")], None)?;
                    }
                }
                if removed_at.contains(&(side, kk)) && !added_at.contains(&(side, kk)) {
                    own_reveal.push(id.clone());
                }
                parts.push(id.clone());
                tok_ids[side].push(id);
            }
            let pid = format!("{base}_pan{tag}");
            make_group(&mut acc, s, &pid, parts, None)?;
            pans.push(pid);
        }
        acc.make(s, "shape_point", format!("{base}_pivot"), json!({"at": [px, py], "radius": 13.0 * k, "style": {"color": "primary"}}))?;
        let all = vec![format!("{base}_base"), format!("{base}_pillar"), format!("{base}_beam"), pans[0].clone(), pans[1].clone(), format!("{base}_pivot")];
        let mut gc = c.clone();
        gc.reveal = None;
        make_group(&mut acc, s, &base, all, Some(&gc))?;
        // the beam and pans follow the weights through transforms written as expressions
        let t = format!("({tilt})");
        s.edit(|d| {
            let set = |d: &mut crate::session::Doc, id: &str, tf: Value| -> Result<()> {
                let o = crate::scene::find_object_mut(&mut d.scene, id).and_then(Value::as_object_mut).ok_or_else(|| ToolError(format!("`{id}` vanished")))?;
                o.insert("transform".into(), tf);
                Ok(())
            };
            set(d, &format!("{base}_beam"), json!({"rotate": format!("-{t}"), "origin": [n(px), n(py)]}))?;
            set(d, &pans[0], json!({"translate": [format!("{}*(1-cos{t})", n(beam_l)), format!("-{}*sin{t}", n(beam_l))]}))?;
            set(d, &pans[1], json!({"translate": [format!("{}*(cos{t}-1)", n(beam_l)), format!("{}*sin{t}", n(beam_l))]}))
        })?;
        // hidden until revealed; items that will leave are shown from the figure's own start
        let own_at = if a.reveal == Some(true) { cur } else { 0.0 };
        reveal_figure(&mut acc, s, &base, a.reveal, &mut cur)?;
        for id in &own_reveal {
            anim(&mut acc, s, "anim_fade_in", json!({"target": id, "start": own_at, "duration": 0}))?;
        }
        let mut end = cur;
        let mut cur_w = init_w;
        let mut removed_ids: Vec<String> = vec![];
        let mut added_ids: Vec<String> = vec![];
        for (si, sp) in plan.iter().enumerate() {
            if hold > 0.0 {
                seq(&mut acc, s, &mut cur, "anim_wait", json!({"seconds": hold}))?;
            }
            let (st, dur) = (cur, sp.dur);
            let mut next_w = cur_w;
            for op in &sp.ops {
                let id = tok_ids[op.side][op.idx].clone();
                let w = sides[op.side][op.idx].weight;
                if op.add {
                    anim(&mut acc, s, "anim_fade_in", json!({"target": id, "start": st, "duration": dur}))?;
                    next_w[op.side] += w;
                    added_ids.push(id);
                } else {
                    anim(&mut acc, s, "anim_fade_out", json!({"target": id, "start": st, "duration": dur}))?;
                    next_w[op.side] -= w;
                    removed_ids.push(id);
                }
            }
            for (side, t, to) in &moves[si] {
                anim(&mut acc, s, "anim_move", json!({"target": tok_ids[*side][*t], "to": to, "space": "canvas", "start": st, "duration": dur}))?;
            }
            for (kk, v) in [&wl, &wr].into_iter().enumerate() {
                if (next_w[kk] - cur_w[kk]).abs() > 1e-12 {
                    anim(&mut acc, s, "anim_tween_var", json!({"var": v, "to": next_w[kk].max(0.0), "start": st, "duration": dur}))?;
                }
            }
            cur_w = next_w;
            cur = st + dur;
            end = end.max(cur);
        }
        if !plan.is_empty() && hold > 0.0 {
            let (_, e) = seq(&mut acc, s, &mut cur, "anim_wait", json!({"seconds": hold}))?;
            end = end.max(e);
        }
        acc.out.summary = format!("balance scale `{base}`: left {} vs right {} (x = {}){}", n(init_w[0]), n(init_w[1]), n(x), if plan.is_empty() { String::new() } else { format!(", {} steps, ends level: {}", plan.len(), (cur_w[0] - cur_w[1]).abs() < 1e-9) });
        acc.out.data = json!({
            "group": base, "left_var": wl, "right_var": wr, "tilt_expr": tilt, "x_value": x,
            "left": tok_ids[0], "right": tok_ids[1], "item_pitch": r3(p), "scale": r3(k),
            "start_weights": init_w, "end_weights": cur_w, "level_at_start": (init_w[0] - init_w[1]).abs() < 1e-9, "level_at_end": (cur_w[0] - cur_w[1]).abs() < 1e-9,
            "removed": removed_ids, "added": added_ids, "end": r3(end),
        });
        Ok(acc.out)
    })
}

// ---------------------------------------------------------------- function_box

/// TeX for a simple expression: `2*x+1` -> `2x+1`, `x^10` -> `x^{10}`.
fn expr_tex(e: &str) -> String {
    let ch: Vec<char> = e.chars().filter(|c| !c.is_whitespace()).collect();
    let mut out = String::new();
    let mut i = 0;
    while i < ch.len() {
        match ch[i] {
            '*' => {
                let (prev, next) = (out.chars().last(), ch.get(i + 1));
                if !(prev.is_some_and(|p| p.is_ascii_digit() || p == ')') && next.is_some_and(|c| c.is_ascii_alphabetic() || *c == '(')) {
                    out.push_str("\\cdot ");
                }
            }
            '^' => {
                out.push_str("^{");
                i += 1;
                if ch.get(i) == Some(&'(') {
                    let mut depth = 0;
                    while i < ch.len() {
                        match ch[i] {
                            '(' => depth += 1,
                            ')' => depth -= 1,
                            _ => {}
                        }
                        if depth > 1 || (depth == 1 && ch[i] != '(') {
                            out.push(ch[i]);
                        }
                        i += 1;
                        if depth == 0 {
                            break;
                        }
                    }
                } else {
                    while i < ch.len() && (ch[i].is_ascii_alphanumeric() || ch[i] == '.') {
                        out.push(ch[i]);
                        i += 1;
                    }
                }
                out.push('}');
                continue;
            }
            c => out.push(c),
        }
        i += 1;
    }
    for f in ["sin", "cos", "tan", "ln", "exp"] {
        out = out.replace(&format!("{f}("), &format!("\\{f}("));
    }
    out
}

fn num_tex(v: f64) -> String {
    let r = (v * 1e4).round() / 1e4;
    if (r - r.round()).abs() < 1e-9 {
        format!("{}", r.round() as i64)
    } else {
        format!("{r:.4}").trim_end_matches('0').to_string()
    }
}

/// A numeric reading of a TeX/number string (`3`, `-2`, `1/2`), if it has one.
fn numeric(t: &str) -> Option<f64> {
    t.trim().parse::<f64>().ok().or_else(|| Expr::parse(t.trim()).ok().and_then(|e| e.eval(&[]).ok())).filter(|v| v.is_finite())
}

/// Figure width at scale 1 for `m` machines in series: boxes, the gaps between them and the arrows at both ends.
fn machines_width(m: usize) -> f64 {
    m as f64 * 440.0 + (m as f64 - 1.0) * 260.0 + 2.0 * 340.0
}

fn function_box(s: &mut Session, a: FunctionBoxArgs) -> Result<Outcome> {
    let links: Vec<ChainLink> = match &a.chain {
        Some(c) => {
            if c.is_empty() || c.len() > 5 {
                return Err("chain needs 1 to 5 machines".into());
            }
            if a.expression.is_some() || a.outputs.is_some() || a.rule.is_some() {
                return Err("give either `chain` or `expression`/`rule`/`outputs` (one machine), not both".into());
            }
            c.clone()
        }
        None => vec![ChainLink { expression: a.expression.clone(), var: a.var.clone(), rule: a.rule.clone(), outputs: a.outputs.clone() }],
    };
    let m = links.len();
    // an earlier machine to follow: its outputs become the default inputs and this machine goes below it
    let prev = match &a.after {
        None => None,
        Some(pid) => {
            let boxes = object_boxes(s.scene())?;
            let (Some(whole), Some(first)) = (boxes.get(pid).copied(), boxes.get(&format!("{pid}_box")).copied()) else {
                return Err(ToolError(format!("`{pid}` is not a function_box (no `{pid}_box` found)")));
            };
            let mut outs = vec![];
            while let Some(o) = find_object(s.scene(), &format!("{pid}_out{}", outs.len())) {
                outs.push(o.get("tex").and_then(Value::as_str).unwrap_or("").to_string());
            }
            Some((whole, ((first.y1 - first.y0 - 5.0) / 300.0).clamp(0.2, 3.0), outs))
        }
    };
    let inputs = a.inputs.clone().or_else(|| prev.as_ref().map(|p| p.2.clone()).filter(|o| !o.is_empty())).unwrap_or_else(|| vec!["3".into()]);
    if inputs.is_empty() || inputs.len() > 6 {
        return Err("inputs needs 1 to 6 values".into());
    }
    // run every input through every machine: stages[k][0] is the input, stages[k][j + 1] the output of machine j
    let mut stages: Vec<Vec<String>> = inputs.iter().map(|i| vec![i.clone()]).collect();
    let mut vals: Vec<Option<f64>> = inputs.iter().map(|i| numeric(i)).collect();
    let mut out_vals: Vec<Value> = vec![Value::Null; inputs.len()];
    let mut rules: Vec<String> = vec![];
    for link in &links {
        if link.expression.is_none() && link.outputs.is_none() {
            return Err("give an `expression` (the outputs are computed) or explicit `outputs`".into());
        }
        if let Some(o) = &link.outputs {
            if o.len() != inputs.len() {
                return Err(ToolError(format!("outputs has {} entries for {} inputs", o.len(), inputs.len())));
            }
        }
        let var = link.var.clone().unwrap_or_else(|| "x".into());
        let parsed = link.expression.as_deref().map(|e| Expr::parse(e).map_err(|m| ToolError(format!("expression `{e}`: {m}")))).transpose()?;
        for k in 0..inputs.len() {
            if let Some(o) = link.outputs.as_ref().map(|o| o[k].clone()) {
                vals[k] = numeric(&o);
                stages[k].push(o);
                out_vals[k] = Value::Null;
                continue;
            }
            let shown = stages[k].last().cloned().unwrap_or_default();
            let (Some(v), Some(e)) = (vals[k], &parsed) else {
                return Err(ToolError(format!("input `{shown}` is not a number, so its output cannot be computed: give `outputs` too")));
            };
            let r = e.eval(&[(var.as_str(), v)]).map_err(|m| ToolError(format!("expression at {var} = {shown}: {m}")))?;
            if !r.is_finite() {
                return Err(ToolError(format!("the expression is not finite at {var} = {shown}")));
            }
            vals[k] = Some(r);
            stages[k].push(num_tex(r));
            out_vals[k] = json!(r);
        }
        rules.push(link.rule.clone().or_else(|| link.expression.as_deref().map(expr_tex)).unwrap_or_else(|| "f".into()));
    }
    let outs: Vec<String> = stages.iter().map(|st| st.last().cloned().unwrap_or_default()).collect();
    let hold = a.hold.unwrap_or(1.0);
    if !(hold.is_finite() && hold >= 0.0) {
        return Err(ToolError(format!("hold {hold} must be seconds >= 0")));
    }
    let c = a.common();
    let base = want_id(s, &c, "fbox")?;
    let (vw, vh) = viewport(s);
    let total1 = machines_width(m);
    let kfit = prev.as_ref().map_or(1.0, |p| p.1).min(1200.0 / total1);
    let k = match (a.width, a.scale) {
        (Some(w), _) if w.is_finite() && w > 0.0 => w / total1,
        (Some(w), _) => return Err(ToolError(format!("width {w} must be a number of pixels > 0"))),
        (None, Some(sc)) if sc.is_finite() && sc > 0.0 => kfit * sc,
        (None, Some(sc)) => return Err(ToolError(format!("scale {sc} must be a number > 0"))),
        (None, None) => kfit,
    }
    .clamp(0.15, 3.0);
    // a machine built below another one shrinks to stay inside the frame
    let k = match (&prev, a.at) {
        (Some((whole, _, _)), None) => k.min(((vh - 30.0 - whole.y1) / 324.0).max(0.15)),
        _ => k,
    };
    let [cx, cy] = a.at.unwrap_or_else(|| match &prev {
        Some((whole, _, _)) => [(whole.x0 + whole.x1) / 2.0, whole.y1 + 24.0 * k + 150.0 * k],
        None => [vw / 2.0, vh * 340.0 / 720.0],
    });
    let (bw, bh, cut) = (440.0 * k, 300.0 * k, 36.0 * k);
    let x0 = cx - total1 * k / 2.0;
    let xl_of = |j: usize| x0 + (340.0 + j as f64 * 700.0) * k;
    let col = style_json(&c.style).get("color").cloned().unwrap_or(json!("a"));
    let val_size = (80.0 * k).max(32.0);
    let vy = cy - 78.0 * k;
    let n_in = inputs.len();
    let animate = a.animate != Some(false);
    // without animation the values stand in a column, one pair per row
    let row_y = |kk: usize| if animate { vy } else { vy - kk as f64 * 95.0 * k };
    let keep = a.keep_outputs == Some(true);
    let (in_x0, in_x1) = (xl_of(0) - 260.0 * k, xl_of(0) + 12.0 * k);
    let xr_last = xl_of(m - 1) + bw;
    let out_x0 = xr_last + 70.0 * k;
    let out_end = |kk: usize| if keep && n_in > 1 { xr_last + 260.0 * k - kk as f64 * (190.0 * k / n_in as f64) } else { xr_last + 260.0 * k };
    let arrow_w = (6.0 * k).max(3.0);
    let sfx = |j: usize| if j == 0 { String::new() } else { j.to_string() };

    s.batch("function_box", |s| {
        let mut acc = Acc::new("function_box");
        let mut cur = figure_start(s, &a.start)?;
        let mut parts = vec![];
        for (j, rule) in rules.iter().enumerate() {
            let (bx0, bx1, by0, by1) = (xl_of(j), xl_of(j) + bw, cy - bh / 2.0, cy + bh / 2.0);
            let chars = rule.chars().count().max(1) as f64;
            let rule_size = (625.0 * k / chars).min(90.0 * k).max(36.0 * k);
            acc.make(s, "shape_polygon", format!("{base}_box{}", sfx(j)), json!({"points": [[bx0 + cut, by0], [bx1 - cut, by0], [bx1, by0 + cut], [bx1, by1 - cut], [bx1 - cut, by1], [bx0 + cut, by1], [bx0, by1 - cut], [bx0, by0 + cut]], "style": {"color": col, "width": 5, "fill": col, "fill_opacity": 0.25}}))?;
            acc.make(s, "text_math", format!("{base}_rule{}", sfx(j)), json!({"tex": rule, "at": [(bx0 + bx1) / 2.0, cy], "size": rule_size.round(), "style": {"color": "primary"}}))?;
            make_group(&mut acc, s, &format!("{base}_machine{}", sfx(j)), vec![format!("{base}_box{}", sfx(j)), format!("{base}_rule{}", sfx(j))], None)?;
            parts.push(format!("{base}_machine{}", sfx(j)));
        }
        acc.make(s, "shape_arrow", format!("{base}_in_arrow"), json!({"from": [xl_of(0) - 340.0 * k, cy], "to": [xl_of(0) - 8.0 * k, cy], "style": {"color": "muted", "width": arrow_w}}))?;
        acc.make(s, "shape_arrow", format!("{base}_out_arrow"), json!({"from": [xr_last + 8.0 * k, cy], "to": [xr_last + 340.0 * k, cy], "style": {"color": "muted", "width": arrow_w}}))?;
        parts.push(format!("{base}_in_arrow"));
        for j in 1..m {
            acc.make(s, "shape_arrow", format!("{base}_link{j}"), json!({"from": [xl_of(j - 1) + bw + 8.0 * k, cy], "to": [xl_of(j) - 8.0 * k, cy], "style": {"color": "muted", "width": arrow_w}}))?;
            parts.push(format!("{base}_link{j}"));
        }
        parts.push(format!("{base}_out_arrow"));
        let mut gc = c.clone();
        gc.reveal = None;
        make_group(&mut acc, s, &base, parts, Some(&gc))?;
        let mut end = cur;
        for (kk, st) in stages.iter().enumerate() {
            let (iid, oid) = (format!("{base}_in{kk}"), format!("{base}_out{kk}"));
            let (iy, oy) = (row_y(kk), row_y(kk));
            acc.make(s, "text_math", iid.clone(), json!({"tex": st[0], "at": [in_x0, iy], "size": val_size, "group": base, "style": {"color": "accent"}}))?;
            let o_at = if animate { out_x0 } else { out_end(0) };
            acc.make(s, "text_math", oid.clone(), json!({"tex": outs[kk], "at": [o_at, oy], "size": val_size, "group": base, "style": {"color": "good"}}))?;
            if animate {
                for j in 0..m - 1 {
                    acc.make(s, "text_math", format!("{base}_mid{kk}_{j}"), json!({"tex": st[j + 1], "at": [xl_of(j) + bw + 70.0 * k, vy], "size": val_size, "group": base, "style": {"color": "warn"}}))?;
                }
            }
        }
        reveal_figure(&mut acc, s, &base, a.reveal, &mut cur)?;
        end = end.max(cur);
        if animate {
            for kk in 0..n_in {
                let (iid, oid) = (format!("{base}_in{kk}"), format!("{base}_out{kk}"));
                // the previous output leaves as the next input enters
                let t0 = cur;
                if kk > 0 && !keep {
                    anim(&mut acc, s, "anim_fade_out", json!({"target": format!("{base}_out{}", kk - 1), "start": t0, "duration": 0.4}))?;
                }
                seq(&mut acc, s, &mut cur, "anim_fade_in", json!({"target": iid, "duration": 0.5}))?;
                seq(&mut acc, s, &mut cur, "anim_wait", json!({"seconds": 0.3}))?;
                let (st, _) = seq(&mut acc, s, &mut cur, "anim_move", json!({"target": iid, "to": [in_x1, vy], "duration": 1.0}))?;
                anim(&mut acc, s, "anim_fade_out", json!({"target": iid, "start": st, "duration": 1.0}))?;
                for j in 0..m {
                    let machine = format!("{base}_machine{}", sfx(j));
                    seq(&mut acc, s, &mut cur, "anim_scale", json!({"target": machine, "factor": 1.07, "duration": 0.25}))?;
                    seq(&mut acc, s, &mut cur, "anim_scale", json!({"target": machine, "factor": 1.0 / 1.07, "duration": 0.25}))?;
                    if j + 1 < m {
                        let mid_id = format!("{base}_mid{kk}_{j}");
                        let st = cur;
                        seq(&mut acc, s, &mut cur, "anim_fade_in", json!({"target": mid_id, "duration": 0.4}))?;
                        seq(&mut acc, s, &mut cur, "anim_move", json!({"target": mid_id, "to": [xl_of(j + 1) + 12.0 * k, vy], "start": st, "duration": 1.0}))?;
                        anim(&mut acc, s, "anim_fade_out", json!({"target": mid_id, "start": st + 0.6, "duration": 0.4}))?;
                    }
                }
                let st = cur;
                seq(&mut acc, s, &mut cur, "anim_fade_in", json!({"target": oid, "duration": 0.4}))?;
                seq(&mut acc, s, &mut cur, "anim_move", json!({"target": oid, "to": [out_end(kk), vy], "start": st, "duration": 1.0}))?;
                if hold > 0.0 {
                    seq(&mut acc, s, &mut cur, "anim_wait", json!({"seconds": hold}))?;
                }
                end = end.max(cur);
            }
        }
        acc.out.summary = format!("function machine `{base}` with rule {}: {}", rules.join(" then "), stages.iter().map(|st| st.join(" -> ")).collect::<Vec<_>>().join(", "));
        acc.out.data = json!({"group": base, "rule": rules[0], "rules": rules, "inputs": inputs, "outputs": outs, "output_values": out_vals, "stages": stages, "end": r3(end), "scale": r3(k),
            "machine": format!("{base}_machine"), "machines": (0..m).map(|j| format!("{base}_machine{}", sfx(j))).collect::<Vec<_>>(),
            "input_ids": (0..n_in).map(|kk| format!("{base}_in{kk}")).collect::<Vec<_>>(), "output_ids": (0..n_in).map(|kk| format!("{base}_out{kk}")).collect::<Vec<_>>()});
        Ok(acc.out)
    })
}
