use crate::tools::anim::{r3, r6};
use crate::tools::group::owner_of;
use crate::tools::lint::CHARS_PER_SEC;
use crate::tools::timeline_plus::{is_step_tool, Step};
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::{call_nested, find_tool};
use crate::scene::{action_target, arr, find_object, is_reveal, kind_of, obj_id, refs_of};
use crate::session::Session;
use serde_json::{json, Value};
use super::{end_of, is_caption, short, viewport, BeatSpec, BeatTitle, RecipeCall, StoryboardArgs};
use super::autofix::*;

/// Seconds the first beat starts before the title card has finished fading out.
pub(super) const CARD_OVERLAP: f64 = 0.3;

/// Fade of the caption at the end of a beat (`timeline_beat`), and of the beat's content.
pub(super) const CAPTION_FADE: f64 = 0.4;

pub(super) const FADE_OUT: f64 = 0.6;

/// The recap lasts its reading time plus this; the first item shows after this long.
pub(super) const RECAP_PAD: f64 = 1.5;

pub(super) const RECAP_FIRST: f64 = 0.8;

/// Toolsets whose tools a storyboard beat may use as `recipe`: the topic recipes and the physics recipes.
pub(super) fn is_recipe_set(toolset: &str) -> bool {
    toolset == "recipes" || toolset == "physics_recipes"
}

pub(super) fn recipe_tool(name: &str) -> String {
    let n = name.trim();
    format!("recipe_{}", n.strip_prefix("recipe_").unwrap_or(n))
}

pub(super) fn step_json(st: &Step) -> Value {
    let mut v = json!({"tool": st.tool});
    if let Some(a) = &st.args {
        v["args"] = a.clone();
    }
    if let Some(at) = st.at {
        v["at"] = json!(at);
    }
    v
}

/// The steps of a beat as tool calls. A creator step (a tool with a `reveal` argument) that does not say `reveal`
/// shows what it creates at the step's time (`reveal: true`), unless a later step of the beat reveals that id itself
/// (`anim_fade_in`, `anim_draw`, `anim_write`), the object is a helper, or it is invisible axes. `reveal: false` opts out.
pub(super) fn prep_steps(steps: &[Step]) -> Vec<Value> {
    let reveals = |id: &str| {
        steps.iter().any(|o| {
            matches!(o.tool.as_str(), "anim_fade_in" | "anim_draw" | "anim_write")
                && match o.args.as_ref().and_then(|a| a.get("target")) {
                    Some(Value::String(x)) => x == id,
                    Some(Value::Array(xs)) => xs.iter().any(|x| x.as_str() == Some(id)),
                    _ => false,
                }
        })
    };
    steps
        .iter()
        .map(|st| {
            let mut v = step_json(st);
            let creator = find_tool(&st.tool).is_some_and(|d| (d.schema)()["properties"].get("reveal").is_some());
            if let (true, Some(args)) = (creator, v.get_mut("args").filter(|a| a.is_object())) {
                let skip = args.get("reveal").is_some()
                    || args.get("helper") == Some(&json!(true))
                    || args.get("show") == Some(&json!(false))
                    || args.get("id").and_then(Value::as_str).is_some_and(reveals);
                if !skip {
                    args["reveal"] = json!(true);
                }
            } else if creator && st.args.is_none() {
                v["args"] = json!({"reveal": true});
            }
            v
        })
        .collect()
}

pub(super) fn note(created: &mut Vec<String>, o: &Outcome) {
    for c in &o.created {
        if !created.contains(c) {
            created.push(c.clone());
        }
    }
}

/// A beat's heading, or None when it has none.
pub(super) fn beat_heading(b: &BeatSpec, show_titles: bool) -> Option<String> {
    let own = match &b.title {
        Some(BeatTitle::Text(t)) => Some(t.trim().trim_end_matches('.').to_string()),
        Some(BeatTitle::Show(false)) => return None,
        Some(BeatTitle::Show(true)) => None,
        None if !show_titles => return None,
        None => None,
    };
    Some(own.unwrap_or_else(|| b.caption.trim().trim_end_matches('.').to_string()))
}

