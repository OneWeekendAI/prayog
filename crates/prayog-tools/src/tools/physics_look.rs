//! Shared 2.5D look of the physics tools. `style: "2.5d"` (default) adds depth: an earth slab with a lit top plane under the
//! ground line, shaded and shadowed bodies, a ground contact shadow, a glowing trail and ringed markers. `style: "flat"`
//! draws none of it (no `style` data, no extra objects). `phys_world` stores its choice on the world (`phys_style`);
//! the other tools inherit it and a per-tool `style` overrides it.
use super::look25;
use super::physics::*;
use crate::outcome::{Result, ToolError};
use crate::session::Doc;
use serde_json::{json, Value};

/// Earthy palette of the shm/circuit pilot looks (the shared floor and solids use `look25`'s palette).
pub const P_TOP_LIT: &str = "#b08d6a";
pub const P_TOP_FAR: &str = "#8a6a4f";
pub const P_FRONT_TOP: &str = "#6b4e3a";
pub const P_FRONT_BOT: &str = "#2f2119";
pub const P_EDGE: &str = "#d9b98f";
pub const P_SHADOW: &str = "#000000";

/// Parse a `style` argument. `None` means "inherit".
pub fn parse_style(arg: &Option<String>) -> Result<Option<bool>> {
    match arg.as_deref().map(|s| s.to_lowercase()) {
        None => Ok(None),
        Some(s) if matches!(s.as_str(), "2.5d" | "25d" | "2_5d") => Ok(Some(true)),
        Some(s) if s == "flat" => Ok(Some(false)),
        Some(s) => Err(ToolError(format!("unknown style `{s}` (`2.5d` (default) or `flat`)"))),
    }
}

/// Is the 2.5D look on for a tool: its own `style`, else the world's, else on.
pub fn is_25d(w: &World, arg: &Option<String>) -> Result<bool> {
    Ok(parse_style(arg)?.unwrap_or(w.style25))
}

/// Linear gradient style for a filled polygon (top to bottom), with optional soft shadow and top highlight.
pub fn slab_style(top: &str, bottom: &str, shadow: Option<(f64, f64, f64)>, highlight: Option<&str>) -> Value {
    let mut st = json!({"gradient": {"kind": "linear", "angle": 90, "stops": [top, bottom]}});
    if let Some((dy, blur, op)) = shadow {
        st["shadow"] = json!({"dx": 0, "dy": dy, "blur": blur, "color": P_SHADOW, "opacity": op});
    }
    if let Some(c) = highlight {
        st["highlight"] = json!({"color": c, "opacity": 0.55, "width": 2});
    }
    st
}

/// A glowing, shaded ball look for the group of a body: radial gradient, top highlight, soft shadow.
pub fn ball_style() -> Value {
    json!({"preset": "raised", "gradient": {"kind": "radial", "stops": ["lighter:0.7", "darker:0.35"]},
        "highlight": {"opacity": 0.7, "width": 3}, "shadow": {"dx": 3, "dy": 6, "blur": 10, "color": P_SHADOW, "opacity": 0.55}})
}

/// A raised block/cart look: gradient body, bevelled edge, soft shadow.
pub fn box_style() -> Value {
    json!({"preset": "raised", "gradient": {"kind": "linear", "angle": 90, "stops": ["lighter:0.35", "darker:0.3"]},
        "corner_radius": 4, "highlight": {"opacity": 0.6, "width": 2}, "shadow": {"dx": 2, "dy": 6, "blur": 9, "color": P_SHADOW, "opacity": 0.5}})
}

/// Replace the `style` of the object `id`.
pub fn set_style(d: &mut Doc, id: &str, st: Value) {
    if let Some(o) = d.objects_mut().iter_mut().find(|o| o["id"] == id) {
        o["style"] = st;
    }
}

