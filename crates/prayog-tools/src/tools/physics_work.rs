//! Physics toolset, part 13: `phys_work`. Work, energy and power. `force_path`: a block pushed along x by a force F(x); the F-x graph
//! has the area under the curve filled live (W = integral of F dx) and the kinetic energy follows the work-energy theorem.
//! `power`: a constant force (or constant power) on a block from rest, with P_inst and P_avg on a P-t graph. The maths lives in
//! `crate::physics::work`; the path is played as a chain of linear tweens on `<id>_x`, `<id>_W`, `<id>_t` (force_path) or `<id>_t` (power).
use super::build::n;
use super::physics::*;
use super::physics_look::{auto_look, hide_world_scale, is_25d, put_plate_rect};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::work as m;
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use prayog_core::expr::Expr;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

const C_FRIC: &str = "#ba68c8";
const C_AREA: &str = "#ffd166";

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_work", "physics", 2, "Work, energy and power, animated. mode `force_path`: a block of mass `m` is pushed along x by a force F(x) for a distance `distance`; give a constant `F`, a spring-like `k` (F = k x) or a `force` expression of x (same grammar as other tools, e.g. `3+0.5*x^2`), optional friction `mu` and a pull `angle` (degrees; the graph shows F cos(angle)). Draws the F-x graph with the area under the curve shaded live as the work integral W = integral of F dx, a moving marker, and live readouts W, KE = W_net (work-energy theorem), v = sqrt(2 KE / m), P_inst = F v and P_avg = W / t. Closed forms: constant F: W = F d cos(angle); spring: W = k x^2 / 2. mode `power`: a block from rest on a frictionless surface under a constant force `F` (v = F t / m, P_inst = F^2 t / m, P_avg = F^2 t / (2 m) = P_inst / 2) or constant power `P` (v = sqrt(2 P t / m), W = P t); shows the P-t graph with the area W shaded, for `t_end` seconds. Returns W, KE, v, P_inst, P_avg and timing.", WorkArgs, r#"{"id":"wk","mode":"force_path","m":2,"k":6,"distance":4}"#, phys_work)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WorkArgs {
    /// Id prefix (default `wk`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `force_path` (default) or `power`.
    pub mode: Option<String>,
    /// Mass in kg (default 2).
    pub m: Option<f64>,
    /// Constant force in N (force_path: F(x) = F; power: the constant force from rest).
    #[serde(rename = "F")]
    pub f: Option<f64>,
    /// Spring-like force F = k x, k in N/m (force_path).
    pub k: Option<f64>,
    /// Force as an expression of `x` in N, e.g. `3+0.5*x^2` (force_path).
    pub force: Option<String>,
    /// Distance pushed in m (force_path, default 4).
    pub distance: Option<f64>,
    /// Friction coefficient (force_path, default 0); F(0) must exceed mu m g.
    pub mu: Option<f64>,
    /// Angle of the force above the x axis in degrees, 0 to 85 (force_path, default 0; not together with `mu`).
    pub angle: Option<f64>,
    /// Constant power in W (power mode; instead of `F`).
    #[serde(rename = "P")]
    pub p: Option<f64>,
    /// Physical time shown in power mode, in s (default 5).
    pub t_end: Option<f64>,
    /// Gravity in m/s^2 (default 9.81; only used by friction).
    pub g: Option<f64>,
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
fn pos(v: Option<f64>, default: f64, what: &str) -> Result<f64> {
    let x = v.unwrap_or(default);
    check_pos(x, what)?;
    Ok(x)
}

