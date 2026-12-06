//! Physics toolset, part 9: `phys_particles`. A box of dots for the particle model of matter. The motion is a pure
//! function of the `seed`: every position is an expression of four trackers (thermal clock `s`, gas mix `m`,
//! wiggle `a`, lattice spread `sp`), so nothing is random per frame. Solid: jiggling about lattice sites. Liquid:
//! a looser lattice with bigger, sliding motion. Gas: straight flight with elastic wall reflection (a triangle
//! wave fold). The thermal clock advances at `sqrt(T / T_ref)` (T in kelvin), so the kinetic energy follows T.
//! The maths lives in `crate::physics::particles`.
use super::build::n;
use super::physics::*;
use super::physics_look::{glow_style, is_25d, put_plate, set_style};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::particles::*;
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_particles", "physics", 2, "Particle model of matter: a box of N dots (default 100) with seeded, reproducible motion. `state` = solid (jiggling about lattice sites), liquid (loosely packed, sliding) or gas (fast, elastic wall reflection); or give `temperature` (C) or a `temps` array of keyframes (e.g. [0, 25, 120]) and the state follows the temperature (solid up to 0 C, liquid below 100 C, gas from 100 C), with the speed scaling as sqrt(T in kelvin) so the kinetic energy is proportional to T. Dots are coloured blue (cold) to red (hot); a colour legend, a readout `T = 25 C` and the state label are drawn. `wall_x` moves the right wall. Returns n, state, states[], keyframes[{temperature_c, state, mean_speed, mean_ke, hold_start, hold_end}], mean_speed_by_keyframe[], sites_solid[], box.", ParticlesArgs, r#"{"id":"gas","temps":[0,25,120],"n":100,"seed":7}"#, phys_particles)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ParticlesArgs {
    /// Id prefix (default `part`); dots are `<id>_p<k>`, the box `<id>_box`, readouts `<id>_t<k>` and `<id>_state<k>`.
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `solid`, `liquid` or `gas`: one fixed state (shown at a typical temperature).
    pub state: Option<String>,
    /// One temperature in C; the state follows from it.
    pub temperature: Option<f64>,
    /// Temperature keyframes in C, evenly spread over `duration`; the state and speed change between them.
    pub temps: Option<Vec<f64>>,
    /// Number of dots (default 100, 10 to 200).
    pub n: Option<usize>,
    /// Seed of the motion (default 7); the same seed gives the same scene.
    pub seed: Option<u64>,
    /// The box `[x_min, y_min, x_max, y_max]` in metres (default: inset in the world to leave room for the legend).
    pub rect: Option<[f64; 4]>,
    /// The box size `[width, height]` in metres, centred in the default area (instead of `rect`).
    pub size: Option<[f64; 2]>,
    /// x of the right wall in metres (a piston set at a fixed place); must be inside the box. Default: the box edge.
    pub wall_x: Option<f64>,
    /// Dot radius in pixels (default 6).
    pub radius: Option<f64>,
    /// Seconds the motion lasts in the animation (default 6).
    pub duration: Option<f64>,
    /// Fade every object this tool created out over 0.45 s, ending when the motion ends (default false). The world is kept.
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline); the motion starts then.
    pub start: Option<f64>,
    /// `2.5d` (default, inherits the world's `style`): a raised dark panel under the box, a glowing box and shaded beads that keep their temperature colour. `flat` is the plain dots.
    pub style: Option<String>,
}

/// Wiggle amplitude (fraction of the liquid lattice spacing), lattice spread and gas weight of a phase.
fn params(p: Phase) -> (f64, f64, f64) {
    match p {
        Phase::Solid => (0.08, 1.0, 0.0),
        Phase::Liquid => (0.30, 1.25, 0.0),
        Phase::Gas => (0.30, 1.25, 1.0),
    }
}

