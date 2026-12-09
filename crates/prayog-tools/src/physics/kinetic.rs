//! Pure maths for `phys_kinetic`: kinetic theory of an ideal gas. Speeds from T and the molar mass, the pressure two ways
//! (`P = N k T / V` and `P = 1/3 rho v_rms^2`), the Maxwell speed density and a seeded draw of molecule velocities.
//! `m_molar` is the molar mass in g/mol (numerically the molecular mass in u), `t` the temperature in K.

/// Boltzmann constant, J/K (exact SI value).
pub const K_B: f64 = 1.380_649e-23;
/// Avogadro constant, 1/mol (exact SI value).
pub const N_A: f64 = 6.022_140_76e23;
/// Molar gas constant R = N_A k, J/(mol K).
pub const R: f64 = K_B * N_A;

/// Mass of one molecule in kg from the molar mass in g/mol: m = M / N_A.
pub fn molecule_mass(m_molar: f64) -> f64 {
    m_molar * 1e-3 / N_A
}
/// sqrt(3 k T / m) = sqrt(3 R T / M), m/s.
pub fn v_rms(t: f64, m_molar: f64) -> f64 {
    (3.0 * R * t / (m_molar * 1e-3)).sqrt()
}
/// Mean speed sqrt(8 k T / (pi m)), m/s.
pub fn v_avg(t: f64, m_molar: f64) -> f64 {
    (8.0 * R * t / (std::f64::consts::PI * m_molar * 1e-3)).sqrt()
}
/// Most probable speed sqrt(2 k T / m), m/s.
pub fn v_mp(t: f64, m_molar: f64) -> f64 {
    (2.0 * R * t / (m_molar * 1e-3)).sqrt()
}
/// Mean translational kinetic energy per molecule 3/2 k T, J.
pub fn mean_ke(t: f64) -> f64 {
    1.5 * K_B * t
}
/// P = N k T / V, Pa.
pub fn pressure_nkt(n_molecules: f64, t: f64, v: f64) -> f64 {
    n_molecules * K_B * t / v
}
/// P = 1/3 rho v_rms^2 with rho = N m / V, Pa.
pub fn pressure_rho(n_molecules: f64, m_molar: f64, t: f64, v: f64) -> f64 {
    let rho = n_molecules * molecule_mass(m_molar) / v;
    rho * v_rms(t, m_molar).powi(2) / 3.0
}
/// Maxwell speed density f(v) = 4 pi (m / 2 pi k T)^(3/2) v^2 exp(-m v^2 / 2 k T), per m/s.
pub fn pdf(v: f64, t: f64, m_molar: f64) -> f64 {
    let a = molecule_mass(m_molar) / (2.0 * K_B * t);
    4.0 * std::f64::consts::PI * (a / std::f64::consts::PI).powf(1.5) * v * v * (-a * v * v).exp()
}

/// splitmix64: a small deterministic generator.
pub struct Rng(pub u64);
impl Rng {
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// Uniform in (0, 1).
    pub fn unif(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    }
    /// Standard normal (Box-Muller).
    pub fn normal(&mut self) -> f64 {
        let (u1, u2) = (self.unif(), self.unif());
        (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()
    }
}

/// `count` velocities `[vx, vy, vz]` (m/s) from the Maxwell distribution: each component is normal with sigma = sqrt(k T / m). Seeded.
pub fn draw_velocities(count: usize, t: f64, m_molar: f64, seed: u64) -> Vec<[f64; 3]> {
    let sigma = (R * t / (m_molar * 1e-3)).sqrt();
    let mut r = Rng(seed);
    (0..count).map(|_| [sigma * r.normal(), sigma * r.normal(), sigma * r.normal()]).collect()
}
/// Speed of a velocity.
pub fn speed(v: &[f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}
/// Root-mean-square speed of a sample of velocities.
pub fn sample_rms(vs: &[[f64; 3]]) -> f64 {
    (vs.iter().map(|v| v.iter().map(|c| c * c).sum::<f64>()).sum::<f64>() / vs.len() as f64).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn close(a: f64, b: f64, rel: f64) {
        assert!((a - b).abs() <= rel * b.abs(), "{a} vs {b}");
    }
    #[test]
    fn speed_ratios_are_1_1128_1225() {
        let (p, a, r) = (v_mp(300.0, 4.0026), v_avg(300.0, 4.0026), v_rms(300.0, 4.0026));
        close(a / p, (4.0 / std::f64::consts::PI).sqrt(), 1e-12);
        close(r / p, 1.5f64.sqrt(), 1e-12);
        close(a / p, 1.128, 5e-4);
        close(r / p, 1.225, 5e-4);
    }
    #[test]
    fn rms_matches_kt_over_m_and_helium_value() {
        close(v_rms(300.0, 4.0026), (3.0 * K_B * 300.0 / molecule_mass(4.0026)).sqrt(), 1e-12);
        close(v_rms(300.0, 28.0134), 516.8, 2e-3);
        close(0.5 * molecule_mass(28.0) * v_rms(300.0, 28.0).powi(2), mean_ke(300.0), 1e-12);
    }
    #[test]
    fn pressure_two_ways_agree_and_ideal_gas() {
        let n = 0.04 * N_A;
        close(pressure_nkt(n, 300.0, 1e-3), pressure_rho(n, 4.0026, 300.0, 1e-3), 1e-12);
        close(pressure_nkt(n, 300.0, 1e-3), 0.04 * R * 300.0 / 1e-3, 1e-12);
    }
    #[test]
    fn pdf_integrates_to_one_and_peaks_at_vmp() {
        let (t, m) = (300.0, 28.0);
        let vm = v_mp(t, m);
        let k = 4000;
        let h = 6.0 * vm / k as f64;
        let area: f64 = (0..k).map(|i| pdf((i as f64 + 0.5) * h, t, m) * h).sum();
        close(area, 1.0, 1e-4);
        assert!(pdf(vm, t, m) > pdf(0.98 * vm, t, m) && pdf(vm, t, m) > pdf(1.02 * vm, t, m));
    }
    #[test]
    fn draw_is_deterministic_and_large_sample_matches() {
        assert_eq!(draw_velocities(5, 300.0, 4.0, 7), draw_velocities(5, 300.0, 4.0, 7));
        let vs = draw_velocities(20000, 300.0, 4.0026, 1);
        close(sample_rms(&vs), v_rms(300.0, 4.0026), 0.01);
    }
}
