//! Physics toolset, part 20: `phys_kinetic`. Kinetic theory of an ideal gas: a cylinder with a piston holding a handful of drawn
//! molecules (seeded velocities from the Maxwell distribution at T for the molar mass M, analytic elastic bounces off the walls and
//! the piston, no pair collisions), the closed-form speeds v_rms, v_avg, v_mp, the mean kinetic energy 3/2 kT, the pressure two ways
//! (N k T / V and 1/3 rho v_rms^2), and a speed histogram of the drawn molecules with the Maxwell curve and the three speeds marked on
//! a labelled m/s axis. Optional isothermal compression shows P rising as V falls. Closed forms in `crate::physics::kinetic`.
use super::build::n;
use super::physics::*;
use super::physics_look::{CARD_TITLE_DROP, auto_look, hide_world_scale, is_25d, put_plate_rect};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::kinetic as kt;
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

const C_MP: &str = "#58c4dd";
const C_AVG: &str = "#81c784";
const C_RMS: &str = "#ff8a65";
const C_CURVE: &str = "#ffd166";
const C_BAR: &str = "#9aa7ff";
const C_PISTON: &str = "#b8bfca";

/// Gases by name: molar mass in g/mol.
const GASES: [(&str, f64); 7] = [("He", 4.0026), ("Ne", 20.18), ("Ar", 39.948), ("N2", 28.0134), ("O2", 31.998), ("H2", 2.016), ("CO2", 44.01)];

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_kinetic", "physics", 2, "Kinetic theory of an ideal gas. A cylinder with a movable piston (volume `volume_l`, default 1 L) holds `drawn` molecules (default 40) with seeded velocities from the Maxwell distribution at `t` K (default 300) for the gas `gas` (He default, Ne, Ar, N2, O2, H2, CO2) or `molar_mass` in g/mol; they bounce elastically off the walls and the piston (analytic reflections, no pair collisions; shown 2-D, slowed, not to scale: colour = speed). Readouts from the closed forms: v_rms = sqrt(3kT/m) = sqrt(3RT/M), v_avg = sqrt(8kT/(pi m)), v_mp = sqrt(2kT/m) (ratio 1 : 1.128 : 1.225), mean kinetic energy 3/2 kT, and the pressure two ways, P = N k T / V and P = 1/3 rho v_rms^2 (they agree), for `n` mol (default 0.04) or `count` real molecules. A histogram of the drawn molecules' 3-D speeds on a labelled m/s axis carries the Maxwell curve and the three speeds marked at their closed-form values. `piston_compress` (factor above 1, up to 8) pushes the piston in isothermally with live V, P and P V readouts (Boyle). The molecules are animated for `sweep_time` seconds (`animate: false` for a still picture). Returns the speeds, KE, both pressures, the sample rms speed, the histogram and the map to the scene.", KineticArgs, r#"{"id":"kt"}"#, phys_kinetic)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KineticArgs {
    /// Id prefix (default `kt`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// Gas: `He` (default), `Ne`, `Ar`, `N2`, `O2`, `H2` or `CO2`.
    pub gas: Option<String>,
    /// Molar mass in g/mol (overrides `gas`; positive).
    pub molar_mass: Option<f64>,
    /// Temperature in K (default 300; positive).
    pub t: Option<f64>,
    /// Amount of gas in mol (default 0.04). Not together with `count`.
    pub n: Option<f64>,
    /// Real number of molecules N (instead of `n`).
    pub count: Option<f64>,
    /// Volume in litres (default 1; positive).
    pub volume_l: Option<f64>,
    /// Number of molecules drawn (default 40; 5 to 200).
    pub drawn: Option<u32>,
    /// Seed of the velocity draw (default 10).
    pub seed: Option<u64>,
    /// Isothermal compression factor V0 / V1 for the piston (above 1, at most 8): live V, P and P V readouts. Needs animation.
    pub piston_compress: Option<f64>,
    /// Animate the molecules (default true).
    pub animate: Option<bool>,
    /// Seconds the animation (and the compression) takes on screen (default 8).
    pub sweep_time: Option<f64>,
    /// Drawing area `[x_min, y_min, x_max, y_max]` in world metres (default: inset in the world).
    pub rect: Option<[f64; 4]>,
    /// Drawing area `[width, height]` in metres, centred in the world (instead of `rect`).
    pub size: Option<[f64; 2]>,
    /// Look: `2.5d` (default; inherits the world's `style`) or `flat`.
    pub style: Option<String>,
    /// Fade every object this tool created out over 0.45 s, ending when the animation ends (default false).
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline); the animation starts 0.8 s later.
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
fn sci(v: f64) -> String {
    format!("{v:.2e}")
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
    fn add(&mut self, d: &mut Doc, v: Value, fade: bool, at: f64) -> Result<String> {
        let id = v["id"].as_str().unwrap_or_default().to_string();
        fresh_check(d, &id)?;
        put(d, v);
        reveal(d, &id, at, 0.8, fade);
        self.created.push(id.clone());
        Ok(id)
    }
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, d: &mut Doc, name: &str, text: &str, at: [String; 2], color: &str, align: &str, t: f64, size: f64) -> Result<String> {
        let v = text_obj(&format!("{}_{name}", self.id), &self.wid.clone(), text, at, size, color, align);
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
    #[allow(clippy::too_many_arguments)]
    fn line(&mut self, d: &mut Doc, name: &str, label: &str, pts: Vec<[String; 2]>, color: &str, width: f64, t: f64) -> Result<String> {
        let v = json!({"id": format!("{}_{name}", self.id), "label": label, "type": "polyline", "on": self.wid, "closed": false, "color": color, "width": width, "points": pts});
        self.add(d, v, false, t)
    }
    #[allow(clippy::too_many_arguments)]
    fn bar(&mut self, d: &mut Doc, name: &str, label: &str, pts: Vec<[String; 2]>, color: &str, t: f64) -> Result<String> {
        let v = json!({"id": format!("{}_{name}", self.id), "label": label, "type": "polygon", "on": self.wid, "closed": true, "color": color, "width": 2, "fill": color, "fill_opacity": 0.5, "points": pts});
        self.add(d, v, false, t)
    }
}

