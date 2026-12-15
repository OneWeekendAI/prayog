//! Chemistry toolset: `chem_config`. Five modes on the electron configuration of an atom or ion: `config` (full and noble-gas
//! shorthand), `boxes` (orbital box diagram, Hund and Pauli), `aufbau` (the diagonal filling order), `energy` (orbital energy
//! levels filled with arrows) and `quantum` (n, l, ml, ms). The maths lives in `crate::chemistry::config`.
use super::chem_card::*;
use super::chem_periodic::{block_color, full_tex, shorthand_tex, ElemArg};
use super::physics_gauss::{fin, Card, Ctx};
use crate::chemistry::config::{self as cf, Shell};
use crate::chemistry::{self as ch, Element};
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("chem_config", "chemistry", 2, "Electron configuration of an atom or ion, `mode` config | boxes | aufbau | energy | quantum. `element` is a symbol, name or atomic number (default Fe); `charge` makes an ion (cations lose the highest n first, so transition metals lose ns before (n-1)d: Fe2+ = [Ar] 3d6, Fe3+ = [Ar] 3d5; anions fill the next free subshell). Ground states are the experimental ones (Cr [Ar] 3d5 4s1, Cu [Ar] 3d10 4s1, Pd [Kr] 4d10, ...). `config` (default): the full and noble-gas shorthand configurations with superscript counts, a tile per subshell showing how full it is, and readouts (electrons per shell, unpaired electrons, paramagnetic or not). `boxes`: the orbital box diagram, one box per orbital with up and down arrows following Hund's rule (one up arrow in every orbital of a subshell before any pairing) and Pauli (at most two, opposite spins); `core` true collapses the noble-gas core to a label. `aufbau`: the diagonal filling-order diagram of the 19 subshells numbered 1 to 19 with n + l diagonals; with an `element` the path up to its last subshell is lit and each subshell shows its electrons. `energy`: the orbital energy-level diagram (qualitative, not to scale) filled with arrows, plus the next empty levels. `quantum`: the table of n, l, ml, ms of every electron of a `subshell` such as 3d (default: the subshell of the last electron, whose row is marked). Needs a big drawing area (at least 900 by 520 px; the default 16 by 9 m world is too small): make the world fill the canvas with phys_world rect [0, 0, 1280, 720], ground false, axes false, scale_bar false, axis_labels false. Static layout, revealed over 0.8 s and held `hold` seconds (default 5); 2.5D card look by default, `style: \"flat\"` opts out. Refuses an unknown mode or element, a charge below -4 or above Z, a subshell the species does not occupy and an option used in a mode that does not take it. Returns the mode, symbol, z, charge, electrons, config, shorthand, unpaired, per_shell, last_subshell and per mode: orbitals (boxes), order (aufbau), levels (energy), rows and last_electron (quantum).", ConfigArgs, r#"{"id":"cfg","mode":"boxes","element":"Fe","charge":2}"#, chem_config)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConfigArgs {
    /// Id prefix (default `cfg`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `config` (default), `boxes`, `aufbau`, `energy` or `quantum`.
    pub mode: Option<String>,
    /// Symbol, name or atomic number (default Fe; `aufbau` without one shows the plain diagram).
    pub element: Option<ElemArg>,
    /// Ion charge, -4 up to Z (default 0; not for aufbau).
    pub charge: Option<i32>,
    /// Collapse the noble-gas core to a label (boxes only; default false).
    pub core: Option<bool>,
    /// A subshell such as `3d` (quantum only; default the subshell of the last electron).
    pub subshell: Option<String>,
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
    /// Seconds the finished picture stays after it appears (default 5).
    pub hold: Option<f64>,
}

/// Everything the modes need about the species.
struct Sp {
    e: &'static Element,
    charge: i32,
    sh: Vec<Shell>,
    ce: String,
}

