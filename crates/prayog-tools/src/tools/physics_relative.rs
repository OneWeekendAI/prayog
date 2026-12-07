//! Physics toolset, part 10: `phys_relative`. Relative motion seen from two frames side by side: a boat crossing a river
//! (the banks' frame and the water's frame) and rain falling on a walker (the ground's frame and the walker's frame).
//! The maths lives in `crate::physics::relative`. Motion is driven by one tracker, `<id>_u` (0 to 1 progress of the run).
use super::build::n;
use super::physics::*;
use super::physics_look::{auto_look, hide_world_scale, is_25d, put_plate_rect};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::relative as m;
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

const C_RAIN: &str = "#8ab4f8";
const C_STREAK: &str = "#3f6aa8";
const C_LAND: &str = "#ba68c8";

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_relative", "physics", 2, "Relative motion in two frames side by side, animated. mode `river` (default): a boat of speed `v_boat` m/s (relative to the water) crosses a river of width `width` m flowing at `v_river` m/s; left panel the banks' frame (boat path, labelled velocity triangle v_boat + v_river = resultant, drift on the far bank), right panel the water's frame (the boat goes straight along its heading, the far-bank landing spot slides upstream at v_river, the banks move at -v_river). `heading`: `across` (default, shortest time t = w / v_boat, drift = v_river w / v_boat) or `upstream` (the zero-drift heading sin a = v_river / v_boat, shortest path); or give `angle` (deg from straight across, positive upstream). mode `rain`: rain falling at `v_rain` m/s on a walker at `v_walker` m/s; left panel the ground frame (vertical rain), right panel the walker's frame (slanted rain, umbrella tilted forward); tan(theta) = v_walker / v_rain. Returns the resultant velocity vector (vx, vy), speed and angle, crossing_time, drift (river) or apparent_speed, apparent_angle_deg and tan_theta (rain), plus the closed-form extras (zero_drift_angle_deg, min_drift_angle_deg, min_drift, shortest_time).", RelativeArgs, r#"{"id":"rel","mode":"river","v_boat":4,"v_river":3,"width":100}"#, phys_relative)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RelativeArgs {
    /// Id prefix (default `rel`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `river` (default) or `rain`.
    pub mode: Option<String>,
    /// River: boat speed relative to the water in m/s (default 4).
    pub v_boat: Option<f64>,
    /// River: current speed in m/s, 0 or more (default 3).
    pub v_river: Option<f64>,
    /// River: river width in metres (default 100).
    pub width: Option<f64>,
    /// River: `across` (default) or `upstream` (the zero-drift heading, needs v_boat > v_river).
    pub heading: Option<String>,
    /// River: heading in degrees from straight across, positive toward upstream, below 90 (instead of `heading`).
    pub angle: Option<f64>,
    /// Rain: rain speed in m/s, falling straight down in the ground frame (default 4).
    pub v_rain: Option<f64>,
    /// Rain: walker speed in m/s (default 3).
    pub v_walker: Option<f64>,
    /// Rain: distance the walker covers in metres (default 18).
    pub distance: Option<f64>,
    /// Drawing area `[x_min, y_min, x_max, y_max]` in world metres (default: inset in the world).
    pub rect: Option<[f64; 4]>,
    /// Drawing area `[width, height]` in metres, centred in the world (instead of `rect`).
    pub size: Option<[f64; 2]>,
    /// Look: `2.5d` (default; inherits the world's `style`) puts each frame on a raised panel with lit points and glowing vectors; `flat` draws plain outlines.
    pub style: Option<String>,
    /// Seconds the motion lasts (default 6).
    pub duration: Option<f64>,
    /// Fade every object this tool created out over 0.45 s, ending when the motion ends (default false).
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline); the motion starts 0.8 s later.
    pub start: Option<f64>,
}

fn f3(v: f64) -> String {
    n((v * 1000.0).round() / 1000.0)
}
fn f1(v: f64) -> String {
    n((v * 10.0).round() / 10.0)
}
fn p2(x: f64, y: f64) -> [String; 2] {
    [n(x), n(y)]
}
/// `base + k * u` as an expression.
fn lin(base: f64, k: f64, u: &str) -> String {
    format!("({})+({})*{u}", n(base), n(k))
}

struct Ctx {
    id: String,
    wid: String,
    start: f64,
    created: Vec<String>,
}

