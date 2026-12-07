//! Physics toolset, part 3: `phys_free_body` (block on a flat or inclined plane with labelled forces and
//! a net-force arrow) and `phys_energy_bars` (KE / PE / total bars driven by expressions of the motion).
use super::build::n;
use super::look25;
use super::physics::*;
use super::physics_look::{parse_style, slab_style, P_SHADOW};
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::scene::var_names;

use crate::session::{Doc, Session};
use crate::tool;
use crate::types::{check_expr, Coord};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

/// Label collision rule: boxes are `[x0, x1, y0, y1]` in the frame's px (y up). While the new label (width from the text,
/// height ~1.2 x size, baseline at `y`) overlaps a placed one it moves 4 px past it, away from the centre (down if y < 0), then it is recorded.
/// Returns the final y.
pub fn nudge_label(boxes: &mut Vec<[f64; 4]>, x: f64, mut y: f64, text: &str, size: f64, align: &str) -> f64 {
    let size = (size * LABEL_SCALE).round();
    let w = prayog_core::text::text_width(text, size as f32) as f64;
    let (x0, x1) = match align {
        "left" => (x, x + w),
        "right" => (x - w, x),
        _ => (x - w / 2.0, x + w / 2.0),
    };
    let h = 1.2 * size;
    let dir = if y >= 0.0 { 1.0 } else { -1.0 };
    for _ in 0..8 {
        let hit = boxes.iter().find(|b| x0 < b[1] && x1 > b[0] && y < b[3] && y + h > b[2]).copied();
        match hit {
            Some(b) => y = if dir > 0.0 { b[3] + 4.0 } else { b[2] - 4.0 - h },
            None => break,
        }
    }
    boxes.push([x0, x1, y, y + h]);
    y
}

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!("phys_free_body", "physics", 2, "A free-body diagram: a block on a flat or inclined plane with labelled weight, normal, friction and applied forces, plus the net-force arrow. Returns every force and the acceleration.", FreeBodyArgs, r#"{"mass":2,"angle":30,"mu":0.2,"id":"fbd"}"#, phys_free_body),
        tool!("phys_energy_bars", "physics", 2, "KE / PE / total energy bars whose heights are expressions of the motion's trackers (give ke and pe, or mass + speed + height). Axes in joules.", EnergyBarsArgs, r#"{"id":"eb","mass":1,"speed":"sqrt(2*9.81*(2-y))","height":"y","e_max":25}"#, phys_energy_bars),
    ]
}

// ---------------------------------------------------------------- phys_energy_bars

pub struct EnergySpec {
    pub id: String,
    pub ke: String,
    pub pe: String,
    pub e_max: f64,
    /// Lowest energy shown (0 = bars cannot go negative; below 0 the bars are signed).
    pub e_min: f64,
    pub rect: Option<[f64; 4]>,
    pub start: f64,
    /// Extra bars between PE and the total: (label, energy expression, colour).
    pub extra: Vec<(String, String, String)>,
    /// Draw the total bar (KE + PE + extras).
    pub total: bool,
    /// 2.5D look: extruded, shaded bars with a base shadow.
    pub look: bool,
}

