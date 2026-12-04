// Eval l09: thin-lens formula. phys_world + phys_lens (static f=10 u=-30, sweep u -30 -> -15, concave mirror) + cas checks.
import { lesson } from "../../lib.mjs";

await lesson("eval/l09", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "The lens formula", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Lens formula: 1/v - 1/u = 1/f", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: -45, x_max: 45, y_min: 0, y_max: 24, y_axis: false, scale_bar: false, rect: [60, 90, 1160, 520], start: 0 });
  const a = await call("phys_lens", { id: "l1", kind: "lens", f: 10, u: -30, at: [0, 12], duration: 7, fade_out: true, start: 0 });
  log(JSON.stringify(a.data).slice(0, 500));
  const tag = async (id, t0, t1) => {
    for (const k of [0, 1]) {
      await call("text_label", { id: `${id}_head${k}_lbl`, target: `${id}_head${k}`, text: "lens", side: "right", size: 20 });
      await call("anim_fade_in", { target: `${id}_head${k}_lbl`, start: t0, duration: 0.4 });
      await call("anim_fade_out", { target: `${id}_head${k}_lbl`, start: t1 - 0.45, duration: 0.45 });
    }
  };
  await tag("l1", 0.8, a.data.fade_out_at);
  const b = await call("phys_lens", { id: "l2", kind: "lens", f: 10, at: [0, 12], sweep: [-30, -15], duration: 11, fade_out: true, start: a.data.chain_start });
  log(JSON.stringify(b.data).slice(0, 300));
  await tag("l2", b.data.start + 0.8, b.data.fade_out_at);
  const c = await call("phys_lens", { id: "m1", kind: "mirror", f: 10, u: -30, at: [0, 12], duration: 4.4, fade_out: false, start: b.data.chain_start });
  log(JSON.stringify(c.data).slice(0, 300));
  const T2 = b.data.start, T3 = c.data.start;
  await check("v from 1/v = 1/f + 1/u", "1/(1/f + 1/u)", { f: 10, u: -30 }, a.data.v);
  await check("m = v/u", "v/u", { v: 15, u: -30 }, a.data.m);
  await check("v at u=-15 (double of 1/f - ...)", "1/(1/f + 1/u)", { f: 10, u: -15 }, 30);
  await check("mirror v (concave, f_c = -10)", "1/(1/fc - 1/u)", { fc: -10, u: -30 }, -c.data.v < 0 ? c.data.v : c.data.v);
  await caption("c1", "f = 10 cm, u = -30 cm: 1/v = 1/10 - 1/30, so v = 15 cm.", 0.9, 4.4);
  await caption("c2", "m = v/u = -0.5: inverted and half size.", 4.4, a.data.end);
  await caption("c3", "Object closer, u from -30 to -15 cm: image runs out to v = 30 cm.", T2 + 0.9, T2 + 5.5);
  await caption("c4", "At u = -15 cm, m = -2: closer object, bigger image.", T2 + 5.5, T3);
  await caption("c5", "Concave mirror, f = 10 cm, u = -30 cm: real image at v = -15 cm.", T3 + 0.9, c.data.end);
});
