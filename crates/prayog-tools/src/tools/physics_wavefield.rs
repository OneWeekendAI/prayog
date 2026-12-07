//! Physics toolset: `phys_wavefield`. A 2-D grid picture whose cell colour shows the wave amplitude (diverging colour
//! map: positive colour, grey at zero, its complement for negative) on a rectangle of the world, in three modes:
//! `sources` (point sources superposed), `slits` (a barrier with n slits lit by a plane wave, Huygens wavelets across
//! each opening) and `plane` (a travelling plane wave). The maths lives in `crate::physics::wavefield`.
//!
//! Animation: one polygon per cell, drawn over a base rectangle in the negative colour; the cell's `opacity` is the
//! expression `0.5 + 0.5 clamp(A cos(phase - P), -1, 1)` of the wave-phase tracker `<id>_p`, so the colour runs from the
//! negative colour (opacity 0) through grey to the positive colour (opacity 1) exactly as the displacement does, with
//! playback exact and scrubbable. `intensity: true` instead gives a static map of the time-averaged intensity.
use super::build::n;
use super::look25;
use super::physics::*;
use super::physics_look::{is_25d, lit_point, put_halo, set_style};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::wavefield::*;
use crate::registry::ToolDef;
use crate::session::Session;
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};
use std::f64::consts::TAU;

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_wavefield", "physics", 2, "Wave-field picture: a 2D grid of cells coloured by wave amplitude (diverging map: `color` for positive, its complement for negative, grey at zero) on a rectangle of a world, animated over time. `mode`: `sources` (default; `sources` [{x, y, phase (deg, default 0), amplitude (default 1)}], 1 to 8, equal frequency, superposed; `decay: true` for 1/sqrt(r) fall-off), `slits` (a barrier at `barrier_x` with `n_slits` (1 to 6) of `slit_width` and `slit_separation` (centre to centre) lit by a plane wave from the left; each opening is summed as Huygens wavelets, so two slits show interference fringes and one slit shows diffraction), `plane` (a travelling plane wave of `angle` degrees from +x, for EM wave pictures). Options: `wavelength` (world units), `grid` [cols, rows] (default 60 columns, rows from the aspect, max 4800 cells), `size` [w, h] of the rectangle (default the world minus a margin), `color` (positive colour, default #ef4444), `gain` (colour contrast, default 1), `time_range` [t0, t1] in wave periods (default [0, 2]; the pattern animates over `duration`), `intensity: true` (static time-averaged intensity map instead, brightness in `color`), `duration`, `fade_out`, `start`, `id`, `world`. Returns the region, wavelength, object count and, for slits, the slit centres, the theoretical fringe spacing lambda L / d and predicted fringe positions on the right edge.", WavefieldArgs, r#"{"id":"wf","mode":"slits","n_slits":2,"slit_width":0.4,"slit_separation":2,"wavelength":0.6}"#, phys_wavefield)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WfSource {
    /// x in world units.
    pub x: f64,
    /// y in world units.
    pub y: f64,
    /// Initial phase in degrees (default 0).
    pub phase: Option<f64>,
    /// Relative amplitude (default 1).
    pub amplitude: Option<f64>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WavefieldArgs {
    /// Id prefix (default `wf`): the cells are `<id>_c<k>` inside the group `<id>_cells`, the base `<id>_base`, the barrier `<id>_bar<k>`, sources `<id>_s<k>`, the phase tracker `<id>_p`.
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `sources` (default), `slits` or `plane`.
    pub mode: Option<String>,
    /// Wavelength in world units (default one sixteenth of the picture width).
    pub wavelength: Option<f64>,
    /// Point sources (mode `sources`; default one source at the centre).
    pub sources: Option<Vec<WfSource>>,
    /// 1/sqrt(r) amplitude fall-off for `sources` (default false; slits always spread as cylindrical waves).
    pub decay: Option<bool>,
    /// x of the barrier (mode `slits`; default 30% across the picture).
    pub barrier_x: Option<f64>,
    /// Number of slits, 1 to 6 (mode `slits`, default 2).
    pub n_slits: Option<usize>,
    /// Slit opening width (default 6% of the picture height).
    pub slit_width: Option<f64>,
    /// Centre-to-centre slit separation (default 25% of the picture height).
    pub slit_separation: Option<f64>,
    /// Plane-wave direction in degrees from +x (mode `plane`, default 0).
    pub angle: Option<f64>,
    /// Grid `[columns, rows]`: 8 to 120 columns, 6 to 80 rows, at most 4800 cells (default 60 columns, rows from the aspect ratio).
    pub grid: Option<[usize; 2]>,
    /// Size `[width, height]` in world units of the picture, centred in the world (default: the world minus a margin).
    pub size: Option<[f64; 2]>,
    /// Positive colour as `#rrggbb` (default `#ef4444`); the negative colour is its complement.
    pub color: Option<String>,
    /// Colour contrast: 1 (default) saturates at the 98th-percentile amplitude, 2 saturates at half of it.
    pub gain: Option<f64>,
    /// Wave periods `[t0, t1]` the animation runs over (default [0, 2]).
    pub time_range: Option<[f64; 2]>,
    /// Static map of the time-averaged intensity (dark to `color`) instead of the animated amplitude.
    pub intensity: Option<bool>,
    /// Seconds the picture stays (default 6).
    pub duration: Option<f64>,
    /// Fade every object this tool created out over 0.45 s, ending when the duration ends (default false). The world is kept.
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline); the animation starts 0.8 s later.
    pub start: Option<f64>,
    /// `2.5d` (default, inherits the world's `style`): the picture is a thick raised slab with a soft shadow, the barrier is an extruded wall and the sources are glowing lit beads. `flat` is the plain grid.
    pub style: Option<String>,
}

