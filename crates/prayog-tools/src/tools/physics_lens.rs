//! Physics toolset: `phys_lens`. A thin lens (converging or diverging) or a spherical mirror (concave or convex) in a
//! world measured in centimetres, with the three principal rays traced to the image, the object and image arrows, the
//! focal points F and 2F and live readouts u, v, f, m. The maths lives in `crate::physics::lens`.
//!
//! Every drawn point is an expression of the tracker `<id>_u` (the object distance), so the `sweep` option only has to
//! tween that one tracker: the object, the rays and the image all follow. The numbers in the returned data are the same
//! expressions evaluated at the starting `u`, so what the tool reports is exactly what it draws.
use super::build::n;
use super::physics::*;
use super::physics_look::{auto_look, is_25d, put_plate};
use super::physics_rays::{dashed, f1, need_inside, p2};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::lens::{is_real, lens_image, mirror_image};
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use prayog_core::expr::Expr;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_lens", "physics", 2, "Geometric optics in a world measured in cm: a thin lens (`kind` lens) or a spherical mirror (`kind` mirror), the object arrow, the image arrow and the three principal rays (parallel, through the focus, through the centre / vertex), focal points F and 2F, and live readouts u, v, f, m. Cartesian sign convention, light travels left to right, the element sits at `at` (default world centre): the object is left of it so u < 0. Lens: 1/v - 1/u = 1/f, m = v/u, f > 0 converging, f < 0 diverging, v > 0 real. Mirror: 1/v + 1/u = 1/f_c with f_c = -f, m = -v/u; here f > 0 is concave, f < 0 convex (positive = converging for both), v < 0 (in front) is real, v > 0 (behind) virtual. Rays that only seem to come from a virtual image are dashed. `sweep` [u1, u2] slides the object so the image moves (it may not cross the focal point). The world axes are labelled in cm by this tool. Returns u, v, f, m, real, inverted, the image point and every ray's end points.", LensArgs, r#"{"id":"lens","kind":"lens","f":10,"u":-30}"#, phys_lens)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LensArgs {
    /// Id prefix (default `lens`); parts are `<id>_axis`, `<id>_elem`, `<id>_object`, `<id>_image`, `<id>_ray1`..`<id>_ray3` ...
    pub id: Option<String>,
    /// World id (default `world`). Its numbers are read as centimetres.
    pub world: Option<String>,
    /// `lens` (default) or `mirror`.
    pub kind: Option<String>,
    /// Focal length in cm, signed: positive converging (convex lens, concave mirror), negative diverging (concave lens, convex mirror). Default 10.
    pub f: Option<f64>,
    /// Object distance in cm, negative: the object is left of the lens / mirror (default -30). Not with `sweep`.
    pub u: Option<f64>,
    /// Object height in cm (default about 12% of the world height).
    pub object_height: Option<f64>,
    /// `[u1, u2]` in cm, both negative: the object slides from u1 to u2 and the image moves with it. The two must lie on the same side of the focal point.
    pub sweep: Option<[f64; 2]>,
    /// The lens / mirror position `[x, y]` in cm (default: the world's centre).
    pub at: Option<[f64; 2]>,
    /// Height of the drawn lens / mirror as a fraction of the world height, 0.2 to 0.95 (default 0.8). It always grows enough to meet every ray.
    pub size: Option<f64>,
    /// Seconds the tracing (and the sweep) lasts (default 4).
    pub duration: Option<f64>,
    /// Fade every object this tool created out over 0.45 s, ending when the motion ends (default false). The world is kept for later beats.
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline); the rays start 0.8 s later.
    pub start: Option<f64>,
    /// `2.5d` (default, inherits the world's `style`): a raised dark panel under the figure, glowing rays, lens and mirror, lit points. `flat` is the plain lines and dots.
    pub style: Option<String>,
}

type Pe = [String; 2];

struct Leg {
    a: Pe,
    b: Pe,
    dashed: bool,
}

fn q(x: f64) -> String {
    format!("({})", n(x))
}

