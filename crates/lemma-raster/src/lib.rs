//! Native rasteriser: `DisplayList` -> RGBA pixmap -> PNG. Not used by lemma-wasm.
use fontdue::{Font, FontSettings};
use lemma_core::{DisplayList, Item};
use std::sync::OnceLock;
use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform,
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
pub fn draw_text(pm: &mut Pixmap, x: f32, y: f32, text: &str, size: f32, color: &str, align: &str, opacity: f32) {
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
    for ch in text.chars() {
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
pub fn render(dl: &DisplayList, vw: f32, vh: f32, background: &str, width: u32) -> Result<Pixmap, String> {
    let width = width.clamp(16, 4096);
    let s = width as f32 / vw;
    let height = ((vh * s).round() as u32).max(1);
    let mut pm = Pixmap::new(width, height).ok_or("bad image size")?;
    let bg = parse_color(background);
    pm.fill(Color::from_rgba8(bg[0], bg[1], bg[2], 255));
    let tf = Transform::from_scale(s, s);
    for it in dl {
        match it {
            Item::Path { points, stroke, width: lw, opacity, closed, fill, fill_opacity, .. } => {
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
                let st = Stroke { width: *lw, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
                pm.stroke_path(&path, &paint(stroke, *opacity), &st, tf, None);
            }
            Item::Circle { c, r, fill, opacity, .. } => {
                if let Some(path) = PathBuilder::from_circle(c[0], c[1], *r) {
                    pm.fill_path(&path, &paint(fill, *opacity), FillRule::Winding, tf, None);
                }
            }
            Item::Text { pos, text, size, color, align, opacity, .. } => {
                draw_text(&mut pm, pos[0] * s, pos[1] * s, text, size * s, color, align, *opacity);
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
            Item::Text { id: String::new(), pos: [10.0, 90.0], text: "hi".into(), size: 20.0, color: "#fff".into(), align: "left".into(), opacity: 1.0 },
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
    fn colors() {
        assert_eq!(parse_color("#f80"), [255, 136, 0, 255]);
        assert_eq!(parse_color("#0f1117"), [15, 17, 23, 255]);
        assert_eq!(parse_color("nonsense"), [255, 255, 255, 255]);
    }
}
