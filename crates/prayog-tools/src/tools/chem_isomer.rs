//! Chemistry toolset: `chem_isomer`. Four modes: `structural` (chain, position and functional-group isomers of a formula, as skeletal
//! formulas with IUPAC names), `geometric` (cis/trans and E/Z with CIP priorities and the blocked rotation), `optical` (a chiral
//! centre, two mirror-image 3D models with a mirror plane, wedge/dash drawings and R/S labels) and `conformers` (Newman projections with
//! the energy against the dihedral angle, and the cyclohexane chair with axial and equatorial bonds). The maths lives in
//! `crate::chemistry::organic`.
use super::chem_card::*;
use super::chem_molecule::{draw2, draw3d, Ball3, Pen};
use super::chem_plot::*;
use super::chem_skel::*;
use super::physics_gauss::fin;
use crate::chemistry::organic as og;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::session::Session;
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("chem_isomer", "chemistry", 2, "Isomerism, `mode` structural | geometric | optical | conformers. `structural` (default): every constitutional isomer of a `formula` (C4H10 gives 2, C5H12 3, C6H14 5, C3H8O 3, C2H6O 2; alkanes and saturated alcohols/ethers) as skeletal formulas side by side with their IUPAC names and how each differs from the first (chain, position or functional-group isomer). `geometric`: `molecule` but-2-ene (default), 1,2-dichloroethene or 1-bromo-2-chloroethene as the cis (Z) and trans (E) forms, the CIP priority 1 and 2 on each carbon of the C=C, a line joining the two priority-1 groups (same side = Z, opposite = E) and the blocked rotation about the double bond. `optical`: `molecule` 2-butanol (default), alanine, lactic acid or any SMILES with one chiral centre: the centre marked with *, two mirror-image 3D tetrahedral models either side of a mirror plane with the CIP priorities 1 to 4, the wedge/dash drawings, and the (R) and (S) labels (lowest priority pointing away, 1 to 2 to 3 clockwise = R). `conformers`: `molecule` ethane (default) or butane as staggered and eclipsed Newman projections (butane: anti and fully eclipsed) above the energy against dihedral angle curve (ethane staggered minimum at 60 degrees, barrier 12.1 kJ/mol; butane anti 0, gauche 3.8, eclipsed 16 and 19), or cyclohexane as two chairs (ring flip) with the axial hydrogens in cyan, the equatorial ones in amber and one substituent going from axial to equatorial. 2.5D card look and `style: \"flat\"`. Returns the isomer names and counts, the E/Z labels, the R/S labels, the chiral centre and the energies as `data`.", IsoArgs, r#"{"id":"iso","mode":"structural","formula":"C4H10"}"#, chem_isomer)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IsoArgs {
    /// Id prefix (default `iso`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `structural` (default), `geometric`, `optical` or `conformers`.
    pub mode: Option<String>,
    /// structural: molecular formula, e.g. `C4H10`, `C3H8O` (default `C4H10`).
    pub formula: Option<String>,
    /// geometric: `but-2-ene`, `1,2-dichloroethene`, `1-bromo-2-chloroethene`. optical: `2-butanol`, `alanine`, `lactic acid` or a SMILES. conformers: `ethane`, `butane`, `cyclohexane`.
    pub molecule: Option<String>,
    /// optical and cyclohexane: turn about the vertical axis in degrees.
    pub yaw: Option<f64>,
    /// optical and cyclohexane: tilt in degrees, looking down from above.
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

const AMBER: &str = "#ffd166";
const CYAN: &str = "#4dd0e1";
/// The carbon that carries the substituent: one of the two front carbons in the default view.
const CHAIR_MARK: usize = 4;
const PINK: &str = "#ff7eb6";

fn chem_isomer(s: &mut Session, a: IsoArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "iso".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let hold = fin(a.hold.unwrap_or(5.0), "hold")?;
    if hold <= 0.0 {
        return Err(ToolError("hold must be positive".into()));
    }
    let mode = a.mode.clone().unwrap_or_else(|| "structural".into()).to_lowercase();
    if !["structural", "geometric", "optical", "conformers"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (`structural`, `geometric`, `optical` or `conformers`)")));
    }
    if a.formula.is_some() && mode != "structural" {
        return Err(ToolError("formula is for mode `structural` only".into()));
    }
    if a.molecule.is_some() && mode == "structural" {
        return Err(ToolError("molecule is for the other modes: `structural` takes a `formula`".into()));
    }
    if a.yaw.is_some() || a.pitch.is_some() {
        if mode != "optical" && !(mode == "conformers" && a.molecule.as_deref().is_some_and(|m| m.to_lowercase() == "cyclohexane")) {
            return Err(ToolError("yaw and pitch are for mode `optical` and the cyclohexane chair".into()));
        }
        for (v, w) in [(a.yaw, "yaw"), (a.pitch, "pitch")] {
            if let Some(x) = v {
                fin(x, w)?;
            }
        }
    }
    let cm = Common { wid: &wid, hold, rect: a.rect, size: a.size, style: &a.style, start: a.start };
    let fade = a.fade_out.unwrap_or(false);
    let mut data = json!({"mode": mode});
    let (created, summary) = match mode.as_str() {
        "structural" => structural(s, &a, &id, &wid, &cm, fade, &mut data)?,
        "geometric" => geometric(s, &a, &id, &wid, &cm, fade, &mut data)?,
        "optical" => optical(s, &a, &id, &wid, &cm, fade, &mut data)?,
        _ => conformers(s, &a, &id, &wid, &cm, fade, &mut data)?,
    };
    Ok(Outcome::new(summary).created(created).data(data))
}

type Done = (Vec<String>, String);
type Bonds<'a> = Vec<(f64, &'a str)>;
type Chair = (Vec<Ball3>, Vec<(usize, usize, u8)>, usize, usize);

