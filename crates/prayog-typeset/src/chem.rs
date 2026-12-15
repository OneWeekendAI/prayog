//! `\ce{..}` (mhchem subset): translates the chemistry source into the TeX-math subset the
//! parser already understands (upright element names, subscript digits, `^{..}` charges,
//! `\xrightarrow` style arrows), so layout needs no chemistry-specific code beyond the arrows.

const STATES: [&str; 4] = ["(aq)", "(s)", "(l)", "(g)"];

/// Translate the body of `\ce{..}` to math TeX.
pub(crate) fn to_tex(src: &str) -> Result<String, String> {
    let c: Vec<char> = src.chars().collect();
    tr(&c, 0)
}

fn matching(c: &[char], open_at: usize, open: char, close: char) -> Option<usize> {
    let mut depth = 0;
    for (j, &ch) in c.iter().enumerate().skip(open_at) {
        if ch == open {
            depth += 1;
        } else if ch == close {
            depth -= 1;
            if depth == 0 {
                return Some(j);
            }
        }
    }
    None
}

fn starts(c: &[char], i: usize, pat: &str) -> bool {
    pat.chars().enumerate().all(|(k, p)| c.get(i + k) == Some(&p))
}

/// A `+`/`-` at `k` that ends a species (end, space or punctuation after it; not `->`, not an
/// operator joining two species) is a charge.
fn trailing_sign(c: &[char], k: usize) -> bool {
    match c.get(k) {
        Some('+') | Some('-') => {}
        _ => return false,
    }
    if c[k] == '-' && c.get(k + 1) == Some(&'>') {
        return false;
    }
    if c.get(k + 1) == Some(&'(') {
        // `Ag+(aq)`: a state symbol after the sign; any other bracket starts a new species.
        return STATES.iter().any(|s| starts(c, k + 1, s));
    }
    c.get(k + 1).is_none_or(|n| !(n.is_alphanumeric() || *n == '\\'))
}

