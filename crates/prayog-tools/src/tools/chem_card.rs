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

/// Words that look like a formula but are names or variables: reaction types, VSEPR classes, numbered quantities.
const PLAIN_WORDS: [&str; 22] = ["SN1", "SN2", "E1", "E2", "E1cB", "3D", "2D", "1D", "AB", "AB2", "AB3", "AB4", "AB5", "AB6", "AX2E2", "V1", "V2", "R1", "R2", "R3", "Q0", "T1"];

fn is_sym_at(ch: &[char], i: usize) -> Option<usize> {
    if ch[i].is_ascii_uppercase() {
        Some(if i + 1 < ch.len() && ch[i + 1].is_ascii_lowercase() { 2 } else { 1 })
    } else {
        None
    }
}

/// True when `w` (no spaces) holds a formula written as plain text: a symbol directly followed by a digit (KNO3), a mass number
/// before a symbol (13C, 35Cl+) or a bare ion (H+, Na+).
fn formula_like(w: &str) -> bool {
    let w = w.trim_matches(|c: char| "[]".contains(c));
    if w.is_empty() || PLAIN_WORDS.contains(&w) {
        return false;
    }
    if w == "OH-" {
        return true;
    }
    let ch: Vec<char> = w.chars().collect();
    for i in 0..ch.len() {
        if let Some(n) = is_sym_at(&ch, i) {
            let j = i + n;
            if j < ch.len() && (ch[j].is_ascii_digit() || (matches!(ch[j], '+' | '\u{2212}') && j + 1 == ch.len() && (i == 0 || !ch[i - 1].is_ascii_alphabetic()))) {
                return true;
            }
            if i > 0 && ch[..i].iter().all(|c| c.is_ascii_digit()) && n <= 2 {
                return true;
            }
        }
    }
    false
}

/// The `\ce{..}` source for a plain-text formula token.
fn ce_of(core: &str) -> String {
    let c = core.replace('\u{2212}', "-");
    let ch: Vec<char> = c.chars().collect();
    let nd = ch.iter().take_while(|x| x.is_ascii_digit()).count();
    if nd > 0 && nd < ch.len() {
        // mass number before one symbol and an optional charge
        let rest: String = ch[nd..].iter().collect();
        let sym = rest.trim_end_matches(['+', '-']);
        if !sym.is_empty() && sym.chars().next().is_some_and(|x| x.is_ascii_uppercase()) && sym.chars().skip(1).all(|x| x.is_ascii_lowercase()) && sym.len() <= 2 {
            return format!("\\ce{{^{{{}}}{}}}", ch[..nd].iter().collect::<String>(), rest);
        }
    }
    // one symbol, digits, then a sign: a charge (Mg2+, O2-)
    if let Some(n) = is_sym_at(&ch, 0) {
        let mid: String = ch[n..].iter().collect();
        if let Some(d) = mid.strip_suffix(['+', '-']) {
            if !d.is_empty() && d.chars().all(|x| x.is_ascii_digit()) {
                let sign = mid.chars().last().unwrap();
                return format!("\\ce{{{}^{d}{sign}}}", ch[..n].iter().collect::<String>());
            }
        }
    }
    format!("\\ce{{{c}}}")
}

/// `text` cut into runs: plain words (false) and plain-text formulas as `\ce{..}` TeX (true). None when it holds no formula.
fn runs(text: &str) -> Option<Vec<(bool, String)>> {
    let mut out: Vec<(bool, String)> = vec![];
    let mut plain = String::new();
    let mut any = false;
    for (k, word) in text.split(' ').enumerate() {
        let sp = if k > 0 { " " } else { "" };
        let lead = word.len() - word.trim_start_matches(['(', '"', '\'', '-']).len();
        let (a, rest) = word.split_at(lead);
        let tail = rest.len() - rest.trim_end_matches([')', ',', '.', ':', ';', '"', '\'']).len();
        let (core, z) = rest.split_at(rest.len() - tail);
        if formula_like(core) {
            any = true;
            plain.push_str(sp);
            plain.push_str(a);
            if !plain.is_empty() {
                out.push((false, std::mem::take(&mut plain)));
            }
            out.push((true, ce_of(core)));
            plain.push_str(z);
        } else {
            plain.push_str(sp);
            plain.push_str(word);
        }
    }
    if !plain.is_empty() {
        out.push((false, plain));
    }
    any.then_some(out)
}

#[allow(clippy::too_many_arguments)]
fn plain_text(c: &mut Ctx, d: &mut Doc, cd: &Card, name: &str, text: &str, x: f64, y: f64, size: f64, color: &str, align: &str, t: f64) -> Result<()> {
    let mut v = json!({"id": format!("{}_{name}", c.id), "type": "text", "text": text, "pos": [0, 0], "size": size, "align": align, "on": c.wid, "at": cd.pt(x, y - 0.33 * size), "color": color});
    if text.chars().any(|ch| ch.is_ascii_digit()) {
        v["label"] = json!("tick label");
    }
    c.add(d, v, false, t).map(|_| ())
}

/// Text with its visual middle at `y` (card px). A text with a plain-text formula in it (KNO3, 13C, H+) is laid out as runs:
/// the words as text and each formula typeset with `\ce`, side by side. Anything with a digit is marked as a tick label
/// (plain numbers, counts and configurations need no unit, and the unit lint leaves tick labels alone).
#[allow(clippy::too_many_arguments)]
pub(super) fn txt(c: &mut Ctx, d: &mut Doc, cd: &Card, name: &str, text: &str, x: f64, y: f64, size: f64, color: &str, align: &str, t: f64) -> Result<()> {
    let rs = if text.contains('$') { Some(text.split('$').enumerate().filter(|(i, p)| i % 2 == 1 || !p.is_empty()).map(|(i, p)| (i % 2 == 1, p.to_string())).collect::<Vec<_>>()) } else { runs(text) };
    if let Some(rs) = rs {
        // the width of a run of words, spaces included
        let wd = |s: &str| tw(&format!("|{s}|"), size) - tw("||", size);
        let widths: Vec<f64> = rs.iter().map(|(f, s)| if *f { math_width(s, size) } else { wd(s) }).collect();
        if rs.iter().all(|(f, s)| !*f || prayog_core::math::layout(s, true).is_ok()) {
            let total: f64 = widths.iter().sum();
            let mut x0 = match align {
                "center" => x - total / 2.0,
                "right" => x - total,
                _ => x,
            };
            for (i, ((f, s), w)) in rs.iter().zip(&widths).enumerate() {
                let nm = format!("{name}_{i}");
                if *f {
                    math(c, d, cd, &nm, s, x0, y, size, color, "left", t)?;
                } else {
                    let lead = wd(&" ".repeat(s.len() - s.trim_start().len()));
                    plain_text(c, d, cd, &nm, s.trim(), x0 + lead, y, size, color, "left", t)?;
                }
                x0 += w;
            }
            return Ok(());
        }
    }
    plain_text(c, d, cd, name, text, x, y, size, color, align, t)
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
