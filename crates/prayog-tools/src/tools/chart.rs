//! Tier 2 `chart` (toolset graph): bar, histogram, pie, box, dot and scatter charts, built ONLY by calling tier-1
//! tools (`layout_axes` for an invisible pixel frame, `shape_polygon`, `shape_segment`, `shape_point`, `text_add`,
//! `text_value`, `group_create`).
//!
//! Geometry: every mark lives on a hidden frame `<id>_frame` whose unit is one canvas pixel (x right, y UP from the
//! bottom-left of the plot area). A value `v` becomes a pixel expression `k*(v) + c`; when `v` is an expression over
//! scene variables the pixel expression contains those variables, so tweening a variable animates the mark.
use super::build::*;
use super::graph::cj;
use super::linear::{eval_at_start, style_json, want_id, Acc};
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::{call_nested, ToolDef};
use crate::session::Session;
use crate::tool;
use crate::types::{Color, Coord, Point};
use serde_json::{json, Map, Value};

/// Which chart to draw.
#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ChartKind {
    Bar,
    Histogram,
    Pie,
    Box,
    Dot,
    Scatter,
}

/// Histogram `bins`: a bin count, or explicit bin edges.
#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
#[serde(untagged)]
pub enum Bins {
    Count(u32),
    Edges(Vec<f64>),
}

/// Error bar of one point: a symmetric half-length `e` (value +/- e) or `[lo, hi]` (value - lo .. value + hi).
#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
#[serde(untagged)]
pub enum Err1 {
    Sym(f64),
    Asym([f64; 2]),
}

impl Err1 {
    fn lo_hi(&self) -> [f64; 2] {
        match self {
            Err1::Sym(e) => [e.abs(), e.abs()],
            Err1::Asym(p) => [p[0].abs(), p[1].abs()],
        }
    }
}

/// How quartiles are computed.
#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum QuartileMethod {
    /// Median of halves, the median excluded from both halves for odd n (default; 1..9 gives 2.5, 5, 7.5).
    Exclusive,
    /// Tukey hinges: the median belongs to both halves for odd n (1..9 gives 3, 5, 7).
    Inclusive,
}

/// One box-plot series.
#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChartSeries {
    /// Name under the box (default `series 1`, ...).
    pub name: Option<String>,
    /// Raw observations (plain numbers, at least 1). `data` is an alias.
    #[serde(alias = "data")]
    pub values: Vec<f64>,
}

shape_args!(
    ChartArgs {
        /// bar | histogram | pie | box | dot | scatter.
        kind: ChartKind,
        /// bar / pie: one name per value.
        labels: Option<Vec<String>>,
        /// bar / pie: one value per label, each a number or an expression over scene variables (tween the variable to animate the
        /// mark). histogram: the raw observations (plain numbers).
        values: Option<Vec<Coord>>,
        /// histogram: raw observations (alias of `values`). box: raw observations of one series (alias of `series`).
        data: Option<Vec<f64>>,
        /// histogram: a number of equal-width bins between min and max of the data (default Sturges: ceil(log2 n) + 1), or an array of bin edges.
        bins: Option<Bins>,
        /// box: quartile method, exclusive (median of halves, default) | inclusive (Tukey hinges).
        quartile_method: Option<QuartileMethod>,
        /// bar / dot / scatter: error bar per point, a number e (value +/- e) or [lo, hi] (value - lo .. value + hi); plain numbers, in y units.
        err: Option<Vec<Err1>>,
        /// histogram: explicit bin edges, strictly increasing (at least 2). Bin i is [e_i, e_i+1); the last bin also contains its upper edge.
        edges: Option<Vec<f64>>,
        /// box: one or more series of raw values.
        series: Option<Vec<ChartSeries>>,
        /// dot / scatter: points [x, y], each coordinate a number or an expression over variables. dot draws a stem down to the axis (lollipop).
        points: Option<Vec<Point>>,
        /// The chart's frame on the canvas [x, y, w, h] including title, labels and ticks (default [90, 30, 1100, 660]).
        at: Option<[f64; 4]>,
        /// Title centred at the top of the frame.
        title: Option<String>,
        /// Text under the x axis.
        x_label: Option<String>,
        /// Text above the y axis.
        y_label: Option<String>,
        /// Print the value on each mark (bar, histogram, pie; default true, scatter/dot/box default false).
        value_labels: Option<bool>,
        /// Decimals of printed values (default: 0 when every value is whole, else 1).
        decimals: Option<u32>,
        /// Palette roles or hex colours, used in turn (default: one colour for bar, histogram, dot and scatter; the palette for pie and box).
        colors: Option<Vec<Color>>,
        /// Fix the visible x range [min, max] (histogram, dot, scatter). Default: nice bounds of the data.
        x_range: Option<[f64; 2]>,
        /// Fix the visible y range [min, max] (default: nice bounds of the data; bar and histogram start at 0). Set it when values are
        /// variable-driven so the scale stays put while they move.
        y_range: Option<[f64; 2]>,
    }
);

