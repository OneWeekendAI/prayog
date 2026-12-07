//! `phys_orbit` modes `escape` (tangential launch: bound ellipse, parabola or hyperbola, with v_circ, v_esc, E and v_inf
//! readouts) and `two_body` (masses M1, M2 about their common centre of mass). Closed forms live in `physics::gravity`.
use super::build::n;
use super::look25;
use super::physics::*;
use super::physics_look::{is_25d, put_halo, sphere_body};
use super::physics_orbit::OrbitArgs;
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::gravity as g;
use crate::physics::interp;
use crate::session::{Doc, Session};
use crate::types::Coord;
use serde_json::json;

const PI: f64 = std::f64::consts::PI;
const TAU: f64 = std::f64::consts::TAU;

fn fmt(v: f64) -> String {
    format!("{}", (v * 1000.0).round() / 1000.0)
}

/// The right-hand readout column, one text line each, top down.
fn readouts(d: &mut Doc, id: &str, wid: &str, w: &World, lines: &[(String, &str)], start: f64, created: &mut Vec<String>) -> Result<()> {
    let (wd, ht) = (w.x[1] - w.x[0], w.y[1] - w.y[0]);
    for (i, (t, col)) in lines.iter().enumerate() {
        let tid = format!("{id}_ro{}", i + 1);
        fresh_check(d, &tid)?;
        put(d, text_obj(&tid, wid, t, [n(w.x[0] + 0.69 * wd), n(w.y[1] - (0.07 + 0.065 * i as f64) * ht)], 21.0, col, "left"));
        reveal(d, &tid, start + 0.5, 0.5, false);
        created.push(tid);
    }
    Ok(())
}

fn conic_xy(sun: [f64; 2], p: f64, k: f64) -> (String, String) {
    let r = format!("({})/(1+({})*cos(s))", n(p), n(k));
    (format!("({})+{r}*cos(s)", n(sun[0])), format!("({})+{r}*sin(s)", n(sun[1])))
}

