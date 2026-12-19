//! Scene IR (serde) and validation.
use crate::expr::Expr;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

fn d_bg() -> String {
    "#0f1117".into()
}
fn d_true() -> bool {
    true
}
fn d_vp() -> Viewport {
    Viewport { w: 1280.0, h: 720.0 }
}

/// Upper bound on scene duration in seconds.
pub const MAX_DURATION: f64 = 600.0;
/// Allowed viewport aspect ratio (w/h) range.
pub const MIN_ASPECT: f32 = 0.1;
pub const MAX_ASPECT: f32 = 10.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Viewport {
    pub w: f32,
    pub h: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub version: String,
    #[serde(default)]
    pub title: String,
    pub duration: f64,
    #[serde(default = "d_bg")]
    pub background: String,
    #[serde(default = "d_vp")]
    pub viewport: Viewport,
    #[serde(default)]
    pub objects: Vec<Object>,
    #[serde(default)]
    pub timeline: Vec<Action>,
    #[serde(default)]
    pub trackers: BTreeMap<String, f64>,
    /// Who the lesson is for: primary | middle | secondary | higher | university (default secondary).
    /// Scales the default caption, tick-label and value-text sizes and the readable minimum.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audience: Option<String>,
    /// Custom theme colour roles (role name -> hex), set by `palette_set`; `\color{role}` in TeX reads
    /// these first and falls back to the default palette.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub palette: BTreeMap<String, String>,
    /// Stated visual facts (`check_geometry`): opaque to the core, re-run by `lint_scene` as `geometry_check` issues.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub checks: Vec<serde_json::Value>,
    /// Variables the interactive player lets the viewer drag (`player_interactive`). Older scenes lack it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub interactive: Vec<Interactive>,
    /// Multiple-choice questions the player asks by pausing at `beat` (`ui_quiz`). Older scenes lack it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub quiz: Vec<Quiz>,
    /// Voice-over: one entry per narrated caption (`narrate`, or a beat's `narration` text). Older scenes lack it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub narration: Vec<Narration>,
}

/// The spoken line of one caption beat.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Narration {
    /// Id of the caption text object this line belongs to.
    pub caption: String,
    /// Text to speak instead of the caption (absent = speak the caption, TeX turned into words).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Length in seconds of the synthesized audio (set by `narrate`); the beat is never shorter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<f64>,
}

/// One multiple-choice question: the player pauses at `beat`, shows the choices and marks the answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Quiz {
    pub id: String,
    pub question: String,
    pub choices: Vec<String>,
    /// Index into `choices` of the right answer.
    pub answer: usize,
    /// Scene time in seconds at which playback pauses for the question.
    pub beat: f64,
    /// Shown after the viewer answers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub explain: Option<String>,
}

/// One viewer-controlled variable: the player shows a slider that overrides the tracker's timeline value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Interactive {
    pub var: String,
    pub min: f64,
    pub max: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<f64>,
    /// Slider label (default: the variable name).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Beat id (tag) at which the player pauses to offer the slider; absent = available at any time in explore mode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beat: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Object {
    pub id: String,
    /// Friendly name shown in the UI; derived from the content when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub width: Option<f32>,
    /// Dash pattern `[on, off]` in px for any stroked item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dash: Option<[f32; 2]>,
    /// Opacity expression over trackers (0..1), multiplied into the object's own visibility.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<String>,
    /// Scene-space transform applied after the axes mapping.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transform: Option<Transform>,
    /// An intentional helper that is never shown itself (for example the source graph of a trace):
    /// lint does not report it as never revealed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub helper: Option<bool>,
    /// The object this one is positioned from (a label on a bar, a point or a vector): lesson_autofix
    /// never moves it away from that object.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchored_to: Option<String>,
    /// 2.5D effects (preset, border, gradient, shadow, extrude, corner radius, highlight). See `style`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<crate::style::StyleSpec>,
    #[serde(flatten)]
    pub kind: Kind,
}

/// A range end: a plain number, or an expression over trackers (re-evaluated every frame).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Bound {
    Num(f64),
    Expr(String),
}

impl Bound {
    /// Source text, as the expression engine reads it.
    pub fn src(&self) -> String {
        match self {
            Bound::Num(n) => format!("{n}"),
            Bound::Expr(s) => s.clone(),
        }
    }
    /// The number, when it is fixed (a number, or an expression with no variables).
    pub fn constant(&self) -> Option<f64> {
        match self {
            Bound::Num(n) => Some(*n),
            Bound::Expr(s) => Expr::parse(s).ok()?.eval(&[]).ok(),
        }
    }
}

impl From<f64> for Bound {
    fn from(n: f64) -> Bound {
        Bound::Num(n)
    }
}