/// Axes plus three bars. Returns the ids created.
pub fn build_energy_bars(d: &mut Doc, e: &EnergySpec) -> Result<Vec<String>> {
    let id = &e.id;
    check_pos(e.e_max, "e_max")?;
    if e.e_min > 0.0 {
        return Err(ToolError("e_min must be 0 or negative".into()));
    }
    let span = e.e_max - e.e_min;
    fresh_check(d, id)?;
    let vars = var_names(&d.scene);
    check_expr(&e.ke, &vars)?;
    check_expr(&e.pe, &vars)?;
    let vw = d.scene.pointer("/viewport/w").and_then(Value::as_f64).unwrap_or(1280.0);
    let nb = 2 + e.extra.len() + usize::from(e.total);
    for (_, ex, _) in &e.extra {
        check_expr(ex, &vars)?;
    }
    let wdt = 220.0 + 70.0 * (nb as f64 - 3.0).max(0.0);
    let rect = e.rect.unwrap_or([vw - 50.0 - wdt, 130.0, wdt, 300.0]);
    put(d, json!({"id": id, "label": "Energy", "type": "axes", "x_range": [0, nb, 1], "y_range": [r6(e.e_min), r6(e.e_max), r6(nice_step(span / 5.0))],
        "rect": rect, "show": true, "show_x_axis": false, "tick_format": "decimal"}));
    reveal(d, id, e.start, 0.6, false);
    let mut created = vec![id.clone()];
    let mut parts: Vec<(String, String, String, String)> = vec![("ke".into(), "KE".into(), e.ke.clone(), C_VEL.into()), ("pe".into(), "PE".into(), e.pe.clone(), C_FORCE.into())];
    for (k, (lab, ex, col)) in e.extra.iter().enumerate() {
        parts.push((format!("x{}", k + 1), lab.clone(), ex.clone(), col.clone()));
    }
    if e.total {
        let sum = e.extra.iter().fold(format!("({})+({})", e.ke, e.pe), |acc, (_, ex, _)| format!("{acc}+({ex})"));
        parts.push(("tot".into(), "E total".into(), sum, C_ACC.into()));
    }
    for (i, (suffix, lab, top, col)) in parts.iter().enumerate() {
        let (bid, lid) = (format!("{id}_{suffix}"), format!("{id}_{suffix}_lbl"));
        fresh_check(d, &bid)?;
        fresh_check(d, &lid)?;
        let (x0, x1) = (i as f64 + 0.15, i as f64 + 0.85);
        let top = if e.e_min < 0.0 { format!("max({},{top})", n(e.e_min)) } else { format!("max(0,{top})") };
        if e.look {
            // an extruded bar: base shadow and side face behind, a lit gradient front, a bright cap on top (not for signed bars)
            let (sxp, syp) = (rect[2] / nb as f64, rect[3] / span);
            let (dx, dy) = (look25::OBL_DX * 16.0 / sxp, look25::OBL_DY * 16.0 / syp);
            let (shid, sdid, cpid) = (format!("{bid}_shadow"), format!("{bid}_side"), format!("{bid}_cap"));
            for i2 in [&shid, &sdid, &cpid] {
                fresh_check(d, i2)?;
            }
            let ell = look25::ellipse_pts(i as f64 + 0.5 + 0.6 * dx, 0.5 * dy, 0.5 * (x1 - x0) + dx, 7.0 / syp, 32);
            put(d, look25::poly(&shid, "bar shadow", id, &ell, P_SHADOW, 0.5, json!({"shadow": {"dx": 0, "dy": 0, "blur": 10, "color": P_SHADOW, "opacity": 0.5}})));
            let side = vec![[n(x1), "0".into()], [n(x1 + dx), n(dy)], [n(x1 + dx), format!("({top})+{}", n(dy))], [n(x1), top.clone()]];
            put(d, json!({"id": sdid, "label": format!("{lab} bar side"), "type": "polygon", "on": id, "closed": true, "color": look25::shade(col, -0.45), "width": 0, "fill": look25::shade(col, -0.45), "fill_opacity": 1.0, "points": side}));
            put(d, json!({"id": bid, "label": format!("{lab} bar"), "type": "polygon", "on": id, "closed": true, "color": look25::shade(col, 0.35), "width": 1.2, "fill": col, "fill_opacity": 1.0,
                "points": [[n(x0), "0"], [n(x1), "0"], [n(x1), top.clone()], [n(x0), top.clone()]],
                "style": {"gradient": {"kind": "linear", "angle": 90, "stops": [look25::shade(col, 0.28), look25::shade(col, -0.22)]}, "highlight": {"color": "#ffffff", "opacity": 0.3, "width": 1.5}}}));
            created.extend([shid.clone(), sdid.clone()]);
            reveal(d, &shid, e.start + 0.3, 0.4, true);
            reveal(d, &sdid, e.start + 0.3, 0.4, true);
            if e.e_min >= 0.0 {
                let cap = vec![[n(x0), top.clone()], [n(x1), top.clone()], [n(x1 + dx), format!("({top})+{}", n(dy))], [n(x0 + dx), format!("({top})+{}", n(dy))]];
                put(d, json!({"id": cpid, "label": format!("{lab} bar top"), "type": "polygon", "on": id, "closed": true, "color": look25::shade(col, 0.5), "width": 0, "fill": look25::shade(col, 0.45), "fill_opacity": 1.0, "points": cap}));
                reveal(d, &cpid, e.start + 0.3, 0.4, true);
                created.push(cpid);
            }
        } else {
            put(d, json!({"id": bid, "label": format!("{lab} bar"), "type": "polygon", "on": id, "closed": true, "color": col, "width": 2, "fill": col, "fill_opacity": 0.55,
                "points": [[n(x0), "0"], [n(x1), "0"], [n(x1), top], [n(x0), top]]}));
        }
        put(d, text_obj(&lid, id, lab, [n(i as f64 + 0.5), n(e.e_min - 0.07 * span)], 20.0, col, "center"));
        reveal(d, &bid, e.start + 0.3, 0.4, true);
        reveal(d, &lid, e.start + 0.3, 0.4, false);
        created.extend([bid, lid]);
    }
    if e.e_min < 0.0 {
        // bars can go below zero: draw the zero line across the plot so they visibly start from it
        let zl = format!("{id}_zero");
        fresh_check(d, &zl)?;
        put(d, seg_obj(&zl, id, ["0".into(), "0".into()], [n(nb as f64), "0".into()], C_MUTED, 2.5, false));
        reveal(d, &zl, e.start + 0.3, 0.4, false);
        created.push(zl);
    }
    let yl = format!("{id}_ylab");
    fresh_check(d, &yl)?;
    put(d, text_obj(&yl, id, "E (J)", ["0.1".into(), n(e.e_max + 0.08 * span)], 20.0, C_MUTED, "left"));
    reveal(d, &yl, e.start + 0.3, 0.4, false);
    created.push(yl);
    Ok(created)
}

