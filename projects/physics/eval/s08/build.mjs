import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";
import { fadeAll } from "../_fade.mjs";
const run = async (call, check, tag, m1, v1, m2, v2, extra) => {
  const d = (await call("recipe_elastic_collision", { m1, v1, m2, v2, ...extra })).data;
  const vars = { m1, v1, m2, v2 };
  await check(`${tag} p before`, "m1*v1+m2*v2", vars, d.p_before);
  await check(`${tag} v1'`, "((m1-m2)*v1+2*m2*v2)/(m1+m2)", vars, d.v1_after);
  await check(`${tag} v2'`, "((m2-m1)*v2+2*m1*v1)/(m1+m2)", vars, d.v2_after);
  await check(`${tag} p after = p before`, "m1*a+m2*b", { m1, m2, a: d.v1_after, b: d.v2_after }, d.p_before);
  await check(`${tag} KE before`, "(m1*v1^2+m2*v2^2)/2", vars, d.ke_before);
  await check(`${tag} KE after`, "(m1*a^2+m2*b^2)/2", { m1, m2, a: d.v1_after, b: d.v2_after }, d.ke_before);
  return d;
};
await lesson("eval/s08", async ({ call, check, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Momentum and an elastic collision", length: "30", audience: "high school" }));
  await call("scene_new", { title: "Momentum and an elastic collision", aspect: "16:9", audience: "secondary" });
  const d = await run(call, check, "A", 2, 3, 1, 0, { title: "Elastic collision: 2 kg hits 1 kg" });
  const t0 = d.end + 0.3;
  await fadeAll(call, d.objects, t0 - 0.5, "elas");
  await run(call, check, "B", 1, 4, 1, 0, { id: "eq", title: "Equal masses swap velocities", start: t0 });
});
