// Eval n03 (Level 1): States of matter (phys_particles with temps 0, 25, 120 C: solid, liquid, gas).
// Checks: particle count shown, and mean speed grows as sqrt(T in kelvin) between keyframes (cas-checked).
import { lesson } from "../../lib.mjs";

const N = 60, temps = [0, 25, 120];
await lesson("eval/n03", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "States of matter", aspect: "16:9", audience: "primary" });
  await call("text_title", { id: "title", text: "Solid, liquid, gas", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: 0, x_max: 16, y_min: 0, y_max: 9, axis_labels: true, y_axis: false, axes: false, ground: false, scale_bar: false, rect: [190, 85, 900, 506], start: 0 });
  const p = await call("phys_particles", { id: "part", temps, n: N, size: [13.2, 7.2], radius: 14, duration: 22, start: 0 });
  log(JSON.stringify(p.data ?? p).slice(0, 900));
  const d = p.data, ms = d.mean_speed_by_keyframe;
  await check("particle count", "n", { n: d.n }, N);
  await check("speed ratio 25 C to 0 C", "sqrt((25+273.15)/(0+273.15))", {}, ms[1] / ms[0], 0.02);
  await check("speed ratio 120 C to 25 C", "sqrt((120+273.15)/(25+273.15))", {}, ms[2] / ms[1], 0.02);
  const k = d.keyframes;
  await caption("c1", "Everything is made of tiny particles. Here are 60.", 0.5, 4.6);
  await caption("c2", "At 0 °C they are packed and only jiggle: a solid.", 4.6, k[0].hold_end ?? 8);
  await caption("c3", "At 25 °C they slide past each other: a liquid.", k[0].hold_end ?? 8, k[1].hold_end ?? 16);
  await caption("c4", "At 120 °C they fly about fast: a gas.", k[1].hold_end ?? 16, d.end + 1);
});
