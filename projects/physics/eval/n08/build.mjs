// Eval n08: series and parallel resistors. Composed from phys_world + phys_circuit (6 and 3 ohm in series, then in parallel, 6 V battery) + captions.
import { lesson } from "../../lib.mjs";

await lesson("eval/n08", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "Series and parallel resistors", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Series and parallel resistors", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: 0, x_max: 12, y_min: 0, y_max: 7.4, y_axis: false, axes: false, scale_bar: false, axis_labels: false, rect: [50, 90, 1180, 520], start: 0 });
  const rect = [1.3, 1.6, 10.7, 6.9];
  const s = await call("phys_circuit", { id: "ser", layout: "series", v: 6, resistors: [6, 3], duration: 11, rect, start: 0, fade_out: true });
  const p = await call("phys_circuit", { id: "par", layout: "parallel", v: 6, resistors: [6, 3], duration: 11, rect, start: s.data.chain_start, fade_out: false });
  log(JSON.stringify(s.data).slice(0, 500));
  log(JSON.stringify(p.data).slice(0, 700));
  await check("series R = 6 + 3", "a + b", { a: 6, b: 3 }, s.data.r_total, 5e-3);
  await check("series I = V / R", "v/r", { v: 6, r: 9 }, s.data.i_total, 5e-3);
  await check("parallel R = 1/(1/6+1/3)", "1/(1/a + 1/b)", { a: 6, b: 3 }, p.data.r_total, 5e-3);
  await check("parallel I = V / R", "v/r", { v: 6, r: 2 }, p.data.i_total, 5e-3);
  await check("junction: 1 A + 2 A = 3 A", "a + b", { a: 6 / 6, b: 6 / 3 }, p.data.i_total, 5e-3);
  await caption("c1", "Series: one path. 6 ohm + 3 ohm = 9 ohm in total.", 0.9, 6.4);
  await caption("c2", "A 6 V battery pushes I = 6 V / 9 ohm = 0.667 A through both.", 6.8, 12.2);
  await caption("c3", "Parallel: two paths. 1/R = 1/6 + 1/3, so R = 2 ohm.", 13.2, 18.6);
  await caption("c4", "Now I = 6 V / 2 ohm = 3 A. At the junction 1 A + 2 A = 3 A.", 19.0, 25.5);
});
