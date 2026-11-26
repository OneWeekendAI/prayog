# h03 Coefficient of restitution
- Result: FAIL (visual < 3; lint clean, 3 CAS checks ok, MP4 exports/physics/eval/h03.mp4). Length 24.2 s.
- Visual score: 2.5/5 (was 2.5). No improvement in score; duration works but the pacing is still poor.
- Remaining workarounds: 3 (world rect [80,90,1120,240] and bars_rect [80,360,1120,300] by hand, because the default right-side bars_rect overlaps the full-width world; y_max 3 for the arrows; CAS var named r). Dropped: time_scale, x_max 14 trick for labels, title fade_in 0.5.
- Top issues: A still crawls toward B for ~9 s (collision sits at about 55% of the duration, so a 35 s-style caption pace forces a slow approach); vA/vB arrows vanish and the carts stop about 3 s before the end (static tail > 1.5 s, caption reading time); title only at t=0 (world and bars appear at about 1 s); small carts and unlabelled-unit bars.
- Tool gap: phys_collision needs a default bars layout that fits under the world, and the approach/aftermath split should be tunable (e.g. start gap) so A does not crawl.
