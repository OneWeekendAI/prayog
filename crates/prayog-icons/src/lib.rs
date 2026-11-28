//! SVG to icon path data. `parse_svg` runs the SVG through `usvg` (which resolves `use`, groups, transforms, basic shapes,
//! styles and percentages) and flattens the result into a list of paths in one coordinate system:
//! absolute `M L Q C Z` data, the fill and/or stroke each path was drawn with, stroke width, cap and join.
//!
//! Colours are `#rrggbb` or the word `currentColor` (the icon takes the colour of the object that shows it).
//! A monochrome black icon (the SVG default when nothing is specified) is treated as `currentColor` too.
//!
//! No file system, network, fonts or images: text and raster images are dropped (with a warning). The crate builds for wasm32.
use serde::{Deserialize, Serialize};
use usvg::tiny_skia_path::PathSegment;

/// Largest SVG text accepted (bytes).
pub const MAX_SVG_BYTES: usize = 1_000_000;
/// Largest total path data kept (characters).
pub const MAX_PATH_CHARS: usize = 400_000;
/// Marks `currentColor` through usvg (which resolves it to a real colour); mapped back afterwards.
const SENTINEL: [u8; 3] = [0xfe, 0x01, 0xfd];
const SENTINEL_HEX: &str = "#fe01fd";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IconPath {
    /// Absolute path data using only M L Q C Z, in view box units.
    pub d: String,
    /// `#rrggbb` or `currentColor`; absent = not filled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<String>,
    /// `#rrggbb` or `currentColor`; absent = not stroked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke: Option<String>,
    /// Stroke width in view box units.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub stroke_width: f32,
    /// `butt` | `round` | `square`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cap: Option<String>,
    /// `miter` | `round` | `bevel`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub join: Option<String>,
    /// Combined opacity of the path (1 = opaque).
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub opacity: f32,
    /// Fill rule `evenodd` (default nonzero).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub evenodd: bool,
}

fn one() -> f32 {
    1.0
}
fn is_one(v: &f32) -> bool {
    *v == 1.0
}
fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IconData {
    /// `[x, y, w, h]`; always `[0, 0, w, h]` (usvg applies the SVG's own view box).
    pub view_box: [f32; 4],
    pub paths: Vec<IconPath>,
    /// Things that were dropped or approximated (gradients, clips, masks, filters, dashes, text, images).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

fn n(v: f32) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" || s.is_empty() { "0".into() } else { s.into() }
}

fn color(c: usvg::Color) -> String {
    if [c.red, c.green, c.blue] == SENTINEL {
        "currentColor".into()
    } else {
        format!("#{:02x}{:02x}{:02x}", c.red, c.green, c.blue)
    }
}

struct Walk {
    paths: Vec<IconPath>,
    warnings: Vec<String>,
    chars: usize,
}

impl Walk {
    fn warn(&mut self, w: &str) {
        if !self.warnings.iter().any(|x| x == w) {
            self.warnings.push(w.to_string());
        }
    }

    fn paint(&mut self, p: &usvg::Paint) -> Option<String> {
        match p {
            usvg::Paint::Color(c) => Some(color(*c)),
            usvg::Paint::LinearGradient(g) => {
                self.warn("gradient paint replaced by its first stop colour");
                g.stops().first().map(|s| color(s.color()))
            }
            usvg::Paint::RadialGradient(g) => {
                self.warn("gradient paint replaced by its first stop colour");
                g.stops().first().map(|s| color(s.color()))
            }
            usvg::Paint::Pattern(_) => {
                self.warn("pattern paint is not supported and was dropped");
                None
            }
        }
    }

    fn group(&mut self, g: &usvg::Group, opacity: f32) {
        if g.clip_path().is_some() {
            self.warn("clip-path ignored (the shape is drawn unclipped)");
        }
        if g.mask().is_some() {
            self.warn("mask ignored");
        }
        if !g.filters().is_empty() {
            self.warn("filter ignored");
        }
        let op = opacity * g.opacity().get();
        for node in g.children() {
            match node {
                usvg::Node::Group(c) => self.group(c, op),
                usvg::Node::Path(p) => self.path(p, op),
                usvg::Node::Image(_) => self.warn("raster/embedded image dropped"),
                #[allow(unreachable_patterns)]
                _ => self.warn("text dropped (convert text to outlines first)"),
            }
        }
    }

