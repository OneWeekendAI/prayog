//! Physics toolset, part 14: `phys_cm`. Centre of mass of a system of point masses and its motion. The bodies move ballistically (given
//! velocities, optional uniform gravity); the CM is drawn as a distinct marker with its own trail and velocity arrow, and live readouts
//! show M, x_cm, y_cm, v_cm and P. An optional internal explosion splits one body into two fragments with momentum conserved: the CM
//! path is unchanged. The maths lives in `crate::physics::cm`; the motion is played by one tracker `<id>_t` (physical seconds).
use super::build::n;
use super::physics::*;
use super::physics_look::{auto_look, is_25d, put_plate_rect};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::cm::{self as m, Body};
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

const C_CM: &str = "#ffffff";
const PALETTE: [&str; 6] = ["#58c4dd", "#ff8a65", "#81c784", "#ba68c8", "#4dd0e1", "#f06292"];
const FRAG_B: &str = "#ffee58";

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_cm", "physics", 2, "Centre of mass of a system of 2 to 6 point masses, animated. `masses` is a list of `{m, x, y, vx, vy}` (kg, m, m/s). The bodies move ballistically with their velocities; `g_on: true` adds uniform gravity g downward (no floor; the picture fits the whole path). The CM is a distinct white cross marker with its own trail, a velocity arrow and a label, thin dashed lines join it to the bodies. Live readouts: M_total = sum m, x_cm = sum m x / M, y_cm = sum m y / M, v_cm = sum m v / M and the total momentum P = M v_cm (units m, kg, m/s, kg m/s). Fact shown: with no external force v_cm is constant (internal forces cancel in pairs); under gravity a_cm = g and the CM follows the parabola x_cm(t) = x_cm(0) + v_cm t, y_cm(t) = y_cm(0) + v_cm,y t - g t^2 / 2 whatever the bodies do among themselves. Optional `explode_at` (s): body `explode_body` (0-based, default 0) splits into two fragments (mass fraction `explode_frac`, relative speed `explode_speed` m/s along `explode_angle` degrees) with momentum conserved, so the CM keeps its original path. Returns M, the CM position and velocity at t = 0 and at the end, P, the CM map to the scene (`map`: world = o + k * metres) and the drawn pieces.", CmArgs, r#"{"id":"cm","masses":[{"m":1,"x":0,"y":0,"vx":2,"vy":1},{"m":2,"x":4,"y":0,"vx":-1,"vy":2},{"m":3,"x":2,"y":3,"vx":0,"vy":-1}]}"#, phys_cm)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MassArg {
    /// Mass in kg.
    pub m: f64,
    /// Start position in m (default 0).
    pub x: Option<f64>,
    pub y: Option<f64>,
    /// Start velocity in m/s (default 0).
    pub vx: Option<f64>,
    pub vy: Option<f64>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CmArgs {
    /// Id prefix (default `cm`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// 2 to 6 point masses `{m, x, y, vx, vy}`.
    pub masses: Vec<MassArg>,
    /// Uniform gravity on all bodies (default false: no external force).
    pub g_on: Option<bool>,
    /// Gravity in m/s^2 (default 9.81; only with `g_on`).
    pub g: Option<f64>,
    /// Physical time shown in s (default 4).
    pub t_end: Option<f64>,
    /// Time of an internal explosion in s, between 0 and `t_end`: one body splits into two fragments.
    pub explode_at: Option<f64>,
    /// Index (0-based) of the body that explodes (default 0).
    pub explode_body: Option<usize>,
    /// Relative speed of the two fragments in m/s (default 4).
    pub explode_speed: Option<f64>,
    /// Direction the fragments fly apart, degrees from +x (default 90).
    pub explode_angle: Option<f64>,
    /// Mass fraction of the first fragment, 0 to 1 exclusive (default 0.5).
    pub explode_frac: Option<f64>,
    /// Drawing area `[x_min, y_min, x_max, y_max]` in world metres (default: inset in the world).
    pub rect: Option<[f64; 4]>,
    /// Drawing area `[width, height]` in metres, centred in the world (instead of `rect`).
    pub size: Option<[f64; 2]>,
    /// Look: `2.5d` (default; inherits the world's `style`) or `flat`.
    pub style: Option<String>,
    /// Seconds the motion lasts on screen (default 8).
    pub duration: Option<f64>,
    /// Fade every object this tool created out over 0.45 s, ending when the motion ends (default false).
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline); the motion starts 0.8 s later.
    pub start: Option<f64>,
}

