// Eval m01: coupled oscillators, normal modes. phys_coupled modes: in phase (w1), anti-phase (w2), then k doubled (anti-phase) + cas checks.
import { lesson } from "../../lib.mjs";

await lesson("eval/m01", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "Normal modes", aspect: "16:9", audience: "university" });
  await call("text_title", { id: "title", text: "Coupled oscillators: normal modes", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: 0, x_max: 16, y_min: 0, y_max: 8.4, y_axis: false, scale_bar: false, axis_labels: false, ground: false, start: 0 });
  await call("object_set", { id: "world", fields: { show_x_axis: false } });
  const D = 10.5, T = [0, 11.0, 22.0];
  const specs = [
    { start_mode: "in_phase", k: 12 },
    { start_mode: "anti_phase", k: 12 },
    { start_mode: "anti_phase", k: 24 },
  ];
  const o = [];
  for (let i = 0; i < 3; i++) {
    const r = await call("phys_coupled", { id: "c" + i, mode: "modes", m: 1, amp: 1, size: 2.1, duration: D, fade_out: true, start: T[i], ...specs[i] });
    o.push(r.data);
    log(JSON.stringify(r.data).slice(0, 400));
  }
  await check("w1 = sqrt(k/m), k = 12 N/m", "sqrt(k/m)", { k: 12, m: 1 }, o[0].omega1, 5e-3);
  await check("w2 = sqrt(3k/m), k = 12 N/m", "sqrt(3*k/m)", { k: 12, m: 1 }, o[0].omega2, 5e-3);
  await check("w2 / w1 = sqrt(3)", "sqrt(3)", {}, o[0].omega2 / o[0].omega1, 5e-3);
  await check("doubled k: w2 = sqrt(3k/m), k = 24 N/m", "sqrt(3*k/m)", { k: 24, m: 1 }, o[2].omega2, 5e-3);
  await check("doubled k: w2 / w2(12) = sqrt(2)", "sqrt(2)", {}, o[2].omega2 / o[1].omega2, 5e-3);
  await caption("c1", "Mass 1 and 2 swing together: spring k = 12 N/m, m = 1 kg, so w1 = sqrt(k/m) = 3.46 rad/s.", 0.9, 10.8);
  await caption("c2", "Now opposite ways: the middle spring stretches, w2 = sqrt(3k/m) = 6.00 rad/s.", T[1] + 0.9, T[1] + 10.4);
  await caption("c3", "Double it: k = 24 N/m makes w2 = 8.49 rad/s, sqrt(2) times faster.", T[2] + 0.9, T[2] + 10.4);
});