/// A prefix for beat object ids that no existing object uses (`l`, then `s2_l`, `s3_l` ...).
pub(super) fn fresh_prefix(scene: &Value) -> String {
    let used = |p: &str| {
        arr(scene, "objects").iter().any(|o| {
            let id = obj_id(o);
            id.strip_prefix(p).is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()))
        })
    };
    if !used("l") {
        return "l".into();
    }
    (2..).map(|k| format!("s{k}_l")).find(|p| !used(p)).unwrap_or_default()
}

/// Two beats show the same caption: keep the earlier caption `keep` on screen until the later one `drop` would have
/// faded out, and remove `drop`.
pub(super) fn merge_captions(s: &mut Session, keep: &str, drop: &str) -> Result<()> {
    const ME: &str = "lesson_storyboard";
    let rows = |s: &mut Session, target: &str| -> Result<Vec<Value>> {
        let l = call_nested(s, ME, "timeline_list", json!({"target": target, "kind": "fade_out"}))?;
        Ok(l.data["actions"].as_array().cloned().unwrap_or_default())
    };
    let new_out = rows(s, drop)?.first().and_then(|r| r["start"].as_f64());
    let old_out = rows(s, keep)?.first().and_then(|r| r["id"].as_str().map(String::from));
    let (Some(at), Some(id)) = (new_out, old_out) else { return Ok(()) };
    call_nested(s, ME, "timeline_retime", json!({"id": id, "start": r6(at)}))?;
    call_nested(s, ME, "object_delete", json!({"ids": [drop]}))?;
    Ok(())
}

/// Everything that can be checked without touching the session. Returns warnings.
pub(super) fn validate_storyboard(a: &StoryboardArgs) -> Result<Vec<String>> {
    let mut warnings = vec![];
    if a.append == Some(true) && a.aspect.is_some() {
        warnings.push("`aspect` is ignored with append (the scene keeps its size)".to_string());
    }
    if a.start.is_some_and(|x| !(x.is_finite() && x >= 0.0)) {
        return Err("`start` must be seconds >= 0".into());
    }
    if a.title.trim().is_empty() {
        return Err("title is empty".into());
    }
    if a.beats.is_empty() || a.beats.len() > 12 {
        return Err(ToolError(format!("a storyboard needs 1 to 12 beats (got {})", a.beats.len())));
    }
    if let Some(p) = a.pace {
        if !(0.25..=4.0).contains(&p) {
            return Err(ToolError(format!("pace {p} must be between 0.25 and 4")));
        }
    }
    if let Some(asp) = &a.aspect {
        crate::session::viewport_for(asp)?;
    }
    for (i, b) in a.beats.iter().enumerate() {
        let at = |m: String| ToolError(format!("beat {} (\"{}\"): {m}", i + 1, short(&b.caption, 30)));
        if b.caption.trim().is_empty() {
            return Err(at("the caption is empty".into()));
        }
        if let Some(id) = &b.id {
            crate::types::check_id(id).map_err(|e| at(e.0))?;
            if a.beats[..i].iter().any(|p| p.id.as_deref() == Some(id)) {
                return Err(at(format!("beat id `{id}` is used by an earlier beat")));
            }
        }
        if matches!(&b.title, Some(BeatTitle::Text(t)) if t.trim().is_empty()) {
            return Err(at("the title is empty (leave it out to use the caption)".into()));
        }
        if let Some(r) = &b.recipe {
            let tool = recipe_tool(&r.name);
            let def = find_tool(&tool).filter(|d| is_recipe_set(d.toolset)).ok_or_else(|| {
                let names: Vec<String> = crate::registry::registry().iter().filter(|d| is_recipe_set(d.toolset)).map(|d| d.name.trim_start_matches("recipe_").to_string()).collect();
                at(format!("no recipe `{}` (have: {})", r.name, names.join(", ")))
            })?;
            let args = match &r.args {
                None | Some(Value::Null) => json!({}),
                Some(v @ Value::Object(_)) => v.clone(),
                Some(_) => return Err(at("recipe args must be an object".into())),
            };
            (def.check_args)(args).map_err(|e| at(format!("{tool}: {e}")))?;
        }
        for (k, st) in b.steps.iter().flatten().enumerate() {
            let def = find_tool(&st.tool).ok_or_else(|| at(format!("step {} calls `{}`, which is not a registered tool (see help)", k + 1, st.tool)))?;
            if !is_step_tool(def) {
                return Err(at(format!("step {}: {}", k + 1, crate::tools::timeline_plus::step_rule_error(def))));
            }
            let args = match &st.args {
                None | Some(Value::Null) => json!({}),
                Some(v @ Value::Object(_)) => v.clone(),
                Some(_) => return Err(at(format!("args of step {} must be an object", k + 1))),
            };
            (def.check_args)(args).map_err(|e| at(format!("step {} `{}`: {e}", k + 1, st.tool)))?;
            if st.at.is_some_and(|x| !(x.is_finite() && x >= 0.0)) {
                return Err(at(format!("`at` of step {} must be seconds >= 0", k + 1)));
            }
        }
    }
    Ok(warnings)
}

