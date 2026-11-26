# h04 Friction and the work-energy theorem
- Result: PASS (lint clean, 4 CAS checks, MP4 exported).
- Visual score: 3/5.
- Duration: 27.4 s.
- Workarounds (5): (1) no friction-slide tool, so block built from phys_body with expressions of a var-driven tracker w (var_add + anim_tween_var); (2) manual kinematics expressions with min() to stop the block; (3) velocity and friction arrows via phys_vector expressions; (4) phys_energy_bars has only KE/PE, so the PE bar is reused for heat (caption explains); (5) shifted block start and widened world to fix a lint overflow of the friction label.
- Tool gaps: major: velocity arrow does not shrink as v falls to 0 (stays full length until it fades), visible wrong in sheet; minor: bars labelled PE for heat, no thermal bar; minor: no rough-floor texture or recipe for friction slide (recipe_newton_second_law has mu but no initial speed).
- Sheet: block is small, large empty lower area, v arrow wrong as noted.
