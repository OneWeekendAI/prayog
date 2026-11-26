# u04 Kepler's laws
- Result: PASS (lint clean, CAS checks ok, MP4 exported)
- Visual score: 3.5/5 (visible planet, speed arrow, perihelion/aphelion speeds, wedges, motion to the end)
- Duration: 32.1 s
- Workarounds (1): GM=4pi^2 passed explicitly; no helper, duration/fade_out used.
- Top issues: both orbits drawn at the same on-screen size so a=3 looks like a=2; no T^2 vs a^3 plot; wedges appear static; blank t=0; perihelion label clipped at first frame.
- Checks: T^2 = 4pi^2 a^3/GM for a=2,3; T^2/a^3 = 1; energy drift ok.
