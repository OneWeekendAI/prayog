//! Pure simple-machine maths for `phys_lever`: moments about a pivot, the tilt of a beam, mechanical advantage of
//! a lever, a pulley system and a frictionless ramp. Newtons, metres, newton metres.

/// Moment (torque) of a force at a distance from the pivot: `F d`.
pub fn moment(force: f64, arm: f64) -> f64 {
    force * arm
}

/// Two moments balance when they agree to a relative tolerance.
pub fn is_balanced(ml: f64, mr: f64) -> bool {
    (ml - mr).abs() <= 1e-9 * ml.abs().max(mr.abs()).max(1.0)
}

/// Beam angle in degrees, counter-clockwise positive (right end up). A larger left moment sends the left end
/// down, which is `+max_deg`; a larger right moment gives `-max_deg`; balanced is 0.
pub fn beam_angle_deg(ml: f64, mr: f64, max_deg: f64) -> f64 {
    if is_balanced(ml, mr) {
        0.0
    } else if ml > mr {
        max_deg
    } else {
        -max_deg
    }
}

/// Mechanical advantage of a lever: effort arm over load arm.
pub fn lever_ma(effort_arm: f64, load_arm: f64) -> f64 {
    effort_arm / load_arm
}

/// Effort that balances a load on a pulley system with `n` supporting rope segments: `W / n`.
pub fn pulley_effort(load: f64, n: u32) -> f64 {
    load / f64::from(n)
}

/// Rope the effort side must pull to raise the load by `h`: `n h`.
pub fn pulley_rope(h: f64, n: u32) -> f64 {
    h * f64::from(n)
}

/// Mechanical advantage of a frictionless inclined plane: length over height.
pub fn ramp_ma(length: f64, height: f64) -> f64 {
    length / height
}
