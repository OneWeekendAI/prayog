# Physics scorecard (2026-11-26)

20 topics, school to university (docs/17-physics-eval-topics.md), each built as a 23-37 s video by a fresh Sonnet agent using only the MCP tools (make_physics_lesson prompt, phys_* tools and recipes, cas checks, lint, autofix, contact sheet, MP4 export). No tool code was changed. The coordinator reviewed contact sheets (s01 and u04 viewed directly) and lowered u04 from 3 to 2: after about 5 s nothing moves, the planet marker is not visible, only a trail and static wedges. Builders' own scores for s04 (2.5), s06 (2), u05 (2) were kept.

## Result

| level | topics | pass | avg visual | workarounds |
|---|---|---|---|---|
| school | 8 | 6 | 2.81 | 27 |
| higher | 7 | 7 | 3.00 | 19 |
| university | 5 | 3 | 2.60 | 9 |
| **all** | **20** | **16 (80%)** | **2.83** | **55** |

**Correctness gate met (100%):** all 20 are lint clean, cas-checked and exported, no tool code touched. **Quality gate not met:** 16 of 20 pass the visual >= 3 bar but 3 is "clear but plain"; the four failures are visual only; average 2.83 vs target 3.5.

## Ranked gaps

1. **No visible planet/body marker or readouts in orbit lessons** (u04, u05): trail and wedges only, speeds/energies only in captions; no perihelion/aphelion marks, speed arrows, T^2 vs a^3 plot.
2. **Static or dead time**: recipes finish early and the lesson holds a still frame (u04, s01 tail, s08); blank first frame in all; recipes have no duration control, so builders stretch with `time_scale` / periods by trial (h03, h05, h06, h07, u01, u02) or chain runs with a manual fade helper (`eval/_fade.mjs`, 5+ topics).
3. **Missing kinematics primitive**: no constant-acceleration/free-fall tool; s01, s02, h04 composed from a time variable and expressions. No friction-slide tool (h04). `recipe_projectile_range` rejects angle 0 (h01).
4. **Layout and scale**: tiny worlds in a large frame, empty space (s02, s04, s05, h05); free-body arrows cover the block label (s04); labels overlap and slide never moves in the incline lesson (s06, which also returns a negative acceleration).
5. **No per-object colour / labels on multiple paths** (s03 three arcs same colour); no on-screen result readouts (h01 impact speed, h03 e, h02 KE lost as a bar), `phys_energy_bars` has only KE/PE (h04 heat), recipes lack variants (double m, fixed string length in `recipe_standing_wave`, u03).
6. Also: velocity arrow does not shrink as v goes to 0 (h04); no period marker on x(t) (h06); no wavelength/amplitude marks (h07); recipe object lists incomplete for fading.

## Suggested fix order

1. Orbit recipes: visible planet marker, speed arrows, perihelion/aphelion marks, T^2-a^3 plot; hold nothing static.
2. Recipe pacing: duration parameter, no blank t=0, built-in fade/replace so recipes chain without a helper.
3. Kinematics/free-fall and friction-slide tools; accept angle 0.
4. Layout: use the frame, free-body labels clear of arrows, incline slide animation with positive signed acceleration.
5. Per-object colours/labels, live result readouts, `phys_energy_bars` extra channel, standing wave fixed length.

Then rerun this set; target average visual >= 3.5.

## Per topic

| id | topic | pass | visual | workarounds | length (s) |
|---|---|---|---|---|---|
| s01 | Speed, velocity, acceleration | pass | 3 | 5 | 25.9 |
| s02 | Free fall | pass | 3 | 6 | 23.4 |
| s03 | Projectile range, 45 degrees | pass | 3 | 4 | 25.4 |
| s04 | Free-body diagrams | FAIL (visual) | 2.5 | 3 | 29.4 |
| s05 | Newton's second law | pass | 3 | 2 | 26.1 |
| s06 | Inclined plane | FAIL (visual) | 2 | 3 | 26.9 |
| s07 | Energy conservation | pass | 3 | 2 | 34.1 |
| s08 | Momentum, elastic collision | pass | 3 | 2 | 28.7 |
| h01 | Projectile from a height | pass | 3 | 3 | 28.5 |
| h02 | Inelastic collision | pass | 3 | 3 | 33.0 |
| h03 | Coefficient of restitution | pass | 3 | 3 | 24.6 |
| h04 | Friction and work-energy | pass | 3 | 5 | 27.4 |
| h05 | Uniform circular motion | pass | 3 | 2 | 27.2 |
| h06 | Mass on a spring | pass | 3 | 1 | 28.3 |
| h07 | Wave speed v = f lambda | pass | 3 | 2 | 32.0 |
| u01 | Large-angle pendulum | pass | 3 | 1 | 33.0 |
| u02 | Superposition and beats | pass | 3 | 1 | 27.0 |
| u03 | Standing waves | pass | 3 | 3 | 29.0 |
| u04 | Kepler's laws | FAIL (visual) | 2 | 2 | 37.0 |
| u05 | Orbital energy and speed | FAIL (visual) | 2 | 2 | 37.0 |

## Phase 5d update (partial, 2026-11-26)

