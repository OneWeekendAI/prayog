//! Default 2.5D look of phys_world and phys_projectile; `style: "flat"` is the plain look without style data.
use prayog_tools::{call, Session};
use serde_json::{json, Value};

fn all_on() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    call(&mut s, "scene_new", json!({})).unwrap();
    s
}

fn scene(world_style: Option<&str>, proj_style: Option<&str>) -> Session {
    let mut s = all_on();
    let mut w = json!({"x_max": 42, "y_max": 12, "start": 0});
    if let Some(st) = world_style {
        w["style"] = json!(st);
    }
    call(&mut s, "phys_world", w).unwrap();
    let mut p = json!({"speed": 20, "angle": 45, "start": 0});
    if let Some(st) = proj_style {
        p["style"] = json!(st);
    }
    call(&mut s, "phys_projectile", p).unwrap();
    s
}

fn objects(s: &Session) -> Vec<Value> {
    s.scene()["objects"].as_array().unwrap().clone()
}

fn obj(s: &Session, id: &str) -> Option<Value> {
    objects(s).into_iter().find(|o| o["id"] == id)
}

#[test]
fn default_has_style_data_on_ball_and_ground() {
    let s = scene(None, None);
    assert!(obj(&s, "proj_shape").unwrap()["style"]["gradient"]["kind"] == "radial" && obj(&s, "proj_spec").is_some(), "shaded ball");
    let gf = obj(&s, "world_ground_front").expect("ground slab");
    assert!(gf["style"]["gradient"].is_object() && gf["style"]["shadow"].is_object() && gf["style"]["highlight"].is_object());
    assert!(obj(&s, "proj_shadow").is_some(), "ground contact shadow");
    assert!(obj(&s, "proj_glow").is_some(), "glowing trail");
}

#[test]
fn flat_has_no_style_data() {
    let s = scene(Some("flat"), None);
    for o in objects(&s) {
        if o["id"] != "proj" {
            assert!(o.get("style").is_none(), "{}: flat world must not carry style", o["id"]);
        }
    }
    assert!(obj(&s, "world_ground_front").is_none() && obj(&s, "proj_shadow").is_none() && obj(&s, "proj_glow").is_none());
    let s = scene(None, Some("flat"));
    // flat is the previous output: the old default `raised` body preset, no extra objects
    assert_eq!(obj(&s, "proj").unwrap()["style"], json!({"preset": "raised", "gradient": {"kind": "radial", "stops": ["lighter:0.55", "darker:0.25"]}}));
    assert!(obj(&s, "proj_shadow").is_none());
}

#[test]
fn flat_equals_old_ir_and_tool_overrides_world() {
    // the old IR: the same scene with none of the 2.5D objects
    let flat = scene(Some("flat"), None);
    let ids: Vec<String> = objects(&flat).iter().map(|o| o["id"].as_str().unwrap().to_string()).collect();
    let old = ["world", "world_ground", "world_scale", "world_scale_lbl", "world_xlab", "world_ylab", "proj_shape", "proj", "proj_path", "proj_peak", "proj_peak_lbl", "proj_range", "proj_range_lbl"];
    assert_eq!(ids, old);
    let g = obj(&flat, "world_ground").unwrap();
    assert_eq!(g["color"], "#a1887f");
    assert_eq!(g["width"], 5.0);
    // per-tool override inherits the world's flat choice, and `2.5d` overrides it back on
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"style": "flat", "start": 0})).unwrap();
    call(&mut s, "phys_projectile", json!({"speed": 10, "angle": 45, "style": "2.5d", "start": 0})).unwrap();
    assert!(obj(&s, "proj_shape").unwrap().get("style").is_some());
    assert!(call(&mut s, "phys_projectile", json!({"id": "q", "speed": 10, "angle": 45, "style": "wobbly"})).is_err());
}

fn spring_scene(style: Option<&str>) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 12, "y_max": 3, "start": 0})).unwrap();
    let mut a = json!({"mass": 1, "k": 4, "amplitude": 1.5, "start": 0, "graph": false});
    if let Some(st) = style {
        a["style"] = json!(st);
    }
    call(&mut s, "phys_shm", a).unwrap();
    s
}

