//! `solid3d` (toolset graph): solids (cube, cuboid, prism, cylinder, cone, sphere, pyramid) in the 3D world of
//! `geom3d`: Lambert shading, smooth normals on curved parts, edges, soft floor shadow, optional axes, and the
//! mensuration labels V and S computed in exact closed form (checked against the `cas` evaluator).
use super::legacy::CasArgs;
use super::world3d::{add_axes, add_floor, ease, emit_frames, put_backdrop, CameraArgs, OrbitArgs};
use crate::geom3d::*;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::session::Session;
use crate::solids::*;
use crate::tool;
use crate::types::Color;
use serde_json::{json, Value};

#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Solid3dArgs {
    /// Wanted id (default `s3d`); objects `<id>_<k>`, group `<id>` (`<id>_f<j>` per orbit snapshot).
    pub id: Option<String>,
    /// "2.5d" (default: navy backdrop, key light, shading, soft shadows) or "flat".
    pub style: Option<String>,
    /// Canvas region [x, y, w, h] (default: the frame below a 60 px title strip).
    pub rect: Option<[f64; 4]>,
    /// The solids (1 to 8). Without `position` they stand in a row along y (left to right for the default camera), centred on the origin.
    pub solids: Vec<SolidIn>,
    /// Draw 3D axes with ticks and labels (default false).
    pub axes: Option<bool>,
    /// Floor grid at z = 0 that catches shadows (default true in 2.5d).
    pub floor: Option<bool>,
    /// Show the name, V and S labels under each solid (default true; a solid's own `labels` overrides).
    pub labels: Option<bool>,
    /// Segments round curved surfaces (default 64, 12 to 120; sphere rings = three quarters of it).
    pub segments: Option<usize>,
    pub camera: Option<CameraArgs>,
    pub orbit: Option<OrbitArgs>,
    /// Scene time the solids appear (default: end of the timeline so far).
    pub begin: Option<f64>,
}

#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SolidIn {
    /// cube | cuboid | prism | cylinder | cone | sphere | pyramid
    pub kind: String,
    /// Cube edge (default 2); for prism and pyramid the side of the base polygon (alternative to `radius`).
    pub side: Option<f64>,
    /// Cuboid width (x, default 3), depth (y, default 2) and height (z, default 2); also `height` for prisms, cylinders, cones, pyramids (default 2.5).
    pub width: Option<f64>,
    pub depth: Option<f64>,
    pub height: Option<f64>,
    /// Cylinder, cone, sphere radius; circumradius of the base for prism and pyramid (default 1.2; sphere 1.5).
    pub radius: Option<f64>,
    /// Base polygon sides for prism (default 3) and pyramid (default 4).
    pub sides: Option<usize>,
    /// Centre of the bottom face [x, y, z] (a sphere rests on this point).
    pub position: Option<[f64; 3]>,
    pub color: Option<String>,
    /// Name label (default the kind; "" hides it).
    pub name: Option<String>,
    /// Show V and S for this solid.
    pub labels: Option<bool>,
    /// Draw the edges (default true for solids with flat faces and for the rims).
    pub edges: Option<bool>,
}

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("solid3d", "graph", 2, "3D solids on the 2D canvas through the geom3d projector (same camera, backdrop, key light, soft floor shadows and `style` as world3d). `solids`: [{kind: cube|cuboid|prism|cylinder|cone|sphere|pyramid, side, width, depth, height, radius, sides, position (bottom centre), color, name, labels, edges}] (cube: `side`; cuboid: width, depth, height; prism/pyramid: `sides` + `radius` (circumradius) or `side`; cylinder/cone: radius, height; sphere: radius). Curved parts use smooth normals (`segments`, default 64). Labels show the name plus V and S in exact form where cheap (\"V = 16π ≈ 50.27\"); volume and surface area come from exact closed forms in Rust and are cross-checked with the `cas` evaluator (cube a^3, 6a^2; cuboid; prism A h, 2A+Ph; cylinder pi r^2 h, 2 pi r (r+h); cone pi r^2 h/3, pi r (r+slant); sphere 4/3 pi r^3, 4 pi r^2; pyramid A h/3, A+P slant/2). Solids are drawn as units, so neighbours order correctly. `axes` (default false), `floor`, `labels`, `camera`, `orbit` as in world3d. Net/unfolding is not implemented. Returns data {solids:[{kind, volume, surface_area, volume_text, area_text, cas_check}], frames, objects, camera, start, end}.", Solid3dArgs, r#"{"solids":[{"kind":"cylinder","radius":2,"height":4},{"kind":"sphere","radius":1.5}]}"#, solid3d)]
}

