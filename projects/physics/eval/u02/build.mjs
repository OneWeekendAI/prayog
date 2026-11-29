// u02: superposition and beats. Two close-frequency waves and their sum.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";

const A = 1, lam1 = 4, f1 = 0.75, lam2 = 2.4, f2 = 1.25;
await lesson("eval/u02", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Superposition and beats", length: "35", audience: "university" }));
  await call("scene_new", { title: "Superposition and beats", aspect: "16:9", audience: "university" });
  await call("text_title", { id: "title", text: "Superposition and beats" });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0.05 });
  await call("phys_world", { id: "bw", x_max: 12, y_min: -3, y_max: 3, rect: [40, 70, 1200, 470], y_axis: false, start: 0, scale_bar: false, axis_labels: true });
  const r = await call("phys_wave", { id: "bt", world: "bw", mode: "superposition", amplitude: A, wavelength: lam1, frequency: f1, wavelength2: lam2, frequency2: f2, periods: 3, duration: 20, start: 0, marks: false });
  const d = r.data;
  log("data: " + JSON.stringify(d).slice(0, 600));
  const yx = d.y_expr.replaceAll("x", "(6)");
  await call("text_value", { id: "ro", template: `t = {${d.time}*1:.1f} s\ny(x = 6 m) = {${yx}:.2f} m`, at: [60, 575], size: 30, align: "left", reveal: false });
  await call("text_add", { id: "ro2", text: "f_beat = |f1 - f2| = 0.5 Hz  (T = 2 s)", at: [700, 575], size: 30, align: "left", reveal: false });
  await call("anim_fade_in", { target: "ro", start: 0, duration: 0.05 });
  await call("anim_fade_in", { target: "ro2", start: 11, duration: 0.5 });
  await check("v1 = f1 lambda1", "f*lam", { f: f1, lam: lam1 }, f1 * lam1);
  await check("v2 = f2 lambda2", "f*lam", { f: f2, lam: lam2 }, f2 * lam2);
  await check("f_beat = |f1 - f2|", "abs(a-b)", { a: f1, b: f2 }, 0.5);
  await check("T_beat = 1/f_beat", "1/abs(a-b)", { a: f1, b: f2 }, 2);
  await check("spatial beat = 1/|1/l1 - 1/l2|", "1/abs(1/a-1/b)", { a: lam1, b: lam2 }, 6);
  await check("max sum amplitude = A1 + A2", "a+b", { a: A, b: A }, d.max_sum_amplitude);
  const e = d.end; log("end "+e+" "+d.motion_starts);
  await caption("c1", `Two waves: f1 = ${f1} Hz and f2 = ${f2} Hz, same speed ${f1 * lam1} m/s.`, 0.3, 6);
  await caption("c2", "Add them point by point: the sum swells and fades.", 6.3, 11);
  await caption("c3", "Beat frequency f_beat = |f1 - f2| = 0.5 Hz, one swell every 2 s, every 6 m.", 11.3, 16.9);
  await caption("c4", "In phase the sum is 2 A; out of phase it cancels.", 17.1, e);
});
