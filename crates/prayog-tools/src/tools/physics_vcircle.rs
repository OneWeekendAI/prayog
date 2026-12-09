//! Physics toolset, part 12: `phys_vcircle`. A mass on a massless string in a vertical circle: complete loop, string going
//! slack (then a projectile) or a pendulum swing. The maths lives in `crate::physics::vcircle`; the angle `theta(t)` comes
//! from an RK4 table played as a chain of linear tweens on `<id>_th`, the free flight is driven by `<id>_tau`.
use super::build::n;
use super::physics::*;
use super::physics_look::{auto_look, hide_world_scale, is_25d, put_plate_rect};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::vcircle::{self as m, Regime};
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

const C_STRING: &str = "#e6d3a3";
const C_MASS: &str = "#58c4dd";
const C_PATH: &str = "#5b6b8c";

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_vcircle", "physics", 2, "Vertical circular motion: a mass `m` on a massless string of length `R` (a circle in a vertical plane), given the speed at the bottom `v_bottom` or at the top `v_top` (not both; default v_bottom = 1.2 sqrt(5 g R)). Energy: v^2 = v_b^2 - 2 g R (1 - cos theta); tension T = m v^2 / R + m g cos theta (theta from the bottom). Minimum speeds for a complete loop: v_top = sqrt(g R) (T_top = 0), v_bottom = sqrt(5 g R). Regimes: v_b >= sqrt(5gR) the mass loops (theta(t) from an RK4 table); sqrt(2gR) < v_b < sqrt(5gR) the string goes slack where T = 0, cos theta = (2 - v_b^2/(gR))/3, and the mass flies as a projectile (drawn); v_b <= sqrt(2gR) it swings like a pendulum. Draws the string, the tension T and weight mg vectors on the mass, and readouts with units (T_bottom, T_top, v_top, minimum speeds, slack angle) plus a live v and T. Returns the regime, tensions, speeds, slack angle and timing.", VCircleArgs, r#"{"id":"vc","m":0.5,"R":1,"v_bottom":7.5}"#, phys_vcircle)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VCircleArgs {
    /// Id prefix (default `vc`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// Mass in kg (default 0.5).
    pub m: Option<f64>,
    /// String length / circle radius in metres (default 1).
    #[serde(rename = "R")]
    pub r: Option<f64>,
    /// Speed at the bottom in m/s (default 1.2 sqrt(5 g R)). Give this or `v_top`.
    pub v_bottom: Option<f64>,
    /// Speed the mass would have at the top, in m/s (v_b = sqrt(v_top^2 + 4 g R)). Give this or `v_bottom`.
    pub v_top: Option<f64>,
    /// Gravity in m/s^2 (default 9.81).
    pub g: Option<f64>,
    /// Drawing area `[x_min, y_min, x_max, y_max]` in world metres (default: inset in the world).
    pub rect: Option<[f64; 4]>,
    /// Drawing area `[width, height]` in metres, centred in the world (instead of `rect`).
    pub size: Option<[f64; 2]>,
    /// Look: `2.5d` (default; inherits the world's `style`) or `flat`.
    pub style: Option<String>,
    /// Seconds the motion lasts on screen (default 8; shown in slow motion).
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
fn pos(v: Option<f64>, default: f64, what: &str) -> Result<f64> {
    let x = v.unwrap_or(default);
    check_pos(x, what)?;
    Ok(x)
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
    fn seg(&mut self, d: &mut Doc, name: &str, a: [String; 2], b: [String; 2], color: &str, width: f64, arrow: bool) -> Result<()> {
        let v = seg_obj(&format!("{}_{name}", self.id), &self.wid.clone(), a, b, color, width, arrow);
        self.add(d, v, false)
    }
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, d: &mut Doc, name: &str, text: &str, at: [String; 2], size: f64, color: &str, align: &str) -> Result<()> {
        let v = text_obj(&format!("{}_{name}", self.id), &self.wid.clone(), text, at, size, color, align);
        self.add(d, v, false)
    }
    #[allow(clippy::too_many_arguments)]
    fn poly(&mut self, d: &mut Doc, name: &str, label: &str, pts: Vec<[String; 2]>, color: &str, opacity: f64, closed: bool, width: f64) -> Result<()> {
        let mut v = json!({"id": format!("{}_{name}", self.id), "label": label, "type": "polygon", "on": self.wid, "closed": closed, "color": color, "width": if closed { 0.0 } else { width }, "points": pts});
        if closed {
            v["fill"] = json!(color);
            v["fill_opacity"] = json!(opacity);
        }
        self.add(d, v, true)
    }
}

