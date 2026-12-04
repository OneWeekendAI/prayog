//! Tier 2 linear-algebra primitives, built ONLY by calling tier-1 tools through the registry:
//! `grid_transform` (the plane's grid mapped by a 2x2 matrix, with a morph) and `ui_slider`.
use super::build::*;
use super::graph::{axes_range, cj};
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::{call_nested, ToolDef};
use crate::scene::{find_object, fresh_id};
use crate::session::Session;
use crate::tool;
use crate::types::{check_id, Coord, StyleArgs};
use prayog_core::expr::Expr;
use serde_json::{json, Map, Value};

shape_args!(
    GridTransformArgs {
        /// The axes (or invisible frame) to draw on.
        axes: String,
        /// [[a, b], [c, d]]: the image of (x, y) is (a x + b y, c x + d y). Entries are numbers or expressions over variables.
        matrix: [[Coord; 2]; 2],
        /// Grid extent N: lines at every integer from -N to N, each running from -N to N (default: the axes' largest bound, 1..=20).
        range: Option<u32>,
        /// Morph parameter: a number or an expression over variables (usually just `t`). The grid is drawn for I + t (A - I),
        /// so tweening the variable from 0 to 1 morphs the identity into the matrix. Default 1 (the matrix itself).
        t: Option<Coord>,
        /// Also draw the untransformed grid, faint (default true).
        show_original: Option<bool>,
        /// Arrows e1 and e2 from the origin to their images (default true).
        basis_vectors: Option<bool>,
        /// The image of the unit square, a filled parallelogram (default true).
        unit_square: Option<bool>,
        /// Draw the real eigenvector lines of the final matrix through the origin (default false). The eigenvalues are returned in `data`.
        eigen_lines: Option<bool>,
        /// Shade the unit square's image and show a live label "det = value" (the determinant of the drawn matrix, which follows `t` and
        /// variables; the sign is shown). A negative determinant (orientation flip) tints the square `warn` instead of `accent`.
        /// Draws the square even if `unit_square` is false. The determinant is returned in `data`. Default false.
        det_area: Option<bool>,
        /// Canvas position [x, y] of the det label (default: at the centre of the image of the unit square).
        det_at: Option<[f64; 2]>,
    }
);
shape_args!(
    UiSliderArgs {
        /// The variable (var_add) the knob follows.
        var: String,
        /// Value at the left end of the track.
        min: f64,
        /// Value at the right end.
        max: f64,
        /// Left end of the track on the canvas [x, y] (scene units, y down).
        at: [f64; 2],
        /// Track length in scene units.
        width: f64,
        /// Text before the value (default the variable name): "name = 0.50".
        name: Option<String>,
        /// Make it a real control in the interactive player: the viewer can drag it to override the variable (default false).
        interactive: Option<bool>,
        /// Interactive only: slider step (default (max - min) / 100).
        step: Option<f64>,
        /// Interactive only: beat id at which the player pauses to offer the slider (default: available any time in explore mode).
        beat: Option<String>,
    }
);

