// Eval s02: free fall and the equations of motion. Composed from phys_world/phys_body/phys_vector + a time variable.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";

const g = 9.81, T = 3, slow = 4.5, h = 0.5 * g * T * T;
await lesson("eval/s02", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Free fall and the equations of motion", length: "30", audience: "high school" }));
  await call("scene_new", { title: "Free fall", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Free fall: s = u t + a t² / 2" });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0.5 });
  await call("phys_world", { x_max: 14, y_max: 46, y_min: -8, g, rect: [120, 75, 260, 500], start: 0.2 });
  await call("var_add", { name: "tt", value: 0 });
  const t0 = 3;
  await call("phys_body", { id: "ball", kind: "ball", x: 3, y: `${h.toFixed(3)}-0.5*${g}*tt^2`, size: 2, start: 0.6 });
  await call("phys_vector", { id: "vel", body: "ball", vx: 0, vy: `-${g}*tt`, kind: "velocity", label: "v", scale: 0.2, start: 1.2, until: t0 + T * slow + 0.3 });
  // distance markers: one per second, appear when the ball passes
  const sec = [];
  for (let n = 1; n <= T; n++) {
    const s = 0.5 * g * n * n;
    sec.push(s);
    await call("phys_body", { id: `mk${n}`, kind: "ball", x: 8, y: Math.max(h - s, 0.5), size: 1.2, color: "#9be28a", label: `${n} s: ${s.toFixed(1)} m`, start: t0 + n * slow - 0.2 });
  }
  await call("text_value", { id: "readout", template: "t = {tt:.1f} s\nv = {" + g + "*tt:.1f} m/s\ns = {0.5*" + g + "*tt^2:.1f} m", at: [700, 250], size: 34, align: "left", reveal: false });
  await call("anim_fade_in", { target: "readout", start: 1.0, duration: 0.4 });
  await call("anim_tween_var", { var: "tt", to: T, from: 0, start: t0, duration: T * slow, ease: "linear" });
  for (let n = 1; n <= T; n++) {
    await check(`s at ${n} s = g t^2/2`, "0.5*g*t^2", { g, t: n }, sec[n - 1]);
  }
  await check("v at 3 s = g t", "g*t", { g, t: T }, g * T);
  await check("s = u t + a t^2/2 (u = 0, a = g)", "0*t + g*t^2/2", { g, t: T }, h);
  await check("distances in ratio 1 : 4 : 9", "0.5*g*9/(0.5*g*1)", { g }, 9);
  const tEnd = t0 + T * slow;
  await caption("c1", `A ball is dropped from rest, ${h.toFixed(1)} m up.`, 0.8, 4.8);
  await caption("c2", `Only gravity acts: a = g = ${g} m/s², so v grows ${g} m/s each second.`, 4.9, 10.5);
  await caption("c3", "Distance fallen: s = u t + a t²/2 with u = 0, so s = 4.9 t².", 10.6, 16.4);
  await caption("c4", `1 s: ${sec[0].toFixed(1)} m, 2 s: ${sec[1].toFixed(1)} m, 3 s: ${sec[2].toFixed(1)} m (ratio 1 : 4 : 9).`, 16.5, tEnd + 5.5);
});
