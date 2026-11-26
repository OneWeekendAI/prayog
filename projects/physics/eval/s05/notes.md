# s05 Newton's second law
- Result: PASS (lint clean after autofix, 6 CAS checks ok, MP4 at exports/physics/eval/s05.mp4)
- Visual score: 3/5 (clear, but plain: tiny block, upper 2/3 of the frame empty, no live a/F readout, doubling m is only checked in CAS, not shown)
- Duration: 26.1 s
- Workarounds (2): (1) two recipe_newton_second_law runs chained with manual fade-outs of the first run's objects (excluding captions); (2) vectors n1_force/n1_acc excluded from that fade, because fading them made lint report labels past the right edge.
- Tool gaps: (minor) recipe has no "double m" variant or side-by-side comparison; (minor) each run restarts the world with a different x scale (35 m vs 65 m), so the comparison is not visually like for like; (minor) first frame (t=0) is blank apart from the title; (minor) recipe blocks drift to the far right and the force/accel arrows disappear after 2 s, so the long coast is dead time.
- Sheet: no clipping or overlaps seen; "x (m" clipped at t=1.13 s is only mid-reveal.
