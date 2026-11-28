//! Field descriptors for every object and action kind, so UIs can generate forms.
//! Adding an IR kind without a descriptor fails the tests below.
use serde::Serialize;
use serde_json::{json, Value};

#[derive(Debug, Clone, Serialize)]
pub struct Opt {
    pub value: &'static str,
    pub label: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct Field {
    pub key: &'static str,
    pub label: &'static str,
    /// number | range | rect | size | expr | color | text | enum | object_ref | tracker_ref | bool | point2 | expr2 (pair of expressions) | expr_range (two range ends, each a number or an expression) | expr_points (list of expression pairs) | transform (object of expressions) | object_refs (list of object ids) | pair (two numbers) | color_map (object of name to colour) | name_list (list of names) | number_list (list of numbers) | point_list (list of [x, y] number pairs)
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<Opt>>,
    /// For `object_ref`: which object kinds may be referenced.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ref_kinds: Option<Vec<&'static str>>,
    /// Field may be absent in the JSON (empty in the form).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub optional: bool,
    /// Only shown in the Advanced view.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub advanced: bool,
    /// A number measured in canvas units (font size, radius...): scaled when the canvas shape changes.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub scales: bool,
    /// An `expr` stored in radians but shown and typed in degrees while it is a plain number.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub degrees: bool,
    /// Show the field only while this condition on the owning object holds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visible_if: Option<VisibleIf>,
}

/// Condition on one field of the object that owns a descriptor. `test`: `eq` / `ne` (against `value`),
/// `set` (field present), `has_fill` (icon paths: some path is filled), `has_own_colour` (icon paths: some paint is not currentColor).
#[derive(Debug, Clone, Serialize)]
pub struct VisibleIf {
    pub key: &'static str,
    pub test: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
}
pub const VISIBLE_TESTS: &[&str] = &["eq", "ne", "set", "has_fill", "has_own_colour"];

fn f(key: &'static str, label: &'static str, kind: &'static str) -> Field {
    Field { key, label, kind, hint: None, default: None, min: None, max: None, step: None, options: None, ref_kinds: None, optional: false, advanced: false, scales: false, degrees: false, visible_if: None }
}
impl Field {
    fn hint(mut self, h: &'static str) -> Self { self.hint = Some(h); self }
    fn def(mut self, v: Value) -> Self { self.default = Some(v); self }
    fn lim(mut self, min: f64, max: f64, step: f64) -> Self { self.min = Some(min); self.max = Some(max); self.step = Some(step); self }
    fn degrees(mut self) -> Self { self.degrees = true; self }
    fn when(mut self, key: &'static str, test: &'static str) -> Self { self.visible_if = Some(VisibleIf { key, test, value: None }); self }
    fn scales(mut self) -> Self { self.scales = true; self }
    fn adv(mut self) -> Self { self.advanced = true; self }
    fn opt(mut self) -> Self { self.optional = true; self }
    fn refs(mut self, k: &[&'static str]) -> Self { self.ref_kinds = Some(k.to_vec()); self }
    fn options(mut self, o: &[(&'static str, &'static str)]) -> Self {
        self.options = Some(o.iter().map(|(value, label)| Opt { value, label }).collect());
        self
    }
}

pub const OBJECT_KINDS: &[&str] = &["axes", "graph", "derivative_graph", "point", "tangent", "trace", "text", "math", "polygon", "segment", "right_angle", "group", "parametric", "polyline", "field", "icon"];
pub const ACTION_KINDS: &[&str] = &["create", "fade_in", "fade_out", "tween", "recolor", "style_tween"];

fn obj_common(extra: Vec<Field>) -> Vec<Field> {
    let mut v = vec![
        f("label", "Name", "text").opt().hint("Shown in the outline and timeline. Leave empty to name it automatically"),
        f("id", "Id", "text").adv().hint("A unique id used to refer to this object in JSON"),
    ];
    v.extend(extra);
    v.push(f("color", "Colour", "color").opt());
    v.push(f("width", "Line width", "number").lim(0.5, 20.0, 0.5).opt());
    v.push(f("helper", "Helper (never shown)", "bool").opt().adv().def(json!(false)).hint("Mark an object that only feeds others, such as the source graph of a trace, so the checker does not report it as never shown"));
    v.push(f("opacity", "Opacity", "expr").opt().def(json!("1")).hint("0 is invisible, 1 is solid. A number or a value name, so it can be animated"));
    v.push(
        f("transform", "Move, turn, scale", "transform")
            .opt()
            .def(json!({"translate": ["0", "0"], "rotate": "0", "scale": "1"}))
            .hint("Applied on the canvas after the shape is placed. Turn is in radians, anticlockwise; the centre is the shape's middle unless set"),
    );
    v
}

/// Dash pattern for stroked kinds.
fn dash() -> Field {
    f("dash", "Dashed line", "pair").opt().def(json!([10, 8])).hint("Dash length and gap in px. Leave empty for a solid line")
}
fn arrow() -> Field {
    f("arrow", "Arrowheads", "enum").opt().def(json!("none")).options(&[("none", "None"), ("end", "At the end"), ("both", "At both ends")])
}

fn on() -> Field {
    f("on", "Drawn on axes", "object_ref").refs(&["axes"])
}
fn graph_ref(key: &'static str, label: &'static str) -> Field {
    f(key, label, "object_ref").refs(&["graph", "derivative_graph"])
}

pub fn object_label(kind: &str) -> &'static str {
    match kind {
        "axes" => "Axes",
        "graph" => "Graph",
        "derivative_graph" => "Derivative graph",
        "point" => "Point",
        "tangent" => "Tangent line",
        "trace" => "Trace",
        "text" => "Text",
        "math" => "Math",
        "polygon" => "Polygon",
        "segment" => "Line segment",
        "right_angle" => "Right-angle marker",
        "group" => "Group",
        "parametric" => "Parametric curve",
        "polyline" => "Polyline",
        "field" => "Slope field / contour",
        "icon" => "Icon",
        _ => "Object",
    }
}

pub fn object_fields(kind: &str) -> Option<Vec<Field>> {
    let mut v = object_fields_base(kind)?;
    if !matches!(kind, "point" | "text" | "group" | "icon") {
        v.push(dash());
    }
    Some(v)
}

// 6.2832 is a deliberately rounded editor default, not TAU; keep the value unchanged.
#[allow(clippy::approx_constant)]
fn object_fields_base(kind: &str) -> Option<Vec<Field>> {
    Some(match kind {
        "axes" => obj_common(vec![
            f("x_range", "X range", "range").def(json!([-7, 7, 1])).hint("Smallest, largest, tick spacing"),
            f("y_range", "Y range", "range").def(json!([-1.5, 1.5, 0.5])).hint("Smallest, largest, tick spacing"),
            f("rect", "Position and size", "rect").def(json!([90, 100, 1100, 240])).hint("Left, top, width, height on the canvas"),
            f("show", "Show axes", "bool").def(json!(true)).hint("Turn off to use the axes as an invisible coordinate frame for shapes and labels"),
            f("show_x_axis", "Show x axis", "bool").def(json!(true)).adv(),
            f("show_y_axis", "Show y axis", "bool").def(json!(true)).adv(),
            f("clip", "Clip curves to the axes", "bool").def(json!(true)).adv().hint("Graphs, parametric curves and graph areas stop at the edge of the axes box"),
            f("tick_label_size", "Tick label size", "number").lim(8.0, 80.0, 1.0).opt().adv().hint("Leave empty to use the size for the scene's audience"),
            f("tick_format", "Tick labels", "enum").opt().adv().def(json!("auto")).options(&[("auto", "Automatic (multiples of π when the range is)"), ("int", "Whole numbers"), ("decimal", "Decimals"), ("pi", "Multiples of π")]),
        ]),
        "graph" => obj_common(vec![
            on(),
            f("expr", "Formula", "expr").def(json!("sin(x)")).hint("A formula in x and value names, for example sin(x), x^2 or a*sin(x) with a animated"),
            f("x_range", "Only between x =", "expr_range").opt().hint("Numbers or formulas in value names. Leave empty to use the whole axis"),
        ]),
        "derivative_graph" => obj_common(vec![
            on(),
            graph_ref("of", "Derivative of"),
            f("x_range", "Only between x =", "expr_range").opt().hint("Numbers or formulas in value names. Leave empty to use the whole axis"),
        ]),
        "point" => obj_common(vec![
            on(),
            f("x", "X position", "expr").def(json!("0")).hint("A number or a tracker name, for example t"),
            graph_ref("graph", "Sits on graph").opt().hint("Choose a graph, or set a Y position instead"),
            f("y", "Y position", "expr").opt().hint("Used when no graph is chosen"),
            f("radius", "Radius", "number").lim(1.0, 40.0, 1.0).opt().scales(),
        ]),
        "tangent" => obj_common(vec![
            on(),
            graph_ref("graph", "Tangent to graph"),
            f("x", "At x =", "expr").def(json!("0")).hint("A number or a tracker name"),
            f("length", "Length (px)", "number").def(json!(200)).lim(10.0, 1000.0, 10.0),
        ]),
        "trace" => obj_common(vec![
            on(),
            graph_ref("graph", "Traces graph"),
            f("x_from", "From x =", "expr").def(json!("0")),
            f("x_to", "To x =", "expr").def(json!("0")).hint("Usually a tracker name that is animated"),
        ]),
        "text" => obj_common(vec![
            f("text", "Text", "text").def(json!("Hello")),
            f("pos", "Position", "point2").def(json!([640, 360])),
            f("size", "Font size", "number").def(json!(28)).lim(8.0, 120.0, 1.0).scales(),
            f("align", "Alignment", "enum").def(json!("center")).opt().options(&[("left", "Left"), ("center", "Centre"), ("right", "Right")]),
            f("max_width", "Wrap width", "number").lim(40.0, 4000.0, 10.0).opt().hint("Optional: words wrap onto new lines so no line is wider than this (scene units)"),
            f("on", "Place on axes", "object_ref").refs(&["axes"]).opt().hint("Optional: position the text in the maths coordinates of these axes instead of by pixels"),
            f("at", "At (x, y)", "expr2").def(json!(["0", "0"])).opt().hint("Used with axes above: numbers or tracker names"),
            f("role", "Role", "enum").def(json!("caption")).opt().options(&[("caption", "Caption")]).hint("Caption text becomes subtitle cues (.vtt) when you export"),
        ]),
        "math" => obj_common(vec![
            f("tex", "Formula (TeX)", "text").def(json!("x^2")).hint("TeX math, for example \\frac{a}{b} or \\sum_{i=1}^n i. Mark a part with \\id{name}{...} to colour it by name below"),
            f("pos", "Position (baseline)", "point2").def(json!([640, 360])),
            f("size", "Size (px per em)", "number").def(json!(48)).lim(8.0, 300.0, 1.0).scales(),
            f("align", "Alignment", "enum").def(json!("center")).opt().options(&[("left", "Left"), ("center", "Centre"), ("right", "Right")]),
            f("display", "Display style", "bool").def(json!(true)).hint("On: large fractions and limits above and below sums. Off: compact, inline style"),
            f("node_colors", "Colour parts", "color_map").def(json!({})).opt().hint("Name of a part (an \\id{name}{...} label) and the colour to give it"),
            f("on", "Place on axes", "object_ref").refs(&["axes"]).opt().hint("Optional: position the formula in the maths coordinates of these axes instead of by pixels"),
            f("at", "At (x, y)", "expr2").def(json!(["0", "0"])).opt().hint("Used with axes above: numbers or tracker names"),
        ]),
        "polygon" => obj_common(vec![
            on(),
            f("points", "Corner points", "expr_points").def(json!([["0", "0"], ["1", "0"], ["0", "1"]])).hint("Each corner is an x and a y; use tracker names to move or rotate the shape"),
            f("closed", "Close the shape", "bool").def(json!(true)),
            f("fill", "Fill colour", "color").opt(),
            f("fill_opacity", "Fill opacity", "number").lim(0.0, 1.0, 0.05).opt().hint("0 is see-through, 1 is solid"),
        ]),
        "segment" => obj_common(vec![
            on(),
            f("from", "From (x, y)", "expr2").def(json!(["0", "0"])),
            f("to", "To (x, y)", "expr2").def(json!(["1", "1"])),
            arrow(),
        ]),
        "group" => obj_common(vec![f("children", "Contains", "object_refs").def(json!([])).hint("Members share this group's move, turn, scale, opacity and fade")]),
        "parametric" => obj_common(vec![
            on(),
            f("x", "x(s)", "expr").def(json!("cos(s)")).hint("A formula in s and value names, for example cos(s)"),
            f("y", "y(s)", "expr").def(json!("sin(s)")).hint("A formula in s, for example sin(s)"),
            f("s_range", "s from, to", "expr_range").def(json!([0, 6.2832])).hint("The curve is drawn for s between these two ends: numbers, or formulas in value names so the range can grow"),
            arrow(),
        ]),
        "polyline" => obj_common(vec![
            f("on", "Drawn on axes", "object_ref").refs(&["axes"]).opt().hint("Leave empty to place points in canvas pixels"),
            f("points", "Points", "expr_points").def(json!([["0", "0"], ["1", "1"]])).hint("Each point is an x and a y; use value names to move them"),
            f("closed", "Close the path", "bool").def(json!(false)),
            arrow(),
        ]),
        "field" => obj_common(vec![
            on(),
            f("mode", "Kind", "enum").def(json!("slope")).options(&[("slope", "Slope field"), ("contour", "Contour lines")]),
            f("expr", "Formula in x and y", "expr").def(json!("x - y")).hint("Slope field: dy/dx. Contour: the function f(x, y). Value names are allowed"),
            f("levels", "Contour levels", "number_list").def(json!([])).opt().hint("Contour only: the values of f to draw. One level makes an implicit curve"),
            f("density", "Density", "number").lim(2.0, 400.0, 1.0).opt().hint("Slope field: segments per axis (default 15). Contour: grid cells per axis (default 120)"),
            f("length", "Segment length (px)", "number").lim(2.0, 200.0, 1.0).opt().scales().hint("Slope field only"),
            f("solution", "Solution through (x0, y0)", "pair").def(json!([0, 1])).opt().hint("Slope field only: draws the solution curve through this point"),
            f("gradient_at", "Gradient arrows at", "point_list").def(json!([])).hint("Contour only: arrows along the gradient at these points"),
        ]),
        "icon" => {
            obj_common(vec![
                f("pos", "Centre", "expr2").def(json!(["640", "360"])).hint("Canvas pixels: numbers or value names, so the icon can move"),
                f("size", "Size (px)", "expr").def(json!("96")).hint("Length of the longest side. A number or a value name, so it can grow"),
                f("rotate", "Turn", "expr").opt().def(json!("0")).degrees().hint("Degrees, anticlockwise, about the icon's centre. A number, or a value name (which counts in radians)"),
                f("stroke_color", "Outline colour", "color").opt().hint("For outline icons: leave empty to use the colour above"),
                f("stroke_scale", "Outline thickness", "number").lim(0.2, 4.0, 0.1).opt().def(json!(1)).hint("Multiplies the icon's own line width"),
                f("keep_colors", "Keep original colours", "bool").opt().def(json!(true)).when("paths", "has_own_colour").hint("Off paints every part with the colour above"),
                f("source", "Source", "text").opt().adv().hint("Where the icon came from, for example lucide:heart"),
                f("licence", "Licence", "text").opt().adv(),
                f("paths", "Icon shapes", "icon_data").adv().def(json!([{"d": "M0 0L1 1", "stroke": "currentColor", "stroke_width": 1}])).hint("The imported drawing; set by the icon picker, not edited by hand"),
                f("view_box", "Icon view box", "icon_data").adv().def(json!([0, 0, 24, 24])),
            ])
        }
        "right_angle" => obj_common(vec![
            on(),
            f("at", "Corner (x, y)", "expr2").def(json!(["0", "0"])),
            f("dir1", "First arm direction", "expr2").def(json!(["1", "0"])).hint("Direction in maths coordinates, for example 1 and 0"),
            f("dir2", "Second arm direction", "expr2").def(json!(["0", "1"])),
            f("size", "Size (px)", "number").def(json!(20)).lim(4.0, 200.0, 1.0).scales(),
        ]),
        _ => return None,
    })
}

/// How much of the 2.5D style an object kind uses: `full` (polygon, point), `group` (all fields, children decide),
/// `shadow` (strokes and curves: only the drop shadow), or none (text, math).
pub fn style_support(kind: &str) -> Option<&'static str> {
    match kind {
        "polygon" | "point" => Some("full"),
        "group" => Some("group"),
        "icon" => Some("icon"),
        "text" | "math" => None,
        _ if OBJECT_KINDS.contains(&kind) => Some("shadow"),
        _ => None,
    }
}

/// Style fields for an object kind, keyed by dotted path into the `style` object (`shadow.dy`, `gradient.stops.0`).
/// `None` when the kind takes no style.
pub fn style_fields(kind: &str) -> Option<Vec<Field>> {
    let support = style_support(kind)?;
    let mut v = vec![f("preset", "Look", "enum")
        .opt()
        .options(&[("flat", "Flat"), ("soft", "Soft"), ("raised", "Raised"), ("extruded", "Extruded"), ("glass", "Glass")])
        .hint("A ready-made 2.5D look. The fine controls below override it")];
    let shadow = |v: &mut Vec<Field>| {
        v.push(f("shadow.dx", "Shadow across", "number").lim(-60.0, 60.0, 1.0).opt().adv().scales());
        v.push(f("shadow.dy", "Shadow down", "number").lim(-60.0, 60.0, 1.0).opt().adv().scales());
        v.push(f("shadow.blur", "Shadow blur", "number").lim(0.0, 60.0, 1.0).opt().adv().scales());
        v.push(f("shadow.opacity", "Shadow strength", "number").lim(0.0, 1.0, 0.05).opt().adv());
        v.push(f("shadow.color", "Shadow colour", "color").opt().adv());
    };
    if support == "shadow" {
        shadow(&mut v);
        return Some(v);
    }
    // gradient and border paint fills only: an outline-only icon has none, so they are hidden there
    let fills = |fl: Field| if support == "icon" { fl.when("paths", "has_fill") } else { fl };
    v.push(fills(f("border.width", "Border width", "number").lim(0.0, 12.0, 0.5).opt().adv().scales()));
    v.push(fills(f("border.color", "Border colour", "color").opt().adv()));
    v.push(fills(f("gradient.kind", "Gradient", "enum").opt().adv().options(&[("linear", "Linear"), ("radial", "Radial")]).hint("Leave empty for a plain fill")));
    v.push(fills(f("gradient.angle", "Gradient angle", "number").lim(0.0, 360.0, 5.0).opt().adv().hint("Degrees: 0 left to right, 90 top to bottom")));
    v.push(fills(f("gradient.stops.0", "Gradient colour 1", "color").opt().adv()));
    v.push(fills(f("gradient.stops.1", "Gradient colour 2", "color").opt().adv()));
    v.push(fills(f("gradient.stops.2", "Gradient colour 3", "color").opt().adv()));
    shadow(&mut v);
    v.push(f("extrude.depth", "Depth", "number").lim(0.0, 80.0, 1.0).opt().adv().scales().hint("How far the solid back face sticks out"));
    v.push(f("extrude.angle", "Depth direction", "number").lim(0.0, 360.0, 5.0).opt().adv().hint("Degrees anticlockwise: 45 is up and right"));
    v.push(f("extrude.side_shade", "Side brightness", "number").lim(0.0, 1.0, 0.05).opt().adv());
    if support != "shadow" && support != "icon" && kind != "point" {
        v.push(f("corner_radius", "Corner radius", "number").lim(0.0, 60.0, 1.0).opt().adv().scales());
    }
    if support != "icon" {
        v.push(f("highlight.opacity", "Highlight strength", "number").lim(0.0, 1.0, 0.05).opt().adv());
        v.push(f("highlight.width", "Highlight width", "number").lim(0.0, 12.0, 0.5).opt().adv().scales());
        v.push(f("highlight.color", "Highlight colour", "color").opt().adv());
    }
    Some(v)
}

pub fn action_label(kind: &str) -> &'static str {
    match kind {
        "create" => "Draw",
        "fade_in" => "Fade in",
        "fade_out" => "Fade out",
        "tween" => "Animate value",
        "recolor" => "Change colour",
        "style_tween" => "Animate style",
        "morph" => "Morph formula",
        _ => "Action",
    }
}

fn timing() -> Vec<Field> {
    vec![
        f("start", "Starts at (s)", "number").def(json!(0)).lim(0.0, 600.0, 0.1),
        f("duration", "Lasts (s)", "number").def(json!(1)).lim(0.0, 600.0, 0.1),
        f("ease", "Easing", "enum").def(json!("smooth")).options(&[("smooth", "Smooth"), ("linear", "Constant speed")]),
    ]
}
fn target() -> Field {
    f("target", "Object", "object_ref").refs(&[])
}

pub fn action_fields(kind: &str) -> Option<Vec<Field>> {
    let mut v = match kind {
        "create" | "fade_in" | "fade_out" => vec![target()],
        "tween" => vec![
            f("tracker", "Value name", "tracker_ref"),
            f("from", "From", "number").def(json!(0)).lim(-1000.0, 1000.0, 0.1),
            f("to", "To", "number").def(json!(1)).lim(-1000.0, 1000.0, 0.1),
        ],
        "recolor" => vec![
            target(),
            f("from", "From colour", "color").def(json!("#ffffff")),
            f("to", "To colour", "color").def(json!("#ff8a65")),
            f("parts", "Only these parts", "name_list").def(json!([])).opt().hint("For a formula: names of parts (\\id{name}{...} labels). Leave empty to colour the whole object"),
            f("prop", "Style part", "enum").opt().adv().def(json!("border")).options(&[("border", "Border"), ("shadow", "Shadow"), ("highlight", "Highlight")]).hint("Recolour a part of the 2.5D style instead of the fill"),
        ],
        "style_tween" => vec![
            target(),
            f("prop", "Style value", "enum").def(json!("shadow.dy")).options(&[
                ("shadow.dx", "Shadow across"),
                ("shadow.dy", "Shadow down"),
                ("shadow.blur", "Shadow blur"),
                ("shadow.opacity", "Shadow strength"),
                ("extrude.depth", "Depth"),
                ("extrude.angle", "Depth direction"),
                ("extrude.side_shade", "Side brightness"),
                ("corner_radius", "Corner radius"),
                ("border.width", "Border width"),
                ("highlight.opacity", "Highlight strength"),
                ("highlight.width", "Highlight width"),
                ("gradient.angle", "Gradient angle"),
            ]),
            f("from", "From", "number").def(json!(0)).lim(-1000.0, 1000.0, 0.1),
            f("to", "To", "number").def(json!(1)).lim(-1000.0, 1000.0, 0.1),
        ],
        _ => return None,
    };
    v.extend(timing());
    Some(v)
}

pub fn scene_fields() -> Vec<Field> {
    vec![
        f("title", "Title", "text"),
        f("duration", "Length (s)", "number").def(json!(10)).lim(0.5, 600.0, 0.5),
        f("background", "Background", "color").def(json!("#0f1117")),
        f("viewport", "Aspect ratio", "size").def(json!({"w": 1280, "h": 720})).options(&[
            ("16:9", "16:9 widescreen"),
            ("9:16", "9:16 vertical"),
            ("1:1", "1:1 square"),
            ("4:3", "4:3 classic"),
        ]).lim(16.0, 8192.0, 1.0).hint("The shape of the canvas. Content is rescaled to fit; pick the pixel resolution when exporting"),
    ]
}

/// The whole schema as JSON.
pub fn schema_json() -> String {
    let objs: serde_json::Map<String, Value> = OBJECT_KINDS
        .iter()
        .map(|k| {
            let mut o = json!({ "label": object_label(k), "fields": object_fields(k) });
            if let Some(sf) = style_fields(k) {
                o["style_fields"] = json!(sf);
                o["style_support"] = json!(style_support(k));
            }
            (k.to_string(), o)
        })
        .collect();
    let acts: serde_json::Map<String, Value> = ACTION_KINDS
        .iter()
        .map(|k| (k.to_string(), json!({ "label": action_label(k), "fields": action_fields(k) })))
        .collect();
    // what each preset stands for, so a form can show the effective values before anything is overridden
    let presets: serde_json::Map<String, Value> =
        crate::style::PRESETS.iter().map(|p| (p.to_string(), serde_json::to_value(crate::style::preset(p)).unwrap_or(Value::Null))).collect();
    json!({ "objects": objs, "actions": acts, "scene": scene_fields(), "style_presets": presets }).to_string()
}

/// Empty string when `s` is a valid expression, otherwise a plain-language error.
pub fn validate_expr(s: &str) -> String {
    match crate::expr::Expr::parse(s) {
        Ok(_) => String::new(),
        Err(e) => e.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::{Action, ActionKind, Kind, Object};
    use std::collections::BTreeSet;

    #[test]
    fn visible_if_refers_to_real_fields_and_tests() {
        for kind in OBJECT_KINDS {
            let fields = object_fields(kind).unwrap();
            let all: Vec<Field> = fields.iter().cloned().chain(style_fields(kind).unwrap_or_default()).collect();
            for fl in &all {
                if let Some(v) = &fl.visible_if {
                    assert!(VISIBLE_TESTS.contains(&v.test), "{kind}.{}: unknown test {}", fl.key, v.test);
                    assert!(fields.iter().any(|o| o.key == v.key), "{kind}.{}: no field {}", fl.key, v.key);
                }
            }
        }
        let icon = object_fields("icon").unwrap();
        assert!(icon.iter().find(|x| x.key == "keep_colors").unwrap().visible_if.is_some());
        assert!(icon.iter().find(|x| x.key == "rotate").unwrap().degrees);
        let st = style_fields("icon").unwrap();
        assert!(st.iter().find(|x| x.key == "gradient.kind").unwrap().visible_if.is_some());
        assert!(st.iter().find(|x| x.key == "shadow.blur").unwrap().visible_if.is_none());
    }

    /// Compile-time exhaustiveness: adding a Kind variant breaks this match.
    fn obj_tag(k: &Kind) -> &'static str {
        match k {
            Kind::Axes { .. } => "axes",
            Kind::Graph { .. } => "graph",
            Kind::DerivativeGraph { .. } => "derivative_graph",
            Kind::Point { .. } => "point",
            Kind::Tangent { .. } => "tangent",
            Kind::Trace { .. } => "trace",
            Kind::Text { .. } => "text",
            Kind::Math { .. } => "math",
            Kind::Polygon { .. } => "polygon",
            Kind::Segment { .. } => "segment",
            Kind::RightAngle { .. } => "right_angle",
            Kind::Group { .. } => "group",
            Kind::Parametric { .. } => "parametric",
            Kind::Polyline { .. } => "polyline",
            Kind::Field { .. } => "field",
            Kind::Icon { .. } => "icon",
        }
    }
    fn act_tag(k: &ActionKind) -> &'static str {
        match k {
            ActionKind::Create { .. } => "create",
            ActionKind::FadeIn { .. } => "fade_in",
            ActionKind::FadeOut { .. } => "fade_out",
            ActionKind::Tween { .. } => "tween",
            ActionKind::Recolor { .. } => "recolor",
            ActionKind::StyleTween { .. } => "style_tween",
            ActionKind::Morph { .. } => "morph",
        }
    }

