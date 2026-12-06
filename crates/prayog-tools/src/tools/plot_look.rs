//! The 2.5D look of plots (rollout batch M1): graph_*, graph_plus_*, slope field / contour / implicit, vector_field and
//! phase_portrait. One restrained look for every plot, applied after the tool has made its objects (see `registry::call`):
//!
//! - a raised panel (`<axes>_plate`) under the axes, made once per axes, in the plot's own coordinates and *below* the axes
//!   in the draw order, so ticks, tick labels and axis titles stay on top and keep their exact places;
//! - curves, traces, tangents and trajectories get a soft drop shadow (light from the upper left, shadow down and right, the same
//!   direction as the panel's depth), points become lit beads, filled areas get a light-to-dark gradient.
//!
//! The coordinate maths is never touched: the panel is the axes rectangle itself and the shadows are only `style`.
//! `style: "flat"` on the tool call opts out (no panel, no shadows). Any other `style` the caller gives is kept as it is.
use super::look25;
use crate::scene::{arr, find_object, kind_of, obj_id};
use crate::session::Doc;
use serde_json::{json, Value};

/// The tools that get the plot look (called at the top level; see `registry::call`).
pub const TOOLS: [&str; 68] = [
    "graph_function", "graph_parametric", "graph_derivative", "graph_point_on", "graph_tangent", "graph_trace", "graph_polar", "graph_secant", "graph_vline",
    "graph_hline", "graph_asymptote", "graph_area", "graph_riemann", "graph_slope_triangle", "graph_tangent_triangle", "graph_intersections",
    "graph_slope_field", "graph_contour", "graph_implicit", "vector_field", "phase_portrait",
    // M2: tools that draw on axes, charts in their pixel frame, the Venn diagram
    "conic", "inequality_region", "argand", "chart", "scatter_fit", "distribution", "venn",
    // M3: on axes (sequence, grid_transform) and on the canvas (counting, traces, mappings, tiles: a panel behind the drawing)
    "sequence", "grid_transform", "number_theory", "combinatorics", "algo_trace", "function_map", "algebra_tiles",
    // M4: geometry constructions on axes
    "geo_midpoint", "geo_perpendicular", "geo_parallel", "geo_perp_bisector", "geo_angle_bisector", "geo_foot", "geo_circumcircle", "geo_incircle",
    "geo_squares_on_sides", "geo_reflect", "geo_rotate", "geo_translate", "geo_dilate", "geo_measure",
    // M4: diagrams on the canvas, maths marks on axes
    "diagram_tree", "number_line_jump", "layout_columns_addition", "math_roots", "math_extrema",
    "grid_of_squares", "balance_scale", "function_box",
    // M4: maths recipes (their parts are nested calls, which get no look of their own)
    "recipe_derivative_slope", "recipe_pythagoras", "recipe_unit_circle", "recipe_riemann_convergence", "recipe_function_transform", "recipe_vector_addition", "recipe_number_line_arithmetic", "recipe_fraction_compare", "recipe_angle_sum_triangle", "recipe_limit_approach", "recipe_area_of_circle",
];

/// Canvas tools (no axes) whose lines and dots also get the soft shadows and lit beads.
const CANVAS_STYLED: [&str; 17] = ["recipe_derivative_slope", "recipe_pythagoras", "recipe_unit_circle", "recipe_riemann_convergence", "recipe_function_transform", "recipe_vector_addition", "recipe_number_line_arithmetic", "recipe_fraction_compare", "recipe_angle_sum_triangle", "recipe_limit_approach", "recipe_area_of_circle", "diagram_tree", "number_line_jump", "grid_of_squares", "balance_scale", "function_box", "layout_columns_addition"];

/// Does a call to `tool` with `args` want the 2.5D plot look? True for the plot tools unless `style` is `"flat"`
/// (or an object with `preset: "flat"`).
pub fn wanted(tool: &str, args: &Value) -> bool {
    TOOLS.contains(&tool)
        && match args.get("style") {
            Some(Value::String(p)) => p != "flat",
            Some(Value::Object(m)) => m.get("preset").and_then(Value::as_str) != Some("flat"),
            _ => true,
        }
}

