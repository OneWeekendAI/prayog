//! Physics toolset, part 11: `phys_pulley`. A massless, frictionless pulley: an Atwood machine (two hanging masses) or a
//! mass on a table pulled over the edge by a hanging mass (optional friction). The maths lives in `crate::physics::pulley`.
//! Motion is driven by one tracker, `<id>_u`, which runs in simulated seconds: every position is `0.5 a u^2`.
use super::build::n;
use super::physics::*;
use super::physics_look::{auto_look, hide_world_scale, is_25d, put_plate_rect};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::pulley as m;
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

const C_ROPE: &str = "#e6d3a3";
const C_M1: &str = "#58c4dd";
const C_M2: &str = "#ff8a65";

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_pulley", "physics", 2, "Pulley dynamics with a massless frictionless pulley and an inextensible rope, animated with constant acceleration. mode `atwood` (default): masses `m1` (left) and `m2` (right) hang over the pulley, a = (m1 - m2) g / (m1 + m2) (positive: m1 goes down), T = 2 m1 m2 g / (m1 + m2). mode `table`: `m1` on a horizontal table (kinetic friction coefficient `mu`, default 0) is pulled over the edge by hanging `m2`, a = (m2 - mu m1) g / (m1 + m2) (clamped at 0: the blocks then stay at rest), T = m1 (a + mu g) (m2 g at rest). Masses are drawn to scale of their mass, the rope and pulley are drawn, motion stops at the floor/pulley (`travel` metres at most, default 1.5; long runs are shown in slow motion over `duration` s), and the readouts a and T carry units. Returns a, a_abs, tension, weights and timing.", PulleyArgs, r#"{"id":"pul","mode":"atwood","m1":3,"m2":1}"#, phys_pulley)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PulleyArgs {
    /// Id prefix (default `pul`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `atwood` (default) or `table`.
    pub mode: Option<String>,
    /// Mass m1 in kg (default 3): the left hanging mass (atwood) or the block on the table.
    pub m1: Option<f64>,
    /// Mass m2 in kg (default 1): the right hanging mass.
    pub m2: Option<f64>,
    /// Table mode: kinetic friction coefficient, 0 or more (default 0).
    pub mu: Option<f64>,
    /// Gravity in m/s^2 (default 9.81).
    pub g: Option<f64>,
    /// Most distance the masses may move, in metres (default 1.5); the run stops there (the floor / the pulley).
    pub travel: Option<f64>,
    /// Drawing area `[x_min, y_min, x_max, y_max]` in world metres (default: inset in the world).
    pub rect: Option<[f64; 4]>,
    /// Drawing area `[width, height]` in metres, centred in the world (instead of `rect`).
    pub size: Option<[f64; 2]>,
    /// Look: `2.5d` (default; inherits the world's `style`) puts the scene on a raised panel with lit blocks; `flat` draws plain outlines.
    pub style: Option<String>,
    /// Seconds the motion lasts on screen (default 6).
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
/// `base + k u^2` as an expression.
fn quad(base: f64, k: f64, u: &str) -> String {
    format!("({})+({})*{u}*{u}", n(base), n(k))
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
    fn seg(&mut self, d: &mut Doc, name: &str, a: [String; 2], b: [String; 2], color: &str, width: f64) -> Result<()> {
        let v = seg_obj(&format!("{}_{name}", self.id), &self.wid.clone(), a, b, color, width, false);
        self.add(d, v, false)
    }
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, d: &mut Doc, name: &str, text: &str, at: [String; 2], size: f64, color: &str, align: &str) -> Result<()> {
        let v = text_obj(&format!("{}_{name}", self.id), &self.wid.clone(), text, at, size, color, align);
        self.add(d, v, false)
    }
    #[allow(clippy::too_many_arguments)]
    fn poly(&mut self, d: &mut Doc, name: &str, label: &str, pts: Vec<[String; 2]>, color: &str, opacity: f64, closed: bool) -> Result<()> {
        let mut v = json!({"id": format!("{}_{name}", self.id), "label": label, "type": "polygon", "on": self.wid, "closed": closed, "color": color, "width": if closed { 0 } else { 5 }, "points": pts});
        if closed {
            v["fill"] = json!(color);
            v["fill_opacity"] = json!(opacity);
        }
        self.add(d, v, true)
    }
    #[allow(clippy::too_many_arguments)]
    fn point(&mut self, d: &mut Doc, name: &str, label: &str, x: String, y: String, r: f64, color: &str) -> Result<()> {
        let v = json!({"id": format!("{}_{name}", self.id), "label": label, "type": "point", "on": self.wid, "x": x, "y": y, "radius": r, "color": color});
        self.add(d, v, true)
    }
}

