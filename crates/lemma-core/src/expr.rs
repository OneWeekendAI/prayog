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
    /// -1, 0 or 1
    Sign,
    /// 0 below zero, 1 from zero up (a unit step)
    Step,
    Floor,
    Ceil,
    /// sin(x)/x, with the value 1 at x = 0 (the removable singularity is handled)
    Sinc,
    Asin,
    Acos,
    Atan,
    /// the error function, 2/sqrt(pi) * integral of exp(-t^2) from 0 to x
    Erf,
    /// real part (the identity on reals)
    Re,
    /// imaginary part (0 on reals)
    Im,
    /// complex conjugate (the identity on reals)
    Conj,
    /// argument (angle) of a complex number: 0 for x >= 0, pi below
    Arg,
}

/// Functions of two or three arguments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FuncN {
    /// atan2(y, x): the angle of the point (x, y), in (-pi, pi]
    Atan2,
    Min,
    Max,
    /// clamp(x, lo, hi)
    Clamp,
    /// mod(a, b) = a - b*floor(a/b): always in [0, b) for b > 0
    Mod,
}

impl FuncN {
    fn from_name(s: &str) -> Option<FuncN> {
        Some(match s {
            "min" => FuncN::Min,
            "max" => FuncN::Max,
            "clamp" => FuncN::Clamp,
            "mod" => FuncN::Mod,
            "atan2" => FuncN::Atan2,
            _ => return None,
        })
    }
    pub fn name(self) -> &'static str {
        match self {
            FuncN::Atan2 => "atan2",
            FuncN::Min => "min",
            FuncN::Max => "max",
            FuncN::Clamp => "clamp",
            FuncN::Mod => "mod",
        }
    }
    pub fn arity(self) -> usize {
        match self {
            FuncN::Clamp => 3,
            _ => 2,
        }
    }
    fn apply(self, a: &[f64]) -> f64 {
        if a.iter().any(|v| v.is_nan()) {
            return f64::NAN;
        }
        match self {
            FuncN::Min => a[0].min(a[1]),
            FuncN::Max => a[0].max(a[1]),
            FuncN::Clamp => a[0].max(a[1]).min(a[2]),
            FuncN::Mod => a[0] - a[1] * (a[0] / a[1]).floor(),
            FuncN::Atan2 => a[0].atan2(a[1]),
        }
    }
}

/// Every function name the language knows (for docs and tests).
pub const FUNCTION_NAMES: &[&str] = &[
    "sin", "cos", "tan", "exp", "ln", "sqrt", "abs", "sign", "step", "floor", "ceil", "sinc", "min", "max", "clamp", "mod", "asin", "acos", "atan", "arcsin",
    "arccos", "arctan", "atan2", "erf", "re", "im", "conj", "arg",
];

