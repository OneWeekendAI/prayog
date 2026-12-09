//! Physics toolset: `phys_semiconductor`. Four modes, `pn` | `diode_iv` | `rectifier` | `gates`. Two cards: the picture of the
//! mode (the junction, the I-V curve, the waveforms, the gate symbols with truth tables) and a second card with a supporting
//! figure (the potential barrier, the reverse region, the circuit, the logic waveforms) above the readouts.
//! The maths lives in `crate::physics::semiconductor`.
use super::build::n;
use super::physics::*;
use super::physics_gauss::{fin, Card, Ctx};
use super::physics_lc::{dashed, dot, seg, si, sig3, P};
use super::physics_look::{auto_look, hide_world_scale, is_25d, put_plate_rect, CARD_TITLE_DROP};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::semiconductor as sc;
use crate::registry::ToolDef;
use crate::session::Session;
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use std::f64::consts::PI;

const C_P: &str = "#ef5350";
const C_N: &str = "#4dd0e1";
const C_MOVE: &str = "#ffd166";
const C_RUN: &str = "#ba68c8";
const C_GREEN: &str = "#66bb6a";
const C_WIRE: &str = "#9fb0c8";
const C_LIGHT: &str = "#e8eaed";
const GATES: [&str; 6] = ["and", "or", "not", "nand", "nor", "xor"];

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_semiconductor", "physics", 2, "Semiconductors and logic, `mode` pn | diode_iv | rectifier | gates. `pn` (default): a p-n junction (equal doping 1e16 per cm3 each side) with holes (red) on the p side, electrons (cyan) on the n side, the depletion region of ionised acceptors and donors whose width W = sqrt(2 eps (V0 - V)/q (1/Na + 1/Nd)) shrinks with forward `bias` (V, default 0; positive = forward) and grows with reverse bias, the built-in field arrow and the battery, and the potential barrier V0 - V against position; `material` si (default) or ge. `diode_iv`: I = Is (e^(V/(n VT)) - 1) with VT = kT/q (`temperature` K, default 300; `ideality` n, default 1) for Si (Is 1e-14 A, knee 0.7 V at 10 mA) or Ge (Is 1e-7 A, knee 0.3 V), a marker at `voltage` (V, default the knee), the reverse saturation current -Is zoomed in a second card, and an optional Zener `breakdown` voltage (V, positive). `rectifier`: a sine input of `vpeak` (V, default 5) and `frequency` (Hz, default 50) through `kind` half (default; one diode) or full (a bridge, two diodes in the path) with `drop` volts lost per diode (default 0.7); input and output waveforms over three input periods and the circuit. `gates`: the `gate` and (default) | or | not | nand | nor | xor | all, standard symbols with the truth table, and the input waveforms A and B over eight time slots with the output waveform (all: the six symbols with their tables and every output). Static layout, revealed over 0.8 s and held `hold` seconds (default 5); 2.5D card look by default, `style: \"flat\"` opts out. Refuses an unknown mode, material, kind or gate, a bias at or above the built-in potential or below -10 V, a voltage out of the plotted range and an option used in a mode that does not take it. Returns the mode and per mode: material, vt_v, vbi_v, bias_v, w_um, e_max_kv_per_cm (pn); is_a, vt_v, i_a, knee_v (diode_iv); kind, period_ms, output_period_ms, out_peak_v, vdc_v (rectifier); gate, truth_table (gates).", SemiArgs, r#"{"id":"semi","mode":"pn","bias":0.4}"#, phys_semiconductor)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SemiArgs {
    /// Id prefix (default `semi`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `pn` (default), `diode_iv`, `rectifier` or `gates`.
    pub mode: Option<String>,
    /// `si` (default) or `ge` (pn and diode_iv).
    pub material: Option<String>,
    /// Bias across the junction in volts, forward positive, -10 up to below the built-in potential (pn only; default 0).
    pub bias: Option<f64>,
    /// Marked voltage on the I-V curve (diode_iv only; default the knee).
    pub voltage: Option<f64>,
    /// Temperature in kelvin (diode_iv only; default 300).
    pub temperature: Option<f64>,
    /// Ideality factor n, 1 to 2 (diode_iv only; default 1).
    pub ideality: Option<f64>,
    /// Zener breakdown voltage, positive (diode_iv only; default none).
    pub breakdown: Option<f64>,
    /// `half` (default) or `full` (rectifier only).
    pub kind: Option<String>,
    /// Peak input voltage in volts (rectifier only; default 5).
    pub vpeak: Option<f64>,
    /// Input frequency in Hz (rectifier only; default 50).
    pub frequency: Option<f64>,
    /// Voltage drop per conducting diode in volts (rectifier only; default 0.7).
    pub drop: Option<f64>,
    /// `and` (default), `or`, `not`, `nand`, `nor`, `xor` or `all` (gates only).
    pub gate: Option<String>,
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

type Dc = crate::session::Doc;

