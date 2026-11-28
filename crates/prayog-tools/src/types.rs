//! Shared argument types (catalog design rule 5): Point, Color, Time, Anchor, style, common args.
//! Each one parses and validates with a friendly error.
use crate::outcome::{Result, ToolError};
use crate::scene::{action_span, action_target, arr, find_object, kind_of};
use prayog_core::expr::Expr;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// `a`, `pt1`, `sq_a`: starts with a letter, then letters, digits, `_`; at most 32 chars.
pub fn valid_id(s: &str) -> bool {
    let mut c = s.chars();
    s.len() <= 32 && c.next().is_some_and(|f| f.is_ascii_alphabetic()) && c.all(|x| x.is_ascii_alphanumeric() || x == '_')
}

/// Object ids may also contain inner dots: `eq1.p0` names part 0 of equation `eq1`.
pub fn valid_object_id(s: &str) -> bool {
    valid_id(s) || (s.len() <= 32 && s.chars().next().is_some_and(|f| f.is_ascii_alphabetic()) && !s.ends_with('.') && s.chars().all(|x| x.is_ascii_alphanumeric() || x == '_' || x == '.'))
}

pub fn check_id(s: &str) -> Result<()> {
    if valid_object_id(s) {
        Ok(())
    } else {
        Err(ToolError(format!("invalid id `{s}` (start with a letter; then letters, digits, _ or an inner dot; max 32 chars)")))
    }
}

/// 3 -> "3", 0.5 -> "0.5"
pub fn fmt_num(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

// ---------------------------------------------------------------- Point

/// A coordinate: a number, or an expression over variables such as `"3*cos(t)"`.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum Coord {
    Num(f64),
    Expr(String),
}

/// `[x, y]`; each value a number or an expression.
pub type Point = [Coord; 2];

/// Check an expression parses and only uses known variables; returns its normalised text.
pub fn check_expr(src: &str, vars: &[String]) -> Result<String> {
    let e = Expr::parse(src).map_err(|e| ToolError(format!("bad expression `{src}`: {e}")))?;
    let mut fv: Vec<String> = Vec::new();
    e.free_vars(&mut fv);
    for v in fv {
        if !vars.contains(&v) {
            let known = if vars.is_empty() { "none yet".to_string() } else { vars.join(", ") };
            return Err(ToolError(format!(
                "unknown variable `{v}` in `{src}` (known variables: {known}; add one with var_add)"
            )));
        }
    }
    Ok(src.trim().to_string())
}

impl Coord {
    pub fn to_expr(&self, vars: &[String]) -> Result<String> {
        match self {
            Coord::Num(v) if v.is_finite() => Ok(fmt_num(*v)),
            Coord::Num(v) => Err(ToolError(format!("coordinate {v} is not a finite number"))),
            Coord::Expr(s) => check_expr(s, vars),
        }
    }
}

pub fn point_exprs(p: &Point, vars: &[String]) -> Result<[String; 2]> {
    Ok([p[0].to_expr(vars)?, p[1].to_expr(vars)?])
}

/// Where coordinates live.
#[derive(Debug, Clone, PartialEq)]
pub enum Space {
    Canvas,
    Axes(String),
}

/// `None` or `"canvas"` is the canvas; anything else must be the id of an axes object.
pub fn resolve_space(scene: &Value, space: Option<&str>) -> Result<Space> {
    match space {
        None | Some("canvas") => Ok(Space::Canvas),
        Some(id) => match find_object(scene, id) {
            Some(o) if kind_of(o) == "axes" => Ok(Space::Axes(id.to_string())),
            Some(o) => Err(ToolError(format!("space `{id}` is a {}, not axes (use \"canvas\" or an axes id)", kind_of(o)))),
            None => Err(ToolError(format!("unknown space `{id}` (use \"canvas\" or an axes id)"))),
        },
    }
}

/// A point plus the space it is in.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct Located {
    /// `[x, y]`, numbers or expressions over variables.
    pub at: Point,
    /// `"canvas"` (default) or an axes id.
    pub space: Option<String>,
}

// ---------------------------------------------------------------- Color

/// A palette role (`primary`, `accent`, `warn`, `muted`, `a`, `b`, `c` ...) or a hex value like `#58c4dd`.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, JsonSchema)]
#[serde(transparent)]
pub struct Color(pub String);

