//! Chemistry toolset: `chem_cell`. Five modes: `galvanic` (two half-cells, salt bridge, voltmeter, E°cell), `series` (the
//! electrochemical series ladder), `nernst` (E against log Q), `electrolysis` (products and Faraday's law) and
//! `concentration_cell` (one metal, two concentrations). The maths lives in `crate::chemistry::electro`.
use super::chem_acidbase::pos;
use super::chem_card::*;
use super::chem_plot::*;

const AMBER: &str = "#ffd166";
use super::chem_reaction::sig;
use super::physics_gauss::{fin, Card, Ctx};
use crate::chemistry::electro as el;
use crate::chemistry::react as rx;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("chem_cell", "chemistry", 2, "Electrochemistry, `mode` galvanic | series | nernst | electrolysis | concentration_cell. `galvanic` (default): two half-cells with electrodes and solutions, a salt bridge with the ion flow, the wire and a voltmeter with the electron-flow arrow, anode (-, oxidation) and cathode (+, reduction) labels, both half-equations and the overall equation (as \\ce), E°cell = E°cathode - E°anode from a table of standard reduction potentials (Li, K, Ca, Na, Mg, Al, Zn, Fe, Ni, Sn, Pb, H2, Cu, I2, Fe3 (Fe3+/Fe2+), Ag, Br2, Cl2, Au, F2; give `anode` and `cathode`, default Zn and Cu; the cathode should have the higher E°: otherwise the electrodes are swapped and the readout says so, `swapped` in the data), n, ΔG° = -nFE°, log K = nFE°/(RT ln 10), and with `anode_m` and `cathode_m` mol/L (default 1) at `temp_k` (default 298.15) the reaction quotient Q and the Nernst EMF E = E° - (RT/nF) ln Q shown on the voltmeter. `series`: the electrochemical series as a ladder of reduction half-reactions sorted by E° (`couples`, up to 16, default 15 common ones) with the `anode` and `cathode` rows highlighted and the direction of spontaneity as an arrow from the reducing agent up to the oxidising agent. `nernst`: E against log Q as a straight line with slope -RT/(nF ln 10) per decade for the `anode`/`cathode` cell at `temp_k`, E° at Q = 1, the point for the given concentrations and the equilibrium point where E = 0 and log K = nFE°/(RT ln 10), with ΔG = -nFE. `electrolysis`: a cell with a power supply for `electrolyte` (default NaCl; NaCl, KBr, KI, MgCl2, PbBr2, CuCl2, CuSO4, AgNO3, ZnSO4, Na2SO4, H2SO4, Al2O3), `molten` (default false: aqueous) showing what forms at each electrode (molten NaCl gives Na and Cl2; aqueous NaCl gives H2 and Cl2; aqueous CuSO4 gives Cu and O2) with the half-equations, and Faraday's law m = (Q/F)(M/n) for `current` A (default 2) and `time` s (default 965): charge, moles of electrons, and the mass of metal or the volume of gas (25 °C, 1 atm) at each electrode. `concentration_cell`: two half-cells of the same `metal` (default Cu) at `dilute_m` (default 0.01) and `conc_m` (default 1) mol/L: E = (RT/nF) ln(c conc / c dilute) with the dilute side as the anode. Needs a big drawing area (at least 900 by 520 px): make the world fill the canvas with phys_world rect [0, 0, 1280, 720], ground false, axes false, scale_bar false, axis_labels false. Static layout, revealed over 0.8 s and held `hold` seconds (default 5); 2.5D card look by default, `style: \"flat\"` opts out. Refuses an unknown mode, couple or electrolyte, a cell whose anode and cathode have the same E°, non-positive concentrations, currents and times, a molten salt that decomposes, and an option used in a mode that does not take it. Returns the mode and per mode: e0_cell, e0_cathode, e0_anode, n, delta_g_kj, log10_k, q, e_cell, anode, cathode, equation (galvanic, nernst); order, e0_cell (series); e, e_per_decade, log10_k, log10_q (nernst); charge_c, mol_electrons, cathode, anode with product, mol and mass_g or volume_l (electrolysis); e, n, ratio (concentration_cell).", CellArgs, r#"{"id":"gc","mode":"galvanic","anode":"Zn","cathode":"Cu"}"#, chem_cell)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CellArgs {
    /// Id prefix (default `gc`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `galvanic` (default), `series`, `nernst`, `electrolysis` or `concentration_cell`.
    pub mode: Option<String>,
    /// Anode couple, e.g. `Zn` (galvanic, series, nernst; default Zn).
    pub anode: Option<String>,
    /// Cathode couple, e.g. `Cu` (galvanic, series, nernst; default Cu).
    pub cathode: Option<String>,
    /// Concentration in mol/L of the anode half-cell solution (galvanic, nernst; default 1).
    pub anode_m: Option<f64>,
    /// Concentration in mol/L of the cathode half-cell solution (galvanic, nernst; default 1).
    pub cathode_m: Option<f64>,
    /// Temperature in K (galvanic, nernst, concentration_cell; default 298.15).
    pub temp_k: Option<f64>,
    /// Couples on the ladder (series only; up to 16; default 15 common ones).
    pub couples: Option<Vec<String>>,
    /// Electrolyte formula (electrolysis only; default NaCl).
    pub electrolyte: Option<String>,
    /// Molten instead of aqueous (electrolysis only; default false).
    pub molten: Option<bool>,
    /// Current in A (electrolysis only; default 2).
    pub current: Option<f64>,
    /// Time in s (electrolysis only; default 965).
    pub time: Option<f64>,
    /// Metal of both half-cells (concentration_cell only; default Cu).
    pub metal: Option<String>,
    /// Concentration in mol/L of the dilute half-cell, the anode (concentration_cell only; default 0.01).
    pub dilute_m: Option<f64>,
    /// Concentration in mol/L of the concentrated half-cell, the cathode (concentration_cell only; default 1).
    pub conc_m: Option<f64>,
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

fn couple(name: &str, what: &str) -> Result<&'static el::Couple> {
    el::find(name).ok_or_else(|| ToolError(format!("unknown {what} `{name}` ({})", el::names())))
}

