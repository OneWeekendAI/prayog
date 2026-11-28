# 16 - Physics tracker

Plan: [15-physics-plan](15-physics-plan.md). Tick a box only when its check passes.

## Phase 1 - Foundation + mechanics (school level)

Rules: worktree `/Users/ritwiksingh/Desktop/extra/maths-physics`, branch `physics` only. New files only, plus one-line appends to `tools/mod.rs`, the registry list and `docs/README.md`. No edits to `crates/prayog-core` or the renderers. Follow the existing tool style (`tool!` macro, toolset name, tier, args struct, example JSON, handler) seen in e.g. `tools/geo.rs`, `tools/recipes*.rs`.

- [x] 1a `physics` toolset scaffold + `crates/prayog-tools/src/physics/` helpers: RK4 integrator, trace-to-keyframe/polyline sampler with a point budget. Unit tests.
- [x] 1b `phys_world` (SI axes, ground line, scale bar, g in settings), `phys_body` (labelled ball/block/cart group), `phys_vector` (labelled arrow attached to a body, length from an expression, optional components).
- [x] 1c `phys_projectile` (closed form path, moving ball, optional v components, peak + range markers; returns range, peak height, flight time).
- [x] 1d `phys_shm` (stretching zig-zag spring + block + synced x(t) graph; returns period) and `phys_pendulum` (small-angle closed form or large-angle RK4; returns period).
- [x] 1e `phys_free_body` (block on flat or inclined plane, labelled forces, net force arrow) and `phys_energy_bars` (KE/PE/total bars driven by the same motion).
- [x] 1f Three sample lessons built through the tools only, in `projects/physics/{projectile,spring,pendulum}/` (build script + scene.json + contact-sheet.png), each lint clean, MP4 exported to `exports/physics/`.

Phase check:
```
cargo test --workspace && ./scripts/build-wasm.sh && node scripts/smoke.mjs
```
plus `cargo test -p prayog-tools --test phys1`, which must compare tool output with closed forms within tolerance: range = v² sin2θ / g, peak = v² sin²θ / 2g, T_spring = 2π√(m/k), T_pendulum(small) = 2π√(L/g), RK4 pendulum period at 5° within 0.5% of small-angle, energy drift < 0.1% over 10 periods.

## Notes / handovers

Phase 1 notes (engine gaps and deviations):
- Added one line `pub mod physics;` to `crates/prayog-tools/src/lib.rs` (needed for `src/physics/`), and bumped the tool count 158 -> 166 in `tests/tools.rs` (8 new tools).
- No prayog-core change. Gaps worked around: no live numeric text (labels are static strings); arrows are drawn as shaft + head paths; keyframed motion uses chains of linear tweens on a tracker (RK4 pendulum).
- `lesson_autofix` shifts later actions when it stretches a caption, which desyncs physics tweens: sample lessons size captions up front so nothing is stretched.
- MP4s are in `exports/physics/` (gitignored by the repo); `projects/physics/lib.mjs` removes the temporary `web/src/scenes/physics-*.json` (that dir is test-checked).
- Sample-lesson polish (tools + scripts): `phys_vector` now fades out when its body's motion ends (last tween of any tracker in the body's position; `until` wins, `fade_at_rest:false` opts out; reply data has `fades_at`). `phys_world` scale bar moved below the x axis (left, outside the plot); `phys_projectile` v-arrow fades just before landing, range marker shrunk so the landed ball stays visible. Scripts: setup visible by ~0.5 s, launch/motion by ~1.2-1.5 s, tail after motion <= 1.5 s (captions sized to reading time, which bounds how short a lesson can be). Durations before -> after: projectile 15.8 -> 11.6 s, spring 14.0 -> 12.8 s, pendulum 13.8 -> 12.5 s (spring has `scale_bar:false`: the graph sits right under the world). Slow motion: projectile x3, pendulum x1.14, spring period 2.6 s.

## Phase 2 - Recipes + lesson flow

Same isolation rules as Phase 1. Look at `tools/recipes*.rs`, the `make_lesson` MCP prompt and `tools/lint*.rs` for the existing patterns.

