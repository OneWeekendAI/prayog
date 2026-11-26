# h03 Coefficient of restitution
- Result: PASS (lint clean, 3 CAS checks, MP4 exports/physics/eval/h03.mp4). Length 24.6 s.
- Visual score: 2.5/5 (rebuild).
- Remaining workarounds: 3 (phys_collision has no duration so time_scale 5.2; x_max 14 plus manual world rect and bars_rect, else tool refuses 12-13 or bars/world labels overlap; CAS var named r). No new option applies.
- Top issues: first ~8 s is a slow crawl of A toward B; carts small; vA/vB arrows vanish after t=19 s (4-5 s of near-static tail); bars unlabelled units; blank t=0 frame.
- Tool gap: phys_collision lacks duration/fade_out and default world vs bars layout overlaps.
