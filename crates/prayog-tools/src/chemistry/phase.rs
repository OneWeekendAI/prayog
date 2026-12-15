//! Phase diagrams for `chem_phase`: vapour-pressure, sublimation and melting curves of water and carbon dioxide, the phase of
//! a point (T, P), the named transitions along a path and the heating curve. Temperatures in kelvin, pressures in Pa.
//! Pure functions, no scene access.

pub const ATM: f64 = 101_325.0;
pub const T0: f64 = 273.15;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Solid,
    Liquid,
    Gas,
    Supercritical,
}

impl Phase {
    pub fn name(self) -> &'static str {
        match self {
            Phase::Solid => "solid",
            Phase::Liquid => "liquid",
            Phase::Gas => "gas",
            Phase::Supercritical => "supercritical fluid",
        }
    }
}

/// The name of the transition going from `a` to `b`.
pub fn transition(a: Phase, b: Phase) -> &'static str {
    use Phase::*;
    match (a, b) {
        (Solid, Liquid) => "melting",
        (Liquid, Solid) => "freezing",
        (Liquid, Gas) => "boiling",
        (Gas, Liquid) => "condensation",
        (Solid, Gas) => "sublimation",
        (Gas, Solid) => "deposition",
        (_, Supercritical) | (Supercritical, _) => "becomes supercritical (no sharp transition)",
        _ => "transition",
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Substance {
    pub key: &'static str,
    pub name: &'static str,
    pub tex: &'static str,
    /// Triple point (K, Pa) and critical point (K, Pa).
    pub triple: (f64, f64),
    pub critical: (f64, f64),
    /// Slope dP/dT of the melting curve at the triple point in Pa/K (negative for water).
    pub melt_slope: f64,
    /// Third point on the vaporisation curve (K, Pa) and a point on the sublimation curve (K, Pa).
    vap_mid: (f64, f64),
    sub_pt: (f64, f64),
    /// Drawing window: T in deg C, log10 P in Pa.
    pub t_win: (f64, f64),
    pub lp_win: (f64, f64),
    /// Melting-curve slope exaggeration used in the schematic look (1 = true scale).
    pub exag: f64,
    /// Specific heats (J/g/K) of solid, liquid, gas; latent heats of fusion and vaporisation or sublimation (J/g).
    pub c: [f64; 3],
    pub l_fus: f64,
    pub l_vap: f64,
    pub l_sub: f64,
}

pub const WATER: Substance = Substance {
    key: "water",
    name: "water",
    tex: "\\ce{H2O}",
    triple: (273.16, 611.657),
    critical: (647.096, 22.064e6),
    melt_slope: -13.5e6,
    vap_mid: (373.124, ATM),
    sub_pt: (253.15, 103.2),
    t_win: (-80.0, 560.0),
    lp_win: (0.0, 8.0),
    exag: 10.0,
    c: [2.09, 4.18, 2.01],
    l_fus: 334.0,
    l_vap: 2260.0,
    l_sub: 2594.0,
};

pub const CO2: Substance = Substance {
    key: "co2",
    name: "carbon dioxide",
    tex: "\\ce{CO2}",
    triple: (216.55, 5.185e5),
    critical: (304.13, 7.38e6),
    melt_slope: 5.0e6,
    vap_mid: (253.15, 19.7e5),
    sub_pt: (194.65, ATM),
    t_win: (-110.0, 90.0),
    lp_win: (3.0, 8.0),
    exag: 1.0,
    c: [1.2, 2.0, 0.85],
    l_fus: 196.0,
    l_vap: 574.0,
    l_sub: 571.0,
};

pub fn substance(s: &str) -> Option<&'static Substance> {
    match s.trim().to_lowercase().replace([' ', '_', '-'], "").as_str() {
        "water" | "h2o" => Some(&WATER),
        "co2" | "carbondioxide" => Some(&CO2),
        _ => None,
    }
}

/// Solves the 3x3 system for ln P = a + b/T + c ln T through three points.
fn fit3(p: [(f64, f64); 3]) -> [f64; 3] {
    let mut m = [[0.0; 4]; 3];
    for (i, (t, pr)) in p.iter().enumerate() {
        m[i] = [1.0, 1.0 / t, t.ln(), pr.ln()];
    }
    for i in 0..3 {
        let piv = (i..3).max_by(|&a, &b| m[a][i].abs().partial_cmp(&m[b][i].abs()).unwrap()).unwrap();
        m.swap(i, piv);
        for r in 0..3 {
            if r != i {
                let f = m[r][i] / m[i][i];
                for c in i..4 {
                    m[r][c] -= f * m[i][c];
                }
            }
        }
    }
    [m[0][3] / m[0][0], m[1][3] / m[1][1], m[2][3] / m[2][2]]
}