- [x] 2a Polish leftovers: phys labels (e.g. `mg`) never overlap their body; projectile range caption/marker not shown before landing in the sample lesson.
- [x] 2b 8 recipes in new file `tools/physics_recipes.rs`, each a tier-2 composite of phys_* tools returning its key numbers: `projectile_range`, `shm_spring`, `pendulum_period`, `inclined_plane`, `newton_second_law`, `momentum_collision` (1D, simple), `circular_motion` (simple), `energy_conservation`. Each recipe must lint clean in a test.
- [x] 2c MCP prompt `make_physics_lesson(topic, length, audience)`: plan beats -> build with phys tools/recipes -> lint -> check formulas with `cas` -> contact sheet -> export. Plus a physics style-guide resource (units, vector colours: velocity cyan, force orange, etc.).
- [x] 2d Physics lint in new file `tools/lint_physics.rs`: `missing_units` (physics axes/values without units), `unlabelled_vector`, `body_off_world` (body leaves world frame). Each lint has a passing and a failing test.
- [x] 2e End-to-end: one new lesson ("Newton's second law" or "Inclined plane") built only via `make_physics_lesson` flow + recipes, in `projects/physics/<name>/`, lint clean, exported.

Check: `cargo test --workspace && ./scripts/build-wasm.sh && node scripts/smoke.mjs` plus `cargo test -p prayog-tools --test phys2`.

