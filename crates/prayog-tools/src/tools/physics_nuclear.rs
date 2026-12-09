//! Physics toolset: `phys_nuclear`. Radioactive decay: the exponential curve with half-life ticks (`decay`), a two-step chain
//! parent -> daughter -> stable with the Bateman curves (`chain`) and a grid of nuclei that decay at random, with the surviving
//! fraction against the expected `e^(-lambda t)` (`grid`). The maths lives in `crate::physics::nuclear`. Two cards: the picture
//! (no world axes) and the readouts.
use super::build::n;
use super::physics::*;
use super::physics_gauss::{fin, trim, Card, Ctx};
use super::physics_look::{CARD_TITLE_DROP, auto_look, hide_world_scale, is_25d, put_plate_rect};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::nuclear as nu;
use crate::registry::ToolDef;
use crate::session::Session;
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

const C_PAR: &str = "#ffd166";
const C_DAU: &str = "#4fc3f7";
const C_RES: &str = "#ba68c8";
const C_AX: &str = "#9fb0c8";
const C_LVL: &str = "#90a4ae";
const C_DEAD: &str = "#ef5350";

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_nuclear", "physics", 2, "Radioactive decay. `mode`: `decay` (default: N(t) = N0 e^(-lambda t) drawn with ticks at every half-life (N0, N0/2, N0/4, N0/8 on the N axis, dashed guides), the decay constant given as `half_life` (default 10; lambda = ln 2 / T) or `lambda` (not both), `n0` (default 1000) and an optional marked time `t` (default 1.5 half-lives); readouts T = ln 2 / lambda, lambda, N0, N(T) = N0/2, N(t) and the activity A = lambda N), `chain` (parent -> daughter -> stable, N1 = N0 e^(-l1 t) and the Bateman daughter N2 = N0 l1 / (l2 - l1) (e^(-l1 t) - e^(-l2 t)); parent `half_life` (default 10) or `lambda`, daughter `half_life2` (default 4) or `lambda2`; the daughter peaks at t = ln(l1 / l2) / (l1 - l2), marked on the curves, where the two activities are equal: l2 N2 = l1 N1) or `grid` (`n0` nuclei, default 100, 4 to 400, in a grid; each decays at a random time drawn from the exponential law with a fixed `seed` (default 7, so the picture never changes); at time `t` (default one half-life) the survivors are lit and the decayed ones are hollow; the surviving fraction is shown against the expected e^(-lambda t), and they agree only roughly for a small sample). `unit` is the time unit label (default s). Static picture (hold `hold` seconds) with no world axes; 2.5D card look by default, `style: \"flat\"` opts out. Refuses a non-positive half-life, lambda, n0 or time, both `half_life` and `lambda`, a non-whole n0 or a grid size outside 4 to 400, and an unknown mode. Returns lambda, half_life, n0 and the numbers of the mode (n_t, n_half, activity_0, activity_t; or lambda1, lambda2, peak_t, n2_peak, activity_peak; or alive, observed_fraction, expected_fraction).", NuclearArgs, r#"{"id":"nu","mode":"decay","half_life":10,"n0":1000}"#, phys_nuclear)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NuclearArgs {
    /// Id prefix (default `nu`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `decay` (default), `chain` or `grid`.
    pub mode: Option<String>,
    /// Half-life T = ln 2 / lambda (the parent's in `chain`), default 10. Not together with `lambda`.
    pub half_life: Option<f64>,
    /// Decay constant lambda (1 per time unit) instead of `half_life`.
    pub lambda: Option<f64>,
    /// `chain`: the daughter's half-life (default 4). Not together with `lambda2`.
    pub half_life2: Option<f64>,
    /// `chain`: the daughter's decay constant instead of `half_life2`.
    pub lambda2: Option<f64>,
    /// Starting number of nuclei: default 1000 (`decay`, `chain`) or 100 (`grid`, a whole number from 4 to 400).
    pub n0: Option<f64>,
    /// `decay` and `grid`: the time to mark / to look at (default 1.5 half-lives for `decay`, one half-life for `grid`).
    pub t: Option<f64>,
    /// `grid`: seed of the random decay times (default 7).
    pub seed: Option<f64>,
    /// Time unit label (default `s`).
    pub unit: Option<String>,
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

