# h04 Friction and the work-energy theorem
- Result: PASS (lint clean, 4 CAS checks, MP4 exports/physics/eval/h04.mp4). Length 21.0 s.
- Visual score: 3.5/5 (rebuild).
- Remaining workarounds: 1 (phys_kinematics has no duration: time_scale 10 for the 1.02 s physical motion). Dropped var_add/tween, min() kinematics, phys_vector hacks, heat-as-PE bar (now energy_bars extra Heat + total).
- Top issues: v arrow now shrinks to zero and KE/Heat bars animate well; but block stops at ~10 s and the last ~10 s is a held frame; acceleration arrow stays full length after stop; block small with empty lower half; blank t=0 frame. Friction force arrow not shown (a arrow instead).

Coordinator view: lowered to 3 (half the lesson is a static tail after the block stops).
