//! MCP prompts: guided workflows. Pure functions, unit-testable without stdio.
use rmcp::model::{GetPromptResult, Prompt, PromptArgument, PromptMessage, Role};

pub const MAKE_LESSON: &str = "make_lesson";
const DEFAULT_LENGTH: u32 = 30;
const DEFAULT_AUDIENCE: &str = "high school";

pub fn list() -> Vec<Prompt> {
    let mut v = vec![Prompt::new(
        MAKE_LESSON,
        Some("Guided workflow: plan beats, build, verify the math, lint, look, fix and export a short math lesson video."),
        Some(vec![
            PromptArgument::new("topic").with_description("What the lesson explains, e.g. \"chain rule\"").with_required(true),
            PromptArgument::new("length_seconds").with_description("Target length in seconds (default 30)").with_required(false),
            PromptArgument::new("audience").with_description("Who it is for (default \"high school\")").with_required(false),
        ]),
    )];
    v.extend(super::prompts_physics::list());
    v
}

/// Build the `make_lesson` text. Every backticked word is a registered tool name (checked by a unit test).
pub fn make_lesson_text(topic: &str, length_seconds: u32, audience: &str) -> String {
    format!(
        "Make a {length_seconds}-second animated math lesson on \"{topic}\" for a {audience} audience, using the Prayog tools. Work through these steps in order.\n\
\n\
1. Orient. Call `help` and `toolsets_list`. Read the resources prayog://style-guide and prayog://catalog, and look at one prayog://samples/<name> scene if you want a model.\n\
2. Enable what you need. Call `toolsets_enable` for the toolsets your plan uses (at least lesson, and usually object, style, text, anim, graph, math, check, output). Then call `open_preview` so the user can watch the lesson take shape in their browser as you edit (do this first, before building anything); `preview_status` tells you whether a tab is connected.\n\
3. Plan the beats. Aim for about {beats} beats, so each caption has time to be read. Write one short caption per beat and decide what is shown. Prefer `lesson_storyboard` with a recipe per beat (the recipe_* tools list what exists); for a beat with no fitting recipe, first check the primitives toolset (`grid_of_squares` for multiplication as area, `rearrange` to cut a shape into pieces and re-lay them, `balance_scale` for equations, `function_box` for input, rule, output), else give a caption plus steps (any tier-1 or tier-2 tool that creates or animates objects, including those primitives, layout_axes, grid_transform and text_math; a created object appears with its beat by default (reveal: false opts out; a later anim_fade_in/anim_draw step on the same id replaces it); the step actions start at the beat start plus the step's at offset, so lesson_retime scales them), which `lesson_storyboard` wraps with `timeline_beat`. Know its limits: it KEEPS objects and variables you built before the call (an empty scene is created fresh); existing objects no step reveals are shown from the first beat (keep_hidden: [ids] or reveal_existing: false to hide them), append: true makes the beats follow the current end (or start at the start argument) with title card and recap off, and what a beat creates fades out at its end unless the beat (or the storyboard) sets persist: true, which keeps it on screen into later beats (it clears before the recap, or stays on the last frame without one), takes 1 to 12 beats, and adds a title card (visible from the first frame) and a closing recap unless you pass recap: false and title_card: false. A beat with title: false (or show_titles: false for all) has no heading, and beats that repeat the previous caption keep one caption on screen. A recipe beat plays the recipe's own captions and then shows your beat caption. pace (0.25 to 4) speeds up or slows down recipes and the card, and the default pace is slow (two beats can use 40 s), so budget the length. For a lesson that is only partly recipes, build the first part with `lesson_storyboard` (recap off) and add the rest with `timeline_beat`, using start: \"after:<beat id>+0.5\" for a gap after an earlier beat.\n\
4. Verify the math before you show it. Use `cas` (derivative, simplify, evaluate, equivalent, expand, solve; constants need no vars, i is the imaginary unit, asin/acos/atan/erf exist) on every equation step and every claimed result. Fix any step that is not equivalent before it goes into a caption or label.\n\
5. Build. Pick the scene audience (primary, middle, secondary, higher or university) to match the {audience} audience: pass audience to `lesson_storyboard` or `scene_new`, or set it with `scene_settings` before adding anything; default sizes of captions, axis tick labels and value text scale with it. Axes write multiples of pi as ticks on their own when the range is a multiple of π/2 (tick_format), can hide one axis (show_x_axis, show_y_axis) and clip graphs, areas and parametric curves to their box. Fill the frame with the picture and keep it centred. Call `lesson_storyboard` (or `scene_new` then the creating tools). It validates everything first and rolls back on failure, so read the error and retry. Text labels can show live numbers: `text_value` and `text_add` accept full expressions in templates, e.g. {{X^3/6 - X^2 + X:.2f}}, so a readout needs no extra variable. Write every formula as TeX, never as Unicode plain text: use `text_math` for one expression, or `text_equation` with tex: true (and align_on: \"=\" for a derivation, so the equals signs line up). Mark parts with \\id{{name}}{{...}} and animate them with the parts argument of `anim_highlight` and `anim_recolor`; `anim_write` writes a formula term by term (mode: term, glyph or fade). Use `anim_morph_math` for algebra steps: it turns a formula into the next line (to_tex) with matching terms gliding to their new places (path: arc for a term that swaps sides) and the rest fading, instead of a fade out and in; pin pairs with the same \\id{{name}}{{...}} on both sides. Put math inside captions, titles and labels with $...$ (for example caption \"the sum is $\\frac{{n(n+1)}}{{2}}$\"); never spell a fraction as ASCII like n(n+1)/2 in a caption. A dollar sign that is not math is written \\$. In `text_equation` with align_on, a continuation line without the token starts under the right-hand side. Deleting a group with `object_delete` removes its children too. For a topic the viewer can explore (a parameter that changes the picture), add the variable with `var_add`, draw a `ui_slider` for it with interactive: true (and beat = the beat id after which the player should pause); the interactive player then offers a real slider that overrides the variable.\n\
6. Check quality. Call `lint_scene`, then `lesson_autofix`, then `lint_scene` again. `lesson_autofix` also enlarges a small picture and recentres an off-centre one (small_content, off_centre) by resizing the axes. Resolve whatever it returns as remaining by hand (it never moves objects that follow axes or variables, nor labels attached to an object such as `text_label` texts; resize the figure instead).\n\
7. Fit the pacing. Call `lesson_retime` so each caption lasts its reading time (it also closes dead time, stretches over 1.5 s where nothing moves and no text is being read; `lint_scene` reports them as dead_time, and a blank first frame as blank_start, both fixed by `lesson_autofix`), then call `lint_scene` again (retiming moves things) and check the total is near {length_seconds} seconds. If it is far off, cut or merge beats and rebuild.\n\
8. State the key visual facts. CAS only checks written equations, not what is drawn. After retime, state 3 to 6 key visual facts with `check_geometry` (for example: the arrows coloured as eigenvectors lie on the eigen-line, visible_count of the dots equals the number the caption says, the object a caption names is visible_during that beat, a point is in_view of its axes, an object's color_of equals the colour the same quantity has in the TeX, an unwrapped arc keeps its length_ratio). It reports measured values and stores the facts in the scene, so `lint_scene` re-runs them as geometry_check issues. Fix every failure in the drawing (not by loosening the check), then lint again.\n\
9. Look at it. Call `render_contact_sheet` and actually look at the image: overlaps, clipping, empty frames, unreadable text. If something is wrong, fix it and look again.\n\
10. Optional voice-over. If the user wants narration, call `narrate` (backend auto; the speech is made locally unless a cloud backend is asked for). It speaks each caption, with $TeX$ turned into words, or the beat's narration text when the spoken words should differ from the caption (set it on `timeline_beat` / `lesson_storyboard` beats). It writes the WAV and lengthens any beat shorter than its audio, so call `lint_scene` again afterwards. Then `export_video` with narration set to true.\n\
11. Save and export. Call `scene_save` with the path projects/<slug>/scene.json (slug from the topic; this is also the default, so keep the lesson with its exports; never save into web/src/scenes unless it is a built-in sample), then `export_vtt` for the captions and `export_video`, and report the file paths.\n\
\n\
Do not skip the math check or the contact sheet. Finish with a two-line summary: what the lesson covers and where the file is.",
        beats = (length_seconds / 6).clamp(2, 12),
    )
}

