//! Physics toolset, part 18: `phys_heatengine`. Three modes. `cycle`: an ideal-gas cycle (Carnot, Otto or a rectangle) drawn on P-V
//! axes with direction arrows, the enclosed area shaded as the net work, and readouts Qh, Qc, W = Qh - Qc (summed over the legs'
//! first-law heats, never from an efficiency formula), eta = W/Qh and the closed form next to it. `carnot`: a reservoir / engine /
//! reservoir schematic with arrow widths proportional to the heats, plus eta versus Tc/Th. `refrigerator`: the reversed schematic
//! (work in) with the reversed Carnot cycle on P-V and COP = Tc/(Th - Tc). Physics in `crate::physics::heatengine`.
use super::build::n;
use super::physics::*;
use super::physics_look::{CARD_TITLE_DROP, auto_look, hide_world_scale, is_25d, put_plate_rect};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::heatengine as he;
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

const C_HOT: &str = "#ff6b6b";
const C_COLD: &str = "#58c4dd";
const C_WORK: &str = "#81c784";
const C_ADI: &str = "#ba68c8";
const C_ENG: &str = "#ffd166";

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_heatengine", "physics", 2, "Heat engines and refrigerators. `mode` `cycle` (default): an ideal-gas cycle on a P-V diagram, `kind` `carnot` (two isotherms and two adiabats; defaults Th 600 K, Tc 300 K, gamma 5/3), `otto` (two adiabats and two isochores; `ratio` = compression ratio, default 8; defaults Th 1500 K = peak, Tc 300 K = intake, gamma 7/5) or `rectangle` (two isochores and two isobars; `ratio` = V2/V1, default 2; Th = hottest corner 1200 K, Tc = coldest corner 300 K; Cv from `gamma`, 5/3 monatomic or 7/5 diatomic). The corner states come from P V = n R T and P V^gamma = const, each leg's heat from the first law (dU + integral P dV), and Qh, Qc, W = Qh - Qc are summed over the legs. The closed loop has direction arrows, the enclosed area is shaded as W, and the readouts show eta = W/Qh next to the closed form (Carnot 1 - Tc/Th, Otto 1 - r^(1-gamma), the rectangle formula): they agree. `carnot`: Th and Tc, eta = 1 - Tc/Th, a reservoir / engine / reservoir schematic (arrow widths proportional to Qh, W, Qc; `heat` = Qh in J) and eta against Tc/Th with the operating point. `refrigerator`: COP = Tc/(Th - Tc) with the reversed schematic (work in; `heat` = Qc taken from the cold side in J), the reversed Carnot cycle (counter-clockwise) on P-V, and COP of a heat pump Th/(Th - Tc). Axes are P in kPa and V in litres (both from zero). Tc >= Th and non-positive temperatures are refused. Returns the heats, W, eta, COP, the corner states and the map to the scene.", HeatArgs, r#"{"id":"he","mode":"cycle"}"#, phys_heatengine)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HeatArgs {
    /// Id prefix (default `he`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `cycle` (default), `carnot` or `refrigerator`.
    pub mode: Option<String>,
    /// Mode `cycle` only: `carnot` (default), `otto` or `rectangle`.
    pub kind: Option<String>,
    /// Heat capacity ratio Cp/Cv of the gas (default 5/3 for carnot and rectangle, 7/5 for otto; between 1 and 2). Not in mode `carnot`.
    pub gamma: Option<f64>,
    /// Hot temperature in K (default 600; otto 1500; rectangle 1200). For otto the peak temperature, for the rectangle the hottest corner.
    pub th: Option<f64>,
    /// Cold temperature in K (default 300). Must be lower than `th`.
    pub tc: Option<f64>,
    /// Carnot / refrigerator: isothermal expansion ratio V_B/V_A (default 2). Otto: compression ratio (default 8). Rectangle: V2/V1 (default 2; th/tc must exceed it).
    pub ratio: Option<f64>,
    /// Smallest volume in litres (default 1; refrigerator 5). Not in mode `carnot`.
    pub v_min: Option<f64>,
    /// Amount of gas in mol (default 0.1). Modes `cycle` only (the other modes size it from `heat`).
    pub n_mol: Option<f64>,
    /// Modes `carnot` (heat Qh taken from the hot reservoir) and `refrigerator` (heat Qc taken from the cold side), in J (default 1000).
    pub heat: Option<f64>,
    /// Drawing area `[x_min, y_min, x_max, y_max]` in world metres (default: inset in the world).
    pub rect: Option<[f64; 4]>,
    /// Drawing area `[width, height]` in metres, centred in the world (instead of `rect`).
    pub size: Option<[f64; 2]>,
    /// Look: `2.5d` (default; inherits the world's `style`) or `flat`.
    pub style: Option<String>,
    /// Fade every object this tool created out over 0.45 s at the end (default false).
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline).
    pub start: Option<f64>,
}