/// Similarity transform in scene px; every field is an expression over trackers.
/// `origin` defaults to the centre of the object's bounding box.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Transform {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub translate: Option<[String; 2]>,
    /// radians, clockwise on screen (y is down)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotate: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<[String; 2]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Arrow {
    None,
    End,
    Both,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Kind {
    Axes {
        x_range: [f64; 3],
        y_range: [f64; 3],
        /// [x, y, w, h] in scene units (top-left origin, y down)
        rect: [f64; 4],
        /// `false` makes the axes an invisible coordinate frame (nothing is drawn).
        #[serde(default = "d_true")]
        show: bool,
        /// Font size of the tick labels (default from the scene audience).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tick_label_size: Option<f32>,
        /// `auto` (default) | `int` | `decimal` | `pi`: how tick labels are written. `auto` uses multiples of pi
        /// when the range is a multiple of pi/2.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tick_format: Option<String>,
        /// Draw the x axis line, its ticks and labels (default true).
        #[serde(default = "d_true")]
        show_x_axis: bool,
        /// Draw the y axis line, its ticks and labels (default true).
        #[serde(default = "d_true")]
        show_y_axis: bool,
        /// Clip graphs, parametric curves and graph areas drawn on these axes to the axes box (default true).
        #[serde(default = "d_true")]
        clip: bool,
    },
    Graph {
        on: String,
        expr: String,
        #[serde(default)]
        x_range: Option<[Bound; 2]>,
    },
    DerivativeGraph {
        on: String,
        of: String,
        #[serde(default)]
        x_range: Option<[Bound; 2]>,
    },
    Point {
        on: String,
        #[serde(default)]
        graph: Option<String>,
        x: String,
        #[serde(default)]
        y: Option<String>,
        #[serde(default)]
        radius: Option<f32>,
    },
    Tangent {
        on: String,
        graph: String,
        x: String,
        /// length in scene px
        length: f64,
    },
    Trace {
        on: String,
        graph: String,
        x_from: String,
        x_to: String,
    },
    Text {
        text: String,
        /// Pixel position (baseline); ignored when `on` and `at` are set.
        #[serde(default)]
        pos: [f64; 2],
        size: f32,
        #[serde(default)]
        align: Option<String>,
        /// Optional: place the text at math coordinates `at` of these axes instead of `pos`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<[String; 2]>,
        /// Optional semantic role; `"caption"` text is exported as WebVTT cues.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        role: Option<String>,
        /// Optional wrap width in scene units: longer text breaks into lines (line height 1.25 x size).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_width: Option<f32>,
    },
    /// Typeset TeX math (see `prayog-typeset`): one filled shape per glyph or rule.
    Math {
        tex: String,
        /// Pixel position of the baseline anchor (left, centre or right per `align`); ignored
        /// when `on` and `at` are set.
        #[serde(default)]
        pos: [f64; 2],
        /// Pixels per em.
        size: f32,
        #[serde(default)]
        align: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<[String; 2]>,
        /// Display style (big operators with limits, large fractions); false is inline style.
        #[serde(default = "d_true")]
        display: bool,
        /// Colour per `\id{label}` label or numeric node id; applies to the node and its descendants.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        node_colors: Option<std::collections::BTreeMap<String, String>>,
    },
    /// Polygon (or open polyline) through points whose coordinates are expressions over trackers.
    Polygon {
        on: String,
        points: Vec<[String; 2]>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fill: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fill_opacity: Option<f32>,
        #[serde(default = "d_true")]
        closed: bool,
        /// Clip to the axes box (graph_area sets this; default false for plain polygons).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        clip: bool,
    },
    Segment {
        on: String,
        from: [String; 2],
        to: [String; 2],
        #[serde(default, skip_serializing_if = "Option::is_none")]
        arrow: Option<Arrow>,
    },
    /// Shares transform, opacity and visibility with its children. Draws nothing itself.
    Group {
        children: Vec<String>,
    },
    /// Curve (x(s), y(s)) for s in `s_range`; x and y are expressions over `s` and trackers.
    Parametric {
        on: String,
        x: String,
        y: String,
        s_range: [Bound; 2],
        #[serde(default, skip_serializing_if = "Option::is_none")]
        arrow: Option<Arrow>,
    },
    /// Open or closed path through expression points; canvas px when `on` is absent.
    Polyline {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on: Option<String>,
        points: Vec<[String; 2]>,
        #[serde(default)]
        closed: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        arrow: Option<Arrow>,
    },
    /// A field of an expression in x and y on axes, drawn as one object: a slope field (short segments of slope
    /// `expr` = dy/dx, optional solution curve) or contour lines of `expr` (marching squares, optional gradient arrows).
    Field {
        on: String,
        /// `slope` | `contour`.
        mode: String,
        /// dy/dx (slope) or f (contour), an expression in x, y and trackers.
        expr: String,
        /// Contour levels (numbers); an implicit curve is one level.
        #[serde(default)]
        levels: Vec<f64>,
        /// Slope field: segments per axis (default 15). Contour: grid cells per axis (default 120).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        density: Option<u32>,
        /// Slope field: segment length in px (default from the grid spacing).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        length: Option<f64>,
        /// Slope field: draw the solution curve through this point (RK4).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        solution: Option<[f64; 2]>,
        /// Contour: draw arrows along the gradient of `expr` at these points.
        #[serde(default)]
        gradient_at: Vec<[f64; 2]>,
    },
    /// An imported SVG icon: self-contained path data (scenes render offline), centred at `pos`, its longest side `size` px.
    /// `color` (the object colour) fills `currentColor` paths; `stroke_color` overrides it for strokes.
    Icon {
        paths: Vec<IconPath>,
        /// `[x, y, w, h]` of the coordinate system `paths` are in.
        view_box: [f32; 4],
        /// Centre in scene px (expressions over trackers).
        pos: [String; 2],
        /// Length of the longest side in px (expression over trackers).
        size: String,
        /// Radians, counter-clockwise on screen like `transform.rotate`; about the icon centre.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rotate: Option<String>,
        /// Stroke colour for `currentColor` strokes (default: the object colour).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stroke_color: Option<String>,
        /// Multiplies every stroke width (default 1).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stroke_scale: Option<f32>,
        /// Multicolour icons: `true` keeps every path's own colour even under a `recolor`; `false` paints all paths with
        /// the object colour (flat). Absent = the colour only fills `currentColor` paths and `recolor` flattens.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        keep_colors: Option<bool>,
        /// Where it came from, e.g. `lucide:heart` or `file:rocket.svg` (metadata only).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source: Option<String>,
        /// Licence of the source (metadata only), e.g. `ISC`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        licence: Option<String>,
    },
    /// Right-angle marker at `at`; `dir1`/`dir2` are the directions (math coords) of the two arms.
    RightAngle {
        on: String,
        at: [String; 2],
        dir1: [String; 2],
        dir2: [String; 2],
        /// arm length in scene px
        size: f32,
    },
}