    fn sample(fields: &[Field], tag_key: &str, tag: &str) -> Value {
        let mut m = serde_json::Map::new();
        m.insert(tag_key.into(), json!(tag));
        for fl in fields {
            let v = fl.default.clone().unwrap_or_else(|| match fl.kind {
                "object_ref" | "tracker_ref" | "text" | "expr" | "color" => json!("x"),
                "range" => json!([0, 1]),
                "number" => json!(1),
                _ => json!(null),
            });
            m.insert(fl.key.into(), v);
        }
        Value::Object(m)
    }
    fn keys(v: &Value) -> BTreeSet<String> {
        v.as_object().unwrap().keys().cloned().collect()
    }

    #[test]
    fn every_object_kind_has_matching_descriptors() {
        let mut seen = BTreeSet::new();
        for k in OBJECT_KINDS {
            let fields = object_fields(k).unwrap_or_else(|| panic!("no descriptor for object kind {k}"));
            let mut j = sample(&fields, "type", k);
            // Range fields in the IR may need 3 numbers (axes).
            if *k == "axes" {
                j["rect"] = json!([0, 0, 10, 10]);
            }
            let o: Object = serde_json::from_value(j.clone()).unwrap_or_else(|e| panic!("{k}: {e}"));
            assert_eq!(obj_tag(&o.kind), *k);
            seen.insert(*k);
            let back = serde_json::to_value(&o).unwrap();
            let mut want = keys(&j);
            want.insert("type".into());
            // Every serialised key must be described, and every descriptor key must exist.
            assert_eq!(keys(&back), want, "descriptor keys differ from serde keys for `{k}`");
        }
        assert_eq!(seen.len(), OBJECT_KINDS.len());
    }