    fn path(&mut self, p: &usvg::Path, op: f32) {
        if !p.is_visible() {
            return;
        }
        let ts = p.abs_transform();
        let Some(data) = p.data().clone().transform(ts) else { return };
        let fill = p.fill().and_then(|f| self.paint(f.paint()).map(|c| (c, f.opacity().get(), f.rule())));
        let stroke = p.stroke().and_then(|s| {
            if s.dasharray().is_some() {
                self.warn("stroke dashes are not supported and were drawn solid");
            }
            self.paint(s.paint()).map(|c| (c, s.opacity().get(), s.width().get(), s.linecap(), s.linejoin()))
        });
        if fill.is_none() && stroke.is_none() {
            return;
        }
        let mut d = String::new();
        for seg in data.segments() {
            match seg {
                PathSegment::MoveTo(a) => d.push_str(&format!("M{} {}", n(a.x), n(a.y))),
                PathSegment::LineTo(a) => d.push_str(&format!("L{} {}", n(a.x), n(a.y))),
                PathSegment::QuadTo(a, b) => d.push_str(&format!("Q{} {} {} {}", n(a.x), n(a.y), n(b.x), n(b.y))),
                PathSegment::CubicTo(a, b, c) => d.push_str(&format!("C{} {} {} {} {} {}", n(a.x), n(a.y), n(b.x), n(b.y), n(c.x), n(c.y))),
                PathSegment::Close => d.push('Z'),
            }
        }
        if d.is_empty() {
            return;
        }
        self.chars += d.len();
        let scale = (ts.sx * ts.sy - ts.kx * ts.ky).abs().sqrt();
        let (stroke_c, sw, cap, join, so) = match &stroke {
            Some((c, so, w, cap, join)) => (
                Some(c.clone()),
                w * scale,
                Some(match cap {
                    usvg::LineCap::Butt => "butt",
                    usvg::LineCap::Round => "round",
                    usvg::LineCap::Square => "square",
                }
                .to_string()),
                Some(match join {
                    usvg::LineJoin::Round => "round",
                    usvg::LineJoin::Bevel => "bevel",
                    _ => "miter",
                }
                .to_string()),
                *so,
            ),
            None => (None, 0.0, None, None, 1.0),
        };
        let (fill_c, fo, rule) = match &fill {
            Some((c, fo, r)) => (Some(c.clone()), *fo, *r == usvg::FillRule::EvenOdd),
            None => (None, 1.0, false),
        };
        // one opacity per path: the fill's when filled, else the stroke's (a path with both at different values is rare)
        let own = if fill_c.is_some() { fo } else { so };
        self.paths.push(IconPath { d, fill: fill_c, stroke: stroke_c, stroke_width: sw, cap, join, opacity: (op * own).clamp(0.0, 1.0), evenodd: rule });
    }
}

fn contains_ci(hay: &str, needle: &str) -> bool {
    hay.to_ascii_lowercase().contains(needle)
}

