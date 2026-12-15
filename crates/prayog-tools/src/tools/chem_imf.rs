//! Chemistry toolset: `chem_imf`. Four modes: `london` (instantaneous and induced dipoles, boiling points of the noble gases or
//! the alkanes against their electrons), `dipole` (permanent dipole-dipole alignment of HCl, butane against propanone),
//! `hbond` (hydrogen bonds of water, HF or NH3 with the group 14 to 17 hydride boiling points) and `compare` (the strength
//! ladder in kJ/mol). The data lives in `crate::chemistry::bonding`.
use super::chem_card::*;
use super::chem_molecule::{cpk, draw2, Pen};
use super::chem_plot::*;
use super::physics_gauss::fin;
use crate::chemistry::bonding as bd;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::session::Session;
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use std::f64::consts::TAU;

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("chem_imf", "chemistry", 2, "Intermolecular forces, `mode` london | dipole | hbond | compare. `london` (default): two atoms with their electron clouds, the instantaneous dipole (cloud shifted, δ+ and δ−) in the first and the induced dipole in the second with the attraction between them, and a chart of boiling point against the number of electrons for `series` noble (He to Rn, default) or alkanes (CH4 to C8H18): more electrons, stronger London forces, higher boiling point. `dipole`: permanent dipoles of HCl lined up with δ+ near δ−, and a bar chart of butane (-0.5 °C) against propanone (56 °C), both of molar mass 58, so the dipole-dipole attraction shows. `hbond`: `molecule` water (default), HF or NH3: X-H ... Y with the dashed hydrogen bond to a lone pair, 180°rees along the bond, delta charges, and the boiling points of the group 14 to 17 hydrides against period with the H2O, HF and NH3 anomaly (the dashed line is what the trend would predict for the chosen molecule's group, water about -90 °C against the true 100 °C). `compare`: the strength ladder from London (0.05 to 40 kJ/mol), dipole-dipole (5 to 25), hydrogen bond (10 to 40), ion-dipole (40 to 600), with covalent bonds and the ionic lattice for comparison, on a log scale. 2.5D card look and `style: \"flat\"`. Returns the boiling-point data, the anomaly and the ladder as `data`.", ImfArgs, r#"{"id":"imf","mode":"hbond","molecule":"water"}"#, chem_imf)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImfArgs {
    /// Id prefix (default `imf`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `london` (default), `dipole`, `hbond` or `compare`.
    pub mode: Option<String>,
    /// london: `noble` (default) or `alkanes`.
    pub series: Option<String>,
    /// hbond: `water` (default), `HF` or `NH3`.
    pub molecule: Option<String>,
    /// Drawing area `[x_min, y_min, x_max, y_max]` in world metres (default: inset in the world).
    pub rect: Option<[f64; 4]>,
    /// Drawing area `[width, height]` in metres, centred in the world (instead of `rect`).
    pub size: Option<[f64; 2]>,
    /// Look: `2.5d` (default; inherits the world's `style`) or `flat`.
    pub style: Option<String>,
    /// Fade every object this tool created out over 0.45 s after the hold (default false).
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline).
    pub start: Option<f64>,
    /// Seconds the finished picture stays after it appears (default 5).
    pub hold: Option<f64>,
}

const CLOUD: &str = "#4dd0e1";

fn delta(p: &mut Pen, plus: bool, x: f64, y: f64) -> Result<()> {
    p.math(if plus { "\\delta^{+}" } else { "\\delta^{-}" }, x, y, 24.0, if plus { "#ffd166" } else { "#4dd0e1" }, "center").map(|_| ())
}

fn ellipse(p: &mut Pen, cx: f64, cy: f64, rx: f64, ry: f64, fill: &str, op: f64) -> Result<()> {
    let pts: Vec<(f64, f64)> = (0..40).map(|i| (cx + rx * (i as f64 * TAU / 40.0).cos(), cy + ry * (i as f64 * TAU / 40.0).sin())).collect();
    p.poly(&pts, fill, op, fill, 2.0)
}

fn dashed(p: &mut Pen, pts: &[(f64, f64)], col: &str) -> Result<()> {
    let n = p.nm("l");
    let t = p.t;
    line(&mut *p.c, &mut *p.d, &p.cd, &n, pts, col, 3.0, true, t)
}