// ------------------------------------------------------------------ structural

fn structural(s: &mut Session, a: &IsoArgs, id: &str, wid: &str, cm: &Common, fade: bool, data: &mut serde_json::Value) -> Result<Done> {
    let formula = a.formula.clone().unwrap_or_else(|| "C4H10".into());
    let isos = og::isomers(&formula).map_err(ToolError)?;
    if isos.len() > 6 {
        return Err(ToolError(format!("{formula} has {} isomers: at most 6 are drawn (try C4H10, C5H12, C6H14, C3H8O, C2H6O)", isos.len())));
    }
    let n = isos.len();
    let rel: Vec<String> = isos.iter().enumerate().map(|(i, x)| if i == 0 { x.class.to_string() } else { og::relation(&isos[0], x).to_string() }).collect();
    data["formula"] = json!(formula);
    data["count"] = json!(n);
    data["names"] = json!(isos.iter().map(|x| x.name.clone()).collect::<Vec<_>>());
    data["isomers"] = json!(isos.iter().zip(&rel).map(|(x, r)| json!({"name": x.name, "class": x.class, "relation": r})).collect::<Vec<_>>());
    let ftex = format!("\\ce{{{formula}}}");
    let mut lines: Vec<(String, &str)> = vec![(ftex.clone(), TXT), (format!("{n} isomers"), AMBER), ("same formula, different structure".into(), C_DIM)];
    for (x, r) in isos.iter().zip(&rel).skip(1) {
        lines.push((format!("{}: {r}", x.name), CYAN));
    }
    let ttl = format!("\\text{{Structural isomers of }}{ftex}");
    let created = draw2(s, 0.30, cm, id, wid, &ttl, &lines, fade, data, |c, d, l, t, look| {
        let mut p = Pen { c, d, cd: *l, t, k: 0, look };
        let (w, h) = (l.w(), l.h());
        let cols = if n <= 3 { n } else if n == 4 { 2 } else { 3 };
        let rows = n.div_ceil(cols);
        let (cw, ch) = ((w - 28.0) / cols as f64, (h - 78.0) / rows as f64);
        for (k, iso) in isos.iter().enumerate() {
            let (cx, row) = (k % cols, k / cols);
            let x0 = 14.0 + cx as f64 * cw;
            let y1 = h - 70.0 - row as f64 * ch;
            let y0 = y1 - ch;
            let sk = Skel::from_g(&iso.g, &layout(&iso.g));
            draw_skel(&mut p, &sk, [x0 + 8.0, y0 + 62.0, x0 + cw - 8.0, y1 - 4.0], 24.0, 16.0, 62.0)?;
            p.txt(&iso.name, x0 + cw / 2.0, y0 + 40.0, 22.0, "#ffffff", "center")?;
            p.txt(&rel[k], x0 + cw / 2.0, y0 + 16.0, 20.0, C_DIM, "center")?;
        }
        Ok(())
    })?;
    Ok((created, format!("Isomers `{id}`: {n} isomers of {formula}")))
}

// ------------------------------------------------------------------ geometric

struct GeoSpec {
    key: &'static str,
    aliases: &'static [&'static str],
    z: &'static str,
    e: &'static str,
}

const GEO: [GeoSpec; 3] = [
    GeoSpec { key: "but-2-ene", aliases: &["2-butene", "butene", "but-2-ene"], z: "C/C=C\\C", e: "C/C=C/C" },
    GeoSpec { key: "1,2-dichloroethene", aliases: &["dichloroethene", "1,2-dichloroethylene", "1,2-dichloroethene"], z: "Cl/C=C\\Cl", e: "Cl/C=C/Cl" },
    GeoSpec { key: "1-bromo-2-chloroethene", aliases: &["bromochloroethene", "1-bromo-2-chloroethene"], z: "Br/C=C\\Cl", e: "Br/C=C/Cl" },
];

