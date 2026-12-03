// Eval l12: Doppler effect. phys_world + phys_doppler (0.1c, 0.8c, then 2c supersonic cone) + cas checks.
import { lesson } from "../../lib.mjs";

await lesson("eval/l12", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "The Doppler effect", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Doppler effect: f' = f c / (c - vs)", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: 0, x_max: 30, y_min: -4.65, y_max: 4.65, y_axis: false, scale_bar: false, axis_labels: false, rect: [60, 135, 1160, 360], start: 0 });
  const a = await call("phys_doppler", { id: "d1", f0: 440, c: 340, vs: 34, size: 0.3, duration: 12, max_wavefronts: 150, fade_out: true, start: 0 });
  log(JSON.stringify(a.data).slice(0, 300));
  // Late wavefronts are revealed after the tool's fade-out has begun, so they would linger: fade them out here.
  const sweep = async (id, d) => {
    for (const w of d.wavefronts) if (w.reveal_at + 0.1 > d.fade_out_at - 0.05) await call("anim_fade_out", { target: `${id}_w${w.k}`, start: Math.max(d.fade_out_at, w.reveal_at + 0.1), duration: 0.45 });
  };
  await sweep("d1", a.data);
  const T2 = a.data.chain_start;
  const b = await call("phys_doppler", { id: "d2", f0: 440, c: 340, vs: 272, size: 0.3, duration: 10, fade_out: true, start: T2 });
  log(JSON.stringify(b.data).slice(0, 300));
  await sweep("d2", b.data);
  const T3 = b.data.chain_start;
  const c = await call("phys_doppler", { id: "d3", f0: 440, c: 340, vs: 680, size: 0.3, duration: 7, fade_out: false, start: T3 });
  log(JSON.stringify(c.data).slice(0, 300));
  log("ends", T2, T3, T3 + 7.8);
  await check("f ahead", "f*c/(c-v)", { f: 440, c: 340, v: 34 }, a.data.f_front);
  await check("f behind", "f*c/(c+v)", { f: 440, c: 340, v: 34 }, a.data.f_behind);
  await check("f ahead at 0.8c", "f*c/(c-v)", { f: 440, c: 340, v: 272 }, b.data.f_front);
  await check("f behind at 0.8c", "f*c/(c+v)", { f: 440, c: 340, v: 272 }, b.data.f_behind);
  await check("Mach number", "v/c", { v: 680, c: 340 }, c.data.mach);
  await caption("c1", "A 440 Hz source moves at 34 m/s (0.1 c). Waves bunch up ahead, stretch out behind.", 0.9, 7);
  await caption("c2", "Ahead: 440 x 340 / (340 - 34) = 488.9 Hz. Behind: 440 x 340 / (340 + 34) = 400.0 Hz.", 7, T2);
  await caption("c3", "Speed up to 272 m/s (0.8 c): ahead 2200.0 Hz, behind 244.4 Hz.", T2 + 0.9, T3);
  await caption("c4", "At 680 m/s (Mach 2) the source outruns its waves and makes a shock cone.", T3 + 0.9, T3 + 7.8);
});
