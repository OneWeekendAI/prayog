//! The embedded font is a subset (assets/subset.sh); these tests fail if the subset drops a
//! character the parser or layout can emit.

use crate::font::font;
use crate::parser::{style_char, style_greek, FontStyle};

/// Every code point named in the parser/layout sources (`\u{..}` escapes and non-ASCII
/// literals), plus ASCII and Greek, must exist in the embedded font.
#[test]
fn every_parser_char_has_a_glyph() {
    let mut missing = Vec::new();
    for src in [include_str!("parser.rs"), include_str!("layout.rs")] {
        let mut rest = src;
        while let Some(i) = rest.find("u{") {
            rest = &rest[i + 2..];
            let Some(end) = rest.find('}') else { break };
            if let Some(ch) = u32::from_str_radix(&rest[..end], 16).ok().and_then(char::from_u32) {
                if !font().has_glyph(ch) {
                    missing.push(ch);
                }
            }
        }
        missing.extend(src.chars().filter(|c| !c.is_ascii() && !font().has_glyph(*c)));
    }
    missing.extend(('\u{20}'..='\u{7e}').chain('\u{391}'..='\u{3a9}').chain('\u{3b1}'..='\u{3c9}').filter(|c| !font().has_glyph(*c) && *c != '\u{3a2}'));
    assert!(missing.is_empty(), "glyphs missing from the embedded font: {missing:?}");
}

/// Every styled alphabet maps to a real math-alphanumeric glyph. The fallback is the plain
/// character, so an unchanged result means the glyph is missing.
#[test]
fn styled_alphabets_have_glyphs() {
    use FontStyle::*;
    for st in [Italic, Bold, BoldItalic, Script, Fraktur, DoubleStruck, Sans, Mono] {
        for c in ('a'..='z').chain('A'..='Z') {
            assert_ne!(style_char(c, st), c, "{st:?} {c}");
        }
    }
    for st in [Bold, DoubleStruck, Sans, Mono] {
        for c in '0'..='9' {
            assert_ne!(style_char(c, st), c, "{st:?} {c}");
        }
    }
    for c in '\u{3b1}'..='\u{3c9}' {
        for st in [Italic, Bold, BoldItalic] {
            assert_ne!(style_greek(c, st), c, "{st:?} {c}");
        }
    }
    for c in ('\u{391}'..='\u{3a9}').filter(|c| *c != '\u{3a2}') {
        for st in [Bold, BoldItalic] {
            assert_ne!(style_greek(c, st), c, "{st:?} {c}");
        }
    }
}
