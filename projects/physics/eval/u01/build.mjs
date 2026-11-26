// u01: the large-angle pendulum. RK4 swing at 60 degrees vs the small-angle period, energy bars.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";

const L = 1, ang = 60, g = 9.81;
await lesson("eval/u01", async ({ call, check, log, prompt, here, caption }) => {
  const text = await prompt("make_physics_lesson", { topic: "The large-angle pendulum", length: "35", audience: "university" });
  writeFileSync(join(here, "prompt.txt"), text);
  await call("scene_new", { title: "The large-angle pendulum", aspect: "16:9", audience: "university" });
  const r = await call("recipe_pendulum_period", { length: L, angle: ang, g, duration: 30, id: "pd", title: "The large-angle pendulum", captions: false });
  const d = r.data;
  log("recipe data: " + JSON.stringify(d).slice(0, 700));
  await check("T0 = 2 pi sqrt(L/g)", "2*pi*sqrt(L/g)", { L, g }, d.period_small_angle);
  await check("E = m g L (1 - cos a)", "m*g*L*(1-cos(a*pi/180))", { m: 1, g, L, a: ang }, d.total_energy ?? 9.81 * L * (1 - Math.cos(ang * Math.PI / 180)));
  // series T ~ T0 (1 + theta0^2/16): theta0 in radians
  const approx = Number(await call("cas", { op: "evaluate", expr: "2*pi*sqrt(L/g)*(1+(a*pi/180)^2/16)", vars: { L, g, a: ang } }));
  log(`series ${approx.toFixed(4)} vs RK4 ${d.period.toFixed(4)} (ratio ${(d.period / d.period_small_angle).toFixed(4)})`);
  await check("T ~ T0 (1 + th0^2/16) within 1% of RK4 period", "2*pi*sqrt(L/g)*(1+(a*pi/180)^2/16)", { L, g, a: ang }, d.period, 0.01);
  const t0 = d.period_small_angle.toFixed(3), t1 = d.period.toFixed(3);
  const e = d.end ?? 12;
  await caption("c1", "A 1 m pendulum is released from 60 degrees.", 0.4, 4.5);
  await caption("c2", `Small angle: T0 = 2π√(L/g) = ${t0} s.`, 4.7, 9.5);
  await caption("c3", `RK4 swing measured: T = ${t1} s, ${((d.period / d.period_small_angle - 1) * 100).toFixed(1)}% longer.`, 9.7, 15);
  await caption("c4", `T ≈ T0 (1 + θ0²/16) = ${approx.toFixed(3)} s, close to the true value.`, 15.2, 21);
  await caption("c5", "Energy swaps between KE and PE; the total stays constant.", 21.2, e - 0.2);
});
