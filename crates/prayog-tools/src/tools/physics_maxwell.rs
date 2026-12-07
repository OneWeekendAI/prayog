//! Physics toolset: `phys_maxwell`. The Maxwell-Boltzmann speed distribution built on the `phys_particles` engine: a box of
//! gas dots (seeded, elastic walls, the same triangle-wave fold) coloured by their speed, beside the curve f(v) with the
//! most probable, mean and rms speeds marked. Velocities are sampled from the Maxwell-Boltzmann distribution itself
//! (three Gaussian components of variance kT/m), so the dots' own speeds follow the curve. The maths lives in `crate::physics::maxwell`.
use super::build::n;
use super::physics::*;
use super::physics_look::{glow_style, is_25d, lit_point, put_curve_fx, put_plate, set_style};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::maxwell::*;
use crate::physics::particles::{temp_colour, Rng};
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_maxwell", "physics", 2, "Maxwell-Boltzmann speed distribution of an ideal gas: a box of N dots (default 120, 10 to 200) moving with seeded, reproducible motion and elastic walls (like phys_particles), each coloured blue (slow) to red (fast) by its own speed, beside the curve f(v) with vertical markers at the most probable speed v_p = sqrt(2kT/m), the mean speed sqrt(8kT/(pi m)) and the rms speed v_rms = sqrt(3kT/m). Inputs: `temperature_k` (K, default 300), `mass` (particle mass in u, numerically the molar mass in g/mol, default 28.0134 for N2), `n`. Readouts give T, m, N and the three speeds in m/s. Options: `seed`, `duration` (seconds the motion lasts, default 8), `fade_out`, `start`, `id`, `world`. Returns v_rms, v_p, v_mean (m/s), the same three measured on the N sampled dots, the curve peak, n, seed and the end time.", MaxwellArgs, r#"{"id":"mb","temperature_k":300,"mass":28.0134,"n":120}"#, phys_maxwell)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MaxwellArgs {
    /// Id prefix (default `mb`); dots are `<id>_p<k>`, the box `<id>_box`, the curve `<id>_curve`.
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// Temperature in kelvin (default 300).
    pub temperature_k: Option<f64>,
    /// Particle mass in atomic mass units u, equal to the molar mass in g/mol (default 28.0134, N2).
    pub mass: Option<f64>,
    /// Number of dots (default 120, 10 to 200).
    pub n: Option<usize>,
    /// Seed of the motion and of the sampled speeds (default 7).
    pub seed: Option<u64>,
    /// Seconds the motion lasts (default 8).
    pub duration: Option<f64>,
    /// Fade every object this tool created out over 0.45 s, ending when the motion ends (default false). The world is kept.
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline).
    pub start: Option<f64>,
    /// Size of the box-and-curve picture: a scale 0.3 to 2.5 of the default area or `[width, height]` in world units (centred; default unchanged).
    pub size: Option<crate::tools::physics::SizeArg>,
    /// `2.5d` (default, inherits the world's `style`): a raised dark panel under the box and the curve, lit speed-coloured dots, a glowing box and a glowing curve with a soft shadow. `flat` is the plain dots and lines.
    pub style: Option<String>,
}

fn f9(v: f64) -> String {
    let s = format!("{v:.9}");
    let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    if s.is_empty() || s == "-0" {
        "0".into()
    } else {
        s
    }
}