/// Soft drop shadow of a curve: down and to the right (key light at the upper left), the colour of a dark panel.
fn curve_style() -> Value {
    json!({"shadow": {"dx": 2, "dy": 3, "blur": 5, "color": "#000000", "opacity": 0.55}})
}

fn dot_style() -> Value {
    json!({"gradient": {"kind": "radial", "stops": ["lighter:0.7", "darker:0.05"]}, "shadow": {"dx": 1, "dy": 3, "blur": 5, "color": "#000000", "opacity": 0.55}})
}

fn fill_style() -> Value {
    json!({"gradient": {"kind": "linear", "angle": 90, "stops": ["lighter:0.18", "darker:0.12"]}})
}

fn arrow_style() -> Value {
    json!({"shadow": {"dx": 1, "dy": 2, "blur": 3, "color": "#000000", "opacity": 0.4}})
}

/// Ids in `ids` plus the children (recursively) of any group among them.
fn expand(d: &Doc, ids: &[String]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut stack: Vec<String> = ids.iter().rev().cloned().collect();
    while let Some(id) = stack.pop() {
        if out.contains(&id) {
            continue;
        }
        if let Some(o) = find_object(&d.scene, &id) {
            if kind_of(o) == "group" {
                stack.extend(arr(o, "children").iter().filter_map(Value::as_str).map(String::from).rev());
            }
        }
        out.push(id);
    }
    out
}

fn axes_of_obj(d: &Doc, o: &Value) -> Option<String> {
    ["on", "space"].iter().filter_map(|k| o.get(*k).and_then(Value::as_str)).find(|a| find_object(&d.scene, a).is_some_and(|x| kind_of(x) == "axes")).map(String::from)
}

fn luma(hex: &str) -> f64 {
    let h = hex.trim_start_matches('#');
    let p = |i: usize| u8::from_str_radix(h.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0) as f64 / 255.0;
    0.299 * p(0) + 0.587 * p(2) + 0.114 * p(4)
}

fn rng(o: &Value, k: &str) -> Option<[f64; 2]> {
    let a = o.get(k)?.as_array()?;
    Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?])
}

