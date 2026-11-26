import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";
import { fadeAll } from "../_fade.mjs";
const m = 2, h = 20, g = 9.81, v0 = 10;
await lesson("eval/s07", async ({ call, check, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Energy conservation: KE and PE", length: "30", audience: "high school" }));
  await call("scene_new", { title: "Energy conservation", aspect: "16:9", audience: "secondary" });
  const d = (await call("recipe_energy_conservation", { mass: m, height: h, g, title: "Energy conservation: KE + PE" })).data;
  await check("E = m g h", "m*g*h", { m, g, h }, d.total_energy);
  await check("v = sqrt(2 g h)", "sqrt(2*g*h)", { g, h }, d.impact_speed);
  await check("KE at impact = E", "m*v^2/2", { m, v: d.impact_speed }, m * g * h);
  await check("t = sqrt(2h/g)", "sqrt(2*h/g)", { h, g }, d.flight_time);
  // part 2: thrown down-up variant, thrown up at 10 m/s from the same height: E = m g h + m v0^2 / 2
  const t0 = d.end + 0.3;
  await fadeAll(call, d.objects, t0 - 0.5, "energy", ["energy_vel_label"], d.motion_end + 0.3);
  const e = (await call("recipe_energy_conservation", { mass: m, height: h, v0, g, id: "up", title: "Thrown up at 10 m/s", start: t0 })).data;
  log(JSON.stringify(e).slice(0, 400));
  await check("E = m g h + m v0^2/2", "m*g*h+m*v0^2/2", { m, g, h, v0 }, e.total_energy);
  await check("v = sqrt(v0^2 + 2 g h)", "sqrt(v0^2+2*g*h)", { v0, g, h }, e.impact_speed);
  // part 3: double the mass, dropped: E doubles but the impact speed is unchanged
  const t1 = e.end + 0.3;
  await fadeAll(call, e.objects, t1 - 0.5, "up", ["up_vel_label"], e.motion_end + 0.3);
  const f = (await call("recipe_energy_conservation", { mass: 4, height: h, g, id: "heavy", title: "Double the mass: speed unchanged", start: t1 })).data;
  await check("E (4 kg)", "m*g*h", { m: 4, g, h }, f.total_energy);
  await check("v independent of m", "sqrt(2*g*h)", { g, h }, f.impact_speed);
});
