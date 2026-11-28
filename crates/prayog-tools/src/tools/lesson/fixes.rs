use crate::tools::anim::r6;
use crate::tools::build::{nested_set, transform_moved};
use crate::tools::group::{descendants, owner_of};
use crate::tools::lint::{CHARS_PER_SEC, MIN_CAPTION_SECS, MIN_TEXT};
use crate::geometry::{placed_at, sample_times, Rect};
use crate::outcome::Result;
use crate::registry::call_nested;
use crate::scene::{require_object, action_kind, action_span, action_target, arr, find_object, is_reveal, kind_of};
use crate::session::{check_scene, Session};
use prayog_core::Compiled;
use serde_json::{json, Value};
use super::{viewport,is_caption,MARGIN};
use super::autofix::*;

/// Rect of `ids` (union of their items) at `t`, for items at least `min_opacity` visible.
pub(super) fn rect_at(cp: &Compiled, t: f64, ids: &[String], min_opacity: f32) -> Option<Rect> {
    let mut acc: Option<Rect> = None;
    for p in placed_at(cp, t).iter().filter(|p| p.opacity >= min_opacity && ids.contains(&p.id)) {
        acc = Some(acc.map_or(p.rect, |a| a.union(&p.rect)));
    }
    acc
}

pub(super) fn move_obj(s: &mut Session, id: &str, dx: f64, dy: f64) -> Result<()> {
    let cur = require_object(s.scene(), id)?.clone();
    let t = match transform_moved(&cur, dx, dy) {
        Ok(t) => t,
        // an animated translate (`mx_obj` driven by a tween): add the shift to the expression, whatever its motion
        Err(e) => {
            let mut t = cur.get("transform").cloned().unwrap_or_else(|| json!({}));
            let comps = t.get("translate").and_then(Value::as_array).cloned().ok_or(e)?;
            let shifted: Vec<Value> = [dx, dy]
                .iter()
                .enumerate()
                .map(|(i, d)| match comps.get(i) {
                    Some(Value::String(x)) if x.trim().parse::<f64>().is_err() => json!(format!("({x}) + ({})", crate::tools::build::n(*d))),
                    Some(Value::String(x)) => json!(crate::tools::build::n(x.trim().parse::<f64>().unwrap_or(0.0) + d)),
                    Some(Value::Number(x)) => json!(crate::tools::build::n(x.as_f64().unwrap_or(0.0) + d)),
                    _ => json!(crate::tools::build::n(*d)),
                })
                .collect();
            t["translate"] = json!(shifted);
            t
        }
    };
    nested_set(s, "lesson_autofix", id, json!({"transform": t}))?;
    Ok(())
}

pub(super) fn fix_caption(s: &mut Session, id: &str) -> Result<Fix> {
    let scene = s.scene().clone();
    let Some(o) = find_object(&scene, id) else { return Ok(Fix::Gone) };
    let chars = o.get("text").and_then(Value::as_str).map_or(0, |t| t.chars().count()) as f64;
    let need = (chars / CHARS_PER_SEC).max(MIN_CAPTION_SECS);
    let tl = arr(&scene, "timeline");
    let Some(start) = tl.iter().filter(|a| action_target(a) == Some(id) && is_reveal(a)).map(|a| action_span(a).0).reduce(f64::min) else { return Ok(Fix::Gone) };
    let fade = tl.iter().filter(|a| action_target(a) == Some(id) && action_kind(a) == "fade_out" && action_span(a).0 >= start).map(|a| action_span(a).0).reduce(f64::min);
    let Some(fade) = fade else { return Ok(Fix::Stuck("the caption stays until the scene ends, so lengthen the scene (scene_settings duration)".into())) };
    let missing = need - (fade - start);
    if missing <= 1e-6 {
        return Ok(Fix::Gone);
    }
    let amount = ((missing + 0.05) * 10.0).ceil() / 10.0;
    call_nested(s, "lesson_autofix", "timeline_insert_time", json!({"at": r6(fade), "amount": amount}))?;
    Ok(Fix::Fixed(format!("caption `{id}` now stays {amount:.1}s longer (needs {need:.1}s to read)")))
}