impl Ctx {
    fn add(&mut self, d: &mut Doc, v: Value, fade: bool) -> Result<()> {
        let id = v["id"].as_str().unwrap_or_default().to_string();
        fresh_check(d, &id)?;
        put(d, v);
        reveal(d, &id, self.start, 0.8, fade);
        self.created.push(id);
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    fn seg(&mut self, d: &mut Doc, name: &str, a: [String; 2], b: [String; 2], color: &str, width: f64, arrow: bool, dash: bool) -> Result<()> {
        let mut v = seg_obj(&format!("{}_{name}", self.id), &self.wid.clone(), a, b, color, width, arrow);
        if dash {
            v["dash"] = json!([8, 6]);
        }
        self.add(d, v, false)
    }
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, d: &mut Doc, name: &str, text: &str, at: [String; 2], size: f64, color: &str, align: &str) -> Result<()> {
        let v = text_obj(&format!("{}_{name}", self.id), &self.wid.clone(), text, at, size, color, align);
        self.add(d, v, false)
    }
    #[allow(clippy::too_many_arguments)]
    fn point(&mut self, d: &mut Doc, name: &str, label: &str, x: String, y: String, r: f64, color: &str) -> Result<()> {
        let v = json!({"id": format!("{}_{name}", self.id), "label": label, "type": "point", "on": self.wid, "x": x, "y": y, "radius": r, "color": color});
        self.add(d, v, true)
    }
    fn rect(&mut self, d: &mut Doc, name: &str, label: &str, r: [f64; 4], color: &str, opacity: f64) -> Result<()> {
        let pts = vec![p2(r[0], r[1]), p2(r[2], r[1]), p2(r[2], r[3]), p2(r[0], r[3])];
        let v = json!({"id": format!("{}_{name}", self.id), "label": label, "type": "polygon", "on": self.wid, "closed": true, "color": color, "width": 0, "fill": color, "fill_opacity": opacity, "points": pts});
        self.add(d, v, true)
    }
}

/// One frame's panel geometry in world units.
#[derive(Clone, Copy)]
struct Panel {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
}
impl Panel {
    fn w(&self) -> f64 {
        self.x1 - self.x0
    }
    fn h(&self) -> f64 {
        self.y1 - self.y0
    }
}

fn pos(v: Option<f64>, default: f64, what: &str) -> Result<f64> {
    let x = v.unwrap_or(default);
    check_pos(x, what)?;
    Ok(x)
}

