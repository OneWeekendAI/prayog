//! Physics toolset: `phys_quantum`. Quantum pictures in a world: `box` (infinite square well with the energy ladder and
//! probability curves), `barrier` (tunnelling through a rectangular barrier), `packet` (a free Gaussian wave packet
//! moving and spreading) and `hydrogen` (level ladder with a transition arrow). The maths lives in
//! `crate::physics::quantum`.
//!
//! Animation: curves are graphs whose expressions use trackers, so playback is exact and scrubbable. The curves of
//! `box` and `barrier` are on screen at t = 0 as flat lines on their level and build up (their amplitude factor is
//! `clamp(<id>_b - k, 0, 1)`); the barrier wave then oscillates with the phase tracker `<id>_p`; the packet runs on the
//! time tracker `<id>_t` (femtoseconds); the hydrogen electron dot jumps along the arrow with `<id>_j`.
use super::build::n;
use super::physics::*;
use super::physics_look::{auto_look, is_25d, put_plate_rect};
use super::physics_rays::p2;
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::quantum::*;
use crate::registry::ToolDef;
use crate::session::Session;
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};
use std::f64::consts::{PI, TAU};

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_quantum", "physics", 2, "Quantum pictures in a world. `mode`: `box` (default; infinite square well of `width` nm, levels E_n = n^2 h^2 / (8 m L^2) drawn as lines inside the well labelled `n=1 0.376 eV`, probability curves |psi_n|^2 (and psi_n with show `psi`) offset at each level in `levels`; `n_levels` 1 to 8), `barrier` (tunnelling: rectangular barrier `v0` eV high and `barrier_width` nm wide, particle `energy` eV < v0; the real part of the stationary wave oscillates on the left, decays inside and a small wave continues on the right; readout of the exact transmission T), `packet` (free Gaussian packet of width `sigma0` nm moving at `speed` nm/fs and spreading, sigma(t) = sigma0 sqrt(1 + (hbar t / (2 m sigma0^2))^2), over `time_span` fs), `hydrogen` (levels E_n = -13.6/n^2 eV for n = 1..`n_levels` with a transition arrow `n_from` to `n_to` and the photon energy and wavelength). `mass` is in electron masses (default 1; proton 1836.15). `show` selects parts, per mode: box levels, labels, density, psi, readout; barrier barrier, wave, energy, labels, readout; packet density, ghost, sigma, readout; hydrogen levels, labels, arrow, continuum, readout. Options: `size` (scale 0.3 to 2.5 or [w, h] world units) or `rect` [x0, y0, x1, y1] world units, `color` (probability / levels), `color2` (wave / photon), `duration`, `fade_out`, `start`, `id`, `world`. Returns the energies, T or sigma(t_end) or the photon numbers.", QuantumArgs, r#"{"id":"q","mode":"box","width":1,"n_levels":4}"#, phys_quantum)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct QuantumArgs {
    /// Id prefix (default `q`): levels `<id>_lv<n>`, curves `<id>_d<n>` / `<id>_f<n>`, readouts `<id>_info`, `<id>_read`, trackers `<id>_b`, `<id>_p`, `<id>_t`, `<id>_j`.
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `box` (default), `barrier`, `packet` or `hydrogen`.
    pub mode: Option<String>,
    /// Particle mass in electron masses (default 1; box, barrier, packet).
    pub mass: Option<f64>,
    /// Parts to draw (see the tool description for each mode; default: all of them except box `psi`).
    pub show: Option<Vec<String>>,
    /// Picture size: a scale 0.3 to 2.5 of the default area, or `[width, height]` in world units (centred).
    pub size: Option<crate::tools::physics::SizeArg>,
    /// Picture rectangle `[x0, y0, x1, y1]` in world units (instead of `size`).
    pub rect: Option<[f64; 4]>,
    /// Main colour as `#rrggbb` or a palette name: probability curves, barrier (default #58c4dd).
    pub color: Option<String>,
    /// Second colour: wavefunction / wave / photon (default #ffd166; hydrogen: the photon colour from its wavelength).
    pub color2: Option<String>,
    /// Box: width L of the well in nm (default 1).
    pub width: Option<f64>,
    /// Box, hydrogen: number of levels drawn (box 1 to 8, default 4; hydrogen 2 to 10, default 5).
    pub n_levels: Option<u32>,
    /// Box: the levels n that get probability curves (default all drawn levels).
    pub levels: Option<Vec<u32>>,
    /// Barrier: barrier height V0 in eV (default 1).
    pub v0: Option<f64>,
    /// Barrier: particle energy in eV, 0 < energy < v0 (default 0.6 v0).
    pub energy: Option<f64>,
    /// Barrier: barrier width a in nm (default 0.5).
    pub barrier_width: Option<f64>,
    /// Barrier: wave oscillations over the run (default 2).
    pub cycles: Option<f64>,
    /// Packet: initial standard deviation sigma0 in nm (default 0.5).
    pub sigma0: Option<f64>,
    /// Packet: packet speed in nm/fs (default: it crosses 35% of the picture).
    pub speed: Option<f64>,
    /// Packet: time covered in fs (default three spreading times 2 m sigma0^2 / hbar).
    pub time_span: Option<f64>,
    /// Hydrogen: starting level of the transition (default 3).
    pub n_from: Option<u32>,
    /// Hydrogen: final level of the transition (default 2).
    pub n_to: Option<u32>,
    /// Seconds the picture stays (default 8).
    pub duration: Option<f64>,
    /// Fade every object this tool created out over 0.45 s, ending when the duration ends (default false).
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline); the animation starts 0.8 s later.
    pub start: Option<f64>,
    /// `2.5d` (default, inherits the world's `style`): a raised dark panel under the picture, glowing curves and walls, lit electron. `flat` is the plain lines and dots.
    pub style: Option<String>,
}

