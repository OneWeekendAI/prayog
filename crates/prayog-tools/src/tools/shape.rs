//! Tier 1 shapes: one object (or one small group) each, built straight on the engine's kinds.
use super::build::*;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::scene::{require_object, kind_of};
use crate::session::{Doc, Session};
use crate::tool;
use crate::types::{AnchorArg, Anchor, Palette, Point, StyleArgs};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

/// Arrowheads: none, at the end, or at both ends.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ArrowArg {
    None,
    End,
    Both,
}
impl ArrowArg {
    pub fn value(self) -> Value {
        match self {
            ArrowArg::None => Value::Null,
            ArrowArg::End => json!("end"),
            ArrowArg::Both => json!("both"),
        }
    }
}

shape_args!(
    /// A dot.
    PointArgs {
        /// `[x, y]`: numbers or expressions over variables.
        at: Point,
        /// "canvas" (default; y points down) or an axes id (y points up).
        space: Option<String>,
        /// Dot radius in scene units (default 6).
        radius: Option<f32>,
    }
);
shape_args!(
    SegmentArgs {
        from: Point,
        to: Point,
        space: Option<String>,
    }
);
shape_args!(
    LineArgs {
        /// Two points the line passes through (plain numbers).
        from: Point,
        to: Point,
        space: Option<String>,
    }
);
shape_args!(
    RayArgs {
        /// Where the ray starts (plain numbers).
        from: Point,
        /// Any point on the ray, which sets its direction (plain numbers).
        through: Point,
        /// Draw an arrowhead at the far end.
        arrow: Option<bool>,
        space: Option<String>,
    }
);
shape_args!(
    PolylineArgs {
        points: Vec<Point>,
        /// Close the path back to the first point (default false).
        closed: Option<bool>,
        /// none | end | both (not with closed).
        arrow: Option<ArrowArg>,
        space: Option<String>,
    }
);
shape_args!(
    PolygonArgs {
        points: Vec<Point>,
        space: Option<String>,
    }
);
shape_args!(
    RectArgs {
        /// The point of the rectangle named by `anchor`.
        at: Point,
        width: f64,
        height: f64,
        /// center (default) | top | bottom | left | right (edge midpoints) | vertex:0..3 (corners: top-left, top-right, bottom-right, bottom-left).
        anchor: Option<AnchorArg>,
        space: Option<String>,
    }
);
shape_args!(
    SquareArgs {
        /// Square given by one point, its side and an anchor (like rect). Omit when using `on_segment`.
        at: Option<Point>,
        side: Option<f64>,
        anchor: Option<AnchorArg>,
        /// Square built on the segment A to B (plain numbers): the side lies on the segment, on its left.
        on_segment: Option<[Point; 2]>,
        /// Build on the other side of `on_segment`.
        flip: Option<bool>,
        space: Option<String>,
    }
);
shape_args!(
    RegularPolygonArgs {
        center: Point,
        /// Circumradius (measured along x on axes).
        radius: f64,
        /// Number of sides, 3..=60.
        sides: u32,
        /// Direction of the first vertex in degrees, counter-clockwise from the right (default 90: pointing up).
        rotation: Option<f64>,
        space: Option<String>,
    }
);
shape_args!(
    CircleArgs {
        center: Point,
        /// Radius (measured along x on axes; the circle stays round).
        radius: f64,
        space: Option<String>,
    }
);
shape_args!(
    EllipseArgs {
        center: Point,
        rx: f64,
        ry: f64,
        space: Option<String>,
    }
);
shape_args!(
    ArcArgs {
        center: Point,
        radius: f64,
        /// Start angle in degrees, counter-clockwise from the right.
        from_angle: f64,
        to_angle: f64,
        /// none | end | both: arrowheads make a curved arrow.
        arrow: Option<ArrowArg>,
        space: Option<String>,
    }
);
shape_args!(
    SectorArgs {
        center: Point,
        radius: f64,
        from_angle: f64,
        to_angle: f64,
        space: Option<String>,
    }
);
shape_args!(
    ArrowArgs {
        from: Point,
        to: Point,
        /// Arrowheads at both ends.
        double: Option<bool>,
        space: Option<String>,
    }
);
shape_args!(
    VectorArgs {
        /// The vector's [dx, dy].
        components: Point,
        /// Tail position (default the origin).
        from: Option<Point>,
        /// Usually an axes id.
        space: Option<String>,
    }
);
shape_args!(
    RightAngleArgs {
        /// The corner.
        at: Point,
        /// Directions of the two arms.
        dir1: Point,
        dir2: Point,
        /// Arm length in scene units (default 18).
        size: Option<f32>,
        space: Option<String>,
    }
);
shape_args!(
    AngleMarkArgs {
        /// The vertex.
        at: Point,
        /// Start and end angle in degrees, counter-clockwise from the right.
        from_angle: f64,
        to_angle: f64,
        /// Arc radius (default 40).
        radius: Option<f64>,
        /// Optional label such as "θ" or "35°", placed beside the arc.
        text: Option<String>,
        space: Option<String>,
    }
);
shape_args!(
    TickMarksArgs {
        /// Ids of segments to mark (plain numbers).
        targets: Vec<String>,
        /// Marks per segment, 1..=3 (equal marks = equal lengths).
        count: Option<u32>,
        /// Mark length in scene units (default 14).
        size: Option<f32>,
    }
);

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!("shape_point", "shape", 1, "A dot at a point (canvas or axes space). Created hidden until animated; reveal:true adds a default reveal.", PointArgs, r#"{"at":[2,1],"space":"frame","style":{"color":"accent"}}"#, shape_point),
        tool!("shape_segment", "shape", 1, "A straight segment between two points.", SegmentArgs, r#"{"from":[0,0],"to":[4,0],"space":"frame"}"#, shape_segment),
        tool!("shape_line", "shape", 1, "An infinite line through two points, clipped to the visible area (plain numbers).", LineArgs, r#"{"from":[0,0],"to":[1,2],"space":"frame"}"#, shape_line),
        tool!("shape_ray", "shape", 1, "A ray from a point through another, clipped to the visible area (plain numbers).", RayArgs, r#"{"from":[0,0],"through":[2,1],"arrow":true,"space":"frame"}"#, shape_ray),
        tool!("shape_polyline", "shape", 1, "An open or closed path through points; optional arrowheads.", PolylineArgs, r#"{"points":[[0,0],[1,2],[3,1]],"arrow":"end","space":"frame"}"#, shape_polyline),
        tool!("shape_polygon", "shape", 1, "A closed polygon, optionally filled (style.fill, style.fill_opacity).", PolygonArgs, r#"{"points":[[0,0],[4,0],[0,3]],"space":"frame","style":{"fill":"a","fill_opacity":0.2}}"#, shape_polygon),
        tool!("shape_rect", "shape", 1, "A rectangle from a point, width, height and anchor.", RectArgs, r#"{"at":[640,360],"width":300,"height":120,"anchor":"center"}"#, shape_rect),
        tool!("shape_square", "shape", 1, "A square from a point and side, or built on a segment (on_segment) for squares on triangle sides.", SquareArgs, r#"{"on_segment":[[0,0],[4,0]],"flip":true,"space":"frame"}"#, shape_square),
        tool!("shape_regular_polygon", "shape", 1, "A regular n-gon from centre, radius and number of sides.", RegularPolygonArgs, r#"{"center":[640,360],"radius":100,"sides":6}"#, shape_regular_polygon),
        tool!("shape_circle", "shape", 1, "A circle (parametric curve). With style.fill it becomes a group of outline and fill.", CircleArgs, r#"{"center":[0,0],"radius":2,"space":"frame"}"#, shape_circle),
        tool!("shape_ellipse", "shape", 1, "An ellipse (parametric curve) from centre and two radii.", EllipseArgs, r#"{"center":[640,360],"rx":200,"ry":100}"#, shape_ellipse),
        tool!("shape_arc", "shape", 1, "A circular arc between two angles (parametric); arrowheads make a curved arrow.", ArcArgs, r#"{"center":[0,0],"radius":1.5,"from_angle":0,"to_angle":90,"arrow":"end","space":"frame"}"#, shape_arc),
        tool!("shape_sector", "shape", 1, "A pie slice: arc plus two radii (a group), optionally filled.", SectorArgs, r#"{"center":[0,0],"radius":2,"from_angle":0,"to_angle":60,"space":"frame"}"#, shape_sector),
        tool!("shape_arrow", "shape", 1, "An arrow from one point to another (single or double headed).", ArrowArgs, r#"{"from":[0,0],"to":[3,2],"space":"frame"}"#, shape_arrow),
        tool!("shape_vector", "shape", 1, "A vector [dx, dy] drawn from a point (default the origin) of an axes space.", VectorArgs, r#"{"components":[2,3],"space":"frame"}"#, shape_vector),
        tool!("shape_right_angle", "shape", 1, "A right-angle square marker at a corner between two directions.", RightAngleArgs, r#"{"at":[0,0],"dir1":[1,0],"dir2":[0,1],"space":"frame"}"#, shape_right_angle),
        tool!("shape_angle_mark", "shape", 1, "An angle arc at a vertex, with an optional label.", AngleMarkArgs, r#"{"at":[0,0],"from_angle":0,"to_angle":40,"radius":50,"text":"θ","space":"frame"}"#, shape_angle_mark),
        tool!("shape_tick_marks", "shape", 1, "Equal-length tick marks across the middle of segments (marks equal sides).", TickMarksArgs, r#"{"targets":["seg1","seg2"],"count":1}"#, shape_tick_marks),
    ]
}

// ---------------------------------------------------------------- builders shared with other tools

// mirrors the tool parameter list.
#[allow(clippy::too_many_arguments)]
pub fn mk_point(d: &mut Doc, pal: &Palette, c: &Common, on: &str, p: &[String; 2], radius: Option<f32>, w: &mut Vec<String>, inner: bool) -> Result<String> {
    add_object(d, pal, c, "pt", json!({"type": "point", "on": on, "x": p[0], "y": p[1], "radius": radius}), w, inner)
}

// mirrors the tool parameter list.
#[allow(clippy::too_many_arguments)]
pub fn mk_segment(d: &mut Doc, pal: &Palette, c: &Common, on: &str, a: &[String; 2], b: &[String; 2], arrow: ArrowArg, w: &mut Vec<String>, inner: bool) -> Result<String> {
    let mut f = json!({"type": "segment", "on": on, "from": pt_json(a), "to": pt_json(b)});
    if arrow != ArrowArg::None {
        f["arrow"] = arrow.value();
    }
    add_object(d, pal, c, "seg", f, w, inner)
}

// mirrors the tool parameter list.
#[allow(clippy::too_many_arguments)]
pub fn mk_polyline(d: &mut Doc, pal: &Palette, c: &Common, on: &str, pts: &[[String; 2]], closed: bool, arrow: ArrowArg, w: &mut Vec<String>, inner: bool) -> Result<String> {
    let mut f = json!({"type": "polyline", "on": on, "points": pts.iter().map(pt_json).collect::<Vec<_>>(), "closed": closed});
    if arrow != ArrowArg::None {
        f["arrow"] = arrow.value();
    }
    add_object(d, pal, c, "pl", f, w, inner)
}

pub fn mk_polygon(d: &mut Doc, pal: &Palette, c: &Common, on: &str, pts: &[[String; 2]], w: &mut Vec<String>, inner: bool) -> Result<String> {
    let mut c = c.clone();
    if let Some(st) = &mut c.style {
        if st.fill.is_some() && st.fill_opacity.is_none() {
            st.fill_opacity = Some(0.2);
        }
    }
    add_object(d, pal, &c, "poly", json!({"type": "polygon", "on": on, "points": pts.iter().map(pt_json).collect::<Vec<_>>(), "closed": true}), w, inner)
}

#[allow(clippy::too_many_arguments)]
pub fn mk_param(d: &mut Doc, pal: &Palette, c: &Common, on: &str, x: String, y: String, s0: f64, s1: f64, arrow: ArrowArg, w: &mut Vec<String>, inner: bool) -> Result<String> {
    let mut f = json!({"type": "parametric", "on": on, "x": x, "y": y, "s_range": [s0, s1]});
    if arrow != ArrowArg::None {
        f["arrow"] = arrow.value();
    }
    add_object(d, pal, c, "par", f, w, inner)
}

/// Fill-only polygon part (no outline), sharing the shape's colour.
fn mk_fill(d: &mut Doc, pal: &Palette, base: &Common, on: &str, id: String, ring: &[[String; 2]], w: &mut Vec<String>) -> Result<Option<String>> {
    let Some(st) = &base.style else { return Ok(None) };
    let Some(fill) = st.fill.clone() else { return Ok(None) };
    let style = StyleArgs { fill: Some(fill), fill_opacity: Some(st.fill_opacity.unwrap_or(0.25)), look: st.look.clone(), ..Default::default() };
    let c = Common { id: Some(id), style: Some(style), ..Default::default() };
    let pid = add_object(d, pal, &c, "poly", json!({"type": "polygon", "on": on, "points": ring.iter().map(pt_json).collect::<Vec<_>>(), "closed": true, "width": 0.0}), w, true)?;
    Ok(Some(pid))
}

fn finish_one(summary: String, id: String, w: Vec<String>) -> Result<Outcome> {
    Ok(done(summary, vec![id], w))
}

fn check_len(pts: &[Point], min: usize, what: &str) -> Result<()> {
    if pts.len() < min {
        return Err(ToolError(format!("{what} needs at least {min} points, got {}", pts.len())));
    }
    Ok(())
}

fn finite(v: f64, name: &str) -> Result<f64> {
    if v.is_finite() { Ok(v) } else { Err(ToolError(format!("{name} must be a finite number"))) }
}

fn positive(v: f64, name: &str) -> Result<f64> {
    if v.is_finite() && v > 0.0 { Ok(v) } else { Err(ToolError(format!("{name} must be a positive number, got {v}"))) }
}

// ---------------------------------------------------------------- tools

fn shape_point(s: &mut Session, a: PointArgs) -> Result<Outcome> {
    let (c, pal, mut w) = (a.common(), s.palette().clone(), vec![]);
    let id = s.edit(|d| {
        let fr = frame_for(d, a.space.as_deref())?;
        let p = fr.pt(&a.at, &vars(d))?;
        mk_point(d, &pal, &c, &fr.on, &p, a.radius, &mut w, false)
    })?;
    finish_one(format!("point `{id}` at ({}, {})", p_str(&a.at[0]), p_str(&a.at[1])), id, w)
}

fn p_str(c: &crate::types::Coord) -> String {
    match c {
        crate::types::Coord::Num(v) => n(*v),
        crate::types::Coord::Expr(e) => e.clone(),
    }
}

fn shape_segment(s: &mut Session, a: SegmentArgs) -> Result<Outcome> {
    let (c, pal, mut w) = (a.common(), s.palette().clone(), vec![]);
    let id = s.edit(|d| {
        let fr = frame_for(d, a.space.as_deref())?;
        let v = vars(d);
        let (p, q) = (fr.pt(&a.from, &v)?, fr.pt(&a.to, &v)?);
        mk_segment(d, &pal, &c, &fr.on, &p, &q, ArrowArg::None, &mut w, false)
    })?;
    finish_one(format!("segment `{id}`"), id, w)
}

/// Where the line from `p` along `dir` leaves the box; (t_min, t_max) over t in (-inf, inf).
fn clip_param(p: [f64; 2], dir: [f64; 2], xr: [f64; 2], yr: [f64; 2]) -> Option<(f64, f64)> {
    let (mut t0, mut t1) = (f64::NEG_INFINITY, f64::INFINITY);
    for (pp, dd, lo, hi) in [(p[0], dir[0], xr[0], xr[1]), (p[1], dir[1], yr[0], yr[1])] {
        if dd.abs() < 1e-12 {
            if pp < lo || pp > hi {
                return None;
            }
        } else {
            let (a, b) = ((lo - pp) / dd, (hi - pp) / dd);
            t0 = t0.max(a.min(b));
            t1 = t1.min(a.max(b));
        }
    }
    if t0 <= t1 { Some((t0, t1)) } else { None }
}

fn shape_line(s: &mut Session, a: LineArgs) -> Result<Outcome> {
    let (c, pal, mut w) = (a.common(), s.palette().clone(), vec![]);
    let id = s.edit(|d| {
        let fr = frame_for(d, a.space.as_deref())?;
        let (p, q) = (fr.num(&a.from, "a line")?, fr.num(&a.to, "a line")?);
        let dir = [q[0] - p[0], q[1] - p[1]];
        if dir[0].abs() < 1e-12 && dir[1].abs() < 1e-12 {
            return Err(ToolError("a line needs two different points".into()));
        }
        let (t0, t1) = clip_param(p, dir, fr.xr, fr.yr).ok_or("the line does not cross the visible area")?;
        let at = |t: f64| fr.strs([p[0] + dir[0] * t, p[1] + dir[1] * t]);
        mk_segment(d, &pal, &c, &fr.on, &at(t0), &at(t1), ArrowArg::None, &mut w, false)
    })?;
    finish_one(format!("line `{id}` (a segment clipped to the visible area)"), id, w)
}

fn shape_ray(s: &mut Session, a: RayArgs) -> Result<Outcome> {
    let (c, pal, mut w) = (a.common(), s.palette().clone(), vec![]);
    let id = s.edit(|d| {
        let fr = frame_for(d, a.space.as_deref())?;
        let (p, q) = (fr.num(&a.from, "a ray")?, fr.num(&a.through, "a ray")?);
        let dir = [q[0] - p[0], q[1] - p[1]];
        if dir[0].abs() < 1e-12 && dir[1].abs() < 1e-12 {
            return Err(ToolError("a ray needs two different points".into()));
        }
        let (_, t1) = clip_param(p, dir, fr.xr, fr.yr).ok_or("the ray does not cross the visible area")?;
        if t1 <= 0.0 {
            return Err(ToolError("the ray starts outside the visible area and points away from it".into()));
        }
        let end = fr.strs([p[0] + dir[0] * t1, p[1] + dir[1] * t1]);
        mk_segment(d, &pal, &c, &fr.on, &fr.strs(p), &end, if a.arrow == Some(true) { ArrowArg::End } else { ArrowArg::None }, &mut w, false)
    })?;
    finish_one(format!("ray `{id}`"), id, w)
}

fn pts_of(fr: &Fr, d: &Doc, pts: &[Point]) -> Result<Vec<[String; 2]>> {
    let v = vars(d);
    pts.iter().map(|p| fr.pt(p, &v)).collect()
}

fn shape_polyline(s: &mut Session, a: PolylineArgs) -> Result<Outcome> {
    check_len(&a.points, 2, "a polyline")?;
    let closed = a.closed == Some(true);
    let arrow = a.arrow.unwrap_or(ArrowArg::None);
    if closed && arrow != ArrowArg::None {
        return Err("a closed polyline cannot have arrowheads".into());
    }
    let (c, pal, mut w) = (a.common(), s.palette().clone(), vec![]);
    let id = s.edit(|d| {
        let fr = frame_for(d, a.space.as_deref())?;
        let pts = pts_of(&fr, d, &a.points)?;
        mk_polyline(d, &pal, &c, &fr.on, &pts, closed, arrow, &mut w, false)
    })?;
    finish_one(format!("polyline `{id}` through {} points", a.points.len()), id, w)
}

fn shape_polygon(s: &mut Session, a: PolygonArgs) -> Result<Outcome> {
    check_len(&a.points, 3, "a polygon")?;
    let (c, pal, mut w) = (a.common(), s.palette().clone(), vec![]);
    let id = s.edit(|d| {
        let fr = frame_for(d, a.space.as_deref())?;
        let pts = pts_of(&fr, d, &a.points)?;
        mk_polygon(d, &pal, &c, &fr.on, &pts, &mut w, false)
    })?;
    finish_one(format!("polygon `{id}` with {} corners", a.points.len()), id, w)
}

/// Corners [top-left, top-right, bottom-right, bottom-left] of a rectangle placed by `anchor`.
fn rect_corners(at: &[String; 2], wd: f64, ht: f64, anchor: &Anchor) -> Result<[[String; 2]; 4]> {
    let (hw, hh) = (wd / 2.0, ht / 2.0);
    // offset from the anchor point to the centre
    let (dx, dy) = match anchor {
        Anchor::Center => (0.0, 0.0),
        Anchor::Top => (0.0, -hh),
        Anchor::Bottom => (0.0, hh),
        Anchor::Left => (hw, 0.0),
        Anchor::Right => (-hw, 0.0),
        Anchor::Vertex(0) => (hw, -hh),
        Anchor::Vertex(1) => (-hw, -hh),
        Anchor::Vertex(2) => (-hw, hh),
        Anchor::Vertex(3) => (hw, hh),
        _ => return Err(ToolError("a rectangle anchor is center, top, bottom, left, right or vertex:0..3".into())),
    };
    let (cx, cy) = (shift(&at[0], dx), shift(&at[1], dy));
    Ok([
        [shift(&cx, -hw), shift(&cy, hh)],
        [shift(&cx, hw), shift(&cy, hh)],
        [shift(&cx, hw), shift(&cy, -hh)],
        [shift(&cx, -hw), shift(&cy, -hh)],
    ])
}

// mirrors the tool parameter list.
#[allow(clippy::too_many_arguments)]
fn rect_like(s: &mut Session, space: &Option<String>, c: Common, at: &Point, wd: f64, ht: f64, anchor: &Option<AnchorArg>, what: &str) -> Result<Outcome> {
    positive(wd, "width")?;
    positive(ht, "height")?;
    let anchor = anchor.as_ref().map(|a| a.parse()).transpose()?.unwrap_or(Anchor::Center);
    let (pal, mut w) = (s.palette().clone(), vec![]);
    let id = s.edit(|d| {
        let fr = frame_for(d, space.as_deref())?;
        let p = fr.pt(at, &vars(d))?;
        let corners = rect_corners(&p, wd, ht, &anchor)?;
        mk_polygon(d, &pal, &c, &fr.on, &corners, &mut w, false)
    })?;
    finish_one(format!("{what} `{id}` {wd} x {ht}"), id, w)
}

fn shape_rect(s: &mut Session, a: RectArgs) -> Result<Outcome> {
    rect_like(s, &a.space, a.common(), &a.at, a.width, a.height, &a.anchor, "rectangle")
}

fn shape_square(s: &mut Session, a: SquareArgs) -> Result<Outcome> {
    if let Some(seg) = &a.on_segment {
        if a.at.is_some() || a.side.is_some() {
            return Err("give either on_segment, or at + side, not both".into());
        }
        let (c, pal, mut w) = (a.common(), s.palette().clone(), vec![]);
        let flip = a.flip == Some(true);
        let id = s.edit(|d| {
            let fr = frame_for(d, a.space.as_deref())?;
            let (p, q) = (fr.num(&seg[0], "a square on a segment")?, fr.num(&seg[1], "a square on a segment")?);
            let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
            if dx == 0.0 && dy == 0.0 {
                return Err(ToolError("the segment has zero length".into()));
            }
            // left normal of A->B, worked out in px space so the square is square on screen
            let sign = if flip { -1.0 } else { 1.0 };
            let nrm = [-sign * dy * fr.px[1] / fr.px[0], sign * dx * fr.px[0] / fr.px[1]];
            let pts = [p, q, [q[0] + nrm[0], q[1] + nrm[1]], [p[0] + nrm[0], p[1] + nrm[1]]].map(|v| fr.strs(v));
            mk_polygon(d, &pal, &c, &fr.on, &pts, &mut w, false)
        })?;
        return finish_one(format!("square `{id}` on a segment"), id, w);
    }
    let (Some(at), Some(side)) = (&a.at, a.side) else {
        return Err("a square needs `at` and `side` (or `on_segment`)".into());
    };
    rect_like(s, &a.space, a.common(), at, side, side, &a.anchor, "square")
}

fn shape_regular_polygon(s: &mut Session, a: RegularPolygonArgs) -> Result<Outcome> {
    positive(a.radius, "radius")?;
    if !(3..=60).contains(&a.sides) {
        return Err(ToolError(format!("sides must be between 3 and 60, got {}", a.sides)));
    }
    let (c, pal, mut w) = (a.common(), s.palette().clone(), vec![]);
    let rot = a.rotation.unwrap_or(90.0).to_radians();
    let id = s.edit(|d| {
        let fr = frame_for(d, a.space.as_deref())?;
        let ctr = fr.pt(&a.center, &vars(d))?;
        let ry = a.radius * fr.px[0] / fr.px[1];
        let pts: Vec<[String; 2]> = (0..a.sides)
            .map(|k| {
                let t = rot + std::f64::consts::TAU * k as f64 / a.sides as f64;
                [shift(&ctr[0], a.radius * t.cos()), shift(&ctr[1], ry * t.sin())]
            })
            .collect();
        mk_polygon(d, &pal, &c, &fr.on, &pts, &mut w, false)
    })?;
    finish_one(format!("regular {}-gon `{id}`", a.sides), id, w)
}

/// Outline curve, plus a fill part when the style has `fill`; returns the id of the whole shape.
#[allow(clippy::too_many_arguments)]
fn curve_shape(s: &mut Session, space: &Option<String>, c: Common, ctr: &Point, rx: f64, ry_units: f64, a0: f64, a1: f64, arrow: ArrowArg, pie: bool, what: &str) -> Result<Outcome> {
    let (pal, mut w) = (s.palette().clone(), vec![]);
    let want_fill = c.style.as_ref().is_some_and(|st| st.fill.is_some());
    let full = (a1 - a0 - std::f64::consts::TAU).abs() < 1e-9;
    let id = s.edit(|d| {
        let fr = frame_for(d, space.as_deref())?;
        let m = fr.pt(ctr, &vars(d))?;
        let ry = ry_units * fr.px[0] / fr.px[1];
        let xe = format!("{}+{}*cos(s)", paren(&m[0]), n(rx));
        let ye = format!("{}+{}*sin(s)", paren(&m[1]), n(ry));
        let simple = !want_fill && !pie;
        if simple {
            return mk_param(d, &pal, &c, &fr.on, xe, ye, (a0 * 1e9).round() / 1e9, (a1 * 1e9).round() / 1e9, arrow, &mut w, false);
        }
        let gid = want_id(d, &c, if pie { "sec" } else { "shp" })?;
        let mut kids = vec![];
        if want_fill {
            let ring = ellipse_ring(&m[0], &m[1], rx, ry, a0, a1, if full { 72 } else { 48 }, pie);
            let fid = part_id(d, &gid, "fill");
            if let Some(f) = mk_fill(d, &pal, &c, &fr.on, fid, &ring, &mut w)? {
                kids.push(f);
            }
        }
        // the 2.5D look (gradient, shadow, extrude ...) belongs to the fill; the outline parts stay plain strokes
        let strip = |mut p: Common| {
            if want_fill {
                if let Some(st) = &mut p.style {
                    st.look.clear();
                }
            }
            p
        };
        let mut pc = strip(part_common(&c, false));
        pc.id = Some(part_id(d, &gid, if pie { "arc" } else { "edge" }));
        kids.push(mk_param(d, &pal, &pc, &fr.on, xe, ye, a0, a1, arrow, &mut w, true)?);
        if pie {
            for (k, ang) in [("r1", a0), ("r2", a1)] {
                let mut sc = strip(part_common(&c, false));
                sc.id = Some(part_id(d, &gid, k));
                let end = [shift(&m[0], rx * ang.cos()), shift(&m[1], ry * ang.sin())];
                kids.push(mk_segment(d, &pal, &sc, &fr.on, &m, &end, ArrowArg::None, &mut w, true)?);
            }
        }
        finish_group(d, &c, "grp", kids, &mut w, gid)
    })?;
    finish_one(format!("{what} `{id}`"), id, w)
}

// 6.283185307 is the intentionally truncated literal used in scene output, not exact TAU.
#[allow(clippy::approx_constant)]
fn shape_circle(s: &mut Session, a: CircleArgs) -> Result<Outcome> {
    positive(a.radius, "radius")?;
    curve_shape(s, &a.space, a.common(), &a.center, a.radius, a.radius, 0.0, 6.283185307, ArrowArg::None, false, "circle")
}

// 6.283185307 is the intentionally truncated literal used in scene output, not exact TAU.
#[allow(clippy::approx_constant)]
fn shape_ellipse(s: &mut Session, a: EllipseArgs) -> Result<Outcome> {
    positive(a.rx, "rx")?;
    positive(a.ry, "ry")?;
    curve_shape(s, &a.space, a.common(), &a.center, a.rx, a.ry, 0.0, 6.283185307, ArrowArg::None, false, "ellipse")
}

fn angles(from: f64, to: f64) -> Result<(f64, f64)> {
    finite(from, "from_angle")?;
    finite(to, "to_angle")?;
    let (a0, mut a1) = (from.to_radians(), to.to_radians());
    while a1 <= a0 {
        a1 += std::f64::consts::TAU;
    }
    if a1 - a0 > std::f64::consts::TAU + 1e-9 {
        return Err(ToolError("an arc spans at most 360 degrees".into()));
    }
    Ok((a0, a1))
}

fn shape_arc(s: &mut Session, a: ArcArgs) -> Result<Outcome> {
    positive(a.radius, "radius")?;
    let (a0, a1) = angles(a.from_angle, a.to_angle)?;
    curve_shape(s, &a.space, a.common(), &a.center, a.radius, a.radius, a0, a1, a.arrow.unwrap_or(ArrowArg::None), false, "arc")
}

fn shape_sector(s: &mut Session, a: SectorArgs) -> Result<Outcome> {
    positive(a.radius, "radius")?;
    let (a0, a1) = angles(a.from_angle, a.to_angle)?;
    curve_shape(s, &a.space, a.common(), &a.center, a.radius, a.radius, a0, a1, ArrowArg::None, true, "sector")
}

fn shape_arrow(s: &mut Session, a: ArrowArgs) -> Result<Outcome> {
    let (c, pal, mut w) = (a.common(), s.palette().clone(), vec![]);
    let id = s.edit(|d| {
        let fr = frame_for(d, a.space.as_deref())?;
        let v = vars(d);
        let (p, q) = (fr.pt(&a.from, &v)?, fr.pt(&a.to, &v)?);
        mk_segment(d, &pal, &c, &fr.on, &p, &q, if a.double == Some(true) { ArrowArg::Both } else { ArrowArg::End }, &mut w, false)
    })?;
    finish_one(format!("arrow `{id}`"), id, w)
}

fn add_exprs(a: &str, b: &str) -> String {
    match (as_num(a), as_num(b)) {
        (Some(x), Some(y)) => n(x + y),
        _ => format!("{}+{}", paren(a), paren(b)),
    }
}

fn shape_vector(s: &mut Session, a: VectorArgs) -> Result<Outcome> {
    let (c, pal, mut w) = (a.common(), s.palette().clone(), vec![]);
    let id = s.edit(|d| {
        let fr = frame_for(d, a.space.as_deref())?;
        let v = vars(d);
        let tail = match &a.from {
            Some(p) => fr.pt(p, &v)?,
            None if fr.canvas => return Err(ToolError("on the canvas a vector needs `from` (there is no origin); give from, or use an axes space".into())),
            None => ["0".into(), "0".into()],
        };
        let comp = fr.pt(&a.components, &v)?;
        let head = [add_exprs(&tail[0], &comp[0]), add_exprs(&tail[1], &comp[1])];
        mk_segment(d, &pal, &c, &fr.on, &tail, &head, ArrowArg::End, &mut w, false)
    })?;
    finish_one(format!("vector `{id}`"), id, w)
}

fn shape_right_angle(s: &mut Session, a: RightAngleArgs) -> Result<Outcome> {
    let size = a.size.unwrap_or(18.0);
    if !(size > 0.0 && size.is_finite()) {
        return Err(ToolError(format!("size must be > 0, got {size}")));
    }
    let (c, pal, mut w) = (a.common(), s.palette().clone(), vec![]);
    let id = s.edit(|d| {
        let fr = frame_for(d, a.space.as_deref())?;
        let v = vars(d);
        let (at, d1, d2) = (fr.pt(&a.at, &v)?, fr.pt(&a.dir1, &v)?, fr.pt(&a.dir2, &v)?);
        add_object(d, &pal, &c, "ra", json!({"type": "right_angle", "on": fr.on, "at": pt_json(&at), "dir1": pt_json(&d1), "dir2": pt_json(&d2), "size": size}), &mut w, false)
    })?;
    finish_one(format!("right-angle marker `{id}`"), id, w)
}

fn shape_angle_mark(s: &mut Session, a: AngleMarkArgs) -> Result<Outcome> {
    let (a0, a1) = angles(a.from_angle, a.to_angle)?;
    let radius = positive(a.radius.unwrap_or(40.0), "radius")?;
    let (c, pal, mut w) = (a.common(), s.palette().clone(), vec![]);
    let id = s.edit(|d| {
        let fr = frame_for(d, a.space.as_deref())?;
        let m = fr.pt(&a.at, &vars(d))?;
        let ry = radius * fr.px[0] / fr.px[1];
        let xe = format!("{}+{}*cos(s)", paren(&m[0]), n(radius));
        let ye = format!("{}+{}*sin(s)", paren(&m[1]), n(ry));
        let Some(text) = &a.text else {
            return mk_param(d, &pal, &c, &fr.on, xe, ye, a0, a1, ArrowArg::None, &mut w, false);
        };
        let gid = want_id(d, &c, "ang")?;
        let mut pc = part_common(&c, false);
        pc.id = Some(part_id(d, &gid, "arc"));
        let arc = mk_param(d, &pal, &pc, &fr.on, xe, ye, a0, a1, ArrowArg::None, &mut w, true)?;
        // label beside the arc, on the bisector, in px
        let mid = (a0 + a1) / 2.0;
        let lr = radius * 1.6 + if fr.canvas { 10.0 } else { 10.0 / fr.px[0] };
        let size = 24.0;
        let mut tc = part_common(&c, false);
        tc.id = Some(part_id(d, &gid, "label"));
        let fields = match fr.canvas {
            true => {
                let (x, y) = (as_num(&m[0]).ok_or("an angle label on the canvas needs a plain-number vertex")?, -as_num(&m[1]).ok_or("an angle label on the canvas needs a plain-number vertex")?);
                json!({"type": "text", "text": text, "pos": [n(x + lr * mid.cos()).parse::<f64>().unwrap_or(0.0), n(y - lr * mid.sin() + size * 0.3).parse::<f64>().unwrap_or(0.0)], "size": size, "align": "center"})
            }
            false => json!({"type": "text", "text": text, "on": fr.on, "at": [shift(&m[0], lr * mid.cos()), shift(&m[1], lr * mid.sin() * fr.px[0] / fr.px[1])], "size": size, "align": "center"}),
        };
        let lab = add_object(d, &pal, &tc, "txt", fields, &mut w, true)?;
        finish_group(d, &c, "grp", vec![arc, lab], &mut w, gid)
    })?;
    finish_one(format!("angle mark `{id}`"), id, w)
}

fn shape_tick_marks(s: &mut Session, a: TickMarksArgs) -> Result<Outcome> {
    if a.targets.is_empty() {
        return Err("targets is empty: give segment ids".into());
    }
    let count = a.count.unwrap_or(1);
    if !(1..=3).contains(&count) {
        return Err(ToolError(format!("count must be 1, 2 or 3, got {count}")));
    }
    let size = a.size.unwrap_or(14.0) as f64;
    if size.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
        return Err("size must be > 0".into());
    }
    let (c, pal, mut w) = (a.common(), s.palette().clone(), vec![]);
    let id = s.edit(|d| {
        let gid = want_id(d, &c, "ticks")?;
        let mut kids = vec![];
        for t in &a.targets {
            let o = require_object(&d.scene, t).map_err(|e| ToolError(format!("{} (give ids of segments)", e.0)))?.clone();
            if kind_of(&o) != "segment" {
                return Err(ToolError(format!("`{t}` is a {}, not a segment", kind_of(&o))));
            }
            let on = o.get("on").and_then(Value::as_str).unwrap_or("canvas").to_string();
            let fr = frame_for(d, Some(&on))?;
            let g = |k: &str, i: usize| o.get(k).and_then(|v| v.get(i)).and_then(Value::as_str).and_then(as_num);
            let (Some(x0), Some(y0), Some(x1), Some(y1)) = (g("from", 0), g("from", 1), g("to", 0), g("to", 1)) else {
                return Err(ToolError(format!("`{t}` has expression ends; tick marks need plain numbers")));
            };
            let mid = [(x0 + x1) / 2.0, (y0 + y1) / 2.0];
            let along = fr.px_vec([x1 - x0, y1 - y0], 1.0);
            let perp = fr.px_vec([-(y1 - y0) * fr.px[1] / fr.px[0], (x1 - x0) * fr.px[0] / fr.px[1]], size / 2.0);
            for k in 0..count {
                let off = (k as f64 - (count as f64 - 1.0) / 2.0) * 7.0;
                let m = [mid[0] + along[0] * off, mid[1] + along[1] * off];
                let (p, q) = (fr.strs([m[0] - perp[0], m[1] - perp[1]]), fr.strs([m[0] + perp[0], m[1] + perp[1]]));
                let mut sc = part_common(&c, true);
                if sc.style.as_ref().is_none_or(|st| st.width.is_none()) {
                    sc.style.get_or_insert_with(Default::default).width = Some(2.5);
                }
                kids.push(mk_segment(d, &pal, &sc, &fr.on, &p, &q, ArrowArg::None, &mut w, true)?);
            }
        }
        let n_marks = kids.len();
        let id = finish_group(d, &c, "ticks", kids, &mut w, gid)?;
        let _ = n_marks;
        Ok(id)
    })?;
    finish_one(format!("tick marks `{id}` on {} segment(s)", a.targets.len()), id, w)
}
