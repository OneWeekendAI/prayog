//! Physics toolset, part 18: `phys_sound`. `mode: "pipe"` draws an air column (open-open or closed-open) with the standing
//! displacement wave of harmonic `n` (or up to three stacked harmonics), nodes N and antinodes A marked at their positions and an
//! `f_n` readout per tube. `mode: "intensity"` draws a point source with concentric rings, the level-versus-distance graph, a
//! dB meter bar per distance and the readouts (I, beta = 10 log10(I / I0), the inverse-square law). Closed forms in
//! `crate::physics::sound`. Static pictures (no tracker).
use super::build::n;
use super::physics::*;
use super::physics_look::{CARD_TITLE_DROP, auto_look, hide_world_scale, is_25d, put_plate_rect};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::sound as sd;
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

const ROW_COL: [&str; 3] = ["#58c4dd", "#ff8a65", "#81c784"];
const C_NODE: &str = "#ff6b6b";
const C_ANTI: &str = "#ffd166";
const C_WALL: &str = "#ffb74d";
const C_R1: &str = "#58c4dd";
const C_R2: &str = "#ff8a65";
const C_FAINT: &str = "#7d8aa8";

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_sound", "physics", 2, "Sound, two modes. `mode: \"pipe\"` (default): an air column of length `l` (m) with speed of sound `v` (m/s, default 343). `kind: \"open\"` (open at both ends, f_n = n v / (2 L), n = 1, 2, 3, ...) or `kind: \"closed\"` (closed at one end, f_n = n v / (4 L), n = 1, 3, 5, ...; even n is refused). The tube is drawn with the standing displacement wave of harmonic `n` (`show`: a list of up to 3 harmonics for stacked tubes), displacement nodes N (red) and antinodes A (yellow) marked and labelled at their positions (open ends are antinodes, a closed end is a node), and per tube the readout n, f_n and the wavelength. `mode: \"intensity\"`: sound level beta = 10 log10(I / I0) dB with I0 = 1e-12 W/m^2. Give `intensity_w_m2` or `level_db` at the distance `r` (m, default 1) and a second distance `r2` (default 2 r; at least 1.25 times apart): a point source with concentric rings (I falls as 1/r^2), the level-versus-distance graph with both distances marked, a dB meter bar for each distance and readouts (I1, I2, beta1, beta2, change = -20 log10(r2/r1) dB). Static pictures. Returns the frequencies or the levels and the map to the scene.", SoundArgs, r#"{"id":"snd","mode":"pipe","kind":"closed","l":0.5,"show":[1,3,5]}"#, phys_sound)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SoundArgs {
    /// Id prefix (default `snd`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `pipe` (default; air column harmonics) or `intensity` (sound level and distance).
    pub mode: Option<String>,
    /// Pipe: `open` (open at both ends, default) or `closed` (one end closed).
    pub kind: Option<String>,
    /// Pipe: length L of the tube in m (default 1; positive).
    pub l: Option<f64>,
    /// Pipe: speed of sound in m/s (default 343; positive).
    pub v: Option<f64>,
    /// Pipe: harmonic number n (default 1; open: 1 to 12; closed: odd, 1 to 11).
    pub n: Option<u32>,
    /// Pipe: harmonics to show as stacked tubes (1 to 3 entries; replaces `n`).
    pub show: Option<Vec<u32>>,
    /// Intensity: sound intensity I at distance `r` in W/m^2 (positive; give this or `level_db`; default 1e-6).
    pub intensity_w_m2: Option<f64>,
    /// Intensity: sound level at distance `r` in dB (0 to 200; give this or `intensity_w_m2`).
    pub level_db: Option<f64>,
    /// Intensity: the first distance r1 from the source in m (default 1).
    pub r: Option<f64>,
    /// Intensity: the second distance r2 in m (default 2 r; at least 1.25 times apart from r).
    pub r2: Option<f64>,
    /// Drawing area `[x_min, y_min, x_max, y_max]` in world metres (default: inset in the world).
    pub rect: Option<[f64; 4]>,
    /// Drawing area `[width, height]` in metres, centred in the world (instead of `rect`).
    pub size: Option<[f64; 2]>,
    /// Look: `2.5d` (default; inherits the world's `style`) or `flat`.
    pub style: Option<String>,
    /// Fade every object this tool created out over 0.45 s after it is shown (default false).
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline).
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
fn f1(v: f64) -> String {
    let s = format!("{v:.1}");
    if s == "-0.0" {
        "0.0".into()
    } else {
        s
    }
}
/// A number trimmed of trailing zeros, for axis ticks and short labels.
fn trim(v: f64) -> String {
    let s = format!("{v:.3}");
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
    /// Text at a given base size (the default is 17).
    #[allow(clippy::too_many_arguments)]
    fn text_s(&mut self, d: &mut Doc, name: &str, text: &str, at: [String; 2], color: &str, align: &str, size: f64, t: f64) -> Result<String> {
        let v = text_obj(&format!("{}_{name}", self.id), &self.wid.clone(), text, at, size.max(17.0), color, align);
        self.add(d, v, false, t, 0.8)
    }
    /// A title: prose, exempt from the unit check.
    #[allow(clippy::too_many_arguments)]
    fn title(&mut self, d: &mut Doc, name: &str, text: &str, at: [String; 2], t: f64) -> Result<String> {
        let mut v = text_obj(&format!("{}_{name}", self.id), &self.wid.clone(), text, at, 17.0, C_TEXT, "left");
        v["role"] = json!("title");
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
    fn line(&mut self, d: &mut Doc, name: &str, label: &str, pts: Vec<[String; 2]>, color: &str, width: f64, t: f64) -> Result<String> {
        let v = json!({"id": format!("{}_{name}", self.id), "label": label, "type": "polyline", "on": self.wid, "closed": false, "color": color, "width": width, "points": pts});
        self.add(d, v, false, t, 0.8)
    }
    /// A closed polygon, optionally filled.
    #[allow(clippy::too_many_arguments)]
    fn poly(&mut self, d: &mut Doc, name: &str, label: &str, pts: Vec<[String; 2]>, color: &str, width: f64, fill: Option<f64>, t: f64) -> Result<String> {
        let mut v = json!({"id": format!("{}_{name}", self.id), "label": label, "type": "polygon", "on": self.wid, "closed": true, "color": color, "width": width, "points": pts});
        if let Some(o) = fill {
            v["fill"] = json!(color);
            v["fill_opacity"] = json!(o);
        }
        self.add(d, v, false, t, 0.8)
    }
    #[allow(clippy::too_many_arguments)]
    fn dot(&mut self, d: &mut Doc, name: &str, label: &str, at: [String; 2], radius: f64, color: &str, t: f64) -> Result<String> {
        self.add(d, json!({"id": format!("{}_{name}", self.id), "label": label, "type": "point", "on": self.wid, "x": at[0], "y": at[1], "radius": radius, "color": color}), true, t, 0.8)
    }
}

/// The drawing rectangle in world metres (checked against the world and a minimum pixel size).
fn drawing_rect(a: &SoundArgs, w: &World) -> Result<[f64; 4]> {
    let (xw, yh) = (w.x[1] - w.x[0], w.y[1] - w.y[0]);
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
    let (rw, rh) = ((rc[2] - rc[0]) * w.sx, (rc[3] - rc[1]) * w.sy);
    if rw < 780.0 || rh < 430.0 {
        return Err(ToolError(format!("the drawing area ({} by {} px) is too small for the picture and the readouts (needs at least 780 by 430 px): enlarge `rect` or `size`", rw.round(), rh.round())));
    }
    Ok(rc)
}

/// One panel: a lit plate in 2.5D, a plain outline when flat.
fn panel(c: &mut Ctx, d: &mut Doc, w: &World, look: bool, name: &str, r: [f64; 4], start: f64) -> Result<()> {
    let pid = format!("plate_{}_{name}", c.id);
    if look {
        put_plate_rect(d, &pid, &c.wid.clone(), w, r, start, &mut c.created)
    } else {
        let q = vec![[n(r[0]), n(r[1])], [n(r[2]), n(r[1])], [n(r[2]), n(r[3])], [n(r[0]), n(r[3])]];
        c.add(d, json!({"id": pid, "label": "panel", "type": "polygon", "on": c.wid, "closed": true, "color": C_MUTED, "width": 2, "points": q}), true, start, 0.8).map(|_| ())
    }
}

fn phys_sound(s: &mut Session, a: SoundArgs) -> Result<Outcome> {
    let mode = a.mode.clone().unwrap_or_else(|| "pipe".into()).to_lowercase();
    match mode.as_str() {
        "pipe" => pipe(s, a),
        "intensity" => intensity(s, a),
        other => Err(ToolError(format!("unknown mode `{other}` (`pipe` or `intensity`)"))),
    }
}

/// Reject arguments that belong to the other mode.
fn only(a: &SoundArgs, mode: &str) -> Result<()> {
    let stray: Vec<&str> = if mode == "pipe" {
        [("intensity_w_m2", a.intensity_w_m2.is_some()), ("level_db", a.level_db.is_some()), ("r", a.r.is_some()), ("r2", a.r2.is_some())].iter().filter(|x| x.1).map(|x| x.0).collect()
    } else {
        [("kind", a.kind.is_some()), ("l", a.l.is_some()), ("v", a.v.is_some()), ("n", a.n.is_some()), ("show", a.show.is_some())].iter().filter(|x| x.1).map(|x| x.0).collect()
    };
    if stray.is_empty() {
        Ok(())
    } else {
        Err(ToolError(format!("`{}` {} not used in mode `{mode}`", stray.join("`, `"), if stray.len() == 1 { "is" } else { "are" })))
    }
}

fn pipe(s: &mut Session, a: SoundArgs) -> Result<Outcome> {
    only(&a, "pipe")?;
    let id = a.id.clone().unwrap_or_else(|| "snd".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let kind = match a.kind.as_deref().map(str::to_lowercase).as_deref() {
        None | Some("open") => sd::Pipe::Open,
        Some("closed") => sd::Pipe::Closed,
        Some(o) => return Err(ToolError(format!("unknown kind `{o}` (`open` or `closed`)"))),
    };
    let closed = kind == sd::Pipe::Closed;
    let l = fin(a.l.unwrap_or(1.0), "l")?;
    check_pos(l, "l")?;
    let v = fin(a.v.unwrap_or(343.0), "v")?;
    check_pos(v, "v")?;
    let hs: Vec<u32> = match (&a.show, a.n) {
        (Some(_), Some(_)) => return Err(ToolError("give `n` or `show`, not both".into())),
        (Some(l), None) => l.clone(),
        (None, n) => vec![n.unwrap_or(1)],
    };
    if hs.is_empty() || hs.len() > 3 {
        return Err(ToolError(format!("`show` takes 1 to 3 harmonics, got {}", hs.len())));
    }
    let nmax = if closed { 11 } else { 12 };
    for &h in &hs {
        if !sd::harmonic_ok(kind, h) {
            return Err(ToolError(if h == 0 { "harmonic n must be at least 1".to_string() } else { format!("a pipe closed at one end has only odd harmonics (n = 1, 3, 5, ...): n = {h} is not allowed") }));
        }
        if h > nmax {
            return Err(ToolError(format!("n = {h} is too high to draw labelled nodes (at most {nmax} for this pipe)")));
        }
    }
    let mut hs = hs;
    hs.sort_unstable();
    hs.dedup();
    let mut data = json!({});
    let mut created: Vec<String> = vec![];
    let mut t_end_s = 0.0;
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let look = is_25d(&w, &a.style)?;
        let start = default_start(d, a.start);
        t_end_s = start + 1.4;
        let rc = drawing_rect(&a, &w)?;
        hide_world_scale(d, &wid);
        let mut c = Ctx { id: id.clone(), wid: wid.clone(), created: vec![] };
        let card = Card { r: rc, sx: w.sx, sy: w.sy };
        panel(&mut c, d, &w, look, "card", rc, start)?;
        let (cw, ch) = (card.w(), card.h());
        let name = if closed { "Closed pipe" } else { "Open pipe" };
        let formula = if closed { "f_n = n v / 4L, odd n only" } else { "f_n = n v / 2L, any whole n" };
        c.title(d, "title", &format!("{name}: {formula}"), card.pt(16.0, ch - CARD_TITLE_DROP), start)?;
        let (tx0, tx1) = (84.0, cw - 330.0);
        let tl = tx1 - tx0;
        let k = hs.len();
        let (top, bottom) = (ch - 50.0, 46.0);
        let rowh = (top - bottom) / k as f64;
        let th = ((rowh - 58.0) / 2.0).clamp(14.0, if k == 1 { 80.0 } else { 56.0 });
        let amp = 0.85 * th;
        let xp = |x: f64| tx0 + tl * x / l;
        let mut rows = vec![];
        for (i, &h) in hs.iter().enumerate() {
            let yc = top - rowh * (i as f64 + 0.5);
            let col = ROW_COL[i % 3];
            let f = sd::f_n(kind, h, l, v);
            let lam = sd::wavelength(kind, h, l);
            let tag = format!("h{h}");
            // the tube
            let q = vec![card.pt(tx0, yc - th), card.pt(tx1, yc - th), card.pt(tx1, yc + th), card.pt(tx0, yc + th)];
            c.poly(d, &format!("{tag}_tube"), "air column", q, C_MUTED, 3.0, Some(0.14), start)?;
            if closed {
                c.seg(d, &format!("{tag}_wall"), card.pt(tx0, yc - th - 4.0), card.pt(tx0, yc + th + 4.0), C_WALL, 9.0, false, false, "closed end", start)?;
                c.text_s(d, &format!("{tag}_end0"), "closed", card.pt(tx0 - 14.0, yc), C_WALL, "right", 13.0, start)?;
                c.text_s(d, &format!("{tag}_end1"), "open", card.pt(tx1 + 12.0, yc), C_MUTED, "left", 13.0, start)?;
            } else {
                c.text_s(d, &format!("{tag}_end0"), "open", card.pt(tx0 - 14.0, yc), C_MUTED, "right", 13.0, start)?;
                c.text_s(d, &format!("{tag}_end1"), "open", card.pt(tx1 + 12.0, yc), C_MUTED, "left", 13.0, start)?;
            }
            // the standing wave: s(x) and its mirror image
            let ns = (60 * h as usize + 80).clamp(120, 800);
            let xs: Vec<f64> = (0..=ns).map(|j| l * j as f64 / ns as f64).collect();
            let up: Vec<[String; 2]> = xs.iter().map(|&x| card.pt(xp(x), yc + amp * sd::displacement(kind, h, l, x))).collect();
            let dn: Vec<[String; 2]> = xs.iter().map(|&x| card.pt(xp(x), yc - amp * sd::displacement(kind, h, l, x))).collect();
            c.line(d, &format!("{tag}_wave"), "standing wave", up, col, 4.0, start)?;
            c.line(d, &format!("{tag}_wave2"), "standing wave (half a period later)", dn, col, 4.0, start)?;
            c.seg(d, &format!("{tag}_axis"), card.pt(tx0, yc), card.pt(tx1, yc), C_MUTED, 1.0, true, false, "tube axis", start)?;
            // nodes N and antinodes A at their positions
            let (nd, an) = (sd::nodes(kind, h, l), sd::antinodes(kind, h, l));
            for (j, &x) in nd.iter().enumerate() {
                c.dot(d, &format!("{tag}_n{j}"), "node", card.pt(xp(x), yc), 7.0, C_NODE, start)?;
                c.text_s(d, &format!("{tag}_n{j}_lbl"), "N", card.pt(xp(x), yc - th - 16.0), C_NODE, "center", 15.0, start)?;
            }
            for (j, &x) in an.iter().enumerate() {
                c.dot(d, &format!("{tag}_a{j}"), "antinode", card.pt(xp(x), yc + amp * sd::displacement(kind, h, l, x)), 7.0, C_ANTI, start)?;
                c.text_s(d, &format!("{tag}_a{j}_lbl"), "A", card.pt(xp(x), yc + th + 16.0), C_ANTI, "center", 15.0, start)?;
            }
            // readouts
            let rx = tx1 + 92.0;
            let head = if h == 1 { format!("n = {h} (fundamental)") } else { format!("n = {h}") };
            c.text(d, &format!("{tag}_rd1"), &head, card.pt(rx, yc + 26.0), col, "left", start)?;
            c.text(d, &format!("{tag}_rd2"), &format!("f = {} Hz", f1(f)), card.pt(rx, yc), C_TEXT, "left", start)?;
            c.text(d, &format!("{tag}_rd3"), &format!("λ = {} m", f2(lam)), card.pt(rx, yc - 26.0), C_MUTED, "left", start)?;
            rows.push(json!({"n": h, "f_hz": f, "wavelength_m": lam, "nodes_m": nd, "antinodes_m": an, "centre_y": rc[1] + yc / w.sy}));
        }
        // length marker
        let yl = 24.0;
        let mid = (tx0 + tx1) / 2.0;
        c.seg(d, "len_l", card.pt(mid - 150.0, yl), card.pt(tx0, yl), C_TEXT, 2.0, false, false, "length", start)?;
        c.seg(d, "len_r", card.pt(mid + 150.0, yl), card.pt(tx1, yl), C_TEXT, 2.0, false, false, "length", start)?;
        for (nm, x) in [("len_c0", tx0), ("len_c1", tx1)] {
            c.seg(d, nm, card.pt(x, yl - 9.0), card.pt(x, yl + 9.0), C_TEXT, 2.0, false, false, "end of the length", start)?;
        }
        c.text_s(d, "len_lbl", &format!("L = {} m, v = {} m/s", trim(l), trim(v)), card.pt(mid, yl), C_TEXT, "center", 14.0, start)?;
        data = json!({"mode": "pipe", "kind": if closed { "closed" } else { "open" }, "l": l, "v": v, "harmonics": rows,
            "tube_x": [rc[0] + tx0 / w.sx, rc[0] + tx1 / w.sx], "map": {"sx": w.sx, "sy": w.sy},
            "start": start, "motion_starts": r3(start), "motion_end": r3(t_end_s), "end": r3(t_end_s)});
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
    let list: Vec<String> = hs.iter().map(|&h| format!("f{h} = {} Hz", f1(sd::f_n(kind, h, l, v)))).collect();
    let summary = format!("{} pipe `{id}`: L = {} m, v = {} m/s, {}", if closed { "closed" } else { "open" }, trim(l), trim(v), list.join(", "));
    Ok(Outcome::new(summary).created(created).data(data))
}

/// Set a text field (`role`, `label`) of the object `id`.
fn setf(d: &mut Doc, id: &str, key: &str, val: &str) {
    if let Some(o) = d.objects_mut().iter_mut().find(|o| o["id"] == id) {
        o[key] = json!(val);
    }
}

/// A number in scientific notation for intensities, such as `1.00e-6`.
fn sci(v: f64) -> String {
    format!("{v:.2e}")
}

fn intensity(s: &mut Session, a: SoundArgs) -> Result<Outcome> {
    only(&a, "intensity")?;
    let id = a.id.clone().unwrap_or_else(|| "snd".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let r1 = fin(a.r.unwrap_or(1.0), "r")?;
    check_pos(r1, "r")?;
    let r2 = fin(a.r2.unwrap_or(2.0 * r1), "r2")?;
    check_pos(r2, "r2")?;
    let ratio = r1.max(r2) / r1.min(r2);
    if ratio < 1.25 {
        return Err(ToolError(format!("r = {} m and r2 = {} m are too close to tell apart (at least 1.25 times apart)", trim(r1), trim(r2))));
    }
    if ratio > 1000.0 {
        return Err(ToolError("r and r2 are more than 1000 times apart: pick distances within a factor of 1000".into()));
    }
    let i1 = match (a.intensity_w_m2, a.level_db) {
        (Some(_), Some(_)) => return Err(ToolError("give `intensity_w_m2` or `level_db`, not both".into())),
        (Some(i), None) => {
            fin(i, "intensity_w_m2")?;
            check_pos(i, "intensity_w_m2")?;
            if i < sd::I0 * 0.999_999 {
                return Err(ToolError(format!("intensity {} W/m^2 is below the threshold of hearing I0 = 1e-12 W/m^2 (negative level)", sci(i))));
            }
            i
        }
        (None, Some(b)) => {
            fin(b, "level_db")?;
            if !(0.0..=200.0).contains(&b) {
                return Err(ToolError(format!("level_db {} dB is outside 0 to 200 dB", trim(b))));
            }
            sd::intensity(b)
        }
        (None, None) => 1e-6,
    };
    let (b1, i2) = (sd::level_db(i1), sd::intensity_at(i1, r1, r2));
    let (b2, db) = (sd::level_db(i2), sd::level_change(r1, r2));
    let mut data = json!({});
    let mut created: Vec<String> = vec![];
    let mut t_end_s = 0.0;
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let look = is_25d(&w, &a.style)?;
        let start = default_start(d, a.start);
        t_end_s = start + 3.2;
        let rc = drawing_rect(&a, &w)?;
        hide_world_scale(d, &wid);
        let (rw, rh) = (rc[2] - rc[0], rc[3] - rc[1]);
        let gx = 14.0 / w.sx;
        let gy = 14.0 / w.sy;
        let split_y = rc[1] + 0.40 * rh;
        let split_x = rc[0] + 0.38 * rw;
        let mk = |r: [f64; 4]| Card { r, sx: w.sx, sy: w.sy };
        let ring_card = mk([rc[0], split_y + gy / 2.0, split_x - gx / 2.0, rc[3]]);
        let graph_card = mk([split_x + gx / 2.0, split_y + gy / 2.0, rc[2], rc[3]]);
        let low_card = mk([rc[0], rc[1], rc[2], split_y - gy / 2.0]);
        let mut c = Ctx { id: id.clone(), wid: wid.clone(), created: vec![] };
        for (nm, cd) in [("rings", ring_card), ("graph", graph_card), ("low", low_card)] {
            panel(&mut c, d, &w, look, nm, cd.r, start)?;
        }
        let rlab = |r: f64| format!("{} m", trim(r));
        // ---- source and rings
        let rc_ = &ring_card;
        let (cw, ch) = (rc_.w(), rc_.h());
        c.title(d, "ring_title", "Source and rings: I ∝ 1/r²", rc_.pt(16.0, ch - CARD_TITLE_DROP), start)?;
        let rad = (cw / 2.0 - 26.0).min((ch - 66.0) / 2.0);
        let (cx, cy) = (cw / 2.0, 12.0 + rad);
        let rhi = r1.max(r2) * 1.2;
        let rho = rad / rhi;
        let ring = |c: &mut Ctx, d: &mut Doc, name: &str, r: f64, col: &str, wd: f64, fill: Option<f64>| -> Result<()> {
            let pts: Vec<[String; 2]> = (0..72).map(|j| {
                let t = std::f64::consts::TAU * j as f64 / 72.0;
                rc_.pt(cx + r * rho * t.cos(), cy + r * rho * t.sin())
            }).collect();
            c.poly(d, name, "wavefront", pts, col, wd, fill, start).map(|_| ())
        };
        let step = nice_step(rhi / 4.0);
        let mut tk = 1;
        let mut ticks = vec![];
        while (tk as f64) * step <= rhi * (1.0 + 1e-9) {
            ticks.push(tk as f64 * step);
            tk += 1;
        }
        for (j, &t) in ticks.iter().enumerate() {
            let close = |r: f64| (t - r).abs() < 0.12 * step;
            if !close(r1) && !close(r2) {
                ring(&mut c, d, &format!("ring{j}"), t, C_FAINT, 1.5, None)?;
            }
        }
        ring(&mut c, d, "ring_r1", r1, C_R1, 4.0, None)?;
        ring(&mut c, d, "ring_r2", r2, C_R2, 4.0, None)?;
        c.seg(d, "ray", rc_.pt(cx, cy), rc_.pt(cx + rad + 10.0, cy), C_MUTED, 1.5, true, false, "distance ray", start)?;
        c.dot(d, "src", "sound source", rc_.pt(cx, cy), 9.0, C_TEXT, start)?;
        for (nm, r, col) in [("r1", r1, C_R1), ("r2", r2, C_R2)] {
            c.dot(d, &format!("{nm}_dot"), "measuring point", rc_.pt(cx + r * rho, cy), 7.0, col, start)?;
            // Beside the dot, below the ray, off the ring lines: the nearer ring's label sits inside, the farther one outside.
            let inner = r <= r1.min(r2);
            let (dx, dy, al) = if inner { (4.0, -27.0, "center") } else { (11.0, -17.0, "left") };
            c.text_s(d, &format!("{nm}_lbl"), nm, rc_.pt(cx + r * rho + dx, cy + dy), col, al, 14.0, start)?;
        }
        // ---- level versus distance
        let gc = &graph_card;
        let (gw, gh) = (gc.w(), gc.h());
        c.title(d, "g_title", "Level versus distance", gc.pt(16.0, gh - CARD_TITLE_DROP), start)?;
        let (xlo, xhi) = (r1.min(r2) * 0.5, rhi);
        let lvl = |r: f64| b1 - 20.0 * (r / r1).log10();
        let (ymin, ymax) = (lvl(xhi), lvl(xlo));
        let ystep = ((nice_step((ymax - ymin) / 4.0) / 10.0).ceil() * 10.0).max(10.0);
        let (ylo, yhi) = (((ymin - 4.0) / ystep).floor() * ystep, ((ymax + 4.0) / ystep).ceil() * ystep);
        let (gx0, gx1, gy0, gy1) = (90.0, gw - 36.0, 68.0, gh - 52.0);
        let px = |r: f64| gx0 + (gx1 - gx0) * (r - xlo) / (xhi - xlo);
        let py = |b: f64| gy0 + (gy1 - gy0) * (b - ylo) / (yhi - ylo);
        c.seg(d, "g_x", gc.pt(gx0, gy0), gc.pt(gx1, gy0), C_MUTED, 2.0, false, false, "distance axis", start)?;
        c.seg(d, "g_y", gc.pt(gx0, gy0), gc.pt(gx0, gy1), C_MUTED, 2.0, false, false, "level axis", start)?;
        let xstep = nice_step((xhi - xlo) / 5.0);
        let mut kx = (xlo / xstep).ceil() as i64;
        while (kx as f64) * xstep <= xhi * (1.0 + 1e-9) {
            let r = kx as f64 * xstep;
            c.seg(d, &format!("g_xt{kx}"), gc.pt(px(r), gy0), gc.pt(px(r), gy0 - 8.0), C_MUTED, 2.0, false, false, "tick", start)?;
            let tid = c.text_s(d, &format!("g_xt{kx}_lbl"), &trim(r), gc.pt(px(r), gy0 - 27.0), C_MUTED, "center", 12.0, start)?;
            setf(d, &tid, "label", "tick label");
            kx += 1;
        }
        c.text_s(d, "g_xlab", "distance r in m", gc.pt((gx0 + gx1) / 2.0, 11.0), C_MUTED, "center", 12.0, start)?;
        let mut ky = (ylo / ystep).round() as i64;
        while (ky as f64) * ystep <= yhi + 1e-9 {
            let b = ky as f64 * ystep;
            c.seg(d, &format!("g_yt{ky}"), gc.pt(gx0 - 8.0, py(b)), gc.pt(gx0, py(b)), C_MUTED, 2.0, false, false, "tick", start)?;
            let tid = c.text_s(d, &format!("g_yt{ky}_lbl"), &format!("{} dB", trim(b)), gc.pt(gx0 - 12.0, py(b)), C_MUTED, "right", 12.0, start)?;
            setf(d, &tid, "label", "tick label");
            ky += 1;
        }
        let curve: Vec<[String; 2]> = (0..=90).map(|j| {
            let r = xlo + (xhi - xlo) * j as f64 / 90.0;
            gc.pt(px(r), py(lvl(r)))
        }).collect();
        c.line(d, "g_curve", "level versus distance", curve, C_ANTI, 4.0, start)?;
        let (left, right) = if r1 < r2 { (("r1", r1, b1, C_R1), ("r2", r2, b2, C_R2)) } else { (("r2", r2, b2, C_R2), ("r1", r1, b1, C_R1)) };
        for (nm, r, b, col) in [left, right] {
            c.seg(d, &format!("g_{nm}_v"), gc.pt(px(r), gy0), gc.pt(px(r), py(b)), col, 2.0, true, false, "distance guide", start)?;
            c.seg(d, &format!("g_{nm}_h"), gc.pt(gx0, py(b)), gc.pt(px(r), py(b)), col, 2.0, true, false, "level guide", start)?;
        }
        for (j, (nm, r, b, col)) in [left, right].into_iter().enumerate() {
            c.dot(d, &format!("g_{nm}_dot"), "level at this distance", gc.pt(px(r), py(b)), 8.0, col, start)?;
            let txt = format!("{} at {}: {} dB", nm, rlab(r), f1(b));
            if j == 0 {
                c.text_s(d, &format!("g_{nm}_lbl"), &txt, gc.pt(px(r) + 14.0, py(b) + 20.0), col, "left", 13.0, start)?;
            } else {
                c.text_s(d, &format!("g_{nm}_lbl"), &txt, gc.pt(px(r) - 14.0, py(b) - 24.0), col, "right", 13.0, start)?;
            }
        }
        // ---- meter bars and readouts
        let lc = &low_card;
        let (lw, lh) = (lc.w(), lc.h());
        c.title(d, "m_title", "Sound level meter", lc.pt(16.0, lh - CARD_TITLE_DROP), start)?;
        let bmax = (((b1.max(b2) + 10.0) / 20.0).ceil() * 20.0).max(100.0);
        let (bx0, bx1) = (64.0, lw * 0.5 - 86.0);
        let bk = (bx1 - bx0) / bmax;
        let (yb1, yb2, yax) = (lh - 62.0, lh - 94.0, 44.0);
        c.seg(d, "m_axis", lc.pt(bx0, yax), lc.pt(bx1, yax), C_MUTED, 2.0, false, false, "level axis", start)?;
        let mut kb = 0;
        while (kb as f64) * 20.0 <= bmax + 1e-9 {
            let x = bx0 + bk * kb as f64 * 20.0;
            c.seg(d, &format!("m_t{kb}"), lc.pt(x, yax), lc.pt(x, yax - 7.0), C_MUTED, 2.0, false, false, "tick", start)?;
            let tid = c.text_s(d, &format!("m_t{kb}_lbl"), &trim(kb as f64 * 20.0), lc.pt(x, yax - 22.0), C_MUTED, "center", 12.0, start)?;
            setf(d, &tid, "label", "tick label");
            kb += 1;
        }
        c.text_s(d, "m_unit", "dB", lc.pt(bx1 + 16.0, yax), C_MUTED, "left", 13.0, start)?;
        for (nm, y, b, col) in [("r1", yb1, b1, C_R1), ("r2", yb2, b2, C_R2)] {
            let len = (b.max(0.0)) * bk;
            c.seg(d, &format!("m_{nm}_bar"), lc.pt(bx0, y), lc.pt(bx0 + len.max(2.0), y), col, 20.0, false, false, "level bar", start)?;
            c.text_s(d, &format!("m_{nm}_name"), nm, lc.pt(bx0 - 10.0, y), col, "right", 14.0, start)?;
            c.text_s(d, &format!("m_{nm}_val"), &format!("{} dB", f1(b)), lc.pt(bx0 + len.max(2.0) + 12.0, y), col, "left", 14.0, start)?;
        }
        let rx = lw * 0.5 - 14.0;
        c.text_s(d, "rd_title", "Readouts", lc.pt(rx, lh - CARD_TITLE_DROP), C_MUTED, "left", 15.0, start)?;
        let lines = [
            (format!("{} = {}: I = {} W/m², {} dB", "r1", rlab(r1), sci(i1), f1(b1)), C_R1),
            (format!("{} = {}: I = {} W/m², {} dB", "r2", rlab(r2), sci(i2), f1(b2)), C_R2),
            ("β = 10 log10(I / I0), I0 = 1e-12 W/m²".to_string(), C_TEXT),
            (format!("Δβ = −20 log10(r2/r1) = {} dB", f2(db)), C_ANTI),
        ];
        for (j, (t, col)) in lines.iter().enumerate() {
            let rid = c.text_s(d, &format!("rd{}", j + 1), t, lc.pt(rx, lh - 56.0 - 28.0 * j as f64), col, "left", 15.0, start)?;
            if j >= 2 {
                setf(d, &rid, "role", "title");
            }
        }
        data = json!({"mode": "intensity", "r1": r1, "r2": r2, "i1": i1, "i2": i2, "level1_db": b1, "level2_db": b2, "level_change_db": db,
            "i0": sd::I0, "map": {"sx": w.sx, "sy": w.sy, "ring_px_per_m": rho},
            "start": start, "motion_starts": r3(start), "motion_end": r3(t_end_s), "end": r3(t_end_s)});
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
    let summary = format!("sound level `{id}`: {} dB ({} W/m²) at {} m, {} dB ({} W/m²) at {} m, change {} dB", f1(b1), sci(i1), trim(r1), f1(b2), sci(i2), trim(r2), f2(db));
    Ok(Outcome::new(summary).created(created).data(data))
}
