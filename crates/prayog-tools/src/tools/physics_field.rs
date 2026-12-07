//! Physics toolset, part 10: `phys_field`. Electric field of point charges (arrows, field lines, potential map,
//! equipotential rings) or the magnetic field of bar magnets and long straight wires, with a probe readout.
//! The maths lives in `crate::physics::field`. Charges are given in nC, positions in world units, and `scale`
//! converts world units to metres. The scene is static: everything is on screen from `start`.
use super::build::n;
use super::physics::*;
use super::physics_look::{box_style, glow_style, is_25d, lit_point, put_plate, set_style};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::field::*;
use crate::registry::ToolDef;
use crate::session::Session;
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_field", "physics", 2, "Electric or magnetic field picture in a world. Electric (default): point `charges` [{x, y, q}] with q in nC (signed) and x, y in world units; `scale` = metres per world unit (default 1). Modes, any combination: `arrows` (grid of field arrows, length scaled and clamped, colour by magnitude), `lines` (`lines_per_charge` RK4 field lines from every charge with arrowheads, stopping at another charge or the edge), `potential` (coarse colour map of V = sum k q / r, blue negative to red positive, clamped near charges) with optional `contours` equipotential rings. Charges are circles with + / - signs. `probe` [x, y] adds a marker and readouts E in N/C (with direction) and V in V (k = 8.99e9). Magnetic (`field`: `B`, or give only `wires`/`magnets`): long straight `wires` [{x, y, i}] (amps, + out of the screen, B circles) and bar `magnets` [{x, y, angle, length, strength}]; arrows and lines only; probe reads B in T. Keeps the object count under 400. Returns the probe values, charges, line counts and object count.", FieldArgs, r#"{"id":"dip","charges":[{"x":-2,"y":0,"q":2},{"x":2,"y":0,"q":-2}],"arrows":true,"lines":true,"potential":true,"probe":[0,1.5]}"#, phys_field)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChargeArg {
    /// x in world units.
    pub x: f64,
    /// y in world units.
    pub y: f64,
    /// Charge in nC, signed (not zero).
    pub q: f64,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WireArg {
    pub x: f64,
    pub y: f64,
    /// Current in A; positive out of the screen (B anticlockwise), negative into it.
    pub i: f64,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MagnetArg {
    pub x: f64,
    pub y: f64,
    /// Direction of the north pole from the centre, degrees from +x (default 0).
    pub angle: Option<f64>,
    /// Length in world units (default 12% of the world width).
    pub length: Option<f64>,
    /// Pole strength in A m (default 100).
    pub strength: Option<f64>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FieldArgs {
    /// Id prefix (default `fld`); charges `<id>_c<k>`, arrows `<id>_a<k>`, lines `<id>_ln<c>_<k>`, arrowheads `<id>_la<c>_<k>`, cells `<id>_v<k>`, readouts `<id>_e`, `<id>_v`, `<id>_b`.
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// Point charges (1 to 8) for the electric field.
    pub charges: Option<Vec<ChargeArg>>,
    /// Long straight wires for the magnetic field.
    pub wires: Option<Vec<WireArg>>,
    /// Bar magnets for the magnetic field.
    pub magnets: Option<Vec<MagnetArg>>,
    /// `E` or `B` (default: E when charges are given, else B).
    pub field: Option<String>,
    /// Grid of field arrows (default true).
    pub arrows: Option<bool>,
    /// Field lines from every charge / pole / wire (default false).
    pub lines: Option<bool>,
    /// Potential colour map (electric only, default false).
    pub potential: Option<bool>,
    /// Equipotential rings per charge (electric only; default 0 = none, max 6; needs `potential` or `lines` or `arrows`, any).
    pub contours: Option<usize>,
    /// Arrow-grid columns (default 12, 3 to 24).
    pub grid: Option<usize>,
    /// Field lines per charge, pole or wire (default 8, 1 to 24).
    pub lines_per_charge: Option<usize>,
    /// Potential-map columns (default 18, 4 to 30).
    pub potential_grid: Option<usize>,
    /// Probe point `[x, y]` in world units: a marker and E / V (or B) readouts.
    pub probe: Option<[f64; 2]>,
    /// Metres per world unit (default 1).
    pub scale: Option<f64>,
    /// Size `[width, height]` in world units of the drawn region, centred in the world (default: the world minus a margin).
    pub size: Option<[f64; 2]>,
    /// Seconds the picture stays (default 5).
    pub duration: Option<f64>,
    /// Fade every object this tool created out over 0.45 s, ending when the duration ends (default false). The world is kept.
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline).
    pub start: Option<f64>,
    /// `2.5d` (default, inherits the world's `style`): a raised dark panel under the field, glowing field lines, lit charges, wires and probe, shaded magnet poles. `flat` is the plain dots and lines.
    pub style: Option<String>,
}

/// 3 significant digits, `a x 10^k` outside 0.01 to 10000.
pub fn sci(v: f64) -> String {
    if v == 0.0 || !v.is_finite() {
        return "0".into();
    }
    let a = v.abs();
    if (0.01..10000.0).contains(&a) {
        let dec = (2.0 - a.log10().floor()).clamp(0.0, 6.0) as usize;
        let s = format!("{v:.dec$}");
        return if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
    }
    let e = a.log10().floor();
    let mut m = v / 10f64.powf(e);
    let mut e = e;
    if (m.abs() * 100.0).round() >= 1000.0 {
        m /= 10.0;
        e += 1.0;
    }
    format!("{m:.2} x 10^{e}")
}

fn hex(c: [f64; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0].round().clamp(0.0, 255.0) as u8, c[1].round().clamp(0.0, 255.0) as u8, c[2].round().clamp(0.0, 255.0) as u8)
}
fn mix(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
/// Weak (blue) to strong (red) for arrows.
fn magnitude_colour(t: f64) -> String {
    let t = t.clamp(0.0, 1.0);
    let stops = [[59.0, 130.0, 246.0], [34.0, 211.0, 238.0], [250.0, 204.0, 21.0], [239.0, 68.0, 68.0]];
    let x = t * 3.0;
    let i = (x.floor() as usize).min(2);
    hex(mix(stops[i], stops[i + 1], x - i as f64))
}
/// Diverging potential colour: blue negative, dark neutral, red positive.
fn potential_colour(t: f64) -> String {
    let t = t.clamp(-1.0, 1.0);
    let mid = [38.0, 44.0, 58.0];
    if t < 0.0 {
        hex(mix(mid, [47.0, 111.0, 237.0], -t))
    } else {
        hex(mix(mid, [239.0, 68.0, 68.0], t))
    }
}

fn pt(p: [f64; 2]) -> Value {
    json!([n(p[0]), n(p[1])])
}

fn thin(pts: &[[f64; 2]], max: usize) -> Vec<[f64; 2]> {
    if pts.len() <= max {
        return pts.to_vec();
    }
    let k = pts.len().div_ceil(max);
    let mut v: Vec<[f64; 2]> = pts.iter().step_by(k).cloned().collect();
    if v.last() != pts.last() {
        v.push(*pts.last().unwrap());
    }
    v
}

fn angle_deg(f: [f64; 2]) -> f64 {
    let a = f[1].atan2(f[0]).to_degrees();
    (a * 10.0).round() / 10.0 + 0.0
}

/// A line seed: start point (world units), sign along the field, whether the line is a closed loop.
struct Seed {
    from: [f64; 2],
    sign: f64,
    group: usize,
    closed: bool,
}

fn phys_field(s: &mut Session, a: FieldArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "fld".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let ch = a.charges.clone().unwrap_or_default();
    let wires = a.wires.clone().unwrap_or_default();
    let magnets = a.magnets.clone().unwrap_or_default();
    let mode_b = match a.field.as_deref() {
        Some("E") | Some("e") => false,
        Some("B") | Some("b") => true,
        Some(o) => return Err(ToolError(format!("field must be `E` or `B`, not `{o}`"))),
        None => ch.is_empty(),
    };
    if !mode_b && ch.is_empty() {
        return Err(ToolError("give at least one charge (`charges`: [{x, y, q}]) for the electric field".into()));
    }
    if mode_b && wires.is_empty() && magnets.is_empty() {
        return Err(ToolError("the magnetic field needs `wires` and/or `magnets`".into()));
    }
    if ch.len() > 8 || wires.len() > 4 || magnets.len() > 3 {
        return Err(ToolError("at most 8 charges, 4 wires and 3 magnets".into()));
    }
    if ch.iter().any(|c| !(c.x.is_finite() && c.y.is_finite() && c.q.is_finite() && c.q != 0.0)) {
        return Err(ToolError("each charge needs finite x, y and a non-zero q (nC)".into()));
    }
    let scale = a.scale.unwrap_or(1.0);
    check_pos(scale, "scale")?;
    let dur = a.duration.unwrap_or(5.0);
    check_pos(dur, "duration")?;
    let want_pot = a.potential.unwrap_or(false);
    let want_lines = a.lines.unwrap_or(false);
    let want_arrows = a.arrows.unwrap_or(true);
    let ncont = a.contours.unwrap_or(0);
    if mode_b && (want_pot || ncont > 0) {
        return Err(ToolError("`potential` and `contours` are electric-field options (field `E`)".into()));
    }
    if ncont > 6 {
        return Err(ToolError("contours: at most 6 rings per charge".into()));
    }
    let cols = a.grid.unwrap_or(12);
    let nl = a.lines_per_charge.unwrap_or(8);
    let pcols = a.potential_grid.unwrap_or(18);
    if !(3..=24).contains(&cols) || !(1..=24).contains(&nl) || !(4..=30).contains(&pcols) {
        return Err(ToolError("grid is 3 to 24, lines_per_charge 1 to 24, potential_grid 4 to 30".into()));
    }
    let mut created: Vec<String> = vec![];
    let mut data = json!({});
    let mut t_end = 0.0;
    s.edit(|d| {
        let w = get_world(d, &wid)?;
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
        let span = rw.min(rh);
        let inside_world = |p: [f64; 2]| p[0] >= w.x[0] && p[0] <= w.x[1] && p[1] >= w.y[0] && p[1] <= w.y[1];
        // ---- sources in metres
        let mut poles: Vec<Charge> = vec![]; // charges (C) in E mode, magnet poles (A m) in B mode
        let mut pole_w: Vec<[f64; 2]> = vec![]; // the same in world units
        let mut wire_si: Vec<Wire> = vec![];
        if !mode_b {
            for c in &ch {
                if !inside_world([c.x, c.y]) {
                    return Err(ToolError(format!("charge at ({}, {}) is outside the world", n(c.x), n(c.y))));
                }
                poles.push(Charge { x: c.x * scale, y: c.y * scale, q: c.q * 1e-9 });
                pole_w.push([c.x, c.y]);
            }
        } else {
            for wr in &wires {
                if !inside_world([wr.x, wr.y]) || !wr.i.is_finite() || wr.i == 0.0 {
                    return Err(ToolError("each wire needs a position inside the world and a non-zero current i (A)".into()));
                }
                wire_si.push(Wire { x: wr.x * scale, y: wr.y * scale, i: wr.i });
            }
            for m in &magnets {
                let len = m.length.unwrap_or(0.12 * xw);
                let g = m.strength.unwrap_or(100.0);
                check_pos(len, "magnet length")?;
                check_pos(g, "magnet strength")?;
                let (sn, cs) = m.angle.unwrap_or(0.0).to_radians().sin_cos();
                let (np, sp) = ([m.x + 0.425 * len * cs, m.y + 0.425 * len * sn], [m.x - 0.425 * len * cs, m.y - 0.425 * len * sn]);
                if !inside_world(np) || !inside_world(sp) {
                    return Err(ToolError("a magnet does not fit in the world".into()));
                }
                poles.push(Charge { x: np[0] * scale, y: np[1] * scale, q: g });
                poles.push(Charge { x: sp[0] * scale, y: sp[1] * scale, q: -g });
                pole_w.push(np);
                pole_w.push(sp);
            }
        }
        let field_si = |p_w: [f64; 2]| -> [f64; 2] {
            let p = [p_w[0] * scale, p_w[1] * scale];
            if mode_b {
                b_at(&poles, &wire_si, p)
            } else {
                e_at(&poles, p)
            }
        };
        let px = 1.0 / w.sx; // world units per pixel
        let look = is_25d(&w, &a.style)?;
        let mut plate_ids: Vec<String> = vec![];
        if look {
            put_plate(d, &format!("{id}_plate"), &wid, &w, start, &mut plate_ids)?;
        }
        let mut add = |d: &mut crate::session::Doc, v: Value, fade: bool| -> Result<()> {
            let oid = v["id"].as_str().unwrap_or_default().to_string();
            fresh_check(d, &oid)?;
            put(d, v);
            reveal(d, &oid, start, 0.8, fade);
            created.push(oid);
            Ok(())
        };
        // ---- potential map (drawn first, underneath)
        let mut ncells = 0usize;
        if want_pot {
            let prow = ((pcols as f64 * rh / rw).round() as usize).clamp(2, 24);
            let (dx, dy) = (rw / pcols as f64, rh / prow as f64);
            let qmax = poles.iter().map(|c| c.q.abs()).fold(0.0, f64::max);
            let vclamp = K * qmax / (0.12 * span * scale);
            for j in 0..prow {
                for i in 0..pcols {
                    let (x0, y0) = (reg[0] + i as f64 * dx, reg[1] + j as f64 * dy);
                    let v = v_at(&poles, [(x0 + dx / 2.0) * scale, (y0 + dy / 2.0) * scale]);
                    let col = potential_colour(v / vclamp);
                    let ob = json!({"id": format!("{id}_v{ncells}"), "label": "potential cell", "type": "polygon", "on": wid, "closed": true, "color": col, "width": 0, "fill": col, "fill_opacity": 0.6,
                        "points": [[n(x0), n(y0)], [n(x0 + dx), n(y0)], [n(x0 + dx), n(y0 + dy)], [n(x0), n(y0 + dy)]]});
                    add(d, ob, true)?;
                    ncells += 1;
                }
            }
        }
        // ---- arrow grid
        let mut narrows = 0usize;
        if want_arrows {
            let rows = ((cols as f64 * rh / rw).round() as usize).clamp(2, 24);
            let (dx, dy) = (rw / cols as f64, rh / rows as f64);
            let cell = dx.min(dy);
            let mut items: Vec<([f64; 2], [f64; 2], f64)> = vec![];
            for j in 0..rows {
                for i in 0..cols {
                    let p = [reg[0] + (i as f64 + 0.5) * dx, reg[1] + (j as f64 + 0.5) * dy];
                    let near = pole_w.iter().any(|c| (p[0] - c[0]).hypot(p[1] - c[1]) < 0.55 * cell) || wires.iter().any(|wr| (p[0] - wr.x).hypot(p[1] - wr.y) < 0.55 * cell);
                    let f = field_si(p);
                    let m = mag(f);
                    if near || !(m > 0.0 && m.is_finite()) {
                        continue;
                    }
                    items.push((p, [f[0] / m, f[1] / m], m.log10()));
                }
            }
            let mut logs: Vec<f64> = items.iter().map(|x| x.2).collect();
            logs.sort_by(|p, q| p.partial_cmp(q).unwrap());
            if !logs.is_empty() {
                let (lo, hi) = (logs[logs.len() / 20], logs[logs.len() - 1 - logs.len() / 20]);
                for (k, (p, u, lg)) in items.iter().enumerate() {
                    let t = if hi > lo { ((lg - lo) / (hi - lo)).clamp(0.0, 1.0) } else { 0.5 };
                    let l = cell * (0.35 + 0.5 * t);
                    let (f, g) = ([p[0] - 0.5 * l * u[0], p[1] - 0.5 * l * u[1]], [p[0] + 0.5 * l * u[0], p[1] + 0.5 * l * u[1]]);
                    let mut ob = seg_obj(&format!("{id}_a{k}"), &wid, [n(f[0]), n(f[1])], [n(g[0]), n(g[1])], &magnitude_colour(t), 3.0, true);
                    ob["label"] = json!("field arrow");
                    add(d, ob, false)?;
                    narrows += 1;
                }
            }
        }
        // ---- field lines
        let mut line_counts: Vec<usize> = vec![];
        if want_lines {
            let r0 = (0.03 * span).max(20.0 * px);
            let mut seeds: Vec<Seed> = vec![];
            if !mode_b {
                for (g, c) in pole_w.iter().enumerate() {
                    let sign = if poles[g].q > 0.0 { 1.0 } else { -1.0 };
                    for k in 0..nl {
                        let th = std::f64::consts::TAU * k as f64 / nl as f64;
                        seeds.push(Seed { from: [c[0] + r0 * th.cos(), c[1] + r0 * th.sin()], sign, group: g, closed: false });
                    }
                }
            } else {
                for (g, c) in pole_w.iter().enumerate() {
                    let sign = if poles[g].q > 0.0 { 1.0 } else { -1.0 };
                    for k in 0..nl {
                        let th = std::f64::consts::TAU * k as f64 / nl as f64;
                        seeds.push(Seed { from: [c[0] + r0 * th.cos(), c[1] + r0 * th.sin()], sign, group: g, closed: false });
                    }
                }
                for (gi, wr) in wires.iter().enumerate() {
                    let g = pole_w.len() + gi;
                    for k in 0..nl {
                        let r = (1.4 + 0.9 * k as f64) * r0;
                        seeds.push(Seed { from: [wr.x + r, wr.y], sign: wr.i.signum(), group: g, closed: true });
                    }
                }
            }
            let ngroups = pole_w.len() + if mode_b { wires.len() } else { 0 };
            line_counts = vec![0; ngroups];
            let ds = 0.01 * rw.hypot(rh);
            let dir = |p: [f64; 2]| field_si(p);
            let mut per: Vec<usize> = vec![0; ngroups];
            for sd in &seeds {
                let sinks: Vec<[f64; 2]> = pole_w.iter().enumerate().filter(|(i, _)| *i != sd.group).map(|(_, c)| *c).collect();
                let stop_r = (1.2 * r0).max(1.5 * ds);
                let mut raw = trace_line(&dir, sd.from, sd.sign, ds, 1200, reg, &sinks, stop_r, sd.closed);
                if a.probe.is_some() {
                    // keep the lines out of the probe readout at the top-left
                    let (rx, ry) = (w.x[0] + 440.0 * px, w.y[1] - 62.0 / w.sy);
                    if let Some(cut) = raw.iter().position(|p| p[0] < rx && p[1] > ry) {
                        raw.truncate(cut);
                    }
                }
                if raw.len() < 3 {
                    continue;
                }
                let k = per[sd.group];
                per[sd.group] += 1;
                line_counts[sd.group] += 1;
                let lid = format!("{id}_ln{}_{k}", sd.group);
                let col = if sd.sign > 0.0 { C_FORCE } else { C_VEL };
                let pts = thin(&raw, 90);
                add(d, json!({"id": lid, "label": "field line", "type": "polyline", "on": wid, "closed": false, "color": col, "width": 2, "points": pts.iter().map(|p| pt(*p)).collect::<Vec<_>>()}), false)?;
                if look {
                    set_style(d, &lid, glow_style(col, 8.0, 0.75));
                }
                let (mid, u) = point_at(&raw, 0.5 * path_len(&raw));
                let la = 0.045 * span;
                let ud = [sd.sign * u[0], sd.sign * u[1]];
                let (f, g) = ([mid[0] - 0.5 * la * ud[0], mid[1] - 0.5 * la * ud[1]], [mid[0] + 0.5 * la * ud[0], mid[1] + 0.5 * la * ud[1]]);
                let mut ob = seg_obj(&format!("{id}_la{}_{k}", sd.group), &wid, [n(f[0]), n(f[1])], [n(g[0]), n(g[1])], col, 3.0, true);
                ob["label"] = json!("field line arrow");
                add(d, ob, false)?;
            }
        }
        // ---- equipotential rings around each charge
        let mut nrings = 0usize;
        if ncont > 0 && !mode_b {
            let qmax = poles.iter().map(|c| c.q.abs()).fold(0.0, f64::max);
            for (g, c) in pole_w.iter().enumerate() {
                let sg = poles[g].q.signum();
                for j in 1..=ncont {
                    let level = K * qmax / (0.07 * span * j as f64 * scale); // |V|, same values for every charge
                    let gf = |r: f64, th: f64| sg * v_at(&poles, [(c[0] + r * th.cos()) * scale, (c[1] + r * th.sin()) * scale]);
                    let mut ring: Vec<[f64; 2]> = vec![];
                    let mut ok = true;
                    for k in 0..48 {
                        let th = std::f64::consts::TAU * k as f64 / 48.0;
                        let mut r = 0.01 * span;
                        if gf(r, th) <= level {
                            ok = false;
                            break;
                        }
                        let mut found = None;
                        while r < span {
                            let r2 = r * 1.03;
                            let p2 = [c[0] + r2 * th.cos(), c[1] + r2 * th.sin()];
                            if p2[0] < reg[0] || p2[0] > reg[2] || p2[1] < reg[1] || p2[1] > reg[3] {
                                break;
                            }
                            if gf(r2, th) <= level {
                                let (mut lo, mut hi) = (r, r2);
                                for _ in 0..40 {
                                    let mid = 0.5 * (lo + hi);
                                    if gf(mid, th) > level {
                                        lo = mid;
                                    } else {
                                        hi = mid;
                                    }
                                }
                                found = Some(0.5 * (lo + hi));
                                break;
                            }
                            r = r2;
                        }
                        match found {
                            Some(r) => ring.push([c[0] + r * th.cos(), c[1] + r * th.sin()]),
                            None => {
                                ok = false;
                                break;
                            }
                        }
                    }
                    if !ok || ring.iter().any(|p| pole_w.iter().enumerate().any(|(i, o)| i != g && (p[0] - o[0]).hypot(p[1] - o[1]) < 0.02 * span)) {
                        continue;
                    }
                    let oid = format!("{id}_eq{g}_{j}");
                    let col = if sg > 0.0 { "#ff9e9e" } else { "#8fd0ff" };
                    add(d, json!({"id": oid, "label": "equipotential", "type": "polyline", "on": wid, "closed": true, "color": col, "width": 2, "dash": [6, 5], "points": ring.iter().map(|p| pt(*p)).collect::<Vec<_>>()}), false)?;
                    let rl = ring.iter().cloned().fold(ring[0], |m, p| if p[0] > m[0] { p } else { m });
                    add(d, text_obj(&format!("{id}_eqt{g}_{j}"), &wid, &format!("{} V", sci(sg * level)), [n(rl[0] + 4.0 * px), n(rl[1] + 12.0 * px)], 16.0, col, "left"), true)?;
                    nrings += 1;
                }
            }
        }
        // ---- sources
        for (g, c) in pole_w.iter().enumerate() {
            if mode_b {
                continue;
            }
            let pos = poles[g].q > 0.0;
            let col = if pos { "#ff6b6b" } else { "#58c4dd" };
            add(d, json!({"id": format!("{id}_c{g}"), "label": if pos { "positive charge" } else { "negative charge" }, "type": "point", "on": wid, "x": n(c[0]), "y": n(c[1]), "radius": 15, "color": col}), true)?;
            if look {
                lit_point(d, &format!("{id}_c{g}"), col);
            }
            add(d, text_obj(&format!("{id}_cs{g}"), &wid, if pos { "+" } else { "-" }, [n(c[0]), n(c[1] - 9.0 * px)], 28.0, "#0b0f14", "center"), true)?;
            add(d, text_obj(&format!("{id}_cq{g}"), &wid, &format!("{}{} nC", if pos { "+" } else { "" }, sci(ch[g].q)), [n(c[0]), n(c[1] + 30.0 * px)], 20.0, C_TEXT, "center"), true)?;
        }
        if mode_b {
            for (mi, m) in magnets.iter().enumerate() {
                let len = m.length.unwrap_or(0.12 * xw);
                let (sn, cs) = m.angle.unwrap_or(0.0).to_radians().sin_cos();
                let hw = 0.16 * len;
                let corner = |u: f64, v: f64| [m.x + u * cs - v * sn, m.y + u * sn + v * cs];
                let half = |name: &str, u0: f64, u1: f64, col: &str| json!({"id": format!("{id}_m{mi}{name}"), "label": format!("magnet {name}"), "type": "polygon", "on": wid, "closed": true, "color": col, "width": 2, "fill": col, "fill_opacity": 0.7,
                    "points": [pt(corner(u0, -hw)), pt(corner(u1, -hw)), pt(corner(u1, hw)), pt(corner(u0, hw))]});
                add(d, half("n", 0.0, len / 2.0, "#ef4444"), true)?;
                add(d, half("s", -len / 2.0, 0.0, "#3b82f6"), true)?;
                if look {
                    for nm in ["n", "s"] {
                        set_style(d, &format!("{id}_m{mi}{nm}"), box_style());
                    }
                }
                let np = corner(0.25 * len, 0.0);
                let spt = corner(-0.25 * len, 0.0);
                add(d, text_obj(&format!("{id}_mn{mi}"), &wid, "N", [n(np[0]), n(np[1] - 9.0 * px)], 24.0, "#ffffff", "center"), true)?;
                add(d, text_obj(&format!("{id}_ms{mi}"), &wid, "S", [n(spt[0]), n(spt[1] - 9.0 * px)], 24.0, "#ffffff", "center"), true)?;
            }
            for (gi, wr) in wires.iter().enumerate() {
                add(d, json!({"id": format!("{id}_w{gi}"), "label": "wire", "type": "point", "on": wid, "x": n(wr.x), "y": n(wr.y), "radius": 12, "color": C_BODY}), true)?;
                if look {
                    lit_point(d, &format!("{id}_w{gi}"), C_BODY);
                }
                add(d, text_obj(&format!("{id}_wt{gi}"), &wid, &format!("I = {} A ({})", sci(wr.i.abs()), if wr.i > 0.0 { "out of screen" } else { "into screen" }), [n(wr.x), n(wr.y - 30.0 * px)], 18.0, C_TEXT, "center"), true)?;
            }
        }
        // ---- probe
        let mut probe_data = Value::Null;
        if let Some(pp) = a.probe {
            if !inside_world(pp) {
                return Err(ToolError(format!("probe ({}, {}) is outside the world", n(pp[0]), n(pp[1]))));
            }
            if pole_w.iter().any(|c| (c[0] - pp[0]).hypot(c[1] - pp[1]) < 1e-9) {
                return Err(ToolError("the probe sits exactly on a charge or pole (the field is infinite there)".into()));
            }
            let f = field_si(pp);
            let m = mag(f);
            add(d, json!({"id": format!("{id}_probe"), "label": "probe", "type": "point", "on": wid, "x": n(pp[0]), "y": n(pp[1]), "radius": 7, "color": C_BODY}), true)?;
            if look {
                lit_point(d, &format!("{id}_probe"), C_BODY);
            }
            let top = w.y[1] - 24.0 * px;
            let lx = w.x[0] + 12.0 * px;
            if mode_b {
                add(d, text_obj(&format!("{id}_b"), &wid, &format!("B = {} T at {} deg", sci(m), n(angle_deg(f))), [n(lx), n(top)], 24.0, C_VEL, "left"), true)?;
                probe_data = json!({"x": pp[0], "y": pp[1], "b_t": m, "b_vec_t": f, "direction_deg": angle_deg(f)});
            } else {
                let v = v_at(&poles, [pp[0] * scale, pp[1] * scale]);
                add(d, text_obj(&format!("{id}_e"), &wid, &format!("E = {} N/C at {} deg", sci(m), n(angle_deg(f))), [n(lx), n(top)], 24.0, C_FORCE, "left"), true)?;
                add(d, text_obj(&format!("{id}_v"), &wid, &format!("V = {} V", sci(v)), [n(lx), n(top - 32.0 * px)], 24.0, C_VEL, "left"), true)?;
                probe_data = json!({"x": pp[0], "y": pp[1], "e_n_per_c": m, "e_vec": f, "direction_deg": angle_deg(f), "v_volts": v});
            }
        }
        if created.len() > 400 {
            return Err(ToolError(format!("{} objects is too many (limit 400): lower `grid`, `potential_grid`, `lines_per_charge` or `contours`", created.len())));
        }
        data = json!({"id": id, "field": if mode_b { "B" } else { "E" }, "scale_m_per_unit": scale, "n_charges": ch.len(), "n_arrows": narrows, "n_cells": ncells, "n_rings": nrings,
            "lines_per_source": line_counts, "n_objects": created.len(), "probe": probe_data, "region": reg, "start": start, "end": r3(t_end)});
        created.extend(plate_ids);
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, t_end);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    let summary = format!("field `{id}`: {} with {} objects", if mode_b { "B field" } else { "E field" }, created.len());
    Ok(Outcome::new(summary).created(created).data(data))
}
