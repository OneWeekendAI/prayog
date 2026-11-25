# Taylor lesson: gaps found

No engine or tool code changed; workarounds are in `build.mjs`. 0 blocker, 2 major, 4 minor.

1. **`cas derivative` blows up on `x^k/c`** (major). It applies the quotient rule and never folds constants, so the 5th derivative of `x^7/5040` has 100-digit constants and the 8th is `NaN`. `simplify` does not help. Workaround: differentiate a copy with decimal coefficients (`0.000198…*x^7`).
2. **`graph_area` between two curves is not clipped to the axes** (major). `graph_function` is clipped, but the area polygon follows P_n off-canvas (lint: 1000+ units past the edge; autofix rightly refuses). Workaround: a `helper` graph `clamp(P, -2, 2)` as the lower curve.
3. **No tick-label format for axes** (minor). Step π/2 prints `-6.2832, -4.7124 …`; no π labels or label override. Workaround: axes in units of π (`sin(pi*x)`) plus an `x/π` label.
4. **Lint misses text-on-text overlap** (minor). A `text_math` and a `text_value` side by side overlapped ("< 0.1" ran into "for"); lint was clean. Found on the contact sheet, fixed by hand.
5. **`lesson_storyboard` beats take no `id`** (minor), unlike `timeline_beat`; and a steps beat without `title` shows its caption a second time as the heading. Workaround: give a `title`.
6. **`cas evaluate` returns `-0`** (minor), which fails a strict deep-equal against 0.
