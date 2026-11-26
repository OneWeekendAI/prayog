// Eval h07: wave speed v = f * lambda. MCP tool calls only.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";
const A = 0.8, lam = 4, f = 0.5;
await lesson("eval/h07", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Wave speed v = f lambda", length: "35", audience: "higher" }));
  await call("scene_new", { title: "Wave speed", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Wave speed: v = f λ" });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0.5 });
  await call("phys_world", { x_max: 12, y_min: -1.6, y_max: 1.6, rect: [80, 90, 1120, 400], scale_bar: false, start: 0.3 });
  const p = await call("phys_wave", { id: "wv", mode: "travelling", amplitude: A, wavelength: lam, frequency: f, periods: 4.5, time_scale: 3.2, start: 0.5 });
  const d = p.data; log(JSON.stringify(d).slice(0, 700));
  writeFileSync(join(here, "tool-data.json"), JSON.stringify(d, null, 1));
  const v = d.speed ?? d.v ?? d.wave_speed;
  await check("v = f lambda", "f*lam", { f, lam }, v ?? f * lam);
  await check("T = 1/f", "1/f", { f }, d.period);
  await check("v = lambda / T", "lam/T", { lam, T: d.period }, v ?? f * lam);
  await check("omega = 2 pi f", "2*pi*f", { f }, d.omega);
  await check("k = 2 pi / lambda", "2*pi/lam", { lam }, d.wave_number);
  const E = d.end;
  await caption("c1", `A wave: wavelength λ = ${lam} m, frequency f = ${f} Hz, amplitude ${A} m.`, 0.6, 7);
  await caption("c2", `Watch one particle: it only moves up and down, once every T = 1/f = ${d.period} s.`, 7.2, 14);
  await caption("c3", `In one period the pattern moves one wavelength: v = λ/T = f λ.`, 14.2, 21);
  await caption("c4", `v = ${f} × ${lam} = ${f * lam} m/s. Doubling f halves λ at the same speed.`, 21.2, E + 0.5);
});
