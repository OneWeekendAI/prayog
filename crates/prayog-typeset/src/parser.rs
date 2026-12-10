//! TeX-math subset parser producing a `PNode` tree (turned into a `MathAst` by the caller).

use crate::ast::{ArrowKind, Class, MatrixEnv, NodeKind, PNode};
use crate::font::font;
use crate::TypesetError;

type Res<T> = Result<T, TypesetError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FontStyle {
    Italic,
    Upright,
    Bold,
    BoldItalic,
    Script,
    Fraktur,
    DoubleStruck,
    Sans,
    Mono,
}

struct Parser {
    s: Vec<char>,
    i: usize,
    style: FontStyle,
    in_left: usize,
    stop_bracket: bool,
    depth: usize,
}

const MAX_DEPTH: usize = 64;

pub(crate) fn parse(tex: &str) -> Res<PNode> {
    let mut p = Parser { s: tex.chars().collect(), i: 0, style: FontStyle::Italic, in_left: 0, stop_bracket: false, depth: 0 };
    let items = p.parse_list()?;
    p.skip_ws();
    if p.i < p.s.len() {
        let at = p.i;
        return match p.s[at] {
            '}' => p.err("unmatched }", at),
            '&' => p.err("& outside of a matrix environment", at),
            '\\' => {
                let name = p.peek_cmd().unwrap_or_default();
                match name.as_str() {
                    "right" => p.err("\\right without a matching \\left", at),
                    "\\" => p.err("\\\\ outside of a matrix environment", at),
                    "end" => p.err("\\end without a matching \\begin", at),
                    _ => p.err("unexpected input", at),
                }
            }
            _ => p.err("unexpected input", at),
        };
    }
    Ok(PNode::new(NodeKind::Row, items))
}

fn sym(ch: char, class: Class) -> PNode {
    PNode::leaf(NodeKind::Symbol { ch, class })
}

/// The glyph for one more prime after `ch` (′ → ″ → ‴ → ⁗).
fn prime_glyph_run(ch: char) -> Option<char> {
    match ch {
        '\u{2032}' => Some('\u{2033}'),
        '\u{2033}' => Some('\u{2034}'),
        '\u{2034}' => Some('\u{2057}'),
        _ => None,
    }
}

fn row(items: Vec<PNode>) -> PNode {
    PNode::new(NodeKind::Row, items)
}

impl Parser {
    fn err<T>(&self, msg: impl Into<String>, pos: usize) -> Res<T> {
        Err(TypesetError { message: msg.into(), pos: pos.min(self.s.len()) })
    }

    fn peek(&self) -> Option<char> {
        self.s.get(self.i).copied()
    }

    fn skip_ws(&mut self) {
        while let Some(c) = self.peek() {
            if c.is_whitespace() {
                self.i += 1;
            } else if c == '%' {
                while let Some(c) = self.peek() {
                    if c == '\n' {
                        break;
                    }
                    self.i += 1;
                }
            } else {
                break;
            }
        }
    }

    /// Command name at the cursor (which must be at a backslash), without consuming.
    fn peek_cmd(&self) -> Option<String> {
        if self.peek() != Some('\\') {
            return None;
        }
        let mut j = self.i + 1;
        let first = *self.s.get(j)?;
        if first.is_ascii_alphabetic() {
            let mut name = String::new();
            while let Some(&c) = self.s.get(j) {
                if c.is_ascii_alphabetic() {
                    name.push(c);
                    j += 1;
                } else {
                    break;
                }
            }
            Some(name)
        } else {
            Some(first.to_string())
        }
    }

    fn eat_cmd(&mut self) -> Option<String> {
        let name = self.peek_cmd()?;
        self.i += 1 + name.chars().count();
        Some(name)
    }

