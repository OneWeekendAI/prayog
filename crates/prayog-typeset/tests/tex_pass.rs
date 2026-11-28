use prayog_typeset::*;

fn lay(tex: &str, display: bool) -> Layout {
    match typeset(tex, display) {
        Ok(l) => l,
        Err(e) => panic!("typeset({tex:?}) failed: {e}"),
    }
}

fn glyphs(l: &Layout) -> Vec<&Shape> {
    l.shapes.iter().filter(|s| matches!(s.kind, ShapeKind::Glyph { .. })).collect()
}

fn glyph_ch(s: &Shape) -> char {
    match &s.kind {
        ShapeKind::Glyph { ch, .. } => *ch,
        _ => '\0',
    }
}

fn height(s: &Shape) -> f32 {
    s.bbox[3] - s.bbox[1]
}

#[test]
fn big_delimiters_grow_with_level() {
    let h = |tex: &str| {
        let l = lay(tex, false);
        glyphs(&l).iter().map(|s| height(s)).fold(0.0f32, f32::max)
    };
    let (a, b, c, d) = (h(r"\big("), h(r"\Big("), h(r"\bigg("), h(r"\Bigg("));
    assert!(a < b && b < c && c < d, "{a} {b} {c} {d}");
    assert!(a > h("(") * 1.1, "big must be taller than plain");
    for t in [r"\bigl( x \bigr)", r"\Bigl[ x \Bigr]", r"\biggl\{ x \biggr\}", r"\Biggl| x \Biggr|", r"a \bigm| b", r"\bigl. x \bigr|"] {
        lay(t, true);
    }
}

#[test]
fn phantoms_reserve_space_without_ink() {
    let plain = lay("xy", false);
    let ph = lay(r"x\phantom{y}", false);
    assert!((ph.width - plain.width).abs() < 0.05, "{} {}", ph.width, plain.width);
    assert_eq!(glyphs(&ph).len(), 1);
    let h = lay(r"\hphantom{\frac{a}{b}}", false);
    assert!(h.width > 0.3 && h.shapes.is_empty() && h.ascent < 0.1, "hphantom keeps width only: {} {}", h.width, h.ascent);
    let v = lay(r"\vphantom{\frac{a}{b}}", false);
    assert!(v.width < 0.01 && v.ascent > 0.4 && v.shapes.is_empty());
}

#[test]
fn long_arrows_and_iff() {
    for t in [r"A \iff B", r"A \implies B", r"A \impliedby B", r"A \Longrightarrow B", r"A \Longleftrightarrow B", r"A \quad B \qquad C"] {
        let l = lay(t, true);
        assert!(glyphs(&l).len() >= 3 || t.contains("quad"), "{t}");
    }
    let l = lay(r"A\Longleftrightarrow B", true);
    assert!(glyphs(&l).iter().any(|s| glyph_ch(s) == '\u{21D4}'));
    let q = lay(r"A\quad B", false).width - lay("AB", false).width;
    assert!(q > 0.9, "\\quad is ~1em: {q}");
}