fn geometric(s: &mut Session, a: &IsoArgs, id: &str, wid: &str, cm: &Common, fade: bool, data: &mut serde_json::Value) -> Result<Done> {
    let q = a.molecule.clone().unwrap_or_else(|| "but-2-ene".into()).trim().to_lowercase();
    let spec = GEO.iter().find(|g| g.aliases.contains(&q.as_str())).ok_or_else(|| ToolError(format!("unknown molecule `{q}` for geometric isomers (but-2-ene, 1,2-dichloroethene, 1-bromo-2-chloroethene)")))?;
    struct Form {
        name: String,
        ez: char,
        ct: &'static str,
        same: bool,
        ends: Vec<[(String, u8); 2]>,
    }
    let mut forms: Vec<Form> = vec![];
    for sm in [spec.z, spec.e] {
        let g = og::parse(sm).map_err(ToolError)?;
        let db = og::double_bonds(&g).into_iter().next().ok_or_else(|| ToolError("internal: no stereo double bond".into()))?;
        let base = og::iupac(&g).map_err(ToolError)?.name;
        let mut ends = vec![];
        for (c, other, top) in [(db.a, db.b, db.top.0), (db.b, db.a, db.top.1)] {
            let heavy = g.nb(c).into_iter().map(|x| x.0).find(|&x| x != other).ok_or_else(|| ToolError("internal: bare double bond".into()))?;
            let top_is_heavy = top == Some(heavy) || top.is_none();
            let (hl, ll) = (cond(&g, heavy, c), "H".to_string());
            ends.push(if top_is_heavy { [(hl, 1), (ll, 2)] } else { [(ll, 1), (hl, 2)] });
        }
        forms.push(Form { name: format!("({})-{base}", db.ez()), ez: db.ez(), ct: db.cis_trans(), same: db.same_side, ends });
    }
    data["molecule"] = json!(spec.key);
    data["rotation_restricted"] = json!(true);
    data["isomers"] = json!(forms.iter().map(|f| json!({"name": f.name, "ez": f.ez.to_string(), "cis_trans": f.ct, "same_side": f.same, "priority_1": f.ends.iter().map(|e| e[0].0.clone()).collect::<Vec<_>>()})).collect::<Vec<_>>());
    let ttl = format!("Geometric isomers of {}", spec.key);
    let mut lines: Vec<(String, &str)> = vec![];
    for f in &forms {
        lines.push((format!("{} = {}", f.name, f.ct), AMBER));
    }
    lines.extend([
        ("1 = higher CIP priority (higher atomic number)".to_string(), CYAN),
        ("priority 1 groups on the same side: Z".to_string(), GREEN),
        ("on opposite sides: E".to_string(), GREEN),
        ("the pi bond stops rotation, so cis and trans do not interconvert".to_string(), RED),
    ]);
    let created = draw2(s, 0.30, cm, id, wid, &ttl, &lines, fade, data, |c, d, l, t, look| {
        let mut p = Pen { c, d, cd: *l, t, k: 0, look };
        let (w, h) = (l.w(), l.h());
        let pw = (w - 28.0 - 190.0) / 2.0;
        for (k, f) in forms.iter().enumerate() {
            let x0 = 14.0 + k as f64 * (pw + 190.0);
            // atoms: 0, 1 the carbons, 2 and 3 the groups of the left carbon (priority 1 up), 4 and 5 of the right carbon
            let up_b = if f.same { 1.0 } else { -1.0 };
            let xy = vec![(-0.6, 0.0), (0.6, 0.0), (-1.3, 0.85), (-1.3, -0.85), (1.3, 0.85 * up_b), (1.3, -0.85 * up_b)];
            let mut sk = Skel { el: vec!["C".into(); 6], lab: vec![None; 6], h: vec![0; 6], xy, bonds: vec![(0, 1, 2), (0, 2, 1), (0, 3, 1), (1, 4, 1), (1, 5, 1)], wedge: vec![], hot: vec![], dash: vec![] };
            for (j, (end, slot)) in [(0, 2), (0, 3), (1, 4), (1, 5)].iter().map(|&(e, sl)| (e, sl)).enumerate() {
                let (txt, _) = &f.ends[end][j % 2];
                sk.lab[slot] = Some(format!("\\ce{{{txt}}}"));
                sk.el[slot] = if txt == "H" { "H".into() } else if txt.starts_with("Cl") { "Cl".into() } else if txt.starts_with("Br") { "Br".into() } else { "C".into() };
            }
            let rect = [x0, 96.0, x0 + pw, h - 70.0];
            let dr = draw_skel(&mut p, &sk, rect, 26.0, 40.0, 90.0)?;
            // priority chips outside each group and the line joining the two priority-1 groups
            for (end, slot_top, slot_low) in [(0usize, 2usize, 3usize), (1, 4, 5)] {
                for (j, slot) in [slot_top, slot_low].into_iter().enumerate() {
                    let pr = f.ends[end][j].1;
                    let q = dr.pos[slot];
                    let c = dr.pos[end];
                    let (dx, dy) = (q.0 - c.0, q.1 - c.1);
                    let l = dx.hypot(dy).max(1e-6);
                    p.txt(&pr.to_string(), q.0 + dx / l * 44.0 + if dx < 0.0 { -8.0 } else { 8.0 }, q.1 + dy / l * 30.0, 22.0, if pr == 1 { AMBER } else { CYAN }, "center")?;
                }
            }
            // the line joining the two priority 1 groups (slots 2 and 4)
            let (q0, q1) = (dr.pos[2], dr.pos[4]);
            let l = (q1.0 - q0.0).hypot(q1.1 - q0.1).max(1.0);
            let (ux, uy) = ((q1.0 - q0.0) / l, (q1.1 - q0.1) / l);
            p.line(&[(q0.0 + ux * 46.0, q0.1 + uy * 30.0), (q1.0 - ux * 46.0, q1.1 - uy * 30.0)], AMBER, 2.0)?;
            let (ez_col, ez) = (GREEN, f.ez);
            p.txt(&format!("({ez})"), x0 + pw / 2.0, 66.0, 28.0, ez_col, "center")?;
            p.txt(&format!("{}, {}", f.name.split_once(')').map(|x| x.1.trim_start_matches('-')).unwrap_or(""), f.ct), x0 + pw / 2.0, 36.0, 22.0, "#ffffff", "center")?;
        }
        // the blocked rotation between the panels
        let cx = 14.0 + pw + 95.0;
        let cy = h / 2.0 - 10.0;
        p.arrow((cx - 40.0, cy + 10.0), (cx + 40.0, cy + 10.0), C_DIM)?;
        p.arrow((cx + 40.0, cy - 10.0), (cx - 40.0, cy - 10.0), C_DIM)?;
        p.line(&[(cx - 18.0, cy + 26.0), (cx + 18.0, cy - 26.0)], RED, 5.0)?;
        p.line(&[(cx - 18.0, cy - 26.0), (cx + 18.0, cy + 26.0)], RED, 5.0)?;
        p.txt("no rotation", cx, cy - 52.0, 20.0, RED, "center")?;
        p.txt("(pi bond)", cx, cy - 76.0, 20.0, RED, "center")?;
        Ok(())
    })?;
    Ok((created, format!("Geometric isomers `{id}`: {}", spec.key)))
}