fn ev(e: &str, tracker: &str, u: f64) -> Result<f64> {
    Expr::parse(e).and_then(|x| x.eval(&[(tracker, u)])).map_err(|m| ToolError(format!("internal expression `{e}`: {m}")))
}

fn add(d: &mut Doc, created: &mut Vec<String>, v: Value, start: f64, dur: f64, fade: bool) -> Result<()> {
    let id = v["id"].as_str().unwrap_or_default().to_string();
    fresh_check(d, &id)?;
    put(d, v);
    reveal(d, &id, start, dur, fade);
    created.push(id);
    Ok(())
}

fn phys_lens(s: &mut Session, a: LensArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "lens".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let kind = a.kind.clone().unwrap_or_else(|| "lens".into());
    if !["lens", "mirror"].contains(&kind.as_str()) {
        return Err(ToolError(format!("unknown kind `{kind}` (lens or mirror)")));
    }
    let mirror = kind == "mirror";
    let f = a.f.unwrap_or(10.0);
    if !f.is_finite() || f.abs() < 1e-9 {
        return Err(ToolError("f must be a non-zero number of cm (positive converging, negative diverging)".into()));
    }
    let (u1, u2) = match (a.u, a.sweep) {
        (Some(_), Some(_)) => return Err(ToolError("give `u` or `sweep`, not both".into())),
        (None, Some(sw)) => (sw[0], sw[1]),
        (Some(u), None) => (u, u),
        (None, None) => (-30.0, -30.0),
    };
    for u in [u1, u2] {
        if !u.is_finite() || u >= 0.0 {
            return Err(ToolError("object distance u must be negative (cm): the object is left of the lens / mirror".into()));
        }
        if (u + f).abs() < 1e-9 {
            return Err(ToolError(format!("u = {} cm is at the focal point: the image is at infinity", n(u))));
        }
    }
    if a.sweep.is_some() {
        if (u1 - u2).abs() < 1e-9 {
            return Err(ToolError("sweep needs two different distances".into()));
        }
        if (u1 + f) * (u2 + f) <= 0.0 {
            return Err(ToolError(format!("the sweep from {} to {} cm crosses the focal point (u = {} cm): the image would jump to infinity and change from real to virtual; sweep on one side of it", n(u1), n(u2), n(-f))));
        }
    }
    let size = a.size.unwrap_or(0.8);
    if !size.is_finite() || !(0.2..=0.95).contains(&size) {
        return Err(ToolError("size is the element height as a fraction of the world height, 0.2 to 0.95".into()));
    }
    let dur = a.duration.unwrap_or(4.0);
    check_pos(dur, "duration")?;
    if let Some(h) = a.object_height {
        check_pos(h, "object_height")?;
    }
    let image_of = |u: f64| if mirror { mirror_image(u, f) } else { lens_image(u, f) };
    let mut data = json!({});
    let mut created: Vec<String> = vec![];
    let mut warns: Vec<String> = vec![];
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let (xw, yh) = (w.x[1] - w.x[0], w.y[1] - w.y[0]);
        let at = a.at.unwrap_or([(w.x[0] + w.x[1]) / 2.0, (w.y[0] + w.y[1]) / 2.0]);
        let (cx, cy) = (at[0], at[1]);
        let h = a.object_height.unwrap_or(((0.12 * yh * 10.0).round() / 10.0).max(0.1));
        let start = default_start(d, a.start);
        let t0 = start + 0.8;
        let appear = (dur / 2.0).min(1.5);
        let t_end = t0 + dur;
        let ut = format!("{id}_u");
        for i in ["axis", "elem", "object", "image", "ray1", "ray2", "ray3", "readout_u"] {
            fresh_check(d, &format!("{id}_{i}"))?;
        }
        ensure_tracker(d, &ut, u1)?;
        // ---- expressions of the object distance
        let fu = format!("({}+{ut})", q(f));
        let v_e = if mirror { format!("(0-{ut}*{}/{fu})", q(f)) } else { format!("({ut}*{}/{fu})", q(f)) };
        let m_e = format!("({}/{fu})", q(f));
        // where the outgoing rays stop: near the world's far edge, on a 0.01 cm grid so the expressions stay exact
        let xe = if mirror { ((w.x[0] + 0.02 * xw) * 100.0).ceil() / 100.0 } else { ((w.x[1] - 0.02 * xw) * 100.0).floor() / 100.0 };
        let (px, py) = (format!("{}+{ut}", q(cx)), q(cy + h));
        let (ix, iy) = (format!("{}+{v_e}", q(cx)), format!("{}+{m_e}*{}", q(cy), q(h)));
        let y3 = format!("{}+{}*{}/{fu}", q(cy), q(h), q(f));
        let tip = |x: &str, y: &str| -> Pe { [x.to_string(), y.to_string()] };
        let (p_pt, i_pt) = (tip(&px, &py), tip(&ix, &iy));
        let at_x = |y: String| -> Pe { [q(cx), y] };
        let (real, inverted) = {
            let (v, m) = image_of(u1);
            (is_real(mirror, v), m < 0.0)
        };
        let far = |y: String| -> Pe { [n(xe), y] };
        // ---- the three principal rays: (name, colour, legs); the second leg leaves the lens / mirror
        let virt = !real;
        let (m1, m3) = (at_x(py.clone()), at_x(y3.clone()));
        let o_pt = at_x(q(cy));
        let e1y = format!("{}+{}+{}*{}/{}", q(cy), q(h), q(h), q(xe - cx), q(if mirror { f } else { -f }));
        let e2y = if mirror { format!("{}-{}*{}/{ut}", q(cy), q(h), q(xe - cx)) } else { format!("{}+{}/{ut}*{}", q(cy), q(h), q(xe - cx)) };
        let mut rays: Vec<(&str, &str, Vec<Leg>)> = vec![
            ("parallel", C_BODY, vec![Leg { a: p_pt.clone(), b: m1.clone(), dashed: false }, Leg { a: m1.clone(), b: far(e1y), dashed: false }]),
            ("focal", C_ACC, vec![Leg { a: p_pt.clone(), b: m3.clone(), dashed: false }, Leg { a: m3.clone(), b: far(y3.clone()), dashed: false }]),
            ("centre", C_VEL, vec![Leg { a: p_pt.clone(), b: o_pt.clone(), dashed: false }, Leg { a: o_pt.clone(), b: far(e2y), dashed: false }]),
        ];
        if virt {
            let starts = [m1.clone(), m3.clone(), o_pt.clone()];
            for (r, st) in rays.iter_mut().zip(starts) {
                r.2.push(Leg { a: st, b: i_pt.clone(), dashed: true });
            }
        }
        // ---- everything must fit in the world for every u of the picture
        let samples: Vec<f64> = if a.sweep.is_some() { (0..=40).map(|k| u1 + (u2 - u1) * k as f64 / 40.0).collect() } else { vec![u1] };
        let mut hm = h;
        let mut pts: Vec<[f64; 2]> = vec![];
        for &u in &samples {
            let m = image_of(u).1;
            hm = hm.max((m * h).abs());
            for r in &rays {
                for l in &r.2 {
                    for e in [&l.a, &l.b] {
                        pts.push([ev(&e[0], &ut, u)?, ev(&e[1], &ut, u)?]);
                    }
                }
            }
            pts.push([ev(&ix, &ut, u)?, ev(&iy, &ut, u)?]);
        }
        need_inside(&w, &pts, "the lens figure")?;
        let hh = (size * yh / 2.0).max(1.15 * hm);
        need_inside(&w, &[[cx, cy + hh], [cx, cy - hh]], "the lens / mirror")?;
        // ---- scenery: principal axis, the lens / mirror, F and 2F
        let mut cr = vec![];
        let look = is_25d(&w, &a.style)?;
        if look {
            put_plate(d, &format!("plate_{id}"), &wid, &w, start, &mut cr)?;
        }
        add(d, &mut cr, dashed(seg_obj(&format!("{id}_axis"), &wid, p2(w.x[0], cy), p2(w.x[1], cy), C_MUTED, 2.0, false)), start, 0.8, false)?;
        let elem = format!("{id}_elem");
        add(d, &mut cr, seg_obj(&elem, &wid, p2(cx, cy - hh), p2(cx, cy + hh), if mirror { C_TEXT } else { C_VEL }, if mirror { 6.0 } else { 5.0 }, false), start, 0.8, false)?;
        if mirror {
            for k in 0..7 {
                let y = cy - hh + 2.0 * hh * (k as f64 + 0.5) / 7.0;
                add(d, &mut cr, seg_obj(&format!("{id}_hatch{k}"), &wid, p2(cx, y), p2(cx + 16.0 / w.sx, y - 16.0 / w.sy), C_MUTED, 2.0, false), start, 0.8, false)?;
            }
        } else {
            // converging: arrow heads point outwards; diverging: inwards
            let a_len = 0.12 * hh;
            for (k, sgn) in [1.0, -1.0].into_iter().enumerate() {
                let (from, to) = if f > 0.0 { (cy + sgn * (hh - a_len), cy + sgn * hh) } else { (cy + sgn * (hh + a_len), cy + sgn * hh) };
                add(d, &mut cr, seg_obj(&format!("{id}_head{k}"), &wid, p2(cx, from), p2(cx, to), C_VEL, 5.0, true), start, 0.8, false)?;
            }
        }
        let name = match (mirror, f > 0.0) {
            (false, true) => "converging lens",
            (false, false) => "diverging lens",
            (true, true) => "concave mirror",
            (true, false) => "convex mirror",
        };
        add(d, &mut cr, text_obj(&format!("{id}_name"), &wid, &format!("{name}, f = {} cm", n(f)), p2(cx + 18.0 / w.sx, cy + hh + 26.0 / w.sy), 22.0, C_TEXT, "left"), start, 0.8, false)?;
        // the title starts just right of the element: centred on it, it ran into the y axis' top tick label
        // x tick labels move to the bottom edge of the figure: under the axis they sat on the rays that run below it
        let xstep = d.objects_mut().iter().find(|o| o["id"] == wid.as_str()).and_then(|o| o["x_range"][2].as_f64()).filter(|s| *s > 0.0);
        if let Some(st) = xstep {
            if let Some(o) = d.objects_mut().iter_mut().find(|o| o["id"] == wid.as_str() && o["show_x_axis"] != false) {
                o["show_x_axis"] = json!(false);
                o["phys_ticks"] = json!("floor");
                let mut ticks = vec![];
                let mut v = (w.x[0] / st).ceil() * st;
                while v <= w.x[1] + 1e-9 {
                    // none at the element itself: its label would sit on the element and the y axis
                    if (v - cx).abs() > 1e-6 {
                        ticks.push((v, n(v)));
                    }
                    v += st;
                }
                let px = crate::tools::look25::Px { sx: w.sx, sy: w.sy };
                for o in crate::tools::look25::floor_ticks(&format!("{id}_xt"), &wid, px, w.y[0], &ticks) {
                    let oid = o["id"].as_str().unwrap_or_default().to_string();
                    fresh_check(d, &oid)?;
                    put(d, o);
                    reveal(d, &oid, start + 0.2, 0.6, false);
                    cr.push(oid);
                }
            }
        }
        // focal points: a lens has F on both sides, a mirror one F (and its centre of curvature 2F) on one side
        let side: Vec<f64> = if mirror { vec![-f] } else { vec![f, -f] };
        for (k, fx) in side.iter().enumerate() {
            for (j, mult) in [1.0, 2.0].into_iter().enumerate() {
                let x = cx + fx * mult;
                if !(w.x[0]..=w.x[1]).contains(&x) {
                    continue;
                }
                let pid = format!("{id}_f{k}_{j}");
                add(d, &mut cr, json!({"id": pid, "label": if j == 0 { "focal point" } else { "twice the focal length" }, "type": "point", "on": wid, "x": n(x), "y": n(cy), "radius": 6, "color": C_MUTED}), start, 0.8, true)?;
                // the axis tick labels sit just below the axis: F / 2F go below them on the object side (left), above the axis on the right, where the rays run underneath
                // `{2}F` is a template that renders as `2F`: a bare "2F" would trip the missing-units lint
                let txt = if j == 0 { "F".to_string() } else { "{2}F".to_string() };
                add(d, &mut cr, text_obj(&format!("{id}_f{k}_{j}_lbl"), &wid, &txt, p2(x, cy + if *fx < 0.0 { -74.0 } else { 26.0 } / w.sy), 22.0, C_MUTED, "center"), start, 0.8, false)?;
            }
        }
        // ---- the object arrow and its label
        add(d, &mut cr, seg_obj(&format!("{id}_object"), &wid, [px.clone(), q(cy)], [px.clone(), py.clone()], C_FORCE, 6.0, true), start, 0.8, false)?;
        add(d, &mut cr, text_obj(&format!("{id}_object_lbl"), &wid, "object", [px.clone(), format!("{}+{}", q(cy + h), n(26.0 / w.sy))], 22.0, C_FORCE, "center"), start, 0.8, false)?;
        // ---- rays, one after the other
        for (k, (nm, col, legs)) in rays.iter().enumerate() {
            let tk = t0 + appear * k as f64 / 3.0;
            for (j, l) in legs.iter().enumerate() {
                let mut o = seg_obj(&format!("{id}_ray{}{}", k + 1, ["", "b", "v"][j]), &wid, l.a.clone(), l.b.clone(), col, if l.dashed { 2.0 } else { 3.0 }, false);
                o["label"] = json!(format!("{nm} ray"));
                if l.dashed {
                    o = dashed(o);
                }
                add(d, &mut cr, o, tk + 0.3 * j as f64, 0.4, true)?;
            }
        }
        // ---- the image
        let ti = t0 + appear;
        let sgn = if m_sign(image_of(u1).1) { -1.0 } else { 1.0 };
        let mut img = seg_obj(&format!("{id}_image"), &wid, [ix.clone(), q(cy)], i_pt.clone(), C_NET, 6.0, true);
        if virt {
            img = dashed(img);
        }
        add(d, &mut cr, img, ti, 0.5, true)?;
        let ilabel = format!("{} image", if real { "real" } else { "virtual" });
        // where the label goes: the first spot (at the final picture) clear of every ray, the image arrow and the other labels; the
        // default is just beyond the image tip, but the rays converge there and the F / 2F labels sit below the axis
        let (lsz, lw) = ((22.0 * LABEL_SCALE).round(), prayog_core::text::text_width(&ilabel, (22.0 * LABEL_SCALE).round() as f32) as f64);
        let (tipx, tipy) = (ev(&ix, &ut, u1)?, ev(&iy, &ut, u1)?);
        // the image arrow, the object arrow, the principal axis and the element
        let mut segs: Vec<[f64; 4]> = vec![[tipx, cy, tipx, tipy], [ev(&px, &ut, u1)?, cy, ev(&px, &ut, u1)?, cy + h], [w.x[0], cy, w.x[1], cy], [cx, cy - hh, cx, cy + hh]];
        for r in &rays {
            for l in &r.2 {
                segs.push([ev(&l.a[0], &ut, u1)?, ev(&l.a[1], &ut, u1)?, ev(&l.b[0], &ut, u1)?, ev(&l.b[1], &ut, u1)?]);
            }
        }
        // text boxes [x0, y0, x1, y1] in world units for a label anchored at (x, y)
        let tbox = |x: f64, y: f64, wpx: f64, al: &str| -> [f64; 4] {
            let (x0, x1) = match al {
                "left" => (x, x + wpx / w.sx),
                "right" => (x - wpx / w.sx, x),
                _ => (x - wpx / 2.0 / w.sx, x + wpx / 2.0 / w.sx),
            };
            [x0 - 6.0 / w.sx, y - (0.2 * lsz + 6.0) / w.sy, x1 + 6.0 / w.sx, y + (0.9 * lsz + 6.0) / w.sy]
        };
        let mut others: Vec<[f64; 4]> = vec![
            tbox(ev(&px, &ut, u1)?, cy + h + 26.0 / w.sy, prayog_core::text::text_width("object", lsz as f32) as f64, "center"),
            // readouts (top left) and the title (top, right of the element)
            [w.x[0], w.y[1] - 140.0 / w.sy, w.x[0] + 340.0 / w.sx, w.y[1]],
            [cx, w.y[1] - 44.0 / w.sy, w.x[1], w.y[1]],
            // tick labels along the bottom edge
            [w.x[0], w.y[0], w.x[1], w.y[0] + 40.0 / w.sy],
        ];
        for fx in &side {
            for mult in [1.0, 2.0] {
                let x = cx + fx * mult;
                others.push(tbox(x, cy + if *fx < 0.0 { -74.0 } else { 26.0 } / w.sy, 2.0 * lsz, "center"));
                others.push([x - 9.0 / w.sx, cy - 9.0 / w.sy, x + 9.0 / w.sx, cy + 9.0 / w.sy]);
            }
        }
        let hits = |b: [f64; 4]| -> bool {
            others.iter().any(|o| b[0] < o[2] && o[0] < b[2] && b[1] < o[3] && o[1] < b[3])
                || segs.iter().any(|g| (0..=120).any(|k| {
                    let t = k as f64 / 120.0;
                    let (x, y) = (g[0] + (g[2] - g[0]) * t, g[1] + (g[3] - g[1]) * t);
                    x > b[0] && x < b[2] && y > b[1] && y < b[3]
                }))
                || b[0] < w.x[0] || b[2] > w.x[1] || b[1] < w.y[0] || b[3] > w.y[1]
        };
        let dflt = sgn * if mirror { 26.0 } else { 44.0 };
        let mut spot = ("center", 0.0, dflt);
        'find: for dy in [dflt, -dflt, 2.0 * dflt, -2.0 * dflt, 3.0 * dflt, -3.0 * dflt, 4.5 * dflt, -4.5 * dflt] {
            for (al, dx) in [("center", 0.0), ("left", 16.0), ("right", -16.0), ("left", 60.0), ("right", -60.0)] {
                if !hits(tbox(tipx + dx / w.sx, tipy + dy / w.sy, lw, al)) {
                    spot = (al, dx, dy);
                    break 'find;
                }
            }
        }
        add(d, &mut cr, text_obj(&format!("{id}_image_lbl"), &wid, &ilabel, [format!("{}+{}", ix, n(spot.1 / w.sx)), format!("{}+{m_e}*{}+{}", q(cy), q(h), n(spot.2 / w.sy))], 22.0, C_NET, spot.0), ti, 0.5, true)?;
        // ---- readouts (live: they read the tracker)
        let (rx, mut ry) = (w.x[0] + 12.0 / w.sx, w.y[1] - 22.0 / w.sy);
        let lines: Vec<(&str, String, &str)> = vec![
            ("readout_u", format!("u = {{{ut}:.1f}} cm"), C_FORCE),
            ("readout_v", format!("v = {{{v_e}:.1f}} cm"), C_NET),
            ("readout_f", format!("f = {} cm", n(f)), C_VEL),
            ("readout_m", format!("m = {{{m_e}:.2f}}, {}, {}", if real { "real" } else { "virtual" }, if inverted { "inverted" } else { "upright" }), C_TEXT),
        ];
        for (nm, text, col) in lines {
            crate::tools::text::check_template(d, &text).map_err(|e| ToolError(format!("internal readout template: {}", e.0)))?;
            add(d, &mut cr, text_obj(&format!("{id}_{nm}"), &wid, &text, p2(rx, ry), 22.0, col, "left"), start, 0.8, false)?;
            ry -= 28.0 / w.sy;
        }
        // ---- the sweep
        if a.sweep.is_some() {
            tween(d, &ut, u1, u2, t0 + appear, (dur - appear).max(0.1))?;
        }
        // ---- cm on the world's own axis labels and scale bar
        let mut retitled = vec![];
        for (oid, from) in [(format!("{wid}_xlab"), "(m)"), (format!("{wid}_ylab"), "(m)"), (format!("{wid}_scale_lbl"), " m")] {
            if let Some(o) = d.objects_mut().iter_mut().find(|o| o["id"] == oid.as_str()) {
                if let Some(t) = o["text"].as_str().filter(|t| t.ends_with(from)).map(|t| format!("{}{}", &t[..t.len() - from.len()], if from == " m" { " cm" } else { "(cm)" })) {
                    o["text"] = json!(t);
                    retitled.push(oid);
                }
            }
        }
        if retitled.is_empty() && !d.objects_mut().iter().any(|o| o["id"] == format!("{wid}_xlab").as_str()) {
            // the world has no axis labels of its own: give the cm units here
            add(d, &mut cr, text_obj(&format!("{id}_xlab"), &wid, "x (cm)", p2(w.x[1], w.y[0] + 24.0 / w.sy), 20.0, C_MUTED, "right"), start, 0.8, false)?;
            add(d, &mut cr, text_obj(&format!("{id}_ylab"), &wid, "y (cm)", p2(w.x[0] + 0.015 * xw, w.y[1] - 0.04 * yh), 20.0, C_MUTED, "left"), start, 0.8, false)?;
        } else if !retitled.is_empty() {
            warns.push(format!("the world's axis labels now read cm: {}", retitled.join(", ")));
        }
        // ---- data: the same expressions at the starting u
        let num = |p: &Pe| -> Result<[f64; 2]> { Ok([r6(ev(&p[0], &ut, u1)?), r6(ev(&p[1], &ut, u1)?)]) };
        let mut rd = vec![];
        for (nm, _, legs) in &rays {
            let mut ls = vec![];
            for l in legs {
                ls.push(json!({"from": num(&l.a)?, "to": num(&l.b)?, "dashed": l.dashed}));
            }
            rd.push(json!({"name": nm, "legs": ls, "incoming": ls[0], "outgoing": ls[1]}));
        }
        let (v1, m1v) = image_of(u1);
        data = json!({"kind": kind, "f": f, "u": u1, "v": r6(v1), "m": r6(m1v), "real": real, "virtual": !real, "inverted": inverted, "upright": !inverted,
            "object_height": h, "image_height": r6(m1v * h), "centre": [cx, cy], "object": num(&p_pt)?, "image": num(&i_pt)?, "rays": rd, "u_tracker": ut,
            "sweep": a.sweep, "units": "cm", "start": start, "motion_starts": r3(t0), "motion_end": r3(t_end), "end": r3(t_end)});
        if let Some(sw) = a.sweep {
            data["v_end"] = json!(r6(image_of(sw[1]).0));
            data["m_end"] = json!(r6(image_of(sw[1]).1));
        }
        if look {
            auto_look(d, &cr, &[]);
        }
        created = cr;
        if a.fade_out.unwrap_or(false) {
            let fo = fade_created(d, &created, &wid, t_end);
            data["fade_out_at"] = json!(fo);
            data["chain_start"] = json!(r3(fo + 0.15));
        }
        Ok(())
    })?;
    let summary = format!(
        "{kind} `{id}`: f = {} cm, u = {} cm gives v = {} cm, m = {} ({}, {})",
        n(f),
        n(u1),
        f1(data["v"].as_f64().unwrap_or(0.0)),
        n(r4(data["m"].as_f64().unwrap_or(0.0))),
        if data["real"] == true { "real" } else { "virtual" },
        if data["inverted"] == true { "inverted" } else { "upright" }
    );
    Ok(Outcome::new(summary).created(created).warnings(warns).data(data))
}

fn m_sign(m: f64) -> bool {
    m < 0.0
}
