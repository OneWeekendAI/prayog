//! `lesson_*` tools: storyboard, autofix and retime.
//! `storyboard` builds a lesson, `autofix`/`fixes`/`compose` repair lint issues, `retime` rescales beats to a reading pace.

use crate::tools::timeline_plus::Step;
use crate::registry::ToolDef;
use crate::scene::find_object;
use crate::tool;
use crate::tools::core::Empty;
use crate::types::Time;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;


mod autofix;
mod compose;
mod fixes;
mod fixes_quality;
mod retime;
mod storyboard;

use autofix::lesson_autofix;
use retime::lesson_retime;
use storyboard::lesson_storyboard;

/// A recipe to run inside a beat.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RecipeCall {
    /// Recipe name, with or without the prefix: "derivative_slope" or "recipe_derivative_slope".
    pub name: String,
    /// The recipe's own arguments (f, x_range, a, b ...). The storyboard fills in `id`, `at`, `size`, `title` (the beat caption) and `speed` unless you set them.
    pub args: Option<Value>,
}

/// One beat of the lesson.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BeatSpec {
    /// Optional stable id for this beat (starts with a letter; letters, digits, `_`; max 32 chars; unique in the storyboard). The beat's timeline tag is this id and its objects are named from it (`<id>_caption`, `<id>_title`, recipe `<id>`), so later `timeline_*` calls can target it. Default: generated (`beat1`, `l1_title` ...).
    pub id: Option<String>,
    /// What the viewer reads, shown as the caption at the bottom (long captions wrap). Also the heading of the beat unless `title` is given.
    pub caption: String,
    /// Section heading at the top of the beat: a text, `false` for none, or leave it out for the default (the caption, unless the storyboard has `show_titles: false`).
    pub title: Option<BeatTitle>,
    /// A recipe to build and play in this beat.
    pub recipe: Option<RecipeCall>,
    /// Tier-1 tool calls (creating tools, `anim_*`) played in this beat, wrapped in `timeline_beat` with the caption. After a recipe they play once the recipe ends.
    pub steps: Option<Vec<Step>>,
    /// Keep the objects this beat creates on screen into the following beats (default: the storyboard's `persist`, else false = they fade out when the beat ends). The beat's heading and caption always fade. When a recap follows, persisted objects fade out as the last beat ends; without a recap they stay on the final frame.
    pub persist: Option<bool>,
    /// Text to speak for this beat instead of the caption (`narrate`; TeX between $ is turned into words).
    pub narration: Option<String>,
}

