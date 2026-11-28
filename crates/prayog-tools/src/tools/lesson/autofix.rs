use crate::tools::anim::r6;
use crate::tools::lint::{blank_at_zero, dead_gaps_with, nothing_at_zero, CHARS_PER_SEC, DEAD_KEEP};
use crate::outcome::{Outcome, Result};
use crate::registry::call_nested;
use crate::scene::{action_kind, action_span, action_target, arr, is_reveal};
use crate::session::{check_scene, Session};
use crate::tools::core::Empty;
use prayog_core::Compiled;
use serde_json::{json, Value};
use super::is_caption;
use super::fixes::*;
use super::fixes_quality::*;
use super::compose::*;

pub(super) enum Fix {
    Fixed(String),
    /// Nothing to do any more (an earlier fix removed the problem).
    Gone,
    Stuck(String),
}

/// Blank first frame. `strict`: nothing drawn at t = 0 even if a fade starts there; otherwise as `lint_scene` reports it.
pub(super) fn blank_now(s: &Session, strict: bool) -> bool {
    check_scene(s.scene()).is_ok_and(|t| {
        let cp = Compiled::new(t);
        if strict { nothing_at_zero(&cp, s.scene()) } else { blank_at_zero(&cp, s.scene()) }
    })
}

/// Make something visible at t = 0: shift everything so the first reveal starts at 0 and, when `strict`, show the
/// first reveals at once (duration 0) instead of fading them in from nothing.
pub(super) fn fix_blank_start(s: &mut Session, caller: &str, strict: bool) -> Result<Fix> {
    if !blank_now(s, strict) {
        return Ok(Fix::Gone);
    }
    let list = call_nested(s, caller, "timeline_list", json!({}))?;
    let rows: Vec<Value> = list.data["actions"].as_array().cloned().unwrap_or_default().into_iter().filter(|r| matches!(r["action"].as_str(), Some("create" | "fade_in"))).collect();
    let Some(first) = rows.iter().filter_map(|r| r["start"].as_f64()).reduce(f64::min) else { return Ok(Fix::Stuck("nothing is ever revealed".into())) };
    let mut what = String::new();
    if first > 1e-6 {
        call_nested(s, caller, "timeline_insert_time", json!({"at": r6(first), "amount": -r6(first)}))?;
        what = format!("the first reveal moved from {first:.1}s to 0s");
    }
    if strict && blank_now(s, true) {
        let list = call_nested(s, caller, "timeline_list", json!({}))?;
        let mut now: Vec<Value> = list.data["actions"].as_array().cloned().unwrap_or_default().into_iter().filter(|r| matches!(r["action"].as_str(), Some("create" | "fade_in")) && r["start"].as_f64().is_some_and(|x| x <= 1e-6) && r["duration"].as_f64().is_some_and(|x| x > 0.0)).collect();
        // headings and content before captions
        let scene = s.scene().clone();
        now.sort_by_key(|r| r["target"].as_str().is_some_and(|t| is_caption(&scene, t)));
        let mut shown = vec![];
        for r in now.iter().take(6) {
            let Some(id) = r["id"].as_str() else { continue };
            call_nested(s, caller, "timeline_retime", json!({"id": id, "duration": 0.0}))?;
            shown.push(r["target"].as_str().unwrap_or(id).to_string());
            if !blank_now(s, true) {
                break;
            }
        }
        if blank_now(s, true) {
            return Ok(Fix::Stuck("nothing can be made visible at t=0 (check the objects' opacity)".into()));
        }
        if !what.is_empty() {
            what.push_str("; ");
        }
        what.push_str(&format!("`{}` appears at once at t=0", shown.join("`, `")));
    }
    Ok(Fix::Fixed(what))
}

/// Pull later actions earlier so no dead stretch (from `min_from` on) stays longer than `DEAD_KEEP`.
pub(super) fn fix_dead_time(s: &mut Session, caller: &str, min_from: f64, cps: f64) -> Result<Fix> {
    let gaps: Vec<_> = dead_gaps_with(s.scene(), true, cps).into_iter().filter(|g| g.from >= min_from - 1e-6).collect();
    if gaps.is_empty() {
        return Ok(Fix::Gone);
    }
    let mut done = vec![];
    // last first: closing a gap moves only what comes after it
    for g in gaps.iter().rev() {
        let Some(next) = g.next else { continue };
        let amount = (next - g.from) - DEAD_KEEP;
        if amount <= 1e-6 {
            continue;
        }
        call_nested(s, caller, "timeline_insert_time", json!({"at": r6(next), "amount": -r6(amount)}))?;
        done.push(format!("{:.1}s to {next:.1}s shortened by {amount:.1}s", g.from));
    }
    if done.is_empty() {
        return Ok(Fix::Stuck("the scene lasts longer than its last action: shorten its duration (scene_settings)".into()));
    }
    Ok(Fix::Fixed(format!("dead time closed ({})", done.join("; "))))
}