pub type Palette = BTreeMap<String, String>;

pub fn default_palette() -> Palette {
    [
        ("primary", "#e8eaed"),
        ("accent", "#ffd166"),
        ("warn", "#ff8a65"),
        ("muted", "#c9ced6"),
        ("good", "#81c784"),
        ("bad", "#ef5350"),
        ("a", "#58c4dd"),
        ("b", "#81c784"),
        ("c", "#ffb74d"),
        ("d", "#ba68c8"),
        ("e", "#4fc3f7"),
        ("f", "#f06292"),
    ]
    .iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect()
}

/// Normalise `#rgb`, `#rrggbb` or `#rrggbbaa` to lowercase long form.
pub fn parse_hex(s: &str) -> Option<String> {
    let h = s.strip_prefix('#')?;
    if !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    match h.len() {
        3 => Some(format!("#{}", h.chars().flat_map(|c| [c, c]).collect::<String>().to_lowercase())),
        6 | 8 => Some(s.to_lowercase()),
        _ => None,
    }
}

impl Color {
    pub fn resolve(&self, pal: &Palette) -> Result<String> {
        let s = self.0.trim();
        if s.starts_with('#') {
            return parse_hex(s).ok_or_else(|| ToolError(format!("bad hex colour `{s}` (use #rgb or #rrggbb)")));
        }
        pal.get(s).cloned().ok_or_else(|| {
            let roles: Vec<&str> = pal.keys().map(|k| k.as_str()).collect();
            ToolError(format!("unknown colour `{s}` (palette roles: {}; or a hex value like #58c4dd)", roles.join(", ")))
        })
    }
}

// ---------------------------------------------------------------- Time

/// Seconds, or `"after:<id>"`, `"with:<id>"`, `"end"`, each optionally followed by an offset in seconds:
/// `"after:b3+0.5"`, `"with:draw_sin-0.2"`, `"end+1"`.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum Time {
    Seconds(f64),
    Ref(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum TimeSpec {
    At(f64),
    After(String),
    With(String),
    End,
}

impl Time {
    /// Split a trailing `+<seconds>` / `-<seconds>` off a reference: ("after:b3", 0.5).
    fn split_offset(r: &str) -> (String, f64) {
        let r = r.trim();
        if r.parse::<f64>().is_ok() {
            return (r.to_string(), 0.0);
        }
        if let Some(i) = r.rfind(['+', '-']) {
            if let Ok(v) = r[i + 1..].trim().parse::<f64>() {
                if i > 0 && v.is_finite() {
                    let sign = if r.as_bytes()[i] == b'-' { -1.0 } else { 1.0 };
                    return (r[..i].trim().to_string(), sign * v);
                }
            }
        }
        (r.to_string(), 0.0)
    }

    pub fn spec(&self) -> Result<TimeSpec> {
        match self {
            Time::Ref(r) if Time::split_offset(r).1 != 0.0 => Time::Ref(Time::split_offset(r).0).spec(),
            Time::Seconds(s) if s.is_finite() && *s >= 0.0 => Ok(TimeSpec::At(*s)),
            Time::Seconds(s) => Err(ToolError(format!("time {s} must be a number of seconds >= 0"))),
            Time::Ref(r) => {
                let r = r.trim();
                if r == "end" {
                    Ok(TimeSpec::End)
                } else if let Some(id) = r.strip_prefix("after:") {
                    Ok(TimeSpec::After(id.to_string()))
                } else if let Some(id) = r.strip_prefix("with:") {
                    Ok(TimeSpec::With(id.to_string()))
                } else if let Ok(v) = r.parse::<f64>() {
                    Time::Seconds(v).spec()
                } else {
                    Err(ToolError(format!("bad time `{r}` (use seconds, \"after:<id>\", \"with:<id>\" or \"end\", optionally with an offset like \"after:b3+0.5\")")))
                }
            }
        }
    }

    /// Seconds in `scene`'s timeline. `after:id` is when the last action on `id` ends,
    /// `with:id` when the first one starts, `end` when everything has ended.
    pub fn resolve(&self, scene: &Value) -> Result<f64> {
        if let Time::Ref(r) = self {
            let (base, off) = Time::split_offset(r);
            if off != 0.0 {
                let t = Time::Ref(base).resolve(scene)? + off;
                if t.is_nan() || t < -1e-9 {
                    return Err(ToolError(format!("time `{}` is before the start of the scene ({t:.2} s)", r.trim())));
                }
                return Ok(t.max(0.0));
            }
        }
        let spans = |id: &str| -> Result<Vec<(f64, f64)>> {
            // an action id, or a tag (move, beat, sequence ...), wins over an object id
            let named = crate::scene::actions_named(scene, id);
            if !named.is_empty() {
                let tl = arr(scene, "timeline");
                return Ok(named.into_iter().map(|i| action_span(&tl[i])).collect());
            }
            if find_object(scene, id).is_none() {
                return Err(ToolError(format!("unknown id `{id}` in time (use an action id from timeline_list, a beat id, or an object id)")));
            }
            let v: Vec<_> = arr(scene, "timeline").iter().filter(|a| action_target(a) == Some(id)).map(action_span).collect();
            if v.is_empty() {
                Err(ToolError(format!("`{id}` has no animation yet, so its time is undefined")))
            } else {
                Ok(v)
            }
        };
        Ok(match self.spec()? {
            TimeSpec::At(s) => s,
            TimeSpec::After(id) => spans(&id)?.iter().map(|s| s.1).fold(0.0, f64::max),
            TimeSpec::With(id) => spans(&id)?.iter().map(|s| s.0).fold(f64::INFINITY, f64::min),
            TimeSpec::End => arr(scene, "timeline").iter().map(|a| action_span(a).1).fold(0.0, f64::max),
        })
    }
}

// ---------------------------------------------------------------- Anchor

/// `center | top | bottom | left | right | start | end | mid | vertex:<i> | at_x:<x>`
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, JsonSchema)]
#[serde(transparent)]
pub struct AnchorArg(pub String);

