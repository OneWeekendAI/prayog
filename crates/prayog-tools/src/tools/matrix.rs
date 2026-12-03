//! Tier 2 `matrix_grid` and `matrix_row_op` (toolset linear): an m x n matrix of tiles with brackets, and row
//! operations on it (swap, scale, add a multiple) animated onto the timeline. Built ONLY by calling tier-1 tools
//! (`shape_polygon`, `shape_segment`, `text_add`, `group_create`, `anim_fade_in`, `anim_fade_out`, `anim_recolor`).
//!
//! The current values are exact rationals and live on the group object (field `mg`), so successive operations chain.
use super::build::*;
use super::linear::{style_json, want_id};
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::{call_nested, ToolDef};
use crate::scene::{action_span, arr, find_object, find_object_mut};
use crate::session::Session;
use crate::tool;
use serde_json::{json, Value};
use std::cmp::Ordering;

// ---------------------------------------------------------------- exact rationals

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Q {
    n: i128,
    d: i128,
}

fn gcd(a: i128, b: i128) -> i128 {
    let (mut a, mut b) = (a.abs(), b.abs());
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

impl Q {
    pub const ZERO: Q = Q { n: 0, d: 1 };
    pub fn new(n: i128, d: i128) -> Result<Q> {
        if d == 0 {
            return Err("division by zero".into());
        }
        let g = gcd(n, d).max(1);
        let s = if d < 0 { -1 } else { 1 };
        Ok(Q { n: s * n / g, d: s * d / g })
    }
    pub fn is_zero(&self) -> bool {
        self.n == 0
    }
    pub fn plus(self, o: Q) -> Result<Q> {
        Q::new(self.n.checked_mul(o.d).and_then(|a| o.n.checked_mul(self.d).and_then(|b| a.checked_add(b))).ok_or("number too large")?, self.d.checked_mul(o.d).ok_or("number too large")?)
    }
    pub fn times(self, o: Q) -> Result<Q> {
        Q::new(self.n.checked_mul(o.n).ok_or("number too large")?, self.d.checked_mul(o.d).ok_or("number too large")?)
    }
    pub fn sign(&self) -> Ordering {
        self.n.cmp(&0)
    }
    pub fn to_f64(self) -> f64 {
        self.n as f64 / self.d as f64
    }
    /// A float that is a short decimal or fraction (denominator up to 10000).
    pub fn from_f64(v: f64) -> Result<Q> {
        if !v.is_finite() {
            return Err("matrix entries must be finite".into());
        }
        for d in 1..=10000i128 {
            let nn = (v * d as f64).round();
            if (nn / d as f64 - v).abs() < 1e-9 && nn.abs() < 1e15 {
                return Q::new(nn as i128, d);
            }
        }
        Err(ToolError(format!("{v} is not a short fraction; give it as text like \"1/3\"")))
    }
    /// "3", "-2", "1/2", "-3/4", "0.25".
    pub fn parse(t: &str) -> Result<Q> {
        let t = t.trim().replace('\u{2212}', "-");
        let bad = || ToolError(format!("`{t}` is not a number or fraction"));
        if let Some((a, b)) = t.split_once('/') {
            let (a, b) = (Q::parse(a)?, Q::parse(b)?);
            if b.is_zero() {
                return Err(bad());
            }
            return a.times(Q::new(b.d, b.n)?);
        }
        if let Ok(i) = t.parse::<i128>() {
            return Ok(Q { n: i, d: 1 });
        }
        t.parse::<f64>().map_err(|_| bad()).and_then(Q::from_f64)
    }
}

impl std::fmt::Display for Q {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.d == 1 {
            write!(f, "{}", self.n)
        } else {
            write!(f, "{}/{}", self.n, self.d)
        }
    }
}

