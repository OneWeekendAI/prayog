//! Complex-valued evaluation. `i` is the imaginary unit unless it is bound as a variable.
use super::{Expr, Func, FuncN};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct C {
    pub re: f64,
    pub im: f64,
}

impl C {
    pub fn new(re: f64, im: f64) -> C {
        C { re, im }
    }
    pub fn real(re: f64) -> C {
        C { re, im: 0.0 }
    }
    pub fn is_real(self) -> bool {
        self.im == 0.0
    }
    pub fn abs(self) -> f64 {
        self.re.hypot(self.im)
    }
    pub fn arg(self) -> f64 {
        self.im.atan2(self.re)
    }
    pub fn is_finite(self) -> bool {
        self.re.is_finite() && self.im.is_finite()
    }
    fn add(self, o: C) -> C {
        C::new(self.re + o.re, self.im + o.im)
    }
    fn sub(self, o: C) -> C {
        C::new(self.re - o.re, self.im - o.im)
    }
    fn mul(self, o: C) -> C {
        C::new(self.re * o.re - self.im * o.im, self.re * o.im + self.im * o.re)
    }
    fn div(self, o: C) -> C {
        if o.is_real() {
            return C::new(self.re / o.re, self.im / o.re);
        }
        let d = o.re * o.re + o.im * o.im;
        C::new((self.re * o.re + self.im * o.im) / d, (self.im * o.re - self.re * o.im) / d)
    }
    fn exp(self) -> C {
        let m = self.re.exp();
        if self.im == 0.0 {
            return C::real(m);
        }
        C::new(m * self.im.cos(), m * self.im.sin())
    }
    fn ln(self) -> C {
        C::new(self.abs().ln(), self.arg())
    }
    fn sqrt(self) -> C {
        let m = self.abs();
        let re = ((m + self.re) / 2.0).sqrt();
        let im = ((m - self.re) / 2.0).sqrt();
        C::new(re, if self.im < 0.0 { -im } else { im })
    }
    fn pow(self, e: C) -> C {
        if self.is_real() && e.is_real() && (self.re >= 0.0 || e.re.fract() == 0.0) {
            return C::real(self.re.powf(e.re));
        }
        if e.is_real() && e.re.fract() == 0.0 && e.re.abs() <= 64.0 {
            let mut r = C::real(1.0);
            for _ in 0..e.re.abs() as u32 {
                r = r.mul(self);
            }
            return if e.re < 0.0 { C::real(1.0).div(r) } else { r };
        }
        if self.re == 0.0 && self.im == 0.0 {
            return if e.re > 0.0 { C::real(0.0) } else { C::new(f64::NAN, f64::NAN) };
        }
        e.mul(self.ln()).exp()
    }
}

/// `5+5i`, `-1+2i`, `3`, `2i`: tiny rounding noise is cleaned away.
impl fmt::Display for C {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let scale = self.re.abs().max(self.im.abs()).max(1.0);
        let clean = |x: f64| if x.abs() <= 1e-12 * scale { 0.0 } else { x };
        let (re, im) = (clean(self.re), clean(self.im));
        if im == 0.0 {
            return write!(f, "{re}");
        }
        let imag = if im.abs() == 1.0 { String::from(if im < 0.0 { "-i" } else { "i" }) } else { format!("{im}i") };
        if re == 0.0 {
            write!(f, "{imag}")
        } else if im < 0.0 {
            write!(f, "{re}{imag}")
        } else {
            write!(f, "{re}+{imag}")
        }
    }
}

impl Expr {
    /// True when the expression needs complex arithmetic: it mentions `i` or `re`/`im`/`conj`/`arg`.
    pub fn uses_complex(&self) -> bool {
        match self {
            Expr::Num(_) => false,
            Expr::Var(v) => v == "i",
            Expr::Neg(a) => a.uses_complex(),
            Expr::Call(f, a) => matches!(f, Func::Re | Func::Im | Func::Conj | Func::Arg) || a.uses_complex(),
            Expr::CallN(_, args) => args.iter().any(|a| a.uses_complex()),
            Expr::Add(a, c) | Expr::Sub(a, c) | Expr::Mul(a, c) | Expr::Div(a, c) | Expr::Pow(a, c) => a.uses_complex() || c.uses_complex(),
        }
    }

    /// Evaluate over the complex numbers. `i` is the imaginary unit unless bound in `vars`.
    pub fn eval_complex(&self, vars: &[(&str, C)]) -> Result<C, String> {
        Ok(match self {
            Expr::Num(n) => C::real(*n),
            Expr::Var(v) => match vars.iter().rev().find(|(k, _)| k == v) {
                Some((_, x)) => *x,
                None if v == "i" => C::new(0.0, 1.0),
                None => return Err(format!("unknown variable `{v}`")),
            },
            Expr::Neg(a) => {
                let z = a.eval_complex(vars)?;
                C::new(-z.re, -z.im)
            }
            Expr::Add(a, c) => a.eval_complex(vars)?.add(c.eval_complex(vars)?),
            Expr::Sub(a, c) => a.eval_complex(vars)?.sub(c.eval_complex(vars)?),
            Expr::Mul(a, c) => a.eval_complex(vars)?.mul(c.eval_complex(vars)?),
            Expr::Div(a, c) => a.eval_complex(vars)?.div(c.eval_complex(vars)?),
            Expr::Pow(a, c) => a.eval_complex(vars)?.pow(c.eval_complex(vars)?),
            Expr::Call(f, a) => {
                let z = a.eval_complex(vars)?;
                match f {
                    Func::Re => C::real(z.re),
                    Func::Im => C::real(z.im),
                    Func::Conj => C::new(z.re, -z.im),
                    Func::Arg => C::real(z.arg()),
                    Func::Abs => C::real(z.abs()),
                    Func::Exp => z.exp(),
                    Func::Ln if z.is_real() && z.re >= 0.0 => C::real(z.re.ln()),
                    Func::Ln => z.ln(),
                    Func::Sqrt => z.sqrt(),
                    Func::Sin => C::new(z.re.sin() * z.im.cosh(), z.re.cos() * z.im.sinh()),
                    Func::Cos => C::new(z.re.cos() * z.im.cosh(), -z.re.sin() * z.im.sinh()),
                    Func::Tan => {
                        let s = C::new(z.re.sin() * z.im.cosh(), z.re.cos() * z.im.sinh());
                        let c = C::new(z.re.cos() * z.im.cosh(), -z.re.sin() * z.im.sinh());
                        s.div(c)
                    }
                    other => {
                        if !z.is_real() {
                            return Err(format!("`{}` is not defined for the complex value {z}", other.name()));
                        }
                        C::real(other.apply(z.re))
                    }
                }
            }
            Expr::CallN(f, args) => {
                let mut vals = Vec::new();
                for a in args {
                    let z = a.eval_complex(vars)?;
                    if !z.is_real() {
                        return Err(format!("`{}` is not defined for the complex value {z}", f.name()));
                    }
                    vals.push(z.re);
                }
                C::real(<FuncN>::apply(*f, &vals))
            }
        })
    }
}
