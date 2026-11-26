# h02 Perfectly inelastic collision and lost energy
- Result: PASS (lint clean, checks ok: v=(m1v1+m2v2)/(m1+m2), p before/after, KE before/after, KE lost = m1 m2 (v1-v2)^2/(2(m1+m2)); MP4 exports/physics/eval/h02.mp4)
- Visual score: 3/5. Duration 33 s.
- Workarounds (3): phys_world needed first with a manual rect [80,190,700,204] and y_max 3.5 to avoid lint overlaps (copied the elastic recipe layout); time_scale 9 to stretch the motion to 25+ s; own caption text since there is no inelastic recipe with captions (recipe_momentum_collision has no bars).
- Tool gaps: minor - no recipe for inelastic with bars; minor - phys_collision error for missing world is not auto-created; minor - after sticking, carts still labelled A and B and drawn as two blocks, KE bar split not labelled 'lost'; minor - slow time_scale leaves long idle approach (7 s).
- Sheet: readable, plain; KE lost shown only in caption, not as a bar.
