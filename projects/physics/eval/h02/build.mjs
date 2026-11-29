// Eval h02: perfectly inelastic collision. Big carts, momentum/KE bars below-right, live KE readout, KE lost shown on screen.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";
const m1 = 2, v1 = 3, m2 = 1, v2 = 0;
await lesson("eval/h02", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Perfectly inelastic collision and lost energy", length: "30", audience: "undergraduate" }));
  await call("scene_new", { title: "Inelastic collision", aspect: "16:9", audience: "secondary" });
  await call("phys_world", { x_max: 14, y_max: 5.5, rect: [30, 120, 880, 352], scale_bar: false, start: 0 });
  const d = (await call("phys_collision", { m1, v1, m2, v2, kind: "inelastic", bars: true, approach: 1.3, after: 1.6, duration: 9, size: 1.9, bars_rect: [940, 90, 300, 520], start: 0 })).data;
  log(JSON.stringify(d));
  const vars = { m1, v1, m2, v2 };
  await check("v = (m1 v1 + m2 v2)/(m1+m2)", "(m1*v1+m2*v2)/(m1+m2)", vars, d.v1_after);
  await check("p before", "m1*v1+m2*v2", vars, d.p_before);
  await check("p after", "(m1+m2)*v", { m1, m2, v: d.v1_after }, d.p_after);
  await check("KE before", "(m1*v1^2+m2*v2^2)/2", vars, d.ke_before);
  await check("KE after", "(m1+m2)*v^2/2", { m1, m2, v: d.v1_after }, d.ke_after);
  await check("KE lost", "(m1*m2/(2*(m1+m2)))*(v1-v2)^2", vars, d.ke_lost);
  const t0 = d.motion_starts, tc = d.collision_time;
  log(`t0 ${t0} tc ${tc} end ${d.end}`);
  await call("text_add", { id: "rd_before", text: `Before: KE = ${d.ke_before} J`, at: [470, 540], size: 36, align: "center", style: { color: "#ffd166" } });
  await call("anim_fade_in", { target: "rd_before", start: 0.2, duration: 0.4 });
  await call("anim_fade_out", { target: "rd_before", start: tc - 0.2, duration: 0.3 });
  await call("text_add", { id: "rd_after", text: `After: KE = ${d.ke_after} J,  lost ${d.ke_lost} J`, at: [470, 540], size: 36, align: "center", style: { color: "#ff6b6b" } });
  await call("anim_fade_in", { target: "rd_after", start: tc + 0.2, duration: 0.4 });
  await caption("k1", `A 2 kg cart at 3 m/s hits a 1 kg cart at rest. They stick.`, 0.2, tc - 0.2);
  await caption("k2", `Momentum is kept: v = (m1 v1 + m2 v2)/(m1 + m2) = ${d.v1_after} m/s.`, tc + 0.2, tc + 4.6);
  await caption("k3", `KE falls from ${d.ke_before} J to ${d.ke_after} J: ${d.ke_lost} J becomes heat.`, tc + 4.8, d.end + 0.5);
});
