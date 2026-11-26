// Physics sample lesson 2: a spring-mass oscillator. Built only through MCP tool calls.
import { lesson } from "../lib.mjs";

const m = 1, k = 4, A = 1;
await lesson("spring", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "Spring and simple harmonic motion", aspect: "16:9" });
  await call("text_title", { id: "title", text: "Mass on a spring" });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0.5 });
  await call("phys_world", { x_max: 12, y_max: 2.4, rect: [80, 90, 1120, 224], scale_bar: false, start: 0.3 });
  const p = await call("phys_shm", { id: "sp", mass: m, k, amplitude: A, periods: 4, time_scale: 2.6 / (2 * Math.PI * Math.sqrt(m / k)), graph_rect: [80, 400, 1120, 200], start: 0.4 });
  const d = p.data;
  log(`T ${d.period} s, omega ${d.omega}, vmax ${d.max_speed}`);
  await check("T = 2 pi sqrt(m/k)", "2*pi*sqrt(m/k)", { m, k }, d.period);
  await check("omega = sqrt(k/m)", "sqrt(k/m)", { m, k }, d.omega);
  await check("v_max = A sqrt(k/m)", "A*sqrt(k/m)", { A, m, k }, d.max_speed);
  await caption("c1", `A ${m} kg block on a spring (k = ${k} N/m) is pulled ${A} m and released.`, 0.4, 4.8);
  await caption("c2", `T = 2π√(m/k) = ${d.period.toFixed(2)} s: it repeats every ${d.period.toFixed(2)} s.`, 4.9, 8.1);
  await caption("c3", `Fastest at equilibrium: v_max = Aω = ${d.max_speed.toFixed(1)} m/s.`, 8.2, 11.4);
});