    /// Raw text of a `{...}` argument (nested braces kept balanced, result excludes the outer pair).
    fn raw_braced(&mut self, what: &str) -> Res<String> {
        self.skip_ws();
        let start = self.i;
        if self.peek() != Some('{') {
            return self.err(format!("expected {{ after {what}"), start);
        }
        self.i += 1;
        let mut depth = 1;
        let mut out = String::new();
        while let Some(c) = self.peek() {
            self.i += 1;
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Ok(out);
                    }
                }
                _ => {}
            }
            out.push(c);
        }
        self.err(format!("unterminated {{ in {what}"), start)
    }

    fn parse_list(&mut self) -> Res<Vec<PNode>> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return self.err("expression nested too deeply", self.i);
        }
        let mut items: Vec<PNode> = Vec::new();
        let mut color: Option<String> = None;
        let mut color_once: Option<String> = None;
        loop {
            self.skip_ws();
            let Some(c) = self.peek() else { break };
            match c {
                '}' | '&' => break,
                ']' if self.stop_bracket => break,
                '\\' => match self.peek_cmd().as_deref() {
                    Some("right") | Some("\\") | Some("end") => break,
                    Some("color") => {
                        self.eat_cmd();
                        let start = self.i;
                        let raw = self.raw_braced("\\color")?;
                        let name = raw.trim();
                        if name.is_empty() {
                            return self.err("empty colour name", start);
                        }
                        // `\color{c}{..}` colours just its argument; a bare `\color{c}` switches colour for the rest of the group.
                        self.skip_ws();
                        if self.peek() == Some('{') {
                            color_once = Some(name.to_string());
                        } else {
                            color = Some(name.to_string());
                        }
                        continue;
                    }
                    _ => {}
                },
                _ => {}
            }
            let mut node = self.parse_item()?;
            if let Some(col) = color_once.take() {
                node.color = Some(col);
            }
            if let Some(col) = &color {
                if node.color.is_none() {
                    node.color = Some(col.clone());
                }
            }
            items.push(node);
        }
        self.depth -= 1;
        Ok(items)
    }

    /// An atom with any following scripts and primes.
    fn parse_item(&mut self) -> Res<PNode> {
        self.skip_ws();
        let base = match self.peek() {
            Some('^') | Some('_') | Some('\'') => row(Vec::new()),
            _ => self.parse_atom()?,
        };
        let mut sub: Option<PNode> = None;
        let mut sup: Vec<PNode> = Vec::new();
        let mut explicit_sup = false;
        loop {
            self.skip_ws();
            let at = self.i;
            match self.peek() {
                Some('^') => {
                    self.i += 1;
                    if explicit_sup {
                        return self.err("double superscript", at);
                    }
                    explicit_sup = true;
                    sup.push(self.parse_arg()?);
                }
                Some('_') => {
                    self.i += 1;
                    if sub.is_some() {
                        return self.err("double subscript", at);
                    }
                    sub = Some(self.parse_arg()?);
                }
                Some('\'') => {
                    self.i += 1;
                    // Consecutive primes merge into one glyph: ′ ″ ‴ ⁗.
                    let merged = match sup.last_mut().map(|p| &mut p.kind) {
                        Some(NodeKind::Symbol { ch, .. }) if prime_glyph_run(*ch).is_some() && !explicit_sup => {
                            *ch = prime_glyph_run(*ch).unwrap_or(*ch);
                            true
                        }
                        _ => false,
                    };
                    if !merged {
                        sup.push(sym('\u{2032}', Class::Ord));
                    }
                }
                _ => break,
            }
        }
        if sub.is_none() && sup.is_empty() {
            return Ok(base);
        }
        let has_sub = sub.is_some();
        let has_sup = !sup.is_empty();
        let mut kids = vec![base];
        kids.extend(sub);
        if sup.len() == 1 {
            kids.extend(sup);
        } else if !sup.is_empty() {
            kids.push(row(sup));
        }
        Ok(PNode::new(NodeKind::Script { has_sub, has_sup }, kids))
    }

    /// A command argument: a `{group}` (as a Row) or one token.
    fn parse_arg(&mut self) -> Res<PNode> {
        self.skip_ws();
        let at = self.i;
        match self.peek() {
            None => self.err("missing argument", at),
            Some('{') => {
                let items = self.parse_group_items()?;
                Ok(row(items))
            }
            Some('}') | Some('&') | Some('^') | Some('_') => self.err("missing argument", at),
            Some('\\') => match self.peek_cmd().as_deref() {
                Some("right") | Some("\\") | Some("end") | Some("color") => self.err("missing argument", at),
                _ => self.parse_atom(),
            },
            Some(_) => self.parse_atom(),
        }
    }

    /// Consumes `{ ... }` and returns the items.
    fn parse_group_items(&mut self) -> Res<Vec<PNode>> {
        let start = self.i;
        self.i += 1; // {
        let saved = self.stop_bracket;
        self.stop_bracket = false;
        let items = self.parse_list()?;
        self.stop_bracket = saved;
        self.skip_ws();
        if self.peek() != Some('}') {
            return self.err("unclosed {", start);
        }
        self.i += 1;
        Ok(items)
    }

    fn parse_atom(&mut self) -> Res<PNode> {
        self.skip_ws();
        let at = self.i;
        let Some(c) = self.peek() else { return self.err("unexpected end of input", at) };
        match c {
            '{' => {
                let items = self.parse_group_items()?;
                Ok(PNode::new(NodeKind::Group, items))
            }
            '\\' => self.parse_command(),
            '}' => self.err("unmatched }", at),
            '$' => self.err("unexpected $", at),
            _ => {
                self.i += 1;
                Ok(self.parse_char(c))
            }
        }
    }

    fn parse_char(&mut self, c: char) -> PNode {
        match c {
            '+' => sym('+', Class::Bin),
            '-' => sym('\u{2212}', Class::Bin),
            '*' => sym('\u{2217}', Class::Bin),
            '=' | '<' | '>' | ':' => sym(c, Class::Rel),
            '(' | '[' => sym(c, Class::Open),
            ')' | ']' => sym(c, Class::Close),
            ',' | ';' => sym(c, Class::Punct),
            '~' => PNode::leaf(NodeKind::Space(1.0 / 3.0)),
            c if c.is_ascii_alphabetic() => sym(style_char(c, self.style), Class::Ord),
            c if c.is_ascii_digit() => sym(style_char(c, self.style), Class::Ord),
            c if ('\u{3b1}'..='\u{3c9}').contains(&c) || ('\u{391}'..='\u{3a9}').contains(&c) => sym(style_greek(c, self.style), Class::Ord),
            _ => sym(c, Class::Ord),
        }
    }

    fn read_delim(&mut self, what: &str) -> Res<Option<char>> {
        self.skip_ws();
        let at = self.i;
        let Some(c) = self.peek() else { return self.err(format!("missing delimiter after {what}"), at) };
        match c {
            '(' | ')' | '[' | ']' | '|' | '/' => {
                self.i += 1;
                Ok(Some(c))
            }
            '.' => {
                self.i += 1;
                Ok(None)
            }
            '\\' => {
                let name = self.eat_cmd().unwrap_or_default();
                let d = match name.as_str() {
                    "{" | "lbrace" => '{',
                    "}" | "rbrace" => '}',
                    "|" | "Vert" | "lVert" | "rVert" => '\u{2016}',
                    "vert" | "lvert" | "rvert" => '|',
                    "langle" => '\u{27E8}',
                    "rangle" => '\u{27E9}',
                    "lfloor" => '\u{230A}',
                    "rfloor" => '\u{230B}',
                    "lceil" => '\u{2308}',
                    "rceil" => '\u{2309}',
                    "lbrack" => '[',
                    "rbrack" => ']',
                    "backslash" => '\\',
                    "slash" => '/',
                    _ => return self.err(format!("unsupported delimiter \\{name}"), at),
                };
                Ok(Some(d))
            }
            _ => self.err(format!("unsupported delimiter {c:?}"), at),
        }
    }

    fn parse_command(&mut self) -> Res<PNode> {
        let at = self.i;
        let name = self.eat_cmd().unwrap_or_default();
        let n = name.as_str();
        match n {
            "frac" | "dfrac" | "tfrac" => {
                let a = self.parse_arg()?;
                let b = self.parse_arg()?;
                let style = match n {
                    "dfrac" => Some(true),
                    "tfrac" => Some(false),
                    _ => None,
                };
                Ok(PNode::new(NodeKind::Frac { rule: true, style }, vec![a, b]))
            }
            "binom" | "dbinom" | "tbinom" => {
                let a = self.parse_arg()?;
                let b = self.parse_arg()?;
                let style = match n {
                    "dbinom" => Some(true),
                    "tbinom" => Some(false),
                    _ => None,
                };
                let f = PNode::new(NodeKind::Frac { rule: false, style }, vec![a, b]);
                Ok(PNode::new(NodeKind::Delimited { open: Some('('), close: Some(')') }, vec![row(vec![f])]))
            }
            "sqrt" => {
                self.skip_ws();
                let mut kids = Vec::new();
                if self.peek() == Some('[') {
                    let start = self.i;
                    self.i += 1;
                    let saved = self.stop_bracket;
                    self.stop_bracket = true;
                    let items = self.parse_list()?;
                    self.stop_bracket = saved;
                    self.skip_ws();
                    if self.peek() != Some(']') {
                        return self.err("unclosed [ in \\sqrt", start);
                    }
                    self.i += 1;
                    kids.push(row(items));
                }
                let has_index = !kids.is_empty();
                kids.push(self.parse_arg()?);
                Ok(PNode::new(NodeKind::Sqrt { has_index }, kids))
            }
            "left" => {
                let open = self.read_delim("\\left")?;
                self.in_left += 1;
                let items = self.parse_list()?;
                self.in_left -= 1;
                self.skip_ws();
                if self.peek_cmd().as_deref() != Some("right") {
                    return self.err("\\left without a matching \\right", at);
                }
                self.eat_cmd();
                let close = self.read_delim("\\right")?;
                Ok(PNode::new(NodeKind::Delimited { open, close }, vec![row(items)]))
            }
            "big" | "Big" | "bigg" | "Bigg" | "bigl" | "Bigl" | "biggl" | "Biggl" | "bigr" | "Bigr" | "biggr" | "Biggr" | "bigm" | "Bigm" | "biggm" | "Biggm" => {
                let (base, side) = match n.strip_suffix(['l', 'r', 'm']) {
                    Some(b) if b.ends_with("big") || b.ends_with("bigg") || b.ends_with("Big") || b.ends_with("Bigg") => (b, n.chars().last()),
                    _ => (n, None),
                };
                let level = match base {
                    "big" => 1,
                    "Big" => 2,
                    "bigg" => 3,
                    _ => 4,
                };
                let class = match side {
                    Some('l') => Class::Open,
                    Some('r') => Class::Close,
                    Some('m') => Class::Rel,
                    _ => Class::Ord,
                };
                match self.read_delim(&format!("\\{n}"))? {
                    Some(ch) => Ok(PNode::leaf(NodeKind::BigDelim { ch, level, class })),
                    None => Ok(row(Vec::new())),
                }
            }
            "phantom" | "hphantom" | "vphantom" => {
                let a = self.parse_arg()?;
                Ok(PNode::new(NodeKind::Phantom { h: n != "vphantom", v: n != "hphantom" }, vec![a]))
            }
            "right" => self.err("\\right without a matching \\left", at),
            "middle" => {
                if self.in_left == 0 {
                    return self.err("\\middle outside \\left...\\right", at);
                }
                match self.read_delim("\\middle")? {
                    Some(ch) => Ok(PNode::leaf(NodeKind::Middle { ch })),
                    None => Ok(row(Vec::new())),
                }
            }
            "ce" => {
                let start = self.i;
                let raw = self.raw_braced("\\ce")?;
                let tex = crate::chem::to_tex(&raw).map_err(|m| TypesetError { message: m, pos: start })?;
                let mut sub = Parser { s: tex.chars().collect(), i: 0, style: FontStyle::Upright, in_left: 0, stop_bracket: false, depth: self.depth };
                let remap = |e: TypesetError| TypesetError { message: format!("in \\ce: {}", e.message), pos: start };
                let items = sub.parse_list().map_err(remap)?;
                sub.skip_ws();
                if sub.i < sub.s.len() {
                    return self.err("unexpected input in \\ce", start);
                }
                Ok(PNode::new(NodeKind::Group, items))
            }
            "xrightarrow" | "xleftarrow" | "xleftrightarrow" | "xrightleftharpoons" => {
                let kind = match n {
                    "xrightarrow" => ArrowKind::Right,
                    "xleftarrow" => ArrowKind::Left,
                    "xleftrightarrow" => ArrowKind::Both,
                    _ => ArrowKind::Harpoons,
                };
                self.skip_ws();
                let mut below = None;
                if self.peek() == Some('[') {
                    let start = self.i;
                    self.i += 1;
                    let saved = self.stop_bracket;
                    self.stop_bracket = true;
                    let items = self.parse_list()?;
                    self.stop_bracket = saved;
                    self.skip_ws();
                    if self.peek() != Some(']') {
                        return self.err(format!("unclosed [ in \\{n}"), start);
                    }
                    self.i += 1;
                    below = Some(row(items));
                }
                let mut kids = vec![self.parse_arg()?];
                let has_below = below.is_some();
                kids.extend(below);
                Ok(PNode::new(NodeKind::XArrow { kind, has_below }, kids))
            }
            "begin" => self.parse_env(at),
            "end" => self.err("\\end without a matching \\begin", at),
            "limits" | "nolimits" => self.err(format!("\\{n} must follow an operator"), at),
            "color" => self.err("\\color needs something to colour", at),
            "id" => {
                let start = self.i;
                let raw = self.raw_braced("\\id")?;
                let label = raw.trim().to_string();
                if label.is_empty() {
                    return self.err("empty label in \\id", start);
                }
                let arg = self.parse_arg()?;
                let mut node = if matches!(arg.kind, NodeKind::Row) && arg.children.len() == 1 { arg.children.into_iter().next().unwrap_or_else(|| row(Vec::new())) } else { arg };
                if node.label.is_some() {
                    node = PNode::new(NodeKind::Row, vec![node]);
                }
                node.label = Some(label);
                Ok(node)
            }
            "text" | "textrm" | "mbox" | "textnormal" => self.parse_text(),
            "mathrm" | "mathbf" | "mathbb" | "mathcal" | "mathscr" | "mathfrak" | "mathsf" | "mathtt" | "mathit" | "boldsymbol" | "bm" | "mathnormal" => {
                let st = match n {
                    "mathrm" => FontStyle::Upright,
                    "mathbf" => FontStyle::Bold,
                    "mathbb" => FontStyle::DoubleStruck,
                    "mathcal" | "mathscr" => FontStyle::Script,
                    "mathfrak" => FontStyle::Fraktur,
                    "mathsf" => FontStyle::Sans,
                    "mathtt" => FontStyle::Mono,
                    "boldsymbol" | "bm" => FontStyle::BoldItalic,
                    _ => FontStyle::Italic,
                };
                let saved = self.style;
                self.style = st;
                let r = self.parse_arg();
                self.style = saved;
                r
            }
            "operatorname" => {
                let raw = self.raw_braced("\\operatorname")?;
                let kids: Vec<PNode> = raw.chars().filter(|c| !c.is_whitespace()).map(|c| sym(c, Class::Ord)).collect();
                if kids.is_empty() {
                    return self.err("empty \\operatorname", at);
                }
                Ok(PNode::new(NodeKind::OpName { limits: None, default_limits: false }, kids))
            }
            "overline" | "underline" => {
                let a = self.parse_arg()?;
                let k = if n == "overline" { NodeKind::Overline } else { NodeKind::Underline };
                Ok(PNode::new(k, vec![a]))
            }
            "hat" | "check" | "tilde" | "acute" | "grave" | "dot" | "ddot" | "breve" | "bar" | "vec" | "widehat" | "widetilde" => {
                let ch = match n {
                    "hat" | "widehat" => '\u{302}',
                    "check" => '\u{30C}',
                    "tilde" | "widetilde" => '\u{303}',
                    "acute" => '\u{301}',
                    "grave" => '\u{300}',
                    "dot" => '\u{307}',
                    "ddot" => '\u{308}',
                    "breve" => '\u{306}',
                    "bar" => '\u{304}',
                    _ => '\u{20D7}',
                };
                let a = self.parse_arg()?;
                Ok(PNode::new(NodeKind::Accent { ch, wide: n.starts_with("wide") }, vec![a]))
            }
            "," => Ok(PNode::leaf(NodeKind::Space(3.0 / 18.0))),
            ":" | ">" => Ok(PNode::leaf(NodeKind::Space(4.0 / 18.0))),
            ";" => Ok(PNode::leaf(NodeKind::Space(5.0 / 18.0))),
            "!" => Ok(PNode::leaf(NodeKind::Space(-3.0 / 18.0))),
            " " => Ok(PNode::leaf(NodeKind::Space(1.0 / 3.0))),
            "quad" => Ok(PNode::leaf(NodeKind::Space(1.0))),
            "qquad" => Ok(PNode::leaf(NodeKind::Space(2.0))),
            "enspace" => Ok(PNode::leaf(NodeKind::Space(0.5))),
            "partial" => Ok(sym(if self.style == FontStyle::Italic { '\u{1D715}' } else { '\u{2202}' }, Class::Ord)),
            _ => {
                if let Some((ch, dl)) = big_op(n) {
                    let limits = self.parse_limits_flag();
                    return Ok(PNode::leaf(NodeKind::BigOp { ch, limits, default_limits: dl }));
                }
                if let Some(dl) = op_name(n) {
                    let kids: Vec<PNode> = n.chars().map(|c| sym(c, Class::Ord)).collect();
                    let limits = self.parse_limits_flag();
                    return Ok(PNode::new(NodeKind::OpName { limits, default_limits: dl }, kids));
                }
                if let Some(g) = greek(n) {
                    let cl = Class::Ord;
                    return Ok(sym(style_greek(g, self.style), cl));
                }
                if let Some((ch, cl)) = symbol(n) {
                    return Ok(sym(ch, cl));
                }
                self.err(format!("unknown command \\{n}"), at)
            }
        }
    }

    fn parse_limits_flag(&mut self) -> Option<bool> {
        let mut out = None;
        loop {
            self.skip_ws();
            match self.peek_cmd().as_deref() {
                Some("limits") => {
                    self.eat_cmd();
                    out = Some(true);
                }
                Some("nolimits") => {
                    self.eat_cmd();
                    out = Some(false);
                }
                _ => return out,
            }
        }
    }

    fn parse_text(&mut self) -> Res<PNode> {
        self.skip_ws();
        let start = self.i;
        if self.peek() != Some('{') {
            return self.err("expected { after \\text", start);
        }
        self.i += 1;
        let mut depth = 1;
        let mut kids: Vec<PNode> = Vec::new();
        let mut last_space = false;
        loop {
            let Some(c) = self.peek() else { return self.err("unterminated \\text{", start) };
            self.i += 1;
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                '\\' => {
                    let at = self.i - 1;
                    let Some(&d) = self.s.get(self.i) else { return self.err("dangling backslash in \\text", at) };
                    if matches!(d, '{' | '}' | '$' | '%' | '&' | '_' | '#') {
                        self.i += 1;
                        kids.push(sym(d, Class::Ord));
                        last_space = false;
                    } else if d == ' ' {
                        self.i += 1;
                        kids.push(PNode::leaf(NodeKind::Space(0.28)));
                        last_space = true;
                    } else {
                        return self.err("unsupported command inside \\text", at);
                    }
                }
                c if c.is_whitespace() => {
                    if !last_space {
                        kids.push(PNode::leaf(NodeKind::Space(0.28)));
                    }
                    last_space = true;
                }
                c => {
                    kids.push(sym(c, Class::Ord));
                    last_space = false;
                }
            }
        }
        Ok(PNode::new(NodeKind::Text, kids))
    }

    fn parse_env(&mut self, at: usize) -> Res<PNode> {
        let name_at = self.i;
        let name = self.raw_braced("\\begin")?;
        let env = match name.trim() {
            "matrix" => MatrixEnv::Plain,
            "pmatrix" => MatrixEnv::Paren,
            "bmatrix" => MatrixEnv::Bracket,
            "Bmatrix" => MatrixEnv::Brace,
            "vmatrix" => MatrixEnv::VBar,
            "Vmatrix" => MatrixEnv::DoubleVBar,
            "cases" => MatrixEnv::Cases,
            other => return self.err(format!("unknown environment {other}"), name_at),
        };
        let saved_style = self.style;
        let mut rows: Vec<Vec<PNode>> = vec![Vec::new()];
        loop {
            let items = self.parse_list()?;
            if let Some(r) = rows.last_mut() {
                r.push(row(items));
            }
            self.skip_ws();
            let here = self.i;
            match self.peek() {
                Some('&') => {
                    self.i += 1;
                }
                Some('\\') => match self.peek_cmd().as_deref() {
                    Some("\\") => {
                        self.eat_cmd();
                        rows.push(Vec::new());
                    }
                    Some("end") => {
                        self.eat_cmd();
                        let end_name = self.raw_braced("\\end")?;
                        if end_name.trim() != name.trim() {
                            return self.err(format!("\\begin{{{}}} closed by \\end{{{}}}", name.trim(), end_name.trim()), here);
                        }
                        break;
                    }
                    _ => return self.err("\\right without a matching \\left", here),
                },
                Some('}') => return self.err("unmatched }", here),
                Some(']') => return self.err("unexpected ]", here),
                _ => return self.err(format!("missing \\end{{{}}}", name.trim()), at),
            }
        }
        self.style = saved_style;
        // A trailing \\ leaves an empty last row.
        if rows.len() > 1 {
            let drop = rows.last().map(|r| r.len() == 1 && r[0].children.is_empty()).unwrap_or(false);
            if drop {
                rows.pop();
            }
        }
        let cols = rows.iter().map(|r| r.len()).max().unwrap_or(1).max(1);
        let nrows = rows.len();
        let mut cells = Vec::with_capacity(nrows * cols);
        for mut r in rows {
            while r.len() < cols {
                r.push(row(Vec::new()));
            }
            cells.extend(r);
        }
        Ok(PNode::new(NodeKind::Matrix { env, rows: nrows, cols }, cells))
    }
}

