# s05 Newton's second law
- Result: PASS (lint clean, 11 CAS checks ok, MP4 exports/physics/eval/s05.mp4). Composed from tier-2 tools (recipe_newton_second_law has no big block and a dead coast): three stacked phys_world lanes (A 2 kg/2 N, B 2 kg/4 N, C 4 kg/2 N), var_add + anim_tween_var races, live v/x readouts, two races (double F vs baseline, double m vs baseline) with a reset between.
- Visual score: 3/5 (was 3). Blocks now 0.9 m (about 90 px) vs 64 px before, one scale for all lanes, no coasting dead time, a/F arrows and live v, x readouts throughout.
- Length: 25.2 s
- Remaining workarounds: 2 (phys_world reveal is 0.8 s so t=0 shows only the title; lane rewind by tweening the variable back, with arrows hidden/shown by start/until).
- Top issues: t=0 frame has title only; about 3.7 s of static set-up before the first race starts; idle lane (C in race 1, B in race 2) sits static; right third of each lane unused; small y-axis tick labels crowd between lanes; final 1.2 s is a static hold.
