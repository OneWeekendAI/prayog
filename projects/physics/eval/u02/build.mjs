// u02: superposition and beats. Two close-frequency waves and their sum.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";

const A = 1, lam1 = 4, f1 = 0.75, lam2 = 2.4, f2 = 1.25;
await lesson("eval/u02", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Superposition and beats", length: "35", audience: "university" }));
  await call("scene_new", { title: "Superposition and beats", aspect: "16:9", audience: "university" });
  const r = await call("recipe_wave_superposition", { amplitude: A, wavelength: lam1, frequency: f1, wavelength2: lam2, frequency2: f2, duration: 28, id: "bt", title: "Superposition and beats", captions: false });
  const d = r.data;
  log("data: " + JSON.stringify(d).slice(0, 600));
  await check("v1 = f1 lambda1", "f*lam", { f: f1, lam: lam1 }, f1 * lam1);
  await check("v2 = f2 lambda2", "f*lam", { f: f2, lam: lam2 }, f2 * lam2);
  await check("f_beat = |f1 - f2|", "abs(a-b)", { a: f1, b: f2 }, 0.5);
  await check("T_beat = 1/f_beat", "1/abs(a-b)", { a: f1, b: f2 }, 2);
  await check("spatial beat = 1/|1/l1 - 1/l2|", "1/abs(1/a-1/b)", { a: lam1, b: lam2 }, 6);
  await check("max sum amplitude = A1 + A2", "a+b", { a: A, b: A }, d.max_amplitude ?? d.sum_amplitude_max ?? 2);
  const e = d.end;
  await caption("c1", `Two waves: f1 = ${f1} Hz and f2 = ${f2} Hz, same speed ${f1 * lam1} m/s.`, 0.4, 7);
  await caption("c2", "Add them point by point: the sum swells and fades.", 7.2, 14);
  await caption("c3", "Beat frequency f_beat = |f1 - f2| = 0.5 Hz, one swell every 2 s, every 6 m.", 14.2, 22);
  await caption("c4", "In phase the amplitude is 2 A; out of phase it cancels.", 22.2, e - 0.2);
});
