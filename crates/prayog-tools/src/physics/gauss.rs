//! Gauss's law for `phys_gauss`: flux through a closed surface `Phi = q_enc / eps0` and the fields found from symmetry
//! (sphere around a point charge, cylinder around a line charge, pillbox on a sheet). Pure functions, SI units
//! (metres, coulombs, N/C, N m^2/C).
use std::f64::consts::PI;

/// Permittivity of free space, C^2/(N m^2).
pub const EPS0: f64 = 8.854_187_812_8e-12;

/// Gauss's law: net flux for the enclosed charge `q_enc` (C).
pub fn flux(q_enc: f64) -> f64 {
    q_enc / EPS0
}
/// Area of a sphere, `4 pi r^2`.
pub fn sphere_area(r: f64) -> f64 {
    4.0 * PI * r * r
}
/// Curved area of a cylinder, `2 pi r L`.
pub fn cylinder_area(r: f64, l: f64) -> f64 {
    2.0 * PI * r * l
}
/// Area the field crosses on a pillbox over a sheet: the two caps, `2 A`.
pub fn pillbox_area(a: f64) -> f64 {
    2.0 * a
}
/// `E = q / (4 pi eps0 r^2)` of a point charge.
pub fn e_point(q: f64, r: f64) -> f64 {
    q / (4.0 * PI * EPS0 * r * r)
}
/// `E = lambda / (2 pi eps0 r)` of an infinite line charge.
pub fn e_line(lambda: f64, r: f64) -> f64 {
    lambda / (2.0 * PI * EPS0 * r)
}
/// `E = sigma / (2 eps0)` of an infinite sheet.
pub fn e_sheet(sigma: f64) -> f64 {
    sigma / (2.0 * EPS0)
}
/// Charge inside a sphere of radius `r` for a point charge `q` displaced `offset` from the centre (0 if outside).
pub fn q_enc_point(q: f64, offset: f64, r: f64) -> f64 {
    if offset.abs() < r { q } else { 0.0 }
}
/// Charge inside a cylinder (radius `r`, length `l`) for a line charge `lambda` displaced `offset` from the axis.
pub fn q_enc_line(lambda: f64, l: f64, offset: f64, r: f64) -> f64 {
    if offset.abs() < r { lambda * l } else { 0.0 }
}
/// Charge inside a pillbox (cap area `a`, thickness `h`) whose middle is `offset` from the sheet.
pub fn q_enc_sheet(sigma: f64, a: f64, offset: f64, h: f64) -> f64 {
    if offset.abs() < h / 2.0 { sigma * a } else { 0.0 }
}