/// One additional energy bar.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExtraBar {
    /// Short label under the bar (keep it under 8 characters), e.g. `Heat`.
    pub label: String,
    /// Energy in joules: an expression of trackers.
    pub value: String,
    /// Palette role or hex (default orange).
    pub color: Option<String>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EnergyBarsArgs {
    /// Id of the bars axes (default `ebars`).
    pub id: Option<String>,
    /// Kinetic energy in joules: an expression of trackers. Or give `mass` and `speed`.
    pub ke: Option<String>,
    /// Potential energy in joules: an expression of trackers. Or give `mass` and `height`.
    pub pe: Option<String>,
    /// Mass in kg (with `speed` / `height`).
    pub mass: Option<f64>,
    /// Speed in m/s: expression of trackers; KE = 1/2 m v^2.
    pub speed: Option<Coord>,
    /// Height in m: expression of trackers; PE = m g h.
    pub height: Option<Coord>,
    /// Gravity in m/s^2 (default: the world's `g`, else 9.81).
    pub g: Option<f64>,
    /// Extra bars between PE and the total, e.g. heat made by friction: `[{"label":"Heat","value":"f*s","color":"#ffb74d"}]`. `value` is an energy in joules (expression of trackers). The total bar includes them.
    pub extra: Option<Vec<ExtraBar>>,
    /// Draw the total bar (default true).
    pub total: Option<bool>,
    /// Full-scale energy in joules (default: 1.15 x the total at the starting values).
    pub e_max: Option<f64>,
    /// Lowest energy on the axis in joules, 0 or negative (default 0: bars are clamped at zero). Give a negative value to show negative potential energy such as -GMm/r.
    pub e_min: Option<f64>,
    /// Let the bars go negative (default: true when `e_min` is below 0, else false). Draws the zero line across the plot; with no `e_min` the axis runs from -e_max to e_max, and `e_max` defaults to 1.15 x the largest of |KE|, |PE| and |total| at the start (so a bound orbit's negative PE and total fit).
    pub allow_negative: Option<bool>,
    /// `[x, y, w, h]` of the axes (default: right side of the viewport).
    pub rect: Option<[f64; 4]>,
    /// Look: `2.5d` (default; inherits the world's `style`) draws extruded, shaded bars (gradient front, side face, bright cap) with a shadow at their base; `flat` draws plain translucent bars.
    pub style: Option<String>,
    /// Reveal time (default: end of the timeline).
    pub start: Option<f64>,
}

fn phys_energy_bars(s: &mut Session, a: EnergyBarsArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "ebars".into());
    let mut data = json!({});
    let created = s.edit(|d| {
        let g = gval(d, a.g);
        let ke = match (&a.ke, a.mass, &a.speed) {
            (Some(k), _, _) => k.clone(),
            (None, Some(m), Some(v)) => {
                check_pos(m, "mass")?;
                format!("{}*({})^2", n(0.5 * m), expr_of(d, v)?)
            }
            _ => return Err(ToolError("give `ke`, or `mass` and `speed`".into())),
        };
        let pe = match (&a.pe, a.mass, &a.height) {
            (Some(p), _, _) => p.clone(),
            (None, Some(m), Some(h)) => {
                check_pos(m, "mass")?;
                format!("{}*({})", n(m * g), expr_of(d, h)?)
            }
            _ => return Err(ToolError("give `pe`, or `mass` and `height`".into())),
        };
        let mut extra = vec![];
        for x in a.extra.iter().flatten() {
            extra.push((x.label.clone(), x.value.clone(), color_of(&x.color, d, "#ffb74d")?));
        }
        let x0: f64 = extra.iter().map(|(_, ex, _)| eval0(d, ex).unwrap_or(0.0)).sum();
        let (k0, p0) = (eval0(d, &ke), eval0(d, &pe));
        let signed = a.allow_negative.unwrap_or(a.e_min.is_some_and(|m| m < 0.0));
        let e_max = match (a.e_max, k0, p0) {
            (Some(e), _, _) => e,
            (None, Some(k), Some(p)) if signed && (k + p + x0).abs().max(k.abs()).max(p.abs()) > 0.0 => 1.15 * (k + p + x0).abs().max(k.abs()).max(p.abs()),
            (None, Some(k), Some(p)) if k + p + x0 > 0.0 => 1.15 * (k + p + x0),
            _ => return Err(ToolError("e_max (full-scale energy in joules) is needed: the energy at the starting values could not be computed".into())),
        };
        let start = default_start(d, a.start);
        let look = parse_style(&a.style)?.unwrap_or_else(|| get_world(d, "world").map_or(true, |w| w.style25));
        let created = build_energy_bars(d, &EnergySpec { id: id.clone(), ke: ke.clone(), pe: pe.clone(), e_max, e_min: if signed { a.e_min.unwrap_or(-e_max) } else { a.e_min.unwrap_or(0.0) }, rect: a.rect, start, extra, total: a.total.unwrap_or(true), look })?;
        data = json!({"ke_expr": ke, "pe_expr": pe, "e_max": r6(e_max), "ke0": k0.map(r6), "pe0": p0.map(r6), "total0": k0.zip(p0).map(|(k, p)| r6(k + p + x0))});
        Ok(created)
    })?;
    Ok(Outcome::new(format!("energy bars `{id}`")).created(created).data(data))
}

