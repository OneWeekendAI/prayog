//! Entropy, closed forms for `phys_entropy`. A reversible heat `dQ` at temperature `T` changes the entropy by `dS = dQ / T`.
//! Isothermal ideal gas `dS = n R ln(V2/V1)`; heating a solid or liquid `dS = m c ln(T2/T1)`; melting `dS = m L / Tm`;
//! mixing two water masses `dS_total = m1 c ln(Tf/T1) + m2 c ln(Tf/T2) >= 0`. Cycles are drawn in the T-S plane, where the enclosed
//! area is the net work `W = Qh - Qc`.

/// Molar gas constant, J/(mol K).
pub const R: f64 = 8.314_462_618;
/// Specific heat of liquid water, J/(kg K).
pub const C_WATER: f64 = 4186.0;
/// Latent heat of fusion of ice, J/kg.
pub const L_ICE: f64 = 3.34e5;
/// Melting point of ice, K.
pub const T_MELT: f64 = 273.15;
/// Heat capacity ratio of a diatomic ideal gas (Otto cycle).
pub const GAMMA: f64 = 1.4;

/// Isothermal ideal gas, volume `v1` to `v2`: `n R ln(v2/v1)`.
pub fn ds_isothermal(n: f64, v1: f64, v2: f64) -> f64 {
    n * R * (v2 / v1).ln()
}
/// Heat absorbed in a reversible isothermal change at `t`: `Q = T dS`.
pub fn q_isothermal(n: f64, t: f64, v1: f64, v2: f64) -> f64 {
    t * ds_isothermal(n, v1, v2)
}
/// Heating a mass `m` of specific heat `c` from `t1` to `t2`: `m c ln(t2/t1)`.
pub fn ds_heating(m: f64, c: f64, t1: f64, t2: f64) -> f64 {
    m * c * (t2 / t1).ln()
}
/// Heat for that change, `m c (t2 - t1)`.
pub fn q_heating(m: f64, c: f64, t1: f64, t2: f64) -> f64 {
    m * c * (t2 - t1)
}
/// Melting `m` at `tm` with latent heat `l`: `m l / tm`.
pub fn ds_melting(m: f64, l: f64, tm: f64) -> f64 {
    m * l / tm
}
/// Final temperature of two water masses mixed in isolation.
pub fn t_final(m1: f64, t1: f64, m2: f64, t2: f64) -> f64 {
    (m1 * t1 + m2 * t2) / (m1 + m2)
}
/// Entropy change of one part of the mixture, `m c ln(tf/t)`.
pub fn ds_part(m: f64, c: f64, tf: f64, t: f64) -> f64 {
    m * c * (tf / t).ln()
}
/// Total entropy change of the mixing (always `>= 0`, zero only for `t1 == t2`).
pub fn ds_mixing(m1: f64, t1: f64, m2: f64, t2: f64, c: f64) -> f64 {
    let tf = t_final(m1, t1, m2, t2);
    ds_part(m1, c, tf, t1) + ds_part(m2, c, tf, t2)
}

/// Carnot efficiency `1 - tc/th`.
pub fn carnot_eta(th: f64, tc: f64) -> f64 {
    1.0 - tc / th
}
/// Heat in on the hot isotherm, the area under the top edge of the T-S rectangle: `Th dS`.
pub fn carnot_qh(th: f64, ds: f64) -> f64 {
    th * ds
}
/// Heat out on the cold isotherm, `Tc dS`.
pub fn carnot_qc(tc: f64, ds: f64) -> f64 {
    tc * ds
}
/// Net work, the enclosed area `(Th - Tc) dS`.
pub fn carnot_w(th: f64, tc: f64, ds: f64) -> f64 {
    (th - tc) * ds
}

