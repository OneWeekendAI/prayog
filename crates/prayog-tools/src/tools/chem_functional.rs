//! Chemistry toolset: `chem_functional`. Three modes: `table` (the 14 functional groups with a skeletal example, the general
//! formula, the suffix and prefix and a test reaction), `name` (a molecule drawn from its name or SMILES with the main chain numbered
//! and the IUPAC name) and `homologous` (a series with its general formula and the boiling point trend). The maths and data live in
//! `crate::chemistry::organic`.
use super::chem_card::*;
use super::chem_molecule::{draw2, Pen};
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
    vec![tool!("chem_functional", "chemistry", 2, "Functional groups and naming, `mode` table | name | homologous. `table` (default): the 14 groups (alkane, alkene, alkyne, haloalkane, alcohol, ether, aldehyde, ketone, carboxylic acid, ester, amine, amide, nitrile, arene), each row with a skeletal example, the general formula, the name suffix, the prefix and a short test reaction. `name`: draw a molecule from its IUPAC `name` (alkanes to C6 with every isomer, straight alkenes, alkynes and alcohols, halogenoalkanes of C1 to C5 alkanes, saturated alcohols and ethers, and the group examples such as ethanal, propanone, ethanoic acid) or from `smiles` (e.g. CC(C)CC(O)C); the main chain is highlighted and numbered from the end that gives the lowest locants, the substituents are listed and the IUPAC name is written under the drawing. `homologous`: `series` alkane (default), alkene, alkyne or alcohol with the general formula (CnH2n+2 and so on), the first four members as skeletal formulas with their formulas and names, and the boiling points against the number of carbons (each CH2 adds more London forces, so the boiling point rises). 2.5D card look and `style: \"flat\"`. Returns the group names, the IUPAC name, chain, substituents or the series data as `data`.", FuncArgs, r#"{"id":"fg","mode":"table"}"#, chem_functional)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FuncArgs {
    /// Id prefix (default `fg`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `table` (default), `name` or `homologous`.
    pub mode: Option<String>,
    /// name: an IUPAC name, e.g. `2-methylbutane`, `propan-2-ol`, `chloroethane`, `ethanoic acid` (default `2-methylbutane`).
    pub name: Option<String>,
    /// name: a SMILES string instead of a name, e.g. `CC(C)CC(O)C`.
    pub smiles: Option<String>,
    /// homologous: `alkane` (default), `alkene`, `alkyne` or `alcohol`.
    pub series: Option<String>,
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

fn chem_functional(s: &mut Session, a: FuncArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "fg".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let hold = fin(a.hold.unwrap_or(5.0), "hold")?;
    if hold <= 0.0 {
        return Err(ToolError("hold must be positive".into()));
    }
    let mode = a.mode.clone().unwrap_or_else(|| "table".into()).to_lowercase();
    if !["table", "name", "homologous"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (`table`, `name` or `homologous`)")));
    }
    if (a.name.is_some() || a.smiles.is_some()) && mode != "name" {
        return Err(ToolError("name and smiles are for mode `name` only".into()));
    }
    if a.series.is_some() && mode != "homologous" {
        return Err(ToolError("series is for mode `homologous` only".into()));
    }
    if a.name.is_some() && a.smiles.is_some() {
        return Err(ToolError("give `name` or `smiles`, not both".into()));
    }
    let cm = Common { wid: &wid, hold, rect: a.rect, size: a.size, style: &a.style, start: a.start };
    let fade = a.fade_out.unwrap_or(false);
    let mut data = json!({"mode": mode});
    let (created, summary) = match mode.as_str() {
        "table" => table(s, &id, &wid, &cm, fade, &mut data)?,
        "name" => name_mode(s, &a, &id, &wid, &cm, fade, &mut data)?,
        _ => homologous(s, &a, &id, &wid, &cm, fade, &mut data)?,
    };
    Ok(Outcome::new(summary).created(created).data(data))
}

type Done = (Vec<String>, String);

// ------------------------------------------------------------------ table

/// Short test reactions for the table (the full texts are in `og::GROUPS`).
const SHORT_TEST: [&str; 14] = [
    "no change in bromine water",
    "decolourises bromine water",
    "decolourises bromine water",
    "NaOH, then AgNO3: AgX ppt",
    "K2Cr2O7: orange to green",
    "no reaction with Na",
    "Tollens: silver mirror",
    "2,4-DNPH: orange ppt",
    "Na2CO3: fizzes, CO2",
    "hydrolysed by NaOH(aq)",
    "damp red litmus turns blue",
    "NaOH, heat: NH3 evolved",
    "acid hydrolysis gives acid",
    "burns with a sooty flame",
];

/// The skeleton of a group example (a hexagon for the arene).
fn example_skel(gr: &og::Group) -> Skel {
    if gr.smiles.is_empty() {
        let xy: Vec<(f64, f64)> = (0..6).map(|k| ((60.0 * k as f64 + 30.0).to_radians().cos(), (60.0 * k as f64 + 30.0).to_radians().sin())).collect();
        return Skel { el: vec!["C".into(); 6], lab: vec![None; 6], h: vec![1; 6], xy, bonds: (0..6).map(|k| (k, (k + 1) % 6, if k % 2 == 0 { 2 } else { 1 })).collect(), wedge: vec![], hot: vec![], dash: vec![] };
    }
    let g = og::parse(gr.smiles).expect("group smiles");
    Skel::from_g(&g, &layout(&g))
}

fn table(s: &mut Session, id: &str, wid: &str, cm: &Common, fade: bool, data: &mut serde_json::Value) -> Result<Done> {
    data["count"] = json!(og::GROUPS.len());
    data["groups"] = json!(og::GROUPS.iter().enumerate().map(|(i, g)| json!({"name": g.name, "general": g.general, "suffix": g.suffix, "prefix": g.prefix, "example": g.example, "test": g.test, "short_test": SHORT_TEST[i]})).collect::<Vec<_>>());
    let lines: Vec<(String, &str)> = vec![
        ("14 groups".into(), AMBER),
        ("line 1: group and general formula".into(), TXT),
        ("line 2: suffix and prefix".into(), CYAN),
        ("line 3: the test reaction".into(), GREEN),
    ];
    let created = draw2(s, 0.20, cm, id, wid, "The 14 functional groups", &lines, fade, data, |c, d, l, t, look| {
        let mut p = Pen { c, d, cd: *l, t, k: 0, look };
        let (w, h) = (l.w(), l.h());
        let top = h - 64.0;
        let bw = (w - 28.0) / 2.0;
        let rh = (top - 22.0) / 7.0;
        p.line(&[(14.0 + bw, 22.0), (14.0 + bw, top)], GRID, 1.5)?;
        for (i, gr) in og::GROUPS.iter().enumerate() {
            let (col, row) = (i / 7, i % 7);
            let bx = 14.0 + col as f64 * bw;
            let yc = top - rh * (row as f64 + 0.5);
            let sk = example_skel(gr);
            draw_skel(&mut p, &sk, [bx + 6.0, yc - rh / 2.0 + 4.0, bx + 146.0, yc + rh / 2.0 - 4.0], 20.0, 8.0, 44.0)?;
            let tx = bx + 156.0;
            p.txt(gr.name, tx, yc + 25.0, 22.0, "#ffffff", "left")?;
            p.math(gr.general, bx + bw - 14.0, yc + 25.0, 22.0, AMBER, "right")?;
            p.txt(gr.suffix, tx, yc, 20.0, CYAN, "left")?;
            let pre = gr.prefix.split(',').next().unwrap_or("");
            p.txt(if gr.name == "ester" { "alkoxycarbonyl-" } else { pre }, tx + 124.0, yc, 20.0, CYAN, "left")?;
            p.txt(SHORT_TEST[i], tx, yc - 25.0, 20.0, GREEN, "left")?;
            if row < 6 {
                p.line(&[(bx + 8.0, yc - rh / 2.0), (bx + bw - 8.0, yc - rh / 2.0)], GRID, 1.0)?;
            }
        }
        Ok(())
    })?;
    Ok((created, format!("Functional groups `{id}`: table of {}", og::GROUPS.len())))
}

// ------------------------------------------------------------------ name

/// Every molecule the `name` mode can draw from its name.
fn library() -> Vec<(String, og::G)> {
    let mut v: Vec<(String, og::G)> = vec![];
    let mut push = |name: String, g: og::G| {
        if !v.iter().any(|x| x.0 == name) {
            v.push((name, g));
        }
    };
    for n in 1..=6usize {
        if let Ok(list) = og::isomers(&format!("C{n}H{}", 2 * n + 2)) {
            for iso in list {
                push(iso.name.clone(), iso.g.clone());
                if n <= 5 {
                    for i in 0..iso.g.n() {
                        for x in ["Cl", "Br", "I", "F"] {
                            let mut g = iso.g.clone();
                            g.el.push(x.into());
                            let k = g.el.len() - 1;
                            g.bonds.push((i, k, 1));
                            g.dir.push(0);
                            if let Ok(nm) = og::iupac(&g) {
                                push(nm.name, g);
                            }
                        }
                    }
                }
            }
        }
    }
    for n in 1..=5usize {
        if let Ok(list) = og::isomers(&format!("C{n}H{}O", 2 * n + 2)) {
            for iso in list {
                push(iso.name.clone(), iso.g.clone());
            }
        }
    }
    for n in 2..=6usize {
        for (key, head) in [("alkene", "C=C"), ("alkyne", "C#C")] {
            if let Ok(g) = og::parse(&format!("{head}{}", "C".repeat(n - 2))) {
                push(og::series_name(key, n), g);
            }
        }
    }
    for gr in og::GROUPS.iter() {
        if !gr.smiles.is_empty() {
            if let Ok(g) = og::parse(gr.smiles) {
                push(gr.example.to_string(), g);
            }
        }
    }
    v
}

fn name_mode(s: &mut Session, a: &FuncArgs, id: &str, wid: &str, cm: &Common, fade: bool, data: &mut serde_json::Value) -> Result<Done> {
    let (g, given): (og::G, String) = match (&a.name, &a.smiles) {
        (_, Some(sm)) => (og::parse(sm).map_err(|e| ToolError(format!("bad SMILES `{sm}`: {e}")))?, String::new()),
        (nm, None) => {
            let q = nm.clone().unwrap_or_else(|| "2-methylbutane".into()).trim().to_lowercase();
            let lib = library();
            let hit = lib.into_iter().find(|x| x.0 == q).ok_or_else(|| ToolError(format!("unknown name `{q}`: the library has alkanes to C6 (all isomers), straight alkenes, alkynes and alcohols, halogenoalkanes of C1 to C5 alkanes, saturated ethers and the group examples (ethanal, propanone, ethanoic acid, methyl ethanoate, ethylamine, ethanamide, ethanenitrile); or give `smiles`")))?;
            (hit.1, hit.0)
        }
    };
    let named = og::iupac(&g);
    let (iname, chain, subs, parent) = match &named {
        Ok(n) => (n.name.clone(), n.chain.clone(), n.subs.clone(), n.parent.clone()),
        Err(_) => (if given.is_empty() { "(no IUPAC name for this structure)".to_string() } else { given.clone() }, vec![], vec![], given.clone()),
    };
    let shown = if given.is_empty() { iname.clone() } else { given.clone() };
    let formula = g.formula();
    data["name"] = json!(shown);
    data["iupac_name"] = json!(iname);
    data["formula"] = json!(formula);
    data["parent"] = json!(parent);
    data["chain_length"] = json!(chain.len());
    data["chain"] = json!(chain);
    data["substituents"] = json!(subs.iter().map(|(n, p)| json!({"locant": n, "name": p})).collect::<Vec<_>>());
    let mut lines: Vec<(String, &str)> = vec![(format!("\\ce{{{formula}}}"), TXT), (shown.clone(), AMBER)];
    if !chain.is_empty() {
        lines.push((format!("main chain: {} carbons ({parent})", chain.len()), CYAN));
        lines.push(("numbered from the end giving the lowest locants".into(), C_DIM));
    }
    for (n, p) in &subs {
        lines.push((format!("{n}: {p}"), GREEN));
    }
    let ttl = format!("Naming {shown}");
    let created = draw2(s, 0.30, cm, id, wid, &ttl, &lines, fade, data, |c, d, l, t, look| {
        let mut p = Pen { c, d, cd: *l, t, k: 0, look };
        let (w, h) = (l.w(), l.h());
        let mut sk = Skel::from_g(&g, &layout(&g));
        for k in chain.windows(2) {
            sk.hot.push((k[0], k[1]));
        }
        let dr = draw_skel(&mut p, &sk, [14.0 + 24.0, 96.0, w - 38.0, h - 76.0], 30.0, 44.0, 96.0)?;
        for (k, &i) in chain.iter().enumerate() {
            let mut angs: Vec<f64> = g.nb(i).into_iter().map(|x| (dr.pos[x.0].1 - dr.pos[i].1).atan2(dr.pos[x.0].0 - dr.pos[i].0)).collect();
            angs.sort_by(|a, b| a.partial_cmp(b).unwrap());
            // the middle of the widest gap between the bonds
            let (mut best, mut mid) = (-1.0, 0.0);
            for k in 0..angs.len() {
                let (a0, a1) = (angs[k], if k + 1 < angs.len() { angs[k + 1] } else { angs[0] + std::f64::consts::TAU });
                if a1 - a0 > best {
                    best = a1 - a0;
                    mid = (a0 + a1) / 2.0;
                }
            }
            let (dx, dy) = (mid.cos(), mid.sin());
            let l = 1.0;
            let off = if sk.label(i).is_some() { 40.0 } else { 26.0 };
            p.txt(&(k + 1).to_string(), dr.pos[i].0 + dx / l * off, dr.pos[i].1 + dy / l * off, 22.0, AMBER, "center")?;
        }
        p.txt(&iname, w / 2.0, 50.0, 30.0, "#ffffff", "center")?;
        Ok(())
    })?;
    Ok((created, format!("Name `{id}`: {shown}")))
}

// ------------------------------------------------------------------ homologous

fn homologous(s: &mut Session, a: &FuncArgs, id: &str, wid: &str, cm: &Common, fade: bool, data: &mut serde_json::Value) -> Result<Done> {
    let key = a.series.clone().unwrap_or_else(|| "alkane".into()).to_lowercase();
    let key = key.trim_end_matches('s').to_string();
    let ser = og::SERIES.iter().find(|x| x.key == key).ok_or_else(|| ToolError(format!("unknown series `{key}` (alkane, alkene, alkyne, alcohol)")))?;
    let ns: Vec<usize> = (ser.first..ser.first + ser.bp.len()).collect();
    let formulas: Vec<String> = ns.iter().map(|&n| {
        let (c, h, o) = og::series_formula(ser.key, n).unwrap_or((n, 0, 0));
        format!("C{}H{}{}", if c > 1 { c.to_string() } else { String::new() }, h, if o > 0 { "O" } else { "" })
    }).collect();
    let names: Vec<String> = ns.iter().map(|&n| og::series_name(ser.key, n)).collect();
    let steps: Vec<f64> = ser.bp.windows(2).map(|w| w[1] - w[0]).collect();
    let mean_step = steps.iter().sum::<f64>() / steps.len() as f64;
    data["series"] = json!(ser.key);
    data["general_formula"] = json!(ser.general);
    data["n"] = json!(ns);
    data["names"] = json!(names);
    data["formulas"] = json!(formulas);
    data["boiling_points_c"] = json!(ser.bp);
    data["rising"] = json!(steps.iter().all(|x| *x > 0.0));
    data["mean_step_c"] = json!((mean_step * 10.0).round() / 10.0);
    let lines: Vec<(String, &str)> = vec![
        (ser.general.to_string(), TXT),
        (format!("{}: members differ by CH2", ser.name), CYAN),
        (format!("bp rises about {mean_step:.0} °C per carbon"), AMBER),
        ("longer chain: more London forces".into(), GREEN),
        ("branching lowers the boiling point".into(), C_DIM),
    ];
    let ttl = format!("Homologous series: {}", ser.name);
    let created = draw2(s, 0.30, cm, id, wid, &ttl, &lines, fade, data, |c, d, l, t, look| {
        let mut p = Pen { c, d, cd: *l, t, k: 0, look };
        let (w, h) = (l.w(), l.h());
        // the first four members
        let cell = (w - 28.0) / 4.0;
        for k in 0..4.min(ns.len()) {
            let n = ns[k];
            let smiles = match ser.key {
                "alkane" => "C".repeat(n),
                "alkene" => format!("C=C{}", "C".repeat(n.saturating_sub(2))),
                "alkyne" => format!("C#C{}", "C".repeat(n.saturating_sub(2))),
                _ => format!("{}O", "C".repeat(n)),
            };
            let g = og::parse(&smiles).map_err(ToolError)?;
            let sk = Skel::from_g(&g, &layout(&g));
            let x0 = 14.0 + k as f64 * cell;
            draw_skel(&mut p, &sk, [x0 + 4.0, h - 66.0 - 76.0, x0 + cell - 4.0, h - 66.0], 22.0, 8.0, 46.0)?;
            p.math(&format!("\\ce{{{}}}", formulas[k]), x0 + cell / 2.0, h - 66.0 - 102.0, 22.0, AMBER, "center")?;
            p.txt(&names[k], x0 + cell / 2.0, h - 66.0 - 130.0, 20.0, "#ffffff", "center")?;
        }
        // boiling points
        let lo = ser.bp.iter().cloned().fold(f64::MAX, f64::min);
        let hi = ser.bp.iter().cloned().fold(f64::MIN, f64::max);
        let yt = ticks_range(lo.min(0.0), hi, 5.0);
        let (ylo, yhi) = (yt.first().map(|v| v.0).unwrap_or(lo), yt.last().map(|v| v.0).unwrap_or(hi));
        let xt: Vec<(f64, String)> = ns.iter().map(|&n| (n as f64, n.to_string())).collect();
        let plot = Plot { x0: 100.0, y0: 78.0, x1: w - 40.0, y1: h - 66.0 - 218.0, xr: (ns[0] as f64 - 0.5, *ns.last().unwrap() as f64 + 0.5), yr: (ylo, yhi) };
        axes(p.c, p.d, &p.cd, "bp", &plot, "number of carbons n", "boiling point (°C)", &xt, &yt, p.t)?;
        let z = plot.px(plot.xr.0, 25.0);
        let z1 = plot.px(plot.xr.1, 25.0);
        if 25.0 > ylo && 25.0 < yhi {
            p.line(&[(z.0, z.1), (z1.0, z1.1)], C_DIM, 1.5)?;
            p.txt("25 °C", z1.0 - 6.0, z.1 + 16.0, 20.0, C_DIM, "right")?;
        }
        let pts: Vec<(f64, f64)> = ns.iter().zip(ser.bp).map(|(&n, &b)| (n as f64, b)).collect();
        curve(p.c, p.d, &p.cd, "bpc", &plot, &pts, CYAN, 3.5, false, p.t)?;
        for (n, b) in &pts {
            let q = plot.px(*n, *b);
            p.dot(q.0, q.1, 6.0, AMBER)?;
        }
        Ok(())
    })?;
    Ok((created, format!("Homologous series `{id}`: {}", ser.name)))
}
