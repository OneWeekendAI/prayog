# h03 Coefficient of restitution
- Result: PASS (lint clean after autofix, 4 CAS checks, MP4 exported).
- Visual score: 3/5 (clear, plain; two-bar panels readable).
- Duration: 24.6 s (just under the 25 s target).
- Workarounds (3): (1) widened world to x_max 14 after tool refused 12; (2) CAS variable named r because e is Euler's constant; (3) time_scale 5.2 chosen by trial, since the tool's 6 s default is too short and small values (0.3) error out.
- Tool gaps: minor: time_scale semantics inverted vs doc intuition (bigger = slower) and tiny values give an 'until must be after reveal' error; minor: no on-screen e readout or relative-speed arrows (speed of approach vs separation) so the key formula is only in a caption; minor: A's arrow vA label is shown with no numbers.
- Sheet: carts are small, arrows disappear after impact (no post-collision v arrows visible at t>15 s), bars unlabelled for momentum vs KE units only in tiny axis text; c3 caption fades while bars still moving.