pub fn defs() -> Vec<ToolDef> {
    vec![tool!(
        "chart",
        "graph",
        2,
        "A data chart of kind bar | histogram | pie | box | dot | scatter, drawn in a hidden pixel frame `<id>_frame` inside the `at` rectangle [x, y, w, h], with a soft 2.5D look (style \"soft\", default) or style \"flat\". Data: bar/pie `labels` + `values`; histogram raw `values` (or `data`) + `bins` (count or edges) or `edges`; box `series` [{name, values}] or one raw `data` array (quartiles by the median-of-halves rule, or Tukey hinges with quartile_method inclusive, whiskers to the last point within 1.5 IQR, the rest are outliers); dot/scatter `points`. Optional `err` per point on bar/dot/scatter draws error bars (<id>_err<i>, _errlo<i>, _errhi<i>). Optional title, x_label, y_label, value_labels, colors (palette roles or hex), x_range/y_range. Stable ids: <id>_bar<i>, <id>_wedge<i>, <id>_box<i> (+ _med, _wlo, _whi, _caplo, _caphi, _out<i>_<j>), <id>_pt<i> (+ _stem<i> for dot), the whole chart is group `<id>`. ANIMATION: bar / pie `values` and dot / scatter point coordinates may be expressions over scene variables (var_add them): tween the variable (anim_tween) and bar heights, wedge angles (and percentages in their labels) or point positions follow. For bars set y_range so the scale stays fixed while values move; pie wedges always fill 360 degrees and show shares of the live total. Histogram and box need plain numbers. Returns computed stats in `data`: bar heights, histogram edges and counts, pie percentages and angles, box quartiles / fences / whiskers / outliers.",
        ChartArgs,
        r#"{"kind":"bar","labels":["A","B","C"],"values":[3,5,2],"title":"Sales","id":"ch"}"#,
        chart
    )]
}

// ---------------------------------------------------------------- statistics (median-of-halves)

fn median(v: &[f64]) -> f64 {
    let n = v.len();
    if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 }
}

/// (Q1, median, Q3) of sorted data by the median-of-halves rule: the median splits the data into a lower and an upper
/// half (the median itself belongs to neither half when n is odd); Q1 and Q3 are the medians of the halves.
/// A single observation is its own quartiles.
pub fn quartiles(sorted: &[f64]) -> (f64, f64, f64) {
    quartiles_with(sorted, QuartileMethod::Exclusive)
}

/// Quartiles with a chosen method; `Inclusive` keeps the median in both halves for odd n (Tukey hinges).
pub fn quartiles_with(sorted: &[f64], method: QuartileMethod) -> (f64, f64, f64) {
    let n = sorted.len();
    if n == 1 {
        return (sorted[0], sorted[0], sorted[0]);
    }
    let (lower, upper) = match method {
        QuartileMethod::Exclusive => (&sorted[..n / 2], &sorted[n.div_ceil(2)..]),
        QuartileMethod::Inclusive => (&sorted[..n.div_ceil(2)], &sorted[n / 2..]),
    };
    (median(lower), median(sorted), median(upper))
}

/// Counts per bin for edges e0 < e1 < ...: bin i is [e_i, e_i+1), the last bin is closed on the right.
/// Returns (counts, number of values outside all bins).
pub fn bin_counts(values: &[f64], edges: &[f64]) -> (Vec<usize>, usize) {
    let m = edges.len() - 1;
    let mut counts = vec![0usize; m];
    let mut out = 0;
    for &v in values {
        if v < edges[0] || v > edges[m] {
            out += 1;
            continue;
        }
        let i = (0..m).find(|&i| v < edges[i + 1]).unwrap_or(m - 1);
        counts[i] += 1;
    }
    (counts, out)
}

/// Angles in degrees of pie wedges for the given values (they sum to 360).
pub fn pie_angles(values: &[f64]) -> Vec<f64> {
    let t: f64 = values.iter().sum();
    values.iter().map(|v| 360.0 * v / t).collect()
}

/// Nice axis bounds and tick step covering [lo, hi] with about `target` ticks.
fn nice(lo: f64, hi: f64, target: f64) -> (f64, f64, f64) {
    let span = if hi - lo > 1e-12 { hi - lo } else { lo.abs().max(1.0) };
    let raw = span / target;
    let p = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 5.0, 10.0].iter().map(|m| m * p).find(|s| *s >= raw * 0.999).unwrap_or(10.0 * p);
    let l = (lo / step + 1e-9).floor() * step;
    let mut h = (hi / step - 1e-9).ceil() * step;
    if h <= l {
        h = l + step;
    }
    (l, h, step)
}

fn ticks(lo: f64, hi: f64, step: f64) -> Vec<f64> {
    let k = ((hi - lo) / step + 1e-6).floor() as usize;
    (0..=k).map(|i| lo + i as f64 * step).collect()
}

fn fmt(v: f64, dec: usize) -> String {
    let s = format!("{v:.dec$}");
    if s == "-0" { "0".into() } else { s }
}

fn fmt_tick(v: f64) -> String {
    let r = (v * 1e6).round() / 1e6;
    if r.fract() == 0.0 { format!("{}", r as i64) } else { format!("{r}") }
}

// ---------------------------------------------------------------- drawing helper

struct Pen {
    acc: Acc,
    frame: String,
    base: String,
    look: Map<String, Value>,
}

type Px = [String; 2];

fn pj(p: &Px) -> Value {
    json!([cj(&p[0]), cj(&p[1])])
}

#[allow(clippy::too_many_arguments)]
impl Pen {
    fn seg(&mut self, s: &mut Session, id: String, a: Px, b: Px, color: &str, width: f64, opacity: f64) -> Result<()> {
        let args = json!({"from": pj(&a), "to": pj(&b), "space": self.frame, "style": {"color": color, "width": width, "opacity": opacity}});
        self.acc.make(s, "shape_segment", id, args)
    }
    fn text(&mut self, s: &mut Session, id: String, text: &str, at: Px, size: f64, align: &str, color: &str) -> Result<()> {
        let args = json!({"text": text, "at": pj(&at), "space": self.frame, "size": size, "align": align, "style": {"color": color}});
        self.acc.make(s, "text_add", id, args)
    }
    fn textv(&mut self, s: &mut Session, id: String, template: &str, at: Px, size: f64, align: &str, color: &str) -> Result<()> {
        let args = json!({"template": template, "at": pj(&at), "space": self.frame, "size": size, "align": align, "style": {"color": color}});
        self.acc.make(s, "text_value", id, args)
    }
    /// Closed polygon in the mark look (preset soft unless the user said otherwise).
    fn poly(&mut self, s: &mut Session, id: String, pts: &[Px], color: &Value) -> Result<()> {
        let mut st = self.look.clone();
        let col = st.get("color").cloned().unwrap_or(color.clone());
        st.entry("preset").or_insert(json!("soft"));
        st.insert("color".into(), col.clone());
        st.entry("fill").or_insert(col);
        st.entry("fill_opacity").or_insert(json!(0.88));
        st.entry("width").or_insert(json!(1.5));
        let args = json!({"points": pts.iter().map(pj).collect::<Vec<_>>(), "space": self.frame, "style": st});
        self.acc.make(s, "shape_polygon", id, args)
    }
    fn dot(&mut self, s: &mut Session, id: String, at: Px, radius: f64, color: &Value) -> Result<()> {
        let mut st = Map::new();
        st.insert("preset".into(), self.look.get("preset").cloned().unwrap_or(json!("soft")));
        st.insert("color".into(), self.look.get("color").cloned().unwrap_or(color.clone()));
        let args = json!({"at": pj(&at), "space": self.frame, "radius": radius, "style": st});
        self.acc.make(s, "shape_point", id, args)
    }
}

