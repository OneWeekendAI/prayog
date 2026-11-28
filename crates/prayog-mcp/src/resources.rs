//! MCP resources: schema, tool catalog, sample scenes, style guide. Pure functions, no stdio.
use prayog_tools::registry::registry;
use prayog_tools::tools::lesson::MARGIN;
use prayog_tools::tools::lint::{CHARS_PER_SEC, LARGE_TITLE, MIN_CAPTION_SECS, MIN_TEXT};
use prayog_tools::types::default_palette;

const MD: &str = "text/markdown";
const JSON: &str = "application/json";

const SCHEMA_TEXT: &str = include_str!("schema.txt");

/// Sample scenes embedded at compile time (web/src/scenes/*.json). A test checks none is missing.
pub const SAMPLES: &[(&str, &str)] = &[
    ("derivative-of-sin", include_str!("../../../web/src/scenes/derivative-of-sin.json")),
    ("engine-features", include_str!("../../../web/src/scenes/engine-features.json")),
    ("fourier", include_str!("../../../web/src/scenes/fourier.json")),
    ("ftc", include_str!("../../../web/src/scenes/ftc.json")),
    ("pythagoras", include_str!("../../../web/src/scenes/pythagoras.json")),
    ("taylor", include_str!("../../../web/src/scenes/taylor.json")),
];

pub struct Entry {
    pub uri: String,
    pub name: String,
    pub description: String,
    pub mime: &'static str,
}

pub fn list() -> Vec<Entry> {
    let mut v = vec![
        Entry { uri: "prayog://schema".into(), name: "schema".into(), description: "The scene IR: objects, timeline actions, expressions.".into(), mime: MD },
        Entry { uri: "prayog://catalog".into(), name: "catalog".into(), description: "Every tool by toolset with a one-line description (generated from the registry).".into(), mime: MD },
        Entry { uri: "prayog://style-guide".into(), name: "style-guide".into(), description: "Colours, pacing, text sizes and margins that pass lint_scene.".into(), mime: MD },
    ];
    v.push(Entry { uri: super::prompts_physics::STYLE_URI.into(), name: "physics-style-guide".into(), description: "Physics lessons: SI units, vector colours, pacing, the recipes and the physics lint.".into(), mime: MD });
    for (n, _) in SAMPLES {
        v.push(Entry { uri: format!("prayog://samples/{n}"), name: format!("sample-{n}"), description: format!("Sample scene `{n}` (valid scene JSON)."), mime: JSON });
    }
    v
}

/// Returns `(mime, text)`, or `None` for an unknown URI.
pub fn read(uri: &str) -> Option<(&'static str, String)> {
    match uri {
        "prayog://schema" => Some((MD, SCHEMA_TEXT.to_string())),
        "prayog://catalog" => Some((MD, catalog())),
        "prayog://style-guide" => Some((MD, style_guide())),
        super::prompts_physics::STYLE_URI => Some((MD, super::prompts_physics::style_guide())),
        _ => {
            let name = uri.strip_prefix("prayog://samples/")?;
            SAMPLES.iter().find(|(n, _)| *n == name).map(|(_, j)| (JSON, j.to_string()))
        }
    }
}

/// First sentence of a description, capped, on one line.
fn one_line(d: &str) -> String {
    let first = d.split(". ").next().unwrap_or(d).trim().trim_end_matches('.').replace('\n', " ");
    if first.chars().count() > 140 {
        format!("{}...", first.chars().take(137).collect::<String>())
    } else {
        first
    }
}

pub fn catalog() -> String {
    let mut out = String::from("# Prayog tool catalog\n\nGenerated from the tool registry. Only `core` is on at start; call `toolsets_enable([\"name\"])` for the rest.\n\nFormulas: write every formula as TeX with `text_math` (or `text_equation` with `tex: true` and `align_on: \"=\"` for a derivation), never as Unicode plain text. Mark parts with `\\id{name}{...}` and animate them with the `parts` argument of `anim_highlight` and `anim_recolor`. Captions, titles and text objects take inline math between dollars (`$\\frac{a}{b}$`; `\\$` is a literal dollar).\n");
    for (set, n) in prayog_tools::toolsets() {
        out.push_str(&format!("\n## {set} ({n} tools)\n\n"));
        for d in registry().iter().filter(|d| d.toolset == set) {
            out.push_str(&format!("- `{}`: {}\n", d.name, one_line(d.description)));
        }
    }
    out
}