fn f9(v: f64) -> String {
    let s = format!("{v:.9}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn fmt_c(t: f64) -> String {
    let r = (t * 10.0).round() / 10.0;
    n(if r == 0.0 { 0.0 } else { r })
}

struct Particle {
    site: [f64; 2], // solid lattice offset from the lattice centre (x) and from the base (y), metres
    w: [f64; 2],    // wiggle angular rates per unit of thermal clock
    ph: [f64; 2],   // wiggle phases
    x0: [f64; 2],   // gas start position
    v: [f64; 2],    // gas velocity per unit of thermal clock (m/s at the reference temperature)
}

fn phys_particles(s: &mut Session, a: ParticlesArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "part".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let np = a.n.unwrap_or(100);
    if !(10..=200).contains(&np) {
        return Err(ToolError("n must be between 10 and 200 dots".into()));
    }
    let seed = a.seed.unwrap_or(7);
    let dur = a.duration.unwrap_or(6.0);
    check_pos(dur, "duration")?;
    let rad = a.radius.unwrap_or(6.0);
    check_pos(rad, "radius")?;
    let given = [a.state.is_some(), a.temperature.is_some(), a.temps.is_some()].iter().filter(|b| **b).count();
    if given > 1 {
        return Err(ToolError("give one of `state`, `temperature` or `temps`".into()));
    }
    let temps: Vec<f64> = if let Some(t) = &a.temps {
        t.clone()
    } else if let Some(t) = a.temperature {
        vec![t]
    } else {
        let st = a.state.clone().unwrap_or_else(|| "gas".into());
        let p = Phase::parse(&st).ok_or_else(|| ToolError(format!("unknown state `{st}` (solid, liquid or gas)")))?;
        vec![p.typical_c()]
    };
    if temps.is_empty() || temps.len() > 8 {
        return Err(ToolError("temps needs 1 to 8 temperatures".into()));
    }
    if temps.iter().any(|t| !t.is_finite() || *t <= -KELVIN_0C) {
        return Err(ToolError("temperatures must be above absolute zero (-273.15 C)".into()));
    }
    // a fixed `state` is held at the phase asked for, whatever its typical temperature maps to
    let phases: Vec<Phase> = if let Some(st) = &a.state { vec![Phase::parse(st).unwrap_or(Phase::Gas)] } else { temps.iter().map(|t| phase_from_temperature(*t)).collect() };
    let kn = temps.len();
    let t_lo = temps.iter().cloned().fold(f64::MAX, f64::min).min(0.0);
    let t_hi = temps.iter().cloned().fold(f64::MIN, f64::max).max(100.0);
    let mut data = json!({});
    let mut created: Vec<String> = vec![];
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let (xw, yh) = (w.x[1] - w.x[0], w.y[1] - w.y[0]);
        let start = default_start(d, a.start);
        let t0 = start;
        let area = [w.x[0] + 0.08 * xw, w.y[0] + 0.12 * yh, w.x[1] - 0.2 * xw, w.y[1] - 0.2 * yh];
        let mut r = match (a.rect, a.size) {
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
        let e = 1e-9;
        if r[0] < w.x[0] - e || r[2] > w.x[1] + e || r[1] < w.y[0] - e || r[3] > w.y[1] + e {
            return Err(ToolError(format!("the box does not fit in the world: rect {:?} m is outside x {}..{} m, y {}..{} m", r, n(w.x[0]), n(w.x[1]), n(w.y[0]), n(w.y[1]))));
        }
        if let Some(wx) = a.wall_x {
            if !(wx.is_finite() && wx > r[0] + 0.2 * (r[2] - r[0]) && wx <= r[2] + e) {
                return Err(ToolError("wall_x must lie inside the box, at least 20% of its width from the left wall".into()));
            }
            r[2] = wx;
        }
        let (bx0, by0, bx1, by1) = (r[0], r[1], r[2], r[3]);
        let (bw, bh) = (bx1 - bx0, by1 - by0);
        let (mx, my) = ((rad + 1.0) / w.sx, (rad + 1.0) / w.sy);
        let (gx0, gx1, gy0, gy1) = (bx0 + mx, bx1 - mx, by0 + my, by1 - my);
        if gx1 <= gx0 || gy1 <= gy0 {
            return Err(ToolError("the box is too small for the dot radius".into()));
        }
        let (iw, ih) = (gx1 - gx0, gy1 - gy0);
        // ---- lattice: the liquid fills the lower 60% of the box, the solid is tighter (spacing / 1.25)
        let (cols, rows) = grid(np, iw, 0.6 * ih);
        let d_liq = 0.95 * (iw / (cols as f64 - 1.0 + 0.7)).min(0.6 * ih / (rows as f64 - 1.0 + 0.7));
        let d_sol = d_liq / 1.25;
        let pad = 0.35 * d_liq;
        let cxm = (gx0 + gx1) / 2.0;
        let mut rng = Rng::new(seed);
        let sigma = 0.2 * (bw + bh) / 2.0;
        let mut ps: Vec<Particle> = vec![];
        for k in 0..np {
            let (i, j) = (k % cols, k / cols);
            let site = [(i as f64 - (cols as f64 - 1.0) / 2.0) * d_sol, j as f64 * d_sol];
            let w1 = 8.0 + 6.0 * rng.unit();
            let w2 = 8.0 + 6.0 * rng.unit();
            let ph = [std::f64::consts::TAU * rng.unit(), std::f64::consts::TAU * rng.unit()];
            let x0 = [gx0 + iw * rng.unit(), gy0 + ih * rng.unit()];
            let v = [sigma * rng.gauss(), sigma * rng.gauss()];
            ps.push(Particle { site, w: [w1, w2], ph, x0, v });
        }
        let sites_solid: Vec<[f64; 2]> = ps.iter().map(|p| [r6(cxm + p.site[0]), r6(gy0 + pad + p.site[1])]).collect();
        let mean_v = ps.iter().map(|p| p.v[0].hypot(p.v[1])).sum::<f64>() / np as f64;
        let mean_v2 = ps.iter().map(|p| p.v[0] * p.v[0] + p.v[1] * p.v[1]).sum::<f64>() / np as f64;
        // ---- trackers and keyframe timeline
        let (tk_s, tk_m, tk_a, tk_sp) = (format!("{id}_s"), format!("{id}_m"), format!("{id}_a"), format!("{id}_sp"));
        let (a0, sp0, m0) = params(phases[0]);
        for (nm, v0) in [(&tk_s, 0.0), (&tk_m, m0), (&tk_a, a0), (&tk_sp, sp0)] {
            fresh_tracker(d, nm)?;
            ensure_tracker(d, nm, v0)?;
        }
        let seg = dur / kn as f64;
        let mut s_val = 0.0;
        let mut kfs: Vec<Value> = vec![];
        let mut ramp_starts: Vec<f64> = vec![];
        for k in 0..kn {
            let v_k = speed_factor(temps[k]);
            let ramp = if k == 0 { 0.0 } else { (0.4 * seg).min(1.2) };
            let ts = t0 + k as f64 * seg;
            let (hs, he) = (ts + ramp, ts + seg);
            ramp_starts.push(ts);
            if k > 0 {
                let v_p = speed_factor(temps[k - 1]);
                let s1 = s_val + 0.5 * (v_p + v_k) * ramp;
                tween(d, &tk_s, s_val, s1, ts, ramp)?;
                s_val = s1;
                let ((pa, ps_, pm), (na, ns, nm)) = (params(phases[(k - 1).min(phases.len() - 1)]), params(phases[k.min(phases.len() - 1)]));
                for (tk, f, t) in [(&tk_a, pa, na), (&tk_sp, ps_, ns), (&tk_m, pm, nm)] {
                    if (f - t).abs() > 1e-12 {
                        tween(d, tk, f, t, ts, ramp)?;
                    }
                }
            }
            let s1 = s_val + v_k * (he - hs);
            tween(d, &tk_s, s_val, s1, hs, he - hs)?;
            s_val = s1;
            kfs.push(json!({"temperature_c": temps[k], "state": phases[k.min(phases.len() - 1)].name(), "speed_factor": r6(v_k),
                "mean_speed": r6(v_k * mean_v), "mean_ke": r6(0.5 * v_k * v_k * mean_v2), "hold_start": r3(hs), "hold_end": r3(he), "colour": temp_colour(temps[k], t_lo, t_hi)}));
        }
        let t_end = t0 + dur;
        // ---- the box
        let look = is_25d(&w, &a.style)?;
        if look {
            put_plate(d, &format!("{id}_plate"), &wid, &w, start, &mut created)?;
        }
        let mut add = |d: &mut Doc, v: Value, at: f64, fade: bool| -> Result<()> {
            let oid = v["id"].as_str().unwrap_or_default().to_string();
            fresh_check(d, &oid)?;
            put(d, v);
            reveal(d, &oid, at, 0.8, fade);
            created.push(oid);
            Ok(())
        };
        let corners = |x0: f64, y0: f64, x1: f64, y1: f64| json!([[n(x0), n(y0)], [n(x1), n(y0)], [n(x1), n(y1)], [n(x0), n(y1)]]);
        add(d, json!({"id": format!("{id}_box"), "label": "box", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 4, "points": corners(bx0, by0, bx1, by1)}), start, false)?;
        if look {
            set_style(d, &format!("{id}_box"), glow_style(C_MUTED, 10.0, 0.5));
        }
        // ---- the dots: pure expressions of the trackers
        let (s_, m_, a_, sp_) = (tk_s.as_str(), tk_m.as_str(), tk_a.as_str(), tk_sp.as_str());
        let c0 = temp_colour(temps[0], t_lo, t_hi);
        for (k, p) in ps.iter().enumerate() {
            let site = |axis: usize| -> String {
                if axis == 0 {
                    format!("{}+({})*{sp_}", n(cxm), n(p.site[0]))
                } else {
                    format!("{}+({})*{sp_}", n(gy0 + pad), n(p.site[1]))
                }
            };
            let wig = |axis: usize| format!("{}*{a_}*sin({}*{s_}+{})", n(d_liq), f9(p.w[axis]), f9(p.ph[axis]));
            let gas = |axis: usize, lo: f64, hi: f64| {
                let l = hi - lo;
                format!("{}-abs(mod({}+({})*{s_},{})-{})", n(lo + l), f9(p.x0[axis] - lo), f9(p.v[axis]), f9(2.0 * l), f9(l))
            };
            let ex = format!("(1-{m_})*({}+{})+{m_}*({})", site(0), wig(0), gas(0, gx0, gx1));
            let ey = format!("(1-{m_})*({}+{})+{m_}*({})", site(1), wig(1), gas(1, gy0, gy1));
            let pid = format!("{id}_p{k}");
            add(d, json!({"id": pid, "label": "particle", "type": "point", "on": wid, "x": ex, "y": ey, "radius": rad, "color": c0}), start, true)?;
            if look {
                // relative stops: the bead stays shaded when its colour follows the temperature
                set_style(d, &pid, json!({"gradient": {"kind": "radial", "stops": ["lighter:0.6", "darker:0.4"]}, "shadow": {"dx": 1, "dy": 2, "blur": 4, "color": "#000000", "opacity": 0.5}}));
            }
            for kk in 1..kn {
                let (ca, cb) = (temp_colour(temps[kk - 1], t_lo, t_hi), temp_colour(temps[kk], t_lo, t_hi));
                if ca != cb {
                    let ramp = (0.4 * seg).min(1.2);
                    d.timeline_mut().push(json!({"id": format!("rc_{pid}_{kk}"), "action": "recolor", "target": pid, "from": ca, "to": cb, "start": r3(ramp_starts[kk]), "duration": r3(ramp), "ease": "linear"}));
                }
            }
        }
        // ---- readouts: T and the state label, swapped at each keyframe
        let px = |p: f64| p / w.sy;
        let top = by1 + px(34.0);
        for k in 0..kn {
            let col = temp_colour(temps[k], t_lo, t_hi);
            let ph = phases[k.min(phases.len() - 1)];
            let tid = format!("{id}_t{k}");
            let sid = format!("{id}_state{k}");
            let tv = text_obj(&tid, &wid, &format!("T = {} C", fmt_c(temps[k])), [n(bx0), n(top)], 26.0, &col, "left");
            let sv = text_obj(&sid, &wid, &format!("state: {}", ph.name()), [n(bx1), n(top)], 26.0, C_TEXT, "right");
            let at = if k == 0 { start } else { ramp_starts[k] + 0.3 };
            add(d, tv, at, true)?;
            add(d, sv, at, true)?;
            if k + 1 < kn {
                fade_out(d, &tid, ramp_starts[k + 1], 0.3);
                fade_out(d, &sid, ramp_starts[k + 1], 0.3);
            }
        }
        // ---- legend: a cold-to-hot colour bar right of the box
        let (lgx, seg_n) = (bx1 + 0.04 * xw, 8usize);
        for j in 0..seg_n {
            let (ya, yb) = (by0 + bh * j as f64 / seg_n as f64, by0 + bh * (j + 1) as f64 / seg_n as f64);
            let tj = t_lo + (t_hi - t_lo) * (j as f64 + 0.5) / seg_n as f64;
            let v = seg_obj(&format!("{id}_bar{j}"), &wid, [n(lgx), n(ya)], [n(lgx), n(yb)], &temp_colour(tj, t_lo, t_hi), 16.0, false);
            add(d, v, start, false)?;
        }
        let lg = |name: &str, txt: String, y: f64| text_obj(&format!("{id}_{name}"), &wid, &txt, [n(lgx + 0.015 * xw), n(y)], 22.0, C_TEXT, "left");
        add(d, lg("lo", format!("{} C", fmt_c(t_lo)), by0), start, false)?;
        add(d, lg("hi", format!("{} C", fmt_c(t_hi)), by1), start, false)?;
        data = json!({"id": id, "n": np, "seed": seed, "state": phases[0].name(), "states": phases.iter().map(|p| p.name()).collect::<Vec<_>>(),
            "temperatures_c": temps, "keyframes": kfs, "mean_speed_by_keyframe": kfs_field(&kfs, "mean_speed"), "mean_ke_by_keyframe": kfs_field(&kfs, "mean_ke"),
            "box": [r6(bx0), r6(by0), r6(bx1), r6(by1)], "wall_x": r6(bx1), "gas_box": [r6(gx0), r6(gy0), r6(gx1), r6(gy1)],
            "sites_solid": sites_solid, "lattice_spacing_solid": r6(d_sol), "lattice_spacing_liquid": r6(d_liq),
            "trackers": [tk_s, tk_m, tk_a, tk_sp], "start": start, "motion_starts": r3(t0), "motion_end": r3(t_end), "end": r3(t_end)});
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, t_end);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    let summary = format!("particles `{id}`: {np} dots, {} at {} C", phases[0].name(), fmt_c(temps[0]));
    Ok(Outcome::new(summary).created(created).data(data))
}

fn kfs_field(kfs: &[Value], key: &str) -> Vec<Value> {
    kfs.iter().map(|k| k[key].clone()).collect()
}

fn fresh_tracker(d: &Doc, name: &str) -> Result<()> {
    if d.scene.get("trackers").and_then(Value::as_object).is_some_and(|m| m.contains_key(name)) {
        return Err(ToolError(format!("tracker `{name}` already exists (use another id)")));
    }
    Ok(())
}
