// Eval s01: speed, velocity and acceleration. Composed from phys_world/phys_body/phys_vector + a time variable, live readout.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";

const u = 2, a = 2, T = 5, slow = 3; // m/s, m/s^2, s of motion, slow-motion factor
await lesson("eval/s01", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Speed, velocity and acceleration", length: "30", audience: "high school" }));
  await call("scene_new", { title: "Speed, velocity and acceleration", aspect: "16:9", audience: "secondary" });
  log(JSON.stringify((await call("scene_summary", {})).data).slice(0, 400));
  await call("text_title", { id: "title", text: "Velocity and acceleration" });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0.5 });
  await call("phys_world", { x_max: 50, y_max: 7, rect: [80, 100, 1120, 157], start: 0.2 });
  const k = await call("phys_kinematics", { u, a, time: T, time_scale: slow, id: "kin", start: 0.6 });
  const t0 = k.data.motion_starts, tEnd = k.data.end;
  await call("text_value", { id: "readout", template: "t = {kin_t:.1f} s     v = {" + u + "+" + a + "*kin_t:.1f} m/s     x = {" + u + "*kin_t+0.5*" + a + "*kin_t^2:.1f} m", at: [640, 110], size: 26, align: "center", reveal: false });
  await call("anim_fade_in", { target: "readout", start: 1.0, duration: 0.4 });
  const v = u + a * T;
  await check("v = u + a t", "u + a*t", { u, a, t: T }, v);
  await check("a = (v - u)/t", "(v - u)/t", { v, u, t: T }, a);
  await check("x = u t + a t^2/2", "u*t + a*t^2/2", { u, a, t: T }, u * T + 0.5 * a * T * T);
  await caption("c1", `A cart moves right at ${u} m/s and speeds up.`, 0.8, 4.5);
  await caption("c2", "The cyan arrow is its velocity v. It keeps growing.", 5.6, 11);
  await caption("c3", `Acceleration: ${a} m/s² means v gains ${a} m/s each second.`, 11.1, 16);
  await caption("c4", `After ${T} s: v = ${v} m/s, so a = (v - u)/t = (${v} - ${u})/${T} = ${a} m/s².`, 16.1, tEnd + 3);
});