pub(super) fn lesson_storyboard(s: &mut Session, a: StoryboardArgs) -> Result<Outcome> {
    let warnings = validate_storyboard(&a)?;
    let saved_name = s.name.clone();
    let r = s.batch("lesson_storyboard", |s| build_storyboard(s, &a, warnings));
    if r.is_err() {
        s.name = saved_name;
    }
    r.map_err(|e| ToolError(format!("{e} (nothing was changed)")))
}

const ME: &str = "lesson_storyboard";

/// Canvas geometry and naming shared by every part of a storyboard build.
struct Ctx {
    vw: f64,
    vh: f64,
    /// Size unit: 1 at 720 px on the short side.
    u: f64,
    pace: f64,
    /// Prefix of beat object ids.
    pfx: String,
    /// Seconds where the lesson starts.
    t0: f64,
    show_titles: bool,
}

/// What one beat left behind.
struct BeatOut {
    kind: String,
    /// Ids created by the beat.
    mine: Vec<String>,
    /// (caption text, object id) when the beat reused the previous beat's caption.
    kept_cap: Option<(String, String)>,
}

pub(super) fn build_storyboard(s: &mut Session, a: &StoryboardArgs, warnings: Vec<String>) -> Result<Outcome> {
    let title = a.title.trim().to_string();
    let mut created: Vec<String> = vec![];
    let append = a.append == Some(true);
    let want_card = a.title_card.unwrap_or(!append);
    let want_recap = a.recap.unwrap_or(!append);
    let mut warnings = warnings;
    // objects and variables built before the call are kept; only an empty scene is created afresh
    let kept = !arr(s.scene(), "objects").is_empty() || !crate::scene::var_names(s.scene()).is_empty();
    let existing: Vec<String> = arr(s.scene(), "objects").iter().map(|o| obj_id(o).to_string()).collect();
    if !append && !kept {
        let mut args = json!({"title": title, "aspect": a.aspect.clone().unwrap_or_else(|| "16:9".into())});
        if let Some(au) = &a.audience {
            args["audience"] = json!(au);
        }
        note(&mut created, &call_nested(s, ME, "scene_new", args)?);
    } else if !append {
        call_nested(s, ME, "scene_settings", json!({"title": title}))?;
        if a.aspect.is_some() || a.audience.is_some() {
            warnings.push("`aspect` and `audience` are ignored: the scene already has objects, so it keeps its own".to_string());
        }
    }
    for id in a.keep_hidden.iter().flatten() {
        if !existing.contains(id) {
            warnings.push(format!("`keep_hidden` names `{id}`, which does not exist before the storyboard"));
        }
    }
    let (vw, vh) = viewport(s.scene());
    let c = Ctx {
        vw,
        vh,
        u: vw.min(vh) / 720.0,
        pace: a.pace.unwrap_or(1.0),
        pfx: fresh_prefix(s.scene()),
        t0: if append { a.start.unwrap_or_else(|| end_of(s.scene())) } else { 0.0 },
        show_titles: a.show_titles != Some(false),
    };

    if want_card {
        add_title_card(s, &mut created, &c, &title)?;
    }

    let mut spans: Vec<Value> = vec![];
    // the next beat starts while the previous one is still fading out (a small overlap, no empty frame in between)
    let mut next_start = if want_card { (end_of(s.scene()) - CARD_OVERLAP).max(0.0) } else { c.t0 };
    // the previous beat's own caption (text, object id), for beats that repeat it
    let mut prev_cap: Option<(String, String)> = None;
    let first_start = next_start;
    // objects that stay on screen past their beat
    let mut carried: Vec<String> = vec![];
    for (i, b) in a.beats.iter().enumerate() {
        let n = i + 1;
        let fail = |e: ToolError| ToolError(format!("beat {n} (\"{}\"): {e}", short(&b.caption, 30)));
        let start = next_start;
        let heading_opt = beat_heading(b, c.show_titles);
        let steps: Vec<Value> = prep_steps(b.steps.as_deref().unwrap_or(&[]));
        let out = match &b.recipe {
            Some(r) => recipe_beat(s, &mut created, &c, b, r, n, start, heading_opt.clone().unwrap_or_default(), steps).map_err(fail)?,
            None => plain_beat(s, &mut created, &c, b, n, start, &heading_opt, steps, &prev_cap).map_err(fail)?,
        };
        let end = end_of(s.scene());
        prev_cap = out.kept_cap.or_else(|| out.mine.iter().rev().find(|id| is_caption(s.scene(), id)).map(|id| (b.caption.trim().to_string(), id.clone())));
        spans.push(json!({"beat": n, "id": b.id, "caption": b.caption.trim(), "title": heading_opt, "kind": out.kind, "start": r3(start), "end": r3(end)}));
        let persist = b.persist.or(a.persist).unwrap_or(false);
        let title_id = format!("{}_title", b.id.clone().unwrap_or_else(|| format!("{}{n}", c.pfx)));
        let kept_on = clear_stage(s, &mut created, &c, &out.mine, n, start, end, persist, &title_id).map_err(fail)?;
        carried.extend(kept_on);
        next_start = end;
    }

    // existing objects that no beat reveals are on screen from the first beat on
    if a.reveal_existing != Some(false) {
        let shown = show_existing(s, &mut created, a, &existing, first_start)?;
        carried.extend(shown);
    }
    // a recap needs a clear stage: what stayed on screen fades out as the last beat ends
    if want_recap && !carried.is_empty() {
        let at = r6((next_start - CAPTION_FADE).max(first_start));
        let gone: Vec<Value> = carried.iter().map(|id| json!({"tool": "anim_fade_out", "args": {"target": id, "duration": FADE_OUT}})).collect();
        let id = if c.pfx == "l" { "out_end".to_string() } else { format!("{}out_end", c.pfx) };
        note(&mut created, &call_nested(s, ME, "timeline_parallel", json!({"steps": gone, "id": id, "start": at}))?);
    }

    if want_recap {
        add_recap(s, &mut created, &c, a, &title, next_start, &mut spans)?;
    }

    // a lesson that starts at 0 never starts on an empty frame
    if c.t0 <= 0.0 {
        fix_blank_start(s, ME, true)?;
    }

    let summary = call_nested(s, ME, "scene_summary", json!({}))?;
    let duration = s.scene()["duration"].as_f64().unwrap_or(0.0);
    let nobj = arr(s.scene(), "objects").len();
    Ok(Outcome::new(format!(
        "lesson \"{title}\": {} beat(s){}{}, {duration:.1}s, {nobj} objects",
        a.beats.len(),
        if !want_card { "" } else { " plus title card" },
        if !want_recap { "" } else if !want_card { " plus recap" } else { " and recap" }
    ))
        .created(created)
        .warnings(warnings)
        .data(json!({
            "title": title,
            "duration": duration,
            "objects": nobj,
            "beats": spans,
            "scene": {"title": summary.data["title"], "duration": summary.data["duration"], "viewport": summary.data["viewport"], "captions": summary.data["beats"]},
        })))
}

