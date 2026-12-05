//! Physics toolset: `phys_doppler`. A source moving at speed `vs` through a medium where waves travel at `c`, emitting a
//! circular wavefront every `1/f0` seconds; two stationary observers (ahead of and behind the source) with a readout
//! of the frequency each one hears, `f0 c / (c - vs)` ahead and `f0 c / (c + vs)` behind. For `vs >= c` a shock cone
//! (Mach cone) is drawn and the `Mach` caption appears. The maths lives in `crate::physics::doppler`.
//!
//! Real wave speeds are far too fast to watch, so the picture runs in slow motion: the tracker `<id>_t` counts
//! *physical* seconds and is tweened over the scene's `duration`; the factor is reported as `slow` (physical s per
//! scene s). Wavefront k is emitted at physical time k / f0 from the source's position then, so successive centres are
//! `vs / f0` metres apart and successive circles `c / f0` metres apart, exactly as drawn.
use super::build::n;
use super::physics::*;
use super::physics_look::{is_25d, lit_point, put_plate};
use super::physics_rays::p2;
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::doppler::doppler_freq;
use crate::registry::ToolDef;
use crate::session::Session;
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};
use std::f64::consts::PI;

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_doppler", "physics", 2, "Doppler effect in a world (metres): a source moving right at vs (m/s) in a medium with wave speed c (m/s), emitting expanding circular wavefronts at frequency f0 (Hz), one every 1/f0 s, so their centres are vs/f0 m apart. Two stationary observers, one ahead and one behind, with readouts of the frequency they hear: f' = f0 c / (c - vs) ahead, f0 c / (c + vs) behind. vs >= c draws the shock cone and a `Mach` caption (vs may be beyond 0.9 c). Runs in slow motion (`slow` physical seconds per scene second). Returns f_front, f_behind, mach, T_emit, wavelength, slow and every wavefront's centre.", DopplerArgs, r#"{"id":"dop","f0":440,"c":340,"vs":34}"#, phys_doppler)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DopplerArgs {
    /// Id prefix (default `dop`); parts are `<id>_source`, `<id>_w0`, `<id>_w1` ..., `<id>_obs_front`, `<id>_obs_back`, `<id>_read_front` ...
    pub id: Option<String>,
    /// World id (default `world`), in metres.
    pub world: Option<String>,
    /// Emitted frequency in Hz (default 440).
    pub f0: Option<f64>,
    /// Wave speed in the medium in m/s (default 340, sound in air).
    pub c: Option<f64>,
    /// Source speed in m/s, 0 or more, moving right (default 34 = 0.1 c). May equal or exceed c.
    pub vs: Option<f64>,
    /// Height of the source's line in metres (default: the world's centre).
    pub y: Option<f64>,
    /// How far the source travels, as a fraction of the world width, 0.1 to 0.6 (default 0.45). The source starts 30% across.
    pub size: Option<f64>,
    /// Draw the shock cone when vs >= c (default true).
    pub cone: Option<bool>,
    /// Seconds the motion lasts on screen (default 8).
    pub duration: Option<f64>,
    /// Fade every object this tool created out over 0.45 s, ending when the motion ends (default false). The world is kept for later beats.
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline); the motion starts 0.8 s later.
    pub start: Option<f64>,
    /// Most wavefronts to draw, 1 to 400 (default 120). Each is a curve every frame and the linter walks them all, so keep it modest; raise it only for a very low-speed picture.
    pub max_wavefronts: Option<usize>,
    /// `2.5d` (default, inherits the world's `style`): the wave tank is a raised dark panel, the source and observers are lit glowing beads and the shock cone glows. `flat` is the plain dots and lines.
    pub style: Option<String>,
}

const DEFAULT_FRONTS: usize = 120;
const MAX_FRONTS_LIMIT: usize = 400;

fn q(x: f64) -> String {
    format!("({})", n(x))
}

fn add(d: &mut crate::session::Doc, created: &mut Vec<String>, v: Value, start: f64, dur: f64, fade: bool) -> Result<()> {
    let id = v["id"].as_str().unwrap_or_default().to_string();
    fresh_check(d, &id)?;
    put(d, v);
    reveal(d, &id, start, dur, fade);
    created.push(id);
    Ok(())
}