fn sig(x: f64, k: i32) -> String {
    if x == 0.0 {
        return "0".into();
    }
    let dec = ((k - 1) as f64 - x.abs().log10().floor()).clamp(0.0, 6.0) as usize;
    let s = format!("{x:.dec$}");
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
}
fn sig3(x: f64) -> String {
    sig(x, 3)
}
fn tick_label(d: &mut crate::session::Doc, id: &str) {
    if let Some(o) = d.objects_mut().iter_mut().find(|o| o["id"] == id) {
        o["label"] = json!("tick label");
    }
}
type P = (f64, f64);
#[allow(clippy::too_many_arguments)]
fn seg(c: &mut Ctx, d: &mut crate::session::Doc, pc: &Card, name: &str, pts: &[P], color: &str, w: f64, dash: bool, t: f64) -> Result<()> {
    c.line(d, name, "line", pts.iter().map(|p| pc.pt(p.0, p.1)).collect(), color, w, dash, None, t)?;
    Ok(())
}
#[allow(clippy::too_many_arguments)]
fn disc(c: &mut Ctx, d: &mut crate::session::Doc, pc: &Card, name: &str, at: P, r: f64, color: &str, fill: bool, t: f64) -> Result<()> {
    let pts: Vec<[String; 2]> = (0..16).map(|i| { let a = i as f64 * std::f64::consts::TAU / 16.0; pc.pt(at.0 + r * a.cos(), at.1 + r * a.sin()) }).collect();
    let v = if fill {
        json!({"id": format!("{}_{name}", c.id), "label": "marker", "type": "polygon", "on": c.wid, "closed": true, "color": color, "width": 1.5, "fill": color, "fill_opacity": 0.95, "points": pts})
    } else {
        json!({"id": format!("{}_{name}", c.id), "label": "marker", "type": "polygon", "on": c.wid, "closed": true, "color": color, "width": 1.5, "fill": "#0b1224", "fill_opacity": 0.9, "points": pts})
    };
    c.add(d, v, false, t)?;
    Ok(())
}
/// A rate constant from `half_life` or `lambda` (not both); `what` names the pair for messages.
fn rate(half: Option<f64>, lam: Option<f64>, default_half: f64, hn: &str, ln: &str) -> Result<f64> {
    match (half, lam) {
        (Some(_), Some(_)) => Err(ToolError(format!("give `{hn}` or `{ln}`, not both"))),
        (None, Some(l)) => {
            fin(l, ln)?;
            if l <= 0.0 {
                return Err(ToolError(format!("{ln} must be positive, got {}", trim(l))));
            }
            Ok(l)
        }
        (h, None) => {
            let h = fin(h.unwrap_or(default_half), hn)?;
            if h <= 0.0 {
                return Err(ToolError(format!("{hn} must be positive, got {}", trim(h))));
            }
            Ok(nu::lambda_of_half_life(h))
        }
    }
}
fn positive(v: f64, what: &str) -> Result<f64> {
    fin(v, what)?;
    if v <= 0.0 {
        return Err(ToolError(format!("{what} must be positive, got {}", trim(v))));
    }
    Ok(v)
}

