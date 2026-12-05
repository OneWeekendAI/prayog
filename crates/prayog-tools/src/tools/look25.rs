//! Generic, tool-agnostic 2.5D look layer. Everything here returns plain IR objects (polygons with `style` gradients,
//! shadows, highlights) that any tool can `put` into a scene; nothing knows about projectiles or circuits.
//!
//! One camera for the whole look: an oblique view from slightly above. Depth runs up and to the right with the fixed
//! ratio `OBL_DX : OBL_DY` (dx = +0.5 d, dy = +0.35 d on screen). The key light sits at the upper left, so tops are the
//! lightest faces, left/front faces are mid and right side faces are the darkest; shadows fall to the right and back
//! (the same up-right direction as depth). Floors are perspective trapezoids that narrow towards the far edge.
//!
//! All sizes are in pixels (`Px` converts them to the metres of a world, whose axes need not be at equal scale);
//! positions are in world metres, or relative to a group's translate when the parts go into a moving body.
use crate::outcome::Result;
use crate::session::Doc;
use serde_json::{json, Value};
use std::f64::consts::{PI, TAU};

// ---------------------------------------------------------------- palette

/// Deep navy-slate backdrop (top of the sky panel, the scene background family).
pub const BG_DEEP: &str = "#0a0f1e";
/// Slightly lighter slate toward the horizon.
pub const BG_HORIZON: &str = "#1a2540";
pub const FLOOR_FAR: &str = "#1d2740";
pub const FLOOR_NEAR: &str = "#41507a";
pub const FLOOR_EDGE: &str = "#9db0e0";
pub const FRONT_TOP: &str = "#2b3860";
pub const FRONT_BOT: &str = "#0e1426";
pub const GRID: &str = "#a9bbee";
/// Warm key accent (subject bodies, highlights).
pub const KEY_ACC: &str = "#ffb347";
/// Cool accent (vectors, rim light, secondary traces).
pub const COOL_ACC: &str = "#5fd0ff";
pub const INK: &str = "#eef2fb";
pub const MUTED: &str = "#b4c0dc";
pub const SHADOW: &str = "#000000";

/// Oblique depth offset per unit depth: right, up.
pub const OBL_DX: f64 = 0.5;
pub const OBL_DY: f64 = 0.35;

/// Where objects stand in a frame: the main subject should cover about this share of the frame width (diameter of a
/// ball, width of a body or a board).
pub const SUBJECT_FRAC: f64 = 0.07;

// ---------------------------------------------------------------- small helpers

/// Pixel to world-metre conversion of one world (px per metre along x and y).
#[derive(Debug, Clone, Copy)]
pub struct Px {
    pub sx: f64,
    pub sy: f64,
}

impl Px {
    pub fn x(&self, px: f64) -> f64 {
        px / self.sx
    }
    pub fn y(&self, px: f64) -> f64 {
        px / self.sy
    }
}

fn n(v: f64) -> String {
    let r = (v * 1e6).round() / 1e6;
    format!("{}", if r == 0.0 { 0.0 } else { r })
}

fn hex_rgb(c: &str) -> [f64; 3] {
    let h = c.trim_start_matches('#');
    let p = |i: usize| u8::from_str_radix(h.get(i..i + 2).unwrap_or("80"), 16).unwrap_or(128) as f64;
    [p(0), p(2), p(4)]
}

/// Lighten (`t > 0`, toward white) or darken (`t < 0`, toward black) a `#rrggbb` colour.
pub fn shade(c: &str, t: f64) -> String {
    let (to, a) = if t >= 0.0 { (255.0, t) } else { (0.0, -t) };
    let [r, g, b] = hex_rgb(c);
    let m = |v: f64| (v + (to - v) * a.clamp(0.0, 1.0)).round() as u8;
    format!("#{:02x}{:02x}{:02x}", m(r), m(g), m(b))
}

/// Mix two colours (`t` = share of `b`).
pub fn mix(a: &str, b: &str, t: f64) -> String {
    let (x, y) = (hex_rgb(a), hex_rgb(b));
    let m = |i: usize| (x[i] + (y[i] - x[i]) * t.clamp(0.0, 1.0)).round() as u8;
    format!("#{:02x}{:02x}{:02x}", m(0), m(1), m(2))
}

fn pts(list: &[(f64, f64)]) -> Vec<[String; 2]> {
    list.iter().map(|&(x, y)| [n(x), n(y)]).collect()
}

fn lin_grad(angle: f64, stops: &[String]) -> Value {
    json!({"kind": "linear", "angle": angle, "stops": stops})
}

/// A filled polygon object with no outline.
pub fn poly(id: &str, label: &str, on: &str, p: &[(f64, f64)], fill: &str, opacity: f64, style: Value) -> Value {
    let mut v = json!({"id": id, "label": label, "type": "polygon", "on": on, "closed": true, "color": fill, "width": 0, "fill": fill, "fill_opacity": opacity, "points": pts(p)});
    if !style.is_null() {
        v["style"] = style;
    }
    v
}

