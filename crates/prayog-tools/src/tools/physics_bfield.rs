//! Physics toolset, part 11: `phys_bfield`. A charged particle in a uniform magnetic field (out of or into the
//! screen), optionally with a uniform E field (E x B drift) or a velocity component along B (a helix drawn
//! side-on). The path is integrated with the Phase 1 solver (`crate::physics::magnetic::simulate`, force
//! `F = q (E + v x B)`) and drawn as a trail; the moving particle and its arrows use the closed form of the
//! same equations driven by the tracker `<id>_u` (0 to 1). The maths lives in `crate::physics::magnetic`.
use super::build::n;
use super::physics::*;
use super::physics_field::sci;
use super::physics_look::{glow_style, is_25d, lit_point, put_plate, set_style};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::magnetic::*;
use crate::registry::ToolDef;
use crate::session::Session;
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_bfield", "physics", 2, "A charged particle in a uniform magnetic field: F = q v x B bends it into a circle of radius r = m v / (q B) and period T = 2 pi m / (q B). SI inputs (defaults: a proton, q = 1.602e-19 C, m = 1.673e-27 kg, v0 = 1e6 m/s, B = 0.1 T), `b_dir` `out` (dots) or `in` (crosses), `scale` world units per metre (default: auto-fit). Optional uniform `e_field` [Ex, Ey] V/m (E x B drift, cycloid) or `v_par` m/s along B (helix drawn side-on: B points right/left, the path is a sinusoid in projection, pitch = v_par T). Force and velocity arrows rotate with the particle, a growing trail, field-symbol grid, readouts r, T, pitch, drift (units m, s, m/s). Integrated with the shared RK4 solver. Returns r_m, period_s, measured values, pitch_m, drift, start/end.", BfieldArgs, r#"{"id":"cyc","b":0.1,"v0":1000000,"b_dir":"out","periods":2}"#, phys_bfield)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BfieldArgs {
    /// Id prefix (default `bf`); particle `<id>_p`, trail `<id>_trail`, arrows `<id>_v`, `<id>_f`, symbols `<id>_s<k>`, readouts `<id>_r`, `<id>_t`, tracker `<id>_u`.
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// Charge in C, signed (default a proton, 1.602176634e-19).
    pub q: Option<f64>,
    /// Mass in kg (default a proton, 1.67262192e-27).
    pub m: Option<f64>,
    /// Speed in m/s in the screen plane (default 1e6).
    pub v0: Option<f64>,
    /// Field strength B in T (default 0.1).
    pub b: Option<f64>,
    /// `out` of the screen (dots, default) or `in` (crosses). With `v_par`: B points right (`out`) or left (`in`).
    pub b_dir: Option<String>,
    /// Direction of the starting velocity in degrees from +x (default 90, up). Ignored with `v_par`.
    pub angle: Option<f64>,
    /// Uniform electric field [Ex, Ey] in V/m (screen plane): E x B drift.
    pub e_field: Option<[f64; 2]>,
    /// Velocity component along B in m/s (helix, drawn side-on); positive along B.
    pub v_par: Option<f64>,
    /// Starting position [x, y] in world units (default: the path is centred in the world).
    pub pos: Option<[f64; 2]>,
    /// World units per metre (default: auto-fit the path to the world).
    pub scale: Option<f64>,
    /// Revolutions simulated and drawn (default 2, 0.25 to 12).
    pub periods: Option<f64>,
    /// Show the force arrow F = q v x B (default true).
    pub show_force: Option<bool>,
    /// Show the velocity arrow (default true).
    pub show_velocity: Option<bool>,
    /// Draw the dots / crosses (or B arrows) field symbols (default true).
    pub field_symbols: Option<bool>,
    /// Draw the growing trail (default true).
    pub trail: Option<bool>,
    /// Draw the readouts r, T, pitch, drift (default true).
    pub readouts: Option<bool>,
    /// Symbol grid columns (default 9, 3 to 16).
    pub grid: Option<usize>,
    /// Size `[width, height]` in world units of the symbol region, centred in the world (default: the world minus a margin).
    pub size: Option<[f64; 2]>,
    /// Seconds the motion lasts (default 6).
    pub duration: Option<f64>,
    /// Fade every object this tool created out over 0.45 s, ending when the motion ends (default false). The world is kept.
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline); the motion starts 0.8 s later.
    pub start: Option<f64>,
    /// `2.5d` (default, inherits the world's `style`): a raised dark panel under the field, a lit glowing particle and a glowing trail. `flat` is the plain dots and lines.
    pub style: Option<String>,
}

