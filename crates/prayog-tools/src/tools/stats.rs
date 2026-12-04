//! Tier 2 `scatter_fit` and `distribution` (toolset graph): least-squares fits and probability distributions, built ONLY by
//! calling tier-1 tools (`layout_axes` for an invisible pixel frame, `shape_polygon`, `shape_polyline`, `shape_segment`,
//! `shape_point`, `text_add`, `group_create`).
//!
//! Geometry as in `chart`: every mark lives on a hidden frame `<id>_frame` whose unit is one canvas pixel (x right, y UP from
//! the bottom-left corner of the plot area).
use super::build::*;
use super::linear::{eval_at_start, style_json, want_id, Acc};
use super::graph::cj;
use crate::types::Point;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::{call_nested, ToolDef};
use crate::session::Session;
use crate::tool;
use serde_json::{json, Map, Value};

// ---------------------------------------------------------------- statistics (closed forms, unit-tested)

/// Which curve `scatter_fit` fits.
#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum FitKind {
    Linear,
    Quadratic,
    Exponential,
}

/// Which distribution `distribution` draws.
#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum DistKind {
    Normal,
    Binomial,
}

/// Least-squares line through the points: slope, intercept, Pearson r (NaN when y is constant), r squared.
/// Uses sxx = sum (x - xbar)^2, sxy = sum (x - xbar)(y - ybar), syy = sum (y - ybar)^2.
pub fn linear_fit(p: &[[f64; 2]]) -> Result<(f64, f64, f64, f64)> {
    let m = p.len() as f64;
    let (xb, yb) = (p.iter().map(|q| q[0]).sum::<f64>() / m, p.iter().map(|q| q[1]).sum::<f64>() / m);
    let sxx: f64 = p.iter().map(|q| (q[0] - xb).powi(2)).sum();
    let sxy: f64 = p.iter().map(|q| (q[0] - xb) * (q[1] - yb)).sum();
    let syy: f64 = p.iter().map(|q| (q[1] - yb).powi(2)).sum();
    if sxx < 1e-12 {
        return Err(ToolError("all x values are equal: no line can be fitted".into()));
    }
    let slope = sxy / sxx;
    let r = if syy < 1e-12 { f64::NAN } else { sxy / (sxx * syy).sqrt() };
    let r2 = if syy < 1e-12 { 1.0 } else { r * r };
    Ok((slope, yb - slope * xb, r, r2))
}

/// Least-squares parabola y = a x^2 + b x + c by the normal equations (Gaussian elimination).
pub fn quadratic_fit(p: &[[f64; 2]]) -> Result<[f64; 3]> {
    let mut s = [0.0f64; 5];
    let mut t = [0.0f64; 3];
    for q in p {
        for (k, sk) in s.iter_mut().enumerate() {
            *sk += q[0].powi(k as i32);
        }
        for (k, tk) in t.iter_mut().enumerate() {
            *tk += q[1] * q[0].powi(k as i32);
        }
    }
    // unknowns (c, b, a)
    let mut m = [[s[0], s[1], s[2], t[0]], [s[1], s[2], s[3], t[1]], [s[2], s[3], s[4], t[2]]];
    for i in 0..3 {
        let piv = (i..3).max_by(|&a, &b| m[a][i].abs().total_cmp(&m[b][i].abs())).unwrap_or(i);
        m.swap(i, piv);
        if m[i][i].abs() < 1e-9 {
            return Err(ToolError("a parabola needs at least 3 distinct x values".into()));
        }
        for j in 0..3 {
            if j != i {
                let f = m[j][i] / m[i][i];
                for k in i..4 {
                    m[j][k] -= f * m[i][k];
                }
            }
        }
    }
    Ok([m[2][3] / m[2][2], m[1][3] / m[1][1], m[0][3] / m[0][0]])
}

/// Binomial pmf for k = 0..=n.
pub fn binomial_pmf(n: u32, p: f64) -> Vec<f64> {
    (0..=n)
        .map(|k| {
            if p <= 0.0 {
                return if k == 0 { 1.0 } else { 0.0 };
            }
            if p >= 1.0 {
                return if k == n { 1.0 } else { 0.0 };
            }
            let lnc: f64 = (1..=k).map(|i| (f64::from(n - k + i)).ln() - f64::from(i).ln()).sum();
            (lnc + f64::from(k) * p.ln() + f64::from(n - k) * (1.0 - p).ln()).exp()
        })
        .collect()
}

/// P(a < X < b) for X ~ Normal(mu, sigma) via the error function; infinite ends allowed.
pub fn normal_prob(mu: f64, sigma: f64, a: f64, b: f64) -> f64 {
    let phi = |x: f64| if x == f64::INFINITY { 1.0 } else if x == f64::NEG_INFINITY { 0.0 } else { 0.5 * (1.0 + prayog_core::expr::erf((x - mu) / (sigma * std::f64::consts::SQRT_2))) };
    phi(b) - phi(a)
}

fn pdf(mu: f64, sigma: f64, x: f64) -> f64 {
    (-0.5 * ((x - mu) / sigma).powi(2)).exp() / (sigma * (2.0 * std::f64::consts::PI).sqrt())
}

// ---------------------------------------------------------------- shared drawing helpers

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

fn fmt_tick(v: f64) -> String {
    let r = (v * 1e6).round() / 1e6;
    if r.fract() == 0.0 { format!("{}", r as i64) } else { format!("{r}") }
}

fn r6(v: f64) -> f64 {
    let r = (v * 1e6).round() / 1e6;
    if r == 0.0 { 0.0 } else { r }
}

fn pj(p: [f64; 2]) -> Value {
    json!([r6(p[0]), r6(p[1])])
}

/// Pixel layout of the plot area inside the `at` rectangle.
struct Lay {
    t: f64,
    ts: f64,
    px0: f64,
    py0: f64,
    pw: f64,
    ph: f64,
    row_y: f64,
    extra: f64,
}