fn f2(v: f64) -> String {
    n((v * 100.0).round() / 100.0)
}
fn f3(v: f64) -> String {
    n((v * 1000.0).round() / 1000.0)
}
fn p2(x: f64, y: f64) -> [String; 2] {
    [n(x), n(y)]
}
fn fin(v: Option<f64>, default: f64, what: &str) -> Result<f64> {
    let x = v.unwrap_or(default);
    if x.is_finite() {
        Ok(x)
    } else {
        Err(ToolError(format!("{what} must be a finite number")))
    }
}

fn letter(i: usize) -> String {
    ((b'A' + i as u8) as char).to_string()
}

/// One drawn body over a time span: a body, or a fragment from the explosion on.
struct Piece {
    label: String,
    b: Body,
    tf: f64,
    tt: f64,
    color: &'static str,
    /// Fades out at `tt` (the shell that explodes).
    gone: bool,
}

struct Ctx {
    id: String,
    wid: String,
    created: Vec<String>,
}

impl Ctx {
    fn add(&mut self, d: &mut Doc, v: Value, fade: bool, at: f64, dur: f64) -> Result<String> {
        let id = v["id"].as_str().unwrap_or_default().to_string();
        fresh_check(d, &id)?;
        put(d, v);
        reveal(d, &id, at, dur, fade);
        self.created.push(id.clone());
        Ok(id)
    }
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, d: &mut Doc, name: &str, text: &str, at: [String; 2], size: f64, color: &str, align: &str, t: f64, dur: f64) -> Result<String> {
        let v = text_obj(&format!("{}_{name}", self.id), &self.wid.clone(), text, at, size, color, align);
        self.add(d, v, false, t, dur)
    }
}