Only G1 and G2 landed. Rebuilt and viewed: u04 2 -> 3.5 (visible planet, speed-proportional arrow, perihelion/aphelion speeds, motion until the end, no helper). u05 rebuilt with the same recipe (sheet not yet viewed, score unchanged at 2). Other 18 lessons not rebuilt, so the table above still stands: pass 16/20, avg visual 2.83 (school 2.81, higher 3.00, university 2.60 -> about 2.9 with u04 at 3.5 if u05 is unchanged). G3-G6 open, see docs/16-physics-tracker.md.

## Phase 5d final result (G6: all 20 rebuilt, 2026-11-26)

All 20 rebuilt with the same build scripts (old `_fade.mjs` / `time_scale` / hand rect workarounds dropped where the new options cover them), lint clean, cas-checked, MP4s re-exported. Builders viewed every sheet; the coordinator viewed s01, s04, s07, h02, h04, h06, u03, u05 and lowered s04 (2.5 to 2) and h02 (3 to 2.5), h04 (3.5 to 3). Scoring is stricter than the first pass (static tails, tiny worlds and slow crawls now cost points), so the headline average barely moves although workarounds fell by 62%.

| level | pass before -> after | avg visual before -> after | workarounds before -> after |
|---|---|---|---|
| school (8) | 6 -> 5 | 2.81 -> 2.81 | 27 -> 9 |
| higher (7) | 7 -> 5 | 3.00 -> 2.86 | 19 -> 9 |
| university (5) | 3 -> 4 | 2.60 -> 3.00 | 9 -> 3 |
| **all (20)** | **16 -> 14 (70%)** | **2.83 -> 2.88** | **55 -> 21** |

Correctness gate still 100% (lint, cas, export). Quality gate (avg 3.5, all pass) not met. Passes fell because the stricter honest rescoring pushed s02, s04, s06, h02, h03 below 3; the real tool fixes show in workarounds, u04 (2 to 3.5), s01 (3 to 3.5), h04 (heat bar, shrinking v arrow).

### Per topic (before -> after visual)

| id | before | after | workarounds | length (s) | main remaining issue |
|---|---|---|---|---|---|
| s01 | 3 | 3.5 | 1 | 21.7 | static tail after motion |
| s02 | 3 | 2.5 | 3 | 21.6 | thin strip, no v arrow, vertical drop via projectile -90 hack |
| s03 | 3 | 3 | 3 | 25.4 | all arcs same colour (phys_projectile has no colour) |
| s04 | 2.5 | 2 | 0 | 20.5 | block never visibly slides, static after 5 s, small diagram |
| s05 | 3 | 3 | 1 | 29.5 | tiny blocks, dead coast time |
| s06 | 2 | 2.5 | 1 | 40.8 | small diagram, slide barely visible, ~20 s recipe minimum |
| s07 | 3 | 3 | 0 | 37.0 | tiny world, left half empty |
| s08 | 3 | 3 | 0 | 29.0 | small carts |
| h01 | 3 | 3 | 1 | n/a | recipe_projectile_range still rejects angle 0; impact speed not on screen |
| h02 | 3 | 2.5 | 2 | 31.1 | slow crawl before impact, tiny carts, label overlap |
| h03 | 3 | 2.5 | 3 | 24.6 | 8 s crawl, arrows vanish, phys_collision has no duration |
| h04 | 3 | 3 | 1 | 21.0 | half the lesson static after the block stops |
| h05 | 3 | 3 | 0 | 28.8 | small circle, tiny labels |
| h06 | 3 | 3 | 0 | 28.8 | small spring strip, no period marker |
| h07 | 3 | 3 | 2 | 32.0 | no lambda/amplitude marks, no phys_wave duration |
| u01 | 3 | 3 | 0 | 31.2 | small pendulum, static last 3 s |
| u02 | 3 | 3 | 0 | 31.2 | one spatial beat visible |
| u03 | 3 | 2.5 | 1 | 31.0 | recipe_standing_wave world 3 wavelengths wide: no fixed L, n=2,3 shrink |
| u04 | 2 | 3.5 | 1 | 32.1 | both orbits same size, no T^2-a^3 plot |
| u05 | 2 | 3 | 1 | 43.1 | energy only in captions, long and repetitive |

### Remaining ranked gaps

1. Blank t=0 frame in all 20 lessons (recipes still start empty).
2. Static or crawling time: dead tails after motion ends (s01, s04, h04, u01) and slow approach phases (h02, h03, s05); phys_collision and phys_wave lack `duration`.
3. Small objects in a large frame: carts, blocks, circle, pendulum (s04, s05, s07, s08, h02, h05, h06, u01); worlds do not fill the frame enough.
4. Slide animations not visible in s04 and s06 (possible phys_free_body `slide` / incline-slide bug, check); recipe minimum duration too long (s06 40.8 s).
5. `recipe_projectile_range` still rejects angle 0 (physics_recipes.rs:345); phys_projectile has no colour or vertical mode (s02, s03).
6. `recipe_standing_wave` has no fixed string length; no lambda/amplitude/period marks (h06, h07); no on-screen result readouts (h01 impact speed, u05 energy); no T^2-a^3 plot (u04).
