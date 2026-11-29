import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";
// Three side-by-side columns (world + live KE/PE/E bars + readout), played one after another; no recipe fades needed.
const g = 9.81, h = 20, ymax = 27, emax = 900;
const runs = [
  { k: "A", m: 2, v0: 0, head: "A: 2 kg dropped" },
  { k: "B", m: 2, v0: 10, head: "B: 2 kg, thrown up 10 m/s" },
  { k: "C", m: 4, v0: 0, head: "C: 4 kg dropped" },
];
await lesson("eval/s07", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Energy conservation: KE and PE", length: "30", audience: "high school" }));
  await call("scene_new", { title: "Energy conservation", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Energy conservation: KE + PE = constant" });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0.05 });
  const tc = (r) => { let t = r.T; while (h + r.v0 * t - 0.5 * g * t * t < 9) t -= 0.01; return t; }; // time the ball is 4.5 m up, so the arrow clears the ground labels
   // per run: flight time, impact speed, total energy
  await call("phys_world", { id: "w", x_max: 14, y_max: ymax, g, rect: [60, 110, 480, 440], start: 0, scale_bar: false });
  let x = 75, t = 0.6;
  const plan = [];
  for (const r of runs) {
    const disc = Math.sqrt(r.v0 * r.v0 + 2 * g * h);
    r.E = r.m * g * h + 0.5 * r.m * r.v0 * r.v0; r.vi = disc; r.T = (r.v0 + disc) / g;
    r.dur = r.v0 ? 7.2 : 6.0;
    r.t0 = t; t += r.dur + 0.3;
    const ye = `${h}+${r.v0}*t${r.k}-${g / 2}*t${r.k}^2`;
    const sp = `abs(${r.v0}-${g}*t${r.k})`;
    const gx = 590 + runs.indexOf(r) * 225;
    await call("var_add", { name: "t" + r.k, value: 0 });
    await call("phys_body", { id: "b" + r.k, world: "w", x: 3.5 + 3.5 * runs.indexOf(r), y: ye, size: 3.4, kind: "ball", start: 0 });
    await call("phys_energy_bars", { id: "e" + r.k, mass: r.m, speed: sp, height: ye, g, e_max: emax, rect: [gx, 120, 200, 330], start: 0 });
    await call("phys_vector", { id: "v" + r.k, world: "w", body: "b" + r.k, vx: 0, vy: `${r.v0}-${g}*t${r.k}`, kind: "velocity", label: "v", scale: 0.1, start: r.t0 - 0.3, until: r.t0 + r.dur * tc(r) / r.T - 1.5, fade_at_rest: false });
    await call("text_add", { id: "h" + r.k, text: r.head, at: [gx + 100, 520], size: 17, reveal: false });
    await call("text_value", { id: "r" + r.k, template: `v = {abs(${r.v0}-${g}*t${r.k}):.1f} m/s\nE = {${r.m}*${g}*(${ye})+0.5*${r.m}*(${sp})^2:.0f} J`, at: [gx + 100, 565], size: 22, align: "center", reveal: false });
    await call("anim_fade_in", { target: "h" + r.k, start: 0, duration: 0.3 });
    await call("anim_fade_in", { target: "r" + r.k, start: 0.1, duration: 0.3 });
    await call("anim_tween_var", { var: "t" + r.k, from: 0, to: r.T, start: r.t0, duration: r.dur, ease: "linear" });
  }
  const [A, B, C] = runs;
  await caption("c1", `A ${A.m} kg ball is released from ${h} m: all PE, no KE.`, 0.3, A.t0 + 2.4);
  await caption("c2", `PE turns into KE; the total stays ${A.E.toFixed(1)} J. Lands at ${A.vi.toFixed(2)} m/s.`, A.t0 + 2.8, A.t0 + A.dur + 0.4);
  await caption("c3", `Thrown up at ${B.v0} m/s it starts with extra KE: E = ${B.E.toFixed(1)} J.`, B.t0 - 0.5, B.t0 + 3.2);
  await caption("c4", `Landing speed grows to ${B.vi.toFixed(2)} m/s: the total is conserved.`, B.t0 + 3.6, B.t0 + B.dur + 0.4);
  await caption("c5", `Double the mass: E doubles to ${C.E.toFixed(1)} J.`, C.t0 - 0.4, C.t0 + 3.0);
  await caption("c6", `The speed ${C.vi.toFixed(2)} m/s is the same: v = sqrt(2 g h), no m.`, C.t0 + 3.4, C.t0 + C.dur + 1.2);
  log("end ~" + (C.t0 + C.dur + 1.6));
  await check("E = m g h (A)", "m*g*h", { m: 2, g, h }, A.E);
  await check("v = sqrt(2 g h)", "sqrt(2*g*h)", { g, h }, A.vi);
  await check("t = sqrt(2h/g)", "sqrt(2*h/g)", { h, g }, A.T);
  await check("E = m g h + m v0^2/2 (B)", "m*g*h+m*v0^2/2", { m: 2, g, h, v0: 10 }, B.E);
  await check("v = sqrt(v0^2 + 2 g h)", "sqrt(v0^2+2*g*h)", { v0: 10, g, h }, B.vi);
  await check("t_B = (v0 + sqrt(v0^2+2gh))/g", "(v0+sqrt(v0^2+2*g*h))/g", { v0: 10, g, h }, B.T);
  await check("E (4 kg)", "m*g*h", { m: 4, g, h }, C.E);
  await check("v independent of m", "sqrt(2*g*h)", { g, h }, C.vi);
});
