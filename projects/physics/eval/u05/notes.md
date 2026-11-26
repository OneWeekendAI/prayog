# u05 Orbital energy and circular orbit speed
- Result: PASS (lint clean, 16 CAS checks pass, MP4 exports/physics/eval/u05.mp4)
- Visual score: 3.5/5 (was 3; sheet viewed: circle and ellipse with the same a play side by side around one Sun in different colours, live KE / -PE bars and numeric readouts, perihelion/aphelion speeds, velocity arrows)
- Length: 26.8 s (was 43.1 s); one scene, no chained runs, no dead tail
- Remaining workarounds (4): (1) phys_energy_bars cannot draw negative PE, so the bar shows -PE (relabelled via object_set); (2) second orbit's duplicate Sun, Sun label, info line and v label hidden with opacity 0; (3) perihelion/aphelion label size set to 18 by object_set to fit beside the bars; (4) phys_orbit has no `duration`, so pacing uses orbits=5 and time_scale (5 s per orbit).
- Top issues: t=0.00 frame is blank (orbit parts fade in from 0); orbit uses only about half the frame height; labels small; five orbits are repetitive; the circle's velocity arrow has no label.
- Checks: v=sqrt(GM/r)=4.44; E=-9.87; v_p=8.89, v_a=2.22; r_p v_p = r_a v_a; equal periods 2.83 s.
