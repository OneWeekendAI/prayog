Shows: Doppler for a 440 Hz source at 34 m/s (488.9 Hz ahead, 400.0 Hz behind), 272 m/s = 0.8 c (2200.0 / 244.4 Hz), then 680 m/s = Mach 2 shock cone. Lint clean, 34.4 s.
Tools: phys_world, phys_doppler x3 (max_wavefronts 150, size 0.3), captions. CAS checks: f ahead/behind at 34 m/s, f ahead/behind at 272 m/s, Mach 2 (all ok).
Tool gap: wavefronts revealed after the tool's fade_out starts never fade (stale rings stay), worked around with anim_fade_out per late front. Lint of 250+ fronts times out; keep fronts <= 150.
