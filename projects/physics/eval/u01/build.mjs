// u01: the large-angle pendulum. Two identical 1 m pendulums released together from 60 degrees:
// left follows the small-angle formula (cosine), right is the real RK4 swing. The real one lags more each swing.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";

const L = 1, ang = 60, g = 9.81, TS = 1.5, TP = 16; // playback s per physical s; physical seconds shown
const T0 = 2 * Math.PI * Math.sqrt(L / g);
const agm = (a, b) => { for (let i = 0; i < 40; i++) [a, b] = [(a + b) / 2, Math.sqrt(a * b)]; return a; };
const Tr = T0 / agm(1, Math.cos((ang * Math.PI / 180) / 2)); // exact large-angle period
await lesson("eval/u01", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "The large-angle pendulum", length: "35", audience: "university" }));
  await call("scene_new", { title: "The large-angle pendulum", aspect: "16:9", audience: "university" });
  await call("text_title", { id: "title", text: "The large-angle pendulum" });
  await call("phys_world", { id: "w", x_min: -2.1, x_max: 2.1, y_min: 0, y_max: 1.6, rect: [75, 70, 1129, 430], y_axis: false, ground: false, scale_bar: false, axis_labels: true, start: 0 });
  const common = { world: "w", length: L, angle: ang, g, size: 0.34, time_scale: TS, start: 0 };
  const a = await call("phys_pendulum", { ...common, id: "sm", mode: "small", pivot: [-1.05, 1.35], periods: TP / T0 });
  const b = await call("phys_pendulum", { ...common, id: "rk", mode: "rk4", pivot: [1.05, 1.35], periods: TP / Tr });
  log(`small ${JSON.stringify(a.data).slice(0, 300)}`);
  log(`rk4 ${JSON.stringify(b.data).slice(0, 300)}`);
  const T = b.data.period;
  const t0 = a.data.swing_starts;
  await call("text_add", { id: "lblL", text: "Small-angle formula", at: [340, 92], size: 30, align: "center" });
  await call("text_add", { id: "lblR", text: "Real swing (RK4)", at: [940, 92], size: 30, align: "center" });
  await call("var_add", { name: "tp", value: 0 });
  await call("anim_tween_var", { var: "tp", from: 0, to: TP, start: t0, duration: TP * TS, ease: "linear" });
  await call("text_value", { id: "roL", template: `swings: {tp/${T0.toFixed(5)}:.2f}   T = ${T0.toFixed(2)} s`, at: [340, 570], size: 34, align: "center", reveal: false });
  await call("text_value", { id: "roR", template: `swings: {tp/${Tr.toFixed(5)}:.2f}   T = ${Tr.toFixed(2)} s`, at: [940, 570], size: 34, align: "center", reveal: false });
  await call("text_value", { id: "roD", template: `real pendulum lags by {tp/${T0.toFixed(5)}-tp/${Tr.toFixed(5)}:.2f} swings`, at: [640, 618], size: 36, align: "center", reveal: false });
  for (const id of ["title", "lblL", "lblR", "roL", "roR", "roD"]) await call("anim_fade_in", { target: id, start: 0, duration: 0 });
  await caption("c1", "Same 1 m pendulum, same 60° release: the formula T = 2π√(L/g) says 2.01 s.", 0.3, 9);
  await caption("c2", `But the real swing takes ${Tr.toFixed(2)} s, 7% longer, so it falls behind every swing.`, 9.3, t0 + TP * TS);
  await check("T0 = 2 pi sqrt(L/g)", "2*pi*sqrt(L/g)", { L, g }, T0);
  await check("T ~ T0 (1 + th0^2/16) within 1% of RK4 period", "2*pi*sqrt(L/g)*(1+(a*pi/180)^2/16)", { L, g, a: ang }, T, 0.01);
  log(`T0 ${T0} Tr ${Tr} measured ${T} end ${a.data.end} ${b.data.end}`);
});
