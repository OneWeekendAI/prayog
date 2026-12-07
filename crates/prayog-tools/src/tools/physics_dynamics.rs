//! Physics toolset, part 5: dynamics. `phys_collision` (1D, elastic / inelastic / restitution, with momentum and
//! KE bars), `phys_circular` (a body on a circle with rotating velocity and centripetal vectors) and, in
//! `physics_orbit`, `phys_orbit`. Closed form: positions are expressions of a physical-time tracker.
use super::build::n;
use super::look25;
use super::physics::*;
use super::physics_look::{box_style, is_25d, put_contact_shadow, set_style, sphere_body};
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use crate::types::Coord;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

const PI: f64 = std::f64::consts::PI;

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!("phys_collision", "physics", 2, "A 1D collision of two carts A (left, moving) and B: `elastic`, `inelastic` (stick together) or `restitution` with coefficient e. Velocity arrows, optional momentum and KE bars driven by the same motion. Returns velocities, momentum and KE before and after.", CollisionArgs, r#"{"id":"coll","m1":2,"v1":3,"m2":1,"v2":0,"kind":"elastic"}"#, phys_collision),
        tool!("phys_circular", "physics", 2, "A body on a circle with its velocity (tangent) and centripetal acceleration (inward) vectors rotating with it. Returns v = 2*pi*r/T, a = v^2/r, F = m a.", CircularArgs, r#"{"id":"circ","radius":2,"period":2,"mass":1}"#, phys_circular),
    ]
}

fn fmt(v: f64, dp: usize) -> String {
    let s = format!("{v:.dp$}");
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
}

/// Signed bars on their own axes: heights are expressions of trackers. Returns the ids created.
// reason: a flat list of drawing parameters, used by two call sites
#[allow(clippy::too_many_arguments)]
fn signed_bars(d: &mut Doc, id: &str, axes_label: &str, ylab: &str, bars: &[(&str, String, &str)], ymin: f64, ymax: f64, rect: [f64; 4], start: f64) -> Result<Vec<String>> {
    fresh_check(d, id)?;
    let span = ymax - ymin;
    put(d, json!({"id": id, "label": axes_label, "type": "axes", "x_range": [0, bars.len(), 1], "y_range": [r6(ymin), r6(ymax), r6(nice_step(span / 5.0))],
        "rect": rect, "show": true, "show_x_axis": false, "tick_format": "decimal"}));
    reveal(d, id, start, 0.6, false);
    let mut created = vec![id.to_string()];
    for (i, (lab, top, col)) in bars.iter().enumerate() {
        let (bid, lid) = (format!("{id}_b{}", i + 1), format!("{id}_b{}_lbl", i + 1));
        fresh_check(d, &bid)?;
        fresh_check(d, &lid)?;
        let (x0, x1) = (i as f64 + 0.15, i as f64 + 0.85);
        put(d, json!({"id": bid, "label": format!("{lab} bar"), "type": "polygon", "on": id, "closed": true, "color": col, "width": 2, "fill": col, "fill_opacity": 0.55,
            "points": [[n(x0), "0"], [n(x1), "0"], [n(x1), top.clone()], [n(x0), top.clone()]]}));
        put(d, text_obj(&lid, id, lab, [n(i as f64 + 0.5), n(ymin - 0.07 * span)], 20.0, col, "center"));
        reveal(d, &bid, start + 0.3, 0.4, true);
        reveal(d, &lid, start + 0.3, 0.4, false);
        created.extend([bid, lid]);
    }
    let yl = format!("{id}_ylab");
    fresh_check(d, &yl)?;
    put(d, text_obj(&yl, id, ylab, ["0.1".into(), n(ymax + 0.08 * span)], 20.0, C_MUTED, "left"));
    reveal(d, &yl, start + 0.3, 0.4, false);
    created.push(yl);
    Ok(created)
}

// ---------------------------------------------------------------- phys_collision

