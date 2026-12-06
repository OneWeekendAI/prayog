//! Physics toolset, part 10: `phys_fluid`. A tank of liquid. `pressure` mode marks depths on the wall and draws
//! horizontal pressure arrows that grow with depth (`P = rho g h`); `buoyancy` mode lowers blocks into the liquid:
//! a floater settles at the submerged fraction `rho_obj / rho_fluid` after a damped bob, a sinker drops to the
//! bottom; weight and buoyant force arrows show `W` and `F_b = rho_fluid g V_sub`. Every moving position is an
//! expression of one tracker `<id>_u` (0 to 1), so the motion is deterministic. The maths lives in
//! `crate::physics::fluid`.
use super::build::n;
use super::physics::*;
use super::look25::shade;
use super::physics_look::{box_style, glow_style, is_25d, lit_point, put_plate, set_style, slab_style};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::fluid::*;
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_fluid", "physics", 2, "A tank of liquid (density `density` kg/m^3, default 1000; water level `level` m, default 2; g = 9.8 m/s^2). `mode` pressure: depth markers on the wall (`depths`, default four equal steps down to the level) and horizontal pressure arrows growing with depth, labelled `P = rho g h = 19.6 kPa`; `atmosphere: true` adds 101.325 kPa (absolute), otherwise the gauge pressure is shown. `mode` buoyancy: `blocks` [{density, volume}] (1 or 2; kg/m^3 and m^3) are lowered into the liquid; a floater (density <= fluid) settles with the submerged fraction rho_obj/rho_fluid after a damped bob, a sinker drops to the bottom; arrows and labels show the weight W and the buoyant force F_b = rho_fluid g V_sub; `rise: true` lifts the water level by the displaced volume. Returns pressures_kpa[], gauge_kpa[], depths_m[], buoyant_force_n, submerged_fraction, floats (first block) and blocks[] with the same per block.", FluidArgs, r#"{"id":"fl","mode":"buoyancy","blocks":[{"density":600,"volume":0.002}]}"#, phys_fluid)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BlockSpec {
    /// Density of the block in kg/m^3.
    pub density: f64,
    /// Volume of the block in m^3 (default 0.002). Blocks are drawn as squares sized by the cube root of the volume.
    pub volume: Option<f64>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FluidArgs {
    /// Id prefix (default `fl`); parts are `<id>_tank`, `<id>_water`, `<id>_mark<k>`, `<id>_arrow<k>`, `<id>_arrow<k>_lbl`, `<id>_block<k>`, `<id>_w<k>`, `<id>_fb<k>` ...
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `pressure` (default) or `buoyancy`.
    pub mode: Option<String>,
    /// Fluid density in kg/m^3 (default 1000).
    pub density: Option<f64>,
    /// Water level (depth of the liquid) in metres (default 2). The tank is drawn 1.4 times as tall.
    pub level: Option<f64>,
    /// Gravity in m/s^2 (default 9.8).
    pub g: Option<f64>,
    /// Pressure mode: depths below the surface in metres, at most the level (default four equal steps down to the level).
    pub depths: Option<Vec<f64>>,
    /// Pressure mode: add the atmosphere (101.325 kPa) to get the absolute pressure (default false: gauge pressure).
    pub atmosphere: Option<bool>,
    /// Buoyancy mode: 1 or 2 blocks (default one block of density 600 kg/m^3, 0.002 m^3).
    pub blocks: Option<Vec<BlockSpec>>,
    /// Buoyancy mode: the water level rises by the displaced volume / tank area (default false).
    pub rise: Option<bool>,
    /// Buoyancy mode: tank cross-section in m^2 used for the rise (default: ten times the blocks' total volume / level, so the rise is at most 10% of the level).
    pub tank_area: Option<f64>,
    /// The tank `[x_min, y_min, x_max, y_max]` in world metres (default: inset in the world to leave room for labels).
    pub rect: Option<[f64; 4]>,
    /// The tank size `[width, height]` in world metres, centred in the default area (instead of `rect`).
    pub size: Option<[f64; 2]>,
    /// Seconds the animation lasts (default 5).
    pub duration: Option<f64>,
    /// Fade every object this tool created out over 0.45 s, ending when the animation ends (default false). The world is kept.
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline); the motion starts 0.8 s later.
    pub start: Option<f64>,
    /// `2.5d` (default, inherits the world's `style`): a raised dark panel under the tank, water with a depth gradient and a lit surface, a glowing tank, shaded blocks and lit depth marks. `flat` is the plain outlines.
    pub style: Option<String>,
}

