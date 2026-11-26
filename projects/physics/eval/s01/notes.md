# s01 Speed, velocity and acceleration
- Result: PASS (lint clean, 4 CAS checks ok, MP4 exports/physics/eval/s01.mp4). Rebuilt on phys_world + phys_kinematics.
- Visual score: 3/5 (was 3.5; scored stricter now). Cart with v and a arrows, synced x-t and v-t graphs with riding dots, live t/v/x readout. Static tail cut from ~5 s to ~1.6 s (motion 9 s physical, ends 23.3 s of 24.9 s).
- Length: 24.9 s
- Remaining workarounds: 3 (phys_kinematics has no `duration`, so time_scale 2.5 paces it; hand-made phys_world rect [80,140,1120,140] because the default centred world leaves no room for the graphs; title needs an explicit fade_in for lint).
- Top issues: t=0 frame is title only (phys_world and kinematics fade in over ~1 s; no zero-length reveal on them); cart and world strip small (140 px tall) next to the graphs; "x (m)" graph label collides with the scale bar; thin v-arrow and tiny a-arrow text; last ~1.6 s static.