fn phys_doppler(s: &mut Session, a: DopplerArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "dop".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let f0 = a.f0.unwrap_or(440.0);
    let c = a.c.unwrap_or(340.0);
    let vs = a.vs.unwrap_or(34.0);
    check_pos(f0, "f0")?;
    check_pos(c, "c")?;
    if !vs.is_finite() || vs < 0.0 {
        return Err(ToolError("vs must be 0 or more (m/s): the source moves to the right".into()));
    }
    let size = a.size.unwrap_or(0.45);
    if !size.is_finite() || !(0.1..=0.6).contains(&size) {
        return Err(ToolError("size is the source's travel as a fraction of the world width, 0.1 to 0.6".into()));
    }
    let dur = a.duration.unwrap_or(8.0);
    check_pos(dur, "duration")?;
    let max_fronts = a.max_wavefronts.unwrap_or(DEFAULT_FRONTS);
    if !(1..=MAX_FRONTS_LIMIT).contains(&max_fronts) {
        return Err(ToolError(format!("max_wavefronts must be 1 to {MAX_FRONTS_LIMIT}")));
    }
    let (f_front, f_back) = (doppler_freq(f0, c, vs, 0.0), doppler_freq(f0, c, -vs, 0.0));
    let supersonic = vs >= c;
    let mut data = json!({});
    let mut created: Vec<String> = vec![];
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let xw = w.x[1] - w.x[0];
        let ys = a.y.unwrap_or((w.y[0] + w.y[1]) / 2.0);
        if !(w.y[0]..=w.y[1]).contains(&ys) {
            return Err(ToolError(format!("y = {} m is outside the world (y {}..{} m)", n(ys), n(w.y[0]), n(w.y[1]))));
        }
        let xs0 = w.x[0] + 0.3 * xw;
        let (x_back, x_front) = (w.x[0] + 0.06 * xw, w.x[0] + 0.94 * xw);
        // physical time the picture covers: the source crosses `size` of the world (or, at rest, a wave crosses half of it)
        let t_phys = if vs > 1e-9 { size * xw / vs } else { 0.5 * xw / c };
        let slow = t_phys / dur;
        let t_emit = 1.0 / f0;
        let nf = (f0 * t_phys + 1e-9).floor() as usize + 1;
        if nf > max_fronts {
            return Err(ToolError(format!("{nf} wavefronts would be drawn (the most is {max_fronts}; `max_wavefronts` raises it up to {MAX_FRONTS_LIMIT}): lower f0, speed the source up or shorten `size`/the world so fewer periods fit")));
        }
        let look = is_25d(&w, &a.style)?;
        let start = default_start(d, a.start);
        let t0 = start + 0.8;
        let t_end = t0 + dur;
        let tr = format!("{id}_t");
        for nm in ["source", "obs_front", "obs_back", "read_front", "read_back", "info"] {
            fresh_check(d, &format!("{id}_{nm}"))?;
        }
        ensure_tracker(d, &tr, 0.0)?;
        for (k, v) in [("f0", f0), ("c", c), ("vs", vs)] {
            ensure_tracker(d, &format!("{id}_{k}"), v)?;
        }
        let mut cr: Vec<String> = vec![];
        if look {
            put_plate(d, &format!("{id}_plate"), &wid, &w, start, &mut cr)?;
        }
        // ---- the source, the observers and their labels (all there at t = 0)
        // The wavefronts fill the whole (clipped) world box, so every piece of tool text sits in a strip just outside it:
        // source label above, observer labels / readouts / notes below (offsets in pixels, converted to metres).
        let (y_top, y_bot) = (w.y[1], w.y[0]);
        let (lx, rx) = (w.x[0] + 0.015 * xw, w.x[1] - 0.015 * xw);
        let sx = format!("{}+{}*{tr}", q(xs0), q(vs));
        add(d, &mut cr, json!({"id": format!("{id}_source"), "label": "moving source", "type": "point", "on": wid, "x": sx, "y": n(ys), "radius": 11, "color": C_BODY}), start, 0.8, true)?;
        if look {
            lit_point(d, &format!("{id}_source"), C_BODY);
        }
        add(d, &mut cr, text_obj(&format!("{id}_source_lbl"), &wid, "source", [sx.clone(), n(y_top + 24.0 / w.sy)], 22.0, C_BODY, "center"), start, 0.8, false)?;
        for (nm, x, label, align, ax) in [("obs_back", x_back, "observer behind", "left", w.x[0] + 0.015 * xw), ("obs_front", x_front, "observer ahead", "right", w.x[1] - 0.015 * xw)] {
            add(d, &mut cr, json!({"id": format!("{id}_{nm}"), "label": "stationary observer", "type": "point", "on": wid, "x": n(x), "y": n(ys), "radius": 9, "color": C_ACC}), start, 0.8, true)?;
            if look {
                lit_point(d, &format!("{id}_{nm}"), C_ACC);
            }
            add(d, &mut cr, text_obj(&format!("{id}_{nm}_lbl"), &wid, label, p2(ax, y_bot - 52.0 / w.sy), 22.0, C_ACC, align), start, 0.8, false)?;
        }
        add(d, &mut cr, text_obj(&format!("{id}_info"), &wid, &format!("f0 = {} Hz, c = {} m/s, vs = {} m/s", n(f0), n(c), n(vs)), p2(lx, y_bot - 112.0 / w.sy), 22.0, C_TEXT, "left"), start, 0.8, false)?;
        let slow_txt = format!("slow motion: 1 s shown = {{{}:.3f}} s real", n(slow));
        add(d, &mut cr, text_obj(&format!("{id}_slow"), &wid, &slow_txt, p2(rx, y_bot - 112.0 / w.sy), 20.0, C_MUTED, "right"), start, 0.8, false)?;
        // ---- the observers' readouts: they come up when the first wavefront reaches each observer
        let arrive = |dist: f64| t0 + (dist / c / slow).min(0.8 * dur);
        let trk = |k: &str| format!("{id}_{k}");
        let (f0t, ct, vst) = (trk("f0"), trk("c"), trk("vs"));
        let front_txt = if supersonic { "no steady tone: the shock front passes".to_string() } else { format!("f' = {{{f0t}*{ct}/({ct}-{vst}):.1f}} Hz") };
        let back_txt = format!("f' = {{{f0t}*{ct}/({ct}+{vst}):.1f}} Hz");
        for (nm, txt, x, align, ax, t) in [("read_back", back_txt, x_back, "left", w.x[0] + 0.015 * xw, arrive(xs0 - x_back)), ("read_front", front_txt, x_front, "right", w.x[1] - 0.015 * xw, arrive(x_front - xs0))] {
            let _ = x;
            crate::tools::text::check_template(d, &txt).map_err(|e| ToolError(format!("internal readout template: {}", e.0)))?;
            add(d, &mut cr, text_obj(&format!("{id}_{nm}"), &wid, &txt, p2(ax, y_bot - 82.0 / w.sy), 24.0, C_ACC, align), t, 0.5, false)?;
        }
        // ---- wavefronts: wavefront k leaves the source's position at physical time k / f0
        let mut fronts = vec![];
        for k in 0..nf {
            let te = k as f64 * t_emit;
            let xk = xs0 + vs * te;
            let rad = format!("{}*({tr}-{})", q(c), q(te));
            let fid = format!("{id}_w{k}");
            add(d, &mut cr, json!({"id": fid, "label": "wavefront", "type": "parametric", "on": wid, "x": format!("{}+{rad}*cos(s)", q(xk)), "y": format!("{}+{rad}*sin(s)", q(ys)),
                "s_range": [0.0, 2.0 * PI], "color": C_VEL, "width": 2}), t0 + te / slow, 0.1, true)?;
            fronts.push(json!({"k": k, "te": r6(te), "centre": [r6(xk), r6(ys)], "reveal_at": r3(t0 + te / slow)}));
        }
        // ---- shock cone and the Mach caption
        let mach = vs / c;
        if supersonic {
            if a.cone.unwrap_or(true) {
                let mu = (c / vs).min(1.0).asin();
                let mut len = (w.y[1] - ys).min(ys - w.y[0]) / mu.sin().max(1e-9);
                if mu.cos() > 1e-9 {
                    len = len.min((xs0 - w.x[0]) / mu.cos());
                }
                len *= 0.95;
                for (nm, sg) in [("cone_up", 1.0), ("cone_down", -1.0)] {
                    let mut o = seg_obj(&format!("{id}_{nm}"), &wid, [sx.clone(), n(ys)], [format!("({sx})-{}", q(len * mu.cos())), format!("{}+{}", q(ys), q(sg * len * mu.sin()))], C_FORCE, 3.0, false);
                    o["label"] = json!("shock cone");
                    add(d, &mut cr, o, t0, 0.5, true)?;
                }
            }
            let cap = format!("Mach {{{}:.2f}}: the source outruns its waves", n(mach));
            add(d, &mut cr, text_obj(&format!("{id}_mach"), &wid, &cap, p2(w.x[0] + 0.5 * xw, y_top + 54.0 / w.sy), 24.0, C_FORCE, "center"), t0, 0.5, false)?;
        }
        // ---- the motion: the physical clock runs over the scene's duration
        tween(d, &tr, 0.0, t_phys, t0, dur)?;
        created = cr;
        data = json!({"f0": f0, "c": c, "vs": vs, "mach": r6(mach), "supersonic": supersonic,
            "f_front": if f_front.is_finite() { json!(r6(f_front)) } else { Value::Null }, "f_behind": r6(f_back),
            "T_emit": t_emit, "wavelength": r6(c / f0), "centre_spacing": r6(vs / f0), "slow": r6(slow), "physical_time": r6(t_phys),
            "source_start": [r6(xs0), r6(ys)], "observers": {"front": [r6(x_front), r6(ys)], "behind": [r6(x_back), r6(ys)]}, "wavefronts": fronts, "t_tracker": tr, "units": "m, s, Hz",
            "start": start, "motion_starts": r3(t0), "motion_end": r3(t_end), "end": r3(t_end)});
        if a.fade_out.unwrap_or(false) {
            let fo = fade_created(d, &created, &wid, t_end);
            data["fade_out_at"] = json!(fo);
            data["chain_start"] = json!(r3(fo + 0.15));
        }
        Ok(())
    })?;
    let summary = if supersonic {
        format!("doppler `{id}`: Mach {} (vs = {} m/s >= c = {} m/s), shock cone, behind f' = {} Hz", n(r4(vs / c)), n(vs), n(c), n(r4(f_back)))
    } else {
        format!("doppler `{id}`: f' = {} Hz ahead, {} Hz behind (f0 = {} Hz, vs = {} m/s, c = {} m/s)", n(r4(f_front)), n(r4(f_back)), n(f0), n(vs), n(c))
    };
    Ok(Outcome::new(summary).created(created).data(data))
}
