# u03 Standing waves on a string
- Result: PASS (lint clean, CAS checks ok, MP4 exported)
- Visual score: 2.5/5 (nodes/antinodes and lambda/2 arrow shown, but world size changes per harmonic and n=2,3 are small)
- Duration: 31.0 s
- Workarounds (1): recipe_standing_wave world is 3 wavelengths wide, so the drawn string is not a fixed L (n=1 shows 18 m, n=2 9 m, n=3 8 m for L=3); captions state L. Fade helper, hand rects and phys_wave workaround dropped (duration + fade_out used; n=1 now works).
- Top issues: tool gap: no fixed-length string option in recipe; n=2,3 worlds shrink to a small block in a big frame; lambda/2 label overlaps y axis; blank t=0 and start of each harmonic (first frame is a partial curve).
- Checks: lambda_n = 2L/n, f_n = v/lambda_n, node spacing lambda/2 for n=1,2,3.