#[test]
fn spring_default_is_shaded_with_wall_depth_and_shadow() {
    let s = spring_scene(None);
    assert!(obj(&s, "spring_box_front").unwrap()["style"]["gradient"].is_object(), "shaded block");
    assert!(obj(&s, "spring_shadow").is_some(), "contact shadow");
    assert!(obj(&s, "spring_wall_front").unwrap()["style"]["gradient"].is_object(), "wall with depth");
    assert!(obj(&s, "spring_wall_top").is_some() && obj(&s, "spring_wall_side").is_some(), "thick slab wall");
    assert!(obj(&s, "spring_spring").unwrap()["style"]["shadow"].is_object());
    assert!(obj(&s, "spring_spring_hi").is_some() && obj(&s, "spring_spring_core").is_some(), "coil highlight");
}

#[test]
fn spring_flat_is_the_old_ir() {
    let s = spring_scene(Some("flat"));
    let ids: Vec<String> = objects(&s).iter().map(|o| o["id"].as_str().unwrap().to_string()).collect();
    for extra in ["spring_shadow", "spring_wall_h0", "spring_spring_hi", "spring_spring_core"] {
        assert!(!ids.contains(&extra.to_string()), "{extra} in flat");
    }
    assert_eq!(obj(&s, "spring_wall").unwrap()["type"], "segment");
    assert_eq!(obj(&s, "spring_wall").unwrap()["width"], 6.0);
    assert!(obj(&s, "spring_spring").unwrap().get("style").is_none());
    assert_eq!(obj(&s, "spring_spring").unwrap()["width"], 3);
    // the block keeps the old default `raised` preset
    assert_eq!(obj(&s, "spring").unwrap()["style"], json!({"preset": "raised"}));
    // a flat world is inherited
    let mut w = all_on();
    call(&mut w, "phys_world", json!({"x_max": 12, "y_max": 3, "style": "flat", "start": 0})).unwrap();
    call(&mut w, "phys_shm", json!({"mass": 1, "k": 4, "amplitude": 1.5, "start": 0, "graph": false})).unwrap();
    assert!(obj(&w, "spring_shadow").is_none());
}

fn circuit_scene(style: Option<&str>) -> Session {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 14, "y_max": 8, "start": 0})).unwrap();
    let mut a = json!({"layout": "series", "resistors": [4, 5], "bulb": true, "rated_power": 8, "start": 0});
    if let Some(st) = style {
        a["style"] = json!(st);
    }
    call(&mut s, "phys_circuit", a).unwrap();
    s
}

#[test]
fn circuit_default_is_styled() {
    let s = circuit_scene(None);
    assert!(obj(&s, "circ_board").unwrap()["style"]["extrude"].is_object(), "board with depth");
    assert!(obj(&s, "circ_batt_body").unwrap()["style"]["gradient"].is_object(), "shaded battery");
    assert!(obj(&s, "circ_r1_body_front").is_some() && obj(&s, "circ_r1_body_top").is_some() && obj(&s, "circ_r1_body_side").is_some(), "extruded resistor block");
    assert_eq!(obj(&s, "circ_bulb").unwrap()["style"]["gradient"]["kind"], "radial");
    assert!(obj(&s, "circ_glow").unwrap()["style"]["shadow"]["blur"].as_f64().unwrap() > 10.0, "glow halo");
    assert!(obj(&s, "circ_wire0").unwrap()["style"]["shadow"].is_object() && obj(&s, "circ_wire0_hi").is_some(), "copper wires");
    assert!(obj(&s, "circ_dot0_0").unwrap()["style"]["gradient"].is_object(), "highlighted charge dots");
}

