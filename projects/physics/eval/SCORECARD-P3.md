# Phase 3 scorecard (l01-l12)

Scored by the coordinator from contact sheets viewed after the polish pass (3 plain, 4 good, 5 polished). All 12 lint clean, cas checks ok (builder run logs). Topic list: landingpage/docs/prayog/physics/EVAL-TOPICS-P3.md.

| Id | Topic | Score | Main flaws |
|---|---|---|---|
| l01 | Coulomb and field lines | 4 | frame 0 full, axes:false, A/B crossfade (no dark dip); static field per beat |
| l02 | Electric potential | 4 | map fills frame; +, - and dipole beats; small contour labels |
| l03 | Gauss's law | 4 | frame 0 full, S1 readouts swap out for S2; static tail |
| l04 | Charge in B | 4 | frame 0 full, bigger round circles, crossfades; B-doubled circle small, 1.4x circle touches header, helix at 3e5 m/s |
| l05 | Induction | 3.5 | wider (axes:false, rect 1220) but picture still ~1/3 height; dark dip at 25.8 s, static tail per run (tool clamps size) |
| l06 | RC and LC | 4 | picture ~70% of frame, no blank frame (crossfade), frame 0 full; V_C label sits under bar |
| l07 | Gas laws | 4 | rebuilt 2026-12-03: bigger box, fake axis and ground line removed, short captions; one fade dip at 22 s |
| l08 | PV cycle | 3.5 | area shaded and labelled; small plot |
| l09 | Lens and mirror | 3.5 | rebuilt 2026-12-03: 28 s, longer beats; one beat-change frame still near blank (clipped text) |
| l10 | Rolling | 3.5 | big incline and scoreboard; runs are sequential not a race; blank frames at 10.7 s and the tail |
| l11 | Banked curve | 3.5 | rebuilt: chained runs, no blank last frame, bigger car; mg label grazes caption in the 10 m/s run |
| l12 | Doppler | 3.5 | 1 s empty at beat changes; few rings in fast beats |

Average 3.63, min 3 (l07, l11), 10 of 12 >= 3.5; l01, l02, l03, l04, l06 at 4 (P5 lift of l01, l03, l04, l06; l05 stayed 3.5).
Tool gaps: lint UNITS lacks T, F, H, nC, uC, turns, kohm (builders used math labels); phys_field hides x axis to avoid the unlabelled-arrow lint, which turns off physics lint on that world; phys_rotation cannot run in parallel worlds; phys_doppler late fronts need per-front fade_out; lint is slow above ~250 wavefronts.
