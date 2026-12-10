//! Chemistry toolset: `chem_solutions`. Four modes: `solubility` (curves from a small data set), `concentration` (molarity, mass %,
//! ppm and dilution), `colligative` (boiling and freezing shifts, osmotic pressure) and `ksp` (solubility product, common ion,
//! Q against Ksp). The maths lives in `crate::chemistry::solution`.
use super::chem_acidbase::{pos, sci};
use super::chem_card::*;
use super::chem_plot::*;
use super::chem_reaction::sig;
use super::physics_gauss::{fin, Card, Ctx};
use crate::chemistry::react as rx;
use crate::chemistry::solution as so;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("chem_solutions", "chemistry", 2, "Solutions, `mode` solubility | concentration | colligative | ksp. `solubility` (default): solubility in g per 100 g of water against temperature 0 to 100 C for `salts` (default KNO3, NaCl, KCl, NH4Cl, Ce2(SO4)3; also NaNO3, KClO3; rounded textbook values, linear between 10 C points) with the first salt (or `salt`) as the highlighted curve: below it unsaturated, on it saturated, above it excess solid. `temperature` (default 80) and `cool_to` (default 20) in C and `mass` (g of the salt per 100 g of water, default the saturated amount at `temperature`) give the crystallisation reading: the mass that crystallises on cooling is mass minus the solubility at `cool_to`. `concentration`: dissolve `mass_g` (default 29.22) of `solute` (default NaCl) to make `volume_ml` (default 500) of solution of `density` g/mL (default 1.0): molarity, mass %, ppm and molality; then dilute to `final_ml` (default 400) at `target_m` (default a quarter of the molarity) with C1V1 = C2V2: the volume V1 to take and the water to add, as a two-beaker picture. `colligative`: `solute` (a formula such as NaCl, CaCl2, C6H12O6, or glucose, sucrose, urea; or the van 't Hoff factor `i`) at `molality` (default 1) in water: boiling-point elevation delta Tb = i Kb m (Kb 0.512) and freezing-point depression delta Tf = i Kf m (Kf 1.86) as a pressure-temperature phase diagram of the pure solvent and the solution, and the osmotic pressure pi = i M R T for `molarity` (default the molality) at `temp_c` (default 25). `ksp`: `salt` (AgCl default, AgBr, AgI, BaSO4, CaCO3, PbSO4, CaF2, PbI2, Mg(OH)2, Ag2CrO4) or your own `ksp` with `ions` [m, n]; the solubility s from Ksp exactly, the common-ion effect for `common_m` mol/L of a shared ion (`common_ion` anion or cation, default anion) and the ion product Q against Ksp for `cation_m` and `anion_m` mol/L (default 1e-4 each): Q above Ksp gives a precipitate. Needs a big drawing area (at least 900 by 520 px): make the world fill the canvas with phys_world rect [0, 0, 1280, 720], ground false, axes false, scale_bar false, axis_labels false. Static layout, revealed over 0.8 s and held `hold` seconds (default 5); 2.5D card look by default, `style: \"flat\"` opts out. Refuses an unknown mode, salt or solute, temperatures outside 0 to 100 C, a dilution to a higher concentration and an option used in a mode that does not take it. Returns the mode and per mode: solubility_t1, solubility_t2, crystallises_g, undissolved_g, state (solubility); molarity, moles, mass_percent, ppm, molality, v1_ml, water_ml (concentration); i, delta_tb, delta_tf, tb, tf, osmotic_atm, osmotic_kpa (colligative); ksp, solubility, solubility_common, q, precipitate (ksp).", SolutionsArgs, r#"{"id":"so","mode":"colligative","solute":"NaCl","molality":1}"#, chem_solutions)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SolutionsArgs {
    /// Id prefix (default `so`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `solubility` (default), `concentration`, `colligative` or `ksp`.
    pub mode: Option<String>,
    /// Salts to plot (solubility only).
    pub salts: Option<Vec<String>>,
    /// The highlighted salt (solubility; default the first of `salts`) or the sparingly soluble salt (ksp; default AgCl).
    pub salt: Option<String>,
    /// Starting temperature in C (solubility only; default 80).
    pub temperature: Option<f64>,
    /// Temperature to cool to in C (solubility only; default 20).
    pub cool_to: Option<f64>,
    /// Grams of salt per 100 g of water (solubility only; default saturated at `temperature`).
    pub mass: Option<f64>,
    /// Solute formula or name (concentration, colligative; default NaCl).
    pub solute: Option<String>,
    /// Mass of solute in g (concentration only; default 29.22).
    pub mass_g: Option<f64>,
    /// Volume of solution in mL (concentration only; default 500).
    pub volume_ml: Option<f64>,
    /// Density of the solution in g/mL (concentration only; default 1.0).
    pub density: Option<f64>,
    /// Concentration to dilute to in mol/L (concentration only; default a quarter of the molarity).
    pub target_m: Option<f64>,
    /// Final volume in mL after dilution (concentration only; default 400).
    pub final_ml: Option<f64>,
    /// van 't Hoff factor, overriding the one looked up from `solute` (colligative only).
    pub i: Option<f64>,
    /// Molality in mol/kg (colligative only; default 1).
    pub molality: Option<f64>,
    /// Molarity in mol/L for the osmotic pressure (colligative only; default the molality).
    pub molarity: Option<f64>,
    /// Temperature in C for the osmotic pressure (colligative only; default 25).
    pub temp_c: Option<f64>,
    /// Ksp of your own salt (ksp only).
    pub ksp: Option<f64>,
    /// Ions per formula unit `[cations, anions]` of your own salt (ksp only; default [1, 1]).
    pub ions: Option<[u32; 2]>,
    /// Concentration in mol/L of a common ion already in the solution (ksp only).
    pub common_m: Option<f64>,
    /// `anion` (default) or `cation`: which ion `common_m` is (ksp only).
    pub common_ion: Option<String>,
    /// Cation concentration in mol/L for Q (ksp only; default 1e-4).
    pub cation_m: Option<f64>,
    /// Anion concentration in mol/L for Q (ksp only; default 1e-4).
    pub anion_m: Option<f64>,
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

#[allow(clippy::needless_late_init)]
fn chem_solutions(s: &mut Session, a: SolutionsArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "so".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let hold = fin(a.hold.unwrap_or(5.0), "hold")?;
    if hold <= 0.0 {
        return Err(ToolError("hold must be positive".into()));
    }
    let mode = a.mode.clone().unwrap_or_else(|| "solubility".into()).to_lowercase();
    if !["solubility", "concentration", "colligative", "ksp"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (`solubility`, `concentration`, `colligative` or `ksp`)")));
    }
    let only = |given: bool, name: &str, ms: &[&str]| -> Result<()> {
        if given && !ms.contains(&mode.as_str()) {
            return Err(ToolError(format!("{name} is for mode {} only", ms.iter().map(|m| format!("`{m}`")).collect::<Vec<_>>().join(" or "))));
        }
        Ok(())
    };
    only(a.salts.is_some() || a.temperature.is_some() || a.cool_to.is_some() || a.mass.is_some(), "salts, temperature, cool_to and mass", &["solubility"])?;
    only(a.salt.is_some(), "salt", &["solubility", "ksp"])?;
    only(a.solute.is_some(), "solute", &["concentration", "colligative"])?;
    only(a.mass_g.is_some() || a.volume_ml.is_some() || a.density.is_some() || a.target_m.is_some() || a.final_ml.is_some(), "mass_g, volume_ml, density, target_m and final_ml", &["concentration"])?;
    only(a.i.is_some() || a.molality.is_some() || a.molarity.is_some() || a.temp_c.is_some(), "i, molality, molarity and temp_c", &["colligative"])?;
    only(a.ksp.is_some() || a.ions.is_some() || a.common_m.is_some() || a.common_ion.is_some() || a.cation_m.is_some() || a.anion_m.is_some(), "ksp, ions, common_m, common_ion, cation_m and anion_m", &["ksp"])?;
    let cm = Common { wid: &wid, hold, rect: a.rect, size: a.size, style: &a.style, start: a.start };
    let fade = a.fade_out.unwrap_or(false);
    let mut data = json!({"mode": mode});
    let created;
    let summary;
    match mode.as_str() {
        "solubility" => {
            let names = a.salts.clone().unwrap_or_else(|| ["KNO3", "NaCl", "KCl", "NH4Cl", "Ce2(SO4)3"].iter().map(|x| x.to_string()).collect());
            let find = |n: &str| so::find_salt(n).ok_or_else(|| ToolError(format!("unknown salt `{n}` ({})", so::SALTS.iter().map(|x| x.name).collect::<Vec<_>>().join(", "))));
            let mut salts = vec![];
            for n in &names {
                salts.push(find(n)?);
            }
            if salts.is_empty() || salts.len() > 6 {
                return Err(ToolError("`salts` is one to six salts".into()));
            }
            let main = match &a.salt {
                Some(n) => find(n)?,
                None => salts[0],
            };
            if !salts.iter().any(|x| x.name == main.name) {
                salts.insert(0, main);
            }
            let (t1, t2) = (fin(a.temperature.unwrap_or(80.0), "temperature")?, fin(a.cool_to.unwrap_or(20.0), "cool_to")?);
            if !(0.0..=100.0).contains(&t1) || !(0.0..=100.0).contains(&t2) {
                return Err(ToolError("temperature and cool_to must be between 0 and 100 °C".into()));
            }
            let (s1, s2) = (so::solubility(main, t1), so::solubility(main, t2));
            let mass = a.mass.map(|m| pos(m, "mass")).transpose()?.unwrap_or(s1);
            let (undiss, cryst) = ((mass - s1).max(0.0), (mass - s2).max(0.0));
            let state = if mass < s1 - 1e-9 { "unsaturated" } else if mass <= s1 + 1e-9 { "saturated" } else { "saturated with undissolved solid" };
            data["solubility_t1"] = json!(s1);
            data["solubility_t2"] = json!(s2);
            data["mass"] = json!(mass);
            data["undissolved_g"] = json!(undiss);
            data["crystallises_g"] = json!(cryst);
            data["state"] = json!(state);
            let lines: Vec<(String, &str)> = vec![
                (format!("{} in 100 g of water", main.name), TXT),
                (format!("{} g at {} °C: {}", sig(mass, 4), sig(t1, 3), state), C_DOWN),
                (format!("solubility at {} °C: {} g", sig(t1, 3), sig(s1, 4)), C_UP),
                (format!("solubility at {} °C: {} g", sig(t2, 3), sig(s2, 4)), C_UP),
                (if cryst > 1e-9 { format!("cooling to {} °C: {} g crystallise", sig(t2, 3), sig(cryst, 4)) } else { format!("cooling to {} °C: nothing crystallises", sig(t2, 3)) }, if cryst > 1e-9 { GREEN } else { C_DIM }),
                ("on the curve: saturated".into(), C_DIM),
                ("below: unsaturated".into(), C_DIM),
            ];
            created = draw(s, &cm, &id, &wid, "Solubility curves", &lines, fade, &mut data, |c, d, l, _r, t| solubility(c, d, l, t, &salts, main, (t1, t2), mass))?;
            summary = format!("Solubility `{id}`: {} g of {} crystallise on cooling {} °C to {} °C", sig(cryst, 4), main.name, sig(t1, 3), sig(t2, 3));
        }
        "concentration" => {
            let name = a.solute.clone().unwrap_or_else(|| "NaCl".into());
            let m_mol = rx::molar_mass(&rx::parse_formula(&name).map_err(ToolError)?);
            let mass = pos(a.mass_g.unwrap_or(29.22), "mass_g")?;
            let vml = pos(a.volume_ml.unwrap_or(500.0), "volume_ml")?;
            let rho = pos(a.density.unwrap_or(1.0), "density")?;
            let moles = mass / m_mol;
            let molarity = moles / (vml / 1000.0);
            let msol = rho * vml;
            if mass >= msol {
                return Err(ToolError("the solute mass must be below the mass of the solution (volume x density)".into()));
            }
            let pct = 100.0 * mass / msol;
            let ppm = 1e6 * mass / msol;
            let molal = moles / ((msol - mass) / 1000.0);
            let c2 = pos(a.target_m.unwrap_or(molarity / 4.0), "target_m")?;
            let v2 = pos(a.final_ml.unwrap_or(400.0), "final_ml")?;
            if c2 > molarity * (1.0 + 1e-12) {
                return Err(ToolError(format!("target_m ({}) is above the solution's {} mol/L: diluting can only lower the concentration", sig(c2, 4), sig(molarity, 4))));
            }
            let v1 = c2 * v2 / molarity;
            data["molar_mass"] = json!(m_mol);
            data["moles"] = json!(moles);
            data["molarity"] = json!(molarity);
            data["mass_percent"] = json!(pct);
            data["ppm"] = json!(ppm);
            data["molality"] = json!(molal);
            data["v1_ml"] = json!(v1);
            data["water_ml"] = json!(v2 - v1);
            data["c2"] = json!(c2);
            let lines: Vec<(String, &str)> = vec![
                (format!("{} g {} = {} mol", sig(mass, 4), name, sig(moles, 4)), TXT),
                (format!("in {} mL: {} mol/L", sig(vml, 4), sig(molarity, 4)), C_DOWN),
                (format!("mass %: {} %", sig(pct, 4)), C_UP),
                (format!("ppm: {}", sig(ppm, 5)), C_UP),
                (format!("molality: {} mol/kg", sig(molal, 4)), C_UP),
                (format!("dilute to {} mol/L, {} mL", sig(c2, 4), sig(v2, 4)), GREEN),
                (format!("take V1 = {} mL", sig(v1, 4)), GREEN),
                (format!("add {} mL of water", sig(v2 - v1, 4)), GREEN),
                ("moles of solute stay the same".into(), C_DIM),
            ];
            created = draw(s, &cm, &id, &wid, "Concentration and dilution", &lines, fade, &mut data, |c, d, l, _r, t| concentration(c, d, l, t, &name, (mass, moles, vml), molarity, (c2, v2, v1)))?;
            summary = format!("Concentration `{id}`: {} mol/L; dilute to {} mol/L by taking {} mL and adding {} mL of water", sig(molarity, 4), sig(c2, 4), sig(v1, 4), sig(v2 - v1, 4));
        }
        "colligative" => {
            let name = a.solute.clone().unwrap_or_else(|| "NaCl".into());
            let i = match a.i {
                Some(v) => pos(v, "i")?,
                None => so::van_t_hoff(&name).ok_or_else(|| ToolError(format!("no van 't Hoff factor for `{name}` (NaCl, KCl, KNO3, NaOH, CaCl2, MgCl2, Na2SO4, K2SO4, AlCl3, Al2(SO4)3, glucose, sucrose, urea): give `i`")))?,
            };
            let m = pos(a.molality.unwrap_or(1.0), "molality")?;
            let mol = pos(a.molarity.unwrap_or(m), "molarity")?;
            let tc = fin(a.temp_c.unwrap_or(25.0), "temp_c")?;
            if tc <= -273.15 {
                return Err(ToolError("temp_c must be above absolute zero".into()));
            }
            let (dtb, dtf) = (so::delta_t(i, so::KB_WATER, m), so::delta_t(i, so::KF_WATER, m));
            let pi = so::osmotic_atm(i, mol, tc + 273.15);
            data["i"] = json!(i);
            data["delta_tb"] = json!(dtb);
            data["delta_tf"] = json!(dtf);
            data["tb"] = json!(100.0 + dtb);
            data["tf"] = json!(-dtf);
            data["osmotic_atm"] = json!(pi);
            data["osmotic_kpa"] = json!(pi * 101.325);
            let lines: Vec<(String, &str)> = vec![
                (format!("{}: i = {}, m = {} mol/kg", name, sig(i, 3), sig(m, 4)), TXT),
                (format!("boils {} K higher: {} °C", sig(dtb, 4), sig(100.0 + dtb, 5)), RED),
                (format!("freezes {} K lower: {} °C", sig(dtf, 4), sig(-dtf, 4)), PAL[0]),
                (format!("osmotic pressure ({} mol/L, {} °C):", sig(mol, 3), sig(tc, 3)), TXT),
                (format!("  {} atm = {} kPa", sig(pi, 4), sig(pi * 101.325, 4)), GREEN),
                ("Kb = 0.512, Kf = 1.86 K kg/mol".into(), C_DIM),
                ("depends on particle count, not kind".into(), C_DIM),
            ];
            created = draw(s, &cm, &id, &wid, "Colligative properties", &lines, fade, &mut data, |c, d, l, _r, t| colligative(c, d, l, t, i, m, mol, tc, (dtb, dtf, pi)))?;
            summary = format!("Colligative `{id}`: delta Tb {} K, delta Tf {} K, pi {} atm", sig(dtb, 4), sig(dtf, 4), sig(pi, 4));
        }
        _ => {
            let (name, cat, an, m, n, ksp) = match (&a.salt, a.ksp) {
                (_, Some(k)) => {
                    let ions = a.ions.unwrap_or([1, 1]);
                    if ions[0] == 0 || ions[1] == 0 {
                        return Err(ToolError("ions are counts of at least 1".into()));
                    }
                    (a.salt.clone().unwrap_or_else(|| "MX".into()), "M".to_string(), "X".to_string(), ions[0], ions[1], pos(k, "ksp")?)
                }
                (n, None) => {
                    if a.ions.is_some() {
                        return Err(ToolError("`ions` goes with your own `ksp`".into()));
                    }
                    let k = so::find_ksp_salt(n.as_deref().unwrap_or("AgCl")).ok_or_else(|| ToolError(format!("unknown salt `{}` ({}); or give your own `ksp`", n.clone().unwrap_or_default(), so::KSP_SALTS.iter().map(|x| x.name).collect::<Vec<_>>().join(", "))))?;
                    (k.name.to_string(), k.cation.to_string(), k.anion.to_string(), k.m, k.n, k.ksp)
                }
            };
            let s0 = so::ksp_solubility(ksp, m, n);
            let common = a.common_m.map(|v| pos(v, "common_m")).transpose()?;
            let ci = a.common_ion.clone().unwrap_or_else(|| "anion".into()).to_lowercase();
            if !["anion", "cation"].contains(&ci.as_str()) {
                return Err(ToolError("common_ion is `anion` or `cation`".into()));
            }
            if a.common_ion.is_some() && common.is_none() {
                return Err(ToolError("common_ion needs common_m".into()));
            }
            let sc = common.map(|cc| if ci == "anion" { so::ksp_common(ksp, m, n, 0.0, cc) } else { so::ksp_common(ksp, m, n, cc, 0.0) });
            let (cq, aq) = (pos(a.cation_m.unwrap_or(1e-4), "cation_m")?, pos(a.anion_m.unwrap_or(1e-4), "anion_m")?);
            let q = so::ion_product(cq, aq, m, n);
            let ppt = q > ksp * (1.0 + 1e-9);
            data["ksp"] = json!(ksp);
            data["solubility"] = json!(s0);
            data["solubility_common"] = json!(sc);
            data["q"] = json!(q);
            data["precipitate"] = json!(ppt);
            data["ions"] = json!([m, n]);
            let mut lines: Vec<(String, &str)> = vec![
                (format!("{name}: Ksp = {}", sci(ksp)), C_DOWN),
                (format!("s = {} mol/L in water", sci(s0)), C_UP),
            ];
            if let (Some(cc), Some(sv)) = (common, sc) {
                lines.push((format!("with {} mol/L common {ci}:", sig(cc, 3)), TXT));
                lines.push((format!("s = {} mol/L", sci(sv)), GREEN));
                lines.push((format!("{} times less soluble", sig(s0 / sv, 3)), GREEN));
            }
            lines.push((format!("Q = {}", sci(q)), TXT));
            lines.push((if ppt { "Q > Ksp: precipitate forms".to_string() } else if (q - ksp).abs() <= ksp * 1e-9 { "Q = Ksp: just saturated".to_string() } else { "Q < Ksp: no precipitate".to_string() }, if ppt { RED } else { GREEN }));
            let (ce, ae) = (cat.clone(), an.clone());
            created = draw(s, &cm, &id, &wid, "Solubility product", &lines, fade, &mut data, |c, d, l, _r, t| ksp_pic(c, d, l, t, (&name, &ce, &ae), (m, n), (ksp, s0, sc, common), (q, ppt)))?;
            summary = format!("Ksp `{id}`: {name} s = {} mol/L, Q {} Ksp", sci(s0), if ppt { ">" } else { "<=" });
        }
    }
    Ok(Outcome::new(summary).created(created).data(data))
}

#[allow(clippy::too_many_arguments)]
fn solubility(c: &mut Ctx, d: &mut Doc, l: &Card, t: f64, salts: &[&so::Salt], main: &so::Salt, tt: (f64, f64), mass: f64) -> Result<()> {
    let ymax = salts.iter().map(|x| x.data.iter().cloned().fold(0.0, f64::max)).fold(0.0, f64::max).max(mass) * 1.06;
    let pl = Plot { x0: 96.0, y0: 96.0, x1: l.w() - 34.0, y1: l.h() - 112.0, xr: (0.0, 100.0), yr: (0.0, ymax) };
    axes(c, d, l, "sa", &pl, "temperature (°C)", "solubility (g per 100 g water)", &ticks_range(0.0, 100.0, 5.0), &ticks_range(0.0, ymax, 6.0), t)?;
    let under: Vec<(f64, f64)> = std::iter::once(pl.px(0.0, 0.0)).chain((0..=50).map(|k| pl.px(2.0 * k as f64, so::solubility(main, 2.0 * k as f64)))).chain(std::iter::once(pl.px(100.0, 0.0))).collect();
    area(c, d, l, "un", &under, PAL[0], 0.10, "#00000000", 0.0, t)?;
    let mut ci = 0;
    for (k, sl) in salts.iter().enumerate() {
        let is_main = sl.name == main.name;
        let col = if is_main { PAL[1] } else { ["#4dd0e1", "#ef5350", "#66bb6a", "#ba68c8", "#ff8a65", "#90a4ae"][ci % 6] };
        if !is_main {
            ci += 1;
        }
        let pts: Vec<(f64, f64)> = (0..=10).map(|j| (10.0 * j as f64, sl.data[j])).collect();
        curve(c, d, l, &format!("cv{k}"), &pl, &pts, col, if is_main { 6.0 } else { 3.5 }, false, t)?;
        let (lx, ly) = (pl.x0 + 24.0 + (k % 3) as f64 * 200.0, pl.y1 - 12.0 - 30.0 * (k / 3) as f64);
        line(c, d, l, &format!("lgs{k}"), &[(lx, ly), (lx + 28.0, ly)], col, 5.0, false, t)?;
        math(c, d, l, &format!("lgt{k}"), sl.tex, lx + 38.0, ly, 22.0, TXT, "left", t)?;
    }
    let (t1, t2) = tt;
    let (s1, s2) = (so::solubility(main, t1), so::solubility(main, t2));
    txt(c, d, l, "uns", "unsaturated", pl.px(64.0, 0.0).0, pl.px(0.0, ymax * 0.075).1, 22.0, PAL[0], "center", t)?;
    txt(c, d, l, "sup", "saturated: excess solid", pl.px(34.0, 0.0).0, pl.px(0.0, ymax * 0.8).1, 22.0, PAL[1], "center", t)?;
    let (a, b) = (pl.px(t1, mass), pl.px(t2, mass));
    line(c, d, l, "cool", &[a, b], "#ffffff", 2.0, true, t)?;
    arrow(c, d, l, "coolh", (b.0 + 26.0, b.1), b, "#ffffff", t)?;
    dot(c, d, l, "p1", a.0, a.1, 8.0, "#ffffff", t)?;
    dot(c, d, l, "p2", pl.px(t2, s2).0, pl.px(t2, s2).1, 8.0, GREEN, t)?;
    dot(c, d, l, "p3", pl.px(t1, s1).0, pl.px(t1, s1).1, 6.0, PAL[1], t)?;
    line(c, d, l, "t1l", &[(a.0, pl.y0), (a.0, a.1.min(pl.px(t1, s1).1))], C_DIM, 1.5, true, t)?;
    line(c, d, l, "t2l", &[(b.0, pl.y0), (b.0, b.1.max(pl.px(t2, s2).1))], C_DIM, 1.5, true, t)?;
    if mass > s2 + 1e-9 {
        let (bx, y1, y2) = (b.0 - 12.0, pl.px(t2, s2).1, b.1);
        line(c, d, l, "br", &[(bx + 6.0, y1), (bx, y1), (bx, y2), (bx + 6.0, y2)], GREEN, 3.0, false, t)?;
        if (y2 - y1).abs() > 70.0 {
            txt(c, d, l, "brt", &format!("{} g crystals", sig(mass - s2, 4)), b.0 + 12.0, (y1 + y2) / 2.0, 20.0, GREEN, "left", t)?;
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn beaker(c: &mut Ctx, d: &mut Doc, l: &Card, n: &str, x: f64, w: f64, ybase: f64, hfull: f64, hliq: f64, col: &str, t: f64) -> Result<()> {
    if hliq > 0.0 {
        poly(c, d, l, &format!("{n}l"), x + 3.0, ybase + 3.0, x + w - 3.0, ybase + hliq, col, 0.85, "#00000000", 0.0, t)?;
    }
    line(c, d, l, &format!("{n}o"), &[(x, ybase + hfull), (x, ybase), (x + w, ybase), (x + w, ybase + hfull)], "#ffffff", 3.0, false, t)
}

#[allow(clippy::too_many_arguments)]
fn concentration(c: &mut Ctx, d: &mut Doc, l: &Card, t: f64, name: &str, q: (f64, f64, f64), molarity: f64, dil: (f64, f64, f64)) -> Result<()> {
    let (mass, moles, vml) = q;
    let (c2, v2, v1) = dil;
    txt(c, d, l, "i1", &format!("{} g {} = {} mol, made up to {} mL: {} mol/L", sig(mass, 4), name, sig(moles, 4), sig(vml, 4), sig(molarity, 4)), 28.0, l.h() - 96.0, 22.0, TXT, "left", t)?;
    let (ybase, hfull, w) = (200.0, 290.0, 190.0);
    let cap = v1.max(v2) * 1.2;
    let (xa, xb) = (80.0, l.w() - 80.0 - w);
    let pale = "#0e3a4a";
    let colour = |f: f64| ramp(&[pale, "#26c6da"], f.clamp(0.0, 1.0));
    beaker(c, d, l, "ba", xa, w, ybase, hfull, hfull * v1 / cap, &colour(1.0), t)?;
    beaker(c, d, l, "bb", xb, w, ybase, hfull, hfull * v2 / cap, &colour(c2 / molarity), t)?;
    txt(c, d, l, "ta", &format!("{} mol/L", sig(molarity, 4)), xa + w / 2.0, ybase + (hfull * v1 / cap) / 2.0, 22.0, "#ffffff", "center", t)?;
    txt(c, d, l, "tb", &format!("{} mol/L", sig(c2, 4)), xb + w / 2.0, ybase + (hfull * v2 / cap) / 2.0, 22.0, "#ffffff", "center", t)?;
    txt(c, d, l, "na", &format!("take V1 = {} mL", sig(v1, 4)), xa + w / 2.0, ybase - 28.0, 22.0, C_DOWN, "center", t)?;
    txt(c, d, l, "nb", &format!("V2 = {} mL", sig(v2, 4)), xb + w / 2.0, ybase - 28.0, 22.0, C_DOWN, "center", t)?;
    let ym = ybase + hfull * 0.55;
    arrow(c, d, l, "ar", (xa + w + 24.0, ym), (xb - 24.0, ym), GREEN, t)?;
    txt(c, d, l, "wt", &format!("+ {} mL water", sig(v2 - v1, 4)), (xa + w + xb) / 2.0, ym + 28.0, 22.0, GREEN, "center", t)?;
    math(c, d, l, "f1", "C_1V_1=C_2V_2", 28.0, 108.0, 32.0, C_UP, "left", t)?;
    math(c, d, l, "f2", &format!("{}\\times {}={}\\times {}", sig(molarity, 4), sig(v1, 4), sig(c2, 4), sig(v2, 4)), 330.0, 108.0, 30.0, TXT, "left", t)?;
    txt(c, d, l, "f3", "(mol/L x mL on both sides)", 28.0, 62.0, 20.0, C_DIM, "left", t)
}

#[allow(clippy::too_many_arguments)]
fn colligative(c: &mut Ctx, d: &mut Doc, l: &Card, t: f64, i: f64, m: f64, mol: f64, tc: f64, r: (f64, f64, f64)) -> Result<()> {
    let (dtb, dtf, pi) = r;
    let (xmin, xmax) = ((-dtf - 14.0).min(-18.0), (100.0 + dtb + 8.0).max(110.0));
    let pl = Plot { x0: 80.0, y0: 215.0, x1: l.w() - 34.0, y1: l.h() - 112.0, xr: (xmin, xmax), yr: (0.0, 1.4) };
    let yt: Vec<(f64, String)> = vec![(0.0, "0".into()), (0.5, "0.5".into()), (1.0, "1".into())];
    axes(c, d, l, "ca", &pl, "temperature (°C)", "pressure (atm)", &ticks_range(xmin.ceil(), xmax, 7.0), &yt, t)?;
    line(c, d, l, "atm", &[pl.px(xmin, 1.0), pl.px(xmax, 1.0)], C_DIM, 1.5, true, t)?;
    for (k, (shift_f, shift_b, col)) in [(0.0, 0.0, PAL[0]), (dtf, dtb, PAL[2])].into_iter().enumerate() {
        let ts: Vec<f64> = (0..=80).map(|j| -shift_f + (xmax + 5.0 + shift_f) * j as f64 / 80.0).collect();
        let pts: Vec<(f64, f64)> = ts.iter().map(|&x| (x, so::vapour_atm(x - shift_b))).take_while(|p| p.1 <= 1.4).filter(|p| p.0 <= xmax).collect();
        curve(c, d, l, &format!("lg{k}"), &pl, &pts, col, 4.5, false, t)?;
        line(c, d, l, &format!("sl{k}"), &[pl.px(-shift_f, 0.0), pl.px(-shift_f, 1.4)], col, 4.5, false, t)?;
        for (cross, key) in [(-shift_f, 'f'), (100.0 + shift_b, 'b')] {
            let (x, y) = pl.px(cross, 1.0);
            dot(c, d, l, &format!("d{k}{key}"), x, y, 7.0, col, t)?;
            let (dx, dy, al) = match (k, key) {
                (0, 'f') => (10.0, -22.0, "left"),
                (1, 'f') => (-10.0, 22.0, "right"),
                (0, _) => (10.0, -22.0, "left"),
                _ => (-4.0, 22.0, "right"),
            };
            txt(c, d, l, &format!("x{k}{key}"), &sig(cross, 5), x + dx, y + dy, 20.0, col, al, t)?;
        }
    }
    txt(c, d, l, "rs", "solid", pl.px((xmin - dtf) / 2.0, 0.0).0, pl.px(0.0, 0.62).1, 22.0, C_DIM, "center", t)?;
    txt(c, d, l, "rl", "liquid", pl.px(40.0, 0.0).0, pl.px(0.0, 0.8).1, 22.0, C_DIM, "center", t)?;
    txt(c, d, l, "rg", "gas", pl.px(88.0, 0.0).0, pl.px(0.0, 0.25).1, 22.0, C_DIM, "center", t)?;
    for (k, (txt_, col)) in [("pure water", PAL[0]), ("solution", PAL[2])].iter().enumerate() {
        let (x, y) = (pl.px(8.0, 0.0).0 + k as f64 * 190.0, pl.y1 - 10.0);
        line(c, d, l, &format!("lg{k}s"), &[(x, y), (x + 30.0, y)], col, 5.0, false, t)?;
        txt(c, d, l, &format!("lg{k}t"), txt_, x + 40.0, y, 20.0, TXT, "left", t)?;
    }
    math(c, d, l, "m1", &format!("\\Delta T_f=iK_fm={}\\times 1.86\\times {}={}", sig(i, 3), sig(m, 4), sig(dtf, 4)), 28.0, 108.0, 26.0, PAL[0], "left", t)?;
    math(c, d, l, "m2", &format!("\\Delta T_b=iK_bm={}\\times 0.512\\times {}={}", sig(i, 3), sig(m, 4), sig(dtb, 4)), 28.0, 70.0, 26.0, PAL[2], "left", t)?;
    math(c, d, l, "m3", &format!("\\pi=iMRT={}\\times {}\\times 0.0821\\times {}={}", sig(i, 3), sig(mol, 3), sig(tc + 273.15, 5), sig(pi, 4)), 28.0, 34.0, 26.0, GREEN, "left", t).map(|_| ())
}

#[allow(clippy::too_many_arguments)]
fn log_axis_label(c: &mut Ctx, d: &mut Doc, l: &Card, n: &str, e: i32, x: f64, y: f64, t: f64) -> Result<()> {
    txt(c, d, l, n, &format!("1e{e}"), x, y, 20.0, C_DIM, "center", t)
}

#[allow(clippy::too_many_arguments)]
fn ksp_pic(c: &mut Ctx, d: &mut Doc, l: &Card, t: f64, nm: (&str, &str, &str), mn: (u32, u32), v: (f64, f64, Option<f64>, Option<f64>), qq: (f64, bool)) -> Result<()> {
    let (name, cat, an) = nm;
    let (m, n) = mn;
    let (ksp, s0, sc, common) = v;
    let (q, ppt) = qq;
    let co = |k: u32| if k == 1 { String::new() } else { k.to_string() };
    let ex = |k: u32| if k == 1 { String::new() } else { format!("^{k}") };
    math(c, d, l, "eq", &format!("\\ce{{{name}(s) <=> {}{cat} + {}{an}}}", co(m), co(n)), 28.0, l.h() - 98.0, 30.0, TXT, "left", t)?;
    math(c, d, l, "kp", &format!("K_{{sp}}=[\\ce{{{cat}}}]{}[\\ce{{{an}}}]{}={}", ex(m), ex(n), sci_tex(ksp)), 28.0, l.h() - 150.0, 28.0, C_DOWN, "left", t)?;
    // solubility bars on a log scale
    let mut vals = vec![("in pure water", s0, PAL[0])];
    if let (Some(sv), Some(_)) = (sc, common) {
        vals.push(("with common ion", sv, PAL[2]));
    }
    let lo = vals.iter().map(|x| x.1.log10()).fold(f64::MAX, f64::min).floor() as i32 - 1;
    let hi = vals.iter().map(|x| x.1.log10()).fold(f64::MIN, f64::max).ceil() as i32 + 1;
    let (x0, x1) = (60.0, l.w() - 60.0);
    let px = |lg: f64| x0 + (x1 - x0) * (lg - lo as f64) / (hi - lo) as f64;
    txt(c, d, l, "bt", "solubility s (mol/L, log scale)", 28.0, l.h() - 206.0, 22.0, TXT, "left", t)?;
    for (k, (lab, sv, col)) in vals.iter().enumerate() {
        let y = l.h() - 252.0 - 72.0 * k as f64;
        txt(c, d, l, &format!("bl{k}"), &format!("{lab}: s = {} mol/L", sci(*sv)), x0, y + 18.0, 20.0, col, "left", t)?;
        poly(c, d, l, &format!("bb{k}"), x0, y - 26.0, px(sv.log10()), y, col, 1.0, "#00000000", 0.0, t)?;
    }
    let yb = l.h() - 252.0 - 72.0 * (vals.len() as f64 - 1.0) - 52.0;
    line(c, d, l, "bax", &[(x0, yb + 20.0), (x1, yb + 20.0)], AXIS, 2.0, false, t)?;
    let step = if hi - lo > 8 { 2 } else { 1 };
    for e in (lo..=hi).filter(|e| (e - lo) % step == 0) {
        log_axis_label(c, d, l, &format!("be{}", e - lo), e, px(e as f64), yb, t)?;
    }
    // Q against Ksp
    let (ql, kl) = (q.log10(), ksp.log10());
    let (qlo, qhi) = ((ql.min(kl)).floor() as i32 - 1, (ql.max(kl)).ceil() as i32 + 1);
    let pq = |lg: f64| x0 + (x1 - x0) * (lg - qlo as f64) / (qhi - qlo) as f64;
    let yl = 150.0;
    txt(c, d, l, "qt", "ion product Q against Ksp (log scale)", 28.0, yl + 78.0, 22.0, TXT, "left", t)?;
    line(c, d, l, "qax", &[(x0, yl), (x1, yl)], AXIS, 3.0, false, t)?;
    let qstep = if qhi - qlo > 8 { 2 } else { 1 };
    for e in (qlo..=qhi).filter(|e| (e - qlo) % qstep == 0) {
        line(c, d, l, &format!("qk{}", e - qlo), &[(pq(e as f64), yl - 5.0), (pq(e as f64), yl + 5.0)], AXIS, 2.0, false, t)?;
        log_axis_label(c, d, l, &format!("qe{}", e - qlo), e, pq(e as f64), yl - 26.0, t)?;
    }
    let (xk, xq) = (pq(kl), pq(ql));
    dot(c, d, l, "kd", xk, yl, 9.0, C_DOWN, t)?;
    dot(c, d, l, "qd", xq, yl, 9.0, if ppt { RED } else { GREEN }, t)?;
    let near = (xk - xq).abs() < 150.0;
    let (ka, kal, qa, qal) = if xk <= xq { ("right", xk - 4.0, "left", xq + 4.0) } else { ("left", xk + 4.0, "right", xq - 4.0) };
    txt(c, d, l, "kl", &format!("Ksp {}", sci(ksp)), if near { kal } else { xk }, yl + 30.0, 20.0, C_DOWN, if near { ka } else { "center" }, t)?;
    txt(c, d, l, "ql", &format!("Q {}", sci(q)), if near { qal } else { xq }, yl + 30.0 + if near { 28.0 } else { 0.0 }, 20.0, if ppt { RED } else { GREEN }, if near { qa } else { "center" }, t)?;
    let msg = if ppt { "Q > Ksp: a precipitate forms" } else if (q - ksp).abs() <= ksp * 1e-9 { "Q = Ksp: just saturated" } else { "Q < Ksp: no precipitate" };
    txt(c, d, l, "vd", msg, l.w() - 28.0, 52.0, 26.0, if ppt { RED } else { GREEN }, "right", t)
}

fn sci_tex(v: f64) -> String {
    let e = v.abs().log10().floor() as i32;
    format!("{}\\times 10^{{{e}}}", sig(v / 10f64.powi(e), 3))
}