fn volts(v: f64) -> String {
    if v.abs() < 0.005 {
        "0.00".into()
    } else {
        format!("{v:+.2}")
    }
}

/// A voltage: two decimals (1.10 V), or three significant figures below 0.1 V.
fn vfmt(x: f64) -> String {
    if x == 0.0 {
        "0.00".into()
    } else if x.abs() < 0.1 {
        sig(x, 2)
    } else {
        format!("{x:.2}")
    }
}

/// K from its logarithm: `1.5e37`, or `10^x` beyond the range of a float.
fn k_text(log_k: f64) -> String {
    if log_k.abs() < 300.0 {
        format!("{:.1e}", 10f64.powf(log_k))
    } else {
        format!("10^{}", sig(log_k, 3))
    }
}

/// `Zn^2+` for a `\ce` formula with the states of a half-equation left out.
fn ce(s: &str) -> String {
    format!("\\ce{{{s}}}")
}

#[allow(clippy::needless_late_init)]
fn chem_cell(s: &mut Session, a: CellArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "gc".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let hold = fin(a.hold.unwrap_or(5.0), "hold")?;
    if hold <= 0.0 {
        return Err(ToolError("hold must be positive".into()));
    }
    let mode = a.mode.clone().unwrap_or_else(|| "galvanic".into()).to_lowercase();
    if !["galvanic", "series", "nernst", "electrolysis", "concentration_cell"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (`galvanic`, `series`, `nernst`, `electrolysis` or `concentration_cell`)")));
    }
    let only = |given: bool, name: &str, ms: &[&str]| -> Result<()> {
        if given && !ms.contains(&mode.as_str()) {
            return Err(ToolError(format!("{name} is for mode {} only", ms.iter().map(|m| format!("`{m}`")).collect::<Vec<_>>().join(" or "))));
        }
        Ok(())
    };
    only(a.anode.is_some() || a.cathode.is_some(), "anode and cathode", &["galvanic", "series", "nernst"])?;
    only(a.anode_m.is_some() || a.cathode_m.is_some(), "anode_m and cathode_m", &["galvanic", "nernst"])?;
    only(a.temp_k.is_some(), "temp_k", &["galvanic", "nernst", "concentration_cell"])?;
    only(a.couples.is_some(), "couples", &["series"])?;
    only(a.electrolyte.is_some() || a.molten.is_some() || a.current.is_some() || a.time.is_some(), "electrolyte, molten, current and time", &["electrolysis"])?;
    only(a.metal.is_some() || a.dilute_m.is_some() || a.conc_m.is_some(), "metal, dilute_m and conc_m", &["concentration_cell"])?;
    let cm = Common { wid: &wid, hold, rect: a.rect, size: a.size, style: &a.style, start: a.start };
    let fade = a.fade_out.unwrap_or(false);
    let temp = pos(a.temp_k.unwrap_or(298.15), "temp_k")?;
    let mut data = json!({"mode": mode});
    let created;
    let summary;
    // The cell of the modes that have an anode and a cathode.
    // When the chosen cathode has the lower E° the electrodes are swapped (and the third value is true).
    let pair = |a: &CellArgs| -> Result<(&'static el::Couple, &'static el::Couple, bool)> {
        let an = couple(a.anode.as_deref().unwrap_or("Zn"), "anode")?;
        let ca = couple(a.cathode.as_deref().unwrap_or("Cu"), "cathode")?;
        if (ca.e0 - an.e0).abs() < 1e-12 {
            return Err(ToolError(format!("not spontaneous: anode and cathode {} and {} have the same E° ({} V): the cell has no EMF", an.key, ca.key, volts(an.e0))));
        }
        Ok(if ca.e0 < an.e0 { (ca, an, true) } else { (an, ca, false) })
    };
    match mode.as_str() {
        "galvanic" | "nernst" => {
            let (an, ca, swapped) = pair(&a)?;
            let (ma, mc) = (pos(a.anode_m.unwrap_or(1.0), "anode_m")?, pos(a.cathode_m.unwrap_or(1.0), "cathode_m")?);
            // the concentrations belong to the electrodes as the caller named them
            let (ma, mc) = if swapped { (mc, ma) } else { (ma, mc) };
            data["swapped"] = json!(swapped);
            let e0 = el::e_cell(ca, an);
            let n = el::n_total(ca, an);
            let q = el::quotient(ca, an, mc, ma);
            let e = el::nernst(e0, n, temp, q);
            let lk = el::log10_k(n, e0, temp);
            let dg0 = el::delta_g_kj(n, e0);
            let dg = el::delta_g_kj(n, e);
            let eq = el::overall_equation(ca, an);
            data["anode"] = json!(an.key);
            data["cathode"] = json!(ca.key);
            data["e0_anode"] = json!(an.e0);
            data["e0_cathode"] = json!(ca.e0);
            data["e0_cell"] = json!(e0);
            data["n"] = json!(n);
            data["q"] = json!(q);
            data["e_cell"] = json!(e);
            data["delta_g_kj"] = json!(dg0);
            data["delta_g_actual_kj"] = json!(dg);
            data["log10_k"] = json!(lk);
            data["temp_k"] = json!(temp);
            data["equation"] = json!(eq);
            let nonstd = (q - 1.0).abs() > 1e-9 || (temp - 298.15).abs() > 1e-9;
            if mode == "galvanic" {
                let mut lines: Vec<(String, &str)> = vec![
                    (format!("anode (-): {} is oxidised", an.key), RED),
                    (format!("cathode (+): {} is reduced", ca.key), C_UP),
                    (format!("E° cathode: {} V", volts(ca.e0)), C_DIM),
                    (format!("E° anode: {} V", volts(an.e0)), C_DIM),
                    (format!("E°cell = {} - ({})", vfmt(ca.e0), vfmt(an.e0)), C_DOWN),
                    (format!("E°cell = {} V", vfmt(e0)), C_DOWN),
                    (format!("n = {n} electrons"), TXT),
                    (format!("ΔG° = -nFE° = {} kJ/mol", sig(dg0, 4)), GREEN),
                    (format!("K = {}", k_text(lk)), GREEN),
                ];
                if nonstd {
                    lines.push((format!("Q = {} at {} K", sig(q, 3), sig(temp, 3)), TXT));
                    lines.push((format!("E = {} V (Nernst)", vfmt(e)), C_DOWN));
                }
                if swapped {
                    lines.push(("swapped so E°cell > 0".into(), AMBER));
                }
                if an.reactive {
                    lines.push((format!("{} reacts with water: textbook value", an.key), C_DIM));
                }
                created = draw(s, &cm, &id, &wid, &format!("Galvanic cell: {} | {}", an.key, ca.key), &lines, fade, &mut data, |c, d, l, _r, t| {
                    cell_pic(c, d, l, t, &Half { c: an, m: ma, anode: true }, &Half { c: ca, m: mc, anode: false }, e, &eq)
                })?;
                summary = format!("Galvanic `{id}`: {} anode, {} cathode, E°cell {} V, E {} V, dG {} kJ/mol", an.key, ca.key, vfmt(e0), vfmt(e), sig(dg0, 4));
            } else {
                let slope = -el::rt_nf(n, temp) * std::f64::consts::LN_10;
                data["e_per_decade"] = json!(slope);
                data["log10_q"] = json!(q.log10());
                data["log10_k"] = json!(lk);
                let mut lines: Vec<(String, &str)> = vec![
                    (format!("{} | {}, n = {n}", an.key, ca.key), TXT),
                    (format!("E°cell = {} V", vfmt(e0)), C_DOWN),
                    (format!("RT/nF = {} V", sig(el::rt_nf(n, temp), 4)), C_DIM),
                    (format!("at {} K", sig(temp, 3)), C_DIM),
                    (format!("slope {} V/decade", sig(slope, 3)), C_DIM),
                    (format!("Q = {}: E = {} V", sig(q, 3), vfmt(e)), C_UP),
                    (format!("ΔG = -nFE = {} kJ/mol", sig(dg, 4)), GREEN),
                    (format!("E = 0 at log Q = {}", sig(lk, 3)), RED),
                    (format!("K = {}", k_text(lk)), RED),
                ];
                if swapped {
                    lines.push(("swapped so E°cell > 0".into(), AMBER));
                }
                let lq = q.log10();
                created = draw(s, &cm, &id, &wid, "Nernst equation", &lines, fade, &mut data, |c, d, l, _r, t| nernst_pic(c, d, l, t, (an, ca), e0, n, temp, lq, e, lk, dg))?;
                summary = format!("Nernst `{id}`: E = {} V at Q = {}, E = 0 at log K = {}", vfmt(e), sig(q, 3), sig(lk, 3));
            }
        }
        "series" => {
            let (an, ca, swapped) = pair(&a)?;
            data["swapped"] = json!(swapped);
            let mut list: Vec<&'static el::Couple> = vec![];
            match &a.couples {
                Some(names) => {
                    for n in names {
                        list.push(couple(n, "couple")?);
                    }
                }
                None => {
                    for k in ["F2", "Cl2", "Au", "Ag", "Fe3", "Cu", "H2", "Pb", "Sn", "Ni", "Fe", "Zn", "Al", "Mg", "Na"] {
                        list.push(couple(k, "couple")?);
                    }
                }
            }
            for x in [an, ca] {
                if !list.iter().any(|c| c.key == x.key) {
                    list.push(x);
                }
            }
            list.sort_by(|x, y| y.e0.partial_cmp(&x.e0).unwrap());
            list.dedup_by(|x, y| x.key == y.key);
            if list.len() > 16 {
                return Err(ToolError(format!("the ladder fits at most 16 couples, got {}", list.len())));
            }
            let e0 = el::e_cell(ca, an);
            data["order"] = json!(list.iter().map(|c| c.key).collect::<Vec<_>>());
            data["e0_cell"] = json!(e0);
            data["anode"] = json!(an.key);
            data["cathode"] = json!(ca.key);
            let mut lines: Vec<(String, &str)> = vec![
                ("higher on the ladder: stronger oxidising agent".into(), C_UP),
                ("lower on the ladder: stronger reducing agent".into(), RED),
                (format!("{} reduces the ion of {}", an.key, ca.key), GREEN),
                (format!("E°cell = {} - ({}) = {} V", vfmt(ca.e0), vfmt(an.e0), vfmt(e0)), C_DOWN),
                ("E°cell > 0: spontaneous".into(), GREEN),
                ("the reverse needs a power supply".into(), C_DIM),
            ];
            if swapped {
                lines.push(("swapped so E°cell > 0".into(), AMBER));
            }
            let eq = el::overall_equation(ca, an);
            created = draw(s, &cm, &id, &wid, "Electrochemical series", &lines, fade, &mut data, |c, d, l, _r, t| series_pic(c, d, l, t, &list, an, ca, e0, &eq))?;
            summary = format!("Series `{id}`: {} couples, {} reduces {} (E°cell {} V)", list.len(), an.key, ca.key, vfmt(e0));
        }
        "concentration_cell" => {
            let metal = couple(a.metal.as_deref().unwrap_or("Cu"), "metal")?;
            if metal.ox_aq == 0 || metal.red_aq != 0 {
                return Err(ToolError(format!("`{}` is not a metal in its own ion: a concentration cell needs one of Cu, Zn, Ag, Ni, Pb, Sn, Fe, ...", metal.key)));
            }
            let (cl, ch) = (pos(a.dilute_m.unwrap_or(0.01), "dilute_m")?, pos(a.conc_m.unwrap_or(1.0), "conc_m")?);
            if ch <= cl {
                return Err(ToolError("conc_m must be above dilute_m".into()));
            }
            let n = metal.n;
            let e = el::concentration_emf(n, temp, ch, cl);
            let dg = el::delta_g_kj(n, e);
            data["e"] = json!(e);
            data["e_cell"] = json!(e);
            data["e0_cell"] = json!(0.0);
            data["n"] = json!(n);
            data["ratio"] = json!(ch / cl);
            data["delta_g_kj"] = json!(dg);
            data["temp_k"] = json!(temp);
            let lines: Vec<(String, &str)> = vec![
                ("same metal, E° cell = 0 V".into(), C_DIM),
                (format!("anode: dilute {} M", sig(cl, 3)), RED),
                (format!("cathode: conc. {} M", sig(ch, 3)), C_UP),
                (format!("ratio = {}", sig(ch / cl, 4)), TXT),
                (format!("n = {n}"), TXT),
                ("E = (RT/nF) ln ratio".into(), C_DOWN),
                (format!("E = {} V at {} K", vfmt(e), sig(temp, 3)), C_DOWN),
                (format!("ΔG = -nFE = {} kJ/mol", sig(dg, 4)), GREEN),
                ("flows until the two are equal".into(), C_DIM),
            ];
            let ion = el::ox_species(metal);
            let eq = format!("{ion}(conc) -> {ion}(dil)");
            created = draw(s, &cm, &id, &wid, &format!("Concentration cell: {} | {}", metal.key, metal.key), &lines, fade, &mut data, |c, d, l, _r, t| {
                cell_pic(c, d, l, t, &Half { c: metal, m: cl, anode: true }, &Half { c: metal, m: ch, anode: false }, e, &eq)
            })?;
            summary = format!("Concentration cell `{id}`: E = {} V for a ratio of {}", vfmt(e), sig(ch / cl, 4));
        }
        _ => {
            let name = a.electrolyte.clone().unwrap_or_else(|| "NaCl".into());
            let ey = el::find_electrolyte(&name).ok_or_else(|| ToolError(format!("unknown electrolyte `{name}` ({})", el::electrolyte_names())))?;
            let molten = a.molten.unwrap_or(false);
            let (i, tt) = (pos(a.current.unwrap_or(2.0), "current")?, pos(a.time.unwrap_or(965.0), "time")?);
            let (cat, an) = el::electrolysis(ey, molten).map_err(ToolError)?;
            let q = el::charge(i, tt);
            let mol_e = q / el::F;
            let prod = |p: &el::Product| -> Result<serde_json::Value> {
                let mol = el::moles_of(p, q);
                let m_mol = rx::molar_mass(&rx::parse_formula(p.formula).map_err(ToolError)?);
                let mut v = json!({"product": p.formula, "mol": mol, "molar_mass": m_mol, "gas": p.gas, "half_equation": p.half, "n": p.n});
                v["mass_g"] = json!(mol * m_mol);
                if p.gas {
                    v["volume_l"] = json!(el::gas_volume_l(mol));
                }
                Ok(v)
            };
            let (pc, pa) = (prod(&cat)?, prod(&an)?);
            data["electrolyte"] = json!(ey.formula);
            data["molten"] = json!(molten);
            data["charge_c"] = json!(q);
            data["mol_electrons"] = json!(mol_e);
            data["cathode"] = pc.clone();
            data["anode"] = pa.clone();
            let read = |v: &serde_json::Value, p: &el::Product| -> String {
                let (mass, vol) = (v["mass_g"].as_f64().unwrap_or(0.0), v["volume_l"].as_f64());
                match vol {
                    Some(vl) if p.gas => format!("{}: {} L ({} g)", p.formula, sig(vl, 3), sig(mass, 3)),
                    _ => format!("{}: {} g", p.formula, sig(mass, 3)),
                }
            };
            let lines: Vec<(String, &str)> = vec![
                (format!("{}{}", if molten { "molten " } else { "" }, ey.formula) + if molten { "" } else { " (aq)" }, TXT),
                (format!("Q = It = {} C", sig(q, 4)), C_DOWN),
                (format!("n(e-) = Q/F = {mol_e:.4} mol"), C_DOWN),
                (format!("cathode: {}", cat.what), C_UP),
                (read(&pc, &cat), C_UP),
                (format!("anode: {}", an.what), RED),
                (read(&pa, &an), RED),
                ("m = (Q/F)(M/n)".into(), GREEN),
                ("gas at 25 °C, 1 atm".into(), C_DIM),
            ];
            let (hc, ha) = (cat.half.clone(), an.half.clone());
            let (cf, af) = (cat.formula, an.formula);
            let (cn, cm_g) = (cat.n, pc["molar_mass"].as_f64().unwrap_or(0.0));
            let (mass_c, vol_c) = (pc["mass_g"].as_f64().unwrap_or(0.0), pc["volume_l"].as_f64().unwrap_or(0.0));
            let title = format!("Electrolysis of {}{}", if molten { "molten " } else { "" }, ey.formula);
            created = draw(s, &cm, &id, &wid, &title, &lines, fade, &mut data, |c, d, l, _r, t| {
                electrolysis_pic(c, d, l, t, (ey, molten), (&hc, &ha), (cf, af, cat.gas, an.gas), (i, tt, q), (cn, cm_g, mass_c, vol_c))
            })?;
            summary = format!("Electrolysis `{id}`: {} at the cathode, {} at the anode; Q = {} C", cf, af, sig(q, 4));
        }
    }
    Ok(Outcome::new(summary).created(created).data(data))
}

