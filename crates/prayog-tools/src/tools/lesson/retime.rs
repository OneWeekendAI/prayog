use crate::tools::anim::{r3, r6};
use crate::tools::lint::{CHARS_PER_SEC, MIN_CAPTION_SECS};
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::call_nested;
use crate::scene::{action_kind, action_span, action_target, arr, is_reveal, kind_of, obj_id};
use crate::session::Session;
use serde_json::{json, Value};
use super::{short,RetimeArgs};
use super::autofix::*;

/// Pad after the reading time: the caption fades in over 0.4 s and needs a moment before it fades out.
pub(super) const PAD: f64 = 0.6;

pub(super) fn lesson_retime(s: &mut Session, a: RetimeArgs) -> Result<Outcome> {
    let cps = match (a.chars_per_sec, a.wpm) {
        (Some(_), Some(_)) => return Err("give chars_per_sec or wpm, not both".into()),
        (Some(c), None) if (3.0..=40.0).contains(&c) => c,
        (Some(c), None) => return Err(ToolError(format!("chars_per_sec {c} must be between 3 and 40"))),
        (None, Some(w)) if (30.0..=400.0).contains(&w) => w / 10.0,
        (None, Some(w)) => return Err(ToolError(format!("wpm {w} must be between 30 and 400"))),
        (None, None) => return Err("give chars_per_sec (e.g. 15) or wpm (e.g. 150)".into()),
    };
    let before = s.scene()["duration"].as_f64().unwrap_or(0.0);
    s.batch("lesson_retime", |s| {
        // beats: every caption with its reveal start and the start of its fade-out
        let scene = s.scene().clone();
        let tl = arr(&scene, "timeline");
        let mut beats: Vec<(f64, f64, String, f64)> = vec![]; // (start, shown, text, factor)
        let only_stretch = a.only_stretch == Some(true);
        for o in arr(&scene, "objects").iter().filter(|o| kind_of(o) == "text" && o.get("role").and_then(Value::as_str) == Some("caption")) {
            let id = obj_id(o);
            let Some(start) = tl.iter().filter(|x| action_target(x) == Some(id) && is_reveal(x)).map(|x| action_span(x).0).reduce(f64::min) else { continue };
            let Some(fade) = tl.iter().filter(|x| action_target(x) == Some(id) && action_kind(x) == "fade_out" && action_span(x).0 >= start).map(|x| action_span(x).0).reduce(f64::min) else { continue };
            let text = o.get("text").and_then(Value::as_str).unwrap_or("").to_string();
            let want = (text.chars().count() as f64 / cps).max(MIN_CAPTION_SECS) + PAD;
            let shown = (fade - start).max(0.1);
            // a beat is never shorter than its audio (the 3x cap on stretching does not apply to it)
            let audio = crate::tools::narration::need_secs(&scene, id).unwrap_or(0.0);
            let mut factor = (want / shown).clamp(0.5, 3.0);
            if only_stretch {
                factor = factor.max(1.0);
            }
            if shown * factor + 1e-9 < audio {
                factor = audio / shown;
            }
            beats.push((start, shown, text, factor));
        }
        beats.sort_by(|x, y| x.0.total_cmp(&y.0));
        if beats.is_empty() {
            return Err("the scene has no captioned beats to retime (add some with timeline_beat or lesson_storyboard)".into());
        }
        // new start of each segment [beats[i].start, beats[i+1].start)
        let mut new_start = vec![beats[0].0];
        for i in 1..beats.len() {
            let prev = new_start[i - 1] + (beats[i].0 - beats[i - 1].0) * beats[i - 1].3;
            new_start.push(prev);
        }
        let list = call_nested(s, "lesson_retime", "timeline_list", json!({}))?;
        let rows = list.data["actions"].as_array().cloned().unwrap_or_default();
        let mut changed = 0;
        for row in &rows {
            let (Some(id), Some(st), Some(du)) = (row["id"].as_str(), row["start"].as_f64(), row["duration"].as_f64()) else { continue };
            let Some(i) = beats.iter().rposition(|b| b.0 <= st + 1e-9) else { continue };
            let f = beats[i].3;
            let (ns, nd) = (new_start[i] + (st - beats[i].0) * f, du * f);
            if (ns - st).abs() < 1e-4 && (nd - du).abs() < 1e-4 {
                continue;
            }
            call_nested(s, "lesson_retime", "timeline_retime", json!({"id": id, "start": r6(ns), "duration": r6(nd)}))?;
            changed += 1;
        }
        // Close dead stretches by the lint's own reading rule (CHARS_PER_SEC). Using the requested pace made a slow-paced
        // caption count as "being read" for its whole slowed hold, so the lint still saw 2-7 s of dead time.
        // Captions keep at least their reading time (+ DEAD_KEEP).
        // A pass can unhide more: the final-hold clip moves as the duration follows the actions, so repeat until clean.
        let mut closed = false;
        for _ in 0..12 {
            if !matches!(fix_dead_time(s, "lesson_retime", 0.0, CHARS_PER_SEC)?, Fix::Fixed(_)) {
                break;
            }
            closed = true;
        }
        // count the actions whose final place differs from the original: stretching a beat and then trimming its dead hold
        // back (a pace slower than the lint's reading rule) must not count as a move when it ends where it began
        let now = call_nested(s, "lesson_retime", "timeline_list", json!({}))?;
        let placed = |r: &Value| (r["start"].as_f64().unwrap_or(0.0), r["duration"].as_f64().unwrap_or(0.0));
        let was: std::collections::HashMap<&str, (f64, f64)> = rows.iter().filter_map(|r| Some((r["id"].as_str()?, placed(r)))).collect();
        let changed = now.data["actions"].as_array().map_or(changed, |nr| {
            nr.iter().filter(|r| r["id"].as_str().and_then(|i| was.get(i)).is_none_or(|&(st, du)| (placed(r).0 - st).abs() > 1e-4 || (placed(r).1 - du).abs() > 1e-4)).count()
        });
        let after = s.scene()["duration"].as_f64().unwrap_or(0.0);
        let list: Vec<Value> = beats.iter().map(|b| json!({"caption": short(&b.2, 50), "shown_before": r3(b.1), "shown_after": r3(b.1 * b.3), "factor": r3(b.3)})).collect();
        Ok(Outcome::new(format!("retimed {} beat(s) to {cps:.1} chars/s: {} action(s) moved, {before:.1}s to {after:.1}s", beats.len(), changed)).data(json!({"chars_per_sec": cps, "beats": list, "actions_moved": changed, "duration_before": before, "duration_after": after, "dead_time_closed": closed})))
    })
}
