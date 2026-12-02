# Phase 2 scorecard (n01-n12)

Scored by the coordinator from viewed contact sheets (3 plain, 4 good, 5 polished). All 12 lint clean, cas checks ok (builder run logs).

| Id | Level | Topic | Score | Main flaws |
|---|---|---|---|---|
| n01 | 1 | Why do things fall | 3.5 | small world, left-heavy, small labels |
| n02 | 1 | Shadows | 3.5 | shadow only at end of each run, much empty space |
| n03 | 1 | States of matter | 3.5 | lumpy solid lattice, fake x axis |
| n04 | 1 | Simple circuit | 3.5 | fake x axis, small "switch closes" label |
| n05 | 2 | Refraction | 3.5 | small rays, dark gaps between runs |
| n06 | 2 | Plane mirror | 3 | dark gaps between runs, no angle arcs, small |
| n07 | 2 | Ohm's law | 3 | almost static between beats, fake x axis |
| n08 | 2 | Series/parallel | 3.5 | cramped parallel layout |
| n09 | 2 | Pressure | 3.5 | small tank, dense footer text |
| n10 | 2 | Buoyancy | 3.5 | 8 s idle start, labels late |
| n11 | 2 | Specific heat | 3.5 | small particle box, graph is the good part |
| n12 | 2 | Lever | 3.5 | near-blank beat at 15.5 s, static tail |

Average 3.42, min 3, 10 of 12 >= 3.5. Phase 2 check (10 of 12 >= 3.5, none < 3) met, barely; target 4 not reached.
Tool gaps: phys_world cannot hide its x axis; phys_rays cannot hold shadow before fade_out; mirror arc labels overlap below ~40 deg; phys_circuit parallel labels need a tall loop; phys_fluid top-level buoyant_force reports the first block only.