fn tr(c: &[char], depth: usize) -> Result<String, String> {
    if depth > 16 {
        return Err("\\ce nested too deeply".into());
    }
    let mut out = String::new();
    let mut i = 0;
    // Previous token allows subscript digits (an element, a letter run or a closing bracket).
    let mut can_sub = false;
    // Previous token can carry a script (otherwise a script gets an empty base: `{}^{14}C`).
    let mut atom = false;
    let mut space = false;
    // Output is empty or ends in an operator/arrow, so no thin separating space is needed.
    let mut at_op = true;
    // Element symbols so far in the current species: `Fe3+` (one) is a bare ion with a charge, `NO3-` (two) a subscript then a charge.
    let mut elems = 0usize;
    while i < c.len() {
        let ch = c[i];
        if ch.is_whitespace() {
            elems = 0;
            space = true;
            i += 1;
            continue;
        }
        // Arrows, optionally with `[above]` and `[above][below]`.
        let arrow = [("<=>", "xrightleftharpoons"), ("<->", "xleftrightarrow"), ("->", "xrightarrow"), ("<-", "xleftarrow")].into_iter().find(|(p, _)| starts(c, i, p));
        if let Some((pat, cmd)) = arrow {
            i += pat.len();
            elems = 0;
            let mut labels: Vec<String> = Vec::new();
            while labels.len() < 2 && c.get(i) == Some(&'[') {
                let Some(end) = matching(c, i, '[', ']') else { return Err("unclosed [ after arrow".into()) };
                labels.push(tr(&c[i + 1..end], depth + 1)?);
                i = end + 1;
            }
            out.push_str(&format!("\\{cmd}"));
            if labels.len() == 2 {
                out.push_str(&format!("[{}]", labels[1]));
            }
            out.push_str(&format!("{{{}}}", labels.first().map(String::as_str).unwrap_or("")));
            (can_sub, atom, space, at_op) = (false, false, false, true);
            continue;
        }
        let prev_ws = i == 0 || c[i - 1].is_whitespace();
        let next = c.get(i + 1).copied();
        let next_ws = next.is_none_or(|n| n.is_whitespace());
        if space && !at_op && !matches!(ch, '+' | '=' | '-') {
            out.push_str("\\,");
        }
        space = false;
        match ch {
            '+' | '-' | '=' => {
                // A spaced operator (or `+` between two species) is a real operator.
                let spaced = prev_ws && next_ws;
                if ch != '=' && !prev_ws && atom && trailing_sign(c, i) {
                    // mhchem: a sign glued to the end of a species is its charge (`H+`, `Cl-`, `e-`).
                    out.push_str(&format!("^{{{ch}}}"));
                    (can_sub, at_op) = (false, false);
                    i += 1;
                    continue;
                }
                let joins = ch == '+' && !prev_ws && next.is_some_and(|n| n.is_alphanumeric() || n == '(');
                let sym = if ch == '-' { "-" } else if ch == '+' { "+" } else { "=" };
                if spaced || joins {
                    out.push_str(sym);
                    at_op = true;
                } else {
                    out.push_str(&format!("{{{sym}}}"));
                    at_op = false;
                }
                (can_sub, atom, elems) = (false, false, 0);
                i += 1;
            }
            '^' | '_' => {
                i += 1;
                let mut body = String::new();
                if c.get(i) == Some(&'{') {
                    let Some(end) = matching(c, i, '{', '}') else { return Err("unclosed { in \\ce".into()) };
                    body = tr(&c[i + 1..end], depth + 1)?;
                    i = end + 1;
                } else if ch == '^' {
                    // `^2-`, `^3+`, `^-`, `^+`: digits then an optional sign (not the `-` of `->`).
                    while c.get(i).is_some_and(|d| d.is_ascii_digit()) {
                        body.push(c[i]);
                        i += 1;
                    }
                    if let Some(&s) = c.get(i) {
                        if (s == '+' || s == '-') && !(s == '-' && c.get(i + 1) == Some(&'>')) {
                            body.push(s);
                            i += 1;
                        }
                    }
                    if body.is_empty() {
                        if let Some(&o) = c.get(i) {
                            body.push(o);
                            i += 1;
                        }
                    }
                } else if let Some(&o) = c.get(i) {
                    body.push(o);
                    i += 1;
                }
                if !atom {
                    out.push_str("{}");
                }
                out.push_str(&format!("{ch}{{{body}}}"));
                (can_sub, at_op) = (false, false);
                atom = true;
            }
            '(' => {
                if let Some(st) = STATES.iter().find(|s| starts(c, i, s)) {
                    out.push_str(&format!("\\text{{{st}}}"));
                    i += st.len();
                    (can_sub, atom) = (false, true);
                } else {
                    out.push('(');
                    i += 1;
                    (can_sub, atom) = (false, false);
                }
                at_op = false;
            }
            ')' | ']' => {
                out.push(ch);
                i += 1;
                (can_sub, atom, at_op) = (true, true, false);
            }
            '[' => {
                out.push(ch);
                i += 1;
                (can_sub, atom, at_op) = (false, false, false);
            }
            '*' => {
                out.push_str("{\\cdot}");
                i += 1;
                (can_sub, atom, at_op) = (false, false, false);
            }
            '{' => {
                let Some(end) = matching(c, i, '{', '}') else { return Err("unclosed { in \\ce".into()) };
                out.push_str(&format!("{{{}}}", tr(&c[i + 1..end], depth + 1)?));
                i = end + 1;
                (can_sub, atom, at_op) = (false, true, false);
            }
            '\\' => {
                let mut j = i + 1;
                if c.get(j).is_some_and(|d| d.is_ascii_alphabetic()) {
                    while c.get(j).is_some_and(|d| d.is_ascii_alphabetic()) {
                        j += 1;
                    }
                } else if j < c.len() {
                    j += 1;
                }
                out.extend(&c[i..j]);
                if c[i + 1..j].iter().all(|d| d.is_ascii_alphabetic()) {
                    out.push(' ');
                }
                i = j;
                // Text-like commands take their braced argument verbatim.
                if matches!(out.rsplit('\\').next().map(str::trim), Some("text" | "textrm" | "mathrm" | "mbox")) && c.get(i) == Some(&'{') {
                    let Some(end) = matching(c, i, '{', '}') else { return Err("unclosed { in \\ce".into()) };
                    out.extend(&c[i..=end]);
                    i = end + 1;
                }
                (can_sub, atom, at_op) = (false, true, false);
            }
            d if d.is_ascii_digit() => {
                let mut j = i;
                while c.get(j).is_some_and(|d| d.is_ascii_digit()) {
                    j += 1;
                }
                // Decimal coefficient such as `0.5`.
                if !can_sub && c.get(j) == Some(&'.') && c.get(j + 1).is_some_and(|d| d.is_ascii_digit()) {
                    j += 1;
                    while c.get(j).is_some_and(|d| d.is_ascii_digit()) {
                        j += 1;
                    }
                }
                let digits: String = c[i..j].iter().collect();
                if can_sub && !prev_ws && trailing_sign(c, j) && (c[i - 1] == ']' || (elems == 1 && c[i - 1].is_ascii_alphabetic())) {
                    // `Fe3+`, `[Cu(NH3)4]2+`: digits then a trailing sign are a charge.
                    out.push_str(&format!("^{{{digits}{}}}", c[j]));
                    j += 1;
                } else if can_sub && !prev_ws {
                    out.push_str(&format!("_{{{digits}}}"));
                    atom = true;
                } else {
                    out.push_str(&digits);
                    atom = true;
                }
                can_sub = false;
                at_op = false;
                i = j;
            }
            l if l.is_ascii_alphabetic() => {
                // An element (`Ca`) or a run of lowercase letters (`aq`, `e`).
                let mut j = i + 1;
                while c.get(j).is_some_and(|d| d.is_ascii_lowercase()) {
                    j += 1;
                }
                if l.is_ascii_uppercase() && j - i > 3 {
                    j = i + 2;
                }
                let name: String = c[i..j].iter().collect();
                elems += 1;
                out.push_str(&format!("\\mathrm{{{name}}}"));
                i = j;
                (can_sub, atom, at_op) = (true, true, false);
            }
            other => {
                out.push(other);
                i += 1;
                (can_sub, atom, at_op) = (false, false, false);
            }
        }
    }
    Ok(out)
}
