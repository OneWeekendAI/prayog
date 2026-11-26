// Eval s01: speed, velocity and acceleration. Composed from phys_world/phys_body/phys_vector + a time variable, live readout.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";

const u = 2, a = 2, T = 5, slow = 3.6; // m/s, m/s^2, s of motion, slow-motion factor
await lesson("eval/s01", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Speed, velocity and acceleration", length: "30", audience: "high school" }));
  await call("scene_new", { title: "Speed, velocity and acceleration", aspect: "16:9", audience: "secondary" });
  log(JSON.stringify((await call("scene_summary", {})).data).slice(0, 400));
  await call("text_title", { id: "title", text: "Velocity and acceleration" });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0.5 });
  const w = await call("phys_world", { x_max: 40, y_max: 6, start: 0.2 });
  await call("var_add", { name: "tt", value: 0 });
  await call("phys_body", { id: "cart", kind: "cart", x: `${u}*tt+0.5*${a}*tt^2+1`, size: 1.6, label: "cart", start: 0.6 });
  const t0 = 2.5, tEnd = t0 + T * slow;
  await call("phys_vector", { id: "vel", body: "cart", vx: `${u}+${a}*tt`, vy: 0, kind: "velocity", label: "v", scale: 0.45, start: 1.0, until: tEnd + 0.5 });
  await call("phys_vector", { id: "acc", at: [`${u}*tt+0.5*${a}*tt^2+1`, 3.2], vx: a, vy: 0, kind: "acceleration", label: `a = ${a} m/s²`, scale: 1, start: 1.4, until: tEnd + 0.5 });
  await call("text_value", { id: "readout", template: "t = {tt:.1f} s     v = {" + u + "+" + a + "*tt:.1f} m/s     x = {" + u + "*tt+0.5*" + a + "*tt^2:.1f} m", at: [640, 110], size: 26, align: "center", reveal: false });
  await call("anim_fade_in", { target: "readout", start: 1.0, duration: 0.4 });
  await call("anim_tween_var", { var: "tt", to: T, from: 0, start: t0, duration: T * slow, ease: "linear" });
  const v = u + a * T;
  await check("v = u + a t", "u + a*t", { u, a, t: T }, v);
  await check("a = (v - u)/t", "(v - u)/t", { v, u, t: T }, a);
  await check("x = u t + a t^2/2", "u*t + a*t^2/2", { u, a, t: T }, u * T + 0.5 * a * T * T);
  await caption("c1", `A cart moves right at ${u} m/s and speeds up.`, 0.8, 5.5);
  await caption("c2", "The cyan arrow is its velocity v. It keeps growing.", 5.6, 11);
  await caption("c3", `Acceleration: ${a} m/s² means v gains ${a} m/s each second.`, 11.1, 19);
  await caption("c4", `After ${T} s: v = ${v} m/s, so a = (v - u)/t = (${v} - ${u})/${T} = ${a} m/s².`, 19.1, tEnd + 4);
});
