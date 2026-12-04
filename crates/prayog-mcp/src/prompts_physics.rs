//! The physics lesson prompt `make_physics_lesson` and the physics style-guide resource. Pure functions.
use prayog_tools::tools::lint::{CHARS_PER_SEC, MIN_CAPTION_SECS};
use prayog_tools::tools::physics::{C_ACC, C_BODY, C_FORCE, C_GROUND, C_MUTED, C_NET, C_VEL};
use rmcp::model::{GetPromptResult, Prompt, PromptArgument, PromptMessage, Role};

pub const MAKE_PHYSICS_LESSON: &str = "make_physics_lesson";
pub const STYLE_URI: &str = "prayog://physics-style-guide";
const DEFAULT_LENGTH: u32 = 40;
const DEFAULT_AUDIENCE: &str = "high school";

/// The recipes the prompt points at: every tool in the `physics_recipes` toolset, read from the registry so the list cannot go stale.
pub fn recipes() -> Vec<&'static str> {
    prayog_tools::registry::registry().iter().filter(|d| d.toolset == "physics_recipes").map(|d| d.name).collect()
}

pub fn list() -> Vec<Prompt> {
    vec![Prompt::new(
        MAKE_PHYSICS_LESSON,
        Some("Guided workflow: plan beats, build with the physics tools and recipes, lint, check the formulas with the CAS, look at a contact sheet and export a short physics lesson video."),
        Some(vec![
            PromptArgument::new("topic").with_description("What the lesson explains, e.g. \"projectile motion\"").with_required(true),
            PromptArgument::new("length").with_description("Target length in seconds (default 40)").with_required(false),
            PromptArgument::new("audience").with_description("Who it is for (default \"high school\")").with_required(false),
        ]),
    )]
}

/// Every backticked word is a registered tool name (checked by a unit test).
pub fn make_physics_lesson_text(topic: &str, length: u32, audience: &str) -> String {
    let beats = (length / 10).clamp(1, 6);
    format!(
        "Make a {length}-second animated physics lesson on \"{topic}\" for a {audience} audience, using the Prayog tools. Work through these steps in order.\n\
\n\
1. Orient. Call `help` and `toolsets_list`, then read the resource {STYLE_URI} (units, vector colours, pacing) and prayog://style-guide. Call `toolsets_enable` for physics, physics_recipes, text, anim, lesson and output, and `open_preview` so the user can watch.\n\
2. Plan the beats. About {beats} beat(s): set-up (what moves, what is given), the motion with the key force or vector, the result with its formula. Write one short caption per beat with its numbers and units. If a recipe fits the topic, use it: {recipes}. A recipe is one call that builds the title, world, motion and captions and returns its key numbers; a lesson is one recipe or several played one after another (pass start times so the next one begins after the previous). Call `scene_new` first (16:9, audience matching {audience}).\n\
3. Build. Without a fitting recipe, compose the lesson from the tier-2 tools: `phys_world` first (SI axes, ground, scale bar), then `phys_body`, `phys_vector`, `phys_projectile`, `phys_kinematics`, `phys_shm`, `phys_pendulum`, `phys_solve` (general RK4 solver: damped and driven springs, double pendulum, coupled masses, drag projectile, or custom formula forces), `phys_free_body`, `phys_collision`, `phys_circular`, `phys_wave`, `phys_orbit`, `phys_rays` (refraction with Snell's law and total internal reflection, plane mirror with virtual image, shadow of a block), `phys_energy_bars`. Follow the style guide: every number has its unit, every arrow a label, velocity arrows cyan and forces orange, every body stays inside the world. Show the setup within the first second and size each caption to its reading time up front: `lesson_autofix` shifts later actions when it stretches a caption, which desyncs physics motion.\n\
4. Check the formulas. Every tool returns its key numbers (range, period, acceleration, energy...). For each one call `cas` (evaluate, with the inputs as vars) on the textbook formula and compare it with the tool's number; fix the scene, not the check, when they differ. Quote only checked numbers in captions.\n\
5. Lint. Call `lint_scene`, then `lesson_autofix`, then `lint_scene` again. Besides the usual rules the physics lint reports: missing_units (a physics value or axis without units), unlabelled_vector (an arrow without a label) and body_off_world (a body leaving the world frame), ray_snell (a refraction that breaks n1 sin i = n2 sin r) and junction_current (currents at a circuit junction that do not sum equal). Resolve everything it reports before going on.\n\
6. Look at it. Call `render_contact_sheet` and actually look at the image: an empty start, a dead tail after the motion ends, labels over bodies or over each other, clipped text. Fix and look again.\n\
7. Save and export. Call `scene_save` with a short name, then `export_vtt` for the captions and `export_video`, and report the file paths.\n\
\n\
Do not skip the formula check or the contact sheet. Finish with a two-line summary: what the lesson shows (with its key numbers) and where the file is.",
        recipes = recipes().iter().map(|r| format!("`{r}`")).collect::<Vec<_>>().join(", "),
    )
}

