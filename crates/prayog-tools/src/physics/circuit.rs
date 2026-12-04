//! Pure DC-circuit maths for `phys_circuit`: series and parallel resistance, Ohm's law, branch currents and
//! the junction sums (Kirchhoff's current law). Volts, ohms, amperes and watts.

/// Equivalent resistance of resistors in series: the sum.
pub fn series_r(rs: &[f64]) -> f64 {
    rs.iter().sum()
}

/// Equivalent resistance of resistors in parallel: `1 / R = sum 1 / Ri`.
pub fn parallel_r(rs: &[f64]) -> f64 {
    1.0 / rs.iter().map(|r| 1.0 / r).sum::<f64>()
}

/// The solved circuit.
#[derive(Debug, Clone, PartialEq)]
pub struct Solution {
    /// Equivalent resistance seen by the battery (ohm).
    pub r_total: f64,
    /// Current out of the battery (A); 0 when the switch is open.
    pub i_total: f64,
    /// Current through each resistor (A), in the order given.
    pub branch: Vec<f64>,
    /// Power in each resistor, `I^2 R` (W).
    pub power: Vec<f64>,
}

/// Solve a battery of `v` volts driving `rs` ohm resistors in series (`parallel == false`) or in parallel.
/// With `closed == false` no current flows. Errors for a non-positive or non-finite value.
pub fn solve(v: f64, rs: &[f64], parallel: bool, closed: bool) -> Result<Solution, String> {
    if !v.is_finite() || v <= 0.0 {
        return Err("v must be a positive number of volts".into());
    }
    if rs.is_empty() || rs.iter().any(|r| !r.is_finite() || *r <= 0.0) {
        return Err("every resistance must be a positive number of ohms".into());
    }
    let r_total = if parallel { parallel_r(rs) } else { series_r(rs) };
    let i_total = if closed { v / r_total } else { 0.0 };
    let branch: Vec<f64> = if !closed {
        vec![0.0; rs.len()]
    } else if parallel {
        rs.iter().map(|r| v / r).collect()
    } else {
        vec![i_total; rs.len()]
    };
    let power = branch.iter().zip(rs).map(|(i, r)| i * i * r).collect();
    Ok(Solution { r_total, i_total, branch, power })
}
