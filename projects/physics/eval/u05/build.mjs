// u05: orbital energy and circular orbit speed. Circular (e = 0) then elliptical (e = 0.6) orbit, same a; speeds by CAS (vis-viva), cross-checked with the tool's period.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";

const GM = 4 * Math.PI ** 2, a = 2, e = 0.6;
await lesson("eval/u05", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Orbital energy and circular orbit speed", length: "35", audience: "university" }));
  await call("scene_new", { title: "Orbital energy and circular orbit speed", aspect: "16:9", audience: "university" });
  const out = [];
  let start = 0;
  for (const [i, ecc] of [0, e].entries()) {
    const id = `o${i + 1}`;
    const r = await call("recipe_kepler_orbit", { a, e: ecc, orbits: i ? 2 : 3, wedges: 0, gm: GM, id, title: i ? "Elliptical orbit, same a" : "Circular orbit", captions: false, start });
    const d = r.data;
    log(`e=${ecc} data: ` + JSON.stringify(d).slice(0, 400));
    await check(`T = 2 pi sqrt(a^3/GM) (e=${ecc})`, "2*pi*sqrt(a^3/GM)", { a, GM }, d.period, 5e-3);
    if (d.energy_drift > 1e-3) throw new Error("energy drift");
    out.push({ ecc, d, s: start });
    const sm = await call("scene_summary", {});
    for (const o of sm.data.objects.map((x) => x.id).filter((x) => x.startsWith(id))) { try { await call("anim_fade_out", { target: o, start: d.end, duration: 0.5 }); } catch { /* not fadeable */ } }
    start = d.end + 0.6;
  }
  // circular: v = sqrt(GM/r) and v = 2 pi a / T (tool period)
  const [c, el] = out;
  const vc = Math.sqrt(GM / a);
  await check("v = sqrt(GM/r), circular", "sqrt(GM/r)", { GM, r: a }, vc);
  await check("v = 2 pi r / T with the tool's period", "2*pi*r/T", { r: a, T: c.d.period }, vc, 5e-3);
  await check("E = -GM/(2a) (per unit mass)", "-GM/(2*a)", { GM, a }, -GM / (2 * a));
  await check("E = v^2/2 - GM/r on the circle", "v^2/2-GM/r", { v: vc, GM, r: a }, -GM / (2 * a));
  // ellipse: vis-viva at perihelion/aphelion
  const rp = a * (1 - e), ra = a * (1 + e);
  const vp = Math.sqrt(GM * (2 / rp - 1 / a)), va = Math.sqrt(GM * (2 / ra - 1 / a));
  await check("r_p = a(1-e)", "a*(1-ecc)", { a, ecc: e }, rp);
  await check("r_a = a(1+e)", "a*(1+ecc)", { a, ecc: e }, ra);
  await check("v_p = sqrt(GM(2/r_p - 1/a))", "sqrt(GM*(2/r-1/a))", { GM, r: rp, a }, vp);
  await check("v_a = sqrt(GM(2/r_a - 1/a))", "sqrt(GM*(2/r-1/a))", { GM, r: ra, a }, va);
  await check("E at perihelion = -GM/(2a)", "v^2/2-GM/r", { v: vp, GM, r: rp }, -GM / (2 * a));
  await check("E at aphelion = -GM/(2a)", "v^2/2-GM/r", { v: va, GM, r: ra }, -GM / (2 * a));
  await check("r_p v_p = r_a v_a (angular momentum)", "r*v", { r: rp, v: vp }, ra * va);
  await check("elliptical period equals the circular one", "2*pi*sqrt(a^3/GM)", { a, GM }, el.d.period, 5e-3);
  const f = (x) => x.toFixed(2);
  await caption("c1", `Circular orbit, r = ${a} m: v = √(GM/r) = ${f(vc)} m/s.`, c.s + 0.6, c.s + 7);
  await caption("c2", `Its energy per unit mass is E = -GM/(2a) = ${f(-GM / (2 * a))} J/kg.`, c.s + 7.2, c.d.end - 0.3);
  await caption("c3", `Ellipse, same a = ${a} m and the same E: same period ${f(el.d.period)} s.`, el.s + 0.6, el.s + 6.5);
  await caption("c4", `Perihelion r = ${f(rp)} m: v = ${f(vp)} m/s, fastest.`, el.s + 6.7, el.s + 12);
  await caption("c5", `Aphelion r = ${f(ra)} m: v = ${f(va)} m/s, slowest. E = -GM/(2a) in both.`, el.s + 12.2, el.d.end - 0.3);
});