/// Row-reduce helpers shared by the tool and its tests.
pub fn apply_op(m: &mut [Vec<Q>], op: &RowOp) -> Result<()> {
    match *op {
        RowOp::Swap(i, j) => m.swap(i, j),
        RowOp::Scale(i, k) => {
            for x in m[i].iter_mut() {
                *x = x.times(k)?;
            }
        }
        RowOp::Add(t, s, k) => {
            let src = m[s].clone();
            for (x, y) in m[t].iter_mut().zip(src) {
                *x = x.plus(y.times(k)?)?;
            }
        }
    }
    Ok(())
}

/// A row operation on 0-based rows.
#[derive(Debug, Clone, Copy)]
pub enum RowOp {
    Swap(usize, usize),
    Scale(usize, Q),
    Add(usize, usize, Q),
}

// ---------------------------------------------------------------- args

/// A matrix entry: a number or short text such as "1/2".
#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
#[serde(untagged)]
pub enum Cell {
    Num(f64),
    Text(String),
}

fn cell_str(c: &Cell) -> String {
    match c {
        Cell::Num(v) => Q::from_f64(*v).map(|q| q.to_string()).unwrap_or_else(|_| n(*v)),
        Cell::Text(t) => t.trim().replace('\u{2212}', "-"),
    }
}

shape_args!(
    MatrixGridArgs {
        /// The entries, row by row: numbers or short text/fractions ("1/2"). All rows the same length.
        rows: Vec<Vec<Cell>>,
        /// Centre of the whole matrix on the canvas [x, y] (default the canvas centre [640, 360]).
        at: Option<[f64; 2]>,
        /// Cell size in scene units: one number (square) or [w, h] (default from the audience text size).
        cell_size: Option<Vec<f64>>,
        /// Draw an augmentation bar after this many columns (3 for [A | b] with a 3x3 A).
        augment: Option<usize>,
        /// Rows (1-based) to tint as highlighted.
        highlight_rows: Option<Vec<usize>>,
        /// Columns (1-based) to tint as highlighted.
        highlight_cols: Option<Vec<usize>>,
        /// Cells [row, col] (1-based) to tint as highlighted.
        highlight_cells: Option<Vec<[usize; 2]>>,
        /// Entry text size (default the audience value size, at least 28).
        text_size: Option<f64>,
    }
);

shape_args!(
    MatrixRowOpArgs {
        /// The matrix_grid (its id) to operate on.
        matrix: String,
        /// "swap" (needs i, j) | "scale" (needs i, k) | "add" (needs target, source, k: target += k * source).
        op: String,
        /// Row (1-based) for scale; first row for swap.
        i: Option<usize>,
        /// Second row (1-based) for swap.
        j: Option<usize>,
        /// Row that changes (1-based) for add.
        target: Option<usize>,
        /// Row that is multiplied and added (1-based) for add.
        source: Option<usize>,
        /// The factor: a number or exact text like "1/2" or "-3".
        k: Option<Cell>,
        /// Scene time the operation starts (default: after everything so far).
        start: Option<f64>,
    }
);

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!("matrix_grid", "linear", 2, "An m x n matrix of entries (numbers or short text/fractions) on 2.5D tiles with brackets, centred at `at`, cell_size, optional `augment` bar for [A | b] (columns before the bar), highlight_rows / highlight_cols / highlight_cells (1-based). style \"flat\" gives plain tiles. Ids (1-based): <id>_t<i>_<j> tile, <id>_c<i>_<j> entry, <id>_brl*, <id>_brr* brackets, <id>_bar; the whole matrix is group <id>. Entries are stored as exact fractions for matrix_row_op. Returns the matrix in `data`.", MatrixGridArgs, r#"{"rows":[[1,2,3],[2,5,8]],"augment":2,"id":"m"}"#, matrix_grid),
        tool!("matrix_row_op", "linear", 2, "A row operation on a matrix_grid, appended to the timeline: swap i j | scale i k | add target source k (target += k * source). The rows light up, a label such as \"R2 <- R2 - 2 R1\" appears, the changed entries cross-fade to the new exact values (fractions like 1/2 or -3), then everything settles. The new values are stored, so the next operation chains. Returns the new matrix, the label, zero_rows, and for augmented systems `inconsistent` and (when reduced) the `solution`. Errors: scaling by 0, a zero k, equal rows, rows out of range.", MatrixRowOpArgs, r#"{"matrix":"m","op":"add","target":2,"source":1,"k":-2}"#, matrix_row_op),
    ]
}

