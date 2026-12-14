//! Chemistry toolset: `chem_lattice`. Four modes: `unit_cell` (simple cubic, BCC, FCC and hexagonal close-packed cells with
//! the atoms shaded by how much of each lies inside), `ionic` (the NaCl and CsCl structures), `density` (rho = Z M / (N_A a^3)
//! with a worked example) and `packing` (ABAB against ABCABC layers). The maths lives in `crate::chemistry::lattice`.
use super::chem_card::*;
use super::chem_molecule::{draw2, Pen};
use super::chem_orbital::Proj;
use super::chem_plot::*;
use super::physics_gauss::{fin, Card, Ctx};
use crate::chemistry::lattice as lt;
use crate::chemistry::lattice::{Ionic, Kind, Site};
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("chem_lattice", "chemistry", 2, "Crystal lattices, `mode` unit_cell | ionic | density | packing. `unit_cell` (default): `structure` sc (simple cubic), bcc, fcc or hcp (hexagonal close-packed), or `all` for the four side by side: the cell as shaded 3D balls where the colour tells how much of the atom is inside (corner 1/8, face 1/2, edge 1/4, body 1; hcp corner 1/6), the atoms per cell counted from those shares (1, 2, 4; 6 for the hexagonal prism), the coordination number (6, 8, 12, 12), the relation between the edge a and the radius r, the line along which the atoms touch, and the packing efficiency (pi/6 = 52.4 %, pi sqrt(3)/8 = 68.0 %, pi/(3 sqrt(2)) = 74.0 % for fcc and hcp). `ionic`: `structure` NaCl (rock salt: Cl- on the fcc sites, Na+ on the edge centres and the middle; 4 formula units, coordination 6:6) or CsCl (1 formula unit, 8:8) with two ion colours, the nearest neighbours of the middle ion joined, and the radius ratio. `density`: rho = Z M / (N_A a^3) for `structure` (sc, bcc, fcc, NaCl, CsCl; default NaCl), molar mass `m` (g/mol) and edge `a` (pm), defaults to a worked example (NaCl a = 564 pm gives 2.16 g/cm3; Cu fcc 361 pm 8.96; Fe bcc 287 pm 7.87); the steps are typeset. `packing`: close-packed layers seen from the side, ABAB (hcp) next to ABCABC (ccp = fcc), `layers` of each (4 to 8, default 6), with where the third or fourth layer sits and the shared 74.0 % packing and coordination 12. 2.5D card look and `style: \"flat\"`. Returns the atoms per cell, coordination, packing efficiency, density and the stacking as `data`.", LatArgs, r#"{"id":"lat","mode":"unit_cell","structure":"fcc"}"#, chem_lattice)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LatArgs {
    /// Id prefix (default `lat`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `unit_cell` (default), `ionic`, `density` or `packing`.
    pub mode: Option<String>,
    /// unit_cell: `sc`, `bcc`, `fcc`, `hcp` or `all` (default `fcc`). ionic: `NaCl` (default) or `CsCl`. density: `sc`, `bcc`, `fcc`, `NaCl` or `CsCl` (default `NaCl`).
    pub structure: Option<String>,
    /// density: molar mass in g/mol (default: the worked example of the structure).
    pub m: Option<f64>,
    /// density: cubic cell edge in pm (default: the worked example of the structure).
    pub a: Option<f64>,
    /// density: formula units or atoms per cell (default: the structure's own).
    pub z: Option<f64>,
    /// packing: layers drawn per stack, 4 to 8 (default 6).
    pub layers: Option<usize>,
    /// Turn about the vertical axis in degrees (cells; default 25).
    pub yaw: Option<f64>,
    /// Tilt in degrees, looking down from above (cells; default 20).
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

const C_CORNER: &str = "#4dd0e1";
const C_FACE: &str = "#ffd166";
const C_EDGE: &str = "#ff7eb6";
const C_BODY: &str = "#66bb6a";
pub(super) const C_NA: &str = "#c77dff";
pub(super) const C_CL: &str = "#27c93f";
pub(super) const EDGE_LINE: &str = "#9fb0c8";

fn site_col(s: Site) -> &'static str {
    match s {
        Site::Corner | Site::HexCorner => C_CORNER,
        Site::Face => C_FACE,
        Site::Edge => C_EDGE,
        Site::Body => C_BODY,
    }
}