/// Replace the free variable `x` in an expression by `(with)`, leaving function names, numbers and other names alone.
fn subst_x(e: &str, with: &str) -> String {
    let cs: Vec<char> = e.chars().collect();
    let (mut out, mut i) = (String::new(), 0);
    while i < cs.len() {
        let c = cs[i];
        if c.is_ascii_digit() || c == '.' {
            let s = i;
            while i < cs.len() && (cs[i].is_ascii_digit() || cs[i] == '.') {
                i += 1;
            }
            if i < cs.len() && (cs[i] == 'e' || cs[i] == 'E') && cs.get(i + 1).is_some_and(|c| c.is_ascii_digit() || *c == '-' || *c == '+') {
                i += 2;
                while i < cs.len() && cs[i].is_ascii_digit() {
                    i += 1;
                }
            }
            out.extend(&cs[s..i]);
        } else if c.is_alphabetic() || c == '_' {
            let s = i;
            while i < cs.len() && (cs[i].is_alphanumeric() || cs[i] == '_') {
                i += 1;
            }
            let id: String = cs[s..i].iter().collect();
            if id == "x" {
                out.push_str(&format!("({with})"));
            } else {
                out.push_str(&id);
            }
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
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
            v["dash"] = json!([6, 6]);
        }
        self.add(d, v, false)
    }
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, d: &mut Doc, name: &str, text: &str, at: [String; 2], size: f64, color: &str, align: &str) -> Result<()> {
        let v = text_obj(&format!("{}_{name}", self.id), &self.wid.clone(), text, at, size, color, align);
        self.add(d, v, false)
    }
    /// Set a field (`label`, `role`) on an object this tool created.
    fn tag(&self, d: &mut Doc, name: &str, key: &str, val: &str) {
        let id = format!("{}_{name}", self.id);
        if let Some(o) = d.objects_mut().iter_mut().find(|o| o["id"] == id.as_str()) {
            o[key] = json!(val);
        }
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

/// Everything the drawing needs about the quantity plotted against the cursor variable.
struct Plot {
    /// The curve y(x) as an expression of `x` (for the live fill, marker) and as numbers.
    expr: String,
    fun: Box<dyn Fn(f64) -> f64>,
    x_end: f64,
    /// Name of the cursor expression (a tracker or an expression of one).
    cur: String,
    xlab: &'static str,
    ylab: &'static str,
    title: String,
    /// Extra dashed line y = slope * x (the average power).
    avg_slope: Option<f64>,
    /// Constant level line (friction force), with a label.
    level: Option<(f64, String)>,
}

fn phys_work(s: &mut Session, a: WorkArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "wk".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let mode = a.mode.clone().unwrap_or_else(|| "force_path".into());
    if mode != "force_path" && mode != "power" {
        return Err(ToolError("`mode` is `force_path` or `power`".into()));
    }
    let power = mode == "power";
    let dur = pos(a.duration, 8.0, "duration")?;
    let mass = pos(a.m, 2.0, "m")?;
    let g = pos(a.g, m::G, "g")?;
    let (tx, ty, tw, tt) = (format!("{id}_x"), format!("{id}_y"), format!("{id}_W"), format!("{id}_t"));
    let _ = ty;
    let mut data = json!({});
    let mut summary = String::new();
    let mut created: Vec<String> = vec![];
    // ---- the physics, before touching the scene
    let (plot, rows, t_total, ctl): (Plot, Vec<m::Row>, f64, Control) = if !power {
        if a.p.is_some() || a.t_end.is_some() {
            return Err(ToolError("`P` and `t_end` belong to mode `power`".into()));
        }
        let given = [a.f.is_some(), a.k.is_some(), a.force.is_some()].iter().filter(|b| **b).count();
        if given > 1 {
            return Err(ToolError("give one of `F` (constant), `k` (spring) or `force` (expression of x)".into()));
        }
        let d_req = pos(a.distance, 4.0, "distance")?;
        let mu = a.mu.unwrap_or(0.0);
        if !(mu >= 0.0 && mu.is_finite()) {
            return Err(ToolError("mu must be 0 or more".into()));
        }
        let phi = a.angle.unwrap_or(0.0);
        if !(0.0..=85.0).contains(&phi) {
            return Err(ToolError("angle is 0 to 85 degrees".into()));
        }
        if phi > 0.0 && mu > 0.0 {
            return Err(ToolError("`angle` and `mu` together are not supported (the normal force would change): use one of them".into()));
        }
        let c = phi.to_radians().cos();
        let (src, kind) = match (a.f, a.k, &a.force) {
            (Some(f), _, _) => (n(f), "constant"),
            (_, _, Some(e)) => (check_force(e)?, "expression"),
            (_, k, _) => (format!("{}*x", n(k.unwrap_or(5.0))), "spring"),
        };
        if let Some(f) = a.f {
            if !f.is_finite() || f <= 0.0 {
                return Err(ToolError("F must be positive".into()));
            }
        }
        if let Some(k) = a.k {
            check_pos(k, "k")?;
        }
        let expr = if c < 1.0 { format!("({})*{}", n(c), wrap(&src)) } else { src.clone() };
        let ex = Expr::parse(&expr).map_err(|e| ToolError(format!("bad force `{expr}`: {e}")))?;
        let fun = move |x: f64| ex.eval(&[("x", x)]).unwrap_or(f64::NAN);
        let fr = mu * mass * g;
        if (0..=40).any(|i| !fun(d_req * i as f64 / 40.0).is_finite()) {
            return Err(ToolError(format!("the force `{src}` is not finite on 0..{} m", n(d_req))));
        }
        if mu > 0.0 && fun(0.0) <= fr {
            return Err(ToolError(format!("F(0) = {} N does not exceed the friction mu m g = {} N: the block would not move", f3(fun(0.0)), f3(fr))));
        }
        let stop = m::stop_x(&fun, fr, d_req);
        let x_end = stop.unwrap_or(d_req);
        let nt = 60;
        let rows = m::table(&fun, fr, mass, x_end, nt);
        let t_total = rows.last().map(|r| r.t).unwrap_or(1.0);
        if !(t_total.is_finite() && t_total > 0.0) {
            return Err(ToolError("the block does not gain speed under this force: give a force that is positive near x = 0".into()));
        }
        let title = format!("F(x) = {}", short(&src, 20));
        let plot = Plot { expr: expr.clone(), fun: Box::new(fun), x_end, cur: tx.clone(), xlab: "x (m)", ylab: "F (N)", title,
            avg_slope: None, level: (mu > 0.0).then(|| (fr, "f = μ m g".to_string())) };
        (plot, rows, t_total, Control { kind, phi, mu, fr, src, stopped: stop.is_some(), f_const: a.f, k_spring: if kind == "spring" { Some(a.k.unwrap_or(5.0)) } else { None }, p_const: None, big_f: None })
    } else {
        if a.force.is_some() || a.k.is_some() || a.distance.is_some() || a.mu.is_some() || a.angle.is_some() {
            return Err(ToolError("`force`, `k`, `distance`, `mu` and `angle` belong to mode `force_path`".into()));
        }
        if a.f.is_some() && a.p.is_some() {
            return Err(ToolError("give `F` (constant force) or `P` (constant power), not both".into()));
        }
        let t_end = pos(a.t_end, 5.0, "t_end")?;
        if let Some(p) = a.p {
            check_pos(p, "P")?;
            let fun = move |t: f64| { let _ = t; p };
            let x_end = m::x_const_power(p, mass, t_end);
            let plot = Plot { expr: n(p), fun: Box::new(fun), x_end: t_end, cur: tt.clone(), xlab: "t (s)", ylab: "P (W)", title: format!("P = {} W (constant)", f2(p)), avg_slope: None, level: None };
            let ctl = Control { kind: "const_power", phi: 0.0, mu: 0.0, fr: 0.0, src: n(p), stopped: false, f_const: None, k_spring: None, p_const: Some(p), big_f: None };
            let _ = x_end;
            (plot, vec![], t_end, ctl)
        } else {
            let f = a.f.unwrap_or(6.0);
            check_pos(f, "F")?;
            let k = f * f / mass;
            let plot = Plot { expr: format!("{}*x", n(k)), fun: Box::new(move |t| k * t), x_end: t_end, cur: tt.clone(), xlab: "t (s)", ylab: "P (W)", title: "P_inst = F v = F² t / m".to_string(), avg_slope: Some(k / 2.0), level: None };
            let ctl = Control { kind: "const_force", phi: 0.0, mu: 0.0, fr: 0.0, src: n(f), stopped: false, f_const: Some(f), k_spring: None, p_const: None, big_f: Some(f) };
            (plot, vec![], t_end, ctl)
        }
    };
    let nt = rows.len().saturating_sub(1);
    // ---- numbers at the end
    let fin = if power {
        let t = t_total;
        match (ctl.p_const, ctl.big_f) {
            (Some(p), _) => m::Row { x: m::x_const_power(p, mass, t), w: p * t, ke: p * t, v: m::v_const_power(p, mass, t), t },
            (_, Some(f)) => m::Row { x: f * t * t / (2.0 * mass), w: f * f * t * t / (2.0 * mass), ke: f * f * t * t / (2.0 * mass), v: m::v_const_force(f, mass, t), t },
            _ => unreachable!(),
        }
    } else {
        rows[nt]
    };
    let x_end_m = if power { fin.x } else { plot.x_end };
    let f_end = if power { ctl.big_f.unwrap_or(0.0) } else { (plot.fun)(plot.x_end) };
    let (p_inst, p_avg) = if power {
        match (ctl.p_const, ctl.big_f) {
            (Some(p), _) => (p, p),
            (_, Some(f)) => (m::p_inst_const_force(f, mass, fin.t), m::p_avg_const_force(f, mass, fin.t)),
            _ => unreachable!(),
        }
    } else {
        (f_end * fin.v, fin.w / fin.t)
    };
    let w_fric = ctl.fr * x_end_m;
    let w_closed = match (ctl.kind, ctl.f_const, ctl.k_spring) {
        ("constant", Some(f), _) => Some(m::work_const(f, x_end_m, ctl.phi)),
        ("spring", _, Some(k)) => Some(m::work_spring(k, x_end_m)),
        _ => None,
    };
    let slow = dur / t_total;
    // y range of the graph
    let samples: Vec<f64> = (0..=100).map(|i| (plot.fun)(plot.x_end * i as f64 / 100.0)).collect();
    let (mut ymax, mut ymin) = (samples.iter().cloned().fold(f64::MIN, f64::max), samples.iter().cloned().fold(f64::MAX, f64::min));
    if let Some((l, _)) = &plot.level {
        ymax = ymax.max(*l);
    }
    ymax = ymax.max(1e-9) * 1.12;
    ymin = if ymin < 0.0 { ymin * 1.12 } else { 0.0 };
    let _slow_unused = slow;
    let (v_max, f_max) = (if power { fin.v } else { rows.iter().map(|r| r.v).fold(0.0, f64::max) }.max(1e-9), samples.iter().cloned().fold(0.0, |a: f64, b| a.max(b.abs())).max(1e-9));
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let look = is_25d(&w, &a.style)?;
        let (xw, yh) = (w.x[1] - w.x[0], w.y[1] - w.y[0]);
        let start = default_start(d, a.start);
        let t0 = start + 0.8;
        let t_end_s = t0 + dur + 0.5;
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
        let px = |p: f64| p / w.sy;
        let pxx = |p: f64| p / w.sx;
        let (rw, rh) = (rc[2] - rc[0], rc[3] - rc[1]);
        if rh < px(300.0) || rw < pxx(520.0) {
            return Err(ToolError("the drawing area is too small for the block, the graph and the readouts: enlarge `rect` or `size`".into()));
        }
        // trackers: physical motion played as a chain of linear tweens
        ensure_tracker(d, &tt, 0.0)?;
        if power {
            tween(d, &tt, 0.0, t_total, t0, dur)?;
        } else {
            ensure_tracker(d, &tx, 0.0)?;
            ensure_tracker(d, &tw, 0.0)?;
            let mut tc = t0;
            for i in 0..nt {
                let (r0, r1) = (rows[i], rows[i + 1]);
                let sd = dur / nt as f64;
                tween(d, &tx, r0.x, r1.x, tc, sd)?;
                tween(d, &tw, r0.w, r1.w, tc, sd)?;
                tween(d, &tt, r0.t, r1.t, tc, sd)?;
                tc += sd;
            }
        }
        let mut c = Ctx { id: id.clone(), wid: wid.clone(), start, created: vec![] };
        // layout: block scene top left, readouts below it, graph on the right
        let split = rc[0] + 0.43 * rw;
        let gap = pxx(10.0);
        let gapy = px(10.0);
        let scene_h = 0.30 * rh;
        let sp = [rc[0], rc[3] - scene_h, split - gap / 2.0, rc[3]];
        let rp = [rc[0], rc[1], split - gap / 2.0, sp[1] - gapy];
        let gp = [split + gap / 2.0, rc[1], rc[2], rc[3]];
        hide_world_scale(d, &wid);
        for (k, p) in [sp, rp, gp].iter().enumerate() {
            let pid = format!("plate_{id}_{}", ["scene", "readout", "graph"][k]);
            if look {
                put_plate_rect(d, &pid, &wid, &w, *p, start, &mut c.created)?;
            } else {
                let q = vec![p2(p[0], p[1]), p2(p[2], p[1]), p2(p[2], p[3]), p2(p[0], p[3])];
                let v = json!({"id": pid, "label": "panel", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 2, "points": q});
                c.add(d, v, true)?;
            }
        }
        // ---- expressions of the motion
        let tcur = tt.clone();
        let (xs_e, w_e, ke_e): (String, String, String) = if power {
            match (ctl.p_const, ctl.big_f) {
                (Some(p), _) => (format!("({})*sqrt({tcur})*{tcur}", n(m::x_const_power(p, mass, 1.0))), format!("({})*{tcur}", n(p)), format!("({})*{tcur}", n(p))),
                (_, Some(f)) => (format!("({})*{tcur}^2", n(f / (2.0 * mass))), format!("({})*{tcur}^2", n(f * f / (2.0 * mass))), format!("({})*{tcur}^2", n(f * f / (2.0 * mass)))),
                _ => unreachable!(),
            }
        } else {
            (tx.clone(), tw.clone(), format!("max(0,{tw}-({})*{tx})", n(ctl.fr)))
        };
        let v_e = format!("sqrt(max(0,2*({ke_e})/({})))", n(mass));
        let f_cur = if power { format!("({})", n(ctl.big_f.unwrap_or(0.0))) } else { format!("({})", subst_x(&plot.expr, &xs_e)) };
        // ---- graph
        let (gx0, gx1) = (gp[0] + pxx(86.0), gp[2] - pxx(34.0));
        let (gy0, gy1) = (gp[1] + px(78.0), gp[3] - px(120.0));
        let (kx, ky) = ((gx1 - gx0) / plot.x_end, (gy1 - gy0) / (ymax - ymin));
        let gx = |x: f64| gx0 + kx * x;
        let gyv = |y: f64| gy0 + ky * (y - ymin);
        let gz = gyv(0.0);
        // axes and ticks
        c.seg(d, "ax_x", p2(gx0, gz), p2(gx1 + pxx(12.0), gz), C_MUTED, 2.0, false, false)?;
        c.seg(d, "ax_y", p2(gx0, gy0 - px(4.0)), p2(gx0, gy1 + px(10.0)), C_MUTED, 2.0, false, false)?;
        let xs_step = nice_step(plot.x_end / 5.0);
        let mut k = 1;
        while (k as f64) * xs_step <= plot.x_end * 1.0001 {
            let xv = k as f64 * xs_step;
            c.seg(d, &format!("tx{k}"), p2(gx(xv), gz), p2(gx(xv), gz - px(6.0)), C_MUTED, 2.0, false, false)?;
            c.text(d, &format!("tx{k}_lbl"), &f3(xv), p2(gx(xv), gy0 - px(26.0)), 17.0, C_MUTED, "center")?;
            c.tag(d, &format!("tx{k}_lbl"), "label", "tick label");
            k += 1;
        }
        let ys_step = nice_step((ymax - ymin) / 5.0);
        let mut j = (ymin / ys_step).ceil() as i64;
        while (j as f64) * ys_step <= ymax {
            let yv = j as f64 * ys_step;
            c.seg(d, &format!("ty{}", j + 100), p2(gx0, gyv(yv)), p2(gx0 + pxx(6.0), gyv(yv)), C_MUTED, 2.0, false, false)?;
            c.text(d, &format!("ty{}_lbl", j + 100), &f3(yv), p2(gx0 - pxx(10.0), gyv(yv) - px(6.0)), 17.0, C_MUTED, "right")?;
            c.tag(d, &format!("ty{}_lbl", j + 100), "label", "tick label");
            j += 1;
        }
        c.text(d, "xlab", plot.xlab, p2(gx1, gy0 - px(56.0)), 18.0, C_MUTED, "right")?;
        c.text(d, "ylab", plot.ylab, p2(gx0 - pxx(54.0), gy1 + px(30.0)), 18.0, C_MUTED, "left")?;
        // the area (live), under the curve
        let cur = plot.cur.clone();
        let nf = 48;
        let mut pts: Vec<[String; 2]> = vec![];
        for i in 0..=nf {
            let fr = i as f64 / nf as f64;
            let var = format!("{cur}*{}", n(fr));
            pts.push([format!("({})+({})*{var}", n(gx0), n(kx)), format!("({})+({})*({})", n(gz), n(ky), subst_x(&plot.expr, &var))]);
        }
        pts.push([format!("({})+({})*{cur}", n(gx0), n(kx)), n(gz)]);
        pts.push(p2(gx0, gz));
        c.poly(d, "area", "area under the curve: the work", pts, C_AREA, 0.42, true, 0.0)?;
        if let Some((lv, lab)) = &plot.level {
            let fp = vec![[n(gx0), n(gz)], [format!("({})+({})*{cur}", n(gx0), n(kx)), n(gz)], [format!("({})+({})*{cur}", n(gx0), n(kx)), n(gyv(*lv))], [n(gx0), n(gyv(*lv))]];
            c.poly(d, "fric_area", "friction work", fp, C_FRIC, 0.45, true, 0.0)?;
            c.seg(d, "fric_line", p2(gx0, gyv(*lv)), p2(gx1, gyv(*lv)), C_FRIC, 2.0, false, true)?;
            c.text(d, "fric_lbl", lab, p2(gx1, gyv(*lv) + px(8.0)), 17.0, C_FRIC, "right")?;
        }
        if let Some(sl) = plot.avg_slope {
            c.seg(d, "avg_line", p2(gx0, gz), p2(gx1, gyv(sl * plot.x_end)), C_ACC, 3.0, false, true)?;
            c.text(d, "avg_lbl", "P_avg", p2(gx1 - pxx(6.0), gyv(sl * plot.x_end) + px(20.0)), 17.0, C_ACC, "right")?;
        }
        let curve: Vec<[String; 2]> = (0..=100).map(|i| { let x = plot.x_end * i as f64 / 100.0; p2(gx(x), gyv((plot.fun)(x))) }).collect();
        c.poly(d, "curve", "the curve", curve, C_FORCE, 1.0, false, 5.0)?;
        // marker
        let mkx = format!("({})+({})*{cur}", n(gx0), n(kx));
        let mky = format!("({})+({})*({})", n(gz), n(ky), subst_x(&plot.expr, &cur));
        c.seg(d, "drop", [mkx.clone(), n(gz)], [mkx.clone(), mky.clone()], C_FORCE, 2.0, false, true)?;
        let mid = format!("{id}_marker");
        c.add(d, json!({"id": mid, "label": "marker", "type": "point", "on": wid, "x": mkx, "y": mky, "radius": 9.0, "color": C_BODY}), true)?;
        let gtitle = if power { "W = area under P(t) = {W:.2f} J" } else { "W = ∫F dx = {W:.2f} J (shaded)" };
        let gtitle = gtitle.replace("{W:.2f}", &format!("{{{w_e}:.2f}}"));
        crate::tools::text::check_template(d, &gtitle).map_err(|e| ToolError(format!("internal graph title: {}", e.0)))?;
        c.text(d, "gtitle", &gtitle, p2(gx0 - pxx(30.0), gp[3] - px(34.0)), 20.0, C_AREA, "left")?;
        c.text(d, "gsub", &plot.title, p2(gx0 - pxx(30.0), gp[3] - px(60.0)), 17.0, C_MUTED, "left")?;
        c.tag(d, "gsub", "role", "caption");
        // ---- block scene
        let bs = px(46.0);
        let fy = sp[1] + px(26.0);
        let l_max = pxx(96.0);
        let tx0 = sp[0] + pxx(74.0);
        let tx1 = sp[2] - pxx(30.0) - bs.max(pxx(54.0)) - l_max * (ctl.phi.to_radians().cos()).max(0.3);
        let bsx = pxx(54.0);
        let bl = format!("({})+({})*({xs_e})", n(tx0), n((tx1 - tx0) / x_end_m));
        c.poly(d, "floor", "floor", vec![p2(sp[0] + pxx(16.0), fy), p2(sp[2] - pxx(16.0), fy), p2(sp[2] - pxx(16.0), fy - px(10.0)), p2(sp[0] + pxx(16.0), fy - px(10.0))], C_GROUND, 0.9, true, 0.0)?;
        let blk = vec![[bl.clone(), n(fy)], [format!("{bl}+({})", n(bsx)), n(fy)], [format!("{bl}+({})", n(bsx)), n(fy + bs)], [bl.clone(), n(fy + bs)]];
        c.poly(d, "block", "block", blk, C_VEL, 0.95, true, 0.0)?;
        c.text(d, "block_lbl", &format!("{} kg", f2(mass)), [format!("{bl}+({})", n(bsx / 2.0)), n(fy + bs / 2.0 - px(7.0))], 17.0, "#0b1020", "center")?;
        let (cp, sp_) = (ctl.phi.to_radians().cos(), ctl.phi.to_radians().sin());
        let a0 = [format!("{bl}+({})", n(bsx)), n(fy + bs / 2.0)];
        let lenf = if power && ctl.p_const.is_some() { String::from("0") } else if power { n(l_max) } else { format!("(({})*({f_cur})/({}))", n(l_max), n(f_max)) };
        if !(power && ctl.p_const.is_some()) {
            let a1 = [format!("{bl}+({})+{lenf}*{}", n(bsx), n(cp)), format!("({})+{lenf}*{}", n(fy + bs / 2.0), n(sp_))];
            c.seg(d, "farrow", a0, a1.clone(), C_FORCE, 5.0, true, false)?;
            c.text(d, "farrow_lbl", "F", [format!("{}+{}", a1[0], n(pxx(20.0))), format!("({})+{}", a1[1], n(if ctl.phi > 0.0 { px(14.0) } else { -px(6.0) }))], 20.0, C_FORCE, "center")?;
        }
        let vl = format!("((({})*({v_e})/({}))+({}))", n(l_max), n(v_max), n(pxx(8.0)));
        let va = [format!("{bl}+({})", n(bsx / 2.0)), n(fy + bs + px(22.0))];
        c.seg(d, "varrow", va.clone(), [format!("{bl}+({})+{vl}", n(bsx / 2.0)), va[1].clone()], C_ACC, 5.0, true, false)?;
        c.text(d, "varrow_lbl", "v", [format!("{bl}+({})-({})", n(bsx / 2.0), n(pxx(16.0))), n(fy + bs + px(16.0))], 20.0, C_ACC, "center")?;
        if ctl.mu > 0.0 {
            let fa = [bl.clone(), n(fy + bs / 2.0)];
            c.seg(d, "farrow_fr", fa, [format!("{bl}-({})", n(pxx(46.0))), n(fy + bs / 2.0)], C_FRIC, 5.0, true, false)?;
            c.text(d, "farrow_fr_lbl", "f", [format!("{bl}-({})", n(pxx(34.0))), n(fy + bs / 2.0 + px(12.0))], 20.0, C_FRIC, "center")?;
        }
        // ---- readouts
        let nlines = 10.0;
        let step = ((rp[3] - rp[1]) / px(1.0) - 50.0).min(34.0 * nlines) / nlines;
        let line = std::cell::Cell::new(0.0f64);
        let rd = |c: &mut Ctx, d: &mut Doc, text: &str, col: &str| -> Result<()> {
            let ln = line.get();
            let idx = ln as usize + 1;
            line.set(ln + 1.0);
            if text.contains('{') {
                crate::tools::text::check_template(d, text).map_err(|e| ToolError(format!("internal readout template: {}", e.0)))?;
            }
            c.text(d, &format!("readout{idx}"), text, [n(rp[0] + pxx(22.0)), n(rp[3] - px(34.0 + step * ln))], 17.0, col, "left")
        };
        let note = if power && slow > 1.05 { format!(",  slow motion x{}", f3((slow * 10.0).round() / 10.0)) } else if slow < 0.95 { format!(",  fast x{}", f3((10.0 / slow).round() / 10.0)) } else { String::new() };
        let live = |e: &str, fm: &str| format!("{{{e}:{fm}}}");
        if !power {
            let fshow = match ctl.kind {
                "spring" => format!("F = {} x", f3(ctl.k_spring.unwrap_or(0.0))),
                "constant" => format!("F = {} N", f3(ctl.f_const.unwrap_or(0.0))),
                _ => format!("F(x) = {}", short(&ctl.src, 16)),
            };
            let ph = if ctl.phi > 0.0 { format!(", φ = {}°", f3(ctl.phi)) } else { String::new() };
            let mus = if ctl.mu > 0.0 { format!(", μ = {}", f3(ctl.mu)) } else { String::new() };
            rd(&mut c, d, &format!("m = {} kg{mus}{ph}", f3(mass)), C_TEXT)?;
            rd(&mut c, d, &format!("{fshow},  d = {} m", f3(x_end_m)), C_TEXT)?;
            if ctl.kind == "expression" {
                c.tag(d, "readout2", "role", "caption");
            }
            rd(&mut c, d, "KE = W_net,  v = √((2/m) KE)", C_MUTED)?;
            rd(&mut c, d, &format!("x = {} m,   t = {} s", live(&xs_e, ".2f"), live(&tt, ".2f")), C_TEXT)?;
            rd(&mut c, d, &format!("W = {} J,  KE = {} J", live(&w_e, ".2f"), live(&ke_e, ".2f")), C_AREA)?;
            if ctl.mu > 0.0 {
                rd(&mut c, d, &format!("W_friction = -{} J", live(&format!("({})*{xs_e}", n(ctl.fr)), ".2f")), C_FRIC)?;
            }
            rd(&mut c, d, &format!("v = {} m/s", live(&v_e, ".2f")), C_ACC)?;
            rd(&mut c, d, &format!("P_inst = F v = {} W", live(&format!("{f_cur}*{v_e}"), ".2f")), C_FORCE)?;
            rd(&mut c, d, &format!("P_avg = W/t = {} W", live(&format!("{w_e}/max({tt},0.000001)"), ".2f")), C_FORCE)?;
            let last = match (w_closed, ctl.kind) {
                (Some(wc), "spring") => format!("spring: W = k x²/2 = {} J", f3(wc)),
                (Some(wc), _) => format!("W = F d cos φ = {} J", f3(wc)),
                _ => format!("W = ∫F dx = {} J at x = {} m", f3(fin.w), f3(x_end_m)),
            };
            rd(&mut c, d, &last, C_BODY)?;
            if !note.is_empty() {
                rd(&mut c, d, note.trim_start_matches([',', ' ']), C_MUTED)?;
            }
        } else {
            let src = match (ctl.p_const, ctl.big_f) {
                (Some(p), _) => format!("P = {} W constant", f3(p)),
                (_, Some(f)) => format!("F = {} N constant", f3(f)),
                _ => unreachable!(),
            };
            rd(&mut c, d, &format!("m = {} kg, from rest, no friction", f3(mass)), C_TEXT)?;
            rd(&mut c, d, &src, C_TEXT)?;
            if ctl.p_const.is_some() {
                rd(&mut c, d, "v = √((2/m) P t),  W = P t", C_MUTED)?;
                rd(&mut c, d, "P_inst = P_avg = P", C_MUTED)?;
            } else {
                rd(&mut c, d, "v = F t / m,  P = F v = F² t / m", C_MUTED)?;
                rd(&mut c, d, "P_avg = F² t / (2m) = ½ P_inst", C_MUTED)?;
            }
            rd(&mut c, d, &format!("t = {} s,   x = {} m", live(&tt, ".2f"), live(&xs_e, ".2f")), C_TEXT)?;
            rd(&mut c, d, &format!("W = {} J,  KE = {} J", live(&w_e, ".2f"), live(&ke_e, ".2f")), C_AREA)?;
            rd(&mut c, d, &format!("v = {} m/s", live(&v_e, ".2f")), C_ACC)?;
            let pi_e = if ctl.p_const.is_some() { n(ctl.p_const.unwrap_or(0.0)) } else { format!("({})*{tt}", n(ctl.big_f.unwrap_or(0.0).powi(2) / mass)) };
            let pa_e = if ctl.p_const.is_some() { n(ctl.p_const.unwrap_or(0.0)) } else { format!("{w_e}/max({tt},0.000001)") };
            rd(&mut c, d, &format!("P_inst = {} W", live(&pi_e, ".2f")), C_FORCE)?;
            rd(&mut c, d, &format!("P_avg = {} W", live(&pa_e, ".2f")), C_FORCE)?;
            rd(&mut c, d, &format!("end {} s: {} W, avg {} W", f3(fin.t), f3(p_inst), f3(p_avg)), C_BODY)?;
            if !note.is_empty() {
                rd(&mut c, d, note.trim_start_matches([',', ' ']), C_MUTED)?;
            }
        }
        data = json!({"mode": mode, "kind": ctl.kind, "m": mass, "g": g, "W": fin.w, "W_friction": w_fric, "W_net": fin.w - w_fric, "KE": fin.ke, "v": fin.v,
            "P_inst": p_inst, "P_avg": p_avg, "t": fin.t, "x_end": x_end_m, "F_end": f_end, "mu": ctl.mu, "friction_force": ctl.fr,
            "W_closed": w_closed, "stopped_early": ctl.stopped, "slow_motion": slow, "force_expr": plot.expr, "angle": ctl.phi});
        summary = format!("work `{id}` ({}): W = {} J, KE = {} J, v = {} m/s, P_inst = {} W, P_avg = {} W", mode, f3(fin.w), f3(fin.ke), f3(fin.v), f3(p_inst), f3(p_avg));
        if look {
            auto_look(d, &c.created, &[]);
        }
        data["duration"] = json!(dur);
        data["start"] = json!(start);
        data["motion_starts"] = json!(r3(t0));
        data["motion_end"] = json!(r3(t_end_s));
        data["end"] = json!(r3(t_end_s));
        created = c.created.clone();
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, t_end_s);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    Ok(Outcome::new(summary).created(created).data(data))
}

struct Control {
    kind: &'static str,
    phi: f64,
    mu: f64,
    fr: f64,
    src: String,
    stopped: bool,
    f_const: Option<f64>,
    k_spring: Option<f64>,
    p_const: Option<f64>,
    big_f: Option<f64>,
}

fn wrap(e: &str) -> String {
    format!("({e})")
}

fn short(s: &str, max: usize) -> String {
    let t: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    if t.chars().count() > max { format!("{}…", t.chars().take(max - 1).collect::<String>()) } else { t }
}

/// A user force: an expression whose only variable is `x`.
fn check_force(e: &str) -> Result<String> {
    crate::types::check_expr(e, &["x".to_string()])
}
