# h01 Projectile from a height
- Result: PASS (lint clean, checks ok: impact speed sqrt(v0^2+2gH), flight time, range, peak for 30 m and 10 m; MP4 exports/physics/eval/h01.mp4)
- Visual score: 3/5. Duration 28.5 s.
- Workarounds (3): angle 20 deg instead of the horizontal cliff launch because recipe_projectile_range rejects angle 0; second run from 10 m with fadeAll helper to reach 25 s; manually faded proj_gravity_label (not in objects list) to avoid lint overlap.
- Tool gaps: major - impact speed is returned (28.5 m/s) but never shown or captioned, so the key formula v = sqrt(v0^2+2gh) is not on screen; minor - angle 0 rejected; minor - no cliff drawn, just a dot at y=30; minor - captions say Peak H=31.3 m after the ball has already landed (order wrong for cliff case).
- Sheet: x/y components visible; at 13.6 s the first ball's v arrow fades out below the axis.
