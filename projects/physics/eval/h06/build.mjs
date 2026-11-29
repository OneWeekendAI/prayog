// Eval h06: mass on a spring (SHM). MCP tool calls only; recipe with duration.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";
const m = 0.5, k = 8, A = 3;
await lesson("eval/h06", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Mass on a spring, simple harmonic motion", length: "35", audience: "higher" }));
  await call("scene_new", { title: "Mass on a spring", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Mass on a spring: T = 2π√(m/k)" });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { id: "w", x_min: 0, x_max: 10, y_min: 0, y_max: 2.6, rect: [60, 80, 1160, 300], ground: true, y_axis: false, axis_labels: true, scale_bar: false, start: 0 });
  const p = await call("phys_shm", { id: "sp", world: "w", body: "spring_end", mass: m, k, amplitude: A, x_eq: 5.2, block_size: 1.5, periods: 3, duration: 24, graph_rect: [80, 490, 1120, 160], readout: "t = {t:.1f} s   x = {x:.2f} m   v = {v:.2f} m/s", start: 0 });
  const d = p.data; const ms = d.motion_starts ?? 0.8, end = d.end ?? 25;
  await caption("c1", `A ${m} kg block on a spring, k = ${k} N/m, is pulled ${A} m and let go.`, 0.1, ms + 4.3);
  await caption("c2", `T = 2π√(m/k) = ${(2*Math.PI*Math.sqrt(m/k)).toFixed(2)} s: it repeats every ${(2*Math.PI*Math.sqrt(m/k)).toFixed(2)} s.`, ms + 4.5, ms + 10);
  await caption("c3", `Fastest at equilibrium: v_max = Aω = ${A*Math.sqrt(k/m)} m/s.`, ms + 10.2, end); log(JSON.stringify(d).slice(0, 500));
  writeFileSync(join(here, "tool-data.json"), JSON.stringify(d, null, 1));
  await check("T = 2 pi sqrt(m/k)", "2*pi*sqrt(m/k)", { m, k }, d.period);
  await check("omega = sqrt(k/m)", "sqrt(k/m)", { m, k }, d.omega);
  await check("v_max = A omega", "A*sqrt(k/m)", { A, m, k }, d.max_speed);
  await check("f = 1/T", "1/(2*pi*sqrt(m/k))", { m, k }, 1 / d.period);
});
