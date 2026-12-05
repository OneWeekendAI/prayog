//! Physics toolset, part 9: `phys_lever`. Simple machines drawn in a physics world: a beam on a pivot with
//! moments, a pulley with n supporting rope segments, and an inclined plane. The maths lives in
//! `crate::physics::lever`. Motion is driven by trackers: `<id>_ang` (beam angle, radians) and `<id>_h`
//! (0 to 1 progress of the lift / slide).
use super::build::n;
use super::look25;
use super::physics::*;
use super::physics_look::{is_25d, P_SHADOW};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::lever as m;
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_lever", "physics", 2, "Simple machines in a world. mode `lever` (default): a beam on a pivot with a force at a distance on the left (the load) and on the right (the effort); moment labels like `20 N x 0.5 m = 10 N m`; the beam tilts toward the larger moment (left end down when the left moment wins) and stays level when balanced; omit right.force to get the balancing effort. mode `pulley`: `kind` fixed (1 rope segment) or movable, `segments` n supporting the load, effort = W / n, rope pulled = n x lift. mode `ramp`: frictionless incline, MA = length / height, effort = W h / L. Returns moment_left, moment_right, net_moment (left minus right), balanced, tilt (left, right or level), beam_angle_deg (counter-clockwise positive), ma, effort and, for pulley / ramp, rope_distance, angle_deg.", LeverArgs, r#"{"id":"lev","mode":"lever","left":{"force":20,"arm":0.5},"right":{"force":10,"arm":1}}"#, phys_lever)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Side {
    /// Force in newtons (lever: required on the left; on the right it may be omitted to balance the left moment).
    pub force: Option<f64>,
    /// Distance from the pivot in metres.
    pub arm: Option<f64>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LeverArgs {
    /// Id prefix (default `lev`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `lever` (default), `pulley` or `ramp`.
    pub mode: Option<String>,
    /// Lever: the load side `{force, arm}` (default 20 N at 0.5 m).
    pub left: Option<Side>,
    /// Lever: the effort side `{force, arm}` (default 10 N at 1 m). Mechanical advantage = right.arm / left.arm.
    pub right: Option<Side>,
    /// Lever: pivot position `[x, y]` in world coordinates (default: centre of the drawing area).
    pub pivot: Option<[f64; 2]>,
    /// Pulley and ramp: load weight in newtons (default 100).
    pub load: Option<f64>,
    /// Pulley: `fixed` (default for 1 segment) or `movable` (default for 2 or more).
    pub kind: Option<String>,
    /// Pulley: rope segments supporting the load, 1 to 6 (default 1 fixed, 2 movable).
    pub segments: Option<u32>,
    /// Pulley: height the load is lifted in metres (default 1).
    pub lift: Option<f64>,
    /// Ramp: slope length in metres (default 5).
    pub length: Option<f64>,
    /// Ramp: height gained in metres (default 2).
    pub height: Option<f64>,
    /// Drawing area `[x_min, y_min, x_max, y_max]` in world metres (default: inset in the world).
    pub rect: Option<[f64; 4]>,
    /// Drawing area `[width, height]` in metres, centred in the world (instead of `rect`).
    pub size: Option<[f64; 2]>,
    /// Look: `2.5d` (default; inherits the world's `style`) draws the beam as an extruded plank on a solid shaded fulcrum wedge with a ground shadow, the loads as shaded blocks, and gradient-lit pulleys and ramps; `flat` draws plain lines and outlines.
    pub style: Option<String>,
    /// Seconds the motion lasts (default 2.5).
    pub duration: Option<f64>,
    /// Fade every object this tool created out over 0.45 s, ending when the motion ends (default false).
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline); the motion starts 0.8 s later.
    pub start: Option<f64>,
}

fn f3(v: f64) -> String {
    n((v * 1000.0).round() / 1000.0)
}

fn p2(x: f64, y: f64) -> [String; 2] {
    [n(x), n(y)]
}