struct Plot {
    acc: Acc,
    frame: String,
    base: String,
    look: Map<String, Value>,
}

#[allow(clippy::too_many_arguments)]
impl Plot {
    fn seg(&mut self, s: &mut Session, id: String, a: [f64; 2], b: [f64; 2], color: &str, width: f64, opacity: f64, dash: bool) -> Result<()> {
        let mut st = json!({"color": color, "width": width, "opacity": opacity});
        if dash {
            st["dash"] = json!(true);
        }
        self.acc.make(s, "shape_segment", id, json!({"from": pj(a), "to": pj(b), "space": self.frame, "style": st}))
    }
    fn path(&mut self, s: &mut Session, id: String, pts: &[[f64; 2]], color: &str, width: f64) -> Result<()> {
        let st = json!({"color": color, "width": width});
        self.acc.make(s, "shape_polyline", id, json!({"points": pts.iter().map(|p| pj(*p)).collect::<Vec<_>>(), "space": self.frame, "style": st}))
    }
    fn text(&mut self, s: &mut Session, id: String, text: &str, at: [f64; 2], size: f64, align: &str, color: &str) -> Result<()> {
        self.acc.make(s, "text_add", id, json!({"text": text, "at": pj(at), "space": self.frame, "size": size, "align": align, "style": {"color": color}}))
    }
    fn canvas_text(&mut self, s: &mut Session, id: String, text: &str, at: [f64; 2], size: f64, align: &str, color: &str) -> Result<()> {
        self.acc.make(s, "text_add", id, json!({"text": text, "at": pj(at), "size": size, "align": align, "style": {"color": color}}))
    }
    /// Filled polygon in the mark look (preset soft unless the user said otherwise).
    fn poly(&mut self, s: &mut Session, id: String, pts: &[[f64; 2]], color: &str, fill_opacity: f64) -> Result<()> {
        let mut st = self.look.clone();
        let col = st.get("color").cloned().unwrap_or(json!(color));
        st.entry("preset").or_insert(json!("soft"));
        st.insert("color".into(), col.clone());
        st.entry("fill").or_insert(col);
        st.entry("fill_opacity").or_insert(json!(fill_opacity));
        st.entry("width").or_insert(json!(1.5));
        self.acc.make(s, "shape_polygon", id, json!({"points": pts.iter().map(|p| pj(*p)).collect::<Vec<_>>(), "space": self.frame, "style": st}))
    }
    fn dot(&mut self, s: &mut Session, id: String, at: [f64; 2], radius: f64, color: &str) -> Result<()> {
        let mut st = Map::new();
        st.insert("preset".into(), self.look.get("preset").cloned().unwrap_or(json!("soft")));
        st.insert("color".into(), self.look.get("color").cloned().unwrap_or(json!(color)));
        self.acc.make(s, "shape_point", id, json!({"at": pj(at), "space": self.frame, "radius": radius, "style": st}))
    }
}

struct Frame<'a> {
    at: [f64; 4],
    title: &'a Option<String>,
    x_label: &'a Option<String>,
    row: bool,
    extra_bottom: f64,
    ytick_chars: usize,
}

fn layout(s: &Session, f: &Frame) -> Result<Lay> {
    let sizes = prayog_core::audience::sizes(s.scene().get("audience").and_then(Value::as_str));
    let t = f64::from(sizes.tick).max(f64::from(sizes.min_text));
    let ts = (f64::from(sizes.value) * 1.2).round();
    let [ox, oy, ow, oh] = f.at;
    if !(ow > 200.0 && oh > 200.0 && [ox, oy].iter().all(|v| v.is_finite())) {
        return Err("at must be [x, y, w, h] with w and h above 200".into());
    }
    let top0 = oy + if f.title.is_some() { ts * 1.5 } else { 4.0 };
    let row_y = top0 + t * 0.9;
    let head = if f.row { t * 1.6 } else { 0.0 };
    let bottom_pad = 8.0 + t + 10.0 + if f.x_label.is_some() { t * 1.5 } else { 0.0 } + f.extra_bottom;
    let left = f.ytick_chars as f64 * t * 0.62 + 22.0;
    let (px0, py0) = (ox + left, top0 + head);
    Ok(Lay { t, ts, px0, py0, pw: ow - left - 24.0, ph: (oy + oh - bottom_pad) - py0, row_y, extra: f.extra_bottom })
}

fn open_plot(s: &mut Session, caller: &'static str, base: &str, look: Map<String, Value>, l: &Lay) -> Result<Plot> {
    let mut p = Plot { acc: Acc::new(caller), frame: format!("{base}_frame"), base: base.to_string(), look };
    let o = call_nested(s, caller, "layout_axes", json!({"id": p.frame, "x_range": [0, l.pw, l.pw], "y_range": [0, l.ph, l.ph], "rect": [l.px0, l.py0, l.pw, l.ph], "show": false, "clip": false}))?;
    p.acc.out.created.extend(o.created);
    Ok(p)
}

/// Axis lines, faint horizontal grid, y tick labels (and x tick labels at the given pixel positions).
fn draw_axes(s: &mut Session, p: &mut Plot, l: &Lay, ylo: f64, yhi: f64, step: f64, xticks: &[(f64, String)]) -> Result<()> {
    let k = l.ph / (yhi - ylo);
    let base = p.base.clone();
    for (i, v) in ticks(ylo, yhi, step).iter().enumerate() {
        let y = (v - ylo) * k;
        if i > 0 {
            p.seg(s, format!("{base}_grid{i}"), [0.0, y], [l.pw, y], "muted", 1.0, 0.22, false)?;
        }
        p.text(s, format!("{base}_ytick{i}"), &fmt_tick(*v), [-12.0, y - l.t * 0.35], l.t, "right", "muted")?;
    }
    for (i, (x, txt)) in xticks.iter().enumerate() {
        p.text(s, format!("{base}_xtick{i}"), txt, [*x, -(6.0 + l.t * 0.85)], l.t, "center", "muted")?;
    }
    p.seg(s, format!("{base}_xaxis"), [0.0, 0.0], [l.pw, 0.0], "muted", 2.5, 0.9, false)?;
    p.seg(s, format!("{base}_yaxis"), [0.0, 0.0], [0.0, l.ph], "muted", 2.5, 0.9, false)
}