fn phys_kinetic(s: &mut Session, a: KineticArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "kt".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let (gas_name, mm) = match (&a.molar_mass, &a.gas) {
        (Some(m), _) => {
            let m = fin(*m, "molar_mass")?;
            check_pos(m, "molar_mass")?;
            ("custom".to_string(), m)
        }
        (None, g) => {
            let g = g.clone().unwrap_or_else(|| "He".into());
            match GASES.iter().find(|(k, _)| k.eq_ignore_ascii_case(&g)) {
                Some((k, m)) => (k.to_string(), *m),
                None => return Err(ToolError(format!("unknown gas `{g}`: use one of {} or give `molar_mass` in g/mol", GASES.iter().map(|g| g.0).collect::<Vec<_>>().join(", ")))),
            }
        }
    };
    let t = fin(a.t.unwrap_or(300.0), "t")?;
    check_pos(t, "t (temperature in K)")?;
    let vol_l = fin(a.volume_l.unwrap_or(1.0), "volume_l")?;
    check_pos(vol_l, "volume_l")?;
    let vol = vol_l * 1e-3;
    let nmol = match (a.n, a.count) {
        (Some(_), Some(_)) => return Err(ToolError("give `n` (mol) or `count` (molecules), not both".into())),
        (Some(x), None) => {
            check_pos(fin(x, "n")?, "n")?;
            x
        }
        (None, Some(c)) => {
            check_pos(fin(c, "count")?, "count")?;
            c / kt::N_A
        }
        (None, None) => 0.04,
    };
    let big_n = nmol * kt::N_A;
    let drawn = a.drawn.unwrap_or(40) as usize;
    if !(5..=200).contains(&drawn) {
        return Err(ToolError(format!("drawn must be 5 to 200 molecules, got {drawn}")));
    }
    let seed = a.seed.unwrap_or(10);
    let animate = a.animate.unwrap_or(true);
    let sweep = fin(a.sweep_time.unwrap_or(8.0), "sweep_time")?;
    check_pos(sweep, "sweep_time")?;
    let comp = match a.piston_compress {
        None => None,
        Some(f) => {
            let f = fin(f, "piston_compress")?;
            if f <= 1.0 || f > 8.0 {
                return Err(ToolError(format!("piston_compress is the factor V0/V1 above 1 and at most 8, got {}", trim(f))));
            }
            if !animate {
                return Err(ToolError("piston_compress needs the animation: leave `animate` on".into()));
            }
            Some(f)
        }
    };
    let c_k = comp.map_or(0.0, |f| 1.0 - 1.0 / f);
    // ---- closed forms and the draw
    let (vr, va, vp) = (kt::v_rms(t, mm), kt::v_avg(t, mm), kt::v_mp(t, mm));
    let ke = kt::mean_ke(t);
    let p_nkt = kt::pressure_nkt(big_n, t, vol);
    let p_rho = kt::pressure_rho(big_n, mm, t, vol);
    let rho = big_n * kt::molecule_mass(mm) / vol;
    let vels = kt::draw_velocities(drawn, t, mm, seed);
    let speeds: Vec<f64> = vels.iter().map(kt::speed).collect();
    let srms = kt::sample_rms(&vels);
    let smax = speeds.iter().cloned().fold(0.0, f64::max);
    // ---- histogram edges on the m/s axis
    let vtop = (2.8 * vr).max(smax * 1.05);
    let nb = 12usize;
    // the axis step: 1, 2 or 5 times a power of ten with at most two intervals, so the "1000 m/s" tick labels do not touch
    let vstep = (-3..12).flat_map(|e| [1.0, 2.0, 5.0].map(|m| m * 10f64.powi(e))).find(|st| (vtop / st).ceil() <= 2.0).unwrap_or(vtop);
    let nticks = (vtop / vstep).ceil() as usize;
    let vmax = nticks as f64 * vstep;
    let bw = vmax / nb as f64;
    let mut counts = vec![0usize; nb];
    for &sp in &speeds {
        counts[((sp / bw) as usize).min(nb - 1)] += 1;
    }
    let dens: Vec<f64> = counts.iter().map(|&c| c as f64 / (drawn as f64 * bw)).collect();
    let ymax_raw = kt::pdf(vp, t, mm).max(dens.iter().cloned().fold(0.0, f64::max)) * 1.1;
    let ystep = nice_step(ymax_raw / 2.0);
    let ymax = (ymax_raw / ystep).ceil() * ystep;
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
            return Err(ToolError(format!("the drawing area ({} by {} px) is too small for the cylinder, the histogram and the readouts (needs at least 700 by 400 px): enlarge `rect` or `size`", (rw * w.sx).round(), (rh * w.sy).round())));
        }
        hide_world_scale(d, &wid);
        let gx = 14.0 / w.sx;
        let mk = |r: [f64; 4]| Card { r, sx: w.sx, sy: w.sy };
        let split = rc[0] + 0.50 * rw;
        let lc = mk([rc[0], rc[1], split - gx / 2.0, rc[3]]);
        let rcard = mk([split + gx / 2.0, rc[1], rc[2], rc[3]]);
        let mut c = Ctx { id: id.clone(), wid: wid.clone(), created: vec![] };
        for (nm, cd) in [("box", lc), ("hist", rcard)] {
            let pid = format!("plate_{id}_{nm}");
            if look {
                put_plate_rect(d, &pid, &wid, &w, cd.r, start, &mut c.created)?;
            } else {
                let p = cd.r;
                let q = vec![[n(p[0]), n(p[1])], [n(p[2]), n(p[1])], [n(p[2]), n(p[3])], [n(p[0]), n(p[3])]];
                c.add(d, json!({"id": pid, "label": "panel", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 2, "points": q}), true, start)?;
            }
        }
        // =============== left card: the cylinder, the closed forms and the pressure two ways
        let (cw, ch) = (lc.w(), lc.h());
                c.text(d, "title", "Gas in a cylinder, not to scale", lc.pt(16.0, ch - CARD_TITLE_DROP), C_TEXT, "left", start, 17.0)?;
        let (bx0, bx1) = (24.0, cw - 46.0);
        let lpx = bx1 - bx0;
        let bt = ch - 70.0;
        let bh = (ch - 70.0 - 290.0).clamp(80.0, 200.0);
        let by0 = bt - bh;
        let (mr, rad) = (10.0, 5.0);
        let tr = format!("({tt})");
        // wall outline: top, left, bottom (the piston closes the right side)
        let wall = vec![lc.pt(bx1, bt), lc.pt(bx0, bt), lc.pt(bx0, by0), lc.pt(bx1, by0)];
        c.line(d, "walls", "cylinder walls", wall, C_MUTED, 4.0, start)?;
        // piston position (px) as a function of the tracker
        let lt = if comp.is_some() { format!("({})*(1-({})*{tr}/{})", n(lpx), n(c_k), n(sweep)) } else { n(lpx) };
        let (pxe, ymid) = (format!("({})+{lt}", n(bx0)), n((bt + by0) / 2.0));
        let (p_top, p_bot) = (lc.pe(&pxe, &n(bt)), lc.pe(&pxe, &n(by0)));
        let mut pv = seg_obj(&format!("{id}_piston"), &wid, p_top, p_bot, C_PISTON, 10.0, false);
        pv["label"] = json!("piston");
        c.add(d, pv, false, start)?;
        let rod_to = format!("({pxe})+30");
        let mut rv = seg_obj(&format!("{id}_rod"), &wid, lc.pe(&pxe, &ymid), lc.pe(&rod_to, &ymid), C_PISTON, 6.0, false);
        rv["label"] = json!("piston rod");
        c.add(d, rv, false, start)?;
        let mut hv = seg_obj(&format!("{id}_handle"), &wid, lc.pe(&rod_to, &n(by0 + bh * 0.25)), lc.pe(&rod_to, &n(by0 + bh * 0.75)), C_PISTON, 8.0, false);
        hv["label"] = json!("piston handle");
        c.add(d, hv, false, start)?;
        // molecules: colour = speed (blue slow, orange fast)
        let kpx = 150.0; // px per second at v_rms (slowed down)
        let phi = match comp {
            Some(_) if c_k > 0.0 => format!("(-{}*ln(1-({})*{tr}/{}))", n(sweep / c_k), n(c_k), n(sweep)),
            _ => tr.clone(),
        };
        let mut seed_r = kt::Rng(seed ^ 0xA5A5_5A5A_1234_5678);
        let mut mol_state = vec![];
        for (i, (v3, sp)) in vels.iter().zip(&speeds).enumerate() {
            let (u0x, u0y) = (2.0 * seed_r.unif(), 2.0 * seed_r.unif());
            let (vux, vuy) = (v3[0] / vr * kpx / lpx, v3[1] / vr * kpx / bh);
            let col = crate::tools::look25::mix("#58c4dd", "#ff8a65", sp / (2.0 * vr));
            let tri = |u0: f64, vu: f64, ph: &str| format!("abs(mod({}+({})*{ph},2)-1)", n(u0), n(vu));
            let (ex, ey) = if animate {
                let (x, y) = (
                    format!("({})+{mr}+({lt}-{})*{}", n(bx0), n(2.0 * mr), tri(u0x, vux, &phi)),
                    format!("({})+{mr}+({})*{}", n(by0), n(bh - 2.0 * mr), tri(u0y, vuy, &tr)),
                );
                (lc.pe(&x, "0"), lc.pe("0", &y))
            } else {
                let (px, py) = (bx0 + mr + (lpx - 2.0 * mr) * ((u0x % 2.0) - 1.0).abs(), by0 + mr + (bh - 2.0 * mr) * ((u0y % 2.0) - 1.0).abs());
                (lc.pt(px, 0.0), lc.pt(0.0, py))
            };
            mol_state.push(json!({"speed": r3(*sp), "vx": r3(v3[0]), "vy": r3(v3[1])}));
            let pt = json!({"id": format!("{id}_m{i}"), "label": "molecule", "type": "point", "on": wid, "x": ex[0], "y": ey[1], "radius": rad, "color": col});
            c.add(d, pt, true, start)?;
        }
        let vtxt = match comp {
            Some(f) => format!("V = {} L → {} L", trim(vol_l), trim((vol_l / f * 100.0).round() / 100.0)),
            None => format!("V = {} L", trim(vol_l)),
        };
        let gas_lbl = if gas_name == "custom" { format!("M = {} g/mol", trim(mm)) } else { format!("{gas_name} (M = {} g/mol)", trim(mm)) };
        c.text(d, "sub1", &gas_lbl, lc.pt(bx0, by0 - 22.0), C_TEXT, "left", start, 17.0)?;
        c.text(d, "sub2", &format!("T = {} K, {vtxt}", trim(t)), lc.pt(bx0, by0 - 46.0), C_TEXT, "left", start, 17.0)?;
        c.text(d, "sub3", &format!("N = {} molecules", sci(big_n)), lc.pt(bx0, by0 - 70.0), C_MUTED, "left", start, 17.0)?;
        let rows = [
            (format!("v_rms = √(3kT/m) = {:.0} m/s", vr), C_RMS),
            (format!("v_avg = √(8kT/πm) = {:.0} m/s", va), C_AVG),
            (format!("v_mp = √(2kT/m) = {:.0} m/s", vp), C_MP),
            (format!("mean KE = 3/2 kT = {} J", sci(ke)), C_CURVE),
            (format!("P = N k T / V = {:.2} kPa", p_nkt / 1e3), C_RMS),
            (format!("P = ⅓ ρ v_rms² = {:.2} kPa", p_rho / 1e3), C_AVG),
            ("mp : avg : rms = 1:1.128:1.225".to_string(), C_CURVE),
            (format!("{drawn} molecules' v_rms = {:.0} m/s", srms), C_BAR),
        ];
        for (i, (txt, col)) in rows.iter().enumerate() {
            c.text(d, &format!("rd{}", i + 1), txt, lc.pt(bx0, by0 - 100.0 - 24.0 * i as f64), col, "left", start, 17.0)?;
        }
        let tmap = json!({"x0": lc.r[0] + bx0 / w.sx, "x1": lc.r[0] + bx1 / w.sx, "y0": lc.r[1] + by0 / w.sy, "y1": lc.r[1] + bt / w.sy});
        // =============== right card: histogram, Maxwell curve, the three speeds
        let (rw_px, rh_px) = (rcard.w(), rcard.h());
        c.text(d, "h_title", "Drawn speeds, Maxwell curve", rcard.pt(16.0, rh_px - CARD_TITLE_DROP), C_TEXT, "left", start, 17.0)?;
        let (px0, px1) = (106.0, rw_px - 54.0);
        let ax = 80.0;
        let ptop = rh_px - 130.0;
        let xv = |v: f64| px0 + (px1 - px0) * v / vmax;
        let yv = |f: f64| ax + (ptop - ax) * f / ymax;
        c.seg(d, "h_axis", rcard.pt(px0, ax), rcard.pt(px1, ax), C_MUTED, 2.0, false, "speed axis", start)?;
        c.seg(d, "h_yaxis", rcard.pt(px0, ax), rcard.pt(px0, ptop), C_MUTED, 2.0, false, "density axis", start)?;
        for k in 0..=nticks {
            let v = k as f64 * vstep;
            c.seg(d, &format!("h_tick{k}"), rcard.pt(xv(v), ax), rcard.pt(xv(v), ax - 7.0), C_MUTED, 2.0, false, "tick", start)?;
            c.text(d, &format!("h_tick{k}_lbl"), &format!("{} m/s", trim(v)), rcard.pt(xv(v), ax - 26.0), C_MUTED, "center", start, 17.0)?;
        }
        c.text(d, "h_xlab", "speed v (m/s)", rcard.pt((px0 + px1) / 2.0, ax - 52.0), C_MUTED, "center", start, 17.0)?;
        let ny = (ymax / ystep).round() as usize;
        for k in 0..=ny {
            let f = k as f64 * ystep;
            c.seg(d, &format!("h_ytick{k}"), rcard.pt(px0, yv(f)), rcard.pt(px0 - 7.0, yv(f)), C_MUTED, 2.0, false, "tick", start)?;
            let lbl = if k == 0 { "0".to_string() } else { format!("{f:e} s/m") };
            c.text(d, &format!("h_ytick{k}_lbl"), &lbl, rcard.pt(px0 - 12.0, yv(f)), C_MUTED, "right", start, 17.0)?;
        }
        c.text(d, "h_ylab", "f(v)", rcard.pt(px0 + 10.0, ptop - 4.0), C_MUTED, "left", start, 17.0)?;
        for (b, &cn) in counts.iter().enumerate() {
            if cn == 0 {
                continue;
            }
            let (xa, xb, yt) = (xv(b as f64 * bw), xv((b + 1) as f64 * bw), yv(dens[b]));
            c.bar(d, &format!("bar{b}"), "histogram bar", vec![rcard.pt(xa, ax), rcard.pt(xb, ax), rcard.pt(xb, yt), rcard.pt(xa, yt)], C_BAR, start)?;
        }
        let curve: Vec<[String; 2]> = (0..=120).map(|i| {
            let v = vmax * i as f64 / 120.0;
            rcard.pt(xv(v), yv(kt::pdf(v, t, mm)))
        }).collect();
        c.line(d, "curve", "Maxwell speed curve", curve, C_CURVE, 4.0, start)?;
        let marks = [("mp", vp, C_MP, "v_mp", 66.0), ("avg", va, C_AVG, "v_avg", 88.0), ("rms", vr, C_RMS, "v_rms", 110.0)];
        for (nm, v, col, sym, drop) in marks {
            let yr = rh_px - drop;
            c.seg(d, &format!("mark_{nm}"), rcard.pt(xv(v), ax), rcard.pt(xv(v), yr - 9.0), col, 3.0, true, &format!("{sym} mark"), start)?;
            c.text(d, &format!("mark_{nm}_lbl"), &format!("{sym} = {:.0} m/s", v), rcard.pt(xv(v) + 8.0, yr), col, "left", start, 17.0)?;
        }
        if animate {
            ensure_tracker(d, &tt, 0.0)?;
            tween(d, &tt, 0.0, sweep, t0, sweep)?;
            if comp.is_some() {
                let vexp = format!("{}*(1-({})*{tr}/{})", n(vol_l), n(c_k), n(sweep));
                let live = [
                    (format!("V = {{{vexp}:.2f}} L"), C_TEXT),
                    (format!("P = {{{}/({vexp}):.1f}} kPa", n(nmol * kt::R * t)), C_RMS),
                    (format!("P V = {{{}:.1f}} J", n(nmol * kt::R * t)), C_CURVE),
                ];
                for (i, (tx, col)) in live.iter().enumerate() {
                    crate::tools::text::check_template(d, tx).map_err(|e| ToolError(format!("internal readout template: {}", e.0)))?;
                    c.text(d, &format!("live{}", i + 1), tx, rcard.pt(px1 - 4.0, ptop - 40.0 - 22.0 * i as f64), col, "right", start, 17.0)?;
                }
            }
        }
        let hmap = json!({"x0": rcard.r[0] + px0 / w.sx, "x1": rcard.r[0] + px1 / w.sx, "y_axis": rcard.r[1] + ax / w.sy, "vmax": vmax, "px_per_ms": (px1 - px0) / vmax,
            "marks": {"v_mp": rcard.r[0] + xv(vp) / w.sx, "v_avg": rcard.r[0] + xv(va) / w.sx, "v_rms": rcard.r[0] + xv(vr) / w.sx}});
        let mut map = json!({"sx": w.sx, "sy": w.sy});
        map["cylinder"] = tmap;
        map["hist"] = hmap;
        let mut hist = json!({"edges_ms": (0..=nb).map(|i| r3(i as f64 * bw)).collect::<Vec<_>>(), "counts": counts, "bin_width": bw, "density": dens});
        hist["vmax"] = json!(vmax);
        data = json!({"gas": gas_name, "molar_mass": mm, "t": t, "n": nmol, "n_molecules": big_n, "volume_l": vol_l, "drawn": drawn, "seed": seed,
            "v_rms": vr, "v_avg": va, "v_mp": vp, "ratio_avg_mp": va / vp, "ratio_rms_mp": vr / vp, "mean_ke": ke,
            "pressure_nkt": p_nkt, "pressure_rho": p_rho, "rho": rho, "sample_rms": srms, "sample_max": smax,
            "histogram": hist, "molecules": mol_state, "map": map, "animate": animate,
            "start": start, "motion_starts": r3(t0), "motion_end": r3(t_end_s), "end": r3(t_end_s)});
        if let Some(f) = comp {
            data["piston_compress"] = json!(f);
            data["volume_final_l"] = json!(vol_l / f);
            data["pressure_final"] = json!(p_nkt * f);
        }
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
    let summary = format!("kinetic `{id}`: {gas_name} at {} K, v_rms = {:.0} m/s, v_avg = {:.0} m/s, v_mp = {:.0} m/s, mean KE = {} J, P = {:.2} kPa (N k T / V) = {:.2} kPa (rho v_rms^2 / 3)", trim(t), vr, va, vp, sci(ke), p_nkt / 1e3, p_rho / 1e3);
    Ok(Outcome::new(summary).created(created).data(data))
}
