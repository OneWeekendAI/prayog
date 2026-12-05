//! Physics toolset: `phys_coupled`. Two pictures built on the Phase 1 solver (`crate::physics::solver`, the same RK4
//! presets as `phys_solve`'s `coupled_masses` and `double_pendulum`; nothing is re-derived here):
//! - `modes`: two equal masses between walls on three equal springs, started in normal mode 1 (in phase, w1 = sqrt(k/m)),
//!   normal mode 2 (anti-phase, w2 = sqrt(3k/m)) or a beat mix, with an x(t) graph for each mass drawn in sync;
//! - `double_pendulum`: two double pendulums whose first angles differ by `delta`, a fading trail behind each tip and a
//!   graph of the angle difference against time that shows chaos (growth) or its absence (staying small).
//!
//! Everything exists at the first frame when `start` is 0; the motion begins 0.8 s after `start`, one simulated second
//! per second. Positions are trackers from `phys_solve`'s keyframe writer, so bodies, springs and rods follow them.
use super::build::n;
use super::look25;
use super::physics::*;
use super::physics_look::{is_25d, put_block_shadow, put_solid_wall, set_style, solid_block, sphere_body, P_SHADOW};
use super::physics_rays::p2;
use super::physics_solve::{body, emit, shift, track, trk, zigzag};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::solver::*;
use crate::physics::{interp, sample_trace, upward_zero_crossings};
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use crate::types::Coord;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_coupled", "physics", 2, "Coupled oscillators and chaos, drawn from the Phase 1 solver. `mode` `modes` (default): two equal masses `m` between walls on three equal springs `k`, started in normal mode 1 (`start_mode` `in_phase`, w1 = sqrt(k/m)), normal mode 2 (`anti_phase`, w2 = sqrt(3k/m)) or a `beat` mix; the masses are drawn big on a line with zig-zag springs and an x(t) graph per mass is drawn in sync; readouts give w1 and w2 in rad/s. `double_pendulum`: two double pendulums (rods `l1`, `l2` m, release angles `theta1`, `theta2` in degrees, default about 114.6) whose first angles differ by `delta` rad (default 0.001), each in its own colour with a fading trail behind the tip, a graph of the angle difference against time (`graph_scale` `log`, default, or `linear`) that shows the divergence, and an energy-conservation readout. Options: `size` (scale 0.3 to 2.5 or [w, h] world units) or `rect` [x0, y0, x1, y1] world units, `color` and `color2` (mass 1 / pendulum A and mass 2 / pendulum B), `duration` (simulated seconds, default 8, played in real time), `fade_out`, `show_graph` (default true), `start`, `id`, `world`, `amp` (modes: start displacement in m, default 1), `g`. Returns the omegas (modes), measured frequency, energy drift, divergence ratio and the end time.", CoupledArgs, r#"{"id":"cm","mode":"modes","start_mode":"in_phase","k":4,"m":1}"#, phys_coupled)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CoupledArgs {
    /// Id prefix (default `cm`): masses `<id>_m1`, `<id>_m2`, springs `<id>_spring1..3`, graphs `<id>_g1`, `<id>_g2` (modes); rods `<id>_ra1`, `<id>_ra2`, `<id>_rb1`, `<id>_rb2`, bobs `<id>_a1`, `<id>_a2`, `<id>_b1`, `<id>_b2`, trails `<id>_ta<i>`, `<id>_tb<i>`, graph `<id>_g` (double pendulum); readouts `<id>_info`, `<id>_r1`, `<id>_r2`, `<id>_r3`; trackers `<id>_t`, `<id>_<body>_x|y`.
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `modes` (default) or `double_pendulum`.
    pub mode: Option<String>,
    /// Picture size: a scale 0.3 to 2.5 of the default area, or `[width, height]` in world units (centred).
    pub size: Option<crate::tools::physics::SizeArg>,
    /// Picture rectangle `[x0, y0, x1, y1]` in world units (instead of `size`).
    pub rect: Option<[f64; 4]>,
    /// Colour of mass 1 / pendulum A as `#rrggbb` or a palette name (default #58c4dd).
    pub color: Option<String>,
    /// Colour of mass 2 / pendulum B (default #ff8a65).
    pub color2: Option<String>,
    /// Simulated seconds, played in real time (default 8).
    pub duration: Option<f64>,
    /// Fade every object this tool created out over 0.45 s, ending when the motion ends (default false).
    pub fade_out: Option<bool>,
    /// Draw the graphs (default true; the picture is centred when they are off).
    pub show_graph: Option<bool>,
    /// Reveal time (default: end of the timeline); the motion starts 0.8 s later.
    pub start: Option<f64>,
    /// Look: `2.5d` (default; inherits the world's `style`) draws the masses as solid extruded blocks on a floor slab with soft shadows, the springs as 3D steel coils, the walls as thick slabs, and in the pendulum mode lit spheres on steel rods with glowing trails and a hub; `flat` draws plain outlines, zig-zag springs and lines (no extra objects).
    pub style: Option<String>,
    // ---- modes
    /// Modes: spring constant of each of the three springs in N/m (default 4).
    pub k: Option<f64>,
    /// Modes: mass of each block in kg (default 1).
    pub m: Option<f64>,
    /// Modes: `in_phase` (default, normal mode 1), `anti_phase` (normal mode 2) or `beat` (mass 1 displaced, mass 2 at rest).
    pub start_mode: Option<String>,
    /// Modes: start displacement in metres (default 1; shown at a fixed scale).
    pub amp: Option<f64>,
    // ---- double pendulum
    /// Double pendulum: upper rod length in metres (default 1).
    pub l1: Option<f64>,
    /// Double pendulum: lower rod length in metres (default 1).
    pub l2: Option<f64>,
    /// Double pendulum: release angle of the upper rod from straight down, degrees (default about 114.6).
    pub theta1: Option<f64>,
    /// Double pendulum: release angle of the lower rod, degrees (default about 114.6).
    pub theta2: Option<f64>,
    /// Double pendulum: how much larger pendulum B's first angle is, radians (default 0.001).
    pub delta: Option<f64>,
    /// Double pendulum: gravity in m/s^2 (default 9.81).
    pub g: Option<f64>,
    /// Double pendulum: `log` (default; log10 of the difference) or `linear` graph of the angle difference.
    pub graph_scale: Option<String>,
    /// Double pendulum: draw the fading tip trails (default true).
    pub trail: Option<bool>,
}