    #[test]
    fn every_action_kind_has_matching_descriptors() {
        for k in ACTION_KINDS {
            let fields = action_fields(k).unwrap_or_else(|| panic!("no descriptor for action kind {k}"));
            let j = sample(&fields, "action", k);
            let a: Action = serde_json::from_value(j.clone()).unwrap_or_else(|e| panic!("{k}: {e}"));
            assert_eq!(act_tag(&a.kind), *k);
            let back = serde_json::to_value(&a).unwrap();
            assert_eq!(keys(&back), keys(&j), "descriptor keys differ from serde keys for `{k}`");
        }
    }

    fn put(cur: &mut Value, parts: &[&str], val: Value) {
        let (p, rest) = parts.split_first().unwrap();
        if let Ok(ix) = p.parse::<usize>() {
            if !cur.is_array() {
                *cur = json!([]);
            }
            let a = cur.as_array_mut().unwrap();
            while a.len() <= ix {
                a.push(json!(null));
            }
            if rest.is_empty() { a[ix] = val } else { put(&mut a[ix], rest, val) }
        } else {
            if !cur.is_object() {
                *cur = json!({});
            }
            let m = cur.as_object_mut().unwrap();
            if rest.is_empty() { m.insert(p.to_string(), val); } else { put(m.entry(p.to_string()).or_insert(json!(null)), rest, val) }
        }
    }

