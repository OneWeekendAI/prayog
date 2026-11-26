import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";
import { fadeAll } from "../_fade.mjs";
const v0 = 15, ang = 20, g = 9.81;
const run = async (call, check, tag, H, extra) => {
  const d = (await call("recipe_projectile_range", { speed: v0, angle: ang, height: H, g, ...extra })).data;
  const vy = `v0*sin(${ang}*pi/180)`;
  const vars = { v0, g, H };
  await check(`${tag} impact speed = sqrt(v0^2+2gH)`, "sqrt(v0^2+2*g*H)", vars, d.impact_speed);
  await check(`${tag} flight time`, `(${vy}+sqrt((${vy})^2+2*g*H))/g`, vars, d.flight_time);
  await check(`${tag} range`, `v0*cos(${ang}*pi/180)*(${vy}+sqrt((${vy})^2+2*g*H))/g`, vars, d.range);
  await check(`${tag} peak`, `H+(${vy})^2/(2*g)`, vars, d.peak_height);
  return d;
};
await lesson("eval/h01", async ({ call, check, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Projectile from a height", length: "30", audience: "undergraduate" }));
  await call("scene_new", { title: "Projectile from a height", aspect: "16:9", audience: "secondary" });
  const d = await run(call, check, "30 m", 30, { title: "Launch from a 30 m cliff" });
  const t0 = d.end + 0.3;
  await fadeAll(call, d.objects, t0 - 0.5, "proj", ["proj_gravity_label"], d.motion_end);
  const e = await run(call, check, "10 m", 10, { id: "low", title: "Same launch from a 10 m cliff", start: t0 });
  log(`impact ${d.impact_speed} vs ${e.impact_speed}`);
});