// ------------------------------------------------------------------ optical

/// Slots of the four groups on a tetrahedron, x right, y up, z toward the viewer: two in the page, one wedge, one dash.
const SLOT: [[f64; 3]; 4] = [[-0.82, 0.58, 0.0], [0.82, 0.58, 0.0], [-0.3, -0.58, 0.82], [0.3, -0.58, -0.82]];

fn optical(s: &mut Session, a: &IsoArgs, id: &str, wid: &str, cm: &Common, fade: bool, data: &mut serde_json::Value) -> Result<Done> {
    let q = a.molecule.clone().unwrap_or_else(|| "2-butanol".into()).trim().to_string();
    let (smiles, shown): (String, Option<&str>) = match q.to_lowercase().as_str() {
        "2-butanol" | "butan-2-ol" | "butanol" => ("CC(O)CC".into(), Some("butan-2-ol")),
        "alanine" => ("CC(N)C(=O)O".into(), Some("alanine")),
        "lactic acid" | "lactic" => ("CC(O)C(=O)O".into(), Some("lactic acid")),
        _ => (q.clone(), None),
    };
    let g = og::parse(&smiles).map_err(|e| ToolError(format!("`{q}` is not a known molecule or a SMILES ({e})")))?;
    let cs = og::chiral_centres(&g);
    if cs.len() != 1 {
        return Err(ToolError(format!("{} chiral centres in `{q}`: optical mode draws a molecule with exactly one (2-butanol, alanine, lactic acid)", cs.len())));
    }
    let c = cs[0];
    let name = match shown {
        Some(n) => n.to_string(),
        None => og::iupac(&g).map(|n| n.name).unwrap_or_else(|_| q.clone()),
    };
    let order = og::cip_order(&g, c);
    let groups: Vec<(String, String)> = order.iter().map(|o| match o { Some(j) => (cond(&g, *j, c), g.el[*j].clone()), None => ("H".to_string(), "H".to_string()) }).collect();
    // left model: R (1 to 2 to 3 clockwise with 4 away); the right model is its mirror image
    let mut slots: Vec<[f64; 3]> = SLOT.to_vec();
    if og::rs_from_positions([slots[0], slots[1], slots[2], slots[3]]) != 'R' {
        slots.swap(0, 1);
    }
    let rs_left = og::rs_from_positions([slots[0], slots[1], slots[2], slots[3]]);
    let mir: Vec<[f64; 3]> = slots.iter().map(|v| [-v[0], v[1], v[2]]).collect();
    let rs_right = og::rs_from_positions([mir[0], mir[1], mir[2], mir[3]]);
    let names = [format!("({rs_left})-{name}"), format!("({rs_right})-{name}")];
    data["molecule"] = json!(name);
    data["smiles"] = json!(smiles);
    data["chiral_centre"] = json!(c);
    data["chiral_centres"] = json!(1);
    data["priorities"] = json!(groups.iter().map(|x| x.0.clone()).collect::<Vec<_>>());
    data["enantiomers"] = json!([{"rs": rs_left.to_string(), "name": names[0]}, {"rs": rs_right.to_string(), "name": names[1]}]);
    data["mirror_images"] = json!(true);
    let mut lines: Vec<(String, &str)> = vec![(format!("{name} (chiral)"), TXT), ("* = chiral centre: four different groups".into(), AMBER)];
    for (k, gr) in groups.iter().enumerate() {
        lines.push((format!("{}: {}", k + 1, gr.0), CYAN));
    }
    lines.extend([
        ("lowest priority (4) pointing away: 1 to 2 to 3 clockwise = R, anticlockwise = S".into(), C_DIM),
        (format!("{} and {} are mirror images that cannot be superposed", names[0], names[1]), GREEN),
    ]);
    let (yaw, pitch) = (a.yaw.unwrap_or(32.0), a.pitch.unwrap_or(14.0));
    let ttl = format!("Optical isomers: {name}");
    let created = draw2(s, 0.30, cm, id, wid, &ttl, &lines, fade, data, |cx, d, l, t, look| {
        let mut p = Pen { c: cx, d, cd: *l, t, k: 0, look };
        let (w, h) = (l.w(), l.h());
        let split = h * 0.40;
        // 3D models: the view frame has x right, y away from the viewer, z up
        let blen = 1.5;
        let off = 2.8;
        let vf = |v: [f64; 3], dx: f64| [dx + v[0] * blen, -v[2] * blen, v[1] * blen];
        let mut balls: Vec<Ball3> = vec![];
        let mut sticks = vec![];
        for (m, (sl, dx)) in [(&slots, -off), (&mir, off)].into_iter().enumerate() {
            let base = balls.len();
            balls.push(Ball3 { pos: [dx, 0.0, 0.0], sym: "C".into(), r: 0.40 });
            for k in 0..4 {
                let sym = groups[k].1.as_str();
                let r = if sym == "H" { 0.26 } else { 0.38 };
                balls.push(Ball3 { pos: vf(sl[k], dx), sym: sym.into(), r });
                sticks.push((base, base + 1 + k, 1u8));
            }
            let _ = m;
        }
        let plane: Vec<[f64; 3]> = vec![[0.0, -2.1, -2.0], [0.0, 2.1, -2.0], [0.0, 2.1, 2.0], [0.0, -2.1, 2.0]];
        let rect = [14.0 + 20.0, split + 24.0, w - 34.0, h - 118.0];
        let (scr, sc) = draw3d(&mut p, &balls, &sticks, &plane, rect, yaw, pitch)?;
        for m in 0..2 {
            let base = m * 5;
            let cpos = scr[base];
            for k in 0..4 {
                let q = scr[base + 1 + k];
                let (dx, dy) = (q.0 - cpos.0, q.1 - cpos.1);
                let l = dx.hypot(dy).max(1e-6);
                let r = if groups[k].1 == "H" { 0.26 } else { 0.38 } * sc;
                let tex = format!("\\text{{{} }}\\ce{{{}}}", k + 1, groups[k].0);
                if k < 2 {
                    p.math(&tex, q.0, q.1 + r + 24.0, 24.0, "#ffffff", "center")?;
                } else {
                    let (lx, ly) = (q.0 + dx / l * (r + 8.0), q.1 + dy / l * (r + 8.0));
                    p.math(&tex, lx + if dx < 0.0 { -2.0 } else { 2.0 }, ly, 24.0, "#ffffff", if dx < 0.0 { "right" } else { "left" })?;
                }
            }
            // the chiral centre mark
            txt(p.c, p.d, &p.cd, &format!("star{}", m + 1), "*", cpos.0 + 14.0, cpos.1 + 0.40 * sc + 14.0, 40.0, RED, "center", p.t)?;
            let (rs, nm) = if m == 0 { (rs_left, &names[0]) } else { (rs_right, &names[1]) };
            p.txt(&format!("({rs})"), cpos.0, h - 92.0, 34.0, if m == 0 { AMBER } else { CYAN }, "center")?;
            let _ = nm;
        }
        let mid = (scr[0].0 + scr[5].0) / 2.0;
        p.txt("mirror plane", mid, split + 8.0, 20.0, C_DIM, "center")?;
        // wedge and dash drawings
        for m in 0..2 {
            let sl = if m == 0 { &slots } else { &mir };
            let x0 = 14.0 + m as f64 * (w - 28.0) / 2.0;
            let mut sk = Skel { el: vec!["C".into()], lab: vec![None], h: vec![0], xy: vec![(0.0, 0.0)], bonds: vec![], wedge: vec![], hot: vec![], dash: vec![] };
            for k in 0..4 {
                sk.el.push(groups[k].1.clone());
                sk.lab.push(Some(format!("\\ce{{{}}}", groups[k].0)));
                sk.h.push(0);
                sk.xy.push((sl[k][0] * 1.3, sl[k][1] * 1.3));
                sk.bonds.push((0, k + 1, 1));
                if sl[k][2] > 0.1 {
                    sk.wedge.push((0, k + 1, 1));
                } else if sl[k][2] < -0.1 {
                    sk.wedge.push((0, k + 1, -1));
                }
            }
            let dr = draw_skel(&mut p, &sk, [x0 + 20.0, 40.0, x0 + (w - 28.0) / 2.0 - 20.0, split - 8.0], 24.0, 36.0, 95.0)?;
            txt(p.c, p.d, &p.cd, &format!("star{}", m + 3), "*", dr.pos[0].0 + 4.0, dr.pos[0].1 + 20.0, 40.0, RED, "center", p.t)?;
            let tag = if m == 0 { names[0].clone() } else { names[1].clone() };
            p.txt(&tag, x0 + (w - 28.0) / 4.0, 20.0, 20.0, C_DIM, "center")?;
        }
        Ok(())
    })?;
    Ok((created, format!("Optical isomers `{id}`: {} and {}", names[0], names[1])))
}