pub(super) fn fix_never_revealed(s: &mut Session, id: &str) -> Result<Fix> {
    let scene = s.scene().clone();
    let tl = arr(&scene, "timeline");
    if tl.iter().any(|a| action_target(a) == Some(id) && is_reveal(a)) {
        return Ok(Fix::Stuck(format!("`{id}` is revealed at or after the end of the scene: move that reveal earlier (timeline_retime)")));
    }
    let first = tl.iter().filter(|a| action_target(a) == Some(id) && action_kind(a) != "fade_out").map(|a| action_span(a).0).reduce(f64::min);
    match first {
        Some(t) => {
            call_nested(s, "lesson_autofix", "anim_fade_in", json!({"target": id, "start": r6(t), "duration": 0.3}))?;
            Ok(Fix::Fixed(format!("`{id}` fades in at {t:.1}s, where the timeline first uses it")))
        }
        None => Ok(Fix::Stuck(format!("`{id}` is never shown and nothing animates it: reveal it with anim_fade_in or anim_draw at the right moment, or delete it"))),
    }
}

pub(super) fn lesson_autofix(s: &mut Session, _: Empty) -> Result<Outcome> {
    s.batch("lesson_autofix", |s| {
        let mut fixed: Vec<Value> = vec![];
        let mut stuck: Vec<(String, String)> = vec![]; // (key, reason) from the last round
        let mut rounds = 0;
        let mut issues: Vec<Value>;
        loop {
            let lint = call_nested(s, "lesson_autofix", "lint_scene", json!({}))?;
            issues = lint.data["issues"].as_array().cloned().unwrap_or_default();
            if issues.is_empty() || rounds >= 8 {
                break;
            }
            rounds += 1;
            stuck.clear();
            let mut progress = false;
            for is in &issues {
                let code = is["code"].as_str().unwrap_or("");
                let ids: Vec<String> = is["ids"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                let key = format!("{code} {}", ids.join(" "));
                let r = match (code, ids.as_slice()) {
                    ("caption_too_short", [id]) => fix_caption(s, id),
                    ("text_overlap", [a, b]) => fix_overlap(s, a, b),
                    ("tick_overlap", [t, ax]) => fix_tick_overlap(s, t, ax),
                    ("off_canvas", [id]) => fix_off_canvas(s, id),
                    ("tiny_text", [id]) => fix_tiny_text(s, id),
                    ("text_too_small_for_audience", [id]) => fix_audience_size(s, id),
                    ("small_content" | "off_centre", _) => fix_composition(s, code),
                    ("never_revealed", [id]) => fix_never_revealed(s, id),
                    ("blank_start", _) => fix_blank_start(s, "lesson_autofix", false),
                    ("dead_time", _) => fix_dead_time(s, "lesson_autofix", 0.0, CHARS_PER_SEC),
                    ("empty_frame", _) => fix_empty_frame(s),
                    ("text_over_curve", [t, c]) => fix_text_over_curve(s, t, c),
                    ("undefined_region", _) => Ok(Fix::Stuck("formula undefined in range; narrow x_range or change formula".into())),
                    _ => Ok(Fix::Stuck("lesson_autofix cannot fix this kind of issue; edit the scene by hand".into())),
                };
                match r? {
                    Fix::Fixed(what) => {
                        progress = true;
                        fixed.push(json!({"code": code, "ids": ids, "what": what}));
                    }
                    Fix::Gone => {}
                    Fix::Stuck(why) => stuck.push((key, why)),
                }
            }
            if !progress {
                break;
            }
        }
        // the very first frame shows something: a first reveal that fades in from nothing at t=0 appears at once
        if let Fix::Fixed(what) = fix_blank_start(s, "lesson_autofix", true)? {
            fixed.push(json!({"code": "blank_start", "ids": Vec::<String>::new(), "what": what}));
        }
        let remaining: Vec<Value> = issues
            .iter()
            .map(|is| {
                let key = format!("{} {}", is["code"].as_str().unwrap_or(""), is["ids"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(" ")).unwrap_or_default());
                let mut v = is.clone();
                if let Some((_, why)) = stuck.iter().find(|(k, _)| *k == key) {
                    v["reason"] = json!(why);
                }
                v
            })
            .collect();
        let summary = if remaining.is_empty() { format!("fixed {} issue(s); lint is clean", fixed.len()) } else { format!("fixed {} issue(s); {} remain", fixed.len(), remaining.len()) };
        Ok(Outcome::new(summary).data(json!({"clean": remaining.is_empty(), "fixed": fixed, "remaining": remaining, "rounds": rounds})))
    })
}