fn titles(s: &mut Session, p: &mut Plot, l: &Lay, at: [f64; 4], title: &Option<String>, x_label: &Option<String>, y_label: &Option<String>) -> Result<()> {
    let base = p.base.clone();
    if let Some(tt) = title {
        p.canvas_text(s, format!("{base}_title"), tt, [at[0] + at[2] / 2.0, at[1] + l.ts], l.ts, "center", "primary")?;
    }
    if let Some(yl) = y_label {
        p.canvas_text(s, format!("{base}_ylabel"), yl, [l.px0, l.row_y], l.t, "left", "muted")?;
    }
    if let Some(xl) = x_label {
        p.canvas_text(s, format!("{base}_xlabel"), xl, [l.px0 + l.pw / 2.0, l.py0 + l.ph + 6.0 + l.t * 2.25 + l.extra], l.t, "center", "muted")?;
    }
    Ok(())
}

fn finish(s: &mut Session, mut p: Plot, c: &Common, base: &str, data: Value, what: &str) -> Result<Outcome> {
    let mut g = json!({"ids": p.acc.ids, "id": base});
    if let Some(lb) = &c.label {
        g["label"] = json!(lb);
    }
    if let Some(gr) = &c.group {
        g["group"] = json!(gr);
    }
    if let Some(rv) = c.reveal {
        g["reveal"] = json!(rv);
    }
    let o = call_nested(s, p.acc.caller, "group_create", g)?;
    p.acc.out.created.extend(o.created);
    p.acc.out.data = data;
    p.acc.out.summary = format!("{what} as group `{base}` ({} marks and labels, frame `{}`)", p.acc.ids.len(), p.frame);
    Ok(p.acc.out)
}

fn signed(v: f64, dec: usize) -> String {
    let s = format!("{:.dec$}", v.abs());
    if v < 0.0 && s.chars().any(|c| c.is_ascii_digit() && c != '0') { format!("- {s}") } else { format!("+ {s}") }
}

// ---------------------------------------------------------------- scatter_fit

shape_args!(
    ScatterFitArgs {
        /// Data points [x, y], at least 2. Plain numbers, or (linear fit only) expressions over scene variables: then the points, the fit
        /// line and the equation / r label are live, so tweening a variable moves a point and the label recomputes. Set y_range then.
        points: Vec<Point>,
        /// linear (default) | quadratic | exponential (y = a e^(b x), needs y > 0).
        fit: Option<FitKind>,
        /// Draw the vertical residual segments from each point to the fit (default true).
        residuals: Option<bool>,
        /// Print the equation and r / r^2 above the plot (default true).
        show_label: Option<bool>,
        /// Decimals in the label (default 2).
        decimals: Option<u32>,
        /// The plot's frame on the canvas [x, y, w, h] including title, labels and ticks (default [90, 30, 1100, 660]).
        at: Option<[f64; 4]>,
        /// Title centred at the top of the frame.
        title: Option<String>,
        x_label: Option<String>,
        y_label: Option<String>,
        /// Fix the visible x range [min, max] (default: nice bounds with a small margin).
        x_range: Option<[f64; 2]>,
        y_range: Option<[f64; 2]>,
    }
);

shape_args!(
    DistributionArgs {
        /// normal | binomial.
        kind: DistKind,
        /// binomial: number of trials n (1 to 60).
        n: Option<u32>,
        /// binomial: success probability p.
        p: Option<f64>,
        /// normal: mean mu (default 0).
        mu: Option<f64>,
        /// normal: standard deviation sigma > 0 (default 1).
        sigma: Option<f64>,
        /// normal: lower end of the shaded region (default: unbounded below). binomial: first highlighted k (inclusive).
        a: Option<f64>,
        /// normal: upper end of the shaded region (default: unbounded above). binomial: last highlighted k (inclusive).
        b: Option<f64>,
        /// binomial: overlay the normal approximation curve (mean np, sd sqrt(np(1-p))); default true.
        overlay: Option<bool>,
        /// normal: dashed markers at the mean and mu +- 1, 2, 3 sigma with labels (default true).
        sigma_markers: Option<bool>,
        /// binomial: print each pmf value above its bar (default: true when n <= 12).
        value_labels: Option<bool>,
        /// Decimals of printed probabilities (default 3).
        decimals: Option<u32>,
        at: Option<[f64; 4]>,
        title: Option<String>,
        x_label: Option<String>,
        y_label: Option<String>,
    }
);

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!(
            "scatter_fit",
            "graph",
            2,
            "A scatter plot with a least-squares fit (fit: linear default | quadratic | exponential), optional vertical residual segments from each point to the fit, and a label with the equation y = m x + b and r, r^2. Drawn in a hidden pixel frame `<id>_frame` inside the `at` rectangle, soft 2.5D look (style \"soft\", default) or style \"flat\". Stable ids: <id>_pt<i>, <id>_fit, <id>_res<i> (omitted when the residual is 0), <id>_label, the whole plot is group `<id>`; the fit line and residuals are ordinary shapes so anim_draw / fade_in work on them. Returns in `data`: slope, intercept, r, r2 (linear; r is null for other fits), coefficients, residuals (y - fit), sum_residuals, sse, label.",
            ScatterFitArgs,
            r#"{"points":[[1,2],[2,3],[3,5],[4,4],[5,6]],"id":"fit","title":"Study time vs score"}"#,
            scatter_fit
        ),
        tool!(
            "distribution",
            "graph",
            2,
            "A probability distribution. kind binomial (n, p): bars for the pmf at k = 0..n with an optional normal-approximation curve overlay (mean np, sd sqrt(np(1-p))); a and b highlight the bars k = a..b and return their probability. kind normal (mu, sigma): a bell curve with optional shaded region between a and b (either may be left out for unbounded) whose probability is computed with erf, plus dashed markers at the mean and +-1, 2, 3 sigma. Soft 2.5D look (default) or style \"flat\". Stable ids: <id>_bar<k>, <id>_curve, <id>_shade, <id>_mu, <id>_sigp1.. / <id>_sigm1.., <id>_prob (label), the whole plot is group `<id>`. Returns in `data`: binomial pmf, cdf, mean, sd, normal_approx values, probability of a..b; normal mean, sd, peak density, probability, z-scores.",
            DistributionArgs,
            r#"{"kind":"normal","mu":0,"sigma":1,"a":-1,"b":1,"id":"dist"}"#,
            distribution
        ),
    ]
}

