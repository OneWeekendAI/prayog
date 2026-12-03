// Eval s03: projectile range and the 45 degree angle. Three coloured phys_projectile runs overlaid in ONE world (30, 60, 45 deg), live range readouts.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";

const v = 20, g = 9.81;
await lesson("eval/s03", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Projectile range and the 45 degree angle", length: "35", audience: "high school" }));
  await call("scene_new", { title: "Projectile range and the 45 degree angle", aspect: "16:9", audience: "secondary" });
  await call("phys_world", { x_max: 42, y_max: 17, g, rect: [60, 40, 1180, 520], scale_bar: false, start: 0 });
  const runs = [{ a: 30, col: "#ff6b6b" }, { a: 60, col: "#ffe66d" }, { a: 45, col: "#4ecdc4" }];
  const res = {};
  for (const r of runs) { // faint full-trajectory previews, visible from frame 0
    const T = (2 * v * Math.sin((r.a * Math.PI) / 180)) / g;
    await call("graph_parametric", { id: `pre${r.a}`, on: "world", x: `${v}*cos(${r.a}*pi/180)*s`, y: `${v}*sin(${r.a}*pi/180)*s-0.5*${g}*s^2`, s_range: [0, T], style: { color: r.col, width: 2, opacity: 0.4, dash: [3, 9] }, reveal: false });
    await call("anim_fade_in", { target: `pre${r.a}`, start: 0, duration: 0 });
  }
  let row = 0;
  const starts = [0, 0.4, 0.8];
  for (const r of runs) {
    const o = await call("phys_projectile", { id: `p${r.a}`, speed: v, angle: r.a, g, color: r.col, label: `${r.a}°`, body: "ball", time_scale: 1.1, size: 1.8, markers: r.a === 45, start: starts[row] });
    res[r.a] = o.data;
    log(`angle ${r.a}: ${JSON.stringify(o.data).slice(0, 400)}`);
    const id = `rng${r.a}`;
    await call("text_add", { id, text: `${r.a}°:  range ${o.data.range.toFixed(1)} m`, at: [900, 120 + 52 * row], size: 34, align: "left", style: { color: r.col } });
    await call("anim_fade_in", { target: id, start: o.data.motion_end, duration: 0.4 });
    row++;
  }
  for (const a of [30, 45, 60]) {
    await check(`range at ${a} deg`, "v^2*sin(2*a*pi/180)/g", { v, a, g }, res[a].range);
    await check(`peak at ${a} deg`, "v^2*sin(a*pi/180)^2/(2*g)", { v, a, g }, res[a].peak_height);
  }
  await check("R(30) = R(60)", "v^2*sin(2*60*pi/180)/g", { v, g }, res[30].range);
  await check("R(45) = v^2/g (maximum)", "v^2/g", { v, g }, res[45].range);
  const e = [res[30].end, res[60].end, res[45].end];
  await caption("c1", `30°, 60°: same range ${res[30].range.toFixed(1)} m.`, 0.2, 2.7);
  await caption("c2", `45°: longest, v²/g = ${res[45].range.toFixed(1)} m.`, 2.7, 5.0);
});