pub fn style_guide() -> String {
    let pal: Vec<String> = default_palette().iter().map(|(k, v)| format!("`{k}` {v}")).collect();
    format!(
        "# Prayog style guide\n\n\
Numbers below come from the code (lint rules in prayog-tools `lint.rs`, lesson tools in `lesson.rs`), so a scene that follows them passes `lint_scene`.\n\n\
## Colours\n\
Use palette roles, not hex, so `palette_set` can retheme. Default palette: {pal}.\n\
Keep `primary` for main text, `accent` for the one thing to look at, `a` to `f` to tell objects apart, `good`/`bad`/`warn` only for meaning.\n\n\
## Text sizes\n\
Sizes are scene units on a 720-unit short side (they scale with the viewport). Minimum readable text is {MIN_TEXT}; set the scene `audience` (primary, middle, secondary default, higher, university) before adding objects and the defaults scale with it: caption 38 / 32 / 28 / 26 / 24, axis tick labels 32 / 28 / 24 / 22 / 22, value text 40 / 34 / 30 / 28 / 26, and `text_too_small_for_audience` flags text under 26 / 22 / 20 / 18 / 18. Titles of {LARGE_TITLE} or more count as title cards. Prefer 28 to 36 for captions and labels.\n\n\
## Pacing\n\
Captions are read at {CHARS_PER_SEC} characters per second (150 words per minute, since wpm = chars/s x 10). A caption needs at least {MIN_CAPTION_SECS} s on screen. `lesson_retime` stretches each captioned beat to its reading time plus 0.6 s. One idea per beat; about 6 s per beat is typical, so a 30 s lesson is about 5 beats plus a title card and recap.\n\n\
## Formulas\n\
Write every formula as TeX: `text_math` for one expression, `text_equation` with `tex: true` for a stack of lines (`align_on: \"=\"` lines up the equals signs in a derivation). Do not build formulas from Unicode characters (x², ∫, √) in plain text. Inside captions, titles and other text write math between dollars, e.g. `the sum is $\\frac{{n(n+1)}}{{2}}$`: it is typeset inline on the text baseline, and `export_vtt` writes it as readable text. `anim_write` on a formula reveals whole terms (`mode`: term, glyph, fade). Mark parts with `\\id{{name}}{{...}}` and highlight or recolor them with `parts`. Size is the em size: 40 to 64 reads well, and lint measures the real typeset box (off-canvas and overlap checks apply).\n\n\
## Layout\n\
Keep everything at least {MARGIN} units inside the canvas edges. `lesson_storyboard` places each recipe in a centred region of 94% x 69% of the canvas with the caption below. Do not let two texts overlap; avoid frames that are nearly empty for more than 1.5 s. Fill the frame: a plot whose picture covers under 30% of the safe frame for over 3 s with nothing else around (`small_content`) or that sits over 20% of the width off centre with the other side empty (`off_centre`) is flagged; `lesson_autofix` enlarges and recentres the axes (everything drawn on them follows) or moves a free group. Texts that label an object (`text_label`, or text placed on axes) stay attached: autofix moves the free text they collide with instead, or reports it. Axes write multiples of pi as tick labels (`tick_format` auto) when the range is a multiple of π/2; use `show_x_axis` / `show_y_axis` to hide one axis; graphs, areas and parametric curves are clipped to the axes box.\n",
        pal = pal.join(", "),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_listed_uris_read() {
        for e in list() {
            let (mime, text) = read(&e.uri).unwrap_or_else(|| panic!("{} unreadable", e.uri));
            assert_eq!(mime, e.mime);
            assert!(!text.trim().is_empty(), "{} empty", e.uri);
        }
        assert!(read("prayog://nope").is_none());
        assert!(read("prayog://samples/nope").is_none());
    }

    #[test]
    fn samples_cover_the_scenes_dir_and_validate() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/src/scenes");
        let mut on_disk: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
            .filter_map(|e| e.path().file_stem().map(|s| s.to_string_lossy().to_string()))
            .collect();
        on_disk.sort();
        let listed: Vec<String> = SAMPLES.iter().map(|(n, _)| n.to_string()).collect();
        assert_eq!(on_disk, listed, "SAMPLES must list every web/src/scenes/*.json");
        for (n, j) in SAMPLES {
            let s = prayog_core::Scene::from_json(j).unwrap_or_else(|e| panic!("{n}: {e}"));
            assert!(s.validate().is_empty(), "{n} invalid");
        }
    }

    #[test]
    fn catalog_lists_every_tool_and_style_cites_constants() {
        let c = catalog();
        for d in registry() {
            assert!(c.contains(&format!("`{}`", d.name)), "{} missing", d.name);
        }
        let g = style_guide();
        assert!(g.contains(&format!("{MIN_TEXT}")) && g.contains(&format!("{CHARS_PER_SEC}")));
    }
}