/// Title card (wraps to at most two lines); visible from its first frame.
fn add_title_card(s: &mut Session, created: &mut Vec<String>, c: &Ctx, title: &str) -> Result<()> {
    let (vw, vh, u, pace, t0) = (c.vw, c.vh, c.u, c.pace, c.t0);
    let safe = r3(vw * 0.9);
    let mut size = 60.0 * u;
    while size > 30.0 * u && prayog_core::text::line_count(title, size as f32, Some(safe as f32)) > 2 {
        size *= 0.92;
    }
    let lh = size * prayog_core::text::LINE_HEIGHT as f64;
    let card_lines = prayog_core::text::line_count(title, size as f32, Some(safe as f32)) as f64;
    note(created, &call_nested(s, ME, "text_add", json!({"text": title, "at": [r3(vw / 2.0), r3(vh * 0.48 - (card_lines - 1.0) * lh / 2.0)], "size": r3(size), "max_width": safe, "id": "card_title"}))?);
    note(
        created,
        &call_nested(
            s,
            ME,
            "timeline_sequence",
            json!({"id": "card", "gap": 0.0, "start": r3(t0), "steps": [
                // a card at t=0 is on screen from the first frame; a later one fades in
                {"tool": "anim_fade_in", "args": {"target": "card_title", "duration": if t0 <= 0.0 { 0.0 } else { r3(0.5 / pace) }}},
                {"tool": "anim_wait", "args": {"seconds": r3(1.4 / pace.max(1.0))}},
                {"tool": "anim_fade_out", "args": {"target": "card_title", "duration": r3(0.5 / pace)}}
            ]}),
        )?,
    );
    Ok(())
}

