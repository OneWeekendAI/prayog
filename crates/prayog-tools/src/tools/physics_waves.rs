//! Physics toolset, part 4: waves. `phys_wave` draws a travelling wave (with a tracked particle), a standing wave
//! (nodes and antinodes marked) or the superposition of two waves. Everything is closed form: the curves are graphs
//! whose expressions use a physical-time tracker, so playback is exact and scrubbable.
use super::build::n;
use super::physics::*;
use super::physics_look::{is_25d, lit_point, put_curve_fx, put_plate};
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::session::Session;
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

const PI: f64 = std::f64::consts::PI;

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_wave", "physics", 2, "A wave in a world (put the x axis in the middle: y_min = -y_max). mode `travelling`: y = A sin(kx -/+ wt) with a tracked particle that only moves up and down; `standing`: 2A sin(kx) cos(wt) with nodes and antinodes marked (node spacing lambda/2); `superposition`: two travelling waves and their sum. Returns v = f*lambda, period, k, omega, node positions and the y expression.", WaveArgs, r#"{"id":"wave","mode":"travelling","amplitude":1,"wavelength":4,"frequency":0.5}"#, phys_wave)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WaveArgs {
    /// Id prefix (default `wave`): the curves are `<id>_w1`, `<id>_w2`, `<id>_sum` ...
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `travelling` (default), `standing` or `superposition`.
    pub mode: Option<String>,
    /// Amplitude of the first wave in metres.
    pub amplitude: f64,
    /// Wavelength in metres (give this, or `n` for a standing wave on a fixed string).
    pub wavelength: Option<f64>,
    /// Standing wave on a string fixed at both ends: the harmonic number n = 1, 2, 3 ... Then lambda = 2 L / n with nodes at both ends (n = 1 is the fundamental, half a wavelength between the ends), the string running from the world's left edge for `length` metres. Replaces `wavelength`.
    pub n: Option<u32>,
    /// With `n`: length L of the fixed string in metres (default: the width of the world).
    pub length: Option<f64>,
    /// Mark lambda (a dimension line between two crests, `λ = 4 m`) and the amplitude (a vertical dimension from the axis to a crest, `A = 1 m`; for a standing wave `2A`, the antinode's swing). Travelling and standing modes; default true when the world has room for them.
    pub marks: Option<bool>,
    /// Frequency in Hz.
    pub frequency: f64,
    /// `right` (default) or `left`: direction of the (first) travelling wave.
    pub direction: Option<String>,
    /// Superposition: amplitude of the second wave in metres (default: same as the first).
    pub amplitude2: Option<f64>,
    /// Superposition: wavelength of the second wave in metres (default 0.75 x the first).
    pub wavelength2: Option<f64>,
    /// Superposition: frequency of the second wave in Hz (default: same as the first).
    pub frequency2: Option<f64>,
    /// Superposition: direction of the second wave (default: same as the first).
    pub direction2: Option<String>,
    /// Number of periods of the first wave to play (default 2).
    pub periods: Option<f64>,
    /// Playback seconds per physical second (default: one period lasts 2.5 s).
    pub time_scale: Option<f64>,
    /// Seconds the motion lasts on screen (`periods` periods are played in exactly this time); replaces `time_scale` (give one of the two).
    pub duration: Option<f64>,
    /// Fade every object this tool created out over 0.45 s, ending when the motion ends (default false). The world is kept for later beats.
    pub fade_out: Option<bool>,
    /// Travelling: x of the tracked particle in metres (default: about 1.25 wavelengths from the left edge). `particle:false` hides it.
    pub particle: Option<Value>,
    /// Standing: also draw the two travelling waves that make it, dashed (default true). Superposition always draws its two waves.
    pub components: Option<bool>,
    /// Draw the text `lambda, f, v` in the corner (default true).
    pub info: Option<bool>,
    /// Reveal time (default: end of the timeline); the motion starts 0.8 s later.
    pub start: Option<f64>,
    /// `2.5d` (default, inherits the world's `style`): a raised dark panel behind the wave, glowing curves with a soft drop shadow and lit beads for the particle, nodes and antinodes. `flat` is the plain curves and dots.
    pub style: Option<String>,
}

