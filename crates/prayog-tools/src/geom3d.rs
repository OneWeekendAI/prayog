//! Lightweight CPU 3D for the maths tools: project 3D geometry into the existing 2D scene IR (polygons, segments,
//! text). No GPU, no renderer change. Everything is drawn by the painter's algorithm: all primitives of a
//! [`Scene3d`] are collected, projected by one [`Camera`], sorted far to near and emitted as IR objects in that
//! order (the scene draws objects in list order).
//!
//! World space is right handed with z UP. The camera orbits `target` at `distance`; `azimuth` is measured in the
//! xy plane from +x towards +y, `elevation` above the xy plane (both degrees). Screen space is canvas pixels
//! (x right, y DOWN), the same space `text_add` positions use.
use serde_json::{json, Value};
use std::ops::{Add, Mul, Neg, Sub};

// ------------------------------------------------------------------ vectors

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub const ZERO: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 0.0 };
    pub const Z: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };
    pub const fn new(x: f64, y: f64, z: f64) -> Vec3 {
        Vec3 { x, y, z }
    }
    pub fn from_arr(a: [f64; 3]) -> Vec3 {
        Vec3::new(a[0], a[1], a[2])
    }
    pub fn dot(self, o: Vec3) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn cross(self, o: Vec3) -> Vec3 {
        Vec3::new(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }
    pub fn len(self) -> f64 {
        self.dot(self).sqrt()
    }
    /// Unit vector (the zero vector stays zero).
    pub fn norm(self) -> Vec3 {
        let l = self.len();
        if l < 1e-12 {
            Vec3::ZERO
        } else {
            self * (1.0 / l)
        }
    }
    pub fn lerp(self, o: Vec3, t: f64) -> Vec3 {
        self + (o - self) * t
    }
}
impl Add for Vec3 {
    type Output = Vec3;
    fn add(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}
impl Sub for Vec3 {
    type Output = Vec3;
    fn sub(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}
impl Mul<f64> for Vec3 {
    type Output = Vec3;
    fn mul(self, k: f64) -> Vec3 {
        Vec3::new(self.x * k, self.y * k, self.z * k)
    }
}
impl Neg for Vec3 {
    type Output = Vec3;
    fn neg(self) -> Vec3 {
        Vec3::new(-self.x, -self.y, -self.z)
    }
}

// ------------------------------------------------------------------ camera

/// Where the picture goes on the canvas: centre and size in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    pub cx: f64,
    pub cy: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Projection {
    Perspective,
    Orthographic,
}

/// A projected point: canvas pixels plus the distance along the view direction (bigger is farther).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Projected {
    pub x: f64,
    pub y: f64,
    pub depth: f64,
}

/// Orbit camera looking at `target`. `fov_deg` is the vertical field of view of the viewport; the orthographic
/// camera uses the same scale at the target plane so switching projection keeps the size of the picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    pub target: Vec3,
    pub distance: f64,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub fov_deg: f64,
    pub projection: Projection,
    pub viewport: Viewport,
}

/// Points nearer than this to the eye are not drawn.
pub const NEAR: f64 = 0.05;

impl Camera {
    /// Unit vector from the target to the eye.
    pub fn eye_dir(&self) -> Vec3 {
        let (az, el) = (self.azimuth_deg.to_radians(), self.elevation_deg.to_radians());
        Vec3::new(el.cos() * az.cos(), el.cos() * az.sin(), el.sin())
    }
    pub fn position(&self) -> Vec3 {
        self.target + self.eye_dir() * self.distance
    }
    /// (right, up, forward) unit vectors of the view.
    pub fn basis(&self) -> (Vec3, Vec3, Vec3) {
        let f = -self.eye_dir();
        let mut r = f.cross(Vec3::Z);
        if r.len() < 1e-9 {
            // looking straight down or up: pick the right vector from the azimuth
            let az = self.azimuth_deg.to_radians();
            r = Vec3::new(-az.sin(), az.cos(), 0.0);
        }
        let r = r.norm();
        (r, r.cross(f), f)
    }
    /// Focal length in pixels.
    pub fn focal(&self) -> f64 {
        (self.viewport.h / 2.0) / (self.fov_deg.to_radians() / 2.0).tan()
    }
    /// Pixels per world unit at the target plane.
    pub fn scale(&self) -> f64 {
        self.focal() / self.distance
    }
    /// Pixels per world unit for something at `depth`.
    pub fn px_per_unit(&self, depth: f64) -> f64 {
        match self.projection {
            Projection::Orthographic => self.scale(),
            Projection::Perspective => self.focal() / depth.max(NEAR),
        }
    }
    pub fn project(&self, p: Vec3) -> Projected {
        let (r, u, f) = self.basis();
        let d = p - self.position();
        let (xv, yv, zv) = (d.dot(r), d.dot(u), d.dot(f));
        let (kx, depth) = match self.projection {
            Projection::Orthographic => (self.scale(), zv),
            Projection::Perspective => (self.focal() / zv.max(NEAR), zv),
        };
        Projected { x: self.viewport.cx + kx * xv, y: self.viewport.cy - kx * yv, depth }
    }
    /// A light direction (towards the light) that is upper-left of the view for this camera: the key light.
    pub fn key_light(&self) -> Vec3 {
        let (r, u, f) = self.basis();
        (-r * 0.55 + u * 0.75 - f * 0.45).norm()
    }
}

// ------------------------------------------------------------------ shading

pub type Rgb = [u8; 3];

