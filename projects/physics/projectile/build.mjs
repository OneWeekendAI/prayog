// Physics sample lesson 1: projectile motion. Built only through MCP tool calls.
import { lesson } from "../lib.mjs";

const v = 20, angle = 45, g = 9.81;
await lesson("projectile", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "Projectile motion", aspect: "16:9" });
  await call("text_title", { id: "title", text: "Projectile motion" });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0.5 });
  await call("phys_world", { x_max: 46, y_max: 12, g, start: 0.3 });
  const p = await call("phys_projectile", { id: "ball", speed: v, angle, time_scale: 2.2, show_components: true, start: 3.0 });
  const d = p.data;
  log(`range ${d.range} m, peak ${d.peak_height} m, flight ${d.flight_time} s`);
  // gravity on the ball (m = 1 kg): the only force
  await call("phys_vector", { id: "gravity", body: "ball", vx: 0, vy: -g, kind: "force", label: "mg", scale: 0.1, start: d.flight_starts, until: d.end - 1.0 });
  // formulas checked with the CAS against the tool's numbers
  await check("range = v^2 sin(2a) / g", "v^2*sin(2*a*pi/180)/g", { v, a: angle, g }, d.range);
  await check("peak = v^2 sin^2(a) / 2g", "v^2*sin(a*pi/180)^2/(2*g)", { v, a: angle, g }, d.peak_height);
  await check("time of flight = 2 v sin(a) / g", "2*v*sin(a*pi/180)/g", { v, a: angle, g }, d.flight_time);
  const slow = 2.2;
  const tPeak = d.flight_starts + d.time_to_peak * slow;
  // every caption is shown for at least what it needs to read, so nothing has to be stretched afterwards
  await caption("c1", `A ball is launched at ${v} m/s, ${angle}° above horizontal.`, 0.4, 4.0);
  await caption("c2", `Gravity pulls down: v_y falls ${g.toFixed(1)} m/s every second.`, d.flight_starts - 0.6, tPeak);
  await caption("c3", `At the peak v_y = 0: H = v² sin²θ / 2g = ${d.peak_height.toFixed(1)} m.`, tPeak + 0.1, tPeak + 3.9);
  await caption("c4", `Range R = v² sin 2θ / g = ${d.range.toFixed(1)} m, after ${d.flight_time.toFixed(2)} s.`, tPeak + 4.0, tPeak + 7.6);
});
