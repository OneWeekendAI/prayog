// Eval h05: uniform circular motion. MCP tool calls only; recipe with duration.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";
const r = 2, T = 4, m = 1.5;
await lesson("eval/h05", async ({ call, check, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Uniform circular motion", length: "35", audience: "higher" }));
  await call("scene_new", { title: "Uniform circular motion", aspect: "16:9", audience: "secondary" });
  const p = await call("recipe_circular_motion", { id: "circ", radius: r, period: T, mass: m, title: "Uniform circular motion", duration: 28 });
  const d = p.data; log(JSON.stringify(d).slice(0, 600));
  writeFileSync(join(here, "tool-data.json"), JSON.stringify(d, null, 1));
  const v = d.speed ?? d.v, a = d.centripetal_acceleration, F = d.centripetal_force;
  await check("v = 2 pi r / T", "2*pi*r/T", { r, T }, v);
  await check("a = v^2 / r", "v^2/r", { v, r }, a);
  await check("a = 4 pi^2 r / T^2", "4*pi^2*r/T^2", { r, T }, a);
  await check("F = m a", "m*a", { m, a }, F);
});