/// Start positions of carts A and B and the x extent of the whole motion, for a world starting at `x0`:
/// `(x_a, x_b, lowest_edge, highest_edge)`. A and B touch at `tc`; everything is shifted so the lowest edge is 0.4 m inside.
// reason: the layout is a pure function of the collision parameters; a struct would only rename them
#[allow(clippy::too_many_arguments)]
pub fn collision_layout(m1: f64, v1: f64, m2: f64, v2: f64, e: f64, s1: f64, s2: f64, tc: f64, tpost: f64, x0: f64) -> (f64, f64, f64, f64) {
    let (u1, u2) = collide(m1, v1, m2, v2, e);
    let (hw1, hw2) = (0.7 * s1, 0.7 * s2);
    let (mut x10, mut x20) = (0.0, hw1 + hw2 + (v1 - v2) * tc);
    let pos = |t: f64, x10: f64, x20: f64| (x10 + v1 * t + (u1 - v1) * (t - tc).max(0.0), x20 + v2 * t + (u2 - v2) * (t - tc).max(0.0));
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    for i in 0..=80 {
        let (p, q) = pos((tc + tpost) * i as f64 / 80.0, x10, x20);
        lo = lo.min(p - hw1).min(q - hw2);
        hi = hi.max(p + hw1).max(q + hw2);
    }
    let shift = x0 + 0.4 - lo;
    x10 += shift;
    x20 += shift;
    (x10, x20, lo + shift, hi + shift)
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CollisionArgs {
    /// Id prefix (default `coll`): carts `<id>_a` and `<id>_b`, bars `<id>_p` and `<id>_ke`.
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// Mass of cart A in kg.
    pub m1: f64,
    /// Velocity of A in m/s (positive = to the right).
    pub v1: f64,
    /// Mass of cart B in kg.
    pub m2: f64,
    /// Velocity of B in m/s (default 0). A must be faster than B so that A catches B.
    pub v2: Option<f64>,
    /// `elastic` (default), `inelastic` (stick together) or `restitution` (give `e`).
    pub kind: Option<String>,
    /// Coefficient of restitution 0..1 (kind `restitution`): separation speed / approach speed.
    pub e: Option<f64>,
    /// Physical seconds from the start to the collision (default 1.5).
    pub approach: Option<f64>,
    /// Physical seconds shown after the collision (default 1.8).
    pub after: Option<f64>,
    /// Playback seconds per physical second (default 1.5).
    pub time_scale: Option<f64>,
    /// Seconds the motion (approach plus after) lasts on screen; sets the playback speed, so it replaces `time_scale` (give one of the two).
    pub duration: Option<f64>,
    /// Fade every object this tool created out over 0.45 s, ending when the motion ends (default false). The world is kept for later beats.
    pub fade_out: Option<bool>,
    /// Draw momentum and KE bars (default true) at `bars_rect` (default: their own column right of the world, 110 px clear of its end label).
    pub bars: Option<bool>,
    /// `[x, y, w, h]` of the area for the two bar panels (default: a column starting 70 px right of the world, 100 px down, 500 px tall).
    pub bars_rect: Option<[f64; 4]>,
    /// Cart size in metres, for the heaviest cart (default 1.0).
    pub size: Option<f64>,
    /// Draw the velocity arrows (default true).
    pub arrows: Option<bool>,
    /// Live readout of the cart velocities at the world's top-right corner: `true` (`vA = .. m/s  vB = .. m/s`) or a template using `{va}` and `{vb}`, e.g. `"v = {va:.1f} m/s"`.
    pub readout: Option<ReadoutArg>,
    /// Reveal time (default: end of the timeline); the motion starts 0.9 s later.
    pub start: Option<f64>,
    /// `2.5d` (default, inherits the world's `style`): lit gradient carts with soft contact shadows on the receding floor. `flat` draws none of it.
    pub style: Option<String>,
}

/// Velocities after a 1D collision with restitution `e` (1 = elastic, 0 = stick).
pub fn collide(m1: f64, v1: f64, m2: f64, v2: f64, e: f64) -> (f64, f64) {
    let p = m1 * v1 + m2 * v2;
    ((p - m2 * e * (v1 - v2)) / (m1 + m2), (p + m1 * e * (v1 - v2)) / (m1 + m2))
}

fn phys_collision(s: &mut Session, a: CollisionArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "coll".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    check_pos(a.m1, "m1")?;
    check_pos(a.m2, "m2")?;
    let (m1, m2, v1, v2) = (a.m1, a.m2, a.v1, a.v2.unwrap_or(0.0));
    if !(v1.is_finite() && v2.is_finite()) || v1 <= v2 {
        return Err(ToolError("v1 must be greater than v2 so that cart A catches cart B".into()));
    }
    let kind = a.kind.clone().unwrap_or_else(|| "elastic".into());
    let e = match kind.as_str() {
        "elastic" => 1.0,
        "inelastic" => 0.0,
        "restitution" => {
            let e = a.e.ok_or_else(|| ToolError("kind `restitution` needs `e` (0 to 1)".into()))?;
            if !(0.0..=1.0).contains(&e) {
                return Err(ToolError("e must be between 0 and 1".into()));
            }
            e
        }
        o => return Err(ToolError(format!("unknown kind `{o}` (elastic, inelastic or restitution)"))),
    };
    let (tc, tpost) = (a.approach.unwrap_or(1.5), a.after.unwrap_or(1.8));
    check_pos(tc, "approach")?;
    check_pos(tpost, "after")?;
    if a.duration.is_some() && a.time_scale.is_some() {
        return Err(ToolError("give `duration` or `time_scale`, not both".into()));
    }
    let slow = match a.duration {
        Some(dd) => {
            check_pos(dd, "duration")?;
            dd / (tc + tpost)
        }
        None => a.time_scale.unwrap_or(1.5),
    };
    check_pos(slow, "time_scale")?;
    let (u1, u2) = collide(m1, v1, m2, v2, e);
    let (p0, p1) = (m1 * v1 + m2 * v2, m1 * u1 + m2 * u2);
    let (k0, k1) = (0.5 * m1 * v1 * v1 + 0.5 * m2 * v2 * v2, 0.5 * m1 * u1 * u1 + 0.5 * m2 * u2 * u2);
    let mut created = vec![];
    let mut data = json!({});
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let base = a.size.unwrap_or(1.0);
        check_pos(base, "size")?;
        let mmax = m1.max(m2);
        let (s1, s2) = (base * (m1 / mmax).cbrt().max(0.6), base * (m2 / mmax).cbrt().max(0.6));
        // A starts at the left; B is placed so that they touch after `tc` seconds; everything is shifted right if a cart rebounds
        let (x10, x20, lo, hi) = collision_layout(m1, v1, m2, v2, e, s1, s2, tc, tpost, w.x[0]);
        let xs = |t: f64| (x10 + v1 * t + (u1 - v1) * (t - tc).max(0.0), x20 + v2 * t + (u2 - v2) * (t - tc).max(0.0));
        let _ = xs;
        if lo < w.x[0] + 0.1 || hi > w.x[1] - 0.1 {
            return Err(ToolError(format!("the carts would leave the world: they cover x = {} .. {} m but the world is {} .. {} m (widen the world, or shorten `approach` / `after`)", fmt(lo, 2), fmt(hi, 2), fmt(w.x[0], 2), fmt(w.x[1], 2))));
        }
        let tr = format!("{id}_t");
        ensure_tracker(d, &tr, 0.0)?;
        let step = format!("step({tr}-{})", n(tc));
        let xa = format!("({})+({})*{tr}+({})*max(0,{tr}-{})", n(x10), n(v1), n(u1 - v1), n(tc));
        let xb = format!("({})+({})*{tr}+({})*max(0,{tr}-{})", n(x20), n(v2), n(u2 - v2), n(tc));
        let va = format!("({})+({})*{step}", n(v1), n(u1 - v1));
        let vb = format!("({})+({})*{step}", n(v2), n(u2 - v2));
        let start = default_start(d, a.start);
        let (ia, ib) = (format!("{id}_a"), format!("{id}_b"));
        let look = is_25d(&w, &a.style)?;
        if look {
            // behind the carts: a soft contact shadow on the floor under each
            for (bid, x, sz) in [(&ia, &xa, s1), (&ib, &xb, s2)] {
                let sid = format!("{bid}_shadow");
                put_contact_shadow(d, &sid, &w, x, "0", 0.7 * sz, 1.0)?;
                reveal(d, &sid, start, 0.5, true);
                created.push(sid);
            }
        }
        for (bid, x, sz, m, col, nm) in [(&ia, &xa, s1, m1, None, "A"), (&ib, &xb, s2, m2, Some("#b39ddb".to_string()), "B")] {
            super::physics::make_body(d, &super::physics::BodyArgs { id: bid.clone(), kind: Some("cart".into()), world: Some(wid.clone()), x: Some(Coord::Expr(x.clone())), y: None, size: Some(sz), label: Some(format!("{nm}: {} kg", fmt(m, 2))), color: col, start: Some(start), reveal: Some(true), style: None })?;
            if look {
                set_style(d, bid, box_style());
            }
            created.push(bid.clone());
        }
        // B's label rides higher than A's so the two never meet when the carts touch
        let lift = n(body_height_in("cart", s2, &w) / 2.0 + 44.0 / w.sy);
        let lbl = format!("{ib}_label");
        d.objects_mut().iter_mut().filter(|o| o["id"] == lbl.as_str()).for_each(|o| o["at"][1] = json!(lift));
        let t0 = start + 0.9;
        let dur = (tc + tpost) * slow;
        let (ha, hb) = (body_height_in("cart", s1, &w), body_height_in("cart", s2, &w));
        if a.arrows.unwrap_or(true) {
            let vmax = v1.abs().max(v2.abs()).max(u1.abs()).max(u2.abs()).max(1e-9);
            let k = 0.18 * (w.x[1] - w.x[0]).min(8.0 * base) / vmax;
            let rows = [ha.max(hb) + 92.0 / w.sy, ha.max(hb) + 130.0 / w.sy];
            if rows[1] > w.y[1] - 10.0 / w.sy {
                return Err(ToolError(format!("the world is too short for the velocity arrows: make y_max at least {} m (or arrows:false)", fmt(rows[1] + 10.0 / w.sy, 1))));
            }
            for (vid, xe, row, vexp, v, u, lab, hold) in [(format!("{id}_va"), xa.clone(), rows[0], va.clone(), v1, u1, "vA", false), (format!("{id}_vb"), xb.clone(), rows[1], vb.clone(), v2, u2, "vB", v2.abs() < 1e-9)] {
                let _ = (u, hold);
                let st = if v.abs() < 1e-9 { t0 + tc * slow } else { start + 0.5 };
                build_vector(d, &VecSpec { id: vid.clone(), world: wid.clone(), translate: translate(&w, &xe, &n(row)), vx: vexp, vy: "0".into(), color: C_VEL.into(), label: lab.into(), scale: r4(k), components: false, start: st, until: Some(r3(t0 + dur - 0.2)), clear: [0.0, 0.0] })?;
                created.push(vid);
            }
        }
        if a.bars.unwrap_or(true) {
            let vw = d.scene.pointer("/viewport/w").and_then(Value::as_f64).unwrap_or(1280.0);
            let col_x = w.rect[0] + w.rect[2] + 110.0;
                        let br = a.bars_rect.unwrap_or(if vw - 20.0 - col_x >= 200.0 { [col_x, 100.0, vw - 20.0 - col_x, 500.0] } else { [vw - 300.0, 100.0, 260.0, 500.0] });
            let ph = (br[3] - 80.0) / 2.0;
            let pmax = [m1 * v1, m2 * v2, m1 * u1, m2 * u2, p0].iter().fold(0.0f64, |m, p| m.max(p.abs())) * 1.25;
            let (pmin, pmaxx) = if [m1 * v1, m2 * v2, m1 * u1, m2 * u2].iter().any(|p| *p < -1e-9) { (-pmax, pmax) } else { (0.0, pmax) };
            let (pa, pb) = (format!("({})*({va})", n(m1)), format!("({})*({vb})", n(m2)));
            let ptot = format!("({pa})+({pb})");
            created.extend(signed_bars(d, &format!("{id}_p"), "Momentum", "p (kg·m/s)", &[("A", pa.clone(), C_VEL), ("B", pb.clone(), "#b39ddb"), ("total", ptot, C_ACC)], pmin, pmaxx, [br[0], br[1] + 20.0, br[2], ph - 10.0], start)?);
            let kmax = (k0.max(k1)) * 1.25;
            let (ka, kb) = (format!("{}*({va})^2", n(0.5 * m1)), format!("{}*({vb})^2", n(0.5 * m2)));
            let ktot = format!("({ka})+({kb})");
            created.extend(signed_bars(d, &format!("{id}_ke"), "Energy", "KE (J)", &[("A", ka, C_VEL), ("B", kb, "#b39ddb"), ("total", ktot, C_ACC)], 0.0, kmax, [br[0], br[1] + ph + 80.0, br[2], ph - 10.0], start)?);
        }
        add_readout(d, &id, &wid, &w, &a.readout, &[("va", va.clone()), ("vb", vb.clone())], "vA = {va:.1f} m/s    vB = {vb:.1f} m/s", start + 0.5, &mut created)?;
        tween(d, &tr, 0.0, tc + tpost, t0, dur)?;
        let tcoll = t0 + tc * slow;
        data = json!({"id": id, "kind": kind, "e": e, "time": tr, "v1": v1, "v2": v2, "v1_after": r6(u1), "v2_after": r6(u2), "p_before": r6(p0), "p_after": r6(p1),
            "ke_before": r6(k0), "ke_after": r6(k1), "ke_lost": r6(k0 - k1), "e_measured": r6((u2 - u1) / (v1 - v2)), "collision_time": r3(tcoll),
            "x1_expr": xa, "x2_expr": xb, "v1_expr": va, "v2_expr": vb, "size1": r4(s1), "size2": r4(s2),
            "start": start, "motion_starts": r3(t0), "motion_end": r3(t0 + dur), "end": r3(t0 + dur), "time_scale": slow});
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, t0 + dur);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    Ok(Outcome::new(format!("{kind} collision `{id}`: v_A' = {} m/s, v_B' = {} m/s, p = {} kg m/s", data["v1_after"], data["v2_after"], data["p_after"])).created(created).data(data))
}

