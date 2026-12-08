//! Physics toolset: `phys_electrostatics`. Point charges (dipole, two like charges, three charges or your own) drawn as field
//! lines and equipotential lines, with a probe point that reads the potential by superposition `V = sum k q_i / r_i` (each term
//! shown) and the field vector `E`. The maths lives in `crate::physics::electrostatics`. Two cards: the picture (with a scale bar,
//! no unrelated axes) and the readouts.
use super::build::n;
use super::physics::*;
use super::physics_field::sci;
use super::physics_look::{CARD_TITLE_DROP, auto_look, glow_style, hide_world_scale, is_25d, lit_point, put_plate_rect, set_style};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::electrostatics as es;
use crate::physics::field::{path_len, point_at, trace_line, Charge, K};
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

const C_POS: &str = "#ef5350";
const C_NEG: &str = "#42a5f5";
const C_LINE: &str = "#ffd166";
const C_PROBE: &str = "#81c784";
const C_EVEC: &str = "#ba68c8";

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_electrostatics", "physics", 2, "Electrostatics of point charges: field lines plus equipotential lines (contours) and a probe point. `config`: `dipole` (default, +q and -q `d` apart), `like` (two equal charges) or `three` (+q, +q, -2q), with `q` in nC (default 2) and spacing `d` in m (default 4); or give your own `charges` [{x, y, q}] (x, y in m, q in nC, signed, 1 to 4). Field lines leave the positive charges (arrows show the direction; the number per charge is proportional to |q|) and end on negative ones or at the edge. Equipotentials (`contours` levels per sign, default 4, 0 to 6) are red for V > 0, blue for V < 0 and a dashed white line for V = 0; the levels are k q_max / rho with geometrically spaced rho. The `probe` [x, y] in m (default by config) reads the potential by superposition V = sum k q_i / r_i (k = 8.99e9 N m^2/C^2, every term listed with its r_i) and the field vector E = sum k q_i r_hat / r_i^2 (components, magnitude and direction, drawn as a purple arrow on the picture). The view is centred on the charges, `half_width` m on each side (default automatic) with a scale bar; there are no axes. 2.5D by default, `style: \"flat\"` opts out. Static picture (hold `hold` seconds). Refuses a probe on a charge, zero charges and a probe outside the view. Returns V, the terms, E, the levels and a map from metres to the scene.", ElectroArgs, r#"{"id":"es","config":"dipole","probe":[0,1.5]}"#, phys_electrostatics)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EsCharge {
    /// x in m.
    pub x: f64,
    /// y in m.
    pub y: f64,
    /// Charge in nC, signed, not zero.
    pub q: f64,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ElectroArgs {
    /// Id prefix (default `es`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `dipole` (default), `like` or `three`.
    pub config: Option<String>,
    /// Charge magnitude in nC for a `config` (default 2).
    pub q: Option<f64>,
    /// Spacing in m for a `config` (default 4).
    pub d: Option<f64>,
    /// Your own charges (1 to 4), replacing `config`.
    pub charges: Option<Vec<EsCharge>>,
    /// Probe point `[x, y]` in m (default: above the middle of the charges).
    pub probe: Option<[f64; 2]>,
    /// Equipotential levels per sign (default 4, 0 to 6).
    pub contours: Option<usize>,
    /// Field lines from the largest charge (default 8, 3 to 16); the others in proportion to |q|.
    pub lines: Option<usize>,
    /// Half the view width in m (default automatic, at least 3).
    pub half_width: Option<f64>,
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
    /// Seconds the finished picture stays after it appears (default 3).
    pub hold: Option<f64>,
}

