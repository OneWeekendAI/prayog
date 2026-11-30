// Eval h05: uniform circular motion, composed from tier-2 tools: big world, ball on a circle, v / a_c / r arrows, live readout.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";
const cy = 3, r = 2, T = 4, m = 1.5, revs = 2, slow = 2.0; // playback s per physical s
const v = 2 * Math.PI * r / T, a = v * v / r, F = m * a, tEnd = revs * T;
await lesson("eval/h05", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Uniform circular motion", length: "35", audience: "higher" }));
  await call("scene_new", { title: "Uniform circular motion", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Uniform circular motion" });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { id: "w", x_min: -4.3, x_max: 4.3, y_min: 0, y_max: 6, rect: [60, 70, 800, 490], ground: false, y_axis: false, axis_labels: true, scale_bar: false, start: 0 });
  await call("shape_circle", { id: "orbit", center: [0, cy], radius: r, space: "w", style: { fill_opacity: 0, color: "#8a93a6", width: 3, dash: [10, 8] } }).catch((e) => log("orbit skipped: " + e.message));
  await call("anim_fade_in", { target: "orbit", start: 0, duration: 0 }).catch(() => {});
  await call("var_add", { name: "t", value: 0 });
  const th = `2*pi*t/${T}`;
  await call("phys_body", { id: "ball", world: "w", kind: "ball", x: `${r}*cos(${th})`, y: `${cy}+${r}*sin(${th})`, size: 0.9, start: 0 });
  await call("phys_vector", { id: "vel", world: "w", body: "ball", vx: `-${v}*sin(${th})`, vy: `${v}*cos(${th})`, kind: "velocity", label: `v = ${v.toFixed(2)} m/s`, scale: 0.3, start: 0, until: 15.6, fade_at_rest: false });
  await call("phys_vector", { id: "acc", world: "w", body: "ball", vx: `-${a}*cos(${th})`, vy: `-${a}*sin(${th})`, kind: "acceleration", label: `a = ${a.toFixed(2)} m/s²`, scale: 0.2, start: 0, until: 15.6, fade_at_rest: false });
  await call("text_value", { id: "ro", template: `m = ${m} kg\nr = ${r} m\nt = {t:.1f} s\nθ = {360*t/${T}:.0f}°\nspeed v = ${v.toFixed(2)} m/s\na = v²/r = ${a.toFixed(2)} m/s²\nF = m a = ${F.toFixed(2)} N`, at: [900, 180], size: 34, align: "left", reveal: false });
  await call("anim_fade_in", { target: "ro", start: 0, duration: 0 });
  const t0 = 0.3;
  await call("anim_tween_var", { var: "t", from: 0, to: tEnd, start: t0, duration: tEnd * slow, ease: "linear" });
  const end = t0 + tEnd * slow;
  await caption("c1", `A ${m} kg ball circles at radius ${r} m, one lap every ${T} s.`, 0.1, 5.5);
  await caption("c2", `v = 2πr/T = ${v.toFixed(2)} m/s: constant speed, but the direction keeps turning.`, 5.7, 10.6);
  await caption("c3", `So a = v²/r = ${a.toFixed(2)} m/s² points to the centre: F = ${F.toFixed(2)} N.`, 10.8, end - 0.3);
  log(`motion ends ${end}`);
  await check("v = 2 pi r / T", "2*pi*r/T", { r, T }, v);
  await check("a = v^2 / r", "v^2/r", { v, r }, a);
  await check("a = 4 pi^2 r / T^2", "4*pi^2*r/T^2", { r, T }, a);
  await check("F = m a", "m*a", { m, a }, F);
});
