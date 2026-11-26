import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";
const m = 5, ang = 30, mu = 0.2, g = 9.81, ang2 = 45;
await lesson("eval/s06", async ({ call, check, caption, log, prompt, here }) => {
  const text = await prompt("make_physics_lesson", { topic: "The inclined plane", length: "30", audience: "high school" });
  writeFileSync(join(here, "prompt.txt"), text);
  await call("scene_new", { title: "The inclined plane", aspect: "16:9", audience: "secondary" });
  const r = await call("recipe_inclined_plane", { mass: m, angle: ang, mu, g, title: "The inclined plane" });
  const d = r.data;
  const rad = (a) => `${a}*pi/180`;
  // the tool reports acceleration down the slope as a negative number (sign convention): compare magnitude
  await check("W = m g", "m*g", { m, g }, d.weight);
  await check("N = m g cos t", `m*g*cos(${rad(ang)})`, { m, g }, d.normal);
  await check("f = mu N", `mu*m*g*cos(${rad(ang)})`, { m, g, mu }, d.friction);
  await check("mg sin t", `m*g*sin(${rad(ang)})`, { m, g }, d.weight_along_slope);
  await check("a = g(sin t - mu cos t)", `g*(sin(${rad(ang)})-mu*cos(${rad(ang)}))`, { g, mu }, -d.acceleration);
  // part 2: steeper slope, same block; fade the first diagram out
  const t0 = d.end + 0.2;
  for (const o of d.objects) {
    if (o.startsWith("fade")) continue;
    if (/_c\d$/.test(o)) continue;
    await call("anim_fade_out", { target: o, start: t0 - 0.5, duration: 0.5 });
  }
  const f2 = await call("phys_free_body", { id: "steep", mass: m, angle: ang2, mu, g, start: t0 + 0.2 });
  const e = f2.data;
  log(JSON.stringify(e).slice(0, 800));
  const a2 = e.acceleration;
  await check("a at 45 deg", `g*(sin(${rad(ang2)})-mu*cos(${rad(ang2)}))`, { g, mu }, Math.abs(a2));
  await caption("s1", `Steeper slope, ${ang2}°: a = g(sin θ − μ cos θ) = ${Math.abs(a2).toFixed(2)} m/s².`, t0 + 0.5, t0 + 9);
  await caption("s2", `Steeper means more of the weight points down the slope, so a grows.`, t0 + 9.4, t0 + 15);
  log("end2 " + JSON.stringify(e.end));
});