/// The panel under `axes` (id `<axes>_plate`), once. Skipped for hidden or tiny axes and for physics worlds (they have their own look).
fn ensure_plate(d: &mut Doc, axes: &str) {
    let pid = format!("{axes}_plate");
    let Some(ax) = find_object(&d.scene, axes).cloned() else { return };
    // the hidden pixel frame of a chart (`<id>_frame`, one unit = one pixel) is the plot area: it gets the panel too, except pies
    let chart_frame = axes.ends_with("_frame") && !arr(&d.scene, "objects").iter().any(|o| obj_id(o).starts_with(&format!("{}_wedge", axes.trim_end_matches("_frame"))));
    if find_object(&d.scene, &pid).is_some() || (ax.get("show").and_then(Value::as_bool) == Some(false) && !chart_frame) || ax.get("phys_style").is_some() {
        return;
    }
    let (Some(xr), Some(yr)) = (rng(&ax, "x_range"), rng(&ax, "y_range")) else { return };
    let r: Vec<f64> = arr(&ax, "rect").iter().filter_map(Value::as_f64).collect();
    if r.len() != 4 || r[2] < 60.0 || r[3] < 60.0 || xr[1] <= xr[0] || yr[1] <= yr[0] {
        return;
    }
    let bg = d.scene.get("background").and_then(Value::as_str).unwrap_or("#0f1115").to_string();
    let base = if luma(&bg) < 0.5 { "#1b2744".to_string() } else { look25::shade(&bg, -0.07) };
    let dark = luma(&bg) < 0.5;
    let ang = (look25::OBL_DY / look25::OBL_DX).atan().to_degrees();
    let style = json!({"gradient": {"kind": "linear", "angle": 90, "stops": [look25::shade(&base, if dark { 0.14 } else { 0.5 }), look25::shade(&base, if dark { -0.1 } else { -0.03 })]},
        "corner_radius": 8, "extrude": {"depth": 7, "angle": ang, "side_shade": 0.45},
        "border": {"color": look25::shade(&base, if dark { 0.35 } else { -0.25 }), "width": 1.0},
        "shadow": {"dx": 4, "dy": 9, "blur": 16, "color": "#000000", "opacity": if dark { 0.5 } else { 0.25 }}});
    let mut plate = look25::poly(&pid, "plot panel", axes, &[(xr[0], yr[0]), (xr[1], yr[0]), (xr[1], yr[1]), (xr[0], yr[1])], &base, 1.0, style);
    plate["plate_of"] = json!(axes);
    // under the axes: ticks and labels stay on top of it
    // (recipes may draw their curves before the axes: the panel goes below the first object that uses the axes, not just the axes)
    // (a group draws at its own place in the list, so its top-level group counts too)
    let top = |id: &str| -> String {
        let mut cur = id.to_string();
        while let Some(g) = arr(&d.scene, "objects").iter().find(|o| kind_of(o) == "group" && arr(o, "children").iter().any(|c| c.as_str() == Some(cur.as_str()))) {
            cur = obj_id(g).to_string();
        }
        cur
    };
    let on_axes: Vec<String> = arr(&d.scene, "objects").iter().filter(|o| obj_id(o) == axes || axes_of_obj(d, o).as_deref() == Some(axes)).map(|o| top(obj_id(o))).collect();
    let objs = d.objects_mut();
    let at = objs.iter().position(|o| on_axes.iter().any(|i| i == obj_id(o))).unwrap_or(0);
    objs.insert(at, plate);
    // it appears with the axes: `sync_plates` keeps its reveal actions equal to the axes' (after every tool call)
    let gid = arr(&d.scene, "objects").iter().find(|o| kind_of(o) == "group" && arr(o, "children").iter().any(|c| c.as_str() == Some(axes))).map(|o| obj_id(o).to_string());
    if let Some(g) = gid {
        if let Some(ch) = d.objects_mut().iter_mut().find(|o| obj_id(o) == g).and_then(|o| o.get_mut("children")).and_then(Value::as_array_mut) {
            let at = ch.iter().position(|c| c.as_str() == Some(axes)).unwrap_or(0);
            ch.insert(at, json!(pid));
        }
    } else if chart_frame {
        // the chart's marks are the children of group `<id>` (the frame is not): the panel goes first among them, so it appears with the chart
        let g = axes.trim_end_matches("_frame");
        if let Some(ch) = d.objects_mut().iter_mut().find(|o| obj_id(o) == g && kind_of(o) == "group").and_then(|o| o.get_mut("children")).and_then(Value::as_array_mut) {
            ch.insert(0, json!(pid));
        }
    }
}

/// Give the objects a plot tool just made the plot look: the panel under their axes, shadows and gradients on the objects that
/// have no style yet (helpers, dashed guides and thin lines are left alone).
pub fn decorate(d: &mut Doc, created: &[String]) {
    decorate_with(d, created, false)
}

