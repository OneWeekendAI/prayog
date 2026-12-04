# Phase 4 scorecard (m01-m10)

Scored by the coordinator from contact sheets viewed (3 plain, 4 good, 5 polished). All 10 lint clean after autofix, cas checks ok (run logs; every scene.json is from a full build). Topic list: landingpage/docs/prayog/physics/EVAL-TOPICS-P4.md.

| Id | Topic | Score | Main flaws |
|---|---|---|---|
| m01 | Coupled oscillators, normal modes | 3.5 | P5 rebuild (size 2.1, gaps tightened, lint clean) still 3.5: pictures about 2/3 width, 4-line readout, graph tail ghosts at right edge |
| m02 | Double pendulum chaos | 3.5 | P5 rebuild (size 2.1, gaps tightened, lint clean) still 3.5: pendulum small, graph ghost slivers at right edge, short fade dip between beats |
| m03 | Gauss and Laplace (V = kq/r) | 3.5 | P5: picture fills frame, blank beats now only a brief fade dip; caption touches picture bottom; potential cells blocky, no contour labels, plain |
| m04 | Double slit | 3.5 | P5: full-width picture, no blank frames, wavelength 1.4 on 40x20 grid (no aliasing noise); still blocky/grey first beat, dim fringe beat, caption over picture |
| m05 | EM wave, c = f x wavelength | 4 | strip now 95% of width, softer colours (gain 0.75), axes:false; still a plane-wave stripe pattern, no wave drawn on top |
| m06 | RLC resonance | 3.5 | resonance plot now fills ~85% of frame (was small); LC first beat still small (size 2 capped), f0 label touches the vline |
| m07 | Maxwell-Boltzmann | 4 | 300 K then 600 K; clear; no size control on phys_maxwell |
| m08 | Time dilation | 3.5 | size 4 + axes:false rebuilt; diagram ~65% of frame height but only ~40% of width, right half is readout text; dark dip at beat change |
| m09 | Particle in a box | 4 | size [15.2, 7.2]: well fills ~75% of frame, clear levels and waves; blank frame at beat change; plain colour |
| m10 | Tunnelling | 4 | size [15.2, 7.2]: wave and barrier span ~70% of width; clear; plain colour, small side labels |

Average 3.7, min 3.5, 10 of 10 >= 3.5 (m04 lifted 3.0 to 3.5 in phys-p5); 4 at 4 or more (m05-m10 rebuilt in phys-p5). Phase 4 check (8 of 10 >= 3.5) met; target 4 reached on m05, m07, m09, m10.
Tool gaps: phys_maxwell no size control; phys_quantum size scale max 2.5 (use [w, h] world units); phys_field contour labels overlap; no rlc mode; phys_wavefield lint/autofix is very slow above 40 x 20 cells and has no E/B vectors; phys_world `rect` is [x, y, w, h], not corners (m05 overflowed the frame until fixed); wavefield one wavelength shared by all sources.
