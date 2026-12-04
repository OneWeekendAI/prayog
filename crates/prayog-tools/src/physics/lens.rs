//! Pure thin-lens and spherical-mirror maths for `phys_lens`. Lengths in any one unit (the tool uses cm).
//!
//! Cartesian sign convention: the optical axis is the x axis, the origin is the lens (or the mirror's vertex) and the
//! light travels along +x, so an object in front of the element has `u < 0`.
//! - Thin lens: `1/v - 1/u = 1/f`, `m = v/u`. `f > 0` converging, `f < 0` diverging. `v > 0` is a real image
//!   (beyond the lens), `v < 0` a virtual one (same side as the object).
//! - Mirror: `1/v + 1/u = 1/f_c`, `m = -v/u`, where `f_c` is the Cartesian focal length. A concave mirror has
//!   `f_c < 0` (its focus is in front, on the object's side). To keep the tool's sign rule the same for lens and mirror
//!   ("positive f = converging"), [`mirror_image`] takes `f` with `f > 0` concave, `f < 0` convex, and uses `f_c = -f`.
//!   `v < 0` is a real image (in front of the mirror), `v > 0` a virtual one (behind it).
//!
//! An object at the focal point gives an image at infinity: `v` and `m` come back as `f64::INFINITY`.

/// Image distance `v` and magnification `m` of a thin lens for object distance `u` (negative) and focal length `f`.
pub fn lens_image(u: f64, f: f64) -> (f64, f64) {
    let d = u + f;
    if d.abs() < 1e-12 {
        return (f64::INFINITY, f64::INFINITY);
    }
    let v = u * f / d;
    (v, v / u)
}

/// Image distance `v` and magnification `m` of a mirror for object distance `u` (negative) and focal length `f`
/// (`f > 0` concave, `f < 0` convex; see the module docs).
pub fn mirror_image(u: f64, f: f64) -> (f64, f64) {
    let fc = -f;
    let d = u - fc;
    if d.abs() < 1e-12 {
        return (f64::INFINITY, f64::INFINITY);
    }
    let v = u * fc / d;
    (v, -v / u)
}

/// Is the image real? A lens forms a real image at `v > 0`, a mirror at `v < 0`.
pub fn is_real(mirror: bool, v: f64) -> bool {
    if mirror {
        v < 0.0
    } else {
        v > 0.0
    }
}