/// Move text `t` (never the axes) clear of the tick labels of axes `ax` and of other text: the smallest
/// shift, tried up, down, left, right, that stays on the canvas and is clear at every moment the text is visible.
pub(super) fn fix_tick_overlap(s: &mut Session, t: &str, ax: &str) -> Result<Fix> {
    use crate::tools::lint::TICK_OVERLAP;
    let scene = s.scene().clone();
    if let Some(why) = anchored_text(&scene, t) {
        return Ok(Fix::Stuck(format!("{why} and overlaps the tick labels of `{ax}`; it stays attached, so move the object or its label by hand, or change the axes ranges")));
    }
    let Ok(typed) = check_scene(&scene) else { return Ok(Fix::Stuck("the scene is invalid".into())) };
    let (vw, vh) = viewport(&scene);
    let cp = Compiled::new(typed);
    // per sampled time: the text's box, every tick label box of any axes, every other text box
    struct Snap {
        text: Rect,
        ticks: Vec<Rect>,
        others: Vec<Rect>,
    }
    let mut snaps: Vec<Snap> = vec![];
    let mut touching = false;
    for tm in sample_times(&cp.scene) {
        let placed = placed_at(&cp, tm);
        let mine: Vec<&crate::geometry::Placed> = placed.iter().filter(|p| p.is_text && p.opacity >= 0.5 && p.id == t).collect();
        let Some(text) = mine.iter().map(|p| p.rect).reduce(|a, b| a.union(&b)) else { continue };
        let axes_like = |id: &str| find_object(&scene, id).is_some_and(|o| kind_of(o) == "axes");
        let ticks: Vec<Rect> = placed.iter().filter(|p| p.is_text && p.opacity >= 0.5 && axes_like(&p.id)).map(|p| p.rect).collect();
        let others: Vec<Rect> = placed.iter().filter(|p| p.is_text && p.opacity >= 0.5 && p.id != t && !axes_like(&p.id) && !p.id.is_empty()).map(|p| p.rect).collect();
        let own_ticks = placed.iter().filter(|p| p.is_text && p.opacity >= 0.5 && p.id == ax);
        for p in own_ticks {
            let small = p.rect.area().min(text.area());
            if small > 0.0 && p.rect.intersection_area(&text) > TICK_OVERLAP * small {
                touching = true;
            }
        }
        snaps.push(Snap { text, ticks, others });
    }
    if !touching {
        return Ok(Fix::Gone);
    }
    let clear = |dx: f64, dy: f64| -> bool {
        snaps.iter().all(|sn| {
            let r = Rect { x0: sn.text.x0 + dx, y0: sn.text.y0 + dy, x1: sn.text.x1 + dx, y1: sn.text.y1 + dy };
            r.x0 >= MARGIN && r.y0 >= MARGIN && r.x1 <= vw - MARGIN && r.y1 <= vh - MARGIN
                && sn.ticks.iter().all(|k| r.intersection_area(&Rect { x0: k.x0 - 8.0, y0: k.y0 - 8.0, x1: k.x1 + 8.0, y1: k.y1 + 8.0 }) <= 0.0)
                && sn.others.iter().all(|o| r.intersection_area(o) <= 0.15 * r.area().min(o.area()))
        })
    };
    let mut best: Option<(f64, f64, f64)> = None; // (distance, dx, dy)
    for (ux, uy) in [(0.0, -1.0), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0)] {
        for k in 1..=100 {
            let d = 3.0 * k as f64;
            if clear(ux * d, uy * d) {
                if best.is_none_or(|b| d < b.0) {
                    best = Some((d, ux * d, uy * d));
                }
                break;
            }
        }
    }
    match best {
        Some((_, dx, dy)) => match move_obj(s, t, dx, dy) {
            Ok(()) => Ok(Fix::Fixed(format!("moved `{t}` by ({dx:.0}, {dy:.0}) off the tick labels of `{ax}`"))),
            Err(e) => Ok(Fix::Stuck(e.0)),
        },
        None => Ok(Fix::Stuck(format!("no free place near `{t}` that avoids the tick labels of `{ax}`; move it by hand or shorten it"))),
    }
}

/// Why text/math `id` must never be translated: its position is derived from another object (a label attached to a
/// bar, point or vector, or text placed in the coordinates of axes).
pub(super) fn anchored_text(scene: &Value, id: &str) -> Option<String> {
    let o = find_object(scene, id)?;
    if !matches!(kind_of(o), "text" | "math") {
        return None;
    }
    if let Some(t) = o.get("anchored_to").and_then(Value::as_str) {
        return Some(format!("`{id}` is a label attached to `{t}`"));
    }
    o.get("on").and_then(Value::as_str).map(|on| format!("`{id}` is placed in the coordinates of axes `{on}`"))
}

