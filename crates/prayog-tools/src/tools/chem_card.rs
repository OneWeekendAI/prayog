//! Shared drawing helpers of the chemistry tools: the frame (drawing area, cards, 2.5D plates or flat outlines), text and
//! `\ce` formula placement, tiles and arrows. Everything is placed in card pixels (origin bottom left, y up).
use super::build::n;
use super::physics::*;
use super::physics_gauss::{Card, Ctx};
use super::physics_look::{auto_look, hide_world_scale, is_25d, put_plate_rect, set_style, slab_style};
use crate::outcome::{Result, ToolError};
use crate::session::Doc;
use serde_json::{json, Value};

pub(super) const C_BG: &str = "#0b1224";
pub(super) const C_DIM: &str = "#7f8ba3";
pub(super) const C_UP: &str = "#4dd0e1";
pub(super) const C_DOWN: &str = "#ffd166";

/// The arguments every chemistry drawing shares.
pub(super) struct Common<'a> {
    pub wid: &'a str,
    pub hold: f64,
    pub rect: Option<[f64; 4]>,
    pub size: Option<[f64; 2]>,
    pub style: &'a Option<String>,
    pub start: Option<f64>,
}

pub(super) struct Setup {
    pub wd: World,
    pub look: bool,
    pub start: f64,
    pub t_end: f64,
    pub rc: [f64; 4],
}

impl Setup {
    /// The whole drawing area as one card, or split into a wide left card and a right card of `frac` of the width.
    pub fn cards(&self, frac: f64) -> (Card, Card) {
        let gx = 14.0 / self.wd.sx;
        let (rc, w) = (self.rc, self.rc[2] - self.rc[0]);
        let split = rc[0] + w * (1.0 - frac);
        let mk = |r: [f64; 4]| Card { r, sx: self.wd.sx, sy: self.wd.sy };
        (mk([rc[0], rc[1], split - gx / 2.0, rc[3]]), mk([split + gx / 2.0, rc[1], rc[2], rc[3]]))
    }
    pub fn one(&self) -> Card {
        Card { r: self.rc, sx: self.wd.sx, sy: self.wd.sy }
    }
}