fn sup(charge: i32) -> String {
    match charge {
        0 => String::new(),
        1 => "^+".into(),
        -1 => "^-".into(),
        c if c > 0 => format!("^{c}+"),
        c => format!("^{}-", -c),
    }
}

fn plain(sp: &Sp) -> String {
    let sign = if sp.charge > 0 { "+" } else { "-" };
    match sp.charge {
        0 => sp.e.symbol.to_string(),
        c if c.abs() == 1 => format!("{}{sign}", sp.e.symbol),
        c => format!("{} {}{sign}", sp.e.symbol, c.abs()),
    }
}

fn chem_config(s: &mut Session, a: ConfigArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "cfg".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let hold = fin(a.hold.unwrap_or(5.0), "hold")?;
    if hold <= 0.0 {
        return Err(ToolError("hold must be positive".into()));
    }
    let mode = a.mode.clone().unwrap_or_else(|| "config".into()).to_lowercase();
    if !["config", "boxes", "aufbau", "energy", "quantum"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (`config`, `boxes`, `aufbau`, `energy` or `quantum`)")));
    }
    let only = |given: bool, name: &str, modes: &[&str]| -> Result<()> {
        if given && !modes.contains(&mode.as_str()) {
            return Err(ToolError(format!("{name} is for mode {} only", modes.iter().map(|m| format!("`{m}`")).collect::<Vec<_>>().join(" or "))));
        }
        Ok(())
    };
    only(a.core.is_some(), "core", &["boxes"])?;
    only(a.subshell.is_some(), "subshell", &["quantum"])?;
    only(a.charge.is_some(), "charge", &["config", "boxes", "energy", "quantum"])?;
    let plain_aufbau = mode == "aufbau" && a.element.is_none();
    let e = match &a.element {
        Some(e) => e.find()?,
        None => ch::find("Fe").unwrap(),
    };
    let charge = a.charge.unwrap_or(0);
    let sh = cf::ion(e.z as u32, charge).map_err(ToolError)?;
    let sp = Sp { e, charge, ce: format!("\\ce{{{}{}}}", e.symbol, sup(charge)), sh };
    let want_sub: Option<(u8, u8)> = match &a.subshell {
        Some(t) => {
            let b: Vec<char> = t.trim().chars().collect();
            let l = b.get(1).and_then(|c| "spdf".find(c.to_ascii_lowercase()));
            match (b.first().and_then(|c| c.to_digit(10)), l, b.len()) {
                (Some(n), Some(l), 2) if n >= 1 && (l as u32) < n => Some((n as u8, l as u8)),
                _ => return Err(ToolError(format!("unknown subshell `{t}` (a principal number and a letter, such as 3d)"))),
            }
        }
        None => None,
    };
    let last = cf::last_subshell(&sp.sh).ok_or_else(|| ToolError("the species has no electrons left: nothing to show".into()))?;
    let sub = match want_sub {
        Some((n, l)) => *sp.sh.iter().find(|s| s.n == n && s.l == l).ok_or_else(|| ToolError(format!("the species {} has no electrons in {n}{}", plain(&sp), cf::letter(l))))?,
        None => last,
    };
    let (core, rest) = cf::shorthand(&sp.sh);
    let mut data = json!({
        "mode": mode, "symbol": e.symbol, "z": e.z, "charge": charge, "electrons": cf::electrons(&sp.sh),
        "config": cf::full_string(&sp.sh), "shorthand": cf::shorthand_string(&sp.sh), "unpaired": cf::unpaired(&sp.sh),
        "per_shell": cf::per_shell(&sp.sh), "last_subshell": last.label(),
    });
    match mode.as_str() {
        "boxes" => {
            let mut m = serde_json::Map::new();
            for s in &sp.sh {
                m.insert(s.label(), json!(cf::boxes(s.l, s.occ).iter().map(|b| [b.0 as u8, b.1 as u8]).collect::<Vec<_>>()));
            }
            data["orbitals"] = json!(m);
        }
        "aufbau" => data["order"] = json!(aufbau_cells().iter().map(|&(n, l)| format!("{n}{}", cf::letter(l))).collect::<Vec<_>>()),
        "energy" => data["levels"] = json!(energy_levels(&sp.sh).iter().map(|l| l.0.to_string()).collect::<Vec<_>>()),
        "quantum" => {
            let rows = cf::quantum_numbers(sub.l, sub.occ);
            data["subshell"] = json!(sub.label());
            data["rows"] = json!(rows.iter().map(|r| json!({"n": sub.n, "l": sub.l, "ml": r.0, "ms": r.1})).collect::<Vec<_>>());
            let lr = cf::quantum_numbers(last.l, last.occ);
            let l = lr.last().unwrap();
            data["last_electron"] = json!({"n": last.n, "l": last.l, "ml": l.0, "ms": l.1});
        }
        _ => {}
    }
    let cm = Common { wid: &wid, hold, rect: a.rect, size: a.size, style: &a.style, start: a.start };
    let (core_on, fade) = (a.core.unwrap_or(false), a.fade_out.unwrap_or(false));
    let mut created: Vec<String> = vec![];
    s.edit(|d| {
        let su = setup(d, &cm, (900.0, 520.0))?;
        let mut c = Ctx { id: id.clone(), wid: wid.clone(), created: vec![] };
        let (l, r) = su.cards(0.34);
        card(&mut c, d, &su, "main", &l)?;
        card(&mut c, d, &su, "side", &r)?;
        let t = su.start;
        let names = [("config", "Electron configuration"), ("boxes", "Orbital box diagram"), ("aufbau", "Aufbau filling order"), ("energy", "Orbital energy levels"), ("quantum", "Quantum numbers")];
        let ttl = names.iter().find(|n| n.0 == mode).unwrap().1;
        title(&mut c, d, &l, "title", ttl, t)?;
        if !plain_aufbau {
            math(&mut c, d, &l, "badge", &sp.ce, l.w() - 30.0, l.h() - 40.0, 38.0, "#ffd166", "right", t)?;
        }
        title(&mut c, d, &r, "rtitle", "Readouts", t)?;
        let lines = readouts(&sp, &mode, plain_aufbau, sub);
        for (i, (text, col)) in lines.iter().enumerate() {
            txt(&mut c, d, &r, &format!("rd{}", i + 1), text, 24.0, r.h() - 96.0 - 38.0 * i as f64, 20.0, col, "left", t)?;
        }
        match mode.as_str() {
            "config" => draw_config(&mut c, d, &l, t, &sp)?,
            "boxes" => draw_boxes(&mut c, d, &l, t, &sp, core_on.then(|| (core, rest.clone())))?,
            "aufbau" => draw_aufbau(&mut c, d, &l, t, &sp, plain_aufbau)?,
            "energy" => draw_energy(&mut c, d, &l, t, &sp)?,
            _ => draw_quantum(&mut c, d, &l, &r, t, &sp, sub, last)?,
        }
        created = finish(d, &c, &su, fade, &mut data);
        Ok(())
    })?;
    let summary = format!("Electron configuration `{id}` ({mode}): {} = {}", plain(&sp), cf::shorthand_string(&sp.sh));
    Ok(Outcome::new(summary).created(created).data(data))
}

