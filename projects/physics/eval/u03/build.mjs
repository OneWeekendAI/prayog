// u03: standing waves on a string of fixed length L = 3 m, n = 2, 3, 4 (phys_wave needs the world >= one wavelength, so the fundamental n=1, lambda=2L, cannot be drawn on a world of width L). phys_world (x 0..L) + phys_wave standing, one per harmonic, one shared world.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";

const L = 3, v = 6, A = 1, T = 9.6;
await lesson("eval/u03", async ({ call, check, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Standing waves on a string", length: "35", audience: "university" }));
  await call("scene_new", { title: "Standing waves on a string", aspect: "16:9", audience: "university" });
  let start = 0;
  for (const n of [2, 3, 4]) {
    const lam = 2 * L / n, f = v / lam;
    await check(`lambda_${n} = 2L/n`, "2*L/n", { L, n }, lam);
    await check(`f_${n} = v/lambda_${n}`, "v/(2*L/n)", { v, L, n }, f);
    const tt = await call("text_title", { id: `t${n}`, text: `Harmonic n = ${n} on a string of length L = ${L} m` });
    await call("anim_fade_in", { target: `t${n}`, start, duration: 0.01 });
    const wd = await call("phys_world", { id: `w${n}`, x_max: L, y_min: -4, y_max: 4, rect: [90, 110, 1100, 440], ground: false, scale_bar: false, start });
    const r = await call("phys_wave", { id: `s${n}`, world: `w${n}`, mode: "standing", amplitude: A, wavelength: lam, frequency: f, periods: Math.round(f * (T - 1.2)), duration: T - 1.2, start });
    const d = r.data;
    log(`n=${n}: ` + JSON.stringify(d).slice(0, 500));
    await check(`nodes in 0..L: ${n + 1}`, "n+1", { n }, d.nodes.filter((x) => x <= L + 1e-6).length);
    await call("text_caption", { id: `c${n}`, text: `n = ${n}: L = ${n} λ/2, so λ = 2L/${n} = ${lam} m, f = v/λ = ${f} Hz.` });
    await call("anim_fade_in", { target: `c${n}`, start: start + 1.0, duration: 0.4 });
    await call("anim_fade_out", { target: `c${n}`, start: start + T - 0.5, duration: 0.4 });
    const objs = [...(wd.created ?? []), ...(r.created ?? []), `t${n}`];
    for (const o of objs) await call("anim_fade_out", { target: o, start: start + T - 0.4, duration: 0.3 });
    start += T;
  }
});
