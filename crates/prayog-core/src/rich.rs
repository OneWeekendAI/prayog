//! Inline math in plain text: `"sum is $\frac{n(n+1)}{2}$ here"`. Text is split into plain runs
//! and `$...$` math segments; `\$` is a literal dollar. Math is typeset with `prayog-typeset` at the
//! text size on the text baseline and wraps as one unit. Invalid TeX falls back to its source text.
use crate::display::Item;
use crate::math;

#[derive(Debug, Clone, PartialEq)]
pub enum Seg {
    Text(String),
    Math(String),
}

/// Index of the closing `$` for an opening `$` at `i` (an unescaped `$` after at least one char).
pub fn close(cs: &[char], i: usize) -> Option<usize> {
    let mut j = i + 1;
    while j < cs.len() {
        match cs[j] {
            '\\' => j += 2,
            '$' => return if j > i + 1 { Some(j) } else { None },
            _ => j += 1,
        }
    }
    None
}

/// Split into text and math segments (`\$` becomes `$` in text; an unmatched `$` stays literal).
pub fn segments(s: &str) -> Vec<Seg> {
    let cs: Vec<char> = s.chars().collect();
    let mut out: Vec<Seg> = vec![];
    let mut lit = String::new();
    let mut i = 0;
    while i < cs.len() {
        match cs[i] {
            '\\' if cs.get(i + 1) == Some(&'$') => {
                lit.push('$');
                i += 2;
            }
            '$' => match close(&cs, i) {
                Some(j) => {
                    if !lit.is_empty() {
                        out.push(Seg::Text(std::mem::take(&mut lit)));
                    }
                    out.push(Seg::Math(cs[i + 1..j].iter().collect()));
                    i = j + 1;
                }
                None => {
                    lit.push('$');
                    i += 1;
                }
            },
            c => {
                lit.push(c);
                i += 1;
            }
        }
    }
    if !lit.is_empty() {
        out.push(Seg::Text(lit));
    }
    out
}

/// Per char: is it part of a `$...$` span (delimiters included)? Used to keep math in one word when wrapping.
pub fn math_flags(cs: &[char]) -> Vec<bool> {
    let mut f = vec![false; cs.len()];
    let mut i = 0;
    while i < cs.len() {
        if cs[i] == '\\' && cs.get(i + 1) == Some(&'$') {
            i += 2;
        } else if cs[i] == '$' {
            match close(cs, i) {
                Some(j) => {
                    f[i..=j].iter_mut().for_each(|x| *x = true);
                    i = j + 1;
                }
                None => i += 1,
            }
        } else {
            i += 1;
        }
    }
    f
}

/// Width (scene px) of a math segment at text size `size`, or `None` when the TeX is invalid.
pub fn math_width(tex: &str, size: f32) -> Option<f32> {
    math::layout(tex, false).ok().map(|l| l.width * size * x_height_scale())
}

/// x-height of the caption face (DejaVu Sans) in em.
const TEXT_X_HEIGHT: f32 = 0.547;

/// Factor that makes inline math (STIX Two Math, whose x-height is smaller) as tall as the
/// surrounding caption text: caption x-height over math x-height.
pub fn x_height_scale() -> f32 {
    use std::sync::OnceLock;
    static K: OnceLock<f32> = OnceLock::new();
    *K.get_or_init(|| match math::layout("x", false) {
        Ok(l) => {
            let h = l.shapes.iter().map(|s| (s.bbox[3] - s.bbox[1]).abs()).fold(0.0_f32, f32::max);
            if h > 0.05 { TEXT_X_HEIGHT / h } else { 1.0 }
        }
        Err(_) => 1.0,
    })
}

/// Rendered width of a line that may contain math.
pub fn width(text: &str, size: f32) -> f32 {
    segments(text)
        .iter()
        .map(|s| match s {
            Seg::Text(t) => crate::text::plain_width(t, size),
            Seg::Math(m) => math_width(m, size).unwrap_or_else(|| crate::text::plain_width(m, size)),
        })
        .sum()
}