// ------------------------------------------------------------------ conformers

/// A Newman projection centred at `(cx, cy)`: the front carbon's bonds meet at the centre, the back carbon's start at the circle.
#[allow(clippy::too_many_arguments)]
fn newman(p: &mut Pen, cx: f64, cy: f64, rr: f64, front: &[(f64, &str)], back: &[(f64, &str)], draw_off: f64, far: f64) -> Result<()> {
    let ring: Vec<(f64, f64)> = (0..=48).map(|i| (cx + rr * (i as f64 * std::f64::consts::TAU / 48.0).cos(), cy + rr * (i as f64 * std::f64::consts::TAU / 48.0).sin())).collect();
    p.line(&ring, "#e8eaed", 3.0)?;
    let len = rr * 1.75;
    for (items, col, is_front) in [(back, AMBER, false), (front, CYAN, true)] {
        for (ang, lab) in items {
            let a = (ang + if is_front { 0.0 } else { draw_off }).to_radians();
            let (ux, uy) = (a.cos(), a.sin());
            let s0 = if is_front { 0.0 } else { rr };
            p.line(&[(cx + ux * s0, cy + uy * s0), (cx + ux * len, cy + uy * len)], col, 4.0)?;
            let fr = if is_front { 0.0 } else { far };
            p.math(&format!("\\ce{{{lab}}}"), cx + ux * (len + 20.0 + fr), cy + uy * (len + 16.0 + fr), 22.0, col, "center")?;
        }
    }
    Ok(())
}