// ---------------------------------------------------------------- phys_circular

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CircularArgs {
    /// Id of the body (default `circ`); parts are `<id>_v`, `<id>_a`, `<id>_path` ...
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// Radius in metres.
    pub radius: f64,
    /// Period in seconds (physical).
    pub period: f64,
    /// Mass in kg (default 1).
    pub mass: Option<f64>,
    /// Centre `[x, y]` in metres (default: the world's centre).
    pub centre: Option<[f64; 2]>,
    /// Revolutions to play (default 2).
    pub revolutions: Option<f64>,
    /// Playback seconds per physical second (default: one revolution lasts 3.5 s).
    pub time_scale: Option<f64>,
    /// Fade every object this tool created out over 0.45 s, ending when the motion ends (default false). The world is kept for later beats.
    pub fade_out: Option<bool>,
    /// Anticlockwise (default true) or clockwise.
    pub anticlockwise: Option<bool>,
    /// Draw the centripetal force too, F = m a (default false).
    pub force: Option<bool>,
    /// Hide the world's axes and tick labels (default false): keeps the vector labels clear of the ticks.
    pub hide_axes: Option<bool>,
    /// Reveal time (default: end of the timeline); the motion starts 0.8 s later.
    pub start: Option<f64>,
    /// `2.5d` (default, inherits the world's `style`): the ball is a lit sphere on a glowing circular track whose floor ring and soft shadow follow it in perspective. `flat` draws none of it.
    pub style: Option<String>,
}

