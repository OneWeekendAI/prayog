# h06 Mass on a spring (SHM)
- Result: PASS (lint clean, 4 CAS checks, MP4 exports/physics/eval/h06.mp4). Length 28.8 s.
- Visual score: 3/5 (was 3). Rebuild: amplitude 3 m (was 1 m) so the block and spring use ~65% of the world width instead of the left third; recipe_shm_spring with duration 28.
- Remaining workarounds: 0 (the larger amplitude is just an input).
- Top issues: spring/block strip still a thin band (world 224 px tall) above the x(t) graph; no period marker on x(t), no velocity arrow or energy bars; m label crosses the equilibrium line near x_eq; the graph's t axis (0-4.7 s) is the only live readout. Recipe geometry is fixed, so no fix without tool changes.