fn phys_nuclear(s: &mut Session, a: NuclearArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "nu".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let hold = fin(a.hold.unwrap_or(3.0), "hold")?;
    if hold <= 0.0 {
        return Err(ToolError("hold must be positive".into()));
    }
    let mode = a.mode.clone().unwrap_or_else(|| "decay".into()).to_lowercase();
    if !["decay", "chain", "grid"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (`decay`, `chain` or `grid`)")));
    }
    let unit = a.unit.clone().unwrap_or_else(|| "s".into());
    if unit.is_empty() || unit.chars().count() > 8 {
        return Err(ToolError("unit must be 1 to 8 characters".into()));
    }
    let l1 = rate(a.half_life, a.lambda, 10.0, "half_life", "lambda")?;
    let l2 = if mode == "chain" { rate(a.half_life2, a.lambda2, 4.0, "half_life2", "lambda2")? } else { l1 };
    if mode != "chain" && (a.half_life2.is_some() || a.lambda2.is_some()) {
        return Err(ToolError("`half_life2` and `lambda2` are for mode `chain`".into()));
    }
    let t1 = nu::half_life(l1);
    let eq = |t: &str, c: &str| (t.to_string(), c.to_string());
    let mut lines: Vec<(String, String)> = vec![];
    let mut data = json!({"mode": mode, "unit": unit});
    // mode state
    let n0: f64;
    let mut tm = 0.0;
    let mut alive = 0usize;
    let mut seed = 7u64;
    let mut peak = 0.0;
    match mode.as_str() {
        "decay" => {
            n0 = positive(a.n0.unwrap_or(1000.0), "n0")?;
            tm = positive(a.t.unwrap_or(1.5 * t1), "t")?;
            if tm > 4.4 * t1 {
                return Err(ToolError(format!("t = {} {unit} is past the drawn range (4.4 half-lives = {} {unit})", trim(tm), sig3(4.4 * t1))));
            }
            let (n_t, n_h) = (nu::n_at(n0, l1, tm), nu::n_at(n0, l1, t1));
            data["lambda"] = json!(l1);
            data["half_life"] = json!(t1);
            data["n0"] = json!(n0);
            data["t"] = json!(tm);
            data["n_t"] = json!(n_t);
            data["n_half"] = json!(n_h);
            data["activity_0"] = json!(nu::activity(l1, n0));
            data["activity_t"] = json!(nu::activity(l1, n_t));
            data["n_at_half_lives"] = json!((0..=4).map(|k| nu::n_at(n0, l1, k as f64 * t1)).collect::<Vec<_>>());
            lines.push(eq("N = N0 e^(-lambda t)", C_PAR));
            lines.push(eq("T = ln2 / lambda", C_PAR));
            lines.push(eq(&format!("lambda = {} {unit}^-1", sig3(l1)), C_TEXT));
            lines.push(eq(&format!("T = {} {unit}", sig3(t1)), C_RES));
            lines.push(eq(&format!("N0 = {} nuclei", sig3(n0)), C_TEXT));
            lines.push(eq(&format!("N(T) = N0/2 = {} nuclei", sig3(n_h)), C_RES));
            lines.push(eq(&format!("t = {} {unit}", sig3(tm)), C_TEXT));
            lines.push(eq(&format!("N(t) = {} nuclei", sig3(n_t)), C_DAU));
            lines.push(eq(&format!("A = lambda N = {} {unit}^-1", sig3(nu::activity(l1, n_t))), C_DAU));
        }
        "chain" => {
            n0 = positive(a.n0.unwrap_or(1000.0), "n0")?;
            if a.t.is_some() || a.seed.is_some() {
                return Err(ToolError("`t` and `seed` are not used by mode `chain`".into()));
            }
            peak = nu::peak_time(l1, l2);
            let n2p = nu::bateman_n2(n0, l1, l2, peak);
            let n1p = nu::n_at(n0, l1, peak);
            data["lambda1"] = json!(l1);
            data["lambda2"] = json!(l2);
            data["half_life1"] = json!(t1);
            data["half_life2"] = json!(nu::half_life(l2));
            data["n0"] = json!(n0);
            data["peak_t"] = json!(peak);
            data["n2_peak"] = json!(n2p);
            data["n1_at_peak"] = json!(n1p);
            data["activity_1_peak"] = json!(nu::activity(l1, n1p));
            data["activity_2_peak"] = json!(nu::activity(l2, n2p));
            lines.push(eq("N1 = N0 e^(-lam1 t)", C_PAR));
            lines.push(eq("N2 = N0 lam1/(lam2-lam1)", C_DAU));
            lines.push(eq("   (e^(-lam1 t) - e^(-lam2 t))", C_DAU));
            lines.push(eq(&format!("T1 = {} {unit}, T2 = {} {unit}", sig3(t1), sig3(nu::half_life(l2))), C_TEXT));
            lines.push(eq("peak: t = ln(lam1/lam2)/(lam1-lam2)", C_RES));
            lines.push(eq(&format!("t_peak = {} {unit}", sig3(peak)), C_RES));
            lines.push(eq(&format!("N2 max = {} nuclei", sig3(n2p)), C_DAU));
            lines.push(eq(&format!("A1 = A2 = {} {unit}^-1", sig3(nu::activity(l1, n1p))), C_MUTED));
            lines.push(eq("(at the peak lam2 N2 = lam1 N1)", C_MUTED));
        }
        _ => {
            if a.half_life2.is_some() {
                return Err(ToolError("`half_life2` is for mode `chain`".into()));
            }
            n0 = positive(a.n0.unwrap_or(100.0), "n0")?;
            if n0.fract() != 0.0 || !(4.0..=400.0).contains(&n0) {
                return Err(ToolError(format!("n0 must be a whole number of nuclei from 4 to 400 for `grid`, got {}", trim(n0))));
            }
            tm = positive(a.t.unwrap_or(t1), "t")?;
            let sd = fin(a.seed.unwrap_or(7.0), "seed")?;
            if sd.fract() != 0.0 || sd < 0.0 || sd > 1e9 {
                return Err(ToolError("seed must be a whole number from 0 to 1e9".into()));
            }
            seed = sd as u64;
            let cnt = n0 as usize;
            alive = nu::survivors(seed, cnt, l1, tm);
            let (obs, exp) = (alive as f64 / n0, (-l1 * tm).exp());
            data["lambda"] = json!(l1);
            data["half_life"] = json!(t1);
            data["n0"] = json!(n0);
            data["t"] = json!(tm);
            data["seed"] = json!(seed);
            data["alive"] = json!(alive);
            data["decayed"] = json!(cnt - alive);
            data["observed_fraction"] = json!(obs);
            data["expected_fraction"] = json!(exp);
            lines.push(eq("each nucleus decays at", C_TEXT));
            lines.push(eq("a random time, rate lambda", C_TEXT));
            lines.push(eq(&format!("lambda = {} {unit}^-1", sig3(l1)), C_TEXT));
            lines.push(eq(&format!("N0 = {cnt},  t = {} {unit}", sig3(tm)), C_TEXT));
            lines.push(eq(&format!("alive = {alive} of {cnt}"), C_DAU));
            lines.push(eq(&format!("observed = {}", sig3(obs)), C_DAU));
            lines.push(eq("expected = e^(-lambda t)", C_PAR));
            lines.push(eq(&format!("expected = {}", sig3(exp)), C_PAR));
            lines.push(eq(&format!("seed = {seed} (fixed)"), C_MUTED));
        }
    }

    let mut created: Vec<String> = vec![];
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let look = is_25d(&w, &a.style)?;
        let (xw, yh) = (w.x[1] - w.x[0], w.y[1] - w.y[0]);
        let start = default_start(d, a.start);
        let t_end = start + 0.8 + hold;
        let area_r = [w.x[0] + 0.04 * xw, w.y[0] + 0.05 * yh, w.x[1] - 0.04 * xw, w.y[1] - 0.05 * yh];
        let rc = match (a.rect, a.size) {
            (Some(_), Some(_)) => return Err(ToolError("give `rect` or `size`, not both".into())),
            (Some(r), None) => r,
            (None, Some(sz)) => {
                check_pos(sz[0], "size width")?;
                check_pos(sz[1], "size height")?;
                let (mx, my) = ((area_r[0] + area_r[2]) / 2.0, (area_r[1] + area_r[3]) / 2.0);
                [mx - sz[0] / 2.0, my - sz[1] / 2.0, mx + sz[0] / 2.0, my + sz[1] / 2.0]
            }
            (None, None) => area_r,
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
        let (vx0, vy0, vx1, vy1) = (18.0, 18.0, pc.w() - 18.0, pc.h() - 64.0);
        let title = match mode.as_str() {
            "decay" => "Radioactive decay and half-life",
            "chain" => "Decay chain: parent and daughter",
            _ => "A grid of nuclei decaying at random",
        };
        c.text(d, "title", title, pc.pt(16.0, pc.h() - CARD_TITLE_DROP), C_TEXT, "left", start)?;
        let vb = vec![pc.pt(vx0, vy0), pc.pt(vx1, vy0), pc.pt(vx1, vy1), pc.pt(vx0, vy1)];
        c.add(d, json!({"id": format!("{id}_view"), "label": "picture area", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 1.5, "fill": "#0b1224", "fill_opacity": 0.9, "points": vb}), false, start)?;
        let mut spheres: Vec<String> = vec![];

        match mode.as_str() {
            "decay" | "chain" => {
                let chain = mode == "chain";
                let (gx0, gx1) = (vx0 + 92.0, vx1 - 34.0);
                let (gy0, gy1) = (vy0 + 76.0, vy1 - 34.0);
                let tmax = if chain { 4.0 * t1.max(nu::half_life(l2)) } else { 4.4 * t1 };
                let fx = |t: f64| gx0 + t / tmax * (gx1 - gx0);
                let ky = |v: f64| gy0 + v / n0 * (gy1 - gy0);
                seg(&mut c, d, &pc, "ax_x", &[(gx0, gy0), (gx1, gy0)], C_AX, 2.5, false, start)?;
                seg(&mut c, d, &pc, "ax_y", &[(gx0, gy0), (gx0, gy1 + 10.0)], C_AX, 2.5, false, start)?;
                // time ticks: every half-life (decay) or a round step (chain)
                let step = if chain {
                    let raw = tmax / 5.0;
                    let e = 10f64.powf(raw.log10().floor());
                    [1.0, 2.0, 5.0, 10.0].iter().map(|m| m * e).find(|s| *s >= raw).unwrap_or(raw)
                } else {
                    t1
                };
                let mut k = 0;
                while (k as f64) * step <= tmax + 1e-9 {
                    let tv = k as f64 * step;
                    seg(&mut c, d, &pc, &format!("tx{k}"), &[(fx(tv), gy0), (fx(tv), gy0 - 6.0)], C_AX, 2.0, false, start)?;
                    let lab = if chain { trim(sig(tv, 3).parse::<f64>().unwrap_or(tv)) } else { match k { 0 => "0".to_string(), 1 => "T".to_string(), _ => format!("{k}T") } };
                    c.text(d, &format!("tx{k}_l"), &lab, pc.pt(fx(tv), gy0 - 28.0), C_MUTED, "center", start)?;
                    tick_label(d, &format!("{id}_tx{k}_l"));
                    k += 1;
                }
                let tt = if chain { format!("time t ({unit})") } else { "time t (T = half-life)".to_string() };
                c.text(d, "ax_x_t", &tt, pc.pt(gx1, gy0 - 58.0), C_MUTED, "right", start)?;
                tick_label(d, &format!("{id}_ax_x_t"));
                c.text(d, "ax_y_t", "N (nuclei)", pc.pt(gx0 + 10.0, gy1 + 17.0), C_MUTED, "left", start)?;
                tick_label(d, &format!("{id}_ax_y_t"));
                let curve = |f: &dyn Fn(f64) -> f64| -> Vec<P> { (0..=120).map(|i| { let t = tmax * i as f64 / 120.0; (fx(t), ky(f(t))) }).collect() };
                if chain {
                    let l2c = l2;
                    for (i, fr) in [0.0, 0.25, 0.5, 0.75, 1.0].iter().enumerate() {
                        seg(&mut c, d, &pc, &format!("ty{i}"), &[(gx0 - 5.0, ky(fr * n0)), (gx0, ky(fr * n0))], C_AX, 2.0, false, start)?;
                        c.text(d, &format!("ty{i}_l"), &sig(fr * n0, 3), pc.pt(gx0 - 10.0, ky(fr * n0) - 5.0), C_MUTED, "right", start)?;
                        tick_label(d, &format!("{id}_ty{i}_l"));
                    }
                    seg(&mut c, d, &pc, "n1", &curve(&|t| nu::n_at(n0, l1, t)), C_PAR, 4.5, false, start)?;
                    seg(&mut c, d, &pc, "n2", &curve(&|t| nu::bateman_n2(n0, l1, l2c, t)), C_DAU, 4.5, false, start)?;
                    let n2p = nu::bateman_n2(n0, l1, l2c, peak);
                    seg(&mut c, d, &pc, "peak_v", &[(fx(peak), gy0), (fx(peak), ky(n2p))], C_RES, 2.0, true, start)?;
                    seg(&mut c, d, &pc, "peak_h", &[(gx0, ky(n2p)), (fx(peak), ky(n2p))], C_RES, 2.0, true, start)?;
                    disc(&mut c, d, &pc, "peak", (fx(peak), ky(n2p)), 7.0, C_RES, true, start)?;
                    spheres.push("_peak".into());
                    c.chip(d, "peak_lbl", &pc, &format!("peak t = {} {unit}", sig3(peak)), fx(peak) + 16.0, ky(n2p) - 2.0, "left", C_RES, start)?;
                    // the two curve names form a small legend in the empty right-hand side (both curves are low there), so they never meet the peak label or each other
                    c.chip(d, "n1_lbl", &pc, "N1 parent", gx1, ky(0.80 * n0), "right", C_PAR, start)?;
                    c.chip(d, "n2_lbl", &pc, "N2 daughter", gx1, ky(0.80 * n0) - 34.0, "right", C_DAU, start)?;
                } else {
                    for k in 0..=3 {
                        let v = n0 / 2f64.powi(k);
                        seg(&mut c, d, &pc, &format!("ty{k}"), &[(gx0 - 5.0, ky(v)), (gx0, ky(v))], C_AX, 2.0, false, start)?;
                        let lab = if k == 0 { "N0".to_string() } else { format!("N0/{}", 1 << k) };
                        c.text(d, &format!("ty{k}_l"), &lab, pc.pt(gx0 - 10.0, ky(v) - 5.0), C_MUTED, "right", start)?;
                        tick_label(d, &format!("{id}_ty{k}_l"));
                    }
                    for k in 1..=3 {
                        let (x, v) = (fx(k as f64 * t1), n0 / 2f64.powi(k));
                        seg(&mut c, d, &pc, &format!("gh{k}"), &[(gx0, ky(v)), (x, ky(v))], C_LVL, 1.5, true, start)?;
                        seg(&mut c, d, &pc, &format!("gv{k}"), &[(x, gy0), (x, ky(v))], C_LVL, 1.5, true, start)?;
                    }
                    seg(&mut c, d, &pc, "curve", &curve(&|t| nu::n_at(n0, l1, t)), C_PAR, 4.5, false, start)?;
                    for k in 1..=3 {
                        disc(&mut c, d, &pc, &format!("hl{k}"), (fx(k as f64 * t1), ky(n0 / 2f64.powi(k))), 6.0, C_RES, true, start)?;
                        spheres.push(format!("_hl{k}"));
                    }
                    let (px, py) = (fx(tm), ky(nu::n_at(n0, l1, tm)));
                    seg(&mut c, d, &pc, "tv", &[(px, gy0), (px, py)], C_DAU, 2.0, true, start)?;
                    seg(&mut c, d, &pc, "th", &[(gx0, py), (px, py)], C_DAU, 2.0, true, start)?;
                    disc(&mut c, d, &pc, "tm", (px, py), 8.0, C_DAU, true, start)?;
                    spheres.push("_tm".into());
                    c.chip(d, "tm_lbl", &pc, &format!("N(t) = {}", sig3(nu::n_at(n0, l1, tm))), px + 18.0, py + 36.0, "left", C_DAU, start)?;
                    tick_label(d, &format!("{id}_tm_lbl"));
                    c.chip(d, "a_lbl", &pc, "A = lambda N", gx1, gy1 - 6.0, "right", C_TEXT, start)?;
                    c.chip(d, "t_lbl", &pc, "N halves every T", gx1, gy1 - 46.0, "right", C_RES, start)?;
                }
            }
            _ => {
                let cnt = n0 as usize;
                let (ax0, ax1) = (vx0 + 24.0, vx1 - 24.0);
                let (ay0, ay1) = (vy0 + 122.0, vy1 - 18.0);
                let (aw, ah) = (ax1 - ax0, ay1 - ay0);
                // cols so the cells are about square in the area
                let ncols = (((cnt as f64) * aw / ah).sqrt().ceil() as usize).clamp(1, cnt);
                let nrows = cnt.div_ceil(ncols);
                let cell = (aw / ncols as f64).min(ah / nrows as f64);
                let rr = (0.36 * cell).min(15.0);
                let (ox, oy) = (ax0 + (aw - cell * ncols as f64) / 2.0, ay1 - (ah - cell * nrows as f64) / 2.0);
                for i in 0..cnt {
                    let (cx, cy) = (ox + cell * ((i % ncols) as f64 + 0.5), oy - cell * ((i / ncols) as f64 + 0.5));
                    let live = nu::decay_time(seed, i, l1) > tm;
                    if live {
                        disc(&mut c, d, &pc, &format!("a{i}"), (cx, cy), rr, C_DAU, true, start)?;
                        spheres.push(format!("_a{i}"));
                    } else {
                        disc(&mut c, d, &pc, &format!("x{i}"), (cx, cy), rr * 0.8, C_DEAD, false, start)?;
                    }
                }
                // fractions as bars
                let (b0, b1) = (vx0 + 150.0, vx1 - 110.0);
                let (obs, exp) = (alive as f64 / n0, (-l1 * tm).exp());
                for (i, (lab, f, col)) in [("observed", obs, C_DAU), ("expected", exp, C_PAR)].iter().enumerate() {
                    let y = vy0 + 78.0 - 40.0 * i as f64;
                    let bar = |frac: f64| vec![pc.pt(b0, y - 9.0), pc.pt(b0 + frac * (b1 - b0), y - 9.0), pc.pt(b0 + frac * (b1 - b0), y + 9.0), pc.pt(b0, y + 9.0)];
                    c.add(d, json!({"id": format!("{id}_bar{i}_bg"), "label": "bar track", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 1.5, "fill": "#05070f", "fill_opacity": 0.9, "points": bar(1.0)}), false, start)?;
                    c.add(d, json!({"id": format!("{id}_bar{i}"), "label": "bar", "type": "polygon", "on": wid, "closed": true, "color": col, "width": 1, "fill": col, "fill_opacity": 0.85, "points": bar(*f)}), false, start)?;
                    c.chip(d, &format!("bar{i}_lbl"), &pc, lab, vx0 + 12.0, y, "left", col, start)?;
                    c.chip(d, &format!("bar{i}_val"), &pc, &sig3(*f), b1 + 14.0, y, "left", col, start)?;
                    tick_label(d, &format!("{id}_bar{i}_val"));
                }
                c.text(d, "bar_t", "surviving fraction", pc.pt(b0, vy0 + 112.0), C_MUTED, "left", start)?;
                tick_label(d, &format!("{id}_bar_t"));
            }
        }

        // ---- readouts
        c.text(d, "rd_title", "Readouts", rd.pt(16.0, rd.h() - CARD_TITLE_DROP), C_MUTED, "left", start)?;
        for (i, (t, colr)) in lines.iter().enumerate() {
            c.text(d, &format!("rd{}", i + 1), t, rd.pt(16.0, rd.h() - 84.0 - 38.0 * i as f64), colr, "left", start)?;
            if t.contains("lambda") || t.starts_with("seed") || t.contains("lam1") || t.starts_with('N') || t.starts_with('A') || t.contains("nuclei") || t.contains("alive") || t.contains("observed") || t.contains("expected") {
                tick_label(d, &format!("{id}_rd{}", i + 1));
            }
        }
        data["start"] = json!(start);
        data["end"] = json!(r3(t_end));
        data["motion_end"] = json!(r3(t_end));
        if look {
            let sp: Vec<&str> = spheres.iter().map(String::as_str).collect();
            auto_look(d, &c.created, &sp);
        }
        created = c.created.clone();
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, t_end);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    let summary = match mode.as_str() {
        "decay" => format!("nuclear `{id}` (decay): T = {} {unit}, lambda = {}, N(t) = {}", sig3(t1), sig3(l1), sig3(nu::n_at(n0, l1, tm))),
        "chain" => format!("nuclear `{id}` (chain): T1 = {} {unit}, T2 = {} {unit}, daughter peaks at t = {} {unit}", sig3(t1), sig3(nu::half_life(l2)), sig3(peak)),
        _ => format!("nuclear `{id}` (grid): {alive} of {} alive at t = {} {unit} (expected {})", n0 as usize, sig3(tm), sig3((-l1 * tm).exp())),
    };
    Ok(Outcome::new(summary).created(created).data(data))
}