/// Display items for one line: text runs as `Item::Text`, math as shapes, on one baseline.
/// `shown` counts source characters revealed from the start of the line (typewriter).
#[allow(clippy::too_many_arguments)]
pub fn line_items(line: &str, pos: [f32; 2], size: f32, color: &str, align: &str, opacity: f32, shown: Option<usize>, palette: &std::collections::BTreeMap<String, String>) -> Vec<Item> {
    let segs = segments(line);
    let total = width(line, size);
    let mut x = match align {
        "center" => pos[0] - total / 2.0,
        "right" => pos[0] - total,
        _ => pos[0],
    };
    let mut out = vec![];
    let mut used = 0usize;
    let empty = std::collections::BTreeMap::new();
    let none = std::collections::HashMap::new();
    for seg in segs {
        let (src_len, w) = match &seg {
            Seg::Text(t) => (t.chars().count(), crate::text::plain_width(t, size)),
            Seg::Math(m) => (m.chars().count() + 2, math_width(m, size).unwrap_or_else(|| crate::text::plain_width(m, size))),
        };
        let avail = shown.map(|k| k.saturating_sub(used));
        match &seg {
            Seg::Text(t) => emit_text(&mut out, t, x, pos[1], size, color, opacity, avail),
            Seg::Math(m) => match math::layout(m, false) {
                Ok(lay) => {
                    if avail.is_none_or(|a| a >= src_len) {
                        let place = math::Place { anchor: [x, pos[1]], size: size * x_height_scale(), align: "left" };
                        out.extend(math::items(&lay, &place, color, &empty, &none, palette, opacity, 1.0, math::Reveal::Glyph));
                    }
                }
                Err(_) => emit_text(&mut out, m, x, pos[1], size, color, opacity, avail),
            },
        }
        x += w;
        used += src_len;
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn emit_text(out: &mut Vec<Item>, t: &str, x: f32, y: f32, size: f32, color: &str, opacity: f32, avail: Option<usize>) {
    let n = t.chars().count();
    let shown = match avail {
        None => None,
        Some(0) => return,
        Some(a) if a >= n => None,
        Some(a) => Some(a as u32),
    };
    if n > 0 {
        out.push(Item::Text { id: String::new(), pos: [x, y], text: t.to_string(), size, color: color.to_string(), align: "left".into(), opacity, rotate: 0.0, shown });
    }
}

/// Readable plain text (captions in WebVTT): `$\frac{n(n+1)}{2}$` reads `n(n+1)/2`.
pub fn plain(s: &str) -> String {
    segments(s)
        .iter()
        .map(|g| match g {
            Seg::Text(t) => t.clone(),
            Seg::Math(m) => math_plain(m),
        })
        .collect()
}

fn symbol_plain(name: &str) -> Option<&'static str> {
    Some(match name {
        "cdot" => "·",
        "times" => "×",
        "div" => "÷",
        "pm" => "±",
        "mp" => "∓",
        "le" | "leq" => "<=",
        "ge" | "geq" => ">=",
        "ne" | "neq" => "!=",
        "approx" => "≈",
        "equiv" => "≡",
        "to" | "rightarrow" => "->",
        "leftarrow" => "<-",
        "Rightarrow" | "implies" | "Longrightarrow" => "=>",
        "Leftarrow" | "impliedby" => "<=",
        "iff" | "Leftrightarrow" | "Longleftrightarrow" => "<=>",
        "mid" | "vert" | "lvert" | "rvert" => "|",
        "infty" => "∞",
        "sum" => "Σ",
        "prod" => "Π",
        "int" => "∫",
        "in" => "∈",
        "notin" => "∉",
        "subset" => "⊂",
        "subseteq" => "⊆",
        "cup" => "∪",
        "cap" => "∩",
        "forall" => "∀",
        "exists" => "∃",
        "partial" => "∂",
        "nabla" => "∇",
        "ldots" | "cdots" | "dots" => "...",
        "alpha" => "α",
        "beta" => "β",
        "gamma" => "γ",
        "delta" => "δ",
        "epsilon" | "varepsilon" => "ε",
        "theta" => "θ",
        "lambda" => "λ",
        "mu" => "μ",
        "pi" => "π",
        "rho" => "ρ",
        "sigma" => "σ",
        "tau" => "τ",
        "phi" | "varphi" => "φ",
        "omega" => "ω",
        "Delta" => "Δ",
        "Sigma" => "Σ",
        "Omega" => "Ω",
        "langle" => "<",
        "rangle" => ">",
        "{" | "lbrace" => "{",
        "}" | "rbrace" => "}",
        "," | ";" | ":" | "quad" | "qquad" | " " | "enspace" => " ",
        "!" => "",
        _ => return None,
    })
}

/// Plain-text reading of TeX math (best effort; never fails).
pub fn math_plain(tex: &str) -> String {
    let cs: Vec<char> = tex.chars().collect();
    let mut i = 0;
    let s = conv(&cs, &mut i, false);
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn atomic(s: &str) -> bool {
    let mut depth = 0i32;
    for c in s.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            '+' | '-' | '=' | '/' | ' ' | '<' | '>' if depth <= 0 => return false,
            _ => {}
        }
    }
    true
}

fn paren(s: String) -> String {
    if atomic(&s) { s } else { format!("({s})") }
}