/// The error function to full double precision (a positive-term series, stable for all |x| < 6).
pub fn erf(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    let ax = x.abs();
    if ax >= 6.0 {
        return x.signum();
    }
    // erf(x) = 2/sqrt(pi) * exp(-x^2) * sum_n 2^n x^(2n+1) / (1*3*5*...*(2n+1))
    let (mut term, mut sum) = (ax, ax);
    for n in 1..400 {
        term *= 2.0 * ax * ax / (2 * n + 1) as f64;
        sum += term;
        if term < sum * 1e-17 {
            break;
        }
    }
    (2.0 / std::f64::consts::PI.sqrt() * (-ax * ax).exp() * sum).min(1.0).copysign(x)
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
            "sign" => Func::Sign,
            "step" => Func::Step,
            "floor" => Func::Floor,
            "ceil" => Func::Ceil,
            "sinc" => Func::Sinc,
            "asin" | "arcsin" => Func::Asin,
            "acos" | "arccos" => Func::Acos,
            "atan" | "arctan" => Func::Atan,
            "erf" => Func::Erf,
            "re" => Func::Re,
            "im" => Func::Im,
            "conj" => Func::Conj,
            "arg" => Func::Arg,
            _ => return None,
        })
    }
    fn name(self) -> &'static str {
        match self {
            Func::Asin => "asin",
            Func::Acos => "acos",
            Func::Atan => "atan",
            Func::Erf => "erf",
            Func::Re => "re",
            Func::Im => "im",
            Func::Conj => "conj",
            Func::Arg => "arg",
            Func::Sin => "sin",
            Func::Cos => "cos",
            Func::Tan => "tan",
            Func::Exp => "exp",
            Func::Ln => "ln",
            Func::Sqrt => "sqrt",
            Func::Abs => "abs",
            Func::Sign => "sign",
            Func::Step => "step",
            Func::Floor => "floor",
            Func::Ceil => "ceil",
            Func::Sinc => "sinc",
        }
    }
    fn apply(self, x: f64) -> f64 {
        match self {
            Func::Asin => x.asin(),
            Func::Acos => x.acos(),
            Func::Atan => x.atan(),
            Func::Erf => erf(x),
            Func::Re | Func::Conj => x,
            Func::Im => x * 0.0,
            Func::Arg => {
                if x < 0.0 {
                    std::f64::consts::PI
                } else {
                    x * 0.0
                }
            }
            Func::Sin => x.sin(),
            Func::Cos => x.cos(),
            Func::Tan => x.tan(),
            Func::Exp => x.exp(),
            Func::Ln => x.ln(),
            Func::Sqrt => x.sqrt(),
            Func::Abs => x.abs(),
            Func::Sign => {
                if x.is_nan() || x == 0.0 {
                    x * 0.0
                } else {
                    x.signum()
                }
            }
            Func::Step => {
                if x.is_nan() {
                    x
                } else if x >= 0.0 {
                    1.0
                } else {
                    0.0
                }
            }
            Func::Floor => x.floor(),
            Func::Ceil => x.ceil(),
            Func::Sinc => {
                if x.abs() < 1e-8 {
                    1.0
                } else {
                    x.sin() / x
                }
            }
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
    CallN(FuncN, Vec<Expr>),
}

use Expr::*;

pub mod complex;
pub mod poly;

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
        (Num(0.0), e) | (e, Num(0.0)) => e,
        (a, c) => Add(b(a), b(c)),
    }
}
fn sub(a: Expr, c: Expr) -> Expr {
    match (a, c) {
        (Num(x), Num(y)) => Num(x - y),
        (e, Num(0.0)) => e,
        (Num(0.0), e) => neg(e),
        (a, c) => Sub(b(a), b(c)),
    }
}
fn mul(a: Expr, c: Expr) -> Expr {
    match (a, c) {
        (Num(x), Num(y)) => Num(x * y),
        (Num(0.0), _) | (_, Num(0.0)) => Num(0.0),
        (Num(1.0), e) | (e, Num(1.0)) => e,
        (Num(o), e) | (e, Num(o)) if o == -1.0 => neg(e),
        // fold numeric coefficients together: a*(b*e) = (a*b)*e, and keep the coefficient in front
        (Num(k), Mul(l, r)) | (Mul(l, r), Num(k)) => match *l {
            Num(m) => mul(Num(k * m), *r),
            l => Mul(b(Num(k)), b(Mul(b(l), r))),
        },
        (e, Num(k)) => Mul(b(Num(k)), b(e)),
        (a, c) => Mul(b(a), b(c)),
    }
}
fn div(a: Expr, c: Expr) -> Expr {
    match (a, c) {
        (Num(x), Num(y)) if y != 0.0 => Num(x / y),
        (Num(0.0), _) => Num(0.0),
        (e, Num(1.0)) => e,
        // (k*e)/m = (k/m)*e
        (Mul(l, r), Num(m)) if m != 0.0 && matches!(*l, Num(_)) => match *l {
            Num(k) => mul(Num(k / m), *r),
            _ => unreachable!(),
        },
        (a, c) => Div(b(a), b(c)),
    }
}
fn pow(a: Expr, c: Expr) -> Expr {
    match (a, c) {
        (_, Num(0.0)) => Num(1.0),
        (e, Num(1.0)) => e,
        (Num(x), Num(y)) => Num(x.powf(y)),
        (a, c) => Pow(b(a), b(c)),
    }
}

