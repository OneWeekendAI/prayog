//! Pure maths for `phys_particles`: the phase of matter from the temperature, the thermal speed scale
//! (`v ~ sqrt(T)` in kelvin, so the kinetic energy is proportional to T), elastic wall reflection as a
//! triangle-wave fold, a seeded random generator (the same seed always gives the same motion), the lattice
//! of sites and the cold-to-hot colour ramp. No scene access.

/// Zero of the Celsius scale in kelvin.
pub const KELVIN_0C: f64 = 273.15;
/// Reference temperature (20 C, in kelvin) at which the thermal speed factor is 1.
pub const T_REF_K: f64 = 293.15;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Solid,
    Liquid,
    Gas,
}

impl Phase {
    pub fn name(self) -> &'static str {
        match self {
            Phase::Solid => "solid",
            Phase::Liquid => "liquid",
            Phase::Gas => "gas",
        }
    }
    pub fn parse(s: &str) -> Option<Phase> {
        match s {
            "solid" => Some(Phase::Solid),
            "liquid" => Some(Phase::Liquid),
            "gas" => Some(Phase::Gas),
            _ => None,
        }
    }
    /// A typical temperature (C) shown when only a state is given.
    pub fn typical_c(self) -> f64 {
        match self {
            Phase::Solid => -20.0,
            Phase::Liquid => 25.0,
            Phase::Gas => 120.0,
        }
    }
}

/// Phase of water-like matter at 1 atm: solid up to 0 C, liquid below 100 C, gas from 100 C.
pub fn phase_from_temperature(t_c: f64) -> Phase {
    if t_c <= 0.0 {
        Phase::Solid
    } else if t_c < 100.0 {
        Phase::Liquid
    } else {
        Phase::Gas
    }
}

/// Thermal speed relative to the speed at 20 C: `sqrt(T / T_ref)` with T in kelvin.
pub fn speed_factor(t_c: f64) -> f64 {
    ((t_c + KELVIN_0C) / T_REF_K).sqrt()
}

/// Elastic reflection off walls at `lo` and `hi`: the position of a particle that would be at `u` on an
/// unbounded line, folded back into `[lo, hi]` (a triangle wave). Always inside the interval.
pub fn fold(u: f64, lo: f64, hi: f64) -> f64 {
    let l = hi - lo;
    if l <= 0.0 {
        return lo;
    }
    let w = (u - lo).rem_euclid(2.0 * l);
    lo + l - (w - l).abs()
}

/// SplitMix64: tiny, fast and identical on every platform.
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed)
    }
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// Uniform in `[0, 1)`.
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
    /// Standard normal (Box-Muller).
    pub fn gauss(&mut self) -> f64 {
        let u1 = self.unit().max(1e-12);
        let u2 = self.unit();
        (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()
    }
}

/// Grid of lattice sites for `n` particles in a `w` by `h` box: `(cols, rows)` with the aspect of the box.
pub fn grid(n: usize, w: f64, h: f64) -> (usize, usize) {
    let cols = ((n as f64 * w / h).sqrt().ceil() as usize).clamp(1, n.max(1));
    (cols, n.div_ceil(cols))
}

/// Blue (cold) to red (hot) colour `#rrggbb` for `t` between `lo` and `hi`.
pub fn temp_colour(t: f64, lo: f64, hi: f64) -> String {
    let f = if hi > lo { ((t - lo) / (hi - lo)).clamp(0.0, 1.0) } else { 0.5 };
    // blue (#4f9dff) -> pale (#e8e8e8) -> red (#ff4d3a)
    let (a, b, g) = if f < 0.5 { ([0x4f, 0x9d, 0xff], [0xe8, 0xe8, 0xe8], f * 2.0) } else { ([0xe8, 0xe8, 0xe8], [0xff, 0x4d, 0x3a], (f - 0.5) * 2.0) };
    let c = |i: usize| (a[i] as f64 + (b[i] as f64 - a[i] as f64) * g).round() as u8;
    format!("#{:02x}{:02x}{:02x}", c(0), c(1), c(2))
}
