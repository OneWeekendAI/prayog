//! Pure maths for `phys_fluid`: hydrostatic pressure `P = rho g h` and Archimedes' principle for a block
//! (a floating block displaces its own weight of fluid, a sinking one its full volume). No scene access.

/// Gravity used by the fluid tool (m/s^2).
pub const G_FLUID: f64 = 9.8;
/// Standard atmosphere in kilopascal.
pub const ATM_KPA: f64 = 101.325;

/// Gauge pressure `rho g h` in pascal at depth `h` (m) in a fluid of density `rho` (kg/m^3).
pub fn pressure_pa(rho: f64, g: f64, h: f64) -> f64 {
    rho * g * h
}

/// Result of putting a block of density `rho_obj` and volume `vol` in a fluid of density `rho_f`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Buoyancy {
    /// Weight `rho_obj V g` in newton.
    pub weight_n: f64,
    /// Buoyant force `rho_f g V_sub` in newton.
    pub buoyant_n: f64,
    /// Submerged fraction of the volume at rest (`rho_obj / rho_f` for a floater, 1 for a sinker).
    pub fraction: f64,
    /// Submerged volume in m^3.
    pub v_sub: f64,
    /// True when the block rests partly (or just fully) above the bottom, i.e. `rho_obj <= rho_f`.
    pub floats: bool,
}

pub fn buoyancy(rho_f: f64, rho_obj: f64, vol: f64, g: f64) -> Buoyancy {
    let floats = rho_obj <= rho_f;
    let fraction = if floats { rho_obj / rho_f } else { 1.0 };
    let v_sub = fraction * vol;
    Buoyancy { weight_n: rho_obj * vol * g, buoyant_n: rho_f * g * v_sub, fraction, v_sub, floats }
}

/// Rise of the water level (m) when `v_sub` m^3 is displaced in a tank of cross-section `area` m^2.
pub fn level_rise(v_sub: f64, area: f64) -> f64 {
    v_sub / area
}
