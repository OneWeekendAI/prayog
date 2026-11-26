// u04: Kepler's laws. Two RK4 orbits (a = 2 and a = 3) with equal-area wedges; T^2 = 4 pi^2 a^3 / (G M) checked by CAS.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";

const GM = 4 * Math.PI ** 2;
await lesson("eval/u04", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Kepler's laws", length: "35", audience: "university" }));
  await call("scene_new", { title: "Kepler's laws", aspect: "16:9", audience: "university" });
  const segs = []; let start = 0;
  for (const [i, [a, e, orbits]] of [[2, 0.5, 2], [3, 0.5, 1.5]].entries()) {
    const id = `k${i + 1}`;
    const r = await call("recipe_kepler_orbit", { a, e, orbits, wedges: 3, gm: GM, id, title: i ? "Kepler's third law: a = 3 m" : "Kepler's laws: ellipse and equal areas", captions: false, start });
    const d = r.data;
    log(`a=${a} data: ` + JSON.stringify(d).slice(0, 600));
    await check(`T^2 = 4 pi^2 a^3/GM (a=${a})`, "4*pi^2*a^3/GM", { a, GM }, d.period ** 2, 5e-3);
    await check(`T = 2 pi sqrt(a^3/GM) (a=${a})`, "2*pi*sqrt(a^3/GM)", { a, GM }, d.period_kepler);
    await check(`T^2/a^3 = 4 pi^2/GM (a=${a})`, "4*pi^2/GM", { GM }, d.t2_over_a3, 5e-3);
    if (d.energy_drift > 1e-3) throw new Error("energy drift");
    segs.push({ a, T: d.period, ratio: d.t2_over_a3, s: start, e: d.end });
    const sm = await call("scene_summary", {});
    for (const o of sm.data.objects.map((x) => x.id).filter((x) => x.startsWith(id))) { try { await call("anim_fade_out", { target: o, start: d.end, duration: 0.5 }); } catch { /* not fadeable */ } }
    start = d.end + 0.6;
  }
  const [s1, s2] = segs;
  await caption("c1", "Law 1: the planet moves on an ellipse with the Sun at one focus.", s1.s + 0.6, s1.s + 5.5);
  await caption("c2", "Law 2: equal times sweep equal areas, so it speeds up near the Sun.", s1.s + 5.7, s1.s + 11.5);
  await caption("c3", `Law 3: a = ${s1.a} m gives T = ${s1.T.toFixed(2)} s, T²/a³ = ${s1.ratio.toFixed(3)}.`, s1.s + 11.7, s1.e - 0.3);
  await caption("c4", `A bigger orbit, a = ${s2.a} m: T = ${s2.T.toFixed(2)} s, T²/a³ = ${s2.ratio.toFixed(3)} again.`, s2.s + 0.6, s2.s + 8);
  await caption("c5", "T² = 4π² a³ / (G M): the same constant for every orbit round this Sun.", s2.s + 8.2, s2.e - 0.3);
});