/// Receding floor under the ground line (see `look25::floor_plane`): a lit perspective trapezoid with a faint grid behind the
/// bodies, a thick slab front below, and a sky panel behind it all. Created before the axes so the axis labels stay readable
/// on top. `y_min`, `y_max` are the world's y range in metres, `room_below`/`room_side` the pixels left under and beside the world's rect. Returns the ids (to reveal with the ground).
#[allow(clippy::too_many_arguments)]
pub fn put_ground_slab(d: &mut Doc, wid: &str, x: [f64; 2], sx: f64, sy: f64, y_min: f64, y_max: f64, room_below: f64, room_side: f64, room_above: f64) -> Result<(Vec<String>, look25::Floor)> {
    let (top, front, sky) = (format!("{wid}_ground_top"), format!("{wid}_ground_front"), format!("{wid}_sky"));
    for i in [&top, &front, &sky] {
        fresh_check(d, i)?;
    }
    let px = look25::Px { sx, sy };
    let mut fl = look25::Floor::default();
    if y_min < 0.0 {
        // the world already shows ground below y = 0: the floor only reaches as far as that
        fl.near_px = (-y_min * sy).clamp(14.0, fl.near_px);
    }
    // never past the canvas: shrink the floor to the room the world's rect leaves
    let total = fl.near_px + fl.thick_px;
    if total > room_below - 10.0 {
        let room = (room_below - 10.0).max(0.0);
        fl.thick_px = (room * 0.28).min(fl.thick_px);
        fl.near_px = (room - fl.thick_px).min(fl.near_px);
    }
    fl.ext_px = fl.ext_px.min(room_side.max(0.0));
    let mut objs = vec![look25::backdrop(&sky, wid, fl.far_x(px, x), [px.y(fl.far_px), y_max + px.y(26.0).max(px.y(room_above))])];
    objs.extend(look25::floor_plane(&format!("{wid}_ground"), wid, px, x, fl));
    Ok((look25::put_all(d, objs)?, fl))
}

/// Soft contact shadow on the ground plane under a body at x-expression `xe` and height expression `ye`: an ellipse that follows x and
/// shrinks and fades with height. `half_w` is the body half width in metres, `h_ref` the height (m) at which it is smallest.
pub fn put_contact_shadow(d: &mut Doc, id: &str, w: &World, xe: &str, ye: &str, half_w: f64, h_ref: f64) -> Result<()> {
    fresh_check(d, id)?;
    let n = |v: f64| format!("{}", (v * 1e6).round() / 1e6);
    let k = format!("max(0.3,1-0.7*max(0,{ye})/{})", n(h_ref.max(0.5)));
    let (rx, ry) = (half_w * 1.9, 12.0 / w.sy);
    let cy = 9.0 / w.sy;
    let pts: Vec<[String; 2]> = (0..28)
        .map(|i| {
            let t = std::f64::consts::TAU * i as f64 / 28.0;
            [format!("({xe})+{}*{k}", n(rx * t.cos())), format!("{}+{}*{k}", n(cy), n(ry * t.sin()))]
        })
        .collect();
    put(d, json!({"id": id, "label": "contact shadow", "type": "polygon", "on": w.id, "closed": true, "color": P_SHADOW, "width": 0, "fill": P_SHADOW, "fill_opacity": 0.5,
        "opacity": format!("max(0.2,1-0.6*max(0,{ye})/{})", n(h_ref.max(0.5))),
        "points": pts, "style": {"shadow": {"dx": 0, "dy": 0, "blur": 14, "color": P_SHADOW, "opacity": 0.4}}}));
    Ok(())
}

/// Turn the ball `id` (made with `style: "none"`) into a lit sphere of pixel radius `ball_r`: dark base disc, key-light glow,
/// specular spot, cool rim. The overlays join the ball's group.
pub fn sphere_body(d: &mut Doc, id: &str, wid: &str, w: &World, ball_r: f64, color: &str) -> Result<()> {
    set_style(d, &format!("{id}_shape"), look25::sphere_base_style(color));
    let parts = look25::sphere_overlays(id, wid, look25::Px { sx: w.sx, sy: w.sy }, 0.0, 0.0, ball_r, color);
    let kids: Vec<String> = parts.iter().filter_map(|o| o["id"].as_str().map(str::to_string)).collect();
    for k in &kids {
        fresh_check(d, k)?;
    }
    look25::put_all(d, parts)?;
    look25::attach_to_group(d, id, &kids);
    Ok(())
}

