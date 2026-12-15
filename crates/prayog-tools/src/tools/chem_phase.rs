//! Chemistry toolset: `chem_phase`. Three modes: `diagram` (the P-T phase diagram of water or carbon dioxide with the triple and
//! critical points, the 1 atm line, the named transitions and a state point), `path` (an isobaric or isothermal path with the
//! phases crossed, optionally animated) and `heating_curve` (temperature against heat at 1 atm). The maths lives in
//! `crate::chemistry::phase`.
use super::chem_card::*;
use super::chem_molecule::{draw2, Pen};
use super::chem_plot::*;
use super::physics::{ensure_tracker, tween};
use super::physics_gauss::{fin, Card};
use crate::chemistry::phase as ph;
use crate::chemistry::phase::{Phase, Substance, ATM, T0};
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::session::Session;
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("chem_phase", "chemistry", 2, "Phase diagrams, `mode` diagram | path | heating_curve. `diagram` (default): the pressure-temperature diagram of `substance` water (default) or co2 with a log pressure axis, the solid, liquid, gas and supercritical regions, the sublimation, melting and vaporisation curves named with their transitions (melting/freezing, boiling/condensation, sublimation/deposition), the triple point (water 0.01 °C, 611.657 Pa; CO2 -56.6 °C, 5.18 bar) and critical point (water 374 °C, 22.06 MPa; CO2 31.0 °C, 73.8 bar) marked and labelled, the 1 atm line with the normal melting, boiling or sublimation temperature, and a movable state point at `t_c` (°C) and `p_bar` (bar; default 25 °C and 1.013 bar) with its phase. Water's solid-liquid curve has a negative slope (ice melts under pressure); CO2's is positive and its triple point lies above 1 atm, so it sublimes. The melting curve of water is drawn with its slope exaggerated about 10 times so that the lean is visible (`true_scale: true` draws it as it is). `path`: the diagram with an `isobaric` (heat at `p_bar` from `from` to `to` °C; default 1 atm, water -30 to 130 °C) or `isothermal` (compress at `t_c` from `from` to `to` bar) path, the phases crossed in order with the temperature or pressure of each named transition; `animate: true` moves the state point along the path. `heating_curve`: temperature against heat added to 1 g at 1 atm from `from` to `to` °C (water -30 to 130: warming ice, melting plateau 334 J/g, warming water, boiling plateau 2260 J/g, steam; CO2 -100 to 0: it sublimes at -78.5 °C with no liquid), with the specific heats and latent heats. 2.5D card look and `style: \"flat\"`. Returns the triple and critical points (values and world positions), the plot axes, the state or path phases and the transitions as `data`.", PhaseArgs, r#"{"id":"phase","mode":"diagram","substance":"water","t_c":25,"p_bar":1.013}"#, chem_phase)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PhaseArgs {
    /// Id prefix (default `phase`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `diagram` (default), `path` or `heating_curve`.
    pub mode: Option<String>,
    /// `water` (default) or `co2`.
    pub substance: Option<String>,
    /// diagram: state point temperature in °C (default 25). path isothermal: the fixed temperature.
    pub t_c: Option<f64>,
    /// diagram: state point pressure in bar (default 1.01325). path isobaric: the fixed pressure.
    pub p_bar: Option<f64>,
    /// path: `isobaric` (default) or `isothermal`.
    pub path: Option<String>,
    /// path and heating_curve: start value (°C for isobaric and heating_curve, bar for isothermal).
    pub from: Option<f64>,
    /// path and heating_curve: end value.
    pub to: Option<f64>,
    /// path: move the state point along the path (default false).
    pub animate: Option<bool>,
    /// diagram and path: draw the melting curve at its true slope instead of exaggerated (default false).
    pub true_scale: Option<bool>,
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

const MINUS: &str = "\u{2212}";

fn tc(t_k: f64) -> f64 {
    t_k - T0
}

fn fmt_t(v: f64, dp: usize) -> String {
    let s = num(v, dp);
    if let Some(r) = s.strip_prefix('-') {
        format!("{MINUS}{r}")
    } else {
        s
    }
}

fn fmt_p(pa: f64) -> String {
    if pa < 1e4 {
        format!("{} Pa", num(pa, 3))
    } else if pa < 1e6 {
        format!("{} bar", num(pa / 1e5, 2))
    } else if pa < 1e7 {
        format!("{} bar", num(pa / 1e5, 1))
    } else {
        format!("{} MPa", num(pa / 1e6, 2))
    }
}

/// The triple and critical points as the values shown in the labels (spec values).
fn point_text(sub: &Substance) -> (String, String) {
    if sub.key == "water" {
        ("0.01 °C, 611.657 Pa".into(), "374 °C, 22.06 MPa".into())
    } else {
        (format!("{MINUS}56.6 °C, 5.18 bar"), "31.0 °C, 73.8 bar".into())
    }
}

/// World coordinates of a card pixel.
fn world(cd: &Card, x: f64, y: f64) -> (f64, f64) {
    (cd.r[0] + x / cd.sx, cd.r[1] + y / cd.sy)
}

struct Dia {
    pl: Plot,
    /// Rectangles (card px) of the point labels, kept clear by the state chip.
    avoid: Vec<[f64; 4]>,
}

impl Dia {
    fn px(&self, t_c: f64, p_pa: f64) -> (f64, f64) {
        self.pl.px(t_c, p_pa.log10())
    }
}

/// Which way the melting curve leans in the drawing.
fn melt_curve(sub: &Substance, exag: f64, pl: &Plot) -> Vec<(f64, f64)> {
    let (tt, pt) = sub.triple;
    let slope = sub.melt_slope / exag;
    let lp_max = pl.yr.1;
    let t_lo = pl.xr.0 + T0;
    let t_end = (tt + (10f64.powf(lp_max) - pt) / slope).clamp(t_lo, pl.xr.1 + T0);
    (0..=60)
        .map(|i| {
            let t = tt + (t_end - tt) * i as f64 / 60.0;
            (tc(t), (pt + (t - tt) * slope).max(pt).log10())
        })
        .collect()
}

fn sub_curve(sub: &Substance, pl: &Plot) -> Vec<(f64, f64)> {
    let tt = sub.triple.0;
    // from where the curve leaves the window at the bottom up to the triple point
    let (mut lo, mut hi) = (60.0f64, tt);
    for _ in 0..60 {
        let m = 0.5 * (lo + hi);
        if sub.p_sub(m).log10() < pl.yr.0 {
            lo = m;
        } else {
            hi = m;
        }
    }
    let t_start = hi.max(pl.xr.0 + T0);
    (0..=60)
        .map(|i| {
            let t = t_start + (tt - t_start) * i as f64 / 60.0;
            (tc(t), sub.p_sub(t).log10())
        })
        .collect()
}

fn vap_curve(sub: &Substance) -> Vec<(f64, f64)> {
    let (tt, tcr) = (sub.triple.0, sub.critical.0);
    (0..=80)
        .map(|i| {
            let t = tt + (tcr - tt) * i as f64 / 80.0;
            (tc(t), sub.p_vap(t).log10())
        })
        .collect()
}

/// Draws the whole diagram into the card; returns the Dia (for the path and the state point).
fn draw_diagram(p: &mut Pen, sub: &Substance, exag: f64, rec: &mut Value) -> Result<Dia> {
    let (w, h) = (p.cd.w(), p.cd.h());
    let pl = Plot { x0: 112.0, y0: 100.0, x1: w - 36.0, y1: h - 86.0, xr: sub.t_win, yr: sub.lp_win };
    let mut dia = Dia { pl, avoid: vec![] };
    let t = p.t;
    // axes: ticks at nice temperatures, decades of pressure
    let xt = ticks_range(pl.xr.0, pl.xr.1, 7.0);
    let unit = |lp: i32| -> String {
        match lp {
            0 => "1 Pa".into(),
            1 => "10 Pa".into(),
            2 => "100 Pa".into(),
            3 => "1 kPa".into(),
            4 => "10 kPa".into(),
            5 => "100 kPa".into(),
            6 => "1 MPa".into(),
            7 => "10 MPa".into(),
            _ => "100 MPa".into(),
        }
    };
    let yt: Vec<(f64, String)> = (pl.yr.0 as i32..=pl.yr.1 as i32).map(|k| (k as f64, unit(k))).collect();
    axes(&mut *p.c, &mut *p.d, &p.cd, "ax", &pl, "temperature (°C)", "pressure (log scale)", &xt, &yt, t)?;
    let (cv, cs, cm) = (vap_curve(sub), sub_curve(sub, &pl), melt_curve(sub, exag, &pl));
    let m = |v: &[(f64, f64)]| -> Vec<(f64, f64)> { v.iter().map(|q| pl.px(q.0, q.1)).collect() };
    let (lo, hi) = (pl.xr.0, pl.xr.1);
    let (lp0, lp1) = pl.yr;
    let tail = cm[cm.len() - 1];
    // regions
    let mut solid: Vec<(f64, f64)> = vec![(lo, cs[0].1)];
    solid.extend(cs.iter().cloned());
    solid.extend(cm.iter().cloned());
    if tail.0 > lo + 1e-6 {
        solid.push((lo, lp1));
    }
    let mut liquid: Vec<(f64, f64)> = cv.clone();
    let tcr = tc(sub.critical.0);
    liquid.push((tcr, lp1));
    liquid.push(if tail.0 > lo + 1e-6 { (tail.0, lp1) } else { (lo, lp1) });
    liquid.extend(cm.iter().rev().cloned());
    let mut gas: Vec<(f64, f64)> = vec![(lo, lp0), (hi, lp0), (hi, sub.critical.1.log10()), (tcr, sub.critical.1.log10())];
    gas.extend(cv.iter().rev().cloned());
    gas.extend(cs.iter().rev().cloned());
    gas.push((lo, cs[0].1));
    let sup = vec![(tcr, sub.critical.1.log10()), (hi, sub.critical.1.log10()), (hi, lp1), (tcr, lp1)];
    for (n, pts, col) in [("rs", &solid, "#4dd0e1"), ("rl", &liquid, "#4d7cff"), ("rg", &gas, "#ffd166"), ("rc", &sup, "#c77dff")] {
        let q = m(pts);
        p.poly(&q, col, 0.20, "#00000000", 0.0)?;
        let _ = n;
    }
    // curves
    for (pts, col) in [(&cs, "#4dd0e1"), (&cm, "#4d9bff"), (&cv, "#ef5350")] {
        p.line(&m(pts), col, 4.0)?;
    }
    // region names
    let (lab_s, lab_l, lab_g, lab_c) = if sub.key == "water" { ((-40.0, 6.2), (190.0, 6.0), (300.0, 3.0), (468.0, 7.6)) } else { ((-85.0, 6.9), (-12.0, 7.4), (10.0, 4.5), (60.0, 7.5)) };
    for (nm, (a, b), col) in [("solid", lab_s, "#4dd0e1"), ("liquid", lab_l, "#6f9bff"), ("gas", lab_g, "#ffd166")] {
        let q = pl.px(a, b);
        p.txt(nm, q.0, q.1, 24.0, col, "center")?;
    }
    let q = pl.px(lab_c.0, lab_c.1);
    dia.avoid.push([q.0 - 90.0, q.1 - 34.0, q.0 + 90.0, q.1 + 34.0]);
    p.txt("supercritical", q.0, q.1 + 12.0, 22.0, "#c77dff", "center")?;
    p.txt("fluid", q.0, q.1 - 14.0, 22.0, "#c77dff", "center")?;
    // named transitions
    let (tm, ts, tv) = if sub.key == "water" { ((5.0, 6.6), (-35.0, 1.2), (225.0, 5.5)) } else { ((-38.0, 7.85), (-108.0, 3.35), (-5.0, 5.7)) };
    let (a, b) = (pl.px(tm.0, tm.1), pl.px(ts.0, ts.1));
    let c = pl.px(tv.0, tv.1);
    for (pt_, txt) in [(a, "melting / freezing"), (b, "sublimation / deposition"), (c, "boiling / condensation")] {
        dia.avoid.push([pt_.0 - 4.0, pt_.1 - 16.0, pt_.0 + tw(txt, 20.0) + 4.0, pt_.1 + 16.0]);
    }
    p.txt("melting / freezing", a.0, a.1, 20.0, "#9fc3ff", "left")?;
    p.txt("sublimation / deposition", b.0, b.1, 20.0, "#7fe0ec", "left")?;
    p.txt("boiling / condensation", c.0, c.1, 20.0, "#ff8a80", "left")?;
    // 1 atm line
    let ya = dia.px(0.0, ATM).1;
    {
        let n = p.nm("l");
        let t_ = p.t;
        line(&mut *p.c, &mut *p.d, &p.cd, &n, &[(pl.x0, ya), (pl.x1, ya)], "#e8eaed", 2.0, true, t_)?;
    }
    p.txt("1 atm", pl.x1 - 4.0, ya + 18.0, 20.0, "#e8eaed", "right")?;
    let mut atm = vec![];
    if sub.key == "water" {
        let tm_ = tc(sub.t_melt(ATM, exag));
        let tb = tc(sub.t_boil(ATM).unwrap());
        for (k, (tt_, lab)) in [(tm_, "melts 0 °C".to_string()), (tb, format!("boils {} °C", num(tb, 0)))].into_iter().enumerate() {
            let q = dia.px(tt_, ATM);
            p.circle(q.0, q.1, 7.0, "#ffffff", 1.0, "#0b1224", 2.0)?;
            let wl = tw(&lab, 20.0);
            if k == 0 {
                p.txt(&lab, q.0 - 12.0, q.1 - 22.0, 20.0, "#ffffff", "right")?;
                dia.avoid.push([q.0 - 14.0 - wl, q.1 - 40.0, q.0 - 8.0, q.1 - 4.0]);
            } else {
                p.txt(&lab, q.0 + 12.0, q.1 - 22.0, 20.0, "#ffffff", "left")?;
                dia.avoid.push([q.0 + 8.0, q.1 - 40.0, q.0 + 16.0 + wl, q.1 - 4.0]);
            }
        }
        atm.push(json!({"transition": "melting", "t_c": (tm_ * 10.0).round() / 10.0}));
        atm.push(json!({"transition": "boiling", "t_c": (tb * 10.0).round() / 10.0}));
    } else {
        let ts_ = tc(sub.t_boil(ATM).unwrap());
        let q = dia.px(ts_, ATM);
        p.circle(q.0, q.1, 7.0, "#ffffff", 1.0, "#0b1224", 2.0)?;
        let lab = format!("sublimes {} °C", fmt_t(ts_, 1));
        p.txt(&lab, q.0 + 12.0, q.1 - 22.0, 20.0, "#ffffff", "left")?;
        dia.avoid.push([q.0 + 8.0, q.1 - 40.0, q.0 + 16.0 + tw(&lab, 20.0), q.1 - 4.0]);
        atm.push(json!({"transition": "sublimation", "t_c": (ts_ * 10.0).round() / 10.0}));
    }
    // triple and critical points
    let (txt_t, txt_c) = point_text(sub);
    let (tt, pt) = (tc(sub.triple.0), sub.triple.1);
    let (tcr, pcr) = (tc(sub.critical.0), sub.critical.1);
    let (qt, qc) = (dia.px(tt, pt), dia.px(tcr, pcr));
    for (nm, q, col) in [("triple_pt", qt, "#ffffff"), ("critical_pt", qc, "#ffffff")] {
        let t_ = p.t;
        dot(&mut *p.c, &mut *p.d, &p.cd, nm, q.0, q.1, 8.0, col, t_)?;
    }
    let wtp = tw(&txt_t, 20.0) + 14.0;
    let wcp = tw(&txt_c, 20.0) + 14.0;
    dia.avoid.push([qt.0 + 8.0, qt.1 - 62.0, qt.0 + 22.0 + wtp, qt.1 - 0.0]);
    dia.avoid.push([qc.0 - 24.0 - wcp, qc.1 - 32.0, qc.0 + 6.0, qc.1 + 38.0]);
    for (x, y, wd) in [(lab_s, 0.0, 70.0), (lab_l, 0.0, 90.0), (lab_g, 0.0, 70.0)].map(|(l_, _, wd)| { let q = pl.px(l_.0, l_.1); (q.0, q.1, wd) }) {
        dia.avoid.push([x - wd / 2.0, y - 16.0, x + wd / 2.0, y + 16.0]);
    }
    p.chip("triple point", qt.0 + 14.0 + tw("triple point", 20.0) / 2.0 + 7.0, qt.1 - 14.0, 20.0, "#ffffff")?;
    p.chip(&txt_t, qt.0 + 14.0 + tw(&txt_t, 20.0) / 2.0 + 7.0, qt.1 - 44.0, 20.0, "#ffffff")?;
    p.chip("critical point", qc.0 - 16.0 - tw("critical point", 20.0) / 2.0 - 7.0, qc.1 + 18.0, 20.0, "#ffffff")?;
    p.chip(&txt_c, qc.0 - 16.0 - tw(&txt_c, 20.0) / 2.0 - 7.0, qc.1 - 12.0, 20.0, "#ffffff")?;
    let (wt, wc) = (world(&p.cd, qt.0, qt.1), world(&p.cd, qc.0, qc.1));
    let (w0, w1) = (world(&p.cd, pl.x0, pl.y0), world(&p.cd, pl.x1, pl.y1));
    rec["triple_point"] = json!({"t_c": (tt * 100.0).round() / 100.0, "t_k": sub.triple.0, "p_pa": pt, "x": wt.0, "y": wt.1});
    rec["critical_point"] = json!({"t_c": (tcr * 100.0).round() / 100.0, "t_k": sub.critical.0, "p_pa": pcr, "x": wc.0, "y": wc.1});
    rec["plot"] = json!({"x0": w0.0, "y0": w0.1, "x1": w1.0, "y1": w1.1, "t_min_c": pl.xr.0, "t_max_c": pl.xr.1, "log_p_min": pl.yr.0, "log_p_max": pl.yr.1});
    rec["at_1_atm"] = json!(atm);
    Ok(dia)
}

fn state_phase(sub: &Substance, t_c: f64, p_pa: f64, exag: f64) -> Phase {
    sub.phase(t_c + T0, p_pa, exag)
}

#[allow(clippy::needless_late_init)]
fn chem_phase(s: &mut Session, a: PhaseArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "phase".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let hold = fin(a.hold.unwrap_or(5.0), "hold")?;
    if hold <= 0.0 {
        return Err(ToolError("hold must be positive".into()));
    }
    let mode = a.mode.clone().unwrap_or_else(|| "diagram".into()).to_lowercase().replace('-', "_");
    if !["diagram", "path", "heating_curve"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (`diagram`, `path` or `heating_curve`)")));
    }
    let sn = a.substance.clone().unwrap_or_else(|| "water".into());
    let sub = *ph::substance(&sn).ok_or_else(|| ToolError(format!("unknown substance `{sn}` (`water` or `co2`)")))?;
    let only = |given: bool, name: &str, ms: &[&str]| -> Result<()> {
        if given && !ms.contains(&mode.as_str()) {
            return Err(ToolError(format!("{name} is for mode {} only", ms.iter().map(|m| format!("`{m}`")).collect::<Vec<_>>().join(" or "))));
        }
        Ok(())
    };
    only(a.path.is_some() || a.animate.is_some(), "path and animate", &["path"])?;
    only(a.from.is_some() || a.to.is_some(), "from and to", &["path", "heating_curve"])?;
    only(a.true_scale.is_some(), "true_scale", &["diagram", "path"])?;
    only(a.p_bar.is_some(), "p_bar", &["diagram", "path"])?;
    only(a.t_c.is_some(), "t_c", &["diagram", "path"])?;
    for (v, what) in [(a.t_c, "t_c"), (a.p_bar, "p_bar"), (a.from, "from"), (a.to, "to")] {
        if let Some(x) = v {
            fin(x, what)?;
        }
    }
    if a.p_bar.is_some_and(|x| x <= 0.0) {
        return Err(ToolError("p_bar must be positive".into()));
    }
    let exag = if a.true_scale.unwrap_or(false) { 1.0 } else { sub.exag };
    let cm = Common { wid: &wid, hold, rect: a.rect, size: a.size, style: &a.style, start: a.start };
    let fade = a.fade_out.unwrap_or(false);
    let mut data = json!({"mode": mode, "substance": sub.key, "melting_curve_exaggeration": exag});
    data["melting_slope_pa_per_k"] = json!(sub.melt_slope);
    data["melting_slope_sign"] = json!(sub.melt_slope.signum() as i32);
    let (tt_txt, tcr_txt) = point_text(&sub);
    let created;
    let summary;
    let mut rec = json!({});
    match mode.as_str() {
        "diagram" => {
            let t_state = a.t_c.unwrap_or(25.0);
            let p_state = a.p_bar.unwrap_or(1.01325) * 1e5;
            let phase = state_phase(&sub, t_state, p_state, exag);
            // the phases met going up in temperature at 1 atm
            let (seq, cr) = ph::walk(&sub, exag, &|u| (sub.t_win.0 + T0 + u * (sub.t_win.1 - sub.t_win.0), ATM), &|u| tc(sub.t_win.0 + T0 + u * (sub.t_win.1 - sub.t_win.0) + 0.0) - 0.0);
            let _ = cr;
            data["phases_at_1_atm"] = json!(seq.iter().map(|x| x.name()).collect::<Vec<_>>());
            data["sublimes_at_1_atm"] = json!(seq.len() == 2 && seq[0] == Phase::Solid && seq[1] == Phase::Gas);
            data["state"] = json!({"t_c": t_state, "p_bar": p_state / 1e5, "p_pa": p_state, "phase": phase.name()});
            data["transitions"] = json!(["melting", "freezing", "boiling", "condensation", "sublimation", "deposition"]);
            let (tx, cx) = (tt_txt.clone(), tcr_txt.clone());
            let lines: Vec<(String, &str)> = vec![
                (sub.tex.to_string(), TXT),
                (format!("triple point {tx}"), C_UP),
                (format!("critical point {cx}"), C_DOWN),
                (if sub.melt_slope < 0.0 { "solid-liquid slope negative: ice melts under pressure".to_string() } else { "solid-liquid slope positive".to_string() }, if sub.melt_slope < 0.0 { RED } else { GREEN }),
                (if sub.triple.1 > ATM { "triple point above 1 atm: it sublimes at 1 atm".to_string() } else { "triple point below 1 atm: it melts and boils at 1 atm".to_string() }, GREEN),
                (format!("state: {} °C, {}: {}", fmt_t(t_state, 1), fmt_p(p_state), phase.name()), "#ffffff"),
            ];
            created = draw2(s, 0.30, &cm, &id, &wid, &format!("\\text{{Phase diagram: }}{}", sub.tex), &lines, fade, &mut data, |c, d, l, t, look| {
                let mut p = Pen { c, d, cd: *l, t, k: 0, look };
                let dia = draw_diagram(&mut p, &sub, exag, &mut rec)?;
                let q = dia.px(t_state, p_state);
                if q.0 >= dia.pl.x0 && q.0 <= dia.pl.x1 && q.1 >= dia.pl.y0 && q.1 <= dia.pl.y1 {
                    let t_ = p.t;
                    dot(&mut *p.c, &mut *p.d, &p.cd, "state_pt", q.0, q.1, 10.0, "#ff7eb6", t_)?;
                    let txt_ = format!("state: {}", phase.name());
                    let wd = tw(&txt_, 20.0) + 14.0;
                    let mut cands: Vec<(f64, f64)> = vec![];
                    for dy in [26.0, -26.0, 56.0, -56.0, 86.0, -86.0] {
                        cands.push((18.0 + wd / 2.0, dy));
                        cands.push((-18.0 - wd / 2.0, dy));
                        cands.push((0.0, dy * 1.4));
                    }
                    let ok = |dx: f64, dy: f64| {
                        let r = [q.0 + dx - wd / 2.0, q.1 + dy - 18.0, q.0 + dx + wd / 2.0, q.1 + dy + 18.0];
                        r[0] >= dia.pl.x0 && r[2] <= dia.pl.x1 && r[1] >= dia.pl.y0 && r[3] <= dia.pl.y1 && dia.avoid.iter().all(|a| r[2] < a[0] || r[0] > a[2] || r[3] < a[1] || r[1] > a[3])
                    };
                    let (dx, dy) = cands.iter().cloned().find(|c| ok(c.0, c.1)).unwrap_or(cands[0]);
                    p.chip(&txt_, q.0 + dx, q.1 + dy, 20.0, "#ff7eb6")?;
                    let w_ = world(&p.cd, q.0, q.1);
                    rec["state_point"] = json!({"x": w_.0, "y": w_.1});
                }
                Ok(())
            })?;
            summary = format!("Phase diagram `{id}`: {} at {} °C and {} is {}", sub.name, fmt_t(t_state, 1), fmt_p(p_state), phase.name());
        }
        "path" => {
            let kind = a.path.clone().unwrap_or_else(|| "isobaric".into()).to_lowercase();
            if !["isobaric", "isothermal"].contains(&kind.as_str()) {
                return Err(ToolError(format!("unknown path `{kind}` (`isobaric` or `isothermal`)")));
            }
            let iso_p = kind == "isobaric";
            if iso_p && a.t_c.is_some() {
                return Err(ToolError("t_c is for the isothermal path: an isobaric path runs from `from` to `to` in °C".into()));
            }
            if !iso_p && a.p_bar.is_some() {
                return Err(ToolError("p_bar is for the isobaric path: an isothermal path runs from `from` to `to` in bar".into()));
            }
            let water = sub.key == "water";
            let (from, to) = if iso_p {
                (a.from.unwrap_or(if water { -30.0 } else { -100.0 }), a.to.unwrap_or(if water { 130.0 } else { 20.0 }))
            } else {
                (a.from.unwrap_or(if water { 0.001 } else { 1.0 }), a.to.unwrap_or(if water { 1000.0 } else { 300.0 }))
            };
            if (from - to).abs() < 1e-12 {
                return Err(ToolError("from and to must differ".into()));
            }
            if !iso_p && (from <= 0.0 || to <= 0.0) {
                return Err(ToolError("an isothermal path runs between positive pressures in bar".into()));
            }
            let p_fix = a.p_bar.unwrap_or(1.01325) * 1e5;
            let t_fix = a.t_c.unwrap_or(25.0);
            let pos = move |u: f64| -> (f64, f64) {
                if iso_p {
                    (from + (to - from) * u + T0, p_fix)
                } else {
                    (t_fix + T0, 10f64.powf((from.log10() + (to.log10() - from.log10()) * u) + 5.0))
                }
            };
            let at = move |u: f64| -> f64 { if iso_p { from + (to - from) * u } else { 10f64.powf(from.log10() + (to.log10() - from.log10()) * u) } };
            let (seq, cr) = ph::walk(&sub, exag, &pos, &at);
            data["path"] = json!({"kind": kind, "from": from, "to": to, "pressure_bar": if iso_p { json!(p_fix / 1e5) } else { Value::Null }, "temperature_c": if iso_p { Value::Null } else { json!(t_fix) }});
            data["phases"] = json!(seq.iter().map(|x| x.name()).collect::<Vec<_>>());
            data["transitions"] = json!(cr.iter().map(|c| json!({"name": c.name, "from": c.from.name(), "to": c.to.name(), if iso_p { "t_c" } else { "p_bar" }: (c.at * 100.0).round() / 100.0})).collect::<Vec<_>>());
            data["sublimes"] = json!(cr.iter().any(|c| c.name == "sublimation"));
            let anim = a.animate.unwrap_or(false);
            data["animate"] = json!(anim);
            let mut lines: Vec<(String, &str)> = vec![(sub.tex.to_string(), TXT)];
            lines.push((if iso_p { format!("isobaric at {}: {} to {} °C", fmt_p(p_fix), fmt_t(from, 0), fmt_t(to, 0)) } else { format!("isothermal at {} °C: {} to {} bar", fmt_t(t_fix, 1), num(from, 3), num(to, 3)) }, C_UP));
            lines.push((format!("phases: {}", seq.iter().map(|x| x.name()).collect::<Vec<_>>().join(" > ")), C_DOWN));
            for c in &cr {
                lines.push((format!("{}: {} at {}", c.name, c.from.name(), if iso_p { format!("{} °C", fmt_t(c.at, 1)) } else { format!("{} bar", num(c.at, 2)) }), GREEN));
            }
            if cr.is_empty() {
                lines.push(("no phase change on this path".into(), C_DIM));
            }
            let dur = 0.8 + hold;
            let tr = format!("{id}_path");
            created = draw2(s, 0.30, &cm, &id, &wid, &format!("\\text{{Path on the phase diagram: }}{}", sub.tex), &lines, fade, &mut data, |c, d, l, t, look| {
                if anim {
                    ensure_tracker(d, &tr, 0.0)?;
                    tween(d, &tr, 0.0, 1.0, t, dur)?;
                }
                let mut p = Pen { c, d, cd: *l, t, k: 0, look };
                let dia = draw_diagram(&mut p, &sub, exag, &mut rec)?;
                let to_px = |u: f64| -> (f64, f64) {
                    let (tk, pa) = pos(u);
                    dia.px(tc(tk), pa)
                };
                let (a0, a1) = (to_px(0.0), to_px(1.0));
                p.line(&[a0, a1], "#ff7eb6", 4.0)?;
                p.arrow(to_px(0.92), a1, "#ff7eb6")?;
                p.circle(a0.0, a0.1, 8.0, "#0b1224", 1.0, "#ff7eb6", 3.0)?;
                for cx in &cr {
                    // the crossing as a mark on the path
                    let u = if iso_p { (cx.at - from) / (to - from) } else { (cx.at.log10() - from.log10()) / (to.log10() - from.log10()) };
                    let q = to_px(u);
                    p.circle(q.0, q.1, 6.0, "#ffffff", 1.0, "#0b1224", 2.0)?;
                }
                if anim {
                    let (w0, w1) = (world(&p.cd, a0.0, a0.1), world(&p.cd, a1.0, a1.1));
                    let (ex, ey) = (format!("{}+({})*{tr}", n_(w0.0), n_(w1.0 - w0.0)), format!("{}+({})*{tr}", n_(w0.1), n_(w1.1 - w0.1)));
                    let nme = p.nm("m");
                    let idn = format!("{}_{nme}", p.c.id);
                    let v = json!({"id": idn, "label": "marker dot", "type": "point", "on": p.c.wid, "x": ex, "y": ey, "radius": 11, "color": "#ffd166"});
                    let t_ = p.t;
                    p.c.add(p.d, v, false, t_)?;
                }
                Ok(())
            })?;
            summary = format!("Path `{id}`: {} through {}", sub.name, seq.iter().map(|x| x.name()).collect::<Vec<_>>().join(" > "));
        }
        _ => {
            let water = sub.key == "water";
            let (from, to) = (a.from.unwrap_or(if water { -30.0 } else { -100.0 }), a.to.unwrap_or(if water { 130.0 } else { 0.0 }));
            if to <= from {
                return Err(ToolError("to must be above from".into()));
            }
            if water && (to <= 0.0 || from >= 100.0) && false {
                return Err(ToolError("".into()));
            }
            let seg = ph::heating(&sub, from, to);
            let q_tot = seg.last().map(|x| x.2).unwrap_or(1.0);
            data["segments"] = json!(seg.iter().map(|x| json!({"label": x.0, "heat_start_kj": x.1, "heat_end_kj": x.2, "t_start_c": x.3, "t_end_c": x.4})).collect::<Vec<_>>());
            data["total_heat_kj_per_g"] = json!(q_tot);
            data["mass_g"] = json!(1);
            data["liquid_phase_present"] = json!(seg.iter().any(|x| x.0 == "liquid"));
            data["specific_heat_j_g_k"] = json!({"solid": sub.c[0], "liquid": sub.c[1], "gas": sub.c[2]});
            data["latent_heat_j_g"] = json!({"fusion": sub.l_fus, "vaporisation": sub.l_vap, "sublimation": sub.l_sub});
            let mut lines: Vec<(String, &str)> = vec![(sub.tex.to_string(), TXT), ("1 g at 1 atm; plateaus are phase changes".into(), C_DIM)];
            for x in &seg {
                let heat = (x.2 - x.1) * 1000.0;
                lines.push((format!("{}: {} J{}", x.0, num(heat, 0), if x.3 == x.4 { format!(" at {} °C", fmt_t(x.3, 1)) } else { format!(" ({} to {} °C)", fmt_t(x.3, 0), fmt_t(x.4, 0)) }), match x.0.as_str() { "melting" | "boiling" | "sublimation" => RED, _ => C_UP }));
            }
            created = draw2(s, 0.30, &cm, &id, &wid, &format!("\\text{{Heating curve: }}{}", sub.tex), &lines, fade, &mut data, |c, d, l, t, look| {
                let mut p = Pen { c, d, cd: *l, t, k: 0, look };
                let (w, h) = (l.w(), l.h());
                let pl = Plot { x0: 100.0, y0: 100.0, x1: w - 40.0, y1: h - 90.0, xr: (0.0, q_tot * 1.04), yr: (from - 10.0, to + 15.0) };
                let xt = ticks_range(0.0, q_tot * 1.04, 6.0);
                draw_axes_(&mut p, &pl, "heat added (kJ per g)", "temperature (°C)", &xt, &ticks_range(from - 10.0, to + 15.0, 6.0))?;
                for x in &seg {
                    let (a0, a1) = (pl.px(x.1, x.3), pl.px(x.2, x.4));
                    let col = match x.0.as_str() {
                        "solid" => "#4dd0e1",
                        "liquid" => "#4d7cff",
                        "gas" => "#ffd166",
                        _ => "#ef5350",
                    };
                    p.line(&[a0, a1], col, 5.0)?;
                    let mid = ((a0.0 + a1.0) / 2.0, (a0.1 + a1.1) / 2.0);
                    if x.3 == x.4 {
                        p.txt(&format!("{} {} °C", x.0, fmt_t(x.3, 1)), a1.0 + 14.0, mid.1 + 24.0, 20.0, col, "left")?;
                    } else if x.0 == "gas" {
                        p.txt(&if water { "steam".to_string() } else { x.0.clone() }, mid.0 - 16.0, mid.1, 20.0, col, "right")?;
                    } else {
                        p.txt(&x.0, mid.0 + 18.0, mid.1 - 22.0, 20.0, col, "left")?;
                    }
                }
                Ok(())
            })?;
            summary = format!("Heating curve `{id}`: {} from {} to {} °C needs {} kJ per g", sub.name, fmt_t(from, 0), fmt_t(to, 0), num(q_tot, 1));
        }
    }
    if let Value::Object(m) = rec {
        for (k, v) in m {
            data[k] = v;
        }
    }
    let _ = (tt_txt, tcr_txt);
    Ok(Outcome::new(summary).created(created).data(data))
}

fn n_(v: f64) -> String {
    super::build::n(v)
}

#[allow(clippy::too_many_arguments)]
fn draw_axes_(p: &mut Pen, pl: &Plot, xlab: &str, ylab: &str, xt: &[(f64, String)], yt: &[(f64, String)]) -> Result<()> {
    let t = p.t;
    axes(&mut *p.c, &mut *p.d, &p.cd, "ax", pl, xlab, ylab, xt, yt, t)
}