#[test]
fn circuit_flat_is_the_old_ir() {
    let s = circuit_scene(Some("flat"));
    for o in objects(&s) {
        let id = o["id"].as_str().unwrap();
        // the (default 2.5D) world's own ground slab is not the circuit's
        if !id.starts_with("circ_") {
            continue;
        }
        assert!(o.get("style").is_none(), "{id}: flat must not carry style");
        assert!(!["_board", "_body", "_cap", "_hi"].iter().any(|x| id.ends_with(x)), "{id} is 2.5D only");
    }
    assert_eq!(obj(&s, "circ_wire0").unwrap()["color"], "#c9ced6");
    assert_eq!(obj(&s, "circ_r1").unwrap()["color"], "#ff8a65");
    assert_eq!(obj(&s, "circ_batt_plus").unwrap()["color"], "#ffd166");
    // a flat world is inherited
    let mut w = all_on();
    call(&mut w, "phys_world", json!({"x_max": 14, "y_max": 8, "style": "flat", "start": 0})).unwrap();
    call(&mut w, "phys_circuit", json!({"start": 0})).unwrap();
    assert!(obj(&w, "circ_board").is_none());
    assert!(call(&mut w, "phys_circuit", json!({"id": "q", "style": "wobbly"})).is_err());
}

// ---- shared look layer (look25): oblique floor, lit sphere, shadows, scale policy

#[test]
fn world_has_receding_floor_with_grid_sky_and_subtle_axes() {
    let s = scene(None, None);
    let top = obj(&s, "world_ground_top").unwrap();
    let ys: Vec<f64> = top["points"].as_array().unwrap().iter().map(|p| p[1].as_str().unwrap().parse().unwrap()).collect();
    let xs: Vec<f64> = top["points"].as_array().unwrap().iter().map(|p| p[0].as_str().unwrap().parse().unwrap()).collect();
    assert!(ys[2] > ys[0] && ys[0] < 0.0, "far edge higher than the near edge, which lies below the ground line");
    assert!(xs[1] - xs[0] > xs[2] - xs[3], "far edge narrower");
    assert!(objects(&s).iter().filter(|o| o["id"].as_str().unwrap().starts_with("world_ground_grid")).count() >= 12, "perspective grid");
    assert!(obj(&s, "world_sky").unwrap()["style"]["gradient"].is_object());
    assert_eq!(obj(&s, "world").unwrap()["color"], "#8e9cc4", "subtle axes");
    assert!(obj(&s, "world_ground_front").unwrap()["style"]["shadow"]["opacity"].as_f64().unwrap() > 0.3, "thick slab");
}

#[test]
fn flat_world_has_no_floor_objects_and_old_rect() {
    let s = scene(Some("flat"), None);
    assert!(objects(&s).iter().all(|o| !o["id"].as_str().unwrap().starts_with("world_ground_") && o["id"] != "world_sky"));
    // flat keeps the old framing: 160 px side margins in a 1280 px viewport
    assert_eq!(obj(&s, "world").unwrap()["rect"][0].as_f64().unwrap().round(), 80.0);
    assert!(obj(&s, "world").unwrap().get("color").is_none());
}

#[test]
fn ball_is_big_lit_sphere_with_specular_rim_and_floor_shadow() {
    let s = scene(None, None);
    let g = obj(&s, "proj").unwrap();
    let kids: Vec<String> = g["children"].as_array().unwrap().iter().map(|c| c.as_str().unwrap().to_string()).collect();
    for part in ["proj_shape", "proj_lit", "proj_spec", "proj_rim"] {
        assert!(kids.contains(&part.to_string()), "{part} is part of the ball");
    }
    assert!(g.get("style").is_none(), "parts carry the look, not the group");
    assert_eq!(obj(&s, "proj_shape").unwrap()["style"]["gradient"]["kind"], "radial");
    // at least ~5% of the frame width across (1280 px viewport)
    let r_px = obj(&s, "proj_shape").unwrap()["radius"].as_f64().unwrap();
    assert!(r_px * 2.0 >= 0.05 * 1280.0, "ball diameter {} px", r_px * 2.0);
    assert!(obj(&s, "proj_ao").is_some() && obj(&s, "proj_shadow").is_some());
    // the shadow is thrown away from the key light (to the right) as the ball rises
    assert!(obj(&s, "proj_shadow").unwrap()["points"][0][0].as_str().unwrap().contains("*max(0,"));
}

