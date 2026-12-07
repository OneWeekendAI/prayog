//! Physics toolset: `phys_fourier`. Fourier synthesis of a square, sawtooth or triangle wave from N harmonics. The sum
//! is one graph whose terms fade in with a tracker `k` (term n has weight clamp(k - (n-1), 0, 1)), so the partial sums
//! build up and converge while the animation plays; the first few harmonics are drawn on their own below the sum.
//! The maths (coefficients, partial sums, exact waves) lives in `crate::physics::fourier`.
use super::build::n;
use super::physics::*;
use super::physics_look::{is_25d, put_curve_fx, put_plate};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::fourier::*;
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};
use std::f64::consts::PI;

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_fourier", "physics", 2, "Fourier synthesis: a `wave` (`square` default, `sawtooth` or `triangle`) of `amplitude` A (default 1) built from sine harmonics 1..N (`n`, default 5, max 50). The top panel draws the partial sum, which grows one harmonic after another while the animation plays and converges on the exact wave (dashed grey; the Gibbs overshoot shows at the square wave's jumps); the bottom panel draws the first few non-zero harmonics b_n sin(n x) on their own. Readouts: the live harmonic count `N = ...`, the amplitude A and the formula for b_n (square 4A/(n pi) for odd n; sawtooth 2A(-1)^(n+1)/(n pi); triangle 8A(-1)^((n-1)/2)/(n^2 pi^2) for odd n). Options: `periods` (1 to 4, default 2, periods drawn across the world), `duration` (seconds the build-up lasts, default 6), `fade_out`, `start`, `id`, `world`. Returns wave, n, amplitude, coefficients[{n, b}] up to N, the partial sum and the exact value at a quarter period, the tracker name and the graph expressions.", FourierArgs, r#"{"id":"fs","wave":"square","n":9,"amplitude":1}"#, phys_fourier)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FourierArgs {
    /// Id prefix (default `fs`); the sum is `<id>_sum`, the exact wave `<id>_exact`, harmonics `<id>_h<n>`.
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `square` (default), `sawtooth` or `triangle`.
    pub wave: Option<String>,
    /// Highest harmonic N included in the final sum (default 5, 1 to 50).
    pub n: Option<usize>,
    /// Amplitude A of the wave (default 1).
    pub amplitude: Option<f64>,
    /// Periods drawn across the world (default 2, 1 to 4).
    pub periods: Option<usize>,
    /// Seconds the build-up from N = 1 to N lasts (default 6).
    pub duration: Option<f64>,
    /// Fade every object this tool created out over 0.45 s, ending when the build-up ends (default false). The world is kept.
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline).
    pub start: Option<f64>,
    /// `2.5d` (default, inherits the world's `style`): a raised dark panel behind both plots, glowing curves with a soft drop shadow. `flat` is the plain curves.
    pub style: Option<String>,
}

const COMP_COLOURS: [&str; 6] = [C_FORCE, C_ACC, C_BODY, C_NET, "#4dd0e1", "#f06292"];

fn f9(v: f64) -> String {
    let s = format!("{v:.9}");
    let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    if s == "-0" || s.is_empty() {
        "0".into()
    } else if v < 0.0 {
        format!("({s})")
    } else {
        s
    }
}

fn role(mut v: Value, r: &str) -> Value {
    v["role"] = json!(r);
    v
}

fn formula(w: Wave) -> &'static str {
    match w {
        Wave::Square => "b_n = 4A/(n pi), n odd",
        Wave::Sawtooth => "b_n = 2A(-1)^(n+1)/(n pi)",
        Wave::Triangle => "b_n = 8A(-1)^((n-1)/2)/(n^2 pi^2), n odd",
    }
}

