//! Physics toolset: `phys_spacetime`. A spacetime diagram (x horizontal, ct vertical, c = 1 grid, light cone at 45
//! degrees) with the tilted axes of a second frame S' moving at `beta`. Modes: `frame`, `events`, `dilation`,
//! `contraction`. The maths lives in `crate::physics::relativity`.
//!
//! Everything on the diagram is a segment, point, polygon or text, so frame 0 shows it when `start` is 0; with a later
//! start the lines draw in order (grid, axes and cone, the S' frame, then the dots and readouts). The dilation clock dot
//! moves along its worldline with the tracker `<id>_j`.
use super::build::n;
use super::physics::*;
use super::physics_look::{auto_look, is_25d, put_plate_rect};
use super::physics_rays::p2;
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::relativity::*;
use crate::registry::ToolDef;
use crate::session::Session;
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_spacetime", "physics", 2, "Spacetime diagram for special relativity: x horizontal, ct vertical (c = 1 grid), light-cone lines at 45 degrees, and a second frame S' moving at `beta` (fraction of c) whose ct' axis (x = beta ct) and x' axis (ct = beta x) are tilted by atan(beta). `mode`: `frame` (default; the two sets of axes, optional S' grid lines with `show` `frame_grid`), `events` (`events` [{x, ct, name}] plotted as dots with their Lorentz-transformed (x', ct') and the invariant x^2 - (ct)^2 in the labels), `dilation` (the clock worldline of S' between two events `proper_time` seconds apart (default 10 s): proper time tau against coordinate time t = gamma tau, e.g. 0.6c gives tau = 10 s, t = 12.5 s; lengths are light-seconds), `contraction` (a rod of proper length `length` at rest in S' with the worldlines of both ends and its length L = L0 / gamma measured in S at equal t). Readouts give beta, gamma and the numbers with units. `unit` of length: `ls` (light-seconds; default), `m`, `km` or `ly` (contraction defaults to `m`). `extent` is the half-range of both axes. `show` parts: grid, cone, axes, frame_grid, labels, readout (default all but frame_grid). Options: `size` (scale 0.3 to 4 or [w, h] world units) or `rect` [x0, y0, x1, y1] world units, `color` (S' frame), `color2` (events / worldlines), `duration`, `fade_out`, `start`, `id`, `world`. Returns beta, gamma, tilt angle and the mode's numbers.", SpacetimeArgs, r#"{"id":"st","mode":"frame","beta":0.6}"#, phys_spacetime)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EventArg {
    /// Position x in the diagram unit.
    pub x: f64,
    /// Time as ct in the diagram unit.
    pub ct: f64,
    /// Label (default A, B, C, ...).
    pub name: Option<String>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SpacetimeArgs {
    /// Id prefix (default `st`): grid `<id>_gx<k>`, `<id>_gy<k>`, axes `<id>_ax`, `<id>_ay`, S' axes `<id>_sx`, `<id>_sct`, events `<id>_ev<i>`, readouts `<id>_info`, `<id>_read`, `<id>_p<i>`, tracker `<id>_j`.
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `frame` (default), `events`, `dilation` or `contraction`.
    pub mode: Option<String>,
    /// Speed of S' relative to S as a fraction of c, -0.99 to 0.99 (default 0.6).
    pub beta: Option<f64>,
    /// Parts to draw: grid, cone, axes, frame_grid, labels, readout (default all but frame_grid).
    pub show: Option<Vec<String>>,
    /// Picture size: a scale 0.3 to 4 of the default area, or `[width, height]` in world units (centred).
    pub size: Option<crate::tools::physics::SizeArg>,
    /// Picture rectangle `[x0, y0, x1, y1]` in world units (instead of `size`).
    pub rect: Option<[f64; 4]>,
    /// Colour of the S' frame as `#rrggbb` or a palette name (default #58c4dd).
    pub color: Option<String>,
    /// Colour of events, worldlines and the key readout (default #ffd166).
    pub color2: Option<String>,
    /// Events: up to 6 events (default two).
    pub events: Option<Vec<EventArg>>,
    /// Half-range of both axes in the diagram unit (default fitted to the mode).
    pub extent: Option<f64>,
    /// Dilation: proper time between the two events in seconds (default 10).
    pub proper_time: Option<f64>,
    /// Contraction: proper length L0 of the rod in the diagram unit (default 1).
    pub length: Option<f64>,
    /// Unit of length: `ls`, `m`, `km` or `ly` (frame, events, contraction).
    pub unit: Option<String>,
    /// Seconds the picture stays (default 8).
    pub duration: Option<f64>,
    /// Fade every object this tool created out over 0.45 s, ending when the duration ends (default false).
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline); the lines draw in over the next 1.5 s.
    pub start: Option<f64>,
    /// `2.5d` (default, inherits the world's `style`): a raised dark panel under the diagram, glowing axes, light cone and worldlines, lit events. `flat` is the plain lines and dots.
    pub style: Option<String>,
}