fn phys_vcircle(s: &mut Session, a: VCircleArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "vc".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let dur = pos(a.duration, 8.0, "duration")?;
    let (mass, r, g) = (pos(a.m, 1.0 / 2.0, "m")?, pos(a.r, 1.0, "R")?, pos(a.g, m::G, "g")?);
    if a.v_bottom.is_some() && a.v_top.is_some() {
        return Err(ToolError("give `v_bottom` or `v_top`, not both".into()));
    }
    let vb = match (a.v_bottom, a.v_top) {
        (Some(v), None) => pos(Some(v), 0.0, "v_bottom")?,
        (None, Some(v)) => m::vb_from_vtop(pos(Some(v), 0.0, "v_top")?, g, r),
        _ => (1.2 * m::v_bottom_min(g, r) * 100.0).round() / 100.0,
    };
    let reg = m::regime(vb, g, r);
    let (vb_min, vt_min) = (m::v_bottom_min(g, r), m::v_top_min(g, r));
    let vt2 = m::v_top2(vb, g, r);
    let v_top = if vt2 >= 0.0 { Some(vt2.sqrt()) } else { None };
    let t_bot = m::t_bottom(mass, vb, g, r);
    let t_top = v_top.map(|v| m::t_top(mass, v, g, r));
    let th_s = if reg == Regime::Slack { Some(m::slack_angle(vb, g, r)) } else { None };
    let th_max = if reg == Regime::Pendulum { Some(m::pendulum_amplitude(vb, g, r)) } else { None };
    // simulated motion
    const NT: usize = 72;
    let tab = m::table(vb, g, r, NT);
    let t_circ = tab.last().map(|p| p.0).unwrap_or(1.0);
    let (rel, vel) = m::release_state(vb, g, r);
    let t_fly = if reg == Regime::Slack { m::flight_time(vb, g, r, -r) } else { 0.0 };
    let t_all = t_circ + t_fly;
    let slow = dur / t_all;
    // path in metres, pivot at the origin: for the fit
    let mut pts: Vec<(f64, f64)> = vec![(0.0, 0.0)];
    match reg {
        Regime::Pendulum => {
            let am = th_max.unwrap_or(0.0);
            for i in 0..=40 {
                let t = -am + 2.0 * am * i as f64 / 40.0;
                pts.push((r * t.sin(), -r * t.cos()));
            }
        }
        _ => {
            for i in 0..=72 {
                let t = std::f64::consts::TAU * i as f64 / 72.0;
                pts.push((r * t.sin(), -r * t.cos()));
            }
        }
    }
    let flight: Vec<(f64, f64)> = (0..=60).map(|i| { let t = t_fly * i as f64 / 60.0; (rel.0 + vel.0 * t, rel.1 + vel.1 * t - 0.5 * g * t * t) }).collect();
    if reg == Regime::Slack {
        pts.extend(flight.iter().copied());
    }
    let (mut bx0, mut bx1, mut by0, mut by1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for p in &pts {
        bx0 = bx0.min(p.0);
        bx1 = bx1.max(p.0);
        by0 = by0.min(p.1);
        by1 = by1.max(p.1);
    }
    bx0 -= 0.3 * r;
    bx1 += 0.3 * r;
    by0 -= 0.3 * r;
    by1 += 0.35 * r;
    let mut created: Vec<String> = vec![];
    let mut data = json!({});
    let mut summary = String::new();
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let look = is_25d(&w, &a.style)?;
        let (xw, yh) = (w.x[1] - w.x[0], w.y[1] - w.y[0]);
        let start = default_start(d, a.start);
        let t0 = start + 0.8;
        let t_end = t0 + dur + 0.5;
        let area = [w.x[0] + 0.04 * xw, w.y[0] + 0.20 * yh, w.x[1] - 0.04 * xw, w.y[1] - 0.03 * yh];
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
        let rw = rc[2] - rc[0];
        let px = |p: f64| p / w.sy;
        let th = format!("{id}_th");
        let ta = format!("{id}_tau");
        ensure_tracker(d, &th, 0.0)?;
        ensure_tracker(d, &ta, 0.0)?;
        // theta chain, then the free flight
        for i in 0..NT {
            let (a0, a1) = (tab[i], tab[i + 1]);
            tween(d, &th, a0.1, a1.1, t0 + slow * a0.0, slow * (a1.0 - a0.0))?;
        }
        let t_rel = t0 + slow * t_circ;
        if reg == Regime::Slack {
            tween(d, &ta, 0.0, t_fly, t_rel, slow * t_fly)?;
        }
        let mut c = Ctx { id: id.clone(), wid: wid.clone(), start, created: vec![] };
        // drawing on the left, readouts in a column on the right
        let split = rc[0] + 0.46 * rw;
        let gap = px(10.0);
        let (py0, py1) = (rc[1], rc[3]);
        let (px0, px1) = (rc[0], split - gap / 2.0);
        let (pw, ph) = (px1 - px0, py1 - py0);
        if ph < px(200.0) || pw < px(200.0) {
            return Err(ToolError("the drawing area is too small for the circle and the readouts: enlarge `rect` or `size`".into()));
        }
        let col = [split + gap / 2.0, rc[1], rc[2], rc[3]];
        hide_world_scale(d, &wid);
        for (k, p) in [[px0, py0, px1, py1], col].iter().enumerate() {
            let pid = format!("plate_{id}_{}", ["p", "readout"][k]);
            if look {
                put_plate_rect(d, &pid, &wid, &w, *p, start, &mut c.created)?;
            } else {
                let q = vec![p2(p[0], p[1]), p2(p[2], p[1]), p2(p[2], p[3]), p2(p[0], p[3])];
                let v = json!({"id": pid, "label": "panel", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 2, "points": q});
                c.add(d, v, true)?;
            }
        }
        // fit the path into the panel
        let (bw, bh) = (bx1 - bx0, by1 - by0);
        let sc = (0.94 * pw / bw).min(0.94 * ph / bh);
        let (ox, oy) = (px0 + 0.5 * pw - sc * 0.5 * (bx0 + bx1), py0 + 0.5 * ph - sc * 0.5 * (by0 + by1));
        let wx = |x: f64| ox + sc * x;
        let wy = |y: f64| oy + sc * y;
        // moving mass position
        let (vx, vy) = vel;
        let mx = if reg == Regime::Slack { format!("({})+({})*sin({th})+({})*{ta}", n(ox), n(sc * r), n(sc * vx)) } else { format!("({})+({})*sin({th})", n(ox), n(sc * r)) };
        let my = if reg == Regime::Slack { format!("({})-({})*cos({th})+({})*{ta}-({})*{ta}*{ta}", n(oy), n(sc * r), n(sc * vy), n(0.5 * sc * g)) } else { format!("({})-({})*cos({th})", n(oy), n(sc * r)) };
        // static scenery: ceiling bar, path ghost, projectile ghost
        let (bar_w, bar_h) = (0.22 * sc * r, 0.05 * sc * r);
        c.poly(d, "ceiling", "ceiling", vec![p2(wx(0.0) - bar_w, wy(0.0) + bar_h), p2(wx(0.0) + bar_w, wy(0.0) + bar_h), p2(wx(0.0) + bar_w, wy(0.0)), p2(wx(0.0) - bar_w, wy(0.0))], C_GROUND, 0.9, true, 0.0)?;
        let arc: Vec<[String; 2]> = match reg {
            Regime::Pendulum => { let am = th_max.unwrap_or(0.0); (0..=48).map(|i| { let t = -am + 2.0 * am * i as f64 / 48.0; p2(wx(r * t.sin()), wy(-r * t.cos())) }).collect() }
            _ => (0..=96).map(|i| { let t = std::f64::consts::TAU * i as f64 / 96.0; p2(wx(r * t.sin()), wy(-r * t.cos())) }).collect(),
        };
        c.poly(d, "circle", "circle path", arc, C_PATH, 1.0, false, 3.0)?;
        if reg == Regime::Slack {
            let fl: Vec<[String; 2]> = flight.iter().map(|p| p2(wx(p.0), wy(p.1))).collect();
            c.poly(d, "flight", "projectile path", fl, C_BODY, 1.0, false, 3.0)?;
        }
        // string (fades when slack), mass, vectors
        c.seg(d, "string", p2(wx(0.0), wy(0.0)), [mx.clone(), my.clone()], C_STRING, 3.0, false)?;
        c.poly(d, "pivot", "pivot", (0..=16).map(|i| { let t = std::f64::consts::TAU * i as f64 / 16.0; p2(wx(0.0) + px(5.0) * t.cos(), wy(0.0) + px(5.0) * t.sin()) }).collect(), C_HUB, 1.0, true, 0.0)?;
        let mass_id = format!("{id}_mass");
        let mv = json!({"id": mass_id, "label": "mass m", "type": "point", "on": wid, "x": mx, "y": my, "radius": 14.0, "color": C_MASS});
        c.add(d, mv, true)?;
        // circular tension, scaled so T_bottom is `lmax` long; the weight uses the same scale
        let lmax = (0.8 * sc * r).min(0.35 * ph);
        let k = lmax / t_bot;
        let tc = format!("max(0,({})*(({})-({})*(1-cos({th})))+({})*cos({th}))", n(mass / r), n(vb * vb), n(2.0 * g * r), n(mass * g));
        let r0 = px(15.0);
        let lt = format!("(({})+({})*{tc})", n(r0), n(k));
        let t_from = [format!("({mx})-({r0})*sin({th})", r0 = n(r0)), format!("({my})+({r0})*cos({th})", r0 = n(r0))];
        let t_to = [format!("({mx})-{lt}*sin({th})"), format!("({my})+{lt}*cos({th})")];
        c.seg(d, "tension", t_from, t_to.clone(), C_FORCE, 5.0, true)?;
        let wlen = k * mass * g;
        let w_from = [mx.clone(), format!("({my})-({})", n(r0))];
        let w_to = [mx.clone(), format!("({my})-({})", n(r0 + wlen))];
        c.seg(d, "weight", w_from, w_to, C_ACC, 5.0, true)?;
        // labels at the arrow tips, beside (never on) the string: T off the side of the tip, mg just under the weight's tip
        let sg = format!("clamp(sin({th})*1000000+0.9,-1,1)");
        c.text(d, "tension_lbl", "T", [format!("({})+({sg})*({})*cos({th})-({})*sin({th})", t_to[0], n(px(20.0)), n(px(6.0))), format!("({})+({sg})*({})*sin({th})+({})*cos({th})", t_to[1], n(px(20.0)), n(px(6.0)))], 20.0, C_FORCE, "center")?;
        c.text(d, "weight_lbl", "mg", [format!("({mx})+({})*clamp(sin({th})*1000000+0.9,-1,1)", n(px(26.0))), format!("({my})-({})", n(r0 + wlen + px(12.0)))], 20.0, C_ACC, "center")?;
        if reg == Regime::Slack {
            let fo = 0.25;
            for nm in ["string", "tension", "tension_lbl"] {
                fade_out(d, &format!("{id}_{nm}"), t_rel, fo);
            }
            let ang = th_s.unwrap_or(0.0).to_degrees();
            c.text(d, "slack_lbl", &format!("slack, T = 0 at {} deg", f3(ang)), [n(0.5 * (px0 + px1)), n(py1 - px(26.0))], 18.0, C_BODY, "center")?;
        }
        // readouts
        let rd = |c: &mut Ctx, d: &mut Doc, k: usize, text: &str, col_c: &str| -> Result<()> {
            c.text(d, &format!("readout{}", k + 1), text, [n(col[0] + px(22.0)), n(col[3] - px(34.0 + 32.0 * k as f64))], 17.0, col_c, "left")
        };
        let rname = match reg { Regime::Loop => "complete loop", Regime::Slack => "string goes slack", Regime::Pendulum => "swings like a pendulum" };
        let note = if slow > 1.05 { format!(",  slow motion x{}", f3((slow * 10.0).round() / 10.0)) } else { String::new() };
        rd(&mut c, d, 0, &format!("m = {} kg, R = {} m, v_b = {} m/s", f3(mass), f3(r), f3(vb)), C_TEXT)?;
        rd(&mut c, d, 1, &format!("{rname}{note}"), C_TEXT)?;
        rd(&mut c, d, 2, "v^2 = v_b^2 - {2:.0f} g h, h = R - R cos θ", C_MUTED)?;
        rd(&mut c, d, 3, "T = m v^2 / R + m g cos θ", C_MUTED)?;
        rd(&mut c, d, 4, &format!("need v_b >= sqrt({{5:.0f}} g R) = {} m/s", f3(vb_min)), C_BODY)?;
        rd(&mut c, d, 5, &format!("and v_top >= sqrt(g R) = {} m/s", f3(vt_min)), C_BODY)?;
        let (l7, l8) = match (reg, v_top, th_s, th_max) {
            (Regime::Loop, Some(vt), _, _) => (format!("v_top = {} m/s, T_top = {} N", f3(vt), f3(t_top.unwrap_or(0.0))), format!("T_bottom = {} N", f3(t_bot))),
            (Regime::Slack, _, Some(ts), _) => (format!("T = 0 at θ = {} deg", f3(ts.to_degrees())), format!("T_bottom = {} N", f3(t_bot))),
            (_, _, _, Some(tm)) => (format!("swings up to θ = {} deg", f3(tm.to_degrees())), format!("T_bottom = {} N", f3(t_bot))),
            _ => (String::new(), format!("T_bottom = {} N", f3(t_bot))),
        };
        rd(&mut c, d, 6, &l7, C_FORCE)?;
        rd(&mut c, d, 7, &l8, C_FORCE)?;
        let vys = if reg == Regime::Slack { vy } else { 0.0 };
        let v2e = format!("({})-({})*(1-cos({th}))+({})*{ta}*(({})*{ta}-({}))", n(vb * vb), n(2.0 * g * r), n(g), n(g), n(2.0 * vys));
        let ve = format!("sqrt(max(0,{v2e}))");
        let live = format!("now: v = {{{ve}:.2f}} m/s, T = {{{tc}:.2f}} N");
        crate::tools::text::check_template(d, &live).map_err(|e| ToolError(format!("internal readout template: {}", e.0)))?;
        rd(&mut c, d, 8, &live, C_VEL)?;
        data = json!({"regime": match reg { Regime::Loop => "loop", Regime::Slack => "slack", Regime::Pendulum => "pendulum" },
            "m": mass, "R": r, "g": g, "v_bottom": vb, "v_top": v_top, "v_top_min": vt_min, "v_bottom_min": vb_min,
            "T_bottom": t_bot, "T_top": t_top, "slack_angle": th_s, "slack_angle_deg": th_s.map(f64::to_degrees),
            "amplitude": th_max, "amplitude_deg": th_max.map(f64::to_degrees), "loop_time": t_circ, "flight_time": t_fly,
            "weight": mass * g, "slow_motion": slow, "tracker": th});
        summary = format!("vertical circle `{id}` ({}): v_b = {} m/s, T_bottom = {} N", data["regime"].as_str().unwrap_or(""), f3(vb), f3(t_bot));
        if look {
            auto_look(d, &c.created, &[mass_id.as_str()]);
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