#[derive(Debug, Clone, PartialEq)]
pub enum Anchor {
    Center,
    Top,
    Bottom,
    Left,
    Right,
    Start,
    End,
    Mid,
    Vertex(usize),
    AtX(f64),
}

impl AnchorArg {
    pub fn parse(&self) -> Result<Anchor> {
        let s = self.0.trim();
        Ok(match s {
            "center" => Anchor::Center,
            "top" => Anchor::Top,
            "bottom" => Anchor::Bottom,
            "left" => Anchor::Left,
            "right" => Anchor::Right,
            "start" => Anchor::Start,
            "end" => Anchor::End,
            "mid" => Anchor::Mid,
            _ => {
                if let Some(i) = s.strip_prefix("vertex:") {
                    Anchor::Vertex(i.trim().parse().map_err(|_| ToolError(format!("bad anchor `{s}`: vertex index must be a whole number")))?)
                } else if let Some(x) = s.strip_prefix("at_x:") {
                    let v: f64 = x.trim().parse().map_err(|_| ToolError(format!("bad anchor `{s}`: at_x needs a number")))?;
                    Anchor::AtX(v)
                } else {
                    return Err(ToolError(format!(
                        "unknown anchor `{s}` (center, top, bottom, left, right, start, end, mid, vertex:<i>, at_x:<x>)"
                    )));
                }
            }
        })
    }
}

// ---------------------------------------------------------------- Style and common args

/// Line pattern: `true`, a name such as `"dashed"`, or a `[dash, gap]` list.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum Dash {
    Flag(bool),
    Name(String),
    Pattern(Vec<f64>),
}

impl Dash {
    /// The engine's `[on, off]` pair; `None` means "solid" (remove the dash).
    pub fn pair(&self) -> Result<Option<[f64; 2]>> {
        match self {
            Dash::Flag(true) => Ok(Some([8.0, 6.0])),
            Dash::Flag(false) => Ok(None),
            Dash::Name(n) => match n.as_str() {
                "dashed" | "dash" => Ok(Some([8.0, 6.0])),
                "dotted" | "dot" => Ok(Some([2.0, 6.0])),
                "solid" | "none" => Ok(None),
                o => Err(ToolError(format!("unknown dash `{o}` (dashed, dotted, solid, true, false or [on, off])"))),
            },
            Dash::Pattern(p) if p.len() == 2 && p[0] > 0.0 && p[1] >= 0.0 && p.iter().all(|x| x.is_finite()) => Ok(Some([p[0], p[1]])),
            Dash::Pattern(_) => Err(ToolError("dash pattern must be [on, off] with on > 0 and off >= 0".into())),
        }
    }
}

