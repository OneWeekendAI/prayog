//! Quantum pictures for `phys_quantum`: particle in a box, rectangular-barrier tunnelling, the free Gaussian wave packet
//! and hydrogen levels. Pure functions. Lengths are in nm, energies in eV, times in fs unless a name says SI.
use std::f64::consts::PI;

/// Planck constant, J s.
pub const H_SI: f64 = 6.626_070_15e-34;
/// Reduced Planck constant, J s.
pub const HBAR_SI: f64 = H_SI / (2.0 * PI);
/// Electron mass, kg.
pub const M_ELECTRON: f64 = 9.109_383_701_5e-31;
/// One electron-volt in joules.
pub const EV: f64 = 1.602_176_634e-19;
/// h c in eV nm.
pub const HC_EV_NM: f64 = 1_239.841_984;
/// Hydrogen ground-state binding energy used by the picture, eV.
pub const RYDBERG_EV: f64 = 13.6;

/// Energy of level `n` (1, 2, ...) of an infinite square well of width `l_nm` for a particle of mass `m` kg, in eV:
/// `E_n = n^2 h^2 / (8 m L^2)`.
pub fn box_energy_ev(n: u32, l_nm: f64, m: f64) -> f64 {
    let l = l_nm * 1e-9;
    let nn = n as f64;
    nn * nn * H_SI * H_SI / (8.0 * m * l * l) / EV
}

/// Normalised wavefunction `sqrt(2/L) sin(n pi x / L)` of level `n` at `x` (nm, 0 to L), in nm^-1/2.
pub fn box_psi(n: u32, l_nm: f64, x: f64) -> f64 {
    (2.0 / l_nm).sqrt() * (n as f64 * PI * x / l_nm).sin()
}

/// Probability density `|psi_n|^2`, nm^-1.
pub fn box_density(n: u32, l_nm: f64, x: f64) -> f64 {
    let p = box_psi(n, l_nm, x);
    p * p
}

/// Decay constant `kappa = sqrt(2 m (V0 - E)) / hbar` in nm^-1 for a gap `gap_ev = V0 - E` (eV) below the barrier top.
pub fn kappa_per_nm(gap_ev: f64, m: f64) -> f64 {
    (2.0 * m * gap_ev * EV).sqrt() / HBAR_SI * 1e-9
}

/// Wave number `k = sqrt(2 m E) / hbar` in nm^-1 for kinetic energy `e_ev`.
pub fn k_per_nm(e_ev: f64, m: f64) -> f64 {
    (2.0 * m * e_ev * EV).sqrt() / HBAR_SI * 1e-9
}

/// Exact transmission through a rectangular barrier of height `v0` (eV) and width `a_nm` for `0 < e < v0`:
/// `T = [1 + V0^2 sinh^2(kappa a) / (4 E (V0 - E))]^-1`.
pub fn barrier_transmission(e: f64, v0: f64, a_nm: f64, m: f64) -> f64 {
    let kap = kappa_per_nm(v0 - e, m);
    let s = (kap * a_nm).sinh();
    1.0 / (1.0 + v0 * v0 * s * s / (4.0 * e * (v0 - e)))
}

/// Thick-barrier estimate `T ~ 16 E (V0 - E) / V0^2 exp(-2 kappa a)`.
pub fn barrier_transmission_thick(e: f64, v0: f64, a_nm: f64, m: f64) -> f64 {
    let kap = kappa_per_nm(v0 - e, m);
    16.0 * e * (v0 - e) / (v0 * v0) * (-2.0 * kap * a_nm).exp()
}

type C = [f64; 2];
fn cmul(a: C, b: C) -> C {
    [a[0] * b[0] - a[1] * b[1], a[0] * b[1] + a[1] * b[0]]
}
fn cdiv(a: C, b: C) -> C {
    let d = b[0] * b[0] + b[1] * b[1];
    [(a[0] * b[0] + a[1] * b[1]) / d, (a[1] * b[0] - a[0] * b[1]) / d]
}
fn cadd(a: C, b: C) -> C {
    [a[0] + b[0], a[1] + b[1]]
}
fn csub(a: C, b: C) -> C {
    [a[0] - b[0], a[1] - b[1]]
}
fn cscale(a: C, k: f64) -> C {
    [a[0] * k, a[1] * k]
}

/// Amplitudes of the stationary barrier solution with unit incident wave. The barrier occupies `0 < x < a`.
/// Left: `ψ = e^{ikx} + r e^{-ikx}`. Inside: `ψ = c e^{κx} + d e^{-κx}`. Right: `ψ = t e^{ik(x - a)}`.
/// All lengths in nm; `k` and `kappa` in nm^-1.
#[derive(Debug, Clone, Copy)]
pub struct BarrierWave {
    pub k: f64,
    pub kappa: f64,
    pub a: f64,
    pub r: [f64; 2],
    pub c: [f64; 2],
    pub d: [f64; 2],
    pub t: [f64; 2],
}