/// Pixel layout of one chart.
struct Lay {
    t: f64,
    px0: f64,
    py0: f64,
    pw: f64,
    ph: f64,
}

fn num_strs(v: &[f64]) -> Vec<String> {
    v.iter().map(|x| n(*x)).collect()
}

/// `k*(e) + c` as an expression, folded for numbers.
fn lin(e: &str, k: f64, c: f64) -> String {
    affine(e, "0", k, 0.0, c)
}

fn same_len(what: &str, a: usize, b: usize) -> Result<()> {
    if a == b { Ok(()) } else { Err(ToolError(format!("{what}: labels has {a} entries but values has {b}"))) }
}

fn chart(s: &mut Session, a: ChartArgs) -> Result<Outcome> {
    let vars = crate::scene::var_names(s.scene());
    let c = a.common();
    let base = want_id(s, &c, "chart")?;
    let sizes = prayog_core::audience::sizes(s.scene().get("audience").and_then(Value::as_str));
    let t = f64::from(sizes.tick).max(f64::from(sizes.min_text));
    let ts = (f64::from(sizes.value) * 1.2).round();
    let [ox, oy, ow, oh] = a.at.unwrap_or([90.0, 30.0, 1100.0, 660.0]);
    if !(ow > 200.0 && oh > 200.0 && [ox, oy].iter().all(|v| v.is_finite())) {
        return Err("at must be [x, y, w, h] with w and h above 200".into());
    }
    let kind = a.kind;
    let value_labels = a.value_labels.unwrap_or(matches!(kind, ChartKind::Bar | ChartKind::Histogram | ChartKind::Pie));
    let mut look = style_json(&a.style);
    look.remove("width");
    let user_color = look.get("color").is_some();
    let palette: Vec<Value> = match &a.colors {
        Some(cs) if !cs.is_empty() => cs.iter().map(|c| json!(c.0)).collect(),
        _ => ["a", "b", "c", "d", "e", "f"].iter().map(|c| json!(c)).collect(),
    };
    let multi = a.colors.as_ref().is_some_and(|c| c.len() > 1) || matches!(kind, ChartKind::Pie | ChartKind::Box);
    let col_of = |i: usize| -> Value { if multi && !user_color { palette[i % palette.len()].clone() } else { palette[0].clone() } };

    // ---- gather data and decide the plot area
    let mut warns: Vec<String> = vec![];
    let has_title = a.title.is_some();
    let has_x = a.x_label.is_some();
    let has_y = a.y_label.is_some();
    let top0 = oy + if has_title { ts * 1.5 } else { 4.0 };
    let ylab_y = top0 + t * 0.9;
    let head = if has_y { t * 1.5 } else { 0.0 } + if value_labels && !matches!(kind, ChartKind::Pie) { t * 1.2 } else { 0.0 };
    let bottom_pad = 8.0 + t * 1.0 + 10.0 + if has_x { t * 1.5 } else { 0.0 };

    s.batch("chart", |s| {
        let mut pen = Pen { acc: Acc::new("chart"), frame: format!("{base}_frame"), base: base.clone(), look };
        let mut data = json!({"kind": format!("{kind:?}").to_lowercase()});
        let mk_frame = |s: &mut Session, pen: &mut Pen, l: &Lay| -> Result<()> {
            let o = call_nested(s, "chart", "layout_axes", json!({"id": pen.frame, "x_range": [0, l.pw, l.pw], "y_range": [0, l.ph, l.ph], "rect": [l.px0, l.py0, l.pw, l.ph], "show": false, "clip": false}))?;
            pen.acc.out.created.extend(o.created);
            Ok(())
        };
        // numeric y scale for bar / hist / box / dot / scatter
        let y_scale_of = |lo: f64, hi: f64, zero: bool, user: Option<[f64; 2]>| -> Result<(f64, f64, f64)> {
            if let Some([l, h]) = user {
                if !(l.is_finite() && h.is_finite() && l < h) {
                    return Err("y_range / x_range must be [min, max] with min < max".into());
                }
                let (_, _, step) = nice(l, h, 5.0);
                return Ok((l, h, step));
            }
            Ok(nice(if zero { 0.0 } else { lo }, hi, 5.0))
        };
        let layout = |ytick_chars: f64, axes: bool| -> Lay {
            let left = if axes { ytick_chars * t * 0.62 + 22.0 } else { 10.0 };
            let (px0, py0) = (ox + left, top0 + head);
            let pw = ow - left - 24.0;
            let ph = (oy + oh - bottom_pad) - py0;
            Lay { t, px0, py0, pw, ph }
        };

        let all_text_color = "primary";
        let mut cat_labels: Vec<(f64, String)> = vec![];
        let l: Lay;

        match kind {
            ChartKind::Bar => {
                let labels = a.labels.clone().ok_or("bar needs `labels` and `values`")?;
                let raw = a.values.clone().ok_or("bar needs `labels` and `values`")?;
                same_len("bar", labels.len(), raw.len())?;
                if labels.is_empty() {
                    return Err("bar needs at least one value".into());
                }
                let ex: Vec<String> = raw.iter().map(|c| c.to_expr(&vars)).collect::<Result<_>>()?;
                let v0: Vec<f64> = ex.iter().map(|e| eval_at_start(s.scene(), e)).collect::<Result<_>>()?;
                if v0.iter().any(|v| !v.is_finite() || *v < 0.0) {
                    return Err("bar values must be finite and 0 or more (at the variables' starting values)".into());
                }
                let errs = err_pairs(&a.err, v0.len())?;
                let top = v0.iter().zip(&errs).map(|(v, e)| v + e[1]).fold(0.0, f64::max).max(1e-9);
                let (lo, hi, step) = y_scale_of(0.0, top, true, a.y_range)?;
                let ytk = ticks(lo, hi, step);
                l = layout(ytk.iter().map(|v| fmt_tick(*v).len()).max().unwrap_or(1) as f64, true);
                mk_frame(s, &mut pen, &l)?;
                let k = l.ph / (hi - lo);
                let dec = a.decimals.map(|d| d as usize).unwrap_or(if v0.iter().all(|v| v.fract() == 0.0) { 0 } else { 1 });
                let m = labels.len();
                let slot = l.pw / m as f64;
                let bw = slot * 0.62;
                draw_axes(s, &mut pen, &l, &ytk, lo, hi, true)?;
                for i in 0..m {
                    let cx = (i as f64 + 0.5) * slot;
                    let h = lin(&ex[i], k, -k * lo);
                    pen.poly(s, format!("{base}_bar{i}"), &[[n(cx - bw / 2.0), "0".into()], [n(cx + bw / 2.0), "0".into()], [n(cx + bw / 2.0), h.clone()], [n(cx - bw / 2.0), h.clone()]], &col_of(i))?;
                    cat_labels.push((cx, labels[i].clone()));
                    if value_labels {
                        let at = [n(cx), shift(&h, 8.0 + a.err.as_ref().map_or(0.0, |_| errs[i][1] * k))];
                        if as_num(&ex[i]).is_some() {
                            pen.text(s, format!("{base}_val{i}"), &fmt(v0[i], dec), at, t, "center", all_text_color)?;
                        } else {
                            pen.textv(s, format!("{base}_val{i}"), &format!("{{{}:.{dec}f}}", ex[i]), at, t, "center", all_text_color)?;
                        }
                    }
                }
                if a.err.is_some() {
                    for i in 0..m {
                        let cx = (i as f64 + 0.5) * slot;
                        draw_err(s, &mut pen, i, n(cx), &ex[i], errs[i], k, lo, bw * 0.25)?;
                    }
                    data["err"] = json!(errs.iter().zip(&v0).map(|(e, v)| json!([v - e[0], v + e[1]])).collect::<Vec<_>>());
                }
                check_cat_width(&labels, slot, t, &mut warns);
                data["values"] = json!(v0);
                data["heights_px"] = json!(v0.iter().map(|v| (v - lo) * k).collect::<Vec<_>>());
                data["px_per_unit"] = json!(k);
                data["y_range"] = json!([lo, hi]);
            }
            ChartKind::Histogram => {
                let raw: Vec<Coord> = match (&a.values, &a.data) {
                    (Some(v), _) => v.clone(),
                    (None, Some(d)) => d.iter().map(|x| Coord::Num(*x)).collect(),
                    _ => return Err("histogram needs raw `values` (or `data`)".into()),
                };
                let vals: Vec<f64> = raw
                    .iter()
                    .map(|c| match c {
                        Coord::Num(v) if v.is_finite() => Ok(*v),
                        Coord::Expr(e) => as_num(e).ok_or_else(|| ToolError(format!("histogram values must be plain numbers, not `{e}`"))),
                        _ => Err(ToolError("histogram value is not finite".into())),
                    })
                    .collect::<Result<_>>()?;
                if vals.is_empty() {
                    return Err("histogram needs at least one value".into());
                }
                let (edge_arg, bin_n): (Option<Vec<f64>>, Option<u32>) = match (&a.edges, &a.bins) {
                    (Some(_), Some(_)) => return Err("give `bins` or `edges`, not both".into()),
                    (Some(e), None) => (Some(e.clone()), None),
                    (None, Some(Bins::Edges(e))) => (Some(e.clone()), None),
                    (None, Some(Bins::Count(c))) => (None, Some(*c)),
                    (None, None) => (None, None),
                };
                let edges: Vec<f64> = match (edge_arg, bin_n) {
                    (Some(e), _) => e,
                    (None, b) => {
                        let (mn, mx) = vals.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v)));
                        let k = b.map(|b| b as usize).unwrap_or_else(|| (vals.len() as f64).log2().ceil() as usize + 1).max(1);
                        if k > 60 {
                            return Err("at most 60 bins".into());
                        }
                        let (mn, mx) = if mx - mn < 1e-12 { (mn - 0.5, mx + 0.5) } else { (mn, mx) };
                        (0..=k).map(|i| mn + (mx - mn) * i as f64 / k as f64).collect()
                    }
                };
                if edges.len() < 2 || edges.len() > 61 || edges.windows(2).any(|w| w[0] >= w[1]) || edges.iter().any(|e| !e.is_finite()) {
                    return Err("edges must be 2 to 61 finite, strictly increasing numbers".into());
                }
                let (counts, outside) = bin_counts(&vals, &edges);
                if outside > 0 {
                    warns.push(format!("{outside} value(s) lie outside the edges and are not counted"));
                }
                let cmax = *counts.iter().max().unwrap_or(&1) as f64;
                let (lo, hi, step) = y_scale_of(0.0, cmax.max(1.0), true, a.y_range)?;
                let ytk = ticks(lo, hi, step);
                l = layout(ytk.iter().map(|v| fmt_tick(*v).len()).max().unwrap_or(1) as f64, true);
                mk_frame(s, &mut pen, &l)?;
                let k = l.ph / (hi - lo);
                let (x0, x1) = (edges[0], edges[edges.len() - 1]);
                let kx = l.pw / (x1 - x0);
                draw_axes(s, &mut pen, &l, &ytk, lo, hi, false)?;
                let m = counts.len();
                for i in 0..m {
                    let (xa, xb) = ((edges[i] - x0) * kx + 1.0, (edges[i + 1] - x0) * kx - 1.0);
                    let h = n((counts[i] as f64 - lo) * k);
                    pen.poly(s, format!("{base}_bar{i}"), &[[n(xa), "0".into()], [n(xb), "0".into()], [n(xb), h.clone()], [n(xa), h.clone()]], &col_of(i))?;
                    if value_labels && m <= 24 && counts[i] > 0 {
                        pen.text(s, format!("{base}_val{i}"), &format!("{}", counts[i]), [n((xa + xb) / 2.0), shift(&h, 8.0)], t, "center", all_text_color)?;
                    }
                }
                let every = edges.len().div_ceil(10).max(1);
                for (i, e) in edges.iter().enumerate().filter(|(i, _)| i % every == 0 || *i == edges.len() - 1 && every == 1) {
                    pen.text(s, format!("{base}_xtick{i}"), &fmt_tick(*e), [n((e - x0) * kx), n(-(6.0 + t * 0.85))], t, "center", "muted")?;
                }
                data["edges"] = json!(edges);
                data["counts"] = json!(counts);
                data["outside"] = json!(outside);
            }
            ChartKind::Pie => {
                let labels = a.labels.clone().ok_or("pie needs `labels` and `values`")?;
                let raw = a.values.clone().ok_or("pie needs `labels` and `values`")?;
                same_len("pie", labels.len(), raw.len())?;
                let m = labels.len();
                if !(1..=12).contains(&m) {
                    return Err("a pie takes 1 to 12 wedges".into());
                }
                let ex: Vec<String> = raw.iter().map(|c| c.to_expr(&vars)).collect::<Result<_>>()?;
                let v0: Vec<f64> = ex.iter().map(|e| eval_at_start(s.scene(), e)).collect::<Result<_>>()?;
                if v0.iter().any(|v| !v.is_finite() || *v < 0.0) || v0.iter().sum::<f64>() <= 0.0 {
                    return Err("pie values must be 0 or more and not all zero (at the variables' starting values)".into());
                }
                let dynamic = ex.iter().any(|e| as_num(e).is_none());
                let tot0: f64 = v0.iter().sum();
                let pct0: Vec<f64> = v0.iter().map(|v| 100.0 * v / tot0).collect();
                let dec = a.decimals.map(|d| d as usize).unwrap_or(if pct0.iter().all(|p| (p - p.round()).abs() < 1e-9) { 0 } else { 1 });
                // pie area: below the title, labels on both sides
                let lab_w = t * 0.55 * (labels.iter().map(|x| x.chars().count()).max().unwrap_or(1) + 5) as f64;
                let (py0, pb) = (top0 + if has_y { t * 1.5 } else { 0.0 } + t, oy + oh - 10.0);
                let rr = ((pb - py0) / 2.0 - t * 1.2).min((ow / 2.0 - lab_w - 20.0).max(60.0)).max(60.0);
                let cxc = ox + ow / 2.0;
                l = Lay { t, px0: cxc - rr - lab_w - 20.0, py0, pw: 2.0 * (rr + lab_w + 20.0), ph: pb - py0 };
                mk_frame(s, &mut pen, &l)?;
                let (cx, cy) = (rr + lab_w + 20.0, l.ph / 2.0);
                let steps = 28usize;
                let tot_e = ex.iter().skip(1).fold(format!("({})", ex[0]), |acc, e| format!("{acc}+({e})"));
                let mut cum_e = "0".to_string();
                let mut cum0 = 0.0;
                for i in 0..m {
                    // angle at the wedge start (clockwise from the top), as an expression and a number
                    let (a0_e, sweep_e) = if dynamic { (format!("pi/2-2*pi*({cum_e})/({tot_e})"), format!("2*pi*({})/({tot_e})", ex[i])) } else { (n(std::f64::consts::FRAC_PI_2 - 2.0 * std::f64::consts::PI * cum0 / tot0), n(2.0 * std::f64::consts::PI * v0[i] / tot0)) };
                    let mut pts: Vec<Px> = vec![[n(cx), n(cy)]];
                    for j in 0..=steps {
                        let ang = if dynamic { format!("({a0_e})-({sweep_e})*{}", n(j as f64 / steps as f64)) } else { n(as_num(&a0_e).unwrap_or(0.0) - as_num(&sweep_e).unwrap_or(0.0) * j as f64 / steps as f64) };
                        let (xe, ye) = if dynamic { (format!("{}+{}*cos({ang})", n(cx), n(rr)), format!("{}+{}*sin({ang})", n(cy), n(rr))) } else { let g = as_num(&ang).unwrap_or(0.0); (n(cx + rr * g.cos()), n(cy + rr * g.sin())) };
                        pts.push([xe, ye]);
                    }
                    pen.poly(s, format!("{base}_wedge{i}"), &pts, &col_of(i))?;
                    // label outside, at the mid angle
                    let mid0 = std::f64::consts::FRAC_PI_2 - 2.0 * std::f64::consts::PI * (cum0 + v0[i] / 2.0) / tot0;
                    let (cs, sn) = (mid0.cos(), mid0.sin());
                    let align = if cs > 0.2 { "left" } else if cs < -0.2 { "right" } else { "center" };
                    let gap = 16.0;
                    let ybase = sn * (rr + gap) - t * 0.35 + if sn > 0.8 { t * 0.35 } else if sn < -0.8 { -t * 0.55 } else { 0.0 };
                    let at: Px = if dynamic {
                        let mid = format!("pi/2-2*pi*(({cum_e})+({})/2)/({tot_e})", ex[i]);
                        [format!("{}+{}*cos({mid})", n(cx), n(rr + gap)), format!("{}+{}*sin({mid})+({})", n(cy), n(rr + gap), n(ybase - sn * (rr + gap)))]
                    } else {
                        [n(cx + cs * (rr + gap)), n(cy + ybase)]
                    };
                    if value_labels {
                        if dynamic {
                            pen.textv(s, format!("{base}_lab{i}"), &format!("{} {{100*({})/({tot_e}):.{dec}f}}%", labels[i], ex[i]), at, t, align, all_text_color)?;
                        } else {
                            pen.text(s, format!("{base}_lab{i}"), &format!("{} {}%", labels[i], fmt(pct0[i], dec)), at, t, align, all_text_color)?;
                        }
                    } else {
                        pen.text(s, format!("{base}_lab{i}"), &labels[i], at, t, align, all_text_color)?;
                    }
                    cum_e = if i == 0 { format!("({})", ex[0]) } else { format!("{cum_e}+({})", ex[i]) };
                    cum0 += v0[i];
                }
                data["total"] = json!(tot0);
                data["percentages"] = json!(pct0);
                data["angles_deg"] = json!(pie_angles(&v0));
                data["radius_px"] = json!(rr);
            }
            ChartKind::Box => {
                let series = match (&a.series, &a.data) {
                    (Some(sr), _) => sr.clone(),
                    (None, Some(d)) => vec![ChartSeries { name: None, values: d.clone() }],
                    _ => return Err("box needs `series` (one or more {name, values}) or raw `data`".into()),
                };
                let qm = a.quartile_method.unwrap_or(QuartileMethod::Exclusive);
                if !(1..=10).contains(&series.len()) || series.iter().any(|s| s.values.is_empty() || s.values.iter().any(|v| !v.is_finite())) {
                    return Err("box needs 1 to 10 series, each with at least one finite value".into());
                }
                struct St { q1: f64, med: f64, q3: f64, wlo: f64, whi: f64, outl: Vec<f64> }
                let stats: Vec<St> = series
                    .iter()
                    .map(|sr| {
                        let mut v = sr.values.clone();
                        v.sort_by(|a, b| a.total_cmp(b));
                        let (q1, med, q3) = quartiles_with(&v, qm);
                        let iqr = q3 - q1;
                        let (fl, fh) = (q1 - 1.5 * iqr, q3 + 1.5 * iqr);
                        let wlo = v.iter().cloned().filter(|x| *x >= fl).fold(f64::INFINITY, f64::min);
                        let whi = v.iter().cloned().filter(|x| *x <= fh).fold(f64::NEG_INFINITY, f64::max);
                        St { q1, med, q3, wlo, whi, outl: v.iter().cloned().filter(|x| *x < fl || *x > fh).collect() }
                    })
                    .collect();
                let all: Vec<f64> = series.iter().flat_map(|s| s.values.iter().cloned()).collect();
                let (mn, mx) = all.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v)));
                let (lo, hi, step) = y_scale_of(mn, mx, false, a.y_range)?;
                let ytk = ticks(lo, hi, step);
                l = layout(ytk.iter().map(|v| fmt_tick(*v).len()).max().unwrap_or(1) as f64, true);
                mk_frame(s, &mut pen, &l)?;
                let k = l.ph / (hi - lo);
                let py = |v: f64| n((v - lo) * k);
                draw_axes(s, &mut pen, &l, &ytk, lo, hi, true)?;
                let m = series.len();
                let slot = l.pw / m as f64;
                let bw = (slot * 0.38).min(150.0);
                let names: Vec<String> = series.iter().enumerate().map(|(i, s)| s.name.clone().unwrap_or_else(|| format!("series {}", i + 1))).collect();
                let mut jd = vec![];
                for (i, st) in stats.iter().enumerate() {
                    let cx = (i as f64 + 0.5) * slot;
                    let col = col_of(i);
                    let (xa, xb) = (n(cx - bw / 2.0), n(cx + bw / 2.0));
                    pen.poly(s, format!("{base}_box{i}"), &[[xa.clone(), py(st.q1)], [xb.clone(), py(st.q1)], [xb.clone(), py(st.q3)], [xa.clone(), py(st.q3)]], &col)?;
                    pen.seg(s, format!("{base}_med{i}"), [xa.clone(), py(st.med)], [xb.clone(), py(st.med)], "primary", 4.0, 1.0)?;
                    pen.seg(s, format!("{base}_wlo{i}"), [n(cx), py(st.q1)], [n(cx), py(st.wlo)], "primary", 2.5, 0.9)?;
                    pen.seg(s, format!("{base}_whi{i}"), [n(cx), py(st.q3)], [n(cx), py(st.whi)], "primary", 2.5, 0.9)?;
                    let cap = bw * 0.3;
                    pen.seg(s, format!("{base}_caplo{i}"), [n(cx - cap), py(st.wlo)], [n(cx + cap), py(st.wlo)], "primary", 2.5, 0.9)?;
                    pen.seg(s, format!("{base}_caphi{i}"), [n(cx - cap), py(st.whi)], [n(cx + cap), py(st.whi)], "primary", 2.5, 0.9)?;
                    for (j, o) in st.outl.iter().enumerate() {
                        let mut d = Pen { acc: Acc::new("chart"), frame: pen.frame.clone(), base: pen.base.clone(), look: pen.look.clone() };
                        std::mem::swap(&mut d.acc, &mut pen.acc);
                        d.dot(s, format!("{base}_out{i}_{j}"), [n(cx), py(*o)], t * 0.28, &col)?;
                        std::mem::swap(&mut d.acc, &mut pen.acc);
                    }
                    cat_labels.push((cx, names[i].clone()));
                    jd.push(json!({"name": names[i], "n": series[i].values.len(), "min": all_min(&series[i].values), "q1": st.q1, "median": st.med, "q3": st.q3, "max": all_max(&series[i].values),
                        "iqr": st.q3 - st.q1, "lower_fence": st.q1 - 1.5 * (st.q3 - st.q1), "upper_fence": st.q3 + 1.5 * (st.q3 - st.q1), "whisker_low": st.wlo, "whisker_high": st.whi, "outliers": st.outl}));
                }
                check_cat_width(&names, slot, t, &mut warns);
                data["series"] = json!(jd);
                data["y_range"] = json!([lo, hi]);
            }
            ChartKind::Dot | ChartKind::Scatter => {
                let pts = a.points.clone().ok_or("dot and scatter need `points` [[x, y], ...]")?;
                if pts.is_empty() {
                    return Err("give at least one point".into());
                }
                let ex: Vec<[String; 2]> = pts.iter().map(|p| Ok([p[0].to_expr(&vars)?, p[1].to_expr(&vars)?])).collect::<Result<_>>()?;
                let p0: Vec<[f64; 2]> = ex.iter().map(|p| Ok([eval_at_start(s.scene(), &p[0])?, eval_at_start(s.scene(), &p[1])?])).collect::<Result<_>>()?;
                let ext = |i: usize| p0.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| (a.min(p[i]), b.max(p[i])));
                let ((xmn, xmx), (mut ymn, mut ymx)) = (ext(0), ext(1));
                let errs = err_pairs(&a.err, p0.len())?;
                for (p, e) in p0.iter().zip(&errs) {
                    ymn = ymn.min(p[1] - e[0]);
                    ymx = ymx.max(p[1] + e[1]);
                }
                let (xlo, xhi, xstep) = y_scale_of(xmn, xmx, false, a.x_range)?;
                let zero = kind == ChartKind::Dot && ymn >= 0.0;
                let (ylo, yhi, ystep) = y_scale_of(ymn, ymx, zero, a.y_range)?;
                let ytk = ticks(ylo, yhi, ystep);
                l = layout(ytk.iter().map(|v| fmt_tick(*v).len()).max().unwrap_or(1) as f64, true);
                mk_frame(s, &mut pen, &l)?;
                let (kx, ky) = (l.pw / (xhi - xlo), l.ph / (yhi - ylo));
                draw_axes(s, &mut pen, &l, &ytk, ylo, yhi, false)?;
                for x in ticks(xlo, xhi, xstep) {
                    pen.text(s, format!("{base}_xtick{}", fmt_tick(x).replace(['-', '.'], "_")), &fmt_tick(x), [n((x - xlo) * kx), n(-(6.0 + t * 0.85))], t, "center", "muted")?;
                }
                let r = if kind == ChartKind::Dot { t * 0.42 } else { t * 0.3 };
                for (i, p) in ex.iter().enumerate() {
                    let at: Px = [lin(&p[0], kx, -kx * xlo), lin(&p[1], ky, -ky * ylo)];
                    if kind == ChartKind::Dot {
                        let foot: Px = [at[0].clone(), n((ymn.min(0.0).max(ylo) - ylo) * ky)];
                        pen.seg(s, format!("{base}_stem{i}"), foot, at.clone(), "muted", 3.0, 0.8)?;
                    }
                    pen.dot(s, format!("{base}_pt{i}"), at.clone(), r, &col_of(i))?;
                    if value_labels {
                        let tpl = format!("{{{}:.1f}}", p[1]);
                        pen.textv(s, format!("{base}_val{i}"), &tpl, [at[0].clone(), shift(&at[1], r + 8.0)], t, "center", all_text_color)?;
                    }
                }
                if a.err.is_some() {
                    for (i, p) in ex.iter().enumerate() {
                        draw_err(s, &mut pen, i, lin(&p[0], kx, -kx * xlo), &p[1], errs[i], ky, ylo, t * 0.3)?;
                    }
                    data["err"] = json!(errs.iter().zip(&p0).map(|(e, p)| json!([p[1] - e[0], p[1] + e[1]])).collect::<Vec<_>>());
                }
                data["points"] = json!(p0);
                data["x_range"] = json!([xlo, xhi]);
                data["y_range"] = json!([ylo, yhi]);
            }
        }

        // category labels under the axis (bar, box)
        for (i, (cx, name)) in cat_labels.iter().enumerate() {
            pen.text(s, format!("{base}_cat{i}"), name, [n(*cx), n(-(6.0 + l.t * 0.85))], l.t, "center", all_text_color)?;
        }
        // title and axis labels on the canvas
        let canvas_text = |s: &mut Session, pen: &mut Pen, id: String, text: &str, at: [f64; 2], size: f64, align: &str, color: &str| -> Result<()> {
            pen.acc.make(s, "text_add", id, json!({"text": text, "at": at, "size": size, "align": align, "style": {"color": color}}))
        };
        if let Some(tt) = &a.title {
            canvas_text(s, &mut pen, format!("{base}_title"), tt, [ox + ow / 2.0, oy + ts], ts, "center", "primary")?;
        }
        if let Some(yl) = &a.y_label {
            canvas_text(s, &mut pen, format!("{base}_ylabel"), yl, [l.px0, ylab_y], l.t, "left", "muted")?;
        }
        if let Some(xl) = &a.x_label {
            canvas_text(s, &mut pen, format!("{base}_xlabel"), xl, [l.px0 + l.pw / 2.0, l.py0 + l.ph + 6.0 + l.t * 1.0 + l.t * 1.25], l.t, "center", "muted")?;
        }

        let mut g = json!({"ids": pen.acc.ids, "id": base});
        if let Some(lb) = &c.label {
            g["label"] = json!(lb);
        }
        if let Some(gr) = &c.group {
            g["group"] = json!(gr);
        }
        if let Some(rv) = c.reveal {
            g["reveal"] = json!(rv);
        }
        let o = call_nested(s, "chart", "group_create", g)?;
        pen.acc.out.created.extend(o.created);
        pen.acc.out.warnings.extend(warns.clone());
        pen.acc.out.data = data;
        pen.acc.out.summary = format!("{kind:?} chart as group `{base}` ({} marks and labels, frame `{}`)", pen.acc.ids.len(), pen.frame).to_lowercase();
        Ok(pen.acc.out)
    })
}

