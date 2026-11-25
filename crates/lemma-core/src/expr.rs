//! Tiny CAS: parse, evaluate, differentiate, print.
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Func {
    Sin,
    Cos,
    Tan,
    Exp,
    Ln,
    Sqrt,
    Abs,
}

impl Func {
    fn from_name(s: &str) -> Option<Func> {
        Some(match s {
            "sin" => Func::Sin,
            "cos" => Func::Cos,
            "tan" => Func::Tan,
            "exp" => Func::Exp,
            "ln" => Func::Ln,
            "sqrt" => Func::Sqrt,
            "abs" => Func::Abs,
            _ => return None,
        })
    }
    fn name(self) -> &'static str {
        match self {
            Func::Sin => "sin",
            Func::Cos => "cos",
            Func::Tan => "tan",
            Func::Exp => "exp",
            Func::Ln => "ln",
            Func::Sqrt => "sqrt",
            Func::Abs => "abs",
        }
    }
    fn apply(self, x: f64) -> f64 {
        match self {
            Func::Sin => x.sin(),
            Func::Cos => x.cos(),
            Func::Tan => x.tan(),
            Func::Exp => x.exp(),
            Func::Ln => x.ln(),
            Func::Sqrt => x.sqrt(),
            Func::Abs => x.abs(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Num(f64),
    Var(String),
    Neg(Box<Expr>),
    Add(Box<Expr>, Box<Expr>),
    Sub(Box<Expr>, Box<Expr>),
    Mul(Box<Expr>, Box<Expr>),
    Div(Box<Expr>, Box<Expr>),
    Pow(Box<Expr>, Box<Expr>),
    Call(Func, Box<Expr>),
}

use Expr::*;

fn b(e: Expr) -> Box<Expr> {
    Box::new(e)
}

// ---- simplifying constructors ----
fn neg(a: Expr) -> Expr {
    match a {
        Num(n) => Num(-n),
        Neg(inner) => *inner,
        a => Neg(b(a)),
    }
}
fn add(a: Expr, c: Expr) -> Expr {
    match (a, c) {
        (Num(x), Num(y)) => Num(x + y),
        (Num(z), e) | (e, Num(z)) if z == 0.0 => e,
        (a, c) => Add(b(a), b(c)),
    }
}
fn sub(a: Expr, c: Expr) -> Expr {
    match (a, c) {
        (Num(x), Num(y)) => Num(x - y),
        (e, Num(z)) if z == 0.0 => e,
        (Num(z), e) if z == 0.0 => neg(e),
        (a, c) => Sub(b(a), b(c)),
    }
}
fn mul(a: Expr, c: Expr) -> Expr {
    match (a, c) {
        (Num(x), Num(y)) => Num(x * y),
        (Num(z), _) | (_, Num(z)) if z == 0.0 => Num(0.0),
        (Num(o), e) | (e, Num(o)) if o == 1.0 => e,
        (Num(o), e) | (e, Num(o)) if o == -1.0 => neg(e),
        (a, c) => Mul(b(a), b(c)),
    }
}
fn div(a: Expr, c: Expr) -> Expr {
    match (a, c) {
        (Num(x), Num(y)) if y != 0.0 => Num(x / y),
        (Num(z), _) if z == 0.0 => Num(0.0),
        (e, Num(o)) if o == 1.0 => e,
        (a, c) => Div(b(a), b(c)),
    }
}
fn pow(a: Expr, c: Expr) -> Expr {
    match (a, c) {
        (_, Num(z)) if z == 0.0 => Num(1.0),
        (e, Num(o)) if o == 1.0 => e,
        (Num(x), Num(y)) => Num(x.powf(y)),
        (a, c) => Pow(b(a), b(c)),
    }
}

impl Expr {
    pub fn parse(src: &str) -> Result<Expr, String> {
        let toks = lex(src)?;
        let mut p = Parser { toks, i: 0 };
        let e = p.expr()?;
        if p.i != p.toks.len() {
            return Err(format!("unexpected `{}` in `{}`", p.toks[p.i], src));
        }
        Ok(e)
    }

    /// Evaluate with variable bindings. Unknown variable is an error.
    pub fn eval(&self, vars: &[(&str, f64)]) -> Result<f64, String> {
        Ok(match self {
            Num(n) => *n,
            Var(v) => vars
                .iter()
                .rev()
                .find(|(k, _)| k == v)
                .map(|(_, x)| *x)
                .ok_or_else(|| format!("unknown variable `{v}`"))?,
            Neg(a) => -a.eval(vars)?,
            Add(a, c) => a.eval(vars)? + c.eval(vars)?,
            Sub(a, c) => a.eval(vars)? - c.eval(vars)?,
            Mul(a, c) => a.eval(vars)? * c.eval(vars)?,
            Div(a, c) => a.eval(vars)? / c.eval(vars)?,
            Pow(a, c) => a.eval(vars)?.powf(c.eval(vars)?),
            Call(f, a) => f.apply(a.eval(vars)?),
        })
    }

    pub fn free_vars(&self, out: &mut Vec<String>) {
        match self {
            Num(_) => {}
            Var(v) => {
                if !out.contains(v) {
                    out.push(v.clone())
                }
            }
            Neg(a) | Call(_, a) => a.free_vars(out),
            Add(a, c) | Sub(a, c) | Mul(a, c) | Div(a, c) | Pow(a, c) => {
                a.free_vars(out);
                c.free_vars(out)
            }
        }
    }

    /// Rebuild bottom-up through the folding constructors (constants, 0/1 identities).
    pub fn simplify(&self) -> Expr {
        match self {
            Num(_) | Var(_) => self.clone(),
            Neg(a) => neg(a.simplify()),
            Add(a, c) => add(a.simplify(), c.simplify()),
            Sub(a, c) => sub(a.simplify(), c.simplify()),
            Mul(a, c) => mul(a.simplify(), c.simplify()),
            Div(a, c) => div(a.simplify(), c.simplify()),
            Pow(a, c) => pow(a.simplify(), c.simplify()),
            Call(f, a) => Call(*f, b(a.simplify())),
        }
    }

    fn has_var(&self, v: &str) -> bool {
        let mut o = Vec::new();
        self.free_vars(&mut o);
        o.iter().any(|x| x == v)
    }

    /// Symbolic derivative with 0/1 folding.
    pub fn derivative(&self, v: &str) -> Expr {
        match self {
            Num(_) => Num(0.0),
            Var(x) => Num(if x == v { 1.0 } else { 0.0 }),
            Neg(a) => neg(a.derivative(v)),
            Add(a, c) => add(a.derivative(v), c.derivative(v)),
            Sub(a, c) => sub(a.derivative(v), c.derivative(v)),
            Mul(a, c) => add(
                mul(a.derivative(v), (**c).clone()),
                mul((**a).clone(), c.derivative(v)),
            ),
            Div(a, c) => div(
                sub(
                    mul(a.derivative(v), (**c).clone()),
                    mul((**a).clone(), c.derivative(v)),
                ),
                pow((**c).clone(), Num(2.0)),
            ),
            Pow(a, c) => {
                if !c.has_var(v) {
                    // c * a^(c-1) * a'
                    mul(
                        mul((**c).clone(), pow((**a).clone(), sub((**c).clone(), Num(1.0)))),
                        a.derivative(v),
                    )
                } else if !a.has_var(v) {
                    // a^c * ln(a) * c'
                    mul(
                        mul(self.clone(), Call(Func::Ln, a.clone())),
                        c.derivative(v),
                    )
                } else {
                    // a^c * (c' ln a + c a'/a)
                    mul(
                        self.clone(),
                        add(
                            mul(c.derivative(v), Call(Func::Ln, a.clone())),
                            div(mul((**c).clone(), a.derivative(v)), (**a).clone()),
                        ),
                    )
                }
            }
            Call(f, a) => {
                let da = a.derivative(v);
                let arg = (**a).clone();
                match f {
                    Func::Sin => mul(Call(Func::Cos, b(arg)), da),
                    Func::Cos => neg(mul(Call(Func::Sin, b(arg)), da)),
                    Func::Tan => div(da, pow(Call(Func::Cos, b(arg)), Num(2.0))),
                    Func::Exp => mul(Call(Func::Exp, b(arg)), da),
                    Func::Ln => div(da, arg),
                    Func::Sqrt => div(da, mul(Num(2.0), Call(Func::Sqrt, b(arg)))),
                    Func::Abs => mul(div(arg.clone(), Call(Func::Abs, b(arg))), da),
                }
            }
        }
    }

    fn prec(&self) -> u8 {
        match self {
            Add(..) | Sub(..) => 1,
            Mul(..) | Div(..) => 2,
            Neg(..) => 3,
            Pow(..) => 4,
            Num(n) if *n < 0.0 => 3,
            _ => 5,
        }
    }
}

fn fmt_child(f: &mut fmt::Formatter, e: &Expr, min: u8) -> fmt::Result {
    if e.prec() < min {
        write!(f, "({e})")
    } else {
        write!(f, "{e}")
    }
}

impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Num(n) => {
                if n.fract() == 0.0 && n.abs() < 1e15 {
                    write!(f, "{}", *n as i64)
                } else {
                    write!(f, "{n}")
                }
            }
            Var(v) => write!(f, "{v}"),
            Neg(a) => {
                write!(f, "-")?;
                fmt_child(f, a, 4)
            }
            Add(a, c) => {
                fmt_child(f, a, 1)?;
                write!(f, " + ")?;
                fmt_child(f, c, 2)
            }
            Sub(a, c) => {
                fmt_child(f, a, 1)?;
                write!(f, " - ")?;
                fmt_child(f, c, 2)
            }
            Mul(a, c) => {
                fmt_child(f, a, 2)?;
                write!(f, "*")?;
                fmt_child(f, c, 3)
            }
            Div(a, c) => {
                fmt_child(f, a, 2)?;
                write!(f, "/")?;
                fmt_child(f, c, 3)
            }
            Pow(a, c) => {
                fmt_child(f, a, 5)?;
                write!(f, "^")?;
                fmt_child(f, c, 4)
            }
            Call(func, a) => write!(f, "{}({a})", func.name()),
        }
    }
}