fn big_op(n: &str) -> Option<(char, bool)> {
    Some(match n {
        "sum" => ('\u{2211}', true),
        "prod" => ('\u{220F}', true),
        "coprod" => ('\u{2210}', true),
        "int" => ('\u{222B}', false),
        "iint" => ('\u{222C}', false),
        "iiint" => ('\u{222D}', false),
        "oint" => ('\u{222E}', false),
        "bigcup" => ('\u{22C3}', true),
        "bigcap" => ('\u{22C2}', true),
        "bigvee" => ('\u{22C1}', true),
        "bigwedge" => ('\u{22C0}', true),
        "bigoplus" => ('\u{2A01}', true),
        "bigotimes" => ('\u{2A02}', true),
        "bigodot" => ('\u{2A00}', true),
        "biguplus" => ('\u{2A04}', true),
        "bigsqcup" => ('\u{2A06}', true),
        _ => return None,
    })
}

fn op_name(n: &str) -> Option<bool> {
    Some(match n {
        "sin" | "cos" | "tan" | "cot" | "sec" | "csc" | "arcsin" | "arccos" | "arctan" | "sinh" | "cosh" | "tanh" | "coth" | "log" | "ln" | "lg" | "exp" | "deg" | "dim" | "ker" | "hom" | "arg" => false,
        "lim" | "limsup" | "liminf" | "max" | "min" | "sup" | "inf" | "det" | "gcd" | "Pr" => true,
        _ => return None,
    })
}