// ---------------------------------------------------------------- matrix_grid

fn wh(v: &Option<Vec<f64>>, dflt: (f64, f64)) -> Result<(f64, f64)> {
    let (w, h) = match v.as_deref() {
        None => dflt,
        Some([a]) => (*a, *a),
        Some([a, b]) => (*a, *b),
        _ => return Err("cell_size is one number or [w, h]".into()),
    };
    if !(w >= 20.0 && h >= 20.0 && w.is_finite() && h.is_finite()) {
        return Err("cell_size must be at least 20".into());
    }
    Ok((w, h))
}

const NEUTRAL: &str = "muted";
const LIT: &str = "accent";

fn matrix_grid(s: &mut Session, a: MatrixGridArgs) -> Result<Outcome> {
    let m = a.rows.len();
    if m == 0 || m > 10 {
        return Err("a matrix has 1 to 10 rows".into());
    }
    let nc = a.rows[0].len();
    if nc == 0 || nc > 10 || a.rows.iter().any(|r| r.len() != nc) {
        return Err("every row needs the same number of entries (1 to 10)".into());
    }
    if a.augment.is_some_and(|k| k == 0 || k >= nc) {
        return Err(ToolError(format!("augment must be between 1 and {} (columns before the bar)", nc - 1)));
    }
    let texts: Vec<Vec<String>> = a.rows.iter().map(|r| r.iter().map(cell_str).collect()).collect();
    let vals: Vec<Vec<String>> = texts
        .iter()
        .map(|r| r.iter().map(|t| Q::parse(t).map(|q| q.to_string()).unwrap_or_else(|_| t.clone())).collect())
        .collect();
    let sizes = prayog_core::audience::sizes(s.scene().get("audience").and_then(Value::as_str));
    let ts = a.text_size.unwrap_or_else(|| f64::from(sizes.value).max(28.0));
    if !(ts >= 12.0 && ts.is_finite()) {
        return Err("text_size must be at least 12".into());
    }
    let longest = texts.iter().flatten().map(|t| t.chars().count()).max().unwrap_or(1) as f64;
    let (cw, ch) = wh(&a.cell_size, ((ts * 0.62 * (longest + 1.0)).max(ts * 2.4).round(), (ts * 1.9).round()))?;
    let (cx, cy) = {
        let p = a.at.unwrap_or([640.0, 360.0]);
        (p[0], p[1])
    };
    let aug = a.augment;
    let bargap = if aug.is_some() { (cw * 0.4).round() } else { 0.0 };
    let (tw, th) = (nc as f64 * cw + bargap, m as f64 * ch);
    let (x0, y0) = (cx - tw / 2.0, cy - th / 2.0);
    let colx = |j: usize| x0 + j as f64 * cw + if aug.is_some_and(|k| j >= k) { bargap } else { 0.0 };
    let rowy = |i: usize| y0 + i as f64 * ch;

    let c = a.common();
    let base = want_id(s, &c, "mat")?;
    let mut look = style_json(&a.style);
    look.remove("width");
    let user_col = look.remove("color");
    look.entry("preset").or_insert(json!("raised"));
    let lit = |i: usize, j: usize| -> bool {
        a.highlight_rows.as_ref().is_some_and(|r| r.contains(&(i + 1)))
            || a.highlight_cols.as_ref().is_some_and(|r| r.contains(&(j + 1)))
            || a.highlight_cells.as_ref().is_some_and(|r| r.contains(&[i + 1, j + 1]))
    };
    for r in a.highlight_rows.iter().flatten() {
        if *r == 0 || *r > m {
            return Err(ToolError(format!("highlight row {r} is outside 1..={m}")));
        }
    }
    for k in a.highlight_cols.iter().flatten() {
        if *k == 0 || *k > nc {
            return Err(ToolError(format!("highlight column {k} is outside 1..={nc}")));
        }
    }
    for [r, k] in a.highlight_cells.iter().flatten() {
        if *r == 0 || *r > m || *k == 0 || *k > nc {
            return Err(ToolError(format!("highlight cell [{r}, {k}] is outside the {m} x {nc} matrix")));
        }
    }
    s.batch("matrix_grid", |s| {
        let mut ids: Vec<String> = vec![];
        let mut make = |s: &mut Session, tool: &str, id: String, args: Value| -> Result<()> {
            let mut args = args;
            args["id"] = json!(id);
            call_nested(s, "matrix_grid", tool, args)?;
            ids.push(id);
            Ok(())
        };
        let inset = (cw.min(ch) * 0.05).max(2.0);
        for i in 0..m {
            for j in 0..nc {
                let col = if lit(i, j) { LIT.to_string() } else { user_col.as_ref().and_then(Value::as_str).map(String::from).unwrap_or_else(|| NEUTRAL.to_string()) };
                let (xa, xb, ya, yb) = (colx(j) + inset, colx(j) + cw - inset, rowy(i) + inset, rowy(i) + ch - inset);
                let mut st = look.clone();
                st.insert("color".into(), json!(col));
                st.insert("fill".into(), json!(col));
                st.insert("fill_opacity".into(), json!(if lit(i, j) { 0.55 } else { 0.35 }));
                st.insert("width".into(), json!(1.5));
                make(s, "shape_polygon", format!("{base}_t{}_{}", i + 1, j + 1), json!({"points": [[xa, ya], [xb, ya], [xb, yb], [xa, yb]], "style": st}))?;
            }
        }
        // brackets: a vertical stroke with serifs pointing inwards
        let (bx0, bx1) = (x0 - cw * 0.12, x0 + tw + cw * 0.12);
        let serif = cw * 0.16;
        let bst = json!({"color": "primary", "width": 4});
        for (tag, bx, dir) in [("l", bx0, 1.0), ("r", bx1, -1.0)] {
            let tag = if tag == "l" { "brl" } else { "brr" };
            make(s, "shape_segment", format!("{base}_{tag}"), json!({"from": [bx, y0], "to": [bx, y0 + th], "style": bst}))?;
            make(s, "shape_segment", format!("{base}_{tag}t"), json!({"from": [bx, y0], "to": [bx + dir * serif, y0], "style": bst}))?;
            make(s, "shape_segment", format!("{base}_{tag}b"), json!({"from": [bx, y0 + th], "to": [bx + dir * serif, y0 + th], "style": bst}))?;
        }
        if let Some(k) = aug {
            let bx = colx(k) - bargap / 2.0;
            make(s, "shape_segment", format!("{base}_bar"), json!({"from": [bx, y0], "to": [bx, y0 + th], "style": {"color": "primary", "width": 3, "dash": "dashed"}}))?;
        }
        let mut cids = vec![vec![String::new(); nc]; m];
        for i in 0..m {
            for j in 0..nc {
                let id = format!("{base}_c{}_{}", i + 1, j + 1);
                make(s, "text_add", id.clone(), json!({"text": vals[i][j], "at": [colx(j) + cw / 2.0, rowy(i) + ch / 2.0 + ts * 0.34], "size": ts, "align": "center", "style": {"color": "primary"}}))?;
                cids[i][j] = id;
            }
        }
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
        let o = call_nested(s, "matrix_grid", "group_create", g)?;
        let state = json!({"rows": m, "cols": nc, "augment": aug, "vals": vals, "ids": cids, "ver": 0, "ops": 0,
            "cx": cx, "cy": cy, "cw": cw, "ch": ch, "ts": ts, "top": y0, "x0": x0, "tw": tw});
        let gid = base.clone();
        s.edit(|d| {
            find_object_mut(&mut d.scene, &gid).and_then(Value::as_object_mut).ok_or("group vanished")?.insert("mg".into(), state);
            Ok(())
        })?;
        let mut out = Outcome::new(format!("{m} x {nc} matrix as group `{base}`")).created(o.created);
        out.data = json!({"matrix": vals, "rows": m, "cols": nc, "augment": aug, "cell_size": [cw, ch]});
        Ok(out)
    })
}

