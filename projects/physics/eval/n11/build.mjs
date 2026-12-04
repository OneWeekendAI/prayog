// Eval n11 (level 2): specific heat and heating curve, Q = m c dT. phys_world + phys_particles (water heated 20 -> 40 C) + live graph of T against Q.
import { lesson } from "../../lib.mjs";

const m = 0.5, cw = 4186, ci = 450, dT = 20, T0 = 20;
const Qw = m * cw * dT / 1000, Qi = m * ci * dT / 1000; // kJ
await lesson("eval/n11", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "Specific heat and heating curve", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Specific heat: Q = m c ΔT", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_max: 12, y_max: 8, y_axis: false, axes: false, scale_bar: false, axis_labels: false, rect: [20, 90, 700, 560], start: 0 });
  const p = await call("phys_particles", { id: "wat", temps: [20, 24, 28, 32, 36, 40], n: 60, radius: 8, duration: 14, rect: [1, 1.2, 11, 7], start: 0 });
  log(JSON.stringify(p.data).slice(0, 700));
  const kf = p.data.keyframes;
  const h0 = kf[0].hold_end, h1 = kf[5].hold_start;
  // graph T (C) against Q (kJ)
  await call("layout_axes", { id: "ax", x_range: [0, 50, 10], y_range: [20, 45, 5], rect: [790, 100, 470, 440], show: true, tick_format: "int" });
  await call("anim_fade_in", { target: "ax", start: 0, duration: 0 });
  await call("text_add", { id: "axx", text: "Q (kJ)", space: "ax", at: [44, 21.5], size: 22 });
  await call("text_add", { id: "axy", text: "T (°C)", space: "ax", at: [6, 43.5], size: 22 });
  for (const i of ["axx", "axy"]) await call("anim_fade_in", { target: i, start: 0, duration: 0 });
  await call("var_add", { name: "qw", value: 0 });
  await call("var_add", { name: "qi", value: 0 });
  await call("graph_function", { id: "gw", on: "ax", expr: `${T0}+x*1000/${m * cw}`, x_range: [0, "qw"], style: { color: "accent", width: 5 }, reveal: false });
  await call("graph_function", { id: "gi", on: "ax", expr: `${T0}+x*1000/${m * ci}`, x_range: [0, "qi"], style: { color: "warn", width: 5 }, reveal: false });
  await call("anim_fade_in", { target: "gw", start: 0, duration: 0 });
  for (let j = 0; j < 5; j++) await call("anim_tween_var", { var: "qw", from: j * Qw / 5, to: (j + 1) * Qw / 5, start: kf[j].hold_end, duration: kf[j + 1].hold_start - kf[j].hold_end, ease: "smooth" });
  const t2 = p.data.end + 0.6, ti = 3;
  await call("anim_fade_in", { target: "gi", start: t2, duration: 0 });
  await call("anim_tween_var", { var: "qi", from: 0, to: Qi, start: t2, duration: ti, ease: "linear" });
  await call("text_value", { id: "rdw", template: `Water: Q = {qw:.2f} kJ`, at: [1030, 570], size: 28, align: "center", reveal: false, style: { color: "accent" } });
  await call("anim_fade_in", { target: "rdw", start: 0, duration: 0 });
  await call("text_value", { id: "rdi", template: `Iron: Q = {qi:.2f} kJ`, at: [1030, 620], size: 28, align: "center", reveal: false, style: { color: "warn" } });
  await call("anim_fade_in", { target: "rdi", start: t2, duration: 0.4 });
  await call("text_add", { id: "cmp", text: "Water needs 9.3 x iron's heat", space: "ax", at: [31, 43.3], size: 22, align: "center", reveal: false, style: { color: "accent" } });
  await call("anim_fade_in", { target: "cmp", start: t2 + ti, duration: 0.4 });
  await check("water Q = m c dT", "m*c*dT/1000", { m, c: cw, dT }, Qw);
  await check("iron Q = m c dT", "m*c*dT/1000", { m, c: ci, dT }, Qi);
  await check("water needs 9.3 times the heat of iron", "c1/c2", { c1: cw, c2: ci }, Qw / Qi);
  await check("water slope: T at Q = 41.86 kJ", "20+x*1000/(m*c)", { x: Qw, m, c: cw }, T0 + dT);
  await check("iron slope: T at Q = 4.5 kJ", "20+x*1000/(m*c)", { x: Qi, m, c: ci }, T0 + dT);
  log("particle end", p.data.end, "holds", h0, h1, "iron", t2, t2 + ti);
  await caption("c1", `${m} kg of water at ${T0} °C. Heat it and the particles move faster.`, 0.8, h0 + 0.5);
  await caption("c2", `Heating by ${dT} K: Q = m c ΔT = ${m} x ${cw} x ${dT} = ${Qw} kJ.`, h0 + 0.7, p.data.end);
  await caption("c3", `Iron, c = ${ci} J/(kg K): Q = ${m} x ${ci} x ${dT} = ${Qi} kJ.`, t2, t2 + ti + 1.5);
  await caption("c4", "Same mass, same rise: water needs 9 times more heat.", t2 + ti + 1.7, t2 + ti + 5.5);
});
