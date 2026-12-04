# Physics whole-ladder scorecard (Phase 5a)

Every topic re-run from its build.mjs with the current release binary (`node build.mjs`, full build). Build = exit 0, which requires lint clean after autofix and every cas check ok (correctness). Scores are the coordinator-accepted visual scores (3 plain, 4 good, 5 polished); Phase 0 scores are from SCORECARD.md. Rebuilt topics were scored by builders from viewed sheets; the coordinator re-viewed l07 (accepted 4) and m05 (lowered 4 to 3.5).

| Id | Phase | Level | Topic | Score | Rebuild | Seconds | Independent | Biggest fix | Independent after lift |
|---|---|---|---|---|---|---|---|---|---|
| s01 | P0 | 1-2 | Phase 0 lesson | 4.0 | ok | 14 | 3.5 | Enlarge the cart scene (two small graphs take half the frame; x-axis runs to 140 m, cart covers <80 m) | 3.0 |
| h01 | P0 | 2-3 | Phase 0 lesson | 4.0 | ok | 14 | 4.0 | Cut dead tail (3 static cells); scale bar tiny; 8 m label overlaps cliff ticks | 4.0 |
| u01 | P0 | 3-4 | Phase 0 lesson | 4.0 | ok | 16 | 4.0 | Add lag/phase marker; trim last second | 4.0 |
| s02 | P0 | 1-2 | Phase 0 lesson | 4.0 | ok | 7 | 3.5 | Bigger balls, smaller text block; Moon ball barely moves first 5 s; last 4 cells static | 3.5 |
| h02 | P0 | 2-3 | Phase 0 lesson | 4.0 | ok | 16 | 3.5 | Bigger cart picture; move p/KE bars off cramped edge; empty 5 s approach; static tail | 3.5 |
| u02 | P0 | 3-4 | Phase 0 lesson | 4.0 | ok | 14 | 4.0 | Beat arrow/f_beat collide with x label; component waves faint | 4.0 |
| s03 | P0 | 1-2 | Phase 0 lesson | 4.0 | ok | 9 | 3.5 | Show all three angle arcs from start; first 4.5 s slow solo run; scale bar and axis labels tiny | 3.5 |
| h03 | P0 | 2-3 | Phase 0 lesson | 4.0 | ok | 15 | 3.0 | Right half empty; collision only at ~5 s; enlarge carts and bars | 3.5 |
| u03 | P0 | 3-4 | Phase 0 lesson | 4.0 | ok | 21 | 4.0 | Last cell no caption; thin standing wave | 4.0 |
| s04 | P0 | 1-2 | Phase 0 lesson | 4.0 | ok | 17 | 3.0 | Force diagram fills only left 60%; F_net=0 label overlaps N arrow; static end | 3.0 |
| h04 | P0 | 2-3 | Phase 0 lesson | 4.0 | ok | 11 | 3.5 | Frame 0 bare cart, no bars; 3-4 static end cells | 4.0 |
| u04 | P0 | 3-4 | Phase 0 lesson | 4.0 | ok | 18 | 3.5 | Frame 0 no labels; blank cell at 14.6 s; T^2 labels overlap points | 3.5 |
| s05 | P0 | 1-2 | Phase 0 lesson | 4.0 | ok | 16 | 3.5 | Enlarge the three blocks, cut 3 s idle start; readout column too wide | 3.0 |
| h05 | P0 | 2-3 | Phase 0 lesson | 4.0 | ok | 13 | 4.0 | Last 2 cells static, labels gone; v label overlaps ball | 4.0 |
| u05 | P0 | 3-4 | Phase 0 lesson | 4.0 | ok | 14 | 3.5 | Near-black transition at 10.7 s; frame 0 no bars; KE/PE text tight under bars | 3.5 |
| s06 | P0 | 1-2 | Phase 0 lesson | 4.0 | ok | 13 | 3.5 | mg sin/mg cos labels overlap slope edge and mg label; last 2 cells static | 3.5 |
| h06 | P0 | 2-3 | Phase 0 lesson | 4.0 | ok | 18 | 4.0 | Spring/mass ~35% of frame height; last 3 cells near static | 4.0 |
| s07 | P0 | 1-2 | Phase 0 lesson | 4.0 | ok | 10 | 4.0 | Ball small in wide empty scene; bar chart has no key; last 2 cells static | 4.0 |
| h07 | P0 | 2-3 | Phase 0 lesson | 4.0 | ok | 21 | 4.0 | Particle dot tiny, overlaps A arrow | 4.0 |
| s08 | P0 | 1-2 | Phase 0 lesson | 4.0 | ok | 16 | 3.5 | Cut 6 s cart approach; p and KE bars tiny; last 5 cells static | 3.5 |
| n01 | P2 | 1 | Why do things fall | 4.0 | ok | 13 | 3.0 | Scene under half the frame; ball tiny; add live velocity/distance markers | 3.5 |
| n02 | P2 | 1 | Shadows | 3.5 | ok | 11 | 3.5 | t=11.4 blank except title; diagram small and left-weighted | 3.5 |
| n03 | P2 | 1 | States of matter | 4.0 | ok | 18 | 4.0 | Hard cut solid-liquid-gas; add speed/KE gauge; trim static gas tail | 4.0 |
| n04 | P2 | 1 | Simple circuit | 4.0 | ok | 7 | 3.0 | Circuit small; first 7 s static with switch open; last 6 cells identical | 3.5 |
| n05 | P2 | 2 | Refraction | 3.5 | ok | 18 | 3.0 | Blank/half-drawn frames between phases; labels truncated; crossfade phases | 3.0 |
| n06 | P2 | 2 | Plane mirror | 3.5 | ok | 14 | 3.5 | Phase changes blank ray/image labels; 3 static end cells | 3.5 |
| n07 | P2 | 2 | Ohm's law | 4.0 | ok | 9 | 3.5 | Circuit ~45% of frame; labels cut mid-transition | 3.5 |
| n08 | P2 | 2 | Series/parallel | 4.0 | ok | 9 | 3.5 | Circuit small; series phase static 11 s; labels truncated at t=12.7 | 3.5 |
| n09 | P2 | 2 | Pressure | 4.0 | ok | 14 | 4.0 | Last 9 cells static; caption collides with formula under tank | 4.0 |
| n10 | P2 | 2 | Buoyancy | 3.5 | ok | 12 | 3.5 | Blocks never visibly float/sink with arrows; density labels collide with block tops; 10 static end cells | 3.0 |
| n11 | P2 | 2 | Specific heat | 4.0 | ok | 32 | 3.0 | Specific-heat graph thin on empty axis; particle box small; add comparison readout | 3.5 |
| n12 | P2 | 2 | Lever | 3.5 | ok | 17 | 3.0 | Lever only upper strip; scale up; static tail from 25 s | 3.5 |
| l01 | P3 | 3 | Coulomb and field lines | 4.0 | ok | 50 | 3.5 | Side text cramped; last 7 cells static | 3.5 |
| l02 | P3 | 3 | Electric potential | 4.0 | ok | 461 | 3.0 | Frame 0 blank; E/V text tiny; last 5 cells static | 3.5 |
| l03 | P3 | 3 | Gauss's law | 4.0 | ok | 29 | 3.5 | Last 8 cells static; animate Gaussian radius with flux readout | 4.0 |
| l04 | P3 | 3 | Charge in B | 4.0 | ok | 34 | 3.5 | T/pitch text overlaps circle; static helix tail | 3.5 |
| l05 | P3 | 3 | Induction | 3.5 | ok | 33 | 3.0 | Graph labels overlap loop; plot small; t=25.8 mid-fade blur | 3.5 |
| l06 | P3 | 3 | RC and LC | 4.0 | ok | 27 | 3.5 | Cramped title/readouts; static last 3 cells | 3.5 |
| l07 | P3 | 3 | Gas laws | 4.0 | ok | 30 | 4.0 | P-V plot small vs cylinder; static Gay-Lussac tail | 4.0 |
| l08 | P3 | 3 | PV cycle | 3.5 | ok | 27 | 3.5 | P-V plot small, x label clipped; final readout shows "P = ? kPa" bug | 4.0 |
| l09 | P3 | 3 | Lens and mirror | 3.5 | ok | 19 | 3.5 | Mirror ray labels clutter; optics small; real-image label overlaps ray crossing | 3.5 |
| l10 | P3 | 3 | Rolling | 3.5 | ok | 38 | 3.0 | Dead tail; bodies never race side by side | 3.5 (coordinator, not independent) |
| l11 | P3 | 3 | Banked curve | 3.5 | ok | 26 | 4.0 | Incline small in lower half; static tail | 4.0 |
| l12 | P3 | 3 | Doppler | 3.5 | ok | 106 | 3.5 | f' readouts tiny and late (t=3); blank cell 13 and t=23.9 transition | 3.5 |
| m01 | P4 | 4 | Coupled oscillators, normal modes | 3.5 | ok | 74 | 3.5 | Oscillator strip and graphs <50% of frame; last cell blank | 3.5 |
| m02 | P4 | 4 | Double pendulum chaos | 3.5 | ok | 733 | 3.0 | Pendulum tiny; stray glyphs right of graph; empty final cell | 3.0 |
| m03 | P4 | 4 | Gauss and Laplace (V = kq/r) | 3.5 | ok | 58 | 3.0 | Last cell empty; weak E and +1 nC labels; show Gauss surface live | 3.5 |
| m04 | P4 | 4 | Double slit | 3.5 | ok | 946 | 2.5 | Pixelated blocky field, no readable fringes; caption overlaps picture | 3.5 |
| m05 | P4 | 4 | EM wave, c = f x wavelength | 3.5 | ok | 559 | 3.5 | Plain striped band; add moving crest or E/B arrows | 3.5 |
| m06 | P4 | 4 | RLC resonance | 3.5 | ok | 18 | 3.5 | RLC circuit small; no Q/bandwidth legend; cells 15-16 empty axes | 4.0 |
| m07 | P4 | 4 | Maxwell-Boltzmann | 4.0 | ok | 43 | 3.5 | Near-black fade between 300 K and 600 K; histogram static; make particles drive live histogram | 3.5 |
| m08 | P4 | 4 | Time dilation | 3.5 | ok | 20 | 3.0 | Picture <50% of frame; t=18.38 cut shows garbled text; enlarge spacetime diagram | 3.0 |
| m09 | P4 | 4 | Particle in a box | 4.0 | ok | 21 | 3.5 | t=10.99 cell empty; wavefunctions static; fade across L change and animate | 3.5 |
| m10 | P4 | 4 | Tunnelling | 4.0 | ok | 22 | 3.5 | T value small; t=12 and t=21 near-blank; show T and kappa large near barrier | 3.5 |
| resonance | P1 | 3 | Resonance (phys_solve) | 3.5 | ok | 24 | 4.0 | Frame 0 title-only; oscillator tiny strip; x(m) labels collide | 4.0 |

