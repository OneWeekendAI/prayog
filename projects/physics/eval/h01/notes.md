# h01 Projectile from a height
- Result: PASS (lint clean, CAS checks ok for 30 m and 10 m incl. angle 0 exactly, MP4 exports/physics/eval/h01.mp4)
- Visual score: 2.5/5 (was 3; coordinator lowered from 3: plot fills left 70% only, fully blank frame at the hand-over, tiny ball, no cliff drawn). Length: 25 s (2 x duration 12, fade_out on the first).
- Remaining workarounds: 1 (impact speed is a hand-placed text_add at a fixed canvas position, because the recipe's captions do not mention impact speed). Dropped: angle 0.01 hack.
- Top issues: world uses only the left ~70% of the frame (empty right third); no cliff drawn, just a dot at height H; about 0.5 s near-blank at the hand-over between the two runs; first-run tail ~2 s after landing (impact text fills it).
