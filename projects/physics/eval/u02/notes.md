# u02 Superposition and beats
- Result: PASS (lint clean, CAS checks ok, MP4 exports/physics/eval/u02.mp4)
- Visual score: 3.5/5 (was 3). Length: 29.2 s.
- Remaining workarounds: 0 (recipe `duration: 28`; dropped nothing needed). Parameters changed so the 12 m window holds two spatial beats (f 0.75/1.25 Hz, lambda 4/2.4 m, same 3 m/s).
- Top issues: motion is slowed ~2x by `duration` (time_scale_factor 2.09), so it is slow rather than crawling; t=0 shows both waves but no sum curve and legend/info labels still clip in the first 1.3 s ("v =", "fir"); no envelope or time trace for the beat; recipe captions replaced by own (captions:false) because recipe ones are generic.
- Checks: v1=v2=3 m/s; f_beat = 0.5 Hz; T_beat = 2 s; spatial beat 6 m; max amplitude 2.
