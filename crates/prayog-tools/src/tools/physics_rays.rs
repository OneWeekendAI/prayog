//! Physics toolset, part 7: `phys_rays`. Ray optics drawn in a physics world: refraction at a flat boundary
//! (Snell's law, partial reflection or total internal reflection), reflection in a plane mirror (with the virtual
//! image) and the shadow of an opaque block on a screen. The maths lives in `crate::physics::rays`; rays are drawn
//! as segments whose end points follow trackers, so the incident ray travels in and the outgoing rays follow.
use super::build::n;
use super::physics::*;
use super::physics_look::{auto_look, is_25d, put_plate};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::rays::{critical_angle, mirror_image, reflect_angle, shadow_span, snell};
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_rays", "physics", 2, "Ray optics in a world. mode `refraction`: a flat boundary (y = at[1]) between media n1 (above) and n2 (below); an incident ray at `angle` degrees from the dashed normal, the refracted ray (n1 sin i = n2 sin r) and the partly reflected ray, or total internal reflection when n1 sin i / n2 > 1; angle arcs labelled `i = 30 deg`. mode `mirror`: plane mirror, angle in = angle out, optional virtual image of an object point (dashed rays behind the mirror). mode `shadow`: point source, opaque block and screen; rays grazing the block edges, shadow height by similar triangles. Returns i, r, n1, n2, critical_angle_deg (or null), tir, ray end points / shadow_height.", RaysArgs, r#"{"id":"rays","mode":"refraction","n1":1,"n2":1.5,"angle":30}"#, phys_rays)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RaysArgs {
    /// Id prefix (default `rays`); parts are `<id>_boundary`, `<id>_normal`, `<id>_inc`, `<id>_refr`, `<id>_refl` ...
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `refraction` (default), `mirror` or `shadow`.
    pub mode: Option<String>,
    /// Refraction: refractive index of the upper medium, where the light comes from (default 1, air).
    pub n1: Option<f64>,
    /// Refraction: refractive index of the lower medium (default 1.5, glass).
    pub n2: Option<f64>,
    /// Refraction and mirror: angle of incidence in degrees from the normal, 0 to 89 (default 30).
    pub angle: Option<f64>,
    /// Refraction and mirror: the point where the ray meets the boundary / mirror `[x, y]` in metres (default: the world's centre).
    pub at: Option<[f64; 2]>,
    /// Refraction and mirror: ray length in metres (default fills most of the world).
    pub size: Option<f64>,
    /// Refraction: names of the two media (default `air` / `glass` for n near 1 / 1.5, else `medium`).
    pub media: Option<[String; 2]>,
    /// Mirror: draw the incident ray's source as an object point, a second ray, and the virtual image behind the mirror with dashed rays (default true).
    pub image: Option<bool>,
    /// Shadow: the point source `[x, y]` in metres (default: left of the world, mid height).
    pub source: Option<[f64; 2]>,
    /// Shadow: the block as `[x, y_bottom, y_top]` of its face towards the source (default: 40% across, a quarter of the world high, centred on the source).
    pub block: Option<[f64; 3]>,
    /// Shadow: thickness of the drawn block in metres (default 3% of the world width).
    pub block_width: Option<f64>,
    /// Shadow: x of the screen in metres (default: 78% across the world).
    pub screen_x: Option<f64>,
    /// Draw the angle arcs and text labels (default true).
    pub labels: Option<bool>,
    /// Colour of the incident ray (default yellow).
    pub ray_color: Option<String>,
    /// Colour of the refracted ray (default green).
    pub refracted_color: Option<String>,
    /// Colour of the reflected ray (default cyan).
    pub reflected_color: Option<String>,
    /// Colour of the shadow (default purple).
    pub shadow_color: Option<String>,
    /// Seconds the ray travel lasts (default 2).
    pub duration: Option<f64>,
    /// Seconds to keep the final rays or shadow visible before `fade_out` begins and before `end` (default 0).
    pub hold: Option<f64>,
    /// Fade every object this tool created out over 0.45 s, ending when the motion ends (default false). The world is kept for later beats.
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline); the rays start 0.8 s later.
    pub start: Option<f64>,
    /// `2.5d` (default, inherits the world's `style`): a raised dark panel under the figure, glowing rays, boundary and mirror, lit points. `flat` is the plain lines and dots.
    pub style: Option<String>,
}

