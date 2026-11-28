//! Text metrics and word wrapping shared by every renderer.
//!
//! The engine wraps text itself (`max_width` on a text object) and emits ONE display item per line, so the
//! native rasteriser and the web canvas draw identical line breaks and line positions. Widths come from a
//! per-glyph advance table of the bundled font (DejaVu Sans, units of 1/2048 em); the raster crate has a test
//! that the table equals the font's real advances. The browser draws with the system font, whose widths differ a
//! little, but line BREAKS never depend on the browser's measurements, so both outputs stay consistent.

/// Line height as a multiple of the font size.
pub const LINE_HEIGHT: f32 = 1.25;
const UNITS: f32 = 2048.0;
/// Advance for characters not in the table (about a digit).
const FALLBACK: u16 = 1303;

/// `(code point, advance)` sorted by code point.
pub static ADVANCES: &[(u32, u16)] = &[
    (0x20,651),(0x21,821),(0x22,942),(0x23,1716),(0x24,1303),(0x25,1946),(0x26,1597),(0x27,563),
    (0x28,799),(0x29,799),(0x2a,1024),(0x2b,1716),(0x2c,651),(0x2d,739),(0x2e,651),(0x2f,690),
    (0x30,1303),(0x31,1303),(0x32,1303),(0x33,1303),(0x34,1303),(0x35,1303),(0x36,1303),(0x37,1303),
    (0x38,1303),(0x39,1303),(0x3a,690),(0x3b,690),(0x3c,1716),(0x3d,1716),(0x3e,1716),(0x3f,1087),
    (0x40,2048),(0x41,1401),(0x42,1405),(0x43,1430),(0x44,1577),(0x45,1294),(0x46,1178),(0x47,1587),
    (0x48,1540),(0x49,604),(0x4a,604),(0x4b,1343),(0x4c,1141),(0x4d,1767),(0x4e,1532),(0x4f,1612),
    (0x50,1235),(0x51,1612),(0x52,1423),(0x53,1300),(0x54,1251),(0x55,1499),(0x56,1401),(0x57,2025),
    (0x58,1403),(0x59,1251),(0x5a,1403),(0x5b,799),(0x5c,690),(0x5d,799),(0x5e,1716),(0x5f,1024),
    (0x60,1024),(0x61,1255),(0x62,1300),(0x63,1126),(0x64,1300),(0x65,1260),(0x66,721),(0x67,1300),
    (0x68,1298),(0x69,569),(0x6a,569),(0x6b,1186),(0x6c,569),(0x6d,1995),(0x6e,1298),(0x6f,1253),
    (0x70,1300),(0x71,1300),(0x72,842),(0x73,1067),(0x74,803),(0x75,1298),(0x76,1212),(0x77,1675),
    (0x78,1212),(0x79,1212),(0x7a,1075),(0x7b,1303),(0x7c,690),(0x7d,1303),(0x7e,1716),(0xa0,651),
    (0xa1,821),(0xa2,1303),(0xa3,1303),(0xa4,1303),(0xa5,1303),(0xa6,690),(0xa7,1024),(0xa8,1024),
    (0xa9,2048),(0xaa,965),(0xab,1253),(0xac,1716),(0xad,739),(0xae,2048),(0xaf,1024),(0xb0,1024),
    (0xb1,1716),(0xb2,821),(0xb3,821),(0xb4,1024),(0xb5,1303),(0xb6,1303),(0xb7,651),(0xb8,1024),
    (0xb9,821),(0xba,965),(0xbb,1253),(0xbc,1985),(0xbd,1985),(0xbe,1985),(0xbf,1087),(0xc0,1401),
    (0xc1,1401),(0xc2,1401),(0xc3,1401),(0xc4,1401),(0xc5,1401),(0xc6,1995),(0xc7,1430),(0xc8,1294),
    (0xc9,1294),(0xca,1294),(0xcb,1294),(0xcc,604),(0xcd,604),(0xce,604),(0xcf,604),(0xd0,1587),
    (0xd1,1532),(0xd2,1612),(0xd3,1612),(0xd4,1612),(0xd5,1612),(0xd6,1612),(0xd7,1716),(0xd8,1612),
    (0xd9,1499),(0xda,1499),(0xdb,1499),(0xdc,1499),(0xdd,1251),(0xde,1239),(0xdf,1290),(0xe0,1255),
    (0xe1,1255),(0xe2,1255),(0xe3,1255),(0xe4,1255),(0xe5,1255),(0xe6,2011),(0xe7,1126),(0xe8,1260),
    (0xe9,1260),(0xea,1260),(0xeb,1260),(0xec,569),(0xed,569),(0xee,569),(0xef,569),(0xf0,1253),
    (0xf1,1298),(0xf2,1253),(0xf3,1253),(0xf4,1253),(0xf5,1253),(0xf6,1253),(0xf7,1716),(0xf8,1253),
    (0xf9,1298),(0xfa,1298),(0xfb,1298),(0xfc,1298),(0xfd,1212),(0xfe,1300),(0xff,1212),(0x391,1401),
    (0x392,1405),(0x393,1141),(0x394,1401),(0x395,1294),(0x396,1403),(0x397,1540),(0x398,1612),(0x399,604),
    (0x39a,1343),(0x39b,1401),(0x39c,1767),(0x39d,1532),(0x39e,1294),(0x39f,1612),(0x3a0,1540),(0x3a1,1235),
    (0x3a3,1294),(0x3a4,1251),(0x3a5,1251),(0x3a6,1612),(0x3a7,1403),(0x3a8,1612),(0x3a9,1565),(0x3aa,604),
    (0x3ab,1251),(0x3ac,1350),(0x3ad,1107),(0x3ae,1298),(0x3af,693),(0x3b0,1185),(0x3b1,1350),(0x3b2,1307),
    (0x3b3,1212),(0x3b4,1253),(0x3b5,1107),(0x3b6,1114),(0x3b7,1298),(0x3b8,1253),(0x3b9,693),(0x3ba,1207),
    (0x3bb,1212),(0x3bc,1303),(0x3bd,1144),(0x3be,1142),(0x3bf,1253),(0x3c0,1233),(0x3c1,1300),(0x3c2,1202),
    (0x3c3,1298),(0x3c4,1233),(0x3c5,1185),(0x3c6,1351),(0x3c7,1183),(0x3c8,1351),(0x3c9,1715),(0x2010,739),
    (0x2011,739),(0x2012,1303),(0x2013,1024),(0x2014,2048),(0x2015,2048),(0x2016,1024),(0x2017,1024),(0x2018,651),
    (0x2019,651),(0x201a,651),(0x201b,651),(0x201c,1061),(0x201d,1061),(0x201e,1061),(0x201f,1061),(0x2020,1024),
    (0x2021,1024),(0x2022,1208),(0x2023,1208),(0x2024,685),(0x2025,1367),(0x2026,2048),(0x2027,651),(0x2070,821),
    (0x2071,366),(0x2074,821),(0x2075,821),(0x2076,821),(0x2077,821),(0x2078,821),(0x2079,821),(0x207a,1081),
    (0x207b,1081),(0x207c,1081),(0x207d,503),(0x207e,503),(0x207f,816),(0x2080,821),(0x2081,821),(0x2082,821),
    (0x2083,821),(0x2084,821),(0x2085,821),(0x2086,821),(0x2087,821),(0x2088,821),(0x2089,821),(0x208a,1081),
    (0x208b,1081),(0x208c,1081),(0x208d,503),(0x208e,503),(0x2090,802),(0x2091,854),(0x2092,847),(0x2093,909),
    (0x2094,854),(0x2095,828),(0x2096,872),(0x2097,340),(0x2098,1276),(0x2099,816),(0x209a,877),(0x209b,764),
    (0x209c,604),(0x2190,1716),(0x2191,1716),(0x2192,1716),(0x2193,1716),(0x2194,1716),(0x2195,1716),(0x2196,1716),
    (0x2197,1716),(0x2198,1716),(0x2199,1716),(0x219a,1716),(0x219b,1716),(0x219c,1716),(0x219d,1716),(0x219e,1716),
    (0x219f,1716),(0x21a0,1716),(0x21a1,1716),(0x21a2,1716),(0x21a3,1716),(0x21a4,1716),(0x21a5,1716),(0x21a6,1716),
    (0x21a7,1716),(0x21a8,1716),(0x21a9,1716),(0x21aa,1716),(0x21ab,1716),(0x21ac,1716),(0x21ad,1716),(0x21ae,1716),
    (0x21af,1716),(0x21b0,1716),(0x21b1,1716),(0x21b2,1716),(0x21b3,1716),(0x21b4,1716),(0x21b5,1716),(0x21b6,1716),
    (0x21b7,1716),(0x21b8,1716),(0x21b9,1716),(0x21ba,1716),(0x21bb,1716),(0x21bc,1716),(0x21bd,1716),(0x21be,1716),
    (0x21bf,1716),(0x21c0,1716),(0x21c1,1716),(0x21c2,1716),(0x21c3,1716),(0x21c4,1716),(0x21c5,1716),(0x21c6,1716),
    (0x21c7,1716),(0x21c8,1716),(0x21c9,1716),(0x21ca,1716),(0x21cb,1716),(0x21cc,1716),(0x21cd,1716),(0x21ce,1716),
    (0x21cf,1716),(0x21d0,1716),(0x21d1,1716),(0x21d2,1716),(0x21d3,1716),(0x21d4,1716),(0x21d5,1716),(0x21d6,1716),
    (0x21d7,1716),(0x21d8,1716),(0x21d9,1716),(0x21da,1716),(0x21db,1716),(0x21dc,1716),(0x21dd,1716),(0x21de,1716),
    (0x21df,1716),(0x21e0,1716),(0x21e1,1716),(0x21e2,1716),(0x21e3,1716),(0x21e4,1716),(0x21e5,1716),(0x21e6,1716),
    (0x21e7,1716),(0x21e8,1716),(0x21e9,1716),(0x21ea,1716),(0x21eb,1716),(0x21ec,1716),(0x21ed,1716),(0x21ee,1716),
    (0x21ef,1716),(0x21f0,1716),(0x21f1,1716),(0x21f2,1716),(0x21f3,1716),(0x21f4,1716),(0x21f5,1716),(0x21f6,1716),
    (0x21f7,1716),(0x21f8,1716),(0x21f9,1716),(0x21fa,1716),(0x21fb,1716),(0x21fc,1716),(0x21fd,1716),(0x21fe,1716),
    (0x21ff,1716),(0x2200,1401),(0x2201,1303),(0x2202,1059),(0x2203,1294),(0x2204,1294),(0x2205,1784),(0x2206,1370),
    (0x2207,1370),(0x2208,1784),(0x2209,1784),(0x220a,1470),(0x220b,1784),(0x220c,1784),(0x220d,1470),(0x220e,1303),
    (0x220f,1550),(0x2210,1550),(0x2211,1380),(0x2212,1716),(0x2213,1716),(0x2214,1716),(0x2215,690),(0x2216,1304),
    (0x2217,1716),(0x2218,1282),(0x2219,1282),(0x221a,1305),(0x221b,1305),(0x221c,1305),(0x221d,1463),(0x221e,1706),
    (0x221f,1716),(0x2220,1836),(0x2221,1836),(0x2222,1716),(0x2223,1024),(0x2224,1024),(0x2225,1024),(0x2226,1024),
    (0x2227,1499),(0x2228,1499),(0x2229,1499),(0x222a,1499),(0x222b,1067),(0x222c,1616),(0x222d,2165),(0x222e,1067),
    (0x222f,1616),(0x2230,2165),(0x2231,1067),(0x2232,1067),(0x2233,1067),(0x2234,1303),(0x2235,1303),(0x2236,533),
    (0x2237,1303),(0x2238,1716),(0x2239,1716),(0x223a,1716),(0x223b,1716),(0x223c,1716),(0x223d,1716),(0x223e,1716),
    (0x223f,1716),(0x2240,768),(0x2241,1716),(0x2242,1716),(0x2243,1716),(0x2244,1716),(0x2245,1716),(0x2246,1716),
    (0x2247,1716),(0x2248,1716),(0x2249,1716),(0x224a,1716),(0x224b,1716),(0x224c,1716),(0x224d,1716),(0x224e,1716),
    (0x224f,1716),(0x2250,1716),(0x2251,1716),(0x2252,1718),(0x2253,1718),(0x2254,2048),(0x2255,2048),(0x2256,1716),
    (0x2257,1716),(0x2258,1716),(0x2259,1716),(0x225a,1716),(0x225b,1716),(0x225c,1716),(0x225d,1716),(0x225e,1716),
    (0x225f,1716),(0x2260,1716),(0x2261,1716),(0x2262,1716),(0x2263,1716),(0x2264,1716),(0x2265,1716),(0x2266,1716),
    (0x2267,1716),(0x2268,1716),(0x2269,1716),(0x226a,2144),(0x226b,2144),(0x226c,950),(0x226d,1716),(0x226e,1716),
    (0x226f,1716),(0x2270,1716),(0x2271,1716),(0x2272,1716),(0x2273,1716),(0x2274,1716),(0x2275,1716),(0x2276,1716),
    (0x2277,1716),(0x2278,1716),(0x2279,1716),(0x227a,1716),(0x227b,1716),(0x227c,1716),(0x227d,1716),(0x227e,1716),
    (0x227f,1716),(0x2280,1716),(0x2281,1716),(0x2282,1716),(0x2283,1716),(0x2284,1716),(0x2285,1716),(0x2286,1716),
    (0x2287,1716),(0x2288,1716),(0x2289,1716),(0x228a,1716),(0x228b,1716),(0x228c,1499),(0x228d,1499),(0x228e,1499),
    (0x228f,1716),(0x2290,1716),(0x2291,1716),(0x2292,1716),(0x2293,1598),(0x2294,1598),(0x2295,1716),(0x2296,1716),
    (0x2297,1716),(0x2298,1716),(0x2299,1716),(0x229a,1716),(0x229b,1716),(0x229c,1716),(0x229d,1716),(0x229e,1716),
    (0x229f,1716),(0x22a0,1716),(0x22a1,1716),(0x22a2,1784),(0x22a3,1784),(0x22a4,1784),(0x22a5,1784),(0x22a6,1066),
    (0x22a7,1066),(0x22a8,1784),(0x22a9,1784),(0x22aa,1784),(0x22ab,1784),(0x22ac,1784),(0x22ad,1784),(0x22ae,1784),
    (0x22af,1784),(0x22b0,1716),(0x22b1,1716),(0x22b2,1716),(0x22b3,1716),(0x22b4,1716),(0x22b5,1716),(0x22b6,2048),
    (0x22b7,2048),(0x22b8,1716),(0x22b9,1716),(0x22ba,1066),(0x22bb,1499),(0x22bc,1499),(0x22bd,1499),(0x22be,1716),
    (0x22bf,1716),(0x22c0,1680),(0x22c1,1680),(0x22c2,1680),(0x22c3,1680),(0x22c4,1012),(0x22c5,651),(0x22c6,1282),
    (0x22c7,1716),(0x22c8,2048),(0x22c9,2048),(0x22ca,2048),(0x22cb,2048),(0x22cc,2048),(0x22cd,1716),(0x22ce,1500),
    (0x22cf,1500),(0x22d0,1716),(0x22d1,1716),(0x22d2,1716),(0x22d3,1716),(0x22d4,1716),(0x22d5,1716),(0x22d6,1716),
    (0x22d7,1716),(0x22d8,2913),(0x22d9,2913),(0x22da,1716),(0x22db,1716),(0x22dc,1716),(0x22dd,1716),(0x22de,1716),
    (0x22df,1716),(0x22e0,1716),(0x22e1,1716),(0x22e2,1716),(0x22e3,1716),(0x22e4,1716),(0x22e5,1716),(0x22e6,1716),
    (0x22e7,1716),(0x22e8,1716),(0x22e9,1716),(0x22ea,1716),(0x22eb,1716),(0x22ec,1716),(0x22ed,1716),(0x22ee,2048),
    (0x22ef,2048),(0x22f0,2048),(0x22f1,2048),(0x22f2,2048),(0x22f3,1784),(0x22f4,1470),(0x22f5,1784),(0x22f6,1784),
    (0x22f7,1470),(0x22f8,1784),(0x22f9,1784),(0x22fa,2048),(0x22fb,1784),(0x22fc,1470),(0x22fd,1784),(0x22fe,1470),
    (0x22ff,1784),
];