/// The classic 2D style fields; `StyleArgs` adds the 2.5D look on top (see `look`).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct StyleBase {
    color: Option<Color>,
    width: Option<f32>,
    opacity: Option<f32>,
    fill: Option<Color>,
    fill_opacity: Option<f32>,
    dash: Option<Dash>,
}

/// Object style. In JSON: a preset name (`"raised"`, `"none"` removes the 2.5D look), or an object with the classic
/// fields plus the 2.5D look fields (`preset`, `border`, `gradient`, `shadow`, `extrude`, `corner_radius`, `highlight`;
/// `null` clears one).
#[derive(Debug, Clone, Default)]
pub struct StyleArgs {
    pub color: Option<Color>,
    /// Stroke width in scene units (>= 0). 0 draws no outline, so a filled shape is fill only.
    pub width: Option<f32>,
    /// 0..1
    pub opacity: Option<f32>,
    pub fill: Option<Color>,
    /// 0..1
    pub fill_opacity: Option<f32>,
    pub dash: Option<Dash>,
    /// 2.5D look fields as given (validated); `null` values clear.
    pub look: Map<String, Value>,
}

pub const STYLE_KEYS: [&str; 7] = ["color", "width", "opacity", "fill", "fill_opacity", "dash", "style"];

impl<'de> Deserialize<'de> for StyleArgs {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        use serde::de::Error;
        let mut m = match Value::deserialize(d)? {
            Value::String(p) => Map::from_iter([("preset".to_string(), Value::String(p))]),
            Value::Object(m) => m,
            _ => return Err(D::Error::custom("style must be a preset name (flat, soft, raised, extruded, glass) or an object of style fields")),
        };
        let all: Vec<&str> = ["color", "width", "opacity", "fill", "fill_opacity", "dash"].into_iter().chain(crate::look::LOOK_KEYS).collect();
        if let Some(k) = m.keys().find(|k| !all.contains(&k.as_str())) {
            return Err(D::Error::custom(crate::look::bad_key("style field", k, &all).0));
        }
        let mut look = Map::new();
        for k in crate::look::LOOK_KEYS {
            if let Some(v) = m.shift_remove(k) {
                look.insert(k.to_string(), v);
            }
        }
        crate::look::check_look(&look).map_err(|e| D::Error::custom(e.0))?;
        let b = StyleBase::deserialize(Value::Object(m)).map_err(D::Error::custom)?;
        Ok(StyleArgs { color: b.color, width: b.width, opacity: b.opacity, fill: b.fill, fill_opacity: b.fill_opacity, dash: b.dash, look })
    }
}

impl Serialize for StyleArgs {
    fn serialize<S: serde::Serializer>(&self, ser: S) -> std::result::Result<S::Ok, S::Error> {
        let b = StyleBase { color: self.color.clone(), width: self.width, opacity: self.opacity, fill: self.fill.clone(), fill_opacity: self.fill_opacity, dash: self.dash.clone() };
        let Value::Object(mut m) = serde_json::to_value(b).map_err(serde::ser::Error::custom)? else { unreachable!() };
        m.extend(self.look.clone());
        Value::Object(m).serialize(ser)
    }
}