pub(super) fn setup(d: &mut Doc, c: &Common, min: (f64, f64)) -> Result<Setup> {
    let wd = get_world(d, c.wid)?;
    let look = is_25d(&wd, c.style)?;
    let (xw, yh) = (wd.x[1] - wd.x[0], wd.y[1] - wd.y[0]);
    let start = default_start(d, c.start);
    let t_end = start + 0.8 + c.hold;
    let area = [wd.x[0] + 0.04 * xw, wd.y[0] + 0.05 * yh, wd.x[1] - 0.04 * xw, wd.y[1] - 0.05 * yh];
    let rc = match (c.rect, c.size) {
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
    if rc[0] < wd.x[0] - eps || rc[2] > wd.x[1] + eps || rc[1] < wd.y[0] - eps || rc[3] > wd.y[1] + eps {
        return Err(ToolError(format!("the drawing does not fit in the world: rect {:?} m is outside x {}..{} m, y {}..{} m", rc, n(wd.x[0]), n(wd.x[1]), n(wd.y[0]), n(wd.y[1]))));
    }
    let (pw, ph) = ((rc[2] - rc[0]) * wd.sx, (rc[3] - rc[1]) * wd.sy);
    if pw < min.0 || ph < min.1 {
        return Err(ToolError(format!("the drawing area ({} by {} px) is too small for this picture (needs at least {} by {} px): enlarge `rect` or `size`, or make the world fill the canvas (phys_world with rect [0, 0, 1280, 720], ground false, axes false, scale_bar false, axis_labels false)", pw.round(), ph.round(), min.0, min.1)));
    }
    hide_world_scale(d, c.wid);
    Ok(Setup { wd, look, start, t_end, rc })
}

/// A card: the raised plate in the 2.5D look, a plain outline when flat; then the dark picture panel inside it.
pub(super) fn card(c: &mut Ctx, d: &mut Doc, su: &Setup, name: &str, cd: &Card) -> Result<()> {
    let pid = format!("plate_{}_{name}", c.id);
    if su.look {
        put_plate_rect(d, &pid, &c.wid.clone(), &su.wd, cd.r, su.start, &mut c.created)?;
    } else {
        let p = cd.r;
        let q4 = vec![[n(p[0]), n(p[1])], [n(p[2]), n(p[1])], [n(p[2]), n(p[3])], [n(p[0]), n(p[3])]];
        c.add(d, json!({"id": pid, "label": "panel", "type": "polygon", "on": c.wid, "closed": true, "color": C_DIM, "width": 2, "points": q4}), true, su.start)?;
    }
    poly(c, d, cd, &format!("{name}_view"), 14.0, 14.0, cd.w() - 14.0, cd.h() - 14.0, C_BG, 0.9, C_BG, 1.0, su.start).map(|_| ())
}

/// A filled rectangle (card px). Returns its id.
#[allow(clippy::too_many_arguments)]
pub(super) fn poly(c: &mut Ctx, d: &mut Doc, cd: &Card, name: &str, x0: f64, y0: f64, x1: f64, y1: f64, fill: &str, op: f64, line: &str, w: f64, t: f64) -> Result<String> {
    let pts = vec![cd.pt(x0, y0), cd.pt(x1, y0), cd.pt(x1, y1), cd.pt(x0, y1)];
    c.add(d, json!({"id": format!("{}_{name}", c.id), "label": "tile", "type": "polygon", "on": c.wid, "closed": true, "color": line, "width": w, "fill": fill, "fill_opacity": op, "points": pts}), false, t)
}

/// A raised tile: the 2.5D look gives it a vertical gradient, a lit edge and a soft shadow.
pub(super) fn raise(d: &mut Doc, id: &str, base: &str) {
    set_style(d, id, slab_style(&crate::tools::look25::shade(base, 0.22), &crate::tools::look25::shade(base, -0.22), Some((3.0, 5.0, 0.45)), Some("#ffffff")));
}

/// Text with its visual middle at `y` (card px). Anything with a digit is marked as a tick label (plain numbers, counts and
/// configurations need no unit, and the unit lint leaves tick labels alone).
#[allow(clippy::too_many_arguments)]
pub(super) fn txt(c: &mut Ctx, d: &mut Doc, cd: &Card, name: &str, text: &str, x: f64, y: f64, size: f64, color: &str, align: &str, t: f64) -> Result<()> {
    let mut v = json!({"id": format!("{}_{name}", c.id), "type": "text", "text": text, "pos": [0, 0], "size": size, "align": align, "on": c.wid, "at": cd.pt(x, y - 0.33 * size), "color": color});
    if text.chars().any(|ch| ch.is_ascii_digit()) {
        v["label"] = json!("tick label");
    }
    c.add(d, v, false, t).map(|_| ())
}

pub(super) fn tw(text: &str, size: f64) -> f64 {
    prayog_core::text::text_width(text, size as f32) as f64
}

/// A `\ce{..}` or TeX formula with its box centred on `y`; `align` is `left`, `center` or `right` about `x`. Returns its width.
#[allow(clippy::too_many_arguments)]
pub(super) fn math(c: &mut Ctx, d: &mut Doc, cd: &Card, name: &str, tex: &str, x: f64, y: f64, size: f64, color: &str, align: &str, t: f64) -> Result<f64> {
    let lay = prayog_core::math::layout(tex, true).map_err(ToolError)?;
    let base = y - 0.5 * (lay.ascent as f64 - lay.descent as f64) * size;
    let v = json!({"id": format!("{}_{name}", c.id), "label": "formula", "type": "math", "tex": tex, "on": c.wid, "at": cd.pt(x, base), "size": size, "align": align, "display": true, "color": color});
    c.add(d, v, false, t)?;
    Ok(lay.width as f64 * size)
}

pub(super) fn math_width(tex: &str, size: f64) -> f64 {
    prayog_core::math::layout(tex, true).map(|l| l.width as f64 * size).unwrap_or(0.0)
}

/// A polyline through card points.
#[allow(clippy::too_many_arguments)]
pub(super) fn line(c: &mut Ctx, d: &mut Doc, cd: &Card, name: &str, pts: &[(f64, f64)], color: &str, w: f64, dash: bool, t: f64) -> Result<()> {
    c.line(d, name, "line", pts.iter().map(|p| cd.pt(p.0, p.1)).collect(), color, w, dash, None, t).map(|_| ())
}

/// A filled point (card px).
#[allow(clippy::too_many_arguments)]
pub(super) fn dot(c: &mut Ctx, d: &mut Doc, cd: &Card, name: &str, x: f64, y: f64, r: f64, color: &str, t: f64) -> Result<()> {
    let p = cd.pt(x, y);
    c.add(d, json!({"id": format!("{}_{name}", c.id), "label": "marker dot", "type": "point", "on": c.wid, "x": p[0], "y": p[1], "radius": r, "color": color}), false, t).map(|_| ())
}

/// A card title at the top left.
pub(super) fn title(c: &mut Ctx, d: &mut Doc, cd: &Card, name: &str, text: &str, t: f64) -> Result<()> {
    txt(c, d, cd, name, text, 28.0, cd.h() - 40.0, 26.0, "#e8eaed", "left", t)
}

/// Relative luminance 0..1 of `#rrggbb`.
pub(super) fn lum(hex: &str) -> f64 {
    let ch = |i: usize| i64::from_str_radix(&hex[1 + 2 * i..3 + 2 * i], 16).unwrap_or(0) as f64 / 255.0;
    let lin = |v: f64| if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    0.2126 * lin(ch(0)) + 0.7152 * lin(ch(1)) + 0.0722 * lin(ch(2))
}

/// Dark text on light fills, white on dark ones.
pub(super) fn ink(fill: &str) -> &'static str {
    if lum(fill) > 0.28 {
        "#0b1224"
    } else {
        "#ffffff"
    }
}

/// Colour on a ramp through `stops` (`#rrggbb`) at `t` in 0..1.
pub(super) fn ramp(stops: &[&str], t: f64) -> String {
    let t = t.clamp(0.0, 1.0) * (stops.len() - 1) as f64;
    let i = (t.floor() as usize).min(stops.len() - 2);
    let f = t - i as f64;
    let ch = |s: &str, k: usize| i64::from_str_radix(&s[1 + 2 * k..3 + 2 * k], 16).unwrap_or(0) as f64;
    let mix = |k: usize| (ch(stops[i], k) * (1.0 - f) + ch(stops[i + 1], k) * f).round() as i64;
    format!("#{:02x}{:02x}{:02x}", mix(0), mix(1), mix(2))
}

/// Closing steps common to every tool: the 2.5D look on the bold lines and points, the optional fade-out.
pub(super) fn finish(d: &mut Doc, c: &Ctx, su: &Setup, fade: bool, data: &mut Value) -> Vec<String> {
    if su.look {
        auto_look(d, &c.created, &[]);
    }
    data["start"] = json!(su.start);
    data["end"] = json!(r3(su.t_end));
    data["motion_end"] = json!(r3(su.t_end));
    if fade {
        let fo = fade_created(d, &c.created, &c.wid, su.t_end);
        data["fade_out_at"] = json!(fo);
        data["chain_start"] = json!(r3(fo + 0.15));
    }
    c.created.clone()
}
