//! Fixers for the frame-quality lints `text_over_curve` and `empty_frame` (`lone_glyph` has none: which figure a lone
//! character belongs to is a judgement call).
use super::autofix::Fix;
use super::fixes::{anchored_text, move_obj};
use super::{viewport, MARGIN};
use crate::geometry::{placed_at, Rect};
use crate::outcome::Result;
use crate::registry::call_nested;
use crate::scene::{action_span, arr, is_reveal, kind_of};
use crate::session::{check_scene, Session};
use crate::tools::anim::r6;
use crate::tools::lint_quality::{empty_spans, is_axes, length_inside, vector_labels, CURVE_INSIDE, QUALITY_STEP};
use lemma_core::{frame_compiled, Compiled, Item};
use serde_json::json;

/// How long the next reveal starts before the previous content has finished fading out.
const OVERLAP: f64 = 0.2;

/// Move text `t` clear of curve `c`: the smallest shift, tried up, down, left, right, that stays on the canvas, keeps
/// every drawn curve off the text and creates no new text overlap, at every moment the text is visible.
pub(super) fn fix_text_over_curve(s: &mut Session, t: &str, c: &str) -> Result<Fix> {
    let scene = s.scene().clone();
    let Ok(typed) = check_scene(&scene) else { return Ok(Fix::Stuck("the scene is invalid".into())) };
    let (vw, vh) = viewport(&scene);
    let cp = Compiled::new(typed);
    let duration = cp.scene.duration;
    let curve_ids: Vec<String> = arr(&scene, "objects").iter().filter(|o| matches!(kind_of(o), "graph" | "parametric" | "derivative_graph")).map(|o| crate::scene::obj_id(o).to_string()).collect();
    let vec_labels = vector_labels(&scene);
    struct Snap {
        text: Rect,
        curves: Vec<Vec<[f32; 2]>>,
        others: Vec<Rect>,
    }
    let mut snaps: Vec<Snap> = vec![];
    let mut touching = false;
    let mut tm = 0.0;
    while tm <= duration + 1e-9 {
        let placed = placed_at(&cp, tm);
        let mine = placed.iter().filter(|p| p.is_text && p.opacity >= 0.5 && p.id == t).map(|p| p.rect).reduce(|a, b| a.union(&b));
        if let Some(text) = mine {
            let curves: Vec<Vec<[f32; 2]>> = frame_compiled(&cp, tm)
                .into_iter()
                .filter_map(|it| match it {
                    Item::Path { id, points, opacity, closed: false, .. } if opacity >= 0.5 && curve_ids.contains(&id) && id != t => Some(points),
                    _ => None,
                })
                .collect();
            let others: Vec<Rect> = placed.iter().filter(|p| p.is_text && p.opacity >= 0.5 && p.id != t && !p.id.is_empty() && !is_axes(&scene, &p.id) && !vec_labels.contains(&p.id)).map(|p| p.rect).collect();
            let h = (text.y1 - text.y0).max(1.0);
            if frame_compiled(&cp, tm).iter().any(|it| matches!(it, Item::Path { id, points, opacity, closed: false, .. } if id == c && *opacity >= 0.5 && length_inside(points, &text) > CURVE_INSIDE * h)) {
                touching = true;
            }
            snaps.push(Snap { text, curves, others });
        }
        tm += QUALITY_STEP;
    }
    if !touching {
        return Ok(Fix::Gone);
    }
    if let Some(why) = anchored_text(&scene, t) {
        return Ok(Fix::Stuck(format!("{why} and lies on the curve `{c}`; it stays attached, so move the object or its label by hand")));
    }
    let clear = |dx: f64, dy: f64| -> bool {
        snaps.iter().all(|sn| {
            let r = Rect { x0: sn.text.x0 + dx, y0: sn.text.y0 + dy, x1: sn.text.x1 + dx, y1: sn.text.y1 + dy };
            let h = (r.y1 - r.y0).max(1.0);
            // a margin keeps it clear of the line, not just barely off it
            let pad = Rect { x0: r.x0 - 4.0, y0: r.y0 - 4.0, x1: r.x1 + 4.0, y1: r.y1 + 4.0 };
            r.x0 >= MARGIN && r.y0 >= MARGIN && r.x1 <= vw - MARGIN && r.y1 <= vh - MARGIN
                && sn.curves.iter().all(|p| length_inside(p, &pad) <= 0.25 * CURVE_INSIDE * h)
                && sn.others.iter().all(|o| r.intersection_area(o) <= 0.0)
        })
    };
    let mut best: Option<(f64, f64, f64)> = None;
    for (ux, uy) in [(0.0, -1.0), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0)] {
        for k in 1..=150 {
            let d = 4.0 * k as f64;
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
            Ok(()) => Ok(Fix::Fixed(format!("moved `{t}` by ({dx:.0}, {dy:.0}) off the curve `{c}`"))),
            Err(e) => Ok(Fix::Stuck(e.0)),
        },
        None => Ok(Fix::Stuck(format!("no free place near `{t}` that clears the curve `{c}`; move it by hand or shorten it"))),
    }
}

/// Close a mid-scene empty frame: start the reveal that ends it `OVERLAP` s before the previous content has gone, and pull
/// everything after it along.
pub(super) fn fix_empty_frame(s: &mut Session) -> Result<Fix> {
    let scene = s.scene().clone();
    let Ok(typed) = check_scene(&scene) else { return Ok(Fix::Stuck("the scene is invalid".into())) };
    let cp = Compiled::new(typed);
    let spans = empty_spans(&cp, cp.scene.duration);
    let Some(&(a, b)) = spans.first() else { return Ok(Fix::Gone) };
    // the reveal that ends the gap: the latest one that has started by `b` and is still running or ending then
    let next = arr(&scene, "timeline")
        .iter()
        .filter(|x| is_reveal(x))
        .map(action_span)
        .filter(|&(st, en)| st <= b + 1e-6 && en >= b - 1e-6)
        .map(|(st, _)| st)
        .reduce(f64::max);
    let Some(st) = next else { return Ok(Fix::Stuck("nothing is revealed at the end of the gap".into())) };
    let amount = st - (a - OVERLAP).max(0.0);
    if amount <= 1e-6 {
        return Ok(Fix::Stuck("the next reveal already starts before the gap; keep one object on screen instead".into()));
    }
    // shift what comes after, from the reveal on (never before 0)
    let amount = amount.min(st);
    call_nested(s, "lesson_autofix", "timeline_insert_time", json!({"at": r6(st), "amount": -r6(amount)}))?;
    Ok(Fix::Fixed(format!("empty frame {a:.1}s to {b:.1}s closed: the next reveal starts {amount:.1}s earlier, overlapping the fade-out")))
}
