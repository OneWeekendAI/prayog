// Eval h03: coefficient of restitution, e = 0.5. Big carts, short approach, live e readout and velocities after.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";
const m1 = 2, v1 = 3, m2 = 1, v2 = 0, e = 0.5;
await lesson("eval/h03", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Coefficient of restitution", length: "35", audience: "higher" }));
  await call("scene_new", { title: "Coefficient of restitution", aspect: "16:9", audience: "secondary" });
  await call("phys_world", { x_max: 15, y_max: 5.5, rect: [30, 110, 880, 352], scale_bar: false, start: 0 });
  const d = (await call("phys_collision", { id: "col", m1, v1, m2, v2, kind: "restitution", e, bars: true, bars_rect: [940, 90, 300, 520], approach: 1.2, after: 1.8, duration: 9, size: 1.9, start: 0 })).data;
  log(JSON.stringify(d).slice(0, 900));
  const w1 = (m1 * v1 + m2 * v2 + m2 * e * (v2 - v1)) / (m1 + m2);
  const w2 = (m1 * v1 + m2 * v2 + m1 * e * (v1 - v2)) / (m1 + m2);
  await check("v1' (CAS)", "(m1*u1+m2*u2+m2*r*(u2-u1))/(m1+m2)", { m1, m2, u1: v1, u2: v2, r: e }, d.v1_after);
  await check("v2' (CAS)", "(m1*u1+m2*u2+m1*r*(u1-u2))/(m1+m2)", { m1, m2, u1: v1, u2: v2, r: e }, d.v2_after);
  await check("e = (v2'-v1')/(v1-v2)", "(b-a)/(c-d)", { a: d.v1_after, b: d.v2_after, c: v1, d: v2 }, e);
  const t0 = d.motion_starts, tc = d.collision_time;
  log(`t0 ${t0} tc ${tc} end ${d.end}`);
  await call("text_add", { id: "rd_e", text: `e = ${(d.v2_after - d.v1_after).toFixed(1)} m/s ÷ ${(v1 - v2).toFixed(1)} m/s`, at: [470, 590], size: 38, align: "center", style: { color: "#4ecdc4" } });
  await call("anim_fade_in", { target: "rd_e", start: tc + 0.4, duration: 0.4 });
  await call("text_add", { id: "rd_v", text: `After: A ${w1.toFixed(1)} m/s,  B ${w2.toFixed(1)} m/s`, at: [470, 540], size: 36, align: "center", style: { color: "#ffd166" } });
  await call("anim_fade_in", { target: "rd_v", start: tc + 0.2, duration: 0.4 });
  await caption("c1", `Cart A (${m1} kg, ${v1} m/s) hits cart B (${m2} kg) at rest, with e = 0.5.`, 0.2, tc - 0.2);
  await caption("c2", "e = speed of separation / speed of approach.", tc + 0.2, tc + 3.2);
  await caption("c3", `KE falls from 9 to 6.75 J. e = 0 sticks, e = 1 bounces.`, tc + 3.2, d.end + 1.2);
});
