//! Pure maths for `phys_bfield`: a charge in uniform B (out of / into the screen, along z) with an optional uniform
//! E, integrated with the Phase 1 custom-system solver (`solver::solve_custom`, force `F = q (E + v x B)`), plus the
//! closed forms it is checked against. SI units; the transverse plane is the screen, `v_par` runs along B.
use super::solver::{solve_custom, BodySpec, ForceSpec};

pub const PROTON_Q: f64 = 1.602_176_634e-19;
pub const PROTON_M: f64 = 1.672_621_923_69e-27;

#[derive(Clone, Copy, Debug)]
pub struct Params {
    pub q: f64,
    pub m: f64,
    /// Speed in the screen plane, m/s.
    pub v0: f64,
    /// Direction of the starting velocity in the screen plane, degrees from +x.
    pub angle_deg: f64,
    /// Signed B along z (out of the screen > 0), tesla.
    pub bz: f64,
    pub e: [f64; 2],
    /// Velocity component along B, m/s.
    pub v_par: f64,
}

/// Rows `(t, [x, y])` in metres from the origin, plus the solver rows' full state.
pub struct Sim {
    pub t: Vec<f64>,
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub vx: Vec<f64>,
    pub vy: Vec<f64>,
}

/// Gyroradius `m v / (|q| B)` for the speed `v` perpendicular to B.
pub fn radius(q: f64, m: f64, v: f64, b: f64) -> f64 {
    m * v / (q.abs() * b.abs())
}

/// Cyclotron period `2 pi m / (|q| B)`.
pub fn period(q: f64, m: f64, b: f64) -> f64 {
    std::f64::consts::TAU * m / (q.abs() * b.abs())
}

/// E x B drift velocity `(Ey / Bz, -Ex / Bz)`.
pub fn drift(e: [f64; 2], bz: f64) -> [f64; 2] {
    [e[1] / bz, -e[0] / bz]
}

/// Integrate for `sim_time` seconds with `steps` RK4 steps through the Phase 1 solver.
pub fn simulate(p: &Params, sim_time: f64, steps: usize) -> Result<Sim, String> {
    let (s, c) = p.angle_deg.to_radians().sin_cos();
    let body = BodySpec { id: "p".into(), mass: p.m, pos: [0.0, 0.0], vel: [p.v0 * c, p.v0 * s] };
    let force = ForceSpec { body: "p".into(), fx: "q*(Ex+vy*B)".into(), fy: "q*(Ey-vx*B)".into() };
    let params = vec![("q".to_string(), p.q), ("B".to_string(), p.bz), ("Ex".to_string(), p.e[0]), ("Ey".to_string(), p.e[1])];
    let sol = solve_custom(&[body], &[force], &params, None, sim_time, sim_time / steps as f64)?;
    let col = |k: usize| sol.rows.iter().map(|r| r.1[k]).collect::<Vec<f64>>();
    Ok(Sim { t: sol.rows.iter().map(|r| r.0).collect(), x: col(0), y: col(1), vx: col(2), vy: col(3) })
}

/// Radius measured from a trace of the full circle: the mean of the half-ranges in x and y. Valid for a circle
/// (no E drift) that has covered at least one revolution.
pub fn measure_radius(sim: &Sim) -> f64 {
    let range = |v: &[f64]| v.iter().cloned().fold(f64::MIN, f64::max) - v.iter().cloned().fold(f64::MAX, f64::min);
    (range(&sim.x) + range(&sim.y)) / 4.0
}

/// Period measured as the time between the first two upward crossings of the mid-line of x(t) (needs about two
/// revolutions in the trace). `None` when fewer than two crossings are found.
pub fn measure_period(sim: &Sim) -> Option<f64> {
    let (lo, hi) = (sim.x.iter().cloned().fold(f64::MAX, f64::min), sim.x.iter().cloned().fold(f64::MIN, f64::max));
    let mid = 0.5 * (lo + hi);
    let tr: Vec<(f64, f64)> = sim.t.iter().zip(&sim.x).map(|(t, x)| (*t, x - mid)).collect();
    let z = super::upward_zero_crossings(&tr);
    if z.len() >= 2 {
        Some(z[1] - z[0])
    } else {
        None
    }
}