/// A beat that runs a recipe, then its own `steps`, then closes with its caption.
#[allow(clippy::too_many_arguments)]
fn recipe_beat(s: &mut Session, created: &mut Vec<String>, c: &Ctx, b: &BeatSpec, r: &RecipeCall, n: usize, start: f64, heading: String, steps: Vec<Value>) -> Result<BeatOut> {
    let (vw, vh, pace, pfx) = (c.vw, c.vh, c.pace, &c.pfx);
    let region_at = [r3(vw / 2.0), r3(vh * 0.52)];
    let region_size = [r3(vw * 0.94), r3(vh * 0.69)];
    let mut mine: Vec<String> = vec![];
    let kind = format!("recipe {}", r.name.trim_start_matches("recipe_"));
    let mut args = match &r.args {
        Some(v @ Value::Object(_)) => v.clone(),
        _ => json!({}),
    };
    // physics recipes size their own world: they take no region (`at`, `size`) and no `speed`
    let physics = find_tool(&recipe_tool(&r.name)).is_some_and(|d| d.toolset == "physics_recipes");
    for (k, v) in [("id", json!(b.id.clone().unwrap_or_else(|| format!("{pfx}{n}")))), ("at", json!(region_at)), ("size", json!(region_size)), ("title", json!(heading)), ("start", json!(r3(start)))] {
        if physics && (k == "at" || k == "size") {
            continue;
        }
        if args.get(k).is_none() {
            args[k] = v;
        }
    }
    if pace != 1.0 && !physics && args.get("speed").is_none() {
        args["speed"] = json!(pace);
    }
    let o = call_nested(s, ME, &recipe_tool(&r.name), args)?;
    mine.extend(o.created.iter().cloned());
    note(created, &o);
    if !steps.is_empty() {
        let o = call_nested(s, ME, "timeline_sequence", json!({"steps": steps, "gap": 0.2, "id": format!("{pfx}{n}_steps")}))?;
        mine.extend(o.created.iter().cloned());
        note(created, &o);
    }
    // the beat's own caption closes the beat, shown while the recipe's picture is still on screen
    let o = call_nested(s, ME, "timeline_beat", json!({"caption": b.caption.trim(), "steps": [], "start": r3(end_of(s.scene())), "id": format!("{}_caption", b.id.clone().unwrap_or_else(|| format!("{pfx}{n}"))), "narration": b.narration}))?;
    mine.extend(o.created.iter().cloned());
    note(created, &o);
    Ok(BeatOut { kind, mine, kept_cap: None })
}

