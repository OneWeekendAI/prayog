//! Double Riemann sums and a reference double integral. Pure maths, no Session.
//! The rectangle [a, b] x [c, d] is cut into n x m cells (n along x, m along y); each cell contributes
//! f(sample) * dx * dy where the sample is the cell's centre (midpoint), lower-left corner (left) or upper-right corner (right).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    Midpoint,
    Left,
    Right,
}

impl Rule {
    pub fn parse(s: &str) -> Option<Rule> {
        match s.to_lowercase().as_str() {
            "midpoint" | "mid" => Some(Rule::Midpoint),
            "left" | "lower-left" => Some(Rule::Left),
            "right" | "upper-right" => Some(Rule::Right),
            _ => None,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Rule::Midpoint => "midpoint",
            Rule::Left => "left",
            Rule::Right => "right",
        }
    }
}

/// Sample coordinate in cell `i` (0-based) of `n` cells over [lo, hi].
pub fn sample_at(lo: f64, hi: f64, n: usize, i: usize, rule: Rule) -> f64 {
    let w = (hi - lo) / n as f64;
    lo + w * (i as f64 + match rule {
        Rule::Midpoint => 0.5,
        Rule::Left => 0.0,
        Rule::Right => 1.0,
    })
}

/// The Riemann sum over an n x m grid.
pub fn riemann_sum(f: &dyn Fn(f64, f64) -> f64, x: [f64; 2], y: [f64; 2], n: usize, m: usize, rule: Rule) -> f64 {
    let da = (x[1] - x[0]) / n as f64 * (y[1] - y[0]) / m as f64;
    let mut s = 0.0;
    for j in 0..m {
        let yy = sample_at(y[0], y[1], m, j, rule);
        for i in 0..n {
            s += f(sample_at(x[0], x[1], n, i, rule), yy);
        }
    }
    s * da
}

const GL_X: [f64; 3] = [0.238_619_186_083_196_9, 0.661_209_386_466_264_5, 0.932_469_514_203_152];
const GL_W: [f64; 3] = [0.467_913_934_572_691, 0.360_761_573_048_138_6, 0.171_324_492_379_170_4];

/// Reference value of the double integral: composite 6-point Gauss-Legendre, 24 panels per axis (exact for
/// polynomials up to degree 11 in each variable per panel, so exact to rounding for low-degree polynomials,
/// converged to ~1e-12 for smooth integrands).
pub fn integral(f: &dyn Fn(f64, f64) -> f64, x: [f64; 2], y: [f64; 2]) -> f64 {
    let panels = 24usize;
    let nodes = |lo: f64, hi: f64| -> Vec<(f64, f64)> {
        let w = (hi - lo) / panels as f64;
        let mut v = vec![];
        for p in 0..panels {
            let c = lo + w * (p as f64 + 0.5);
            for k in 0..3 {
                v.push((c - GL_X[k] * w / 2.0, GL_W[k] * w / 2.0));
                v.push((c + GL_X[k] * w / 2.0, GL_W[k] * w / 2.0));
            }
        }
        v
    };
    let (nx, ny) = (nodes(x[0], x[1]), nodes(y[0], y[1]));
    let mut s = 0.0;
    for (yy, wy) in &ny {
        for (xx, wx) in &nx {
            s += wx * wy * f(*xx, *yy);
        }
    }
    s
}

/// `v` as a fraction p/q with q <= 1000 when it is that close (1e-9) to one.
pub fn rational(v: f64) -> Option<(i64, i64)> {
    if !v.is_finite() {
        return None;
    }
    for q in 1..=1000i64 {
        let p = (v * q as f64).round();
        if (p / q as f64 - v).abs() <= 1e-9 * v.abs().max(1.0) {
            let g = gcd(p.abs() as i64, q);
            return Some((p as i64 / g.max(1), q / g.max(1)));
        }
    }
    None
}

fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

/// "9", "-3/2" ...
pub fn rational_text(v: f64) -> Option<String> {
    rational(v).map(|(p, q)| if q == 1 { format!("{p}") } else { format!("{p}/{q}") })
}