struct Ctx {
    id: String,
    wid: String,
    start: f64,
    created: Vec<String>,
    look: bool,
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
    fn seg(&mut self, d: &mut Doc, name: &str, a: [String; 2], b: [String; 2], color: &str, width: f64, arrow: bool) -> Result<()> {
        let v = seg_obj(&format!("{}_{name}", self.id), &self.wid.clone(), a, b, color, width, arrow);
        self.add(d, v, false)
    }
    fn text(&mut self, d: &mut Doc, name: &str, text: &str, at: [String; 2], color: &str, align: &str) -> Result<()> {
        let v = text_obj(&format!("{}_{name}", self.id), &self.wid.clone(), text, at, 22.0, color, align);
        self.add(d, v, false)
    }
    fn poly(&mut self, d: &mut Doc, name: &str, label: &str, pts: Vec<[String; 2]>, color: &str, fill: Option<f64>) -> Result<()> {
        let mut v = json!({"id": format!("{}_{name}", self.id), "label": label, "type": "polygon", "on": self.wid, "closed": true, "color": color, "width": 4, "points": pts});
        if let Some(o) = fill {
            v["fill"] = json!(color);
            v["fill_opacity"] = json!(o);
            if self.look {
                // lit solid: opaque gradient, bright edge, soft shadow
                v["fill_opacity"] = json!(1.0);
                v["color"] = json!(look25::shade(color, 0.35));
                v["width"] = json!(1.5);
                v["style"] = json!({"gradient": {"kind": "linear", "angle": 90, "stops": [look25::shade(color, 0.3), look25::shade(color, -0.3)]},
                    "shadow": {"dx": 2, "dy": 6, "blur": 9, "color": P_SHADOW, "opacity": 0.5}});
            }
        }
        self.add(d, v, false)
    }
}

fn ring(c: [f64; 2], r: f64) -> Vec<[String; 2]> {
    (0..24).map(|k| {
        let a = std::f64::consts::TAU * k as f64 / 24.0;
        p2(c[0] + r * a.cos(), c[1] + r * a.sin())
    }).collect()
}

fn side_of(s: &Option<Side>, default: (f64, f64), what: &str, force_optional: bool) -> Result<(Option<f64>, f64)> {
    let (f, a) = match s {
        None => return Ok((Some(default.0), default.1)),
        Some(s) => (s.force, s.arm),
    };
    let arm = a.ok_or_else(|| ToolError(format!("{what}.arm is required (metres)")))?;
    check_pos(arm, &format!("{what}.arm"))?;
    match f {
        Some(f) => {
            check_pos(f, &format!("{what}.force"))?;
            Ok((Some(f), arm))
        }
        None if force_optional => Ok((None, arm)),
        None => Err(ToolError(format!("{what}.force is required (newtons)"))),
    }
}