/// Solve the matching conditions for the rectangular barrier (`0 < e < v0`).
pub fn barrier_wave(e: f64, v0: f64, a_nm: f64, m: f64) -> BarrierWave {
    let k = k_per_nm(e, m);
    let kap = kappa_per_nm(v0 - e, m);
    let ik: C = [0.0, k];
    let kc: C = [kap, 0.0];
    // t (the value of psi at x = a): 4 i k kappa / [(kappa + ik)^2 e^{-kappa a} - (kappa - ik)^2 e^{kappa a}]
    let p = cmul(cadd(kc, ik), cadd(kc, ik));
    let q = cmul(csub(kc, ik), csub(kc, ik));
    let den = csub(cscale(p, (-kap * a_nm).exp()), cscale(q, (kap * a_nm).exp()));
    let g = cdiv([0.0, 4.0 * k * kap], den);
    let one: C = [1.0, 0.0];
    let kr = cdiv(ik, kc);
    let c = cscale(cmul(g, cadd(one, kr)), 0.5 * (-kap * a_nm).exp());
    let dd = cscale(cmul(g, csub(one, kr)), 0.5 * (kap * a_nm).exp());
    let r = csub(cadd(c, dd), one);
    BarrierWave { k, kappa: kap, a: a_nm, r, c, d: dd, t: g }
}

impl BarrierWave {
    /// Transmission probability `|t|^2`.
    pub fn transmission(&self) -> f64 {
        self.t[0] * self.t[0] + self.t[1] * self.t[1]
    }
    /// Reflection probability `|r|^2`.
    pub fn reflection(&self) -> f64 {
        self.r[0] * self.r[0] + self.r[1] * self.r[1]
    }
    /// Complex `psi(x)` of the stationary solution.
    pub fn psi(&self, x: f64) -> [f64; 2] {
        if x < 0.0 {
            let (c, s) = ((self.k * x).cos(), (self.k * x).sin());
            let inc: C = [c, s];
            let refl = cmul(self.r, [c, -s]);
            cadd(inc, refl)
        } else if x <= self.a {
            cadd(cscale(self.c, (self.kappa * x).exp()), cscale(self.d, (-self.kappa * x).exp()))
        } else {
            let ph = self.k * (x - self.a);
            cmul(self.t, [ph.cos(), ph.sin()])
        }
    }
}

/// Width of a free Gaussian packet (standard deviation of |psi|^2, in nm) at time `t_fs` for mass `m`:
/// `sigma(t) = sigma0 sqrt(1 + (hbar t / (2 m sigma0^2))^2)`.
pub fn packet_sigma(sigma0_nm: f64, t_fs: f64, m: f64) -> f64 {
    sigma0_nm * (1.0 + packet_tau(sigma0_nm, t_fs, m).powi(2)).sqrt()
}

/// Dimensionless time `hbar t / (2 m sigma0^2)`.
pub fn packet_tau(sigma0_nm: f64, t_fs: f64, m: f64) -> f64 {
    let s = sigma0_nm * 1e-9;
    HBAR_SI * t_fs * 1e-15 / (2.0 * m * s * s)
}

/// Spreading time `2 m sigma0^2 / hbar` in fs (when sigma has grown by sqrt 2).
pub fn packet_time_scale_fs(sigma0_nm: f64, m: f64) -> f64 {
    let s = sigma0_nm * 1e-9;
    2.0 * m * s * s / HBAR_SI * 1e15
}

/// Probability density (nm^-1) of the free packet at `x` (nm) at time `t_fs`: a Gaussian of width `sigma(t)`
/// centred at `x0 + v t` (v in nm/fs).
pub fn packet_density(x: f64, x0: f64, v_nm_fs: f64, sigma0_nm: f64, t_fs: f64, m: f64) -> f64 {
    let s = packet_sigma(sigma0_nm, t_fs, m);
    let u = x - x0 - v_nm_fs * t_fs;
    (-u * u / (2.0 * s * s)).exp() / ((2.0 * PI).sqrt() * s)
}

/// Hydrogen level energy in eV, `-13.6 / n^2`.
pub fn hydrogen_energy(n: u32) -> f64 {
    -RYDBERG_EV / (n as f64 * n as f64)
}

/// Photon energy (eV, positive) of the transition between two levels.
pub fn hydrogen_photon_ev(n_from: u32, n_to: u32) -> f64 {
    (hydrogen_energy(n_from) - hydrogen_energy(n_to)).abs()
}

/// Photon wavelength in nm for an energy in eV.
pub fn photon_wavelength_nm(e_ev: f64) -> f64 {
    HC_EV_NM / e_ev
}

/// Approximate display colour (hex) of a visible wavelength; outside 380 to 750 nm a dim grey-violet / grey-red.
pub fn wavelength_color(nm: f64) -> String {
    let (r, g, b) = if nm < 380.0 {
        (0.6, 0.45, 0.9)
    } else if nm < 440.0 {
        ((440.0 - nm) / 60.0, 0.0, 1.0)
    } else if nm < 490.0 {
        (0.0, (nm - 440.0) / 50.0, 1.0)
    } else if nm < 510.0 {
        (0.0, 1.0, (510.0 - nm) / 20.0)
    } else if nm < 580.0 {
        ((nm - 510.0) / 70.0, 1.0, 0.0)
    } else if nm < 645.0 {
        (1.0, (645.0 - nm) / 65.0, 0.0)
    } else if nm <= 750.0 {
        (1.0, 0.0, 0.0)
    } else {
        (0.8, 0.5, 0.5)
    };
    let f = |v: f64| (255.0 * (0.25 + 0.75 * v)).round().clamp(0.0, 255.0) as u8;
    format!("#{:02x}{:02x}{:02x}", f(r), f(g), f(b))
}