const C_A: &str = "#58c4dd";
const C_B: &str = "#ff8a65";

/// Up to 3 decimals, no trailing zeros.
type Tip = (Vec<(f64, f64)>, Vec<(f64, f64)>);

fn g3(v: f64) -> String {
    f3(v).trim_end_matches('0').trim_end_matches('.').to_string()
}

fn f3(v: f64) -> String {
    format!("{v:.3}")
}

/// The picture rectangle and timing shared by both modes.
struct Fr {
    w: World,
    reg: [f64; 4],
    start: f64,
    t0: f64,
    end: f64,
    c1: String,
    c2: String,
    look: bool,
}

impl Fr {
    /// Pixels to world units, vertical and horizontal.
    fn py(&self, p: f64) -> f64 {
        p / self.w.sy
    }
    fn px(&self, p: f64) -> f64 {
        p / self.w.sx
    }
    /// Canvas x and y of a world point.
    fn cx(&self, x: f64) -> f64 {
        self.w.rect[0] + (x - self.w.x[0]) * self.w.sx
    }
    fn cy(&self, y: f64) -> f64 {
        self.w.rect[1] + (self.w.y[1] - y) * self.w.sy
    }
}

fn frame_of(d: &Doc, a: &CoupledArgs, wid: &str, dur: f64) -> Result<Fr> {
    let c1 = color_of(&a.color, d, C_A)?;
    let c2 = color_of(&a.color2, d, C_B)?;
    let w = get_world(d, wid)?;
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
    let start = default_start(d, a.start);
    let t0 = start + 0.8;
    let look = is_25d(&w, &a.style)?;
    Ok(Fr { w, reg, start, t0, end: t0 + dur, c1, c2, look })
}

fn add(d: &mut Doc, created: &mut Vec<String>, v: Value, start: f64, dur: f64, fade: bool) -> Result<()> {
    let id = v["id"].as_str().unwrap_or_default().to_string();
    fresh_check(d, &id)?;
    put(d, v);
    reveal(d, &id, start, dur, fade);
    created.push(id);
    Ok(())
}

/// One small x(t)-style graph: axes, a curve drawn in chunks in sync with the motion and a dot riding on it.
struct Gr<'a> {
    id: String,
    /// Canvas rectangle `[x, y, w, h]` of the axes.
    rect: [f64; 4],
    tmax: f64,
    /// `[lo, hi, step]` of the vertical axis.
    y: [f64; 3],
    label: &'a str,
    color: &'a str,
    curve: Vec<(f64, f64)>,
    /// Tracker holding the time, and the expression of the dot's height.
    tt: String,
    dot_y: String,
}