struct Wv {
    a: f64,
    lam: f64,
    f: f64,
    dir: f64,
}
impl Wv {
    fn k(&self) -> f64 {
        2.0 * PI / self.lam
    }
    fn w(&self) -> f64 {
        2.0 * PI * self.f
    }
    /// `A sin(k x - dir w t)` with `x` and `t` given as expression text.
    fn expr(&self, x: &str, t: &str) -> String {
        format!("({})*sin({}*{x}-({})*{t})", n(self.a), n(self.k()), n(self.dir * self.w()))
    }
}

fn dir_of(s: &Option<String>, what: &str) -> Result<f64> {
    match s.as_deref() {
        None | Some("right") => Ok(1.0),
        Some("left") => Ok(-1.0),
        Some(o) => Err(ToolError(format!("{what} `{o}` must be `right` or `left`"))),
    }
}

fn phys_wave(s: &mut Session, a: WaveArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "wave".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let mode = a.mode.clone().unwrap_or_else(|| "travelling".into());
    if !["travelling", "standing", "superposition"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (travelling, standing or superposition)")));
    }
    // wavelength: given, or from the harmonic n on a fixed string (lambda = 2 L / n)
    let (lam, string_len) = match (a.wavelength, a.n) {
        (Some(_), Some(_)) => return Err(ToolError("give `wavelength` or `n`, not both (with `n`, lambda = 2 L / n)".into())),
        (None, None) => return Err(ToolError("give `wavelength` (m) or, for a standing wave on a fixed string, the harmonic number `n`".into())),
        (Some(l), None) => {
            if a.length.is_some() {
                return Err(ToolError("`length` goes with `n` (the fixed string's length)".into()));
            }
            (l, None)
        }
        (None, Some(nh)) => {
            if mode != "standing" {
                return Err(ToolError("`n` (harmonic number) is for mode `standing`".into()));
            }
            if nh == 0 {
                return Err(ToolError("n must be 1 or more (n = 1 is the fundamental)".into()));
            }
            let wd = get_world(s.doc(), &wid)?;
            let len = a.length.unwrap_or(wd.x[1] - wd.x[0]);
            check_pos(len, "length")?;
            if len > wd.x[1] - wd.x[0] + 1e-9 {
                return Err(ToolError(format!("the string is {} m long but the world is only {} m wide", n(len), n(wd.x[1] - wd.x[0]))));
            }
            (2.0 * len / nh as f64, Some((len, nh)))
        }
    };
    for (v, w) in [(a.amplitude, "amplitude"), (lam, "wavelength"), (a.frequency, "frequency")] {
        check_pos(v, w)?;
    }
    let periods = a.periods.unwrap_or(2.0);
    check_pos(periods, "periods")?;
    let w1 = Wv { a: a.amplitude, lam, f: a.frequency, dir: dir_of(&a.direction, "direction")? };
    let w2 = Wv {
        a: a.amplitude2.unwrap_or(a.amplitude),
        lam: a.wavelength2.unwrap_or(lam * 0.75),
        f: a.frequency2.unwrap_or(a.frequency),
        dir: if a.direction2.is_some() { dir_of(&a.direction2, "direction2")? } else { w1.dir },
    };
    for (v, w) in [(w2.a, "amplitude2"), (w2.lam, "wavelength2"), (w2.f, "frequency2")] {
        check_pos(v, w)?;
    }
    let period = 1.0 / w1.f;
    if a.duration.is_some() && a.time_scale.is_some() {
        return Err(ToolError("give `duration` or `time_scale`, not both".into()));
    }
    let slow = match a.duration {
        Some(dd) => {
            check_pos(dd, "duration")?;
            dd / (periods * period)
        }
        None => a.time_scale.unwrap_or(2.5 / period),
    };
    check_pos(slow, "time_scale")?;
    let mut created = vec![];
    let mut data = json!({});
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let (x0, x1) = (w.x[0], w.x[1]);
        let amax = match mode.as_str() {
            "standing" => 2.0 * w1.a,
            "superposition" => w1.a + w2.a,
            _ => w1.a,
        };
        // room: the curve, plus (standing) the lambda/2 bracket below it; the info text sits above
        let need = if mode == "standing" { amax * 1.6 } else if mode == "superposition" { amax * 1.45 } else { amax * 1.3 };
        if w.y[1] < need || w.y[0] > -need {
            return Err(ToolError(format!("the wave needs y from -{} to {} m but the world covers {}..{} m: make the world with y_min = -{} and y_max = {}", n(need), n(need), n(w.y[0]), n(w.y[1]), n(need.ceil()), n(need.ceil()))));
        }
        // a standing wave may show just the fundamental (a string of length lambda/2); the others need a full wavelength
        let min_w = if mode == "standing" { 0.5 * w1.lam } else { w1.lam };
        if x1 - x0 < min_w - 1e-9 {
            return Err(ToolError(if mode == "standing" { "the world is narrower than half a wavelength".into() } else { "the world is narrower than one wavelength".into() }));
        }
        let look = is_25d(&w, &a.style)?;
        let start = default_start(d, a.start);
        let t0 = start + 0.8;
        if look {
            put_plate(d, &format!("{id}_plate"), &wid, &w, start, &mut created)?;
        }
        let tr = format!("{id}_t");
        ensure_tracker(d, &tr, 0.0)?;
        // a fixed string (harmonic `n`) has its nodes at both ends: it runs from the left edge for its length
        let (xo, xe) = match string_len {
            Some((l, _)) => (x0, x0 + l),
            None => (0.0, x1),
        };
        let (cx0, cx1) = if string_len.is_some() { (x0, xe) } else { (x0, x1) };
        let xs = if xo == 0.0 { "x".to_string() } else { format!("(x-{})", n(xo)) };
        let curve = |id: &str, label: &str, expr: String, col: &str, width: f64, dash: bool| -> Value {
            let mut o = json!({"id": id, "label": label, "type": "graph", "on": wid, "expr": expr, "x_range": [n(cx0), n(cx1)], "color": col, "width": width});
            if dash {
                o["dash"] = json!([10, 8]);
            }
            o
        };
        let y_expr: String;
        let mut extra = json!({});
        let mut info_lines: Vec<String> = vec![];
        match mode.as_str() {
            "travelling" => {
                y_expr = w1.expr("x", &tr);
                let cid = format!("{id}_w1");
                fresh_check(d, &cid)?;
                let cv = curve(&cid, "travelling wave", y_expr.clone(), C_VEL, 4.0, false);
                if look {
                    put_curve_fx(d, &cv, &w, 7.0, start, &mut created)?;
                }
                put(d, cv);
                reveal(d, &cid, start, 0.8, false);
                created.push(cid);
                if a.particle.as_ref().is_none_or(|v| v != &json!(false)) {
                    let xp = a.particle.as_ref().and_then(Value::as_f64).unwrap_or_else(|| (x0 + 1.25 * w1.lam).min(x1 - 0.5 * w1.lam));
                    if !(xp >= x0 && xp <= x1) {
                        return Err(ToolError("particle x is outside the world".into()));
                    }
                    let (gd, pt) = (format!("{id}_guide"), format!("{id}_particle"));
                    fresh_check(d, &gd)?;
                    fresh_check(d, &pt)?;
                    let mut g = seg_obj(&gd, &wid, [n(xp), n(-1.12 * w1.a)], [n(xp), n(1.12 * w1.a)], C_MUTED, 2.0, false);
                    g["dash"] = json!([6, 6]);
                    put(d, g);
                    put(d, json!({"id": pt, "label": "tracked particle", "type": "point", "on": wid, "x": n(xp), "y": w1.expr(&n(xp), &tr), "radius": if look { 11 } else { 9 }, "color": C_FORCE}));
                    if look {
                        lit_point(d, &pt, C_FORCE);
                    }
                    reveal(d, &gd, start + 0.4, 0.4, false);
                    reveal(d, &pt, start + 0.4, 0.4, true);
                    created.extend([gd, pt]);
                    extra["particle_x"] = json!(xp);
                    extra["particle_max_speed"] = json!(r6(w1.a * w1.w()));
                }
                // marks riding on a crest (they follow it, wrapping back one wavelength to the next crest): lambda to the
                // next crest above the wave, and the amplitude from the axis up to the crest
                if a.marks.unwrap_or(true) && w.y[1] >= amax * 1.4 + 46.0 / w.sy {
                    let lam = w1.lam;
                    let xb = x0 + 0.3 * lam;
                    let xc = format!("(({})+mod({}+({})*{tr}-({}),{}))", n(xb), n(lam / 4.0), n(w1.dir * w1.f * lam), n(xb), n(lam));
                    let (ml, mll, ma, mal) = (format!("{id}_lam"), format!("{id}_lam_lbl"), format!("{id}_amp"), format!("{id}_amp_lbl"));
                    // roomy world: the lambda line stands well above the amplitude label; a cramped one keeps the compact layout
                    let roomy = w.y[1] - 0.1 * (w.y[1] - w.y[0]) >= amax + 112.0 / w.sy; // clear of the info line
                    let ya = if roomy { amax + 60.0 / w.sy } else { amax * 1.4 };
                    if x1 >= xb + 2.0 * lam {
                        for i in [&ml, &mll] {
                            fresh_check(d, i)?;
                        }
                        let mut seg = seg_obj(&ml, &wid, [xc.clone(), n(ya)], [format!("{xc}+{}", n(lam)), n(ya)], C_ACC, 3.0, true);
                        seg["arrow"] = json!("both");
                        put(d, seg);
                        put(d, text_obj(&mll, &wid, &format!("λ = {} m", r4(lam)), [format!("{xc}+{}", n(lam / 2.0)), n(ya + 26.0 / w.sy)], 20.0, C_ACC, "center"));
                        reveal(d, &ml, start + 0.6, 0.5, false);
                        reveal(d, &mll, start + 0.6, 0.5, false);
                        created.extend([ml, mll]);
                    }
                    for i in [&ma, &mal] {
                        fresh_check(d, i)?;
                    }
                    put(d, seg_obj(&ma, &wid, [xc.clone(), "0".into()], [xc.clone(), n(w1.a)], C_ACC, 3.0, true));
                    put(d, text_obj(&mal, &wid, &format!("A = {} m", r4(w1.a)), if roomy { [xc.clone(), n(w1.a + 20.0 / w.sy)] } else { [format!("({xc})-{}", n(10.0 / w.sx)), n(w1.a + 17.0 / w.sy)] }, 20.0, C_ACC, if roomy { "center" } else { "right" }));
                    reveal(d, &ma, start + 0.6, 0.5, false);
                    reveal(d, &mal, start + 0.6, 0.5, false);
                    created.extend([ma, mal]);
                }
                info_lines.push(format!("λ = {} m,  f = {} Hz,  v = fλ = {} m/s", r4(w1.lam), r4(w1.f), r4(w1.f * w1.lam)));
            }
            "standing" => {
                let (k, om) = (w1.k(), w1.w());
                y_expr = format!("({})*sin({}*{xs})*cos({}*{tr})", n(2.0 * w1.a), n(k), n(om));
                let cid = format!("{id}_w1");
                fresh_check(d, &cid)?;
                let cv = curve(&cid, "standing wave", y_expr.clone(), C_BODY, 4.0, false);
                if look {
                    put_curve_fx(d, &cv, &w, 7.0, start, &mut created)?;
                }
                put(d, cv);
                reveal(d, &cid, start, 0.8, false);
                created.push(cid);
                if a.components.unwrap_or(true) {
                    for (suffix, dir, col) in [("r", 1.0, C_VEL), ("l", -1.0, C_FORCE)] {
                        let cid = format!("{id}_{suffix}");
                        fresh_check(d, &cid)?;
                        let comp = Wv { a: w1.a, lam: w1.lam, f: w1.f, dir };
                        let mut o = curve(&cid, if dir > 0.0 { "wave to the right" } else { "wave to the left" }, comp.expr(&xs, &tr), col, 2.0, true);
                        o["opacity"] = json!("0.6");
                        put(d, o);
                        reveal(d, &cid, start + 0.2, 0.6, false);
                        created.push(cid);
                    }
                }
                // nodes at n lambda/2, antinodes at (n + 1/2) lambda/2
                let half = w1.lam / 2.0;
                let (mut nodes, mut anti) = (vec![], vec![]);
                if let Some((_, nh)) = string_len {
                    nodes = (0..=nh).map(|j| r6(xo + j as f64 * half)).collect();
                    anti = (0..nh).map(|j| r6(xo + (j as f64 + 0.5) * half)).collect();
                } else {
                    let mut j = (x0 / half).ceil() as i64;
                    while (j as f64) * half <= x1 + 1e-9 {
                        nodes.push(r6(j as f64 * half));
                        j += 1;
                    }
                    let mut j = ((x0 / half) - 0.5).ceil() as i64;
                    while (j as f64 + 0.5) * half <= x1 + 1e-9 {
                        anti.push(r6((j as f64 + 0.5) * half));
                        j += 1;
                    }
                }
                for (i, x) in nodes.iter().enumerate() {
                    let pid = format!("{id}_n{}", i + 1);
                    fresh_check(d, &pid)?;
                    put(d, json!({"id": pid, "label": "node", "type": "point", "on": wid, "x": n(*x), "y": "0", "radius": 8, "color": C_FORCE}));
                    if look {
                        lit_point(d, &pid, C_FORCE);
                    }
                    reveal(d, &pid, start + 0.6, 0.4, true);
                    created.push(pid);
                }
                for (i, x) in anti.iter().enumerate() {
                    let pid = format!("{id}_a{}", i + 1);
                    fresh_check(d, &pid)?;
                    let sg = (k * (x - xo)).sin().signum();
                    put(d, json!({"id": pid, "label": "antinode", "type": "point", "on": wid, "x": n(*x), "y": format!("({})*cos({}*{tr})", n(2.0 * w1.a * sg), n(om)), "radius": 7, "color": C_ACC}));
                    if look {
                        lit_point(d, &pid, C_ACC);
                    }
                    reveal(d, &pid, start + 0.6, 0.4, true);
                    created.push(pid);
                }
                // lambda/2 bracket between the first two nodes
                if nodes.len() >= 2 {
                    let (xa, xb) = (nodes[0], nodes[1]);
                    let yb = -amax * 1.2;
                    let (br, bl) = (format!("{id}_gap"), format!("{id}_gap_lbl"));
                    fresh_check(d, &br)?;
                    fresh_check(d, &bl)?;
                    let mut seg = seg_obj(&br, &wid, [n(xa), n(yb)], [n(xb), n(yb)], C_MUTED, 3.0, true);
                    seg["arrow"] = json!("both");
                    put(d, seg);
                    put(d, text_obj(&bl, &wid, &format!("λ/2 = {} m", r4(half)), [n((xa + xb) / 2.0), n(yb - 26.0 / w.sy)], 20.0, C_MUTED, "center"));
                    reveal(d, &br, t0 + 0.2, 0.5, false);
                    reveal(d, &bl, t0 + 0.2, 0.5, false);
                    created.extend([br, bl]);
                }
                // marks: lambda between two crests (same-sign antinodes, a wavelength apart) and the antinode's swing 2A
                if a.marks.unwrap_or(true) && w.y[1] >= amax * 1.6 {
                    let lam = w1.lam;
                    let crest = anti.iter().copied().find(|x| (k * (x - xo)).sin() > 0.0 && anti.iter().any(|y| (y - x - lam).abs() < 1e-6));
                    let (ml, mll, ma, mal) = (format!("{id}_lam"), format!("{id}_lam_lbl"), format!("{id}_amp"), format!("{id}_amp_lbl"));
                    let ya = amax * 1.5;
                    if let Some(xa) = crest {
                        for i in [&ml, &mll] {
                            fresh_check(d, i)?;
                        }
                        let mut seg = seg_obj(&ml, &wid, [n(xa), n(ya)], [n(xa + lam), n(ya)], C_ACC, 3.0, true);
                        seg["arrow"] = json!("both");
                        put(d, seg);
                        put(d, text_obj(&mll, &wid, &format!("λ = {} m", r4(lam)), [n(xa + lam / 2.0), n(ya + 26.0 / w.sy)], 20.0, C_ACC, "center"));
                        reveal(d, &ml, t0 + 0.2, 0.5, false);
                        reveal(d, &mll, t0 + 0.2, 0.5, false);
                        created.extend([ml, mll]);
                    }
                    // the amplitude of the standing wave at an antinode is 2A: from the axis to the antinode's highest point
                    if let Some(xa) = anti.iter().copied().find(|x| (k * (x - xo)).sin() > 0.0).or(anti.first().copied()) {
                        for i in [&ma, &mal] {
                            fresh_check(d, i)?;
                        }
                        put(d, seg_obj(&ma, &wid, [n(xa), "0".into()], [n(xa), n(amax)], C_ACC, 3.0, true));
                        put(d, text_obj(&mal, &wid, &format!("2A = {} m", r4(amax)), [n(xa), n(amax + 22.0 / w.sy)], 20.0, C_ACC, "center"));
                        reveal(d, &ma, t0 + 0.2, 0.5, false);
                        reveal(d, &mal, t0 + 0.2, 0.5, false);
                        created.extend([ma, mal]);
                    }
                }
                info_lines.push(format!("λ = {} m,  f = {} Hz,  v = fλ = {} m/s", r4(w1.lam), r4(w1.f), r4(w1.f * w1.lam)));
                extra["nodes"] = json!(nodes);
                extra["antinodes"] = json!(anti);
                extra["node_spacing"] = json!(r6(half));
            }
            _ => {
                let (e1, e2) = (w1.expr("x", &tr), w2.expr("x", &tr));
                y_expr = format!("{e1}+{e2}");
                for (suffix, label, expr, col, wd, dash) in [("w1", "wave 1", e1.clone(), C_VEL, 2.5, true), ("w2", "wave 2", e2.clone(), C_FORCE, 2.5, true), ("sum", "sum of the waves", y_expr.clone(), C_BODY, 5.0, false)] {
                    let cid = format!("{id}_{suffix}");
                    fresh_check(d, &cid)?;
                    let cv = curve(&cid, label, expr, col, wd, dash);
                    if look && suffix == "sum" {
                        put_curve_fx(d, &cv, &w, 7.0, start, &mut created)?;
                    }
                    put(d, cv);
                    reveal(d, &cid, start, 0.8, false);
                    created.push(cid);
                }
                // the key sits in one row at the top, right to left, clear of the info text on the left
                let mut xr = x1 - 0.02 * (x1 - x0);
                for (i, (txt, col)) in [("sum", C_BODY), ("second wave", C_FORCE), ("first wave", C_VEL)].iter().enumerate() {
                    let lid = format!("{id}_key{}", 3 - i);
                    fresh_check(d, &lid)?;
                    put(d, text_obj(&lid, &wid, txt, [n(xr), n(w.y[1] - 0.07 * (w.y[1] - w.y[0]))], 22.0, col, "right"));
                    reveal(d, &lid, start, 0.4, false);
                    created.push(lid);
                    xr -= (prayog_core::text::text_width(txt, 22.0) as f64 + 36.0) / w.sx;
                }
                info_lines.push(format!("v = fλ: {} m/s and {} m/s", r4(w1.f * w1.lam), r4(w2.f * w2.lam)));
                extra["speed2"] = json!(r6(w2.f * w2.lam));
                extra["wavelength2"] = json!(w2.lam);
                extra["frequency2"] = json!(w2.f);
                extra["amplitude2"] = json!(w2.a);
                extra["max_sum_amplitude"] = json!(r6(w1.a + w2.a));
            }
        }
        if a.info.unwrap_or(true) && mode != "superposition" {
            let iid = format!("{id}_info");
            fresh_check(d, &iid)?;
            put(d, text_obj(&iid, &wid, &info_lines[0], [n(x1 - 0.02 * (x1 - x0)), n(w.y[1] - 0.1 * (w.y[1] - w.y[0]))], 22.0, C_TEXT, "right"));
            reveal(d, &iid, start + 0.6, 0.5, false);
            created.push(iid);
        } else if a.info.unwrap_or(true) {
            let iid = format!("{id}_info");
            fresh_check(d, &iid)?;
            put(d, text_obj(&iid, &wid, &info_lines[0], [n(x0 + 0.02 * (x1 - x0)), n(w.y[1] - 0.1 * (w.y[1] - w.y[0]))], 22.0, C_TEXT, "left"));
            reveal(d, &iid, start + 0.6, 0.5, false);
            created.push(iid);
        }
        let dur = periods * period * slow;
        tween(d, &tr, 0.0, periods * period, t0, dur)?;
        data = json!({"id": id, "mode": mode, "time": tr, "speed": r6(w1.f * w1.lam), "period": r6(period), "frequency": w1.f, "wavelength": w1.lam,
            "wave_number": r6(w1.k()), "omega": r6(w1.w()), "amplitude": w1.a, "y_expr": y_expr, "start": start, "motion_starts": r3(t0), "end": r3(t0 + dur), "time_scale": r6(slow)});
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, t0 + dur);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        if let (Some(o), Some(e)) = (data.as_object_mut(), extra.as_object()) {
            o.extend(e.clone());
        }
        Ok(())
    })?;
    Ok(Outcome::new(format!("{} wave `{id}`: v = f*lambda = {} m/s, T = {} s", mode, data["speed"], data["period"])).created(created).data(data))
}