/// Advance of one character at `size`.
pub fn char_width(c: char, size: f32) -> f32 {
    let w = match ADVANCES.binary_search_by_key(&(c as u32), |e| e.0) {
        Ok(i) => ADVANCES[i].1,
        Err(_) => FALLBACK,
    };
    w as f32 * size / UNITS
}

/// Width of a single line of plain text at `size` (no `$math$` handling).
pub fn plain_width(text: &str, size: f32) -> f32 {
    text.chars().map(|c| char_width(c, size)).sum()
}

/// Width of a single line of text at `size`; `$...$` segments count at their typeset width.
pub fn text_width(text: &str, size: f32) -> f32 {
    if text.contains('$') {
        crate::rich::width(text, size)
    } else {
        plain_width(text, size)
    }
}

/// Wrap `text` to `max_width` scene units: greedy word wrap, hard breaks at `\n`, over-long words split by character.
/// Returns `(line, offset)`; `offset` is the char index of the line's first character in `text`.
pub fn wrap_offsets(text: &str, size: f32, max_width: f32) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = vec![];
    let fits = |s: &str| text_width(s, size) <= max_width + 1e-3;
    let mut base = 0usize;
    for para in text.split('\n') {
        let chars: Vec<char> = para.chars().collect();
        let in_math = crate::rich::math_flags(&chars);
        // words with their char offsets within the paragraph
        let mut words: Vec<(String, usize)> = vec![];
        let mut i = 0;
        while i < chars.len() {
            if chars[i] == ' ' {
                i += 1;
                continue;
            }
            let st = i;
            while i < chars.len() && (chars[i] != ' ' || in_math[i]) {
                i += 1;
            }
            words.push((chars[st..i].iter().collect(), st));
        }
        let mut line = String::new();
        let mut line_off = 0usize;
        for (w, off) in words {
            let cand = if line.is_empty() { w.clone() } else { format!("{line} {w}") };
            if fits(&cand) {
                if line.is_empty() {
                    line_off = off;
                }
                line = cand;
                continue;
            }
            if !line.is_empty() {
                out.push((std::mem::take(&mut line), base + line_off));
            }
            if fits(&w) || w.contains('$') {
                // a `$math$` word is never split
                line = w;
                line_off = off;
            } else {
                // split the long word
                let (mut cur, mut cur_off) = (String::new(), off);
                for (k, ch) in w.chars().enumerate() {
                    let mut t = cur.clone();
                    t.push(ch);
                    if !cur.is_empty() && !fits(&t) {
                        out.push((std::mem::take(&mut cur), base + cur_off));
                        cur_off = off + k;
                    }
                    cur.push(ch);
                }
                line = cur;
                line_off = cur_off;
            }
        }
        if !line.is_empty() || words_empty(&chars) {
            out.push((line, base + line_off));
        }
        base += chars.len() + 1;
    }
    if out.is_empty() {
        out.push((String::new(), 0));
    }
    out
}

