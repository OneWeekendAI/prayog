//! Tier 1 timeline editing: list, retime, remove, insert_time. Every action has a readable id
//! (`draw_sin`, `move_pt`, `create_sq1`); groups of actions (a move, a beat, a sequence) share a tag
//! that works anywhere an id does.
use super::anim::{r3, r6};
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::scene::{action_id, action_kind, action_span, action_tags, action_target, actions_named, arr, ensure_action_ids};
use crate::session::Session;
use crate::tool;
use crate::types::Time;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListArgs {
    /// Only actions on this object (or this beat/sequence tag).
    pub target: Option<String>,
    /// Only this kind: create, fade_in, fade_out, tween, recolor.
    pub kind: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RetimeArgs {
    /// An action id, or a tag (a move, beat or sequence: all its actions shift together).
    pub id: String,
    /// New start (seconds, "after:<id>", "with:<id>", "end"). For a tag, the earliest action moves here.
    pub start: Option<Time>,
    /// Shift by this many seconds (negative = earlier).
    pub shift: Option<f64>,
    /// New duration in seconds (single actions only).
    pub duration: Option<f64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoveArgs {
    /// Action ids or tags to remove.
    pub ids: Vec<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct InsertTimeArgs {
    /// Everything that starts at or after this moment shifts later (seconds, or "after:<id>" ...).
    pub at: Time,
    /// Seconds to insert (negative closes a gap, as long as nothing would start before 0).
    pub amount: f64,
}

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!("timeline_list", "timeline", 1, "List every action with its readable id, kind, target, start and end, sorted by start.", ListArgs, r#"{"target":"sin"}"#, timeline_list),
        tool!("timeline_retime", "timeline", 1, "Change when an action (or a whole beat/move/sequence tag) starts, or how long it lasts.", RetimeArgs, r#"{"id":"draw_sin","start":2.5}"#, timeline_retime),
        tool!("timeline_remove", "timeline", 1, "Remove actions (or whole tagged groups) from the timeline.", RemoveArgs, r#"{"ids":["fadeout_title"]}"#, timeline_remove),
        tool!("timeline_insert_time", "timeline", 1, "Open a gap: shift everything that starts at or after a time later by some seconds.", InsertTimeArgs, r#"{"at":4,"amount":1.5}"#, timeline_insert_time),
    ]
}

fn row(a: &Value, id: &str) -> Value {
    let (s, e) = action_span(a);
    let mut v = json!({"id": id, "action": action_kind(a), "start": r3(s), "end": r3(e), "duration": r3(e - s)});
    if let Some(t) = action_target(a) {
        v["target"] = json!(t);
    }
    if let Some(t) = a.get("tracker").and_then(Value::as_str) {
        v["tracker"] = json!(t);
        v["from"] = a["from"].clone();
        v["to"] = a["to"].clone();
    }
    let tags = action_tags(a);
    if !tags.is_empty() {
        v["tags"] = json!(tags);
    }
    v
}

fn timeline_list(s: &mut Session, a: ListArgs) -> Result<Outcome> {
    let mut scene = s.scene().clone();
    ensure_action_ids(&mut scene);
    let mut rows: Vec<(f64, Value)> = arr(&scene, "timeline")
        .iter()
        .filter(|x| a.kind.as_deref().is_none_or(|k| action_kind(x) == k))
        .filter(|x| a.target.as_deref().is_none_or(|t| action_target(x) == Some(t) || action_tags(x).contains(&t) || action_id(x) == Some(t)))
        .map(|x| (action_span(x).0, row(x, action_id(x).unwrap_or(""))))
        .collect();
    rows.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap_or(std::cmp::Ordering::Equal));
    let end = arr(&scene, "timeline").iter().map(|x| action_span(x).1).fold(0.0, f64::max);
    let list: Vec<Value> = rows.into_iter().map(|r| r.1).collect();
    Ok(Outcome::new(format!("{} action(s), ending at {}s", list.len(), r3(end))).data(json!({"actions": list, "end": r3(end)})))
}

fn timeline_retime(s: &mut Session, a: RetimeArgs) -> Result<Outcome> {
    if a.start.is_none() && a.shift.is_none() && a.duration.is_none() {
        return Err("give at least one of start, shift or duration".into());
    }
    let ids = s.edit(|d| {
        ensure_action_ids(&mut d.scene);
        let idx = actions_named(&d.scene, &a.id);
        if idx.is_empty() {
            return Err(ToolError(format!("no action or tag `{}` (see timeline_list)", a.id)));
        }
        if a.duration.is_some() && idx.len() > 1 {
            return Err(ToolError(format!("`{}` is a group of {} actions; retime a single action to change its duration", a.id, idx.len())));
        }
        let first = idx.iter().map(|&i| action_span(&arr(&d.scene, "timeline")[i]).0).fold(f64::INFINITY, f64::min);
        // resolve against the timeline WITHOUT the actions being moved
        let mut rest = d.scene.clone();
        if let Some(t) = rest.get_mut("timeline").and_then(Value::as_array_mut) {
            let mut k = 0;
            t.retain(|_| {
                let keep = !idx.contains(&k);
                k += 1;
                keep
            });
        }
        let mut delta = 0.0;
        if let Some(t) = &a.start {
            delta += t.resolve(&rest)? - first;
        }
        delta += a.shift.unwrap_or(0.0);
        if let Some(du) = a.duration {
            if !(du.is_finite() && du >= 0.0) {
                return Err(ToolError(format!("duration {du} must be >= 0")));
            }
        }
        let mut out = vec![];
        for &i in &idx {
            let (st, _) = action_span(&arr(&d.scene, "timeline")[i]);
            if st + delta < -1e-9 {
                return Err(ToolError(format!("that would start `{}` before 0s", action_id(&arr(&d.scene, "timeline")[i]).unwrap_or("?"))));
            }
        }
        for &i in &idx {
            let m = d.timeline_mut()[i].as_object_mut().ok_or("bad action")?;
            let st = m.get("start").and_then(Value::as_f64).unwrap_or(0.0);
            m.insert("start".into(), json!(r6((st + delta).max(0.0))));
            if let Some(du) = a.duration {
                m.insert("duration".into(), json!(r6(du)));
            }
            out.push(m.get("id").and_then(Value::as_str).unwrap_or("").to_string());
        }
        Ok(out)
    })?;
    Ok(Outcome::new(format!("retimed {} action(s) of `{}`", ids.len(), a.id)).changed(ids))
}

fn timeline_remove(s: &mut Session, a: RemoveArgs) -> Result<Outcome> {
    if a.ids.is_empty() {
        return Err("ids is empty".into());
    }
    let removed = s.edit(|d| {
        ensure_action_ids(&mut d.scene);
        let mut gone = std::collections::BTreeSet::new();
        for id in &a.ids {
            let idx = actions_named(&d.scene, id);
            if idx.is_empty() {
                return Err(ToolError(format!("no action or tag `{id}` (see timeline_list)")));
            }
            gone.extend(idx);
        }
        let names: Vec<String> = gone.iter().map(|&i| action_id(&arr(&d.scene, "timeline")[i]).unwrap_or("").to_string()).collect();
        let mut k = 0;
        d.timeline_mut().retain(|_| {
            let keep = !gone.contains(&k);
            k += 1;
            keep
        });
        Ok(names)
    })?;
    Ok(Outcome::new(format!("removed {} action(s): {}", removed.len(), removed.join(", "))).changed(removed))
}

fn timeline_insert_time(s: &mut Session, a: InsertTimeArgs) -> Result<Outcome> {
    if !a.amount.is_finite() || a.amount == 0.0 {
        return Err("amount must be a non-zero number of seconds".into());
    }
    let n = s.edit(|d| {
        ensure_action_ids(&mut d.scene);
        let at = a.at.resolve(&d.scene)?;
        let mut n = 0;
        let tl = d.timeline_mut();
        if tl.iter().any(|x| action_span(x).0 >= at - 1e-9 && action_span(x).0 + a.amount < -1e-9) {
            return Err(ToolError(format!("a negative amount of {} would move something before 0s", a.amount)));
        }
        for x in tl.iter_mut() {
            let st = action_span(x).0;
            if st >= at - 1e-9 {
                if let Some(m) = x.as_object_mut() {
                    m.insert("start".into(), json!(r6(st + a.amount)));
                    n += 1;
                }
            }
        }
        Ok(n)
    })?;
    Ok(Outcome::new(format!("shifted {n} action(s) by {}s", a.amount)))
}
