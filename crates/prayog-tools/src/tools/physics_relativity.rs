//! Physics toolset: `phys_relativity`. Special relativity in five modes, `light_clock` | `contraction` | `gamma` | `addition` |
//! `energy`. Two cards: the picture of the mode (the light clocks, the trains, or a graph) and a second card with a
//! supporting figure (the clock triangle, L/L0 against beta, a table, bars) above the readouts. Velocities are fractions of c.
//! The maths lives in `crate::physics::relativity`.
use super::build::n;
use super::physics::*;
use super::physics_gauss::{fin, Card, Ctx, CW};
use super::physics_lc::{dashed, dot, seg, si, sig3, P};
use super::physics_look::{auto_look, hide_world_scale, is_25d, put_plate_rect, CARD_TITLE_DROP};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::relativity as rel;
use crate::registry::ToolDef;
use crate::session::Session;
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

const C_REST: &str = "#4dd0e1";
const C_MOVE: &str = "#ffd166";
const C_RUN: &str = "#ba68c8";
const C_RED: &str = "#ef5350";
const C_GREEN: &str = "#66bb6a";
const C_WIRE: &str = "#9fb0c8";
const C_LIGHT: &str = "#e8eaed";
const LIGHT_SPEED: f64 = 299_792_458.0;

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_relativity", "physics", 2, "Special relativity, `mode` light_clock | contraction | gamma | addition | energy. Speeds are fractions of c (`beta`, default 0.6, 0 to 0.999), gamma = 1/sqrt(1 - beta^2). `light_clock` (default): a light clock at rest (a photon bouncing between two mirrors, tick dt0 = 2L/c, `tick` in ns, default 1) beside the same clock moving at beta, whose photon runs the zig-zag; the clock triangle cdt/2 (hypotenuse), c dt0/2 (vertical) and v dt/2 (horizontal) gives dt = gamma dt0, and the photons are animated over the hold (the rest clock ticks gamma times per moving tick). `contraction`: a train of proper length `length` (m, default 100) at rest above the same train moving at beta, L = L0/gamma, with L/L0 = sqrt(1 - beta^2) against beta. `gamma`: the graph of gamma(beta) with a marker at the chosen beta, the beta readout and a table of landmark values. `addition`: velocity addition u' = (u + v)/(1 + uv/c^2) with `u` (default 0.8) in a frame moving at v = `beta`, against the Galilean u + v and the limit c; the result never reaches c. `energy`: E = gamma m c^2 and KE = (gamma - 1) m c^2 against the Newtonian 1/2 m v^2 for the rest energy `mass_mev` (MeV, default 0.511, an electron), graph and bars. Static layout (animated photons in light_clock), revealed over 0.8 s and held `hold` seconds (default 5); 2.5D card look by default, `style: \"flat\"` opts out. Refuses beta outside 0..0.999, u outside 0..0.999, a non-positive tick, length or mass_mev, an unknown mode and an option used in a mode that does not take it (`tick` light_clock, `length` contraction, `u` addition, `mass_mev` energy). Returns the mode, beta, gamma, and per mode: dt0_ns, dt_ns, clock_length_m, run_m (light_clock); length_m, l_m, shortening_m (contraction); rate (1/gamma); u, v, u_prime, galilean (addition); mass_mev, e_mev, ke_mev, ke_classical_mev (energy).", RelArgs, r#"{"id":"rel","mode":"light_clock","beta":0.6}"#, phys_relativity)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RelArgs {
    /// Id prefix (default `rel`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `light_clock` (default), `contraction`, `gamma`, `addition` or `energy`.
    pub mode: Option<String>,
    /// Speed as a fraction of c, 0 to 0.999 (default 0.6; the frame speed v for `addition`).
    pub beta: Option<f64>,
    /// Speed u of the object in the moving frame, fraction of c (addition only; default 0.8).
    pub u: Option<f64>,
    /// Rest tick of the light clock in ns (light_clock only; default 1).
    pub tick: Option<f64>,
    /// Proper length of the train in metres (contraction only; default 100).
    pub length: Option<f64>,
    /// Rest energy m c^2 in MeV (energy only; default 0.511).
    pub mass_mev: Option<f64>,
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

/// Axes of a graph inside a card (card px): value ranges `0..xm`, `0..ym`.
struct Ax {
    x0: f64,
    x1: f64,
    y0: f64,
    y1: f64,
    xm: f64,
    ym: f64,
}
impl Ax {
    fn fx(&self, v: f64) -> f64 {
        self.x0 + (self.x1 - self.x0) * v / self.xm
    }
    fn fy(&self, v: f64) -> f64 {
        self.y0 + (self.y1 - self.y0) * v / self.ym
    }
}