const C_PROB: &str = "#58c4dd";
const C_WAVE: &str = "#ffd166";
const LBL_PX: f64 = 28.0;

fn q(x: f64) -> String {
    format!("({})", n(x))
}

fn add(d: &mut crate::session::Doc, created: &mut Vec<String>, v: Value, start: f64, dur: f64, fade: bool) -> Result<()> {
    let id = v["id"].as_str().unwrap_or_default().to_string();
    fresh_check(d, &id)?;
    put(d, v);
    reveal(d, &id, start, dur, fade);
    created.push(id);
    Ok(())
}

fn dashed(mut v: Value) -> Value {
    v["dash"] = json!([6, 5]);
    v
}

/// Spread label positions (pixels) so neighbours are at least `gap` apart: `up` pushes upward from the first, else downward.
fn spread(ys: &[f64], gap: f64, up: bool) -> Vec<f64> {
    let mut out = ys.to_vec();
    if up {
        for i in 1..out.len() {
            out[i] = out[i].max(out[i - 1] + gap);
        }
    } else {
        for i in (0..out.len().saturating_sub(1)).rev() {
            out[i] = out[i].min(out[i + 1] - gap);
        }
    }
    out
}

fn mass_text(me: f64) -> String {
    if (me - 1.0).abs() < 1e-9 {
        "electron".into()
    } else {
        format!("m = {} electron masses", n(me))
    }
}