fn kpa(v: f64) -> String {
    format!("{v:.1}")
}

fn phys_fluid(s: &mut Session, a: FluidArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "fl".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let mode = a.mode.clone().unwrap_or_else(|| "pressure".into());
    if mode != "pressure" && mode != "buoyancy" {
        return Err(ToolError(format!("unknown mode `{mode}` (pressure or buoyancy)")));
    }
    let buoy = mode == "buoyancy";
    let rho = a.density.unwrap_or(1000.0);
    check_pos(rho, "density")?;
    let level = a.level.unwrap_or(2.0);
    check_pos(level, "level")?;
    let g = a.g.unwrap_or(G_FLUID);
    check_pos(g, "g")?;
    let dur = a.duration.unwrap_or(5.0);
    check_pos(dur, "duration")?;
    let atm = a.atmosphere.unwrap_or(false);
    let rise = a.rise.unwrap_or(false);
    let depths: Vec<f64> = match &a.depths {
        Some(v) => v.clone(),
        None => (1..=4).map(|k| level * k as f64 / 4.0).collect(),
    };
    if !buoy {
        if depths.is_empty() || depths.len() > 8 {
            return Err(ToolError("depths needs 1 to 8 values".into()));
        }
        if depths.iter().any(|h| !h.is_finite() || *h <= 0.0 || *h > level + 1e-9) {
            return Err(ToolError(format!("every depth must be above 0 and at most the level ({} m)", n(level))));
        }
    }
    let blocks: Vec<BlockSpec> = a.blocks.clone().unwrap_or_else(|| vec![BlockSpec { density: 600.0, volume: None }]);
    if buoy {
        if blocks.is_empty() || blocks.len() > 2 {
            return Err(ToolError("blocks needs 1 or 2 blocks".into()));
        }
        for b in &blocks {
            check_pos(b.density, "block density")?;
            check_pos(b.volume.unwrap_or(0.002), "block volume")?;
        }
    }
    let vols: Vec<f64> = blocks.iter().map(|b| b.volume.unwrap_or(0.002)).collect();
    let res: Vec<Buoyancy> = blocks.iter().zip(&vols).map(|(b, v)| buoyancy(rho, b.density, *v, g)).collect();
    let v_sub_tot: f64 = res.iter().map(|r| r.v_sub).sum();
    let area = a.tank_area.unwrap_or(10.0 * vols.iter().sum::<f64>() / level);
    check_pos(area, "tank_area")?;
    let dh = if rise && buoy { level_rise(v_sub_tot, area) } else { 0.0 };
    let gauge: Vec<f64> = depths.iter().map(|h| pressure_pa(rho, g, *h) / 1000.0).collect();
    let abs_p: Vec<f64> = gauge.iter().map(|p| p + ATM_KPA).collect();
    let shown: Vec<f64> = if atm { abs_p.clone() } else { gauge.clone() };

    let mut data = json!({});
    let mut created: Vec<String> = vec![];
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let (xw, yh) = (w.x[1] - w.x[0], w.y[1] - w.y[0]);
        let start = default_start(d, a.start);
        let t0 = start + 0.8;
        let area_r = [w.x[0] + 0.2 * xw, w.y[0] + 0.2 * yh, w.x[0] + 0.58 * xw, w.y[1] - 0.22 * yh];
        let r = match (a.rect, a.size) {
            (Some(_), Some(_)) => return Err(ToolError("give `rect` or `size`, not both".into())),
            (Some(r), None) => r,
            (None, Some(sz)) => {
                check_pos(sz[0], "size width")?;
                check_pos(sz[1], "size height")?;
                let (cx, cy) = ((area_r[0] + area_r[2]) / 2.0, (area_r[1] + area_r[3]) / 2.0);
                [cx - sz[0] / 2.0, cy - sz[1] / 2.0, cx + sz[0] / 2.0, cy + sz[1] / 2.0]
            }
            (None, None) => area_r,
        };
        if !r.iter().all(|x| x.is_finite()) || r[2] <= r[0] || r[3] <= r[1] {
            return Err(ToolError("rect is [x_min, y_min, x_max, y_max] with max above min".into()));
        }
        let e = 1e-9;
        if r[0] < w.x[0] - e || r[2] > w.x[1] + e || r[1] < w.y[0] - e || r[3] > w.y[1] + e {
            return Err(ToolError(format!("the tank does not fit in the world: rect {:?} m is outside x {}..{} m, y {}..{} m", r, n(w.x[0]), n(w.x[1]), n(w.y[0]), n(w.y[1]))));
        }
        let (x0, y0, x1, y1) = (r[0], r[1], r[2], r[3]);
        let (tw, th) = (x1 - x0, y1 - y0);
        // world metres drawn per physical metre of depth: the tank is 1.4 times the water level
        let k = th / (1.4 * level);
        let surf0 = y0 + level * k;
        let px = |p: f64| p / w.sy;
        let u = format!("{id}_u");
        ensure_tracker(d, &u, 0.0)?;
        tween(d, &u, 0.0, 1.0, t0, dur)?;
        let t_end = t0 + dur;
        let look = is_25d(&w, &a.style)?;
        let mut plate_ids: Vec<String> = vec![];
        if look {
            put_plate(d, &format!("{id}_plate"), &wid, &w, start, &mut plate_ids)?;
        }
        let mut add = |d: &mut Doc, v: Value, at: f64, fade: bool| -> Result<()> {
            let oid = v["id"].as_str().unwrap_or_default().to_string();
            fresh_check(d, &oid)?;
            put(d, v);
            reveal(d, &oid, at, 0.8, fade);
            created.push(oid);
            Ok(())
        };
        // rise of the water as an expression of the tracker (0 before contact at u = 0.4, 1 from u = 0.7)
        let rise_e = format!("min(max(({u}-0.4)/0.3,0),1)");
        let top_e = if dh > 0.0 { format!("{}+{}*{rise_e}", n(surf0), n(dh * k)) } else { n(surf0) };
        // ---- water, then the tank walls
        add(d, json!({"id": format!("{id}_water"), "label": "water", "type": "polygon", "on": wid, "closed": true, "color": C_VEL, "width": 1, "fill": C_VEL, "fill_opacity": 0.3,
            "points": [[n(x0), n(y0)], [n(x1), n(y0)], [n(x1), top_e.clone()], [n(x0), top_e.clone()]]}), start, true)?;
        add(d, json!({"id": format!("{id}_tank"), "label": "tank", "type": "polyline", "on": wid, "closed": false, "color": C_MUTED, "width": 5,
            "points": [[n(x0), n(y1)], [n(x0), n(y0)], [n(x1), n(y0)], [n(x1), n(y1)]]}), start, false)?;
        if look {
            set_style(d, &format!("{id}_water"), slab_style(&shade(C_VEL, 0.3), &shade(C_VEL, -0.55), None, Some("#e6f7ff")));
            if let Some(o) = d.objects_mut().iter_mut().find(|o| o["id"] == format!("{id}_water").as_str()) {
                o["fill_opacity"] = json!(0.8);
            }
            set_style(d, &format!("{id}_tank"), glow_style(C_MUTED, 10.0, 0.5));
        }
        let mut blocks_out: Vec<Value> = vec![];
        if !buoy {
            // ---- depth markers on the left wall and pressure arrows pushing on the right wall
            let pmax = shown.iter().cloned().fold(0.0, f64::max);
            let lmax = 0.55 * tw;
            for (j, h) in depths.iter().enumerate() {
                let y = surf0 - h * k;
                add(d, json!({"id": format!("{id}_mark{j}"), "type": "point", "on": wid, "x": n(x0), "y": n(y), "radius": if look { 8 } else { 6 }, "color": C_BODY}), start, true)?;
                if look {
                    lit_point(d, &format!("{id}_mark{j}"), C_BODY);
                }
                let hv = text_obj(&format!("{id}_h{j}"), &wid, &format!("h = {} m", n((h * 1000.0).round() / 1000.0)), [n(x0 - 14.0 / w.sx), n(y - px(7.0))], 20.0, C_BODY, "right");
                add(d, hv, start, false)?;
                let len = shown[j] / pmax * lmax;
                let from = [format!("{}-{}*(0.02+0.98*{u})", n(x1), n(len)), n(y)];
                add(d, seg_obj(&format!("{id}_arrow{j}"), &wid, from, [n(x1), n(y)], C_FORCE, 5.0, true), start, false)?;
                let txt = if atm { format!("P = P0 + rho g h = {} kPa", kpa(shown[j])) } else { format!("P = rho g h = {} kPa", kpa(shown[j])) };
                let pv = text_obj(&format!("{id}_arrow{j}_lbl"), &wid, &txt, [n(x1 + 0.02 * xw), n(y - px(7.0))], 20.0, C_FORCE, "left");
                add(d, pv, start, false)?;
            }
            let c = (x0 + x1) / 2.0;
            let line1 = format!("rho = {} kg/m^3, g = {} m/s^2, level = {} m", n(rho), n(g), n(level));
            add(d, text_obj(&format!("{id}_info"), &wid, &line1, [n(c), n(y0 - px(44.0))], 20.0, C_TEXT, "center"), start, false)?;
            let line2 = if atm { format!("absolute pressure = P0 + rho g h, P0 = {} kPa", n(ATM_KPA)) } else { "gauge pressure = rho g h (atmosphere left out)".to_string() };
            add(d, text_obj(&format!("{id}_note"), &wid, &line2, [n(c), n(y0 - px(72.0))], 20.0, C_MUTED, "center"), start, false)?;
        } else {
            let nb = blocks.len();
            let vmax = vols.iter().cloned().fold(0.0, f64::max);
            let side_max = (0.6 * tw / nb as f64).min(0.5 * (surf0 - y0));
            let sides: Vec<f64> = vols.iter().map(|v| side_max * (v / vmax).cbrt()).collect();
            let s_min = sides.iter().cloned().fold(f64::MAX, f64::min);
            let fmax = res.iter().map(|r| r.buoyant_n.max(r.weight_n)).fold(0.0, f64::max);
            let air = th - level * k;
            let drop = 0.25 * air;
            let a_e = format!("(min({u},0.4)/0.4)");
            let s_e = format!("(max({u}-0.4,0)/0.6)");
            let t_settle = t0 + 0.85 * dur;
            let surf_f = surf0 + dh * k;
            let mut y_end: Vec<f64> = vec![];
            for (i, (b, rs)) in blocks.iter().zip(&res).enumerate() {
                let sd = sides[i];
                let xc = x0 + (i as f64 + 0.5) * tw / nb as f64;
                let y_s = surf0 + sd / 2.0;
                let y_top = y_s + drop;
                let fall = format!("{}*(1-{a_e}*{a_e})", n(y_top - y_s));
                let ye = if rs.floats {
                    let surf_e = if dh > 0.0 { format!("{}+{}*{rise_e}", n(surf0), n(dh * k)) } else { n(surf0) };
                    y_end.push(surf_f + sd * (0.5 - rs.fraction));
                    format!("{surf_e}+{}+{}*exp(-6*{s_e})*cos(9*{s_e})+{fall}", n(sd * (0.5 - rs.fraction)), n(sd * rs.fraction))
                } else {
                    let yb = y0 + sd / 2.0;
                    y_end.push(yb);
                    format!("{}+{}*(1-{s_e}*{s_e}*(3-2*{s_e}))+{fall}", n(yb), n(y_s - yb))
                };
                let hs = sd / 2.0;
                let kid = format!("{id}_block{i}_shape");
                fresh_check(d, &kid)?;
                let col = if rs.floats { C_BODY } else { C_GROUND };
                put(d, json!({"id": kid, "type": "polygon", "on": wid, "closed": true, "color": col, "width": 3, "fill": col, "fill_opacity": 0.45,
                    "points": [[n(-hs), n(-hs)], [n(hs), n(-hs)], [n(hs), n(hs)], [n(-hs), n(hs)]]}));
                if look {
                    set_style(d, &kid, box_style());
                    if let Some(o) = d.objects_mut().iter_mut().find(|o| o["id"] == kid.as_str()) {
                        o["fill_opacity"] = json!(0.95);
                    }
                }
                let tr = translate(&w, &n(xc), &ye);
                add(d, json!({"id": format!("{id}_block{i}"), "label": format!("block {}", i + 1), "type": "group", "children": [kid], "transform": {"translate": tr, "origin": ["0", "0"]}}), start, true)?;
                // density label above the tank, forces after the block has settled
                let col_x = n(xc);
                let dl = format!("{} kg/m^3", n(b.density));
                add(d, text_obj(&format!("{id}_rho{i}"), &wid, &dl, [col_x.clone(), n(y1 + px(18.0))], 20.0, C_TEXT, "center"), start, false)?;
                let yc = *y_end.last().unwrap_or(&0.0);
                let (lw, lf) = (rs.weight_n / fmax * 0.45 * s_min, rs.buoyant_n / fmax * 0.45 * s_min);
                add(d, seg_obj(&format!("{id}_w{i}"), &wid, [n(xc), n(yc)], [n(xc), n(yc - lw)], C_FORCE, 5.0, true), t_settle, true)?;
                add(d, seg_obj(&format!("{id}_fb{i}"), &wid, [n(xc), n(yc)], [n(xc), n(yc + lf)], C_ACC, 5.0, true), t_settle, true)?;
                add(d, text_obj(&format!("{id}_w{i}_lbl"), &wid, &format!("W = {:.1} N", rs.weight_n), [col_x.clone(), n(y1 + px(46.0))], 20.0, C_FORCE, "center"), t_settle, true)?;
                add(d, text_obj(&format!("{id}_fb{i}_lbl"), &wid, &format!("F_b = {:.1} N", rs.buoyant_n), [col_x, n(y1 + px(74.0))], 20.0, C_ACC, "center"), t_settle, true)?;
                blocks_out.push(json!({"density": b.density, "volume_m3": vols[i], "weight_n": rs.weight_n, "buoyant_force_n": rs.buoyant_n, "submerged_fraction": rs.fraction,
                    "submerged_volume_m3": rs.v_sub, "floats": rs.floats, "side": r6(sd), "centre_end": [r6(xc), r6(yc)]}));
            }
            let c = (x0 + x1) / 2.0;
            let line = format!("F_b = rho g V_sub, rho = {} kg/m^3, g = {} m/s^2", n(rho), n(g));
            add(d, text_obj(&format!("{id}_info"), &wid, &line, [n(c), n(y0 - px(44.0))], 20.0, C_TEXT, "center"), start, false)?;
            if dh > 0.0 {
                add(d, text_obj(&format!("{id}_rise"), &wid, &format!("level rises by {:.2} mm", dh * 1000.0), [n(c), n(y0 - px(72.0))], 20.0, C_MUTED, "center"), t_settle, true)?;
            }
        }
        let first = blocks_out.first().cloned().unwrap_or(Value::Null);
        data = json!({"id": id, "mode": mode, "rho": rho, "g": g, "level_m": level, "depths_m": if buoy { json!([]) } else { json!(depths) },
            "pressures_kpa": if buoy { json!([]) } else { json!(shown) }, "gauge_kpa": if buoy { json!([]) } else { json!(gauge) },
            "atmosphere": atm, "atmosphere_kpa": ATM_KPA,
            "buoyant_force_n": if buoy { first["buoyant_force_n"].clone() } else { Value::Null },
            "weight_n": if buoy { first["weight_n"].clone() } else { Value::Null },
            "submerged_fraction": if buoy { first["submerged_fraction"].clone() } else { Value::Null },
            "floats": if buoy { first["floats"].clone() } else { Value::Null },
            "blocks": blocks_out, "level_rise_m": dh, "tank_area_m2": area, "tank": [r6(x0), r6(y0), r6(x1), r6(y1)], "scale_world_per_m": r6(k),
            "tracker": u, "start": start, "motion_starts": r3(t0), "motion_end": r3(t_end), "end": r3(t_end)});
        created.extend(plate_ids);
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, t_end);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    let summary = if buoy { format!("fluid `{id}`: {} block(s) in {} kg/m^3", blocks.len(), n(rho)) } else { format!("fluid `{id}`: pressure at {} depth(s), rho {} kg/m^3", depths.len(), n(rho)) };
    Ok(Outcome::new(summary).created(created).data(data))
}