fn phys_lever(s: &mut Session, a: LeverArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "lev".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let mode = a.mode.clone().unwrap_or_else(|| "lever".into());
    if !["lever", "pulley", "ramp"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (lever, pulley or ramp)")));
    }
    let dur = a.duration.unwrap_or(2.5);
    check_pos(dur, "duration")?;
    // ---- validate the mode's inputs before touching the scene
    let (mut fl, mut al, mut fr, mut ar) = (0.0, 1.0, 0.0, 1.0);
    if mode == "lever" {
        let (l, la) = side_of(&a.left, (20.0, 0.5), "left", false)?;
        let (r, ra) = side_of(&a.right, (10.0, 1.0), "right", true)?;
        fl = l.unwrap_or(0.0);
        al = la;
        ar = ra;
        fr = r.unwrap_or(fl * al / ar);
    }
    let load = a.load.unwrap_or(100.0);
    let lift = a.lift.unwrap_or(1.0);
    let (len, hgt) = (a.length.unwrap_or(5.0), a.height.unwrap_or(2.0));
    let mut nseg = 1u32;
    let mut movable = false;
    if mode == "pulley" {
        check_pos(load, "load")?;
        check_pos(lift, "lift")?;
        movable = match a.kind.as_deref() {
            None => a.segments.unwrap_or(1) > 1,
            Some("fixed") => false,
            Some("movable") => true,
            Some(k) => return Err(ToolError(format!("unknown kind `{k}` (fixed or movable)"))),
        };
        nseg = a.segments.unwrap_or(if movable { 2 } else { 1 });
        if !(1..=6).contains(&nseg) {
            return Err(ToolError("segments must be 1 to 6".into()));
        }
        if !movable && nseg != 1 {
            return Err(ToolError("a fixed pulley has 1 rope segment; use kind `movable` for more".into()));
        }
        if movable && nseg < 2 {
            return Err(ToolError("a movable pulley needs segments of 2 or more".into()));
        }
    }
    if mode == "ramp" {
        check_pos(load, "load")?;
        check_pos(len, "length")?;
        check_pos(hgt, "height")?;
        if hgt >= len {
            return Err(ToolError("ramp height must be less than its length".into()));
        }
    }
    let (ml, mr) = (m::moment(fl, al), m::moment(fr, ar));
    let balanced = m::is_balanced(ml, mr);
    let max_deg = 12.0;
    let angle_deg = m::beam_angle_deg(ml, mr, max_deg);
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
        let area = [w.x[0] + 0.1 * xw, w.y[0] + 0.15 * yh, w.x[1] - 0.1 * xw, w.y[1] - 0.1 * yh];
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
        let (x0, y0, x1, y1) = (r[0], r[1], r[2], r[3]);
        let (rw, rh) = (x1 - x0, y1 - y0);
        let xc = (x0 + x1) / 2.0;
        let px = |p: f64| p / w.sy;
        let mut c = Ctx { id: id.clone(), wid: wid.clone(), start, created: vec![], look };
        let mut fade_end = t_end;
        match mode.as_str() {
            "lever" => {
                let pv = a.pivot.unwrap_or([xc, y0 + 0.58 * rh]);
                if !pv.iter().all(|x| x.is_finite()) || pv[0] < x0 || pv[0] > x1 || pv[1] < y0 || pv[1] > y1 {
                    return Err(ToolError("pivot must lie inside the drawing area".into()));
                }
                let half = 0.47 * (pv[0] - x0).min(x1 - pv[0]) * 2.0;
                let k = 0.8 * half / al.max(ar); // world units per metre of arm
                let ang = format!("{id}_ang");
                // settling: a balanced beam starts tilted and comes to rest level; an unbalanced one tilts
                let a_fin = angle_deg.to_radians();
                let a_init = if balanced { 10f64.to_radians() } else { 0.0 };
                ensure_tracker(d, &ang, a_init)?;
                let t_m = t0;
                if balanced {
                    let steps = [(-0.45 * a_init, 0.45), (0.2 * a_init, 0.3), (0.0, 0.25)];
                    let (mut tt, mut from) = (t_m, a_init);
                    for (to, f) in steps {
                        tween(d, &ang, from, to, tt, dur * f)?;
                        tt += dur * f;
                        from = to;
                    }
                } else {
                    tween(d, &ang, 0.0, a_fin, t_m, dur)?;
                }
                let pt = |dist: f64| -> [String; 2] {
                    [format!("({})+({})*cos({ang})", n(pv[0]), n(dist)), format!("({})+({})*sin({ang})", n(pv[1]), n(dist))]
                };
                // pivot support: a triangle
                let (tw, th) = (0.05 * rw, 0.14 * rh);
                let tri = vec![p2(pv[0], pv[1] - 0.02 * rh), p2(pv[0] - tw, pv[1] - th), p2(pv[0] + tw, pv[1] - th)];
                if look {
                    // ground shadow, then the wedge's side face (depth) behind its lit front
                    let (ox, oy) = (px(look25::OBL_DX * 22.0) * w.sy / w.sx, px(look25::OBL_DY * 22.0));
                    let sh = look25::ellipse_pts(pv[0] + 0.5 * ox, pv[1] - th, tw + ox, px(9.0), 32);
                    let shadow = look25::poly(&format!("{id}_pivot_shadow"), "fulcrum shadow", &wid, &sh, P_SHADOW, 0.5, json!({"shadow": {"dx": 0, "dy": 0, "blur": 12, "color": P_SHADOW, "opacity": 0.5}}));
                    c.add(d, shadow, true)?;
                    let side = [p2(pv[0], pv[1] - 0.02 * rh), p2(pv[0] + tw, pv[1] - th), p2(pv[0] + tw + ox, pv[1] - th + oy), p2(pv[0] + ox, pv[1] - 0.02 * rh + oy)];
                    let sd = look25::poly(&format!("{id}_pivot_side"), "fulcrum side", &wid, &side.iter().map(|p| (p[0].parse().unwrap_or(0.0), p[1].parse().unwrap_or(0.0))).collect::<Vec<_>>(), &look25::shade(C_GROUND, -0.5), 1.0, Value::Null);
                    c.add(d, sd, true)?;
                }
                c.poly(d, "pivot", "pivot", tri, C_GROUND, Some(0.5))?;
                let alen = |f: f64| (0.08 + 0.17 * f / fl.max(fr)) * rh;
                // block sizes (world units) of the two loads: height grows with the force
                let bsz = |f: f64| (0.05 + 0.05 * f / fl.max(fr)) * rh;
                let bw = 16.0 / w.sx;
                if look {
                    // the beam as an extruded plank: lit top face behind, front face with thickness, soft shadow
                    let thick = px(11.0);
                    let (ox, oy) = (px(look25::OBL_DX * 14.0) * w.sy / w.sx, px(look25::OBL_DY * 14.0));
                    let sh = |p: [String; 2], dx: f64, dy: f64| -> [String; 2] { [format!("{}+({})", p[0], n(dx)), format!("{}+({})", p[1], n(dy))] };
                    let top = json!({"id": format!("{id}_beam_top"), "label": "beam top", "type": "polygon", "on": wid, "closed": true, "color": look25::shade(C_BODY, 0.45), "width": 0,
                        "fill": look25::shade(C_BODY, 0.4), "fill_opacity": 1.0, "points": [pt(-half), pt(half), sh(pt(half), ox, oy), sh(pt(-half), ox, oy)]});
                    c.add(d, top, false)?;
                    let end = json!({"id": format!("{id}_beam_end"), "label": "beam end", "type": "polygon", "on": wid, "closed": true, "color": look25::shade(C_BODY, -0.5), "width": 0,
                        "fill": look25::shade(C_BODY, -0.5), "fill_opacity": 1.0, "points": [sh(pt(half), 0.0, 0.0), sh(pt(half), ox, oy), sh(pt(half), ox, oy - thick), sh(pt(half), 0.0, -thick)]});
                    c.add(d, end, false)?;
                    let front = json!({"id": format!("{id}_beam"), "label": "beam", "type": "polygon", "on": wid, "closed": true, "color": look25::shade(C_BODY, 0.5), "width": 1.2,
                        "fill": C_BODY, "fill_opacity": 1.0, "points": [pt(-half), pt(half), sh(pt(half), 0.0, -thick), sh(pt(-half), 0.0, -thick)],
                        "style": {"gradient": {"kind": "linear", "angle": 90, "stops": [look25::shade(C_BODY, 0.25), look25::shade(C_BODY, -0.32)]}, "highlight": {"color": "#ffffff", "opacity": 0.35, "width": 1.5},
                            "shadow": {"dx": 3, "dy": 8, "blur": 10, "color": P_SHADOW, "opacity": 0.5}}});
                    c.add(d, front, false)?;
                } else {
                    c.seg(d, "beam", pt(-half), pt(half), C_BODY, 8.0, false)?;
                }
                let sides = [("load", -1.0, fl, al, ml, "left"), ("effort", 1.0, fr, ar, mr, "right")];
                for (nm, sg, f, arm, _mo, _side) in sides {
                    let dist = sg * arm * k;
                    let l = alen(f);
                    let top = |extra: f64| -> [String; 2] {
                        [format!("({})+({})*cos({ang})", n(pv[0]), n(dist)), format!("({})+({})*sin({ang})+({})", n(pv[1]), n(dist), n(extra))]
                    };
                    if look {
                        // the load sits on the beam as a shaded block that rides with it; the arrow presses on its top
                        let hb = bsz(f);
                        let cs = if nm == "load" { C_BODY } else { C_ACC };
                        let base = top(-px(3.0));
                        let up = |dx: f64, dy: f64| -> [String; 2] { [format!("{}+({})", base[0], n(dx)), format!("{}+({})", base[1], n(dy))] };
                        let (ox, oy) = (px(look25::OBL_DX * 12.0) * w.sy / w.sx, px(look25::OBL_DY * 12.0));
                        let (fc, tc, sc) = (look25::shade(cs, 0.0), look25::shade(cs, 0.35), look25::shade(cs, -0.45));
                        let sdid = format!("{id}_{nm}_block_side");
                        let side = json!({"id": sdid, "label": "load side", "type": "polygon", "on": wid, "closed": true, "color": sc, "width": 0, "fill": sc, "fill_opacity": 1.0,
                            "points": [up(bw, 0.0), up(bw + ox, oy), up(bw + ox, hb + oy), up(bw, hb)]});
                        c.add(d, side, false)?;
                        let fid = format!("{id}_{nm}_block");
                        let front = json!({"id": fid, "label": "load block", "type": "polygon", "on": wid, "closed": true, "color": look25::shade(cs, 0.5), "width": 1.2, "fill": fc, "fill_opacity": 1.0,
                            "points": [up(-bw, 0.0), up(bw, 0.0), up(bw, hb), up(-bw, hb)],
                            "style": {"gradient": {"kind": "linear", "angle": 90, "stops": [look25::shade(cs, 0.3), look25::shade(cs, -0.3)]}, "highlight": {"color": "#ffffff", "opacity": 0.3, "width": 1.5}}});
                        c.add(d, front, false)?;
                        let tpid = format!("{id}_{nm}_block_top");
                        let topf = json!({"id": tpid, "label": "load top", "type": "polygon", "on": wid, "closed": true, "color": tc, "width": 0, "fill": tc, "fill_opacity": 1.0,
                            "points": [up(-bw, hb), up(bw, hb), up(bw + ox, hb + oy), up(-bw + ox, hb + oy)]});
                        c.add(d, topf, false)?;
                        let shift = |p: [String; 2]| -> [String; 2] { [p[0].clone(), format!("{}+({})", p[1], n(hb + oy))] };
                        c.seg(d, &format!("{nm}_arrow"), shift(top(l)), shift(top(0.0)), C_FORCE, 5.0, true)?;
                        c.text(d, &format!("{nm}_arrow_lbl"), &format!("{} N", f3(f)), shift(top(l + px(26.0))), C_FORCE, "center")?;
                        continue;
                    }
                    c.seg(d, &format!("{nm}_arrow"), top(l), top(0.0), C_FORCE, 5.0, true)?;
                    c.text(d, &format!("{nm}_arrow_lbl"), &format!("{} N", f3(f)), top(l + px(26.0)), C_FORCE, "center")?;
                }
                let lbl = |f: f64, arm: f64, mo: f64| format!("{} N x {} m = {} N m", f3(f), f3(arm), f3(mo));
                c.text(d, "moment_left", &format!("left: {}", lbl(fl, al, ml)), p2(pv[0], pv[1] - th - px(34.0)), C_VEL, "center")?;
                c.text(d, "moment_right", &format!("right: {}", lbl(fr, ar, mr)), p2(pv[0], pv[1] - th - px(70.0)), C_ACC, "center")?;
                let verdict = if balanced {
                    format!("balanced: {} N m = {} N m", f3(ml), f3(mr))
                } else {
                    format!("net moment {} N m, {} end goes down", f3((ml - mr).abs()), if ml > mr { "left" } else { "right" })
                };
                c.text(d, "verdict", &verdict, p2(pv[0], pv[1] - th - px(106.0)), C_TEXT, "center")?;
                c.text(d, "ma_lbl", &format!("MA = {} m / {} m = {} x", f3(ar), f3(al), f3(m::lever_ma(ar, al))), p2(pv[0], pv[1] - th - px(142.0)), C_BODY, "center")?;
                fade_end = t_end;
                data = json!({"mode": "lever", "moment_left": ml, "moment_right": mr, "net_moment": ml - mr, "balanced": balanced,
                    "tilt": if balanced { "level" } else if ml > mr { "left" } else { "right" }, "beam_angle_deg": angle_deg,
                    "ma": m::lever_ma(ar, al), "effort": fr, "load": fl, "left": {"force": fl, "arm": al}, "right": {"force": fr, "arm": ar},
                    "tracker": ang, "pivot": pv});
                summary = format!("lever `{id}`: {} N m vs {} N m, {}", f3(ml), f3(mr), if balanced { "balanced" } else { "tilts" });
            }
            "pulley" => {
                let effort = m::pulley_effort(load, nseg);
                let rope = m::pulley_rope(lift, nseg);
                let h = format!("{id}_h");
                ensure_tracker(d, &h, 0.0)?;
                tween(d, &h, 0.0, 1.0, t0, dur)?;
                let ceil = y0 + 0.85 * rh;
                let rr = 0.08 * rh;
                let lw = 0.25 * rh; // drawn lift
                let (yb, bh) = (y0 + 0.2 * rh, 0.12 * rh);
                let bw = 0.08 * rw;
                let top = |dy: f64| format!("({})+({})*{h}", n(yb + bh + dy), n(lw));
                let (xs, xe): (Vec<f64>, f64);
                c.seg(d, "ceiling", p2(x0 + 0.25 * rw, ceil), p2(x1 - 0.25 * rw, ceil), C_GROUND, 8.0, false)?;
                if movable {
                    xs = (0..nseg).map(|i| xc + (i as f64 - (nseg as f64 - 1.0) / 2.0) * 2.0 * rr).collect();
                    xe = *xs.last().unwrap_or(&xc);
                    let bx = xc;
                    // moving pulley wheel on top of the load
                    let cy = |dy: f64| format!("({})+({})*{h}", n(yb + bh + rr + dy), n(lw));
                    let pts: Vec<[String; 2]> = (0..24).map(|k| {
                        let ak = std::f64::consts::TAU * k as f64 / 24.0;
                        [n(bx + rr * ak.cos()), format!("{}+({})", cy(0.0), n(rr * ak.sin()))]
                    }).collect();
                    c.poly(d, "wheel", "movable pulley", pts, C_WHEEL, Some(0.5))?;
                    for (i, &x) in xs.iter().enumerate() {
                        c.seg(d, &format!("rope{}", i + 1), p2(x, ceil), [n(x), top(0.0)], C_MUTED, 3.0, false)?;
                    }
                    c.seg(d, "effort_arrow", p2(xe, ceil), p2(xe, ceil + 0.13 * rh), C_ACC, 5.0, true)?;
                    c.text(d, "effort_arrow_lbl", &format!("effort = {} N", f3(effort)), p2(xe + 0.02 * rw, ceil + 0.15 * rh), C_ACC, "left")?;
                } else {
                    let (cxp, cyp) = (xc, ceil - rr);
                    xe = cxp + rr;
                    c.poly(d, "wheel", "fixed pulley", ring([cxp, cyp], rr), C_WHEEL, Some(0.5))?;
                    c.seg(d, "rope1", p2(cxp - rr, cyp), [n(cxp - rr), top(0.0)], C_MUTED, 3.0, false)?;
                    let ye = format!("({})-({})*{h}", n(cyp - 0.1 * rh), n(lw));
                    c.seg(d, "rope_pull", p2(xe, cyp), [n(xe), ye.clone()], C_MUTED, 3.0, false)?;
                    c.seg(d, "effort_arrow", [n(xe), ye.clone()], [n(xe), format!("{ye}-({})", n(0.13 * rh))], C_ACC, 5.0, true)?;
                    c.text(d, "effort_arrow_lbl", &format!("effort = {} N", f3(effort)), [n(xe + 0.02 * rw), format!("{ye}-({})", n(0.08 * rh))], C_ACC, "left")?;
                }
                let bx = if movable { xc } else { xc - rr };
                let bt = |dy: f64| format!("({})+({})*{h}", n(yb + dy), n(lw));
                c.poly(d, "load", "load", vec![[n(bx - bw), bt(0.0)], [n(bx + bw), bt(0.0)], [n(bx + bw), bt(bh)], [n(bx - bw), bt(bh)]], C_BODY, Some(0.6))?;
                c.text(d, "load_lbl", &format!("W = {} N", f3(load)), [n(bx), bt(bh / 2.0 - px(10.0))], C_TEXT, "center")?;
                c.text(d, "ma_lbl", &format!("MA = {} x   effort = W / n = {} N (n = {} segments)", nseg, f3(effort), nseg), p2(xc, y0 + 0.08 * rh), C_BODY, "center")?;
                c.text(d, "rope_lbl", &format!("rope pulled = {} x {} m = {} m", nseg, f3(lift), f3(rope)), p2(xc, y0 + 0.08 * rh - px(36.0)), C_VEL, "center")?;
                data = json!({"mode": "pulley", "kind": if movable { "movable" } else { "fixed" }, "segments": nseg, "load": load, "effort": effort,
                    "ma": f64::from(nseg), "lift": lift, "rope_distance": rope, "tracker": h});
                summary = format!("pulley `{id}`: {} segments, effort {} N for a {} N load", nseg, f3(effort), f3(load));
            }
            _ => {
                let ma = m::ramp_ma(len, hgt);
                let effort = load / ma;
                let ang_deg = (hgt / len).asin().to_degrees();
                let h = format!("{id}_h");
                ensure_tracker(d, &h, 0.0)?;
                tween(d, &h, 0.0, 1.0, t0, dur)?;
                let (xa, ya) = (x0 + 0.1 * rw, y0 + 0.2 * rh);
                let xb = x1 - 0.1 * rw;
                // draw to proportion where it fits: scale metres uniformly
                let kk = ((xb - xa) / (len * (1.0 - (hgt / len).powi(2)).sqrt())).min(0.6 * rh / hgt);
                let (bxx, byy) = (len * (1.0 - (hgt / len).powi(2)).sqrt() * kk, hgt * kk);
                let (xt, yt2) = (xa + bxx, ya + byy);
                c.poly(d, "ramp", "ramp", vec![p2(xa, ya), p2(xt, ya), p2(xt, yt2)], C_GROUND, Some(0.35))?;
                let u = |a: f64, b: f64| format!("({})+({})*{h}", n(a), n(b));
                let (sx0, sy0, sx1, sy1) = (xa + 0.12 * bxx, ya + 0.12 * byy, xa + 0.62 * bxx, ya + 0.62 * byy);
                let (bxe, bye) = (u(sx0, sx1 - sx0), u(sy0, sy1 - sy0));
                let bobj = json!({"id": format!("{id}_block"), "label": "load", "type": "point", "on": wid, "x": bxe, "y": bye, "radius": 14, "color": C_BODY});
                c.add(d, bobj, true)?;
                let (ux, uy) = (bxx / len / kk, byy / len / kk);
                let al_ = 0.2 * rh;
                c.seg(d, "effort_arrow", [bxe.clone(), bye.clone()], [format!("{bxe}+({})", n(ux * al_)), format!("{bye}+({})", n(uy * al_))], C_ACC, 5.0, true)?;
                c.text(d, "effort_arrow_lbl", &format!("effort = {} N", f3(effort)), p2(xa + 0.3 * bxx, ya - px(34.0)), C_ACC, "center")?;
                c.text(d, "len_lbl", &format!("L = {} m", f3(len)), p2(xa + 0.3 * bxx - px(30.0), ya + 0.5 * byy + px(30.0)), C_VEL, "right")?;
                c.text(d, "h_lbl", &format!("h = {} m", f3(hgt)), p2(xt + px(14.0), ya + 0.5 * byy), C_VEL, "left")?;
                c.text(d, "ma_lbl", &format!("MA = L / h = {} m / {} m = {} x", f3(len), f3(hgt), f3(ma)), p2(xc, y0 + 0.04 * rh), C_BODY, "center")?;
                c.text(d, "load_lbl", &format!("W = {} N", f3(load)), p2(xa + 0.1 * bxx, ya + 0.25 * byy + px(40.0)), C_TEXT, "right")?;
                data = json!({"mode": "ramp", "load": load, "length": len, "height": hgt, "ma": ma, "effort": effort, "angle_deg": ang_deg, "rope_distance": null, "tracker": h});
                summary = format!("ramp `{id}`: MA {}, effort {} N for a {} N load", f3(ma), f3(effort), f3(load));
            }
        }
        data["duration"] = json!(dur);
        data["start"] = json!(start);
        data["motion_starts"] = json!(r3(t0));
        data["motion_end"] = json!(r3(t_end));
        data["end"] = json!(r3(t_end));
        created = c.created.clone();
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, fade_end);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    Ok(Outcome::new(summary).created(created).data(data))
}
