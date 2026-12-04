//! `net3d` (toolset graph): the net (unfolding) of a cube, cuboid, prism or pyramid in the 3D world of `geom3d`: the
//! folded solid opens along its edges, every face rotating about its hinge until the net lies flat on the floor. The
//! net's total area (the sum of the face areas) is reported next to the surface area of the solid: they are equal.
use super::solid3d::{dims_of, SolidIn};
use super::world3d::{add_floor, camera_from, emit_views, ease, fit_labelled, nice_step_f, put_backdrop, rect_of, style_flat, CameraArgs};
use crate::geom3d::*;
use crate::nets::*;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::session::Session;
use crate::solids::*;
use crate::tool;
use crate::types::Color;
use serde_json::json;

#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Net3dArgs {
    /// Wanted id (default `net`); group `<id>` (a still) or `<id>_f<j>` per unfolding snapshot.
    pub id: Option<String>,
    /// "2.5d" (default) or "flat".
    pub style: Option<String>,
    /// Canvas region [x, y, w, h] (default: the frame below a 60 px title strip).
    pub rect: Option<[f64; 4]>,
    /// cube | cuboid | prism | pyramid
    pub kind: String,
    /// Cube edge (default 2); prism / pyramid base side (alternative to `radius`).
    pub side: Option<f64>,
    /// Cuboid width, depth, height; `height` also for prism and pyramid (default 2.5).
    pub width: Option<f64>,
    pub depth: Option<f64>,
    pub height: Option<f64>,
    /// Circumradius of the base polygon of a prism or pyramid (default 1.2).
    pub radius: Option<f64>,
    /// Base polygon sides for prism (default 3) and pyramid (default 4).
    pub sides: Option<usize>,
    /// Colour of the side faces (default blue); the base is gold.
    pub color: Option<String>,
    /// Text under the picture: face count, net area and surface area (default true).
    pub labels: Option<bool>,
    /// Floor grid at z = 0 (default true in 2.5d).
    pub floor: Option<bool>,
    /// A single still at this unfold progress, 0 = folded solid, 1 = flat net (default: animate from 0 to 1).
    pub progress: Option<f64>,
    /// Animation of the unfolding: duration in seconds (default 4) and snapshots (default 16, 2 to 40).
    pub animate: Option<NetAnim>,
    pub camera: Option<CameraArgs>,
    /// Scene time the solid appears (default: end of the timeline so far).
    pub begin: Option<f64>,
}

#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NetAnim {
    pub duration: Option<f64>,
    pub frames: Option<usize>,
}

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("net3d", "graph", 2, "Net (unfolding) of a flat-faced solid in the 3D world (same camera, backdrop, key light, floor and `style` as solid3d): `kind` cube | cuboid | prism | pyramid with the dimensions of solid3d (`side`, `width`, `depth`, `height`, `radius`, `sides`). The faces hang on the base as a tree of hinges (sides on the base, the top on one side) and rotate about their shared edges by the exterior dihedral angle until the whole net lies flat on the floor (every face z = 0); the base is gold. Animated by default (`animate` {duration, frames}: the folded solid, then the unfolding, then the flat net); `progress` 0..1 gives one still (0 folded, 1 flat). The label states the number of faces and that the net's total area equals the surface area (cube 6a^2; square pyramid a^2 + 2 a slant; prism 2A + P h). Returns data {kind, faces, face_areas, net_area, surface_area, area_text, area_matches, frames, objects, camera, start, end}.", Net3dArgs, r#"{"kind":"cube","side":2}"#, net3d)]
}

const WHITE: Rgb = [0xf2, 0xf5, 0xff];
const GREY: Rgb = [0xcf, 0xd8, 0xea];
const GOLD: Rgb = [0xff, 0xd1, 0x66];

