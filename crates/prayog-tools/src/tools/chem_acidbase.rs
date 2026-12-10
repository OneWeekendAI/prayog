//! Chemistry toolset: `chem_acidbase`. Five modes: `ph_scale`, `strength`, `titration` (exact charge-balance curves), `buffer`
//! (Henderson-Hasselbalch) and `indicator`. The maths lives in `crate::chemistry::solution`.
use super::chem_card::*;
use super::chem_plot::*;
use super::chem_reaction::sig;
use super::physics_gauss::{fin, Card, Ctx};
use crate::chemistry::solution as so;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("chem_acidbase", "chemistry", 2, "Acids and bases, `mode` ph_scale | strength | titration | buffer | indicator. `ph_scale` (default): the 0 to 14 pH scale as a colour bar with common substances placed on it (`substances`, default true), an arrow at the given `ph` (default 3) or `h` ([H+] in mol/L) and the readouts [H+], [OH-], pH and pOH with pH + pOH = 14 at 25 C. `strength`: a strong acid and a weak acid of the same `conc` (mol/L, default 0.1) as particle pictures (100 molecules; strong ones are all split into H+ and A-, weak ones mostly whole) with Ka (`ka`, default 1.8e-5), the exact % ionised and pH. `titration`: pH against titrant volume from the exact charge balance of every ion (no approximations): `analyte` strong_acid | weak_acid (default; `ka` default 1.8e-5, ethanoic acid) | weak_base (`kb`, default 1.8e-5, ammonia, titrated with a strong acid) | diprotic (`ka`, `ka2`, default 1.0e-3 and 1.0e-7 style values 1.2e-2 and 6.6e-8), `analyte_m` (default 0.1), `analyte_ml` (default 25), `titrant_m` (default 0.1); marks the equivalence point(s), the half-equivalence point (pH = pKa) and shades the buffer region (ratio 1:10 to 10:1); `apparatus: true` adds a burette and flask (the flask takes the indicator colour at `volume` mL, default the equivalence volume); `indicator` (methyl orange, methyl red, litmus, bromothymol blue or phenolphthalein) draws its colour range as a band and says whether it suits the equivalence point. `buffer`: the Henderson-Hasselbalch line pH = pKa + log([base]/[acid]) (`pka` default 4.76, `acid_m` and `base_m` default 0.1) with the buffer range pKa +/- 1, and the effect of adding `added` mol/L of strong acid (positive, default 0.02) or base (negative) on the buffer against pure water. `indicator`: bars for the colour change ranges of `indicators` (default all five) on the pH scale, with an optional marker at `ph` and the colour each shows there. Needs a big drawing area (at least 900 by 520 px): make the world fill the canvas with phys_world rect [0, 0, 1280, 720], ground false, axes false, scale_bar false, axis_labels false. Static layout, revealed over 0.8 s and held `hold` seconds (default 5); 2.5D card look by default, `style: \"flat\"` opts out. Refuses an unknown mode, indicator or analyte, non-positive concentrations, a base or acid added beyond the buffer, and an option used in a mode that does not take it. Returns the mode and per mode: ph, poh, h, oh (ph_scale); ka, ph_strong, ph_weak, percent_ionised (strength); ph_initial, eq_volumes, ph_eq, half_eq ([volume, pH]), pkas, buffer_regions, ph_at_volume, indicator_ok (titration); ph_buffer, ph_after, ph_water_after (buffer); ranges (indicator).", AcidBaseArgs, r#"{"id":"ab","mode":"titration","analyte":"weak_acid","indicator":"phenolphthalein"}"#, chem_acidbase)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AcidBaseArgs {
    /// Id prefix (default `ab`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `ph_scale` (default), `strength`, `titration`, `buffer` or `indicator`.
    pub mode: Option<String>,
    /// pH to mark (ph_scale default 3; indicator: optional marker).
    pub ph: Option<f64>,
    /// [H+] in mol/L instead of `ph` (ph_scale only).
    pub h: Option<f64>,
    /// Place common substances on the scale (ph_scale only; default true).
    pub substances: Option<bool>,
    /// Acid concentration in mol/L (strength only; default 0.1).
    pub conc: Option<f64>,
    /// Ka of the weak acid (strength, titration weak_acid and diprotic; default 1.8e-5).
    pub ka: Option<f64>,
    /// Second Ka (titration diprotic only).
    pub ka2: Option<f64>,
    /// Kb of the weak base (titration weak_base only; default 1.8e-5).
    pub kb: Option<f64>,
    /// `strong_acid`, `weak_acid` (default), `weak_base` or `diprotic` (titration only).
    pub analyte: Option<String>,
    /// Analyte concentration in mol/L (titration only; default 0.1).
    pub analyte_m: Option<f64>,
    /// Analyte volume in mL (titration only; default 25).
    pub analyte_ml: Option<f64>,
    /// Titrant concentration in mol/L (titration only; default 0.1).
    pub titrant_m: Option<f64>,
    /// Titrant volume in mL to mark on the curve (titration only).
    pub volume: Option<f64>,
    /// Draw a burette and a flask beside the curve (titration only; default false).
    pub apparatus: Option<bool>,
    /// Indicator to show against the curve (titration only).
    pub indicator: Option<String>,
    /// pKa of the buffer acid (buffer only; default 4.76).
    pub pka: Option<f64>,
    /// Acid (HA) concentration in mol/L (buffer only; default 0.1).
    pub acid_m: Option<f64>,
    /// Conjugate base (A-) concentration in mol/L (buffer only; default 0.1).
    pub base_m: Option<f64>,
    /// Strong acid (positive) or base (negative) added in mol/L (buffer only; default 0.02).
    pub added: Option<f64>,
    /// Indicators to show (indicator only; default all five).
    pub indicators: Option<Vec<String>>,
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

pub(super) fn pos(v: f64, what: &str) -> Result<f64> {
    if v.is_finite() && v > 0.0 {
        Ok(v)
    } else {
        Err(ToolError(format!("{what} must be a positive number")))
    }
}

/// `1.80e-5` style number text.
pub(super) fn sci(v: f64) -> String {
    format!("{v:.2e}")
}

const UNI: [&str; 7] = ["#e53935", "#fb8c00", "#fdd835", "#7cb342", "#26a69a", "#1e88e5", "#5e35b1"];
const SUBSTANCES: [(&str, f64); 14] = [
    ("battery acid", 0.5),
    ("stomach acid", 1.5),
    ("lemon juice", 2.2),
    ("vinegar", 2.9),
    ("tomato", 4.5),
    ("black coffee", 5.0),
    ("rain", 5.6),
    ("milk", 6.5),
    ("pure water", 7.0),
    ("blood", 7.4),
    ("sea water", 8.1),
    ("baking soda", 8.3),
    ("ammonia", 11.5),
    ("bleach", 12.5),
];

#[allow(clippy::needless_late_init)]
fn chem_acidbase(s: &mut Session, a: AcidBaseArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "ab".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let hold = fin(a.hold.unwrap_or(5.0), "hold")?;
    if hold <= 0.0 {
        return Err(ToolError("hold must be positive".into()));
    }
    let mode = a.mode.clone().unwrap_or_else(|| "ph_scale".into()).to_lowercase();
    if !["ph_scale", "strength", "titration", "buffer", "indicator"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (`ph_scale`, `strength`, `titration`, `buffer` or `indicator`)")));
    }
    let only = |given: bool, name: &str, ms: &[&str]| -> Result<()> {
        if given && !ms.contains(&mode.as_str()) {
            return Err(ToolError(format!("{name} is for mode {} only", ms.iter().map(|m| format!("`{m}`")).collect::<Vec<_>>().join(" or "))));
        }
        Ok(())
    };
    only(a.ph.is_some(), "ph", &["ph_scale", "indicator"])?;
    only(a.h.is_some() || a.substances.is_some(), "h and substances", &["ph_scale"])?;
    only(a.conc.is_some(), "conc", &["strength"])?;
    only(a.ka.is_some(), "ka", &["strength", "titration"])?;
    only(a.ka2.is_some() || a.kb.is_some() || a.analyte.is_some() || a.analyte_m.is_some() || a.analyte_ml.is_some() || a.titrant_m.is_some() || a.volume.is_some() || a.apparatus.is_some() || a.indicator.is_some(), "ka2, kb, analyte, analyte_m, analyte_ml, titrant_m, volume, apparatus and indicator", &["titration"])?;
    only(a.pka.is_some() || a.acid_m.is_some() || a.base_m.is_some() || a.added.is_some(), "pka, acid_m, base_m and added", &["buffer"])?;
    only(a.indicators.is_some(), "indicators", &["indicator"])?;
    let cm = Common { wid: &wid, hold, rect: a.rect, size: a.size, style: &a.style, start: a.start };
    let fade = a.fade_out.unwrap_or(false);
    let mut data = json!({"mode": mode});
    let created;
    let summary;
    match mode.as_str() {
        "ph_scale" => {
            let ph = match (a.ph, a.h) {
                (Some(_), Some(_)) => return Err(ToolError("give `ph` or `h`, not both".into())),
                (_, Some(h)) => so::ph_of(pos(h, "h")?),
                (p, None) => fin(p.unwrap_or(3.0), "ph")?,
            };
            if !(0.0..=14.0).contains(&ph) {
                return Err(ToolError(format!("ph {} is off the 0 to 14 scale", sig(ph, 4))));
            }
            let (h, poh) = (10f64.powf(-ph), 14.0 - ph);
            let oh = 10f64.powf(-poh);
            data["ph"] = json!(ph);
            data["poh"] = json!(poh);
            data["h"] = json!(h);
            data["oh"] = json!(oh);
            let what = if (ph - 7.0).abs() < 0.005 { "neutral" } else if ph < 7.0 { "acidic" } else { "basic" };
            let subs = a.substances.unwrap_or(true);
            let lines: Vec<(String, &str)> = vec![
                (format!("pH = {}", sig(ph, 4)), C_DOWN),
                (format!("pOH = {}", sig(poh, 4)), C_UP),
                (format!("[H+] = {} mol/L", sci(h)), C_DOWN),
                (format!("[OH-] = {} mol/L", sci(oh)), C_UP),
                ("pH + pOH = 14.00 at 25 °C".into(), GREEN),
                (format!("{what} solution"), if ph < 6.995 { RED } else if ph > 7.005 { C_UP } else { GREEN }),
                ("each pH step: [H+] x 10".into(), C_DIM),
            ];
            created = draw(s, &cm, &id, &wid, "The pH scale", &lines, fade, &mut data, |c, d, l, _r, t| ph_scale(c, d, l, t, ph, subs))?;
            summary = format!("pH scale `{id}`: pH {}", sig(ph, 4));
        }
        "strength" => {
            let conc = pos(a.conc.unwrap_or(0.1), "conc")?;
            let ka = pos(a.ka.unwrap_or(1.8e-5), "ka")?;
            if ka > 1.0 {
                return Err(ToolError("ka above 1 is a strong acid: use a smaller ka for the weak acid".into()));
            }
            let (hs, hw) = (so::strong_acid_h(conc), so::weak_acid_h(conc, ka));
            let alpha = so::ionised_fraction(conc, ka);
            data["ka"] = json!(ka);
            data["ph_strong"] = json!(so::ph_of(hs));
            data["ph_weak"] = json!(so::ph_of(hw));
            data["percent_ionised"] = json!(alpha * 100.0);
            data["h_weak"] = json!(hw);
            let lines: Vec<(String, &str)> = vec![
                (format!("c = {} mol/L", sig(conc, 4)), TXT),
                ("strong acid: 100 % ionised".into(), PAL[0]),
                (format!("  pH = {}", sig(so::ph_of(hs), 4)), PAL[0]),
                (format!("weak acid: Ka = {}", sci(ka)), PAL[2]),
                (format!("  ionised: {} %", sig(alpha * 100.0, 3)), PAL[2]),
                (format!("  [H+] = {} mol/L", sci(hw)), PAL[2]),
                (format!("  pH = {}", sig(so::ph_of(hw), 4)), PAL[2]),
                ("same c, weaker acid, higher pH".into(), C_DIM),
            ];
            created = draw(s, &cm, &id, &wid, "Strong and weak acids", &lines, fade, &mut data, |c, d, l, _r, t| strength(c, d, l, t, alpha))?;
            summary = format!("Acid strength `{id}`: weak acid {} % ionised, pH {}", sig(alpha * 100.0, 3), sig(so::ph_of(hw), 4));
        }
        "titration" => {
            let (ca, va, ct) = (pos(a.analyte_m.unwrap_or(0.1), "analyte_m")?, pos(a.analyte_ml.unwrap_or(25.0), "analyte_ml")?, pos(a.titrant_m.unwrap_or(0.1), "titrant_m")?);
            let an = a.analyte.clone().unwrap_or_else(|| "weak_acid".into()).to_lowercase();
            let (kind, base) = match an.as_str() {
                "strong_acid" => {
                    only(false, "", &[])?;
                    if a.ka.is_some() {
                        return Err(ToolError("ka is for the weak_acid and diprotic analytes".into()));
                    }
                    (so::Kind::StrongAcid, false)
                }
                "weak_acid" => (so::Kind::WeakAcid(pos(a.ka.unwrap_or(1.8e-5), "ka")?), false),
                "weak_base" => (so::Kind::WeakBase(pos(a.kb.unwrap_or(1.8e-5), "kb")?), true),
                "diprotic" => {
                    let (k1, k2) = (pos(a.ka.unwrap_or(1.2e-2), "ka")?, pos(a.ka2.unwrap_or(6.6e-8), "ka2")?);
                    if k2 >= k1 {
                        return Err(ToolError("ka2 must be smaller than ka".into()));
                    }
                    (so::Kind::Diprotic(k1, k2), false)
                }
                _ => return Err(ToolError(format!("unknown analyte `{an}` (`strong_acid`, `weak_acid`, `weak_base` or `diprotic`)"))),
            };
            if (a.kb.is_some() && an != "weak_base") || (a.ka2.is_some() && an != "diprotic") {
                return Err(ToolError("kb is for the weak_base analyte and ka2 for the diprotic one".into()));
            }
            let tt = so::Titration { kind, ca, va, ct };
            let ind = match &a.indicator {
                Some(n) => Some(so::find_indicator(n).ok_or_else(|| ToolError(format!("unknown indicator `{n}` ({})", so::INDICATORS.iter().map(|i| i.name).collect::<Vec<_>>().join(", "))))?),
                None => None,
            };
            let app = a.apparatus.unwrap_or(false);
            let eq = tt.eq_volume();
            let vm = match a.volume {
                Some(v) if v.is_finite() && v >= 0.0 => Some(v),
                Some(_) => return Err(ToolError("volume must be zero or positive".into())),
                None => app.then_some(eq),
            };
            let stages = tt.stages();
            let vmax = eq * if stages == 1 { 2.0 } else { 2.5 };
            if vm.is_some_and(|v| v > vmax) {
                return Err(ToolError(format!("volume must be at most {} mL (the end of the curve)", sig(vmax, 4))));
            }
            let eqs: Vec<f64> = (1..=stages).map(|k| eq * k as f64).collect();
            let ph_eq: Vec<f64> = eqs.iter().map(|&v| tt.ph(v)).collect();
            let pkas = tt.pkas();
            let half: Vec<(f64, f64)> = (0..pkas.len()).map(|k| (eq * (k as f64 + 0.5), tt.ph(eq * (k as f64 + 0.5)))).collect();
            let ph0 = tt.ph(0.0);
            let regions = tt.buffer_regions();
            // the steep part around the first equivalence point: 0.1 % of the titrant either side
            let (j1, j2) = (tt.ph(eq * 0.999), tt.ph(eq * 1.001));
            let (jlo, jhi) = (j1.min(j2), j1.max(j2));
            let suits = ind.map(|i| i.hi >= jlo && i.lo <= jhi);
            data["ph_initial"] = json!(ph0);
            data["eq_volumes"] = json!(eqs);
            data["ph_eq"] = json!(ph_eq);
            data["half_eq"] = json!(half.iter().map(|h| [h.0, h.1]).collect::<Vec<_>>());
            data["pkas"] = json!(pkas);
            data["buffer_regions"] = json!(regions.iter().map(|r| [r.0, r.1]).collect::<Vec<_>>());
            data["ph_at_volume"] = json!(vm.map(|v| tt.ph(v)));
            data["indicator_ok"] = json!(suits);
            data["jump"] = json!([jlo, jhi]);
            let pair = if base { ("HCl", "base") } else { ("NaOH", "acid") };
            let mut lines: Vec<(String, &str)> = vec![
                (format!("{} mL of {} mol/L {} vs {} mol/L {}", sig(va, 4), sig(ca, 4), if base { "weak base" } else if stages == 2 { "diprotic acid" } else if matches!(kind, so::Kind::StrongAcid) { "strong acid" } else { "weak acid" }, sig(ct, 4), pair.0), TXT),
                (format!("start: pH {}", sig(ph0, 4)), C_UP),
            ];
            for (k, (e, p)) in eqs.iter().zip(&ph_eq).enumerate() {
                lines.push((format!("equivalence{}: {} mL, pH {}", if stages == 2 { format!(" {}", k + 1) } else { String::new() }, sig(*e, 4), sig(*p, 4)), C_DOWN));
            }
            for (k, h) in half.iter().enumerate() {
                lines.push((format!("half-equivalence {} mL: pH {} = pKa{}", sig(h.0, 4), sig(h.1, 3), if stages == 2 { format!("{}", k + 1) } else { String::new() }), GREEN));
            }
            if let Some(r) = regions.first() {
                lines.push((format!("buffer region {} to {} mL", sig(r.0, 3), sig(r.1, 3)), GREEN));
            } else {
                lines.push(("strong acid: no buffer region".into(), C_DIM));
            }
            if let (Some(i), Some(ok)) = (ind, suits) {
                lines.push((format!("{} ({} - {}): {}", i.name, sig(i.lo, 3), sig(i.hi, 3), if ok { "changes colour in the jump: suitable" } else { "colour change is off the jump: unsuitable" }), if ok { GREEN } else { RED }));
            }
            if let Some(v) = vm {
                lines.push((format!("at {} mL: pH {}", sig(v, 4), sig(tt.ph(v), 4)), TXT));
            }
            created = draw(s, &cm, &id, &wid, "Titration curve", &lines, fade, &mut data, |c, d, l, _r, t| titration(c, d, l, t, &tt, vmax, ind, app, vm, &half))?;
            summary = format!("Titration `{id}`: equivalence at {} mL, pH {}", sig(eq, 4), sig(ph_eq[0], 4));
        }
        "buffer" => {
            let pka = fin(a.pka.unwrap_or(4.76), "pka")?;
            let (am, bm) = (pos(a.acid_m.unwrap_or(0.1), "acid_m")?, pos(a.base_m.unwrap_or(0.1), "base_m")?);
            let added = fin(a.added.unwrap_or(0.02), "added")?;
            let after = so::buffer_after(am, bm, added).ok_or_else(|| ToolError(format!("adding {} mol/L uses up the {} of the buffer: it is beyond the buffer capacity", sig(added.abs(), 3), if added > 0.0 { "base (A-)" } else { "acid (HA)" })))?;
            let (p0, p1) = (so::henderson(pka, bm, am), so::henderson(pka, after.1, after.0));
            let w1 = so::water_after(added);
            data["pka"] = json!(pka);
            data["ph_buffer"] = json!(p0);
            data["ph_after"] = json!(p1);
            data["ph_water_after"] = json!(w1);
            data["ratio"] = json!(bm / am);
            let kind = if added >= 0.0 { "acid" } else { "base" };
            let lines: Vec<(String, &str)> = vec![
                (format!("pKa = {}", sig(pka, 4)), C_DOWN),
                (format!("[A-] / [HA] = {}", sig(bm / am, 4)), C_UP),
                (format!("pH = {}", sig(p0, 4)), GREEN),
                (format!("add {} mol/L strong {kind}", sig(added.abs(), 3)), TXT),
                (format!("buffer: pH {} (change {})", sig(p1, 4), sig(p1 - p0, 2)), GREEN),
                (format!("water: pH {} (change {})", sig(w1, 4), sig(w1 - 7.0, 3)), RED),
                ("a buffer resists pH change".into(), C_DIM),
                ("best within pKa +/- 1".into(), C_DIM),
            ];
            created = draw(s, &cm, &id, &wid, "Buffer", &lines, fade, &mut data, |c, d, l, _r, t| buffer(c, d, l, t, pka, (am, bm), p0, p1, w1, added))?;
            summary = format!("Buffer `{id}`: pH {} before, {} after adding {} mol/L {kind}; water would reach {}", sig(p0, 4), sig(p1, 4), sig(added.abs(), 3), sig(w1, 4));
        }
        _ => {
            let names = a.indicators.clone().unwrap_or_else(|| so::INDICATORS.iter().map(|i| i.name.to_string()).collect());
            if names.is_empty() || names.len() > 5 {
                return Err(ToolError("`indicators` is one to five indicator names".into()));
            }
            let mut inds = vec![];
            for n in &names {
                inds.push(so::find_indicator(n).ok_or_else(|| ToolError(format!("unknown indicator `{n}` ({})", so::INDICATORS.iter().map(|i| i.name).collect::<Vec<_>>().join(", "))))?);
            }
            let ph = match a.ph {
                Some(p) if (0.0..=14.0).contains(&p) => Some(p),
                Some(_) => return Err(ToolError("ph must be between 0 and 14".into())),
                None => None,
            };
            data["ranges"] = json!(inds.iter().map(|i| json!({"name": i.name, "lo": i.lo, "hi": i.hi, "acid": i.acid_colour, "base": i.base_colour})).collect::<Vec<_>>());
            let mut lines: Vec<(String, &str)> = vec![("colour changes over about 1.5 pH units".into(), TXT)];
            for i in &inds {
                lines.push((format!("{}: {} - {}", i.name, sig(i.lo, 3), sig(i.hi, 3)), C_DOWN));
            }
            if let Some(p) = ph {
                lines.push((format!("at pH {}:", sig(p, 3)), GREEN));
                for i in &inds {
                    lines.push((format!("  {}: {}", i.name, if p < i.lo { i.acid_colour } else if p > i.hi { i.base_colour } else { "changing" }), TXT));
                }
            }
            created = draw(s, &cm, &id, &wid, "Indicators", &lines, fade, &mut data, |c, d, l, _r, t| indicators(c, d, l, t, &inds, ph))?;
            summary = format!("Indicators `{id}`: {} colour ranges on the pH scale", inds.len());
        }
    }
    Ok(Outcome::new(summary).created(created).data(data))
}

fn ph_scale(c: &mut Ctx, d: &mut Doc, l: &Card, t: f64, ph: f64, subs: bool) -> Result<()> {
    let (x0, x1) = (50.0, l.w() - 50.0);
    let ppu = (x1 - x0) / 14.0;
    let yb = l.h() - 240.0;
    let bh = 56.0;
    for k in 0..28 {
        let (a, b) = (k as f64 * 0.5, (k as f64 + 1.0) * 0.5);
        poly(c, d, l, &format!("bar{k}"), x0 + a * ppu, yb, x0 + b * ppu, yb + bh, &ramp(&UNI, (a + 0.25) / 14.0), 1.0, "#00000000", 0.0, t)?;
    }
    for k in 0..=14 {
        let col = ramp(&UNI, k as f64 / 14.0);
        txt(c, d, l, &format!("pn{k}"), &k.to_string(), (x0 + k as f64 * ppu).clamp(x0 + 12.0, x1 - 16.0), yb + bh / 2.0, 22.0, ink(&col), "center", t)?;
    }
    txt(c, d, l, "acid", "acidic", x0, yb + bh + 76.0, 22.0, RED, "left", t)?;
    txt(c, d, l, "base", "basic", x1, yb + bh + 76.0, 22.0, PAL[0], "right", t)?;
    txt(c, d, l, "neut", "neutral", x0 + 7.0 * ppu, yb + bh + 76.0, 22.0, GREEN, "center", t)?;
    // the marker
    let xm = x0 + ph * ppu;
    arrow(c, d, l, "mk", (xm, yb + bh + 52.0), (xm, yb + bh + 4.0), C_DOWN, t)?;
    txt(c, d, l, "mkt", &format!("pH {}", sig(ph, 3)), xm.clamp(x0 + 50.0, x1 - 50.0), yb + bh + 74.0 + 30.0, 26.0, C_DOWN, "center", t)?;
    if subs {
        let mut ends: Vec<f64> = vec![];
        let mut put: Vec<(usize, f64, f64, f64, f64, usize)> = vec![];
        for (k, (name, p)) in SUBSTANCES.iter().enumerate() {
            let w = tw(name, 20.0);
            let x = x0 + p * ppu;
            let cx = x.clamp(14.0 + w / 2.0, l.w() - 14.0 - w / 2.0);
            let row = ends.iter().position(|&e| cx - w / 2.0 > e + 12.0).unwrap_or(ends.len());
            if row == ends.len() {
                ends.push(0.0);
            }
            ends[row] = cx + w / 2.0;
            put.push((k, x, cx, w, yb - 36.0 - 42.0 * row as f64, row));
        }
        for (k, x, _, _, y, _) in &put {
            line(c, d, l, &format!("ld{k}"), &[(*x, yb), (*x, *y + 14.0)], &ramp(&UNI, SUBSTANCES[*k].1 / 14.0), 2.0, false, t)?;
        }
        for (k, _, cx, w, y, _) in &put {
            poly(c, d, l, &format!("sc{k}"), cx - w / 2.0 - 4.0, y - 13.0, cx + w / 2.0 + 4.0, y + 13.0, C_BG, 1.0, "#00000000", 0.0, t)?;
            txt(c, d, l, &format!("sn{k}"), SUBSTANCES[*k].0, *cx, *y, 20.0, TXT, "center", t)?;
        }
    }
    math(c, d, l, "kw", "K_w=[\\ce{H+}][\\ce{OH-}]=10^{-14}", 28.0, 56.0, 28.0, C_UP, "left", t)?;
    txt(c, d, l, "sum", "pH + pOH = 14", l.w() - 28.0, 56.0, 28.0, GREEN, "right", t)
}

#[allow(clippy::too_many_arguments)]
fn strength(c: &mut Ctx, d: &mut Doc, l: &Card, t: f64, alpha: f64) -> Result<()> {
    let pw = (l.w() - 84.0) / 2.0;
    let (yt, yb) = (l.h() - 150.0, 210.0);
    let cell = ((pw - 20.0) / 10.0).min((yt - yb - 20.0) / 10.0);
    let n_split = ((alpha * 100.0).round() as usize).max(1);
    let split: Vec<usize> = (0..n_split).map(|k| (k * 37 + 11) % 100).collect();
    for (p, strong) in [(0usize, true), (1, false)] {
        let px = 28.0 + p as f64 * (pw + 28.0);
        let bx = px + (pw - 10.0 * cell) / 2.0 - 8.0;
        let by = yb;
        math(c, d, l, &format!("hd{p}"), if strong { "\\ce{HA -> H+ + A-}" } else { "\\ce{HA <=> H+ + A-}" }, px + pw / 2.0, yt + 42.0, 28.0, TXT, "center", t)?;
        txt(c, d, l, &format!("nm{p}"), if strong { "strong acid" } else { "weak acid" }, px + pw / 2.0, yt + 10.0, 22.0, if strong { PAL[0] } else { PAL[2] }, "center", t)?;
        poly(c, d, l, &format!("bk{p}"), bx - 8.0, by - 8.0, bx + 10.0 * cell + 8.0, by + 10.0 * cell + 8.0, "#101a33", 1.0, AXIS, 2.0, t)?;
        for k in 0..100 {
            let (cx, cy) = (bx + (k % 10) as f64 * cell + cell / 2.0, by + (k / 10) as f64 * cell + cell / 2.0);
            let ion = strong || split.contains(&k);
            let (ra, rh) = (cell * 0.30, cell * 0.17);
            if ion {
                dot(c, d, l, &format!("a{p}_{k}"), cx - cell * 0.22, cy - cell * 0.18, ra, PAL[0], t)?;
                dot(c, d, l, &format!("h{p}_{k}"), cx + cell * 0.24, cy + cell * 0.2, rh, C_DOWN, t)?;
            } else {
                dot(c, d, l, &format!("a{p}_{k}"), cx - cell * 0.12, cy, ra, PAL[0], t)?;
                dot(c, d, l, &format!("h{p}_{k}"), cx + cell * 0.22, cy, rh, C_DOWN, t)?;
            }
        }
        // % ionised bar
        let fr = if strong { 1.0 } else { alpha };
        poly(c, d, l, &format!("pb{p}"), px, 120.0, px + pw, 148.0, "#101a33", 1.0, AXIS, 2.0, t)?;
        poly(c, d, l, &format!("pf{p}"), px, 120.0, px + (pw * fr).max(3.0), 148.0, if strong { PAL[0] } else { PAL[2] }, 1.0, "#00000000", 0.0, t)?;
        txt(c, d, l, &format!("pt{p}"), &format!("ionised: {} %", sig(fr * 100.0, 3)), px + pw / 2.0, 90.0, 22.0, TXT, "center", t)?;
    }
    for (k, (txt_, col)) in [("A- (the acid's anion)", PAL[0]), ("H+", C_DOWN)].iter().enumerate() {
        let x = 28.0 + k as f64 * 300.0;
        dot(c, d, l, &format!("lg{k}"), x + 8.0, 44.0, 8.0, col, t)?;
        txt(c, d, l, &format!("lgt{k}"), txt_, x + 26.0, 44.0, 20.0, TXT, "left", t)?;
    }
    txt(c, d, l, "note", "100 molecules shown", l.w() - 28.0, 44.0, 20.0, C_DIM, "right", t)
}

#[allow(clippy::too_many_arguments)]
fn titration(c: &mut Ctx, d: &mut Doc, l: &Card, t: f64, tt: &so::Titration, vmax: f64, ind: Option<&so::Indicator>, app: bool, vm: Option<f64>, half: &[(f64, f64)]) -> Result<()> {
    let x0 = if app { 240.0 } else { 78.0 };
    let pl = Plot { x0, y0: 96.0, x1: l.w() - 34.0, y1: l.h() - 112.0, xr: (0.0, vmax), yr: (0.0, 14.0) };
    let yt: Vec<(f64, String)> = (0..=7).map(|k| (2.0 * k as f64, (2 * k).to_string())).collect();
    axes(c, d, l, "ta", &pl, "titrant volume (mL)", "pH", &ticks_range(0.0, vmax, 6.0), &yt, t)?;
    let pts = sample(|v| tt.ph(v), 0.0, vmax, 400);
    let rising = !matches!(tt.kind, so::Kind::WeakBase(_));
    for (k, r) in tt.buffer_regions().iter().enumerate() {
        let (a, b) = (pl.px(r.0, 0.0), pl.px(r.1, 14.0));
        poly(c, d, l, &format!("bf{k}"), a.0, a.1, b.0, b.1, GREEN, 0.14, "#00000000", 0.0, t)?;
        if vmax > 0.0 {
            txt(c, d, l, &format!("bft{k}"), "buffer", (a.0 + b.0) / 2.0, pl.y0 + 22.0, 20.0, GREEN, "center", t)?;
        }
    }
    if let Some(i) = ind {
        let (a, b) = (pl.px(0.0, i.lo).1, pl.px(0.0, i.hi).1);
        for k in 0..10 {
            let (ya, yb) = (a + (b - a) * k as f64 / 10.0, a + (b - a) * (k as f64 + 1.0) / 10.0);
            poly(c, d, l, &format!("ib{k}"), pl.x0, ya, pl.x1, yb, &ramp(&[i.acid, i.base], (k as f64 + 0.5) / 10.0), 0.30, "#00000000", 0.0, t)?;
        }
        let lab = i.name.to_string();
        let span = (tw(&lab, 20.0) + 30.0) / (pl.x1 - pl.x0) * vmax;
        let hits = |v0: f64| (0..=40).any(|k| {
            let p = tt.ph(v0 + span * k as f64 / 40.0);
            p > i.lo - 0.5 && p < i.hi + 0.5
        });
        let (tx, al) = if !hits(0.0) || hits(vmax - span) { (pl.x0 + 10.0, "left") } else { (pl.x1 - 10.0, "right") };
        txt(c, d, l, "ibt", &lab, tx, (a + b) / 2.0, 20.0, TXT, al, t)?;
    }
    curve(c, d, l, "cv", &pl, &pts, PAL[0], 5.0, false, t)?;
    let sgn = if rising { -1.0 } else { 1.0 };
    for (k, (v, p)) in half.iter().enumerate() {
        let (x, y) = pl.px(*v, *p);
        line(c, d, l, &format!("hx{k}"), &[(x, pl.y0), (x, y)], C_DIM, 1.5, true, t)?;
        line(c, d, l, &format!("hy{k}"), &[(pl.x0, y), (x, y)], C_DIM, 1.5, true, t)?;
        dot(c, d, l, &format!("hd{k}"), x, y, 7.0, GREEN, t)?;
        let lab = if half.len() == 2 { format!("pKa{} = {}", k + 1, sig(*p, 3)) } else { format!("pKa = {}", sig(*p, 3)) };
        txt(c, d, l, &format!("ht{k}"), &lab, x + 14.0, y + sgn * 18.0, 20.0, GREEN, "left", t)?;
    }
    let stages = tt.stages();
    for k in 0..stages {
        let v = tt.eq_volume() * (k as f64 + 1.0);
        let p = tt.ph(v);
        let (x, y) = pl.px(v, p);
        line(c, d, l, &format!("ex{k}"), &[(x, pl.y0), (x, y)], C_DIM, 1.5, true, t)?;
        dot(c, d, l, &format!("ed{k}"), x, y, 8.0, C_DOWN, t)?;
        txt(c, d, l, &format!("et{k}"), &format!("eq. pH {}", sig(p, 3)), x + 16.0, y + sgn * 18.0, 20.0, C_DOWN, "left", t)?;
    }
    if let Some(v) = vm {
        let p = tt.ph(v);
        let (x, y) = pl.px(v, p);
        dot(c, d, l, "vm", x, y, 11.0, "#ffffff", t)?;
        dot(c, d, l, "vm2", x, y, 6.0, PAL[0], t)?;
    }
    if app {
        let (bx, ytop, ybot) = (78.0, l.h() - 150.0, 270.0);
        let cap = (vmax / 10.0).ceil() * 10.0;
        let cap = if cap < 50.0 { 50.0 } else { cap };
        let ylev = |v: f64| ytop - (ytop - ybot) * v / cap;
        let used = vm.unwrap_or(0.0);
        poly(c, d, l, "bu", bx, ybot, bx + 34.0, ytop, "#101a33", 1.0, "#ffffff", 2.0, t)?;
        poly(c, d, l, "bul", bx + 2.0, ybot, bx + 32.0, ylev(used), PAL[0], 0.55, "#00000000", 0.0, t)?;
        let mut g = 0.0;
        while g <= cap + 1e-9 {
            line(c, d, l, &format!("bg{}", g as i64), &[(bx + 34.0, ylev(g)), (bx + 46.0, ylev(g))], AXIS, 2.0, false, t)?;
            txt(c, d, l, &format!("bgt{}", g as i64), &format!("{}", g as i64), bx + 52.0, ylev(g), 20.0, C_DIM, "left", t)?;
            g += cap / 5.0;
        }
        poly(c, d, l, "tap", bx + 8.0, ybot - 22.0, bx + 26.0, ybot - 8.0, C_DOWN, 1.0, "#ffffff", 1.5, t)?;
        line(c, d, l, "tip", &[(bx + 17.0, ybot - 22.0), (bx + 17.0, 226.0)], "#ffffff", 3.0, false, t)?;
        dot(c, d, l, "drop", bx + 17.0, 214.0, 6.0, PAL[0], t)?;
        txt(c, d, l, "bun", "burette", bx + 17.0, ytop + 22.0, 20.0, TXT, "center", t)?;
        // the flask
        let col = match (ind, vm) {
            (Some(i), Some(v)) => ramp(&[i.acid, i.base], (tt.ph(v) - i.lo) / (i.hi - i.lo)),
            _ => "#90a4ae".to_string(),
        };
        let cx = bx + 17.0;
        let (ny, by, nw, bw) = (186.0, 112.0, 20.0, 66.0);
        let at = |y: f64| nw + (bw - nw) * (ny - y) / (ny - by);
        let fy = 150.0;
        let sol = [(cx - bw, by), (cx + bw, by), (cx + at(fy), fy), (cx - at(fy), fy)];
        area(c, d, l, "fs", &sol, &col, 0.85, "#00000000", 0.0, t)?;
        area(c, d, l, "fo", &[(cx - nw, ny + 14.0), (cx - nw, ny), (cx - bw, by), (cx + bw, by), (cx + nw, ny), (cx + nw, ny + 14.0)], "#00000000", 0.0, "#ffffff", 2.5, t)?;
        txt(c, d, l, "fln", "flask", cx, 84.0, 20.0, TXT, "center", t)?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn buffer(c: &mut Ctx, d: &mut Doc, l: &Card, t: f64, pka: f64, conc: (f64, f64), p0: f64, p1: f64, w1: f64, added: f64) -> Result<()> {
    // left: the pH against log ratio line
    let half = 290.0;
    let lo = (pka - 2.2).max(0.0);
    let hi = (pka + 2.2).min(14.0);
    let pa = Plot { x0: 80.0, y0: 190.0, x1: 80.0 + half, y1: l.h() - 112.0, xr: (-2.0, 2.0), yr: (lo, hi) };
    let xt: Vec<(f64, String)> = (-2..=2).map(|k| (k as f64, k.to_string())).collect();
    let yt = ticks_range(lo, hi, 5.0);
    axes(c, d, l, "ba", &pa, "log ([A-] / [HA])", "pH", &xt, &yt, t)?;
    let (b0, b1) = (pa.px(-1.0, lo), pa.px(1.0, hi));
    poly(c, d, l, "rng", b0.0, b0.1, b1.0, b1.1, GREEN, 0.14, "#00000000", 0.0, t)?;
    txt(c, d, l, "rngt", "buffer range", (b0.0 + b1.0) / 2.0, pa.y0 + 22.0, 20.0, GREEN, "center", t)?;
    curve(c, d, l, "hh", &pa, &[(-2.0, so::henderson(pka, 0.01, 1.0)), (2.0, so::henderson(pka, 100.0, 1.0))], PAL[0], 5.0, false, t)?;
    let r = (conc.1 / conc.0).log10();
    let (x, y) = pa.px(r.clamp(-2.0, 2.0), p0);
    line(c, d, l, "px", &[(x, pa.y0), (x, y)], C_DIM, 1.5, true, t)?;
    line(c, d, l, "py", &[(pa.x0, y), (x, y)], C_DIM, 1.5, true, t)?;
    dot(c, d, l, "pd", x, y, 8.0, C_DOWN, t)?;
    // right: bars, buffer and water before and after
    let pb = Plot { x0: pa.x1 + 100.0, y0: 190.0, x1: l.w() - 30.0, y1: l.h() - 112.0, xr: (0.0, 4.0), yr: (0.0, 14.0) };
    let yt2: Vec<(f64, String)> = (0..=7).map(|k| (2.0 * k as f64, (2 * k).to_string())).collect();
    axes(c, d, l, "bb", &pb, "", "pH", &[], &yt2, t)?;
    let bars = [(p0, PAL[0], "buffer", "start"), (p1, PAL[0], "buffer", "after"), (7.0, PAL[2], "water", "start"), (w1, PAL[2], "water", "after")];
    let slot = (pb.x1 - pb.x0) / 4.0;
    for (k, (v, col, a, b)) in bars.iter().enumerate() {
        let cx = pb.x0 + slot * (k as f64 + 0.5);
        let top = pb.px(0.0, *v).1;
        poly(c, d, l, &format!("br{k}"), cx - slot * 0.32, pb.y0, cx + slot * 0.32, top, col, if k % 2 == 0 { 0.55 } else { 1.0 }, "#00000000", 0.0, t)?;
        txt(c, d, l, &format!("bv{k}"), &sig(*v, 3), cx, top + 18.0, 20.0, TXT, "center", t)?;
        txt(c, d, l, &format!("bn{k}"), a, cx, pb.y0 - 24.0, 20.0, TXT, "center", t)?;
        txt(c, d, l, &format!("bm{k}"), b, cx, pb.y0 - 50.0, 20.0, C_DIM, "center", t)?;
    }
    txt(c, d, l, "bbt", &format!("adding {} mol/L strong {}", sig(added.abs(), 3), if added >= 0.0 { "acid" } else { "base" }), (pb.x0 + pb.x1) / 2.0, pb.y0 - 84.0, 20.0, TXT, "center", t)?;
    math(c, d, l, "hhf", "\\mathrm{pH}=\\mathrm{p}K_a+\\log\\frac{[\\mathrm{A}^-]}{[\\mathrm{HA}]}", 28.0, 62.0, 30.0, C_DOWN, "left", t).map(|_| ())
}

fn indicators(c: &mut Ctx, d: &mut Doc, l: &Card, t: f64, inds: &[&so::Indicator], ph: Option<f64>) -> Result<()> {
    let (x0, x1) = (250.0, l.w() - 36.0);
    let ppu = (x1 - x0) / 14.0;
    let rh = ((l.h() - 230.0) / inds.len() as f64).min(76.0);
    let top = l.h() - 110.0;
    for (r, i) in inds.iter().enumerate() {
        let (y1, y0) = (top - rh * r as f64, top - rh * r as f64 - rh * 0.72);
        let ym = (y0 + y1) / 2.0;
        txt(c, d, l, &format!("nm{r}"), i.name, x0 - 14.0, ym + 11.0, 22.0, TXT, "right", t)?;
        txt(c, d, l, &format!("rg{r}"), &format!("{} - {}", sig(i.lo, 3), sig(i.hi, 3)), x0 - 14.0, ym - 14.0, 20.0, C_DIM, "right", t)?;
        poly(c, d, l, &format!("ac{r}"), x0, y0, x0 + i.lo * ppu, y1, i.acid, 1.0, "#00000000", 0.0, t)?;
        for k in 0..8 {
            let (a, b) = (i.lo + (i.hi - i.lo) * k as f64 / 8.0, i.lo + (i.hi - i.lo) * (k as f64 + 1.0) / 8.0);
            poly(c, d, l, &format!("gr{r}_{k}"), x0 + a * ppu, y0, x0 + b * ppu, y1, &ramp(&[i.acid, i.base], (k as f64 + 0.5) / 8.0), 1.0, "#00000000", 0.0, t)?;
        }
        poly(c, d, l, &format!("bs{r}"), x0 + i.hi * ppu, y0, x1, y1, i.base, 1.0, "#00000000", 0.0, t)?;
        txt(c, d, l, &format!("ca{r}"), i.acid_colour, x0 + (i.lo * ppu) / 2.0, ym, 22.0, ink(i.acid), "center", t)?;
        txt(c, d, l, &format!("cb{r}"), i.base_colour, (x0 + i.hi * ppu + x1) / 2.0, ym, 22.0, ink(i.base), "center", t)?;
    }
    let yb = top - rh * (inds.len() as f64 - 1.0) - rh * 0.72;
    for k in 0..=14 {
        if k % 2 == 0 {
            line(c, d, l, &format!("tk{k}"), &[(x0 + k as f64 * ppu, yb - 4.0), (x0 + k as f64 * ppu, yb)], AXIS, 2.0, false, t)?;
            txt(c, d, l, &format!("tl{k}"), &k.to_string(), x0 + k as f64 * ppu, yb - 24.0, 20.0, C_DIM, "center", t)?;
        }
    }
    txt(c, d, l, "xn", "pH", (x0 + x1) / 2.0, yb - 54.0, 22.0, TXT, "center", t)?;
    if let Some(p) = ph {
        let x = x0 + p * ppu;
        line(c, d, l, "mk", &[(x, yb - 4.0), (x, top + 14.0)], "#ffffff", 3.0, true, t)?;
        txt(c, d, l, "mkt", &format!("pH {}", sig(p, 3)), x.clamp(x0 + 40.0, x1 - 40.0), top + 36.0, 22.0, "#ffffff", "center", t)?;
    }
    Ok(())
}