/// Upright Greek code point for a command name.
fn greek(n: &str) -> Option<char> {
    Some(match n {
        "alpha" => '\u{3B1}',
        "beta" => '\u{3B2}',
        "gamma" => '\u{3B3}',
        "delta" => '\u{3B4}',
        "epsilon" => '\u{3F5}',
        "varepsilon" => '\u{3B5}',
        "zeta" => '\u{3B6}',
        "eta" => '\u{3B7}',
        "theta" => '\u{3B8}',
        "vartheta" => '\u{3D1}',
        "iota" => '\u{3B9}',
        "kappa" => '\u{3BA}',
        "varkappa" => '\u{3F0}',
        "lambda" => '\u{3BB}',
        "mu" => '\u{3BC}',
        "nu" => '\u{3BD}',
        "xi" => '\u{3BE}',
        "omicron" => '\u{3BF}',
        "pi" => '\u{3C0}',
        "varpi" => '\u{3D6}',
        "rho" => '\u{3C1}',
        "varrho" => '\u{3F1}',
        "sigma" => '\u{3C3}',
        "varsigma" => '\u{3C2}',
        "tau" => '\u{3C4}',
        "upsilon" => '\u{3C5}',
        "phi" => '\u{3D5}',
        "varphi" => '\u{3C6}',
        "chi" => '\u{3C7}',
        "psi" => '\u{3C8}',
        "omega" => '\u{3C9}',
        "Gamma" => '\u{393}',
        "Delta" => '\u{394}',
        "Theta" => '\u{398}',
        "Lambda" => '\u{39B}',
        "Xi" => '\u{39E}',
        "Pi" => '\u{3A0}',
        "Sigma" => '\u{3A3}',
        "Upsilon" => '\u{3A5}',
        "Phi" => '\u{3A6}',
        "Psi" => '\u{3A8}',
        "Omega" => '\u{3A9}',
        _ => return None,
    })
}

