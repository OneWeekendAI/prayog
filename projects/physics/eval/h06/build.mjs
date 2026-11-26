// Eval h06: mass on a spring (SHM). MCP tool calls only.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";
const m = 0.5, k = 8, A = 1;
await lesson("eval/h06", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Mass on a spring, simple harmonic motion", length: "35", audience: "higher" }));
  await call("scene_new", { title: "Mass on a spring", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Mass on a spring: T = 2π√(m/k)" });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0.5 });
  await call("phys_world", { x_max: 12, y_max: 2.4, rect: [80, 90, 1120, 224], scale_bar: false, start: 0.3 });
  const T0 = 2 * Math.PI * Math.sqrt(m / k);
  const p = await call("phys_shm", { id: "sp", mass: m, k, amplitude: A, periods: 6, time_scale: 4.2 / T0, graph_rect: [80, 400, 1120, 220], start: 0.4 });
  const d = p.data; log(JSON.stringify(d).slice(0, 500));
  writeFileSync(join(here, "tool-data.json"), JSON.stringify(d, null, 1));
  await check("T = 2 pi sqrt(m/k)", "2*pi*sqrt(m/k)", { m, k }, d.period);
  await check("omega = sqrt(k/m)", "sqrt(k/m)", { m, k }, d.omega);
  await check("v_max = A omega", "A*sqrt(k/m)", { A, m, k }, d.max_speed);
  await check("f = 1/T", "1/(2*pi*sqrt(m/k))", { m, k }, 1 / d.period);
  const E = d.end;
  await caption("c1", `A ${m} kg block on a spring (k = ${k} N/m) is pulled ${A} m and released.`, 0.6, 7);
  await caption("c2", `The restoring force F = -kx gives T = 2π√(m/k) = ${d.period.toFixed(2)} s.`, 7.2, 14);
  await caption("c3", `Amplitude does not change T. Fastest at the centre: v_max = Aω = ${d.max_speed.toFixed(1)} m/s.`, 14.2, 21);
  await caption("c4", "Stiffer spring: shorter T. Heavier block: longer T.", 21.2, E + 0.5);
});