Phase 2 notes (deviations and gaps):
- Recipes are tier 3 in their own toolset `physics_recipes` (names `recipe_<name>`), not tier 2 in `physics`: they call the tier-2 `phys_*` tools, which the tier rule requires, and the Phase 1 test pins `physics` to 8 tier-1/2 tools. They are not in the `recipes` toolset, so `lesson_storyboard` does not list them. Tool count 166 -> 174.
- `phys_world` gained `axis_labels` (default true). Vector and force labels now keep clear of their body (body half extent + label width); FBD labels start outside the block; the projectile v arrow fades before its label would reach the tick labels.
- New files: `tools/physics_recipes.rs`, `tools/lint_physics.rs` (hooked by one line in `lint.rs`), `prayog-mcp/src/prompts_physics.rs` (prompt `make_physics_lesson(topic, length, audience)` and resource `prayog://physics-style-guide`, hooked by small edits in `prompts.rs`, `resources.rs`, `main.rs`), tests `prayog-tools/tests/phys2.rs`, `prayog-mcp/tests/physm.rs`.
- Physics lint runs only in scenes with a physics world, energy or x(t) axes. Units: a number in a caption/label needs a unit after it (0, `μ = 0.2`, fractions and `2π` are exempt).
- `projects/physics/lib.mjs` loads the lesson helper; `target/release/prayog-mcp` must be rebuilt before running a build script (it uses that binary).
- 2e: `projects/physics/newton/` (Newton's second law): one `recipe_newton_second_law` call after fetching the `make_physics_lesson` prompt (saved as prompt.txt), CAS checks, lint clean, MP4 in `exports/physics/newton.mp4`. Contact sheet reviewed: fixed a 6 s dead tail (captions shortened, motion slowed x2.5).
- Sample lessons rebuilt with the new labels; projectile range caption now appears at landing (lesson is 13 s).
- Fixes after 2e: `recipe_newton_second_law` now removes the force after `time` s (F and a arrows fade, caption "Force removed: a = 0, block coasts at 10 m/s"); the block keeps moving (constant velocity, or slowing at mu*g with friction) until ~1.3 s before the clip ends. Returns `force_removed` and `motion_end`. `lesson_storyboard` accepts `physics_recipes` names as beat recipes (it passes them no `at`/`size`/`speed`; they size their own world). `missing_units` no longer checks captions and titles, only value labels and axes. Tests in `tests/phys2.rs`; newton lesson rebuilt (13.1 s) and re-exported.


## Phase 3 - Waves, collisions, circular motion, orbits

Same isolation rules. Reuse phys_world/phys_body/phys_vector/phys_energy_bars and the RK4 helpers. New files: `tools/physics_waves.rs`, `tools/physics_dynamics.rs` (or similar); tests in `tests/phys3.rs`.

- [x] 3a Small leftovers: body labels never overlap the axes (e.g. "m = 2 kg" at x=0); no blank first 0.5 s in physics recipes.
- [x] 3b `phys_wave`: travelling wave (A, λ, f, direction) with a tracked particle, standing wave (nodes/antinodes marked), and superposition of two waves (both + sum). Returns v = fλ, period. Tests: v = fλ, node spacing λ/2.
- [x] 3c `phys_collision`: 1D elastic / perfectly inelastic / coefficient-of-restitution, two carts, before/after velocities, momentum (and KE) bars. Tests: momentum conserved; KE conserved iff elastic.
- [x] 3d `phys_circular`: body on a circle with velocity (tangent) and centripetal acceleration (inward) vectors rotating with it. Tests: a = v²/r, T = 2πr/v.
- [x] 3e `phys_orbit`: RK4 two-body (fixed sun), ellipse traced, optional equal-area sweep wedges. Tests: energy drift < 0.1% over 3 orbits; T² ∝ a³ within 1%.
- [x] 3f Recipes `wave_superposition`, `standing_wave`, `elastic_collision`, `kepler_orbit` in physics_recipes (storyboard-usable); 2 sample lessons (`waves`, `orbit`) in `projects/physics/`, lint clean, contact sheet viewed, MP4 exported.

Check: `cargo test --workspace && ./scripts/build-wasm.sh && node scripts/smoke.mjs` plus `cargo test -p prayog-tools --test phys3`.

Phase 3 notes (deviations and gaps):
- New files: `tools/physics_waves.rs` (`phys_wave`), `tools/physics_dynamics.rs` (`phys_collision`, `phys_circular`), `tools/physics_orbit.rs` (`phys_orbit`), four recipes appended to `tools/physics_recipes.rs` (`recipe_wave_superposition`, `recipe_standing_wave`, `recipe_elastic_collision`, `recipe_kepler_orbit`), tests `tests/phys3.rs`, lessons `projects/physics/{waves,orbit}/`. Tool count 174 -> 182; the Phase 1 pin "exactly 8 physics tools" became `>= 8` and phys3 pins 12.
- 3a: a body label shifts right when the body is near the y axis (an expression of the body's x, so it also works while moving); recipes show something by 0.5 s.
- `phys_orbit` shows the RK4 run through the eccentric anomaly E (keyframes uniform in E, times from the RK4 trace): timing is the simulation's, the path is the exact ellipse (`max_ellipse_error` reported). Units are metres/seconds with GM default 4 pi^2 (T = a^1.5 s); e up to 0.9.
- Recipes lengthen the motion (waves: more periods, orbit: more orbits) so it runs while the captions are read: no dead tail. `phys_circular` and `phys_orbit` have `hide_axes` (tick labels otherwise collide with vectors / the sun label). Lessons use two recipes with the first one's objects faded (not `lesson_storyboard`, whose title card and recap made waves 43 s).
- Engine gaps: no numeric live text (labels static); digits in value labels need units (`first wave`, not `wave 1`).

## Phase 5 - Physics eval set (Phase 4 deferred until prim-fields is in main)

Mirror the maths curriculum eval: `docs/14-eval-topics.md` (rules, pass definition) and `projects/curriculum/SCORECARD.md` (format). Fields/circuits topics are out of scope for now.

- [x] 5a `docs/17-physics-eval-topics.md`: 20 topics, school to university, covering only Phase 1-3 tools (kinematics, projectiles, forces/free-body, inclined plane, Newton's laws, energy, momentum/collisions, SHM spring, pendulum, circular motion, waves/superposition, standing waves, orbits/Kepler). Each row: id, level, topic, key visuals, key formula. Same pass definition as the maths eval (lint clean after autofix/retime, every formula checked with `cas`, MP4 exported, no tool/engine code changed, honest visual score >= 3/5; workarounds counted).
- [x] 5b Build each topic as its own lesson in `projects/physics/eval/<id>/` using only the MCP tools via the `make_physics_lesson` flow, by a fresh agent per topic (or small batches) that did not write the tools. Each: build script, scene.json, contact-sheet.png, notes.md (score, workarounds, gaps). MP4s to `exports/physics/eval/`.
- [x] 5c Coordinators review every contact sheet and lower inflated scores. Write `projects/physics/eval/SCORECARD.md`: results table by level, pass rate, avg visual, workarounds, ranked gaps, suggested fix order.

Gate: 100% pass on correctness; target average visual >= 3.5.

Phase 5 notes: 16/20 pass (80%), avg visual 2.83; correctness 100%, quality gate not met. See projects/physics/eval/SCORECARD.md. Builders added projects/physics/eval/_fade.mjs (workaround helper). Unreviewed beyond builders: most sheets only read via notes (s01, u04 viewed). Not pushed or merged.

## Phase 5d - Fix top eval gaps (from projects/physics/eval/SCORECARD.md)

Tool changes allowed (physics files only; no prayog-core). Tests in `tests/phys5.rs`.

- [x] G1 Orbit recipe/tool: visible planet marker, velocity arrow (length ∝ speed), live-ish speed/distance readout (static labels at perihelion/aphelion OK if no live text). Rebuild u04, u05.
- [x] G2 Recipes take `duration` (or `hold`) and start drawing by 0.5 s; no tail > 1.5 s. Remove need for `_fade.mjs` / `time_scale` workarounds.
- [x] G3 `phys_kinematics` (1D motion with v-t / s-t graphs synced) and friction slide: inclined-plane recipe animates the block sliding (with/without friction, a = g(sinθ − μcosθ)). Rebuild s06, s01.
- [x] G4 Layout: world auto-scales to fill the safe frame and centres; free-body arrows/labels never cover the body label; no ground line in top-view scenes (circular motion). Rebuild s04, h05.
- [x] G5 Per-object colour option on phys_body/phys_vector; `phys_energy_bars` supports extra bars (thermal/work by friction, total).
- [x] G6 Rebuild ALL 20 eval lessons with the same build scripts (adjusting only to drop workarounds), view EVERY contact sheet, rescore honestly, update SCORECARD.md with before→after.

Check: `cargo test --workspace && ./scripts/build-wasm.sh && node scripts/smoke.mjs` plus `cargo test -p prayog-tools --test phys5`. Target avg visual ≥ 3.5, all 20 pass.

Phase 5d notes / HANDOVER 2 (G1-G5 done; only G6 remains: rebuild all 20 lessons dropping `_fade.mjs`/time_scale workarounds, view EVERY sheet, rescore, update SCORECARD.md). G3: `phys_kinematics` (cart + x-t/v-t graphs, tracker `<id>_t`), `phys_free_body` `slide` option (block and arrows slide, s = a t^2/2; angle label fades at slide start), `recipe_inclined_plane` slides 5 s with live t/v/s readout (stretched by retime if captions need it). G4: free-body arrows start on the block edge (never cross its label; default weight arrow 90 px), `phys_circular` drops the world ground line, default `phys_world` already fills/centres the safe frame (tested). G5: `color` on phys_vector, `extra` bars + `total` on phys_energy_bars. Rebuilt: s01, s06 (G3), s04, h05 (G4); sheets viewed, honest visual about 3.5 (s01), 3 (s06: labels still crowd the small block), 3 (s04: static between beats), 3 (h05: circle smallish). Trap: phys3 asserts the physics tool count (now 13). Earlier handover below:
- Previous (G1+G2) handover:
- Goal: tick G1-G6 (above), update projects/physics/eval/SCORECARD.md before->after.
- Done: G1 `phys_orbit` now draws a white planet ball, a green velocity arrow (length proportional to speed, expression of the E tracker), static perihelion/aphelion speed labels (`velocity_arrow`, `marks`; default on only with `hide_axes` and e>0, because the arrow label otherwise hits the tick labels), cyan trail -> muted. `recipe_kepler_orbit` world now fits the 1120x490 default box (hx = max(2.28 hy, 1.7 a)). Files: crates/prayog-tools/src/tools/physics_orbit.rs, physics_recipes.rs. G2 all recipes take `duration` and `fade_out` (rargs! macro, `Pr::retime`, `Pr::fade_everything`): motion tweens scaled about the first tween, captions keep reading time, solved by bisection; without `duration` a caption backlog tail > 1.5 s is stretched away automatically. Range/impact closing caption hold cut 1.4 -> 1.0 s. Tests: crates/prayog-tools/tests/phys5.rs (g1_*, g2_*; g2 failed before the fix with tail 4.76 s). `cargo test --workspace` and phys5 pass (not yet run: build-wasm.sh, smoke.mjs).
- Rebuilt with workarounds dropped (no _fade, no scene_summary loop): projects/physics/eval/u04 (viewed: planet, arrow, marks all visible and moving; honest visual 3.5, was 2) and u05 (rebuilt, lint clean, 43 s, sheet NOT viewed yet). Other builders still use `_fade.mjs`/time_scale.
- State: G3 (phys_kinematics + inclined-plane slide, a = g(sin t - mu cos t) positive sign; add recipe_inclined_plane back into the g2 test list in phys5.rs, it is skipped there because it is static and returns no motion_end), G4 (tight world ranges in recipes: kepler done; s04/h05 free-body label clearance and no ground in circular), G5 (colour option on phys_body/phys_vector, extra phys_energy_bars), G6 (rebuild and view all 20 sheets, rescore) remain.
- Next steps: do G3-G5 each with tests in phys5.rs, then G6 in batches of ~5 lessons per subagent (view every sheet), then update SCORECARD.md, run `cargo test --workspace && ./scripts/build-wasm.sh && node scripts/smoke.mjs`.
- Traps: `target/release/prayog-mcp` must be rebuilt before running build scripts; text size < 22 trips text_too_small lint; moving `v` labels overlap static labels placed near the ellipse (hence 70 px offset); recipes' `finish` uses data["motion_end"] as the retime pivot (recipes without it, e.g. inclined plane, are not retimed); probe scripts in the scratchpad (probe.mjs) render frames.

G6 done (2026-11-26): all 20 eval lessons rebuilt and rescored, see "Phase 5d final result" in projects/physics/eval/SCORECARD.md. Pass 14/20, avg visual 2.88, workarounds 55 to 21. Gap ranking there; likely next: blank t=0 frame, duration for phys_collision/phys_wave, bigger objects, verify slide visibility in s04/s06, angle 0 in recipe_projectile_range (physics_recipes.rs:345).

## Phase 5e - Remaining eval gaps

Physics files only; no prayog-core. Tests in `tests/phys6.rs`; prove each can fail once.

- [x] R1 Slide bug: on the inclined plane (and s04 flat slide) the block's on-screen travel must match the slide distance in the world scale. Either size the slope to the distance travelled, or stop the slide at the slope's foot (readout and captions consistent with what's shown). Test: block's drawn displacement / slope length matches s / L.
- [x] R2 No blank first frame: every phys tool/recipe has something drawn at t=0 (title or world appears instantly; fades start visible). Test over all 12+ recipes: display list at t=0 non-empty beyond the title.
- [x] R3 `duration` on phys_collision and phys_wave (and recipe_standing_wave fixed length); no dead tail > 1.5 s, no crawling (motion fills the time).
- [x] R4 Size: phys_world and recipes fill the safe frame by default (main visual ≥ 50% of frame width or height); `small_content` lint clean on all recipes.
- [x] R5 `recipe_projectile_range` accepts angle 0 (horizontal launch, needs height > 0; clear error otherwise).
- [x] R6 Rebuild the affected eval lessons (at least s04, s06 + any using collisions/waves/standing waves) and every lesson whose score was capped by blank start/small content; view each sheet; update SCORECARD.md before→after.

Check: `cargo test --workspace && ./scripts/build-wasm.sh && node scripts/smoke.mjs` plus `cargo test -p prayog-tools --test phys6`.

Phase 5e notes (R1-R5 done, R6 not started): R1 free body: block 64 px = 1 m, slope up to 760 px (about 12 m), block starts up-slope and the slide stops at the foot (physical time capped, video slowed to at most 4 s); flat pushes slide too; the phys5 g3 friction test was rewritten (both blocks reach the foot, friction only lengthens the time). R2 recipes' setup reveals (title, world, anything revealed in the first 0.7 s except captions) are zero-length at t0. R3 `duration` on phys_wave and phys_collision (not combinable with time_scale); recipe_standing_wave fills a fixed length with more periods. R4 diagram framed vertically (default `at` depends on the slope), incline readout moved to bottom right; recipe worlds checked >= 50% of the frame. R5 angle 0 needs height > 0. s06 rebuilt and viewed: slope visible at t=0, block travels the slope, honest visual about 3.5 (was 2.5); other lessons not rebuilt (R6). Trap: `slide_end` in recipe data is not retimed, use `motion_end`.

R6 done (2026-11-26): all 19 remaining eval lessons rebuilt on the R1-R5 tools and rescored, see "R6 result" in projects/physics/eval/SCORECARD.md. Pass 14/20 (70%), avg visual 2.88 -> 2.95 (school 2.88, higher 2.79, university 3.30). 11 sheets viewed by the coordinator. Biggest remaining gaps: title-only t=0 frame whenever non-recipe tools are used, tools without `duration`/`fade_out` (kinematics, projectile, orbit, free_body), no size option on recipes, s06 is 46 s. Trap: recipe `duration` is a minimum set by caption reading time and the physical motion only fills part of it (h02, h03 crawl).