/// `prompts/get`. The error string is mapped to an invalid-params error by the caller.
pub fn get(name: &str, args: Option<&serde_json::Map<String, serde_json::Value>>) -> Result<GetPromptResult, String> {
    if name == super::prompts_physics::MAKE_PHYSICS_LESSON {
        return super::prompts_physics::get(args);
    }
    if name != MAKE_LESSON {
        return Err(format!("unknown prompt `{name}` (available: {MAKE_LESSON}, {})", super::prompts_physics::MAKE_PHYSICS_LESSON));
    }
    let str_arg = |k: &str| args.and_then(|a| a.get(k)).and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty());
    let topic = str_arg("topic").ok_or("missing required argument `topic`")?;
    let length = match args.and_then(|a| a.get("length_seconds")) {
        None | Some(serde_json::Value::Null) => DEFAULT_LENGTH,
        Some(v) => {
            let n = v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())).ok_or("`length_seconds` must be a number")?;
            if !(5.0..=600.0).contains(&n) {
                return Err("`length_seconds` must be between 5 and 600".into());
            }
            n.round() as u32
        }
    };
    let audience = str_arg("audience").unwrap_or(DEFAULT_AUDIENCE);
    Ok(GetPromptResult::new(vec![PromptMessage::new_text(Role::User, make_lesson_text(topic, length, audience))]).with_description(format!("Make a {length}s lesson on {topic}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use prayog_tools::registry::registry;

    #[test]
    fn every_backticked_tool_is_registered() {
        let text = make_lesson_text("chain rule", 30, "high school");
        for (i, part) in text.split('`').enumerate() {
            if i % 2 == 1 {
                assert!(registry().iter().any(|d| d.name == part), "prompt mentions unregistered tool `{part}`");
            }
        }
        for must in ["help", "toolsets_list", "toolsets_enable", "lesson_storyboard", "timeline_beat", "cas", "lint_scene", "lesson_autofix", "lesson_retime", "render_contact_sheet", "scene_save", "export_video", "open_preview", "preview_status", "export_vtt", "object_delete", "text_value"] {
            assert!(text.contains(&format!("`{must}`")), "missing {must}");
        }
    }

    #[test]
    fn defaults_and_errors() {
        let mut a = serde_json::Map::new();
        a.insert("topic".into(), "chain rule".into());
        let r = get(MAKE_LESSON, Some(&a)).unwrap();
        let s = serde_json::to_string(&r).unwrap();
        assert!(s.contains("chain rule") && s.contains("30-second") && s.contains("high school"));
        assert!(get(MAKE_LESSON, None).is_err());
        assert!(get("nope", Some(&a)).is_err());
        a.insert("length_seconds".into(), 0.into());
        assert!(get(MAKE_LESSON, Some(&a)).is_err());
    }
}