pub(crate) fn p2(x: f64, y: f64) -> [String; 2] {
    [n(x), n(y)]
}

/// Number for a label: one decimal, no trailing zero.
pub(crate) fn f1(v: f64) -> String {
    format!("{}", (v * 10.0).round() / 10.0)
}

pub(crate) fn dashed(mut o: Value) -> Value {
    o["dash"] = json!([8, 6]);
    o
}

/// A segment from `a` to a point that moves from `a` to `b` as the tracker goes 0 to 1.
fn anim_seg(id: &str, wid: &str, a: [f64; 2], b: [f64; 2], trk: &str, color: &str, width: f64) -> Value {
    let to = [format!("({})+({})*{trk}", n(a[0]), n(b[0] - a[0])), format!("({})+({})*{trk}", n(a[1]), n(b[1] - a[1]))];
    seg_obj(id, wid, p2(a[0], a[1]), to, color, width, false)
}

fn arc_obj(id: &str, wid: &str, c: [f64; 2], r: f64, a0: f64, a1: f64, color: &str) -> Value {
    json!({"id": id, "label": "angle arc", "type": "parametric", "on": wid, "x": format!("({})+({})*cos(s)", n(c[0]), n(r)), "y": format!("({})+({})*sin(s)", n(c[1]), n(r)),
        "s_range": [n(a0).parse::<f64>().unwrap_or(a0), n(a1).parse::<f64>().unwrap_or(a1)], "color": color, "width": 3})
}

pub(crate) fn inside(w: &World, p: [f64; 2]) -> bool {
    let e = 1e-9;
    p[0] >= w.x[0] - e && p[0] <= w.x[1] + e && p[1] >= w.y[0] - e && p[1] <= w.y[1] + e
}

pub(crate) fn need_inside(w: &World, pts: &[[f64; 2]], what: &str) -> Result<()> {
    for p in pts {
        if !inside(w, *p) {
            return Err(ToolError(format!("{what} does not fit in the world: point ({}, {}) m is outside x {}..{} m, y {}..{} m (enlarge the world, move `at`, or shorten `size`)", n(p[0]), n(p[1]), n(w.x[0]), n(w.x[1]), n(w.y[0]), n(w.y[1]))));
        }
    }
    Ok(())
}

fn medium_name(idx: f64) -> &'static str {
    if (idx - 1.0).abs() < 0.02 {
        "air"
    } else if (1.3..1.4).contains(&idx) {
        "water"
    } else if (1.4..1.8).contains(&idx) {
        "glass"
    } else {
        "medium"
    }
}

struct Common {
    id: String,
    wid: String,
    w: World,
    start: f64,
    t0: f64,
    dur: f64,
    created: Vec<String>,
}

