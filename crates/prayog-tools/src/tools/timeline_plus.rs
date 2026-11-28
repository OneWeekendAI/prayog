//! Tier 2 timeline composition, built ONLY by calling tier-1 tools through the registry:
//! `timeline_sequence`, `timeline_parallel`, `timeline_stagger`, `timeline_beat`.
use super::anim::{r3, r6, tag_actions_from, Acc};
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::{call_nested, find_tool, ToolDef};
use crate::scene::{action_tags, arr};
use crate::session::Session;
use crate::tool;
use crate::types::{check_id, Time};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

/// One tool call inside a sequence, parallel group or beat.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Step {
    /// Any tier-1 or tier-2 tool that creates or animates scene objects (not scene, lint, output, lesson_* or recipe tools), e.g. "anim_draw", "anim_highlight", "text_math", "grid_transform", "rearrange", "function_box" or "balance_scale".
    pub tool: String,
    /// The tool's arguments. `start` is filled in for you.
    pub args: Option<Value>,
    /// Offset in seconds from the start of the group or beat (parallel and beat only; default 0).
    pub at: Option<f64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SequenceArgs {
    pub steps: Vec<Step>,
    /// Seconds between one step's end and the next step's start (default 0.2).
    pub gap: Option<f64>,
    /// Where the first step starts (default "end").
    pub start: Option<Time>,
    /// Tag for all its actions (usable in "after:<id>").
    pub id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ParallelArgs {
    pub steps: Vec<Step>,
    pub start: Option<Time>,
    pub id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StaggerArgs {
    /// The tool to run on every target (a tier-1 or tier-2 tool that takes `target`), e.g. "anim_fade_in" or "anim_pulse".
    pub tool: String,
    pub targets: Vec<String>,
    /// Other arguments for the tool (duration, ease ...).
    pub args: Option<Value>,
    /// Seconds between the starts of consecutive targets (default 0.15).
    pub lag: Option<f64>,
    pub start: Option<Time>,
    pub id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BeatArgs {
    /// What the viewer reads during this beat. Shown as a caption; it fades out when the beat ends.
    pub caption: String,
    /// The animation steps. `at` is the offset from the beat start (default 0).
    pub steps: Option<Vec<Step>>,
    /// Beat start (default "end", right after the previous beat).
    pub start: Option<Time>,
    /// At least this long in seconds. It is never shorter than the reading time of the caption
    /// (about 15 chars/s, min 1.5 s) or than its steps.
    pub min_duration: Option<f64>,
    /// Beat id (default beat1, beat2 ...). Works in "after:<id>".
    pub id: Option<String>,
    /// Text to speak for this beat instead of the caption (`narrate`; TeX between $ is turned into words). Default: the caption.
    pub narration: Option<String>,
}

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!("timeline_sequence", "timeline", 2, "Run steps (any tier-1 or tier-2 tool that creates or animates objects, e.g. anim_pulse, rearrange, function_box) back to back with a gap. Every action gets the sequence id as a tag.", SequenceArgs, r#"{"steps":[{"tool":"anim_draw","args":{"target":"sin"}},{"tool":"anim_fade_in","args":{"target":"pt"}}],"gap":0.3}"#, timeline_sequence),
        tool!("timeline_parallel", "timeline", 2, "Run steps (any tier-1 or tier-2 object tool) at the same time (each may be offset with `at`).", ParallelArgs, r#"{"steps":[{"tool":"anim_draw","args":{"target":"sin"}},{"tool":"anim_fade_in","args":{"target":"lab1"},"at":0.5}]}"#, timeline_parallel),
        tool!("timeline_stagger", "timeline", 2, "The same action on many targets, each starting a little after the last.", StaggerArgs, r#"{"tool":"anim_fade_in","targets":["a","b","c"],"lag":0.2}"#, timeline_stagger),
        tool!("timeline_beat", "timeline", 2, "A caption plus animation steps (any tier-1 or tier-2 tool that creates or animates objects: shape_*, text_math, layout_axes, grid_transform, rearrange, function_box, balance_scale, anim_* ...; actions of a step run from the beat start plus its `at`, so they sit inside the beat and scale with lesson_retime; steps run in parallel, except that an anim_tween_var step with no `at` waits for the previous tween of the same variable and starts from its end value; pass reveal:true or add an anim_fade_in step to show a created object). The beat lasts at least the caption's reading time (about 15 chars/s, min 1.5 s) and the caption fades out at its end.", BeatArgs, r#"{"caption":"The slope of sin(x) traces out cos(x).","steps":[{"tool":"anim_draw","args":{"target":"slope"}}]}"#, timeline_beat),
    ]
}

fn start_of(s: &Session, t: &Option<Time>) -> Result<f64> {
    Ok(match t {
        Some(t) => t.resolve(s.scene())?,
        None => Time::Ref("end".into()).resolve(s.scene())?,
    })
}

/// Toolsets a step may never call: the scene and help tools (`core`), lint, `output` (render and export),
/// the `lesson_*` tools, and the `timeline` toolset (a step is not a place to nest or edit timelines).
/// Tier 3+ tools (topic recipes, geometry constructions) are not steps either: a storyboard beat takes them as `recipe`.
pub const STEP_DENIED_TOOLSETS: &[&str] = &["core", "legacy", "lint", "check", "output", "lesson", "timeline"];

/// Tools a beat, sequence, parallel group or stagger may run: any tool of tier 1 or 2 that creates or animates
/// scene objects (shapes, text, layout, graphs, linear, primitives such as `rearrange`, `function_box` and
/// `balance_scale`, `anim_*` ...), except those in [`STEP_DENIED_TOOLSETS`].
pub fn is_step_tool(def: &ToolDef) -> bool {
    matches!(def.tier, 1 | 2) && !STEP_DENIED_TOOLSETS.contains(&def.toolset)
}

/// The message for a tool that is not allowed as a step.
pub fn step_rule_error(def: &ToolDef) -> String {
    format!("`{}` (tier {}, {}) cannot be a step: steps may be any tier-1 or tier-2 tool that creates or animates scene objects (shape_*, text_*, layout_*, graph_*, grid_*, rearrange, function_box, balance_scale, anim_* ...), but not scene, lint, output, lesson_* or timeline tools, nor recipes (give a recipe as the beat's `recipe`)", def.name, def.tier, def.toolset)
}

/// Run one step starting at `start` seconds. Returns its outcome.
///
/// A tool with its own `start` argument gets it filled in. A tool without one (the creators built on `shape_args`, e.g.
/// `function_box`, `balance_scale`, `grid_transform`, or `reveal: true`) places its actions after everything so far,
/// so the actions it just added are shifted as one block to begin at `start`: they then sit inside the beat (and scale
/// with it when the lesson is retimed). The step's reported `end` is that of the shifted actions.
fn run_step(s: &mut Session, caller: &str, step: &Step, start: f64) -> Result<Outcome> {
    let def = find_tool(&step.tool).ok_or_else(|| ToolError(format!("step tool `{}` does not exist (see help)", step.tool)))?;
    if !is_step_tool(def) {
        return Err(ToolError(step_rule_error(def)));
    }
    let mut args = match &step.args {
        None | Some(Value::Null) => json!({}),
        Some(v @ Value::Object(_)) => v.clone(),
        Some(_) => return Err(ToolError(format!("args of step `{}` must be an object", step.tool))),
    };
    let takes_start = (def.schema)()["properties"].get("start").is_some();
    if takes_start && args.get("start").is_none() {
        args["start"] = json!(r3(start));
    }
    let from = arr(s.scene(), "timeline").len();
    let mut o = call_nested(s, caller, &step.tool, args)?;
    if !takes_start {
        let spans: Vec<(f64, f64)> = arr(s.scene(), "timeline")[from..].iter().map(crate::scene::action_span).collect();
        if let Some(first) = spans.iter().map(|x| x.0).reduce(f64::min) {
            let delta = r3(start) - first;
            if delta.abs() > 1e-9 {
                let moved: Vec<(String, f64)> = arr(s.scene(), "timeline")[from..].iter().filter_map(|a| Some((a.get("id")?.as_str()?.to_string(), a.get("start")?.as_f64()?))).collect();
                s.batch(caller, |s| {
                    for (id, t) in &moved {
                        call_nested(s, caller, "timeline_retime", json!({"id": id, "start": r6(t + delta)}))?;
                    }
                    Ok(())
                })?;
            }
            let end = spans.iter().map(|x| x.1).fold(first, f64::max) + delta;
            o.data["end"] = json!(r3(end));
            o.data["start"] = json!(r3(start));
        }
    }
    Ok(o)
}

fn check_steps(steps: &[Step]) -> Result<()> {
    if steps.is_empty() {
        return Err("steps is empty".into());
    }
    if let Some(a) = steps.iter().find_map(|st| st.at.filter(|a| !(a.is_finite() && *a >= 0.0))) {
        return Err(ToolError(format!("`at` {a} must be a number of seconds >= 0")));
    }
    Ok(())
}

fn timeline_sequence(s: &mut Session, a: SequenceArgs) -> Result<Outcome> {
    check_steps(&a.steps)?;
    let gap = a.gap.unwrap_or(0.2);
    if !(gap.is_finite() && gap >= 0.0) {
        return Err(ToolError(format!("gap {gap} must be >= 0")));
    }
    let tag = super::anim::composite_tag(s.scene(), &a.id, "seq")?;
    s.batch("timeline_sequence", |s| {
        let from = arr(s.scene(), "timeline").len();
        let mut cursor = start_of(s, &a.start)?;
        let first = cursor;
        let mut acc = Acc::default();
        for st in &a.steps {
            let o = run_step(s, "timeline_sequence", st, cursor)?;
            let end = o.data.get("end").and_then(Value::as_f64).unwrap_or(cursor);
            acc.add(&o);
            cursor = end + gap;
        }
        tag_actions_from(s, from, &tag)?;
        acc.start = Some(first);
        Ok(acc.outcome(format!("sequence `{tag}` of {} step(s)", a.steps.len()), &tag))
    })
}

fn timeline_parallel(s: &mut Session, a: ParallelArgs) -> Result<Outcome> {
    check_steps(&a.steps)?;
    let tag = super::anim::composite_tag(s.scene(), &a.id, "par")?;
    s.batch("timeline_parallel", |s| {
        let from = arr(s.scene(), "timeline").len();
        let base = start_of(s, &a.start)?;
        let mut acc = Acc::default();
        for st in &a.steps {
            let o = run_step(s, "timeline_parallel", st, base + st.at.unwrap_or(0.0))?;
            acc.add(&o);
        }
        tag_actions_from(s, from, &tag)?;
        acc.start = Some(base);
        Ok(acc.outcome(format!("{} step(s) in parallel as `{tag}`", a.steps.len()), &tag))
    })
}

fn timeline_stagger(s: &mut Session, a: StaggerArgs) -> Result<Outcome> {
    if a.targets.is_empty() {
        return Err("targets is empty".into());
    }
    let lag = a.lag.unwrap_or(0.15);
    if !(lag.is_finite() && lag >= 0.0) {
        return Err(ToolError(format!("lag {lag} must be >= 0")));
    }
    let def = find_tool(&a.tool).ok_or_else(|| ToolError(format!("tool `{}` does not exist", a.tool)))?;
    if (def.schema)()["properties"].get("target").is_none() {
        return Err(ToolError(format!("`{}` has no `target` argument, so it cannot be staggered over objects", a.tool)));
    }
    let tag = super::anim::composite_tag(s.scene(), &a.id, "stagger")?;
    s.batch("timeline_stagger", |s| {
        let from = arr(s.scene(), "timeline").len();
        let base = start_of(s, &a.start)?;
        let mut acc = Acc::default();
        for (i, t) in a.targets.iter().enumerate() {
            let mut args = a.args.clone().filter(Value::is_object).unwrap_or_else(|| json!({}));
            args["target"] = json!(t);
            let st = Step { tool: a.tool.clone(), args: Some(args), at: None };
            acc.add(&run_step(s, "timeline_stagger", &st, base + lag * i as f64)?);
        }
        tag_actions_from(s, from, &tag)?;
        acc.start = Some(base);
        Ok(acc.outcome(format!("`{}` on {} target(s), {lag}s apart, as `{tag}`", a.tool, a.targets.len()), &tag))
    })
}

fn timeline_beat(s: &mut Session, a: BeatArgs) -> Result<Outcome> {
    let text = a.caption.trim().to_string();
    if text.is_empty() {
        return Err("caption is empty".into());
    }
    let steps = a.steps.clone().unwrap_or_default();
    if !steps.is_empty() {
        check_steps(&steps)?;
    }
    let tag = match &a.id {
        Some(i) => {
            check_id(i)?;
            super::anim::composite_tag(s.scene(), &a.id, i)?
        }
        None => (1..)
            .map(|k| format!("beat{k}"))
            .find(|c| !arr(s.scene(), "timeline").iter().any(|x| action_tags(x).contains(&c.as_str())) && crate::scene::fresh_action_id(s.scene(), c) == *c)
            .unwrap_or_default(),
    };
    let reading = (text.chars().count() as f64 / crate::tools::lint::CHARS_PER_SEC).max(crate::tools::lint::MIN_CAPTION_SECS);
    s.batch("timeline_beat", |s| {
        let from = arr(s.scene(), "timeline").len();
        let start = start_of(s, &a.start)?;
        let mut acc = Acc::default();
        let cap = call_nested(s, "timeline_beat", "text_caption", json!({"text": text, "id": format!("{tag}_caption")}))?;
        let cap_id = cap.created.first().cloned().unwrap_or_default();
        acc.add(&cap);
        acc.add(&call_nested(s, "timeline_beat", "anim_fade_in", json!({"target": cap_id, "duration": 0.4, "start": r3(start)}))?);
        let mut steps_end = start;
        // steps are parallel (each at `at`, default 0), except that a tween of a variable with no `at` and no
        // `start` waits for the previous tween of the same variable in this beat, so values stay continuous
        let mut var_free: std::collections::HashMap<String, f64> = Default::default();
        for st in &steps {
            let mut t0 = start + st.at.unwrap_or(0.0);
            let tween_var = (st.tool == "anim_tween_var" && st.at.is_none())
                .then(|| st.args.as_ref().filter(|a| a.get("start").is_none()).and_then(|a| a.get("var")).and_then(Value::as_str).map(String::from))
                .flatten();
            if let Some(v) = &tween_var {
                t0 = t0.max(var_free.get(v).copied().unwrap_or(t0));
            }
            let o = run_step(s, "timeline_beat", st, t0)?;
            if st.tool == "anim_tween_var" {
                if let (Some(v), Some(e)) = (st.args.as_ref().and_then(|a| a.get("var")).and_then(Value::as_str), o.data.get("end").and_then(Value::as_f64)) {
                    var_free.insert(v.to_string(), e);
                }
            }
            steps_end = steps_end.max(o.data.get("end").and_then(Value::as_f64).unwrap_or(start));
            acc.add(&o);
        }
        let want = reading.max(a.min_duration.unwrap_or(0.0)).max(steps_end + 0.3 - start);
        let end = ((start + want) * 10.0).ceil() / 10.0;
        acc.add(&call_nested(s, "timeline_beat", "anim_fade_out", json!({"target": cap_id, "duration": 0.4, "start": r3(end)}))?);
        tag_actions_from(s, from, &tag)?;
        if let Some(n) = a.narration.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
            crate::tools::narration::set_text(s, &cap_id, n)?;
        }
        acc.start = Some(start);
        acc.end = Some(end + 0.4);
        let mut o = acc.outcome(format!("beat `{tag}` from {}s to {}s: \"{}\"", r3(start), r3(end), text), &tag);
        o.data["beat_end"] = json!(r3(end));
        Ok(o)
    })
}