/// A beat's heading: its own text, or a switch (`false` hides it, `true` uses the caption).
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum BeatTitle {
    Show(bool),
    Text(String),
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StoryboardArgs {
    /// Lesson title: shown on the title card and used as the scene title.
    pub title: String,
    /// 16:9 (default), 9:16, 1:1 or 4:3.
    pub aspect: Option<String>,
    /// 1 to 12 beats, played in order.
    pub beats: Vec<BeatSpec>,
    /// Pace of recipes and the title card: 1 is the default, 2 twice as fast, 0.5 half speed (0.25 to 4).
    pub pace: Option<f64>,
    /// Add the closing recap (heading, list of the beat captions, "Recap: ..." caption). Default true. Pass false to build only part of a lesson and carry on with `timeline_beat`.
    pub recap: Option<bool>,
    /// Add the opening title card. Default true; false starts the first beat at 0 s.
    pub title_card: Option<bool>,
    /// Give every beat a heading (default true). false: no beat has a heading unless it sets its own `title` text; no "Intro" or caption-copy heading is ever invented.
    pub show_titles: Option<bool>,
    /// Objects and variables that already exist are always kept (a call on an empty scene builds a fresh one, as before; the scene keeps its size, so `aspect` and `audience` are ignored then). Existing objects that no beat step reveals are shown from the lesson's first beat (see `reveal_existing`, `keep_hidden`). `append: true` additionally starts the beats after the current end of the timeline (or at `start`) and makes the title card and the recap default to false (set `title_card: true` / `recap: true` to add them); without it the beats start at 0 s on top of any existing timeline.
    pub append: Option<bool>,
    /// Seconds where the first beat starts when `append` is true (default: the current end of the timeline).
    pub start: Option<f64>,
    /// Default for every beat's `persist` (default false).
    pub persist: Option<bool>,
    /// Show objects that existed before the storyboard and that no step reveals, from the first beat on (default true; they fade out before the recap). false leaves them hidden.
    pub reveal_existing: Option<bool>,
    /// Ids of existing objects that stay hidden until a step reveals them (they are not shown at the start).
    pub keep_hidden: Option<Vec<String>>,
    /// primary | middle | secondary (default) | higher | university: scales default caption, tick-label and value-text sizes (ignored with `append`: the scene keeps its own).
    pub audience: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RetimeArgs {
    /// Reading speed in characters per second (3 to 40). Give this or `wpm`.
    pub chars_per_sec: Option<f64>,
    /// Speaking speed in words per minute (30 to 400; chars/s = wpm / 10, so 150 wpm = 15 chars/s). Give this or `chars_per_sec`.
    pub wpm: Option<f64>,
    /// Only lengthen beats (never shorten one). Default false.
    pub only_stretch: Option<bool>,
}

/// Lengthen every captioned beat that is shorter than its narration audio (what `narrate` runs after synthesis).
pub fn stretch_to_narration(s: &mut crate::Session) -> crate::Result<()> {
    retime::lesson_retime(s, RetimeArgs { chars_per_sec: Some(crate::tools::lint::CHARS_PER_SEC), wpm: None, only_stretch: Some(true) }).map(|_| ())
}

pub fn defs() -> Vec<ToolDef> {
    vec![
        tool!(
            "lesson_storyboard",
            "lesson",
            5,
            "Build a whole lesson in one call: a lesson built on the current scene: objects and variables that already exist are KEPT (an empty scene is created fresh; `append: true` also starts the beats after the current end or at `start`, with no title card or recap by default), existing objects that no step reveals are shown from the first beat on (`keep_hidden: [ids]` or `reveal_existing: false` leaves them hidden; they fade out before the recap), with a title card (visible from t=0, never a blank first frame), then each beat in order (1 to 12 beats; a recipe, or a caption with steps: any tier-1 or tier-2 tool that creates or animates objects, e.g. shape_*, text_math, layout_axes, grid_transform, rearrange, function_box, balance_scale, anim_*; not lesson_*, export or scene tools), then a recap. `recap: false` and `title_card: false` leave those out, so you can build a partial lesson and continue with `timeline_beat` (start \"end\" or \"after:<id>+s\"). `pace` speeds up or slows down recipes and the title card. A recipe beat plays the recipe's own captions first, then the beat's `caption` is shown as a closing caption (with any `steps` before it) while the recipe is still on screen, so the caption always appears in the video and in export_vtt. Recipes get a region that fits the canvas and fade out when their beat ends. What a beat creates fades out when the beat ends unless the beat (or the storyboard) sets `persist: true`: then it stays on screen into later beats (and on the final frame when there is no recap). Creator steps (shape_*, text_math, layout_axes, function_box ... any tool with a `reveal` argument) show what they create at the step's time by default; `reveal: false` opts out, and a later anim_fade_in / anim_draw / anim_write step on the same id replaces the automatic reveal. Steps are validated before anything runs; any failure rolls the whole storyboard back (one undo step). Beats with the same caption as the one before keep one caption on screen (no fade out and in). A beat may carry an `id` for later edits. `title: false` on a beat, or `show_titles: false`, leaves out the heading. Returns the scene summary with each beat's time span.",
            StoryboardArgs,
            r#"{"title":"What is a derivative?","beats":[{"caption":"The slope of a curve","recipe":{"name":"derivative_slope"}},{"caption":"Zooming in on a limit","recipe":{"name":"limit_approach"}}]}"#,
            lesson_storyboard
        ),
        tool!(
            "lesson_autofix",
            "lesson",
            5,
            "Run lint and fix what can be fixed: shrink text or a formula that runs past the canvas edge (down to 70% of its size or the audience minimum) and only then nudge it the shortest way back inside, over its whole motion, wrapping plain caption text as a last resort, nudge overlapping text apart by the smallest displacement (never more than 15% of the frame: beyond that it is reported; text that is never on screen together is left alone), lengthen captions that are shown too briefly, pull off-canvas items back into the canvas, raise tiny text and text under the audience minimum, reveal never-shown objects that something else animates. Fixes `small_content` and `off_centre` by resizing and recentring the axes (everything on them follows; free groups beside them are moved too when only recentring). A text attached to another object (`text_label`, or placed on axes) is never translated: the free text it collides with moves instead, otherwise the issue stays in `remaining` with a reason. Also fixes `text_over_curve` (nudges the text clear of the line, never text attached to another object; a caption jumps to the other band, or the plot's axes shrink away from it) and `empty_frame` (starts the next reveal 0.2 s before the previous content has faded out); `lone_glyph` is only reported (which figure it belongs to is a judgement). Also fixes `blank_start` (moves the first reveal to t=0, or shows it without a fade) and `dead_time` (pulls later actions earlier so no gap is over 0.8 s). Returns what was fixed and what remains (with reasons). One undo step.",
            Empty,
            "{}",
            lesson_autofix
        ),
        tool!(
            "lesson_retime",
            "lesson",
            5,
            "Rescale every beat to a reading or speaking pace: each captioned beat lasts its caption's reading time at that pace (plus a short pad), with the timing inside the beat kept in proportion. Beats stretch or shrink by at most 2x to 3x. Afterwards dead time (over 1.5 s with nothing moving and no caption being read) is closed to 0.8 s.",
            RetimeArgs,
            r#"{"wpm":130}"#,
            lesson_retime
        ),
    ]
}

pub(super) fn viewport(scene: &Value) -> (f64, f64) {
    (scene.pointer("/viewport/w").and_then(Value::as_f64).unwrap_or(1280.0), scene.pointer("/viewport/h").and_then(Value::as_f64).unwrap_or(720.0))
}

pub(super) fn end_of(scene: &Value) -> f64 {
    Time::Ref("end".into()).resolve(scene).unwrap_or(0.0)
}

pub(super) fn short(text: &str, max: usize) -> String {
    let t = text.trim();
    if t.chars().count() <= max {
        t.to_string()
    } else {
        let cut: String = t.chars().take(max.saturating_sub(1)).collect();
        format!("{}…", cut.trim_end())
    }
}

pub const MARGIN: f64 = 6.0;

pub(super) fn is_caption(scene: &Value, id: &str) -> bool {
    find_object(scene, id).is_some_and(|o| o.get("role").and_then(Value::as_str) == Some("caption"))
}