fn phys_maxwell(s: &mut Session, a: MaxwellArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "mb".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let t = a.temperature_k.unwrap_or(300.0);
    check_pos(t, "temperature_k")?;
    let m = a.mass.unwrap_or(28.0134);
    check_pos(m, "mass")?;
    let np = a.n.unwrap_or(120);
    if !(10..=200).contains(&np) {
        return Err(ToolError("n must be between 10 and 200 dots".into()));
    }
    let seed = a.seed.unwrap_or(7);
    let dur = a.duration.unwrap_or(8.0);
    check_pos(dur, "duration")?;
    let (vrms, vp, vmean) = (v_rms(t, m), v_p(t, m), v_mean(t, m));
    let sigma = (K_B * t / (m * U_KG)).sqrt();
    let mut rng = Rng::new(seed);
    let mut data = json!({});
    let mut created: Vec<String> = vec![];
    let tk = format!("{id}_s");
    s.edit(|d| {
        clear_size_notes();
        let w = get_world(d, &wid)?;
        if d.scene.get("trackers").and_then(Value::as_object).is_some_and(|mm| mm.contains_key(&tk)) {
            return Err(ToolError(format!("tracker `{tk}` already exists (use another id)")));
        }
        let start = default_start(d, a.start);
        let (xw, yh) = (w.x[1] - w.x[0], w.y[1] - w.y[0]);
        let (mut bx0, mut by0, mut bx1, mut by1) = (w.x[0] + 0.05 * xw, w.y[0] + 0.2 * yh, w.x[0] + 0.5 * xw, w.y[1] - 0.2 * yh);
        let (mut cx0, mut cx1) = (w.x[0] + 0.58 * xw, w.x[1] - 0.05 * xw);
        if a.size.is_some() {
            let base = [w.x[0] + 0.05 * xw, by0, w.x[1] - 0.05 * xw, by1];
            let ar = size_area(base, [w.x[0], w.y[0], w.x[1], w.y[1]], a.size)?;
            let aw = ar[2] - ar[0];
            (bx0, by0, bx1, by1) = (ar[0], ar[1], ar[0] + aw * 0.45 / 0.9, ar[3]);
            (cx0, cx1) = (ar[0] + aw * 0.53 / 0.9, ar[2]);
        }
        let rad = 6.0;
        let (mx, my) = ((rad + 1.0) / w.sx, (rad + 1.0) / w.sy);
        let (gx0, gx1, gy0, gy1) = (bx0 + mx, bx1 - mx, by0 + my, by1 - my);
        if gx1 <= gx0 || gy1 <= gy0 {
            return Err(ToolError("the world is too small for the box".into()));
        }
        let (iw, ih) = (gx1 - gx0, gy1 - gy0);
        // dots: 3-D velocity from the distribution, the box shows x and y; colour by the 3-D speed
        let vmax_col = 2.5 * vp;
        let kscale = iw / (2.0 * vp); // v_p crosses the box width in two seconds of the motion clock
        struct P {
            x0: [f64; 2],
            v: [f64; 2],
            speed: f64,
        }
        let ps: Vec<P> = (0..np)
            .map(|_| {
                let x0 = [gx0 + iw * rng.unit(), gy0 + ih * rng.unit()];
                let vv = [sigma * rng.gauss(), sigma * rng.gauss(), sigma * rng.gauss()];
                P { x0, v: [vv[0] * kscale, vv[1] * kscale], speed: (vv[0] * vv[0] + vv[1] * vv[1] + vv[2] * vv[2]).sqrt() }
            })
            .collect();
        let sample_mean = ps.iter().map(|p| p.speed).sum::<f64>() / np as f64;
        let sample_rms = (ps.iter().map(|p| p.speed * p.speed).sum::<f64>() / np as f64).sqrt();
        ensure_tracker(d, &tk, 0.0)?;
        tween(d, &tk, 0.0, dur, start, dur)?;
        let look = is_25d(&w, &a.style)?;
        if look {
            put_plate(d, &format!("plate_{id}"), &wid, &w, start, &mut created)?;
        }
        let mut add = |d: &mut Doc, v: Value, at: f64, fade: bool| -> Result<()> {
            let oid = v["id"].as_str().unwrap_or_default().to_string();
            fresh_check(d, &oid)?;
            put(d, v);
            reveal(d, &oid, at, 0.8, fade);
            created.push(oid);
            Ok(())
        };
        let corners = json!([[n(bx0), n(by0)], [n(bx1), n(by0)], [n(bx1), n(by1)], [n(bx0), n(by1)]]);
        add(d, json!({"id": format!("{id}_box"), "label": "box", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 4, "points": corners}), start, false)?;
        if look {
            set_style(d, &format!("{id}_box"), glow_style(C_MUTED, 10.0, 0.5));
        }
        let fold_e = |x0: f64, v: f64, lo: f64, hi: f64| {
            let l = hi - lo;
            format!("{}-abs(mod({}+({})*{tk},{})-{})", n(hi), f9(x0 - lo), f9(v), f9(2.0 * l), f9(l))
        };
        for (k, p) in ps.iter().enumerate() {
            let col = temp_colour(p.speed, 0.0, vmax_col);
            add(d, json!({"id": format!("{id}_p{k}"), "label": "particle", "type": "point", "on": wid, "x": fold_e(p.x0[0], p.v[0], gx0, gx1), "y": fold_e(p.x0[1], p.v[1], gy0, gy1), "radius": rad, "color": col}), start, true)?;
            if look {
                lit_point(d, &format!("{id}_p{k}"), &col);
            }
        }
        // colour legend under the box
        let py = |p: f64| p / w.sy;
        let seg_n = 8usize;
        let ly = by0 - py(22.0);
        for j in 0..seg_n {
            let (xa, xb) = (bx0 + (bx1 - bx0) * j as f64 / seg_n as f64, bx0 + (bx1 - bx0) * (j + 1) as f64 / seg_n as f64);
            let c = temp_colour(vmax_col * (j as f64 + 0.5) / seg_n as f64, 0.0, vmax_col);
            add(d, seg_obj(&format!("{id}_bar{j}"), &wid, [n(xa), n(ly)], [n(xb), n(ly)], &c, 14.0, false), start, false)?;
        }
        add(d, text_obj(&format!("{id}_slow"), &wid, "slow", [n(bx0), n(ly - py(30.0))], 20.0, C_TEXT, "left"), start, false)?;
        add(d, text_obj(&format!("{id}_fast"), &wid, &format!("fast ({} m/s)", n(vmax_col.round())), [n(bx1), n(ly - py(30.0))], 20.0, C_TEXT, "right"), start, false)?;
        // the curve f(v) in its own axes
        let vmax = 3.0 * vp;
        let fmax = pdf(vp, t, m);
        let (cy0, cy1) = (by0, by1);
        let rect = [w.rect[0] + (cx0 - w.x[0]) * w.sx, w.rect[1] + (w.y[1] - cy1) * w.sy, (cx1 - cx0) * w.sx, (cy1 - cy0) * w.sy];
        let gid = format!("{id}_axes");
        let ymax = 2.2;
        add(d, json!({"id": gid, "label": "speed distribution axes", "type": "axes", "x_range": [0, r6(vmax), nice_step(vmax / 3.0)], "y_range": [0, ymax, 0.5],
            "rect": rect, "show": true, "tick_format": "decimal", "tick_label_size": 20, "show_y_axis": false}), start, false)?;
        // f(v) / f(v_p) = (v / v_p)^2 exp(1 - (v / v_p)^2): the curve is drawn relative to its peak (the y axis is hidden)
        let ex = format!("(x/{vpn})^2*exp(1-(x/{vpn})^2)", vpn = f9(vp));
        let curve = json!({"id": format!("{id}_curve"), "label": "f(v)", "type": "graph", "on": gid, "expr": ex, "x_range": [0, r6(vmax)], "color": C_VEL, "width": 4});
        let mut fx: Vec<String> = vec![];
        if look {
            let gw = World { id: gid.clone(), x: [0.0, vmax], y: [0.0, ymax], rect, sx: rect[2] / vmax, sy: rect[3] / ymax, style25: true };
            put_curve_fx(d, &curve, &gw, 6.0, start, &mut fx)?;
        }
        add(d, curve, start, true)?;
        let marks = [("vp", vp, C_ACC, "v_p", "most probable"), ("mean", vmean, C_BODY, "mean", "mean"), ("rms", vrms, C_FORCE, "v_rms", "rms")];
        let gpx = |p: f64| p / w.sy;
        let mut row = 0.0;
        for (key, v, col, lab, _) in marks {
            let mut sg = seg_obj(&format!("{id}_m_{key}"), &gid, [n(v), "0".into()], [n(v), n(pdf(v, t, m) / fmax)], col, 2.5, false);
            sg["dash"] = json!([6, 5]);
            add(d, sg, start, true)?;
            let txt = format!("{lab} = {} m/s", n(v.round()));
            add(d, text_obj(&format!("{id}_t_{key}"), &wid, &txt, [n(cx1 - 8.0 / w.sx), n(cy1 - gpx(24.0) - row)], 22.0, col, "right"), start, false)?;
            row += gpx(30.0);
        }
        // headline
        let top = w.y[1] - py(26.0);
        let mut ttl = text_obj(&format!("{id}_title"), &wid, "Maxwell-Boltzmann speed distribution", [n(w.x[0] + 10.0 / w.sx), n(top)], 26.0, C_TEXT, "left");
        ttl["role"] = json!("title");
        add(d, ttl, start, false)?;
        let mut info = text_obj(&format!("{id}_info"), &wid, &format!("T = {} K,  m = {} u,  N = {np}", n(t), n(m)), [n(w.x[0] + 10.0 / w.sx), n(top - py(36.0))], 22.0, C_MUTED, "left");
        info["role"] = json!("caption");
        add(d, info, start, false)?;
        add(d, text_obj(&format!("{id}_xlbl"), &wid, "speed v (m/s)", [n(cx1), n(cy0 - py(62.0))], 20.0, C_MUTED, "right"), start, false)?;
        created.extend(fx);
        let t_end = start + dur;
        data = json!({"id": id, "n": np, "seed": seed, "temperature_k": t, "mass_u": m,
            "v_rms": r6(vrms), "v_p": r6(vp), "v_mean": r6(vmean), "f_peak": fmax,
            "sample_v_rms": r6(sample_rms), "sample_v_mean": r6(sample_mean), "tracker": tk,
            "box": [r6(bx0), r6(by0), r6(bx1), r6(by1)], "start": r3(start), "end": r3(t_end)});
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, t_end);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    let summary = format!("maxwell `{id}`: {np} dots, T = {} K, m = {} u, v_rms = {} m/s, v_p = {} m/s", n(t), n(m), n(vrms.round()), n(vp.round()));
    Ok(Outcome::new(summary).created(created).data(data).warnings(take_size_notes()))
}
