//! Physics toolset, part 8: `phys_circuit`. A rectangular DC circuit drawn in a physics world: battery, zig-zag
//! resistors, a bulb whose glow scales with its power, a switch and the current as moving dots. The maths lives in
//! `crate::physics::circuit`. Dot speed is proportional to the branch current: each current has a tracker `q`
//! (charge, C) that grows as `I * t`, and the dots sit at `mod(phase + k q, 1)` along their wire piece.
use super::build::n;
use super::physics::*;
use super::look25::{self, Px};
use super::physics_look::{is_25d, set_style, P_SHADOW};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::circuit::solve;
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_circuit", "physics", 2, "A DC circuit in a world: rectangular loop with a battery (V volts) on the left, resistors drawn as zig-zags (ohm), an optional bulb (glow scales with its power I^2 R) and a switch on the bottom (closed, open, or closing at time `switch_at`). Layouts: `single` (one load), `series` (2 to 4 resistors), `parallel` (two branches between two junctions). Current is shown as dots moving along the wires, speed proportional to the current, none where no current flows and none at all with the switch open. Labels show V, I (A), R (Ohm) and each branch current. Returns v, r_total, i_total, branch_currents[], junctions[{in,out}] (currents into and out of each junction), powers, bulb brightness and the charge trackers (tracker end value / duration = current).", CircuitArgs, r#"{"id":"circ","layout":"parallel","v":9,"resistors":[6,3]}"#, phys_circuit)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CircuitArgs {
    /// Id prefix (default `circ`); parts are `<id>_wire<k>`, `<id>_batt`, `<id>_r1`, `<id>_bulb`, `<id>_switch`, `<id>_dot<k>_<j>`, readouts `<id>_v`, `<id>_i`, `<id>_r`, `<id>_i1` ...
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `single` (one load, default), `series` (2 to 4 resistors) or `parallel` (exactly 2 resistors).
    pub layout: Option<String>,
    /// Battery voltage in volts (default 9).
    pub v: Option<f64>,
    /// Resistances in ohm (default `[6]` single, `[6, 3]` otherwise). `single` uses the first value.
    pub resistors: Option<Vec<f64>>,
    /// Draw the last load as a bulb instead of a zig-zag; its resistance is that resistor's value (default false).
    pub bulb: Option<bool>,
    /// Bulb power at full glow in watts (default 20); glow = min(1, P / rated_power).
    pub rated_power: Option<f64>,
    /// Switch closed at the start (default true). `false` leaves it open for good: 0 A, no moving dots.
    pub switch_closed: Option<bool>,
    /// Time in seconds (timeline time) at which an initially open switch closes; overrides `switch_closed`.
    pub switch_at: Option<f64>,
    /// The loop's rectangle `[x_min, y_min, x_max, y_max]` in metres (default: inset in the world to leave room for labels).
    pub rect: Option<[f64; 4]>,
    /// The loop's size `[width, height]` in metres, centred in the world's loop area (instead of `rect`).
    pub size: Option<[f64; 2]>,
    /// Seconds the current flows in the animation (default 4).
    pub duration: Option<f64>,
    /// Fade every object this tool created out over 0.45 s, ending when the motion ends (default false). The world is kept.
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline); the current starts 0.8 s later.
    pub start: Option<f64>,
    /// `2.5d` (default, or the world's style): a board with depth, a shaded battery cylinder, resistor blocks, copper wires with soft shadow, a glass bulb whose glow follows the current, highlighted charge dots. `flat` is the plain look without style data.
    pub style: Option<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Sw {
    Closed,
    Open,
    Later(f64),
}

struct Ctx {
    id: String,
    wid: String,
    start: f64,
    sw: Sw,
    t_close: f64,
    created: Vec<String>,
}

fn p2(x: f64, y: f64) -> [String; 2] {
    [n(x), n(y)]
}