fn trim(v: f64) -> String {
    let s = format!("{v:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" {
        "0".into()
    } else {
        s.into()
    }
}
fn fin(v: f64, what: &str) -> Result<f64> {
    if v.is_finite() {
        Ok(v)
    } else {
        Err(ToolError(format!("{what} must be a finite number")))
    }
}
/// Heat in J, or kJ from 1000 J.
fn fq(q: f64) -> String {
    let a = q.abs();
    if a >= 1000.0 {
        format!("{:.2} kJ", q / 1000.0)
    } else if a >= 100.0 {
        format!("{:.0} J", q)
    } else {
        format!("{:.1} J", q)
    }
}
fn fk(t: f64) -> String {
    format!("{} K", trim((t * 10.0).round() / 10.0))
}

#[derive(Clone, Copy)]
struct Card {
    r: [f64; 4],
    sx: f64,
    sy: f64,
}
impl Card {
    fn w(&self) -> f64 {
        (self.r[2] - self.r[0]) * self.sx
    }
    fn h(&self) -> f64 {
        (self.r[3] - self.r[1]) * self.sy
    }
    fn pt(&self, x: f64, y: f64) -> [String; 2] {
        [n(self.r[0] + x / self.sx), n(self.r[1] + y / self.sy)]
    }
}

struct Ctx {
    id: String,
    wid: String,
    created: Vec<String>,
}
impl Ctx {
    fn add(&mut self, d: &mut Doc, v: Value, fade: bool, at: f64) -> Result<String> {
        let id = v["id"].as_str().unwrap_or_default().to_string();
        fresh_check(d, &id)?;
        put(d, v);
        reveal(d, &id, at, 0.8, fade);
        self.created.push(id.clone());
        Ok(id)
    }
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, d: &mut Doc, name: &str, text: &str, at: [String; 2], color: &str, align: &str, t: f64) -> Result<String> {
        let v = text_obj(&format!("{}_{name}", self.id), &self.wid.clone(), text, at, 17.0, color, align);
        self.add(d, v, false, t)
    }
    /// A tick label (exempt from the unit lint: the axis title carries the unit).
    fn tick(&mut self, d: &mut Doc, name: &str, text: &str, at: [String; 2], align: &str, t: f64) -> Result<String> {
        let mut v = text_obj(&format!("{}_{name}", self.id), &self.wid.clone(), text, at, 17.0, C_MUTED, align);
        v["label"] = json!("tick label");
        self.add(d, v, false, t)
    }
    #[allow(clippy::too_many_arguments)]
    fn seg(&mut self, d: &mut Doc, name: &str, from: [String; 2], to: [String; 2], color: &str, width: f64, dash: bool, label: &str, t: f64) -> Result<String> {
        let mut v = seg_obj(&format!("{}_{name}", self.id), &self.wid.clone(), from, to, color, width, false);
        v["label"] = json!(label);
        if dash {
            v["dash"] = json!([8, 6]);
        }
        self.add(d, v, false, t)
    }
    /// An arrow plus its label text `{id}_{name}_lbl` placed at `at`.
    #[allow(clippy::too_many_arguments)]
    fn arrow(&mut self, d: &mut Doc, name: &str, from: [String; 2], to: [String; 2], color: &str, width: f64, label: &str, at: [String; 2], align: &str, t: f64) -> Result<()> {
        let mut v = seg_obj(&format!("{}_{name}", self.id), &self.wid.clone(), from, to, color, width, true);
        v["label"] = json!(label);
        self.add(d, v, false, t)?;
        self.text(d, &format!("{name}_lbl"), label, at, color, align, t)?;
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    fn line(&mut self, d: &mut Doc, name: &str, label: &str, pts: Vec<[String; 2]>, color: &str, width: f64, dash: bool, t: f64) -> Result<String> {
        let mut v = json!({"id": format!("{}_{name}", self.id), "label": label, "type": "polyline", "on": self.wid, "closed": false, "color": color, "width": width, "points": pts});
        if dash {
            v["dash"] = json!([8, 6]);
        }
        self.add(d, v, false, t)
    }
    #[allow(clippy::too_many_arguments)]
    fn poly(&mut self, d: &mut Doc, name: &str, label: &str, pts: Vec<[String; 2]>, color: &str, opacity: f64, outline: f64, t: f64) -> Result<String> {
        let v = json!({"id": format!("{}_{name}", self.id), "label": label, "type": "polygon", "on": self.wid, "closed": true, "color": color, "width": outline, "fill": color, "fill_opacity": opacity, "points": pts});
        self.add(d, v, true, t)
    }
    #[allow(clippy::too_many_arguments)]
    fn dot(&mut self, d: &mut Doc, name: &str, label: &str, at: [String; 2], radius: f64, color: &str, t: f64) -> Result<String> {
        self.add(d, json!({"id": format!("{}_{name}", self.id), "label": label, "type": "point", "on": self.wid, "x": at[0], "y": at[1], "radius": radius, "color": color}), true, t)
    }
}

/// Axis maximum: the first multiple of a nice step at or above `v`.
fn axis_max(v: f64) -> (f64, f64) {
    let step = nice_step(v / 6.0);
    ((v / step - 1e-9).ceil().max(1.0) * step, step)
}

fn leg_color(q: f64, scale: f64) -> &'static str {
    if q.abs() <= 1e-7 * scale {
        C_ADI
    } else if q > 0.0 {
        C_HOT
    } else {
        C_COLD
    }
}

struct PvOut {
    map: Value,
}