fn col(pal: &crate::types::Palette, c: &Option<String>, dflt: &str) -> Result<Rgb> {
    let hexs = Color(c.clone().unwrap_or_else(|| dflt.to_string())).resolve(pal)?;
    parse_rgb(&hexs).ok_or_else(|| ToolError(format!("bad colour `{hexs}`")))
}

const PALETTE: [&str; 6] = ["#5aa0ff", "#ff8a65", "#7ad9a0", "#c792ea", "#ffd166", "#4dd0e1"];
const WHITE: Rgb = [0xf2, 0xf5, 0xff];
const GREY: Rgb = [0xcf, 0xd8, 0xea];

fn pos_num(v: Option<f64>, dflt: f64, what: &str) -> Result<f64> {
    let x = v.unwrap_or(dflt);
    if x.is_finite() && x > 0.0 && x < 1000.0 {
        Ok(x)
    } else {
        Err(ToolError(format!("{what} must be a number above 0")))
    }
}

/// Resolve one solid's dimensions with defaults.
pub fn dims_of(s: &SolidIn) -> Result<Dims> {
    let kind = Kind::parse(&s.kind).ok_or_else(|| ToolError(format!("unknown solid kind `{}` (cube, cuboid, prism, cylinder, cone, sphere, pyramid)", s.kind)))?;
    let mut d = Dims { kind, w: 0.0, d: 0.0, h: 0.0, r: 0.0, n: 0 };
    match kind {
        Kind::Cube => {
            let a = pos_num(s.side, 2.0, "side")?;
            (d.w, d.d, d.h) = (a, a, a);
        }
        Kind::Cuboid => {
            d.w = pos_num(s.width, 3.0, "width")?;
            d.d = pos_num(s.depth, 2.0, "depth")?;
            d.h = pos_num(s.height, 2.0, "height")?;
        }
        Kind::Sphere => d.r = pos_num(s.radius, 1.5, "radius")?,
        Kind::Cylinder | Kind::Cone => {
            d.r = pos_num(s.radius, 1.2, "radius")?;
            d.h = pos_num(s.height, 2.5, "height")?;
        }
        Kind::Prism | Kind::Pyramid => {
            d.n = s.sides.unwrap_or(if kind == Kind::Prism { 3 } else { 4 });
            if !(3..=24).contains(&d.n) {
                return Err("sides must be between 3 and 24".into());
            }
            d.h = pos_num(s.height, 2.5, "height")?;
            d.r = match s.side {
                Some(a) => pos_num(Some(a), 1.0, "side")? / (2.0 * (std::f64::consts::PI / d.n as f64).sin()),
                None => pos_num(s.radius, 1.2, "radius")?,
            };
        }
    }
    Ok(d)
}

/// Evaluate the closed form through the `cas` tool's evaluator: (volume, surface area). None when it cannot be parsed.
pub fn cas_mensuration(k: &Dims) -> Option<(f64, f64)> {
    let (v, s) = match k.kind {
        Kind::Cube => ("w^3", "6*w^2"),
        Kind::Cuboid => ("w*d*h", "2*(w*d+w*h+d*h)"),
        Kind::Prism => ("(n/2*r^2*sin(2*pi/n))*h", "2*(n/2*r^2*sin(2*pi/n))+n*2*r*sin(pi/n)*h"),
        Kind::Cylinder => ("pi*r^2*h", "2*pi*r*(r+h)"),
        Kind::Cone => ("pi*r^2*h/3", "pi*r*(r+sqrt(r^2+h^2))"),
        Kind::Sphere => ("4/3*pi*r^3", "4*pi*r^2"),
        Kind::Pyramid => ("(n/2*r^2*sin(2*pi/n))*h/3", "(n/2*r^2*sin(2*pi/n))+n*2*r*sin(pi/n)*sqrt(h^2+(r*cos(pi/n))^2)/2"),
    };
    let vars: std::collections::BTreeMap<String, f64> = [("w", k.w), ("d", k.d), ("h", k.h), ("r", k.r), ("n", k.n as f64)].iter().map(|(a, b)| (a.to_string(), *b)).collect();
    let run = |e: &str| -> Option<f64> {
        let a = CasArgs { op: "evaluate".into(), expr: e.into(), var: None, other: None, vars: Some(vars.clone()), lo: None, hi: None };
        super::cas::run_cas(&a).ok()?.data["value"].as_f64()
    };
    Some((run(v)?, run(s)?))
}