fn min_angle(f: impl Fn(f64) -> f64) -> f64 {
    (0..=360).map(|d| d as f64).min_by(|a, b| f(*a).partial_cmp(&f(*b)).unwrap()).unwrap_or(0.0)
}

fn conformers(s: &mut Session, a: &IsoArgs, id: &str, wid: &str, cm: &Common, fade: bool, data: &mut serde_json::Value) -> Result<Done> {
    let q = a.molecule.clone().unwrap_or_else(|| "ethane".into()).trim().to_lowercase();
    match q.as_str() {
        "ethane" | "butane" => {}
        "cyclohexane" => return chair(s, a, id, wid, cm, fade, data),
        _ => return Err(ToolError(format!("unknown molecule `{q}` for conformers (ethane, butane, cyclohexane)"))),
    }
    let ethane = q == "ethane";
    let e = |phi: f64| if ethane { og::ethane_energy(phi) } else { og::butane_energy(phi) };
    let max_e = (0..=360).map(|d| e(d as f64)).fold(0.0, f64::max);
    let min_deg = min_angle(e);
    // the two pictured forms: (dihedral, name)
    let pics: [(f64, &str); 2] = if ethane { [(60.0, "staggered"), (0.0, "eclipsed")] } else { [(180.0, "anti (staggered)"), (0.0, "eclipsed (syn)")] };
    data["molecule"] = json!(q);
    data["staggered_min_deg"] = json!(min_deg);
    data["barrier_kj_mol"] = json!((max_e * 10.0).round() / 10.0);
    data["energies"] = json!(pics.iter().map(|(phi, n)| json!({"form": n, "dihedral": phi, "kj_mol": (e(*phi) * 10.0).round() / 10.0})).collect::<Vec<_>>());
    if !ethane {
        data["gauche_kj_mol"] = json!((og::butane_energy(60.0) * 10.0).round() / 10.0);
    }
    let mut lines: Vec<(String, &str)> = vec![(if ethane { "\\ce{C2H6}" } else { "\\ce{C4H10}" }.to_string(), TXT)];
    lines.push((format!("lowest energy at {min_deg:.0} degrees"), GREEN));
    lines.push((format!("highest at {:.1} kJ/mol", max_e), RED));
    lines.push(("front carbon bonds in cyan, back carbon in amber".into(), C_DIM));
    if ethane {
        lines.push(("eclipsed: H on H repel; staggered: 12 kJ/mol lower".into(), AMBER));
    } else {
        lines.push(("anti 0, gauche 3.8, eclipsed 16, syn 19 kJ/mol".into(), AMBER));
    }
    let ttl = format!("Conformers of {q}");
    let created = draw2(s, 0.30, cm, id, wid, &ttl, &lines, fade, data, |c, d, l, t, look| {
        let mut p = Pen { c, d, cd: *l, t, k: 0, look };
        let (w, h) = (l.w(), l.h());
        let rr = 44.0;
        for (k, (phi, nm)) in pics.iter().enumerate() {
            let cx = 14.0 + (w - 28.0) * (0.25 + 0.5 * k as f64);
            let cy = h - 70.0 - 112.0;
            let (f, b): (Bonds, Bonds) = if ethane {
                (vec![(90.0, "H"), (210.0, "H"), (330.0, "H")], vec![(90.0, "H"), (210.0, "H"), (330.0, "H")])
            } else {
                (vec![(90.0, "CH3"), (210.0, "H"), (330.0, "H")], vec![(90.0, "CH3"), (210.0, "H"), (330.0, "H")])
            };
            // the back carbon is turned by the dihedral angle; exactly eclipsed bonds are drawn a little apart so both show
            let (off, apart) = (*phi, if phi.rem_euclid(120.0) < 1e-9 || (!ethane && *phi < 1.0) { if ethane { 13.0 } else { 30.0 } } else { 0.0 });
            newman(&mut p, cx, cy, rr, &f, &b, off + apart, if ethane { 0.0 } else { 10.0 })?;
            p.txt(&format!("{nm}, {} degrees", phi), cx, cy - 128.0, 20.0, "#ffffff", "center")?;
        }
        // energy against dihedral angle
        let (xt, _) = ticks(360.0, 6.0);
        let (yt, _) = ticks(max_e * 1.1, 4.0);
        let ymax = yt.last().map(|v| v.0).unwrap_or(max_e).max(max_e * 1.02);
        let plot = Plot { x0: 96.0, y0: 78.0, x1: w - 40.0, y1: h - 372.0, xr: (0.0, 360.0), yr: (0.0, ymax) };
        axes(p.c, p.d, &p.cd, "pl", &plot, "dihedral angle (degrees)", "energy (kJ/mol)", &xt, &yt, p.t)?;
        curve(p.c, p.d, &p.cd, "plc", &plot, &sample(e, 0.0, 360.0, 180), CYAN, 3.5, false, p.t)?;
        let ly = plot.y1 + 24.0;
        for (k, (phi, nm)) in pics.iter().enumerate() {
            let pt = plot.px(*phi, e(*phi));
            let col = if k == 0 { GREEN } else { RED };
            p.dot(pt.0, pt.1, 7.0, col)?;
            let lx = 330.0 + k as f64 * 240.0;
            p.dot(lx, ly, 7.0, col)?;
            p.txt(&format!("{} {} kJ/mol", nm.split(' ').next().unwrap_or(""), num(e(*phi), 1)), lx + 16.0, ly, 20.0, "#ffffff", "left")?;
        }
        Ok(())
    })?;
    Ok((created, format!("Conformers `{id}`: {q}")))
}

