# Tool gaps and bugs hit while building the Fourier video

Status after the gap-fix pass (see `docs/12b-tool-tracker.md`, "Gap-fix pass"). `build.mjs` now uses the new capabilities; the old workarounds are gone except where noted.

1. **`timeline_beat` rejected tier-2 steps** (`anim_highlight`, `anim_pulse`). **FIXED.** Beat, sequence, parallel and stagger accept every tier-1 tool and every `anim_*` tool (pulse, highlight, morph, trace_path, count). The beat length accounts for them. `build.mjs` passes highlight/pulse as ordinary steps.

2. **Captions never wrapped; autofix could not fix a too-wide caption.** **FIXED** earlier (P6 follow-up): text objects have `max_width`, captions and titles wrap at 90% of the canvas, autofix sets or shrinks `max_width`.

3. **`graph_function` could not use variables.** **FIXED.** A graph formula may use variables besides `x` and is re-evaluated every frame (also `graph_derivative`, point/tangent/trace on it; secant, area and slope triangle keep numeric x live; roots/extrema/intersections/table use the variables' starting values). `psum` in `build.mjs` is a plain `graph_function` over tweened weights.

4. **Parametric `s_range` was fixed numbers.** **FIXED.** `s_range` (and graph/derivative `x_range`) ends are numbers or expressions over variables; `min`, `max`, `clamp`, `sign`, `step`, `floor`, `ceil`, `mod`, `sinc` exist. The epicycle wave is `s in [0, min(tt, 13)]`.

5. **Lint flagged a source graph that only feeds a trace.** **FIXED.** `helper: true` on any object (set automatically on a trace's hidden source graph, optional `helper` arg on `graph_function`/`graph_derivative`, settable with `object_set`), and lint also skips a graph another object is built on.

6. **Inconsistent child-id conventions** (`<id>.p0` vs `<id>_i0`). **FIXED as documentation**: both tool descriptions now state their convention and `created` lists the ids. The ids themselves are unchanged (renaming would break saved scenes).

7. **No way to fade to a partial opacity.** **FIXED.** New tier-1 tool `anim_opacity` (to 0..1, keeps the value; drives a hidden `op_<id>` variable multiplied into the opacity). The dashed `sqref` copy is gone; the square wave is dimmed.

8. **No piecewise or step functions.** **FIXED.** `sign`, `step`, `floor`, `ceil`, `mod`, `min`, `max`, `clamp`. The square wave is `sign(sin(x))`.

9. **Removable singularities dodged by hand.** **FIXED for the formula** with `sinc(x)` (1 at 0, with CAS derivative); the winding formulas use it with an exact `4*pi`, so the `2.9999` shift is gone. **FIXED (lint):** `lint_scene` warns `undefined_region` where a graph, derivative graph or parametric is NaN/infinite or has a pole inside its drawn range.

10. **`scene_schema` out of date.** **FIXED.** Lists parametric, polyline, group, transform, opacity, dash, arrow, helper, max_width, role, recolor and the full function list.

11. **No integration in the CAS.** **DEFERRED:** a symbolic integrator is a large feature (pattern rules or Risch-style), not a gap-sized fix. Workaround stays: check the antiderivative with `math_check_steps` and compare a numeric integral.

12. **Time references had no offset.** **FIXED.** `after:b3+0.5`, `with:draw_sin-0.2`, `end+1` work everywhere a time is accepted.

13. **Minor.**
    - OpenH264 rate-control warning on stderr: **OPEN** (harmless, comes from the bundled encoder).
    - `text_label` does not follow moving objects: **DEFERRED** (needs live label anchoring in the engine; labels are positioned once).

Found while fixing: lint now reports `tick_overlap` (text over axis tick labels; autofix moves the text, never the axes), `near_empty_frame` counts captions as chrome and a large title (size >= 48 on a 720 canvas) as content, and the `compose p6` flakiness was a fixed 30 s client timeout against a 1080p export that takes 16 to 33 s.
