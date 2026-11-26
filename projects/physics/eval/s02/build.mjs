// Eval s02: free fall, same drop on Earth and on the Moon (phys_world + two phys_projectile drops, live readouts).
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";

const gE = 9.81, gM = 1.62, H = 19.6, slow = 4.2;
await lesson("eval/s02", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Free fall and the equations of motion", length: "30", audience: "high school" }));
  await call("scene_new", { title: "Free fall", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Free fall: s = u t + a t² / 2" });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  const w = await call("phys_world", { x_max: 36, y_min: -1.5, y_max: 22, g: gE, start: 0 });
  log(JSON.stringify(w.data).slice(0, 300));
  const drop = (id, g, x0) => call("phys_projectile", { id, speed: 0.01, angle: -90, height: H, x0, g, time_scale: slow, size: 2.2, markers: false, start: 0 });
  const e = await drop("earth", gE, 9);
  const m = await drop("moon", gM, 27);
  log(JSON.stringify(e.data).slice(0, 300));
  for (const [id, g] of [["earth", gE], ["moon", gM]]) await call("phys_vector", { id: `v_${id}`, body: id, vx: 0, vy: `-${g}*${id}_t`, kind: "velocity", label: "v", scale: 0.15, start: 0.3 });
  const tE = e.data.flight_time, tM = m.data.flight_time;
  const t0 = e.data.flight_starts, endAll = m.data.end;
  const rd = async (id, g, name, at) => { await call("text_value", { id: `rd_${id}`, template: `${name}  g = ${g} m/s²\nt = {${id}_t:.1f} s\nv = {${g}*${id}_t:.1f} m/s\ns = {0.5*${g}*${id}_t^2:.1f} m`, at, size: 28, align: "left", reveal: false });
    await call("anim_fade_in", { target: `rd_${id}`, start: 0.2, duration: 0 }); };
  await rd("earth", gE, "Earth", [500, 200]);
  await rd("moon", gM, "Moon", [880, 200]);
  await check("Earth fall time t = sqrt(2h/g)", "sqrt(2*h/g)", { h: H, g: gE }, tE, 5e-3);
  await check("Moon fall time t = sqrt(2h/g)", "sqrt(2*h/g)", { h: H, g: gM }, tM, 5e-3);
  await check("Earth s = g t^2/2 at t = 2 s", "0.5*g*t^2", { g: gE, t: 2 }, H, 5e-3);
  await check("Earth impact v = g t", "g*t", { g: gE, t: tE }, gE * tE, 5e-3);
  await check("Moon impact v = g t", "g*t", { g: gM, t: tM }, gM * tM, 5e-3);
  await check("same height: s = u t + a t^2/2, u = 0", "0*t + g*t^2/2", { g: gM, t: tM }, H, 5e-3);
  await caption("c1", `Drop two balls from ${H} m, one on Earth, one on the Moon. Start at rest: u = 0.`, 0.3, 5.5);
  await caption("c2", "Only gravity acts: a = g, so v = g t grows every second.", 5.6, 10.5);
  await caption("c3", `Distance fallen: s = u t + a t²/2 = g t²/2. Earth lands after ${tE.toFixed(1)} s at ${(gE * tE).toFixed(1)} m/s.`, 10.6, 16.5);
  await caption("c4", `Moon gravity is ${gM} m/s², so the same drop takes ${tM.toFixed(1)} s: t = √(2h/g).`, 16.6, endAll + 0.3);
  log(`t0 ${t0} endAll ${endAll}`);
});
