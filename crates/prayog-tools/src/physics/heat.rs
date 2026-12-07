//! Heat transfer and calorimetry, closed forms for `phys_heat`. Steady conduction along a lagged rod: `Q/t = k A (Th - Tc) / L`,
//! thermal resistance `R = L / (k A)` (`Q/t = dT / R`); slabs in series add resistances (`R = sum L_i / (k_i A)`, one common `Q/t`),
//! slabs in parallel add conductances (`Q/t = sum k_i A_i dT / L`). Calorimetry: mixing to equilibrium by energy conservation, with
//! ice melting at 0 degC (latent heat `LF_ICE`), including the case where not all the ice melts (final temperature 0 degC).

/// Latent heat of fusion of ice in J/kg.
pub const LF_ICE: f64 = 334_000.0;
/// Specific heat of liquid water in J/(kg K).
pub const C_WATER: f64 = 4186.0;
/// Specific heat of ice in J/(kg K).
pub const C_ICE: f64 = 2100.0;
/// Thermal conductivity of copper in W/(m K).
pub const K_COPPER: f64 = 385.0;

/// Heat current `k A (Th - Tc) / L` in W (A in m^2, L in m).
pub fn rate(k: f64, a: f64, th: f64, tc: f64, l: f64) -> f64 {
    k * a * (th - tc) / l
}
/// Temperature gradient `dT/dx = (Tc - Th) / L` along the rod from the hot end (negative) in K/m.
pub fn gradient(th: f64, tc: f64, l: f64) -> f64 {
    (tc - th) / l
}
/// Thermal resistance `L / (k A)` in K/W.
pub fn resistance(l: f64, k: f64, a: f64) -> f64 {
    l / (k * a)
}
/// Steady temperature at distance `x` from the hot end of a uniform rod.
pub fn temp_at(th: f64, tc: f64, l: f64, x: f64) -> f64 {
    th + (tc - th) * x / l
}

/// One slab: conductivity `k` (W/(m K)), length `l` (m) along the heat flow, cross-section `a` (m^2).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slab {
    pub k: f64,
    pub l: f64,
    pub a: f64,
}
impl Slab {
    pub fn resistance(&self) -> f64 {
        resistance(self.l, self.k, self.a)
    }
}
/// Series: total resistance `sum L_i / (k_i A_i)` (the areas are equal).
pub fn series_resistance(s: &[Slab]) -> f64 {
    s.iter().map(Slab::resistance).sum()
}
/// Series: the one heat current through every slab, `(Th - Tc) / R_total`.
pub fn series_rate(s: &[Slab], th: f64, tc: f64) -> f64 {
    (th - tc) / series_resistance(s)
}
/// Series: temperatures at the slab boundaries, hot end first (`n + 1` values, last is `Tc`).
pub fn series_temps(s: &[Slab], th: f64, tc: f64) -> Vec<f64> {
    let q = series_rate(s, th, tc);
    let mut t = th;
    let mut out = vec![t];
    for sl in s {
        t -= q * sl.resistance();
        out.push(t);
    }
    if let Some(last) = out.last_mut() {
        *last = tc;
    }
    out
}
/// Parallel: heat current in each slab, `k_i A_i (Th - Tc) / L` with the common length `l`.
pub fn parallel_rates(s: &[Slab], th: f64, tc: f64, l: f64) -> Vec<f64> {
    s.iter().map(|x| rate(x.k, x.a, th, tc, l)).collect()
}

/// Result of mixing to equilibrium (all temperatures in degC, heats in J, masses in kg).
#[derive(Debug, Clone, PartialEq)]
pub struct Mix {
    pub tf: f64,
    /// Mass of ice that melted.
    pub melted: f64,
    /// Mass of ice left at 0 degC.
    pub ice_left: f64,
    /// Heat given up by the hot body (positive when it cools).
    pub q_hot: f64,
    /// Heat taken up (positive) or given up (negative) by the liquid.
    pub q_liquid: f64,
    /// Heat taken up by the ice: warming to 0, melting and warming the melt water.
    pub q_ice: f64,
    /// Total heat given up by the parts that cool.
    pub q_lost: f64,
    /// Total heat taken up by the parts that warm or melt.
    pub q_gained: f64,
}