fn phys_fourier(s: &mut Session, a: FourierArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "fs".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let wname = a.wave.clone().unwrap_or_else(|| "square".into());
    let wave = Wave::parse(&wname).ok_or_else(|| ToolError(format!("unknown wave `{wname}` (square, sawtooth or triangle)")))?;
    let nn = a.n.unwrap_or(5);
    if !(1..=50).contains(&nn) {
        return Err(ToolError("n must be between 1 and 50 harmonics".into()));
    }
    let amp = a.amplitude.unwrap_or(1.0);
    check_pos(amp, "amplitude")?;
    let periods = a.periods.unwrap_or(2);
    if !(1..=4).contains(&periods) {
        return Err(ToolError("periods must be between 1 and 4".into()));
    }
    let dur = a.duration.unwrap_or(6.0);
    check_pos(dur, "duration")?;
    let kt = format!("{id}_k");
    let mut data = json!({});
    let mut created: Vec<String> = vec![];
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        if d.scene.get("trackers").and_then(Value::as_object).is_some_and(|m| m.contains_key(&kt)) {
            return Err(ToolError(format!("tracker `{kt}` already exists (use another id)")));
        }
        let look = is_25d(&w, &a.style)?;
        let start = default_start(d, a.start);
        if look {
            put_plate(d, &format!("{id}_plate"), &wid, &w, start, &mut created)?;
        }
        let (xw, yh) = (w.x[1] - w.x[0], w.y[1] - w.y[0]);
        let (px0, px1) = (w.x[0] + 0.05 * xw, w.x[1] - 0.05 * xw);
        let period = (px1 - px0) / periods as f64;
        let xc = (px0 + px1) / 2.0;
        let om = 2.0 * PI / period;
        // top panel: the sum; bottom panel: the harmonics on their own
        let (yc1, yc2) = (w.y[0] + 0.58 * yh, w.y[0] + 0.16 * yh);
        let sc = 0.15 * yh / amp;
        let sc2 = 0.6 * sc;
        let th = |k: f64| format!("{}*(x-({}))", f9(k * om), n(xc));
        ensure_tracker(d, &kt, 1.0)?;
        let kk = kt.as_str();
        let terms: Vec<String> = (1..=nn)
            .filter(|i| coefficient(wave, *i, amp) != 0.0)
            .map(|i| format!("{}*clamp({kk}-{},0,1)*sin({})", f9(coefficient(wave, i, amp) * sc), i - 1, th(i as f64)))
            .collect();
        let sum_expr = format!("{}+{}", n(yc1), terms.join("+"));
        let thx = format!("{}*(x-({}))", f9(om), n(xc));
        let exact_expr = match wave {
            Wave::Square => format!("{}+{}*sign(sin({thx}))", n(yc1), f9(sc * amp)),
            Wave::Sawtooth => format!("{}+{}*(mod({thx}+pi,2*pi)/pi-1)", n(yc1), f9(sc * amp)),
            Wave::Triangle => format!("{}+{}*asin(sin({thx}))", n(yc1), f9(sc * amp * 2.0 / PI)),
        };
        let mut add = |d: &mut Doc, v: Value, at: f64, fade: bool| -> Result<()> {
            let oid = v["id"].as_str().unwrap_or_default().to_string();
            fresh_check(d, &oid)?;
            if look && v["type"] == "graph" && v.get("dash").is_none() {
                put_curve_fx(d, &v, &w, 6.0, at, &mut created)?;
            }
            put(d, v);
            reveal(d, &oid, at, 0.8, fade);
            created.push(oid);
            Ok(())
        };
        let (ax0, ax1) = (px0, px1);
        for (nm, yc) in [("base1", yc1), ("base2", yc2)] {
            add(d, seg_obj(&format!("{id}_{nm}"), &wid, [n(ax0), n(yc)], [n(ax1), n(yc)], C_MUTED, 1.5, false), start, false)?;
        }
        add(d, json!({"id": format!("{id}_exact"), "label": format!("exact {wname} wave"), "type": "graph", "on": wid, "expr": exact_expr, "x_range": [n(px0), n(px1)], "color": C_MUTED, "width": 2, "dash": [6, 5]}), start, true)?;
        add(d, json!({"id": format!("{id}_sum"), "label": "partial sum", "type": "graph", "on": wid, "expr": sum_expr, "x_range": [n(px0), n(px1)], "color": C_VEL, "width": 4}), start, true)?;
        let shown: Vec<usize> = harmonics(wave, nn).into_iter().take(COMP_COLOURS.len()).collect();
        for (j, h) in shown.iter().enumerate() {
            let ex = format!("{}+{}*clamp({kk}-{},0,1)*sin({})", n(yc2), f9(coefficient(wave, *h, amp) * sc2), h - 1, th(*h as f64));
            add(d, json!({"id": format!("{id}_h{h}"), "label": format!("harmonic {h}"), "type": "graph", "on": wid, "expr": ex, "x_range": [n(px0), n(px1)], "color": COMP_COLOURS[j], "width": 2.5}), start, true)?;
        }
        // text: title and live N on the first line, amplitude and formula on the second, panel labels
        let py = |p: f64| p / w.sy;
        let top = w.y[1] - py(26.0);
        let lx = w.x[0] + 10.0 / w.sx;
        let rx = w.x[1] - 10.0 / w.sx;
        let title = format!("Fourier synthesis: {wname} wave");
        add(d, role(text_obj(&format!("{id}_title"), &wid, &title, [n(lx), n(top)], 26.0, C_TEXT, "left"), "title"), start, false)?;
        let nt = format!("N = {{(floor({kk}+0.0001)):.0f}} harmonics");
        crate::tools::text::check_template(d, &nt).map_err(|e| ToolError(e.0))?;
        add(d, text_obj(&format!("{id}_readout"), &wid, &nt, [n(rx), n(top)], 26.0, C_VEL, "right"), start, false)?;
        add(d, role(text_obj(&format!("{id}_amp"), &wid, &format!("amplitude A = {}   {}", n(amp), formula(wave)), [n(lx), n(top - py(34.0))], 20.0, C_MUTED, "left"), "caption"), start, false)?;
        add(d, text_obj(&format!("{id}_lbl_sum"), &wid, "partial sum (dashed: exact wave)", [n(lx), n(yc1 + 0.24 * yh)], 20.0, C_VEL, "left"), start, false)?;
        add(d, text_obj(&format!("{id}_lbl_h"), &wid, "harmonics b_n sin(n x)", [n(lx), n(yc2 + 0.17 * yh)], 20.0, C_MUTED, "left"), start, false)?;
        // the build-up: k from 1 to N after a short hold
        let (hold, t_end) = (0.8f64.min(0.2 * dur), start + dur);
        if nn > 1 {
            tween(d, &kt, 1.0, nn as f64, start + hold, dur - hold)?;
        }
        let coeffs: Vec<Value> = (1..=nn).map(|i| json!({"n": i, "b": r6(coefficient(wave, i, amp))})).collect();
        let (q_sum, q_ex) = (partial_sum(wave, nn, amp, PI / 2.0), exact(wave, amp, PI / 2.0));
        data = json!({"id": id, "wave": wname, "n": nn, "amplitude": amp, "periods": periods, "period": r6(period),
            "coefficients": coeffs, "harmonics_shown": shown, "partial_sum_quarter": r6(q_sum), "exact_quarter": r6(q_ex),
            "tracker": kt, "centre_x": r6(xc), "y_centre": r6(yc1), "y_scale": r6(sc), "sum_expr": sum_expr, "exact_expr": exact_expr,
            "start": r3(start), "end": r3(t_end)});
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, t_end);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    let summary = format!("fourier `{id}`: {wname} wave, harmonics 1 to {nn}, A = {}", n(amp));
    Ok(Outcome::new(summary).created(created).data(data))
}