/// Draw the P-V diagram of `cy` (clockwise engine or reversed) in the pixel box `bx = [x0, y0, x1, y1]` of card `cd`.
#[allow(clippy::too_many_arguments)]
fn draw_pv(c: &mut Ctx, d: &mut Doc, cd: &Card, bx: [f64; 4], cy: &he::Cycle, sm: &he::Summary, compact: bool, w_text: &str, t: f64) -> Result<PvOut> {
    let pts = cy.loop_points();
    let (vmax_d, pmax_d) = (pts.iter().map(|q| q.0).fold(0.0, f64::max), pts.iter().map(|q| q.1).fold(0.0, f64::max));
    let vmax_l = vmax_d * 1e3;
    let pmax_k = pmax_d / 1e3;
    let (vax, vstep) = axis_max(vmax_l * 1.12);
    let (pax, pstep) = axis_max(pmax_k * 1.08);
    let (ox, oy) = (bx[0] + 70.0, bx[1] + 58.0);
    let (pw, ph) = (bx[2] - 20.0 - ox, bx[3] - 40.0 - oy);
    let (kv, kp) = (pw / vax, ph / pax);
    let pxf = |v_l: f64, p_kpa: f64| (ox + kv * v_l, oy + kp * p_kpa);
    // axes with ticks
    c.seg(d, "ax_v", cd.pt(ox, oy), cd.pt(ox + pw, oy), C_MUTED, 2.0, false, "volume axis", t)?;
    c.seg(d, "ax_p", cd.pt(ox, oy), cd.pt(ox, oy + ph), C_MUTED, 2.0, false, "pressure axis", t)?;
    let mut k = 0;
    while k as f64 * vstep <= vax * (1.0 + 1e-9) {
        let v = k as f64 * vstep;
        c.seg(d, &format!("tv{k}"), cd.pt(ox + kv * v, oy), cd.pt(ox + kv * v, oy - 8.0), C_MUTED, 2.0, false, "tick", t)?;
        c.tick(d, &format!("tv{k}_lbl"), &trim(v), cd.pt(ox + kv * v, oy - 24.0), "center", t)?;
        k += 1;
    }
    k = 0;
    while k as f64 * pstep <= pax * (1.0 + 1e-9) {
        let p = k as f64 * pstep;
        c.seg(d, &format!("tp{k}"), cd.pt(ox, oy + kp * p), cd.pt(ox - 8.0, oy + kp * p), C_MUTED, 2.0, false, "tick", t)?;
        c.tick(d, &format!("tp{k}_lbl"), &trim(p), cd.pt(ox - 14.0, oy + kp * p), "right", t)?;
        k += 1;
    }
    c.text(d, "ax_v_lbl", "V (L)", cd.pt(ox + pw, oy - 46.0), C_MUTED, "right", t)?;
    c.text(d, "ax_p_lbl", "P (kPa)", cd.pt(ox, oy + ph + 20.0), C_MUTED, "center", t)?;
    // the loop in px, the shaded area first so the curves lie on top
    let loop_px: Vec<(f64, f64)> = pts.iter().map(|&(v, p)| pxf(v * 1e3, p / 1e3)).collect();
    let (mut a2, mut cxs, mut cys) = (0.0, 0.0, 0.0);
    for i in 0..loop_px.len() {
        let (p, q) = (loop_px[i], loop_px[(i + 1) % loop_px.len()]);
        let cr = p.0 * q.1 - q.0 * p.1;
        a2 += cr;
        cxs += (p.0 + q.0) * cr;
        cys += (p.1 + q.1) * cr;
    }
    let (cen_x, cen_y) = (cxs / (3.0 * a2), cys / (3.0 * a2));
    c.poly(d, "area", "enclosed area = net work", loop_px.iter().map(|&(x, y)| cd.pt(x, y)).collect(), C_WORK, 0.30, 0.0, t)?;
    // boxes the leg labels must keep clear of: corner names, the shaded-area label, the axis labels
    let mut reserved: Vec<[f64; 4]> = vec![[ox + pw - 240.0, oy + ph - 32.0, ox + pw, oy + ph]];
    let mut corner_lbl: Vec<(f64, f64)> = vec![];
    for s in cy.corners.iter() {
        let (x, y) = pxf(s.v * 1e3, s.p / 1e3);
        let (dx, dy) = (x - cen_x, y - cen_y);
        let dl = (dx * dx + dy * dy).sqrt().max(1e-9);
        let (qx, mut qy) = (x + 20.0 * dx / dl, y + 20.0 * dy / dl);
        // two corners close together: push the later name away from the earlier one
        if let Some(&(px_, py_)) = corner_lbl.iter().find(|q| (q.0 - qx).abs() < 28.0 && (q.1 - qy).abs() < 28.0) {
            qy += if qy >= py_ { 28.0 - (qy - py_) } else { -(28.0 - (py_ - qy)) };
            let _ = px_;
        }
        corner_lbl.push((qx, qy));
        reserved.push([qx - 14.0, qy - 14.0, qx + 14.0, qy + 14.0]);
    }
    for (i, l) in cy.legs.iter().enumerate() {
        let path: Vec<(f64, f64)> = l.path(cy.gamma).iter().map(|&(v, p)| pxf(v * 1e3, p / 1e3)).collect();
        let scale = sm.legs.iter().map(|x| x.q.abs()).fold(0.0, f64::max);
        let col = leg_color(sm.legs[i].q, scale);
        c.line(d, &format!("leg{i}"), &format!("{} {}-{}", l.kind.name(), cy.names[i], cy.names[(i + 1) % cy.names.len()]), path.iter().map(|&(x, y)| cd.pt(x, y)).collect(), col, 4.0, false, t)?;
        // direction arrow at the middle of the leg
        let m = path.len() / 2;
        let (a, b) = (path[m - 4], path[m + 4]);
        let (mx, my) = path[m];
        let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt().max(1e-9);
        let (tx, ty) = ((b.0 - a.0) / len, (b.1 - a.1) / len);
        let ts_c = cy.temperatures();
        let heat = if leg_color(sm.legs[i].q, scale) == C_ADI {
            if compact { "adiabat".to_string() } else { format!("adiabat {}-{}", cy.names[i], cy.names[(i + 1) % cy.names.len()]) }
        } else {
            let dir = if sm.legs[i].q > 0.0 { "Q in" } else { "Q out" };
            if compact { dir.to_string() } else if l.kind == he::LegKind::Isotherm { format!("{dir} at {}", fk(ts_c[i])) } else { format!("{} {dir}", l.kind.name()) }
        };
        let tw = heat.chars().count() as f64 * 13.0;
        // try 16 directions at three distances; keep the nearest spot whose text box is clear of the curves, the corner names, the axes and the other labels
        let mut best: Option<(f64, f64, f64, &str)> = None;
        'search: for dist in [16.0, 24.0, 34.0, 46.0, 60.0, 80.0, 100.0, 125.0] {
            for k in 0..16 {
                let ang = std::f64::consts::TAU * k as f64 / 16.0;
                let (cs, sn) = (ang.cos(), ang.sin());
                let (lx, ly) = (mx + dist * cs, my + dist * sn);
                let al = if cs > 0.3 { "left" } else if cs < -0.3 { "right" } else { "center" };
                let x0 = match al { "left" => lx, "right" => lx - tw, _ => lx - tw / 2.0 };
                let bxr = [x0 - 4.0, ly - 14.0, x0 + tw + 4.0, ly + 14.0];
                if bxr[0] < ox + 4.0 || bxr[2] > ox + pw || bxr[1] < oy + 4.0 || bxr[3] > oy + ph {
                    continue;
                }
                let clear = |q: &(f64, f64)| q.0 < bxr[0] - 4.0 || q.0 > bxr[2] + 4.0 || q.1 < bxr[1] - 4.0 || q.1 > bxr[3] + 4.0;
                if !loop_px.iter().all(clear) || reserved.iter().any(|r| bxr[0] < r[2] && bxr[2] > r[0] && bxr[1] < r[3] && bxr[3] > r[1]) {
                    continue;
                }
                best = Some((lx, ly, 0.0, al));
                reserved.push(bxr);
                break 'search;
            }
        }
        if best.is_none() {
            'fb: for dist in [20.0, 40.0, 60.0, 90.0, 120.0, 160.0] {
                for k in 0..24 {
                    let ang = std::f64::consts::TAU * k as f64 / 24.0;
                    let (cs, sn) = (ang.cos(), ang.sin());
                    let (lx, ly) = (mx + dist * cs, my + dist * sn);
                    let al = if cs > 0.3 { "left" } else if cs < -0.3 { "right" } else { "center" };
                    let x0 = match al { "left" => lx, "right" => lx - tw, _ => lx - tw / 2.0 };
                    let bxr = [x0 - 4.0, ly - 14.0, x0 + tw + 4.0, ly + 14.0];
                    if bxr[0] < ox + 2.0 || bxr[2] > ox + pw + 10.0 || bxr[1] < oy + 2.0 || bxr[3] > oy + ph + 10.0 {
                        continue;
                    }
                    if reserved.iter().any(|r| bxr[0] < r[2] && bxr[2] > r[0] && bxr[1] < r[3] && bxr[3] > r[1]) {
                        continue;
                    }
                    best = Some((lx, ly, 0.0, al));
                    reserved.push(bxr);
                    break 'fb;
                }
            }
        }
        let (lx, ly, _, align) = best.unwrap_or((mx, my + 60.0, 0.0, "center"));
        let a_from = cd.pt(mx - 14.0 * tx, my - 14.0 * ty);
        let a_to = cd.pt(mx + 14.0 * tx, my + 14.0 * ty);
        let lbl_at = cd.pt(lx, ly);
        c.arrow(d, &format!("dir{i}"), a_from, a_to, col, 4.0, &heat, lbl_at, align, t)?;
    }
    // corners
    for (i, s) in cy.corners.iter().enumerate() {
        let (x, y) = pxf(s.v * 1e3, s.p / 1e3);
        c.dot(d, &format!("c{i}"), &format!("state {}", cy.names[i]), cd.pt(x, y), 6.0, C_TEXT, t)?;
        c.text(d, &format!("c{i}_lbl"), cy.names[i], cd.pt(corner_lbl[i].0, corner_lbl[i].1), C_TEXT, "center", t)?;
    }
    c.text(d, "wnet_lbl", &format!("shaded: {w_text}"), cd.pt(ox + pw - 4.0, oy + ph - 14.0), C_WORK, "right", t)?;
    Ok(PvOut {
        map: json!({"origin_world": [cd.r[0] + ox / cd.sx, cd.r[1] + oy / cd.sy], "world_per_l": kv / cd.sx, "world_per_kpa": kp / cd.sy,
            "v_axis_max_l": vax, "p_axis_max_kpa": pax, "area_id": format!("{}_area", c.id)}),
    })
}