fn trim(x: f64) -> String {
    let s = format!("{:.2}", x);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn net3d(s: &mut Session, a: Net3dArgs) -> Result<Outcome> {
    let base = a.id.clone().unwrap_or_else(|| "net".into());
    let flat = style_flat(&a.style)?;
    let rect = rect_of(s, a.rect)?;
    let sol = SolidIn {
        kind: a.kind.clone(),
        side: a.side,
        width: a.width,
        depth: a.depth,
        height: a.height,
        radius: a.radius,
        sides: a.sides,
        position: None,
        color: None,
        name: None,
        labels: None,
        edges: None,
    };
    let k = dims_of(&sol)?;
    let plan = net_plan(&k, Vec3::ZERO).ok_or_else(|| ToolError(format!("`{}` has curved faces: nets are for cube, cuboid, prism and pyramid", a.kind)))?;
    let pal = s.palette().clone();
    let side_col = {
        let hexs = Color(a.color.clone().unwrap_or_else(|| "#5aa0ff".into())).resolve(&pal)?;
        parse_rgb(&hexs).ok_or_else(|| ToolError(format!("bad colour `{hexs}`")))?
    };
    let (_, sa) = mensuration(&k);
    let (_, st) = mensuration_text(&k);
    let net_area = plan.area();
    let area_matches = (net_area - sa).abs() <= 1e-9 * sa.max(1.0);
    if !area_matches {
        return Err(ToolError(format!("net area {net_area} differs from the surface area {sa}")));
    }
    let face_areas: Vec<f64> = plan.faces.iter().map(|f| poly_area(&f.pts)).collect();

    // the snapshots
    let (ts, fps, delay): (Vec<f64>, f64, f64) = match (a.progress, &a.animate) {
        (Some(p), _) => {
            if !(0.0..=1.0).contains(&p) {
                return Err("progress must be between 0 and 1".into());
            }
            (vec![p], 10.0, 0.0)
        }
        (None, an) => {
            let (dur, n) = an.as_ref().map_or((4.0, 16), |x| (x.duration.unwrap_or(4.0), x.frames.unwrap_or(16)));
            if !(0.5..=30.0).contains(&dur) || !(2..=40).contains(&n) {
                return Err("animate: duration 0.5 to 30 seconds and frames 2 to 40".into());
            }
            ((0..n).map(|j| ease(j as f64 / (n - 1) as f64)).collect(), (n as f64 - 1.0) / dur, 0.8)
        }
    };

    // bounds over the whole motion
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    let mut pts_all: Vec<Vec3> = vec![];
    for t in (0..=8).map(|i| i as f64 / 8.0) {
        for f in plan.pose(t) {
            for p in f {
                pts_all.push(p);
                for (i, v) in [p.x, p.y, p.z].iter().enumerate() {
                    lo[i] = lo[i].min(*v);
                    hi[i] = hi[i].max(*v);
                }
            }
        }
    }
    let span = (hi[0] - lo[0]).max(hi[1] - lo[1]);
    let step = nice_step_f(span * 1.2).max(1e-9);
    let pad = step.max(span * 0.05);
    let fl = |v: f64| (v / step).floor() * step;
    let ce = |v: f64| (v / step).ceil() * step;
    let r = [[fl(lo[0] - pad), ce(hi[0] + pad), step], [fl(lo[1] - pad), ce(hi[1] + pad), step], [0.0, hi[2].max(1.0), 1.0]];
    let centre = Vec3::new((lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0);
    let rad = Vec3::new(hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]).len() / 2.0;
    let mut cam0 = camera_from(&a.camera, rect, centre, rad, 24.0, 42.0)?;
    let labels = a.labels.unwrap_or(true);
    let toward = Vec3::new(cam0.azimuth_deg.to_radians().cos(), cam0.azimuth_deg.to_radians().sin(), 0.0);
    let near_c = Vec3::new(if toward.x >= 0.0 { hi[0] } else { lo[0] }, if toward.y >= 0.0 { hi[1] } else { lo[1] }, 0.0);
    if a.camera.as_ref().and_then(|c| c.distance).is_none() {
        fit_labelled(&mut cam0, &pts_all, near_c, if labels { 72.0 } else { 0.0 }, rect);
    }

    let nfaces = plan.faces.len();
    let build = |t: f64| -> Scene3d {
        let mut sc = Scene3d::new(cam0.key_light(), flat);
        if a.floor.unwrap_or(!flat) {
            add_floor(&mut sc, r, 0.0);
        } else if !flat {
            sc.floor_z = Some(0.0);
        }
        let faces: Vec<Face> = plan
            .pose(t)
            .into_iter()
            .enumerate()
            .map(|(i, p)| {
                let mut f = Face::new(p);
                f.color = Some(if i == 0 { GOLD } else { shade(side_col, if i % 2 == 0 { 0.9 } else { 1.0 }) });
                f
            })
            .collect();
        let mut m = Mesh::new(faces, side_col);
        m.cull = Cull::None;
        m.edge = Some((shade(side_col, 0.35), 2.0));
        m.compact = t < 1e-9;
        m.shadow = true;
        sc.add_mesh(m);
        if labels {
            let lines = [
                (format!("Net of a {}: {} faces", k.kind.name().to_lowercase(), nfaces), WHITE, 26.0),
                (format!("net area {} = surface area ({})", trim(net_area), st), GREY, 20.0),
            ];
            for (j, (txt, c, size)) in lines.into_iter().enumerate() {
                let mut lb = Label::new(near_c, &txt, c);
                lb.size = size;
                lb.dy = 34.0 + 30.0 * j as f64;
                lb.bias = -1000.0;
                sc.add_label(lb);
            }
        }
        sc
    };
    let scenes: Vec<Scene3d> = ts.iter().map(|t| build(*t)).collect();
    let views: Vec<(&Scene3d, &Camera)> = scenes.iter().map(|sc| (sc, &cam0)).collect();
    let start = a.begin.unwrap_or_else(|| super::physics::default_start(s.doc(), None));
    if !(start.is_finite() && start >= 0.0) {
        return Err("begin must be a time >= 0".into());
    }
    let nframes = views.len();
    let (groups, count, end) = s.edit(|d| {
        super::physics::fresh_check(d, &base)?;
        if !flat {
            put_backdrop(d, &format!("{base}_bg"))?;
        }
        emit_views(d, &base, &views, start, start + delay, fps)
    })?;
    let mut out = Outcome::new(format!("net `{base}` of a {}: {nfaces} faces, area {} = surface area, {count} objects in {nframes} view(s)", k.kind.name().to_lowercase(), trim(net_area)));
    out.created = groups.iter().cloned().chain((!flat).then(|| format!("{base}_bg"))).collect();
    out.data = json!({
        "kind": k.kind.name().to_lowercase(), "faces": nfaces, "face_areas": face_areas, "net_area": net_area, "surface_area": sa,
        "area_text": st, "area_matches": area_matches, "frames": nframes, "objects": count, "groups": groups,
        "camera": {"azimuth": cam0.azimuth_deg, "elevation": cam0.elevation_deg, "distance": cam0.distance},
        "start": start, "end": (end * 1000.0).round() / 1000.0,
    });
    Ok(out)
}