// ---------------------------------------------------------------- matrix_row_op

fn timeline_end_of(scene: &Value) -> f64 {
    arr(scene, "timeline").iter().map(|a| action_span(a).1).fold(0.0, f64::max)
}

fn coef(k: Q) -> String {
    // "2", "1/2", "" for 1
    if k.n.abs() == k.d { String::new() } else { format!("{}", Q { n: k.n.abs(), d: k.d }) }
}

fn rref_info(m: &[Vec<Q>], aug: Option<usize>) -> Value {
    let nc = m[0].len();
    let a_cols = aug.unwrap_or(nc);
    let zero_rows: Vec<usize> = (0..m.len()).filter(|&i| m[i][..a_cols].iter().all(Q::is_zero)).map(|i| i + 1).collect();
    let mut out = json!({"zero_rows": zero_rows});
    if aug.is_some() {
        let bad: Vec<usize> = (0..m.len()).filter(|&i| m[i][..a_cols].iter().all(Q::is_zero) && m[i][a_cols..].iter().any(|q| !q.is_zero())).map(|i| i + 1).collect();
        out["inconsistent"] = json!(!bad.is_empty());
        out["inconsistent_rows"] = json!(bad);
    }
    // reduced row echelon form of the coefficient part: pivots are 1 and alone in their column, pivots move right
    let mut pivots: Vec<(usize, usize)> = vec![];
    let mut reduced = true;
    let mut last: i64 = -1;
    for (i, r) in m.iter().enumerate() {
        match r[..a_cols].iter().position(|q| !q.is_zero()) {
            Some(p) => {
                if r[p] != (Q { n: 1, d: 1 }) || (p as i64) <= last || (0..m.len()).any(|k| k != i && !m[k][p].is_zero()) {
                    reduced = false;
                }
                last = p as i64;
                pivots.push((i, p));
            }
            None => last = i64::MAX / 2,
        }
    }
    out["reduced"] = json!(reduced);
    if let (true, Some(_)) = (reduced, aug) {
        if out["inconsistent"] == json!(false) && pivots.len() == a_cols && m[0].len() > a_cols {
            let mut sol = vec![String::new(); a_cols];
            for (i, p) in &pivots {
                sol[*p] = m[*i][a_cols].to_string();
            }
            out["solution"] = json!(sol);
        }
    }
    out
}

