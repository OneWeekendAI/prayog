//! Physics toolset, part 6: `phys_orbit`. A body orbiting a fixed central mass. The motion is integrated with RK4
//! (energy and angular momentum are checked) and shown through the eccentric anomaly E: the body sits at
//! `a (cos E - e), b sin E` from the focus, and the tracker E follows keyframes read off the RK4 trace, so the
//! timing (fast at perihelion, slow at aphelion) is the simulation's, the path is the exact ellipse.
use super::build::n;
use super::look25;
use super::physics::*;
use super::physics_look::{is_25d, put_halo, sphere_body};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::{integrate, interp};
use crate::registry::ToolDef;
use crate::session::Session;
use crate::tool;
use crate::types::Coord;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

const PI: f64 = std::f64::consts::PI;

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_orbit", "physics", 2, "A body orbiting a fixed central mass (RK4 two-body): ellipse of semi-major axis a and eccentricity e, a growing trail, optional equal-area wedges (equal times sweep equal areas). Units are metres and seconds with GM in m^3/s^2 (default 4*pi^2, so T = a^1.5). Returns the measured period, Kepler's T = 2*pi*sqrt(a^3/GM), T^2/a^3, energy drift and wedge areas.", OrbitArgs, r#"{"id":"orbit","a":3,"e":0.5,"orbits":2,"wedges":3}"#, phys_orbit)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OrbitArgs {
    /// Id of the orbiting body (default `orbit`); parts are `<id>_sun`, `<id>_path`, `<id>_trail`, `<id>_w1` ...
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// Semi-major axis in metres (`kepler` and `two_body`; for `two_body` the relative orbit's).
    pub a: Option<f64>,
    /// Eccentricity: 0 (circle) to 0.97 for `kepler`, below 1 for `two_body`.
    pub e: Option<f64>,
    /// `kepler` (default: one body about a fixed sun), `escape` (tangential launch from r0 at speed f * v_esc: ellipse, parabola or hyperbola) or `two_body` (masses m1, m2 about their common centre of mass).
    pub mode: Option<String>,
    /// `escape`: launch speed as a fraction of the escape speed (give `f` or `v`).
    pub f: Option<f64>,
    /// `escape`: launch speed in m/s.
    pub v: Option<f64>,
    /// `escape`: launch radius in metres (default 2).
    pub r0: Option<f64>,
    /// `escape`: also draw faint ghost orbits at 0.8 and 1.2 times the escape speed, for comparison (default false).
    pub ghosts: Option<bool>,
    /// `two_body`: mass of body 1 (the id body).
    pub m1: Option<f64>,
    /// `two_body`: mass of body 2.
    pub m2: Option<f64>,
    /// `two_body`: gravitational constant (default 4*pi^2 / (m1 + m2), so T = a^1.5).
    pub g: Option<f64>,
    /// GM of the central mass in m^3/s^2 (default 4*pi^2, so the period in seconds is a^1.5).
    pub gm: Option<f64>,
    /// Orbits to play (default 2).
    pub orbits: Option<f64>,
    /// Equal-time wedges swept from the sun (0 to 4, default 0). Each lasts a quarter of its share of the period.
    pub wedges: Option<usize>,
    /// Position of the focus (the sun) `[x, y]` in metres (default: the ellipse is centred in the world).
    pub sun: Option<[f64; 2]>,
    /// Playback seconds per physical second (default: one orbit lasts 4 s).
    pub time_scale: Option<f64>,
    /// Seconds the motion lasts on screen; sets the playback speed, so it replaces `time_scale` (give one of the two).
    pub duration: Option<f64>,
    /// Fade every object this tool created out over 0.45 s, ending when the motion ends (default false). The world is kept for later beats.
    pub fade_out: Option<bool>,
    /// RK4 steps per orbit (default 6000).
    pub steps_per_orbit: Option<usize>,
    /// Keyframes of the body's motion per orbit (default 120).
    pub keyframes: Option<usize>,
    /// Growing trail behind the body (default true).
    pub trail: Option<bool>,
    /// Body diameter in metres (default 4% of the world's width).
    pub size: Option<f64>,
    /// Hide the world's axes and tick labels (default false).
    pub hide_axes: Option<bool>,
    /// Draw a velocity arrow on the planet, length proportional to its speed (default: true when hide_axes).
    pub velocity_arrow: Option<bool>,
    /// Static perihelion / aphelion labels with the speeds there (default: true when hide_axes).
    pub marks: Option<bool>,
    /// Reveal time (default: end of the timeline); the motion starts 0.8 s later.
    pub start: Option<f64>,
    /// `2.5d` (default, inherits the world's `style`): a glowing sun, a shaded sphere planet, a glowing orbit path and trail over a faint orbital-plane disc. `flat` is the plain dots and lines.
    pub style: Option<String>,
}

