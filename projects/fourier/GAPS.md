# Tool gaps and bugs hit while building the Fourier video

Ordered roughly by how much they cost. Each has the workaround used in `build.mjs`.

1. **`timeline_beat` rejects tier-2 steps** (`anim_highlight`, `anim_pulse`): "steps must be tier-1 tools". Emphasis is exactly what a beat wants.
   *Workaround:* the `beat()` helper strips tier-2 steps, runs the beat, then calls each tier-2 tool with `start = beat.data.start + at`. The beat length does not account for them.

2. **Captions never wrap, and `lesson_autofix` cannot fix a too-wide caption.** Five captions (80-112 chars at the default size 26) were flagged "extends N units past the left/right edge"; autofix reported "fixed 0, 6 remain" in a loop. The fix is mechanical (wrap to two lines or shrink the font), so autofix should do it, or `text_caption` / `timeline_beat` should wrap at the canvas width.
   *Workaround:* rewrote captions to about 75 chars or less, and split the recap into two beats.

3. **`graph_function` cannot use variables** ("no other variables"), so a curve driven by tweened weights is impossible with it.
   *Workaround:* `graph_parametric` with `x = s`, `y = Σ w_k·sin(k s)/k`. The same trick is needed for any family-of-curves animation; `graph_function` could accept tracker names.

4. **Parametric `s_range` is fixed numbers.** A "wave drawn over time" (epicycle trace) needs a growing range.
   *Workaround:* `s ∈ [0, 1]`, with `x = x0 + 0.5·s·m` and `m = min(tt, 13)` written as `(tt + 13 − abs(tt − 13))/2`, because the expression language has no `min`, `max`, `clamp` or `sign`. Adding `min/max/clamp` (and allowing expressions in `s_range`) would remove the hack.

5. **Lint flags a source graph that exists only to feed a trace.** `graph_trace` needs a `graph`, but that hidden graph (`Xf`) is reported "never shown". Hidden helper objects are legitimate.
   *Workaround:* fade `Xf` in at the very end, when it coincides with the finished trace, and restrict its `x_range` to the traced part. Suggest a `helper: true` flag, or not flagging graphs referenced by a trace.

6. **Inconsistent child-id conventions.** `text_equation` makes `<id>.p0..pn` (dotted), but `text_list` makes `<id>_i0..` (underscore). The docs only mention the dotted form, so `recap.0` failed with "no object".
   *Workaround:* read `created` from the tool result and use `recap_i0`.

7. **No way to fade to a partial opacity.** `anim_fade_out` goes to 0. Dimming the square wave to a "reference ghost" needed a second, dashed, semi-transparent copy (`sqref`) that is faded in while the original fades out.

8. **No piecewise or step functions in expressions.** A square wave cannot be a `graph_function` (`sign`, `floor` and `mod` are missing).
   *Workaround:* `shape_polyline` with hand-computed corners at multiples of π.

9. **Removable singularities have to be dodged by hand.** sin(u)/u at the match frequency gives 0/0, so the centre-of-mass formula uses `f − 2.9999` (and the evaluator gives no warning when a NaN appears). A `sinc` function, or NaN reporting in lint, would help.

10. **`scene_schema` is out of date.** It does not list `parametric`, `group`, transforms, `arrow` or `dash`, which the tools create. `help <tool>` was the reliable source.

11. **No integration in the CAS**, so Fourier coefficients cannot be checked symbolically.
    *Workaround:* checked the antiderivative with `math_check_steps` (`d/dx`), evaluated the closed-form b_k with `cas evaluate`, and compared the winding closed form against a JS midpoint integral.

12. **Timeline time references have no offset.** You can write `"after:<id>"` or `"with:<id>"`, but not `"after:b3+0.5"`. This is what forced the absolute-time arithmetic in gap 1.

13. **Minor.**
    - `export_video` prints an OpenH264 rate-control warning to stderr on every run (harmless).
    - `text_label` doesn't follow moving objects (documented), so live labels on epicycles were skipped.
