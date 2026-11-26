# s07 Energy conservation: KE and PE
- Result: PASS (lint clean, checks ok: E=mgh, v=sqrt(2gh), KE=E, t, E=mgh+m v0^2/2, mass independence; MP4 exports/physics/eval/s07.mp4)
- Visual score: 3/5. Duration 34.1 s.
- Workarounds (2): three chained recipe_energy_conservation runs (ids energy/up/heavy) with a local fade helper (eval/_fade.mjs) to fill 25+ s; had to fade the unlisted object energy_vel_label manually to stop a lint overlap.
- Tool gaps: minor - recipe does not list all its objects (vel_label missing), so reuse needs guesswork; minor - no pendulum variant in the energy recipe; minor - no m g h + m v^2/2 formula caption on screen (only totals).
- Sheet: clean, clear bars, ball small; bar axis labels truncated briefly during fade-in ('K','P','E to').
