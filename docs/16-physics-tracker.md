# 16 - Physics tracker

Plan: [15-physics-plan](15-physics-plan.md). Tick a box only when its check passes.

## Phase 1 - Foundation + mechanics (school level)

Rules: worktree `/Users/ritwiksingh/Desktop/extra/maths-physics`, branch `physics` only. New files only, plus one-line appends to `tools/mod.rs`, the registry list and `docs/README.md`. No edits to `crates/lemma-core` or the renderers. Follow the existing tool style (`tool!` macro, toolset name, tier, args struct, example JSON, handler) seen in e.g. `tools/geo.rs`, `tools/recipes*.rs`.

- [x] 1a `physics` toolset scaffold + `crates/lemma-tools/src/physics/` helpers: RK4 integrator, trace-to-keyframe/polyline sampler with a point budget. Unit tests.
- [x] 1b `phys_world` (SI axes, ground line, scale bar, g in settings), `phys_body` (labelled ball/block/cart group), `phys_vector` (labelled arrow attached to a body, length from an expression, optional components).
- [x] 1c `phys_projectile` (closed form path, moving ball, optional v components, peak + range markers; returns range, peak height, flight time).
- [x] 1d `phys_shm` (stretching zig-zag spring + block + synced x(t) graph; returns period) and `phys_pendulum` (small-angle closed form or large-angle RK4; returns period).
- [x] 1e `phys_free_body` (block on flat or inclined plane, labelled forces, net force arrow) and `phys_energy_bars` (KE/PE/total bars driven by the same motion).
- [x] 1f Three sample lessons built through the tools only, in `projects/physics/{projectile,spring,pendulum}/` (build script + scene.json + contact-sheet.png), each lint clean, MP4 exported to `exports/physics/`.

Phase check:
```
cargo test --workspace && ./scripts/build-wasm.sh && node scripts/smoke.mjs
```
plus `cargo test -p lemma-tools --test phys1`, which must compare tool output with closed forms within tolerance: range = v² sin2θ / g, peak = v² sin²θ / 2g, T_spring = 2π√(m/k), T_pendulum(small) = 2π√(L/g), RK4 pendulum period at 5° within 0.5% of small-angle, energy drift < 0.1% over 10 periods.

## Notes / handovers

Phase 1 notes (engine gaps and deviations):
- Added one line `pub mod physics;` to `crates/lemma-tools/src/lib.rs` (needed for `src/physics/`), and bumped the tool count 158 -> 166 in `tests/tools.rs` (8 new tools).
- No lemma-core change. Gaps worked around: no live numeric text (labels are static strings); arrows are drawn as shaft + head paths; keyframed motion uses chains of linear tweens on a tracker (RK4 pendulum).
- `lesson_autofix` shifts later actions when it stretches a caption, which desyncs physics tweens: sample lessons size captions up front so nothing is stretched.
- MP4s are in `exports/physics/` (gitignored by the repo); `projects/physics/lib.mjs` removes the temporary `web/src/scenes/physics-*.json` (that dir is test-checked).
- Sample-lesson polish (tools + scripts): `phys_vector` now fades out when its body's motion ends (last tween of any tracker in the body's position; `until` wins, `fade_at_rest:false` opts out; reply data has `fades_at`). `phys_world` scale bar moved below the x axis (left, outside the plot); `phys_projectile` v-arrow fades just before landing, range marker shrunk so the landed ball stays visible. Scripts: setup visible by ~0.5 s, launch/motion by ~1.2-1.5 s, tail after motion <= 1.5 s (captions sized to reading time, which bounds how short a lesson can be). Durations before -> after: projectile 15.8 -> 11.6 s, spring 14.0 -> 12.8 s, pendulum 13.8 -> 12.5 s (spring has `scale_bar:false`: the graph sits right under the world). Slow motion: projectile x3, pendulum x1.14, spring period 2.6 s.

## Phase 2 - Recipes + lesson flow

Same isolation rules as Phase 1. Look at `tools/recipes*.rs`, the `make_lesson` MCP prompt and `tools/lint*.rs` for the existing patterns.

- [ ] 2a Polish leftovers: phys labels (e.g. `mg`) never overlap their body; projectile range caption/marker not shown before landing in the sample lesson.
- [ ] 2b 8 recipes in new file `tools/physics_recipes.rs`, each a tier-2 composite of phys_* tools returning its key numbers: `projectile_range`, `shm_spring`, `pendulum_period`, `inclined_plane`, `newton_second_law`, `momentum_collision` (1D, simple), `circular_motion` (simple), `energy_conservation`. Each recipe must lint clean in a test.
- [ ] 2c MCP prompt `make_physics_lesson(topic, length, audience)`: plan beats -> build with phys tools/recipes -> lint -> check formulas with `cas` -> contact sheet -> export. Plus a physics style-guide resource (units, vector colours: velocity cyan, force orange, etc.).
- [ ] 2d Physics lint in new file `tools/lint_physics.rs`: `missing_units` (physics axes/values without units), `unlabelled_vector`, `body_off_world` (body leaves world frame). Each lint has a passing and a failing test.
- [ ] 2e End-to-end: one new lesson ("Newton's second law" or "Inclined plane") built only via `make_physics_lesson` flow + recipes, in `projects/physics/<name>/`, lint clean, exported.

Check: `cargo test --workspace && ./scripts/build-wasm.sh && node scripts/smoke.mjs` plus `cargo test -p lemma-tools --test phys2`.