pub fn parse_rgb(hex: &str) -> Option<Rgb> {
    let h = hex.strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

pub fn hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// Scale a colour by a light factor: below 1 darkens, above 1 lifts towards white.
pub fn shade(c: Rgb, f: f64) -> Rgb {
    let m = |v: u8| -> u8 {
        let v = v as f64;
        let o = if f <= 1.0 { v * f } else { v + (255.0 - v) * (f - 1.0).min(1.0) };
        o.round().clamp(0.0, 255.0) as u8
    };
    [m(c[0]), m(c[1]), m(c[2])]
}

/// Lambert light factor for a unit normal and a unit direction to the light: 0.5 (ambient) up to 1.1.
pub fn lambert(n: Vec3, to_light: Vec3) -> f64 {
    0.5 + 0.6 * n.dot(to_light).max(0.0)
}

// ------------------------------------------------------------------ primitives

#[derive(Debug, Clone, PartialEq)]
pub struct Face {
    pub pts: Vec<Vec3>,
    /// Optional per-vertex unit normals (smooth shading of curved solids): shading uses their average, culling still
    /// uses the geometric normal.
    pub normals: Option<Vec<Vec3>>,
    /// The mesh outline (`Mesh::edge`) is drawn round this face (default true).
    pub outline: bool,
    /// Own base colour (height maps); the mesh colour when None.
    pub color: Option<Rgb>,
}

impl Face {
    pub fn new(pts: Vec<Vec3>) -> Face {
        Face { pts, normals: None, outline: true, color: None }
    }
    /// With per-vertex shading normals (same count and order as the points).
    pub fn with_normals(mut self, n: Vec<Vec3>) -> Face {
        if n.len() == self.pts.len() {
            self.normals = Some(n);
        }
        self
    }
    pub fn centroid(&self) -> Vec3 {
        let s = self.pts.iter().fold(Vec3::ZERO, |a, p| a + *p);
        s * (1.0 / self.pts.len().max(1) as f64)
    }
    /// Unit normal from the winding (Newell's method): counter-clockwise seen from outside points outwards.
    pub fn normal(&self) -> Vec3 {
        let mut n = Vec3::ZERO;
        for i in 0..self.pts.len() {
            let (a, b) = (self.pts[i], self.pts[(i + 1) % self.pts.len()]);
            n = n + Vec3::new((a.y - b.y) * (a.z + b.z), (a.z - b.z) * (a.x + b.x), (a.x - b.x) * (a.y + b.y));
        }
        n.norm()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cull {
    /// Draw both sides (planes, open surfaces); the shading normal flips towards the viewer.
    None,
    /// Skip faces turned away from the viewer (closed solids).
    Back,
}

/// A set of faces drawn and shaded together.
#[derive(Debug, Clone, PartialEq)]
pub struct Mesh {
    pub faces: Vec<Face>,
    pub color: Rgb,
    pub opacity: f64,
    pub cull: Cull,
    /// Lambert shading (off: every face has the plain colour).
    pub shaded: bool,
    /// Outline colour and width in px (None: no outline, only a hairline in the face colour that hides seams).
    pub edge: Option<(Rgb, f64)>,
    /// Casts a soft shadow on the floor.
    pub shadow: bool,
    /// Draw layer: 0 floor (below shadows), 2 normal (default).
    pub layer: u8,
    /// Added to the sort depth (negative: drawn later, nearer).
    pub bias: f64,
    /// Grid lines drawn on top of the mesh (planes, floors), in the colour `grid_color`.
    pub grid: Vec<[Vec3; 2]>,
    pub grid_color: Rgb,
    /// A closed convex solid sorted as ONE unit: its faces keep their order among themselves but sit at the depth of the
    /// solid's centre against other primitives (fixes the centroid-sort mis-order between neighbouring solids).
    pub compact: bool,
}

impl Mesh {
    pub fn new(faces: Vec<Face>, color: Rgb) -> Mesh {
        Mesh { faces, color, opacity: 1.0, cull: Cull::Back, shaded: true, edge: None, shadow: true, layer: 2, bias: 0.0, grid: vec![], grid_color: [255, 255, 255], compact: false }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Polyline {
    pub pts: Vec<Vec3>,
    pub color: Rgb,
    pub width: f64,
    pub opacity: f64,
    /// Arrowhead at the last point.
    pub arrow: bool,
    pub layer: u8,
    pub bias: f64,
}

impl Polyline {
    pub fn new(pts: Vec<Vec3>, color: Rgb, width: f64) -> Polyline {
        Polyline { pts, color, width, opacity: 1.0, arrow: false, layer: 2, bias: 0.0 }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Label {
    pub pos: Vec3,
    pub text: String,
    pub size: f64,
    pub color: Rgb,
    /// "left" | "center" | "right" of the anchor.
    pub align: &'static str,
    /// Pixel offset from the projected anchor (y down).
    pub dx: f64,
    pub dy: f64,
    pub bias: f64,
    /// Slide the label (in screen space, away from the picture's middle) until it clears the projected outline of
    /// every normal-layer mesh, so it never sits on a surface; it is then drawn on top.
    pub avoid: bool,
}

impl Label {
    pub fn new(pos: Vec3, text: &str, color: Rgb) -> Label {
        Label { pos, text: text.to_string(), size: 22.0, color, align: "center", dx: 0.0, dy: 0.0, bias: 0.0, avoid: false }
    }
}

/// A ball: a shaded disc of world radius `radius` that always faces the camera.
#[derive(Debug, Clone, PartialEq)]
pub struct Dot {
    pub pos: Vec3,
    pub radius: f64,
    pub color: Rgb,
    pub shadow: bool,
    pub bias: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Prim {
    Mesh(Mesh),
    Polyline(Polyline),
    Label(Label),
    Dot(Dot),
}

// ------------------------------------------------------------------ scene

/// Look switches. `flat`: no shading, no shadows, no gradients (the `style:"flat"` option).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub flat: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Scene3d {
    pub prims: Vec<Prim>,
    /// Unit direction towards the light (world space). Set from `Camera::key_light` for the start camera so the
    /// light stays fixed while the camera orbits.
    pub light: Vec3,
    /// Height of the floor that receives shadows (None: no shadows).
    pub floor_z: Option<f64>,
    pub look: Look,
    /// World points whose position is an expression of time and scene variables (`[x, y, z]` as expression text):
    /// keyed by the exact bits of the point as drawn at the reference time. Only used when the scene is written
    /// through a `RigPath` (`to_ir_rig`).
    pub live: std::collections::HashMap<[u64; 3], [String; 3]>,
}

/// Map key of a world point (exact bits).
pub fn live_key(p: Vec3) -> [u64; 3] {
    [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()]
}

/// What one drawn thing is, in screen space.
#[derive(Debug, Clone, PartialEq)]
pub enum Draw {
    Polygon { pts: Vec<[f64; 2]>, fill: Rgb, opacity: f64, edge: Option<(Rgb, f64)>, shadow: bool },
    Segment { a: [f64; 2], b: [f64; 2], color: Rgb, width: f64, opacity: f64, arrow: bool },
    Text { at: [f64; 2], text: String, size: f64, color: Rgb, align: &'static str },
    Disc { c: [f64; 2], r: f64, color: Rgb },
}

/// One projected primitive in the draw list. List order is draw order (first drawn first).
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub layer: u8,
    pub depth: f64,
    pub draw: Draw,
    /// World-space polygon of a free (non-compact, normal layer) mesh face: lets `render` repair the centroid order.
    pub world: Option<Vec<Vec3>>,
    /// World points behind the 2D vertices (polygon corners, segment ends, text anchor, disc centre): lets an orbit
    /// re-project the item in closed form for any camera.
    pub src: Vec<Vec3>,
    /// World radius of a disc.
    pub wr: f64,
}

impl Scene3d {
    pub fn new(light: Vec3, flat: bool) -> Scene3d {
        Scene3d { prims: vec![], light: light.norm(), floor_z: None, look: Look { flat }, live: Default::default() }
    }
    /// Declare that the world point `p` (as drawn) moves as the expressions `e` say.
    pub fn set_live(&mut self, p: Vec3, e: [String; 3]) {
        self.live.insert(live_key(p), e);
    }
    pub fn add(&mut self, p: Prim) -> &mut Self {
        self.prims.push(p);
        self
    }
    pub fn add_mesh(&mut self, m: Mesh) -> &mut Self {
        self.add(Prim::Mesh(m))
    }
    pub fn add_polyline(&mut self, p: Polyline) -> &mut Self {
        self.add(Prim::Polyline(p))
    }
    pub fn add_label(&mut self, l: Label) -> &mut Self {
        self.add(Prim::Label(l))
    }
    pub fn add_dot(&mut self, d: Dot) -> &mut Self {
        self.add(Prim::Dot(d))
    }

    /// Project everything and sort it: floor layer, shadows, then far to near. Faces behind the eye are dropped,
    /// back faces of `Cull::Back` meshes are dropped.
    pub fn render(&self, cam: &Camera) -> Vec<Item> {
        let flat = self.look.flat;
        let eye = cam.position();
        let (_, _, fwd) = cam.basis();
        let mut items: Vec<Item> = vec![];
        let mut avoid: Vec<usize> = vec![];
        for p in &self.prims {
            match p {
                Prim::Mesh(m) => {
                    let first = items.len();
                    for f in &m.faces {
                        if f.pts.len() < 3 {
                            continue;
                        }
                        let pr: Vec<Projected> = f.pts.iter().map(|q| cam.project(*q)).collect();
                        if pr.iter().any(|q| q.depth < NEAR) {
                            continue;
                        }
                        let c = f.centroid();
                        let mut n = f.normal();
                        let view = match cam.projection {
                            Projection::Perspective => (eye - c).norm(),
                            Projection::Orthographic => -fwd,
                        };
                        let facing = n.dot(view);
                        if facing < 0.0 {
                            if m.cull == Cull::Back {
                                continue;
                            }
                            n = -n;
                        }
                        if let Some(vn) = &f.normals {
                            let sn = vn.iter().fold(Vec3::ZERO, |a, q| a + *q).norm();
                            if sn.len() > 0.5 {
                                n = if facing < 0.0 { -sn } else { sn };
                            }
                        }
                        let base = f.color.unwrap_or(m.color);
                        let fill = if m.shaded && !flat { shade(base, lambert(n, self.light)) } else { base };
                        let depth = pr.iter().map(|q| q.depth).sum::<f64>() / pr.len() as f64 + m.bias;
                        items.push(Item {
                            layer: m.layer,
                            depth,
                            draw: Draw::Polygon { pts: pr.iter().map(|q| [q.x, q.y]).collect(), fill, opacity: m.opacity, edge: if f.outline { m.edge } else { None }, shadow: false },
                            world: if !m.compact && m.layer == 2 && m.bias == 0.0 { Some(f.pts.clone()) } else { None },
                            src: f.pts.clone(),
                            wr: 0.0,
                        });
                    }
                    if m.compact && items.len() > first {
                        let md = items[first..].iter().map(|i| i.depth).sum::<f64>() / (items.len() - first) as f64;
                        for it in &mut items[first..] {
                            it.depth = md + (it.depth - md) * 1e-3;
                        }
                    }
                    // grid lines sit just in front of the mesh's own faces
                    if let Some(top) = items.iter().rev().find(|i| i.layer == m.layer && matches!(i.draw, Draw::Polygon { .. })).map(|i| i.depth) {
                        for g in &m.grid {
                            let (a, b) = (cam.project(g[0]), cam.project(g[1]));
                            if a.depth < NEAR || b.depth < NEAR {
                                continue;
                            }
                            items.push(Item { layer: m.layer, depth: top - 1e-3, draw: Draw::Segment { a: [a.x, a.y], b: [b.x, b.y], color: m.grid_color, width: 1.2, opacity: 0.5, arrow: false }, world: None, src: vec![g[0], g[1]], wr: 0.0 });
                        }
                    }
                    if m.shadow && !flat {
                        if let Some(h) = self.shadow_of(cam, m.faces.iter().flat_map(|f| f.pts.iter().copied()), 0.4 + 0.6 * m.opacity) {
                            items.push(h);
                        }
                    }
                }
                Prim::Polyline(l) => {
                    for w in l.pts.windows(2) {
                        let (a, b) = (cam.project(w[0]), cam.project(w[1]));
                        if a.depth < NEAR || b.depth < NEAR {
                            continue;
                        }
                        let last = std::ptr::eq(&w[1], l.pts.last().unwrap());
                        items.push(Item {
                            layer: l.layer,
                            depth: (a.depth + b.depth) / 2.0 + l.bias,
                            draw: Draw::Segment { a: [a.x, a.y], b: [b.x, b.y], color: l.color, width: l.width, opacity: l.opacity, arrow: l.arrow && last },
                            world: None,
                            src: vec![w[0], w[1]],
                            wr: 0.0,
                        });
                    }
                }
                Prim::Label(l) => {
                    let q = cam.project(l.pos);
                    if q.depth < NEAR {
                        continue;
                    }
                    items.push(Item {
                        layer: 2,
                        depth: q.depth + l.bias,
                        draw: Draw::Text { at: [q.x + l.dx, q.y + l.dy], text: l.text.clone(), size: l.size, color: l.color, align: l.align },
                        world: None,
                        src: vec![l.pos],
                        wr: 0.0,
                    });
                    if l.avoid {
                        avoid.push(items.len() - 1);
                    }
                }
                Prim::Dot(d) => {
                    let q = cam.project(d.pos);
                    if q.depth < NEAR {
                        continue;
                    }
                    items.push(Item { layer: 2, depth: q.depth + d.bias, draw: Draw::Disc { c: [q.x, q.y], r: d.radius * cam.px_per_unit(q.depth), color: d.color }, world: None, src: vec![d.pos], wr: d.radius });
                    if d.shadow && !flat {
                        // a ball's shadow: the hull of a ring of points around it
                        let ring = (0..12).map(|k| {
                            let a = k as f64 / 12.0 * std::f64::consts::TAU;
                            d.pos + Vec3::new(a.cos(), a.sin(), 0.0) * d.radius
                        });
                        if let Some(h) = self.shadow_of(cam, ring.chain(std::iter::once(d.pos)), 1.0) {
                            items.push(h);
                        }
                    }
                }
            }
        }
        // layer first (floor 0, shadows 1, normal 2), then far (large depth) before near; stable for ties
        clear_labels(&mut items, &avoid);
        items.sort_by(|a, b| a.layer.cmp(&b.layer).then(b.depth.partial_cmp(&a.depth).unwrap_or(std::cmp::Ordering::Equal)));
        fix_order(&mut items, cam);
        items
    }

    /// The soft floor shadow of a point cloud: its points slid along the light onto the floor, convex hull.
    fn shadow_of(&self, cam: &Camera, pts: impl Iterator<Item = Vec3>, strength: f64) -> Option<Item> {
        let fz = self.floor_z?;
        if self.light.z < 0.15 {
            return None;
        }
        let slid: Vec<Vec3> = pts.filter(|p| p.z >= fz - 1e-9).map(|p| p - self.light * ((p.z - fz) / self.light.z)).collect();
        let proj: Vec<Projected> = slid.iter().map(|p| cam.project(*p)).collect();
        let keep: Vec<usize> = (0..proj.len()).filter(|&i| proj[i].depth >= NEAR).collect();
        let (slid, proj): (Vec<Vec3>, Vec<Projected>) = (keep.iter().map(|&i| slid[i]).collect(), keep.iter().map(|&i| proj[i]).collect());
        if proj.len() < 3 {
            return None;
        }
        let hull = convex_hull(&proj.iter().map(|q| [q.x, q.y]).collect::<Vec<_>>());
        let src: Vec<Vec3> = hull.iter().filter_map(|h| proj.iter().position(|q| q.x == h[0] && q.y == h[1]).map(|i| slid[i])).collect();
        if hull.len() < 3 {
            return None;
        }
        let depth = proj.iter().map(|q| q.depth).sum::<f64>() / proj.len() as f64;
        Some(Item { layer: 1, depth, draw: Draw::Polygon { pts: hull, fill: [0, 0, 0], opacity: 0.32 * strength, edge: None, shadow: true }, world: None, src, wr: 0.0 })
    }
}

/// Per free face: normal, centroid, screen bounding box, size.
type FaceInfo = (Vec3, Vec3, [f64; 4], f64);

/// Most free polygons for which `fix_order` runs (it compares pairs, so it is quadratic).
const FIX_MAX: usize = 1500;

fn bbox(pts: &[[f64; 2]]) -> [f64; 4] {
    pts.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])])
}

/// Repair the far-to-near order where sorting by centroid depth fails (a large face with a small one in front of or
/// behind a far part of it). For two free faces that overlap on screen, the plane of one tells which is in front: a face
/// whose corners all lie on the eye side of the other's plane must be drawn after it. Moves at most a few passes.
fn fix_order(items: &mut Vec<Item>, cam: &Camera) {
    let free: Vec<usize> = (0..items.len()).filter(|&i| items[i].world.is_some()).collect();
    if free.len() < 2 || free.len() > FIX_MAX {
        return;
    }
    let eye = cam.position();
    let (_, _, fwd) = cam.basis();
    let info = |it: &Item| -> Option<FaceInfo> {
        let f = Face::new(it.world.clone()?);
        let Draw::Polygon { pts, .. } = &it.draw else { return None };
        let scale = f.pts.iter().map(|p| (*p - f.pts[0]).len()).fold(0.0, f64::max).max(1e-9);
        Some((f.normal(), f.centroid(), bbox(pts), scale))
    };
    // signed distances of `p`'s corners from the plane of `q`, positive on the eye side
    let side = |q: &FaceInfo, pts: &[Vec3]| -> (f64, f64) {
        let to_eye = match cam.projection {
            Projection::Perspective => (eye - q.1).norm(),
            Projection::Orthographic => -fwd,
        };
        let s = if q.0.dot(to_eye) < 0.0 { -1.0 } else { 1.0 };
        let d: Vec<f64> = pts.iter().map(|p| s * q.0.dot(*p - q.1)).collect();
        (d.iter().cloned().fold(f64::MAX, f64::min), d.iter().cloned().fold(f64::MIN, f64::max))
    };
    let mut inf: Vec<Option<FaceInfo>> = items.iter().map(info).collect();
    // each move fixes one pair; the cap keeps cyclic overlaps from looping
    for _ in 0..free.len().min(300) * 2 {
        let free: Vec<usize> = (0..items.len()).filter(|&i| items[i].world.is_some()).collect();
        let mut found = None;
        'scan: for (k, &i) in free.iter().enumerate() {
            let Some(pi) = &inf[i] else { continue };
            for &j in &free[k + 1..] {
                let Some(qj) = &inf[j] else { continue };
                let (a, b) = (pi.2, qj.2);
                if a[0] > b[2] || b[0] > a[2] || a[1] > b[3] || b[1] > a[3] {
                    continue;
                }
                let eps = 1e-6 * pi.3.max(qj.3);
                // i is drawn first; wrong when i lies wholly in front of j's plane and j is not wholly in front of i's
                let (imin, _) = side(qj, items[i].world.as_ref().unwrap());
                let (jmin, _) = side(pi, items[j].world.as_ref().unwrap());
                if imin > eps && jmin <= eps {
                    found = Some((i, j));
                    break 'scan;
                }
            }
        }
        let Some((i, j)) = found else { break };
        let it = items.remove(i);
        items.insert(j, it);
        let f = inf.remove(i);
        inf.insert(j, f);
    }
}

/// Move the labels at `avoid` (indices into `items`) out of the projected outline of the normal-layer meshes.
fn clear_labels(items: &mut [Item], avoid: &[usize]) {
    if avoid.is_empty() {
        return;
    }
    let mut cloud: Vec<[f64; 2]> = vec![];
    for it in items.iter() {
        if let (2, Draw::Polygon { pts, shadow: false, .. }) = (it.layer, &it.draw) {
            cloud.extend(pts.iter().copied());
        }
    }
    let hull = convex_hull(&cloud);
    if hull.len() < 3 {
        return;
    }
    let mid = [hull.iter().map(|p| p[0]).sum::<f64>() / hull.len() as f64, hull.iter().map(|p| p[1]).sum::<f64>() / hull.len() as f64];
    // hull is counter-clockwise in math orientation: a point is inside when it is left of every edge
    let inside = |p: [f64; 2], margin: f64| {
        (0..hull.len()).all(|i| {
            let (a, b) = (hull[i], hull[(i + 1) % hull.len()]);
            let (ex, ey) = (b[0] - a[0], b[1] - a[1]);
            let len = (ex * ex + ey * ey).sqrt().max(1e-9);
            (ex * (p[1] - a[1]) - ey * (p[0] - a[0])) / len > -margin
        })
    };
    let mut placed: Vec<([f64; 2], f64)> = vec![];
    for &k in avoid {
        let Draw::Text { at, size, text, .. } = &mut items[k].draw else { continue };
        // the label's box is about a text height tall: keep its centre this far from the outline
        let margin = *size * 0.9;
        let w = *size * 0.6 * text.chars().count() as f64 + 6.0;
        let (dx, dy) = (at[0] - mid[0], at[1] - mid[1]);
        let l = (dx * dx + dy * dy).sqrt().max(1e-9);
        let (ux, uy) = (dx / l, dy / l);
        let mut t = 0.0;
        let clash = |p: [f64; 2], placed: &[([f64; 2], f64)]| placed.iter().any(|(q, qw)| (p[0] - q[0]).abs() < (w + qw) / 2.0 && (p[1] - q[1]).abs() < *size * 1.1);
        while t < 4000.0 {
            let p = [at[0] + ux * t, at[1] + uy * t];
            if !inside(p, margin) && !clash(p, &placed) {
                break;
            }
            t += 4.0;
        }
        at[0] += ux * t;
        at[1] += uy * t;
        placed.push((*at, w));
        items[k].depth = f64::MIN; // on top
    }
}

/// Convex hull (monotone chain), counter-clockwise in math orientation.
pub fn convex_hull(pts: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut p = pts.to_vec();
    p.sort_by(|a, b| a[0].partial_cmp(&b[0]).unwrap_or(std::cmp::Ordering::Equal).then(a[1].partial_cmp(&b[1]).unwrap_or(std::cmp::Ordering::Equal)));
    p.dedup();
    if p.len() < 3 {
        return p;
    }
    let cross = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
    let mut h: Vec<[f64; 2]> = vec![];
    for &q in &p {
        while h.len() >= 2 && cross(h[h.len() - 2], h[h.len() - 1], q) <= 0.0 {
            h.pop();
        }
        h.push(q);
    }
    let lower = h.len() + 1;
    for &q in p.iter().rev().skip(1) {
        while h.len() >= lower && cross(h[h.len() - 2], h[h.len() - 1], q) <= 0.0 {
            h.pop();
        }
        h.push(q);
    }
    h.pop();
    h
}

// ------------------------------------------------------------------ emitting IR objects

fn r2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// Frame coordinates on the hidden `canvas` axes are x right, y UP: canvas px y flips.
fn fp(p: [f64; 2]) -> Value {
    json!([format!("{}", r2(p[0])), format!("{}", r2(-p[1]))])
}

/// A camera sweep in closed form: azimuth and elevation go linearly from `cam0` to (`az1`, `el1`) as the tracker
/// `tracker` goes 0 to 1 (the tracker itself is tweened with the scene's smooth easing, so the camera at time t is
/// `at(Ease::Smooth.apply((t - t0) / duration))`).
#[derive(Debug, Clone, PartialEq)]
pub struct OrbitPath {
    pub cam0: Camera,
    pub az1: f64,
    pub el1: f64,
    pub tracker: String,
}

/// A number as an expression term (always parenthesised when negative).
fn num(v: f64) -> String {
    let t = format!("{:.5}", v);
    let t = t.trim_end_matches('0').trim_end_matches('.');
    let t = if t.is_empty() || t == "-0" { "0" } else { t };
    if t.starts_with('-') {
        format!("({t})")
    } else {
        t.to_string()
    }
}

impl OrbitPath {
    /// The camera at sweep progress `u` in 0..1 (already eased).
    pub fn at(&self, u: f64) -> Camera {
        Camera { azimuth_deg: self.cam0.azimuth_deg + (self.az1 - self.cam0.azimuth_deg) * u, elevation_deg: self.cam0.elevation_deg + (self.el1 - self.cam0.elevation_deg) * u, ..self.cam0 }
    }
    /// sin / cos of an angle that runs from `a0` to `a1` degrees with the tracker (a literal when it does not move).
    fn trig(&self, a0: f64, a1: f64) -> (String, String) {
        if (a1 - a0).abs() < 1e-12 {
            let r = a0.to_radians();
            (num(r.sin()), num(r.cos()))
        } else {
            let arg = format!("({}+{}*{})*0.01745329252", num(a0), num(a1 - a0), self.tracker);
            (format!("sin({arg})"), format!("cos({arg})"))
        }
    }
    /// Closed-form screen position of the world point `p` as (x, y) expressions of the tracker, y pointing down
    /// (pixels, the same projection as `Camera::project`) and the depth expression.
    pub fn project_expr(&self, p: Vec3) -> (String, String, String) {
        let c = &self.cam0;
        let q = p - c.target;
        let (sa, ca) = self.trig(c.azimuth_deg, self.az1);
        let (se, ce) = self.trig(c.elevation_deg, self.el1);
        let (px, py, pz) = (num(q.x), num(q.y), num(q.z));
        let xv = format!("(-{px}*{sa}+{py}*{ca})");
        let yv = format!("(-{px}*{ca}*{se}-{py}*{sa}*{se}+{pz}*{ce})");
        let zv = format!("({}-{ce}*({px}*{ca}+{py}*{sa})-{se}*{pz})", num(c.distance));
        match c.projection {
            Projection::Orthographic => (format!("{}+{}*{xv}", num(c.viewport.cx), num(c.scale())), format!("{}-{}*{yv}", num(c.viewport.cy), num(c.scale())), zv),
            Projection::Perspective => {
                let f = num(c.focal());
                (format!("{}+{f}*{xv}/{zv}", num(c.viewport.cx)), format!("{}-{f}*{yv}/{zv}", num(c.viewport.cy)), zv)
            }
        }
    }
}

/// A camera written as closed-form expressions of scene variables (an orbit, or a keyframed rig).
pub trait LiveCam {
    /// Screen position (x, y down) and depth expressions of the literal world point `p`.
    fn project_expr(&self, p: Vec3) -> (String, String, String);
    /// The same for a point whose coordinates are expressions (rigs only; an orbit falls back to the origin).
    fn project_strs(&self, _p: &[String; 3]) -> (String, String, String) {
        self.project_expr(Vec3::ZERO)
    }
    /// Pixels per world unit expression for a disc at depth `zv`.
    fn unit_expr(&self, zv: &str) -> String;
}

impl LiveCam for OrbitPath {
    fn project_expr(&self, p: Vec3) -> (String, String, String) {
        OrbitPath::project_expr(self, p)
    }
    fn unit_expr(&self, zv: &str) -> String {
        match self.cam0.projection {
            Projection::Orthographic => num(self.cam0.scale()),
            Projection::Perspective => format!("{}/{zv}", num(self.cam0.focal())),
        }
    }
}

/// One camera parameter of a rig: fixed, a scene variable (tracker) or an expression of the scene variables.
#[derive(Debug, Clone, PartialEq)]
pub enum Param {
    Const(f64),
    Var(String),
    Expr(String),
}

impl Param {
    fn text(&self) -> String {
        match self {
            Param::Const(v) => num(*v),
            Param::Var(s) => s.clone(),
            Param::Expr(s) => format!("({s})"),
        }
    }
    fn lit(&self) -> Option<f64> {
        if let Param::Const(v) = self {
            Some(*v)
        } else {
            None
        }
    }
    /// sin and cos of the angle (degrees) as expression text.
    fn trig(&self) -> (String, String) {
        match self {
            Param::Const(v) => (num(v.to_radians().sin()), num(v.to_radians().cos())),
            p => (format!("sin({}*0.01745329252)", p.text()), format!("cos({}*0.01745329252)", p.text())),
        }
    }
}

fn as_num(s: &str) -> Option<f64> {
    s.trim().trim_start_matches('(').trim_end_matches(')').parse::<f64>().ok()
}
fn sub_p(x: &str, t: &Param) -> String {
    match (as_num(x), t.lit()) {
        (Some(a), Some(b)) => num(a - b),
        (_, Some(0.0)) => x.to_string(),
        _ => format!("({x}-{})", t.text()),
    }
}
fn mul_s(a: &str, b: &str) -> String {
    match (as_num(a), as_num(b)) {
        (Some(x), Some(y)) => num(x * y),
        (Some(0.0), _) | (_, Some(0.0)) => "0".into(),
        (Some(1.0), _) => b.to_string(),
        (_, Some(1.0)) => a.to_string(),
        _ => format!("{a}*{b}"),
    }
}

/// A camera whose azimuth, elevation, distance, target and field of view are `Param`s (so they can follow keyframes
/// or scene variables). `cam0` carries the viewport and the projection.
#[derive(Debug, Clone, PartialEq)]
pub struct RigPath {
    pub cam0: Camera,
    pub az: Param,
    pub el: Param,
    pub dist: Param,
    pub target: [Param; 3],
    pub fov: Param,
}

impl RigPath {
    fn focal(&self) -> String {
        match &self.fov {
            Param::Const(v) => num(Camera { fov_deg: *v, ..self.cam0 }.focal()),
            p => format!("{}/tan({}*0.00872664626)", num(self.cam0.viewport.h / 2.0), p.text()),
        }
    }
}

impl LiveCam for RigPath {
    fn project_expr(&self, p: Vec3) -> (String, String, String) {
        self.project_strs(&[num(p.x), num(p.y), num(p.z)])
    }
    fn project_strs(&self, p: &[String; 3]) -> (String, String, String) {
        let (px, py, pz) = (sub_p(&p[0], &self.target[0]), sub_p(&p[1], &self.target[1]), sub_p(&p[2], &self.target[2]));
        let ((sa, ca), (se, ce)) = (self.az.trig(), self.el.trig());
        let w = format!("({}+{})", mul_s(&px, &ca), mul_s(&py, &sa));
        let xv = format!("({}-{})", mul_s(&py, &ca), mul_s(&px, &sa));
        let yv = format!("({}-{}*{se})", mul_s(&pz, &ce), w);
        let zv = format!("({}-{}-{})", self.dist.text(), mul_s(&ce, &w), mul_s(&se, &pz));
        let (cx, cy, f) = (num(self.cam0.viewport.cx), num(self.cam0.viewport.cy), self.focal());
        match self.cam0.projection {
            Projection::Orthographic => {
                let k = format!("{f}/{}", self.dist.text());
                (format!("{cx}+({k})*{xv}"), format!("{cy}-({k})*{yv}"), zv)
            }
            Projection::Perspective => (format!("{cx}+{f}*{xv}/{zv}"), format!("{cy}-{f}*{yv}/{zv}"), zv),
        }
    }
    fn unit_expr(&self, zv: &str) -> String {
        match self.cam0.projection {
            Projection::Orthographic => format!("{}/{}", self.focal(), self.dist.text()),
            Projection::Perspective => format!("{}/{zv}", self.focal()),
        }
    }
}

/// The IR objects of a draw list, in draw order, with ids `<prefix>_<k>`. Everything is on the `canvas` frame.
pub fn to_ir(items: &[Item], prefix: &str, flat: bool) -> Vec<Value> {
    to_ir_with(items, prefix, flat, None, &Default::default())
}

/// `to_ir`, but with an `orbit` every vertex is written as a closed-form expression of the orbit tracker (the items
/// were drawn with `cam`, a camera inside the sweep: it fixed the order, the culling and the label offsets).
pub fn to_ir_orbit(items: &[Item], prefix: &str, flat: bool, path: &OrbitPath, cam: &Camera) -> Vec<Value> {
    to_ir_with(items, prefix, flat, Some((path, cam)), &Default::default())
}

/// `to_ir_orbit` for a keyframed / variable-driven rig; `live` gives expression positions to chosen world points.
pub fn to_ir_rig(items: &[Item], prefix: &str, flat: bool, rig: &RigPath, cam: &Camera, live: &std::collections::HashMap<[u64; 3], [String; 3]>) -> Vec<Value> {
    to_ir_with(items, prefix, flat, Some((rig, cam)), live)
}

fn fpe(x: &str, ydown: &str) -> Value {
    json!([x, format!("-({ydown})")])
}

fn to_ir_with(items: &[Item], prefix: &str, flat: bool, orbit: Option<(&dyn LiveCam, &Camera)>, lv: &std::collections::HashMap<[u64; 3], [String; 3]>) -> Vec<Value> {
    let proj = |path: &dyn LiveCam, p: Vec3| match lv.get(&live_key(p)) {
        Some(e) => path.project_strs(e),
        None => path.project_expr(p),
    };
    let mut out = vec![];
    for (k, it) in items.iter().enumerate() {
        let id = format!("{prefix}_{k}");
        let live = orbit.filter(|_| !it.src.is_empty());
        let o = match &it.draw {
            Draw::Polygon { pts, fill, opacity, edge, shadow } => {
                let (ec, ew) = match edge {
                    Some((c, w)) => (hex(*c), *w),
                    None => (hex(*fill), if *shadow { 0.0 } else { 0.8 }),
                };
                let points: Vec<Value> = match live {
                    Some((path, _)) if it.src.len() == pts.len() => it.src.iter().map(|p| {
                        let (x, y, _) = proj(path, *p);
                        fpe(&x, &y)
                    }).collect(),
                    _ => pts.iter().map(|p| fp(*p)).collect(),
                };
                let mut v = json!({"id": id, "type": "polygon", "on": "canvas", "closed": true, "points": points,
                    "color": ec, "width": ew, "fill": hex(*fill), "fill_opacity": r2(*opacity)});
                if *shadow {
                    v["style"] = json!({"shadow": {"dx": 0, "dy": 0, "blur": 14, "color": "#000000", "opacity": 0.5}});
                }
                v
            }
            Draw::Segment { a, b, color, width, opacity, arrow } => {
                let (from, to) = match live {
                    Some((path, _)) if it.src.len() == 2 => {
                        let ((xa, ya, _), (xb, yb, _)) = (proj(path, it.src[0]), proj(path, it.src[1]));
                        (fpe(&xa, &ya), fpe(&xb, &yb))
                    }
                    _ => (fp(*a), fp(*b)),
                };
                let mut v = json!({"id": id, "type": "segment", "on": "canvas", "from": from, "to": to, "color": hex(*color), "width": width});
                if *arrow {
                    v["arrow"] = json!("end");
                }
                if *opacity < 1.0 {
                    v["opacity"] = json!(format!("{}", r2(*opacity)));
                }
                v
            }
            Draw::Text { at, text, size, color, align } => {
                let (text_pos, text_at) = match live {
                    Some((path, cam)) if it.src.len() == 1 => {
                        // the label keeps the pixel offset it got at the sweep's reference camera
                        let q = cam.project(it.src[0]);
                        let (x, y, _) = proj(path, it.src[0]);
                        (json!([0, 0]), Some(json!([format!("{x}+{}", num(r2(at[0] - q.x))), format!("-({y}+{})", num(r2(at[1] + size * 0.35 - q.y)))])))
                    }
                    _ => (json!([r2(at[0]), r2(at[1] + size * 0.35)]), None),
                };
                let mut v = json!({"id": id, "type": "text", "text": text, "pos": text_pos, "size": size, "align": align, "color": hex(*color)});
                if let Some(a) = text_at {
                    v["on"] = json!("canvas");
                    v["at"] = a;
                }
                v
            }
            Draw::Disc { c, r, color } => {
                let n = 20;
                let pts: Vec<Value> = (0..n)
                    .map(|k| {
                        let a = k as f64 / n as f64 * std::f64::consts::TAU;
                        match live {
                            Some((path, _)) if it.src.len() == 1 => {
                                let (x, y, zv) = proj(path, it.src[0]);
                                let rr = format!("{}*{}", num(it.wr), path.unit_expr(&zv));
                                fpe(&format!("{x}+{rr}*{}", num(a.cos())), &format!("{y}+{rr}*{}", num(a.sin())))
                            }
                            _ => fp([c[0] + r * a.cos(), c[1] + r * a.sin()]),
                        }
                    })
                    .collect();
                let mut v = json!({"id": id, "type": "polygon", "on": "canvas", "closed": true, "points": pts, "color": hex(*color), "width": 0, "fill": hex(*color), "fill_opacity": 1.0});
                if !flat {
                    v["style"] = json!({"gradient": {"kind": "radial", "stops": ["lighter:0.6", "darker:0.35"]}, "highlight": {"opacity": 0.5, "width": 2}});
                }
                v
            }
        };
        out.push(o);
    }
    out
}

// ------------------------------------------------------------------ geometry helpers

/// A square plane through `point` with unit `normal`, half-size `half`, as a face (counter-clockwise from the normal side).
pub fn plane_quad(point: Vec3, normal: Vec3, half: f64) -> Face {
    let (u, v) = plane_basis(normal);
    let c = |a: f64, b: f64| point + u * (a * half) + v * (b * half);
    Face::new(vec![c(-1.0, -1.0), c(1.0, -1.0), c(1.0, 1.0), c(-1.0, 1.0)])
}

/// Two unit vectors spanning the plane with normal `n` (right-handed: u x v = n).
pub fn plane_basis(n: Vec3) -> (Vec3, Vec3) {
    let n = n.norm();
    let helper = if n.z.abs() < 0.9 { Vec3::Z } else { Vec3::new(1.0, 0.0, 0.0) };
    let u = helper.cross(n).norm();
    (u, n.cross(u))
}

/// Grid lines of a plane (`div` cells per side) as segments.
pub fn plane_grid(point: Vec3, normal: Vec3, half: f64, div: usize) -> Vec<[Vec3; 2]> {
    let (u, v) = plane_basis(normal);
    let mut out = vec![];
    for k in 0..=div {
        let t = -1.0 + 2.0 * k as f64 / div as f64;
        out.push([point + u * (t * half) - v * half, point + u * (t * half) + v * half]);
        out.push([point - u * half + v * (t * half), point + u * half + v * (t * half)]);
    }
    out
}

// ------------------------------------------------------------------ tests

impl Camera {
    /// Smallest distance (by bisection) at which every point in `pts` projects inside the viewport shrunk to `fill`
    /// (0..1) of its size. Sets `self.distance`.
    pub fn fit(&mut self, pts: &[Vec3], fill: f64) {
        let inside = |c: &Camera| {
            pts.iter().all(|p| {
                let q = c.project(*p);
                q.depth > NEAR && (q.x - c.viewport.cx).abs() <= c.viewport.w / 2.0 * fill && (q.y - c.viewport.cy).abs() <= c.viewport.h / 2.0 * fill
            })
        };
        let (mut lo, mut hi) = (0.2, 1000.0);
        for _ in 0..60 {
            let mid = (lo + hi) / 2.0;
            let c = Camera { distance: mid, ..*self };
            if inside(&c) {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        self.distance = hi;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cam(proj: Projection) -> Camera {
        Camera {
            target: Vec3::ZERO,
            distance: 10.0,
            azimuth_deg: 0.0,
            elevation_deg: 0.0,
            fov_deg: 90.0,
            projection: proj,
            viewport: Viewport { cx: 640.0, cy: 360.0, w: 1280.0, h: 720.0 },
        }
    }

    #[test]
    fn hull_of_square_with_inner_point() {
        let h = convex_hull(&[[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0], [1.0, 1.0]]);
        assert_eq!(h.len(), 4);
    }

    #[test]
    fn normal_follows_winding() {
        let f = Face::new(vec![Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), Vec3::new(1.0, 1.0, 0.0), Vec3::new(0.0, 1.0, 0.0)]);
        assert!((f.normal() - Vec3::Z).len() < 1e-12);
    }

    #[test]
    fn basis_is_right_handed_orthonormal() {
        let mut c = cam(Projection::Perspective);
        c.azimuth_deg = 37.0;
        c.elevation_deg = 25.0;
        let (r, u, f) = c.basis();
        assert!(r.dot(u).abs() < 1e-12 && r.dot(f).abs() < 1e-12 && u.dot(f).abs() < 1e-12);
        assert!(u.z > 0.0, "up stays up");
        assert!((r.cross(u) + f).len() < 1e-12, "r x u = -f (looking down -z of the view)");
    }

    #[test]
    fn straight_down_view_is_defined() {
        let mut c = cam(Projection::Orthographic);
        c.elevation_deg = 90.0;
        let p = c.project(Vec3::new(1.0, 0.0, 0.0));
        assert!(p.x.is_finite() && p.y.is_finite());
    }
}
