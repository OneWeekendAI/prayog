//! Tier 1 layout frames: axes, number_line, grid.
use super::build::*;
use super::shape::{mk_segment, ArrowArg};
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::scene::{find_object, kind_of};
use crate::session::{Doc, Session};
use crate::tool;
use crate::types::{Color, StyleArgs};
use serde_json::{json, Value};

shape_args!(
    AxesArgs {
        /// [min, max, step] along x.
        x_range: [f64; 3],
        y_range: [f64; 3],
        /// [x, y, w, h] in canvas units (top-left origin). Default: most of the canvas.
        rect: Option<[f64; 4]>,
        /// false makes an invisible coordinate frame (default true).
        show: Option<bool>,
        /// Tick label font size in scene units. Default: from the scene `audience` (secondary 24, primary 32, university 22).
        tick_label_size: Option<f32>,
        /// auto (default) | int | decimal | pi. `auto` writes multiples of pi ("-2π", "π/2") when both ends of the range are multiples of π/2; `int` labels only whole numbers.
        tick_format: Option<String>,
        /// false hides the x axis line with its ticks and labels (default true).
        show_x_axis: Option<bool>,
        /// false hides the y axis line with its ticks and labels (default true).
        show_y_axis: Option<bool>,
        /// Clip graphs, graph areas and parametric curves to the axes box (default true).
        clip: Option<bool>,
    }
);
shape_args!(
    NumberLineArgs {
        /// [min, max, step].
        range: [f64; 3],
        /// Canvas position of the line's centre (default: canvas centre).
        at: Option<[f64; 2]>,
        /// Length in canvas units (default 70% of the width).
        length: Option<f64>,
        /// Tick label font size in scene units. Default: from the scene `audience`.
        tick_label_size: Option<f32>,
    }
);
shape_args!(
    GridArgs {
        /// Draw the grid lines on this existing axes; otherwise a new axes frame is made from x_range, y_range and rect.
        on: Option<String>,
        x_range: Option<[f64; 3]>,
        y_range: Option<[f64; 3]>,
        rect: Option<[f64; 4]>,
        /// Grid spacing (default 1).
        step: Option<f64>,
        /// [x0, y0, x1, y1] in axes coordinates: only grid this region (default the whole range).
        region: Option<[f64; 4]>,
        /// Show the axes of a new frame (default true; only when `on` is absent).
        show_axes: Option<bool>,
    }
);

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!("layout_axes", "layout", 1, "A coordinate frame: visible axes with ticks, or an invisible frame (show:false) to place shapes in maths coordinates. Tick labels scale with the scene audience (tick_label_size overrides), are written as multiples of pi when the range is a multiple of π/2 (tick_format auto|int|decimal|pi), one axis can be hidden (show_x_axis / show_y_axis), and graphs, graph areas and parametric curves are clipped to the box (clip, default true).", AxesArgs, r#"{"x_range":[-3,7,1],"y_range":[-4,7,1],"rect":[140,90,460,506],"show":false,"id":"frame"}"#, layout_axes),
        tool!("layout_number_line", "layout", 1, "A horizontal number line with ticks (tick_label_size overrides the audience size); place points on it with space = its id and y = 0; draw hops with number_line_jump.", NumberLineArgs, r#"{"range":[0,10,1],"at":[640,360],"length":800}"#, layout_number_line),
        tool!("layout_grid", "layout", 1, "A plane with grid lines: new axes plus lines, or lines over a region of existing axes (e.g. unit grids inside squares).", GridArgs, r#"{"on":"frame","region":[0,-4,4,0],"step":1}"#, layout_grid),
    ]
}

fn check_range(name: &str, r: &[f64; 3]) -> Result<()> {
    if r.iter().all(|v| v.is_finite()) && r[0] < r[1] && r[2] > 0.0 {
        Ok(())
    } else {
        Err(ToolError(format!("{name} must be [min, max, step] with min < max and step > 0, got {r:?}")))
    }
}

fn check_rect(r: &[f64; 4]) -> Result<()> {
    if r.iter().all(|v| v.is_finite()) && r[2] > 0.0 && r[3] > 0.0 {
        Ok(())
    } else {
        Err(ToolError(format!("rect must be [x, y, w, h] with w, h > 0, got {r:?}")))
    }
}

fn default_rect(d: &Doc) -> [f64; 4] {
    let (w, h) = (d.scene.pointer("/viewport/w").and_then(Value::as_f64).unwrap_or(1280.0), d.scene.pointer("/viewport/h").and_then(Value::as_f64).unwrap_or(720.0));
    [w * 0.1, h * 0.12, w * 0.8, h * 0.76]
}

// mirrors the tool parameter list.
#[allow(clippy::too_many_arguments)]
fn add_axes(d: &mut Doc, pal: &crate::types::Palette, c: &Common, xr: [f64; 3], yr: [f64; 3], rect: [f64; 4], show: bool, w: &mut Vec<String>, inner: bool) -> Result<String> {
    add_object(d, pal, c, "ax", json!({"type": "axes", "x_range": xr, "y_range": yr, "rect": rect, "show": show}), w, inner)
}

fn add_axes_with(d: &mut Doc, pal: &crate::types::Palette, c: &Common, a: &AxesArgs, rect: [f64; 4], show: bool, w: &mut Vec<String>) -> Result<String> {
    let mut f = json!({"type": "axes", "x_range": a.x_range, "y_range": a.y_range, "rect": rect, "show": show});
    if let Some(z) = a.tick_label_size {
        f["tick_label_size"] = json!(z);
    }
    if let Some(t) = &a.tick_format {
        f["tick_format"] = json!(t);
    }
    for (k, v) in [("show_x_axis", a.show_x_axis), ("show_y_axis", a.show_y_axis), ("clip", a.clip)] {
        if let Some(v) = v {
            f[k] = json!(v);
        }
    }
    add_object(d, pal, c, "ax", f, w, false)
}

fn layout_axes(s: &mut Session, a: AxesArgs) -> Result<Outcome> {
    check_range("x_range", &a.x_range)?;
    check_range("y_range", &a.y_range)?;
    if let Some(r) = &a.rect {
        check_rect(r)?;
    }
    let (c, pal, mut w) = (a.common(), s.palette().clone(), vec![]);
    let show = a.show.unwrap_or(true);
    if let Some(z) = a.tick_label_size {
        if !(z.is_finite() && (6.0..=200.0).contains(&z)) {
            return Err(ToolError(format!("tick_label_size {z} must be between 6 and 200")));
        }
    }
    if let Some(t) = &a.tick_format {
        if !["auto", "int", "decimal", "pi"].contains(&t.as_str()) {
            return Err(ToolError(format!("tick_format must be auto, int, decimal or pi, got `{t}`")));
        }
    }
    let id = s.edit(|d| {
        let rect = a.rect.unwrap_or_else(|| default_rect(d));
        add_axes_with(d, &pal, &c, &a, rect, show, &mut w)
    })?;
    Ok(done(format!("{} axes `{id}`", if show { "visible" } else { "invisible" }), vec![id], w))
}

fn layout_number_line(s: &mut Session, a: NumberLineArgs) -> Result<Outcome> {
    check_range("range", &a.range)?;
    if let Some(z) = a.tick_label_size {
        if !(z.is_finite() && (6.0..=200.0).contains(&z)) {
            return Err(ToolError(format!("tick_label_size {z} must be between 6 and 200")));
        }
    }
    let (c, pal, mut w) = (a.common(), s.palette().clone(), vec![]);
    let id = s.edit(|d| {
        let (vw, vh) = (d.scene.pointer("/viewport/w").and_then(Value::as_f64).unwrap_or(1280.0), d.scene.pointer("/viewport/h").and_then(Value::as_f64).unwrap_or(720.0));
        let len = a.length.unwrap_or(vw * 0.7);
        if !(len > 10.0 && len.is_finite()) {
            return Err(ToolError(format!("length {len} must be > 10")));
        }
        let at = a.at.unwrap_or([vw / 2.0, vh / 2.0]);
        let mut c = c.clone();
        if c.label.is_none() {
            c.label = Some("Number line".into());
        }
        let mut f = json!({"type": "axes", "x_range": a.range, "y_range": [-1.0, 1.0, 10.0], "rect": [at[0] - len / 2.0, at[1] - 1.0, len, 2.0], "show": true});
        if let Some(z) = a.tick_label_size {
            f["tick_label_size"] = json!(z);
        }
        add_object(d, &pal, &c, "ax", f, &mut w, false)
    })?;
    Ok(done(format!("number line `{id}` (place points with space \"{id}\", y = 0)"), vec![id], w))
}

fn layout_grid(s: &mut Session, a: GridArgs) -> Result<Outcome> {
    let step = a.step.unwrap_or(1.0);
    if !(step > 0.0 && step.is_finite()) {
        return Err(ToolError(format!("step must be > 0, got {step}")));
    }
    let (c, pal, mut w) = (a.common(), s.palette().clone(), vec![]);
    let (axes_id, grid_id) = s.edit(|d| {
        let gid = want_id(d, &c, "grid")?;
        let (on, xr, yr, made) = match &a.on {
            Some(on) => {
                let o = find_object(&d.scene, on).ok_or_else(|| ToolError(format!("unknown axes `{on}`")))?;
                if kind_of(o) != "axes" {
                    return Err(ToolError(format!("`{on}` is a {}, not axes", kind_of(o))));
                }
                let fr = frame_for(d, Some(on))?;
                (on.clone(), [fr.xr[0], fr.xr[1]], [fr.yr[0], fr.yr[1]], None)
            }
            None => {
                let (Some(xr), Some(yr)) = (a.x_range, a.y_range) else {
                    return Err(ToolError("give `on` (an existing axes) or x_range and y_range (and rect) for a new frame".into()));
                };
                check_range("x_range", &xr)?;
                check_range("y_range", &yr)?;
                let rect = a.rect.unwrap_or_else(|| default_rect(d));
                check_rect(&rect)?;
                let ac = Common { id: None, label: Some("Grid axes".into()), ..Default::default() };
                let id = add_axes(d, &pal, &ac, xr, yr, rect, a.show_axes.unwrap_or(true), &mut w, true)?;
                if c.reveal == Some(true) {
                    push_reveal(d, &id);
                }
                (id.clone(), [xr[0], xr[1]], [yr[0], yr[1]], Some(id))
            }
        };
        let reg = a.region.unwrap_or([xr[0], yr[0], xr[1], yr[1]]);
        if !(reg[0] < reg[2] && reg[1] < reg[3]) {
            return Err(ToolError(format!("region must be [x0, y0, x1, y1] with x0 < x1 and y0 < y1, got {:?}", reg)));
        }
        let (nx, ny) = (((reg[2] - reg[0]) / step + 1e-9).floor() as usize + 1, ((reg[3] - reg[1]) / step + 1e-9).floor() as usize + 1);
        if nx + ny > 240 {
            return Err(ToolError(format!("that grid would have {} lines; use a larger step or a smaller region (max 240)", nx + ny)));
        }
        // default look: faint muted lines
        let mut pc = part_common(&c, false);
        let st = pc.style.get_or_insert_with(StyleArgs::default);
        st.color.get_or_insert(Color("muted".into()));
        st.width.get_or_insert(1.5);
        st.opacity.get_or_insert(0.35);
        let mut kids = vec![];
        let line = |d: &mut Doc, p: [f64; 2], q: [f64; 2], kids: &mut Vec<String>, w: &mut Vec<String>| -> Result<()> {
            kids.push(mk_segment(d, &pal, &pc, &on, &[n(p[0]), n(p[1])], &[n(q[0]), n(q[1])], ArrowArg::None, w, true)?);
            Ok(())
        };
        for i in 0..nx {
            let x = reg[0] + i as f64 * step;
            line(d, [x, reg[1]], [x, reg[3]], &mut kids, &mut w)?;
        }
        for j in 0..ny {
            let y = reg[1] + j as f64 * step;
            line(d, [reg[0], y], [reg[2], y], &mut kids, &mut w)?;
        }
        let gid = finish_group(d, &c, "grid", kids, &mut w, gid)?;
        Ok((made, gid))
    })?;
    let mut created = vec![];
    created.extend(axes_id.clone());
    created.push(grid_id.clone());
    Ok(done(format!("grid `{grid_id}`{}", axes_id.map(|a| format!(" on new axes `{a}`")).unwrap_or_default()), created, w))
}