/// The most one autofix move may displace an object, as a share of the frame side: beyond it the issue is reported.
pub(super) const MAX_MOVE: f64 = 0.15;

pub(super) fn fix_overlap(s: &mut Session, a: &str, b: &str) -> Result<Fix> {
    let scene = s.scene().clone();
    let pinned: Vec<(String, String)> = [a, b].iter().filter_map(|i| anchored_text(&scene, i).map(|w| (i.to_string(), w))).collect();
    // an axes object is never moved: the curves drawn on it would stay behind
    if [a, b].iter().any(|i| find_object(&scene, i).is_some_and(|o| kind_of(o) == "axes")) {
        return Ok(Fix::Stuck("one of the two is an axes object, which autofix does not move; move the text instead".into()));
    }
    let Ok(typed) = check_scene(&scene) else { return Ok(Fix::Stuck("the scene is invalid".into())) };
    let (vw, vh) = viewport(&scene);
    let cp = Compiled::new(typed);
    // per sampled time at which the text is on screen: the boxes of `a`, `b` and every other visible text
    struct Snap {
        a: Option<Rect>,
        b: Option<Rect>,
        others: Vec<Rect>,
        hit: bool,
    }
    let (ia, ib) = (vec![a.to_string()], vec![b.to_string()]);
    let mut snaps: Vec<Snap> = vec![];
    for tm in sample_times(&cp.scene) {
        let (ra, rb) = (rect_at(&cp, tm, &ia, 0.5), rect_at(&cp, tm, &ib, 0.5));
        if ra.is_none() && rb.is_none() {
            continue;
        }
        let hit = matches!((ra, rb), (Some(x), Some(y)) if x.area().min(y.area()) > 0.0 && x.intersection_area(&y) > 0.15 * x.area().min(y.area()));
        let others: Vec<Rect> = placed_at(&cp, tm).iter().filter(|p| p.is_text && p.opacity >= 0.5 && !p.id.is_empty() && p.id != a && p.id != b).map(|p| p.rect).collect();
        snaps.push(Snap { a: ra, b: rb, others, hit });
    }
    // an overlap that never shows on screen (the two are not visible together) is nothing to fix
    if !snaps.iter().any(|sn| sn.hit) {
        return Ok(Fix::Gone);
    }
    // (moving id, dx, dy): the smallest shift in each direction that clears the partner at every moment they overlap
    let mut cands: Vec<(String, f64, f64)> = vec![];
    for (mv, other_is_b) in [(a, true), (b, false)] {
        if pinned.iter().any(|(p, _)| p == mv) {
            continue;
        }
        for (ux, uy) in [(0.0, -1.0), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0)] {
            let mut need = 0.0f64;
            for sn in snaps.iter().filter(|sn| sn.hit) {
                let (m, o) = if other_is_b { (sn.a.unwrap(), sn.b.unwrap()) } else { (sn.b.unwrap(), sn.a.unwrap()) };
                let d = match (ux as i32, uy as i32) {
                    (0, -1) => m.y1 - o.y0,
                    (0, 1) => o.y1 - m.y0,
                    (-1, 0) => m.x1 - o.x0,
                    _ => o.x1 - m.x0,
                } + MARGIN;
                need = need.max(d);
            }
            cands.push((mv.to_string(), ux * need, uy * need));
        }
    }
    let mut why = if pinned.is_empty() {
        String::from("no free place on the canvas")
    } else {
        format!("{}; it stays attached, so move the other text, the object or its label by hand", pinned.iter().map(|(_, w)| w.as_str()).collect::<Vec<_>>().join(" and "))
    };
    // the smallest displacement first; captions stay where they are when anything else can move
    cands.sort_by(|x, y| is_caption(&scene, &x.0).cmp(&is_caption(&scene, &y.0)).then((x.1.abs() + x.2.abs()).partial_cmp(&(y.1.abs() + y.2.abs())).unwrap_or(std::cmp::Ordering::Equal)));
    let mut too_far = false;
    for (id, dx, dy) in cands {
        if dx.abs() > MAX_MOVE * vw || dy.abs() > MAX_MOVE * vh {
            too_far = true;
            continue;
        }
        let mine_is_a = id == a;
        let ok = snaps.iter().all(|sn| {
            let (mine, partner) = if mine_is_a { (sn.a, sn.b) } else { (sn.b, sn.a) };
            let Some(m) = mine else { return true };
            let r = Rect { x0: m.x0 + dx, y0: m.y0 + dy, x1: m.x1 + dx, y1: m.y1 + dy };
            r.x0 >= MARGIN && r.y0 >= MARGIN && r.x1 <= vw - MARGIN && r.y1 <= vh - MARGIN
                && partner.is_none_or(|p| r.intersection_area(&p) <= 0.05 * r.area().min(p.area()))
                && sn.others.iter().all(|o| r.intersection_area(o) <= 0.05 * r.area().min(o.area()) || m.intersection_area(o) > 0.05 * m.area().min(o.area()))
        });
        if !ok {
            continue;
        }
        match move_obj(s, &id, dx, dy) {
            Ok(()) => return Ok(Fix::Fixed(format!("moved `{id}` by ({dx:.0}, {dy:.0}) so `{a}` and `{b}` no longer overlap"))),
            Err(e) => why = e.0,
        }
    }
    if too_far && why == "no free place on the canvas" {
        why = format!("separating them would move a text more than {:.0}% of the frame; rearrange `{a}` and `{b}` by hand", MAX_MOVE * 100.0);
    }
    Ok(Fix::Stuck(why))
}

