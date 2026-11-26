// Eval h05: uniform circular motion. MCP tool calls only.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";
const r = 2, T = 4, m = 1.5;
await lesson("eval/h05", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Uniform circular motion", length: "35", audience: "higher" }));
  await call("scene_new", { title: "Uniform circular motion", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Uniform circular motion" });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0.5 });
  await call("phys_world", { x_min: -4, x_max: 4, y_min: -2.8, y_max: 2.8, rect: [60, 80, 700, 480], scale_bar: false, start: 0.3 });
  const p = await call("phys_circular", { id: "circ", radius: r, period: T, mass: m, revolutions: 3, time_scale: 2.0, force: true, hide_axes: true, start: 0.5 });
  const d = p.data; log(JSON.stringify(d).slice(0, 600));
  writeFileSync(join(here, "tool-data.json"), JSON.stringify(d, null, 1));
  const v = d.speed ?? d.v, a = d.centripetal_acceleration, F = d.centripetal_force;
  await check("v = 2 pi r / T", "2*pi*r/T", { r, T }, v);
  await check("a = v^2 / r", "v^2/r", { v, r }, a);
  await check("a = 4 pi^2 r / T^2", "4*pi^2*r/T^2", { r, T }, a);
  await check("F = m a", "m*a", { m, a }, F);
  const E = d.end;
  await caption("c1", `A ${m} kg body circles at radius ${r} m, one lap every ${T} s.`, 0.6, 7);
  await caption("c2", `Speed is constant: v = 2πr/T = ${v.toFixed(2)} m/s, always along the tangent.`, 7.2, 14);
  await caption("c3", `The direction keeps changing, so a = v²/r = ${a.toFixed(2)} m/s² points to the centre.`, 14.2, 21);
  await caption("c4", `Centripetal force F = m a = ${F.toFixed(2)} N.`, 21.2, E + 0.5);
});
