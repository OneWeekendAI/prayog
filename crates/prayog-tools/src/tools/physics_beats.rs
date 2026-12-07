//! Physics toolset, part 17: `phys_beats`. Two waves `y1 = A cos(2 pi f1 t)` and `y2 = A cos(2 pi f2 t)` at one point: three stacked
//! traces over time (wave 1, wave 2, their sum with the dashed envelope `2 A |cos(pi (f1 - f2) t)|`), a marker on one beat period
//! `1 / f_beat`, and a readout card with f1, f2, `f_beat = |f1 - f2|`, the beat period and `f_avg = (f1 + f2) / 2`. Closed forms in
//! `crate::physics::beats`. An optional cursor sweeps time with live values (one tracker `<id>_t`, physical seconds).
use super::build::n;
use super::physics::*;
use super::physics_look::{CARD_TITLE_DROP, auto_look, hide_world_scale, is_25d, put_plate_rect};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::beats as bt;
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

const C_Y1: &str = "#58c4dd";
const C_Y2: &str = "#ff8a65";
const C_SUM: &str = "#81c784";
const C_ENV: &str = "#ffd166";
const C_BEAT: &str = "#ba68c8";

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_beats", "physics", 2, "Beats: two waves of nearly equal frequency `f1` and `f2` (Hz, different) and equal amplitude `amp` add at one point. Three stacked traces over time: y1 = A cos(2 pi f1 t), y2 = A cos(2 pi f2 t) and the sum y1 + y2 = 2A cos(pi (f1 - f2) t) cos(2 pi f_avg t) with its dashed envelope 2A |cos(pi (f1 - f2) t)| (peak 2A). A marker brackets one beat period 1/f_beat. Readout card: f1, f2, f_beat = |f1 - f2|, beat period 1/f_beat, f_avg = (f1 + f2)/2 and the peak amplitude 2A. `duration` is the time window in seconds (default two beat periods; at least one; at most 100 cycles of the faster wave). By default a cursor sweeps the window with live y1, y2, sum and envelope readouts (`animate: false` for a still picture). Returns the frequencies, beat period, sampled sum maximum and the map to the scene.", BeatsArgs, r#"{"id":"bt","f1":10,"f2":12,"amp":1}"#, phys_beats)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BeatsArgs {
    /// Id prefix (default `bt`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// Frequency of wave 1 in Hz (default 10; positive).
    pub f1: Option<f64>,
    /// Frequency of wave 2 in Hz (default 12; positive and different from f1: equal frequencies give no beats).
    pub f2: Option<f64>,
    /// Amplitude A of each wave in m (default 1).
    pub amp: Option<f64>,
    /// Time window shown in seconds (default two beat periods; at least one beat period).
    pub duration: Option<f64>,
    /// Sweep a time cursor with live readouts (default true).
    pub animate: Option<bool>,
    /// Seconds the cursor sweep takes on screen (default 8).
    pub sweep_time: Option<f64>,
    /// Drawing area `[x_min, y_min, x_max, y_max]` in world metres (default: inset in the world).
    pub rect: Option<[f64; 4]>,
    /// Drawing area `[width, height]` in metres, centred in the world (instead of `rect`).
    pub size: Option<[f64; 2]>,
    /// Look: `2.5d` (default; inherits the world's `style`) or `flat`.
    pub style: Option<String>,
    /// Fade every object this tool created out over 0.45 s, ending when the sweep ends (default false).
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline); the sweep starts 0.8 s later.
    pub start: Option<f64>,
}

fn f2(v: f64) -> String {
    let s = format!("{v:.2}");
    if s == "-0.00" {
        "0.00".into()
    } else {
        s
    }
}
/// A number trimmed of trailing zeros, for axis ticks.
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

/// A card (panel) in world metres with helpers to place things in pixels from its lower-left corner.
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
    fn pe(&self, x: &str, y: &str) -> [String; 2] {
        [format!("({})+({x})/{}", n(self.r[0]), n(self.sx)), format!("({})+({y})/{}", n(self.r[1]), n(self.sy))]
    }
}