pub fn ellipse_pts(cx: f64, cy: f64, rx: f64, ry: f64, k: usize) -> Vec<(f64, f64)> {
    (0..k).map(|i| TAU * i as f64 / k as f64).map(|t| (cx + rx * t.cos(), cy + ry * t.sin())).collect()
}

/// Whether axes are worth drawing: only when the picture carries numbers to read (a graph, a measured trajectory,
/// a scale). A purely pictorial scene (a circuit, a lever) is better without them.
pub fn axes_needed(quantitative: bool) -> bool {
    quantitative
}

/// Colour of axes lines and tick labels in the 2.5D look: present but quiet.
pub const AXES_SUBTLE: &str = "#8e9cc4";

// ---------------------------------------------------------------- scale policy

/// Diameter or width in pixels the main subject should have in a frame of width `vw`.
pub fn subject_px(vw: f64) -> f64 {
    SUBJECT_FRAC * vw
}

/// Size in metres (of a world at `sx` px per metre) for a subject that should be at least `subject_px(vw)` wide.
pub fn subject_size_m(vw: f64, sx: f64) -> f64 {
    subject_px(vw) / sx
}

/// Tight framing of a world: `[x, y, w, h]` of the largest equal-scale box for `dx` by `dy` metres that fits the viewport with
/// `top` px above it, `below` px below it (room for a floor's front) and `side` px each side; centred in what is left.
pub fn frame_rect(vw: f64, vh: f64, dx: f64, dy: f64, top: f64, below: f64, side: f64) -> [f64; 4] {
    let (aw, ah) = (vw - 2.0 * side, vh - top - below);
    let k = (aw / dx).min(ah / dy);
    // w and h stay unrounded so the scale is exactly equal along both axes
    let (w, h) = (dx * k, dy * k);
    [((vw - w) / 2.0).round(), (top + (ah - h) / 2.0).round(), w, h]
}

// ---------------------------------------------------------------- floor (the receding plane)

/// A receding floor seen from above: a trapezoid whose far edge is higher and narrower than its near edge, plus a
/// slab front with thickness. All in pixels; the floor's mid line (where bodies stand) is y = 0 of the world.
#[derive(Debug, Clone, Copy)]
pub struct Floor {
    /// How far the near edge lies below y = 0.
    pub near_px: f64,
    /// How far the far edge lies above y = 0.
    pub far_px: f64,
    /// Thickness of the slab below the near edge.
    pub thick_px: f64,
    /// Share of the half width the far edge is pulled in on each side (0.1 = 10%).
    pub inset: f64,
    /// Extra reach of the near edge past the world's x range, each side.
    pub ext_px: f64,
    /// Draw the faint perspective grid.
    pub grid: bool,
}

impl Default for Floor {
    fn default() -> Self {
        Floor { near_px: 210.0, far_px: 130.0, thick_px: 40.0, inset: 0.15, ext_px: 44.0, grid: true }
    }
}

impl Floor {
    /// x range (metres) of the far edge for a world spanning `x`.
    pub fn far_x(&self, px: Px, x: [f64; 2]) -> [f64; 2] {
        let ext = px.x(self.ext_px);
        let (xl, xr) = (x[0] - ext, x[1] + ext);
        let half = (xr - xl) / 2.0;
        [xl + half * self.inset, xr - half * self.inset]
    }
}

/// Sky panel behind the action: a navy gradient that brightens toward the horizon. `x`: metres, `y`: metres bottom and top.
pub fn backdrop(id: &str, on: &str, x: [f64; 2], y: [f64; 2]) -> Value {
    poly(id, "backdrop", on, &[(x[0], y[0]), (x[1], y[0]), (x[1], y[1]), (x[0], y[1])], BG_DEEP, 1.0, json!({"gradient": lin_grad(90.0, &[BG_DEEP.to_string(), BG_HORIZON.to_string()]), "corner_radius": 10}))
}