pub fn escape(s: &mut Session, a: OrbitArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "orbit".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let gm = a.gm.unwrap_or(4.0 * PI * PI);
    check_pos(gm, "gm")?;
    let r0 = a.r0.unwrap_or(2.0);
    check_pos(r0, "r0")?;
    let ve = g::v_esc(gm, r0);
    let v = match (a.v, a.f) {
        (Some(_), Some(_)) => return Err(ToolError("give the launch speed as `v` or `f`, not both".into())),
        (Some(v), None) => v,
        (None, Some(f)) => {
            check_pos(f, "f")?;
            f * ve
        }
        (None, None) => return Err(ToolError("escape mode needs the launch speed: `f` (fraction of v_esc) or `v` (m/s)".into())),
    };
    check_pos(v, "v")?;
    let vc = g::v_circ(gm, r0);
    let kind = g::orbit_kind(gm, r0, v);
    let energy = g::specific_energy(gm, r0, v);
    let vinf = g::v_inf(gm, r0, v);
    let (p, k) = g::launch_conic(gm, r0, v);
    let ecc = k.abs();
    let (rp, ra) = (p / (1.0 + ecc), if ecc < 1.0 - 1e-12 { p / (1.0 - ecc) } else { f64::INFINITY });
    let h = r0 * v;
    let (vp, va) = (h / rp, if ra.is_finite() { h / ra } else { 0.0 });
    check_duration(a.duration, a.time_scale)?;
    let mut created = vec![];
    let mut data = json!({});
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let wd = w.x[1] - w.x[0];
        let sun = a.sun.unwrap_or([w.x[0] + 0.34 * wd, (w.y[0] + w.y[1]) / 2.0]);
        let rmax = 0.92 * (sun[0] - w.x[0]).min(w.x[1] - sun[0]).min(sun[1] - w.y[0]).min(w.y[1] - sun[1]);
        if r0 > 0.8 * rmax || (ecc < 1.0 && ra > rmax) {
            return Err(ToolError(format!("the orbit does not fit in the world (launch radius {} m, far point {} m, room {} m): lower r0 or move v/f away from v_esc", n(r0), if ra.is_finite() { n(ra) } else { "unbounded".into() }, n(rmax))));
        }
        if a.hide_axes.unwrap_or(false) {
            d.objects_mut().iter_mut().filter(|o| o["id"] == wid.as_str()).for_each(|o| o["show"] = json!(false));
        }
        let look = is_25d(&w, &a.style)?;
        let start = default_start(d, a.start);
        let ro = |x: f64| if start <= 1e-9 { 0.0 } else { x };
        let t0 = start + 0.8;
        let (sx, sy) = (n(sun[0]), n(sun[1]));
        // sun
        let (sid, sl) = (format!("{id}_sun"), format!("{id}_sun_lbl"));
        fresh_check(d, &sid)?;
        fresh_check(d, &sl)?;
        if look {
            let hl = format!("{id}_sun_glow");
            put_halo(d, &hl, &wid, &w, sun[0], sun[1], 70.0, "#ffb347", 0.55)?;
            reveal(d, &hl, start, 0.6, true);
            created.push(hl);
        }
        put(d, json!({"id": sid, "label": "sun", "type": "point", "on": wid, "x": sx, "y": sy, "radius": if look { 17 } else { 14 }, "color": if look { "#ffcf4a" } else { C_BODY }}));
        if look {
            super::physics_look::set_style(d, &sid, json!({"gradient": {"kind": "radial", "stops": ["#fff6c8", "#ffcf4a", "#e8801a"]}, "shadow": {"dx": 0, "dy": 0, "blur": 26, "color": "#ffb347", "opacity": 0.9}}));
        }
        put(d, text_obj(&sl, &wid, "M", [sx.clone(), n(sun[1] + 24.0 / w.sy)], 21.0, C_MUTED, "center"));
        reveal(d, &sid, start, 0.5, true);
        reveal(d, &sl, start, 0.5, false);
        created.extend([sid, sl]);
        // curves: the main orbit and (optionally) the ghosts at 0.8 and 1.2 v_esc
        let mut curves: Vec<(String, f64, f64, &str, String, bool)> = vec![(format!("{id}_path"), p, k, if look { look25::COOL_ACC } else { C_VEL }, kind.to_string(), false)];
        if a.ghosts.unwrap_or(false) {
            for (gi, fr) in [0.8, 1.2].into_iter().enumerate() {
                let vg = fr * ve;
                let (pg, kg) = g::launch_conic(gm, r0, vg);
                let ka = g::orbit_kind(gm, r0, vg);
                if (ka == "ellipse" || ka == "circle") && pg / (1.0 - kg.abs()) > rmax {
                    continue;
                }
                curves.push((format!("{id}_ghost{}", gi + 1), pg, kg, C_MUTED, format!("{ka}, v = {} m/s", fmt(vg)), true));
            }
        }
        for (cid, cp, ck, col, _name, ghost) in &curves {
            fresh_check(d, cid)?;
            let lim = if ck.abs() < 1.0 { PI } else { g::theta_limit(*cp, *ck, rmax) };
            let (xe, ye) = conic_xy(sun, *cp, *ck);
            put(d, json!({"id": cid, "label": "orbit", "type": "parametric", "on": wid, "x": xe, "y": ye, "s_range": [r6(-lim), r6(lim)], "color": col, "width": if *ghost { 2 } else { 3 }, "opacity": if *ghost { "0.6" } else { "1" }, "dash": if *ghost { json!([8, 6]) } else { json!(null) }}));
            if !*ghost {
                d.objects_mut().last_mut().unwrap().as_object_mut().unwrap().remove("dash");
            }
            reveal(d, cid, start + ro(0.2), 0.8, false);
            created.push(cid.clone());
        }
        // launch point and velocity arrow with its label at the tip
        let (lpx, lpy) = (sun[0] + r0, sun[1]);
        let lp = format!("{id}_launch");
        fresh_check(d, &lp)?;
        put(d, json!({"id": lp, "label": "launch point", "type": "point", "on": wid, "x": n(lpx), "y": n(lpy), "radius": 4, "color": C_FORCE}));
        reveal(d, &lp, start + ro(0.4), 0.4, true);
        let (va_id, vl) = (format!("{id}_v"), format!("{id}_v_lbl"));
        fresh_check(d, &va_id)?;
        fresh_check(d, &vl)?;
        let alen = (0.55 * rmax * (v / ve)).clamp(0.3, 0.9 * rmax);
        put(d, seg_obj(&va_id, &wid, [n(lpx), n(lpy)], [n(lpx), n(lpy + alen)], C_VEL, 3.0, true));
        put(d, text_obj(&vl, &wid, &format!("v = {} m/s", fmt(v)), [n(lpx + 0.12), n(lpy + alen + 0.05)], 21.0, C_VEL, "left"));
        reveal(d, &va_id, start + ro(0.5), 0.5, false);
        reveal(d, &vl, start + ro(0.5), 0.5, false);
        created.extend([lp, va_id, vl]);
        // body flies along the orbit; timing from the RK4 trace
        let tr = g::launch_trace(gm, r0, v, rmax);
        let t_total = tr.last().map_or(1.0, |x| x.0);
        let th_end = tr.last().map_or(0.0, |x| x.1);
        let slow = a.duration.map_or(a.time_scale.unwrap_or(6.0 / t_total), |dd| dd / t_total);
        check_pos(slow, "time_scale")?;
        let th = format!("{id}_th");
        ensure_tracker(d, &th, 0.0)?;
        let rr = format!("({})/(1+({})*cos({th}))", n(p), n(k));
        let (xe, ye) = (format!("({sx})+{rr}*cos({th})"), format!("({sy})+{rr}*sin({th})"));
        if a.trail.unwrap_or(true) {
            let tid = format!("{id}_trail");
            fresh_check(d, &tid)?;
            put(d, json!({"id": tid, "label": "trail", "type": "parametric", "on": wid, "x": conic_xy(sun, p, k).0, "y": conic_xy(sun, p, k).1, "s_range": [0, th], "color": C_FORCE, "width": 4}));
            reveal(d, &tid, start + ro(0.6), 0.3, true);
            created.push(tid);
        }
        let size = a.size.unwrap_or(if look { 0.04 } else { 0.026 } * wd);
        let bcol = if look { "#4aa3ff" } else { C_TEXT };
        make_body(d, &BodyArgs { id: id.clone(), kind: Some("ball".into()), world: Some(wid.clone()), x: Some(Coord::Expr(xe.clone())), y: Some(Coord::Expr(ye.clone())), size: Some(size), label: None, color: Some(bcol.into()), start: Some(start + ro(0.3)), reveal: Some(true), style: look.then(|| "none".to_string()) })?;
        if look {
            sphere_body(d, &id, &wid, &w, (size * w.sx / 2.0).clamp(5.0, 60.0), bcol)?;
        }
        created.push(id.clone());
        let tvec: Vec<(f64, f64)> = tr.iter().map(|(t, q)| (*q, *t)).collect();
        let nk = 160usize;
        let ths: Vec<f64> = (0..=nk).map(|j| th_end * j as f64 / nk as f64).collect();
        let tk: Vec<f64> = ths.iter().map(|q| interp(&tvec, *q)).collect();
        for j in 0..nk {
            tween(d, &th, ths[j], ths[j + 1], t0 + tk[j] * slow, (tk[j + 1] - tk[j]) * slow)?;
        }
        let t_end = t0 + t_total * slow;
        // readouts
        let sgn = if energy < -1e-12 { "< 0: bound" } else if energy.abs() <= 1e-9 * (gm / r0) { "= 0: just escapes" } else { "> 0: unbound" };
        let mut lines = vec![
            (format!("launch: v = {} m/s", fmt(v)), C_VEL),
            (format!("v_circ = {} m/s", fmt(vc)), C_TEXT),
            (format!("v_esc = {} m/s", fmt(ve)), C_TEXT),
            (format!("k = {} = v_esc / v_circ", fmt(ve / vc)), C_TEXT),
            (format!("E = {} J/kg  ({sgn})", fmt(energy)), C_FORCE),
            (format!("orbit: {kind}"), C_ACC),
        ];
        // legend: the drawn curves by name (labels beside the curves would collide where the orbits cross)
        for (_, _, _, _, name, ghost) in &curves {
            lines.push((format!("{}: {name}", if *ghost { "dashed" } else { "solid" }), if *ghost { C_MUTED } else { C_VEL }));
        }
        if kind == "hyperbola" {
            lines.push((format!("v_inf = {} m/s", fmt(vinf)), C_ACC));
        } else if ecc < 1.0 {
            lines.push((format!("T = {} s", fmt(g::period(p / (1.0 - ecc * ecc), gm))), C_ACC));
        }
        readouts(d, &id, &wid, &w, &lines, start + ro(0.0), &mut created)?;
        data = json!({"mode": "escape", "id": id, "orbit_type": kind, "v": r6(v), "f": r6(v / ve), "r0": r0, "gm": gm, "v_circ": r6(vc), "v_esc": r6(ve),
            "ratio_vesc_vcirc": r6(ve / vc), "energy": r6(energy), "energy_sign": if energy < -1e-12 { -1 } else if kind == "parabola" { 0 } else { 1 },
            "v_inf": r6(vinf), "eccentricity": r6(ecc), "p": r6(p), "r_min": r6(rp), "r_max": if ra.is_finite() { json!(r6(ra)) } else { json!(null) },
            "speed_at_rmin": r6(vp), "speed_at_rmax": r6(va), "angular_momentum": r6(h), "theta_tracker": th, "x_expr": xe, "y_expr": ye,
            "start": start, "motion_starts": r3(t0), "motion_end": r3(t_end), "end": r3(t_end), "time_scale": r6(slow)});
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, t_end);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    Ok(Outcome::new(format!("escape launch `{id}`: {kind}, v/v_esc = {}, E = {} J/kg, v_inf = {}", fmt(v / ve), fmt(energy), fmt(vinf))).created(created).data(data))
}