fn decorate_with(d: &mut Doc, created: &[String], canvas_styled: bool) {
    let ids = expand(d, created);
    // every axes the tool drew on (recipes use two), in the order they are first used
    let mut all_axes: Vec<String> = vec![];
    for id in &ids {
        if let Some(a) = find_object(&d.scene, id).and_then(|o| axes_of_obj(d, o)) {
            if !all_axes.contains(&a) {
                all_axes.push(a);
            }
        }
    }
    let axes: Option<String> = all_axes.iter().find(|a| *a != "canvas").or(all_axes.first()).cloned();
    if axes.is_none() && !canvas_styled {
        return;
    }
    if axes.as_ref().is_some_and(|a| find_object(&d.scene, a).is_some_and(|a| a.get("phys_style").is_some())) {
        return;
    }
    // the canvas is no plot: diagrams drawn straight on it (Venn) get their own panel from `decorate_for`
    for a in all_axes.iter().filter(|a| *a != "canvas") {
        ensure_plate(d, a);
    }
    let chart = axes.as_ref().is_some_and(|a| a.ends_with("_frame"));
    for o in d.objects_mut().iter_mut() {
        if !ids.iter().any(|i| i == obj_id(o)) || o.get("helper").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        if o.get("style").is_some() {
            // chart marks come with the soft preset: add the light-to-dark gradient and lit beads on top of it, keep what the caller chose
            let soft = o["style"].get("preset").and_then(Value::as_str) == Some("soft");
            let extra = match kind_of(o) {
                "polygon" if chart && soft => Some(fill_style()),
                "point" if chart && soft => Some(dot_style()),
                _ => None,
            };
            if let (Some(Value::Object(e)), Some(st)) = (extra, o.get_mut("style").and_then(Value::as_object_mut)) {
                for (k, v) in e {
                    st.entry(k).or_insert(v);
                }
            }
            continue;
        }
        let wd = o.get("width").and_then(Value::as_f64).unwrap_or(3.0);
        // dashed guides and faint or hairline grids (grid_transform's) stay as they are
        let faint = wd < 2.0 || num(o.get("opacity")).is_some_and(|v| v < 0.6);
        let dashed = o.get("dash").is_some() || faint;
        let st = match kind_of(o) {
            // the transformed grid lines of grid_transform are thin (width 2): a light line, no shadow
            "parametric" if !dashed && wd <= 2.0 => None,
            "graph" | "derivative_graph" | "parametric" | "trace" | "tangent" if !dashed => Some(curve_style()),
            "point" => Some(dot_style()),
            "polygon" if o.get("fill").is_some() && o.get("fill_opacity").and_then(Value::as_f64).unwrap_or(1.0) > 0.0 => Some(fill_style()),
            // an unfilled outline (a reflected or rotated polygon) casts the same soft shadow as a curve
            "polygon" if !dashed && wd >= 3.0 => Some(curve_style()),
            "segment" | "polyline" if !dashed && wd >= 3.0 => Some(curve_style()),
            "segment" | "polyline" if !dashed && wd >= 2.0 && o.get("arrow").is_some() => Some(arrow_style()),
            "field" => Some(if o.get("mode").and_then(Value::as_str) == Some("slope") { arrow_style() } else { curve_style() }),
            _ => None,
        };
        if let Some(st) = st {
            o["style"] = st;
        }
    }
}

/// The look of a tool call: `decorate` for the objects it made, plus the panel of diagrams that sit on the canvas rather than on axes.
pub fn decorate_for(d: &mut Doc, tool: &str, args: &Value, created: &[String]) {
    decorate_with(d, created, CANVAS_STYLED.contains(&tool));
    if tool == "venn" {
        venn_plate(d, args, created);
    } else if CANVAS_TOOLS.contains(&tool) {
        canvas_plate(d, tool, args, created);
    }
}

/// Tools whose drawing sits on the canvas (no axes): their panel is the tool's `rect` joined with what they drew.
const CANVAS_TOOLS: [&str; 8] = ["grid_of_squares", "number_theory", "combinatorics", "algo_trace", "function_map", "algebra_tiles", "diagram_tree", "layout_columns_addition"];

fn num(v: Option<&Value>) -> Option<f64> {
    match v? {
        Value::Number(n) => n.as_f64(),
        Value::String(t) => t.trim().parse().ok(),
        _ => None,
    }
}