fn frac_text(s: Site) -> &'static str {
    match s {
        Site::Corner => "1/8",
        Site::HexCorner => "1/6",
        Site::Edge => "1/4",
        Site::Face => "1/2",
        Site::Body => "1",
    }
}

/// How the atoms of `sites` add up: `8 x 1/8 + 6 x 1/2 = 4`.
fn count_text(atoms: &[([f64; 3], Site)]) -> (String, f64) {
    let mut parts: Vec<(Site, usize)> = vec![];
    for (_, s) in atoms {
        match parts.iter_mut().find(|p| p.0 == *s) {
            Some(p) => p.1 += 1,
            None => parts.push((*s, 1)),
        }
    }
    parts.sort_by(|a, b| a.0.share().partial_cmp(&b.0.share()).unwrap());
    let total: f64 = atoms.iter().map(|(_, s)| s.share()).sum();
    let txt = parts.iter().map(|(s, n)| format!("{n} {} x {}", s.label(), frac_text(*s))).collect::<Vec<_>>().join(" + ");
    (format!("{txt} = {}", num(total, 2)), total)
}

/// Cell edges as pairs of points (the cube, or the hexagonal prism), in view coordinates centred on the cell.
fn cell_edges(hex: bool) -> Vec<([f64; 3], [f64; 3])> {
    if hex {
        let h = 1.633 / 2.0;
        let v = |k: usize, z: f64| {
            let a = (60.0 * k as f64).to_radians();
            [a.cos(), a.sin(), z]
        };
        let mut e = vec![];
        for k in 0..6 {
            e.push((v(k, -h), v((k + 1) % 6, -h)));
            e.push((v(k, h), v((k + 1) % 6, h)));
            e.push((v(k, -h), v(k, h)));
        }
        e
    } else {
        let mut e = vec![];
        for i in 0..8usize {
            for ax in 0..3 {
                if i >> ax & 1 == 0 {
                    let a = [(i & 1) as f64 - 0.5, (i >> 1 & 1) as f64 - 0.5, (i >> 2 & 1) as f64 - 0.5];
                    let mut b = a;
                    b[ax] += 1.0;
                    e.push((a, b));
                }
            }
        }
        e
    }
}

/// Atom position in view coordinates centred on the cell.
pub(super) fn centred(p: [f64; 3], hex: bool) -> [f64; 3] {
    if hex {
        [p[0], p[1], (p[2] - 0.5) * 1.633]
    } else {
        [p[0] - 0.5, p[1] - 0.5, p[2] - 0.5]
    }
}

/// A ball of the cell picture: centre, radius (in cell edges), colour.
pub(super) struct Atom3 {
    pub(super) pos: [f64; 3],
    pub(super) r: f64,
    pub(super) col: &'static str,
}

/// The cell wireframe, the balls back to front and the extra lines (contact or coordination), fitted into `rect`.
pub(super) fn draw_cell(p: &mut Pen, rect: [f64; 4], hex: bool, atoms: &[Atom3], extra: &[([f64; 3], [f64; 3], &str)], yaw: f64, pitch: f64) -> Result<()> {
    let pr = Proj::new(rect, if hex { 1.6 } else { 1.0 }, yaw, pitch);
    for (a, b) in cell_edges(hex) {
        let (s, e) = (pr.p(a), pr.p(b));
        p.line(&[(s.0, s.1), (e.0, e.1)], EDGE_LINE, 2.0)?;
    }
    let mut order: Vec<(f64, usize)> = atoms.iter().enumerate().map(|(i, a)| (pr.p(a.pos).2, i)).collect();
    order.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    for (_, i) in order {
        let a = &atoms[i];
        let q = pr.p(a.pos);
        p.ball_col(q.0, q.1, a.r * pr.sc, a.col)?;
    }
    for (a, b, col) in extra {
        let (s, e) = (pr.p(*a), pr.p(*b));
        p.line(&[(s.0, s.1), (e.0, e.1)], col, 4.0)?;
    }
    Ok(())
}