/// A beat made of a caption and optional steps (any tier-1 or tier-2 object tool), with its own heading.
#[allow(clippy::too_many_arguments)]
fn plain_beat(s: &mut Session, created: &mut Vec<String>, c: &Ctx, b: &BeatSpec, n: usize, start: f64, heading_opt: &Option<String>, steps: Vec<Value>, prev_cap: &Option<(String, String)>) -> Result<BeatOut> {
    let (vw, vh, u, pfx) = (c.vw, c.vh, c.u, &c.pfx);
    let mut mine: Vec<String> = vec![];
    let mut kept_cap: Option<(String, String)> = None;
    let kind = if steps.is_empty() { "caption".to_string() } else { "steps".to_string() };
    // a beat has a section title that fades in with it (unless hidden)
    let tid = format!("{}_title", b.id.clone().unwrap_or_else(|| format!("{pfx}{n}")));
    let mut all: Vec<Value> = vec![];
    if let Some(heading) = heading_opt {
        // a beat that is only words has nothing else to look at: its heading becomes a large centred title
        // (a large title counts as content for the near-empty-frame lint)
        let mut targs = json!({"text": heading, "id": tid});
        if steps.is_empty() {
            let size = 50.0 * u;
            let safe = r3(vw * 0.9);
            let lines = prayog_core::text::line_count(heading, size as f32, Some(safe as f32)) as f64;
            let lh = size * prayog_core::text::LINE_HEIGHT as f64;
            targs["size"] = json!(r3(size));
            targs["at"] = json!([r3(vw / 2.0), r3(vh * 0.45 - (lines - 1.0) * lh / 2.0)]);
        }
        let o = call_nested(s, ME, "text_title", targs)?;
        mine.extend(o.created.iter().cloned());
        note(created, &o);
        // the very first beat of a scene is on screen from t=0
        let first_frame = start <= 0.0 && n == 1;
        all.push(json!({"tool": "anim_fade_in", "args": {"target": tid, "duration": if first_frame { 0.0 } else { 0.6 }}, "at": 0.0}));
    }
    all.extend(steps);
    let o = call_nested(s, ME, "timeline_beat", {
        let mut ta = json!({"caption": b.caption.trim(), "steps": all, "start": r3(start), "narration": b.narration});
        if let Some(id) = &b.id {
            ta["id"] = json!(id);
        }
        ta
    })?;
    mine.extend(o.created.iter().cloned());
    note(created, &o);
    // the same caption as the beat before: keep that one on screen through this beat, no fade out and in
    let text = b.caption.trim().to_string();
    let mine_cap = mine.iter().rev().find(|id| is_caption(s.scene(), id)).cloned();
    if let (Some((ptext, pid)), Some(cid)) = (prev_cap.clone(), mine_cap) {
        if ptext == text {
            merge_captions(s, &pid, &cid)?;
            mine.retain(|x| *x != cid);
            created.retain(|x| *x != cid);
            kept_cap = Some((text, pid));
        }
    }
    Ok(BeatOut { kind, mine, kept_cap })
}

/// Clear the stage: fade out what this beat showed (top-level things that were revealed), starting as the caption
/// fades, so the next beat (which starts at `end`) fades in over the tail of this fade-out.
/// A group built by a recipe has no reveal of its own (its children are revealed one by one) and the
/// engine keeps an object hidden until its first action, so such a group is switched on at the beat start first.
#[allow(clippy::too_many_arguments)]
fn clear_stage(s: &mut Session, created: &mut Vec<String>, c: &Ctx, mine: &[String], n: usize, start: f64, end: f64, persist: bool, title_id: &str) -> Result<Vec<String>> {
    let pfx = &c.pfx;
    let scene = s.scene().clone();
    let revealed = |id: &str| arr(&scene, "timeline").iter().any(|a| action_target(a) == Some(id) && is_reveal(a));
    let top: Vec<&String> = mine
        .iter()
        .filter(|id| {
            find_object(&scene, id).is_some_and(|o| o.get("role").and_then(Value::as_str) != Some("caption") && !(kind_of(o) == "axes" && o.get("show") == Some(&json!(false))))
                && owner_of(&scene, id).is_none()
        })
        .collect();
    let mut gone: Vec<Value> = vec![];
    let mut carried: Vec<String> = vec![];
    for id in top {
        let is_group = find_object(&scene, id).is_some_and(|o| kind_of(o) == "group");
        if !revealed(id) {
            if !is_group {
                continue;
            }
            note(created, &call_nested(s, ME, "anim_fade_in", json!({"target": id, "start": r6(start), "duration": 0.01}))?);
        }
        if persist && id != title_id {
            carried.push(id.clone());
            continue;
        }
        gone.push(json!({"tool": "anim_fade_out", "args": {"target": id, "duration": FADE_OUT}}));
    }
    if !gone.is_empty() {
        let o = call_nested(s, ME, "timeline_parallel", json!({"steps": gone, "id": if pfx == "l" { format!("out{n}") } else { format!("{pfx}out{n}") }, "start": r6((end - CAPTION_FADE).max(start))}))?;
        note(created, &o);
    }
    Ok(carried)
}

