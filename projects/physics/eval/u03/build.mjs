// u03: standing waves on a string fixed at both ends, L = 3 m, harmonics n = 1, 2, 3 in ONE shared world (phys_wave `n` + `length`).
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";

const ids = (n) => ["w1", "r", "l", "gap", "gap_lbl", "info", ...(n < 3 ? ["amp", "amp_lbl"] : []), ...Array.from({ length: n + 1 }, (_, i) => `n${i + 1}`), ...Array.from({ length: n }, (_, i) => `a${i + 1}`)].map((x) => `s${n}_${x}`);
const L = 3, v = 6, A = 0.45, SEG = 10.5;
await lesson("eval/u03", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Standing waves on a string", length: "35", audience: "university" }));
  await call("scene_new", { title: "Standing waves on a string", aspect: "16:9", audience: "university" });
  await call("text_title", { id: "title", text: `Standing waves on a string, L = ${L} m` });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { id: "w", x_max: L, y_min: -1.5, y_max: 1.5, rect: [60, 90, 1160, 420], y_axis: false, ground: false, scale_bar: false, start: 0 });
  await call("anim_fade_in", { target: "w_xlab", start: 0, duration: 0 });
  let start = 0;
  for (const n of [1, 2, 3]) {
    const lam = 2 * L / n, f = v / lam;
    const r = await call("phys_wave", { id: `s${n}`, world: "w", mode: "standing", n, length: L, amplitude: A, frequency: f, periods: Math.round(f * (SEG - 1)), duration: SEG - 1, start, fade_out: n < 3, marks: n < 3 });
    const d = r.data; log(`n=${n}: ` + JSON.stringify(d).slice(0, 400));
    await check(`lambda_${n} = 2L/n`, "2*L/n", { L, n }, d.wavelength ?? lam);
    await check(`f_${n} = v/lambda`, "v/(2*L/n)", { v, L, n }, f);
    await check(`nodes ${n + 1}`, "n+1", { n }, d.nodes.filter((x) => x <= L + 1e-6).length);
    const xa = L / (2 * n); // first antinode
    const yx = d.y_expr.replaceAll("x", `(${xa})`);
    for (const id of ids(n)) await call("anim_fade_in", { target: id, start, duration: 0 });
    await call("text_value", { id: `ro${n}`, template: `n = ${n}   λ = ${lam} m   f = ${f} Hz\ny(first antinode) = {${yx}:.2f} m`, at: [60, 560], size: 30, align: "left", reveal: false });
    await call("anim_fade_in", { target: `ro${n}`, start, duration: 0 });
    const segEnd = n < 3 ? d.chain_start : d.end;
    await call("anim_fade_out", { target: `ro${n}`, start: segEnd - 0.4, duration: 0.3 });
    await caption(`c${n}`, n === 1 ? `Fixed ends are nodes: L = λ/2, so λ = 2L = ${lam} m, f = v/λ = ${f} Hz.` : `n = ${n}: L = ${n} λ/2, so λ = 2L/${n} = ${lam} m, f = v/λ = ${f} Hz.`, start + 0.3, segEnd - 0.6);
    start = segEnd + 0.35;
  }
});