/// Set or shrink the `max_width` of text `id` so its lines fit between the canvas margins, keeping the alignment point.
pub(super) fn wrap_text_in(s: &mut Session, id: &str, r: &Rect, vw: f64) -> Result<Option<Fix>> {
    let Some(o) = find_object(s.scene(), id).cloned() else { return Ok(None) };
    let align = o.get("align").and_then(Value::as_str).unwrap_or("left");
    let cx = (r.x0 + r.x1) / 2.0;
    let room = match align {
        "center" => 2.0 * (cx - MARGIN).min(vw - MARGIN - cx),
        "right" => r.x1 - MARGIN,
        _ => vw - MARGIN - r.x0,
    };
    let widest = r.x1 - r.x0;
    let cur = o.get("max_width").and_then(Value::as_f64).unwrap_or(f64::MAX);
    let new = (room.min(widest.max(0.0)).min(cur) * 0.98).floor();
    let size = o.get("size").and_then(Value::as_f64).unwrap_or(28.0);
    // below a few characters wide it cannot wrap usefully (leave it to moving or shrinking)
    if new < size * 3.0 || new >= cur.min(widest) - 0.5 {
        return Ok(None);
    }
    match nested_set(s, "lesson_autofix", id, json!({"max_width": new})) {
        Ok(_) => Ok(Some(Fix::Fixed(format!("text `{id}` wraps at {new:.0} units (it ran past the side of the canvas)")))),
        Err(_) => Ok(None),
    }
}

/// Why moving `ids` (a target and its descendants) with a static translate would break them, if it would: they sit in
/// the maths space of axes outside the moved set, or their geometry is an expression over variables.
pub(super) fn anchored(scene: &Value, ids: &[String]) -> Option<String> {
    fn exprs(v: &Value, out: &mut bool) {
        match v {
            Value::String(t) if t.trim().parse::<f64>().is_err() => *out = true,
            Value::Array(a) => a.iter().for_each(|x| exprs(x, out)),
            _ => {}
        }
    }
    for id in ids {
        let Some(o) = find_object(scene, id) else { continue };
        let kind = kind_of(o);
        if kind == "group" || kind == "text" || kind == "math" {
            continue;
        }
        let mut driven = false;
        for f in ["points", "from", "to", "center", "at", "x", "y", "graph"] {
            if let Some(v) = o.get(f) {
                exprs(v, &mut driven);
            }
        }
        if driven {
            return Some(format!("`{id}` is a {kind} whose geometry depends on variables or other objects"));
        }
        if let Some(on) = o.get("on").and_then(Value::as_str) {
            if on != "canvas" && !ids.iter().any(|i| i == on) {
                return Some(format!("`{id}` is drawn in the coordinates of axes `{on}`"));
            }
        }
    }
    None
}

