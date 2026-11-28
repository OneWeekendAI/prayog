use crate::tools::anim::r3;
use crate::tools::build::nested_set;
use crate::tools::group::{descendants, owner_of};
use crate::geometry::Rect;
use crate::outcome::Result;
use crate::scene::{arr, find_object, kind_of, obj_id};
use crate::session::{check_scene, Session};
use prayog_core::Compiled;
use serde_json::{json, Value};
use super::viewport;
use super::autofix::*;
use super::fixes::*;

/// `small_content` / `off_centre`: resize and recentre the axes everything is drawn on (what is attached to them
/// follows), or translate a free group. Anything placed on the canvas over the axes would not follow, so that is reported.
pub(super) fn fix_composition(s: &mut Session, code: &str) -> Result<Fix> {
    use crate::tools::lint_layout::{is_small, off_centre_shift, runs};
    let scene = s.scene().clone();
    let Ok(typed) = check_scene(&scene) else { return Ok(Fix::Stuck("the scene is invalid".into())) };
    let (vw, vh) = viewport(&scene);
    let cp = Compiled::new(typed);
    let duration = cp.scene.duration;
    let found = if code == "small_content" { runs(&cp, &scene, duration, &|b| is_small(b, vw, vh)) } else { runs(&cp, &scene, duration, &|b| off_centre_shift(b, vw).is_some()) };
    let Some(first) = found.first() else { return Ok(Fix::Gone) };
    let (r, ids) = (first.rect, first.ids.clone());
    // the axes the content is drawn on: the axes themselves and whatever has `on`
    let axes_of = |id: &str| -> Option<String> {
        let o = find_object(&scene, id)?;
        // the hidden "canvas" frame is the page itself, not a figure that can be resized
        if kind_of(o) == "axes" { Some(id.to_string()) } else { o.get("on").and_then(Value::as_str).filter(|on| *on != "canvas").map(String::from) }
    };
    let owners: Vec<Option<String>> = ids.iter().map(|i| axes_of(i)).collect();
    let mut axes: Vec<String> = owners.iter().flatten().cloned().collect();
    axes.sort();
    axes.dedup();
    let target = [vw * 0.06, vh * 0.12, vw * 0.88, vh * 0.70];
    let tcx = target[0] + target[2] / 2.0;
    let tcy = target[1] + target[3] / 2.0;
    let (w, h) = (r.x1 - r.x0, r.y1 - r.y0);
    let (cx, cy) = ((r.x0 + r.x1) / 2.0, (r.y0 + r.y1) / 2.0);
    // the new box: scale about its centre and move the centre to the middle of the target area (small), or just move horizontally (off-centre)
    let (k, dx, dy) = if code == "small_content" {
        let k = (target[2] / w).min(target[3] / h).min(3.0);
        if k < 1.05 {
            return Ok(Fix::Stuck("the picture cannot be enlarged inside the safe area".into()));
        }
        (k, tcx - cx, tcy - cy)
    } else {
        (1.0, vw / 2.0 - cx, 0.0)
    };
    if axes.is_empty() {
        return move_free_figure(s, &scene, &ids, code, dx, dy);
    }
    // something drawn on the canvas over the picture would not follow a resize or move of the axes
    let boxes = crate::geometry::object_boxes(&scene).unwrap_or_default();
    let mut free_tops: Vec<String> = vec![];
    let grown = Rect { x0: r.x0 - 0.05 * w, y0: r.y0 - 0.05 * h, x1: r.x1 + 0.05 * w, y1: r.y1 + 0.05 * h };
    for o in arr(&scene, "objects") {
        let id = obj_id(o);
        let kind = kind_of(o);
        if kind == "group" || axes_of(id).as_ref().is_some_and(|a| axes.contains(a)) || o.get("role").and_then(Value::as_str).is_some_and(|r| r == "caption" || r == "title") {
            continue;
        }
        if boxes.get(id).is_some_and(|b| b.intersection_area(&grown) > 0.0) {
            // a free group moves along with the axes when the picture is only shifted; anything else is left to the author
            let mut top = id.to_string();
            while let Some(g) = owner_of(&scene, &top) {
                top = g;
            }
            let all = descendants(&scene, &top);
            let free = code == "off_centre" && anchored(&scene, &all).is_none() && !all.iter().any(|i| anchored_text(&scene, i).is_some());
            if !free {
                return Ok(Fix::Stuck(format!("`{id}` is drawn on the canvas over the picture and would not follow if the axes were resized or moved; move it by hand")));
            }
            if !free_tops.contains(&top) {
                free_tops.push(top);
            }
        }
    }
    // the picture's new place must be clear of everything else that stays where it is (at any time in the scene)
    let newbox = Rect { x0: tcx_of(r.x0, cx, k, dx), y0: tcx_of(r.y0, cy, k, dy), x1: tcx_of(r.x1, cx, k, dx), y1: tcx_of(r.y1, cy, k, dy) };
    let moving: Vec<String> = free_tops.iter().flat_map(|t| descendants(&scene, t)).collect();
    for o in arr(&scene, "objects") {
        let id = obj_id(o);
        if kind_of(o) == "group" || moving.iter().any(|m| m == id) || axes_of(id).as_ref().is_some_and(|a| axes.contains(a)) || o.get("role").and_then(Value::as_str).is_some_and(|r| r == "caption" || r == "title") {
            continue;
        }
        if boxes.get(id).is_some_and(|b| b.intersection_area(&newbox) > 0.0) {
            return Ok(Fix::Stuck(format!("`{id}` is placed where the picture would go; rearrange it by hand")));
        }
    }
    for t in &free_tops {
        if let Err(e) = move_obj(s, t, dx, dy) {
            return Ok(Fix::Stuck(e.0));
        }
    }
    let mut did = vec![];
    for ax in &axes {
        let Some(rect) = find_object(&scene, ax).and_then(|o| o.get("rect")).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_f64).collect::<Vec<_>>()) else { continue };
        if rect.len() != 4 {
            continue;
        }
        let nr = [tcx_of(rect[0], cx, k, dx), tcx_of(rect[1], cy, k, dy), rect[2] * k, rect[3] * k].map(r3);
        if let Err(e) = nested_set(s, "lesson_autofix", ax, json!({"rect": nr})) {
            return Ok(Fix::Stuck(e.0));
        }
        did.push(format!("`{ax}`"));
    }
    if did.is_empty() {
        return Ok(Fix::Stuck("no axes rect to change".into()));
    }
    Ok(Fix::Fixed(if code == "small_content" {
        format!("enlarged {} by {k:.2}x and centred it (everything on the axes follows)", did.join(", "))
    } else {
        format!("moved {} by {dx:.0} to centre the picture", did.join(", "))
    }))
}