/// Screen-pixel extent [x0, y0, x1, y1] of the objects with plain numbers on the canvas (text by an estimate of its width). Objects
/// that move (a `transform`) or are given by expressions are left out: the tool's `rect` covers where they go.
fn extent(d: &Doc, ids: &[String], moved: bool) -> Option<[f64; 4]> {
    let mut e: Option<[f64; 4]> = None;
    let mut add = |x: f64, y: f64, pad: f64| {
        let b = e.get_or_insert([x, y, x, y]);
        b[0] = b[0].min(x - pad);
        b[1] = b[1].min(y - pad);
        b[2] = b[2].max(x + pad);
        b[3] = b[3].max(y + pad);
    };
    for id in ids {
        let Some(o) = find_object(&d.scene, id) else { continue };
        if o.get("transform").is_some() && !moved {
            continue;
        }
        match kind_of(o) {
            "text" => {
                let (Some(p), Some(sz)) = (o.get("pos").and_then(Value::as_array), o.get("size").and_then(Value::as_f64)) else { continue };
                let (Some(x), Some(y)) = (num(p.first()), num(p.get(1))) else { continue };
                let w = 0.6 * sz * o.get("text").and_then(Value::as_str).map_or(1, |t| t.chars().count()) as f64;
                let (l, r) = match o.get("align").and_then(Value::as_str) {
                    Some("left") => (x, x + w),
                    Some("right") => (x - w, x),
                    _ => (x - w / 2.0, x + w / 2.0),
                };
                add(l, y - sz / 2.0, 0.0);
                add(r, y + sz / 2.0, 0.0);
            }
            "point" => {
                if let (Some(x), Some(y)) = (num(o.get("x")), num(o.get("y"))) {
                    add(x, -y, o.get("radius").and_then(Value::as_f64).unwrap_or(6.0));
                }
            }
            "segment" => {
                for k in ["from", "to"] {
                    if let Some(p) = o.get(k).and_then(Value::as_array) {
                        if let (Some(x), Some(y)) = (num(p.first()), num(p.get(1))) {
                            add(x, -y, 0.0);
                        }
                    }
                }
            }
            "polygon" | "polyline" => {
                for p in arr(o, "points").iter().filter_map(Value::as_array) {
                    if let (Some(x), Some(y)) = (num(p.first()), num(p.get(1))) {
                        add(x, -y, 0.0);
                    }
                }
            }
            _ => {}
        }
    }
    e
}

/// A raised panel behind a canvas drawing: the tool's `rect` (or its default) joined with the extent of what it drew, a margin around
/// it, kept inside the viewport; first in the tool's group so it appears with the drawing.
fn canvas_plate(d: &mut Doc, tool: &str, args: &Value, created: &[String]) {
    // the outermost group the tool made (a grid's rows are groups too)
    let nested = |i: &String| arr(&d.scene, "objects").iter().any(|o| kind_of(o) == "group" && arr(o, "children").iter().any(|c| c.as_str() == Some(i)));
    let Some(group) = created.iter().find(|i| find_object(&d.scene, i).is_some_and(|o| kind_of(o) == "group") && !nested(i)).cloned() else { return };
    let pid = format!("{group}_plate");
    if find_object(&d.scene, &pid).is_some() || find_object(&d.scene, "canvas").is_none() {
        return;
    }
    let ids = expand(d, created);
    // drawings on real axes (function_map's inverse) get the axes panel instead
    if ids.iter().any(|i| find_object(&d.scene, i).and_then(|o| axes_of_obj(d, o)).is_some_and(|a| a != "canvas")) {
        return;
    }
    let dflt = if tool == "function_map" { vec![90.0, 150.0, 1100.0, 400.0] } else { vec![40.0, 130.0, 1200.0, 540.0] };
    let r: Vec<f64> = args.get("rect").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_f64).collect()).filter(|v: &Vec<f64>| v.len() == 4).unwrap_or(dflt);
    let mut b = [r[0], r[1], r[0] + r[2], r[1] + r[3]];
    // algebra tiles start in a loose tray and slide into the box: the panel must hold where they start too
    match extent(d, &ids, tool == "algebra_tiles") {
        // everything is where it is drawn: hug it
        Some(e) if matches!(tool, "number_theory" | "combinatorics" | "function_map" | "diagram_tree" | "layout_columns_addition" | "grid_of_squares" | "algebra_tiles") => b = e,
        // parts move (boxes swap): the whole `rect`, and anything beyond it
        Some(e) => b = [b[0].min(e[0]), b[1].min(e[1]), b[2].max(e[2]), b[3].max(e[3])],
        None if matches!(tool, "diagram_tree" | "layout_columns_addition" | "grid_of_squares") => return,
        None => {}
    }
    let vp = d.scene.get("viewport");
    let (vw, vh) = (vp.and_then(|v| v.get("w")).and_then(Value::as_f64).unwrap_or(1280.0), vp.and_then(|v| v.get("h")).and_then(Value::as_f64).unwrap_or(720.0));
    let m = 30.0;
    let (x0, y0, x1, y1) = ((b[0] - m).max(8.0), (b[1] - m).max(8.0), (b[2] + m).min(vw - 8.0), (b[3] + m).min(vh - 8.0));
    if x1 - x0 < 100.0 || y1 - y0 < 60.0 {
        return;
    }
    let plate = panel(d, &pid, "diagram panel", &[(x0, -y1), (x1, -y1), (x1, -y0), (x0, -y0)]);
    let objs = d.objects_mut();
    let at = objs.iter().position(|o| obj_id(o) == group).unwrap_or(0);
    objs.insert(at, plate);
    if let Some(ch) = d.objects_mut().iter_mut().find(|o| obj_id(o) == group).and_then(|o| o.get_mut("children")).and_then(Value::as_array_mut) {
        ch.insert(0, json!(pid));
    }
}

