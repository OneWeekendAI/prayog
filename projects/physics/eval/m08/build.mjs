// Eval m08: time dilation. phys_spacetime dilation at 0.6c (10 s proper -> 12.5 s), then 0.8c (double-ish speed) + cas checks.
import { lesson } from "../../lib.mjs";

await lesson("eval/m08", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "Time dilation", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Time dilation: gamma = 1 / sqrt(1 - v^2/c^2)", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: 0, x_max: 16, y_min: 0, y_max: 9, y_axis: false, scale_bar: false, axis_labels: false, rect: [30, 75, 1220, 620], start: 0 });
  await call("object_set", { id: "world", fields: { show_x_axis: false } });
  const a = await call("phys_spacetime", { id: "st1", mode: "dilation", beta: 0.6, proper_time: 10, size: 2.5, duration: 17, fade_out: true, start: 0 });
  log(JSON.stringify(a.data).slice(0, 700));
  const T2 = (a.data.end ?? 17) + 0.3;
  const b = await call("phys_spacetime", { id: "st2", mode: "dilation", beta: 0.8, proper_time: 10, size: 2.5, duration: 17, fade_out: false, start: T2 });
  log(JSON.stringify(b.data).slice(0, 700));
  await check("gamma at 0.6c", "1/sqrt(1-b^2)", { b: 0.6 }, a.data.gamma);
  await check("dilated time 10 s x gamma", "10/sqrt(1-b^2)", { b: 0.6 }, 12.5);
  await check("gamma at 0.8c", "1/sqrt(1-b^2)", { b: 0.8 }, b.data.gamma);
  await check("dilated time at 0.8c", "10/sqrt(1-b^2)", { b: 0.8 }, 16.6667, 1e-3);
  await caption("c1", "A moving clock runs slow. The picture plots x and ct; light travels at 45 degrees.", 0.8, 7);
  await caption("c2", "At v = 0.6c, gamma = 1 / sqrt(1 - 0.36) = 1.25.", 7, 11.5);
  await caption("c3", "The moving clock ticks 10 s of proper time; we measure t = 1.25 x 10 s = 12.5 s.", 11.5, (a.data.end ?? 17) - 0.5);
  await caption("c4", "Faster, v = 0.8c: gamma = 1 / sqrt(1 - 0.64) = 1.67.", T2 + 0.8, T2 + 8);
  await caption("c5", "Now the same 10 s on the moving clock is 16.7 s for us.", T2 + 8, T2 + 16.5);
});
