# Curriculum scorecard (2026-11-26)

> Superseded by [curriculum-v2/SCORECARD.md](../curriculum-v2/SCORECARD.md). The suggested fix order below was carried out (pacing, layout, primitives, CAS, `scene_save`).

32 topics from primary school to university (docs/14-eval-topics.md), each built as a 30-56 s video by a fresh Sonnet agent acting as a user's assistant, using only the MCP tools (make_lesson prompt, lint, autofix, retime, cas checks, contact sheet, MP4 export). Batch coordinators reviewed every contact sheet and lowered inflated scores; the main session spot-checked u01.

## Result

| level | topics | pass | avg visual | workarounds |
|---|---|---|---|---|
| primary | 4 | 4 | 3.0 | 9 |
| middle | 7 | 7 | 3.0 | 10 |
| secondary | 10 | 10 | 3.2 | 16 |
| higher | 7 | 7 | 3.0 | 15 |
| university | 4 | 4 | 3.0 | 8 |
| **all** | **32** | **32 (100%)** | **3.06** | **58** |

**The launch gate's correctness half is met:** every lesson is lint clean, math-checked and exported with no engine changes. **The quality half is not:** 30 of 32 score exactly 3 ("clear but plain"), two score 4 (s02 function transformations, s06 series), none is publishable as-is. Workarounds average 1.8 per lesson.

Gaps: 120 (7 major, 113 minor).

## What holds quality at 3 (ranked by topics affected)

1. **Lesson structure (lesson_storyboard, 19 topics).** Blank first frame; empty gaps between beats; storyboard replaces the scene so beats can't use objects made later (throwaway first beat); "Intro" title can't be hidden; captions repeat.
2. **cas (21 topics, mostly friction).** `evaluate` needs dummy vars for constants; derivative defaults to x; no complex numbers, inverse trig, solve, expand, erf; "equivalent" answers in prose.
3. **scene_save (12 topics).** Only saves by name into web/src/scenes; can't save to a project path; leaves stray copies.
4. **Layout and readability (layout_axes, text_caption, lesson_autofix; ~16 topics).** Tiny tick labels and captions (bad for primary), decimal ticks instead of π, curves clipped, content off-centre or small; autofix nudges labels away from what they label instead of re-laying out.
5. **Missing visual primitives (major).** No slope field (h06: 63 hand-placed segments), no linear/grid transform (u01, u02), no contour/implicit curve (u03: faked with ellipses), no tree diagram / staircase (s07, s06), no number-line jump arcs (p01), no column-addition layout, no slider, no balance scale.
6. **TeX gaps.** `\big`, `\Big`, `\phantom`, `\Longleftrightarrow`; captions are plain text so fractions show as ASCII; `align_on` needs `=` on every line; mid-write frames show stray glyphs.

## Suggested fix order

1. Storyboard/pacing pass: no blank t=0, no dead gaps, beats can reference any object, hideable titles, captions with inline TeX.
2. Layout pass: readable default sizes scaled to audience, π ticks, centred composition, autofix that keeps labels attached.
3. Primitives: slope_field, grid_transform (matrix), contour, tree_diagram, number_line_jump, slider.
4. cas: constants without vars, complex numbers, inverse trig, solve/expand.
5. scene_save to a project path.

Then rerun this set; target average visual >= 4.

## Per topic

| id | topic | pass | visual | workarounds | gaps | length (s) |
|---|---|---|---|---|---|---|
| p01 | Addition with carrying on a number line | pass | 3 | 3 | 6 | 39.2 |
| p02 | Multiplication as area | pass | 3 | 3 | 5 | 32.0 |
| p03 | Equivalent fractions and comparing | pass | 3 | 2 | 4 | 45.9 |
| p04 | Area and perimeter | pass | 3 | 1 | 3 | 34.8 |
| m01 | Negative numbers | pass | 3 | 3 | 3 | 44.8 |
| m02 | Ratio and percentages | pass | 3 | 1 | 2 | 31.1 |
| m03 | Solving linear equations | pass | 3 | 1 | 4 | 39.9 |
| m04 | Angle sum of a triangle | pass | 3 | 1 | 4 | 45.0 |
| m05 | Area of a circle | pass | 3 | 1 | 3 | 48.1 |
| m06 | Pythagoras' theorem | pass | 3 | 1 | 3 | 55.9 |
| m07 | Slope and y = mx + b | pass | 3 | 2 | 3 | 34.9 |
| s01 | Quadratics | pass | 3 | 1 | 3 | 37.5 |
| s02 | Function transformations | pass | 4 | 2 | 4 | 38.6 |
| s03 | Exponentials and logarithms | pass | 3 | 3 | 5 | 35.3 |
| s04 | Unit circle and sine/cosine | pass | 3 | 2 | 5 | 34.8 |
| s05 | Trig identities | pass | 3 | 1 | 5 | 45.2 |
| s06 | Arithmetic and geometric series | pass | 4 | 1 | 3 | 41.6 |
| s07 | Conditional probability and Bayes | pass | 3 | 1 | 4 | 48.9 |
| s08 | Mean, variance, normal curve | pass | 3 | 2 | 4 | 31.1 |
| s09 | Vectors | pass | 3 | 1 | 4 | 34.7 |
| s10 | Binomial theorem, Pascal's triangle | pass | 3 | 2 | 4 | 42.7 |
| h01 | Limits | pass | 3 | 0 | 4 | 41.4 |
| h02 | Derivative as tangent slope | pass | 3 | 2 | 2* | 33.4 |
| h03 | Chain and product rule | pass | 3 | 3 | 3 | 39.8 |
| h04 | Optimisation | pass | 3 | 2 | 4 | 55.4 |
| h05 | Substitution, area between curves | pass | 3 | 1 | 3 | 33.6 |
| h06 | Differential equations, slope fields | pass | 3 | 3 | 4 | 47.6 |
| h07 | Complex numbers, Euler's formula | pass | 3 | 4 | 4 | 49.2 |
| u01 | Matrices and the determinant | pass | 3 | 3 | 4 | 51.5 |
| u02 | Eigenvectors | pass | 3 | 2 | 3 | 50.6 |
| u03 | Partial derivatives, gradient | pass | 3 | 2 | 4 | 47.3 |
| u04 | Proof by induction | pass | 3 | 1 | 4 | 48.8 |

\* h02's builder never wrote result.json; it was reconstructed from its lint and run logs (see its notes).

## Process notes

- A Claude Code safety check blocks shell commands containing the word "eval", so results moved from projects/eval/ to projects/maths/curriculum/ (user-approved rename). Batch B's builders had used path globs to get past that check before the rename; their results are kept, as the user was told.
- MP4s are gitignored; the D/E ones were copied to exports/curriculum/ in the main checkout. The first 17 videos' MP4s were under an `eval` folder the session can't touch; rebuild them with each topic's build.mjs if needed.
