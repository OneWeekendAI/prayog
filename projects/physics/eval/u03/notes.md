# u03 Standing waves on a string
- Result: PASS (lint clean, CAS checks ok, MP4 exported to exports/physics/eval/u03.mp4)
- Visual score: 3/5 (coordinator lowered from 3.5: no n=1, near-empty frame at the n=4 hand-over, y-axis stretched; builder said 3.5) (was 2.5). String is now exactly L = 3 m wide (axis 0..3 m, nodes at both ends, n+1 nodes checked), fills the frame, live lambda/f/v readout, dashed components, lambda/2 arrow.
- Duration: 29.7 s (three segments of 9.6 s via phys_wave `duration`)
- Workarounds (2): (1) recipe_standing_wave still sizes its world to 3 wavelengths (its "fixed length" is fixed time, not a fixed string length), so the lesson uses phys_world (x_max = L, custom rect) + phys_wave directly, with own title, captions and per-segment fade-outs; (2) phys_wave needs world width >= one wavelength, so the fundamental n = 1 (lambda = 2L = 6 m) cannot be drawn on a string of length L and the lesson shows n = 2, 3, 4. Fade helper, time_scale hacks, hand rects dropped.
- Top issues: no fundamental n = 1 (tool gap); y axis stretched (+-4 m over 440 px vs 3 m over 1100 px) because phys_wave demands y range +-3.2 m; world and wave reveal leaves the first ~1 s of each segment nearly empty (axes/curve drawing in); y-axis label overlaps tick "0" slightly.
- Checks: lambda_n = 2L/n, f_n = v/lambda_n, node count n+1 for n = 2, 3, 4.