/// The lines of the readout card.
fn readouts(sp: &Sp, mode: &str, plain_aufbau: bool, sub: Shell) -> Vec<(String, &'static str)> {
    let n_e = cf::electrons(&sp.sh);
    let un = cf::unpaired(&sp.sh);
    let mut v: Vec<(String, &'static str)> = vec![];
    if plain_aufbau {
        v.push(("fill in order of n + l".into(), "#e8eaed"));
        v.push(("equal n + l: lower n first".into(), "#ffd166"));
        v.push(("numbers show the order".into(), "#4dd0e1"));
        v.push(("(n): most electrons it holds".into(), "#66bb6a"));
        v.push(("pass `element` to light the path".into(), C_DIM));
        return v;
    }
    v.push((format!("{}, Z = {}", sp.e.name, sp.e.z), "#e8eaed"));
    v.push((format!("{n_e} electrons, charge {}", if sp.charge > 0 { format!("+{}", sp.charge) } else { sp.charge.to_string() }), "#ffd166"));
    match mode {
        "aufbau" => {
            let last = cf::last_subshell(&sp.sh).unwrap();
            v.push((format!("path ends in {}", last.label()), "#4dd0e1"));
            v.push(("fill in order of n + l".into(), "#66bb6a"));
            v.push(("equal n + l: lower n first".into(), C_DIM));
        }
        "energy" => {
            v.push((format!("highest filled: {}", cf::last_subshell(&sp.sh).unwrap().label()), "#4dd0e1"));
            v.push(("levels fill from the bottom".into(), "#66bb6a"));
            v.push(("grey: the next empty levels".into(), C_DIM));
            v.push(("cyan up: ms = +1/2".into(), C_UP));
            v.push(("yellow down: ms = -1/2".into(), C_DOWN));
            v.push(("qualitative, not to scale".into(), C_DIM));
        }
        "quantum" => {
            v.push((format!("subshell {}: {} electrons", sub.label(), sub.occ), "#4dd0e1"));
            v.push((format!("n = {}", sub.n), "#66bb6a"));
            v.push((format!("l = 0 to {}", sub.n - 1), "#66bb6a"));
            v.push((format!("ml = -{} to +{}", sub.l, sub.l), "#66bb6a"));
            v.push(("ms = +1/2 or -1/2".into(), "#66bb6a"));
            v.push((format!("capacity 2(2l+1) = {}", sub.capacity()), C_DIM));
            if sub.n == cf::last_subshell(&sp.sh).unwrap().n && sub.l == cf::last_subshell(&sp.sh).unwrap().l {
                v.push(("shaded row: the last electron".into(), "#ffd166"));
            }
        }
        _ => {
            let ps = cf::per_shell(&sp.sh);
            let pershell = ps.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", ");
            v.push((format!("per shell: {pershell}"), "#4dd0e1"));
            v.push((format!("outer shell n = {}: {} electrons", ps.len(), ps[ps.len() - 1]), "#4dd0e1"));
            v.push((format!("last electron enters {}", cf::last_subshell(&sp.sh).unwrap().label()), "#ffd166"));
            v.push((format!("{un} unpaired, {}", if un > 0 { "paramagnetic" } else { "diamagnetic" }), "#ef5350"));
            if mode == "boxes" {
                v.push(("Hund: spread out, spins parallel".into(), C_DOWN));
                v.push(("Pauli: two per orbital at most".into(), C_DOWN));
                v.push(("cyan up: ms = +1/2".into(), C_UP));
                v.push(("yellow down: ms = -1/2".into(), C_DOWN));
            } else if sp.charge == 0 && cf::exceptions().contains(&sp.e.z) {
                v.push(("exception to the aufbau order".into(), "#66bb6a"));
            } else if sp.charge > 0 && sp.e.block == 'd' {
                v.push(("ns electrons leave first".into(), "#66bb6a"));
            } else {
                v.push(("follows the aufbau order".into(), "#66bb6a"));
            }
        }
    }
    v
}