/// Mix a hot body `(m1, c1, t1)` with a liquid `(m2, c2, t2)` and `mi` kg of ice at `t_ice <= 0` degC (specific heat `c_ice`).
/// Needs `t1 > t2 >= 0` for the liquid. The melt water has the liquid's specific heat `c2`. Fails when there is not even enough heat to
/// bring the ice to 0 degC (the liquid would freeze, which this model does not cover).
#[allow(clippy::too_many_arguments)]
pub fn mix(m1: f64, c1: f64, t1: f64, m2: f64, c2: f64, t2: f64, mi: f64, t_ice: f64, c_ice: f64) -> Result<Mix, String> {
    let cap = m1 * c1 + m2 * c2;
    let (tf, melted);
    if mi <= 0.0 {
        tf = (m1 * c1 * t1 + m2 * c2 * t2) / cap;
        melted = 0.0;
    } else {
        let avail = m1 * c1 * t1 + m2 * c2 * t2; // heat released cooling both to 0 degC
        let q_warm = mi * c_ice * (0.0 - t_ice);
        let q_melt = mi * LF_ICE;
        if avail < q_warm {
            return Err("there is not enough heat to even warm the ice to 0 degC (the liquid would freeze): use more or hotter hot body, less ice, or a warmer ice".into());
        }
        if avail - q_warm >= q_melt {
            tf = (avail - q_warm - q_melt) / (cap + mi * c2);
            melted = mi;
        } else {
            tf = 0.0;
            melted = (avail - q_warm) / LF_ICE;
        }
    }
    let q_hot = m1 * c1 * (t1 - tf);
    let q_liquid = m2 * c2 * (tf - t2);
    let q_ice = if mi > 0.0 { mi * c_ice * (0.0 - t_ice) + melted * LF_ICE + melted * c2 * tf } else { 0.0 };
    let parts = [-q_hot, q_liquid, q_ice];
    let q_lost: f64 = parts.iter().filter(|v| **v < 0.0).map(|v| -v).sum();
    let q_gained: f64 = parts.iter().filter(|v| **v > 0.0).sum();
    Ok(Mix { tf, melted, ice_left: (mi - melted).max(0.0), q_hot, q_liquid, q_ice, q_lost, q_gained })
}

/// Heating curve of the ice (mass `mi`, start `t_ice`) as `(heat absorbed in J, temperature in degC)` corners up to the final state of
/// [`mix`]: warming to 0, the flat melting plateau, then the melt water warming to `tf`.
pub fn ice_curve(mi: f64, t_ice: f64, c_ice: f64, c_w: f64, m: &Mix) -> Vec<(f64, f64)> {
    let mut pts = vec![(0.0, t_ice)];
    let mut q = 0.0;
    if t_ice < 0.0 {
        q += mi * c_ice * (0.0 - t_ice);
        pts.push((q, 0.0));
    }
    q += m.melted * LF_ICE;
    pts.push((q, 0.0));
    if m.tf > 0.0 {
        q += m.melted * c_w * m.tf;
        pts.push((q, m.tf));
    }
    pts
}

#[cfg(test)]
mod tests {
    use super::*;
    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9 * (1.0 + b.abs()), "{a} vs {b}");
    }
    #[test]
    fn conduction_numbers() {
        near(rate(385.0, 1e-4, 100.0, 0.0, 1.0), 3.85);
        near(resistance(1.0, 385.0, 1e-4), 1.0 / 0.0385);
        near(gradient(100.0, 0.0, 2.0), -50.0);
        near(temp_at(100.0, 0.0, 2.0, 0.5), 75.0);
    }
    #[test]
    fn series_and_parallel() {
        let s = [Slab { k: 400.0, l: 0.1, a: 1e-3 }, Slab { k: 40.0, l: 0.1, a: 1e-3 }];
        near(series_resistance(&s), 0.25 + 2.5);
        let t = series_temps(&s, 100.0, 0.0);
        near(t[1], 100.0 - 100.0 * 0.25 / 2.75);
        near(series_rate(&s, 100.0, 0.0) * 2.75, 100.0);
        let p = parallel_rates(&[Slab { k: 400.0, l: 1.0, a: 1e-3 }, Slab { k: 40.0, l: 1.0, a: 2e-3 }], 100.0, 0.0, 0.5);
        near(p[0], 80.0);
        near(p[1], 16.0);
    }
    #[test]
    fn mixing() {
        let m = mix(1.0, 1000.0, 100.0, 1.0, 1000.0, 0.0, 0.0, 0.0, C_ICE).unwrap();
        near(m.tf, 50.0);
        near(m.q_lost, m.q_gained);
        // all melts: 1 kg water at 20, 0.1 kg ice, hot 1 kg x 1000 at 100
        let m = mix(1.0, 1000.0, 100.0, 1.0, 4186.0, 20.0, 0.1, 0.0, C_ICE).unwrap();
        near(m.melted, 0.1);
        near(m.q_lost, m.q_gained);
        // partial melt
        let m = mix(0.1, 385.0, 50.0, 0.05, 4186.0, 5.0, 1.0, 0.0, C_ICE).unwrap();
        near(m.tf, 0.0);
        assert!(m.melted > 0.0 && m.melted < 1.0);
        near(m.q_lost, m.q_gained);
        assert!(mix(0.01, 385.0, 10.0, 0.01, 4186.0, 1.0, 5.0, -20.0, C_ICE).is_err());
    }
}