/// How far (in canvas units) `ids` stick out of the safe area over the object's whole motion: the union of every
/// sampled box (dense, so a falling or sliding object is covered) and the single worst box, `None` when nothing is out.
fn motion_extent(scene: &Value, ids: &[String], vw: f64, vh: f64) -> Option<(Rect, Rect)> {
    let typed = check_scene(scene).ok()?;
    let cp = Compiled::new(typed);
    let d = cp.scene.duration.max(0.0);
    let step = (d / 200.0).max(0.05);
    let mut times = sample_times(&cp.scene);
    let mut t = 0.0;
    while t <= d + 1e-9 {
        times.push(t);
        t += step;
    }
    let mut worst: Option<(f64, Rect)> = None;
    let mut union: Option<Rect> = None;
    for tm in times {
        if let Some(r) = rect_at(&cp, tm, ids, 0.05) {
            union = Some(union.map_or(r, |u| u.union(&r)));
            let over = (-r.x0).max(r.x1 - vw).max(-r.y0).max(r.y1 - vh);
            if over > 2.0 && worst.as_ref().is_none_or(|w| over > w.0) {
                worst = Some((over, r));
            }
        }
    }
    Some((union?, worst?.1))
}

/// The smallest translation that brings `r` inside the margins (zero on an axis that already fits).
fn nudge_into(r: &Rect, vw: f64, vh: f64) -> (f64, f64) {
    let dx = if r.x0 < MARGIN { MARGIN - r.x0 } else if r.x1 > vw - MARGIN { vw - MARGIN - r.x1 } else { 0.0 };
    let dy = if r.y0 < MARGIN { MARGIN - r.y0 } else if r.y1 > vh - MARGIN { vh - MARGIN - r.y1 } else { 0.0 };
    (dx, dy)
}

/// A nudge up to this share of the shorter canvas side is preferred to shrinking the text.
const NUDGE_OK: f64 = 0.06;