fn phys_rays(s: &mut Session, a: RaysArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "rays".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let mode = a.mode.clone().unwrap_or_else(|| "refraction".into());
    if !["refraction", "mirror", "shadow"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (refraction, mirror or shadow)")));
    }
    let angle = a.angle.unwrap_or(30.0);
    if !angle.is_finite() || !(0.0..=89.0).contains(&angle) {
        return Err(ToolError("angle must be between 0 and 89 degrees from the normal".into()));
    }
    let (n1, n2) = (a.n1.unwrap_or(1.0), a.n2.unwrap_or(1.5));
    check_pos(n1, "n1")?;
    check_pos(n2, "n2")?;
    let dur = a.duration.unwrap_or(2.0);
    check_pos(dur, "duration")?;
    if let Some(sz) = a.size {
        check_pos(sz, "size")?;
    }
    let hold = a.hold.unwrap_or(0.0);
    if !hold.is_finite() || hold < 0.0 {
        return Err(ToolError("hold must be 0 or more seconds".into()));
    }
    let mut data = json!({});
    let mut created: Vec<String> = vec![];
    let mut t_end = 0.0;
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let start = default_start(d, a.start);
        let t0 = start + 0.8;
        let mut c = Common { id: id.clone(), wid: wid.clone(), w, start, t0, dur, created: vec![] };
        let look = is_25d(&c.w, &a.style)?;
        if look {
            put_plate(d, &format!("plate_{id}"), &wid, &c.w.clone(), start, &mut c.created)?;
        }
        let (col_in, col_out, col_ref, col_sh) = (color_of(&a.ray_color, d, C_BODY)?, color_of(&a.refracted_color, d, C_ACC)?, color_of(&a.reflected_color, d, C_VEL)?, color_of(&a.shadow_color, d, C_NET)?);
        let labels = a.labels.unwrap_or(true);
        match mode.as_str() {
            "shadow" => {
                data = shadow(d, &mut c, &a, [&col_in, &col_sh])?;
            }
            _ => {
                data = surface(d, &mut c, &a, &mode, (n1, n2), angle, labels, [&col_in, &col_out, &col_ref])?;
            }
        }
        t_end = c.t0 + c.dur + 0.5 + hold;
        data["start"] = json!(c.start);
        data["motion_starts"] = json!(r3(c.t0));
        data["motion_end"] = json!(r3(t_end));
        data["end"] = json!(r3(t_end));
        if look {
            auto_look(d, &c.created, &[]);
        }
        created = c.created.clone();
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, t_end);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    let summary = match mode.as_str() {
        "refraction" if data["tir"] == true => format!("rays `{id}`: i = {} deg, total internal reflection (critical angle {} deg)", f1(angle), f1(data["critical_angle_deg"].as_f64().unwrap_or(0.0))),
        "refraction" => format!("rays `{id}`: i = {} deg, r = {} deg (n1 = {}, n2 = {})", f1(angle), f1(data["r"].as_f64().unwrap_or(0.0)), n(n1), n(n2)),
        "mirror" => format!("rays `{id}`: mirror, angle in = angle out = {} deg", f1(angle)),
        _ => format!("rays `{id}`: shadow height {} m", n(data["shadow_height"].as_f64().unwrap_or(0.0))),
    };
    Ok(Outcome::new(summary).created(created).data(data))
}

