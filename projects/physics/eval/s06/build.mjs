import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";
const m = 5, ang = 30, mu = 0.2, g = 9.81, ang2 = 45;
await lesson("eval/s06", async ({ call, check, caption, log, prompt, here }) => {
  const text = await prompt("make_physics_lesson", { topic: "The inclined plane", length: "30", audience: "high school" });
  writeFileSync(join(here, "prompt.txt"), text);
  await call("scene_new", { title: "The inclined plane", aspect: "16:9", audience: "secondary" });
  const r = await call("recipe_inclined_plane", { id: "r1", mass: m, angle: ang, mu, g, title: "The inclined plane", duration: 28, fade_out: true, size: 1 });
  const d = r.data;
  const rad = (a) => `${a}*pi/180`;
  await check("W = m g", "m*g", { m, g }, d.weight);
  await check("N = m g cos t", `m*g*cos(${rad(ang)})`, { m, g }, d.normal);
  await check("f = mu N", `mu*m*g*cos(${rad(ang)})`, { m, g, mu }, d.friction);
  await check("mg sin t", `m*g*sin(${rad(ang)})`, { m, g }, d.weight_along_slope);
  await check("a = g(sin t - mu cos t)", `g*(sin(${rad(ang)})-mu*cos(${rad(ang)}))`, { g, mu }, Math.abs(d.acceleration));
});
