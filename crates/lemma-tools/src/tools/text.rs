//! Tier 1 text: add, title, caption, value, label. Text tools only create objects (hidden until animated).
use super::build::*;
use crate::geometry::{full_display, object_boxes};
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::scene::{find_object, kind_of};
use crate::session::{Doc, Session};
use crate::tool;
use crate::types::{resolve_space, Anchor, AnchorArg, Coord, Point, Space};
use lemma_core::Item;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

/// left | center | right: which part of the text sits at the position.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum AlignArg {
    Left,
    Center,
    Right,
}
impl AlignArg {
    fn name(self) -> &'static str {
        match self {
            AlignArg::Left => "left",
            AlignArg::Center => "center",
            AlignArg::Right => "right",
        }
    }
}

shape_args!(
    TextAddArgs {
        /// The text. May contain live values like "a = {a:.2f}".
        text: String,
        /// Position `[x, y]`. On the canvas: plain numbers (y points down), the text baseline. On axes: numbers or expressions.
        at: Point,
        /// "canvas" (default) or an axes id.
        space: Option<String>,
        /// Font size in scene units (default 28; below ~18 is flagged by lint).
        size: Option<f32>,
        /// Which part of the text sits at `at` (default center).
        align: Option<AlignArg>,
        /// Optional role; "caption" is exported as a WebVTT cue.
        role: Option<String>,
        /// Wrap width in scene units: longer text breaks into lines (line height 1.25 x size, aligned per `align`). Omit for one line.
        max_width: Option<f32>,
    }
);
shape_args!(
    TextMathArgs {
        /// TeX math, e.g. "\\frac{a}{b}=\\int_0^1 \\id{f}{f(x)}\\,dx". `\\id{name}{...}` labels a part so anim_highlight / anim_recolor / node_colors can target it. Supported: fractions, scripts, roots, big operators, delimiters, accents, matrices, cases, \\text.
        tex: String,
        /// Position `[x, y]` of the baseline anchor (see `align`). Canvas: numbers, y down. On axes: numbers or expressions.
        at: Point,
        /// "canvas" (default) or an axes id.
        space: Option<String>,
        /// Pixels per em (default 48).
        size: Option<f32>,
        /// Which part of the formula sits at `at` (default center).
        align: Option<AlignArg>,
        /// Display style: big fractions and limits above/below sums (default true); false is compact inline style.
        display: Option<bool>,
        /// Colour of the whole formula (palette role or hex). `style.color` works too.
        color: Option<crate::types::Color>,
        /// Colour per labelled part: `{"num": "accent"}` (labels from `\\id{num}{...}`, or numeric node ids). The part and everything inside it.
        node_colors: Option<std::collections::BTreeMap<String, crate::types::Color>>,
    }
);
shape_args!(
    TextTitleArgs {
        text: String,
        /// Font size (default 38).
        size: Option<f32>,
        /// Position of the first baseline (default: top centre of the canvas).
        at: Option<[f64; 2]>,
        /// Wrap width (default: 90% of the canvas width, the safe area). Long titles continue on further lines.
        max_width: Option<f32>,
    }
);
shape_args!(
    TextCaptionArgs {
        text: String,
        /// Font size (default from the scene audience: secondary 28, primary 38, university 24).
        size: Option<f32>,
        /// Position of the first baseline (default: placed so the LAST line sits at the bottom centre of the canvas).
        at: Option<[f64; 2]>,
        /// Wrap width (default: 90% of the canvas width, the safe area).
        max_width: Option<f32>,
    }
);
shape_args!(
    TextValueArgs {
        /// Template with live numbers, e.g. "slope = {m:.2f}" (variables from var_add).
        template: String,
        at: Point,
        space: Option<String>,
        /// Font size (default from the scene audience: secondary 30, primary 40, university 26).
        size: Option<f32>,
        align: Option<AlignArg>,
        /// Wrap width in scene units: longer text breaks into lines (line height 1.25 x size, aligned per `align`). Omit for one line.
        max_width: Option<f32>,
    }
);
shape_args!(
    TextLabelArgs {
        /// The object to label.
        target: String,
        text: String,
        /// above (default) | below | left | right | center: where the label sits relative to the anchor point.
        side: Option<String>,
        /// Gap in scene units (default 10).
        offset: Option<f64>,
        /// Which point of the target: center (default) | top | bottom | left | right | start | end | mid | vertex:<i>.
        anchor: Option<AnchorArg>,
        size: Option<f32>,
        /// Wrap width in scene units: longer text breaks into lines (line height 1.25 x size, aligned per `align`). Omit for one line.
        max_width: Option<f32>,
    }
);

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!("text_add", "text", 1, "Add text at a point (canvas or axes space). Hidden until animated; reveal:true adds a typewriter reveal. `$...$` segments are typeset as inline math at the text size.", TextAddArgs, r#"{"text":"Hello","at":[640,360],"size":32}"#, text_add),
        tool!("text_math", "text", 1, "Typeset TeX math (fractions, scripts, roots, sums, matrices ...) as a `math` object: one filled shape per glyph. anim_write / anim_draw reveal it glyph by glyph; label parts with \\id{name}{...} and target them with anim_highlight / anim_recolor `parts`. Bad TeX is an error with the position.", TextMathArgs, r#"{"tex":"\\frac{\\id{num}{a}}{b}=x^2","at":[640,360],"size":56}"#, text_math),
        tool!("text_title", "text", 1, "The scene title: large text at the top centre.", TextTitleArgs, r#"{"text":"Pythagoras' theorem"}"#, text_title),
        tool!("text_caption", "text", 1, "A caption (role caption, exported as a subtitle): bottom centre. Default size follows the scene audience (primary 38, secondary 28, university 24). Inline math goes between dollars, e.g. \"the sum is $\\frac{n(n+1)}{2}$\" (typeset on the text baseline, wraps as a unit; `\\$` is a literal dollar; export_vtt writes it as n(n+1)/2). Braces inside $...$ are TeX, not a template.", TextCaptionArgs, r#"{"text":"The squares on the legs add up to the square on the hypotenuse."}"#, text_caption),
        tool!("text_value", "text", 1, "Text with live numbers from variables, e.g. \"a = {a:.2f}\". Any expression works inside the braces, e.g. \"{x^3/6 - x^2 + x:.2f}\".", TextValueArgs, r#"{"template":"x = {x:.1f}","at":[640,100]}"#, text_value),
        tool!("text_label", "text", 1, "A label attached to an object's anchor point, on a side with an offset (placed once: it does not follow later moves). It is marked anchored_to the object, so lesson_autofix never moves it.", TextLabelArgs, r#"{"target":"tri1","text":"A","anchor":"vertex:0","side":"left"}"#, text_label),
    ]
}

pub(crate) fn check_template(d: &Doc, text: &str) -> Result<()> {
    let vars = vars(d);
    let errs = lemma_core::template::check(text, &vars);
    if errs.is_empty() { Ok(()) } else { Err(ToolError(format!("bad text template: {} (variables: {})", errs.join("; "), if vars.is_empty() { "none yet; add one with var_add".to_string() } else { vars.join(", ") }))) }
}

fn check_size(size: f32) -> Result<f32> {
    if size.is_finite() && (6.0..=400.0).contains(&size) { Ok(size) } else { Err(ToolError(format!("size {size} must be between 6 and 400"))) }
}

/// Fields of a text object at `at` in `space`.
// mirrors the tool parameter list.
#[allow(clippy::too_many_arguments)]
pub fn text_fields(d: &Doc, space: Option<&str>, at: &Point, text: &str, size: f32, align: &str, role: Option<&str>, max_width: Option<f32>) -> Result<Value> {
    let mut f = match resolve_space(&d.scene, space)? {
        Space::Canvas => {
            let get = |c: &crate::types::Coord| match c {
                crate::types::Coord::Num(v) if v.is_finite() => Ok(*v),
                crate::types::Coord::Expr(s) => as_num(s).ok_or_else(|| ToolError(format!("on the canvas a text position must be plain numbers, not `{s}` (use an axes space for expressions)"))),
                _ => Err(ToolError("text position is not a finite number".into())),
            };
            json!({"type": "text", "text": text, "pos": [get(&at[0])?, get(&at[1])?], "size": size, "align": align})
        }
        Space::Axes(id) => {
            let v = vars(d);
            json!({"type": "text", "text": text, "on": id, "at": [at[0].to_expr(&v)?, at[1].to_expr(&v)?], "size": size, "align": align})
        }
    };
    if let Some(r) = role {
        f["role"] = json!(r);
    }
    if let Some(w) = check_width(max_width)? {
        f["max_width"] = json!(w);
    }
    Ok(f)
}

fn check_width(w: Option<f32>) -> Result<Option<f32>> {
    match w {
        Some(w) if !(w.is_finite() && (40.0..=4000.0).contains(&w)) => Err(ToolError(format!("max_width {w} must be between 40 and 4000 scene units"))),
        Some(w) => Ok(Some((w * 10.0).round() / 10.0)),
        None => Ok(None),
    }
}

/// Default text sizes for the scene's `audience` setting.
pub fn audience_sizes(scene: &Value) -> lemma_core::audience::Sizes {
    lemma_core::audience::sizes(scene.get("audience").and_then(Value::as_str))
}

/// The text safe area: 90% of the canvas width.
pub fn safe_width(d: &Doc) -> f32 {
    (canvas_size(d).0 * 0.9) as f32
}

fn create_text(s: &mut Session, c: Common, prefix: &str, f: impl FnOnce(&Doc) -> Result<Value>, what: &str) -> Result<Outcome> {
    let (pal, mut w) = (s.palette().clone(), vec![]);
    let (id, txt) = s.edit(|d| {
        let fields = f(d)?;
        let txt = fields.get("text").and_then(Value::as_str).unwrap_or("").to_string();
        Ok((add_object(d, &pal, &c, prefix, fields, &mut w, false)?, txt))
    })?;
    let shown: String = txt.chars().take(30).collect();
    Ok(done(format!("{what} `{id}`: \"{shown}\""), vec![id], w))
}

fn nonempty(t: &str) -> Result<()> {
    if t.trim().is_empty() { Err(ToolError("text is empty".into())) } else { Ok(()) }
}

fn text_add(s: &mut Session, a: TextAddArgs) -> Result<Outcome> {
    nonempty(&a.text)?;
    let size = check_size(a.size.unwrap_or(28.0))?;
    let align = a.align.unwrap_or(AlignArg::Center).name();
    create_text(s, a.common(), "txt", |d| {
        check_template(d, &a.text)?;
        text_fields(d, a.space.as_deref(), &a.at, &a.text, size, align, a.role.as_deref(), a.max_width)
    }, "text")
}

pub fn canvas_size(d: &Doc) -> (f64, f64) {
    (d.scene.pointer("/viewport/w").and_then(Value::as_f64).unwrap_or(1280.0), d.scene.pointer("/viewport/h").and_then(Value::as_f64).unwrap_or(720.0))
}

/// Validate TeX and explain what failed.
pub fn check_tex(tex: &str) -> Result<()> {
    if tex.trim().is_empty() {
        return Err("tex is empty".into());
    }
    lemma_core::math::check(tex).map_err(|e| ToolError(format!("cannot typeset `{tex}`: {e}. Check braces, \\commands and \\left/\\right pairs")))
}

fn text_math(s: &mut Session, a: TextMathArgs) -> Result<Outcome> {
    check_tex(&a.tex)?;
    let size = check_size(a.size.unwrap_or(48.0))?;
    let align = a.align.unwrap_or(AlignArg::Center).name();
    let pal = s.palette().clone();
    let mut c = a.common();
    if let Some(col) = &a.color {
        c.style.get_or_insert_with(Default::default).color = Some(col.clone());
    }
    let mut node_colors = serde_json::Map::new();
    let display = a.display.unwrap_or(true);
    if let Some(m) = &a.node_colors {
        let lay = lemma_core::math::layout(&a.tex, display).map_err(ToolError)?;
        for (k, col) in m {
            if !lemma_core::math::has_part(&lay, k) {
                return Err(ToolError(format!("node_colors: no part `{k}` in the formula (labels: {})", labels_text(&a.tex, display))));
            }
            node_colors.insert(k.clone(), json!(col.resolve(&pal)?));
        }
    }
    let (mut w, tex) = (vec![], a.tex.clone());
    let id = s.edit(|d| {
        let mut f = text_fields(d, a.space.as_deref(), &a.at, "", size, align, None, None)?;
        if let Some(o) = f.as_object_mut() {
            o.remove("text");
            o.insert("type".into(), json!("math"));
            o.insert("tex".into(), json!(tex));
            o.insert("display".into(), json!(display));
            if !node_colors.is_empty() {
                o.insert("node_colors".into(), Value::Object(node_colors.clone()));
            }
        }
        add_object(d, &pal, &c, "math", f, &mut w, false)
    })?;
    Ok(done(format!("math `{id}`: {}", a.tex.chars().take(40).collect::<String>()), vec![id], w))
}

/// The `\\id` labels of a layout for error messages.
pub fn labels_text(tex: &str, display: bool) -> String {
    let l = lemma_core::math::layout(tex, display).map(|lay| lemma_core::math::labels(&lay)).unwrap_or_default();
    if l.is_empty() { "none: mark parts with \\id{name}{...} in the tex".into() } else { l.join(", ") }
}

fn text_title(s: &mut Session, a: TextTitleArgs) -> Result<Outcome> {
    nonempty(&a.text)?;
    let size = check_size(a.size.unwrap_or(38.0))?;
    let mut c = a.common();
    if c.id.is_none() && !s.scene()["objects"].as_array().is_some_and(|o| o.iter().any(|x| x["id"] == "title")) {
        c.id = Some("title".into());
    }
    create_text(s, c, "title", |d| {
        check_template(d, &a.text)?;
        let (w, _) = canvas_size(d);
        let at = a.at.unwrap_or([w / 2.0, size as f64 + 20.0]);
        text_fields(d, None, &[Coord::Num(at[0]), Coord::Num(at[1])], &a.text, size, "center", Some("title"), Some(a.max_width.unwrap_or_else(|| safe_width(d))))
    }, "title")
}

fn text_caption(s: &mut Session, a: TextCaptionArgs) -> Result<Outcome> {
    nonempty(&a.text)?;
    let size = check_size(a.size.unwrap_or_else(|| audience_sizes(s.scene()).caption))?;
    create_text(s, a.common(), "cap", |d| {
        check_template(d, &a.text)?;
        let (w, h) = canvas_size(d);
        let mw = a.max_width.unwrap_or_else(|| safe_width(d));
        // the last line sits at the bottom margin: extra lines grow upwards
        let extra = lemma_core::text::line_count(&a.text, size, Some(mw)).saturating_sub(1) as f64;
        let at = a.at.unwrap_or([w / 2.0, h - 40.0 - extra * size as f64 * lemma_core::text::LINE_HEIGHT as f64]);
        text_fields(d, None, &[Coord::Num(at[0]), Coord::Num(at[1])], &a.text, size, "center", Some("caption"), Some(mw))
    }, "caption")
}

fn text_value(s: &mut Session, a: TextValueArgs) -> Result<Outcome> {
    if !a.template.contains('{') {
        return Err("a value template needs at least one {variable}, e.g. \"a = {a:.2f}\" (use text_add for fixed text)".into());
    }
    let size = check_size(a.size.unwrap_or_else(|| audience_sizes(s.scene()).value))?;
    let align = a.align.unwrap_or(AlignArg::Center).name();
    create_text(s, a.common(), "val", |d| {
        check_template(d, &a.template)?;
        text_fields(d, a.space.as_deref(), &a.at, &a.template, size, align, None, a.max_width)
    }, "live text")
}

/// A point of an object, in canvas units, from what it really draws.
pub fn anchor_point(scene: &Value, id: &str, anchor: &Anchor) -> Result<[f64; 2]> {
    let o = find_object(scene, id).ok_or_else(|| ToolError(format!("no object `{id}` (see object_find)")))?;
    let boxes = object_boxes(scene)?;
    let b = boxes.get(id).ok_or_else(|| ToolError(format!("`{id}` draws nothing, so it has no anchor points (a point outside its axes, or an invisible frame)")))?;
    let c = b.center();
    let path_pts = || -> Result<Vec<[f32; 2]>> {
        if kind_of(o) == "group" {
            return Err(ToolError("start/end/mid/vertex anchors need a single shape, not a group".into()));
        }
        let items = full_display(scene)?;
        let best = items.into_iter().filter_map(|i| match i {
            Item::Path { id: pid, points, width, .. } if pid == id => Some((width > 0.0, points)),
            _ => None,
        });
        let mut all: Vec<(bool, Vec<[f32; 2]>)> = best.collect();
        all.sort_by_key(|(stroked, _)| !*stroked);
        all.into_iter().next().map(|(_, p)| p).filter(|p| !p.is_empty()).ok_or_else(|| ToolError(format!("`{id}` has no path to anchor to")))
    };
    Ok(match anchor {
        Anchor::Center => c,
        Anchor::Top => [c[0], b.y0],
        Anchor::Bottom => [c[0], b.y1],
        Anchor::Left => [b.x0, c[1]],
        Anchor::Right => [b.x1, c[1]],
        Anchor::Start | Anchor::End | Anchor::Mid | Anchor::Vertex(_) => {
            let p = path_pts()?;
            let q = match anchor {
                Anchor::Start => p[0],
                Anchor::End => *p.last().unwrap_or(&p[0]),
                Anchor::Mid if p.len() == 2 => [(p[0][0] + p[1][0]) / 2.0, (p[0][1] + p[1][1]) / 2.0],
                Anchor::Mid => p[p.len() / 2],
                Anchor::Vertex(i) => *p.get(*i).ok_or_else(|| ToolError(format!("`{id}` has {} points; vertex:{i} is out of range", p.len())))?,
                _ => p[0],
            };
            [q[0] as f64, q[1] as f64]
        }
        Anchor::AtX(_) => return Err(ToolError("at_x anchors belong to graphs; use center, top, bottom, left, right, start, end, mid or vertex:<i>".into())),
    })
}

fn text_label(s: &mut Session, a: TextLabelArgs) -> Result<Outcome> {
    nonempty(&a.text)?;
    let size = check_size(a.size.unwrap_or(26.0))?;
    let anchor = a.anchor.as_ref().map(|x| x.parse()).transpose()?.unwrap_or(Anchor::Center);
    let off = a.offset.unwrap_or(10.0);
    let side = a.side.as_deref().unwrap_or("above");
    if !["above", "below", "left", "right", "center"].contains(&side) {
        return Err(ToolError(format!("unknown side `{side}` (above, below, left, right, center)")));
    }
    let p = anchor_point(s.scene(), &a.target, &anchor)?;
    let sz = size as f64;
    let (pos, align) = match side {
        "above" => ([p[0], p[1] - off], "center"),
        "below" => ([p[0], p[1] + off + sz * 0.8], "center"),
        "left" => ([p[0] - off, p[1] + sz * 0.3], "right"),
        "right" => ([p[0] + off, p[1] + sz * 0.3], "left"),
        _ => ([p[0], p[1] + sz * 0.3], "center"),
    };
    let pos = [(pos[0] * 10.0).round() / 10.0, (pos[1] * 10.0).round() / 10.0];
    let mut c = a.common();
    if c.label.is_none() {
        c.label = Some(format!("Label {}", a.text));
    }
    create_text(s, c, "lab", |d| {
        check_template(d, &a.text)?;
        let mut f = json!({"type": "text", "text": a.text, "pos": pos, "size": size, "align": align, "anchored_to": a.target});
        if let Some(w) = check_width(a.max_width)? {
            f["max_width"] = json!(w);
        }
        Ok(f)
    }, &format!("label for `{}`", a.target)).map(|mut o| {
        o.summary = format!("{} at ({}, {})", o.summary, pos[0], pos[1]);
        o
    })
}