fn symbol(n: &str) -> Option<(char, Class)> {
    use Class::*;
    Some(match n {
        "infty" => ('\u{221E}', Ord),
        "nabla" => ('\u{2207}', Ord),
        "forall" => ('\u{2200}', Ord),
        "exists" => ('\u{2203}', Ord),
        "nexists" => ('\u{2204}', Ord),
        "emptyset" | "varnothing" => ('\u{2205}', Ord),
        "neg" | "lnot" => ('\u{AC}', Ord),
        "prime" => ('\u{2032}', Ord),
        "angle" => ('\u{2220}', Ord),
        "hbar" => ('\u{210F}', Ord),
        "ell" => ('\u{2113}', Ord),
        "Re" => ('\u{211C}', Ord),
        "Im" => ('\u{2111}', Ord),
        "aleph" => ('\u{2135}', Ord),
        "top" => ('\u{22A4}', Ord),
        "bot" => ('\u{22A5}', Ord),
        "degree" => ('\u{B0}', Ord),
        "ldots" | "dots" | "dotsc" => ('\u{2026}', Inner),
        "cdots" | "dotsb" => ('\u{22EF}', Inner),
        "vdots" => ('\u{22EE}', Ord),
        "ddots" => ('\u{22F1}', Ord),
        "cdot" => ('\u{22C5}', Bin),
        "times" => ('\u{D7}', Bin),
        "div" => ('\u{F7}', Bin),
        "pm" => ('\u{B1}', Bin),
        "mp" => ('\u{2213}', Bin),
        "ast" => ('\u{2217}', Bin),
        "star" => ('\u{22C6}', Bin),
        "circ" => ('\u{2218}', Bin),
        "bullet" => ('\u{2219}', Bin),
        "oplus" => ('\u{2295}', Bin),
        "ominus" => ('\u{2296}', Bin),
        "otimes" => ('\u{2297}', Bin),
        "odot" => ('\u{2299}', Bin),
        "cup" => ('\u{222A}', Bin),
        "cap" => ('\u{2229}', Bin),
        "setminus" => ('\u{2216}', Bin),
        "wedge" | "land" => ('\u{2227}', Bin),
        "vee" | "lor" => ('\u{2228}', Bin),
        "le" | "leq" => ('\u{2264}', Rel),
        "ge" | "geq" => ('\u{2265}', Rel),
        "ne" | "neq" => ('\u{2260}', Rel),
        "approx" => ('\u{2248}', Rel),
        "equiv" => ('\u{2261}', Rel),
        "sim" => ('\u{223C}', Rel),
        "simeq" => ('\u{2243}', Rel),
        "cong" => ('\u{2245}', Rel),
        "propto" => ('\u{221D}', Rel),
        "ll" => ('\u{226A}', Rel),
        "gg" => ('\u{226B}', Rel),
        "in" => ('\u{2208}', Rel),
        "notin" => ('\u{2209}', Rel),
        "ni" => ('\u{220B}', Rel),
        "subset" => ('\u{2282}', Rel),
        "supset" => ('\u{2283}', Rel),
        "subseteq" => ('\u{2286}', Rel),
        "supseteq" => ('\u{2287}', Rel),
        "mid" => ('\u{2223}', Rel),
        "parallel" => ('\u{2225}', Rel),
        "perp" => ('\u{22A5}', Rel),
        "vdash" => ('\u{22A2}', Rel),
        "models" => ('\u{22A8}', Rel),
        "to" | "rightarrow" => ('\u{2192}', Rel),
        "leftarrow" | "gets" => ('\u{2190}', Rel),
        "leftrightarrow" => ('\u{2194}', Rel),
        "Rightarrow" => ('\u{21D2}', Rel),
        "Leftarrow" => ('\u{21D0}', Rel),
        "Leftrightarrow" | "Longleftrightarrow" | "iff" => ('\u{21D4}', Rel),
        "Longrightarrow" | "implies" => ('\u{27F9}', Rel),
        "Longleftarrow" | "impliedby" => ('\u{21D0}', Rel),
        "longleftarrow" => ('\u{2190}', Rel),
        "longleftrightarrow" => ('\u{2194}', Rel),
        "rightleftharpoons" => ('\u{21CC}', Rel),
        "mapsto" => ('\u{21A6}', Rel),
        "longrightarrow" => ('\u{27F6}', Rel),
        "uparrow" => ('\u{2191}', Rel),
        "downarrow" => ('\u{2193}', Rel),
        "colon" => (':', Punct),
        "langle" => ('\u{27E8}', Open),
        "rangle" => ('\u{27E9}', Close),
        "lfloor" => ('\u{230A}', Open),
        "rfloor" => ('\u{230B}', Close),
        "lceil" => ('\u{2308}', Open),
        "rceil" => ('\u{2309}', Close),
        "{" | "lbrace" => ('{', Open),
        "}" | "rbrace" => ('}', Close),
        "|" | "Vert" => ('\u{2016}', Ord),
        "vert" => ('|', Ord),
        "backslash" => ('\\', Ord),
        "%" => ('%', Ord),
        "$" => ('$', Ord),
        "#" => ('#', Ord),
        "&" => ('&', Ord),
        "_" => ('_', Ord),
        _ => return None,
    })
}

