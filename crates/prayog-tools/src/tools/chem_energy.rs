//! Chemistry toolset: `chem_energy`. Three modes on reaction energy: `profile` (reaction-coordinate diagram with Ea, delta H,
//! optional catalyst and intermediate), `hess` (a Hess cycle with two routes) and `bond_enthalpy` (delta H from bonds broken
//! and formed). The maths lives in `crate::chemistry::react`.
use super::chem_card::*;
use super::chem_plot::*;
use super::chem_reaction::sig;
use super::physics_gauss::{fin, Card, Ctx};
use crate::chemistry::react as rx;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use std::collections::BTreeMap;

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("chem_energy", "chemistry", 2, "Energy changes of a reaction, `mode` profile | hess | bond_enthalpy. `profile` (default): the reaction-coordinate diagram (energy against progress) with the reactants and products levels, the transition state, the activation energy Ea as an arrow from the reactants to the peak and delta H as an arrow between the two levels, labelled exothermic (delta H below 0, products lower) or endothermic; `delta_h` in kJ/mol (default -92), `ea` in kJ/mol (default 80; must be above delta H and above 0); `catalyst_ea` adds the catalysed path with a lower peak (dashed green, same delta H); `intermediate: true` gives a two-step path with an intermediate between two transition states. Readouts: the reverse activation energy Ea - delta H and the effect of the catalyst. `hess`: a Hess cycle, the direct route start to end on top and the route through intermediates below with every delta H labelled; `species` lists the 3 or 4 states as \\ce formulas (default N2 + 2O2, 2NO + O2, 2NO2), `steps` the two or three delta H of the longer route in kJ/mol (default [180.5, -114.1]), `total` the direct delta H (default their sum; refused when it differs from the sum by more than 0.05, with the sum named). `bond_enthalpy`: delta H = sum of bonds broken minus sum of bonds formed for an `equation` (default CH4 + 2O2 -> CO2 + 2H2O; balanced automatically when it is not) of H2, O2, N2, Cl2, F2, Br2, I2, HCl, HF, HBr, CH4, H2O, CO2, NH3, C2H4, C2H6 or CH3OH, with a table of the bond types, counts and average bond enthalpies (kJ/mol) and the result. Needs a big drawing area (at least 900 by 520 px; the default 16 by 9 m world is too small): make the world fill the canvas with phys_world rect [0, 0, 1280, 720], ground false, axes false, scale_bar false, axis_labels false. Static layout, revealed over 0.8 s and held `hold` seconds (default 5); 2.5D card look by default, `style: \"flat\"` opts out. Refuses an unknown mode, an Ea that is not above the levels, a catalyst Ea that is not between them and Ea, steps that do not match the species, a total that is not their sum, an unknown molecule and an option used in a mode that does not take it. Returns the mode and per mode: delta_h, ea, ea_reverse, exothermic, catalyst_ea, levels (profile); steps, total, sum (hess); broken, formed, delta_h, coefficients (bond_enthalpy).", EnergyArgs, r#"{"id":"en","mode":"profile","delta_h":-92,"ea":80,"catalyst_ea":50}"#, chem_energy)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EnergyArgs {
    /// Id prefix (default `en`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `profile` (default), `hess` or `bond_enthalpy`.
    pub mode: Option<String>,
    /// Reaction enthalpy in kJ/mol (profile only; default -92).
    pub delta_h: Option<f64>,
    /// Activation energy in kJ/mol (profile only; default 80).
    pub ea: Option<f64>,
    /// Activation energy with a catalyst in kJ/mol (profile only).
    pub catalyst_ea: Option<f64>,
    /// Two steps with an intermediate (profile only; default false).
    pub intermediate: Option<bool>,
    /// The 3 or 4 states of the cycle as \ce formulas, e.g. `N2 + 2O2` (hess only).
    pub species: Option<Vec<String>>,
    /// The delta H of each step of the longer route in kJ/mol (hess only).
    pub steps: Option<Vec<f64>>,
    /// The delta H of the direct route in kJ/mol (hess only; default the sum of the steps).
    pub total: Option<f64>,
    /// The reaction (bond_enthalpy only; default CH4 + 2O2 -> CO2 + 2H2O).
    pub equation: Option<String>,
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

/// Extremes `(x, level)` of a profile: reactants plateau, the transition states, an optional intermediate, products plateau.
fn extremes(ea: f64, dh: f64, inter: bool) -> Vec<(f64, f64)> {
    let slack = ea - dh.max(0.0);
    if inter {
        let p2 = dh.max(0.0) + 0.8 * slack;
        let i = 0.5 * dh.max(0.0) + 0.35 * slack;
        vec![(0.0, 0.0), (0.18, 0.0), (0.36, ea), (0.5, i), (0.64, p2), (0.82, dh), (1.0, dh)]
    } else {
        vec![(0.0, 0.0), (0.18, 0.0), (0.5, ea), (0.82, dh), (1.0, dh)]
    }
}

/// Smooth path through the extremes: cosine easing between neighbours, zero slope at every extreme.
pub(super) fn ease_path(ext: &[(f64, f64)], per: usize) -> Vec<(f64, f64)> {
    let mut v = vec![];
    for w in ext.windows(2) {
        for k in 0..per {
            let u = k as f64 / per as f64;
            v.push((w[0].0 + (w[1].0 - w[0].0) * u, w[0].1 + (w[1].1 - w[0].1) * (1.0 - (std::f64::consts::PI * u).cos()) / 2.0));
        }
    }
    v.push(*ext.last().unwrap());
    v
}

#[allow(clippy::needless_late_init)]
fn chem_energy(s: &mut Session, a: EnergyArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "en".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let hold = fin(a.hold.unwrap_or(5.0), "hold")?;
    if hold <= 0.0 {
        return Err(ToolError("hold must be positive".into()));
    }
    let mode = a.mode.clone().unwrap_or_else(|| "profile".into()).to_lowercase();
    if !["profile", "hess", "bond_enthalpy"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (`profile`, `hess` or `bond_enthalpy`)")));
    }
    let only = |given: bool, name: &str, m: &str| -> Result<()> {
        if given && mode != m {
            return Err(ToolError(format!("{name} is for mode `{m}` only")));
        }
        Ok(())
    };
    only(a.delta_h.is_some() || a.ea.is_some() || a.catalyst_ea.is_some() || a.intermediate.is_some(), "delta_h, ea, catalyst_ea and intermediate", "profile")?;
    only(a.species.is_some() || a.steps.is_some() || a.total.is_some(), "species, steps and total", "hess")?;
    only(a.equation.is_some(), "equation", "bond_enthalpy")?;
    let cm = Common { wid: &wid, hold, rect: a.rect, size: a.size, style: &a.style, start: a.start };
    let fade = a.fade_out.unwrap_or(false);
    let mut data = json!({"mode": mode});
    let created;
    let summary;
    match mode.as_str() {
        "profile" => {
            let dh = fin(a.delta_h.unwrap_or(-92.0), "delta_h")?;
            let ea = fin(a.ea.unwrap_or(80.0), "ea")?;
            let inter = a.intermediate.unwrap_or(false);
            if ea <= dh.max(0.0) {
                return Err(ToolError(format!("ea ({ea}) must be above 0 and above delta_h ({dh}): the transition state lies above both levels")));
            }
            if let Some(c) = a.catalyst_ea {
                if !(c.is_finite() && c > dh.max(0.0) && c < ea) {
                    return Err(ToolError(format!("catalyst_ea ({c}) must be above the product and reactant levels (above {}) and below ea ({ea})", sig(dh.max(0.0), 4))));
                }
            }
            let exo = dh < 0.0;
            data["delta_h"] = json!(dh);
            data["ea"] = json!(ea);
            data["ea_reverse"] = json!(ea - dh);
            data["exothermic"] = json!(exo);
            data["catalyst_ea"] = json!(a.catalyst_ea);
            data["intermediate"] = json!(inter);
            let ext = extremes(ea, dh, inter);
            data["levels"] = json!(ext.iter().map(|p| p.1).collect::<Vec<_>>());
            let mut lines: Vec<(String, &str)> = vec![
                (if exo { "exothermic: products lower".to_string() } else if dh > 0.0 { "endothermic: products higher".to_string() } else { "thermoneutral".to_string() }, if exo { GREEN } else { RED }),
                (format!("delta H = {} kJ/mol", sig(dh, 4)), C_DOWN),
                (format!("Ea (forward) = {} kJ/mol", sig(ea, 4)), C_UP),
                (format!("Ea (reverse) = {} kJ/mol", sig(ea - dh, 4)), C_UP),
            ];
            if let Some(c) = a.catalyst_ea {
                lines.push((format!("catalyst: Ea = {} kJ/mol", sig(c, 4)), GREEN));
                lines.push((format!("lowers Ea by {} kJ/mol", sig(ea - c, 4)), GREEN));
                lines.push(("delta H is unchanged".into(), C_DIM));
                lines.push(("more molecules clear the barrier".into(), C_DIM));
            }
            if inter {
                lines.push(("two steps, two transition".into(), C_DIM));
                lines.push(("states, one intermediate".into(), C_DIM));
            }
            created = draw(s, &cm, &id, &wid, "Reaction profile", &lines, fade, &mut data, |c, d, l, _r, t| profile(c, d, l, t, dh, ea, a.catalyst_ea, inter))?;
            summary = format!("Energy profile `{id}`: delta H {} kJ/mol, Ea {} kJ/mol", sig(dh, 4), sig(ea, 4));
        }
        "hess" => {
            let steps = a.steps.clone().unwrap_or_else(|| vec![180.5, -114.1]);
            if !(2..=3).contains(&steps.len()) || steps.iter().any(|v| !v.is_finite()) {
                return Err(ToolError("`steps` is two or three delta H values".into()));
            }
            let sp = a.species.clone().unwrap_or_else(|| if steps.len() == 2 { vec!["N2 + 2O2".into(), "2NO + O2".into(), "2NO2".into()] } else { vec!["A".into(), "B".into(), "C".into(), "D".into()] });
            if sp.len() != steps.len() + 1 {
                return Err(ToolError(format!("`species` needs {} states for {} steps, got {}", steps.len() + 1, steps.len(), sp.len())));
            }
            let sum: f64 = steps.iter().sum();
            let total = a.total.unwrap_or(sum);
            if (total - sum).abs() > 0.05 {
                return Err(ToolError(format!("Hess's law: the steps add up to {} kJ/mol, not {} (check the values)", sig(sum, 6), sig(total, 6))));
            }
            data["steps"] = json!(steps);
            data["total"] = json!(total);
            data["sum"] = json!(sum);
            let sg = |v: f64| if v > 0.0 { format!("+{}", sig(v, 5)) } else { sig(v, 5) };
            let mut lines: Vec<(String, &str)> = vec![("same start and end: same delta H".into(), TXT), (format!("direct: {} kJ/mol", sg(total)), C_DOWN)];
            for (i, v) in steps.iter().enumerate() {
                lines.push((format!("step {}: {} kJ/mol", i + 1, sg(*v)), C_UP));
            }
            lines.push((format!("sum: {} kJ/mol", sg(sum)), GREEN));
            lines.push(((if sum > 0.0 { "net endothermic" } else { "net exothermic" }).to_string(), C_DIM));
            created = draw(s, &cm, &id, &wid, "Hess cycle", &lines, fade, &mut data, |c, d, l, _r, t| hess(c, d, l, t, &sp, &steps, total))?;
            summary = format!("Hess cycle `{id}`: {} steps sum to {} kJ/mol", steps.len(), sig(sum, 5));
        }
        _ => {
            let text = a.equation.clone().unwrap_or_else(|| "CH4 + 2O2 -> CO2 + 2H2O".into());
            let (eq, _) = rx::parse_equation(&text).map_err(ToolError)?;
            let mut coefs = eq.given_coefs();
            if !rx::is_balanced(&eq, &coefs) {
                coefs = rx::solve_balance(&eq).map_err(ToolError)?;
            }
            let nl = eq.left.len();
            let mut broken: BTreeMap<&str, u32> = BTreeMap::new();
            let mut formed: BTreeMap<&str, u32> = BTreeMap::new();
            for (i, sp) in eq.species().enumerate() {
                let bonds = rx::molecule_bonds(&sp.formula).ok_or_else(|| ToolError(format!("no bond data for `{}` (supported: {})", sp.formula, rx::MOLECULES.iter().map(|m| m.0).collect::<Vec<_>>().join(", "))))?;
                for (b, n) in bonds {
                    *(if i < nl { &mut broken } else { &mut formed }).entry(*b).or_insert(0) += n * coefs[i];
                }
            }
            let tot = |m: &BTreeMap<&str, u32>| -> f64 { m.iter().map(|(b, n)| *n as f64 * rx::bond_energy(b).unwrap()).sum() };
            let (eb, ef) = (tot(&broken), tot(&formed));
            let dh = eb - ef;
            let tbl = |m: &BTreeMap<&str, u32>| -> BTreeMap<String, (u32, f64)> { m.iter().map(|(b, n)| (b.replace('#', "\u{2261}"), (*n, rx::bond_energy(b).unwrap()))).collect() };
            data["broken"] = json!(broken.iter().map(|(b, n)| json!({"bond": b, "count": n, "kj": rx::bond_energy(b)})).collect::<Vec<_>>());
            data["formed"] = json!(formed.iter().map(|(b, n)| json!({"bond": b, "count": n, "kj": rx::bond_energy(b)})).collect::<Vec<_>>());
            data["coefficients"] = json!(coefs);
            data["broken_kj"] = json!(eb);
            data["formed_kj"] = json!(ef);
            data["delta_h"] = json!(dh);
            let lines: Vec<(String, &str)> = vec![
                (format!("broken: +{} kJ/mol", sig(eb, 5)), RED),
                (format!("formed: -{} kJ/mol", sig(ef, 5)), GREEN),
                (format!("delta H = {} kJ/mol", sig(dh, 5)), C_DOWN),
                (if dh < 0.0 { "exothermic".to_string() } else { "endothermic".to_string() }, if dh < 0.0 { GREEN } else { RED }),
                ("breaking bonds costs energy".into(), C_DIM),
                ("making bonds releases it".into(), C_DIM),
                ("average bond enthalpies:".into(), C_DIM),
                ("an estimate, not exact".into(), C_DIM),
            ];
            let ce = eq.ce(&coefs, "->");
            let (bt, ft) = (tbl(&broken), tbl(&formed));
            created = draw(s, &cm, &id, &wid, "Bond enthalpies", &lines, fade, &mut data, |c, d, l, _r, t| bonds(c, d, l, t, &ce, &bt, &ft, eb, ef))?;
            summary = format!("Bond enthalpy `{id}`: delta H = {} kJ/mol", sig(dh, 5));
        }
    }
    Ok(Outcome::new(summary).created(created).data(data))
}

#[allow(clippy::too_many_arguments)]
fn profile(c: &mut Ctx, d: &mut Doc, l: &Card, t: f64, dh: f64, ea: f64, cat: Option<f64>, inter: bool) -> Result<()> {
    let hi = ea * 1.28;
    let lo = dh.min(0.0) - 0.30 * ea.max(dh.abs());
    let pl = Plot { x0: 60.0, y0: 78.0, x1: l.w() - 34.0, y1: l.h() - 112.0, xr: (0.0, 1.0), yr: (lo, hi) };
    axes(c, d, l, "pa", &pl, "reaction coordinate", "Energy", &[], &[], t)?;
    let ext = extremes(ea, dh, inter);
    let ph = |x: f64, y: f64| pl.px(x, y);
    // level lines
    line(c, d, l, "lvr", &[ph(0.18, 0.0), ph(0.82, 0.0)], C_DIM, 1.5, true, t)?;
    line(c, d, l, "lvp", &[ph(0.82, dh), ph(1.0, dh)], C_DIM, 1.5, false, t)?;
    let top = ext.iter().map(|p| p.1).fold(f64::MIN, f64::max);
    let px1 = ext.iter().find(|p| p.1 == top).unwrap().0;
    line(c, d, l, "lvt", &[ph(0.18, top), ph(px1, top)], C_DIM, 1.5, true, t)?;
    if let Some(cv) = cat {
        let ce = extremes(cv, dh, inter);
        let pts = ease_path(&ce, 24);
        curve(c, d, l, "cat", &pl, &pts, GREEN, 4.0, true, t)?;
        let cx = ce[2].0;
        arrow(c, d, l, "eac", ph(cx, 0.0), ph(cx, cv), GREEN, t)?;
        line(c, d, l, "lgc", &[(pl.x1 - 300.0, pl.y1 + 30.0), (pl.x1 - 270.0, pl.y1 + 30.0)], GREEN, 4.0, true, t)?;
        txt(c, d, l, "lgct", &format!("catalyst: Ea = {} kJ/mol", sig(cv, 4)), pl.x1 - 260.0, pl.y1 + 30.0, 20.0, GREEN, "left", t)?;
    }
    curve(c, d, l, "path", &pl, &ease_path(&ext, 40), C_DOWN, 5.0, false, t)?;
    // Ea arrow at the end of the reactants plateau
    let ax = ph(0.18, 0.0).0;
    arrow(c, d, l, "ea", ph(0.18, 0.0), ph(0.18, top), C_UP, t)?;
    txt(c, d, l, "eat", "Ea", ax - 12.0, ph(0.0, top / 2.0).1 + 11.0, 20.0, C_UP, "right", t)?;
    txt(c, d, l, "eav", &format!("{} kJ/mol", sig(ea, 4)), ax - 12.0, ph(0.0, top / 2.0).1 - 11.0, 20.0, C_UP, "right", t)?;
    // delta H arrow at the start of the products plateau
    let hx = ph(0.82, 0.0).0;
    if dh.abs() > 1e-9 {
        arrow(c, d, l, "dh", ph(0.82, 0.0), ph(0.82, dh), if dh < 0.0 { GREEN } else { RED }, t)?;
    }
    math(c, d, l, "dht", "\\Delta H", hx + 12.0, ph(0.0, dh / 2.0).1 + 12.0, 26.0, if dh < 0.0 { GREEN } else { RED }, "left", t)?;
    txt(c, d, l, "dhv", &format!("{} kJ/mol", sig(dh, 4)), hx + 12.0, ph(0.0, dh / 2.0).1 - 14.0, 20.0, if dh < 0.0 { GREEN } else { RED }, "left", t)?;
    // names
    let below = |y: f64| ph(0.0, y).1 - 24.0;
    txt(c, d, l, "nr", "Reactants", ph(0.09, 0.0).0, below(0.0), 20.0, TXT, "center", t)?;
    txt(c, d, l, "np", "Products", ph(0.91, 0.0).0, below(dh), 20.0, TXT, "center", t)?;
    if inter {
        txt(c, d, l, "ts1", "TS1", ph(ext[2].0, 0.0).0, ph(0.0, ext[2].1).1 + 24.0, 20.0, TXT, "center", t)?;
        txt(c, d, l, "ts2", "TS2", ph(ext[4].0, 0.0).0, ph(0.0, ext[4].1).1 + 24.0, 20.0, TXT, "center", t)?;
        txt(c, d, l, "im", "intermediate", ph(ext[3].0, 0.0).0, ph(0.0, cat.map_or(ext[3].1, |cv| ext[3].1.min(extremes(cv, dh, inter)[3].1))).1 - 26.0, 20.0, TXT, "center", t)?;
    } else {
        txt(c, d, l, "ts", "Transition state", ph(0.5, 0.0).0, ph(0.0, ea).1 + 26.0, 20.0, TXT, "center", t)?;
    }
    let (tag, col) = if dh < 0.0 { ("EXOTHERMIC", GREEN) } else if dh > 0.0 { ("ENDOTHERMIC", RED) } else { ("THERMONEUTRAL", C_DIM) };
    txt(c, d, l, "tag", tag, l.w() - 28.0, l.h() - 40.0, 26.0, col, "right", t)
}

fn edge_exit(cx: f64, cy: f64, w: f64, h: f64, tx: f64, ty: f64, gap: f64) -> (f64, f64) {
    let (dx, dy) = (tx - cx, ty - cy);
    let sx = if dx.abs() > 1e-9 { (w / 2.0 + gap) / dx.abs() } else { f64::MAX };
    let sy = if dy.abs() > 1e-9 { (h / 2.0 + gap) / dy.abs() } else { f64::MAX };
    let k = sx.min(sy);
    (cx + dx * k, cy + dy * k)
}

fn hess(c: &mut Ctx, d: &mut Doc, l: &Card, t: f64, sp: &[String], steps: &[f64], total: f64) -> Result<()> {
    let sg = |v: f64| if v > 0.0 { format!("+{}", sig(v, 5)) } else { sig(v, 5) };
    let n = sp.len();
    let tex: Vec<String> = sp.iter().map(|s| if s.starts_with('\\') { s.clone() } else { format!("\\ce{{{s}}}") }).collect();
    let bh = 64.0;
    let ws: Vec<f64> = tex.iter().map(|x| (math_width(x, 30.0) + 40.0).max(110.0)).collect();
    let (ytop, ylow) = (l.h() - 230.0, 190.0);
    let pos: Vec<(f64, f64)> = (0..n)
        .map(|i| {
            if i == 0 {
                (28.0 + ws[0] / 2.0, ytop)
            } else if i == n - 1 {
                (l.w() - 28.0 - ws[n - 1] / 2.0, ytop)
            } else {
                let (a, b) = (28.0 + ws[0] / 2.0, l.w() - 28.0 - ws[n - 1] / 2.0);
                (a + (b - a) * i as f64 / (n - 1) as f64, ylow)
            }
        })
        .collect();
    for i in 0..n {
        let (x, y) = pos[i];
        let col = if i == 0 || i == n - 1 { C_DOWN } else { C_UP };
        poly(c, d, l, &format!("nd{i}"), x - ws[i] / 2.0, y - bh / 2.0, x + ws[i] / 2.0, y + bh / 2.0, "#16213c", 1.0, col, 2.5, t)?;
        math(c, d, l, &format!("nt{i}"), &tex[i], x, y, 30.0, TXT, "center", t)?;
    }
    // the direct route
    let (a, b) = (edge_exit(pos[0].0, pos[0].1, ws[0], bh, pos[n - 1].0, pos[n - 1].1, 6.0), edge_exit(pos[n - 1].0, pos[n - 1].1, ws[n - 1], bh, pos[0].0, pos[0].1, 6.0));
    arrow(c, d, l, "direct", a, b, C_DOWN, t)?;
    math(c, d, l, "dtot", &format!("\\Delta H = {}", sg(total)), (a.0 + b.0) / 2.0, a.1 + 30.0, 30.0, C_DOWN, "center", t)?;
    txt(c, d, l, "r1", "route 1: direct", (a.0 + b.0) / 2.0, a.1 - 28.0, 20.0, C_DIM, "center", t)?;
    for i in 0..n - 1 {
        let (p, q) = (pos[i], pos[i + 1]);
        let (u, v) = (edge_exit(p.0, p.1, ws[i], bh, q.0, q.1, 6.0), edge_exit(q.0, q.1, ws[i + 1], bh, p.0, p.1, 6.0));
        arrow(c, d, l, &format!("st{i}"), u, v, C_UP, t)?;
        let (mx, my) = ((u.0 + v.0) / 2.0, (u.1 + v.1) / 2.0);
        let (ox, oy) = if i == 0 { (-8.0, -34.0) } else if i == n - 2 { (24.0, -34.0) } else { (0.0, -58.0) };
        let al = if i == 0 { "right" } else if i == n - 2 { "left" } else { "center" };
        math(c, d, l, &format!("sl{i}"), &format!("\\Delta H_{{{}}} = {}", i + 1, sg(steps[i])), mx + ox, my + oy, 28.0, C_UP, al, t)?;
    }
    txt(c, d, l, "r2", "route 2: through the intermediates", l.w() / 2.0, ylow - 104.0, 20.0, C_DIM, "center", t)?;
    let eqn = format!("{} = {} kJ/mol", steps.iter().map(|v| format!("({})", sg(*v))).collect::<Vec<_>>().join(" + "), sg(steps.iter().sum()));
    txt(c, d, l, "sum", &eqn, 28.0, 40.0, 24.0, GREEN, "left", t)?;
    txt(c, d, l, "units", "all delta H in kJ/mol", l.w() - 28.0, 40.0, 20.0, C_DIM, "right", t)
}

#[allow(clippy::too_many_arguments)]
fn bonds(c: &mut Ctx, d: &mut Doc, l: &Card, t: f64, ce: &str, bt: &BTreeMap<String, (u32, f64)>, ft: &BTreeMap<String, (u32, f64)>, eb: f64, ef: f64) -> Result<()> {
    let size = (36.0f64).min(l.w() / (ce.len() as f64 * 0.5 + 4.0)).max(22.0);
    let mut sz = size;
    while sz > 20.0 && math_width(ce, sz) > l.w() - 56.0 {
        sz -= 2.0;
    }
    math(c, d, l, "eq", ce, 28.0, l.h() - 112.0, sz, C_DOWN, "left", t)?;
    let colw = [84.0, 126.0, 100.0];
    let top = l.h() - 168.0;
    let n = bt.len().max(ft.len());
    let rh = ((top - 150.0) / (n as f64 + 2.0)).min(44.0);
    for (k, (tbl, name, col, x, sum, sign)) in [(bt, "Bonds broken", RED, 28.0, eb, "+"), (ft, "Bonds formed", GREEN, 28.0 + 340.0, ef, "-")].into_iter().enumerate() {
        txt(c, d, l, &format!("th{k}"), name, x, top, 22.0, col, "left", t)?;
        let mut rows = vec![vec![Cell::new("bond", C_DOWN), Cell::new("n x kJ/mol", C_DOWN), Cell::new("total", C_DOWN)]];
        for (b, (cnt, e)) in tbl {
            rows.push(vec![Cell::new(b.clone(), TXT), Cell::new(format!("{cnt} x {}", sig(*e, 4)), TXT), Cell::new(sig(*cnt as f64 * *e, 5), TXT)]);
        }
        rows.push(vec![Cell::new("sum", col), Cell::new("", TXT), Cell::new(format!("{sign}{}", sig(sum, 5)), col)]);
        table(c, d, l, &format!("tb{k}"), x, top - 14.0, &colw, rh, &rows, 20.0, t)?;
    }
    let dh = eb - ef;
    let col = if dh < 0.0 { GREEN } else { RED };
    txt(c, d, l, "res", &format!("delta H = {} - {} = {} kJ/mol", sig(eb, 5), sig(ef, 5), sig(dh, 5)), 28.0, 52.0, 28.0, col, "left", t)
}