const C_FRAME: &str = "#58c4dd";
const C_EV: &str = "#ffd166";
const C_CONE: &str = "#ff8a65";
const C_GRID: &str = "#3d4654";
const C_AXIS: &str = "#e8eaed";

fn dashed(mut v: Value) -> Value {
    v["dash"] = json!([6, 5]);
    v
}

/// A number for a label: up to 3 decimals, no trailing zeros.
fn num(v: f64) -> String {
    let s = format!("{:.3}", if v.abs() < 5e-4 { 0.0 } else { v });
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn num1(v: f64) -> String {
    format!("{v:.1}")
}

fn add(d: &mut crate::session::Doc, created: &mut Vec<String>, v: Value, start: f64, dur: f64, fade: bool) -> Result<()> {
    let id = v["id"].as_str().unwrap_or_default().to_string();
    fresh_check(d, &id)?;
    put(d, v);
    reveal(d, &id, start, dur, fade);
    created.push(id);
    Ok(())
}

fn phys_spacetime(s: &mut Session, a: SpacetimeArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "st".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let mode = a.mode.clone().unwrap_or_else(|| "frame".into());
    if !["frame", "events", "dilation", "contraction"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (frame, events, dilation or contraction)")));
    }
    let allowed = ["grid", "cone", "axes", "frame_grid", "labels", "readout"];
    let show: Vec<String> = match &a.show {
        Some(v) => {
            for x in v {
                if !allowed.contains(&x.as_str()) {
                    return Err(ToolError(format!("show `{x}` is not a part (choose from {})", allowed.join(", "))));
                }
            }
            v.clone()
        }
        None => allowed.iter().filter(|k| **k != "frame_grid").map(|k| k.to_string()).collect(),
    };
    let has = |k: &str| show.iter().any(|x| x == k);
    let bad = |cond: bool, what: &str, m: &str| -> Result<()> {
        if cond {
            Err(ToolError(format!("{what} belongs to mode `{m}`")))
        } else {
            Ok(())
        }
    };
    bad(mode != "events" && a.events.is_some(), "`events`", "events")?;
    bad(mode != "dilation" && a.proper_time.is_some(), "`proper_time`", "dilation")?;
    bad(mode != "contraction" && a.length.is_some(), "`length`", "contraction")?;
    bad(mode == "dilation" && a.unit.is_some(), "`unit` (dilation uses light-seconds and seconds); it", "frame, events or contraction")?;
    if a.size.is_some() && a.rect.is_some() {
        return Err(ToolError("give `size` or `rect`, not both".into()));
    }
    let beta = a.beta.unwrap_or(0.6);
    if !(beta.is_finite() && beta.abs() <= 0.99) {
        return Err(ToolError("beta is the speed as a fraction of c: between -0.99 and 0.99".into()));
    }
    let unit = a.unit.clone().unwrap_or_else(|| if mode == "contraction" { "m".into() } else { "ls".into() });
    if !["ls", "m", "km", "ly"].contains(&unit.as_str()) {
        return Err(ToolError("unit is ls, m, km or ly".into()));
    }
    let dur = a.duration.unwrap_or(8.0);
    check_pos(dur, "duration")?;
    let g = lorentz_gamma(beta);
    let tilt = tilt_deg(beta);
    // mode numbers
    let tau = a.proper_time.unwrap_or(10.0);
    let l0 = a.length.unwrap_or(1.0);
    if mode == "dilation" {
        check_pos(tau, "proper_time")?;
    }
    if mode == "contraction" {
        check_pos(l0, "length")?;
    }
    let evs: Vec<(String, f64, f64)> = match (&a.events, mode.as_str()) {
        (Some(v), _) => {
            if v.is_empty() || v.len() > 6 {
                return Err(ToolError("`events` needs 1 to 6 events".into()));
            }
            v.iter().enumerate().map(|(i, e)| (e.name.clone().unwrap_or_else(|| ((b'A' + i as u8) as char).to_string()), e.x, e.ct)).collect()
        }
        (None, "events") => vec![("A".into(), 1.0, 2.0), ("B".into(), -2.0, 1.0)],
        _ => vec![],
    };
    if evs.iter().any(|e| !e.1.is_finite() || !e.2.is_finite()) {
        return Err(ToolError("event coordinates must be finite numbers".into()));
    }
    let t_dil = dilated_time(tau, beta);
    let x_dil = beta * t_dil;
    let l_con = contracted_length(l0, beta);
    let ext = match a.extent {
        Some(e) => {
            check_pos(e, "extent")?;
            e
        }
        None => match mode.as_str() {
            "events" => {
                let m = evs.iter().fold(0.0f64, |m, e| m.max(e.1.abs()).max(e.2.abs()));
                (m * 1.25).ceil().max(5.0)
            }
            "dilation" => (1.2 * t_dil).ceil().max(2.0),
            "contraction" => (3.0 * l0).ceil().max(2.0),
            _ => 5.0,
        },
    };
    if mode == "events" && evs.iter().any(|e| e.1.abs() > ext || e.2.abs() > ext) {
        return Err(ToolError(format!("every event must lie inside the diagram: |x| and |ct| at most extent ({})", num(ext))));
    }
    if mode == "dilation" && t_dil > ext {
        return Err(ToolError("extent is too small for the two events: raise it or lower proper_time".into()));
    }
    let step = nice_step(ext / 5.0);
    let mut created: Vec<String> = vec![];
    let mut data = json!({});
    s.edit(|d| {
        let col1 = color_of(&a.color, d, C_FRAME)?;
        let col2 = color_of(&a.color2, d, C_EV)?;
        let w = get_world(d, &wid)?;
        let (xw, yh) = (w.x[1] - w.x[0], w.y[1] - w.y[0]);
        let free = [w.x[0], w.y[0], w.x[1], w.y[1]];
        let base = [w.x[0] + 0.03 * xw, w.y[0] + 0.04 * yh, w.x[1] - 0.03 * xw, w.y[1] - 0.04 * yh];
        let reg = match a.rect {
            Some(r) => {
                if !(r[2] > r[0] && r[3] > r[1]) || r[0] < free[0] - 1e-9 || r[2] > free[2] + 1e-9 || r[1] < free[1] - 1e-9 || r[3] > free[3] + 1e-9 {
                    return Err(ToolError("`rect` must be [x0, y0, x1, y1] inside the world".into()));
                }
                r
            }
            None => size_area_max(base, free, a.size, 4.0)?,
        };
        let px = |p: f64| p / w.sy;
        let pxx = |p: f64| p / w.sx;
        let start = default_start(d, a.start);
        let t_end = start + dur;
        let (pb, pt) = (reg[1] + px(24.0), reg[3] - px(96.0));
        let side = ((pt - pb) * w.sy).min(0.6 * (reg[2] - reg[0]) * w.sx);
        if side < 240.0 {
            return Err(ToolError("the picture is too small: make `size` or `rect` larger".into()));
        }
        let u = side / (2.0 * ext); // pixels per diagram unit, the same both ways so the cone is at 45 degrees
        let x0 = reg[0] + pxx(34.0);
        let (cx, cy) = (x0 + pxx(side / 2.0), (pb + pt) / 2.0);
        let mx = |x: f64| cx + x * u / w.sx;
        let my = |c: f64| cy + c * u / w.sy;
        let mp = |x: f64, c: f64| p2(mx(x), my(c));
        let panel_x = x0 + pxx(side) + pxx(56.0);
        let mut cr: Vec<String> = vec![];
        let look = is_25d(&w, &a.style)?;
        if look {
            put_plate_rect(d, &format!("plate_{id}"), &wid, &w, [(reg[0] - pxx(12.0)).max(w.x[0]), (reg[1] - px(10.0)).max(w.y[0]), (reg[2] + pxx(12.0)).min(w.x[1]), (reg[3] + px(14.0)).min(w.y[1])], start, &mut cr)?;
        }
        let (t1, t2, t3) = if start <= 1e-9 { (start, start, start) } else { (start, start + 0.5, start + 1.0) };
        let info_at = p2(reg[0] + 0.01 * (reg[2] - reg[0]), reg[3] - px(18.0));
        let read_at = p2(reg[0] + 0.01 * (reg[2] - reg[0]), reg[3] - px(52.0));
        let title = match mode.as_str() {
            "frame" => format!("Spacetime diagram: frame S' moves at {} c", num(beta)),
            "events" => format!("Events seen from S and from S' (S' moves at {} c)", num(beta)),
            "dilation" => format!("Time dilation: a clock moving at {} c", num(beta)),
            _ => format!("Length contraction: a rod moving at {} c", num(beta)),
        };
        add(d, &mut cr, text_obj(&format!("{id}_info"), &wid, &title, info_at, 24.0, C_TEXT, "left"), t1, 0.8, false)?;
        if has("readout") {
            let txt = format!("beta = {} c   gamma = {}", num(beta), num(g));
            add(d, &mut cr, text_obj(&format!("{id}_read"), &wid, &txt, read_at, 24.0, col2.as_str(), "left"), t1, 0.8, false)?;
        }
        // grid of S: lines at every `step`
        let kmax = (ext / step + 1e-9).floor() as i32;
        if has("grid") {
            for k in -kmax..=kmax {
                let v = k as f64 * step;
                let kk = k + kmax;
                add(d, &mut cr, seg_obj(&format!("{id}_gx{kk}"), &wid, mp(v, -ext), mp(v, ext), C_GRID, 1.5, false), t1, 0.8, true)?;
                add(d, &mut cr, seg_obj(&format!("{id}_gy{kk}"), &wid, mp(-ext, v), mp(ext, v), C_GRID, 1.5, false), t1, 0.8, true)?;
            }
        }
        // the S' grid: lines of constant x' (direction (beta, 1)) and of constant ct' (direction (1, beta))
        if has("frame_grid") {
            for k in -kmax..=kmax {
                if k == 0 {
                    continue;
                }
                let c = k as f64 * step / g;
                let kk = k + kmax;
                if let Some((p, q)) = clip_line((c, 0.0), (beta, 1.0), ext) {
                    add(d, &mut cr, dashed(seg_obj(&format!("{id}_fx{kk}"), &wid, mp(p.0, p.1), mp(q.0, q.1), col1.as_str(), 1.5, false)), t2, 0.8, true)?;
                }
                if let Some((p, q)) = clip_line((0.0, c), (1.0, beta), ext) {
                    add(d, &mut cr, dashed(seg_obj(&format!("{id}_fy{kk}"), &wid, mp(p.0, p.1), mp(q.0, q.1), col1.as_str(), 1.5, false)), t2, 0.8, true)?;
                }
            }
        }
        if has("cone") {
            add(d, &mut cr, dashed(seg_obj(&format!("{id}_cone1"), &wid, mp(-ext, -ext), mp(ext, ext), C_CONE, 3.0, false)), t1, 0.8, false)?;
            add(d, &mut cr, dashed(seg_obj(&format!("{id}_cone2"), &wid, mp(-ext, ext), mp(ext, -ext), C_CONE, 3.0, false)), t1, 0.8, false)?;
            if has("labels") {
                add(d, &mut cr, text_obj(&format!("{id}_cone_lbl"), &wid, "light", p2(mx(-ext), my(ext) + px(20.0)), 20.0, C_CONE, "left"), t1, 0.8, false)?;
            }
        }
        if has("axes") {
            add(d, &mut cr, seg_obj(&format!("{id}_ax"), &wid, mp(-ext, 0.0), mp(ext, 0.0), C_AXIS, 3.0, has("labels")), t1, 0.8, false)?;
            add(d, &mut cr, seg_obj(&format!("{id}_ay"), &wid, mp(0.0, -ext), mp(0.0, ext), C_AXIS, 3.0, has("labels")), t1, 0.8, false)?;
            // S' axes: ct' is the worldline x = beta ct, x' is the line ct = beta x
            add(d, &mut cr, seg_obj(&format!("{id}_sct"), &wid, mp(-beta * ext, -ext), mp(beta * ext, ext), col1.as_str(), 4.0, has("labels")), t2, 0.8, false)?;
            if mode != "dilation" {
                add(d, &mut cr, seg_obj(&format!("{id}_sx"), &wid, mp(-ext, -beta * ext), mp(ext, beta * ext), col1.as_str(), 4.0, has("labels")), t2, 0.8, false)?;
            }
            if has("labels") {
                let up = if beta >= 0.0 { 1.0 } else { -1.0 };
                let l = |k: &str, t: &str, at: [String; 2], c: &str, al: &str| text_obj(&format!("{id}_{k}"), &wid, t, at, 22.0, c, al);
                add(d, &mut cr, l("ax_lbl", &format!("x ({unit})"), p2(mx(ext) - pxx(8.0), my(0.0) - up * px(20.0)), C_AXIS, "right"), t1, 0.8, false)?;
                // the ct title sits at the foot of the axis, on the side away from the leaning ct' axis
                let (al, off) = if beta >= 0.0 { ("left", 10.0) } else { ("right", -10.0) };
                add(d, &mut cr, l("ay_lbl", &format!("ct ({unit})"), p2(mx(0.0) + pxx(off), my(-ext) + px(18.0)), C_AXIS, al), t1, 0.8, false)?;
                add(d, &mut cr, l("sct_lbl", "ct'", p2(mx(beta * ext), my(ext) + px(20.0)), col1.as_str(), "center"), t2, 0.8, false)?;
                if mode != "dilation" {
                    add(d, &mut cr, l("sx_lbl", "x'", p2(mx(ext) + pxx(8.0), my(beta * ext)), col1.as_str(), "left"), t2, 0.8, false)?;
                }
            }
        }
        // right-hand panel of text lines
        let mut lines: Vec<(String, String)> = vec![];
        let mut dot_info: Value = json!({});
        match mode.as_str() {
            "frame" => {
                lines.push((format!("S' moves at v = {} c along +x", num(beta)), C_TEXT.into()));
                lines.push((format!("Lorentz factor gamma = {}", num(g)), col2.clone()));
                lines.push((format!("ct' axis: x = beta ct, tilt {} deg from ct", num1(tilt)), col1.clone()));
                lines.push((format!("x' axis: ct = beta x, tilt {} deg from x", num1(tilt)), col1.clone()));
                lines.push(("light cone: x = +/- ct, 45 deg".into(), C_CONE.into()));
                lines.push((format!("grid: {} {unit} per square", num(step)), C_MUTED.into()));
            }
            "events" => {
                lines.push((format!("S' moves at v = {} c", num(beta)), C_TEXT.into()));
                for (i, (name, x, ct)) in evs.iter().enumerate() {
                    let (xp, ctp) = boost(*x, *ct, beta);
                    lines.push((format!("{name}  S: x = {} {unit}, ct = {} {unit}", num(*x), num(*ct)), col2.clone()));
                    lines.push((format!("   S': x' = {} {unit}, ct' = {} {unit}", num(xp), num(ctp)), col1.clone()));
                    lines.push((format!("   x^2 - (ct)^2 = {} {unit}^2 in both frames", num(interval(*x, *ct))), C_MUTED.into()));
                    let _ = i;
                }
                lines.push((format!("grid: {} {unit} per square", num(step)), C_MUTED.into()));
            }
            "dilation" => {
                lines.push((format!("clock at rest in S' (v = {} c)", num(beta)), C_TEXT.into()));
                lines.push((format!("proper time  tau = {} s", num(tau)), col2.clone()));
                lines.push((format!("coordinate time  t = gamma tau = {} s", num(t_dil)), col1.clone()));
                lines.push((format!("gamma = {}", num(g)), C_TEXT.into()));
                lines.push((format!("clock has moved x = {} ls", num(x_dil)), C_MUTED.into()));
                lines.push(("check: sqrt(t^2 - (x/c)^2) = tau".into(), C_MUTED.into()));
                lines.push((format!("grid: {} ls per square (1 ls = 1 s of ct)", num(step)), C_MUTED.into()));
            }
            _ => {
                lines.push((format!("rod at rest in S' (v = {} c)", num(beta)), C_TEXT.into()));
                lines.push((format!("proper length  L0 = {} {unit}", num(l0)), col2.clone()));
                lines.push(("measured in S at equal t:".into(), C_TEXT.into()));
                lines.push((format!("L = L0 / gamma = {} {unit}", num(l_con)), col1.clone()));
                lines.push((format!("gamma = {}", num(g)), C_TEXT.into()));
                lines.push((format!("grid: {} {unit} per square", num(step)), C_MUTED.into()));
            }
        }
        if has("readout") {
            // the longest line must end inside the panel (the plate's right edge, less a margin): shrink the text (never below the audience
            // minimum, 20 px after scaling) and wrap what still does not fit onto a second row
            let avail = (reg[2] - panel_x) * w.sx - 18.0;
            let width = |t: &str, f: f64| prayog_core::text::text_width(t, (f * LABEL_SCALE).round() as f32) as f64;
            let mut fsz = 22.0f64;
            while fsz > 17.0 && lines.iter().any(|(t, _)| width(t, fsz) > avail) {
                fsz -= 1.0;
            }
            let mut rows: Vec<(String, String, String)> = vec![];
            for (i, (t, c)) in lines.iter().enumerate() {
                if width(t, fsz) <= avail {
                    rows.push((format!("{id}_p{i}"), t.clone(), c.clone()));
                    continue;
                }
                // break at the last space where the first part still fits, never right after a number (its unit must stay with it)
                let spaces: Vec<usize> = t.char_indices().filter(|(_, ch)| *ch == ' ').map(|(k, _)| k).filter(|k| *k > 0 && t[..*k].rsplit(' ').next().is_some_and(|w| w.parse::<f64>().is_err())).collect();
                let cut = spaces.iter().rev().find(|k| width(t[..**k].trim_end(), fsz) <= avail).or(spaces.first()).copied().unwrap_or(t.len() / 2);
                rows.push((format!("{id}_p{i}"), t[..cut].trim_end().to_string(), c.clone()));
                rows.push((format!("{id}_p{i}b"), format!("  {}", t[cut..].trim_start()), c.clone()));
            }
            let lh = (34.0f64).min((side - 20.0) / (rows.len() as f64).max(1.0));
            for (i, (rid, t, c)) in rows.iter().enumerate() {
                let y = pt - px(14.0 + lh * i as f64);
                add(d, &mut cr, text_obj(rid, &wid, t, p2(panel_x, y), fsz, c.as_str(), "left"), t3, 0.8, false)?;
            }
        }
        // mode drawing on the diagram
        match mode.as_str() {
            "events" => {
                for (i, (name, x, ct)) in evs.iter().enumerate() {
                    add(d, &mut cr, json!({"id": format!("{id}_ev{i}"), "label": format!("event {name}"), "type": "point", "on": wid, "x": n(mx(*x)), "y": n(my(*ct)), "radius": 9, "color": col2}), t3, 0.8, true)?;
                    add(d, &mut cr, text_obj(&format!("{id}_evn{i}"), &wid, name, p2(mx(*x) + pxx(14.0), my(*ct) + px(14.0)), 24.0, col2.as_str(), "left"), t3, 0.8, false)?;
                }
            }
            "dilation" => {
                add(d, &mut cr, seg_obj(&format!("{id}_wl"), &wid, mp(0.0, 0.0), mp(x_dil, t_dil), col2.as_str(), 6.0, false), t2, 1.0, false)?;
                add(d, &mut cr, dashed(seg_obj(&format!("{id}_tline"), &wid, mp(0.0, t_dil), mp(x_dil, t_dil), col2.as_str(), 2.0, false)), t3, 0.8, false)?;
                add(d, &mut cr, json!({"id": format!("{id}_e1"), "label": "event 1", "type": "point", "on": wid, "x": n(mx(0.0)), "y": n(my(0.0)), "radius": 9, "color": col2}), t3, 0.8, true)?;
                add(d, &mut cr, json!({"id": format!("{id}_e2"), "label": "event 2", "type": "point", "on": wid, "x": n(mx(x_dil)), "y": n(my(t_dil)), "radius": 9, "color": col2}), t3, 0.8, true)?;
                if has("labels") {
                    add(d, &mut cr, text_obj(&format!("{id}_tlbl"), &wid, &format!("t = {} s", num(t_dil)), p2(mx(0.0) - pxx(12.0), my(t_dil)), 22.0, col1.as_str(), "right"), t3, 0.8, false)?;
                    add(d, &mut cr, text_obj(&format!("{id}_taulbl"), &wid, &format!("tau = {} s", num(tau)), p2(mx(0.3 * x_dil) + pxx(16.0), my(0.3 * t_dil)), 20.0, col2.as_str(), "left"), t3, 0.8, false)?;
                }
                let tj = format!("{id}_j");
                ensure_tracker(d, &tj, 0.0)?;
                let ex = format!("{}+({})*clamp({tj},0,1)", n(mx(0.0)), n(mx(x_dil) - mx(0.0)));
                let ey = format!("{}+({})*clamp({tj},0,1)", n(my(0.0)), n(my(t_dil) - my(0.0)));
                add(d, &mut cr, json!({"id": format!("{id}_dot"), "label": "moving clock", "type": "point", "on": wid, "x": ex, "y": ey, "radius": 12, "color": "#ffffff"}), t3, 0.8, true)?;
                tween(d, &tj, 0.0, 1.0, start + 1.0, (dur - 1.2).clamp(0.2, 4.0))?;
                dot_info = json!({"proper_time_s": r6(tau), "coordinate_time_s": r6(t_dil), "clock_x_ls": r6(x_dil)});
            }
            "contraction" => {
                let m = ext / 4.0; // the equal-t measurement is made at ct = m
                // lines of constant x' are x = beta ct + x'/gamma: the ends are x' = 0 and x' = L0
                let (lw, rw_) = (clip_line((0.0, 0.0), (beta, 1.0), ext), clip_line((l0 / g, 0.0), (beta, 1.0), ext));
                if let (Some((p, q)), Some((r, s2))) = (lw, rw_) {
                    let lo = p.1.max(r.1);
                    let hi = q.1.min(s2.1);
                    if hi > lo {
                        let xl = |off: f64, c: f64| beta * c + off;
                        let pts = json!([[n(mx(xl(0.0, lo))), n(my(lo))], [n(mx(xl(0.0, hi))), n(my(hi))], [n(mx(xl(l0 / g, hi))), n(my(hi))], [n(mx(xl(l0 / g, lo))), n(my(lo))]]);
                        add(d, &mut cr, json!({"id": format!("{id}_rod"), "label": "rod worldsheet", "type": "polygon", "on": wid, "closed": true, "color": col2, "width": 0, "fill": col2, "fill_opacity": 0.2, "points": pts}), t2, 0.8, true)?;
                    }
                    add(d, &mut cr, seg_obj(&format!("{id}_w1"), &wid, mp(p.0, p.1), mp(q.0, q.1), col2.as_str(), 5.0, false), t2, 1.0, false)?;
                    add(d, &mut cr, seg_obj(&format!("{id}_w2"), &wid, mp(r.0, r.1), mp(s2.0, s2.1), col2.as_str(), 5.0, false), t2, 1.0, false)?;
                }
                let (xa, xb) = (beta * m, beta * m + l_con);
                add(d, &mut cr, seg_obj(&format!("{id}_meas"), &wid, mp(xa, m), mp(xb, m), "#ffffff", 5.0, false), t3, 0.8, false)?;
                for (k, xx) in [(1, xa), (2, xb)] {
                    add(d, &mut cr, json!({"id": format!("{id}_me{k}"), "label": format!("rod end {k}"), "type": "point", "on": wid, "x": n(mx(xx)), "y": n(my(m)), "radius": 8, "color": "#ffffff"}), t3, 0.8, true)?;
                }
                if has("labels") {
                    add(d, &mut cr, text_obj(&format!("{id}_mlbl"), &wid, "L", p2(mx(xb) + pxx(14.0), my(m)), 24.0, C_TEXT, "left"), t3, 0.8, false)?;
                }
                dot_info = json!({"proper_length": r6(l0), "contracted_length": r6(l_con), "unit": unit});
            }
            _ => {}
        }
        if look {
            auto_look(d, &cr, &[]);
        }
        created = cr;
        data = json!({"mode": mode, "beta": r6(beta), "gamma": r6(g), "tilt_deg": r6(tilt), "unit": unit, "extent": ext, "grid_step": step,
            "events": evs.iter().map(|(nm, x, ct)| { let (xp, ctp) = boost(*x, *ct, beta); json!({"name": nm, "x": x, "ct": ct, "x_prime": r6(xp), "ct_prime": r6(ctp), "interval": r6(interval(*x, *ct))}) }).collect::<Vec<_>>(),
            "region": reg, "start": start, "end": r3(t_end)});
        if let (Some(o), Some(extra)) = (data.as_object_mut(), dot_info.as_object()) {
            for (k, v) in extra {
                o.insert(k.clone(), v.clone());
            }
        }
        if a.fade_out.unwrap_or(false) {
            let fo = fade_created(d, &created, &wid, t_end);
            data["fade_out_at"] = json!(fo);
            data["chain_start"] = json!(r3(fo + 0.15));
        }
        Ok(())
    })?;
    let summary = format!("spacetime `{id}` ({mode}): {} objects", created.len());
    Ok(Outcome::new(summary).created(created).data(data))
}