fn scatter_fit(s: &mut Session, a: ScatterFitArgs) -> Result<Outcome> {
    let c = a.common();
    let base = want_id(s, &c, "fit")?;
    let kind = a.fit.unwrap_or(FitKind::Linear);
    let vars = crate::scene::var_names(s.scene());
    let ex: Vec<[String; 2]> = a.points.iter().map(|p| Ok([p[0].to_expr(&vars)?, p[1].to_expr(&vars)?])).collect::<Result<_>>()?;
    if ex.iter().flatten().any(|e| as_num(e).is_none()) {
        return scatter_fit_live(s, &a, ex, base, c);
    }
    let pts: Vec<[f64; 2]> = ex.iter().map(|p| [as_num(&p[0]).unwrap_or(f64::NAN), as_num(&p[1]).unwrap_or(f64::NAN)]).collect();
    if pts.len() < 2 || pts.iter().any(|p| !p[0].is_finite() || !p[1].is_finite()) {
        return Err("give at least 2 finite points".into());
    }
    let m = pts.len() as f64;
    let dec = a.decimals.unwrap_or(2) as usize;
    // ---- the fit
    let (slope, intercept, r, r2_lin) = linear_fit(&pts)?;
    let (coeffs, f): (Vec<f64>, Box<dyn Fn(f64) -> f64>) = match kind {
        FitKind::Linear => (vec![slope, intercept], Box::new(move |x| slope * x + intercept)),
        FitKind::Quadratic => {
            let [qa, qb, qc] = quadratic_fit(&pts)?;
            (vec![qa, qb, qc], Box::new(move |x| (qa * x + qb) * x + qc))
        }
        FitKind::Exponential => {
            if pts.iter().any(|p| p[1] <= 0.0) {
                return Err("an exponential fit needs every y above 0".into());
            }
            let ly: Vec<[f64; 2]> = pts.iter().map(|p| [p[0], p[1].ln()]).collect();
            let (b, lna, _, _) = linear_fit(&ly)?;
            let ea = lna.exp();
            (vec![ea, b], Box::new(move |x| ea * (b * x).exp()))
        }
    };
    let res: Vec<f64> = pts.iter().map(|p| p[1] - f(p[0])).collect();
    let sse: f64 = res.iter().map(|e| e * e).sum();
    let ybar = pts.iter().map(|p| p[1]).sum::<f64>() / m;
    let sst: f64 = pts.iter().map(|p| (p[1] - ybar).powi(2)).sum();
    let r2 = if kind == FitKind::Linear { r2_lin } else if sst < 1e-12 { 1.0 } else { 1.0 - sse / sst };
    let label = match kind {
        FitKind::Linear => {
            let rs = if r.is_nan() { "r undefined".to_string() } else { format!("r = {r:.dec$}") };
            format!("y = {slope:.dec$}x {} {:.dec$}   {rs}   r\u{b2} = {r2:.dec$}", if intercept < 0.0 { "-" } else { "+" }, intercept.abs(), dec = dec)
        }
        FitKind::Quadratic => format!("y = {:.dec$}x\u{b2} {} x {}   R\u{b2} = {r2:.dec$}", coeffs[0], signed(coeffs[1], dec), signed(coeffs[2], dec), dec = dec),
        FitKind::Exponential => format!("y = {:.dec$} e^({:.dec$}x)   R\u{b2} = {r2:.dec$}", coeffs[0], coeffs[1], dec = dec),
    };

    // ---- scales
    let ext = |i: usize| pts.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| (a.min(p[i]), b.max(p[i])));
    let ((xmn, xmx), (ymn, ymx)) = (ext(0), ext(1));
    let curve_n = 80usize;
    let xs: Vec<f64> = (0..=curve_n).map(|i| xmn + (xmx - xmn) * i as f64 / curve_n as f64).collect();
    let fy: Vec<f64> = if kind == FitKind::Linear { vec![f(xmn), f(xmx)] } else { xs.iter().map(|x| f(*x)).collect() };
    let (ylo0, yhi0) = fy.iter().fold((ymn, ymx), |(a, b), v| (a.min(*v), b.max(*v)));
    let scale = |lo: f64, hi: f64, user: Option<[f64; 2]>| -> Result<(f64, f64, f64)> {
        if let Some([l, h]) = user {
            if !(l.is_finite() && h.is_finite() && l < h) {
                return Err("x_range / y_range must be [min, max] with min < max".into());
            }
            return Ok((l, h, nice(l, h, 5.0).2));
        }
        let pad = (hi - lo).max(1e-9) * 0.07;
        Ok(nice(lo - pad, hi + pad, 5.0))
    };
    let (xlo, xhi, xstep) = scale(xmn, xmx, a.x_range)?;
    let (ylo, yhi, ystep) = scale(ylo0, yhi0, a.y_range)?;
    let ytk = ticks(ylo, yhi, ystep);
    let show_label = a.show_label.unwrap_or(true);
    let at = a.at.unwrap_or([90.0, 30.0, 1100.0, 660.0]);
    let l = layout(s, &Frame { at, title: &a.title, x_label: &a.x_label, row: show_label || a.y_label.is_some(), extra_bottom: 0.0, ytick_chars: ytk.iter().map(|v| fmt_tick(*v).len()).max().unwrap_or(1) })?;
    let (kx, ky) = (l.pw / (xhi - xlo), l.ph / (yhi - ylo));
    let (px, py) = (|x: f64| (x - xlo) * kx, |y: f64| (y - ylo) * ky);
    let look = style_json(&a.style);
    let t = l.t;
    let want_res = a.residuals.unwrap_or(true);

    s.batch("scatter_fit", |s| {
        let mut p = open_plot(s, "scatter_fit", &base, look.clone(), &l)?;
        let xt: Vec<(f64, String)> = ticks(xlo, xhi, xstep).iter().map(|x| (px(*x), fmt_tick(*x))).collect();
        draw_axes(s, &mut p, &l, ylo, yhi, ystep, &xt)?;
        if want_res {
            for (i, q) in pts.iter().enumerate() {
                let (ya, yb) = (py(q[1]), py(f(q[0])));
                if (ya - yb).abs() > 0.5 {
                    p.seg(s, format!("{base}_res{i}"), [px(q[0]), ya], [px(q[0]), yb], "c", 2.5, 0.85, true)?;
                }
            }
        }
        let line: Vec<[f64; 2]> = if kind == FitKind::Linear { vec![[px(xmn), py(f(xmn))], [px(xmx), py(f(xmx))]] } else { xs.iter().map(|x| [px(*x), py(f(*x))]).collect() };
        p.path(s, format!("{base}_fit"), &line, "b", 4.0)?;
        for (i, q) in pts.iter().enumerate() {
            p.dot(s, format!("{base}_pt{i}"), [px(q[0]), py(q[1])], t * 0.32, "a")?;
        }
        if show_label {
            p.canvas_text(s, format!("{base}_label"), &label, [l.px0 + l.pw, l.row_y], t, "right", "primary")?;
        }
        titles(s, &mut p, &l, at, &a.title, &a.x_label, &a.y_label)?;
        let data = json!({
            "fit": format!("{kind:?}").to_lowercase(), "n": pts.len(), "slope": slope, "intercept": intercept, "r": r, "r2": r2,
            "coefficients": coeffs, "residuals": res, "sum_residuals": res.iter().sum::<f64>(), "sse": sse, "label": label,
            "x_range": [xlo, xhi], "y_range": [ylo, yhi],
        });
        let data = if kind == FitKind::Linear { data } else { let mut d = data; d["slope"] = Value::Null; d["intercept"] = Value::Null; d["r"] = Value::Null; d };
        finish(s, p, &c, &base, data, "scatter fit")
    })
}