/// Refraction and mirror: both draw a boundary line at y = at[1] with the light arriving from above.
#[allow(clippy::too_many_arguments)]
fn surface(d: &mut Doc, c: &mut Common, a: &RaysArgs, mode: &str, (n1, n2): (f64, f64), angle: f64, labels: bool, cols: [&str; 3]) -> Result<Value> {
    let (id, wid) = (c.id.clone(), c.wid.clone());
    let w = c.w.clone();
    let mirror = mode == "mirror";
    let p = a.at.unwrap_or([(w.x[0] + w.x[1]) / 2.0, (w.y[0] + w.y[1]) / 2.0]);
    let (xw, yh) = (w.x[1] - w.x[0], w.y[1] - w.y[0]);
    let room = (p[0] - w.x[0]).min(w.x[1] - p[0]).min(p[1] - w.y[0]).min(w.y[1] - p[1]);
    let with_image = mirror && a.image.unwrap_or(true);
    let len = a.size.unwrap_or(0.8 * room / if with_image { 1.0 + 0.8 * angle.to_radians().sin() } else { 1.0 });
    if !len.is_finite() || len <= 0.0 {
        return Err(ToolError("`at` leaves no room for the rays: it must be inside the world".into()));
    }
    let (si, ci) = (angle.to_radians().sin(), angle.to_radians().cos());
    let src = [p[0] - len * si, p[1] + len * ci];
    let refl_end = [p[0] + len * si, p[1] + len * ci];
    // physics
    let r = if mirror { Some(reflect_angle(angle)) } else { snell(n1, n2, angle) };
    let tir = !mirror && r.is_none();
    // machine-readable record for the `ray_snell` lint (refraction only; none under total internal reflection)
    if let (false, Some(rd)) = (mirror, r) {
        for (k, v) in [("n1", n1), ("n2", n2), ("i", angle), ("r", rd)] {
            ensure_tracker(d, &format!("{id}_snell_{k}"), v)?;
        }
    }
    let crit = if mirror { None } else { critical_angle(n1, n2) };
    let refr_end = r.map(|rd| [p[0] + len * rd.to_radians().sin(), p[1] - len * rd.to_radians().cos()]);
    let mut pts = vec![src, refl_end, [p[0], p[1] - len * 0.9]];
    if let Some(e) = refr_end {
        pts.push(e);
    }
    need_inside(&w, &pts, "the ray figure")?;
    let (ox, oy) = (src[0], src[1]);
    // ---- static scenery: shaded lower medium, boundary / mirror, dashed normal
    let (reg, bnd, nrm) = (format!("{id}_medium"), format!("{id}_boundary"), format!("{id}_normal"));
    for i in [&reg, &bnd, &nrm] {
        fresh_check(d, i)?;
    }
    put(d, json!({"id": reg, "label": if mirror { "mirror back" } else { "lower medium" }, "type": "polygon", "on": wid, "closed": true, "color": C_VEL, "width": 0, "fill": if mirror { C_GROUND } else { C_VEL }, "fill_opacity": if mirror { 0.25 } else { 0.14 },
        "points": [[n(w.x[0]), n(w.y[0])], [n(w.x[1]), n(w.y[0])], [n(w.x[1]), n(p[1])], [n(w.x[0]), n(p[1])]]}));
    put(d, seg_obj(&bnd, &wid, p2(w.x[0], p[1]), p2(w.x[1], p[1]), if mirror { C_TEXT } else { C_GROUND }, if mirror { 7.0 } else { 4.0 }, false));
    put(d, dashed(seg_obj(&nrm, &wid, p2(p[0], p[1] - len * 0.9), p2(p[0], p[1] + len * 0.9), C_MUTED, 2.0, false)));
    for i in [&reg, &bnd, &nrm] {
        reveal(d, i, c.start, 0.8, false);
        c.created.push(i.clone());
    }
    // ---- media labels
    if !mirror && labels {
        let names = a.media.clone().unwrap_or([medium_name(n1).into(), medium_name(n2).into()]);
        let (l1, l2) = (format!("{id}_lbl_n1"), format!("{id}_lbl_n2"));
        fresh_check(d, &l1)?;
        fresh_check(d, &l2)?;
        put(d, text_obj(&l1, &wid, &format!("{}, n = {}", names[0], n(n1)), p2(w.x[0] + 0.03 * xw, w.y[1] - 0.06 * yh), 22.0, C_TEXT, "left"));
        put(d, text_obj(&l2, &wid, &format!("{}, n = {}", names[1], n(n2)), p2(w.x[0] + 0.03 * xw, w.y[0] + 0.06 * yh), 22.0, C_TEXT, "left"));
        for i in [&l1, &l2] {
            reveal(d, i, c.start, 0.8, false);
            c.created.push(i.clone());
        }
    }
    // ---- trackers: p1 = incident ray travelling in, p2 = outgoing rays
    let (t1, t2) = (format!("{id}_p1"), format!("{id}_p2"));
    let half = c.dur / 2.0;
    tween(d, &t1, 0.0, 1.0, c.t0, half)?;
    tween(d, &t2, 0.0, 1.0, c.t0 + half, half)?;
    let t_hit = c.t0 + half;
    let (inc, refr, refl) = (format!("{id}_inc"), format!("{id}_refr"), format!("{id}_refl"));
    fresh_check(d, &inc)?;
    put(d, anim_seg(&inc, &wid, src, p, &t1, cols[0], 4.0));
    reveal(d, &inc, c.t0, 0.1, true);
    c.created.push(inc);
    let refl_w = if mirror || tir { 4.0 } else { 2.0 };
    fresh_check(d, &refl)?;
    put(d, anim_seg(&refl, &wid, p, refl_end, &t2, cols[2], refl_w));
    reveal(d, &refl, t_hit, 0.1, true);
    c.created.push(refl);
    if let (false, Some(e)) = (mirror, refr_end) {
        fresh_check(d, &refr)?;
        put(d, anim_seg(&refr, &wid, p, e, &t2, cols[1], 4.0));
        reveal(d, &refr, t_hit, 0.1, true);
        c.created.push(refr);
    }
    // ---- angle arcs and labels
    let pi = std::f64::consts::PI;
    let lab = |d: &mut Doc, c: &mut Common, name: &str, text: &str, at: [f64; 2], color: &str, tm: f64| -> Result<()> {
        let tid = format!("{}_{name}", c.id);
        fresh_check(d, &tid)?;
        put(d, text_obj(&tid, &c.wid, text, p2(at[0], at[1]), 22.0, color, "center"));
        reveal(d, &tid, tm, 0.5, false);
        c.created.push(tid);
        Ok(())
    };
    let polar = |ang: f64, rad: f64| [p[0] + rad * ang.cos(), p[1] + rad * ang.sin()];
    let rarc = 0.3 * len;
    let mut arcs: Vec<(String, f64, f64, String)> = vec![]; // (name, a0, a1, colour)
    if labels {
        if angle >= 0.5 {
            arcs.push(("arc_i".into(), pi / 2.0, pi / 2.0 + angle.to_radians(), cols[0].into()));
            let mid = pi / 2.0 + angle.to_radians() / 2.0;
            lab(d, c, "lbl_i", &format!("i = {} deg", f1(angle)), polar(mid, 0.52 * len), cols[0], t_hit)?;
        }
        if mirror && angle >= 0.5 {
            arcs.push(("arc_r".into(), pi / 2.0 - angle.to_radians(), pi / 2.0, cols[2].into()));
            let mid = pi / 2.0 - angle.to_radians() / 2.0;
            lab(d, c, "lbl_r", &format!("r = {} deg", f1(reflect_angle(angle))), polar(mid, 0.52 * len), cols[2], t_hit)?;
        }
        if let (false, Some(rd)) = (mirror, r) {
            if rd >= 0.5 {
                arcs.push(("arc_r".into(), -pi / 2.0, -pi / 2.0 + rd.to_radians(), cols[1].into()));
                let mid = -pi / 2.0 + rd.to_radians() / 2.0;
                lab(d, c, "lbl_r", &format!("r = {} deg", f1(rd)), polar(mid, 0.52 * len), cols[1], t_hit)?;
            }
        }
        if tir {
            let ca = crit.unwrap_or(0.0);
            lab(d, c, "lbl_tir", &format!("total internal reflection (critical angle {} deg)", f1(ca)), [p[0], w.y[0] + 0.06 * yh], cols[2], t_hit)?;
        }
    }
    for (name, a0, a1, col) in arcs {
        let aid = format!("{id}_{name}");
        fresh_check(d, &aid)?;
        put(d, arc_obj(&aid, &wid, p, rarc, a0, a1, &col));
        reveal(d, &aid, t_hit, 0.5, false);
        c.created.push(aid);
    }
    // ---- mirror: object point, second ray and the virtual image
    let mut image = json!(null);
    if with_image {
        let img = mirror_image([ox, oy], p[1]);
        let hit2 = if si > 1e-9 { ox + 1.25 * (p[0] - ox) } else { p[0] + 0.4 * len };
        let end2 = [hit2 + (hit2 - ox), oy];
        need_inside(&w, &[img, end2, [hit2, p[1]]], "the virtual image construction")?;
        let (oid, iid, ol, il) = (format!("{id}_object"), format!("{id}_image"), format!("{id}_object_lbl"), format!("{id}_image_lbl"));
        for i in [&oid, &iid, &ol, &il] {
            fresh_check(d, i)?;
        }
        put(d, json!({"id": oid, "label": "object", "type": "point", "on": wid, "x": n(ox), "y": n(oy), "radius": 9, "color": C_BODY}));
        put(d, text_obj(&ol, &wid, "object", p2(ox, oy + 26.0 / w.sy), 22.0, C_BODY, "center"));
        put(d, json!({"id": iid, "label": "virtual image", "type": "point", "on": wid, "x": n(img[0]), "y": n(img[1]), "radius": 9, "color": C_MUTED}));
        put(d, text_obj(&il, &wid, "virtual image", p2(img[0], img[1] - 26.0 / w.sy), 22.0, C_MUTED, "center"));
        reveal(d, &oid, c.start, 0.8, true);
        reveal(d, &ol, c.start, 0.8, false);
        reveal(d, &iid, t_hit, 0.5, true);
        reveal(d, &il, t_hit, 0.5, false);
        c.created.extend([oid, iid, ol, il]);
        let (b1, b2, r2, d1) = (format!("{id}_back1"), format!("{id}_back2"), format!("{id}_refl2"), format!("{id}_inc2"));
        for i in [&b1, &b2, &r2, &d1] {
            fresh_check(d, i)?;
        }
        put(d, dashed(seg_obj(&b1, &wid, p2(p[0], p[1]), p2(img[0], img[1]), C_MUTED, 2.0, false)));
        put(d, dashed(seg_obj(&b2, &wid, p2(hit2, p[1]), p2(img[0], img[1]), C_MUTED, 2.0, false)));
        put(d, seg_obj(&d1, &wid, p2(ox, oy), p2(hit2, p[1]), cols[0], 3.0, false));
        put(d, seg_obj(&r2, &wid, p2(hit2, p[1]), p2(end2[0], end2[1]), cols[2], 3.0, false));
        for i in [&d1, &r2, &b1, &b2] {
            reveal(d, i, t_hit, 0.5, true);
            c.created.push(i.clone());
        }
        image = json!({"object": [r6(ox), r6(oy)], "image": [r6(img[0]), r6(img[1])], "object_distance": r6(oy - p[1]), "image_distance": r6(p[1] - img[1])});
    }
    let ends = |from: [f64; 2], to: [f64; 2]| json!({"from": [r6(from[0]), r6(from[1])], "to": [r6(to[0]), r6(to[1])]});
    let dir = |from: [f64; 2], to: [f64; 2]| (to[0] - from[0]).atan2(-(to[1] - from[1])).to_degrees();
    let mut out = json!({"mode": mode, "i": angle, "n1": n1, "n2": n2, "hit": [r6(p[0]), r6(p[1])], "length": r6(len), "p1_tracker": t1, "p2_tracker": t2,
        "incident": ends(src, p), "reflected": ends(p, refl_end), "reflected_angle_deg": r6(reflect_angle(angle)), "reflected_direction_deg": r6(dir(p, refl_end).abs())});
    if mirror {
        out["r"] = json!(r6(reflect_angle(angle)));
        out["critical_angle_deg"] = json!(null);
        out["tir"] = json!(false);
        out["virtual"] = image;
    } else {
        out["r"] = json!(r.map(r6));
        out["critical_angle_deg"] = json!(crit.map(r6));
        out["tir"] = json!(tir);
        out["refracted"] = refr_end.map_or(json!(null), |e| ends(p, e));
    }
    Ok(out)
}

