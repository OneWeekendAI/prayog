// Eval h07: wave speed v = f * lambda. MCP tool calls only; phys_wave with duration.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";
const A = 0.8, lam = 4, f = 0.5, DUR = 26;
await lesson("eval/h07", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Wave speed v = f lambda", length: "35", audience: "higher" }));
  await call("scene_new", { title: "Wave speed", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Wave speed: v = f λ" });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0.01 });
  await call("phys_world", { x_max: 12, y_min: -1.6, y_max: 1.6, rect: [80, 90, 1120, 400], scale_bar: false, start: 0 });
  const p = await call("phys_wave", { id: "wv", mode: "travelling", amplitude: A, wavelength: lam, frequency: f, periods: 6, duration: DUR, start: 0 });
  const d = p.data; log(JSON.stringify(d).slice(0, 700));
  writeFileSync(join(here, "tool-data.json"), JSON.stringify(d, null, 1));
  await check("v = f lambda", "f*lam", { f, lam }, d.speed);
  await check("T = 1/f", "1/f", { f }, d.period);
  await check("v = lambda / T", "lam/T", { lam, T: d.period }, d.speed);
  await check("omega = 2 pi f", "2*pi*f", { f }, d.omega);
  await check("k = 2 pi / lambda", "2*pi/lam", { lam }, d.wave_number);
  await check("particle max speed = A omega", "A*2*pi*f", { A, f }, d.particle_max_speed);
  const E = d.end;
  // static rulers: amplitude (left) and one wavelength (below the wave)
  await call("phys_vector", { id: "amp", at: [10.4, 0], vx: 0, vy: A, scale: 1, kind: "acceleration", label: `A = ${A} m`, start: 0, fade_at_rest: false });
  await call("phys_vector", { id: "lm", at: [1, -1.35], vx: lam, vy: 0, scale: 1, kind: "force", label: `λ = ${lam} m`, start: 0, fade_at_rest: false });
  await caption("c1", `A wave: wavelength λ = ${lam} m, frequency f = ${f} Hz, amplitude A = ${A} m.`, 0.3, 7);
  await caption("c2", `Watch one particle: it only moves up and down, once every T = 1/f = ${d.period} s.`, 7.2, 14);
  await caption("c3", `In one period the pattern moves one wavelength: v = λ/T = f λ.`, 14.2, 21);
  await caption("c4", `v = ${f} × ${lam} = ${d.speed} m/s. Doubling f halves λ at the same speed.`, 21.2, E);
});
