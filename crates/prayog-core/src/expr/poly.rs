//! Multivariate polynomial expansion. Anything that is not polynomial (sin(x), 1/x, x^y ...) is kept
//! as an opaque atom, so `expand` never fails on a valid expression.
use super::Expr;
use std::collections::BTreeMap;

/// variable (or atom text) -> exponent
type Mono = BTreeMap<String, u32>;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Poly(BTreeMap<Mono, f64>);

fn is_atom(name: &str) -> bool {
    name.contains('(')
}

impl Poly {
    fn constant(c: f64) -> Poly {
        let mut m = BTreeMap::new();
        if c != 0.0 {
            m.insert(Mono::new(), c);
        }
        Poly(m)
    }
    fn symbol(name: String) -> Poly {
        Poly(BTreeMap::from([(Mono::from([(name, 1)]), 1.0)]))
    }
    fn add(mut self, o: &Poly, sign: f64) -> Poly {
        for (k, c) in &o.0 {
            *self.0.entry(k.clone()).or_insert(0.0) += sign * c;
        }
        self.trim()
    }
    fn trim(mut self) -> Poly {
        self.0.retain(|_, c| c.abs() > 1e-12);
        self
    }
    fn scale(mut self, k: f64) -> Poly {
        for c in self.0.values_mut() {
            *c *= k;
        }
        self.trim()
    }
    fn mul(&self, o: &Poly) -> Poly {
        let mut out: BTreeMap<Mono, f64> = BTreeMap::new();
        for (ka, ca) in &self.0 {
            for (kb, cb) in &o.0 {
                let mut k = ka.clone();
                for (n, e) in kb {
                    *k.entry(n.clone()).or_insert(0) += e;
                }
                *out.entry(k).or_insert(0.0) += ca * cb;
            }
        }
        Poly(out).trim()
    }
    fn powi(&self, n: u32) -> Poly {
        let mut r = Poly::constant(1.0);
        for _ in 0..n {
            r = r.mul(self);
        }
        r
    }
    fn as_constant(&self) -> Option<f64> {
        match self.0.len() {
            0 => Some(0.0),
            1 => self.0.get(&Mono::new()).copied(),
            _ => None,
        }
    }

    /// Expand an expression. Non-polynomial parts become atoms named by their printed form.
    pub fn from_expr(e: &Expr) -> Poly {
        match e {
            Expr::Num(n) => Poly::constant(*n),
            Expr::Var(v) => Poly::symbol(v.clone()),
            Expr::Neg(a) => Poly::from_expr(a).scale(-1.0),
            Expr::Add(a, c) => Poly::from_expr(a).add(&Poly::from_expr(c), 1.0),
            Expr::Sub(a, c) => Poly::from_expr(a).add(&Poly::from_expr(c), -1.0),
            Expr::Mul(a, c) => Poly::from_expr(a).mul(&Poly::from_expr(c)),
            Expr::Div(a, c) => match Poly::from_expr(c).as_constant() {
                Some(k) if k != 0.0 => Poly::from_expr(a).scale(1.0 / k),
                _ => Poly::symbol(format!("({e})")),
            },
            Expr::Pow(a, c) => match Poly::from_expr(c).as_constant() {
                Some(n) if n >= 0.0 && n.fract() == 0.0 && n <= 64.0 => Poly::from_expr(a).powi(n as u32),
                _ => Poly::symbol(format!("({e})")),
            },
            Expr::Call(..) | Expr::CallN(..) => Poly::symbol(e.to_string()),
        }
    }

    /// Coefficients c0, c1, ... of a polynomial in `var` alone (None if other symbols appear).
    pub fn coeffs_in(&self, var: &str) -> Option<Vec<f64>> {
        let mut out: Vec<f64> = Vec::new();
        for (k, c) in &self.0 {
            let deg = match k.len() {
                0 => 0,
                1 => *k.get(var)?,
                _ => return None,
            } as usize;
            if out.len() <= deg {
                out.resize(deg + 1, 0.0);
            }
            out[deg] += c;
        }
        Some(out)
    }

    /// Readable sum: plain polynomial terms by descending degree, then terms with function atoms.
    pub fn render(&self) -> String {
        if self.0.is_empty() {
            return "0".into();
        }
        let names: Vec<&String> = {
            let mut v: Vec<&String> = self.0.keys().flat_map(|k| k.keys()).collect();
            v.sort_by_key(|n| (is_atom(n), (*n).clone()));
            v.dedup();
            v
        };
        let mut terms: Vec<(&Mono, f64)> = self.0.iter().map(|(k, c)| (k, *c)).collect();
        let key = |k: &Mono| {
            let atoms = k.keys().any(|n| is_atom(n));
            let deg: u32 = k.iter().filter(|(n, _)| !is_atom(n)).map(|(_, e)| *e).sum();
            let exps: Vec<std::cmp::Reverse<u32>> = names.iter().map(|n| std::cmp::Reverse(k.get(*n).copied().unwrap_or(0))).collect();
            (atoms, std::cmp::Reverse(deg), exps)
        };
        terms.sort_by_key(|(k, _)| key(k));
        let mut s = String::new();
        for (i, (k, c)) in terms.iter().enumerate() {
            let mut factors: Vec<String> = Vec::new();
            // plain symbols before atoms, in name order
            for n in names.iter().filter(|n| k.contains_key(**n)) {
                let e = k[*n];
                factors.push(if e == 1 { (*n).clone() } else { format!("{n}^{e}") });
            }
            let mag = Expr::Num(c.abs()).to_string();
            let body = if factors.is_empty() {
                mag
            } else if c.abs() == 1.0 {
                factors.join("*")
            } else {
                format!("{mag}*{}", factors.join("*"))
            };
            match (i, *c < 0.0) {
                (0, false) => s.push_str(&body),
                (0, true) => s.push_str(&format!("-{body}")),
                (_, false) => s.push_str(&format!(" + {body}")),
                (_, true) => s.push_str(&format!(" - {body}")),
            }
        }
        s
    }
}
