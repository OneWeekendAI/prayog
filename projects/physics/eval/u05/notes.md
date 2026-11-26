# u05 Orbital energy and circular orbit speed
- Result: FAIL on visual bar (correctness ok: lint clean, 14 CAS checks pass, MP4 exported)
- Visual score: 2/5 (two bare orbits; the facts live only in captions)
- Duration: 37.3 s
- Workarounds (2): used recipe_kepler_orbit (e=0 then e=0.6) because no energy-level tool exists; speeds computed in JS and checked by CAS (vis-viva), cross-checked with the tool period (v=2 pi r/T).
- Tool gaps: (major) no speed arrows, perihelion/aphelion markers or live speed readout in orbit tools; (major) orbiting planet marker not visible in the sheet frames (trail only); (minor) no energy bars/level diagram for orbits; (minor) CAS variable e collides with Euler e (renamed to ecc).
- Checks: v=sqrt(GM/r)=4.44; E=-GM/(2a)=-9.87; v_p=8.89, v_a=2.22; E same at both; r_p v_p = r_a v_a; equal periods.