/// A graph box in card px with value ranges.
pub(super) struct Gr {
    pub(super) x0: f64,
    pub(super) x1: f64,
    pub(super) y0: f64,
    pub(super) y1: f64,
    pub(super) a: f64,
    pub(super) b: f64,
    pub(super) ya: f64,
    pub(super) yb: f64,
}
impl Gr {
    pub(super) fn fx(&self, v: f64) -> f64 {
        self.x0 + (self.x1 - self.x0) * (v - self.a) / (self.b - self.a)
    }
    pub(super) fn fy(&self, v: f64) -> f64 {
        self.y0 + (self.y1 - self.y0) * (v - self.ya) / (self.yb - self.ya)
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn fillpoly(c: &mut Ctx, d: &mut Dc, cd: &Card, name: &str, pts: &[P], col: &str, op: f64, w: f64, start: f64) -> Result<()> {
    let pts: Vec<[String; 2]> = pts.iter().map(|p| cd.pt(p.0, p.1)).collect();
    c.add(d, json!({"id": format!("{}_{name}", c.id), "label": "region", "type": "polygon", "on": c.wid, "closed": true, "color": col, "width": w, "fill": col, "fill_opacity": op, "points": pts}), false, start)
        .map(|_| ())
}
pub(super) fn rectp(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<P> {
    vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
}
pub(super) fn tick(c: &mut Ctx, d: &mut Dc, name: &str, text: &str, at: [String; 2], align: &str, start: f64) -> Result<()> {
    let mut v = text_obj(&format!("{}_{name}", c.id), &c.wid.clone(), text, at, 17.0, C_MUTED, align);
    v["label"] = json!("tick label");
    c.add(d, v, false, start).map(|_| ())
}
/// A table cell (a bare digit): marked like a tick label, which the unit lint leaves alone.
fn cell(c: &mut Ctx, d: &mut Dc, name: &str, text: &str, at: [String; 2], col: &str, start: f64) -> Result<()> {
    let mut v = text_obj(&format!("{}_{name}", c.id), &c.wid.clone(), text, at, 17.0, col, "center");
    v["label"] = json!("tick label");
    c.add(d, v, false, start).map(|_| ())
}
pub(super) fn circle(cx: f64, cy: f64, r: f64) -> Vec<P> {
    (0..28).map(|i| (cx + r * (2.0 * PI * i as f64 / 28.0).cos(), cy + r * (2.0 * PI * i as f64 / 28.0).sin())).collect()
}
#[allow(clippy::too_many_arguments)]
fn axes(c: &mut Ctx, d: &mut Dc, cd: &Card, g: &Gr, tag: &str, xt: &[f64], yt: &[f64], start: f64) -> Result<()> {
    let yz = g.fy(0.0).clamp(g.y0, g.y1);
    let xz = g.fx(0.0).clamp(g.x0, g.x1);
    seg(c, d, cd, &format!("{tag}ax_x"), &[(g.x0, yz), (g.x1 + 10.0, yz)], C_WIRE, 3.0, start)?;
    seg(c, d, cd, &format!("{tag}ax_y"), &[(xz, g.y0), (xz, g.y1 + 10.0)], C_WIRE, 3.0, start)?;
    for (i, &v) in xt.iter().enumerate() {
        let x = g.fx(v);
        seg(c, d, cd, &format!("{tag}xt{i}"), &[(x, yz - 7.0), (x, yz + 7.0)], C_WIRE, 2.0, start)?;
        tick(c, d, &format!("{tag}xl{i}"), &sig3(v), cd.pt(x, g.y0 - 34.0), "center", start)?;
    }
    for (i, &v) in yt.iter().enumerate() {
        let y = g.fy(v);
        seg(c, d, cd, &format!("{tag}yt{i}"), &[(xz - 7.0, y), (xz + 7.0, y)], C_WIRE, 2.0, start)?;
        tick(c, d, &format!("{tag}yl{i}"), &sig3(v), cd.pt(g.x0 - 14.0, y - 4.0), "right", start)?;
    }
    Ok(())
}
/// A curve clipped to the graph's y range (runs split where it leaves).
#[allow(clippy::too_many_arguments)]
pub(super) fn curve(c: &mut Ctx, d: &mut Dc, cd: &Card, g: &Gr, name: &str, f: &dyn Fn(f64) -> f64, col: &str, w: f64, start: f64) -> Result<()> {
    let nn = 900;
    let (mut run, mut k): (Vec<P>, usize) = (vec![], 0);
    for i in 0..=nn {
        let x = g.a + (g.b - g.a) * i as f64 / nn as f64;
        let v = f(x);
        let ok = v.is_finite() && v >= g.ya && v <= g.yb;
        if ok {
            run.push((g.fx(x), g.fy(v)));
        }
        if (!ok || i == nn) && !run.is_empty() {
            if run.len() >= 2 {
                seg(c, d, cd, &format!("{name}{k}"), &run, col, w, start)?;
                k += 1;
            }
            run.clear();
        }
    }
    Ok(())
}

/// A diode symbol from anode `a` to cathode `k` (card px): lead, filled triangle, bar, lead.
#[allow(clippy::too_many_arguments)]
fn diode(c: &mut Ctx, d: &mut Dc, cd: &Card, name: &str, a: P, k: P, s: f64, col: &str, start: f64) -> Result<()> {
    let (dx, dy) = (k.0 - a.0, k.1 - a.1);
    let l = dx.hypot(dy);
    let (ux, uy) = (dx / l, dy / l);
    let (px, py) = (-uy, ux);
    let m = ((a.0 + k.0) / 2.0, (a.1 + k.1) / 2.0);
    let (b0, t0) = ((m.0 - ux * s, m.1 - uy * s), (m.0 + ux * s, m.1 + uy * s));
    seg(c, d, cd, &format!("{name}_l0"), &[a, b0], C_WIRE, 3.0, start)?;
    seg(c, d, cd, &format!("{name}_l1"), &[t0, k], C_WIRE, 3.0, start)?;
    let w = s * 0.95;
    fillpoly(c, d, cd, &format!("{name}_tri"), &[(b0.0 + px * w, b0.1 + py * w), (b0.0 - px * w, b0.1 - py * w), t0], col, 0.35, 3.0, start)?;
    seg(c, d, cd, &format!("{name}_bar"), &[(t0.0 + px * w, t0.1 + py * w), (t0.0 - px * w, t0.1 - py * w)], col, 4.0, start)
}
#[allow(clippy::too_many_arguments)]
fn resistor(c: &mut Ctx, d: &mut Dc, cd: &Card, name: &str, top: P, bot: P, col: &str, start: f64) -> Result<()> {
    let l = top.1 - bot.1;
    let (y0, y1) = (top.1 - 0.25 * l, bot.1 + 0.25 * l);
    seg(c, d, cd, &format!("{name}_t"), &[top, (top.0, y0)], C_WIRE, 3.0, start)?;
    seg(c, d, cd, &format!("{name}_b"), &[(bot.0, y1), bot], C_WIRE, 3.0, start)?;
    let mut pts = vec![(top.0, y0)];
    for i in 0..6 {
        pts.push((top.0 + if i % 2 == 0 { 14.0 } else { -14.0 }, y0 + (y1 - y0) * (i as f64 + 0.5) / 6.0));
    }
    pts.push((top.0, y1));
    seg(c, d, cd, &format!("{name}_z"), &pts, col, 4.0, start)
}
fn source(c: &mut Ctx, d: &mut Dc, cd: &Card, name: &str, at: P, r: f64, start: f64) -> Result<()> {
    fillpoly(c, d, cd, &format!("{name}_c"), &circle(at.0, at.1, r), C_MOVE, 0.12, 3.0, start)?;
    let pts: Vec<P> = (0..=16).map(|i| (at.0 - 0.6 * r + 1.2 * r * i as f64 / 16.0, at.1 + 0.4 * r * (2.0 * PI * i as f64 / 16.0).sin())).collect();
    seg(c, d, cd, &format!("{name}_s"), &pts, C_MOVE, 3.0, start)
}

/// A logic-gate symbol with its body at `(x, y)` (bottom left), `w` by `h`, and leads of `ld`. Returns the input lead ends (x, y) and the output lead end.
#[allow(clippy::too_many_arguments)]
fn gate_sym(c: &mut Ctx, d: &mut Dc, cd: &Card, tag: &str, g: &str, x: f64, y: f64, w: f64, h: f64, ld: f64, col: &str, start: f64) -> Result<(Vec<P>, P)> {
    let bub = matches!(g, "nand" | "nor" | "not");
    let rb = 0.075 * h.max(w * 0.6);
    let bw = if g == "not" { w * 0.8 } else { w };
    let bx = 0.2 * w;
    let back = |t: f64| bx * (PI * t).sin();
    let mut pts: Vec<P> = vec![];
    match g {
        "and" | "nand" => {
            let fl = (bw - h / 2.0).max(0.0);
            pts.push((x, y));
            pts.push((x + fl, y));
            for i in 1..16 {
                let a = -PI / 2.0 + PI * i as f64 / 16.0;
                pts.push((x + fl + h / 2.0 * a.cos(), y + h / 2.0 + h / 2.0 * a.sin()));
            }
            pts.push((x + fl, y + h));
            pts.push((x, y + h));
        }
        "not" => pts = vec![(x, y), (x + bw, y + h / 2.0), (x, y + h)],
        _ => {
            let bez = |p0: P, p1: P, p2: P, t: f64| ((1.0 - t).powi(2) * p0.0 + 2.0 * (1.0 - t) * t * p1.0 + t * t * p2.0, (1.0 - t).powi(2) * p0.1 + 2.0 * (1.0 - t) * t * p1.1 + t * t * p2.1);
            for i in 0..=16 {
                pts.push(bez((x, y + h), (x + 0.55 * bw, y + h), (x + bw, y + h / 2.0), i as f64 / 16.0));
            }
            for i in 1..=16 {
                pts.push(bez((x + bw, y + h / 2.0), (x + 0.55 * bw, y), (x, y), i as f64 / 16.0));
            }
            for i in 1..16 {
                let t = i as f64 / 16.0;
                pts.push((x + back(t), y + t * h));
            }
        }
    }
    fillpoly(c, d, cd, &format!("{tag}_body"), &pts, col, 0.12, 4.0, start)?;
    c.line(d, &format!("{tag}_edge"), "gate outline", pts.iter().map(|p| cd.pt(p.0, p.1)).collect(), col, 4.0, false, None, start)?;
    let gap = 0.13 * w;
    if g == "xor" {
        let ex: Vec<P> = (0..=16).map(|i| (x + back(i as f64 / 16.0) - gap, y + h * i as f64 / 16.0)).collect();
        seg(c, d, cd, &format!("{tag}_xor"), &ex, col, 4.0, start)?;
    }
    let mut ins = vec![];
    let ys: Vec<f64> = if g == "not" { vec![0.5] } else { vec![0.27, 0.73] };
    for (i, t) in ys.iter().enumerate() {
        let xb = match g {
            "or" | "nor" => x + back(*t),
            "xor" => x + back(*t) - gap,
            _ => x,
        };
        seg(c, d, cd, &format!("{tag}_in{i}"), &[(x - ld, y + t * h), (xb, y + t * h)], C_WIRE, 3.0, start)?;
        ins.push((x - ld, y + t * h));
    }
    let mut xo = x + bw;
    if bub {
        fillpoly(c, d, cd, &format!("{tag}_bub"), &circle(xo + rb, y + h / 2.0, rb), col, 0.5, 3.5, start)?;
        xo += 2.0 * rb;
    }
    seg(c, d, cd, &format!("{tag}_out"), &[(xo, y + h / 2.0), (xo + ld, y + h / 2.0)], C_WIRE, 3.0, start)?;
    Ok((ins, (xo + ld, y + h / 2.0)))
}

fn bits_of(slot: usize) -> (bool, bool) {
    ((slot / 2) % 2 == 1, slot % 2 == 1)
}

/// Digital trace rows in a box: one labelled step waveform per row.
#[allow(clippy::too_many_arguments)]
fn traces(c: &mut Ctx, d: &mut Dc, cd: &Card, rows: &[(String, Vec<bool>, &str)], x0: f64, x1: f64, y0: f64, y1: f64, start: f64) -> Result<()> {
    let slots = rows[0].1.len();
    let rh = (y1 - y0) / rows.len() as f64;
    let amp = (rh * 0.34).min(46.0);
    for k in 0..=slots {
        let x = x0 + (x1 - x0) * k as f64 / slots as f64;
        dashed(c, d, cd, &format!("sl{k}"), &[(x, y0), (x, y1)], "#33415c", start)?;
    }
    for (i, (name, bits, col)) in rows.iter().enumerate() {
        let yc = y1 - rh * (i as f64 + 0.5);
        let mut pts: Vec<P> = vec![];
        for (k, &b) in bits.iter().enumerate() {
            let lv = yc + if b { amp } else { -amp };
            let (xa, xb) = (x0 + (x1 - x0) * k as f64 / slots as f64, x0 + (x1 - x0) * (k + 1) as f64 / slots as f64);
            if k > 0 && bits[k - 1] != b {
                pts.push((xa, yc + if bits[k - 1] { amp } else { -amp }));
            }
            pts.push((xa, lv));
            pts.push((xb, lv));
        }
        seg(c, d, cd, &format!("tr{i}"), &pts, col, 4.0, start)?;
        c.text(d, &format!("trn{i}"), name, cd.pt(x0 - 20.0, yc - 4.0), col, "right", start)?;
    }
    Ok(())
}

struct Mat {
    name: &'static str,
    ni: f64,
    eps: f64,
    is: f64,
    vmax: f64,
}

fn gate_name(g: &str) -> String {
    g.to_uppercase()
}
fn gate_expr(g: &str) -> &'static str {
    match g {
        "and" => "Y = A · B",
        "or" => "Y = A + B",
        "not" => "Y = NOT A",
        "nand" => "Y = NOT (A · B)",
        "nor" => "Y = NOT (A + B)",
        _ => "Y = A XOR B",
    }
}
fn gate_rule(g: &str) -> &'static str {
    match g {
        "and" => "Y high only if A and B high",
        "or" => "Y high if A or B is high",
        "not" => "Y is the inverse of A",
        "nand" => "Y low only if A and B high",
        "nor" => "Y high only if both low",
        _ => "Y high if A and B differ",
    }
}
fn bit(b: bool) -> &'static str {
    if b {
        "1"
    } else {
        "0"
    }
}