fn nice_step(span: f64) -> f64 {
    if span <= 14.0 {
        1.0
    } else if span <= 28.0 {
        2.0
    } else {
        5.0
    }
}

fn solid3d(s: &mut Session, a: Solid3dArgs) -> Result<Outcome> {
    let base = a.id.clone().unwrap_or_else(|| "s3d".into());
    let flat = match a.style.as_deref().map(str::to_lowercase).as_deref() {
        None | Some("2.5d") | Some("25d") => false,
        Some("flat") => true,
        Some(o) => return Err(ToolError(format!("unknown style `{o}` (`2.5d` (default) or `flat`)"))),
    };
    if a.solids.is_empty() || a.solids.len() > 8 {
        return Err("`solids` needs 1 to 8 entries".into());
    }
    let seg = a.segments.unwrap_or(64);
    if !(12..=120).contains(&seg) {
        return Err("segments must be between 12 and 120".into());
    }
    let pal = s.palette().clone();
    let (vw, vh) = (s.scene().pointer("/viewport/w").and_then(Value::as_f64).unwrap_or(1280.0), s.scene().pointer("/viewport/h").and_then(Value::as_f64).unwrap_or(720.0));
    let rect = a.rect.unwrap_or([0.0, 60.0, vw, vh - 60.0]);
    if !(rect.iter().all(|v| v.is_finite()) && rect[2] > 100.0 && rect[3] > 100.0) {
        return Err("rect must be [x, y, w, h] with w and h above 100".into());
    }
    // dims and positions
    let dims: Vec<Dims> = a.solids.iter().map(dims_of).collect::<Result<_>>()?;
    let exts: Vec<(f64, f64)> = dims.iter().map(extent).collect();
    // each solid gets at least 3 units of row so the labels under neighbours do not touch
    let slot: Vec<f64> = exts.iter().map(|e| (2.0 * e.0).max(3.0)).collect();
    let gap = 0.5;
    let total: f64 = slot.iter().sum::<f64>() + gap * (exts.len() as f64 - 1.0);
    let mut cursor = -total / 2.0;
    let mut pos: Vec<Vec3> = vec![];
    for (i, sol) in a.solids.iter().enumerate() {
        let p = match sol.position {
            Some(p) if p.iter().all(|v| v.is_finite()) => Vec3::from_arr(p),
            Some(_) => return Err(ToolError(format!("solids[{i}].position must be finite"))),
            None => Vec3::new(0.0, cursor + slot[i] / 2.0, 0.0),
        };
        cursor += slot[i] + gap;
        pos.push(p);
    }
    // bounds
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for (p, e) in pos.iter().zip(&exts) {
        for k in 0..3 {
            let (a0, a1) = match k {
                2 => (p.z, p.z + e.1),
                _ => ([p.x, p.y][k] - e.0, [p.x, p.y][k] + e.0),
            };
            lo[k] = lo[k].min(a0);
            hi[k] = hi[k].max(a1);
        }
    }
    let pad = 0.5_f64.max((hi[0] - lo[0]).max(hi[1] - lo[1]) * 0.03);
    let step = nice_step((hi[0] - lo[0]).max(hi[1] - lo[1]) + 2.0 * pad);
    let fl = |v: f64| (v / step).floor() * step;
    let ce = |v: f64| (v / step).ceil() * step;
    let r = [[fl(lo[0] - pad), ce(hi[0] + pad), step], [fl(lo[1] - pad), ce(hi[1] + pad), step], [lo[2].min(0.0), (hi[2] + 0.5).ceil().max(1.0), 1.0]];
    let centre = Vec3::new((lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0);
    let ca = a.camera.clone().unwrap_or(CameraArgs { azimuth: None, elevation: None, distance: None, fov: None, projection: None, target: None });
    let fov = ca.fov.unwrap_or(35.0);
    if !(5.0..=120.0).contains(&fov) {
        return Err("camera.fov must be between 5 and 120 degrees".into());
    }
    let projection = match ca.projection.as_deref() {
        None | Some("perspective") => Projection::Perspective,
        Some("orthographic") => Projection::Orthographic,
        Some(o) => return Err(ToolError(format!("unknown projection `{o}` (perspective or orthographic)"))),
    };
    let rad = Vec3::new(r[0][1] - r[0][0], r[1][1] - r[1][0], hi[2] - lo[2]).len() / 2.0;
    let mut cam0 = Camera {
        target: match ca.target {
            Some(t) if t.iter().all(|v| v.is_finite()) => Vec3::from_arr(t),
            Some(_) => return Err("camera.target must be finite".into()),
            None => centre,
        },
        distance: ca.distance.unwrap_or(rad / (fov.to_radians() / 2.0).sin()),
        azimuth_deg: ca.azimuth.unwrap_or(18.0),
        elevation_deg: ca.elevation.unwrap_or(22.0).clamp(-89.0, 89.0),
        fov_deg: fov,
        projection,
        viewport: Viewport { cx: rect[0] + rect[2] / 2.0, cy: rect[1] + rect[3] / 2.0, w: rect[2], h: rect[3] },
    };
    if !(cam0.distance.is_finite() && cam0.distance > 0.1) {
        return Err("camera.distance must be a number above 0.1".into());
    }
    if a.labels.unwrap_or(true) {
        cam0.viewport.cy -= 22.0; // room for the V and S lines under the solids
    }
    if ca.distance.is_none() {
        // fit the solids and a margin for the labels under them, not the whole floor
        let mut pts = vec![];
        for (p, e) in pos.iter().zip(&exts) {
            for (dx, dy, z) in [(-1.0, -1.0, 0.0), (1.0, -1.0, 0.0), (1.0, 1.0, 0.0), (-1.0, 1.0, 0.0), (0.0, 0.0, e.1)] {
                pts.push(Vec3::new(p.x + dx * e.0, p.y + dy * e.0, p.z + z));
            }
        }
        cam0.fit(&pts, 0.78);
        let near = cam0.distance;
        // ... but keep the (lit, shadow catching) floor inside the picture too
        if a.floor.unwrap_or(!flat) {
            let fc: Vec<Vec3> = [(0, 1), (1, 1), (1, 0), (0, 0)].iter().map(|(i, j)| Vec3::new(r[0][*i], r[1][*j], 0.0)).collect();
            cam0.fit(&fc, 0.97);
            cam0.distance = cam0.distance.max(near);
        }
    }
    let mut sc = Scene3d::new(cam0.key_light(), flat);
    if a.floor.unwrap_or(!flat) {
        add_floor(&mut sc, r, 0.0);
    } else if !flat {
        sc.floor_z = Some(0.0);
    }
    if a.axes.unwrap_or(false) {
        add_axes(&mut sc, r, &[]);
    }
    let toward = Vec3::new(cam0.azimuth_deg.to_radians().cos(), cam0.azimuth_deg.to_radians().sin(), 0.0);
    let mut results = vec![];
    for (i, sol) in a.solids.iter().enumerate() {
        let k = dims[i];
        let colour = col(&pal, &sol.color, PALETTE[i % PALETTE.len()])?;
        let mut faces = tessellate(&k, pos[i], seg);
        let edges = sol.edges.unwrap_or(true);
        let mut m = Mesh::new(std::mem::take(&mut faces), colour);
        m.compact = true;
        if edges {
            m.edge = Some((shade(colour, 0.42), 1.5));
        }
        sc.add_mesh(m);
        let (v, sa) = mensuration(&k);
        let (vt, st) = mensuration_text(&k);
        let cas = cas_mensuration(&k);
        let cas_ok = cas.map(|(cv, cs)| (cv - v).abs() <= 1e-9 * v.abs().max(1.0) && (cs - sa).abs() <= 1e-9 * sa.abs().max(1.0));
        if cas_ok == Some(false) {
            return Err(ToolError(format!("solids[{i}]: closed form disagrees with the cas evaluator ({cas:?} vs {v}, {sa})")));
        }
        let (er, eh) = exts[i];
        let name = sol.name.clone().unwrap_or_else(|| k.kind.name().to_string());
        let show = sol.labels.or(a.labels).unwrap_or(true);
        if !name.is_empty() {
            let mut lb = Label::new(pos[i] + Vec3::new(0.0, 0.0, eh), &name, WHITE);
            lb.size = 26.0;
            lb.dy = -22.0;
            lb.bias = -1000.0;
            sc.add_label(lb);
        }
        if show {
            for (j, (t, c)) in [(&vt, GREY), (&st, GREY)].iter().enumerate() {
                let mut lb = Label::new(pos[i] + toward * (er * 1.1), t, *c);
                lb.size = 20.0;
                lb.dy = 30.0 + 27.0 * j as f64;
                lb.bias = -1000.0;
                sc.add_label(lb);
            }
        }
        results.push(json!({"kind": sol.kind.to_lowercase(), "volume": v, "surface_area": sa, "volume_text": vt, "area_text": st,
            "cas_check": cas_ok, "position": [pos[i].x, pos[i].y, pos[i].z]}));
    }

    // camera path (as world3d)
    let (cams, fps, delay) = match &a.orbit {
        None => (vec![cam0], 10.0, 0.0),
        Some(o) => {
            if !(0.5..=30.0).contains(&o.duration) || !o.azimuth_to.is_finite() {
                return Err("orbit: duration must be 0.5 to 30 seconds and azimuth_to a number".into());
            }
            let fps = o.fps.unwrap_or(10.0);
            if !(2.0..=24.0).contains(&fps) {
                return Err("orbit.fps must be between 2 and 24".into());
            }
            let n = (o.duration * fps).round() as usize + 1;
            if n > 90 {
                return Err(ToolError(format!("the orbit needs {n} snapshots, more than 90: shorten `duration` or lower `fps`")));
            }
            let el1 = o.elevation_to.unwrap_or(cam0.elevation_deg).clamp(-89.0, 89.0);
            let cams = (0..n)
                .map(|j| {
                    let t = ease(j as f64 / (n - 1) as f64);
                    Camera { azimuth_deg: cam0.azimuth_deg + (o.azimuth_to - cam0.azimuth_deg) * t, elevation_deg: cam0.elevation_deg + (el1 - cam0.elevation_deg) * t, ..cam0 }
                })
                .collect::<Vec<_>>();
            (cams, fps, o.delay.unwrap_or(0.8).max(0.0))
        }
    };
    let start = a.begin.unwrap_or_else(|| super::physics::default_start(s.doc(), None));
    if !(start.is_finite() && start >= 0.0) {
        return Err("begin must be a time >= 0".into());
    }
    let nframes = cams.len();
    let (groups, count, end) = s.edit(|d| {
        super::physics::fresh_check(d, &base)?;
        if !flat {
            put_backdrop(d, &format!("{base}_bg"))?;
        }
        emit_frames(d, &base, &sc, &cams, start, start + delay, fps)
    })?;
    let mut out = Outcome::new(format!("{} solid(s) `{base}`: {count} objects in {nframes} view(s)", a.solids.len()));
    out.created = groups.iter().cloned().chain((!flat).then(|| format!("{base}_bg"))).collect();
    out.data = json!({
        "solids": results, "frames": nframes, "objects": count, "groups": groups,
        "camera": {"azimuth": cams[0].azimuth_deg, "elevation": cams[0].elevation_deg, "distance": cams[0].distance, "scale": (cams[0].scale() * 100.0).round() / 100.0},
        "start": start, "end": (end * 1000.0).round() / 1000.0,
    });
    Ok(out)
}