fn draw_config(c: &mut Ctx, d: &mut Doc, cd: &Card, t: f64, sp: &Sp) -> Result<()> {
    let avail = cd.w() - 56.0;
    let mut y = cd.h() - 104.0;
    // full configuration, wrapped on subshell boundaries
    txt(c, d, cd, "k_full", "full configuration", 28.0, y, 20.0, C_DIM, "left", t)?;
    y -= 40.0;
    let size = 36.0;
    let mut lines: Vec<Vec<Shell>> = vec![vec![]];
    for s in &sp.sh {
        let mut tryl = lines.last().unwrap().clone();
        tryl.push(*s);
        if math_width(&full_tex(&tryl), size) > avail && !lines.last().unwrap().is_empty() {
            lines.push(vec![*s]);
        } else {
            lines.last_mut().unwrap().push(*s);
        }
    }
    for (i, ln) in lines.iter().enumerate() {
        math(c, d, cd, &format!("full{i}"), &full_tex(ln), 28.0, y, size, "#e8eaed", "left", t)?;
        y -= 50.0;
    }
    y -= 10.0;
    txt(c, d, cd, "k_short", "noble-gas shorthand", 28.0, y, 20.0, C_DIM, "left", t)?;
    y -= 42.0;
    math(c, d, cd, "short", &shorthand_tex(&sp.sh), 28.0, y, 48.0, "#ffd166", "left", t)?;
    y -= 62.0;
    txt(c, d, cd, "k_tiles", "subshells and how full they are", 28.0, y, 20.0, C_DIM, "left", t)?;
    y -= 22.0;
    let cols = ((avail + 8.0) / (118.0 + 8.0)).floor().max(1.0) as usize;
    let tw_ = (avail - (cols as f64 - 1.0) * 8.0) / cols as f64;
    let rows = sp.sh.len().div_ceil(cols);
    let th = (((y - 30.0) / rows as f64) - 8.0).clamp(56.0, 96.0);
    for (i, s) in sp.sh.iter().enumerate() {
        let (cx, cy) = (28.0 + (i % cols) as f64 * (tw_ + 8.0), y - ((i / cols) as f64 + 1.0) * (th + 8.0) + 8.0);
        let col = block_color(['s', 'p', 'd', 'f'][s.l as usize]);
        let pid = poly(c, d, cd, &format!("t{i}"), cx, cy, cx + tw_, cy + th, "#16213c", 1.0, col, 2.0, t)?;
        let _ = pid;
        let frac = s.occ as f64 / s.capacity() as f64;
        poly(c, d, cd, &format!("tb{i}"), cx + 8.0, cy + 10.0, cx + 8.0 + (tw_ - 16.0) * frac, cy + 22.0, col, 0.95, "#00000000", 0.0, t)?;
        poly(c, d, cd, &format!("tf{i}"), cx + 8.0 + (tw_ - 16.0) * frac, cy + 10.0, cx + tw_ - 8.0, cy + 22.0, "#26324d", 1.0, "#00000000", 0.0, t)?;
        txt(c, d, cd, &format!("tl{i}"), &s.label(), cx + 10.0, cy + th - 20.0, 24.0, col, "left", t)?;
        txt(c, d, cd, &format!("tc{i}"), &format!("{}/{}", s.occ, s.capacity()), cx + tw_ - 10.0, cy + th - 20.0, 20.0, "#e8eaed", "right", t)?;
    }
    Ok(())
}