fn phys_semiconductor(s: &mut Session, a: SemiArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "semi".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let hold = fin(a.hold.unwrap_or(5.0), "hold")?;
    if hold <= 0.0 {
        return Err(ToolError("hold must be positive".into()));
    }
    let mode = a.mode.clone().unwrap_or_else(|| "pn".into()).to_lowercase();
    if !["pn", "diode_iv", "rectifier", "gates"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (`pn`, `diode_iv`, `rectifier` or `gates`)")));
    }
    let only = |given: bool, name: &str, modes: &[&str]| -> Result<()> {
        if given && !modes.contains(&mode.as_str()) {
            return Err(ToolError(format!("{name} is for mode {} only", modes.iter().map(|m| format!("`{m}`")).collect::<Vec<_>>().join(" or "))));
        }
        Ok(())
    };
    only(a.material.is_some(), "material", &["pn", "diode_iv"])?;
    only(a.bias.is_some(), "bias", &["pn"])?;
    for (g, nm) in [(a.voltage.is_some(), "voltage"), (a.temperature.is_some(), "temperature"), (a.ideality.is_some(), "ideality"), (a.breakdown.is_some(), "breakdown")] {
        only(g, nm, &["diode_iv"])?;
    }
    for (g, nm) in [(a.kind.is_some(), "kind"), (a.vpeak.is_some(), "vpeak"), (a.frequency.is_some(), "frequency"), (a.drop.is_some(), "drop")] {
        only(g, nm, &["rectifier"])?;
    }
    only(a.gate.is_some(), "gate", &["gates"])?;
    let matn = a.material.clone().unwrap_or_else(|| "si".into()).to_lowercase();
    let mat = match matn.as_str() {
        "si" => Mat { name: "Si", ni: 1.5e10, eps: 11.7, is: 1e-14, vmax: 1.0 },
        "ge" => Mat { name: "Ge", ni: 2.4e13, eps: 16.0, is: 1e-7, vmax: 0.6 },
        _ => return Err(ToolError(format!("unknown material `{matn}` (`si` or `ge`)"))),
    };
    let kind = a.kind.clone().unwrap_or_else(|| "half".into()).to_lowercase();
    if !["half", "full"].contains(&kind.as_str()) {
        return Err(ToolError(format!("unknown kind `{kind}` (`half` or `full`)")));
    }
    let full = kind == "full";
    let gname = a.gate.clone().unwrap_or_else(|| "and".into()).to_lowercase();
    if gname != "all" && !GATES.contains(&gname.as_str()) {
        return Err(ToolError(format!("unknown gate `{gname}` (`and`, `or`, `not`, `nand`, `nor`, `xor` or `all`)")));
    }
    let bias = fin(a.bias.unwrap_or(0.0), "bias")?;
    let temp = fin(a.temperature.unwrap_or(300.0), "temperature")?;
    let nid = fin(a.ideality.unwrap_or(1.0), "ideality")?;
    let vpk = fin(a.vpeak.unwrap_or(5.0), "vpeak")?;
    let freq = fin(a.frequency.unwrap_or(50.0), "frequency")?;
    let drop = fin(a.drop.unwrap_or(0.7), "drop")?;
    if !(1.0..=1000.0).contains(&temp) || !(1.0..=2.0).contains(&nid) {
        return Err(ToolError("temperature must be 1 to 1000 K and ideality 1 to 2".into()));
    }
    if !(0.1..=1000.0).contains(&vpk) || !(0.001..=1e6).contains(&freq) || !(0.0..=5.0).contains(&drop) {
        return Err(ToolError("vpeak must be 0.1 to 1000 V, frequency 0.001 to 1e6 Hz and drop 0 to 5 V".into()));
    }
    if let Some(b) = a.breakdown {
        if !(0.5..=100.0).contains(&b) {
            return Err(ToolError("breakdown must be 0.5 to 100 V (a positive voltage)".into()));
        }
    }
    let ndrop = if full { 2.0 * drop } else { drop };
    if mode == "rectifier" && vpk <= ndrop {
        return Err(ToolError(format!("vpeak must exceed the diode drop in the path ({} V)", sig3(ndrop))));
    }

    // physics
    let (na, nd) = (1e16, 1e16);
    let vt300 = sc::thermal_voltage(300.0);
    let vbi = sc::built_in(vt300, na, nd, mat.ni);
    let w_of = |v: f64| sc::depletion_width_cm(mat.eps, vbi, v, na, nd);
    let vt = sc::thermal_voltage(temp);
    let xr = a.breakdown.map(|b| b + 1.0).unwrap_or(2.0);
    let knee = sc::voltage_at(mat.is, nid, vt, 1e-2);
    let vmark = fin(a.voltage.unwrap_or((knee * 100.0).round() / 100.0), "voltage")?;
    let i_of = |v: f64| {
        let mut i = sc::diode_current(mat.is, nid, vt, v);
        if let Some(b) = a.breakdown {
            if v < -b {
                // avalanche: 1 mA of reverse current per e-fold of 1/(n VT) volts past the breakdown voltage
                i -= 1e-3 * (-(v + b) / (nid * vt)).exp_m1();
            }
        }
        i
    };
    let mut data = json!({"mode": mode});
    match mode.as_str() {
        "pn" => {
            if !(-10.0..=0.95 * vbi).contains(&bias) {
                return Err(ToolError(format!("bias must be from -10 V to 0.95 of the built-in potential ({} V)", sig3(0.95 * vbi))));
            }
            let w = w_of(bias);
            data["material"] = json!(mat.name);
            data["vt_v"] = json!(vt300);
            data["vbi_v"] = json!(vbi);
            data["bias_v"] = json!(bias);
            data["w_um"] = json!(w * 1e4);
            data["e_max_kv_per_cm"] = json!(sc::peak_field(vbi, bias, w) / 1e3);
            data["regime"] = json!(if bias > 0.0 { "forward" } else if bias < 0.0 { "reverse" } else { "equilibrium" });
        }
        "diode_iv" => {
            if !(-xr..=mat.vmax).contains(&vmark) {
                return Err(ToolError(format!("voltage must be from {} V to {} V for the plotted range", sig3(-xr), sig3(mat.vmax))));
            }
            data["material"] = json!(mat.name);
            data["is_a"] = json!(mat.is);
            data["vt_v"] = json!(vt);
            data["v_v"] = json!(vmark);
            data["i_a"] = json!(i_of(vmark));
            data["knee_v"] = json!(knee);
        }
        "rectifier" => {
            let n_pts = 4000;
            let vdc = (0..n_pts).map(|k| sc::rectify(vpk * (2.0 * PI * k as f64 / n_pts as f64).sin(), full, drop)).sum::<f64>() / n_pts as f64;
            data["kind"] = json!(kind);
            data["period_ms"] = json!(1000.0 / freq);
            data["output_period_ms"] = json!(if full { 500.0 / freq } else { 1000.0 / freq });
            data["out_peak_v"] = json!(vpk - ndrop);
            data["vdc_v"] = json!(vdc);
        }
        _ => {
            data["gate"] = json!(gname);
            let gl: Vec<&str> = if gname == "all" { GATES.to_vec() } else { vec![gname.as_str()] };
            let mut tt = serde_json::Map::new();
            for g in gl {
                tt.insert(g.into(), json!((0..4).map(|k| sc::gate(g, bits_of(k).0, bits_of(k).1).unwrap_or(false) as u8).collect::<Vec<_>>()));
            }
            data["truth_table"] = json!(tt);
        }
    }

    // readouts
    let sgn = |v: f64| if v >= 0.0 { format!("+{}", sig3(v)) } else { sig3(v).replace('-', "−") };
    let lines: Vec<(String, &str)> = match mode.as_str() {
        "pn" => {
            let w = w_of(bias);
            vec![
                (format!("{}, equal doping both sides", mat.name), C_LIGHT),
                (format!("V0 = {} V (built-in)", sig3(vbi)), C_RUN),
                (format!("bias {} V ({})", sgn(bias), if bias > 0.0 { "forward" } else if bias < 0.0 { "reverse" } else { "none" }), C_MOVE),
                (format!("W = {} µm, V0 − V = {} V", sig3(w * 1e4), sig3(vbi - bias)), C_GREEN),
                (format!("peak field {} kV/cm", sig3(sc::peak_field(vbi, bias, w) / 1e3)), C_P),
            ]
        }
        "diode_iv" => vec![
            (format!("T = {} K, VT = {} mV", sig3(temp), sig3(vt * 1e3)), C_LIGHT),
            ("I = Is e^(V/nVT) − Is".to_string(), C_RUN),
            (format!("V = {} V: I = {}", sig3(vmark), si(i_of(vmark), "A")), C_MOVE),
            (format!("{} knee {} V at 10 mA", mat.name, sig3(knee)), C_GREEN),
            (if let Some(b) = a.breakdown { format!("Zener breakdown at −{} V", sig3(b)) } else { format!("reverse: −Is = −{:e} A", mat.is) }, C_P),
        ],
        "rectifier" => vec![
            (format!("{}, {} V at {} Hz", if full { "bridge" } else { "half-wave" }, sig3(vpk), sig3(freq)), C_LIGHT),
            (if full { format!("two diodes: |v_in| > {} V", sig3(ndrop)) } else { format!("diode on when v_in > {} V", sig3(drop)) }, C_RUN),
            (format!("peak output = {} V", sig3(vpk - ndrop)), C_MOVE),
            (format!("average (DC) = {} V", sig3(data["vdc_v"].as_f64().unwrap_or(0.0))), C_GREEN),
            (format!("output period {} ({} Hz)", si(data["output_period_ms"].as_f64().unwrap_or(0.0) * 1e-3, "s"), sig3(if full { 2.0 * freq } else { freq })), C_P),
        ],
        _ if gname == "all" => vec![
            ("inputs count up in binary".to_string(), C_LIGHT),
            ("AND: both high, OR: any high".to_string(), C_MOVE),
            ("NAND, NOR, NOT invert".to_string(), C_GREEN),
        ],
        _ => {
            let ones = (0..4).filter(|&k| sc::gate(&gname, bits_of(k).0, bits_of(k).1) == Some(true)).count();
            let words = ["no", "one", "two", "three", "four"];
            let rows = if gname == "not" { 2 } else { 4 };
            let ones = if gname == "not" { 1 } else { ones };
            vec![
                (format!("{} gate: {}", gate_name(&gname), gate_expr(&gname)), C_LIGHT),
                (gate_rule(&gname).to_string(), C_RUN),
                (format!("Y high in {} of {} rows", words[ones], words[rows]), C_MOVE),
                (if matches!(gname.as_str(), "nand" | "nor") { "a universal gate" } else { "a basic logic gate" }.to_string(), C_GREEN),
                ("inputs count up in binary".to_string(), C_P),
            ]
        }
    };

    let mut created: Vec<String> = vec![];
    s.edit(|dd| {
        let d = dd;
        let wd = get_world(d, &wid)?;
        let look = is_25d(&wd, &a.style)?;
        let (xw, yh) = (wd.x[1] - wd.x[0], wd.y[1] - wd.y[0]);
        let start = default_start(d, a.start);
        let t_end = start + 0.8 + hold;
        let area_r = [wd.x[0] + 0.04 * xw, wd.y[0] + 0.05 * yh, wd.x[1] - 0.04 * xw, wd.y[1] - 0.05 * yh];
        let rc_ = match (a.rect, a.size) {
            (Some(_), Some(_)) => return Err(ToolError("give `rect` or `size`, not both".into())),
            (Some(r), None) => r,
            (None, Some(sz)) => {
                check_pos(sz[0], "size width")?;
                check_pos(sz[1], "size height")?;
                let (mx, my) = ((area_r[0] + area_r[2]) / 2.0, (area_r[1] + area_r[3]) / 2.0);
                [mx - sz[0] / 2.0, my - sz[1] / 2.0, mx + sz[0] / 2.0, my + sz[1] / 2.0]
            }
            (None, None) => area_r,
        };
        let eps = 1e-9;
        if !rc_.iter().all(|x| x.is_finite()) || rc_[2] <= rc_[0] || rc_[3] <= rc_[1] {
            return Err(ToolError("rect is [x_min, y_min, x_max, y_max] with max above min".into()));
        }
        if rc_[0] < wd.x[0] - eps || rc_[2] > wd.x[1] + eps || rc_[1] < wd.y[0] - eps || rc_[3] > wd.y[1] + eps {
            return Err(ToolError(format!("the drawing does not fit in the world: rect {:?} m is outside x {}..{} m, y {}..{} m", rc_, n(wd.x[0]), n(wd.x[1]), n(wd.y[0]), n(wd.y[1]))));
        }
        let (rw, rh) = (rc_[2] - rc_[0], rc_[3] - rc_[1]);
        if rh * wd.sy < 430.0 || rw * wd.sx < 760.0 {
            return Err(ToolError(format!("the drawing area ({} by {} px) is too small for the picture and readouts (needs at least 760 by 430 px): enlarge `rect` or `size`", (rw * wd.sx).round(), (rh * wd.sy).round())));
        }
        hide_world_scale(d, &wid);
        let gx = 14.0 / wd.sx;
        let split = rc_[0] + 0.5 * rw;
        let mk = |r: [f64; 4]| Card { r, sx: wd.sx, sy: wd.sy };
        let pc = mk([rc_[0], rc_[1], split - gx / 2.0, rc_[3]]);
        let gc = mk([split + gx / 2.0, rc_[1], rc_[2], rc_[3]]);
        let mut c = Ctx { id: id.clone(), wid: wid.clone(), created: vec![] };
        for (nm, cd) in [("main", pc), ("side", gc)] {
            let pid = format!("plate_{id}_{nm}");
            if look {
                put_plate_rect(d, &pid, &wid, &wd, cd.r, start, &mut c.created)?;
            } else {
                let p = cd.r;
                let q4 = vec![[n(p[0]), n(p[1])], [n(p[2]), n(p[1])], [n(p[2]), n(p[3])], [n(p[0]), n(p[3])]];
                c.add(d, json!({"id": pid, "label": "panel", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 2, "points": q4}), true, start)?;
            }
        }
        let titles = match mode.as_str() {
            "pn" => ("p-n junction".to_string(), "Potential barrier V0 − V".to_string()),
            "diode_iv" => (format!("Diode I–V curve ({})", mat.name), "Reverse region (I / Is)".to_string()),
            "rectifier" => (format!("{} rectifier", if full { "Full-wave bridge" } else { "Half-wave" }), "The circuit".to_string()),
            _ if gname == "all" => ("Logic gates, truth tables".to_string(), "Waveforms over eight slots".to_string()),
            _ => (format!("{} gate", gate_name(&gname)), "Waveforms over eight slots".to_string()),
        };
        c.text(d, "title", &titles.0, pc.pt(16.0, pc.h() - CARD_TITLE_DROP), C_TEXT, "left", start)?;
        c.text(d, "s_title", &titles.1, gc.pt(16.0, gc.h() - CARD_TITLE_DROP), C_TEXT, "left", start)?;
        let ro_h = lines.len() as f64 * 30.0 + 14.0;
        for (i, (txt, colr)) in lines.iter().enumerate() {
            c.text(d, &format!("rd{}", i + 1), txt, gc.pt(18.0, ro_h - 30.0 - 30.0 * i as f64), colr, "left", start)?;
        }
        let (aw0, aw1, ay0, ay1) = (18.0, gc.w() - 18.0, ro_h + 8.0, gc.h() - 48.0);
        fillpoly(&mut c, d, &gc, "aux", &rectp(aw0, ay0, aw1, ay1), "#0b1224", 0.9, 1.5, start)?;
        let (vx0, vy0, vx1, vy1) = (18.0, 18.0, pc.w() - 18.0, pc.h() - 48.0);
        fillpoly(&mut c, d, &pc, "view", &rectp(vx0, vy0, vx1, vy1), "#0b1224", 0.9, 1.5, start)?;
        let (vw, vh) = (vx1 - vx0, vy1 - vy0);

        match mode.as_str() {
            "pn" => {
                let w = w_of(bias);
                let wref = w_of(-10.0);
                let fw = 0.05 + 0.6 * w / wref;
                let (jx0, jx1) = (vx0 + 14.0, vx1 - 14.0);
                let xm = (jx0 + jx1) / 2.0;
                let hh = fw * (jx1 - jx0) / 2.0;
                let jy1 = vy1 - 62.0;
                let jy0 = jy1 - 0.42 * vh;
                let ym = (jy0 + jy1) / 2.0 - 12.0;
                fillpoly(&mut c, d, &pc, "reg_p", &rectp(jx0, jy0, xm - hh, jy1), C_P, 0.14, 2.0, start)?;
                fillpoly(&mut c, d, &pc, "reg_d", &rectp(xm - hh, jy0, xm + hh, jy1), C_MOVE, 0.2, 2.0, start)?;
                fillpoly(&mut c, d, &pc, "reg_n", &rectp(xm + hh, jy0, jx1, jy1), C_N, 0.14, 2.0, start)?;
                // carriers: holes on the p side, electrons on the n side, none in the depletion region
                let sp = 34.0;
                let mut count = 0;
                for (side, (xa, xb), col) in [("h", (jx0 + 16.0, xm - hh - 14.0), C_P), ("e", (xm + hh + 14.0, jx1 - 16.0), C_N)] {
                    let cols = (((xb - xa) / sp).floor() as i64).max(0);
                    let rows = (((jy1 - jy0 - 24.0) / sp).floor() as i64).max(1);
                    for i in 0..=cols {
                        for j in 0..=rows {
                            let (jx, jy) = ((((i * 7 + j * 13) % 5) - 2) as f64 * 3.0, (((i * 11 + j * 3) % 5) - 2) as f64 * 3.0);
                            let x = xa + if cols == 0 { 0.0 } else { (xb - xa) * i as f64 / cols as f64 } + jx;
                            let y = jy0 + 14.0 + (jy1 - jy0 - 28.0) * j as f64 / rows as f64 + jy;
                            if x < xa - 4.0 || x > xb + 4.0 {
                                continue;
                            }
                            let p = pc.pt(x, y);
                            c.add(d, json!({"id": format!("{id}_{side}{i}_{j}"), "label": "carrier", "type": "point", "on": wid, "x": p[0], "y": p[1], "radius": 6, "color": col}), false, start)?;
                            count += 1;
                        }
                    }
                }
                data["carriers_drawn"] = json!(count);
                // ionised dopants in the depletion region (top and bottom bands, the arrow in between)
                let ncol = ((hh / 24.0).floor() as usize).clamp(1, 5);
                for (side, sign, col, xa) in [("a", "−", C_P, xm - hh), ("d", "+", C_N, xm)] {
                    for k in 0..ncol {
                        let x = xa + hh * (k as f64 + 0.5) / ncol as f64;
                        for (r, y) in [jy1 - 20.0, jy1 - 44.0, jy0 + 20.0, jy0 + 44.0].iter().enumerate() {
                            c.text(d, &format!("ion{side}{k}_{r}"), sign, pc.pt(x, y - 6.0), col, "center", start)?;
                        }
                    }
                }
                c.arrow(d, "efield", &pc, (xm + hh - 6.0, ym), (xm - hh + 6.0, ym), C_MOVE, start)?;
                c.chip(d, "e_lbl", &pc, "E", xm, ym + 26.0, "center", C_MOVE, start)?;
                c.chip(d, "p_lbl", &pc, "p: holes", ((jx0 + xm - hh) / 2.0).max(jx0 + 56.0), jy1 + 30.0, "center", C_P, start)?;
                c.chip(d, "n_lbl", &pc, "n: electrons", ((jx1 + xm + hh) / 2.0).min(jx1 - 76.0), jy1 + 30.0, "center", C_N, start)?;
                let yd = jy0 - 24.0;
                seg(&mut c, d, &pc, "w_dim", &[(xm - hh, yd), (xm + hh, yd)], C_MOVE, 3.0, start)?;
                seg(&mut c, d, &pc, "w_dim0", &[(xm - hh, yd - 8.0), (xm - hh, yd + 8.0)], C_MOVE, 3.0, start)?;
                seg(&mut c, d, &pc, "w_dim1", &[(xm + hh, yd - 8.0), (xm + hh, yd + 8.0)], C_MOVE, 3.0, start)?;
                c.chip(d, "w_lbl", &pc, &format!("depletion W = {} µm", sig3(w * 1e4)), xm, yd - 30.0, "center", C_MOVE, start)?;
                // battery
                let yb = vy0 + 46.0;
                let (xp, xn) = (jx0 + 10.0, jx1 - 10.0);
                if bias == 0.0 {
                    seg(&mut c, d, &pc, "bat_w", &[(xp, jy0), (xp, yb), (xn, yb), (xn, jy0)], C_WIRE, 3.0, start)?;
                    c.chip(d, "bat_lbl", &pc, "no bias, V = 0", xm, yb - 26.0, "center", C_LIGHT, start)?;
                } else {
                    let (xl, xrr) = (xm - 12.0, xm + 12.0);
                    seg(&mut c, d, &pc, "bat_wl", &[(xp, jy0), (xp, yb), (xl, yb)], C_WIRE, 3.0, start)?;
                    seg(&mut c, d, &pc, "bat_wr", &[(xrr, yb), (xn, yb), (xn, jy0)], C_WIRE, 3.0, start)?;
                    let plus_left = bias > 0.0;
                    let (hl, hr) = if plus_left { (18.0, 10.0) } else { (10.0, 18.0) };
                    seg(&mut c, d, &pc, "bat_pl", &[(xl, yb - hl), (xl, yb + hl)], C_LIGHT, if plus_left { 3.0 } else { 6.0 }, start)?;
                    seg(&mut c, d, &pc, "bat_pr", &[(xrr, yb - hr), (xrr, yb + hr)], C_LIGHT, if plus_left { 6.0 } else { 3.0 }, start)?;
                    c.text(d, "bat_plus", "+", pc.pt(if plus_left { xl - 16.0 } else { xrr + 16.0 }, yb + 28.0), C_P, "center", start)?;
                    c.text(d, "bat_minus", "−", pc.pt(if plus_left { xrr + 16.0 } else { xl - 16.0 }, yb + 28.0), C_N, "center", start)?;
                    c.chip(d, "bat_lbl", &pc, &format!("{} bias {} V", if bias > 0.0 { "forward" } else { "reverse" }, sgn(bias)), xm, yb - 28.0, "center", C_LIGHT, start)?;
                }
                // potential barrier
                let veff = vbi - bias;
                let ymax = vbi.max(veff) * 1.3;
                let g = Gr { x0: aw0 + 76.0, x1: aw1 - 24.0, y0: ay0 + 52.0, y1: ay1 - 36.0, a: -1.0, b: 1.0, ya: 0.0, yb: ymax };
                let pot = |x: f64| {
                    let h = fw;
                    if x <= -h {
                        0.0
                    } else if x < 0.0 {
                        veff * (x + h).powi(2) / (2.0 * h * h)
                    } else if x < h {
                        veff * (1.0 - (h - x).powi(2) / (2.0 * h * h))
                    } else {
                        veff
                    }
                };
                axes(&mut c, d, &gc, &g, "g", &[], &[], start)?;
                tick(&mut c, d, "yl0", "0", gc.pt(g.x0 - 12.0, g.fy(0.0) - 4.0), "right", start)?;
                tick(&mut c, d, "yl1", &sig3(veff), gc.pt(g.x0 - 12.0, g.fy(veff) - 4.0), "right", start)?;
                tick(&mut c, d, "pn_p", "p side", gc.pt(g.fx(-0.55), g.y0 - 30.0), "center", start)?;
                tick(&mut c, d, "pn_n", "n side", gc.pt(g.fx(0.55), g.y0 - 30.0), "center", start)?;
                for (nm, x) in [("dl", -fw), ("dr", fw)] {
                    dashed(&mut c, d, &gc, nm, &[(g.fx(x), g.y0), (g.fx(x), g.fy(pot(x)))], C_MUTED, start)?;
                }
                if bias != 0.0 {
                    dashed(&mut c, d, &gc, "ref", &[(g.x0, g.fy(vbi)), (g.x1, g.fy(vbi))], C_MUTED, start)?;
                    c.chip(d, "ref_lbl", &gc, "V0", g.x0 + 8.0, g.fy(vbi) + 26.0, "left", C_MUTED, start)?;
                }
                curve(&mut c, d, &gc, &g, "pot", &pot, C_MOVE, 5.0, start)?;
                c.chip(d, "pot_lbl", &gc, &format!("V0 − V = {} V", sig3(veff)), g.x1 - 4.0, g.fy(veff) + 28.0, "right", C_MOVE, start)?;
            }
            "diode_iv" => {
                let ym = 20.0;
                let g = Gr { x0: 70.0, x1: vx1 - 24.0, y0: 92.0, y1: vy1 - 36.0, a: -xr, b: mat.vmax, ya: -6.0, yb: ym };
                let step = if xr > 8.0 { 5.0 } else if xr > 4.0 { 2.0 } else { 1.0 };
                let mut xt: Vec<f64> = (1..=((xr / step).floor() as i32)).map(|k| -(k as f64) * step).collect();
                let wide = xr > 3.0;
                xt.extend(match (mat.vmax > 0.8, wide) {
                    (true, false) => vec![0.5, 1.0],
                    (true, true) => vec![1.0],
                    (false, false) => vec![0.3, 0.6],
                    (false, true) => vec![0.6],
                });
                axes(&mut c, d, &pc, &g, "g", &xt, &[10.0, 20.0], start)?;
                tick(&mut c, d, "xn", "V (volts)", pc.pt(g.x1, g.y0 - 64.0), "right", start)?;
                tick(&mut c, d, "yn", "I (mA)", pc.pt(g.fx(0.0) - 14.0, g.y1 + 10.0), "right", start)?;
                curve(&mut c, d, &pc, &g, "iv", &|v| i_of(v) * 1e3, C_MOVE, 5.0, start)?;
                let (im, yz) = (i_of(vmark) * 1e3, g.fy(0.0));
                let dy = g.fy(im.clamp(g.ya, g.yb));
                let big = im.abs() > 0.04 * ym;
                if big {
                    dashed(&mut c, d, &pc, "m_v", &[(g.fx(vmark), yz), (g.fx(vmark), dy)], C_MUTED, start)?;
                }
                dot(&mut c, d, &pc, "m_dot", (g.fx(vmark), dy), C_RUN, start)?;
                let txt = format!("{} V, {}", sig3(vmark), si(i_of(vmark), "A"));
                let wch = 12.0 * txt.chars().count() as f64 + 12.0;
                if big && im > 0.0 {
                    c.chip(d, "m_lbl", &pc, &txt, g.fx(vmark) - 20.0, dy, "right", C_RUN, start)?;
                } else if big {
                    c.chip(d, "m_lbl", &pc, &txt, g.fx(vmark) + 20.0, dy, "left", C_RUN, start)?;
                } else {
                    c.chip(d, "m_lbl", &pc, &txt, g.fx(vmark).clamp(g.x0 + wch / 2.0, g.x1 - wch / 2.0), yz - 36.0, "center", C_RUN, start)?;
                }
                if let Some(b) = a.breakdown {
                    c.chip(d, "bd_lbl", &pc, &format!("Zener −{} V", sig3(b)), g.fx(-b) + 20.0, yz + 30.0, "left", C_P, start)?;
                }
                // reverse region zoom
                let z = Gr { x0: aw0 + 56.0, x1: aw1 - 24.0, y0: ay0 + 56.0, y1: ay1 - 34.0, a: -xr, b: 0.1, ya: -2.0, yb: 3.0 };
                axes(&mut c, d, &gc, &z, "z", &xt.iter().copied().filter(|v| *v < 0.0).collect::<Vec<_>>(), &[-1.0, 1.0, 2.0], start)?;
                tick(&mut c, d, "zyn", "I / Is", gc.pt(z.fx(0.0) - 14.0, z.y1 + 10.0), "right", start)?;
                curve(&mut c, d, &gc, &z, "zv", &|v| i_of(v) / mat.is, C_MOVE, 5.0, start)?;
                c.chip(d, "z_lbl", &gc, "I → −Is", z.fx(-xr * 0.5), z.fy(-1.0) - 28.0, "center", C_N, start)?;
                let iz = i_of(vmark) / mat.is;
                if vmark <= z.b && iz >= z.ya && iz <= z.yb {
                    dot(&mut c, d, &gc, "zdot", (z.fx(vmark), z.fy(iz)), C_RUN, start)?;
                }
            }
            "rectifier" => {
                let per = 1000.0 / freq;
                let tmax = 3.0 * per;
                let gh = (vh - 160.0) / 2.0;
                let (x0, x1) = (70.0, vx1 - 24.0);
                let gb = Gr { x0, x1, y0: vy0 + 70.0, y1: vy0 + 70.0 + gh, a: 0.0, b: tmax, ya: -0.15 * vpk, yb: 1.45 * vpk };
                let gt = Gr { x0, x1, y0: gb.y1 + 76.0, y1: gb.y1 + 76.0 + gh, a: 0.0, b: tmax, ya: -1.45 * vpk, yb: 1.45 * vpk };
                let xt: Vec<f64> = (0..=3).map(|k| k as f64 * per).collect();
                let tpi = 2.0 * PI * freq / 1000.0;
                axes(&mut c, d, &pc, &gt, "t", &xt, &[-vpk, vpk], start)?;
                axes(&mut c, d, &pc, &gb, "b", &xt, &[vpk - ndrop], start)?;
                tick(&mut c, d, "bxn", "t (ms)", pc.pt(gb.x1, gb.y0 - 58.0), "right", start)?;
                curve(&mut c, d, &pc, &gt, "vin", &|t| vpk * (tpi * t).sin(), C_N, 4.5, start)?;
                curve(&mut c, d, &pc, &gb, "vout", &|t| sc::rectify(vpk * (tpi * t).sin(), full, drop), C_MOVE, 4.5, start)?;
                dashed(&mut c, d, &pc, "pk", &[(gb.x0, gb.fy(vpk - ndrop)), (gb.x1, gb.fy(vpk - ndrop))], C_MUTED, start)?;
                c.chip(d, "tin", &pc, "v_in (V)", gt.x1 - 4.0, gt.y1 - 18.0, "right", C_N, start)?;
                c.chip(d, "tout", &pc, "v_out (V)", gb.x1 - 4.0, gb.y1 - 18.0, "right", C_MOVE, start)?;
                // the circuit
                let cy = (ay0 + ay1) / 2.0 - 8.0;
                if !full {
                    let (xs, xr_) = (aw0 + 120.0, aw1 - 70.0);
                    let (yt, yb) = (cy + 62.0, cy - 62.0);
                    source(&mut c, d, &gc, "src", (xs, cy), 26.0, start)?;
                    seg(&mut c, d, &gc, "w_a", &[(xs, cy + 26.0), (xs, yt), (xs + 30.0, yt)], C_WIRE, 3.0, start)?;
                    diode(&mut c, d, &gc, "d1", (xs + 30.0, yt), (xr_ - 30.0, yt), 22.0, C_P, start)?;
                    seg(&mut c, d, &gc, "w_b", &[(xr_ - 30.0, yt), (xr_, yt)], C_WIRE, 3.0, start)?;
                    resistor(&mut c, d, &gc, "res", (xr_, yt), (xr_, yb), C_GREEN, start)?;
                    seg(&mut c, d, &gc, "w_c", &[(xs, cy - 26.0), (xs, yb), (xr_, yb)], C_WIRE, 3.0, start)?;
                    c.chip(d, "src_l", &gc, "v_in", xs - 34.0, cy, "right", C_N, start)?;
                    c.chip(d, "d_l", &gc, "D", (xs + xr_) / 2.0, yt + 30.0, "center", C_P, start)?;
                    c.chip(d, "r_l", &gc, "R", xr_ - 24.0, cy + 24.0, "right", C_GREEN, start)?;
                    c.chip(d, "o_l", &gc, "v_out", xr_ - 24.0, cy - 24.0, "right", C_MOVE, start)?;
                } else {
                    let (rx, ry) = (88.0, 70.0);
                    let cx = aw1 - rx - 50.0;
                    let (tn, bn, ln, rn) = ((cx, cy + ry), (cx, cy - ry), (cx - rx, cy), (cx + rx, cy));
                    diode(&mut c, d, &gc, "d1", ln, tn, 17.0, C_P, start)?;
                    diode(&mut c, d, &gc, "d2", rn, tn, 17.0, C_P, start)?;
                    diode(&mut c, d, &gc, "d3", bn, ln, 17.0, C_P, start)?;
                    diode(&mut c, d, &gc, "d4", bn, rn, 17.0, C_P, start)?;
                    resistor(&mut c, d, &gc, "res", tn, bn, C_GREEN, start)?;
                    let xs = aw0 + 62.0;
                    source(&mut c, d, &gc, "src", (xs, cy), 22.0, start)?;
                    seg(&mut c, d, &gc, "w_l", &[(xs + 22.0, cy), ln], C_WIRE, 3.0, start)?;
                    let (xo, yo, xe) = (aw0 + 22.0, cy + ry + 24.0, cx + rx + 28.0);
                    seg(&mut c, d, &gc, "w_r", &[(xs - 22.0, cy), (xo, cy), (xo, yo), (xe, yo), (xe, cy), rn], C_WIRE, 3.0, start)?;
                    c.chip(d, "src_l", &gc, "v_in", xs, cy - 44.0, "center", C_N, start)?;
                    c.chip(d, "r_l", &gc, "R", cx + 14.0, cy + 16.0, "left", C_GREEN, start)?;
                }
            }
            _ => {
                let all = gname == "all";
                let list: Vec<&str> = if all { GATES.to_vec() } else { vec![gname.as_str()] };
                // truth table centred on `cxm`, header at `ty`
                let tt = |g: &str, c_: &mut Ctx, d: &mut Dc, cxm: f64, ty: f64, rowh: f64, cw: f64, tag: &str| -> Result<()> {
                    let two = g != "not";
                    let cols: Vec<(&str, f64)> = if two { vec![("A", -cw), ("B", 0.0), ("Y", cw)] } else { vec![("A", -cw / 2.0), ("Y", cw / 2.0)] };
                    for (nm, off) in &cols {
                        c_.text(d, &format!("{tag}_h{nm}"), nm, pc.pt(cxm + off, ty + 2.0), C_MUTED, "center", start)?;
                    }
                    let half = if two { cw * 1.5 } else { cw };
                    seg(c_, d, &pc, &format!("{tag}_hl"), &[(cxm - half + 4.0, ty - rowh * 0.4), (cxm + half - 4.0, ty - rowh * 0.4)], C_WIRE, 2.0, start)?;
                    let nrows = if two { 4 } else { 2 };
                    for r in 0..nrows {
                        let (aa, bb) = if two { bits_of(r) } else { (r == 1, false) };
                        let y = sc::gate(g, aa, bb).unwrap_or(false);
                        let col = if y { C_GREEN } else { C_LIGHT };
                        let yy = ty - rowh * (r as f64 + 1.0) - 6.0;
                        let vals: Vec<&str> = if two { vec![bit(aa), bit(bb), bit(y)] } else { vec![bit(aa), bit(y)] };
                        for (k, ((_, off), v)) in cols.iter().zip(vals).enumerate() {
                            cell(c_, d, &format!("{tag}_r{r}{k}"), v, pc.pt(cxm + off, yy - 4.0), col, start)?;
                        }
                    }
                    Ok(())
                };
                if !all {
                    let g = gname.as_str();
                    let (bw, bh, ld) = (116.0, 96.0, 30.0);
                    let bx = (vx0 + vx1) / 2.0 - bw / 2.0 - 4.0;
                    let by = vy1 - 30.0 - bh;
                    let (ins, out) = gate_sym(&mut c, d, &pc, "g", g, bx, by, bw, bh, ld, C_MOVE, start)?;
                    for (i, p) in ins.iter().enumerate() {
                        c.chip(d, &format!("in{i}"), &pc, if g == "not" || i == 1 { "A" } else { "B" }, p.0 - 6.0, p.1, "right", C_N, start)?;
                    }
                    c.chip(d, "outl", &pc, "Y", out.0 + 6.0, out.1, "left", C_GREEN, start)?;
                    c.chip(d, "gexpr", &pc, gate_expr(g), (vx0 + vx1) / 2.0, by - 34.0, "center", C_LIGHT, start)?;
                    let cxm = (vx0 + vx1) / 2.0;
                    let ty = by - 84.0;
                    fillpoly(&mut c, d, &pc, "tb_box", &rectp(cxm - 110.0, vy0 + 12.0, cxm + 110.0, ty + 26.0), C_MUTED, 0.06, 2.0, start)?;
                    tt(g, &mut c, d, cxm, ty, 34.0, 62.0, "tt")?;
                } else {
                    let (cw_, ch_) = (vw / 3.0, vh / 2.0);
                    for (k, g) in list.iter().enumerate() {
                        let (col_i, row_i) = (k % 3, k / 3);
                        let (cx0, cy1) = (vx0 + cw_ * col_i as f64, vy1 - ch_ * row_i as f64);
                        let (bw, bh, ld) = (48.0, 30.0, 13.0);
                        gate_sym(&mut c, d, &pc, &format!("g{k}"), g, cx0 + cw_ / 2.0 - bw / 2.0 - 2.0, cy1 - 64.0, bw, bh, ld, C_MOVE, start)?;
                        c.chip(d, &format!("gn{k}"), &pc, &gate_name(g), cx0 + cw_ / 2.0, cy1 - 16.0, "center", C_MOVE, start)?;
                        tt(g, &mut c, d, cx0 + cw_ / 2.0, cy1 - 82.0, 21.0, 26.0, &format!("tt{k}"))?;
                    }
                }
                // waveforms
                let slots = 8;
                let ab: Vec<(bool, bool)> = (0..slots).map(bits_of).collect();
                let mut rows: Vec<(String, Vec<bool>, &str)> = vec![("A".into(), ab.iter().map(|x| x.0).collect(), C_N)];
                if gname != "not" {
                    rows.push(("B".into(), ab.iter().map(|x| x.1).collect(), C_RUN));
                }
                let cols = [C_GREEN, C_MOVE, C_P, "#ff8a65", "#aed581", "#f48fb1"];
                for (i, g) in list.iter().enumerate() {
                    rows.push((if all { gate_name(g) } else { "Y".into() }, ab.iter().map(|x| sc::gate(g, x.0, x.1).unwrap_or(false)).collect(), if all { cols[i] } else { C_GREEN }));
                }
                traces(&mut c, d, &gc, &rows, aw0 + if all { 84.0 } else { 44.0 }, aw1 - 14.0, ay0 + 34.0, ay1 - 8.0, start)?;
                tick(&mut c, d, "time", "time →", gc.pt(aw1 - 14.0, ay0 + 12.0), "right", start)?;
            }
        }

        data["start"] = json!(start);
        data["end"] = json!(r3(t_end));
        data["motion_end"] = json!(r3(t_end));
        if look {
            auto_look(d, &c.created, &[]);
        }
        created = c.created.clone();
        if a.fade_out.unwrap_or(false) {
            let fo = fade_created(d, &created, &wid, t_end);
            data["fade_out_at"] = json!(fo);
            data["chain_start"] = json!(r3(fo + 0.15));
        }
        Ok(())
    })?;
    let summary = match mode.as_str() {
        "pn" => format!("p-n junction `{id}`: {}, bias {} V, W = {} µm, barrier {} V", mat.name, sig3(bias), sig3(w_of(bias) * 1e4), sig3(vbi - bias)),
        "diode_iv" => format!("Diode I-V `{id}`: {}, I({} V) = {}", mat.name, sig3(vmark), si(i_of(vmark), "A")),
        "rectifier" => format!("Rectifier `{id}`: {kind}-wave, peak out {} V", sig3(vpk - ndrop)),
        _ => format!("Logic `{id}`: {gname}"),
    };
    Ok(Outcome::new(summary).created(created).data(data))
}