/// Extra lines of a cell picture: from, to, colour.
pub(super) type Lines = Vec<([f64; 3], [f64; 3], &'static str)>;

fn cell_atoms(k: Kind) -> (Vec<Atom3>, Lines) {
    let hex = k == Kind::Hcp;
    let r = if hex { 0.30 } else { 0.8 * k.radius_over_a() * 0.62 + 0.0 };
    let r = if hex { r } else { r.max(0.10) };
    let atoms: Vec<Atom3> = k.atoms().into_iter().map(|(p, s)| Atom3 { pos: centred(p, hex), r, col: site_col(s) }).collect();
    let c = |p: [f64; 3]| centred(p, false);
    let extra = match k {
        Kind::Sc => vec![(c([0.0, 0.0, 0.0]), c([1.0, 0.0, 0.0]), "#ef5350")],
        Kind::Bcc => vec![(c([0.0, 0.0, 0.0]), c([1.0, 1.0, 1.0]), "#ef5350")],
        Kind::Fcc => vec![(c([0.0, 0.0, 0.0]), c([1.0, 1.0, 0.0]), "#ef5350")],
        Kind::Hcp => vec![],
    };
    (atoms, extra)
}

fn touch_text(k: Kind) -> &'static str {
    match k {
        Kind::Sc => "atoms touch along the cell edge: a = 2r",
        Kind::Bcc => "atoms touch along the body diagonal: sqrt(3) a = 4r",
        Kind::Fcc => "atoms touch along the face diagonal: sqrt(2) a = 4r",
        Kind::Hcp => "atoms touch in the layer: a = 2r, and c = 1.633 a",
    }
}

fn kind_data(k: Kind) -> serde_json::Value {
    let atoms = k.atoms();
    let (txt, total) = count_text(&atoms);
    let count = |s: Site| atoms.iter().filter(|a| a.1 == s).count();
    json!({
        "structure": k.key(), "name": k.name(), "atoms_per_cell": total.round() as u32, "atoms_per_cell_exact": total, "count": txt,
        "corner_atoms": count(Site::Corner) + count(Site::HexCorner), "face_atoms": count(Site::Face), "edge_atoms": count(Site::Edge), "body_atoms": count(Site::Body),
        "coordination": k.coordination(), "packing_efficiency": k.packing(), "packing_percent": (k.packing() * 1000.0).round() / 10.0,
        "radius_over_edge": k.radius_over_a(),
    })
}

/// Distinct nearest neighbours of the central ion of an ionic cell: `(count, distance)` over the other-kind ions.
fn nearest(ctr: [f64; 3], others: &[([f64; 3], Site)]) -> (usize, f64) {
    let ds: Vec<f64> = others.iter().map(|(p, _)| ((p[0] - ctr[0]).powi(2) + (p[1] - ctr[1]).powi(2) + (p[2] - ctr[2]).powi(2)).sqrt()).collect();
    let m = ds.iter().cloned().fold(f64::MAX, f64::min);
    (ds.iter().filter(|d| (**d - m).abs() < 1e-9).count(), m)
}

fn kind_name(s: &str) -> Option<Kind> {
    Kind::parse(s)
}