fn graph(d: &mut Doc, created: &mut Vec<String>, f: &Fr, wid: &str, g: &Gr) -> Result<()> {
    let gid = g.id.clone();
    let axes = json!({"id": gid, "label": format!("{} graph", g.label), "type": "axes", "x_range": [0, r6(g.tmax), nice_step(g.tmax / 4.0)], "y_range": [r6(g.y[0]), r6(g.y[1]), g.y[2]], "rect": g.rect, "show": true, "tick_format": "decimal", "tick_label_size": 20});
    add(d, created, axes, f.start, 0.6, false)?;
    // the label sits above the axes, at the left edge
    let (lx, ly) = (f.w.x[0] + (g.rect[0] - f.w.rect[0]) / f.w.sx, f.w.y[1] - (g.rect[1] - f.w.rect[1]) / f.w.sy + f.py(14.0));
    add(d, created, text_obj(&format!("{gid}_lbl"), wid, g.label, p2(lx, ly), 20.0, g.color, "left"), f.start, 0.6, false)?;
    // the curve in chunks, each drawn while its stretch of time plays
    let nch = 24usize;
    let pts = sample_trace(&g.curve, nch * 10 + 1);
    let last = pts.len() - 1;
    for j in 0..nch {
        let (i0, i1) = (j * last / nch, (j + 1) * last / nch);
        if i1 <= i0 {
            continue;
        }
        let seg = &pts[i0..=i1];
        let cid = format!("{gid}_c{j}");
        let ptsj: Vec<[String; 2]> = seg.iter().map(|p| [n(p.0), n(p.1)]).collect();
        let poly = json!({"id": cid, "label": "curve", "type": "polyline", "on": gid, "points": ptsj, "closed": false, "color": g.color, "width": 3});
        add(d, created, poly, f.t0 + seg[0].0, (seg[seg.len() - 1].0 - seg[0].0).max(1e-3), false)?;
    }
    let dot = json!({"id": format!("{gid}_dot"), "label": "now", "type": "point", "on": gid, "x": g.tt, "y": g.dot_y, "radius": 6, "color": g.color});
    add(d, created, dot, f.start, 0.5, true)?;
    Ok(())
}

fn phys_coupled(s: &mut Session, a: CoupledArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "cm".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let mode = a.mode.clone().unwrap_or_else(|| "modes".into());
    if !["modes", "double_pendulum"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (modes or double_pendulum)")));
    }
    let bad = |cond: bool, what: &str, m: &str| -> Result<()> {
        if cond {
            Err(ToolError(format!("{what} belongs to mode `{m}`")))
        } else {
            Ok(())
        }
    };
    let pend = mode == "double_pendulum";
    bad(pend && (a.k.is_some() || a.m.is_some() || a.start_mode.is_some() || a.amp.is_some()), "`k`, `m`, `start_mode` and `amp`", "modes")?;
    bad(
        !pend && (a.l1.is_some() || a.l2.is_some() || a.theta1.is_some() || a.theta2.is_some() || a.delta.is_some() || a.g.is_some() || a.graph_scale.is_some() || a.trail.is_some()),
        "`l1`, `l2`, `theta1`, `theta2`, `delta`, `g`, `graph_scale` and `trail`",
        "double_pendulum",
    )?;
    if a.size.is_some() && a.rect.is_some() {
        return Err(ToolError("give `size` or `rect`, not both".into()));
    }
    let dur = a.duration.unwrap_or(8.0);
    check_pos(dur, "duration")?;
    if dur > 120.0 {
        return Err(ToolError("duration is at most 120 simulated seconds".into()));
    }
    let mut created: Vec<String> = vec![];
    let mut data = json!({});
    let mut warns: Vec<String> = vec![];
    let sv = if pend { solve_pendulum(&a, dur)? } else { solve_modes(&a, dur)? };
    s.edit(|d| {
        fresh_check(d, &id)?;
        let f = frame_of(d, &a, &wid, dur)?;
        data = match sv {
            Solved2::Modes(m) => draw_modes(d, &a, &id, &wid, &f, dur, &m, &mut created, &mut warns)?,
            Solved2::Pend(p) => draw_pendulum(d, &a, &id, &wid, &f, dur, &p, &mut created, &mut warns)?,
        };
        data["id"] = json!(id);
        data["mode"] = json!(mode);
        data["start"] = json!(f.start);
        data["motion_starts"] = json!(r3(f.t0));
        data["end"] = json!(r3(f.end));
        if a.fade_out.unwrap_or(false) {
            let fo = fade_created(d, &created, &wid, f.end);
            data["fade_out_at"] = json!(fo);
            data["chain_start"] = json!(r3(fo + 0.15));
        }
        Ok(())
    })?;
    let summary = format!("coupled `{id}` ({mode}): {} objects, ends at t = {} s", created.len(), data["end"]);
    Ok(Outcome::new(summary).created(created).warnings(warns).data(data))
}

enum Solved2 {
    Modes(ModesSolved),
    Pend(PendSolved),
}

// ---------------------------------------------------------------------------------------------
// modes
// ---------------------------------------------------------------------------------------------

struct ModesSolved {
    p: CoupledParams,
    rows: Trace,
    start_mode: String,
    amp: f64,
    w1: f64,
    w2: f64,
    measured: Option<f64>,
}

fn pos(v: Option<f64>, d: f64, what: &str) -> Result<f64> {
    let x = v.unwrap_or(d);
    check_pos(x, what)?;
    Ok(x)
}

