// Eval s05: Newton's second law, F = m a. Three chained recipe runs (baseline, double F, double m), CAS checks.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";

const m = 2, F = 10, T = 2;
await lesson("eval/s05", async ({ call, check, caption, log, prompt, here }) => {
  const text = await prompt("make_physics_lesson", { topic: "Newton's second law", length: "35", audience: "high school" });
  writeFileSync(join(here, "prompt.txt"), text);
  await call("scene_new", { title: "Newton's second law", aspect: "16:9", audience: "secondary" });
  const run = async (id, mass, force, title, start, dur, caps) => (await call("recipe_newton_second_law", { mass, force, time: T, id, title, start, captions: caps, duration: dur, fade_out: true })).data;
  const d1 = await run("n1", m, F, "Newton's second law: F = m a", 0, 12.5, true);
  const d2 = await run("n2", m, 2 * F, "Double the force: double the acceleration", d1.end, 8, false);
  const d3 = await run("n3", 2 * m, F, "Double the mass: half the acceleration", d2.end, 8, false);
  await caption("c2", `Double the force: a = ${2 * F}/${m} = ${d2.acceleration} m/s², twice as big.`, d1.end + 1.5, d2.end - 0.6);
  await caption("c3", `Double the mass: a = ${F}/${2 * m} = ${d3.acceleration} m/s², half as big.`, d2.end + 1.5, d3.end - 0.6);
  log(`a: ${d1.acceleration} ${d2.acceleration} ${d3.acceleration}; ends ${d1.end} ${d2.end} ${d3.end}`);
  await check("a = F/m", "F/m", { F, m }, d1.acceleration);
  await check("a = 2F/m", "F/m", { F: 2 * F, m }, d2.acceleration);
  await check("doubling F doubles a", "2*(F/m)", { F, m }, d2.acceleration);
  await check("v = a t", "(F/m)*t", { F, m, t: T }, d1.velocity);
  await check("s = a t^2/2", "0.5*(F/m)*t^2", { F, m, t: T }, d1.distance);
  await check("doubling m halves a", "F/(2*m)", { F, m }, d3.acceleration);
});
