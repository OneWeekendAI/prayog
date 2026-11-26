//! Native rasteriser: `DisplayList` -> RGBA pixmap -> PNG. Not used by lemma-wasm.
use fontdue::{Font, FontSettings};
use lemma_core::{DisplayList, Item};
use std::sync::OnceLock;
use tiny_skia::{
    Color, FillRule, FilterQuality, LineCap, LineJoin, Paint, PathBuilder, Pixmap, PixmapPaint, Stroke, StrokeDash, Transform,
};

pub use tiny_skia::Pixmap as Image;

static FONT_BYTES: &[u8] = include_bytes!("../assets/DejaVuSans.ttf");

fn font() -> &'static Font {
    static F: OnceLock<Font> = OnceLock::new();
    F.get_or_init(|| Font::from_bytes(FONT_BYTES, FontSettings::default()).expect("bundled font"))
}

/// Parse `#rgb`, `#rrggbb` or `#rrggbbaa`; unknown input becomes white.
pub fn parse_color(s: &str) -> [u8; 4] {
    let h = s.trim().trim_start_matches('#');
    let nib = |c: char| c.to_digit(16).map(|v| v as u8);
    let cs: Vec<u8> = h.chars().filter_map(nib).collect();
    if cs.len() != h.chars().count() {
        return [255, 255, 255, 255];
    }
    match cs.len() {
        3 => [cs[0] * 17, cs[1] * 17, cs[2] * 17, 255],
        6 => [cs[0] * 16 + cs[1], cs[2] * 16 + cs[3], cs[4] * 16 + cs[5], 255],
        8 => [cs[0] * 16 + cs[1], cs[2] * 16 + cs[3], cs[4] * 16 + cs[5], cs[6] * 16 + cs[7]],
        _ => [255, 255, 255, 255],
    }
}

fn paint(color: &str, opacity: f32) -> Paint<'static> {
    let c = parse_color(color);
    let mut p = Paint::default();
    let a = (c[3] as f32 / 255.0) * opacity.clamp(0.0, 1.0);
    p.set_color(Color::from_rgba8(c[0], c[1], c[2], (a * 255.0).round() as u8));
    p.anti_alias = true;
    p
}

/// Width in pixels of `text` at `size` px.
pub fn text_width(text: &str, size: f32) -> f32 {
    text.chars().map(|c| font().metrics(c, size).advance_width).sum()
}

/// Draw text with the baseline at `y`; `align` is left | center | right.
// mirrors the render parameter list; a struct would not aid readability.
#[allow(clippy::too_many_arguments)]
pub fn draw_text(pm: &mut Pixmap, x: f32, y: f32, text: &str, size: f32, color: &str, align: &str, opacity: f32) {
    draw_text_ex(pm, x, y, text, size, color, align, opacity, None, 0.0);
}

