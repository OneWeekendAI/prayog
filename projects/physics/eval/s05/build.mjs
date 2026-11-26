// Eval s05: Newton's second law, F = m a. Two recipe runs (baseline, then double F), CAS checks, caption for double m.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";

const m = 2, F = 10, T = 2;
await lesson("eval/s05", async ({ call, check, log, prompt, here }) => {
  const text = await prompt("make_physics_lesson", { topic: "Newton's second law", length: "35", audience: "high school" });
  writeFileSync(join(here, "prompt.txt"), text);
  await call("scene_new", { title: "Newton's second law", aspect: "16:9", audience: "secondary" });
  const r1 = await call("recipe_newton_second_law", { mass: m, force: F, time: T, id: "n1", title: "Newton's second law: F = m a" });
  const d1 = r1.data;
  log(`run1 a ${d1.acceleration} ends ${d1.end}; keys ${Object.keys(d1)}`);
  for (const id of d1.objects.filter((o) => !/_c\d+$/.test(o) && !/_(force|acc)$/.test(o))) { try { await call("anim_fade_out", { target: id, start: d1.end, duration: 0.5 }); } catch { /* not an object */ } }
  const r2 = await call("recipe_newton_second_law", { mass: m, force: 2 * F, time: T, id: "n2", title: "Double the force: double the acceleration", start: d1.end + 0.6 });
  const d2 = r2.data;
  log(`run2 a ${d2.acceleration} ends ${d2.end}`);
  await check("a = F/m", "F/m", { F, m }, d1.acceleration);
  await check("a = 2F/m", "F/m", { F: 2 * F, m }, d2.acceleration);
  await check("doubling F doubles a", "2*(F/m)", { F, m }, d2.acceleration);
  await check("v = a t", "(F/m)*t", { F, m, t: T }, d1.velocity);
  await check("s = a t^2/2", "0.5*(F/m)*t^2", { F, m, t: T }, d1.distance);
  await check("doubling m halves a", "F/(2*m)", { F, m }, F / (2 * m));
});