#[test]
fn trajectory_is_a_lit_ribbon_with_floor_shadow() {
    let s = scene(None, None);
    for id in ["proj_path_shadow", "proj_glow", "proj_path", "proj_path_hi"] {
        assert!(obj(&s, id).is_some(), "{id}");
    }
    assert!(obj(&s, "proj_path").unwrap().get("dash").is_none(), "solid ribbon");
    assert!(obj(&s, "proj_path").unwrap()["width"].as_f64().unwrap() >= 5.0);
    // the ball is drawn over its trail
    let ids: Vec<String> = objects(&s).iter().map(|o| o["id"].as_str().unwrap().to_string()).collect();
    let pos = |id: &str| ids.iter().position(|i| i == id).unwrap();
    assert!(pos("proj_spec") > pos("proj_path_hi"));
}

#[test]
fn world_fills_the_frame() {
    let s = scene(None, None);
    let r = obj(&s, "world").unwrap()["rect"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect::<Vec<_>>();
    assert!(r[2] >= 0.85 * 1280.0, "the world spans most of the frame width, got {}", r[2]);
}

// ---- polish: soft sphere, floor ticks, shm solids, circuit without a world

fn pts_of(o: &Value) -> Vec<(f64, f64)> {
    o["points"].as_array().unwrap().iter().map(|p| (p[0].as_str().unwrap().parse().unwrap(), p[1].as_str().unwrap().parse().unwrap())).collect()
}

#[test]
fn sphere_light_fades_out_softly_so_no_hard_offset_disc() {
    let s = scene(None, None);
    let stops = obj(&s, "proj_lit").unwrap()["style"]["gradient"]["stops"].as_array().unwrap().clone();
    assert!(stops.len() >= 5, "a multi-stop falloff, not a flat disc");
    let last = stops.last().unwrap().as_str().unwrap();
    assert!(last.len() == 9 && last.ends_with("00"), "fully transparent at the edge: {last}");
    let base = obj(&s, "proj_shape").unwrap()["style"]["gradient"]["stops"].as_array().unwrap().len();
    assert_eq!(base, 3, "base darkens toward the limb");
}

#[test]
fn x_ticks_sit_on_the_floor_front_edge_not_across_the_floor() {
    let s = scene(None, None);
    assert_eq!(obj(&s, "world").unwrap()["show_x_axis"], false);
    let top = pts_of(&obj(&s, "world_ground_top").unwrap());
    let near_y = top[0].1;
    let labels: Vec<Value> = objects(&s).into_iter().filter(|o| o["id"].as_str().unwrap().starts_with("world_ft_tl")).collect();
    assert!(labels.len() >= 6);
    for l in &labels {
        let y: f64 = l["at"][1].as_str().unwrap().parse().unwrap();
        assert!(y > near_y && y < near_y + 0.8, "tick label just above the floor's near edge, on the floor");
    }
}

#[test]
fn frame_is_tight_and_floor_is_deep() {
    let s = scene(None, None);
    let top = pts_of(&obj(&s, "world_ground_top").unwrap());
    let r = obj(&s, "world").unwrap()["rect"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect::<Vec<_>>();
    let sy = r[3] / 12.0;
    let depth_px = (top[2].1 - top[0].1) * sy;
    assert!(depth_px >= 0.25 * 720.0, "floor reaches back at least 25% of the frame height, got {depth_px}");
    let sky_top = pts_of(&obj(&s, "world_sky").unwrap()).iter().map(|p| p.1).fold(f64::MIN, f64::max);
    let near_bottom = pts_of(&obj(&s, "world_ground_front").unwrap()).iter().map(|p| p.1).fold(f64::MAX, f64::min);
    let used = (sky_top - near_bottom) * sy;
    assert!(used >= 0.75 * 720.0, "the world fills at least 75% of the frame height, got {used}");
}

#[test]
fn spring_block_is_a_thick_solid_on_the_floor_with_no_axes() {
    let mut s = all_on();
    call(&mut s, "phys_world", json!({"x_max": 8, "y_max": 2.2, "start": 0})).unwrap();
    call(&mut s, "phys_shm", json!({"mass": 1, "k": 4, "amplitude": 1.5, "start": 0, "graph": false})).unwrap();
    // the world's axes are hidden: no numbers to read, even with the x(t) graph shown
    assert_eq!(obj(&s, "world").unwrap()["show_x_axis"], false);
    assert_eq!(obj(&s, "world").unwrap()["show_y_axis"], false);
    assert_eq!(obj(&s, "world_xlab").unwrap()["opacity"], "0");
    let g = obj(&s, "spring").unwrap();
    let kids: Vec<&str> = g["children"].as_array().unwrap().iter().map(|c| c.as_str().unwrap()).collect();
    for part in ["spring_box_front", "spring_box_top", "spring_box_side"] {
        assert!(kids.contains(&part), "{part} rides with the block");
    }
    // big: the front face spans >= 12% of the frame width
    let f = pts_of(&obj(&s, "spring_box_front").unwrap());
    let sx = obj(&s, "world").unwrap()["rect"][2].as_f64().unwrap() / 8.0;
    assert!((f[1].0 - f[0].0) * sx >= 0.12 * 1280.0);
    // the shadow is offset to the right and back of the block, by the key light
    let sh = obj(&s, "spring_shadow").unwrap();
    assert!(sh["points"][0][1].as_str().unwrap().starts_with(|c: char| c.is_ascii_digit()), "shifted back (up) by the footprint");
    // the coil is a 3D steel spring with a highlight and many loops
    assert!(obj(&s, "spring_spring").unwrap()["points"].as_array().unwrap().len() > 100);
    assert!(obj(&s, "spring_spring_hi").is_some());
}

fn text_boxes(s: &Session) -> Vec<(String, [f64; 4])> {
    let w = obj(s, "world").unwrap();
    let r: Vec<f64> = w["rect"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    let (xr, yr) = (w["x_range"].as_array().unwrap(), w["y_range"].as_array().unwrap());
    let (x0, x1, y0, y1) = (xr[0].as_f64().unwrap(), xr[1].as_f64().unwrap(), yr[0].as_f64().unwrap(), yr[1].as_f64().unwrap());
    let (sx, sy) = (r[2] / (x1 - x0), r[3] / (y1 - y0));
    objects(s)
        .into_iter()
        .filter(|o| o["type"] == "text" && o["id"].as_str().unwrap().starts_with("circ_"))
        .filter_map(|o| {
            let (x, y): (f64, f64) = (o["at"][0].as_str()?.parse().ok()?, o["at"][1].as_str()?.parse().ok()?);
            let size = o["size"].as_f64()?;
            let wd = prayog_core::text::text_width(o["text"].as_str()?, size as f32) as f64;
            let (px, py) = (r[0] + (x - x0) * sx, r[1] + (y1 - y) * sy);
            let left = match o["align"].as_str()? {
                "center" => px - wd / 2.0,
                "right" => px - wd,
                _ => px,
            };
            Some((o["id"].as_str()?.to_string(), [left, py - size / 2.0, left + wd, py + size / 2.0]))
        })
        .collect()
}

fn overlap(a: &[f64; 4], b: &[f64; 4]) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

#[test]
fn circuit_has_no_axes_no_ground_and_fills_the_frame() {
    let s = circuit_scene(None);
    assert_eq!(obj(&s, "world").unwrap()["show_x_axis"], false);
    assert_eq!(obj(&s, "world").unwrap()["show_y_axis"], false);
    for gone in ["world_sky", "world_ground", "world_ground_top", "world_ground_front", "world_xlab", "world_ylab", "world_scale"] {
        assert!(obj(&s, gone).is_none(), "{gone} is not part of a circuit picture");
    }
    assert!(objects(&s).iter().all(|o| !o["id"].as_str().unwrap().starts_with("world_ft_")), "no metre ticks");
    // the world's reveals of the removed objects are gone too
    let tl = s.scene()["timeline"].as_array().unwrap().clone();
    assert!(tl.iter().all(|a| !a["target"].as_str().unwrap_or("").starts_with("world_ground")));
    let b = obj(&s, "circ_board").unwrap();
    assert!(b["style"]["extrude"]["depth"].as_f64().unwrap() >= 20.0 && b["style"]["shadow"].is_object());
    let r = obj(&s, "world").unwrap()["rect"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect::<Vec<_>>();
    let sx = r[2] / 14.0;
    let bp = pts_of(&b);
    assert!((bp[1].0 - bp[0].0) * sx >= 0.6 * 1280.0, "board spans at least 60% of the frame width");
}

#[test]
fn circuit_labels_never_overlap_in_any_layout() {
    for (layout, rs, bulb, sw) in [
        ("parallel", json!([6, 3]), false, json!({})),
        ("parallel", json!([6, 3]), false, json!({"switch_at": 2})),
        ("parallel", json!([6, 3]), false, json!({"switch_closed": false})),
        ("series", json!([4, 5]), true, json!({})),
        ("series", json!([4, 5, 2]), false, json!({})),
        ("series", json!([4, 5, 2, 7]), false, json!({"switch_at": 1})),
        ("single", json!([6]), false, json!({})),
        ("single", json!([6]), true, json!({"switch_closed": false})),
    ] {
        let mut s = all_on();
        call(&mut s, "phys_world", json!({"x_max": 14, "y_max": 8, "start": 0})).unwrap();
        let mut a = json!({"layout": layout, "resistors": rs, "bulb": bulb, "start": 0});
        for (k, v) in sw.as_object().unwrap() {
            a[k] = v.clone();
        }
        call(&mut s, "phys_circuit", a).unwrap();
        let boxes = text_boxes(&s);
        assert!(boxes.len() >= 5);
        for (i, (ia, ba)) in boxes.iter().enumerate() {
            for (ib, bb) in &boxes[i + 1..] {
                // the open/closed alternates of one readout share a place by design (one fades out as the other fades in)
                if ia.trim_end_matches("_on") == ib.trim_end_matches("_on") {
                    continue;
                }
                assert!(!overlap(ba, bb), "{layout}: labels {ia} and {ib} overlap: {ba:?} vs {bb:?}");
            }
        }
    }
}

#[test]
fn wide_frame_balances_margins_scale_bar_clears_ticks_and_ball_is_big() {
    let s = scene(None, None);
    let sky_top = pts_of(&obj(&s, "world_sky").unwrap()).iter().map(|p| p.1).fold(f64::MIN, f64::max);
    let r = obj(&s, "world").unwrap()["rect"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect::<Vec<_>>();
    let sy = r[3] / 12.0;
    let top_px = r[1] - (sky_top - 12.0) * sy;
    assert!(top_px < 60.0, "sky starts near the top of the frame, got {top_px}");
    let fb = pts_of(&obj(&s, "world_ground_front").unwrap()).iter().map(|p| p.1).fold(f64::MAX, f64::min);
    let bottom_px = 720.0 - (r[1] + r[3] - fb * sy);
    assert!(bottom_px > 40.0 && bottom_px < 110.0, "floor bottom sits near the bottom with a modest margin, got {bottom_px}");
    // scale bar lies below the floor slab, so it can never overlap the x tick labels
    let bar_y: f64 = obj(&s, "world_scale").unwrap()["from"][1].as_str().unwrap().parse().unwrap();
    assert!(bar_y < fb, "scale bar below the slab");
    // ball is 8-9% of the frame width
    let r_px = obj(&s, "proj_shape").unwrap()["radius"].as_f64().unwrap();
    assert!(r_px * 2.0 >= 0.084 * 1280.0 && r_px * 2.0 <= 0.095 * 1280.0, "ball diameter {} px", r_px * 2.0);
}

#[test]
fn spring_coil_is_a_helix_with_near_and_far_strands() {
    let s = spring_scene(None);
    assert!(obj(&s, "spring_spring_f0").is_some() && obj(&s, "spring_spring_f9").is_some());
    assert!(obj(&s, "spring_spring_hi3").is_some());
    let core = obj(&s, "spring_spring_core").unwrap();
    assert!(core["points"].as_array().unwrap().len() > 100);
}
