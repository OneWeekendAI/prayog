//! 2.5D style effects (milestone V1a). `StyleSpec` is what a scene stores on an object; presets expand
//! here into explicit values, explicit fields override preset ones. Extrusion, corner radius and the top
//! highlight are geometry built in the core (extra items); border, gradient and shadow become `Fx` on the
//! items for each renderer to draw.
//!
//! Colour fields accept `#rgb`/`#rrggbb` or a relative form resolved against the object's fill colour:
//! `lighter:0.3` (mix toward white) and `darker:0.3` (mix toward black).
use crate::display::{Border, Fx, GradStop, Gradient, Item, Shadow};
use crate::ir::parse_hex_color;
use serde::{Deserialize, Serialize};

pub const PRESETS: [&str; 5] = ["flat", "soft", "raised", "extruded", "glass"];
/// Numeric style values a `style_tween` action can animate.
pub const NUM_PROPS: [&str; 12] = [
    "shadow.dx", "shadow.dy", "shadow.blur", "shadow.opacity", "extrude.depth", "extrude.angle", "extrude.side_shade", "corner_radius", "border.width", "highlight.opacity",
    "highlight.width", "gradient.angle",
];
/// Style colours a `recolor` action with `prop` can animate.
pub const COLOR_PROPS: [&str; 3] = ["border", "shadow", "highlight"];

/// Set one numeric style value by dotted path (see `NUM_PROPS`). The spec should already be `expand`ed.
pub fn set_num(spec: &mut StyleSpec, prop: &str, v: f32) {
    match prop {
        "shadow.dx" => spec.shadow.get_or_insert_with(Default::default).dx = Some(v),
        "shadow.dy" => spec.shadow.get_or_insert_with(Default::default).dy = Some(v),
        "shadow.blur" => spec.shadow.get_or_insert_with(Default::default).blur = Some(v.max(0.0)),
        "shadow.opacity" => spec.shadow.get_or_insert_with(Default::default).opacity = Some(v.clamp(0.0, 1.0)),
        "extrude.depth" => spec.extrude.get_or_insert_with(Default::default).depth = Some(v.max(0.0)),
        "extrude.angle" => spec.extrude.get_or_insert_with(Default::default).angle = Some(v),
        "extrude.side_shade" => spec.extrude.get_or_insert_with(Default::default).side_shade = Some(v.clamp(0.0, 1.0)),
        "corner_radius" => spec.corner_radius = Some(v.max(0.0)),
        "border.width" => spec.border.get_or_insert_with(Default::default).width = Some(v.max(0.0)),
        "highlight.opacity" => spec.highlight.get_or_insert_with(Default::default).opacity = Some(v.clamp(0.0, 1.0)),
        "highlight.width" => spec.highlight.get_or_insert_with(Default::default).width = Some(v.max(0.0)),
        "gradient.angle" => spec.gradient.get_or_insert_with(Default::default).angle = Some(v),
        _ => {}
    }
}

/// The current value of a numeric style prop (preset expanded, engine defaults for unset fields).
pub fn num_value(spec: &StyleSpec, prop: &str) -> f32 {
    let e = expand(spec);
    let (sh, ex, bo, hi, gr) = (e.shadow.unwrap_or_default(), e.extrude.unwrap_or_default(), e.border.unwrap_or_default(), e.highlight.unwrap_or_default(), e.gradient.unwrap_or_default());
    match prop {
        "shadow.dx" => sh.dx.unwrap_or(0.0),
        "shadow.dy" => sh.dy.unwrap_or(4.0),
        "shadow.blur" => sh.blur.unwrap_or(8.0),
        "shadow.opacity" => sh.opacity.unwrap_or(0.4),
        "extrude.depth" => ex.depth.unwrap_or(12.0),
        "extrude.angle" => ex.angle.unwrap_or(45.0),
        "extrude.side_shade" => ex.side_shade.unwrap_or(0.6),
        "corner_radius" => e.corner_radius.unwrap_or(0.0),
        "border.width" => bo.width.unwrap_or(1.5),
        "highlight.opacity" => hi.opacity.unwrap_or(0.5),
        "highlight.width" => hi.width.unwrap_or(2.0),
        "gradient.angle" => gr.angle.unwrap_or(90.0),
        _ => 0.0,
    }
}

