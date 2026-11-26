# h02 Perfectly inelastic collision and lost energy
- Result: FAIL (visual < 3; lint clean, CAS checks ok, MP4 exports/physics/eval/h02.mp4)
- Visual score: 2.5/5 (was 2.5). Length: 24.3 s.
- Remaining workarounds: 2 (phys_world manual rect [30,160,940,440] plus bars_rect, because the default world box runs under the right-hand bars and labels overlap; own captions via lib helper). Dropped: time_scale 6, own fade-in of world. `duration` 21 now sets pacing.
- Top issues: world/bodies still not drawn at t=0 (only the title; world appears ~1 s); carts small in a wide 16 m world; duration 21 for 4.5 physical s means ~5 s slow approach and slow ~0.6 m/s drift after impact (min 23 s length forces it); stuck carts still labelled A and B; KE lost only in the caption, not a bar; KE-bar axis tick overlaps the A/B/total labels.
