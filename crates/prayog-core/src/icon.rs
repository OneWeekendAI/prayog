//! The `icon` object: stored SVG path data placed, rotated and coloured into `Item::Shape`s.
//! `Create` draws every outline first (a stroke growing along the path), then fades the fills in.
use crate::display::{no_fill, parse_path, write_path, Item, PathSeg, ShapeStroke};
use crate::ir::IconPath;

pub struct Params<'a> {
    pub paths: &'a [IconPath],
    pub view_box: [f32; 4],
    /// Scene px centre of the icon.
    pub centre: [f32; 2],
    /// Longest side in px.
    pub size: f32,
    /// Radians, counter-clockwise on screen.
    pub rot: f32,
    /// Colour of `currentColor` fills (and strokes unless `stroke_color`).
    pub color: String,
    pub stroke_color: Option<String>,
    /// A started `recolor`: replaces every path colour.
    pub recolor: Option<String>,
    pub stroke_scale: f32,
    /// See `Kind::Icon::keep_colors`.
    pub keep_colors: Option<bool>,
    pub opacity: f32,
    /// Reveal 0..1 (`create`).
    pub reveal: f64,
}

/// Share of a `create` spent drawing outlines when any path is filled (the rest fades the fills in).
const OUTLINE_SHARE: f64 = 0.6;

pub fn items(p: &Params) -> Vec<Item> {
    let mut out = Vec::new();
    if p.reveal <= 0.0 || p.opacity <= 0.0 {
        return out;
    }
    let vb = p.view_box;
    let k = p.size / vb[2].max(vb[3]).max(1e-6);
    let vc = [vb[0] + vb[2] / 2.0, vb[1] + vb[3] / 2.0];
    let (sin, cos) = (-p.rot).sin_cos();
    let map = |q: [f32; 2]| {
        let (dx, dy) = ((q[0] - vc[0]) * k, (q[1] - vc[1]) * k);
        [p.centre[0] + cos * dx - sin * dy, p.centre[1] + sin * dx + cos * dy]
    };
    let colour = |c: &str, stroke: bool| -> String {
        let own = c != "currentColor";
        if let Some(r) = &p.recolor {
            if !(own && p.keep_colors == Some(true)) {
                return r.clone();
            }
        }
        if c == "currentColor" || (own && p.keep_colors == Some(false)) {
            if stroke { p.stroke_color.clone().unwrap_or_else(|| p.color.clone()) } else { p.color.clone() }
        } else {
            c.to_string()
        }
    };
    let any_fill = p.paths.iter().any(|x| x.fill.is_some());
    let (p1, p2) = if any_fill { ((p.reveal / OUTLINE_SHARE).min(1.0), ((p.reveal - OUTLINE_SHARE) / (1.0 - OUTLINE_SHARE)).clamp(0.0, 1.0)) } else { (p.reveal, 1.0) };
    for path in p.paths {
        let d = crate::display::map_path(&path.d, map);
        let fill = path.fill.as_deref().map(|c| colour(c, false));
        let width = path.stroke_width * k * p.stroke_scale;
        let stroke = match (&path.stroke, width > 0.0) {
            (Some(c), true) => Some(ShapeStroke { color: colour(c, true), width, cap: path.cap.clone().unwrap_or_else(|| "butt".into()), join: path.join.clone().unwrap_or_else(|| "miter".into()) }),
            _ => None,
        };
        let opacity = p.opacity * path.opacity;
        if p.reveal >= 1.0 {
            if fill.is_none() && stroke.is_none() {
                continue;
            }
            out.push(Item::Shape { id: String::new(), node: 0, d, fill: fill.unwrap_or_else(|| "none".into()), opacity, stroke, evenodd: path.evenodd, fx: None });
            continue;
        }
        if let Some(f) = &fill {
            if p2 > 0.0 {
                out.push(Item::Shape { id: String::new(), node: 0, d: d.clone(), fill: f.clone(), opacity: opacity * p2 as f32, stroke: None, evenodd: path.evenodd, fx: None });
            }
        }
        let outline = stroke.or_else(|| fill.as_ref().map(|f| ShapeStroke { color: f.clone(), width: 2.0, cap: "round".into(), join: "round".into() }));
        if let Some(outline) = outline {
            let dt = if p1 >= 1.0 { d } else { trim(&d, p1) };
            if !dt.is_empty() {
                out.push(Item::Shape { id: String::new(), node: 0, d: dt, fill: "none".into(), opacity, stroke: Some(outline), evenodd: false, fx: None });
            }
        }
    }
    out
}

fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

