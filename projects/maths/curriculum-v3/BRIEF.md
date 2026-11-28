# Curriculum v3 rebuild brief (2026-11-27)

Goal: rebuild the same 32 topics as `projects/maths/curriculum-v2/` **from scratch** on today's tools and get the average honest visual score to **≥ 4/5** (v2: 3.31; primary topics all at 3).

## What changed since v2 (use it)
- `lesson_storyboard` steps accept tier-1 **and `anim_*`** tools (anim_highlight, anim_pulse …); optional per-beat `id`.
- `lesson_retime` no longer leaves dead time; new lints `empty_frame`, `lone_glyph`, `text_over_curve` (+ autofix for the first and last). Run `lesson_autofix` → `lesson_retime` → `lint_scene` until clean.
- `anim_write` on wide TeX writes per term (`mode: auto|term|glyph|fade`) — no lone "(" fragments.
- Inline `$math$` in captions now renders at caption size; `\color{role}` works with palette roles (incl. custom `palette_set`).
- Rebuilt recipes: angle sum, circle area, Pythagoras, limit, derivative slope (full-frame, moving intuition).
- New primitives: `grid_of_squares`, `rearrange`, `balance_scale`, `function_box`.

## Rules (same as v2)
- **Only MCP tool calls.** Write `projects/maths/curriculum-v3/<id>/build.mjs`, modelled on `projects/maths/curriculum-v2/<id>/build.mjs` (it connects with `../../taylor/mcp.mjs`, which spawns `target/release/prayog-mcp --all` — already built; **do not run cargo or edit any code outside `projects/maths/curriculum-v3/<id>/`**).
- Start from the `make_lesson` prompt for the topic/audience (see the v2 build.mjs header) and read `prayog://style-guide`.
- Intuition first: show the idea moving; formulas confirm it. Fill the frame; one idea per beat; captions short.
- Every equation step checked with `cas`. Lint clean after autofix/retime. Export: contact sheet to `projects/maths/curriculum-v3/<id>/contact-sheet.png`, scene to `scene.json`, `lint.json`, MP4 to `exports/curriculum-v3/<id>.mp4` (720p, 30 fps).
- A tool gap you hit: work around it inside build.mjs if possible, count it as a workaround, and log it as a gap. Never change engine/tool code.
- Look at your contact sheet (Read the PNG) and fix what looks weak before scoring.

## result.json (same schema as v2)
`id, topic, pass, lint_clean, cas_checked, exported, duration_s, workarounds, visual_score (coordinator), builder_visual_score, coordinator_note, vs_v2 ("better"|"same"|"worse" + one line), gaps[{severity, tool, summary}], notes`.

## Visual score rubric (honest; coordinators lower inflated scores)
- 5: a teacher would use it as-is; every frame purposeful, motion carries the idea.
- 4: clearly good; minor polish only (spacing, one weak beat).
- 3: correct and readable but static/plain or with visible flaws (near-empty frames, overlaps, tiny labels, half-frame layout).
- 2: confusing or ugly in places. 1: broken.
Coordinator compares each v3 contact sheet with `projects/maths/curriculum-v2/<id>/contact-sheet.png` before setting `visual_score`.
