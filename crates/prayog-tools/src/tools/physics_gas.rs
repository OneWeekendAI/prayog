//! Physics toolset, part 13: `phys_gas`. An ideal gas in a cylinder with a moving piston (left) and its PV diagram
//! (right). The particles reuse the `phys_particles` engine (the seeded `Rng`, the thermal `speed_factor`
//! `sqrt(T / T_ref)` and the same triangle-wave wall reflection as expressions of clock trackers), but here the
//! right wall is the piston and it really moves: its x is an expression of the volume tracker `<id>_vl`, and the
//! particles bounce between the fixed wall and the piston as it goes. Processes: isothermal, isobaric, isochoric,
//! adiabatic, or a `cycle` of them (rectangle, Carnot, or custom steps) with the enclosed area shaded and the work
//! shown. The pure formulas are the `pub fn`s below (P in kPa, V in L, T in K, work in J; 1 kPa x 1 L = 1 J).
use super::build::n;
use super::physics::*;
use super::physics_field::sci;
use super::physics_induction::{f9, Ctx};
use super::physics_look::{glow_style, is_25d, lit_point, put_plate, set_style};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::particles::{speed_factor, Rng, KELVIN_0C};
use crate::registry::ToolDef;
use crate::session::Session;
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_gas", "physics", 2, "Ideal gas in a cylinder with a piston that really moves (left) and a PV diagram (right) with the path drawn as it progresses and a moving dot. `process`: isothermal (V1 to `v2`), isobaric (V1 to `v2`), isochoric (T to `t2`), adiabatic (V1 to `v2`, `gamma` default 5/3) or `cycle` (`cycle` = rectangle, carnot, or custom `steps` [{process, v | t}]) with the enclosed area shaded and the net work shown. Inputs: `n` mol (default 1), `t` K (default 300), `v1` L (default 10); axes in kPa (or `pressure_unit` atm) against L. Particle count follows n, particle speed follows sqrt(T), the box length follows V. Readouts P, V, T, n and the work W done by the gas (J), all live. Returns the segments (V, T, P at both ends, work in J), work_total_j, area_j for cycles, tracker `<id>_u`.", GasArgs, r#"{"id":"gas","process":"isothermal","v1":10,"v2":20}"#, phys_gas)]
}

// ---------------------------------------------------------------- pure formulas

/// Gas constant, J / (mol K).
pub const R: f64 = 8.314_462_618;

