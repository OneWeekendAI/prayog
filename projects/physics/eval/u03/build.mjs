// u03: standing waves on a string of length L = 3 m: harmonics n = 1, 2, 3 via recipe_standing_wave (duration + fade_out, no helper).
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";

const L = 3, v = 6, A = 1;
await lesson("eval/u03", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Standing waves on a string", length: "35", audience: "university" }));
  await call("scene_new", { title: "Standing waves on a string", aspect: "16:9", audience: "university" });
  let start = 0; const segs = [];
  for (const n of [1, 2, 3]) {
    const lam = 2 * L / n, f = v / lam;
    await check(`lambda_${n} = 2L/n`, "2*L/n", { L, n }, lam);
    await check(`f_${n} = v/lambda_${n}`, "v/(2*L/n)", { v, L, n }, f);
    const r = await call("recipe_standing_wave", { id: `s${n}`, amplitude: A, wavelength: lam, frequency: f, title: `Harmonic n = ${n}`, captions: false, start, duration: 10, fade_out: true });
    const d = r.data;
    log(`n=${n} data: ` + JSON.stringify(d).slice(0, 400));
    await check(`node spacing lambda_${n}/2`, "(2*L/n)/2", { L, n }, d.node_spacing);
    segs.push([start, d.end ?? start + 10, lam, f]);
    start = d.end ?? start + 10;
  }
  for (const [i, [s, e, lam, f]] of segs.entries()) {
    const n = i + 1;
    await caption(`c${n}`, `Fixed ends: L = ${n} λ/2, so λ = 2L/${n} = ${lam} m and f = ${f} Hz.`, s + 3, e - 0.5);
  }
});
