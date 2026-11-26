# u03 Standing waves on a string
- Result: PASS (lint clean, CAS checks ok, MP4 exported)
- Visual score: 3/5 (nodes/antinodes marked, lambda/2 arrow, clear but plain)
- Duration: 28.7 s
- Workarounds (3): (1) recipe_standing_wave abandoned: its world is always 3 wavelengths wide so string length is not fixed; used phys_world (x 0..L=6) + phys_wave standing instead; (2) harmonics n=2,3,4 shown, n=1 impossible because phys_wave refuses a world narrower than one wavelength; (3) faded each harmonic's objects by listing ids via scene_summary prefix.
- Tool gaps: (major) no fixed-end string option: recipe/phys_wave can't show n=1 (fundamental) or fixed length L across harmonics; (minor) phys_wave info text reads 'v = f lambda' only; (minor) y range must be +-4 for amplitude 1 (standing wave is 2A), leaving much empty space.
- Checks: lambda_n = 2L/n, f_n = v/lambda_n, node spacing lambda/2 for n=2,3,4.
