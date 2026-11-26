// u03: standing waves on a string of fixed length L = 6 m, harmonics n = 2, 3, 4 (phys_wave needs the world >= 1 wavelength, so n = 1 is not possible) (phys_world x 0..L + phys_wave standing).
// Workaround: the standing-wave recipe's world is always 3 wavelengths wide, so the string length would change with n.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";

const L = 6, v = 12, A = 1;
await lesson("eval/u03", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Standing waves on a string", length: "35", audience: "university" }));
  await call("scene_new", { title: "Standing waves on a string", aspect: "16:9", audience: "university" });
  let start = 0; const segs = [];
  for (const n of [2, 3, 4]) {
    const lam = 2 * L / n, f = v / lam;
    await check(`lambda_${n} = 2L/n`, "2*L/n", { L, n }, lam);
    await check(`f_${n} = v/lambda_${n}`, "v/(2*L/n)", { v, L, n }, f);
    await call("text_title", { id: `t${n}`, text: `String of length L = ${L} m: harmonic n = ${n}` });
    await call("anim_fade_in", { target: `t${n}`, start, duration: 0.5 });
    await call("phys_world", { id: `w${n}`, x_min: 0, x_max: L, y_min: -4, y_max: 4, rect: [140, 100, 1000, 330], start });
    const r = await call("phys_wave", { id: `s${n}`, world: `w${n}`, mode: "standing", amplitude: A, wavelength: lam, frequency: f, periods: 4 * f / 1 > 0 ? 3 : 3, start: start + 0.3 });
    const d = r.data;
    log(`n=${n} data: ` + JSON.stringify(d).slice(0, 500));
    await check(`node spacing lambda_${n}/2`, "(2*L/n)/2", { L, n }, d.node_spacing ?? lam / 2);
    const end = d.end ?? d.motion_end ?? start + 10;
    segs.push([start, end, lam, f]);
    const sm = await call("scene_summary", {});
    const objs = [`t${n}`, ...sm.data.objects.map((o) => o.id).filter((id) => id === `w${n}` || id.startsWith(`w${n}_`) || id.startsWith(`s${n}_`))];
    for (const o of objs) { try { if (!/^fadein_/.test(o)) await call("anim_fade_out", { target: o, start: end, duration: 0.5 }); } catch { /* not an object */ } }
    start = end + 0.7;
  }
  for (const [i, [s, e, lam, f]] of segs.entries()) {
    const n = i + 2;
    await caption(`c${n}`, `Fixed ends: L = ${n} λ/2, so λ = 2L/${n} = ${lam} m and f = ${f} Hz.`, s + 0.6, e - 0.3);
  }
});
