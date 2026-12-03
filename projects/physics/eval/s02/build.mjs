// Eval s02: free fall, same drop on Earth and on the Moon (phys_world + two phys_free_fall drops, ghost dots, live readouts).
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";

const gE = 9.81, gM = 1.62, H = 19.6;
await lesson("eval/s02", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Free fall and the equations of motion", length: "30", audience: "high school" }));
  await call("scene_new", { title: "Free fall", aspect: "16:9", audience: "secondary" });
  await call("phys_world", { x_max: 14, y_min: -1.5, y_max: 21.5, g: gE, rect: [50, 40, 800, 540], scale_bar: false, start: 0 });
  const drop = (id, g, x, dur, color, me = 1) => call("phys_free_fall", { id, height: H, g, x, duration: dur, color, size: 6.5, mark_every: me, velocity: false, readout: false, body: "ball", start: 0 });
  const e = await drop("earth", gE, 3.5, 3.0, "#ffd166");
  const m = await drop("moon", gM, 10.5, 3.0 * Math.sqrt(gE / gM), "#9ad1ff", 2.5);
  log(JSON.stringify(e.data).slice(0, 300), JSON.stringify(m.data).slice(0, 300));
  const tE = e.data.fall_time, tM = m.data.fall_time, endAll = m.data.end;
  const rd = async (id, g, name, at, col) => {
    await call("text_value", { id: `rd_${id}`, template: `${name}   g = ${g} m/s²\nt = {${id}_t:.1f} s\nv = {${g}*${id}_t:.1f} m/s\ns = {0.5*${g}*${id}_t^2:.1f} m`, at, size: 32, align: "left", reveal: false, style: { color: col } });
    await call("anim_fade_in", { target: `rd_${id}`, start: 0, duration: 0 });
  };
  await rd("earth", gE, "Earth", [890, 200], "#ffd166");
  await rd("moon", gM, "Moon", [890, 420], "#9ad1ff", 2.5);
  await check("Earth fall time t = sqrt(2h/g)", "sqrt(2*h/g)", { h: H, g: gE }, tE, 5e-3);
  await check("Moon fall time t = sqrt(2h/g)", "sqrt(2*h/g)", { h: H, g: gM }, tM, 5e-3);
  await check("Earth s = g t^2/2 at landing", "0.5*g*t^2", { g: gE, t: tE }, H, 5e-3);
  await check("Earth impact v = g t", "g*t", { g: gE, t: tE }, e.data.impact_speed, 5e-3);
  await check("Moon impact v = g t", "g*t", { g: gM, t: tM }, m.data.impact_speed, 5e-3);
  await check("same height: s = u t + a t^2/2, u = 0", "0*t + g*t^2/2", { g: gM, t: tM }, H, 5e-3);
    await caption("c1", `Drop two balls from ${H} m: Earth and Moon.`, 0.1, 3.4);
  await caption("c2", "Only gravity acts: v = g t, s = g t²/2.", 3.6, 6.8);
  await caption("c3", `Earth ${tE.toFixed(1)} s, Moon ${tM.toFixed(1)} s.`, 7.0, endAll + 1.4);
});