/// Per-point (lower, upper) error lengths; empty `err` means none. Must give one entry per point.
fn err_pairs(err: &Option<Vec<Err1>>, m: usize) -> Result<Vec<[f64; 2]>> {
    match err {
        None => Ok(vec![[0.0, 0.0]; m]),
        Some(e) if e.len() == m => {
            let v: Vec<[f64; 2]> = e.iter().map(Err1::lo_hi).collect();
            if v.iter().flatten().any(|x| !x.is_finite()) {
                return Err("err values must be finite".into());
            }
            Ok(v)
        }
        Some(e) => Err(ToolError(format!("err has {} entries but there are {m} marks", e.len()))),
    }
}

/// Error bar for mark `i` at pixel x `cx`: a vertical segment `<id>_err<i>` from value - lo to value + hi (value is an
/// expression in y units, `k` px per unit, `lo` the axis minimum) plus caps `<id>_errlo<i>` and `<id>_errhi<i>`.
#[allow(clippy::too_many_arguments)]
fn draw_err(s: &mut Session, pen: &mut Pen, i: usize, cx: String, value: &str, e: [f64; 2], k: f64, lo: f64, cap: f64) -> Result<()> {
    let base = pen.base.clone();
    let ylo = lin(value, k, -k * lo - k * e[0]);
    let yhi = lin(value, k, -k * lo + k * e[1]);
    pen.seg(s, format!("{base}_err{i}"), [cx.clone(), ylo.clone()], [cx.clone(), yhi.clone()], "primary", 2.5, 0.9)?;
    for (nm, y) in [("errlo", ylo), ("errhi", yhi)] {
        let (xa, xb) = (shift(&cx, -cap), shift(&cx, cap));
        pen.seg(s, format!("{base}_{nm}{i}"), [xa, y.clone()], [xb, y], "primary", 2.5, 0.9)?;
    }
    Ok(())
}