/// The receding floor: ids `{id}_top` (lit trapezoid), `{id}_front` (slab front, thick, with a bright top edge and a soft
/// drop shadow), `{id}_edge` (far-edge rim) and `{id}_grid{k}` (faint perspective lines).
pub fn floor_plane(id: &str, on: &str, px: Px, x: [f64; 2], f: Floor) -> Vec<Value> {
    let ext = px.x(f.ext_px);
    let (xl, xr) = (x[0] - ext, x[1] + ext);
    let [fl, fr] = f.far_x(px, x);
    let (yn, yf) = (-px.y(f.near_px), px.y(f.far_px));
    let yb = yn - px.y(f.thick_px);
    let mut out = vec![];
    out.push(poly(
        &format!("{id}_top"),
        "floor plane",
        on,
        &[(xl, yn), (xr, yn), (fr, yf), (fl, yf)],
        FLOOR_NEAR,
        1.0,
        json!({"gradient": lin_grad(90.0, &[FLOOR_FAR.into(), mix(FLOOR_FAR, FLOOR_NEAR, 0.55), FLOOR_NEAR.into()]), "border": {"color": FLOOR_EDGE, "width": 1.0}}),
    ));
    if f.grid {
        let lines = 14;
        for i in 0..=lines {
            let u = i as f64 / lines as f64;
            let (a, b) = ((xl + u * (xr - xl), yn), (fl + u * (fr - fl), yf));
            out.push(grid_line(&format!("{id}_grid{}", out.len() - 1), on, &[a, b]));
        }
        let rows = 9;
        for k in 1..rows {
            // foreshortening: rows crowd together toward the far edge
            let t = 1.0 - (1.0 - k as f64 / rows as f64).powf(1.8);
            let (ya, xa, xb) = (yn + t * (yf - yn), xl + t * (fl - xl), xr + t * (fr - xr));
            out.push(grid_line(&format!("{id}_grid{}", out.len() - 1), on, &[(xa, ya), (xb, ya)]));
        }
    }
    out.push(poly(
        &format!("{id}_front"),
        "floor slab",
        on,
        &[(xl, yn), (xr, yn), (xr, yb), (xl, yb)],
        FRONT_TOP,
        1.0,
        json!({"gradient": lin_grad(90.0, &[FRONT_TOP.into(), FRONT_BOT.into()]), "shadow": {"dx": 4, "dy": 9, "blur": 16, "color": SHADOW, "opacity": 0.6},
            "highlight": {"color": FLOOR_EDGE, "opacity": 0.55, "width": 2}}),
    ));
    out.push(json!({"id": format!("{id}_edge"), "label": "floor far edge", "type": "segment", "on": on, "from": [n(fl), n(yf)], "to": [n(fr), n(yf)], "color": FLOOR_EDGE, "width": 1.5, "opacity": "0.35"}));
    out
}

fn grid_line(id: &str, on: &str, p: &[(f64, f64); 2]) -> Value {
    json!({"id": id, "label": "grid", "type": "polyline", "on": on, "closed": false, "color": GRID, "width": 1, "opacity": "0.13", "points": pts(p)})
}

// ---------------------------------------------------------------- solids

/// Face colours of a solid under the key light: (top, front light, front dark, side).
fn faces(c: &str) -> (String, String, String, String) {
    (shade(c, 0.30), shade(c, 0.04), shade(c, -0.22), shade(c, -0.45))
}

/// An extruded box standing on `base_y` centred at `cx`, `w` by `h` px on its front face and `d` px deep: front face,
/// lightest top, darkest right side, all with the oblique offset. Ids `{id}_front`, `{id}_top`, `{id}_side`.
#[allow(clippy::too_many_arguments)]
pub fn solid_box(id: &str, on: &str, px: Px, cx: f64, base_y: f64, w_px: f64, h_px: f64, d_px: f64, color: &str) -> Vec<Value> {
    let (top, f1, f2, side) = faces(color);
    let (hw, h) = (px.x(w_px) / 2.0, px.y(h_px));
    let (dx, dy) = (px.x(OBL_DX * d_px), px.y(OBL_DY * d_px));
    let (x0, x1, y0, y1) = (cx - hw, cx + hw, base_y, base_y + h);
    vec![
        poly(&format!("{id}_side"), "box side", on, &[(x1, y0), (x1 + dx, y0 + dy), (x1 + dx, y1 + dy), (x1, y1)], &side, 1.0, json!({"gradient": lin_grad(90.0, &[shade(&side, 0.08), shade(&side, -0.1)])})),
        poly(&format!("{id}_front"), "box front", on, &[(x0, y0), (x1, y0), (x1, y1), (x0, y1)], &f1, 1.0, json!({"gradient": lin_grad(90.0, &[f1.clone(), f2]), "highlight": {"color": "#ffffff", "opacity": 0.25, "width": 1.5}})),
        poly(&format!("{id}_top"), "box top", on, &[(x0, y1), (x1, y1), (x1 + dx, y1 + dy), (x0 + dx, y1 + dy)], &top, 1.0, json!({"gradient": lin_grad(0.0, &[shade(&top, 0.12), top.clone()]), "border": {"color": shade(&top, 0.35), "width": 1.0}})),
    ]
}

#[allow(clippy::too_many_arguments)]
/// An upright cylinder of radius `r_px` and height `h_px` standing on `base_y`: a body shaded from lit left to dark right,
/// an elliptical lit top. Ids `{id}_body`, `{id}_top`.
pub fn solid_cylinder(id: &str, on: &str, px: Px, cx: f64, base_y: f64, r_px: f64, h_px: f64, color: &str) -> Vec<Value> {
    let (top, f1, f2, _) = faces(color);
    let (rx, ry, h) = (px.x(r_px), px.y(r_px * OBL_DY / OBL_DX * 0.6), px.y(h_px));
    let mut body = vec![(cx - rx, base_y + h), (cx - rx, base_y)];
    for i in 0..=20 {
        let t = PI + PI * i as f64 / 20.0;
        body.push((cx + rx * t.cos(), base_y + ry * t.sin()));
    }
    body.push((cx + rx, base_y + h));
    vec![
        poly(&format!("{id}_body"), "cylinder body", on, &body, &f1, 1.0, json!({"gradient": {"kind": "linear", "angle": 0, "stops": [shade(color, 0.22), f1.clone(), f2, shade(color, -0.5)]}})),
        poly(&format!("{id}_top"), "cylinder top", on, &ellipse_pts(cx, base_y + h, rx, ry, 36), &top, 1.0, json!({"gradient": {"kind": "radial", "stops": [shade(&top, 0.2), top.clone()]}, "border": {"color": shade(&top, 0.4), "width": 1.0}})),
    ]
}

