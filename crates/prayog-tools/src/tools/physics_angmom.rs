//! Physics toolset, part 16: `phys_angmom`. Two modes. `skater`: a person on a frictionless turntable pulls two masses in from radius
//! `r1` to `r2`; `I = I0 + 2 m r^2`, `L = I w` is conserved, so `w2 = I1 w1 / I2` and `KE = L^2 / (2 I)` rises (work done by the puller).
//! Top view, the turning angle is the exact integral of `L / I(r(t))` of the piecewise-linear `r(t)` (see `crate::physics::angmom`),
//! driven by one tracker `<id>_t` (physical seconds); live readouts of I, w, L and KE. `inertia`: moment of inertia of a rod, disc, ring,
//! sphere or rectangle about the centre and about a parallel axis at distance `d` (`I = Icm + M d^2`), the axis slides out to `d` on a
//! body drawn with its axis marker, bars of I per axis, and (flat plates) the perpendicular-axis theorem `Iz = Ix + Iy`.
use super::build::n;
use super::physics::*;
use super::physics_look::{auto_look, hide_world_scale, is_25d, put_plate_rect};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::angmom::{self as am, Shape, Skater};
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

const C_I: &str = "#ffd166";
const C_W: &str = "#58c4dd";
const C_L: &str = "#81c784";
const C_KE: &str = "#ff8a65";
const C_AXIS: &str = "#ba68c8";
const C_PLAT: &str = "#4a5a85";
const C_PARA: &str = "#ff8a65";

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_angmom", "physics", 2, "Angular momentum and moment of inertia, two modes. `skater` (default): a person on a frictionless rotating stool pulls two masses `m` (or arms) in from radius `r1` to `r2` (platform and body `i0`, spin `w1` rad/s). I = i0 + 2 m r^2, L = I w is conserved, so w2 = I1 w1 / I2 and KE = L^2 / (2 I) rises by the work of the puller, KE2 / KE1 = I1 / I2. Animated top view (the angle is the exact integral of L / I(r(t))) with live readouts of I, w, L (constant) and KE. `inertia`: `shape` rod, disc, ring, sphere or rectangle with mass `m` and size (`length`, `radius`, `width`); the axis marker slides from the centre to the offset `d` and the bars show I_cm, I(d) = I_cm + M d^2 (parallel-axis theorem) and I at the edge (a rod about its end: M L^2 / 3 = M L^2 / 12 + M (L / 2)^2). Flat plates (disc, ring, rectangle) also show Ix, Iy and Iz = Ix + Iy (perpendicular-axis theorem). Returns the inertias, angular momentum and energies, timing and the map to the scene.", AngmomArgs, r#"{"id":"am","mode":"skater","m":2,"i0":1,"r1":0.8,"r2":0.2,"w1":2}"#, phys_angmom)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AngmomArgs {
    /// Id prefix (default `am`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `skater` (default) or `inertia`.
    pub mode: Option<String>,
    /// Mass in kg: each of the two held masses (skater, default 2) or the body (inertia, default 3).
    pub m: Option<f64>,
    /// Skater: moment of inertia of platform plus body without the masses in kg m^2 (default 1; 0 allowed).
    pub i0: Option<f64>,
    /// Skater: starting radius of the masses in m (default 0.8).
    pub r1: Option<f64>,
    /// Skater: final radius of the masses in m (default 0.2; different from r1).
    pub r2: Option<f64>,
    /// Skater: initial angular speed in rad/s (default 2; negative turns clockwise; not 0).
    pub w1: Option<f64>,
    /// Skater: physical seconds the pull lasts (default 2).
    pub pull_time: Option<f64>,
    /// Inertia: `rod`, `disc`, `ring`, `sphere` or `rectangle` (default `rod`).
    pub shape: Option<String>,
    /// Inertia: rod length or rectangle width in m (default 2).
    pub length: Option<f64>,
    /// Inertia: radius of a disc, ring or sphere in m (default 0.5... 1).
    pub radius: Option<f64>,
    /// Inertia: rectangle height in m (default 1).
    pub width: Option<f64>,
    /// Inertia: distance of the parallel axis from the centre in m (default: the edge, i.e. the rod end).
    pub d: Option<f64>,
    /// Inertia: show Ix, Iy and Iz = Ix + Iy for a flat plate (default true for disc, ring, rectangle; not for rod or sphere).
    pub perpendicular: Option<bool>,
    /// Drawing area `[x_min, y_min, x_max, y_max]` in world metres (default: inset in the world).
    pub rect: Option<[f64; 4]>,
    /// Drawing area `[width, height]` in metres, centred in the world (instead of `rect`).
    pub size: Option<[f64; 2]>,
    /// Look: `2.5d` (default; inherits the world's `style`) or `flat`.
    pub style: Option<String>,
    /// Seconds the motion lasts on screen (default 10 for the skater, 5 for the inertia axis).
    pub duration: Option<f64>,
    /// Fade every object this tool created out over 0.45 s, ending when the motion ends (default false).
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline); the motion starts 0.8 s later.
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
    /// Expressions: pixel offsets given as expression strings.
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
    fn text(&mut self, d: &mut Doc, name: &str, text: &str, at: [String; 2], size: f64, color: &str, align: &str, t: f64) -> Result<String> {
        let v = text_obj(&format!("{}_{name}", self.id), &self.wid.clone(), text, at, size, color, align);
        self.add(d, v, false, t, 0.8)
    }
    #[allow(clippy::too_many_arguments)]
    fn seg(&mut self, d: &mut Doc, name: &str, from: [String; 2], to: [String; 2], color: &str, width: f64, dash: bool, label: &str, t: f64) -> Result<String> {
        let mut v = seg_obj(&format!("{}_{name}", self.id), &self.wid.clone(), from, to, color, width, false);
        v["label"] = json!(label);
        if dash {
            v["dash"] = json!([8, 6]);
        }
        self.add(d, v, false, t, 0.8)
    }
    /// A polygon (outline, or filled when `fill` is a colour) from card-pixel points.
    #[allow(clippy::too_many_arguments)]
    fn poly(&mut self, d: &mut Doc, name: &str, label: &str, pts: Vec<[String; 2]>, color: &str, fill: Option<f64>, width: f64, dash: bool, t: f64) -> Result<String> {
        let mut v = json!({"id": format!("{}_{name}", self.id), "label": label, "type": "polygon", "on": self.wid, "closed": true, "color": color, "width": width, "points": pts});
        if let Some(op) = fill {
            v["fill"] = json!(color);
            v["fill_opacity"] = json!(op);
        }
        if dash {
            v["dash"] = json!([8, 6]);
        }
        self.add(d, v, true, t, 0.8)
    }
    #[allow(clippy::too_many_arguments)]
    fn dot(&mut self, d: &mut Doc, name: &str, label: &str, x: String, y: String, radius: f64, color: &str, t: f64) -> Result<String> {
        self.add(d, json!({"id": format!("{}_{name}", self.id), "label": label, "type": "point", "on": self.wid, "x": x, "y": y, "radius": radius, "color": color}), true, t, 0.8)
    }
}

