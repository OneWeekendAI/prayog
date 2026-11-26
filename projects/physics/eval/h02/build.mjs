import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";
const m1 = 2, v1 = 3, m2 = 1, v2 = 0;
await lesson("eval/h02", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Perfectly inelastic collision and lost energy", length: "30", audience: "undergraduate" }));
  await call("scene_new", { title: "Inelastic collision", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Perfectly inelastic collision" });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0.5 });
  await call("phys_world", { x_max: 12, y_max: 3.5, rect: [80, 190, 700, 204], scale_bar: false, start: 0.2 });
  const d = (await call("phys_collision", { m1, v1, m2, v2, kind: "inelastic", bars: true, bars_rect: [980, 130, 260, 500], time_scale: 9, start: 0.8 })).data;
  log(JSON.stringify(d));
  const vars = { m1, v1, m2, v2 };
  await check("v = (m1 v1 + m2 v2)/(m1+m2)", "(m1*v1+m2*v2)/(m1+m2)", vars, d.v1_after);
  await check("p before", "m1*v1+m2*v2", vars, d.p_before);
  await check("p after", "(m1+m2)*v", { m1, m2, v: d.v1_after }, d.p_after);
  await check("KE before", "(m1*v1^2+m2*v2^2)/2", vars, d.ke_before);
  await check("KE after", "(m1+m2)*v^2/2", { m1, m2, v: d.v1_after }, d.ke_after);
  await check("KE lost", "(m1*m2/(2*(m1+m2)))*(v1-v2)^2", vars, d.ke_lost);
  const tc = d.motion_starts + (d.collision_time - d.motion_starts) / 1; // collision moment (scene time)
  await caption("k1", `2 kg at 3 m/s hits a 1 kg cart at rest. They stick together.`, 1.0, d.motion_starts + 3);
  await caption("k2", `Momentum is conserved: v = (m1 v1 + m2 v2)/(m1 + m2) = ${d.v1_after} m/s.`, d.collision_time, d.collision_time + 5.5);
  await caption("k3", `But KE falls from ${d.ke_before} J to ${d.ke_after} J: ${d.ke_lost} J becomes heat and deformation.`, d.collision_time + 6, d.collision_time + 13);
});