const MAX_CELLS: usize = 4800;

fn parse_hex(c: &str) -> Result<[f64; 3]> {
    let h = c.strip_prefix('#').unwrap_or("");
    if h.len() != 6 || !h.chars().all(|x| x.is_ascii_hexdigit()) {
        return Err(ToolError(format!("color must look like #rrggbb, not `{c}`")));
    }
    let v = |i: usize| i64::from_str_radix(&h[i..i + 2], 16).unwrap_or(0) as f64;
    Ok([v(0), v(2), v(4)])
}
fn hex(c: [f64; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0].round().clamp(0.0, 255.0) as u8, c[1].round().clamp(0.0, 255.0) as u8, c[2].round().clamp(0.0, 255.0) as u8)
}

/// The phasor of one cell for the chosen mode.
enum Field {
    Sources(Vec<PointSource>, bool),
    Slits(SlitSetup),
    Plane(f64),
}

impl Field {
    fn at(&self, lambda: f64, p: [f64; 2]) -> Phasor {
        match self {
            Field::Sources(s, decay) => sources_phasor(s, lambda, *decay, p),
            Field::Slits(s) => slit_phasor(s, p),
            Field::Plane(a) => plane_phasor(1.0, lambda, *a, p),
        }
    }
}

fn phys_wavefield(s: &mut Session, a: WavefieldArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "wf".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let mode = a.mode.clone().unwrap_or_else(|| "sources".into());
    if !["sources", "slits", "plane"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (sources, slits or plane)")));
    }
    if mode != "sources" && (a.sources.is_some() || a.decay.is_some()) {
        return Err(ToolError("`sources` and `decay` belong to mode `sources`".into()));
    }
    if mode != "slits" && (a.barrier_x.is_some() || a.n_slits.is_some() || a.slit_width.is_some() || a.slit_separation.is_some()) {
        return Err(ToolError("`barrier_x`, `n_slits`, `slit_width` and `slit_separation` belong to mode `slits`".into()));
    }
    if mode != "plane" && a.angle.is_some() {
        return Err(ToolError("`angle` belongs to mode `plane`".into()));
    }
    let dur = a.duration.unwrap_or(6.0);
    check_pos(dur, "duration")?;
    let gain = a.gain.unwrap_or(1.0);
    check_pos(gain, "gain")?;
    let pos = parse_hex(a.color.as_deref().unwrap_or("#ef4444"))?;
    let neg = [255.0 - pos[0], 255.0 - pos[1], 255.0 - pos[2]];
    let [t0p, t1p] = a.time_range.unwrap_or([0.0, 2.0]);
    if !(t0p.is_finite() && t1p.is_finite()) || t1p == t0p {
        return Err(ToolError("time_range must be two different finite numbers (wave periods)".into()));
    }
    let want_int = a.intensity.unwrap_or(false);
    if want_int && a.time_range.is_some() {
        return Err(ToolError("`time_range` animates the amplitude; `intensity: true` is static".into()));
    }
    let mut created: Vec<String> = vec![];
    let mut data = json!({});
    let mut t_end = 0.0;
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let look = is_25d(&w, &a.style)?;
        let start = default_start(d, a.start);
        t_end = start + dur;
        let (xw, yh) = (w.x[1] - w.x[0], w.y[1] - w.y[0]);
        let (cx, cy) = ((w.x[0] + w.x[1]) / 2.0, (w.y[0] + w.y[1]) / 2.0);
        let (rw, rh) = match a.size {
            Some(sz) => {
                check_pos(sz[0], "size width")?;
                check_pos(sz[1], "size height")?;
                (sz[0], sz[1])
            }
            None => (0.94 * xw, 0.94 * yh),
        };
        let reg = [cx - rw / 2.0, cy - rh / 2.0, cx + rw / 2.0, cy + rh / 2.0];
        if reg[0] < w.x[0] - 1e-9 || reg[2] > w.x[1] + 1e-9 || reg[1] < w.y[0] - 1e-9 || reg[3] > w.y[1] + 1e-9 {
            return Err(ToolError(format!(
                "size [{}, {}] is larger than the world ({} x {} units): use at most [{}, {}], or leave `size` out to fill the world, or enlarge the world (phys_world)",
                rw, rh, xw, yh, xw, yh
            )));
        }
        let inside = |x: f64, y: f64| x >= reg[0] && x <= reg[2] && y >= reg[1] && y <= reg[3];
        let lambda = a.wavelength.unwrap_or(rw / 16.0);
        check_pos(lambda, "wavelength")?;
        if lambda > rw {
            return Err(ToolError("the wavelength is longer than the picture is wide".into()));
        }
        let mut data_extra = json!({});
        let mut barrier: Vec<[f64; 4]> = vec![]; // [x0, y0, x1, y1] opaque blocks
        let mut markers: Vec<[f64; 2]> = vec![];
        let field = match mode.as_str() {
            "sources" => {
                let list = a.sources.clone().unwrap_or_else(|| vec![WfSource { x: cx, y: cy, phase: None, amplitude: None }]);
                if list.is_empty() || list.len() > 8 {
                    return Err(ToolError("give 1 to 8 sources".into()));
                }
                let mut v = vec![];
                for sc in &list {
                    if !(sc.x.is_finite() && sc.y.is_finite()) || !inside(sc.x, sc.y) {
                        return Err(ToolError(format!("source at ({}, {}) is outside the picture", n(sc.x), n(sc.y))));
                    }
                    let amp = sc.amplitude.unwrap_or(1.0);
                    check_pos(amp, "source amplitude")?;
                    v.push(PointSource { x: sc.x, y: sc.y, amp, phase: sc.phase.unwrap_or(0.0).to_radians() });
                    markers.push([sc.x, sc.y]);
                }
                Field::Sources(v, a.decay.unwrap_or(false))
            }
            "slits" => {
                let ns = a.n_slits.unwrap_or(2);
                if !(1..=6).contains(&ns) {
                    return Err(ToolError("n_slits is 1 to 6".into()));
                }
                let sw = a.slit_width.unwrap_or(0.06 * rh);
                let sep = a.slit_separation.unwrap_or(0.25 * rh);
                check_pos(sw, "slit_width")?;
                check_pos(sep, "slit_separation")?;
                if ns > 1 && sep <= sw {
                    return Err(ToolError("slit_separation (centre to centre) must be larger than slit_width".into()));
                }
                let bx = a.barrier_x.unwrap_or(reg[0] + 0.3 * rw);
                if bx <= reg[0] || bx >= reg[2] {
                    return Err(ToolError("barrier_x must be inside the picture".into()));
                }
                let centres = slit_centres(ns, sep, cy);
                let (lo, hi) = (centres[0] - sw / 2.0, centres[ns - 1] + sw / 2.0);
                if lo < reg[1] || hi > reg[3] {
                    return Err(ToolError("the slits do not fit in the picture height: lower n_slits, slit_width or slit_separation".into()));
                }
                // barrier blocks between and outside the openings
                let bw = (rw / 60.0).max(1e-6);
                let mut edges = vec![reg[1]];
                for c in &centres {
                    edges.push(c - sw / 2.0);
                    edges.push(c + sw / 2.0);
                }
                edges.push(reg[3]);
                for pair in edges.chunks(2) {
                    if pair[1] - pair[0] > 1e-9 {
                        barrier.push([bx - bw / 2.0, pair[0], bx + bw / 2.0, pair[1]]);
                    }
                }
                let screen_l = reg[2] - bx;
                let sp = fringe_spacing(lambda, screen_l, sep);
                let setup = SlitSetup { x0: bx, centres: centres.clone(), width: sw, lambda };
                let fr = if ns >= 2 { slit_fringe_positions(&setup, reg[2], reg[1], reg[3], 400) } else { vec![] };
                data_extra = json!({"barrier_x": bx, "slit_centres": centres, "slit_width": sw, "slit_separation": sep, "screen_distance": screen_l,
                    "fringe_spacing": r6(sp), "fringe_positions": fr.iter().map(|v| r6(*v)).collect::<Vec<_>>()});
                Field::Slits(setup)
            }
            _ => Field::Plane(a.angle.unwrap_or(0.0).to_radians()),
        };
        // ---- grid
        let cols = a.grid.map(|g| g[0]).unwrap_or(60);
        let rows = a.grid.map(|g| g[1]).unwrap_or_else(|| ((cols as f64 * rh / rw).round() as usize).clamp(6, 80));
        if !(8..=120).contains(&cols) || !(6..=80).contains(&rows) || cols * rows > MAX_CELLS {
            return Err(ToolError(format!("grid is 8 to 120 columns by 6 to 80 rows with at most {MAX_CELLS} cells, not {cols} x {rows}")));
        }
        let (dx, dy) = (rw / cols as f64, rh / rows as f64);
        let mut ph: Vec<Phasor> = Vec::with_capacity(cols * rows);
        for j in 0..rows {
            for i in 0..cols {
                ph.push(field.at(lambda, [reg[0] + (i as f64 + 0.5) * dx, reg[1] + (j as f64 + 0.5) * dy]));
            }
        }
        // colour scale: 98th percentile of the amplitude (intensity: of the intensity)
        let mut vals: Vec<f64> = ph.iter().map(|p| if want_int { intensity(*p) } else { amplitude(*p) }).collect();
        vals.sort_by(|p, q| p.partial_cmp(q).unwrap());
        let vmax = (vals[(vals.len() as f64 * 0.98) as usize].max(vals[vals.len() - 1] * 0.05) / gain).max(1e-12);
        let push = |d: &mut crate::session::Doc, v: Value, created: &mut Vec<String>| -> Result<()> {
            let oid = v["id"].as_str().unwrap_or_default().to_string();
            fresh_check(d, &oid)?;
            put(d, v);
            created.push(oid);
            Ok(())
        };
        let quad = |x0: f64, y0: f64, x1: f64, y1: f64| json!([[n(x0), n(y0)], [n(x1), n(y0)], [n(x1), n(y1)], [n(x0), n(y1)]]);
        let tr = format!("{id}_p");
        let mut cell_ids: Vec<String> = vec![];
        let base_col = if want_int { hex([12.0, 16.0, 22.0]) } else { hex(neg) };
        push(d, json!({"id": format!("{id}_base"), "label": "wave field base", "type": "polygon", "on": wid, "closed": true, "color": base_col, "width": 0, "fill": base_col, "fill_opacity": 1.0, "points": quad(reg[0], reg[1], reg[2], reg[3])}), &mut created)?;
        if !want_int {
            ensure_tracker(d, &tr, TAU * t0p)?;
        }
        let dark = [12.0, 16.0, 22.0];
        for (k, p) in ph.iter().enumerate() {
            let (i, j) = (k % cols, k / cols);
            let (x0, y0) = (reg[0] + i as f64 * dx, reg[1] + j as f64 * dy);
            let cid = format!("{id}_c{k}");
            let mut o = json!({"id": cid, "label": "wave cell", "type": "polygon", "on": wid, "closed": true, "width": 0, "points": quad(x0, y0, x0 + dx, y0 + dy)});
            if want_int {
                let t = (intensity(*p) / vmax).clamp(0.0, 1.0);
                let col = hex([dark[0] + (pos[0] - dark[0]) * t, dark[1] + (pos[1] - dark[1]) * t, dark[2] + (pos[2] - dark[2]) * t]);
                o["color"] = json!(col);
                o["fill"] = json!(col);
                o["fill_opacity"] = json!(1.0);
            } else {
                let pc = hex(pos);
                o["color"] = json!(pc);
                o["fill"] = json!(pc);
                o["fill_opacity"] = json!(1.0);
                let amp = amplitude(*p) / vmax;
                let ang = p[1].atan2(p[0]);
                o["opacity"] = json!(format!("0.5+0.5*clamp({}*cos({tr}-({})),-1,1)", n(amp), n(ang)));
            }
            push(d, o, &mut created)?;
            cell_ids.push(cid);
        }
        if look {
            let ang = (look25::OBL_DY / look25::OBL_DX).atan().to_degrees();
            set_style(d, &format!("{id}_base"), json!({"extrude": {"depth": 14, "angle": ang, "side_shade": 0.5}, "border": {"color": "#9db0e0", "width": 1.2},
                "shadow": {"dx": 6, "dy": 12, "blur": 20, "color": "#000000", "opacity": 0.55}}));
        }
        let gid = format!("{id}_cells");
        push(d, json!({"id": gid, "label": "wave field", "type": "group", "children": cell_ids}), &mut created)?;
        for (b, bl) in barrier.iter().enumerate() {
            let bid = format!("{id}_bar{b}");
            push(d, json!({"id": bid, "label": "barrier", "type": "polygon", "on": wid, "closed": true, "color": "#dfe6ee", "width": 2, "fill": "#2b3440", "fill_opacity": 1.0, "points": quad(bl[0], bl[1], bl[2], bl[3])}), &mut created)?;
            if look {
                let ang = (look25::OBL_DY / look25::OBL_DX).atan().to_degrees();
                set_style(d, &bid, json!({"gradient": {"kind": "linear", "angle": 0, "stops": ["#6b7889", "#2b3440"]}, "extrude": {"depth": 18, "angle": ang, "side_shade": 0.5},
                    "shadow": {"dx": 5, "dy": 8, "blur": 12, "color": "#000000", "opacity": 0.6}}));
            }
        }
        for (k, m) in markers.iter().enumerate() {
            let sid = format!("{id}_s{k}");
            if look {
                let hid = format!("{id}_s{k}_halo");
                put_halo(d, &hid, &wid, &w, m[0], m[1], 26.0, "#ffffff", 0.5)?;
                created.push(hid);
            }
            push(d, json!({"id": sid, "label": "wave source", "type": "point", "on": wid, "x": n(m[0]), "y": n(m[1]), "radius": if look { 10 } else { 8 }, "color": "#ffffff"}), &mut created)?;
            if look {
                lit_point(d, &sid, "#ffffff");
            }
        }
        // cells are hidden by the group, so only top-level objects are revealed
        let tops: Vec<String> = created.iter().filter(|c| !c.starts_with(&format!("{id}_c")) || **c == gid).cloned().collect();
        for oid in &tops {
            let is_group = *oid == gid;
            reveal(d, oid, start, 0.8, is_group || oid.starts_with(&format!("{id}_base")) || oid.contains("_bar"));
        }
        if !want_int {
            tween(d, &tr, TAU * t0p, TAU * t1p, start + 0.8, (dur - 0.8).max(0.2))?;
        }
        if created.len() > MAX_CELLS + 40 {
            return Err(ToolError("too many objects".into()));
        }
        data = json!({"id": id, "mode": mode, "wavelength": lambda, "grid": [cols, rows], "n_cells": cols * rows, "n_objects": created.len(), "region": reg, "vmax": vmax,
            "intensity": want_int, "positive_color": hex(pos), "negative_color": hex(neg), "time_range": [t0p, t1p], "start": start, "end": r3(t_end)});
        for (k, v) in data_extra.as_object().cloned().unwrap_or_default() {
            data[k] = v;
        }
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &tops, &wid, t_end);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    let summary = format!("wave field `{id}` ({mode}): {} objects", created.len());
    Ok(Outcome::new(summary).created(created).data(data))
}
