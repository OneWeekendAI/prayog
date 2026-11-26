# s03 Projectile range and the 45 degree angle
- Result: PASS (lint clean after autofix, 5 CAS checks ok, MP4 exported at exports/physics/eval/s03.mp4)
- Visual score: 3/5. Clear, three arcs nested with H and R markers, but all balls and paths are the same yellow, no per-path angle labels (viewer cannot tell which arc is 30/45/60), range labels R = 35.31 m / R = 40.77 m nearly touch at the landing end, no R = v^2/g marker for the maximum.
- Duration: 25.4 s
- Workarounds (4): (1) three phys_projectile calls in one world with the same start; (2) y_max raised to 18 m to stop body_off_world lint (peak of 60 deg arc is 15.3 m); (3) markers:false on the 60 deg launch because its range label sat exactly on the 30 deg one (same range) and lint flagged overlap; (4) time_scale 5 and caption timings set by hand to reach 25 s.
- Tool gaps: (major) no per-projectile colour/label option, so several launches cannot be told apart; (minor) range labels from neighbouring launches overlap or crowd; (minor) no way to place an angle arc/label; (minor) blank first second; (minor) H labels left at 2-decimal while R at 2 (5.1 vs 10.19 inconsistent format).
- Sheet: nothing clipped. Final caption fades with a faint overlap at 24.3 s only as it fades.