/// Set one style colour (`border`, `shadow`, `highlight`).
pub fn set_color(spec: &mut StyleSpec, part: &str, c: String) {
    match part {
        "border" => spec.border.get_or_insert_with(Default::default).color = Some(c),
        "shadow" => spec.shadow.get_or_insert_with(Default::default).color = Some(c),
        "highlight" => spec.highlight.get_or_insert_with(Default::default).color = Some(c),
        _ => {}
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct StyleSpec {
    /// `flat` | `soft` | `raised` | `extruded` | `glass`; explicit fields below override it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border: Option<BorderSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gradient: Option<GradientSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shadow: Option<ShadowSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extrude: Option<ExtrudeSpec>,
    /// Polygon corner radius in px.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corner_radius: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub highlight: Option<HighlightSpec>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct BorderSpec {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct GradientSpec {
    /// `linear` (default) | `radial`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Degrees; 0 = left to right, 90 = top to bottom (default 90).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle: Option<f32>,
    /// 2 to 6 colours (`#rrggbbaa` allowed for a fade), evenly spaced.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stops: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ShadowSpec {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dx: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dy: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blur: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ExtrudeSpec {
    /// Depth in px.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth: Option<f32>,
    /// Direction the back face is displaced, degrees counter-clockwise on screen (45 = up and right).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle: Option<f32>,
    /// Brightness of the side faces relative to the fill (0..1, default 0.6).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side_shade: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct HighlightSpec {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f32>,
    /// Strip width in px.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f32>,
}

fn s(v: &str) -> Option<String> {
    Some(v.to_string())
}

/// The explicit values a preset stands for. Unknown names expand to nothing (like `flat`).
pub fn preset(name: &str) -> StyleSpec {
    let shadow = |dx, dy, blur, opacity| Some(ShadowSpec { dx: Some(dx), dy: Some(dy), blur: Some(blur), color: s("#000000"), opacity: Some(opacity) });
    let border = |color: &str, w| Some(BorderSpec { color: s(color), width: Some(w) });
    let grad = |angle, stops: &[&str]| Some(GradientSpec { kind: s("linear"), angle: Some(angle), stops: Some(stops.iter().map(|x| x.to_string()).collect()) });
    let hl = |op, w| Some(HighlightSpec { color: s("#ffffff"), opacity: Some(op), width: Some(w) });
    match name {
        "soft" => StyleSpec { shadow: shadow(0.0, 5.0, 12.0, 0.35), corner_radius: Some(6.0), ..Default::default() },
        "raised" => StyleSpec {
            shadow: shadow(0.0, 7.0, 12.0, 0.5),
            gradient: grad(90.0, &["lighter:0.22", "darker:0.14"]),
            border: border("darker:0.35", 1.5),
            highlight: hl(0.45, 2.0),
            corner_radius: Some(6.0),
            ..Default::default()
        },
        "extruded" => StyleSpec {
            extrude: Some(ExtrudeSpec { depth: Some(16.0), angle: Some(45.0), side_shade: Some(0.55) }),
            shadow: shadow(6.0, 10.0, 12.0, 0.4),
            border: border("darker:0.4", 1.2),
            highlight: hl(0.35, 2.0),
            ..Default::default()
        },
        "glass" => StyleSpec {
            gradient: grad(55.0, &["lighter:0.55", "lighter:0.1", "darker:0.1"]),
            border: border("lighter:0.7", 1.8),
            highlight: hl(0.6, 2.5),
            shadow: shadow(0.0, 6.0, 14.0, 0.3),
            corner_radius: Some(10.0),
            ..Default::default()
        },
        _ => StyleSpec::default(),
    }
}

/// Merge `over` (explicit) on top of `base` (preset), field by field.
fn merge(base: StyleSpec, over: &StyleSpec) -> StyleSpec {
    macro_rules! m {
        ($b:expr, $o:expr, $($f:ident),*) => {{
            let mut r = $b.clone().unwrap_or_default();
            if let Some(o) = &$o { $( if o.$f.is_some() { r.$f = o.$f.clone(); } )* }
            if $b.is_none() && $o.is_none() { None } else { Some(r) }
        }};
    }
    StyleSpec {
        preset: over.preset.clone(),
        border: m!(base.border, over.border, color, width),
        gradient: m!(base.gradient, over.gradient, kind, angle, stops),
        shadow: m!(base.shadow, over.shadow, dx, dy, blur, color, opacity),
        extrude: m!(base.extrude, over.extrude, depth, angle, side_shade),
        corner_radius: over.corner_radius.or(base.corner_radius),
        highlight: m!(base.highlight, over.highlight, color, opacity, width),
    }
}

/// The spec with its preset expanded (the preset name is kept for display only).
pub fn expand(spec: &StyleSpec) -> StyleSpec {
    match &spec.preset {
        Some(p) => merge(preset(p), spec),
        None => spec.clone(),
    }
}

fn mix(c: [u8; 3], to: f32, k: f32) -> [u8; 3] {
    let k = k.clamp(0.0, 1.0);
    let f = |v: u8| (v as f32 + (to - v as f32) * k).round().clamp(0.0, 255.0) as u8;
    [f(c[0]), f(c[1]), f(c[2])]
}

fn hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// Resolve `lighter:k` / `darker:k` against `base`; anything else is returned unchanged.
pub fn resolve_color(spec: &str, base: &str) -> String {
    let b = parse_hex_color(base).unwrap_or([136, 136, 136]);
    if let Some(k) = spec.strip_prefix("lighter:") {
        return hex(mix(b, 255.0, k.parse().unwrap_or(0.2)));
    }
    if let Some(k) = spec.strip_prefix("darker:") {
        return hex(mix(b, 0.0, k.parse().unwrap_or(0.2)));
    }
    spec.to_string()
}

fn shade(base: &str, k: f32) -> String {
    hex(mix(parse_hex_color(base).unwrap_or([136, 136, 136]), 0.0, 1.0 - k.clamp(0.0, 1.0)))
}

/// Round every corner of a closed polygon with a quadratic arc of tangent length up to `r`.
pub fn round_corners(pts: &[[f32; 2]], r: f32) -> Vec<[f32; 2]> {
    let n = pts.len();
    if n < 3 || r <= 0.0 {
        return pts.to_vec();
    }
    let mut out = Vec::with_capacity(n * 7);
    for i in 0..n {
        let (a, p, b) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
        let (d1, d2) = (dist(a, p), dist(p, b));
        let t = r.min(d1 / 2.0).min(d2 / 2.0);
        if t <= 1e-4 {
            out.push(p);
            continue;
        }
        let s0 = [p[0] + (a[0] - p[0]) / d1 * t, p[1] + (a[1] - p[1]) / d1 * t];
        let s1 = [p[0] + (b[0] - p[0]) / d2 * t, p[1] + (b[1] - p[1]) / d2 * t];
        for k in 0..=6 {
            let u = k as f32 / 6.0;
            let w = [(1.0 - u) * (1.0 - u), 2.0 * u * (1.0 - u), u * u];
            out.push([w[0] * s0[0] + w[1] * p[0] + w[2] * s1[0], w[0] * s0[1] + w[1] * p[1] + w[2] * s1[1]]);
        }
    }
    out
}

fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

fn area(pts: &[[f32; 2]]) -> f32 {
    let n = pts.len();
    (0..n).map(|i| pts[i][0] * pts[(i + 1) % n][1] - pts[(i + 1) % n][0] * pts[i][1]).sum::<f32>() / 2.0
}

/// Outward unit normal of edge a->b for a polygon of signed area `ar` (y down).
fn outward(a: [f32; 2], b: [f32; 2], ar: f32) -> [f32; 2] {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l = (dx * dx + dy * dy).sqrt().max(1e-9);
    // (dy, -dx) points outward when the shoelace area is positive (y down), inward when negative
    let (nx, ny) = (dy / l, -dx / l);
    if ar > 0.0 { [nx, ny] } else { [-nx, -ny] }
}

#[allow(clippy::too_many_arguments)]
fn solid(points: Vec<[f32; 2]>, color: &str, opacity: f32, fx: Option<Fx>) -> Item {
    Item::Path { id: String::new(), points, stroke: color.into(), width: 0.0, opacity, closed: true, fill: Some(color.into()), fill_opacity: Some(opacity), dash: None, fx }
}

struct Resolved {
    border: Option<(Option<String>, f32)>,
    gradient: Option<GradientSpec>,
    shadow: Option<ShadowSpec>,
    extrude: Option<(f32, f32, f32)>,
    radius: f32,
    highlight: Option<(Option<String>, f32, f32)>,
}

fn resolve(spec: &StyleSpec) -> Resolved {
    let e = expand(spec);
    Resolved {
        border: e.border.and_then(|b| {
            let w = b.width.unwrap_or(1.5);
            (w > 0.0).then_some((b.color, w))
        }),
        gradient: e.gradient,
        shadow: e.shadow,
        extrude: e.extrude.and_then(|x| {
            let d = x.depth.unwrap_or(12.0);
            (d > 0.0).then_some((d, x.angle.unwrap_or(45.0), x.side_shade.unwrap_or(0.6)))
        }),
        radius: e.corner_radius.unwrap_or(0.0).max(0.0),
        highlight: e.highlight.and_then(|h| {
            let o = h.opacity.unwrap_or(0.5);
            (o > 0.0).then_some((h.color, o, h.width.unwrap_or(2.0)))
        }),
    }
}

fn fx_for(r: &Resolved, fill: &str, with_border: bool, with_gradient: bool, with_shadow: bool) -> Option<Fx> {
    let border = if with_border {
        r.border.as_ref().map(|(c, w)| Border { color: resolve_color(c.as_deref().unwrap_or("darker:0.35"), fill), width: *w })
    } else {
        None
    };
    let gradient = if with_gradient {
        r.gradient.as_ref().map(|g| {
            let cols: Vec<String> = match &g.stops {
                Some(v) if v.len() >= 2 => v.iter().take(6).map(|c| resolve_color(c, fill)).collect(),
                _ => vec![resolve_color("lighter:0.25", fill), resolve_color("darker:0.18", fill)],
            };
            let n = cols.len();
            Gradient {
                kind: g.kind.clone().unwrap_or_else(|| "linear".into()),
                angle: g.angle.unwrap_or(90.0),
                stops: cols.into_iter().enumerate().map(|(i, color)| GradStop { at: i as f32 / (n - 1) as f32, color }).collect(),
            }
        })
    } else {
        None
    };
    let shadow = if with_shadow {
        r.shadow.as_ref().and_then(|sh| {
            let opacity = sh.opacity.unwrap_or(0.4).clamp(0.0, 1.0);
            (opacity > 0.0).then(|| Shadow {
                dx: sh.dx.unwrap_or(0.0),
                dy: sh.dy.unwrap_or(4.0),
                blur: sh.blur.unwrap_or(8.0).max(0.0),
                color: resolve_color(sh.color.as_deref().unwrap_or("#000000"), fill),
                opacity,
            })
        })
    } else {
        None
    };
    if border.is_none() && gradient.is_none() && shadow.is_none() {
        None
    } else {
        Some(Fx { border, gradient, shadow })
    }
}

/// Apply a style to one object's finished items. `polygon` / `point` say what generated them:
/// polygons get all effects, points (circles) all but corner radius, other kinds only a shadow.
pub fn apply(items: Vec<Item>, spec: &StyleSpec, polygon: bool, point: bool) -> Vec<Item> {
    let r = resolve(spec);
    let full = polygon || point;
    let has_fill = items.iter().any(|i| matches!(i, Item::Path { fill: Some(_), closed: true, points, .. } if points.len() >= 3));
    let mut out = Vec::with_capacity(items.len() + 8);
    for it in items {
        match it {
            Item::Path { id, points, stroke, width, opacity, closed, fill: Some(f), fill_opacity, dash, .. } if full && closed && points.len() >= 3 => {
                let pts = if polygon { round_corners(&points, r.radius) } else { points };
                let fo = fill_opacity.unwrap_or(opacity);
                let mut shadow_on_shape = true;
                if let Some((depth, ang, side)) = r.extrude {
                    shadow_on_shape = false;
                    push_extrusion(&mut out, &pts, &f, fo, depth, ang, side, &r);
                }
                let fx = fx_for(&r, &f, true, true, shadow_on_shape);
                out.push(Item::Path { id, points: pts.clone(), stroke, width, opacity, closed, fill: Some(f.clone()), fill_opacity, dash, fx });
                if let Some((c, ho, hw)) = &r.highlight {
                    push_highlight_polygon(&mut out, &pts, &resolve_color(c.as_deref().unwrap_or("#ffffff"), &f), ho * fo, *hw);
                }
            }
            Item::Path { id, points, stroke, width, opacity, closed, fill: None, fill_opacity, dash, .. } if polygon && closed && points.len() >= 3 && width > 0.0 => {
                // the polygon's outline ring
                if has_fill && r.border.is_some() {
                    continue; // the fill's border replaces it
                }
                let pts = round_corners(&points, r.radius);
                let (stroke, width) = match &r.border {
                    Some((c, w)) => (resolve_color(c.as_deref().unwrap_or("darker:0.35"), &stroke), *w),
                    None => (stroke, width),
                };
                let fx = if has_fill { None } else { fx_for(&r, &stroke, false, false, true) };
                out.push(Item::Path { id, points: pts, stroke, width, opacity, closed, fill: None, fill_opacity, dash, fx });
            }
            Item::Path { id, points, stroke, width, opacity, closed, fill, fill_opacity, dash, fx: _ } => {
                let skip = polygon && has_fill && fill.is_none();
                let fx = if skip { None } else { fx_for(&r, &stroke, false, false, true) };
                out.push(Item::Path { id, points, stroke, width, opacity, closed, fill, fill_opacity, dash, fx });
            }
            Item::Circle { id, c, r: rad, fill, opacity, .. } if point => {
                let mut shadow_on_shape = true;
                if let Some((depth, ang, side)) = r.extrude {
                    shadow_on_shape = false;
                    push_extrusion_circle(&mut out, c, rad, &fill, opacity, depth, ang, side, &r);
                }
                let fx = fx_for(&r, &fill, true, true, shadow_on_shape);
                out.push(Item::Circle { id, c, r: rad, fill: fill.clone(), opacity, fx });
                if let Some((col, ho, hw)) = &r.highlight {
                    let hc = resolve_color(col.as_deref().unwrap_or("#ffffff"), &fill);
                    let rr = (rad - hw * 1.2).max(rad * 0.3);
                    let arc: Vec<[f32; 2]> = (0..=16)
                        .map(|k| {
                            let a = (-140.0 + 100.0 * k as f32 / 16.0).to_radians();
                            [c[0] + rr * a.cos(), c[1] + rr * a.sin()]
                        })
                        .collect();
                    out.push(Item::Path { id: String::new(), points: arc, stroke: hc, width: *hw, opacity: ho * opacity, closed: false, fill: None, fill_opacity: None, dash: None, fx: None });
                }
            }
            Item::Circle { id, c, r: rad, fill, opacity, .. } => {
                let fx = fx_for(&r, &fill, false, false, true);
                out.push(Item::Circle { id, c, r: rad, fill, opacity, fx });
            }
            other => out.push(other),
        }
    }
    out
}

/// Apply a style to an icon's shapes (`Item::Shape`). Border and gradient go on filled shapes only, a shadow on any;
/// the extrusion is the shape's silhouette repeated along the depth direction in the side shade (strokes included),
/// all of it behind all fronts. The top highlight and corner radius do not apply to icons.
pub fn apply_shapes(items: Vec<Item>, spec: &StyleSpec) -> Vec<Item> {
    let r = resolve(spec);
    let mut back: Vec<Item> = Vec::new();
    let mut front: Vec<Item> = Vec::with_capacity(items.len());
    for it in items {
        let Item::Shape { id, node, d, fill, opacity, stroke, evenodd, .. } = it else {
            front.push(it);
            continue;
        };
        let base = crate::icon::base_colour(&fill, &stroke);
        let filled = !crate::display::no_fill(&fill);
        let mut shadow_on_shape = true;
        if let Some((depth, ang, side)) = r.extrude {
            shadow_on_shape = false;
            let a = ang.to_radians();
            let u = [a.cos(), -a.sin()];
            let n = ((depth / 1.5).ceil() as usize).clamp(1, 48);
            for i in (1..=n).rev() {
                let q = depth * i as f32 / n as f32;
                let off = [u[0] * q, u[1] * q];
                back.push(Item::Shape {
                    id: id.clone(),
                    node,
                    d: crate::display::map_path(&d, |p| [p[0] + off[0], p[1] + off[1]]),
                    fill: if filled { shade(&fill, side) } else { fill.clone() },
                    opacity,
                    stroke: stroke.as_ref().map(|s| crate::display::ShapeStroke { color: shade(&s.color, side), ..s.clone() }),
                    evenodd,
                    fx: if i == n { fx_for(&r, &base, false, false, true) } else { None },
                });
            }
        }
        let fx = fx_for(&r, &base, filled, filled, shadow_on_shape);
        front.push(Item::Shape { id, node, d, fill, opacity, stroke, evenodd, fx });
    }
    back.extend(front);
    back
}

#[allow(clippy::too_many_arguments)]
fn push_extrusion(out: &mut Vec<Item>, pts: &[[f32; 2]], fill: &str, op: f32, depth: f32, ang: f32, side: f32, r: &Resolved) {
    let a = ang.to_radians();
    let u = [a.cos(), -a.sin()];
    let d = [u[0] * depth, u[1] * depth];
    let back: Vec<[f32; 2]> = pts.iter().map(|p| [p[0] + d[0], p[1] + d[1]]).collect();
    let base = shade(fill, side);
    // the back face carries the shadow and fills any gaps between side faces
    let shadow_fx = fx_for(r, fill, false, false, true);
    out.push(solid(back.clone(), &base, op, shadow_fx));
    let ar = area(pts);
    let n = pts.len();
    for i in 0..n {
        let (p, q) = (pts[i], pts[(i + 1) % n]);
        let nrm = outward(p, q, ar);
        let facing = nrm[0] * u[0] + nrm[1] * u[1];
        if facing <= 1e-4 {
            continue;
        }
        let k = (side * (0.9 + 0.2 * facing)).min(1.0);
        let quad = vec![p, q, back[(i + 1) % n], back[i]];
        out.push(solid(quad, &shade(fill, k), op, None));
    }
}

#[allow(clippy::too_many_arguments)]
fn push_extrusion_circle(out: &mut Vec<Item>, c: [f32; 2], rad: f32, fill: &str, op: f32, depth: f32, ang: f32, side: f32, r: &Resolved) {
    let a = ang.to_radians();
    let u = [a.cos(), -a.sin()];
    let bc = [c[0] + u[0] * depth, c[1] + u[1] * depth];
    // solid cylinder edge: the swept hull of the circle and its offset copy is the far half of the back
    // circle, the two tangent lines and the near half of the front circle, in one side shade
    let base = shade(fill, (side * 1.05).min(1.0));
    let ua = u[1].atan2(u[0]);
    let n = 24;
    let mut hull = Vec::with_capacity(2 * n + 2);
    for k in 0..=n {
        let t = ua - std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * k as f32 / n as f32;
        hull.push([bc[0] + rad * t.cos(), bc[1] + rad * t.sin()]);
    }
    for k in 0..=n {
        let t = ua + std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * k as f32 / n as f32;
        hull.push([c[0] + rad * t.cos(), c[1] + rad * t.sin()]);
    }
    out.push(solid(hull, &base, op, fx_for(r, fill, false, false, true)));
}

/// A lighter strip just inside the upward-facing edges of a closed polygon.
fn push_highlight_polygon(out: &mut Vec<Item>, pts: &[[f32; 2]], color: &str, opacity: f32, width: f32) {
    let n = pts.len();
    if n < 3 || opacity <= 0.0 || width <= 0.0 {
        return;
    }
    let ar = area(pts);
    let up: Vec<Option<[f32; 2]>> = (0..n)
        .map(|i| {
            let nm = outward(pts[i], pts[(i + 1) % n], ar);
            (nm[1] < -0.35 && dist(pts[i], pts[(i + 1) % n]) > width).then_some(nm)
        })
        .collect();
    let Some(start) = (0..n).find(|&i| up[i].is_none()) else { return };
    // walk runs of consecutive upward edges, beginning after a non-upward edge
    let mut i = 0;
    while i < n {
        let e = (start + 1 + i) % n;
        if up[e].is_none() {
            i += 1;
            continue;
        }
        let mut run: Vec<usize> = Vec::new();
        while i < n && up[(start + 1 + i) % n].is_some() {
            run.push((start + 1 + i) % n);
            i += 1;
        }
        let mut line: Vec<[f32; 2]> = Vec::new();
        for (k, &ei) in run.iter().enumerate() {
            let mut nm = up[ei].unwrap();
            if k > 0 {
                let pv = up[run[k - 1]].unwrap();
                let (sx, sy) = (nm[0] + pv[0], nm[1] + pv[1]);
                let l = (sx * sx + sy * sy).sqrt().max(1e-6);
                nm = [sx / l, sy / l];
            }
            let off = width * 1.1;
            let p = pts[ei];
            line.push([p[0] - nm[0] * off, p[1] - nm[1] * off]);
        }
        let last = *run.last().unwrap();
        let nm = up[last].unwrap();
        let q = pts[(last + 1) % n];
        line.push([q[0] - nm[0] * width * 1.1, q[1] - nm[1] * width * 1.1]);
        if line.len() >= 2 {
            out.push(Item::Path { id: String::new(), points: line, stroke: color.into(), width, opacity, closed: false, fill: None, fill_opacity: None, dash: None, fx: None });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_expand_and_explicit_overrides() {
        let mut sp = StyleSpec { preset: Some("raised".into()), shadow: Some(ShadowSpec { dy: Some(20.0), ..Default::default() }), ..Default::default() };
        let e = expand(&sp);
        let sh = e.shadow.unwrap();
        assert_eq!(sh.dy, Some(20.0));
        assert_eq!(sh.blur, Some(12.0), "unset sub-fields keep the preset value");
        assert!(e.gradient.is_some() && e.highlight.is_some());
        sp.preset = Some("flat".into());
        assert!(expand(&sp).gradient.is_none());
        for p in PRESETS {
            assert_eq!(p == "flat", preset(p) == StyleSpec::default());
        }
    }

    #[test]
    fn colour_roles() {
        assert_eq!(resolve_color("lighter:0.5", "#000000"), "#808080");
        assert_eq!(resolve_color("darker:0.5", "#ffffff"), "#808080");
        assert_eq!(resolve_color("#123456", "#ffffff"), "#123456");
    }

    #[test]
    fn rounding_keeps_area_close_and_adds_points() {
        let sq = [[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]];
        let r = round_corners(&sq, 10.0);
        assert_eq!(r.len(), 28);
        assert!(area(&r).abs() < 10000.0 && area(&r).abs() > 9700.0);
    }

    #[test]
    fn spec_round_trips() {
        let sp = StyleSpec { preset: Some("glass".into()), corner_radius: Some(3.0), extrude: Some(ExtrudeSpec { depth: Some(9.0), ..Default::default() }), ..Default::default() };
        let j = serde_json::to_string(&sp).unwrap();
        assert_eq!(serde_json::from_str::<StyleSpec>(&j).unwrap(), sp);
    }
}

#[cfg(test)]
mod scene_tests {
    use crate::ir::Scene;

    fn scene(style: &str) -> Scene {
        Scene::from_json(&format!(
            r##"{{"version":"0.1","duration":1,"viewport":{{"w":200,"h":200}},"background":"#000000","objects":[
            {{"id":"ax","type":"axes","x_range":[0,200,50],"y_range":[0,200,50],"rect":[0,0,200,200],"show":false}},
            {{"id":"sq","type":"polygon","on":"ax","points":[["50","50"],["130","50"],["130","130"],["50","130"]],"fill":"#3366cc","closed":true{style}}}],
            "timeline":[{{"action":"fade_in","target":"sq","start":0,"duration":0}}]}}"##
        ))
        .unwrap()
    }

    #[test]
    fn no_style_means_no_fx_and_scene_round_trips() {
        let dl = crate::frame(&scene(""), 0.5);
        assert!(!format!("{dl:?}").contains("fx"), "absent style leaves the display list as before");
        let s = scene(r#","style":{"preset":"extruded","shadow":{"dy":3}}"#);
        let back = Scene::from_json(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back, s);
        assert!(!serde_json::to_string(&scene("")).unwrap().contains("style"));
    }

    #[test]
    fn extrude_adds_side_items_before_the_shape_and_presets_validate() {
        use crate::display::Item;
        let dl = crate::frame(&scene(r#","style":{"extrude":{"depth":20}}"#), 0.5);
        let fills: Vec<usize> = dl.iter().enumerate().filter(|(_, i)| matches!(i, Item::Path { fill: Some(_), .. })).map(|(k, _)| k).collect();
        assert!(fills.len() >= 4, "back face plus visible side faces plus the front: {fills:?}");
        let front = dl.iter().position(|i| matches!(i, Item::Path { fill: Some(f), .. } if f == "#3366cc")).unwrap();
        assert_eq!(front, *fills.last().unwrap(), "the shape itself is drawn after its extrusion");
        assert!(!scene(r#","style":{"preset":"bogus"}"#).validate().is_empty());
        assert!(scene(r#","style":{"preset":"glass"}"#).validate().is_empty());
        let fade = crate::frame(&scene(r#","style":{"preset":"extruded"},"opacity":"0.5""#), 0.5);
        assert!(fade.iter().all(|i| match i { Item::Path { opacity, .. } => *opacity <= 0.5 + 1e-6, _ => true }));
    }
}