fn poly(c: &mut Ctx, d: &mut crate::session::Doc, cd: &Card, name: &str, b: [f64; 4], start: f64) -> Result<()> {
    let pts = vec![cd.pt(b[0], b[1]), cd.pt(b[2], b[1]), cd.pt(b[2], b[3]), cd.pt(b[0], b[3])];
    c.add(d, json!({"id": format!("{}_{name}", c.id), "label": "panel area", "type": "polygon", "on": c.wid, "closed": true, "color": C_MUTED, "width": 1.5, "fill": "#0b1224", "fill_opacity": 0.9, "points": pts}), false, start)?;
    Ok(())
}
#[allow(clippy::too_many_arguments)]
fn rect(c: &mut Ctx, d: &mut crate::session::Doc, cd: &Card, name: &str, b: [f64; 4], col: &str, op: f64, start: f64) -> Result<()> {
    let pts = vec![cd.pt(b[0], b[1]), cd.pt(b[2], b[1]), cd.pt(b[2], b[3]), cd.pt(b[0], b[3])];
    c.add(d, json!({"id": format!("{}_{name}", c.id), "label": "bar", "type": "polygon", "on": c.wid, "closed": true, "color": col, "width": 1.5, "fill": col, "fill_opacity": op, "points": pts}), false, start)
        .map(|_| ())
}
#[allow(clippy::too_many_arguments)]
fn draw_axes(c: &mut Ctx, d: &mut crate::session::Doc, cd: &Card, ax: &Ax, xt: &[f64], yt: &[f64], xlab: &str, ylab: &str, start: f64) -> Result<()> {
    seg(c, d, cd, "ax_x", &[(ax.x0, ax.y0), (ax.x1 + 10.0, ax.y0)], C_WIRE, 3.0, start)?;
    seg(c, d, cd, "ax_y", &[(ax.x0, ax.y0), (ax.x0, ax.y1 + 10.0)], C_WIRE, 3.0, start)?;
    for (i, &v) in xt.iter().enumerate() {
        let x = ax.fx(v);
        seg(c, d, cd, &format!("xt{i}"), &[(x, ax.y0), (x, ax.y0 - 8.0)], C_WIRE, 2.0, start)?;
        tick_text(c, d, &format!("xl{i}"), &sig3(v), cd.pt(x, ax.y0 - 34.0), "center", start)?;
    }
    for (i, &v) in yt.iter().enumerate() {
        let y = ax.fy(v);
        seg(c, d, cd, &format!("yt{i}"), &[(ax.x0 - 8.0, y), (ax.x0, y)], C_WIRE, 2.0, start)?;
        tick_text(c, d, &format!("yl{i}"), &sig3(v), cd.pt(ax.x0 - 14.0, y - 4.0), "right", start)?;
    }
    c.text(d, "x_name", xlab, cd.pt(ax.x1, ax.y0 - 58.0), C_MUTED, "right", start)?;
    if ylab.is_empty() {
        return Ok(());
    }
    c.text(d, "y_name", ylab, cd.pt(ax.x0 - 6.0, ax.y1 + 22.0), C_MUTED, "left", start)
}
fn tick_text(c: &mut Ctx, d: &mut crate::session::Doc, name: &str, text: &str, at: [String; 2], align: &str, start: f64) -> Result<()> {
    let mut v = text_obj(&format!("{}_{name}", c.id), &c.wid.clone(), text, at, 17.0, C_MUTED, align);
    v["label"] = json!("tick label");
    c.add(d, v, false, start).map(|_| ())
}
#[allow(clippy::too_many_arguments)]
fn curve(c: &mut Ctx, d: &mut crate::session::Doc, cd: &Card, ax: &Ax, name: &str, f: &dyn Fn(f64) -> f64, b_max: f64, col: &str, w: f64, start: f64) -> Result<()> {
    let nn = 500;
    let mut run: Vec<P> = vec![];
    let mut k = 0;
    for i in 0..=nn {
        let b = b_max * i as f64 / nn as f64;
        let v = f(b);
        if v <= ax.ym * 1.0001 {
            run.push((ax.fx(b), ax.fy(v)));
        }
        if (v > ax.ym * 1.0001 || i == nn) && !run.is_empty() {
            if run.len() >= 2 {
                seg(c, d, cd, &format!("{name}{k}"), &run, col, w, start)?;
                k += 1;
            }
            run.clear();
        }
    }
    Ok(())
}
fn nice_up(x: f64, step: f64) -> f64 {
    (x / step).ceil() * step
}

