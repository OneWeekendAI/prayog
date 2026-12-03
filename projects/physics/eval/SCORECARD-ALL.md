# Physics whole-ladder scorecard (Phase 5a)

Every topic re-run from its build.mjs with the current release binary (`node build.mjs`, full build). Build = exit 0, which requires lint clean after autofix and every cas check ok (correctness). Scores are the coordinator-accepted visual scores (3 plain, 4 good, 5 polished); Phase 0 scores are from SCORECARD.md. Rebuilt topics were scored by builders from viewed sheets; the coordinator re-viewed l07 (accepted 4) and m05 (lowered 4 to 3.5).

| Id | Phase | Level | Topic | Score | Rebuild | Seconds | Independent | Biggest fix |
|---|---|---|---|---|---|---|---|---|
| s01 | P0 | 1-2 | Phase 0 lesson | 4.0 | ok | 14 | 3.5 | Enlarge the cart scene (two small graphs take half the frame; x-axis runs to 140 m, cart covers <80 m) |
| h01 | P0 | 2-3 | Phase 0 lesson | 4.0 | ok | 14 | 4.0 | Cut dead tail (3 static cells); scale bar tiny; 8 m label overlaps cliff ticks |
| u01 | P0 | 3-4 | Phase 0 lesson | 4.0 | ok | 16 | 4.0 | Add lag/phase marker; trim last second |
| s02 | P0 | 1-2 | Phase 0 lesson | 4.0 | ok | 7 | 3.5 | Bigger balls, smaller text block; Moon ball barely moves first 5 s; last 4 cells static |
| h02 | P0 | 2-3 | Phase 0 lesson | 4.0 | ok | 16 | 3.5 | Bigger cart picture; move p/KE bars off cramped edge; empty 5 s approach; static tail |
| u02 | P0 | 3-4 | Phase 0 lesson | 4.0 | ok | 14 | 4.0 | Beat arrow/f_beat collide with x label; component waves faint |
| s03 | P0 | 1-2 | Phase 0 lesson | 4.0 | ok | 9 | 3.5 | Show all three angle arcs from start; first 4.5 s slow solo run; scale bar and axis labels tiny |
| h03 | P0 | 2-3 | Phase 0 lesson | 4.0 | ok | 15 | 3.0 | Right half empty; collision only at ~5 s; enlarge carts and bars |
| u03 | P0 | 3-4 | Phase 0 lesson | 4.0 | ok | 21 | 4.0 | Last cell no caption; thin standing wave |
| s04 | P0 | 1-2 | Phase 0 lesson | 4.0 | ok | 17 | 3.0 | Force diagram fills only left 60%; F_net=0 label overlaps N arrow; static end |
| h04 | P0 | 2-3 | Phase 0 lesson | 4.0 | ok | 11 | 3.5 | Frame 0 bare cart, no bars; 3-4 static end cells |
| u04 | P0 | 3-4 | Phase 0 lesson | 4.0 | ok | 18 | 3.5 | Frame 0 no labels; blank cell at 14.6 s; T^2 labels overlap points |
| s05 | P0 | 1-2 | Phase 0 lesson | 4.0 | ok | 16 | 3.5 | Enlarge the three blocks, cut 3 s idle start; readout column too wide |
| h05 | P0 | 2-3 | Phase 0 lesson | 4.0 | ok | 13 | 4.0 | Last 2 cells static, labels gone; v label overlaps ball |
| u05 | P0 | 3-4 | Phase 0 lesson | 4.0 | ok | 14 | 3.5 | Near-black transition at 10.7 s; frame 0 no bars; KE/PE text tight under bars |
| s06 | P0 | 1-2 | Phase 0 lesson | 4.0 | ok | 13 | 3.5 | mg sin/mg cos labels overlap slope edge and mg label; last 2 cells static |
| h06 | P0 | 2-3 | Phase 0 lesson | 4.0 | ok | 18 | 4.0 | Spring/mass ~35% of frame height; last 3 cells near static |
| s07 | P0 | 1-2 | Phase 0 lesson | 4.0 | ok | 10 | 4.0 | Ball small in wide empty scene; bar chart has no key; last 2 cells static |
| h07 | P0 | 2-3 | Phase 0 lesson | 4.0 | ok | 21 | 4.0 | Particle dot tiny, overlaps A arrow |
| s08 | P0 | 1-2 | Phase 0 lesson | 4.0 | ok | 16 | 3.5 | Cut 6 s cart approach; p and KE bars tiny; last 5 cells static |
| n01 | P2 | 1 | Why do things fall | 4.0 | ok | 13 | 3.0 | Scene under half the frame; ball tiny; add live velocity/distance markers |
| n02 | P2 | 1 | Shadows | 3.5 | ok | 11 | 3.5 | t=11.4 blank except title; diagram small and left-weighted |
| n03 | P2 | 1 | States of matter | 4.0 | ok | 18 | 4.0 | Hard cut solid-liquid-gas; add speed/KE gauge; trim static gas tail |
| n04 | P2 | 1 | Simple circuit | 4.0 | ok | 7 | 3.0 | Circuit small; first 7 s static with switch open; last 6 cells identical |
| n05 | P2 | 2 | Refraction | 3.5 | ok | 18 | 3.0 | Blank/half-drawn frames between phases; labels truncated; crossfade phases |
| n06 | P2 | 2 | Plane mirror | 3.5 | ok | 14 | 3.5 | Phase changes blank ray/image labels; 3 static end cells |
| n07 | P2 | 2 | Ohm's law | 4.0 | ok | 9 | 3.5 | Circuit ~45% of frame; labels cut mid-transition |
| n08 | P2 | 2 | Series/parallel | 4.0 | ok | 9 | 3.5 | Circuit small; series phase static 11 s; labels truncated at t=12.7 |
| n09 | P2 | 2 | Pressure | 4.0 | ok | 14 | 4.0 | Last 9 cells static; caption collides with formula under tank |
| n10 | P2 | 2 | Buoyancy | 3.5 | ok | 12 | 3.5 | Blocks never visibly float/sink with arrows; density labels collide with block tops; 10 static end cells |
| n11 | P2 | 2 | Specific heat | 4.0 | ok | 32 | 3.0 | Specific-heat graph thin on empty axis; particle box small; add comparison readout |
| n12 | P2 | 2 | Lever | 3.5 | ok | 17 | 3.0 | Lever only upper strip; scale up; static tail from 25 s |
| l01 | P3 | 3 | Coulomb and field lines | 4.0 | ok | 50 | 3.5 | Side text cramped; last 7 cells static |
| l02 | P3 | 3 | Electric potential | 4.0 | ok | 461 | 3.0 | Frame 0 blank; E/V text tiny; last 5 cells static |
| l03 | P3 | 3 | Gauss's law | 4.0 | ok | 29 | 3.5 | Last 8 cells static; animate Gaussian radius with flux readout |
| l04 | P3 | 3 | Charge in B | 4.0 | ok | 34 | 3.5 | T/pitch text overlaps circle; static helix tail |
| l05 | P3 | 3 | Induction | 3.5 | ok | 33 | 3.0 | Graph labels overlap loop; plot small; t=25.8 mid-fade blur |
| l06 | P3 | 3 | RC and LC | 4.0 | ok | 27 | 3.5 | Cramped title/readouts; static last 3 cells |
| l07 | P3 | 3 | Gas laws | 4.0 | ok | 30 | 4.0 | P-V plot small vs cylinder; static Gay-Lussac tail |
| l08 | P3 | 3 | PV cycle | 3.5 | ok | 27 | 3.5 | P-V plot small, x label clipped; final readout shows "P = ? kPa" bug |
| l09 | P3 | 3 | Lens and mirror | 3.5 | ok | 19 | 3.5 | Mirror ray labels clutter; optics small; real-image label overlaps ray crossing |
| l10 | P3 | 3 | Rolling | 3.5 | ok | 38 | 3.0 | Dead tail; bodies never race side by side |
| l11 | P3 | 3 | Banked curve | 3.5 | ok | 26 | 4.0 | Incline small in lower half; static tail |
| l12 | P3 | 3 | Doppler | 3.5 | ok | 106 | 3.5 | f' readouts tiny and late (t=3); blank cell 13 and t=23.9 transition |
| m01 | P4 | 4 | Coupled oscillators, normal modes | 3.5 | ok | 74 | 3.5 | Oscillator strip and graphs <50% of frame; last cell blank |
| m02 | P4 | 4 | Double pendulum chaos | 3.5 | ok | 733 | 3.0 | Pendulum tiny; stray glyphs right of graph; empty final cell |
| m03 | P4 | 4 | Gauss and Laplace (V = kq/r) | 3.5 | ok | 58 | 3.0 | Last cell empty; weak E and +1 nC labels; show Gauss surface live |
| m04 | P4 | 4 | Double slit | 3.5 | ok | 946 | 2.5 | Pixelated blocky field, no readable fringes; caption overlaps picture |
| m05 | P4 | 4 | EM wave, c = f x wavelength | 3.5 | ok | 559 | 3.5 | Plain striped band; add moving crest or E/B arrows |
| m06 | P4 | 4 | RLC resonance | 3.5 | ok | 18 | 3.5 | RLC circuit small; no Q/bandwidth legend; cells 15-16 empty axes |
| m07 | P4 | 4 | Maxwell-Boltzmann | 4.0 | ok | 43 | 3.5 | Near-black fade between 300 K and 600 K; histogram static; make particles drive live histogram |
| m08 | P4 | 4 | Time dilation | 3.5 | ok | 20 | 3.0 | Picture <50% of frame; t=18.38 cut shows garbled text; enlarge spacetime diagram |
| m09 | P4 | 4 | Particle in a box | 4.0 | ok | 21 | 3.5 | t=10.99 cell empty; wavefunctions static; fade across L change and animate |
| m10 | P4 | 4 | Tunnelling | 4.0 | ok | 22 | 3.5 | T value small; t=12 and t=21 near-blank; show T and kappa large near barrier |
| resonance | P1 | 3 | Resonance (phys_solve) | 3.5 | ok | 24 | 4.0 | Frame 0 title-only; oscillator tiny strip; x(m) labels collide |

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