/// One path of an icon, in `view_box` units. Colours are `#rrggbb` or `currentColor`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IconPath {
    /// Absolute path data using only M L Q C Z.
    pub d: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke: Option<String>,
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub stroke_width: f32,
    /// `butt` | `round` | `square`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cap: Option<String>,
    /// `miter` | `round` | `bevel`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub join: Option<String>,
    #[serde(default = "d_one", skip_serializing_if = "is_one_f32")]
    pub opacity: f32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub evenodd: bool,
}

fn d_one() -> f32 {
    1.0
}
fn is_one_f32(v: &f32) -> bool {
    *v == 1.0
}
fn is_zero_f32(v: &f32) -> bool {
    *v == 0.0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ease {
    Linear,
    #[default]
    Smooth,
    /// Starts slow, cubic (`p^3`).
    In,
    /// Starts fast, ends slow, cubic (`1 - (1-p)^3`).
    Out,
}

impl Ease {
    pub fn apply(self, p: f64) -> f64 {
        let p = p.clamp(0.0, 1.0);
        match self {
            Ease::Linear => p,
            Ease::In => p * p * p,
            Ease::Out => 1.0 - (1.0 - p).powi(3),
            Ease::Smooth => {
                if p < 0.5 {
                    4.0 * p * p * p
                } else {
                    1.0 - (-2.0 * p + 2.0).powi(3) / 2.0
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Action {
    #[serde(flatten)]
    pub kind: ActionKind,
    pub start: f64,
    pub duration: f64,
    #[serde(default)]
    pub ease: Ease,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum ActionKind {
    /// `mode` (math targets): "auto" (default: glyph by glyph up to 6 shapes, else overlapping fading chunks of terms), "glyph" reveals shape by shape, "term" whole top-level terms, "fade" fades terms in one after another.
    Create {
        target: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mode: Option<String>,
    },
    FadeIn { target: String },
    FadeOut { target: String },
    Tween { tracker: String, from: f64, to: f64 },
    /// Interpolates the target's colour (sRGB) from `from` to `to`; held after the end.
    /// With `parts` (labels or node ids of a `math` target) only those nodes and their descendants change colour.
    Recolor {
        target: String,
        from: String,
        to: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        parts: Option<Vec<String>>,
        /// Recolour a style colour instead of the fill: `border`, `shadow` or `highlight`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        prop: Option<String>,
    },
    /// Animates one numeric style value of the target (or, for a group, of its children without their own style):
    /// `prop` is one of `style::NUM_PROPS` (`shadow.dy`, `extrude.depth`, `corner_radius`...). Held after the end;
    /// the latest started action per prop wins. Works on objects without a `style` (the missing parts take defaults).
    StyleTween { target: String, prop: String, from: f64, to: f64 },
    /// Equation morph of a `math` target: from its current TeX into `to_tex` (the object then shows that TeX, same placement)
    /// or into the TeX and placement of the math object `to`. Exactly one of the two. Matched shapes (see `morph`) travel
    /// (`path`: "line" default or "arc"), the rest fades; `map` forces matches (`\id` label or TeX of the source -> of the target).
    Morph {
        target: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to_tex: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        path: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        map: Option<std::collections::BTreeMap<String, String>>,
        /// Staged morph (default true): unmatched source shapes fade out first, matched ones then travel (arcs clear the whole
        /// expression), unmatched target shapes fade in last. `false` runs everything at once.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stage: Option<bool>,
    },
}

/// `#rgb` or `#rrggbb` to bytes.
pub fn parse_hex_color(s: &str) -> Option<[u8; 3]> {
    let h = s.trim().strip_prefix('#')?;
    let d: Option<Vec<u8>> = h.chars().map(|c| c.to_digit(16).map(|v| v as u8)).collect();
    let d = d?;
    match d.len() {
        3 => Some([d[0] * 17, d[1] * 17, d[2] * 17]),
        6 => Some([d[0] * 16 + d[1], d[2] * 16 + d[3], d[4] * 16 + d[5]]),
        _ => None,
    }
}

impl Scene {
    /// child id -> id of the group that contains it (first group wins if invalid scenes list several).
    pub fn group_parents(&self) -> std::collections::HashMap<String, String> {
        let mut m = std::collections::HashMap::new();
        for o in &self.objects {
            if let Kind::Group { children } = &o.kind {
                for c in children {
                    m.entry(c.clone()).or_insert_with(|| o.id.clone());
                }
            }
        }
        m
    }

    pub fn from_json(s: &str) -> Result<Scene, String> {
        serde_json::from_str(s).map_err(|e| format!("invalid scene JSON: {e}"))
    }

    pub fn object(&self, id: &str) -> Option<&Object> {
        self.objects.iter().find(|o| o.id == id)
    }

    /// Expression for a `graph` or `derivative_graph` object (var `x`).
    pub fn graph_expr(&self, id: &str) -> Result<Expr, String> {
        self.graph_expr_depth(id, 0)
    }

    fn graph_expr_depth(&self, id: &str, depth: u32) -> Result<Expr, String> {
        if depth > 16 {
            return Err(format!("derivative chain too deep at `{id}`"));
        }
        match self.object(id).map(|o| &o.kind) {
            Some(Kind::Graph { expr, .. }) => Expr::parse(expr).map_err(|e| format!("graph `{id}`: {e}")),
            Some(Kind::DerivativeGraph { of, .. }) => {
                Ok(self.graph_expr_depth(of, depth + 1)?.derivative("x"))
            }
            Some(_) => Err(format!("`{id}` is not a graph or derivative_graph")),
            None => Err(format!("unknown graph id `{id}`")),
        }
    }

    /// Readable errors; empty means valid.
    pub fn validate(&self) -> Vec<String> {
        let mut errs = Vec::new();
        if self.version != "0.1" {
            errs.push(format!("unsupported version `{}` (expected \"0.1\")", self.version));
        }
        if !self.duration.is_finite() || self.duration < 0.0 {
            errs.push("duration must be a finite number >= 0".into());
        } else if self.duration > MAX_DURATION {
            errs.push(format!("duration {} s exceeds the maximum of {MAX_DURATION} s", self.duration));
        }
        if !(self.viewport.w.is_finite() && self.viewport.h.is_finite() && self.viewport.w > 0.0 && self.viewport.h > 0.0) {
            errs.push("viewport w and h must be finite and > 0".into());
        } else {
            let a = self.viewport.w / self.viewport.h;
            if !(MIN_ASPECT..=MAX_ASPECT).contains(&a) {
                errs.push(format!("viewport aspect ratio w/h = {a} must be within [{MIN_ASPECT}, {MAX_ASPECT}]"));
            }
        }
        if let Some(a) = &self.audience {
            if !crate::audience::AUDIENCES.contains(&a.as_str()) {
                errs.push(format!("audience must be one of {}, got `{a}`", crate::audience::AUDIENCES.join(", ")));
            }
        }
        for n in &self.narration {
            if n.duration.is_some_and(|d| !(d.is_finite() && d >= 0.0)) {
                errs.push(format!("narration `{}`: duration must be a non-negative number", n.caption));
            }
        }
        for iv in &self.interactive {
            if !self.trackers.contains_key(&iv.var) {
                errs.push(format!("interactive: unknown tracker `{}`", iv.var));
            }
            if !(iv.min.is_finite() && iv.max.is_finite() && iv.min < iv.max) {
                errs.push(format!("interactive `{}`: min must be less than max", iv.var));
            }
            if iv.step.is_some_and(|st| !(st.is_finite() && st > 0.0)) {
                errs.push(format!("interactive `{}`: step must be positive", iv.var));
            }
        }
        let mut quiz_ids = HashSet::new();
        for q in &self.quiz {
            if !quiz_ids.insert(q.id.as_str()) {
                errs.push(format!("quiz: duplicate id `{}`", q.id));
            }
            if q.choices.len() < 2 {
                errs.push(format!("quiz `{}`: needs at least 2 choices", q.id));
            }
            if q.answer >= q.choices.len() {
                errs.push(format!("quiz `{}`: answer {} is out of range for {} choices", q.id, q.answer, q.choices.len()));
            }
            if !(q.beat.is_finite() && q.beat >= 0.0 && q.beat <= self.duration) {
                errs.push(format!("quiz `{}`: beat {} must be within the scene duration 0..{}", q.id, q.beat, self.duration));
            }
        }
        let mut seen = HashSet::new();
        for o in &self.objects {
            if !seen.insert(o.id.as_str()) {
                errs.push(format!("duplicate object id `{}`", o.id));
            }
            if let Some(p) = o.style.as_ref().and_then(|s| s.preset.as_ref()) {
                if !crate::style::PRESETS.contains(&p.as_str()) {
                    errs.push(format!("object `{}`: style preset must be one of {}, got `{p}`", o.id, crate::style::PRESETS.join(", ")));
                }
            }
        }
        let trackers: Vec<String> = self.trackers.keys().cloned().collect();
        let is_axes = |id: &str| matches!(self.object(id).map(|o| &o.kind), Some(Kind::Axes { .. }));
        let is_graph = |id: &str| {
            matches!(
                self.object(id).map(|o| &o.kind),
                Some(Kind::Graph { .. } | Kind::DerivativeGraph { .. })
            )
        };
        // expression over trackers only
        let expr_with = |what: &str, src: &str, extra: &str, errs: &mut Vec<String>| match Expr::parse(src) {
            Err(e) => errs.push(format!("{what}: {e}")),
            Ok(ex) => {
                let mut vs = Vec::new();
                ex.free_vars(&mut vs);
                for v in vs {
                    if !trackers.contains(&v) && !extra.split(',').any(|e| e == v) {
                        errs.push(format!("{what}: unknown tracker `{v}` in `{src}`"));
                    }
                }
            }
        };
        let tracker_expr = |what: &str, src: &str, errs: &mut Vec<String>| expr_with(what, src, "", errs);
        // range ends: numbers or expressions over trackers; fixed ends must be ordered
        let bound_pair = |what: &str, r: &[Bound; 2], name: &str, errs: &mut Vec<String>| {
            for (i, b) in r.iter().enumerate() {
                match b {
                    Bound::Num(n) if !n.is_finite() => errs.push(format!("{what}: end {} is not a finite number", i + 1)),
                    Bound::Num(_) => {}
                    Bound::Expr(src) => tracker_expr(&format!("{what} end {}", i + 1), src, errs),
                }
            }
            if let (Some(a), Some(b)) = (r[0].constant(), r[1].constant()) {
                if a.partial_cmp(&b) != Some(std::cmp::Ordering::Less) {
                    errs.push(format!("{what}: {name} must have min < max"));
                }
            }
        };
        let pt_expr = |what: &str, p: &[String; 2], errs: &mut Vec<String>| {
            tracker_expr(&format!("{what} x"), &p[0], errs);
            tracker_expr(&format!("{what} y"), &p[1], errs);
        };
        let check_on = |id: &str, on: &str, errs: &mut Vec<String>| {
            if !is_axes(on) {
                errs.push(format!("object `{id}`: `on` = `{on}` is not an axes object"));
            }
        };
        let check_graph = |id: &str, g: &str, errs: &mut Vec<String>| {
            if !is_graph(g) {
                errs.push(format!("object `{id}`: unknown graph id `{g}`"));
            } else if let Err(e) = self.graph_expr(g) {
                errs.push(format!("object `{id}`: {e}"));
            }
        };
        for o in &self.objects {
            let id = o.id.as_str();
            if let Some(op) = &o.opacity {
                tracker_expr(&format!("object `{id}` opacity"), op, &mut errs);
            }
            if let Some(d) = o.dash {
                if !(d[0].is_finite() && d[1].is_finite() && d[0] > 0.0 && d[1] >= 0.0) {
                    errs.push(format!("object `{id}`: dash must be [on, off] with on > 0 and off >= 0"));
                }
            }
            if let Some(tf) = &o.transform {
                if let Some(p) = &tf.translate {
                    pt_expr(&format!("object `{id}` transform translate"), p, &mut errs);
                }
                if let Some(p) = &tf.origin {
                    pt_expr(&format!("object `{id}` transform origin"), p, &mut errs);
                }
                if let Some(r) = &tf.rotate {
                    tracker_expr(&format!("object `{id}` transform rotate"), r, &mut errs);
                }
                if let Some(r) = &tf.scale {
                    tracker_expr(&format!("object `{id}` transform scale"), r, &mut errs);
                }
            }
            match &o.kind {
                Kind::Axes { x_range, y_range, rect, tick_format, tick_label_size, .. } => {
                    if let Some(f) = tick_format {
                        if !["auto", "int", "decimal", "pi"].contains(&f.as_str()) {
                            errs.push(format!("axes `{id}`: tick_format must be auto, int, decimal or pi, got `{f}`"));
                        }
                    }
                    if tick_label_size.is_some_and(|z| !(z.is_finite() && z > 0.0)) {
                        errs.push(format!("axes `{id}`: tick_label_size must be > 0"));
                    }
                    for (n, r) in [("x_range", x_range), ("y_range", y_range)] {
                        if !(r[0] < r[1] && r[2] > 0.0) {
                            errs.push(format!("axes `{id}`: {n} must have min < max and step > 0"));
                        }
                    }
                    if !(rect[2] > 0.0 && rect[3] > 0.0) {
                        errs.push(format!("axes `{id}`: rect w and h must be > 0"));
                    }
                }
                Kind::Graph { on, expr, x_range } => {
                    check_on(id, on, &mut errs);
                    expr_with(&format!("graph `{id}`"), expr, "x", &mut errs);
                    if let Some(r) = x_range {
                        bound_pair(&format!("graph `{id}` x_range"), r, "x_range", &mut errs);
                    }
                }
                Kind::DerivativeGraph { on, of, x_range } => {
                    check_on(id, on, &mut errs);
                    check_graph(id, of, &mut errs);
                    if let Some(r) = x_range {
                        bound_pair(&format!("derivative_graph `{id}` x_range"), r, "x_range", &mut errs);
                    }
                }
                Kind::Point { on, graph, x, y, .. } => {
                    check_on(id, on, &mut errs);
                    tracker_expr(&format!("point `{id}` x"), x, &mut errs);
                    match (graph, y) {
                        (Some(g), _) => check_graph(id, g, &mut errs),
                        (None, Some(y)) => tracker_expr(&format!("point `{id}` y"), y, &mut errs),
                        (None, None) => errs.push(format!("point `{id}`: needs `graph` or `y`")),
                    }
                }
                Kind::Tangent { on, graph, x, length } => {
                    check_on(id, on, &mut errs);
                    check_graph(id, graph, &mut errs);
                    tracker_expr(&format!("tangent `{id}` x"), x, &mut errs);
                    if (*length).partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
                        errs.push(format!("tangent `{id}`: length must be > 0"));
                    }
                }
                Kind::Trace { on, graph, x_from, x_to } => {
                    check_on(id, on, &mut errs);
                    check_graph(id, graph, &mut errs);
                    tracker_expr(&format!("trace `{id}` x_from"), x_from, &mut errs);
                    tracker_expr(&format!("trace `{id}` x_to"), x_to, &mut errs);
                }
                Kind::Text { on, at, text, .. } => {
                    for e in crate::template::check(text, &trackers) {
                        errs.push(format!("text `{id}`: {e}"));
                    }
                    for seg in crate::rich::segments(text) {
                        if let crate::rich::Seg::Math(m) = seg {
                            if let Err(e) = crate::math::check(&m) {
                                errs.push(format!("text `{id}`: inline math `${m}$`: {e}"));
                            }
                        }
                    }
                    match (on, at) {
                    (None, None) => {}
                    (Some(on), Some(at)) => {
                        check_on(id, on, &mut errs);
                        pt_expr(&format!("text `{id}` at"), at, &mut errs);
                    }
                    _ => errs.push(format!("text `{id}`: `on` and `at` must be given together")),
                    }
                }
                Kind::Math { on, at, tex, size, align, .. } => {
                    if let Err(e) = crate::math::check(tex) {
                        errs.push(format!("math `{id}`: tex: {e}"));
                    }
                    if size.is_nan() || *size <= 0.0 {
                        errs.push(format!("math `{id}`: size must be positive"));
                    }
                    if align.as_deref().is_some_and(|a| !matches!(a, "left" | "center" | "right")) {
                        errs.push(format!("math `{id}`: align must be left, center or right"));
                    }
                    match (on, at) {
                        (None, None) => {}
                        (Some(on), Some(at)) => {
                            check_on(id, on, &mut errs);
                            pt_expr(&format!("math `{id}` at"), at, &mut errs);
                        }
                        _ => errs.push(format!("math `{id}`: `on` and `at` must be given together")),
                    }
                }
                Kind::Polygon { on, points, fill_opacity, .. } => {
                    check_on(id, on, &mut errs);
                    if points.len() < 2 {
                        errs.push(format!("polygon `{id}`: needs at least 2 points"));
                    }
                    for (i, p) in points.iter().enumerate() {
                        pt_expr(&format!("polygon `{id}` point {}", i + 1), p, &mut errs);
                    }
                    if fill_opacity.is_some_and(|v| !(0.0..=1.0).contains(&v)) {
                        errs.push(format!("polygon `{id}`: fill_opacity must be between 0 and 1"));
                    }
                }
                Kind::Icon { paths, view_box, pos, size, rotate, stroke_color, stroke_scale, .. } => {
                    if paths.is_empty() {
                        errs.push(format!("icon `{id}`: needs at least one path"));
                    }
                    for (i, p) in paths.iter().enumerate() {
                        if crate::display::parse_path(&p.d).is_none_or(|v| v.is_empty()) {
                            errs.push(format!("icon `{id}` path {}: path data must use only absolute M L Q C Z", i + 1));
                        }
                        if p.fill.is_none() && p.stroke.is_none() {
                            errs.push(format!("icon `{id}` path {}: needs a fill or a stroke", i + 1));
                        }
                        for c in p.fill.iter().chain(p.stroke.iter()) {
                            if c != "currentColor" && parse_hex_color(c).is_none() {
                                errs.push(format!("icon `{id}` path {}: colour must be #rrggbb or currentColor, got `{c}`", i + 1));
                            }
                        }
                        if !(p.stroke_width.is_finite() && p.stroke_width >= 0.0 && (0.0..=1.0).contains(&p.opacity)) {
                            errs.push(format!("icon `{id}` path {}: stroke_width must be >= 0 and opacity within 0..1", i + 1));
                        }
                        if p.cap.as_deref().is_some_and(|c| !matches!(c, "butt" | "round" | "square")) || p.join.as_deref().is_some_and(|c| !matches!(c, "miter" | "round" | "bevel")) {
                            errs.push(format!("icon `{id}` path {}: cap is butt|round|square, join is miter|round|bevel", i + 1));
                        }
                    }
                    if !(view_box.iter().all(|v| v.is_finite()) && view_box[2] > 0.0 && view_box[3] > 0.0) {
                        errs.push(format!("icon `{id}`: view_box must be [x, y, w, h] with w, h > 0"));
                    }
                    pt_expr(&format!("icon `{id}` pos"), pos, &mut errs);
                    tracker_expr(&format!("icon `{id}` size"), size, &mut errs);
                    if let Some(r) = rotate {
                        tracker_expr(&format!("icon `{id}` rotate"), r, &mut errs);
                    }
                    if stroke_color.as_deref().is_some_and(|c| parse_hex_color(c).is_none()) {
                        errs.push(format!("icon `{id}`: stroke_color must be a hex colour like #ff8800"));
                    }
                    if stroke_scale.is_some_and(|k| !(k.is_finite() && k > 0.0)) {
                        errs.push(format!("icon `{id}`: stroke_scale must be > 0"));
                    }
                }
                Kind::Segment { on, from, to, .. } => {
                    check_on(id, on, &mut errs);
                    pt_expr(&format!("segment `{id}` from"), from, &mut errs);
                    pt_expr(&format!("segment `{id}` to"), to, &mut errs);
                }
                Kind::Group { children } => {
                    let mut once = HashSet::new();
                    for c in children {
                        if c == id {
                            errs.push(format!("group `{id}`: cannot contain itself"));
                        } else if self.object(c).is_none() {
                            errs.push(format!("group `{id}`: unknown child id `{c}`"));
                        } else if !once.insert(c.as_str()) {
                            errs.push(format!("group `{id}`: child `{c}` listed twice"));
                        }
                    }
                }
                Kind::Parametric { on, x, y, s_range, .. } => {
                    check_on(id, on, &mut errs);
                    expr_with(&format!("parametric `{id}` x"), x, "s", &mut errs);
                    expr_with(&format!("parametric `{id}` y"), y, "s", &mut errs);
                    bound_pair(&format!("parametric `{id}` s_range"), s_range, "s_range", &mut errs);
                }
                Kind::Polyline { on, points, closed, arrow } => {
                    if let Some(on) = on {
                        check_on(id, on, &mut errs);
                    }
                    if points.len() < 2 {
                        errs.push(format!("polyline `{id}`: needs at least 2 points"));
                    }
                    for (i, p) in points.iter().enumerate() {
                        pt_expr(&format!("polyline `{id}` point {}", i + 1), p, &mut errs);
                    }
                    if *closed && matches!(arrow, Some(Arrow::End | Arrow::Both)) {
                        errs.push(format!("polyline `{id}`: a closed polyline cannot have arrowheads"));
                    }
                }
                Kind::Field { on, mode, expr, levels, density, length, solution, gradient_at } => {
                    check_on(id, on, &mut errs);
                    expr_with(&format!("field `{id}`"), expr, "x,y", &mut errs);
                    if !matches!(mode.as_str(), "slope" | "contour") {
                        errs.push(format!("field `{id}`: mode must be slope or contour"));
                    }
                    if levels.iter().any(|l| !l.is_finite()) {
                        errs.push(format!("field `{id}`: levels must be finite numbers"));
                    }
                    if mode == "contour" && levels.is_empty() {
                        errs.push(format!("field `{id}`: a contour needs at least one level"));
                    }
                    if density.is_some_and(|d| !(2..=400).contains(&d)) {
                        errs.push(format!("field `{id}`: density must be between 2 and 400"));
                    }
                    if length.is_some_and(|l| l.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater)) {
                        errs.push(format!("field `{id}`: length must be > 0"));
                    }
                    if solution.iter().chain(gradient_at.iter()).any(|p| !p[0].is_finite() || !p[1].is_finite()) {
                        errs.push(format!("field `{id}`: points must be finite numbers"));
                    }
                }
                Kind::RightAngle { on, at, dir1, dir2, size } => {
                    check_on(id, on, &mut errs);
                    pt_expr(&format!("right_angle `{id}` at"), at, &mut errs);
                    pt_expr(&format!("right_angle `{id}` dir1"), dir1, &mut errs);
                    pt_expr(&format!("right_angle `{id}` dir2"), dir2, &mut errs);
                    if (*size).partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
                        errs.push(format!("right_angle `{id}`: size must be > 0"));
                    }
                }
            }
        }
        // an object belongs to at most one group; groups must not nest into a cycle
        let mut owner: BTreeMap<&str, &str> = BTreeMap::new();
        for o in &self.objects {
            if let Kind::Group { children } = &o.kind {
                for c in children {
                    if let Some(prev) = owner.insert(c.as_str(), o.id.as_str()) {
                        if prev != o.id {
                            errs.push(format!("object `{c}` is in more than one group (`{prev}` and `{}`)", o.id));
                        }
                    }
                }
            }
        }
        for o in &self.objects {
            let (mut cur, mut hops) = (o.id.as_str(), 0);
            while let Some(p) = owner.get(cur) {
                cur = p;
                hops += 1;
                if hops > self.objects.len() {
                    errs.push(format!("group cycle through `{}`", o.id));
                    break;
                }
            }
        }
        for (i, a) in self.timeline.iter().enumerate() {
            if a.start.is_nan() || a.start < 0.0 || a.duration.is_nan() || a.duration < 0.0 {
                errs.push(format!("timeline[{i}]: start and duration must be >= 0"));
            }
            match &a.kind {
                ActionKind::Create { target, .. }
                | ActionKind::FadeIn { target }
                | ActionKind::FadeOut { target } => {
                    if self.object(target).is_none() {
                        errs.push(format!("timeline[{i}]: unknown object id `{target}`"));
                    }
                }
                ActionKind::Recolor { target, from, to, prop, .. } => {
                    if let Some(p) = prop {
                        if !crate::style::COLOR_PROPS.contains(&p.as_str()) {
                            errs.push(format!("timeline[{i}]: recolor prop must be one of {}, got `{p}`", crate::style::COLOR_PROPS.join(", ")));
                        }
                    }
                    if self.object(target).is_none() {
                        errs.push(format!("timeline[{i}]: unknown object id `{target}`"));
                    }
                    for (n, c) in [("from", from), ("to", to)] {
                        if parse_hex_color(c).is_none() {
                            errs.push(format!("timeline[{i}]: recolor `{n}` must be a hex colour like #ff8800, not `{c}`"));
                        }
                    }
                }
                ActionKind::StyleTween { target, prop, from, to } => {
                    if self.object(target).is_none() {
                        errs.push(format!("timeline[{i}]: unknown object id `{target}`"));
                    }
                    if !crate::style::NUM_PROPS.contains(&prop.as_str()) {
                        errs.push(format!("timeline[{i}]: style_tween prop must be one of {}, got `{prop}`", crate::style::NUM_PROPS.join(", ")));
                    }
                    if !from.is_finite() || !to.is_finite() {
                        errs.push(format!("timeline[{i}]: style_tween from/to must be finite numbers"));
                    }
                }
                ActionKind::Tween { tracker, .. } => {
                    if !self.trackers.contains_key(tracker) {
                        errs.push(format!("timeline[{i}]: unknown tracker `{tracker}`"));
                    }
                }
                ActionKind::Morph { target, to_tex, to, path, .. } => {
                    if !self.object(target).is_some_and(|o| matches!(o.kind, Kind::Math { .. })) {
                        errs.push(format!("timeline[{i}]: morph target `{target}` must be a math object"));
                    }
                    match (to_tex, to) {
                        (Some(t), None) => {
                            if let Err(e) = crate::math::check(t) {
                                errs.push(format!("timeline[{i}]: morph to_tex: {e}"));
                            }
                        }
                        (None, Some(b)) => {
                            if b == target || !self.object(b).is_some_and(|o| matches!(o.kind, Kind::Math { .. })) {
                                errs.push(format!("timeline[{i}]: morph `to` must be another math object, not `{b}`"));
                            }
                        }
                        _ => errs.push(format!("timeline[{i}]: morph needs exactly one of `to_tex` and `to`")),
                    }
                    if path.as_deref().is_some_and(|p| !matches!(p, "line" | "arc")) {
                        errs.push(format!("timeline[{i}]: morph path must be line or arc"));
                    }
                }
            }
        }
        errs.extend(crate::morph::segments(self).1);
        errs
    }
}
