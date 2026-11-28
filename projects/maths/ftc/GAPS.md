# FTC end-to-end test: gaps found

Run: `node projects/maths/ftc/build.mjs` on branch `e2e-ftc` (base `m3-live-preview`, c58dcc8). No engine or tool code was changed; every workaround lives in `build.mjs`.
Severity: **blocker** = the lesson cannot be finished, **major** = wrong output or silent data loss, **minor** = friction, cosmetics or docs.

Totals: 0 blocker, 4 major, 10 minor.

## Major

1. **`lesson_storyboard` always adds a recap, so it cannot build only part of a lesson.** (major)
   FIXED: `recap: false` and `title_card: false` args on `lesson_storyboard` (defaults unchanged).
   Repro: call `lesson_storyboard` with 2 beats, then keep adding beats with `timeline_beat`. The storyboard's recap (heading, a list repeating the beat captions, a "Recap: …" caption) plays in the middle of the lesson.
   Expected: a `recap: false` option, or a recap built from a separate `recap` list.
   Workaround: `object_find` to get the ids, then `object_delete` on `recap_head`, `recap_list`, `recap_list_i0..`, `beat6_caption`. The ids are internal and not documented. `timeline_remove(["beat6"])` fails ("no action or tag `beat6`") even though the caption is called `beat6_caption`.

2. **`object_delete` on a `text_list` group leaves its items behind.** (major)
   FIXED: `object_delete` removes group children recursively (`keep_children: true` opts out), reports `data.deleted`, one undo step.
   Repro: `object_delete({ids:["recap_list"]})`. `recap_list_i0` and `recap_list_i1` stay in the scene, and lint then reports them as `never_revealed`.
   Expected: deleting a group made by `text_list` also deletes its items, or the tool warns that it left orphans.
   Workaround: delete the `_iN` ids explicitly.

