//! Drawing helpers shared by the P3 chemistry tools: the two-card frame (picture and readouts), plot axes with ticks, curves,
//! filled areas, discs, bonds, tables and arrows between points. Card pixels, origin bottom left, y up.
use super::chem_card::*;
use super::physics::nice_step;
use super::physics_gauss::{Card, Ctx};
use crate::outcome::Result;
use crate::session::{Doc, Session};
use serde_json::json;

pub(super) const GRID: &str = "#26324d";
pub(super) const AXIS: &str = "#9fb0c8";
pub(super) const TXT: &str = "#e8eaed";
pub(super) const GREEN: &str = "#66bb6a";
pub(super) const RED: &str = "#ef5350";
/// Colours of the species or curves in a plot.
pub(super) const PAL: [&str; 4] = ["#4dd0e1", "#ffd166", "#ef5350", "#66bb6a"];

/// Two cards (picture, readouts) with titles; returns the setup, the context and both cards.
#[allow(clippy::too_many_arguments)]
pub(super) fn frame(d: &mut Doc, cm: &Common, id: &str, wid: &str, ttl: &str, lines: &[(String, &str)], frac: f64) -> Result<(Setup, Ctx, Card, Card)> {
    let su = setup(d, cm, (900.0, 520.0))?;
    let mut c = Ctx { id: id.to_string(), wid: wid.to_string(), created: vec![] };
    let (l, r) = su.cards(frac);
    card(&mut c, d, &su, "main", &l)?;
    card(&mut c, d, &su, "side", &r)?;
    let t = su.start;
    if ttl.contains('\\') {
        // a title with a formula: typeset (`\text{Lewis structure: }\ce{NO3-}`)
        math(&mut c, d, &l, "title", ttl, 28.0, l.h() - 40.0, 26.0, "#e8eaed", "left", t)?;
    } else {
        title(&mut c, d, &l, "title", ttl, t)?;
    }
    title(&mut c, d, &r, "rtitle", "Readouts", t)?;
    // wrap to the card width, keep what fits in the height
    let per = (((r.w() - 40.0) / tw("0", 20.0)).floor() as usize).max(12);
    let mut rows: Vec<(String, &str)> = vec![];
    for (text, col) in lines {
        if text.starts_with('\\') || text.contains('$') {
            // a typeset line (formula): kept whole
            rows.push((text.clone(), col));
            continue;
        }
        let mut cur = String::new();
        for w in text.split(' ') {
            if !cur.is_empty() && cur.chars().count() + 1 + w.chars().count() > per {
                rows.push((std::mem::take(&mut cur), col));
            }
            if !cur.is_empty() {
                cur.push(' ');
            }
            cur.push_str(w);
        }
        rows.push((cur, col));
    }
    let max_rows = (((r.h() - 96.0) / 34.0).floor() as usize).max(4);
    for (i, (text, col)) in rows.iter().take(max_rows).enumerate() {
        let y = r.h() - 96.0 - 34.0 * i as f64;
        if text.starts_with('\\') {
            math(&mut c, d, &r, &format!("rd{}", i + 1), text, 24.0, y, 22.0, col, "left", t)?;
        } else {
            txt(&mut c, d, &r, &format!("rd{}", i + 1), text, 24.0, y, 20.0, col, "left", t)?;
        }
    }
    Ok((su, c, l, r))
}

/// A plot area in card pixels with its data ranges.
#[derive(Clone, Copy)]
pub(super) struct Plot {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
    pub xr: (f64, f64),
    pub yr: (f64, f64),
}

impl Plot {
    pub fn px(&self, vx: f64, vy: f64) -> (f64, f64) {
        (self.x0 + (self.x1 - self.x0) * (vx - self.xr.0) / (self.xr.1 - self.xr.0), self.y0 + (self.y1 - self.y0) * (vy - self.yr.0) / (self.yr.1 - self.yr.0))
    }
}

/// Number text with at most `dp` decimals, trailing zeros dropped.
pub(super) fn num(v: f64, dp: usize) -> String {
    let s = format!("{v:.dp$}");
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
    if s == "-0" || s.is_empty() {
        "0".into()
    } else {
        s
    }
}

/// Ticks from 0 up to `max` at a nice step; `(value, label)`.
pub(super) fn ticks(max: f64, want: f64) -> (Vec<(f64, String)>, f64) {
    let step = nice_step(max / want);
    let dp = if step >= 1.0 { 0 } else if step >= 0.1 { 1 } else if step >= 0.01 { 2 } else { 3 };
    let mut v = vec![];
    let mut k = 0;
    while k as f64 * step <= max * 1.0001 {
        v.push((k as f64 * step, num(k as f64 * step, dp)));
        k += 1;
    }
    (v, step)
}