/// The state written after `formula` in a half-equation: `Cl2(g)` gives `g`.
fn state_of(half: &str, formula: &str) -> String {
    half.split_once(&format!("{formula}("))
        .and_then(|(_, r)| r.split_once(')'))
        .map(|x| x.0.to_string())
        .unwrap_or_else(|| "g".into())
}

struct Half {
    c: &'static el::Couple,
    m: f64,
    anode: bool,
}

fn drop_states(s: &str) -> String {
    s.replace("(aq)", "")
}

/// Beaker outline with a liquid fill (card px).
#[allow(clippy::too_many_arguments)]
fn beaker(c: &mut Ctx, d: &mut Doc, l: &Card, n: &str, x: f64, w: f64, ybase: f64, hfull: f64, hliq: f64, col: &str, t: f64) -> Result<()> {
    poly(c, d, l, &format!("{n}l"), x + 3.0, ybase + 3.0, x + w - 3.0, ybase + hliq, col, 0.85, "#00000000", 0.0, t)?;
    line(c, d, l, &format!("{n}o"), &[(x, ybase + hfull), (x, ybase), (x + w, ybase), (x + w, ybase + hfull)], "#ffffff", 3.0, false, t)
}

/// A rod from `y0` to `y1` centred on `x`.
#[allow(clippy::too_many_arguments)]
fn rod(c: &mut Ctx, d: &mut Doc, l: &Card, n: &str, x: f64, y0: f64, y1: f64, wd: f64, col: &str, t: f64) -> Result<()> {
    poly(c, d, l, n, x - wd / 2.0, y0, x + wd / 2.0, y1, col, 1.0, "#ffffff", 1.5, t)?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn cell_pic(c: &mut Ctx, d: &mut Doc, l: &Card, t: f64, an: &Half, ca: &Half, e: f64, overall: &str) -> Result<()> {
    let (w, h) = (l.w(), l.h());
    let (xa, bw) = (0.07 * w, 0.30 * w);
    let (ybase, hfull, hliq) = (190.0, 200.0, 150.0);
    let rim = ybase + hfull;
    let wire_y = h - 103.0;
    let xl = (xa, xa + 0.3 * bw);
    let xr = (w - xa - bw, w - xa - 0.3 * bw);
    let bx = (xa + 0.72 * bw, w - xa - 0.72 * bw);
    let halves = [(an, xa, xl.1, "l"), (ca, w - xa - bw, xr.1, "r")];
    for (hf, x0, _, k) in &halves {
        beaker(c, d, l, k, *x0, bw, ybase, hfull, hliq, hf.c.soln, t)?;
    }
    // electrodes: a rod from inside the liquid up above the rim, the metal or inert platinum
    for (hf, _, xrod, k) in &halves {
        rod(c, d, l, &format!("{k}rod"), *xrod, ybase + 22.0, rim + 50.0, 18.0, hf.c.rod, t)?;
        txt(c, d, l, &format!("{k}el"), hf.c.electrode, *xrod - 24.0, rim + 26.0, 20.0, TXT, "right", t)?;
        let gas = hf.c.ox_side.contains("(g)") || hf.c.red_side.contains("(g)");
        if gas {
            for (j, dy) in [30.0, 62.0, 96.0].iter().enumerate() {
                disc(c, d, l, &format!("{k}bub{j}"), *xrod + 24.0 + 6.0 * (j % 2) as f64, ybase + 22.0 + dy, 7.0, "#d8e6f0", t)?;
            }
        }
    }
    // salt bridge: a U tube dipping into both solutions
    let by = rim + 50.0;
    line(c, d, l, "bridge", &[(bx.0, ybase + 50.0), (bx.0, by), (bx.1, by), (bx.1, ybase + 50.0)], "#b0bec5", 16.0, false, t)?;
    txt(c, d, l, "brt", "salt bridge (KNO3)", w / 2.0, by + 36.0, 20.0, "#b0bec5", "center", t)?;
    let mid = w / 2.0;
    arrow(c, d, l, "ba", (mid - 20.0, by), (mid - 110.0, by), "#0b1224", t)?;
    arrow(c, d, l, "bc", (mid + 20.0, by), (mid + 110.0, by), "#0b1224", t)?;
    math(c, d, l, "bai", "\\ce{NO3-}", mid - 65.0, by - 28.0, 22.0, C_DOWN, "center", t)?;
    math(c, d, l, "bci", "\\ce{K+}", mid + 65.0, by - 28.0, 22.0, C_DOWN, "center", t)?;
    // wire and voltmeter
    line(c, d, l, "wl", &[(xl.1, rim + 50.0), (xl.1, wire_y), (mid - 46.0, wire_y)], "#ffffff", 3.0, false, t)?;
    line(c, d, l, "wr", &[(mid + 46.0, wire_y), (xr.1, wire_y), (xr.1, rim + 50.0)], "#ffffff", 3.0, false, t)?;
    disc(c, d, l, "vm", mid, wire_y, 46.0, "#0b1224", t)?;
    txt(c, d, l, "vt", &format!("{} V", vfmt(e)), mid, wire_y, 20.0, "#ffffff", "center", t)?;
    arrow(c, d, l, "el1", (xl.1 + 40.0, wire_y - 0.0), (mid - 90.0, wire_y), C_UP, t)?;
    arrow(c, d, l, "el2", (mid + 90.0, wire_y), (xr.1 - 40.0, wire_y), C_UP, t)?;
    math(c, d, l, "ee1", "\\ce{e-}", (xl.1 + mid) / 2.0 - 25.0, wire_y + 28.0, 24.0, C_UP, "center", t)?;
    math(c, d, l, "ee2", "\\ce{e-}", (xr.1 + mid) / 2.0 + 25.0, wire_y + 28.0, 24.0, C_UP, "center", t)?;
    // labels under the beakers
    for (hf, x0, _, k) in &halves {
        let cx = x0 + bw / 2.0;
        let (tag, col) = if hf.anode { ("anode (-): oxidation", RED) } else { ("cathode (+): reduction", C_UP) };
        txt(c, d, l, &format!("{k}tag"), tag, cx, ybase - 28.0, 22.0, col, "center", t)?;
        let ion = el::ox_species(hf.c);
        let ion = ion.split(" + ").next().unwrap_or(ion);
        let species = if hf.c.ox_aq > 0 { ion } else { hf.c.red_side };
        let sol = format!("{},\\ {}\\ \\text{{M}}", ce(species.trim_start_matches(|d: char| d.is_ascii_digit())), sig(hf.m, 3));
        math(c, d, l, &format!("{k}sol"), &sol, cx, ybase - 66.0, 22.0, TXT, "center", t)?;
        math(c, d, l, &format!("{k}he"), &ce(&drop_states(&el::half_equation(hf.c, hf.anode))), cx, ybase - 104.0, 22.0, col, "center", t)?;
    }
    math(c, d, l, "all", &ce(overall), w / 2.0, 36.0, 26.0, C_DOWN, "center", t)?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn nernst_pic(c: &mut Ctx, d: &mut Doc, l: &Card, t: f64, cp: (&el::Couple, &el::Couple), e0: f64, n: u32, temp: f64, lq: f64, e: f64, lk: f64, dg: f64) -> Result<()> {
    let slope = -el::rt_nf(n, temp) * std::f64::consts::LN_10;
    let span = lk.max(lq).max(10.0) - lq.min(0.0).min(-0.0);
    let (xmin, xmax) = ((lq.min(0.0) - 0.06 * span).floor(), (lk.max(lq) + 0.12 * span).ceil());
    let y_at = |x: f64| e0 + slope * x;
    let bottom = y_at(xmax).min(0.0);
    let ylo = bottom - 0.25 * (y_at(xmin) - bottom);
    let yhi = y_at(xmin) + 0.30 * (y_at(xmin) - ylo);
    let pl = Plot { x0: 100.0, y0: 205.0, x1: l.w() - 34.0, y1: l.h() - 112.0, xr: (xmin, xmax), yr: (ylo, yhi) };
    axes(c, d, l, "na", &pl, "log Q (Q = reaction quotient)", "E (V)", &ticks_range(xmin, xmax, 8.0), &ticks_range((ylo * 10.0).ceil() / 10.0, yhi, 6.0), t)?;
    line(c, d, l, "zero", &[pl.px(xmin, 0.0), pl.px(xmax, 0.0)], C_DIM, 1.5, true, t)?;
    line(c, d, l, "ln", &[pl.px(xmin, y_at(xmin)), pl.px(xmax, y_at(xmax))], PAL[1], 5.0, false, t)?;
    let (p0, pq, pk) = (pl.px(0.0, e0), pl.px(lq, e), pl.px(lk, 0.0));
    if lq.abs() > 1e-9 {
        dot(c, d, l, "d0", p0.0, p0.1, 8.0, C_DOWN, t)?;
        txt(c, d, l, "l0", &format!("E° = {} V", vfmt(e0)), p0.0 + 14.0, p0.1 + 28.0, 22.0, C_DOWN, "left", t)?;
        dot(c, d, l, "dq", pq.0, pq.1, 9.0, PAL[3], t)?;
        let q_lbl = format!("log Q = {}: E = {} V", sig(lq, 3), vfmt(e));
        txt(c, d, l, "lq", &q_lbl, pq.0 + 14.0, pq.1 + 70.0, 22.0, PAL[3], "left", t)?;
    } else {
        dot(c, d, l, "dq", pq.0, pq.1, 9.0, PAL[3], t)?;
        txt(c, d, l, "lq", &format!("Q = 1: E = E° = {} V", vfmt(e0)), pq.0 + 14.0, pq.1 + 28.0, 22.0, PAL[3], "left", t)?;
    }
    dot(c, d, l, "dk", pk.0, pk.1, 9.0, RED, t)?;
    txt(c, d, l, "lk", &format!("equilibrium: E = 0, log K = {}", sig(lk, 3)), pk.0 - 12.0, pk.1 - 26.0, 22.0, RED, "right", t)?;
    let (_, _) = cp;
    math(c, d, l, "f1", "E=E^\\circ-\\frac{RT}{nF}\\ln Q", 28.0, 112.0, 28.0, TXT, "left", t)?;
    math(c, d, l, "f2", &format!("E={}\\,{}\\,{}\\log_{{10}}Q\\quad\\ln K=\\frac{{nFE^\\circ}}{{RT}}", vfmt(e0), if slope < 0.0 { "-" } else { "+" }, sig(slope.abs(), 3)), 28.0, 52.0, 26.0, PAL[1], "left", t)?;
    txt(c, d, l, "gd", &format!("ΔG = -nFE = {} kJ/mol", sig(dg, 4)), l.w() - 28.0, 100.0, 22.0, GREEN, "right", t)
}

#[allow(clippy::too_many_arguments)]
fn series_pic(c: &mut Ctx, d: &mut Doc, l: &Card, t: f64, list: &[&el::Couple], an: &el::Couple, ca: &el::Couple, e0: f64, overall: &str) -> Result<()> {
    let (w, h) = (l.w(), l.h());
    let (ytop, ybot) = (h - 125.0, 105.0);
    let step = if list.len() > 1 { (ytop - ybot) / (list.len() - 1) as f64 } else { 0.0 };
    let ry = |i: usize| ytop - step * i as f64;
    txt(c, d, l, "h1", "E° (V)", 120.0, h - 82.0, 22.0, C_DIM, "right", t)?;
    txt(c, d, l, "h2", "reduction half-reaction", 170.0, h - 82.0, 22.0, C_DIM, "left", t)?;
    let row = |k: &str| list.iter().position(|x| x.key == k);
    let (ia, ic) = (row(an.key).unwrap_or(0), row(ca.key).unwrap_or(0));
    for (i, cp) in list.iter().enumerate() {
        let y = ry(i);
        let hl = if i == ia {
            Some(RED)
        } else if i == ic {
            Some(C_UP)
        } else {
            None
        };
        if let Some(col) = hl {
            let half = (step.max(30.0) * 0.5).min(16.0);
            c.add(d, json!({"id": format!("{}_band{i}", c.id), "label": "tile", "type": "polygon", "on": c.wid, "closed": true, "color": col, "width": 1, "fill": col, "fill_opacity": 0.22, "points": [l.pt(18.0, y - half), l.pt(w - 240.0, y - half), l.pt(w - 240.0, y + half), l.pt(18.0, y + half)]}), false, t)?;
        }
        txt(c, d, l, &format!("e{i}"), &volts(cp.e0), 120.0, y, 22.0, hl.unwrap_or(TXT), "right", t)?;
        math(c, d, l, &format!("r{i}"), &format!("\\ce{{{} <=> {}}}", cp.ox_side, drop_states(cp.red_side)), 170.0, y, 22.0, hl.unwrap_or(TXT), "left", t)?;
    }
    let ax = w - 215.0;
    line(c, d, l, "ladder", &[(ax, ry(list.len() - 1) - 8.0), (ax, ry(0) + 8.0)], C_DIM, 1.5, true, t)?;
    arrow(c, d, l, "spont", (ax, ry(ia)), (ax, ry(ic) - 6.0), GREEN, t)?;
    let ym = (ry(ia) + ry(ic)) / 2.0;
    txt(c, d, l, "sp", "spontaneous", w - 24.0, ym + 16.0, 22.0, GREEN, "right", t)?;
    txt(c, d, l, "sv", &format!("E°cell {} V", vfmt(e0)), w - 24.0, ym - 16.0, 22.0, GREEN, "right", t)?;
    txt(c, d, l, "so", "stronger oxidiser", w - 24.0, h - 82.0, 20.0, C_UP, "right", t)?;
    txt(c, d, l, "sr", "stronger reducer", w - 24.0, 72.0, 20.0, RED, "right", t)?;
    math(c, d, l, "all", &ce(overall), w / 2.0 - 40.0, 36.0, 26.0, C_DOWN, "center", t)?;
    Ok(())
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn electrolysis_pic(c: &mut Ctx, d: &mut Doc, l: &Card, t: f64, ey: (&el::Electrolyte, bool), halves: (&str, &str), forms: (&str, &str, bool, bool), cur: (f64, f64, f64), cathode: (f64, f64, f64, f64)) -> Result<()> {
    let (w, h) = (l.w(), l.h());
    let (e, molten) = ey;
    let (hc, ha) = halves;
    let (cf, af, cgas, agas) = forms;
    let (i, tt, q) = cur;
    let (cn, cmass, mass_c, vol_c) = cathode;
    let (bx, bw, ybase, hfull, hliq) = (0.14 * w, 0.72 * w, 225.0, 200.0, 150.0);
    let rim = ybase + hfull;
    let wire_y = h - 103.0;
    let (xc, xa) = (bx + 0.26 * bw, bx + 0.74 * bw);
    let liq = if molten { "#a55a2e" } else { "#2a6f97" };
    beaker(c, d, l, "bk", bx, bw, ybase, hfull, hliq, liq, t)?;
    // electrodes (graphite), a coat of metal or bubbles at each
    let rod_col = "#546e7a";
    for (k, x, gas, f) in [("c", xc, cgas, cf), ("a", xa, agas, af)] {
        if !gas && k == "c" {
            rod(c, d, l, "ccoat", x, ybase + 24.0, ybase + 110.0, 34.0, if f == "Cu" { "#d2691e" } else { "#cfd8dc" }, t)?;
        }
        rod(c, d, l, &format!("{k}rod"), x, ybase + 22.0, rim + 50.0, 20.0, rod_col, t)?;
        if gas || k == "a" {
            for (j, (dx, dy)) in [(26.0, 30.0), (36.0, 70.0), (24.0, 108.0), (-26.0, 52.0), (-34.0, 92.0)].iter().enumerate() {
                disc(c, d, l, &format!("{k}bub{j}"), x + dx, ybase + dy, 7.0, "#d8e6f0", t)?;
            }
        }
        let st = state_of(if k == "c" { hc } else { ha }, f);
        let (px, al) = if k == "c" { (x - 22.0, "right") } else { (x + 22.0, "left") };
        math(c, d, l, &format!("{k}pr"), &ce(&format!("{f}({st})")), px, rim + 28.0, 24.0, if k == "c" { C_UP } else { RED }, al, t)?;
    }
    // power supply: long plate = +, short plate = -
    let mid = w / 2.0;
    line(c, d, l, "bp", &[(mid + 12.0, wire_y - 26.0), (mid + 12.0, wire_y + 26.0)], "#ffffff", 5.0, false, t)?;
    line(c, d, l, "bn", &[(mid - 12.0, wire_y - 14.0), (mid - 12.0, wire_y + 14.0)], "#ffffff", 9.0, false, t)?;
    txt(c, d, l, "ps", "+", mid + 34.0, wire_y + 10.0, 24.0, RED, "center", t)?;
    txt(c, d, l, "ns", "-", mid - 36.0, wire_y + 10.0, 24.0, C_UP, "center", t)?;
    line(c, d, l, "wl", &[(mid - 12.0, wire_y), (xc, wire_y), (xc, rim + 50.0)], "#ffffff", 3.0, false, t)?;
    line(c, d, l, "wr", &[(mid + 12.0, wire_y), (xa, wire_y), (xa, rim + 50.0)], "#ffffff", 3.0, false, t)?;
    txt(c, d, l, "pw", "power supply", mid, wire_y - 46.0, 20.0, C_DIM, "center", t)?;
    arrow(c, d, l, "e1", (mid - 60.0, wire_y), (xc + 40.0, wire_y), C_UP, t)?;
    arrow(c, d, l, "e2", (xa - 40.0, wire_y), (mid + 60.0, wire_y), C_UP, t)?;
    math(c, d, l, "ee1", "\\ce{e-}", (mid + xc) / 2.0 - 30.0, wire_y + 28.0, 24.0, C_UP, "center", t)?;
    math(c, d, l, "ee2", "\\ce{e-}", (mid + xa) / 2.0 + 30.0, wire_y + 28.0, 24.0, C_UP, "center", t)?;
    // labels under the beaker
    txt(c, d, l, "ctag", "cathode (-): reduction", 0.25 * w, ybase - 28.0, 22.0, C_UP, "center", t)?;
    txt(c, d, l, "atag", "anode (+): oxidation", 0.75 * w, ybase - 28.0, 22.0, RED, "center", t)?;
    math(c, d, l, "che", &ce(&drop_states(hc)), 0.25 * w, ybase - 66.0, 22.0, C_UP, "center", t)?;
    math(c, d, l, "ahe", &ce(&drop_states(ha)), 0.75 * w, ybase - 66.0, 22.0, RED, "center", t)?;
    let lab = format!("{}{},\\ I={}\\,\\text{{A}},\\ t={}\\,\\text{{s}}", if molten { "\\text{molten}\\ " } else { "" }, ce(e.tex), sig(i, 3), sig(tt, 4));
    math(c, d, l, "cond", &lab, mid, ybase - 104.0, 22.0, TXT, "center", t)?;
    let (mol_unit, val) = if cgas { ("L", sig(vol_c, 3)) } else { ("g", sig(mass_c, 3)) };
    let eq = format!("m=\\frac{{Q}}{{F}}\\frac{{M}}{{n}}=\\frac{{{}}}{{96485}}\\cdot\\frac{{{}}}{{{}}}", sig(q, 4), sig(cmass, 4), cn);
    if cgas {
        math(c, d, l, "far", &format!("V=\\frac{{Q}}{{nF}}V_m={}\\,\\text{{L}}", val), mid, 50.0, 26.0, GREEN, "center", t)?;
    } else {
        math(c, d, l, "far", &format!("{eq}={}\\,\\text{{{mol_unit}}}", val), mid, 50.0, 26.0, GREEN, "center", t)?;
    }
    Ok(())
}