/// Import SVG text. Errors are readable sentences naming the problem.
pub fn parse_svg(svg: &str) -> Result<IconData, String> {
    if svg.len() > MAX_SVG_BYTES {
        return Err(format!("SVG is {} bytes; the limit is {MAX_SVG_BYTES}", svg.len()));
    }
    if !contains_ci(svg, "<svg") {
        return Err("not an SVG: no <svg> element found".into());
    }
    // usvg resolves `currentColor` to the `color` attribute (black); swap in a marker so it survives
    let mut src = String::with_capacity(svg.len());
    let lower = svg.to_ascii_lowercase();
    let mut last = 0;
    while let Some(i) = lower[last..].find("currentcolor") {
        src.push_str(&svg[last..last + i]);
        src.push_str(SENTINEL_HEX);
        last += i + "currentcolor".len();
    }
    src.push_str(&svg[last..]);
    let opt = usvg::Options::default();
    let tree = usvg::Tree::from_str(&src, &opt).map_err(|e| format!("cannot read SVG: {e}"))?;
    let size = tree.size();
    let mut w = Walk { paths: Vec::new(), warnings: Vec::new(), chars: 0 };
    for (tag, msg) in [("<image", "raster/embedded image dropped"), ("<text", "text dropped (convert text to outlines first)"), ("<foreignobject", "foreignObject dropped"), ("<script", "script dropped")] {
        if contains_ci(svg, tag) {
            w.warn(msg);
        }
    }
    w.group(tree.root(), 1.0);
    if w.paths.is_empty() {
        return Err("the SVG has nothing drawable: only paths, shapes and groups with a fill or stroke are supported (text, images and filters are not)".into());
    }
    if w.chars > MAX_PATH_CHARS {
        return Err(format!("the SVG is too detailed ({} characters of path data; the limit is {MAX_PATH_CHARS}); simplify it first", w.chars));
    }
    // a monochrome black icon is "unstyled": let it take the object's colour
    let all: Vec<&str> = w.paths.iter().flat_map(|p| p.fill.iter().chain(p.stroke.iter())).map(|s| s.as_str()).collect();
    if all.iter().all(|c| *c == "#000000" || *c == "currentColor") {
        for p in &mut w.paths {
            for c in p.fill.iter_mut().chain(p.stroke.iter_mut()) {
                *c = "currentColor".into();
            }
        }
    }
    Ok(IconData { view_box: [0.0, 0.0, size.width(), size.height()], paths: w.paths, warnings: w.warnings })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LUCIDE_HEART: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M19 14c1.49-1.46 3-3.21 3-5.5A5.5 5.5 0 0 0 16.5 3c-1.76 0-3 .5-4.5 2-1.5-1.5-2.74-2-4.5-2A5.5 5.5 0 0 0 2 8.5c0 2.3 1.5 4.05 3 5.5l7 7Z"/></svg>"#;

    #[test]
    fn stroke_icon_keeps_stroke_width_cap_join_and_current_colour() {
        let i = parse_svg(LUCIDE_HEART).unwrap();
        assert_eq!(i.view_box, [0.0, 0.0, 24.0, 24.0]);
        assert_eq!(i.paths.len(), 1);
        let p = &i.paths[0];
        assert_eq!(p.fill, None);
        assert_eq!(p.stroke.as_deref(), Some("currentColor"));
        assert_eq!(p.stroke_width, 2.0);
        assert_eq!(p.cap.as_deref(), Some("round"));
        assert_eq!(p.join.as_deref(), Some("round"));
        assert!(p.d.starts_with('M') && p.d.ends_with('Z'));
    }

    #[test]
    fn shapes_groups_and_transforms_become_paths_in_one_space() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><g transform="translate(50 0) scale(2)" fill="#ff0000"><rect x="1" y="2" width="10" height="5"/><circle cx="20" cy="20" r="5" fill="#00ff00"/></g><polyline points="0,0 10,10 20,0" fill="none" stroke="#0000ff" stroke-width="3"/></svg>"##;
        let i = parse_svg(svg).unwrap();
        assert_eq!(i.paths.len(), 3);
        assert_eq!(i.paths[0].fill.as_deref(), Some("#ff0000"));
        assert_eq!(i.paths[0].d, "M52 4L72 4L72 14L52 14Z");
        assert_eq!(i.paths[1].fill.as_deref(), Some("#00ff00"));
        assert_eq!(i.paths[2].stroke.as_deref(), Some("#0000ff"));
        assert_eq!(i.paths[2].stroke_width, 3.0);
        assert!(i.paths[2].d.starts_with("M0 0L10 10L20 0"));
    }

    #[test]
    fn stroke_width_follows_the_transform_scale() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><g transform="scale(3)"><path d="M0 0L1 1" stroke="#123456" stroke-width="2"/></g></svg>"##;
        assert_eq!(parse_svg(svg).unwrap().paths[0].stroke_width, 6.0);
    }

    #[test]
    fn black_default_fill_becomes_current_colour_but_multicolour_keeps_colours() {
        let mono = parse_svg(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><path d="M0 0H10V10Z"/></svg>"#).unwrap();
        assert_eq!(mono.paths[0].fill.as_deref(), Some("currentColor"));
        let multi = parse_svg(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><path d="M0 0H10V10Z"/><path fill="#f00" d="M0 0H5V5Z"/></svg>"##).unwrap();
        assert_eq!(multi.paths[0].fill.as_deref(), Some("#000000"));
        assert_eq!(multi.paths[1].fill.as_deref(), Some("#ff0000"));
    }

    #[test]
    fn evenodd_opacity_and_gradient_warning() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><defs><linearGradient id="g"><stop offset="0" stop-color="#ff0000"/><stop offset="1" stop-color="#0000ff"/></linearGradient></defs><g opacity="0.5"><path fill-rule="evenodd" fill="url(#g)" fill-opacity="0.5" d="M0 0H10V10H0Z"/></g></svg>"##;
        let i = parse_svg(svg).unwrap();
        assert!(i.paths[0].evenodd);
        assert_eq!(i.paths[0].fill.as_deref(), Some("#ff0000"));
        assert!((i.paths[0].opacity - 0.25).abs() < 1e-3);
        assert!(i.warnings.iter().any(|w| w.contains("gradient")));
    }

    #[test]
    fn undrawable_input_gets_a_clear_error() {
        assert!(parse_svg("hello").unwrap_err().contains("not an SVG"));
        assert!(parse_svg("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 1 1\"><text>hi</text></svg>").unwrap_err().contains("nothing drawable"));
        assert!(parse_svg("<svg><path").unwrap_err().contains("cannot read SVG"));
        assert!(parse_svg(&format!("<svg>{}</svg>", " ".repeat(MAX_SVG_BYTES))).unwrap_err().contains("limit"));
    }

    #[test]
    fn data_round_trips_through_json() {
        let i = parse_svg(LUCIDE_HEART).unwrap();
        let back: IconData = serde_json::from_str(&serde_json::to_string(&i).unwrap()).unwrap();
        assert_eq!(i, back);
    }
}