pub fn two_body(s: &mut Session, a: OrbitArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "orbit".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let sa = a.a.ok_or_else(|| ToolError("a (relative semi-major axis) is required".into()))?;
    let se = a.e.ok_or_else(|| ToolError("e (eccentricity) is required".into()))?;
    check_pos(sa, "a")?;
    if !(0.0..=0.97).contains(&se) || !se.is_finite() {
        return Err(ToolError("e (eccentricity) must be between 0 and 0.97 (below 1: a bound orbit)".into()));
    }
    let (m1, m2) = (a.m1.ok_or_else(|| ToolError("two_body needs m1 and m2".into()))?, a.m2.ok_or_else(|| ToolError("two_body needs m1 and m2".into()))?);
    check_pos(m1, "m1")?;
    check_pos(m2, "m2")?;
    let mt = m1 + m2;
    let gg = a.g.unwrap_or(4.0 * PI * PI / mt);
    check_pos(gg, "g")?;
    let orbits = a.orbits.unwrap_or(2.0);
    check_pos(orbits, "orbits")?;
    check_duration(a.duration, a.time_scale)?;
    let gm = gg * mt;
    let period = g::two_body_period(sa, gg, m1, m2);
    let nm = (gm / (sa * sa * sa)).sqrt();
    let (a1, a2) = g::semi_axes(m1, m2, sa);
    let sb = sa * (1.0 - se * se).sqrt();
    let (rp, ra) = g::peri_aph(sa, se);
    let (vp, va) = g::peri_aph_speeds(sa, se, gm);
    // momentum and CM readouts from the closed-form velocities over the whole orbit
    let (mut pmax, mut cmmax) = (0.0f64, 0.0f64);
    for j in 0..360 {
        let (r, vr) = g::rel_state(sa, se, nm, TAU * j as f64 / 360.0);
        let (p1, p2) = g::split_positions(m1, m2, r);
        let (v1, v2) = g::split_positions(m1, m2, vr);
        pmax = pmax.max((m1 * v1[0] + m2 * v2[0]).hypot(m1 * v1[1] + m2 * v2[1]));
        cmmax = cmmax.max((m1 * p1[0] + m2 * p2[0]).hypot(m1 * p1[1] + m2 * p2[1]));
    }
    let mut created = vec![];
    let mut data = json!({});
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let wd = w.x[1] - w.x[0];
        let cm = a.sun.unwrap_or([w.x[0] + 0.3 * wd, (w.y[0] + w.y[1]) / 2.0]);
        let (f1, f2) = (m2 / mt, m1 / mt);
        for j in 0..200 {
            let (r, _) = g::rel_state(sa, se, nm, TAU * j as f64 / 200.0);
            let (p1, p2) = g::split_positions(m1, m2, r);
            for q in [p1, p2] {
                let (x, y) = (cm[0] + q[0], cm[1] + q[1]);
                if x < w.x[0] + 0.5 || x > w.x[0] + 0.66 * wd || y < w.y[0] || y > w.y[1] {
                    return Err(ToolError(format!("the two orbits do not fit in the world's left two thirds (a point reaches x = {} m, y = {} m): reduce a or enlarge the world", n(x), n(y))));
                }
            }
        }
        if a.hide_axes.unwrap_or(false) {
            d.objects_mut().iter_mut().filter(|o| o["id"] == wid.as_str()).for_each(|o| o["show"] = json!(false));
        }
        let look = is_25d(&w, &a.style)?;
        let start = default_start(d, a.start);
        let ro = |x: f64| if start <= 1e-9 { 0.0 } else { x };
        let t0 = start + 0.8;
        let (cx, cy) = (n(cm[0]), n(cm[1]));
        let (c1, c2) = (if look { look25::COOL_ACC } else { C_VEL }, if look { "#ffb347" } else { C_FORCE });
        // the two orbits about the CM (a common focus)
        for (pid, f, col) in [(format!("{id}_path"), f1, c1), (format!("{id}_path2"), -f2, c2)] {
            fresh_check(d, &pid)?;
            put(d, json!({"id": pid, "label": "orbit", "type": "parametric", "on": wid,
                "x": format!("({cx})+({})*(cos(s)-({}))", n(f * sa), n(se)), "y": format!("({cy})+({})*sin(s)", n(f * sb)),
                "s_range": [0, TAU], "color": col, "width": 2, "dash": [8, 6], "opacity": "0.8"}));
            reveal(d, &pid, start + ro(0.2), 0.8, false);
            created.push(pid);
        }
        // CM marker, fixed
        let cmid = format!("{id}_cm");
        fresh_check(d, &cmid)?;
        put(d, json!({"id": cmid, "label": "centre of mass", "type": "point", "on": wid, "x": cx, "y": cy, "radius": 6, "color": C_NET}));
        reveal(d, &cmid, start, 0.4, true);
        created.push(cmid);
        // bodies and separation line through the CM
        let et = format!("{id}_E");
        ensure_tracker(d, &et, 0.0)?;
        let (rx, ry) = (format!("({})*(cos({et})-({}))", n(sa), n(se)), format!("({})*sin({et})", n(sb)));
        let sep = format!("{id}_sep");
        fresh_check(d, &sep)?;
        put(d, json!({"id": sep, "label": "separation line", "type": "parametric", "on": wid, "x": format!("({cx})+{rx}*({}-s)", n(f1)), "y": format!("({cy})+{ry}*({}-s)", n(f1)),
            "s_range": [0, 1], "color": C_MUTED, "width": 2, "opacity": "0.7"}));
        reveal(d, &sep, start + ro(0.5), 0.4, false);
        created.push(sep);
        let big = m1.max(m2);
        let base = a.size.unwrap_or(if look { 0.04 } else { 0.026 } * wd);
        let b2id = format!("{id}_b2");
        for (bid, m, f, col_l, _lbl) in [(id.clone(), m1, f1, if look { "#4aa3ff" } else { C_TEXT }, String::new()), (b2id.clone(), m2, -f2, if look { "#ff9f43" } else { C_BODY }, String::new())] {
            let size = base * (m / big).cbrt().max(0.45);
            let (xe, ye) = (format!("({cx})+({})*{rx}", n(f)), format!("({cy})+({})*{ry}", n(f)));
            make_body(d, &BodyArgs { id: bid.clone(), kind: Some("ball".into()), world: Some(wid.clone()), x: Some(Coord::Expr(xe)), y: Some(Coord::Expr(ye)), size: Some(size), label: None, color: Some(col_l.into()), start: Some(start + ro(0.3)), reveal: Some(true), style: look.then(|| "none".to_string()) })?;
            if look {
                sphere_body(d, &bid, &wid, &w, (size * w.sx / 2.0).clamp(4.0, 60.0), col_l)?;
            }
            created.push(bid);
        }
        // periapsis / apoapsis of body 1, labelled at their points
        let (pl, al, pp, ap) = (format!("{id}_peri"), format!("{id}_aph"), format!("{id}_peri_pt"), format!("{id}_aph_pt"));
        for i in [&pl, &al, &pp, &ap] {
            fresh_check(d, i)?;
        }
        let (px, ax) = (cm[0] + f1 * rp, cm[0] - f1 * ra);
        for (pt, x) in [(&pp, px), (&ap, ax)] {
            put(d, json!({"id": pt, "label": "apsis", "type": "point", "on": wid, "x": n(x), "y": cy, "radius": 4, "color": C_FORCE}));
            reveal(d, pt, start + ro(0.8), 0.5, true);
        }
        // leader lines run up clear of the swept separation line; the label sits at the top of the leader
        let ytop = cm[1] + f2.max(f1) * sb + 0.35;
        for (lid, txt, x, al, up) in [(&pl, "periapsis", px, "center", 0.75), (&al, "apoapsis", ax, "center", 0.0)] {
            let ld = format!("{lid}_leader");
            fresh_check(d, &ld)?;
            put(d, seg_obj(&ld, &wid, [n(x), cy.clone()], [n(x), n(ytop + up)], C_FORCE, 1.5, false));
            put(d, text_obj(lid, &wid, txt, [n(x), n(ytop + up + 0.22)], 21.0, C_FORCE, al));
            reveal(d, &ld, start + ro(0.8), 0.5, false);
            created.push(ld);
        }
        reveal(d, &pl, start + ro(0.8), 0.5, false);
        reveal(d, &al, start + ro(0.8), 0.5, false);
        created.extend([pl, al, pp, ap]);
        // motion: uniform in E, times from Kepler's equation
        let nk = ((orbits * 120.0).round() as usize).max(1);
        let ek: Vec<f64> = (0..=nk).map(|j| TAU * orbits * j as f64 / nk as f64).collect();
        let tk: Vec<f64> = ek.iter().map(|e| (e - se * e.sin()) / nm).collect();
        let slow = a.duration.map_or(a.time_scale.unwrap_or(4.0 / period), |dd| dd / tk[nk]);
        check_pos(slow, "time_scale")?;
        for j in 0..nk {
            tween(d, &et, ek[j], ek[j + 1], t0 + tk[j] * slow, (tk[j + 1] - tk[j]) * slow)?;
        }
        let t_end = t0 + tk[nk] * slow;
        let (b1c, b2c) = (if look { "#4aa3ff" } else { C_TEXT }, if look { "#ff9f43" } else { C_BODY });
        let lines = vec![
            (format!("M1 = {} kg", fmt(m1)), b1c),
            (format!("M2 = {} kg", fmt(m2)), b2c),
            (format!("a = {} m", fmt(sa)), C_TEXT),
            (format!("a1 = {} m,  a2 = {} m", fmt(a1), fmt(a2)), C_TEXT),
            (format!("M1 a1 = {} kg m = M2 a2", fmt(m1 * a1)), C_ACC),
            (format!("T = {} s (same for both)", fmt(period)), C_TEXT),
            (format!("T^2/a^3 = {} s^2/m^3", fmt(period * period / (sa * sa * sa))), C_TEXT),
            ("CM fixed: v_cm = 0 m/s".to_string(), C_NET),
            (format!("r_p = {} m,  v_p = {} m/s", fmt(rp), fmt(vp)), C_FORCE),
            (format!("r_a = {} m,  v_a = {} m/s", fmt(ra), fmt(va)), C_FORCE),
        ];
        readouts(d, &id, &wid, &w, &lines, start + ro(0.0), &mut created)?;
        data = json!({"mode": "two_body", "id": id, "body2": b2id, "e_tracker": et, "a": sa, "a1": r6(a1), "a2": r6(a2), "b": r6(sb), "eccentricity": se, "m1": m1, "m2": m2, "g": gg, "gm": gm,
            "period": r6(period), "period_kepler": r6(period), "t2_over_a3": r6(period * period / (sa * sa * sa)), "kepler_constant": r6(4.0 * PI * PI / gm),
            "m1_a1": r6(m1 * a1), "m2_a2": r6(m2 * a2), "perihelion": r6(rp), "aphelion": r6(ra), "speed_perihelion": r6(vp), "speed_aphelion": r6(va),
            "l_peri": r6(rp * vp), "l_aph": r6(ra * va), "cm": [cm[0], cm[1]], "vcm": 0.0, "max_momentum": pmax, "max_cm_offset": cmmax,
            "x1_expr": format!("({cx})+({})*{rx}", n(f1)), "y1_expr": format!("({cy})+({})*{ry}", n(f1)),
            "x2_expr": format!("({cx})+({})*{rx}", n(-f2)), "y2_expr": format!("({cy})+({})*{ry}", n(-f2)),
            "start": start, "motion_starts": r3(t0), "motion_end": r3(t_end), "end": r3(t_end), "time_scale": r6(slow)});
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, t_end);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    Ok(Outcome::new(format!("two-body `{id}`: T = {} s, a1 = {}, a2 = {}, M1 a1 = M2 a2 = {}", fmt(period), fmt(a1), fmt(a2), fmt(m1 * a1))).created(created).data(data))
}