/// Reservoir / engine / reservoir schematic. `fridge` reverses the heat arrows and brings the work in.
#[allow(clippy::too_many_arguments)]
fn draw_schematic(c: &mut Ctx, d: &mut Doc, cd: &Card, fridge: bool, th: f64, tc: f64, q_hot: f64, q_cold: f64, wk: f64, t: f64) -> Result<()> {
    let ch = cd.h();
    let bw = 190.0;
    let cx = bw / 2.0 + 14.0;
    let (hot_t, hot_b) = (ch - 62.0, ch - 118.0);
    let (cold_t, cold_b) = (96.0, 40.0);
    let eh = 70.0;
    let ce = (hot_b + cold_t) / 2.0;
    let (eng_t, eng_b) = (ce + eh / 2.0, ce - eh / 2.0);
    let ew = 140.0;
    c.text(d, "title", if fridge { "Refrigerator" } else { "Carnot engine" }, cd.pt(16.0, ch - CARD_TITLE_DROP), C_TEXT, "left", t)?;
    let boxp = |x0: f64, y0: f64, x1: f64, y1: f64| vec![cd.pt(x0, y0), cd.pt(x1, y0), cd.pt(x1, y1), cd.pt(x0, y1)];
    c.poly(d, "hot_box", "hot reservoir", boxp(cx - bw / 2.0, hot_b, cx + bw / 2.0, hot_t), C_HOT, 0.25, 3.0, t)?;
    c.poly(d, "cold_box", "cold reservoir", boxp(cx - bw / 2.0, cold_b, cx + bw / 2.0, cold_t), C_COLD, 0.25, 3.0, t)?;
    c.poly(d, "engine_box", "engine", boxp(cx - ew / 2.0, eng_b, cx + ew / 2.0, eng_t), C_ENG, 0.18, 3.0, t)?;
    c.text(d, "hot_name", "Hot reservoir", cd.pt(cx, hot_b + 38.0), C_HOT, "center", t)?;
    c.text(d, "hot_t", &format!("Th = {}", fk(th)), cd.pt(cx, hot_b + 15.0), C_HOT, "center", t)?;
    c.text(d, "cold_name", "Cold reservoir", cd.pt(cx, cold_b + 38.0), C_COLD, "center", t)?;
    c.text(d, "cold_t", &format!("Tc = {}", fk(tc)), cd.pt(cx, cold_b + 15.0), C_COLD, "center", t)?;
    c.text(d, "eng_name", if fridge { "Refrigerator" } else { "Engine" }, cd.pt(cx, ce + 12.0), C_ENG, "center", t)?;
    c.text(d, "eng_sub", if fridge { "(work in)" } else { "(work out)" }, cd.pt(cx, ce - 14.0), C_MUTED, "center", t)?;
    let qmax = q_hot.max(q_cold).max(wk);
    let wd = |q: f64| (18.0 * q / qmax).max(2.5);
    let ax = cx - 35.0;
    let lx = ax + 22.0;
    let g1 = (hot_b, eng_t);
    let g2 = (eng_b, cold_t);
    let mid = |g: (f64, f64)| (g.0 + g.1) / 2.0;
    // shaft ends sit inside the gap: the thick shaft's rounded tail must not poke into a box
    let inset = |q: f64| wd(q) / 2.0 + 4.0;
    // heat arrows: down for an engine, up for a refrigerator
    if !fridge {
        c.arrow(d, "qh", cd.pt(ax, g1.0 - inset(q_hot)), cd.pt(ax, g1.1 + 3.0), C_HOT, wd(q_hot), &format!("Qh = {}", fq(q_hot)), cd.pt(lx, mid(g1)), "left", t)?;
        c.arrow(d, "qc", cd.pt(ax, g2.0 - inset(q_cold)), cd.pt(ax, g2.1 + 3.0), C_COLD, wd(q_cold), &format!("Qc = {}", fq(q_cold)), cd.pt(lx, mid(g2)), "left", t)?;
        c.arrow(d, "w", cd.pt(cx + ew / 2.0 + 3.0, ce), cd.pt(cx + ew / 2.0 + 62.0, ce), C_WORK, wd(wk), &format!("W = {}", fq(wk)), cd.pt(cx + ew / 2.0 + 6.0, ce + 26.0), "left", t)?;
    } else {
        c.arrow(d, "qh", cd.pt(ax, g1.1 + inset(q_hot)), cd.pt(ax, g1.0 - 3.0), C_HOT, wd(q_hot), &format!("Qh = {}", fq(q_hot)), cd.pt(lx, mid(g1)), "left", t)?;
        c.arrow(d, "qc", cd.pt(ax, g2.1 + inset(q_cold)), cd.pt(ax, g2.0 - 3.0), C_COLD, wd(q_cold), &format!("Qc = {}", fq(q_cold)), cd.pt(lx, mid(g2)), "left", t)?;
        c.arrow(d, "w", cd.pt(cx + ew / 2.0 + 62.0, ce), cd.pt(cx + ew / 2.0 + 3.0, ce), C_WORK, wd(wk), &format!("W = {}", fq(wk)), cd.pt(cx + ew / 2.0 + 6.0, ce + 26.0), "left", t)?;
    }
    c.text(d, "note", "arrow widths ∝ the heats", cd.pt(16.0, 16.0), C_MUTED, "left", t)?;
    Ok(())
}