    #[test]
    fn style_descriptors_map_onto_style_spec() {
        for k in OBJECT_KINDS {
            assert_eq!(style_fields(k).is_some(), style_support(k).is_some(), "{k}");
            let Some(fields) = style_fields(k) else { continue };
            let mut root = json!({});
            for fl in &fields {
                let val = match fl.kind {
                    "number" => json!(1.0),
                    "color" => json!("#123456"),
                    "enum" => json!(fl.options.as_ref().unwrap()[0].value),
                    other => panic!("unexpected style field kind {other}"),
                };
                put(&mut root, &fl.key.split('.').collect::<Vec<_>>(), val);
            }
            let sp: crate::style::StyleSpec = serde_json::from_value(root.clone()).unwrap_or_else(|e| panic!("{k}: {e}"));
            assert_eq!(serde_json::to_value(&sp).unwrap(), root, "style descriptor keys differ from StyleSpec for `{k}`");
        }
    }

    #[test]
    fn scene_fields_exist_on_scene() {
        let s = crate::ir::Scene::from_json(r#"{"version":"0.1","duration":1}"#).unwrap();
        let v = serde_json::to_value(&s).unwrap();
        for fl in scene_fields() {
            assert!(v.get(fl.key).is_some(), "scene has no `{}`", fl.key);
        }
    }

    #[test]
    fn schema_json_and_validate_expr() {
        let v: Value = serde_json::from_str(&schema_json()).unwrap();
        assert_eq!(v["objects"].as_object().unwrap().len(), OBJECT_KINDS.len());
        assert_eq!(v["style_presets"]["extruded"]["extrude"]["depth"], 16.0);
        assert!(v["objects"]["polygon"]["style_fields"].as_array().unwrap().iter().any(|f| f["key"] == "preset"));
        assert!(v["objects"]["text"].get("style_fields").is_none());
        assert_eq!(validate_expr("sin(x)+1"), "");
        assert_ne!(validate_expr("sin(x"), "");
    }
}
