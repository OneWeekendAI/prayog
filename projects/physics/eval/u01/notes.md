# u01 The large-angle pendulum
- Result: PASS (lint clean, all formulas CAS-checked, MP4 at exports/physics/eval/u01.mp4)
- Visual score: 3/5 (clear but plain)
- Duration: 33.4 s
- Workarounds (1): recipe periods raised to 10 to reach 25+ s (recipe has no duration control).
- Tool gaps: (minor) no side-by-side small-angle vs RK4 swing, so the 7.3% period difference is only stated in captions; (minor) recipe angle capped at 80 deg.
- Checks: T0 = 2 pi sqrt(L/g) = 2.006 s; E = m g L (1-cos a) = 4.905 J; T ~ T0(1+th0^2/16) = 2.144 vs RK4 2.153 (within 1%).
- Sheet: pendulum small in frame, large empty lower half; first frame empty; bars fine.
