// Eval s03: projectile range and the 45 degree angle. Three recipe_projectile_range runs (30, 60, 45 deg), each on a clean screen.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";

const v = 20, g = 9.81;
await lesson("eval/s03", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Projectile range and the 45 degree angle", length: "35", audience: "high school" }));
  await call("scene_new", { title: "Projectile range and the 45 degree angle", aspect: "16:9", audience: "secondary" });
  const runs = [
    { a: 30, title: "Launch at 30 degrees", duration: 7.2, cap: "30 degrees: low and flat." },
    { a: 60, title: "Launch at 60 degrees", duration: 7.2, cap: "60 degrees: tall and short." },
    { a: 45, title: "Launch at 45 degrees", duration: 13, last: true },
  ];
  const res = {};
  let t = 0;
  for (const r of runs) {
    const o = await call("recipe_projectile_range", { id: `p${r.a}`, speed: v, angle: r.a, g, title: r.title, duration: r.duration, captions: !r.cap, fade_out: !r.last });
    res[r.a] = o.data;
    if (r.cap) { const t0 = o.data.start ?? t; await caption(`cap${r.a}`, `${r.cap} Range ${o.data.range.toFixed(1)} m.`, t + 2.8, t + r.duration - 0.4); }
    t += r.duration;
    log(`angle ${r.a}: ${JSON.stringify(o.data).slice(0, 400)}`);
  }
  for (const a of [30, 45, 60]) {
    await check(`range at ${a} deg`, "v^2*sin(2*a*pi/180)/g", { v, a, g }, res[a].range);
    await check(`peak at ${a} deg`, "v^2*sin(a*pi/180)^2/(2*g)", { v, a, g }, res[a].peak_height);
  }
  await check("R(30) = R(60)", "v^2*sin(2*60*pi/180)/g", { v, g }, res[30].range);
  await check("R(45) = v^2/g (maximum)", "v^2/g", { v, g }, res[45].range);
});