/// A soft glow disc (radial gradient fading to nothing) of pixel radius `r_px` at world position (`x`,`y`) metres.
#[allow(clippy::too_many_arguments)]
pub fn put_halo(d: &mut Doc, id: &str, wid: &str, w: &World, x: f64, y: f64, r_px: f64, color: &str, strength: f64) -> Result<()> {
    fresh_check(d, id)?;
    let st = json!({"gradient": {"kind": "radial", "stops": [look25::rgba(color, strength), look25::rgba(color, strength * 0.35), look25::rgba(color, 0.0)]}});
    let pts = look25::ellipse_pts(x, y, r_px / w.sx, r_px / w.sy, 40);
    look25::put_all(d, vec![look25::poly(id, "glow", wid, &pts, color, 1.0, st)])?;
    Ok(())
}

fn offset_pts_y(o: &mut Value, dy: f64) {
    if let Some(pts) = o["points"].as_array_mut() {
        for p in pts {
            p[1] = json!(format!("{}+{}", (dy * 1e6).round() / 1e6, p[1].as_str().unwrap_or("0")));
        }
    }
}

/// A thick slab wall standing on the floor (its front foot at `base_y` metres) at x = `wall` (metres) with a long soft shadow, revealed at `start`. Ids `{id}_front`,
/// `{id}_top`, `{id}_side`, `{id}_shadow`; the ids are pushed to `created`. `h_px` is the wall height in pixels.
#[allow(clippy::too_many_arguments)]
pub fn put_solid_wall(d: &mut Doc, id: &str, wid: &str, w: &World, wall: f64, base_y: f64, h_px: f64, start: f64, created: &mut Vec<String>) -> Result<()> {
    let px = look25::Px { sx: w.sx, sy: w.sy };
    let (ww, wd) = (34.0, 120.0);
    let sh = format!("{id}_shadow");
    fresh_check(d, &sh)?;
    let mut shadow = look25::contact_shadow(&sh, wid, px, &format!("{}", wall + px.x(30.0)), "0", 62.0, wd * 0.2, 1.0, 0.0);
    offset_pts_y(&mut shadow, base_y + px.y(wd * 0.5 * look25::OBL_DY));
    put(d, shadow);
    reveal(d, &sh, start, 0.5, true);
    created.push(sh);
    for p in look25::put_all(d, look25::solid_box(id, wid, px, wall - px.x(ww / 2.0), base_y, ww, h_px, wd, "#8c7a6b"))? {
        reveal(d, &p, start, 0.5, false);
        created.push(p);
    }
    Ok(())
}

/// Soft shadow thrown right and back under a block of width `bw` (metres) whose centre x is the expression `xb` and whose bottom is at `base_y`.
#[allow(clippy::too_many_arguments)]
pub fn put_block_shadow(d: &mut Doc, sid: &str, wid: &str, w: &World, xb: &str, bw: f64, base_y: f64, start: f64, created: &mut Vec<String>) -> Result<()> {
    let px = look25::Px { sx: w.sx, sy: w.sy };
    let bdepth = 0.55 * bw * w.sx;
    let sh_cx = format!("({xb})+{}", (px.x(look25::OBL_DX * bdepth * 0.5 + 18.0) * 1e6).round() / 1e6);
    let mut shadow = look25::contact_shadow(sid, wid, px, &sh_cx, "0", bw * w.sx * 0.5 + 26.0, bdepth * 0.2 + 12.0, 1.0, 0.0);
    offset_pts_y(&mut shadow, base_y + px.y(look25::OBL_DY * bdepth * 0.5));
    fresh_check(d, sid)?;
    put(d, shadow);
    reveal(d, sid, start, 0.5, true);
    created.push(sid.to_string());
    Ok(())
}