/// One orbital box with its arrows (card px, box bottom left at `(x, y)`).
#[allow(clippy::too_many_arguments)]
fn orbital(c: &mut Ctx, d: &mut Doc, cd: &Card, name: &str, x: f64, y: f64, bw: f64, bh: f64, up: bool, down: bool, col: &str, dash: bool, t: f64) -> Result<()> {
    poly(c, d, cd, &format!("{name}_b"), x, y, x + bw, y + bh, "#16213c", 1.0, col, 2.5, t)?;
    if dash {
        return Ok(());
    }
    let al = (bh - 12.0).max(14.0);
    let (y0, y1) = (y + (bh - al) / 2.0, y + (bh + al) / 2.0);
    let both = up && down;
    if up {
        let ax = if both { x + bw * 0.32 } else { x + bw / 2.0 };
        c.arrow(d, &format!("{name}_u"), cd, (ax, y0), (ax, y1), C_UP, t)?;
    }
    if down {
        let ax = if both { x + bw * 0.68 } else { x + bw / 2.0 };
        c.arrow(d, &format!("{name}_d"), cd, (ax, y1), (ax, y0), C_DOWN, t)?;
    }
    Ok(())
}

fn draw_boxes(c: &mut Ctx, d: &mut Doc, cd: &Card, t: f64, sp: &Sp, core: Option<(Option<&'static str>, Vec<Shell>)>) -> Result<()> {
    let shells: Vec<Shell> = match &core {
        Some((Some(_), rest)) => rest.clone(),
        _ => sp.sh.clone(),
    };
    let avail = cd.w() - 56.0;
    let ns: Vec<u8> = {
        let mut v: Vec<u8> = shells.iter().map(|s| s.n).collect();
        v.dedup();
        v
    };
    let lmax = shells.iter().map(|s| s.l).max().unwrap_or(0);
    // widest group of each column l over all rows decides the column width
    let (lab, gap) = (44.0, 26.0);
    let mut bw = 64.0;
    while bw > 22.0 && (0..=lmax).map(|l| lab + (2 * l as usize + 1) as f64 * bw + gap).sum::<f64>() > avail {
        bw -= 2.0;
    }
    let colx = |l: u8| -> f64 { 28.0 + (0..l).map(|k| lab + (2 * k as usize + 1) as f64 * bw + gap).sum::<f64>() };
    let mut top = cd.h() - 104.0;
    if let Some((Some(cn), _)) = &core {
        poly(c, d, cd, "core", 28.0, top - 40.0, 28.0 + 190.0, top, "#16213c", 1.0, C_DIM, 2.0, t)?;
        math(c, d, cd, "core_t", &format!("[\\mathrm{{{cn}}}]\\ \\mathrm{{core}}"), 28.0 + 95.0, top - 20.0, 24.0, "#e8eaed", "center", t)?;
        top -= 54.0;
    }
    let rowh = ((top - 30.0) / ns.len() as f64).min(104.0);
    let bh = (rowh - 16.0).clamp(24.0, 76.0);
    for (ri, n) in ns.iter().enumerate() {
        let y = top - (ri as f64 + 1.0) * rowh + (rowh - bh) / 2.0;
        for s in shells.iter().filter(|s| s.n == *n) {
            let x0 = colx(s.l);
            let col = block_color(['s', 'p', 'd', 'f'][s.l as usize]);
            txt(c, d, cd, &format!("l{}", s.label()), &s.label(), x0 + 2.0, y + bh / 2.0, 26.0, col, "left", t)?;
            for (k, (up, down)) in cf::boxes(s.l, s.occ).into_iter().enumerate() {
                orbital(c, d, cd, &format!("o{}_{k}", s.label()), x0 + lab + k as f64 * bw, y, bw, bh, up, down, col, false, t)?;
            }
        }
    }
    Ok(())
}

/// `(label, n, l)` of the 19 subshells in filling order.
fn aufbau_cells() -> Vec<(u8, u8)> {
    cf::madelung_order().into_iter().filter(|&(n, l)| (l <= 1 && n <= 7) || (l == 2 && n <= 6) || (l == 3 && n <= 5)).collect()
}

fn draw_aufbau(c: &mut Ctx, d: &mut Doc, cd: &Card, t: f64, sp: &Sp, plain: bool) -> Result<()> {
    let (gx0, gy1) = (84.0, cd.h() - 128.0);
    let (cw, chh) = ((cd.w() - gx0 - 36.0) / 4.0 - 30.0, ((gy1 - 36.0) / 7.0 - 16.0).min(66.0));
    let (px, py) = (cw + 30.0, chh + 16.0);
    let last_rank = cf::last_subshell(&sp.sh).map(|s| cf::rank(s.n, s.l)).unwrap_or(0);
    let cell = |n: u8, l: u8| (gx0 + l as f64 * px, gy1 - n as f64 * py);
    for (l, name) in ["s", "p", "d", "f"].iter().enumerate() {
        txt(c, d, cd, &format!("h{name}"), name, gx0 + l as f64 * px + cw / 2.0, gy1 + 22.0, 24.0, block_color(['s', 'p', 'd', 'f'][l]), "center", t)?;
    }
    for n in 1..=7u8 {
        let (_, y) = cell(n, 0);
        txt(c, d, cd, &format!("n{n}"), &format!("n = {n}"), gx0 - 12.0, y + chh / 2.0, 20.0, C_DIM, "right", t)?;
    }
    let cells = aufbau_cells();
    // the n + l diagonals first, under the tiles
    for (i, &(n, l)) in cells.iter().enumerate() {
        if l == 0 {
            continue;
        }
        let _ = i;
        let (x, y) = cell(n, l);
        let (x2, y2) = cell(n + 1, l - 1);
        if cells.contains(&(n + 1, l - 1)) {
            let _ = (x2, y2);
            c.arrow(d, &format!("dg{n}{l}"), cd, (x + 4.0, y + 6.0), (x2 + cw - 4.0, y2 + chh - 6.0), "#9fb0c8", t)?;
        }
    }
    for (i, &(n, l)) in cells.iter().enumerate() {
        let (x, y) = cell(n, l);
        let rk = cf::rank(n, l);
        let occ = sp.sh.iter().find(|s| s.n == n && s.l == l).map_or(0, |s| s.occ);
        let lit = plain || rk <= last_rank;
        let col = block_color(['s', 'p', 'd', 'f'][l as usize]);
        let pid = poly(c, d, cd, &format!("c{n}{l}"), x, y, x + cw, y + chh, if lit { col } else { "#16213c" }, if lit { 0.92 } else { 1.0 }, if lit { "#ffffff" } else { C_DIM }, if lit { 2.0 } else { 1.5 }, t)?;
        let _ = pid;
        let ink_c = if lit { ink(col) } else { C_DIM };
        txt(c, d, cd, &format!("lb{n}{l}"), &format!("{n}{}", cf::letter(l)), x + cw * 0.42, y + chh * 0.36, 24.0, ink_c, "center", t)?;
        txt(c, d, cd, &format!("od{n}{l}"), &(i + 1).to_string(), x + 8.0, y + chh - 12.0, 20.0, ink_c, "left", t)?;
        let cap = 2 * (2 * l + 1);
        let note = if plain { format!("({cap})") } else if lit { format!("{occ}/{cap}") } else { String::new() };
        if !note.is_empty() {
            txt(c, d, cd, &format!("nt{n}{l}"), &note, x + cw - 8.0, y + chh * 0.36, 20.0, ink_c, "right", t)?;
        }
    }
    Ok(())
}

/// Subshells shown in the energy diagram, lowest first: `(label, shell or None for an empty level)`.
fn energy_levels(sh: &[Shell]) -> Vec<(String, Shell)> {
    let order = cf::madelung_order();
    let last = cf::last_subshell(sh).map(|s| cf::rank(s.n, s.l)).unwrap_or(0);
    let top = (last + 3).min(order.len() - 1).max(5);
    order[..=top.min(order.len() - 1)]
        .iter()
        .filter(|&&(n, l)| aufbau_cells().contains(&(n, l)))
        .map(|&(n, l)| {
            let occ = sh.iter().find(|s| s.n == n && s.l == l).map_or(0, |s| s.occ);
            (format!("{n}{}", cf::letter(l)), Shell { n, l, occ })
        })
        .collect()
}

fn draw_energy(c: &mut Ctx, d: &mut Doc, cd: &Card, t: f64, sp: &Sp) -> Result<()> {
    let levels = energy_levels(&sp.sh);
    let last = cf::last_subshell(&sp.sh).map(|s| cf::rank(s.n, s.l)).unwrap_or(0);
    let (y0, y1) = (40.0, cd.h() - 110.0);
    let dy = ((y1 - y0) / levels.len() as f64).min(62.0);
    let bh = (dy - 8.0).clamp(14.0, 40.0);
    let bw = 40.0;
    let maxw = levels.iter().map(|l| (2 * l.1.l as usize + 1) as f64 * bw).fold(0.0, f64::max);
    let cx = 80.0 + (cd.w() - 80.0 - 20.0) / 2.0;
    let _ = maxw;
    c.arrow(d, "eaxis", cd, (50.0, y0 - 6.0), (50.0, y1 + 18.0), "#9fb0c8", t)?;
    txt(c, d, cd, "elab", "Energy", 50.0, y1 + 36.0, 20.0, "#e8eaed", "left", t)?;
    for (i, (lbl, s)) in levels.iter().enumerate() {
        let y = y0 + i as f64 * dy + (dy - bh) / 2.0;
        let rk = cf::rank(s.n, s.l);
        let empty = s.occ == 0;
        let col = if empty { C_DIM } else { block_color(['s', 'p', 'd', 'f'][s.l as usize]) };
        let w = (2 * s.l as usize + 1) as f64 * bw;
        txt(c, d, cd, &format!("lv{lbl}"), lbl, cx - w / 2.0 - 12.0, y + bh / 2.0, 22.0, col, "right", t)?;
        let bx = cf::boxes(s.l, s.occ);
        for (k, (up, down)) in bx.into_iter().enumerate() {
            orbital(c, d, cd, &format!("e{lbl}_{k}"), cx - w / 2.0 + k as f64 * bw, y, bw, bh, up, down, col, empty && rk > last, t)?;
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn draw_quantum(c: &mut Ctx, d: &mut Doc, cd: &Card, _r: &Card, t: f64, sp: &Sp, sub: Shell, last: Shell) -> Result<()> {
    let rows = cf::quantum_numbers(sub.l, sub.occ);
    let heads = ["electron", "n", "l", "ml", "ms"];
    let cols = [0.12, 0.30, 0.44, 0.60, 0.82];
    let w = cd.w() - 56.0;
    let top = cd.h() - 112.0;
    let rh = ((top - 36.0) / (rows.len() as f64 + 1.0)).min(56.0);
    for (k, h) in heads.iter().enumerate() {
        txt(c, d, cd, &format!("h{k}"), h, 28.0 + w * cols[k], top - rh / 2.0, 26.0, "#ffd166", "center", t)?;
    }
    line(c, d, cd, "hr", &[(28.0, top - rh), (28.0 + w, top - rh)], "#9fb0c8", 2.0, false, t)?;
    let is_last_sub = sub.n == last.n && sub.l == last.l;
    for (i, (ml, ms)) in rows.iter().enumerate() {
        let y = top - rh * (i as f64 + 1.5);
        let hot = is_last_sub && i + 1 == rows.len();
        if hot {
            poly(c, d, cd, "hot", 28.0, y - rh / 2.0 + 2.0, 28.0 + w, y + rh / 2.0 - 2.0, "#ffd166", 0.22, "#ffd166", 1.5, t)?;
        }
        let ms_t = if *ms > 0.0 { "+1/2" } else { "-1/2" };
        let ml_t = if *ml > 0 { format!("+{ml}") } else { ml.to_string() };
        let vals = [(i + 1).to_string(), sub.n.to_string(), sub.l.to_string(), ml_t, ms_t.to_string()];
        for (k, v) in vals.iter().enumerate() {
            let col = if k == 4 { if *ms > 0.0 { C_UP } else { C_DOWN } } else { "#e8eaed" };
            txt(c, d, cd, &format!("r{i}_{k}"), v, 28.0 + w * cols[k], y, 26.0, col, "center", t)?;
        }
    }
    let _ = sp;
    Ok(())
}
