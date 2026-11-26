# h01 Projectile from a height
- Result: PASS (lint clean, CAS checks ok for 30 m and 10 m, MP4 exports/physics/eval/h01.mp4)
- Visual score: 3/5. Length: 29 s (2 x duration 14, fade_out).
- Remaining workarounds: 1 (angle 0.01 deg instead of 0). TOOL BUG: recipe_projectile_range still rejects angle 0 in this build (physics_recipes.rs:345 requires 0 < angle < 90).
- Top issues: impact speed (the key result) still never shown on screen; no cliff drawn, a dot at y=30; caption says Peak H after the ball already fell (order); blank t=0 frame.
