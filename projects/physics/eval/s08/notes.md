# s08 Momentum and an elastic collision
- Result: PASS (lint clean, 12 CAS checks ok, MP4 exports/physics/eval/s08.mp4)
- Visual score: 3/5 (was 3). Length: 26.7 s (two phys_collision runs, `duration` 10.5 s each, size 2).
- Remaining workarounds: 2 (phys_collision has no fade_out, so each run fades its created ids by hand; own captions + title since phys_collision is not a recipe). No time_scale hacks.
- Top issues: blank frame at t=0 (phys_collision/world reveal not zero-length, only the title shows); carts only ~2x bigger, still a lot of empty space above them; ~5 s approach with little change before impact; post-hit stretch is carts drifting apart with static bars; velocity arrow numbers not shown (only vA/vB labels).