fn solve_modes(a: &CoupledArgs, dur: f64) -> Result<Solved2> {
    let (k, m, amp) = (pos(a.k, 4.0, "k")?, pos(a.m, 1.0, "m")?, pos(a.amp, 1.0, "amp")?);
    let sm = a.start_mode.clone().unwrap_or_else(|| "in_phase".into());
    let (x1, x2) = match sm.as_str() {
        "in_phase" => (amp, amp),
        "anti_phase" => (amp, -amp),
        "beat" => (amp, 0.0),
        _ => return Err(ToolError(format!("unknown start_mode `{sm}` (in_phase, anti_phase or beat)"))),
    };
    let p = CoupledParams { m1: m, m2: m, k1: k, k2: k, k3: k, c: 0.0, x1, x2, v1: 0.0, v2: 0.0 };
    let step = 0.001f64.max(dur / 20000.0);
    let rows = coupled_masses(&p, dur, step);
    if rows.iter().any(|r| r.1.iter().any(|v| !v.is_finite())) {
        return Err(ToolError("the solution became non-finite".into()));
    }
    let x1t: Vec<(f64, f64)> = rows.iter().map(|r| (r.0, r.1[0])).collect();
    let cr = upward_zero_crossings(&x1t);
    // the pure modes are cosines, so zero crossings upward are one period apart
    let measured = if sm != "beat" && cr.len() >= 2 { Some(std::f64::consts::TAU * (cr.len() - 1) as f64 / (cr[cr.len() - 1] - cr[0])) } else { None };
    Ok(Solved2::Modes(ModesSolved { p, rows, start_mode: sm, amp, w1: (k / m).sqrt(), w2: (3.0 * k / m).sqrt(), measured }))
}