/// Args of `ui_quiz` (plain struct: it makes no canvas objects, so no shape fields).
#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UiQuizArgs {
    /// Wanted id (letters, digits, `_`); `quiz1`, `quiz2` ... when absent. An existing id is replaced.
    pub id: Option<String>,
    /// The question text.
    pub question: String,
    /// The answer choices (at least 2).
    pub choices: Vec<String>,
    /// Index (from 0) of the right choice.
    pub answer: usize,
    /// Scene time in seconds at which the player pauses to ask (0 to the scene duration).
    pub beat: f64,
    /// Shown once the viewer has answered.
    pub explain: Option<String>,
}

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!("grid_transform", "linear", 2, "The plane's grid mapped by a 2x2 matrix [[a,b],[c,d]] on axes: transformed grid lines (ids <id>_h<i>, <id>_v<i>, i = k + range), faint original grid (<id>_o_...), basis vectors e1, e2 to their images, and the unit square's image (a filled parallelogram). Matrix entries may be expressions over variables. With t (a variable) it draws I + t(A - I): tween that variable 0 to 1 to morph the grid. eigen_lines:true adds the real eigenvector lines (<id>_eig1, <id>_eig2) and returns the eigenvalues. Lines are clipped to visible axes.", GridTransformArgs, r#"{"axes":"ax1","matrix":[[1,1],[0,2]],"t":"t","eigen_lines":true,"id":"grid"}"#, grid_transform),
        tool!("ui_slider", "linear", 2, "A visible slider on the canvas (display only): a track, a knob that follows the variable linearly between min and max (<id>_track, <id>_knob), and a live label \"name = value\" (<id>_label). Sizes follow the scene audience. Tween the variable to move the knob. With `interactive: true` the interactive player (web ?player=URL) also shows a real slider that the viewer drags to override the variable (optional `step`, `beat` = pause there); the on-canvas knob follows it.", UiSliderArgs, r#"{"var":"t","min":0,"max":1,"at":[200,640],"width":360,"name":"t"}"#, ui_slider),
        tool!("ui_quiz", "linear", 2, "A multiple-choice question for the interactive player (web ?player=URL): at time `beat` (seconds) playback pauses, the question and choice buttons appear, the viewer's pick is marked right or wrong with the optional `explain` text, and Continue resumes. Display-only in video exports. Stored in the scene's `quiz` list; lint_scene reports an answer out of range, fewer than 2 choices or a beat outside the duration.", UiQuizArgs, r#"{"question":"Which falls first?","choices":["The heavy ball","The light ball","Both together"],"answer":2,"beat":4,"explain":"Without air, all objects fall at g."}"#, ui_quiz),
    ]
}

// ---------------------------------------------------------------- expression helpers

pub(crate) fn style_json(st: &Option<StyleArgs>) -> Map<String, Value> {
    match st.as_ref().map(serde_json::to_value) {
        Some(Ok(Value::Object(m))) => m.into_iter().filter(|(_, v)| !v.is_null()).collect(),
        _ => Map::new(),
    }
}

pub(crate) fn want_id(s: &Session, c: &Common, prefix: &str) -> Result<String> {
    match &c.id {
        Some(i) => {
            check_id(i)?;
            if find_object(s.scene(), i).is_some() {
                return Err(ToolError(format!("id `{i}` already exists (pick another, or object_delete it first)")));
            }
            Ok(i.clone())
        }
        None => Ok(fresh_id(s.scene(), prefix)),
    }
}

/// `c * v` for a coefficient `c` (number or expression text) and a name or number `v`.
fn times(c: &str, v: &str) -> String {
    match (as_num(c), as_num(v)) {
        (Some(x), Some(y)) => n(x * y),
        (Some(0.0), None) | (None, Some(0.0)) => "0".into(),
        (Some(1.0), None) => v.to_string(),
        (None, Some(1.0)) => c.to_string(),
        _ => format!("({c})*({v})"),
    }
}

fn plus(a: &str, b: &str) -> String {
    match (as_num(a), as_num(b)) {
        (Some(x), Some(y)) => n(x + y),
        (Some(0.0), None) => b.to_string(),
        (None, Some(0.0)) => a.to_string(),
        _ => format!("({a})+({b})"),
    }
}

/// Entry of I + t (A - I): `a` is the target entry, `id` the identity entry (0 or 1).
fn morph(a: &str, id: f64, t: &Option<String>) -> String {
    let Some(t) = t else { return a.to_string() };
    match (as_num(a), as_num(t)) {
        (Some(x), Some(tv)) => n(id + tv * (x - id)),
        _ => format!("({})+({t})*(({a})-({}))", n(id), n(id)),
    }
}

/// The 2x2 matrix as text entries `[[e00, e01], [e10, e11]]`.
type Mat = [[String; 2]; 2];

fn ident() -> Mat {
    [["1".into(), "0".into()], ["0".into(), "1".into()]]
}

/// A grid line as a parametric curve: `horizontal` is y = k (s runs along x), else x = k (s runs along y).
fn line_xy(m: &Mat, k: f64, horizontal: bool) -> (String, String) {
    let k = n(k);
    let row = |r: &[String; 2]| {
        if horizontal {
            plus(&times(&r[0], "s"), &times(&r[1], &k))
        } else {
            plus(&times(&r[0], &k), &times(&r[1], "s"))
        }
    };
    (row(&m[0]), row(&m[1]))
}

/// Numeric value of an expression at the scene's variables' starting values.
pub(crate) fn eval_at_start(scene: &Value, e: &str) -> Result<f64> {
    let vals: Vec<(String, f64)> = scene.get("trackers").and_then(Value::as_object).map(|m| m.iter().filter_map(|(k, v)| v.as_f64().map(|x| (k.clone(), x))).collect()).unwrap_or_default();
    let refs: Vec<(&str, f64)> = vals.iter().map(|(k, v)| (k.as_str(), *v)).collect();
    Expr::parse(e).map_err(ToolError)?.eval(&refs).map_err(ToolError)
}

/// Real eigenvalues (larger first) with a direction for each; empty when the eigenvalues are complex
/// or the matrix is a multiple of the identity.
fn eigen(a: f64, b: f64, c: f64, d: f64) -> Vec<(f64, [f64; 2])> {
    let (tr, det) = (a + d, a * d - b * c);
    let disc = tr * tr / 4.0 - det;
    if disc < -1e-12 {
        return vec![];
    }
    let r = disc.max(0.0).sqrt();
    let mut lams = vec![tr / 2.0 + r, tr / 2.0 - r];
    if r < 1e-12 {
        if b.abs() < 1e-12 && c.abs() < 1e-12 {
            return vec![]; // lambda * I: every line is an eigenline
        }
        lams.truncate(1);
    }
    lams.into_iter()
        .map(|l| {
            let v = if b.abs() > 1e-12 {
                [b, l - a]
            } else if c.abs() > 1e-12 {
                [l - d, c]
            } else if (l - a).abs() < 1e-12 {
                [1.0, 0.0]
            } else {
                [0.0, 1.0]
            };
            let len = v[0].hypot(v[1]);
            (l, [v[0] / len, v[1] / len])
        })
        .collect()
}

/// Collects what nested calls create, in order, so the parts can be grouped at the end.
pub(crate) struct Acc {
    pub caller: &'static str,
    pub out: Outcome,
    pub ids: Vec<String>,
}

impl Acc {
    pub fn new(caller: &'static str) -> Self {
        Acc { caller, out: Outcome::default(), ids: vec![] }
    }
    pub fn make(&mut self, s: &mut Session, tool: &str, id: String, mut args: Value) -> Result<()> {
        args["id"] = json!(id);
        let o = call_nested(s, self.caller, tool, args)?;
        self.out.warnings.extend(o.warnings);
        self.out.created.extend(o.created);
        self.ids.push(id);
        Ok(())
    }
}

fn grid_transform(s: &mut Session, a: GridTransformArgs) -> Result<Outcome> {
    let vs = crate::scene::var_names(s.scene());
    let mut m: Mat = ident();
    for (i, j) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
        m[i][j] = a.matrix[i][j].to_expr(&vs)?;
    }
    let t = match &a.t {
        Some(c) => Some(c.to_expr(&vs)?),
        None => None,
    };
    let (xr, yr) = (axes_range(s.scene(), &a.axes, "x_range")?, axes_range(s.scene(), &a.axes, "y_range")?);
    let big = xr[0].abs().max(xr[1].abs()).max(yr[0].abs()).max(yr[1].abs()).ceil() as u32;
    let r = a.range.unwrap_or(big.clamp(1, 20));
    if !(1..=20).contains(&r) {
        return Err(ToolError(format!("range {r} must be between 1 and 20")));
    }
    let eff: Mat = [[morph(&m[0][0], 1.0, &t), morph(&m[0][1], 0.0, &t)], [morph(&m[1][0], 0.0, &t), morph(&m[1][1], 1.0, &t)]];
    // final matrix, numerically (for eigen lines)
    let num = |e: &str| eval_at_start(s.scene(), e);
    let fin = [[num(&m[0][0])?, num(&m[0][1])?], [num(&m[1][0])?, num(&m[1][1])?]];

    let c = a.common();
    let base = want_id(s, &c, "gridt")?;
    let on = a.axes.clone();
    let mut st = style_json(&a.style);
    st.entry("color").or_insert(json!("a"));
    st.entry("width").or_insert(json!(2));
    let (show_orig, basis, square, eig) = (a.show_original != Some(false), a.basis_vectors != Some(false), a.unit_square != Some(false) || a.det_area == Some(true), a.eigen_lines == Some(true));
    let det_area = a.det_area == Some(true);
    let det_expr = plus(&times(&eff[0][0], &eff[1][1]), &neg(&times(&eff[0][1], &eff[1][0])));
    let det_final = if det_area { Some(fin[0][0] * fin[1][1] - fin[0][1] * fin[1][0]) } else { None };
    let rf = r as f64;
    s.batch("grid_transform", |s| {
        let mut acc = Acc::new("grid_transform");
        if show_orig {
            let id = ident();
            for i in 0..=2 * r {
                let k = i as f64 - rf;
                for (horizontal, tag) in [(true, "h"), (false, "v")] {
                    let (x, y) = line_xy(&id, k, horizontal);
                    acc.make(s, "graph_parametric", format!("{base}_o_{tag}{i}"), json!({"on": on, "x": x, "y": y, "s_range": [-rf, rf], "style": {"color": "muted", "width": 1, "opacity": 0.35}}))?;
                }
            }
        }
        for i in 0..=2 * r {
            let k = i as f64 - rf;
            for (horizontal, tag) in [(true, "h"), (false, "v")] {
                let (x, y) = line_xy(&eff, k, horizontal);
                let mut stl = st.clone();
                if i == r {
                    stl.insert("width".into(), json!(3.5));
                }
                acc.make(s, "graph_parametric", format!("{base}_{tag}{i}"), json!({"on": on, "x": x, "y": y, "s_range": [-rf, rf], "style": stl}))?;
            }
        }
        if square {
            let sq_col = if det_final.is_some_and(|d| d < -1e-12) { "warn" } else { "accent" };
            let p = |x: &str, y: &str| -> Value {
                let (px, py) = (plus(&times(&eff[0][0], x), &times(&eff[0][1], y)), plus(&times(&eff[1][0], x), &times(&eff[1][1], y)));
                json!([cj(&px), cj(&py)])
            };
            acc.make(s, "shape_polygon", format!("{base}_square"), json!({"points": [p("0", "0"), p("1", "0"), p("1", "1"), p("0", "1")], "space": on, "style": {"color": sq_col, "fill": sq_col, "fill_opacity": if det_area { 0.4 } else { 0.3 }, "width": 2}}))?;
            if det_area {
                let sz = f64::from(prayog_core::audience::sizes(s.scene().get("audience").and_then(Value::as_str)).value);
                let rect = find_object(s.scene(), &on).and_then(|o| o.get("rect")).and_then(Value::as_array).map(|r| r.iter().filter_map(Value::as_f64).collect::<Vec<_>>());
                let at = match (a.det_at, rect) {
                    (Some([x, y]), _) => json!({"at": [x, y]}),
                    // default: just above the axes box (grid lines never reach it), else at the centre of the image
                    (None, Some(r)) if r.len() == 4 && r[1] >= sz + 12.0 => json!({"at": [r[0], r[1] - 12.0], "align": "left"}),
                    _ => json!({"at": [cj(&times("0.5", &plus(&eff[0][0], &eff[0][1]))), cj(&times("0.5", &plus(&eff[1][0], &eff[1][1])))], "space": on}),
                };
                let mut targs = json!({"template": format!("det = {{{det_expr}:.2f}}"), "align": "center", "style": {"color": sq_col}});
                if let Some(m) = targs.as_object_mut() {
                    m.extend(at.as_object().cloned().unwrap_or_default());
                }
                acc.make(s, "text_value", format!("{base}_det"), targs)?;
            }
        }
        if eig {
            let es = eigen(fin[0][0], fin[0][1], fin[1][0], fin[1][1]);
            if es.is_empty() {
                acc.out.warnings.push("no real eigen lines: the eigenvalues are complex (or the matrix is a multiple of the identity), so none were drawn".into());
            }
            let len = 3.0 * rf;
            for (i, (_, v)) in es.iter().enumerate() {
                acc.make(s, "graph_parametric", format!("{base}_eig{}", i + 1), json!({"on": on, "x": format!("{}*s", n(v[0])), "y": format!("{}*s", n(v[1])), "s_range": [-len, len], "style": {"color": "warn", "width": 2.5, "dash": "dashed"}}))?;
            }
            let vals: Vec<f64> = es.iter().map(|e| (e.0 * 1e9).round() / 1e9).collect();
            let dirs: Vec<Value> = es.iter().map(|e| json!([(e.1[0] * 1e9).round() / 1e9, (e.1[1] * 1e9).round() / 1e9])).collect();
            acc.out.data = json!({"eigenvalues": vals, "eigenvectors": dirs});
        }
        if let Some(dv) = det_final {
            if !acc.out.data.is_object() {
                acc.out.data = json!({});
            }
            acc.out.data["det"] = json!((dv * 1e9).round() / 1e9);
            acc.out.data["orientation"] = json!(if dv < -1e-12 { "flipped" } else if dv.abs() <= 1e-12 { "collapsed" } else { "preserved" });
        }
        if basis {
            let e1 = [cj(&eff[0][0]), cj(&eff[1][0])];
            let e2 = [cj(&eff[0][1]), cj(&eff[1][1])];
            acc.make(s, "shape_arrow", format!("{base}_e1"), json!({"from": [0, 0], "to": e1, "space": on, "style": {"color": "good", "width": 4}}))?;
            acc.make(s, "shape_arrow", format!("{base}_e2"), json!({"from": [0, 0], "to": e2, "space": on, "style": {"color": "bad", "width": 4}}))?;
        }
        let mut g = json!({"ids": acc.ids});
        if let Some(l) = &c.label {
            g["label"] = json!(l);
        }
        if let Some(gr) = &c.group {
            g["group"] = json!(gr);
        }
        if let Some(rv) = c.reveal {
            g["reveal"] = json!(rv);
        }
        g["id"] = json!(base);
        let o = call_nested(s, "grid_transform", "group_create", g)?;
        acc.out.created.extend(o.created);
        let ms = format!("[[{}, {}], [{}, {}]]", m[0][0], m[0][1], m[1][0], m[1][1]);
        acc.out.summary = format!("grid transformed by {ms}{} as group `{base}`", t.as_ref().map(|t| format!(" (morph t = {t})")).unwrap_or_default());
        Ok(acc.out)
    })
}