/// Axis lines with ticks, light grid lines and the two labels (x label centred below, y label at the top left).
#[allow(clippy::too_many_arguments)]
pub(super) fn axes(c: &mut Ctx, d: &mut Doc, cd: &Card, n: &str, p: &Plot, xlab: &str, ylab: &str, xt: &[(f64, String)], yt: &[(f64, String)], t: f64) -> Result<()> {
    for (i, (v, s)) in yt.iter().enumerate() {
        let y = p.px(p.xr.0, *v).1;
        if i > 0 {
            line(c, d, cd, &format!("{n}yg{i}"), &[(p.x0, y), (p.x1, y)], GRID, 1.0, false, t)?;
        }
        line(c, d, cd, &format!("{n}yt{i}"), &[(p.x0 - 6.0, y), (p.x0, y)], AXIS, 2.0, false, t)?;
        if !s.is_empty() {
            txt(c, d, cd, &format!("{n}yl{i}"), s, p.x0 - 12.0, y, 20.0, C_DIM, "right", t)?;
        }
    }
    for (i, (v, s)) in xt.iter().enumerate() {
        let x = p.px(*v, p.yr.0).0;
        line(c, d, cd, &format!("{n}xt{i}"), &[(x, p.y0 - 6.0), (x, p.y0)], AXIS, 2.0, false, t)?;
        if !s.is_empty() {
            txt(c, d, cd, &format!("{n}xl{i}"), s, x, p.y0 - 22.0, 20.0, C_DIM, "center", t)?;
        }
    }
    line(c, d, cd, &format!("{n}ax"), &[(p.x0, p.y0), (p.x1 + 8.0, p.y0)], AXIS, 3.0, false, t)?;
    line(c, d, cd, &format!("{n}ay"), &[(p.x0, p.y0), (p.x0, p.y1 + 6.0)], AXIS, 3.0, false, t)?;
    txt(c, d, cd, &format!("{n}xn"), xlab, (p.x0 + p.x1) / 2.0, p.y0 - 52.0, 20.0, TXT, "center", t)?;
    txt(c, d, cd, &format!("{n}yn"), ylab, p.x0, p.y1 + 24.0, 20.0, TXT, "left", t)
}

/// A curve through data points.
#[allow(clippy::too_many_arguments)]
pub(super) fn curve(c: &mut Ctx, d: &mut Doc, cd: &Card, n: &str, p: &Plot, pts: &[(f64, f64)], col: &str, w: f64, dash: bool, t: f64) -> Result<()> {
    let v: Vec<(f64, f64)> = pts.iter().map(|q| p.px(q.0, q.1)).collect();
    line(c, d, cd, n, &v, col, w, dash, t)
}

/// Samples `f` at `n + 1` points over `[a, b]`.
pub(super) fn sample(f: impl Fn(f64) -> f64, a: f64, b: f64, n: usize) -> Vec<(f64, f64)> {
    (0..=n).map(|i| a + (b - a) * i as f64 / n as f64).map(|x| (x, f(x))).collect()
}

/// A filled polygon through card points.
#[allow(clippy::too_many_arguments)]
pub(super) fn area(c: &mut Ctx, d: &mut Doc, cd: &Card, n: &str, pts: &[(f64, f64)], fill: &str, op: f64, edge: &str, w: f64, t: f64) -> Result<()> {
    let v: Vec<_> = pts.iter().map(|q| cd.pt(q.0, q.1)).collect();
    c.add(d, json!({"id": format!("{}_{n}", c.id), "label": "tile", "type": "polygon", "on": c.wid, "closed": true, "color": edge, "width": w, "fill": fill, "fill_opacity": op, "points": v}), false, t).map(|_| ())
}

/// A disc of radius `r` (card px).
#[allow(clippy::too_many_arguments)]
pub(super) fn disc(c: &mut Ctx, d: &mut Doc, cd: &Card, n: &str, x: f64, y: f64, r: f64, fill: &str, t: f64) -> Result<()> {
    let pts: Vec<(f64, f64)> = (0..28).map(|i| (x + r * (i as f64 * std::f64::consts::TAU / 28.0).cos(), y + r * (i as f64 * std::f64::consts::TAU / 28.0).sin())).collect();
    area(c, d, cd, n, &pts, fill, 1.0, "#ffffff", 2.0, t)
}