/// P = n R T / V in kPa, for V in litres (1 kJ/L is 1 MPa, so J/L is kPa).
pub fn pressure_kpa(n_mol: f64, t_k: f64, v_l: f64) -> f64 {
    n_mol * R * t_k / v_l
}
/// P(V) along an isotherm at temperature `t_k`, in kPa.
pub fn pv_isothermal(n_mol: f64, t_k: f64, v_l: f64) -> f64 {
    pressure_kpa(n_mol, t_k, v_l)
}
/// Pressure after an adiabatic change from (p1, v1) to volume v2: P V^gamma = constant.
pub fn adiabatic_p2(p1: f64, v1: f64, v2: f64, gamma: f64) -> f64 {
    p1 * (v1 / v2).powf(gamma)
}
/// Temperature after an adiabatic change: T V^(gamma - 1) = constant.
pub fn adiabatic_t2(t1: f64, v1: f64, v2: f64, gamma: f64) -> f64 {
    t1 * (v1 / v2).powf(gamma - 1.0)
}
/// Work done by the gas in an isothermal change, n R T ln(V2 / V1), in J.
pub fn work_isothermal(n_mol: f64, t_k: f64, v1: f64, v2: f64) -> f64 {
    n_mol * R * t_k * (v2 / v1).ln()
}
/// Work done by the gas at constant pressure `p_kpa`, P (V2 - V1), in J (kPa x L).
pub fn work_isobaric(p_kpa: f64, v1: f64, v2: f64) -> f64 {
    p_kpa * (v2 - v1)
}
/// Work done by the gas in an adiabatic change, (P1 V1 - P2 V2) / (gamma - 1), in J.
pub fn work_adiabatic(p1: f64, v1: f64, p2: f64, v2: f64, gamma: f64) -> f64 {
    (p1 * v1 - p2 * v2) / (gamma - 1.0)
}
/// Signed area of the closed polygon through `path` (shoelace; positive when counter-clockwise).
pub fn shoelace(path: &[[f64; 2]]) -> f64 {
    let m = path.len();
    let mut a = 0.0;
    for i in 0..m {
        let (p, q) = (path[i], path[(i + 1) % m]);
        a += p[0] * q[1] - q[0] * p[1];
    }
    0.5 * a
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GasState {
    pub v: f64,
    pub p: f64,
    pub t: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Isothermal,
    Isobaric,
    Isochoric,
    Adiabatic,
}

impl Kind {
    pub fn parse(s: &str) -> Option<Kind> {
        match s {
            "isothermal" => Some(Kind::Isothermal),
            "isobaric" => Some(Kind::Isobaric),
            "isochoric" => Some(Kind::Isochoric),
            "adiabatic" => Some(Kind::Adiabatic),
            _ => None,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Kind::Isothermal => "isothermal",
            Kind::Isobaric => "isobaric",
            Kind::Isochoric => "isochoric",
            Kind::Adiabatic => "adiabatic",
        }
    }
}

/// One process between two equilibrium states of `n_mol` moles.
#[derive(Debug, Clone, Copy)]
pub struct Seg {
    pub kind: Kind,
    pub n_mol: f64,
    pub gamma: f64,
    pub v1: f64,
    pub v2: f64,
    pub t1: f64,
    pub t2: f64,
}

impl Seg {
    /// Process from (v1, t1) to volume `v2` (isothermal, isobaric, adiabatic) or temperature `t2` (isochoric).
    pub fn new(kind: Kind, n_mol: f64, gamma: f64, v1: f64, t1: f64, target: f64) -> Seg {
        let (v2, t2) = match kind {
            Kind::Isothermal => (target, t1),
            Kind::Isobaric => (target, t1 * target / v1),
            Kind::Isochoric => (v1, target),
            Kind::Adiabatic => (target, adiabatic_t2(t1, v1, target, gamma)),
        };
        Seg { kind, n_mol, gamma, v1, v2, t1, t2 }
    }
    /// The state a fraction `s` (0 to 1) of the way along the process (V is linear in s, except isochoric: T).
    pub fn at(&self, s: f64) -> GasState {
        let v = self.v1 + (self.v2 - self.v1) * s;
        let t = match self.kind {
            Kind::Isothermal => self.t1,
            Kind::Isobaric => self.t1 * v / self.v1,
            Kind::Isochoric => self.t1 + (self.t2 - self.t1) * s,
            Kind::Adiabatic => adiabatic_t2(self.t1, self.v1, v, self.gamma),
        };
        GasState { v, p: pressure_kpa(self.n_mol, t, v), t }
    }
    /// Work done by the gas over the whole process (J), from the closed forms.
    pub fn work(&self) -> f64 {
        let (a, b) = (self.at(0.0), self.at(1.0));
        match self.kind {
            Kind::Isothermal => work_isothermal(self.n_mol, self.t1, self.v1, self.v2),
            Kind::Isobaric => work_isobaric(a.p, self.v1, self.v2),
            Kind::Isochoric => 0.0,
            Kind::Adiabatic => work_adiabatic(a.p, a.v, b.p, b.v, self.gamma),
        }
    }
    /// `pts + 1` states along the process.
    pub fn sample(&self, pts: usize) -> Vec<GasState> {
        (0..=pts).map(|k| self.at(k as f64 / pts as f64)).collect()
    }
    /// Expressions of the local progress `s` (itself an expression): (V, T, P, work so far).
    fn exprs(&self, s: &str) -> (String, String, String, String) {
        let nr = self.n_mol * R;
        let v = format!("({}+({})*({s}))", f9(self.v1), f9(self.v2 - self.v1));
        let t = match self.kind {
            Kind::Isothermal => f9(self.t1),
            Kind::Isobaric => format!("({}*{v}/{})", f9(self.t1), f9(self.v1)),
            Kind::Isochoric => format!("({}+({})*({s}))", f9(self.t1), f9(self.t2 - self.t1)),
            Kind::Adiabatic => format!("({}*({}/{v})^{})", f9(self.t1), f9(self.v1), f9(self.gamma - 1.0)),
        };
        let p = format!("({}*{t}/{v})", f9(nr));
        let w = match self.kind {
            Kind::Isothermal => format!("({}*ln({v}/{}))", f9(nr * self.t1), f9(self.v1)),
            Kind::Isobaric => format!("({}*({v}-{}))", f9(self.at(0.0).p), f9(self.v1)),
            Kind::Isochoric => "0".to_string(),
            Kind::Adiabatic => format!("({}*({}-{t}))", f9(nr / (self.gamma - 1.0)), f9(self.t1)),
        };
        (v, t, p, w)
    }
}

/// Net work of a closed cycle in J: the area enclosed in the (V, P) plane, positive for a clockwise loop
/// (the gas does net work). Computed with the shoelace formula on the sampled path.
pub fn cycle_work(path: &[GasState]) -> f64 {
    let pts: Vec<[f64; 2]> = path.iter().map(|s| [s.v, s.p]).collect();
    -shoelace(&pts)
}

/// The sampled path of a list of consecutive processes (the shared end points are not repeated).
pub fn sample_path(segs: &[Seg], pts_per_seg: usize) -> Vec<GasState> {
    let mut out: Vec<GasState> = vec![];
    for sg in segs {
        let s = sg.sample(pts_per_seg);
        out.extend_from_slice(if out.is_empty() { &s[..] } else { &s[1..] });
    }
    out
}

// ---------------------------------------------------------------- arguments

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GasStep {
    /// `isothermal`, `isobaric`, `isochoric` or `adiabatic`.
    pub process: String,
    /// Target volume in L (isothermal, isobaric, adiabatic).
    pub v: Option<f64>,
    /// Target temperature in K (isochoric).
    pub t: Option<f64>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GasArgs {
    /// Id prefix (default `gas`); cylinder `<id>_top`, `<id>_bottom`, `<id>_wall`, piston `<id>_piston`, particles `<id>_p<k>`, readouts `<id>_rP`, `<id>_rV`, `<id>_rT`, `<id>_rn`, `<id>_rW`, PV diagram `<id>_pv_axes`, `<id>_pv_seg<k>`, `<id>_pv_dot`, `<id>_area`; trackers `<id>_u` (progress 0 to 1), `<id>_vl` (volume in L).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `isothermal` (default), `isobaric`, `isochoric`, `adiabatic` or `cycle`.
    pub process: Option<String>,
    /// Amount of gas in mol (default 1); the number of particles drawn follows it.
    pub n: Option<f64>,
    /// Starting temperature in K (default 300).
    pub t: Option<f64>,
    /// Starting volume in L (default 10).
    pub v1: Option<f64>,
    /// Final volume in L (isothermal, isobaric, adiabatic; default 2 x v1). For a cycle: the larger volume.
    pub v2: Option<f64>,
    /// Final temperature in K (isochoric; default 2 x t). For a Carnot cycle: the cold temperature (default 0.6 x t).
    pub t2: Option<f64>,
    /// Heat capacity ratio (default 5/3, monatomic; 7/5 for diatomic).
    pub gamma: Option<f64>,
    /// For `process` = `cycle`: `rectangle` (default), `carnot`, or `custom` (then give `steps`).
    pub cycle: Option<String>,
    /// Custom cycle: consecutive processes from the start state.
    pub steps: Option<Vec<GasStep>>,
    /// Pressure unit on the diagram and in the readout: `kPa` (default) or `atm`.
    pub pressure_unit: Option<String>,
    /// Draw the PV diagram (default true).
    pub pv: Option<bool>,
    /// Draw the readouts P, V, T, n, W (default true).
    pub readouts: Option<bool>,
    /// Seed of the particle motion (default 7).
    pub seed: Option<u64>,
    /// Size of the cylinder at its largest volume: a scale 0.3 to 2.5 of the default (1 = the default, larger grows it up to the edge of the PV diagram), or `[width, height]` in world units.
    pub size: Option<SizeArg>,
    /// Seconds the motion lasts (default 8).
    pub duration: Option<f64>,
    /// Fade every object this tool created out over 0.45 s, ending when the motion ends (default false). The world is kept.
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline); the motion starts 0.8 s later.
    pub start: Option<f64>,
    /// `2.5d` (default, inherits the world's `style`): a raised dark panel under the cylinder and the PV diagram, lit gas particles, a glowing piston and PV path. `flat` is the plain dots and lines.
    pub style: Option<String>,
}

/// Piecewise expression over the progress `u` in [0, 1]: segment k covers [k/m, (k+1)/m].
fn piece(m: usize, u: &str, f: &dyn Fn(usize, &str) -> String) -> String {
    if m == 1 {
        return f(0, u);
    }
    let mut terms = vec![];
    for k in 0..m {
        let local = format!("(({u})*{m}-{k})");
        let (a, b) = (k as f64 / m as f64, (k + 1) as f64 / m as f64);
        let ind = if k + 1 == m { format!("step(({u})-{})", f9(a)) } else { format!("(step(({u})-{})-step(({u})-{}))", f9(a), f9(b)) };
        terms.push(format!("{ind}*({})", f(k, &local)));
    }
    terms.join("+")
}

fn nice_ceil(v: f64) -> f64 {
    let st = nice_step(v / 4.0);
    (v / st).ceil() * st
}

fn phys_gas(s: &mut Session, a: GasArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "gas".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let (nm, t1, v1) = (a.n.unwrap_or(1.0), a.t.unwrap_or(300.0), a.v1.unwrap_or(10.0));
    let gamma = a.gamma.unwrap_or(5.0 / 3.0);
    check_pos(nm, "n")?;
    check_pos(t1, "t")?;
    check_pos(v1, "v1")?;
    if !(gamma.is_finite() && gamma > 1.0 && gamma < 3.0) {
        return Err(ToolError("gamma must be between 1 and 3 (5/3 monatomic, 7/5 diatomic)".into()));
    }
    let dur = a.duration.unwrap_or(8.0);
    check_pos(dur, "duration")?;
    let process = a.process.clone().unwrap_or_else(|| "isothermal".into());
    let v2 = a.v2.unwrap_or(2.0 * v1);
    check_pos(v2, "v2")?;
    let pf = match a.pressure_unit.as_deref().unwrap_or("kPa") {
        "kPa" | "kpa" => 1.0,
        "atm" => 1.0 / 101.325,
        o => return Err(ToolError(format!("pressure_unit must be `kPa` or `atm`, not `{o}`"))),
    };
    let p_unit = if pf == 1.0 { "kPa" } else { "atm" };
    // ---- the processes
    let segs: Vec<Seg> = if process == "cycle" {
        match a.cycle.as_deref().unwrap_or("rectangle") {
            "rectangle" => {
                if v2 == v1 {
                    return Err(ToolError("a cycle needs v2 different from v1".into()));
                }
                let (va, vb) = (v1, v2);
                let p_hi = pressure_kpa(nm, t1, va);
                let t_low = 0.5 * p_hi * vb / (nm * R); // pressure halves at the large volume
                let s1 = Seg::new(Kind::Isobaric, nm, gamma, va, t1, vb);
                let s2 = Seg::new(Kind::Isochoric, nm, gamma, vb, s1.t2, t_low);
                let s3 = Seg::new(Kind::Isobaric, nm, gamma, vb, t_low, va);
                let s4 = Seg::new(Kind::Isochoric, nm, gamma, va, s3.t2, t1);
                vec![s1, s2, s3, s4]
            }
            "carnot" => {
                let tc = a.t2.unwrap_or(0.6 * t1);
                check_pos(tc, "t2")?;
                if tc >= t1 {
                    return Err(ToolError("a Carnot cycle needs t2 (cold) below t (hot)".into()));
                }
                let vb = if a.v2.is_some() { v2 } else { 1.6 * v1 };
                if vb <= v1 {
                    return Err(ToolError("a Carnot cycle needs v2 above v1".into()));
                }
                let k = (t1 / tc).powf(1.0 / (gamma - 1.0));
                let (vc, vd) = (vb * k, v1 * k);
                vec![
                    Seg::new(Kind::Isothermal, nm, gamma, v1, t1, vb),
                    Seg::new(Kind::Adiabatic, nm, gamma, vb, t1, vc),
                    Seg::new(Kind::Isothermal, nm, gamma, vc, tc, vd),
                    Seg::new(Kind::Adiabatic, nm, gamma, vd, tc, v1),
                ]
            }
            "custom" => {
                let steps = a.steps.clone().ok_or_else(|| ToolError("cycle `custom` needs `steps`".into()))?;
                if steps.is_empty() || steps.len() > 8 {
                    return Err(ToolError("steps needs 1 to 8 processes".into()));
                }
                let (mut v, mut t) = (v1, t1);
                let mut out = vec![];
                for st in &steps {
                    let kind = Kind::parse(&st.process).ok_or_else(|| ToolError(format!("unknown process `{}` in steps", st.process)))?;
                    let target = if kind == Kind::Isochoric { st.t } else { st.v }.ok_or_else(|| ToolError(format!("step `{}` needs {}", st.process, if kind == Kind::Isochoric { "`t` (K)" } else { "`v` (L)" })))?;
                    check_pos(target, "step target")?;
                    let sg = Seg::new(kind, nm, gamma, v, t, target);
                    (v, t) = (sg.v2, sg.t2);
                    out.push(sg);
                }
                out
            }
            o => return Err(ToolError(format!("cycle must be `rectangle`, `carnot` or `custom`, not `{o}`"))),
        }
    } else {
        let kind = Kind::parse(&process).ok_or_else(|| ToolError(format!("process must be isothermal, isobaric, isochoric, adiabatic or cycle, not `{process}`")))?;
        let target = if kind == Kind::Isochoric { a.t2.unwrap_or(2.0 * t1) } else { v2 };
        check_pos(target, "target")?;
        if (kind == Kind::Isochoric && target == t1) || (kind != Kind::Isochoric && target == v1) {
            return Err(ToolError("the process must change something: give a different v2 (or t2 for isochoric)".into()));
        }
        vec![Seg::new(kind, nm, gamma, v1, t1, target)]
    };
    let m = segs.len();
    let path = sample_path(&segs, 60);
    let (mut vmin, mut vmax, mut pmax, mut tmax) = (f64::MAX, f64::MIN, f64::MIN, f64::MIN);
    for st in &path {
        vmin = vmin.min(st.v);
        vmax = vmax.max(st.v);
        pmax = pmax.max(st.p);
        tmax = tmax.max(st.t);
    }
    if vmin / vmax < 0.1 {
        return Err(ToolError(format!("the volume changes by more than 10 x ({} to {} L): pick closer volumes", sci(vmin), sci(vmax))));
    }
    let is_cycle = process == "cycle";
    let works: Vec<f64> = segs.iter().map(Seg::work).collect();
    let total_w: f64 = works.iter().sum();
    let area_j = if is_cycle { Some(cycle_work(&sample_path(&segs, 400))) } else { None };
    let np = ((30.0 * nm).round() as usize).clamp(6, 120);
    let seed = a.seed.unwrap_or(7);
    let mut data = json!({});
    let mut created: Vec<String> = vec![];
    let mut t_end = 0.0;
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let (xw, yh) = (w.x[1] - w.x[0], w.y[1] - w.y[0]);
        let start = default_start(d, a.start);
        let t0 = start + 0.8;
        t_end = t0 + dur + 0.5;
        let (u, vl) = (format!("{id}_u"), format!("{id}_vl"));
        for tk in [&u, &vl, &format!("{id}_sx"), &format!("{id}_sy")] {
            if d.scene.get("trackers").and_then(Value::as_object).is_some_and(|mm| mm.contains_key(tk.as_str())) {
                return Err(ToolError(format!("tracker `{tk}` already exists (use another id)")));
            }
        }
        let look = is_25d(&w, &a.style)?;
        let mut cx = Ctx { wid: wid.clone(), start, created: vec![], look };
        if look {
            put_plate(d, &format!("{id}_plate"), &wid, &w, start, &mut cx.created)?;
        }
        let (px, py) = (1.0 / w.sx, 1.0 / w.sy);
        let show_pv = a.pv.unwrap_or(true);
        // ---- cylinder geometry (world units): fixed wall on the left, the piston at x = bx0 + wmax * V / vtop
        let right = if show_pv { 0.57 } else { 0.96 };
        let base = [w.x[0] + 0.04 * xw, w.y[0] + 0.16 * yh, w.x[0] + right * xw, w.y[1] - 0.31 * yh];
        let free = [w.x[0] + 0.02 * xw, w.y[0] + 0.12 * yh, w.x[0] + (if show_pv { 0.59 } else { 0.98 }) * xw, w.y[1] - 0.31 * yh];
        let area = size_area(base, free, a.size)?;
        let rod = 0.1 * (area[2] - area[0]);
        let (bx0, by0, by1) = (area[0], area[1], area[3]);
        let wmax = area[2] - area[0] - rod;
        let vtop = vmax * 1.04;
        let k_w = wmax / vtop; // world units of box length per litre
        let xp = format!("({}+({})*{vl})", n(bx0), f9(k_w));
        let rad = 5.0;
        let (padx, pady) = ((rad + 2.0) * px, (rad + 2.0) * py);
        let ym = (by0 + by1) / 2.0;
        let dim = "#5b6573";
        // cylinder walls
        cx.add(d, seg_obj(&format!("{id}_top"), &wid, [n(bx0), n(by1)], [n(bx0 + wmax), n(by1)], C_MUTED, 4.0, false), false)?;
        cx.add(d, seg_obj(&format!("{id}_bottom"), &wid, [n(bx0), n(by0)], [n(bx0 + wmax), n(by0)], C_MUTED, 4.0, false), false)?;
        cx.add(d, seg_obj(&format!("{id}_wall"), &wid, [n(bx0), n(by0)], [n(bx0), n(by1)], C_MUTED, 6.0, false), false)?;
        // the piston: a plate and a rod, both riding the volume tracker
        cx.add(d, seg_obj(&format!("{id}_piston"), &wid, [xp.clone(), n(by0)], [xp.clone(), n(by1)], C_BODY, 10.0, false), false)?;
        if look {
            set_style(d, &format!("{id}_piston"), glow_style(C_BODY, 12.0, 0.8));
        }
        cx.add(d, seg_obj(&format!("{id}_rod"), &wid, [xp.clone(), n(ym)], [format!("{xp}+{}", n(rod)), n(ym)], C_BODY, 6.0, false), false)?;
        // gas region size at the largest volume, for the label
        cx.add(d, text_obj(&format!("{id}_cyl_l"), &wid, "gas", [n(bx0 + 0.02 * wmax), n(by0 - 24.0 * py)], 20.0, dim, "left"), true)?;
        // ---- the particles: positions are expressions of two clock trackers, so nothing is random per frame
        let vref = 0.55 * wmax; // world units per second at the reference temperature
        let (wg, hg) = (format!("({}*{vl}-{})", f9(k_w), n(2.0 * padx)), by1 - by0 - 2.0 * pady);
        let mut rng = Rng::new(seed);
        let col = "#58c4dd";
        for k in 0..np {
            let (fx, fy) = (2.0 * rng.unit(), 2.0 * rng.unit());
            let (cxv, cyv) = (vref * rng.gauss(), vref * rng.gauss());
            let ex = format!("{}+{wg}*(1-abs(mod({}+({})*{id}_sx,2)-1))", n(bx0 + padx), f9(fx), f9(cxv));
            let ey = format!("{}+{}*(1-abs(mod({}+({})*{id}_sy,2)-1))", n(by0 + pady), n(hg), f9(fy), f9(cyv));
            cx.add(d, json!({"id": format!("{id}_p{k}"), "label": "gas particle", "type": "point", "on": wid, "x": ex, "y": ey, "radius": rad, "color": col}), true)?;
            if look {
                lit_point(d, &format!("{id}_p{k}"), col);
            }
        }
        // ---- trackers: progress u, volume (linear per process) and the two particle clocks (sampled)
        let seg_t = dur / m as f64;
        ensure_tracker(d, &vl, segs[0].v1)?;
        ensure_tracker(d, &u, 0.0)?;
        tween(d, &u, 0.0, 1.0, t0, dur)?;
        for (k, sg) in segs.iter().enumerate() {
            tween(d, &vl, sg.v1, sg.v2, t0 + k as f64 * seg_t, seg_t)?;
        }
        let nsamp = 90usize;
        let state_at = |uu: f64| -> GasState {
            let kk = ((uu * m as f64).floor() as usize).min(m - 1);
            segs[kk].at((uu * m as f64 - kk as f64).clamp(0.0, 1.0))
        };
        let (mut sx, mut sy) = (0.0f64, 0.0f64);
        for tk in [format!("{id}_sx"), format!("{id}_sy")] {
            ensure_tracker(d, &tk, 0.0)?;
        }
        let rate = |uu: f64| -> (f64, f64) {
            let st = state_at(uu);
            let sf = speed_factor(st.t - KELVIN_0C);
            (sf / (k_w * st.v - 2.0 * padx).max(1e-6), sf / hg.max(1e-6))
        };
        for i in 0..nsamp {
            let (ua, ub) = (i as f64 / nsamp as f64, (i + 1) as f64 / nsamp as f64);
            let (ra, rb) = (rate(ua), rate(ub));
            let dt = dur / nsamp as f64;
            let (nx, ny) = (sx + 0.5 * (ra.0 + rb.0) * dt, sy + 0.5 * (ra.1 + rb.1) * dt);
            tween(d, &format!("{id}_sx"), sx, nx, t0 + i as f64 * dt, dt)?;
            tween(d, &format!("{id}_sy"), sy, ny, t0 + i as f64 * dt, dt)?;
            (sx, sy) = (nx, ny);
        }
        // ---- live expressions of the progress
        let ue = u.clone();
        let mut bases = vec![0.0];
        for wk in &works {
            bases.push(bases.last().unwrap() + wk);
        }
        let pick = |which: usize| -> String { piece(m, &ue, &|k, loc| { let e = segs[k].exprs(loc); match which { 0 => e.0, 1 => e.1, 2 => e.2, _ => format!("{}+{}", f9(bases[k]), e.3) } }) };
        let (t_e, p_e, w_e) = (pick(1), pick(2), pick(3));
        // ---- readouts
        if a.readouts.unwrap_or(true) {
            let (xl, mut yl) = (w.x[0] + 12.0 * px, w.y[1] - 22.0 * py);
            let lines: Vec<(&str, String, &str)> = vec![
                ("rP", format!("P = {{({p_e})*{}:.2f}} {p_unit}", f9(pf)), C_FORCE),
                ("rV", format!("V = {{{vl}:.2f}} L"), C_VEL),
                ("rT", format!("T = {{({t_e}):.0f}} K"), C_BODY),
                ("rn", format!("n = {} mol  ({}{})", sci(nm), if is_cycle { "cycle".to_string() } else { process.clone() }, if process == "adiabatic" { format!(", gamma = {}", sci(gamma)) } else { String::new() }), C_MUTED),
                ("rW", format!("W = {{({w_e}):.1f}} J (done by the gas)"), C_VEL),
            ];
            for (nmk, text, c) in lines {
                crate::tools::text::check_template(d, &text).map_err(|e| ToolError(format!("internal readout template: {}", e.0)))?;
                cx.add(d, text_obj(&format!("{id}_{nmk}"), &wid, &text, [n(xl), n(yl)], 20.0, c, "left"), true)?;
                yl -= 26.0 * py;
            }
        }
        // ---- PV diagram
        if show_pv {
            let (vax, pax) = (nice_ceil(vmax * 1.12), nice_ceil(pmax * pf * 1.15));
            let r = w.rect;
            let rect = [r[0] + 0.62 * r[2], r[1] + 0.14 * r[3], 0.36 * r[2], 0.62 * r[3]];
            let gid = format!("{id}_pv_axes");
            cx.add(d, json!({"id": gid, "label": "PV diagram", "type": "axes", "x_range": [0, r6(vax), nice_step(vax / 4.0)], "y_range": [0, r6(pax), nice_step(pax / 4.0)], "rect": rect, "show": true, "tick_format": "decimal", "tick_label_size": 20}), false)?;
            for (nmk, text, at, al) in [("xlab", "V (L)".to_string(), [n(vax), n(-0.16 * pax - 26.0 * pax / rect[3])], "right"), ("ylab", format!("P ({p_unit})"), [n(0.02 * vax), n(1.1 * pax)], "left")] {
                let mut t = text_obj(&format!("{id}_pv_{nmk}"), &wid, &text, at, 20.0, C_MUTED, al);
                t["on"] = json!(gid);
                cx.add(d, t, false)?;
            }
            if is_cycle {
                let poly: Vec<Value> = sample_path(&segs, 40).iter().map(|s2| json!([n(s2.v), n(s2.p * pf)])).collect();
                cx.add(d, json!({"id": format!("{id}_area"), "label": "enclosed area = net work", "type": "polygon", "on": gid, "closed": true, "color": C_VEL, "width": 0, "fill": C_VEL, "fill_opacity": 0.22, "points": poly}), true)?;
                let (cv, cp) = (path.iter().map(|s2| s2.v).sum::<f64>() / path.len() as f64, path.iter().map(|s2| s2.p).sum::<f64>() / path.len() as f64);
                let mut t = text_obj(&format!("{id}_area_l"), &wid, &format!("W = area = {} J", sci(area_j.unwrap_or(0.0))), [n(cv), n(cp * pf)], 20.0, C_TEXT, "center");
                t["on"] = json!(gid);
                cx.add(d, t, true)?;
            }
            for (k, sg) in segs.iter().enumerate() {
                let sid = format!("{id}_pv_seg{k}");
                fresh_check(d, &sid)?;
                let e = sg.exprs("s");
                let loc = format!("clamp(({u})*{m}-{k},0,1)");
                put(d, json!({"id": sid, "label": format!("{} path", sg.kind.name()), "type": "parametric", "on": gid, "x": e.0, "y": format!("({})*{}", e.2, f9(pf)), "s_range": [0, loc], "color": C_BODY, "width": 4}));
                if look {
                    set_style(d, &sid, glow_style(C_BODY, 10.0, 0.8));
                }
                reveal(d, &sid, t0, 0.2, true);
                cx.created.push(sid);
                if is_cycle {
                    let s0 = sg.at(0.0);
                    let mut t = text_obj(&format!("{id}_pt{k}"), &wid, &format!("{}", k + 1), [n(s0.v), n(s0.p * pf)], 18.0, C_MUTED, "right");
                    t["on"] = json!(gid);
                    cx.add(d, t, true)?;
                }
            }
            let dot = format!("{id}_pv_dot");
            fresh_check(d, &dot)?;
            put(d, json!({"id": dot, "label": "state of the gas", "type": "point", "on": gid, "x": vl, "y": format!("({p_e})*{}", f9(pf)), "radius": 7, "color": C_FORCE}));
            if look {
                lit_point(d, &dot, C_FORCE);
            }
            reveal(d, &dot, start, 0.8, true);
            cx.created.push(dot);
        }
        created = cx.created;
        let seg_data: Vec<Value> = segs.iter().zip(works.iter()).map(|(sg, wk)| {
            let (a0, b0) = (sg.at(0.0), sg.at(1.0));
            json!({"process": sg.kind.name(), "v1_l": a0.v, "v2_l": b0.v, "t1_k": a0.t, "t2_k": b0.t, "p1_kpa": a0.p, "p2_kpa": b0.p, "work_j": wk})
        }).collect();
        data = json!({"id": id, "process": process, "n_mol": nm, "gamma": gamma, "particles": np, "segments": seg_data, "work_total_j": total_w, "area_j": area_j,
            "p_unit": p_unit, "v_min_l": vmin, "v_max_l": vmax, "p_max_kpa": pmax, "t_max_k": tmax, "tracker": u, "volume_tracker": vl, "piston_units_per_litre": k_w,
            "start": start, "motion_starts": r3(t0), "motion_end": r3(t0 + dur), "end": r3(t_end)});
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, t_end);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    let summary = format!("gas `{id}`: {process}, W = {} J", sci(total_w));
    Ok(Outcome::new(summary).created(created).data(data))
}