/// Live linear fit: points are expressions, so the fit line and the label are expressions over the same variables
/// (slope = Sxy / Sxx, intercept = (sum y - slope * sum x) / n, r = Sxy / sqrt(Sxx * Syy)).
fn scatter_fit_live(s: &mut Session, a: &ScatterFitArgs, ex: Vec<[String; 2]>, base: String, c: Common) -> Result<Outcome> {
    if a.fit.is_some_and(|k| k != FitKind::Linear) {
        return Err("variable-driven points support the linear fit only".into());
    }
    if ex.len() < 2 {
        return Err("give at least 2 points".into());
    }
    let p0: Vec<[f64; 2]> = ex.iter().map(|p| Ok([eval_at_start(s.scene(), &p[0])?, eval_at_start(s.scene(), &p[1])?])).collect::<Result<_>>()?;
    if p0.iter().flatten().any(|v| !v.is_finite()) {
        return Err("points must be finite at the variables' starting values".into());
    }
    let (slope0, icpt0, r0, _) = linear_fit(&p0)?;
    let dec = a.decimals.unwrap_or(2) as usize;
    let m = ex.len() as f64;
    let sum = |f: &dyn Fn(&[String; 2]) -> String| ex.iter().map(|p| format!("({})", f(p))).collect::<Vec<_>>().join("+");
    let (sx, sy) = (sum(&|p| p[0].clone()), sum(&|p| p[1].clone()));
    let sxx = format!("({})-({sx})*({sx})/{}", sum(&|p| format!("({})*({})", p[0], p[0])), n(m));
    let syy = format!("({})-({sy})*({sy})/{}", sum(&|p| format!("({})*({})", p[1], p[1])), n(m));
    let sxy = format!("({})-({sx})*({sy})/{}", sum(&|p| format!("({})*({})", p[0], p[1])), n(m));
    let slope_e = format!("({sxy})/({sxx})");
    let icpt_e = format!("(({sy})-({slope_e})*({sx}))/{}", n(m));
    let r_e = format!("({sxy})/sqrt(({sxx})*({syy}))");
    let r2_e = format!("(({sxy})*({sxy}))/(({sxx})*({syy}))");

    let ext = |i: usize| p0.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| (a.min(p[i]), b.max(p[i])));
    let ((xmn, xmx), (ymn, ymx)) = (ext(0), ext(1));
    let (fa, fb) = (slope0 * xmn + icpt0, slope0 * xmx + icpt0);
    let scale = |lo: f64, hi: f64, user: Option<[f64; 2]>| -> Result<(f64, f64, f64)> {
        if let Some([l, h]) = user {
            if !(l.is_finite() && h.is_finite() && l < h) {
                return Err("x_range / y_range must be [min, max] with min < max".into());
            }
            return Ok((l, h, nice(l, h, 5.0).2));
        }
        let pad = (hi - lo).max(1e-9) * 0.07;
        Ok(nice(lo - pad, hi + pad, 5.0))
    };
    let (xlo, xhi, xstep) = scale(xmn, xmx, a.x_range)?;
    let (ylo, yhi, ystep) = scale(ymn.min(fa).min(fb), ymx.max(fa).max(fb), a.y_range)?;
    let ytk = ticks(ylo, yhi, ystep);
    let show_label = a.show_label.unwrap_or(true);
    let at = a.at.unwrap_or([90.0, 30.0, 1100.0, 660.0]);
    let l = layout(s, &Frame { at, title: &a.title, x_label: &a.x_label, row: show_label || a.y_label.is_some(), extra_bottom: 0.0, ytick_chars: ytk.iter().map(|v| fmt_tick(*v).len()).max().unwrap_or(1) })?;
    let (kx, ky) = (l.pw / (xhi - xlo), l.ph / (yhi - ylo));
    let look = style_json(&a.style);
    let t = l.t;
    let px_e = |e: &str| affine(e, "0", kx, 0.0, -kx * xlo);
    let py_e = |e: &str| affine(e, "0", ky, 0.0, -ky * ylo);
    let pj_e = |p: &[String; 2]| json!([cj(&p[0]), cj(&p[1])]);
    // the label: slope and intercept as separate numbers so any sign reads correctly while the points move
    let template = {
        let rs = if r0.is_nan() { "r undefined".to_string() } else { format!("r = {{{r_e}:.{dec}f}}") };
        format!("slope = {{{slope_e}:.{dec}f}}   intercept = {{{icpt_e}:.{dec}f}}   {rs}   r\u{b2} = {{{r2_e}:.{dec}f}}")
    };

    s.batch("scatter_fit", |s| {
        let mut p = open_plot(s, "scatter_fit", &base, look.clone(), &l)?;
        let xt: Vec<(f64, String)> = ticks(xlo, xhi, xstep).iter().map(|x| ((x - xlo) * kx, fmt_tick(*x))).collect();
        draw_axes(s, &mut p, &l, ylo, yhi, ystep, &xt)?;
        let fit_y = |x: f64| py_e(&format!("({slope_e})*({})+({icpt_e})", n(x)));
        let seg = json!({"from": pj_e(&[n((xmn - xlo) * kx), fit_y(xmn)]), "to": pj_e(&[n((xmx - xlo) * kx), fit_y(xmx)]), "space": p.frame, "style": {"color": "b", "width": 4.0}});
        p.acc.make(s, "shape_segment", format!("{base}_fit"), seg)?;
        for (i, q) in ex.iter().enumerate() {
            let mut st = Map::new();
            st.insert("preset".into(), p.look.get("preset").cloned().unwrap_or(json!("soft")));
            st.insert("color".into(), p.look.get("color").cloned().unwrap_or(json!("a")));
            let args = json!({"at": pj_e(&[px_e(&q[0]), py_e(&q[1])]), "space": p.frame, "radius": t * 0.32, "style": st});
            p.acc.make(s, "shape_point", format!("{base}_pt{i}"), args)?;
        }
        if show_label {
            let args = json!({"template": template, "at": [r6(l.px0 + l.pw), r6(l.row_y)], "size": t, "align": "right", "style": {"color": "primary"}});
            p.acc.make(s, "text_value", format!("{base}_label"), args)?;
        }
        titles(s, &mut p, &l, at, &a.title, &a.x_label, &a.y_label)?;
        p.acc.out.warnings.push("variable-driven points: residual segments are omitted and the fit line spans the starting x range".into());
        let data = json!({"fit": "linear", "live": true, "n": ex.len(), "slope": slope0, "intercept": icpt0, "r": r0, "slope_expr": slope_e, "intercept_expr": icpt_e, "r_expr": r_e,
            "label_template": template, "x_range": [xlo, xhi], "y_range": [ylo, yhi]});
        finish(s, p, &c, &base, data, "scatter fit")
    })
}