fn ui_slider(s: &mut Session, a: UiSliderArgs) -> Result<Outcome> {
    let vs = crate::scene::var_names(s.scene());
    if !vs.contains(&a.var) {
        return Err(ToolError(format!("`{}` is not a variable (known: {}); add it with var_add", a.var, if vs.is_empty() { "none yet".into() } else { vs.join(", ") })));
    }
    if !(a.min.is_finite() && a.max.is_finite() && a.min < a.max) {
        return Err("min must be less than max".into());
    }
    if !(a.width.is_finite() && a.width > 0.0) {
        return Err("width must be positive".into());
    }
    let sizes = prayog_core::audience::sizes(s.scene().get("audience").and_then(Value::as_str));
    let radius = f64::from((sizes.value * 0.4).round());
    let c = a.common();
    let base = want_id(s, &c, "slider")?;
    if a.step.is_some_and(|st| !(st.is_finite() && st > 0.0)) {
        return Err("step must be positive".into());
    }
    let [x0, y0] = a.at;
    let label = a.name.clone().unwrap_or_else(|| a.var.clone());
    let knob_x = format!("{}+({})*(({})-({}))", n(x0), n(a.width / (a.max - a.min)), a.var, n(a.min));
    let col = style_json(&a.style).get("color").cloned().unwrap_or(json!("accent"));
    s.batch("ui_slider", |s| {
        let mut acc = Acc::new("ui_slider");
        acc.make(s, "shape_segment", format!("{base}_track"), json!({"from": [x0, y0], "to": [x0 + a.width, y0], "style": {"color": "muted", "width": (radius / 3.0).max(3.0)}}))?;
        acc.make(s, "shape_point", format!("{base}_knob"), json!({"at": [knob_x, y0], "radius": radius, "style": {"color": col}}))?;
        acc.make(s, "text_value", format!("{base}_label"), json!({"template": format!("{label} = {{{}:.2f}}", a.var), "at": [x0, y0 - radius - 14.0], "align": "left", "style": {"color": "primary"}}))?;
        let mut g = json!({"ids": acc.ids, "id": base});
        if let Some(l) = &c.label {
            g["label"] = json!(l);
        }
        if let Some(gr) = &c.group {
            g["group"] = json!(gr);
        }
        if let Some(rv) = c.reveal {
            g["reveal"] = json!(rv);
        }
        let o = call_nested(s, "ui_slider", "group_create", g)?;
        acc.out.created.extend(o.created);
        if a.interactive == Some(true) {
            let mut entry = json!({"var": a.var, "min": a.min, "max": a.max, "label": label});
            if let Some(st) = a.step {
                entry["step"] = json!(st);
            }
            if let Some(b) = &a.beat {
                entry["beat"] = json!(b);
            }
            s.edit(|d| {
                let list = d.scene.as_object_mut().ok_or("scene is not an object")?.entry("interactive").or_insert_with(|| json!([]));
                let arr = list.as_array_mut().ok_or("interactive is not an array")?;
                arr.retain(|e| e.get("var").and_then(Value::as_str) != Some(a.var.as_str()));
                arr.push(entry);
                Ok(())
            })?;
        }
        acc.out.summary = format!("slider for `{}` from {} to {} as group `{base}`{}", a.var, n(a.min), n(a.max), if a.interactive == Some(true) { " (interactive in the player)" } else { "" });
        Ok(acc.out)
    })
}

