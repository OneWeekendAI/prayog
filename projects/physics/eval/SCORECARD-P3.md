# Phase 3 scorecard (l01-l12)

Scored by the coordinator from contact sheets viewed after the polish pass (3 plain, 4 good, 5 polished). All 12 lint clean, cas checks ok (builder run logs). Topic list: landingpage/docs/prayog/physics/EVAL-TOPICS-P3.md.

| Id | Topic | Score | Main flaws |
|---|---|---|---|
| l01 | Coulomb and field lines | 3.5 | frame 0 only title; right panel text dense |
| l02 | Electric potential | 4 | map fills frame; +, - and dipole beats; small contour labels |
| l03 | Gauss's law | 3.5 | clear spheres S1/S2; stacked readouts dense |
| l04 | Charge in B | 3.5 | speed x1.4 not x2 so helix fits; short dark gaps |
| l05 | Induction | 3.5 | picture ~1/3 of frame; static tail per run |
| l06 | RC and LC | 3.5 | picture ~45%; blank frame at 21.7 s |
| l07 | Gas laws | 3 | fake negative x axis on the box; small; dark gap at 22 s |
| l08 | PV cycle | 3.5 | area shaded and labelled; small plot |
| l09 | Lens and mirror | 3.5 | 25 s (under the 30 s aim); blank frame at 8.7 s |
| l10 | Rolling | 3.5 | big incline and scoreboard; runs are sequential not a race; blank frames at 10.7 s and the tail |
| l11 | Banked curve | 3 | F_net label overlaps the car; glitch frame at 22.8 s; blank last frame |
| l12 | Doppler | 3.5 | 1 s empty at beat changes; few rings in fast beats |

Average 3.46, min 3, 10 of 12 >= 3.5. Phase 3 check met exactly at the threshold; target 4 reached once (l02).
Tool gaps: lint UNITS lacks T, F, H, nC, uC, turns, kohm (builders used math labels); phys_field hides x axis to avoid the unlabelled-arrow lint, which turns off physics lint on that world; phys_rotation cannot run in parallel worlds; phys_doppler late fronts need per-front fade_out; lint is slow above ~250 wavefronts.
