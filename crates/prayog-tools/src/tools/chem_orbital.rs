//! Chemistry toolset: `chem_orbital`. Four modes: `shapes` (s, p and d orbitals as shaded 3D lobes with phase colours, axes and
//! nodal planes), `radial` (the radial probability distribution P(r) = r^2 R^2 of hydrogen with nodes and peaks), `density`
//! (a 2D slice of |psi|^2 as dots or a heat map) and `quantum` (allowed l and ml of a shell, with the node counts).
//! The maths lives in `crate::chemistry::orbital`; the lobes are meshes drawn back to front with a small CPU projection.
use super::chem_card::*;
use super::chem_molecule::{draw2, Pen};
use super::chem_plot::*;
use super::physics_gauss::fin;
use crate::chemistry::orbital as ob;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::session::Session;
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("chem_orbital", "chemistry", 2, "Atomic orbitals of hydrogen, `mode` shapes | radial | density | quantum. `shapes` (default): shaded 3D lobes with phase colours (+ cyan, - orange), the x y z axes and the nodal planes: `orbital` `s`, `p` (px, py, pz together), `d` (dz2, dxz, dyz, dxy, dx2-y2 in five cells) or one of them (`pz`, `dx2-y2`, ...; a leading n like `2p` sets the shell for the node counts). `radial`: the radial probability distribution P(r) = r^2 R(r)^2 from the exact hydrogenic R_nl for `orbitals` (default 1s 2s 2p 3s 3p 3d; one orbital gives a big plot), r in Bohr radii a0, radial nodes marked (n - l - 1 of them), the maxima and <r> = a0 (3n^2 - l(l+1))/2 (the 1s peak is at r = a0). `density`: a 2D slice of the electron density |psi|^2 of `orbital` (e.g. `2pz`, `3dz2`, `1s`; n up to 3) in the plane `plane` (xz, xy or yz) as `plot` dots (default; `dots` of them, coloured by the sign of psi) or `heat`. `quantum`: for the shell `n` (1 to 5) every allowed l (s, p, d, f, g) with the ml values as orbital boxes, the radial nodes n - l - 1, the angular nodes l, n^2 orbitals and 2 n^2 electrons. 2.5D card look and `style: \"flat\"`. Returns the nodes, peaks, node counts, orbital names and counts as `data`.", OrbArgs, r#"{"id":"orb","mode":"shapes","orbital":"p"}"#, chem_orbital)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OrbArgs {
    /// Id prefix (default `orb`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `shapes` (default), `radial`, `density` or `quantum`.
    pub mode: Option<String>,
    /// shapes: `s`, `p`, `d` or one orbital (`px`, `pz`, `dz2`, `dxz`, `dyz`, `dxy`, `dx2-y2`), optionally with n (`2p`, `3dz2`). density: the orbital, e.g. `2pz`, `3dz2`, `1s` (n up to 3). radial: one subshell (`2p`).
    pub orbital: Option<String>,
    /// radial: the subshells to plot (default `["1s","2s","2p","3s","3p","3d"]`; n up to 3).
    pub orbitals: Option<Vec<String>>,
    /// quantum: the shell n (1 to 5, default 3).
    pub n: Option<u32>,
    /// density: the slice plane `xz` (default, or the first plane with density), `xy` or `yz`.
    pub plane: Option<String>,
    /// density: `dots` (default) or `heat`.
    pub plot: Option<String>,
    /// density: number of dots (default 1200, 50 to 3000).
    pub dots: Option<usize>,
    /// shapes: turn about the vertical axis in degrees (default 30).
    pub yaw: Option<f64>,
    /// shapes: tilt in degrees, looking down from above (default 20).
    pub pitch: Option<f64>,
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

const POS: &str = "#4dd0e1";
const NEG: &str = "#ff9f43";
const AX: &str = "#9fb0c8";

/// A small orthographic projection: yaw about the vertical (z) axis, then tilt; `p` gives screen x, y and the depth.
#[derive(Clone, Copy)]
pub(super) struct Proj {
    pub cx: f64,
    pub cy: f64,
    pub sc: f64,
    pub yaw: f64,
    pub pitch: f64,
}

impl Proj {
    /// Fits a sphere of radius `extent` into `rect` (card px), centred.
    pub fn new(rect: [f64; 4], extent: f64, yaw: f64, pitch: f64) -> Proj {
        let sc = ((rect[2] - rect[0]).min(rect[3] - rect[1])) / (2.0 * extent);
        Proj { cx: (rect[0] + rect[2]) / 2.0, cy: (rect[1] + rect[3]) / 2.0, sc, yaw: yaw.to_radians(), pitch: pitch.to_radians() }
    }
    pub fn p(&self, v: [f64; 3]) -> (f64, f64, f64) {
        let (c, s) = (self.yaw.cos(), self.yaw.sin());
        let (x1, y1) = (v[0] * c - v[1] * s, v[0] * s + v[1] * c);
        let (cp, sp) = (self.pitch.cos(), self.pitch.sin());
        (self.cx + x1 * self.sc, self.cy + (y1 * sp + v[2] * cp) * self.sc, -y1 * cp + v[2] * sp)
    }
}

struct Quad {
    pts: [(f64, f64); 4],
    depth: f64,
    fill: String,
}

/// The boundary surface r = R (|f| / |f|max)^1.7 of the real orbital `name` as shaded quads, phase coloured, about `o`.
fn lobes(pr: &Proj, name: &str, rad: f64, o: [f64; 3], look: bool) -> Vec<Quad> {
    let (nt, np) = (16usize, 28usize);
    let dir = |i: usize, j: usize| -> [f64; 3] {
        let (t, ph) = (std::f64::consts::PI * i as f64 / nt as f64, std::f64::consts::TAU * j as f64 / np as f64);
        [t.sin() * ph.cos(), t.sin() * ph.sin(), t.cos()]
    };
    let mut fmax = 1e-12f64;
    for i in 0..=nt {
        for j in 0..np {
            let d = dir(i, j);
            fmax = fmax.max(ob::angular(name, d[0], d[1], d[2]).abs());
        }
    }
    let pt = |i: usize, j: usize| -> [f64; 3] {
        let d = dir(i, j % np);
        let f = ob::angular(name, d[0], d[1], d[2]).abs() / fmax;
        let r = rad * f.powf(1.7);
        [o[0] + d[0] * r, o[1] + d[1] * r, o[2] + d[2] * r]
    };
    let light = [-0.4f64, 0.5, 0.75];
    let ll = (light[0] * light[0] + light[1] * light[1] + light[2] * light[2]).sqrt();
    let mut out = vec![];
    for i in 0..nt {
        for j in 0..np {
            let c = [pt(i, j), pt(i, j + 1), pt(i + 1, j + 1), pt(i + 1, j)];
            let rr = |q: [f64; 3]| ((q[0] - o[0]).powi(2) + (q[1] - o[1]).powi(2) + (q[2] - o[2]).powi(2)).sqrt();
            if c.iter().all(|q| rr(*q) < 0.02 * rad) {
                continue;
            }
            // sign of the wave function at the quad centre
            let (di, dj) = (dir(i, j), dir(i + 1, j + 1));
            let m = [di[0] + dj[0], di[1] + dj[1], di[2] + dj[2]];
            let ml = (m[0] * m[0] + m[1] * m[1] + m[2] * m[2]).sqrt().max(1e-9);
            let sgn = ob::angular(name, m[0] / ml, m[1] / ml, m[2] / ml);
            let base = if sgn >= 0.0 { POS } else { NEG };
            let s: Vec<(f64, f64, f64)> = c.iter().map(|q| pr.p(*q)).collect();
            let depth = s.iter().map(|q| q.2).sum::<f64>() / 4.0;
            let fill = if look {
                // normal in the view frame (x right, y up on screen, z toward the viewer), two-sided
                let v = |k: usize| (s[k].0, s[k].1, s[k].2);
                let (a, b) = ((v(2).0 - v(0).0, v(2).1 - v(0).1, v(2).2 - v(0).2), (v(3).0 - v(1).0, v(3).1 - v(1).1, v(3).2 - v(1).2));
                let n = (a.1 * b.2 - a.2 * b.1, a.2 * b.0 - a.0 * b.2, a.0 * b.1 - a.1 * b.0);
                let nl = (n.0 * n.0 + n.1 * n.1 + n.2 * n.2).sqrt().max(1e-9);
                let lam = ((n.0 * light[0] + n.1 * light[1] + n.2 * light[2]) / (nl * ll)).abs();
                crate::tools::look25::shade(base, (lam - 0.5) * 0.9)
            } else {
                base.to_string()
            };
            out.push(Quad { pts: [(s[0].0, s[0].1), (s[1].0, s[1].1), (s[2].0, s[2].1), (s[3].0, s[3].1)], depth, fill });
        }
    }
    out
}

fn tex_name(name: &str) -> String {
    match name {
        "s" => "s".into(),
        "px" | "py" | "pz" => format!("p_{{{}}}", &name[1..]),
        "dz2" => "d_{z^2}".into(),
        "dx2-y2" => "d_{x^2-y^2}".into(),
        _ => format!("d_{{{}}}", &name[1..]),
    }
}

/// Nodal planes of a real orbital as normal vectors (the planes through the origin where the angular function is zero).
fn nodal_planes(name: &str) -> Vec<[f64; 3]> {
    let r = 0.5f64.sqrt();
    match name {
        "px" => vec![[1.0, 0.0, 0.0]],
        "py" => vec![[0.0, 1.0, 0.0]],
        "pz" => vec![[0.0, 0.0, 1.0]],
        "dxz" => vec![[1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
        "dyz" => vec![[0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        "dxy" => vec![[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        "dx2-y2" => vec![[r, r, 0.0], [r, -r, 0.0]],
        _ => vec![],
    }
}

/// Splits `3dz2` into `(3, "dz2")`; `p` into `(None, "p")`.
fn split_name(s: &str) -> (Option<u32>, String) {
    let t = s.trim().to_lowercase();
    let k = t.find(|c: char| !c.is_ascii_digit()).unwrap_or(0);
    let n = if k > 0 { t[..k].parse().ok() } else { None };
    (n, t[k..].to_string())
}

fn l_of(name: &str) -> Option<u32> {
    match name.chars().next()? {
        's' => Some(0),
        'p' => Some(1),
        'd' => Some(2),
        _ => None,
    }
}

fn pen<'a>(c: &'a mut super::physics_gauss::Ctx, d: &'a mut crate::session::Doc, l: &super::physics_gauss::Card, t: f64, look: bool) -> Pen<'a> {
    Pen { c, d, cd: *l, t, k: 0, look }
}

#[allow(clippy::needless_late_init)]
fn chem_orbital(s: &mut Session, a: OrbArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "orb".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let hold = fin(a.hold.unwrap_or(5.0), "hold")?;
    if hold <= 0.0 {
        return Err(ToolError("hold must be positive".into()));
    }
    let mode = a.mode.clone().unwrap_or_else(|| "shapes".into()).to_lowercase();
    if !["shapes", "radial", "density", "quantum"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (`shapes`, `radial`, `density` or `quantum`)")));
    }
    let only = |given: bool, name: &str, ms: &[&str]| -> Result<()> {
        if given && !ms.contains(&mode.as_str()) {
            return Err(ToolError(format!("{name} is for mode {} only", ms.iter().map(|m| format!("`{m}`")).collect::<Vec<_>>().join(" or "))));
        }
        Ok(())
    };
    only(a.orbital.is_some(), "orbital", &["shapes", "density", "radial"])?;
    only(a.orbitals.is_some(), "orbitals", &["radial"])?;
    only(a.n.is_some(), "n", &["quantum"])?;
    only(a.plane.is_some() || a.plot.is_some() || a.dots.is_some(), "plane, plot and dots", &["density"])?;
    only(a.yaw.is_some() || a.pitch.is_some(), "yaw and pitch", &["shapes"])?;
    for (v, what) in [(a.yaw, "yaw"), (a.pitch, "pitch")] {
        if let Some(x) = v {
            fin(x, what)?;
        }
    }
    if let Some(pt) = a.pitch {
        if !(-89.0..=89.0).contains(&pt) {
            return Err(ToolError("pitch must be between -89 and 89 degrees".into()));
        }
    }
    let (yaw, pitch) = (a.yaw.unwrap_or(30.0), a.pitch.unwrap_or(20.0));
    let cm = Common { wid: &wid, hold, rect: a.rect, size: a.size, style: &a.style, start: a.start };
    let fade = a.fade_out.unwrap_or(false);
    let mut data = json!({"mode": mode});
    let created;
    let summary;
    match mode.as_str() {
        "shapes" => {
            let spec = a.orbital.clone().unwrap_or_else(|| "p".into());
            let (nn, nm) = split_name(&spec);
            let l = l_of(&nm).ok_or_else(|| ToolError(format!("unknown orbital `{spec}`: s, p, d, px, py, pz, dz2, dxz, dyz, dxy or dx2-y2 (optionally with n, like 2p)")))?;
            let set = ["s", "p", "d"].contains(&nm.as_str());
            let names: Vec<&str> = if set {
                ob::real_orbitals(l)
            } else {
                let all = ob::real_orbitals(l);
                match all.iter().find(|x| **x == nm) {
                    Some(x) => vec![*x],
                    None => return Err(ToolError(format!("unknown orbital `{spec}`: s, p, d, px, py, pz, dz2, dxz, dyz, dxy or dx2-y2 (optionally with n, like 2p)"))),
                }
            };
            let n = nn.unwrap_or(l + 1);
            if n < l + 1 || n > 7 {
                return Err(ToolError(format!("n = {n} is not allowed for l = {l} (n must be at least {})", l + 1)));
            }
            let (ang, rad) = (l, ob::radial_node_count(n, l));
            data["l"] = json!(l);
            data["n"] = json!(n);
            data["orbitals"] = json!(names);
            data["count"] = json!(names.len());
            data["angular_nodes"] = json!(ang);
            data["radial_nodes"] = json!(rad);
            data["lobes"] = json!(names.iter().map(|x| match *x {
                "s" => 1,
                "dz2" => 3,
                _ if x.starts_with('p') => 2,
                _ => 4,
            }).collect::<Vec<_>>());
            let label = format!("{n}{}", ob::letter(l));
            let mut lines: Vec<(String, &str)> = vec![
                (format!("{label}: l = {l}"), TXT),
                (format!("{} orbital{}: {}", names.len(), if names.len() == 1 { "" } else { "s" }, names.join(", ")), C_UP),
                (format!("angular nodes: {ang} (= l)"), C_DOWN),
                (format!("radial nodes: {rad} (= n - l - 1)"), C_DOWN),
                ("lobe colour = sign of the wave function".into(), C_DIM),
            ];
            if l == 1 {
                lines.push(("each p orbital has one nodal plane, the two lobes have opposite phase".into(), GREEN));
            } else if l == 2 {
                lines.push(("dz2: two lobes and a ring (two nodal cones); the other four: four lobes and two nodal planes".into(), GREEN));
            } else {
                lines.push(("spherical, no angular node; the sign is the same everywhere".into(), GREEN));
            }
            let nl = names.clone();
            created = draw2(s, 0.30, &cm, &id, &wid, &format!("Shapes of {label} orbitals"), &lines, fade, &mut data, |c, d, l_, t, look| {
                let mut p = pen(c, d, l_, t, look);
                let (w, h) = (l_.w(), l_.h());
                let cells: Vec<[f64; 4]> = match names.len() {
                    5 => {
                        let (cw, ch) = ((w - 28.0) / 3.0, (h - 120.0) / 2.0);
                        vec![(0.0, 1.0), (1.0, 1.0), (2.0, 1.0), (0.5, 0.0), (1.5, 0.0)].into_iter().map(|(x, r)| [14.0 + x * cw, 50.0 + r * ch, 14.0 + (x + 1.0) * cw, 50.0 + r * ch + ch]).collect()
                    }
                    3 => {
                        let cw = (w - 28.0) / 3.0;
                        (0..3).map(|k| [14.0 + k as f64 * cw, 130.0, 14.0 + (k + 1) as f64 * cw, h - 90.0]).collect()
                    }
                    _ => vec![[14.0, 40.0, w - 14.0, h - 70.0]],
                };
                let multi = nl.len() > 1;
                for (k, cell) in cells.iter().enumerate() {
                    let rect = if multi { [cell[0] + 10.0, cell[1] + 6.0, cell[2] - 10.0, cell[3] - 8.0] } else { *cell };
                    let ext = if multi && nl.len() == 3 { 1.2 } else { 1.5 };
                    let pr = Proj::new(rect, ext, yaw, pitch);
                    let o = [0.0; 3];
                    let group: Vec<&str> = if multi { vec![nl[k]] } else { nl.clone() };
                    // nodal planes of a single orbital (outlines), axes, then the lobes
                    for nm in &group {
                        if group.len() == 1 && l > 0 {
                            for nrm in nodal_planes(nm) {
                                let u = if nrm[2].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 0.0, 1.0] };
                                let v = [nrm[1] * u[2] - nrm[2] * u[1], nrm[2] * u[0] - nrm[0] * u[2], nrm[0] * u[1] - nrm[1] * u[0]];
                                let q = 1.15;
                                let pts: Vec<(f64, f64)> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].iter().map(|(a1, b1)| {
                                    let s = pr.p([o[0] + q * (a1 * u[0] + b1 * v[0]), o[1] + q * (a1 * u[1] + b1 * v[1]), o[2] + q * (a1 * u[2] + b1 * v[2])]);
                                    (s.0, s.1)
                                }).collect();
                                p.poly(&pts, "#ffffff", 0.07, AX, 1.5)?;
                            }
                        }
                    }
                    for (ax, nm) in [([1.0, 0.0, 0.0], "x"), ([0.0, 1.0, 0.0], "y"), ([0.0, 0.0, 1.0], "z")] {
                        let (a0, a1) = (pr.p([-ax[0] * ext * 0.95, -ax[1] * ext * 0.95, -ax[2] * ext * 0.95]), pr.p([ax[0] * ext, ax[1] * ext, ax[2] * ext]));
                        p.line(&[(a0.0, a0.1), (a1.0, a1.1)], AX, 1.5)?;
                        let lab = pr.p([ax[0] * ext * 1.12, ax[1] * ext * 1.12, ax[2] * ext * 1.12]);
                        p.txt(nm, lab.0, lab.1, 22.0, AX, "center")?;
                    }
                    let mut quads: Vec<Quad> = vec![];
                    for nm in &group {
                        quads.extend(lobes(&pr, nm, 1.0, o, look));
                    }
                    quads.sort_by(|a1, b1| a1.depth.partial_cmp(&b1.depth).unwrap());
                    for q in quads {
                        p.poly(&q.pts, &q.fill, if look { 0.93 } else { 0.55 }, &q.fill, 0.6)?;
                    }
                    if multi {
                        p.math(&tex_name(nl[k]), cell[0] + 18.0, cell[3] - 22.0, 28.0, "#e8eaed", "left")?;
                    } else {
                        p.math(&tex_name(nl[0]), 40.0, h - 76.0, 28.0, "#e8eaed", "left")?;
                    }
                }
                // phase legend
                for (k, (col, tx)) in [(POS, "+ phase"), (NEG, "- phase")].iter().enumerate() {
                    let x = 28.0 + k as f64 * 150.0;
                    p.circle(x + 10.0, 30.0, 10.0, col, 0.9, col, 1.0)?;
                    p.txt(tx, x + 28.0, 30.0, 22.0, "#e8eaed", "left")?;
                }
                Ok(())
            })?;
            summary = format!("Shapes `{id}`: {label} orbital{} ({})", if names.len() == 1 { "" } else { "s" }, data["orbitals"]);
        }
        "radial" => {
            let list: Vec<String> = match (&a.orbitals, &a.orbital) {
                (Some(_), Some(_)) => return Err(ToolError("give `orbital` or `orbitals`, not both".into())),
                (Some(v), None) => v.clone(),
                (None, Some(o)) => vec![o.clone()],
                (None, None) => ["1s", "2s", "2p", "3s", "3p", "3d"].iter().map(|x| x.to_string()).collect(),
            };
            if list.is_empty() || list.len() > 6 {
                return Err(ToolError("radial plots 1 to 6 subshells".into()));
            }
            let mut sub: Vec<(u32, u32)> = vec![];
            for q in &list {
                let (n, l) = ob::parse_nl(q).ok_or_else(|| ToolError(format!("unknown subshell `{q}` (1s, 2s, 2p, 3s, 3p, 3d)")))?;
                if n > 3 {
                    return Err(ToolError(format!("`{q}`: the exact radial functions are built in for n up to 3")));
                }
                sub.push((n, l));
            }
            let info: Vec<serde_json::Value> = sub
                .iter()
                .map(|&(n, l)| {
                    let pk = ob::peaks(n, l);
                    let top = pk.iter().cloned().fold((0.0, 0.0), |b: (f64, f64), r| if ob::prob(n, l, r) > b.1 { (r, ob::prob(n, l, r)) } else { b });
                    json!({"label": format!("{n}{}", ob::letter(l)), "n": n, "l": l, "radial_nodes": ob::radial_nodes(n, l), "node_count": ob::radial_node_count(n, l), "peaks": pk, "most_probable_r": top.0, "mean_r": ob::mean_r(n, l)})
                })
                .collect();
            data["orbitals"] = json!(info);
            data["unit"] = json!("a0 (Bohr radius, 0.529 angstrom)");
            let mut lines: Vec<(String, &str)> = vec![("P(r) = r^2 R(r)^2, r in a0".into(), TXT)];
            for (&(n, l), i) in sub.iter().zip(&info) {
                let nodes: Vec<String> = ob::radial_nodes(n, l).iter().map(|r| num(*r, 2)).collect();
                let top = i["most_probable_r"].as_f64().unwrap_or(0.0);
                lines.push((
                    format!("{n}{}: {} radial node{}{}, peak {} a0", ob::letter(l), ob::radial_node_count(n, l), if ob::radial_node_count(n, l) == 1 { "" } else { "s" }, if nodes.is_empty() { String::new() } else { format!(" at {} a0", nodes.join(", ")) }, num(top, 2)),
                    if n == 1 { C_UP } else if n == 2 { C_DOWN } else { GREEN },
                ));
            }
            lines.push(("1s peaks at r = a0".into(), C_DIM));
            let subc = sub.clone();
            created = draw2(s, 0.34, &cm, &id, &wid, "Radial probability distribution", &lines, fade, &mut data, |c, d, l_, t, look| {
                let mut p = pen(c, d, l_, t, look);
                let (w, h) = (l_.w(), l_.h());
                let cols = if subc.len() == 1 { 1 } else if subc.len() <= 4 { 2 } else { 3 };
                let rows = subc.len().div_ceil(cols);
                let (cw, ch) = ((w - 28.0) / cols as f64, (h - 70.0) / rows as f64);
                for (k, &(n, l)) in subc.iter().enumerate() {
                    let (cx, ry) = ((k % cols) as f64, (k / cols) as f64);
                    let x0 = 14.0 + cx * cw;
                    let yt = h - 70.0 - ry * ch;
                    let rmax = match (n, l) {
                        (1, _) => 8.0,
                        (2, 0) => 18.0,
                        (2, _) => 16.0,
                        (3, 0) => 30.0,
                        (3, 1) => 28.0,
                        _ => 24.0,
                    };
                    let pmax = (0..=400).map(|i| ob::prob(n, l, rmax * i as f64 / 400.0)).fold(0.0, f64::max);
                    let pl = Plot { x0: x0 + 24.0, x1: x0 + cw - 26.0, y0: yt - ch + 74.0, y1: yt - 28.0, xr: (0.0, rmax), yr: (0.0, pmax * 1.15) };
                    let xt = ticks_range(0.0, rmax, if cols == 1 { 8.0 } else { 3.0 });
                    let nm = format!("g{k}");
                    axes(p.c, p.d, &p.cd, &nm, &pl, "r (a0)", "P(r)", &xt, &[], p.t)?;
                    let col = PAL[(n as usize - 1).min(3)];
                    let pts = sample(|r| ob::prob(n, l, r), 0.0, rmax, 200);
                    // the area under the curve
                    let mut poly: Vec<(f64, f64)> = pts.iter().map(|q| pl.px(q.0, q.1)).collect();
                    poly.push(pl.px(rmax, 0.0));
                    poly.push(pl.px(0.0, 0.0));
                    p.poly(&poly, col, 0.16, "#00000000", 0.0)?;
                    curve(p.c, p.d, &p.cd, &format!("{nm}c"), &pl, &pts, col, 3.5, false, p.t)?;
                    p.txt(&format!("{n}{}", ob::letter(l)), pl.x1 - 6.0, pl.y1 - 4.0, 26.0, col, "right")?;
                    // nodes on the axis, peaks on the curve
                    for (ni, r) in ob::radial_nodes(n, l).into_iter().enumerate() {
                        let q = pl.px(r, 0.0);
                        p.circle(q.0, q.1, 7.0, C_BG, 1.0, "#ffffff", 2.5)?;
                        // labels sit in a clear band at the top of the panel (two levels for neighbours), joined to the node by a thin leader
                        let lx = q.0.max(pl.x0 + 36.0);
                        let ly = pl.y1 - 16.0 - 36.0 * (ni % 2) as f64;
                        p.line(&[(q.0, q.1 + 8.0), (q.0, ly - 17.0)], C_DIM, 1.5)?;
                        p.chip(&num(r, 1), lx, ly, 20.0, "#ffffff")?;
                    }
                    let pk = ob::peaks(n, l);
                    for r in pk {
                        let q = pl.px(r, ob::prob(n, l, r));
                        p.dot(q.0, q.1, 5.5, "#ffffff")?;
                        if (n, l) == (1, 0) {
                            let ax = pl.px(r, 0.0);
                            p.line(&[(q.0, q.1), (ax.0, ax.1)], "#ffffff", 1.5)?;
                            p.txt("r = a0", q.0 + 14.0, q.1 - 6.0, 22.0, "#ffffff", "left")?;
                        }
                    }
                }
                Ok(())
            })?;
            summary = format!("Radial `{id}`: {}", list.join(", "));
        }
        "density" => {
            let spec = a.orbital.clone().unwrap_or_else(|| "2pz".into());
            let (nn, nm) = split_name(&spec);
            let l = l_of(&nm).ok_or_else(|| ToolError(format!("unknown orbital `{spec}`: 1s, 2s, 2pz, 3dz2 ...")))?;
            let n = nn.unwrap_or(l + 1);
            if n < l + 1 || n > 3 {
                return Err(ToolError(format!("`{spec}`: the exact radial functions are built in for n from l + 1 to 3")));
            }
            let real = ob::real_orbitals(l);
            let name: &str = if nm.len() == 1 {
                // a bare letter: the orbital along z
                match l {
                    0 => "s",
                    1 => "pz",
                    _ => "dz2",
                }
            } else {
                real.iter().find(|x| **x == nm).ok_or_else(|| ToolError(format!("unknown orbital `{spec}`: s, px, py, pz, dz2, dxz, dyz, dxy or dx2-y2")))?
            };
            let ext = match (n, l) {
                (1, _) => 6.0,
                (2, 0) => 16.0,
                (2, _) => 14.0,
                (3, 0) => 30.0,
                (3, 1) => 28.0,
                _ => 24.0,
            };
            // the plane: x horizontal in xz and xy, y horizontal in yz
            let at = |plane: &str, u: f64, v: f64| -> [f64; 3] {
                match plane {
                    "xy" => [u, v, 0.0],
                    "yz" => [0.0, u, v],
                    _ => [u, 0.0, v],
                }
            };
            let strength = |plane: &str| -> f64 {
                let mut m = 0.0f64;
                for i in 0..=40 {
                    for j in 0..=40 {
                        let q = at(plane, ext * (i as f64 / 20.0 - 1.0), ext * (j as f64 / 20.0 - 1.0));
                        m = m.max(ob::psi(n, l, name, q[0], q[1], q[2]).powi(2));
                    }
                }
                m
            };
            let plane = match &a.plane {
                Some(p) => {
                    let p = p.to_lowercase();
                    if !["xz", "xy", "yz"].contains(&p.as_str()) {
                        return Err(ToolError("plane is `xz`, `xy` or `yz`".into()));
                    }
                    p
                }
                None => ["xz", "xy", "yz"].iter().find(|p| strength(p) > 1e-12).unwrap_or(&"xz").to_string(),
            };
            let kind = a.plot.clone().unwrap_or_else(|| "dots".into()).to_lowercase();
            if !["dots", "heat"].contains(&kind.as_str()) {
                return Err(ToolError("plot is `dots` or `heat`".into()));
            }
            let ndots = a.dots.unwrap_or(1200);
            if !(50..=3000).contains(&ndots) {
                return Err(ToolError("dots is between 50 and 3000".into()));
            }
            let (hu, vu) = match plane.as_str() {
                "xy" => ("x", "y"),
                "yz" => ("y", "z"),
                _ => ("x", "z"),
            };
            // grid of |psi|^2 on the slice
            let g = 64usize;
            let cell = 2.0 * ext / g as f64;
            let dens: Vec<f64> = (0..g * g)
                .map(|k| {
                    let (i, j) = (k % g, k / g);
                    let q = at(&plane, -ext + (i as f64 + 0.5) * cell, -ext + (j as f64 + 0.5) * cell);
                    ob::psi(n, l, name, q[0], q[1], q[2]).powi(2)
                })
                .collect();
            let dmax = dens.iter().cloned().fold(0.0, f64::max);
            let total: f64 = dens.iter().sum();
            // deterministic importance sampling of the dots
            let mut cdf = Vec::with_capacity(g * g);
            let mut acc = 0.0;
            for d_ in &dens {
                acc += d_;
                cdf.push(acc);
            }
            let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
            let mut rnd = || {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                (seed >> 11) as f64 / (1u64 << 53) as f64
            };
            let mut dots: Vec<(f64, f64, bool)> = vec![];
            if kind == "dots" {
                for _ in 0..ndots {
                    let target = rnd() * total;
                    let k = cdf.partition_point(|c| *c < target).min(g * g - 1);
                    let (i, j) = (k % g, k / g);
                    let (u, v) = (-ext + (i as f64 + rnd()) * cell, -ext + (j as f64 + rnd()) * cell);
                    let q = at(&plane, u, v);
                    dots.push((u, v, ob::psi(n, l, name, q[0], q[1], q[2]) >= 0.0));
                }
            }
            let (npos, nneg) = (dots.iter().filter(|d| d.2).count(), dots.iter().filter(|d| !d.2).count());
            let label = format!("{n}{}", name);
            data["orbital"] = json!(label);
            data["n"] = json!(n);
            data["l"] = json!(l);
            data["plane"] = json!(plane);
            data["plot"] = json!(kind);
            data["extent_a0"] = json!(ext);
            data["radial_nodes"] = json!(ob::radial_node_count(n, l));
            data["angular_nodes"] = json!(l);
            data["peak_density"] = json!(dmax);
            data["dots"] = json!(dots.len());
            data["dots_positive"] = json!(npos);
            data["dots_negative"] = json!(nneg);
            let mut lines: Vec<(String, &str)> = vec![
                (format!("{label} in the {plane} plane"), TXT),
                (format!("|psi|^2 = R(r)^2 f^2, scale +-{} a0", num(ext, 0)), C_DOWN),
                (format!("radial nodes: {} (spheres)", ob::radial_node_count(n, l)), C_UP),
                (format!("angular nodes: {l}"), C_UP),
            ];
            if kind == "dots" {
                lines.push((format!("{} dots: where an electron is likely found", dots.len()), GREEN));
                if nneg > 0 {
                    lines.push(("colour: + or - sign of psi".into(), C_DIM));
                }
            } else {
                lines.push(("bright = high density".into(), GREEN));
            }
            lines.push(("density is zero on every node".into(), C_DIM));
            let kind2 = kind.clone();
            created = draw2(s, 0.30, &cm, &id, &wid, &format!("Electron density: {label}"), &lines, fade, &mut data, |c, d, l_, t, look| {
                let mut p = pen(c, d, l_, t, look);
                let (w, h) = (l_.w(), l_.h());
                let side = (h - 190.0).min(w - 120.0);
                let (x0, y0) = ((w - side) / 2.0 + 20.0, 84.0);
                let pl = Plot { x0, y0, x1: x0 + side, y1: y0 + side, xr: (-ext, ext), yr: (-ext, ext) };
                let step = ticks_range(-ext, ext, 4.0);
                if kind2 == "heat" {
                    let ramp_stops = ["#0b1224", "#1b3a8a", "#4dd0e1", "#ffd166", "#ffffff"];
                    let gh = 40usize;
                    let ch = 2.0 * ext / gh as f64;
                    for j in 0..gh {
                        for i in 0..gh {
                            let (u, v) = (-ext + (i as f64 + 0.5) * ch, -ext + (j as f64 + 0.5) * ch);
                            let q = at(&plane, u, v);
                            let dd = ob::psi(n, l, name, q[0], q[1], q[2]).powi(2) / dmax.max(1e-300);
                            let tt = dd.powf(0.45);
                            if tt < 0.03 {
                                continue;
                            }
                            let (a0, a1) = (pl.px(u - ch / 2.0, v - ch / 2.0), pl.px(u + ch / 2.0, v + ch / 2.0));
                            let col = ramp(&ramp_stops, tt);
                            p.poly(&[(a0.0, a0.1), (a1.0, a0.1), (a1.0, a1.1), (a0.0, a1.1)], &col, 1.0, &col, 0.5)?;
                        }
                    }
                }
                // the origin cross, then the frame
                let (o0, o1) = (pl.px(-ext, 0.0), pl.px(ext, 0.0));
                p.line(&[o0, o1], GRID, 1.5)?;
                let (v0, v1) = (pl.px(0.0, -ext), pl.px(0.0, ext));
                p.line(&[v0, v1], GRID, 1.5)?;
                axes(p.c, p.d, &p.cd, "ax", &pl, &format!("{hu} (a0)"), &format!("{vu} (a0)"), &step, &step, p.t)?;
                for (u, v, pos) in &dots {
                    let q = pl.px(*u, *v);
                    p.dot(q.0, q.1, 2.6, if *pos { POS } else { NEG })?;
                }
                let o = pl.px(0.0, 0.0);
                p.dot(o.0, o.1, 3.5, "#ffffff")?;
                Ok(())
            })?;
            summary = format!("Density `{id}`: {label} in the {plane} plane");
        }
        _ => {
            let n = a.n.unwrap_or(3);
            if !(1..=5).contains(&n) {
                return Err(ToolError("n is 1 to 5".into()));
            }
            data["n"] = json!(n);
            let subs: Vec<serde_json::Value> = (0..n)
                .map(|l| json!({"subshell": format!("{n}{}", ob::letter(l)), "l": l, "ml": ob::ml_values(l), "orbitals": 2 * l + 1, "radial_nodes": ob::radial_node_count(n, l), "angular_nodes": l, "total_nodes": n - 1}))
                .collect();
            data["subshells"] = json!(subs);
            data["allowed_l"] = json!((0..n).collect::<Vec<_>>());
            data["orbitals_in_shell"] = json!(n * n);
            data["electrons_in_shell"] = json!(2 * n * n);
            let lines: Vec<(String, &str)> = vec![
                (format!("shell n = {n}"), TXT),
                (format!("l runs from 0 to {}", n - 1), C_DOWN),
                ("ml runs from -l to +l".into(), C_DOWN),
                ("orbitals in a subshell: 2l + 1".into(), C_UP),
                ("radial nodes: n - l - 1".into(), C_UP),
                ("angular nodes: l".into(), C_UP),
                (format!("{} orbitals, {} electrons in the shell", n * n, 2 * n * n), GREEN),
                (format!("every {n}-shell orbital has {} nodes in all", n - 1), C_DIM),
            ];
            created = draw2(s, 0.30, &cm, &id, &wid, &format!("Quantum numbers: shell n = {n}"), &lines, fade, &mut data, |c, d, l_, t, look| {
                let mut p = pen(c, d, l_, t, look);
                let (w, h) = (l_.w(), l_.h());
                let rh = ((h - 140.0) / n as f64).min(80.0);
                let top = h - 100.0;
                let xs = [28.0, 150.0, 216.0, w - 200.0, w - 80.0];
                for (x, t_, al) in [(xs[0], "subshell", "left"), (xs[1], "l", "center"), (xs[2], "ml (one box per orbital)", "left"), (xs[3], "radial", "center"), (xs[4], "angular", "center")] {
                    p.txt(t_, x, top + 24.0, 20.0, C_DIM, al)?;
                }
                for l in 0..n {
                    let y = top - rh * (l as f64 + 0.5);
                    p.txt(&format!("{n}{}", ob::letter(l)), xs[0], y, 28.0, "#ffffff", "left")?;
                    p.txt(&l.to_string(), xs[1], y, 26.0, C_DOWN, "center")?;
                    let mls = ob::ml_values(l);
                    let bw = ((xs[3] - xs[2] - 50.0) / 9.0).min(54.0);
                    for (k, m) in mls.iter().enumerate() {
                        let bx = xs[2] + k as f64 * (bw + 4.0);
                        p.poly(&[(bx, y - 24.0), (bx + bw, y - 24.0), (bx + bw, y + 24.0), (bx, y + 24.0)], "#1b2a4a", 0.95, C_UP, 2.0)?;
                        p.txt(&format!("{m}"), bx + bw / 2.0, y, 22.0, "#ffffff", "center")?;
                    }
                    p.txt(&format!("{}", ob::radial_node_count(n, l)), xs[3], y, 26.0, C_UP, "center")?;
                    p.txt(&format!("{l}"), xs[4], y, 26.0, GREEN, "center")?;
                    p.line(&[(20.0, y - rh / 2.0), (w - 20.0, y - rh / 2.0)], GRID, 1.0)?;
                }
                p.txt(&format!("{} orbitals = n^2", n * n), 28.0, 34.0, 24.0, "#e8eaed", "left")?;
                Ok(())
            })?;
            summary = format!("Quantum numbers `{id}`: shell n = {n}, {} orbitals", n * n);
        }
    }
    Ok(Outcome::new(summary).created(created).data(data))
}