fn ui_quiz(s: &mut Session, a: UiQuizArgs) -> Result<Outcome> {
    if a.choices.len() < 2 {
        return Err("a quiz needs at least 2 choices".into());
    }
    if a.answer >= a.choices.len() {
        return Err(ToolError(format!("answer {} is out of range: there are {} choices (0-based)", a.answer, a.choices.len())));
    }
    if !(a.beat.is_finite() && a.beat >= 0.0) {
        return Err("beat must be a time in seconds, 0 or more".into());
    }
    let existing: Vec<String> = s.scene().get("quiz").and_then(Value::as_array).map(|l| l.iter().filter_map(|e| e.get("id").and_then(Value::as_str).map(String::from)).collect()).unwrap_or_default();
    let id = match &a.id {
        Some(i) => {
            check_id(i)?;
            i.clone()
        }
        None => (1..).map(|k| format!("quiz{k}")).find(|c| !existing.contains(c)).unwrap_or_default(),
    };
    let mut entry = json!({"id": id, "question": a.question, "choices": a.choices, "answer": a.answer, "beat": a.beat});
    if let Some(x) = &a.explain {
        entry["explain"] = json!(x);
    }
    s.edit(|d| {
        let list = d.scene.as_object_mut().ok_or("scene is not an object")?.entry("quiz").or_insert_with(|| json!([]));
        let arr = list.as_array_mut().ok_or("quiz is not an array")?;
        arr.retain(|e| e.get("id").and_then(Value::as_str) != Some(id.as_str()));
        arr.push(entry);
        Ok(())
    })?;
    Ok(Outcome::new(format!("quiz `{id}` at {} s ({} choices, answer {})", n(a.beat), a.choices.len(), a.answer)))
}
