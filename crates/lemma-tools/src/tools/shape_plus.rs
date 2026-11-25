//! Tier 2 shapes, built ONLY by calling tier-1 tools through the registry:
//! `shape_triangle`, `shape_brace`, `shape_dot_grid`.
use super::build::*;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::{call_nested, ToolDef};
use crate::scene::{fresh_id, find_object};
use crate::session::Session;
use crate::tool;
use crate::types::{check_id, resolve_space, Color, Coord, Point, Space};
use serde_json::{json, Value};

shape_args!(
    TriangleArgs {
        /// Three corners [A, B, C] (plain numbers). Give exactly one of vertices, sss, legs.
        vertices: Option<[Point; 3]>,
        /// Side lengths [a, b, c]: A at `at`, B to its right (AB = c), C above (BC = a, CA = b).
        sss: Option<[f64; 3]>,
        /// Right triangle by legs [horizontal, vertical]: the right angle at `at`, legs going right and up.
        legs: Option<[f64; 2]>,
        /// Where A (sss) or the right-angle corner (legs) goes. Default [0, 0] on axes; required on the canvas.
        at: Option<Point>,
        /// Labels for the edges V0-V1, V1-V2, V2-V0 (e.g. ["b", "c", "a"]). Shorter lists leave edges unlabelled.
        side_labels: Option<Vec<String>>,
        /// Colours for those labels (palette roles or hex).
        label_colors: Option<Vec<Color>>,
        /// Label font size (default 28).
        label_size: Option<f32>,
        /// Gap between an edge and its label in scene units (default 24).
        label_offset: Option<f64>,
        /// Add a right-angle marker at the 90 degree corner (default false; error if there is none).
        right_angle: Option<bool>,
        space: Option<String>,
    }
);
shape_args!(
    BraceArgs {
        /// The two ends of the span the brace covers (plain numbers).
        from: Point,
        to: Point,
        /// Optional label at the tip.
        text: Option<String>,
        /// Which side the tip points to, seen from `from` to `to`: left | right (default right).
        side: Option<String>,
        /// How far the tip sticks out, in scene units (default 16).
        depth: Option<f64>,
        space: Option<String>,
    }
);
shape_args!(
    DotGridArgs {
        rows: u32,
        cols: u32,
        /// Centre of the grid.
        at: Point,
        /// Distance between dots in scene units on the canvas, in axes units on axes (default 40 / 1).
        spacing: Option<f64>,
        /// Dot radius (default 6).
        radius: Option<f32>,
        /// [row, col] pairs (from 0, top-left first) drawn in `highlight_color`.
        highlight: Option<Vec<[u32; 2]>>,
        highlight_color: Option<Color>,
        space: Option<String>,
    }
);

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!("shape_triangle", "shape", 2, "A triangle from vertices, three side lengths (sss) or a right triangle by legs, with optional side labels and a right-angle marker. One group.", TriangleArgs, r#"{"legs":[4,3],"at":[0,0],"space":"frame","side_labels":["b","c","a"],"right_angle":true,"id":"tri"}"#, shape_triangle),
        tool!("shape_brace", "shape", 2, "A curly brace (polyline) across a span, with an optional label at its tip.", BraceArgs, r#"{"from":[0,0],"to":[4,0],"text":"4","side":"right","space":"frame"}"#, shape_brace),
        tool!("shape_dot_grid", "shape", 2, "A rows x cols grid of dots, optionally highlighting some (counting, arrays, area models).", DotGridArgs, r#"{"rows":3,"cols":4,"at":[640,360],"highlight":[[0,0],[0,1]]}"#, shape_dot_grid),
    ]
}

fn space_is_canvas(s: &Session, space: &Option<String>) -> Result<bool> {
    Ok(matches!(resolve_space(s.scene(), space.as_deref())?, Space::Canvas))
}

fn user_pt(canvas: bool, frame: [f64; 2]) -> [f64; 2] {
    [frame[0], if canvas { -frame[1] } else { frame[1] }]
}

fn shape_triangle(s: &mut Session, a: TriangleArgs) -> Result<Outcome> {
    let given = [a.vertices.is_some(), a.sss.is_some(), a.legs.is_some()].iter().filter(|b| **b).count();
    if given != 1 {
        return Err("give exactly one of vertices, sss or legs".into());
    }
    let canvas = space_is_canvas(s, &a.space)?;
    let scratch_fr = {
        let mut d = s.doc().clone();
        frame_for(&mut d, a.space.as_deref())?
    };
    let origin = match &a.at {
        Some(p) => scratch_fr.num(p, "a triangle")?,
        None if canvas => return Err("on the canvas give `at` (where the triangle goes)".into()),
        None => [0.0, 0.0],
    };
    // corners in frame coordinates
    let v: [[f64; 2]; 3] = if let Some(vs) = &a.vertices {
        [scratch_fr.num(&vs[0], "a triangle")?, scratch_fr.num(&vs[1], "a triangle")?, scratch_fr.num(&vs[2], "a triangle")?]
    } else if let Some([la, lb, lc]) = a.sss {
        if ![la, lb, lc].iter().all(|x| x.is_finite() && *x > 0.0) || la + lb <= lc || lb + lc <= la || la + lc <= lb {
            return Err(ToolError(format!("sides {la}, {lb}, {lc} do not make a triangle (each must be shorter than the other two together)")));
        }
        let cx = (lb * lb + lc * lc - la * la) / (2.0 * lc);
        let cy = (lb * lb - cx * cx).max(0.0).sqrt();
        [origin, [origin[0] + lc, origin[1]], [origin[0] + cx, origin[1] + cy]]
    } else {
        let [h, vt] = a.legs.ok_or("legs missing")?;
        if !(h > 0.0 && vt > 0.0 && h.is_finite() && vt.is_finite()) {
            return Err(ToolError(format!("legs must be positive numbers, got {h} and {vt}")));
        }
        [origin, [origin[0] + h, origin[1]], [origin[0], origin[1] + vt]]
    };
    let cross = (v[1][0] - v[0][0]) * (v[2][1] - v[0][1]) - (v[1][1] - v[0][1]) * (v[2][0] - v[0][0]);
    if cross.abs() < 1e-9 {
        return Err("the three corners lie on one line".into());
    }
    // right-angle corner, if any (in px so the test matches what is drawn)
    let px = scratch_fr.px;
    let right_at = (0..3).find(|&i| {
        let (p, q, r) = (v[i], v[(i + 1) % 3], v[(i + 2) % 3]);
        let (a1, b1) = ([(q[0] - p[0]) * px[0], (q[1] - p[1]) * px[1]], [(r[0] - p[0]) * px[0], (r[1] - p[1]) * px[1]]);
        (a1[0] * b1[0] + a1[1] * b1[1]).abs() < 1e-6 * (a1[0].hypot(a1[1]) * b1[0].hypot(b1[1])).max(1.0)
    });
    if a.right_angle == Some(true) && right_at.is_none() {
        return Err("right_angle needs a 90 degree corner, and this triangle has none".into());
    }
    let labels = a.side_labels.clone().unwrap_or_default();
    if labels.len() > 3 {
        return Err(ToolError(format!("side_labels has {} entries; a triangle has 3 edges", labels.len())));
    }
    if let Some(c) = &a.label_colors {
        if c.len() > 3 {
            return Err("label_colors has more than 3 entries".into());
        }
    }
    let c = a.common();
    let gid = c.id.clone().unwrap_or_else(|| fresh_id(s.scene(), "tri"));
    check_id(&gid)?;
    if find_object(s.scene(), &gid).is_some() {
        return Err(ToolError(format!("id `{gid}` already exists")));
    }
    let space = a.space.clone();
    let uv = |p: [f64; 2]| json!([n_(user_pt(canvas, p)[0]), n_(user_pt(canvas, p)[1])]);
    let centroid = [(v[0][0] + v[1][0] + v[2][0]) / 3.0, (v[0][1] + v[1][1] + v[2][1]) / 3.0];

    s.batch("shape_triangle", |s| {
        let mut kids = vec![];
        let mut poly = json!({"points": [uv(v[0]), uv(v[1]), uv(v[2])], "id": format!("{gid}_body")});
        if let Some(sp) = &space {
            poly["space"] = json!(sp);
        }
        if let Some(st) = &c.style {
            poly["style"] = json!(st);
        }
        kids.extend(call_nested(s, "shape_triangle", "shape_polygon", poly)?.created);
        let size = a.label_size.unwrap_or(28.0);
        let off = a.label_offset.unwrap_or(24.0);
        for (i, text) in labels.iter().enumerate() {
            let (p, q) = (v[i], v[(i + 1) % 3]);
            let mid = [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0];
            // outward = away from the centroid, perpendicular to the edge (in px)
            let e = [(q[0] - p[0]) * px[0], (q[1] - p[1]) * px[1]];
            let mut nrm = [-e[1], e[0]];
            let to_mid = [(mid[0] - centroid[0]) * px[0], (mid[1] - centroid[1]) * px[1]];
            if nrm[0] * to_mid[0] + nrm[1] * to_mid[1] < 0.0 {
                nrm = [-nrm[0], -nrm[1]];
            }
            let m = nrm[0].hypot(nrm[1]).max(1e-9);
            // the label's centre; text is placed by its baseline, so drop it by ~0.3 size
            let centre_px = [nrm[0] / m * (off + size as f64 * 0.25), nrm[1] / m * (off + size as f64 * 0.25)];
            let at = [mid[0] + centre_px[0] / px[0], mid[1] + centre_px[1] / px[1] - size as f64 * 0.3 / px[1]];
            let mut t = json!({"text": text, "at": uv(at), "size": size, "id": format!("{gid}_l{i}")});
            if let Some(sp) = &space {
                t["space"] = json!(sp);
            }
            if let Some(col) = a.label_colors.as_ref().and_then(|c| c.get(i)) {
                t["style"] = json!({"color": col});
            }
            kids.extend(call_nested(s, "shape_triangle", "text_add", t)?.created);
        }
        if a.right_angle == Some(true) {
            let i = right_at.ok_or("no right angle")?;
            let (p, q, r) = (v[i], v[(i + 1) % 3], v[(i + 2) % 3]);
            let mut ra = json!({"at": uv(p), "dir1": uv([q[0] - p[0] + 0.0, q[1] - p[1]]), "dir2": uv([r[0] - p[0], r[1] - p[1]]), "id": format!("{gid}_ra")});
            // directions are vectors: undo the point offset of canvas flipping is already handled by uv (y flips for canvas)
            if let Some(sp) = &space {
                ra["space"] = json!(sp);
            }
            kids.extend(call_nested(s, "shape_triangle", "shape_right_angle", ra)?.created);
        }
        let mut g = json!({"ids": kids, "id": gid, "reveal": c.reveal.unwrap_or(false)});
        if let Some(l) = &c.label {
            g["label"] = json!(l);
        }
        if let Some(gr) = &c.group {
            g["group"] = json!(gr);
        }
        let out = call_nested(s, "shape_triangle", "group_create", g)?;
        let mut created = out.created.clone();
        created.extend(kids);
        Ok(Outcome::new(format!("triangle `{gid}`{}", if right_at.is_some() { " (right-angled)" } else { "" })).created(created))
    })
}

fn n_(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}

fn shape_brace(s: &mut Session, a: BraceArgs) -> Result<Outcome> {
    let side = a.side.as_deref().unwrap_or("right");
    if !["left", "right"].contains(&side) {
        return Err(ToolError(format!("side must be left or right, got `{side}`")));
    }
    let depth = a.depth.unwrap_or(16.0);
    if !(depth > 0.0 && depth.is_finite()) {
        return Err(ToolError(format!("depth must be > 0, got {depth}")));
    }
    let canvas = space_is_canvas(s, &a.space)?;
    let fr = {
        let mut d = s.doc().clone();
        frame_for(&mut d, a.space.as_deref())?
    };
    let (p, q) = (fr.num(&a.from, "a brace")?, fr.num(&a.to, "a brace")?);
    let (e_px, len) = {
        let e = [(q[0] - p[0]) * fr.px[0], (q[1] - p[1]) * fr.px[1]];
        (e, e[0].hypot(e[1]))
    };
    if len < 8.0 {
        return Err(ToolError(format!("the brace span is only {len:.1} units long on screen; it needs at least 8")));
    }
    let t = [e_px[0] / len, e_px[1] / len];
    // "right" of A->B on screen, in frame y-up coordinates, is the clockwise normal
    let nrm = if side == "right" { [t[1], -t[0]] } else { [-t[1], t[0]] };
    let r = (len / 4.0).min(depth * 1.2).max(3.0);
    let d = depth / 2.0;
    // profile (u along, v outward) in px
    let steps = 8;
    let mut prof: Vec<[f64; 2]> = vec![];
    for i in 0..=steps {
        let w = i as f64 / steps as f64;
        prof.push([w * r, d * (w * std::f64::consts::FRAC_PI_2).sin()]);
    }
    let mid = len / 2.0;
    for i in 1..=steps {
        let w = i as f64 / steps as f64;
        prof.push([mid - r + w * r, d + d * (1.0 - (w * std::f64::consts::FRAC_PI_2).cos())]);
    }
    let left_half = prof.clone();
    for pt in left_half.iter().rev().skip(1) {
        prof.push([len - pt[0], pt[1]]);
    }
    let pts: Vec<Value> = prof
        .iter()
        .map(|[u, v]| {
            let (px_x, px_y) = (t[0] * u + nrm[0] * v, t[1] * u + nrm[1] * v);
            let f = [p[0] + px_x / fr.px[0], p[1] + px_y / fr.px[1]];
            let uf = user_pt(canvas, f);
            json!([n_(uf[0]), n_(uf[1])])
        })
        .collect();
    let c = a.common();
    let base_id = c.id.clone().unwrap_or_else(|| fresh_id(s.scene(), "brace"));
    check_id(&base_id)?;
    s.batch("shape_brace", |s| {
        let mut line = json!({"points": pts, "space": a.space});
        if let Some(st) = &c.style {
            line["style"] = json!(st);
        }
        if a.text.is_none() {
            line["id"] = json!(base_id);
            line["reveal"] = json!(c.reveal.unwrap_or(false));
            if let Some(l) = &c.label {
                line["label"] = json!(l);
            }
            if let Some(g) = &c.group {
                line["group"] = json!(g);
            }
            let out = call_nested(s, "shape_brace", "shape_polyline", line)?;
            return Ok(Outcome::new(format!("brace `{base_id}`")).created(out.created));
        }
        line["id"] = json!(format!("{base_id}_line"));
        let mut kids = call_nested(s, "shape_brace", "shape_polyline", line)?.created;
        let size = 26.0;
        let tip = (len / 2.0, depth + 6.0 + size * 0.6);
        let (px_x, px_y) = (t[0] * tip.0 + nrm[0] * tip.1, t[1] * tip.0 + nrm[1] * tip.1);
        let f = [p[0] + px_x / fr.px[0], p[1] + (px_y - size * 0.3) / fr.px[1]];
        let uf = user_pt(canvas, f);
        let mut tx = json!({"text": a.text, "at": [n_(uf[0]), n_(uf[1])], "size": size, "space": a.space, "id": format!("{base_id}_label")});
        if let Some(st) = &c.style {
            if let Some(col) = &st.color {
                tx["style"] = json!({"color": col});
            }
        }
        kids.extend(call_nested(s, "shape_brace", "text_add", tx)?.created);
        let mut g = json!({"ids": kids, "id": base_id, "reveal": c.reveal.unwrap_or(false)});
        if let Some(l) = &c.label {
            g["label"] = json!(l);
        }
        if let Some(gr) = &c.group {
            g["group"] = json!(gr);
        }
        let out = call_nested(s, "shape_brace", "group_create", g)?;
        let mut created = out.created;
        created.extend(kids);
        Ok(Outcome::new(format!("brace `{base_id}` with a label")).created(created))
    })
}

fn shape_dot_grid(s: &mut Session, a: DotGridArgs) -> Result<Outcome> {
    if a.rows == 0 || a.cols == 0 || a.rows * a.cols > 200 {
        return Err(ToolError(format!("rows x cols must be between 1 and 200, got {} x {}", a.rows, a.cols)));
    }
    let canvas = space_is_canvas(s, &a.space)?;
    let spacing = a.spacing.unwrap_or(if canvas { 40.0 } else { 1.0 });
    if !(spacing > 0.0 && spacing.is_finite()) {
        return Err(ToolError(format!("spacing must be > 0, got {spacing}")));
    }
    let hl = a.highlight.clone().unwrap_or_default();
    for [r, cc] in &hl {
        if *r >= a.rows || *cc >= a.cols {
            return Err(ToolError(format!("highlight [{r}, {cc}] is outside the {} x {} grid (rows and columns count from 0)", a.rows, a.cols)));
        }
    }
    let at = {
        let mut d = s.doc().clone();
        let fr = frame_for(&mut d, a.space.as_deref())?;
        let f = fr.num(&a.at, "a dot grid")?;
        fr.user(f)
    };
    let c = a.common();
    let gid = c.id.clone().unwrap_or_else(|| fresh_id(s.scene(), "dots"));
    check_id(&gid)?;
    let _ = Coord::Num(0.0);
    s.batch("shape_dot_grid", |s| {
        let mut ids = vec![];
        for r in 0..a.rows {
            for col in 0..a.cols {
                let x = at[0] + (col as f64 - (a.cols as f64 - 1.0) / 2.0) * spacing;
                let dy = (r as f64 - (a.rows as f64 - 1.0) / 2.0) * spacing;
                let y = if canvas { at[1] + dy } else { at[1] - dy };
                let mut args = json!({"at": [n_(x), n_(y)], "id": format!("{gid}_{r}_{col}"), "space": a.space, "radius": a.radius});
                let style = match (&a.highlight_color, hl.contains(&[r, col])) {
                    (_, true) => json!({"color": a.highlight_color.clone().unwrap_or(Color("accent".into()))}),
                    _ => c.style.as_ref().map(|st| json!(st)).unwrap_or(Value::Null),
                };
                if !style.is_null() {
                    args["style"] = style;
                }
                ids.extend(call_nested(s, "shape_dot_grid", "shape_point", args)?.created);
            }
        }
        let mut g = json!({"ids": ids, "id": gid, "reveal": c.reveal.unwrap_or(false)});
        if let Some(l) = &c.label {
            g["label"] = json!(l);
        }
        if let Some(gr) = &c.group {
            g["group"] = json!(gr);
        }
        let out = call_nested(s, "shape_dot_grid", "group_create", g)?;
        let mut created = out.created;
        created.extend(ids);
        Ok(Outcome::new(format!("{} x {} dot grid `{gid}`", a.rows, a.cols)).created(created))
    })
}