pub(super) fn fix_off_canvas(s: &mut Session, id: &str) -> Result<Fix> {
    let scene = s.scene().clone();
    let Some(o) = find_object(&scene, id) else { return Ok(Fix::Gone) };
    if check_scene(&scene).is_err() {
        return Ok(Fix::Stuck("the scene is invalid".into()));
    }
    let (vw, vh) = viewport(&scene);
    let is_text = matches!(kind_of(o), "text" | "math");
    // what to move: the text itself, otherwise the whole group it belongs to
    let mut target = id.to_string();
    if kind_of(o) != "text" {
        while let Some(g) = owner_of(&scene, &target) {
            target = g;
        }
    }
    let tk = find_object(&scene, &target).map(kind_of).unwrap_or("").to_string();
    if ["axes", "graph", "derivative_graph", "tangent", "trace"].contains(&tk.as_str()) {
        return Ok(Fix::Stuck(format!("`{id}` is a {tk}: moving it alone would break its link to the axes; resize the figure instead")));
    }
    let ids = descendants(&scene, &target);
    let own = vec![id.to_string()];
    let measure = |sc: &Value, who: &[String]| motion_extent(sc, who, vw, vh);
    if measure(&scene, &ids).is_none() {
        return Ok(Fix::Gone);
    }
    let mut did: Vec<String> = vec![];
    // 1. text and formulas shrink first (down to a floor), only as much as needed to get by with a small nudge
    if is_text {
        let size = o.get("size").and_then(Value::as_f64).unwrap_or(28.0);
        let aud = scene.get("audience").and_then(Value::as_str);
        let aud_min = (prayog_core::audience::sizes(aud).min_text as f64 * vw.min(vh) / 720.0).ceil();
        let floor = (0.7 * size).max(aud_min).min(size);
        let fits = |sc: &Value| -> bool {
            let Some((u, w)) = measure(sc, &own) else { return true };
            let safe = |r: &Rect| r.x1 - r.x0 <= vw - 2.0 * MARGIN && r.y1 - r.y0 <= vh - 2.0 * MARGIN;
            let r = if safe(&u) { u } else { w };
            let (dx, dy) = nudge_into(&r, vw, vh);
            safe(&r) && dx.abs().max(dy.abs()) <= NUDGE_OK * vw.min(vh)
        };
        let mut cur = size;
        let mut sc = scene.clone();
        while cur > floor + 0.01 && !fits(&sc) {
            cur = (cur * 0.95).max(floor);
            if nested_set(s, "lesson_autofix", id, json!({"size": r6(cur)})).is_err() {
                break;
            }
            sc = s.scene().clone();
        }
        if cur < size - 0.01 {
            did.push(format!("`{id}` shrunk from size {size:.0} to {cur:.1}"));
        }
    }
    let scene = s.scene().clone();
    let Some((union, worst)) = measure(&scene, &ids) else {
        return Ok(if did.is_empty() { Fix::Gone } else { Fix::Fixed(did.join("; ")) });
    };
    // 2. still wider than the safe area: wrap plain caption text as a last resort
    let r = if union.x1 - union.x0 <= vw - 2.0 * MARGIN && union.y1 - union.y0 <= vh - 2.0 * MARGIN { union } else { worst };
    if tk == "text" && (r.x1 - r.x0) > vw - 2.0 * MARGIN && find_object(&scene, &target).is_some_and(|t| matches!(t.get("role").and_then(Value::as_str), None | Some("caption"))) {
        if let Some(fix) = wrap_text_in(s, &target, &r, vw)? {
            return Ok(fix);
        }
    }
    if let Some(why) = anchored(&scene, &ids) {
        return Ok(Fix::Stuck(format!("{why}: moving it would detach it from what it follows; resize or move the figure it belongs to (axes rect or ranges), or make it smaller")));
    }
    if let Some(why) = anchored_text(&scene, &target) {
        return Ok(if did.is_empty() { Fix::Stuck(format!("{why} and runs off the canvas; it stays attached, so move the object it labels or shorten the label")) } else { Fix::Fixed(did.join("; ")) });
    }
    if r.x1 - r.x0 > vw - 2.0 * MARGIN || r.y1 - r.y0 > vh - 2.0 * MARGIN {
        return Ok(Fix::Stuck(format!("`{target}` is larger than the canvas ({:.0} x {:.0}); shorten the text or make it smaller", r.x1 - r.x0, r.y1 - r.y0)));
    }
    // 3. the smallest nudge back inside, over the whole motion
    let (dx, dy) = nudge_into(&r, vw, vh);
    if dx.abs() < 0.5 && dy.abs() < 0.5 {
        return Ok(if did.is_empty() { Fix::Gone } else { Fix::Fixed(did.join("; ")) });
    }
    match move_obj(s, &target, dx, dy) {
        Ok(()) => {
            did.push(format!("moved `{target}` by ({dx:.0}, {dy:.0}) back onto the canvas"));
            Ok(Fix::Fixed(did.join("; ")))
        }
        Err(e) => Ok(Fix::Stuck(e.0)),
    }
}

pub(super) fn fix_tiny_text(s: &mut Session, id: &str) -> Result<Fix> {
    let (vw, vh) = viewport(s.scene());
    let min = (MIN_TEXT * vw.min(vh) / 720.0).ceil();
    let Some(o) = find_object(s.scene(), id) else { return Ok(Fix::Gone) };
    if o.get("size").and_then(Value::as_f64).unwrap_or(0.0) >= min {
        return Ok(Fix::Gone);
    }
    nested_set(s, "lesson_autofix", id, json!({"size": min}))?;
    Ok(Fix::Fixed(format!("text `{id}` raised to size {min}")))
}

/// Raise text (or the tick labels of axes) to the minimum for the scene's audience.
pub(super) fn fix_audience_size(s: &mut Session, id: &str) -> Result<Fix> {
    let (vw, vh) = viewport(s.scene());
    let aud = s.scene().get("audience").and_then(Value::as_str).map(String::from);
    let min = (prayog_core::audience::sizes(aud.as_deref()).min_text as f64 * vw.min(vh) / 720.0).ceil();
    let Some(o) = find_object(s.scene(), id) else { return Ok(Fix::Gone) };
    let field = if kind_of(o) == "axes" { "tick_label_size" } else { "size" };
    if o.get(field).and_then(Value::as_f64).unwrap_or(0.0) >= min {
        return Ok(Fix::Gone);
    }
    nested_set(s, "lesson_autofix", id, json!({ field: min }))?;
    Ok(Fix::Fixed(format!("`{id}` {field} raised to {min}")))
}