/// The picture is free objects on the canvas (no axes): translate their top-level groups to centre them.
fn move_free_figure(s: &mut Session, scene: &Value, ids: &[String], code: &str, dx: f64, dy: f64) -> Result<Fix> {
    // free objects on the canvas
    if code == "small_content" {
        return Ok(Fix::Stuck("the picture is made of free shapes on the canvas: build it larger, or put it on axes or a frame so it can be resized".into()));
    }
    let mut tops: Vec<String> = vec![];
    for i in ids {
        let mut t = i.clone();
        while let Some(g) = owner_of(scene, &t) {
            t = g;
        }
        if !tops.contains(&t) {
            tops.push(t);
        }
    }
    let all: Vec<String> = tops.iter().flat_map(|t| descendants(scene, t)).collect();
    if let Some(why) = anchored(scene, &all) {
        return Ok(Fix::Stuck(format!("{why}: moving it would detach it; resize or move the figure it belongs to")));
    }
    if let Some(why) = all.iter().find_map(|i| anchored_text(scene, i)) {
        return Ok(Fix::Stuck(format!("{why}: it stays attached, so move the axes it sits on instead")));
    }
    for t in &tops {
        if let Err(e) = move_obj(s, t, dx, dy) {
            return Ok(Fix::Stuck(e.0));
        }
    }
    Ok(Fix::Fixed(format!("moved {} by ({dx:.0}, {dy:.0}) to centre it", tops.iter().map(|t| format!("`{t}`")).collect::<Vec<_>>().join(", "))))
}

/// A coordinate scaled by `k` about `c`, then shifted by `d`.
pub(super) fn tcx_of(v: f64, c: f64, k: f64, d: f64) -> f64 {
    c + (v - c) * k + d
}