fn circle_pts(card: &Card, cx: f64, cy: f64, r: f64) -> Vec<[String; 2]> {
    (0..64).map(|i| {
        let a = std::f64::consts::TAU * i as f64 / 64.0;
        card.pt(cx + r * a.cos(), cy + r * a.sin())
    }).collect()
}

fn phys_angmom(s: &mut Session, a: AngmomArgs) -> Result<Outcome> {
    let mode = a.mode.clone().unwrap_or_else(|| "skater".into());
    let skater = match mode.as_str() {
        "skater" => true,
        "inertia" => false,
        o => return Err(ToolError(format!("unknown mode `{o}`: use `skater` or `inertia`"))),
    };
    let (skater_only, inertia_only) = (
        [("i0", a.i0.is_some()), ("r1", a.r1.is_some()), ("r2", a.r2.is_some()), ("w1", a.w1.is_some()), ("pull_time", a.pull_time.is_some())],
        [("shape", a.shape.is_some()), ("length", a.length.is_some()), ("radius", a.radius.is_some()), ("width", a.width.is_some()), ("d", a.d.is_some()), ("perpendicular", a.perpendicular.is_some())],
    );
    for (k, set) in if skater { inertia_only.to_vec() } else { skater_only.to_vec() } {
        if set {
            return Err(ToolError(format!("`{k}` belongs to the {} mode, not `{mode}`", if skater { "inertia" } else { "skater" })));
        }
    }
    let id = a.id.clone().unwrap_or_else(|| "am".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let dur = fin(a.duration.unwrap_or(if skater { 10.0 } else { 5.0 }), "duration")?;
    check_pos(dur, "duration")?;
    let m = fin(a.m.unwrap_or(if skater { 2.0 } else { 3.0 }), "m")?;
    check_pos(m, "m")?;
    let mut data = json!({});
    let mut created: Vec<String> = vec![];
    let mut t_end_s = 0.0;
    let mut summary = String::new();
    // ---- the physics for each mode, before touching the scene
    let sk = if skater {
        let i0 = fin(a.i0.unwrap_or(1.0), "i0")?;
        if i0 < 0.0 {
            return Err(ToolError("i0 must be zero or positive".into()));
        }
        let (r1, r2) = (fin(a.r1.unwrap_or(0.8), "r1")?, fin(a.r2.unwrap_or(0.2), "r2")?);
        check_pos(r1, "r1")?;
        check_pos(r2, "r2")?;
        if (r1 - r2).abs() < 1e-9 {
            return Err(ToolError("r1 and r2 must differ: the masses have to be pulled in (or pushed out)".into()));
        }
        let w1 = fin(a.w1.unwrap_or(2.0), "w1")?;
        if w1 == 0.0 {
            return Err(ToolError("w1 must not be 0: with no spin there is no angular momentum to conserve".into()));
        }
        let tp = fin(a.pull_time.unwrap_or(2.0), "pull_time")?;
        check_pos(tp, "pull_time")?;
        let mut sk = Skater { i0, m, r1, r2, w1, t1: 0.0, tp, t3: 0.0 };
        sk.t1 = (6.0 / w1.abs()).clamp(0.5, 6.0);
        sk.t3 = (6.0 / sk.omega2().abs()).clamp(0.5, 6.0);
        Some(sk)
    } else {
        None
    };
    struct In {
        shape: Shape,
        name: String,
        a: f64,
        b: f64,
        d: f64,
        plate: bool,
    }
    let inn = if skater {
        None
    } else {
        let name = a.shape.clone().unwrap_or_else(|| "rod".into());
        let shape = Shape::parse(&name).ok_or_else(|| ToolError(format!("unknown shape `{name}`: use rod, disc, ring, sphere or rectangle")))?;
        let (len, rad, wid_b) = (fin(a.length.unwrap_or(2.0), "length")?, fin(a.radius.unwrap_or(1.0), "radius")?, fin(a.width.unwrap_or(1.0), "width")?);
        check_pos(len, "length")?;
        check_pos(rad, "radius")?;
        check_pos(wid_b, "width")?;
        let (sa, sb) = match shape {
            Shape::Rod => (len, 0.0),
            Shape::Rectangle => (len, wid_b),
            _ => (rad, 0.0),
        };
        let d = fin(a.d.unwrap_or(am::half_extent(shape, sa)), "d")?;
        if d.abs() > 4.0 * am::half_extent(shape, sa) {
            return Err(ToolError("d is far outside the body: keep |d| within four times the half size".into()));
        }
        if a.perpendicular == Some(true) && !shape.is_plate() {
            return Err(ToolError("`perpendicular` (Iz = Ix + Iy) needs a flat plate: disc, ring or rectangle".into()));
        }
        let plate = shape.is_plate() && a.perpendicular.unwrap_or(true);
        Some(In { shape, name, a: sa, b: sb, d, plate })
    };
    let tt = format!("{id}_t");
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let look = is_25d(&w, &a.style)?;
        let (xw, yh) = (w.x[1] - w.x[0], w.y[1] - w.y[0]);
        let start = default_start(d, a.start);
        let t0 = start + 0.8;
        t_end_s = t0 + dur + 0.5;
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
        let (px, pxx) = (|p: f64| p / w.sy, |p: f64| p / w.sx);
        let (rw, rh) = (rc[2] - rc[0], rc[3] - rc[1]);
        if rh < px(380.0) || rw < pxx(700.0) {
            return Err(ToolError("the drawing area is too small for the figure and the readouts: enlarge `rect` or `size`".into()));
        }
        hide_world_scale(d, &wid);
        let gx = pxx(14.0);
        let gy = px(14.0);
        let mut c = Ctx { id: id.clone(), wid: wid.clone(), created: vec![] };
        let mut cards: Vec<(&str, Card)> = vec![];
        let split = rc[0] + 0.58 * rw;
        let mk = |r: [f64; 4]| Card { r, sx: w.sx, sy: w.sy };
        if skater {
            let col = rc[0] + 0.58 * rw + gx / 2.0;
            let mid = rc[3] - 0.44 * rh;
            cards.push(("arena", mk([rc[0], rc[1], split - gx / 2.0, rc[3]])));
            cards.push(("live", mk([col, mid + gy / 2.0, rc[2], rc[3]])));
            cards.push(("summary", mk([col, rc[1], rc[2], mid - gy / 2.0])));
        } else {
            let mid = rc[1] + 0.42 * rh;
            cards.push(("figure", mk([rc[0], mid + gy / 2.0, split - gx / 2.0, rc[3]])));
            cards.push(("bars", mk([rc[0], rc[1], split - gx / 2.0, mid - gy / 2.0])));
            cards.push(("readout", mk([split + gx / 2.0, rc[1], rc[2], rc[3]])));
        }
        for (nm, cd) in &cards {
            let pid = format!("plate_{id}_{nm}");
            if look {
                put_plate_rect(d, &pid, &wid, &w, cd.r, start, &mut c.created)?;
            } else {
                let p = cd.r;
                let q = vec![[n(p[0]), n(p[1])], [n(p[2]), n(p[1])], [n(p[2]), n(p[3])], [n(p[0]), n(p[3])]];
                c.add(d, json!({"id": pid, "label": "panel", "type": "polygon", "on": wid, "closed": true, "color": C_MUTED, "width": 2, "points": q}), true, start, 0.8)?;
            }
        }
        let tr = format!("({tt})");
        let mut spheres: Vec<String> = vec![];
        let mut map = json!({});
        if let Some(sk) = sk {
            let (i1, i2) = (am::inertia(sk.i0, sk.m, sk.r1), am::inertia(sk.i0, sk.m, sk.r2));
            let (l, w2) = (sk.l(), sk.omega2());
            let (ke1, ke2) = (am::ke_of(l, i1), am::ke_of(l, i2));
            let total = sk.total();
            ensure_tracker(d, &tt, 0.0)?;
            tween(d, &tt, 0.0, total, t0, dur)?;
            let ar = cards[0].1;
            let (aw, ah) = (ar.w(), ar.h());
            let rp = 0.5 * (aw - 40.0).min(ah - 130.0);
            let rmax = sk.r1.max(sk.r2);
            let k = rp / (1.2 * rmax);
            let (cxp, cyp) = (aw / 2.0, ah / 2.0 - 8.0);
            let rmin = sk.r1.min(sk.r2);
            let rb = (0.12 * rp).min(0.45 * k * rmin);
            let mr = (8.0 + 3.0 * sk.m.sqrt()).min(18.0).min(0.3 * k * rmin);
            // schedules as expressions of the tracker
            let rexpr = format!("(({})+({})*clamp(({tr}-{})/{},0,1))", n(sk.r1), n(sk.r2 - sk.r1), n(sk.t1), n(sk.tp));
            let prim = |r: &str| -> String {
                if sk.i0 > 0.0 {
                    format!("atan(({r})*{})/{}", n((2.0 * sk.m / sk.i0).sqrt()), n((2.0 * sk.m * sk.i0).sqrt()))
                } else {
                    format!("(-1/(2*{}*({r})))", n(sk.m))
                }
            };
            let sl = (sk.r2 - sk.r1) / sk.tp;
            let th = format!(
                "(({})*min({tr},{})+({})*(({})-({}))+({})*max({tr}-{}-{},0))",
                n(sk.w1), n(sk.t1), n(l / sl), prim(&rexpr), n(match sk.i0 > 0.0 { true => (sk.r1 * (2.0 * sk.m / sk.i0).sqrt()).atan() / (2.0 * sk.m * sk.i0).sqrt(), false => -1.0 / (2.0 * sk.m * sk.r1) }), n(w2), n(sk.t1), n(sk.tp)
            );
            let iexpr = format!("({}+2*{}*{rexpr}*{rexpr})", n(sk.i0), n(sk.m));
            let wexpr = format!("({}/{iexpr})", n(l));
            c.text(d, "caption", "Top view: pulling the masses in", ar.pt(16.0, ah - 26.0), 17.0, C_TEXT, "left", start)?;
            c.text(d, "caption2", "L = I ω is conserved", ar.pt(16.0, ah - 50.0), 17.0, C_MUTED, "left", start)?;
            let slow = dur / total;
            // platform, rings at r1 and r2
            c.poly(d, "platform", "platform", circle_pts(&ar, cxp, cyp, 1.2 * rmax * k), C_PLAT, Some(0.35), 2.0, false, start)?;
            for (nm, r) in [("ring1", sk.r1), ("ring2", sk.r2)] {
                c.poly(d, nm, "circle of the masses", circle_pts(&ar, cxp, cyp, r * k), C_MUTED, None, 1.5, true, start)?;
            }
            c.text(d, "r1_lbl", &format!("outer ring: r1 = {} m", f2(sk.r1)), ar.pt(16.0, 38.0), 17.0, C_MUTED, "left", start)?;
            c.text(d, "r2_lbl", &format!("inner ring: r2 = {} m", f2(sk.r2)), ar.pt(16.0, 14.0), 17.0, C_MUTED, "left", start)?;
            // arm, masses, body, rim tick
            let xp = |rr: &str, off: f64, sgn: f64| format!("({cxp})+({sgn})*({k})*{rr}*cos({th}+{off})", cxp = n(cxp), sgn = n(sgn), k = n(k));
            let yp = |rr: &str, off: f64, sgn: f64| format!("({cyp})+({sgn})*({k})*{rr}*sin({th}+{off})", cyp = n(cyp), sgn = n(sgn), k = n(k));
            let m1 = ar.pe(&xp(&rexpr, 0.0, 1.0), &yp(&rexpr, 0.0, 1.0));
            let m2 = ar.pe(&xp(&rexpr, 0.0, -1.0), &yp(&rexpr, 0.0, -1.0));
            let mut arm = seg_obj(&format!("{id}_arm"), &wid, m1.clone(), m2.clone(), C_MUTED, 6.0, false);
            arm["label"] = json!("arms");
            c.add(d, arm, false, start, 0.8)?;
            let rim = 1.2 * rmax * k;
            let rim_pt = |f: f64| ar.pe(&format!("({})+({})*cos({th}+1.5708)", n(cxp), n(rim * f)), &format!("({})+({})*sin({th}+1.5708)", n(cyp), n(rim * f)));
            let mut tick = seg_obj(&format!("{id}_tick"), &wid, rim_pt(0.86), rim_pt(1.0), C_I, 5.0, false);
            tick["label"] = json!("mark on the platform");
            c.add(d, tick, false, start, 0.8)?;
            c.poly(d, "body", "person", circle_pts(&ar, cxp, cyp, rb), C_W, Some(0.9), 2.0, false, start)?;
            c.dot(d, "m1", "mass 1", m1[0].clone(), m1[1].clone(), mr, C_KE, start)?;
            c.dot(d, "m2", "mass 2", m2[0].clone(), m2[1].clone(), mr, C_KE, start)?;
            // live readouts
            let live = [
                (format!("I = {{{iexpr}:.2f}} kg m²"), C_I),
                (format!("ω = {{{wexpr}:.2f}} rad/s"), C_W),
                (format!("L = I ω = {{{iexpr}*{wexpr}:.2f}} kg m²/s"), C_L),
                (format!("KE = L²/(2I) = {{{}*{wexpr}*{wexpr}/2:.2f}} J", iexpr), C_KE),
                (format!("KE/KE1 = {{{iexpr}*{wexpr}*{wexpr}/{}:.2f}}", n(2.0 * ke1)), C_KE),
            ];
            let lr = cards[1].1;
            c.text(d, "live_title", "Live", lr.pt(16.0, lr.h() - 28.0), 17.0, C_MUTED, "left", start)?;
            for (i, (t, col)) in live.iter().enumerate() {
                crate::tools::text::check_template(d, t).map_err(|e| ToolError(format!("internal readout template: {}", e.0)))?;
                c.text(d, &format!("live{}", i + 1), t, lr.pt(16.0, lr.h() - 60.0 - 26.0 * i as f64), 17.0, col, "left", start)?;
            }
            let sr = cards[2].1;
            let sum = [
                ("Before to after".to_string(), C_MUTED),
                (format!("I: {} kg m² to {} kg m²", f2(i1), f2(i2)), C_I),
                (format!("ω: {} rad/s to {} rad/s", f2(sk.w1), f2(w2)), C_W),
                (format!("L = {} kg m²/s kept", f2(l)), C_L),
                (format!("KE: {} J to {} J", f2(ke1), f2(ke2)), C_KE),
                ("KE2 / KE1 = I1 / I2".to_string(), C_KE),
                (format!("work = {} J", f2(ke2 - ke1)), C_KE),
                (if slow > 1.2 { format!("{} s of motion in {} s", f2(total), f2(dur)) } else { String::new() }, C_MUTED),
            ];
            for (i, (t, col)) in sum.iter().enumerate().filter(|(_, (t, _))| !t.is_empty()) {
                let y = sr.h() - 28.0 - if i == 0 { 0.0 } else { 32.0 + 26.0 * (i - 1) as f64 };
                c.text(d, &format!("sum{}", i + 1), t, sr.pt(16.0, y), 17.0, col, "left", start)?;
            }
            map = json!({"cx": ar.r[0] + cxp / w.sx, "cy": ar.r[1] + cyp / w.sy, "k_px_per_m": k, "sx": w.sx, "sy": w.sy});
            data = json!({"mode": "skater", "m": sk.m, "i0": sk.i0, "r1": sk.r1, "r2": sk.r2, "w1": sk.w1, "w2": w2,
                "I1": i1, "I2": i2, "L": l, "L_before": am::l_of(i1, sk.w1), "L_after": am::l_of(i2, w2),
                "ke1": ke1, "ke2": ke2, "ke_ratio": ke2 / ke1, "inertia_ratio": i1 / i2, "work": ke2 - ke1,
                "t_hold1": sk.t1, "t_pull": sk.tp, "t_hold2": sk.t3, "t_end": total, "angle_end": sk.angle_at(total),
                "slow_motion": slow, "angle_expr": th, "r_expr": rexpr});
            summary = format!("skater `{id}`: I {} to {} kg m², ω {} to {} rad/s, L = {} kg m²/s kept, KE {} J to {} J", f2(i1), f2(i2), f2(sk.w1), f2(w2), f2(l), f2(ke1), f2(ke2));
        } else if let Some(g) = &inn {
            ensure_tracker(d, &tt, 0.0)?;
            tween(d, &tt, 0.0, 1.0, t0, dur)?;
            let (shape, ma, mb, dd) = (g.shape, g.a, g.b, g.d);
            let icm = am::i_cm(shape, m, ma, mb);
            let he = am::half_extent(shape, ma);
            let iedge = am::parallel(icm, m, he);
            let id_ = am::parallel(icm, m, dd);
            let fr = cards[0].1;
            let (fw, fh) = (fr.w(), fr.h());
            let (ext_x, ext_y) = match shape {
                Shape::Rod => (ma, 0.12 * ma),
                Shape::Rectangle => (ma, mb),
                _ => (2.0 * ma, 2.0 * ma),
            };
            let reach = he.max(dd.abs());
            let k = ((fw - 120.0) / (2.0 * reach.max(he)).max(ext_x)).min((fh - 130.0) / ext_y.max(1e-9)).min(1e9);
            let (cxp, cyp) = (fw / 2.0, fh / 2.0 - 6.0);
            let body_col = C_W;
            let nm_cap = match shape {
                Shape::Rod => format!("Rod, M = {} kg, L = {} m", f2(m), f2(ma)),
                Shape::Disc => format!("Disc, M = {} kg, R = {} m", f2(m), f2(ma)),
                Shape::Ring => format!("Ring, M = {} kg, R = {} m", f2(m), f2(ma)),
                Shape::Sphere => format!("Solid sphere, M = {} kg, R = {} m", f2(m), f2(ma)),
                Shape::Rectangle => format!("Rectangle, M = {} kg, {} m by {} m", f2(m), f2(ma), f2(mb)),
            };
            c.text(d, "caption", &nm_cap, fr.pt(16.0, fh - 28.0), 17.0, C_TEXT, "left", start)?;
            c.text(d, "caption2", "axis perpendicular to the page", fr.pt(16.0, fh - 52.0), 17.0, C_MUTED, "left", start)?;
            match shape {
                Shape::Rod => {
                    let (hx, hy) = (0.5 * ma * k, 8.0);
                    c.poly(d, "body", "rod", vec![fr.pt(cxp - hx, cyp - hy), fr.pt(cxp + hx, cyp - hy), fr.pt(cxp + hx, cyp + hy), fr.pt(cxp - hx, cyp + hy)], body_col, Some(0.8), 2.0, false, start)?;
                }
                Shape::Rectangle => {
                    let (hx, hy) = (0.5 * ma * k, 0.5 * mb * k);
                    c.poly(d, "body", "rectangle", vec![fr.pt(cxp - hx, cyp - hy), fr.pt(cxp + hx, cyp - hy), fr.pt(cxp + hx, cyp + hy), fr.pt(cxp - hx, cyp + hy)], body_col, Some(0.45), 3.0, false, start)?;
                }
                Shape::Disc => {
                    c.poly(d, "body", "disc", circle_pts(&fr, cxp, cyp, ma * k), body_col, Some(0.45), 3.0, false, start)?;
                }
                Shape::Ring => {
                    c.poly(d, "body", "ring", circle_pts(&fr, cxp, cyp, ma * k), body_col, None, 8.0, false, start)?;
                }
                Shape::Sphere => {
                    let bid = c.poly(d, "body", "solid sphere", circle_pts(&fr, cxp, cyp, ma * k), body_col, Some(1.0), 2.0, false, start)?;
                    spheres.push(bid);
                }
            }
            // centre of mass cross
            c.seg(d, "cm_a", fr.pt(cxp - 7.0, cyp - 7.0), fr.pt(cxp + 7.0, cyp + 7.0), C_TEXT, 2.5, false, "centre of mass", start)?;
            c.seg(d, "cm_b", fr.pt(cxp - 7.0, cyp + 7.0), fr.pt(cxp + 7.0, cyp - 7.0), C_TEXT, 2.5, false, "centre of mass", start)?;
            c.text(d, "cm_lbl", "CM", fr.pt(cxp - 20.0, cyp - 24.0), 17.0, C_TEXT, "center", start)?;
            // the axis slides from the centre to d
            let sdn = format!("clamp({tr}/0.7,0,1)");
            let ax = format!("({})+({})*{k}*{sdn}", n(cxp), n(dd), k = n(k));
            let p_at = |dx: f64, dy: f64| fr.pe(&format!("{ax}+({})", n(dx)), &format!("({})+({})", n(cyp), n(dy)));
            let ring_pts: Vec<[String; 2]> = (0..24).map(|i| {
                let t = std::f64::consts::TAU * i as f64 / 24.0;
                p_at(12.0 * t.cos(), 12.0 * t.sin())
            }).collect();
            let mut axr = json!({"id": format!("{id}_axis_ring"), "label": "axis", "type": "polygon", "on": wid, "closed": true, "color": C_AXIS, "width": 4, "points": ring_pts});
            axr["fill"] = json!(C_AXIS);
            axr["fill_opacity"] = json!(0.25);
            c.add(d, axr, true, start, 0.8)?;
            let axp = p_at(0.0, 0.0);
            c.dot(d, "axis_dot", "axis", axp[0].clone(), axp[1].clone(), 4.0, C_AXIS, start)?;
            let lb = p_at(0.0, 32.0);
            c.text(d, "axis_lbl", "axis", lb, 17.0, C_AXIS, "center", start)?;
            // dimension line d below the body
            let dy = -(0.5 * ext_y * k + 26.0);
            let dl_to = fr.pe(&ax, &n(cyp + dy));
            c.seg(d, "d_line", fr.pt(cxp, cyp + dy), dl_to.clone(), C_PARA, 3.0, false, "distance d", start)?;
            let dlab = fr.pe(&format!("({})+({})*{k}*{sdn}/2", n(cxp), n(dd), k = n(k)), &n(cyp + dy - 18.0));
            c.text(d, "d_lbl", &format!("d = {} m", f2(dd)), dlab, 17.0, C_PARA, "center", start)?;
            // bars card
            let br = cards[1].1;
            let (bw, bh) = (br.w(), br.h());
            let imax = iedge.max(id_).max(icm);
            let (x0, x1) = (150.0, bw - 150.0);
            let kb = (x1 - x0) / imax;
            let edge_name = if shape == Shape::Rod { "I_end" } else { "I_edge" };
            let row_y = |i: usize| bh - 64.0 - 44.0 * i as f64;
            c.text(d, "bars_title", "I about parallel axes", br.pt(16.0, bh - 26.0), 17.0, C_MUTED, "left", start)?;
            // I_cm
            c.text(d, "bar_cm_lbl", "I_cm", br.pt(x0 - 12.0, row_y(0)), 17.0, C_W, "right", start)?;
            c.seg(d, "bar_cm", br.pt(x0, row_y(0)), br.pt(x0 + icm * kb, row_y(0)), C_W, 16.0, false, "I about the centre", start)?;
            c.text(d, "bar_cm_val", &format!("{} kg m²", f2(icm)), br.pt(x0 + icm * kb + 12.0, row_y(0)), 17.0, C_W, "left", start)?;
            // I(d), stacked: I_cm then M d^2 (live)
            let dsq = format!("({})*{sdn}*{sdn}", n(m * dd * dd));
            c.text(d, "bar_d_lbl", "I(d)", br.pt(x0 - 12.0, row_y(1)), 17.0, C_PARA, "right", start)?;
            c.seg(d, "bar_d_cm", br.pt(x0, row_y(1)), br.pt(x0 + icm * kb, row_y(1)), C_W, 16.0, false, "I_cm part", start)?;
            let from = br.pt(x0 + icm * kb, row_y(1));
            let ty = n(br.r[1] + row_y(1) / br.sy);
            let to = [format!("({})+({}+({})*({dsq}))/{}", n(br.r[0]), n(x0 + icm * kb), n(kb), n(br.sx)), ty];
            c.seg(d, "bar_d_par", from, to, C_PARA, 16.0, false, "M d² part", start)?;
            let live_val = format!("I(d) = {{{}+{dsq}:.2f}} kg m²", n(icm));
            crate::tools::text::check_template(d, &live_val).map_err(|e| ToolError(format!("internal readout template: {}", e.0)))?;
            let vx = x0 + icm.max(id_) * kb + 12.0;
            c.text(d, "bar_d_val", &live_val, br.pt(vx, row_y(1)), 17.0, C_PARA, "left", start)?;
            // I at the edge
            c.text(d, "bar_edge_lbl", edge_name, br.pt(x0 - 12.0, row_y(2)), 17.0, C_L, "right", start)?;
            c.seg(d, "bar_edge", br.pt(x0, row_y(2)), br.pt(x0 + iedge * kb, row_y(2)), C_L, 16.0, false, "I about the edge", start)?;
            c.text(d, "bar_edge_val", &format!("{} kg m²", f2(iedge)), br.pt(x0 + iedge * kb + 12.0, row_y(2)), 17.0, C_L, "left", start)?;
            // readouts
            let rr = cards[2].1;
            let formula = match shape {
                Shape::Rod => "I_cm = M L²/12",
                Shape::Disc => "I_cm = M R²/2",
                Shape::Ring => "I_cm = M R²",
                Shape::Sphere => "I_cm = (2/5) M R²",
                Shape::Rectangle => "I_cm = M (a² + b²)/12",
            };
            let mut lines: Vec<(String, &str)> = vec![
                (formula.to_string(), C_TEXT),
                (format!("= {} kg m²", f2(icm)), C_W),
                ("parallel axes: I = I_cm + M d²".to_string(), C_MUTED),
                (format!("M d² = {} kg m²", f2(m * dd * dd)), C_PARA),
                (format!("I(d) = {} kg m²", f2(id_)), C_PARA),
                (format!("{edge_name} = {} kg m²", f2(iedge)), C_L),
            ];
            if shape == Shape::Rod {
                lines.push(("M L²/3 = M L²/12 + M (L/2)²".to_string(), C_L));
            }
            let pa = if g.plate { am::plate_axes(shape, m, ma, mb) } else { None };
            if let Some((ix, iy, iz)) = pa {
                lines.push(("flat plate: Iz = Ix + Iy".to_string(), C_MUTED));
                lines.push((format!("Ix = {} kg m², Iy = {} kg m²", f2(ix), f2(iy)), C_AXIS));
                lines.push((format!("Iz = {} kg m²", f2(iz)), C_AXIS));
            }
            for (i, (t, col)) in lines.iter().enumerate() {
                c.text(d, &format!("readout{}", i + 1), t, rr.pt(16.0, rr.h() - 34.0 - 28.0 * i as f64), 17.0, col, "left", start)?;
            }
            map = json!({"cx": fr.r[0] + cxp / w.sx, "cy": fr.r[1] + cyp / w.sy, "k_px_per_m": k, "sx": w.sx, "sy": w.sy});
            let mut dj = json!({"mode": "inertia", "shape": g.name, "m": m, "a": ma, "b": mb, "d": dd, "d_edge": he,
                "i_cm": icm, "i_d": id_, "i_edge": iedge, "md2": m * dd * dd, "parallel_ok": ((id_ - icm) - m * dd * dd).abs() < 1e-12 * (1.0 + id_),
                "slide_fraction_time": 0.7});
            if shape == Shape::Rod {
                dj["i_end"] = json!(iedge);
            }
            if let Some((ix, iy, iz)) = pa {
                dj["ix"] = json!(ix);
                dj["iy"] = json!(iy);
                dj["iz"] = json!(iz);
                dj["perpendicular_ok"] = json!((iz - ix - iy).abs() < 1e-12 * (1.0 + iz));
            }
            data = dj;
            summary = format!("moment of inertia of a {} `{id}`: I_cm = {} kg m², I(d = {} m) = {} kg m², I_edge = {} kg m²", g.name, f2(icm), f2(dd), f2(id_), f2(iedge));
        } else {
            unreachable!();
        }
        data["tracker"] = json!(tt);
        data["map"] = map;
        data["duration"] = json!(dur);
        data["start"] = json!(start);
        data["motion_starts"] = json!(r3(t0));
        data["motion_end"] = json!(r3(t_end_s));
        data["end"] = json!(r3(t_end_s));
        if look {
            let sp: Vec<&str> = spheres.iter().map(String::as_str).collect();
            auto_look(d, &c.created, &sp);
        }
        created = c.created.clone();
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, t_end_s);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    let _ = t_end_s;
    Ok(Outcome::new(summary).created(created).data(data))
}