// ---------------------------------------------------------------- phys_free_body

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FreeBodyArgs {
    /// Id prefix of the diagram (default `fbd`).
    pub id: Option<String>,
    /// Mass in kg.
    pub mass: f64,
    /// Incline angle in degrees (0 = flat; default 0; up to 80).
    pub angle: Option<f64>,
    /// Friction coefficient (static = kinetic; default 0 = frictionless).
    pub mu: Option<f64>,
    /// Applied force in newtons along the plane, up the slope (or to the right when flat). Default 0.
    pub applied: Option<f64>,
    /// Gravity in m/s^2 (default: the world's `g`, else 9.81).
    pub g: Option<f64>,
    /// Centre of the block in scene units `[x, y]` (y down; default the middle of the canvas).
    pub at: Option<[f64; 2]>,
    /// Side of the block in scene pixels (default 64). Arrows, labels and the sliding scale (1 block side = 1 m) grow with it, so `size: 150` fills the frame.
    pub size: Option<f64>,
    /// Arrow pixels per newton (default: the weight arrow is 90 px long outside the block).
    pub scale: Option<f64>,
    /// Also draw the dashed components of the weight along and across the plane (default false).
    pub components: Option<bool>,
    /// Look: `2.5d` (default; inherits the world's `style`) draws a lit gradient block with a contact shadow, depth faces, a lit surface and glowing, shadowed force arrows; `flat` draws the plain outlines.
    pub style: Option<String>,
    /// Reveal time (default: end of the timeline); each force follows 0.5 s after the previous one.
    pub start: Option<f64>,
    /// Seconds of sliding to animate once the forces are drawn (only if the block does slide). The block and its arrows move down (or up) the slope with s = a t^2 / 2, so friction visibly shortens the run; the tracker `<id>_t` counts physical seconds. Default: no sliding.
    pub slide: Option<f64>,
    /// Seconds the whole diagram lasts on screen, from `start` to the end (default: as long as the forces and any slide take). With a slide, the slide is played in the time left after the forces are drawn; without one the finished diagram is held until then.
    pub duration: Option<f64>,
    /// Fade every object this tool created out over 0.45 s, ending when the diagram ends (default false).
    pub fade_out: Option<bool>,
    /// Show the whole diagram (ground, block, every force) at `start` in one 0.05 s fade instead of building it up piece by piece (default false). Use it to start a lesson on a full picture, or to cross-fade into the next diagram without an empty frame.
    pub instant: Option<bool>,
}

/// Wide, faint copy of an arrow drawn behind it: a soft glow.
fn glow_arrow(id: &str, ax: &str, from: [String; 2], to: [String; 2], col: &str) -> Value {
    let mut o = seg_obj(id, ax, from, to, col, 12.0, false);
    o["opacity"] = json!("0.22");
    o
}

fn fmt_n(v: f64) -> String {
    let r = (v * 100.0).round() / 100.0;
    format!("{}", if r == 0.0 { 0.0 } else { r })
}

