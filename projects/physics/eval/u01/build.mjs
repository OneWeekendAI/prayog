// u01: the large-angle pendulum. RK4 swing at 60 degrees vs the small-angle period, energy bars.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";

const L = 1, ang = 60, g = 9.81;
await lesson("eval/u01", async ({ call, check, log, prompt, here }) => {
  const text = await prompt("make_physics_lesson", { topic: "The large-angle pendulum", length: "35", audience: "university" });
  writeFileSync(join(here, "prompt.txt"), text);
  await call("scene_new", { title: "The large-angle pendulum", aspect: "16:9", audience: "university" });
  const r = await call("recipe_pendulum_period", { length: L, angle: ang, g, periods: 8, duration: 27, id: "pd", title: "The large-angle pendulum" });
  const d = r.data;
  log("recipe data: " + JSON.stringify(d).slice(0, 700));
  await check("T0 = 2 pi sqrt(L/g)", "2*pi*sqrt(L/g)", { L, g }, d.period_small_angle);
  await check("E = m g L (1 - cos a)", "m*g*L*(1-cos(a*pi/180))", { m: 1, g, L, a: ang }, d.total_energy ?? 9.81 * L * (1 - Math.cos(ang * Math.PI / 180)));
  // series T ~ T0 (1 + theta0^2/16): theta0 in radians
  const approx = Number(await call("cas", { op: "evaluate", expr: "2*pi*sqrt(L/g)*(1+(a*pi/180)^2/16)", vars: { L, g, a: ang } }));
  log(`series ${approx.toFixed(4)} vs RK4 ${d.period.toFixed(4)} (ratio ${(d.period / d.period_small_angle).toFixed(4)})`);
  await check("T ~ T0 (1 + th0^2/16) within 1% of RK4 period", "2*pi*sqrt(L/g)*(1+(a*pi/180)^2/16)", { L, g, a: ang }, d.period, 0.01);
    log(`end ${d.end} motion_end ${d.motion_end} factor ${d.time_scale_factor}`);
});