fn pt(p: [f64; 2]) -> Value {
    json!([n(p[0]), n(p[1])])
}

fn phys_bfield(s: &mut Session, a: BfieldArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "bf".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let (q, m, v0, b) = (a.q.unwrap_or(PROTON_Q), a.m.unwrap_or(PROTON_M), a.v0.unwrap_or(1.0e6), a.b.unwrap_or(0.1));
    if !(q.is_finite() && q != 0.0) {
        return Err(ToolError("q must be a non-zero number (coulombs)".into()));
    }
    check_pos(m, "m")?;
    check_pos(v0, "v0")?;
    check_pos(b, "b")?;
    let out = match a.b_dir.as_deref().unwrap_or("out") {
        "out" => true,
        "in" => false,
        o => return Err(ToolError(format!("b_dir must be `out` or `in`, not `{o}`"))),
    };
    let dur = a.duration.unwrap_or(6.0);
    check_pos(dur, "duration")?;
    let periods = a.periods.unwrap_or(2.0);
    if !(0.25..=12.0).contains(&periods) {
        return Err(ToolError("periods must be between 0.25 and 12".into()));
    }
    let v_par = a.v_par.unwrap_or(0.0);
    let helix = v_par != 0.0;
    if !v_par.is_finite() {
        return Err(ToolError("v_par must be a finite number (m/s)".into()));
    }
    if helix && a.e_field.is_some() {
        return Err(ToolError("give `v_par` (helix) or `e_field` (drift), not both".into()));
    }
    let e = a.e_field.unwrap_or([0.0, 0.0]);
    let cols = a.grid.unwrap_or(9);
    if !(3..=16).contains(&cols) {
        return Err(ToolError("grid is 3 to 16 columns".into()));
    }
    let sgn_n = if out { 1.0 } else { -1.0 }; // sign of B along the sim's third axis (z, or x side-on)
    let bz = sgn_n * b;
    let ang = if helix { 0.0 } else { a.angle.unwrap_or(90.0) }; // helix: the in-plane speed starts along +y (sim x)
    let par = Params { q, m, v0, angle_deg: ang, bz, e, v_par };
    let t_period = period(q, m, b);
    let r_theory = radius(q, m, v0, b);
    let sim_time = periods * t_period;
    let steps = ((periods * 600.0).ceil() as usize).max(150);
    let sim = simulate(&par, sim_time, steps).map_err(ToolError)?;
    // sim coordinates -> screen (metres, relative to the start)
    let to_screen = |i: usize| -> [f64; 2] {
        if helix {
            [sgn_n * v_par * sim.t[i], sim.x[i]]
        } else {
            [sim.x[i], sim.y[i]]
        }
    };
    let pathm: Vec<[f64; 2]> = (0..sim.t.len()).map(to_screen).collect();
    let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
    for p in &pathm {
        for k in 0..2 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    let (bw, bh) = (hi[0] - lo[0], hi[1] - lo[1]);
    let w_drift = drift(e, bz);
    let measured_r = if e == [0.0, 0.0] && !helix && periods >= 1.0 { Some(measure_radius(&sim)) } else { None };
    let measured_t = if e == [0.0, 0.0] && periods >= 2.0 && !helix { measure_period(&sim) } else { None };
    let mut created: Vec<String> = vec![];
    let mut data = json!({});
    let mut t_end = 0.0;
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let start = default_start(d, a.start);
        let t0 = start + 0.8;
        t_end = t0 + dur + 0.5;
        let (xw, yh) = (w.x[1] - w.x[0], w.y[1] - w.y[0]);
        let px = 1.0 / w.sx;
        let look = is_25d(&w, &a.style)?;
        // in the 2.5D look the readouts keep the top of the panel: the auto-fitted path sits lower and a little smaller
        let (fit_y, drop_y) = if look && a.readouts.unwrap_or(true) { (0.64, 0.095 * yh) } else { (0.7, 0.0) };
        let sc = match a.scale {
            Some(sc) => {
                check_pos(sc, "scale")?;
                sc
            }
            None => (0.7 * xw / bw.max(1e-30)).min(fit_y * yh / bh.max(1e-30)),
        };
        let o0 = match a.pos {
            Some(p) => [p[0] - sc * pathm[0][0], p[1] - sc * pathm[0][1]], // world position of the metres origin
            None => [(w.x[0] + w.x[1]) / 2.0 - sc * (lo[0] + hi[0]) / 2.0, (w.y[0] + w.y[1]) / 2.0 - drop_y - sc * (lo[1] + hi[1]) / 2.0],
        };
        let (wlo, whi) = ([o0[0] + sc * lo[0], o0[1] + sc * lo[1]], [o0[0] + sc * hi[0], o0[1] + sc * hi[1]]);
        let m_ = 0.02 * xw.min(yh);
        if wlo[0] < w.x[0] + m_ || wlo[1] < w.y[0] + m_ || whi[0] > w.x[1] - m_ || whi[1] > w.y[1] - m_ {
            return Err(ToolError(format!("the path ({} by {} m) does not fit in the world at scale {} units per metre: leave `scale` and `pos` out to auto-fit, or lower `periods` or the drift", sci(bw), sci(bh), sci(sc))));
        }
        let (reg_w, reg_h) = a.size.map_or((0.94 * xw, 0.94 * yh), |sz| (sz[0], sz[1]));
        check_pos(reg_w, "size width")?;
        check_pos(reg_h, "size height")?;
        let (cx, cy) = ((w.x[0] + w.x[1]) / 2.0, (w.y[0] + w.y[1]) / 2.0);
        let reg = [cx - reg_w / 2.0, cy - reg_h / 2.0, cx + reg_w / 2.0, cy + reg_h / 2.0];
        let tk = format!("{id}_u");
        fresh_tracker_check(d, &tk)?;
        let mut extra: Vec<String> = vec![];
        if look {
            put_plate(d, &format!("{id}_plate"), &wid, &w, start, &mut created)?;
        }
        let mut add = |d: &mut crate::session::Doc, v: Value, fade: bool| -> Result<()> {
            let oid = v["id"].as_str().unwrap_or_default().to_string();
            fresh_check(d, &oid)?;
            put(d, v);
            reveal(d, &oid, start, 0.8, fade);
            created.push(oid);
            Ok(())
        };
        // ---- field symbols
        let dim = "#5b6573";
        if a.field_symbols.unwrap_or(true) {
            if helix {
                for (k, f) in [0.2, 0.5, 0.8].iter().enumerate() {
                    let y = reg[1] + f * reg_h;
                    let (x0, x1) = (reg[0] + 0.04 * reg_w, reg[2] - 0.04 * reg_w);
                    let (from, to) = if out { (x0, x1) } else { (x1, x0) };
                    let mut ob = seg_obj(&format!("{id}_s{k}"), &wid, [n(from), n(y)], [n(to), n(y)], dim, 2.0, true);
                    ob["label"] = json!("B field");
                    add(d, ob, false)?;
                }
            } else {
                let rows = ((cols as f64 * reg_h / reg_w).round() as usize).clamp(2, 12);
                let (dx, dy) = (reg_w / cols as f64, reg_h / rows as f64);
                let hs = 7.0 * px;
                for j in 0..rows {
                    for i in 0..cols {
                        let (x, y) = (reg[0] + (i as f64 + 0.5) * dx, reg[1] + (j as f64 + 0.5) * dy);
                        let k = j * cols + i;
                        let ob = if out {
                            json!({"id": format!("{id}_s{k}"), "label": "B out of screen", "type": "point", "on": wid, "x": n(x), "y": n(y), "radius": 3, "color": dim})
                        } else {
                            json!({"id": format!("{id}_s{k}"), "label": "B into screen", "type": "polyline", "on": wid, "closed": false, "color": dim, "width": 2,
                                "points": [pt([x - hs, y - hs]), pt([x + hs, y + hs]), pt([x, y]), pt([x - hs, y + hs]), pt([x + hs, y - hs])]})
                        };
                        add(d, ob, !out)?;
                    }
                }
            }
        }
        // ---- trail from the solver
        if a.trail.unwrap_or(true) {
            let k = pathm.len().div_ceil(160).max(1);
            let mut pts: Vec<[f64; 2]> = pathm.iter().step_by(k).map(|p| [o0[0] + sc * p[0], o0[1] + sc * p[1]]).collect();
            let last = pathm[pathm.len() - 1];
            pts.push([o0[0] + sc * last[0], o0[1] + sc * last[1]]);
            let tid = format!("{id}_trail");
            fresh_check(d, &tid)?;
            put(d, json!({"id": tid, "label": "trail", "type": "polyline", "on": wid, "closed": false, "color": C_MUTED, "width": 3, "points": pts.iter().map(|p| pt(*p)).collect::<Vec<_>>()}));
            if look {
                set_style(d, &tid, glow_style(C_MUTED, 10.0, 0.9));
            }
            let aid = action_id(d, &format!("create_{tid}"));
            d.timeline_mut().push(json!({"id": aid, "action": "create", "target": tid, "start": r3(t0), "duration": r3(dur), "ease": "linear"}));
            extra.push(tid);
        }
        // ---- closed form of the motion, driven by the tracker u in [0, 1]
        ensure_tracker(d, &tk, 0.0)?;
        tween(d, &tk, 0.0, 1.0, t0, dur)?;
        let omega = q * bz / m;
        let phi = omega * sim_time; // signed total rotation angle
        let (s0, c0) = ang.to_radians().sin_cos();
        let (v0x, v0y) = (v0 * c0, v0 * s0);
        let (ux0, uy0) = (v0x - w_drift[0], v0y - w_drift[1]);
        let u = format!("({tk})");
        let (cu, su) = (format!("cos({}*{u})", n(phi)), format!("sin({}*{u})", n(phi)));
        // metres in the sim frame, as expressions (world units after scaling by sc)
        let x_sim = format!("({})*{u}+({})*{su}-({})*{cu}+({})", n(sc * w_drift[0] * sim_time), n(sc * ux0 / omega), n(sc * uy0 / omega), n(sc * uy0 / omega));
        let y_sim = format!("({})*{u}+({})*{cu}-({})+({})*{su}", n(sc * w_drift[1] * sim_time), n(sc * ux0 / omega), n(sc * ux0 / omega), n(sc * uy0 / omega));
        let vref = v0.hypot(v_par);
        // sim velocity / vref as expressions
        let vx_sim = format!("(({})+({})*{cu}+({})*{su})", n(w_drift[0] / vref), n(ux0 / vref), n(uy0 / vref));
        let vy_sim = format!("(({})-({})*{su}+({})*{cu})", n(w_drift[1] / vref), n(ux0 / vref), n(uy0 / vref));
        let (pxe, pye) = if helix { (format!("({})+({})*{u}", n(o0[0]), n(sc * sgn_n * v_par * sim_time)), format!("({})+{x_sim}", n(o0[1]))) } else { (format!("({})+{x_sim}", n(o0[0])), format!("({})+{y_sim}", n(o0[1]))) };
        // screen velocity / vref
        let (vsx, vsy) = if helix { (n(sgn_n * v_par / vref), vx_sim.clone()) } else { (vx_sim.clone(), vy_sim.clone()) };
        // magnetic force direction q (v x B): sim (q bz vy, -q bz vx); side-on only the screen-vertical sim-x part shows
        let fk = (q * bz).signum();
        let (fsx, fsy) = if helix { ("0".to_string(), format!("({})*{vy_sim}", n(fk))) } else { (format!("({})*{vy_sim}", n(fk)), format!("({})*{vx_sim}", n(-fk))) };
        let (lv, lf) = (0.11 * xw.min(yh), 0.08 * xw.min(yh));
        let col = if q > 0.0 { "#ff6b6b" } else { "#58c4dd" };
        add(d, json!({"id": format!("{id}_p"), "label": if q > 0.0 { "positive particle" } else { "negative particle" }, "type": "point", "on": wid, "x": pxe, "y": pye, "radius": if look { 11 } else { 9 }, "color": col}), true)?;
        if look {
            lit_point(d, &format!("{id}_p"), col);
        }
        let arrow = |nm: &str, label: &str, dx: &str, dy: &str, len: f64, colr: &str| {
            let mut ob = seg_obj(&format!("{id}_{nm}"), &wid, [pxe.clone(), pye.clone()], [format!("{pxe}+({})*({dx})", n(len)), format!("{pye}+({})*({dy})", n(len))], colr, 4.0, true);
            ob["label"] = json!(label);
            ob
        };
        if a.show_velocity.unwrap_or(true) {
            add(d, arrow("v", "velocity", &vsx, &vsy, lv, C_VEL), false)?;
        }
        if a.show_force.unwrap_or(true) {
            add(d, arrow("f", "magnetic force", &fsx, &fsy, lf, C_FORCE), false)?;
        }
        // ---- readouts
        let (xl, mut yl) = (w.x[0] + 12.0 * px, w.y[1] - 24.0 * px);
        let dir_txt = if helix { if out { "B to the right" } else { "B to the left" } } else if out { "B out of the screen" } else { "B into the screen" };
        let r_eff = m * (ux0.hypot(uy0)) / (q.abs() * b);
        if a.readouts.unwrap_or(true) {
            let mut lines: Vec<(String, String, &str)> = vec![
                ("hdr".into(), format!("B = {} T ({dir_txt}), v = {} m/s", sci(b), sci(v0)), C_MUTED),
                ("r".into(), format!("r = m v / (q B) = {} m", sci(r_eff)), C_VEL),
                ("t".into(), format!("T = 2 pi m / (q B) = {} s", sci(t_period)), C_FORCE),
            ];
            if helix {
                lines.push(("pitch".into(), format!("pitch = v_par T = {} m", sci(v_par.abs() * t_period)), C_BODY));
            }
            if e != [0.0, 0.0] {
                lines.push(("drift".into(), format!("drift E/B = {} m/s", sci(w_drift[0].hypot(w_drift[1]))), C_BODY));
            }
            for (nm, text, colr) in lines {
                add(d, text_obj(&format!("{id}_{nm}"), &wid, &text, [n(xl), n(yl)], 22.0, colr, "left"), true)?;
                yl -= 30.0 * px;
            }
        }
        created.extend(extra);
        data = json!({"id": id, "q_c": q, "m_kg": m, "v0_m_s": v0, "b_t": b, "b_dir": if out { "out" } else { "in" }, "helix": helix,
            "r_m": r_theory, "r_gyro_m": r_eff, "period_s": t_period, "r_measured_m": measured_r, "period_measured_s": measured_t,
            "pitch_m": if helix { json!(v_par.abs() * t_period) } else { Value::Null }, "drift_m_s": w_drift, "sim_time_s": sim_time, "steps": steps,
            "scale_units_per_m": sc, "origin": o0, "tracker": tk, "start": start, "motion_starts": r3(t0), "motion_end": r3(t0 + dur), "end": r3(t_end)});
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, t_end);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    let summary = format!("bfield `{id}`: r = {} m, T = {} s", sci(r_theory), sci(t_period));
    Ok(Outcome::new(summary).created(created).data(data))
}

fn fresh_tracker_check(d: &crate::session::Doc, name: &str) -> Result<()> {
    if d.scene.get("trackers").and_then(Value::as_object).is_some_and(|m| m.contains_key(name)) {
        return Err(ToolError(format!("tracker `{name}` already exists (use another id)")));
    }
    Ok(())
}