fn phys_free_body(s: &mut Session, a: FreeBodyArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "fbd".into());
    check_pos(a.mass, "mass")?;
    let ang = a.angle.unwrap_or(0.0);
    if !(0.0..=80.0).contains(&ang) {
        return Err(ToolError("angle is in degrees from 0 (flat) to 80".into()));
    }
    let mu = a.mu.unwrap_or(0.0);
    let fa = a.applied.unwrap_or(0.0);
    if !(mu >= 0.0 && mu.is_finite()) {
        return Err(ToolError("mu must be >= 0".into()));
    }
    if !fa.is_finite() {
        return Err(ToolError("applied must be a finite number of newtons".into()));
    }
    let sz = a.size.unwrap_or(64.0);
    if !(16.0..=300.0).contains(&sz) {
        return Err(ToolError("size is the block side in pixels, 16 to 300".into()));
    }
    let f = sz / 64.0;
    if let Some(t) = a.slide {
        check_pos(t, "slide")?;
    }
    if let Some(dd) = a.duration {
        check_pos(dd, "duration")?;
    }
    let mut data = json!({});
    let mut created = vec![];
    s.edit(|d| {
        let g = gval(d, a.g);
        check_pos(g, "g")?;
        let look = parse_style(&a.style)?.unwrap_or_else(|| get_world(d, "world").map_or(true, |w| w.style25));
        let al = ang.to_radians();
        let m = a.mass;
        let weight = m * g;
        // normal force balances the weight component into the plane (the applied force is parallel to it)
        let normal = weight * al.cos();
        // tendency along +u (up the plane): applied minus the weight component down the plane
        let tau = fa - weight * al.sin();
        let f_u = -tau.signum() * tau.abs().min(mu * normal);
        let net_u = tau + f_u;
        let sliding = net_u.abs() > 1e-9;
        let accel = net_u / m;
        // the slope is drawn long (up to 760 px) so the diagram fills the frame; the block stays 64 px (= 1 m).
        // Vertically the slope spans at most +-208 px about `at`, and the default `at` sits so that the slope plus the
        // weight arrow below its foot stay between the title and the caption.
        let ext = (380.0f64).min(208.0 / al.sin().max(1e-6)).min(500.0 / al.cos().max(1e-6));
        let half_h = ext * al.sin();
        // default: the weight arrow is 90 px, but the longest force arrow never exceeds 300 px
        let fmax = weight.max(normal).max(fa.abs()).max(f_u.abs()).max(net_u.abs());
        let k = a.scale.unwrap_or_else(|| (90.0 * f / weight).min(300.0 * f.sqrt() / fmax));
        let (u, nn) = ([al.cos(), al.sin()], [-al.sin(), al.cos()]);
        let at = a.at.unwrap_or([640.0, (300.0 + 0.5 * (208.0 - half_h)).round()]);
        let (aw, ah) = (460.0 * f.max(1.0), 300.0 * f.max(1.0));
        // sliding: every moving part is shifted along the plane by c * t^2 (px, signed along +u)
        let trk = format!("{id}_t");
        let slide_t = a.slide.filter(|_| sliding);
        // world scale while sliding: the 64 px block is 1 m wide, so the slope (up to 760 px) is up to about 11.9 m long. The block starts
        // 100 px up-run (so it has room) and the slide stops at the slope's foot (or top): the physical time is capped
        // by the room left, and the video is slowed down to `slide` seconds (max 4 s) if it is.
        let pxm = sz;
        let sgn = if accel < 0.0 { -1.0 } else { 1.0 };
        let off = -sgn * ext * 0.4167;
        let room_m = ext * 1.1667 / pxm;
        let t_foot = if sliding { (2.0 * room_m / accel.abs().max(1e-12)).sqrt() } else { 0.0 };
        let phys_t = slide_t.map(|tt| tt.min(t_foot));
        let slide_c = slide_t.map(|_| 0.5 * accel * pxm);
        let mv = |p: [f64; 2]| -> [String; 2] {
            match slide_c {
                None => [n(p[0]), n(p[1])],
                Some(c) => [format!("{}+({})*{trk}^2", n(p[0] + off * u[0]), n(c * u[0])), format!("{}+({})*{trk}^2", n(p[1] + off * u[1]), n(c * u[1]))],
            }
        };
        fresh_check(d, &id)?;
        let ax = format!("{id}_ax");
        fresh_check(d, &ax)?;
        put(d, json!({"id": ax, "label": "free-body frame (1 unit = 1 px)", "type": "axes", "x_range": [-aw, aw, 100], "y_range": [-ah, ah, 100],
            "rect": [at[0] - aw, at[1] - ah, 2.0 * aw, 2.0 * ah], "show": false}));
        let start = default_start(d, a.start);
        let inst = a.instant.unwrap_or(false);
        let rv = |x: f64| if inst { 0.05 } else { x };
        let gap = if inst { 0.0 } else { 0.6 };
        // arrows start on the block's edge (not its centre), so they never run across the block's own label
        let edge = |dir: [f64; 2]| -> [f64; 2] {
            let m = dir[0].hypot(dir[1]).max(1e-9);
            let (c, sn) = ((dir[0] * u[0] + dir[1] * u[1]) / m, (dir[0] * nn[0] + dir[1] * nn[1]) / m);
            let e = (sz / 2.0) / c.abs().max(sn.abs()).max(1e-9);
            [dir[0] / m * e, dir[1] / m * e]
        };
        let o = [-nn[0] * sz / 2.0, -nn[1] * sz / 2.0];
        let (p1, p2) = ([o[0] - u[0] * ext, o[1] - u[1] * ext], [o[0] + u[0] * ext, o[1] + u[1] * ext]);
        let plane = format!("{id}_plane");
        fresh_check(d, &plane)?;
        let pts: Vec<[f64; 2]> = if ang < 0.5 { vec![p1, p2, [p2[0], p2[1] - 26.0], [p1[0], p1[1] - 26.0]] } else { vec![p1, p2, [p2[0], p1[1]]] };
        put(d, json!({"id": plane, "label": if ang < 0.5 { "ground" } else { "incline" }, "type": "polygon", "on": ax, "closed": true, "color": C_GROUND, "width": 4,
            "fill": C_GROUND, "fill_opacity": 0.25, "points": pts.iter().map(|p| json!([n(p[0]), n(p[1])])).collect::<Vec<_>>()}));
        if look {
            // a lit surface: opaque gradient (light on the walking face, dark below), bright edge and a soft shadow on the backdrop
            if let Some(o) = d.objects_mut().last_mut() {
                o["fill_opacity"] = json!(1.0);
                o["color"] = json!(look25::shade(C_GROUND, 0.35));
                o["width"] = json!(2);
                o["style"] = slab_style(&look25::shade(C_GROUND, 0.12), &look25::shade(C_GROUND, -0.55), Some((10.0, 16.0, 0.55)), Some(look25::FLOOR_EDGE));
            }
        }
        reveal(d, &plane, start, rv(0.6), false);
        created.push(plane);
        if ang >= 0.5 {
            let al_id = format!("{id}_angle");
            fresh_check(d, &al_id)?;
            put(d, text_obj(&al_id, &ax, &format!("{} deg", fmt_n(ang)), [n(p1[0] + 66.0), n(p1[1] + 12.0)], 22.0, C_MUTED, "left"));
            reveal(d, &al_id, if inst { start } else { start + 0.2 }, rv(0.4), false);
            created.push(al_id);
        }
        // block, rotated to sit on the plane
        let h = sz / 2.0;
        let corners: Vec<[f64; 2]> = [[-h, -h], [h, -h], [h, h], [-h, h]].iter().map(|c| [c[0] * u[0] + c[1] * nn[0], c[0] * u[1] + c[1] * nn[1]]).collect();
        let blk = format!("{id}_block");
        fresh_check(d, &blk)?;
        let mut depth_ids: Vec<String> = vec![];
        if look {
            // contact shadow on the plane (to the lower right, along the surface), then the block's depth faces behind its front
            let dpt = 0.3 * sz;
            let off = [look25::OBL_DX * dpt, look25::OBL_DY * dpt];
            let sh = format!("{id}_block_shadow");
            fresh_check(d, &sh)?;
            let c0 = [-nn[0] * h + u[0] * 0.18 * sz + off[0] * 0.8, -nn[1] * h + u[1] * 0.18 * sz + off[1] * 0.3];
            let sp: Vec<Value> = (0..28)
                .map(|i| {
                    let t = std::f64::consts::TAU * i as f64 / 28.0;
                    let (a1, a2) = (0.78 * sz * t.cos(), 0.16 * sz * t.sin());
                    json!(mv([c0[0] + u[0] * a1 + nn[0] * a2, c0[1] + u[1] * a1 + nn[1] * a2]))
                })
                .collect();
            put(d, json!({"id": sh, "label": "block shadow", "type": "polygon", "on": ax, "closed": true, "color": P_SHADOW, "width": 0, "fill": P_SHADOW, "fill_opacity": 0.55, "points": sp,
                "style": {"shadow": {"dx": 0, "dy": 0, "blur": 12, "color": P_SHADOW, "opacity": 0.5}}}));
            depth_ids.push(sh);
            let back = format!("{id}_block_back");
            fresh_check(d, &back)?;
            let shifted: Vec<Value> = corners.iter().map(|p| json!(mv([p[0] + off[0], p[1] + off[1]]))).collect();
            put(d, json!({"id": back, "label": "block back", "type": "polygon", "on": ax, "closed": true, "color": look25::shade(C_BODY, -0.5), "width": 0, "fill": look25::shade(C_BODY, -0.5), "fill_opacity": 1.0, "points": shifted}));
            depth_ids.push(back);
            for k in 0..4 {
                let (p, q) = (corners[k], corners[(k + 1) % 4]);
                let e = [q[0] - p[0], q[1] - p[1]];
                // outward normal of the edge (corners run counter-clockwise in the block's own frame)
                let nrm = [e[1] / e[0].hypot(e[1]).max(1e-9), -e[0] / e[0].hypot(e[1]).max(1e-9)];
                // faces that look toward the offset direction are the visible ones
                if nrm[0] * off[0] + nrm[1] * off[1] <= 0.0 {
                    continue;
                }
                let fid = format!("{id}_block_face{k}");
                fresh_check(d, &fid)?;
                let col = look25::shade(C_BODY, 0.2 * nrm[1] - 0.35 * nrm[0].abs());
                put(d, json!({"id": fid, "label": "block face", "type": "polygon", "on": ax, "closed": true, "color": col, "width": 0, "fill": col, "fill_opacity": 1.0,
                    "points": [mv(p), mv(q), mv([q[0] + off[0], q[1] + off[1]]), mv([p[0] + off[0], p[1] + off[1]])]}));
                depth_ids.push(fid);
            }
        }
        put(d, json!({"id": blk, "label": "block", "type": "polygon", "on": ax, "closed": true, "color": C_BODY, "width": 3, "fill": C_BODY, "fill_opacity": 0.35,
            "points": corners.iter().map(|p| json!(mv(*p))).collect::<Vec<_>>()}));
        if look {
            if let Some(o) = d.objects_mut().last_mut() {
                o["fill_opacity"] = json!(1.0);
                o["color"] = json!(look25::shade(C_BODY, 0.5));
                o["width"] = json!(1.5);
                o["style"] = json!({"gradient": {"kind": "linear", "angle": 90, "stops": [look25::shade(C_BODY, 0.3), look25::shade(C_BODY, -0.28)]}, "highlight": {"color": "#ffffff", "opacity": 0.35, "width": 2}});
            }
        }
        let ml = format!("{id}_mass");
        fresh_check(d, &ml)?;
        put(d, text_obj(&ml, &ax, &format!("{} kg", fmt_n(m)), mv([0.0, -7.0 * f]), 20.0 * f.sqrt(), C_TEXT, "center"));
        let bs = if inst { start } else { start + 0.3 };
        for di in &depth_ids {
            reveal(d, di, bs, rv(0.5), true);
        }
        reveal(d, &blk, bs, rv(0.5), true);
        reveal(d, &ml, bs, rv(0.5), false);
        created.extend(depth_ids);
        created.extend([blk, ml]);
        // forces: (suffix, label, vector in newtons (x, y up), colour)
        let mut forces: Vec<(&str, String, [f64; 2], &str)> = vec![
            ("w", format!("mg = {} N", fmt_n(weight)), [0.0, -weight], C_FORCE),
            ("n", format!("N = {} N", fmt_n(normal)), [nn[0] * normal, nn[1] * normal], C_FORCE),
        ];
        if fa.abs() > 1e-9 {
            forces.push(("fa", format!("F = {} N", fmt_n(fa)), [u[0] * fa, u[1] * fa], C_FORCE));
        }
        if f_u.abs() > 1e-9 {
            forces.push(("f", format!("f = {} N", fmt_n(f_u.abs())), [u[0] * f_u, u[1] * f_u], "#ffb74d"));
        }
        let net = [u[0] * net_u, u[1] * net_u];
        let mut boxes: Vec<[f64; 4]> = vec![];
        let mut t = if inst { start } else { start + 0.9 };
        for (suffix, label, v, col) in &forces {
            let (aid, lid) = (format!("{id}_{suffix}"), format!("{id}_{suffix}_lbl"));
            fresh_check(d, &aid)?;
            fresh_check(d, &lid)?;
            let tip0 = [v[0] * k, v[1] * k];
            let e0 = edge(tip0);
            let tip = [tip0[0] + e0[0], tip0[1] + e0[1]];
            if look {
                let gl = glow_arrow(&format!("{aid}_glow"), &ax, mv(e0), mv(tip), col);
                fresh_check(d, &format!("{aid}_glow"))?;
                put(d, gl);
                reveal(d, &format!("{aid}_glow"), t, rv(0.5), false);
                created.push(format!("{aid}_glow"));
            }
            let mut ao = seg_obj(&aid, &ax, mv(e0), mv(tip), col, 5.0, true);
            if look {
                ao["style"] = json!({"shadow": {"dx": 2, "dy": 4, "blur": 6, "color": P_SHADOW, "opacity": 0.55}});
            }
            put(d, ao);
            let mag = (tip[0] * tip[0] + tip[1] * tip[1]).sqrt().max(1e-9);
            // short arrows: the label still starts outside the block (its corners reach 45 px from the centre)
            let reach = mag.max(0.75 * sz);
            let (lx, ly) = (tip[0] / mag * (reach + 14.0 * f), tip[1] / mag * (reach + 22.0 * f));
            // a (nearly) vertical downward arrow gets its label to the right: centred, it would run into the angle label
            let (lx, align) = if lx < -20.0 { (lx, "right") } else if lx > 20.0 { (lx, "left") } else if ly < 0.0 { (lx + 12.0 * f, "left") } else { (lx, "center") };
            let fs = 22.0 * f.sqrt();
            let ly = nudge_label(&mut boxes, lx, ly, label, fs, align);
            put(d, text_obj(&lid, &ax, label, mv([lx, ly]), fs, col, align));
            reveal(d, &aid, t, rv(0.5), false);
            reveal(d, &lid, if inst { t } else { t + 0.2 }, rv(0.4), false);
            created.extend([aid, lid]);
            t += gap;
        }
        if a.components.unwrap_or(false) && ang >= 0.5 {
            for (suffix, label, v) in [("wpar", format!("mg sin = {} N", fmt_n(weight * al.sin())), [-u[0] * weight * al.sin(), -u[1] * weight * al.sin()]), ("wperp", format!("mg cos = {} N", fmt_n(weight * al.cos())), [-nn[0] * weight * al.cos(), -nn[1] * weight * al.cos()])] {
                let (cid, lid) = (format!("{id}_{suffix}"), format!("{id}_{suffix}_lbl"));
                fresh_check(d, &cid)?;
                fresh_check(d, &lid)?;
                let tip0 = [v[0] * k, v[1] * k];
                let e0 = edge(tip0);
                let tip = [tip0[0] + e0[0], tip0[1] + e0[1]];
                let mut o = seg_obj(&cid, &ax, mv(e0), mv(tip), C_FORCE, 3.0, true);
                o["dash"] = json!([8, 6]);
                put(d, o);
                let al = if tip[0] < 0.0 { "right" } else { "left" };
                let ly = nudge_label(&mut boxes, tip[0], tip[1] - 22.0, &label, 20.0, al);
                put(d, text_obj(&lid, &ax, &label, mv([tip[0], ly]), 20.0, C_FORCE, al));
                reveal(d, &cid, t, rv(0.5), false);
                reveal(d, &lid, if inst { t } else { t + 0.2 }, rv(0.4), false);
                created.extend([cid, lid]);
                t += gap;
            }
        }
        // net force
        let (nid, nl) = (format!("{id}_net"), format!("{id}_net_lbl"));
        fresh_check(d, &nid)?;
        fresh_check(d, &nl)?;
        if sliding {
            let tip0 = [net[0] * k, net[1] * k];
            let e0 = edge(tip0);
            let tip = [tip0[0] + e0[0], tip0[1] + e0[1]];
            let mut o = seg_obj(&nid, &ax, mv(e0), mv(tip), C_NET, 7.0, true);
            o["opacity"] = json!("0.95");
            if look {
                o["style"] = json!({"shadow": {"dx": 2, "dy": 4, "blur": 7, "color": P_SHADOW, "opacity": 0.55}});
                let gid = format!("{nid}_glow");
                fresh_check(d, &gid)?;
                put(d, glow_arrow(&gid, &ax, mv(e0), mv(tip), C_NET));
                reveal(d, &gid, if inst { t } else { t + 0.2 }, rv(0.6), false);
                created.push(gid);
            }
            put(d, o);
            // beside the arrow's tip, on the side away from the plane, and at least outside the block
            let mag = (tip[0] * tip[0] + tip[1] * tip[1]).sqrt().max(1e-9);
            let reach = mag.max(0.75 * sz);
            let (lx, ly) = (tip[0] / mag * reach + nn[0] * 44.0 * f, tip[1] / mag * reach + nn[1] * 44.0 * f);
            let align = if lx < -20.0 { "right" } else if lx > 20.0 { "left" } else { "center" };
            let txt = format!("F_net = {} N", fmt_n(net_u.abs()));
            let fs = 22.0 * f.sqrt();
            let ly = nudge_label(&mut boxes, lx, ly, &txt, fs, align);
            put(d, text_obj(&nl, &ax, &txt, mv([lx, ly]), fs, C_NET, align));
        } else {
            put(d, text_obj(&nl, &ax, "F_net = 0 (in equilibrium)", [n(0.0), n(at[1] - 135.0)], 24.0, C_NET, "center"));
        }
        if sliding {
            reveal(d, &nid, if inst { t } else { t + 0.2 }, rv(0.6), false);
            created.push(nid);
        }
        reveal(d, &nl, if inst { t } else { t + 0.4 }, rv(0.5), false);
        created.push(nl);
        let mut end = if inst { t + 0.6 } else { t + 1.2 };
        if let Some(dd) = a.duration {
            if slide_t.is_none() || phys_t.is_none() {
                if start + dd < end - 1e-9 {
                    return Err(ToolError(format!("`duration` is too short: the forces take {} s (give {} or more)", r3(end - start), r3(end - start))));
                }
                end = start + dd;
            }
        }
        let mut slide_info = json!({});
        if let (Some(req), Some(tt)) = (slide_t, phys_t) {
            let t_slide = t + 1.0;
            // slow motion only when the slope is too short for `req` real seconds
            let mut video = if tt < req { req.min(4.0).max(tt) } else { tt };
            if let Some(dd) = a.duration {
                video = dd - (t_slide - start) - 0.4;
                if video < 0.1 {
                    return Err(ToolError(format!("`duration` is too short: the forces take {} s and the slide needs at least 0.1 s more (give {} or more)", r3(t_slide - start + 0.4), r3(t_slide - start + 0.5))));
                }
            }
            tween(d, &trk, 0.0, tt, t_slide, video)?;
            // the angle label has done its job and the sliding block would run into it
            if ang >= 0.5 {
                fade_out(d, &format!("{id}_angle"), t_slide - 0.1, 0.3);
            }
            end = t_slide + video + 0.4;
            slide_info = json!({"slide_start": r3(t_slide), "slide_end": r3(t_slide + video), "slide_time": r6(tt), "slide_tracker": trk, "distance": r6(0.5 * accel.abs() * tt * tt), "final_speed": r6(accel.abs() * tt),
                "px_per_m": r6(pxm), "slope_length_m": r6(2.0 * ext / pxm), "stopped_at_foot": tt < req, "slow_motion": r6(video / tt)});
        }
        data = json!({"weight": r6(weight), "normal": r6(normal), "friction": r6(f_u.abs()), "friction_along_slope": r6(f_u), "applied": fa,
            "weight_along_slope": r6(weight * al.sin()), "weight_into_slope": r6(normal), "net_force": r6(net_u.abs()), "net_along_slope": r6(net_u),
            "acceleration": r6(accel), "sliding": sliding, "direction": if !sliding { "static" } else if ang < 0.5 { if net_u > 0.0 { "right" } else { "left" } } else if net_u > 0.0 { "up the slope" } else { "down the slope" },
            "px_per_newton": r6(k), "start": start, "end": r3(end)});
        if let Some(m) = slide_info.as_object() {
            for (k2, v2) in m {
                data[k2] = v2.clone();
            }
        }
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, "", end);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    Ok(Outcome::new(format!("free-body diagram `{id}`: net {} N, a = {} m/s^2", data["net_force"], data["acceleration"])).created(created).data(data))
}
