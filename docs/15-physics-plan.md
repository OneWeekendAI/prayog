# 15 - Physics plan (branch `physics`)

Status: **plan only, nothing built yet.** Waiting for approval.

## Goal

Reuse Prayog's engine, tools, lint, autofix and export to make physics explainer videos, the same way the math side does: an LLM builds a lesson through MCP tools, the CAS checks the formulas, and the result exports to MP4 with no hand edits.

## Isolation (so we don't clash with the other agents)

- Work happens in a **separate git worktree**: `/Users/ritwiksingh/Desktop/extra/maths-physics` on branch `physics`, cut from `main` at `9d7f713`. The main checkout (`maths/`) and the agent worktrees (`prim-fields`, `prim-diagrams`) are never touched.
- **All new code lives in new files:**
  - `crates/prayog-tools/src/tools/physics*.rs` (new toolset `physics`)
  - `crates/prayog-tools/src/physics/` (simulation helpers: integrators, sampling)
  - `crates/prayog-tools/tests/phys*.rs`
  - `projects/physics/` (sample lessons, eval set, scorecard)
  - `docs/15-physics-plan.md`, `docs/16-physics-tracker.md`
- **Shared files edited only by adding lines:** `tools/mod.rs` (+`pub mod physics...;`), the registry list (+ the new tools), `docs/README.md` index (+1 row). These are one-line appends and merge cleanly.
- **No changes to `prayog-core`** (IR, motion, renderers) in phases 1-3. Physics is built from existing primitives: `Parametric`, `Polyline`, `Segment` with arrows, `Group` transforms, trackers, `Tween`, `Point`, `Text`/`Math`. If a real engine gap appears, it is written up in the tracker and raised with you first, not patched silently.
- Rebase onto `main` at the end of each phase. `prim-fields` already adds slope fields and gradient arrows; once merged into main, phase 4 (fields) reuses them instead of duplicating.

## Key design choice: precompute, then play

The engine's `frame(t)` is pure. Physics motion is either:
1. **Closed form** (projectiles, SHM, uniform circular motion, waves): positions are written as expressions of a time tracker, so playback is exact and scrubbable.
2. **Numerical** (damped/driven oscillators, pendulum at large angles, orbits, collisions, coupled systems): the tool integrates the ODE at authoring time (RK4, fixed step, energy check) and writes the result as sampled keyframes / polyline points. Playback stays pure and deterministic; no simulation runs on the viewer's device.

Every physics tool returns the numbers it used (period, range, max height, energy drift), so the LLM can quote them in captions and `cas` can verify the formulas.

## Phases

### Phase 1 - Foundation + mechanics (first deliverable)
Tools (`physics` toolset, tier 1-2):
- `phys_world`: sets up axes in SI units (m, s), ground line, scale bar, `g` and units in scene settings.
- `phys_body`: a labelled body (ball, block, cart) as a group that can follow a trajectory.
- `phys_vector`: force/velocity/acceleration arrow attached to a body, length from an expression, with a label (`F`, `v`, `mg`); option to show components.
- `phys_projectile`: launch speed, angle, height → closed-form path, the moving ball, optional velocity components, peak and range markers.
- `phys_shm`: spring-mass system (zig-zag spring polyline that stretches) + a synced x(t) graph.
- `phys_pendulum`: small-angle closed form or large-angle RK4; optional energy bars.
- `phys_free_body`: a free-body diagram for a block (on a flat or inclined plane) with labelled forces and a net-force arrow.
- `phys_energy_bars`: KE / PE / total bars driven by the same motion.

Helpers: an RK4 integrator and a sampler that turns a simulated trace into keyframes within a point budget (lint already flags heavy scenes).

Check: `cargo test -p prayog-tools --test phys1` plus a contact sheet and an MP4 for 3 sample lessons (projectile, spring, pendulum). Unit tests compare against closed forms (range = v²sin2θ/g, T = 2π√(L/g), etc.) within a tolerance.

### Phase 2 - Recipes + lesson flow
- 8 physics recipes in `recipes` style: `projectile_range`, `shm_spring`, `pendulum_period`, `inclined_plane`, `newton_second_law`, `momentum_collision`, `circular_motion`, `energy_conservation`.
- A `make_physics_lesson` MCP prompt (plan → build → lint → check formulas with `cas` → contact sheet → export).
- Lint additions in a new file: missing units on axes or values, vectors without labels, a body leaving the world frame.

### Phase 3 - Waves, collisions, circular motion
- `phys_wave` (travelling and standing waves, superposition of two waves), `phys_collision` (1D elastic/inelastic with momentum bars), `phys_circular` (centripetal acceleration vector rotating with the body), `phys_orbit` (RK4 two-body, Kepler ellipse check).

### Phase 4 - Fields and circuits (after `prim-fields` lands in main)
- Electric field lines and potential contours from point charges (reusing the slope/contour primitives), a charge moving in a uniform field, simple ray optics (reflection, refraction with Snell's law), and a basic circuit diagram (battery, resistors, current arrows) using the tree/diagram primitives.

### Phase 5 - Evaluation
- A 20-topic physics eval set (school to university) in `projects/physics/eval/`, built the same way as the curriculum scorecard: fresh agent, MCP tools only, honest visual score. Gate: 100% lint-clean + formula-checked + exported, average visual ≥ 3.5.

## Done means
Each phase ticks its box in `docs/16-physics-tracker.md` only after its check command passes:
`cargo test --workspace && node scripts/smoke.mjs` stays green, plus that phase's own tests and exported videos.

## Open questions for you
1. Scope of the first slice: mechanics only (recommended), or mechanics + waves together?
2. Audience: school physics first (GCSE/A-level/class 9-12), or include university?
3. Should physics stay a toolset inside Prayog (recommended, shares everything) or become its own product name later?
4. Who merges `physics` into `main`, and when: per phase, or only at the end?
