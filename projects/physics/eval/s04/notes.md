# s04 Forces and free-body diagrams
- Result: FAIL on the visual threshold only (honest score 2.5 < 3); lint clean, 4 CAS checks ok, MP4 exported (exports/physics/eval/s04.mp4).
- Visual score: 2.5/5. Static diagram, small (about 1/6 of the frame), force arrows drawn over the block so the "5 kg" label is covered, friction/applied arrows tiny and overlap the label.
- Duration: 29.4 s (autofix retimed to close dead time)
- Workarounds (3): (1) phys_free_body has no clip length, so 2 beats built (rest, then 20 N push with mu 0.5, still at rest) with manual fade-out of the first diagram's objects; (2) captions placed by hand; (3) friction CAS check uses min(F, mu m g) to mirror the tool.
- Tool gaps: (major) phys_free_body ignores canvas size: no scale/size option for the block and the diagram stays tiny, centred, with lots of empty frame (scale param only affects arrow px per newton); (minor) weight/normal arrows start at the block centre and cross the "5 kg" label; (minor) labels show 49.05 N while captions say 49.1 N; (minor) blank first 0.8 s; (minor) no fade-out helper for the diagram group (had to fade each created id).
- Sheet: label overlap on the block in beat 2 (f, F arrows over "5 kg"); nothing clipped.
