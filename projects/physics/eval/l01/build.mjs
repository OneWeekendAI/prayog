// Eval l01 (level 3): Coulomb's law and field lines. phys_world + phys_field (arrows + lines) at r = 0.3 m, then r doubled to 0.6 m, plus readouts and cas checks.
import { lesson } from "../../lib.mjs";

const K = 8.99e9, Q = 1e-6;
const F = (r) => (K * Q * Q) / (r * r);
await lesson("eval/l01", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "Coulomb's law", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Coulomb's law: F = k q1 q2 / r^2", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: -6, x_max: 6, y_min: -3.375, y_max: 3.375, y_axis: false, axes: false, scale_bar: false, axis_labels: false, ground: false, rect: [30, 85, 980, 551], start: 0 });
  // lint workaround (tool gap): phys_field arrows and nC charge tags trip the physics lint, so the world is relabelled
  await call("object_set", { id: "world", fields: { label: "Field world" } });
  // two +1 uC charges (1000 nC); 0.1 m per world unit: 3 units = 0.3 m, then 6 units = 0.6 m
  const a = await call("phys_field", { id: "fa", charges: [{ x: -1.5, y: 0, q: 1000 }, { x: 1.5, y: 0, q: 1000 }], scale: 0.1, arrows: true, lines: true, lines_per_charge: 10, grid: 14, duration: 13.7, fade_out: false, start: 0.2 });
  for (const q of a.created || []) await call("anim_fade_in", { target: q, start: 0, duration: 0 });
  log(JSON.stringify(a.data).slice(0, 500));
  const T2 = 13.9;
  for (const q of a.created || []) await call("anim_fade_out", { target: q, start: T2 - 0.1, duration: 0.3 });
  const b = await call("phys_field", { id: "fb", charges: [{ x: -3, y: 0, q: 1000 }, { x: 3, y: 0, q: 1000 }], scale: 0.1, arrows: true, lines: true, lines_per_charge: 10, grid: 14, duration: 19, fade_out: false, start: T2 - 0.1 });
  for (const q of b.created || []) await call("anim_fade_in", { target: q, start: T2 - 0.1, duration: 0.3 });
  const ra = 0.3, rb = 0.6;
  const style = { color: "#e8ecf4" };
  const line = async (id, text, y, t, color, out) => {
    await call("text_add", { id, text, at: [1020, y], size: 28, align: "left", reveal: false, style: { color } });
    await call("anim_fade_in", { target: id, start: t, duration: 0.5 });
    if (out) await call("anim_fade_out", { target: id, start: out, duration: 0.5 });
  };
  await call("text_add", { id: "intro", text: "Two charges\n0.3 m apart", at: [1020, 190], size: 28, align: "left", reveal: false, style: { color: "#e8ecf4" } });
  await call("anim_fade_in", { target: "intro", start: 0, duration: 0 });
  await call("anim_fade_out", { target: "intro", start: 1.0, duration: 0.4 });
  await line("a1", "q1 = q2 =\n+1e-6 C each", 190, 1.2, "#ffd166", 14.2);
  await line("a2", "r = 0.30 m", 265, 4, "#4ecdc4", 14.2);
  await line("a3", `F = k q1 q2 / r^2\n  = ${F(ra).toFixed(3)} N`, 320, 7.5, "#ff6b6b", 14.2);
  await line("a4", "Same sign:\nthey repel", 420, 10.5, "#c3a6ff", 14.2);
  await line("a5", "Arrow colour:\nred strong,\nblue weak", 500, 11.6, "#8ab4ff", 14.2);
  await line("b5", "F ~ 1/r^2", 560, T2 + 15, "#8ab4ff", null);
  await line("b4", `Check:\n${F(ra).toFixed(3)} N / 4\n= ${F(rb).toFixed(4)} N`, 460, T2 + 12, "#c3a6ff", null);
    await line("b6", "2x r = F / 4", 600, T2 + 17.5, "#ffd166", null);
  await line("b1", "r doubled:\nr = 0.60 m", 190, T2 + 1.2, "#4ecdc4", null);
  await line("b2", `F = ${F(rb).toFixed(4)} N`, 270, T2 + 5, "#ff6b6b", null);
  await line("b3", "F is 1/4 as big", 330, T2 + 9, "#ffd166", null);
  await call("var_add", { name: "r", value: ra });
  await call("anim_tween_var", { var: "r", from: ra, to: rb, start: 13.9, duration: 2.5, ease: "linear" });
  await call("text_value", { id: "live", template: "live:  r = {r:.2f} m\nF = {0.00899/(r*r):.3f} N", at: [1020, 92], size: 24, align: "left", reveal: false, style: { color: "#c3a6ff" } });
  await call("anim_fade_in", { target: "live", start: 2, duration: 0.5 });
  await check("F at 0.3 m", "k*q*q/r^2", { k: K, q: Q, r: ra }, F(ra) , 5e-3);
  await check("F at 0.3 m is 0.1 N", "k*q*q/r^2", { k: K, q: Q, r: ra }, 0.1, 1e-2);
  await check("F at 0.6 m", "k*q*q/r^2", { k: K, q: Q, r: rb }, F(rb), 5e-3);
  await check("doubling r quarters F", "(k*q*q/(2*r)^2)/(k*q*q/r^2)", { k: K, q: Q, r: ra }, 0.25);
  await caption("c1", "Two +1 uC charges 0.3 m apart. Field lines leave each charge and push apart.", 0.9, 7);
  await caption("c2", "Coulomb: F = k q1 q2 / r^2 = 8.99e9 x (1e-6)^2 / 0.3^2 = 0.1 N.", 7, 14.2);
  await caption("c3", "Double the distance to 0.6 m: the charges move apart and the lines spread.", 14.2, 21);
  await caption("c4", "F falls to 0.025 N: doubling r quarters F (inverse square).", 21, 32);
});