/// `#rrggbb` plus an alpha (0..1) as `#rrggbbaa`, for gradient stops that fade out.
pub fn rgba(c: &str, a: f64) -> String {
    format!("{}{:02x}", c, (a.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// Style of the base disc of a sphere: a radial gradient that darkens toward the limb (the unlit side shows only this).
pub fn sphere_base_style(color: &str) -> Value {
    json!({"gradient": {"kind": "radial", "stops": [shade(color, -0.28), shade(color, -0.52), shade(color, -0.8)]}})
}

#[allow(clippy::too_many_arguments)]
/// The lit parts of a sphere of radius `r_px` centred at (`cx`,`cy`): a broad key-light glow that fades to nothing (a soft
/// terminator, never a hard edge), a small specular spot and a thin cool rim light on the lower right. Ids `{id}_lit`,
/// `{id}_spec`, `{id}_rim`. The caller supplies the base disc (`sphere_base_style`); `sphere` returns everything.
pub fn sphere_overlays(id: &str, on: &str, px: Px, cx: f64, cy: f64, r_px: f64, color: &str) -> Vec<Value> {
    let at = |ox: f64, oy: f64| (cx + px.x(ox * r_px), cy + px.y(oy * r_px));
    let ell = |ox: f64, oy: f64, rx: f64, ry: f64| {
        let (c0, c1) = at(ox, oy);
        ellipse_pts(c0, c1, px.x(rx * r_px), px.y(ry * r_px), 36)
    };
    let (a0, a1) = (-80f64.to_radians(), 8f64.to_radians());
    let steps = 14;
    let (mut outer, mut inner) = (vec![], vec![]);
    for i in 0..=steps {
        let u = i as f64 / steps as f64;
        let t = a0 + (a1 - a0) * u;
        let k = 1.0 - 0.14 * (PI * u).sin();
        outer.push(at(0.985 * t.cos(), 0.985 * t.sin()));
        inner.push(at(0.985 * k * t.cos(), 0.985 * k * t.sin()));
    }
    inner.reverse();
    outer.extend(inner);
    let glow = [rgba(&shade(color, 0.6), 1.0), rgba(&shade(color, 0.28), 0.96), rgba(color, 0.62), rgba(&shade(color, -0.2), 0.0), rgba(color, 0.0), rgba(color, 0.0)];
    let spot = [rgba("#ffffff", 1.0), rgba("#ffffff", 0.7), rgba("#ffffff", 0.0), rgba("#ffffff", 0.0)];
    vec![
        poly(&format!("{id}_lit"), "sphere light", on, &ell(-0.2, 0.22, 0.8, 0.8), color, 1.0, json!({"gradient": {"kind": "radial", "stops": glow}})),
        poly(&format!("{id}_spec"), "specular", on, &ell(-0.38, 0.42, 0.3, 0.22), "#ffffff", 1.0, json!({"gradient": {"kind": "radial", "stops": spot}})),
        poly(&format!("{id}_rim"), "rim light", on, &outer, COOL_ACC, 0.5, Value::Null),
    ]
}

#[allow(clippy::too_many_arguments)]
/// A full sphere (base disc plus `sphere_overlays`).
pub fn sphere(id: &str, on: &str, px: Px, cx: f64, cy: f64, r_px: f64, color: &str) -> Vec<Value> {
    let mut v = vec![poly(&format!("{id}_base"), "sphere", on, &ellipse_pts(cx, cy, px.x(r_px), px.y(r_px), 48), color, 1.0, sphere_base_style(color))];
    v.extend(sphere_overlays(id, on, px, cx, cy, r_px, color));
    v
}

/// A clean 3D steel coil spring between the x expressions `xa` and `xb` at height `y` (metres): a helix of `coils` loops of
/// pixel radius `r_px`, evenly pitched along the axis (the loop shift never exceeds the pitch, so the wire never scribbles back on
/// itself, however far the spring is squeezed), straight leads at both ends that start and end on the centre line. The strands
/// facing the viewer are bright steel with a highlight and are drawn over the far strands, which are dim. Ids: `{id}` (dark
/// underlay with a soft shadow, full length), `{id}_core` (dim steel, full length = the far strands), `{id}_f{k}` and `{id}_hi{k}`
/// (bright near strand and its highlight, one per loop; `{id}_hi` is `{id}_hi0`).
#[allow(clippy::too_many_arguments)]
pub fn spring_coil(id: &str, on: &str, px: Px, xa: &str, xb: &str, y: f64, coils: usize, r_px: f64) -> Vec<Value> {
    let per = 16usize;
    let total = coils * per;
    let lead = 0.07;
    let r = px.y(r_px);
    // loop shift: the pitch over 2 pi, capped so a stretched spring keeps a pleasing loop width
    let cx = format!("min({},{}*(({xb})-({xa})))", n(px.x(r_px * 0.5)), n(1.5 * (1.0 - 2.0 * lead) / (TAU * coils as f64)));
    let pt = |i: usize| -> [String; 2] {
        let f = lead + (1.0 - 2.0 * lead) * i as f64 / total as f64;
        let th = TAU * i as f64 / per as f64;
        [format!("({xa})+(({xb})-({xa}))*{}+{}*{}", n(f), cx, n(th.cos())), n(y + r * th.sin())]
    };
    let start = [xa.to_string(), n(y)];
    let end = [xb.to_string(), n(y)];
    let mut full: Vec<[String; 2]> = vec![start.clone()];
    full.extend((0..=total).map(pt));
    full.push(end.clone());
    let lift = |p: &[[String; 2]], dy: f64| -> Vec<[String; 2]> { p.iter().map(|q| [q[0].clone(), format!("({})+{}", q[1], n(dy))]).collect() };
    let line = |i: String, label: &str, pts: Vec<[String; 2]>, col: &str, w: f64, op: f64, st: Value| {
        let mut v = json!({"id": i, "label": label, "type": "polyline", "on": on, "points": pts, "closed": false, "color": col, "width": w, "opacity": n(op)});
        if !st.is_null() {
            v["style"] = st;
        }
        v
    };
    let mut out = vec![
        line(id.to_string(), "spring", full.clone(), "#2a364d", 15.0, 1.0, json!({"shadow": {"dx": 5, "dy": 9, "blur": 10, "color": SHADOW, "opacity": 0.55}})),
        line(format!("{id}_core"), "spring far strands", full, "#5d6f92", 9.0, 1.0, Value::Null),
    ];
    // near strands: samples with cos(theta) >= 0, i.e. the half of each loop turned to the viewer (one run per loop)
    for k in 0..=coils {
        let (lo, hi) = ((k * per).saturating_sub(per / 4), (k * per + per / 4).min(total));
        let mut near: Vec<[String; 2]> = (lo..=hi).map(pt).collect();
        if k == 0 {
            near.insert(0, start.clone());
        }
        if k == coils {
            near.push(end.clone());
        }
        let hid = if k == 0 { format!("{id}_hi") } else { format!("{id}_hi{k}") };
        out.push(line(format!("{id}_f{k}"), "spring near strand", near.clone(), "#c3d3ee", 10.5, 1.0, Value::Null));
        out.push(line(hid, "spring highlight", lift(&near, px.y(2.6)), "#f7faff", 2.6, 0.95, Value::Null));
    }
    out
}

/// Tick labels for a scale along the front edge of a floor: `ticks` are (x in metres, text); each gets a small tick rising from the
/// floor's near edge `yn` (metres, negative) and a label just above it, on the lit floor. Ids `{id}_tk{i}` and `{id}_tl{i}`.
pub fn floor_ticks(id: &str, on: &str, px: Px, yn: f64, ticks: &[(f64, String)]) -> Vec<Value> {
    let mut out = vec![];
    for (i, (x, t)) in ticks.iter().enumerate() {
        out.push(json!({"id": format!("{id}_tk{i}"), "label": "tick", "type": "segment", "on": on, "from": [n(*x), n(yn)], "to": [n(*x), n(yn + px.y(6.0))], "color": AXES_SUBTLE, "width": 1.5}));
        out.push(json!({"id": format!("{id}_tl{i}"), "label": "tick label", "type": "text", "text": t, "pos": [0, 0], "size": 22, "align": "center", "on": on, "at": [n(*x), n(yn + px.y(20.0))], "color": MUTED}));
    }
    out
}

// ---------------------------------------------------------------- shadows

/// A soft contact shadow on the floor under a body. `cx` and `h` are expressions (the body's x and its height above the floor,
/// both in metres; use "0" for a resting body). The shadow is thrown away from the key light (right and back), grows
/// softer and smaller with height. `rx_px`/`ry_px` are its pixel radii at rest, `h_ref` the height in metres where it is faintest and `far_px`
/// how far back it may fall.
#[allow(clippy::too_many_arguments)]
pub fn contact_shadow(id: &str, on: &str, px: Px, cx: &str, h: &str, rx_px: f64, ry_px: f64, h_ref: f64, far_px: f64) -> Value {
    let href = h_ref.max(0.5);
    let k = format!("max(0.55,1-0.5*max(0,{h})/{})", n(href));
    let cy = format!("min({},{}*max(0,{h}))", n(px.y(far_px * 0.7)), n(px.y(far_px) / href * 0.7));
    let cx_s = format!("({cx})+{}*max(0,{h})", n(OBL_DY));
    let p: Vec<[String; 2]> = (0..28)
        .map(|i| {
            let t = TAU * i as f64 / 28.0;
            [format!("{cx_s}+{}*{k}", n(px.x(rx_px) * t.cos())), format!("{cy}+{}*{k}", n(px.y(ry_px) * t.sin()))]
        })
        .collect();
    json!({"id": id, "label": "contact shadow", "type": "polygon", "on": on, "closed": true, "color": SHADOW, "width": 0, "fill": SHADOW, "fill_opacity": 0.55,
        "opacity": format!("max(0.3,1-0.6*max(0,{h})/{})", n(href)), "points": p, "style": {"shadow": {"dx": 0, "dy": 0, "blur": 16, "color": SHADOW, "opacity": 0.45}}})
}

#[allow(clippy::too_many_arguments)]
/// Ambient-occlusion halo where a solid meets the plane: a small dark ellipse straight under the body that is strongest at
/// contact and gone once the body is `h_ao` metres up. `cx`/`h` are expressions as in `contact_shadow`.
pub fn ao_halo(id: &str, on: &str, px: Px, cx: &str, h: &str, rx_px: f64, ry_px: f64, h_ao: f64) -> Value {
    let k = format!("max(0,1-max(0,{h})/{})", n(h_ao.max(0.1)));
    let p: Vec<[String; 2]> = (0..24)
        .map(|i| {
            let t = TAU * i as f64 / 24.0;
            [format!("({cx})+{}", n(px.x(rx_px) * t.cos())), n(px.y(ry_px) * t.sin())]
        })
        .collect();
    json!({"id": id, "label": "ambient occlusion", "type": "polygon", "on": on, "closed": true, "color": SHADOW, "width": 0, "fill": SHADOW, "fill_opacity": 0.85,
        "opacity": format!("0.7*{k}"), "points": p, "style": {"shadow": {"dx": 0, "dy": 0, "blur": 7, "color": SHADOW, "opacity": 0.8}}})
}

// ---------------------------------------------------------------- card

/// A raised rounded plate with side thickness and a drop shadow, for boards and plots. `(x, y)` is the bottom-left corner in world
/// metres, `w_px`/`h_px` its size and `depth_px` its thickness (extruded up-right at the oblique angle). Ids `{id}` and `{id}_inset`
/// (a darker recessed screen inside, for plots).
#[allow(clippy::too_many_arguments)]
pub fn card(id: &str, on: &str, px: Px, x: f64, y: f64, w_px: f64, h_px: f64, depth_px: f64, color: &str, inset: bool) -> Vec<Value> {
    let (w, h) = (px.x(w_px), px.y(h_px));
    let ang = (OBL_DY / OBL_DX).atan().to_degrees();
    let mut out = vec![poly(
        id,
        "card",
        on,
        &[(x, y), (x + w, y), (x + w, y + h), (x, y + h)],
        color,
        1.0,
        json!({"gradient": lin_grad(90.0, &[shade(color, 0.18), shade(color, -0.1)]), "corner_radius": 14,
            "extrude": {"depth": depth_px, "angle": ang, "side_shade": 0.45},
            "border": {"color": shade(color, 0.4), "width": 1.2}, "highlight": {"color": "#ffffff", "opacity": 0.3, "width": 2},
            "shadow": {"dx": 6, "dy": 12, "blur": 20, "color": SHADOW, "opacity": 0.55}}),
    )];
    if inset {
        let (m, mh) = (px.x(16.0), px.y(16.0));
        out.push(poly(
            &format!("{id}_inset"),
            "card screen",
            on,
            &[(x + m, y + mh), (x + w - m, y + mh), (x + w - m, y + h - mh), (x + m, y + h - mh)],
            &shade(color, -0.55),
            1.0,
            json!({"corner_radius": 8, "border": {"color": shade(color, -0.2), "width": 1.0}}),
        ));
    }
    out
}

// ---------------------------------------------------------------- scene helpers

/// Append `objs` to the scene, returning their ids (for reveals).
pub fn put_all(d: &mut Doc, objs: Vec<Value>) -> Result<Vec<String>> {
    let mut ids = vec![];
    for o in objs {
        ids.push(o["id"].as_str().unwrap_or_default().to_string());
        d.objects_mut().push(o);
    }
    Ok(ids)
}

/// Move the objects `ids` to the end of the scene (drawn on top of everything made so far), keeping their order.
pub fn raise(d: &mut Doc, ids: &[String]) {
    let objs = d.objects_mut();
    let mut moved = vec![];
    for id in ids {
        if let Some(i) = objs.iter().position(|o| o["id"] == id.as_str()) {
            moved.push(objs.remove(i));
        }
    }
    objs.extend(moved);
}

/// Add `kids` (object ids) to the children of group `gid`.
pub fn attach_to_group(d: &mut Doc, gid: &str, kids: &[String]) {
    if let Some(c) = d.objects_mut().iter_mut().find(|o| o["id"] == gid).and_then(|o| o.get_mut("children")).and_then(Value::as_array_mut) {
        c.extend(kids.iter().map(|k| json!(k)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PX: Px = Px { sx: 20.0, sy: 20.0 };

    fn ys(o: &Value) -> Vec<f64> {
        o["points"].as_array().unwrap().iter().map(|p| p[1].as_str().unwrap().parse().unwrap()).collect()
    }
    fn xs(o: &Value) -> Vec<f64> {
        o["points"].as_array().unwrap().iter().map(|p| p[0].as_str().unwrap().parse().unwrap()).collect()
    }
    fn find<'a>(v: &'a [Value], id: &str) -> &'a Value {
        v.iter().find(|o| o["id"] == id).unwrap_or_else(|| panic!("no {id}"))
    }

    #[test]
    fn shade_mixes_toward_white_and_black() {
        assert_eq!(shade("#808080", 1.0), "#ffffff");
        assert_eq!(shade("#808080", -1.0), "#000000");
        assert_eq!(mix("#000000", "#ffffff", 0.5), "#808080");
    }

    #[test]
    fn floor_is_a_perspective_trapezoid_with_grid_and_thick_front() {
        let f = floor_plane("fl", "w", PX, [0.0, 40.0], Floor::default());
        let top = find(&f, "fl_top");
        let (x, y) = (xs(top), ys(top));
        // near edge (first two points) is lower and wider than the far edge (last two)
        assert!(y[0] < y[2] && (x[1] - x[0]) > (x[2] - x[3]) + 1.0);
        assert!(top["style"]["gradient"]["stops"].as_array().unwrap().len() == 3);
        assert!(f.iter().filter(|o| o["id"].as_str().unwrap().starts_with("fl_grid")).count() >= 12);
        let fr = find(&f, "fl_front");
        let fy = ys(fr);
        assert!((fy[0] - fy[3]).abs() > 1.0, "slab has thickness");
        assert!(fr["style"]["shadow"].is_object() && fr["style"]["highlight"].is_object());
        // grid rows crowd toward the far edge
        let rows: Vec<f64> = f.iter().filter(|o| o["type"] == "polyline" && ys(o)[0] == ys(o)[1]).map(|o| ys(o)[0]).collect();
        assert!(rows.windows(2).all(|w| w[1] > w[0]));
        let gaps: Vec<f64> = rows.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(gaps.first().unwrap() > gaps.last().unwrap());
    }

    #[test]
    fn box_has_top_and_side_with_light_ordering() {
        let b = solid_box("b", "w", PX, 5.0, 0.0, 60.0, 40.0, 30.0, "#d08040");
        let lum = |o: &Value| {
            let c = hex_rgb(o["fill"].as_str().unwrap());
            c[0] + c[1] + c[2]
        };
        let (top, front, side) = (find(&b, "b_top"), find(&b, "b_front"), find(&b, "b_side"));
        assert!(lum(top) > lum(front) && lum(front) > lum(side), "top lightest, side darkest");
        // oblique offset: the back is up and to the right of the front, in the ratio 0.5 : 0.35
        let (tx, ty) = (xs(top), ys(top));
        let (dx, dy) = (tx[3] - tx[0], ty[3] - ty[0]);
        assert!(dx > 0.0 && dy > 0.0 && ((dy / dx) - OBL_DY / OBL_DX).abs() < 1e-3);
        assert!(xs(side).iter().cloned().fold(f64::MIN, f64::max) > xs(front).iter().cloned().fold(f64::MIN, f64::max));
    }

    #[test]
    fn cylinder_is_shaded_left_to_right_with_lit_top() {
        let c = solid_cylinder("c", "w", PX, 3.0, 0.0, 20.0, 50.0, "#4090d0");
        assert_eq!(find(&c, "c_body")["style"]["gradient"]["angle"], 0);
        assert!(find(&c, "c_body")["style"]["gradient"]["stops"].as_array().unwrap().len() == 4);
        let ty = ys(find(&c, "c_top"));
        let (mn, mx) = (ty.iter().cloned().fold(f64::MAX, f64::min), ty.iter().cloned().fold(f64::MIN, f64::max));
        assert!(mx - mn > 0.1 && mn > 1.5, "ellipse sitting at the cylinder top");
    }

    #[test]
    fn sphere_has_specular_toward_key_light_and_rim() {
        let s = sphere("s", "w", PX, 0.0, 0.0, 40.0, "#ffb347");
        let sp = find(&s, "s_spec");
        let (sx, sy) = (xs(sp), ys(sp));
        let (cx, cy) = (sx.iter().sum::<f64>() / sx.len() as f64, sy.iter().sum::<f64>() / sy.len() as f64);
        assert!(cx < 0.0 && cy > 0.0, "specular is upper-left (x left, y up)");
        let rim = find(&s, "s_rim");
        let rx = xs(rim);
        assert!(rx.iter().sum::<f64>() / rx.len() as f64 > 0.0, "rim light is lower right");
        assert_eq!(find(&s, "s_base")["style"]["gradient"]["kind"], "radial");
    }

    #[test]
    fn shadow_is_offset_right_and_ao_fades_with_height() {
        let sh = contact_shadow("sh", "w", PX, "x", "h", 30.0, 8.0, 10.0, 50.0);
        assert!(sh["points"][0][0].as_str().unwrap().contains(&format!("{}*max(0,h)", n(OBL_DY))), "x shifts with height away from the key light");
        assert!(sh["opacity"].as_str().unwrap().contains("max(0.3"));
        let ao = ao_halo("ao", "w", PX, "x", "h", 20.0, 6.0, 1.5);
        assert!(ao["opacity"].as_str().unwrap().contains("1.5") && ao["style"]["shadow"]["blur"].as_f64().unwrap() > 0.0);
    }

    #[test]
    fn card_is_extruded_at_the_oblique_angle_with_shadow() {
        let c = card("c", "w", PX, 0.0, 0.0, 300.0, 200.0, 14.0, "#33405f", true);
        let st = &c[0]["style"];
        assert_eq!(st["extrude"]["depth"], 14.0);
        let ang = st["extrude"]["angle"].as_f64().unwrap();
        assert!((ang.to_radians().tan() - OBL_DY / OBL_DX).abs() < 1e-9);
        assert!(st["shadow"].is_object() && st["corner_radius"].as_f64().unwrap() > 0.0);
        assert!(c.iter().any(|o| o["id"] == "c_inset"));
    }

    #[test]
    fn spring_coil_is_an_even_helix_with_bright_near_strands() {
        let c = spring_coil("sp", "w", PX, "0", "x", 1.0, 9, 30.0);
        let p = c[0]["points"].as_array().unwrap();
        assert!(p.len() >= 9 * 8, "many samples per loop");
        assert_eq!(p[0][0], "0");
        assert_eq!(p.last().unwrap()[0], "x");
        assert!(c[0]["style"]["shadow"].is_object());
        // one bright near strand and highlight per loop, plus the closing half: coils + 1 of each
        assert_eq!(c.iter().filter(|o| o["id"].as_str().unwrap().starts_with("sp_f")).count(), 10);
        assert!(find(&c, "sp_hi")["color"] == "#f7faff" && find(&c, "sp_hi1").is_object());
        assert!(c[1]["width"].as_f64().unwrap() < c[0]["width"].as_f64().unwrap());
        // evaluate with the free end at x = xb: the wire never runs backwards in x, and the loop tops are evenly spaced
        for xb in [1.5f64, 4.0, 9.0] {
            let at = |q: &[String; 2]| -> (f64, f64) {
                let e = |t: &str| prayog_core::expr::Expr::parse(t).unwrap().eval(&[("x", xb)]).unwrap();
                (e(&q[0]), e(&q[1]))
            };
            let v: Vec<(f64, f64)> = p.iter().map(|q| at(&[q[0].as_str().unwrap().to_string(), q[1].as_str().unwrap().to_string()])).collect();
            // the loop shift scales with the spring's length: at most a pitch per loop even when squeezed, so no scribble
            let width = v.iter().map(|q| q.0).fold(f64::MIN, f64::max) - v.iter().map(|q| q.0).fold(f64::MAX, f64::min);
            assert!(width <= xb + 1.0, "coil stays within its ends (+ one loop shift) at xb = {xb}");
            let tops: Vec<f64> = (0..9).map(|k| v[1 + k * 16 + 4].0).collect();
            let gaps: Vec<f64> = tops.windows(2).map(|w| w[1] - w[0]).collect();
            assert!(gaps.iter().all(|g| (g - gaps[0]).abs() < 1e-4 && *g > 0.0), "even pitch at xb = {xb}");
            // ends sit on the centre line at the wall and at the block
            assert!((v[0].1 - 1.0).abs() < 1e-9 && (v.last().unwrap().1 - 1.0).abs() < 1e-9);
        }
    }

    #[test]
    fn floor_ticks_sit_on_the_floor_just_above_the_near_edge() {
        let t = floor_ticks("ft", "w", PX, -5.0, &[(0.0, "0".into()), (5.0, "5".into())]);
        assert_eq!(t.len(), 4);
        let y: f64 = t[1]["at"][1].as_str().unwrap().parse().unwrap();
        assert!(y > -5.0 && y < -3.5);
        assert_eq!(t[3]["text"], "5");
    }

    #[test]
    fn rgba_appends_alpha_and_sphere_glow_fades_to_zero() {
        assert_eq!(rgba("#ffffff", 0.0), "#ffffff00");
        assert_eq!(rgba("#102030", 1.0), "#102030ff");
        let s = sphere("s", "w", PX, 0.0, 0.0, 40.0, "#ffb347");
        let stops = find(&s, "s_lit")["style"]["gradient"]["stops"].as_array().unwrap();
        assert_eq!(stops.last().unwrap(), "#ffb34700");
    }

    #[test]
    fn scale_policy_and_frame() {
        assert!(subject_px(1280.0) >= 70.0);
        let r = frame_rect(1280.0, 720.0, 42.0, 12.0, 85.0, 150.0, 60.0);
        assert!(r[2] >= 1100.0, "tight: the world fills the width");
        assert!(axes_needed(true) && !axes_needed(false));
    }
}
