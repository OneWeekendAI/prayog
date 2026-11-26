import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";
const m = 5, ang = 30, mu = 0.2, g = 9.81, ang2 = 45;
await lesson("eval/s06", async ({ call, check, caption, log, prompt, here }) => {
  const text = await prompt("make_physics_lesson", { topic: "The inclined plane", length: "30", audience: "high school" });
  writeFileSync(join(here, "prompt.txt"), text);
  await call("scene_new", { title: "The inclined plane", aspect: "16:9", audience: "secondary" });
  const r = await call("recipe_inclined_plane", { id: "r1", mass: m, angle: ang, mu, g, title: "The inclined plane", fade_out: true });
  const d = r.data;
  const rad = (a) => `${a}*pi/180`;
  // the tool reports acceleration down the slope as a negative number (sign convention): compare magnitude
  await check("W = m g", "m*g", { m, g }, d.weight);
  await check("N = m g cos t", `m*g*cos(${rad(ang)})`, { m, g }, d.normal);
  await check("f = mu N", `mu*m*g*cos(${rad(ang)})`, { m, g, mu }, d.friction);
  await check("mg sin t", `m*g*sin(${rad(ang)})`, { m, g }, d.weight_along_slope);
  await check("a = g(sin t - mu cos t)", `g*(sin(${rad(ang)})-mu*cos(${rad(ang)}))`, { g, mu }, -d.acceleration);
  // part 2: steeper slope, same block, on a clean screen (the first recipe faded itself out)
  const r2 = await call("recipe_inclined_plane", { id: "r2", mass: m, angle: ang2, mu, g, title: "A steeper slope", start: r.data.end });
  const e = r2.data;
  log(JSON.stringify(e).slice(0, 800));
  await check("a at 45 deg", `g*(sin(${rad(ang2)})-mu*cos(${rad(ang2)}))`, { g, mu }, Math.abs(e.acceleration));
  log("end2 " + e.end);
});