/// One argument: a braced group or a single token (char or command).
fn arg(cs: &[char], i: &mut usize) -> String {
    while cs.get(*i) == Some(&' ') {
        *i += 1;
    }
    match cs.get(*i) {
        Some('{') => {
            *i += 1;
            conv(cs, i, true)
        }
        Some('\\') => {
            let st = *i;
            *i += 1;
            while cs.get(*i).is_some_and(|c| c.is_ascii_alphabetic()) {
                *i += 1;
            }
            if *i == st + 1 {
                *i += 1;
            }
            let mut j = st;
            conv_one(cs, &mut j, *i)
        }
        Some(c) => {
            *i += 1;
            c.to_string()
        }
        None => String::new(),
    }
}

/// Convert the single command spanning `cs[*j..end]`.
fn conv_one(cs: &[char], j: &mut usize, end: usize) -> String {
    let mut k = 0;
    let sub: Vec<char> = cs[*j..end].to_vec();
    let s = conv(&sub, &mut k, false);
    *j = end;
    s
}

fn conv(cs: &[char], i: &mut usize, until_close: bool) -> String {
    let mut out = String::new();
    while *i < cs.len() {
        let c = cs[*i];
        match c {
            '{' => {
                *i += 1;
                let g = conv(cs, i, true);
                out.push_str(&g);
            }
            '}' => {
                *i += 1;
                if until_close {
                    return out;
                }
            }
            '^' | '_' => {
                *i += 1;
                let a = arg(cs, i);
                out.push(c);
                if a.chars().count() > 1 && !a.chars().all(char::is_alphanumeric) {
                    out.push_str(&format!("({a})"));
                } else {
                    out.push_str(&a);
                }
            }
            '\\' => {
                *i += 1;
                let st = *i;
                while cs.get(*i).is_some_and(|c| c.is_ascii_alphabetic()) {
                    *i += 1;
                }
                let name: String = if *i == st {
                    *i += 1;
                    cs.get(st).map(|c| c.to_string()).unwrap_or_default()
                } else {
                    cs[st..*i].iter().collect()
                };
                match name.as_str() {
                    "frac" | "dfrac" | "tfrac" => {
                        let a = arg(cs, i);
                        let b = arg(cs, i);
                        out.push_str(&format!("{}/{}", paren(a), paren(b)));
                    }
                    "binom" => {
                        let a = arg(cs, i);
                        let b = arg(cs, i);
                        out.push_str(&format!("C({a},{b})"));
                    }
                    "sqrt" => {
                        let a = arg(cs, i);
                        out.push_str(&format!("√({a})"));
                    }
                    "text" | "textrm" | "mathrm" | "mathbf" | "mathbb" | "mathcal" | "operatorname" | "boldsymbol" | "mathit" | "mathsf" | "mathtt" | "textnormal" => {
                        out.push_str(&arg(cs, i));
                    }
                    "left" | "right" | "middle" | "big" | "Big" | "bigg" | "Bigg" | "bigl" | "bigr" | "Bigl" | "Bigr" | "biggl" | "biggr" | "Biggl" | "Biggr" | "limits" | "nolimits" => {
                        if cs.get(*i) == Some(&'.') {
                            *i += 1;
                        }
                    }
                    "phantom" | "hphantom" | "vphantom" => {
                        let _ = arg(cs, i);
                    }
                    "hat" | "bar" | "vec" | "tilde" | "dot" | "overline" | "underline" => out.push_str(&arg(cs, i)),
                    n => match symbol_plain(n) {
                        Some(s) => {
                            out.push_str(s);
                            if s == "|" {
                                while cs.get(*i) == Some(&' ') {
                                    *i += 1;
                                }
                            }
                        }
                        None => {
                            if n.chars().count() > 1 {
                                out.push_str(n); // sin, cos, lim, ln, ...
                            }
                        }
                    },
                }
            }
            c => {
                out.push(c);
                *i += 1;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_segments_and_escapes() {
        assert_eq!(segments("a $x$ b"), vec![Seg::Text("a ".into()), Seg::Math("x".into()), Seg::Text(" b".into())]);
        assert_eq!(segments(r"cost \$5 or $y$"), vec![Seg::Text("cost $5 or ".into()), Seg::Math("y".into())]);
        assert_eq!(segments("lone $ sign"), vec![Seg::Text("lone $ sign".into())]);
        assert_eq!(segments("$$"), vec![Seg::Text("$$".into())]);
    }

    #[test]
    fn plain_reads_math() {
        assert_eq!(plain(r"sum is $\frac{n(n+1)}{2}$."), "sum is n(n+1)/2.");
        assert_eq!(plain(r"$P(A\mid B)=\frac{P(B\mid A)P(A)}{P(B)}$"), "P(A|B)=P(B|A)P(A)/P(B)");
        assert_eq!(plain(r"$\frac{a+b}{c}$ and $x^2$, $x^{n+1}$, $\sqrt{2}$"), "(a+b)/c and x^2, x^(n+1), √(2)");
        assert_eq!(plain(r"$\le \pi \cdot r^2$"), "<= π · r^2");
    }
}