impl JsonSchema for StyleArgs {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "StyleArgs".into()
    }
    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let part = |fields: &str| serde_json::json!({"type": ["object", "null"], "description": format!("fields: {fields}; null removes it")});
        schemars::json_schema!({
            "description": "A preset name (flat, soft, raised, extruded, glass; none removes the 2.5D look) or an object: colour/width/opacity/fill/fill_opacity/dash plus the 2.5D look (preset, border, gradient, shadow, extrude, corner_radius, highlight). null clears a look field.",
            "anyOf": [
                {"type": "string", "enum": ["flat", "soft", "raised", "extruded", "glass", "none"]},
                {"type": "object", "additionalProperties": false, "properties": {
                    "color": {"type": ["string", "null"]},
                    "width": {"type": ["number", "null"], "description": "Stroke width in scene units (>= 0)."},
                    "opacity": {"type": ["number", "null"], "description": "0..1"},
                    "fill": {"type": ["string", "null"]},
                    "fill_opacity": {"type": ["number", "null"], "description": "0..1"},
                    "dash": {"description": "true, a name, or [dash, gap]"},
                    "preset": {"type": ["string", "null"], "enum": ["flat", "soft", "raised", "extruded", "glass", "none", null]},
                    "border": part("color, width"),
                    "gradient": part("kind (linear|radial), angle (deg), stops (2-3 colours)"),
                    "shadow": part("dx, dy, blur, color, opacity"),
                    "extrude": part("depth, angle (deg), side_shade (0..1)"),
                    "corner_radius": {"type": ["number", "null"], "description": "Polygon corner radius in px."},
                    "highlight": part("color, opacity, width")
                }}
            ]
        })
    }
}

impl StyleArgs {
    /// The fields to write, resolved and validated, in a stable order.
    pub fn to_fields(&self, pal: &Palette) -> Result<Vec<(&'static str, Value)>> {
        let mut out: Vec<(&'static str, Value)> = Vec::new();
        if let Some(c) = &self.color {
            out.push(("color", Value::from(c.resolve(pal)?)));
        }
        if let Some(w) = self.width {
            if !(w >= 0.0 && w.is_finite()) {
                return Err(ToolError(format!("width {w} must be >= 0 (0 = no outline)")));
            }
            out.push(("width", Value::from(w as f64)));
        }
        for (k, v) in [("opacity", self.opacity), ("fill_opacity", self.fill_opacity)] {
            if let Some(v) = v {
                if !(0.0..=1.0).contains(&v) {
                    return Err(ToolError(format!("{k} {v} must be between 0 and 1")));
                }
                if k == "opacity" {
                    // the engine stores opacity as an expression over variables
                    out.push((k, Value::from(fmt_num((v as f64 * 1e4).round() / 1e4))));
                } else {
                    out.push((k, Value::from(v as f64)));
                }
            }
        }
        if let Some(c) = &self.fill {
            out.push(("fill", Value::from(c.resolve(pal)?)));
        }
        if let Some(d) = &self.dash {
            out.push(("dash", match d.pair()? {
                Some(p) => serde_json::json!([p[0], p[1]]),
                None => Value::Null,
            }));
        }
        if !self.look.is_empty() {
            let mut tmp = Map::new();
            if crate::look::apply_look(&mut tmp, &self.look, pal)? {
                out.push(("style", tmp.remove("style").unwrap_or(Value::Null)));
            }
        }
        out.sort_by_key(|(k, _)| STYLE_KEYS.iter().position(|s| s == k).unwrap_or(99));
        Ok(out)
    }

    pub fn is_empty(&self) -> bool {
        self.color.is_none() && self.width.is_none() && self.opacity.is_none() && self.fill.is_none() && self.fill_opacity.is_none() && self.dash.is_none() && self.look.is_empty()
    }

    pub fn apply(&self, obj: &mut Map<String, Value>, pal: &Palette) -> Result<Vec<&'static str>> {
        let mut f = self.to_fields(pal)?;
        let mut keys: Vec<&'static str> = f.iter().map(|(k, _)| *k).filter(|k| *k != "style").collect();
        f.retain(|(k, _)| *k != "style");
        if !self.look.is_empty() {
            crate::look::apply_look(obj, &self.look, pal)?;
            keys.push("style");
        }
        for (k, v) in f {
            if v.is_null() {
                obj.shift_remove(k);
            } else {
                obj.insert(k.to_string(), v);
            }
        }
        Ok(keys)
    }
}

/// The optional arguments every creating tool shares.
#[derive(Debug, Clone, Default, Deserialize, Serialize, JsonSchema)]
pub struct CommonArgs {
    /// Wanted id; generated (`pt1`, `seg2` ...) when absent.
    pub id: Option<String>,
    /// Friendly name shown in the UI.
    pub label: Option<String>,
    pub style: Option<StyleArgs>,
    /// Id of a group to add the object to.
    pub group: Option<String>,
}

impl CommonArgs {
    pub fn check(&self) -> Result<()> {
        if let Some(id) = &self.id {
            check_id(id)?;
        }
        Ok(())
    }
}