#[allow(clippy::too_many_arguments)]
fn draw_modes(d: &mut Doc, a: &CoupledArgs, id: &str, wid: &str, f: &Fr, dur: f64, sv: &ModesSolved, created: &mut Vec<String>, warns: &mut Vec<String>) -> Result<Value> {
    let w = &f.w;
    let (lo, hi) = (f.reg[0], f.reg[2]);
    let (wl, wr) = (lo + f.px(34.0), hi - f.px(34.0));
    let span = wr - wl;
    let sp = span / 3.0;
    let bw = 0.09 * span;
    let bh = body_height_in("block", bw, w);
    let head = 112.0;
    let yc = f.reg[3] - f.py(head + 64.0 + if f.look { 34.0 } else { 0.0 });
    let ym = yc;
    let (e1, e2) = (wl + sp, wl + 2.0 * sp);
    let scale = 0.28 * sp / sv.amp;
    let (c1, c2) = (f.c1.as_str(), f.c2.as_str());
    let kind_txt = match sv.start_mode.as_str() {
        "in_phase" => "first normal mode, masses in phase",
        "anti_phase" => "second normal mode, masses in anti-phase",
        _ => "beat, a mix of both modes (left mass pulled, right at rest)",
    };
    // readouts
    let rx = lo + 0.01 * (hi - lo);
    let top = f.reg[3];
    add(d, created, text_obj(&format!("{id}_info"), wid, &format!("Coupled masses, {kind_txt}"), p2(rx, top - f.py(16.0)), 22.0, C_TEXT, "left"), f.start, 0.8, false)?;
    add(d, created, text_obj(&format!("{id}_r1"), wid, &format!("w1 = sqrt(k/m) = {} rad/s   (in phase)", f3(sv.w1)), p2(rx, top - f.py(46.0)), 20.0, c1, "left"), f.start, 0.8, false)?;
    add(d, created, text_obj(&format!("{id}_r2"), wid, &format!("w2 = sqrt3 * sqrt(k/m) = {} rad/s   (anti-phase)", f3(sv.w2)), p2(rx, top - f.py(74.0)), 20.0, c2, "left"), f.start, 0.8, false)?;
    let tail = if sv.start_mode == "beat" { format!(", beat period {} s", f3(std::f64::consts::TAU / (sv.w2 - sv.w1))) } else { String::new() };
    add(d, created, text_obj(&format!("{id}_r3"), wid, &format!("k = {} N/m (three equal springs), m = {} kg{tail}", g3(sv.p.k1), g3(sv.p.m1)), p2(rx, top - f.py(100.0)), 20.0, C_MUTED, "left"), f.start, 0.8, false)?;
    // tracks: displaced positions in world units
    let mut t1 = track("m1", &sv.rows, &|s| [s[0], 0.0, 0.0, 0.0]);
    let mut t2 = track("m2", &sv.rows, &|s| [s[1], 0.0, 0.0, 0.0]);
    for (tr, e) in [(&mut t1, e1), (&mut t2, e2)] {
        for v in tr.v[0].iter_mut() {
            *v *= scale;
        }
        shift(tr, e, ym);
    }
    let (names, nk) = emit(d, id, &[t1, t2], f.t0, 1.0, 500)?;
    let (x1, x2) = (trk(id, "m1", "x"), trk(id, "m2", "x"));
    // walls, equilibrium ticks, springs, masses
    let half_h = f.py(44.0);
    let px = look25::Px { sx: w.sx, sy: w.sy };
    // 2.5D: the blocks stand mid-way on the floor slab's top plane; the slab's front edge is half its depth lower
    let (fdepth, base) = (120.0, yc - bh / 2.0);
    let floor_front = base - px.y(look25::OBL_DY * fdepth * 0.5);
    if f.look {
        for p in look25::put_all(d, look25::solid_box(&format!("{id}_floor_box"), wid, px, (wl + wr) / 2.0, floor_front - px.y(16.0), (wr - wl) * w.sx + 34.0, 16.0, fdepth, "#7d6b5d"))? {
            reveal(d, &p, f.start, 0.5, false);
            created.push(p);
        }
    }
    for (nm, xw) in [("wall_l", wl), ("wall_r", wr)] {
        if f.look {
            put_solid_wall(d, &format!("{id}_{nm}_slab"), wid, w, xw, floor_front, half_h * w.sy * 2.0 + 20.0, f.start, created)?;
            // a bright edge on the wall's lit front-left corner
            let mut o = seg_obj(&format!("{id}_{nm}"), wid, p2(xw - f.px(17.0), floor_front), p2(xw - f.px(17.0), floor_front + f.py(half_h * w.sy * 2.0 + 20.0)), "#d9c7b6", 2.0, false);
            o["opacity"] = json!("0.7");
            add(d, created, o, f.start, 0.5, false)?;
        } else {
            add(d, created, seg_obj(&format!("{id}_{nm}"), wid, p2(xw, yc - half_h), p2(xw, yc + half_h), C_GROUND, 6.0, false), f.start, 0.5, false)?;
        }
    }
    if !f.look {
        add(d, created, seg_obj(&format!("{id}_floor"), wid, p2(wl, yc - half_h), p2(wr, yc - half_h), C_GROUND, 3.0, false), f.start, 0.5, false)?;
    }
    for (nm, e) in [("eq1", e1), ("eq2", e2)] {
        let mut o = seg_obj(&format!("{id}_{nm}"), wid, p2(e, yc - half_h + f.py(6.0)), p2(e, yc - half_h + f.py(30.0)), C_MUTED, 2.0, false);
        o["dash"] = json!([4, 4]);
        add(d, created, o, f.start, 0.5, false)?;
    }
    let hb = n(bw / 2.0);
    let inset = if f.look { f.px(17.0) } else { 0.0 };
    let springs = [("spring1", n(wl + inset), format!("({x1})-{hb}")), ("spring2", format!("({x1})+{hb}"), format!("({x2})-{hb}")), ("spring3", format!("({x2})+{hb}"), n(wr - inset))];
    for (nm, a0, a1) in springs {
        let o = format!("{id}_{nm}");
        if f.look {
            for p in look25::put_all(d, look25::spring_coil(&o, wid, px, &a0, &a1, ym, 7, (bh * w.sy * 0.44).clamp(14.0, 46.0)))? {
                reveal(d, &p, f.start, 0.5, false);
                if p != o {
                    created.push(p);
                }
            }
        } else {
            zigzag(d, &o, wid, &a0, &a1, ym, (bh * 0.3).max(f.py(8.0)), 7)?;
            reveal(d, &o, f.start, 0.5, false);
        }
        created.push(o);
    }
    for (nm, x, col, lab) in [("m1", &x1, c1, "m1"), ("m2", &x2, c2, "m2")] {
        let bid = format!("{id}_{nm}");
        if f.look {
            put_block_shadow(d, &format!("{bid}_shadow"), wid, w, x, bw, base, f.start, created)?;
            make_body(d, &BodyArgs { id: bid.clone(), kind: Some("block".into()), world: Some(wid.to_string()), x: Some(Coord::Expr(x.clone())), y: Some(Coord::Num(ym)), size: Some(bw), label: Some(lab.into()), color: Some(col.to_string()), start: Some(f.start), reveal: Some(true), style: Some("none".into()) })?;
            solid_block(d, &bid, wid, w, bw, bh / 2.0, col)?;
        } else {
            body(d, &bid, wid, "block", Coord::Expr(x.clone()), Coord::Num(ym), bw, Some(lab.into()), Some(col.to_string()), f.start)?;
        }
        created.push(bid);
    }
    // graphs
    let tt = format!("{id}_t");
    let mut gdata = json!(null);
    if a.show_graph.unwrap_or(true) {
        let gtop = f.cy(yc) + 82.0;
        let gbot = f.cy(f.reg[1]) - 42.0;
        let gh = gbot - gtop;
        if gh < 110.0 {
            warns.push("no room for the x(t) graphs: make the picture taller or set show_graph:false".into());
        } else {
            let (gx0, gx1) = (f.cx(lo) + 58.0, f.cx(hi) - 14.0);
            let gw = (gx1 - gx0 - 64.0) / 2.0;
            let ya = 1.15 * sv.amp;
            let ystep = nice_step(ya);
            ensure_tracker(d, &tt, 0.0)?;
            tween(d, &tt, 0.0, dur, f.t0, dur)?;
            for (j, (col, lab, e)) in [(c1, "x1 (m) vs t (s)", e1), (c2, "x2 (m) vs t (s)", e2)].into_iter().enumerate() {
                let rect = [gx0 + j as f64 * (gw + 64.0), gtop, gw, gh];
                let curve: Vec<(f64, f64)> = sv.rows.iter().map(|r| (r.0, r.1[j])).collect();
                let xt = if j == 0 { &x1 } else { &x2 };
                let g = Gr { id: format!("{id}_g{}", j + 1), rect, tmax: dur, y: [-ya, ya, ystep], label: lab, color: col, curve, tt: tt.clone(), dot_y: format!("(({xt})-({}))/({})", n(e), n(scale)) };
                graph(d, created, f, wid, &g)?;
            }
            gdata = json!([[gx0, gtop, gw, gh], [gx0 + gw + 64.0, gtop, gw, gh]]);
        }
    }
    Ok(json!({"omega1": r6(sv.w1), "omega2": r6(sv.w2), "mode_freqs": [r6(sv.w1), r6(sv.w2)], "k": sv.p.k1, "m": sv.p.m1, "amp": sv.amp, "start_mode": sv.start_mode,
        "measured_omega": sv.measured.map(r6), "display_scale": r6(scale), "x_eq": [r6(e1), r6(e2)], "keyframes": nk, "trackers": names, "graph_rects": gdata, "region": f.reg}))
}