#[allow(clippy::needless_late_init)]
fn chem_lattice(s: &mut Session, a: LatArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "lat".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let hold = fin(a.hold.unwrap_or(5.0), "hold")?;
    if hold <= 0.0 {
        return Err(ToolError("hold must be positive".into()));
    }
    let mode = a.mode.clone().unwrap_or_else(|| "unit_cell".into()).to_lowercase().replace('-', "_");
    if !["unit_cell", "ionic", "density", "packing"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (`unit_cell`, `ionic`, `density` or `packing`)")));
    }
    let only = |given: bool, name: &str, ms: &[&str]| -> Result<()> {
        if given && !ms.contains(&mode.as_str()) {
            return Err(ToolError(format!("{name} is for mode {} only", ms.iter().map(|m| format!("`{m}`")).collect::<Vec<_>>().join(" or "))));
        }
        Ok(())
    };
    only(a.structure.is_some(), "structure", &["unit_cell", "ionic", "density"])?;
    only(a.m.is_some() || a.a.is_some() || a.z.is_some(), "m, a and z", &["density"])?;
    only(a.layers.is_some(), "layers", &["packing"])?;
    only(a.yaw.is_some() || a.pitch.is_some(), "yaw and pitch", &["unit_cell", "ionic", "density"])?;
    for (v, what) in [(a.yaw, "yaw"), (a.pitch, "pitch"), (a.m, "m"), (a.a, "a"), (a.z, "z")] {
        if let Some(x) = v {
            fin(x, what)?;
        }
    }
    for (v, what) in [(a.m, "m"), (a.a, "a"), (a.z, "z")] {
        if v.is_some_and(|x| x <= 0.0) {
            return Err(ToolError(format!("{what} must be positive")));
        }
    }
    if let Some(pt) = a.pitch {
        if !(-89.0..=89.0).contains(&pt) {
            return Err(ToolError("pitch must be between -89 and 89 degrees".into()));
        }
    }
    let (yaw, pitch) = (a.yaw.unwrap_or(25.0), a.pitch.unwrap_or(20.0));
    let cm = Common { wid: &wid, hold, rect: a.rect, size: a.size, style: &a.style, start: a.start };
    let fade = a.fade_out.unwrap_or(false);
    let mut data = json!({"mode": mode});
    let created;
    let summary;
    match mode.as_str() {
        "unit_cell" => {
            let st = a.structure.clone().unwrap_or_else(|| "fcc".into());
            let all = st.trim().eq_ignore_ascii_case("all");
            let kinds: Vec<Kind> = if all { lt::KINDS.to_vec() } else { vec![kind_name(&st).ok_or_else(|| ToolError(format!("unknown structure `{st}` (sc, bcc, fcc, hcp or all)")))?] };
            data["cells"] = json!(kinds.iter().map(|k| kind_data(*k)).collect::<Vec<_>>());
            if !all {
                let k = kinds[0];
                for (key, v) in kind_data(k).as_object().unwrap() {
                    data[key] = v.clone();
                }
            }
            let mut lines: Vec<(String, &str)> = vec![];
            if all {
                lines.push(("atoms per cell, coordination, packing".into(), TXT));
                for k in &kinds {
                    let (_, total) = count_text(&k.atoms());
                    lines.push((format!("{}: {} atom{}, CN {}, {:.1} %", k.key(), total.round(), if total.round() == 1.0 { "" } else { "s" }, k.coordination(), k.packing() * 100.0), match k {
                        Kind::Sc => C_UP,
                        Kind::Bcc => C_DOWN,
                        Kind::Fcc => GREEN,
                        Kind::Hcp => RED,
                    }));
                }
                lines.push(("fcc and hcp pack equally well: the densest possible, 74.0 %".into(), C_DIM));
            } else {
                let k = kinds[0];
                let (txt, _) = count_text(&k.atoms());
                lines.push((k.name().to_string(), TXT));
                lines.push((format!("atoms per cell: {txt}"), C_UP));
                lines.push((format!("coordination number {}", k.coordination()), C_DOWN));
                lines.push((touch_text(k).to_string(), C_DIM));
                lines.push((format!("packing efficiency {:.1} %", k.packing() * 100.0), GREEN));
                lines.push((
                    match k {
                        Kind::Sc => "pi/6 = (4/3 pi r^3) / (2r)^3",
                        Kind::Bcc => "pi sqrt(3)/8 = 2 (4/3 pi r^3) / a^3",
                        Kind::Fcc => "pi/(3 sqrt(2)) = 4 (4/3 pi r^3) / a^3",
                        Kind::Hcp => "same as fcc: pi/(3 sqrt(2)), c/a = 1.633",
                    }
                    .to_string(),
                    C_DIM,
                ));
            }
            let ttl = if all { "Unit cells".to_string() } else { format!("Unit cell: {}", kinds[0].name()) };
            let ks = kinds.clone();
            created = draw2(s, if all { 0.30 } else { 0.34 }, &cm, &id, &wid, &ttl, &lines, fade, &mut data, |c, d, l, t, look| {
                let mut p = Pen { c, d, cd: *l, t, k: 0, look };
                let (w, h) = (l.w(), l.h());
                let cells: Vec<[f64; 4]> = if all {
                    let (cw, ch) = ((w - 28.0) / 2.0, (h - 120.0) / 2.0);
                    (0..4).map(|k| [14.0 + (k % 2) as f64 * cw, 14.0 + (1 - k / 2) as f64 * ch, 14.0 + (k % 2 + 1) as f64 * cw, 14.0 + (1 - k / 2) as f64 * ch + ch]).collect()
                } else {
                    vec![[14.0, 14.0, w - 14.0, h]]
                };
                for (k, kd) in ks.iter().enumerate() {
                    let cell = cells[k];
                    let rect = if all { [cell[0] + 20.0, cell[1] + 56.0, cell[2] - 20.0, cell[3] - 10.0] } else { [cell[0] + 30.0, cell[1] + 70.0, cell[2] - 30.0, cell[3] - 70.0] };
                    let (atoms, extra) = cell_atoms(*kd);
                    draw_cell(&mut p, rect, *kd == Kind::Hcp, &atoms, &extra, yaw, pitch)?;
                    if all {
                        let (_, total) = count_text(&kd.atoms());
                        p.txt(kd.name(), (cell[0] + cell[2]) / 2.0, cell[1] + 38.0, 22.0, "#e8eaed", "center")?;
                        p.txt(&format!("{} atom{} per cell", total.round(), if total.round() == 1.0 { "" } else { "s" }), (cell[0] + cell[2]) / 2.0, cell[1] + 12.0, 20.0, C_DOWN, "center")?;
                    }
                }
                // legend of the shares
                let mut present: Vec<Site> = vec![];
                for k in &ks {
                    for (_, s_) in k.atoms() {
                        if !present.contains(&s_) {
                            present.push(s_);
                        }
                    }
                }
                let mut x = 28.0;
                let y = if all { h - 84.0 } else { 34.0 };
                for s_ in present {
                    p.circle(x + 10.0, y, 10.0, site_col(s_), 1.0, "#e8eaed", 1.5)?;
                    let tx = format!("{} {}", s_.label(), frac_text(s_));
                    p.txt(&tx, x + 28.0, y, 20.0, "#e8eaed", "left")?;
                    x += 56.0 + tw(&tx, 20.0);
                }
                Ok(())
            })?;
            summary = format!("Unit cell `{id}`: {}", if all { "sc, bcc, fcc, hcp".to_string() } else { kinds[0].name().to_string() });
        }
        "ionic" => {
            let st = a.structure.clone().unwrap_or_else(|| "NaCl".into());
            let ion = Ionic::parse(&st).ok_or_else(|| ToolError(format!("unknown structure `{st}` (NaCl or CsCl)")))?;
            let (cat, an) = ion.ions();
            let (_, zc) = count_text(&cat);
            let (_, za) = count_text(&an);
            let (cn, dist) = nearest([0.5; 3], &an);
            let (rc, ra) = ion.radii();
            let ratio = rc / ra;
            let rule = if ratio >= 0.732 { 8 } else if ratio >= 0.414 { 6 } else { 4 };
            let (cname, aname) = if ion == Ionic::NaCl { ("Na", "Cl") } else { ("Cs", "Cl") };
            data["structure"] = json!(ion.key());
            data["formula_units"] = json!(ion.z());
            data["cations_per_cell"] = json!(zc.round() as u32);
            data["anions_per_cell"] = json!(za.round() as u32);
            data["coordination_number"] = json!(cn);
            data["coordination"] = json!(ion.coordination());
            data["nearest_distance_over_a"] = json!(dist);
            data["radius_ratio"] = json!(ratio);
            data["coordination_from_radius_ratio"] = json!(rule);
            data["cation_sites"] = json!(cat.len());
            data["anion_sites"] = json!(an.len());
            let tex = format!("\\ce{{{}}}", ion.key());
            let mut lines: Vec<(String, &str)> = vec![
                (tex.clone(), TXT),
                (if ion == Ionic::NaCl { "rock salt: Cl- on the fcc sites, Na+ in the gaps".into() } else { "caesium chloride: Cl- on the corners, Cs+ in the middle".to_string() }, C_DIM),
                (format!("{aname}-: {} per cell ({})", za.round() as u32, count_text(&an).0), C_UP),
                (format!("{cname}+: {} per cell ({})", zc.round() as u32, count_text(&cat).0), C_DOWN),
                (format!("{} formula unit{} per cell, Z = {}", ion.z(), if ion.z() == 1 { "" } else { "s" }, ion.z()), GREEN),
                (format!("coordination {}:{} (each ion has {} neighbours of the other kind)", cn, cn, cn), RED),
                (format!("r+/r- = {}/{} = {} (0.414 to 0.732: 6, above: 8)", rc, ra, num(ratio, 2)), C_DIM),
            ];
            lines.truncate(8);
            let (cat2, an2) = (cat.clone(), an.clone());
            let r_c = (rc / ion.edge_pm()) * 0.5;
            let r_a = (ra / ion.edge_pm()) * 0.5;
            let (r_c, r_a) = if ion == Ionic::CsCl { (r_c.min(0.2), r_a.min(0.2)) } else { (r_c, r_a) };
            created = draw2(s, 0.34, &cm, &id, &wid, &format!("\\text{{Ionic lattice: }}{}", tex), &lines, fade, &mut data, |c, d, l, t, look| {
                let mut p = Pen { c, d, cd: *l, t, k: 0, look };
                let (w, h) = (l.w(), l.h());
                let mut atoms: Vec<Atom3> = vec![];
                for (q, _) in &cat2 {
                    atoms.push(Atom3 { pos: centred(*q, false), r: r_c, col: C_NA });
                }
                for (q, _) in &an2 {
                    atoms.push(Atom3 { pos: centred(*q, false), r: r_a, col: C_CL });
                }
                let ctr = centred([0.5; 3], false);
                let (_, dd) = nearest([0.5; 3], &an2);
                let extra: Lines = an2.iter().filter(|(q, _)| ((q[0] - 0.5).powi(2) + (q[1] - 0.5).powi(2) + (q[2] - 0.5).powi(2)).sqrt() - dd < 1e-9).map(|(q, _)| (ctr, centred(*q, false), "#ffffff")).collect();
                draw_cell(&mut p, [24.0, 70.0, w - 24.0, h - 70.0], false, &atoms, &extra, yaw, pitch)?;
                let mut x = 28.0;
                for (nm, col) in [(format!("{cname}+"), C_NA), (format!("{aname}-"), C_CL)] {
                    p.circle(x + 10.0, 34.0, 10.0, col, 1.0, "#e8eaed", 1.5)?;
                    p.txt(&nm, x + 28.0, 34.0, 22.0, "#e8eaed", "left")?;
                    x += 96.0;
                }
                p.line(&[(x + 10.0, 34.0), (x + 50.0, 34.0)], "#ffffff", 4.0)?;
                p.txt(&format!("{} nearest {}-", cn, aname), x + 62.0, 34.0, 20.0, "#e8eaed", "left")?;
                Ok(())
            })?;
            summary = format!("Ionic `{id}`: {} with Z = {} and coordination {cn}:{cn}", ion.key(), ion.z());
        }
        "density" => {
            let st = a.structure.clone().unwrap_or_else(|| "NaCl".into());
            // (name, tex, Z, molar mass, edge pm, kind or ionic)
            let (label, tex, z0, m0, a0, kind, ion) = if let Some(i) = Ionic::parse(&st) {
                (i.key().to_string(), format!("\\ce{{{}}}", i.key()), i.z() as f64, i.molar_mass(), i.edge_pm(), None, Some(i))
            } else {
                match kind_name(&st) {
                    Some(Kind::Sc) => ("sc (Po)".to_string(), "\\ce{Po}".to_string(), 1.0, 208.98, 335.0, Some(Kind::Sc), None),
                    Some(Kind::Bcc) => ("bcc (Fe)".to_string(), "\\ce{Fe}".to_string(), 2.0, 55.845, 287.0, Some(Kind::Bcc), None),
                    Some(Kind::Fcc) => ("fcc (Cu)".to_string(), "\\ce{Cu}".to_string(), 4.0, 63.546, 361.0, Some(Kind::Fcc), None),
                    _ => return Err(ToolError(format!("unknown structure `{st}` for density (sc, bcc, fcc, NaCl or CsCl)"))),
                }
            };
            let (z, m, ap) = (a.z.unwrap_or(z0), a.m.unwrap_or(m0), a.a.unwrap_or(a0));
            let rho = lt::density(z, m, ap);
            let a_cm = ap * 1e-10;
            data["structure"] = json!(label);
            data["z"] = json!(z);
            data["molar_mass"] = json!(m);
            data["a_pm"] = json!(ap);
            data["a_cm"] = json!(a_cm);
            data["avogadro"] = json!(lt::N_A);
            data["density_g_cm3"] = json!(rho);
            data["cell_volume_cm3"] = json!(a_cm.powi(3));
            data["worked_example"] = json!(a.z.is_none() && a.m.is_none() && a.a.is_none());
            let sci = |v: f64| -> String {
                let e = v.abs().log10().floor() as i32;
                format!("{}\\times10^{{{}}}", num(v / 10f64.powi(e), 3), e)
            };
            let steps = [
                ("\\rho=\\frac{Z\\,M}{N_A\\,a^{3}}".to_string(), "#ffffff"),
                (format!("=\\frac{{{}\\times{}}}{{{}\\times({})^{{3}}}}", num(z, 2), num(m, 2), sci(lt::N_A), sci(a_cm)), C_UP),
                (format!("=\\frac{{{}}}{{{}\\times{}}}", num(z * m, 2), sci(lt::N_A), sci(a_cm.powi(3))), C_DOWN),
                (format!("={}\\ \\mathrm{{g\\,cm^{{-3}}}}", num(rho, 2)), GREEN),
            ];
            let mut lines: Vec<(String, &str)> = vec![
                (tex.clone(), TXT),
                (format!("Z = {} per cell", num(z, 2)), C_UP),
                (format!("M = {} g/mol", num(m, 2)), C_UP),
                (format!("a = {} pm = {} cm", num(ap, 1), sci(a_cm).replace("\\times10^{", " x 10^").replace('}', "")), C_DOWN),
                ("N_A = 6.022 x 10^23 per mol".to_string(), C_DIM),
                (format!("density {} g/cm3", num(rho, 2)), GREEN),
            ];
            if a.z.is_none() && a.m.is_none() && a.a.is_none() {
                lines.push(("worked example with measured cell edge".into(), C_DIM));
            }
            let steps2 = steps.clone();
            created = draw2(s, 0.30, &cm, &id, &wid, &format!("\\text{{Density of a crystal: }}{tex}"), &lines, fade, &mut data, |c, d, l, t, look| {
                let mut p = Pen { c, d, cd: *l, t, k: 0, look };
                let (w, h) = (l.w(), l.h());
                // the steps on the left, the cell on the right
                let sw = w * 0.60;
                for (i, (tx, col)) in steps2.iter().enumerate() {
                    let y = h - 110.0 - 100.0 * i as f64;
                    let size = if i == 1 { 24.0 } else { 30.0 };
                    let wd = p.math(tx, 34.0, y, size, col, "left")?;
                    let _ = wd;
                }
                p.txt("M in g/mol, a in cm, N_A in 1/mol", 34.0, 44.0, 20.0, C_DIM, "left")?;
                let (atoms, extra, hex) = match (kind, ion) {
                    (Some(k), _) => {
                        let (a1, e1) = cell_atoms(k);
                        (a1, e1, false)
                    }
                    (_, Some(i)) => {
                        let (cat, an) = i.ions();
                        let (rc, ra) = ((i.radii().0 / i.edge_pm()) * 0.5, (i.radii().1 / i.edge_pm()) * 0.5);
                        let (rc, ra) = if i == Ionic::CsCl { (rc.min(0.2), ra.min(0.2)) } else { (rc, ra) };
                        let mut v: Vec<Atom3> = cat.iter().map(|(q, _)| Atom3 { pos: centred(*q, false), r: rc, col: C_NA }).collect();
                        v.extend(an.iter().map(|(q, _)| Atom3 { pos: centred(*q, false), r: ra, col: C_CL }));
                        (v, vec![], false)
                    }
                    _ => (vec![], vec![], false),
                };
                draw_cell(&mut p, [sw + 10.0, 80.0, w - 20.0, h - 80.0], hex, &atoms, &extra, yaw, pitch)?;
                p.txt(&label, (sw + w - 10.0) / 2.0, 44.0, 22.0, "#e8eaed", "center")?;
                Ok(())
            })?;
            summary = format!("Density `{id}`: {label} rho = {} g/cm3", num(rho, 2));
        }
        _ => {
            let n = a.layers.unwrap_or(6);
            if !(4..=8).contains(&n) {
                return Err(ToolError("layers is 4 to 8".into()));
            }
            let (hcp, ccp) = (lt::stacking(false, n), lt::stacking(true, n));
            data["hcp_sequence"] = json!(hcp);
            data["ccp_sequence"] = json!(ccp);
            data["hcp_repeat"] = json!("AB");
            data["ccp_repeat"] = json!("ABC");
            data["layers"] = json!(n);
            data["coordination"] = json!(12);
            data["packing_efficiency"] = json!(Kind::Hcp.packing());
            data["packing_percent"] = json!(74.0);
            data["same_density"] = json!(true);
            let lines: Vec<(String, &str)> = vec![
                ("close-packed layers".into(), TXT),
                (format!("hcp: {hcp}..."), C_DOWN),
                ("layer 3 sits right over layer 1".into(), C_DIM),
                (format!("ccp: {ccp}..."), C_UP),
                ("layer 4 sits over layer 1".into(), C_DIM),
                ("ccp is the fcc unit cell seen along its body diagonal".into(), C_DIM),
                ("both: coordination number 12".into(), GREEN),
                ("both: packing efficiency 74.0 %".into(), GREEN),
            ];
            created = draw2(s, 0.30, &cm, &id, &wid, "Close packing: ABAB against ABCABC", &lines, fade, &mut data, |c, d, l, t, look| {
                stacks(c, d, l, t, look, n)
            })?;
            summary = format!("Packing `{id}`: hcp {hcp} and ccp {ccp}");
        }
    }
    Ok(Outcome::new(summary).created(created).data(data))
}