fn phys_quantum(s: &mut Session, a: QuantumArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "q".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let mode = a.mode.clone().unwrap_or_else(|| "box".into());
    let allowed: &[&str] = match mode.as_str() {
        "box" => &["levels", "labels", "density", "psi", "readout"],
        "barrier" => &["barrier", "wave", "energy", "labels", "readout"],
        "packet" => &["density", "ghost", "sigma", "readout"],
        "hydrogen" => &["levels", "labels", "arrow", "continuum", "readout"],
        _ => return Err(ToolError(format!("unknown mode `{mode}` (box, barrier, packet or hydrogen)"))),
    };
    let default_show: Vec<&str> = if mode == "box" { vec!["levels", "labels", "density", "readout"] } else { allowed.to_vec() };
    let show: Vec<String> = match &a.show {
        Some(v) => {
            for x in v {
                if !allowed.contains(&x.as_str()) {
                    return Err(ToolError(format!("show `{x}` does not belong to mode `{mode}` (choose from {})", allowed.join(", "))));
                }
            }
            v.clone()
        }
        None => default_show.iter().map(|x| x.to_string()).collect(),
    };
    let has = |k: &str| show.iter().any(|x| x == k);
    let bad = |cond: bool, what: &str, m: &str| -> Result<()> {
        if cond {
            Err(ToolError(format!("{what} belongs to mode `{m}`")))
        } else {
            Ok(())
        }
    };
    bad(mode != "box" && (a.width.is_some() || a.levels.is_some()), "`width` and `levels`", "box")?;
    bad(!["box", "hydrogen"].contains(&mode.as_str()) && a.n_levels.is_some(), "`n_levels`", "box or hydrogen")?;
    bad(mode != "barrier" && (a.v0.is_some() || a.energy.is_some() || a.barrier_width.is_some() || a.cycles.is_some()), "`v0`, `energy`, `barrier_width` and `cycles`", "barrier")?;
    bad(mode != "packet" && (a.sigma0.is_some() || a.speed.is_some() || a.time_span.is_some()), "`sigma0`, `speed` and `time_span`", "packet")?;
    bad(mode != "hydrogen" && (a.n_from.is_some() || a.n_to.is_some()), "`n_from` and `n_to`", "hydrogen")?;
    bad(mode == "hydrogen" && a.mass.is_some(), "`mass`", "box, barrier or packet")?;
    if a.size.is_some() && a.rect.is_some() {
        return Err(ToolError("give `size` or `rect`, not both".into()));
    }
    let dur = a.duration.unwrap_or(8.0);
    check_pos(dur, "duration")?;
    let me = a.mass.unwrap_or(1.0);
    check_pos(me, "mass")?;
    let m = me * M_ELECTRON;
    let mut created: Vec<String> = vec![];
    let mut data = json!({});
    s.edit(|d| {
        let col1 = color_of(&a.color, d, C_PROB)?;
        let col2 = color_of(&a.color2, d, C_WAVE)?;
        let w = get_world(d, &wid)?;
        let (xw, yh) = (w.x[1] - w.x[0], w.y[1] - w.y[0]);
        let free = [w.x[0], w.y[0], w.x[1], w.y[1]];
        let base = [w.x[0] + 0.03 * xw, w.y[0] + 0.04 * yh, w.x[1] - 0.03 * xw, w.y[1] - 0.04 * yh];
        let reg = match a.rect {
            Some(r) => {
                if !(r[2] > r[0] && r[3] > r[1]) || r[0] < free[0] - 1e-9 || r[2] > free[2] + 1e-9 || r[1] < free[1] - 1e-9 || r[3] > free[3] + 1e-9 {
                    return Err(ToolError("`rect` must be [x0, y0, x1, y1] inside the world".into()));
                }
                r
            }
            None => size_area(base, free, a.size)?,
        };
        let rw = reg[2] - reg[0];
        let px = |p: f64| p / w.sy; // pixels to world y units
        let pxx = |p: f64| p / w.sx;
        let start = default_start(d, a.start);
        let t0 = start + 0.8;
        let t_end = start + dur;
        let (pb, pt) = (reg[1] + px(34.0), reg[3] - px(78.0)); // plot bottom and top
        if pt - pb < px(120.0) {
            return Err(ToolError("the picture is too small: make `size` or `rect` larger".into()));
        }
        let ph = pt - pb;
        let mut cr: Vec<String> = vec![];
        let look = is_25d(&w, &a.style)?;
        if look {
            put_plate_rect(d, &format!("plate_{id}"), &wid, &w, [(reg[0] - pxx(12.0)).max(w.x[0]), (reg[1] - px(10.0)).max(w.y[0]), (reg[2] + pxx(12.0)).min(w.x[1]), (reg[3] + px(14.0)).min(w.y[1])], start, &mut cr)?;
        }
        let tr_b = format!("{id}_b");
        let info_at = p2(reg[0] + 0.01 * rw, reg[3] - px(18.0));
        let read_at = p2(reg[0] + 0.01 * rw, reg[3] - px(50.0));
        match mode.as_str() {
            // ------------------------------------------------------------------ box
            "box" => {
                let l = a.width.unwrap_or(1.0);
                check_pos(l, "width")?;
                let nlev = a.n_levels.unwrap_or(4);
                if !(1..=8).contains(&nlev) {
                    return Err(ToolError("n_levels is 1 to 8".into()));
                }
                let sel: Vec<u32> = match &a.levels {
                    Some(v) => {
                        if v.is_empty() || v.iter().any(|k| *k < 1 || *k > nlev) {
                            return Err(ToolError(format!("`levels` are numbers from 1 to n_levels ({nlev})")));
                        }
                        let mut v = v.clone();
                        v.sort_unstable();
                        v.dedup();
                        v
                    }
                    None => (1..=nlev).collect(),
                };
                let e: Vec<f64> = (1..=nlev).map(|k| box_energy_ev(k, l, m)).collect();
                let e1 = e[0];
                let e_top = (1.15 * e[nlev as usize - 1]).max(e[nlev as usize - 1] + 3.2 * e1);
                let yof = |en: f64| pb + en / e_top * ph;
                let (x0w, x1w) = (reg[0] + 0.08 * rw, reg[0] + 0.62 * rw);
                let ww = x1w - x0w;
                let amp = 0.8 * 3.0 * e1 / e_top * ph;
                for k in ["floor", "wall_l", "wall_r", "len"] {
                    fresh_check(d, &format!("{id}_{k}"))?;
                }
                let wallc = "#dfe6ee";
                add(d, &mut cr, seg_obj(&format!("{id}_wall_l"), &wid, p2(x0w, pb), p2(x0w, pt), wallc, 5.0, false), start, 0.8, true)?;
                add(d, &mut cr, seg_obj(&format!("{id}_wall_r"), &wid, p2(x1w, pb), p2(x1w, pt), wallc, 5.0, false), start, 0.8, true)?;
                add(d, &mut cr, seg_obj(&format!("{id}_floor"), &wid, p2(x0w - pxx(14.0), pb), p2(x1w + pxx(14.0), pb), wallc, 5.0, false), start, 0.8, true)?;
                add(d, &mut cr, text_obj(&format!("{id}_len"), &wid, &format!("L = {} nm", n(l)), p2((x0w + x1w) / 2.0, pb - px(26.0)), 22.0, C_MUTED, "center"), start, 0.8, false)?;
                add(d, &mut cr, text_obj(&format!("{id}_info"), &wid, &format!("Infinite square well, {}", mass_text(me)), info_at.clone(), 24.0, C_TEXT, "left"), start, 0.8, false)?;
                if has("readout") {
                    let txt = format!("E_n = n^2 h^2 / (8 m L^2),  E_1 = {} eV", n(r4(e1)));
                    add(d, &mut cr, text_obj(&format!("{id}_read"), &wid, &txt, read_at.clone(), 22.0, col2.as_str(), "left"), start, 0.8, false)?;
                }
                if has("levels") {
                    for k in 1..=nlev {
                        let y = yof(e[k as usize - 1]);
                        add(d, &mut cr, seg_obj(&format!("{id}_lv{k}"), &wid, p2(x0w, y), p2(x1w, y), C_MUTED, 3.0, false), start, 0.8, true)?;
                    }
                }
                if has("labels") {
                    let ys: Vec<f64> = e.iter().map(|en| yof(*en) / px(1.0)).collect();
                    let ys = spread(&ys, LBL_PX, true);
                    for k in 1..=nlev {
                        let txt = format!("n={k} {} eV", n(r4(e[k as usize - 1]).max(0.0)));
                        let txt = if e[k as usize - 1] >= 100.0 { format!("n={k} {:.0} eV", e[k as usize - 1]) } else if e[k as usize - 1] >= 10.0 { format!("n={k} {:.1} eV", e[k as usize - 1]) } else if e[k as usize - 1] >= 1.0 { format!("n={k} {:.2} eV", e[k as usize - 1]) } else { txt };
                        let (y_true, y_lab) = (yof(e[k as usize - 1]), ys[k as usize - 1] * px(1.0));
                        if (y_true - y_lab).abs() > px(3.0) {
                            let pts = json!([[n(x1w + pxx(3.0)), n(y_true)], [n(x1w + pxx(18.0)), n(y_lab)]]);
                            add(d, &mut cr, json!({"id": format!("{id}_ld{k}"), "label": "label leader", "type": "polyline", "on": wid, "closed": false, "color": C_MUTED, "width": 1.5, "points": pts}), start, 0.8, true)?;
                        }
                        add(d, &mut cr, text_obj(&format!("{id}_lbl{k}"), &wid, &txt, p2(x1w + pxx(26.0), y_lab), 22.0, C_TEXT, "left"), start, 0.8, false)?;
                    }
                }
                ensure_tracker(d, &tr_b, 0.0)?;
                for (i, k) in sel.iter().enumerate() {
                    let y = yof(e[*k as usize - 1]);
                    let fac = format!("clamp({tr_b}-{i},0,1)");
                    let kk = *k as f64 * PI / ww;
                    let sn = format!("sin({}*(x-{}))", n(kk), q(x0w));
                    if has("density") {
                        let ex = format!("{}+{fac}*{}*({sn})^2", n(y), n(amp));
                        add(d, &mut cr, json!({"id": format!("{id}_d{k}"), "label": format!("probability density, n = {k}"), "type": "graph", "on": wid, "expr": ex, "x_range": [n(x0w), n(x1w)], "color": col1, "width": 4}), start, 0.8, true)?;
                    }
                    if has("psi") {
                        let ex = format!("{}+{fac}*{}*{sn}", n(y), n(0.3 * amp));
                        add(d, &mut cr, json!({"id": format!("{id}_f{k}"), "label": format!("wavefunction, n = {k}"), "type": "graph", "on": wid, "expr": ex, "x_range": [n(x0w), n(x1w)], "color": col2, "width": 3}), start, 0.8, true)?;
                    }
                }
                if has("density") || has("psi") {
                    let dt = (0.9 * sel.len() as f64 + 0.3).min((dur - 0.8).max(0.2));
                    tween(d, &tr_b, 0.0, sel.len() as f64, t0, dt)?;
                }
                data = json!({"mode": "box", "width_nm": l, "mass_me": me, "levels_ev": e.iter().map(|v| r6(*v)).collect::<Vec<_>>(), "curve_levels": sel,
                    "e1_ev": r6(e1), "region": reg, "start": start, "end": r3(t_end)});
            }
            // ------------------------------------------------------------------ barrier
            "barrier" => {
                let v0 = a.v0.unwrap_or(1.0);
                check_pos(v0, "v0")?;
                let en = a.energy.unwrap_or(0.6 * v0);
                if !(en.is_finite() && en > 0.0 && en < v0) {
                    return Err(ToolError("energy must be above 0 and below v0 (tunnelling: the particle is below the barrier top)".into()));
                }
                let bwid = a.barrier_width.unwrap_or(0.5);
                check_pos(bwid, "barrier_width")?;
                let cycles = a.cycles.unwrap_or(2.0);
                check_pos(cycles, "cycles")?;
                let bw = barrier_wave(en, v0, bwid, m);
                let t_ex = barrier_transmission(en, v0, bwid, m);
                let lam = TAU / bw.k;
                let (s_l, s_r) = (2.0 * lam, 1.2 * lam);
                let w_nm = s_l + bwid + s_r;
                let (px0, px1) = (reg[0] + 0.2 * rw, reg[2] - 0.01 * rw);
                let sc = (px1 - px0) / w_nm;
                let xo = px0 + s_l * sc;
                let xa = xo + bwid * sc;
                let e_top = 1.45 * v0;
                let yof = |ev: f64| pb + ev / e_top * ph;
                let (y_e, y_v) = (yof(en), yof(v0));
                let ay = 0.11 * ph;
                for k in ["barrier", "pot", "e_line", "e_lbl", "v_lbl", "a_lbl", "info", "read", "read2"] {
                    fresh_check(d, &format!("{id}_{k}"))?;
                }
                add(d, &mut cr, text_obj(&format!("{id}_info"), &wid, &format!("Tunnelling through a barrier, {}", mass_text(me)), info_at.clone(), 24.0, C_TEXT, "left"), start, 0.8, false)?;
                if has("barrier") {
                    let pts = json!([[n(xo), n(pb)], [n(xa), n(pb)], [n(xa), n(y_v)], [n(xo), n(y_v)]]);
                    add(d, &mut cr, json!({"id": format!("{id}_barrier"), "label": "barrier", "type": "polygon", "on": wid, "closed": true, "color": col1, "width": 0, "fill": col1, "fill_opacity": 0.28, "points": pts}), start, 0.8, true)?;
                    let pot = json!([[n(px0), n(pb)], [n(xo), n(pb)], [n(xo), n(y_v)], [n(xa), n(y_v)], [n(xa), n(pb)], [n(px1), n(pb)]]);
                    add(d, &mut cr, json!({"id": format!("{id}_pot"), "label": "potential V(x)", "type": "polyline", "on": wid, "closed": false, "color": col1, "width": 4, "points": pot}), start, 0.8, true)?;
                }
                if has("energy") {
                    add(d, &mut cr, dashed(seg_obj(&format!("{id}_e_line"), &wid, p2(px0, y_e), p2(px1, y_e), C_MUTED, 2.0, false)), start, 0.8, true)?;
                }
                if has("labels") {
                    let (mut ly_e, mut ly_v) = (y_e, y_v);
                    if (ly_v - ly_e).abs() < px(LBL_PX) {
                        ly_v = ly_e + px(LBL_PX);
                    }
                    ly_e = ly_e.min(ly_v - px(LBL_PX));
                    add(d, &mut cr, text_obj(&format!("{id}_e_lbl"), &wid, &format!("E = {} eV", n(r4(en))), p2(reg[0] + 0.01 * rw, ly_e), 22.0, C_MUTED, "left"), start, 0.8, false)?;
                    add(d, &mut cr, text_obj(&format!("{id}_v_lbl"), &wid, &format!("V0 = {} eV", n(r4(v0))), p2(reg[0] + 0.01 * rw, ly_v), 22.0, col1.as_str(), "left"), start, 0.8, false)?;
                    add(d, &mut cr, text_obj(&format!("{id}_a_lbl"), &wid, &format!("a = {} nm", n(r4(bwid))), p2((xo + xa) / 2.0, y_v + px(24.0)), 22.0, col1.as_str(), "center"), start, 0.8, false)?;
                }
                if has("readout") {
                    let pct = 100.0 * t_ex;
                    let ts = if pct >= 10.0 { format!("{pct:.1}") } else if pct >= 0.1 { format!("{pct:.2}") } else { format!("{pct:.3}") };
                    add(d, &mut cr, text_obj(&format!("{id}_read"), &wid, &format!("T = {ts} %   R = {:.1} %", 100.0 - pct), read_at.clone(), 24.0, col2.as_str(), "left"), start, 0.8, false)?;
                    add(d, &mut cr, text_obj(&format!("{id}_read2"), &wid, &format!("decay length inside: {} nm", n(r4(1.0 / bw.kappa))), p2(reg[0] + 0.5 * rw, reg[3] - px(50.0)), 20.0, C_MUTED, "left"), start, 0.8, false)?;
                }
                if has("wave") {
                    let (tr_p, kk) = (format!("{id}_p"), bw.k / sc);
                    ensure_tracker(d, &tr_p, 0.0)?;
                    ensure_tracker(d, &tr_b, 0.0)?;
                    let fac = format!("clamp({tr_b},0,1)");
                    let (cp, sp) = (format!("cos({tr_p})"), format!("sin({tr_p})"));
                    let kap = bw.kappa / sc;
                    let xl = format!("(x-{})", q(xo));
                    let xr = format!("(x-{})", q(xa));
                    let (rr, ri) = (bw.r[0], bw.r[1]);
                    let left = format!("{}+{fac}*{}*(({}*cos({}*{xl})+{}*sin({}*{xl}))*{cp}+(({}*sin({}*{xl})+{}*cos({}*{xl}))*{sp}))", n(y_e), n(ay), n(1.0 + rr), n(kk), n(ri), n(kk), n(1.0 - rr), n(kk), n(ri), n(kk));
                    let mid = format!("{}+{fac}*{}*((({}*exp({}*{xl})+{}*exp(-{}*{xl}))*{cp})+(({}*exp({}*{xl})+{}*exp(-{}*{xl}))*{sp}))", n(y_e), n(ay), n(bw.c[0]), n(kap), n(bw.d[0]), n(kap), n(bw.c[1]), n(kap), n(bw.d[1]), n(kap));
                    let right = format!("{}+{fac}*{}*((({}*cos({}*{xr})-{}*sin({}*{xr}))*{cp})+(({}*sin({}*{xr})+{}*cos({}*{xr}))*{sp}))", n(y_e), n(ay), n(bw.t[0]), n(kk), n(bw.t[1]), n(kk), n(bw.t[0]), n(kk), n(bw.t[1]), n(kk));
                    for (nm, ex, xa0, xa1, lab) in [("wl", left, px0, xo, "wave before the barrier"), ("wm", mid, xo, xa, "wave inside the barrier"), ("wr", right, xa, px1, "transmitted wave")] {
                        add(d, &mut cr, json!({"id": format!("{id}_{nm}"), "label": lab, "type": "graph", "on": wid, "expr": ex, "x_range": [n(xa0), n(xa1)], "color": col2, "width": 4}), start, 0.8, true)?;
                    }
                    tween(d, &tr_b, 0.0, 1.0, t0, 1.2f64.min((dur - 0.8).max(0.2)))?;
                    tween(d, &tr_p, 0.0, TAU * cycles, t0, (dur - 0.8).max(0.2))?;
                }
                data = json!({"mode": "barrier", "v0_ev": v0, "energy_ev": en, "barrier_width_nm": bwid, "mass_me": me, "transmission": t_ex, "reflection": 1.0 - t_ex,
                    "kappa_per_nm": r6(bw.kappa), "k_per_nm": r6(bw.k), "thick_estimate": barrier_transmission_thick(en, v0, bwid, m), "exp_2ka": (-2.0 * bw.kappa * bwid).exp(),
                    "region": reg, "start": start, "end": r3(t_end)});
            }
            // ------------------------------------------------------------------ packet
            "packet" => {
                let s0 = a.sigma0.unwrap_or(0.5);
                check_pos(s0, "sigma0")?;
                let ts = packet_time_scale_fs(s0, m);
                let span = a.time_span.unwrap_or(3.0 * ts);
                check_pos(span, "time_span")?;
                let (px0, px1) = (reg[0] + 0.02 * rw, reg[2] - 0.02 * rw);
                let w_nm = 24.0 * s0;
                let sc = (px1 - px0) / w_nm;
                let x_start_nm = 0.2 * w_nm;
                let v = a.speed.unwrap_or(0.35 * w_nm / span);
                if !v.is_finite() || v < 0.0 {
                    return Err(ToolError("speed must be 0 or more (nm/fs, to the right)".into()));
                }
                let x0w = px0 + x_start_nm * sc;
                let vw = v * sc;
                let s0w = s0 * sc;
                let yb = pb + 0.04 * ph;
                let hamp = 0.82 * (pt - yb);
                let tr_t = format!("{id}_t");
                for k in ["axis", "scale", "scale_lbl", "info", "read", "now", "ghost", "s_lo", "s_hi"] {
                    fresh_check(d, &format!("{id}_{k}"))?;
                }
                ensure_tracker(d, &tr_t, 0.0)?;
                let sig_w = format!("({}*sqrt(1+({tr_t}/{})^2))", n(s0w), n(ts));
                let sig_nm = format!("{}*sqrt(1+({tr_t}/{})^2)", n(s0), n(ts));
                let cen = format!("({}+{}*{tr_t})", n(x0w), n(vw));
                add(d, &mut cr, seg_obj(&format!("{id}_axis"), &wid, p2(px0, yb), p2(px1, yb), "#dfe6ee", 3.0, false), start, 0.8, true)?;
                let bar = nice_step(w_nm / 6.0);
                add(d, &mut cr, seg_obj(&format!("{id}_scale"), &wid, p2(px0, pb - px(10.0)), p2(px0 + bar * sc, pb - px(10.0)), C_MUTED, 4.0, false), start, 0.8, true)?;
                add(d, &mut cr, text_obj(&format!("{id}_scale_lbl"), &wid, &format!("{} nm", n(bar)), p2(px0 + bar * sc + pxx(12.0), pb - px(10.0)), 20.0, C_MUTED, "left"), start, 0.8, false)?;
                add(d, &mut cr, text_obj(&format!("{id}_info"), &wid, &format!("Free Gaussian wave packet, {}", mass_text(me)), info_at.clone(), 24.0, C_TEXT, "left"), start, 0.8, false)?;
                if has("ghost") {
                    let ex = format!("{}+{}*exp(-(x-{})^2/{})", n(yb), n(hamp), q(x0w), n(2.0 * s0w * s0w));
                    add(d, &mut cr, dashed(json!({"id": format!("{id}_ghost"), "label": "initial packet", "type": "graph", "on": wid, "expr": ex, "x_range": [n(px0), n(px1)], "color": C_MUTED, "width": 2})), start, 0.8, true)?;
                }
                if has("density") {
                    let ex = format!("{}+{}*({}/{sig_w})*exp(-(x-{cen})^2/(2*{sig_w}^2))", n(yb), n(hamp), n(s0w));
                    add(d, &mut cr, json!({"id": format!("{id}_now"), "label": "probability density |psi|^2", "type": "graph", "on": wid, "expr": ex, "x_range": [n(px0), n(px1)], "color": col1, "width": 5}), start, 0.8, true)?;
                }
                if has("sigma") {
                    for (nm, sg) in [("s_lo", -1.0), ("s_hi", 1.0)] {
                        let xe = format!("{cen}+({sg})*{sig_w}");
                        let mut o = seg_obj(&format!("{id}_{nm}"), &wid, [xe.clone(), n(yb)], [xe, n(yb + 0.6 * hamp)], col2.as_str(), 2.0, false);
                        o["label"] = json!("one standard deviation from the centre");
                        add(d, &mut cr, dashed(o), start, 0.8, true)?;
                    }
                }
                if has("readout") {
                    let txt = format!("t = {{{tr_t}:.1f}} fs   sigma = {{{sig_nm}:.2f}} nm   (sigma0 = {} nm)", n(s0));
                    crate::tools::text::check_template(d, &txt).map_err(|e| ToolError(format!("internal readout template: {}", e.0)))?;
                    add(d, &mut cr, text_obj(&format!("{id}_read"), &wid, &txt, read_at.clone(), 24.0, col2.as_str(), "left"), start, 0.8, false)?;
                }
                tween(d, &tr_t, 0.0, span, t0, (dur - 0.8).max(0.2))?;
                data = json!({"mode": "packet", "sigma0_nm": s0, "sigma_end_nm": packet_sigma(s0, span, m), "time_scale_fs": ts, "time_span_fs": span, "speed_nm_per_fs": v,
                    "mass_me": me, "width_growth": packet_sigma(s0, span, m) / s0, "t_tracker": tr_t, "region": reg, "start": start, "end": r3(t_end)});
            }
            // ------------------------------------------------------------------ hydrogen
            _ => {
                let nf = a.n_from.unwrap_or(3);
                let nt = a.n_to.unwrap_or(2);
                if nf < 1 || nt < 1 || nf == nt {
                    return Err(ToolError("n_from and n_to are two different levels, 1 or more".into()));
                }
                let nlev = a.n_levels.unwrap_or(5).max(nf.max(nt));
                if !(2..=10).contains(&nlev) {
                    return Err(ToolError("n_levels is 2 to 10 (and at least n_from and n_to)".into()));
                }
                let (e_from, e_to) = (hydrogen_energy(nf), hydrogen_energy(nt));
                let de = hydrogen_photon_ev(nf, nt);
                let lam = photon_wavelength_nm(de);
                let emit = nf > nt;
                let (x0w, x1w) = (reg[0] + 0.06 * rw, reg[0] + 0.62 * rw);
                let yof = |ev: f64| pb + (ev + RYDBERG_EV) / RYDBERG_EV * 0.68 * ph;
                for k in ["info", "read", "arrow", "arrow_lbl", "dot", "cont", "cont_lbl"] {
                    fresh_check(d, &format!("{id}_{k}"))?;
                }
                add(d, &mut cr, text_obj(&format!("{id}_info"), &wid, &format!("Hydrogen energy levels, transition n={nf} to n={nt}"), info_at.clone(), 24.0, C_TEXT, "left"), start, 0.8, false)?;
                let pcol = a.color2.as_ref().map(|_| col2.clone()).unwrap_or_else(|| wavelength_color(lam));
                if has("readout") {
                    let txt = format!("photon {}: {:.2} eV, wavelength {:.0} nm", if emit { "emitted" } else { "absorbed" }, de, lam);
                    add(d, &mut cr, text_obj(&format!("{id}_read"), &wid, &txt, read_at.clone(), 24.0, pcol.as_str(), "left"), start, 0.8, false)?;
                }
                let es: Vec<f64> = (1..=nlev).map(hydrogen_energy).collect();
                // label heights (pixels), spread upward from the bottom so crowded top levels fan out; the last is the 0 eV label
                let sp: Vec<f64> = {
                    let mut ys: Vec<f64> = es.iter().map(|ev| yof(*ev) / px(1.0)).collect();
                    ys.push(yof(0.0) / px(1.0));
                    spread(&ys, LBL_PX, true)
                };
                if has("continuum") {
                    let y = yof(0.0);
                    add(d, &mut cr, dashed(seg_obj(&format!("{id}_cont"), &wid, p2(x0w, y), p2(x1w, y), C_MUTED, 2.0, false)), start, 0.8, true)?;
                    let y_lab = if has("labels") { sp[nlev as usize] * px(1.0) } else { y };
                    if (y - y_lab).abs() > px(3.0) {
                        let pts = json!([[n(x1w + pxx(3.0)), n(y)], [n(x1w + pxx(18.0)), n(y_lab)]]);
                        add(d, &mut cr, json!({"id": format!("{id}_ld0"), "label": "label leader", "type": "polyline", "on": wid, "closed": false, "color": C_MUTED, "width": 1.5, "points": pts}), start, 0.8, true)?;
                    }
                    add(d, &mut cr, text_obj(&format!("{id}_cont_lbl"), &wid, "0 eV (free)", p2(x1w + pxx(26.0), y_lab), 22.0, C_MUTED, "left"), start, 0.8, false)?;
                }
                if has("levels") {
                    for k in 1..=nlev {
                        let y = yof(es[k as usize - 1]);
                        let c = if k == nf || k == nt { "#e8eaed" } else { C_MUTED };
                        add(d, &mut cr, seg_obj(&format!("{id}_lv{k}"), &wid, p2(x0w, y), p2(x1w, y), c, 3.0, false), start, 0.8, true)?;
                    }
                }
                if has("labels") {
                    for k in 1..=nlev {
                        let txt = format!("n={k} {:.2} eV", es[k as usize - 1]);
                        let (y_true, y_lab) = (yof(es[k as usize - 1]), sp[k as usize - 1] * px(1.0));
                        if (y_true - y_lab).abs() > px(3.0) {
                            let pts = json!([[n(x1w + pxx(3.0)), n(y_true)], [n(x1w + pxx(18.0)), n(y_lab)]]);
                            add(d, &mut cr, json!({"id": format!("{id}_ld{k}"), "label": "label leader", "type": "polyline", "on": wid, "closed": false, "color": C_MUTED, "width": 1.5, "points": pts}), start, 0.8, true)?;
                        }
                        add(d, &mut cr, text_obj(&format!("{id}_lbl{k}"), &wid, &txt, p2(x1w + pxx(26.0), y_lab), 22.0, C_TEXT, "left"), start, 0.8, false)?;
                    }
                }
                if has("arrow") {
                    let xa = x0w + 0.35 * (x1w - x0w);
                    let (ya, yb2) = (yof(e_from), yof(e_to));
                    let mut o = seg_obj(&format!("{id}_arrow"), &wid, p2(xa, ya), p2(xa, yb2), pcol.as_str(), 6.0, true);
                    o["label"] = json!("transition");
                    // a short arrow (crowded levels) cannot hold its label between the two lines: put it just under both
                    let y_arrow_lbl = if (ya - yb2).abs() < px(40.0) { ya.min(yb2) - px(24.0) } else { (ya + yb2) / 2.0 };
                    add(d, &mut cr, o, start, 0.8, true)?;
                    add(d, &mut cr, text_obj(&format!("{id}_arrow_lbl"), &wid, &format!("{:.0} nm", lam), p2(xa + pxx(16.0), y_arrow_lbl), 22.0, pcol.as_str(), "left"), start, 0.8, false)?;
                    let tj = format!("{id}_j");
                    ensure_tracker(d, &tj, 0.0)?;
                    let xd = x0w + 0.7 * (x1w - x0w);
                    let ey = format!("{}+({})*clamp({tj},0,1)", n(ya), n(yb2 - ya));
                    add(d, &mut cr, json!({"id": format!("{id}_dot"), "label": "electron", "type": "point", "on": wid, "x": n(xd), "y": ey, "radius": 10, "color": C_BODY}), start, 0.8, true)?;
                    tween(d, &tj, 0.0, 1.0, t0 + 0.2 * (dur - 0.8), (0.4 * (dur - 0.8)).max(0.2))?;
                }
                data = json!({"mode": "hydrogen", "levels_ev": es.iter().map(|v| r6(*v)).collect::<Vec<_>>(), "n_from": nf, "n_to": nt, "photon_ev": r6(de),
                    "wavelength_nm": r6(lam), "emission": emit, "region": reg, "start": start, "end": r3(t_end)});
            }
        }
        if look {
            auto_look(d, &cr, &[]);
        }
        created = cr;
        if a.fade_out.unwrap_or(false) {
            let fo = fade_created(d, &created, &wid, t_end);
            data["fade_out_at"] = json!(fo);
            data["chain_start"] = json!(r3(fo + 0.15));
        }
        Ok(())
    })?;
    let summary = format!("quantum `{id}` ({mode}): {} objects", created.len());
    Ok(Outcome::new(summary).created(created).data(data))
}