/// Like `draw_text`, with a typewriter prefix (`shown` chars, aligned as the full text) and a
/// clockwise rotation in radians about (x, y).
#[allow(clippy::too_many_arguments)]
pub fn draw_text_ex(pm: &mut Pixmap, x: f32, y: f32, text: &str, size: f32, color: &str, align: &str, opacity: f32, shown: Option<usize>, rotate: f32) {
    if rotate != 0.0 {
        let w = text_width(text, size);
        let pad = size.ceil() as i32;
        let x0 = match align {
            "center" => -w / 2.0,
            "right" => -w,
            _ => 0.0,
        };
        let (tw, th) = ((w.ceil() as i32 + 2 * pad).max(1) as u32, (size * 1.8).ceil() as u32 + 2);
        let Some(mut tmp) = Pixmap::new(tw, th) else { return };
        let base = size * 1.3;
        draw_text_ex(&mut tmp, pad as f32, base, text, size, color, "left", opacity, shown, 0.0);
        let paint = PixmapPaint { quality: FilterQuality::Bilinear, ..PixmapPaint::default() };
        let (ox, oy) = (x - (pad as f32 - x0), y - base);
        let tf = Transform::from_rotate_at(rotate.to_degrees(), x, y);
        pm.draw_pixmap(ox.round() as i32, oy.round() as i32, tmp.as_ref(), &paint, tf, None);
        return;
    }
    let c = parse_color(color);
    let alpha = (c[3] as f32 / 255.0) * opacity.clamp(0.0, 1.0);
    if alpha <= 0.0 || size <= 0.0 {
        return;
    }
    let w = text_width(text, size);
    let mut pen = match align {
        "center" => x - w / 2.0,
        "right" => x - w,
        _ => x,
    };
    let (pw, ph) = (pm.width() as i32, pm.height() as i32);
    let data = pm.data_mut();
    let limit = shown.unwrap_or(usize::MAX);
    for ch in text.chars().take(limit) {
        let (m, bitmap) = font().rasterize(ch, size);
        let gx = (pen + m.xmin as f32).round() as i32;
        let gy = (y - m.height as f32 - m.ymin as f32).round() as i32;
        for row in 0..m.height {
            for col in 0..m.width {
                let cov = bitmap[row * m.width + col] as f32 / 255.0 * alpha;
                if cov <= 0.0 {
                    continue;
                }
                let (px, py) = (gx + col as i32, gy + row as i32);
                if px < 0 || py < 0 || px >= pw || py >= ph {
                    continue;
                }
                let i = ((py * pw + px) * 4) as usize;
                for k in 0..3 {
                    // pixmap is premultiplied; source over
                    let d = data[i + k] as f32;
                    data[i + k] = (d * (1.0 - cov) + c[k] as f32 * cov).round().min(255.0) as u8;
                }
                let da = data[i + 3] as f32;
                data[i + 3] = (da * (1.0 - cov) + 255.0 * cov).round().min(255.0) as u8;
            }
        }
        pen += m.advance_width;
    }
}

/// Render a display list. `vw`/`vh` is the scene viewport; output width is `width` px (aspect kept).
/// Build a tiny-skia path from `Item::Shape` path data (the `M L Q C Z` subset).
fn shape_path(d: &str) -> Option<tiny_skia::Path> {
    use lemma_core::display::PathSeg;
    let mut pb = PathBuilder::new();
    for seg in lemma_core::display::parse_path(d)? {
        match seg {
            PathSeg::Move(p) => pb.move_to(p[0], p[1]),
            PathSeg::Line(p) => pb.line_to(p[0], p[1]),
            PathSeg::Quad(a, b) => pb.quad_to(a[0], a[1], b[0], b[1]),
            PathSeg::Cubic(a, b, c) => pb.cubic_to(a[0], a[1], b[0], b[1], c[0], c[1]),
            PathSeg::Close => pb.close(),
        }
    }
    pb.finish()
}

/// Maximum raster width or height in pixels (8K).
pub const MAX_DIM: u32 = 7680;