/// Shadow of an opaque block on a screen, from a point source: rays grazing the block's edges.
fn shadow(d: &mut Doc, c: &mut Common, a: &RaysArgs, cols: [&str; 2]) -> Result<Value> {
    let (id, wid) = (c.id.clone(), c.wid.clone());
    let w = c.w.clone();
    let (xw, yh) = (w.x[1] - w.x[0], w.y[1] - w.y[0]);
    let ymid = (w.y[0] + w.y[1]) / 2.0;
    let src = a.source.unwrap_or([w.x[0] + 0.12 * xw, ymid]);
    let blk = a.block.unwrap_or([w.x[0] + 0.4 * xw, src[1] - 0.125 * yh, src[1] + 0.125 * yh]);
    let scx = a.screen_x.unwrap_or(w.x[0] + 0.78 * xw);
    let bw = a.block_width.unwrap_or(0.03 * xw);
    check_pos(bw, "block_width")?;
    if !blk.iter().all(|v| v.is_finite()) || blk[2] <= blk[1] {
        return Err(ToolError("block is [x, y_bottom, y_top] with y_top above y_bottom".into()));
    }
    if !(src[0] < blk[0] && blk[0] + bw < scx) {
        return Err(ToolError("order along x must be source < block < screen (block_width included)".into()));
    }
    let (s0, s1) = shadow_span(src[0], src[1], blk[0], blk[1], blk[2], scx);
    let k = (scx - src[0]) / (blk[0] - src[0]);
    need_inside(&w, &[src, [blk[0], blk[1]], [blk[0], blk[2]], [blk[0] + bw, blk[1]], [scx, s0], [scx, s1]], "the shadow figure")?;
    let (top, bot) = ([blk[0], blk[2]], [blk[0], blk[1]]);
    let (blk_id, scr, sh, reg, sid, slab, blab, scl) = (format!("{id}_block"), format!("{id}_screen"), format!("{id}_shadow"), format!("{id}_shadow_region"), format!("{id}_source"), format!("{id}_source_lbl"), format!("{id}_block_lbl"), format!("{id}_screen_lbl"));
    let shl = format!("{id}_shadow_lbl");
    for i in [&blk_id, &scr, &sh, &reg, &sid, &slab, &blab, &scl, &shl] {
        fresh_check(d, i)?;
    }
    put(d, json!({"id": blk_id, "label": "block", "type": "polygon", "on": wid, "closed": true, "color": C_GROUND, "width": 3, "fill": C_GROUND, "fill_opacity": 0.6,
        "points": [[n(blk[0]), n(blk[1])], [n(blk[0] + bw), n(blk[1])], [n(blk[0] + bw), n(blk[2])], [n(blk[0]), n(blk[2])]]}));
    put(d, seg_obj(&scr, &wid, p2(scx, w.y[0]), p2(scx, w.y[1]), C_TEXT, 5.0, false));
    put(d, json!({"id": sid, "label": "source", "type": "point", "on": wid, "x": n(src[0]), "y": n(src[1]), "radius": 11, "color": C_BODY}));
    put(d, text_obj(&slab, &wid, "source", p2(src[0], src[1] + 30.0 / w.sy), 22.0, C_BODY, "center"));
    put(d, text_obj(&blab, &wid, &format!("block, h = {} m", n(blk[2] - blk[1])), p2(blk[0] + bw / 2.0, blk[2] + 28.0 / w.sy), 22.0, C_TEXT, "center"));
    put(d, text_obj(&scl, &wid, "screen", p2(scx, w.y[0] + 0.05 * yh), 22.0, C_TEXT, "center"));
    for i in [&blk_id, &scr, &sid, &slab, &blab, &scl] {
        reveal(d, i, c.start, 0.8, i == &blk_id || i == &sid);
        c.created.push(i.clone());
    }
    let (t1, t2) = (format!("{id}_p1"), format!("{id}_p2"));
    let half = c.dur / 2.0;
    tween(d, &t1, 0.0, 1.0, c.t0, half)?;
    tween(d, &t2, 0.0, 1.0, c.t0 + half, half)?;
    let t_hit = c.t0 + half;
    let rays = [("up", top, [scx, s1]), ("down", bot, [scx, s0])];
    for (nm, edge, hit) in rays {
        let (a1, a2) = (format!("{id}_ray_{nm}1"), format!("{id}_ray_{nm}2"));
        fresh_check(d, &a1)?;
        fresh_check(d, &a2)?;
        put(d, anim_seg(&a1, &wid, src, edge, &t1, cols[0], 3.0));
        put(d, anim_seg(&a2, &wid, edge, hit, &t2, cols[0], 3.0));
        reveal(d, &a1, c.t0, 0.1, true);
        reveal(d, &a2, t_hit, 0.1, true);
        c.created.extend([a1, a2]);
    }
    put(d, json!({"id": reg, "label": "shadow region", "type": "polygon", "on": wid, "closed": true, "color": cols[1], "width": 0, "fill": cols[1], "fill_opacity": 0.3,
        "points": [[n(blk[0] + bw), n(blk[2])], [n(scx), n(s1)], [n(scx), n(s0)], [n(blk[0] + bw), n(blk[1])]]}));
    put(d, seg_obj(&sh, &wid, p2(scx, s0), p2(scx, s1), cols[1], 9.0, false));
    put(d, text_obj(&shl, &wid, &format!("shadow = {} m", n(r6(s1 - s0))), p2(scx + 18.0 / w.sx, (s0 + s1) / 2.0), 22.0, cols[1], "left"));
    for i in [&reg, &sh, &shl] {
        reveal(d, i, t_hit + half, 0.5, i == &reg);
        c.created.push(i.clone());
    }
    Ok(json!({"mode": "shadow", "shadow_height": r6(s1 - s0), "shadow_y": [r6(s0), r6(s1)], "block_height": r6(blk[2] - blk[1]), "magnification": r6(k),
        "distance_source_block": r6(blk[0] - src[0]), "distance_source_screen": r6(scx - src[0]), "source": src, "block": blk, "screen_x": scx,
        "upper_ray": {"from": src, "via": top, "to": [r6(scx), r6(s1)]}, "lower_ray": {"from": src, "via": bot, "to": [r6(scx), r6(s0)]}, "p1_tracker": t1, "p2_tracker": t2}))
}
