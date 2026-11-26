# u01 The large-angle pendulum
- Result: PASS (lint clean, CAS checks ok, MP4 at exports/physics/eval/u01.mp4)
- Visual score: 3/5 (clear, energy bars work, plain)
- Duration: 31.2 s
- Workarounds (0): recipe `duration: 30` replaces the old periods trick.
- Top issues: pendulum small in frame with empty lower half; blank frame at t=0; last ~3 s the bob rests static at release; small-angle vs RK4 difference only in captions.
- Checks: T0 = 2.006 s; E = 4.905 J; T ~ T0(1+th0^2/16) = 2.144 vs RK4 2.153 (within 1%).