fn pos(v: Option<f64>, default: f64, what: &str) -> Result<f64> {
    let x = v.unwrap_or(default);
    check_pos(x, what)?;
    Ok(x)
}

fn circle(cx: f64, cy: f64, r: f64, a0: f64, a1: f64, k: usize) -> Vec<[String; 2]> {
    (0..=k).map(|i| {
        let a = (a0 + (a1 - a0) * i as f64 / k as f64).to_radians();
        p2(cx + r * a.cos(), cy + r * a.sin())
    }).collect()
}

fn phys_pulley(s: &mut Session, a: PulleyArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "pul".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let mode = a.mode.clone().unwrap_or_else(|| "atwood".into());
    if !["atwood", "table"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (atwood or table)")));
    }
    let table = mode == "table";
    let dur = pos(a.duration, 6.0, "duration")?;
    let (m1, m2, g, travel) = (pos(a.m1, 3.0, "m1")?, pos(a.m2, 1.0, "m2")?, pos(a.g, m::G, "g")?, pos(a.travel, 1.5, "travel")?);
    let mu = a.mu.unwrap_or(0.0);
    if !mu.is_finite() || mu < 0.0 {
        return Err(ToolError("mu must be 0 or more".into()));
    }
    if !table && a.mu.is_some() {
        return Err(ToolError("`mu` applies to mode `table` only (the Atwood pulley and rope are frictionless)".into()));
    }
    let (acc, ten) = if table { (m::table_a(m1, m2, mu, g), m::table_t(m1, m2, mu, g)) } else { (m::atwood_a(m1, m2, g), m::atwood_t(m1, m2, g)) };
    let a_abs = acc.abs();
    // simulated seconds until the run stops: the travel limit, or at most 5 s
    let t_stop = if a_abs < 1e-12 { 5.0 } else { (2.0 * travel / a_abs).sqrt().min(5.0) };
    let moved = m::dist(a_abs, t_stop);
    let slow = dur / t_stop;
    let sgn = if acc >= 0.0 { 1.0 } else { -1.0 };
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
        tween(d, &u, 0.0, t_stop, t0, dur)?;
        let mut c = Ctx { id: id.clone(), wid: wid.clone(), start, created: vec![] };
        let lines_h = px(4.0 * 27.0 + 20.0);
        let (py0, py1) = (r[1] + lines_h + px(10.0), r[3]);
        let (px0, px1) = (r[0], r[2]);
        let (pw, ph) = (px1 - px0, py1 - py0);
        if ph < px(160.0) {
            return Err(ToolError("the drawing area is too short for the pulley and the readouts: enlarge `rect` or `size`".into()));
        }
        hide_world_scale(d, &wid);
        for (k, p) in [[px0, py0, px1, py1], [r[0], r[1], r[2], r[1] + lines_h]].iter().enumerate() {
            let pid = format!("plate_{id}_{}", ["p", "readout"][k]);
            if look {
                put_plate_rect(d, &pid, &wid, &w, *p, start, &mut c.created)?;
            } else {
                let pts = vec![p2(p[0], p[1]), p2(p[2], p[1]), p2(p[2], p[3]), p2(p[0], p[3])];
                let v = json!({"id": pid, "label": "panel", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 2, "points": pts});
                c.add(d, v, true)?;
            }
        }
        // block sizes grow with mass (area-ish), widths at most 0.16 ph
        let mmax = m1.max(m2);
        let size = |mm: f64| (0.08 + 0.08 * mm / mmax) * ph;
        let (w1, h1) = (size(m1), size(m1));
        let (w2, h2) = (size(m2), size(m2));
        let kd = 0.18 * ph / moved.max(1e-12) * 0.5 * a_abs; // world units per u^2
        let ycap = py0 + 0.05 * ph; // the floor
        let floor_ground = |c: &mut Ctx, d: &mut Doc, xa: f64, xb: f64| -> Result<()> { c.poly(d, "floor", "floor", vec![p2(xa, ycap - 0.025 * ph), p2(xb, ycap - 0.025 * ph), p2(xb, ycap), p2(xa, ycap)], C_GROUND, 0.8, true) };
        // generic block with a moving top; `ytop` is an expression; returns nothing
        let block = |c: &mut Ctx, d: &mut Doc, name: &str, label: &str, xc: f64, bw: f64, bh: f64, ytop0: f64, dy: f64, col: &str| -> Result<()> {
            let yt = quad(ytop0, dy, &u);
            let yb = quad(ytop0 - bh, dy, &u);
            let pts = vec![[n(xc - bw / 2.0), yb.clone()], [n(xc + bw / 2.0), yb], [n(xc + bw / 2.0), yt.clone()], [n(xc - bw / 2.0), yt]];
            c.poly(d, name, label, pts, col, 0.9, true)
        };
        if !table {
            let rr = 0.11 * ph;
            let cx = px0 + 0.5 * pw;
            let yp = py1 - 0.22 * ph;
            let ys = yp - 0.38 * ph;
            let (xl, xr) = (cx - rr, cx + rr);
            // m1 (left) goes down when a > 0
            let (dl, dr) = (-sgn * kd, sgn * kd);
            floor_ground(&mut c, d, px0 + 0.04 * pw, px1 - 0.04 * pw)?;
            c.poly(d, "ceiling", "ceiling", vec![p2(cx - 0.12 * ph, py1 - 0.03 * ph), p2(cx + 0.12 * ph, py1 - 0.03 * ph), p2(cx + 0.12 * ph, py1 - 0.01 * ph), p2(cx - 0.12 * ph, py1 - 0.01 * ph)], C_GROUND, 0.9, true)?;
            c.seg(d, "hanger", p2(cx, yp), p2(cx, py1 - 0.03 * ph), C_WHEEL, 6.0)?;
            c.seg(d, "rope_l", [n(xl), n(yp)], [n(xl), quad(ys, dl, &u)], C_ROPE, 3.0)?;
            c.seg(d, "rope_r", [n(xr), n(yp)], [n(xr), quad(ys, dr, &u)], C_ROPE, 3.0)?;
            c.poly(d, "pulley", "pulley", circle(cx, yp, rr, 0.0, 360.0, 40), C_WHEEL, 0.95, true)?;
            c.poly(d, "rim", "rope on pulley", circle(cx, yp, rr, 0.0, 180.0, 24), C_ROPE, 1.0, false)?;
            c.point(d, "axle", "axle", n(cx), n(yp), 6.0, C_HUB)?;
            block(&mut c, d, "m1", "mass m1", xl, w1, h1, ys, dl, C_M1)?;
            block(&mut c, d, "m2", "mass m2", xr, w2, h2, ys, dr, C_M2)?;
            let lx = n(xl - w1 / 2.0 - px(12.0));
            let rx = n(xr + w2 / 2.0 + px(12.0));
            c.text(d, "m1_lbl", &format!("m1 = {} kg", f3(m1)), [lx, quad(ys - 0.5 * h1, dl, &u)], 18.0, C_M1, "right")?;
            c.text(d, "m2_lbl", &format!("m2 = {} kg", f3(m2)), [rx, quad(ys - 0.5 * h2, dr, &u)], 18.0, C_M2, "left")?;
        } else {
            let rr = 0.09 * ph;
            let xp = px0 + 0.64 * pw;
            let yt = py1 - 0.40 * ph; // table top
            let yr = yt + 0.5 * h1; // rope height (middle of m1)
            let yp = yr - rr;
            let xt0 = px0 + 0.08 * pw;
            let travel_w = 0.18 * ph;
            let xr0 = xp - rr - 0.02 * ph - travel_w; // m1's right edge at the start
            let y2 = yp - 0.14 * ph; // m2's top at the start
            let x2 = xp + rr;
            let (d1, d2) = (kd, -kd);
            floor_ground(&mut c, d, px0 + 0.04 * pw, px1 - 0.04 * pw)?;
            c.poly(d, "table", "table", vec![p2(xt0, ycap), p2(xp, ycap), p2(xp, yt), p2(xt0, yt)], C_GROUND, 0.75, true)?;
            c.poly(d, "table_top", "table surface", vec![p2(xt0, yt), p2(xp, yt)], C_TEXT, 1.0, false)?;
            // rope: m1 -> pulley top, over the pulley, down to m2
            c.seg(d, "rope_h", [quad(xr0, d1, &u), n(yr)], [n(xp), n(yr)], C_ROPE, 3.0)?;
            c.seg(d, "rope_v", [n(x2), n(yp)], [n(x2), quad(y2, d2, &u)], C_ROPE, 3.0)?;
            c.poly(d, "pulley", "pulley", circle(xp, yp, rr, 0.0, 360.0, 40), C_WHEEL, 0.95, true)?;
            c.poly(d, "rim", "rope on pulley", circle(xp, yp, rr, 0.0, 90.0, 16), C_ROPE, 1.0, false)?;
            c.point(d, "axle", "axle", n(xp), n(yp), 6.0, C_HUB)?;
            // m1 slides right (x moves by +kd u^2); m2 falls
            let pts = |dx: f64| -> Vec<[String; 2]> { vec![[quad(xr0 - w1 + 0.0, dx, &u), n(yt)], [quad(xr0, dx, &u), n(yt)], [quad(xr0, dx, &u), n(yt + h1)], [quad(xr0 - w1, dx, &u), n(yt + h1)]] };
            c.poly(d, "m1", "mass m1", pts(d1), C_M1, 0.9, true)?;
            block(&mut c, d, "m2", "mass m2", x2, w2, h2, y2, d2, C_M2)?;
            c.text(d, "m1_lbl", &format!("m1 = {} kg", f3(m1)), [quad(xr0 - 0.5 * w1, d1, &u), n(yt + h1 + px(16.0))], 18.0, C_M1, "center")?;
            c.text(d, "m2_lbl", &format!("m2 = {} kg", f3(m2)), [n(x2 + w2 / 2.0 + px(12.0)), quad(y2 - 0.5 * h2, d2, &u)], 18.0, C_M2, "left")?;
            if mu > 0.0 {
                c.text(d, "mu_lbl", &format!("friction μ = {}", f3(mu)), [n(xt0 + 0.02 * pw), n(yt - px(22.0))], 17.0, C_TEXT, "left")?;
            }
        }
        // readouts
        let rd = |c: &mut Ctx, d: &mut Doc, k: usize, text: &str, col: &str| -> Result<()> {
            c.text(d, &format!("readout{}", k + 1), text, [n(r[0] + 0.5 * rw), n(r[1] + lines_h - px(22.0 + 27.0 * k as f64))], 18.0, col, "center")
        };
        let note = if slow > 1.05 { format!(",  shown in slow motion x{}", f3((slow * 10.0).round() / 10.0)) } else { String::new() };
        let (l1, l2) = if table {
            (format!("m1 = {} kg on table, m2 = {} kg hanging, μ = {}, g = {} m/s^2", f3(m1), f3(m2), f3(mu), f3(g)), "a = (m2 - μ m1) g / (m1 + m2),   T = m1 (a + μ g)".to_string())
        } else {
            (format!("m1 = {} kg, m2 = {} kg, g = {} m/s^2", f3(m1), f3(m2), f3(g)), "a = (m1 - m2) g / (m1 + m2),   T = 2 m1 m2 g / (m1 + m2)".to_string())
        };
        let who = if table {
            if acc > 0.0 { "".to_string() } else { "  (m2 g <= μ m1 g: at rest)".to_string() }
        } else if acc > 1e-12 {
            "  (m1 goes down)".into()
        } else if acc < -1e-12 {
            "  (m1 goes up)".into()
        } else {
            "  (balanced: at rest)".into()
        };
        rd(&mut c, d, 0, &l1, C_TEXT)?;
        rd(&mut c, d, 1, &l2, C_MUTED)?;
        rd(&mut c, d, 2, &format!("a = {} m/s^2{who}{note}", f3(a_abs)), C_ACC)?;
        rd(&mut c, d, 3, &format!("T = {} N", f3(ten)), C_FORCE)?;
        data = json!({"mode": mode, "m1": m1, "m2": m2, "mu": mu, "g": g, "a": acc, "a_abs": a_abs, "tension": ten, "T": ten,
            "weight_m1": m1 * g, "weight_m2": m2 * g, "stop_time": t_stop, "distance": moved, "slow_motion": slow, "tracker": u});
        summary = format!("pulley `{id}` ({mode}): a = {} m/s^2, T = {} N", f3(acc), f3(ten));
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