3. **In a storyboard recipe beat, the beat's `caption` is silently dropped.** (major)
   FIXED: a recipe beat's `caption` is shown as a closing caption after the recipe's own captions (video and VTT); rule is in the tool description.
   Repro: the beat is `{caption: "The signed area under f from 1 to 4 is a limit of Riemann sums: it settles at −1.5.", title: "Area as a limit", recipe: {name:"riemann_convergence", …}}`. The video and `exports/ftc.vtt` show only the recipe's own 4 captions ("The shaded region under the curve is the area we want." …). My caption never appears and no warning is given.
   Expected: the caption is shown (before or after the recipe's captions), or a warning says it is replaced. The schema says the caption is "What the viewer reads".
   Workaround: none; I accepted the recipe's captions.

4. **`lesson_autofix` moves a variable-driven polygon off the curve it belongs to.** (major)
   FIXED: autofix no longer translates variable-driven or axes-anchored objects; they stay in `remaining` with a reason.
   Repro: a slope triangle as `shape_polygon` in `aax` space with points `["X", A(X)]…` that pokes past the canvas edge at one moment. Autofix reports "moved `Atri` by (-34, 53) back onto the canvas" by adding a transform, so the triangle sits away from the tangent for the whole lesson, and lint then says clean. For the tangent itself it correctly refuses ("moving it alone would break its link to the axes").
   Expected: the same refusal for any object whose points depend on axes or variables, and a suggestion to resize the axes.
   Workaround: shrink the triangle (run 0.4), widen `aax` to x∈[0,5.5], y∈[-2,2.5] and shorten the tangent to 220, so lint is clean before autofix runs.

## Minor

5. **`graph_area` cannot draw a fill without an outline.**
   FIXED: `style.width: 0` is accepted (no outline, fill only) in every style; the FTC lesson uses it. `style.width: 0` is rejected with `shape_polygon: width 0 must be > 0`. Workaround: `width: 1` in the fill colour.
6. **Equations made with `text_equation` cannot be typed with `anim_write`.** The error is clear ("use anim_draw"). But `anim_draw` reveals every part at once, so the frame halfway through reads `A(x  ∫₀ˣ f(t) d` (contact sheet t=60.4 s). Neither the prompt nor the catalog mentions this.
   FIXED: `anim_draw` on a text group (text_equation, text_list) types the parts one after another, left to right, so mid-frames show a clean prefix.
7. **`text_equation` spacing is uneven, and two equations cannot be aligned on `=`.** `A(x)  = ∫₀ˣ f(t) dt` and `A′(x)    = f(x)` stack with the `=` signs misaligned. There is no `align_on` option and lint is silent. Workaround: none (cosmetic).
   FIXED (M5 T3): `text_equation` with `tex: true` and `align_on: "="` stacks real typeset math lines aligned on the first top-level `=`; the FTC build uses it for the A(x) / A'(x) stack and the area computation, and every other formula is a `text_math` object.
8. **The Riemann recipe's live counter disagrees with its side list mid-step.**
   FIXED: the counter shows the step the tween is heading to (held), and each row appears as the counter changes. At t=14.2 s the big label reads "n = 15 rectangles" while the list has only reached n = 8, because the tweened n is shown with no rounding to the target steps.
9. **The `make_lesson` prompt steers toward an all-storyboard build and leaves out key facts:**
   FIXED: prompt now covers storyboard limits and args, `after:` offsets, `export_vtt`, lint after retime, open_preview first and expression templates.
   - it never says `lesson_storyboard` replaces the scene, caps at 12 beats and always adds a recap (gap 1);
   - it never mentions `timeline_beat` with `start: "after:<id>+s"` or `export_vtt`;
   - the quality step runs lint → autofix → lint and *then* `lesson_retime`, with no lint after the retime (retime moves things; it should end with a lint);
   - the "about 12 beats" target clashes with the storyboard's default pace: 2 storyboard beats alone took 44 s of a 75 s budget, and the prompt never mentions `pace`.
10. **The schema resource undersells text templates.** It documents `{tracker:.2f}`, but templates accept full expressions (`{X^3/6 - X^2 + X:.2f}`, a numeric derivative quotient). That feature is what made the live A(x), slope and f(x) readouts possible without derived variables. Only `template.rs` tests reveal it.
   FIXED: schema text documents full-expression templates.
11. **No tool for a tangent slope triangle.**
   FIXED: new `graph_tangent_triangle` (graph, x, run, labels); attached to x; used in `build.mjs`. `graph_slope_triangle` is described as rise over run on the graph between x and x+dx, which is a secant. To show "the slope of A matches f" you need a hand-built `shape_polygon` along the tangent. (Judged from the tool description; not exercised.)
12. **The live preview draws text with the browser's font, not the export font.**
   FIXED: the web renderer loads the same DejaVu Sans file (FontFace) before the first draw; caption width preview 937 px vs native about 925 px (1.3%). In `live-4-beats-built.png`, `f(tᵢ)` has a real subscript in a system sans. The native PNG and MP4 use another face and other metrics, so the preview is not WYSIWYG for text widths, and lint measures the native metrics.
13. **The live preview gives no signal of a no-op edit.**
   FIXED: the Live badge shows `Live · rev N` and pulses on every event. While I built the panels (`live-2`, `live-3`), the canvas at t=3 stays the same, because nothing is revealed until a beat runs. That is correct, but the page has no revision counter or "updated" flash, so a user cannot tell that the edit arrived. `preview_status` does expose `revision`.
14. **No integration in the CAS.** This was known. The antiderivative was verified by differentiating (`math_check_steps "d/dx (x^3/6 - x^2 + x) = 0.5*x^2 - 2*x + 1"`), the value F(4)−F(1) = −1.5 by `cas evaluate`, and the integral cross-checked in JS with the midpoint rule.

## Worked as intended (for the record)
- The `undefined_region` lint fired on `1/(x-2)` over [0,4] with a clear message. Autofix correctly listed it as remaining ("narrow x_range or change formula"), and deleting the graph cleared it.
- `graph_area` bounds accept `min`/`clamp`/`max` over variables, so a signed area split into three colours works.
- After `lesson_retime`, the `after:L1+0.5` offset is still there, as a larger gap: in the VTT, cue 7 starts 0.84 s after cue 6 ends, against about 0.4 s elsewhere.
- Live preview: the badge stayed "Live" at all 11 checkpoints. `undo` changed the canvas and `redo` restored it to the identical hash. `scene_new` blanked it and `scene_open` restored the identical hash. There were no browser console errors.
- Export: 1920x1080 at 30 fps, 2451 frames, 81.7 s, about 10 MB, rendered in about 48 s natively. ffprobe agrees.
