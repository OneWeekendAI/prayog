// Eval h06: mass on a spring (SHM). MCP tool calls only; recipe with duration.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";
const m = 0.5, k = 8, A = 3;
await lesson("eval/h06", async ({ call, check, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Mass on a spring, simple harmonic motion", length: "35", audience: "higher" }));
  await call("scene_new", { title: "Mass on a spring", aspect: "16:9", audience: "secondary" });
  const p = await call("recipe_shm_spring", { id: "sp", mass: m, k, amplitude: A, title: "Mass on a spring: T = 2π√(m/k)", duration: 28 });
  const d = p.data; log(JSON.stringify(d).slice(0, 500));
  writeFileSync(join(here, "tool-data.json"), JSON.stringify(d, null, 1));
  await check("T = 2 pi sqrt(m/k)", "2*pi*sqrt(m/k)", { m, k }, d.period);
  await check("omega = sqrt(k/m)", "sqrt(k/m)", { m, k }, d.omega);
  await check("v_max = A omega", "A*sqrt(k/m)", { A, m, k }, d.max_speed);
  await check("f = 1/T", "1/(2*pi*sqrt(m/k))", { m, k }, 1 / d.period);
});
