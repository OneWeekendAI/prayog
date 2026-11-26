# Gaps found building "Curl and divergence"

1. **[medium] No vector-field tool.** The field is 66 `shape_arrow` calls with hand-written expression endpoints, plus a `group_create`. A `graph_vector_field(P, Q, grid, normalise)` that returns one object would replace about 70 calls and the length-capping maths. (`graph_slope_field` gives direction only, with no arrowheads or magnitude.)
2. **[medium] No particle / flow tool.** The dye is about 290 `shape_point`s whose positions are closed-form flow lines with `mod` wrap-around, worked out by hand for each field. This only works because every field is linear. A `flow_particles(P, Q, n, region)` that integrates numerically would cover any field.
3. **[medium] Points can't fade by expression.** Wrapped particles pop at the frame edge (or at the emission radius). An opacity expression, or a lifetime fade, would hide the jump.
4. **[medium] lesson_retime scales beats by caption length only.** Beats whose content is mostly motion get shrunk, so captions had to be padded or rewritten to hold the visuals on screen for long enough.
5. **[low] No paddle-wheel / rotating-glyph primitive.** It's built from 8 objects driven by an angle variable. `anim_rotate` takes a fixed angle, not a variable, so the spin rate couldn't be tied to the flow clock that way.
6. **[low] anim_pulse pushes right-aligned text past the canvas edge.** Autofix then wraps the text, so the pulse on the verdict tag was dropped.
7. **[low] Shapes aren't clipped to the axes** (only graphs are). Dots are kept inside the frame by choosing exit radii per ray by hand.
8. **[low] The cas `derivative` result keeps `0*x` terms**, and `evaluate` then needs `vars` even for a constant answer.
