# Phase 2 scorecard (n01-n12)

Scored by the coordinator from viewed contact sheets (3 plain, 4 good, 5 polished). All 12 lint clean, cas checks ok (builder run logs).

| Id | Level | Topic | Score | Main flaws |
|---|---|---|---|---|
| n01 | 1 | Why do things fall | 4 | ball/labels bigger; readout and 3 markers; slow first 2 s |
| n02 | 1 | Shadows | 3.5 | fake axis gone, picture full width, shadow held; one blank frame at run change |
| n03 | 1 | States of matter | 4 | axes gone, box ~58% wide, big particles; lumpy lattice |
| n04 | 1 | Simple circuit | 4 | axes gone, circuit ~62% wide; stale "switch closes at 7 s" label, static tail |
| n05 | 2 | Refraction | 3.5 | wider picture but still short; blank frames at run changes |
| n06 | 2 | Plane mirror | 3.5 | rebuilt 2026-12-03 (3 angles, arcs, no axes, hold); blank beat at each run switch, caption touches mirror slab |
| n07 | 2 | Ohm's law | 4 | rebuilt: bulb brightens with V, big loop, no axes; caption close to ground line |
| n08 | 2 | Series/parallel | 4 | rebuilt 2026-12-03 (no axes, big loop, no dark gap); ground line close to the I label, plain beats |
| n09 | 2 | Pressure | 4 | rebuilt (wider tank, no axes, arrows grow with captions); small label text, tall empty top of tank |
| n10 | 2 | Buoyancy | 3.5 | rebuilt (big tank, drop 11 s -> 8 s); ~4 s near-static start, density labels touch blocks at t=0, static tail |
| n11 | 2 | Specific heat | 4 | rebuilt (no fake axis, graph clear of colour bar); box ~45% of frame, graph empty first 4 s |
| n12 | 2 | Lever | 3.5 | blank beat fixed (shorter captions, chained start), no axes; beam is a thin strip, static tail |

Average 3.67 (n08-n12 rebuilt 2026-12-03; was 3.58), min 3.5, 12 of 12 >= 3.5; 4 of 12 score 4 (n07, n08, n09, n11).
Tool gaps: phys_world cannot hide its x axis; phys_rays cannot hold shadow before fade_out; mirror arc labels overlap below ~40 deg; phys_circuit parallel labels need a tall loop; phys_fluid top-level buoyant_force reports the first block only.