// ---------------------------------------------------------------------------------------------
// double pendulum
// ---------------------------------------------------------------------------------------------

struct PendSolved {
    p: DoublePendulumParams,
    delta: f64,
    rows_a: Trace,
    rows_b: Trace,
    drift_a: f64,
    drift_b: f64,
    /// `|th1_B - th1_A|` against time.
    diff: Vec<(f64, f64)>,
    ratio: f64,
    log_scale: bool,
}

fn solve_pendulum(a: &CoupledArgs, dur: f64) -> Result<Solved2> {
    let ang = |v: Option<f64>, what: &str| -> Result<f64> {
        let deg = v.unwrap_or_else(|| 2.0f64.to_degrees());
        if !(deg.is_finite() && deg.abs() <= 360.0) {
            return Err(ToolError(format!("{what} is an angle in degrees between -360 and 360")));
        }
        Ok(deg.to_radians())
    };
    let log_scale = match a.graph_scale.as_deref() {
        None | Some("log") => true,
        Some("linear") => false,
        Some(o) => return Err(ToolError(format!("unknown graph_scale `{o}` (log or linear)"))),
    };
    let delta = pos(a.delta, 0.001, "delta")?;
    if delta > 0.5 {
        return Err(ToolError("delta is a small angle in radians (at most 0.5)".into()));
    }
    let p = DoublePendulumParams { l1: pos(a.l1, 1.0, "l1")?, l2: pos(a.l2, 1.0, "l2")?, m1: 1.0, m2: 1.0, g: pos(a.g, 9.81, "g")?, th1: ang(a.theta1, "theta1")?, th2: ang(a.theta2, "theta2")? };
    let pb = DoublePendulumParams { th1: p.th1 + delta, ..p.clone() };
    let step = 0.001f64.max(dur / 20000.0);
    let (rows_a, drift_a) = double_pendulum(&p, dur, step);
    let (rows_b, drift_b) = double_pendulum(&pb, dur, step);
    if rows_a.iter().chain(rows_b.iter()).any(|r| r.1.iter().any(|v| !v.is_finite())) {
        return Err(ToolError("the pendulum solution became non-finite".into()));
    }
    let diff: Vec<(f64, f64)> = rows_a.iter().zip(&rows_b).map(|(ra, rb)| (ra.0, (rb.1[0] - ra.1[0]).abs())).collect();
    let ratio = diff.iter().map(|p| p.1).fold(0.0, f64::max) / delta;
    Ok(Solved2::Pend(PendSolved { p, delta, rows_a, rows_b, drift_a, drift_b, diff, ratio, log_scale }))
}

