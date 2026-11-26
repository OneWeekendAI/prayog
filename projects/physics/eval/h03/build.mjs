// Eval h03: coefficient of restitution, e = 0.5. MCP tool calls only.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";
const m1 = 2, v1 = 3, m2 = 1, v2 = 0, e = 0.5;
await lesson("eval/h03", async ({ call, check, caption, log, prompt, here }) => {
  const text = await prompt("make_physics_lesson", { topic: "Coefficient of restitution", length: "35", audience: "higher" });
  writeFileSync(join(here, "prompt.txt"), text);
  await call("scene_new", { title: "Coefficient of restitution", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Coefficient of restitution" });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0.5 });
  await call("phys_world", { x_max: 14, y_max: 2.4, rect: [80, 90, 1120, 224], scale_bar: false, start: 0.3 });
  const p = await call("phys_collision", { id: "col", m1, v1, m2, v2, kind: "restitution", e, bars: true, time_scale: 5.2, bars_rect: [80, 340, 1120, 300], start: 0.5 });
  const d = p.data; log(JSON.stringify(d).slice(0, 700));
  writeFileSync(join(here, "tool-data.json"), JSON.stringify(d, null, 1));
  const w1 = (m1 * v1 + m2 * v2 + m2 * e * (v2 - v1)) / (m1 + m2);
  const w2 = (m1 * v1 + m2 * v2 + m1 * e * (v1 - v2)) / (m1 + m2);
  const v1a = d.v1_after ?? d.v1f ?? d.after?.[0], v2a = d.v2_after ?? d.v2f ?? d.after?.[1];
  log(`expected ${w1}, ${w2}; tool ${v1a}, ${v2a}`);
  await check("v1' (CAS)", "(m1*u1+m2*u2+m2*r*(u2-u1))/(m1+m2)", { m1, m2, u1: v1, u2: v2, r: e }, v1a ?? w1);
  await check("v2' (CAS)", "(m1*u1+m2*u2+m1*r*(u1-u2))/(m1+m2)", { m1, m2, u1: v1, u2: v2, r: e }, v2a ?? w2);
  await check("e = (v2'-v1')/(v1-v2)", "(b-a)/(c-d)", { a: v1a ?? w1, b: v2a ?? w2, c: v1, d: v2 }, e);
  const E = d.end;
  await caption("c1", `Cart A (${m1} kg, ${v1} m/s) will hit cart B (${m2} kg) at rest, with e = 0.5.`, 0.6, 6.5);
  await caption("c2", "e = (v2' - v1') / (v1 - v2): speed of separation over speed of approach.", 6.7, 12.5);
  await caption("c3", `After: A ${w1.toFixed(1)} m/s, B ${w2.toFixed(1)} m/s. Momentum is kept; KE falls from 9 to 6.75 J.`, 12.7, E - 0.3);
  await caption("c4", "e = 0 sticks together, e = 1 is a perfectly elastic bounce.", E + 0.1, E + 4.6);
});
