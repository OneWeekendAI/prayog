# Phase 4 scorecard (m01-m10)

Scored by the coordinator from contact sheets viewed (3 plain, 4 good, 5 polished). All 10 lint clean after autofix, cas checks ok (run logs; every scene.json is from a full build). Topic list: landingpage/docs/prayog/physics/EVAL-TOPICS-P4.md.

| Id | Topic | Score | Main flaws |
|---|---|---|---|
| m01 | Coupled oscillators, normal modes | 3.5 | tool phys_coupled modes; dense readouts |
| m02 | Double pendulum chaos | 3.5 | two runs 0.001 rad apart; caption-driven numbers |
| m03 | Gauss and Laplace (V = kq/r) | 3.5 | field lines and potential map; blank frames at 13 s and 22 s between beats; contour labels small |
| m04 | Double slit | 3.0 | grey noisy first beat, dim second beat |
| m05 | EM wave, c = f x wavelength | 3.5 | live readout and wavelength arrow added; wave strip is a flat stripe map, about 40% of frame; saturated blocky red/cyan |
| m06 | RLC resonance | 3.5 | f0 = 503 Hz curves; plot small |
| m07 | Maxwell-Boltzmann | 4 | 300 K then 600 K; clear; no size control on phys_maxwell |
| m08 | Time dilation | 3.5 | 0.6c then 0.8c; spacetime size clamp 2.5 |
| m09 | Particle in a box | 3.5 | L doubled, then proton |
| m10 | Tunnelling | 3.5 | barrier width doubled |

Average 3.55, min 3, 9 of 10 >= 3.5. Phase 4 check (8 of 10 >= 3.5) met; target 4 reached once (m07).
Tool gaps: phys_maxwell no size control; phys_spacetime size clamp 2.5; phys_field contour labels overlap; no rlc mode; phys_wavefield lint/autofix is very slow above 40 x 20 cells and has no E/B vectors; phys_world `rect` is [x, y, w, h], not corners (m05 overflowed the frame until fixed); wavefield one wavelength shared by all sources.
