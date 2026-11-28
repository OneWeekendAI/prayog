# Curriculum rerun scorecard (v2, 2026-11-26)

Same 32 topics as projects/maths/curriculum/SCORECARD.md, rebuilt **from scratch** by fresh Sonnet builders after four fix passes (pacing, layout, TeX in text, 9 new primitives, CAS + scene_save). Coordinators compared every new contact sheet with the first-run sheet and lowered 10 inflated scores; the main session spot-checked h06.

## Before → after

| level | topics | pass | avg visual v1 | avg visual v2 | at 4 (v2) |
|---|---|---|---|---|---|
| primary | 4 | 4 | 3.0 | 3.0 | 0 |
| middle | 7 | 7 | 3.0 | 3.14 | 1 (m02) |
| secondary | 10 | 10 | 3.2 | 3.4 | 4 (s02, s04, s06, s08) |
| higher | 7 | 7 | 3.0 | 3.43 | 3 (h05, h06, h07) |
| university | 4 | 4 | 3.0 | 3.5 | 2 (u01, u03) |
| **all** | **32** | **32** | **3.06** | **3.31** | **10** (v1: 2) |

Judged against the first run: 26 better, 6 same, 0 worse. Workarounds 64 (v1: 58). Gaps 122 (1 high, 40 medium, 81 low).

**Verdict:** correctness stays at 100% and quality moved, but the target (avg visual >= 4) is **not met**. The new primitives clearly lift the topics that use them (slope field h06, grid transform u01, contour u03, complex h07); topics built on fixed recipes or plain text barely moved (primary stays at 3.0).

## What still holds quality at 3 (ranked)

1. **Storyboard choreography (18 topics).** Steps reject tier-2 tools (anim_highlight, anim_pulse, ui_slider, graph_contour, creators) though make_lesson says they're allowed, so emphasis is impossible and objects are pre-created and faded in. Recipe beats force a repeated caption. Builders didn't find `append` mode (docs/prompt gap).
2. **Retime creates dead gaps (10 topics).** lesson_retime reintroduces 2-7 s dead_time; a second autofix is needed.
3. **Lint blind spots (9 topics).** Mid-lesson near-empty frames during fades, a lone glyph at t=0, text running into curves, missing title at t=0 all pass as clean; blank_start autofix only reports.
4. **Mid-write glyph fragments (6+ topics).** anim_write still shows lone "(", "y =", "1" on wide TeX.
5. **Inline $math$ in captions renders smaller, in serif (6 topics)**; `\color{role}` renders white; number_line_jump `label_size` ignored for TeX labels.
6. **Fixed-layout recipes (angle sum, circle area, Pythagoras, limit, derivative slope).** Half-frame content, overlapping captions, long static holds.
7. **Missing primitives still built by hand:** array/grid of squares (p02), shape rearrangement (m06), balance scale (m03), function box (h03), 3D/net (h04).
8. **Small tool issues:** ui_slider is three objects with no group handle; anim_recolor changes stroke only; tick labels spill off canvas and autofix can't fix it; cas `solve` returns decimals not multiples of π; derivatives unsimplified.

## Suggested next pass (to reach 4)

1. Storyboard: accept every anim_* and creator tool as a step; recipe beats without a forced caption; surface `append` in make_lesson.
2. Retime that never creates dead_time (or runs the dead-time fix itself).
3. Lint: near_empty_frame mid-lesson, lone-glyph frames, text-over-curve; blank_start autofix that actually fixes.
4. anim_write that never shows a lone fragment (fade-in per term by default for wide TeX).
5. Inline math at caption size in the sans face; `\color{role}`.
6. Rebuild the 5 fixed-layout recipes on the new layout rules (centred, full-frame, no overlapping captions).
7. Primitives: grid_of_squares, rearrange (move pieces), balance_scale, function_box.

## Per topic

| id | topic | v2 visual | v1 visual | workarounds | gaps | length (s) |
|---|---|---|---|---|---|---|
| p01 | Addition with carrying on a number line | 3 | 3 | 3 | 4 | 42.6 |
| p02 | Multiplication as area | 3 | 3 | 2 | 4 | 36.2 |
| p03 | Equivalent fractions | 3 | 3 | 2 | 4 | 51.5 |
| p04 | Area and perimeter | 3 | 3 | 1 | 3 | 32.8 |
| m01 | Negative numbers | 3 | 3 | 3 | 5 | 33.9 |
| m02 | Ratio and percentages | 4 | 3 | 2 | 4 | 36.8 |
| m03 | Solving linear equations | 3 | 3 | 2 | 4 | 35.9 |
| m04 | Angle sum of a triangle | 3 | 3 | 2 | 4 | 47.5 |
| m05 | Area of a circle | 3 | 3 | 2 | 4 | 48.2 |
| m06 | Pythagoras' theorem | 3 | 3 | 3 | 4 | 56.5 |
| m07 | Slope and y = mx + b | 3 | 3 | 2 | 4 | 39.0 |
| s01 | Quadratics | 3 | 3 | 1 | 2 | 36.3 |
| s02 | Function transformations | 4 | 4 | 2 | 4 | 38.6 |
| s03 | Exponentials and logarithms | 3 | 3 | 2 | 4 | 37.4 |
| s04 | Unit circle and sine/cosine | 4 | 3 | 2 | 5 | 37.5 |
| s05 | Trig identities | 3 | 3 | 1 | 3 | 48.3 |
| s06 | Arithmetic and geometric series | 4 | 4 | 2 | 4 | 50.3 |
| s07 | Conditional probability and Bayes | 3 | 3 | 2 | 3 | 43.4 |
| s08 | Mean, variance, normal curve | 4 | 3 | 2 | 3 | 44.8 |
| s09 | Vectors | 3 | 3 | 2 | 3 | 49.6 |
| s10 | Binomial theorem, Pascal's triangle | 3 | 3 | 1 | 3 | 44.0 |
| h01 | Limits | 3 | 3 | 1 | 3 | 44.7 |
| h02 | Derivative as tangent slope | 3 | 3 | 2 | 4 | 44.0 |
| h03 | Chain and product rule | 3 | 3 | 3 | 5 | 32.2 |
| h04 | Optimisation | 3 | 3 | 3 | 5 | 31.5 |
| h05 | Substitution, area between curves | 4 | 3 | 1 | 3 | 36.7 |
| h06 | Differential equations, slope fields | 4 | 3 | 1 | 4 | 54.3 |
| h07 | Complex numbers, Euler's formula | 4 | 3 | 4 | 5 | 50.7 |
| u01 | Matrices and the determinant | 4 | 3 | 3 | 5 | 51.9 |
| u02 | Eigenvectors | 3 | 3 | 1 | 3 | 50.6 |
| u03 | Partial derivatives, gradient | 4 | 3 | 1 | 3 | 46.2 |
| u04 | Proof by induction | 3 | 3 | 3 | 4 | 47.8 |

MP4s (gitignored) are in exports/curriculum-v2/ in the main checkout.