/// The raised panel object on the canvas (same look as the plate under axes).
fn panel(d: &Doc, pid: &str, label: &str, pts: &[(f64, f64)]) -> Value {
    let bg = d.scene.get("background").and_then(Value::as_str).unwrap_or("#0f1115");
    let dark = luma(bg) < 0.5;
    let base = if dark { "#1b2744".to_string() } else { look25::shade(bg, -0.07) };
    let ang = (look25::OBL_DY / look25::OBL_DX).atan().to_degrees();
    let style = json!({"gradient": {"kind": "linear", "angle": 90, "stops": [look25::shade(&base, if dark { 0.14 } else { 0.5 }), look25::shade(&base, if dark { -0.1 } else { -0.03 })]},
        "corner_radius": 8, "extrude": {"depth": 7, "angle": ang, "side_shade": 0.45},
        "border": {"color": look25::shade(&base, if dark { 0.35 } else { -0.25 }), "width": 1.0},
        "shadow": {"dx": 4, "dy": 9, "blur": 16, "color": "#000000", "opacity": if dark { 0.5 } else { 0.25 }}});
    look25::poly(pid, label, "canvas", pts, &base, 1.0, style)
}

/// A raised panel under a Venn diagram: the diagram's `rect` (default [240, 100, 800, 540]) in canvas pixels, first in the diagram's group.
fn venn_plate(d: &mut Doc, args: &Value, created: &[String]) {
    // the outermost group the tool made (a grid's rows are groups too)
    let nested = |i: &String| arr(&d.scene, "objects").iter().any(|o| kind_of(o) == "group" && arr(o, "children").iter().any(|c| c.as_str() == Some(i)));
    let Some(group) = created.iter().find(|i| find_object(&d.scene, i).is_some_and(|o| kind_of(o) == "group") && !nested(i)).cloned() else { return };
    let pid = format!("{group}_plate");
    if find_object(&d.scene, &pid).is_some() || find_object(&d.scene, "canvas").is_none() {
        return;
    }
    let r: Vec<f64> = args.get("rect").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_f64).collect()).filter(|v: &Vec<f64>| v.len() == 4).unwrap_or(vec![240.0, 100.0, 800.0, 540.0]);
    let bg = d.scene.get("background").and_then(Value::as_str).unwrap_or("#0f1115").to_string();
    let dark = luma(&bg) < 0.5;
    let base = if dark { "#1b2744".to_string() } else { look25::shade(&bg, -0.07) };
    let ang = (look25::OBL_DY / look25::OBL_DX).atan().to_degrees();
    let style = json!({"gradient": {"kind": "linear", "angle": 90, "stops": [look25::shade(&base, if dark { 0.14 } else { 0.5 }), look25::shade(&base, if dark { -0.1 } else { -0.03 })]},
        "corner_radius": 8, "extrude": {"depth": 7, "angle": ang, "side_shade": 0.45},
        "border": {"color": look25::shade(&base, if dark { 0.35 } else { -0.25 }), "width": 1.0},
        "shadow": {"dx": 4, "dy": 9, "blur": 16, "color": "#000000", "opacity": if dark { 0.5 } else { 0.25 }}});
    // canvas pixels: x right, y up from the top-left corner means y = -screen y
    // with a title and no universe box, the title sits on the rectangle's top edge: the panel reaches 24 px higher then
    let up = if args.get("title").is_some_and(|t| !t.is_null()) && args.get("universe").is_none_or(Value::is_null) { 24.0 } else { 0.0 };
    let (x0, y0, x1, y1) = (r[0], -(r[1] + r[3]), r[0] + r[2], -(r[1] - up));
    let plate = look25::poly(&pid, "diagram panel", "canvas", &[(x0, y0), (x1, y0), (x1, y1), (x0, y1)], &base, 1.0, style);
    let objs = d.objects_mut();
    let at = objs.iter().position(|o| obj_id(o) == group).unwrap_or(0);
    objs.insert(at, plate);
    if let Some(ch) = d.objects_mut().iter_mut().find(|o| obj_id(o) == group).and_then(|o| o.get_mut("children")).and_then(Value::as_array_mut) {
        ch.insert(0, json!(pid));
    }
}