fn matrix_row_op(s: &mut Session, a: MatrixRowOpArgs) -> Result<Outcome> {
    let g = find_object(s.scene(), &a.matrix).ok_or_else(|| ToolError(format!("unknown object `{}`", a.matrix)))?;
    let st = g.get("mg").cloned().ok_or_else(|| ToolError(format!("`{}` is not a matrix_grid", a.matrix)))?;
    let gf = |k: &str| st[k].as_f64().unwrap_or(0.0);
    let (m, nc) = (gf("rows") as usize, gf("cols") as usize);
    let aug = st["augment"].as_u64().map(|v| v as usize);
    let ver = gf("ver") as usize + 1;
    let mut vals: Vec<Vec<Q>> = vec![];
    for r in st["vals"].as_array().ok_or("matrix state is damaged")? {
        let mut row = vec![];
        for x in r.as_array().ok_or("matrix state is damaged")? {
            let t = x.as_str().unwrap_or("");
            row.push(Q::parse(t).map_err(|_| ToolError(format!("entry `{t}` is not a number, so row operations cannot be applied")))?);
        }
        vals.push(row);
    }
    let old = vals.clone();
    let row = |v: Option<usize>, what: &str| -> Result<usize> {
        let v = v.ok_or_else(|| ToolError(format!("{} needs `{what}`", a.op)))?;
        if v == 0 || v > m {
            return Err(ToolError(format!("row {v} is outside 1..={m}")));
        }
        Ok(v - 1)
    };
    let kq = |need: bool| -> Result<Q> {
        match &a.k {
            None if need => Err(ToolError(format!("{} needs `k`", a.op))),
            None => Ok(Q::ZERO),
            Some(c) => Q::parse(&cell_str(c)),
        }
    };
    let (op, label, rows_hot, rows_src): (RowOp, String, Vec<usize>, Vec<usize>) = match a.op.as_str() {
        "swap" => {
            let (i, j) = (row(a.i, "i")?, row(a.j, "j")?);
            if i == j {
                return Err("swap needs two different rows".into());
            }
            (RowOp::Swap(i, j), format!("R{} <-> R{}", i + 1, j + 1), vec![i, j], vec![])
        }
        "scale" => {
            let i = row(a.i, "i")?;
            let k = kq(true)?;
            if k.is_zero() {
                return Err("scaling a row by 0 would destroy it (not a valid row operation)".into());
            }
            let f = if k == (Q { n: -1, d: 1 }) { "-".to_string() } else { format!("{}{}", if k.sign() == Ordering::Less { "-" } else { "" }, coef(k)) };
            let f = if f.is_empty() || f == "-" { f } else { format!("{f} ") };
            (RowOp::Scale(i, k), format!("R{} <- {f}R{}", i + 1, i + 1), vec![i], vec![])
        }
        "add" => {
            let (t, sr) = (row(a.target, "target")?, row(a.source, "source")?);
            if t == sr {
                return Err("add needs a target row different from the source row (use scale instead)".into());
            }
            let k = kq(true)?;
            if k.is_zero() {
                return Err("adding 0 times a row changes nothing; k must not be 0".into());
            }
            let sign = if k.sign() == Ordering::Less { "-" } else { "+" };
            let cf = coef(k);
            let cf = if cf.is_empty() { cf } else { format!("{cf} ") };
            (RowOp::Add(t, sr, k), format!("R{} <- R{} {sign} {cf}R{}", t + 1, t + 1, sr + 1), vec![t], vec![sr])
        }
        o => return Err(ToolError(format!("unknown op `{o}` (swap, scale or add)"))),
    };
    apply_op(&mut vals, &op)?;
    let changed: Vec<(usize, usize)> = (0..m).flat_map(|i| (0..nc).map(move |j| (i, j))).filter(|&(i, j)| old[i][j] != vals[i][j]).collect();
    let (cw, ts) = (gf("cw"), gf("ts"));
    let new_txt: Vec<Vec<String>> = vals.iter().map(|r| r.iter().map(Q::to_string).collect()).collect();
    let mut warns = vec![];
    if new_txt.iter().flatten().any(|t| t.chars().count() as f64 * ts * 0.62 > cw * 0.92) {
        warns.push("some new entries are wider than their tile; make the matrix cell_size larger".to_string());
    }
    let t0 = a.start.unwrap_or_else(|| (timeline_end_of(s.scene()) * 100.0).round() / 100.0);
    let base = a.matrix.clone();
    let opn = gf("ops") as usize + 1;
    let mut out = s.batch("matrix_row_op", |s| {
        let mut out = Outcome::default();
        let mut sub = |s: &mut Session, tool: &str, args: Value| -> Result<()> {
            let o = call_nested(s, "matrix_row_op", tool, args)?;
            out.created.extend(o.created);
            Ok(())
        };
        let label_id = format!("{base}_op{opn}");
        let (lx, ly) = (gf("cx"), gf("top") - ts * 0.9);
        sub(s, "text_add", json!({"id": label_id, "text": label, "at": [lx, ly], "size": (ts * 0.9).round(), "align": "center", "group": base, "style": {"color": "warn"}}))?;
        sub(s, "anim_fade_in", json!({"target": label_id, "start": t0, "duration": 0.4}))?;
        // lit overlays on the tiles of the rows involved (target accent, source green), faded in and out
        let (x0, top, ch, tw) = (gf("x0"), gf("top"), gf("ch"), gf("tw"));
        let bargap = tw - nc as f64 * cw;
        let inset = (cw.min(ch) * 0.05).max(2.0);
        let mut overlays: Vec<String> = vec![];
        for (rows, role) in [(&rows_hot, LIT), (&rows_src, "good")] {
            for &i in rows {
                for j in 0..nc {
                    let xl = x0 + j as f64 * cw + if aug.is_some_and(|k| j >= k) { bargap } else { 0.0 };
                    let (xa, xb, ya, yb) = (xl + inset, xl + cw - inset, top + i as f64 * ch + inset, top + (i + 1) as f64 * ch - inset);
                    let id = format!("{base}_h{opn}_{}_{}", i + 1, j + 1);
                    sub(s, "shape_polygon", json!({"id": id, "points": [[xa, ya], [xb, ya], [xb, yb], [xa, yb]], "group": base,
                        "style": {"color": role, "fill": role, "fill_opacity": 0.3, "width": 3}}))?;
                    sub(s, "anim_fade_in", json!({"target": id, "start": t0, "duration": 0.4}))?;
                    overlays.push(id);
                }
            }
        }
        let mut newids = st["ids"].clone();
        for &(i, j) in &changed {
            let id = format!("{base}_c{}_{}_v{ver}", i + 1, j + 1);
            let oldid = st["ids"][i][j].as_str().unwrap_or("").to_string();
            let at = {
                let cc = find_object(s.scene(), &oldid).and_then(|o| o.get("pos")).cloned().ok_or("entry text vanished")?;
                cc
            };
            sub(s, "text_add", json!({"id": id, "text": new_txt[i][j], "at": at, "size": ts, "align": "center", "group": base, "style": {"color": "primary"}}))?;
            sub(s, "anim_fade_out", json!({"target": oldid, "start": t0 + 0.6, "duration": 0.6}))?;
            sub(s, "anim_fade_in", json!({"target": id, "start": t0 + 0.6, "duration": 0.6}))?;
            newids[i][j] = json!(id);
        }
        // everything settles: label out, tiles back to their own colour
        sub(s, "anim_fade_out", json!({"target": label_id, "start": t0 + 1.7, "duration": 0.4}))?;
        for id in &overlays {
            sub(s, "anim_fade_out", json!({"target": id, "start": t0 + 1.7, "duration": 0.4}))?;
        }
        let strs: Vec<Vec<String>> = new_txt.clone();
        let gid = base.clone();
        s.edit(|d| {
            let o = find_object_mut(&mut d.scene, &gid).and_then(|o| o.get_mut("mg")).and_then(Value::as_object_mut).ok_or("matrix state vanished")?;
            o.insert("vals".into(), json!(strs));
            o.insert("ids".into(), newids);
            o.insert("ver".into(), json!(ver));
            o.insert("ops".into(), json!(opn));
            Ok(())
        })?;
        let mut data = rref_info(&vals, aug);
        data["matrix"] = json!(new_txt);
        data["label"] = json!(label);
        data["changed"] = json!(changed.iter().map(|(i, j)| [i + 1, j + 1]).collect::<Vec<_>>());
        data["start"] = json!(t0);
        data["end"] = json!(t0 + 2.1);
        out.data = data;
        out.summary = format!("{label} on `{base}` at {t0}s");
        Ok(out)
    })?;
    out.warnings.extend(warns);
    Ok(out)
}