fn phys_circular(s: &mut Session, a: CircularArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "circ".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    check_pos(a.radius, "radius")?;
    check_pos(a.period, "period")?;
    let m = a.mass.unwrap_or(1.0);
    check_pos(m, "mass")?;
    let revs = a.revolutions.unwrap_or(2.0);
    check_pos(revs, "revolutions")?;
    let slow = a.time_scale.unwrap_or(3.5 / a.period);
    check_pos(slow, "time_scale")?;
    let sgn = if a.anticlockwise.unwrap_or(true) { 1.0 } else { -1.0 };
    let (r, w, v) = (a.radius, 2.0 * PI / a.period, 2.0 * PI * a.radius / a.period);
    let ac = v * v / r;
    let mut created = vec![];
    let mut data = json!({});
    s.edit(|d| {
        let wo = get_world(d, &wid)?;
        let c = a.centre.unwrap_or([(wo.x[0] + wo.x[1]) / 2.0, (wo.y[0] + wo.y[1]) / 2.0]);
        if c[0] - r < wo.x[0] || c[0] + r > wo.x[1] || c[1] - r < wo.y[0] || c[1] + r > wo.y[1] {
            return Err(ToolError("the circle does not fit in the world (enlarge the world or shrink the radius)".into()));
        }
        if a.hide_axes.unwrap_or(false) {
            d.objects_mut().iter_mut().filter(|o| o["id"] == wid.as_str()).for_each(|o| o["show"] = json!(false));
        }
        let start = default_start(d, a.start);
        // a circle seen from above has no ground. When nothing else is drawn in the world, drop the ground line (and its
        // reveal); when an earlier beat already uses it, keep it and fade it out as this beat begins.
        let gid = format!("{wid}_ground");
        let wprefix = format!("{wid}_");
        let shared = d.objects_mut().iter().any(|o| o["on"] == wid.as_str() && o["id"].as_str().is_some_and(|i| !i.starts_with(&wprefix) && !i.starts_with(id.as_str())));
        if shared {
            if d.objects_mut().iter().any(|o| o["id"] == gid.as_str()) {
                fade_out(d, &gid, start, 0.4);
            }
        } else {
            d.objects_mut().retain(|o| o["id"] != gid.as_str());
            d.timeline_mut().retain(|x| x["target"] != gid.as_str());
        }
        let look = is_25d(&wo, &a.style)?;
        let ph = format!("{id}_phi");
        ensure_tracker(d, &ph, 0.0)?;
        let t0 = start + 0.8;
        let (cx, cy) = (n(c[0]), n(c[1]));
        let (xe, ye) = (format!("({cx})+({})*cos({ph})", n(r)), format!("({cy})+({})*sin({ph})", n(r)));
        let (pa, ce) = (format!("{id}_path"), format!("{id}_centre"));
        fresh_check(d, &pa)?;
        fresh_check(d, &ce)?;
        put(d, json!({"id": pa, "label": "circular path", "type": "parametric", "on": wid, "x": format!("({cx})+({})*cos(s)", n(r)), "y": format!("({cy})+({})*sin(s)", n(r)), "s_range": [0, std::f64::consts::TAU], "color": C_MUTED, "width": 2, "dash": [8, 6]}));
        put(d, json!({"id": ce, "type": "point", "on": wid, "x": cx, "y": cy, "radius": 4, "color": C_MUTED}));
        reveal(d, &pa, start, 0.6, false);
        reveal(d, &ce, start, 0.4, true);
        created.extend([pa.clone(), ce]);
        let ball_size = 0.2 * r * if look { 1.6 } else { 1.0 };
        let ball_r = (ball_size * wo.sx / 2.0).clamp(5.0, 60.0);
        if look {
            // a lit track (wide faint glow under the dashed path), the track's ring and the ball's shadow on the floor
            let px = look25::Px { sx: wo.sx, sy: wo.sy };
            let gl = format!("{id}_track_glow");
            fresh_check(d, &gl)?;
            put(d, json!({"id": gl, "label": "track glow", "type": "parametric", "on": wid, "x": format!("({cx})+({})*cos(s)", n(r)), "y": format!("({cy})+({})*sin(s)", n(r)), "s_range": [0, std::f64::consts::TAU],
                "color": look25::COOL_ACC, "width": 11, "opacity": "0.22"}));
            reveal(d, &gl, start, 0.6, false);
            created.push(gl.clone());
            super::look25::raise(d, std::slice::from_ref(&pa));
            if d.objects_mut().iter().any(|o| o["id"] == format!("{wid}_ground_top").as_str()) && wo.y[0] >= -1e-9 {
                let (ring, sid) = (format!("{id}_floor_ring"), format!("{id}_shadow"));
                fresh_check(d, &ring)?;
                let pts: Vec<[String; 2]> = (0..48).map(|i| { let t = std::f64::consts::TAU * i as f64 / 48.0; [n(c[0] + r * t.cos()), n(px.y(84.0) + px.y(22.0) * t.sin())] }).collect();
                put(d, json!({"id": ring, "label": "floor ring", "type": "polygon", "on": wid, "closed": true, "color": look25::MUTED, "width": 2, "fill": look25::COOL_ACC, "fill_opacity": 0.07, "opacity": "0.6", "points": pts}));
                let mut shadow = look25::contact_shadow(&sid, &wid, px, &xe, &ye, ball_r * 1.4, ball_r * 0.45, 2.0 * r, 0.0);
                // sit on the ring's centre line
                if let Some(ps) = shadow["points"].as_array_mut() {
                    for p in ps {
                        p[1] = json!(format!("{}+{}", n(px.y(84.0)), p[1].as_str().unwrap_or("0")));
                    }
                }
                put(d, shadow);
                for i in [&ring, &sid] {
                    reveal(d, i, start, 0.5, true);
                }
                created.extend([ring, sid]);
            }
        }
        super::physics::make_body(d, &super::physics::BodyArgs { id: id.clone(), kind: Some("ball".into()), world: Some(wid.clone()), x: Some(Coord::Expr(xe.clone())), y: Some(Coord::Expr(ye.clone())), size: Some(ball_size), label: None, color: None, start: Some(start + 0.2), reveal: Some(true), style: look.then(|| "none".to_string()) })?;
        if look {
            let col = color_of(&None, d, C_BODY)?;
            sphere_body(d, &id, &wid, &wo, ball_r, &col)?;
        }
        created.push(id.clone());
        let dur = revs * a.period * slow;
        // phi(t) = sgn * w t; the velocity is tangent, the acceleration points to the centre
        let (vx, vy) = (format!("-({})*sin({ph})", n(sgn * v)), format!("({})*cos({ph})", n(sgn * v)));
        let (ax, ay) = (format!("-({})*cos({ph})", n(ac)), format!("-({})*sin({ph})", n(ac)));
        let body_tr = body_translate(d, &id)?;
        let (vid, aid) = (format!("{id}_v"), format!("{id}_a"));
        let cl = body_half_extent(d, &id, &wo);
        let (kv, ka) = (r4(0.55 * r / v), r4(0.55 * r / ac));
        build_vector(d, &VecSpec { id: vid.clone(), world: wid.clone(), translate: body_tr.clone(), vx, vy, color: C_VEL.into(), label: "v".into(), scale: kv, components: false, start: start + 0.5, until: Some(r3(t0 + dur - 0.2)), clear: cl })?;
        build_vector(d, &VecSpec { id: aid.clone(), world: wid.clone(), translate: body_tr.clone(), vx: ax.clone(), vy: ay.clone(), color: C_ACC.into(), label: "a".into(), scale: ka, components: false, start: start + 0.5, until: Some(r3(t0 + dur - 0.2)), clear: cl })?;
        created.extend([vid, aid]);
        if a.force.unwrap_or(false) {
            let fid = format!("{id}_f");
            let fs = r4(0.35 * r / (m * ac));
            build_vector(d, &VecSpec { id: fid.clone(), world: wid.clone(), translate: body_tr, vx: format!("({})*({ax})", n(m)), vy: format!("({})*({ay})", n(m)), color: C_FORCE.into(), label: "F".into(), scale: fs, components: false, start: start + 0.7, until: Some(r3(t0 + dur - 0.2)), clear: cl })?;
            created.push(fid);
        }
        // phi runs from 0 to sgn * 2 pi revs over the playback
        tween(d, &ph, 0.0, sgn * revs * 2.0 * PI, t0, dur)?;
        data = json!({"id": id, "phi": ph, "radius": r, "period": a.period, "mass": m, "speed": r6(v), "omega": r6(w), "centripetal_acceleration": r6(ac), "centripetal_force": r6(m * ac),
            "x_expr": xe, "y_expr": ye, "vx_expr": format!("-({})*sin({ph})", n(sgn * v)), "vy_expr": format!("({})*cos({ph})", n(sgn * v)), "ax_expr": ax, "ay_expr": ay,
            "time_scale": r6(slow), "start": start, "motion_starts": r3(t0), "motion_end": r3(t0 + dur), "end": r3(t0 + dur)});
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, t0 + dur);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    Ok(Outcome::new(format!("circular motion `{id}`: v = {} m/s, a = v^2/r = {} m/s^2", data["speed"], data["centripetal_acceleration"])).created(created).data(data))
}