pub(crate) fn style_greek(c: char, st: FontStyle) -> char {
    let cp = c as u32;
    let lower = (0x3B1..=0x3C9).contains(&cp);
    let upper = (0x391..=0x3A9).contains(&cp);
    let pick = |v: u32| char::from_u32(v).filter(|&ch| font().has_glyph(ch)).unwrap_or(c);
    match st {
        FontStyle::Italic | FontStyle::BoldItalic => {
            let bold = st == FontStyle::BoldItalic;
            if lower {
                pick(if bold { 0x1D736 } else { 0x1D6FC } + cp - 0x3B1)
            } else if upper && bold {
                pick(0x1D71C + cp - 0x391)
            } else {
                match cp {
                    0x3D1 => pick(if bold { 0x1D751 } else { 0x1D717 }),
                    0x3F0 => pick(if bold { 0x1D752 } else { 0x1D718 }),
                    0x3D5 => pick(if bold { 0x1D753 } else { 0x1D719 }),
                    0x3F1 => pick(if bold { 0x1D754 } else { 0x1D71A }),
                    0x3D6 => pick(if bold { 0x1D755 } else { 0x1D71B }),
                    0x3F5 => pick(if bold { 0x1D750 } else { 0x1D716 }),
                    _ => c,
                }
            }
        }
        FontStyle::Bold => {
            if lower {
                pick(0x1D6C2 + cp - 0x3B1)
            } else if upper {
                pick(0x1D6A8 + cp - 0x391)
            } else {
                c
            }
        }
        _ => c,
    }
}