/// Gradient and glow of the sun disc.
fn set_sun_look(d: &mut crate::session::Doc, id: &str) {
    super::physics_look::set_style(d, id, json!({"gradient": {"kind": "radial", "stops": ["#fff6c8", "#ffcf4a", "#e8801a"]}, "shadow": {"dx": 0, "dy": 0, "blur": 26, "color": "#ffb347", "opacity": 0.9}}));
}

fn shoelace(p: &[[f64; 2]]) -> f64 {
    let mut a = 0.0;
    for i in 0..p.len() {
        let (u, v) = (p[i], p[(i + 1) % p.len()]);
        a += u[0] * v[1] - v[0] * u[1];
    }
    a.abs() / 2.0
}

fn phys_orbit(s: &mut Session, a: OrbitArgs) -> Result<Outcome> {
    match a.mode.as_deref().unwrap_or("kepler") {
        "kepler" => {}
        "escape" => return super::physics_gravity::escape(s, a),
        "two_body" => return super::physics_gravity::two_body(s, a),
        o => return Err(ToolError(format!("mode `{o}` is not one of kepler, escape, two_body"))),
    }
    let id = a.id.clone().unwrap_or_else(|| "orbit".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let a_in = a.a.ok_or_else(|| ToolError("a (semi-major axis) is required".into()))?;
    let e_in = a.e.ok_or_else(|| ToolError("e (eccentricity) is required".into()))?;
    check_pos(a_in, "a")?;
    if !(0.0..=0.97).contains(&e_in) || !e_in.is_finite() {
        return Err(ToolError("e (eccentricity) must be between 0 and 0.97 (below 1: a bound orbit)".into()));
    }
    let gm = a.gm.unwrap_or(4.0 * PI * PI);
    check_pos(gm, "gm")?;
    let orbits = a.orbits.unwrap_or(2.0);
    check_pos(orbits, "orbits")?;
    let nw = a.wedges.unwrap_or(0);
    if nw > 4 {
        return Err(ToolError("wedges is 0 to 4".into()));
    }
    let (sa, se) = (a_in, e_in);
    // finer RK4 steps for very eccentric orbits (the pass through perihelion is fast); unchanged for e <= 0.9
    let refine = if se > 0.9 { (0.1 / (1.0 - se)).powf(1.5) } else { 1.0 };
    let spo = ((a.steps_per_orbit.unwrap_or(6000).clamp(200, 200_000) as f64) * refine).ceil() as usize;
    let kpo = a.keyframes.unwrap_or(120).clamp(24, 600);
    let sb = sa * (1.0 - se * se).sqrt();
    let t_kepler = 2.0 * PI * (sa * sa * sa / gm).sqrt();
    check_duration(a.duration, a.time_scale)?;
    let slow_arg = a.time_scale.unwrap_or(4.0 / t_kepler);
    check_pos(slow_arg, "time_scale")?;
    // ---- RK4 two-body from perihelion
    let (rp, vp) = (sa * (1.0 - se), (gm * (1.0 + se) / (sa * (1.0 - se))).sqrt());
    // always integrate at least one full orbit: the period is measured from it
    let run_orbits = orbits.max(1.0);
    let total = run_orbits * t_kepler * 1.002;
    let steps = ((total / t_kepler) * spo as f64).ceil() as usize;
    let tr = integrate(
        &|_, y| {
            let r3 = (y[0] * y[0] + y[1] * y[1]).powf(1.5);
            vec![y[2], y[3], -gm * y[0] / r3, -gm * y[1] / r3]
        },
        &[rp, 0.0, 0.0, vp],
        0.0,
        total,
        steps,
    );
    let en = |y: &[f64]| 0.5 * (y[2] * y[2] + y[3] * y[3]) - gm / (y[0] * y[0] + y[1] * y[1]).sqrt();
    let lz = |y: &[f64]| y[0] * y[3] - y[1] * y[2];
    let (e0, l0) = (en(&tr[0].1), lz(&tr[0].1));
    let drift = tr.iter().map(|r| ((en(&r.1) - e0) / e0).abs()).fold(0.0, f64::max);
    let l_drift = tr.iter().map(|r| ((lz(&r.1) - l0) / l0).abs()).fold(0.0, f64::max);
    // eccentric anomaly along the trace, unwrapped (monotonic increasing)
    let mut ea: Vec<(f64, f64)> = Vec::with_capacity(tr.len());
    let (mut prev, mut turns) = (0.0f64, 0.0f64);
    let mut ellipse_err = 0.0f64;
    for (t, y) in &tr {
        let raw = (y[1] / sb).atan2(y[0] / sa + se);
        let mut e_un = raw + turns;
        if e_un < prev - PI {
            turns += 2.0 * PI;
            e_un += 2.0 * PI;
        }
        prev = e_un;
        ea.push((*t, e_un));
        let (ex, ey) = (sa * (raw.cos() - se), sb * raw.sin());
        ellipse_err = ellipse_err.max((ex - y[0]).hypot(ey - y[1]) / sa);
    }
    if ea.last().map_or(0.0, |l| l.1) < run_orbits * 2.0 * PI {
        return Err(ToolError("the RK4 run did not complete the requested orbits (raise steps_per_orbit)".into()));
    }
    let te: Vec<(f64, f64)> = ea.iter().map(|(t, e)| (*e, *t)).collect(); // time as a function of E
    let period = interp(&te, 2.0 * PI);
    let mut created = vec![];
    let mut data = json!({});
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let centre = [(w.x[0] + w.x[1]) / 2.0, (w.y[0] + w.y[1]) / 2.0];
        let sun = a.sun.unwrap_or([centre[0] + sa * se, centre[1]]);
        let (xl, xr) = (sun[0] - sa * (1.0 + se), sun[0] + sa * (1.0 - se));
        let _ = (xl, xr);
        let (lo_x, hi_x) = (sun[0] - sa * (1.0 + se), sun[0] + sa * (1.0 - se));
        if lo_x < w.x[0] || hi_x > w.x[1] || sun[1] - sb < w.y[0] || sun[1] + sb > w.y[1] {
            return Err(ToolError(format!("the orbit does not fit in the world: it covers x {}..{} m, y {}..{} m (enlarge the world, or move/shrink the orbit)", n(lo_x), n(hi_x), n(sun[1] - sb), n(sun[1] + sb))));
        }
        if a.hide_axes.unwrap_or(false) {
            d.objects_mut().iter_mut().filter(|o| o["id"] == wid.as_str()).for_each(|o| o["show"] = json!(false));
        }
        let look = is_25d(&w, &a.style)?;
        let start = default_start(d, a.start);
        let t0 = start + 0.8;
        // an orbit that starts with the scene (t = 0) shows its whole picture on the first frame
        let ro = |x: f64| if start <= 1e-9 { 0.0 } else { x };
        let et = format!("{id}_E");
        ensure_tracker(d, &et, 0.0)?;
        let (fx, fy) = (n(sun[0]), n(sun[1]));
        let (xe, ye) = (format!("({fx})+({})*(cos({et})-({}))", n(sa), n(se)), format!("({fy})+({})*sin({et})", n(sb)));
        // sun, faint full ellipse
        let (sid, sl, pid) = (format!("{id}_sun"), format!("{id}_sun_lbl"), format!("{id}_path"));
        for i in [&sid, &sl, &pid] {
            fresh_check(d, i)?;
        }
        let mut glow_ids = vec![];
        if look {
            // behind everything: the orbital plane as a faint lit disc, a halo around the sun and a glow along the path
            let (pl, hl, gl) = (format!("{id}_plane"), format!("{id}_sun_glow"), format!("{id}_path_glow"));
            fresh_check(d, &gl)?;
            let pts: Vec<(f64, f64)> = (0..64).map(|i| std::f64::consts::TAU * i as f64 / 64.0).map(|t| (sun[0] + sa * (t.cos() - se), sun[1] + sb * t.sin())).collect();
            let st = json!({"gradient": {"kind": "radial", "stops": [look25::rgba("#ffcf4a", 0.16), look25::rgba(look25::COOL_ACC, 0.07), look25::rgba(look25::COOL_ACC, 0.0)]}});
            fresh_check(d, &pl)?;
            look25::put_all(d, vec![look25::poly(&pl, "orbital plane", &wid, &pts, look25::COOL_ACC, 1.0, st)])?;
            put_halo(d, &hl, &wid, &w, sun[0], sun[1], 70.0, "#ffb347", 0.55)?;
            put(d, json!({"id": gl, "label": "orbit glow", "type": "parametric", "on": wid, "x": format!("({fx})+({})*(cos(s)-({}))", n(sa), n(se)), "y": format!("({fy})+({})*sin(s)", n(sb)),
                "s_range": [0, std::f64::consts::TAU], "color": look25::COOL_ACC, "width": 9, "opacity": "0.16"}));
            glow_ids = vec![pl, hl, gl];
        }
        let sun_col = if look { "#ffcf4a" } else { C_BODY };
        put(d, json!({"id": sid, "label": "sun", "type": "point", "on": wid, "x": fx, "y": fy, "radius": if look { 17 } else { 14 }, "color": sun_col}));
        if look {
            set_sun_look(d, &sid);
        }
        // a very eccentric ellipse is thin at the focus: lift the label clear of the curve (semi-latus rectum) instead of sitting on it
        let lift = if se > 0.8 { sa * (1.0 - se * se) } else { 0.0 };
        put(d, text_obj(&sl, &wid, "Sun", [fx.clone(), n(sun[1] + lift + 24.0 / w.sy)], 20.0, C_MUTED, "center"));
        put(d, json!({"id": pid, "label": "orbit", "type": "parametric", "on": wid, "x": format!("({fx})+({})*(cos(s)-({}))", n(sa), n(se)), "y": format!("({fy})+({})*sin(s)", n(sb)),
            "s_range": [0, std::f64::consts::TAU], "color": C_MUTED, "width": 2, "dash": [8, 6]}));
        for g in &glow_ids {
            reveal(d, g, start, 0.6, g != &glow_ids[2]);
        }
        created.extend(glow_ids.clone());
        reveal(d, &sid, start, 0.5, true);
        reveal(d, &sl, start, 0.5, false);
        reveal(d, &pid, start + ro(0.2), 0.8, false);
        created.extend([sid, sl, pid]);
        if a.trail.unwrap_or(true) {
            let tid = format!("{id}_trail");
            fresh_check(d, &tid)?;
            put(d, json!({"id": tid, "label": "trail", "type": "parametric", "on": wid, "x": format!("({fx})+({})*(cos(s)-({}))", n(sa), n(se)), "y": format!("({fy})+({})*sin(s)", n(sb)),
                "s_range": [0, et], "color": if look { look25::COOL_ACC } else { C_MUTED }, "width": 3}));
            reveal(d, &tid, start + ro(0.6), 0.3, true);
            if look {
                let tg = format!("{id}_trail_glow");
                fresh_check(d, &tg)?;
                put(d, json!({"id": tg, "label": "trail glow", "type": "parametric", "on": wid, "x": format!("({fx})+({})*(cos(s)-({}))", n(sa), n(se)), "y": format!("({fy})+({})*sin(s)", n(sb)),
                    "s_range": [0, et], "color": look25::COOL_ACC, "width": 9, "opacity": "0.28"}));
                reveal(d, &tg, start + ro(0.6), 0.3, true);
                created.push(tg);
            }
            created.push(tid);
        }
        let size = a.size.unwrap_or(if look { 0.045 } else { 0.028 } * (w.x[1] - w.x[0]));
        let body_col = if look { "#4aa3ff" } else { C_TEXT };
        super::physics::make_body(d, &super::physics::BodyArgs { id: id.clone(), kind: Some("ball".into()), world: Some(wid.clone()), x: Some(Coord::Expr(xe.clone())), y: Some(Coord::Expr(ye.clone())), size: Some(size), label: None, color: Some(body_col.into()), start: Some(start + ro(0.3)), reveal: Some(true), style: look.then(|| "none".to_string()) })?;
        if look {
            sphere_body(d, &id, &wid, &w, (size * w.sx / 2.0).clamp(5.0, 60.0), body_col)?;
        }
        created.push(id.clone());
        // velocity arrow (length proportional to speed) and static speed marks at perihelion / aphelion
        let nmean = (gm / (sa * sa * sa)).sqrt();
        let (v_peri, v_aph) = (vp, (gm * (1.0 - se) / (sa * (1.0 + se))).sqrt());
        if a.velocity_arrow.unwrap_or(a.hide_axes.unwrap_or(false)) {
            let vid = format!("{id}_v");
            let den = format!("(1-({})*cos({et}))", n(se));
            let (vxe, vye) = (format!("-({})*sin({et})/{den}", n(sa * nmean)), format!("({})*cos({et})/{den}", n(sb * nmean)));
            let translate = body_translate(d, &id)?;
            let clear = body_half_extent(d, &id, &w);
            build_vector(d, &VecSpec { id: vid.clone(), world: wid.clone(), translate, vx: vxe, vy: vye, color: C_VEL.to_string(), label: "v".into(), scale: 0.6 * sa / v_peri, components: false, start: start + ro(0.6), until: None, clear })?;
            created.push(vid);
        }
        if a.marks.unwrap_or(a.hide_axes.unwrap_or(false) && se > 0.0) {
            let fmtv = |v: f64| format!("{}", (v * 100.0).round() / 100.0);
            let (pl, al) = (format!("{id}_peri"), format!("{id}_aph"));
            fresh_check(d, &pl)?;
            fresh_check(d, &al)?;
            let (px, ax) = (sun[0] + sa * (1.0 - se), sun[0] - sa * (1.0 + se));
            for (pt, x) in [(format!("{id}_peri_pt"), px), (format!("{id}_aph_pt"), ax)] {
                fresh_check(d, &pt)?;
                put(d, json!({"id": pt, "label": "apsis", "type": "point", "on": wid, "x": n(x), "y": n(sun[1]), "radius": 4, "color": C_FORCE}));
                reveal(d, &pt, start + ro(0.8), 0.5, true);
                created.push(pt);
            }
            // two-line labels beside their apsis point, outside the ellipse: aphelion to the left of its point, perihelion to the right
            let (tp, ta) = (format!("{} m/s", fmtv(v_peri)), format!("{} m/s", fmtv(v_aph)));
            // the velocity arrow leaves each apsis point along the orbit, so the labels sit just below the point's level; when the world has no room
            // beside the point (very eccentric orbits) they move below / above it, pushed in from the world edge
            let (gx, gy) = (22.0 / w.sx, 15.0 / w.sy);
            let wide = |t: &str| t.chars().count() as f64 * 0.6 * (22.0 * LABEL_SCALE).round() / 100.0;
            let (plv, alv) = (format!("{id}_peri_v"), format!("{id}_aph_v"));
            fresh_check(d, &plv)?;
            fresh_check(d, &alv)?;
            let mut place = |lid: &str, t: &str, x: f64, right_side: bool, tv: &str| {
                let room = if right_side { w.x[1] - x } else { x - w.x[0] };
                let (ax_, ay_, al_) = if room - gx >= wide(t).max(wide(tv)).max(wide("perihelion")) {
                    (x + if right_side { gx } else { -gx }, sun[1] + if right_side { -150.0 } else { 45.0 } / w.sy, if right_side { "left" } else { "right" })
                } else {
                    // no room beside: below (perihelion) or above (aphelion) the point, inside the world
                    (if right_side { w.x[1] - 0.1 } else { w.x[0] + 0.1 }, sun[1] + if right_side { -70.0 } else { 70.0 } / w.sy, if right_side { "right" } else { "left" })
                };
                let dy = if lid.ends_with("_v") { -gy } else { gy };
                put(d, text_obj(lid, &wid, t, [n(ax_), n(ay_ + dy)], 22.0, C_FORCE, al_));
            };
            place(&pl, "perihelion", px, true, &tp);
            place(&plv, &tp, px, true, &tp);
            place(&al, "aphelion", ax, false, &ta);
            place(&alv, &ta, ax, false, &ta);
            for i in [&pl, &al, &plv, &alv] {
                reveal(d, i, start + ro(0.8), 0.5, false);
            }
            created.extend([pl, al, plv, alv]);
        }
        // keyframes: uniform in E, times from the RK4 trace
        let nk = ((orbits * kpo as f64).round() as usize).max(1);
        let ek: Vec<f64> = (0..=nk).map(|k| 2.0 * PI * orbits * k as f64 / nk as f64).collect();
        let tk: Vec<f64> = ek.iter().map(|e| interp(&te, *e)).collect();
        let slow = a.duration.map_or(slow_arg, |dd| dd / tk[nk]);
        for k in 0..nk {
            tween(d, &et, ek[k], ek[k + 1], t0 + tk[k] * slow, (tk[k + 1] - tk[k]) * slow)?;
        }
        let t_end = t0 + tk[nk] * slow;
        // equal-time wedges swept from the sun during the first orbit
        let mut areas = vec![];
        let dt_w = if nw > 0 { period / (4.0 * nw as f64) } else { 0.0 };
        let et_of_t: Vec<(f64, f64)> = ea.clone();
        let cols = [C_VEL, C_ACC, C_FORCE, C_NET];
        for i in 0..nw {
            let (ta, tb) = (i as f64 * period / nw as f64, i as f64 * period / nw as f64 + dt_w);
            let (e_a, e_b) = (interp(&et_of_t, ta), interp(&et_of_t, tb));
            let mut pts: Vec<[f64; 2]> = vec![sun];
            for j in 0..=16 {
                let e = e_a + (e_b - e_a) * j as f64 / 16.0;
                pts.push([sun[0] + sa * (e.cos() - se), sun[1] + sb * e.sin()]);
            }
            areas.push(r6(shoelace(&pts)));
            let wi = format!("{id}_w{}", i + 1);
            fresh_check(d, &wi)?;
            put(d, json!({"id": wi, "label": "swept area", "type": "polygon", "on": wid, "closed": true, "color": cols[i % 4], "width": 2, "fill": cols[i % 4], "fill_opacity": 0.45,
                "points": pts.iter().map(|p| json!([n(p[0]), n(p[1])])).collect::<Vec<_>>()}));
            reveal(d, &wi, t0 + tb * slow, 0.4, true);
            created.push(wi);
        }
        let iid = format!("{id}_info");
        fresh_check(d, &iid)?;
        put(d, text_obj(&iid, &wid, &format!("a = {} m,  T = {} s", r4(sa), (period * 100.0).round() / 100.0), [n(w.x[0] + 0.02 * (w.x[1] - w.x[0])), n(w.y[1] - 0.07 * (w.y[1] - w.y[0]))], 22.0, C_TEXT, "left"));
        reveal(d, &iid, start + ro(0.6), 0.5, false);
        created.push(iid);
        data = json!({"id": id, "e_tracker": et, "a": sa, "b": r6(sb), "eccentricity": se, "gm": gm, "period": r6(period), "period_kepler": r6(t_kepler),
            "t2_over_a3": r6(period * period / (sa * sa * sa)), "kepler_constant": r6(4.0 * PI * PI / gm), "energy_drift": drift, "angular_momentum_drift": l_drift,
            "max_ellipse_error": ellipse_err, "perihelion": r6(rp), "aphelion": r6(sa * (1.0 + se)), "speed_perihelion": r6(vp), "speed_aphelion": r6((gm * (1.0 - se) / (sa * (1.0 + se))).sqrt()),
            "l_peri": r6(rp * vp), "l_aph": r6(sa * (1.0 + se) * v_aph), "mode": "kepler",
            "total_energy": r6(e0), "wedge_areas": areas, "wedge_duration": r6(dt_w), "keyframes": nk, "x_expr": xe, "y_expr": ye,
            "start": start, "motion_starts": r3(t0), "motion_end": r3(t_end), "end": r3(t_end), "time_scale": r6(slow)});
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, t_end);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    Ok(Outcome::new(format!("orbit `{id}`: T = {} s (Kepler {} s), energy drift {:.2e}", data["period"], data["period_kepler"], drift)).created(created).data(data))
}