/// A filled rectangle in card px.
fn bar(p: &mut Pen, x0: f64, y0: f64, x1: f64, y1: f64, col: &str) -> Result<()> {
    p.poly(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)], col, 0.85, col, 1.5)
}

/// A Plot with axes drawn.
#[allow(clippy::too_many_arguments)]
fn draw_axes(p: &mut Pen, pl: &Plot, xlab: &str, ylab: &str, xt: &[(f64, String)], yt: &[(f64, String)]) -> Result<()> {
    let t = p.t;
    axes(&mut *p.c, &mut *p.d, &p.cd, "ax", pl, xlab, ylab, xt, yt, t)
}

type SeriesSpec<'a> = (Vec<(&'a str, u32, f64)>, &'a str, f64, f64, f64);

#[allow(clippy::needless_late_init)]
fn chem_imf(s: &mut Session, a: ImfArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "imf".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let hold = fin(a.hold.unwrap_or(5.0), "hold")?;
    if hold <= 0.0 {
        return Err(ToolError("hold must be positive".into()));
    }
    let mode = a.mode.clone().unwrap_or_else(|| "london".into()).to_lowercase();
    if !["london", "dipole", "hbond", "compare"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (`london`, `dipole`, `hbond` or `compare`)")));
    }
    if a.series.is_some() && mode != "london" {
        return Err(ToolError("series is for mode `london` only".into()));
    }
    if a.molecule.is_some() && mode != "hbond" {
        return Err(ToolError("molecule is for mode `hbond` only".into()));
    }
    let cm = Common { wid: &wid, hold, rect: a.rect, size: a.size, style: &a.style, start: a.start };
    let fade = a.fade_out.unwrap_or(false);
    let mut data = json!({"mode": mode});
    let created;
    let summary;
    match mode.as_str() {
        "london" => {
            let sr = a.series.clone().unwrap_or_else(|| "noble".into()).to_lowercase();
            let (pts, title, xmax, ylo, yhi): SeriesSpec = match sr.as_str() {
                "noble" => (bd::NOBLE.to_vec(), "noble gases", 90.0, -350.0, 0.0),
                "alkanes" => (bd::ALKANES.to_vec(), "alkanes", 70.0, -230.0, 150.0),
                _ => return Err(ToolError(format!("unknown series `{sr}` (`noble` or `alkanes`)"))),
            };
            let rising = pts.windows(2).all(|w| w[1].2 > w[0].2 && w[1].1 > w[0].1);
            data["series"] = json!(sr);
            data["points"] = json!(pts.iter().map(|p| json!({"species": p.0, "electrons": p.1, "boiling_point_c": p.2})).collect::<Vec<_>>());
            data["boiling_point_rises_with_electrons"] = json!(rising);
            data["instantaneous_dipole"] = json!(true);
            let lines: Vec<(String, &str)> = vec![
                ("London (dispersion) forces".into(), TXT),
                ("electrons move: a short-lived dipole".into(), C_UP),
                ("it induces a dipole in the neighbour".into(), C_DOWN),
                ("the two dipoles attract".into(), GREEN),
                ("more electrons: bigger, more polarisable cloud".into(), C_DIM),
                (format!("{} to {}: {} to {} °C", pts[0].0, pts[pts.len() - 1].0, num(pts[0].2, 0), num(pts[pts.len() - 1].2, 0)), C_DOWN),
            ];
            created = draw2(s, 0.30, &cm, &id, &wid, &format!("London forces: boiling points of the {title}"), &lines, fade, &mut data, |c, d, l, t, look| {
                let mut p = Pen { c, d, cd: *l, t, k: 0, look };
                let (w, h) = (l.w(), l.h());
                let yc = h - 175.0;
                let (xa, xb) = (w * 0.30, w * 0.66);
                // atom A: instantaneous dipole (cloud shifted left); atom B: induced (cloud shifted toward A)
                for (x, name) in [(xa, "instantaneous dipole"), (xb, "induced dipole")] {
                    ellipse(&mut p, x - 16.0, yc, 56.0, 50.0, CLOUD, 0.22)?;
                    p.dot(x, yc, 7.0, "#ef5350")?;
                    delta(&mut p, false, x - 52.0, yc + 70.0)?;
                    delta(&mut p, true, x + 44.0, yc + 70.0)?;
                    p.txt(name, x, yc - 82.0, 20.0, "#e8eaed", "center")?;
                }
                p.arrow((xa + 60.0, yc), (xb - 78.0, yc), "#66bb6a")?;
                p.txt("attraction", (xa + xb) / 2.0 - 8.0, yc + 28.0, 20.0, "#66bb6a", "center")?;
                let pl = Plot { x0: 96.0, y0: 96.0, x1: w - 50.0, y1: h - 360.0, xr: (0.0, xmax), yr: (ylo, yhi) };
                let xt = ticks(xmax, 5.0).0;
                let yt = ticks_range(ylo, yhi, 5.0);
                draw_axes(&mut p, &pl, "number of electrons", "boiling point (°C)", &xt, &yt)?;
                let q: Vec<(f64, f64)> = pts.iter().map(|r| pl.px(r.1 as f64, r.2)).collect();
                p.line(&q, "#ffd166", 3.0)?;
                for (i, (r, (x, y))) in pts.iter().zip(&q).enumerate() {
                    p.circle(*x, *y, 8.0, "#4dd0e1", 1.0, "#ffffff", 2.0)?;
                    let _ = i;
                    p.txt(r.0, *x + 14.0, *y - 20.0, 20.0, "#e8eaed", "left")?;
                }
                Ok(())
            })?;
            summary = format!("London forces `{id}`: {title} boiling points rise with electrons");
        }
        "dipole" => {
            let (b, pr) = (bd::SAME_MASS[0], bd::SAME_MASS[1]);
            data["molecule"] = json!("HCl");
            data["dipole_moment_hcl_d"] = json!(1.08);
            data["same_molar_mass"] = json!(58);
            data["comparison"] = json!([{"name": b.0, "formula": b.1, "boiling_point_c": b.2, "dipole_d": b.3}, {"name": pr.0, "formula": pr.1, "boiling_point_c": pr.2, "dipole_d": pr.3}]);
            data["boiling_point_difference_k"] = json!(pr.2 - b.2);
            let lines: Vec<(String, &str)> = vec![
                ("permanent dipole-dipole forces".into(), TXT),
                ("polar bond: H is δ+, Cl is δ−".into(), C_UP),
                ("molecules line up δ+ to δ−".into(), C_DOWN),
                ("HCl dipole moment 1.08 D".into(), C_DIM),
                (format!("butane ({} D): {} °C", b.3, num(b.2, 1)), C_DOWN),
                (format!("propanone ({} D): {} °C", pr.3, num(pr.2, 0)), GREEN),
                (format!("same M = 58: the dipole adds {} K", num(pr.2 - b.2, 0)), GREEN),
                ("typical 5 to 25 kJ/mol".into(), C_DIM),
            ];
            created = draw2(s, 0.30, &cm, &id, &wid, "Permanent dipole-dipole forces", &lines, fade, &mut data, |c, d, l, t, look| {
                let mut p = Pen { c, d, cd: *l, t, k: 0, look };
                let (w, h) = (l.w(), l.h());
                // two rows of three HCl molecules, all pointing the same way
                let mut cl_pos: Vec<(f64, f64)> = vec![];
                let mut h_pos: Vec<(f64, f64)> = vec![];
                for (ri, yc) in [h - 160.0, h - 260.0].into_iter().enumerate() {
                    for k in 0..3 {
                        let x0 = w * 0.12 + k as f64 * (w * 0.27) + ri as f64 * 0.0;
                        let (xh, xcl) = (x0, x0 + 52.0);
                        p.ball(xh, yc, 17.0, "H")?;
                        p.ball(xcl, yc, 28.0, "Cl")?;
                        delta(&mut p, true, xh, yc + 46.0)?;
                        delta(&mut p, false, xcl + 6.0, yc + 50.0)?;
                        h_pos.push((xh, yc));
                        cl_pos.push((xcl, yc));
                    }
                }
                // dashed attraction: Cl(δ−) of one to H(δ+) of the next
                for r in 0..2 {
                    for k in 0..2 {
                        let (c1, h2) = (cl_pos[r * 3 + k], h_pos[r * 3 + k + 1]);
                        dashed(&mut p, &[(c1.0 + 32.0, c1.1), (h2.0 - 20.0, h2.1)], "#66bb6a")?;
                    }
                }
                p.txt("δ+ attracts δ− of the next molecule", w / 2.0, h - 330.0, 20.0, "#66bb6a", "center")?;
                // butane against propanone
                let pl = Plot { x0: 110.0, y0: 90.0, x1: w * 0.75, y1: h - 380.0, xr: (0.0, 2.0), yr: (-10.0, 70.0) };
                draw_axes(&mut p, &pl, "", "boiling point (°C)", &[], &ticks_range(-10.0, 70.0, 4.0))?;
                let base = pl.px(0.0, 0.0).1;
                for (i, (nm, _, bp, mu)) in [b, pr].iter().enumerate() {
                    let xc = pl.px(0.5 + i as f64, 0.0).0;
                    let top = pl.px(0.0, *bp).1;
                    bar(&mut p, xc - 46.0, base.min(top), xc + 46.0, base.max(top).max(base + 2.0), if i == 0 { "#4dd0e1" } else { "#ffd166" })?;
                    p.txt(&format!("{} °C", num(*bp, 1)), xc, top.max(base) + 24.0, 20.0, "#e8eaed", "center")?;
                    p.txt(nm, xc, pl.y0 - 22.0, 20.0, "#e8eaed", "center")?;
                    p.txt(&format!("{mu} D"), xc, pl.y0 - 48.0, 20.0, C_DIM, "center")?;
                }
                p.txt("same molar mass 58 g/mol", pl.x1 + 6.0, pl.y1 - 30.0, 20.0, C_DOWN, "right")?;
                Ok(())
            })?;
            summary = format!("Dipole-dipole `{id}`: HCl aligned; propanone {} °C against butane {} °C", num(pr.2, 0), num(b.2, 1));
        }
        "hbond" => {
            let nm = a.molecule.clone().unwrap_or_else(|| "water".into());
            // (name, tex, donor symbol, other H on the donor, lone pairs of the acceptor, hydride group, hydride index)
            let (_name, tex, x_sym, n_h, n_lp, group, label) = match nm.trim().to_lowercase().replace(['_', ' '], "").as_str() {
                "water" | "h2o" => ("water", "\\ce{H2O}", "O", 2usize, 2usize, 16u8, "H2O"),
                "hf" | "hydrogenfluoride" => ("hydrogen fluoride", "\\ce{HF}", "F", 1, 3, 17, "HF"),
                "nh3" | "ammonia" => ("ammonia", "\\ce{NH3}", "N", 3, 1, 15, "NH3"),
                _ => return Err(ToolError(format!("unknown molecule `{nm}` (water, HF or NH3)"))),
            };
            let row = bd::HYDRIDES.iter().find(|h| h.0 == group).unwrap().1;
            let actual = row[0].1;
            let expect = bd::extrapolated_bp(group);
            data["molecule"] = json!(label);
            data["bond_angle_deg"] = json!(180);
            data["donor_atoms"] = json!(["N", "O", "F"]);
            data["boiling_point_c"] = json!(actual);
            data["boiling_point_expected_c"] = json!((expect * 10.0).round() / 10.0);
            data["anomaly_k"] = json!(((actual - expect) * 10.0).round() / 10.0);
            data["hydrides"] = json!(bd::HYDRIDES.iter().map(|g| json!({"group": g.0, "boiling_points_c": g.1.iter().map(|x| json!({"formula": x.0, "boiling_point_c": x.1})).collect::<Vec<_>>(), "anomalous": g.1[0].1 > bd::extrapolated_bp(g.0) + 20.0})).collect::<Vec<_>>());
            let lines: Vec<(String, &str)> = vec![
                (tex.to_string(), TXT),
                ("hydrogen bond: X-H ... Y with N, O or F".into(), C_UP),
                ("H (δ+) meets a lone pair on Y".into(), C_DOWN),
                ("X-H ... Y lies at 180°rees".into(), GREEN),
                (format!("{label}: {} °C, the trend predicts {} °C", num(actual, 0), num(expect, 0)), C_DOWN),
                (format!("hydrogen bonding adds {} K", num(actual - expect, 0)), GREEN),
                ("typical 10 to 40 kJ/mol".into(), C_DIM),
            ];
            created = draw2(s, 0.30, &cm, &id, &wid, &format!("\\text{{Hydrogen bond: }}{tex}"), &lines, fade, &mut data, |c, d, l, t, look| {
                let mut p = Pen { c, d, cd: *l, t, k: 0, look };
                let (w, h) = (l.w(), l.h());
                let yc = h - 185.0;
                let (r_x, r_h) = (if x_sym == "F" { 26.0 } else { 30.0 }, 17.0);
                let xd = w * 0.24;
                let (xh, xa) = (xd + 74.0, xd + 74.0 + 110.0);
                // donor X with H1 pointing at the acceptor, the other hydrogens drawn away from it
                p.ball(xd, yc, r_x, x_sym)?;
                p.ball(xh, yc, r_h, "H")?;
                p.line(&[(xd, yc), (xh, yc)], "#e8eaed", 4.0)?;
                let others: Vec<f64> = match n_h {
                    1 => vec![],
                    2 => vec![104.5],
                    _ => vec![107.0, -107.0],
                };
                for ang in &others {
                    let q = (xd + 74.0 * ang.to_radians().cos(), yc + 74.0 * ang.to_radians().sin());
                    p.line(&[(xd, yc), q], "#e8eaed", 4.0)?;
                    p.ball(q.0, q.1, r_h, "H")?;
                }
                // acceptor Y with its lone pairs; the first points at the hydrogen
                p.ball(xa, yc, r_x, x_sym)?;
                let lp_angles: Vec<f64> = match n_lp {
                    1 => vec![180.0],
                    2 => vec![180.0, 90.0],
                    _ => vec![180.0, 90.0, 270.0],
                };
                for (i, ang) in lp_angles.iter().enumerate() {
                    let q = at_(xa, yc, r_x + 16.0, *ang);
                    let (ux, uy) = ((ang.to_radians()).cos(), (ang.to_radians()).sin());
                    for sgn in [-1.0, 1.0] {
                        p.dot(q.0 - uy * 8.0 * sgn, q.1 + ux * 8.0 * sgn, 5.5, if i == 0 { "#ffd166" } else { CLOUD })?;
                    }
                }
                let acc_h: Vec<f64> = match x_sym {
                    "O" => vec![35.0, -35.0],
                    "N" => vec![60.0, 0.0, -60.0],
                    _ => vec![],
                };
                for ang in &acc_h {
                    let q = at_(xa, yc, 74.0, *ang);
                    p.line(&[(xa, yc), q], "#e8eaed", 4.0)?;
                    p.ball(q.0, q.1, r_h, "H")?;
                }
                // the hydrogen bond, dashed, from H1 to the lone pair
                dashed(&mut p, &[(xh + r_h + 2.0, yc), (xa - r_x - 30.0, yc)], "#66bb6a")?;
                delta(&mut p, true, xh, yc + 44.0)?;
                delta(&mut p, false, xd - 6.0, yc - 52.0)?;
                delta(&mut p, false, xa - 6.0, yc - 52.0)?;
                p.txt(&format!("{x_sym}-H ... {x_sym}  180°"), (xh + xa) / 2.0 - 10.0, yc - 100.0, 20.0, "#66bb6a", "center")?;
                p.txt("hydrogen bond", (xh + xa) / 2.0 - 10.0, yc + 86.0, 20.0, "#66bb6a", "center")?;
                // boiling points of the hydrides
                let pl = Plot { x0: 100.0, y0: 96.0, x1: w - 40.0, y1: h - 345.0, xr: (1.6, 5.4), yr: (-200.0, 130.0) };
                let xt: Vec<(f64, String)> = (2..=5).map(|k| (k as f64, k.to_string())).collect();
                draw_axes(&mut p, &pl, "period of X in HnX", "boiling point (°C)", &xt, &ticks_range(-200.0, 130.0, 5.5))?;
                for (gi, g) in bd::HYDRIDES.iter().enumerate() {
                    let col = PAL[gi];
                    let q: Vec<(f64, f64)> = g.1.iter().enumerate().map(|(i, x)| pl.px(2.0 + i as f64, x.1)).collect();
                    p.line(&q, col, 3.0)?;
                    for (i, (x, y)) in q.iter().enumerate() {
                        p.circle(*x, *y, 7.0, col, 1.0, "#ffffff", 1.5)?;
                        if i == 0 {
                            p.txt(g.1[0].0, *x - 14.0, *y + if gi == 0 { -2.0 } else { 0.0 }, 20.0, col, "right")?;
                        }
                    }
                    p.txt(&format!("group {}", g.0), pl.px(3.35, 0.0).0, pl.y1 - 14.0 - 28.0 * gi as f64, 20.0, col, "left")?;
                }
                let (xe, ye) = pl.px(2.0, expect);
                let (xt3, yt3) = pl.px(3.0, row[1].1);
                dashed(&mut p, &[(xt3, yt3), (xe, ye)], "#e8eaed")?;
                p.circle(xe, ye, 7.0, "#0b1224", 1.0, "#e8eaed", 2.0)?;
                p.txt("expected", xe + 14.0, ye - 20.0, 20.0, "#e8eaed", "left")?;
                p.arrow((xe, ye + 10.0), (xe, pl.px(2.0, actual).1 - 12.0), "#ffd166")?;
                Ok(())
            })?;
            summary = format!("Hydrogen bond `{id}`: {label} boils at {} °C, {} K above the trend", num(actual, 0), num(actual - expect, 0));
        }
        _ => {
            let order: Vec<f64> = bd::LADDER.iter().map(|f| f.typical).collect();
            data["ladder"] = json!(bd::LADDER.iter().map(|f| json!({"name": f.name, "low_kj_mol": f.lo, "high_kj_mol": f.hi, "typical_kj_mol": f.typical, "example": f.example, "intermolecular": f.imf})).collect::<Vec<_>>());
            data["strength_increases"] = json!(order.windows(2).all(|w| w[1] > w[0]));
            let mut lines: Vec<(String, &str)> = vec![("strength ladder (kJ/mol)".into(), TXT)];
            for (i, f) in bd::LADDER.iter().enumerate() {
                lines.push((format!("{}: {} to {}", f.name, num(f.lo, 2), num(f.hi, 0)), PAL[i % 4]));
            }
            created = draw2(s, 0.30, &cm, &id, &wid, "Strength of the forces", &lines, fade, &mut data, |c, d, l, t, look| {
                let mut p = Pen { c, d, cd: *l, t, k: 0, look };
                let (w, h) = (l.w(), l.h());
                let pl = Plot { x0: 40.0, y0: 100.0, x1: w - 64.0, y1: h - 100.0, xr: (-2.0, 4.0), yr: (0.0, 6.0) };
                let xt: Vec<(f64, String)> = (-2..=4).map(|k| (k as f64, num(10f64.powi(k), 2))).collect();
                draw_axes(&mut p, &pl, "energy in kJ/mol (log scale)", "", &xt, &[])?;
                // vertical decade lines
                for (v, _) in &xt {
                    let x = pl.px(*v, 0.0).0;
                    p.line(&[(x, pl.y0), (x, pl.y1)], GRID, 1.0)?;
                }
                for (i, f) in bd::LADDER.iter().enumerate() {
                    let y = pl.y1 - 36.0 - i as f64 * (pl.y1 - pl.y0 - 40.0) / 5.5;
                    let (xl, xr) = (pl.px(f.lo.log10(), 0.0).0, pl.px(f.hi.log10(), 0.0).0);
                    let col = if f.imf { PAL[i % 4] } else { "#9aa3b2" };
                    bar(&mut p, xl, y - 11.0, xr, y + 11.0, col)?;
                    let xt_ = pl.px(f.typical.log10(), 0.0).0;
                    p.line(&[(xt_, y - 15.0), (xt_, y + 15.0)], "#ffffff", 3.0)?;
                    let name = if f.imf { f.name.to_string() } else { format!("{} (not an IMF)", f.name) };
                    let nw = tw(&name, 20.0);
                    p.txt(&name, xl.min(pl.x1 - nw - 4.0).max(pl.x0 + 4.0), y + 30.0, 20.0, "#e8eaed", "left")?;
                }
                p.txt("white mark: typical value", w / 2.0, h - 70.0, 20.0, C_DIM, "center")?;
                Ok(())
            })?;
            summary = format!("Strength ladder `{id}`: London < dipole-dipole < hydrogen bond < ion-dipole");
        }
    }
    let _ = cpk;
    Ok(Outcome::new(summary).created(created).data(data))
}

fn at_(cx: f64, cy: f64, r: f64, deg: f64) -> (f64, f64) {
    (cx + r * deg.to_radians().cos(), cy + r * deg.to_radians().sin())
}