fn words_empty(chars: &[char]) -> bool {
    chars.iter().all(|c| *c == ' ')
}

/// Just the wrapped lines.
pub fn wrap(text: &str, size: f32, max_width: f32) -> Vec<String> {
    wrap_offsets(text, size, max_width).into_iter().map(|l| l.0).collect()
}

/// Number of lines `text` takes at `max_width` (1 when `max_width` is `None`; hard `\n` breaks always count).
pub fn line_count(text: &str, size: f32, max_width: Option<f32>) -> usize {
    match max_width {
        Some(w) => wrap(text, size, w).len(),
        None => text.split('\n').count().max(1),
    }
}

/// Widest line of the wrapped text.
pub fn wrapped_width(text: &str, size: f32, max_width: Option<f32>) -> f32 {
    match max_width {
        Some(w) => wrap(text, size, w).iter().map(|l| text_width(l, size)).fold(0.0, f32::max),
        None => text.split('\n').map(|l| text_width(l, size)).fold(0.0, f32::max),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breaks_at_spaces_and_respects_width() {
        let t = "the quick brown fox jumps over the lazy dog";
        let lines = wrap(t, 20.0, 200.0);
        assert!(lines.len() > 1);
        for l in &lines {
            assert!(text_width(l, 20.0) <= 200.0 + 0.01, "{l}");
        }
        assert_eq!(lines.join(" "), t);
    }

    #[test]
    fn short_text_is_one_line_and_newlines_break() {
        assert_eq!(wrap("hi there", 20.0, 500.0), vec!["hi there"]);
        assert_eq!(wrap("a\nb", 20.0, 500.0), vec!["a", "b"]);
        assert_eq!(wrap("", 20.0, 100.0), vec![""]);
    }

    #[test]
    fn long_word_is_split_by_character() {
        let lines = wrap("abcdefghijklmnopqrstuvwxyz", 20.0, 100.0);
        assert!(lines.len() > 2);
        assert_eq!(lines.concat(), "abcdefghijklmnopqrstuvwxyz");
        assert!(lines.iter().all(|l| text_width(l, 20.0) <= 100.01));
    }

    #[test]
    fn offsets_index_the_original_text() {
        let t = "alpha beta gamma delta";
        let chars: Vec<char> = t.chars().collect();
        for (l, off) in wrap_offsets(t, 20.0, 110.0) {
            let n = l.chars().count();
            assert_eq!(chars[off..off + n].iter().collect::<String>(), l);
        }
    }

    #[test]
    fn table_is_sorted() {
        assert!(ADVANCES.windows(2).all(|w| w[0].0 < w[1].0));
    }
}