/// Turn the block `id` (made with `style: "none"`, width `bw` m, centre height `ym` m) into a solid extruded box: lit top, front and
/// dark side face. The label rides above the top face.
pub fn solid_block(d: &mut Doc, id: &str, wid: &str, w: &World, bw: f64, ym: f64, color: &str) -> Result<()> {
    let px = look25::Px { sx: w.sx, sy: w.sy };
    let bdepth = 0.55 * bw * w.sx;
    if let Some(o) = d.objects_mut().iter_mut().find(|o| o["id"] == format!("{id}_shape").as_str()) {
        o["fill_opacity"] = json!(0.0);
        o["width"] = json!(0);
    }
    let parts = look25::solid_box(&format!("{id}_box"), wid, px, 0.0, -ym, bw * w.sx, 2.0 * ym * w.sy, bdepth, color);
    let kids: Vec<String> = parts.iter().filter_map(|o| o["id"].as_str().map(str::to_string)).collect();
    look25::put_all(d, parts)?;
    look25::attach_to_group(d, id, &kids);
    if let Some(l) = d.objects_mut().iter_mut().find(|o| o["id"] == format!("{id}_label").as_str()) {
        l["at"][1] = json!(format!("{}", ((ym + look25::OBL_DY * bdepth / w.sy + 24.0 / w.sy) * 1e6).round() / 1e6));
    }
    let mut order = vec![format!("{id}_shape")];
    order.extend(kids);
    order.push(format!("{id}_label"));
    order.push(id.to_string());
    look25::raise(d, &order);
    Ok(())
}

/// A dark raised panel (rounded plate with side thickness and a soft drop shadow) behind a whole world, for the picture tools
/// (waves, Fourier, wave fields) that fill the world's rectangle. Id `{id}`, revealed at `start`; pushed to `created`.
pub fn put_plate(d: &mut Doc, id: &str, wid: &str, w: &World, start: f64, created: &mut Vec<String>) -> Result<()> {
    put_plate_rect(d, id, wid, w, [w.x[0], w.y[0], w.x[1], w.y[1]], start, created)
}

/// Same panel under a picture rectangle `[x0, y0, x1, y1]` (world units) instead of the whole world.
pub fn put_plate_rect(d: &mut Doc, id: &str, wid: &str, w: &World, r: [f64; 4], start: f64, created: &mut Vec<String>) -> Result<()> {
    fresh_check(d, id)?;
    let px = look25::Px { sx: w.sx, sy: w.sy };
    let (wpx, hpx) = ((r[2] - r[0]) * w.sx, (r[3] - r[1]) * w.sy);
    let ids = look25::put_all(d, look25::card(id, wid, px, r[0], r[1], wpx, hpx, 12.0, "#1b2744", false))?;
    // under the axes: the tick labels at the plate's edges stay readable on top
    let objs = d.objects_mut();
    let moved: Vec<Value> = ids.iter().filter_map(|i| objs.iter().position(|o| o["id"] == i.as_str()).map(|p| objs.remove(p))).collect();
    let at = objs.iter().position(|o| o["id"] == wid).unwrap_or(0);
    for (k, o) in moved.into_iter().enumerate() {
        objs.insert(at + k, o);
    }
    for i in ids {
        reveal(d, &i, start, 0.6, false);
        created.push(i);
    }
    Ok(())
}

/// The 2.5D look of a finished picture, applied to the objects `ids` that are still unstyled: bold curves, lines, arrows and outlines
/// (width 4 or more) get a soft glow in their own colour, points become lit beads, filled discs become shaded spheres when
/// their id is in `spheres`.
pub fn auto_look(d: &mut Doc, ids: &[String], spheres: &[&str]) {
    for o in d.objects_mut().iter_mut() {
        let Some(oid) = o["id"].as_str().map(str::to_string) else { continue };
        if !ids.contains(&oid) || o.get("style").is_some() {
            continue;
        }
        let Some(col) = o["color"].as_str().map(str::to_string) else { continue };
        let wd = o["width"].as_f64().unwrap_or(0.0);
        match o["type"].as_str().unwrap_or("") {
            "point" => {
                o["style"] = json!({"gradient": {"kind": "radial", "stops": [look25::shade(&col, 0.6), col, look25::shade(&col, -0.45)]},
                    "shadow": {"dx": 0, "dy": 0, "blur": 14, "color": col, "opacity": 0.8}});
            }
            "graph" | "parametric" | "polyline" | "segment" if wd >= 4.0 => o["style"] = glow_style(&col, 8.0, 0.7),
            "polygon" if spheres.iter().any(|s| oid.ends_with(s)) => {
                o["style"] = json!({"gradient": {"kind": "radial", "stops": [look25::shade(&col, 0.55), col, look25::shade(&col, -0.5)]},
                    "shadow": {"dx": 0, "dy": 0, "blur": 16, "color": col, "opacity": 0.45}});
                o["fill_opacity"] = json!(1.0);
            }
            _ => {}
        }
    }
}