/// Corner temperatures of an Otto cycle (`t1` start of compression, compression ratio `r`, peak `t3`): `[T1, T2, T3, T4]` with
/// `T2 = T1 r^(gamma-1)` (isentropic compression), `T4 = T3 r^(1-gamma)` (isentropic expansion).
pub fn otto_temps(t1: f64, r: f64, t3: f64) -> [f64; 4] {
    [t1, t1 * r.powf(GAMMA - 1.0), t3, t3 * r.powf(1.0 - GAMMA)]
}
/// Molar heat capacity at constant volume of a diatomic gas, `5/2 R`.
pub fn cv_molar() -> f64 {
    2.5 * R
}
/// Entropy of the state on a constant-volume line, `n cv ln(T/Tref)`.
pub fn s_isochore(n: f64, t: f64, tref: f64) -> f64 {
    n * cv_molar() * (t / tref).ln()
}
/// Otto heat in at constant volume `n cv (T3 - T2)`.
pub fn otto_qh(n: f64, t: &[f64; 4]) -> f64 {
    n * cv_molar() * (t[2] - t[1])
}
/// Otto heat out at constant volume `n cv (T4 - T1)`.
pub fn otto_qc(n: f64, t: &[f64; 4]) -> f64 {
    n * cv_molar() * (t[3] - t[0])
}
/// Otto efficiency `1 - r^(1-gamma)`.
pub fn otto_eta(r: f64) -> f64 {
    1.0 - r.powf(1.0 - GAMMA)
}
/// Area enclosed by a closed polygon `(s, t)` by the shoelace formula (positive for a clockwise loop in the T-S plane, i.e. an engine).
pub fn enclosed_area(pts: &[(f64, f64)]) -> f64 {
    let mut a = 0.0;
    for i in 0..pts.len() {
        let (x0, y0) = pts[i];
        let (x1, y1) = pts[(i + 1) % pts.len()];
        a += x0 * y1 - x1 * y0;
    }
    -0.5 * a
}

#[cfg(test)]
mod tests {
    use super::*;
    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9 * (1.0 + b.abs()), "{a} vs {b}");
    }

    #[test]
    fn isothermal_doubling_is_n_r_ln2() {
        near(ds_isothermal(1.0, 1.0, 2.0), R * 2f64.ln());
        near(ds_isothermal(2.0, 3.0, 1.0), -2.0 * R * 3f64.ln());
        near(q_isothermal(1.0, 300.0, 1.0, 2.0) / 300.0, ds_isothermal(1.0, 1.0, 2.0));
        near(ds_isothermal(1.0, 5.0, 5.0), 0.0);
    }
    #[test]
    fn heating_and_melting() {
        near(ds_heating(1.0, 4186.0, 300.0, 350.0), 4186.0 * (350.0f64 / 300.0).ln());
        // the integral of m c dT / T is bounded by Q/T2 < dS < Q/T1
        let (q, ds) = (q_heating(1.0, 4186.0, 300.0, 350.0), ds_heating(1.0, 4186.0, 300.0, 350.0));
        assert!(q / 350.0 < ds && ds < q / 300.0);
        near(ds_melting(1.0, L_ICE, T_MELT), 3.34e5 / 273.15);
    }
    #[test]
    fn mixing_is_positive_and_zero_for_equal_t() {
        let ds = ds_mixing(1.0, 350.0, 1.0, 290.0, C_WATER);
        assert!(ds > 0.0, "{ds}");
        near(t_final(1.0, 350.0, 1.0, 290.0), 320.0);
        near(ds_mixing(2.0, 300.0, 3.0, 300.0, C_WATER), 0.0);
        near(ds_mixing(1.0, 350.0, 3.0, 290.0, C_WATER), ds_part(1.0, C_WATER, t_final(1.0, 350.0, 3.0, 290.0), 350.0) + ds_part(3.0, C_WATER, t_final(1.0, 350.0, 3.0, 290.0), 290.0));
    }
    #[test]
    fn carnot_area_is_qh_minus_qc() {
        near(carnot_w(500.0, 300.0, 10.0), carnot_qh(500.0, 10.0) - carnot_qc(300.0, 10.0));
        near(carnot_w(500.0, 300.0, 10.0) / carnot_qh(500.0, 10.0), carnot_eta(500.0, 300.0));
        let rect = [(0.0, 300.0), (0.0, 500.0), (10.0, 500.0), (10.0, 300.0)];
        near(enclosed_area(&rect), 2000.0);
    }
    #[test]
    fn otto_first_principles() {
        let t = otto_temps(300.0, 8.0, 1500.0);
        near(t[1], 300.0 * 8f64.powf(0.4));
        near(t[3], 1500.0 / 8f64.powf(0.4));
        // eta = W/Qh = 1 - Tc-side/Th-side = 1 - r^(1-gamma)
        let (qh, qc) = (otto_qh(1.0, &t), otto_qc(1.0, &t));
        near((qh - qc) / qh, otto_eta(8.0));
        // both isochores span the same entropy: S3 - S2 = S4 - S1
        near(s_isochore(1.0, t[2], t[1]), s_isochore(1.0, t[3], t[0]));
    }
}