// ------------------------------------------------------------------ cyclohexane

/// Balls and sticks of one chair: the six carbons, 12 hydrogens and the sticks; `flip` turns the ring over. The marked hydrogen on
/// the first carbon is the one that is axial before the flip.
fn chair_model(flip: bool) -> Chair {
    let mark = CHAIR_MARK;
    let (rho, dz) = (1.45, 0.26);
    let mut balls = vec![];
    let mut sticks = vec![];
    let (mut ax, mut eq) = (0, 0);
    for k in 0..6 {
        let a = (60.0 * k as f64).to_radians();
        let s = if k % 2 == 0 { 1.0 } else { -1.0 } * if flip { -1.0 } else { 1.0 };
        balls.push(Ball3 { pos: [rho * a.cos(), rho * a.sin(), s * dz], sym: "C".into(), r: 0.34 });
    }
    for k in 0..6 {
        sticks.push((k, (k + 1) % 6, 1u8));
    }
    for k in 0..6 {
        let c = balls[k].pos;
        let s = c[2].signum();
        let a = (60.0 * k as f64).to_radians();
        let axial = [c[0], c[1], c[2] + s * 1.09];
        let rd = [a.cos() * 0.94, a.sin() * 0.94, -s * 0.33];
        let n = (rd[0] * rd[0] + rd[1] * rd[1] + rd[2] * rd[2]).sqrt();
        let equat = [c[0] + rd[0] / n * 1.09, c[1] + rd[1] / n * 1.09, c[2] + rd[2] / n * 1.09];
        // the marked group: axial on C1 before the flip, equatorial after it
        let (sa, se) = if k == mark && !flip { ("H_x", "H_eq") } else if k == mark { ("H_ax", "H_x") } else { ("H_ax", "H_eq") };
        for (pos, sym) in [(axial, sa), (equat, se)] {
            balls.push(Ball3 { pos, sym: sym.into(), r: 0.22 });
            sticks.push((k, balls.len() - 1, 1));
            if sym == "H_ax" || sym == "H_x" && pos == axial {
                ax += 1;
            } else {
                eq += 1;
            }
        }
    }
    (balls, sticks, ax, eq)
}