impl Expr {
    pub fn parse(src: &str) -> Result<Expr, String> {
        if src.chars().count() > MAX_LEN {
            return Err(format!("expression too long (limit {MAX_LEN} characters)"));
        }
        let toks = lex(src)?;
        let mut p = Parser { toks, i: 0, depth: 0 };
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
            CallN(f, args) => {
                let vals = args.iter().map(|a| a.eval(vars)).collect::<Result<Vec<_>, _>>()?;
                f.apply(&vals)
            }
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
            CallN(_, args) => args.iter().for_each(|a| a.free_vars(out)),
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
            CallN(f, args) => CallN(*f, args.iter().map(|a| a.simplify()).collect()),
        }
    }

    /// Replace the named variables by numbers (others stay).
    pub fn subst(&self, vals: &[(&str, f64)]) -> Expr {
        match self {
            Num(_) => self.clone(),
            Var(v) => vals.iter().rev().find(|(k, _)| k == v).map_or_else(|| self.clone(), |(_, x)| Num(*x)),
            Neg(a) => Neg(b(a.subst(vals))),
            Add(a, c) => Add(b(a.subst(vals)), b(c.subst(vals))),
            Sub(a, c) => Sub(b(a.subst(vals)), b(c.subst(vals))),
            Mul(a, c) => Mul(b(a.subst(vals)), b(c.subst(vals))),
            Div(a, c) => Div(b(a.subst(vals)), b(c.subst(vals))),
            Pow(a, c) => Pow(b(a.subst(vals)), b(c.subst(vals))),
            Call(f, a) => Call(*f, b(a.subst(vals))),
            CallN(f, args) => CallN(*f, args.iter().map(|a| a.subst(vals)).collect()),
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
            // a constant divisor just scales: (a/k)' = a'/k
            Div(a, c) if !c.has_var(v) => div(a.derivative(v), (**c).clone()),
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
                    Func::Asin => div(da, Call(Func::Sqrt, b(sub(Num(1.0), pow(arg, Num(2.0)))))),
                    Func::Acos => neg(div(da, Call(Func::Sqrt, b(sub(Num(1.0), pow(arg, Num(2.0))))))),
                    Func::Atan => div(da, add(Num(1.0), pow(arg, Num(2.0)))),
                    // 2/sqrt(pi) * exp(-a^2) * a'
                    Func::Erf => mul(
                        mul(Num(2.0 / std::f64::consts::PI.sqrt()), Call(Func::Exp, b(neg(pow(arg, Num(2.0)))))),
                        da,
                    ),
                    // d/dx is linear over the reals: re(f)' = re(f'), and so on
                    Func::Re | Func::Im | Func::Conj => Call(*f, b(da)),
                    // arg f = im(ln f): (f' conj(f)) imaginary part over |f|^2
                    Func::Arg => div(
                        Call(Func::Im, b(mul(da, Call(Func::Conj, b(arg.clone()))))),
                        pow(Call(Func::Abs, b(arg)), Num(2.0)),
                    ),
                    // piecewise constant: zero away from the jumps
                    Func::Sign | Func::Step | Func::Floor | Func::Ceil => Num(0.0),
                    // (a cos a - sin a) / a^2
                    Func::Sinc => mul(
                        div(
                            sub(mul(arg.clone(), Call(Func::Cos, b(arg.clone()))), Call(Func::Sin, b(arg.clone()))),
                            pow(arg, Num(2.0)),
                        ),
                        da,
                    ),
                }
            }
            CallN(f, args) => {
                let (a0, d0) = (args[0].clone(), args[0].derivative(v));
                match f {
                    // (x y' - y x') / (x^2 + y^2)
                    FuncN::Atan2 => {
                        let (a1, d1) = (args[1].clone(), args[1].derivative(v));
                        div(
                            sub(mul(a1.clone(), d0), mul(a0.clone(), d1)),
                            add(pow(a1, Num(2.0)), pow(a0, Num(2.0))),
                        )
                    }
                    FuncN::Min | FuncN::Max => {
                        let (a1, d1) = (args[1].clone(), args[1].derivative(v));
                        // min picks a0 when a1 - a0 >= 0; max picks a0 when a0 - a1 >= 0
                        let pick = if *f == FuncN::Min { sub(a1, a0) } else { sub(a0, a1) };
                        let s = Call(Func::Step, b(pick));
                        add(mul(s.clone(), d0), mul(sub(Num(1.0), s), d1))
                    }
                    FuncN::Clamp => CallN(
                        FuncN::Min,
                        vec![CallN(FuncN::Max, vec![args[0].clone(), args[1].clone()]), args[2].clone()],
                    )
                    .derivative(v),
                    // a - b*floor(a/b), floor is flat between jumps
                    FuncN::Mod => {
                        let q = Call(Func::Floor, b(div(a0, args[1].clone())));
                        sub(d0, mul(args[1].derivative(v), q))
                    }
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
            CallN(func, args) => {
                write!(f, "{}(", func.name())?;
                for (i, a) in args.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{a}")?;
                }
                write!(f, ")")
            }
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
        } else if "+-*/^(),!".contains(c) {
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

/// Maximum nesting depth (parens, unary minus, power chains, calls).
const MAX_DEPTH: usize = 100;
/// Maximum input length in characters. Also bounds the depth of left-assoc
/// chains like `1+1+1+...`, so eval/derivative recursion stays shallow.
const MAX_LEN: usize = 1024;

struct Parser {
    toks: Vec<String>,
    i: usize,
    depth: usize,
}

impl Parser {
    fn peek(&self) -> Option<&str> {
        self.toks.get(self.i).map(|s| s.as_str())
    }
    fn enter(&mut self) -> Result<(), String> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(format!("expression nested too deeply (limit {MAX_DEPTH})"));
        }
        Ok(())
    }
    fn expr(&mut self) -> Result<Expr, String> {
        self.enter()?;
        let r = self.expr_inner();
        self.depth -= 1;
        r
    }
    fn expr_inner(&mut self) -> Result<Expr, String> {
        let mut l = self.term()?;
        let mut added = 0;
        while let Some(op) = self.peek() {
            let plus = match op {
                "+" => true,
                "-" => false,
                _ => break,
            };
            self.i += 1;
            self.enter()?; // left-assoc chains grow the tree depth too
            added += 1;
            let r = self.term()?;
            l = if plus { Add(b(l), b(r)) } else { Sub(b(l), b(r)) };
        }
        self.depth -= added;
        Ok(l)
    }
    fn term(&mut self) -> Result<Expr, String> {
        let mut l = self.unary()?;
        let mut added = 0;
        while let Some(op) = self.peek() {
            let m = match op {
                "*" => true,
                "/" => false,
                _ => break,
            };
            self.i += 1;
            self.enter()?;
            added += 1;
            let r = self.unary()?;
            l = if m { Mul(b(l), b(r)) } else { Div(b(l), b(r)) };
        }
        self.depth -= added;
        Ok(l)
    }
    fn unary(&mut self) -> Result<Expr, String> {
        self.enter()?;
        let r = self.unary_inner();
        self.depth -= 1;
        r
    }
    fn unary_inner(&mut self) -> Result<Expr, String> {
        if self.peek() == Some("-") {
            self.i += 1;
            return Ok(Neg(b(self.unary()?)));
        }
        let mut base = self.atom()?;
        // postfix factorial of a constant: 7!, (2+3)!
        while self.peek() == Some("!") {
            self.i += 1;
            let n = base.eval(&[]).map_err(|_| "`!` needs a constant, like 7! or (2+3)!".to_string())?;
            if n < 0.0 || n.fract() != 0.0 || n > 170.0 {
                return Err(format!("`!` needs a whole number from 0 to 170, got {n}"));
            }
            base = Num((1..=n as u64).map(|k| k as f64).product());
        }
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
                let unary = Func::from_name(&t);
                let many = FuncN::from_name(&t);
                if unary.is_none() && many.is_none() {
                    return Err(format!("unknown function `{t}`"));
                }
                self.i += 1;
                let mut args = vec![self.expr()?];
                while self.peek() == Some(",") {
                    self.i += 1;
                    args.push(self.expr()?);
                }
                if self.peek() != Some(")") {
                    return Err("missing `)`".into());
                }
                self.i += 1;
                let want = unary.map_or_else(|| many.map_or(1, FuncN::arity), |_| 1);
                if args.len() != want {
                    return Err(format!("`{t}` takes {want} argument{}, got {}", if want == 1 { "" } else { "s" }, args.len()));
                }
                return Ok(match (unary, many) {
                    (Some(f), _) => Call(f, b(args.remove(0))),
                    (None, Some(f)) => CallN(f, args),
                    _ => unreachable!(),
                });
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

    fn on_small_stack<F: FnOnce() + Send + 'static>(f: F) {
        std::thread::Builder::new().stack_size(1024 * 1024).spawn(f).unwrap().join().unwrap();
    }

    #[test]
    fn deep_nesting_is_an_error_not_a_crash() {
        on_small_stack(|| {
            let n = 100_000;
            let forms = [
                format!("{}x{}", "(".repeat(n), ")".repeat(n)),
                format!("{}x", "-".repeat(n)),
                format!("x{}", "^x".repeat(n)),
                format!("{}x{}", "sin(".repeat(n), ")".repeat(n)),
                format!("{}x{}", "(".repeat(200), ")".repeat(200)),
                format!("{}x", "-".repeat(200)),
            ];
            for f in forms {
                assert!(Expr::parse(&f).is_err(), "should reject {}", &f[..20]);
            }
        });
    }

    #[test]
    fn long_input_is_rejected_and_moderate_depth_parses() {
        let long = vec!["1"; 800].join("+");
        assert!(Expr::parse(&long).unwrap_err().contains("too long"));
        let chain = vec!["x"; 150].join("+");
        assert!(Expr::parse(&chain).unwrap_err().contains("too deeply"));
        let n = 20;
        let e = Expr::parse(&format!("{}x{}", "(".repeat(n), ")".repeat(n))).unwrap();
        assert_eq!(e.eval(&[("x", 2.0)]).unwrap(), 2.0);
        assert!(Expr::parse(&format!("{}x", "-".repeat(n))).is_ok());
        assert!(Expr::parse(&format!("x{}", "^x".repeat(n))).is_ok());
        assert!(Expr::parse(&format!("{}x{}", "sin(".repeat(n), ")".repeat(n))).is_ok());
        // longest allowed chain still evaluates and differentiates
        std::thread::Builder::new().stack_size(2 * 1024 * 1024).spawn(|| {
            let chain = vec!["x"; 90].join("+");
            let e = Expr::parse(&chain).unwrap();
            assert_eq!(e.eval(&[("x", 1.0)]).unwrap(), 90.0);
            let _ = e.derivative("x");
        }).unwrap().join().unwrap();
    }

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

    fn num_diff(src: &str, x: f64) -> (f64, f64) {
        let f = Expr::parse(src).unwrap();
        let d = f.derivative("x");
        let h = 1e-6;
        let num = (f.eval(&[("x", x + h)]).unwrap() - f.eval(&[("x", x - h)]).unwrap()) / (2.0 * h);
        (d.eval(&[("x", x)]).unwrap(), num)
    }

    #[test]
    fn new_functions_evaluate() {
        let ev = |s: &str| Expr::parse(s).unwrap().eval(&[("x", 2.5)]).unwrap();
        assert_eq!(ev("min(x, 1)"), 1.0);
        assert_eq!(ev("max(x, 1)"), 2.5);
        assert_eq!(ev("clamp(x, 0, 2)"), 2.0);
        assert_eq!(ev("clamp(-x, 0, 2)"), 0.0);
        assert_eq!(ev("clamp(1, 0, 2)"), 1.0);
        assert_eq!(ev("sign(-x)"), -1.0);
        assert_eq!(ev("sign(0)"), 0.0);
        assert_eq!(ev("sign(x)"), 1.0);
        assert_eq!(ev("step(-1)"), 0.0);
        assert_eq!(ev("step(0)"), 1.0);
        assert_eq!(ev("step(x)"), 1.0);
        assert_eq!(ev("floor(x)"), 2.0);
        assert_eq!(ev("floor(-x)"), -3.0);
        assert_eq!(ev("ceil(x)"), 3.0);
        assert_eq!(ev("mod(x, 2)"), 0.5);
        assert_eq!(ev("mod(-x, 2)"), 1.5);
        assert_eq!(ev("sinc(0)"), 1.0);
        assert!((ev("sinc(x)") - 2.5f64.sin() / 2.5).abs() < 1e-12);
        // a square wave from sign and sin, a sawtooth from mod
        assert_eq!(Expr::parse("sign(sin(x))").unwrap().eval(&[("x", 4.0)]).unwrap(), -1.0);
        assert_eq!(ev("min(1, max(x, 2) - 1)"), 1.0);
    }

    #[test]
    fn new_functions_reject_bad_calls() {
        assert!(Expr::parse("min(1)").unwrap_err().contains("takes 2 arguments"));
        assert!(Expr::parse("clamp(1, 2)").unwrap_err().contains("takes 3 arguments"));
        assert!(Expr::parse("sin(1, 2)").unwrap_err().contains("takes 1 argument"));
        assert!(Expr::parse("min(1,)").is_err());
        assert!(Expr::parse("min(,1)").is_err());
        assert!(Expr::parse("1, 2").is_err());
        assert!(Expr::parse("foo(1, 2)").is_err());
        for n in FUNCTION_NAMES {
            assert!(Expr::parse(&format!("{n}(1)")).is_ok() || Expr::parse(&format!("{n}(1, 2)")).is_ok() || Expr::parse(&format!("{n}(1, 2, 3)")).is_ok(), "{n}");
        }
    }

    #[test]
    fn new_function_derivatives() {
        for (src, x) in [
            ("min(x, 1)", 0.3),
            ("min(x, 1)", 1.7),
            ("max(x^2, 1)", 0.4),
            ("max(x^2, 1)", 1.9),
            ("clamp(2*x, -1, 1)", 0.2),
            ("clamp(2*x, -1, 1)", 0.9),
            ("clamp(2*x, -1, 1)", -0.9),
            ("mod(3*x, 2)", 0.9),
            ("mod(x, 2)", 2.4),
            ("sinc(x)", 1.3),
            ("sinc(2*x)", 0.4),
            ("sign(x)*x", 1.5),
            ("floor(x)*x", 2.5),
            ("step(x - 1)*x^2", 1.5),
        ] {
            let (d, num) = num_diff(src, x);
            assert!((d - num).abs() < 1e-5, "d/dx {src} at {x}: symbolic {d}, numeric {num}");
        }
    }

    #[test]
    fn subst_binds_some_variables() {
        let e = Expr::parse("a*x + min(b, 2)").unwrap().subst(&[("a", 3.0), ("b", 5.0)]);
        let mut fv = vec![];
        e.free_vars(&mut fv);
        assert_eq!(fv, vec!["x"]);
        assert_eq!(e.eval(&[("x", 2.0)]).unwrap(), 8.0);
    }

    #[test]
    fn new_functions_print_and_roundtrip() {
        let e = Expr::parse("clamp(x, min(1, 2), max(3, mod(x, 2)))").unwrap();
        assert_eq!(e.to_string(), "clamp(x, min(1, 2), max(3, mod(x, 2)))");
        let e2 = Expr::parse(&e.to_string()).unwrap();
        assert_eq!(e2.eval(&[("x", 1.5)]).unwrap(), e.eval(&[("x", 1.5)]).unwrap());
        let mut vs = Vec::new();
        Expr::parse("min(a, max(b, c))").unwrap().free_vars(&mut vs);
        assert_eq!(vs, vec!["a", "b", "c"]);
        assert_eq!(Expr::parse("min(2, 1 + 0)").unwrap().simplify().to_string(), "min(2, 1)");
    }

    #[test]
    fn repeated_derivatives_fold_constants() {
        let mut e = Expr::parse("x^7/5040").unwrap();
        for _ in 0..8 {
            e = e.derivative("x");
            assert!(!e.to_string().contains("NaN"), "{e}");
        }
        assert_eq!(e.to_string(), "0");
        assert_eq!(Expr::parse("7!").unwrap(), Num(5040.0));
        assert!(Expr::parse("x!").is_err());
        assert!(Expr::parse("(-1)!").is_err());
    }

    #[test]
    fn inverse_trig_aliases_and_erf() {
        let ev = |s: &str| Expr::parse(s).unwrap().eval(&[]).unwrap();
        assert_eq!(ev("arcsin(0.5)"), ev("asin(0.5)"));
        assert!((ev("atan2(1, 1)") - std::f64::consts::FRAC_PI_4).abs() < 1e-15);
        assert!((ev("erf(1)") - 0.8427007929497149).abs() < 1e-14);
        assert_eq!(ev("erf(8)"), 1.0);
        for (src, x) in [("asin(x)", 0.3), ("acos(2*x)", 0.2), ("atan(x^2)", 0.9), ("erf(x)", 0.6), ("atan2(x, 3)", 0.5)] {
            let (d, num) = num_diff(src, x);
            assert!((d - num).abs() < 1e-6, "{src}: {d} vs {num}");
        }
    }

    #[test]
    fn complex_evaluation() {
        use complex::C;
        let z = Expr::parse("(1+i)^2").unwrap().eval_complex(&[]).unwrap();
        assert_eq!((z.re, z.im), (0.0, 2.0));
        assert_eq!(z.to_string(), "2i");
        let z = Expr::parse("sqrt(-4)").unwrap().eval_complex(&[]).unwrap();
        assert_eq!(z.to_string(), "2i");
        let z = Expr::parse("exp(i*x)").unwrap().eval_complex(&[("x", C::real(0.5))]).unwrap();
        assert!((z.re - 0.5f64.cos()).abs() < 1e-15 && (z.im - 0.5f64.sin()).abs() < 1e-15);
        assert!(Expr::parse("floor(i)").unwrap().eval_complex(&[]).is_err());
        assert!(Expr::parse("exp(i*x)").unwrap().uses_complex());
        assert!(!Expr::parse("exp(x)").unwrap().uses_complex());
    }

    #[test]
    fn expand_polynomials() {
        use poly::Poly;
        let r = |s: &str| Poly::from_expr(&Expr::parse(s).unwrap()).render();
        assert_eq!(r("(a+b)^2"), "a^2 + 2*a*b + b^2");
        assert_eq!(r("(x-1)^3"), "x^3 - 3*x^2 + 3*x - 1");
        assert_eq!(r("x - x"), "0");
        assert_eq!(r("-x^2"), "-x^2");
    }

    #[test]
    fn print_roundtrip() {
        let e = Expr::parse("(a+b)*c - d/(e1*f)").unwrap();
        let e2 = Expr::parse(&e.to_string()).unwrap();
        let v = [("a", 1.0), ("b", 2.0), ("c", 3.0), ("d", 4.0), ("e1", 5.0), ("f", 6.0)];
        assert!((e.eval(&v).unwrap() - e2.eval(&v).unwrap()).abs() < 1e-12);
    }
}