// ---- lexer / parser ----
fn lex(src: &str) -> Result<Vec<String>, String> {
    let cs: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut out = Vec::new();
    while i < cs.len() {
        let c = cs[i];
        if c.is_whitespace() {
            i += 1;
        } else if c.is_ascii_digit() || c == '.' {
            let s = i;
            while i < cs.len() && (cs[i].is_ascii_digit() || cs[i] == '.') {
                i += 1;
            }
            out.push(cs[s..i].iter().collect());
        } else if c.is_alphabetic() || c == '_' {
            let s = i;
            while i < cs.len() && (cs[i].is_alphanumeric() || cs[i] == '_') {
                i += 1;
            }
            out.push(cs[s..i].iter().collect());
        } else if "+-*/^()".contains(c) {
            out.push(c.to_string());
            i += 1;
        } else {
            return Err(format!("unexpected character `{c}` in `{src}`"));
        }
    }
    if out.is_empty() {
        return Err("empty expression".into());
    }
    Ok(out)
}

struct Parser {
    toks: Vec<String>,
    i: usize,
}

impl Parser {
    fn peek(&self) -> Option<&str> {
        self.toks.get(self.i).map(|s| s.as_str())
    }
    fn expr(&mut self) -> Result<Expr, String> {
        let mut l = self.term()?;
        while let Some(op) = self.peek() {
            let plus = match op {
                "+" => true,
                "-" => false,
                _ => break,
            };
            self.i += 1;
            let r = self.term()?;
            l = if plus { Add(b(l), b(r)) } else { Sub(b(l), b(r)) };
        }
        Ok(l)
    }
    fn term(&mut self) -> Result<Expr, String> {
        let mut l = self.unary()?;
        while let Some(op) = self.peek() {
            let m = match op {
                "*" => true,
                "/" => false,
                _ => break,
            };
            self.i += 1;
            let r = self.unary()?;
            l = if m { Mul(b(l), b(r)) } else { Div(b(l), b(r)) };
        }
        Ok(l)
    }
    fn unary(&mut self) -> Result<Expr, String> {
        if self.peek() == Some("-") {
            self.i += 1;
            return Ok(Neg(b(self.unary()?)));
        }
        let base = self.atom()?;
        if self.peek() == Some("^") {
            self.i += 1;
            let e = self.unary()?; // right assoc, allows -exponent
            return Ok(Pow(b(base), b(e)));
        }
        Ok(base)
    }
    fn atom(&mut self) -> Result<Expr, String> {
        let t = self.peek().ok_or("unexpected end of expression")?.to_string();
        self.i += 1;
        let c = t.chars().next().unwrap();
        if c.is_ascii_digit() || c == '.' {
            return t
                .parse::<f64>()
                .map(Num)
                .map_err(|_| format!("bad number `{t}`"));
        }
        if t == "(" {
            let e = self.expr()?;
            return if self.peek() == Some(")") {
                self.i += 1;
                Ok(e)
            } else {
                Err("missing `)`".into())
            };
        }
        if c.is_alphabetic() || c == '_' {
            if self.peek() == Some("(") {
                let f = Func::from_name(&t).ok_or_else(|| format!("unknown function `{t}`"))?;
                self.i += 1;
                let a = self.expr()?;
                if self.peek() != Some(")") {
                    return Err("missing `)`".into());
                }
                self.i += 1;
                return Ok(Call(f, b(a)));
            }
            return Ok(match t.as_str() {
                "pi" => Num(std::f64::consts::PI),
                "e" => Num(std::f64::consts::E),
                _ => Var(t),
            });
        }
        Err(format!("unexpected `{t}`"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_eval() {
        let e = Expr::parse("a*x^2 + 2").unwrap();
        assert_eq!(e.eval(&[("a", 3.0), ("x", 2.0)]).unwrap(), 14.0);
        let e = Expr::parse("-x^2").unwrap();
        assert_eq!(e.eval(&[("x", 3.0)]).unwrap(), -9.0);
        let e = Expr::parse("sin(pi/2) + e - e").unwrap();
        assert!((e.eval(&[]).unwrap() - 1.0).abs() < 1e-12);
        assert!(Expr::parse("2 +").is_err());
        assert!(Expr::parse("foo(x)").is_err());
        assert!(Expr::parse("x$").is_err());
        assert!(Expr::parse("x").unwrap().eval(&[]).is_err());
    }

    #[test]
    fn derivatives() {
        let d = Expr::parse("sin(x)").unwrap().derivative("x");
        assert_eq!(d.to_string(), "cos(x)");
        let d = Expr::parse("x^2").unwrap().derivative("x");
        assert_eq!(d.to_string(), "2*x");
        let d = Expr::parse("x^3 + 5").unwrap().derivative("x");
        assert_eq!(d.to_string(), "3*x^2");
        let d = Expr::parse("cos(x)").unwrap().derivative("x");
        assert_eq!(d.to_string(), "-sin(x)");
        // numeric check on a composite
        let f = Expr::parse("sin(x)*exp(x)/x").unwrap();
        let d = f.derivative("x");
        let (x, h) = (1.3, 1e-6);
        let num = (f.eval(&[("x", x + h)]).unwrap() - f.eval(&[("x", x - h)]).unwrap()) / (2.0 * h);
        assert!((d.eval(&[("x", x)]).unwrap() - num).abs() < 1e-5);
    }

    #[test]
    fn print_roundtrip() {
        let e = Expr::parse("(a+b)*c - d/(e1*f)").unwrap();
        let e2 = Expr::parse(&e.to_string()).unwrap();
        let v = [("a", 1.0), ("b", 2.0), ("c", 3.0), ("d", 4.0), ("e1", 5.0), ("f", 6.0)];
        assert!((e.eval(&v).unwrap() - e2.eval(&v).unwrap()).abs() < 1e-12);
    }
}
