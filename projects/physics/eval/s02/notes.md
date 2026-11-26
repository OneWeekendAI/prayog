# s02 Free fall
- Result: PASS (lint clean, 6 CAS checks ok at tol 5e-3, MP4 exports/physics/eval/s02.mp4). Rebuilt: same 19.6 m drop on Earth (g 9.81) and Moon (g 1.62) side by side in a wide world, live t/v/s readouts, cyan v arrows (phys_vector attached to the ball).
- Visual score: 2.5/5 (was 2.5; coordinator lowered from 3: blank t=0, Moon fall crawls, 3 s static tail). Clear and uses width, live readouts per ball; but world is ~60% of the frame, balls/arrows smallish, first frame blank.
- Length: 23.1 s
- Remaining workarounds: 2 (drop = phys_projectile speed 0.01 angle -90; time_scale 4.2 slow motion, projectile has no duration). Dropped: tall thin strip, hand-made markers.
- Top issues: blank frame at t=0 (phys_world reveal cannot be zero-length); ~1.9 s static tail after Moon landing; Moon fall crawls (4x slow); no dedicated free-fall tool; v arrows short.