fn all_min(v: &[f64]) -> f64 {
    v.iter().cloned().fold(f64::INFINITY, f64::min)
}
fn all_max(v: &[f64]) -> f64 {
    v.iter().cloned().fold(f64::NEG_INFINITY, f64::max)
}

fn check_cat_width(labels: &[String], slot: f64, t: f64, warns: &mut Vec<String>) {
    let w = labels.iter().map(|x| x.chars().count()).max().unwrap_or(0) as f64 * t * 0.58;
    if w > slot * 0.95 {
        warns.push(format!("category labels (~{w:.0} px wide) are wider than a slot ({slot:.0} px): shorten them, widen `at` or use fewer categories"));
    }
}

/// Axis lines, faint horizontal grid and y tick labels.
fn draw_axes(s: &mut Session, pen: &mut Pen, l: &Lay, ytk: &[f64], lo: f64, hi: f64, grid_from_zero: bool) -> Result<()> {
    let k = l.ph / (hi - lo);
    let base = pen.base.clone();
    for (i, v) in ytk.iter().enumerate() {
        let y = n((v - lo) * k);
        if i > 0 || !grid_from_zero {
            pen.seg(s, format!("{base}_grid{i}"), ["0".into(), y.clone()], [n(l.pw), y.clone()], "muted", 1.0, 0.22)?;
        }
        pen.text(s, format!("{base}_ytick{i}"), &fmt_tick(*v), [n(-12.0), shift(&y, -l.t * 0.35)], l.t, "right", "muted")?;
    }
    pen.seg(s, format!("{base}_xaxis"), ["0".into(), "0".into()], [n(l.pw), "0".into()], "muted", 2.5, 0.9)?;
    pen.seg(s, format!("{base}_yaxis"), ["0".into(), "0".into()], ["0".into(), n(l.ph)], "muted", 2.5, 0.9)?;
    let _ = num_strs;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quartiles_median_of_halves() {
        // 1..9: median 5 excluded, lower half 1..4 (median 2.5), upper half 6..9 (median 7.5)
        assert_eq!(quartiles(&[1., 2., 3., 4., 5., 6., 7., 8., 9.]), (2.5, 5.0, 7.5));
        // 1..8: halves 1..4 and 5..8
        assert_eq!(quartiles(&[1., 2., 3., 4., 5., 6., 7., 8.]), (2.5, 4.5, 6.5));
        assert_eq!(quartiles(&[7.0]), (7.0, 7.0, 7.0));
        assert_eq!(quartiles(&[2.0, 4.0]), (2.0, 3.0, 4.0));
    }

    #[test]
    fn bins_closed_form() {
        // edges 0,2,4,6: [0,2) [2,4) [4,6]
        let (c, out) = bin_counts(&[0., 1., 1.9, 2., 3., 4., 5., 6., 7.], &[0., 2., 4., 6.]);
        assert_eq!(c, vec![3, 2, 3]);
        assert_eq!(out, 1);
    }

    #[test]
    fn pie_angles_sum() {
        let a = pie_angles(&[1.0, 1.0, 2.0]);
        assert_eq!(a, vec![90.0, 90.0, 180.0]);
    }
}
