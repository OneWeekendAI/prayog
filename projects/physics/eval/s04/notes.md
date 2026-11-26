# s04 Forces and free-body diagrams
- Result: FAIL (visual < 3; lint clean, 11 CAS checks ok, MP4 exports/physics/eval/s04.mp4). Three phys_free_body runs: at rest (10 N push, static friction), 40 N push with mu 0.3 (slides), 40 N push frictionless (slides faster).
- Visual score: 2.5/5 (was 2). The block now visibly slides across the plane, arrows travel with it, and the three-part story is clear. Still weak: the block is tiny (about 25 px of a 500 px sheet cell) in a big frame, t=0 shows only the title (no plane or block until ~1 s), part 1 is static for ~4 s while the caption is read, and the last ~1.3 s is static.
- Length: 28.2 s
- Remaining workarounds: 1 (fading out each run's objects by id before the next run; there is no tool to clear or hide a free-body diagram). Dropped: time_scale/autofix reliance for slide, title fade-in kept at 0.05 s only to satisfy lint.
- Top issues: diagram small in frame (block 64 px = 1 m, arrows short); blank-ish first frame (title only); static equilibrium part; slide capped at 4 s video; run-to-run fade is hand-made.
