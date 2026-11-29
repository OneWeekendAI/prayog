// Eval s05: Newton's second law, F = m a. Three lanes (one tool-built world each), two live races, CAS checks.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";

const T = 2.5, slow = 3.4, x0 = 0.9, size = 1.1; // physical seconds of motion, playback s per physical s
const A = { m: 2, F: 2 }, B = { m: 2, F: 4 }, C = { m: 4, F: 2 };
for (const L of [A, B, C]) { L.a = L.F / L.m; L.v = L.a * T; L.s = 0.5 * L.a * T * T; }
const r1 = 4.0, r1End = r1 + T * slow, rew = r1End + 0.4, r2 = rew + 2.0, r2End = r2 + T * slow;
await lesson("eval/s05", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Newton's second law", length: "35", audience: "high school" }));
  await call("scene_new", { title: "Newton's second law", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Newton's second law: F = m a" });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0.05 });
  const lanes = [["A", A, 50], ["B", B, 240], ["C", C, 430]];
  for (const [k, L, y] of lanes) {
    await call("phys_world", { id: "w" + k, x_max: 8, y_max: 1.33, rect: [50, y, 900, 150], y_axis: false, start: 0, scale_bar: false, axis_labels: true });
    await call("var_add", { name: "t" + k, value: 0 });
    const xe = `${x0}+0.5*${L.a}*t${k}^2`;
    await call("phys_body", { id: "b" + k, world: "w" + k, kind: "block", x: xe, size, label: `m = ${L.m} kg`, start: 0 });
    const on = k === "C" ? rew + 1 : 0.1, off = k === "B" ? rew : r2End + 0.3;
    await call("phys_vector", { id: "f" + k, world: "w" + k, body: "b" + k, vx: L.F, vy: 0, kind: "force", label: `F = ${L.F} N`, scale: 0.3, start: on, until: off, fade_at_rest: false });
    await call("phys_vector", { id: "a" + k, world: "w" + k, at: [xe, 0.72], vx: L.a, vy: 0, kind: "acceleration", label: `a = ${L.a} m/s²`, scale: 0.45, start: on, until: off, fade_at_rest: false });
    await call("text_value", { id: "ro" + k, template: `v = {${L.a}*t${k}:.1f} m/s\nx = {0.5*${L.a}*t${k}^2:.1f} m`, at: [995, y + 40], size: 30, align: "left", reveal: false });
    await call("anim_fade_in", { target: "ro" + k, start: k === "C" ? rew + 1 : 0, duration: 0.2 });
  }
  const run = async (k, t0) => call("anim_tween_var", { var: "t" + k, from: 0, to: T, start: t0, duration: T * slow, ease: "linear" });
  const back = async (k) => call("anim_tween_var", { var: "t" + k, from: T, to: 0, start: rew, duration: 0.8, ease: "linear" });
  await run("A", r1); await run("B", r1); await back("A"); await back("B"); await run("A", r2); await run("C", r2);
  await caption("c1", `A ${A.m} kg block, pushed by ${A.F} N, gains ${A.a} m/s² each second.`, 0.3, r1 - 0.1);
  await caption("c2", `Double the force: a = ${B.F}/${B.m} = ${B.a} m/s². Twice the push, twice the a.`, r1 + 0.2, r1End - 0.1);
  await caption("c3", "Reset. Now double the mass.", rew, r2 - 0.1);
  await caption("c4", `Double the mass: a = ${C.F}/${C.m} = ${C.a} m/s², half as much.`, r2 + 0.2, r2 + 5);
  await caption("c5", "a = F/m: more force, more a; more mass, less a.", r2 + 5.3, r2End + 0.4);
  log(`ends: r1 ${r1End} r2 ${r2End}`);
  const ratio = (L) => `F/m`;
  for (const [n, L] of [["A", A], ["B", B], ["C", C]]) {
    await check(`a${n} = F/m`, "F/m", { F: L.F, m: L.m }, L.a);
    await check(`v${n} = a t`, "(F/m)*t", { F: L.F, m: L.m, t: T }, L.v);
    await check(`s${n} = a t^2/2`, "0.5*(F/m)*t^2", { F: L.F, m: L.m, t: T }, L.s);
  }
  await check("2F doubles a", "2*(F/m)", { F: A.F, m: A.m }, B.a);
  await check("2m halves a", "F/(2*m)", { F: A.F, m: A.m }, C.a);
});
