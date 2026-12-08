//! LC and LCR oscillations for `phys_lc`: the charge `q(t)` on the capacitor, the current `i = dq/dt`, the
//! regime of a damped circuit and the energy split `U_C = q^2/2C`, `U_L = L i^2/2`. The capacitor starts with
//! charge `q0` and no current (`i(0) = 0`). Pure functions, SI units (henries, farads, ohms, coulombs, amperes, seconds, joules).

/// Natural angular frequency `w0 = 1/sqrt(LC)`.
pub fn omega0(l: f64, c: f64) -> f64 {
    1.0 / (l * c).sqrt()
}
/// Damping rate `alpha = R / 2L`.
pub fn alpha(l: f64, r: f64) -> f64 {
    r / (2.0 * l)
}
/// Critical resistance `Rc = 2 sqrt(L/C)`.
pub fn r_crit(l: f64, c: f64) -> f64 {
    2.0 * (l / c).sqrt()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Regime {
    Under,
    Critical,
    Over,
}
impl Regime {
    pub fn name(self) -> &'static str {
        match self {
            Regime::Under => "underdamped",
            Regime::Critical => "critically damped",
            Regime::Over => "overdamped",
        }
    }
}
/// Regime from R against `2 sqrt(L/C)` (equal within 1e-9 relative counts as critical).
pub fn regime(l: f64, c: f64, r: f64) -> Regime {
    let rc = r_crit(l, c);
    if (r - rc).abs() <= 1e-9 * rc {
        Regime::Critical
    } else if r < rc {
        Regime::Under
    } else {
        Regime::Over
    }
}
/// Damped angular frequency `w_d = sqrt(w0^2 - alpha^2)` (underdamped; 0 otherwise).
pub fn omega_d(l: f64, c: f64, r: f64) -> f64 {
    let (w0, a) = (omega0(l, c), alpha(l, r));
    (w0 * w0 - a * a).max(0.0).sqrt()
}

/// Charge `q(t)`. `r = 0` is the undamped `q0 cos(w0 t)`. Damped cases use the exact solution with `i(0) = 0`:
/// under `q0 e^(-a t)(cos wd t + (a/wd) sin wd t)`, critical `q0 (1 + a t) e^(-a t)`,
/// over `q0 e^(-a t)(cosh b t + (a/b) sinh b t)` with `b = sqrt(a^2 - w0^2)`.
pub fn charge(l: f64, c: f64, r: f64, q0: f64, t: f64) -> f64 {
    let (w0, a) = (omega0(l, c), alpha(l, r));
    if r == 0.0 {
        return q0 * (w0 * t).cos();
    }
    match regime(l, c, r) {
        Regime::Under => {
            let wd = omega_d(l, c, r);
            q0 * (-a * t).exp() * ((wd * t).cos() + a / wd * (wd * t).sin())
        }
        Regime::Critical => q0 * (1.0 + a * t) * (-a * t).exp(),
        Regime::Over => {
            let b = (a * a - w0 * w0).sqrt();
            q0 * (-a * t).exp() * ((b * t).cosh() + a / b * (b * t).sinh())
        }
    }
}
/// Current `i(t) = dq/dt`.
pub fn current(l: f64, c: f64, r: f64, q0: f64, t: f64) -> f64 {
    let (w0, a) = (omega0(l, c), alpha(l, r));
    if r == 0.0 {
        return -q0 * w0 * (w0 * t).sin();
    }
    match regime(l, c, r) {
        Regime::Under => -q0 * w0 * w0 / omega_d(l, c, r) * (-a * t).exp() * (omega_d(l, c, r) * t).sin(),
        Regime::Critical => -q0 * a * a * t * (-a * t).exp(),
        Regime::Over => {
            let b = (a * a - w0 * w0).sqrt();
            -q0 * w0 * w0 / b * (-a * t).exp() * (b * t).sinh()
        }
    }
}
/// Capacitor energy `q^2 / 2C`.
pub fn u_c(c: f64, q: f64) -> f64 {
    q * q / (2.0 * c)
}
/// Inductor energy `L i^2 / 2`.
pub fn u_l(l: f64, i: f64) -> f64 {
    0.5 * l * i * i
}
