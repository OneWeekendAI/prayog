// Physics lesson 4: Newton's second law. Built through the make_physics_lesson flow: the prompt's steps, one
// recipe call, CAS checks of the returned numbers, lint, contact sheet, export. MCP tool calls only.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../lib.mjs";

const m = 2, F = 10, T = 2;
await lesson("newton", async ({ call, check, log, prompt, here }) => {
  // step 0: the prompt a client gets (kept next to the scene as the plan it was built from)
  const text = await prompt("make_physics_lesson", { topic: "Newton's second law", length: "12", audience: "high school" });
  writeFileSync(join(here, "prompt.txt"), text);
  log(`prompt: ${text.length} chars, mentions recipe_newton_second_law: ${text.includes("recipe_newton_second_law")}`);
  await call("scene_new", { title: "Newton's second law", aspect: "16:9", audience: "secondary" });
  // step 3: build with the recipe (title, world, block, F and a arrows, captions)
  const r = await call("recipe_newton_second_law", { mass: m, force: F, time: T, title: "Newton's second law" });
  const d = r.data;
  log(`a ${d.acceleration} m/s^2, v ${d.velocity} m/s, s ${d.distance} m, ends ${d.end}`);
  // step 4: every returned number checked with the CAS
  await check("a = F/m", "F/m", { F, m }, d.acceleration);
  await check("v = a t", "(F/m)*t", { F, m, t: T }, d.velocity);
  await check("s = 1/2 a t^2", "0.5*(F/m)*t^2", { F, m, t: T }, d.distance);
});
