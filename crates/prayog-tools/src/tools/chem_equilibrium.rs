//! Chemistry toolset: `chem_equilibrium`. Four modes on chemical equilibrium: `approach` (concentrations and rates settling
//! for A <=> B), `ice` (an ICE table solved exactly for K), `q_vs_k` (the reaction quotient against K and the direction of
//! the shift) and `le_chatelier` (a concentration, temperature or pressure change and the new equilibrium). The maths lives
//! in `crate::chemistry::react`.
use super::chem_card::*;
use super::chem_plot::*;
use super::chem_reaction::sig;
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
    vec![tool!("chem_equilibrium", "chemistry", 2, "Chemical equilibrium, `mode` approach | ice | q_vs_k | le_chatelier. `approach` (default): A <=> B from `a0` and `b0` mol/L (default 1 and 0) with rate constants `kf` and `kb` (default 0.4 and 0.2 per s): [A] and [B] against t settling at the closed-form equilibrium (dashed, K = kf / kb) beside the forward rate kf [A] and backward rate kb [B] meeting; the concentrations stop changing, they do not reach zero. `ice`: an ICE table (Initial, Change, Equilibrium) for an `equation` with up to two species per side (default H2 + I2 <=> 2HI), the equilibrium constant `k` (default 50) and `initial` concentrations in mol/L for the species in order (default 1 for each reactant, 0 for each product); the shift x is solved exactly (closed-form quadratic or linear when the equation allows it, bisection otherwise) and the equilibrium concentrations are tabled, with Q0 against K and the direction. `q_vs_k`: the reaction quotient `q` (default 0.5) against `k` (default 4) as log-scale bars with an arrow: Q < K shifts right (towards products), Q > K left, Q = K no change. `le_chatelier`: an equilibrium (`equation` default N2 + 3H2 <=> 2NH3, `k` default 2, `initial` default 1 and 3 mol/L for the reactants) is disturbed by `change` concentration (add `amount` mol/L, negative removes, of `species`, default the first reactant; default change, amount 1), temperature (`delta_h` kJ/mol default -92, from `t_from` K to `t_to` K, defaults 300 and 400; K follows the van't Hoff equation) or pressure (`factor` times smaller volume, default 2; concentrations scale by the factor, K unchanged); mass-action kinetics (RK4) relaxes the concentrations to the new equilibrium, which is also solved exactly and drawn dashed, and the shift is named from Q against K. Needs a big drawing area (at least 900 by 520 px; the default 16 by 9 m world is too small): make the world fill the canvas with phys_world rect [0, 0, 1280, 720], ground false, axes false, scale_bar false, axis_labels false. Static layout, revealed over 0.8 s and held `hold` seconds (default 5); 2.5D card look by default, `style: \"flat\"` opts out. Refuses an unknown mode, an equation without `<=>` or with more than two species on a side, an unbalanced equation that cannot be balanced, a wrong number of `initial` values, non-positive K, Q or temperatures, a removal larger than what is there and an option used in a mode that does not take it. Returns the mode and per mode: k, equilibrium, k_check (approach); x, equilibrium, q0, shift, method, quadratic (ice); q, k, shift (q_vs_k); shift, q_at_change, k_new, equilibrium_old, equilibrium_new (le_chatelier).", EquilibriumArgs, r#"{"id":"eq","mode":"ice","equation":"H2 + I2 <=> 2HI","k":50}"#, chem_equilibrium)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EquilibriumArgs {
    /// Id prefix (default `eq`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `approach` (default), `ice`, `q_vs_k` or `le_chatelier`.
    pub mode: Option<String>,
    /// The reaction with `<=>` (ice, le_chatelier; q_vs_k uses it as a label).
    pub equation: Option<String>,
    /// Equilibrium constant (ice, q_vs_k, le_chatelier).
    pub k: Option<f64>,
    /// Initial concentrations in mol/L for the species in order (ice, le_chatelier).
    pub initial: Option<Vec<f64>>,
    /// Initial [A] in mol/L (approach; default 1).
    pub a0: Option<f64>,
    /// Initial [B] in mol/L (approach; default 0).
    pub b0: Option<f64>,
    /// Forward rate constant in 1/s (approach; default 0.4).
    pub kf: Option<f64>,
    /// Backward rate constant in 1/s (approach; default 0.2).
    pub kb: Option<f64>,
    /// Reaction quotient (q_vs_k; default 0.5).
    pub q: Option<f64>,
    /// `concentration` (default), `temperature` or `pressure` (le_chatelier).
    pub change: Option<String>,
    /// The species whose concentration changes, by formula (le_chatelier, concentration; default the first reactant).
    pub species: Option<String>,
    /// Concentration added in mol/L, negative removes (le_chatelier, concentration; default 1).
    pub amount: Option<f64>,
    /// Reaction enthalpy in kJ/mol (le_chatelier, temperature; default -92).
    pub delta_h: Option<f64>,
    /// Starting temperature in K (le_chatelier, temperature; default 300).
    pub t_from: Option<f64>,
    /// New temperature in K (le_chatelier, temperature; default 400).
    pub t_to: Option<f64>,
    /// The volume shrinks by this factor (le_chatelier, pressure; default 2; below 1 expands).
    pub factor: Option<f64>,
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

type Split = (Vec<(u32, f64)>, Vec<(u32, f64)>);

/// A reaction of up to two species per side.
struct Rxn {
    names: Vec<String>,
    coefs: Vec<u32>,
    nl: usize,
    ce: String,
    solved: bool,
}

impl Rxn {
    fn parse(text: &str) -> Result<Rxn> {
        let (eq, equil) = rx::parse_equation(text).map_err(ToolError)?;
        if !equil {
            return Err(ToolError("an equilibrium is written with `<=>`".into()));
        }
        if eq.left.len() > 2 || eq.right.len() > 2 {
            return Err(ToolError("at most two species on each side".into()));
        }
        let mut coefs = eq.given_coefs();
        let solved = !rx::is_balanced(&eq, &coefs);
        if solved {
            coefs = rx::solve_balance(&eq).map_err(ToolError)?;
        }
        Ok(Rxn { names: eq.species().map(|s| rx::strip_state(&s.formula).0.to_string()).collect(), ce: eq.ce(&coefs, "<=>"), coefs, nl: eq.left.len(), solved })
    }
    fn split(&self, v: &[f64]) -> Split {
        let f = |r: std::ops::Range<usize>| r.map(|i| (self.coefs[i], v[i])).collect::<Vec<_>>();
        (f(0..self.nl), f(self.nl..self.coefs.len()))
    }
    fn default_initial(&self) -> Vec<f64> {
        (0..self.coefs.len()).map(|i| if i < self.nl { 1.0 } else { 0.0 }).collect()
    }
    fn q(&self, v: &[f64]) -> f64 {
        let (r, p) = self.split(v);
        rx::quotient(&r, &p)
    }
}

/// `\mathrm{N_2O_4}` for a formula without coefficient.
fn tex_f(f: &str) -> String {
    let mut o = String::from("\\mathrm{");
    let ch: Vec<char> = f.chars().collect();
    let mut i = 0;
    while i < ch.len() {
        if ch[i].is_ascii_digit() && i > 0 {
            let mut j = i;
            while j < ch.len() && ch[j].is_ascii_digit() {
                j += 1;
            }
            o.push_str(&format!("_{{{}}}", ch[i..j].iter().collect::<String>()));
            i = j;
        } else {
            o.push(ch[i]);
            i += 1;
        }
    }
    o.push('}');
    o
}

fn k_tex(r: &Rxn) -> String {
    let side = |a: usize, b: usize| (a..b).map(|i| format!("[{}]{}", tex_f(&r.names[i]), if r.coefs[i] > 1 { format!("^{{{}}}", r.coefs[i]) } else { String::new() })).collect::<String>();
    format!("K = \\frac{{{}}}{{{}}}", side(r.nl, r.coefs.len()), side(0, r.nl))
}

fn shift_word(q: f64, k: f64) -> &'static str {
    if (q - k).abs() <= 1e-9 * k.abs() {
        "none"
    } else if q < k {
        "right"
    } else {
        "left"
    }
}

fn shift_text(sh: &str) -> &'static str {
    match sh {
        "right" => "shifts right: more products",
        "left" => "shifts left: more reactants",
        _ => "no shift: at equilibrium",
    }
}

