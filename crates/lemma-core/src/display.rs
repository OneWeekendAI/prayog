use serde::{Deserialize, Serialize};

/// One drawable primitive in scene pixel space (viewport units, y down).
///
/// `Debug` is hand-written so that an absent `fx` prints exactly as before the 2.5D effects existed
/// (the golden frame digests hash the `Debug` text).
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Item {
    Path {
        #[serde(default, skip_serializing_if = "String::is_empty")]
        id: String,
        points: Vec<[f32; 2]>,
        stroke: String,
        width: f32,
        opacity: f32,
        closed: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        fill: Option<String>,
        /// Opacity of the fill; falls back to `opacity` when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fill_opacity: Option<f32>,
        /// Dash pattern `[on, off]` in scene px along the stroke.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dash: Option<[f32; 2]>,
        /// Renderer-side effects (border, gradient fill, drop shadow).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fx: Option<Fx>,
    },
    Circle {
        #[serde(default, skip_serializing_if = "String::is_empty")]
        id: String,
        c: [f32; 2],
        r: f32,
        fill: String,
        opacity: f32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fx: Option<Fx>,
    },
    Text {
        #[serde(default, skip_serializing_if = "String::is_empty")]
        id: String,
        pos: [f32; 2],
        text: String,
        size: f32,
        color: String,
        align: String,
        opacity: f32,
        /// Rotation in radians (clockwise on screen) about `pos`.
        #[serde(default, skip_serializing_if = "is_zero")]
        rotate: f32,
        /// Typewriter reveal: draw only the first `shown` characters, aligned as the full text.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        shown: Option<u32>,
    },
    /// One typeset math shape (a glyph outline or a rule) filled with `fill`. `d` is absolute
    /// SVG path data in scene px using only M L Q C Z; `node` is the `MathAst` node id.
    Shape {
        #[serde(default, skip_serializing_if = "String::is_empty")]
        id: String,
        node: u32,
        d: String,
        fill: String,
        opacity: f32,
        /// Outline drawn over the fill (icons); absent = fill only. `fill` of `none` or empty = stroke only.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stroke: Option<ShapeStroke>,
        /// Fill rule: even-odd instead of non-zero.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        evenodd: bool,
        /// Renderer-side effects (border, gradient fill, drop shadow), set by an object's `style`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fx: Option<Fx>,
    },
}

/// Stroke of an `Item::Shape`: colour, width (scene px), `cap` (`butt` | `round` | `square`), `join` (`miter` | `round` | `bevel`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShapeStroke {
    pub color: String,
    pub width: f32,
    pub cap: String,
    pub join: String,
}

/// True when a shape's `fill` means "not filled".
pub fn no_fill(fill: &str) -> bool {
    fill.is_empty() || fill == "none"
}

/// Effects a renderer applies to a filled item. Colours are explicit; opacities multiply the item's.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Fx {
    /// Outline drawn over the fill (replaces the item's own stroke).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border: Option<Border>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gradient: Option<Gradient>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shadow: Option<Shadow>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Border {
    pub color: String,
    pub width: f32,
}

/// Gradient fill over the item's bounding box. `kind` is `linear` or `radial`.
/// Linear: `angle` in degrees, 0 = left to right, 90 = top to bottom; stop 0 is at the start of the
/// bounding box projection. Radial: stop 0 at the box centre, stop 1 at the half diagonal.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Gradient {
    pub kind: String,
    #[serde(default)]
    pub angle: f32,
    pub stops: Vec<GradStop>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GradStop {
    pub at: f32,
    pub color: String,
}

/// Drop shadow of the item's silhouette: offset (px), gaussian-like blur radius (px), colour, opacity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Shadow {
    pub dx: f32,
    pub dy: f32,
    pub blur: f32,
    pub color: String,
    pub opacity: f32,
}

impl std::fmt::Debug for Item {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Item::Path { id, points, stroke, width, opacity, closed, fill, fill_opacity, dash, fx } => {
                let mut d = f.debug_struct("Path");
                d.field("id", id).field("points", points).field("stroke", stroke).field("width", width).field("opacity", opacity).field("closed", closed).field("fill", fill).field("fill_opacity", fill_opacity).field("dash", dash);
                if fx.is_some() {
                    d.field("fx", fx);
                }
                d.finish()
            }
            Item::Circle { id, c, r, fill, opacity, fx } => {
                let mut d = f.debug_struct("Circle");
                d.field("id", id).field("c", c).field("r", r).field("fill", fill).field("opacity", opacity);
                if fx.is_some() {
                    d.field("fx", fx);
                }
                d.finish()
            }
            Item::Text { id, pos, text, size, color, align, opacity, rotate, shown } => {
                f.debug_struct("Text").field("id", id).field("pos", pos).field("text", text).field("size", size).field("color", color).field("align", align).field("opacity", opacity).field("rotate", rotate).field("shown", shown).finish()
            }
            Item::Shape { id, node, d, fill, opacity, stroke, evenodd, fx } => {
                let mut s = f.debug_struct("Shape");
                s.field("id", id).field("node", node).field("d", d).field("fill", fill).field("opacity", opacity);
                if stroke.is_some() {
                    s.field("stroke", stroke);
                }
                if *evenodd {
                    s.field("evenodd", evenodd);
                }
                if fx.is_some() {
                    s.field("fx", fx);
                }
                s.finish()
            }
        }
    }
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

pub type DisplayList = Vec<Item>;

