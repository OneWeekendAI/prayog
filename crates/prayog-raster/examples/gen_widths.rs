//! Prints the advance-width table used by `prayog_core::text` (units of 1/2048 em, DejaVu Sans).
use fontdue::{Font, FontSettings};
fn main() {
    let f = Font::from_bytes(include_bytes!("../assets/DejaVuSans.ttf") as &[u8], FontSettings::default()).unwrap();
    let ranges: &[(u32, u32)] = &[(0x20, 0x7E), (0xA0, 0xFF), (0x391, 0x3C9), (0x2010, 0x2027), (0x2070, 0x209F), (0x2190, 0x21FF), (0x2200, 0x22FF)];
    let mut n = 0;
    for &(a, b) in ranges {
        for cp in a..=b {
            let Some(c) = char::from_u32(cp) else { continue };
            if f.lookup_glyph_index(c) == 0 { continue; }
            let w = f.metrics(c, 2048.0).advance_width.round() as u32;
            print!("({cp:#x},{w}),");
            n += 1;
            if n % 8 == 0 { println!(); }
        }
    }
    println!();
}