#[allow(clippy::needless_late_init)]
fn chem_equilibrium(s: &mut Session, a: EquilibriumArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "eq".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let hold = fin(a.hold.unwrap_or(5.0), "hold")?;
    if hold <= 0.0 {
        return Err(ToolError("hold must be positive".into()));
    }
    let mode = a.mode.clone().unwrap_or_else(|| "approach".into()).to_lowercase();
    if !["approach", "ice", "q_vs_k", "le_chatelier"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (`approach`, `ice`, `q_vs_k` or `le_chatelier`)")));
    }
    let only = |given: bool, name: &str, ms: &[&str]| -> Result<()> {
        if given && !ms.contains(&mode.as_str()) {
            return Err(ToolError(format!("{name} is for mode {} only", ms.iter().map(|m| format!("`{m}`")).collect::<Vec<_>>().join(" or "))));
        }
        Ok(())
    };
    only(a.equation.is_some(), "equation", &["ice", "q_vs_k", "le_chatelier"])?;
    only(a.k.is_some(), "k", &["ice", "q_vs_k", "le_chatelier"])?;
    only(a.initial.is_some(), "initial", &["ice", "le_chatelier"])?;
    only(a.a0.is_some() || a.b0.is_some() || a.kf.is_some() || a.kb.is_some(), "a0, b0, kf and kb", &["approach"])?;
    only(a.q.is_some(), "q", &["q_vs_k"])?;
    only(a.change.is_some() || a.species.is_some() || a.amount.is_some() || a.delta_h.is_some() || a.t_from.is_some() || a.t_to.is_some() || a.factor.is_some(), "change, species, amount, delta_h, t_from, t_to and factor", &["le_chatelier"])?;
    let cm = Common { wid: &wid, hold, rect: a.rect, size: a.size, style: &a.style, start: a.start };
    let fade = a.fade_out.unwrap_or(false);
    let mut data = json!({"mode": mode});
    let created;
    let summary;
    let posv = |v: f64, w: &str| -> Result<f64> {
        if v.is_finite() && v > 0.0 {
            Ok(v)
        } else {
            Err(ToolError(format!("{w} must be a positive number")))
        }
    };
    match mode.as_str() {
        "approach" => {
            let (a0, b0) = (a.a0.unwrap_or(1.0), a.b0.unwrap_or(0.0));
            let (kf, kb) = (posv(a.kf.unwrap_or(0.4), "kf")?, posv(a.kb.unwrap_or(0.2), "kb")?);
            if !(a0.is_finite() && b0.is_finite() && a0 >= 0.0 && b0 >= 0.0 && a0 + b0 > 0.0) {
                return Err(ToolError("a0 and b0 must be zero or positive, not both zero".into()));
            }
            let tot = a0 + b0;
            let aeq = kb * tot / (kf + kb);
            let beq = tot - aeq;
            let lam = kf + kb;
            let tend = 7.0 / lam;
            let at = |t: f64| aeq + (a0 - aeq) * (-lam * t).exp();
            data["k"] = json!(kf / kb);
            data["equilibrium"] = json!({"A": aeq, "B": beq});
            data["k_check"] = json!(beq / aeq);
            let lines: Vec<(String, &str)> = vec![
                (format!("K = kf / kb = {}", sig(kf / kb, 4)), C_DOWN),
                (format!("[A] at equilibrium {} M", sig(aeq, 4)), PAL[0]),
                (format!("[B] at equilibrium {} M", sig(beq, 4)), PAL[1]),
                (format!("[B]/[A] = {} = K", sig(beq / aeq, 4)), GREEN),
                (format!("time constant 1/(kf+kb) = {} s", sig(1.0 / lam, 3)), C_DIM),
                ("rates equal: no net change".into(), TXT),
                ("both species still present".into(), C_DIM),
                ("a dynamic equilibrium".into(), C_DIM),
            ];
            created = draw(s, &cm, &id, &wid, "Approach to equilibrium", &lines, fade, &mut data, |c, d, l, _r, t| {
                math(c, d, l, "eq", "\\ce{A <=> B}", l.w() - 28.0, l.h() - 40.0, 34.0, C_DOWN, "right", t)?;
                let y1 = l.h() - 130.0;
                let half = (l.w() - 56.0 - 150.0) / 2.0;
                let top = a0.max(b0).max(tot) * 1.05;
                let pa = Plot { x0: 84.0, y0: 100.0, x1: 84.0 + half, y1, xr: (0.0, tend), yr: (0.0, top) };
                let (xt, _) = ticks(tend, 4.0);
                axes(c, d, l, "ea", &pa, "time t (s)", "concentration (M)", &xt, &ticks_range(0.0, top, 4.0), t)?;
                curve(c, d, l, "ca", &pa, &sample(at, 0.0, tend, 80), PAL[0], 4.0, false, t)?;
                curve(c, d, l, "cb", &pa, &sample(|x| tot - at(x), 0.0, tend, 80), PAL[1], 4.0, false, t)?;
                for (i, (v, col)) in [(aeq, PAL[0]), (beq, PAL[1])].into_iter().enumerate() {
                    curve(c, d, l, &format!("eqd{i}"), &pa, &[(0.0, v), (tend, v)], col, 1.5, true, t)?;
                }
                legend(c, d, l, "lg", &[("[A]", PAL[0]), ("[B]", PAL[1])], pa.x1 - 110.0, pa.y1 - 10.0, t)?;
                let rtop = (kf * a0).max(kb * b0).max(kf * aeq) * 1.1;
                let pb = Plot { x0: pa.x1 + 140.0, y0: 100.0, x1: l.w() - 34.0, y1, xr: (0.0, tend), yr: (0.0, rtop) };
                axes(c, d, l, "eb", &pb, "time t (s)", "rate (M/s)", &xt, &ticks_range(0.0, rtop, 4.0), t)?;
                curve(c, d, l, "rf", &pb, &sample(|x| kf * at(x), 0.0, tend, 80), PAL[2], 4.0, false, t)?;
                curve(c, d, l, "rb", &pb, &sample(|x| kb * (tot - at(x)), 0.0, tend, 80), PAL[3], 4.0, false, t)?;
                legend(c, d, l, "lg2", &[("forward", PAL[2]), ("backward", PAL[3])], pb.x1 - 130.0, pb.y1 - 10.0 - 60.0, t)?;
                txt(c, d, l, "meet", "rates meet", pb.x1 - 4.0, pb.px(0.0, kf * aeq).1 + 22.0, 20.0, TXT, "right", t)
            })?;
            summary = format!("Approach to equilibrium `{id}`: K = {}", sig(kf / kb, 4));
        }
        "ice" => {
            let r = Rxn::parse(&a.equation.clone().unwrap_or_else(|| "H2 + I2 <=> 2HI".into()))?;
            let k = posv(a.k.unwrap_or(50.0), "k")?;
            let init = match &a.initial {
                Some(v) if v.len() == r.names.len() => v.clone(),
                Some(v) => return Err(ToolError(format!("`initial` needs {} values (one per species, reactants then products), got {}", r.names.len(), v.len()))),
                None => r.default_initial(),
            };
            let (rs, ps) = r.split(&init);
            let sol = rx::solve_ice(&rs, &ps, k).map_err(ToolError)?;
            let q0 = r.q(&init);
            let sh = shift_word(q0, k);
            data["k"] = json!(k);
            data["x"] = json!(sol.x);
            data["method"] = json!(sol.method);
            data["quadratic"] = json!(sol.quad);
            data["q0"] = json!(if q0.is_finite() { json!(q0) } else { json!(null) });
            data["shift"] = json!(sh);
            data["equilibrium"] = json!(r.names.iter().zip(&sol.eq).map(|(n, v)| (n.clone(), json!(v))).collect::<serde_json::Map<_, _>>());
            data["solved_balance"] = json!(r.solved);
            let mut lines: Vec<(String, &str)> = vec![
                (format!("K = {}", sig(k, 4)), C_DOWN),
                (format!("$Q_0$ = {}", if q0.is_finite() { sig(q0, 4) } else { "infinite".to_string() }), TXT),
                (shift_text(sh).to_string(), if sh == "none" { GREEN } else { C_UP }),
                (format!("x = {} M ({})", sig(sol.x, 5), sol.method), GREEN),
            ];
            if let Some([qa, qb, qc]) = sol.quad {
                lines.push((format!("${} x^2 {} {} x {} {} = 0$", sig(qa, 4), if qb < 0.0 { "-" } else { "+" }, sig(qb.abs(), 4), if qc < 0.0 { "-" } else { "+" }, sig(qc.abs(), 4)), C_DIM));
            }
            for (n, v) in r.names.iter().zip(&sol.eq) {
                lines.push((format!("[{n}] = {} M", sig(*v, 4)), PAL[1]));
            }
            lines.push((format!("check Q = {}", sig(r.q(&sol.eq), 4)), C_DIM));
            lines.truncate(13);
            created = draw(s, &cm, &id, &wid, "ICE table", &lines, fade, &mut data, |c, d, l, _r, t| {
                math(c, d, l, "eq", &r.ce, 28.0, l.h() - 112.0, 36.0, C_DOWN, "left", t)?;
                let n = r.names.len();
                let lab = 130.0;
                let colw = ((l.w() - 56.0 - lab) / n as f64).min(160.0);
                let mut widths = vec![lab];
                widths.extend(std::iter::repeat_n(colw, n));
                let xs = |c0: &str| -> String { c0.to_string() };
                let mut heads = vec![Cell::new("", TXT)];
                let (mut ini, mut chg, mut eqs, mut val) = (vec![Cell::new(xs("Initial"), C_DOWN)], vec![Cell::new("Change", C_DOWN)], vec![Cell::new("Equilibrium", C_DOWN)], vec![Cell::new("[ ] at eq.", C_DOWN)]);
                for i in 0..n {
                    heads.push(Cell::new(format!("\\ce{{{}}}", r.names[i]), TXT));
                    let cx = if r.coefs[i] == 1 { "x".to_string() } else { format!("{}x", r.coefs[i]) };
                    ini.push(Cell::new(sig(init[i], 3), TXT));
                    chg.push(Cell::new(format!("{}{cx}", if i < r.nl { "\u{2212}" } else { "+" }), C_UP));
                    eqs.push(Cell::new(if init[i] == 0.0 { if i < r.nl { format!("\u{2212}{cx}") } else { cx.clone() } } else { format!("{} {} {cx}", sig(init[i], 3), if i < r.nl { "\u{2212}" } else { "+" }) }, TXT));
                    val.push(Cell::new(sig(sol.eq[i], 4), PAL[1]));
                }
                let rh = 52.0;
                let y = l.h() - 160.0;
                table(c, d, l, "ice", 28.0, y, &widths, rh, &[heads, ini, chg, eqs, val], 20.0, t)?;
                let ky = y - 5.0 * rh - 70.0;
                math(c, d, l, "kx", &k_tex(&r), 28.0, ky, 34.0, TXT, "left", t)?;
                txt(c, d, l, "kv", &format!("= {}", sig(k, 4)), 28.0 + math_width(&k_tex(&r), 34.0) + 16.0, ky, 30.0, C_DOWN, "left", t)?;
                txt(c, d, l, "xs", &format!("solving for x gives x = {} M", sig(sol.x, 5)), 28.0, ky - 76.0, 26.0, GREEN, "left", t)?;
                txt(c, d, l, "qs", &format!("$Q_0 = {} {} K$: {}", if q0.is_finite() { sig(q0, 3) } else { "\\infty".into() }, match sh { "right" => "<", "left" => ">", _ => "=" }, shift_text(sh)), 28.0, ky - 118.0, 22.0, C_UP, "left", t)
            })?;
            summary = format!("ICE table `{id}`: x = {} M ({}), shift {sh}", sig(sol.x, 5), sol.method);
        }
        "q_vs_k" => {
            let q = posv(a.q.unwrap_or(0.5), "q")?;
            let k = posv(a.k.unwrap_or(4.0), "k")?;
            let label = match &a.equation {
                Some(e) => Rxn::parse(e)?.ce,
                None => "\\ce{A <=> B}".to_string(),
            };
            let sh = shift_word(q, k);
            data["q"] = json!(q);
            data["k"] = json!(k);
            data["shift"] = json!(sh);
            let rel = match sh {
                "right" => "<",
                "left" => ">",
                _ => "=",
            };
            let lines: Vec<(String, &str)> = vec![
                (format!("Q = {}", sig(q, 4)), PAL[0]),
                (format!("K = {}", sig(k, 4)), PAL[1]),
                (format!("Q {rel} K"), C_DOWN),
                (shift_text(sh).to_string(), GREEN),
                ("Q is the same ratio as K".into(), C_DIM),
                ("but with the current amounts".into(), C_DIM),
                ("the system moves until Q = K".into(), C_DIM),
            ];
            created = draw(s, &cm, &id, &wid, "Reaction quotient against K", &lines, fade, &mut data, |c, d, l, _r, t| {
                let (lo, hi) = (q.min(k).log10().floor() - 1.0, q.max(k).log10().ceil() + 1.0);
                let pl = Plot { x0: 84.0, y0: 100.0, x1: 330.0, y1: l.h() - 130.0, xr: (0.0, 1.0), yr: (lo, hi) };
                let yt: Vec<(f64, String)> = (lo as i32..=hi as i32).map(|e| (e as f64, num(10f64.powi(e), (-e).max(0) as usize))).collect();
                axes(c, d, l, "qa", &pl, "", "log scale", &[], &yt, t)?;
                for (i, (v, col, nm)) in [(q, PAL[0], "Q"), (k, PAL[1], "K")].into_iter().enumerate() {
                    let x = pl.x0 + 30.0 + i as f64 * 110.0;
                    let top = pl.px(0.0, v.log10()).1;
                    poly(c, d, l, &format!("bar{i}"), x, pl.y0, x + 80.0, top, col, 0.9, col, 1.0, t)?;
                    txt(c, d, l, &format!("bv{i}"), &sig(v, 3), x + 40.0, top + 16.0, 20.0, col, "center", t)?;
                    txt(c, d, l, &format!("bn{i}"), nm, x + 40.0, pl.y0 - 28.0, 26.0, col, "center", t)?;
                }
                let (cx, cy) = (l.w() - 200.0, l.h() / 2.0 + 30.0);
                math(c, d, l, "lab", &label, cx, cy + 130.0, 34.0, TXT, "center", t)?;
                match sh {
                    "right" => arrow(c, d, l, "big", (cx - 130.0, cy), (cx + 130.0, cy), GREEN, t)?,
                    "left" => arrow(c, d, l, "big", (cx + 130.0, cy), (cx - 130.0, cy), RED, t)?,
                    _ => {
                        line(c, d, l, "bg1", &[(cx - 100.0, cy + 8.0), (cx + 100.0, cy + 8.0)], GREEN, 6.0, false, t)?;
                        line(c, d, l, "bg2", &[(cx - 100.0, cy - 8.0), (cx + 100.0, cy - 8.0)], GREEN, 6.0, false, t)?;
                    }
                }
                txt(c, d, l, "verdict", &format!("Q {rel} K"), cx, cy - 56.0, 34.0, if sh == "none" { GREEN } else { C_DOWN }, "center", t)?;
                txt(c, d, l, "v2", shift_text(sh), cx, cy - 100.0, 20.0, TXT, "center", t)
            })?;
            summary = format!("Q against K `{id}`: Q {rel} K, {}", shift_text(sh));
        }
        _ => {
            let r = Rxn::parse(&a.equation.clone().unwrap_or_else(|| "N2 + 3H2 <=> 2NH3".into()))?;
            let k = posv(a.k.unwrap_or(2.0), "k")?;
            let default_eq = a.equation.is_none();
            let init = match &a.initial {
                Some(v) if v.len() == r.names.len() => v.clone(),
                Some(v) => return Err(ToolError(format!("`initial` needs {} values, got {}", r.names.len(), v.len()))),
                None if default_eq => vec![1.0, 3.0, 0.0],
                None => r.default_initial(),
            };
            let (rs, ps) = r.split(&init);
            let old = rx::solve_ice(&rs, &ps, k).map_err(ToolError)?.eq;
            let kind = a.change.clone().unwrap_or_else(|| "concentration".into()).to_lowercase();
            let only2 = |given: bool, name: &str, m: &str| -> Result<()> {
                if given && kind != m {
                    Err(ToolError(format!("{name} is for change `{m}` only")))
                } else {
                    Ok(())
                }
            };
            only2(a.species.is_some() || a.amount.is_some(), "species and amount", "concentration")?;
            only2(a.delta_h.is_some() || a.t_from.is_some() || a.t_to.is_some(), "delta_h, t_from and t_to", "temperature")?;
            only2(a.factor.is_some(), "factor", "pressure")?;
            let (mut ev, mut k_new) = (old.clone(), k);
            let (what, why): (String, String);
            match kind.as_str() {
                "concentration" => {
                    let sp = a.species.clone().unwrap_or_else(|| r.names[0].clone());
                    let i = r.names.iter().position(|n| *n == rx::strip_state(sp.trim()).0).ok_or_else(|| ToolError(format!("`{sp}` is not in the equation ({})", r.names.join(", "))))?;
                    let amt = fin(a.amount.unwrap_or(1.0), "amount")?;
                    if amt == 0.0 || old[i] + amt < 0.0 {
                        return Err(ToolError(format!("amount must be non-zero and cannot remove more than the {} M there is", sig(old[i], 4))));
                    }
                    ev[i] += amt;
                    what = format!("{} {} M {}", if amt > 0.0 { "add" } else { "remove" }, sig(amt.abs(), 3), r.names[i]);
                    why = if (amt > 0.0) == (i < r.nl) { "adding a reactant (or removing a product) lowers Q".into() } else { "adding a product (or removing a reactant) raises Q".into() };
                }
                "temperature" => {
                    let dh = fin(a.delta_h.unwrap_or(-92.0), "delta_h")?;
                    let (t0, t1) = (posv(a.t_from.unwrap_or(300.0), "t_from")?, posv(a.t_to.unwrap_or(400.0), "t_to")?);
                    if t0 == t1 {
                        return Err(ToolError("t_to must differ from t_from".into()));
                    }
                    k_new = k * (-dh * 1000.0 / rx::R * (1.0 / t1 - 1.0 / t0)).exp();
                    what = format!("{} K to {} K", sig(t0, 4), sig(t1, 4));
                    why = format!("{} reaction: K {} to {}", if dh < 0.0 { "exothermic" } else { "endothermic" }, if k_new > k { "rises" } else { "falls" }, sig(k_new, 4));
                    data["k_new"] = json!(k_new);
                }
                "pressure" => {
                    let f = posv(a.factor.unwrap_or(2.0), "factor")?;
                    if (f - 1.0).abs() < 1e-9 {
                        return Err(ToolError("factor 1 changes nothing".into()));
                    }
                    ev.iter_mut().for_each(|v| *v *= f);
                    what = format!("volume / {}", sig(f, 3));
                    let dn: i32 = r.coefs[r.nl..].iter().sum::<u32>() as i32 - r.coefs[..r.nl].iter().sum::<u32>() as i32;
                    why = format!("gas moles {} -> {}: {}", r.coefs[..r.nl].iter().sum::<u32>(), r.coefs[r.nl..].iter().sum::<u32>(), if dn == 0 { "equal, no shift" } else { "Q changes by the factor to the power change in moles" });
                }
                other => return Err(ToolError(format!("unknown change `{other}` (`concentration`, `temperature` or `pressure`)"))),
            }
            let q_ev = r.q(&ev);
            let sh = shift_word(q_ev, k_new);
            let (rs2, ps2) = r.split(&ev);
            let new = rx::solve_ice(&rs2, &ps2, k_new).map_err(ToolError)?.eq;
            data["change"] = json!(kind);
            data["shift"] = json!(sh);
            data["q_at_change"] = json!(q_ev);
            data["k_new"] = json!(k_new);
            let m = |v: &[f64]| json!(r.names.iter().zip(v).map(|(n, x)| (n.clone(), json!(x))).collect::<serde_json::Map<_, _>>());
            data["equilibrium_old"] = m(&old);
            data["equilibrium_new"] = m(&new);
            // relax with mass-action kinetics
            let (kb, nrc) = (0.5, r.nl);
            let kf = k_new * kb;
            let cmax = ev.iter().cloned().fold(1.0, f64::max);
            let sa: f64 = r.coefs[..nrc].iter().map(|&x| x as f64).sum();
            let sc: f64 = r.coefs[nrc..].iter().map(|&x| x as f64).sum();
            let lam = kf * sa * cmax.powf(sa - 1.0) + kb * sc * cmax.powf(sc - 1.0);
            let dt = (0.2 / lam).min(0.05);
            let sim = rx::simulate(&r.coefs[..nrc], &r.coefs[nrc..], &ev, kf, kb, dt, 8000, 1);
            let tol = 0.004 * cmax;
            let t_relax = sim.iter().rev().take_while(|(_, c)| c.iter().zip(&new).all(|(a, b)| (a - b).abs() < tol)).last().map_or(sim.last().unwrap().0, |p| p.0).max(dt * 20.0);
            let (t_ev, t_end) = (t_relax * 0.6, t_relax * 0.6 + t_relax * 1.5);
            let mut lines: Vec<(String, &str)> = vec![
                (what.clone(), C_DOWN),
                (format!("Q = {} at the change", sig(q_ev, 4)), TXT),
                (format!("K = {}", sig(k_new, 4)), TXT),
                (shift_text(sh).to_string(), if sh == "right" { GREEN } else { RED }),
                (why.clone(), C_DIM),
            ];
            for (i, n) in r.names.iter().enumerate() {
                lines.push((format!("[{n}] {} -> {}", sig(old[i], 3), sig(new[i], 3)), PAL[i]));
            }
            lines.push(("Q = K again at the new".into(), C_DIM));
            lines.push(("equilibrium".into(), C_DIM));
            lines.truncate(13);
            let tt = match kind.as_str() {
                "concentration" => "Le Chatelier: concentration",
                "temperature" => "Le Chatelier: temperature",
                _ => "Le Chatelier: pressure",
            };
            created = draw(s, &cm, &id, &wid, tt, &lines, fade, &mut data, |c, d, l, _r, t| {
                math(c, d, l, "eqn", &r.ce, l.w() - 28.0, l.h() - 40.0, 30.0, C_DOWN, "right", t)?;
                let ymax = sim.iter().filter(|p| p.0 <= t_end - t_ev).flat_map(|p| p.1.iter().cloned()).chain(old.iter().cloned()).fold(0.0, f64::max);
                let pl = Plot { x0: 84.0, y0: 100.0, x1: l.w() - 130.0, y1: l.h() - 130.0, xr: (0.0, t_end), yr: (0.0, ymax * 1.12) };
                let (xt, _) = ticks(t_end, 5.0);
                axes(c, d, l, "la", &pl, "time t (arbitrary units)", "concentration (M)", &xt, &ticks_range(0.0, ymax * 1.1, 4.0), t)?;
                let n_in = sim.iter().filter(|p| p.0 <= t_end - t_ev).count();
                let step = (n_in / 150).max(1);
                for i in 0..r.names.len() {
                    let mut pts = vec![(0.0, old[i]), (t_ev, old[i])];
                    pts.extend(sim.iter().step_by(step).filter(|p| p.0 <= t_end - t_ev).map(|p| (t_ev + p.0, p.1[i])));
                    curve(c, d, l, &format!("sp{i}"), &pl, &pts, PAL[i], 4.0, false, t)?;
                    curve(c, d, l, &format!("nw{i}"), &pl, &[(t_ev + t_relax * 0.6, new[i]), (t_end, new[i])], PAL[i], 1.5, true, t)?;
                }
                let ex = pl.px(t_ev, 0.0).0;
                line(c, d, l, "ev", &[(ex, pl.y0), (ex, pl.y1)], C_DIM, 2.0, true, t)?;
                txt(c, d, l, "evt", &what, ex + 10.0, pl.y1 - 6.0, 20.0, C_DOWN, "left", t)?;
                txt(c, d, l, "old", "old equilibrium", (pl.x0 + ex) / 2.0, pl.y0 + 20.0, 20.0, C_DIM, "center", t)?;
                txt(c, d, l, "new", "new equilibrium", pl.x1 - 6.0, pl.y1 - 6.0, 20.0, C_DIM, "right", t)?;
                // species names at the right end of the curves, pushed apart so they never overlap
                let mut ys: Vec<(usize, f64)> = (0..r.names.len()).map(|i| (i, pl.px(0.0, new[i]).1)).collect();
                ys.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
                for k in 1..ys.len() {
                    if ys[k].1 - ys[k - 1].1 < 26.0 {
                        ys[k].1 = ys[k - 1].1 + 26.0;
                    }
                }
                for (i, y) in ys {
                    txt(c, d, l, &format!("nm{i}"), &r.names[i], pl.x1 + 22.0, y, 20.0, PAL[i], "left", t)?;
                }
                Ok(())
            })?;
            summary = format!("Le Chatelier `{id}` ({kind}): {}", shift_text(sh));
        }
    }
    Ok(Outcome::new(summary).created(created).data(data))
}