fn phys_relativity(s: &mut Session, a: RelArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "rel".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let hold = fin(a.hold.unwrap_or(5.0), "hold")?;
    if hold <= 0.0 {
        return Err(ToolError("hold must be positive".into()));
    }
    let mode = a.mode.clone().unwrap_or_else(|| "light_clock".into()).to_lowercase();
    if !["light_clock", "contraction", "gamma", "addition", "energy"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (`light_clock`, `contraction`, `gamma`, `addition` or `energy`)")));
    }
    for (given, name, only) in [(a.tick.is_some(), "tick", "light_clock"), (a.length.is_some(), "length", "contraction"), (a.u.is_some(), "u", "addition"), (a.mass_mev.is_some(), "mass_mev", "energy")] {
        if given && mode != only {
            return Err(ToolError(format!("{name} is for mode `{only}` only")));
        }
    }
    let beta = fin(a.beta.unwrap_or(0.6), "beta")?;
    if !(0.0..=0.999).contains(&beta) {
        return Err(ToolError("beta must be between 0 and 0.999 (a fraction of the speed of light)".into()));
    }
    if mode == "light_clock" && beta < 0.01 {
        return Err(ToolError("beta must be at least 0.01 for a light clock (at 0 the two clocks are the same)".into()));
    }
    let uu = fin(a.u.unwrap_or(0.8), "u")?;
    if !(0.0..=0.999).contains(&uu) {
        return Err(ToolError("u must be between 0 and 0.999 (a fraction of the speed of light)".into()));
    }
    let tick = fin(a.tick.unwrap_or(1.0), "tick")?;
    let l0 = fin(a.length.unwrap_or(100.0), "length")?;
    let mev = fin(a.mass_mev.unwrap_or(0.511), "mass_mev")?;
    if !(1e-3..=1e6).contains(&tick) || !(1e-6..=1e9).contains(&l0) || !(1e-6..=1e6).contains(&mev) {
        return Err(ToolError("tick must be 0.001 to 1e6 ns, length 1e-6 to 1e9 m and mass_mev 1e-6 to 1e6 MeV".into()));
    }
    let gm = rel::lorentz_gamma(beta);
    let dt0 = tick * 1e-9;
    let dt = gm * dt0;
    let lc = LIGHT_SPEED * dt0 / 2.0;
    let up = rel::add_velocities(uu, beta);
    let (ke, kc) = (rel::kinetic_rel(beta) * mev, rel::kinetic_classical(beta) * mev);
    let mut data = json!({"mode": mode, "beta": beta, "gamma": gm, "rate": 1.0 / gm});
    match mode.as_str() {
        "light_clock" => {
            data["dt0_ns"] = json!(tick);
            data["dt_ns"] = json!(dt * 1e9);
            data["clock_length_m"] = json!(lc);
            data["run_m"] = json!(rel::light_clock_run(lc, beta));
        }
        "contraction" => {
            let lm = rel::contracted_length(l0, beta);
            data["length_m"] = json!(l0);
            data["l_m"] = json!(lm);
            data["shortening_m"] = json!(l0 - lm);
        }
        "addition" => {
            data["u"] = json!(uu);
            data["v"] = json!(beta);
            data["u_prime"] = json!(up);
            data["galilean"] = json!(uu + beta);
        }
        "energy" => {
            data["mass_mev"] = json!(mev);
            data["e_mev"] = json!(gm * mev);
            data["ke_mev"] = json!(ke);
            data["ke_classical_mev"] = json!(kc);
        }
        _ => {}
    }

    let b_txt = format!("β = {}", sig3(beta));
    let lines: Vec<(String, &str)> = match mode.as_str() {
        "light_clock" => vec![
            (format!("{b_txt}, γ = {}", sig3(gm)), C_LIGHT),
            (format!("rest tick: Δt0 = 2L/c = {}", si(dt0, "s")), C_REST),
            ("(cΔt)² = (cΔt0)² + (vΔt)²".to_string(), C_RUN),
            (format!("Δt = γΔt0 = {}", si(dt, "s")), C_MOVE),
            (format!("rate = 1/γ = {}", sig3(1.0 / gm)), C_GREEN),
        ],
        "contraction" => vec![
            (format!("{b_txt}, γ = {}", sig3(gm)), C_LIGHT),
            (format!("proper length L0 = {}", si(l0, "m")), C_REST),
            (format!("L = L0/γ = {}", si(l0 / gm, "m")), C_MOVE),
            (format!("shorter by {} ({}%)", si(l0 - l0 / gm, "m"), sig3(100.0 * (1.0 - 1.0 / gm))), C_GREEN),
            ("along the motion only".to_string(), C_MUTED),
        ],
        "gamma" => vec![
            (b_txt.clone(), C_LIGHT),
            (format!("γ = {} (Lorentz factor)", sig3(gm)), C_MOVE),
            ("Δt = γΔt0, L = L0/γ".to_string(), C_RUN),
            ("slow: Δt ≈ Δt0, L ≈ L0".to_string(), C_GREEN),
            ("as v → c, γ → ∞".to_string(), C_RED),
        ],
        "addition" => vec![
            (format!("u = {}c, frame speed v = {}c", sig3(uu), sig3(beta)), C_LIGHT),
            ("u' = (u + v) c²/(c² + uv)".to_string(), C_RUN),
            (format!("u' = {}c, never above c", sig3(up)), C_MOVE),
            (format!("Galilean u + v = {}c", sig3(uu + beta)), C_RED),
            ("if u = c then u' = c for every v".to_string(), C_GREEN),
        ],
        _ => vec![
            (format!("{b_txt}, γ = {}", sig3(gm)), C_LIGHT),
            (format!("rest energy mc² = {}", si(mev * 1e6, "eV")), C_REST),
            (format!("E = γmc² = {}", si(gm * mev * 1e6, "eV")), C_MOVE),
            (format!("KE = E − mc² = {}", si(ke * 1e6, "eV")), C_GREEN),
            (format!("Newtonian ½mv² = {}", si(kc * 1e6, "eV")), C_RED),
        ],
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
        let frac = match mode.as_str() {
            "light_clock" => 0.60,
            "contraction" => 0.58,
            _ => 0.55,
        };
        let split = rc_[0] + frac * rw;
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
            "light_clock" => ("Light clocks: at rest and moving", "The clock triangle"),
            "contraction" => ("Length contraction: a train", "L / L0 against β"),
            "gamma" => ("The Lorentz factor γ against β", "Landmark values"),
            "addition" => ("Velocity addition u' against u", "Speeds on a line, in units of c"),
            _ => ("Kinetic energy against β", "Energies"),
        };
        c.text(d, "title", titles.0, pc.pt(16.0, pc.h() - CARD_TITLE_DROP), C_TEXT, "left", start)?;
        c.text(d, "s_title", titles.1, gc.pt(16.0, gc.h() - CARD_TITLE_DROP), C_TEXT, "left", start)?;
        // readouts under the side card's figure
        let ro_h = 5.0 * 30.0 + 14.0;
        for (i, (txt, colr)) in lines.iter().enumerate() {
            c.text(d, &format!("rd{}", i + 1), txt, gc.pt(18.0, ro_h - 30.0 - 30.0 * i as f64), colr, "left", start)?;
        }
        let (aw0, aw1, ay0, ay1) = (18.0, gc.w() - 18.0, ro_h + 8.0, gc.h() - 48.0);
        poly(&mut c, d, &gc, "aux", [aw0, ay0, aw1, ay1], start)?;
        let (vx0, vy0, vx1, vy1) = (18.0, 18.0, pc.w() - 18.0, pc.h() - 48.0);
        poly(&mut c, d, &pc, "view", [vx0, vy0, vx1, vy1], start)?;

        // a graph filling the main card
        let gax = Ax { x0: 78.0, x1: pc.w() - 50.0, y0: 96.0, y1: pc.h() - 92.0, xm: 1.0, ym: 1.0 };
        let bt = [0.0, 0.2, 0.4, 0.6, 0.8, 1.0];

        match mode.as_str() {
            "light_clock" => {
                let tr = format!("{id}_ph");
                ensure_tracker(d, &tr, 0.0)?;
                let (mw, xr, xm0) = (36.0, vx0 + 40.0, vx0 + 125.0);
                let ybot = vy0 + 84.0;
                let lmax = (vy1 - 52.0) - ybot;
                let l = lmax.min((vx1 - 12.0 - mw / 2.0 - xm0) / (2.0 * beta * gm));
                let (ytop, run) = (ybot + l, 2.0 * beta * gm * l);
                let tt = &tr;
                // rest clock
                for (nm, y) in [("r_bot", ybot), ("r_top", ytop)] {
                    seg(&mut c, d, &pc, nm, &[(xr - mw / 2.0, y), (xr + mw / 2.0, y)], C_REST, 6.0, start)?;
                }
                dashed(&mut c, d, &pc, "r_beam", &[(xr, ybot), (xr, ytop)], C_MUTED, start)?;
                let u_r = format!("{}*{tt}", n(gm));
                let tri = |u: &str| format!("abs(2*({u}-floor({u}+0.5)))");
                let yr = format!("{}+({})*{}", n(pc.r[1] + ybot / pc.sy), n(l / pc.sy), tri(&u_r));
                c.add(d, json!({"id": format!("{id}_ph_rest"), "label": "photon", "type": "point", "on": wid, "x": n(pc.r[0] + xr / pc.sx), "y": yr, "radius": 9, "color": C_LIGHT}), false, start)?;
                c.chip(d, "r_cap", &pc, "At rest", vx0 + 10.0, vy1 - 22.0, "left", C_REST, start)?;
                c.chip(d, "r_ticks", &pc, &format!("moving clock: one tick per {} ns", sig3(gm * tick)), vx0 + 10.0, vy1 - 66.0, "left", C_REST, start)?;
                // moving clock: ghosts at the start and the end of one tick, the triangle, the zig-zag, the live clock
                for (k, x) in [("g0", xm0), ("g1", xm0 + run)] {
                    for (nm, y) in [("b", ybot), ("t", ytop)] {
                        dashed(&mut c, d, &pc, &format!("{k}_{nm}"), &[(x - mw / 2.0, y), (x + mw / 2.0, y)], C_MUTED, start)?;
                    }
                }
                seg(&mut c, d, &pc, "zig", &[(xm0, ybot), (xm0 + run / 2.0, ytop), (xm0 + run, ybot)], C_MOVE, 3.0, start)?;
                dashed(&mut c, d, &pc, "tri_v", &[(xm0 + run / 2.0, ybot), (xm0 + run / 2.0, ytop)], C_REST, start)?;
                seg(&mut c, d, &pc, "tri_h", &[(xm0, ybot - 14.0), (xm0 + run / 2.0, ybot - 14.0)], C_RUN, 3.5, start)?;
                let xe = |off: f64| format!("{}+({})*{tt}", n(pc.r[0] + (xm0 + off) / pc.sx), n(run / pc.sx));
                for (nm, y) in [("m_bot", ybot), ("m_top", ytop)] {
                    let yy = n(pc.r[1] + y / pc.sy);
                    c.line(d, nm, "mirror", vec![[xe(-mw / 2.0), yy.clone()], [xe(mw / 2.0), yy]], C_MOVE, 6.0, false, None, start)?;
                }
                let ym = format!("{}+({})*{}", n(pc.r[1] + ybot / pc.sy), n(l / pc.sy), tri(tt));
                c.add(d, json!({"id": format!("{id}_ph_move"), "label": "photon", "type": "point", "on": wid, "x": xe(0.0), "y": ym, "radius": 9, "color": C_LIGHT}), false, start)?;
                c.chip(d, "m_cap", &pc, &format!("Moving at {}c", sig3(beta)), xm0 - mw / 2.0, vy1 - 22.0, "left", C_MOVE, start)?;
                c.chip(d, "h_lbl", &pc, "vΔt/2", (xm0 + run / 4.0).max(vx0 + 196.0), ybot - 44.0, "center", C_RUN, start)?;
                // the clock triangle in the side card
                let (hh, vv, hy) = (beta * gm, 1.0, gm);
                let (aw, ah) = (aw1 - aw0, ay1 - ay0);
                let sc = ((aw - 175.0) / hh).min((ah - 110.0) / vv);
                let (tx0, ty0) = (aw0 + 72.0 + (aw - 175.0 - hh * sc).max(0.0) / 2.0, ay0 + 56.0);
                let (p1, p2) = ((tx0 + hh * sc, ty0), (tx0 + hh * sc, ty0 + vv * sc));
                seg(&mut c, d, &gc, "t_hyp", &[(tx0, ty0), p2], C_MOVE, 4.0, start)?;
                seg(&mut c, d, &gc, "t_vert", &[p1, p2], C_REST, 4.0, start)?;
                seg(&mut c, d, &gc, "t_horz", &[(tx0, ty0), p1], C_RUN, 4.0, start)?;
                seg(&mut c, d, &gc, "t_right", &[(p1.0 - 14.0, ty0), (p1.0 - 14.0, ty0 + 14.0), (p1.0, ty0 + 14.0)], C_WIRE, 2.0, start)?;
                let hl = (hy * sc).max(1.0);
                let (nx, ny) = (-vv * sc / hl, hh * sc / hl);
                c.chip(d, "t_hyp_lbl", &gc, "cΔt/2", (tx0 + p2.0) / 2.0 + 44.0 * nx, (ty0 + p2.1) / 2.0 + 44.0 * ny, "center", C_MOVE, start)?;
                c.chip(d, "t_vert_lbl", &gc, "cΔt0/2", p1.0 + 14.0, (ty0 + p2.1) / 2.0, "left", C_REST, start)?;
                c.chip(d, "t_horz_lbl", &gc, "vΔt/2", (tx0 + p1.0) / 2.0, ty0 - 36.0, "center", C_RUN, start)?;
                tween(d, &tr, 0.0, 1.0, start + 0.8, hold)?;
            }
            "contraction" => {
                let lpx0 = (vx1 - vx0) - 140.0;
                let lpx = lpx0 / gm;
                let x0 = vx0 + 30.0;
                let cars = 5;
                let gap = 5.0;
                let track = |c: &mut Ctx, d: &mut crate::session::Doc, tag: &str, yb: f64, len: f64, col: &str, lab: String| -> Result<()> {
                    let cw = (len - gap * (cars as f64 - 1.0)) / cars as f64;
                    for k in 0..cars {
                        let xa = x0 + k as f64 * (cw + gap);
                        rect(c, d, &pc, &format!("{tag}_car{k}"), [xa, yb, xa + cw, yb + 56.0], col, 0.8, start)?;
                    }
                    seg(c, d, &pc, &format!("{tag}_gnd"), &[(x0 - 10.0, yb - 8.0), (vx1 - 20.0, yb - 8.0)], C_WIRE, 2.5, start)?;
                    let yd = yb + 56.0 + 22.0;
                    seg(c, d, &pc, &format!("{tag}_dim"), &[(x0, yd), (x0 + len, yd)], col, 3.0, start)?;
                    seg(c, d, &pc, &format!("{tag}_dim0"), &[(x0, yd - 9.0), (x0, yd + 9.0)], col, 3.0, start)?;
                    seg(c, d, &pc, &format!("{tag}_dim1"), &[(x0 + len, yd - 9.0), (x0 + len, yd + 9.0)], col, 3.0, start)?;
                    c.chip(d, &format!("{tag}_lbl"), &pc, &lab, x0, yd + 30.0, "left", col, start)
                };
                let y_mov = vy0 + 26.0;
                let y_rest = vy0 + (vy1 - vy0) * 0.56;
                track(&mut c, d, "rest", y_rest, lpx0, C_REST, format!("At rest: L0 = {}", si(l0, "m")))?;
                track(&mut c, d, "mov", y_mov, lpx, C_MOVE, format!("Moving at {}c: L = {}", sig3(beta), si(l0 / gm, "m")))?;
                let xa = x0 + lpx + 16.0;
                c.arrow(d, "v_arrow", &pc, (xa, y_mov + 28.0), (xa + 70.0, y_mov + 28.0), C_MOVE, start)?;
                c.chip(d, "v_lbl", &pc, &format!("v = {}c", sig3(beta)), xa, y_mov + 64.0, "left", C_MOVE, start)?;
                // L / L0 against beta
                let ax = Ax { x0: aw0 + 64.0, x1: aw1 - 30.0, y0: ay0 + 66.0, y1: ay1 - 22.0, xm: 1.0, ym: 1.0 };
                draw_axes(&mut c, d, &gc, &ax, &bt, &[0.0, 0.5, 1.0], "β", "", start)?;
                curve(&mut c, d, &gc, &ax, "lc", &|b| 1.0 / rel::lorentz_gamma(b), 1.0, C_MOVE, 4.0, start)?;
                dashed(&mut c, d, &gc, "m_v", &[(ax.fx(beta), ax.y0), (ax.fx(beta), ax.fy(1.0 / gm))], C_MUTED, start)?;
                dot(&mut c, d, &gc, "m_dot", (ax.fx(beta), ax.fy(1.0 / gm)), C_MOVE, start)?;
                c.chip(d, "m_lbl", &gc, &format!("ratio = {}", sig3(1.0 / gm)), ax.x0 + 18.0, ax.fy(0.3), "left", C_MOVE, start)?;
            }
            "gamma" => {
                let ym = if gm <= 7.5 { 8.0 } else { nice_up(gm * 1.15, 2.0) };
                let ax = Ax { ym, ..gax };
                let ytk: Vec<f64> = (1..=(ym as usize)).filter(|k| (*k as f64) % if ym > 12.0 { 4.0 } else { 2.0 } == 0.0 || *k == 1).map(|k| k as f64).collect();
                draw_axes(&mut c, d, &pc, &ax, &bt, &ytk, "β = v/c", "γ", start)?;
                dashed(&mut c, d, &pc, "asym", &[(ax.fx(1.0), ax.y0), (ax.fx(1.0), ax.y1)], C_RED, start)?;
                c.chip(d, "asym_lbl", &pc, "v = c", ax.fx(1.0) - 14.0, ax.y1 - 12.0, "right", C_RED, start)?;
                curve(&mut c, d, &pc, &ax, "g", &rel::lorentz_gamma, 0.9995, C_MOVE, 4.5, start)?;
                dashed(&mut c, d, &pc, "m_v", &[(ax.fx(beta), ax.y0), (ax.fx(beta), ax.fy(gm))], C_MUTED, start)?;
                dashed(&mut c, d, &pc, "m_h", &[(ax.x0, ax.fy(gm)), (ax.fx(beta), ax.fy(gm))], C_MUTED, start)?;
                dot(&mut c, d, &pc, "m_dot", (ax.fx(beta), ax.fy(gm)), C_MOVE, start)?;
                let txt = format!("β = {}, γ = {}", sig3(beta), sig3(gm));
                let w = CW * txt.chars().count() as f64 + 12.0;
                let xr = (ax.fx(beta) - 18.0).max(ax.x0 + w);
                c.chip(d, "m_lbl", &pc, &txt, xr, ax.fy(gm) + 38.0, "right", C_MOVE, start)?;
                // landmark table
                let rows = [0.1, 0.5, 0.8, 0.9, 0.99, 0.999];
                for (i, &b) in rows.iter().enumerate() {
                    let y = ay1 - 36.0 - 30.0 * i as f64;
                    c.text(d, &format!("tb{i}"), &format!("β = {:<6}  γ = {}", sig3(b), sig3(rel::lorentz_gamma(b))), gc.pt(aw0 + 30.0, y), C_LIGHT, "left", start)?;
                }
            }
            "addition" => {
                let ax = Ax { ym: 2.0, ..gax };
                draw_axes(&mut c, d, &pc, &ax, &bt, &[0.0, 0.5, 1.0, 1.5, 2.0], "u (in units of c)", "u'", start)?;
                dashed(&mut c, d, &pc, "c_line", &[(ax.x0, ax.fy(1.0)), (ax.x1, ax.fy(1.0))], C_RED, start)?;
                c.chip(d, "c_lbl", &pc, "c", ax.x1 + 16.0, ax.fy(1.0), "center", C_RED, start)?;
                seg(&mut c, d, &pc, "gal", &[(ax.fx(0.0), ax.fy(beta)), (ax.fx(1.0), ax.fy(1.0 + beta))], C_MUTED, 3.0, start)?;
                curve(&mut c, d, &pc, &ax, "rl", &|u| rel::add_velocities(u, beta), 1.0, C_MOVE, 4.5, start)?;
                dashed(&mut c, d, &pc, "m_v", &[(ax.fx(uu), ax.y0), (ax.fx(uu), ax.fy(uu + beta))], C_MUTED, start)?;
                dot(&mut c, d, &pc, "m_dot_gal", (ax.fx(uu), ax.fy(uu + beta)), C_MUTED, start)?;
                dot(&mut c, d, &pc, "m_dot_rel", (ax.fx(uu), ax.fy(up)), C_MOVE, start)?;
                let flip = uu > 0.5;
                let g_txt = format!("u + v = {}c", sig3(uu + beta));
                let r_txt = format!("u' = {}c", sig3(up));
                let gx_ = if flip { ax.fx(uu) - 16.0 } else { ax.fx(uu) + 16.0 };
                let al = if flip { "right" } else { "left" };
                c.chip(d, "g_lbl", &pc, &g_txt, gx_, ax.fy(uu + beta) + 30.0, al, C_MUTED, start)?;
                c.chip(d, "r_lbl", &pc, &r_txt, gx_, ax.fy(up) - 40.0, al, C_MOVE, start)?;
                // number line, four rows
                let sc = (aw1 - aw0 - 44.0) / (uu + beta).max(1.1);
                let xs = aw0 + 22.0;
                dashed(&mut c, d, &gc, "nl_c", &[(xs + sc, ay0 + 8.0), (xs + sc, ay1 - 40.0)], C_RED, start)?;
                c.chip(d, "nl_c_lbl", &gc, "c", xs + sc, ay1 - 20.0, "center", C_RED, start)?;
                let rows = [(uu, 0.0, "u".to_string(), C_REST), (beta, uu, "v".to_string(), C_RUN), (uu + beta, 0.0, format!("u + v = {}c", sig3(uu + beta)), C_MUTED), (up, 0.0, format!("u' = {}c", sig3(up)), C_MOVE)];
                for (i, (len, off, lab, col)) in rows.iter().enumerate() {
                    let y = ay1 - 44.0 - 50.0 * i as f64;
                    rect(&mut c, d, &gc, &format!("nl{i}"), [xs + off * sc, y - 8.0, xs + (off + len) * sc, y + 8.0], col, 0.85, start)?;
                    let lab = if i < 2 { format!("{lab} = {}c", sig3(*len)) } else { lab.clone() };
                    c.chip(d, &format!("nl_lbl{i}"), &gc, &lab, xs + off * sc, y + 24.0, "left", col, start)?;
                }
            }
            _ => {
                let kmax = rel::kinetic_rel(beta);
                let ym = nice_up((1.6 * kmax).max(1.0), 0.5);
                let ax = Ax { ym, ..gax };
                let ytk: Vec<f64> = (0..=(2.0 * ym) as usize).map(|k| k as f64 * 0.5).filter(|v| *v > 0.0 && (ym <= 2.0 || v.fract() == 0.0)).collect();
                draw_axes(&mut c, d, &pc, &ax, &bt, &ytk, "β = v/c", "KE in units of mc²", start)?;
                curve(&mut c, d, &pc, &ax, "cl", &rel::kinetic_classical, 1.0, C_REST, 4.0, start)?;
                curve(&mut c, d, &pc, &ax, "rl", &rel::kinetic_rel, 0.9995, C_MOVE, 4.5, start)?;
                dashed(&mut c, d, &pc, "m_v", &[(ax.fx(beta), ax.y0), (ax.fx(beta), ax.fy(kmax))], C_MUTED, start)?;
                dot(&mut c, d, &pc, "m_dot_rel", (ax.fx(beta), ax.fy(kmax)), C_MOVE, start)?;
                dot(&mut c, d, &pc, "m_dot_cl", (ax.fx(beta), ax.fy(rel::kinetic_classical(beta))), C_REST, start)?;
                c.chip(d, "r_lbl", &pc, &format!("KE ratio = {}", sig3(kmax)), ax.x0 + 22.0, ax.y1 - 14.0, "left", C_MOVE, start)?;
                c.chip(d, "c_lbl", &pc, &format!("½mv² ratio = {}", sig3(rel::kinetic_classical(beta))), ax.x0 + 22.0, ax.y1 - 54.0, "left", C_REST, start)?;
                // bars: E0, E, KE, classical
                let top = gm.max(1.0);
                let sc = (aw1 - aw0 - 44.0) / top;
                let xs = aw0 + 22.0;
                let rows = [(1.0, "E0 = mc²".to_string(), C_REST), (gm, format!("E = γmc² = {}", si(gm * mev * 1e6, "eV")), C_MOVE), (kmax, format!("KE = {}", si(ke * 1e6, "eV")), C_GREEN), (rel::kinetic_classical(beta), format!("½mv² = {}", si(kc * 1e6, "eV")), C_RED)];
                for (i, (len, lab, col)) in rows.iter().enumerate() {
                    let y = ay1 - 44.0 - 50.0 * i as f64;
                    rect(&mut c, d, &gc, &format!("bar{i}"), [xs, y - 8.0, xs + (len * sc).max(2.0), y + 8.0], col, 0.85, start)?;
                    let lab = if i == 0 { format!("E0 = mc² = {}", si(mev * 1e6, "eV")) } else { lab.clone() };
                    c.chip(d, &format!("bar_lbl{i}"), &gc, &lab, xs, y + 24.0, "left", col, start)?;
                }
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
        "light_clock" => format!("Light clock `{id}`: beta {}, gamma {}, dt = {} for dt0 = {}", sig3(beta), sig3(gm), si(dt, "s"), si(dt0, "s")),
        "contraction" => format!("Contraction `{id}`: beta {}, gamma {}, L = {} for L0 = {}", sig3(beta), sig3(gm), si(l0 / gm, "m"), si(l0, "m")),
        "gamma" => format!("Gamma `{id}`: beta {}, gamma {}", sig3(beta), sig3(gm)),
        "addition" => format!("Velocity addition `{id}`: u = {}c, v = {}c, u' = {}c", sig3(uu), sig3(beta), sig3(up)),
        _ => format!("Energy `{id}`: beta {}, E = {} MeV, KE = {} MeV (Newtonian {} MeV)", sig3(beta), sig3(gm * mev), sig3(ke), sig3(kc)),
    };
    Ok(Outcome::new(summary).created(created).data(data))
}