/// eta against Tc/Th with the operating point.
fn draw_eta_graph(c: &mut Ctx, d: &mut Doc, cd: &Card, ratio: f64, eta: f64, t: f64) -> Result<Value> {
    let (cw, ch) = (cd.w(), cd.h());
    c.text(d, "g_title", "Carnot efficiency η = 1 − Tc/Th", cd.pt(16.0, ch - CARD_TITLE_DROP), C_TEXT, "left", t)?;
    let (ox, oy) = (70.0, 58.0);
    let (pw, ph) = (cw - 70.0 - 30.0, ch - 58.0 - 88.0);
    let px = |x: f64, y: f64| cd.pt(ox + pw * x, oy + ph * y);
    c.seg(d, "g_ax_x", px(0.0, 0.0), px(1.0, 0.0), C_MUTED, 2.0, false, "ratio axis", t)?;
    c.seg(d, "g_ax_y", px(0.0, 0.0), px(0.0, 1.0), C_MUTED, 2.0, false, "efficiency axis", t)?;
    for k in 0..=5 {
        let v = k as f64 / 5.0;
        c.seg(d, &format!("g_tx{k}"), px(v, 0.0), cd.pt(ox + pw * v, oy - 8.0), C_MUTED, 2.0, false, "tick", t)?;
        c.tick(d, &format!("g_tx{k}_lbl"), &trim(v), cd.pt(ox + pw * v, oy - 24.0), "center", t)?;
        c.seg(d, &format!("g_ty{k}"), px(0.0, v), cd.pt(ox - 8.0, oy + ph * v), C_MUTED, 2.0, false, "tick", t)?;
        c.tick(d, &format!("g_ty{k}_lbl"), &trim(v), cd.pt(ox - 14.0, oy + ph * v), "right", t)?;
    }
    c.text(d, "g_xlab", "Tc/Th (ratio of temperatures in K)", cd.pt(ox + pw, oy - 46.0), C_MUTED, "right", t)?;
    c.text(d, "g_ylab", "η (efficiency)", cd.pt(16.0, oy + ph + 20.0), C_MUTED, "left", t)?;
    let curve: Vec<[String; 2]> = (0..=40).map(|i| {
        let x = i as f64 / 40.0;
        px(x, 1.0 - x)
    }).collect();
    c.line(d, "g_curve", "efficiency curve", curve, C_ENG, 4.0, false, t)?;
    c.seg(d, "g_gx", px(ratio, 0.0), px(ratio, eta), C_MUTED, 2.0, true, "guide to the ratio", t)?;
    c.seg(d, "g_gy", px(0.0, eta), px(ratio, eta), C_MUTED, 2.0, true, "guide to the efficiency", t)?;
    c.dot(d, "g_dot", "operating point", px(ratio, eta), 7.0, C_HOT, t)?;
    c.text(d, "g_pt_lbl", &format!("ratio = {:.2}, η = {:.2}", ratio, eta), cd.pt(ox + pw - 4.0, oy + ph - 18.0), C_HOT, "right", t)?;
    Ok(json!({"origin_world": [cd.r[0] + ox / cd.sx, cd.r[1] + oy / cd.sy], "world_per_unit_x": pw / cd.sx, "world_per_unit_y": ph / cd.sy}))
}