/// Put a glow (wide, faint copy) and a drop shadow (dark copy shifted down by `dy_px`) under the graph or parametric curve `main`
/// (not yet put in the scene). Ids `{id}_glow` and `{id}_shadow`; both reveal with the curve at `start`.
pub fn put_curve_fx(d: &mut Doc, main: &Value, w: &World, shadow_dy_px: f64, start: f64, created: &mut Vec<String>) -> Result<()> {
    let id = main["id"].as_str().unwrap_or_default().to_string();
    let width = main["width"].as_f64().unwrap_or(3.0);
    let mut sh = main.clone();
    sh["id"] = json!(format!("{id}_shadow"));
    sh["label"] = json!("curve shadow");
    sh["color"] = json!("#000000");
    sh["width"] = json!(width + 2.0);
    sh["opacity"] = json!("0.35");
    if let Some(e) = main.get("expr").and_then(Value::as_str) {
        sh["expr"] = json!(format!("({e})-{}", shadow_dy_px / w.sy));
    } else if let Some(y) = main.get("y").and_then(Value::as_str) {
        sh["y"] = json!(format!("({y})-{}", shadow_dy_px / w.sy));
    }
    sh.as_object_mut().map(|o| o.remove("dash"));
    let mut gl = main.clone();
    gl["id"] = json!(format!("{id}_glow"));
    gl["label"] = json!("curve glow");
    gl["width"] = json!(width + 9.0);
    gl["opacity"] = json!("0.2");
    gl.as_object_mut().map(|o| o.remove("dash"));
    for o in [sh, gl] {
        let oid = o["id"].as_str().unwrap_or_default().to_string();
        fresh_check(d, &oid)?;
        put(d, o);
        reveal(d, &oid, start, 0.8, false);
        created.push(oid);
    }
    Ok(())
}

/// Give the point `id` a lit-bead look: radial gradient from a bright centre to a darker rim, with a soft coloured glow.
pub fn lit_point(d: &mut Doc, id: &str, color: &str) {
    set_style(d, id, json!({"gradient": {"kind": "radial", "stops": [look25::shade(color, 0.6), color, look25::shade(color, -0.45)]},
        "shadow": {"dx": 0, "dy": 0, "blur": 14, "color": color, "opacity": 0.8}}));
}

/// A soft coloured glow around a line or outline: the `style` of a trail, a field line or a wire in the 2.5D look.
pub fn glow_style(color: &str, blur: f64, opacity: f64) -> Value {
    json!({"shadow": {"dx": 0, "dy": 0, "blur": blur, "color": color, "opacity": opacity}})
}

/// For card-laid figures (panels of drawn pictures and readouts, nothing placed in world metres): drop the world's axes, tick
/// labels, axis titles and scale bar, which would otherwise show an unrelated metre scale behind the cards. The floor slab stays.
pub fn hide_world_scale(d: &mut Doc, wid: &str) {
    let gone = |id: &str| id.starts_with(&format!("{wid}_ft_")) || id.starts_with(&format!("{wid}_scale")) || id == format!("{wid}_xlab") || id == format!("{wid}_ylab");
    let ids: Vec<String> = d.objects_mut().iter().filter_map(|o| o["id"].as_str().filter(|i| gone(i)).map(str::to_string)).collect();
    d.objects_mut().retain(|o| !o["id"].as_str().is_some_and(&gone));
    d.timeline_mut().retain(|a| !a["target"].as_str().is_some_and(|t| ids.iter().any(|i| i == t)));
    if let Some(o) = d.objects_mut().iter_mut().find(|o| o["id"] == wid) {
        o["show_x_axis"] = json!(false);
        o["show_y_axis"] = json!(false);
        if let Some(m) = o.as_object_mut() {
            m.remove("phys_ticks");
        }
    }
}

/// Distance in px from a card's top edge to its title's anchor (the text's vertical centre), so titles never sit tight on the edge.
pub const CARD_TITLE_DROP: f64 = 34.0;