/// Objects that existed before the storyboard, are not revealed by anything and are not meant to stay hidden fade in
/// at `start` (at once when that is 0). Returns their ids (top level only: a group shows its children).
fn show_existing(s: &mut Session, created: &mut Vec<String>, a: &StoryboardArgs, existing: &[String], start: f64) -> Result<Vec<String>> {
    let scene = s.scene().clone();
    let revealed = |id: &str| arr(&scene, "timeline").iter().any(|x| action_target(x) == Some(id) && is_reveal(x));
    let mut shown = vec![];
    for id in existing {
        let Some(o) = find_object(&scene, id) else { continue };
        let hidden_by_design = a.keep_hidden.iter().flatten().any(|h| h == id)
            || o.get("helper") == Some(&json!(true))
            || o.get("role").and_then(Value::as_str) == Some("caption")
            || (kind_of(o) == "axes" && o.get("show") == Some(&json!(false)))
            || (matches!(kind_of(o), "graph" | "derivative_graph") && arr(&scene, "objects").iter().any(|p| obj_id(p) != id && refs_of(p).iter().any(|r| r == id)));
        if hidden_by_design || revealed(id) || owner_of(&scene, id).is_some() {
            continue;
        }
        note(created, &call_nested(s, ME, "anim_fade_in", json!({"target": id, "start": r6(start), "duration": if start <= 0.0 { 0.0 } else { 0.3 }}))?);
        shown.push(id.clone());
    }
    Ok(shown)
}

/// Recap: items appear one by one, each readable for its reading time; the recap lasts reading time + RECAP_PAD.
fn add_recap(s: &mut Session, created: &mut Vec<String>, c: &Ctx, a: &StoryboardArgs, title: &str, start: f64, spans: &mut Vec<Value>) -> Result<()> {
    let (vw, vh, u) = (c.vw, c.vh, c.u);
    let u_chars = |t: &str| t.chars().count() as f64;
    let reads: Vec<f64> = a.beats.iter().map(|b| (u_chars(b.caption.trim()) / CHARS_PER_SEC).max(1.0)).collect();
    let reading: f64 = reads.iter().sum();
    let left = vw * 0.12;
    let max_w = (vw * 0.95 - left).max(120.0);
    let items: Vec<String> = a.beats.iter().map(|b| b.caption.trim().to_string()).collect();
    let (y0, y_max) = (vh * 0.30, vh * 0.9);
    let layout = |sz: f64| -> (f64, f64) {
        let lh = sz * prayog_core::text::LINE_HEIGHT as f64;
        let spacing = sz * 1.5;
        let h: f64 = items.iter().map(|t| spacing + (prayog_core::text::line_count(&format!("• {t}"), sz as f32, Some(max_w as f32)) as f64 - 1.0) * lh).sum::<f64>() - spacing;
        (spacing, h)
    };
    let mut sz = 30.0 * u;
    while sz > 20.0 * u && y0 + layout(sz).1 > y_max {
        sz *= 0.94;
    }
    let spacing = layout(sz).0;
    note(created, &call_nested(s, ME, "text_add", json!({"text": "Recap", "at": [r3(vw / 2.0), r3(vh * 0.17)], "size": r3(44.0 * u), "id": "recap_head"}))?);
    note(created, &call_nested(s, ME, "text_list", json!({"items": items, "at": [r3(left), r3(y0)], "size": r3(sz), "spacing": r3(spacing), "max_width": r3(max_w), "id": "recap_list"}))?);
    let want = reading + RECAP_PAD;
    let cap = if title.chars().count() <= 60 && (u_chars(title) + 7.0) / CHARS_PER_SEC <= want { format!("Recap: {title}") } else { "Recap".to_string() };
    let mut steps = vec![
        json!({"tool": "anim_fade_in", "args": {"target": "recap_head", "duration": 0.6}}),
        // the list group has no reveal of its own: switch it on, then reveal the items one at a time
        json!({"tool": "anim_fade_in", "args": {"target": "recap_list", "duration": 0.01}}),
    ];
    let mut t = RECAP_FIRST;
    for (k, r) in reads.iter().enumerate() {
        steps.push(json!({"tool": "anim_fade_in", "args": {"target": format!("recap_list_i{k}"), "duration": 0.5}, "at": r3(t)}));
        t += r;
    }
    let o = call_nested(s, ME, "timeline_beat", json!({"caption": cap, "start": r3(start), "min_duration": r3(want), "steps": steps}))?;
    note(created, &o);
    let beat_end = o.data["beat_end"].as_f64().unwrap_or(start + want);
    spans.push(json!({"beat": a.beats.len() + 1, "caption": cap, "kind": "recap", "start": r3(start), "end": r3(end_of(s.scene())), "reading_time": r3(reading), "duration": r3(beat_end - start)}));
    Ok(())
}
