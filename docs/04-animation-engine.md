# 04 - Animation Engine ("Motion")

Motion turns a Scene IR into an answer to one question: **what does frame t look like?** It sits between the compiler and the renderer. See [02-architecture](02-architecture.md) for the overall layout and [03-scene-dsl-and-ir](03-scene-dsl-and-ir.md) for the IR itself.

## 1. Pure-time model

```
frame(t) = f(IR, t)
```

- No hidden state. Nothing depends on the previous frame.
- Input: the IR and a time `t` in seconds. Output: a flat **draw list** (paths, glyphs, fills, opacities, transforms).
- Consequences: instant scrubbing, random access, parallel export (workers take frame ranges), and exact reproducibility.

Anything that looks stateful (a tracker value, a trace left behind by a moving point) is computed from `t` by evaluating the timeline, never by remembering earlier frames. A "trace" is the curve sampled over `[t0, t]`.

## 2. Timeline, tracks, keyframes

| Concept | Meaning |
|---|---|
| Timeline | Ordered list of beats; each beat has a start time and duration |
| Track | One animated property of one object (opacity, position, stroke-progress, a tracker value) |
| Keyframe | `(time, value, easing)` on a track |
| Clip | An animation verb (`create`, `fade`, `tween`) that compiles to keyframes on one or more tracks |

The compiler lowers every animation verb to keyframes. At runtime, evaluating a track at `t` is a binary search for the surrounding keyframes plus an easing call. Cost is O(log k) per track.

Before the first keyframe a track holds its first value; after the last it holds its last value. Objects not yet created have `visible = false`.

## 3. Easing

Easing maps normalised progress `u` in [0,1] to [0,1]. Built in: `linear`, `ease-in`, `ease-out`, `ease-in-out`, `smooth` (smoothstep), `cubic-bezier(a,b,c,d)`, and `spring` (closed-form damped spring, so it stays pure). All are plain functions of `u`.

## 4. Groups

| Group | Behaviour |
|---|---|
| `parallel` | All children start together; duration = longest child |
| `sequence` | Children run one after another; duration = sum |
| `stagger(dt)` | Children start `dt` apart; duration = last start + its length |

Groups nest. They are resolved at compile time into absolute start times, so runtime has no group logic.

## 5. Path morphing

Used by `Transform/Morph` when two shapes have no semantic link.

1. Convert both shapes to cubic Bezier outlines (via `kurbo`).
2. **Match contours**: pair contours by area and centroid; extra contours fade in or out.
3. **Resample**: split segments (de Casteljau) until both contours have the same segment count.
4. **Align start**: rotate the starting index to minimise total squared distance between matched points; reverse direction if that is cheaper.
5. **Interpolate** control points linearly with the eased `u`.

The resampled pair is cached (see section 8), so each frame is just a lerp of an array.

## 6. AST-diff equation transform

Equations are expression trees, not pictures. `TransformEquation` diffs two trees and animates only what changed.

### Algorithm

1. **Parse** both sides into ASTs and normalise lightly (flatten `a+(b+c)`, keep order otherwise, so the layout still reads naturally).
2. **Hash** each subtree (structural hash of operator + children).
3. **Match exact subtrees**: top-down, pair nodes with equal hashes, largest subtrees first, one-to-one.
4. **Match leftovers by role**: unmatched nodes with the same operator and same position in the parent are paired as "edited" (e.g. a number changed).
5. **Classify** every glyph group: `kept` (moves from old to new position), `edited` (cross-fades in place), `removed` (fades out), `added` (fades in).
6. **Layout** both trees to get glyph boxes. Each kept node gets a motion path from its old box to its new box.
7. **Emit tracks**: positions for kept, opacity for the rest, staggered slightly so the eye can follow.

### Worked example: `2x + 4 = 10` to `2x = 6`

Step: subtract 4 from both sides.

| Node in old tree | Result | Action |
|---|---|---|
| `2x` (left term) | matches `2x` in new tree | kept, slides left slightly |
| `+ 4` | no match | removed, fades out |
| `=` | matches `=` | kept, slides left |
| `10` | no match by hash; same role (right side of `=`) as `6` | edited, cross-fades to `6` |

Timeline (0.8 s total): 0.0-0.3 s `+ 4` fades; 0.1-0.7 s `2x` and `=` slide; 0.3-0.8 s `10` cross-fades to `6`. A DSL hint can add a step annotation ("subtract 4 from both sides") shown as a brace label.

Fallback: if fewer than ~30% of nodes match, do a plain cross-fade. This avoids noisy motion.

## 7. Parameter trackers and dependent objects

A `tracker` is a named scalar track. Objects declare expressions over trackers, for example `point A on f at x = a`.

- The compiler builds a **dependency graph**: nodes are trackers and objects, edges are "reads".
- At frame `t`: evaluate all tracker tracks, then walk the graph in topological order, re-evaluating only objects downstream of a tracker whose value differs from the cache key (section 8).
- Cycles are rejected at compile time with a clear error.
- Math objects recompute from semantics: `graph y = a*sin(x)` re-samples the curve; a tangent recomputes the derivative at `A`.

In the interactive player, the viewer's slider simply **overrides** a tracker's track. The same graph re-evaluates; nothing special is needed.

## 8. Caching (without hidden state)

Caches are allowed only if they are pure memoisation: removing them changes speed, never output.

- Resampled morph pairs, keyed by (shape hash, shape hash).
- Function-graph samples, keyed by (expression hash, tracker values, range, resolution).
- Equation layouts, keyed by AST hash.
- Per-frame dependency results, keyed by tracker values.

## 9. Determinism

- Use `f64` throughout the pipeline; round only at the draw-list boundary.
- No `HashMap` iteration order, wall-clock time, or unseeded randomness in Motion. Any randomness (e.g. jitter) uses a seed stored in the IR.
- Keep transcendental functions in one Rust implementation (compiled to WASM), so native and web agree.

## 10. Testing

| Test | What it checks |
|---|---|
| Golden frames | Render fixed lessons at fixed `t` to PNG on a software rasteriser; compare with tolerance |
| Draw-list snapshots | Serialise `frame(t)` and diff the text; cheaper and sharper than pixels |
| Scrub-order test | `frame(t)` is identical whether reached by playing or by jumping |
| Property tests | Easing endpoints, monotone group timing, morph point counts match |
| Equation diff corpus | Table of (before, after, expected kept/removed/edited) pairs |
| Benchmark | Draw-list build under 2 ms per frame for a 200-object scene |

See [08-roadmap](08-roadmap.md) for when each lands, and [05-rendering-and-export](05-rendering-and-export.md) for how the draw list is consumed.