fn is_shown_action(a: &Value) -> bool {
    matches!(crate::scene::action_kind(a), "create" | "fade_in" | "fade_out")
}

/// The reveal actions the panels should have: a copy of each reveal action of their axes, retargeted. Empty-handed when nothing differs.
fn wanted_plate_actions(d: &Doc) -> Option<(Vec<String>, Vec<Value>)> {
    let plates: Vec<(String, String)> = arr(&d.scene, "objects").iter().filter_map(|o| Some((obj_id(o).to_string(), o.get("plate_of")?.as_str()?.to_string()))).collect();
    if plates.is_empty() {
        return None;
    }
    let tl = arr(&d.scene, "timeline");
    let strip = |a: &Value| {
        let mut b = a.clone();
        if let Some(m) = b.as_object_mut() {
            m.remove("id");
            m.remove("target");
            m.remove("tags");
        }
        b
    };
    let mut want = vec![];
    let mut changed = false;
    for (pid, axes) in &plates {
        let have: Vec<Value> = tl.iter().filter(|a| crate::scene::action_target(a) == Some(pid) && is_shown_action(a)).map(strip).collect();
        let should: Vec<Value> = tl.iter().filter(|a| crate::scene::action_target(a) == Some(axes) && is_shown_action(a)).cloned().collect();
        if have != should.iter().map(strip).collect::<Vec<_>>() || find_object(&d.scene, axes).is_none() {
            changed = true;
        }
        for a in should {
            want.push((pid.clone(), a));
        }
    }
    if !changed {
        return None;
    }
    let ids = plates.iter().map(|p| p.0.clone()).collect();
    Some((ids, want.into_iter().map(|(pid, mut a)| {
        a["target"] = json!(pid);
        a
    }).collect()))
}

/// Is a plate out of step with its axes' reveals (or orphaned)?
pub fn plates_need_sync(d: &Doc) -> bool {
    wanted_plate_actions(d).is_some()
}

/// Make every panel appear and disappear exactly with its axes; panels of deleted axes go away. Run after each tool call.
pub fn sync_plates(d: &mut Doc) {
    let Some((ids, acts)) = wanted_plate_actions(d) else { return };
    d.timeline_mut().retain(|a| !(is_shown_action(a) && crate::scene::action_target(a).is_some_and(|t| ids.iter().any(|i| i == t))));
    for mut a in acts {
        let base = format!("{}_{}", crate::scene::action_kind(&a), a["target"].as_str().unwrap_or("plate"));
        a["id"] = json!(crate::scene::fresh_action_id(&d.scene, &base));
        if let Some(m) = a.as_object_mut() {
            m.remove("tags");
        }
        d.timeline_mut().push(a);
    }
    // orphans: the axes are gone
    let gone: Vec<String> = arr(&d.scene, "objects").iter().filter(|o| o.get("plate_of").and_then(Value::as_str).is_some_and(|a| find_object(&d.scene, a).is_none())).map(|o| obj_id(o).to_string()).collect();
    if !gone.is_empty() {
        d.objects_mut().retain(|o| !gone.iter().any(|g| g == obj_id(o)));
        d.timeline_mut().retain(|a| !crate::scene::action_target(a).is_some_and(|t| gone.iter().any(|g| g == t)));
    }
}