pub(crate) fn style_char(c: char, st: FontStyle) -> char {
    let (up, lo, dig): (u32, u32, Option<u32>) = match st {
        FontStyle::Upright => return c,
        FontStyle::Italic => (0x1D434, 0x1D44E, None),
        FontStyle::Bold => (0x1D400, 0x1D41A, Some(0x1D7CE)),
        FontStyle::BoldItalic => (0x1D468, 0x1D482, None),
        FontStyle::Script => (0x1D49C, 0x1D4B6, None),
        FontStyle::Fraktur => (0x1D504, 0x1D51E, None),
        FontStyle::DoubleStruck => (0x1D538, 0x1D552, Some(0x1D7D8)),
        FontStyle::Sans => (0x1D5A0, 0x1D5BA, Some(0x1D7E2)),
        FontStyle::Mono => (0x1D670, 0x1D68A, Some(0x1D7F6)),
    };
    let exc = match (st, c) {
        (FontStyle::Italic, 'h') => Some('\u{210E}'),
        (FontStyle::Script, 'B') => Some('\u{212C}'),
        (FontStyle::Script, 'E') => Some('\u{2130}'),
        (FontStyle::Script, 'F') => Some('\u{2131}'),
        (FontStyle::Script, 'H') => Some('\u{210B}'),
        (FontStyle::Script, 'I') => Some('\u{2110}'),
        (FontStyle::Script, 'L') => Some('\u{2112}'),
        (FontStyle::Script, 'M') => Some('\u{2133}'),
        (FontStyle::Script, 'R') => Some('\u{211B}'),
        (FontStyle::Script, 'e') => Some('\u{212F}'),
        (FontStyle::Script, 'g') => Some('\u{210A}'),
        (FontStyle::Script, 'o') => Some('\u{2134}'),
        (FontStyle::Fraktur, 'C') => Some('\u{212D}'),
        (FontStyle::Fraktur, 'H') => Some('\u{210C}'),
        (FontStyle::Fraktur, 'I') => Some('\u{2111}'),
        (FontStyle::Fraktur, 'R') => Some('\u{211C}'),
        (FontStyle::Fraktur, 'Z') => Some('\u{2128}'),
        (FontStyle::DoubleStruck, 'C') => Some('\u{2102}'),
        (FontStyle::DoubleStruck, 'H') => Some('\u{210D}'),
        (FontStyle::DoubleStruck, 'N') => Some('\u{2115}'),
        (FontStyle::DoubleStruck, 'P') => Some('\u{2119}'),
        (FontStyle::DoubleStruck, 'Q') => Some('\u{211A}'),
        (FontStyle::DoubleStruck, 'R') => Some('\u{211D}'),
        (FontStyle::DoubleStruck, 'Z') => Some('\u{2124}'),
        _ => None,
    };
    if let Some(e) = exc {
        return e;
    }
    let mapped = if c.is_ascii_uppercase() {
        char::from_u32(up + (c as u32 - 'A' as u32))
    } else if c.is_ascii_lowercase() {
        char::from_u32(lo + (c as u32 - 'a' as u32))
    } else if c.is_ascii_digit() {
        dig.and_then(|d| char::from_u32(d + (c as u32 - '0' as u32)))
    } else {
        None
    };
    match mapped {
        Some(m) if font().has_glyph(m) => m,
        _ => c,
    }
}
