# u04 Kepler's laws
- Result: PASS (lint clean, CAS checks ok, MP4 exports/physics/eval/u04.mp4)
- Visual score: 3.5/5 (was 3.5)
- Duration: 29.1 s (recipe 14 s + nested-orbit part 15 s)
- Remaining workarounds: 3 (GM=4pi^2 passed explicitly; opacity-0 on phys_orbit's o2_sun_lbl/o2_info/o3_info labels, which overlap when two orbits share a world; own legend text instead). Dropped: chained-run time_scale/fade hacks.
- Fixed vs before: two orbits now drawn at one scale (a=3 visibly bigger, shared focus), live T^2 vs a^3 plot with both points on the T^2 = a^3 line; no blank first frame.
- Top issues: part 1 ellipse is smallish with empty lower third; ~0.3 s near-empty frame at the part 1 to 2 switch; a=3 plot label touches its dot; both planets are white and trails are same style apart from colour; wedges only in part 1.
- Checks: T^2 = 4pi^2 a^3/GM for a=2,3; T^2/a^3 = 4pi^2/GM; energy drift ok.