struct Ctx {
    id: String,
    wid: String,
    created: Vec<String>,
}
impl Ctx {
    fn add(&mut self, d: &mut Doc, v: Value, fade: bool, at: f64, dur: f64) -> Result<String> {
        let id = v["id"].as_str().unwrap_or_default().to_string();
        fresh_check(d, &id)?;
        put(d, v);
        reveal(d, &id, at, dur, fade);
        self.created.push(id.clone());
        Ok(id)
    }
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, d: &mut Doc, name: &str, text: &str, at: [String; 2], color: &str, align: &str, t: f64) -> Result<String> {
        let v = text_obj(&format!("{}_{name}", self.id), &self.wid.clone(), text, at, 17.0, color, align);
        self.add(d, v, false, t, 0.8)
    }
    #[allow(clippy::too_many_arguments)]
    fn seg(&mut self, d: &mut Doc, name: &str, from: [String; 2], to: [String; 2], color: &str, width: f64, dash: bool, arrow: bool, label: &str, t: f64) -> Result<String> {
        let mut v = seg_obj(&format!("{}_{name}", self.id), &self.wid.clone(), from, to, color, width, arrow);
        v["label"] = json!(label);
        if dash {
            v["dash"] = json!([8, 6]);
        }
        self.add(d, v, false, t, 0.8)
    }
    #[allow(clippy::too_many_arguments)]
    fn line(&mut self, d: &mut Doc, name: &str, label: &str, pts: Vec<[String; 2]>, color: &str, width: f64, dash: bool, t: f64) -> Result<String> {
        let mut v = json!({"id": format!("{}_{name}", self.id), "label": label, "type": "polyline", "on": self.wid, "closed": false, "color": color, "width": width, "points": pts});
        if dash {
            v["dash"] = json!([8, 6]);
        }
        self.add(d, v, false, t, 0.8)
    }
    #[allow(clippy::too_many_arguments)]
    fn dot(&mut self, d: &mut Doc, name: &str, label: &str, x: String, y: String, radius: f64, color: &str, t: f64) -> Result<String> {
        self.add(d, json!({"id": format!("{}_{name}", self.id), "label": label, "type": "point", "on": self.wid, "x": x, "y": y, "radius": radius, "color": color}), true, t, 0.8)
    }
}

