// Physics sample lesson 3: a pendulum with energy bars (RK4 for the 30 degree swing). MCP tool calls only.
import { lesson } from "../lib.mjs";

const L = 2, ang = 30, g = 9.81;
await lesson("pendulum", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "The pendulum", aspect: "16:9" });
  await call("text_title", { id: "title", text: "The pendulum" });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0.5 });
  await call("phys_world", { x_min: -4, x_max: 4, y_max: 3.2, g, rect: [60, 100, 760, 304], start: 0.3 });
  const p = await call("phys_pendulum", { id: "pd", length: L, angle: ang, periods: 3, time_scale: 1.143, energy_bars: true, bars_rect: [900, 110, 300, 300], start: 0.4 });
  const d = p.data;
  log(`mode ${d.mode}, T ${d.period} s, small-angle ${d.period_small_angle} s, drift ${d.energy_drift}`);
  await check("T0 = 2 pi sqrt(L/g)", "2*pi*sqrt(L/g)", { L, g }, d.period_small_angle);
  await check("E = m g L (1 - cos a)", "m*g*L*(1-cos(a*pi/180))", { m: 1, g, L, a: ang }, d.total_energy);
  if (d.energy_drift > 1e-3) throw new Error("energy drift too large");
  await caption("c1", `A ${L} m pendulum is released from ${ang}°.`, 0.4, 2.8);
  await caption("c2", `Small swings: T ≈ 2π√(L/g) = ${d.period_small_angle.toFixed(2)} s. At ${ang}° it is ${d.period.toFixed(2)} s.`, 2.9, 6.7);
  await caption("c3", "Energy swaps between PE and KE; total is constant.", 6.8, d.end);
});
