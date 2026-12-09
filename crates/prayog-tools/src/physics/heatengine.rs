//! Heat engines and refrigerators on a P-V diagram, for `phys_heatengine`. An ideal gas (`P V = n R T`, `Cv = R / (gamma - 1)`)
//! goes round a closed cycle of four legs (isotherm, adiabat `P V^gamma = const`, isobar, isochore). Every leg's heat is found
//! from the first law, `Q = dU + W` with `dU = n Cv dT` and `W` the numerically integrated `integral P dV` along the leg; the
//! cycle's `Qh` is the sum of the positive leg heats, `Qc` the sum of the negative ones, `W = Qh - Qc` (never taken from an
//! efficiency formula). The closed forms (`1 - Tc/Th`, `1 - r^(1-gamma)`, the rectangle formula, COP) are kept apart to check against.
//! Units are SI here: P in Pa, V in m^3, T in K, Q and W in J.

/// Gas constant, J / (mol K).
pub const R: f64 = 8.314462618;
/// Samples per leg for drawing and for the leg integrals.
pub const LEG_SAMPLES: usize = 400;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct State {
    pub p: f64,
    pub v: f64,
}
impl State {
    /// Temperature from `P V = n R T`.
    pub fn t(&self, n: f64) -> f64 {
        self.p * self.v / (n * R)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegKind {
    Isotherm,
    Adiabat,
    Isobar,
    Isochore,
}
impl LegKind {
    pub fn name(&self) -> &'static str {
        match self {
            LegKind::Isotherm => "isotherm",
            LegKind::Adiabat => "adiabat",
            LegKind::Isobar => "isobar",
            LegKind::Isochore => "isochore",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Leg {
    pub kind: LegKind,
    pub a: State,
    pub b: State,
}
impl Leg {
    /// Points `(V, P)` along the leg from `a` to `b`, `LEG_SAMPLES + 1` of them.
    pub fn path(&self, gamma: f64) -> Vec<(f64, f64)> {
        let m = LEG_SAMPLES;
        (0..=m)
            .map(|i| {
                let f = i as f64 / m as f64;
                match self.kind {
                    LegKind::Isochore => (self.a.v, self.a.p + (self.b.p - self.a.p) * f),
                    LegKind::Isobar => (self.a.v + (self.b.v - self.a.v) * f, self.a.p),
                    LegKind::Isotherm => {
                        let v = self.a.v + (self.b.v - self.a.v) * f;
                        (v, self.a.p * self.a.v / v)
                    }
                    LegKind::Adiabat => {
                        let v = self.a.v + (self.b.v - self.a.v) * f;
                        (v, self.a.p * (self.a.v / v).powf(gamma))
                    }
                }
            })
            .collect()
    }
}

#[derive(Debug, Clone)]
pub struct Cycle {
    pub names: Vec<&'static str>,
    pub corners: Vec<State>,
    pub legs: Vec<Leg>,
    pub gamma: f64,
    pub n: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct LegHeat {
    pub w: f64,
    pub du: f64,
    pub q: f64,
}

#[derive(Debug, Clone)]
pub struct Summary {
    pub legs: Vec<LegHeat>,
    pub qh: f64,
    pub qc: f64,
    pub w: f64,
    pub eta: f64,
}

/// `integral P dV` along a sampled path (Simpson's rule; needs an even number of intervals, else trapezoids).
pub fn integrate_pdv(path: &[(f64, f64)]) -> f64 {
    let m = path.len() - 1;
    if m.is_multiple_of(2) && m >= 2 {
        // Simpson on a uniform parameter: P(V) is sampled at uniform V for P-V legs; for an isochore dV = 0 so it is exactly 0
        let mut s = 0.0;
        for i in (0..m).step_by(2) {
            let (v0, p0) = path[i];
            let (v1, p1) = path[i + 1];
            let (v2, p2) = path[i + 2];
            let _ = v1;
            s += (v2 - v0) / 6.0 * (p0 + 4.0 * p1 + p2);
        }
        s
    } else {
        path.windows(2).map(|w| 0.5 * (w[0].1 + w[1].1) * (w[1].0 - w[0].0)).sum()
    }
}

/// `integral P dV` around a closed sampled loop (last point joins the first): the signed enclosed area, positive when clockwise on a
/// P-V diagram (V to the right, P up).
pub fn loop_integral(pts: &[(f64, f64)]) -> f64 {
    let k = pts.len();
    (0..k).map(|i| {
        let (a, b) = (pts[i], pts[(i + 1) % k]);
        0.5 * (a.1 + b.1) * (b.0 - a.0)
    }).sum()
}

impl Cycle {
    /// Heat of every leg from the first law and the cycle totals.
    pub fn analyse(&self) -> Summary {
        let cv = R / (self.gamma - 1.0);
        let legs: Vec<LegHeat> = self
            .legs
            .iter()
            .map(|l| {
                let w = integrate_pdv(&l.path(self.gamma));
                let du = self.n * cv * (l.b.t(self.n) - l.a.t(self.n));
                LegHeat { w, du, q: du + w }
            })
            .collect();
        let scale = legs.iter().map(|l| l.q.abs()).fold(0.0, f64::max).max(f64::MIN_POSITIVE);
        let (mut qh, mut qc) = (0.0, 0.0);
        for l in &legs {
            if l.q.abs() <= 1e-7 * scale {
                continue; // adiabatic leg: no heat
            }
            if l.q > 0.0 {
                qh += l.q;
            } else {
                qc += -l.q;
            }
        }
        let w = qh - qc;
        Summary { legs, qh, qc, w, eta: if qh > 0.0 { w / qh } else { 0.0 } }
    }
    /// The same cycle run the other way round (refrigerator / heat pump): corners and legs reversed.
    pub fn reversed(&self) -> Cycle {
        let k = self.corners.len();
        let mut corners = vec![];
        let mut names = vec![];
        for i in 0..k {
            corners.push(self.corners[(k - i) % k]);
            names.push(self.names[(k - i) % k]);
        }
        let legs = self.legs.iter().rev().map(|l| Leg { kind: l.kind, a: l.b, b: l.a }).collect();
        Cycle { names, corners, legs, gamma: self.gamma, n: self.n }
    }
    /// The whole closed path as `(V, P)` points (legs joined, no repeated corner).
    pub fn loop_points(&self) -> Vec<(f64, f64)> {
        let mut out = vec![];
        for l in &self.legs {
            let p = l.path(self.gamma);
            out.extend_from_slice(&p[..p.len() - 1]);
        }
        out
    }
    pub fn temperatures(&self) -> Vec<f64> {
        self.corners.iter().map(|c| c.t(self.n)).collect()
    }
}

fn st(p: f64, v: f64) -> State {
    State { p, v }
}

/// Carnot cycle A -> B (isotherm at `th`, volume x `ratio`) -> C (adiabat down to `tc`) -> D (isotherm at `tc`) -> A (adiabat up).
/// The adiabat end volumes come from `T V^(gamma-1) = const`, the pressures from `P = n R T / V`.
pub fn carnot_cycle(n: f64, gamma: f64, th: f64, tc: f64, ratio: f64, v_a: f64) -> Cycle {
    let a = st(n * R * th / v_a, v_a);
    let vb = v_a * ratio;
    let b = st(n * R * th / vb, vb);
    let k = (th / tc).powf(1.0 / (gamma - 1.0));
    let vc = vb * k;
    let c = st(n * R * tc / vc, vc);
    let vd = v_a * k;
    let d = st(n * R * tc / vd, vd);
    Cycle {
        names: vec!["A", "B", "C", "D"],
        corners: vec![a, b, c, d],
        legs: vec![
            Leg { kind: LegKind::Isotherm, a, b },
            Leg { kind: LegKind::Adiabat, a: b, b: c },
            Leg { kind: LegKind::Isotherm, a: c, b: d },
            Leg { kind: LegKind::Adiabat, a: d, b: a },
        ],
        gamma,
        n,
    }
}

/// Lowest temperature after compression in an Otto cycle, `tc r^(gamma-1)`.
pub fn otto_t2(tc: f64, r: f64, gamma: f64) -> f64 {
    tc * r.powf(gamma - 1.0)
}

/// Otto cycle 1 (largest volume, `T = tc`) -> 2 (adiabatic compression by `r`) -> 3 (isochoric heating to `th`) -> 4 (adiabatic expansion) -> 1 (isochoric cooling).
pub fn otto_cycle(n: f64, gamma: f64, th: f64, tc: f64, r: f64, v_min: f64) -> Cycle {
    let v1 = v_min * r;
    let s1 = st(n * R * tc / v1, v1);
    let s2 = st(s1.p * r.powf(gamma), v_min);
    let s3 = st(n * R * th / v_min, v_min);
    let s4 = st(s3.p * r.powf(-gamma), v1);
    Cycle {
        names: vec!["S1", "S2", "S3", "S4"],
        corners: vec![s1, s2, s3, s4],
        legs: vec![
            Leg { kind: LegKind::Adiabat, a: s1, b: s2 },
            Leg { kind: LegKind::Isochore, a: s2, b: s3 },
            Leg { kind: LegKind::Adiabat, a: s3, b: s4 },
            Leg { kind: LegKind::Isochore, a: s4, b: s1 },
        ],
        gamma,
        n,
    }
}

/// Rectangle A (`tc`, volume `v_a`) -> B (isochoric heating to pressure ratio `p_ratio`) -> C (isobaric expansion by `v_ratio`) -> D (isochoric cooling) -> A (isobaric compression).
pub fn rectangle_cycle(n: f64, gamma: f64, tc: f64, v_ratio: f64, p_ratio: f64, v_a: f64) -> Cycle {
    let pa = n * R * tc / v_a;
    let a = st(pa, v_a);
    let b = st(pa * p_ratio, v_a);
    let c = st(pa * p_ratio, v_a * v_ratio);
    let d = st(pa, v_a * v_ratio);
    Cycle {
        names: vec!["A", "B", "C", "D"],
        corners: vec![a, b, c, d],
        legs: vec![
            Leg { kind: LegKind::Isochore, a, b },
            Leg { kind: LegKind::Isobar, a: b, b: c },
            Leg { kind: LegKind::Isochore, a: c, b: d },
            Leg { kind: LegKind::Isobar, a: d, b: a },
        ],
        gamma,
        n,
    }
}

/// Carnot efficiency `1 - Tc/Th`.
pub fn carnot_eta(th: f64, tc: f64) -> f64 {
    1.0 - tc / th
}
/// Otto efficiency `1 - r^(1-gamma)`.
pub fn otto_eta(r: f64, gamma: f64) -> f64 {
    1.0 - r.powf(1.0 - gamma)
}
/// Rectangle efficiency with pressure ratio `p = P2/P1` and volume ratio `r = V2/V1`:
/// `(p-1)(r-1) / ((p-1)/(gamma-1) + gamma p (r-1)/(gamma-1))`.
pub fn rectangle_eta(p: f64, r: f64, gamma: f64) -> f64 {
    (p - 1.0) * (r - 1.0) / (((p - 1.0) + gamma * p * (r - 1.0)) / (gamma - 1.0))
}
/// Carnot refrigerator `COP = Tc / (Th - Tc)`.
pub fn cop_fridge(th: f64, tc: f64) -> f64 {
    tc / (th - tc)
}
/// Carnot heat pump `COP = Th / (Th - Tc)`.
pub fn cop_heatpump(th: f64, tc: f64) -> f64 {
    th / (th - tc)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol * (1.0 + b.abs()), "{a} vs {b}");
    }

    #[test]
    fn carnot_numbers_match_closed_form() {
        for g in [5.0 / 3.0, 1.4] {
            let c = carnot_cycle(0.1, g, 600.0, 300.0, 2.0, 1e-3);
            let s = c.analyse();
            close(s.eta, 0.5, 1e-9);
            // isotherm heats: n R T ln(ratio)
            close(s.qh, 0.1 * R * 600.0 * 2f64.ln(), 1e-6);
            close(s.qc, 0.1 * R * 300.0 * 2f64.ln(), 1e-6);
            close(s.w, s.qh - s.qc, 1e-12);
            assert!(s.legs[1].q.abs() < 1e-6 && s.legs[3].q.abs() < 1e-6);
            close(loop_integral(&c.loop_points()), s.w, 1e-4);
        }
    }

    #[test]
    fn otto_eta_is_one_minus_r_pow() {
        let c = otto_cycle(0.1, 1.4, 1500.0, 300.0, 8.0, 1e-3);
        let s = c.analyse();
        close(s.eta, otto_eta(8.0, 1.4), 1e-9);
        close(otto_eta(8.0, 1.4), 1.0 - 8f64.powf(-0.4), 1e-12);
        close(loop_integral(&c.loop_points()), s.w, 1e-4);
        assert!(otto_t2(300.0, 8.0, 1.4) < 1500.0);
    }

    #[test]
    fn rectangle_eta_matches_formula() {
        let c = rectangle_cycle(0.1, 5.0 / 3.0, 300.0, 2.0, 2.0, 1e-3);
        let s = c.analyse();
        close(s.eta, rectangle_eta(2.0, 2.0, 5.0 / 3.0), 1e-9);
        // W = (P2 - P1)(V2 - V1) = P1 V1 (p-1)(r-1)
        close(s.w, c.corners[0].p * c.corners[0].v, 1e-9);
    }

    #[test]
    fn reversed_cycle_gives_cop() {
        let c = carnot_cycle(0.1, 5.0 / 3.0, 600.0, 300.0, 2.0, 1e-3).reversed();
        let s = c.analyse();
        assert!(s.w < 0.0, "work is done on the gas");
        // run backwards the positive leg heat is the heat taken from the cold side, the negative the heat given to the hot side
        close(s.qh, c.n * R * 300.0 * 2f64.ln(), 1e-6);
        close(s.qc, c.n * R * 600.0 * 2f64.ln(), 1e-6);
        close(s.qh / -s.w, cop_fridge(600.0, 300.0), 1e-9);
        close(s.qc / -s.w, cop_heatpump(600.0, 300.0), 1e-9);
    }
}