fn f9(v: f64) -> String {
    let s = format!("{v:.9}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Number for a label: three decimals at most, no trailing zeros.
fn f3(v: f64) -> String {
    n((v * 1000.0).round() / 1000.0)
}

fn inside(w: &World, p: [f64; 2]) -> bool {
    let e = 1e-9;
    p[0] >= w.x[0] - e && p[0] <= w.x[1] + e && p[1] >= w.y[0] - e && p[1] <= w.y[1] + e
}

impl Ctx {
    fn add(&mut self, d: &mut Doc, v: Value, at: f64, fade: bool) -> Result<()> {
        let id = v["id"].as_str().unwrap_or_default().to_string();
        fresh_check(d, &id)?;
        put(d, v);
        reveal(d, &id, at, 0.8, fade);
        self.created.push(id);
        Ok(())
    }
    fn seg(&mut self, d: &mut Doc, name: &str, a: [f64; 2], b: [f64; 2], color: &str, width: f64) -> Result<()> {
        let id = format!("{}_{name}", self.id);
        let v = seg_obj(&id, &self.wid.clone(), p2(a[0], a[1]), p2(b[0], b[1]), color, width, false);
        let s = self.start;
        self.add(d, v, s, false)
    }
    fn text(&mut self, d: &mut Doc, name: &str, text: &str, at: [f64; 2], color: &str, align: &str) -> Result<()> {
        let id = format!("{}_{name}", self.id);
        let v = text_obj(&id, &self.wid.clone(), text, p2(at[0], at[1]), 22.0, color, align);
        let s = self.start;
        self.add(d, v, s, false)
    }
    /// A readout that is `on` while current flows and `off` while the switch is open.
    fn readout(&mut self, d: &mut Doc, name: &str, on: &str, off: &str, at: [f64; 2], color: &str) -> Result<()> {
        let wid = self.wid.clone();
        let id = format!("{}_{name}", self.id);
        match self.sw {
            Sw::Closed => self.text(d, name, on, at, color, "center"),
            Sw::Open => self.text(d, name, off, at, color, "center"),
            Sw::Later(_) => {
                self.text(d, name, off, at, color, "center")?;
                fade_out(d, &id, self.t_close, 0.2);
                let id2 = format!("{id}_on");
                let v = text_obj(&id2, &wid, on, p2(at[0], at[1]), 22.0, color, "center");
                let tc = self.t_close + 0.2;
                self.add(d, v, tc, false)
            }
        }
    }
}

fn ring(c: [f64; 2], r: f64) -> Vec<[String; 2]> {
    (0..24).map(|k| {
        let a = std::f64::consts::TAU * k as f64 / 24.0;
        p2(c[0] + r * a.cos(), c[1] + r * a.sin())
    }).collect()
}

/// Wire piece along which dots move: from `a` to `b`, carrying branch `br` (0 = total).
struct Piece {
    a: [f64; 2],
    b: [f64; 2],
    br: usize,
}

fn phys_circuit(s: &mut Session, a: CircuitArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "circ".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let layout = a.layout.clone().unwrap_or_else(|| "single".into());
    if !["single", "series", "parallel"].contains(&layout.as_str()) {
        return Err(ToolError(format!("unknown layout `{layout}` (single, series or parallel)")));
    }
    let v = a.v.unwrap_or(9.0);
    let rs_in = a.resistors.clone().unwrap_or_else(|| if layout == "single" { vec![6.0] } else { vec![6.0, 3.0] });
    let rs: Vec<f64> = match layout.as_str() {
        "single" => rs_in.iter().take(1).copied().collect(),
        "series" if (2..=4).contains(&rs_in.len()) => rs_in.clone(),
        "parallel" if rs_in.len() == 2 => rs_in.clone(),
        "series" => return Err(ToolError("series needs 2 to 4 resistors".into())),
        _ => return Err(ToolError("parallel needs exactly 2 resistors".into())),
    };
    if rs.is_empty() {
        return Err(ToolError("resistors must not be empty".into()));
    }
    let dur = a.duration.unwrap_or(4.0);
    check_pos(dur, "duration")?;
    let rated = a.rated_power.unwrap_or(20.0);
    check_pos(rated, "rated_power")?;
    let parallel = layout == "parallel";
    let with_bulb = a.bulb.unwrap_or(false);
    let sw = match (a.switch_at, a.switch_closed.unwrap_or(true)) {
        (Some(t), _) if t.is_finite() && t >= 0.0 => Sw::Later(t),
        (Some(_), _) => return Err(ToolError("switch_at must be a time in seconds, 0 or later".into())),
        (None, true) => Sw::Closed,
        (None, false) => Sw::Open,
    };
    // the solved circuit: what flows once the switch is (or stays) closed / open
    let sol = solve(v, &rs, parallel, sw != Sw::Open).map_err(ToolError)?;
    let mut data = json!({});
    let mut created: Vec<String> = vec![];
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let look = is_25d(&w, &a.style)?;
        let (xw, yh) = (w.x[1] - w.x[0], w.y[1] - w.y[0]);
        let start = default_start(d, a.start);
        let t0 = start + 0.8;
        let (vw, vh) = (d.scene.pointer("/viewport/w").and_then(Value::as_f64).unwrap_or(1280.0), d.scene.pointer("/viewport/h").and_then(Value::as_f64).unwrap_or(720.0));
        let look_default = look && a.rect.is_none();
        let area = if look {
            // 2.5D: the board fills the frame whatever the world's own rectangle is: lay the loop out in screen pixels
            let (fx, fy) = (vw / 1280.0, vh / 720.0);
            let (mx, my) = (|p: f64| w.x[0] + (p * fx - w.rect[0]) / w.sx, |p: f64| w.y[1] - (p * fy - w.rect[1]) / w.sy);
            [mx(295.0), my(520.0), mx(1060.0), my(166.0)]
        } else {
            [w.x[0] + 0.2 * xw, w.y[0] + 0.27 * yh, w.x[1] - 0.1 * xw, w.y[1] - 0.2 * yh]
        };
        let r = match (a.rect, a.size) {
            (Some(_), Some(_)) => return Err(ToolError("give `rect` or `size`, not both".into())),
            (Some(r), None) => r,
            (None, Some(sz)) => {
                check_pos(sz[0], "size width")?;
                check_pos(sz[1], "size height")?;
                let (cx, cy) = ((area[0] + area[2]) / 2.0, (area[1] + area[3]) / 2.0);
                [cx - sz[0] / 2.0, cy - sz[1] / 2.0, cx + sz[0] / 2.0, cy + sz[1] / 2.0]
            }
            (None, None) => area,
        };
        if !r.iter().all(|x| x.is_finite()) || r[2] <= r[0] || r[3] <= r[1] {
            return Err(ToolError("rect is [x_min, y_min, x_max, y_max] with max above min".into()));
        }
        if !look_default && (!inside(&w, [r[0], r[1]]) || !inside(&w, [r[2], r[3]])) {
            return Err(ToolError(format!("the circuit does not fit in the world: rect {:?} m is outside x {}..{} m, y {}..{} m", r, n(w.x[0]), n(w.x[1]), n(w.y[0]), n(w.y[1]))));
        }
        let (x0, y0, x1, y1) = (r[0], r[1], r[2], r[3]);
        let (lw, lh) = (x1 - x0, y1 - y0);
        let (xm, ym) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let t_close = if let Sw::Later(t) = sw { t.max(t0) } else { t0 };
        let mut c = Ctx { id: id.clone(), wid: wid.clone(), start, sw, t_close, created: vec![] };
        let (mut wire_c, batt_c, mut res_c) = (C_MUTED, C_BODY, C_FORCE);
        if look {
            wire_c = "#e0a06a";
            res_c = "#ffb88a";
        }
        let flow_at = match sw {
            Sw::Closed => start,
            Sw::Later(_) => t_close,
            Sw::Open => start,
        };
        let flows = sw != Sw::Open;
        let px = |p: f64| p / w.sy;
        // ---- battery on the left edge, + plate on top (current leaves it upwards)
        let spx = Px { sx: w.sx, sy: w.sy };
        let g = if look { 0.075 * lh } else { 0.06 * lh };
        let pl = if look { px(46.0) } else { (0.05 * lw).min(0.5 * lh) };
        let ww = if look { 6.0 } else { 4.0 };
        let mut battery: Vec<String> = vec![];
        let mut plate_c = batt_c;
        if look {
            // the world's floor, axes and scale are not part of this picture: a circuit has no metres to read
            if !look25::axes_needed(false) {
                strip_world_dressing(d, &wid);
            }
            // a raised board under the whole circuit: thick side faces, lit top edge and a drop shadow thrown right and down
            let board = look25::card(&format!("{id}_board"), &wid, spx, x0 - px(205.0), y0 - px(156.0), (lw + px(275.0)) * w.sx, (lh + px(266.0)) * w.sy, 26.0, "#33405f", false);
            for v in board {
                c.add(d, v, start, true)?;
            }
            // the battery: a gold cell standing on the board with a bright terminal cap
            let (bh_px, br_px) = (3.4 * g * w.sy, 0.85 * pl * w.sx);
            let mut parts = look25::solid_cylinder(&format!("{id}_batt"), &wid, spx, x0, ym - 1.7 * g, br_px, bh_px, "#e3b341");
            parts.extend(look25::solid_cylinder(&format!("{id}_batt_cap"), &wid, spx, x0, ym + 1.7 * g, 13.0, 10.0, "#d5dae3"));
            for v in parts {
                battery.push(v["id"].as_str().unwrap_or_default().to_string());
                c.add(d, v, start, true)?;
            }
            plate_c = "#3b2d0c";
        }
        let (kp, km) = if look { (0.62, 0.4) } else { (1.0, 0.55) };
        c.seg(d, "batt_plus", [x0 - kp * pl, ym + g], [x0 + kp * pl, ym + g], plate_c, 5.0)?;
        c.seg(d, "batt_minus", [x0 - km * pl, ym - g], [x0 + km * pl, ym - g], plate_c, 5.0)?;
        battery.extend([format!("{id}_batt_plus"), format!("{id}_batt_minus")]);
        c.text(d, "v", &format!("V = {} V", f3(v)), [x0 - pl - px(14.0), ym], C_BODY, "right")?;
        // ---- switch on the bottom edge
        let sg = if look { (0.06 * lw).min(0.2 * lh) } else { (0.07 * lw).min(0.2 * lh) };
        let (pivot, tip_closed) = ([xm + sg, y0], [xm - sg, y0]);
        let tip_open = [xm + sg - 2.0 * sg * 0.866, y0 + 2.0 * sg * 0.5];
        for (nm, p) in [("sw_a", pivot), ("sw_b", tip_closed)] {
            let idn = format!("{id}_{nm}");
            let v = json!({"id": idn, "label": "switch contact", "type": "point", "on": wid, "x": n(p[0]), "y": n(p[1]), "radius": 6, "color": wire_c});
            c.add(d, v, start, true)?;
        }
        let swid = format!("{id}_switch");
        match sw {
            Sw::Later(_) => {
                let trk = format!("{id}_sw");
                ensure_tracker(d, &trk, 0.0)?;
                let ex = [format!("({})+({})*{trk}", n(tip_open[0]), n(tip_closed[0] - tip_open[0])), format!("({})+({})*{trk}", n(tip_open[1]), n(tip_closed[1] - tip_open[1]))];
                let v = seg_obj(&swid, &wid, p2(pivot[0], pivot[1]), ex, batt_c, 5.0, false);
                c.add(d, v, start, false)?;
                tween(d, &trk, 0.0, 1.0, t_close, 0.4)?;
            }
            _ => {
                let tip = if sw == Sw::Closed { tip_closed } else { tip_open };
                c.seg(d, "switch", pivot, tip, batt_c, 5.0)?;
            }
        }
        let sw_text = match sw {
            Sw::Closed => "switch closed".to_string(),
            Sw::Open => "switch open".to_string(),
            Sw::Later(_) => format!("switch closes at {} s", f3(t_close)),
        };
        let sw_y = if look { y0 - px(40.0) } else { y0 + 2.0 * sg * 0.5 + px(30.0) };
        c.text(d, "sw_lbl", &sw_text, [xm, sw_y], C_TEXT, "center")?;
        // ---- loads: positions along the top rail
        let mut pieces: Vec<Piece> = vec![];
        let mut loads: Vec<(f64, f64)> = vec![]; // centre of each resistor
        let ew;
        let (xa, xb) = (x0 + 0.3 * lw, x0 + 0.75 * lw);
        if parallel {
            ew = 0.55 * (xb - xa);
            let cx = (xa + xb) / 2.0;
            loads = vec![(cx, y1), (cx, ym)];
        } else {
            let slot = lw / rs.len() as f64;
            ew = (0.55 * slot).min(0.35 * lw);
            for k in 0..rs.len() {
                loads.push((x0 + (k as f64 + 0.5) * slot, y1));
            }
        }
        let amp_of = |ewv: f64| (0.12 * ewv).min(0.12 * lh);
        let mut bulb_b = 0.0;
        for (k, &(cx, cy)) in loads.iter().enumerate() {
            let rname = format!("r{}", k + 1);
            let is_bulb = with_bulb && k == rs.len() - 1;
            let amp = amp_of(ew);
            let half_h;
            let col = if is_bulb { C_BODY } else { res_c };
            if is_bulb {
                let rb = if look { (0.3 * ew).min(0.15 * lh) } else { (0.4 * ew).min(0.2 * lh) };
                half_h = rb;
                bulb_b = (sol.power[k] / rated).min(1.0);
                c.seg(d, &format!("{rname}_lead_l"), [cx - ew / 2.0, cy], [cx - rb, cy], wire_c, ww)?;
                c.seg(d, &format!("{rname}_lead_r"), [cx + rb, cy], [cx + ew / 2.0, cy], wire_c, ww)?;
                let bid = format!("{id}_bulb");
                let v = json!({"id": bid, "label": "bulb", "type": "polygon", "on": wid, "closed": true, "color": col, "width": 4, "points": ring([cx, cy], rb)});
                c.add(d, v, start, false)?;
                if look {
                    let on = flows;
                    set_style(d, &bid, json!({"gradient": {"kind": "radial", "stops": if on { ["#fff3c4", "#7a6a3a"] } else { ["#8693a5", "#252d39"] }},
                        "highlight": {"color": "#ffffff", "opacity": 0.5, "width": 2}, "shadow": {"dx": 0, "dy": 6, "blur": 10, "color": P_SHADOW, "opacity": 0.5}}));
                }
                if look {
                    // a glass sphere: key-light glow, specular spot, cool rim
                    let glass = if flows { "#ffd36b" } else { "#8fa6c4" };
                    for v in look25::sphere_overlays(&format!("{id}_bulb"), &wid, spx, cx, cy, rb * w.sx, glass) {
                        c.add(d, v, start, true)?;
                    }
                }
                let d45 = rb * std::f64::consts::FRAC_1_SQRT_2;
                c.seg(d, "bulb_x1", [cx - d45, cy - d45], [cx + d45, cy + d45], col, 3.0)?;
                c.seg(d, "bulb_x2", [cx - d45, cy + d45], [cx + d45, cy - d45], col, 3.0)?;
                if flows {
                    let gid = format!("{id}_glow");
                    let v = json!({"id": gid, "label": "bulb glow", "type": "polygon", "on": wid, "closed": true, "color": col, "width": 0, "fill": col, "fill_opacity": r6(0.12 + 0.88 * bulb_b), "points": ring([cx, cy], rb * 1.0)});
                    c.add(d, v, flow_at, true)?;
                    if look {
                        set_style(d, &gid, json!({"gradient": {"kind": "radial", "stops": ["#ffffff", col]},
                            "shadow": {"dx": 0, "dy": 0, "blur": r6(10.0 + 46.0 * bulb_b), "color": col, "opacity": r6(0.35 + 0.6 * bulb_b)}}));
                    }
                }
            } else {
                half_h = if look { 1.4 * amp } else { amp };
                if look {
                    // an extruded ceramic block with visible top and side faces; the zig-zag is drawn on its front face
                    let parts = look25::solid_box(&format!("{id}_{rname}_body"), &wid, spx, cx, cy - half_h, 0.86 * ew * w.sx, 2.0 * half_h * w.sy, 26.0, "#a56b45");
                    for v in parts {
                        c.add(d, v, start, true)?;
                    }
                }
                let mut pts = vec![p2(cx - ew / 2.0, cy), p2(cx - 0.4 * ew, cy)];
                for i in 0..6 {
                    let sgn = if i % 2 == 0 { 1.0 } else { -1.0 };
                    pts.push(p2(cx - 0.4 * ew + (i as f64 + 0.5) * 0.8 * ew / 6.0, cy + sgn * amp));
                }
                pts.push(p2(cx + 0.4 * ew, cy));
                pts.push(p2(cx + ew / 2.0, cy));
                let zid = format!("{id}_{rname}");
                let v = json!({"id": zid, "label": "resistor", "type": "polyline", "on": wid, "points": pts, "closed": false, "color": col, "width": 4});
                c.add(d, v, start, false)?;
            }
            let rtext = format!("R{} = {} Ohm", k + 1, f3(rs[k]));
            let (up, down) = if look { (px(if is_bulb { 30.0 } else { 40.0 }), px(34.0)) } else { (px(30.0), px(30.0)) };
            c.text(d, &format!("{rname}_lbl"), &rtext, [cx, cy + half_h + up], col, "center")?;
            if parallel || is_bulb {
                let (on, off) = if parallel {
                    (format!("I{} = {} A", k + 1, f3(sol.branch[k])), format!("I{} = 0 A", k + 1))
                } else {
                    (format!("P = {} W", f3(sol.power[k])), "P = 0 W".to_string())
                };
                let nm = if parallel { format!("i{}", k + 1) } else { "p".to_string() };
                c.readout(d, &nm, &on, &off, [cx, cy - half_h - down], C_ACC)?;
            }
        }
        // ---- wires (and the pieces dots move along, in the direction of the conventional current)
        let lx = |k: usize| loads[k].0 - ew / 2.0;
        let rx = |k: usize| loads[k].0 + ew / 2.0;
        let mut add_piece = |a: [f64; 2], b: [f64; 2], br: usize| pieces.push(Piece { a, b, br });
        add_piece([x0, ym + g], [x0, y1], 0);
        if parallel {
            add_piece([x0, y1], [xa, y1], 0);
            add_piece([xa, y1], [lx(0), y1], 1);
            add_piece([rx(0), y1], [xb, y1], 1);
            add_piece([xa, y1], [xa, ym], 2);
            add_piece([xa, ym], [lx(1), ym], 2);
            add_piece([rx(1), ym], [xb, ym], 2);
            add_piece([xb, ym], [xb, y1], 2);
            add_piece([xb, y1], [x1, y1], 0);
        } else {
            add_piece([x0, y1], [lx(0), y1], 0);
            for k in 0..loads.len() - 1 {
                add_piece([rx(k), y1], [lx(k + 1), y1], 0);
            }
            add_piece([rx(loads.len() - 1), y1], [x1, y1], 0);
        }
        add_piece([x1, y1], [x1, y0], 0);
        add_piece([x1, y0], [xm + sg, y0], 0);
        add_piece([xm - sg, y0], [x0, y0], 0);
        add_piece([x0, y0], [x0, ym - g], 0);
        for (k, p) in pieces.iter().enumerate() {
            c.seg(d, &format!("wire{k}"), p.a, p.b, wire_c, ww)?;
            if look {
                set_style(d, &format!("{id}_wire{k}"), json!({"shadow": {"dx": 0, "dy": 4, "blur": 6, "color": P_SHADOW, "opacity": 0.55}}));
                let (ox, oy) = (-0.8 / w.sx, 1.2 / w.sy);
                c.seg(d, &format!("wire{k}_hi"), [p.a[0] + ox, p.a[1] + oy], [p.b[0] + ox, p.b[1] + oy], "#ffe3c2", 1.8)?;
            }
        }
        if parallel {
            for (nm, x) in [("junction_a", xa), ("junction_b", xb)] {
                let jid = format!("{id}_{nm}");
                let v = json!({"id": jid, "label": "junction", "type": "point", "on": wid, "x": n(x), "y": n(y1), "radius": 8, "color": wire_c});
                c.add(d, v, start, true)?;
            }
        }
        // ---- total readouts under the loop
        let (ry, iy) = if look { (px(82.0), px(122.0)) } else { (px(44.0), px(82.0)) };
        c.text(d, "r", &format!("R = {} Ohm", f3(sol.r_total)), [xm, y0 - ry], C_TEXT, "center")?;
        c.readout(d, "i", &format!("I = {} A", f3(sol.i_total)), "I = 0 A", [xm, y0 - iy], C_ACC)?;
        // ---- current dots: charge trackers q = I t, speed proportional to the current
        let n_br = if parallel { 3 } else { 1 };
        let mut trackers: Vec<String> = vec![];
        let mut dots = 0usize;
        let t_end = t0 + dur + 0.5;
        let mut t_flow_end = t_end;
        if flows {
            let t_move = if let Sw::Later(_) = sw { t_close } else { t0 };
            t_flow_end = t_move + dur + 0.5;
            let i_of = |br: usize| if br == 0 { sol.i_total } else { sol.branch[br - 1] };
            for br in 0..n_br {
                let name = if br == 0 { format!("{id}_q") } else { format!("{id}_q{br}") };
                ensure_tracker(d, &name, 0.0)?;
                // full precision: end value / duration is the current
                let k = d.timeline_mut().iter().filter(|x| x.get("tracker").and_then(Value::as_str) == Some(name.as_str())).count();
                let aid = action_id(d, &format!("tween_{name}_{k}"));
                d.timeline_mut().push(json!({"id": aid, "action": "tween", "tracker": name, "from": 0.0, "to": i_of(br) * dur, "start": r3(t_move), "duration": dur, "ease": "linear"}));
                trackers.push(name);
            }
            let vb = 0.35 * lw.min(lh); // m/s of the dots on the total-current wire
            let k_speed = vb / sol.i_total;
            let spacing = 0.12 * lw.min(lh);
            for (pi, p) in pieces.iter().enumerate() {
                let len = ((p.b[0] - p.a[0]).powi(2) + (p.b[1] - p.a[1]).powi(2)).sqrt();
                if len < 1e-9 {
                    continue;
                }
                let m = ((len / spacing).round() as usize).max(1);
                let trk = &trackers[if parallel { p.br } else { 0 }];
                for j in 0..m {
                    let ph = format!("mod({}+({})*{trk},1)", f9(j as f64 / m as f64), f9(k_speed / len));
                    let ex = format!("({})+({})*{ph}", n(p.a[0]), n(p.b[0] - p.a[0]));
                    let ey = format!("({})+({})*{ph}", n(p.a[1]), n(p.b[1] - p.a[1]));
                    let did = format!("{id}_dot{pi}_{j}");
                    let v = json!({"id": did, "label": "current", "type": "point", "on": wid, "x": ex, "y": ey, "radius": if look { json!(7.5) } else { json!(6) }, "color": C_VEL});
                    c.add(d, v, flow_at, true)?;
                    if look {
                        set_style(d, &did, json!({"gradient": {"kind": "radial", "stops": ["#ffffff", C_VEL]}, "border": {"color": "#e6f7ff", "width": 1.2},
                            "shadow": {"dx": 0, "dy": 0, "blur": 9, "color": C_VEL, "opacity": 0.85}}));
                    }
                    dots += 1;
                }
            }
        }
        let sum_b: f64 = sol.branch.iter().sum();
        if parallel {
            // machine-readable record for the `junction_current` lint (amps into and out of each junction)
            for (nm, i_in, i_out) in [("a", sol.i_total, sum_b), ("b", sum_b, sol.i_total)] {
                ensure_tracker(d, &format!("{id}_junction_{nm}_in"), i_in)?;
                ensure_tracker(d, &format!("{id}_junction_{nm}_out"), i_out)?;
            }
        }
        let junctions = if parallel { json!([{"name": "A", "in": sol.i_total, "out": sum_b}, {"name": "B", "in": sum_b, "out": sol.i_total}]) } else { json!([]) };
        data = json!({"layout": layout, "v": v, "r_total": sol.r_total, "i_total": sol.i_total, "branch_currents": sol.branch, "resistors": rs,
            "powers": sol.power, "junctions": junctions, "switch": match sw { Sw::Closed => "closed", Sw::Open => "open", Sw::Later(_) => "closes_at" },
            "switch_closes_at": if let Sw::Later(_) = sw { json!(r3(t_close)) } else { json!(null) },
            "bulb_brightness": if with_bulb && flows { json!(r6(bulb_b)) } else { json!(null) }, "rated_power": rated,
            "dots": dots, "trackers": trackers, "rect": [x0, y0, x1, y1], "duration": dur,
            "start": start, "motion_starts": r3(if let Sw::Later(_) = sw { t_close } else { t0 }), "motion_end": r3(t_flow_end), "end": r3(t_flow_end)});
        if look {
            // the cell stands above the wires and the moving dots that run into it
            look25::raise(d, &battery);
        }
        created = c.created.clone();
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, t_flow_end);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    let summary = format!("circuit `{id}`: {layout}, V = {} V, R = {} Ohm, I = {} A", f3(v), f3(sol.r_total), f3(sol.i_total));
    Ok(Outcome::new(summary).created(created).data(data))
}

/// Remove the world's floor, sky, axes titles, floor ticks and scale bar (and their reveals), and hide its axes.
fn strip_world_dressing(d: &mut Doc, wid: &str) {
    let gone = |id: &str| id == format!("{wid}_sky") || id.starts_with(&format!("{wid}_ground")) || id.starts_with(&format!("{wid}_ft_")) || id.starts_with(&format!("{wid}_scale")) || id == format!("{wid}_xlab") || id == format!("{wid}_ylab");
    let ids: Vec<String> = d.objects_mut().iter().filter_map(|o| o["id"].as_str().filter(|i| gone(i)).map(str::to_string)).collect();
    d.objects_mut().retain(|o| !o["id"].as_str().is_some_and(&gone));
    d.timeline_mut().retain(|a| !a["target"].as_str().is_some_and(|t| ids.iter().any(|i| i == t)));
    if let Some(o) = d.objects_mut().iter_mut().find(|o| o["id"] == wid) {
        o["show_x_axis"] = json!(false);
        o["show_y_axis"] = json!(false);
        if let Some(m) = o.as_object_mut() {
            m.remove("phys_ticks");
        }
    }
}
