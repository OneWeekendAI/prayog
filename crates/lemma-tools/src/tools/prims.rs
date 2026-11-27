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
use lemma_core::expr::Expr;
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
    /// Seconds the items take to leave or arrive and the beam to settle (default 1).
    pub duration: Option<f64>,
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
        /// The pivot of the beam on the canvas [x, y] (default [640, 250]).
        at: Option<[f64; 2]>,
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
        tool!("balance_scale", "primitives", 2, "A two-pan balance scale. `left` and `right` hold unit weights (numbers), unknown boxes (\"x\", \"2x\") or labelled boxes {label, weight}; the beam tilts toward the heavier side by an expression of two weight variables `<id>_wl`, `<id>_wr`, so it follows any tween of them. `steps` animate removing or adding items (use `both` for equal operations: remove 3 from both sides and the beam stays level). Items are `<id>_L<k>` and `<id>_R<k>`; returns the weights and final balance in data.", BalanceScaleArgs, r#"{"left":["x",3],"right":[7],"steps":[{"remove":{"both":3}}],"id":"scale"}"#, balance_scale),
        tool!("function_box", "primitives", 2, "A function machine: a box with the rule on it, an input arrow and an output arrow. Each input (TeX) slides in and fades into the box, the box pulses, and the output (computed from `expression` with the evaluator, or given in `outputs`) emerges and slides out. Returns the outputs in data. Parts: `<id>_box`, `<id>_rule`, `<id>_in_arrow`, `<id>_out_arrow`, values `<id>_in<k>`, `<id>_out<k>`.", FunctionBoxArgs, r#"{"expression":"2*x+1","inputs":["3"],"id":"machine"}"#, function_box),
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
    f64::from((lemma_core::audience::sizes(s.scene().get("audience").and_then(Value::as_str)).value as f64 * k) as f32).round()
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
const PER_ROW: usize = 4;
const MAX_ITEMS: usize = 12;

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
    let mut plan: Vec<(Vec<Op>, f64)> = vec![];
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
                            if sides[side].len() >= MAX_ITEMS {
                                return Err(ToolError(format!("step {si}: a pan holds at most {MAX_ITEMS} items")));
                            }
                            sides[side].push(tok);
                            present[side].push(true);
                            ops.push(Op { side, idx: sides[side].len() - 1, add: true });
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
        plan.push((ops, dur));
    }
    for (i, side) in sides.iter().enumerate() {
        if side.len() > MAX_ITEMS {
            return Err(ToolError(format!("the {} pan would hold {} items; at most {MAX_ITEMS}", if i == 0 { "left" } else { "right" }, side.len())));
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
    let c = a.common();
    let base = want_id(s, &c, "scale")?;
    let (wl, wr) = (format!("{base}_wl"), format!("{base}_wr"));
    let init_w = [0, 1].map(|k| sides[k].iter().take(initial[k]).map(|t| t.weight).sum::<f64>());
    // beam turn (the sign convention of the transform is counter-clockwise on screen, so the beam gets minus this): the heavier side goes down, saturating at about 15 degrees
    let tilt = format!("{}*atan(0.6*(({wr})-({wl})))", n(0.26 * 2.0 / std::f64::consts::PI));
    let [px, py] = a.at.unwrap_or([viewport(s).0 / 2.0, 250.0]);
    let dish_top = py + HANG;
    let lab = 34.0;

    s.batch("balance_scale", |s| {
        let mut acc = Acc::new("balance_scale");
        for (v, w) in [(&wl, init_w[0]), (&wr, init_w[1])] {
            let o = call_nested(s, "balance_scale", "var_add", json!({"name": v, "value": w}))?;
            acc.out.created.extend(o.created);
        }
        // stand
        let base_y = dish_top + 28.0 + 82.0;
        acc.make(s, "shape_polygon", format!("{base}_base"), json!({"points": [[px - 120.0, base_y], [px + 120.0, base_y], [px + 80.0, base_y - 30.0], [px - 80.0, base_y - 30.0]], "style": {"color": "muted", "width": 3, "fill": "muted", "fill_opacity": 0.35}}))?;
        acc.make(s, "shape_polygon", format!("{base}_pillar"), json!({"points": [[px - 9.0, py], [px + 9.0, py], [px + 9.0, base_y - 30.0], [px - 9.0, base_y - 30.0]], "style": {"color": "muted", "width": 3, "fill": "muted", "fill_opacity": 0.35}}))?;
        // beam with its two end knobs: one group that turns about the pivot
        acc.make(s, "shape_polygon", format!("{base}_bar"), json!({"points": [[px - BEAM_L - 14.0, py - 9.0], [px + BEAM_L + 14.0, py - 9.0], [px + BEAM_L + 14.0, py + 9.0], [px - BEAM_L - 14.0, py + 9.0]], "style": {"color": "accent", "width": 3, "fill": "accent", "fill_opacity": 0.55}}))?;
        let mut beam = vec![format!("{base}_bar")];
        for (nm, sx) in [("endl", -1.0), ("endr", 1.0)] {
            acc.make(s, "shape_point", format!("{base}_{nm}"), json!({"at": [px + sx * BEAM_L, py], "radius": 9, "style": {"color": "accent"}}))?;
            beam.push(format!("{base}_{nm}"));
        }
        make_group(&mut acc, s, &format!("{base}_beam"), beam, None)?;
        // pans: strings, dish and their contents; they hang from the beam ends and stay level
        let mut pans = vec![];
        let mut tok_ids: [Vec<String>; 2] = [vec![], vec![]];
        for side in 0..2 {
            let (tag, cxp) = if side == 0 { ("L", px - BEAM_L) } else { ("R", px + BEAM_L) };
            let mut parts = vec![];
            for (k, sx) in [-1.0, 1.0].iter().enumerate() {
                let id = format!("{base}_{tag}str{k}");
                acc.make(s, "shape_segment", id.clone(), json!({"from": [cxp, py], "to": [cxp + sx * PAN_W, dish_top], "style": {"color": "muted", "width": 2.5}}))?;
                parts.push(id);
            }
            let dish = format!("{base}_{tag}dish");
            acc.make(s, "shape_polygon", dish.clone(), json!({"points": [[cxp - PAN_W - 8.0, dish_top], [cxp + PAN_W + 8.0, dish_top], [cxp + PAN_W * 0.7, dish_top + 28.0], [cxp - PAN_W * 0.7, dish_top + 28.0]], "style": {"color": "a", "width": 3, "fill": "a", "fill_opacity": 0.3}}))?;
            parts.push(dish);
            for (k, t) in sides[side].iter().enumerate() {
                let (col, row) = (k % PER_ROW, k / PER_ROW);
                let sx = cxp - (PER_ROW as f64 - 1.0) * SLOT / 2.0 + col as f64 * SLOT;
                let id = format!("{base}_{tag}{k}");
                match &t.kind {
                    Kind::Unit => {
                        let sy = dish_top - 4.0 - 18.0 - row as f64 * SLOT;
                        acc.make(s, "shape_point", id.clone(), json!({"at": [sx, sy], "radius": 18, "style": {"color": "warn"}}))?;
                    }
                    Kind::Unknown | Kind::Boxed(_) => {
                        let sy = dish_top - 4.0 - 23.0 - row as f64 * SLOT;
                        let (label, colr) = match &t.kind {
                            Kind::Boxed(l) => (l.clone(), "c"),
                            _ => (unknown.clone(), "good"),
                        };
                        acc.make(s, "shape_rect", format!("{id}_b"), json!({"at": [sx, sy], "width": 44, "height": 44, "style": {"color": colr, "width": 3, "fill": colr, "fill_opacity": 0.4}}))?;
                        acc.make(s, "text_math", format!("{id}_t"), json!({"tex": label, "at": [sx, sy], "size": lab, "style": {"color": "primary"}}))?;
                        make_group(&mut acc, s, &id, vec![format!("{id}_b"), format!("{id}_t")], None)?;
                    }
                }
                parts.push(id.clone());
                tok_ids[side].push(id);
            }
            let pid = format!("{base}_pan{tag}");
            make_group(&mut acc, s, &pid, parts, None)?;
            pans.push(pid);
        }
        acc.make(s, "shape_point", format!("{base}_pivot"), json!({"at": [px, py], "radius": 13, "style": {"color": "primary"}}))?;
        let mut all = vec![format!("{base}_base"), format!("{base}_pillar"), format!("{base}_beam"), pans[0].clone(), pans[1].clone(), format!("{base}_pivot")];
        all.dedup();
        make_group(&mut acc, s, &base, all, Some(&c))?;
        // the beam and pans follow the weights through transforms written as expressions
        let t = format!("({tilt})");
        s.edit(|d| {
            let set = |d: &mut crate::session::Doc, id: &str, tf: Value| -> Result<()> {
                let o = crate::scene::find_object_mut(&mut d.scene, id).and_then(Value::as_object_mut).ok_or_else(|| ToolError(format!("`{id}` vanished")))?;
                o.insert("transform".into(), tf);
                Ok(())
            };
            set(d, &format!("{base}_beam"), json!({"rotate": format!("-{t}"), "origin": [n(px), n(py)]}))?;
            set(d, &pans[0], json!({"translate": [format!("{}*(1-cos{t})", n(BEAM_L)), format!("-{}*sin{t}", n(BEAM_L))]}))?;
            set(d, &pans[1], json!({"translate": [format!("{}*(cos{t}-1)", n(BEAM_L)), format!("{}*sin{t}", n(BEAM_L))]}))
        })?;
        // tokens added by steps stay hidden until their step
        let mut end = 0.0f64;
        let mut cur_w = init_w;
        let mut first_wait = true;
        let mut removed_ids: Vec<String> = vec![];
        let mut added_ids: Vec<String> = vec![];
        for (ops, dur) in &plan {
            let (_, e) = anim(&mut acc, s, "anim_wait", json!({"seconds": hold}))?;
            let _ = first_wait;
            first_wait = false;
            let mut start: Option<f64> = None;
            let mut put = |acc: &mut Acc, s: &mut Session, tool: &str, mut args: Value| -> Result<()> {
                if let Some(st) = start {
                    args["start"] = json!(st);
                }
                args["duration"] = json!(dur);
                let (st, _) = anim(acc, s, tool, args)?;
                start.get_or_insert(st);
                Ok(())
            };
            let mut next_w = cur_w;
            for op in ops {
                let id = tok_ids[op.side][op.idx].clone();
                let w = sides[op.side][op.idx].weight;
                if op.add {
                    put(&mut acc, s, "anim_fade_in", json!({"target": id}))?;
                    next_w[op.side] += w;
                    added_ids.push(id);
                } else {
                    put(&mut acc, s, "anim_fade_out", json!({"target": id}))?;
                    next_w[op.side] -= w;
                    removed_ids.push(id);
                }
            }
            for (k, v) in [&wl, &wr].into_iter().enumerate() {
                if (next_w[k] - cur_w[k]).abs() > 1e-12 {
                    put(&mut acc, s, "anim_tween_var", json!({"var": v, "to": next_w[k].max(0.0)}))?;
                }
            }
            cur_w = next_w;
            end = start.unwrap_or(e) + dur;
        }
        if !plan.is_empty() {
            let (_, e) = anim(&mut acc, s, "anim_wait", json!({"seconds": hold}))?;
            end = end.max(e);
        }
        // tokens that appear later have no actions before their fade-in: they are hidden until then
        acc.out.summary = format!("balance scale `{base}`: left {} vs right {} (x = {}){}", n(init_w[0]), n(init_w[1]), n(x), if plan.is_empty() { String::new() } else { format!(", {} steps, ends level: {}", plan.len(), (cur_w[0] - cur_w[1]).abs() < 1e-9) });
        acc.out.data = json!({
            "group": base, "left_var": wl, "right_var": wr, "tilt_expr": tilt, "x_value": x,
            "left": tok_ids[0], "right": tok_ids[1],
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

fn function_box(s: &mut Session, a: FunctionBoxArgs) -> Result<Outcome> {
    let var = a.var.clone().unwrap_or_else(|| "x".into());
    let inputs = a.inputs.clone().unwrap_or_else(|| vec!["3".into()]);
    if inputs.is_empty() || inputs.len() > 6 {
        return Err("inputs needs 1 to 6 values".into());
    }
    if a.expression.is_none() && a.outputs.is_none() {
        return Err("give an `expression` (the outputs are computed) or explicit `outputs`".into());
    }
    if let Some(o) = &a.outputs {
        if o.len() != inputs.len() {
            return Err(ToolError(format!("outputs has {} entries for {} inputs", o.len(), inputs.len())));
        }
    }
    let parsed = a.expression.as_deref().map(|e| Expr::parse(e).map_err(|m| ToolError(format!("expression `{e}`: {m}")))).transpose()?;
    let mut outs: Vec<String> = vec![];
    let mut out_vals: Vec<Value> = vec![];
    for (k, inp) in inputs.iter().enumerate() {
        if let Some(o) = a.outputs.as_ref().map(|o| o[k].clone()) {
            outs.push(o);
            out_vals.push(Value::Null);
            continue;
        }
        let val = inp.trim().parse::<f64>().ok().or_else(|| Expr::parse(inp.trim()).ok().and_then(|e| e.eval(&[]).ok()));
        let (Some(v), Some(e)) = (val, &parsed) else {
            return Err(ToolError(format!("input `{inp}` is not a number, so its output cannot be computed: give `outputs` too")));
        };
        let r = e.eval(&[(var.as_str(), v)]).map_err(|m| ToolError(format!("expression at {var} = {inp}: {m}")))?;
        if !r.is_finite() {
            return Err(ToolError(format!("the expression is not finite at {var} = {inp}")));
        }
        outs.push(num_tex(r));
        out_vals.push(json!(r));
    }
    let rule = a.rule.clone().or_else(|| a.expression.as_deref().map(expr_tex)).unwrap_or_else(|| "f".into());
    let hold = a.hold.unwrap_or(1.0);
    if !(hold.is_finite() && hold >= 0.0) {
        return Err(ToolError(format!("hold {hold} must be seconds >= 0")));
    }
    let c = a.common();
    let base = want_id(s, &c, "fbox")?;
    let (vw, _) = viewport(s);
    let [cx, cy] = a.at.unwrap_or([vw / 2.0, 340.0]);
    let (bw, bh, cut) = (340.0, 240.0, 32.0);
    let (xl, xr) = (cx - bw / 2.0, cx + bw / 2.0);
    let col = style_json(&c.style).get("color").cloned().unwrap_or(json!("a"));
    let rule_size = (72.0 - (rule.chars().count() as f64 - 6.0).max(0.0) * 4.0).clamp(36.0, 72.0);
    let vy = cy - 78.0;
    let (in_x0, in_x1) = (xl - 300.0, xl + 12.0);
    let (out_x0, out_x1) = (xr + 70.0, xr + 300.0);

    s.batch("function_box", |s| {
        let mut acc = Acc::new("function_box");
        let (bx0, bx1, by0, by1) = (xl, xr, cy - bh / 2.0, cy + bh / 2.0);
        acc.make(s, "shape_polygon", format!("{base}_box"), json!({"points": [[bx0 + cut, by0], [bx1 - cut, by0], [bx1, by0 + cut], [bx1, by1 - cut], [bx1 - cut, by1], [bx0 + cut, by1], [bx0, by1 - cut], [bx0, by0 + cut]], "style": {"color": col, "width": 5, "fill": col, "fill_opacity": 0.25}}))?;
        acc.make(s, "text_math", format!("{base}_rule"), json!({"tex": rule, "at": [cx, cy], "size": rule_size, "style": {"color": "primary"}}))?;
        make_group(&mut acc, s, &format!("{base}_machine"), vec![format!("{base}_box"), format!("{base}_rule")], None)?;
        acc.make(s, "shape_arrow", format!("{base}_in_arrow"), json!({"from": [xl - 380.0, cy], "to": [xl - 8.0, cy], "style": {"color": "muted", "width": 6}}))?;
        acc.make(s, "shape_arrow", format!("{base}_out_arrow"), json!({"from": [xr + 8.0, cy], "to": [xr + 380.0, cy], "style": {"color": "muted", "width": 6}}))?;
        make_group(&mut acc, s, &base, vec![format!("{base}_machine"), format!("{base}_in_arrow"), format!("{base}_out_arrow")], Some(&c))?;
        let animate = a.animate != Some(false);
        let mut end = 0.0;
        for (k, inp) in inputs.iter().enumerate() {
            let (iid, oid) = (format!("{base}_in{k}"), format!("{base}_out{k}"));
            acc.make(s, "text_math", iid.clone(), json!({"tex": inp, "at": [in_x0, vy], "size": 80, "group": base, "style": {"color": "accent"}}))?;
            acc.make(s, "text_math", oid.clone(), json!({"tex": outs[k], "at": [out_x0, vy], "size": 80, "group": base, "style": {"color": "good"}}))?;
            if !animate {
                continue;
            }
            anim(&mut acc, s, "anim_fade_in", json!({"target": iid, "duration": 0.5}))?;
            anim(&mut acc, s, "anim_wait", json!({"seconds": 0.3}))?;
            let (st, _) = anim(&mut acc, s, "anim_move", json!({"target": iid, "to": [in_x1, vy], "duration": 1.0}))?;
            anim(&mut acc, s, "anim_fade_out", json!({"target": iid, "start": st, "duration": 1.0}))?;
            anim(&mut acc, s, "anim_scale", json!({"target": format!("{base}_machine"), "factor": 1.07, "duration": 0.25}))?;
            anim(&mut acc, s, "anim_scale", json!({"target": format!("{base}_machine"), "factor": 1.0 / 1.07, "duration": 0.25}))?;
            let (st, _) = anim(&mut acc, s, "anim_fade_in", json!({"target": oid, "duration": 0.4}))?;
            anim(&mut acc, s, "anim_move", json!({"target": oid, "to": [out_x1, vy], "start": st, "duration": 1.0}))?;
            let (_, e) = anim(&mut acc, s, "anim_wait", json!({"seconds": hold}))?;
            end = e;
            if k + 1 < inputs.len() {
                let (_, e) = anim(&mut acc, s, "anim_fade_out", json!({"target": oid, "duration": 0.4}))?;
                end = e;
            }
        }
        acc.out.summary = format!("function machine `{base}` with rule {rule}: {}", inputs.iter().zip(&outs).map(|(i, o)| format!("{i} -> {o}")).collect::<Vec<_>>().join(", "));
        acc.out.data = json!({"group": base, "rule": rule, "inputs": inputs, "outputs": outs, "output_values": out_vals, "end": r3(end),
            "machine": format!("{base}_machine"), "input_ids": (0..inputs.len()).map(|k| format!("{base}_in{k}")).collect::<Vec<_>>(), "output_ids": (0..inputs.len()).map(|k| format!("{base}_out{k}")).collect::<Vec<_>>()});
        let _ = arr;
        Ok(acc.out)
    })
}
