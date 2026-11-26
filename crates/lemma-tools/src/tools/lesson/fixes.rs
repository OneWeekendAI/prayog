use crate::tools::anim::r6;
use crate::tools::build::{nested_set, transform_moved};
use crate::tools::group::{descendants, owner_of};
use crate::tools::lint::{CHARS_PER_SEC, MIN_CAPTION_SECS, MIN_TEXT};
use crate::geometry::{placed_at, sample_times, Rect};
use crate::outcome::Result;
use crate::registry::call_nested;
use crate::scene::{require_object, action_kind, action_span, action_target, arr, find_object, is_reveal, kind_of};
use crate::session::{check_scene, Session};
use lemma_core::Compiled;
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
    let t = transform_moved(&cur, dx, dy)?;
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
    let (ia, ib) = (vec![a.to_string()], vec![b.to_string()]);
    let mut found = None;
    for tm in sample_times(&cp.scene) {
        if let (Some(ra), Some(rb)) = (rect_at(&cp, tm, &ia, 0.5), rect_at(&cp, tm, &ib, 0.5)) {
            let small = ra.area().min(rb.area());
            if small > 0.0 && ra.intersection_area(&rb) > 0.15 * small {
                found = Some((ra, rb));
                break;
            }
        }
    }
    let Some((ra, rb)) = found else { return Ok(Fix::Gone) };
    // (id, dx, dy, resulting rect)
    let mut cands: Vec<(String, f64, f64)> = vec![];
    let ((up_id, up), (dn_id, dn)) = if ra.center()[1] <= rb.center()[1] { ((a, ra), (b, rb)) } else { ((b, rb), (a, ra)) };
    let dy = up.y1 - dn.y0 + MARGIN;
    cands.push((dn_id.to_string(), 0.0, dy));
    cands.push((up_id.to_string(), 0.0, -dy));
    let ((l_id, l), (r_id, r)) = if ra.center()[0] <= rb.center()[0] { ((a, ra), (b, rb)) } else { ((b, rb), (a, ra)) };
    let dx = l.x1 - r.x0 + MARGIN;
    cands.push((r_id.to_string(), dx, 0.0));
    cands.push((l_id.to_string(), -dx, 0.0));
    // captions stay where they are when anything else can move
    cands.sort_by_key(|(id, _, _)| is_caption(&scene, id));
    // a label attached to another object never moves: the free text it collides with does
    cands.retain(|(id, _, _)| !pinned.iter().any(|(p, _)| p == id));
    let mut why = if pinned.is_empty() {
        String::from("no free place on the canvas")
    } else {
        format!("{}; it stays attached, so move the other text, the object or its label by hand", pinned.iter().map(|(_, w)| w.as_str()).collect::<Vec<_>>().join(" and "))
    };
    for (id, dx, dy) in cands {
        let r = if id == a { ra } else { rb };
        let (x0, y0, x1, y1) = (r.x0 + dx, r.y0 + dy, r.x1 + dx, r.y1 + dy);
        if x0 < MARGIN || y0 < MARGIN || x1 > vw - MARGIN || y1 > vh - MARGIN {
            continue;
        }
        match move_obj(s, &id, dx, dy) {
            Ok(()) => return Ok(Fix::Fixed(format!("moved `{id}` by ({dx:.0}, {dy:.0}) so `{a}` and `{b}` no longer overlap"))),
            Err(e) => why = e.0,
        }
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

pub(super) fn fix_off_canvas(s: &mut Session, id: &str) -> Result<Fix> {
    let scene = s.scene().clone();
    let Some(o) = find_object(&scene, id) else { return Ok(Fix::Gone) };
    let Ok(typed) = check_scene(&scene) else { return Ok(Fix::Stuck("the scene is invalid".into())) };
    let (vw, vh) = viewport(&scene);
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
    if let Some(why) = anchored(&scene, &ids) {
        return Ok(Fix::Stuck(format!("{why}: moving it would detach it from what it follows; resize or move the figure it belongs to (axes rect or ranges), or make it smaller")));
    }
    let cp = Compiled::new(typed);
    let mut worst: Option<(f64, Rect)> = None;
    for tm in sample_times(&cp.scene) {
        if let Some(r) = rect_at(&cp, tm, &ids, 0.05) {
            let over = (-r.x0).max(r.x1 - vw).max(-r.y0).max(r.y1 - vh);
            if over > 2.0 && worst.as_ref().is_none_or(|w| over > w.0) {
                worst = Some((over, r));
            }
        }
    }
    let Some((_, r)) = worst else { return Ok(Fix::Gone) };
    // text sticking out sideways: wrap it (set or shrink `max_width`) before moving anything
    if tk == "text" && (r.x0 < MARGIN || r.x1 > vw - MARGIN) {
        if let Some(fix) = wrap_text_in(s, &target, &r, vw)? {
            return Ok(fix);
        }
    }
    if let Some(why) = anchored_text(&scene, &target) {
        return Ok(Fix::Stuck(format!("{why} and runs off the canvas; it stays attached, so move the object it labels or shorten the label")));
    }
    if r.x1 - r.x0 > vw - 2.0 * MARGIN || r.y1 - r.y0 > vh - 2.0 * MARGIN {
        return Ok(Fix::Stuck(format!("`{target}` is larger than the canvas ({:.0} x {:.0}); shorten the text or make it smaller", r.x1 - r.x0, r.y1 - r.y0)));
    }
    let dx = if r.x0 < MARGIN { MARGIN - r.x0 } else if r.x1 > vw - MARGIN { vw - MARGIN - r.x1 } else { 0.0 };
    let dy = if r.y0 < MARGIN { MARGIN - r.y0 } else if r.y1 > vh - MARGIN { vh - MARGIN - r.y1 } else { 0.0 };
    match move_obj(s, &target, dx, dy) {
        Ok(()) => Ok(Fix::Fixed(format!("moved `{target}` by ({dx:.0}, {dy:.0}) back onto the canvas"))),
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
    let min = (lemma_core::audience::sizes(aud.as_deref()).min_text as f64 * vw.min(vh) / 720.0).ceil();
    let Some(o) = find_object(s.scene(), id) else { return Ok(Fix::Gone) };
    let field = if kind_of(o) == "axes" { "tick_label_size" } else { "size" };
    if o.get(field).and_then(Value::as_f64).unwrap_or(0.0) >= min {
        return Ok(Fix::Gone);
    }
    nested_set(s, "lesson_autofix", id, json!({ field: min }))?;
    Ok(Fix::Fixed(format!("`{id}` {field} raised to {min}")))
}
