# Curriculum v3 scorecard (2026-11-27)

Same 32 topics as v2, rebuilt **from scratch** by fresh Sonnet builders on the tools after the review fixes (storyboard anim steps, retime dead-time fix, empty_frame/lone_glyph/text_over_curve lints + autofix, per-term anim_write, caption math + `\color{role}`, 5 rebuilt recipes, 4 new primitives). Four coordinators set honest scores against the v2 contact sheets; a second pass audited every build for drawings that contradict the maths. Brief: [BRIEF.md](BRIEF.md).

## Q2 pass 2 (2026-11-28)

Rebuilt the 8 topics below 4 (p01, m01, s06, m05, s03, s07, h02, h03) with fuller layouts, no empty or partial frames. Scores re-judged on new contact sheets: p01 3 to 3.5, m01 3 to 3.5, s06 3 to 3.5, m05 3.5 (unchanged), s03 3.5 to 4, s07 3.5 to 3.6, h02 3.5 to 3.8, h03 3.5 (unchanged). **Avg visual 3.83 to 3.90; 25 of 32 at 4. Target 4 still NOT met.** Remaining blockers are tool-side: recipes (circle area) cannot be resized, function_box parts invisible, storyboard rejects rearrange/function_box, bare first frames. Table below shows v3 scores after this pass; the v2-to-v3 table is the pre-pass snapshot.

## v2 → v3

| level | topics | pass | avg visual v2 | avg visual v3 | at 4 (v3) |
|---|---|---|---|---|---|
| primary | 4 | 4 | 3.00 | 3.75 | 3 |
| middle | 7 | 7 | 3.14 | 3.79 | 5 |
| secondary | 10 | 10 | 3.40 | 3.80 | 7 |
| higher | 7 | 7 | 3.43 | 3.86 | 5 |
| university | 4 | 4 | 3.50 | 4.00 | 4 |
| **all** | **32** | **32** | **3.31** | **3.83** | **24** (v2: 10) |

Against v2: 20 better, 11 same, 1 worse (s06: 4 → 3, half-frame layout and slivers). Workarounds 78 (v2: 64), gaps 105 (v2: 122).

**Verdict:** correctness 100%, quality up again (3.31 → 3.83, 24 of 32 at 4), but the ≥ 4 average target is **not met**. Below 4: p01, m01, s06 (3); m05, s03, s07, h02, h03 (3.5).

## Correctness audit

Coordinators passed u02 at 4 while its eigenvector arrows were drawn 22.5° off the eigen-line (wrong loop index). An audit of all 32 build scripts then found 9 more drawing-vs-maths errors that CAS, lint and coordinators missed (u02 pulse targets, s07 missing 1000th dot, h01 dot off-plot, s04 hidden cosine leg and unwrap scale, h07/u01/m06/s07 colour meaning, s08 square scale). All fixed and rebuilt; s04 and s08 captions now state the drawing is scaled. Lesson: CAS checks text, not pictures — see TRACKER Q3f.

## What still holds quality below 4 (from 105 logged gaps)

1. **Storyboard (22 gaps):** `rearrange`, `function_box`, `balance_scale` and tier-2 creators are rejected as steps; the storyboard resets the scene and drops vars; objects are auto-faded at each beat end; pre-built objects are invisible at t=0 (near-empty opening frames).
2. **New primitives too rigid:** `balance_scale` and `function_box` have no size control, are visible from t=0, labels are small, ≤12 pan items, no machine chaining.
3. **Autofix:** off-canvas fixes jump or wrap text instead of shrinking; captions over curves not fixed; late objects shoved aside.
4. **Recipes / diagram_tree ignore at/size** in places, forcing half-frame layouts.
5. **Animation:** consecutive `anim_tween_var` steps in one beat run in parallel; no one-axis scale; highlight boxes don't follow moved objects.

Next pass: TRACKER items Q3a–Q3f.

## Per topic

| id | topic | v3 | v2 | workarounds | gaps | length (s) |
|---|---|---|---|---|---|---|
| h01 | Limits: approach from both sides, sin x / x | 4 | 3 | 3 | 2 | 26.1 |
| h02 | Derivative as slope of the tangent | 3.8 | 3 | 1 | 3 | 19.3 |
| h03 | Chain rule and product rule | 3.5 | 3 | 3 | 2 | 51.5 |
| h04 | Optimisation with derivatives | 4 | 3 | 2 | 3 | 39.5 |
| h05 | Integration by substitution and area between curves | 4 | 4 | 1 | 2 | 39.9 |
| h06 | Differential equations: exponential growth and slope fields | 4 | 4 | 2 | 4 | 61.8 |
| h07 | Complex numbers and Euler's formula | 4 | 4 | 3 | 4 | 48.8 |
| m01 | Negative numbers: adding and subtracting | 3.5 | 3 | 3 | 4 | 53.6 |
| m02 | Ratio and percentages: bar model, 30% of 80 | 4 | 4 | 3 | 3 | 43.2 |
| m03 | Solving linear equations: balance steps for 3x + 5 = 20 | 4 | 3 | 4 | 4 | 37.4 |
| m04 | Angle sum of a triangle (tear corners onto a line, 180 degrees) | 4 | 3 | 4 | 4 | 35.4 |
| m05 | Area of a circle (sectors rearranged into a near-rectangle, pi r^2) | 3.5 | 3 | 2 | 3 | 44.2 |
| m06 | Pythagoras' theorem (squares on sides, four-triangle rearrangement proof) | 4 | 3 | 3 | 3 | 61.7 |
| m07 | Slope and y = mx + b | 4 | 3 | 2 | 4 | 49.1 |
| p01 | Addition with carrying on a number line | 3.5 | 3 | 3 | 4 | 58.8 |
| p02 | Multiplication as area (arrays) | 4 | 3 | 2 | 4 | 36.7 |
| p03 | Equivalent fractions and comparing | 4 | 3 | 5 | 6 | 79.8 |
| p04 | Area and perimeter of rectangles and triangles | 4 | 3 | 1 | 3 | 42.1 |
| s01 | Quadratics: completing the square and roots | 4 | 3 | 2 | 3 | 50.3 |
| s02 | Function transformations | 4 | 4 | 2 | 4 | 36.8 |
| s03 | Exponentials and logarithms | 4 | 3 | 3 | 3 | 53.4 |
| s04 | Unit circle and sine/cosine graphs | 4 | 4 | 2 | 4 | 34.7 |
| s05 | Trig identities: sin^2+cos^2=1 and the addition formula | 4 | 3 | 3 | 3 | 76.2 |
| s06 | Arithmetic and geometric series | 3.5 | 4 | 1 | 3 | 47.3 |
| s07 | Conditional probability and Bayes | 3.6 | 3 | 4 | 3 | 57.9 |
| s08 | Mean, variance and the normal curve | 4 | 4 | 2 | 2 | 55.5 |
| s09 | Vectors: addition and scalar multiples | 4 | 3 | 2 | 3 | 44.8 |
| s10 | Binomial theorem and Pascal's triangle | 4 | 3 | 2 | 3 | 49.8 |
| u01 | Matrices as linear transformations and the determinant | 4 | 4 | 2 | 3 | 50.1 |
| u02 | Eigenvectors and eigenvalues | 4 | 3 | 2 | 3 | 43.4 |
| u03 | Partial derivatives and the gradient | 4 | 4 | 2 | 3 | 41.9 |
| u04 | Proof by induction: dominoes and the sum of the first n odd numbers = n^2 | 4 | 3 | 2 | 3 | 46.9 |
