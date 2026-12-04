// Eval l03 (level 3): Gauss's law. phys_world + phys_field (field lines of 1 nC) + two drawn Gaussian spheres (shape_circle) + readouts + cas checks.
import { lesson } from "../../lib.mjs";

const K = 8.99e9, Q = 1e-9, EPS = 8.854e-12;
const E = (r) => (K * Q) / (r * r);
const A = (r) => 4 * Math.PI * r * r;
await lesson("eval/l03", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "Gauss's law", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Gauss's law: flux = q / eps0", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: -9, x_max: 9, y_min: -5.0625, y_max: 5.0625, y_axis: false, axes: false, scale_bar: false, axis_labels: false, ground: false, rect: [30, 85, 980, 551], start: 0 });
  await call("object_set", { id: "world", fields: { label: "Field world" } });
  // 0.04 m per world unit: sphere radii 2.5 and 5 units = 0.1 m and 0.2 m
  const f = await call("phys_field", { id: "g", charges: [{ x: 0, y: 0, q: 1 }], scale: 0.04, arrows: false, lines: true, lines_per_charge: 16, duration: 29.5, fade_out: false, start: 0.2 });
  log(JSON.stringify(f.data).slice(0, 300));
  for (const q of f.created || []) await call("anim_fade_in", { target: q, start: 0, duration: 0 });
  const ring = async (id, r, t, col) => {
    await call("shape_circle", { id, center: [0, 0], radius: r, space: "world", style: { fill_opacity: 0.08, fill: col, color: col, width: 4, dash: [12, 8] } });
    await call("anim_fade_in", { target: id, start: t, duration: id === "s2" ? 0.01 : 0.8 });
  };
  await ring("s1", 2.5, 3, "#ffd166");
  await ring("s2", 2.5, 14.9, "#4ecdc4");
  await call("anim_scale", { target: "s2", factor: 2, start: 14.9, duration: 3, ease: "linear" });
  const lbl = async (id, text, x, y, t, col) => {
    await call("text_add", { id, text, space: "world", at: [x, y], size: 24, align: "left", reveal: false, style: { color: col } });
    await call("anim_fade_in", { target: id, start: t, duration: 0.5 });
  };
  await lbl("l1", "S1", 1.9, 1.9, 3.5, "#ffd166");
  await call("anim_fade_out", { target: "l1", start: 14.6, duration: 0.2 });
  await lbl("l2", "S2", 3.7, 3.7, 18, "#4ecdc4");
  const line = async (id, text, y, t, color, out) => {
    await call("text_add", { id, text, at: [1020, y], size: 26, align: "left", reveal: false, style: { color } });
    await call("anim_fade_in", { target: id, start: t, duration: 0.5 });
    if (out) await call("anim_fade_out", { target: id, start: out, duration: 0.4 });
  };
  await call("text_add", { id: "intro", text: "One charge\n+1e-9 C", at: [1020, 190], size: 28, align: "left", reveal: false, style: { color: "#e8ecf4" } });
  await call("anim_fade_in", { target: "intro", start: 0, duration: 0 });
  await line("q", "q = +1e-9 C", 190, 1.5, "#e8ecf4");
  await line("s1a", "Sphere S1:\nr = 0.1 m", 250, 4, "#ffd166", 14.8);
  await line("s1b", `E = ${E(0.1).toFixed(0)} N/C`, 330, 6.5, "#ffd166", 14.8);
  await line("s1c", `A = ${A(0.1).toFixed(3)} m^2`, 365, 8.5, "#ffd166", 14.8);
  await line("s1d", `flux = E x A\n= ${(E(0.1) * A(0.1)).toFixed(0)} N m^2/C`, 400, 10.5, "#ff6b6b", 14.8);
  await line("s2a", "Sphere S2:\nr = 0.2 m", 250, 17.6, "#4ecdc4");
  await line("s2b", `E = ${E(0.2).toFixed(0)} N/C`, 330, 19.2, "#4ecdc4");
  await line("s2c", `A = ${A(0.2).toFixed(3)} m^2`, 365, 20.6, "#4ecdc4");
  await line("s2d", `flux = E x A\n= ${(E(0.2) * A(0.2)).toFixed(0)} N m^2/C`, 400, 22, "#ff6b6b");
  await call("anim_fade_out", { target: "intro", start: 1.0, duration: 0.4 });
  const bot = async (id, text, t, out, col) => {
    await call("text_add", { id, text, space: "world", at: [-8.8, -4.6], size: 24, align: "left", reveal: false, style: { color: col } });
    await call("anim_fade_in", { target: id, start: t, duration: 0.5 });
    if (out) await call("anim_fade_out", { target: id, start: out, duration: 0.5 });
  };
  await bot("m1", "All 16 lines cross S1", 11.8, 14.5, "#ffd166");
  await bot("m2", "Same 16 lines cross S2", 22.6, 24.8, "#4ecdc4");
  await bot("m3", "flux = 113 N m^2/C", 25, 27.2, "#ffffff");
  await bot("m4", "It does not depend on r", 27.5, null, "#c3a6ff");
  await call("var_add", { name: "r", value: 0.1 });
  await call("anim_tween_var", { var: "r", from: 0.1, to: 0.2, start: 14.5, duration: 3, ease: "linear" });
  await call("text_value", { id: "live", template: "live:  r = {r:.2f} m\nE x A = {8.99/(r*r)*4*3.14159*r*r:.0f} N m^2/C", at: [1020, 92], size: 22, align: "left", reveal: false, style: { color: "#c3a6ff" } });
  await call("anim_fade_in", { target: "live", start: 2, duration: 0.5 });
  await check("flux = q / eps0", "q/e0", { q: Q, e0: EPS }, 112.94, 5e-3);
  await check("E at 0.1 m", "k*q/r^2", { k: K, q: Q, r: 0.1 }, E(0.1), 5e-3);
  await check("flux through S1 = E A", "k*q/r^2*4*pi*r^2", { k: K, q: Q, r: 0.1 }, E(0.1) * A(0.1), 5e-3);
  await check("flux through S2 = E A", "k*q/r^2*4*pi*r^2", { k: K, q: Q, r: 0.2 }, E(0.2) * A(0.2), 5e-3);
  await check("flux independent of r (ratio)", "(k*q/(2*r)^2*4*pi*(2*r)^2)/(k*q/r^2*4*pi*r^2)", { k: K, q: Q, r: 0.1 }, 1);
  await caption("c1", "Field lines leave a +1 nC charge. Imagine a sphere S1 of radius 0.1 m around it.", 0.9, 7);
  await caption("c2", "Flux = E x A = 899 N/C x 0.126 m^2 = 113 N m^2/C through S1.", 7, 14.5);
  await caption("c3", "A bigger sphere S2, r = 0.2 m: E falls 4 times but A grows 4 times.", 14.8, 22);
  await caption("c4", "Same flux, 113 N m^2/C = q / eps0. It does not depend on the radius.", 22.3, 29.3);
});