// ---------------------------------------------------------------- distribution

fn distribution(s: &mut Session, a: DistributionArgs) -> Result<Outcome> {
    let c = a.common();
    let base = want_id(s, &c, "dist")?;
    let dec = a.decimals.unwrap_or(3) as usize;
    let at = a.at.unwrap_or([90.0, 30.0, 1100.0, 660.0]);
    let look = style_json(&a.style);
    match a.kind {
        DistKind::Binomial => {
            let (nn, pp) = (a.n.ok_or("binomial needs `n` and `p`")?, a.p.ok_or("binomial needs `n` and `p`")?);
            if !(1..=60).contains(&nn) || !(0.0..=1.0).contains(&pp) {
                return Err("binomial needs n from 1 to 60 and p between 0 and 1".into());
            }
            let pmf = binomial_pmf(nn, pp);
            let (mean, sd) = (f64::from(nn) * pp, (f64::from(nn) * pp * (1.0 - pp)).sqrt());
            let approx: Vec<f64> = (0..=nn).map(|k| if sd > 1e-9 { pdf(mean, sd, f64::from(k)) } else { 0.0 }).collect();
            let mut cdf = vec![];
            let mut acc = 0.0;
            for v in &pmf {
                acc += v;
                cdf.push(acc);
            }
            let range = match (a.a, a.b) {
                (None, None) => None,
                (lo, hi) => {
                    let (lo, hi) = (lo.unwrap_or(0.0).ceil().max(0.0), hi.unwrap_or(f64::from(nn)).floor().min(f64::from(nn)));
                    if lo > hi {
                        return Err("a must not exceed b (k runs from a to b inclusive)".into());
                    }
                    Some((lo as usize, hi as usize))
                }
            };
            let prob = range.map(|(lo, hi)| pmf[lo..=hi].iter().sum::<f64>());
            let overlay = a.overlay.unwrap_or(true) && sd > 1e-9;
            let ymax = pmf.iter().cloned().fold(0.0, f64::max).max(if overlay { approx.iter().cloned().fold(0.0, f64::max) } else { 0.0 });
            let (ylo, yhi, ystep) = nice(0.0, ymax * 1.05, 5.0);
            let value_labels = a.value_labels.unwrap_or(nn <= 12);
            let ytk = ticks(ylo, yhi, ystep);
            let row = prob.is_some() || a.y_label.is_some();
            let l = layout(s, &Frame { at, title: &a.title, x_label: &a.x_label, row, extra_bottom: 0.0, ytick_chars: ytk.iter().map(|v| fmt_tick(*v).len()).max().unwrap_or(1) })?;
            let (slot, ky) = (l.pw / f64::from(nn + 1), l.ph / yhi);
            let bar_dec = if a.decimals.is_none() && slot < l.t * 0.62 * 6.0 { 2 } else { dec };
            let every = ((f64::from(nn + 1) * l.t * 1.3) / l.pw).ceil().max(1.0) as usize;
            s.batch("distribution", |s| {
                let mut p = open_plot(s, "distribution", &base, look.clone(), &l)?;
                let xt: Vec<(f64, String)> = (0..=nn as usize).filter(|k| k % every == 0).map(|k| ((k as f64 + 0.5) * slot, k.to_string())).collect();
                draw_axes(s, &mut p, &l, ylo, yhi, ystep, &xt)?;
                for (k, v) in pmf.iter().enumerate() {
                    let (cx, h) = ((k as f64 + 0.5) * slot, v * ky);
                    let hit = range.is_some_and(|(lo, hi)| k >= lo && k <= hi);
                    let (xa, xb) = (cx - slot * 0.4, cx + slot * 0.4);
                    if h > 0.5 {
                        p.poly(s, format!("{base}_bar{k}"), &[[xa, 0.0], [xb, 0.0], [xb, h], [xa, h]], if hit { "d" } else { "a" }, 0.88)?;
                    }
                    if value_labels && *v >= 0.005 {
                        // clear of the curve: lift the label above the curve's highest point under the label's full width
                        let txt = format!("{v:.bar_dec$}");
                        let half_w = txt.chars().count() as f64 * l.t * 0.3 + 3.0;
                        let top = if overlay {
                            (0..=8).map(|j| cx - half_w + 2.0 * half_w * f64::from(j) / 8.0).map(|x| (pdf(mean, sd, x / slot - 0.5) * ky).min(l.ph)).fold(h, f64::max)
                        } else {
                            h
                        };
                        p.text(s, format!("{base}_val{k}"), &txt, [cx, top + 12.0 + if overlay { l.t * 0.5 } else { 0.0 }], l.t, "center", "primary")?;
                    }
                }
                if overlay {
                    let steps = 100usize;
                    let xr0 = -0.5;
                    let xr1 = f64::from(nn) + 0.5;
                    let curve: Vec<[f64; 2]> = (0..=steps)
                        .map(|i| {
                            let x = xr0 + (xr1 - xr0) * i as f64 / steps as f64;
                            [(x + 0.5) * slot, (pdf(mean, sd, x) * ky).min(l.ph)]
                        })
                        .collect();
                    p.path(s, format!("{base}_curve"), &curve, "c", 4.0)?;
                }
                if let (Some((lo, hi)), Some(pr)) = (range, prob) {
                    p.canvas_text(s, format!("{base}_prob"), &format!("P({lo} \u{2264} X \u{2264} {hi}) = {pr:.dec$}"), [l.px0 + l.pw, l.row_y], l.t, "right", "primary")?;
                }
                titles(s, &mut p, &l, at, &a.title, &a.x_label, &a.y_label)?;
                let data = json!({"kind": "binomial", "n": nn, "p": pp, "mean": mean, "sd": sd, "pmf": pmf, "cdf": cdf, "normal_approx": approx,
                    "probability": prob, "highlighted_k": range.map(|(lo, hi)| json!([lo, hi])), "bar_px_per_unit": ky, "y_range": [ylo, yhi]});
                finish(s, p, &c, &base, data, "binomial distribution")
            })
        }
        DistKind::Normal => {
            let (mu, sigma) = (a.mu.unwrap_or(0.0), a.sigma.unwrap_or(1.0));
            if !(sigma > 0.0 && sigma.is_finite() && mu.is_finite()) {
                return Err("sigma must be above 0".into());
            }
            let shade = a.a.is_some() || a.b.is_some();
            let (lo_e, hi_e) = (a.a.unwrap_or(f64::NEG_INFINITY), a.b.unwrap_or(f64::INFINITY));
            if lo_e >= hi_e {
                return Err("a must be below b".into());
            }
            let prob = normal_prob(mu, sigma, lo_e, hi_e);
            let markers = a.sigma_markers.unwrap_or(true);
            let (xlo, xhi) = (mu - 4.0 * sigma, mu + 4.0 * sigma);
            let peak = pdf(mu, sigma, mu);
            let (ylo, yhi, ystep) = nice(0.0, peak * 1.08, 5.0);
            let ytk = ticks(ylo, yhi, ystep);
            let row = shade || a.y_label.is_some();
            let l = layout(s, &Frame { at, title: &a.title, x_label: &a.x_label, row, extra_bottom: if markers { l_extra(s) } else { 0.0 }, ytick_chars: ytk.iter().map(|v| fmt_tick(*v).len()).max().unwrap_or(1) })?;
            let (kx, ky) = (l.pw / (xhi - xlo), l.ph / yhi);
            let (px, py) = (|x: f64| (x - xlo) * kx, |y: f64| y * ky);
            let t = l.t;
            s.batch("distribution", |s| {
                let mut p = open_plot(s, "distribution", &base, look.clone(), &l)?;
                let xt: Vec<(f64, String)> = (-3..=3).map(|j| (px(mu + f64::from(j) * sigma), fmt_tick((mu + f64::from(j) * sigma) * 100.0 / 100.0))).collect();
                draw_axes(s, &mut p, &l, ylo, yhi, ystep, &xt)?;
                if markers {
                    for j in -3..=3i32 {
                        let name = match j { 0 => "\u{3bc}".to_string(), j if j > 0 => format!("+{j}\u{3c3}"), j => format!("\u{2212}{}\u{3c3}", -j) };
                        p.text(s, format!("{base}_sigtxt{}", j + 3), &name, [px(mu + f64::from(j) * sigma), -(6.0 + t * 2.05)], t, "center", "muted")?;
                    }
                }
                if shade {
                    let (xa, xb) = (lo_e.max(xlo), hi_e.min(xhi));
                    if xa < xb {
                        let steps = 80usize;
                        let mut pts = vec![[px(xa), 0.0]];
                        pts.extend((0..=steps).map(|i| {
                            let x = xa + (xb - xa) * i as f64 / steps as f64;
                            [px(x), py(pdf(mu, sigma, x))]
                        }));
                        pts.push([px(xb), 0.0]);
                        p.poly(s, format!("{base}_shade"), &pts, "d", 0.55)?;
                    }
                }
                if markers {
                    for j in -3..=3i32 {
                        let x = mu + f64::from(j) * sigma;
                        let id = match j { 0 => format!("{base}_mu"), j if j > 0 => format!("{base}_sigp{j}"), j => format!("{base}_sigm{}", -j) };
                        p.seg(s, id, [px(x), 0.0], [px(x), py(pdf(mu, sigma, x))], "muted", 2.0, 0.8, true)?;
                    }
                }
                let steps = 160usize;
                let curve: Vec<[f64; 2]> = (0..=steps)
                    .map(|i| {
                        let x = xlo + (xhi - xlo) * i as f64 / steps as f64;
                        [px(x), py(pdf(mu, sigma, x))]
                    })
                    .collect();
                p.path(s, format!("{base}_curve"), &curve, "a", 4.5)?;
                if shade {
                    let end = |v: f64| fmt_tick(r6(v));
                    let txt = match (a.a.is_some(), a.b.is_some()) {
                        (true, true) => format!("P({} < X < {}) = {prob:.dec$}", end(lo_e), end(hi_e), dec = dec.max(3)),
                        (true, false) => format!("P(X > {}) = {prob:.dec$}", end(lo_e), dec = dec.max(3)),
                        _ => format!("P(X < {}) = {prob:.dec$}", end(hi_e), dec = dec.max(3)),
                    };
                    p.canvas_text(s, format!("{base}_prob"), &txt, [l.px0 + l.pw, l.row_y], t, "right", "primary")?;
                }
                titles(s, &mut p, &l, at, &a.title, &a.x_label, &a.y_label)?;
                let z = |v: f64| if v.is_finite() { json!((v - mu) / sigma) } else { Value::Null };
                let data = json!({"kind": "normal", "mu": mu, "sigma": sigma, "peak_density": peak, "probability": if shade { json!(prob) } else { Value::Null },
                    "z_a": z(lo_e), "z_b": z(hi_e), "x_range": [xlo, xhi], "y_range": [ylo, yhi],
                    "within_1_2_3_sigma": [normal_prob(mu, sigma, mu - sigma, mu + sigma), normal_prob(mu, sigma, mu - 2.0 * sigma, mu + 2.0 * sigma), normal_prob(mu, sigma, mu - 3.0 * sigma, mu + 3.0 * sigma)]});
                finish(s, p, &c, &base, data, "normal distribution")
            })
        }
    }
}