## Averages by phase

| Phase | Topics | Avg | Min |
|---|---|---|---|
| P0 | 20 | 4.00 | 4.0 |
| P2 | 12 | 3.79 | 3.5 |
| P3 | 12 | 3.75 | 3.5 |
| P4 | 10 | 3.65 | 3.5 |
| P1 | 1 | 3.50 | 3.5 |
| all | 55 | 3.83 | 3.5 |

## Averages by level (ladder level of the topic)

- Level 1: 4 topics, avg 3.88
- Level 1-2: 8 topics, avg 4.00
- Level 2: 8 topics, avg 3.75
- Level 2-3: 7 topics, avg 4.00
- Level 3: 13 topics, avg 3.73
- Level 3-4: 5 topics, avg 4.00
- Level 4: 10 topics, avg 3.65

Rebuild failures or not run: none
Topics under 3.5: none

## Polish round (independent, strict scorers)

Before lift: avg 3.48, 13 of 55 at >= 4. After lift (latest independent score per topic; scorers differ by up to 0.5 on the same sheet): avg 3.59, 17 of 55 at >= 4. Common remaining complaints: static final cells (autofix adds ~1 s padding), blank cross-fade cells at phase changes, picture under 50% of frame for tool-capped sizes (phys_induction, phys_maxwell, phys_wavefield).
