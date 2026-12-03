// u05: orbital energy and circular orbit speed. A circular (e = 0) and an elliptical (e = 0.6) orbit with the same a play side by side around one Sun (same period); energy bars follow the ellipse. Numbers by CAS (vis-viva).
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";

const GM = 4 * Math.PI ** 2, a = 2, e = 0.6, ORB = 5, TP = 5; // 5 orbits, 5 s per orbit
await lesson("eval/u05", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Orbital energy and circular orbit speed", length: "30", audience: "university" }));
  await call("scene_new", { title: "Orbital energy and circular orbit speed", aspect: "16:9", audience: "university" });
  await call("text_title", { id: "ttl", text: "Orbital energy and speed" });
  await call("anim_fade_in", { target: "ttl", start: 0, duration: 0 });
  await call("phys_world", { id: "world", x_max: 10, y_max: 4.4, rect: [30, 110, 960, 422], ground: false, scale_bar: false, axis_labels: false, start: 0 });
  const sun = [5.7, 2.2];
  const f2 = (x) => x.toFixed(2), vp0 = Math.sqrt(GM * (2 / (a * (1 - e)) - 1 / a)), va0 = Math.sqrt(GM * (2 / (a * (1 + e)) - 1 / a));
  const T = 2 * Math.PI * Math.sqrt(a ** 3 / GM);
  const ts = TP / T; // playback seconds per physical second: one orbit lasts TP s
  // phase 1: circular orbit alone; phase 2: elliptical orbit alone (same a, same E)
  const o1 = (await call("phys_orbit", { id: "o1", a, e: 0, gm: GM, orbits: 2, hide_axes: true, marks: false, sun, size: 0.5, time_scale: ts, start: 0, fade_out: true })).data;
  const t2 = o1.chain_start ?? o1.end;
  log("t2 " + t2 + " keys " + Object.keys(o1).join());
  const o2 = (await call("phys_orbit", { id: "o2", a, e, gm: GM, orbits: 3, hide_axes: true, sun, size: 0.5, time_scale: ts, start: t2 })).data;
  log("o1 " + JSON.stringify(o1).slice(0, 300));
  log("o2 " + JSON.stringify(o2).slice(0, 300));
  await call("style_set", { ids: ["o1_path", "o1_trail"], style: { color: "#4dd0e1" } });
  await call("style_set", { ids: ["o2_path", "o2_trail"], style: { color: "#ffd54f" } });
  const rE = `(${a}*(1-${e}*cos(o2_E)))`;
  const KE = `${GM}*(1/${rE}-1/(2*${a}))`, PE = `${GM}/${rE}`;
  // circle bars are constants; ellipse bars follow o2
  const vc = Math.sqrt(GM / a);
  const R = [1010, 120, 230, 330];
  await call("phys_energy_bars", { id: "eb1", ke: `${vc * vc / 2}`, pe: `${GM / a}`, total: false, e_max: 50, rect: R, start: 0 });
  await call("phys_energy_bars", { id: "eb", ke: KE, pe: PE, total: false, e_max: 50, rect: R, start: t2 });
  for (const b of ["eb1", "eb"]) {
    await call("object_set", { id: `${b}_pe_lbl`, fields: { text: "-PE", size: 26 } });
    await call("object_set", { id: `${b}_ylab`, fields: { text: "E (J/kg)", size: 26 } });
  }
  await call("object_set", { id: "o2_peri", fields: { size: 20, text: `perihelion ${f2(vp0)} m/s` } });
  await call("object_set", { id: "o2_aph", fields: { size: 20, text: `aphelion ${f2(va0)} m/s` } });
  const RD = (id, tpl, y) => call(tpl.includes("{") ? "text_value" : "text_add", tpl.includes("{") ? { id, template: tpl, at: [1010, y], size: 26, align: "left" } : { id, text: tpl, at: [1010, y], size: 26, align: "left" });
  await RD("rd1", `KE = ${(vc * vc / 2).toFixed(1)} J/kg`, 530);
  await RD("rd2", `-PE = ${(GM / a).toFixed(1)} J/kg`, 568);
  await RD("rd3", `E = ${(-GM / (2 * a)).toFixed(2)} J/kg`, 606);
  await RD("re1", `KE = {${KE}:.1f} J/kg`, 530);
  await RD("re2", `-PE = {${PE}:.1f} J/kg`, 568);
  await RD("re3", `E = {${KE}-${PE}:.2f} J/kg`, 606);
  await call("style_set", { ids: ["o1_info", "o1_v_label"], style: { opacity: 0 } });
  for (const id of ["eb1_pe_lbl"]) void id;
  for (const id of ["rd1", "rd2", "rd3"]) {
    await call("anim_fade_in", { target: id, start: 0, duration: 0 });
    await call("anim_fade_out", { target: id, start: t2 - 0.15, duration: 0.15 });
  }
  for (const id of ["re1", "re2", "re3"]) await call("anim_fade_in", { target: id, start: t2, duration: 0 });
  for (const id of ["eb1", "eb1_ke", "eb1_pe", "eb1_ke_lbl", "eb1_pe_lbl", "eb1_ylab"]) await call("anim_fade_out", { target: id, start: t2 - 0.15, duration: 0.15 });
  const end = o2.end;
  log("end " + end);

  // CAS checks
  await check("T = 2 pi sqrt(a^3/GM)", "2*pi*sqrt(a^3/GM)", { a, GM }, o2.period, 5e-3);
  await check("v = sqrt(GM/r), circular", "sqrt(GM/r)", { GM, r: a }, vc);
  await check("v = 2 pi r / T with the tool's period", "2*pi*r/T", { r: a, T: o1.period }, vc, 5e-3);
  await check("E = -GM/(2a) (per unit mass)", "-GM/(2*a)", { GM, a }, -GM / (2 * a));
  await check("E = v^2/2 - GM/r on the circle", "v^2/2-GM/r", { v: vc, GM, r: a }, -GM / (2 * a));
  await check("circle KE = GM/(2a)", "GM/(2*a)", { GM, a }, vc * vc / 2);
  const rp = a * (1 - e), ra = a * (1 + e);
  const vp = Math.sqrt(GM * (2 / rp - 1 / a)), va = Math.sqrt(GM * (2 / ra - 1 / a));
  await check("r_p = a(1-e)", "a*(1-ecc)", { a, ecc: e }, rp);
  await check("r_a = a(1+e)", "a*(1+ecc)", { a, ecc: e }, ra);
  await check("v_p = sqrt(GM(2/r_p - 1/a)) vs tool", "sqrt(GM*(2/r-1/a))", { GM, r: rp, a }, o2.speed_perihelion, 1e-3);
  await check("v_a = sqrt(GM(2/r_a - 1/a)) vs tool", "sqrt(GM*(2/r-1/a))", { GM, r: ra, a }, o2.speed_aphelion, 1e-3);
  await check("E at perihelion = -GM/(2a)", "v^2/2-GM/r", { v: vp, GM, r: rp }, -GM / (2 * a));
  await check("E at aphelion = -GM/(2a)", "v^2/2-GM/r", { v: va, GM, r: ra }, -GM / (2 * a));
  await check("tool total energy", "-GM/(2*a)", { GM, a }, o2.total_energy, 1e-3);
  await check("r_p v_p = r_a v_a", "r*v", { r: rp, v: vp }, ra * va);
  await check("ellipse period equals the circle's", "2*pi*sqrt(a^3/GM)", { a, GM }, o2.period, 5e-3);
  const f = (x) => x.toFixed(2);
  await caption("c1", `Circular orbit, r = ${a} m: v = √(GM/r) = ${f(vc)} m/s.`, 1.0, t2 - 0.6);
  await caption("c2", `Energy per kg: E = KE + PE = −GM/(2a) = ${f(-GM / (2 * a))} J/kg.`, t2 + 0.3, t2 + 6);
  await caption("c3", `Ellipse, same a and same E: same period T = ${f(o2.period)} s.`, t2 + 6.4, t2 + 10.4);
  await caption("c4", `Fast at perihelion, slow at aphelion: E stays.`, t2 + 10.8, end - 0.3);
});
