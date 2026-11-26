# u04 Kepler's laws
- Result: PASS (lint clean, CAS checks ok, MP4 exported)
- Visual score: 3/5 (ellipse, Sun at focus, three coloured equal-area wedges; plain)
- Duration: 37.3 s
- Workarounds (2): second recipe call (a=3) to show T^2 vs a^3, with scene_summary prefix fade-out of the first; GM=4pi^2 passed explicitly.
- Tool gaps: (major) the orbiting planet marker is not visible in the contact-sheet frames, only the growing trail (dot appears only in the fade frame); (major) no T^2 vs a^3 plot/table, and both orbits are drawn at the same on-screen size so a=3 looks equal to a=2; (minor) wedges appear as static sectors, no sweep animation; no perihelion/aphelion labels.
- Checks: T^2 = 4pi^2 a^3/GM for a=2 and a=3 (T = 2.828, 5.196 s); T^2/a^3 = 1; wedge areas equal to 0.1%; energy drift 1e-12.
