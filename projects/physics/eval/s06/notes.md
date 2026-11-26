# s06 The inclined plane
- Result: FAIL (visual below 3; correctness checks all passed, lint clean, MP4 exported exports/physics/eval/s06.mp4)
- Visual score: 2/5. Duration 26.9 s.
- Workarounds (3): (1) second phys_free_body at 45 deg after fading the recipe's objects one by one to reach 25 s; (2) abs() on acceleration because tool returns -3.21 (down-slope sign); (3) hand-written CAS checks for each force.
- Tool gaps: major - recipe_inclined_plane / phys_free_body are static: the block never slides, no motion, no a-arrow or speed readout; minor - recipe is only 14 s long, no length parameter; minor - diagram small, labels (F_net, mg sin) overlap the block and each other; minor - acceleration sign negative with no sign convention caption.
- Sheet: block label '5 kg' covered by arrows; first frames show half-drawn labels ('3' for 30 deg, 'm') during fade-in; large empty screen around a small diagram.