impl Substance {
    /// Vapour pressure in Pa at `t` K (from the triple point to the critical point).
    pub fn p_vap(&self, t: f64) -> f64 {
        let [a, b, c] = fit3([self.triple, self.vap_mid, self.critical]);
        (a + b / t + c * t.ln()).exp()
    }
    /// Sublimation pressure in Pa at `t` K (below the triple point).
    pub fn p_sub(&self, t: f64) -> f64 {
        let (t1, p1) = self.triple;
        let (t2, p2) = self.sub_pt;
        let b = (p1 / p2).ln() / (1.0 / t2 - 1.0 / t1);
        p1 * (b * (1.0 / t1 - 1.0 / t)).exp()
    }
    /// Melting temperature in K at pressure `p` Pa (straight line of slope `melt_slope / exag` in the drawing).
    pub fn t_melt(&self, p: f64, exag: f64) -> f64 {
        self.triple.0 + (p - self.triple.1) / (self.melt_slope / exag)
    }
    /// The phase at `t` K and `p` Pa. `exag` is the melting-curve exaggeration (1 = true).
    pub fn phase(&self, t: f64, p: f64, exag: f64) -> Phase {
        let (tt, pt) = self.triple;
        let (tc, pc) = self.critical;
        if p < pt {
            return if p > self.p_sub(t.min(tt)) && t < tt { Phase::Solid } else { Phase::Gas };
        }
        if t < self.t_melt(p, exag) {
            return Phase::Solid;
        }
        if t >= tc {
            return if p >= pc { Phase::Supercritical } else { Phase::Gas };
        }
        if p >= self.p_vap(t) {
            Phase::Liquid
        } else {
            Phase::Gas
        }
    }
    /// Temperature in K where the vapour or sublimation curve reaches `p` (bisection), if inside the curve's range.
    pub fn t_boil(&self, p: f64) -> Option<f64> {
        let (tt, pt) = self.triple;
        let (tc, pc) = self.critical;
        if p >= pt && p <= pc {
            let (mut lo, mut hi) = (tt, tc);
            for _ in 0..80 {
                let m = 0.5 * (lo + hi);
                if self.p_vap(m) < p {
                    lo = m;
                } else {
                    hi = m;
                }
            }
            Some(0.5 * (lo + hi))
        } else if p < pt {
            let (mut lo, mut hi) = (50.0, tt);
            for _ in 0..80 {
                let m = 0.5 * (lo + hi);
                if self.p_sub(m) < p {
                    lo = m;
                } else {
                    hi = m;
                }
            }
            Some(0.5 * (lo + hi))
        } else {
            None
        }
    }
}

/// A phase change met along a path: the temperature (K) or pressure (Pa) where it happens.
#[derive(Debug, Clone)]
pub struct Crossing {
    pub from: Phase,
    pub to: Phase,
    pub at: f64,
    pub name: &'static str,
}

/// Walks `n` samples along `pos(u)` for u in 0..1 and returns the phases visited with the crossings (refined by bisection).
pub fn walk(sub: &Substance, exag: f64, pos: &dyn Fn(f64) -> (f64, f64), at: &dyn Fn(f64) -> f64) -> (Vec<Phase>, Vec<Crossing>) {
    let n = 2000;
    let ph = |u: f64| {
        let (t, p) = pos(u);
        sub.phase(t, p, exag)
    };
    let mut seq = vec![ph(0.0)];
    let mut cr = vec![];
    for i in 1..=n {
        let (u0, u1) = ((i - 1) as f64 / n as f64, i as f64 / n as f64);
        let (a, b) = (ph(u0), ph(u1));
        if a != b {
            let (mut lo, mut hi) = (u0, u1);
            for _ in 0..50 {
                let m = 0.5 * (lo + hi);
                if ph(m) == a {
                    lo = m;
                } else {
                    hi = m;
                }
            }
            cr.push(Crossing { from: a, to: b, at: at(0.5 * (lo + hi)), name: transition(a, b) });
            seq.push(b);
        }
    }
    (seq, cr)
}

/// Heating curve at 1 atm of 1 g from `t0` to `t1` deg C: segments `(label, phase, q0, q1, T0, T1)` with heat in kJ.
pub fn heating(sub: &Substance, t0: f64, t1: f64) -> Vec<(String, f64, f64, f64, f64)> {
    let mut v: Vec<(String, f64, f64, f64, f64)> = vec![];
    let mut q = 0.0;
    let mut t = t0;
    let add = |label: &str, dq: f64, ta: f64, tb: f64, v: &mut Vec<(String, f64, f64, f64, f64)>, q: &mut f64| {
        v.push((label.to_string(), *q, *q + dq, ta, tb));
        *q += dq;
    };
    let t_trans: Vec<(f64, &str)> = if sub.key == "water" { vec![(0.0, "fusion"), (100.0, "vap")] } else { vec![(-78.5, "sub")] };
    let names: [&str; 3] = ["solid", "liquid", "gas"];
    let mut phase_i = 0;
    for (tx, kind) in t_trans {
        if t < tx && t1 > tx {
            add(names[phase_i], sub.c[phase_i] * (tx - t) / 1000.0, t, tx, &mut v, &mut q);
            t = tx;
            let (l, lab) = match kind {
                "fusion" => (sub.l_fus, "melting"),
                "vap" => (sub.l_vap, "boiling"),
                _ => (sub.l_sub, "sublimation"),
            };
            add(lab, l / 1000.0, tx, tx, &mut v, &mut q);
            phase_i = if kind == "sub" { 2 } else { phase_i + 1 };
        } else if t >= tx {
            phase_i = if kind == "sub" { 2 } else { phase_i + 1 };
        }
    }
    add(names[phase_i], sub.c[phase_i] * (t1 - t) / 1000.0, t, t1, &mut v, &mut q);
    v
}
