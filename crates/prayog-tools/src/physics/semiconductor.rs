//! Semiconductor and logic helpers for `phys_semiconductor`. Pure functions, SI except where the name says cm.
pub const K_B: f64 = 1.380_649e-23;
pub const Q_E: f64 = 1.602_176_634e-19;
/// Vacuum permittivity in F/cm.
pub const EPS0_CM: f64 = 8.854_187_812_8e-14;

/// Thermal voltage `kT/q` in volts (25.85 mV at 300 K).
pub fn thermal_voltage(t: f64) -> f64 {
    K_B * t / Q_E
}

/// Shockley diode equation `I = Is (e^(V/(n VT)) - 1)`.
pub fn diode_current(is: f64, n: f64, vt: f64, v: f64) -> f64 {
    is * ((v / (n * vt)).exp() - 1.0)
}

/// Voltage at which the diode carries `i`: the inverse of the diode equation.
pub fn voltage_at(is: f64, n: f64, vt: f64, i: f64) -> f64 {
    n * vt * (i / is + 1.0).ln()
}

/// Built-in potential `VT ln(Na Nd / ni^2)` of a p-n junction (densities in the same unit).
pub fn built_in(vt: f64, na: f64, nd: f64, ni: f64) -> f64 {
    vt * (na * nd / (ni * ni)).ln()
}

/// Depletion width in cm at bias `v` (forward positive): `sqrt(2 eps (Vbi - v)/q (1/Na + 1/Nd))`, densities in 1/cm^3.
pub fn depletion_width_cm(eps_r: f64, vbi: f64, v: f64, na: f64, nd: f64) -> f64 {
    (2.0 * eps_r * EPS0_CM * (vbi - v) / Q_E * (1.0 / na + 1.0 / nd)).sqrt()
}

/// Peak field of the abrupt junction in V/cm: `2 (Vbi - v) / W`.
pub fn peak_field(vbi: f64, v: f64, w_cm: f64) -> f64 {
    2.0 * (vbi - v) / w_cm
}

/// Rectifier output for input `v` and a diode drop `drop` per conducting diode: half-wave passes the positive half
/// through one diode, the bridge passes |v| through two.
pub fn rectify(v: f64, full: bool, drop: f64) -> f64 {
    if full {
        (v.abs() - 2.0 * drop).max(0.0)
    } else {
        (v - drop).max(0.0)
    }
}

/// Two-input logic gate by name (`not` ignores `b`); `None` for an unknown name.
pub fn gate(name: &str, a: bool, b: bool) -> Option<bool> {
    Some(match name {
        "and" => a && b,
        "or" => a || b,
        "not" => !a,
        "nand" => !(a && b),
        "nor" => !(a || b),
        "xor" => a != b,
        _ => return None,
    })
}
