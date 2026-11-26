# u01 The large-angle pendulum
- Result: PASS (lint clean, 3 CAS checks ok, MP4 exports/physics/eval/u01.mp4). Length 27.8 s.
- Visual score: 3/5 (was 3). Setup visible at t=0, bob swings to the end (tail ~1.2 s), live KE/PE/total bars.
- Remaining workarounds: 0 (recipe_pendulum_period with periods 8 + duration 27, recipe captions; the old captions:false and custom captions dropped; time scale factor 1.03).
- Top issues: pendulum and bars fill only the upper ~45% of the frame, lower half empty; one caption repeats for the last 15 s; 8 identical swings, no small-angle ghost or period marker to show the 7% difference visually; bob small.
- Checks: T0 = 2.006 s; E = 4.905 J; T ~ T0(1+th0^2/16) = 2.144 vs RK4 2.153 (within 1%).