/// Extra room under the x axis for the second row of tick labels (the sigma names).
fn l_extra(s: &Session) -> f64 {
    let sizes = prayog_core::audience::sizes(s.scene().get("audience").and_then(Value::as_str));
    f64::from(sizes.tick).max(f64::from(sizes.min_text)) * 1.2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_through_known_data() {
        // x = 1..5, y = 2,3,5,4,6: xbar 3, ybar 4; sxx = 4+1+0+1+4 = 10; sxy = (-2)(-2)+(-1)(-1)+0+(1)(0)+(2)(2) = 9;
        // syy = 4+1+1+0+4 = 10. slope 0.9, intercept 4 - 2.7 = 1.3, r = 9/sqrt(100) = 0.9, r2 = 0.81.
        let p = [[1., 2.], [2., 3.], [3., 5.], [4., 4.], [5., 6.]];
        let (m, b, r, r2) = linear_fit(&p).unwrap();
        assert!((m - 0.9).abs() < 1e-12 && (b - 1.3).abs() < 1e-12 && (r - 0.9).abs() < 1e-12 && (r2 - 0.81).abs() < 1e-12);
    }

    #[test]
    fn quadratic_recovers_parabola() {
        let p: Vec<[f64; 2]> = (-2..=3).map(|x| [f64::from(x), 2.0 * f64::from(x * x) - 3.0 * f64::from(x) + 1.0]).collect();
        let [a, b, c] = quadratic_fit(&p).unwrap();
        assert!((a - 2.0).abs() < 1e-9 && (b + 3.0).abs() < 1e-9 && (c - 1.0).abs() < 1e-9);
    }

    #[test]
    fn binomial_closed_form() {
        let v = binomial_pmf(4, 0.5);
        for (got, want) in v.iter().zip([1., 4., 6., 4., 1.]) {
            assert!((got - want / 16.0).abs() < 1e-12);
        }
        // C(10,3) = 120; 120 * 0.3^3 * 0.7^7 = 120 * 0.027 * 0.0823543 = 0.266827932
        assert!((binomial_pmf(10, 0.3)[3] - 0.266827932).abs() < 1e-9);
    }

    #[test]
    fn normal_one_sigma() {
        assert!((normal_prob(0.0, 1.0, -1.0, 1.0) - 0.6826894921).abs() < 1e-9);
        assert!((normal_prob(5.0, 2.0, 3.0, 7.0) - 0.6826894921).abs() < 1e-9);
        assert!((normal_prob(0.0, 1.0, f64::NEG_INFINITY, f64::INFINITY) - 1.0).abs() < 1e-12);
    }
}