fn readout(c: &mut Ctx, d: &mut Doc, rr: &Card, cols: &[Vec<(String, &str)>], t: f64) -> Result<()> {
    let h = rr.h();
    c.text(d, "rd_title", "Readouts", rr.pt(16.0, h - CARD_TITLE_DROP), C_MUTED, "left", t)?;
    let tot = rr.w() - 16.0;
    let xs: Vec<f64> = if cols.len() == 2 { vec![0.0, 0.42 * tot] } else { vec![0.0] };
    let mut k = 0;
    for (ci, col) in cols.iter().enumerate() {
        for (i, (txt, colr)) in col.iter().enumerate() {
            k += 1;
            let v = text_obj(&format!("{}_rd{k}", c.id), &c.wid.clone(), txt, rr.pt(16.0 + xs[ci], h - 64.0 - 26.0 * i as f64), 17.0, colr, "left");
            c.add(d, v, false, t)?;
        }
    }
    Ok(())
}

fn phys_heatengine(s: &mut Session, a: HeatArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "he".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let mode = a.mode.clone().unwrap_or_else(|| "cycle".into());
    if !matches!(mode.as_str(), "cycle" | "carnot" | "refrigerator") {
        return Err(ToolError(format!("unknown mode `{mode}`: use `cycle`, `carnot` or `refrigerator`")));
    }
    let kind = a.kind.clone().unwrap_or_else(|| "carnot".into());
    if mode == "cycle" {
        if kind == "brayton" {
            return Err(ToolError("kind `brayton` is not supported: use `carnot`, `otto` or `rectangle`".into()));
        }
        if !matches!(kind.as_str(), "carnot" | "otto" | "rectangle") {
            return Err(ToolError(format!("unknown kind `{kind}`: use `carnot`, `otto` or `rectangle`")));
        }
        if a.heat.is_some() {
            return Err(ToolError("`heat` belongs to modes `carnot` and `refrigerator`; in mode `cycle` the size comes from `n_mol`".into()));
        }
    } else {
        if a.kind.is_some() {
            return Err(ToolError(format!("`kind` is only for mode `cycle` (mode `{mode}` is the Carnot cycle)")));
        }
        if a.n_mol.is_some() {
            return Err(ToolError(format!("`n_mol` is only for mode `cycle`: in mode `{mode}` the gas is sized from `heat`")));
        }
    }
    if mode == "carnot" && (a.gamma.is_some() || a.ratio.is_some() || a.v_min.is_some()) {
        return Err(ToolError("`gamma`, `ratio` and `v_min` do not matter for mode `carnot` (eta = 1 - Tc/Th only needs the two temperatures)".into()));
    }
    let kind_s = if mode == "cycle" { kind.as_str() } else { "carnot" };
    let th = fin(a.th.unwrap_or(match kind_s { "otto" => 1500.0, "rectangle" => 1200.0, _ => 600.0 }), "th")?;
    let tc = fin(a.tc.unwrap_or(300.0), "tc")?;
    if th <= 0.0 || tc <= 0.0 {
        return Err(ToolError(format!("temperatures must be positive kelvin (got Th = {} K, Tc = {} K): absolute zero is the floor", trim(th), trim(tc))));
    }
    if tc >= th {
        return Err(ToolError(format!("Tc must be lower than Th (got Th = {} K, Tc = {} K): a heat engine or refrigerator needs a colder reservoir (Tc >= Th gives eta <= 0 and an infinite or negative COP)", trim(th), trim(tc))));
    }
    let gamma = fin(a.gamma.unwrap_or(if kind_s == "otto" { 1.4 } else { 5.0 / 3.0 }), "gamma")?;
    if gamma <= 1.0 || gamma > 2.0 {
        return Err(ToolError(format!("gamma = Cp/Cv must be between 1 and 2 (got {}): 5/3 monatomic, 7/5 diatomic", trim(gamma))));
    }
    let ratio = fin(a.ratio.unwrap_or(if kind_s == "otto" { 8.0 } else { 2.0 }), "ratio")?;
    if ratio <= 1.0 {
        return Err(ToolError(format!("ratio must be above 1 (got {}): it is the volume ratio of the expansion or compression", trim(ratio))));
    }
    let v_min_l = fin(a.v_min.unwrap_or(if mode == "refrigerator" { 5.0 } else { 1.0 }), "v_min")?;
    check_pos(v_min_l, "v_min")?;
    let heat = fin(a.heat.unwrap_or(1000.0), "heat")?;
    check_pos(heat, "heat")?;
    let n_in = fin(a.n_mol.unwrap_or(0.1), "n_mol")?;
    check_pos(n_in, "n_mol")?;
    let v_min = v_min_l * 1e-3;
    if mode == "cycle" && kind_s == "otto" {
        let t2 = he::otto_t2(tc, ratio, gamma);
        if th <= t2 {
            return Err(ToolError(format!("Th = {} K is not above the temperature after compression Tc r^(gamma-1) = {} K: the isochoric leg would cool, not heat (raise `th`, lower `ratio` or `tc`)", trim(th), trim((t2 * 10.0).round() / 10.0))));
        }
    }
    if mode == "cycle" && kind_s == "rectangle" && th / tc <= ratio * (1.0 + 1e-9) {
        return Err(ToolError(format!("for the rectangle Th/Tc = {} must exceed the volume ratio {}: the corner pressure ratio Th/(Tc ratio) has to be above 1", trim(th / tc), trim(ratio))));
    }
    // the cycle, and for the schematic modes the gas amount that gives the asked heat
    let build = |nm: f64| -> he::Cycle {
        match kind_s {
            "otto" => he::otto_cycle(nm, gamma, th, tc, ratio, v_min),
            "rectangle" => he::rectangle_cycle(nm, gamma, tc, ratio, th / (tc * ratio), v_min),
            _ => he::carnot_cycle(nm, gamma, th, tc, ratio, v_min),
        }
    };
    let fridge = mode == "refrigerator";
    let n_mol = if mode == "cycle" {
        n_in
    } else {
        let unit = build(1.0);
        let su = if fridge { unit.reversed().analyse() } else { unit.analyse() };
        heat / su.qh
    };
    let base = build(n_mol);
    let cyc = if fridge { base.reversed() } else { base.clone() };
    let sm = cyc.analyse();
    // names: heat in from the hot side / out to the cold side for an engine; reversed for the refrigerator
    let (q_hot, q_cold, w_mag) = if fridge { (sm.qc, sm.qh, -sm.w) } else { (sm.qh, sm.qc, sm.w) };
    let eta = sm.eta;
    let eta_closed = match kind_s {
        "otto" => he::otto_eta(ratio, gamma),
        "rectangle" => he::rectangle_eta(th / (tc * ratio), ratio, gamma),
        _ => he::carnot_eta(th, tc),
    };
    let (cop, cop_hp) = (q_cold / w_mag, q_hot / w_mag);
    let (cop_closed, cop_hp_closed) = (he::cop_fridge(th, tc), he::cop_heatpump(th, tc));
    let loop_int = he::loop_integral(&cyc.loop_points()) * if fridge { -1.0 } else { 1.0 };
    let mut data = json!({});
    let mut created: Vec<String> = vec![];
    let mut end_s = 0.0;
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let look = is_25d(&w, &a.style)?;
        let (xw, yh) = (w.x[1] - w.x[0], w.y[1] - w.y[0]);
        let start = default_start(d, a.start);
        end_s = start + 1.5;
        let area = [w.x[0] + 0.04 * xw, w.y[0] + 0.05 * yh, w.x[1] - 0.04 * xw, w.y[1] - 0.05 * yh];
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
        let eps = 1e-9;
        if !rc.iter().all(|x| x.is_finite()) || rc[2] <= rc[0] || rc[3] <= rc[1] {
            return Err(ToolError("rect is [x_min, y_min, x_max, y_max] with max above min".into()));
        }
        if rc[0] < w.x[0] - eps || rc[2] > w.x[1] + eps || rc[1] < w.y[0] - eps || rc[3] > w.y[1] + eps {
            return Err(ToolError(format!("the drawing does not fit in the world: rect {:?} m is outside x {}..{} m, y {}..{} m", rc, n(w.x[0]), n(w.x[1]), n(w.y[0]), n(w.y[1]))));
        }
        let (rw, rh) = (rc[2] - rc[0], rc[3] - rc[1]);
        if rh * w.sy < 400.0 || rw * w.sx < 760.0 {
            return Err(ToolError(format!("the drawing area ({} by {} px) is too small for the diagram and the readouts (needs at least 760 by 400 px): enlarge `rect` or `size`", (rw * w.sx).round(), (rh * w.sy).round())));
        }
        hide_world_scale(d, &wid);
        let gx = 14.0 / w.sx;
        let gy = 14.0 / w.sy;
        let mk = |r: [f64; 4]| Card { r, sx: w.sx, sy: w.sy };
        let mut c = Ctx { id: id.clone(), wid: wid.clone(), created: vec![] };
        let cards: Vec<(&str, Card)> = if mode == "cycle" {
            let split = rc[0] + 0.62 * rw;
            vec![("pv", mk([rc[0], rc[1], split - gx / 2.0, rc[3]])), ("readout", mk([split + gx / 2.0, rc[1], rc[2], rc[3]]))]
        } else {
            let split = rc[0] + 0.42 * rw;
            let ysplit = rc[1] + 0.30 * rh;
            vec![("schematic", mk([rc[0], rc[1], split - gx / 2.0, rc[3]])), ("top", mk([split + gx / 2.0, ysplit + gy / 2.0, rc[2], rc[3]])), ("readout", mk([split + gx / 2.0, rc[1], rc[2], ysplit - gy / 2.0]))]
        };
        for (nm, cd) in &cards {
            let pid = format!("plate_{id}_{nm}");
            if look {
                put_plate_rect(d, &pid, &wid, &w, cd.r, start, &mut c.created)?;
            } else {
                let p = cd.r;
                let q = vec![[n(p[0]), n(p[1])], [n(p[2]), n(p[1])], [n(p[2]), n(p[3])], [n(p[0]), n(p[3])]];
                c.add(d, json!({"id": pid, "label": "panel", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 2, "points": q}), true, start)?;
            }
        }
        let card = |nm: &str| cards.iter().find(|x| x.0 == nm).map(|x| x.1).unwrap();
        let mut map = json!({"sx": w.sx, "sy": w.sy});
        let rr = card("readout");
        let w_text = format!("W = {}", fq(w_mag));
        match mode.as_str() {
            "cycle" => {
                let pc = card("pv");
                let (cw, ch) = (pc.w(), pc.h());
                let title = match kind_s {
                    "otto" => "Otto cycle on a P-V diagram (clockwise)",
                    "rectangle" => "Rectangle cycle on a P-V diagram (clockwise)",
                    _ => "Carnot cycle on a P-V diagram (clockwise)",
                };
                c.text(d, "title", title, pc.pt(16.0, ch - CARD_TITLE_DROP), C_TEXT, "left", start)?;
                let out = draw_pv(&mut c, d, &pc, [10.0, 6.0, cw - 10.0, ch - 52.0], &cyc, &sm, false, &w_text, start)?;
                map["pv"] = out.map;
                let mut l1: Vec<(String, &str)> = vec![(format!("{}, γ = {}", kind_s, trim(gamma)), C_ENG)];
                let ts = cyc.temperatures();
                for (i, st) in cyc.corners.iter().enumerate() {
                    l1.push((format!("{}: {:.0} kPa, {:.2} L, {}", cyc.names[i], st.p / 1e3, st.v * 1e3, fk(ts[i])), C_TEXT));
                }
                l1.push((format!("Qh = {} (heat in)", fq(sm.qh)), C_HOT));
                l1.push((format!("Qc = {} (heat out)", fq(sm.qc)), C_COLD));
                l1.push((format!("W = Qh − Qc = {}", fq(sm.w)), C_WORK));
                l1.push((format!("η = {:.4}", eta), C_ENG));
                l1.push((format!("closed form = {:.4}", eta_closed), C_ENG));
                let form = match kind_s {
                    "otto" => format!("η = 1 − 1/r^{}", trim(gamma - 1.0)),
                    "rectangle" => "η = R ΔP ΔV / (Cv V1 ΔP + Cp P2 ΔV)".to_string(),
                    _ => "η = 1 − Tc/Th".to_string(),
                };
                l1.push((form, C_MUTED));
                readout(&mut c, d, &rr, &[l1], start)?;
            }
            "carnot" => {
                let sc = card("schematic");
                draw_schematic(&mut c, d, &sc, false, th, tc, q_hot, q_cold, w_mag, start)?;
                let tp = card("top");
                map["graph"] = draw_eta_graph(&mut c, d, &tp, tc / th, eta_closed, start)?;
                let left = vec![(format!("η = {:.4}", eta), C_ENG), (format!("Tc/Th ratio = {:.3}", tc / th), C_MUTED), (format!("W = Qh − Qc = {}", fq(w_mag)), C_WORK)];
                let right = vec![(format!("closed form = {:.4}", eta_closed), C_ENG)];
                readout(&mut c, d, &rr, &[left, right], start)?;
            }
            _ => {
                let sc = card("schematic");
                draw_schematic(&mut c, d, &sc, true, th, tc, q_hot, q_cold, w_mag, start)?;
                let tp = card("top");
                let (cw, ch) = (tp.w(), tp.h());
                c.text(d, "pv_title", "Reversed Carnot, counter-clockwise", tp.pt(16.0, ch - CARD_TITLE_DROP), C_TEXT, "left", start)?;
                let out = draw_pv(&mut c, d, &tp, [10.0, 4.0, cw - 10.0, ch - 52.0], &cyc, &sm, true, &w_text, start)?;
                map["pv"] = out.map;
let left = vec![(format!("COP = {:.3}", cop), C_ENG), (format!("COP_hp = {:.3}", cop_hp), C_ENG), (format!("W = Qh − Qc = {}", fq(w_mag)), C_WORK)];
                let right = vec![(format!("closed form = {:.3}", cop_closed), C_ENG), (format!("closed form = {:.3}", cop_hp_closed), C_ENG)];
                readout(&mut c, d, &rr, &[left, right], start)?;
            }
        }
        let ts = cyc.temperatures();
        let corners: Vec<Value> = cyc.corners.iter().enumerate().map(|(i, st)| json!({"name": cyc.names[i], "p_kpa": st.p / 1e3, "v_l": st.v * 1e3, "t_k": ts[i]})).collect();
        let legs: Vec<Value> = cyc.legs.iter().enumerate().map(|(i, l)| json!({"kind": l.kind.name(), "q": sm.legs[i].q, "w": sm.legs[i].w, "du": sm.legs[i].du})).collect();
        data = json!({"mode": mode, "kind": kind_s, "gamma": gamma, "th": th, "tc": tc, "ratio": ratio, "n_mol": n_mol,
            "qh": q_hot, "qc": q_cold, "w": w_mag, "eta": if fridge { Value::Null } else { json!(eta) }, "eta_closed_form": eta_closed,
            "w_loop_integral": loop_int, "corners": corners, "legs": legs, "clockwise": !fridge, "map": map,
            "start": start, "end": r3(end_s)});
        if fridge {
            data["cop"] = json!(cop);
            data["cop_closed_form"] = json!(cop_closed);
            data["cop_heatpump"] = json!(cop_hp);
            data["cop_heatpump_closed_form"] = json!(cop_hp_closed);
        }
        if look {
            auto_look(d, &c.created, &[]);
        }
        created = c.created.clone();
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, end_s);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    let summary = if fridge {
        format!("refrigerator `{id}`: Th = {} K, Tc = {} K, COP = {:.3}, COP_hp = {:.3}, W in = {}, Qc = {}, Qh = {}", trim(th), trim(tc), cop, cop_hp, fq(w_mag), fq(q_cold), fq(q_hot))
    } else {
        format!("heat engine `{id}` ({kind_s}, {mode}): Qh = {}, Qc = {}, W = {}, eta = {:.4} (closed form {:.4})", fq(q_hot), fq(q_cold), fq(w_mag), eta, eta_closed)
    };
    Ok(Outcome::new(summary).created(created).data(data))
}