/// The two side views of close-packed layers.
fn stacks(c: &mut Ctx, d: &mut Doc, l: &Card, t: f64, look: bool, n: usize) -> Result<()> {
    let mut p = Pen { c, d, cd: *l, t, k: 0, look };
    let (w, h) = (l.w(), l.h());
    let colour = |ch: char| match ch {
        'A' => C_CORNER,
        'B' => C_FACE,
        _ => C_BODY,
    };
    let panel_w = (w - 28.0) / 2.0;
    let avail = h - 150.0;
    // sphere radius from the stack height: layers are 1.633 r apart
    let rad = (avail / (1.633 * (n as f64 - 1.0) + 2.0)).min(panel_w / 9.0).min(46.0);
    let (dz, per) = (1.633 * rad, 3f64.sqrt() * rad);
    for (k, (seq, title, sub)) in [(lt::stacking(false, n), "hcp: ABAB...", "layer 3 over layer 1"), (lt::stacking(true, n), "ccp (fcc): ABCABC...", "layer 4 over layer 1")].iter().enumerate() {
        let x0 = 14.0 + k as f64 * panel_w;
        let xc = x0 + panel_w / 2.0;
        let base = 60.0 + rad;
        // dashed guides through the A layers
        let xa = xc - per * 1.5;
        let top = base + dz * (n as f64 - 1.0) + rad + 6.0;
        p.line(&[(xa, base - rad - 6.0), (xa, top)], "#ffffff", 1.0)?;
        for (j, ch) in seq.chars().enumerate() {
            let shift = match ch {
                'A' => 0.0,
                'B' => 1.0 / 3.0,
                _ => 2.0 / 3.0,
            } * per;
            let y = base + j as f64 * dz;
            for i in 0..4 {
                let x = xc - per * 1.5 + i as f64 * per + shift;
                p.ball_col(x, y, rad, colour(ch))?;
            }
            p.txt(&ch.to_string(), x0 + 30.0, y, 26.0, colour(ch), "center")?;
        }
        p.txt(title, xc, h - 88.0, 26.0, "#e8eaed", "center")?;
        p.txt(sub, xc, 28.0, 20.0, C_DIM, "center")?;
    }
    Ok(())
}