fn phys_relative(s: &mut Session, a: RelativeArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "rel".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let mode = a.mode.clone().unwrap_or_else(|| "river".into());
    if !["river", "rain"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (river or rain)")));
    }
    let dur = a.duration.unwrap_or(6.0);
    check_pos(dur, "duration")?;
    // ---- validate and solve before touching the scene
    let (mut vb, mut vr, mut wd, mut head) = (4.0, 3.0, 100.0, 0.0);
    let (mut v_rain, mut v_w, mut dist) = (4.0, 3.0, 18.0);
    if mode == "river" {
        vb = pos(a.v_boat, 4.0, "v_boat")?;
        vr = a.v_river.unwrap_or(3.0);
        if !vr.is_finite() || vr < 0.0 {
            return Err(ToolError("v_river must be 0 or more (m/s)".into()));
        }
        wd = pos(a.width, 100.0, "width")?;
        head = match (a.heading.as_deref(), a.angle) {
            (Some(_), Some(_)) => return Err(ToolError("give `heading` or `angle`, not both".into())),
            (_, Some(g)) => {
                if !g.is_finite() || g.abs() >= 90.0 {
                    return Err(ToolError("angle must be between -90 and 90 degrees from straight across".into()));
                }
                g
            }
            (None | Some("across"), None) => 0.0,
            (Some("upstream"), None) => m::zero_drift_angle_deg(vb, vr).ok_or_else(|| ToolError("heading `upstream` (zero drift) needs v_boat greater than v_river; give an `angle` instead".into()))?,
            (Some(h), None) => return Err(ToolError(format!("unknown heading `{h}` (across or upstream)"))),
        };
    } else {
        v_rain = pos(a.v_rain, 4.0, "v_rain")?;
        v_w = pos(a.v_walker, 3.0, "v_walker")?;
        dist = pos(a.distance, 18.0, "distance")?;
    }
    let cross = m::cross(vb, vr, wd, head);
    let rn = m::rain(v_rain, v_w);
    let mut data = json!({});
    let mut created: Vec<String> = vec![];
    let mut summary = String::new();
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let look = is_25d(&w, &a.style)?;
        let (xw, yh) = (w.x[1] - w.x[0], w.y[1] - w.y[0]);
        let start = default_start(d, a.start);
        let t0 = start + 0.8;
        let t_end = t0 + dur + 0.5;
        let area = [w.x[0] + 0.04 * xw, w.y[0] + 0.20 * yh, w.x[1] - 0.04 * xw, w.y[1] - 0.03 * yh];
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
        let e = 1e-9;
        if !r.iter().all(|x| x.is_finite()) || r[2] <= r[0] || r[3] <= r[1] {
            return Err(ToolError("rect is [x_min, y_min, x_max, y_max] with max above min".into()));
        }
        if r[0] < w.x[0] - e || r[2] > w.x[1] + e || r[1] < w.y[0] - e || r[3] > w.y[1] + e {
            return Err(ToolError(format!("the drawing does not fit in the world: rect {:?} m is outside x {}..{} m, y {}..{} m", r, n(w.x[0]), n(w.x[1]), n(w.y[0]), n(w.y[1]))));
        }
        let rw = r[2] - r[0];
        let px = |p: f64| p / w.sy;
        let u = format!("{id}_u");
        ensure_tracker(d, &u, 0.0)?;
        tween(d, &u, 0.0, 1.0, t0, dur)?;
        let mut c = Ctx { id: id.clone(), wid: wid.clone(), start, created: vec![] };
        // readout block under the two panels, then the two panels side by side
        let lines_h = px(4.0 * 27.0 + 20.0);
        let gap = 0.03 * rw;
        let pw = (rw - gap) / 2.0;
        let (py0, py1) = (r[1] + lines_h + px(10.0), r[3]);
        let pa = Panel { x0: r[0], y0: py0, x1: r[0] + pw, y1: py1 };
        let pb = Panel { x0: r[2] - pw, y0: py0, x1: r[2], y1: py1 };
        if pa.h() < px(160.0) {
            return Err(ToolError("the drawing area is too short for two frames and the readouts: enlarge `rect` or `size`".into()));
        }
        let card = Panel { x0: r[0], y0: r[1], x1: r[2], y1: r[1] + lines_h };
        hide_world_scale(d, &wid);
        for (k, p) in [pa, pb, card].iter().enumerate() {
            let pid = format!("plate_{id}_{}", ["g", "w", "readout"][k]);
            if look {
                put_plate_rect(d, &pid, &wid, &w, [p.x0, p.y0, p.x1, p.y1], start, &mut c.created)?;
            } else {
                let pts = vec![p2(p.x0, p.y0), p2(p.x1, p.y0), p2(p.x1, p.y1), p2(p.x0, p.y1)];
                let v = json!({"id": pid, "label": "frame panel", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 2, "points": pts});
                c.add(d, v, true)?;
            }
        }
        let rd = |c: &mut Ctx, d: &mut Doc, k: usize, text: &str, col: &str| -> Result<()> {
            c.text(d, &format!("readout{}", k + 1), text, [n(r[0] + 0.5 * rw), n(r[1] + lines_h - px(22.0 + 27.0 * k as f64))], 18.0, col, "center")
        };
        if mode == "river" {
            // ---- scale: one metre-to-world factor for both panels; the run must fit sideways and across
            let tt = cross.time;
            let (bx, _) = m::boat_rel_water(vb, head);
            let xs_cand = [0.0, cross.drift, bx * tt];
            let lo = xs_cand.iter().cloned().fold(f64::INFINITY, f64::min);
            let hi = xs_cand.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
            let kp = (0.5 * pa.h() / wd).min(0.3 * pa.w() / (hi - lo).max(0.2 * wd));
            let xs = pa.x0 + 0.46 * pa.w() - kp * lo.min(0.0);
            let (yn, wdw) = (pa.y0 + 0.13 * pa.h(), kp * wd);
            let yf = yn + wdw;
            let strip = 0.085 * pa.h();
            let vmax = vb.max(vr).max(cross.speed);
            let kv = 0.34 * pa.h() / vmax;
            for (k, p) in [pa, pb].iter().enumerate() {
                let g = ["g", "w"][k];
                let (yn, yf) = (p.y0 + 0.13 * p.h(), p.y0 + 0.13 * p.h() + wdw);
                c.rect(d, &format!("{g}_water"), "river water", [p.x0 + 0.02 * p.w(), yn, p.x1 - 0.02 * p.w(), yf], C_VEL, 0.2)?;
                c.rect(d, &format!("{g}_bank_near"), "near bank", [p.x0 + 0.02 * p.w(), yn - strip, p.x1 - 0.02 * p.w(), yn], C_GROUND, 0.75)?;
                c.rect(d, &format!("{g}_bank_far"), "far bank", [p.x0 + 0.02 * p.w(), yf, p.x1 - 0.02 * p.w(), yf + strip], C_GROUND, 0.75)?;
                let title = if k == 0 { "Ground frame: banks at rest" } else { "Water frame: water at rest" };
                c.text(d, &format!("{g}_title"), title, [n(p.x0 + 0.5 * p.w()), n(p.y1 - px(24.0))], 19.0, C_TEXT, "center")?;
            }
            // boat motion in the banks' frame and in the water's frame
            let (gx, gy) = (lin(xs, kp * cross.drift, &u), lin(yn, wdw, &u));
            let (wx, wy) = (lin(pb.x0 + (xs - pa.x0) - 0.12 * pb.w(), kp * bx * tt, &u), lin(yn, wdw, &u));
            // path (planned, dashed) and the straight-across reference
            c.seg(d, "g_path", p2(xs, yn), p2(xs + kp * cross.drift, yf), C_FORCE, 3.0, false, true)?;
            c.seg(d, "g_across", p2(xs, yn), p2(xs, yf), C_MUTED, 2.0, false, true)?;
            c.seg(d, "g_drift", p2(xs, yf), p2(xs + kp * cross.drift, yf), C_LAND, 6.0, false, false)?;
            c.text(d, "g_drift_lbl", &format!("drift = {} m", f3(cross.drift)), [n(xs + 0.5 * kp * cross.drift), n(yf + strip + px(16.0))], 18.0, C_LAND, "center")?;
            // water frame: the boat's straight path, the landing spot sliding upstream, a float at rest
            let pbx = |x: f64| pb.x0 + (x - pa.x0) - 0.12 * pb.w();
            c.seg(d, "w_path", p2(pbx(xs), yn), p2(pbx(xs + kp * bx * tt), yf), C_ACC, 3.0, false, true)?;
            // landing spot x: xs + kp (drift - v_river T u)
            let lx = format!("({})+({})-({})*{u}", n(pbx(xs)), n(kp * cross.drift), n(kp * vr * tt));
            c.point(d, "w_land", "landing spot", lx.clone(), n(yf), 8.0, C_LAND)?;
            c.text(d, "w_land_lbl", "landing spot", [lx.to_string(), n(yf + strip + px(16.0))], 17.0, C_LAND, "center")?;
            // the banks move upstream at v_river in the water's frame (arrow on the near bank)
            if vr > 0.0 {
                let (ax, ay) = (pb.x1 - 0.03 * pb.w(), yn - 0.5 * strip);
                let al = (kv * vr).min(0.08 * pb.w());
                c.seg(d, "w_bank_v", p2(ax, ay), p2(ax - al, ay), C_VEL, 5.0, true, false)?;
                c.text(d, "w_bank_v_lbl", &format!("v_bank = -{} m/s", f3(vr)), p2(ax - al - px(8.0), ay), 17.0, C_VEL, "right")?;
            }
            // the boats; the velocity triangles stand at the start (constant velocities), clear of the moving boats
            c.point(d, "g_boat", "boat", gx.clone(), gy.clone(), 11.0, C_BODY)?;
            c.point(d, "w_boat", "boat", wx.clone(), wy.clone(), 11.0, C_BODY)?;
            let (rbx, rby) = m::boat_rel_water(vb, head);
            let tail = (xs, yn);
            let tip_b = (tail.0 + kv * rbx, tail.1 + kv * rby);
            let tip_r = (tail.0 + kv * cross.vx, tail.1 + kv * cross.vy);
            let midp = |a: (f64, f64), b: (f64, f64), dx: f64, dy: f64| -> [String; 2] { p2((a.0 + b.0) / 2.0 + dx, (a.1 + b.1) / 2.0 + dy) };
            c.seg(d, "g_vboat", p2(tail.0, tail.1), p2(tip_b.0, tip_b.1), C_ACC, 5.0, true, false)?;
            c.text(d, "g_vboat_lbl", &format!("v_boat = {} m/s", f3(vb)), p2(tail.0 - px(14.0), tail.1 + 0.68 * (tip_b.1 - tail.1)), 17.0, C_ACC, "right")?;
            if vr > 0.0 {
                c.seg(d, "g_vriver", p2(tip_b.0, tip_b.1), p2(tip_r.0, tip_r.1), C_VEL, 5.0, true, false)?;
                c.text(d, "g_vriver_lbl", &format!("v_river = {} m/s", f3(vr)), p2(tip_r.0 - px(4.0), tip_r.1 + px(16.0)), 17.0, C_VEL, "right")?;
            }
            c.seg(d, "g_vres", p2(tail.0, tail.1), p2(tip_r.0, tip_r.1), C_FORCE, 5.0, true, false)?;
            c.text(d, "g_vres_lbl", &format!("v = {} m/s", f3(cross.speed)), midp(tail, tip_r, px(26.0), -px(22.0)), 17.0, C_FORCE, "left")?;
            let wt = (pbx(xs), yn);
            let wtip = (wt.0 + kv * rbx, wt.1 + kv * rby);
            c.seg(d, "w_vboat", p2(wt.0, wt.1), p2(wtip.0, wtip.1), C_ACC, 5.0, true, false)?;
            c.text(d, "w_vboat_lbl", &format!("v_boat = {} m/s", f3(vb)), p2(wt.0 + px(14.0), wt.1 + 0.68 * (wtip.1 - wt.1)), 17.0, C_ACC, "left")?;
            // readouts
            let side = if cross.vx >= 0.0 { "downstream" } else { "upstream" };
            rd(&mut c, d, 0, &format!("river {} m wide; heading a = {} deg from straight across (upstream +)", f3(wd), f1(head)), C_TEXT)?;
            rd(&mut c, d, 1, &format!("resultant vx = {} m/s, vy = {} m/s: {} m/s, {} deg {} of across", f3(cross.vx), f3(cross.vy), f3(cross.speed), f1(cross.angle_across_deg.abs()), side), C_FORCE)?;
            rd(&mut c, d, 2, &format!("t = w / (v_boat cos a) = {} m / {} m/s = {} s;  drift = {} m", f3(wd), f3(cross.vy), f3(cross.time), f3(cross.drift)), C_LAND)?;
            let md = m::min_drift_angle_deg(vb, vr);
            let line4 = if vb > vr {
                format!("zero-drift heading: sin a = v_river / v_boat, a = {} deg upstream", f1(md))
            } else {
                format!("v_boat <= v_river: least drift at sin a = v_boat / v_river, a = {} deg, drift {} m", f1(md), f3(m::min_drift(vb, vr, wd)))
            };
            rd(&mut c, d, 3, &line4, C_BODY)?;
            data = json!({"mode": "river", "v_boat": vb, "v_river": vr, "width": wd, "heading_deg": head,
                "boat_rel_water": {"vx": rbx, "vy": rby}, "resultant": {"vx": cross.vx, "vy": cross.vy}, "resultant_vx": cross.vx, "resultant_vy": cross.vy,
                "speed": cross.speed, "angle_deg": cross.angle_across_deg, "angle_from_across_deg": cross.angle_across_deg, "angle_from_bank_deg": cross.angle_bank_deg,
                "crossing_time": cross.time, "drift": cross.drift, "path_length": cross.path,
                "zero_drift_angle_deg": m::zero_drift_angle_deg(vb, vr), "min_drift_angle_deg": md, "min_drift": m::min_drift(vb, vr, wd), "shortest_time": m::shortest_time(vb, wd),
                "tracker": u});
            summary = format!("river `{id}`: crossing {} s, drift {} m, speed {} m/s", f3(cross.time), f3(cross.drift), f3(cross.speed));
        } else {
            let th = rn.angle_deg.to_radians();
            let (sn, cs) = (th.sin(), th.cos());
            let tw = dist / v_w;
            let vmax = v_rain.max(v_w).max(rn.speed);
            let kv = 0.24 * pa.h() / vmax;
            let kd = 0.34 * pa.w(); // walker's drawn run (panel units), the same in both frames
            let yg = |p: &Panel| p.y0 + 0.2 * p.h();
            let hw = 0.24 * pa.h();
            let (xa_, xc) = (pa.x0 + 0.14 * pa.w(), pb.x0 + 0.34 * pb.w());
            for (k, p) in [pa, pb].iter().enumerate() {
                let g = ["g", "w"][k];
                c.rect(d, &format!("{g}_ground"), "ground", [p.x0 + 0.02 * p.w(), p.y0 + 0.03 * p.h(), p.x1 - 0.02 * p.w(), yg(p)], C_GROUND, 0.7)?;
                let title = if k == 0 { "Ground frame: rain falls down" } else { "Walker frame: walker at rest" };
                c.text(d, &format!("{g}_title"), title, [n(p.x0 + 0.5 * p.w()), n(p.y1 - px(24.0))], 19.0, C_TEXT, "center")?;
            }
            // rain streaks: slanted by theta in the walker frame, vertical in the ground frame
            let ncol = 10usize;
            let mut kfall: Option<f64> = None;
            for (k, p) in [pa, pb].iter().enumerate() {
                let g = ["g", "w"][k];
                let (s_, c_) = if k == 0 { (0.0, 1.0) } else { (sn, cs) };
                let len = 0.12 * p.h();
                let ybot = yg(p) + 0.04 * p.h();
                let ytop_max = p.y1 - 0.14 * p.h();
                let mut dd = ytop_max - ybot - len * c_;
                if s_ > 1e-9 {
                    dd = dd.min(0.55 * p.w() * c_ / s_);
                }
                let span = dd / c_;
                let speed = if k == 0 { v_rain } else { rn.speed };
                let kf = *kfall.get_or_insert(1.6 * span / v_rain);
                let rate = kf * speed;
                let (xlo, xhi) = (p.x0 + 0.05 * p.w() + dd * s_ / c_, p.x1 - 0.05 * p.w() - len * s_);
                for j in 0..ncol {
                    let xa = xlo + (xhi - xlo) * j as f64 / (ncol as f64 - 1.0);
                    let ph = span * ((j as f64 * 0.618) % 1.0);
                    let mm = format!("mod(({})+({})*{u},{})", n(ph), n(rate), n(span));
                    let bxp = format!("({})-({})*{mm}", n(xa), n(s_));
                    let byp = format!("({})-({})*{mm}", n(ybot + dd), n(c_));
                    let top = [format!("{bxp}+({})", n(len * s_)), format!("{byp}+({})", n(len * c_))];
                    c.seg(d, &format!("{g}_rain{j}"), [bxp, byp], top, C_STREAK, 2.0, false, false)?;
                }
            }
            // walker figures
            let fig = |c: &mut Ctx, d: &mut Doc, g: &str, x: String, yb: f64, h: f64| -> Result<()> {
                c.seg(d, &format!("{g}_body"), [x.clone(), n(yb + 0.08 * h)], [x.clone(), n(yb + 0.8 * h)], C_BODY, 9.0, false, false)?;
                c.point(d, &format!("{g}_head"), "walker", x, n(yb + h), 12.0, C_BODY)
            };
            let wxg = lin(xa_, kd, &u);
            fig(&mut c, d, "g", wxg.clone(), yg(&pa), hw)?;
            fig(&mut c, d, "w", n(xc), yg(&pb), hw)?;
            // ground frame vectors: rain down over the head, walker velocity forward
            let head_g = yg(&pa) + hw;
            let gap = 0.04 * pa.h();
            c.seg(d, "g_vrain", [wxg.clone(), n(head_g + gap + kv * v_rain)], [wxg.clone(), n(head_g + gap)], C_RAIN, 5.0, true, false)?;
            c.text(d, "g_vrain_lbl", &format!("v_rain = {} m/s", f3(v_rain)), [format!("{wxg}+({})", n(px(12.0))), n(head_g + gap + 0.5 * kv * v_rain)], 17.0, C_RAIN, "left")?;
            let yv = yg(&pa) + 0.5 * hw;
            c.seg(d, "g_vwalk", [format!("{wxg}+({})", n(px(10.0))), n(yv)], [format!("{wxg}+({})", n(px(10.0) + kv * v_w)), n(yv)], C_ACC, 5.0, true, false)?;
            c.text(d, "g_vwalk_lbl", &format!("v_walker = {} m/s", f3(v_w)), [format!("{wxg}+({})", n(px(10.0) + 0.5 * kv * v_w)), n(yv + px(14.0))], 17.0, C_ACC, "left")?;
            // walker frame: the ground slides back, the apparent rain arrives slanted from the front
            let tick_sp = 0.18 * pb.w();
            let span_t = 5.0 * tick_sp;
            for j in 0..5 {
                let xm = format!("({})+mod(({})-({})*{u}+({}),{})", n(pb.x0 + 0.05 * pb.w()), n(j as f64 * tick_sp), n(kd), n(span_t), n(span_t));
                c.seg(d, &format!("w_post{j}"), [xm.clone(), n(yg(&pb))], [xm, n(yg(&pb) - 0.05 * pb.h())], C_MUTED, 3.0, false, false)?;
            }
            let head_w = yg(&pb) + hw;
            let tip = (xc, head_w + 0.19 * pb.h());
            let tail = (tip.0 + kv * v_w, tip.1 + kv * v_rain);
            c.seg(d, "w_vrel", p2(tail.0, tail.1), p2(tip.0, tip.1), C_FORCE, 5.0, true, false)?;
            c.text(d, "w_vrel_lbl", &format!("v_rw = {} m/s", f3(rn.speed)), [n(tail.0 + px(10.0)), n(tail.1 - px(4.0))], 17.0, C_FORCE, "left")?;
            c.seg(d, "w_vertical", p2(tip.0, tip.1), p2(tip.0, tip.1 + kv * v_rain), C_MUTED, 2.0, false, true)?;
            c.text(d, "w_theta_lbl", &format!("theta = {} deg", f1(rn.angle_deg)), [n(tip.0 - px(8.0)), n(tip.1 + 0.55 * kv * v_rain)], 17.0, C_FORCE, "right")?;
            // umbrella: its surface is perpendicular to the apparent rain, so its left end is higher (tilted forward)
            let (hu, hv) = (0.1 * pb.w(), (-cs, sn));
            let uc = (xc, head_w + 0.095 * pb.h());
            c.seg(d, "w_umbrella", p2(uc.0 + hu * hv.0, uc.1 + hu * hv.1), p2(uc.0 - hu * hv.0, uc.1 - hu * hv.1), C_NET, 7.0, false, false)?;
            let ay = yg(&pb) - 0.1 * pb.h();
            let axx = xc + 0.34 * pb.w();
            c.seg(d, "w_vground", p2(axx, ay), p2(axx - kv * v_w, ay), C_VEL, 5.0, true, false)?;
            c.text(d, "w_vground_lbl", &format!("v_ground = -{} m/s", f3(v_w)), [n(axx - kv * v_w - px(10.0)), n(ay - px(7.0))], 17.0, C_VEL, "right")?;
            rd(&mut c, d, 0, &format!("ground frame: rain {} m/s straight down, walker {} m/s over {} m ({} s)", f3(v_rain), f3(v_w), f3(dist), f3(tw)), C_TEXT)?;
            rd(&mut c, d, 1, &format!("walker frame: rain vx = -{} m/s, vy = -{} m/s, speed v_rw = {} m/s", f3(v_w), f3(v_rain), f3(rn.speed)), C_FORCE)?;
            rd(&mut c, d, 2, "tan(theta) = v_walker / v_rain  (theta from the vertical)", C_BODY)?;
            rd(&mut c, d, 3, &format!("theta = atan({} m/s / {} m/s) = {} deg: umbrella tilted forward by theta", f3(v_w), f3(v_rain), f1(rn.angle_deg)), C_LAND)?;
            data = json!({"mode": "rain", "v_rain": v_rain, "v_walker": v_w, "distance": dist, "walk_time": tw,
                "rain_rel_walker": {"vx": rn.rel_vx, "vy": rn.rel_vy}, "resultant": {"vx": rn.rel_vx, "vy": rn.rel_vy}, "resultant_vx": rn.rel_vx, "resultant_vy": rn.rel_vy,
                "speed": rn.speed, "apparent_speed": rn.speed, "angle_deg": rn.angle_deg, "apparent_angle_deg": rn.angle_deg, "tan_theta": rn.tan_theta, "tracker": u});
            summary = format!("rain `{id}`: apparent angle {} deg from the vertical, speed {} m/s", f1(rn.angle_deg), f3(rn.speed));
        }
        if look {
            auto_look(d, &c.created, &[]);
        }
        data["duration"] = json!(dur);
        data["start"] = json!(start);
        data["motion_starts"] = json!(r3(t0));
        data["motion_end"] = json!(r3(t_end));
        data["end"] = json!(r3(t_end));
        created = c.created.clone();
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, t_end);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    Ok(Outcome::new(summary).created(created).data(data))
}
