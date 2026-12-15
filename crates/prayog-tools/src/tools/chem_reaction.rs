//! Chemistry toolset: `chem_reaction`. Three modes on a chemical equation: `balance` (atom tally per element, optional exact
//! solution by integer linear algebra), `moles` (mass, moles and particles of a substance) and `limiting` (limiting reagent,
//! excess, theoretical and percent yield). The maths lives in `crate::chemistry::react`.
use super::chem_card::*;
use super::chem_plot::*;
use super::physics_gauss::fin;
use crate::chemistry::react as rx;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::session::Session;
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("chem_reaction", "chemistry", 2, "Stoichiometry of a chemical equation, `mode` balance | moles | limiting. Equations are written like `C3H8 + O2 -> CO2 + H2O` (arrows `->`, `=`, `<=>`; optional coefficients, brackets such as Ca(OH)2, hydrates CuSO4.5H2O, state symbols (s) (l) (g) (aq)) and shown with `\\ce`. `balance` (default): the atom count of every element on both sides as a tally table (coefficient times subscript, summed), balanced or not flagged in green or red; `solve: true` ignores the written coefficients and finds the smallest whole numbers by exact integer linear algebra (null space of the element matrix), e.g. C3H8 + O2 -> CO2 + H2O gives 1, 5, 3, 4 and Fe2O3 + CO -> Fe + CO2 gives 1, 3, 2, 3; refuses an equation with more than one independent balance or none. `moles`: the conversion chain mass in g, amount in mol and number of particles for a `formula` (default H2O) given one of `mass_g`, `moles` or `particles` (default 36 g), with the molar mass built from the standard atomic weights (H2O 18.015, CaCO3 100.09 g/mol) and the Avogadro constant 6.02214076e23. `limiting`: two reactant amounts `amounts` (default [2, 5]) in `unit` mol (default) or g for the `equation` (default N2 + 3H2 -> 2NH3; balanced automatically when it is not), the limiting reagent (smallest amount over coefficient), the excess left, the theoretical yield of `product` (a formula; default the first product) in mol and g, the percent yield when the `actual` yield (in the same unit) is given, and a bar chart of the amounts before and after. Needs a big drawing area (at least 900 by 520 px; the default 16 by 9 m world is too small): make the world fill the canvas with phys_world rect [0, 0, 1280, 720], ground false, axes false, scale_bar false, axis_labels false. Static layout, revealed over 0.8 s and held `hold` seconds (default 5); 2.5D card look by default, `style: \"flat\"` opts out. Refuses an unknown mode, element or formula, an option used in a mode that does not take it and non-positive amounts. Returns the mode and per mode: coefficients, balanced, tally (balance); molar_mass, moles, mass_g, particles (moles); coefficients, limiting, excess_mol, theoretical_mol, theoretical_g, percent_yield (limiting).", ReactionArgs, r#"{"id":"rx","mode":"balance","equation":"C3H8 + O2 -> CO2 + H2O","solve":true}"#, chem_reaction)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReactionArgs {
    /// Id prefix (default `rx`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `balance` (default), `moles` or `limiting`.
    pub mode: Option<String>,
    /// The equation (balance, limiting), e.g. `Fe2O3 + CO -> Fe + CO2`.
    pub equation: Option<String>,
    /// Solve for the smallest whole-number coefficients, ignoring the written ones (balance only; default false).
    pub solve: Option<bool>,
    /// The substance (moles only; default H2O).
    pub formula: Option<String>,
    /// Mass in grams (moles only).
    pub mass_g: Option<f64>,
    /// Amount in mol (moles only).
    pub moles: Option<f64>,
    /// Number of particles (moles only).
    pub particles: Option<f64>,
    /// The two reactant amounts in the order of the equation (limiting only; default [2, 5]).
    pub amounts: Option<Vec<f64>>,
    /// `mol` (default) or `g` for `amounts` and `actual` (limiting only).
    pub unit: Option<String>,
    /// The product whose yield is shown, by formula (limiting only; default the first).
    pub product: Option<String>,
    /// The yield actually obtained, in `unit` (limiting only).
    pub actual: Option<f64>,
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

/// Significant-figure text without an exponent for ordinary sizes.
pub(super) fn sig(v: f64, n: i32) -> String {
    if v == 0.0 {
        return "0".into();
    }
    let dp = (n - 1 - v.abs().log10().floor() as i32).clamp(0, 9) as usize;
    num(v, dp)
}

/// `1.204 \times 10^{24}` for a TeX label.
pub(super) fn sci_tex(v: f64) -> String {
    let e = v.abs().log10().floor() as i32;
    format!("{}\\times 10^{{{e}}}", sig(v / 10f64.powi(e), 4))
}

/// The tex of the equation scaled to fit `avail` px; returns the size.
fn fit(tex: &str, avail: f64, max: f64) -> f64 {
    let mut s = max;
    while s > 18.0 && math_width(tex, s) > avail {
        s -= 2.0;
    }
    s
}

#[allow(clippy::needless_late_init)]
fn chem_reaction(s: &mut Session, a: ReactionArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "rx".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let hold = fin(a.hold.unwrap_or(5.0), "hold")?;
    if hold <= 0.0 {
        return Err(ToolError("hold must be positive".into()));
    }
    let mode = a.mode.clone().unwrap_or_else(|| "balance".into()).to_lowercase();
    if !["balance", "moles", "limiting"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (`balance`, `moles` or `limiting`)")));
    }
    let only = |given: bool, name: &str, modes: &[&str]| -> Result<()> {
        if given && !modes.contains(&mode.as_str()) {
            return Err(ToolError(format!("{name} is for mode {} only", modes.iter().map(|m| format!("`{m}`")).collect::<Vec<_>>().join(" or "))));
        }
        Ok(())
    };
    only(a.equation.is_some(), "equation", &["balance", "limiting"])?;
    only(a.solve.is_some(), "solve", &["balance"])?;
    only(a.formula.is_some() || a.mass_g.is_some() || a.moles.is_some() || a.particles.is_some(), "formula, mass_g, moles and particles", &["moles"])?;
    only(a.amounts.is_some() || a.unit.is_some() || a.product.is_some() || a.actual.is_some(), "amounts, unit, product and actual", &["limiting"])?;
    let cm = Common { wid: &wid, hold, rect: a.rect, size: a.size, style: &a.style, start: a.start };
    let fade = a.fade_out.unwrap_or(false);
    let mut data = json!({"mode": mode});
    let mut created = vec![];
    let summary;
    match mode.as_str() {
        "balance" => {
            let text = a.equation.clone().unwrap_or_else(|| "C3H8 + O2 -> CO2 + H2O".into());
            let (eq, equil) = rx::parse_equation(&text).map_err(ToolError)?;
            let arrow = if equil { "<=>" } else { "->" };
            let solve = a.solve.unwrap_or(false);
            let given = eq.given_coefs();
            let coefs = if solve { rx::solve_balance(&eq).map_err(ToolError)? } else { given.clone() };
            let ok = rx::is_balanced(&eq, &coefs);
            let tal = rx::tally(&eq, &coefs);
            data["coefficients"] = json!(coefs);
            data["balanced"] = json!(ok);
            data["given_balanced"] = json!(rx::is_balanced(&eq, &given));
            data["tally"] = json!(tal.iter().map(|(k, v)| (k.clone(), json!({"left": v.0, "right": v.1}))).collect::<serde_json::Map<_, _>>());
            let mut lines: Vec<(String, &str)> = vec![(format!("{} elements, {} species", tal.len(), eq.left.len() + eq.right.len()), TXT), (if ok { "balanced: every element matches".to_string() } else { "NOT balanced".to_string() }, if ok { GREEN } else { RED })];
            for (el, (l, r)) in &tal {
                lines.push((format!("{el}: {l} left, {r} right"), if l == r { GREEN } else { RED }));
            }
            if solve {
                lines.push(("solved: null space of the".into(), C_DOWN));
                lines.push(("element matrix, exact fractions".into(), C_DOWN));
                lines.push((format!("coefficients {}", coefs.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(", ")), C_UP));
            } else if !ok {
                lines.push(("try solve: true".into(), C_DIM));
            }
            lines.truncate(13);
            created = draw(s, &cm, &id, &wid, "Balancing an equation", &lines, fade, &mut data, |c, d, l, _r, t| {
                let avail = l.w() - 56.0;
                let y0 = l.h() - 112.0;
                let big = eq.ce(&coefs, arrow);
                let mut y = y0;
                if solve {
                    let g = eq.ce(&given, arrow);
                    txt(c, d, l, "k_given", "given", 28.0, y, 20.0, C_DIM, "left", t)?;
                    math(c, d, l, "given", &g, 150.0, y, fit(&g, avail - 122.0, 30.0), C_DIM, "left", t)?;
                    y -= 56.0;
                    txt(c, d, l, "k_bal", "balanced", 28.0, y, 20.0, C_DIM, "left", t)?;
                    math(c, d, l, "bal", &big, 150.0, y, fit(&big, avail - 122.0, 40.0), C_DOWN, "left", t)?;
                } else {
                    txt(c, d, l, "k_eq", "equation", 28.0, y, 20.0, C_DIM, "left", t)?;
                    math(c, d, l, "eq", &big, 150.0, y, fit(&big, avail - 122.0, 40.0), C_DOWN, "left", t)?;
                }
                y -= 62.0;
                txt(c, d, l, "badge", if ok { "BALANCED" } else { "NOT BALANCED" }, 28.0, y, 30.0, if ok { GREEN } else { RED }, "left", t)?;
                y -= 40.0;
                let n = tal.len();
                let rh = ((y - 24.0) / (n as f64 + 1.0)).min(46.0);
                let nl = eq.left.len();
                let side = |el: &str, right: bool| -> String {
                    let parts: Vec<String> = eq.species().enumerate().filter(|(i, s)| (*i >= nl) == right && s.counts.contains_key(el)).map(|(i, s)| format!("{}x{}", coefs[i], s.counts[el])).collect();
                    let sum: u64 = eq.species().enumerate().filter(|(i, _)| (*i >= nl) == right).map(|(i, s)| coefs[i] as u64 * *s.counts.get(el).unwrap_or(&0) as u64).sum();
                    format!("{} = {sum}", parts.join(" + "))
                };
                let mut rows = vec![vec![Cell::new("atom", C_DOWN), Cell::new("left", C_DOWN), Cell::new("right", C_DOWN), Cell::new("check", C_DOWN)]];
                for (el, (lv, rv)) in &tal {
                    let col = if lv == rv { GREEN } else { RED };
                    rows.push(vec![Cell::new(el.clone(), TXT), Cell::new(side(el, false), col), Cell::new(side(el, true), col), Cell::new(if lv == rv { "equal" } else { "differ" }, col)]);
                }
                table(c, d, l, "tl", 28.0, y, &[90.0, 250.0, 250.0, 110.0], rh, &rows, 20.0, t)
            })?;
            summary = format!("Equation `{id}` ({}): {}", if ok { "balanced" } else { "not balanced" }, eq.ce(&coefs, arrow));
        }
        "moles" => {
            let f = a.formula.clone().unwrap_or_else(|| "H2O".into());
            let counts = rx::parse_formula(&f).map_err(ToolError)?;
            let m = rx::molar_mass(&counts);
            let given = [a.mass_g, a.moles, a.particles].iter().filter(|x| x.is_some()).count();
            if given > 1 {
                return Err(ToolError("give one of `mass_g`, `moles` or `particles`".into()));
            }
            let n = match (a.mass_g, a.moles, a.particles) {
                (Some(g), _, _) => g / m,
                (_, Some(n), _) => n,
                (_, _, Some(p)) => p / rx::N_A,
                _ => 36.0 / m,
            };
            for v in [a.mass_g, a.moles, a.particles].into_iter().flatten() {
                if !(v.is_finite() && v > 0.0) {
                    return Err(ToolError("the amount must be a positive number".into()));
                }
            }
            let (g, p) = (n * m, n * rx::N_A);
            data["formula"] = json!(f);
            data["molar_mass"] = json!(m);
            data["moles"] = json!(n);
            data["mass_g"] = json!(g);
            data["particles"] = json!(p);
            let lines: Vec<(String, &str)> = vec![
                (format!("molar mass {} g/mol", sig(m, 5)), C_DOWN),
                (format!("mass {} g", sig(g, 4)), TXT),
                (format!("amount {} mol", sig(n, 4)), C_UP),
                (format!("particles {:.3e}", p), GREEN),
                ("n = m / M".into(), C_DIM),
                ("N = n x N_A".into(), C_DIM),
                ("N_A = 6.02214076e23 per mol".into(), C_DIM),
            ];
            let ce = format!("\\ce{{{f}}}");
            created = draw(s, &cm, &id, &wid, "Mass, moles and particles", &lines, fade, &mut data, |c, d, l, _r, t| {
                math(c, d, l, "f", &ce, 28.0, l.h() - 116.0, 46.0, C_DOWN, "left", t)?;
                txt(c, d, l, "mm", &format!("M = {} g/mol", sig(m, 5)), l.w() - 28.0, l.h() - 116.0, 28.0, TXT, "right", t)?;
                let (tw_, th, gap) = (190.0, 124.0, (l.w() - 56.0 - 570.0) / 2.0);
                let ty = l.h() - 190.0 - th;
                let tiles = [("mass", format!("{} g", sig(g, 4)), C_DOWN), ("amount", format!("{} mol", sig(n, 4)), C_UP), ("particles", String::new(), GREEN)];
                for (i, (k, v, col)) in tiles.iter().enumerate() {
                    let x = 28.0 + i as f64 * (tw_ + gap);
                    let pid = poly(c, d, l, &format!("tile{i}"), x, ty, x + tw_, ty + th, "#16213c", 1.0, col, 2.5, t)?;
                    let _ = pid;
                    txt(c, d, l, &format!("tk{i}"), k, x + tw_ / 2.0, ty + th - 24.0, 20.0, C_DIM, "center", t)?;
                    if i < 2 {
                        txt(c, d, l, &format!("tv{i}"), v, x + tw_ / 2.0, ty + 46.0, 26.0, col, "center", t)?;
                    } else {
                        math(c, d, l, "tv2", &sci_tex(p), x + tw_ / 2.0, ty + 46.0, 32.0, col, "center", t)?;
                    }
                    if i < 2 {
                        let (ax0, ax1) = (x + tw_ + 8.0, x + tw_ + gap - 8.0);
                        let (up, dn) = (ty + th / 2.0 + 14.0, ty + th / 2.0 - 14.0);
                        arrow(c, d, l, &format!("af{i}"), (ax0, up), (ax1, up), TXT, t)?;
                        arrow(c, d, l, &format!("ab{i}"), (ax1, dn), (ax0, dn), C_DIM, t)?;
                        let (f1, b1) = if i == 0 { ("\\div M", "\\times M") } else { ("\\times N_A", "\\div N_A") };
                        math(c, d, l, &format!("lf{i}"), f1, (ax0 + ax1) / 2.0, up + 24.0, 24.0, TXT, "center", t)?;
                        math(c, d, l, &format!("lb{i}"), b1, (ax0 + ax1) / 2.0, dn - 26.0, 24.0, C_DIM, "center", t)?;
                    }
                }
                txt(c, d, l, "mt", "molar mass from the atomic weights", 28.0, ty - 40.0, 20.0, C_DIM, "left", t)?;
                let mut rows = vec![vec![Cell::new("atom", C_DOWN), Cell::new("count x weight", C_DOWN), Cell::new("g/mol", C_DOWN)]];
                for (el, cnt) in &counts {
                    let w = crate::chemistry::find(el).map_or(0.0, |e| e.weight);
                    rows.push(vec![Cell::new(el.clone(), TXT), Cell::new(format!("{cnt} x {}", sig(w, 5)), TXT), Cell::new(sig(w * *cnt as f64, 5), TXT)]);
                }
                rows.push(vec![Cell::new("total", C_DOWN), Cell::new("", TXT), Cell::new(sig(m, 5), C_DOWN)]);
                let rh = ((ty - 60.0 - 20.0) / rows.len() as f64).min(38.0);
                table(c, d, l, "mw", 28.0, ty - 56.0, &[120.0, 300.0, 180.0], rh, &rows, 20.0, t)
            })?;
            summary = format!("Moles `{id}`: {f} M = {} g/mol, {} g = {} mol", sig(m, 5), sig(g, 4), sig(n, 4));
        }
        _ => {
            let text = a.equation.clone().unwrap_or_else(|| "N2 + 3H2 -> 2NH3".into());
            let (eq, _) = rx::parse_equation(&text).map_err(ToolError)?;
            if eq.left.len() != 2 {
                return Err(ToolError(format!("`limiting` needs exactly two reactants, the equation has {}", eq.left.len())));
            }
            let mut coefs = eq.given_coefs();
            let solved = !rx::is_balanced(&eq, &coefs);
            if solved {
                coefs = rx::solve_balance(&eq).map_err(ToolError)?;
            }
            let unit = a.unit.clone().unwrap_or_else(|| "mol".into()).to_lowercase();
            if unit != "mol" && unit != "g" {
                return Err(ToolError("unit is `mol` or `g`".into()));
            }
            let am = a.amounts.clone().unwrap_or_else(|| vec![2.0, 5.0]);
            if am.len() != 2 || am.iter().any(|v| !(v.is_finite() && *v > 0.0)) {
                return Err(ToolError("`amounts` is two positive numbers, one per reactant".into()));
            }
            let masses: Vec<f64> = eq.species().map(|s| rx::molar_mass(&s.counts)).collect();
            let to_mol = |v: f64, i: usize| if unit == "g" { v / masses[i] } else { v };
            let mol = [to_mol(am[0], 0), to_mol(am[1], 1)];
            let nl = 2;
            let pi = match &a.product {
                Some(p) => eq.right.iter().position(|s| rx::strip_state(&s.formula).0 == rx::strip_state(p.trim()).0).ok_or_else(|| ToolError(format!("`{p}` is not a product of the equation")))?,
                None => 0,
            };
            let res = rx::limiting(&coefs[..2], mol, &coefs[2..]);
            let theo = res.made[pi];
            let theo_g = theo * masses[nl + pi];
            let theo_u = if unit == "g" { theo_g } else { theo };
            let pct = match a.actual {
                Some(x) if !(x.is_finite() && x > 0.0) => return Err(ToolError("`actual` must be a positive number".into())),
                Some(x) => Some(100.0 * x / theo_u),
                None => None,
            };
            let lim_f = rx::strip_state(&eq.left[res.limiting].formula).0.to_string();
            let ex_i = 1 - res.limiting;
            data["coefficients"] = json!(coefs);
            data["solved"] = json!(solved);
            data["limiting"] = json!(lim_f);
            data["extent_mol"] = json!(res.extent);
            data["excess_reactant"] = json!(rx::strip_state(&eq.left[ex_i].formula).0);
            data["excess_mol"] = json!(res.left[ex_i]);
            data["excess_g"] = json!(res.left[ex_i] * masses[ex_i]);
            data["theoretical_mol"] = json!(theo);
            data["theoretical_g"] = json!(theo_g);
            data["percent_yield"] = json!(pct);
            let pf = rx::strip_state(&eq.right[pi].formula).0.to_string();
            let mut lines: Vec<(String, &str)> = vec![
                (format!("limiting reagent: {lim_f}"), RED),
                (format!("{} left: {} mol", rx::strip_state(&eq.left[ex_i].formula).0, sig(res.left[ex_i], 4)), C_DOWN),
                (format!("   = {} g", sig(res.left[ex_i] * masses[ex_i], 4)), C_DOWN),
                (format!("{pf} made: {} mol", sig(theo, 4)), GREEN),
                (format!("   = {} g (theoretical)", sig(theo_g, 4)), GREEN),
            ];
            if let Some(p) = pct {
                lines.push((format!("actual {} {unit}", sig(a.actual.unwrap(), 4)), C_UP));
                lines.push((format!("percent yield {} %", sig(p, 4)), C_UP));
            }
            lines.push(("amount / coefficient: smaller".into(), C_DIM));
            lines.push(("one runs out first".into(), C_DIM));
            if solved {
                lines.push(("equation balanced for you".into(), C_DIM));
            }
            let ce = eq.ce(&coefs, "->");
            let names: Vec<String> = eq.species().map(|s| rx::strip_state(&s.formula).0.to_string()).collect();
            let before: Vec<f64> = (0..names.len()).map(|i| if i < 2 { mol[i] } else { 0.0 }).collect();
            let after: Vec<f64> = (0..names.len()).map(|i| if i < 2 { res.left[i] } else { res.made[i - 2] }).collect();
            created = draw(s, &cm, &id, &wid, "Limiting reagent", &lines, fade, &mut data, |c, d, l, _r, t| {
                math(c, d, l, "eq", &ce, 28.0, l.h() - 110.0, fit(&ce, l.w() - 56.0, 36.0), C_DOWN, "left", t)?;
                let ymax = before.iter().chain(after.iter()).cloned().fold(0.0, f64::max);
                let (yt, step) = ticks(ymax * 1.15, 4.0);
                let top = (ymax * 1.15 / step).ceil() * step;
                let pl = Plot { x0: 84.0, y0: 118.0, x1: l.w() - 30.0, y1: l.h() - 190.0, xr: (0.0, names.len() as f64), yr: (0.0, top) };
                axes(c, d, l, "bp", &pl, "", "amount (mol)", &[], &yt, t)?;
                let gw = (pl.x1 - pl.x0) / names.len() as f64;
                for (i, nm) in names.iter().enumerate() {
                    let cx = pl.x0 + gw * (i as f64 + 0.5);
                    let bw = (gw * 0.32).min(70.0);
                    for (k, (v, col)) in [(before[i], C_UP), (after[i], C_DOWN)].into_iter().enumerate() {
                        let x = cx + (k as f64 - 1.0) * bw + if k == 0 { -4.0 } else { 4.0 };
                        let h = (pl.px(0.0, v).1 - pl.y0).max(0.0);
                        if h > 0.5 {
                            poly(c, d, l, &format!("bar{i}{k}"), x, pl.y0, x + bw, pl.y0 + h, col, 0.9, col, 1.0, t)?;
                        }
                        txt(c, d, l, &format!("bv{i}{k}"), &sig(v, 3), x + bw / 2.0, pl.y0 + h + 14.0, 20.0, col, "center", t)?;
                    }
                    math(c, d, l, &format!("bn{i}"), &format!("\\ce{{{nm}}}"), cx, pl.y0 - 30.0, 28.0, TXT, "center", t)?;
                    if i == res.limiting {
                        txt(c, d, l, "lim", "limiting", cx, pl.y0 + (pl.px(0.0, before[i].max(after[i])).1 - pl.y0) + 40.0, 20.0, RED, "center", t)?;
                    }
                }
                poly(c, d, l, "lg0", pl.x1 - 200.0, pl.y1 - 8.0, pl.x1 - 184.0, pl.y1 + 8.0, C_UP, 0.9, C_UP, 1.0, t)?;
                txt(c, d, l, "lgt0", "before", pl.x1 - 176.0, pl.y1, 20.0, TXT, "left", t)?;
                poly(c, d, l, "lg1", pl.x1 - 100.0, pl.y1 - 8.0, pl.x1 - 84.0, pl.y1 + 8.0, C_DOWN, 0.9, C_DOWN, 1.0, t)?;
                txt(c, d, l, "lgt1", "after", pl.x1 - 76.0, pl.y1, 20.0, TXT, "left", t)?;
                let sm = match pct {
                    Some(p) => format!("theoretical {} {unit}, actual {} {unit}: percent yield {} %", sig(theo_u, 4), sig(a.actual.unwrap(), 4), sig(p, 4)),
                    None => format!("theoretical yield of {pf}: {} mol = {} g", sig(theo, 4), sig(theo_g, 4)),
                };
                txt(c, d, l, "sum", &sm, 28.0, 34.0, 22.0, GREEN, "left", t)
            })?;
            summary = format!("Limiting reagent `{id}`: {lim_f} limits, {} mol {pf}", sig(theo, 4));
        }
    }
    Ok(Outcome::new(summary).created(created).data(data))
}
