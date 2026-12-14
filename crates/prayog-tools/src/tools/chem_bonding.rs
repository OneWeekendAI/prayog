//! Chemistry toolset: `chem_bonding`. Four modes: `ionic` (electron transfer with dot-and-cross diagrams, the ions and the
//! lattice), `covalent` (shared pairs of H2, Cl2, H2O, NH3, CH4, O2, N2), `metallic` (cations in a sea of delocalised
//! electrons, optional drift animation) and `compare` (the four bonding types in a table, diamond and graphite in 3D).
//! The data lives in `crate::chemistry::bonding`.
use super::chem_card::*;
use super::chem_lattice::{centred, draw_cell, Atom3, Lines};
use super::chem_molecule::{cpk, draw2, Pen};
use super::chem_orbital::Proj;
use super::chem_plot::*;
use super::physics::{ensure_tracker, tween};
use super::physics_gauss::fin;
use crate::chemistry::bonding as bd;
use crate::chemistry::lattice::Ionic;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::session::Session;
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use std::f64::consts::TAU;

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("chem_bonding", "chemistry", 2, "Chemical bonding types, `mode` ionic | covalent | metallic | compare. `ionic` (default): `compound` NaCl, MgO, CaCl2 or LiF as a dot-and-cross diagram: the metal atom with its outer electrons (dots), the non-metal atom (crosses), arrows for the electrons that transfer (Na loses 1, Mg loses 2, Ca loses 2 to two Cl), then the ions in brackets with their charges and full shells, and the 3D lattice (rock salt 6:6, or an AB2 fluorite-type model for CaCl2). `covalent`: `molecule` H2, Cl2, H2O (default), NH3, CH4, O2 or N2 as overlapping outer shells with the shared pairs in the overlap (single, double O2, triple N2 bonds) and the lone pairs, shell counts 2 or 8 checked. `metallic`: `metal` Na, Mg or Al (default Na): a grid of cations with charge 1+, 2+, 3+ in a sea of delocalised electrons (1, 2 or 3 per atom); `animate: true` makes the electrons wander and drift. `compare`: a table of ionic, simple molecular, giant covalent and metallic substances (melting point, conductivity when solid, molten and aqueous, solubility in water, examples) with small 3D models of diamond (tetrahedral, 4 bonds per C) and graphite (layers of hexagons). Colours are CPK; the electrons of the metal or first atom are dots, those of the other atom crosses. 2.5D card look and `style: \"flat\"`. Returns the electrons lost and gained, the charges, shells, shared and lone pairs, and the table as `data`.", BondArgs, r#"{"id":"bond","mode":"ionic","compound":"NaCl"}"#, chem_bonding)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BondArgs {
    /// Id prefix (default `bond`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `ionic` (default), `covalent`, `metallic` or `compare`.
    pub mode: Option<String>,
    /// ionic: `NaCl` (default), `MgO`, `CaCl2` or `LiF`.
    pub compound: Option<String>,
    /// covalent: `H2`, `Cl2`, `H2O` (default), `NH3`, `CH4`, `O2` or `N2`.
    pub molecule: Option<String>,
    /// metallic: `Na` (default), `Mg` or `Al`.
    pub metal: Option<String>,
    /// metallic: electrons wander and drift (default false).
    pub animate: Option<bool>,
    /// ionic and compare: turn about the vertical axis in degrees (default 25).
    pub yaw: Option<f64>,
    /// ionic and compare: tilt in degrees (default 20).
    pub pitch: Option<f64>,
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

const E_OWN: &str = "#ffd166";
const E_OTHER: &str = "#4dd0e1";

/// An electron: a dot (first atom) or a cross (the other atom).
fn electron(p: &mut Pen, x: f64, y: f64, dot: bool) -> Result<()> {
    if dot {
        p.dot(x, y, 5.5, E_OWN)
    } else {
        p.line(&[(x - 5.0, y - 5.0), (x + 5.0, y + 5.0)], E_OTHER, 3.0)?;
        p.line(&[(x - 5.0, y + 5.0), (x + 5.0, y - 5.0)], E_OTHER, 3.0)
    }
}

/// The 8 electron spots of a shell: two beside each of the four sides, as angles in degrees.
fn spots() -> Vec<f64> {
    let mut v = vec![];
    for s in [90.0, 0.0, 270.0, 180.0] {
        v.push(s - 12.0);
        v.push(s + 12.0);
    }
    v
}

fn adiff(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(360.0);
    d.min(360.0 - d)
}

fn at(cx: f64, cy: f64, r: f64, deg: f64) -> (f64, f64) {
    (cx + r * deg.to_radians().cos(), cy + r * deg.to_radians().sin())
}

/// An atom ring with its symbol.
fn ring(p: &mut Pen, cx: f64, cy: f64, r: f64, sym: &str, ion: bool) -> Result<()> {
    let col = cpk(sym);
    p.circle(cx, cy, r, col, 0.22, col, 3.0)?;
    p.txt(sym, cx, cy, 26.0, "#e8eaed", "center")?;
    if ion {
        for sgn in [-1.0, 1.0] {
            let (x, k) = (cx + sgn * (r + 9.0), -sgn);
            p.line(&[(x + k * 9.0, cy + r + 10.0), (x, cy + r + 10.0), (x, cy - r - 10.0), (x + k * 9.0, cy - r - 10.0)], "#e8eaed", 2.5)?;
        }
    }
    Ok(())
}

fn charge_text(n: i32) -> String {
    let m = n.abs();
    format!("{}{}", if m == 1 { String::new() } else { m.to_string() }, if n > 0 { "+" } else { "\u{2212}" })
}

/// Which sides of the shell carry a lone pair or electrons: a preference order relative to the bond sides.
fn pick(avail: &[f64], count: usize) -> Vec<f64> {
    if count >= avail.len() {
        return avail.to_vec();
    }
    if count == 2 && avail.contains(&90.0) && avail.contains(&270.0) {
        return vec![90.0, 270.0];
    }
    let mut out = vec![];
    for pref in [180.0, 0.0, 90.0, 270.0] {
        if avail.contains(&pref) && out.len() < count {
            out.push(pref);
        }
    }
    out
}

#[allow(clippy::needless_late_init)]
fn chem_bonding(s: &mut Session, a: BondArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "bond".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let hold = fin(a.hold.unwrap_or(5.0), "hold")?;
    if hold <= 0.0 {
        return Err(ToolError("hold must be positive".into()));
    }
    let mode = a.mode.clone().unwrap_or_else(|| "ionic".into()).to_lowercase();
    if !["ionic", "covalent", "metallic", "compare"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (`ionic`, `covalent`, `metallic` or `compare`)")));
    }
    let only = |given: bool, name: &str, ms: &[&str]| -> Result<()> {
        if given && !ms.contains(&mode.as_str()) {
            return Err(ToolError(format!("{name} is for mode {} only", ms.iter().map(|m| format!("`{m}`")).collect::<Vec<_>>().join(" or "))));
        }
        Ok(())
    };
    only(a.compound.is_some(), "compound", &["ionic"])?;
    only(a.molecule.is_some(), "molecule", &["covalent"])?;
    only(a.metal.is_some() || a.animate.is_some(), "metal and animate", &["metallic"])?;
    only(a.yaw.is_some() || a.pitch.is_some(), "yaw and pitch", &["ionic", "compare"])?;
    for (v, what) in [(a.yaw, "yaw"), (a.pitch, "pitch")] {
        if let Some(x) = v {
            fin(x, what)?;
        }
    }
    if a.pitch.is_some_and(|x| !(-89.0..=89.0).contains(&x)) {
        return Err(ToolError("pitch must be between -89 and 89 degrees".into()));
    }
    let (yaw, pitch) = (a.yaw.unwrap_or(25.0), a.pitch.unwrap_or(20.0));
    let cm = Common { wid: &wid, hold, rect: a.rect, size: a.size, style: &a.style, start: a.start };
    let fade = a.fade_out.unwrap_or(false);
    let mut data = json!({"mode": mode});
    let created;
    let summary;
    match mode.as_str() {
        "ionic" => {
            let nm = a.compound.clone().unwrap_or_else(|| "NaCl".into());
            let comp = *bd::ionic(&nm).ok_or_else(|| ToolError(format!("unknown compound `{nm}` (NaCl, MgO, CaCl2 or LiF)")))?;
            let (lost, gained) = (comp.lost(), comp.gained());
            let (sh_c, sh_a) = (bd::shells(comp.z_cat()), bd::shells(comp.z_an()));
            let q_c = lost as i32;
            let q_a = gained as i32;
            let sh_c2: Vec<u32> = { let mut v = sh_c.clone(); v.pop(); v };
            let sh_a2 = { let mut v = sh_a.clone(); *v.last_mut().unwrap() += gained; v };
            data["compound"] = json!(comp.key);
            data["cation"] = json!({"symbol": comp.cation, "count": comp.n_cat, "electrons_lost": lost, "charge": q_c, "shells_before": bd::shell_text(&sh_c), "shells_after": bd::shell_text(&sh_c2)});
            data["anion"] = json!({"symbol": comp.anion, "count": comp.n_an, "electrons_gained": gained, "charge": -q_a, "shells_before": bd::shell_text(&sh_a), "shells_after": bd::shell_text(&sh_a2)});
            data["electrons_lost"] = json!(lost);
            data["electrons_gained_per_anion"] = json!(gained);
            data["electrons_transferred"] = json!(comp.n_cat * lost);
            data["charge_balanced"] = json!(comp.balanced());
            data["ratio"] = json!(format!("{}:{}", comp.n_cat, comp.n_an));
            let fl = comp.structure == "fluorite";
            data["coordination"] = json!(if fl { "8:4" } else { "6:6" });
            data["lattice"] = json!(if fl { "AB2 fluorite-type model" } else { "rock salt" });
            let tex = format!("\\ce{{{}}}", comp.key);
            let ion_tex = |sym: &str, q: i32| format!("\\ce{{{sym}^{{{}}}}}", charge_text(q));
            let lines: Vec<(String, &str)> = vec![
                (tex.clone(), TXT),
                (format!("{} ({}): {} loses {} e\u{2212}", comp.cation, bd::shell_text(&sh_c), comp.cation, lost), E_OWN),
                (format!("{} ({}): gains {} e\u{2212}", comp.anion, bd::shell_text(&sh_a), gained), E_OTHER),
                (ion_tex(comp.cation, q_c), TXT),
                (ion_tex(comp.anion, -q_a), TXT),
                ("electrostatic attraction between oppositely charged ions".into(), C_DIM),
                (format!("ratio {}:{} balances the charge", comp.n_cat, comp.n_an), GREEN),
            ];
                        let (nc, na) = (comp.n_cat as usize, comp.n_an as usize);
            created = draw2(s, 0.30, &cm, &id, &wid, &format!("\\text{{Ionic bonding: }}{tex}"), &lines, fade, &mut data, |c, d, l, t, look| {
                let mut p = Pen { c, d, cd: *l, t, k: 0, look };
                let (w, h) = (l.w(), l.h());
                let r = 42.0;
                let gap = 2.0 * r + 84.0;
                let (cy1, cy2) = (h - 150.0, h - 350.0);
                let xm = w * 0.31;
                // x of the cation and the anions
                let (xc, xa): (f64, Vec<f64>) = if na == 1 { (xm - gap / 2.0, vec![xm + gap / 2.0]) } else { (xm, vec![xm - gap, xm + gap]) };
                let _ = nc;
                let sp = spots();
                let mut used: Vec<usize> = vec![];
                p.txt("atoms: electrons transfer", xm, cy1 + r + 40.0, 22.0, C_DIM, "center")?;
                p.txt("ions: full outer shells", xm, cy2 + r + 40.0, 22.0, C_DIM, "center")?;
                ring(&mut p, xc, cy1, r, comp.cation, false)?;
                for &x in &xa {
                    ring(&mut p, x, cy1, r, comp.anion, false)?;
                    let face_c = if x > xc { 180.0 } else { 0.0 };
                    let toward = if x > xc { 0.0 } else { 180.0 };
                    // anion's own electrons on the far spots, vacancies nearest the cation
                    let mut order: Vec<usize> = (0..8).collect();
                    order.sort_by(|&i, &j| adiff(sp[j], face_c).partial_cmp(&adiff(sp[i], face_c)).unwrap().then(i.cmp(&j)));
                    let own = 8 - gained as usize;
                    for &i in order.iter().take(own) {
                        let (ex, ey) = at(x, cy1, r, sp[i]);
                        electron(&mut p, ex, ey, false)?;
                    }
                    // cation electrons toward this anion
                    let mut cs: Vec<usize> = (0..8).filter(|i| !used.contains(i)).collect();
                    cs.sort_by(|&i, &j| adiff(sp[i], toward).partial_cmp(&adiff(sp[j], toward)).unwrap().then(i.cmp(&j)));
                    for &ci in cs.iter().take(gained as usize) {
                        used.push(ci);
                        let from = at(xc, cy1, r, sp[ci]);
                        electron(&mut p, from.0, from.1, true)?;
                    }
                    let dir = if x > xc { 1.0 } else { -1.0 };
                    let (a0, a1) = (xc + dir * (r + 14.0), x - dir * (r + 14.0));
                    p.arrow((a0, cy1), (a1, cy1), E_OWN)?;
                    p.txt(&format!("{gained} e\u{2212}"), (a0 + a1) / 2.0, cy1 + 28.0, 20.0, E_OWN, "center")?;
                }
                p.txt(&format!("{}: {}", comp.cation, bd::shell_text(&sh_c)), xc, cy1 - r - 28.0, 20.0, C_DIM, "center")?;
                for (k, &x) in xa.iter().enumerate() {
                    if k == 0 || na == 1 {
                        p.txt(&format!("{}: {}", comp.anion, bd::shell_text(&sh_a)), x, cy1 - r - 28.0, 20.0, C_DIM, "center")?;
                    }
                }
                // ions
                ring(&mut p, xc, cy2, r, comp.cation, true)?;
                p.txt(&charge_text(q_c), xc + r + 22.0, cy2 + r - 2.0, 24.0, "#e8eaed", "left")?;
                p.txt(&format!("{}{}: {}", comp.cation, charge_text(q_c), bd::shell_text(&sh_c2)), xc, cy2 - r - 28.0, 20.0, C_DIM, "center")?;
                for (k, &x) in xa.iter().enumerate() {
                    ring(&mut p, x, cy2, r, comp.anion, true)?;
                    p.txt(&charge_text(-q_a), x + r + 22.0, cy2 + r - 2.0, 24.0, "#e8eaed", "left")?;
                    let face_c = if x > xc { 180.0 } else { 0.0 };
                    let mut order: Vec<usize> = (0..8).collect();
                    order.sort_by(|&i, &j| adiff(sp[j], face_c).partial_cmp(&adiff(sp[i], face_c)).unwrap().then(i.cmp(&j)));
                    let own = 8 - gained as usize;
                    for (n, &i) in order.iter().enumerate() {
                        let (ex, ey) = at(x, cy2, r, sp[i]);
                        electron(&mut p, ex, ey, n >= own)?;
                    }
                    if k == 0 || na == 1 {
                        p.txt(&format!("{}{}: {}", comp.anion, charge_text(-q_a), bd::shell_text(&sh_a2)), x, cy2 - r - 28.0, 20.0, C_DIM, "center")?;
                    }
                }
                // lattice
                let (cat, an, rc, ra): (Vec<[f64; 3]>, Vec<[f64; 3]>, f64, f64) = if fl {
                    let cat: Vec<[f64; 3]> = crate::chemistry::lattice::Kind::Fcc.atoms().into_iter().map(|(q, _)| q).collect();
                    let mut an = vec![];
                    for i in 0..8usize {
                        an.push([0.25 + 0.5 * (i & 1) as f64, 0.25 + 0.5 * (i >> 1 & 1) as f64, 0.25 + 0.5 * (i >> 2 & 1) as f64]);
                    }
                    (cat, an, 0.10, 0.07)
                } else {
                    let (c_, a_) = Ionic::NaCl.ions();
                    let (rc_, ra_) = match comp.key {
                        "MgO" => (72.0 / 421.0 * 0.5, 140.0 / 421.0 * 0.5),
                        "LiF" => (76.0 / 402.0 * 0.5, 133.0 / 402.0 * 0.5),
                        _ => (102.0 / 564.0 * 0.5, 181.0 / 564.0 * 0.5),
                    };
                    (c_.into_iter().map(|(q, _)| q).collect(), a_.into_iter().map(|(q, _)| q).collect(), rc_, ra_)
                };
                let mut atoms: Vec<Atom3> = cat.iter().map(|q| Atom3 { pos: centred(*q, false), r: rc, col: cpk(comp.cation) }).collect();
                atoms.extend(an.iter().map(|q| Atom3 { pos: centred(*q, false), r: ra, col: cpk(comp.anion) }));
                let extra: Lines = vec![];
                draw_cell(&mut p, [w * 0.60, 70.0, w - 20.0, h - 110.0], false, &atoms, &extra, yaw, pitch)?;
                p.txt(if fl { "lattice (AB2 model, 8:4)" } else { "lattice (6:6)" }, w * 0.80, 40.0, 22.0, "#e8eaed", "center")?;
                Ok(())
            })?;
            summary = format!("Ionic `{id}`: {} ({} loses {lost} e-, {} gains {gained} e-)", comp.key, comp.cation, comp.anion);
        }
        "covalent" => {
            let nm = a.molecule.clone().unwrap_or_else(|| "H2O".into());
            let cv = *bd::covalent(&nm).ok_or_else(|| ToolError(format!("unknown molecule `{nm}` (H2, Cl2, H2O, NH3, CH4, O2 or N2)")))?;
            let (cl, ol) = (cv.central_lone_pairs(), cv.outer_lone_pairs());
            data["molecule"] = json!(cv.key);
            data["bond_order"] = json!(cv.order);
            data["bond_type"] = json!(cv.bond_name());
            data["bonds"] = json!(cv.n_outer);
            data["shared_pairs"] = json!(cv.shared_pairs());
            data["central_lone_pairs"] = json!(cl);
            data["outer_lone_pairs_each"] = json!(ol);
            data["lone_pairs"] = json!(cl + cv.n_outer * ol);
            data["central_shell_electrons"] = json!(cv.central_shell());
            data["outer_shell_electrons"] = json!(cv.outer_shell());
            data["valence_electrons"] = json!(cv.total_valence());
            let shell_ok = cv.central_shell() == bd::Cov::target(cv.central) && cv.outer_shell() == bd::Cov::target(cv.outer);
            data["full_shells"] = json!(shell_ok);
            let lines: Vec<(String, &str)> = vec![
                (cv.tex.to_string(), TXT),
                (format!("{} bond{}: {} shared pair{} each", cv.n_outer, if cv.n_outer == 1 { "" } else { "s" }, cv.order, if cv.order == 1 { "" } else { "s" }), C_UP),
                (format!("{} bond{}", cv.bond_name(), if cv.n_outer == 1 { "" } else { "s" }), C_DOWN),
                (format!("lone pairs: {} on {}{}", cl, cv.central, if cv.n_outer * ol > 0 { format!(", {} on each {}", ol, cv.outer) } else { String::new() }), E_OTHER),
                (format!("{} shell: {} electrons", cv.central, cv.central_shell()), GREEN),
                (format!("{} shell: {} electrons", cv.outer, cv.outer_shell()), GREEN),
                ("sharing gives each atom a full outer shell".into(), C_DIM),
            ];
            created = draw2(s, 0.30, &cm, &id, &wid, &format!("\\text{{Covalent bonding: }}{}", cv.tex), &lines, fade, &mut data, |c, d, l, t, look| {
                let mut p = Pen { c, d, cd: *l, t, k: 0, look };
                let (w, h) = (l.w(), l.h());
                let r = if cv.n_outer >= 3 { 92.0 } else { 112.0 };
                let dist = 1.3 * r;
                let cy = (h - 70.0 + 70.0) / 2.0;
                let dirs: Vec<f64> = match cv.n_outer {
                    1 => vec![0.0],
                    2 => vec![180.0, 0.0],
                    3 => vec![180.0, 0.0, 270.0],
                    _ => vec![180.0, 0.0, 90.0, 270.0],
                };
                let cx = if cv.n_outer == 1 { w / 2.0 - dist / 2.0 } else { w / 2.0 };
                ring(&mut p, cx, cy, r, cv.central, false)?;
                let outer: Vec<(f64, f64, f64)> = dirs.iter().map(|&a| { let q = at(cx, cy, dist, a); (q.0, q.1, a) }).collect();
                for &(x, y, _) in &outer {
                    ring(&mut p, x, y, r, cv.outer, false)?;
                }
                // shared pairs: the central electron is a cross, the outer atom's a dot
                for &(_, _, a) in &outer {
                    let m = at(cx, cy, dist / 2.0, a);
                    let (u, v) = ((a.to_radians().cos(), a.to_radians().sin()), (-a.to_radians().sin(), a.to_radians().cos()));
                    for j in 0..cv.order {
                        let off = (j as f64 - (cv.order as f64 - 1.0) / 2.0) * 26.0;
                        electron(&mut p, m.0 + v.0 * off - u.0 * 9.0, m.1 + v.1 * off - u.1 * 9.0, false)?;
                        electron(&mut p, m.0 + v.0 * off + u.0 * 9.0, m.1 + v.1 * off + u.1 * 9.0, true)?;
                    }
                }
                // lone pairs
                let lone = |p: &mut Pen, x: f64, y: f64, bonds: &[f64], pairs: u32, dot: bool| -> Result<()> {
                    let avail: Vec<f64> = [0.0, 90.0, 180.0, 270.0].into_iter().filter(|s| !bonds.iter().any(|b| (b - s).abs() < 1.0)).collect();
                    for sd in pick(&avail, pairs as usize) {
                        for off in [-11.0, 11.0] {
                            let q = at(x, y, r, sd + off);
                            electron(p, q.0, q.1, dot)?;
                        }
                    }
                    Ok(())
                };
                lone(&mut p, cx, cy, &dirs, cl, false)?;
                for &(x, y, a) in &outer {
                    lone(&mut p, x, y, &[(a + 180.0) % 360.0], ol, true)?;
                }
                p.txt(&format!("{} bond: {} shared pair{}", cv.bond_name(), cv.order, if cv.order == 1 { "" } else { "s" }), w / 2.0, 40.0, 24.0, "#e8eaed", "center")?;
                let ly = h - 92.0;
                electron(&mut p, 40.0, ly, false)?;
                p.txt(&format!("electron of {}{}", if cv.central == cv.outer { "first " } else { "" }, cv.central), 58.0, ly, 20.0, C_DIM, "left")?;
                electron(&mut p, 40.0, ly - 30.0, true)?;
                p.txt(&format!("electron of {}{}", if cv.central == cv.outer { "second " } else { "" }, cv.outer), 58.0, ly - 30.0, 20.0, C_DIM, "left")?;
                Ok(())
            })?;
            summary = format!("Covalent `{id}`: {} with {} shared pair{} ({} bond{})", cv.key, cv.shared_pairs(), if cv.shared_pairs() == 1 { "" } else { "s" }, cv.bond_name(), if cv.n_outer == 1 { "" } else { "s" });
        }
        "metallic" => {
            let nm = a.metal.clone().unwrap_or_else(|| "Na".into());
            let &(sym, ve, mp) = bd::METALS.iter().find(|m| m.0.eq_ignore_ascii_case(nm.trim())).ok_or_else(|| ToolError(format!("unknown metal `{nm}` (Na, Mg or Al)")))?;
            let anim = a.animate.unwrap_or(false);
            let (cols, rows) = (5usize, 3usize);
            let n_ion = cols * rows;
            data["metal"] = json!(sym);
            data["cation_charge"] = json!(ve);
            data["delocalised_per_atom"] = json!(ve);
            data["cations_drawn"] = json!(n_ion);
            data["electrons_drawn"] = json!(n_ion as u32 * ve);
            data["melting_point_c"] = json!(mp);
            data["animate"] = json!(anim);
            let q = format!("{sym}{}", charge_text(ve as i32));
            let lines: Vec<(String, &str)> = vec![
                (format!("\\ce{{{sym}}}"), TXT),
                (format!("each atom gives {ve} electron{} to the sea", if ve == 1 { "" } else { "s" }), E_OWN),
                (format!("cation {q}, fixed in the lattice"), C_UP),
                ("delocalised electrons move freely".into(), E_OTHER),
                ("conducts when solid and molten".into(), GREEN),
                ("malleable: layers slide, the sea holds them".into(), C_DIM),
                (format!("melting point {} °C: more charge, stronger bond", num(mp, 0)), C_DOWN),
            ];
            let drift = format!("{id}_drift");
            let dur = 0.8 + hold;
            let cycles = (dur / 4.0).ceil().max(1.0);
            created = draw2(s, 0.30, &cm, &id, &wid, &format!("\\text{{Metallic bonding: }}\\ce{{{sym}}}"), &lines, fade, &mut data, |c, d, l, t, look| {
                if anim {
                    ensure_tracker(d, &drift, 0.0)?;
                    tween(d, &drift, 0.0, TAU * cycles, t, dur)?;
                }
                let mut p = Pen { c, d, cd: *l, t, k: 0, look };
                let (w, h) = (l.w(), l.h());
                let (x0, y0, sxp, syp) = (w / 2.0 - 2.0 * 118.0, h / 2.0 - 100.0 + 10.0, 118.0, 100.0);
                let mut ions: Vec<(f64, f64)> = vec![];
                for j in 0..rows {
                    for i in 0..cols {
                        ions.push((x0 + i as f64 * sxp, y0 + (rows - 1 - j) as f64 * syp));
                    }
                }
                let pad = [x0 - 84.0, y0 - 76.0, x0 + 4.0 * sxp + 84.0, y0 + 2.0 * syp + 76.0];
                p.poly(&[(pad[0], pad[1]), (pad[2], pad[1]), (pad[2], pad[3]), (pad[0], pad[3])], E_OTHER, 0.10, "#4dd0e1", 1.5)?;
                for &(x, y) in &ions {
                    p.ball_col(x, y, 28.0, cpk(sym))?;
                    p.txt(&charge_text(ve as i32), x, y, 24.0, "#0b1224", "center")?;
                }
                // electrons: a deterministic scatter that keeps clear of the cations
                let need = n_ion as u32 * ve;
                let mut pts: Vec<(f64, f64)> = vec![];
                let mut k = 1.0f64;
                while (pts.len() as u32) < need && k < 4000.0 {
                    let (fx, fy) = ((k * 0.754_877_666).fract(), (k * 0.569_840_29).fract());
                    k += 1.0;
                    let (x, y) = (pad[0] + 22.0 + fx * (pad[2] - pad[0] - 44.0), pad[1] + 22.0 + fy * (pad[3] - pad[1] - 44.0));
                    if ions.iter().all(|i| (i.0 - x).hypot(i.1 - y) > 46.0) && pts.iter().all(|q| (q.0 - x).hypot(q.1 - y) > 26.0) {
                        pts.push((x, y));
                    }
                }
                data_len_check(pts.len() as u32, need)?;
                for (i, &(x, y)) in pts.iter().enumerate() {
                    if anim {
                        let (wx, wy) = (1 + i % 3, 1 + (i / 3) % 3);
                        let ph = (i as f64 * 1.7).rem_euclid(TAU);
                        let sx = p.cd.sx;
                        let sy = p.cd.sy;
                        let (ox, oy) = (p.cd.r[0], p.cd.r[1]);
                        let ex = format!("{}+{}*sin({}*{drift}+{})+{}*{drift}", n_(ox + x / sx), n_(9.0 / sx), wx, n_(ph), n_(40.0 / sx / (TAU * cycles)));
                        let ey = format!("{}+{}*sin({}*{drift}+{})", n_(oy + y / sy), n_(9.0 / sy), wy, n_(ph + 1.0));
                        let nme = p.nm("e");
                        let idn = format!("{}_{nme}", p.c.id);
                        let v = json!({"id": idn, "label": "marker dot", "type": "point", "on": p.c.wid, "x": ex, "y": ey, "radius": 5.5, "color": E_OWN});
                        let tt = p.t;
                        p.c.add(p.d, v, false, tt)?;
                    } else {
                        p.dot(x, y, 5.5, E_OWN)?;
                    }
                }
                p.txt("sea of delocalised electrons", w / 2.0, 70.0, 24.0, E_OWN, "center")?;
                p.txt(&format!("{q} cations in a fixed lattice"), w / 2.0, h - 84.0, 22.0, "#e8eaed", "center")?;
                if anim {
                    p.arrow((w / 2.0 - 70.0, 36.0), (w / 2.0 + 70.0, 36.0), E_OWN)?;
                }
                Ok(())
            })?;
            summary = format!("Metallic `{id}`: {sym}, {ve} delocalised electron{} per atom", if ve == 1 { "" } else { "s" });
        }
        _ => {
            data["types"] = json!(bd::TYPES.iter().map(|t| json!({"type": t.name, "example": t.example, "melting_point": t.mp, "melting_point_c": t.mp_c, "conducts_solid": t.solid, "conducts_molten": t.molten, "conducts_aqueous": t.aqueous, "soluble_in_water": t.solubility})).collect::<Vec<_>>());
            data["diamond"] = json!({"bonds_per_carbon": 4, "geometry": "tetrahedral", "conducts": false});
            data["graphite"] = json!({"bonds_per_carbon": 3, "geometry": "layers of hexagons", "conducts": true});
            let lines: Vec<(String, &str)> = vec![
                ("four bonding types".into(), TXT),
                ("ionic: strong attraction between ions, high m.p., conducts only when ions can move".into(), C_UP),
                ("molecular: weak forces between molecules, low m.p.".into(), C_DOWN),
                ("giant covalent: a network of strong bonds, very high m.p.".into(), E_OTHER),
                ("metallic: delocalised electrons conduct in every state".into(), GREEN),
            ];
            created = draw2(s, 0.28, &cm, &id, &wid, "Bonding types compared", &lines, fade, &mut data, |c, d, l, t, look| {
                let mut p = Pen { c, d, cd: *l, t, k: 0, look };
                let (w, h) = (l.w(), l.h());
                let base = [150.0, 150.0, 96.0, 70.0, 80.0, 62.0, 96.0];
                let k = ((w - 36.0) / base.iter().sum::<f64>()).min(1.25);
                let cw: Vec<f64> = base.iter().map(|b| b * k).collect();
                let mut rows: Vec<Vec<Cell>> = vec![["Type", "Example", "m.p.", "Solid", "Molten", "Aq.", "In water"].iter().map(|x| Cell::new(*x, C_DIM)).collect()];
                let yn = |b: Option<bool>| match b {
                    Some(true) => Cell::new("yes", GREEN),
                    Some(false) => Cell::new("no", RED),
                    None => Cell::new("-", C_DIM),
                };
                for t in &bd::TYPES {
                    rows.push(vec![Cell::new(t.name, TXT), Cell::new(t.example, C_UP), Cell::new(t.mp, TXT), yn(Some(t.solid)), yn(Some(t.molten)), yn(t.aqueous), Cell::new(if t.solubility == "yes" { "soluble" } else { "insoluble" }, if t.solubility == "yes" { GREEN } else { C_DOWN })]);
                }
                let x0 = 18.0;
                let span: f64 = cw[3..6].iter().sum();
                p.txt("conducts electricity when", x0 + cw[..3].iter().sum::<f64>() + span / 2.0, h - 74.0, 20.0, E_OWN, "center")?;
                let (c_, d_, cd_, t_) = (&mut *p.c, &mut *p.d, p.cd, p.t);
                table(c_, d_, &cd_, "tb", x0, h - 90.0, &cw, 36.0, &rows, 20.0, t_)?;
                // diamond and graphite
                let by = 30.0;
                let ph = h - 90.0 - 36.0 * 5.0 - 20.0 - by - 56.0;
                let hw = (w - 28.0) / 2.0;
                // diamond cell
                let mut atoms: Vec<Atom3> = vec![];
                let mut pos: Vec<[f64; 3]> = vec![];
                for (q, _) in crate::chemistry::lattice::Kind::Fcc.atoms() {
                    pos.push(q);
                }
                let inner = [[0.25, 0.25, 0.25], [0.75, 0.75, 0.25], [0.75, 0.25, 0.75], [0.25, 0.75, 0.75]];
                let mut bonds: Lines = vec![];
                for q in inner {
                    atoms.push(Atom3 { pos: centred(q, false), r: 0.07, col: "#ffd166" });
                    for o in &pos {
                        if ((o[0] - q[0]).powi(2) + (o[1] - q[1]).powi(2) + (o[2] - q[2]).powi(2)).sqrt() < 0.434 {
                            bonds.push((centred(q, false), centred(*o, false), "#c8d0de"));
                        }
                    }
                }
                for o in &pos {
                    atoms.push(Atom3 { pos: centred(*o, false), r: 0.07, col: "#8b93a3" });
                }
                draw_cell(&mut p, [14.0 + 20.0, by + 56.0, 14.0 + hw - 20.0, by + 56.0 + ph], false, &atoms, &bonds, yaw, pitch)?;
                p.txt("diamond: 4 bonds per C, tetrahedral", 14.0 + hw / 2.0, by + 30.0, 20.0, "#e8eaed", "center")?;
                p.txt("hard, no free electrons", 14.0 + hw / 2.0, by + 4.0, 20.0, C_DIM, "center")?;
                // graphite: two layers of hexagons
                let b = 0.26;
                let mut layer: Vec<[f64; 2]> = vec![];
                for j in 0..2 {
                    for i in 0..2 {
                        let (hx, hy) = (i as f64 * 3f64.sqrt() * b + if j % 2 == 1 { 3f64.sqrt() * b / 2.0 } else { 0.0 }, j as f64 * 1.5 * b);
                        for kk in 0..6 {
                            let a_ = (60.0 * kk as f64 + 30.0).to_radians();
                            let q = [hx + b * a_.cos(), hy + b * a_.sin()];
                            if !layer.iter().any(|o| (o[0] - q[0]).hypot(o[1] - q[1]) < 1e-3) {
                                layer.push(q);
                            }
                        }
                    }
                }
                let mx = layer.iter().map(|q| q[0]).sum::<f64>() / layer.len() as f64;
                let my = layer.iter().map(|q| q[1]).sum::<f64>() / layer.len() as f64;
                let pr = Proj::new([14.0 + hw + 20.0, by + 56.0, w - 34.0, by + 56.0 + ph], 0.75, yaw, pitch);
                let mut balls: Vec<([f64; 3], &str)> = vec![];
                let mut sticks: Vec<([f64; 3], [f64; 3])> = vec![];
                for (zi, z) in [-0.32, 0.32].into_iter().enumerate() {
                    let sh = if zi == 1 { b } else { 0.0 };
                    let pts: Vec<[f64; 3]> = layer.iter().map(|q| [q[0] - mx, q[1] - my + sh, z]).collect();
                    for (i, a_) in pts.iter().enumerate() {
                        balls.push((*a_, if zi == 0 { "#8b93a3" } else { "#b8c0d0" }));
                        for o in &pts[i + 1..] {
                            if ((a_[0] - o[0]).powi(2) + (a_[1] - o[1]).powi(2)).sqrt() < b * 1.05 {
                                sticks.push((*a_, *o));
                            }
                        }
                    }
                }
                for (a_, o) in &sticks {
                    let (s1, e1) = (pr.p(*a_), pr.p(*o));
                    p.line(&[(s1.0, s1.1), (e1.0, e1.1)], "#c8d0de", 3.0)?;
                }
                let mut order: Vec<(f64, usize)> = balls.iter().enumerate().map(|(i, bl)| (pr.p(bl.0).2, i)).collect();
                order.sort_by(|a_, b_| a_.0.partial_cmp(&b_.0).unwrap());
                for (_, i) in order {
                    let q = pr.p(balls[i].0);
                    p.ball_col(q.0, q.1, 0.045 * pr.sc, balls[i].1)?;
                }
                p.txt("graphite: 3 bonds per C, layers", 14.0 + hw * 1.5, by + 30.0, 20.0, "#e8eaed", "center")?;
                p.txt("slide, delocalised electrons", 14.0 + hw * 1.5, by + 4.0, 20.0, C_DIM, "center")?;
                Ok(())
            })?;
            summary = format!("Bonding compared `{id}`: ionic, molecular, giant covalent, metallic");
        }
    }
    Ok(Outcome::new(summary).created(created).data(data))
}

fn n_(v: f64) -> String {
    super::build::n(v)
}

fn data_len_check(got: u32, need: u32) -> Result<()> {
    if got < need {
        return Err(ToolError(format!("could not place {need} electrons ({got} fit): enlarge the drawing area")));
    }
    Ok(())
}