#[allow(clippy::too_many_arguments)]
fn draw_pendulum(d: &mut Doc, a: &CoupledArgs, id: &str, wid: &str, f: &Fr, dur: f64, sv: &PendSolved, created: &mut Vec<String>, warns: &mut Vec<String>) -> Result<Value> {
    let w = &f.w;
    let p = &sv.p;
    let (lo, hi) = (f.reg[0], f.reg[2]);
    let (rw, rh) = ((hi - lo) * w.sx, (f.reg[3] - f.reg[1]) * w.sy);
    let graph_on = a.show_graph.unwrap_or(true);
    let head = 96.0;
    let panel_w = if graph_on { 0.54 * rw } else { rw };
    let panel_h = rh - head - 8.0;
    if panel_h.min(panel_w) < 200.0 {
        return Err(ToolError("the picture is too small for the pendulums: make `size` or `rect` larger".into()));
    }
    let side = panel_w.min(panel_h);
    let reach_px = side / 2.0 - 12.0;
    let ppm = reach_px / (p.l1 + p.l2);
    let (pcx, pcy) = (lo + f.px(panel_w / 2.0), f.reg[1] + f.py(panel_h / 2.0));
    let (mx, my) = (ppm / w.sx, ppm / w.sy);
    let (ca, cb) = (f.c1.as_str(), f.c2.as_str());
    let top = f.reg[3];
    let rx = lo + 0.01 * (hi - lo);
    let drift = sv.drift_a.max(sv.drift_b);
    add(d, created, text_obj(&format!("{id}_info"), wid, "Double pendulum: two starts, first angle differing by delta", p2(rx, top - f.py(16.0)), 22.0, C_TEXT, "left"), f.start, 0.8, false)?;
    add(d, created, text_obj(&format!("{id}_r1"), wid, &format!("A: theta1 = {} deg   B: theta1 + delta, delta = {} rad", f3(p.th1.to_degrees()), sv.delta), p2(rx, top - f.py(44.0)), 20.0, ca, "left"), f.start, 0.8, false)?;
    add(d, created, text_obj(&format!("{id}_r2"), wid, &format!("energy conserved: max drift {:.1e} %", 100.0 * drift), p2(rx, top - f.py(72.0)), 20.0, cb, "left"), f.start, 0.8, false)?;
    // tracks relative to the pivot, in world units
    let mk = |nm: &str, rows: &Trace, which: usize, p: &DoublePendulumParams| {
        track(nm, rows, &|s| {
            let (x1, y1) = (p.l1 * s[0].sin(), -p.l1 * s[0].cos());
            let (x, y) = if which == 1 { (x1, y1) } else { (x1 + p.l2 * s[1].sin(), y1 - p.l2 * s[1].cos()) };
            [x * mx, y * my, 0.0, 0.0]
        })
    };
    let pb = DoublePendulumParams { th1: p.th1 + sv.delta, ..p.clone() };
    let mut tracks = vec![mk("a1", &sv.rows_a, 1, p), mk("a2", &sv.rows_a, 2, p), mk("b1", &sv.rows_b, 1, &pb), mk("b2", &sv.rows_b, 2, &pb)];
    for tr in tracks.iter_mut() {
        shift(tr, pcx, pcy);
    }
    // the tips, kept for the trails
    let tip = |tr: &super::physics_solve::Track| -> Tip { (tr.t.iter().copied().zip(tr.v[0].iter().copied()).collect(), tr.t.iter().copied().zip(tr.v[1].iter().copied()).collect()) };
    let (tax, tay) = tip(&tracks[1]);
    let (tbx, tby) = tip(&tracks[3]);
    // the graph series
    let (glo, ghi, gstep, gcurve) = if sv.log_scale {
        let c: Vec<(f64, f64)> = sv.diff.iter().map(|q| (q.0, q.1.max(1e-12).log10())).collect();
        let (mn, mxv) = c.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |a, q| (a.0.min(q.1), a.1.max(q.1)));
        let (l, h) = (mn.floor(), (mxv.ceil()).max(mn.floor() + 1.0));
        (l, h, nice_step((h - l) / 5.0).max(1.0), c)
    } else {
        let mxv = sv.diff.iter().map(|q| q.1).fold(0.0, f64::max).max(1e-12);
        let h = nice_step(mxv / 5.0) * (mxv / nice_step(mxv / 5.0)).ceil().max(1.0);
        (0.0, h, nice_step(h / 5.0), sv.diff.clone())
    };
    tracks.push(track("dth", &sv.rows_a, &|_| [0.0; 4]));
    let last = tracks.len() - 1;
    tracks[last].v[0] = gcurve.iter().map(|q| q.1).collect();
    tracks[last].t = gcurve.iter().map(|q| q.0).collect();
    let (names, nk) = emit(d, id, &tracks, f.t0, 1.0, 500)?;
    // ceiling, rods, pivot, bobs
    let ceil_y = pcy; // the pivot is the centre: a small mount, no ceiling
    add(d, created, json!({"id": format!("{id}_pivot"), "label": "pivot", "type": "point", "on": wid, "x": n(pcx), "y": n(ceil_y), "radius": 5, "color": C_MUTED}), f.start, 0.5, true)?;
    let rod = |d: &mut Doc, created: &mut Vec<String>, nm: &str, from: [String; 2], to: [String; 2], col: &str, wd: f64| add(d, created, seg_obj(&format!("{id}_{nm}"), wid, from, to, col, wd, false), f.start, 0.5, false);
    let pv = p2(pcx, pcy);
    let q = |b: &str, _c: &str| [trk(id, b, "x"), trk(id, b, "y")];
    // B first so that A is drawn on top: at the start both coincide and both colours show
    rod(d, created, "rb1", pv.clone(), q("b1", "x"), cb, 5.0)?;
    rod(d, created, "rb2", q("b1", "x"), q("b2", "x"), cb, 5.0)?;
    rod(d, created, "ra1", pv, q("a1", "x"), ca, 3.0)?;
    rod(d, created, "ra2", q("a1", "x"), q("a2", "x"), ca, 3.0)?;
    if f.look {
        for nm in ["rb1", "rb2", "ra1", "ra2"] {
            set_style(d, &format!("{id}_{nm}"), json!({"shadow": {"dx": 3, "dy": 5, "blur": 6, "color": P_SHADOW, "opacity": 0.5}}));
        }
    }
    for (nm, col, px_) in [("b1", cb, 20.0), ("b2", cb, 34.0), ("a1", ca, 12.0), ("a2", ca, 22.0)] {
        let bid = format!("{id}_{nm}");
        if f.look {
            make_body(d, &BodyArgs { id: bid.clone(), kind: Some("ball".into()), world: Some(wid.to_string()), x: Some(Coord::Expr(trk(id, nm, "x"))), y: Some(Coord::Expr(trk(id, nm, "y"))), size: Some(px_ / w.sx), label: None, color: Some(col.to_string()), start: Some(f.start), reveal: Some(true), style: Some("none".into()) })?;
            sphere_body(d, &bid, wid, w, (px_ / 2.0).clamp(5.0, 60.0), col)?;
        } else {
            body(d, &bid, wid, "ball", Coord::Expr(trk(id, nm, "x")), Coord::Expr(trk(id, nm, "y")), px_ / w.sx, None, Some(col.to_string()), f.start)?;
        }
        created.push(bid);
    }
    if f.look {
        // a steel hub over the pivot
        let hub = look25::sphere(&format!("{id}_hub"), wid, look25::Px { sx: w.sx, sy: w.sy }, pcx, pcy, 9.0, "#9fb3d1");
        for o in hub {
            add(d, created, o, f.start, 0.5, true)?;
        }
    }
    // fading trails: short segments of the tip path, each shown when the tip passes and faded out over about a second
    let mut ntrail = 0;
    if a.trail.unwrap_or(true) {
        let dt = 0.08f64.max(dur / 100.0);
        let life = 2.0;
        let count = (dur / dt).floor() as usize;
        for (tag, col, xs, ys) in [("ta", ca, &tax, &tay), ("tb", cb, &tbx, &tby)] {
            for i in 0..count {
                let (t_a, t_b) = (i as f64 * dt, (i + 1) as f64 * dt);
                let sid = format!("{id}_{tag}{i}");
                let (p0, p1) = (p2(interp(xs, t_a), interp(ys, t_a)), p2(interp(xs, t_b), interp(ys, t_b)));
                let ts = f.t0 + t_b;
                let mut o = seg_obj(&sid, wid, p0, p1, col, 4.0, false);
                o["label"] = json!("trail");
                if f.look {
                    o["style"] = json!({"shadow": {"dx": 0, "dy": 0, "blur": 8, "color": col, "opacity": 0.85}});
                }
                add(d, created, o, ts, 0.05, true)?;
                fade_out(d, &sid, ts + 0.05, (f.end - ts - 0.05).clamp(0.2, life));
                ntrail += 1;
            }
        }
    }
    // the difference graph
    let mut gdata = json!(null);
    if graph_on {
        let gx0 = f.cx(lo) + 0.56 * rw + 58.0;
        let gx1 = f.cx(hi) - 14.0;
        let gtop = f.cy(f.reg[3]) + head + 40.0;
        let gbot = f.cy(f.reg[1]) - 50.0;
        if gx1 - gx0 < 160.0 || gbot - gtop < 140.0 {
            warns.push("no room for the angle-difference graph: make the picture larger or set show_graph:false".into());
        } else {
            let tt = format!("{id}_t");
            ensure_tracker(d, &tt, 0.0)?;
            tween(d, &tt, 0.0, dur, f.t0, dur)?;
            let rect = [gx0, gtop, gx1 - gx0, (gbot - gtop).min(0.8 * (gx1 - gx0))];
            let lab = if sv.log_scale { "log10 |theta1 difference| (rad) vs t (s)" } else { "|theta1 difference| (rad) vs t (s)" };
            let g = Gr { id: format!("{id}_g"), rect, tmax: dur, y: [glo, ghi, gstep], label: lab, color: C_TEXT, curve: gcurve, tt, dot_y: trk(id, "dth", "x") };
            graph(d, created, f, wid, &g)?;
            gdata = json!(rect);
        }
    }
    let e0 = p.energy(&sv.rows_a[0].1);
    Ok(json!({"theta1_rad": r6(p.th1), "theta2_rad": r6(p.th2), "delta": sv.delta, "l1": p.l1, "l2": p.l2, "g": p.g, "total_energy": r6(e0),
        "energy_drift": drift, "energy_drift_a": sv.drift_a, "energy_drift_b": sv.drift_b, "divergence_ratio": r6(sv.ratio),
        "final_difference": sv.diff.last().map_or(0.0, |q| q.1), "diverged": sv.ratio > 100.0, "pivot": [pcx, pcy], "metres_scale": [mx, my],
        "trail_segments": ntrail, "keyframes": nk, "trackers": names, "graph_rect": gdata, "region": f.reg}))
}