impl Item {
    /// Tag this item with the id of the scene object that produced it.
    pub fn set_id(&mut self, new_id: &str) {
        match self {
            Item::Path { id, .. } | Item::Circle { id, .. } | Item::Text { id, .. } | Item::Shape { id, .. } => *id = new_id.to_string(),
        }
    }
}

/// One segment of the path-data subset `Item::Shape` uses (absolute coordinates).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathSeg {
    Move([f32; 2]),
    Line([f32; 2]),
    Quad([f32; 2], [f32; 2]),
    Cubic([f32; 2], [f32; 2], [f32; 2]),
    Close,
}

/// Parse the `M L Q C Z` subset emitted for `Item::Shape`. Anything else yields `None`.
pub fn parse_path(d: &str) -> Option<Vec<PathSeg>> {
    let mut out = Vec::new();
    let mut cmd = ' ';
    let mut nums: Vec<f32> = Vec::new();
    let mut tok = String::new();
    let flush = |tok: &mut String, nums: &mut Vec<f32>| -> Option<()> {
        if !tok.is_empty() {
            nums.push(tok.parse().ok()?);
            tok.clear();
        }
        Some(())
    };
    // `emit` drains complete argument groups for the current command.
    fn emit(cmd: char, nums: &mut Vec<f32>, out: &mut Vec<PathSeg>) {
        let arity = match cmd {
            'M' | 'L' => 2,
            'Q' => 4,
            'C' => 6,
            _ => return,
        };
        while nums.len() >= arity {
            let n: Vec<f32> = nums.drain(..arity).collect();
            out.push(match cmd {
                'L' => PathSeg::Line([n[0], n[1]]),
                'Q' => PathSeg::Quad([n[0], n[1]], [n[2], n[3]]),
                'C' => PathSeg::Cubic([n[0], n[1]], [n[2], n[3]], [n[4], n[5]]),
                _ => PathSeg::Move([n[0], n[1]]),
            });
        }
    }
    for ch in d.chars() {
        match ch {
            'M' | 'L' | 'Q' | 'C' | 'Z' => {
                flush(&mut tok, &mut nums)?;
                emit(cmd, &mut nums, &mut out);
                if !nums.is_empty() {
                    return None;
                }
                cmd = ch;
                if ch == 'Z' {
                    out.push(PathSeg::Close);
                }
            }
            ' ' | ',' | '\n' | '\t' => flush(&mut tok, &mut nums)?,
            '0'..='9' | '.' | '-' | 'e' | 'E' | '+' => tok.push(ch),
            _ => return None,
        }
    }
    flush(&mut tok, &mut nums)?;
    emit(cmd, &mut nums, &mut out);
    if !nums.is_empty() {
        return None;
    }
    Some(out)
}

fn fmt_num(v: f32) -> String {
    let s = format!("{:.2}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" || s.is_empty() { "0".into() } else { s.into() }
}

/// Serialise path segments as compact SVG path data (numbers rounded to 2 decimals).
pub fn write_path(segs: &[PathSeg]) -> String {
    let mut s = String::new();
    let pt = |s: &mut String, p: &[f32; 2], first: bool| {
        if !first {
            s.push(' ');
        }
        s.push_str(&fmt_num(p[0]));
        s.push(' ');
        s.push_str(&fmt_num(p[1]));
    };
    for seg in segs {
        match seg {
            PathSeg::Move(a) => {
                s.push('M');
                pt(&mut s, a, true);
            }
            PathSeg::Line(a) => {
                s.push('L');
                pt(&mut s, a, true);
            }
            PathSeg::Quad(a, b) => {
                s.push('Q');
                pt(&mut s, a, true);
                pt(&mut s, b, false);
            }
            PathSeg::Cubic(a, b, c) => {
                s.push('C');
                pt(&mut s, a, true);
                pt(&mut s, b, false);
                pt(&mut s, c, false);
            }
            PathSeg::Close => s.push('Z'),
        }
    }
    s
}

/// Bounding box `[x0, y0, x1, y1]` of all points (including control points) in path data.
pub fn path_bbox(d: &str) -> Option<[f32; 4]> {
    let mut b: Option<[f32; 4]> = None;
    for seg in parse_path(d)? {
        let pts: &[[f32; 2]] = match &seg {
            PathSeg::Move(a) | PathSeg::Line(a) => std::slice::from_ref(a),
            PathSeg::Quad(a, c) => &[*a, *c],
            PathSeg::Cubic(a, c, e) => &[*a, *c, *e],
            PathSeg::Close => &[],
        };
        for p in pts {
            b = Some(match b {
                None => [p[0], p[1], p[0], p[1]],
                Some(v) => [v[0].min(p[0]), v[1].min(p[1]), v[2].max(p[0]), v[3].max(p[1])],
            });
        }
    }
    b
}

/// Map every point of path data through `f`, re-serialised (used by object transforms).
pub fn map_path(d: &str, f: impl Fn([f32; 2]) -> [f32; 2]) -> String {
    let Some(segs) = parse_path(d) else { return d.to_string() };
    let m: Vec<PathSeg> = segs
        .into_iter()
        .map(|s| match s {
            PathSeg::Move(a) => PathSeg::Move(f(a)),
            PathSeg::Line(a) => PathSeg::Line(f(a)),
            PathSeg::Quad(a, b) => PathSeg::Quad(f(a), f(b)),
            PathSeg::Cubic(a, b, c) => PathSeg::Cubic(f(a), f(b), f(c)),
            PathSeg::Close => PathSeg::Close,
        })
        .collect();
    write_path(&m)
}
