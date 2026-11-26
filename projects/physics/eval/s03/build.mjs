// Eval s03: projectile range and the 45 degree angle. Three phys_projectile launches (30, 45, 60 deg) in one world.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";

const v = 20, g = 9.81, angles = [30, 45, 60];
await lesson("eval/s03", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Projectile range and the 45 degree angle", length: "35", audience: "high school" }));
  await call("scene_new", { title: "Projectile range and the 45 degree angle", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Range depends on the launch angle" });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0.5 });
  await call("phys_world", { x_max: 45, y_max: 18, g, start: 0.2 });
  const res = [];
  const slow = 5;
  for (const a of angles) {
    // all three launched together
    const r = await call("phys_projectile", { id: `b${a}`, speed: v, angle: a, time_scale: slow, size: 0.8, markers: a !== 60, start: 1.2 });
    res.push(r.data);
    log(`angle ${a}: ${JSON.stringify(r.data).slice(0, 300)}`);
  }
  const end = Math.max(...res.map((d) => d.end));
  for (let i = 0; i < angles.length; i++) {
    const a = angles[i], d = res[i];
    await check(`range at ${a} deg`, "v^2*sin(2*a*pi/180)/g", { v, a, g }, d.range);
  }
  await check("R(30) = R(60)", "v^2*sin(2*60*pi/180)/g", { v, g }, res[0].range);
  await check("R(45) = v^2/g (maximum)", "v^2/g", { v, g }, res[1].range);
  await caption("c1", `Three launches at ${v} m/s: 30, 45 and 60 degrees.`, 0.4, 5);
  await caption("c2", "Low angles go flat and far, high angles go tall and short.", 5.1, 9.5);
  await caption("c3", "Range: R = v^2 sin(2 theta) / g.", 9.6, 14);
  await caption("c3b", `30 and 60 degrees both land at ${res[0].range.toFixed(1)} m.`, 14.1, 18.8);
  await caption("c4", `45 degrees is the longest: R = v^2 / g = ${res[1].range.toFixed(1)} m.`, 18.9, 24);
});
