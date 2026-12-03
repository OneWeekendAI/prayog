# Physics whole-ladder scorecard (Phase 5a)

Every topic re-run from its build.mjs with the current release binary (`node build.mjs`, full build). Build = exit 0, which requires lint clean after autofix and every cas check ok (correctness). Scores are the coordinator-accepted visual scores (3 plain, 4 good, 5 polished); Phase 0 scores are from SCORECARD.md. Rebuilt topics were scored by builders from viewed sheets; the coordinator re-viewed l07 (accepted 4) and m05 (lowered 4 to 3.5).

| Id | Phase | Level | Topic | Score | Rebuild | Seconds |
|---|---|---|---|---|---|---|
| s01 | P0 | 1-2 | Phase 0 lesson | 4.0 | ok | 14 |
| h01 | P0 | 2-3 | Phase 0 lesson | 4.0 | ok | 14 |
| u01 | P0 | 3-4 | Phase 0 lesson | 4.0 | ok | 16 |
| s02 | P0 | 1-2 | Phase 0 lesson | 4.0 | ok | 7 |
| h02 | P0 | 2-3 | Phase 0 lesson | 4.0 | ok | 16 |
| u02 | P0 | 3-4 | Phase 0 lesson | 4.0 | ok | 14 |
| s03 | P0 | 1-2 | Phase 0 lesson | 4.0 | ok | 9 |
| h03 | P0 | 2-3 | Phase 0 lesson | 4.0 | ok | 15 |
| u03 | P0 | 3-4 | Phase 0 lesson | 4.0 | ok | 21 |
| s04 | P0 | 1-2 | Phase 0 lesson | 4.0 | ok | 17 |
| h04 | P0 | 2-3 | Phase 0 lesson | 4.0 | ok | 11 |
| u04 | P0 | 3-4 | Phase 0 lesson | 4.0 | ok | 18 |
| s05 | P0 | 1-2 | Phase 0 lesson | 4.0 | ok | 16 |
| h05 | P0 | 2-3 | Phase 0 lesson | 4.0 | ok | 13 |
| u05 | P0 | 3-4 | Phase 0 lesson | 4.0 | ok | 14 |
| s06 | P0 | 1-2 | Phase 0 lesson | 4.0 | ok | 13 |
| h06 | P0 | 2-3 | Phase 0 lesson | 4.0 | ok | 18 |
| s07 | P0 | 1-2 | Phase 0 lesson | 4.0 | ok | 10 |
| h07 | P0 | 2-3 | Phase 0 lesson | 4.0 | ok | 21 |
| s08 | P0 | 1-2 | Phase 0 lesson | 4.0 | ok | 16 |
| n01 | P2 | 1 | Why do things fall | 4.0 | ok | 13 |
| n02 | P2 | 1 | Shadows | 3.5 | ok | 11 |
| n03 | P2 | 1 | States of matter | 4.0 | ok | 18 |
| n04 | P2 | 1 | Simple circuit | 4.0 | ok | 7 |
| n05 | P2 | 2 | Refraction | 3.5 | ok | 18 |
| n06 | P2 | 2 | Plane mirror | 3.5 | ok | 14 |
| n07 | P2 | 2 | Ohm's law | 4.0 | ok | 9 |
| n08 | P2 | 2 | Series/parallel | 4.0 | ok | 9 |
| n09 | P2 | 2 | Pressure | 4.0 | ok | 14 |
| n10 | P2 | 2 | Buoyancy | 3.5 | ok | 12 |
| n11 | P2 | 2 | Specific heat | 4.0 | ok | 32 |
| n12 | P2 | 2 | Lever | 3.5 | ok | 17 |
| l01 | P3 | 3 | Coulomb and field lines | 4.0 | ok | 50 |
| l02 | P3 | 3 | Electric potential | 4.0 | ok | 461 |
| l03 | P3 | 3 | Gauss's law | 4.0 | ok | 29 |
| l04 | P3 | 3 | Charge in B | 4.0 | ok | 34 |
| l05 | P3 | 3 | Induction | 3.5 | ok | 33 |
| l06 | P3 | 3 | RC and LC | 4.0 | ok | 27 |
| l07 | P3 | 3 | Gas laws | 4.0 | ok | 30 |
| l08 | P3 | 3 | PV cycle | 3.5 | ok | 27 |
| l09 | P3 | 3 | Lens and mirror | 3.5 | ok | 19 |
| l10 | P3 | 3 | Rolling | 3.5 | ok | 38 |
| l11 | P3 | 3 | Banked curve | 3.5 | ok | 26 |
| l12 | P3 | 3 | Doppler | 3.5 | ok | 106 |
| m01 | P4 | 4 | Coupled oscillators, normal modes | 3.5 | ok | 74 |
| m02 | P4 | 4 | Double pendulum chaos | 3.5 | ok | 733 |
| m03 | P4 | 4 | Gauss and Laplace (V = kq/r) | 3.5 | ok | 58 |
| m04 | P4 | 4 | Double slit | 3.5 | ok | 946 |
| m05 | P4 | 4 | EM wave, c = f x wavelength | 3.5 | ok | 559 |
| m06 | P4 | 4 | RLC resonance | 3.5 | ok | 18 |
| m07 | P4 | 4 | Maxwell-Boltzmann | 4.0 | ok | 43 |
| m08 | P4 | 4 | Time dilation | 3.5 | ok | 20 |
| m09 | P4 | 4 | Particle in a box | 4.0 | ok | 21 |
| m10 | P4 | 4 | Tunnelling | 4.0 | ok | 22 |
| resonance | P1 | 3 | Resonance (phys_solve) | 3.5 | ok | 24 |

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