fn trim(v: f64) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" { "0".into() } else { s.into() }
}
fn sg(v: f64) -> String {
    if v == 0.0 || !v.is_finite() {
        return "0".into();
    }
    let d = (2 - v.abs().log10().floor() as i32).clamp(0, 6) as usize;
    let s = format!("{v:.d$}");
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
    if s == "-0" { "0".into() } else { s }
}
fn signed(v: f64) -> String {
    if v > 0.0 { format!("+{}", sg(v)) } else { sg(v) }
}
/// A potential in V or kV, 3 significant digits, signed.
fn fv(v: f64) -> String {
    let (x, u) = if v.abs() >= 1000.0 { (v / 1000.0, "kV") } else { (v, "V") };
    format!("{} {u}", signed(x))
}
fn fin(v: f64, what: &str) -> Result<f64> {
    if v.is_finite() { Ok(v) } else { Err(ToolError(format!("{what} must be a finite number"))) }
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
    fn text(&mut self, d: &mut Doc, name: &str, text: &str, at: [String; 2], color: &str, align: &str, t: f64) -> Result<()> {
        let v = text_obj(&format!("{}_{name}", self.id), &self.wid.clone(), text, at, 17.0, color, align);
        self.add(d, v, false, t)?;
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    fn line(&mut self, d: &mut Doc, name: &str, label: &str, pts: Vec<[String; 2]>, closed: bool, color: &str, width: f64, dash: bool, t: f64) -> Result<String> {
        let mut v = json!({"id": format!("{}_{name}", self.id), "label": label, "type": "polyline", "on": self.wid, "closed": closed, "color": color, "width": width, "points": pts});
        if dash {
            v["dash"] = json!([8, 6]);
        }
        self.add(d, v, false, t)
    }
    #[allow(clippy::too_many_arguments)]
    fn rect(&mut self, d: &mut Doc, name: &str, label: &str, c: &Card, b: [f64; 4], color: &str, op: f64, edge: &str, ew: f64, t: f64) -> Result<()> {
        let pts = vec![c.pt(b[0], b[1]), c.pt(b[2], b[1]), c.pt(b[2], b[3]), c.pt(b[0], b[3])];
        let mut v = json!({"id": format!("{}_{name}", self.id), "label": label, "type": "polygon", "on": self.wid, "closed": true, "color": edge, "width": ew, "points": pts});
        if op > 0.0 {
            v["fill"] = json!(color);
            v["fill_opacity"] = json!(op);
        }
        self.add(d, v, false, t)?;
        Ok(())
    }
}

/// The picture frame: maps metres to card pixels.
#[derive(Clone, Copy)]
struct View {
    c: Card,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    cx: f64,
    cy: f64,
    hx: f64,
    hy: f64,
}
impl View {
    fn px(&self, p: [f64; 2]) -> (f64, f64) {
        (self.x0 + (p[0] - (self.cx - self.hx)) / (2.0 * self.hx) * (self.x1 - self.x0), self.y0 + (p[1] - (self.cy - self.hy)) / (2.0 * self.hy) * (self.y1 - self.y0))
    }
    fn at(&self, p: [f64; 2]) -> [String; 2] {
        let (a, b) = self.px(p);
        self.c.pt(a, b)
    }
    fn bounds(&self) -> [f64; 4] {
        [self.cx - self.hx, self.cy - self.hy, self.cx + self.hx, self.cy + self.hy]
    }
    /// The card point a pixel offset `(dx, dy)` from the metre point `p`.
    fn off(&self, p: [f64; 2], dx: f64, dy: f64) -> [String; 2] {
        let (a, b) = self.px(p);
        self.c.pt(a + dx, b + dy)
    }
}

/// Points every few px along a pixel polyline (obstacles for label placement).
fn sample_px(pts: &[(f64, f64)], out: &mut Vec<(f64, f64)>) {
    for w in pts.windows(2) {
        let l = (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
        let k = (l / 5.0).ceil().max(1.0) as usize;
        for i in 0..k {
            let t = i as f64 / k as f64;
            out.push((w[0].0 + t * (w[1].0 - w[0].0), w[0].1 + t * (w[1].1 - w[0].1)));
        }
    }
    if let Some(l) = pts.last() {
        out.push(*l);
    }
}
/// How many obstacle points fall inside the box (centre, half sizes).
fn hits(obst: &[(f64, f64)], cx: f64, cy: f64, hw: f64, hh: f64) -> usize {
    obst.iter().filter(|p| (p.0 - cx).abs() < hw && (p.1 - cy).abs() < hh).count()
}

fn dedupe(pts: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut v: Vec<[f64; 2]> = vec![];
    for p in pts {
        if v.last().is_none_or(|l| (l[0] - p[0]).hypot(l[1] - p[1]) > 1e-9) {
            v.push(*p);
        }
    }
    v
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

fn phys_electrostatics(s: &mut Session, a: ElectroArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "es".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let hold = fin(a.hold.unwrap_or(3.0), "hold")?;
    if hold <= 0.0 {
        return Err(ToolError("hold must be positive".into()));
    }
    // ---------------------------------------------------------------- charges
    let config = a.config.clone().unwrap_or_else(|| "dipole".into()).to_lowercase();
    let (charges, cfg_name): (Vec<Charge>, String) = if let Some(cs) = &a.charges {
        if a.config.is_some() || a.q.is_some() || a.d.is_some() {
            return Err(ToolError("`charges` replaces `config`, `q` and `d`: give one or the other".into()));
        }
        if cs.is_empty() || cs.len() > 4 {
            return Err(ToolError(format!("give 1 to 4 charges (got {})", cs.len())));
        }
        if cs.iter().any(|c| !(c.x.is_finite() && c.y.is_finite() && c.q.is_finite() && c.q != 0.0)) {
            return Err(ToolError("each charge needs finite x, y and a non-zero q (nC)".into()));
        }
        for i in 0..cs.len() {
            for j in 0..i {
                if (cs[i].x - cs[j].x).hypot(cs[i].y - cs[j].y) < 0.3 {
                    return Err(ToolError(format!("charges {} and {} are closer than 0.3 m: spread them out so the drawing stays readable", j + 1, i + 1)));
                }
            }
        }
        (cs.iter().map(|c| Charge { x: c.x, y: c.y, q: c.q * 1e-9 }).collect(), "custom".into())
    } else {
        let q = fin(a.q.unwrap_or(2.0), "q")?;
        let dd = fin(a.d.unwrap_or(4.0), "d")?;
        if q <= 0.0 || dd <= 0.0 {
            return Err(ToolError("q (nC) and d (m) must be positive".into()));
        }
        let cs = es::preset(&config, q * 1e-9, dd).ok_or_else(|| ToolError(format!("unknown config `{config}` (`dipole`, `like` or `three`)")))?;
        (cs, config.clone())
    };
    let ncont = a.contours.unwrap_or(4);
    if ncont > 6 {
        return Err(ToolError("contours: 0 to 6 levels per sign".into()));
    }
    let nlines = a.lines.unwrap_or(8);
    if !(3..=16).contains(&nlines) {
        return Err(ToolError("lines: 3 to 16 field lines from the largest charge".into()));
    }
    let (minx, maxx) = charges.iter().fold((f64::MAX, f64::MIN), |m, c| (m.0.min(c.x), m.1.max(c.x)));
    let (miny, maxy) = charges.iter().fold((f64::MAX, f64::MIN), |m, c| (m.0.min(c.y), m.1.max(c.y)));
    let (cx, cy) = ((minx + maxx) / 2.0, (miny + maxy) / 2.0);
    let dd = a.d.unwrap_or(4.0);
    let probe = a.probe.unwrap_or(match cfg_name.as_str() {
        "three" => [0.0, -0.4 * dd],
        "like" | "dipole" => [0.0, 0.4 * dd],
        _ => [cx, cy + 0.5 * (maxy - miny).max(2.0)],
    });
    if !(probe[0].is_finite() && probe[1].is_finite()) {
        return Err(ToolError("probe must be two finite numbers [x, y] in m".into()));
    }
    if let Some(c) = charges.iter().find(|c| es::dist(c, probe) < 0.25) {
        return Err(ToolError(format!("the probe is within 0.25 m of the charge at ({}, {}) where V and E blow up: move it", trim(c.x), trim(c.y))));
    }

    let mut created: Vec<String> = vec![];
    let mut data = json!({});
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let look = is_25d(&w, &a.style)?;
        let (xw, yh) = (w.x[1] - w.x[0], w.y[1] - w.y[0]);
        let start = default_start(d, a.start);
        let t_end = start + 0.8 + hold;
        let area = [w.x[0] + 0.04 * xw, w.y[0] + 0.05 * yh, w.x[1] - 0.04 * xw, w.y[1] - 0.05 * yh];
        let rc = match (a.rect, a.size) {
            (Some(_), Some(_)) => return Err(ToolError("give `rect` or `size`, not both".into())),
            (Some(r), None) => r,
            (None, Some(sz)) => {
                check_pos(sz[0], "size width")?;
                check_pos(sz[1], "size height")?;
                let (mx, my) = ((area[0] + area[2]) / 2.0, (area[1] + area[3]) / 2.0);
                [mx - sz[0] / 2.0, my - sz[1] / 2.0, mx + sz[0] / 2.0, my + sz[1] / 2.0]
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
        if rh * w.sy < 430.0 || rw * w.sx < 760.0 {
            return Err(ToolError(format!("the drawing area ({} by {} px) is too small for the picture and readouts (needs at least 760 by 430 px): enlarge `rect` or `size`", (rw * w.sx).round(), (rh * w.sy).round())));
        }
        hide_world_scale(d, &wid);
        let gx = 14.0 / w.sx;
        let split = rc[0] + 0.57 * rw;
        let mk = |r: [f64; 4]| Card { r, sx: w.sx, sy: w.sy };
        let pc = mk([rc[0], rc[1], split - gx / 2.0, rc[3]]);
        let rd = mk([split + gx / 2.0, rc[1], rc[2], rc[3]]);
        let mut c = Ctx { id: id.clone(), wid: wid.clone(), created: vec![] };
        for (nm, cd) in [("picture", pc), ("readout", rd)] {
            let pid = format!("plate_{id}_{nm}");
            if look {
                put_plate_rect(d, &pid, &wid, &w, cd.r, start, &mut c.created)?;
            } else {
                let p = cd.r;
                let q4 = vec![[n(p[0]), n(p[1])], [n(p[2]), n(p[1])], [n(p[2]), n(p[3])], [n(p[0]), n(p[3])]];
                c.add(d, json!({"id": pid, "label": "panel", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 2, "points": q4}), true, start)?;
            }
        }
        // the view: a pixel box in the picture card, with the metres it shows
        let (vx0, vy0, vx1, vy1) = (18.0, 18.0, pc.w() - 18.0, pc.h() - 64.0);
        let aspect = (vy1 - vy0) / (vx1 - vx0);
        let need_x = charges.iter().map(|q| (q.x - cx).abs()).chain([(probe[0] - cx).abs()]).fold(0.0, f64::max);
        let need_y = charges.iter().map(|q| (q.y - cy).abs()).chain([(probe[1] - cy).abs()]).fold(0.0, f64::max);
        let auto = (2.2 * need_x).max(1.8 * need_y / aspect).max(3.0);
        let hx = match a.half_width {
            Some(h) => {
                check_pos(h, "half_width")?;
                h
            }
            None => auto,
        };
        let hy = hx * aspect;
        let view = View { c: pc, x0: vx0, y0: vy0, x1: vx1, y1: vy1, cx, cy, hx, hy };
        if charges.iter().any(|q| (q.x - cx).abs() > hx * 0.94 || (q.y - cy).abs() > hy * 0.94) {
            return Err(ToolError("a charge is outside the view: raise `half_width`".into()));
        }
        if (probe[0] - cx).abs() > hx * 0.97 || (probe[1] - cy).abs() > hy * 0.97 {
            return Err(ToolError(format!("the probe ({}, {}) m is outside the view (x {}..{} m, y {}..{} m): move it or raise `half_width`", trim(probe[0]), trim(probe[1]), trim(cx - hx), trim(cx + hx), trim(cy - hy), trim(cy + hy))));
        }
        let b = view.bounds();
        let rh_px = rd.h();
        c.text(d, "title", match cfg_name.as_str() {
            "dipole" => "Dipole: field and equipotentials",
            "like" => "Two like charges: field and potential",
            "three" => "Three charges: field and potential",
            _ => "Point charges: field and potential",
        }, pc.pt(16.0, pc.h() - CARD_TITLE_DROP), C_TEXT, "left", start)?;
        c.rect(d, "view", "picture area", &pc, [vx0, vy0, vx1, vy1], "#0b1224", 0.9, C_MUTED, 1.5, start)?;

        // ---- equipotentials
        let levels = es::levels(&charges, hx, ncont);
        let mut n_eq = 0usize;
        let mut obst: Vec<(f64, f64)> = vec![];
        let mut obst_eq: Vec<(f64, f64)> = vec![];
        let mut obst_hard: Vec<(f64, f64)> = vec![];
        let ny = (150.0 * aspect).round().max(20.0) as usize;
        for (li, lv) in levels.iter().enumerate() {
            let (col, dash) = if lv.abs() < 1e-9 { ("#f5f5f5", true) } else if *lv > 0.0 { ("#ff8a65", false) } else { ("#64b5f6", false) };
            for (k, ct) in es::contours(&charges, b, *lv, 150, ny).iter().enumerate() {
                let pts: Vec<[String; 2]> = thin(&ct.pts, 140).iter().map(|q| view.at(*q)).collect();
                let pp: Vec<(f64, f64)> = thin(&ct.pts, 140).iter().map(|q| view.px(*q)).collect();
                sample_px(&pp, if dash { &mut obst } else { &mut obst_eq });
                c.line(d, &format!("eq{li}_{k}"), "equipotential line", pts, ct.closed, col, 2.0, dash, start)?;
                n_eq += 1;
            }
        }
        // ---- field lines
        let qmax = charges.iter().map(|q| q.q.abs()).fold(0.0, f64::max);
        let net: f64 = charges.iter().map(|q| q.q).sum();
        let sign = if net < 0.0 { -1.0 } else { 1.0 };
        let ds = 0.04 * hx;
        let r0 = (0.07 * hx).clamp(0.2, 0.45);
        let dir = |p: [f64; 2]| es::field(&charges, p);
        let mut nfl = 0usize;
        for (ci, q) in charges.iter().enumerate() {
            if q.q.signum() != sign {
                continue;
            }
            let cnt = ((nlines as f64 * q.q.abs() / qmax).round() as usize).max(3);
            let sinks: Vec<[f64; 2]> = charges.iter().filter(|o| o.q.signum() != sign).map(|o| [o.x, o.y]).collect();
            for k in 0..cnt {
                let th = (k as f64 + 0.5) * std::f64::consts::TAU / cnt as f64;
                let st = [q.x + r0 * th.cos(), q.y + r0 * th.sin()];
                let raw = dedupe(&trace_line(&dir, st, sign, ds, 1500, b, &sinks, 0.8 * r0, false));
                if raw.len() < 4 || path_len(&raw) < 3.0 * r0 {
                    continue;
                }
                let pts: Vec<[String; 2]> = thin(&raw, 90).iter().map(|q| view.at(*q)).collect();
                let pp: Vec<(f64, f64)> = thin(&raw, 90).iter().map(|q| view.px(*q)).collect();
                sample_px(&pp, &mut obst);
                let lid = c.line(d, &format!("fl{ci}_{k}"), "field line", pts, false, C_LINE, 2.0, false, start)?;
                if look {
                    set_style(d, &lid, glow_style(C_LINE, 8.0, 0.7));
                }
                let (mid, u) = point_at(&raw, 0.4 * path_len(&raw));
                let ud = [sign * u[0], sign * u[1]];
                // a small filled triangle pointing along the field
                let la = 15.0 * 2.0 * hx / (vx1 - vx0);
                let nrm = [-ud[1], ud[0]];
                let (tip, b1, b2) = ([mid[0] + 0.5 * la * ud[0], mid[1] + 0.5 * la * ud[1]], [mid[0] - 0.5 * la * ud[0] + 0.4 * la * nrm[0], mid[1] - 0.5 * la * ud[1] + 0.4 * la * nrm[1]], [mid[0] - 0.5 * la * ud[0] - 0.4 * la * nrm[0], mid[1] - 0.5 * la * ud[1] - 0.4 * la * nrm[1]]);
                let tri = json!({"id": format!("{id}_fa{ci}_{k}"), "label": "field line arrowhead", "type": "polygon", "on": wid, "closed": true, "color": C_LINE, "width": 1, "fill": C_LINE, "fill_opacity": 1.0, "points": [view.at(tip), view.at(b1), view.at(b2)]});
                c.add(d, tri, false, start)?;
                nfl += 1;
            }
        }
        // ---- charges
        let bar_px0 = nice_step(hx / 4.0) / (2.0 * hx) * (vx1 - vx0);
        // the probe and its E arrow are obstacles for the charge labels too
        {
            let (qpx, qpy) = view.px(probe);
            let e0 = es::field(&charges, probe);
            let m0 = e0[0].hypot(e0[1]);
            let u0 = if m0 > 0.0 { [e0[0] / m0, e0[1] / m0] } else { [0.0, 0.0] };
            for t in 0..=18 {
                obst_hard.push((qpx + 5.0 * t as f64 * u0[0], qpy + 5.0 * t as f64 * u0[1]));
            }
            for (ox, oy) in [(0.0, 0.0), (8.0, 0.0), (-8.0, 0.0), (0.0, 8.0), (0.0, -8.0)] {
                obst_hard.push((qpx + ox, qpy + oy));
            }
        }
        let mut lbl_boxes: Vec<(f64, f64, f64, f64)> = vec![(vx0 + 22.0 + bar_px0 / 2.0, vy0 + 42.0, bar_px0 / 2.0 + 24.0, 30.0)];
        for (i, q) in charges.iter().enumerate() {
            let pos = q.q > 0.0;
            let col = if pos { C_POS } else { C_NEG };
            let at = view.at([q.x, q.y]);
            let pid = format!("{id}_q{}", i + 1);
            c.add(d, json!({"id": pid, "label": if pos { "positive charge" } else { "negative charge" }, "type": "point", "on": wid, "x": at[0], "y": at[1], "radius": 14, "color": col}), true, start)?;
            if look {
                lit_point(d, &pid, col);
            }
            let sg_id = format!("q{}_sign", i + 1);
            let sv = text_obj(&format!("{id}_{sg_id}"), &wid, if pos { "+" } else { "-" }, view.off([q.x, q.y], 0.0, 0.0), 22.0, "#ffffff", "center");
            c.add(d, sv, false, start)?;
            let ltxt = format!("q{} = {} nC", i + 1, signed(q.q * 1e9));
            let hw = 12.0 * ltxt/*chars*/.chars().count() as f64 / 2.0 + 6.0;
            let (qx, qy) = view.px([q.x, q.y]);
            // the label goes where the fewest field lines / dashed V = 0 pass: the best of 8 spots around the charge
            let side = hw + 22.0;
            let mut cands: Vec<(f64, f64)> = vec![];
            for e in [0.0, 30.0] {
                cands.extend([(0.0, 28.0 + e), (0.0, -44.0 - e), (side + e, -8.0), (-side - e, -8.0), (side - 6.0 + e, 28.0 + e), (-side + 6.0 - e, 28.0 + e), (side - 6.0 + e, -44.0 - e), (-side + 6.0 - e, -44.0 - e)]);
            }
            let mut best = (f64::MAX, cands[0]);
            for (ci, (ox, ly)) in cands.iter().enumerate() {
                let ci = ci % 8 + if ci >= 8 { 8 } else { 0 };
                let (bx, by) = (qx + ox, qy + ly + 11.0);
                let mut sc = hits(&obst, bx, by, hw + 3.0, 17.0) as f64 * 10.0 + ci as f64 * 0.5;
                if bx - hw < vx0 + 4.0 || bx + hw > vx1 - 4.0 || by - 15.0 < vy0 + 4.0 || by + 15.0 > vy1 - 4.0 {
                    sc += 1000.0;
                }
                for b in &lbl_boxes {
                    if (b.0 - bx).abs() < b.2 + hw && (b.1 - by).abs() < b.3 + 15.0 {
                        sc += 500.0;
                    }
                }
                sc += 400.0 * (hits(&obst_hard, bx, by, hw + 6.0, 20.0) > 0) as u8 as f64;
                sc += hits(&obst_eq, bx, by, hw + 3.0, 17.0) as f64 * 0.25;
                for (j, o) in charges.iter().enumerate() {
                    if j != i {
                        let (ox2, oy2) = view.px([o.x, o.y]);
                        // a label nearer to another charge than to its own reads as that charge's
                        if (ox2 - bx).hypot(oy2 - by) < (qx - bx).hypot(qy - by) + 25.0 {
                            sc += 300.0;
                        }
                        if (ox2 - bx).abs() < hw + 18.0 && (oy2 - by).abs() < 32.0 {
                            sc += 500.0;
                        }
                    }
                }
                if sc < best.0 {
                    best = (sc, (*ox, *ly));
                }
            }
            let (ox, ly) = best.1;
            lbl_boxes.push((qx + ox, qy + ly + 11.0, hw, 15.0));
            c.rect(d, &format!("q{}_lbl_bg", i + 1), "label background", &pc, [qx + ox - hw, qy + ly - 4.0, qx + ox + hw, qy + ly + 26.0], "#0b1224", 0.95, "#00000000", 1.0, start)?;
            c.text(d, &format!("q{}_lbl", i + 1), &ltxt, view.off([q.x, q.y], ox, ly), col, "center", start)?;
        }
        // ---- probe and E arrow
        let vtot = es::potential(&charges, probe);
        let tm = es::terms(&charges, probe);
        let ev = es::field(&charges, probe);
        let emag = ev[0].hypot(ev[1]);
        let eang = ev[1].atan2(ev[0]).to_degrees();
        let ue = if emag > 0.0 { [ev[0] / emag, ev[1] / emag] } else { [0.0, 0.0] };
        let pat = view.at(probe);
        c.add(d, json!({"id": format!("{id}_probe"), "label": "probe", "type": "point", "on": wid, "x": pat[0], "y": pat[1], "radius": 8, "color": C_PROBE}), true, start)?;
        if look {
            lit_point(d, &format!("{id}_probe"), C_PROBE);
        }
        let (ppx, ppy) = view.px(probe);
        let dpx = charges.iter().map(|q| { let (a, b) = view.px([q.x, q.y]); (a - ppx).hypot(b - ppy) }).fold(f64::MAX, f64::min);
        let arrow_px = (0.45 * dpx).clamp(36.0, 72.0);
        if emag > 0.0 {
            let mut ar = seg_obj(&format!("{id}_evec"), &wid, view.off(probe, 10.0 * ue[0], 10.0 * ue[1]), view.off(probe, arrow_px * ue[0], arrow_px * ue[1]), C_EVEC, 4.0, true);
            ar["label"] = json!("E vector at the probe");
            c.add(d, ar, false, start)?;
            c.text(d, "evec_lbl", "E", view.off(probe, (arrow_px + 14.0) * ue[0], (arrow_px + 14.0) * ue[1]), C_EVEC, "center", start)?;
        }
        // the P label goes where it clears the other texts: the best of 12 directions around the probe
        let mut boxes: Vec<(f64, f64, f64, f64)> = vec![]; // centre x, y, half width, half height (px)
        for (i, q) in charges.iter().enumerate() {
            let (qx, qy) = view.px([q.x, q.y]);
            boxes.push(lbl_boxes[i + 1]);
            boxes.push((qx, qy, 14.0, 14.0));
        }
        if emag > 0.0 {
            boxes.push((ppx + (arrow_px + 14.0) * ue[0], ppy + (arrow_px + 14.0) * ue[1], 12.0, 13.0));
        }
        let gap = |cx: f64, cy: f64| boxes.iter().map(|b| ((cx - b.0).abs() - b.2 - 8.0).max((cy - b.1).abs() - b.3 - 13.0)).fold(f64::MAX, f64::min);
        let (mut best, mut best_gap) = ((0.0, 0.0), f64::MIN);
        for k in 0..24 {
            let th = (k % 12) as f64 * std::f64::consts::TAU / 12.0;
            let rr = if k < 12 { 22.0 } else { 32.0 };
            let (ox, oy) = (rr * th.cos(), rr * th.sin());
            // keep clear of the E arrow itself
            if emag > 0.0 && (th.cos() * ue[0] + th.sin() * ue[1]) > 0.8 {
                continue;
            }
            let g = gap(ppx + ox, ppy + oy).min(20.0) - 8.0 * hits(&obst, ppx + ox, ppy + oy, 10.0, 13.0) as f64;
            if g > best_gap {
                best_gap = g;
                best = (ox, oy);
            }
        }
        c.text(d, "p_lbl", "P", view.off(probe, best.0, best.1), C_PROBE, "center", start)?;
        // ---- scale bar and legend
        let bar_m = nice_step(hx / 4.0);
        let bar_px = bar_m / (2.0 * hx) * (vx1 - vx0);
        let (sbx, sby) = (vx0 + 22.0, vy0 + 30.0);
        c.line(d, "scale", "scale bar", vec![pc.pt(sbx, sby), pc.pt(sbx + bar_px, sby)], false, C_TEXT, 3.0, false, start)?;
        c.text(d, "scale_lbl", &format!("{} m", trim(bar_m)), pc.pt(sbx + bar_px / 2.0, sby + 24.0), C_TEXT, "center", start)?;

        // ---- readouts
        let mut lines: Vec<(String, String)> = vec![(format!("Probe P: x = {} m, y = {} m", trim(probe[0]), trim(probe[1])), C_PROBE.into())];
        for (i, (q, t)) in charges.iter().zip(&tm).enumerate() {
            lines.push((format!("r{} = {} m   V{} = {}", i + 1, sg(t.r), i + 1, fv(t.v)), if q.q > 0.0 { C_POS.into() } else { C_NEG.into() }));
        }
        lines.push((format!("V = sum k q / r = {}", fv(vtot)), C_TEXT.into()));
        lines.push((format!("Ex = {} N/C  Ey = {} N/C", sci(ev[0]), sci(ev[1])), C_EVEC.into()));
        lines.push((format!("|E| = {} N/C at {} deg", sci(emag), sg((eang * 10.0).round() / 10.0)), C_EVEC.into()));
        lines.push(("k = 8.99e9 N m^2/C^2".into(), C_MUTED.into()));
        let has_pos = charges.iter().any(|q| q.q > 0.0);
        let has_neg = charges.iter().any(|q| q.q < 0.0);
        let key = match (has_pos, has_neg) {
            (true, true) => "Red lines: V > 0, blue: V < 0",
            (true, false) => "Red lines: V > 0",
            _ => "Blue lines: V < 0",
        };
        lines.push((key.into(), C_MUTED.into()));
        if has_pos && has_neg {
            lines.push(("White dashed: V = 0".into(), C_MUTED.into()));
        }
        c.text(d, "rd_title", "Readouts", rd.pt(16.0, rh_px - CARD_TITLE_DROP), C_MUTED, "left", start)?;
        for (i, (t, col)) in lines.iter().enumerate() {
            c.text(d, &format!("rd{}", i + 1), t, rd.pt(16.0, rh_px - 84.0 - 38.0 * i as f64), col, "left", start)?;
        }

        data = json!({"config": cfg_name, "probe": probe, "v": vtot, "e": ev, "e_mag": emag, "e_angle_deg": eang,
            "terms": tm.iter().map(|t| json!({"r": t.r, "v": t.v})).collect::<Vec<_>>(),
            "charges": charges.iter().map(|q| json!({"x": q.x, "y": q.y, "q_nc": q.q * 1e9})).collect::<Vec<_>>(),
            "levels": levels, "n_field_lines": nfl, "n_equipotentials": n_eq, "k": K,
            "map": {"sx": w.sx, "sy": w.sy, "view": {"x0": r6(pc.r[0] + vx0 / w.sx), "y0": r6(pc.r[1] + vy0 / w.sy), "x1": r6(pc.r[0] + vx1 / w.sx), "y1": r6(pc.r[1] + vy1 / w.sy), "xr": [cx - hx, cx + hx], "yr": [cy - hy, cy + hy]}},
            "start": start, "end": r3(t_end), "motion_end": r3(t_end)});
        if look {
            auto_look(d, &c.created, &[]);
        }
        created = c.created.clone();
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, t_end);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    let summary = format!("electrostatics `{id}` ({cfg_name}): V = {} at ({}, {}) m, |E| = {} N/C; {} field lines, {} equipotential lines", fv(es::potential(&charges, probe)), trim(probe[0]), trim(probe[1]), sci(es::field(&charges, probe).iter().map(|x| x * x).sum::<f64>().sqrt()), data["n_field_lines"], data["n_equipotentials"]);
    Ok(Outcome::new(summary).created(created).data(data))
}