pub fn render(dl: &DisplayList, vw: f32, vh: f32, background: &str, width: u32) -> Result<Pixmap, String> {
    if !(vw.is_finite() && vh.is_finite() && vw > 0.0 && vh > 0.0) {
        return Err("viewport must be finite and > 0".into());
    }
    let width = width.clamp(16, MAX_DIM);
    let s = width as f32 / vw;
    let hf = (vh * s).round();
    if !hf.is_finite() || hf > MAX_DIM as f32 {
        return Err(format!("image height {hf} exceeds the maximum of {MAX_DIM} px"));
    }
    let height = (hf as u32).max(1);
    let mut pm = Pixmap::new(width, height).ok_or("bad image size")?;
    let bg = parse_color(background);
    pm.fill(Color::from_rgba8(bg[0], bg[1], bg[2], 255));
    let tf = Transform::from_scale(s, s);
    for it in dl {
        match it {
            Item::Path { points, stroke, width: lw, opacity, closed, fill, fill_opacity, dash, .. } => {
                if points.len() < 2 {
                    continue;
                }
                let mut pb = PathBuilder::new();
                pb.move_to(points[0][0], points[0][1]);
                for p in &points[1..] {
                    pb.line_to(p[0], p[1]);
                }
                if *closed {
                    pb.close();
                }
                let Some(path) = pb.finish() else { continue };
                if let Some(f) = fill {
                    pm.fill_path(&path, &paint(f, fill_opacity.unwrap_or(*opacity)), FillRule::Winding, tf, None);
                }
                if *lw <= 0.0 {
                    continue;
                }
                let mut st = Stroke { width: *lw, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
                if let Some(d) = dash {
                    st.dash = StrokeDash::new(vec![d[0], d[1]], 0.0);
                }
                pm.stroke_path(&path, &paint(stroke, *opacity), &st, tf, None);
            }
            Item::Circle { c, r, fill, opacity, .. } => {
                if let Some(path) = PathBuilder::from_circle(c[0], c[1], *r) {
                    pm.fill_path(&path, &paint(fill, *opacity), FillRule::Winding, tf, None);
                }
            }
            Item::Shape { d, fill, opacity, .. } => {
                if let Some(path) = shape_path(d) {
                    pm.fill_path(&path, &paint(fill, *opacity), FillRule::Winding, tf, None);
                }
            }
            Item::Text { pos, text, size, color, align, opacity, rotate, shown, .. } => {
                draw_text_ex(&mut pm, pos[0] * s, pos[1] * s, text, size * s, color, align, *opacity, shown.map(|n| n as usize), *rotate);
            }
        }
    }
    Ok(pm)
}

/// Grid of tiles with a time label above each. `cols` columns; tiles must share a size.
pub fn contact_sheet(tiles: &[(String, Pixmap)], cols: u32, background: &str) -> Result<Pixmap, String> {
    let first = &tiles.first().ok_or("no tiles")?.1;
    let (tw, th) = (first.width(), first.height());
    let cols = cols.clamp(1, tiles.len() as u32);
    let rows = (tiles.len() as u32).div_ceil(cols);
    let (pad, label_h) = (8u32, 26u32);
    let w = cols * tw + (cols + 1) * pad;
    let h = rows * (th + label_h) + (rows + 1) * pad;
    let mut sheet = Pixmap::new(w, h).ok_or("sheet too large")?;
    sheet.fill(Color::from_rgba8(7, 8, 12, 255));
    let _ = background;
    for (i, (label, pm)) in tiles.iter().enumerate() {
        let (cx, cy) = (i as u32 % cols, i as u32 / cols);
        let x = pad + cx * (tw + pad);
        let y = pad + cy * (th + label_h + pad);
        draw_text(&mut sheet, x as f32, (y + 18) as f32, label, 18.0, "#e8eaed", "left", 1.0);
        sheet.draw_pixmap((x) as i32, (y + label_h) as i32, pm.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    }
    Ok(sheet)
}

pub fn encode_png(pm: &Pixmap) -> Result<Vec<u8>, String> {
    pm.encode_png().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_png_with_text() {
        let dl = vec![
            Item::Circle { id: String::new(), c: [50.0, 50.0], r: 20.0, fill: "#ff0000".into(), opacity: 1.0 },
            Item::Text { id: String::new(), pos: [10.0, 90.0], text: "hi".into(), size: 20.0, color: "#fff".into(), align: "left".into(), opacity: 1.0, rotate: 0.0, shown: None },
        ];
        let pm = render(&dl, 100.0, 100.0, "#000", 200).unwrap();
        let png = encode_png(&pm).unwrap();
        assert_eq!(&png[..4], &[0x89, b'P', b'N', b'G']);
        // red circle centre, and some non-black text pixel
        let px = pm.pixel(100, 100).unwrap();
        assert!(px.red() > 200 && px.green() < 50);
        assert!(pm.pixels().iter().filter(|p| p.green() > 100 && p.red() > 100).count() > 10);
    }

    #[test]
    fn renders_math_shapes_x_squared() {
        let s = lemma_core::Scene::from_json(r##"{"version":"0.1","duration":1,"viewport":{"w":200,"h":120},"background":"#000000","objects":[
          {"id":"m","type":"math","tex":"x^2","pos":[20,100],"size":80,"color":"#ff0000"}],
          "timeline":[{"action":"fade_in","target":"m","start":0,"duration":0}]}"##).unwrap();
        let dl = lemma_core::frame(&s, 0.5);
        assert!(dl.iter().any(|i| matches!(i, Item::Shape { .. })));
        let pm = render(&dl, 200.0, 120.0, "#000", 200).unwrap();
        let red = |x: u32, y: u32| {
            let p = pm.pixel(x, y).unwrap();
            p.red() > 128 && p.green() < 40 && p.blue() < 40
        };
        let ink: Vec<(u32, u32)> = (0..120).flat_map(|y| (0..200).map(move |x| (x, y))).filter(|&(x, y)| red(x, y)).collect();
        assert!(ink.len() > 400, "some ink: {}", ink.len());
        let (x0, x1) = (ink.iter().map(|p| p.0).min().unwrap(), ink.iter().map(|p| p.0).max().unwrap());
        assert!((15..45).contains(&x0), "starts near the anchor: {x0}");
        let split = x0 + (x1 - x0) * 2 / 3;
        let left_bottom = ink.iter().filter(|p| p.0 < split).map(|p| p.1).max().unwrap();
        let right_bottom = ink.iter().filter(|p| p.0 >= split).map(|p| p.1).max().unwrap();
        assert!(left_bottom >= 97, "x sits on the baseline (y = 100): {left_bottom}");
        assert!(right_bottom < 84, "the exponent is raised: {right_bottom}");
        // nothing left of the anchor or below the baseline by more than a hair
        assert!(ink.iter().all(|p| p.1 <= 102));
    }

    #[test]
    fn core_width_table_matches_the_bundled_font() {
        // wrapping uses lemma_core::text; drawing uses fontdue: they must measure the same
        for &(cp, _) in lemma_core::text::ADVANCES {
            let c = char::from_u32(cp).unwrap();
            let (a, b) = (lemma_core::text::char_width(c, 100.0), font().metrics(c, 100.0).advance_width);
            assert!((a - b).abs() < 0.06, "U+{cp:04X}: table {a} vs font {b}");
        }
        let t = "Slope of the tangent: f'(x) = cos(x)";
        assert!((lemma_core::text::text_width(t, 30.0) - text_width(t, 30.0)).abs() < 0.5);
    }

    #[test]
    fn wrapped_lines_land_on_the_engine_baselines() {
        // the rasteriser draws what the engine emits: every line's ink sits in its own band, none wider than max_width
        let s = lemma_core::Scene::from_json(r##"{"version":"0.1","duration":1,"viewport":{"w":400,"h":300},"background":"#000000","objects":[
          {"id":"w","type":"text","text":"the quick brown fox jumps over the lazy dog","pos":[200,60],"size":24,"align":"center","max_width":260}],
          "timeline":[{"action":"fade_in","target":"w","start":0,"duration":0}]}"##).unwrap();
        let dl = lemma_core::frame(&s, 0.5);
        let ys: Vec<f32> = dl.iter().filter_map(|i| if let Item::Text { pos, .. } = i { Some(pos[1]) } else { None }).collect();
        assert!(ys.len() >= 2);
        assert!(ys.windows(2).all(|w| (w[1] - w[0] - 30.0).abs() < 1e-3));
        let pm = render(&dl, 400.0, 300.0, "#000", 400).unwrap();
        for x in [0u32, 399] {
            // nothing drawn at the outer edges: lines stay inside max_width
            assert!((0..300).all(|y| pm.pixel(x, y).unwrap().red() < 30 && pm.pixel(x, y).unwrap().green() < 30), "ink at x={x}");
        }
        let band = |k: usize| (0..400u32).any(|x| (((ys[k] - 20.0) as u32)..(ys[k] as u32)).any(|y| pm.pixel(x, y).unwrap().green() > 100));
        assert!((0..ys.len()).all(band));
    }

    #[test]
    fn colors() {
        assert_eq!(parse_color("#f80"), [255, 136, 0, 255]);
        assert_eq!(parse_color("#0f1117"), [15, 17, 23, 255]);
        assert_eq!(parse_color("nonsense"), [255, 255, 255, 255]);
    }

    #[test]
    fn rejects_oversize_images() {
        // extreme aspect: height would be huge
        assert!(render(&vec![], 1.0, 100000.0, "#000", 1000).is_err());
        assert!(render(&vec![], f32::NAN, 10.0, "#000", 100).is_err());
        assert!(render(&vec![], 100.0, 100.0, "#000", u32::MAX).unwrap().width() <= MAX_DIM);
    }
}
