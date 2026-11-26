//! Text templates: `"a = {a:.2f}"`, `"{2*a+1}"`. `{{` and `}}` are literal braces.
use crate::expr::Expr;

#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    Lit(String),
    /// `src` is an expression over trackers; `decimals` comes from a `.Nf` format spec.
    Expr { src: String, decimals: Option<usize> },
}

/// Split a template into literal and expression parts.
pub fn parse(s: &str) -> Result<Vec<Part>, String> {
    let mut parts = Vec::new();
    let mut lit = String::new();
    let cs: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        match cs[i] {
            // `\$` and `$...$` pass through untouched: braces inside inline math are TeX, not templates
            '\\' if cs.get(i + 1) == Some(&'$') => {
                lit.push_str("\\$");
                i += 2;
            }
            '$' => match crate::rich::close(&cs, i) {
                Some(j) => {
                    lit.extend(cs[i..=j].iter());
                    i = j + 1;
                }
                None => {
                    lit.push('$');
                    i += 1;
                }
            },
            '{' if cs.get(i + 1) == Some(&'{') => {
                lit.push('{');
                i += 2;
            }
            '}' if cs.get(i + 1) == Some(&'}') => {
                lit.push('}');
                i += 2;
            }
            '}' => return Err("unmatched `}` (write `}}` for a literal brace)".into()),
            '{' => {
                let Some(end) = cs[i + 1..].iter().position(|c| *c == '}') else {
                    return Err("unclosed `{` (write `{{` for a literal brace)".into());
                };
                let body: String = cs[i + 1..i + 1 + end].iter().collect();
                let (src, spec) = match body.rfind(':') {
                    Some(k) => (body[..k].trim().to_string(), Some(body[k + 1..].trim().to_string())),
                    None => (body.trim().to_string(), None),
                };
                if src.is_empty() {
                    return Err("empty `{}` in text".into());
                }
                let decimals = match spec {
                    None => None,
                    Some(sp) => {
                        let n = sp.strip_prefix('.').and_then(|r| r.strip_suffix('f')).and_then(|r| r.parse::<usize>().ok());
                        match n {
                            Some(n) if n <= 12 => Some(n),
                            _ => return Err(format!("unsupported format `{sp}` in `{{{body}}}` (use `.2f` style)")),
                        }
                    }
                };
                if !lit.is_empty() {
                    parts.push(Part::Lit(std::mem::take(&mut lit)));
                }
                parts.push(Part::Expr { src, decimals });
                i += end + 2;
            }
            c => {
                lit.push(c);
                i += 1;
            }
        }
    }
    if !lit.is_empty() {
        parts.push(Part::Lit(lit));
    }
    Ok(parts)
}

/// Expressions used by a template (for validation and precompiling).
pub fn exprs(s: &str) -> Vec<String> {
    parse(s)
        .map(|ps| ps.into_iter().filter_map(|p| if let Part::Expr { src, .. } = p { Some(src) } else { None }).collect())
        .unwrap_or_default()
}

/// Validation errors for a template: syntax, expression syntax and unknown trackers.
pub fn check(s: &str, trackers: &[String]) -> Vec<String> {
    let parts = match parse(s) {
        Ok(p) => p,
        Err(e) => return vec![e],
    };
    let mut errs = Vec::new();
    for p in parts {
        if let Part::Expr { src, .. } = p {
            match Expr::parse(&src) {
                Err(e) => errs.push(format!("`{{{src}}}`: {e}")),
                Ok(ex) => {
                    let mut vs = Vec::new();
                    ex.free_vars(&mut vs);
                    for v in vs.into_iter().filter(|v| !trackers.contains(v)) {
                        errs.push(format!("`{{{src}}}`: unknown tracker `{v}`"));
                    }
                }
            }
        }
    }
    errs
}

/// Default number format: up to 4 decimals, trailing zeros trimmed.
pub fn fmt_default(v: f64) -> String {
    let s = format!("{:.4}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" || s.is_empty() { "0".into() } else { s.into() }
}

fn fmt_fixed(v: f64, n: usize) -> String {
    let s = format!("{:.*}", n, v);
    // avoid "-0.00"
    if s.starts_with('-') && s[1..].chars().all(|c| c == '0' || c == '.') { s[1..].to_string() } else { s }
}

/// Render with `eval` giving each expression's value (None -> `?`). A template that fails to parse is returned verbatim.
pub fn render(s: &str, eval: &dyn Fn(&str) -> Option<f64>) -> String {
    let Ok(parts) = parse(s) else { return s.to_string() };
    if !s.contains('{') && !s.contains('}') {
        return s.to_string();
    }
    parts
        .iter()
        .map(|p| match p {
            Part::Lit(l) => l.clone(),
            Part::Expr { src, decimals } => match eval(src) {
                Some(v) => match decimals {
                    Some(n) => fmt_fixed(v, *n),
                    None => fmt_default(v),
                },
                None => "?".into(),
            },
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(src: &str) -> Option<f64> {
        Expr::parse(src).ok()?.eval(&[("a", 1.23456), ("b", -0.001)]).ok()
    }

    #[test]
    fn renders_fixed_and_default() {
        assert_eq!(render("a = {a:.2f}", &ev), "a = 1.23");
        assert_eq!(render("{2*a:.1f}!", &ev), "2.5!");
        assert_eq!(render("{a}", &ev), "1.2346");
        assert_eq!(render("{b:.2f}", &ev), "0.00");
        assert_eq!(render("{{x}} {a:.0f}", &ev), "{x} 1");
        assert_eq!(render("plain", &ev), "plain");
        assert_eq!(render(r"$\frac{k}{t}$ at {a:.1f}", &ev), r"$\frac{k}{t}$ at 1.2");
        assert_eq!(render(r"a \$ {a:.0f} $e^{kt}$", &ev), r"a \$ 1 $e^{kt}$");
        assert_eq!(render("{zz}", &ev), "?");
    }

    #[test]
    fn checks() {
        let tr = vec!["a".to_string()];
        assert!(check("{a:.2f} {a+1}", &tr).is_empty());
        assert!(check("{q}", &tr)[0].contains("unknown tracker `q`"));
        assert!(!check("{a", &tr).is_empty());
        assert!(!check("a}", &tr).is_empty());
        assert!(!check("{a:x}", &tr).is_empty());
        assert!(!check("{}", &tr).is_empty());
        assert!(!check("{a+}", &tr).is_empty());
    }
}