/// `prompts/get` for this prompt. The error string is mapped to an invalid-params error by the caller.
pub fn get(args: Option<&serde_json::Map<String, serde_json::Value>>) -> Result<GetPromptResult, String> {
    let str_arg = |k: &str| args.and_then(|a| a.get(k)).and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty());
    let topic = str_arg("topic").ok_or("missing required argument `topic`")?;
    let length = match args.and_then(|a| a.get("length")) {
        None | Some(serde_json::Value::Null) => DEFAULT_LENGTH,
        Some(v) => {
            let n = v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())).ok_or("`length` must be a number of seconds")?;
            if !(5.0..=600.0).contains(&n) {
                return Err("`length` must be between 5 and 600 seconds".into());
            }
            n.round() as u32
        }
    };
    let audience = str_arg("audience").unwrap_or(DEFAULT_AUDIENCE);
    Ok(GetPromptResult::new(vec![PromptMessage::new_text(Role::User, make_physics_lesson_text(topic, length, audience))]).with_description(format!("Make a {length}s physics lesson on {topic}")))
}

/// The physics style guide; the numbers and colours come from the code.
pub fn style_guide() -> String {
    format!(
        "# Prayog physics style guide\n\n\
Read together with prayog://style-guide (text sizes, margins, palette); this page adds what is specific to physics scenes.\n\n\
## Units\n\
SI throughout: metres (m), seconds (s), kilograms (kg), newtons (N), joules (J), m/s, m/s^2. Axes are labelled `x (m)` and `y (m)`; energy bars `E (J)`. Every number in a label or caption carries its unit (`F = 12 N`, `T = 2.01 s`, never a bare `12`). Write formulas with symbols and the number after (`T = 2π√(m/k) = 2.01 s`). Round for display (2 to 3 significant figures) but check the unrounded value with `cas`.\n\n\
## Vector colours\n\
Always the same colour for the same kind of vector, so viewers learn the code:\n\
- velocity {C_VEL} (cyan), label `v`\n\
- force {C_FORCE} (orange), label `F`, `mg`, `N`, `f`\n\
- acceleration {C_ACC} (green), label `a`\n\
- net force {C_NET} (purple), label `F_net`\n\
- bodies {C_BODY} (yellow); ground and walls {C_GROUND}; scale bars, axis labels and helper lines {C_MUTED}.\n\
Every arrow has a label with its symbol (and its value when it is the point of the beat). Arrow length is proportional to magnitude within a scene: do not rescale one kind of vector between beats. Labels sit past the tip of the arrow and clear of the body.\n\n\
## World and scale\n\
One `phys_world` per scene region, drawn at equal scale on both axes (no distorted circles or angles). A body never leaves the world frame; size the world from the motion's range and peak. Keep a scale bar unless a graph sits right under the world.\n\n\
## Pacing\n\
Show the set-up within the first second and the motion by about 1.5 s. Real physics is often too fast: use a `time_scale` so one cycle or flight takes 2 to 8 s, and say so in the caption when it matters. Captions are read at {CHARS_PER_SEC} characters per second, at least {MIN_CAPTION_SECS} s each, and one idea per caption. Keep the tail after the motion ends under 1.5 s plus the last caption's reading time. Captions are sized up front and never overlap each other.\n\n\
## Recipes\n\
{recipes}\n\n\
Each recipe is one call that returns its key numbers (range, period, acceleration, momentum, energy ...). Check each against the textbook formula with `cas` before quoting it.\n\n\
## Physics lint\n\
`lint_scene` also reports: missing_units (a physics label or axis without units), unlabelled_vector (an arrow without a label) and body_off_world (a body that leaves its world frame at some time), ray_snell (refraction angles that break Snell's law) and junction_current (currents at a junction that differ). Fix the cause, do not hide the object.\n",
        recipes = recipes().iter().map(|r| format!("- `{r}`")).collect::<Vec<_>>().join("\n"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use prayog_tools::registry::registry;

    #[test]
    fn every_backticked_tool_in_the_prompt_is_registered() {
        let text = make_physics_lesson_text("projectile motion", 40, "high school");
        for (i, part) in text.split('`').enumerate() {
            if i % 2 == 1 {
                assert!(registry().iter().any(|d| d.name == part), "prompt mentions unregistered tool `{part}`");
            }
        }
        for must in ["help", "toolsets_list", "toolsets_enable", "open_preview", "scene_new", "phys_world", "phys_body", "phys_vector", "phys_projectile", "phys_kinematics", "phys_shm", "phys_pendulum", "phys_free_body", "phys_collision", "phys_circular", "phys_wave", "phys_orbit", "phys_energy_bars", "cas", "lint_scene", "lesson_autofix", "render_contact_sheet", "scene_save", "export_vtt", "export_video"] {
            assert!(text.contains(&format!("`{must}`")), "missing {must}");
        }
        for r in recipes() {
            assert!(registry().iter().any(|d| d.name == r), "recipe {r} is not a tool");
            assert!(text.contains(&format!("`{r}`")), "recipe {r} missing from the prompt");
        }
        // the prompt lists the whole recipe toolset (12 recipes), none left out
        assert_eq!(recipes().len(), 12);
        assert!(text.contains(STYLE_URI));
        // the lint names the prompt promises exist as lint codes
        for code in ["missing_units", "unlabelled_vector", "body_off_world", "ray_snell", "junction_current"] {
            assert!(text.contains(code));
        }
    }

    #[test]
    fn defaults_and_errors() {
        let mut a = serde_json::Map::new();
        a.insert("topic".into(), "projectile motion".into());
        let s = serde_json::to_string(&get(Some(&a)).unwrap()).unwrap();
        assert!(s.contains("projectile motion") && s.contains("40-second") && s.contains("high school"));
        assert!(get(None).is_err());
        a.insert("length".into(), 2.into());
        assert!(get(Some(&a)).is_err());
        a.insert("length".into(), "90".into());
        a.insert("audience".into(), "university".into());
        let s = serde_json::to_string(&get(Some(&a)).unwrap()).unwrap();
        assert!(s.contains("90-second") && s.contains("university"));
    }

    #[test]
    fn style_guide_cites_the_colour_constants_and_every_recipe() {
        let g = style_guide();
        for c in [C_VEL, C_FORCE, C_ACC, C_NET, C_BODY, C_GROUND, C_MUTED] {
            assert!(g.contains(c), "colour {c} missing");
        }
        for r in recipes() {
            assert!(g.contains(r));
        }
        assert!(g.contains(&format!("{CHARS_PER_SEC}")) && g.contains("m/s^2"));
    }
}
