# Physics scorecard

## Phase 0 rescore (2026-11-30)

All 20 topics rebuilt on the Phase 0 tools (duration/fade_out on direct tools, full first frame, `size`, projectile colour + overlays, `phys_free_fall`, period/wavelength/amplitude marks, signed energy bars, 2.5D style, body icons, live `text_value` readouts, `phys_world.y_axis`, collision readout column). Every contact sheet was viewed by the coordinator after its last rebuild; all are lint clean and cas "check ok".

| id | visual | | id | visual | | id | visual |
|---|---|---|---|---|---|---|---|
| s01 | 4 | | h01 | 4 | | u01 | 4 |
| s02 | 4 | | h02 | 4 | | u02 | 4 |
| s03 | 4 | | h03 | 4 | | u03 | 4 |
| s04 | 4 | | h04 | 4 | | u04 | 4 |
| s05 | 4 | | h05 | 4 | | u05 | 4 |
| s06 | 4 | | h06 | 4 | | | |
| s07 | 4 | | h07 | 4 | | | |
| s08 | 4 | | | | | | |

**Average 4.0 (was 2.95 at R6), none below 4.** Known small leftovers: force labels on s06 are fixed-size in `phys_free_body`; a dim crossfade frame in u05 (~10.7 s); some end tails ~2 s (h02, h03) because autofix stretches captions.

## R6 scorecard (2026-11-26)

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

## R6 result (all 20 rebuilt on the R1-R5 tools, 2026-11-26)

19 lessons rebuilt in four batches (s06 had been rebuilt earlier and only its notes were corrected), lint clean, cas-checked, MP4s re-exported, no Rust touched. Builders viewed their own sheets; the coordinator viewed 11 sheets (s02, s03, s04, s07, s08, h01, h04, h07, u01, u03, u05) and lowered s02, s03, s07, h01, h04, h07, u03 by 0.5 each and s06 by 0.5 (length). Scoring stays strict: small content, static holds and blank frames cost points. Previous round = "Phase 5d final result" above.

| level | pass before -> after | avg visual before -> after | workarounds before -> after |
|---|---|---|---|
| school (8) | 5 -> 5 | 2.81 -> 2.88 | 9 -> 15 |
| higher (7) | 5 -> 4 | 2.86 -> 2.79 | 9 -> 9 |
| university (5) | 4 -> 5 | 3.00 -> 3.30 | 3 -> 9 |
| **all (20)** | **14 -> 14 (70%)** | **2.88 -> 2.95** | **21 -> 33** |

Workaround counts rose because builders now count things the first round ignored (blank t=0 fix-ups, hidden duplicate labels, hand-made rects, `time_scale` on tools without `duration`); `_fade.mjs` and hand fades are gone except where a tool has no fade_out. Correctness gate 100%; quality gate (avg 3.5, all pass) not met: no topic reaches 4 and six are below 3.

### Per topic (previous round -> now, visual)

| id | before -> after | wa | length (s) | main remaining issue |
|---|---|---|---|---|
| s01 | 3.5 -> 3 | 3 | 24.9 | phys_kinematics has no duration (time_scale), title-only first frame, small cart beside graphs |
| s02 | 2.5 -> 2.5 | 2 | 23.1 | blank t=0, vertical drop via projectile -90, time_scale 4.2 crawl, 2 s static tail |
| s03 | 3 -> 2.5 | 2 | 28.4 | three separate recipe runs, 3 s static holds after each landing, thin 30 degree strip |
| s04 | 2 -> 2.5 | 1 | 28.2 | block now slides, but small, 4 s static rest part, blank t=0 |
| s05 | 3 -> 3 | 2 | 25.2 | recipe dropped (small blocks, dead coast); 3.7 s static setup, idle lanes |
| s06 | 2.5 -> 3 | 1 | 46.4 | slope and slide fixed; too long (two runs) |
| s07 | 3 -> 3 | 1 | 27.1 | recipe world too narrow, so built from phys_* columns; small balls, two idle columns |
| s08 | 3 -> 3 | 2 | 26.7 | blank t=0, 5 s uneventful approach, no fade_out on phys_collision |
| h01 | 3 -> 2.5 | 1 | 25.0 | angle 0 works, impact speed via hand text; plot only 70% wide, blank frame between runs |
| h02 | 2.5 -> 2.5 | 2 | 24.3 | slow approach (4.5 s motion in 23 s), small carts, KE lost only in caption |
| h03 | 2.5 -> 2.5 | 3 | 24.2 | 9 s crawl (collision at 55% of duration), arrows vanish, 3 s static tail |
| h04 | 3 -> 3 | 2 | 24.5 | tail fixed (10 s -> 1.3 s) but 5.5x slow crawl, small cart |
| h05 | 3 -> 3 | 0 | 28.8 | circle 26% of width, no live readout |
| h06 | 3 -> 3 | 0 | 28.8 | thin spring strip, no period marker, no energy bars |
| h07 | 3 -> 3 | 1 | 28.2 | lambda/A rulers added by hand, blank t=0, empty lower third |
| u01 | 3 -> 3 | 0 | 27.8 | pendulum fills upper 45% only, one caption for 15 s |
| u02 | 3 -> 3.5 | 0 | 29.2 | two spatial beats now visible; 2x slow, no envelope |
| u03 | 2.5 -> 3 | 2 | 29.7 | string exactly L = 3 m and fills frame; n=1 missing (phys_wave needs >= 1 wavelength), recipe still not fixed L |
| u04 | 3.5 -> 3.5 | 3 | 29.1 | shared scale and live T^2-a^3 plot; small first ellipse, 0.3 s empty switch |
| u05 | 3 -> 3.5 | 4 | 26.8 | live KE / -PE bars, 43 -> 27 s; -PE plotted because bars cannot go negative, blank t=0 |

### Remaining ranked gaps

1. Title-only or blank first frame remains whenever phys_world, phys_wave, phys_kinematics or phys_orbit are used directly (only recipes were fixed): about 14 of 20 lessons.
2. Tools without `duration`/`fade_out` still force `time_scale` and manual fades: phys_kinematics, phys_projectile, phys_orbit, phys_free_body; recipe minimum duration set by caption length (s03 holds, s06 46 s, h03/h02 crawls because the physical motion is only a fraction of `duration`).
3. Small content in wide frames: recipes have no size option (h05 circle 26% of width, h06 strip, u01, s07 recipe world, s08/h02 carts).
4. Chaining several recipe runs yields blank gaps and static holds (s03, h01, s08); no overlay of several runs in one picture and no per-object colour on phys_projectile.
5. Missing marks/readouts: period marker (h06), live result readouts (h01 impact speed by hand, h02 KE lost bar), negative values in phys_energy_bars (u05), recipe_standing_wave still 3 wavelengths wide, phys_wave needs world >= 1 wavelength (u03 n=1).
6. No constant-acceleration / vertical-drop primitive (s02 uses projectile at -90).