/// An arrow from `a` to `b` with a text label at its middle (offset to the side by `off` px).
#[allow(clippy::too_many_arguments)]
pub(super) fn arrow(c: &mut Ctx, d: &mut Doc, cd: &Card, n: &str, a: (f64, f64), b: (f64, f64), col: &str, t: f64) -> Result<()> {
    c.arrow(d, n, cd, a, b, col, t)
}

/// A table cell: text (a string starting with a backslash is typeset as a formula) and its colour.
pub(super) struct Cell(pub String, pub &'static str);

impl Cell {
    pub fn new(s: impl Into<String>, col: &'static str) -> Cell {
        Cell(s.into(), col)
    }
}

/// A grid table with its top left at `(x, y)` (card px): column widths, a row height, a header row line and row lines.
#[allow(clippy::too_many_arguments)]
pub(super) fn table(c: &mut Ctx, d: &mut Doc, cd: &Card, n: &str, x: f64, y: f64, cw: &[f64], rh: f64, rows: &[Vec<Cell>], size: f64, t: f64) -> Result<()> {
    let wtot: f64 = cw.iter().sum();
    for (ri, row) in rows.iter().enumerate() {
        let yc = y - rh * (ri as f64 + 0.5);
        let mut cx = x;
        for (ci, cell) in row.iter().enumerate() {
            let mid = cx + cw[ci] / 2.0;
            if cell.0.starts_with('\\') {
                math(c, d, cd, &format!("{n}_{ri}_{ci}"), &cell.0, mid, yc, size + 4.0, cell.1, "center", t)?;
            } else {
                txt(c, d, cd, &format!("{n}_{ri}_{ci}"), &cell.0, mid, yc, size, cell.1, "center", t)?;
            }
            cx += cw[ci];
        }
        let ly = y - rh * (ri as f64 + 1.0);
        line(c, d, cd, &format!("{n}_ln{ri}"), &[(x, ly), (x + wtot, ly)], if ri == 0 { AXIS } else { GRID }, if ri == 0 { 2.0 } else { 1.0 }, false, t)?;
    }
    Ok(())
}

/// Shared scaffold: the two cards with title and readouts, then `body` draws the left card; returns the created ids.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw<F>(s: &mut Session, cm: &Common, id: &str, wid: &str, ttl: &str, lines: &[(String, &str)], fade: bool, data: &mut serde_json::Value, body: F) -> Result<Vec<String>>
where
    F: FnOnce(&mut Ctx, &mut Doc, &Card, &Card, f64) -> Result<()>,
{
    let mut created = vec![];
    s.edit(|d| {
        let (su, mut c, l, r) = frame(d, cm, id, wid, ttl, lines, 0.34)?;
        body(&mut c, d, &l, &r, su.start)?;
        created = finish(d, &c, &su, fade, data);
        Ok(())
    })?;
    Ok(created)
}

/// Tick label for `v` at a tick spacing of `step`.
pub(super) fn fmt_tick(v: f64, step: f64) -> String {
    if v != 0.0 && (v.abs() >= 1e5 || v.abs() < 1e-3) {
        let s = format!("{v:.0e}");
        return s;
    }
    let dp = if step >= 1.0 { 0 } else if step >= 0.1 { 1 } else if step >= 0.01 { 2 } else { 3 };
    num(v, dp)
}

/// Ticks over `[lo, hi]` at a nice step.
pub(super) fn ticks_range(lo: f64, hi: f64, want: f64) -> Vec<(f64, String)> {
    let step = nice_step((hi - lo) / want);
    let mut v = vec![];
    let mut k = (lo / step).ceil();
    while k * step <= hi + 1e-9 * step {
        v.push((k * step, fmt_tick(k * step, step)));
        k += 1.0;
    }
    v
}

#[allow(clippy::too_many_arguments)]
/// A legend: a colour swatch and a label per row, going down from `(x, y)` (card px).
pub(super) fn legend(c: &mut Ctx, d: &mut Doc, cd: &Card, n: &str, items: &[(&str, &str)], x: f64, y: f64, t: f64) -> Result<()> {
    for (i, (text, col)) in items.iter().enumerate() {
        let yy = y - 28.0 * i as f64;
        line(c, d, cd, &format!("{n}s{i}"), &[(x, yy), (x + 30.0, yy)], col, 4.0, false, t)?;
        txt(c, d, cd, &format!("{n}t{i}"), text, x + 40.0, yy, 20.0, TXT, "left", t)?;
    }
    Ok(())
}