fn phys_cm(s: &mut Session, a: CmArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "cm".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let dur = fin(a.duration, 8.0, "duration")?;
    check_pos(dur, "duration")?;
    let t_end = fin(a.t_end, 4.0, "t_end")?;
    check_pos(t_end, "t_end")?;
    if !(2..=6).contains(&a.masses.len()) {
        return Err(ToolError("`masses` needs 2 to 6 bodies".into()));
    }
    let mut bodies: Vec<Body> = vec![];
    for (i, b) in a.masses.iter().enumerate() {
        check_pos(b.m, &format!("masses[{i}].m"))?;
        let v = [b.x.unwrap_or(0.0), b.y.unwrap_or(0.0), b.vx.unwrap_or(0.0), b.vy.unwrap_or(0.0)];
        if v.iter().any(|x| !x.is_finite()) {
            return Err(ToolError(format!("masses[{i}] has a non-finite x, y, vx or vy")));
        }
        bodies.push(Body { m: b.m, x: v[0], y: v[1], vx: v[2], vy: v[3] });
    }
    let g_on = a.g_on.unwrap_or(false);
    if a.g.is_some() && !g_on {
        return Err(ToolError("`g` only with `g_on: true`".into()));
    }
    let g = if g_on { fin(a.g, m::G, "g")? } else { 0.0 };
    if g_on {
        check_pos(g, "g")?;
    }
    let exploding = a.explode_at.is_some();
    if !exploding && (a.explode_body.is_some() || a.explode_speed.is_some() || a.explode_angle.is_some() || a.explode_frac.is_some()) {
        return Err(ToolError("`explode_body`, `explode_speed`, `explode_angle` and `explode_frac` need `explode_at`".into()));
    }
    let te = a.explode_at.unwrap_or(0.0);
    let (eb, eu, ea, ef) = (a.explode_body.unwrap_or(0), fin(a.explode_speed, 4.0, "explode_speed")?, fin(a.explode_angle, 90.0, "explode_angle")?, fin(a.explode_frac, 0.5, "explode_frac")?);
    if exploding {
        if !(te > 0.0 && te < t_end) {
            return Err(ToolError(format!("`explode_at` must be between 0 and t_end = {} s", f3(t_end))));
        }
        if eb >= bodies.len() {
            return Err(ToolError(format!("`explode_body` is 0 to {}", bodies.len() - 1)));
        }
        if !(ef > 0.0 && ef < 1.0) {
            return Err(ToolError("`explode_frac` is between 0 and 1".into()));
        }
        if eu < 0.0 {
            return Err(ToolError("`explode_speed` must be 0 or more".into()));
        }
    }
    // ---- the pieces drawn
    let mut pieces: Vec<Piece> = vec![];
    let mut frag_info: Vec<Value> = vec![];
    for (i, b) in bodies.iter().enumerate() {
        if exploding && i == eb {
            pieces.push(Piece { label: letter(i), b: *b, tf: 0.0, tt: te, color: PALETTE[i % 6], gone: true });
            let (bx, by) = m::ballistic(b, g, te);
            let (bvx, bvy) = m::ballistic_v(b, g, te);
            let shell = Body { m: b.m, x: bx, y: by, vx: bvx, vy: bvy };
            let (dx, dy) = (ea.to_radians().cos(), ea.to_radians().sin());
            let (fa, fb) = m::explode(&shell, ef, eu, dx, dy);
            for (k, (f, col)) in [(fa, PALETTE[i % 6]), (fb, FRAG_B)].into_iter().enumerate() {
                frag_info.push(json!({"m": f.m, "x": f.x, "y": f.y, "vx": f.vx, "vy": f.vy, "piece": pieces.len(), "name": if k == 0 { "a" } else { "b" }}));
                pieces.push(Piece { label: format!("{}{}", letter(i), if k == 0 { "a" } else { "b" }), b: f, tf: te, tt: t_end, color: col, gone: false });
            }
        } else {
            pieces.push(Piece { label: letter(i), b: *b, tf: 0.0, tt: t_end, color: PALETTE[i % 6], gone: false });
        }
    }
    let mt = m::total_mass(&bodies);
    let (xc, yc) = m::cm_pos(&bodies);
    let (vcx, vcy) = m::cm_vel(&bodies);
    let (px_t, py_t) = m::momentum(&bodies);
    let (xce, yce) = m::cm_at(&bodies, g, t_end);
    let (vcxe, vcye) = (vcx, vcy - g * t_end);
    let arrow_s = 0.6; // arrow length in seconds of v_cm
    // ---- extents of everything drawn (metres)
    let (mut xmin, mut xmax, mut ymin, mut ymax) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    let mut grow = |x: f64, y: f64| {
        xmin = xmin.min(x);
        xmax = xmax.max(x);
        ymin = ymin.min(y);
        ymax = ymax.max(y);
    };
    for i in 0..=80 {
        let t = t_end * i as f64 / 80.0;
        for p in &pieces {
            if t >= p.tf - 1e-12 && t <= p.tt + 1e-12 {
                let (x, y) = m::ballistic(&p.b, g, t - p.tf);
                grow(x, y);
            }
        }
        let (x, y) = m::cm_at(&bodies, g, t);
        grow(x, y);
        grow(x + arrow_s * vcx, y + arrow_s * (vcy - g * t));
    }
    let ext_w = (xmax - xmin).max(0.5);
    let ext_h = (ymax - ymin).max(0.5);
    let tt = format!("{id}_t");
    let mut data = json!({});
    let mut created: Vec<String> = vec![];
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let look = is_25d(&w, &a.style)?;
        let (xw, yh) = (w.x[1] - w.x[0], w.y[1] - w.y[0]);
        let start = default_start(d, a.start);
        let t0 = start + 0.8;
        let t_end_s = t0 + dur + 0.5;
        let area = [w.x[0] + 0.04 * xw, w.y[0] + 0.05 * yh, w.x[1] - 0.04 * xw, w.y[1] - 0.05 * yh];
        let rc = match (a.rect, a.size) {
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
        if !rc.iter().all(|x| x.is_finite()) || rc[2] <= rc[0] || rc[3] <= rc[1] {
            return Err(ToolError("rect is [x_min, y_min, x_max, y_max] with max above min".into()));
        }
        if rc[0] < w.x[0] - e || rc[2] > w.x[1] + e || rc[1] < w.y[0] - e || rc[3] > w.y[1] + e {
            return Err(ToolError(format!("the drawing does not fit in the world: rect {:?} m is outside x {}..{} m, y {}..{} m", rc, n(w.x[0]), n(w.x[1]), n(w.y[0]), n(w.y[1]))));
        }
        let px = |p: f64| p / w.sy;
        let pxx = |p: f64| p / w.sx;
        let (rw, rh) = (rc[2] - rc[0], rc[3] - rc[1]);
        if rh < px(300.0) || rw < pxx(560.0) {
            return Err(ToolError("the drawing area is too small for the picture and the readouts: enlarge `rect` or `size`".into()));
        }
        let split = rc[0] + 0.52 * rw;
        let gap = pxx(10.0);
        let ap = [rc[0], rc[1], split - gap / 2.0, rc[3]];
        let rp = [split + gap / 2.0, rc[1], rc[2], rc[3]];
        // fit the whole path in the arena, one scale for x and y
        let (aw_px, ah_px) = ((ap[2] - ap[0]) * w.sx, (ap[3] - ap[1]) * w.sy);
        let (ml, mr, mb, mtp) = (60.0, 120.0, 56.0, 96.0);
        let (av_w, av_h) = (aw_px - ml - mr, ah_px - mb - mtp);
        let k = (av_w / ext_w).min(av_h / ext_h).min(260.0);
        let (offx, offy) = (ml + (av_w - ext_w * k) / 2.0, mb + (av_h - ext_h * k) / 2.0);
        let (kx, ky) = (k / w.sx, k / w.sy);
        let ox = ap[0] + offx / w.sx - kx * xmin;
        let oy = ap[1] + offy / w.sy - ky * ymin;
        // the motion: one tracker, physical seconds
        ensure_tracker(d, &tt, 0.0)?;
        tween(d, &tt, 0.0, t_end, t0, dur)?;
        let mut c = Ctx { id: id.clone(), wid: wid.clone(), created: vec![] };
        for (nm, p) in [("arena", ap), ("readout", rp)] {
            let pid = format!("plate_{id}_{nm}");
            if look {
                put_plate_rect(d, &pid, &wid, &w, p, start, &mut c.created)?;
            } else {
                let q = vec![p2(p[0], p[1]), p2(p[2], p[1]), p2(p[2], p[3]), p2(p[0], p[3])];
                c.add(d, json!({"id": pid, "label": "panel", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 2, "points": q}), true, start, 0.8)?;
            }
        }
        let wx = |x: f64| ox + kx * x;
        let wy = |y: f64| oy + ky * y;
        let sec = |t: f64| t0 + dur * t / t_end; // scene time of physical time t
        // expressions in the tracker
        let tr = format!("({tt})");
        let piece_xy = |p: &Piece| -> [String; 2] {
            let tau = if p.tf > 0.0 { format!("max({tr}-{},0)", n(p.tf)) } else { tr.clone() };
            [format!("({})+({})*{tau}", n(wx(p.b.x)), n(kx * p.b.vx)), format!("({})+({})*{tau}-({})*{tau}^2", n(wy(p.b.y)), n(ky * p.b.vy), n(ky * 0.5 * g))]
        };
        let cm_x = format!("({})+({})*{tr}", n(wx(xc)), n(kx * vcx));
        let cm_y = format!("({})+({})*{tr}-({})*{tr}^2", n(wy(yc)), n(ky * vcy), n(ky * 0.5 * g));
        // caption
        c.text(d, "caption", "Centre of mass of the system", p2(ap[0] + pxx(26.0), ap[3] - px(36.0)), 20.0, C_TEXT, "left", start, 0.8)?;
        // trails (drawn growing in step with the motion), then the dashed CM lines, then the bodies
        let max_m = bodies.iter().map(|b| b.m).fold(0.0, f64::max);
        for (j, p) in pieces.iter().enumerate() {
            let ns = 60;
            let pts: Vec<[String; 2]> = (0..=ns)
                .map(|i| {
                    let t = p.tf + (p.tt - p.tf) * i as f64 / ns as f64;
                    let (x, y) = m::ballistic(&p.b, g, t - p.tf);
                    p2(wx(x), wy(y))
                })
                .collect();
            let tid = format!("{id}_p{j}_trail");
            fresh_check(d, &tid)?;
            put(d, json!({"id": tid, "label": "trail", "type": "polyline", "on": wid, "closed": false, "color": p.color, "width": 2.5, "points": pts}));
            let aid = action_id(d, &format!("create_{tid}"));
            d.timeline_mut().push(json!({"id": aid, "action": "create", "target": tid, "start": r3(sec(p.tf)), "duration": r3(dur * (p.tt - p.tf) / t_end), "ease": "linear"}));
            c.created.push(tid);
        }
        let cmpts: Vec<[String; 2]> = (0..=80)
            .map(|i| {
                let (x, y) = m::cm_at(&bodies, g, t_end * i as f64 / 80.0);
                p2(wx(x), wy(y))
            })
            .collect();
        let ctid = format!("{id}_cm_trail");
        fresh_check(d, &ctid)?;
        put(d, json!({"id": ctid, "label": "centre of mass path", "type": "polyline", "on": wid, "closed": false, "color": C_CM, "width": 4, "dash": [10, 7], "points": cmpts}));
        let aid = action_id(d, &format!("create_{ctid}"));
        d.timeline_mut().push(json!({"id": aid, "action": "create", "target": ctid, "start": r3(t0), "duration": r3(dur), "ease": "linear"}));
        c.created.push(ctid);
        for (j, p) in pieces.iter().enumerate() {
            let (at, fd) = if p.tf > 0.0 { (sec(p.tf), 0.2) } else { (start, 0.8) };
            let lid = format!("{id}_p{j}_line");
            let mut sg = seg_obj(&lid, &wid, piece_xy(p), [cm_x.clone(), cm_y.clone()], p.color, 1.5, false);
            sg["dash"] = json!([5, 6]);
            sg["label"] = json!("line to the centre of mass");
            c.add(d, sg, false, at, fd)?;
            if p.gone {
                fade_out(d, &lid, sec(p.tt), 0.2);
            }
        }
        for (j, p) in pieces.iter().enumerate() {
            let (at, fd) = if p.tf > 0.0 { (sec(p.tf), 0.2) } else { (start, 0.8) };
            let r = 12.0 + 7.0 * (p.b.m / max_m).sqrt();
            let [bx, by] = piece_xy(p);
            let pid = format!("{id}_p{j}");
            c.add(d, json!({"id": pid, "label": "body", "type": "point", "on": wid, "x": bx.clone(), "y": by.clone(), "radius": r, "color": p.color}), true, at, fd)?;
            // the two fragments start on the same spot: their beads carry no letter (the readouts name them by colour)
            let lb = if p.tf > 0.0 { None } else { Some(c.text(d, &format!("p{j}_lbl"), &p.label, [bx.clone(), format!("{by}-({})", n(px(7.5)))], 17.0, "#0b1020", "center", at, fd)?) };
            if p.gone {
                fade_out(d, &pid, sec(p.tt), 0.2);
                if let Some(lb) = lb {
                    fade_out(d, &lb, sec(p.tt), 0.2);
                }
            }
        }
        // the centre of mass: a cross on a bead, a velocity arrow, a label
        let arm = 15.0;
        let cid = format!("{id}_cm");
        c.add(d, json!({"id": format!("{cid}_h"), "label": "CM cross", "type": "segment", "on": wid, "from": [format!("{cm_x}-({})", n(pxx(arm))), cm_y.clone()], "to": [format!("{cm_x}+({})", n(pxx(arm))), cm_y.clone()], "color": C_CM, "width": 3}), false, start, 0.8)?;
        c.add(d, json!({"id": format!("{cid}_v"), "label": "CM cross", "type": "segment", "on": wid, "from": [cm_x.clone(), format!("{cm_y}-({})", n(px(arm)))], "to": [cm_x.clone(), format!("{cm_y}+({})", n(px(arm)))], "color": C_CM, "width": 3}), false, start, 0.8)?;
        c.add(d, json!({"id": cid, "label": "centre of mass", "type": "point", "on": wid, "x": cm_x.clone(), "y": cm_y.clone(), "radius": 7, "color": C_CM}), true, start, 0.8)?;
        c.text(d, if g_on || vcx.abs() + vcy.abs() > 1e-9 { "vcm_lbl" } else { "legend" }, if g_on || vcx.abs() + vcy.abs() > 1e-9 { "white cross: CM,  gold arrow: v_cm" } else { "white cross: CM,  dashed: to bodies" }, p2(ap[0] + pxx(26.0), ap[3] - px(68.0)), 17.0, C_MUTED, "left", start, 0.8)?;
        let moving = vcx.abs() + vcy.abs() > 1e-9 || g_on;
        if moving {
            let tipx = format!("{cm_x}+({})", n(kx * arrow_s * vcx));
            let tipy = if g_on { format!("{cm_y}+({})-({})*{tr}", n(ky * arrow_s * vcy), n(ky * arrow_s * g)) } else { format!("{cm_y}+({})", n(ky * arrow_s * vcy)) };
            let mut va = seg_obj(&format!("{id}_vcm"), &wid, [cm_x.clone(), cm_y.clone()], [tipx, tipy], C_BODY, 5.0, true);
            va["label"] = json!("v_cm");
            c.add(d, va, false, start, 0.8)?;
        }
        // ---- readouts
        let live = |e: &str, fm: &str| format!("{{{e}:{fm}}}");
        let xe = format!("({})+({})*{tr}", n(xc), n(vcx));
        let ye = format!("({})+({})*{tr}-({})*{tr}^2", n(yc), n(vcy), n(0.5 * g));
        let vye = format!("(({})-({})*{tr})", n(vcy), n(g));
        let mut lines: Vec<(String, &str)> = vec![
            (format!("M_total = Σm = {} kg", f3(mt)), C_TEXT),
            (format!("t = {} s", live(&tr, ".2f")), C_MUTED),
            ("CM = Σ m r / M".to_string(), C_MUTED),
            (format!("x_cm = {} m", live(&xe, ".2f")), C_CM),
            (format!("y_cm = {} m", live(&ye, ".2f")), C_CM),
            (format!("v_cm = ({}, {}) m/s", live(&n(vcx), ".2f"), live(&vye, ".2f")), C_BODY),
            (format!("P = M v_cm = ({}, {}) kg·m/s", live(&n(px_t), ".2f"), live(&format!("({})*{vye}", n(mt)), ".2f")), C_ACC),
        ];
        if g_on {
            lines.push((format!("a_cm = g = {} m/s² down", f2(g)), C_FORCE));
            lines.push(("the CM follows a parabola".into(), C_MUTED));
        } else {
            lines.push(("no external force: v_cm is constant".into(), C_ACC));
            lines.push(("internal forces cancel in pairs".into(), C_MUTED));
        }
        if exploding {
            lines.push((format!("t = {} s: {} explodes", f3(te), letter(eb)), C_FORCE));
            lines.push(("P kept, CM path unchanged".into(), C_MUTED));
        }
        for (i, b) in bodies.iter().enumerate() {
            lines.push((format!("{}: {} kg, vx {} m/s, vy {} m/s", letter(i), f3(b.m), f2(b.vx), f2(b.vy)), PALETTE[i % 6]));
        }
        for p in pieces.iter().filter(|p| p.tf > 0.0) {
            lines.push((format!("{}: {} kg, vx {} m/s, vy {} m/s", p.label, f3(p.b.m), f2(p.b.vx), f2(p.b.vy)), p.color));
        }
        let nl = lines.len() as f64;
        let step = (((rp[3] - rp[1]) / px(1.0) - 60.0) / nl).min(34.0);
        for (i, (text, col)) in lines.iter().enumerate() {
            if text.contains('{') {
                crate::tools::text::check_template(d, text).map_err(|e| ToolError(format!("internal readout template: {}", e.0)))?;
            }
            c.text(d, &format!("readout{}", i + 1), text, [n(rp[0] + pxx(22.0)), n(rp[3] - px(36.0 + step * i as f64))], 17.0, col, "left", start, 0.8)?;
        }
        let piece_json: Vec<Value> = pieces.iter().enumerate().map(|(j, p)| json!({"object": format!("{id}_p{j}"), "label": p.label, "m": p.b.m, "t_from": p.tf, "t_to": p.tt, "x": p.b.x, "y": p.b.y, "vx": p.b.vx, "vy": p.b.vy})).collect();
        data = json!({"M": mt, "x_cm": xc, "y_cm": yc, "vx_cm": vcx, "vy_cm": vcy, "v_cm": vcx.hypot(vcy), "Px": px_t, "Py": py_t, "P": px_t.hypot(py_t),
            "g": g, "t_end": t_end, "x_cm_end": xce, "y_cm_end": yce, "vx_cm_end": vcxe, "vy_cm_end": vcye, "a_cm": g,
            "exploded": exploding, "explode_at": a.explode_at, "fragments": frag_info, "pieces": piece_json, "marker": cid, "tracker": tt,
            "map": {"ox": ox, "oy": oy, "kx": kx, "ky": ky}, "duration": dur, "start": start, "motion_starts": r3(t0), "motion_end": r3(t_end_s), "end": r3(t_end_s)});
        if look {
            auto_look(d, &c.created, &[]);
        }
        created = c.created.clone();
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, t_end_s);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    let summary = format!("centre of mass `{id}`: M = {} kg, r_cm = ({}, {}) m, v_cm = ({}, {}) m/s, P = ({}, {}) kg m/s{}", f3(mt), f3(xc), f3(yc), f3(vcx), f3(vcy), f3(px_t), f3(py_t), if exploding { ", explosion: CM path unchanged" } else { "" });
    Ok(Outcome::new(summary).created(created).data(data))
}
