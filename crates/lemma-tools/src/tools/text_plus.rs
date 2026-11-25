//! Tier 2 text, built ONLY from tier-1 tools: `text_equation`, `text_table`, `text_list`.
use super::build::*;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::{call_nested, ToolDef};
use crate::scene::{find_object, fresh_id};
use crate::session::Session;
use crate::tool;
use crate::types::{check_id, Color, Point};
use serde_json::{json, Value};

shape_args!(
    EquationArgs {
        /// The equation's parts, left to right: ["a²", "+", "b²", "=", "c²"]. Each becomes its own text object `<id>.p0`, `<id>.p1` ...
        parts: Option<Vec<String>>,
        /// Alternative to `parts`: one string split on spaces.
        text: Option<String>,
        /// Centre of the equation.
        at: Point,
        /// Font size (default 40).
        size: Option<f32>,
        /// One colour per part (palette role or hex); shorter lists leave the rest default.
        colors: Option<Vec<Color>>,
        space: Option<String>,
    }
);
shape_args!(
    TableArgs {
        /// Rows of cells, all the same length.
        rows: Vec<Vec<String>>,
        /// Centre of the table.
        at: Point,
        /// Column width in scene units (default 160).
        col_width: Option<f64>,
        /// Row height (default 48).
        row_height: Option<f64>,
        size: Option<f32>,
        /// Colour the first row as a header (default true).
        header: Option<bool>,
        /// Draw grid lines (default true).
        lines: Option<bool>,
        space: Option<String>,
    }
);
shape_args!(
    ListArgs {
        items: Vec<String>,
        /// Left edge and first baseline.
        at: Point,
        /// Bullet text (default "•").
        bullet: Option<String>,
        size: Option<f32>,
        /// Distance between items (default 1.6 x size); an item that wraps onto more lines pushes the next one down by the extra lines.
        spacing: Option<f64>,
        /// Wrap width of each item in scene units (default on the canvas: from `at` to 95% of the canvas width).
        max_width: Option<f32>,
        space: Option<String>,
    }
);

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!("text_equation", "text", 2, "An equation split into addressable parts `<id>.p0..pn` (dotted, a group of text objects; text_list uses `<id>_i0..` instead), so parts can be coloured or animated separately.", EquationArgs, r#"{"parts":["a²","+","b²","=","c²"],"at":[900,300],"id":"eq1"}"#, text_equation),
        tool!("text_table", "text", 2, "A rows x cols table of text with optional grid lines and a header row.", TableArgs, r#"{"rows":[["x","y"],["1","2"],["2","4"]],"at":[640,360]}"#, text_table),
        tool!("text_list", "text", 2, "A bulleted list, one text object per item. The items are `<id>_i0`, `<id>_i1` ... (underscore, unlike the dotted parts of text_equation); the result lists them in `created`.", ListArgs, r#"{"items":["first","second"],"at":[200,200]}"#, text_list),
    ]
}

/// Position helper: offsets in screen pixels from `at`, returned in the caller's space.
struct Layout {
    canvas: bool,
    px: [f64; 2],
    at: [f64; 2],
}

impl Layout {
    fn new(s: &Session, space: &Option<String>, at: &Point) -> Result<Layout> {
        let mut d = s.doc().clone();
        let fr = frame_for(&mut d, space.as_deref())?;
        let f = fr.num(at, "this layout")?;
        Ok(Layout { canvas: fr.canvas, px: fr.px, at: f })
    }
    /// dx right and dy DOWN, in px.
    fn at(&self, dx: f64, dy: f64) -> Value {
        let f = [self.at[0] + dx / self.px[0], self.at[1] - dy / self.px[1]];
        let u = if self.canvas { [f[0], -f[1]] } else { f };
        json!([n(u[0]).parse::<f64>().unwrap_or(0.0), n(u[1]).parse::<f64>().unwrap_or(0.0)])
    }
}

/// Rough advance width of `t` in a proportional sans font (operators are wide, superscripts narrow).
fn est_width(t: &str, size: f64) -> f64 {
    let em: f64 = t
        .chars()
        .map(|c| match c {
            '+' | '=' | '−' | '×' | '÷' | '<' | '>' | '≤' | '≥' | '≠' | '±' => 0.84,
            '²' | '³' | '¹' => 0.4,
            'i' | 'l' | 'j' | '.' | ',' | '\'' | '|' | '!' | ':' | ';' => 0.3,
            ' ' => 0.32,
            'm' | 'w' | 'M' | 'W' => 0.9,
            c if c.is_ascii_digit() => 0.64,
            c if c.is_uppercase() => 0.7,
            _ => 0.6,
        })
        .sum();
    em * size
}

fn group_up(s: &mut Session, caller: &str, c: &Common, gid: &str, kids: Vec<String>, what: String) -> Result<Outcome> {
    let mut g = json!({"ids": kids, "id": gid, "reveal": c.reveal.unwrap_or(false)});
    if let Some(l) = &c.label {
        g["label"] = json!(l);
    }
    if let Some(gr) = &c.group {
        g["group"] = json!(gr);
    }
    let out = call_nested(s, caller, "group_create", g)?;
    let mut created = out.created;
    created.extend(kids);
    Ok(Outcome::new(what).created(created))
}

fn pick_id(s: &Session, c: &Common, prefix: &str) -> Result<String> {
    let gid = c.id.clone().unwrap_or_else(|| fresh_id(s.scene(), prefix));
    check_id(&gid)?;
    if find_object(s.scene(), &gid).is_some() {
        return Err(ToolError(format!("id `{gid}` already exists")));
    }
    Ok(gid)
}

fn text_equation(s: &mut Session, a: EquationArgs) -> Result<Outcome> {
    let parts: Vec<String> = match (&a.parts, &a.text) {
        (Some(p), None) => p.clone(),
        (None, Some(t)) => t.split_whitespace().map(String::from).collect(),
        _ => return Err("give exactly one of `parts` (a list) or `text` (split on spaces)".into()),
    };
    if parts.is_empty() || parts.iter().any(|p| p.trim().is_empty()) {
        return Err("the equation has no parts, or an empty part".into());
    }
    if parts.len() > 40 {
        return Err("an equation has at most 40 parts".into());
    }
    let size = a.size.unwrap_or(40.0) as f64;
    if !(6.0..=400.0).contains(&size) {
        return Err(ToolError(format!("size {size} must be between 6 and 400")));
    }
    let lay = Layout::new(s, &a.space, &a.at)?;
    let c = a.common();
    let gid = pick_id(s, &c, "eq")?;
    let gap = size * 0.3;
    let widths: Vec<f64> = parts.iter().map(|p| est_width(p, size)).collect();
    let total: f64 = widths.iter().sum::<f64>() + gap * (parts.len() as f64 - 1.0);
    s.batch("text_equation", |s| {
        let mut kids = vec![];
        let mut x = -total / 2.0;
        for (i, p) in parts.iter().enumerate() {
            let mut args = json!({"text": p, "at": lay.at(x, size * 0.3), "size": size, "align": "left", "space": a.space, "id": format!("{gid}.p{i}"), "label": format!("Equation part {p}")});
            let style = match (a.colors.as_ref().and_then(|c| c.get(i)), &c.style) {
                (Some(col), _) => Some(json!({"color": col})),
                (None, Some(st)) => Some(json!({"color": st.color})),
                _ => None,
            };
            if let Some(st) = style {
                args["style"] = st;
            }
            kids.extend(call_nested(s, "text_equation", "text_add", args)?.created);
            x += widths[i] + gap;
        }
        group_up(s, "text_equation", &c, &gid, kids, format!("equation `{gid}` with {} parts ({gid}.p0..{gid}.p{})", parts.len(), parts.len() - 1))
    })
}

fn text_table(s: &mut Session, a: TableArgs) -> Result<Outcome> {
    let nrows = a.rows.len();
    let ncols = a.rows.first().map_or(0, Vec::len);
    if nrows == 0 || ncols == 0 {
        return Err("the table is empty: give rows of cells".into());
    }
    if let Some(i) = a.rows.iter().position(|r| r.len() != ncols) {
        return Err(ToolError(format!("row {i} has {} cells but row 0 has {ncols}; all rows must be the same length", a.rows[i].len())));
    }
    if nrows * ncols > 120 {
        return Err("a table has at most 120 cells".into());
    }
    let (cw, rh) = (a.col_width.unwrap_or(160.0), a.row_height.unwrap_or(48.0));
    if !(cw > 10.0 && rh > 10.0) {
        return Err("col_width and row_height must be above 10".into());
    }
    let size = a.size.unwrap_or(26.0);
    let lay = Layout::new(s, &a.space, &a.at)?;
    let c = a.common();
    let gid = pick_id(s, &c, "tbl")?;
    let (w, h) = (cw * ncols as f64, rh * nrows as f64);
    s.batch("text_table", |s| {
        let mut kids = vec![];
        if a.lines != Some(false) {
            let mut line = |s: &mut Session, id: String, p: Value, q: Value, strong: bool| -> Result<()> {
                let mut args = json!({"from": p, "to": q, "space": a.space, "id": id, "style": {"color": "muted", "width": if strong { 3.0 } else { 1.5 }}});
                if let Some(st) = &c.style {
                    if let Some(col) = &st.color {
                        args["style"]["color"] = json!(col);
                    }
                }
                kids.extend(call_nested(s, "text_table", "shape_segment", args)?.created);
                Ok(())
            };
            for i in 0..=nrows {
                let y = -h / 2.0 + rh * i as f64;
                line(s, format!("{gid}_h{i}"), lay.at(-w / 2.0, y), lay.at(w / 2.0, y), i == 1 && a.header != Some(false))?;
            }
            for j in 0..=ncols {
                let x = -w / 2.0 + cw * j as f64;
                line(s, format!("{gid}_v{j}"), lay.at(x, -h / 2.0), lay.at(x, h / 2.0), false)?;
            }
        }
        for (i, row) in a.rows.iter().enumerate() {
            for (j, cell) in row.iter().enumerate() {
                if cell.is_empty() {
                    continue;
                }
                let (cx, cy) = (-w / 2.0 + cw * (j as f64 + 0.5), -h / 2.0 + rh * (i as f64 + 0.5) + size as f64 * 0.3);
                let mut args = json!({"text": cell, "at": lay.at(cx, cy), "size": size, "space": a.space, "id": format!("{gid}_r{i}c{j}"), "label": format!("Cell {cell}")});
                if i == 0 && a.header != Some(false) {
                    args["style"] = json!({"color": "accent"});
                }
                kids.extend(call_nested(s, "text_table", "text_add", args)?.created);
            }
        }
        group_up(s, "text_table", &c, &gid, kids, format!("{nrows} x {ncols} table `{gid}`"))
    })
}

fn text_list(s: &mut Session, a: ListArgs) -> Result<Outcome> {
    if a.items.is_empty() || a.items.iter().any(|i| i.trim().is_empty()) {
        return Err("items is empty, or has an empty item".into());
    }
    if a.items.len() > 20 {
        return Err("a list has at most 20 items".into());
    }
    let size = a.size.unwrap_or(28.0);
    let spacing = a.spacing.unwrap_or(size as f64 * 1.6);
    let bullet = a.bullet.clone().unwrap_or_else(|| "•".into());
    let lay = Layout::new(s, &a.space, &a.at)?;
    let c = a.common();
    let gid = pick_id(s, &c, "list")?;
    let max_width = a.max_width.or_else(|| {
        let (vw, _) = super::text::canvas_size(s.doc());
        lay.canvas.then(|| (vw * 0.95 - lay.at[0]).max(120.0) as f32)
    });
    let lh = size as f64 * lemma_core::text::LINE_HEIGHT as f64;
    s.batch("text_list", |s| {
        let mut kids = vec![];
        let mut dy = 0.0;
        for (i, it) in a.items.iter().enumerate() {
            let text = if bullet.is_empty() { it.clone() } else { format!("{bullet} {it}") };
            let mut args = json!({"text": text, "at": lay.at(0.0, dy), "size": size, "align": "left", "space": a.space, "id": format!("{gid}_i{i}"), "label": format!("Item {it}")});
            if let Some(w) = max_width {
                args["max_width"] = json!(w);
            }
            dy += spacing + lemma_core::text::line_count(&text, size, max_width).saturating_sub(1) as f64 * lh;
            if let Some(st) = &c.style {
                if st.color.is_some() {
                    args["style"] = json!({"color": st.color});
                }
            }
            kids.extend(call_nested(s, "text_list", "text_add", args)?.created);
        }
        group_up(s, "text_list", &c, &gid, kids, format!("list `{gid}` with {} items", a.items.len()))
    })
}
