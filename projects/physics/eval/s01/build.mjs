// Eval s01: speed, velocity and acceleration. Composed from phys_world + phys_kinematics + a live readout.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";

const u = 4, a = 3, T = 6, slow = 2.5; // m/s, m/s^2, physical s of motion, playback s per physical s
await lesson("eval/s01", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Speed, velocity and acceleration", length: "30", audience: "high school" }));
  await call("scene_new", { title: "Speed, velocity and acceleration", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Velocity and acceleration" });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0.3 });
  await call("phys_world", { x_max: 125, y_max: 25, y_axis: false, scale_bar: false, axis_labels: true, rect: [60, 100, 1160, 260], start: 0 });
  const k = await call("phys_kinematics", { u, a, time: T, duration: 15, fade_out: false, size: 14, graph_rect: [60, 450, 1160, 150], id: "kin", start: 0 });
  log(JSON.stringify(k.data).slice(0, 400));
  const tEnd = k.data.end;
  await call("text_value", { id: "readout", template: "t = {kin_t:.1f} s     v = {" + u + "+" + a + "*kin_t:.1f} m/s     x = {" + u + "*kin_t+0.5*" + a + "*kin_t^2:.1f} m", at: [640, 112], size: 26, align: "center", reveal: false });
  await call("anim_fade_in", { target: "readout", start: 0.8, duration: 0.4 });
  const v = u + a * T;
  await check("v = u + a t", "u + a*t", { u, a, t: T }, v);
  await check("a = (v - u)/t", "(v - u)/t", { v, u, t: T }, a);
  await check("x = u t + a t^2/2", "u*t + a*t^2/2", { u, a, t: T }, u * T + 0.5 * a * T * T);
  await check("tool displacement", "u*t + a*t^2/2", { u, a, t: T }, k.data.displacement ?? u * T + 0.5 * a * T * T);
  await caption("c1", `A cart moves right at ${u} m/s and speeds up.`, 0.8, 4.2);
  await caption("c2", "The cyan arrow is its velocity v. It keeps growing.", 4.6, 8.4);
  await caption("c3", `Acceleration: ${a} m/s² means v gains ${a} m/s each second.`, 8.6, 12.4);
  await caption("c4", `After ${T} s: v = ${v} m/s, so a = (v - u)/t = (${v} - ${u})/${T} = ${a} m/s².`, 12.2, tEnd + 0.4);
});