fn chair(s: &mut Session, a: &IsoArgs, id: &str, wid: &str, cm: &Common, fade: bool, data: &mut serde_json::Value) -> Result<Done> {
    let (b0, s0, ax, eq) = chair_model(false);
    data["molecule"] = json!("cyclohexane");
    data["axial"] = json!(ax);
    data["equatorial"] = json!(eq);
    data["ring_flip"] = json!(true);
    let lines: Vec<(String, &str)> = vec![
        ("\\ce{C6H12}".to_string(), TXT),
        (format!("{ax} axial hydrogens (cyan): up or down"), CYAN),
        (format!("{eq} equatorial hydrogens (amber): outward"), AMBER),
        ("ring flip: axial becomes equatorial and back".into(), PINK),
        ("bulky groups prefer equatorial (less crowding)".into(), GREEN),
    ];
    let (yaw, pitch) = (a.yaw.unwrap_or(78.0), a.pitch.unwrap_or(12.0));
    let created = draw2(s, 0.30, cm, id, wid, "Chair cyclohexane", &lines, fade, data, |c, d, l, t, look| {
        let mut p = Pen { c, d, cd: *l, t, k: 0, look };
        let (w, h) = (l.w(), l.h());
        let (b1, s1, _, _) = chair_model(true);
        // two chairs side by side, each as large as the card allows; viewed from the side so the axial bonds are vertical and the
        // equatorial ones lie roughly in the ring plane. The substituent is on a front carbon in both.
        let half = (w - 28.0) / 2.0;
        draw3d(&mut p, &b0, &s0, &[], [18.0, 96.0, 14.0 + half - 6.0, h - 70.0], yaw, pitch)?;
        draw3d(&mut p, &b1, &s1, &[], [14.0 + half + 6.0, 96.0, w - 18.0, h - 70.0], yaw, pitch)?;
        p.arrow((14.0 + half - 18.0, 84.0), (14.0 + half + 18.0, 84.0), PINK)?;
        p.arrow((14.0 + half + 18.0, 66.0), (14.0 + half - 18.0, 66.0), PINK)?;
        p.txt("ring flip", 14.0 + half, 38.0, 20.0, PINK, "center")?;
        p.txt("substituent axial (pink)", 14.0 + half / 2.0 - 20.0, 70.0, 22.0, PINK, "center")?;
        p.txt("substituent equatorial (pink)", 14.0 + half * 1.5 + 20.0, 70.0, 22.0, PINK, "center")?;
        Ok(())
    })?;
    Ok((created, format!("Conformers `{id}`: cyclohexane chair")))
}