/// The first `frac` of the total outline length of path data, as straight segments (curves are flattened).
pub fn trim(d: &str, frac: f64) -> String {
    let Some(segs) = parse_path(d) else { return String::new() };
    let mut subs: Vec<Vec<[f32; 2]>> = Vec::new();
    let mut cur: Vec<[f32; 2]> = Vec::new();
    let mut start = [0.0f32; 2];
    let mut at = [0.0f32; 2];
    const N: usize = 12;
    for s in segs {
        match s {
            PathSeg::Move(a) => {
                if cur.len() >= 2 {
                    subs.push(std::mem::take(&mut cur));
                }
                cur = vec![a];
                start = a;
                at = a;
            }
            PathSeg::Line(a) => {
                cur.push(a);
                at = a;
            }
            PathSeg::Quad(c, e) => {
                for i in 1..=N {
                    let t = i as f32 / N as f32;
                    let u = 1.0 - t;
                    cur.push([u * u * at[0] + 2.0 * u * t * c[0] + t * t * e[0], u * u * at[1] + 2.0 * u * t * c[1] + t * t * e[1]]);
                }
                at = e;
            }
            PathSeg::Cubic(c1, c2, e) => {
                for i in 1..=N {
                    let t = i as f32 / N as f32;
                    let u = 1.0 - t;
                    let (a, b, c, dd) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                    cur.push([a * at[0] + b * c1[0] + c * c2[0] + dd * e[0], a * at[1] + b * c1[1] + c * c2[1] + dd * e[1]]);
                }
                at = e;
            }
            PathSeg::Close => {
                if cur.len() >= 2 && at != start {
                    cur.push(start);
                }
                at = start;
            }
        }
    }
    if cur.len() >= 2 {
        subs.push(cur);
    }
    let total: f32 = subs.iter().map(|s| s.windows(2).map(|w| dist(w[0], w[1])).sum::<f32>()).sum();
    let mut left = total * frac.clamp(0.0, 1.0) as f32;
    let mut out: Vec<PathSeg> = Vec::new();
    for s in subs {
        if left <= 0.0 {
            break;
        }
        out.push(PathSeg::Move(s[0]));
        for w in s.windows(2) {
            if left <= 0.0 {
                break;
            }
            let l = dist(w[0], w[1]);
            if l <= left {
                out.push(PathSeg::Line(w[1]));
                left -= l;
            } else {
                let q = if l > 0.0 { left / l } else { 0.0 };
                out.push(PathSeg::Line([w[0][0] + (w[1][0] - w[0][0]) * q, w[0][1] + (w[1][1] - w[0][1]) * q]));
                left = 0.0;
                break;
            }
        }
    }
    write_path(&out)
}

/// Fill colour of a shape item, or its stroke colour when it is not filled (what style colour roles are relative to).
pub fn base_colour(fill: &str, stroke: &Option<ShapeStroke>) -> String {
    if no_fill(fill) { stroke.as_ref().map(|s| s.color.clone()).unwrap_or_else(|| "#e8eaed".into()) } else { fill.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> Vec<IconPath> {
        vec![IconPath { d: "M0 0L10 0L10 10L0 10Z".into(), fill: Some("currentColor".into()), stroke: None, stroke_width: 0.0, cap: None, join: None, opacity: 1.0, evenodd: false }]
    }
    fn params(paths: &[IconPath], reveal: f64) -> Params<'_> {
        Params { paths, view_box: [0.0, 0.0, 10.0, 10.0], centre: [100.0, 100.0], size: 20.0, rot: 0.0, color: "#ff0000".into(), stroke_color: None, recolor: None, stroke_scale: 1.0, keep_colors: None, opacity: 1.0, reveal }
    }

    #[test]
    fn places_scales_and_colours() {
        let p = square();
        let it = items(&params(&p, 1.0));
        let Item::Shape { d, fill, .. } = &it[0] else { panic!() };
        assert_eq!(d, "M90 90L110 90L110 110L90 110Z");
        assert_eq!(fill, "#ff0000");
    }

    #[test]
    fn rotation_is_counter_clockwise_on_screen() {
        let p = square();
        let mut pr = params(&p, 1.0);
        pr.rot = std::f32::consts::FRAC_PI_2;
        let Item::Shape { d, .. } = &items(&pr)[0] else { panic!() };
        // top-left corner (90,90) goes to bottom-left after a quarter turn counter-clockwise
        assert!(d.starts_with("M90 110"), "{d}");
    }

    #[test]
    fn create_draws_outline_then_fades_fill() {
        let p = square();
        let early = items(&params(&p, 0.3));
        assert_eq!(early.len(), 1);
        assert!(matches!(&early[0], Item::Shape { fill, stroke: Some(_), .. } if fill == "none"));
        let late = items(&params(&p, 0.8));
        assert_eq!(late.len(), 2);
        assert!(matches!(&late[0], Item::Shape { opacity, stroke: None, .. } if *opacity > 0.0 && *opacity < 1.0));
        assert!(items(&params(&p, 0.0)).is_empty());
    }

    #[test]
    fn trim_keeps_requested_length() {
        assert_eq!(trim("M0 0L10 0L10 10", 0.5), "M0 0L10 0");
        assert_eq!(trim("M0 0L10 0L10 10", 0.75), "M0 0L10 0L10 5");
    }
}