fn phys_beats(s: &mut Session, a: BeatsArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "bt".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let (f1, f2v) = (fin(a.f1.unwrap_or(10.0), "f1")?, fin(a.f2.unwrap_or(12.0), "f2")?);
    check_pos(f1, "f1")?;
    check_pos(f2v, "f2")?;
    if (f1 - f2v).abs() < 1e-9 * f1.max(f2v) {
        return Err(ToolError(format!("f1 and f2 must differ: equal frequencies ({} Hz) give no beats (f_beat = |f1 - f2| = 0)", trim(f1))));
    }
    let amp = fin(a.amp.unwrap_or(1.0), "amp")?;
    check_pos(amp, "amp")?;
    let (fb, tb, fa) = (bt::f_beat(f1, f2v), bt::beat_period(f1, f2v), bt::f_avg(f1, f2v));
    let tw = fin(a.duration.unwrap_or(2.0 * tb), "duration")?;
    check_pos(tw, "duration")?;
    if tw < tb * (1.0 - 1e-9) {
        return Err(ToolError(format!("duration {} s is shorter than one beat period 1/f_beat = {} s: show at least one beat", trim(tw), trim(tb))));
    }
    let fmax = f1.max(f2v);
    let cycles = tw * fmax;
    if cycles > 100.0 {
        return Err(ToolError(format!("{} cycles of the faster wave in {} s are too many to draw (at most 100): shorten `duration` (one beat period is {} s) or lower the frequencies", trim(cycles), trim(tw), trim(tb))));
    }
    let animate = a.animate.unwrap_or(true);
    let sweep = fin(a.sweep_time.unwrap_or(8.0), "sweep_time")?;
    check_pos(sweep, "sweep_time")?;
    let ns = ((cycles * 14.0).ceil() as usize).clamp(300, 1400);
    let ts: Vec<f64> = (0..=ns).map(|i| tw * i as f64 / ns as f64).collect();
    let sum_max = ts.iter().map(|&t| bt::sum(amp, f1, f2v, t).abs()).fold(0.0, f64::max);
    let tt = format!("{id}_t");
    let mut data = json!({});
    let mut created: Vec<String> = vec![];
    let mut t_end_s = 0.0;
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let look = is_25d(&w, &a.style)?;
        let (xw, yh) = (w.x[1] - w.x[0], w.y[1] - w.y[0]);
        let start = default_start(d, a.start);
        let t0 = start + 0.8;
        t_end_s = t0 + if animate { sweep } else { 0.0 } + 0.5;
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
        if rh * w.sy < 400.0 || rw * w.sx < 700.0 {
            return Err(ToolError(format!("the drawing area ({} by {} px) is too small for the traces and the readouts (needs at least 700 by 400 px): enlarge `rect` or `size`", (rw * w.sx).round(), (rh * w.sy).round())));
        }
        hide_world_scale(d, &wid);
        let gx = 14.0 / w.sx;
        let mk = |r: [f64; 4]| Card { r, sx: w.sx, sy: w.sy };
        let split = rc[0] + 0.62 * rw;
        let tr_card = mk([rc[0], rc[1], split - gx / 2.0, rc[3]]);
        let rd_card = mk([split + gx / 2.0, rc[1], rc[2], rc[3]]);
        let mut c = Ctx { id: id.clone(), wid: wid.clone(), created: vec![] };
        for (nm, cd) in [("traces", tr_card), ("readout", rd_card)] {
            let pid = format!("plate_{id}_{nm}");
            if look {
                put_plate_rect(d, &pid, &wid, &w, cd.r, start, &mut c.created)?;
            } else {
                let p = cd.r;
                let q = vec![[n(p[0]), n(p[1])], [n(p[2]), n(p[1])], [n(p[2]), n(p[3])], [n(p[0]), n(p[3])]];
                c.add(d, json!({"id": pid, "label": "panel", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 2, "points": q}), true, start, 0.8)?;
            }
        }
        // ---- trace card geometry (pixels from its lower-left corner)
        let (cw, ch) = (tr_card.w(), tr_card.h());
        let ap = ((ch - 290.0) / 8.0).clamp(14.0, 80.0); // pixel height of the amplitude A
        let (tx0, tx1) = (26.0, cw - 26.0);
        let kx = (tx1 - tx0) / tw;
        let xt = |t: f64| tx0 + kx * t;
        let top1 = ch - 62.0;
        let c1 = top1 - 28.0 - ap;
        let top2 = c1 - ap - 12.0;
        let c2 = top2 - 28.0 - ap;
        let top3 = c2 - ap - 12.0;
        let c3 = top3 - 28.0 - 2.0 * ap;
        let ax = c3 - 2.0 * ap - 14.0;
        let tc = &tr_card;
        c.text(d, "title", "Two close frequencies make beats", tc.pt(16.0, ch - CARD_TITLE_DROP), C_TEXT, "left", start)?;
        let amp_lbl = format!("A = {} m", f2(amp));
        let rows = [
            ("w1", top1, c1, format!("y1 = A cos(2π f1 t), f1 = {} Hz", trim(f1)), C_Y1),
            ("w2", top2, c2, format!("y2 = A cos(2π f2 t), f2 = {} Hz", trim(f2v)), C_Y2),
            ("sum", top3, c3, format!("y1 + y2, dashed envelope peak 2A = {} m", f2(2.0 * amp)), C_SUM),
        ];
        for (nm, top, cy, lbl, col) in &rows {
            c.text(d, &format!("{nm}_lbl"), lbl, tc.pt(16.0, top - 14.0), col, "left", start)?;
            c.seg(d, &format!("{nm}_zero"), tc.pt(tx0, *cy), tc.pt(tx1, *cy), C_MUTED, 1.0, true, false, "zero line", start)?;
        }
        c.text(d, "w1_amp", &amp_lbl, tc.pt(tx1, top1 - 14.0), C_MUTED, "right", start)?;
        c.text(d, "w2_amp", &amp_lbl, tc.pt(tx1, top2 - 14.0), C_MUTED, "right", start)?;
        let trace = |cy: f64, f: &dyn Fn(f64) -> f64| -> Vec<[String; 2]> { ts.iter().map(|&t| tc.pt(xt(t), cy + ap * f(t) / amp)).collect() };
        c.line(d, "y1", "wave 1", trace(c1, &|t| bt::wave(amp, f1, t)), C_Y1, 4.0, false, start)?;
        c.line(d, "y2", "wave 2", trace(c2, &|t| bt::wave(amp, f2v, t)), C_Y2, 4.0, false, start)?;
        c.line(d, "sum", "sum of the waves", trace(c3, &|t| bt::sum(amp, f1, f2v, t)), C_SUM, 4.0, false, start)?;
        c.line(d, "env_up", "envelope", trace(c3, &|t| bt::envelope(amp, f1, f2v, t)), C_ENV, 3.0, true, start)?;
        c.line(d, "env_dn", "envelope", trace(c3, &|t| -bt::envelope(amp, f1, f2v, t)), C_ENV, 3.0, true, start)?;
        // time axis with ticks
        c.seg(d, "axis", tc.pt(tx0, ax), tc.pt(tx1, ax), C_MUTED, 2.0, false, false, "time axis", start)?;
        let step = nice_step(tw / 5.0);
        let mut k = 0;
        while (k as f64) * step <= tw * (1.0 + 1e-9) {
            let t = k as f64 * step;
            c.seg(d, &format!("tick{k}"), tc.pt(xt(t), ax), tc.pt(xt(t), ax - 8.0), C_MUTED, 2.0, false, false, "tick", start)?;
            c.text(d, &format!("tick{k}_lbl"), &format!("{} s", trim(t)), tc.pt(xt(t), ax - 24.0), C_MUTED, "center", start)?;
            k += 1;
        }
        // one beat period
        let (xb0, xb1) = (xt(0.0), xt(tb));
        let yb = ax - 54.0;
        for (nm, x) in [("beat_g0", xb0), ("beat_g1", xb1)] {
            c.seg(d, nm, tc.pt(x, c3 + 2.0 * ap), tc.pt(x, ax), C_BEAT, 2.0, true, false, "beat period guide", start)?;
        }
        c.seg(d, "beat_a", tc.pt(xb0, yb), tc.pt(xb1, yb), C_BEAT, 3.0, false, false, "one beat period", start)?;
        for (nm, x) in [("beat_e0", xb0), ("beat_e1", xb1)] {
            c.seg(d, nm, tc.pt(x, yb - 8.0), tc.pt(x, yb + 8.0), C_BEAT, 3.0, false, false, "end of the beat period", start)?;
        }
        c.text(d, "beat_lbl", &format!("one beat: 1/f_beat = {} s", trim(tb)), tc.pt(tx0, yb - 30.0), C_BEAT, "left", start)?;
        // readout card
        let rr = &rd_card;
        let rh_px = rr.h();
        c.text(d, "rd_title", "Readouts", rr.pt(16.0, rh_px - CARD_TITLE_DROP), C_MUTED, "left", start)?;
        let lines = [
            (format!("f1 = {} Hz", trim(f1)), C_Y1),
            (format!("f2 = {} Hz", trim(f2v)), C_Y2),
            (format!("f_beat = |f1-f2| = {} Hz", trim(fb)), C_ENV),
            (format!("1/f_beat = {} s", trim(tb)), C_BEAT),
            (format!("f_avg = ½(f1+f2) = {} Hz", trim(fa)), C_SUM),
            ("envelope 2A|cos(π Δf t)|".to_string(), C_ENV),
            (format!("peak 2A = {} m", f2(2.0 * amp)), C_ENV),
        ];
        for (i, (t, col)) in lines.iter().enumerate() {
            c.text(d, &format!("rd{}", i + 1), t, rr.pt(16.0, rh_px - 64.0 - 28.0 * i as f64), col, "left", start)?;
        }
        let tr = format!("({tt})");
        let mut map = json!({"sx": w.sx, "sy": w.sy});
        if animate {
            ensure_tracker(d, &tt, 0.0)?;
            tween(d, &tt, 0.0, tw, t0, sweep)?;
            let xe = format!("({})+({})*{tr}", n(tx0), n(kx));
            let wy = |f: f64, row: f64, scale: f64| format!("({})+({})*(cos({}*{tr}))", n(row), n(ap * scale), n(std::f64::consts::TAU * f));
            let ysum = |row: f64| format!("({})+({})*(cos({}*{tr})+cos({}*{tr}))", n(row), n(ap), n(std::f64::consts::TAU * f1), n(std::f64::consts::TAU * f2v));
            for (nm, row, half) in [("cursor1", c1, ap), ("cursor2", c2, ap), ("cursor3", c3, 2.0 * ap)] {
                c.seg(d, nm, tc.pe(&xe, &n(row - half)), tc.pe(&xe, &n(row + half)), C_TEXT, 2.0, false, false, "time cursor", start)?;
            }
            for (nm, row, f, lbl, col) in [("d1", c1, f1, "wave 1 now", C_Y1), ("d2", c2, f2v, "wave 2 now", C_Y2)] {
                let p = tc.pe(&xe, &wy(f, row, 1.0));
                c.dot(d, nm, lbl, p[0].clone(), p[1].clone(), 6.0, col, start)?;
            }
            let p = tc.pe(&xe, &ysum(c3));
            c.dot(d, "d3", "sum now", p[0].clone(), p[1].clone(), 6.0, C_SUM, start)?;
            let (w1e, w2e) = (format!("{}*cos({}*{tr})", n(amp), n(std::f64::consts::TAU * f1)), format!("{}*cos({}*{tr})", n(amp), n(std::f64::consts::TAU * f2v)));
            let env = format!("2*{}*abs(cos({}*{tr}))", n(amp), n(std::f64::consts::PI * (f1 - f2v)));
            let live = [
                (format!("t = {{{tr}:.2f}} s"), C_TEXT),
                (format!("y1 = {{{w1e}:.2f}} m"), C_Y1),
                (format!("y2 = {{{w2e}:.2f}} m"), C_Y2),
                (format!("y1 + y2 = {{{w1e}+{w2e}:.2f}} m"), C_SUM),
                (format!("envelope = {{{env}:.2f}} m"), C_ENV),
            ];
            let base = rh_px - 64.0 - 28.0 * lines.len() as f64 - 22.0;
            c.text(d, "live_title", "Live", rr.pt(16.0, base + 6.0), C_MUTED, "left", start)?;
            for (i, (t, col)) in live.iter().enumerate() {
                crate::tools::text::check_template(d, t).map_err(|e| ToolError(format!("internal readout template: {}", e.0)))?;
                c.text(d, &format!("live{}", i + 1), t, rr.pt(16.0, base - 28.0 - 28.0 * i as f64), col, "left", start)?;
            }
        }
        map["trace_card"] = json!({"x0": tc.r[0] + tx0 / w.sx, "x1": tc.r[0] + tx1 / w.sx, "px_per_s": kx, "amp_px": ap, "centres_y": [tc.r[1] + c1 / w.sy, tc.r[1] + c2 / w.sy, tc.r[1] + c3 / w.sy]});
        data = json!({"f1": f1, "f2": f2v, "amp": amp, "f_beat": fb, "beat_period": tb, "f_avg": fa, "peak_amplitude": 2.0 * amp,
            "sum_max_sampled": sum_max, "window": tw, "cycles_fast": cycles, "samples": ns + 1, "animate": animate,
            "envelope_expr": format!("2*{}*abs(cos({}*t))", n(amp), n(std::f64::consts::PI * (f1 - f2v))), "map": map,
            "start": start, "motion_starts": r3(t0), "motion_end": r3(t_end_s), "end": r3(t_end_s)});
        if animate {
            data["tracker"] = json!(tt);
        }
        if look {
            auto_look(d, &c.created, &[]);
        }
        created = c.created.clone();
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, t_end_s);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    let summary = format!("beats `{id}`: f1 = {} Hz, f2 = {} Hz, f_beat = {} Hz, beat period {} s, f_avg = {} Hz, peak 2A = {} m", trim(f1), trim(f2v), trim(fb), trim(tb), trim(fa), f2(2.0 * amp));
    Ok(Outcome::new(summary).created(created).data(data))
}
